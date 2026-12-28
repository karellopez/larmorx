# SPDX-License-Identifier: Apache-2.0
"""What the report's numbers are in recorded runs of fMRIPrep, and what they become when the result is made wrong on purpose.

    measure_runs.py WORKSPACE OUT.jsonl [--run RUN ...] [--wrong] [--threads N]

For every recorded run (``oracles/fmriprep-25.2.6/<run>/out``, the participants without surfaces, and with ``--yardstick`` those
of ``fmriprep-25.2.6-yardstick``) one JSON line an anatomy and one a functional run. ``--wrong`` adds the same numbers after

- the run was moved from its place on the T1w by 2, 3, 4, 6 and 10 mm (six directions each, seeded);
- the T1w was moved on the template by one, two and three voxels of 2 mm along each axis, and laid there by the affine part of its way alone;
- the brain mask was grown and shrunk by 2 and 4 mm, and lost a ball of 30 mm at its side.

Lines that are there already are not made again.
"""

from __future__ import annotations

import argparse
import json
import os
import time
from pathlib import Path
from typing import Any

import numpy as np

from larmorx.pipelines.larmorprepx.report import grids, measure
from larmorx.pipelines.larmorprepx.report.folder import Folder, participants


def _random_step(rng: np.random.Generator, edge: measure.Boundary, size: float) -> np.ndarray:
    """A rigid step that moves the brain by ``size`` mm on average, half of it by turning."""
    move, turn = rng.normal(size=3), rng.normal(size=3)
    values = np.concatenate([move / np.linalg.norm(move), np.degrees(turn / np.linalg.norm(turn) / 60)])  # fmt: skip
    centre = edge.points.mean(axis=0)
    low, high = 0.0, 40.0
    for _ in range(40):
        mid = (low + high) / 2
        m = measure._moved(values * mid, centre)
        far = np.linalg.norm(grids.apply(m, edge.points) - edge.points, axis=1).mean()
        low, high = (mid, high) if far < size else (low, mid)
    return measure._moved(values * low, centre)


def anatomy(folder: Folder, template: Path, wrong: bool, n_threads: int) -> dict[str, Any]:
    def anat(suffix: str, dtype: Any = np.float32, **w: Any) -> grids.Grid:
        f = folder.anat(suffix, **w)
        assert f is not None, (suffix, w)
        return grids.load(f.path, dtype, n_threads)

    t1w, mask = anat("T1w", desc="preproc"), anat("mask", np.uint8, desc="brain")
    maps = {k: anat("probseg", label=k) for k in ("GM", "WM", "CSF")}
    out: dict[str, Any] = {
        "brain_ml": float(mask.data.sum()) * mask.voxel / 1000,
        "tissues_ml": measure.tissues(maps),
        **measure.contrast(t1w, maps["GM"], maps["WM"]),
        "voxel_mm": [round(float(v), 3) for v in t1w.sizes],
    }
    name, which = folder.standard()[0]
    assert name.startswith("MNI152NLin2009cAsym")
    there, held = anat("T1w", desc="preproc", **which), anat("mask", np.uint8, desc="brain", **which)  # fmt: skip
    base = template / f"tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-{int(which['res']):02d}"
    head = grids.load(Path(f"{base}_T1w.nii.gz"), n_threads=n_threads)
    brain = grids.load(Path(f"{base}_desc-brain_mask.nii.gz"), np.uint8, n_threads)

    def fit(image: grids.Grid, m: np.ndarray) -> dict[str, float]:
        found = measure.shifts(image, head, (m > 0) & (brain.data > 0))
        return {k: v for k, v in found.items() if k != "map"}

    out["template"] = {"space": name, "mask_dice": measure.overlap(held.data, brain.data), **fit(there, held.data)}  # fmt: skip
    if not wrong:
        return out
    made: dict[str, Any] = {}
    for by in (1, 2, 3):
        for axis in range(3):
            moved = measure._rolled(there.data, axis, by)
            m = measure._rolled(held.data, axis, by)
            made[f"moved {2 * by} mm along {'xyz'[axis]}"] = {"mask_dice": measure.overlap(m, brain.data), **fit(there.like(moved), m)}  # fmt: skip
    # (from-T1w_to-MNI resamples the T1w on the template's grid: it carries the template's points to the T1w's)
    from larmorx.transforms import Affine, load_itk_composite

    there_way = folder.anat("xfm", from_="T1w", to="MNI152NLin2009cAsym", ending=".h5")
    assert there_way is not None
    linear = [s for s in load_itk_composite(there_way.path).steps() if isinstance(s, Affine)]
    matrix = np.eye(4)
    for s in linear:  # (the chain's order: the first step is applied first)
        matrix = np.asarray(s.matrix) @ matrix
    points = grids.centres(head.data.shape, head.affine)
    flat = grids.sample(t1w.like(t1w.data * mask.data), points, matrix, n_threads=n_threads)
    m = grids.sample(mask, points, matrix, order=0, n_threads=n_threads).reshape(head.data.shape)
    made["the affine part alone"] = {"mask_dice": measure.overlap(m, brain.data), **fit(there.like(flat.reshape(head.data.shape)), m)}  # fmt: skip
    for by in (2.0, 4.0):
        for word, change in (("grown", grids.grown), ("shrunk", grids.shrunk)):
            m = change(held.data > 0, held.sizes, by)
            made[f"mask {word} by {by:.0f} mm"] = {"mask_dice": measure.overlap(m, brain.data)}
    index = np.argwhere(held.data > 0)
    side = index[index[:, 0].argmin()]
    far = np.linalg.norm((np.indices(held.data.shape).reshape(3, -1).T - side) * held.sizes, axis=1)
    m = (held.data > 0) & (far.reshape(held.data.shape) > 30)
    made["mask without a ball of 30 mm at its side"] = {"mask_dice": measure.overlap(m, brain.data)}
    out["wrong"] = made
    return out


