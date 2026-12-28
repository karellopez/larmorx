# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_convert`` (the clean room of crate larmorx-fs-measures, written from ``specs/mris_convert.md``) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder with one subject made for it: a folded ball in every format of surfaces, with a volume's geometry and without, overlays, an
annotation, labels, paint files, patches, GIFTI files of many arrays, a group's surface. What sMRIPrep and ``vertexvol`` ask of it is run on copies of the
recorded heads' own surfaces too. ``-v`` is never given to FreeSurfer's program (its licence check takes it for a level of debugging).
"""

from __future__ import annotations

import base64
import re
import shlex
import shutil
import struct
import zlib
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_curvature_stats import label, sheet
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import folded, gifti, sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_paint import curvature
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-surface-convert"
PROGRAM = "mris_convert"


def annotation(codes: np.ndarray, entries: list[tuple] | None) -> bytes:
    """An annotation file: a number per vertex and, when given, the table of the regions' colours."""
    n = len(codes)
    b = struct.pack(">i", n) + np.stack([np.arange(n), codes], 1).astype(">i4").tobytes()
    return b if entries is None else b + mgh.colour_table(entries)


def paint(v: np.ndarray) -> bytes:
    """A paint file: a time, how many, and for each vertex its number and its value."""
    rows = b"".join(struct.pack(">I", k)[1:] + struct.pack(">f", x) for k, x in enumerate(v))
    return struct.pack(">h", 0) + struct.pack(">I", len(v))[1:] + rows


def gii(arrays: list[tuple[str, np.ndarray, dict[str, str]]], labels: list[tuple] = ()) -> bytes:
    """A GIFTI file of data arrays: each one's intent, values and metadata; ``labels``: key, name, colours."""
    codes = {"<i4": "INT32", "<f4": "FLOAT32"}
    t = f'<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">\n<GIFTI Version="1.0" NumberOfDataArrays="{len(arrays)}">\n<MetaData/>\n<LabelTable>\n'
    for key, name, (r, g, b, a) in labels:
        t += f'<Label Key="{key}" Red="{r}" Green="{g}" Blue="{b}" Alpha="{a}"><![CDATA[{name}]]></Label>\n'
    t += "</LabelTable>\n"
    for intent, v, meta in arrays:
        dims = " ".join(f'Dim{i}="{n}"' for i, n in enumerate(v.shape))
        said = "".join(f"<MD><Name><![CDATA[{a}]]></Name><Value><![CDATA[{c}]]></Value></MD>" for a, c in meta.items())  # fmt: skip
        data = base64.b64encode(zlib.compress(v.tobytes())).decode()
        t += f'<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{codes[v.dtype.str]}" ArrayIndexingOrder="RowMajorOrder" Dimensionality="{v.ndim}" {dims} Encoding="GZipBase64Binary" Endian="LittleEndian" ExternalFileName="" ExternalFileOffset="">\n<MetaData>{said}</MetaData>\n<Data>{data}</Data>\n</DataArray>\n'
    return (t + "</GIFTI>\n").encode()


def patch(at: np.ndarray, kept: np.ndarray, inner: np.ndarray, version: int = -1) -> bytes:
    """A binary patch file: of each vertex its number (below 0: on the cut) and its place; ``version`` None: the old form, in hundredths."""
    of = set(map(int, inner))
    rows = b"".join(struct.pack(">i3f", (v + 1) if int(v) in of else -(v + 1), *at[v]) for v in kept)  # fmt: skip
    if version is None:
        return struct.pack(">i", len(kept)) + b"".join(struct.pack(">i3h", (v + 1) if int(v) in of else -(v + 1), *(at[v] * 100).astype(int)) for v in kept)  # fmt: skip
    return struct.pack(">ii", version, len(kept)) + rows


def cube(size: tuple[float, ...]) -> tuple[np.ndarray, np.ndarray]:
    """A box of 26 vertices, each side four squares cut in two."""
    at, faces = [], []
    for axis in range(3):
        for end in (0, 2):
            for i in range(2):
                for j in range(2):
                    q = [
                        np.roll([end, i + a, j + b], axis)
                        for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))
                    ]
                    q = q if end else q[::-1]
                    k = [at.index(tuple(p)) if tuple(p) in at else (at.append(tuple(p)), len(at) - 1)[1] for p in q]  # fmt: skip
                    faces += [(k[0], k[1], k[2]), (k[0], k[2], k[3])]
    return np.array(at, float) * size, np.array(faces)


def askew(b: bytes, angle: float = 0.3) -> bytes:
    """A surface whose volume stands askew, with voxels of three sizes."""
    c, s = np.cos(angle), np.sin(angle)
    turn = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]]) @ np.array([[1, 0, 0], [0, c, -s], [0, s, c]])  # fmt: skip
    for name, v in (("voxelsize", (1.5, 1.25, 1)), *(("xyz"[k] + "ras   ", turn[:, k]) for k in range(3)), ("cras   ", (3, -4, 5))):  # fmt: skip
        line = f"{name} = " + " ".join(f"{x:.15e}" for x in v)
        b = re.sub(rb"(?m)^" + name.encode() + rb" = .*$", line.encode(), b)
    return b


#: Texts for paint files: ends without a new line, comments, empty lines, a line too long, counts that are none.
TEXTS = {"a": "0\n5", "b": "0\n2\n1 1\n2 2", "c": "# c\n0\n2\n1 1\n2 2\n", "d": "\n\n0\n2\n1 1\n", "e": "0\n2\n1 1\n", "f": "0\n3\n1 1\n\n2 2\n4 4\n", "g": "0\n1\n1 1 # x\n  2 2\n", "h": "0\n2 # n\n1 1\n", "i": "0\n2\n1 1\n" + "x" * 300 + "\n", "j": "0\n#\n#\n2\n", "k": "0\nx\n1 1\n", "l": "0\n-2\n1 1\n", "m": ""}  # fmt: skip


