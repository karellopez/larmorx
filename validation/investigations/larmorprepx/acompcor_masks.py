# SPDX-License-Identifier: Apache-2.0
"""PIPE-79 measured: the voxels aCompCor's components come from, made fMRIPrep's way without FreeSurfer (``is_aseg=False``: the tissue fractions
as they are, grey matter above 5 %) and with it (``is_aseg=True``: the same fractions smoothed as if they were labels, grey matter only
where the fraction is exactly 1), on the recorded functional runs with surfaces.

    LARMORX_FMRIPREP_RUNS=.../fmriprep-25.2.6-yardstick python -P acompcor_masks.py [RUN ...]

For each mask, on the run's grid: how many voxels, and how much of them is grey matter (FAST's fraction, the mean). For the components kept in the table: how
much of the mean grey-matter signal the first five explain together, which is what they should leave alone.
"""

import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep import bold_steps, series_steps
from larmorx_validation.prep.record import Recorded

from larmorx import ants
from larmorx.pipelines.larmorprepx import series
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings

RUNS = ("ds000005-sub-01-surfaces", "ds000228-sub-pixar008-surfaces", "ds002422-sub-02-surfaces")


def main() -> None:
    warnings.simplefilter("ignore")
    settings = Settings(n_threads=2)
    print("| Run | FreeSurfer's way | Fluid: voxels, grey | White: voxels, grey | Both: voxels, grey | Fluid explains | White explains |")  # fmt: skip
    print("|---|---|---|---|---|---:|---:|")
    for name in sys.argv[1:] or RUNS:
        run = Recorded(name)
        for b in run.bold_runs:
            files = bold_steps._files(run, b)
            source = run.input(run.node(f"bold_{b}_wf/bold_confounds_wf/dvars"), "in_file")
            assert source is not None
            way = files["from-boldref_to-T1w_mode-image_desc-coreg_xfm"]
            tissues = series_steps._tissues(run)
            grid = files["desc-coreg_boldref"]
            grey = np.asarray(ants.apply_transforms(tissues[0], grid, way, invert=[True]).data)
            data = np.asarray(read(source).data, dtype=np.float64)
            signal = data[grey > 0.9].mean(axis=0)
            for with_freesurfer in (False, True):
                with tempfile.TemporaryDirectory() as scratch:
                    made = series.confounds(
                        source, files["desc-brain_mask"], files["desc-hmc_boldref"], series_steps._moves(run, b), 0,
                        run.derivative("*_desc-brain_mask.nii.gz"), tissues, way,
                        series_steps._bold_run(run, b).metadata[0].get("RepetitionTime"),
                        reconstructed=with_freesurfer, out_dir=Path(scratch), settings=settings,
                    )  # fmt: skip
                    cells = []
                    for path in made.acompcor:
                        inside = np.asarray(read(path).data) > 0
                        cells.append(f"{inside.sum():,}, {100 * grey[inside].mean():.1f} %")
                    names, *rows = (
                        line.split("\t") for line in made.table.read_text("utf-8").splitlines()
                    )
                table = np.array([[float(v) if v != "n/a" else 0.0 for v in row] for row in rows])
                for kind in ("c_comp_cor", "w_comp_cor"):
                    five = [i for i, n in enumerate(names) if n.startswith(kind)][:5]
                    x = np.column_stack([np.ones(len(table)), table[:, five], table[:, [i for i, n in enumerate(names) if n.startswith("cosine")]]])  # fmt: skip
                    base = x[:, [0, *range(1 + len(five), x.shape[1])]]
                    left = [((signal - m @ np.linalg.lstsq(m, signal, rcond=None)[0]) ** 2).sum() for m in (base, x)]  # fmt: skip
                    cells.append(f"{100 * (1 - left[1] / left[0]):.0f} %")
                first = f"{name.removesuffix('-surfaces')} {b}" if not with_freesurfer else ""
                print(f"| {first} | {'yes' if with_freesurfer else 'no'} | " + " | ".join(cells) + " |", flush=True)  # fmt: skip


if __name__ == "__main__":
    main()
