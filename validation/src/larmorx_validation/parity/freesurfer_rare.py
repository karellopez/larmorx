# SPDX-License-Identifier: Apache-2.0
"""Volumes of the rarer formats that ``mri_convert`` and its family read (the clean rooms of crate
larmorx-fs-volumes): AFNI datasets, GDF volumes and NRRD files, whole and damaged, against FreeSurfer
8.2.0's programs, which are run, never opened. Written from ``specs/freesurfer-io.md`` §107, §118 and §126.

Each line runs in a folder of small files made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`).
"""

from __future__ import annotations

import base64
import re
import zlib
from collections import Counter
from pathlib import Path
from typing import Any

import numpy as np

from larmorx_validation.parity import freesurfer_convert as convert
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-rare-formats"
SHAPE = (7, 6, 5)
#: The defects by which FreeSurfer answers from memory that is not the file's (or crashes on it).
MEMORY = ("FS-49", "FS-53", "FS-58", "FS-676", "FS-677", "FS-693", "FS-695", "FS-696", "FS-697", "FS-698",
          "FS-699", "FS-701", "FS-707", "FS-709", "FS-944", "FS-945", "FS-710", "FS-713", "FS-714", "FS-717", "FS-521", "FS-745", "FS-737", "FS-738")  # fmt: skip


def mask(text: str) -> str:
    return convert.mask(text)


def samples(rng: np.random.Generator, dtype: str, shape: tuple[int, ...]) -> np.ndarray:
    """Values of a type, its extremes among them."""
    t = np.dtype(dtype)
    if t.kind == "f":
        return (rng.normal(size=shape) * 100).astype(t)
    info = np.iinfo(t)
    low, high = max(info.min, -(10**6)), min(info.max, 10**6)
    v = rng.integers(low, high, shape, endpoint=True).astype(t)
    if rng.random() < 0.5:
        v = (np.abs(v.astype(np.int64)) % 100).astype(t)
    return v


# ---------------------------------------------------------------- AFNI


def afni(
    where: Path, stem: str, data: np.ndarray, *, order: str = "LSB_FIRST", **change: str
) -> None:
    """A dataset of ``data`` (columns, rows, slices, sub-bricks). ``change`` replaces an attribute's text
    (empty: left out)."""
    w, h, d, n = data.shape
    code = {"u1": 0, "i2": 1, "f4": 3}[data.dtype.str[1:]]
    lows = " ".join(f"{data[..., f].min():.4f} {data[..., f].max():.4f}" for f in range(n))

    def numbers(kind: str, name: str, values: str, count: int | None = None) -> str:
        count = len(values.split()) if count is None else count
        return f"\ntype  = {kind}-attribute\nname  = {name}\ncount = {count}\n {values}\n"

    def text(name: str, value: str) -> str:
        return f"\ntype  = string-attribute\nname  = {name}\ncount = {len(value) + 1}\n'{value}~\n"

    parts = {
        "DATASET_RANK": numbers("integer", "DATASET_RANK", f"3 {n} 0 0 0 0 0 0"), "DATASET_DIMENSIONS": numbers("integer", "DATASET_DIMENSIONS", f"{w} {h} {d} 0 0"), "TYPESTRING": text("TYPESTRING", "3DIM_HEAD_ANAT"),
        "SCENE_DATA": numbers("integer", "SCENE_DATA", "0 2 0 -999 -999"), "ORIENT_SPECIFIC": numbers("integer", "ORIENT_SPECIFIC", "0 3 4"), "ORIGIN": numbers("float", "ORIGIN", "-10.5 -12.25 -8"), "DELTA": numbers("float", "DELTA", "3 2.5 2"),
        "IDCODE_STRING": text("IDCODE_STRING", "XYZ_abcdefghijk"), "BYTEORDER_STRING": text("BYTEORDER_STRING", order), "BRICK_STATS": numbers("float", "BRICK_STATS", lows), "BRICK_TYPES": numbers("integer", "BRICK_TYPES", " ".join([str(code)] * n)),
        "BRICK_FLOAT_FACS": numbers("float", "BRICK_FLOAT_FACS", " ".join(["0"] * n)),
    }  # fmt: skip
    parts.update(change)
    (where / f"{stem}.HEAD").write_text("".join(parts.values()), encoding="latin-1")
    stored = data.astype(data.dtype.newbyteorder(">" if order == "MSB_FIRST" else "<"))
    (where / f"{stem}.BRIK").write_bytes(stored.tobytes(order="F"))


def attribute(kind: str, name: str, body: str, count: int | str) -> str:
    return f"\ntype  = {kind}-attribute\nname  = {name}\ncount = {count}\n{body}"


