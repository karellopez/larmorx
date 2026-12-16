# SPDX-License-Identifier: Apache-2.0
"""mri_tessellate as a whole program: FreeSurfer 8.2.0's official binary against the port, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

``--golden``: the official program (``$FREESURFER_HOME/bin/mri_tessellate``, run by name through
the oracle-output cache at one thread) on the golden cases' inputs (written by the port's example
``fs_tessellate_golden``: 32^3 volumes), hashed as ``tests/mri_tessellate_golden.rs`` hashes the
port's run (standard output and standard error, masked as the test masks them, and each output's
digest); prints the value to record. Each case runs in a copy of the inputs of its own; every
file of the copy is an input of the cache's key. A case with a diagnostic setting (``-diag``) is
refused: the official program's licence check prints the licence file from a diagnostic level of 1.

``--extra <larmorx-freesurfer>``: cases the golden test cannot hold, the official program and the
port (``reproduce``) side by side, each case's exit status, masked streams and outputs' digests
compared: an output name of 1,100 bytes (FS-1395), a slice of 2,048 x 2,048 voxels (FS-1340),
``FS_GII=.gii`` on recon-all's call (the library's tessellation, a GIFTI file), ``-new`` with
``FS_GII=.gii`` and ``-no-new``.

    python -P validation/probes/fs-tessellate/prog.py --golden
    python -P validation/probes/fs-tessellate/prog.py --extra <larmorx-freesurfer>
"""

from __future__ import annotations

import argparse
import gzip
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
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer")
#: Never a diagnostic setting on the official program.
DIAG_ARG = re.compile(r"^--?diag", re.I)
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def build(jobs: int, *what: str) -> None:
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", *what, "-j", str(jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )


