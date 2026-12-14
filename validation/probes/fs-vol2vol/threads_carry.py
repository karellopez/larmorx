# SPDX-License-Identifier: Apache-2.0
"""MRIvol2Vol's per-thread value vectors: FreeSurfer 8.2.0's mri_vol2vol and the port at 1, 2, 4
and 8 threads on sources its samplers refuse.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica). Relay 62 of track C.

FreeSurfer's resampling loop runs on OpenMP's threads with one value vector per thread (zeroed
once); a voxel whose sampler refuses the source's type leaves the vector as that thread's previous
voxel left it, so the output could depend on the thread count. This probe writes a small MGH
volume of type ``MRI_TENSOR`` (nine float frames; neither the trilinear nor the sinc sampler reads
the type) and a float template of the same geometry, then runs ``mri_vol2vol --regheader`` with
``--interp trilin`` and ``--interp sinc 3`` at ``OMP_NUM_THREADS`` 1, 2, 4 and 8 (the official
program through the oracle-output cache, one policy per count; the sinc calls never cached: the
sampler leaves a value never written) and the port with ``--n-threads`` 1, 2, 4, 8 in both modes.
It prints, per call and side, the SHA-256 of the output's voxels, how many are not 0 and the exit
status: the numbers behind ``docs/findings/freesurfer-mri-vol2vol.md`` §7.

    export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-vol2vol/threads_carry.py \\
        --port crates-freesurfer/target/release/larmorx-freesurfer
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import random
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

DIMS = (6, 5, 4)
COUNTS = (1, 2, 4, 8)


def mgh(path: Path, mtype: int, frames: list[list[float]]) -> None:
    """An MGH volume (big-endian floats) of DIMS, 1 mm voxels, the default direction cosines."""
    w, h, d = DIMS
    head = struct.pack(">7ih", 1, w, h, d, len(frames), mtype, 0, 1)
    head += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    head += b"\0" * (284 - len(head))
    data = b"".join(struct.pack(f">{len(f)}f", *f) for f in frames)
    with gzip.open(path, "wb") as fh:
        fh.write(head + data)


def voxels(path: Path) -> tuple[str, int]:
    """The SHA-256 of an MGH output's voxels and how many are not 0 (floats)."""
    with gzip.open(path) as fh:
        raw = fh.read()
    w, h, d, nf, ty = struct.unpack(">5i", raw[4:24])
    n = w * h * d * nf
    vals = struct.unpack(f">{n}f", raw[284 : 284 + 4 * n]) if ty == 3 else ()
    return hashlib.sha256(raw[284 : 284 + 4 * n]).hexdigest()[:16], sum(v != 0 for v in vals)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", type=lambda s: Path(s).resolve(), required=True)
    a = ap.parse_args(argv)
    ws = workspace()
    exe = ws / FS_HOME / "bin" / "mri_vol2vol"
    work = ws / "oracles" / "inputs" / "fs-vol2vol-threads"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    rng = random.Random(62)
    n = DIMS[0] * DIMS[1] * DIMS[2]
    mgh(work / "tensor.mgz", 6, [[rng.uniform(1, 100) for _ in range(n)] for _ in range(9)])
    mgh(work / "targ.mgz", 3, [[0.0] * n])
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "FS_DISABLE_LANG": "1", "USER": "probe", "SUBJECTS_DIR": str(work),
           **freesurfer_env()}  # fmt: skip
    for interp in (["trilin"], ["sinc", "3"]):
        args = ["--mov", str(work / "tensor.mgz"), "--targ", str(work / "targ.mgz"),
                "--regheader", "--interp", *interp, "--o", "out.mgz"]  # fmt: skip
        name = interp[0]
        for count in COUNTS:
            d = work / f"{name}-fs-{count}"
            d.mkdir()
            policy = oracle_cache.Policy(threads=count, family="freesurfer", formats="freesurfer")
            if name == "sinc":
                policy = policy.but_never("the sinc sampler leaves its value never written")
            done = oracle_cache.run([exe.name, *args], env={**env, "OMP_NUM_THREADS": str(count)},
                                    cwd=d, outputs=[d], policy=policy, timeout=300,
                                    runner="fs-vol2vol-threads")  # fmt: skip
            errs = done.stderr.count("unsupported type")
            print(name, "official", count, done.returncode, *voxels(d / "out.mgz"), errs,
                  flush=True)  # fmt: skip
            for mode in ("reproduce", "fix"):
                d = work / f"{name}-{mode}-{count}"
                d.mkdir()
                p = subprocess.run([str(a.port), "--n-threads", str(count), "--upstream-defects",
                                    mode, "freesurfer", "mri_vol2vol", *args], env=env, cwd=d,
                                   capture_output=True, text=True, timeout=300,
                                   check=False)  # fmt: skip
                errs = p.stderr.count("unsupported type")
                print(name, mode, count, p.returncode, *voxels(d / "out.mgz"), errs, flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