def fill_afni(where: Path) -> None:
    rng = np.random.default_rng(5)
    one, four = (*SHAPE, 1), (*SHAPE, 4)
    plain = {"u1": samples(rng, "u1", one), "i2": samples(rng, "<i2", one), "f4": samples(rng, "<f4", four)}  # fmt: skip
    for name, v in plain.items():
        afni(where, name, v)
        afni(where, f"{name}b", v, order="MSB_FIRST")
    v, many = plain["i2"], samples(rng, "<i2", four)
    scales = lambda text: {"BRICK_FLOAT_FACS": attribute("float", "BRICK_FLOAT_FACS", f" {text}\n", len(text.split()))}  # noqa: E731  # fmt: skip
    afni(where, "scaled", many, **scales("0.5 0.25 1 3"))
    afni(where, "mixed", many, **scales("0 0.25 1 3"))
    afni(where, "later", many, **scales("0.5 0 1 0"))
    afni(where, "few", many, **scales("0.5 0.25"))
    afni(where, "scaledf", plain["f4"], **scales("2 0.5 0 1"))
    afni(where, "scaledu", plain["u1"], order="MSB_FIRST", **scales("0.1"))
    integers = lambda name, text, n=None: {name: attribute("integer", name, f" {text}\n", n if n is not None else len(text.split()))}  # noqa: E731  # fmt: skip
    changes = {
        "orient": integers("ORIENT_SPECIFIC", "5 1 2"), "same": integers("ORIENT_SPECIFIC", "0 1 4"), "six": integers("ORIENT_SPECIFIC", "0 3 6"), "two": integers("ORIENT_SPECIFIC", "0 3"), "minus": {"DELTA": attribute("float", "DELTA", " -3 2.5 -2\n", 3)},
        "norank": {"DATASET_RANK": ""}, "rank1": integers("DATASET_RANK", "3"), "nodims": {"DATASET_DIMENSIONS": "", "DELTA": ""}, "noorder": {"BYTEORDER_STRING": ""}, "order": {"BYTEORDER_STRING": attribute("string", "BYTEORDER_STRING", "'NATIVE~\n", 7)},
        "longorder": {"BYTEORDER_STRING": attribute("string", "BYTEORDER_STRING", "'LSB_FIRST_LONG~\n", 15)}, "longtype": {"TYPESTRING": attribute("string", "TYPESTRING", "'3DIM_HEAD_ANAT_AND_MORE~\n", 24)}, "type2": integers("BRICK_TYPES", "2"), "type5": integers("BRICK_TYPES", "5"), "types": integers("BRICK_TYPES", "1 3"),
        "wrongtype": integers("BRICK_TYPES", "3"), "nostats": {"BRICK_STATS": ""}, "noscale": {"BRICK_FLOAT_FACS": ""}, "oddstats": {"BRICK_STATS": attribute("float", "BRICK_STATS", " 1\n", 1)}, "floatdims": {"DATASET_DIMENSIONS": attribute("float", "DATASET_DIMENSIONS", " 7 6 5\n", 3)},
        "intorigin": integers("ORIGIN", "1 2 3"), "origin2": {"ORIGIN": attribute("float", "ORIGIN", " 1 2\n", 2)}, "delta2": {"DELTA": attribute("float", "DELTA", " 1 2\n", 2)}, "stringrank": {"DATASET_RANK": attribute("string", "DATASET_RANK", "'abc~\n", 4)}, "intid": integers("IDCODE_STRING", "1 2"),
        "unknown": {"TYPESTRING": "\ntype  = odd-attribute\nname  = TYPESTRING\ncount = 2\n 1 2\n"}, "quote": {"TYPESTRING": attribute("string", "TYPESTRING", "3DIM~\n", 5)}, "unended": {"IDCODE_STRING": attribute("string", "IDCODE_STRING", "'abcdefg\n", 5)}, "past": integers("SCENE_DATA", "0 2 0 -999 -999", 9),
        "blank": {"ORIGIN": attribute("float", "ORIGIN", " 1 2\n\n 3\n", 3)}, "lines": {"ORIGIN": attribute("float", "ORIGIN", " 1\n 2\n 3\n", 3)}, "more": integers("DATASET_DIMENSIONS", "7 6 5 0 0 1", 3), "nocount": {"SCENE_DATA": "\ntype=integer-attribute\nname=SCENE_DATA\ncount=\n"}, "eof": {"BRICK_FLOAT_FACS": attribute("float", "BRICK_FLOAT_FACS", " 0", 1)},
        "eofstring": {"BRICK_FLOAT_FACS": attribute("float", "BRICK_FLOAT_FACS", " 0\n", 1) + attribute("string", "HISTORY_NOTE", "'abc", 50)}, "dims": integers("DATASET_DIMENSIONS", "7 6 4"), "nothing": integers("DATASET_DIMENSIONS", "7 0 5"), "large": {"ORIGIN": attribute("float", "ORIGIN", " 1e400 1e-60 5\n", 3)},
        "same2": {"SCENE_DATA": "\ncount = 3\n 1 2 3\n"}, "word": integers("SCENE_DATA", "0 x 2"), "below": integers("SCENE_DATA", "0 1 2", -2), "wide": integers("SCENE_DATA", "0 1 99999999999"),
    }  # fmt: skip
    for name, change in changes.items():
        afni(where, name, v, **change)
    afni(where, "short", v)
    b = (where / "short.BRIK").read_bytes()
    (where / "short.BRIK").write_bytes(b[:-3])
    afni(where, "nobrik", v)
    (where / "nobrik.BRIK").unlink()
    (where / "nohead.BRIK").write_bytes(b)
    (where / "low.brik").write_bytes(b)
    (where / "folder.HEAD").write_bytes((where / "i2.HEAD").read_bytes())
    (where / "folder.BRIK").mkdir()
    mgh.write(where / "m.mgz", mgh.mgh(v[..., 0], kind=mgh.SHORT))