def golden(ws: Path, env: dict[str, str], jobs: int) -> int:
    """The golden cases (``tests/mri_tessellate_golden.rs``): the official program on the port's inputs,
    hashed as the test hashes the port's run; prints the value to record."""
    build(jobs, "-p", "larmorx-freesurfer-topology", "--example", "fs_tessellate_golden")
    ex = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_tessellate_golden"
    root = ws / "oracles" / "inputs" / "fs-tessellate-prog" / "golden"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    subprocess.run([ex, "inputs", root / "in"], check=True)
    lines = subprocess.run([ex, "cases"], check=True, capture_output=True, text=True).stdout
    h = hashlib.sha256()
    for line in lines.splitlines():
        k, args, outs = line.split("\t")
        if any(DIAG_ARG.match(w) for w in args.split()):
            raise SystemExit(f"case {k}: a diagnostic setting on the official program")
        d = root / f"case-{k}"
        shutil.copytree(root / "in", d)
        given = sorted(p for p in d.rglob("*") if p.is_file())
        case_env = dict(env)
        done = oracle_cache.run(
            ["mri_tessellate", *args.split()],
            env=case_env,
            cwd=d,
            outputs=[d],
            policy=POLICY,
            timeout=600,
            runner="fs-tessellate-prog-golden",
            inputs=given,
        )
        (root / f"stdout-{k}.txt").write_text(done.stdout, encoding="utf-8")
        (root / f"stderr-{k}.txt").write_text(done.stderr, encoding="utf-8")
        text = subprocess.run(
            [ex, "mask", root / f"stdout-{k}.txt", root / f"stderr-{k}.txt"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.rstrip("\n")
        h.update(f"case {k} {status(done.returncode)}\n{text}\n".encode())
        for name in outs.split():
            dig = subprocess.run(
                [ex, "digest", d / name], check=True, capture_output=True, text=True
            )
            h.update(f"{name} {dig.stdout.strip()}\n".encode())
        print(f"case {k}: exit {status(done.returncode)}, {outs}", flush=True)
    print(f"golden OFFICIAL_SHA256 {h.hexdigest()}")
    return 0


def extra(ws: Path, env: dict[str, str], port: Path) -> int:
    """The cases the golden test cannot hold: the official program and the port (``reproduce``)
    side by side; each case's status, masked streams and outputs' digests compared."""
    root = ws / "oracles" / "inputs" / "fs-tessellate-prog" / "extra"
    if root.exists():
        shutil.rmtree(root)
    (root / "in").mkdir(parents=True)
    ex = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_tessellate_golden"
    subprocess.run([ex, "inputs", root / "in"], check=True)
    # a 2,048 x 2,048 x 1 byte volume (its header from the golden filled volume's)
    big = root / "in" / "big.mgh"
    hdr = bytearray(gzip.decompress((root / "in" / "filled.mgz").read_bytes())[:284])
    struct.pack_into(">4i", hdr, 4, 2048, 2048, 1, 1)
    big.write_bytes(bytes(hdr) + bytes(2048 * 2048))
    long_name = "lh." + "x" * 1097
    cases = [
        ("longname", ["filled.mgz", "255", long_name], {}, []),
        ("bigslice", ["big.mgh", "255", "lh.big"], {}, ["lh.big"]),
        ("fsgii", ["filled.mgz", "255", "lh.orig.nofix"], {"FS_GII": ".gii"},
         ["lh.orig.nofix", "lh.orig.nofix.gii"]),
        ("nonew", ["-no-new", "filled.mgz", "255", "lh.orig.nofix"], {"FS_GII": ".gii"},
         ["lh.orig.nofix", "lh.orig.nofix.gii"]),
    ]  # fmt: skip
    bad = 0
    for name, args, vars_, outs in cases:
        got = {}
        for side in ("fs", "port"):
            d = root / f"{name}-{side}"
            shutil.copytree(root / "in", d)
            e = dict(env)
            e.update(vars_)
            if side == "fs":
                done = oracle_cache.run(
                    ["mri_tessellate", *args],
                    env=e,
                    cwd=d,
                    outputs=[d],
                    policy=POLICY,
                    timeout=600,
                    runner="fs-tessellate-prog-extra",
                    inputs=sorted(p for p in d.rglob("*") if p.is_file()),
                )
                rc, out, err = status(done.returncode), done.stdout, done.stderr
            else:
                p = subprocess.run(
                    [str(port), "--n-threads", "1", "--upstream-defects", "reproduce",
                     "freesurfer", "mri_tessellate", *args],
                    env=e, cwd=d, capture_output=True, text=True, timeout=600,
                )  # fmt: skip
                rc, out, err = status(p.returncode), p.stdout, p.stderr
            (root / f"{name}-{side}.out").write_text(out, encoding="utf-8")
            (root / f"{name}-{side}.err").write_text(err, encoding="utf-8")
            text = subprocess.run(
                [ex, "mask", root / f"{name}-{side}.out", root / f"{name}-{side}.err"],
                check=True, capture_output=True, text=True,
            ).stdout  # fmt: skip
            digs = [
                subprocess.run([ex, "digest", d / o], check=True, capture_output=True,
                               text=True).stdout.strip()
                for o in outs
            ]  # fmt: skip
            got[side] = (rc, text, digs)
        same = got["fs"] == got["port"]
        bad += not same
        print(
            f"{name}: {'SAME' if same else 'DIFF'} (official exit {got['fs'][0]}, port {got['port'][0]})"
        )
        if not same:
            print(f"  official {got['fs']}\n  port     {got['port']}")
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
    exe = ws / FS_HOME / "bin" / "mri_tessellate"
    genv = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
            "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    genv.update(freesurfer_env())
    if a.extra:
        build(a.jobs, "-p", "larmorx-freesurfer-topology", "--example", "fs_tessellate_golden")
        return extra(ws, genv, a.extra)
    if not a.golden:
        raise SystemExit("use --golden or --extra <larmorx-freesurfer>")
    return golden(ws, genv, a.jobs)


if __name__ == "__main__":
    raise SystemExit(main())
