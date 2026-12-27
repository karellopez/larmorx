# SPDX-License-Identifier: Apache-2.0
"""FS-1647: which voxels of a volume that a surface cuts count as inside it (README.md).

    python -P inside.py <work folder> <name>=<command> ...

Each ``<command>`` runs ``mri_relabel_hypointensities`` up to its own arguments (in one word, split at blanks).
"""

import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

#: name, extent in voxels of 2 mm, the ball's radius (mm), its centre (mm from the volume's middle)
CASES = (
    ("whole", (40, 40, 40), 25.0, (0, 0, 0)),
    ("cut on two sides", (28, 26, 24), 25.0, (0, 0, 0)),
    ("cut on one side", (28, 26, 24), 25.0, (10, 0, 0)),
    ("the first corner inside", (28, 26, 24), 25.0, (14, 12, 10)),
    ("the last corner inside", (28, 26, 24), 25.0, (-14, -12, -10)),
    ("a small volume's corner", (20, 20, 20), 30.0, (25, 25, 25)),
    ("the volume inside the ball", (16, 16, 16), 30.0, (0, 0, 0)),
)


def ball(order: int) -> tuple[np.ndarray, np.ndarray]:
    """A sphere of radius 1 from an icosahedron cut ``order`` times."""
    t = (1 + 5**0.5) / 2
    v = [
        (-1, t, 0),
        (1, t, 0),
        (-1, -t, 0),
        (1, -t, 0),
        (0, -1, t),
        (0, 1, t),
        (0, -1, -t),
        (0, 1, -t),
        (t, 0, -1),
        (t, 0, 1),
        (-t, 0, -1),
        (-t, 0, 1),
    ]
    f = [
        (0, 11, 5),
        (0, 5, 1),
        (0, 1, 7),
        (0, 7, 10),
        (0, 10, 11),
        (1, 5, 9),
        (5, 11, 4),
        (11, 10, 2),
        (10, 7, 6),
        (7, 1, 8),
    ]
    f += [
        (3, 9, 4),
        (3, 4, 2),
        (3, 2, 6),
        (3, 6, 8),
        (3, 8, 9),
        (4, 9, 5),
        (2, 4, 11),
        (6, 2, 10),
        (8, 6, 7),
        (9, 8, 1),
    ]
    for _ in range(order):
        middle: dict[tuple[int, int], int] = {}
        cut = []
        for tri in f:
            m = []
            for a, b in zip(tri, tri[1:] + tri[:1], strict=True):
                k = (min(a, b), max(a, b))
                if k not in middle:
                    middle[k] = len(v)
                    v.append(tuple((p + q) / 2 for p, q in zip(v[a], v[b], strict=True)))
                m.append(middle[k])
            a, b, c = tri
            cut += [(a, m[0], m[2]), (b, m[1], m[0]), (c, m[2], m[1]), tuple(m)]
        f = cut
    p = np.array(v, float)
    return p / np.linalg.norm(p, axis=1)[:, None], np.array(f)


def main() -> None:
    work, programs = Path(sys.argv[1]), [w.split("=", 1) for w in sys.argv[2:]]
    unit, faces = ball(4)
    for number, (name, shape, radius, centre) in enumerate(CASES):
        d = work / str(number)
        (d / "surf").mkdir(parents=True, exist_ok=True)
        a = np.array([[-2.0, 0, 0, 0], [0, 0, 2, 0], [0, -2, 0, 0], [0, 0, 0, 1]])
        a[:3, 3] = -a[:3, :3] @ (np.array(shape) / 2)
        nib.MGHImage(np.full(shape, 3, np.int32), a).to_filename(d / "a.mgz")
        info = {
            "head": np.array([2, 0, 20], np.int32),
            "valid": "1  # volume info valid",
            "filename": "made.mgz",
        }
        info |= {"volume": np.array(shape), "voxelsize": np.array([2.0] * 3), "cras": np.zeros(3)}
        info |= {
            "xras": np.array([-1.0, 0, 0]),
            "yras": np.array([0, 0, -1.0]),
            "zras": np.array([0, 1.0, 0]),
        }
        nib.freesurfer.write_geometry(
            d / "surf/lh.white", unit * radius + np.array(centre), faces, volume_info=info
        )
        place = (
            np.stack(np.meshgrid(*map(np.arange, shape), indexing="ij"), -1) @ a[:3, :3].T
            + a[:3, 3]
        )
        inside = np.linalg.norm(place - np.array(centre), axis=-1) < radius - 3
        said = []
        for who, command in programs:
            out = d / f"{who}.mgz"
            words = [*command.split(), "-lh", str(d / "a.mgz"), str(d / "surf"), str(out)]
            r = subprocess.run(words, capture_output=True, text=True, check=False)
            made = np.asarray(nib.load(out).dataobj) == 77 if r.returncode == 0 else None
            said.append(
                f"{who} status {r.returncode}"
                if made is None
                else f"{who} {int(made.sum())} made, {int((inside & ~made).sum())} deep ones left"
            )
        print(f"{name}: {int(inside.sum())} voxels more than 3 mm inside; " + "; ".join(said))


if __name__ == "__main__":
    main()