AFNI = ("u1", "i2", "f4", "u1b", "i2b", "f4b", "scaled", "mixed", "later", "few", "scaledf", "scaledu", "orient", "same", "six", "two", "minus", "norank", "rank1", "nodims", "noorder", "order", "longorder", "longtype", "type2", "type5", "types", "wrongtype", "nostats", "noscale", "oddstats", "floatdims", "intorigin", "origin2", "delta2", "stringrank",
        "intid", "unknown", "quote", "unended", "past", "blank", "lines", "more", "nocount", "eof", "eofstring", "dims", "nothing", "large", "same2", "word", "below", "wide", "short", "nobrik", "nohead", "folder", "missing")  # fmt: skip
AFNI_LINES = [
    *(f"{{}} {a}.BRIK out.mgz" for a in AFNI), *(f"-ro -iis 1 {a}.BRIK out.mgz" for a in ("i2", "f4", "scaled", "dims")), "low.brik out.mgz", "f4.BRIK#2 out.mgz", "f4.BRIK#1:2 out.mgz", "f4.BRIK#9 out.mgz", "f4.BRIK#x out.mgz", "f4.BRIK#2:1 out.mgz", "-nth 2 f4.BRIK out.mgz", "-f 1 scaled.BRIK out.nii", "f4.BRIK@BRIK out.mgz",
    "-it brik f4.BRIK out.mgz", "m.mgz new.BRIK", "m.mgz i2.BRIK", "m.mgz out@brik", "-ot brik m.mgz out.BRIK", "m.mgz folder.BRIK", "-rl i2.BRIK m.mgz out.mgz", "--like i2.BRIK m.mgz out.mgz", "-c i2.BRIK out.mgz",
]  # fmt: skip


# ---------------------------------------------------------------- GDF


def fill_gdf(where: Path) -> None:
    rng = np.random.default_rng(6)
    for name, kind, words in (("s", ">i2", "short"), ("u", ">u1", "unsigned char"), ("f", ">f4", "float")):  # fmt: skip
        v = samples(rng, kind[1:], SHAPE).astype(kind)
        for z in range(SHAPE[2]):
            (where / f"{name}_{z + 1}.img").write_bytes(v[:, :, z].tobytes(order="F"))
        for z in range(3):
            (where / f"{name}p_{z + 1:03d}.img").write_bytes(b"12345678" + v[:, :, z].tobytes(order="F"))  # fmt: skip
        head = f"GDF FILE VERSION3\nSTART MAIN HEADER\nIMAGE_FILE_PATH {name}_*.img\nSIZE {SHAPE[0]} {SHAPE[1]}\nIP_RES 1.5 1.25\nSL_THICK 3\n"
        axes = "FS_X_RAS -1 0 0\nFS_Y_RAS 0 0.6 -0.8\nFS_Z_RAS 0 0.8 0.6\n"
        centre = "FS_C_RAS 4.5 -3 2.25\n"
        kind_line = f"DATA_TYPE {words}\n"
        full = head + axes + centre + kind_line
        crop = "MIN_CROP 1 2 1\nMAX_CROP 4.9 3 3\n"
        texts = {
            name: full + "ORIENTATION coronal\nUNITS mm\nEND MAIN HEADER\n", f"{name}bare": head, f"{name}nocentre": head + axes + kind_line, f"{name}cm": full + "UNITS cm\nORIENTATION axial\n", f"{name}m": full + "UNITS M\n", f"{name}inch": full + "UNITS inch\n",
            f"{name}crop": full + crop, f"{name}cropbig": full + "MIN_CROP 1 2 nan\nMAX_CROP 4.9 3 1e20\n", f"{name}three": full.replace("_*", "p_*") + "FILE_OFFSET 8\n", f"{name}minus": full.replace("_*", "p_*") + "FILE_OFFSET -8\n",
        }  # fmt: skip
        for orientation in ("sagittal", "Axial", "horizontal", "an oblique cor", "SAG", "odd"):
            stem = orientation.split()[-1].lower()
            texts[f"{name}{stem}"] = (
                head
                + kind_line
                + f"ORIENTATION {orientation}\n"
                + (centre if stem == "sag" else "")
            )
        for field in ("IMAGE_FILE_PATH", "SIZE", "IP_RES", "SL_THICK"):
            texts[f"{name}no{field[:2].lower()}{field[-1].lower()}"] = re.sub(f"(?m)^{field} .*\n", "", full)  # fmt: skip
        texts[f"{name}empty"] = re.sub("(?m)^IP_RES .*$", "IP_RES", full)
        texts[f"{name}star"] = full.replace("*", "1")
        texts[f"{name}none"] = full.replace("_*", "q_*")
        texts[f"{name}cut"] = full.replace(f"SIZE {SHAPE[0]}", f"SIZE {SHAPE[0] * 9}")
        texts[f"{name}type"] = full.replace(kind_line, "DATA_TYPE double\n")
        for stem, text in texts.items():
            (where / f"{stem}.gdf").write_text(text)
    for name, v, kind in (("m", samples(rng, "i2", SHAPE), mgh.SHORT), ("mf", samples(rng, "f4", SHAPE), mgh.FLOAT), ("mu", samples(rng, "u1", SHAPE), mgh.UCHAR), ("mi", samples(rng, "i4", SHAPE), mgh.INT), ("two", samples(rng, "i2", (*SHAPE, 2)), mgh.SHORT)):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(v, kind=kind))


