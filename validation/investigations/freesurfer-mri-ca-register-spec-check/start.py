# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_register -align`: the new linear start (specs/freesurfer-mri-ca-register.md §4.13) and FS-2460, from outside: the nodes' places
FreeSurfer's program writes with no step of the registration (`-N 0`) beside those of ONE linear step towards the targets that the
structures' own affines give (the array file the same run leaves), and beside the targets' own best affine."""

import re
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))  # `python -P` leaves it out
from shared import trials as t


def transforms(array: str, said: str) -> dict[int, np.ndarray]:
    """The array file's matrices by label: the file names none, the program's lines show each structure's matrix before its name."""
    lines = array.splitlines()
    held = [
        np.array([[float(x) for x in lines[i + 1 + k].split()] for k in range(4)])
        for i, line in enumerate(lines)
        if line.startswith("1 4 4")
    ]
    shown: dict[int, np.ndarray] = {}
    rows: list[list[float]] = []
    for line in said.splitlines():
        if re.fullmatch(r"(\s*-?\d+\.\d+){4};", line):
            rows.append([float(x) for x in line.rstrip(";").split()])
        elif (m := re.search(r"\((\d+)\): linear fit", line)) and len(rows) >= 4:
            shown.setdefault(int(m[1]), np.array(rows[-4:]))
            rows = []
    out: dict[int, np.ndarray] = {}
    for m in held:
        label, away = min(((k, np.abs(v - m).max()) for k, v in shown.items()), key=lambda x: x[1])
        assert away < 1e-4, "a matrix of the array was not shown"
        out.setdefault(label, m)
    return out


def main() -> None:
    r = t.run("-levels 1 -N 0 -LABEL 0 -VF v.txt -align" + t.E1)
    moves = transforms(r["o_array.lta"].decode(), r["output"])
    _, priors = t.gca("a.gca")
    start = t.placed()
    target = np.full(start.shape, np.nan)
    for i in np.ndindex(32, 32, 32):
        p = priors[i][0]
        if p:
            m = moves.get(max(p, key=lambda x: x[1])[0])
            if m is not None:
                target[i] = (m @ [*start[i], 1])[:3]
    has = ~np.isnan(target[..., 0])
    a = np.c_[start[has], np.ones(has.sum())]
    best = np.linalg.lstsq(a, target[has], rcond=None)[0]
    every = np.c_[start.reshape(-1, 3), np.ones(start[..., 0].size)]
    end = np.asarray(r["morph"]["pos"], float).reshape(-1, 3)
    old = every[:, :3]
    whole = every @ best
    one = 0.9 * old + 0.1 * whole
    far = lambda x: float(np.abs(end - x).max())  # noqa: E731
    print(
        f"{has.sum()} nodes with a target, {np.nanmax(np.abs(target - start)):.3f} voxels away at most; {len(moves)} transforms"
    )
    print(
        f"FreeSurfer's nodes: {far(old):.4f} voxels from where they started, {far(one):.4f} from one linear step, {far(whole):.4f} from the targets' own affine, at most"
    )


if __name__ == "__main__":
    main()
