# SPDX-License-Identifier: Apache-2.0
"""How the voxels of an image with twelve bits a voxel lie in their bytes (DCM-35).

    python -I twelve_bits.py <file> [--rows 256] [--columns 256]

The file: ``MR-MONO2-12-angio-an1.acr`` of GDCM's test data (github.com/malaterre/gdcmData), 98,954 bytes,
SHA-256 57e48e8566a04e06465c621869f7ca82a451424b14dd41f41095cb2c667082cd; not kept here. Its voxels
are the file's last bytes. For each way of taking two voxels from three bytes: the largest value,
the mean, and the mean difference of neighbours along the rows and the columns. A right way gives a
smooth image.
"""

import argparse

import numpy as np

ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
ap.add_argument("file")
ap.add_argument("--rows", type=int, default=256)
ap.add_argument("--columns", type=int, default=256)
args = ap.parse_args()
with open(args.file, "rb") as f:
    data = np.frombuffer(f.read(), np.uint8)
size = args.rows * args.columns * 3 // 2
a, b, c = data[len(data) - size :].astype(int).reshape(-1, 3).T
ways = {
    "dcm2niix": (a << 4 | b >> 4, b | c << 8),
    "DICOM (PS3.5 8.1.1)": (a | (b & 15) << 8, b >> 4 | c << 4),
    "most significant first": (a << 4 | b >> 4, (b & 15) << 8 | c),
}
for name, pair in ways.items():
    image = np.stack(pair, -1).reshape(args.rows, args.columns).astype(float)
    across, down = (np.abs(np.diff(image, axis=k)).mean() for k in (1, 0))
    print(
        f"{name:24s} largest {image.max():5.0f}  mean {image.mean():6.1f}  "
        f"neighbours differ by {across:6.1f} across, {down:6.1f} down"
    )
first, second = ways["DICOM (PS3.5 8.1.1)"]
theirs = ways["dcm2niix"]
sixteenth = ((theirs[0] >> 4) == first).sum() + ((theirs[1] >> 4) == second).sum()
print(
    f"dcm2niix's value is sixteen times DICOM's, plus up to 15, in {sixteenth} of {2 * len(first)}"
)
