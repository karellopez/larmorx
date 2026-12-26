# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-mris-place-surface.md`` §9 at the volume's end: small made heads whose surface touches it, the model beside
FreeSurfer 8.2.0's own program (closed: README.md).

    ends.py --model <binary> --work <folder> [--heads 24] [--first 0]

A thin cortex round a sphere that touches the last column, the last row, the first slice or a corner; the segmentation's far side holds labels
drawn at random, so what is read for a place past the end shows. The last slice is left out: past it FreeSurfer reads memory (FS-2254).
Exit status 1 when a coordinate or a line differs. In a memory box of 4 GiB.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import more  # noqa: E402
import place  # noqa: E402

N = np.array((44, 42, 46))
MDC = np.array([[-1, 0, 0], [0, 0, 1], [0, -1, 0]], float)


def ball(times: int) -> tuple[np.ndarray, np.ndarray]:
    """An octahedron, its faces cut in four again and again."""
    p = [(1, 0, 0), (0, 1, 0), (0, 0, 1), (-1, 0, 0), (0, -1, 0), (0, 0, -1)]
    f = [(0, 1, 2), (1, 3, 2), (3, 4, 2), (4, 0, 2), (1, 0, 5), (3, 1, 5), (4, 3, 5), (0, 4, 5)]
    for _ in range(times):
        middle: dict[tuple[int, int], int] = {}

        def mid(a: int, b: int, middle: dict = middle) -> int:
            key = (min(a, b), max(a, b))
            if key not in middle:
                q = np.array(p[a]) + np.array(p[b])
                p.append(tuple(q / np.linalg.norm(q)))
                middle[key] = len(p) - 1
            return middle[key]

        f = [t for a, b, c in f for ab, bc, ca in [(mid(a, b), mid(b, c), mid(c, a))] for t in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))]  # fmt: skip
    return np.array(p, float), np.array(f)


def volume(path: Path, a: np.ndarray) -> None:
    h = nib.freesurfer.mghformat.MGHHeader()
    h.set_data_shape(a.shape)
    h.set_data_dtype(a.dtype)
    h["delta"], h["Mdc"], h["Pxyz_c"], h["goodRASFlag"] = 1, MDC, 0, 1
    nib.save(nib.MGHImage(a, None, h), path)


def surface(path: Path, voxels: np.ndarray, faces: np.ndarray) -> None:
    p = np.stack([N[0] / 2 - voxels[:, 0], voxels[:, 2] - N[2] / 2, N[1] / 2 - voxels[:, 1]], -1)
    info = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz", "volume": N,
            "voxelsize": np.ones(3), "xras": MDC[0], "yras": MDC[1], "zras": MDC[2], "cras": np.zeros(3)}  # fmt: skip
    nib.freesurfer.write_geometry(str(path), p, faces, create_stamp="made", volume_info=info)


