# SPDX-License-Identifier: Apache-2.0
"""Where a run's confounding components come from: the voxels, made again from the derivatives as :mod:`..confounds` makes them.

fMRIPrep's report draws them; neither its output nor larmorprepx's holds them. The masks of the fluid and the white matter (aCompCor) and the rim
around the brain (the *crown*) need the tissues' maps and the masks alone; the voxels with the most variance (tCompCor) need the run in its own
space (``--output-spaces func``).
"""

from __future__ import annotations

import os
import tempfile
from collections.abc import Mapping, Sequence
from importlib import import_module
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import _core
from larmorx.pipelines.larmorprepx.confounds import _apply_transforms
from larmorx.pipelines.larmorprepx.report.grids import load
from larmorx.pipelines.larmorprepx.settings import Versions

__all__ = ["FLUID", "MOST", "RIM", "WHITE", "component_regions"]

#: What a voxel is, as bits: it may be of several.
FLUID, WHITE, MOST, RIM = 1, 2, 4, 8
#: The kinds of voxels whose components are described.
SHARES = ("fluid", "white matter", "fluid and white matter", "rim")


def component_regions(
    series: np.ndarray | None,
    mask: Path,
    t1w_mask: Path,
    maps: Sequence[Path],
    way: Path,
    *,
    reconstructed: bool,
    file: Path | None = None,
    repetition: float | None = None,
    skip: int = 0,
    n_threads: int = 1,
) -> tuple[np.ndarray, dict[str, list[float]]]:
    """The voxels of each kind on the run's grid, as sums of :data:`FLUID`, :data:`WHITE`, :data:`MOST` and :data:`RIM`. ``maps``: grey
    matter, white matter, fluid; ``series``: the run in its own space (x, y, z, volumes; float32); ``reconstructed``: with FreeSurfer the masks are made another way, as in the run.

    And, given the same series as a ``file`` with its ``repetition`` time, the share of the variance that the first components of each kind hold, all
    of them: the run's own table names those of the first half alone."""
    masks = import_module("larmorx.confounds.masks")
    header = import_module("larmorx.niworkflows.header")
    morphology = import_module("larmorx.niworkflows.morphology")
    images = import_module("larmorx.niworkflows.nibabel")
    v = Versions()
    grid = load(mask, np.uint8)
    out = np.zeros(grid.data.shape, np.uint8)
    shares: dict[str, list[float]] = {}
    with tempfile.TemporaryDirectory(prefix="r") as folder:

        def node(name: str) -> str:
            path = os.path.join(folder, name)
            os.makedirs(path)
            return path

        def moved(name: str, image: str, how: str) -> str:
            return _apply_transforms(node(name), image, os.fspath(mask), os.fspath(way), how, v.niworkflows, "fix", n_threads)  # fmt: skip

        head = moved("a", os.fspath(t1w_mask), "MultiLabel")
        union = masks.binary_union(os.fspath(mask), head, out_dir=node("b"), n_threads=n_threads)
        wide = morphology.binary_dilation(union, radius=2, out_dir=node("c"), n_threads=n_threads)
        rim = morphology.binary_subtraction(wide, union, out_dir=node("d"), n_threads=n_threads)
        out |= np.where(load(Path(rim)).data > 0, RIM, 0).astype(np.uint8)
        made = masks.acompcor_masks_node(
            [os.fspath(p) for p in maps], masks.get_zooms(os.fspath(mask)), is_aseg=reconstructed,
            out_dir=node("e"), numpy_version=v.numpy, n_threads=n_threads,
        )  # fmt: skip
        parts = []
        for i, bit in enumerate((FLUID, WHITE, 0)):  # (the last: both together, a mask of its own)
            there = moved(f"f{i}", made.out_masks[i], "Gaussian")
            inside = header.apply_mask(there, os.fspath(mask), out_dir=node(f"g{i}"), n_threads=n_threads)  # fmt: skip
            parts.append(images.binarize(inside, 0.99, out_dir=node(f"h{i}"), n_threads=n_threads).out_file)  # fmt: skip
            out |= np.where(load(Path(parts[-1])).data > 0, bit, 0).astype(np.uint8)
        if series is not None:
            inside_mask = grid.data > 0
            # (the voxels in numpy's order, as nipype takes them)
            rows = np.ascontiguousarray(series[inside_mask][:, skip:])
            most = _core.nipype_tcompcor_mask(rows, 0.02, str(v.numpy), n_threads)
            out[inside_mask] |= np.where(most, MOST, 0).astype(np.uint8)
        if file is not None and repetition:
            compcor = import_module("larmorx.confounds.compcor")
            words: dict[str, Any] = {
                "variance_threshold": 0.5, "pre_filter": "cosine", "repetition_time": repetition, "save_metadata": True, "failure_mode": "NaN",
                "ignore_initial_volumes": skip, "merge_method": "none", "numpy_version": v.numpy, "scipy_version": v.scipy, "n_threads": n_threads,
            }  # fmt: skip
            found = compcor.acompcor(os.fspath(file), [*parts, rim], mask_names=list(SHARES), out_dir=node("i"), **words)  # fmt: skip
            shares = _shares(found.metadata, SHARES)
            found = compcor.tcompcor(os.fspath(file), os.fspath(mask), percentile_threshold=0.02, out_dir=node("j"), **words)  # fmt: skip
            shares |= _shares(found.metadata, ("most variance",))
    return out, shares


def _shares(metadata: Mapping[str, Sequence[Any]], names: Sequence[str]) -> dict[str, list[float]]:
    """The share of the variance that the first components hold, of each mask."""
    whole = [float(x) for x in metadata["cumulative_variance_explained"]]
    of = [str(x) for x in metadata["mask"]]
    if len(names) == 1:
        return {names[0]: whole}
    return {n: [x for x, m in zip(whole, of, strict=True) if m == n] for n in names}