def functional(folder: Folder, run: Any, wrong: bool, n_threads: int) -> dict[str, Any]:
    def anat(suffix: str, **w: Any) -> grids.Grid:
        f = folder.anat(suffix, **w)
        assert f is not None
        return grids.load(f.path, n_threads=n_threads)

    grey = anat("probseg", label="GM")
    edge = measure.boundary(anat("probseg", label="WM"), grey)
    reference = grids.load(run.find("boldref", desc="coreg").path, n_threads=n_threads)
    mask = grids.load(run.find("mask", desc="brain", space=None).path, np.uint8, n_threads)
    way = grids.itk_affine(run.find("xfm", from_="boldref", to="T1w", ending=".txt").path)
    place = measure.better_place(reference, edge, way, n_threads=n_threads)
    out: dict[str, Any] = {
        "place": {"cost": place.cost, "best": place.best, "distance": place.distance},
        "coverage": measure.coverage(anat("mask", desc="brain"), reference, way, mask.data),
        "voxel_mm": [round(float(v), 3) for v in reference.sizes],
    }
    corrected = any(f.suffix == "xfm" and f.entities.get("desc") == "fmap" for f in run.files)
    out["field_map"] = corrected
    if corrected:
        before = grids.load(run.find("boldref", desc="hmc").path, n_threads=n_threads)
        p = measure.better_place(before, edge, way, n_threads=n_threads)
        out["before_correction"] = {"cost": p.cost, "best": p.best, "distance": p.distance}
    if (table := run.find("timeseries", desc="confounds", ending=".tsv")) is not None:
        out["motion"] = measure.motion(measure.read_table(table.path))
    if (series := run.find("bold", desc="preproc", space=None)) is not None:
        image = grids.load(series.path, n_threads=n_threads)
        inside = mask.data > 0
        mean, spread = measure.steadiness(image.data[inside], int(out["motion"]["unsteady"]))
        steady = measure.noise(mean, spread)
        points = grids.centres(mask.data.shape, mask.affine, inside)
        g = grids.sample(grey, points, np.linalg.inv(way), n_threads=n_threads)
        out["tsnr"] = {"brain": float(np.median(steady)), "grey": float(np.median(steady[g > 0.8]))}
        out["volumes"] = int(image.data.shape[3])
    if wrong:
        rng = np.random.default_rng(20261229)
        rows = []
        for size in (2.0, 3.0, 4.0, 6.0, 10.0):
            for _ in range(6):
                m = _random_step(rng, edge, size)
                p = measure.better_place(reference, edge, way @ m, n_threads=n_threads)
                rows.append([size, round(p.cost, 4), round(p.best, 4), round(p.distance, 3)])
        out["wrong"] = rows
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("workspace", type=Path)
    p.add_argument("out", type=Path)
    p.add_argument("--run", nargs="*")
    p.add_argument("--set", default="fmriprep-25.2.6")
    p.add_argument("--wrong", action="store_true")
    p.add_argument("--threads", type=int, default=1)
    a = p.parse_args()
    root, template = a.workspace / "oracles" / a.set, Path(os.environ["TEMPLATEFLOW_HOME"])
    lines = a.out.read_text("utf-8").splitlines() if a.out.exists() else []
    done = {(r["recording"], r["of"]) for r in map(json.loads, lines)}
    for recording in a.run or sorted(q.name for q in root.iterdir() if (q / "out").is_dir()):
        for label in participants(root / recording / "out"):
            folder = Folder.read(root / recording / "out", label)
            jobs = [("anatomy", lambda f=folder: anatomy(f, template, a.wrong, a.threads))]
            jobs += [(r.name, lambda f=folder, r=r: functional(f, r, a.wrong, a.threads)) for r in folder.runs()]  # fmt: skip
            for of, job in jobs:
                if (recording, of) in done:
                    continue
                start = time.time()
                row = {"recording": recording, "of": of, **job()}
                with a.out.open("a", encoding="utf-8") as f:
                    f.write(json.dumps(row) + "\n")
                print(f"{recording} {of}: {time.time() - start:.0f} s", flush=True)
    print("MEASURE-END", flush=True)


if __name__ == "__main__":
    main()
