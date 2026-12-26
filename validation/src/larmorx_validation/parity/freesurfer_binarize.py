# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_binarize`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_binarize.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`),
FreeSurfer on one thread: on more its matching shares a counter between them (FS-1018). No run is
stored in the oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, compare, folder, times
from larmorx_validation.parity.freesurfer_mri_info import draw_axes, recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-binarize"
PROGRAM = "mri_binarize"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = (
    "FS-1021",
    "FS-1027",
    "FS-53",
    "FS-58",
    "FS-495",
    "FS-496",
    "FS-1020",
    "FS-1023",
    "FS-1026",
    "FS-167",
    "FS-504",
)


def mask(text: str) -> str:
    """The time stamp of ``--all-info`` hidden."""
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


TABLE = "#a table\n  0 Unknown 0 0 0 0\n  2 White 245 245 245 0\n  3 Cortex 205 62 78 0\n 17 Hippo 220 216 20 0\n 41 Right 0 225 0 0\n255 CC 0 0 192 0\n"
LABELS = [0, 0, 0, 2, 3, 4, 7, 10, 17, 24, 26, 41, 42, 58, 77, 251, 255]


def patches(rng: np.random.Generator, shape, values) -> np.ndarray:
    """A segmentation: small blocks of one label each."""
    small = rng.choice(values, [n // 3 + 1 for n in shape])
    return np.repeat(np.repeat(np.repeat(small, 3, 0), 3, 1), 3, 2)[
        : shape[0], : shape[1], : shape[2]
    ]


def blobs(rng: np.random.Generator, shape, count: int) -> np.ndarray:
    """Balls with some voxels missing, away from the volume's faces."""
    grid = np.stack(np.meshgrid(*[np.arange(n) for n in shape], indexing="ij"), -1)
    out = np.zeros(shape, bool)
    for _ in range(count):
        centre = [rng.integers(2, max(n - 2, 3)) for n in shape]
        out |= ((grid - centre) ** 2).sum(-1) < rng.uniform(1, 12)
    out &= rng.random(shape) > rng.choice([0, 0.04, 0.2])
    inside = np.zeros(shape, bool)
    inside[1:-1, 1:-1, 1:-1] = True
    return out & inside


def fill(where: Path) -> None:
    rng = np.random.default_rng(41)
    (where / "dir").mkdir()
    shape = (13, 12, 11)
    seg = patches(rng, shape, LABELS)
    v = rng.normal(size=shape) * 40 + 20
    odd = v.copy()
    odd[1, 2, 3], odd[4, 5, 6] = np.nan, np.inf
    logp = np.where(rng.random(shape) < 0.2, rng.exponential(3, shape), rng.normal(size=shape) / 2)
    ball = sum((np.arange(n).reshape(-1, *[1] * (2 - k)) - n / 2) ** 2 for k, n in enumerate(shape)) < 17  # fmt: skip
    holes = (ball | (rng.random(shape) < 0.04)) & ~(rng.random(shape) < 0.05)
    axial = {"axes": ((1, 0, 0), (0, 1, 0), (0, 0, 1)), "voxel": (1.5, 2, 0.8)}
    odd_axes = {"axes": ((0, 1, 0), (0, 0, 1), (1, 0, 0)), "centre": (3, -4, 5)}
    byte = {"kind": mgh.UCHAR}
    table = mgh.colour_table([(0, "Unknown", 0, 0, 0, 0), (17, "Hippo", 220, 216, 20, 0)])
    frames = np.stack([v, v[::-1] * 0.5, seg], -1)
    files = {
        "seg.mgz": mgh.mgh(seg, kind=mgh.INT), "bseg.mgz": mgh.mgh(seg, **byte), "sseg.mgz": mgh.mgh(seg * 7 - 5, kind=mgh.SHORT), "fseg.mgz": mgh.mgh(seg + 0.0), "part.mgz": mgh.mgh(seg + 0.25),
        "big.mgz": mgh.mgh(seg * 1000 + 70000, kind=mgh.INT), "float.mgz": mgh.mgh(v), "bytes.mgz": mgh.mgh(abs(v).clip(0, 255), **byte), "odd.mgz": mgh.mgh(odd), "logp.mgz": mgh.mgh(logp),
        "frames.mgz": mgh.mgh(frames), "bframes.mgz": mgh.mgh(abs(frames).clip(0, 255), **byte), "axial.mgz": mgh.mgh(v, **axial), "aseg.mgz": mgh.mgh(seg, kind=mgh.INT, **axial), "turned.mgz": mgh.mgh(seg, **odd_axes, **byte),
        "mask.mgz": mgh.mgh(ball, **byte), "fmask.mgz": mgh.mgh(ball * 0.4 + 0.2), "none.mgz": mgh.mgh(ball * 0, **byte), "small.mgz": mgh.mgh(v[:5]), "merge.mgz": mgh.mgh(rng.integers(0, 300, shape), kind=mgh.INT),
        "fmerge.mgz": mgh.mgh(frames * 1.7), "holes.mgz": mgh.mgh(holes, **byte), "table.mgz": mgh.mgh(seg, kind=mgh.INT, tags=[table, mgh.tag(3, b"mri_x y\0")]), "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n",
        "noise.mgz": mgh.mgh(rng.normal(size=(9, 7, 8)), voxel=(1.25, 0.8, 2), centre=(5, -6, 7)), "two.mgz": mgh.mgh(blobs(rng, (15, 12, 14), 4), **byte), "inner.mgz": mgh.mgh(np.pad(holes[2:-2, 2:-2, 2:-2], 3), **byte),
        "one.mgz": mgh.mgh(np.full((1, 1, 1), 5.0)), "slice.mgz": mgh.mgh(v[:, :, :1]),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    at, faces = sphere(2)
    (where / "lh.s").write_bytes(surface(at * 20, faces))
    # (two spheres: a vertex reaches only its own)
    (where / "lh.two").write_bytes(surface(np.vstack([at * 20, at * 9]), np.vstack([faces, faces + len(at)])))  # fmt: skip
    (where / "bad.surf").write_text("hello\n")
    for name, m in (("area1", np.ones(len(at))), ("depth", rng.normal(size=len(at)) + 0.5), ("few", np.ones(50))):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(m.reshape(-1, 1, 1)))
    (where / "lut.txt").write_text(TABLE)
    (where / "bad.txt").write_text("not a table\n")
    (where / "id.lta").write_text(
        "type      = 1\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n1 0 0 2\n0 1 0 -1\n0 0 1 1\n0 0 0 1\n"
        + "".join(f"{e} volume info\nvalid = 1\nfilename = x.mgz\nvolume = 13 12 11\nvoxelsize = 1 1 1\nxras   = -1 0 0\nyras   = 0 0 -1\nzras   = 0 1 0\ncras   = 0 0 0\n" for e in ("src", "dst")))  # fmt: skip


IO = "--i seg.mgz --o out.mgz"
F = "--i float.mgz --o out.mgz"
_LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "--help", "--version", "--version --version", "--version --debug", "-version", "--foo", "-foo", "-i", "x", "-", "''", "--i", "--min", "--replace 1", "--crop-around-ras o.mgz seg.mgz nolta 1 2 3 4 5", "--ohe seg.mgz out.mgz", "--match", "--I seg.mgz",
        "--i seg.mgz", "--o out.mgz", IO, f"{IO} --min 1 --match 2", f"{IO} --min 1 --rmin 1", f"{IO} --max 1 --rmax 1", f"{IO} --min 5 --max 2.5", f"{IO} --min x", f"{IO} --match x 2", f"{IO} --min 1 --checkopts", f"{IO} --checkopts --nocheckopts --min 1",
        f"--debug {IO} --match 2 3 --uchar", f"--DEBUG {IO} --Min 2", "--checkopts", f"{IO} --mask-thresh", f"{IO} --match-ctab missing.txt", f"{IO} --match-ctab bad.txt", f"{IO} --match --uchar", f"{IO} --min 1 stray"]),
    "ranges": ("every kind of volume in ranges of values", [
        *(f"--i {v}.mgz --o out.mgz {r}" for v in ("float", "bytes", "seg", "sseg", "odd", "frames", "bframes", "axial", "one", "slice", "big") for r in ("--min 10", "--max 3.5 --uchar", "--min 2 --max 41", "--min -1e9 --binval 7 --binvalnot -3", "--pct 10")),
        *(f"--i {v}.mgz --o out.mgz {r}" for v in ("float", "bframes", "seg") for r in ("--rmin 0.5", "--rmax 1.2", "--rmin 0.2 --rmax 2", "--min nan", "--min inf", "--abs --min 30", "--neg --min 0", "--abs --neg --max -10", "--inv --min 20",
          "--min 1 --binval 300 --uchar", "--binval 2147483647 --min 1", "--binval 16777217 --binvalnot 9 --min 1", "--frame 1 --min 5", "--frame 2 --min 5", "--frame -1 --min 5", "--frame-sum --min 30", "--frame-and", "--pct 0 ", "--pct 100", "--pct -5", "--pct 250")),
        "FS_LEAVE_NANS=1 --i odd.mgz --o out.mgz --min 3", "FS_LEAVE_NANS=1 --i odd.mgz --o out.mgz --rmin 1", "FS_LEAVE_NANS=1 --i odd.mgz --o out.mgz --match 0 --bincol"]),
    "labels": ("lists of labels", [
        *(f"--i {v}.mgz --o out.mgz {m}" for v in ("seg", "bseg", "fseg", "part", "table") for m in ("--match 2 41 17", "--match 0", "--wm", "--ctx-wm", "--all-wm", "--ventricles", "--wm+vcsf", "--gm", "--subcort-gm", "--match-ctab lut.txt", "--match-ctab lut.txt 0 2 41")),
        *(f"--i big.mgz --o out.mgz --match {m}" for m in ("70000 72000", "-5 73000", "99999999999")), "--i sseg.mgz --o out.mgz --match -5 9", f"{IO} --match 2 --match 41 --match 2", f"{IO} --match -1 -2 0", f"{IO} --match-ctab lut.txt x", "--i float.mgz --o out.mgz --match 0 1",
        *(f"--i {v}.mgz --o out.mgz {m}" for v in ("seg", "holes") for m in ("--scm-lh", "--scm-rh", "--match 1 --remove-islands", "--match 1 --fill-holes", "--match 1 --remove-islands --fill-holes", "--match 1 --remove-islands --binval 3 --uchar", "--match 1 --remove-islands --binval 0",
          "--match 1 --fill-holes --binval 0", "--match 1 --fill-holes --binval 2", "--match 1 --remove-islands --no-remove-islands", "--match 1 --remove-islands --binval -1", "--inv --match 1 --remove-islands", "--match 1 --remove-islands --binvalnot 5 --binval 2"))]),
    "masks": ("masks, merges, edges", [
        *(f"--i {v}.mgz --o out.mgz {t} --mask {m}.mgz {o}" for v, t in (("float", "--min 10"), ("seg", "--match 2 3"), ("frames", "--min 5")) for m in ("mask", "fmask", "none", "small", "frames", "missing") for o in ("", "--mask-thresh 0.3")),
        *(f"--i {v}.mgz --o out.mgz {t} --merge {m}.mgz {o}" for v, t in (("float", "--min 10"), ("frames", "--min 5")) for m in ("merge", "fmerge", "small", "missing") for o in ("", "--uchar")), f"{F} --min 1 --copy merge.mgz", f"{F} --min 1 --copy small.mgz",
        *(f"--i {v}.mgz --o out.mgz --min 0 {e}" for v in ("float", "frames", "slice") for e in ("--zero-edges", "--zero-slice-edges", "--zero-edges --merge merge.mgz")), f"{F} --min 5 --pct 20 --mask mask.mgz", f"{F} --pct 20 --mask fmask.mgz"]),
    "changes": ("the mask grown, shrunk, cropped, its columns", [
        *(f"--i {v}.mgz --o out.mgz --match 1 {c}" for v in ("mask", "holes", "none") for c in ("--dilate 1", "--dilate 2 --erode 1", "--erode 1", "--erode-face 1", "--erode-edge 2", "--erode-corner 1 --erode-edges", "--erode2d 1", "--dilate -1", "--bincol", "--bb 0", "--bb 2", "--bb -1", "--crop 30",
          "--bb 1 --dilate 1 --binval 5", "--no-count", "--no-count --count c.txt", "--count c.txt", "--dilate 1 --erode2d 1 --erode-face 1 --bincol --bb 1 --remove-islands --fill-holes")), "--i frames.mgz --o out.mgz --min 5 --dilate 1 --bb 1", f"{IO} --match 2 --count no/c.txt",
        "--i seg.mgz --match 2 --count c.txt", "--i axial.mgz --min 5 --count c.txt --o out.mgz --noverbose"]),
    "replace": ("labels replaced", [
        *(f"--i {v}.mgz --o out.mgz {r}" for v in ("seg", "bseg", "fseg", "sseg", "frames", "table", "float") for r in ("--replaceonly 2 3", "--replaceonly 2 3 --replaceonly 3 41", "--replace 2 3 --match 41", "--replace 2 3", "--replaceonly 2 300 --replaceonly 300 4", "--replaceonly 2 3 --no-transitive-replace --replaceonly 3 41",
          "--replaceonly-nn 2 3", "--replaceonly-nn 2 5 --replaceonly-nn 3 3", "--replace-nn 2 3 --match 2", "--replaceonly 2 9 --replaceonly-nn 3 3 --uchar", "--replaceonly-nn 2 0")), f"{IO} --replaceonly x y", f"{IO} --replace-nn 2 3", f"{IO} --replace 2 3 --match 3 --mask mask.mgz",
        f"{IO} --replaceonly-nn 0 3 --mask mask.mgz", f"{IO} --replaceonly 2 3 --count c.txt", f"{IO} --replaceonly 2 3 --dilate 1", f"{IO} --replaceonly 2 3 --noverbose"]),
    "tables": ("colour tables", [f"--i {v}.mgz --o out.mgz {t}" for v in ("table", "seg") for t in ("--match 2", "--match 2 --copy-ctab", "--match 2 --ctab lut.txt", "--match 2 --ctab missing.txt", "--replaceonly 2 3", "--replaceonly 2 3 --ctab lut.txt", "--match 2 --copy-ctab --ctab lut.txt", "--match 2 --ctab bad.txt")]),
    "rates": ("the false discovery rate", [f"--i {v}.mgz --o out.mgz --fdr {q} {s}" for v in ("logp", "frames", "seg") for q in ("0.05", "0.3", "x") for s in ("", "--fdr-pos", "--fdr-neg", "--fdr-abs --mask mask.mgz", "--fdr-pos --mask none.mgz")]),
    "alone": ("the options that are programs of their own", [
        "--ohe seg.mgz out.mgz 2 3 41", "--ohe seg.mgz out.mgz 0 2 0", "--ohe seg.mgz out.mgz x 2", "--ohe missing.mgz out.mgz 2", "--ohe seg.mgz no/out.mgz 2", f"{IO} --ohe fseg.mgz out.mgz 17 --foo", "--ohe seg.mgz out.mgz 2 --match 3",
        *(f"--crop-around-ras out.mgz {v}.mgz {t} {c} {f}" for v in ("seg", "turned", "aseg") for t in ("nolta", "id.lta") for c, f in (("0 0 0", "5 6 7"), ("1.5 -2 1", "3 3 3 2 3"), ("cras axial.mgz 9", "4 4 4"), ("0 0 0", "40 40 40"))),
        "--crop-around-ras out.mgz missing.mgz nolta 0 0 0 5 5 5", "--crop-around-ras out.mgz seg.mgz missing.lta 0 0 0 5 5 5", "--crop-around-ras out.mgz seg.mgz nolta 0 0 0 5 5 5 2 --i", "--crop-around-ras out.mgz seg.mgz nolta x 0 0 5 5 5",
        "--dilate-vertex", "--dilate-vertex 1 2 3", "--dilate-vertex-sum 1 2 3 4"]),
    "surfaces": ("the mask's surface", [
        *(f"--i {v}.mgz {t} --surf {o}" for v, t in (("mask", "--match 1"), ("holes", "--match 1"), ("seg", "--match 2 3 41"), ("none", "--min 1"), ("one", "--min 1"), ("slice", "--min 10"), ("axial", "--min 10"), ("turned", "--match 2 3"), ("frames", "--min 5"), ("noise", "--min 0")) for o in ("lh.x", "rh.x --reverse", "lh.x --o out.mgz --surf-smooth 1", "lh.x --surf-smooth 7 --reverse --count c.txt")),
        *(f"--i {v}.mgz --min 1 --surf {o}" for v in ("holes", "axial", "one", "none") for o in ("lh.x.tri", "lh.x.ico", "lh.x.asc", "lh.x.geo", "x.vtk", "lh.x.STL", "no/lh.x.tri", "no/lh.x.stl", "no/x.asc", "dir/x.vtk --surf-smooth 2", "lh.x.stl --surf-smooth 1", "x.stl --surf-smooth 3 --reverse", "lh.x.stl --surf-smooth 4 --o out.mgz", "x.stl --reverse", "lh.x.gii", "x.gii --surf-smooth 2", "lh.pial.gii --reverse --surf-smooth 1", "no/x.gii")), *(f"FS_GII=.gii --i {v}.mgz --min 1 --surf {o}" for v in ("holes", "axial") for o in ("lh.x", "lh.x.gii", "x.vtk")), *(f"--i holes.mgz --match 1 --surf {o}" for o in ("out", "x.surf", "./lh.out.mgz", "no/lh.x", "dir", "''", "lh.x.tri", "lh.x --surf-smooth 0", "lh.x --surf-smooth -3", "lh.x --surf-smooth x", "lh.x --binval 3", "lh.x --binval 0", "lh.x --inv", "lh.x --binvalnot 1", "lh.x --merge merge.mgz", "lh.x --dilate 1 --o out.mgz", "lh.x --noverbose", "lh.x --bb 1", "lh.x --uchar --binval 200")),
        *(f"--dilate-vertex {v} {s} {r} out.mgz" for v, s, r in ((0, "lh.s", 10), (5, "lh.s", 0.5), (161, "lh.s", 25), (161, "lh.s", 39), (0, "lh.s", 41), (3, "lh.two", 9), (170, "lh.two", 9), (170, "lh.two", 20), (3, "lh.two", 45), (0, "lh.s", 0), (0, "lh.s", -5), (0, "lh.s", "nan"), (0, "lh.s", "inf"), (162, "lh.s", 5), (-1, "lh.s", 5), ("x", "lh.s", 5), (0, "lh.s", "x"), (0, "missing", 5), (0, "bad.surf", 5))), "--dilate-vertex 0 lh.s 5 no/out.mgz", "--dilate-vertex 0 lh.s 5",
        *(f"--dilate-vertex-sum {v} lh.s {m} {t} out.mgz" for v, m, t in ((0, "area1.mgz", 1), (0, "area1.mgz", 30), (7, "depth.mgz", 20), (7, "depth.mgz", 1e6), (0, "area1.mgz", 0), (0, "area1.mgz", -1), (0, "area1.mgz", "nan"), (0, "few.mgz", 5), (0, "missing.mgz", 5), (0, "nofile", 200), (0, "area", 700), (0, "AREA", 0), (0, "area1.mgz", "x"), (0, "area1.mgz", 162), (0, "area1.mgz", 163))), "--dilate-vertex-sum 0 lh.s area1.mgz 5",
        "--i seg.mgz --replaceonly 2 1 --surf lh.x", "--i fseg.mgz --replaceonly 3 1 --surf lh.x --o out.mgz"]),
    "topology": ("the mask made one sphere", [
        *(f"--i {v}.mgz {t} --o out.mgz --fix-vol-topo {o}" for v, t in (("holes", "--match 1"), ("inner", "--match 1"), ("noise", "--min 1.5"), ("two", "--min 0.5"), ("mask", "--match 1"), ("seg", "--match 17"), ("frames", "--min 60")) for o in ("", "--binval 3 --uchar", "--binval 3 --binvalnot -1", "--remove-islands", "--surf lh.x")),
        *(f"--i two.mgz --min 0.5 --o out.mgz --fix-vol-topo {o}" for o in ("--no-fix-vol-topo", "--binval -2", "--binvalnot 1", "--merge merge.mgz", "--dilate 1", "--copy-ctab", "--count c.txt --noverbose", "--bincol")), "--i mask.mgz --match 1 --o out.mgz --fix-vol-topo --dilate 1", "--i two.mgz --match 1 --o out.mgz --fix-vol-topo --bb 0"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"--i {v} --o out.mgz --min 1" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "float.nosuch", "''")), *(f"--i seg.mgz --o {o} --match 2" for o in ("seg.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "''"))]),
}  # fmt: skip
#: FreeSurfer on one thread.
LINES = {k: (what, [f"OMP_NUM_THREADS=1 {line}" for line in lines]) for k, (what, lines) in _LINES.items()}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (1500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume, a mask and a volume to merge in the folder, and a line with them."""
    shape = tuple(int(n) for n in rng.integers(1, 16, 3))
    count = int(rng.choice([1, 1, 1, 3]))
    axes = mgh.CORONAL if rng.random() < 0.7 else draw_axes(rng)
    how = {"axes": axes, "voxel": rng.uniform(0.5, 3, 3), "centre": rng.normal(size=3) * 9}
    labels = rng.random() < 0.6
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT]))
    data = np.stack([patches(rng, shape, LABELS) if labels else abs(rng.normal(size=shape)) * 50 for _ in range(count)], -1)  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(data.clip(0, 255), kind=kind, **how))
    mgh.write(where / "rmask.mgz", mgh.mgh(rng.random(shape), **how))
    mgh.write(where / "rmerge.mgz", mgh.mgh(rng.integers(0, 9, (*shape, count)), kind=mgh.INT, **how))  # fmt: skip
    some = " ".join(str(n) for n in rng.choice(LABELS, rng.integers(1, 5)))
    low = rng.uniform(0, 60)
    test = str(rng.choice([f"--match {some}", "--wm", "--gm"] if labels else [f"--min {low:.2f}", f"--max {low:.2f}", f"--min {low:.2f} --max {2 * low:.2f}", f"--pct {low:.1f}", f"--rmin {low / 30:.2f}"]))  # fmt: skip
    options = ["--mask rmask.mgz", "--merge rmerge.mgz", "--uchar", "--binval 3", "--binvalnot 1", "--inv", "--zero-edges", "--dilate 1", "--erode 1", "--erode-face 1", "--bb 1", "--remove-islands",
               "--fill-holes", "--count c.txt", "--noverbose", "--frame 0", "--bincol", "--abs", "--replace 2 3", "--no-count"]  # fmt: skip
    chosen = list(rng.choice(options, rng.integers(0, 6), replace=False))
    if rng.random() < 0.25:
        shape = tuple(int(n) for n in rng.integers(5, 18, 3))
        mgh.write(where / "r.mgz", mgh.mgh(blobs(rng, shape, int(rng.integers(1, 6))) * 2.0, kind=kind, **how))  # fmt: skip
        test = "--min 1"
        few = {"--uchar", "--binval 3", "--binvalnot 1", "--dilate 1", "--bb 1", "--noverbose", "--count c.txt"}  # fmt: skip
        chosen = [o for o in chosen if o in few] + ["--fix-vol-topo"] * int(rng.random() < 0.7)
    if rng.random() < 0.3:
        name = rng.choice(["lh.r", "lh.r", "lh.r.stl"])
        chosen.append(f"--surf {name} --surf-smooth {rng.integers(0, 4)}")
    out = rng.choice(["out.mgz", "r.mgz", "out.nii"])
    return " ".join(["OMP_NUM_THREADS=1 --i r.mgz --o", str(out), test, *(str(o) for o in chosen)])


def run_head(head: Path, checks: CheckList) -> None:
    """The calls of recon-all's scripts, whose temporary folders are gone, on what it kept."""
    mri = head / "mri"

    def files(where: Path) -> None:
        for name in ("orig.mgz", "aseg.mgz", "wm.mgz", "norm.mgz"):
            shutil.copy(mri / name, where / name)

    calls = ["--i orig.mgz --min -1 --o ones.mgz", "--i aseg.mgz --match 3 42 --inv --o inv.mgz", "--i aseg.mgz --ventricles --o vent.mgz --count c.txt", "--i aseg.mgz --match 17 --o hippo.mgz --bb 2",
             "--i aseg.mgz --wm --merge wm.mgz --mask norm.mgz --mask-thresh 1 --uchar --o m.mgz", "--i aseg.mgz --replaceonly 251 2 --replaceonly 252 41 --o r.mgz", "--i aseg.mgz --scm-lh --o lh.mgz",
             "--crop-around-ras crop.mgz aseg.mgz nolta 0 0 0 96 96 96"]  # fmt: skip
    with folder(files) as at:
        for call in calls:
            problem, how = compare(PROGRAM, f"OMP_NUM_THREADS=1 {call}", at, mask=mask, memory=MEMORY)  # fmt: skip
            checks(call, not problem and how == "the same", detail=f"{problem or how}"[:900])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if h.parent.parent.name.endswith("-classic")]
    heads = heads[:1] if tier == "smoke" else heads
    what = "the calls of recon-all's scripts on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_binarize: the clean room",
        tool="larmorx freesurfer mri_binarize (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_binarize on one thread, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_binarize.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume, and the failures), seeded volumes with seeded options, "
            "and the calls of recon-all's scripts on the six recorded heads: exit status, both streams and every file written.",
            *times(PROGRAM),
        ],
    )
