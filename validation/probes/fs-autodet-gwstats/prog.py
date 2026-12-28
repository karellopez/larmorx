# SPDX-License-Identifier: Apache-2.0
"""mris_autodet_gwstats as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_autodet_gwstats``, run by name
through the oracle-output cache at one thread) on the golden cases' inputs (written by the port's
example ``fs_autodet_gwstats_golden``), hashed as ``tests/mris_autodet_gwstats_golden.rs`` hashes
the port's run; prints the value to record. Each case runs in a copy of the inputs of its own;
every file of the copy is an input of the cache's key. With ``--compare <larmorx-freesurfer>``
each case is also run by the port (``--upstream-defects reproduce``, as a process) and compared:
status, masked streams and outputs' digests.

``--real <larmorx-freesurfer>``: recon-all's recorded call (``mris_autodet_gwstats --o
../surf/autodet.gw.stats.<hemi>.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf
../surf/<hemi>.orig.premesh``, in a copy of the three inputs laid out as the subject's ``mri`` and
``surf``) on every recorded run, both hemispheres: the official program (through the cache)
against the port in both modes (status, masked streams, the output), and the output against the
run's own file; on every third run also ``--surfs`` with both hemispheres and the overrides.
``--threads N``: ``OMP_NUM_THREADS=N`` for FreeSurfer, ``--n-threads N`` for the port.

``--extra <larmorx-freesurfer>``: the cases the golden test cannot hold (Linux only): a working
folder of 2,000 bytes or more (FS-1601) and ``--s`` paths of 1,999 and 2,000 bytes (FS-1602), the
official program against the port in both modes; and the class histograms' outside samples
(FS-1600: a float T1 above 10000, one with NaN voxels) on the official program, whose result is
memory contents (printed, not compared).

``--time <larmorx-freesurfer>``: the recorded call on four runs (both hemispheres), FreeSurfer's
program (run directly, uncached) and the port alternating in each round at the same thread count
(1, 4, 8: ``OMP_NUM_THREADS``, ``--n-threads``), each call's median over the rounds, summed.

No case sets a diagnostic level (the program has no such option; nothing sets ``DIAG`` or
``DIAG_NO``: :func:`safe` refuses an environment that does).

    python -P validation/probes/fs-autodet-gwstats/prog.py --golden [--compare <larmorx-freesurfer>]
    python -P validation/probes/fs-autodet-gwstats/prog.py --real <larmorx-freesurfer> [--threads N]
    python -P validation/probes/fs-autodet-gwstats/prog.py --extra <larmorx-freesurfer>
    python -P validation/probes/fs-autodet-gwstats/prog.py --time <larmorx-freesurfer> [--json F]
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
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_autodet_gwstats"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_autodet_gwstats_golden")  # fmt: skip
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
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-cortex", "--example",
         "fs_autodet_gwstats_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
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


def official(args: list[str], env: dict[str, str], d: Path, runner: str, policy=POLICY,
             cwd: Path | None = None, never: str | None = None):  # fmt: skip
    safe(env)
    if never is not None:
        policy = policy.but_never(never)
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=cwd or d,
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


def mask_text(out: str, err: str) -> str:
    """As the example's ``mask``: ``cd`` and ``VmPeak`` masked, larmorx's notices left out."""
    lines = []
    for line in out.splitlines(True):
        if line.startswith("cd "):
            line = "cd <dir>\n"
        elif " VmPeak  " in line:
            line = line[: line.index(" VmPeak  ")] + " VmPeak  <kB>\n"
        lines.append(line)
    lines.append("--\n")
    for x in err.splitlines(True):
        if x.startswith("larmorx: "):
            continue
        a, b = x.find("mghRead("), x.find("missing.mgh")
        lines.append(x[: a + 8] + "<dir>/" + x[b:] if a >= 0 and a + 8 <= b else x)
    return "".join(lines)


def golden(ws: Path, env: dict[str, str], port: Path | None) -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = ws / "oracles" / "inputs" / "fs-autodet-gwstats-prog" / "golden"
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
        done = official(args, dict(env), d, "fs-autodet-gwstats-prog-golden")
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
            line += (" SAME" if same else f" DIFF (port exit {rc})") + f": {' '.join(args)}"
            if not same:
                (root / f"diff-{k}.official").write_text(text + "\n" + "\n".join(digests) + "\n")
                (root / f"diff-{k}.port").write_text(ptext + "\n" + "\n".join(pd) + "\n")
        print(line, flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    if port is not None:
        print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 1 if bad else 0


def subject_of(run_dir: Path) -> Path | None:
    subj = [s for s in (run_dir / "subjects").iterdir() if s.name != "fsaverage"] if (
        run_dir / "subjects").is_dir() else []  # fmt: skip
    return subj[0] if subj else None


def lay_out(subj: Path, d: Path) -> None:
    """The recorded call's inputs in ``d/mri`` and ``d/surf``."""
    (d / "mri").mkdir(parents=True)
    (d / "surf").mkdir()
    for name in ("brain.finalsurfs.mgz", "wm.mgz"):
        shutil.copyfile(subj / "mri" / name, d / "mri" / name)
    for hemi in ("lh", "rh"):
        shutil.copyfile(subj / "surf" / f"{hemi}.orig.premesh", d / "surf" / f"{hemi}.orig.premesh")