def gdf_lines() -> list[str]:
    ends = ("", "bare", "nocentre", "cm", "m", "inch", "crop", "cropbig", "three", "minus", "sagittal", "axial", "horizontal", "cor", "sag", "odd", "noimh", "nosie", "noips", "noslk", "empty", "star", "none", "cut", "type")  # fmt: skip
    return [
        *(f"{o} {k}{e}.gdf out.mgz" for k in "suf" for e in ends for o in ("", "-cg")), "-ro -iis 1 s.gdf out.mgz", "s.gdf#0 out.mgz", "-it gdf s.gdf out.nii", "missing.gdf out.mgz", *(f"-gis out {m}.mgz out.gdf" for m in ("m", "mf", "mu", "mi", "two")), "m.mgz out.gdf", "-gis no/x m.mgz out.gdf",
        "-gis out m.mgz no/out.gdf", "-gis out -ot gdf m.mgz out.txt", "-gis '' m.mgz out.gdf",
    ]  # fmt: skip


# ---------------------------------------------------------------- NRRD


def nrrd(where: Path, name: str, data: np.ndarray, *, fields: str = "", geometry: bool = True, space: str = "left-posterior-superior", endian: str = "little") -> None:  # fmt: skip
    words = {"i1": "signed char", "u1": "unsigned char", "i2": "short", "u2": "unsigned short", "i4": "int", "u4": "unsigned int", "i8": "long long int", "u8": "unsigned long long int", "f4": "float", "f8": "double"}  # fmt: skip
    kind = words[data.dtype.str[1:]]
    text = f"NRRD0004\ntype: {kind}\ndimension: {data.ndim}\n"
    where_ = "(1.5,0,0) (0,1.2,0.5) (0,-0.5,2)" + " none" * (data.ndim - 3)
    if geometry:
        text += f"space: {space}\n"
    text += "sizes: " + " ".join(map(str, data.shape)) + "\n"
    if geometry:
        text += f"space directions: {where_}\nspace origin: (10.5,-20,30.25)\n"
    text += f"endian: {endian}\nencoding: raw\n{fields}"
    order = "<" if endian == "little" else ">"
    b = data.astype(data.dtype.newbyteorder(order)).tobytes(order="F")
    (where / f"{name}.nrrd").write_bytes(text.encode() + b"\n" + b)


def fill_nrrd(where: Path) -> None:
    rng = np.random.default_rng(7)
    for kind in ("i1", "u1", "i2", "u2", "i4", "u4", "i8", "u8", "f4", "f8"):
        nrrd(where, kind, samples(rng, kind, SHAPE), endian="big" if kind == "i2" else "little")
    v = samples(rng, "<i2", SHAPE)
    nrrd(where, "four", samples(rng, "<f4", (*SHAPE, 3)))
    nrrd(where, "keys", v, fields="# a comment\nkey:=value\nother key:=a:b\ncontent: something\n")
    for name, space in (("ras", "right-anterior-superior"), ("las", "LAS"), ("scanner", "scanner-xyz"), ("rasshort", "RAS")):  # fmt: skip
        nrrd(where, name, v, space=space)
    nrrd(where, "bare", v, geometry=False)
    nrrd(where, "noorigin", v, geometry=False, fields="space: RAS\nspace directions: (1,0,0) (0,2,0) (0,0,3)\n")  # fmt: skip
    nrrd(where, "nodirection", v, geometry=False, fields="space: LPS\nspace origin: (1,2,3)\n")
    nrrd(where, "zero", v, geometry=False, fields="space: LPS\nspace origin: (1,2,3)\nspace directions: (1,0,0) (0,0,0) (0,0,3)\n")  # fmt: skip
    nrrd(where, "time", v, geometry=False, fields="space: RAST\n")
    nrrd(where, "flat", v[:, :, 0], geometry=False, fields="content: a slice\n")
    nrrd(where, "large", np.array([[[2**63 + 5, 3]]], np.uint64))
    b = (where / "i2.nrrd").read_bytes()
    (where / "cut.nrrd").write_bytes(b[:-9])
    (where / "wrong.nrrd").write_bytes(b.replace(b"NRRD0004", b"NRRD0009"))
    (where / "bad.nrrd").write_bytes(b.replace(b"encoding: raw", b"encoding: gzip"))
    (where / "odd.nrrd").write_bytes(b.replace(b"sizes:", b"seizes:"))
    (where / "named").write_bytes(b)
    (where / "text.nhdr").write_bytes(b[: b.index(b"\n\n")] + b"\ndata file: raw.bin\n")
    (where / "raw.bin").write_bytes(b[b.index(b"\n\n") + 2 :])
    (where / "nofile.nhdr").write_bytes(b[: b.index(b"\n\n")] + b"\ndata file: none.bin\n")
    (where / "folder.nrrd").mkdir()
    mgh.write(where / "m.mgz", mgh.mgh(v, kind=mgh.SHORT))


