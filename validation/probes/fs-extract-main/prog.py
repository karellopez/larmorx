# SPDX-License-Identifier: Apache-2.0
"""mris_extract_main_component as a whole program: FreeSurfer 8.2.0's official binary against the port.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mris_extract_main_component``, run by
name through the oracle-output cache at one thread) on the golden cases' inputs (written by the
port's example ``fs_extract_main_golden``), hashed as ``tests/mris_extract_main_component_golden.rs``
hashes the port's run; prints the value to record. Each case runs in a copy of the inputs of its
own; every file of the copy is an input of the cache's key.

``--extra <larmorx-freesurfer>``: cases the golden test cannot hold, the official program and the
port (``--upstream-defects reproduce``, and the default where it differs) side by side, each
case's exit status, masked streams and outputs' digests compared: 32,770 components (FS-1397:
the 32,768th on no longer fit FreeSurfer's marks; the largest last), coordinates that are NaNs
(built from their bits: the reader stops at the first, with the program's name in its error), an
output name of 1,100 bytes, ``FS_GII=.gii``.

    python -P validation/probes/fs-extract-main/prog.py --golden
    python -P validation/probes/fs-extract-main/prog.py --extra <larmorx-freesurfer>
"""

from __future__ import annotations

import argparse
import hashlib
import os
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
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PROGRAM = "mris_extract_main_component"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_extract_main_golden"


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-topology", "--example",
         "fs_extract_main_golden", "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip


def official(args: list[str], env: dict[str, str], d: Path, runner: str):
    return oracle_cache.run(
        [PROGRAM, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=POLICY,
        timeout=3600,
        runner=runner,
        inputs=sorted(p for p in d.rglob("*") if p.is_file()),
    )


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
    root = ws / "oracles" / "inputs" / "fs-extract-main-prog" / "golden"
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
        done = official(args.split(), dict(env), d, "fs-extract-main-prog-golden")
        text = masked(root, f"case-{k}", done.stdout, done.stderr).rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        for name in outs.split():
            h.update(f"{name} {digest(d / name)}\n".encode())
        print(f"case {k}: exit {status(done.returncode)}, {outs}", flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    return 0


def triangle_file(verts: list[tuple], faces: list[tuple]) -> bytes:
    """A binary triangle file without tags; a coordinate given as ``("bits", n)`` is the float of
    those bits (NaNs built from their bits, never through a conversion)."""
    b = bytearray(b"\xff\xff\xfe")
    b += b"created by probe on Mon Dec 14 12:00:00 2026\n\n"
    b += struct.pack(">ii", len(verts), len(faces))
    for v in verts:
        for c in v:
            if isinstance(c, tuple):
                b += struct.pack(">I", c[1])
            else:
                b += struct.pack(">f", float(c))
    for f in faces:
        b += struct.pack(">iii", *f)
    return bytes(b)


TETRA = [(0, 2, 1), (0, 1, 3), (0, 3, 2), (1, 2, 3)]
OCTA = [(0, 2, 1), (0, 3, 2), (0, 4, 3), (0, 1, 4), (5, 1, 2), (5, 2, 3), (5, 3, 4), (5, 4, 1)]


def many_components(n: int) -> bytes:
    """``n`` tetrahedra on a grid, then an octahedron (6 vertices: the largest component, last)."""
    verts, faces = [], []
    for k in range(n):
        x, y = (k % 200) * 4, (k // 200) * 4
        base = len(verts)
        verts += [(x, y, 0), (x + 1, y, 0), (x, y + 1, 0), (x, y, 1)]
        faces += [(base + a, base + b, base + c) for a, b, c in TETRA]
    base = len(verts)
    verts += [(0, 0, 10), (2, 0, 8), (0, 2, 8), (-2, 0, 8), (0, -2, 8), (0, 0, 6)]
    faces += [(base + a, base + b, base + c) for a, b, c in OCTA]
    return triangle_file(verts, faces)


def nan_components() -> bytes:
    """Three tetrahedra, one vertex of each with a coordinate that is a NaN: quiet positive
    (0x7fc00000), quiet negative (0xffc00000), signalling (0x7fa00000)."""
    verts, faces = [], []
    for k, bits in enumerate((0x7FC00000, 0xFFC00000, 0x7FA00000)):
        x = 10 * k
        base = len(verts)
        verts += [(x, 0, 0), (x + 1, ("bits", bits), 0), (x, 1, 0), (x, 0, 1)]
        faces += [(base + a, base + b, base + c) for a, b, c in TETRA]
    return triangle_file(verts, faces)


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The cases the golden test cannot hold: the official program and the port side by side."""
    root = ws / "oracles" / "inputs" / "fs-extract-main-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([EXAMPLE, "inputs", root / "in"], check=True)
    (root / "in" / "many.surf").write_bytes(many_components(32_769))
    (root / "in" / "nan.surf").write_bytes(nan_components())
    long_name = "lh." + "x" * 1097
    # name, arguments, environment, outputs, whether the default differs from reproduce
    cases = [
        ("many", ["many.surf", "many.main"], {}, ["many.main"], True),
        ("nan", ["nan.surf", "nan.main"], {}, ["nan.main"], False),
        ("longname", ["lh.pieces.nofix", long_name], {}, [], False),
        ("fsgii", ["lh.pieces.nofix", "lh.main"], {"FS_GII": ".gii"},
         ["lh.main", "lh.main.gii"], False),
    ]  # fmt: skip
    bad = 0
    for name, args, vars_, outs, differs in cases:
        got = {}
        for side in ("fs", "port", "fix"):
            if side == "fix" and not differs:
                continue
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            e = dict(env)
            e.update(vars_)
            if side == "fs":
                done = official(args, e, d, "fs-extract-main-prog-extra")
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                mode = "reproduce" if side == "port" else "fix"
                p = subprocess.run(
                    [str(port), "--n-threads", "1", "--upstream-defects", mode, "freesurfer",
                     PROGRAM, *args],
                    env=e, cwd=d, capture_output=True, text=True, timeout=3600,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            got[side] = (
                rc,
                masked(root, f"{name}-{side}", out, err),
                [digest(d / o) for o in outs],
            )
        same = got["fs"] == got["port"]
        bad += not same
        lines = got["fs"][1].count("\n")
        print(f"{name}: {'SAME' if same else 'DIFF'} (official exit {got['fs'][0]}, port "
              f"{got['port'][0]}; {lines} lines)")  # fmt: skip
        if not same:
            print(f"  official {got['fs'][0]} {got['fs'][2]}\n  port     {got['port'][0]} "
                  f"{got['port'][2]}")  # fmt: skip
        if differs:
            fx = got["fix"]
            print(f"{name} (default): exit {fx[0]}, outputs {'as reproduce' if fx[2] == got['port'][2] else 'differ'}; "
                  f"{fx[1].count(chr(10))} lines; " + " | ".join(
                      ln for ln in fx[1].splitlines() if "components have been found" in ln
                      or "keeping component" in ln))  # fmt: skip
    print("EXTRA-PASS" if bad == 0 else f"EXTRA-FAIL {bad}")
    return 1 if bad else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--golden", action="store_true", help="the golden cases' official value")
    ap.add_argument("--extra", type=Path, help="the port's larmorx-freesurfer for the extra cases")
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / PROGRAM
    genv = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    build(a.jobs)
    if a.extra:
        return extra(ws, genv, a.extra)
    if not a.golden:
        raise SystemExit("use --golden or --extra <larmorx-freesurfer>")
    return golden(ws, genv)


if __name__ == "__main__":
    raise SystemExit(main())
