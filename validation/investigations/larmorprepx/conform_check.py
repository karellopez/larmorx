# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's grid and conform against niworkflows' TemplateDimensions and Conform.

The recorded fMRIPrep runs never resample a T1w (their participants' images have one grid each), so
the resampling is checked here on small random images: every orientation change, oblique axes, voxel
sizes that differ by less than 0.001 mm, less than 0.05 mm and more, larger matrices, origins on
both sides of 0, four data types.

    python conform_check.py original FOLDER   # where niworkflows is installed (fMRIPrep's image, .venv),
                                              # with OPENBLAS_CORETYPE=Haswell (docs/findings/numpy-blas.md)
    python conform_check.py compare FOLDER    # larmorx: one line per case that differs, and the count
"""

import json
import os
import sys
import warnings
from pathlib import Path

import nibabel as nb
import numpy as np

CASES = 60


def images(k: int, folder: Path) -> list[Path]:
    """The images of case ``k``: two or three that must share a grid."""
    rng = np.random.default_rng(1000 + k)
    out = []
    base = rng.choice([0.8, 1.0, 1.2], 3)
    for i in range(2 + k % 2):
        shape = rng.integers(12, 22, 3)
        near = {0: 0.0, 1: 0.0005, 2: 0.02, 3: 0.3}[int(rng.integers(0, 4))]
        zooms = base + near * rng.random(3)
        order, flips = rng.permutation(3), rng.choice([-1, 1], 3)
        turn = np.zeros((3, 3))
        turn[order, range(3)] = flips
        if k % 3 == 0:  # oblique
            a = rng.normal(0, 0.15)
            turn = (
                np.array([[np.cos(a), -np.sin(a), 0], [np.sin(a), np.cos(a), 0], [0, 0, 1]]) @ turn
            )
        affine = np.eye(4)
        affine[:3, :3] = turn * zooms
        affine[:3, 3] = rng.uniform(-60, 60, 3).round(int(rng.integers(0, 3)))
        kind = ["float32", "int16", "uint8", "float64"][(k + i) % 4]
        data = (rng.random(shape) * 200).astype(kind)
        img = nb.Nifti1Image(data, affine)
        img.header.set_xyzt_units(["mm", "unknown"][k % 2])
        path = folder / f"case{k:02d}_{i}.nii"
        img.to_filename(path)
        out.append(path)
    return out


def original(folder: Path) -> None:
    import nilearn
    import niworkflows
    import scipy
    from niworkflows.interfaces.images import Conform, TemplateDimensions

    folder.mkdir(parents=True, exist_ok=True)
    versions = {
        "niworkflows": niworkflows.__version__,
        "nilearn": nilearn.__version__,
        "scipy": scipy.__version__,
        "numpy": np.__version__,
    }
    grids = {}
    for k in range(CASES):
        paths = images(k, folder)
        work = folder / f"theirs{k:02d}"
        work.mkdir(exist_ok=True)
        os.chdir(work)
        grid = TemplateDimensions(anat_list=[str(p) for p in paths]).run(cwd=str(work)).outputs
        valid = grid.anat_valid_list
        valid = [valid] if isinstance(valid, str) else valid
        record = {"zooms": grid.target_zooms, "shape": grid.target_shape, "files": {}}
        for p in valid:
            try:
                done = Conform(
                    in_file=p, target_zooms=grid.target_zooms, target_shape=grid.target_shape
                )
                result = done.run(cwd=str(work)).outputs.out_file
                record["files"][Path(p).name] = os.path.relpath(result, folder)
            except Exception as exc:
                record["files"][Path(p).name] = f"!{type(exc).__name__}: {exc}"
        grids[k] = record
    (folder / "theirs.json").write_text(json.dumps({"versions": versions, "grids": grids}))
    print(versions)


def compare(folder: Path) -> int:
    from larmorx.pipelines.larmorprepx.conform import conform, template_dimensions
    from larmorx.pipelines.larmorprepx.settings import Settings, Versions

    warnings.simplefilter("ignore")
    record = json.loads((folder / "theirs.json").read_text())
    settings = Settings(upstream_defects="reproduce", versions=Versions(**record["versions"]))
    same = different = resampled = refused = 0
    for k, theirs in record["grids"].items():
        paths = sorted(folder.glob(f"case{int(k):02d}_*.nii"))
        grid = template_dimensions(paths)
        assert list(grid.zooms) == theirs["zooms"] and list(grid.shape) == theirs["shape"], k
        assert [p.name for p in grid.images] == list(theirs["files"]), k
        for p in grid.images:
            name = theirs["files"][p.name]
            if name.startswith("!"):
                refused += 1
                print(k, p.name, "niworkflows refuses:", name[1:160])
                continue
            a = nb.load(folder / name)
            b = nb.load(conform(p, grid, folder / "ours.nii", settings))
            x, y = np.asanyarray(a.dataobj), np.asanyarray(b.dataobj)
            resampled += x.shape != nb.load(p).shape
            if x.dtype == y.dtype and x.shape == y.shape and x.tobytes() == y.tobytes():
                if np.array_equal(a.affine, b.affine) and a.header == b.header:
                    same += 1
                    continue
                why = "header"
            else:
                why = f"{x.dtype} {y.dtype} {x.shape} {y.shape}"
                if x.shape == y.shape:
                    d = np.abs(x.astype(float) - y.astype(float))
                    why += f" {np.count_nonzero(d)} voxels, at most {d.max():.3g}"
            different += 1
            print(k, p.name, why, np.abs(a.affine - b.affine).max())
    print(
        f"{record['versions']}: {same} the same (data, header, affine), {different} different, "
        f"{refused} refused by niworkflows; {resampled} on a new grid"
    )
    return int(different > 0)


if __name__ == "__main__":
    where = Path(sys.argv[2]).absolute()
    sys.exit(original(where) if sys.argv[1] == "original" else compare(where))
