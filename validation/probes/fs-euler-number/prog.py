# SPDX-License-Identifier: Apache-2.0
"""mris_euler_number as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_euler_number``, run by name
through the oracle-output cache at one thread) on the golden cases' inputs (written by the port's
example ``fs_euler_number_golden``), hashed as ``tests/mris_euler_number_golden.rs`` hashes the
port's run; prints the value to record. Each case runs in a copy of the inputs of its own; every
file of the copy is an input of the cache's key. With ``--compare <larmorx-freesurfer>`` each case
is also run by the port (``--upstream-defects reproduce``, as a process) and compared: status,
masked streams and outputs' digests.

``--real <larmorx-freesurfer>``: recon-all's recorded call (``mris_euler_number
../surf/?h.orig.premesh``, run here on a copy of the surface) on every recorded run that holds the
surface, both hemispheres: the official program (through the cache) against the port in both
modes, and the official standard output against the text recon-all's log (``recon-all.out``)
holds for that call; on every third run also ``-p -o holes.txt`` on the same surface and the
counts and ``-p`` of the surface before the topology fix (``?h.orig.nofix``). ``--threads N``:
``OMP_NUM_THREADS=N`` for FreeSurfer, ``--n-threads N`` for the port.

``--extra <larmorx-freesurfer>``: the cases the golden test cannot hold (Linux only): ``-p`` whose
patch cannot be written (a folder of the patch's name: FS-1518) and ``-p`` with surface names of
1,018 and 1,019 bytes (FS-1519: the second aborts FreeSurfer), the official program against the
port in both modes. Their last parts are long (196 and 197 bytes), so their folders (821 bytes)
stay below 992 bytes, from which FreeSurfer's surface read aborts before the program's own buffer
is reached; that limit is measured too (the official program alone on names of 999 and 1,000
bytes whose folders are 991 and 992 bytes).

``--time <larmorx-freesurfer>``: the recorded call on four runs (both hemispheres), FreeSurfer's
program (run directly, uncached) and the port alternating in each round at the same thread count
(1, 4, 8: ``OMP_NUM_THREADS``, ``--n-threads``), each call's median over the rounds, summed.

No case sets a diagnostic level (the program has no such option; nothing sets ``DIAG`` or
``DIAG_NO``: :func:`safe` refuses an environment that does).

    python -P validation/probes/fs-euler-number/prog.py --golden [--compare <larmorx-freesurfer>]
    python -P validation/probes/fs-euler-number/prog.py --real <larmorx-freesurfer> [--threads N]
    python -P validation/probes/fs-euler-number/prog.py --extra <larmorx-freesurfer>
    python -P validation/probes/fs-euler-number/prog.py --time <larmorx-freesurfer> [--json F]
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import json
import os
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.licence_words import REFUSED, refused  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_euler_number"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_euler_number_golden")  # fmt: skip
TIME_RUNS = [
    "ds000005-sub-01-classic",
    "ds000228-sub-pixar008-v8",
    "ds004173-sub-603309-classic",
    "ds005454-sub-16-v8",
]


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_euler_number_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def example(*args: object) -> str:
    return subprocess.run(
        [EXAMPLE, *map(str, args)], check=True, capture_output=True, text=True
    ).stdout


def safe(env: dict[str, str]) -> None:
    """Refuses an environment that sets FreeSurfer's diagnostics (the licence file's rule)."""
    for k in ("DIAG", "DIAG_NO"):
        if k in env:
            raise SystemExit(f"refused: {k} is set")


def official(args: list[str], env: dict[str, str], d: Path, runner: str, policy=POLICY):
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
    safe(env)
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=policy,
        timeout=3600,
        runner=runner,
        inputs=sorted(p for p in d.rglob("*") if p.is_file()),
    )


def port_run(port: Path, mode: str, threads: int, args: list[str], env: dict[str, str], d: Path):
    p = subprocess.run(
        [str(port), "--n-threads", str(threads), "--upstream-defects", mode, "freesurfer",
         PROGRAM, *args],
        env=env, cwd=d, capture_output=True, text=True, timeout=3600, check=False,
    )  # fmt: skip
    return status(p.returncode), p.stdout, p.stderr


def masked(root: Path, tag: str, out: str, err: str) -> str:
    (root / f"{tag}.out").write_text(out, encoding="utf-8")
    (root / f"{tag}.err").write_text(err, encoding="utf-8")
    return example("mask", root / f"{tag}.out", root / f"{tag}.err")


def golden(ws: Path, env: dict[str, str], port: Path | None) -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = ws / "oracles" / "inputs" / "fs-euler-number-prog" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    h = hashlib.sha256()
    bad = 0
    for line in example("cases").splitlines():
        k, args, outs = line.split("\t")
        args, outs = args.split(), outs.split()
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args, dict(env), d, "fs-euler-number-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        digests = [f"{name} {example('digest', d / name).strip()}" for name in outs]
        for x in digests:
            h.update(f"{x}\n".encode())
        line = f"case {k}: exit {status(done.returncode)}, {' '.join(outs)}"
        if port is not None:
            p = root / f"port-{k}"
            shutil.copytree(root / "in", p)
            rc, so, se = port_run(port, "reproduce", 1, args, dict(env), p)
            ptext = masked(root, f"port-{k}", so, se).rstrip("\n")
            pd = [f"{name} {example('digest', p / name).strip()}" for name in outs]
            same = (rc, ptext, pd) == (status(done.returncode), text, digests)
            bad += not same
            line += " SAME" if same else f" DIFF (port exit {rc})"
            if not same:
                (root / f"diff-{k}.official").write_text(text + "\n" + "\n".join(digests) + "\n")
                (root / f"diff-{k}.port").write_text(ptext + "\n" + "\n".join(pd) + "\n")
        print(line, flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    if port is not None:
        print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 1 if bad else 0


def logged_text(run_dir: Path, hemi: str) -> str | None:
    """The text recon-all's log holds after its call on ``hemi``'s surface (``None`` without a
    log or the call)."""
    log = run_dir / "recon-all.out"
    if not log.exists():
        return None
    text = log.read_text(encoding="utf-8", errors="replace")
    head = f" {PROGRAM} ../surf/{hemi}.orig.premesh \n"
    k = text.find(head)
    return None if k < 0 else text[k + len(head) :]


def real(ws: Path, env: dict[str, str], port: Path, threads: int) -> int:
    """The recorded call on every recorded run that holds the surface (both hemispheres), and
    three other forms on every third run: the official program against the port in both modes,
    and the official standard output against recon-all's log."""
    policy = dataclasses.replace(POLICY, threads=threads) if threads != 1 else POLICY
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    work = ws / "oracles" / "inputs" / f"fs-euler-number-real-t{threads}"
    e = dict(env)
    e["OMP_NUM_THREADS"] = str(threads)
    bad = total = logged = logged_same = 0
    runs = []
    for p in sorted(runs_dir.iterdir()):
        subj = [s for s in (p / "subjects").iterdir() if s.name != "fsaverage"] if (
            p / "subjects").is_dir() else []  # fmt: skip
        if subj and (subj[0] / "surf" / "lh.orig.premesh").exists():
            runs.append((p, subj[0]))
    for n, (run_dir, subj) in enumerate(runs):
        for hemi in ("lh", "rh"):
            forms = [("recorded", f"{hemi}.orig.premesh", [f"{hemi}.orig.premesh"], [])]
            if n % 3 == 0:
                forms += [
                    ("patch", f"{hemi}.orig.premesh",
                     ["-p", "-o", "holes.txt", f"{hemi}.orig.premesh"],
                     [f"{hemi}.orig.premesh.edit", "holes.txt"]),
                    ("nofix", f"{hemi}.orig.nofix", ["-o", "holes.txt", f"{hemi}.orig.nofix"],
                     ["holes.txt"]),
                    ("nofix-p", f"{hemi}.orig.nofix", ["-p", f"{hemi}.orig.nofix"],
                     [f"{hemi}.orig.nofix.edit"]),
                ]  # fmt: skip
            for form, surf, args, outs in forms:
                got = {}
                for side in ("official", "reproduce", "fix"):
                    d = work / run_dir.name / f"{hemi}-{form}" / side
                    if d.exists():
                        shutil.rmtree(d)
                    d.mkdir(parents=True)
                    shutil.copyfile(subj / "surf" / surf, d / surf)
                    if side == "official":
                        done = official(args, e, d, "fs-euler-number-real", policy)
                        rc, so, se = status(done.returncode), done.stdout, done.stderr
                    else:
                        rc, so, se = port_run(port, side, threads, args, e, d)
                        se = "".join(x for x in se.splitlines(True) if not x.startswith("larmorx:"))
                    files = [hashlib.sha256((d / o).read_bytes()).hexdigest()
                             if (d / o).exists() else "absent" for o in outs]  # fmt: skip
                    got[side] = (rc, so, se, files)
                total += 1
                ok = got["official"] == got["reproduce"] == got["fix"]
                bad += not ok
                rec = ""
                if form == "recorded":
                    text = logged_text(run_dir, hemi)
                    if text is not None:
                        logged += 1
                        same = text.startswith("\n" + got["official"][1])
                        logged_same += same
                        rec = f"; official == recon-all's log {same}"
                first = got["official"][1].splitlines()[0] if got["official"][1] else ""
                print(f"{run_dir.name} {hemi} {form}: {'SAME' if ok else 'DIFF'} (exit "
                      f"{got['official'][0]}; {first}){rec}", flush=True)  # fmt: skip
                if ok:
                    shutil.rmtree(work / run_dir.name / f"{hemi}-{form}")
    print(f"REAL {total - bad} of {total} same; recon-all's log {logged_same} of {logged}")
    print("REAL-PASS" if bad == 0 and logged_same == logged else "REAL-FAIL")
    return 0 if bad == 0 and logged_same == logged else 1


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The cases the golden test cannot hold: a patch that cannot be written (FS-1518) and
    surface names of 1,018 and 1,019 bytes with ``-p`` (FS-1519)."""
    root = ws / "oracles" / "inputs" / "fs-euler-number-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    # surface names whose last part is long, so their folder (821 bytes) stays below what the
    # surface read itself refuses (a folder of 992 bytes or more: FreeSurfer's read aborts first)
    long196, long197 = "lh.cube" + "x" * 189, "lh.cube" + "x" * 190
    for long in (long196, long197):
        shutil.copyfile(root / "in" / "lh.cube", root / "in" / long)
    cases = [
        ("patch-is-a-folder", ["-p", "lh.cube"], ["lh.cube.edit/"]),
        ("name-1018", ["-p", "./" * 411 + long196], [f"{long196}.edit"]),
        ("name-1019", ["-p", "./" * 411 + long197], [f"{long197}.edit"]),
        ("name-1019-o", ["-p", "-o", "h.txt", "./" * 411 + long197], [f"{long197}.edit", "h.txt"]),
    ]
    bad = 0
    for name, args, outs in cases:
        surf = args[-1]
        assert name[:9] != "name-1018" or len(surf) == 1018, len(surf)
        assert not name.startswith("name-1019") or len(surf) == 1019, len(surf)
        got = {}
        for side in ("official", "reproduce", "fix"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            if name == "patch-is-a-folder":
                (d / "lh.cube.edit").mkdir()
            if side == "official":
                done = official(args, dict(env), d, "fs-euler-number-prog-extra")
                rc, so, se = status(done.returncode), done.stdout, done.stderr
            else:
                rc, so, se = port_run(port, side, 1, args, dict(env), d)
            files = []
            for o in outs:
                p = d / o.rstrip("/")
                files.append("folder" if p.is_dir() else
                             example("digest", p).strip())  # fmt: skip
            got[side] = (rc, masked(root, f"{name}-{side}", so, se), files)
            print(f"{name} {side}: exit {rc}, {files}", flush=True)
        same = got["official"] == got["reproduce"]
        bad += not same
        print(f"{name}: {'SAME' if same else 'DIFF'}; the default "
              f"{'differs' if got['fix'] != got['reproduce'] else 'is the same'}")  # fmt: skip
        if not same:
            print(got["official"][1], "\n----\n", got["reproduce"][1])
    # the read's own limit (fs.surf's FS-356, not this program's): the official program alone on
    # names of 999 and 1,000 bytes whose folder is 991 and 992 bytes ("./" repeated)
    (root / "in" / "a").mkdir()
    for size, name in ((999, "./" * 496 + "lh.cube"), (1000, "./" * 494 + "a/../lh.cube")):
        assert len(name) == size, len(name)
        d = root / f"read-limit-{size}"
        shutil.copytree(root / "in", d)
        done = official([name], dict(env), d, "fs-euler-number-prog-extra")
        print(f"read-limit {size} official: exit {status(done.returncode)}, "
              f"{done.stderr.strip()[:60]!r}")  # fmt: skip
    print("EXTRA-PASS" if bad == 0 else f"EXTRA-FAIL {bad}")
    return 1 if bad else 0


def timing(ws: Path, env: dict[str, str], port: Path, counts: list[int], rounds: int,
           out_json: Path | None) -> int:  # fmt: skip
    """The recorded call on four runs (both hemispheres): FreeSurfer's program (run directly,
    uncached) and the port alternating in each round at the same thread count, each call's
    median over the rounds, summed."""
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    exe = ws / FS_HOME / "bin" / PROGRAM
    work = ws / "oracles" / "inputs" / "fs-euler-number-time"
    if work.exists():
        shutil.rmtree(work)
    calls = []
    for run in TIME_RUNS:
        subj = next(p for p in (runs_dir / run / "subjects").iterdir() if p.name != "fsaverage")
        for hemi in ("lh", "rh"):
            d = work / f"{run}-{hemi}"
            d.mkdir(parents=True)
            shutil.copyfile(subj / "surf" / f"{hemi}.orig.premesh", d / f"{hemi}.orig.premesh")
            calls.append((f"{run} {hemi}", d, [f"{hemi}.orig.premesh"]))
    safe(env)
    result = {}
    for n in counts:
        e = dict(env)
        e["OMP_NUM_THREADS"] = str(n)
        sides = {
            "freesurfer": lambda args: [str(exe), *args],
            "port": lambda args, n=n: [
                str(port),
                "--n-threads",
                str(n),
                "freesurfer",
                PROGRAM,
                *args,
            ],
        }
        times = {side: {name: [] for name, _, _ in calls} for side in sides}
        exits_ok = True
        for _ in range(rounds):
            for name, d, args in calls:
                for side, argv in sides.items():
                    t0 = time.perf_counter()
                    p = subprocess.run(argv(args), cwd=d, env=e, capture_output=True, check=False)
                    times[side][name].append(time.perf_counter() - t0)
                    exits_ok &= p.returncode == 0
        med = {side: {k: statistics.median(v) for k, v in t.items()} for side, t in times.items()}
        tot = {side: sum(m.values()) for side, m in med.items()}
        faster = all(med["port"][k] <= med["freesurfer"][k] for k in med["port"])
        result[str(n)] = {"calls": len(calls), "rounds": rounds, "medians": med, "total": tot,
                          "port_faster_every_call": faster, "exits_ok": exits_ok}  # fmt: skip
        print(f"TOTAL t{n}: {len(calls)} calls; FreeSurfer {tot['freesurfer']:.2f} s, port "
              f"{tot['port']:.2f} s; every call faster {faster}; exits ok {exits_ok}", flush=True)  # fmt: skip
    if out_json:
        out_json.write_text(json.dumps(result, indent=1), encoding="utf-8")
    shutil.rmtree(work)
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    ap.add_argument("--compare", type=Path, help="the port's larmorx-freesurfer, case by case")
    ap.add_argument("--real", type=Path, help="the port's larmorx-freesurfer for the recorded runs")
    ap.add_argument("--extra", type=Path, help="the port's larmorx-freesurfer for the extra cases")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--time", type=Path, help="the port's larmorx-freesurfer to time")
    ap.add_argument("--counts", type=int, nargs="+", default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / PROGRAM
    genv = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    if a.time:
        genv.update({"OMP_NUM_THREADS": "1", "USER": "probe"})
        return timing(ws, genv, a.time.resolve(), a.counts, a.rounds, a.json)
    if a.real:
        genv.update({"OMP_NUM_THREADS": "1", "USER": "probe"})
        return real(ws, genv, a.real.resolve(), a.threads)
    build(a.jobs)
    for row in example("env").splitlines():
        k, _, v = row.partition("=")
        genv[k] = v
    if a.extra:
        return extra(ws, genv, a.extra.resolve())
    if not (a.golden or a.compare):
        raise SystemExit("use --golden, --compare, --real, --extra or --time")
    return golden(ws, genv, a.compare.resolve() if a.compare else None)


if __name__ == "__main__":
    raise SystemExit(main())
