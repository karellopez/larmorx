# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_fill`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_fill.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`):
white matter of two halves joined by a bridge, with a brainstem below, a segmentation of it, transforms,
control points and edits. The minutes of ``filling took`` and the time stamps are masked. No run is stored in
the oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
import shutil
import struct
from collections import Counter
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare_lines,
    compare_recorded,
    folder,
    logged_calls,
    times_on_threads,
)
from larmorx_validation.parity.freesurfer_mask import lta
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-fill"
PROGRAM = "mri_fill"
#: The defects by which FreeSurfer answers from memory that is not the file's (or crashes on it).
MEMORY = (
    "FS-52",
    "FS-53",
    "FS-58",
    "FS-60",
    "FS-167",
    "FS-309",
    "FS-504",
    "FS-1291",
    "FS-1293",
    "FS-1300",
    "FS-1302",
    "FS-1850",
)


def mask(text: str) -> str:
    """The time taken and the time stamp of ``--all-info`` hidden."""
    text = re.sub(r"(filling took )\d+\.\d", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def head(
    rng: np.random.Generator, shape: tuple[int, ...], size: float
) -> tuple[np.ndarray, np.ndarray]:
    """White matter as ``mri_pretess`` leaves it (two halves, a bridge between them, a brainstem below,
    voxels missing and added, edits and the fill's own labels) and its segmentation."""
    at = [(np.arange(n) - n / 2) * size for n in shape]
    x, y, z = np.meshgrid(*at, indexing="ij")
    wide = [rng.uniform(0.85, 1.1) * size * n / 2 for n in shape]
    bent = rng.uniform(-0.12, 0.12) * z + rng.uniform(-0.08, 0.08) * y
    x = x - bent
    middle = rng.uniform(5, 6.5)
    half = lambda grow: (  # noqa: E731
        ((np.abs(x) - 0.45 * wide[0]) / (0.42 * wide[0])) ** 2
        + ((y + 0.1 * wide[1]) / (0.62 * wide[1])) ** 2
        + (z / (0.8 * wide[2])) ** 2
        < grow
    )
    white, brain = half(rng.uniform(0.6, 0.75)), half(1.0)
    bridge = (np.abs(x) < 0.3 * wide[0]) & (np.abs(y + 0.25 * wide[1]) < middle) & (np.abs(z) < rng.uniform(0.5, 0.62) * wide[2])  # fmt: skip
    stem = (np.abs(x) < 0.3 * wide[0]) & (y > 0.2 * wide[1]) & (y < 0.9 * wide[1]) & (np.abs(z) < 0.3 * wide[2])  # fmt: skip
    left = x > 0
    labels = np.where(brain, np.where(left, 3, 42), 0)
    labels = np.where(stem, 16, labels)
    labels = np.where(white | bridge, np.where(left, 2, 41), labels)
    labels = np.where(bridge & (np.abs(x) < rng.uniform(2, 5)), 251 + (np.digitize(z, np.linspace(-0.4, 0.4, 4) * wide[2])), labels)  # fmt: skip
    for label, p in ((4, 0.01), (43, 0.01), (77, 0.01), (25, 0.005), (10, 0.01), (49, 0.01), (24, 0.01), (0, 0.01), (28, 0.005), (60, 0.005), (7, 0.003), (47, 0.003)):  # fmt: skip
        labels = np.where((labels > 0) & (rng.random(shape) < p), label, labels)
    v = np.where(white | bridge | stem, rng.integers(90, 125, shape), 0)
    v = np.where(rng.random(shape) < rng.choice([0, 0.01, 0.04]), 0, v)
    v = np.where(rng.random(shape) < 0.004, 110, v)
    for value in (255, 1, 250, 200, 210, 215, 220, 230, 240, 3):
        v = np.where((v > 0) & (rng.random(shape) < 0.004), value, v)
    return v, labels


def points(rng: np.random.Generator, count: int) -> str:
    at = rng.uniform(-14, 14, (count, 3))
    rows = "".join("{:.2f} {:.2f} {:.2f}\n".format(*r) for r in at)
    return f"{rows}info\nnumpoints {count}\nuseRealRAS 0\n"


BYTE, WHOLE = {"kind": mgh.UCHAR}, {"kind": mgh.INT}
TABLE = "#$Id: x\n#No. Label Name: R G B A\n  0 Unknown 0 0 0 0\n127 Right-Cerebral-White-Matter 0 225 0 0\n255 Left-Cerebral-White-Matter 245 245 245 0\n"
XFM = "MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n 1.02 0.03 0 {}\n -0.03 0.98 0.04 {}\n 0 -0.04 1.01 {};\n"


def fill(where: Path) -> None:
    rng = np.random.default_rng(12)
    (where / "dir").mkdir()
    shape, two = (34, 34, 34), {"voxel": (2.0, 2.0, 2.0)}
    v, labels = head(rng, shape, 2.0)
    small, small_labels = head(rng, (40, 40, 40), 1.6)
    again, _ = head(rng, shape, 2.0)
    noisy = v + rng.normal(size=shape) * 0.3
    noisy[3, 3, 3], noisy[20, 16, 16] = np.nan, np.inf
    turned = {"axes": ((1, 0, 0), (0, 1, 0), (0, 0, 1)), "voxel": (2.0, 2.0, 2.0)}
    files = {
        "wm.mgz": mgh.mgh(v, **BYTE, **two), "aseg.mgz": mgh.mgh(labels, **WHOLE, **two), "aseg8.mgz": mgh.mgh(labels, **BYTE, **two), "asegf.mgz": mgh.mgh(labels, **two), "wmf.mgz": mgh.mgh(noisy, **two), "wms.mgz": mgh.mgh(v, kind=mgh.SHORT, **two),
        "nocc.mgz": mgh.mgh(np.where(labels > 250, 2, labels), **WHOLE, **two), "left.mgz": mgh.mgh(np.where(np.isin(labels, (41, 42)), 0, labels), **WHOLE, **two), "none.mgz": mgh.mgh(labels * 0, **WHOLE, **two), "part.mgz": mgh.mgh(labels[:20], **WHOLE, **two),
        "wm16.mgz": mgh.mgh(small, **BYTE, voxel=(1.6, 1.6, 1.6)), "aseg16.mgz": mgh.mgh(small_labels, **WHOLE, voxel=(1.6, 1.6, 1.6)), "centre.mgz": mgh.mgh(v, **BYTE, **two, centre=(2, -7, 5)), "axial.mgz": mgh.mgh(v, **BYTE, **turned), "asegaxial.mgz": mgh.mgh(labels, **WHOLE, **turned),
        "frames.mgz": mgh.mgh(np.stack([v, again], -1), **BYTE, **two), "zero.mgz": mgh.mgh(v * 0, **BYTE, **two), "manual.mgz": mgh.mgh(np.where(rng.random(shape) < 0.002, 9, v), **BYTE, **two), "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n",
    }  # fmt: skip
    # intensities for `-topofix`
    bright = np.where(v > 0, 110, 60) + rng.normal(size=shape) * 12
    odd = np.where(rng.random(shape) < 0.03, np.nan, bright)
    files |= {"again.mgz": mgh.mgh(again, **BYTE, **two), "norm.mgz": mgh.mgh(bright, **two), "norm8.mgz": mgh.mgh(np.rint(bright / 8), **BYTE, **two), "normodd.mgz": mgh.mgh(odd, **two), "norm16.mgz": mgh.mgh(rng.normal(size=(40, 40, 40)), voxel=(1.6, 1.6, 1.6))}  # fmt: skip
    # (a segmentation that names a transform, as recon-all's; t.xfm is written below)
    files["named.mgz"] = mgh.mgh(labels, **WHOLE, **two, tags=[mgh.tag(31, b"t.xfm\0")])
    files["wmnamed.mgz"] = mgh.mgh(v, **BYTE, **two, tags=[mgh.tag(31, b"t.xfm\0")])
    for name, content in files.items():
        mgh.write(where / name, content)
    here = (shape, (2.0, 2.0, 2.0), mgh.CORONAL, (0, 0, 0))
    there = ((40, 36, 38), (2.0, 2.0, 2.0), mgh.CORONAL, (-0.095, -16.51, 9.75))
    turn = np.eye(4)
    turn[:3] = [[1.02, 0.03, 0, 1.5], [-0.03, 0.98, 0.05, -14], [0, -0.04, 1.01, 8.5]]
    texts = {
        "t.lta": lta(1, [turn], [(here, there)]), "vox.lta": lta(0, [turn @ np.diag([1, 1, 1, 1])], [(here, there)]), "bare.lta": lta(1, [turn], [(None, None)]), "two.lta": lta(1, [turn, np.eye(4)], [(here, there), (there, there)]), "damaged.lta": "hello\n",
        "t.xfm": XFM.format(0.5, -15, 9), "lut.txt": TABLE, "badlut.txt": "no table\n", "one.dat": points(rng, 5), "other.dat": points(rng, 3), "bad.dat": "a b\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text, encoding="utf-8")


ONE = "OMP_NUM_THREADS=1"
A = "-segmentation aseg.mgz"
V = "wm.mgz out.mgz"
LINES: dict[str, tuple[str, list[str]]] = {
    "topology": ("`-topofix`, and fill values that are equal or do not fit in a byte", [
        f"{A} -topofix norm.mgz {V}", f"{A} -topofix norm8.mgz {V}", f"{A} -topofix wm.mgz {V}", f"{A} -topofix normodd.mgz {V}", f"FS_LEAVE_NANS=1 {A} -topofix normodd.mgz {V}", "-segmentation aseg16.mgz -topofix norm16.mgz wm16.mgz out.mgz", f"-topofix norm.mgz {V}", f"{A} -topofix norm.mgz -rval 127 -lval 127 {V}", f"{A} -topofix norm.mgz -rval 200 -lval 100 {V}", f"{A} -topofix norm.mgz -lval 300 {V}", f"{A} -topofix norm.mgz -rval 383 {V}", f"{A} -topofix missing.mgz {V}", f"{A} -topofix part.mgz {V}", f"{A} -topofix norm.mgz -auto-man wm.mgz manual.mgz nofile {V}", f"{A} -topofix norm.mgz -lhonly {V}", f"{A} -topofix norm.mgz -rhonly {V}", f"{A} -topofix text.mgz {V}", f"{A} -rval 383 {V}", f"{A} -lval 383 {V}", f"{A} -rval 127 -lval 127 {V}", f"{A} -lval 383 -rval 383 {V}", f"{A} -lval 300 {V}", f"{A} -rval 300 {V}", "-segmentation aseg16.mgz -rval 383 wm16.mgz out.mgz", "-segmentation aseg16.mgz -lval 383 wm16.mgz out.mgz", "-segmentation aseg16.mgz -lval 127 wm16.mgz out.mgz", f"{A} -rval 511 {V}", f"{A} -rval -1 {V}", f"{A} -lval 0 -rval 0 {V}",
        *(f"-segmentation {s} -topofix {n} {o} {v} out.mgz" for s, n, v in (("aseg16.mgz", "norm16.mgz", "wm16.mgz"), ("aseg8.mgz", "norm8.mgz", "wm.mgz"), ("aseg.mgz", "norm.mgz", "again.mgz")) for o in ("-rval 90 -lval 90", "-rval 255 -lval 127", "-T 5"))]),
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "wm.mgz", "--help", "-help", "--usage", "-usage", "-?", "-h", "-U", "-Hello", "-usual", "-", "-zzz", "--x", "-xy", "--version", "-version", "--all-info", f"--version {A} {V}", f"{A} {V} more", f"{A} {V} --version", "-lhonly", "-RVAL 3 -lval 4", "-fillven 0 -fillven 2", "-ccmask -ccmask",
        "-debug_voxel 1 2 3", "-lh 1 2 3.55 -rh -1 -2 -3", "-LHV 1 2 3 -rhv 4 5 6", "-pv 1 2.5 3 -cv 4 5 6.4", "-p 1 2 3 -c 4 5 6", "-pons 1 2 3 -callosum 4 5 6", "-t 3 -t x", "-t 4x", "-l no/a.log", "-a no/a.log", "-a dir", "-atlas a b", "-topofix q -fillonly", "-findrhv -findlhv", "-no-auto-man", "-d", "-f 3"]),
    "values": ("options without all their values", [
        *(f"-{o}" for o in ("rval", "lval", "debug_voxel", "debug_voxel 1 2", "fillven", "lh", "rh 1 2", "lhv", "rhv 1", "segmentation", "topofix", "atlas", "atlas a", "xform", "PV", "CV 1 2", "ctab", "auto-man", "auto-man a", "auto-man wm.mgz manual.mgz", "pointset", "pointset a", "P", "C 1", "T", "L", "A", "F"))]),
    "segmentation": ("the fill with a segmentation", [
        *(f"{A} {o} {V}" for o in ("", "-ctab lut.txt", "-a a.log -L l.log", "-D", "-rval 100 -lval 200", "-rval 300", "-lval 0", "-rval 255 -lval 127", "-lhonly", "-rhonly", "-lhonly -rhonly", "-xform t.lta", "-xform t.xfm", "-xform vox.lta", "-xform bare.lta", "-xform two.lta", "-xform t.lta -a a.log", "-F 3", "-T 5",
          "-C 0 0 8", "-CV 17 11 18", "-C 0 0 800", "-CV 17 11 90", "-lh -20 0 8 -rh 20 0 8", "-lhv 26 14 18 -rhv 8 14 18", "-lhv 90 0 0", "-rhv -1 3 3", "-ccmask", "-debug_voxel 3 4 5", "-fillven 1", "-P 0 20 -20")),
        *(f"-segmentation {s}.mgz {V}" for s in ("aseg8", "asegf", "nocc", "left", "none", "part", "missing", "text")), *(f"{A} {v}.mgz out.mgz" for v in ("wmf", "wms", "frames", "zero", "manual", "centre")), "-segmentation aseg16.mgz wm16.mgz out.mgz", "-segmentation asegaxial.mgz axial.mgz out.mgz",
        *(f"-segmentation named.mgz {o} out.mgz" for o in ("wm.mgz", "wmnamed.mgz", "-xform t.lta wm.mgz", "-C 0 0 8 wm.mgz", "-CV 17 11 18 wm.mgz")), "-segmentation aseg.mgz wmnamed.mgz out.mgz", "NO_AVERAGE305=1 -segmentation aseg.mgz wmnamed.mgz out.mgz", "wmnamed.mgz out.mgz", "-C 0 0 8 -P 0 0 -14 wmnamed.mgz out.mgz", "NO_AVERAGE305=1 wmnamed.mgz out.mgz", "-xform t.lta wmnamed.mgz out.mgz",
        f"FS_LEAVE_NANS=1 {A} wmf.mgz out.mgz", f"NO_AVERAGE305=1 {A} -xform bare.lta {V}", f"NO_AVERAGE305=1 {A} -xform t.xfm {V}", f"OMP_NUM_THREADS=4 {A} {V}"]),
    "planes": ("the fill between the cutting planes of the volume itself", [
        *(f"{o} {V}" for o in ("", "-xform t.lta", "-xform t.xfm", "-ccmask", "-C 0 0 8 -P 0 0 -14", "-C 0 0 8", "-P 0 0 -14", "-CV 17 11 18 -PV 17 23 18", "-PV 17 23 18", "-PV 17 90 18", "-P 0 0 -900", "-lhonly", "-rhonly", "-T 0", "-T 5", "-a a.log -L l.log -D", "-F 5", "-F 5 -xform t.lta", "-rval 90 -lval 91", "-rval 91 -lval 90 -T 3",
          "-lh -20 0 8 -rh 20 0 8", "-lhv 26 14 18 -rhv 8 14 18")), *(f"{v}.mgz out.mgz" for v in ("wmf", "wms", "zero", "centre", "wm16", "axial", "manual"))]),
    "alone": ("the options that are programs of their own, and the edits", [
        *(f"-fillonly {o} {V}" for o in ("", "-rhv 8 14 18", "-lhv 26 14 18", "-rhv 8 14 18 -lhv 26 14 18", "-lhv 26 14 18 -lval 77", "-rhv 8 14 90", "-rhv 8 14 18 -T 4", "-findrhv", "-findlhv", "-findrhv -findlhv")), "-fillonly -findrhv zero.mgz out.mgz", "-fillonly -rhv 8 14 18 wm.mgz no/out.mgz", f"-findrhv {A} {V}", f"-findlhv -findrhv {V}",
        "-pointset wm.mgz out.mgz one.dat", "-pointset wm.mgz out.mgz one.dat other.dat", "-pointset wm.mgz out.mgz", "-pointset wm.mgz out.mgz missing.dat", "-pointset wm.mgz out.mgz bad.dat", "-pointset missing.mgz out.mgz one.dat", "-pointset wm.mgz no/out.mgz one.dat", *(f"{A} -auto-man wm.mgz {m}.mgz {e} {o} {V}" for m, e, o in (("manual", "e.txt", ""),
          ("manual", "nofile", ""), ("manual", "e.txt", "-no-auto-man"), ("wm", "e.txt", ""), ("manual", "no/e.txt", ""), ("part", "e.txt", ""), ("missing", "e.txt", ""))), f"FREESURFER_HOME=dir {A} -atlas a b {V}", f"FREESURFER_HOME=dir SUBJECTS_DIR=dir {A} -atlas a b {V}"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"{A} {v} out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "wm.nosuch", "''")), *(f"{A} wm.mgz {o}" for o in ("wm.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "''")), *(f"-xform {t} {A} {V}" for t in ("missing.lta", "damaged.lta", "dir", "missing.xfm")), f"-ctab missing.txt {A} {V}", f"-ctab badlut.txt {A} {V}"]),
}  # fmt: skip
LINES = {
    k: (what, [line if "OMP_NUM" in line else f"{ONE} {line}" for line in lines])
    for k, (what, lines) in LINES.items()
}
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (24, 1), "standard": (500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """White matter with its segmentation in the folder, and a line with them."""
    size = float(rng.choice([2.0, 2.0, 1.5, 2.5]))
    # (FreeSurfer searches the planes as if a volume were a cube)
    shape = (int(rng.integers(28, 42)),) * 3
    v, labels = head(rng, shape, size)
    how = {"voxel": (size,) * 3, "centre": tuple(np.round(rng.normal(size=3) * 3, 1)) if rng.random() < 0.4 else (0, 0, 0)}  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(v, **BYTE, **how))
    mgh.write(
        where / "rseg.mgz", mgh.mgh(labels, kind=int(rng.choice([mgh.INT, mgh.UCHAR])), **how)
    )
    options = {
        "-xform t.lta": 0.2, "-a a.log": 0.2, "-lhonly": 0.05, "-rhonly": 0.05, "-ccmask": 0.1, f"-T {rng.integers(0, 6)}": 0.15, "-D": 0.1, "-rval 90 -lval 120": 0.1, "-F 7": 0.05,
        f"-C {rng.normal() * 2:.1f} 0 {size * shape[1] / 8:.1f}": 0.1, f"-P 0 0 {-size * shape[1] / 4:.1f}": 0.08,
    }  # fmt: skip
    turn = np.eye(4)
    turn[0, 1], turn[1, 0] = 0.03, -0.03
    turn[:3, 3] = np.round(rng.normal(size=3) * 2, 2)
    here = (shape, (size,) * 3, mgh.CORONAL, how["centre"])
    (where / "t.lta").write_text(lta(1, [turn], [(here, here)]))
    env = f"OMP_NUM_THREADS={rng.choice([1, 1, 2, 4])}"
    chosen = [o for o, q in options.items() if rng.random() < q]
    return " ".join([env, "-segmentation rseg.mgz", *chosen, "r.mgz rout.mgz"])


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own call on a head, against what the recording kept: the volume, and the log of the
    planes (written into the test's own folder, never over the recorded one)."""
    kept = head / "scripts" / "ponscc.cut.log"

    def both(line: str) -> str:
        """A line of the log, where standard error's go on after the volume's name; the output's name."""
        return re.sub(r"(reading input volume\.\.\. \S*?\.mgz).*", r"\1", mask(line)).replace(
            "to out.mgz", "to filled.mgz"
        )

    for words in logged_calls(head, PROGRAM):
        if "-a" not in words:  # (what the program says at its end)
            continue
        words[words.index("-a") + 1] = "cut.log"
        if any(Path(w).resolve() == kept.resolve() for w in words):
            raise ValueError("a word names the recorded log")
        compare_recorded(PROGRAM, words, head, checks, mask=both, beside={"cut.log": kept})


def run_planes(count: int, seed: int, checks: CheckList) -> None:
    """Seeded volumes filled without a segmentation."""
    rng = np.random.default_rng(seed)
    how: Counter[str] = Counter()
    wrong: list[str] = []
    with folder(lambda where: None) as at:
        for _ in range(count):
            line = draw(rng, at.where).replace("-segmentation rseg.mgz ", "")
            at.freeze()
            wrong += compare_lines(PROGRAM, [line], at, how, mask=mask, memory=MEMORY)
    checks(f"{count} seeded volumes without a segmentation", not wrong, metric="count", value=len(wrong),
           threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    detail = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported",
           detail=detail)  # fmt: skip


ATLAS = "FREESURFER_HOME=. SUBJECTS_DIR=. -xform t.lta -segmentation aseg.mgz -atlas"
#: The ventricles from an atlas on a head of 256 voxels a side (FreeSurfer needs a minute each).
ATLAS_LINES = [
    f"{ATLAS} a s {V}", f"FREESURFER_HOME=. SUBJECTS_DIR=. -rval 90 -lval 200 -atlas a s {V}", f"{ATLAS} a s -rval 77 -lval 77 {V}", f"{ATLAS} a s -lhonly {V}", f"{ATLAS} a s -rhonly {V}", f"{ATLAS} a nobody {V}", f"{ATLAS} none s {V}", f"{ATLAS} short s {V}", f"{ATLAS} empty s {V}", f"{ATLAS} text s {V}",
    f"{ATLAS} left s {V}", f"{ATLAS} three s {V}", f"{ATLAS} floats s {V}", f"{ATLAS} a bare {V}", f"{ATLAS} small s {V}",
]  # fmt: skip


def fill_atlas(where: Path) -> None:
    """A recorded head, an atlas made of its own ventricles, and a morph near the identity; damaged ones."""
    rng = np.random.default_rng(4)
    mri = next(h for h in recorded() if "1thread" not in str(h)) / "mri"
    for name, to in (("wm.mgz", "wm.mgz"), ("aseg.presurf.mgz", "aseg.mgz"), ("T1.mgz", "T1.mgz")):
        (where / to).write_bytes((mri / name).read_bytes())
    (where / "t.lta").write_bytes((mri / "transforms/talairach.lta").read_bytes())
    transforms = where / "s/mri/transforms"
    transforms.mkdir(parents=True)
    (where / "average").mkdir()
    (where / "s/mri/T1").mkdir()
    larmorx("mri_convert", ["T1.mgz", "s/mri/T1", "-ot", "cor"], where, {}, "fix")
    shutil.copytree(transforms, where / "bare/mri/transforms")
    seg = np.asarray(nib.load(where / "aseg.mgz").dataobj)
    image = np.asarray(nib.load(where / "T1.mgz").dataobj).astype(float)
    for side, labels in (("left", (4, 5)), ("right", (43, 44))):
        inside = np.isin(seg, labels)
        own = image[inside]
        frames = [ndimage.gaussian_filter(inside.astype(float), 1.2) * 100, *(np.full(seg.shape, v) for v in (own.mean(), own.std(), 90, 25))]  # fmt: skip
        frames[2][10:120] = 0
        whole = np.rint(np.stack(frames, -1)).astype(int)
        files = {"a": mgh.mgh(whole, **BYTE), "three": mgh.mgh(whole[..., :3], **BYTE), "floats": mgh.mgh(whole[:8, :8, :8]), "small": mgh.mgh(whole[:200], **BYTE)}  # fmt: skip
        for name, b in files.items():
            mgh.write(where / f"average/{name}_{side}_ventricle.mgz", b)
        if side == "left":
            mgh.write(where / "average/left_left_ventricle.mgz", files["a"])
    spacing, count = 8.0, 33
    nodes = np.stack(np.meshgrid(*[np.arange(count) * spacing] * 3, indexing="ij"), -1)
    nodes = (nodes + rng.normal(0, 0.8, nodes.shape)).astype(">f4").tobytes()
    morph = b"\xab\xcd\xef\x42" + struct.pack(">4if", 1, count, count, count, spacing) + bytes(256) + nodes  # fmt: skip
    empty = morph[:8] + struct.pack(">3i", 0, count, count) + morph[20:280]
    for name in ("a", "left", "three", "floats", "small"):
        (transforms / f"{name}.m3d").write_bytes(morph)
    (where / "bare/mri/transforms/a.m3d").write_bytes(morph)
    for name, b in (("short", morph[:-7]), ("empty", empty), ("text", b"hello\n")):
        (transforms / f"{name}.m3d").write_bytes(b)


def run_atlas(checks: CheckList) -> None:
    how: Counter[str] = Counter()
    with folder(fill_atlas) as at:
        wrong = compare_lines(PROGRAM, ATLAS_LINES, at, how, mask=mask, memory=(*MEMORY, "FS-2070", "FS-2071"))  # fmt: skip
    checks("lines whose answers differ", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    detail = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=detail)  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    elif case.payload[0] == "atlas":
        run_atlas(checks)
    elif case.payload[0] == "planes":
        run_planes(*case.payload[1], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    # (a longitudinal time point takes the fill of its base: recon-all does not call the program there)
    heads = [h for h in recorded() if "1thread" not in str(h) and (h / "scripts/ponscc.cut.log").is_file()]  # fmt: skip
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's call on a recorded head"
    seeded = (24, 4) if tier == "smoke" else (300, 4)
    planes = Case("random-planes", "random", "seeded volumes without a segmentation", ("planes", seeded))  # fmt: skip
    atlas = Case("atlas", "real", "the ventricles from an atlas made of a recorded head", ("atlas",))  # fmt: skip
    return [
        *LINES_OF.cases(tier),
        planes,
        *([] if tier == "smoke" else [atlas]),
        *(
            Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h)))
            for h in heads
        ),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_fill: the clean room",
        tool="larmorx freesurfer mri_fill (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_fill, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_fill.md` and runs of FreeSurfer's program. `-atlas`'s ventricles are compared on a recorded head with an atlas and a morph made for the test (FreeSurfer ships none). Without a segmentation (no call of recon-all or fMRIPrep) one volume in about two thousand is cut elsewhere through the pons.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume, segmentation, transform and seed, and the failures), seeded volumes with seeded options: exit status, both streams and every file written.",
            "Recon-all's call on 12 recordings, against what the recordings kept: every byte of the volumes, in both modes, on one thread and on four, and the log.",
            *times_on_threads("mri_fill", "fill-time.json"),
        ],
    )