NRRD = ("i1", "u1", "i2", "u2", "i4", "u4", "i8", "u8", "f4", "f8", "four", "keys", "ras", "las", "scanner", "rasshort", "bare", "noorigin", "nodirection", "zero", "time", "flat", "large", "cut", "wrong", "bad", "odd", "folder", "missing")  # fmt: skip
NRRD_LINES = [
    *(f"{n}.nrrd out.mgz" for n in NRRD), "named out.mgz", "text.nhdr out.mgz", "nofile.nhdr out.mgz", "text.nhdr@nrrd out.mgz", "four.nrrd#1 out.mgz", "-ro -iis 1 i2.nrrd out.mgz", "-it nrrd i2.nrrd out.mgz", "-c f4.nrrd out.mgz", "-rl ras.nrrd m.mgz out.mgz", "m.mgz out.nrrd", "m.mgz i2.nrrd", "m.mgz folder.nrrd", "-ot nrrd m.mgz out.x",
]  # fmt: skip


# ---------------------------------------------------------------- GIFTI


def gii(where: Path, name: str, arrays: list[tuple[str, np.ndarray, str]], **more: Any) -> None:
    """A file of data arrays: each its intent, values and encoding. ``more``: ``version`` (none: left out),
    ``labels`` (key, name, colours or none), ``meta`` of the first array, ``order``."""
    codes = {"u1": "UINT8", "i4": "INT32", "f4": "FLOAT32", "i2": "INT16", "f8": "FLOAT64"}
    version = more.get("version", "1.0")
    text = '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">\n<GIFTI'
    text += (
        f' Version="{version}"' if version else ""
    ) + f' NumberOfDataArrays="{more.get("count", len(arrays))}">\n<MetaData/>\n'
    text += "<LabelTable>\n"
    for key, label, colour in more.get("labels", []):
        shade = " ".join(f'{c}="{v}"' for c, v in zip(("Red", "Green", "Blue", "Alpha"), colour or (), strict=False))  # fmt: skip
        text += f'<Label Key="{key}" {shade}><![CDATA[{label}]]></Label>\n'
    text += "</LabelTable>\n"
    for k, (intent, v, encoding) in enumerate(arrays):
        dims = " ".join(f'Dim{i}="{n}"' for i, n in enumerate(v.shape))
        row = more.get("order", "RowMajorOrder")
        b = v.astype(v.dtype.newbyteorder("<")).tobytes(order="C" if row == "RowMajorOrder" else "F")  # fmt: skip
        data = {"ASCII": lambda v=v: " ".join(f"{x:g}" for x in v.reshape(-1)), "Base64Binary": lambda b=b: base64.b64encode(b).decode(), "GZipBase64Binary": lambda b=b: base64.b64encode(zlib.compress(b)).decode()}[encoding]()  # fmt: skip
        text += f'<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{codes[v.dtype.str[1:]]}" ArrayIndexingOrder="{row}" Dimensionality="{v.ndim}" {dims} Encoding="{encoding}" Endian="LittleEndian" ExternalFileName="" ExternalFileOffset="">\n'
        meta = more.get("meta", {}) if k == 0 else {}
        text += "<MetaData>" + "".join(f"<MD><Name><![CDATA[{a}]]></Name><Value><![CDATA[{c}]]></Value></MD>" for a, c in meta.items()) + "</MetaData>\n"  # fmt: skip
        text += f"<Data>{data}</Data>\n</DataArray>\n"
    (where / f"{name}.gii").write_text(text + "</GIFTI>\n")