def make(folder: Path, seed: int) -> None:
    rng = np.random.default_rng(1000 + seed)
    for d in ("mri", "surf", "label"):
        (folder / d).mkdir(parents=True, exist_ok=True)
    unit, faces = ball(4)
    faces = faces[:, ::-1]  # the axes of the voxels are a mirror image of the surface's
    r = rng.uniform(9, 12)
    centre = N / 2 + rng.uniform(-3, 3, 3)
    kind, past = seed % 4, rng.uniform(-0.4, 0.45)
    if kind in (0, 3):
        centre[0] = N[0] - 1 + past - r
    if kind in (1, 3):
        centre[1] = N[1] - 1 + past - r
    if kind == 2:
        centre[2] = r - past
    waves = sum(rng.uniform(0.05, 0.2) * np.sin(unit @ rng.normal(0, 4, 3) + rng.uniform(0, 6)) for _ in range(4))  # fmt: skip
    white = centre + unit * (r + waves - 0.3)[:, None]
    pial = white + unit * (0.3 + 0.15 * rng.uniform(-1, 1, len(unit)))[:, None]
    grid = np.moveaxis(np.indices(tuple(N)), 0, -1).astype(float)
    away = np.linalg.norm(grid - centre, axis=-1)
    seg = np.where(away < r - 1.5, 2, np.where(away < r + 2.5, 3, 0)).astype(np.int32)
    odd = rng.uniform(size=seg.shape) < 0.25
    seg[odd & (away > r + 3)] = rng.choice((0, 3, 8, 42, 24, 2), int((odd & (away > r + 3)).sum()))
    t2 = np.clip(np.where(away < r - 1.5, 90, np.where(away < r + 4, 170, 20)) + rng.normal(0, 12, seg.shape), 1, 250)  # fmt: skip
    t1 = np.clip(np.where(away < r - 0.5, 110, np.where(away < r + 2, 70, 10)) + rng.normal(0, 3, seg.shape), 0, 255)  # fmt: skip
    volume(folder / "mri" / "aseg.presurf.mgz", seg)
    volume(folder / "mri" / "T2.mgz", np.rint(t2).astype(np.uint8))
    volume(folder / "mri" / "brain.finalsurfs.mgz", np.rint(t1).astype(np.uint8))
    volume(folder / "mri" / "wm.mgz", np.where(away < r - 0.5, 110, 0).astype(np.uint8))
    for name, q in (("white", white), ("pial.T1", pial)):
        surface(folder / "surf" / f"lh.{name}", q, faces)
    stats = {"white_inside_hi": 120, "white_border_hi": 100, "white_border_low": 70, "white_outside_low": 60, "white_outside_hi": 100, "pial_inside_hi": 95,
             "pial_border_hi": 80, "pial_border_low": 50, "pial_outside_low": 10, "pial_outside_hi": 75, "gray_mean": 70, "white_mean": 110, "MID_GRAY": 85, "hemicode": 1}  # fmt: skip
    (folder / "surf" / "autodet.gw.stats.lh.dat").write_text("".join(f"{k} {v}\n" for k, v in stats.items()))  # fmt: skip
    rows = "".join(f"{v} 0 0 0 0\n" for v in range(len(unit)))
    for name in ("cortex", "cortex+hipamyg"):
        (folder / "label" / f"lh.{name}.label").write_text(f"#!ascii label\n{len(unit)}\n{rows}")
    table = np.array([[25, 5, 25, 0, 1639705], [100, 25, 0, 0, 6500]])
    nib.freesurfer.write_annot(str(folder / "label" / "lh.aparc.annot"), np.zeros(len(unit), int), table, ["unknown", "insula"], fill_ctab=False)  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("--model", required=True)
    ap.add_argument("--work", required=True)
    ap.add_argument("--heads", type=int, default=24)
    ap.add_argument("--first", type=int, default=0)
    args = ap.parse_args()
    bad = 0
    for seed in range(args.first, args.first + args.heads):
        head, out = more.IN / "ends" / str(seed), Path(args.work) / f"end-{seed}"
        if not (head / "label" / "lh.aparc.annot").is_file():
            make(head, seed)
        place.prep(argparse.Namespace(subject=str(head), hemi="lh", which="pial.T2", out=str(out), set=[]))  # fmt: skip
        (out / "points.txt").write_text("")
        env = {**os.environ, **more.careg.freesurfer_env(), "OMP_NUM_THREADS": "1"}
        run = subprocess.run([args.model, str(out)], capture_output=True, text=True, env=env)
        if run.returncode:
            print(f"{seed}: the model ended with {run.returncode}: {run.stdout[-200:]}")
            bad += 1
            continue
        theirs, text = more.official(f"end-{seed}", [*more.call("lh", "pial.T2", head), "--mmvol", str(head / "mri" / "T2.mgz"), "T2"])  # fmt: skip
        p, q = place.surface(theirs)[0], np.fromfile(out / "out.f32", "<f4").reshape(-1, 3)
        a, b = more.lines(text), more.lines(run.stdout)
        wrong = sum(x != y for x, y in zip(a, b, strict=False)) + abs(len(a) - len(b))
        moved = int((p != q).any(1).sum())
        bad += bool(wrong or moved)
        print(f"{seed}: {len(p)} vertices, {moved} differ; {len(a)} lines, {wrong} differ", flush=True)  # fmt: skip
        shutil.rmtree(out)
    print("ALL THE SAME" if not bad else f"{bad} HEADS DIFFER")
    return int(bool(bad))


if __name__ == "__main__":
    sys.exit(main())
