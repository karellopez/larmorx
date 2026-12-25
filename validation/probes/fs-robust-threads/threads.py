# SPDX-License-Identifier: Apache-2.0
"""The thread counts of mri_robust_register, mri_robust_template and mri_coreg: whether FreeSurfer's
output depends on them, whether the port's does, and the speed of both sides at the same count.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica; the official programs are run as
black boxes).

The user's rule of 2026-11-30: where FreeSurfer runs a step on OpenMP's threads, the replica runs it
on larmorx's thread count too, with one answer for any count, and every speed figure compares the
same thread count on both sides. Each call below is a recorded one (fMRIPrep's or sMRIPrep's, the
inputs of the FreeSurfer and fMRIPrep reference runs); the official program runs with
``OMP_NUM_THREADS`` 1, 4 (twice) and 8 (twice), the port (``--upstream-defects reproduce``) with
``--n-threads`` 1, 4 and 8. Recorded per run: the exit status, the wall time and peak
(``/usr/bin/time``), the SHA-256 of every file written and of standard output (the lines that
print a time masked). Every run is fresh (no oracle-output cache: the times are the point), one at
a time, on a quiet machine; the robust programs' official runs take the project's decided ``acos``,
``cabs``, ``csqrt`` and ``clog`` (``fs-robust-template/decided.sh``'s library, as the records'
official runs), so the port's one-thread output can be compared with them byte for byte.

- ``register``: fMRIPrep's ``mri_robust_register --mov T1.mgz --dst rawavg.mgz --lta reg.lta
  --satit --iscale`` on ds000228-sub-pixar008's classic recording;
- ``register-ls``: the same with ``--cost LS --powelltol 0.1`` (the Powell registration, whose
  costs FreeSurfer sums as OpenMP reductions);
- ``template``: sMRIPrep's ``--longitudinal`` ``mri_robust_template`` on ds004173-sub-603309's three
  N4-corrected T1w images (no ``--fixtp``, no ``--noit``: the two initial registrations side by
  side in FreeSurfer, then the global iterations);
- ``template2``: fMRIPrep's ``StructuralReference`` call on ds005454-sub-16's two images (one
  registration);
- ``coreg``: fMRIPrep's ``MRICoreg`` (``--s sub-pixar008 --sd <subjects> --mov <boldref> --lta
  registration.lta --dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2``) on ds000228-sub-pixar008.

    python -P validation/probes/fs-robust-threads/threads.py [--programs register,coreg]
        [--counts 1,4,8] [--sides official,port] [--json out.json] [--bin <larmorx-freesurfer>]

``--record a.json [b.json ...] [--commit <c>]`` writes the record
``docs/validation/freesurfer-robust-threads.{json,md}`` from such summaries (runs of one clean
commit's binary: the commit it names; a record stamped ``-dirty`` is redone).
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

CLI = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
FIXED = {
    "LC_ALL": "C",
    "LANG": "C",
    "USER": "larmorx",
    "TZ": "UTC0",
    "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
}
#: what changes from run to run in standard output: the times, the thread count mri_coreg prints
MASKS = (
    (re.compile(rb"[Rr]egistration took \d+ minutes and \d+ seconds\."), b"<TIME>"),
    (re.compile(rb" Entropy computation took \d+ seconds\."), b"<TIME>"),
    (re.compile(rb"OptTimeSec +[0-9.]+ sec"), b"OptTimeSec <T> sec"),
    (re.compile(rb"OptTimeMin +[0-9.]+ min"), b"OptTimeMin <T> min"),
    (re.compile(rb"mri_coreg RunTimeSec +[0-9.]+ sec"), b"mri_coreg RunTimeSec <T> sec"),
    (re.compile(rb"(?m)^nthreads \d+$"), b"nthreads <N>"),
)
PROGRAMS = ("register", "register-ls", "template", "template2", "coreg")
#: each program's call, as the record names it
CALLS = {
    "register": "`mri_robust_register`: fMRIPrep's call (`--mov T1.mgz --dst rawavg.mgz --lta "
    "reg.lta --satit --iscale`) on ds000228-sub-pixar008",
    "register-ls": "`mri_robust_register`: the same call with the Powell registration's least "
    "squares (`--cost LS --powelltol 0.1`; its costs' sums are OpenMP reductions)",
    "template": "`mri_robust_template`: sMRIPrep's `--longitudinal` call on ds004173-sub-603309's "
    "three T1w images (two initial registrations, then the global iterations)",
    "template2": "`mri_robust_template`: fMRIPrep's call (`--satit --fixtp --noit --iscale "
    "--subsample 200`) on ds005454-sub-16's two T1w images",
    "coreg": "`mri_coreg`: fMRIPrep's call (`--dof 6 --sep 4 --ftol 1e-4 --linmintol 1e-2`) of "
    "ds000228-sub-pixar008's BOLD reference to its subject",
}


def commit_of() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def record(
    paths: list[Path], made: str, official_from: str | None = None, beside: str = ""
) -> None:
    """The record of the runs in ``paths`` (each a ``--json`` summary); ``official_from`` names
    where FreeSurfer's runs come from when they were made before the port's, ``beside`` says what ran
    on the machine meanwhile."""
    runs = [r for p in paths for r in json.loads(p.read_text(encoding="utf-8"))["runs"]]
    today = datetime.date.today().isoformat()
    data = {"name": "freesurfer-robust-threads", "status": "experimental", "commit": made,
            "date": today, "beside": beside, "programs": {}}  # fmt: skip
    md = ["# Validation: the thread counts of FreeSurfer's robust registration programs and "
          "`mri_coreg` (replicas)", "",
          f"Status `experimental`. Generated {today} on {platform.system()} {platform.machine()} "
          f"from commit `{made}` with `validation/probes/fs-robust-threads/threads.py` (track C "
          "relays 54 to 56: the user's rule of 2026-11-30, the replica on larmorx's thread count where "
          "FreeSurfer runs OpenMP's threads, one answer for any count, the same thread count on "
          "both sides for every speed figure).", "",
          f"Every run fresh{'' if beside else ' and alone on the machine'} (no oracle-output cache), "
          f"both sides in turn at each count{'. ' + beside if beside else ''}; FreeSurfer 8.2.0's "
          "official program with `OMP_NUM_THREADS` 1, 4 (twice) and 8 (twice), the robust programs "
          "with the project's decided `acos`, `cabs`, `csqrt` and `clog` preloaded (as their records' "
          "official runs); the port with `--n-threads` 1, 4 and 8 and `--upstream-defects "
          "reproduce`. Each run's files and standard output (the times, the run's folder and "
          "`mri_coreg`'s printed thread count masked) against the official one-thread run's.",
          ""]  # fmt: skip
    if official_from:
        md += [f"FreeSurfer's runs: {official_from}; the port's: from the commit above.", ""]
    for program in PROGRAMS:
        rs = [r for r in runs if r["program"] == program]
        if not rs:
            continue
        base = next((r for r in rs if r["side"] == "official" and r["threads"] == 1), None)
        rows = []
        for r in rs:
            same_files = base is not None and r["files"] == base["files"]
            same_out = base is not None and r["stdout"] == base["stdout"]
            rows.append({k: r[k] for k in ("side", "threads", "repeat", "status", "seconds",
                                           "peak_mib")} | {"files_identical": same_files,
                                                           "stdout_identical": same_out})  # fmt: skip
        data["programs"][program] = {"call": CALLS[program], "runs": rows}
        md += [f"## {program}", "", CALLS[program] + ":", ""]
        for side in ("official", "port"):
            for n in sorted({x["threads"] for x in rows if x["side"] == side}):
                xs = [x for x in rows if x["side"] == side and x["threads"] == n]
                secs = ", ".join(f"{x['seconds']:.1f}" for x in xs)
                nf = sum(x["files_identical"] for x in xs)
                no = sum(x["stdout_identical"] for x in xs)
                k = len(xs)
                if side == "official" and n == 1:
                    verdict = "the reference run"
                elif nf == k and no == k:
                    verdict = (
                        "every file and standard output identical to the official one-thread run's"
                    )
                else:
                    files = (
                        "every file identical"
                        if nf == k
                        else f"a file different in {k - nf} of {k} runs"
                    )
                    out = (
                        "standard output identical"
                        if no == k
                        else f"standard output different in {k - no} of {k} runs"
                    )
                    verdict = f"{files}, {out} (against the official one-thread run's)"
                peak = max((x["peak_mib"] or 0) for x in xs)
                md.append(f"- {'FreeSurfer' if side == 'official' else 'the port'}, {n} "
                          f"thread{'s' if n > 1 else ''}: {secs} s, peak {peak:.0f} MiB; "
                          f"{verdict}.")  # fmt: skip
        md.append("")
    md += ["## Findings", "",
           "`docs/findings/freesurfer-robust-register.md`, `freesurfer-robust-template.md`, "
           "`freesurfer-coreg.md` (\"Threads\").", ""]  # fmt: skip
    v = REPO / "docs" / "validation"
    (v / "freesurfer-robust-threads.json").write_text(json.dumps(data, indent=1) + "\n",
                                                      encoding="utf-8")  # fmt: skip
    (v / "freesurfer-robust-threads.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote docs/validation/freesurfer-robust-threads.{{json,md}} ({made})")


def template_inputs(ws: Path, run: str, sub: str, k: int) -> list[str]:
    base = (
        ws / "oracles" / "fmriprep-25.2.6" / f"{run}-noreconall" / "work" / "fmriprep_25_2_wf"
        / f"{sub}_wf" / "anat_fit_wf" / "anat_template_wf" / "n4_correct" / "mapflow"
    )  # fmt: skip
    out = []
    for i in range(k):
        found = sorted((base / f"_n4_correct{i}").glob("*_corrected.nii.gz"))
        if len(found) != 1:
            raise SystemExit(f"{run}: no single N4 output in _n4_correct{i}")
        out.append(str(found[0]))
    return out


def call(ws: Path, program: str) -> tuple[str, list[str], dict[str, str], bool]:
    """The official program's name, its arguments, extra environment and whether the decided
    maths are preloaded."""
    runs = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    if program == "register":
        mri = runs / "ds000228-sub-pixar008-classic" / "subjects" / "sub-pixar008" / "mri"
        args = ["--mov", str(mri / "T1.mgz"), "--dst", str(mri / "rawavg.mgz"), "--lta",
                "reg.lta", "--satit", "--iscale"]  # fmt: skip
        return "mri_robust_register", args, {}, True
    if program == "register-ls":
        _, args, extra, decided = call(ws, "register")
        return "mri_robust_register", [*args, "--cost", "LS", "--powelltol", "0.1"], extra, decided
    if program == "template":
        mov = template_inputs(ws, "ds004173-sub-603309", "sub_603309", 3)
        ltas = [f"tp{i + 1}.lta" for i in range(3)]
        warps = [f"tp{i + 1}-mapped.mgz" for i in range(3)]
        args = ["--satit", "--mov", *mov, "--inittp", "1", "--iscale", "--template",
                "template.nii.gz", "--subsample", "200", "--lta", *ltas, "--mapmov", *warps]  # fmt: skip
        return "mri_robust_template", args, {}, True
    if program == "template2":
        mov = template_inputs(ws, "ds005454-sub-16", "sub_16", 2)
        args = ["--satit", "--fixtp", "--mov", *mov, "--inittp", "1", "--iscale", "--noit",
                "--template", "template.nii.gz", "--subsample", "200", "--lta", "tp1.lta",
                "tp2.lta"]  # fmt: skip
        return "mri_robust_template", args, {}, True
    if program == "coreg":
        sd = runs / "ds000228-sub-pixar008-v8" / "subjects"
        bold = (
            ws / "oracles" / "fmriprep-25.2.6" / "ds000228-sub-pixar008-noreconall" / "out"
            / "sub-pixar008" / "func" / "sub-pixar008_task-pixar_desc-coreg_boldref.nii.gz"
        )  # fmt: skip
        args = ["--s", "sub-pixar008", "--sd", str(sd), "--mov", str(bold), "--lta",
                "registration.lta", "--dof", "6", "--sep", "4", "--ftol", "1.000000e-04",
                "--linmintol", "1.000000e-02"]  # fmt: skip
        return "mri_coreg", args, {}, False
    raise SystemExit(f"unknown program {program}")


def digest(d: Path, stdout: bytes) -> dict:
    # the run's own folder masked in the files too (an LTA names its volumes)
    files = {
        p.name: hashlib.sha256(p.read_bytes().replace(str(d).encode(), b"<DIR>")).hexdigest()
        for p in sorted(d.iterdir())
        if p.is_file()
    }
    masked = stdout.replace(str(d).encode(), b"<DIR>")
    for pattern, by in MASKS:
        masked = pattern.sub(by, masked)
    return {"files": files, "stdout": hashlib.sha256(masked).hexdigest()}


def timed(cmd: list[str], env: dict[str, str], d: Path) -> dict:
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    t0 = time.monotonic()
    done = subprocess.run(
        ["/usr/bin/time", "-f", "PEAK_KIB %M", *cmd], env=env, cwd=d, capture_output=True,
        timeout=14400,
    )  # fmt: skip
    seconds = round(time.monotonic() - t0, 2)
    err = done.stderr.decode("utf-8", "replace")
    peak = re.search(r"PEAK_KIB (\d+)", err)
    return {
        "status": done.returncode,
        "seconds": seconds,
        "peak_mib": round(int(peak.group(1)) / 1024, 1) if peak else None,
        **digest(d, done.stdout),
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--programs", default=",".join(PROGRAMS))
    ap.add_argument("--counts", default="1,4,8")
    ap.add_argument("--sides", default="official,port")
    ap.add_argument("--repeats", type=int, default=2, help="official runs per count above 1")
    ap.add_argument("--json", type=Path)
    ap.add_argument(
        "--bin",
        type=Path,
        default=CLI,
        help="the port's larmorx-freesurfer (default: the checkout's release build); a copy of a"
        " clean commit's build keeps the runs apart from later builds",
    )
    ap.add_argument("--record", type=Path, nargs="+", help="write the record from these summaries")
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument(
        "--official-from",
        help="where FreeSurfer's runs come from, when made before the port's (said in the record)",
    )
    ap.add_argument("--beside", default="", help="what ran beside the runs (words for the record)")
    a = ap.parse_args(argv)
    if a.record:
        record(a.record, a.commit or commit_of(), a.official_from, a.beside)
        return 0
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe_dir = ws / FS_HOME / "bin"
    preload = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-template-decided"
    preload = preload / "libdecidedtemplate.so"
    root = ws / "oracles" / "inputs" / "fs-robust-threads"
    counts = [int(x) for x in a.counts.split(",")]
    sides = a.sides.split(",")
    runs = []
    for program in a.programs.split(","):
        name, args, extra, decided = call(ws, program)
        off_env = {"PATH": f"{exe_dir}:/usr/bin:/bin", "FS_DISABLE_LANG": "1", **FIXED,
                   **freesurfer_env(), **extra}  # fmt: skip
        if decided:
            if not preload.is_file():
                raise SystemExit(f"{preload} is missing: fs-robust-template/decided.sh builds it")
            off_env["LD_PRELOAD"] = str(preload)
        if any(k.startswith("DIAG") for k in off_env) or any("diag" in x.lower() for x in args):
            raise SystemExit("a diagnostic setting would print the licence file")
        # the port reads FreeSurfer's colour table from FREESURFER_HOME as the official does
        port_env = {"PATH": "/usr/bin:/bin", **FIXED, "FREESURFER_HOME": str(ws / FS_HOME)}
        for n in counts:
            for side in sides:
                reps = a.repeats if (side == "official" and n > 1) else 1
                for rep in range(reps):
                    d = root / program / f"{side}-{n}-{rep}"
                    if side == "official":
                        r = timed([name, *args], {**off_env, "OMP_NUM_THREADS": str(n)}, d)
                    else:
                        r = timed([str(a.bin), "--n-threads", str(n), "--upstream-defects",
                                   "reproduce", "freesurfer", name, *args], port_env, d)  # fmt: skip
                    r.update(program=program, side=side, threads=n, repeat=rep)
                    runs.append(r)
                    print(json.dumps({k: v for k, v in r.items() if k != "files"}), flush=True)
    # each run against the official one-thread run of its program
    summary = []
    for program in a.programs.split(","):
        base = next(
            (r for r in runs if r["program"] == program and r["side"] == "official"
             and r["threads"] == 1), None,
        )  # fmt: skip
        for r in runs:
            if r["program"] != program or r is base:
                continue
            same = base is not None and r["files"] == base["files"]
            differ = (
                sorted(k for k in set(r["files"]) | set(base["files"])
                       if r["files"].get(k) != base["files"].get(k))
                if base else []
            )  # fmt: skip
            summary.append({"program": program, "side": r["side"], "threads": r["threads"],
                            "repeat": r["repeat"], "files_identical": same,
                            "stdout_identical": base is not None and r["stdout"] == base["stdout"],
                            "files_differ": differ})  # fmt: skip
    print(json.dumps(summary, indent=1))
    if a.json:
        a.json.write_text(
            json.dumps({"runs": runs, "against_official_1": summary}, indent=1) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
