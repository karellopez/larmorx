# SPDX-License-Identifier: Apache-2.0
"""How far mris_register's result moves when its input moves by one last bit.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all's call on a recorded hemisphere with the port's ``reproduce`` mode (FreeSurfer's result bit
for bit on the unchanged input: ``replay.py``), the input sphere's coordinates each moved to the next
``float`` up or down at random (``--seeds``); the distance of each result from the recorded
``?h.sphere.reg``, vertex by vertex. This is the program's own spread, with which the port's default
mode (correctly rounded functions) and a clean room's result are compared.

    boxed.sh 8 python -P validation/probes/fs-register/spread.py <larmorx-freesurfer> --run ds000228-sub-pixar008-classic --hemi rh --seeds 2 --jobs 2
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel.freesurfer as nfs
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402


def moved(src: Path, dst: Path, seed: int) -> None:
    """``src`` (a triangle file) with each coordinate one ``float`` up or down."""
    b = bytearray(src.read_bytes())
    at = b.index(b"\n\n") + 2
    n = int.from_bytes(b[at : at + 4], "big")
    xyz = np.frombuffer(bytes(b[at + 8 : at + 8 + 12 * n]), ">f4").astype(np.float32)
    up = np.random.default_rng(seed).integers(0, 2, xyz.size) == 1
    new = np.where(
        up, np.nextafter(xyz, np.float32(np.inf)), np.nextafter(xyz, np.float32(-np.inf))
    )
    b[at + 8 : at + 8 + 12 * n] = new.astype(">f4").tobytes()
    dst.write_bytes(bytes(b))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port", type=Path)
    ap.add_argument("--run", required=True)
    ap.add_argument("--hemi", default="lh")
    ap.add_argument("--seeds", type=int, default=2)
    ap.add_argument("--jobs", type=int, default=1)
    ap.add_argument("--threads", type=int, default=1)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    run = ws / "oracles/freesurfer-8.2.0/runs" / a.run
    surf = next(s for s in run.glob("subjects/*/surf") if "fsaverage" not in str(s))
    atlas = ws / FS_HOME / f"average/{a.hemi}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
    env = {"PATH": "/usr/bin:/bin", "HOME": os.environ["HOME"], **freesurfer_env()}
    rec = nfs.read_geometry(str(surf / f"{a.hemi}.sphere.reg"))[0]

    def one(seed: int) -> str:
        with tempfile.TemporaryDirectory() as t:
            d = Path(t)
            for name in ("sulc", "smoothwm"):
                shutil.copy(surf / f"{a.hemi}.{name}", d)
            moved(surf / f"{a.hemi}.sphere", d / f"{a.hemi}.sphere", seed)
            out = d / f"{a.hemi}.sphere.reg"
            r = subprocess.run(
                [str(a.port.resolve()), "--upstream-defects", "reproduce", "freesurfer",
                 "mris_register", "-curv", "-threads", str(a.threads), str(d / f"{a.hemi}.sphere"),
                 str(atlas), str(out)],
                env=env, capture_output=True, check=False)  # fmt: skip
            if r.returncode:
                return f"seed {seed}: status {r.returncode}"
            far = np.linalg.norm(nfs.read_geometry(str(out))[0] - rec, axis=1)
            return (f"{a.run} {a.hemi} seed {seed}: {int((far > 0).sum())} of {len(far)} vertices moved, "
                    f"mean {far.mean():.4g}, 99 % within {np.percentile(far, 99):.4g}, at most {far.max():.4g} mm")  # fmt: skip

    with ThreadPoolExecutor(a.jobs) as pool:
        for line in pool.map(one, range(1, a.seeds + 1)):
            print(line, flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
