# SPDX-License-Identifier: Apache-2.0
"""Parity of ``bbregister`` (the clean room of crate larmorx-fs-cortex, written from ``specs/bbregister.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity import freesurfer_segreg as segreg


def fill(folder: Path, level: int = 3) -> None:
    """The subject and the volumes of ``freesurfer-segreg``, with what the first registrations read: a brain, its regions, spheres."""
    segreg.fill(folder, level)
    s = folder / "s1"
    surfaces = {h: nib.freesurfer.read_geometry(s / f"surf/{h}.white") for h in ("lh", "rh")}
    a = segreg.geometry()
    ijk = np.stack(np.meshgrid(*[np.arange(64)] * 3, indexing="ij"), -1).reshape(-1, 3)
    ras = ijk @ a[:3, :3].T + a[:3, 3] - (3, -4, 5)
    brain, regions = np.zeros(len(ras)), np.zeros(len(ras), int)
    r = np.random.default_rng(5)
    for h, (at, _) in surfaces.items():
        c = at.mean(0)
        near = np.flatnonzero(np.abs(ras - c).max(1) < 34)
        d2 = ((ras[near, None] - at[None, ::2]) ** 2).sum(-1)
        i = 2 * d2.argmin(1)
        depth = np.sqrt(d2.min(1)) * np.sign(
            np.linalg.norm(at[i] - c, axis=1) - np.linalg.norm(ras[near] - c, axis=1)
        )
        white, grey = depth > 0, (depth <= 0) & (depth > -4)
        brain[near[white]], regions[near[white]] = 110, 2 if h == "lh" else 41
        brain[near[grey]], regions[near[grey]] = 70, 1002 if h == "lh" else 2002
    noisy = np.where(brain > 0, brain + r.normal(0, 3, len(brain)), 0).clip(0, 255)
    shape = (64, 64, 64)
    for name in ("brainmask", "T1", "nu", "norm"):
        nib.save(nib.MGHImage(noisy.reshape(shape).astype(np.uint8), a), s / f"mri/{name}.mgz")
    nib.save(nib.MGHImage(regions.reshape(shape).astype(np.int32), a), s / "mri/aparc+aseg.mgz")
    for h, (at, faces) in surfaces.items():
        unit = at - at.mean(0)
        unit /= np.linalg.norm(unit, axis=1)[:, None]
        nib.freesurfer.write_geometry(
            s / f"surf/{h}.sphere.reg", 100 * unit, faces, "made by larmorx"
        )
