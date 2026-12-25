# SPDX-License-Identifier: Apache-2.0
"""What ``mri_fill`` does without a segmentation, by volumes made so that its answers tell its steps; each is
filled by FreeSurfer's program and by larmorx's, and the volumes that differ are named (2026-12-24).

- ``pons``: a brainstem of a chosen outline in one sagittal slice, in a volume where each row's horizontal plane
  has an area of its own: the area FreeSurfer prints says at which row it looked for the pons. It showed that a
  step of the outline forward past every row before counts, that the pons is then in the row above it (or in the
  row itself, where the row above does not reach so far), that the outline begins with the closed slice's front,
  and that the backup plan looks at runs up to the same thickness as the first plan.
- ``touching``: the halves of a head with rough surfaces, the planes given: how many voxels each pass fills where
  a half touches itself by an edge or a corner. It showed which voxel is filled: of those with a difference along
  the first of the two axes on which the differences change their sign.
- ``turns``: seeded heads whose halves overlap: voxels as near to both go to the left and the right in turn, anew
  in each pass.

    python -P validation/investigations/freesurfer-cleanroom-volumes/planes.py <kind> <count> <first seed> <larmorx>
"""

from __future__ import annotations

import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_fill as fill
from larmorx_validation.parity import freesurfer_mgh as mgh

N, COLUMN = 100, 30
#: What a step says of itself: the areas of the planes, the voxels filled where a half touches itself, the
#: voxels that both halves claim.
SAID = re.compile(r"area\[0\] = \d+|\d+ voxels filled\n|\d+: +\d+ ambiguous voxels")


def outline(rng: np.random.Generator) -> np.ndarray:
    """A brainstem's outline (row, column), its front and its back wandering, with steps, holes and specks."""
    plane = np.zeros((N, N), bool)
    kind = rng.integers(4)
    bottom, top = int(rng.integers(70, 92)), int(rng.integers(5, 25))
    back = float(rng.integers(25, 40))
    front = back + int(rng.integers(4, 45))
    for y in range(bottom, top - 1, -1):
        front += rng.integers(-2, 3) if rng.random() < 0.25 else 0
        back += rng.integers(-2, 3) if rng.random() < 0.1 else 0
        front += rng.choice([-9, -7, -6, -5, 5, 6, 7, 8, 12]) if rng.random() < 0.04 else 0
        front = min(max(front, back + 1), N - 3)
        plane[y, int(back) : int(front) + 1] = True
        if rng.random() < 0.08:
            hole = int(rng.integers(int(back), int(front) + 1))
            plane[y, hole : hole + int(rng.integers(1, 4))] = False
        if kind == 1 and rng.random() < 0.3:
            at = int(rng.integers(0, N - 12))
            plane[y, at : at + int(rng.integers(1, 12))] = True
        if kind == 2 and rng.random() < 0.06:
            plane[y] = False
    return plane


def pons(rng: np.random.Generator, folder: Path) -> str:
    plane = outline(rng)
    v = np.zeros((N, N, N), np.uint8)
    v[COLUMN - 5 : COLUMN + 6] = plane * 110
    v[COLUMN + 6] = 110
    for y in range(N):
        # (the plane of row y holds 2,000 voxels and 20 more for each row)
        full, part = divmod(2000 + 20 * y - 11 * int(plane[y].sum()) - N, N)
        v[COLUMN + 7 : COLUMN + 7 + full, y] = 110
        v[COLUMN + 7 + full, y, :part] = 110
    mgh.write(folder / "r.mgz", mgh.mgh(v, kind=mgh.UCHAR))
    return f"-ccmask -C {N / 2 - COLUMN} 0 0 r.mgz"


def touching(rng: np.random.Generator, folder: Path) -> str:
    n = int(rng.integers(30, 40))
    v, _ = fill.head(rng, (n, n, n), 2.0)
    on = np.pad(v > 0, 1)
    near = [np.roll(on, s, a)[1:-1, 1:-1, 1:-1] for a in range(3) for s in (-1, 1)]
    on = on[1:-1, 1:-1, 1:-1]
    surface = np.logical_or.reduce([near_ != on for near_ in near])
    rough = surface & (rng.random(v.shape) < rng.choice([0.05, 0.15, 0.3]))
    mgh.write(folder / "r.mgz", mgh.mgh(np.where(rough, np.where(on, 0, 110), v), kind=mgh.UCHAR, voxel=(2.0,) * 3))  # fmt: skip
    return f"-T 0 -C 0 0 {n / 4} -P 0 0 {-n / 2} r.mgz"


def turns(rng: np.random.Generator, folder: Path) -> str:
    line = fill.draw(rng, folder).replace("-segmentation rseg.mgz ", "")
    return " ".join(w for w in line.split()[1:-1] if w not in ("-lhonly", "-rhonly"))


KINDS: dict[str, Callable[[np.random.Generator, Path], str]] = {
    "pons": pons,
    "touching": touching,
    "turns": turns,
}


def main() -> int:
    make, count, first, larmorx = KINDS[sys.argv[1]], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]  # fmt: skip
    home = freesurfer_env()
    original = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "OMP_NUM_THREADS": "1", **home}  # fmt: skip
    wrong = refused = steps = 0
    for seed in range(first, first + count):
        with tempfile.TemporaryDirectory() as name:
            folder = Path(name)
            words = make(np.random.default_rng(seed), folder).split()
            answers = []
            for program, env in (
                (["mri_fill"], original),
                ([larmorx, "freesurfer", "mri_fill"], {"LARMORX_UPSTREAM_DEFECTS": "reproduce"}),
            ):
                out = folder / f"{len(answers)}.mgh"
                done = subprocess.run([*program, *words, out.name], cwd=folder, env=env, capture_output=True, check=False)  # fmt: skip
                said = SAID.findall(done.stderr.decode("latin-1"))
                voxels = b""
                if out.exists():
                    whole = out.read_bytes()
                    voxels = whole[: 284 + int(np.prod(np.frombuffer(whole, ">i4", 3, 4)))]
                answers.append((done.returncode, said, voxels))
        steps += len(answers[0][1])
        refused += answers[0][0] != 0
        if answers[0] != answers[1]:
            wrong += 1
            print(f"seed {seed}: FreeSurfer {answers[0][:2]}, larmorx {answers[1][:2]}")
    print(
        f"{count} volumes, {steps} steps told, {refused} not filled by FreeSurfer: {wrong} differ"
    )
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
