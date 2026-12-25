# SPDX-License-Identifier: Apache-2.0
"""Three of `mri_vol2surf`'s rules in NumPy beside FreeSurfer's own outputs: how they were found (black box).

    PYTHONPATH=python:validation/src python -P models.py

- the averages of `--surf-fwhm`: sums and quotients in single precision, a vertex and its neighbours;
- the voxels `--projopt` fits: unique for the first 255 vertices, from then on every point of every pass (FS-1990), cut to whole numbers
  (FS-1991);
- `--profile`'s derivative with a sigma of 0: a quarter of a voxel to both sides along the normal's direction in voxels, divided by the
  columns' size (FS-2361).
"""

from __future__ import annotations

import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_vol2surf import fill


def values(folder: Path, *words: str) -> np.ndarray:
    """FreeSurfer's values, a column a frame."""
    code, out, err = official(
        "mri_vol2surf", [*words, "out.mgh"], folder, {"SUBJECTS_DIR": str(folder)}
    )
    assert code == 0, out + err
    v = np.asarray(nib.load(folder / "out.mgh").dataobj)
    return v.reshape(v.shape[0], -1).astype(np.float32)


def main() -> None:
    with tempfile.TemporaryDirectory() as made:
        f = Path(made)
        fill(f)
        at, faces = nib.freesurfer.read_geometry(f / "s1/surf/lh.white")
        n = len(at)
        near: list[list[int]] = [[] for _ in range(n)]
        for t in faces:
            for k in range(3):
                for j in (t[(k + 2) % 3], t[(k + 1) % 3]):
                    if j not in near[t[k]]:
                        near[t[k]].append(j)
        across = np.cross(at[faces[:, 1]] - at[faces[:, 0]], at[faces[:, 2]] - at[faces[:, 0]])
        across /= np.linalg.norm(across, axis=1, keepdims=True)
        normal = np.zeros((n, 3))
        for k in range(3):
            np.add.at(normal, faces[:, k], across)
        normal /= np.linalg.norm(normal, axis=1, keepdims=True)
        call = ("--mov", "g-all.mgz", "--regheader", "s1", "--hemi", "lh")

        x = values(f, *call, "--o")
        for _ in range(8):  # (10 mm on this surface)
            sums = np.stack([np.sum(x[[v, *near[v]]], 0, dtype=np.float32) for v in range(n)])
            x = sums / np.array([len(p) + 1 for p in near], np.float32)[:, None]
        print("--surf-fwhm 10: values that differ:", int((x != values(f, *call, "--surf-fwhm", "10", "--o")).sum()))  # fmt: skip

        volume = nib.load(f / "g-all.mgz")
        anatomy = nib.load(f / "s1/mri/orig.mgz")
        r = np.linalg.inv(volume.affine) @ anatomy.affine @ np.linalg.inv(anatomy.header.get_vox2ras_tkr())  # fmt: skip
        numbers = np.asarray(volume.dataobj)[..., 0].astype(float)
        parts = [np.asarray(nib.load(f / f"pv-all.{t}.mgz").dataobj) for t in ("gm", "wm", "csf")]
        thick = nib.freesurfer.read_morph_data(f / "s1/surf/lh.thickness")
        far = -1 + (thick[:, None] + 1.1) * np.arange(10) / 9
        points = at[:, None] + far[..., None] * normal[:, None]
        voxel = np.floor(points @ r[:3, :3].T + r[:3, 3] + 0.5).astype(int)

        def rings(v: int, hops: int) -> set[int]:
            found = {v}
            for _ in range(hops):
                found |= {j for i in found for j in near[i]}
            return found

        theirs = values(f, *call, "--projopt", "pv-all", "--o")[:, 0]
        worst = {}
        for name, chosen in (("vertices 0 to 254", range(0, 255, 3)), ("from 255 on", range(255, n, 7))):  # fmt: skip
            worst[name] = 0.0
            for v in chosen:
                rows = [tuple(c) for h in (1, 2) for j in rings(v, h) for c in voxel[j]]
                rows = rows if v >= 255 else list(dict.fromkeys(rows))
                share = np.array([[p[c] for p in parts] for c in rows])
                found = np.linalg.lstsq(share, np.trunc([numbers[c] for c in rows]), rcond=None)[0]
                worst[name] = max(worst[name], abs(found[0] - theirs[v]))
        print("--projopt: the largest difference:", {k: f"{d:.4f}" for k, d in worst.items()})

        size = np.array(numbers.shape) - 1

        def read(c: np.ndarray) -> np.ndarray:
            c = np.clip(c, 0, size)
            low = np.floor(c).astype(int)
            part, high = c - low, np.minimum(low + 1, size)
            total = np.zeros(len(c))
            for corner in np.ndindex(2, 2, 2):
                which = np.array(corner, bool)
                share = np.prod(np.where(which, part, 1 - part), axis=1)
                total += share * numbers[tuple(np.where(which, high, low).T)]
            return total

        c = at @ r[:3, :3].T + r[:3, 3]
        along = normal @ r[:3, :3].T
        along /= np.linalg.norm(along, axis=1, keepdims=True)
        mine = (read(c + along / 4) - read(c - along / 4)) / 0.5 / volume.header["delta"][0]
        theirs = values(f, "--profile", "s1/surf/lh.white", "g-all.mgz", "0", "1", "0", "trilinear")[:, 0]  # fmt: skip
        print("--profile, sigma 0: the largest difference:", f"{np.abs(mine - theirs).max():.5f}")


if __name__ == "__main__":
    main()
