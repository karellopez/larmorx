#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""ECAT 7 files whose last frames lie behind 2 GiB (DCM-129): what dcm2niix and larmorx make of them, and
nibabel's reading. The files have holes: a few hundred kilobytes on the disk.

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/dcm2niix/large_ecat.py <folder> \\
        <dcm2niix> <larmorx>
"""

import random
import struct
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import made_foreign

BLOCK = 512


def frames(b: bytes) -> list[tuple[int, int, int]]:
    """(entry's place in the file, first block, last block) of the first list's frames."""
    used = struct.unpack_from(">i", b, BLOCK + 12)[0]
    at = [BLOCK + 16 + 16 * k for k in range(used)]
    return [(a, *struct.unpack_from(">2i", b, a + 4)) for a in at]


def moved(source: Path, target: Path, first: int, by: int) -> None:
    """The file with its frames from the ``first``-th on ``by`` blocks further back."""
    b = bytearray(source.read_bytes())
    pieces = []
    for place, begin, end in frames(bytes(b))[first:]:
        pieces.append(((begin - 1 + by) * BLOCK, bytes(b[(begin - 1) * BLOCK : end * BLOCK])))
        struct.pack_into(">2i", b, place + 4, begin + by, end + by)
    with target.open("wb") as f:
        f.write(b)
        for at, piece in pieces:
            f.seek(at)
            f.write(piece)


def main() -> None:
    root, *programs = sys.argv[1:]
    root = Path(root).resolve()
    seed = done = 0
    while done < 6:
        seed += 1
        made = root / f"made{seed}"
        made.mkdir(parents=True)
        made_foreign.ecat(made, "x", random.Random(seed), clean=True)
        source = next(made.glob("*"))
        b = source.read_bytes()
        if b[:6] != b"MATRIX" or not 2 < len(frames(b)) < 31:
            continue
        done += 1
        # (4,194,304 blocks are 2 GiB, 8,388,608 are 4 GiB: 32 bits begin at 0 again)
        by = [4_194_304, 5_000_000, 8_388_608][done % 3]
        case = root / f"case{seed}"
        case.mkdir()
        moved(source, case / "x.v", 2, by)
        truth = np.asarray(nib.ecat.load(source).get_fdata())
        for program in programs:
            modes = [[]] if "larmorx" not in Path(program).name else [["reproduce"], ["fix"]]
            for mode in modes:
                out = root / f"out{seed}-{Path(program).name}-{''.join(mode)}"
                out.mkdir()
                own = ["--upstream-defects", *mode, "dcm2niix"] if mode else []
                call = [program, *own, "-b", "n", "-z", "n", "-f", "x", "-o", str(out), str(case)]
                p = subprocess.run(call, capture_output=True, text=True, check=False)
                images = sorted(out.glob("*.nii"))
                said = f"{len(images)} images"
                if images:
                    got = np.asarray(nib.load(images[0]).dataobj, "f8")
                    right = got.shape[3:] == truth.shape[3:]
                    # (other axes: the values, frame by frame)
                    ours = np.sort(got.reshape(-1, got.shape[-1]), 0)
                    theirs = np.sort(truth.reshape(-1, truth.shape[-1]), 0)
                    right = right and np.allclose(ours, theirs, rtol=1e-5)
                    said += f", every frame's values as nibabel's: {right}"
                last = [x for x in (p.stdout + p.stderr).splitlines() if "ECAT" in x][-1:]
                print(f"seed {seed}, {by} blocks: {Path(program).name} {''.join(mode):9} "
                      f"status {p.returncode}, {said} {last}")  # fmt: skip


if __name__ == "__main__":
    main()
