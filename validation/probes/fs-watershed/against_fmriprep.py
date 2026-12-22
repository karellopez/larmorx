# SPDX-License-Identifier: Apache-2.0
"""What the port's corrections do to the brain: masks of FreeSurfer, of the port and of fMRIPrep.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

For each recorded classic head: FreeSurfer's ``brainmask.auto.mgz`` (recorded), the port's with only
FS-1664 corrected (the example ``fs_watershed_unit`` with ``LARMORX_UPSTREAM_DEFECTS=reproduce
WS_OWN_MARKS=1``) and the port's default (``fix``), each compared with FreeSurfer's and with the
brain mask fMRIPrep 25.2.6 made of the same head by another method (ANTs'
``antsBrainExtraction``; ``oracles/fmriprep-25.2.6/<head>-noreconall``), brought to the head's
grid by the nearest voxel: Dice and the voxels on each side only.

    python -P validation/probes/fs-watershed/against_fmriprep.py <fs_watershed_unit> [<head>...]

Run it boxed; one line per head and mask.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np
from scipy.ndimage import affine_transform

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip


def dice(a: np.ndarray, b: np.ndarray) -> str:
    both = int((a & b).sum())
    total = int(a.sum()) + int(b.sum())
    return f"{2 * both / total:.4f} (+{int((a & ~b).sum())} -{int((b & ~a).sum())})"


def main() -> int:
    exe = Path(sys.argv[1]).resolve()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    gca = ws / FS_HOME / "average/RB_all_withskull_2020_01_02.gca"
    for head in sys.argv[2:] or HEADS:
        mri = next((ws / f"oracles/freesurfer-8.2.0/runs/{head}-classic/subjects").glob("sub*/mri"))
        ref = nb.load(mri / "brainmask.auto.mgz")
        fs = np.asarray(ref.dataobj) > 0
        anat = ws / f"oracles/fmriprep-25.2.6/{head}-noreconall/out"
        fp = next(
            p for p in anat.glob("sub-*/**/anat/*desc-brain_mask.nii.gz") if "space-" not in p.name
        )
        im = nb.load(fp)
        m = np.linalg.inv(im.affine) @ ref.affine
        ants = affine_transform(np.asarray(im.dataobj).astype(np.uint8), m[:3, :3], m[:3, 3],
                                output_shape=fs.shape, order=0) > 0  # fmt: skip
        print(f"{head} FreeSurfer: against fMRIPrep {dice(fs, ants)}; {int(fs.sum())} voxels")
        for name, extra in (
            ("FS-1664 alone", {"LARMORX_UPSTREAM_DEFECTS": "reproduce", "WS_OWN_MARKS": "1"}),
            ("the default", {}),
        ):
            with tempfile.TemporaryDirectory() as d:
                (Path(d) / "transforms").mkdir()
                for f in ("T1.mgz", "transforms/talairach_with_skull.lta"):
                    shutil.copyfile(mri / f, Path(d) / f)
                env = {**os.environ, **freesurfer_env(), "WS_TIME": "1", "WS_THREADS": "4"}
                env.pop("LARMORX_UPSTREAM_DEFECTS", None)
                p = subprocess.run(
                    [exe, "-T1", "-brain_atlas", gca, "transforms/talairach_with_skull.lta", "T1.mgz",
                     "o.mgz"],
                    cwd=d, env={**env, **extra}, capture_output=True, text=True,
                )  # fmt: skip
                if p.returncode != 0:
                    print(p.stderr[-400:])
                out = np.asarray(nb.load(Path(d) / "o.mgz").dataobj) > 0
                ids = sorted({w for w in p.stderr.split() if w.startswith("FS-1")})
                print(f"{head} {name}: against FreeSurfer {dice(out, fs)}; against fMRIPrep "
                      f"{dice(out, ants)}; notices {' '.join(ids)}", flush=True)  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
