# SPDX-License-Identifier: Apache-2.0
"""What MSM alone changes on fsLR, and what is left between the ``larmorprepx`` command and fMRIPrep without it.

    LARMORX_FMRIPREP_RUNS=.../fmriprep-25.2.6-yardstick python -P without_msm.py RUN OUTPUT_FOLDER

The recorded runs refine the way to fsLR by the folds with ``msm``; larmorprepx's way is fMRIPrep's ``--no-msm``. Here fMRIPrep's
own surfaces and volumes go to fsLR once more by its own sphere of before MSM (``desc-reg``, which it writes too). Three things are
then compared: fMRIPrep's record (with MSM), the same without MSM, and the command's files. What lies between the last two is not MSM's.
"""

import sys
import tempfile
from pathlib import Path

import numpy as np
from larmorx_validation.prep import bold_steps, surface_steps
from larmorx_validation.prep.record import Recorded

from larmorx.pipelines.larmorprepx import _cifti, _gifti, grayordinates, surfaces
from larmorx.pipelines.larmorprepx.settings import Settings


def points(path: Path) -> np.ndarray:
    return np.asarray(_gifti.read(path).arrays[0].data, dtype=np.float64)


def apart(a: Path, b: Path) -> str:
    d = np.linalg.norm(points(a) - points(b), axis=1)
    return f"{d.mean():.3f} mm (95 %: {np.percentile(d, 95):.3f}, most: {d.max():.2f})"


def together(a: Path, b: Path, rows: slice) -> str:
    x, y = (np.asarray(_cifti.read_matrix(p)[0], dtype=np.float64)[:, rows] for p in (a, b))
    x, y = x - x.mean(axis=0), y - y.mean(axis=0)
    size = np.sqrt((x**2).sum(axis=0) * (y**2).sum(axis=0))
    r = (x * y).sum(axis=0)[size > 0] / size[size > 0]
    return f"{np.median(r):.4f} (5 %: {np.percentile(r, 5):.4f})"


def main() -> None:
    run, out = Recorded(sys.argv[1]), Path(sys.argv[2])
    settings, template = Settings(n_threads=2), surface_steps._fslr(run)
    native = surface_steps._native(run)
    before = surface_steps._pair(run, "space-fsLR_desc-reg_sphere.surf.gii")
    refined = surface_steps._sphere(run)
    cortex = sum(map(len, surfaces.cortex_rows(template)))
    with tempfile.TemporaryDirectory() as scratch:
        folder = Path(scratch)
        for i, side in enumerate("LR"):
            print(f"{side}: the two spheres, before MSM and after: {apart(before[i], refined[i])}")
        there = surfaces.surfaces_on_fslr(native.white, native.pial, native.midthickness, before, template, out_dir=folder, settings=settings)  # fmt: skip
        recorded = surface_steps._pair(run, "space-fsLR_den-32k_midthickness.surf.gii")
        for i, side in enumerate("LR"):
            ours = next(out.rglob(f"*_hemi-{side}_space-fsLR_den-32k_midthickness.surf.gii"))
            print(f"{side}: the middle surface on fsLR: MSM alone {apart(there.midthickness[i], recorded[i])}; the command and fMRIPrep without MSM {apart(there.midthickness[i], ours)}")  # fmt: skip
        for b in run.bold_runs:
            name = bold_steps._files(run, b)["space-fsLR_den-91k_bold"]
            in_t1w = run.input(run.node(f"bold_{b}_wf/bold_fsLR_resampling_wf/_hemi_L/volume_to_surface"), "volume_file")  # fmt: skip
            in_mni = run.input(run.node(f"bold_{b}_wf/bold_grayords_wf/gen_cifti"), "bold_file")
            assert in_t1w is not None and in_mni is not None
            place = folder / b
            place.mkdir()
            made = grayordinates.on_grayordinates(
                in_t1w, in_mni, native.white, native.pial, native.midthickness, there.midthickness, before,
                surface_steps._pair(run, "desc-cortex_mask.label.gii"), template, 2.0, out_dir=place, settings=settings,
            )  # fmt: skip
            ours = next(out.rglob(Path(name).name))
            for part, rows in (("cortex", slice(0, cortex)), ("below it", slice(cortex, None))):
                print(f"{b}, {part}: fMRIPrep and the command {together(name, ours, rows)}; MSM alone {together(name, made.image, rows)}; the command and fMRIPrep without MSM {together(made.image, ours, rows)}", flush=True)  # fmt: skip


if __name__ == "__main__":
    main()
