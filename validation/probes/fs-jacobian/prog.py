# SPDX-License-Identifier: Apache-2.0
"""mris_jacobian as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_jacobian``, run by name through
the oracle-output cache at one thread) on the golden cases' inputs (written by the port's example
``fs_jacobian_golden``), hashed as ``tests/mris_jacobian_golden.rs`` hashes the port's run;
prints the value to record. With ``--compare <larmorx-freesurfer>`` each case is also run by the
port (``--upstream-defects reproduce``, as a process) and compared: status, masked streams and
outputs' digests.

``--real <larmorx-freesurfer>``: recon-all's recorded call (``mris_jacobian
../surf/<hemi>.white.preaparc ../surf/<hemi>.sphere.reg ../surf/<hemi>.jacobian_white`` in the
subject's ``scripts`` folder) on every recorded run, both hemispheres, in a copy of the two
surfaces as the step read them: the official program (through the cache) against the port in both
modes (status, streams, the file), and the file against the run's own; on every third run also
``-log``, ``-invert`` and ``-noscale``. ``--threads N``: ``OMP_NUM_THREADS=N`` for FreeSurfer,
``--n-threads N`` for the port.

``--extra <larmorx-freesurfer>``: the case the golden test cannot hold (Linux only): an output in a
missing folder (FS-1611).

``--time <larmorx-freesurfer>``: the recorded call on four runs (both hemispheres), FreeSurfer's
program (run directly, uncached) and the port alternating in each round at the same thread count
(1, 4, 8), each call's median over the rounds, summed.

No case sets a diagnostic level: nothing sets ``DIAG`` or ``DIAG_NO``, and no case passes ``-v``
(the diagnostic vertex): :func:`safe` refuses both.

    python -P validation/probes/fs-jacobian/prog.py --golden [--compare <larmorx-freesurfer>]
    python -P validation/probes/fs-jacobian/prog.py --real <larmorx-freesurfer> [--threads N]
    python -P validation/probes/fs-jacobian/prog.py --extra <larmorx-freesurfer>
    python -P validation/probes/fs-jacobian/prog.py --time <larmorx-freesurfer> [--json F]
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

PROGRAM = "mris_jacobian"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_jacobian_golden")  # fmt: skip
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
         "fs_jacobian_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def example(*args: object) -> str:
    return subprocess.run(
        [EXAMPLE, *map(str, args)], check=True, capture_output=True, text=True
    ).stdout


def safe(env: dict[str, str], args: list[str]) -> None:
    """Refuses an environment that sets FreeSurfer's diagnostics and the diagnostic vertex option
    (the licence file's rule)."""
    for k in ("DIAG", "DIAG_NO"):
        if k in env:
            raise SystemExit(f"refused: {k} is set")
    for a in args:
        if a[:1] == "-" and a[1:2].upper() == "V":
            raise SystemExit(f"refused: {a} (the diagnostic vertex)")


def official(args: list[str], env: dict[str, str], d: Path, runner: str, policy=POLICY,
             never: str | None = None, cwd: Path | None = None):  # fmt: skip
    safe(env, args)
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


def plain(err: str) -> str:
    return "".join(x for x in err.splitlines(True) if not x.startswith("larmorx: "))


def golden(ws: Path, env: dict[str, str], port: Path | None) -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record. With ``port``, each case also run by the port
    (``reproduce``) and compared."""
    root = ws / "oracles" / "inputs" / "fs-jacobian-prog" / "golden"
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
        done = official(args, dict(env), d, "fs-jacobian-prog-golden")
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


def step_of(record: Path, hemi: str) -> dict | None:
    """The recorded step of ``mris_jacobian`` on ``hemi``."""
    for p in sorted((record / "steps").glob("*-mris_jacobian.json")):
        d = json.loads(p.read_text(encoding="utf-8"))
        if f"/{hemi}." in d["argv"][1]:
            return d
    return None


def lay_out(record: Path, step: dict, hemi: str, d: Path) -> list[str]:
    """The two surfaces in ``d/surf`` and the folder ``d/scripts``; the recorded arguments."""
    (d / "surf").mkdir(parents=True)
    (d / "scripts").mkdir()
    for name in (f"{hemi}.white.preaparc", f"{hemi}.sphere.reg"):
        sha = step["before"][f"surf/{name}"]
        shutil.copyfile(record / "blobs" / sha[:2] / sha, d / "surf" / name)
    return step["argv"][1:]


def real(ws: Path, env: dict[str, str], port: Path, threads: int) -> int:
    """recon-all's call on the recorded runs (and three other forms on every third run): the
    official program against the port in both modes, the file against the run's own."""
    policy = dataclasses.replace(POLICY, threads=threads) if threads != 1 else POLICY
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    work = ws / "oracles" / "inputs" / f"fs-jacobian-real-t{threads}"
    e = dict(env)
    e["OMP_NUM_THREADS"] = str(threads)
    bad = total = recorded = recorded_same = 0
    runs = [p for p in sorted(runs_dir.iterdir()) if (p / "record" / "steps").is_dir()]
    for n, run_dir in enumerate(runs):
        record = run_dir / "record"
        for hemi in ("lh", "rh"):
            step = step_of(record, hemi)
            if step is None:
                continue
            forms = [("recorded", [])]
            if n % 3 == 0:
                forms += [("log", ["-log"]), ("invert", ["-invert"]), ("noscale", ["-noscale"])]
            for form, opts in forms:
                got = {}
                out = step["argv"][3]
                for side in ("official", "reproduce", "fix"):
                    d = work / run_dir.name / f"{hemi}-{form}" / side
                    if d.exists():
                        shutil.rmtree(d)
                    args = [*opts, *lay_out(record, step, hemi, d)]
                    if side == "official":
                        done = official(args, e, d, "fs-jacobian-real", policy, cwd=d / "scripts")
                        rc, so, se = status(done.returncode), done.stdout, done.stderr
                    else:
                        rc, so, se = port_run(port, side, threads, args, e, d / "scripts")
                    p = d / "scripts" / out
                    digest = hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else "absent"
                    got[side] = (rc, so, plain(se), digest)
                total += 1
                ok = got["official"] == got["reproduce"] == got["fix"]
                bad += not ok
                rec = ""
                if form == "recorded":
                    recorded += 1
                    same = step["outputs"].get(f"surf/{hemi}.jacobian_white") == got["official"][3]
                    recorded_same += same
                    rec = f"; == the run's file {same}"
                print(f"{run_dir.name} {hemi} {form}: {'SAME' if ok else 'DIFF'} (exit "
                      f"{got['official'][0]}){rec}", flush=True)  # fmt: skip
                if ok:
                    shutil.rmtree(work / run_dir.name / f"{hemi}-{form}")
    print(f"REAL {total - bad} of {total} same; the runs' files {recorded_same} of {recorded}")
    ok = bad == 0 and recorded_same == recorded
    print("REAL-PASS" if ok else "REAL-FAIL")
    return 0 if ok else 1


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The Linux-only case: an output in a missing folder (FS-1611)."""
    root = ws / "oracles" / "inputs" / "fs-jacobian-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    bad = 0
    for name, args in (("missing-folder", ["lh.ball", "lh.round", "nodir/o.jac"]),):
        got = {}
        for side in ("official", "reproduce", "fix"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            if side == "official":
                done = official(args, dict(env), d, "fs-jacobian-prog-extra")
                rc, so, se = status(done.returncode), done.stdout, done.stderr
            else:
                rc, so, se = port_run(port, side, 1, args, dict(env), d)
            got[side] = (rc, so, plain(se))
            print(f"{name} {side}: exit {rc}", flush=True)
        same = got["official"] == got["reproduce"]
        bad += not same
        print(f"{name}: {'SAME' if same else 'DIFF'}; the default "
              f"{'differs' if got['fix'] != got['reproduce'] else 'is the same'}")  # fmt: skip
        if not same:
            print(got["official"], "\n----\n", got["reproduce"])
    print("EXTRA-PASS" if bad == 0 else f"EXTRA-FAIL {bad}")
    return 1 if bad else 0


def timing(ws: Path, env: dict[str, str], port: Path, counts: list[int], rounds: int,
           out_json: Path | None) -> int:  # fmt: skip
    """The recorded call on four runs (both hemispheres): FreeSurfer's program (run directly,
    uncached) and the port alternating in each round at the same thread count, each call's
    median over the rounds, summed."""
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    exe = ws / FS_HOME / "bin" / PROGRAM
    work = ws / "oracles" / "inputs" / "fs-jacobian-time"
    if work.exists():
        shutil.rmtree(work)
    calls = []
    for run in TIME_RUNS:
        record = runs_dir / run / "record"
        for hemi in ("lh", "rh"):
            step = step_of(record, hemi)
            d = work / f"{run}-{hemi}"
            args = lay_out(record, step, hemi, d)
            calls.append((f"{run} {hemi}", d / "scripts", args))
    safe(env, [])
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
