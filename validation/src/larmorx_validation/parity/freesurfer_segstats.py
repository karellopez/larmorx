# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_segstats`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_segstats.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes, tables, transforms and a subject made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`). recon-all's own calls, a minute or two each by
FreeSurfer's program, are compared with the tables the recordings hold.
"""

from __future__ import annotations

import re
import shutil
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_gca import gca
from larmorx_validation.parity.freesurfer_lines import Lines, folder, times_on_threads
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-segstats"
PROGRAM = "mri_segstats"
#: The defects by which FreeSurfer answers from memory that is not the file's, or goes on until there is
#: no memory left (FS-493).
MEMORY = ("FS-1117", "FS-167", "FS-469", "FS-493", "FS-1103", "FS-1116")


def mask(text: str) -> str:
    """The time stamp of ``--all-info`` hidden, and the drawn name of ``--annot``'s table."""
    text = re.sub(r"/tmp/tmp\.\w{6}\.ctab", "/tmp/tmp.*.ctab", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def head_like(rng: np.random.Generator, shape: tuple[int, ...]) -> np.ndarray:
    """Labels in shells, with FreeSurfer's numbers, scattered ones and a parcellated shell."""
    at = np.indices(shape).astype(float)
    middle = [(n - 1) / 2 for n in shape]
    r = np.sqrt(sum(((a - c) / max(n / 2, 1)) ** 2 for a, c, n in zip(at, middle, shape, strict=True)))  # fmt: skip
    left = at[0] < middle[0]
    seg = np.zeros(shape, int)
    for edge, a, b in ((0.95, 24, 24), (0.8, 3, 42), (0.6, 2, 41), (0.3, 4, 43)):
        seg[r < edge] = np.where(left, a, b)[r < edge]
    crumbs = rng.random(shape)
    seg[(seg == 2) & (crumbs < 0.05)] = 77
    seg[(seg == 3) & (crumbs < 0.4)] = (
        1000 + rng.integers(1, 35, shape)[(seg == 3) & (crumbs < 0.4)]
    )
    return seg


def intensities(rng: np.random.Generator, seg: np.ndarray) -> np.ndarray:
    base = {0: 3, 24: 35, 3: 75, 42: 74, 2: 110, 41: 109, 4: 28, 43: 30, 77: 88}
    v = np.vectorize(lambda label: base.get(int(label), 71))(seg)
    return np.clip(v + rng.normal(0, 9, seg.shape), 0, 250)


def surface(rng: np.random.Generator, *, kind: int = 0xFFFFFE, lost: int = 0, tags: bytes = b"") -> bytes:  # fmt: skip
    """A closed surface of a grid's faces around a box (Euler number 2), ``lost`` faces left out, as a
    triangle file or, one quadrangle per pair of triangles, as one of the quadrangle files."""
    n = 4
    names: dict[tuple[int, ...], int] = {}
    quads = []
    for axis in range(3):
        for side in (0, n):
            for a in range(n):
                for b in range(n):
                    corners = [(a, b), (a + 1, b), (a + 1, b + 1), (a, b + 1)]
                    points = []
                    for i, j in corners:
                        p = [i, j]
                        p.insert(axis, side)
                        points.append(names.setdefault(tuple(p), len(names)))
                    quads.append(points)
    quads = quads[lost:]
    places = np.array(list(names), float) * 3 - 6 + rng.normal(0, 0.2, (len(names), 3))
    if kind == 0xFFFFFE:
        faces = [f for a, b, c, d in quads for f in ((a, b, c), (a, c, d))]
        head = b"\xff\xff\xfecreated by nobody on no day\n\n" + struct.pack(">2i", len(names), len(faces))  # fmt: skip
        return head + places.astype(">f4").tobytes() + np.array(faces, ">i4").tobytes() + tags

    def three(v: int) -> bytes:
        return struct.pack(">i", v)[1:]

    head = three(kind) + three(len(names)) + three(len(quads))
    where = (places * 100).astype(">i2") if kind == 0xFFFFFF else places.astype(">f4")
    return head + where.tobytes() + b"".join(three(v) for q in quads for v in q) + tags


GEOMETRY = """valid = {valid}  # volume info valid
filename = x.mgz
volume = 9 9 9
voxelsize = 1 1 1
xras   = -1 0 0
yras   = 0 0 -1
zras   = 0 1 0
cras   = 0 0 {s}
"""


def surface_tags(*, valid: int = 1, s: float = 0.0, real: int = 0) -> bytes:
    text = struct.pack(">2i", 2, real) + struct.pack(">i", 20) + GEOMETRY.format(valid=valid, s=s).encode()  # fmt: skip
    return text + mgh.tag(3, b"mris_x y\0")


MEASURES = ("BrainSeg, BrainSegVol", "BrainSegNotVent, BrainSegVolNotVent", "SupraTentorial, SupraTentorialVol", "SupraTentorialNotVent, SupraTentorialVolNotVent", "SubCortGray, SubCortGrayVol", "lhCortex, lhCortexVol", "rhCortex, rhCortexVol", "Cortex, CortexVol", "TotalGray, TotalGrayVol", "lhCerebralWhiteMatter, lhCerebralWhiteMatterVol", "rhCerebralWhiteMatter, rhCerebralWhiteMatterVol", "CerebralWhiteMatter, CerebralWhiteMatterVol", "Mask, MaskVol", "SupraTentorialNotVentVox, SupraTentorialVolNotVentVox", "BrainSegNotVentSurf, BrainSegVolNotVentSurf", "VentricleChoroidVol, VentricleChoroidVol")  # fmt: skip
XFM = """MNI Transform File
% made for a test

Transform_Type = Linear;
Linear_Transform =
  1.05 0.01 0.02 2.5
 -0.03 0.98 0.05 -1.25
  0.01 -0.04 1.10 3.0;
"""
REGISTER = "s\n1\n1\n0.15\n1 0 0 1.5\n0 1 0 -2\n0 0 1 0.5\n0 0 0 1\nround\n"
LUT = """# a table
0 Unknown 0 0 0 0
2 Left-Cerebral-White-Matter 245 245 245 0
3 Left-Cerebral-Cortex 205 62 78 0
4 Left-Lateral-Ventricle 120 18 134 0
24 CSF 60 60 60 0
41 Right-Cerebral-White-Matter 0 225 0 0
42 Right-Cerebral-Cortex 205 62 78 0
43 A-name-longer-than-the-thirty-places-of-its-column 1 2 3 0
77 WM-hypointensities 200 70 255 0
88 Not-there 1 1 1 0
120 Last 9 8 7 0
"""


REGIONS = [(0, "unknown", 25, 5, 25, 0), (1, "bankssts", 25, 100, 40, 0), (2, "caudal", 125, 100, 160, 0), (5, "corpuscallosum", 120, 70, 50, 0), (7, "same-colour", 25, 100, 40, 0)]  # fmt: skip


def fill_regions(s: Path, hemi: str, n: int, rng: np.random.Generator) -> None:
    """Parcellations of a surface of ``n`` vertices, whole and damaged, and labels with a statistic."""
    colours = [r + 256 * g + 65536 * b for _, _, r, g, b, _ in REGIONS]
    of = rng.choice([0, 77, *colours], n)
    table = mgh.colour_table(REGIONS)
    pairs = np.stack([np.arange(n), of], -1).astype(">i4")
    head = struct.pack(">i", n)
    whole = head + pairs.tobytes() + table
    files = {
        "aparc": whole, "aparc.a2005s": whole, "mine": whole, "plain": head + pairs.tobytes(), "short": whole[: 4 + 8 * 50 + 3], "other": struct.pack(">i", n + 1) + whole[4:],
        "beyond": head + np.where(pairs == 60, 600, pairs).astype(">i4").tobytes() + table, "text": b"hello\n",
    }  # fmt: skip
    for name, b in files.items():
        (s / "label" / f"{hemi}.{name}.annot").write_bytes(b)
    points = "".join(f"{v} 1.5 2 3 {v / 100}\n" for v in (*range(0, 95, 4), 3, 3))
    label = f"#!ascii label  , from subject s\n{len(range(0, 95, 4)) + 2}\n{points}"
    (s / "label" / f"{hemi}.part.label").write_text(label)
    (s / "label" / f"{hemi}.beyond.label").write_text(label.replace("\n3 ", "\n300 "))


#: Subjects without ``stats/brainvol.stats``: whole, before the segmentation had its two names, without a surface, a
#: brain mask, a segmentation, and without a folder to write the volumes into.
FRESH = ("fresh", "older", "nosurface", "nomask", "noseg", "nostats")


def fill_fresh(subjects: Path, rng: np.random.Generator, seg: np.ndarray) -> None:
    """Subjects whose brain volumes are worked out from their surfaces."""
    cortex = np.where(np.isin(seg, (2, 3, 41, 42)), seg, 0)
    ribbon = np.where(rng.random(seg.shape) < 0.05, rng.choice([0, 2, 3, 41, 42], seg.shape), cortex)  # fmt: skip
    more = np.where(rng.random(seg.shape) < 0.1, rng.choice([4, 10, 14, 15, 16, 24, 30, 46, 49, 62, 77, 78, 79, 85, 251], seg.shape), seg)  # fmt: skip
    for name in FRESH:
        s = subjects / name
        shutil.copytree(subjects / "s", s)
        for hemi in ("lh", "rh"):
            (s / "surf" / f"{hemi}.pial").write_bytes(surface(rng))
        mgh.write(s / "mri/ribbon.mgz", mgh.mgh(ribbon, kind=mgh.UCHAR))
        mgh.write(s / "mri/aseg.presurf.mgz", mgh.mgh(more, kind=mgh.INT))
        (s / "stats/brainvol.stats").unlink()
    (subjects / "older/mri/aseg.presurf.mgz").unlink()
    (subjects / "nosurface/surf/rh.pial").unlink()
    (subjects / "nomask/mri/brainmask.mgz").unlink()
    for file in ("aseg.presurf.mgz", "aseg.mgz"):
        (subjects / "noseg/mri" / file).unlink()
    (subjects / "nostats/stats").rmdir()


def fill_subject(where: Path, rng: np.random.Generator, seg: np.ndarray, image: np.ndarray) -> None:
    """A subject with everything that a line reads of one, and one without a ribbon."""
    for name in ("s", "bare", "odd"):
        s = where / "subjects" / name
        for sub in ("mri/transforms", "surf", "label", "stats", "tmp"):
            (s / sub).mkdir(parents=True)
        (s / "mri/transforms/talairach.xfm").write_text(XFM)
        lines = [f"# Measure {m}, words, {1000.5 + 977.125 * k:.12f}, mm^3\n" for k, m in enumerate(MEASURES)]  # fmt: skip
        (s / "stats/brainvol.stats").write_text("".join(lines))
        for k, hemi in enumerate(("lh", "rh")):
            tags = surface_tags(s=float(k))
            (s / "surf" / f"{hemi}.orig.nofix").write_bytes(surface(rng, lost=k, tags=tags))
            (s / "surf" / f"{hemi}.white").write_bytes(surface(rng))
            n = 98
            mgh.write(s / "surf" / f"{hemi}.w-g.pct.mgh", mgh.mgh(rng.normal(20, 4, (n, 1, 1))))
            points = "".join(f"{v} 0 0 0 0\n" for v in range(5, 60, 3))
            text = f"#!ascii label  , from subject s\n{len(range(5, 60, 3))}\n{points}"
            (s / "label" / f"{hemi}.cortex.label").write_text(text)
            fill_regions(s, hemi, n, rng)
    s = where / "subjects" / "s"
    whole = np.rint(image)
    mgh.write(s / "mri/ribbon.mgz", mgh.mgh(seg % 7, kind=mgh.UCHAR))
    mgh.write(where / "subjects/odd/mri/ribbon.mgz", mgh.mgh(seg % 7, kind=mgh.UCHAR))
    mgh.write(s / "mri/norm.mgz", mgh.mgh(whole, kind=mgh.UCHAR))
    white = np.where(np.isin(seg, (2, 41, 77)), 110, 0)
    white[rng.random(seg.shape) < 0.01] = 1
    white[rng.random(seg.shape) < 0.01] = 255
    mgh.write(s / "mri/wm.mgz", mgh.mgh(white, kind=mgh.UCHAR))
    mgh.write(s / "mri/brainmask.auto.mgz", mgh.mgh(whole, kind=mgh.UCHAR))
    changed = np.where(rng.random(seg.shape) < 0.02, 1, np.where(rng.random(seg.shape) < 0.02, 99, whole))  # fmt: skip
    mgh.write(s / "mri/brainmask.mgz", mgh.mgh(changed, kind=mgh.UCHAR))
    mgh.write(s / "mri/aseg.auto.mgz", mgh.mgh(seg, kind=mgh.INT))
    mgh.write(s / "mri/aseg.mgz", mgh.mgh(np.where(rng.random(seg.shape) < 0.01, 41, seg), kind=mgh.INT))  # fmt: skip
    solid = np.where(np.isin(seg, (0, 24)), seg, 2)
    mgh.write(s / "mri/aparc+aseg.mgz", mgh.mgh(solid, kind=mgh.INT))
    (s / "tmp/control.dat").write_text("10 12 -3\n-4 5 6\ninfo\nnumpoints 2\nuseRealRAS 0\n")
    (s / "mri/transforms/talairach_with_skull.lta").write_text(LTA)
    fill_fresh(where / "subjects", rng, seg)
    odd = where / "subjects" / "odd"
    (odd / "stats/brainvol.stats").write_text("# Measure BrainSeg, BrainSegVol, words, 5, mm^3\n")
    (odd / "surf/lh.orig.nofix").write_bytes(b"\xff\xff")
    (odd / "surf/rh.orig.nofix").unlink()


LTA = (
    "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n"
    "1.1 0 0 1.5\n0 1 0 -2\n0 0 0.9 0.5\n0 0 0 1\n"
    f"src volume info\n{GEOMETRY.format(valid=1, s=0)}dst volume info\n{GEOMETRY.format(valid=1, s=0)}"
)


def fill(where: Path) -> None:
    rng = np.random.default_rng(3)
    (where / "dir").mkdir()
    shape = (15, 13, 12)
    seg = head_like(rng, shape)
    image = intensities(rng, seg)
    odd = image.copy()
    odd[rng.random(shape) < 0.02] = np.nan
    odd[rng.random(shape) < 0.01] = np.inf
    slab = np.zeros(shape, int)
    slab[4:, :, :] = 5
    slab[:, 6:, :] += 20
    many = rng.integers(0, 90, shape)
    table = mgh.tag(1, b"")[:0] + mgh.colour_table([(0, "none", 0, 0, 0, 0), (2, "white", 9, 9, 9, 0), (3, "grey", 5, 6, 7, 0), (300, "far", 1, 2, 3, 0)])  # fmt: skip
    files = {
        "seg.mgz": mgh.mgh(seg, kind=mgh.INT), "segb.mgz": mgh.mgh(np.where(seg > 255, 3, seg), kind=mgh.UCHAR), "segs.mgz": mgh.mgh(np.where(seg == 24, -5, seg), kind=mgh.SHORT), "segf.mgz": mgh.mgh(seg + rng.uniform(0, 0.99, shape)), "segn.mgz": mgh.mgh(seg - 30.5),
        "slab.mgz": mgh.mgh(slab, kind=mgh.UCHAR, voxel=(1.2, 0.9, 1.1)), "many.mgz": mgh.mgh(many * 41, kind=mgh.INT), "each.mgz": mgh.mgh(np.arange(seg.size).reshape(shape), kind=mgh.INT), "one.mgz": mgh.mgh(seg * 0 + 7, kind=mgh.UCHAR), "zero.mgz": mgh.mgh(seg * 0, kind=mgh.UCHAR), "huge.mgz": mgh.mgh(np.where(seg == 2, 3e9, np.where(seg == 3, -4e9, seg))),
        "seg2.mgz": mgh.mgh(np.stack([seg, seg * 0 + 3], -1), kind=mgh.INT), "table.mgz": mgh.mgh(seg, kind=mgh.INT, tags=[table]), "far.mgz": mgh.mgh(np.where(seg == 2, 20_000_000, seg), kind=mgh.INT),
        "u.mgz": mgh.mgh(np.rint(image), kind=mgh.UCHAR), "f.mgz": mgh.mgh(image - 40), "s.mgz": mgh.mgh(np.rint(image * 9 - 300), kind=mgh.SHORT), "i.mgz": mgh.mgh(np.rint(image * 90000), kind=mgh.INT), "odd.mgz": mgh.mgh(odd), "w.mgz": mgh.mgh(np.rint(image)),
        "three.mgz": mgh.mgh(np.stack([image, 200 - image, image * 0], -1)), "uthree.mgz": mgh.mgh(np.rint(np.stack([image, 250 - image, image * 0], -1)), kind=mgh.UCHAR), "small.mgz": mgh.mgh(image[:9]), "moved.mgz": mgh.mgh(image, centre=(1.0, -2.0, 0.5), voxel=(1.1, 1.0, 0.9)),
        "mask.mgz": mgh.mgh(rng.normal(size=shape)), "mask2.mgz": mgh.mgh(np.stack([seg > 0, seg > 30], -1).astype(int), kind=mgh.UCHAR), "maskbig.mgz": mgh.mgh((seg > 2).astype(int) * 3, kind=mgh.SHORT),
        "flat.mgz": mgh.mgh(rng.normal(size=(40, 1, 1))), "flatseg.mgz": mgh.mgh(rng.integers(0, 4, (40, 1, 1)), kind=mgh.INT), "cut.mgz": mgh.mgh(seg, kind=mgh.INT)[:900],
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    texts = {
        "lut.txt": LUT, "short.txt": "0 A 0 0 0 0\n2 B 1 1 1 0\n", "bad.txt": "hello\n", "reg.dat": REGISTER, "reg.lta": LTA, "t.xfm": XFM, "num.txt": " 123456.75 more\n",
        "rep.txt": "# two\n2 41\n\t3   42\n", "rep3.txt": "2 41\n3 42 7\n", "rep0.txt": "# none\n", "repe.txt": "2 41\n\n3 42\n", "repx.txt": "2 x\nx 3\n4 -5\n", "repl.txt": "2 41" + " " * 1200 + "\n",
        "in.stats": "# Title\n  1   2     1200     1200.0  Left-White   110.5   5.25  90  130  40\n  2  41      950      950.0  Right  111.0\n  3   4  oops\n\n", "none.stats": "# only\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    (where / "fs").mkdir()
    (where / "fs/FreeSurferColorLUT.txt").write_text(LUT)
    fill_subject(where, rng, seg, image)
    for name, b in atlases().items():
        (where / name).write_bytes(b)


def atlases() -> dict[str, bytes]:
    """Atlases for their labels' colours: of both layouts, with labels the colour table lacks or that
    its program has no room for, and damaged ones."""

    def labels(at: np.ndarray) -> list[int]:
        return [0] if at.sum() < 8 else ([2, 3] if at[0] < 8 else [41, 42, 120, 4])

    return {
        "a.gca": gca(labels), "four.gca": gca(labels, version=4.0), "untagged.gca": gca(labels, tags=False), "lacks.gca": gca(lambda at: [2, 5]), "large.gca": gca(lambda at: [2, 1002]),
        "cut.gca": gca(labels)[:900], "seven.gca": gca(labels, version=7.0), "text.gca": b"hello\n",
    }  # fmt: skip


S = "--seg seg.mgz --sum x"
SUB = "SUBJECTS_DIR=subjects"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, options short of their values, the checks", [
        "", "--help", "--HELP", "-h", "-U", "--usage", "-u", "--version", "--all-info", "--version --all-info", f"--version {S}", f"{S} --version", "--foo", "-seg x", "-", "x", "--SEG seg.mgz",
        *(f"--{o}" for o in (["sum", "o", "avgwf", "sumwf", "sfavg", "avgwfvol", "ctab-out", "seg", "in", "i", "pv", "mask", "brainmask", "ctab", "ctab-gca", "frame", "subject", "sd", "talxfm", "in-intensity-name", "in-intensity-units", "masksign", "maskthresh", "maskframe", "maskerode", "robust", "seg-erode", "segbase", "surf", "label-thresh", "synth", "avgwf-norm-mean", "stiv", "seed", "mul", "div", "reg", "replace", "replace-file", "sum-in", "slabel", "annot", "xfm2etiv", "qa-stats", "rescale-by-seg", "vox", "id", "excludeid", "exclude"])),
        "--vox 1", "--vox 1 2", "--replace 1", "--annot a", "--annot a b", "--slabel a b", "--xfm2etiv a", "--qa-stats a", "--rescale-by-seg a b c d", "--ROBUST", "--Seed 5",
        "--seg seg.mgz", "--sum x", "--seg-from-input --sum x", "--seg seg.mgz --avgwf y", "--seg seg.mgz --sum x --etiv", f"{S} --supratent", f"{S} --supratent --surf-ctx-vol", f"{S} --surf-ctx-vol", f"{S} --totalgray", f"{S} --subject s --totalgray", f"{S} --ctab lut.txt --ctab-gca y",
        f"{S} --ctab-out y", f"{S} --ctab lut.txt --ctab-out lut.txt", f"{S} --euler", "--masksign foo", "--masksign ab", "--masksign", f"{S} --debug", f"--DEBUG {S} --Empty --id 2 3 --snr", f"{S} --subject s", "--seed 5x --seed", f"{S} --seed 77 --synth 3 --segbase 4 --label-thresh 1", f"--sd subjects {S} --subject s --etiv"]),
    "volumes": ("every kind of segmentation and of input", [
        *(f"--seg {s}.mgz --sum x --in {i}.mgz --snr" for s in ("seg", "segb", "segs", "segf", "segn", "many", "one", "zero", "seg2", "table", "huge", "far") for i in ("u", "f", "s", "i", "w")), *(f"--seg {s}.mgz --sum x" for s in ("seg", "segb", "segs", "segf", "segn", "slab", "each", "cut", "flatseg", "missing", "small")),
        *(f"--seg seg.mgz --sum x --i {i}.mgz" for i in ("odd", "three", "small", "cut", "missing", "moved")), *(f"FS_LEAVE_NANS=1 --seg seg.mgz --sum x --i odd.mgz {o}" for o in ("", "--snr", "--robust 5", "--avgwf y", "--abs", "--sqr", "--sqrt", "--mul 2")), "--seg flatseg.mgz --i flat.mgz --sum x", "--seg slab.mgz --in f.mgz --sum x", "--seg dir --sum x"]),
    "ids": ("the labels reported: from the segmentation, a table, the command line; those left out", [
        *(f"{S} {o}" for o in ("--ctab lut.txt", "--ctab lut.txt --empty", "--ctab lut.txt --empty --nonempty", "--ctab lut.txt --Non-Empty", "--ctab short.txt", "--ctab bad.txt", "--ctab missing.txt", "--id 2", "--id 2 41 3 2", "--id 2 --id 999", "--id 2 999 --empty", "--id x 2 --empty", "--id --empty", "--id 2 -5 7x", "--ctab lut.txt --id 2 77", "--ctab lut.txt --id 5", "--ctab lut.txt --id 2 500", "--ctab lut.txt --id 2 500 --empty", "--ctab lut.txt --id 500", "--ctab lut.txt --id -1", "--excludeid 0 2", "--exclude x 3", "--excludeid 2 --exclude 3 --excl-ctxgmwm --empty", "--excl-ctxgmwm", "--id 2 3 --exclude 2 3", "--exclude 0 2 3 4 24 41 42 43 77", "--ctab lut.txt --in u.mgz --snr", "--ctab lut.txt --in u.mgz --debug --snr", "--ctab lut.txt --exclude 0 --empty --in f.mgz", "--dontrun --in u.mgz", "--dontrun --empty --id 3 2 1 --pv u.mgz", "--ctab lut.txt --ctab-out y", "--ctab lut.txt --ctab-out y --id 3 43", "--ctab lut.txt --ctab-out no/y")),
        *(f"--seg table.mgz --sum x {o}" for o in ("", "--id 2", "--id 2 3 --empty", "--id 5", "--exclude 2", "--ctab lut.txt", "--in u.mgz --empty")), f"FREESURFER_HOME=fs {S} --ctab-default", f"FREESURFER_HOME=no {S} --ctab-default", "--seg zero.mgz --sum x --id 4", "--seg zero.mgz --sum x --exclude 0",
        "--seg-from-input --in u.mgz --sum x", "--seg-from-input --in three.mgz --sum x --avgwf y", "--seg-from-input --in missing.mgz --sum x", "--id 5 6 --seg-from-input --in u.mgz --sum x", "--seg-from-input --id 0 --in u.mgz --sum x --empty", "--id 5 6 --seg-from-input --id x --in u.mgz --sum x --empty"]),
    "statistics": ("the input's statistics and how it is changed first", [
        *(f"{S} --in {i}.mgz {o}" for i in ("u", "f") for o in ("--snr", "--robust 10", "--robust 0", "--robust 60", "--robust x", "--robust nan", "--robust 5 --snr", "--acc", "--accumulate --snr", "--mul 2", "--div 3", "--mul 2 --div 8 --mul 0.1", "--div 0", "--mul x", "--abs", "--sqr", "--sqrt", "--mul -1.5 --abs --sqr --sqrt", "--frame 1", "--frame 0x", "--in-intensity-name norm --in-intensity-units MR", "--no-newprint", "--no-newprint --snr --ctab lut.txt", "--No-Newprint --NEWPRINT", "--no-newprint --in-intensity-name T1")),
        *(f"--seg seg.mgz --sum x --in {i}.mgz --frame {f} {o}" for i in ("three", "uthree") for f in (0, 1, 2, 3) for o in ("", "--robust 7")), f"{S} --no-newprint", f"{S} --no-newprint --snr", f"{S} --snr", f"{S} --in s.mgz --mul 1000", f"{S} --in i.mgz --mul 1e-3", f"{S} --in u.mgz --sqr"]),
    "mask": ("the mask", [
        *(f"{S} --in u.mgz --mask mask.mgz {o}" for o in ("", "--maskthresh 0.3 --masksign pos", "--maskthresh 0.7 --masksign NEGATIVE", "--maskinvert", "--MaskInvert --maskerode 1", "--maskthresh 9", "--maskthresh x", "--maskframe 1", "--maskframe x", "--masksign abs --maskthresh -1", "--brainmask y")), *(f"{S} --mask {m} {o}" for m in ("mask2.mgz", "maskbig.mgz") for o in ("", "--maskframe 1", "--maskframe 1 --maskinvert", "--maskerode 1", "--maskerode 2 --maskthresh 2", "--maskerode -1")), f"{S} --mask small.mgz", f"{S} --mask missing.mgz", f"{S} --pv u.mgz --mask mask2.mgz --exclude 0", "--seg segf.mgz --sum x --mask mask.mgz", "FS_LEAVE_NANS=1 --seg seg.mgz --sum x --mask odd.mgz --maskthresh 60"]),
    "partial": ("the volumes corrected for partial volumes", [
        *(f"--seg {s}.mgz --sum x --pv {i}.mgz" for s in ("seg", "segb", "segs", "segf", "segn", "slab", "many", "one", "zero", "table") for i in ("u", "f", "s", "w", "i")), *(f"{S} --pv {i}.mgz {o}" for i in ("u", "f") for o in ("--no-segborder", "--no-segborder --id 0", "--no-segborder --segborder", "--id 2 77", "--exclude 0 2 3 41 42", "--exclude 2 41 24", "--in u.mgz", "--in f.mgz --mul 2", "--in u.mgz --sqr", "--id 0", "--ctab lut.txt --empty", "--frame 0 --in three.mgz")), "--seg each.mgz --sum x --pv u.mgz --id 5 700 1100", f"{S} --pv small.mgz", f"{S} --pv missing.mgz", f"{S} --pv three.mgz", "FS_LEAVE_NANS=1 --seg seg.mgz --sum x --pv odd.mgz --exclude 0", f"{S} --pv odd.mgz --in odd.mgz", "--seg flatseg.mgz --sum x --pv flat.mgz"]),
    "waves": ("the waveforms", [
        *(f"--seg seg.mgz --in {i}.mgz {o}" for i in ("three", "uthree", "u") for o in ("--avgwf y", "--sumwf y", "--sfavg y", "--avgwfvol y.mgz", "--avgwfvol y.nii.gz --avgwf z --sfavg a --sum x", "--avgwf y --avgwf-remove-mean", "--avgwf y --avgwf-norm-mean 100", "--avgwf y --avgwf-norm-mean x", "--sumwf y --avgwf-remove-mean --avgwf-norm-mean 7 --sfavg z", "--avgwf y --exclude 0 2 --ctab lut.txt", "--avgwf y --empty --id 2 999 3", "--avgwf y --avgwf-norm-mean 9 --empty --id 2 999", "--sfavg y --sumwf z --avgwf-norm-mean 0 --mul 0", "--avgwf y --avgwf-norm-mean 5 --mul 0", "--sumwf y --empty --id 2 999", "--avgwf y --debug --robust 9 --sum x", "--avgwf y --frame 0 --sum x", "--avgwf y --dontrun --empty", "--avgwfvol y.mgz --exclude 0 2 3 4 24 41 42 43 77 --id 2 3")), "--seg seg.mgz --in three.mgz --avgwf no/y", "--seg seg.mgz --in three.mgz --sfavg no/y", "--seg seg.mgz --in three.mgz --avgwfvol no/y.mgz", "--seg many.mgz --in three.mgz --avgwf y --debug", "--seg seg.mgz --in three.mgz --avgwf y --sfavg y --sum x"]),
    "seg": ("the segmentation changed first: labels replaced, eroded, one voxel", [
        *(f"{S} {o} --in u.mgz" for o in ("--replace 2 41", "--replace 2 41 --replace 41 3 --Replace 3 42", "--replace x 5", "--replace 2 x", "--replace 2 -7", "--replace-file rep.txt", "--replace-file rep3.txt", "--replace-file rep0.txt", "--replace-file repe.txt", "--replace-file repx.txt", "--replace-file repl.txt", "--replace-file missing.txt", "--replace-file dir", "--replace 4 43 --replace-file rep.txt", "--replace 4 43 --replace-file rep0.txt", "--replace-file rep.txt --replace-file rep.txt", "--replace-file rep.txt --replace 4 43", "--gtm-default-seg-merge", "--GTM-default-seg-merge-choroid", "--gtm-default-seg-merge-choroid --empty --id 62 80 24", "--gtm-default-seg-merge-choroid --replace-file rep.txt", "--gtm-default-seg-merge-choroid --replace 2 3", "--seg-erode 1", "--seg-erode 2", "--seg-erode x", "--seg-erode -1", "--vox 7 6 5", "--vox 0 0 0", "--vox 99 0 0", "--vox -1 2 2", "--vox x 5 5", "--vox 7 6 5 --seg-erode 1 --replace 1 5")), *(f"--seg {s}.mgz --sum x --replace 2 9 --seg-erode 1" for s in ("segb", "segs", "segf", "seg2", "table"))]),
    "registration": ("the input on the segmentation's grid", [
        *(f"{S} --in {i}.mgz {o}" for i in ("u", "f", "moved", "small", "three") for o in ("--reg reg.dat", "--reg reg.lta", "--regheader", "--reg reg.dat --regheader")), f"{S} --in u.mgz --reg missing.dat", f"{S} --in u.mgz --reg lut.txt", f"{S} --reg reg.dat", f"{S} --in u.mgz --pv u.mgz --reg reg.dat", "--seg slab.mgz --in moved.mgz --regheader --sum x --avgwf y"]),
    "subject": ("a subject's intracranial volume, brain volumes and holes", [
        *(f"{SUB} {S} --subject s {o}" for o in ("", "--etiv", "--etiv --talxfm t.xfm", "--brain-vol-from-seg", "--brain-vol-from-seg --etiv", "--brain-vol-from-seg --brainmask y --etiv --euler", "--subcortgray", "--surf-wm-vol", "--surf-wm-vol --surf-ctx-vol", "--surf-ctx-vol --totalgray --supratent --subcortgray --brainmask b --etiv --stiv 77", "--supratent", "--surf-wm-vol --no-global-stats", "--no-global-stats --euler", "--euler", "--euler --no-global-stats", "--etiv --stiv num.txt", "--stiv 1e3", "--stiv x", "--stiv bad.txt", "--euler --etiv --empty --ctab lut.txt --in u.mgz")),
        *(f"{SUB} {S} --subject {s} {o}" for s in ("bare", "odd", "nobody") for o in ("--euler", "--surf-wm-vol", "--etiv", "--brain-vol-from-seg --totalgray --surf-ctx-vol")), *(f"{SUB} --{o} --subject {s}" for o in ("etiv-only", "old-etiv-only", "etiv-only --talxfm t.xfm", "etiv-only --old-etiv-only") for s in ("s", "bare", "nobody")), "--etiv-only --talxfm t.xfm", "--etiv-only", "--etiv-only --talxfm missing.xfm", f"{S} --subject s", f"{S} --surf-wm-vol", f"{SUB} {S} --surf-wm-vol", f"{S} --subject s --brain-vol-from-seg --sd subjects", f"{SUB} --seg slab.mgz --sum x --subject s --surf-wm-vol"]),
    "fresh": ("a subject's brain volumes worked out from its surfaces", [
        *(f"{SUB} {S} --subject {s} {o}" for s in FRESH for o in ("--surf-wm-vol", "--no-cached --surf-wm-vol --surf-ctx-vol --totalgray --supratent --subcortgray --brain-vol-from-seg --etiv")),
        *(f"{SUB} --qa-stats {s} y" for s in FRESH), f"OMP_NUM_THREADS=4 {SUB} {S} --subject fresh --supratent", f"{SUB} {S} --subject fresh --no-cached", f"{SUB} {S} --subject s --no-cached --supratent", f"{SUB} {S} --subject bare --no-cached --supratent", f"{SUB} {S} --no-cached --supratent", f"{S} --subject fresh --no-cached --supratent"]),
    "surfaces": ("the regions and labels of a surface, their areas", [
        f"{SUB} --annot s lh aparc --sum x", f"{SUB} --annot s rh aparc --sum x", f"{SUB} --annot s lh aparc.a2005s --sum x", f"{SUB} --annot s rh aparc.a2005s --sum x", f"{SUB} --annot s lh mine --sum x --segbase 30", f"{SUB} --annot s lh aparc --sum x --segbase x", f"{SUB} --annot s lh mine --sum x", f"{SUB} --annot s lh plain --sum x", f"{SUB} --annot s lh short --sum x", f"{SUB} --annot s lh other --sum x", f"{SUB} --annot s lh beyond --sum x", f"{SUB} --annot s lh text --sum x", f"{SUB} --annot s lh none --sum x", f"{SUB} --annot s lh aparc --sum x --surf none", f"{SUB} --annot s lh aparc --sum x --surf orig.nofix", f"{SUB} --annot s lh subjects/s/label/lh.mine.annot --sum x --in subjects/s/surf/lh.w-g.pct.mgh --snr", f"{SUB} --annot s lh aparc --sum x --in subjects/s/surf/lh.w-g.pct.mgh --avgwf y --id 1000 1002 --exclude 1000", f"{SUB} --annot s lh aparc --sum x --empty --no-newprint", f"{SUB} --annot s lh aparc --sum x --ctab lut.txt", f"{SUB} --annot s lh aparc --sum x --pv subjects/s/surf/lh.w-g.pct.mgh", f"{SUB} --annot s lh aparc --sum x --in u.mgz", f"{SUB} --slabel s lh cortex --sum x", f"{SUB} --slabel s lh subjects/s/label/lh.part.label --sum x", f"{SUB} --slabel s rh subjects/s/label/lh.part --sum x --label-thresh 0.3", f"{SUB} --slabel s lh subjects/s/label/lh.part --sum x --label-thresh x", f"{SUB} --slabel s lh subjects/s/label/lh.beyond --sum x", f"{SUB} --slabel s lh subjects/s/label/lh.part --sum x --excludeid 1", f"{SUB} --slabel s lh subjects/s/label/lh.part --sum x --surf none", f"{SUB} --slabel s lh subjects/s/label/lh.part --sum x --in subjects/s/surf/lh.w-g.pct.mgh --empty", f"{SUB} --slabel s lh subjects/s/label/lh.part --annot s rh aparc --sum x", f"{SUB} --slabel s lh subjects/s/label/lh.part --sum x --ctab lut.txt --empty", f"{SUB} --seg seg.mgz --annot s rh aparc --sum x", f"{SUB} --seg-from-input --in subjects/s/surf/lh.w-g.pct.mgh --annot s lh aparc --sum x", "--annot s lh aparc --sum x", f"{SUB} --annot nobody lh aparc --sum x", f"{SUB} --annot s lh aparc --sum x --etiv --euler --surf-wm-vol", f"{SUB} --annot s lh aparc --sum x --dontrun", f"{SUB} --annot s lh aparc --sum x --ctab-out y", f"{SUB} --annot s xx aparc --sum x",
        *(f"{SUB} --annot s lh aparc --sum x --in subjects/s/surf/lh.w-g.pct.mgh {o}" for o in ("--robust 5", "--acc", "--frame 1", "--mask subjects/s/surf/lh.w-g.pct.mgh --maskthresh 20", "--avgwf y --sumwf z", "--regheader", "--seg-erode 1", "--replace 1000 5", "--vox 1 0 0", "--segbase -1000", *(f"--segbase {b}" for b in (-1, -5, -7, -2000, 9999)), "--surf orig.nofix --regheader", "--surf orig.nofix --reg reg.dat")), *(f"FS_POSIX=1 {SUB} --annot s lh {a} --sum x" for a in ("aparc", "lh.aparc", "lh")),
        *(f"{SUB} --slabel {s} {h} {n} --sum x" for s, h, n in (("s", "lh", "seg.mgz"), ("s", "lh", "none.label"), ("nobody", "lh", "subjects/s/label/lh.part"), ("s", "rh", "subjects/s/label/rh.cortex.label"))), *(f"{SUB} --slabel s lh subjects/s/label/lh.part --surf {s} --in subjects/s/surf/lh.w-g.pct.mgh --regheader --sum x" for s in ("white", "orig.nofix"))]),
    "alone": ("the options that are programs of their own", [
        "--xfm2etiv t.xfm nofile", "--xfm2etiv t.xfm y", "--xfm2etiv t.xfm no/y", "--xfm2etiv missing.xfm y", "--xfm2etiv reg.lta y", "--seg missing.mgz --xfm2etiv t.xfm y", "--sum-in in.stats", "--sum-in none.stats", "--sum-in missing.stats", "--sum-in in.stats --foo",
        *(f"--rescale-by-seg {i}.mgz {s}.mgz {t} y.mgz {o}" for i, s, t, o in (("u", "seg", "100", "2 41"), ("f", "seg", "50", "3"), ("three", "segf", "110", "2 3 4"), ("i", "segb", "1e3", "2"), ("u", "seg", "100", "999"), ("u", "seg", "100", "--foo"), ("u", "seg", "x", "2"), ("u", "seg", "100", "2 x"), ("u", "seg", "0", "2"), ("missing", "seg", "100", "2"), ("u", "missing", "100", "2"), ("u", "seg", "100", "2 --seg x"), ("odd", "seg", "100", "2"))), "--rescale-by-seg u.mgz seg.mgz 100 no/y.mgz 2",
        *(f"{SUB} --qa-stats {s} {o}" for s in ("s", "bare", "odd", "nobody") for o in ("y", "no/y")), "--qa-stats s y"]),
    "atlas": ("the colours of an atlas's labels", [
        *(f"FREESURFER_HOME={h} {S} --in u.mgz --ctab-gca {a}{o}" for h in ("fs", "no") for a in (*atlases(), "missing.gca", "dir") for o in ("", " --empty")), *(f"FREESURFER_HOME=fs --seg table.mgz --sum x --ctab-gca a.gca {o}" for o in ("", "--id 2 3", "--ctab lut.txt", "--mask mask.mgz", "--seed 77"))]),
    "output": ("the outputs' names", [
        "--seg seg.mgz --sum no/x", "--seg seg.mgz --sum dir", "--seg seg.mgz --sum lut.txt", "--seg missing.mgz --sum lut.txt", "--seg seg.mgz --in u.mgz --avgwf no/y --sum lut.txt", "--seg seg.mgz --o y --sum x", "--seg ./seg.mgz --sum ./x --in ./u.mgz --mask ./mask.mgz --pv ./u.mgz --ctab ./lut.txt --brainmask missing", "--seg seg.mgz --in u.mgz --avgwf lut.txt --ctab lut.txt"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (1500, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A segmentation and an input in the folder, and a line with them."""
    size = [70, 40, 40] if rng.random() < 0.1 else [16, 14, 13]
    shape = tuple(int(k) for k in rng.integers(1, size))
    how = rng.random()
    if how < 0.4:
        seg = head_like(rng, shape)
    elif how < 0.6:
        # blocks of labels, one or two voxels wide in places
        block = [max(1, int(k)) for k in rng.integers(1, 6, 3)]
        coarse = rng.integers(0, rng.choice([2, 5, 90]), [n // b + 1 for n, b in zip(shape, block, strict=True)])  # fmt: skip
        seg = coarse.repeat(block[0], 0).repeat(block[1], 1).repeat(block[2], 2)
        seg = seg[: shape[0], : shape[1], : shape[2]]
    else:
        seg = rng.integers(0, int(rng.choice([2, 4, 100, 400])), shape)
        seg = np.where(rng.random(shape) < rng.choice([0.1, 0.9]), seg, 0)
    if rng.random() < 0.15:
        seg = seg - int(rng.integers(1, 20))
    kind = int(rng.choice([mgh.INT, mgh.SHORT, mgh.FLOAT, mgh.UCHAR]))
    if kind == mgh.UCHAR:
        seg = np.abs(seg) % 256
    voxel = (1.0, 1.0, 1.0) if rng.random() < 0.5 else tuple(rng.uniform(0.5, 2, 3))
    mgh.write(where / "seg.mgz", mgh.mgh(seg, kind=kind, voxel=voxel))
    image = intensities(rng, seg)
    if rng.random() < 0.3:
        image = rng.uniform(0, 250, shape)
    if rng.random() < 0.2:
        image = np.stack([image, image[::-1]], -1)
    kind = int(rng.choice([mgh.UCHAR, mgh.UCHAR, mgh.FLOAT, mgh.SHORT]))
    if kind != mgh.FLOAT or rng.random() < 0.2:
        image = np.rint(image)
    mgh.write(where / "in.mgz", mgh.mgh(image, kind=kind))
    mgh.write(where / "mask.mgz", mgh.mgh((rng.random(shape) < 0.8).astype(int), kind=mgh.UCHAR))
    (where / "lut.txt").write_text(LUT)
    words = ["--seg seg.mgz", "--sum x"]
    chance = [
        (0.7, "--in in.mgz"), (0.7, "--pv in.mgz"), (0.4, "--exclude 0"), (0.2, "--excl-ctxgmwm"), (0.2, "--ctab lut.txt"), (0.2, "--empty"), (0.2, "--snr"), (0.1, "--robust 5"), (0.15, "--mask mask.mgz"), (0.1, "--mul 0.3"),
        (0.1, "--replace 2 3"), (0.05, "--seg-erode 1"), (0.1, "--id 0 1 2 3"), (0.05, "--no-newprint"), (0.05, "--acc"),
    ]  # fmt: skip
    words += [w for p, w in chance if rng.random() < p]
    if "--in in.mgz" in words and rng.random() < 0.4:
        words.append("--avgwf y --sfavg z")
    return " ".join(words)


def tables(text: str) -> list[str]:
    """A summary's lines without what a copy of the head changes: names, times, the command."""
    hidden = r"(SUBJECTS_DIR|cmdline|generating_program|\w+TimeStamp|SegVolFile|InVolFile|ColorTable) .*"  # fmt: skip
    return [re.sub(hidden, r"\1", line) for line in text.splitlines()]


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's tables of a head: larmorx's on copies of its files, and the recorded ones."""
    from larmorx_validation.freesurfer_unit import freesurfer_env

    home = freesurfer_env()["FREESURFER_HOME"]
    v8 = head.parent.parent.name.endswith("v8")
    files = ["mri/aseg.mgz", "mri/wmparc.mgz", "mri/norm.mgz", "mri/ribbon.mgz", "mri/transforms/talairach.xfm", "surf/lh.orig.nofix", "surf/rh.orig.nofix", "stats/brainvol.stats"]  # fmt: skip
    files += ["mri/nu.mgz", "mri/vsinus.mgz", "stats/synthseg.tiv.dat"] if v8 else []
    more = ["--stiv", "sub/stats/synthseg.tiv.dat"] if v8 else []
    common = "--pv sub/mri/norm.mgz --brainmask b --in sub/mri/norm.mgz --in-intensity-name norm --in-intensity-units MR --excludeid 0 --etiv --surf-wm-vol --subject sub"
    lines = {
        "aseg": f"--seg sub/mri/aseg.mgz {common} --empty --brain-vol-from-seg --excl-ctxgmwm --supratent --subcortgray --surf-ctx-vol --totalgray --euler --ctab {home}/ASegStatsLUT.txt",
        "wmparc": f"--seg sub/mri/wmparc.mgz {common} --ctab {home}/WMParcStatsLUT.txt",
    }
    if v8:
        lines["vsinus"] = "--i sub/mri/nu.mgz --seg sub/mri/vsinus.mgz --subject sub --etiv"

    def fill_head(where: Path) -> None:
        # (a longitudinal subject has no `orig.nofix`: recon-all's call went on without the holes)
        for f in (f for f in files if (head / f).exists()):
            (where / "sub" / f).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(head / f, where / "sub" / f)

    with folder(fill_head) as at:
        for name, line in lines.items():
            theirs = tables((head / "stats" / f"{name}.stats").read_text())
            theirs = [s if not s.startswith(("# subjectname", "# PVVolFile ")) else s.split()[1] for s in theirs]  # fmt: skip
            for mode in ("reproduce", "fix"):
                words = [*line.split(), "--sum", "x", *([] if name == "vsinus" else more)]
                env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home}
                (code, _, err), _ = larmorx(PROGRAM, words, at.where, env, mode)
                mine = tables((at.where / "x").read_text()) if code == 0 else []
                mine = [s if not s.startswith(("# subjectname", "# PVVolFile ")) else s.split()[1] for s in mine]  # fmt: skip
                at.written()
                wrong = [f"{a!r} / {b!r}" for a, b in zip(mine, theirs, strict=False) if a != b]
                same = code == 0 and mine == theirs
                checks(f"{name}.stats, {mode}", same, metric="lines", value=len(theirs),
                       threshold="recon-all's, every digit", detail=f"{err[:300]} {wrong[:2]}"[:900] if not same else "")  # fmt: skip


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
    heads = [h for h in recorded() if "1thread" not in str(h)]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's tables of a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"tables-{h.parent.parent.name}", "recorded", what, ("recorded", str(h)))
        for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_segstats: the clean room",
        tool="larmorx freesurfer mri_segstats (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_segstats, run beside larmorx in a folder made for the case; the tables of the recorded recon-all runs",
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
        notes="The clean room was written from `specs/mri_segstats.md` and runs of FreeSurfer's program. A subject without `stats/brainvol.stats` has its brain volumes worked out from its surfaces (group `fresh`: subjects made for the test; besides, by hand, the six recorded heads without that file: every digit).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of segmentation and input, the partial volumes, waveforms, a subject's volumes and holes, the failures), "
            "seeded segmentations with seeded options, and recon-all's `aseg.stats`, `wmparc.stats` and `vsinus.stats` of 12 recordings: every digit.",
            *times_on_threads("aseg.stats", "segstats-time.json"),
            *times_on_threads("wmparc.stats", "segstats-time.json"),
        ],
    )
