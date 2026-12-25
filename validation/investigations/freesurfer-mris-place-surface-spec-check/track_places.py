# SPDX-License-Identifier: Apache-2.0
"""FS-2196: where readers put the lines of ``mris_place_surface --tps-vector``'s TrackVis file (closed: README.md).

    track_places.py <scratch file>.trk

Ten places in the scanner's millimetres, for voxels of 1 mm and of another size: FreeSurfer's own file as freeview reads it (a file without a
matrix: voxels times one over the voxel size), and the file ``specs/mris_place_surface.md`` §10.3 asks for by default as nibabel and as
freeview's sums read it. Prints the largest distance from the true places.
"""

from __future__ import annotations

import sys

import nibabel as nib
import numpy as np

F = np.float32
MDC = np.array([[-1, 0, 0], [0, 0, 1], [0, -1, 0]], float)  # a conformed head's axes


def main() -> int:
    rng = np.random.default_rng(1)
    for size in ((1, 1, 1), (0.8, 0.7, 1.2)):
        s = np.array(size)
        m = np.eye(4)
        m[:3, :3] = MDC * s
        m[:3, 3] = [5, -7, 11] - m[:3, :3] @ [22, 21, 23]
        true = rng.uniform(-10, 10, (10, 3))
        voxel = (np.linalg.inv(m) @ np.c_[true, np.ones(10)].T).T[:, :3]
        h = bytearray(1000)
        h[:6] = b"TRACK\0"
        h[6:12] = np.array([44, 42, 46], "<i2").tobytes()
        h[12:24] = s.astype("<f4").tobytes()
        h[36:38] = np.array([1], "<i2").tobytes()
        h[38:47] = b"intensity"
        h[440:504] = m.astype("<f4").tobytes()
        h[948:951] = "".join(nib.aff2axcodes(m)).encode()
        h[988:1000] = np.array([1, 2, 1000], "<i4").tobytes()
        rows = np.c_[(voxel + 0.5) * s, np.zeros(10)].astype("<f4")
        with open(sys.argv[1], "wb") as fh:
            fh.write(bytes(h) + np.array([10], "<i4").tobytes() + rows.tobytes())
        read = nib.streamlines.load(sys.argv[1]).streamlines[0]
        seen = (np.c_[rows[:, :3] / s.astype(F) - 0.5, np.ones(10)] @ m.astype(F).T)[:, :3]
        theirs = ((true + 0.5) * s / s - 0.5) / s
        off = [float(np.abs(x - true).max()) for x in (read, seen, theirs)]
        print(f"voxels {size}: the default file in nibabel {off[0]:.1e} mm off, in freeview {off[1]:.1e}; FreeSurfer's in freeview {off[2]:.2g}")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