def fill_gifti(where: Path) -> None:
    rng = np.random.default_rng(9)
    n = 40
    f, g = samples(rng, "f4", (n,)), samples(rng, "f4", (n,))
    keys = rng.integers(-1, 4, n).astype("<i4")
    ascii_, plain, packed = "ASCII", "Base64Binary", "GZipBase64Binary"
    colours = [(0, "nothing", (0, 0, 0, 0)), (1, "one", (1, 0.5, 0.25, 1)), (3, "three", (0.1, 0.999, 1.5, 0.5))]  # fmt: skip
    gii(where, "shape", [("SHAPE", f, packed)])
    gii(where, "shapes", [("SHAPE", f, packed), ("SHAPE", g, plain), ("SHAPE", f + g, ascii_)])
    gii(
        where,
        "series",
        [("TIME_SERIES", f, packed), ("TIME_SERIES", g, packed)],
        meta={"TimeStep": "2.5"},
    )
    gii(where, "step", [("NONE", f, packed)], meta={"TimeStep": "x"})
    gii(where, "normal", [("NORMAL", f.astype("f8"), plain)])
    gii(where, "bytes", [("NONE", samples(rng, "u1", (n,)), plain)])
    gii(where, "label", [("LABEL", keys, packed)], labels=colours)
    gii(where, "nolabels", [("LABEL", keys, packed)])
    gii(where, "bare", [("LABEL", keys, packed)], labels=[(k, m, None) for k, m, _ in colours])
    gii(where, "twice", [("LABEL", keys, packed)], labels=[*colours, (1, "again", (0, 0, 0, 1)), (2, "one", (0, 0, 1, 1))])  # fmt: skip
    gii(where, "minus", [("LABEL", keys, packed)], labels=[*colours, (-1, "below", (0, 0, 0, 1))])
    gii(where, "mixed", [("SHAPE", f, packed), ("TIME_SERIES", g, packed)])
    gii(where, "surface", [("POINTSET", samples(rng, "f4", (n, 3)), packed), ("TRIANGLE", rng.integers(0, n, (70, 3)).astype("<i4"), packed)])  # fmt: skip
    gii(where, "ttest", [("TTEST", f, packed)])
    gii(where, "two", [("NONE", samples(rng, "f4", (n, 2)), packed)])
    gii(where, "one", [("NONE", f[:, None], packed)])
    gii(where, "column", [("NONE", samples(rng, "f4", (1, n)), packed)], order="ColumnMajorOrder")
    gii(where, "sizes", [("NONE", f, packed), ("NONE", g[:20], packed)])
    gii(where, "v1", [("SHAPE", f, packed)], version="1")
    gii(where, "v2", [("SHAPE", f, packed)], version="2.0")
    gii(where, "nov", [("SHAPE", f, packed)], version=None)
    gii(where, "count", [("SHAPE", f, packed)], count=2)
    gii(where, "none", [])
    b = (where / "shape.gii").read_bytes()
    (where / "cut.gii").write_bytes(b[:-60])
    (where / "text.gii").write_bytes(b"hello\n")
    (where / "empty.gii").write_bytes(b"")
    (where / "folder.gii").mkdir()
    for name, data, kind in (("m", f.reshape(-1, 1, 1), mgh.FLOAT), ("many", samples(rng, "f4", (n, 1, 1, 3)), mgh.FLOAT), ("box", samples(rng, "i2", SHAPE), mgh.SHORT)):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(data, kind=kind))


GIFTI = ("shape", "shapes", "series", "step", "normal", "bytes", "label", "nolabels", "bare", "twice", "minus", "mixed", "surface", "ttest", "two", "one", "column", "sizes", "v1", "v2", "nov", "count", "none", "cut", "text", "empty", "folder", "missing")  # fmt: skip
GIFTI_LINES = [
    *(f"{g}.gii out.mgz" for g in GIFTI), "shapes.gii#1 out.mgz", "shapes.gii#1:2 out.mgz", "shapes.gii#3 out.mgz", "-ro -iis 1 series.gii out.mgz", "series.gii out.gii", "shape.gii out.nii", "-it gii shape.gii out.mgz", "label.gii out.gii", "m.mgz out.gii", "many.mgz out.gii", "box.mgz out.gii", "-ot gii m.mgz out.x", "m.mgz no/out.gii", "m.mgz folder.gii", "-f 1 many.mgz out.gii",
]  # fmt: skip


# ---------------------------------------------------------------- MINC


