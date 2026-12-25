# SPDX-License-Identifier: Apache-2.0
"""defect2seg as a whole program: FreeSurfer 8.2.0's official script against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica and names its defect handling).

The cases are the golden test's (``crates-freesurfer/larmorx-freesurfer-topology/tests/
defect2seg_golden/common.rs``, through the example ``fs_defect2seg_golden``): every option,
message and failure of the script, each in a fresh copy of the example's inputs (a stand-in
``FREESURFER_HOME``, a subject of two tessellated 32^3 surfaces), ``FREESURFER_SEED=1234`` (the
defect segmentation's colour table), the C locale and UTC. The official script runs by name (the
reference installation's ``bin`` first on ``PATH``) through the oracle-output cache, never stored
(the outputs hold the clock, the process number and temporary names); each run's canonical text
(the example's ``outcome``: status, both streams, every file written, what varies masked).

``--golden``: the official script on every case, hashed as ``tests/defect2seg_golden.rs`` hashes
the port's run; prints the value to record.

``--compare <larmorx-freesurfer>``: the official script against the port with ``reproduce``
(the same text expected) and with the default (the same, or different with a notice), case by
case.

``--real <larmorx-freesurfer>``: recon-all's call (``--s sub-01 --cortex``) on recorded heads' own
files (the uncorrected surfaces, their defect numbers, ``orig.mgz``, ``aseg.presurf.mgz``), seeded,
the official script against the port in both modes (``--runs``), and ``--threads`` for both sides.

``--time <larmorx-freesurfer>``: recon-all's call on four runs, FreeSurfer's script (run directly,
uncached) and the port alternating in each round at 1, 4 and 8 threads (``OMP_NUM_THREADS``;
``--n-threads``; ``--counts``, ``--rounds``, ``--json``); medians per call, summed.

Nothing here sets ``DIAG`` or a diagnostic level.

    python -P validation/probes/fs-defect2seg/prog.py --golden
    python -P validation/probes/fs-defect2seg/prog.py --compare <larmorx-freesurfer> [--json out.json]
    python -P validation/probes/fs-defect2seg/prog.py --real <larmorx-freesurfer> [--json out.json]
    python -P validation/probes/fs-defect2seg/prog.py --time <larmorx-freesurfer> --json times.json
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "defect2seg"
NEVER = "the script's outputs hold the run's clock, process number and temporary names"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", never=NEVER)
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_defect2seg_golden"
#: Heads for ``--real`` (classic and v8) and ``--time``.
REAL_RUNS = ["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8", "ds005454-sub-16-classic"]
TIME_RUNS = [
    "ds000005-sub-01-classic",
    "ds000228-sub-pixar008-classic",
    "ds002422-sub-02-v8",
    "ds005454-sub-16-v8",
]
SUBJECT_FILES = [
    "surf/lh.orig.nofix",
    "surf/rh.orig.nofix",
    "surf/lh.defect_labels",
    "surf/rh.defect_labels",
    "mri/orig.mgz",
    "mri/aseg.presurf.mgz",
]


def status(code: int | None) -> int:
    """An exit status as a shell reports it: a signal ``n`` as ``128 + n``; a time-out 124."""
    if code is None:
        return 124
    return 128 - code if code < 0 else code


def example(*args: str) -> str:
    return subprocess.run(
        [str(EXAMPLE), *map(str, args)], check=True, capture_output=True, text=True
    ).stdout


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_defect2seg_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def case_env(d: Path, k: int, official: bool) -> dict[str, str]:
    env = dict(line.split("=", 1) for line in example("env", d, k).splitlines())
    ws = workspace()
    env["PATH"] = f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin" if official else "/usr/bin:/bin"
    if official:
        env["FS_LICENSE"] = freesurfer_env()["FS_LICENSE"]
    return env


def run_side(side: str, port: Path | None, args: list[str], env: dict[str, str], d: Path,
             runner: str, threads: int = 1):  # fmt: skip
    """One side's run in ``d``: (status, stdout bytes, stderr bytes)."""
    if side == "official":
        e = dict(env)
        e["OMP_NUM_THREADS"] = str(threads)
        done = oracle_cache.run(
            [PROGRAM, *args],
            env=e,
            cwd=d,
            outputs=[d],
            policy=oracle_cache.Policy(threads=threads, family="freesurfer", never=NEVER),
            timeout=1800,
            runner=runner,
            inputs=sorted(p for p in d.rglob("*") if p.is_file()),
        )
        return status(done.returncode), done.stdout_bytes, done.stderr_bytes
    p = subprocess.run(
        [str(port), "--n-threads", str(threads), "--upstream-defects", side, "freesurfer",
         PROGRAM, *args],
        env=env, cwd=d, capture_output=True, timeout=1800, check=False,
    )  # fmt: skip
    return status(p.returncode), p.stdout, p.stderr


def outcome(inp: Path, d: Path, root: Path, tag: str, rc: int, out: bytes, err: bytes,
            uname: str) -> str:  # fmt: skip
    (root / f"{tag}.out").write_bytes(out)
    (root / f"{tag}.err").write_bytes(err)
    bin_dir = str(workspace() / FS_HOME / "bin")
    return example("outcome", inp, d, rc, root / f"{tag}.out", root / f"{tag}.err", uname, bin_dir)


