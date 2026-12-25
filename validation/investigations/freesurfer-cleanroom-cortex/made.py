# SPDX-License-Identifier: Apache-2.0
"""A small made subject for `mri_segreg` and its neighbours: two bumpy balls with thickness, labels, regions and volumes.

`python -P made.py <folder>` writes `<folder>/s1` (a subject), `bold.mgz` (white matter darker), `t1.mgz` (brighter),
`four.mgz` (four frames), `vsm.mgz`, `vsm-reg.lta`, `init.dat`, `init.lta`, masks, contrasts and a label. Everything comes from
seeded numbers, so the files are the same each time (nibabel's own headers aside).
"""

import sys
from pathlib import Path

import nibabel as nib
import numpy as np

REGIONS = [
    "unknown", "bankssts", "caudalanteriorcingulate", "corpuscallosum", "cuneus", "entorhinal", "fusiform",
    "medialorbitofrontal", "middletemporal", "inferiortemporal", "precentral", "rostralanteriorcingulate",
    "superiorfrontal", "temporalpole", "insula",
]  # fmt: skip


def ball(level):
    """An icosahedron divided `level` times: unit vertices and faces, the outside's order."""
    t = (1 + 5**0.5) / 2
    v = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]  # fmt: skip
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]  # fmt: skip
    v = [np.array(x, float) / np.linalg.norm(x) for x in v]
    for _ in range(level):
        seen, faces = {}, []

        def middle(a, b, seen=seen):
            k = (min(a, b), max(a, b))
            if k not in seen:
                m = v[a] + v[b]
                seen[k] = len(v)
                v.append(m / np.linalg.norm(m))
            return seen[k]

        for a, b, c in f:
            x, y, z = middle(a, b), middle(b, c), middle(c, a)
            faces += [(a, x, z), (b, y, x), (c, z, y), (x, y, z)]
        f = faces
    return np.array(v), np.array(f)


def geometry(width=64):
    """The anatomical volume's: tkregister's axes, `width` voxels of 2 mm."""
    k = np.array([[-2.0, 0, 0, width], [0, 0, 2.0, -width], [0, -2.0, 0, width], [0, 0, 0, 1]])
    k[:3, 3] += (3.0, -4.0, 5.0)  # the scanner's centre is not the volume's
    return k


