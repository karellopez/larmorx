# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface on small synthetic inputs: FreeSurfer 8.2.0 against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: FreeSurfer's official program (through the oracle-output cache, one thread) on the
golden cases that end before the positioning (the map modes, the preprocessed volume, the checks,
the failures), on the inputs the port's example ``fs_place_surface_golden`` writes, hashed as
``tests/mris_place_surface_golden.rs`` hashes the port's run: prints the value to record; each
case also run by the port (``reproduce``) and compared (``GOLDEN-PASS``).

``--unit``: FreeSurfer's program with its positioning replaced by digests of the surface it would
receive (``place_unit``, built by build_unit.sh: run directly, it is this folder's own harness) on
the unit cases, the same way (``UNIT-PASS``).

A case whose official run a signal ends (a defect that crashes) is compared by its status only
where the port reproduces the crash with other text lost; each such case says so.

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
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_place_surface"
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


def golden(ws: Path, only: set[str] | None) -> int:
    root = ws / "oracles" / "inputs" / "fs-place-surface-prog" / "golden"
    fresh(root)
    env = environment(ws)
    h = hashlib.sha256()
    bad = 0
    for line in example("cases").splitlines():
        k, args, outs = line.split("\t")
        if only and k not in only:
            continue
        args, outs = args.split(), outs.split()
        if "--debug-vertex" in args:
            raise SystemExit("refused: a diagnostic vertex on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        done = oracle_cache.run(
            [PROGRAM, *args],
            env=env,
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=600,
            runner="fs-place-surface-prog-golden",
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
        ours = example("run", p, k, "reproduce").rstrip("\n")
        mine = "".join(f"{n} {example('digest', p / n).strip()}\n" for n in outs)
        same = (f"{rc}\n{text}", files) == (ours, mine)
        bad += not same
        if not same:
            show(root, k, f"{rc}\n{text}\n{files}", f"{ours}\n{mine}")
        print(f"case {k}: exit {rc} {'SAME' if same else 'DIFF'}: {' '.join(args)}", flush=True)
        shutil.rmtree(d)
        shutil.rmtree(p)
    if only is None:
        print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    print("GOLDEN-PASS" if bad == 0 else f"GOLDEN-FAIL {bad}")
    return 1 if bad else 0


def unit(ws: Path, only: set[str] | None) -> int:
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
        done = subprocess.run(
            [str(exe), *args.split()],
            env={**env, "PLACE_OUT": str(root / "lines")},
            cwd=d,
            capture_output=True,
            check=False,
            timeout=600,
        )
        (root / "o").write_bytes(done.stdout.replace(str(exe).encode(), PROGRAM.encode()))
        (root / "e").write_bytes(done.stderr)
        text = example("unit-mask", root / "o", root / "e").rstrip("\n")
        lines = (root / "lines").read_text() if (root / "lines").exists() else ""
        (root / "lines").unlink(missing_ok=True)
        h.update(f"case {k}\n{lines}{text}\n".encode())
        p = root / f"port-{k}"
        p.mkdir()
        ours = example("unit", p, k, "reproduce").rstrip("\n")
        same = ours == f"{lines}{text}"
        bad += not same
        if not same:
            show(root, k, f"{lines}{text}\n", f"{ours}\n")
        n = len(lines.splitlines()) // 24
        print(f"unit {k}: exit {status(done.returncode)}, {n} positionings "
              f"{'SAME' if same else 'DIFF'}: {args}", flush=True)  # fmt: skip
        shutil.rmtree(d)
        shutil.rmtree(p)
    if only is None:
        print(f"unit UNIT_SHA256 {h.hexdigest()}")
    print("UNIT-PASS" if bad == 0 else f"UNIT-FAIL {bad}")
    return 1 if bad else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--golden", action="store_true")
    ap.add_argument("--unit", action="store_true")
    ap.add_argument("--only", help="case numbers, comma-separated")
    a = ap.parse_args(argv)
    only = set(a.only.split(",")) if a.only else None
    ws = workspace()
    os.environ.pop("FSLDIR", None)
    code = 0
    if a.golden:
        code |= golden(ws, only)
    if a.unit:
        code |= unit(ws, only)
    return code


if __name__ == "__main__":
    raise SystemExit(main())
