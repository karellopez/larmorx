# SPDX-License-Identifier: Apache-2.0
"""mris_defects_pointset as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_defects_pointset``, run by name
through the oracle-output cache at one thread) on the golden cases' inputs (written by the port's
example ``fs_defects_pointset_golden``), hashed as ``tests/mris_defects_pointset_golden.rs``
hashes the port's run; prints the value to record. Each case runs in a copy of the inputs of its
own; every file of the copy is an input of the cache's key.

``--real <larmorx-freesurfer>``: the recorded heads (``oracles/freesurfer-8.2.0/runs/*-v8`` and
``*-classic``). recon-all runs the program only inside ``defect2seg --s <subject> --cortex``
(``-s surf/lh.orig.nofix -d surf/lh.defect_labels -o surf/lh.defects.pointset --label
label/lh.nofix.cortex.label``, then ``rh.``): that call on each run's own files (copied under
their recorded names into a folder per side), the official program against the port with
``reproduce`` and with the default (exit status, both streams with the ``#VMPC#`` peak masked, the
point set byte for byte), and the official point set against the run's recorded
``surf/<hemi>.defects.pointset``; on three runs also without ``--label`` and with ``-c``.

``--extra <larmorx-freesurfer>``: a case the golden test cannot hold: a defect number of
16,777,220 (FS-1398: its ``float`` minus 1 rounds back up, so FreeSurfer places the vertex past
its list of 16,777,220 defects, about 400 MB of empty lists), the official program and the port
side by side.

    python -P validation/probes/fs-defects-pointset/prog.py --golden
    python -P validation/probes/fs-defects-pointset/prog.py --real <larmorx-freesurfer>
    python -P validation/probes/fs-defects-pointset/prog.py --extra <larmorx-freesurfer>

``--time <larmorx-freesurfer>``: the recorded call on four runs (both hemispheres), FreeSurfer's
program and the port alternating in the same rounds at 1, 4 and 8 threads (``--counts``,
``--rounds``, ``--json``); medians per call, summed (run it in a memory box).

``--threads N`` runs ``--real`` with ``OMP_NUM_THREADS=N`` for FreeSurfer (its surface read's
loops) and ``--n-threads N`` for the port. Nothing here sets ``DIAG`` or a diagnostic level.
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.licence_words import REFUSED, refused  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_defects_pointset"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = (
    REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_defects_pointset_golden"
)
VMPC = re.compile(r"^(#VMPC# mris_defects_pointset )\d+$", re.M)


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_defects_pointset_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def official(args: list[str], env: dict[str, str], d: Path, runner: str, policy=POLICY):
    if refused(args, env):
        raise SystemExit(f"{refused(args, env)}: {REFUSED}")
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
    return subprocess.run(
        [EXAMPLE, "mask", root / f"{tag}.out", root / f"{tag}.err"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout


def digest(p: Path) -> str:
    return subprocess.run(
        [EXAMPLE, "digest", p], check=True, capture_output=True, text=True
    ).stdout.strip()


def golden(ws: Path, env: dict[str, str]) -> int:
    """The golden cases: the official program on the port's inputs, hashed as the test hashes the
    port's run; prints the value to record."""
    root = ws / "oracles" / "inputs" / "fs-defects-pointset-prog" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([EXAMPLE, "inputs", root / "in"], check=True)
    lines = subprocess.run([EXAMPLE, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = official(args.split(), dict(env), d, "fs-defects-pointset-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        for name in outs.split():
            h.update(f"{name} {digest(d / name)}\n".encode())
        print(f"case {k}: exit {status(done.returncode)}, {outs}", flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    return 0


def real(ws: Path, env: dict[str, str], port: Path, threads: int) -> int:
    """The recorded call on every recorded run (both hemispheres), and two other forms on three
    runs: the official program against the port in both modes, and the recorded point set."""
    policy = dataclasses.replace(POLICY, threads=threads) if threads != 1 else POLICY
    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    runs = sorted(p.name for p in runs_dir.iterdir() if p.name.endswith(("-v8", "-classic")))
    work = ws / "oracles" / "inputs" / (f"fs-defects-pointset-real-t{threads}")
    e = dict(env)
    e["OMP_NUM_THREADS"] = str(threads)
    bad = total = recorded_same = 0
    for n, run in enumerate(runs):
        subj = next(p for p in (runs_dir / run / "subjects").iterdir() if p.name != "fsaverage")
        for hemi in ("lh", "rh"):
            files = {
                f"{hemi}.orig.nofix": subj / "surf" / f"{hemi}.orig.nofix",
                f"{hemi}.defect_labels": subj / "surf" / f"{hemi}.defect_labels",
                f"{hemi}.nofix.cortex.label": subj / "label" / f"{hemi}.nofix.cortex.label",
            }
            base = ["-s", f"{hemi}.orig.nofix", "-d", f"{hemi}.defect_labels"]
            forms = [("recorded", [*base, "-o", f"{hemi}.defects.pointset", "--label",
                                   f"{hemi}.nofix.cortex.label"], f"{hemi}.defects.pointset")]  # fmt: skip
            if n % 4 == 0:
                forms += [("nolabel", [*base, "-o", "all.json"], "all.json"),
                          ("control", [*base, "-o", "ctrl.dat", "-c", "-l",
                                       f"{hemi}.nofix.cortex.label"], "ctrl.dat")]  # fmt: skip
            for form, args, out in forms:
                got = {}
                for side in ("official", "reproduce", "fix"):
                    d = work / run / f"{hemi}-{form}" / side
                    if d.exists():
                        shutil.rmtree(d)
                    d.mkdir(parents=True)
                    for k, src in files.items():
                        shutil.copyfile(src, d / k)
                    if side == "official":
                        done = official(args, e, d, "fs-defects-pointset-real", policy)
                        rc, so, se = status(done.returncode), done.stdout, done.stderr
                    else:
                        rc, so, se = port_run(port, side, threads, args, e, d)
                        se = "".join(x for x in se.splitlines(True) if not x.startswith("larmorx:"))
                    b = (d / out).read_bytes() if (d / out).exists() else None
                    got[side] = (rc, VMPC.sub(r"\1<peak>", so), se, b)
                total += 1
                ok = got["official"] == got["reproduce"] == got["fix"]
                rec = ""
                if form == "recorded":
                    same = got["official"][3] == (subj / "surf" / out).read_bytes()
                    recorded_same += same
                    rec = f"; official == recorded {same}"
                bad += not ok
                print(f"{run} {hemi} {form}: {'SAME' if ok else 'DIFF'} (exit "
                      f"{got['official'][0]}){rec}", flush=True)  # fmt: skip
                shutil.rmtree(work / run / f"{hemi}-{form}")
    print(
        f"REAL {total - bad} of {total} same; recorded point sets {recorded_same} of {2 * len(runs)}"
    )
    print("REAL-PASS" if bad == 0 and recorded_same == 2 * len(runs) else "REAL-FAIL")
    return 0 if bad == 0 else 1


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The case the golden test cannot hold: a defect number of 16,777,220 on the 13-vertex
    surface (FreeSurfer's list of that many defects), the official program and the port."""
    root = ws / "oracles" / "inputs" / "fs-defects-pointset-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([EXAMPLE, "inputs", root / "in"], check=True)
    vals = [1, 1, 0, 2, 0, 2, 2, 0, 0, 16777220, 3, 3, 0]
    curv = b"\xff\xff\xff" + struct.pack(">iii", 13, 10, 1)
    curv += b"".join(struct.pack(">f", float(v)) for v in vals)
    (root / "in" / "big.defect_labels").write_bytes(curv)
    args = ["-s", "tri.surf", "-d", "big.defect_labels", "-o", "big.json"]
    got = {}
    for side in ("official", "reproduce", "fix"):
        d = root / side
        shutil.copytree(root / "in", d)
        if side == "official":
            done = official(args, dict(env), d, "fs-defects-pointset-prog-extra")
            rc, so, se = status(done.returncode), done.stdout, done.stderr
        else:
            rc, so, se = port_run(port, side, 1, args, dict(env), d)
        got[side] = (rc, masked(root, side, so, se), digest(d / "big.json"))
        print(f"{side}: exit {rc}, big.json {got[side][2][:12]}, "
              f"{(d / 'big.json').read_text(encoding='utf-8').count('coordinates') if (d / 'big.json').exists() else 0} points")  # fmt: skip
    same = got["official"] == got["reproduce"]
    print(
        f"big: {'SAME' if same else 'DIFF'}; the default {'differs' if got['fix'][2] != got['reproduce'][2] else 'is the same'}"
    )
    print("EXTRA-PASS" if same else "EXTRA-FAIL")
    return 0 if same else 1


TIME_RUNS = [
    "ds000005-sub-01-classic",
    "ds000228-sub-pixar008-v8",
    "ds004173-sub-603309-classic",
    "ds005454-sub-16-v8",
]


def timing(ws: Path, env: dict[str, str], port: Path, counts: list[int], rounds: int,
           out_json: Path | None) -> int:  # fmt: skip
    """The recorded call on four runs (both hemispheres): FreeSurfer's program (run directly,
    uncached) and the port alternating in each round at the same thread count
    (``OMP_NUM_THREADS``; ``--n-threads``), each call's median over the rounds, summed."""
    import json
    import statistics
    import time

    runs_dir = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    exe = ws / FS_HOME / "bin" / PROGRAM
    work = ws / "oracles" / "inputs" / "fs-defects-pointset-time"
    if work.exists():
        shutil.rmtree(work)
    calls = []
    for run in TIME_RUNS:
        subj = next(p for p in (runs_dir / run / "subjects").iterdir() if p.name != "fsaverage")
        for hemi in ("lh", "rh"):
            d = work / f"{run}-{hemi}"
            d.mkdir(parents=True)
            for rel in (f"surf/{hemi}.orig.nofix", f"surf/{hemi}.defect_labels",
                        f"label/{hemi}.nofix.cortex.label"):  # fmt: skip
                shutil.copyfile(subj / rel, d / Path(rel).name)
            args = ["-s", f"{hemi}.orig.nofix", "-d", f"{hemi}.defect_labels", "-o",
                    f"{hemi}.defects.pointset", "--label", f"{hemi}.nofix.cortex.label"]  # fmt: skip
            calls.append((f"{run} {hemi}", d, args))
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
    ap.add_argument("--real", type=Path, help="the port's larmorx-freesurfer for the recorded runs")
    ap.add_argument("--extra", type=Path, help="the port's larmorx-freesurfer for the extra case")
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
            "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    if a.time:
        return timing(ws, genv, a.time.resolve(), a.counts, a.rounds, a.json)
    if a.real:
        return real(ws, genv, a.real.resolve(), a.threads)
    build(a.jobs)
    if a.extra:
        return extra(ws, genv, a.extra.resolve())
    if not a.golden:
        raise SystemExit("use --golden, --real or --extra <larmorx-freesurfer>")
    return golden(ws, genv)


if __name__ == "__main__":
    raise SystemExit(main())