def fill(where: Path) -> None:
    rng = np.random.default_rng(31)
    surf, labels = where / "sd/s/surf", where / "sd/s/label"
    for d in (surf, labels, where / "sd/s/mri/transforms", where / "out"):
        d.mkdir(parents=True)
    at, f = folded(rng, 3, 0.25, 0.1)
    n = len(at)
    for hemi in ("lh", "rh"):
        for name, size in (("white", 1.0), ("pial", 1.1), ("orig", 0.98), ("inflated", 1.4)):
            (surf / f"{hemi}.{name}").write_bytes(surface(at * size, f, 1.0))
        (labels / f"{hemi}.cortex.label").write_text(label([(int(v), *at[v], 0.5) for v in np.flatnonzero(at[:, 2] > -20)]))  # fmt: skip
        for name in ("thickness", "curv"):
            (surf / f"{hemi}.{name}").write_bytes(
                curvature(np.round(rng.normal(size=n), 3), len(f))
            )
    (surf / "lh.bare").write_bytes(surface(at, f))
    (surf / "lh.coarse").write_bytes(surface(sphere(2)[0] * 40, sphere(2)[1], 1.0))
    small, g = sphere(1)
    (surf / "lh.small").write_bytes(surface(small * 30, g, 1.0))
    flat, h = sheet(6)
    (surf / "lh.open").write_bytes(surface(flat, h, 1.0))
    (surf / "lh.g.gii").write_bytes(gifti(at, f))
    (surf / "lh.short").write_bytes(curvature(rng.normal(size=n - 5), len(f)))
    (surf / "lh.text").write_text("nothing\n")
    mgh.write(surf / "lh.stack.mgh", mgh.mgh(rng.normal(size=(n, 1, 1, 3)).astype(np.float32)))
    mgh.write(surf / "lh.one.mgz", mgh.mgh(rng.normal(size=(n, 1, 1)).astype(np.float32)))
    mgh.write(where / "sd/s/mri/T1.mgz", mgh.mgh(np.zeros((32, 30, 28), np.uint8), kind=mgh.UCHAR, voxel=(1.5, 1.25, 1), centre=(3, -4, 5)))  # fmt: skip
    mgh.write(where / "sd/s/mri/orig.mgz", mgh.mgh(np.zeros((32, 30, 28), np.uint8), kind=mgh.UCHAR, voxel=(1.5, 1.25, 1), centre=(3, -4, 5)))  # fmt: skip
    colours = [(k, f"r{k}", 20 * k + 5, 250 - 30 * k, 7 * k, 0) for k in range(5)]
    codes = np.array([20 * k + 5 + 256 * (250 - 30 * k) + 65536 * 7 * k for k in range(5)])
    region = (np.arange(n) // 40) % 5
    (labels / "lh.p.annot").write_bytes(annotation(codes[region], colours))
    (labels / "lh.plain.annot").write_bytes(annotation(codes[region], None))
    (where / "p.ctab").write_text("".join(f"{k} n{k} {20 * k + 5} {250 - 30 * k} {7 * k} 0\n" for k in range(5)))  # fmt: skip
    (where / "stats.txt").write_text("r1 2.5\nr3 -1\nr9 4\n")
    part = [(int(v), *at[v], float(rng.uniform())) for v in np.flatnonzero(at[:, 0] > 9)]
    (labels / "lh.part.label").write_text(label(part))
    (labels / "lh.beyond.label").write_text(label([*part[:3], (n + 2, 0, 0, 0, 1)]))
    held = [("LABEL", region.astype("<i4") % (k + 2), {}) for k in (1, 2)]
    four = [(0, "none", (0, 0, 0, 0)), (1, "one", (1, 0.5, 0.25, 1)), (2, "two", (0.1, 0.9, 0.3, 1)), (3, "three", (0.1, 0.4, 0.9, 1))]  # fmt: skip
    (labels / "lh.two.gii").write_bytes(gii([*held, ("SHAPE", region.astype("<f4"), {})], four))
    (labels / "lh.rgb.gii").write_bytes(gii([("RGBA_VECTOR", (rng.uniform(size=(n, 4)) * 4).round().astype("<f4") / 4, {})]))  # fmt: skip
    mgh.write(labels / "lh.vol.mgz", mgh.mgh(region.reshape(-1, 1, 1).astype(np.int32), kind=mgh.INT, tags=[mgh.colour_table(colours, "made")]))  # fmt: skip
    (where / "more.txt").write_text(
        "R1 3\nr1 2.5 9\nr2 1\nr2 2\n  r3   4\nr4\t5\nunknown 7\nr0 1e3x\nr1"
    )
    (where / "first.txt").write_text("\nr1\n")
    # a box (edges of the same length with faces of two sizes), a ball with a hole, a surface that says how it was made, one askew
    corner, box = cube((1, 2, 3))
    (surf / "lh.box").write_bytes(surface(corner, box, 1.0))
    (surf / "lh.hole").write_bytes(surface(small * 30, np.delete(g, 50, 0), 1.0))
    (surf / "lh.turned").write_bytes(
        surface(small * 30, np.array([np.roll(q, rng.integers(3)) for q in g]), 1.0)
    )
    (surf / "lh.told").write_bytes(
        surface(small * 30, g, 1.0)
        + b"".join(struct.pack(">iq", 3, len(s)) + s for s in (b"one step\0", b"another\0"))
    )
    (surf / "lh.askew").write_bytes(askew(surface(at, f, 1.0)))
    (where / "v.w").write_bytes(paint(np.round(rng.normal(size=20), 2)))
    (where / "v.txt").write_text("0\n5\n" + "".join(f"{k} {k / 4 - 1}\n" for k in range(4)) + "x\n")
    (where / "one.txt").write_text("0\n")
    for name, t in TEXTS.items():
        (where / f"t-{name}.txt").write_text(t)
    (where / "part.w").write_bytes(paint(np.arange(9.0))[:40])
    (where / "names.txt").write_text("r1 2.5\nnothing\n\nr2\nr3 -1\n")
    # a surface in scanner coordinates (its number in the file), a group's surface, a part cut out
    whole = surface(at, f, 1.0)
    (surf / "lh.scanner").write_bytes(
        whole.replace(struct.pack(">ii", 2, 0), struct.pack(">ii", 2, 1), 1)
    )
    (surf / "lh.group").write_bytes(whole + struct.pack(">iqf", 19, 4, 5000.0))
    kept, inner = (np.flatnonzero(at[:, 1] > y) for y in (-10, -4))
    disk, middle = (np.flatnonzero(at[:, 1] > y) for y in (22, 26))
    flat = np.stack([at[:, 0], at[:, 2], np.zeros(n)], 1)
    for name, b in (
        ("lh.cut.patch", patch(at, kept, inner)),
        ("rh.cut.patch", patch(at, kept, inner)),
        ("lh.flat.patch", patch(flat, disk, middle)),
        ("lh.whole.patch", patch(at, np.arange(n), np.arange(n))),
        ("lh.old.patch", patch(at, kept, inner, None)),
        ("lh.odd.patch", patch(at, kept[: len(kept) // 2 * 2 - 1], inner)),
        ("lh.beyond.patch", patch(np.vstack([at, at]), np.array([3, n + 5]), inner)),
    ):
        (surf / name).write_bytes(b)
    (surf / "lh.cut.asc").write_text(
        f"#!ascii patch\n{len(disk)} 0\n"
        + "".join(
            f"{(v + 1) if v in middle else -(v + 1)} vno={v}\n{at[v, 0]:f}  {at[v, 1]:f}  {at[v, 2]:f}\n"
            for v in disk
        )
    )
    # surfaces with overlays of every kind in their GIFTI files
    xyz, tri = ("POINTSET", at.astype("<f4"), {"AnatomicalStructurePrimary": "CortexLeft"}), ("TRIANGLE", f.astype("<i4"), {})  # fmt: skip
    v = [np.round(rng.normal(size=n), 3).astype("<f4") for _ in range(8)]
    named = lambda s, **k: {"Name": s, **k}  # noqa: E731
    kind = {"ShapeDataType": "Curvature"}
    rgb = [(0, "none", (0, 0, 0, 0)), (1, "one", (1, 0.5, 0.25, 1)), (2, "two", (0.1, 0.9, 0.3, 1))]
    files = {
        "all": ([xyz, tri, ("SHAPE", v[0], named("lh.thickness", ShapeDataType="Thickness")), ("SHAPE", v[1], kind), ("SHAPE", v[2], named("x/lh.b.gii", ShapeDataType="odd"))], []),
        "labels": ([xyz, tri, ("LABEL", rng.integers(0, 3, n).astype("<i4"), named("node label")), ("SHAPE", v[1], named("lh.c", **kind))], rgb),
        "stats": ([xyz, tri, ("TTEST", v[0], named("t one")), ("TTEST", v[1], {}), ("ZSCORE", v[2], {}), ("SHAPE", v[3], named("lh.s", **kind)), ("TTEST", v[4], {}), ("FTEST", v[5], {})], []),
        "one": ([xyz, tri, ("NONE", v[6], {}), ("ESTIMATE", v[7], {})], []),
        "shapes": ([("SHAPE", v[0], named("lh.d")), ("SHAPE", v[1], {})], []),
        "series": ([xyz, tri, *(("TIME_SERIES", q, {}) for q in v[:3])], []),
        "colours": ([xyz, tri, ("RGBA_VECTOR", rng.uniform(size=(n, 4)).astype("<f4").round(1), {}), ("SHAPE", v[1], named("lh.e", **kind)), ("VECTOR", rng.normal(size=(n, 3)).astype("<f4"), {})], []),
        "part": ([("NODE_INDEX", np.arange(n)[::-1].astype("<i4").copy(), {}), xyz, tri, ("SHAPE", v[0], named("lh.f", **kind)), ("TTEST", v[1], {}), ("ZSCORE", v[2], {})], []),
        "geo": ([("POINTSET", at.astype("<f4"), {"VolGeomFname": "o.mgz", **dict(zip((f"VolGeom{k}" for k in ("Width", "Height", "Depth", "Xsize", "Ysize", "Zsize", *(f"{a}_{b}" for a in "XYZC" for b in "RAS"))), ["256", "256", "256", "1", "1", "1", "-1", "0", "0", "0", "0", "-1", "0", "1", "0", "5", "-6", "7"], strict=True))}), tri, ("SHAPE", v[0], named("lh.k", **kind)), ("TTEST", v[1], {}), ("TTEST", v[2], {})], []),
        "runs": ([xyz, tri, ("TTEST", v[1], {}), ("SHAPE", v[0], named("lh.k", **kind)), ("TTEST", v[2], {})], []),
        "single": ([xyz, tri, ("TTEST", v[1], {}), ("SHAPE", v[0], named("lh.k", **kind)), ("ZSCORE", v[2], {}), ("SHAPE", v[3], kind), ("SHAPE", v[4], named("", **kind)), ("SHAPE", v[5], named("a//", **kind)), ("CHISQ", v[6], {})], []),
        "untold": ([xyz, tri, ("SHAPE", v[0], named("lh.d")), ("SHAPE", v[1], {})], []),
        "short": ([xyz, tri, ("SHAPE", v[0][:-1].copy(), named("lh.g"))], []),
    }  # fmt: skip
    for name, (arrays, labels_) in files.items():
        (where / f"{name}.gii").write_bytes(gii(arrays, labels_))
    (where / "sd/s/mri/transforms/talairach.xfm").write_text("MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n1.1 0 0.05 3\n0 0.95 0.1 -2\n-0.1 0 1.05 1.5;\n")  # fmt: skip


W = "sd/s/surf/lh.white"
IN = {"white": W, "bare": "sd/s/surf/lh.bare", "gifti": "sd/s/surf/lh.g.gii", "open": "sd/s/surf/lh.open"}  # fmt: skip
OUT = ("out/lh.o", "out/o.gii", "out/lh.o.asc", "out/o.vtk", "out/o.stl", "out/lh.o.tri", "out/o.geo", "out/o.ico", "out/o.mgz", "out/o.nii.gz", "o")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, what does not go together", [
        "", "--help", "--version", "--all-info", "-?", "-u", "-h", "-x a b", "--zz a b", "-", "a", f"{W}", f"{W} a b", f"--combinesurfs {W} a", "nosuch out/lh.o", f"{W} no/lh.o", f"{W} no/o.gii", f"{W} no/o.stl", f"{W} no/o.vtk", f"{W} no/o.mgz",
        *(f"--{o}" for o in ("da_num", "upsample", "to-surf", "vol-geom", "label2mask", "area", "angle", "volume", "volume2", "to-curv", "max-edge-stat", "annot", "ctab", "parcstats", "label", "labelstats", "giftioutdir")), "-c", "-f", "-o", "-s", "-t", "--upsample 1", "--volume s", "--volume s lh", "--label a",
        f"-c a b {W} o.gii", f"--mergegifti -c a {W} o.mgh", f"--splitgifti {W} o", "--splitgifti sd/s/surf/lh.g.gii o.gii", f"--combinesurfs -c a {W} {W} o", f"--to-scanner --to-tkr {W} out/lh.o", f"-t s -c a {W} o", f"--labelstats o {W} o", f"--parcstats stats.txt {W} o",
    ]),
    "surfaces": ("a surface in every format", [f"{i} {o}" for i in IN.values() for o in OUT] + [f"{W} o.gii", f"{W} rh.o", f"{W} lh.o.gii", f"sd/s/surf/lh.small {W}", "sd/s/surf/lh.pial out/lh.pial.gii"]),
    "changes": ("a surface that is changed on its way", [
        *(f"{o} {i} {to}" for o in ("--to-scanner", "--to-tkr", "--userealras", "--usesurfras", "--cras_add", "--cras_correction", "--cras_subtract", "--cras_remove") for i in (W, IN["bare"], "sd/s/surf/lh.scanner") for to in ("out/lh.o",)), *(f"{o} {W} out/o.gii" for o in ("--to-scanner", "--to-tkr", "--cras_add", "--remove-vol-geom", "--vol-geom sd/s/mri/T1.mgz", "--delete-cmds")), *(f"{o} sd/s/surf/lh.scanner out/o.gii" for o in ("--to-scanner", "--to-tkr", "--cras_subtract")),
        "--cras_add --cras_subtract " + W + " out/lh.o", "--to-scanner --cras_add " + W + " out/lh.o", "--cras_add --to-tkr sd/s/surf/lh.scanner out/lh.o", *(f"{o} {W} out/lh.o" for o in ("--center", "--left-right-rev", "--center --left-right-rev", "--delete-cmds", "--remove-vol-geom", "--vol-geom sd/s/mri/T1.mgz", "--vol-geom nosuch", "--to-surf sd/s/surf/lh.pial", "--to-surf sd/s/surf/lh.small", "--to-surf nosuch", "-s 2", "-s 0", "-s -1", "-s x", "-r", "-t s", "-t nobody", "-s 1.5 -t s --center", "--vol-geom sd/s/mri/T1.mgz --to-scanner", "--remove-vol-geom --to-scanner")),
        *(f"{o} sd/s/surf/lh.group out/lh.o" for o in ("", "-r", "-r -s 2")), "-t s --to-scanner " + W + " out/o.gii", "--cras_add -t s " + W + " out/lh.o", *(f"{o} {i} out/o.gii" for o in ("-t s", "-s 2", "--center", "--left-right-rev", "--to-surf sd/s/surf/lh.pial") for i in (W, "sd/s/surf/lh.scanner")), "-r sd/s/surf/lh.group out/o.gii", *(f"{o} -s 2.7 {W} out/o.gii" for o in ("", "--cras_add", "--center", "-t s", "--to-scanner")), "-r sd/s/surf/lh.group out/lh.o.asc",
    ]),
    "normals": ("the normals after a move", [
        *(f"{o} {q}sd/s/surf/lh.{i} out/{to}" for i, moves in (("askew", ("", "-t s", "-s 2.7", "--to-scanner", "--to-surf sd/s/surf/lh.pial", "--center", "--left-right-rev", "--cras_add", "--upsample 1 1", "-t s -s 2", "--center --left-right-rev --cras_subtract", "--to-scanner --left-right-rev", "--left-right-rev --upsample 1 0", "--left-right-rev --upsample 2 1")), ("group", ("-r", "-r -t s"))) for o in moves for q, to in (("", "o.stl"), ("-n ", "o.mgh"))), *(f"-p {o} sd/s/surf/lh.cut.patch out/o.stl" for o in ("-t s", "-o lh.pial", "-o lh.pial -s 2", "--to-scanner", "-o lh.pial --cras_add")),
        *(f"--splitgifti --giftioutdir out {o} {i}.gii out/{to}" for i in ("all", "geo") for o in ("-t s", "-s 2", "--to-scanner", "--cras_add", "--upsample 1 1", "-n", "-n -t s", "") for to in ("o.stl", "o.mgh")),
    ]),
    "finer": ("a surface cut finer", [
        *(f"--upsample {n} {k} sd/s/surf/lh.{i} out/lh.o" for n, k in ((1, 0), (1, 1), (1, 2), (1, 3), (1, 4), (2, 1)) for i in ("small", "box", "open", "hole", "turned")), *(f"--upsample {n} {k} sd/s/surf/lh.small out/lh.o" for n, k in ((0, 1), (-1, 1), (1, 9), (2, -1), (3, 2))), *(f"--upsample 1 1 {i} out/lh.o" for i in (W, "sd/s/surf/lh.told", "sd/s/surf/lh.scanner", "sd/s/surf/lh.group", IN["bare"], IN["gifti"])),
        *(f"--upsample 1 {k} sd/s/surf/lh.small out/{o}" for k, o in ((0, "o.gii"), (3, "lh.o.asc"), (1, "o.vtk"), (1, "o.mgz"))), "--upsample 1 1 --to-scanner sd/s/surf/lh.small out/lh.o", "--upsample 1 1 --delete-cmds sd/s/surf/lh.told out/lh.o", "--upsample 1 1 -s 2 --center sd/s/surf/lh.box out/lh.o", "--upsample 1 1 -n sd/s/surf/lh.box out/o.mgh", "--upsample 1 1 --to-surf " + W + " sd/s/surf/lh.small out/lh.o",
    ]),
    "overlays": ("numbers of the vertices", [
        *(f"-c sd/s/surf/lh.thickness {W} {o}" for o in ("out/lh.o", "out/o.gii", "out/o.mgh", "out/o.nii.gz", "out/lh.o.asc", "out/o.vtk", "o", "lh.x", "o.gii", "no/o.gii", "out/lh.t.thickness.gii")), *(f"-c {c} {W} out/{o}" for c in ("thickness", "lh.thickness", "sd/s/surf/lh.stack.mgh", "sd/s/surf/lh.one.mgz", "sd/s/surf/lh.short", "sd/s/surf/lh.text", "nosuch", "sd/s/label/lh.p.annot", "out.gii") for o in ("o.gii", "o.mgh")),
        f"-c lh.thickness -c lh.curv {W} out/o.gii", f"-c lh.thickness --to-scanner {W} out/o.gii", f"--mergegifti -c lh.thickness lh.curv {W} out/o.gii", f"--mergegifti -c lh.thickness {W} out/o.gii", f"--mergegifti -c lh.stack.mgh lh.curv {W} out/o.gii", f"--mergegifti -c nosuch {W} out/o.gii", f"--mergegifti --to-scanner -c lh.thickness lh.curv {W} o.gii", f"-c lh.thickness --mergegifti {W} out/o.gii", f"--mergegifti -c lh.thickness lh.stack.mgh {W} no/o.gii", f"--mergegifti -c lh.curv nosuch lh.thickness {W} out/o.gii", f"--mergegifti -c lh.short {W} out/o.gii",
    ]),
    "annotations": ("regions and labels", [
        *(f"--annot {a} {W} out/{o}" for a in ("sd/s/label/lh.p.annot", "sd/s/label/lh.plain.annot", "nosuch") for o in ("lh.o.annot", "o.gii", "o.mgh", "lh.o")), f"--annot sd/s/label/lh.p.annot --ctab p.ctab {W} out/o.gii", f"--annot sd/s/label/lh.p.annot --no-writect {W} out/o.gii", f"--annot sd/s/label/lh.p.annot --no-writect {W} out/lh.o.annot", f"--annot sd/s/label/lh.p.annot {W} o.annot", f"--annot p.annot {W} no/o.gii", f"--annot p.annot {W} no/lh.o.annot", f"--annot p.annot {W} no/o.mgh", f"--annot p.annot --ctab nosuch {W} out/o.gii", f"--ctab nosuch {W} out/lh.o",
        *(f"--annot {q} {W} out/{o}" for q in ("two.gii", "two.gii --da_num 0", "two.gii --da_num 1", "two.gii --da_num 2", "two.gii --da_num -1", "two.gii --da_num -2", "two.gii --da_num 7", "two.gii --ctab p.ctab", "p.annot --da_num 7", "p.annot --ctab p.ctab", "rgb.gii", "rgb.gii --ctab p.ctab", "vol.mgz", "vol.mgz --ctab p.ctab", "./labels.gii", "./labels.gii --ctab p.ctab") for o in ("lh.o.annot", "o.gii", "o.mgh")), f"--annot p.annot --label part one {W} out/o.gii", f"--label part one -c lh.thickness {W} out/o.gii", f"--annot p.annot --to-scanner {W} out/o.gii", *(f"--label sd/s/label/lh.part.label one {W} {o}" for o in ("o.gii", "o.annot")), f"--annot p.annot {W} o.gii",
        *(f"--annot sd/s/label/lh.p.annot --parcstats {t} {W} out/{o}" for t in ("stats.txt", "nosuch", "names.txt", "more.txt", "first.txt") for o in ("lh.o", "o.gii")), f"--annot plain.annot --parcstats stats.txt {W} out/o.asc", f"--annot p.annot --ctab p.ctab --parcstats stats.txt {W} out/o.asc", *(f"--annot p.annot --parcstats stats.txt {W} {o}" for o in ("no/lh.o", "out/o", "out/o.mgh", "out/o.vtk", "o.gii", "o.asc", "o", "o.mgh", "no/o.gii", "no/o.asc", "no/o.vtk", "out/o.nii.gz")), *(f"--label sd/s/label/lh.part.label Left-Hippocampus {W} out/{o}" for o in ("lh.o.annot", "o.gii")), f"FREESURFER_HOME=/nowhere --label sd/s/label/lh.part.label V1 {W} out/lh.o.annot", f"--label sd/s/label/lh.part.label one {W} no/lh.o.annot", f"--label sd/s/label/lh.part.label one --labelstats no/s.gii {W} out/o.gii", *(f"--label sd/s/label/lh.{q}.label {name} {W} out/{o}" for q in ("part", "beyond", "nosuch") for name in ("one",) for o in ("lh.o.annot", "o.gii", "lh.o", "o.mgh")), f"--label part V1 {W} out/o.gii", f"--label sd/s/label/lh.part.label ctx-lh-unknown {W} out/lh.o.annot", f"--label sd/s/label/lh.part.label one --labelstats out/s.gii {W} out/o.gii", f"--label sd/s/label/lh.part.label one --labelstats out/s.mgh {W} out/o.gii",
    ]),
    "texts": ("normals, neighbours, places, paint files, two surfaces as one", [
        *(f"{o} {i} {to}" for o in ("-n", "-a") for i, to in ((W, "out/lh.o"), (W, "out/o.asc"), ("sd/s/surf/lh.open", "o.asc"), (W, "out/o.gii"), (W, "no/o"), (W, "no/o.asc"), (W, "out/o.mgh"))), "v.w out/v.txt", "v.txt out/v.w", "one.txt out/v.w", "nosuch.w out/v.txt", "nosuch.txt out/v.w", "v.w no/v.txt", *(f"t-{k}.txt out/{k}.w" for k in TEXTS), "part.w out/v.txt", "t-e.txt no/v.w", "out/v.w v.txt", *(f"--combinesurfs {W} sd/s/surf/lh.small {o}" for o in ("out/lh.o", "out/o.gii", "out/o.asc")), f"--combinesurfs {W} nosuch out/lh.o", *(f"--combinesurfs {o} sd/s/surf/lh.small sd/s/surf/lh.small out/{to}" for o in ("", "-s 2", "--upsample 1 1") for to in ("o.stl", "o.geo", "lh.o", "o.mgz")), f"--combinesurfs --to-scanner {W} {W} out/lh.o",
        *(f"-f {v} {W} {o}" for v in ("sd/s/mri/T1.mgz", "nosuch", "sd/s/surf/lh.stack.mgh") for o in ("out/o.nii", "out/o.gii")),
    ]),
    "measures": ("what ends the program at once", [
        f"--area {W} out/a.mgh", f"--area {W} out/lh.a", "--area sd/s/surf/lh.group out/a.mgh", "--area sd/s/surf/lh.scanner out/a.mgh", "--area sd/s/surf/lh.askew out/a.mgh", "--area nosuch a", f"--area {W} no/a.mgh", *(f"--angle {i} {o}" for i in (W, IN["bare"], IN["gifti"], "nosuch", "sd/s/surf/lh.scanner", "sd/s/surf/lh.askew", "sd/s/surf/lh.open") for o in ("out/a.mgz",)), f"--angle {W} out/a", f"--angle {W} out/a.gii", f"--angle {W} no/a.mgh", *(f"--max-edge-stat {i} {m} out/e.mgh" for m in (0, 1, 2, 3, -1, "x") for i in (W, "sd/s/surf/lh.box", "sd/s/surf/lh.open", "sd/s/surf/lh.hole")), f"--max-edge-stat {W} 0 out/lh.e", "--max-edge-stat nosuch 0 out/e.mgh", *(f"--label2mask {W} {q} out/m.mgh" for q in ("sd/s/label/lh.part.label", "sd/s/label/lh.beyond.label", "nosuch")), "--label2mask nosuch sd/s/label/lh.part.label m.mgh",
        *(f"--volume s {h} {o}" for h, o in (("lh", "out/v.mgh"), ("rh", "out/rh.v"), ("lh", "no/v.mgh"), ("xh", "v"), ("lh", "v.gii"))), "--volume nobody lh v", *(f"--volume2 {W} sd/s/surf/lh.pial {q} {o}" for q in ("nolabel", "sd/s/label/lh.part.label", "nosuch") for o in ("out/lh.v", "out/v.mgh")), f"--volume2 {W} sd/s/surf/lh.small nolabel v", f"--volume2 sd/s/surf/lh.small {W} nolabel out/lh.v", f"--volume2 sd/s/surf/lh.small {W} sd/s/label/lh.part.label v", "--volume2 nosuch a nolabel v", *(f"--to-curv {v} {W} out/{o}" for v in ("sd/s/surf/lh.stack.mgh", "sd/s/surf/lh.one.mgz", "sd/s/mri/T1.mgz", "nosuch") for o in ("lh.c", "c.mgh")),
    ]),
    "patches": ("a part of a surface cut out", [
        *(f"-p sd/s/surf/lh.{q}.patch out/{o}" for q in ("cut", "flat") for o in ("lh.o", "o.gii", "o.asc", "lh.o.patch", "o.vtk", "o.geo", "o.stl", "o.mgh")), "-p -o sd/s/surf/lh.white sd/s/surf/lh.cut.patch out/lh.o", "-p -o lh.white sd/s/surf/lh.flat.patch out/o.asc", "-p -o sd/s/surf/lh.g.gii sd/s/surf/lh.flat.patch out/o.gii", "-p -o nosuch sd/s/surf/lh.cut.patch out/lh.o", "-p -o sd/s/surf/lh.small sd/s/surf/lh.flat.patch out/o.asc", "-p nosuch out/lh.o", "-p sd/s/surf/lh.nosuch out/lh.o", "-p sd/s/surf/rh.cut.patch out/o.asc", "-p sd/s/surf/lh.old.patch out/o.asc", "-p sd/s/surf/lh.cut.asc out/lh.o", "-p sd/s/surf/lh.odd.patch out/o.geo", *(f"-p sd/s/surf/lh.whole.patch out/{o}" for o in ("o.gii", "o.asc", "o.stl", "lh.o")), "-p -s 2.74 -o lh.pial sd/s/surf/lh.cut.patch out/o.gii",
        "-p sd/s/surf/lh.beyond.patch out/lh.o", "-p sd/s/label/lh.part.label out/lh.o", "-p sd/s/surf/lh.g.gii out/lh.o", "-p sd/s/surf/lh.one.mgz out/o.asc", "-p sd/s/surf/lh.cut.patch no/lh.o", "-p sd/s/surf/lh.cut.patch no/o.gii", "-p sd/s/surf/lh.cut.patch no/o.asc", *(f"-p {o} sd/s/surf/lh.cut.patch out/{to}" for o in ("--to-scanner", "--cras_add", "-s 2", "--center", "--left-right-rev", "--to-surf sd/s/surf/lh.pial", "--vol-geom sd/s/mri/T1.mgz", "--upsample 1 1", "-t s", "-n", "-a", "-c lh.thickness", "--annot sd/s/label/lh.p.annot") for to in ("lh.o", "o.asc", "o.gii")),
    ]),
    "split": ("the overlays of a GIFTI file, each in a file of its own", [
        "--splitgifti --giftioutdir out sd/s/surf/lh.g.gii out/o.gii", *(f"--splitgifti --giftioutdir out {q}.gii out/{o}" for q in ("all", "labels", "stats", "one", "shapes", "series", "colours", "part", "single", "runs", "untold", "short", "nosuch") for o in ("lh.o", "o.gii")), "--splitgifti --giftioutdir no all.gii out/lh.o", "--splitgifti --giftioutdir out/ all.gii out/lh.o", "--splitgifti --giftioutdir out --to-scanner all.gii o.asc", "--splitgifti --giftioutdir out -c lh.thickness all.gii out/lh.o", "all.gii out/lh.o", "all.gii out/o.gii", "-c nosuch all.gii out/lh.o", "-c nosuch --splitgifti --giftioutdir out stats.gii out/o.gii",
    ]),
}  # fmt: skip
RANDOM = {"smoke": (25, 1), "standard": (400, 2)}


#: The defects by which FreeSurfer answers from memory: numbers that a short file lacks, a data array that the file does not have, a
#: kind of numbers that a GIFTI file does not say, a label's vertex that the surface does not have,
#: the finer surface's temporary name in its file, a patch made finer.
MEMORY = ("FS-49", "FS-167", "FS-388", "FS-391", "FS-1965", "FS-1971", "FS-2440")


def mask(text: str) -> str:
    """The line about the temporary file of ``--upsample`` left out (its name is another in every run, and larmorx needs no such file), and the
    environment's first variable hidden, which FreeSurfer takes for a hemisphere that was not given."""
    text = re.sub(r"(\(null\)/surf/)[A-Za-z_0-9]+=.*?(\.white\b)", r"\1*\2", text)
    return re.sub(r"(?m)^MRISupsampleSplit\(\): writing/reading temporary surf to .*\n", "", text)


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    more = "" if line.startswith("FREESURFER_HOME") else f"FREESURFER_HOME={home} "
    return f"SUBJECTS_DIR=sd {more}{line}"


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface made anew with what belongs to its vertices, and a call that converts it."""
    one = lambda *of: of[int(rng.integers(len(of)))]  # noqa: E731
    some = lambda p: bool(rng.random() < p)  # noqa: E731
    surf, labels = where / "sd/s/surf", where / "sd/s/label"
    p, f = sphere(int(rng.integers(0, 3)))
    if some(0.2):
        p, f = cube(tuple(rng.integers(1, 4, 3)))
    elif some(0.15):
        p, f = sheet(int(rng.integers(3, 8)))
    n = len(p)
    at = p * rng.uniform(0.5, 60, 3 if some(0.5) else 1) + rng.normal(size=3) * 20
    if some(0.7):
        at = at + rng.normal(size=(n, 3)) * rng.uniform(0, 3)
    f = np.array([np.roll(q, rng.integers(3)) for q in f])
    if some(0.1):
        f = np.delete(f, rng.integers(len(f)), 0)
    hemi = one("lh", "lh", "rh")
    b = surface(at, f, 1.0) if some(0.85) else surface(at, f)
    if some(0.4):
        b = askew(b, float(rng.uniform(-3, 3)))
    if some(0.2):
        b = b.replace(struct.pack(">ii", 2, 0), struct.pack(">ii", 2, 1), 1)
    if some(0.15):
        b += struct.pack(">iqf", 19, 4, float(rng.uniform(1, 20000)))
    if some(0.3):
        b += b"".join(
            struct.pack(">iq", 3, 9) + b"a step %d\0" % k for k in range(int(rng.integers(1, 4)))
        )
    (surf / f"{hemi}.d").write_bytes(b)
    (surf / f"{hemi}.d2").write_bytes(surface(at + rng.normal(size=(n, 3)), f, 1.0))
    (surf / f"{hemi}.orig").write_bytes(b)
    for k, name in enumerate(("curv", "thickness", "own")):
        v = rng.normal(size=n) * 10.0 ** rng.integers(-3, 4)
        (surf / f"{hemi}.{name}").write_bytes(curvature(np.round(v, 3) if k else v, len(f)))
    count = int(rng.integers(2, 7))
    table = [(k, f"r{k}", *(int(c) for c in rng.integers(0, 256, 3)), 0) for k in range(count)]
    codes = np.array([r + 256 * g + 65536 * c for _, _, r, g, c, _ in table])
    (labels / f"{hemi}.q.annot").write_bytes(annotation(codes[rng.integers(0, count, n)], table if some(0.9) else None))  # fmt: skip
    (where / "q.txt").write_text("".join(f"r{rng.integers(0, count + 1)} {rng.normal():.4g}\n" for _ in range(4)))  # fmt: skip
    inside = np.flatnonzero(rng.random(n) < rng.uniform(0, 1))
    (labels / f"{hemi}.q.label").write_text(label([(int(v), *at[v], float(np.round(rng.normal(), 4))) for v in inside]))  # fmt: skip
    kept = np.flatnonzero(rng.random(n) < rng.uniform(0.6, 1))
    (surf / f"{hemi}.q.patch").write_bytes(patch(at + rng.normal(size=(n, 3)), kept, kept[rng.random(len(kept)) < 0.8]))  # fmt: skip
    m, i = int(rng.integers(1, 6)), 0
    arrays = [("POINTSET", at.astype("<f4"), {}), ("TRIANGLE", f.astype("<i4"), {})]
    for i in range(m):
        said = {"Name": f"{hemi}.g{i}"} if some(0.7) else {}
        arrays.append((one("SHAPE", "SHAPE", "TTEST", "ZSCORE"), rng.normal(size=n).astype("<f4"), {**said, "ShapeDataType": "A"}))  # fmt: skip
    (where / "g.gii").write_bytes(gii(arrays))
    d, out = f"sd/s/surf/{hemi}.d", one("out/", "out/", "out/", "", "no/")
    name = one(f"{hemi}.o", f"{hemi}.o.gii", "o.gii", f"{hemi}.o.asc", "o.vtk", "o.stl", "o.mgz", "o.nii.gz", "o.geo", "o.tri", "o")  # fmt: skip
    ways = ["--to-scanner", "--to-tkr", "--cras_add", "--cras_subtract", "--center", "--left-right-rev", "--delete-cmds", "--remove-vol-geom", "--vol-geom sd/s/mri/T1.mgz", f"-s {rng.uniform(0, 3):.3f}", f"--to-surf {d}2", "-t s", "-r"]  # fmt: skip
    ways = [w for w in ways if some(0.12)]
    what = one("surface", "surface", "overlay", "merged", "regions", "label", "normals", "places", "both", "between", "patch", "split", "finer", "at once", "edges")  # fmt: skip
    if what == "overlay":
        ways.append(f"-c {one('curv', f'{hemi}.thickness', f'sd/s/surf/{hemi}.own')}")
    elif what == "merged":
        ways.append("--mergegifti -c " + " ".join(one("curv", "thickness", "own", f"sd/s/surf/{hemi}.own") for _ in range(int(rng.integers(1, 5)))))  # fmt: skip
        name = one("o.gii", f"{hemi}.o.gii")
    elif what == "regions":
        ways.append("--annot q.annot" + one("", "", " --no-writect", " --ctab p.ctab", " --parcstats q.txt"))  # fmt: skip
        name = one(name, f"{hemi}.o.annot", "o.gii")
    elif what == "label":
        ways.append(f"--label sd/s/label/{hemi}.q.label {one('V1', 'Left-Putamen', 'mine')}" + one("", " --labelstats out/s.gii"))  # fmt: skip
        name = one("o.gii", f"{hemi}.o.annot")
    elif what in ("normals", "places"):
        ways.append({"normals": "-n", "places": "-a"}[what])
    elif what == "both":
        return " ".join([*ways, "--combinesurfs", d, one(d, f"{d}2"), out + name])
    elif what == "between":
        return f"--volume2 {d} {d}2 {one('nolabel', f'sd/s/label/{hemi}.q.label')} {out}{one(f'{hemi}.v', 'v.mgz')}"
    elif what == "patch":
        return " ".join(
            [*ways, "-p", *one([], [f"-o {d}2"]), f"sd/s/surf/{hemi}.q.patch", out + name]
        )
    elif what == "split":
        return " ".join([*ways, "--splitgifti --giftioutdir out g.gii", out + name])
    elif what == "finer":
        ways.append(f"--upsample {rng.integers(1, 4)} {rng.integers(0, 5)}")
    elif what == "at once":
        return f"{one('--area', '--angle')} {d} {out}m.mgh"
    elif what == "edges":
        return f"--max-edge-stat {d} {rng.integers(0, 3)} {out}m.mgh"
    return " ".join([*ways, d, out + name])


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "aborts": True, "memory": MEMORY})  # fmt: skip

#: On a recorded head: vertexvol's calls, sMRIPrep's, and whole surfaces in other formats and spaces.
WHOLE = [
    *(f"--volume s {h} out/{h}.volume" for h in ("lh", "rh")),
    *(f"sd/s/surf/{h}.{q} out/{h}.{q}.gii" for h in ("lh", "rh") for q in ("white", "pial", "sphere.reg", "inflated")),
    *(f"--to-scanner sd/s/surf/{h}.white out/{h}.white.surf.gii" for h in ("lh", "rh")),
    *(f"-c sd/s/surf/{h}.{q} sd/s/surf/{h}.white out/{h}.{q}.shape.gii" for h in ("lh", "rh") for q in ("thickness", "curv", "sulc")),
    "--annot aparc sd/s/surf/lh.white out/lh.aparc.gii", "--label sd/s/label/lh.cortex.label cortex sd/s/surf/lh.white out/lh.cortex.gii", "-t s sd/s/surf/lh.pial out/lh.tal", "--angle sd/s/surf/lh.white out/a.mgz", "--upsample 1 1 sd/s/surf/lh.white out/lh.fine", "--max-edge-stat sd/s/surf/lh.pial 2 out/e.mgz", "--combinesurfs sd/s/surf/lh.white sd/s/surf/rh.white out/both.gii", "-n sd/s/surf/lh.pial out/n.mgz",
]  # fmt: skip


def whole(head: str) -> Callable[[Path], None]:
    """Copies of a recorded head's surfaces and of what lies on them."""

    def take(where: Path) -> None:
        ws = workspace()
        assert ws is not None
        subjects = ws / freesurfer_recorded_calls.RUNS / head / "subjects"
        (subject,) = [p for p in subjects.iterdir() if p.name.startswith("sub-")]
        names = [f"surf/{h}.{q}" for h in ("lh", "rh") for q in ("white", "pial", "sphere.reg", "inflated", "thickness", "curv", "sulc")]  # fmt: skip
        names += ["label/lh.cortex.label", "label/rh.cortex.label", "label/lh.aparc.annot", "mri/orig.mgz", "mri/transforms/talairach.xfm"]  # fmt: skip
        for name in names:
            (where / "sd/s" / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(subject / name, where / "sd/s" / name)
        (where / "out").mkdir()

    return take


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "whole":
        head, count = case.payload[1]
        ways: Counter[str] = Counter()
        with folder(whole(head)) as at:
            wrong = compare_lines(PROGRAM, [_here(x) for x in WHOLE[:count]], at, ways, **LINES_OF.more)  # fmt: skip
        checks(f"{len(WHOLE[:count])} calls on whole surfaces", not wrong, detail="; ".join(wrong)[:2000])  # fmt: skip
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = freesurfer_recorded_calls.heads()
    what = "sMRIPrep's and vertexvol's calls on a recorded head's surfaces"
    few = tier == "smoke"
    whole_heads = [Case(f"whole-{h}", "whole", what, ("whole", (h, 3 if few else len(WHOLE)))) for h in (heads[:1] if few else heads)]  # fmt: skip
    return LINES_OF.cases(tier) + whole_heads


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_convert: the clean room",
        tool="larmorx freesurfer mris_convert (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mris_convert, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce` (a GIFTI file's data unpacked; its user, date and the time in its command lines aside)"),
            ("the default", "identical but for FS-01's byte 0 and the last bits of correctly rounded angles (`--angle`), or the spec's answer with the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_convert.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, format and failure), surfaces drawn with calls for them, and {len(WHOLE)} calls on each recorded head's own surfaces: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