def real(ws: Path, env: dict[str, str], port: Path, threads: int) -> int:
    """The recorded call on every recorded run (both hemispheres) and two other forms on every
    third run: the official program against the port in both modes, the output against the
    run's own."""
    policy = dataclasses.replace(POLICY, threads=threads) if threads != 1 else POLICY
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    work = ws / "oracles" / "inputs" / f"fs-autodet-gwstats-real-t{threads}"
    e = dict(env)
    e["OMP_NUM_THREADS"] = str(threads)
    bad = total = recorded = recorded_same = 0
    runs = [(p, subject_of(p)) for p in sorted(runs_dir.iterdir())]
    runs = [(p, s) for p, s in runs if s is not None and (s / "surf" / "lh.orig.premesh").exists()]
    for n, (run_dir, subj) in enumerate(runs):
        forms = []
        for hemi in ("lh", "rh"):
            out = f"../surf/autodet.gw.stats.{hemi}.dat"
            forms.append((f"recorded-{hemi}", hemi, ["--o", out, "--i", "brain.finalsurfs.mgz",
                          "--wm", "wm.mgz", "--surf", f"../surf/{hemi}.orig.premesh"], out))  # fmt: skip
        if n % 3 == 0:
            forms.append(("surfs", None, ["--o", "both.dat", "--i", "brain.finalsurfs.mgz", "--wm",
                          "wm.mgz", "--surfs", "../surf/lh.orig.premesh",
                          "../surf/rh.orig.premesh"], "both.dat"))  # fmt: skip
            forms.append(("overrides", None, ["--o", "ov.dat", "--i", "brain.finalsurfs.mgz",
                          "--wm", "wm.mgz", "--lh-surf", "../surf/lh.orig.premesh", "-wlo", "75",
                          "--max_csf", "50", "-ghi", "88.5"], "ov.dat"))  # fmt: skip
        for form, hemi, args, out in forms:
            got = {}
            for side in ("official", "reproduce", "fix"):
                d = work / run_dir.name / form / side
                if d.exists():
                    shutil.rmtree(d)
                lay_out(subj, d)
                if side == "official":
                    done = official(args, e, d, "fs-autodet-gwstats-real", policy, cwd=d / "mri")
                    rc, so, se = status(done.returncode), done.stdout, done.stderr
                else:
                    rc, so, se = port_run(port, side, threads, args, e, d / "mri")
                p = d / "mri" / out
                digest = hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else "absent"
                got[side] = (rc, mask_text(so, se), digest)
            total += 1
            ok = got["official"] == got["reproduce"] == got["fix"]
            bad += not ok
            rec = ""
            if hemi is not None:
                own = subj / "surf" / f"autodet.gw.stats.{hemi}.dat"
                if own.exists():
                    recorded += 1
                    same = hashlib.sha256(own.read_bytes()).hexdigest() == got["official"][2]
                    recorded_same += same
                    rec = f"; == the run's file {same}"
            print(f"{run_dir.name} {form}: {'SAME' if ok else 'DIFF'} (exit "
                  f"{got['official'][0]}){rec}", flush=True)  # fmt: skip
            if ok:
                shutil.rmtree(work / run_dir.name / form)
            else:
                (work / run_dir.name / form / "official.txt").write_text(got["official"][1])
                (work / run_dir.name / form / "reproduce.txt").write_text(got["reproduce"][1])
    print(f"REAL {total - bad} of {total} same; the runs' files {recorded_same} of {recorded}")
    ok = bad == 0 and recorded_same == recorded
    print("REAL-PASS" if ok else "REAL-FAIL")
    return 0 if ok else 1


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The cases the golden test cannot hold: long working folders (FS-1601), long ``--s`` paths
    (FS-1602); and FS-1600's inputs on the official program alone."""
    root = ws / "oracles" / "inputs" / "fs-autodet-gwstats-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    base = ["--o", "o.dat", "--i", "t1.mgh", "--wm", "wm.mgh", "--surf", "lh.cube"]
    bad = 0

    def compare(name: str, args: list[str], prep, outs: list[str]) -> None:
        nonlocal bad
        got = {}
        for side in ("official", "reproduce", "fix"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            cwd = prep(d)
            if side == "official":
                done = official(args, dict(env), d, "fs-autodet-gwstats-prog-extra", cwd=cwd)
                rc, so, se = status(done.returncode), done.stdout, done.stderr
            else:
                rc, so, se = port_run(port, side, 1, args, dict(env), cwd)
            files = [example("digest", cwd / o).strip() for o in outs]
            got[side] = (rc, mask_text(so, se), files)
            cd = next((x for x in so.splitlines() if x.startswith("cd ")), None)
            seen = "none" if cd is None else f"{len(cd) - 3} bytes, {cd[3:23]!r}...{cd[-20:]!r}"
            print(f"{name} {side}: exit {rc}, {files}; after cd: {seen}", flush=True)
        same = got["official"] == got["reproduce"]
        if name == "s-path-1999":
            # FS-249 (fs.io): a volume name of 1,024 bytes or more is read whole by the port in
            # both modes; FreeSurfer's read crashes (its stdout after the header is lost)
            print(f"{name}: {'SAME' if same else 'DIFF (FS-249, expected)'}")
            return
        bad += not same
        print(f"{name}: {'SAME' if same else 'DIFF'}; the default "
              f"{'differs' if got['fix'] != got['reproduce'] else 'is the same'}")  # fmt: skip
        if not same:
            print(got["official"][1], "\n----\n", got["reproduce"][1])

    # FS-1601: working folders of 1,999 and 2,000 bytes (the inputs given by absolute names)
    def deep(size: int):
        def prep(d: Path) -> Path:
            p = d
            while len(str(p)) < size - 120:
                p = p / ("w" * 100)
            p = p / ("x" * (size - len(str(p)) - 1))
            p.mkdir(parents=True)
            assert len(str(p)) == size, len(str(p))
            return p

        return prep

    for size in (1999, 2000):
        d0 = root / "in"
        args = ["--o", "o.dat", "--i", str(d0 / "t1.mgh"), "--wm", str(d0 / "wm.mgh"), "--surf",
                str(d0 / "lh.cube")]  # fmt: skip
        compare(f"cwd-{size}", args, deep(size), ["o.dat"])
    # the official program's text after `cd` in a 2,000-byte folder, as it printed it (masked above)
    # FS-1602: --s paths of 1,999 and 2,000 bytes (SUBJECTS_DIR "." then "./" repeated)
    for size in (1999, 2000):
        tail = "/subj/mri/brain.finalsurfs.mgz"
        sd = "." + "/." * ((size - len(tail) - 1) // 2)
        if len(sd) + len(tail) < size:
            sd = sd + "/"
        assert len(sd + tail) == size, len(sd + tail)
        compare(
            f"s-path-{size}", ["--sd", sd, "--s", "subj", "--o", "o.dat"], lambda d: d, ["o.dat"]
        )
    # FS-1600 on the official program alone: what it does with samples outside its histograms
    for name, vol in (("high", "high.mgh"), ("nan", "nan.mgh")):
        d = root / f"fs1600-{name}"
        shutil.copytree(root / "in", d)
        args = [*base[:3], vol, *base[4:]]
        done = official(args, dict(env), d, "fs-autodet-gwstats-prog-extra",
                        never="FS-1600: memory outside the histograms")  # fmt: skip
        o = d / "o.dat"
        print(f"fs1600-{name} official: exit {status(done.returncode)}; output "
              f"{'written' if o.exists() else 'absent'}; stderr {done.stderr.strip()[-200:]!r}")  # fmt: skip
        if o.exists():
            print("".join(o.read_text().splitlines(True)[:12]))
        print("\n".join(done.stdout.splitlines()[-12:]))
    print("EXTRA-PASS" if bad == 0 else f"EXTRA-FAIL {bad}")
    return 1 if bad else 0


def timing(ws: Path, env: dict[str, str], port: Path, counts: list[int], rounds: int,
           out_json: Path | None) -> int:  # fmt: skip
    """The recorded call on four runs (both hemispheres): FreeSurfer's program (run directly,
    uncached) and the port alternating in each round at the same thread count, each call's
    median over the rounds, summed."""
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    exe = ws / FS_HOME / "bin" / PROGRAM
    work = ws / "oracles" / "inputs" / "fs-autodet-gwstats-time"
    if work.exists():
        shutil.rmtree(work)
    calls = []
    for run in TIME_RUNS:
        subj = subject_of(runs_dir / run)
        d = work / run
        lay_out(subj, d)
        for hemi in ("lh", "rh"):
            calls.append((f"{run} {hemi}", d / "mri", [
                "--o", f"../surf/autodet.gw.stats.{hemi}.dat", "--i", "brain.finalsurfs.mgz",
                "--wm", "wm.mgz", "--surf", f"../surf/{hemi}.orig.premesh"]))  # fmt: skip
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
    ap.add_argument("--jobs", type=int, default=4)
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
        build(a.jobs)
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