def minc(where: Path, name: str, data: np.ndarray, **more: Any) -> None:
    """A netCDF file of an image (columns, rows, slices, times). ``more``: ``order`` of the file's dimensions,
    ``steps``, ``starts``, ``cosines``, ``range``, ``real`` (the image's), ``leave`` (variables left out)."""
    from scipy.io import netcdf_file

    kind = data.dtype.str[1:]
    stored = {"u1": "b", "i1": "b", "u2": "h", "i2": "h", "i4": "i", "u4": "i", "f4": "f", "f8": "d"}[kind]  # fmt: skip
    own = ["xspace", "yspace", "zspace", "time"][: data.ndim]
    order = more.get("order") or own[::-1]
    steps = more.get("steps", (1.5, 1.25, 2.0, 3.0))
    with netcdf_file(where / f"{name}.mnc", "w", version=1) as f:
        for d in order:
            f.createDimension(d, data.shape[own.index(d)])
        for k, d in enumerate(own):
            if d in more.get("leave", ()):
                continue
            v = f.createVariable(d, "i", ())
            v.varid, v.vartype, v.spacing = b"MINC standard variable", b"dimension____", more.get("spacing", b"regular__")  # fmt: skip
            v.step, v.start = float(steps[k]), float(more.get("starts", (-4.0, 3.5, -6.25, 0.0))[k])
            if d != "time" and more.get("cosines"):
                v.direction_cosines = np.array(more["cosines"][k], float)
        low, high = more.get("real", (0.0, 100.0))
        for var, value in (("image-max", high), ("image-min", low)):
            if var not in more.get("leave", ()):
                f.createVariable(var, "d", ())[...] = value
        if "image" in more.get("leave", ()):
            return
        image = f.createVariable("image", stored, tuple(order))
        image.signtype = b"signed__" if data.dtype.kind in "if" else b"unsigned"
        if data.dtype.kind in "iu":
            info = np.iinfo(data.dtype)
            image.valid_range = np.array(more.get("range", (info.min, info.max)), float)
        image.complete = b"true_"
        turned = np.transpose(data, [own.index(d) for d in order])
        image[:] = turned.astype(turned.dtype.str.replace("u", "i") if kind != "u1" else "i1", copy=False)  # fmt: skip


def fill_minc(where: Path) -> None:
    rng = np.random.default_rng(10)
    for kind in ("u1", "i1", "u2", "i2", "i4", "u4", "f4", "f8"):
        minc(where, kind, samples(rng, kind, SHAPE))
    small = (np.abs(samples(rng, "i2", SHAPE)) % 100).astype("i2")
    minc(where, "small", small.astype("i1"))
    minc(where, "smallu", small.astype("u2"))
    v = samples(rng, "i2", SHAPE)
    minc(where, "times", samples(rng, "i2", (*SHAPE, 3)))
    minc(where, "first", v, order=["xspace", "zspace", "yspace"])
    minc(where, "minus", v, steps=(-1.5, 1.25, -2.0))
    minc(where, "turned", v, cosines=((0.8, 0.6, 0), (-0.6, 0.8, 0), (0, 0, 1)))
    minc(where, "long", v, cosines=((2, 0, 0), (0, 1, 0), (0, 0, 1)))
    minc(where, "zero", v, cosines=((0, 0, 0), (0, 1, 0), (0, 0, 1)))
    minc(where, "range", v, range=(-100, 500), real=(-3.5, 12.25))
    minc(where, "irregular", v, spacing=b"irregular")
    minc(where, "noaxes", v, leave=("xspace", "yspace", "zspace"))
    minc(where, "nomax", v, leave=("image-max", "image-min"))
    minc(where, "noimage", v, leave=("image",))
    minc(where, "flat", v[:, :, 0])
    b = (where / "i2.mnc").read_bytes()
    (where / "cut.mnc").write_bytes(b[:-50])
    (where / "text.mnc").write_bytes(b"hello\n")
    (where / "named").write_bytes(b)
    (where / "folder.mnc").mkdir()
    turned = {"axes": ((0.8, 0.6, 0.0), (-0.6, 0.8, 0.0), (0.0, 0.0, 1.0)), "voxel": (1.5, 2.0, 0.75), "centre": (3, -4.5, 7)}  # fmt: skip
    holes = samples(rng, "f4", SHAPE)
    holes[2, 3, 1], first = np.nan, holes.copy()
    first[0, 0, 0] = np.nan
    for name, data, kind in (("mu", samples(rng, "u1", SHAPE), mgh.UCHAR), ("ms", v, mgh.SHORT), ("mi", samples(rng, "i4", SHAPE), mgh.INT), ("mf", samples(rng, "f4", SHAPE), mgh.FLOAT), ("mh", holes, mgh.FLOAT), ("mn", first, mgh.FLOAT),
                             ("big", samples(rng, "i4", SHAPE) + 2**25, mgh.INT), ("large", samples(rng, "i4", SHAPE).clip(0) + (2**31 - 2 - 10**6), mgh.INT), ("many", samples(rng, "i2", (*SHAPE, 3)), mgh.SHORT), ("even", v[:6, :, :4], mgh.SHORT)):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(data, kind=kind, **turned))


MINC = ("u1", "i1", "u2", "i2", "i4", "u4", "f4", "f8", "small", "smallu", "times", "first", "minus", "turned", "long", "zero", "range", "irregular", "noaxes", "nomax", "noimage", "flat", "cut", "text", "folder", "missing")  # fmt: skip
MINC_LINES = [
    *(f"{m}.mnc out.mgz" for m in MINC), "named out.mgz", "times.mnc#1 out.mgz", "-ro -iis 1 i4.mnc out.mgz", "-it minc i2.mnc out.mgz", "-c f4.mnc out.mgz", "i2.mnc out.mnc", "turned.mnc out.mnc",
    *(f"{m}.mgz out.mnc" for m in ("mu", "ms", "mi", "mf", "mh", "mn", "big", "large", "many", "even")), "-ot minc ms.mgz out.x", "ms.mgz no/out.mnc", "ms.mgz folder.mnc", "ms.mgz i2.mnc",
]  # fmt: skip


