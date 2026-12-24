# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface on small synthetic inputs: FreeSurfer 8.2.0 against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: FreeSurfer's official program (through the oracle-output cache, one thread) on the
golden cases that end before the positioning (the map modes, the preprocessed volume, the checks,
the failures), on the inputs the port's example ``fs_place_surface_golden`` writes, hashed as
``tests/mris_place_surface_golden.rs`` hashes the port's run: prints the value to record; each
case also run by the port (``reproduce``) and compared (``GOLDEN-PASS``).

``--placed``: the official program on whole placements (the unit cases' arguments, then the weights,
second outputs and formats recon-all does not use), the same way, each also run ``--repeat`` times
(20) directly and one answer asked of it (``VARIES`` otherwise: ``PLACED-PASS``).

``--unit``: FreeSurfer's program with its positioning replaced by digests of the surface it would
receive (``place_unit``, built by build_unit.sh: run directly, it is this folder's own harness) on
the unit cases, the same way, FreeSurfer's side run ``--repeat`` times (20) and one answer asked of
it (``VARIES`` otherwise: ``UNIT-PASS``).

``--step ['<surface> <seed> <pinch> <tries> <step>' ...]``: FreeSurfer's time step alone
(``step_unit``, built by build_unit.sh) with random gradients on the synthetic cases and the ones
given (real surfaces, absolute names), against the port's step that evaluates every vertex at once,
at 1 and 4 threads, and the one that takes them in turn (``STEP-PASS``).

``--defects <larmorx-freesurfer>``: the calls that crash FreeSurfer's official program or make it
use memory never written (FS-1140, FS-1478, FS-1479, FS-1553, FS-1554, FS-1559, FS-1560, FS-1868,
FS-1870, FS-1872, FS-1875): its status
and streams (run directly, never cached) against the port's with ``reproduce``, and the default's
error (``DEFECTS-PASS``).

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/prog.py --golden
    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/prog.py --unit
"""

from __future__ import annotations

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_place_surface"
#: official runs at once (each on one thread)
JOBS = 4
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
EXAMPLE = (REPO / "crates-freesurfer" / "target" / "release" / "examples"
           / "fs_place_surface_golden")  # fmt: skip


def example(*args: object) -> str:
    return subprocess.run(
        [EXAMPLE, *map(str, args)], check=True, capture_output=True, text=True, errors="replace"
    ).stdout


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def environment(ws: Path) -> dict[str, str]:
    exe = ws / FS_HOME / "bin" / PROGRAM
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C"}
    env.update(freesurfer_env())
    for k in ("DIAG", "DIAG_NO"):
        if k in env:
            raise SystemExit(f"refused: {k} is set")
    env["FS_DISABLE_LANG"] = "1"
    for line in example("env").splitlines():
        k, v = line.split("=", 1)
        env[k] = v
    return env


def fresh(root: Path) -> None:
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    example("inputs", root / "in")


def show(root: Path, k: str, theirs: str, ours: str) -> None:
    (root / f"{k}.official").write_text(theirs, encoding="utf-8")
    (root / f"{k}.port").write_text(ours, encoding="utf-8")


def official_answers(root: Path, d: Path, args: list[str], outs: list[str], env: dict[str, str],
                     exe: Path, repeat: int) -> int:  # fmt: skip
    """The different answers (status, masked streams, outputs) of `repeat` direct runs."""

    def once(i: int) -> tuple:
        p = root / f"again-{d.name}-{i}"
        shutil.copytree(d, p)
        done = subprocess.run([str(exe), *args], env=env, cwd=p, capture_output=True, check=False,
                              timeout=600)  # fmt: skip
        out = done.stdout.replace(str(exe).encode(), PROGRAM.encode()).replace(
            str(p).encode(), str(d).encode())  # fmt: skip
        (p / "o").write_bytes(out)
        (p / "e").write_bytes(done.stderr)
        text = example("mask", p / "o", p / "e")
        files = [example("digest", p / n) for n in outs]
        shutil.rmtree(p)
        return (status(done.returncode), text, *files)

    with ThreadPoolExecutor(JOBS) as pool:
        answers = set(pool.map(once, range(repeat)))
    return len(answers)


def golden(ws: Path, only: set[str] | None, which: str = "golden", repeat: int = 0) -> int:
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / which
    fresh(root)
    listed, command = {"golden": ("cases", "run"), "placed": ("placed-cases", "place")}[which]
    env = environment(ws)
    h = hashlib.sha256()
    bad = 0
    for line in example(listed).splitlines():
        k, args, outs = line.split("\t")
        if only and k not in only:
            continue
        args, outs = args.split(), outs.split()
        if "--debug-vertex" in args:
            raise SystemExit("refused: a diagnostic vertex on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        many = 1
        if repeat:
            exe = ws / FS_HOME / "bin" / PROGRAM
            many = official_answers(root, d, args, outs, env, exe, repeat)
        done = oracle_cache.run(
            [PROGRAM, *args],
            env=env,
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=600,
            runner=f"fs-place-surface-prog-{which}",
            inputs=sorted(p for p in d.rglob("*") if p.is_file()),
        )
        (root / "o").write_text(done.stdout, encoding="utf-8")
        (root / "e").write_text(done.stderr, encoding="utf-8")
        text = example("mask", root / "o", root / "e").rstrip("\n")
        rc = status(done.returncode)
        files = "".join(f"{n} {example('digest', d / n).strip()}\n" for n in outs)
        h.update(f"case {k} {rc}\n{text}\n{files}".encode())
        p = root / f"port-{k}"
        p.mkdir()
        ours = example(command, p, k, "reproduce").rstrip("\n")
        mine = "".join(f"{n} {example('digest', p / n).strip()}\n" for n in outs)
        same = (f"{rc}\n{text}", files) == (ours, mine) and many == 1
        bad += not same
        if not same:
            show(root, k, f"{rc}\n{text}\n{files}", f"{ours}\n{mine}")
        verdict = "SAME" if same else "DIFF" if many == 1 else f"VARIES ({many} answers)"
        print(f"case {k}: exit {rc} {verdict}: {' '.join(args)}", flush=True)
        shutil.rmtree(d)
        shutil.rmtree(p)
    if only is None:
        print(f"{which} OFFICIAL_SHA256 {h.hexdigest()}")
    print(f"{which.upper()}-PASS" if bad == 0 else f"{which.upper()}-FAIL {bad}")
    return 1 if bad else 0


def unit(ws: Path, only: set[str] | None, repeat: int) -> int:
    exe = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-place-surface" / "place_unit"
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / "unit"
    fresh(root)
    env = environment(ws)
    h = hashlib.sha256()
    bad = 0
    for line in example("unit-cases").splitlines():
        k, args, _ = line.split("\t")
        if only and k not in only:
            continue
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        # several identical runs: a case that uses memory never written (FS-1552) can match once
        # by chance, so one whose answer changes is no evidence and fails here
        answers = set()
        for _ in range(repeat):
            done = subprocess.run(
                [str(exe), *args.split()],
                env={**env, "PLACE_OUT": str(root / "lines")},
                cwd=d,
                capture_output=True,
                check=False,
                timeout=600,
            )
            answers.add((root / "lines").read_text() if (root / "lines").exists() else "")
        (root / "o").write_bytes(done.stdout.replace(str(exe).encode(), PROGRAM.encode()))
        (root / "e").write_bytes(done.stderr)
        text = example("unit-mask", root / "o", root / "e").rstrip("\n")
        lines = (root / "lines").read_text() if (root / "lines").exists() else ""
        (root / "lines").unlink(missing_ok=True)
        h.update(f"case {k}\n{lines}{text}\n".encode())
        p = root / f"port-{k}"
        p.mkdir()
        ours = example("unit", p, k, "reproduce").rstrip("\n")
        same = ours == f"{lines}{text}" and len(answers) == 1
        bad += not same
        if not same:
            show(root, k, f"{lines}{text}\n", f"{ours}\n")
        n = len(lines.splitlines()) // 24
        verdict = "SAME" if same else "DIFF" if len(answers) == 1 else "VARIES"
        print(f"unit {k}: exit {status(done.returncode)}, {n} positionings, {repeat} runs "
              f"{verdict}: {args}", flush=True)  # fmt: skip
        shutil.rmtree(d)
        shutil.rmtree(p)
    if only is None:
        print(f"unit UNIT_SHA256 {h.hexdigest()}")
    print("UNIT-PASS" if bad == 0 else f"UNIT-FAIL {bad}")
    return 1 if bad else 0


def step(ws: Path, more: list[str]) -> int:
    """FreeSurfer's time step (``step_unit``) against the port's, both ways and at 1 and 4 threads."""
    exe = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-place-surface" / "step_unit"
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / "step"
    fresh(root)
    env = environment(ws)
    h = hashlib.sha256()
    bad = 0
    listed = example("step-cases").splitlines()
    for k, line in enumerate(listed + more):
        args = line.split()
        run = lambda argv: subprocess.run(argv, env=env, cwd=root / "in", capture_output=True,  # noqa: E731
                                          text=True, check=True, timeout=1800)  # fmt: skip
        out = run([str(exe), *args]).stdout.splitlines(keepends=True)
        theirs = "".join(x for x in out if x.startswith("try "))
        if k < len(listed):
            h.update(f"case {k}\n{theirs}".encode())
        ours = {run([str(EXAMPLE), "step", "reproduce", t, how, *args]).stdout
                for t, how in (("1", "fast"), ("4", "fast"), ("1", "slow"))}  # fmt: skip
        counts = run([str(EXAMPLE), "step", "reproduce", "1", "fast", *args]).stderr.strip()
        same = ours == {theirs}
        bad += not same
        print(f"step {'SAME' if same else 'DIFF'}: {line}: {counts}", flush=True)
    print(f"step STEP_SHA256 {h.hexdigest()}")
    print("STEP-PASS" if bad == 0 else f"STEP-FAIL {bad}")
    return 1 if bad else 0


PLACE = "--adgws-in gw.dat --invol t1b.mgh --lh --i lh.bumpy --o lh.x --white --no-rip"
CRASHES = [
    "--mm-min-p-grey",
    "--mm-refine",
    "--mm-refine 1 t2",
    "--location-mov-len",
    "--n_averages",
    "--subiters",
    "--shrink",
    "--location-mov-len x --nope",
    "--thickness lh.cube lh.bumpy x y lh.t1",
    "--curv-map lh.cube 2 x lh.t2",
    "--white --adgws-in gw.dat --i lh.cube --o lh.x --lh",
    "--white --adgws-in gw.dat --i lh.cube --o lh.x --invol t1.mgh --seg aseg.mgh",
    "--white --adgws-in lh.cortex.label --i lh.cube --o lh.x --invol missing.mgh --lh",
    "--white --i lh.cube --o lh.x --invol t1.mgh",
    # relay 80: --fit's inputs, --tps' files and outputs, --mmvol without a segmentation
    "--fit lh.missing t1.mgh lh.cube 0 1 1 1 1 lh.x",
    "--fit lh.cube missing.mgh lh.cube 0 1 1 1 1 lh.x",
    "--fit lh.cube t1.mgh lh.cube 0 1 1 1 x lh.x",
    f"{PLACE} --tps 1 lh.cortex.label 2 1 1 60 1 1",
    f"{PLACE} --tps 1 nopoint.json 2 1 1 60 1 1",
    f"{PLACE} --tps 1 points.json 0 1 1 60 1 1",
    f"{PLACE} --tps -1 points.json 2 1 1 60 1 1",
    f"{PLACE} --tps 0 points.json 2 1 1 60 1 1 --tps-mask m.mgh",
    f"{PLACE} --tps 1 points.json 2 1 1 60 1 1 --tps-vector p.trk",
    f"{PLACE} --i lh.vgbumpy --white-surf lh.vgcube --repulse-surf lh.vgcube --mmvol t2.mgh T2",
    # relay 81: --mm-refine without volumes, without a segmentation, with a volume that is not there
    *(
        f"{PLACE} --i lh.vgbumpy --white-surf lh.vgsmall --repulse-surf lh.vgcube {a}"
        for a in (
            "--mm-refine 0",
            "--mm-refine 0 --seg aseg.mgh",
            "--mm-refine 1 t1 t1b.mgh",
            "--mm-refine 1 t2 t2.mgh",
            "--mm-refine 1 t2 missing.mgh --seg aseg.mgh",
            "--mm-refine 2 t2 t2.mgh flair missing.mgh --seg aseg.mgh",
            "--mm-refine 2 t1 missing.mgh flair flair.mgh --seg aseg.mgh",
        )
    ),
]


def defects(ws: Path, port: Path) -> int:
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / "defects"
    fresh(root)
    env = environment(ws)
    exe = ws / FS_HOME / "bin" / PROGRAM
    bad = 0

    def run(argv: list[str], cwd: Path, e: dict[str, str]) -> tuple[int, str]:
        p = subprocess.run(argv, env=e, cwd=cwd, capture_output=True, check=False, timeout=600)
        (root / "o").write_bytes(p.stdout.replace(str(exe).encode(), PROGRAM.encode()))
        (root / "e").write_bytes(p.stderr)
        return status(p.returncode), example("mask", root / "o", root / "e")

    def compare(name: str, args: list[str], cwd: Path, e: dict[str, str]) -> None:
        nonlocal bad
        theirs = run([str(exe), *args], cwd, e)
        call = [str(port), "--upstream-defects"]
        ours = run([*call, "reproduce", "freesurfer", PROGRAM, *args], cwd, e)
        fix = run([*call, "fix", "freesurfer", PROGRAM, *args], cwd, e)
        same = theirs == ours
        bad += not same
        last = [x for x in fix[1].splitlines() if x][-1:]
        print(f"{'SAME' if same else 'DIFF'} ({theirs[0]}; default {fix[0]}: "
              f"{last[0][:90] if last else ''}): {name}", flush=True)  # fmt: skip
        if not same:
            show(root, str(bad), f"{theirs[0]}\n{theirs[1]}", f"{ours[0]}\n{ours[1]}")

    for args in CRASHES:
        compare(args, args.split(), root / "in", env)
    # (every name absolute: a relative one in such a folder is the library's own abort, FS-249)
    # FS-1140: working folders of 1,999 and 2,000 bytes; FS-1560: --s paths of the same lengths
    base = "--white --adgws-in {d}/gw.dat --i {d}/lh.cube --o x --lh --invol {d}/t1.mgh --wm {d}/missing.mgh"
    for size in (1999, 2000):
        p = root / "deep"
        while len(str(p)) < size - 120:
            p = p / ("w" * 100)
        p = p / ("x" * (size - len(str(p)) - 1))
        p.mkdir(parents=True)
        compare(f"a working folder of {size} bytes",
                base.format(d=root / "in").split(), p, env)  # fmt: skip
        tail = "/subj/mri/brain.finalsurfs.mgz"
        sd = "." + "/." * ((size - len(tail) - 1) // 2)
        sd += "/" * (size - len(tail) - len(sd))
        compare(f"--s paths of {size} bytes", ["--white", "--adgws-in", "gw.dat", "--sd", sd,
                "--s", "subj", "lh", "missing", "out"], root / "in", env)  # fmt: skip
    print("DEFECTS-PASS" if bad == 0 else f"DEFECTS-FAIL {bad}")
    return 1 if bad else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--golden", action="store_true")
    ap.add_argument("--placed", action="store_true")
    ap.add_argument("--unit", action="store_true")
    ap.add_argument("--step", nargs="*", metavar="'<surface> <seed> <pinch> <tries> <step>'")
    ap.add_argument("--defects", type=Path, help="the port's larmorx-freesurfer")
    ap.add_argument(
        "--repeat",
        type=int,
        default=20,
        help="FreeSurfer's direct runs of each unit case and placement (0: the cached one only)",
    )
    ap.add_argument("--only", help="case numbers, comma-separated")
    a = ap.parse_args(argv)
    only = set(a.only.split(",")) if a.only else None
    ws = workspace()
    os.environ.pop("FSLDIR", None)
    code = 0
    if a.golden:
        code |= golden(ws, only)
    if a.placed:
        code |= golden(ws, only, "placed", a.repeat)
    if a.unit:
        code |= unit(ws, only, max(1, a.repeat))
    if a.step is not None:
        code |= step(ws, a.step)
    if a.defects:
        code |= defects(ws, a.defects.resolve())
    return code


if __name__ == "__main__":
    raise SystemExit(main())
