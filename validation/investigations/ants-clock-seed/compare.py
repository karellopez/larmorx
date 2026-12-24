# SPDX-License-Identifier: Apache-2.0
"""ImageMath's operations that draw random voxels, with ANTs' clock held: are ANTs' files and
larmorx's the same bytes? Usage: compare.py <ANTs' bin folder> <the larmorx program> <new folder>"""

import gzip
import os
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
TIME, CLOCK = 1_700_000_000, 4242  # clock.c's


def seed(time: int, clock: int) -> int:
    """The seed ITK's generator takes from the clock (itkMersenneTwisterRandomVariateGenerator.cxx,
    ``hash``), as ``ANTS_RANDOM_SEED`` gives it: a program's second generator adds 1."""

    def mix(value: int) -> int:
        h = 0
        for byte in value.to_bytes(8, "little"):
            h = (h * 257 + byte) & 0xFFFFFFFF
        return h

    value = ((mix(time) ^ mix(clock)) + 1) & 0xFFFFFFFF
    return value - ((value >> 31) << 32)


def inputs(folder: Path) -> None:
    from scipy.ndimage import gaussian_filter

    rng = np.random.default_rng(3)
    big = gaussian_filter(rng.normal(size=(80, 74)), 2.5)
    big = (big - big.min()) / np.ptp(big)
    marks = np.zeros((70, 64))
    for k, at in enumerate(((12, 12), (50, 15), (30, 30), (15, 48), (52, 50)), 1):
        marks[at] = k
    for name, data in (("a", big[4:74, 4:68]), ("b", big[7:77, 6:70] * 0.95), ("marks", marks)):
        nib.save(nib.Nifti1Image(data.astype(np.float32), np.eye(4)), folder / f"{name}.nii")


def main() -> int:
    ants, larmorx, out = (Path(a).resolve() for a in sys.argv[1:4])
    out.mkdir(parents=True)
    inputs(out)
    library = out / "clock.so"
    subprocess.run(["cc", "-shared", "-fPIC", "-o", library, HERE / "clock.c"], check=True)
    env = {
        **os.environ,
        "ANTS_RANDOM_SEED": str(seed(TIME, CLOCK)),
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1",
        "LARMORX_UPSTREAM_DEFECTS": "reproduce",
    }
    a, b, marks = (str(out / f"{n}.nii") for n in ("a", "b", "marks"))
    differing = 0
    for name, args in (
        ("samples", ["2", "o.csv", "RandomlySampleImageSetToCSV", "12", a, b, a]),
        ("match", ["2", "o", "MatchBlobs", a, marks, b, "20", "5", "0.3"]),
        ("match-few", ["2", "o", "MatchBlobs", a, marks, b, "6", "3", "1.5"]),
    ):
        folders = []
        for who, program, extra in (
            ("ants", [str(ants / "ImageMath")], {"LD_PRELOAD": str(library)}),
            ("larmorx", [str(larmorx), "ants", "ImageMath"], {}),
        ):
            folder = out / f"{name}-{who}"
            folder.mkdir()
            subprocess.run([*program, *args], cwd=folder, env={**env, **extra}, check=True, capture_output=True)  # fmt: skip
            folders.append(folder)
        names = sorted({p.name for f in folders for p in f.iterdir()})
        for file in names:
            data = [(f / file).read_bytes() if (f / file).exists() else b"" for f in folders]
            data = [gzip.decompress(d) if d[:2] == b"\x1f\x8b" else d for d in data]
            differing += data[0] != data[1]
            print(f"{name}/{file}: {'the same bytes' if data[0] == data[1] else 'DIFFERENT'}")
    return int(differing > 0)


if __name__ == "__main__":
    sys.exit(main())
