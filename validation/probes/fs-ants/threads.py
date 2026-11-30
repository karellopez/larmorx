# SPDX-License-Identifier: Apache-2.0
"""The thread counts of AntsN4BiasFieldCorrectionFs and AntsDenoiseImageFs: whether FreeSurfer's
output depends on them (FS-1332), and the speed of both sides at the same count.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica; the official programs are run as
black boxes).

On a recorded head's ``orig.mgz`` (``mri_nu_correct.mni``'s N4 call with a ``float`` output, every
bit of the corrected values) the official program is run with ``--threads-nondetermistic`` 1, 4
(twice), 8 (twice), and the port with the same option and ``reproduce``: the outputs' SHA-256,
and per pair of outputs the voxels that differ and the largest difference; each run's wall time
and peak (``/usr/bin/time``). The denoiser (``-i brain.mgz``) runs on one thread on both sides
(FreeSurfer sets ITK's threads to 1): its times at 1 against 1. Every run is fresh (no cache: the
times are the point), one at a time, on a quiet machine.

    python -P validation/probes/fs-ants/threads.py [--head ds000005-sub-01] [--json out.json]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

CLI = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"
SUBJECT = {
    "ds000005-sub-01": "sub-01",
    "ds000228-sub-pixar008": "sub-pixar008",
    "ds005454-sub-16": "sub-16",
}
FIXED = {"LC_ALL": "C", "LANG": "C", "USER": "probe", "TZ": "UTC0"}


def timed(cmd: list[str], env: dict[str, str], d: Path) -> dict:
    t0 = time.monotonic()
    done = subprocess.run(
        ["/usr/bin/time", "-f", "PEAK_KIB %M", *cmd], env=env, cwd=d, capture_output=True
    )
    err = done.stderr.decode("utf-8", "replace")
    peak = re.search(r"PEAK_KIB (\d+)", err)
    return {
        "status": done.returncode,
        "seconds": round(time.monotonic() - t0, 2),
        "peak_mib": round(int(peak.group(1)) / 1024, 1) if peak else None,
    }


def voxels(path: Path) -> np.ndarray:
    import nibabel as nib

    return np.asarray(nib.load(str(path)).dataobj, dtype=np.float32)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--head", default="ds000005-sub-01")
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    mri = ws / "oracles" / "freesurfer-8.2.0" / "runs" / f"{a.head}-v8" / "subjects"
    mri = mri / SUBJECT[a.head] / "mri"
    root = ws / "oracles" / "inputs" / "fs-ants" / "threads" / a.head
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True)
    shutil.copyfile(mri / "orig.mgz", root / "orig.mgz")
    shutil.copyfile(mri / "brain.mgz", root / "brain.mgz")
    off_env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "FS_DISABLE_LANG": "1", **FIXED,
               **freesurfer_env()}  # fmt: skip
    port_env = {"PATH": "/usr/bin:/bin", **FIXED}
    runs = []
    for side, n, rep in [("official", 1, 0), ("port", 1, 0), ("official", 4, 0),
                         ("official", 4, 1), ("port", 4, 0), ("official", 8, 0),
                         ("official", 8, 1), ("port", 8, 0)]:  # fmt: skip
        out = f"n4-{side}-{n}-{rep}.mgz"
        args = ["-i", "orig.mgz", "-o", out, "--threads-nondetermistic", str(n)]
        if side == "official":
            r = timed(["AntsN4BiasFieldCorrectionFs", *args], {**off_env,
                      "OMP_NUM_THREADS": str(n)}, root)  # fmt: skip
        else:
            r = timed([str(CLI), "--upstream-defects", "reproduce", "freesurfer",
                       "AntsN4BiasFieldCorrectionFs", *args], port_env, root)  # fmt: skip
        r.update(program="n4", side=side, threads=n, repeat=rep, output=out,
                 sha256=hashlib.sha256((root / out).read_bytes()).hexdigest())  # fmt: skip
        runs.append(r)
        print(json.dumps(r), flush=True)
    for side in ("official", "port"):
        out = f"dn-{side}.mgz"
        args = ["-i", "brain.mgz", "-o", out]
        if side == "official":
            r = timed(["AntsDenoiseImageFs", *args], {**off_env, "OMP_NUM_THREADS": "1"}, root)
        else:
            r = timed([str(CLI), "--n-threads", "1", "--upstream-defects", "reproduce",
                       "freesurfer", "AntsDenoiseImageFs", *args], port_env, root)  # fmt: skip
        r.update(program="denoise", side=side, threads=1, repeat=0, output=out,
                 sha256=hashlib.sha256((root / out).read_bytes()).hexdigest())  # fmt: skip
        runs.append(r)
        print(json.dumps(r), flush=True)
    base = voxels(root / "n4-official-1-0.mgz")
    pairs = []
    for r in runs:
        if r["program"] != "n4" or r["output"] == "n4-official-1-0.mgz":
            continue
        v = voxels(root / r["output"])
        diff = np.abs(v.astype(np.float64) - base.astype(np.float64))
        pairs.append({"output": r["output"], "against": "n4-official-1-0.mgz",
                      "voxels_differ": int((v != base).sum()), "voxels": int(v.size),
                      "max_abs_diff": float(diff.max())})  # fmt: skip
    summary = {"head": a.head, "runs": runs, "pairs": pairs}
    print(json.dumps(pairs, indent=1))
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
