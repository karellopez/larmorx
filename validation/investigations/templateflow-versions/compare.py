# SPDX-License-Identifier: Apache-2.0
"""compare.py <templates folder>: the template files that larmorprepx's default run reads, as TemplateFlow's server
gives them today, against a folder's copies: dates, types, grids, voxels (docs/findings/templateflow-versions.md)."""

from __future__ import annotations

import sys
import tempfile
import urllib.request
from pathlib import Path

import nibabel as nb
import numpy as np

SERVER = "https://templateflow.s3.amazonaws.com/"
FILES = {
    "OASIS30ANTs": (
        "res-01_T1w",
        "res-01_label-brain_probseg",
        "res-01_desc-BrainCerebellumExtraction_mask",
        "res-01_label-WM_probseg",
        "res-01_label-BS_probseg",
    ),
    "MNI152NLin2009cAsym": (
        "res-02_desc-fMRIPrep_boldref",
        "res-02_desc-brain_mask",
        "res-01_label-brain_probseg",
        "res-01_desc-brain_mask",
        "res-01_T1w",
        "res-02_T1w",
    ),
}


def main() -> None:
    root = Path(sys.argv[1])
    print(
        "file\tserver's date\tsame bytes\tsame grid\tlargest difference\tlargest value\tcorrelation"
    )
    with tempfile.TemporaryDirectory() as folder:
        for template, names in FILES.items():
            for name in names:
                file = f"tpl-{template}_{name}.nii.gz"
                new = Path(folder) / file
                with urllib.request.urlopen(f"{SERVER}tpl-{template}/{file}", timeout=60) as r:
                    date = r.headers["Last-Modified"]
                    new.write_bytes(r.read())
                old = root / f"tpl-{template}" / file
                a, b = nb.load(old), nb.load(new)
                x, y = np.asarray(a.dataobj, np.float64), np.asarray(b.dataobj, np.float64)
                grid = x.shape == y.shape and np.array_equal(a.affine, b.affine)
                same = old.read_bytes() == new.read_bytes()
                far = np.abs(x - y).max() if x.shape == y.shape else np.nan
                like = np.corrcoef(x.ravel(), y.ravel())[0, 1] if x.shape == y.shape else np.nan
                print(
                    file, date, same, grid, f"{far:.6g}", f"{x.max():.6g}", f"{like:.9f}", sep="\t"
                )


if __name__ == "__main__":
    main()
