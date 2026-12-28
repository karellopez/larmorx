# SPDX-License-Identifier: Apache-2.0
"""How near does mri_robust_register come to a move that is known, as FreeSurfer does it (`--upstream-defects reproduce`, equal to its
program) and with FS-1062 corrected (the default)?

    python -P validation/investigations/robust-known-moves/known.py <workspace> <larmorx program> <output folder>

Four recorded heads (orig.mgz), each turned (up to 0.1 rad about each axis), moved (up to 7 mm), shaded, scaled and disturbed seven times
with seeded numbers; `--satit --iscale` with `--subsample 200`, `--subsample 128` and without. The measure: how far the points of the head's
brighter fifth land from where the known move puts them, their mean in mm."""

from __future__ import annotations

import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

HEADS, MOVES = ("ds002422", "ds000256", "ds000228", "ds005003"), 7
WAYS = [("reproduce", 200), ("fix", 200), ("reproduce", 128), ("fix", 128), ("fix", 0)]


def head(workspace: Path, name: str) -> Path:
    run = next((workspace / "oracles/freesurfer-8.2.0/runs").glob(f"{name}*-classic*"))
    subjects = (p for p in (run / "subjects").glob("sub-*") if not p.is_symlink())
    return next(p for p in subjects if (p / "mri").is_dir()) / "mri/orig.mgz"


def moved(
    a: np.ndarray, affine: np.ndarray, rng: np.random.Generator
) -> tuple[np.ndarray, np.ndarray]:
    """The head after a known move of the world, with a shade, another brightness and noise."""
    t = np.eye(4)
    t[:3, :3] = nib.eulerangles.euler2mat(*rng.uniform(-0.1, 0.1, 3))
    t[:3, 3] = rng.uniform(-7, 7, 3)
    m = np.linalg.inv(affine) @ t @ affine
    b = ndimage.affine_transform(a, m[:3, :3], m[:3, 3], a.shape, order=1)
    x = np.linspace(-1, 1, a.shape[1])[None, :, None]
    b = b * (1 + rng.uniform(-0.2, 0.2) * x) * rng.uniform(0.85, 1.2)
    return (b + rng.normal(0, 0.01 * np.percentile(a, 99), a.shape)).clip(0), t


def distance(lta: Path, target: nib.MGHImage, known: np.ndarray) -> float:
    text = lta.read_text(encoding="utf-8")
    rows = re.search(r"1 4 4\n((?:.*\n){4})", text)[1].splitlines()
    found = np.array([[float(v) for v in r.split()] for r in rows])
    if int(re.search(r"type\s*=\s*(\d+)", text)[1]) != 1:  # voxels to voxels: to the world's
        found = target.affine @ found @ np.linalg.inv(target.affine)
    a = np.asarray(target.dataobj)
    at = np.argwhere(a > np.percentile(a, 80))[::4999]
    points = np.c_[nib.affines.apply_affine(target.affine, at), np.ones(len(at))]
    ways = (known, np.linalg.inv(known))  # (the transform goes from the moved head to the other)
    return min(
        float(np.linalg.norm((points @ (found @ g).T - points)[:, :3], axis=1).mean()) for g in ways
    )


def main(workspace: Path, program: Path, out: Path) -> int:
    out.mkdir(parents=True, exist_ok=True)
    rng = np.random.default_rng(1062)
    known: dict[tuple[str, int], np.ndarray] = {}
    for name in HEADS:
        v = nib.load(head(workspace, name))
        a = np.asarray(v.dataobj, "f8")
        a = a.reshape(a.shape[:3])
        nib.save(nib.MGHImage(a.astype("f4"), v.affine), out / f"{name}.mgz")
        for q in range(MOVES):
            b, known[name, q] = moved(a, v.affine, rng)
            nib.save(nib.MGHImage(b.astype("f4"), v.affine), out / f"{name}.{q}.mgz")

    def run(job: tuple[str, int, str, int]) -> float:
        name, q, mode, sub = job
        lta = out / f"{name}.{q}.{mode}.{sub}.lta"
        words = [
            "mri_robust_register",
            "--mov",
            out / f"{name}.{q}.mgz",
            "--dst",
            out / f"{name}.mgz",
        ]
        words += ["--lta", lta, "--satit", "--iscale"] + (["--subsample", str(sub)] if sub else [])
        call = [program, "--n-threads", "3", "--upstream-defects", mode, "freesurfer", *words]
        subprocess.run(call, check=True, capture_output=True)
        return distance(lta, nib.load(out / f"{name}.mgz"), known[name, q])

    left = {}
    with ThreadPoolExecutor(5) as pool:
        for mode, sub in WAYS:
            jobs = [(n, q, mode, sub) for n in HEADS for q in range(MOVES)]
            r = left[mode, sub] = np.array(list(pool.map(run, jobs)))
            print(
                f"{mode:9} subsample {sub:3}: median {np.median(r):.4f} mean {r.mean():.4f} mm, {len(r)} moves",
                flush=True,
            )
    for sub in (200, 128):
        nearer = left["fix", sub] < left["reproduce", sub]
        heads = nearer.reshape(len(HEADS), MOVES).sum(axis=1).tolist()
        print(
            f"subsample {sub}: the correction nearer in {nearer.sum()} of {len(nearer)}, by head {heads}"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(*(Path(a).resolve() for a in sys.argv[1:4])))