def notices(err: bytes) -> list[str]:
    ids = {
        line.split(" ")[3]
        for line in err.decode("utf-8", "replace").splitlines()
        if line.startswith("larmorx: upstream defect ")
    }
    return sorted(ids)


def cases_run(ws: Path, port: Path | None, sides: list[str], only: set[int] | None):
    """Every case on each side: {k: {side: (text, notices)}}."""
    root = ws / "oracles" / "inputs" / "fs-defect2seg-prog"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")
    uname = subprocess.run(["uname", "-a"], capture_output=True, text=True).stdout.rstrip("\n")
    cases = [json.loads(line) for line in example("cases").splitlines()]
    res = {}
    for c in cases:
        k = c["k"]
        if only is not None and k not in only:
            continue
        res[k] = {"args": c["args"], "env": c["env"]}
        for side in sides:
            d = root / f"case-{k}"
            if d.exists():
                shutil.rmtree(d)
            shutil.copytree(root / "in", d, symlinks=True)
            env = case_env(d, k, side == "official")
            rc, out, err = run_side(side, port, c["args"], env, d, "fs-defect2seg-prog")
            text = outcome(root / "in", d, root, f"case-{k}-{side}", rc, out, err, uname)
            res[k][side] = (text, notices(err) if side != "official" else [])
            shutil.rmtree(d)
    return res


def golden(ws: Path) -> int:
    res = cases_run(ws, None, ["official"], None)
    h = hashlib.sha256()
    for k in sorted(res):
        h.update(f"case {k}\n{res[k]['official'][0]}".encode("utf-8", "surrogateescape"))
    print(f"GOLDEN official {h.hexdigest()} ({len(res)} cases)")
    return 0


def compare(ws: Path, port: Path, out_json: Path | None, only: set[int] | None) -> int:
    import difflib

    res = cases_run(ws, port, ["official", "reproduce", "fix"], only)
    rows, bad = [], 0
    for k in sorted(res):
        o, (r, r_ids), (f, f_ids) = res[k]["official"][0], res[k]["reproduce"], res[k]["fix"]
        rv = "identical" if r == o else "different"
        fv = "fix-identical" if f == o else ("fix-explained" if f_ids else "fix-unexplained")
        rows.append({"k": k, "args": res[k]["args"], "env": res[k]["env"], "reproduce": rv,
                     "fix": fv, "reproduce_ids": r_ids, "fix_ids": f_ids})  # fmt: skip
        # (the official status, for the completeness table: validation/investigations/completeness)
        rows[-1]["status"] = next((ln for ln in o.splitlines() if "status" in ln), "")
        if rv != "identical" or fv == "fix-unexplained":
            bad += 1
            print(f"--- case {k} {res[k]['args']} {res[k]['env']}: {rv} {fv}")
            for line in list(difflib.unified_diff(o.splitlines(), (r if rv != "identical" else f).splitlines(), lineterm=""))[:40]:  # fmt: skip
                print("   ", line)
    counts: dict[str, int] = {}
    for row in rows:
        for key in ("reproduce", "fix"):
            counts[row[key]] = counts.get(row[key], 0) + 1
    if only is None:
        h = hashlib.sha256()
        for k in sorted(res):
            h.update(f"case {k}\n{res[k]['official'][0]}".encode("utf-8", "surrogateescape"))
        print(f"GOLDEN official {h.hexdigest()} ({len(res)} cases)")
    print(f"COMPARE {len(rows)} cases: {counts}; {bad} to look at")
    if out_json:
        out_json.write_text(json.dumps({"cases": rows, "counts": counts}, indent=1), "utf-8")
    return 1 if bad else 0


def subject_copy(ws: Path, run: str, dest: Path) -> None:
    """A run's subject (the files defect2seg reads) as ``dest/sd/sub-01``, with the stand-in
    ``FREESURFER_HOME`` the example writes."""
    subj = next(
        p
        for p in (ws / "oracles" / "freesurfer-8.2.0" / "runs" / run / "subjects").iterdir()
        if p.name != "fsaverage"
    )
    s = dest / "sd" / "sub-01"
    for f in ("surf", "mri", "label", "scripts"):
        (s / f).mkdir(parents=True, exist_ok=True)
    for rel in SUBJECT_FILES:
        shutil.copyfile(subj / rel, s / rel)
    (dest / "fsh").mkdir(parents=True, exist_ok=True)
    stamp = ws / FS_HOME / "build-stamp.txt"
    shutil.copyfile(stamp, dest / "fsh" / "build-stamp.txt")