def main(folder, level=4):
    folder = Path(folder)
    r = np.random.default_rng(11)
    s = folder / "s1"
    for d in ("surf", "label", "mri"):
        (s / d).mkdir(parents=True, exist_ok=True)
    orig = nib.MGHImage(np.zeros((64, 64, 64), np.uint8), geometry())
    nib.save(orig, s / "mri" / "orig.mgz")
    unit, faces = ball(level)
    n = len(unit)
    places = {}
    for h, x in (("lh", -27.0), ("rh", 27.0)):
        bump = 1 + 0.12 * unit[:, 0] * unit[:, 1] + 0.1 * np.sign(unit[:, 2]) * unit[:, 2] ** 2
        at = unit * (18 + (h == "rh")) * bump[:, None] * (1.0, 1.4, 1.1) + (x, 0, 0)
        places[h] = at
        info = {
            "head": np.array([20], np.int32) * 0 + 2, "valid": "1  # volume info valid", "filename": "orig.mgz", "volume": [64, 64, 64],
            "voxelsize": [2.0, 2.0, 2.0], "xras": [-1.0, 0.0, 0.0], "yras": [0.0, 0.0, -1.0], "zras": [0.0, 1.0, 0.0], "cras": [3.0, -4.0, 5.0],
        }  # fmt: skip
        info["head"] = np.array([2, 0, 20], np.int32)
        nib.freesurfer.write_geometry(
            s / "surf" / f"{h}.white", at, faces, "made by larmorx", volume_info=info
        )
        nib.freesurfer.write_geometry(
            folder / f"{h}.elsewhere", at * 1.02, faces, "made by larmorx", volume_info=info
        )
        nib.freesurfer.write_morph_data(
            s / "surf" / f"{h}.thickness", (2.5 + r.normal(0, 0.5, n)).astype(np.float32)
        )
        region = (np.arctan2(unit[:, 1], unit[:, 2]) / (2 * np.pi) * len(REGIONS)).astype(
            int
        ) % len(REGIONS)
        table = np.array([[17 * i, 255 - 10 * i, 7 * i + 1, 0, 0] for i in range(len(REGIONS))])
        table[:, 4] = table[:, 0] + (table[:, 1] << 8) + (table[:, 2] << 16)
        nib.freesurfer.write_annot(s / "label" / f"{h}.aparc.annot", region, table, REGIONS)
        cortex = np.flatnonzero(unit[:, 0] * (1 if h == "rh" else -1) > -0.7)
        label(s / "label" / f"{h}.cortex.label", cortex, at)
        label(folder / f"{h}.part.label", cortex[::3], at)
        nib.save(
            nib.MGHImage((r.random(n) > 0.3).astype(np.float32)[:, None, None], np.eye(4)),
            folder / f"{h}.mask.mgz",
        )
        nib.save(
            nib.MGHImage(r.normal(10, 3, n).astype(np.float32)[:, None, None], np.eye(4)),
            folder / f"{h}.con.mgz",
        )
        nib.save(
            nib.MGHImage(np.ones((n // 2, 1, 1), np.float32), np.eye(4)), folder / f"{h}.short.mgz"
        )
    # the functional volumes: the distance to the nearest surface point says the tissue
    turn = np.array([[0.995, -0.0998, 0.0], [0.0998, 0.995, 0.0], [0, 0, 1.0]])
    shape = (44, 44, 30)
    a = np.eye(4)
    a[:3, :3] = turn @ np.diag((-3.0, 3.0, 3.5))
    a[:3, 3] = -a[:3, :3] @ (np.array(shape) / 2) + (3, -4, 5)
    ijk = np.stack(np.meshgrid(*map(np.arange, shape), indexing="ij"), -1).reshape(-1, 3)
    ras = ijk @ a[:3, :3].T + a[:3, 3] - (3, -4, 5)
    depth = np.full(len(ras), -99.0)
    for at in places.values():
        c = at.mean(0)
        for k in range(0, len(ras), 4000):
            d = ras[k : k + 4000, None] - at[None]
            i = (d**2).sum(-1).argmin(1)
            sign = np.sign(
                np.linalg.norm(at[i] - c, axis=1) - np.linalg.norm(ras[k : k + 4000] - c, axis=1)
            )
            depth[k : k + 4000] = np.maximum(
                depth[k : k + 4000], sign * np.sqrt((d**2).sum(-1).min(1))
            )
    inside = 1 / (1 + np.exp(-depth / 1.2))
    cortex = 1 / (1 + np.exp(-(depth + 3) / 1.2))
    for name, w, c in (("bold", 70.0, 130.0), ("t1", 140.0, 90.0)):
        v = inside * w + (cortex - inside) * c + r.normal(0, 3, len(ras))
        v = np.where(cortex > 0.02, v, 0).reshape(shape).astype(np.float32)
        nib.save(nib.MGHImage(v, a), folder / f"{name}.mgz")
        if name == "bold":
            four = np.stack(
                [v * (1 + 0.1 * k) + r.normal(0, 1, shape) * (v != 0) for k in range(4)], -1
            ).astype(np.float32)
            nib.save(nib.MGHImage(four, a), folder / "four.mgz")
            nib.save(nib.MGHImage(np.round(v - 60).astype(np.int16), a), folder / "short.mgz")
            nib.save(nib.Nifti1Image(np.round(v).astype(np.uint8), a), folder / "bold.nii.gz")
    shift = r.normal(0.4, 0.4, shape).astype(np.float32)
    shift[:4] = 0
    nib.save(nib.MGHImage(shift, a), folder / "vsm.mgz")
    nib.save(nib.MGHImage(shift[1:], a), folder / "vsm-other.mgz")


def label(name, vertices, at):
    lines = [f"#!ascii label  , from subject s1 vox2ras=TkReg\n{len(vertices)}\n"]
    lines += [
        f"{v}  {at[v][0]:.3f}  {at[v][1]:.3f}  {at[v][2]:.3f} 0.0000000000\n" for v in vertices
    ]
    Path(name).write_text("".join(lines))


if __name__ == "__main__":
    main(sys.argv[1])
