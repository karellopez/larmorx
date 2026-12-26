# SPDX-License-Identifier: Apache-2.0
"""FS-1062, measured: where ``--subsample 200`` (sMRIPrep's) puts the voxels it keeps.

A registration step of a large head takes one voxel of every eight. FreeSurfer writes each one's equation with its
place in the small grid, half of its place in the image. Pairs of heads of more than 200 voxels on every axis are
registered with sMRIPrep's settings three ways: whole (no ``--subsample``), subsampled as FreeSurfer, subsampled with
the voxels' own places (larmorx's default). How far the two subsampled ends lie from the whole one: the angle, and the
head's mean displacement. Pairs: recorded heads beside a copy turned, moved, shaded and made noisy here (the turn is
known, so the distance to it is measured too), one person's two sessions (ds000114), and two scans of one session
given in a folder (ds005454-sub-16's, whose registration converges neither way). Into ``results/subsample-places.json``.

    python -P validation/investigations/freesurfer-cleanroom-volumes/subsample_places.py <larmorx> [<folder of a.nii.gz and b.nii.gz>]
"""

from __future__ import annotations

import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

from larmorx_validation.parity.freesurfer_robust_register import subject_of

RESULTS = Path(__file__).resolve().parent / "results" / "subsample-places.json"
# (the scan itself where it is large enough, else the head on 256 voxels a side)
HEADS = {"ds000005-sub-01-classic": "orig", "ds000228-sub-pixar008-classic": "orig", "ds002422-sub-02-classic": "orig", "ds004173-sub-603309-classic": "orig", "ds005003-sub-RS001-classic": "orig", "ds000256-sub-CTS203-classic-t2pial": "rawavg", "ds005454-sub-16-classic": "rawavg"}  # fmt: skip
SESSIONS = ("ds000114-sub-01-classic-tp1", "ds000114-sub-01-classic-tp2")
CALL = "mri_robust_register --satit --iscale --lta o.lta"
WAYS = {
    "whole": ("reproduce", ""),
    "FreeSurfer's places": ("reproduce", "--subsample 200"),
    "their own places": ("fix", "--subsample 200"),
}


def volume(path: Path) -> tuple[np.ndarray, np.ndarray]:
    image = nib.load(path)
    data = np.asarray(image.dataobj, np.float32)
    return data.reshape(data.shape[:3]), image.affine


def turned(data: np.ndarray, affine: np.ndarray, seed: int) -> tuple[np.ndarray, np.ndarray]:
    """A copy of the head turned (2 to 6 degrees an axis) and moved (2 to 6 mm), 15 % shaded, with noise."""
    rng = np.random.default_rng(seed)
    drawn = rng.uniform(2, 6, 6) * rng.choice([-1, 1], 6)
    known = np.eye(4)
    known[:3, :3] = nib.eulerangles.euler2mat(*np.radians(drawn[:3]))
    known[:3, 3] = drawn[3:]
    m = np.linalg.inv(affine) @ known @ affine
    copy = ndimage.affine_transform(data, m[:3, :3], m[:3, 3], data.shape, order=1)
    shade = 1 + 0.15 * np.linspace(-1, 1, data.shape[1])[None, :, None]
    noise = rng.normal(0, 0.01 * np.percentile(data, 99), data.shape)
    return np.clip(copy * shade * 1.1 + noise, 0, None), known


def ras(lta: Path, moving: np.ndarray, target: np.ndarray) -> np.ndarray:
    text = lta.read_text()
    rows = re.search(r"1 4 4\n((?:.*\n){4})", text)
    m = np.array([[float(v) for v in row.split()] for row in rows[1].splitlines()])
    voxels = int(re.search(r"type\s*=\s*(\d+)", text)[1]) == 0
    return target @ m @ np.linalg.inv(moving) if voxels else m


def apart(a: np.ndarray, b: np.ndarray, points: np.ndarray) -> dict[str, float]:
    turn = (a @ np.linalg.inv(b))[:3, :3]
    angle = np.degrees(np.arctan2(np.linalg.norm(turn - turn.T) / np.sqrt(8), (np.trace(turn) - 1) / 2))  # fmt: skip
    moved = np.linalg.norm((points @ (a - b).T)[:, :3], axis=1)
    return {"degrees": round(float(angle), 4), "mm": round(float(moved.mean()), 4)}


def main() -> int:
    larmorx = sys.argv[1]
    rows = {}
    with tempfile.TemporaryDirectory() as name:
        folder = Path(name)

        def pair(what: str, moving: Path, target: Path, known: np.ndarray | None = None) -> None:
            (_, affine), (data, onto) = volume(moving), volume(target)
            where = np.argwhere(data > np.percentile(data, 80))[::997]
            points = np.c_[nib.affines.apply_affine(affine, where), np.ones(len(where))]
            ends = {}
            for way, (mode, option) in WAYS.items():
                words = [larmorx, "--n-threads", "4", "--upstream-defects", mode, "--implementation", "clean-room", "freesurfer", *f"{CALL} {option}".split(), "--mov", str(moving), "--dst", str(target)]  # fmt: skip
                run = subprocess.run(words, cwd=folder, capture_output=True, check=False)
                if run.returncode:
                    raise SystemExit(run.stderr.decode(errors="replace")[-500:])
                ends[way] = ras(folder / "o.lta", affine, onto)
            row = {way: {"from the whole registration": apart(ends[way], ends["whole"], points)} for way in WAYS}  # fmt: skip
            for way, end in ends.items() if known is not None else ():
                row[way]["from the known turn"] = apart(end, known, points)
            rows[what] = {"voxels": list(data.shape), **row}
            print(what, json.dumps(row), flush=True)

        for k, (run, which) in enumerate(HEADS.items()):
            subject = subject_of(run)
            if subject is None:
                print(run, "was not found")
                continue
            head = subject / "mri" / f"{which}.mgz"
            data, affine = volume(head)
            copy, known = turned(data, affine, 1062 + k)
            nib.save(nib.MGHImage(copy.astype(np.float32), affine), folder / "copy.mgz")
            pair(f"{run.split('-classic')[0]}, a turned copy", folder / "copy.mgz", head, known)
        sessions = [subject_of(run) for run in SESSIONS]
        if None not in sessions:
            two = [s / "mri" / "orig.mgz" for s in sessions]
            pair("ds000114-sub-01, its two sessions", two[1], two[0])
        if len(sys.argv) > 2:
            scans = Path(sys.argv[2])
            pair("ds005454-sub-16, two scans", scans / "b.nii.gz", scans / "a.nii.gz")
    RESULTS.write_text(json.dumps({"call": f"{CALL} [--subsample 200]", "pairs": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