def real(ws: Path, port: Path, runs: list[str], threads: int, out_json: Path | None) -> int:
    root = ws / "oracles" / "inputs" / "fs-defect2seg-real"
    uname = subprocess.run(["uname", "-a"], capture_output=True, text=True).stdout.rstrip("\n")
    rows, bad = [], 0
    for run in runs:
        if root.exists():
            shutil.rmtree(root)
        subject_copy(ws, run, root / "in")
        texts = {}
        for side in ("official", "reproduce", "fix"):
            d = root / side
            shutil.copytree(root / "in", d)
            env = case_env(d, 0, side == "official")
            rc, out, err = run_side(side, port, ["--s", "sub-01", "--cortex"], env, d,
                                    "fs-defect2seg-real", threads)  # fmt: skip
            texts[side] = outcome(root / "in", d, root, side, rc, out, err, uname)
            shutil.rmtree(d)
        r = texts["reproduce"] == texts["official"]
        f = texts["fix"] == texts["official"]
        bad += not (r and f)
        rows.append({"run": run, "threads": threads, "reproduce_same": r, "fix_same": f,
                     "status_line": texts["official"].splitlines()[0]})  # fmt: skip
        print(f"REAL {run} t{threads}: reproduce {'SAME' if r else 'DIFFERENT'}, fix "
              f"{'SAME' if f else 'DIFFERENT'} ({texts['official'].splitlines()[0]})", flush=True)  # fmt: skip
        if not (r and f):
            import difflib

            for line in list(difflib.unified_diff(texts["official"].splitlines(), texts["reproduce" if not r else "fix"].splitlines(), lineterm=""))[:30]:  # fmt: skip
                print("   ", line)
    shutil.rmtree(root, ignore_errors=True)
    print("REAL-PASS" if not bad else "REAL-FAIL")
    if out_json:
        out_json.write_text(json.dumps(rows, indent=1), "utf-8")
    return 1 if bad else 0


def timing(ws: Path, port: Path, counts: list[int], rounds: int, out_json: Path | None) -> int:
    """recon-all's call on four runs: FreeSurfer's script (run directly, uncached) and the port
    alternating in each round at the same thread count, each call's median over the rounds,
    summed. Each run starts from a fresh copy of the run's subject."""
    import statistics
    import time

    work = ws / "oracles" / "inputs" / "fs-defect2seg-time"
    if work.exists():
        shutil.rmtree(work)
    for run in TIME_RUNS:
        subject_copy(ws, run, work / run / "in")
    result = {}
    for n in counts:
        times: dict[str, dict[str, list[float]]] = {"freesurfer": {}, "port": {}}
        exits_ok = True
        for _ in range(rounds):
            for run in TIME_RUNS:
                for side in ("freesurfer", "port"):
                    d = work / run / side
                    if d.exists():
                        shutil.rmtree(d)
                    shutil.copytree(work / run / "in", d)
                    env = case_env(d, 0, side == "freesurfer")
                    env["OMP_NUM_THREADS"] = str(n)
                    argv = (
                        [PROGRAM, "--s", "sub-01", "--cortex"]
                        if side == "freesurfer"
                        else [
                            str(port),
                            "--n-threads",
                            str(n),
                            "freesurfer",
                            PROGRAM,
                            "--s",
                            "sub-01",
                            "--cortex",
                        ]
                    )
                    t0 = time.perf_counter()
                    p = subprocess.run(argv, cwd=d, env=env, capture_output=True, check=False)
                    times[side].setdefault(run, []).append(time.perf_counter() - t0)
                    exits_ok &= p.returncode == 0
        med = {s: {k: statistics.median(v) for k, v in t.items()} for s, t in times.items()}
        tot = {s: sum(m.values()) for s, m in med.items()}
        faster = all(med["port"][k] <= med["freesurfer"][k] for k in med["port"])
        result[str(n)] = {"calls": len(TIME_RUNS), "rounds": rounds, "medians": med, "total": tot,
                          "port_faster_every_call": faster, "exits_ok": exits_ok}  # fmt: skip
        print(f"TOTAL t{n}: {len(TIME_RUNS)} calls; FreeSurfer {tot['freesurfer']:.2f} s, port "
              f"{tot['port']:.2f} s; every call faster {faster}; exits ok {exits_ok}", flush=True)  # fmt: skip
    if out_json:
        out_json.write_text(json.dumps(result, indent=1), encoding="utf-8")
    shutil.rmtree(work)
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--golden", action="store_true")
    ap.add_argument("--compare", type=Path, help="the port's larmorx-freesurfer")
    ap.add_argument("--only", help="the case numbers to run, comma-separated")
    ap.add_argument("--real", type=Path, help="the port's larmorx-freesurfer")
    ap.add_argument("--runs", default=",".join(REAL_RUNS))
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--time", type=Path, help="the port's larmorx-freesurfer to time")
    ap.add_argument("--counts", type=int, nargs="+", default=[1, 4, 8])
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--jobs", type=int, default=8)
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    build(a.jobs)
    only = {int(x) for x in a.only.split(",")} if a.only else None
    if a.golden:
        return golden(ws)
    if a.compare:
        return compare(ws, a.compare.resolve(), a.json, only)
    if a.real:
        return real(ws, a.real.resolve(), a.runs.split(","), a.threads, a.json)
    if a.time:
        return timing(ws, a.time.resolve(), a.counts, a.rounds, a.json)
    ap.error("one of --golden, --compare, --real, --time")
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
