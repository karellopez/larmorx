# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_label2label`` (the clean room of crate larmorx-fs-measures, written from
``specs/mri_label2label.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with two small subjects made for it (``sd/src``, ``sd/trg``: folded balls with their registered
spheres, labels, masks, path files, transforms; :mod:`~larmorx_validation.parity.freesurfer_lines`); recon-all's own calls are
replayed on the recorded heads. ``--debug`` and ``--Gdiag_no`` are never given: with a setting of debugging the official
program's licence check prints the licence file (larmorx's are written from the specification and compared with nothing).
"""

from __future__ import annotations

import os
import re
import shlex
import shutil
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder, folder_then, undated
from larmorx_validation.parity.freesurfer_mri_info import mgh, recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-label2label"
PROGRAM = "mri_label2label"


def mask(text: str) -> str:
    """FreeSurfer's folder hidden."""
    text = re.sub(r"(?m)^(FREESURFER_HOME ).*$", r"\1*", text)
    text = re.sub(r"(Reading icosahedron ).*(/lib/bem/)", r"\1*\2", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def label_text(points: list[tuple], space: str = "TkReg", subject: str = "src") -> str:
    rows = "".join(f"{v}  {x:.3f}  {y:.3f}  {z:.3f} {s:.10f}\n" for v, x, y, z, s in points)
    return f"#!ascii label  , from subject {subject} vox2ras={space}\n{len(points)}\n{rows}"


def path_text(paths: list[list[tuple]], version: int | None = 2, word: str = "NUMPOINTS") -> str:
    out = "# Path file\n" + (f"VERSION {version}\n" if version is not None else "")
    for points in paths:
        out += f"BEGINPATH\n{word} {len(points)}\n"
        for v, x, y, z in points:
            out += f"{x:.6f} {y:.6f} {z:.6f}" + (f" {v}\n" if version == 2 else "\n")
        out += "ENDPATH\n"
    return out


def curvature(values: np.ndarray, faces: int) -> bytes:
    return b"\xff\xff\xff" + struct.pack(">3i", len(values), faces, 1) + values.astype(">f4").tobytes()  # fmt: skip


def paint(values: np.ndarray) -> bytes:
    """A w file: a vertex and its value, those above 0."""
    at = np.flatnonzero(values > 0)
    rows = b"".join(int(v).to_bytes(3, "big") + struct.pack(">f", values[v]) for v in at)
    return b"\0\0" + len(at).to_bytes(3, "big") + rows


#: The structures of a made head.
STRUCTURES = [2, 41, 3, 42, 4, 43, 5, 44, 10, 49, 11, 12, 13, 14, 16, 17, 18, 24, 25, 26, 28, 31, 57, 58, 60, 77, 251, 255]  # fmt: skip
XFM = "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{};\n"


def fill(where: Path) -> None:
    rng = np.random.default_rng(12)
    sd = where / "sd"
    made = {}
    for name, times in (("src", 3), ("trg", 4)):
        u, f = sphere(times)
        for d in ("surf", "label", "mri/transforms"):
            (sd / name / d).mkdir(parents=True, exist_ok=True)
        for hemi in ("lh", "rh"):
            r = 40 * (1 + 0.2 * np.sin(u @ rng.normal(size=(3, 3)) * 3).sum(1) / 3)
            white = u * r[:, None] + rng.normal(size=u.shape) * 0.2
            turn, _ = np.linalg.qr(np.eye(3) + rng.normal(size=(3, 3)) * 0.08)
            turn *= np.sign(np.diag(turn))
            ball = (u + rng.normal(size=u.shape) * 0.004) @ turn
            ball *= (101.5 if name == "src" else 99) / np.linalg.norm(ball, axis=1)[:, None]
            surf = sd / name / "surf"
            (surf / f"{hemi}.white").write_bytes(surface(white, f, 1.0))
            (surf / f"{hemi}.pial").write_bytes(surface(white * 1.05, f, 1.0))
            (surf / f"{hemi}.sphere.reg").write_bytes(surface(ball, f, 1.0))
            (surf / f"{hemi}.other.reg").write_bytes(surface(ball[:, [1, 2, 0]], f, 1.0))
            (surf / f"{hemi}.thickness").write_bytes(curvature(2 + rng.random(len(u)), len(f)))
            made[name, hemi] = white, ball, f
        affine = np.eye(4)[:3] + np.c_[rng.normal(size=(3, 3)) * 0.05, rng.normal(size=3) * 4]
        rows = "\n".join(" ".join(f"{v:.6f}" for v in r) for r in affine)
        (sd / name / "mri/transforms/talairach.xfm").write_text(XFM.format(rows))
        mgh.write(sd / name / "mri/orig.mgz", mgh.mgh(np.zeros((16, 16, 16), np.uint8), kind=mgh.UCHAR))  # fmt: skip
    # the target's right hemisphere on the source's left sphere
    _, ball, f = made["trg", "rh"]
    (sd / "src/surf/rh.lh.sphere.reg").write_bytes(surface(ball * 0.97, f, 1.0))
    white, ball, f = made["src", "lh"]
    n = len(white)
    near = np.flatnonzero(ball @ ball[17] > 100 * 101.5 * 0.8)
    points = [(int(v), *white[v], 0.1 * k) for k, v in enumerate(near)]
    loose = [(-1, *(white[v] + 0.3), 0.5) for v in near[::2]]
    labels = {
        "a": points, "loose": loose, "mixed": points[:9] + loose[:5], "twice": points[:6] + points[:4], "one": points[:1], "zero": [(0, *white[0], 1.0)] * 3, "none": [], "count": [*points[:3], (n, *white[5], 0.2)],
        "beyond": [*points[:3], (n + 7, *white[5], 0.2)], "far": [(-1, 900.0, 0, 0, 0), *points[:2]], "minus": [(-1, *white[3], 0.0), *points[:4]], "all": [(v, *white[v], v / 7) for v in range(n)],
    }  # fmt: skip
    for name, p in labels.items():
        (where / f"{name}.label").write_text(label_text(p))
    (where / "scan.label").write_text(label_text(points, "scanner"))
    (sd / "src/label/lh.inside.label").write_text(label_text(points))
    paths = [[q[:4] for q in points[:12]], [q[:4] for q in points[4:7]]]
    first = path_text(paths[:1])
    texts = {
        "one": first, "two": path_text(paths), "old": path_text(paths[:1], 1, "NUMVERTICES"), "empty": "", "none": "# Path file\nVERSION 2\n", "nohead": first.replace("# Path file\n", ""), "version": path_text(paths[:1], 3), "bare": path_text(paths[:1], None),
        "noversion": first.replace("VERSION 2", "VERSION x"), "nocount": first.replace("NUMPOINTS 12", "NUMPOINTS x"), "word": first.replace("NUMPOINTS", "POINTS"), "minus": first.replace("NUMPOINTS 12", "NUMPOINTS -3"), "short": first.replace("NUMPOINTS 12", "NUMPOINTS 13"),
        "long": first.replace("NUMPOINTS 12", "NUMPOINTS 11"), "blank": first.replace("BEGINPATH", "\nBEGINPATH"), "cut": first[:-9], "comment": first.replace("BEGINPATH", "# a word\nBEGINPATH"),
    }  # fmt: skip
    for name, t in texts.items():
        (where / f"{name}.path").write_text(t)
    values = rng.normal(size=(n, 1, 1, 2)).astype(np.float32)
    mgh.write(where / "two.mgh", mgh.mgh(values, kind=mgh.FLOAT))
    mgh.write(where / "rows.mgh", mgh.mgh(values.reshape(n // 2, 2, 1, 2), kind=mgh.FLOAT))
    mgh.write(where / "small.mgh", mgh.mgh(values[:99], kind=mgh.FLOAT))
    (where / "v.w").write_bytes(paint(values[:, 0, 0, 0]))
    (sd / "src/surf/lh.mask").write_bytes(curvature(values[:, 0, 0, 1], len(f)))
    (where / "t.xfm").write_text(XFM.format("1.1 0.05 0 3\n0 0.95 0.1 -2\n-0.1 0 1.02 1.5"))
    (where / "r.dat").write_text("src\n1.0\n1.0\n0.15\n1.0 0.02 0 2\n0 1 0.03 -1\n0.01 0 1 4\n0 0 0 1\nround\n")  # fmt: skip
    _segmentations(where, rng)
    _annotations(sd, len(white))
    vol = mgh.mgh(np.zeros((12, 14, 16), np.uint8), kind=mgh.UCHAR)
    mgh.write(where / "scan.mgz", vol)
    bem = where / "fh/lib/bem"
    bem.mkdir(parents=True)
    ball = [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)]
    turns = [(1, 3, 5), (3, 2, 5), (2, 4, 5), (4, 1, 5), (3, 1, 6), (2, 3, 6), (4, 2, 6), (1, 4, 6)]
    rows = "".join(f"{k + 1} {x}.0 {y}.0 {z}.0\n" for k, (x, y, z) in enumerate(ball))
    (bem / "ic0.tri").write_text(f"6\n{rows}8\n" + "".join(f"{k + 1} {a} {c} {b}\n" for k, (a, b, c) in enumerate(turns)))  # fmt: skip
    (where / "sub").mkdir()


def _annotations(sd: Path, n: int) -> None:
    """A map of regions of the source with a colour table, some of them with holes, and one without a table."""
    from nibabel.freesurfer import read_geometry

    at, _ = read_geometry(sd / "src/surf/lh.white")
    region = (at[:, 0] > 0) + 2 * (at[:, 1] > 5) + 0
    region[np.abs(at[:, 2]) < 9] = 4
    region[::37] = 0
    colours = [(25, 5, 25), (25, 100, 40), (125, 100, 160), (100, 25, 0), (120, 70, 50)]
    code = np.array([r + (g << 8) + (b << 16) for r, g, b in colours])[region]
    rows = np.stack([np.arange(n), code], 1).astype(">i4").tobytes()
    word = lambda s: struct.pack(">i", len(s) + 1) + s.encode() + b"\0"  # noqa: E731
    table = struct.pack(">2i", 1, -2) + struct.pack(">i", 5) + word("made") + struct.pack(">i", 5)
    for k, (c, name) in enumerate(zip(colours, ("unknown", "a", "b", "c", "band"), strict=True)):
        table += struct.pack(">i", k) + word(name) + struct.pack(">4i", *c, 0)
    for name, end in (("p", table), ("plain", b"")):
        (sd / f"src/label/lh.{name}.annot").write_bytes(struct.pack(">i", n) + rows + end)
    # a file that ends early, one with a vertex too many, one of a single region
    whole = struct.pack(">i", n) + rows
    (sd / "src/label/lh.short.annot").write_bytes(whole[: 4 + 8 * 400])
    (sd / "src/label/lh.more.annot").write_bytes(whole[: 4 + 8 * 300] + struct.pack(">2i", n + 3, 5) + whole[4 + 8 * 301 :] + table)  # fmt: skip
    one = np.stack([np.arange(n), np.full(n, code[0])], 1).astype(">i4").tobytes()
    (sd / "src/label/lh.whole.annot").write_bytes(struct.pack(">i", n) + one + table)
    # more vertices than the surface has
    longer = np.stack([np.arange(n + 50), np.tile(code, 2)[: n + 50]], 1).astype(">i4").tobytes()
    (sd / "src/label/lh.long.annot").write_bytes(struct.pack(">i", n + 50) + longer + table)
    _other_forms(sd / "src/label", region, colours)


def _other_forms(where: Path, region: np.ndarray, colours: list[tuple]) -> None:
    """The same regions as a GIFTI file of labels and as a volume of one voxel a vertex with its colour table."""
    import nibabel as nb

    names = ("unknown", "a", "b", "c", "band")
    table = nb.gifti.GiftiLabelTable()
    for k, (c, name) in enumerate(zip(colours, names, strict=True)):
        one = nb.gifti.GiftiLabel(k, *(v / 255 for v in c), 1)
        one.label = name
        table.labels.append(one)
    array = nb.gifti.GiftiDataArray(region.astype(np.int32), intent="NIFTI_INTENT_LABEL")
    nb.save(nb.gifti.GiftiImage(darrays=[array], labeltable=table), where / "lh.p.label.gii")
    table = mgh.colour_table([(k, name, *c, 0) for k, (c, name) in enumerate(zip(colours, names, strict=True))], "made")  # fmt: skip
    values = region.astype(np.int32).reshape(-1, 1, 1)
    mgh.write(where / "lh.v.mgz", mgh.mgh(values, kind=mgh.INT, tags=[table]))
    mgh.write(where / "lh.notable.mgz", mgh.mgh(values, kind=mgh.INT))
    mgh.write(where / "lh.few.mgz", mgh.mgh(values[:99], kind=mgh.INT, tags=[table]))
    mgh.write(where / "lh.odd.mgz", mgh.mgh(values.astype(np.float32) * 1.5, tags=[table]))


def _segmentations(where: Path, rng: np.random.Generator) -> None:
    """Heads of labels around the balls: cortex outside, white matter inside, structures at places of the surface."""
    x, y, z = np.meshgrid(*[np.arange(112) - 56] * 3, indexing="ij")
    # voxels of 1 mm around the origin: columns to the left, rows down, slices to the front
    r = np.sqrt(x**2 + y**2 + z**2)
    seg = np.where(r < 30, 2, np.where(r < 60, 3, 0)).astype(np.uint8)

    def ball(m: np.ndarray, at: tuple, size: float, label: int) -> None:
        m[(x - at[0]) ** 2 + (y - at[1]) ** 2 + (z - at[2]) ** 2 < size**2] = label

    made = {"seg": seg.copy(), "wall": np.full_like(seg, 10), "specks": np.zeros_like(seg), "only": np.full_like(seg, 3), "putamen": seg.copy()}  # fmt: skip
    for at, size, label in (((38, 0, 0), 14, 4), ((30, 22, 5), 9, 10), ((28, -20, 10), 8, 17), ((0, 38, 8), 6, 25), ((0, 0, 40), 6, 13), ((-38, 4, 4), 5, 18), ((0, -40, 0), 4, 77), ((-20, 30, -20), 5, 42)):  # fmt: skip
        ball(made["seg"], at, size, label)
    for k in range(12):
        ball(made["specks"], tuple(rng.integers(-38, 38, 3)), 6, 3)
        ball(made["putamen"], tuple(rng.integers(-38, 38, 3)), 4 + k / 3, 12)
    for name in ("wild", "wild2"):
        m = seg.copy()
        for label in STRUCTURES * 3:
            u = rng.normal(size=3)
            ball(m, tuple(u / np.linalg.norm(u) * 40), rng.uniform(1.5, 7), label)
        made[name] = m
    for name, m in made.items():
        mgh.write(where / f"{name}.mgz", mgh.mgh(m, kind=mgh.UCHAR))
    mgh.write(where / "short.mgz", mgh.mgh(made["seg"].astype(np.int16), kind=mgh.SHORT))
    mgh.write(where / "far.mgz", mgh.mgh(made["seg"][:70, :90], kind=mgh.UCHAR))
    ento = np.where((r < 45) & (y > 25), 3006, 0).astype(np.int32)
    mgh.write(where / "ento.mgz", mgh.mgh(ento, kind=mgh.INT))
    # (no volumes: a line of text, a header of no voxels, half a volume)
    whole = mgh.mgh(made["seg"], kind=mgh.UCHAR)
    (where / "text.mgz").write_bytes(b"bad\n")
    (where / "none.mgh").write_bytes(whole[:4] + bytes(12) + whole[16:300])
    (where / "half.mgh").write_bytes(whole[: len(whole) // 2])


S = "--srcsubject src --trgsubject trg"
H = f"{S} --hemi lh --regmethod surface"
A = f"--srclabel a.label {H}"
T = "--trglabel out.label"
FACE = "sd/src/surf/lh.white"
VALUES = {"projabs": ("1.5", "-2", "x"), "projfrac": ("0.5", "x"), "hashres": ("8", "16", "30", "2"), "dilate": ("1", "3", "0", "-1", "x"), "erode": ("1", "2", "50"), "open": ("1", "2"), "close": ("1", "3"), "ring": ("1", "2"), "trgsurface": ("pial", "nosuch"), "trgsurf": ("pial",),
          "surfreg": ("other.reg", "nosuch"), "srcsurfreg": ("other.reg",), "trgsurfreg": ("other.reg", "nosuch"), "srcsurfreg-file": ("sd/src/surf/lh.other.reg", "nosuch"), "trgsurfreg-file": ("sd/trg/surf/rh.sphere.reg", FACE), "outmask": ("m.mgh", "no/m.mgh", "x"), "outstat": ("m.mgz",),
          "sample": ("sd/trg/surf/lh.white", "sd/trg/surf/lh.pial", "nosuch"), "srcmaskframe": ("0",)}  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, versions, unknown options, missing values, what does not go together", [
        "", "--help", "--HELP", "--version", "--all-info", "--version --srclabel", "--zz", "-srclabel", "-", "--", "x", "--srclabel", "--direct", "--direct a", "--paint 3", "--srcmask a", "--regmethod x", "--srcmasksign up", "--Hash", "--SRCLABEL a", "--nohash --zz", "--surf-label2mask a b", "--label-cortex a b c",
        "--srcsubject a", "--srclabel a.label", "--srcsubject src --srclabel a.label", f"{S} --srclabel a.label", f"{S} --srclabel a.label {T}", f"--srclabel a.label {S} {T} --regmethod surface", f"--srclabel a.label {S} {T} --regmethod surface --srchemi lh", f"--srclabel a.label {S} {T} --regmethod surf --trghemi lh",
        f"--srclabel a.label --srcsubject ico --trgsubject trg {T} --regmethod volume", f"{A} {T} --regmethod vol", f"--srclabel a.label {S} {T} --regmethod volume --outmask m", f"--srclabel a.label {S} {T} --regmethod volume --src-invert", f"--srclabel a.label {S} {T} --regmethod volume --trg-invert",
        f"--srclabel a.label --srcsubject ico --trgsubject trg --hemi lh {T} --regmethod surface", f"--srclabel a.label --srcsubject src --trgsubject ico --hemi lh {T} --regmethod surface", f"--srclabel a.label --srcsubject talairach --trgsubject trg --hemi lh {T} --regmethod surface",
        f"{A} {T} --projabs 1 --projfrac 1", f"--srclabel a.label {S} {T} --regmethod volume --projabs 1", f"{A} {T} --xfm t.xfm --reg r.dat", f"--srclabel a.label {S} {T} --xfm t.xfm --reg r.dat"]),
    "options": ("every option with a value", [f"{A} {T} --{o} {v}" for o, values in VALUES.items() for v in values]),
    "flags": ("the options without a value, and several together", [
        f"{A} {T}", *(f"{A} {T} --{o}" for o in ("nohash", "norevmap", "src-invert", "trg-invert", "scanner", "hash", "revmap")), f"{A} {T} --nohash --norevmap", f"{A} {T} --src-invert --trg-invert --norevmap", f"{A} {T} --dilate 2 --erode 1 --close 1 --open 1 --ring 1",
        f"{A} {T} --projfrac 0.5 --dilate 1 --outstat m.mgh", f"{A} {T} --sd nosuch", f"--srclabel a.label --s src --hemi lh --regmethod surface {T}", f"--srclabel a.label {S} --srchemi lh --trghemi rh --regmethod surface {T}", f"--srclabel a.label {S} --srchemi rh --trghemi rh --regmethod surface {T}",
        f"--srclabel a.label {S} --srchemi rh --trghemi lh --regmethod surface {T}", f"{A} --trglabel lh.new", f"{A} --trglabel sub/lh.new", f"{A} --trglabel no/lh.new", f"--srclabel sd/src/label/lh.inside {H} {T}", f"--srclabel lh.inside.label {H} {T}"]),
    "labels": ("labels with and without vertices, beyond the surface, empty", [f"--srclabel {k}.label {H} {T} {o}" for k in ("loose", "mixed", "twice", "one", "zero", "none", "count", "beyond", "far", "minus", "all", "scan", "nosuch") for o in ("", "--norevmap")]
        + [f"--srclabel scan.label {H} {T} {o} {v}" for o in ("--to-tkr", "--to-scanner") for v in ("scan.mgz", "nosuch.mgz")] + [f"{A} {T} --to-scanner scan.mgz", f"{A} {T} --to-tkr scan.mgz", f"--srclabel all.label {H} {T} --src-invert", f"--srclabel beyond.label {H} {T} --src-invert"]),
    "paint": ("labels painted onto a surface", [f"--srclabel {k}.label {H} {T} --paint {d} {s} {o}" for k, d, s, o in (("a", 5, "white", ""), ("a", 0.5, "pial", ""), ("loose", 0.45, "white", ""), ("loose", 0.6, "pial", ""), ("a", "x", "white", ""), ("a", 3, "nosuch", ""), ("mixed", 0.3, "white", "--dminmin d.mgh"), ("loose", 9, "white", "--dminmin d.mgh --revmap"), ("far", 5, "white", ""), ("far", 5000, "white", ""), ("a", 0.5, "pial", "--trg-invert"), ("a", 0.5, "pial", "--outmask m.mgh"), ("a", 0.5, "pial", "--outstat m.mgh"), ("a", 5, "white", "--trg-invert"), ("a", 0.5, "pial", "--dilate 1"), ("loose", 0.5, "pial", "--open 1 --ring 1"))]),
    "paths": ("tksurfer's path files", [f"--usepathfiles --srclabel {k}.path {H} --trglabel out.path" for k in ("one", "two", "old", "empty", "none", "nohead", "version", "bare", "noversion", "nocount", "word", "minus", "short", "long", "blank", "cut", "comment", "nosuch")]
        + [f"--usepathfiles --srclabel two.path {S} --xfm t.xfm --regmethod volume --trglabel out.path", f"--usepathfiles --srclabel two.path {H} --trglabel no/out.path"]),
    "masks": ("source masks", [f"{A} {T} --srcmask {m}" for m in ("two.mgh 0.5 mgh", "two.mgh 0.5", "rows.mgh 0.2 mgh", "small.mgh 0.2 mgh", "v.w 0.5 paint", "v.w 0.5 w", "nosuch.w 0.5 w", "mask 0.3 curv", "nosuch 0.3 curv", "two.mgh 0.5 zzz", "nosuch.mgh 0.5 mgh", "two.mgh 99 mgh", "two.mgh x mgh")]
        + [f"{A} {T} --srcmask two.mgh 0.4 mgh --srcmasksign {s} --srcmaskframe {f}" for s in ("abs", "pos", "neg") for f in (0, 1)] + [f"{A} {T} --srcmask two.mgh 0.4 mgh --srcmaskframe 2", f"--srclabel zero.label {H} {T} --srcmask two.mgh 0.1 mgh", f"--srclabel beyond.label {H} {T} --srcmask two.mgh 0.01 mgh"]),
    "volume": ("the volume mapping", [f"--srclabel {k}.label {S} {T} --regmethod volume {o}" for k, o in (("a", ""), ("a", "--xfm t.xfm"), ("a", "--xfm t.xfm --xfm-invert"), ("a", "--xfm-invert"), ("loose", ""), ("none", ""), ("one", "--scanner"), ("a", "--xfm nosuch.xfm"), ("a", "--dilate 1"), ("a", "--sample sd/trg/surf/lh.white"))]
        + [f"--srclabel a.label {S} {T} --reg {r}" for r in ("r.dat", "nosuch.dat", "a.label")] + [f"--srclabel a.label --srcsubject nosuch --trgsubject trg {T} --regmethod volume"]),
    "ico": ("the icosahedron as source and target", [f"--srclabel one.label --srcsubject {s} --trgsubject {t} --hemi lh --regmethod surface {T} --srcicoorder {i} --trgicoorder {j} {o}" for s, t, i, j, o in (("src", "ico", 0, 0, "--norevmap --hashres 200"), ("src", "ico", 0, 0, "--nohash"), ("src", "ico", 0, 3, ""), ("ico", "trg", 0, 0, "--nohash"), ("src", "ico", 0, 0, ""))]
        + [f"--srclabel zero.label --srcsubject ico --trgsubject ico --hemi lh --regmethod surface {T} --srcicoorder 0 --trgicoorder 0"]),
    "direct": ("an annotation taken from one head to another, and its regions' holes filled", [f"{A} {T} --direct {a} {b}" for a, b in (("p.annot", "lh.new"), ("p", "lh.new"), ("lh.p.annot", "sub/new.annot"), ("sd/src/label/lh.p.annot", "new"), ("nosuch.annot", "x"), ("plain.annot", "y"), ("p.annot", "no/z"), ("short.annot", "x"), ("more.annot", "x"), ("long.annot", "x"), ("p.label.gii", "lh.new"), ("v.mgz", "lh.new"), ("v", "lh.new"), ("notable.mgz", "x"), ("few.mgz", "x"), ("odd.mgz", "lh.new"), ("p.annot", "lh.new.mgz"), ("p.annot", "sub/lh.new.nii.gz"), ("p.annot", "lh.new.label.gii"), ("p.annot", "sub/new.gii"), ("v.mgz", "lh.new.gii"), ("p.label.gii", "lh.new.mgh"), ("plain.annot", "lh.new.mgz"), ("plain.annot", "lh.new.gii"), ("nosuch.gii", "x"))]
        + [f"--srclabel a.label {T} --direct p.annot q {S} --srchemi lh --trghemi rh --regmethod surface", f"{A} {T} --direct p.annot q --hashres 2", f"--direct p.annot q {H}"] + [f"--annot-fill-holes {FACE} {a} m.mgh" for a in ("p.annot", "plain.annot", "p", "nosuch.annot", "sd/src/label/lh.p.annot", "sd/src/label/lh.short.annot", "sd/src/label/lh.more.annot", "sd/src/label/lh.long.annot", "sd/src/label/lh.whole.annot", "sd/src/label/lh.v.mgz", "sd/src/label/lh.odd.mgz", "sd/src/label/lh.notable.mgz", "sd/src/label/lh.few.mgz", "sd/src/label/lh.p.label.gii")] + [f"--annot-fill-holes {FACE} sd/src/label/lh.p.annot {o}" for o in ("m.mgz", "no/m.mgz", "m.annot")] + ["--annot-fill-holes nosuch p.annot m.mgh", f"--annot-fill-holes {FACE} p.annot no/m.mgz", f"--annot-fill-holes {FACE} p.annot m.mgz"]),
    "cortex": ("the label of the cortex from a segmentation", [f"--label-cortex {f} {s}.mgz {k} out.label {o}" for f, s, k, o in ((FACE, "seg", 1, ""), (FACE, "seg", 0, ""), (FACE, "seg", "x", ""), (FACE, "seg", 0, "ento.mgz"), (FACE, "seg", 0, "nosuch.mgz"), (FACE, "seg", 0, "text.mgz"), (FACE, "text", 0, ""), ("nosuch", "seg", 0, ""), (FACE, "nosuch", 0, ""), (FACE, "wall", 0, ""), (FACE, "specks", 0, ""), (FACE, "putamen", 0, ""), (FACE, "short", 0, ""), (FACE, "far", 0, ""), (FACE, "only", 0, ""), ("sd/trg/surf/lh.white", "seg", 1, ""), ("sd/trg/surf/rh.white", "seg", 0, ""), ("sd/trg/surf/lh.white", "wild", 1, ""), ("sd/trg/surf/rh.white", "wild", 0, ""), ("sd/trg/surf/lh.white", "wild2", 0, ""))]
        + [f"--label-cortex {FACE} seg.mgz 0 no/out.label", *(f"--label-cortex {FACE} {s} 0 out.label" for s in ("none.mgh", "half.mgh"))]),
    "alone": ("the options that are programs of their own", [f"--surf-label2mask {k}.label {FACE} m.mgh" for k in ("a", "loose", "beyond", "none", "nosuch")] + ["--surf-label2mask a.label nosuch m.mgh", f"--surf-label2mask a.label {FACE} no/m.mgh", f"--surf-label2mask a.label {FACE} m.mgh more"]
        + [f"--baryfill {FACE} {k}.label {d} out.label" for k, d in (("a", 0.1), ("a", 0.25), ("one", "x"), ("a", 0), ("a", -1), ("beyond", 0.1), ("loose", 0.5), ("nosuch", 0.1), ("one", 2))] + ["--baryfill nosuch a.label 0.1 out.label", f"--baryfill {FACE} one.label 0.1 no/out.label"]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (30, 1), "standard": (300, 2)}


def _drawn_head(rng: np.random.Generator, where: Path) -> str:
    """Balls of structures at random places of the surface, and the cortex's label from them."""
    x, y, z = np.meshgrid(*[np.arange(112) - 56] * 3, indexing="ij")
    r = np.sqrt(x**2 + y**2 + z**2)
    seg = np.where(r < rng.uniform(26, 40), 2, np.where(r < rng.uniform(38, 62), 3, 0)).astype(np.uint8)  # fmt: skip
    for _ in range(rng.integers(4, 90)):
        at = rng.normal(size=3)
        at *= rng.uniform(34, 46) / np.linalg.norm(at)
        size = rng.uniform(1.2, 9)
        seg[(x - at[0]) ** 2 + (y - at[1]) ** 2 + (z - at[2]) ** 2 < size**2] = rng.choice(STRUCTURES)  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(seg, kind=mgh.UCHAR, centre=[float(v) for v in rng.integers(-3, 4, 3)]))  # fmt: skip
    surf = f"sd/{rng.choice(['src', 'trg'])}/surf/{rng.choice(['lh', 'rh'])}.{rng.choice(['white', 'pial'])}"  # fmt: skip
    return f"--label-cortex {surf} r.mgz {rng.integers(0, 2)} out.label"


def _drawn_regions(rng: np.random.Generator, where: Path) -> str:
    """Regions of random patches, taken to the other head or without their holes."""
    from nibabel.freesurfer import read_geometry

    ball, _ = read_geometry(where / "sd/src/surf/lh.sphere.reg")
    u = ball / np.linalg.norm(ball, axis=1)[:, None]
    count = int(rng.integers(1, 9))
    region = np.zeros(len(u), np.int32)
    for _ in range(rng.integers(1, 25)):
        region[u @ u[rng.integers(len(u))] > rng.uniform(0.4, 1)] = rng.integers(0, count + 1)
    colours = [(k, f"r{k}", *(int(v) for v in rng.integers(0, 256, 3)), 0) for k in range(count + 1)]  # fmt: skip
    code = np.array([c[2] + (c[3] << 8) + (c[4] << 16) for c in colours])[region]
    rows = np.stack([np.arange(len(u)), code], 1).astype(">i4").tobytes()
    (where / "sd/src/label/lh.r.annot").write_bytes(struct.pack(">i", len(u)) + rows + mgh.colour_table(colours))  # fmt: skip
    if rng.random() < 0.5:
        return f"--annot-fill-holes {FACE} sd/src/label/lh.r.annot m.mgz"
    end = rng.choice(["new", "new.annot", "new.mgz", "new.nii", "new.gii"])
    return f"{A} {T} --direct r.annot lh.{end}"


def draw(rng: np.random.Generator, where: Path) -> str:
    """A label of a random patch of the source, some points moved or without a vertex, and a line; now and then a head of structures or
    a map of regions."""
    from nibabel.freesurfer import read_geometry

    kind = rng.random()
    if kind < 0.2:
        return _drawn_head(rng, where)
    if kind < 0.35:
        return _drawn_regions(rng, where)
    hemi = str(rng.choice(["lh", "rh"]))
    white, _ = read_geometry(where / f"sd/src/surf/{hemi}.white")
    ball, _ = read_geometry(where / f"sd/src/surf/{hemi}.sphere.reg")
    u = ball / np.linalg.norm(ball, axis=1)[:, None]
    at = np.flatnonzero(u @ u[rng.integers(len(u))] > rng.uniform(0.2, 1))
    rng.shuffle(at)
    points = []
    for v in at:
        moved = rng.random() < 0.2
        p = white[v] + (rng.normal(size=3) * 2 if moved else 0)
        points.append((-1 if moved and rng.random() < 0.5 else int(v), *p, rng.random()))
    (where / "r.label").write_text(label_text(points))
    words = ["--srclabel r.label", S, f"--hemi {hemi} --regmethod surface", T]
    ways = {"--dilate": 3, "--erode": 3, "--open": 2, "--close": 2, "--ring": 2}
    for name, most in ways.items():
        if rng.random() < 0.15:
            words.append(f"{name} {rng.integers(1, most + 1)}")
    for w, p in (("--nohash", 0.15), ("--norevmap", 0.2), ("--src-invert", 0.1), ("--trg-invert", 0.1), ("--outstat m.mgh", 0.3), ("--scanner", 0.1)):  # fmt: skip
        if rng.random() < p:
            words.append(w)
    if rng.random() < 0.3:
        words.append(str(rng.choice(["--projabs 1.25", "--projfrac 0.5", "--projfrac -0.3"])))
    if rng.random() < 0.2:
        words.append(f"--paint {rng.uniform(0, 4):.2f} {rng.choice(['white', 'pial'])}")
    return " ".join(words)


# ---------------------------------------------------------------- recon-all's calls


def calls(head: Path) -> list[tuple[str, str]]:
    """The labels a head has from ``fsaverage``: the hemisphere and the label."""
    out = []
    for p in sorted((head / "label").glob("?h.*.label")):
        hemi, name = p.name.split(".", 1)
        # (the cortex's label is made on the head itself, by --label-cortex)
        if (head.parent / "fsaverage/label" / p.name).is_file() and not name.startswith("cortex"):
            out.append((hemi, name))
    return out


def run_head(head: Path, threads: str, few: bool, checks: CheckList) -> None:
    """recon-all's own calls on a head: labels of ``fsaverage`` on it, against the files it kept."""
    home = freesurfer_env()["FREESURFER_HOME"]
    named = calls(head)
    named = named[:: max(1, len(named) // 4)] if few else named
    then = folder_then(head)
    for mode in ("fix", "reproduce"):
        wrong = []
        with folder(lambda where: None) as at:
            for d in ("sub/surf", "sub/label", "fsaverage"):
                (at.where / d).mkdir(parents=True)
            for h in ("lh", "rh"):
                for s in ("white", "sphere.reg"):
                    shutil.copyfile(head / f"surf/{h}.{s}", at.where / f"sub/surf/{h}.{s}")
            for d in ("surf", "label"):
                (at.where / "fsaverage" / d).symlink_to((head.parent / "fsaverage" / d).resolve())
            for hemi, name in named:
                words = f"--srcsubject fsaverage --srclabel {at.where}/fsaverage/label/{hemi}.{name} --trgsubject sub --trglabel ./{hemi}.{name} --hemi {hemi} --regmethod surface"  # fmt: skip
                env = {"OMP_NUM_THREADS": threads, "SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home}  # fmt: skip
                (code, _, err), _ = larmorx(PROGRAM, words.split(), at.where / "sub/label", env, mode)  # fmt: skip
                mine, theirs = at.where / f"sub/label/{hemi}.{name}", head / f"label/{hemi}.{name}"
                if code != 0:
                    wrong.append(f"{hemi}.{name}: status {code}: {err[-200:]}")
                    continue
                a, b = (undated(f.read_bytes()).split(b"\n", 1)[1] for f in (mine, theirs))
                if a != b:
                    wrong.append(f"{hemi}.{name} differs")
        checks(f"{len(named)} labels of fsaverage, {mode}", not wrong, detail="; ".join(wrong)[:900])  # fmt: skip
    _ = then


def _here(line: str) -> str:
    home = freesurfer_env().get("FREESURFER_HOME", "")
    own = "fh" if "ico" in line else shlex.quote(home)
    return f"FREESURFER_HOME={own} SUBJECTS_DIR=sd {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
# (FreeSurfer's programs always run with FREESURFER_HOME here: larmorx's answer without it is the specification's)
CALLED["messages"][1].append(_here(f"{A} {T}").replace(" SUBJECTS_DIR=sd", ""))
# (FS-630: a mark for a point without a vertex, before the vertices' memory: now and then a crash)
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "memory": ("FS-49", "FS-167", "FS-630", "FS-1455", "FS-1492", "FS-1493"), "aborts": True})  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.id.startswith("recorded-"):
        freesurfer_recorded_calls.run(PROGRAM, case, checks, mask)
    elif case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), *case.payload[2:], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if calls(h)]
    few = tier == "smoke"
    heads = heads[:1] if few else heads
    what = "labels of fsaverage on a recorded head"
    # (the first four calls of a head: the cortex's label, with and without the hippocampus and the amygdala)
    recorded_calls = freesurfer_recorded_calls.cases(tier, 4)
    return (
        LINES_OF.cases(tier)
        + recorded_calls
        + [
            Case(
                f"calls-{h.parent.parent.name}",
                "recorded",
                what,
                ("recorded", os.fspath(h), t, few),
            )
            for h, t in zip(heads, ["2", "1", "4", "3", "8"] * len(heads), strict=False)
        ]
    )


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_label2label: the clean room",
        tool="larmorx freesurfer mri_label2label (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mri_label2label, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
            ("recon-all's calls", "every point of the labels it kept, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_label2label.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, kind of label and failure), seeded labels with seeded options, and recon-all's calls on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