# ---------------------------------------------------------------- GE regions of interest


def fill_roi(where: Path) -> None:
    import struct

    rng = np.random.default_rng(11)
    w, h, d = SHAPE
    v = samples(rng, "i2", SHAPE)

    def roi(name: str, z: int, offset: int = 16, size: tuple[int, int] = (w, h)) -> None:
        head = b"IMGF" + struct.pack(">3i", offset, *size)
        b = head + bytes(max(offset - 16, 0)) + v[:, :, z % d].astype(">i2").tobytes(order="F")
        (where / name).write_bytes(b)

    for z in range(d):
        roi(f"I.{z:03d}", z)
        roi(f"a{z:03d}4.roi", z, offset=40)
        if z != 2:
            roi(f"gap{z:03d}", z)
        roi(f"back{z:03d}", z, offset=-5)
        roi(f"wide{z:03d}", z, size=(w * 3, h))
        roi(f"tail{z:03d}", z)
    (where / "tail001").write_bytes(b"IMGF\0")
    (where / "low000").write_bytes(b"IMGF\0\0")
    roi("one", 0)
    roi("x999", 0)
    (where / "fold000").mkdir()
    mgh.write(where / "like.mgz", mgh.mgh(v, kind=mgh.SHORT))
    mgh.write(where / "deep.mgz", mgh.mgh(np.zeros((3, 3, 9), "i2"), kind=mgh.SHORT))


ROI_LINES = [
    *(f"--roi -it ge -il like.mgz {f} out.mgz" for f in ("I.000", "I.003", "a0004.roi", "gap000", "back000", "wide000", "tail000", "low000", "one", "x999", "fold000", "missing000")), "--roi -it ge I.000 out.mgz", "--roi -it ge -ikc 3 I.000 out.mgz", "--roi -it ge -il deep.mgz I.000 out.nii",
    "--roi -it ge -ikc 0 I.000 out.mgz", "--roi -it ge -ikc -2 I.000 out.mgz", "--roi like.mgz out.mgz", "--roi -it ge -il missing.mgz I.000 out.mgz", "--roi -it ge -il like.mgz -c I.000 out.mgz",
]  # fmt: skip


FORMATS = {
    "roi": ("GE region-of-interest files", fill_roi, ROI_LINES, []),
    "minc": ("MINC 1 files", fill_minc, MINC_LINES, ["i2.mnc", "u2.mnc", "times.mnc", "minus.mnc", "text.mnc"]),
    "gifti": ("GIFTI files as volumes", fill_gifti, GIFTI_LINES, ["shapes.gii", "label.gii", "series.gii", "v2.gii"]),
    "afni": ("AFNI datasets", fill_afni, [line.replace("{} ", "") for line in AFNI_LINES], [f"{a}.BRIK" for a in ("i2", "f4b", "scaled", "dims", "nobrik")]),
    "gdf": ("GDF volumes", fill_gdf, gdf_lines(), ["s.gdf", "ubare.gdf", "ssagittal.gdf", "faxial.gdf", "ucor.gdf", "fnone.gdf"]),
    "nrrd": ("NRRD files", fill_nrrd, NRRD_LINES, ["i2.nrrd", "u2.nrrd", "four.nrrd", "bare.nrrd", "named"]),
}  # fmt: skip


def lines(name: str) -> list[tuple[str, str]]:
    """The lines of a format, with their program: ``mri_convert`` on every file, ``mri_info`` on some."""
    _, _, of, some = FORMATS[name]
    one = "OMP_NUM_THREADS=1"
    return [(convert.PROGRAM, f"{one} {line}") for line in of] + [
        ("mri_info", f"{one} {o} {f}") for f in some for o in ("", "--stats", "--dim --cras --type")
    ]


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    how: Counter[str] = Counter()
    wrong = []
    with folder(FORMATS[case.payload][1]) as at:
        for program, line in (of := lines(case.payload)):
            wrong += compare_lines(program, [line], at, how, mask=mask, memory=MEMORY)
    checks(f"{len(of)} lines", not wrong, metric="count", value=len(wrong), threshold=0,
           detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    detail = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported",
           detail=detail)  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return [Case(name, "format", what, name) for name, (what, *_) in FORMATS.items()]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's rarer volume formats: the clean rooms",
        tool="larmorx freesurfer mri_convert and mri_info (the clean rooms, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case",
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
        notes="The readers were written from `specs/freesurfer-io.md` and runs of FreeSurfer's programs.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(lines(n)) for n in FORMATS)} lines on small files of {len(FORMATS)} formats, whole and damaged: exit status, both streams and every file written.",
        ],
    )
