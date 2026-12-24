# SPDX-License-Identifier: Apache-2.0
"""The command lines of the Workbench suites that read a volume's values (``-volume-to-surface-mapping``,
``-surface-apply-warpfield``), and the small files they run on (``workbench.py``). Open to clean-room
implementers: it holds nothing of Workbench's."""

from __future__ import annotations

import gzip
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity.workbench import Command
from larmorx_validation.parity.workbench_files import array, ball, gifti, nifti, surface, write
from larmorx_validation.parity.workbench_lines import PALETTES, SURFACES, VOLUMES

#: NIfTI's codes: numpy's type of each number and how many a voxel has.
KINDS = {"uint8": (2, "u1", 1), "int16": (4, "i2", 1), "int32": (8, "i4", 1), "float32": (16, "f4", 1), "complex64": (32, "f4", 2), "float64": (64, "f8", 1), "rgb24": (128, "u1", 3), "int8": (256, "i1", 1),
         "uint16": (512, "u2", 1), "uint32": (768, "u4", 1), "int64": (1024, "i8", 1), "uint64": (1280, "u8", 1), "float128": (1536, "g", 1), "complex128": (1792, "f8", 2), "complex256": (2048, "g", 2)}  # fmt: skip
#: The grid of the small volumes: 2 mm, the origin in the middle.
FORM = np.array([[2.0, 0, 0, -15], [0, 2, 0, -14], [0, 0, 2, -13], [0, 0, 0, 1]])
SHAPE = (16, 15, 14)
WHOLE = {"uint8": (0, 255), "int8": (-128, 127), "int16": (-3000, 3000), "uint16": (0, 65535)}


def caret(text: str | bytes, code: int = 30) -> bytes:
    """An extension with this text."""
    body = (text.encode() if isinstance(text, str) else text) + b"\0"
    size = -(-(len(body) + 8) // 16) * 16
    return struct.pack("<2i", size, code) + body.ljust(size - 8, b"\0")


def described(*maps: str, first: str = "", last: str = "") -> bytes:
    """Caret's extension with these contents of its ``VolumeInformation`` elements."""
    inside = "".join(
        f'<VolumeInformation Index="{i}">{m}</VolumeInformation>' for i, m in enumerate(maps)
    )
    return caret(
        f'<?xml version="1.0" encoding="UTF-8"?>\n<CaretExtension><Date><![CDATA[2026-01-01T00:00:00]]></Date>{first}{inside}{last}</CaretExtension>\n'
    )


def volume(values: np.ndarray, kind: str = "float32", *, form: np.ndarray = FORM, slope: tuple[float, float] = (1, 0), big: bool = False, version: int = 1,
           extension: bytes = b"", cut: int = 0, zipped: bool = False, **more) -> bytes:  # fmt: skip
    """A volume with its values, one for each voxel (or each of a voxel's numbers, the last axis)."""
    code, of, parts = KINDS[kind]
    v = np.asarray(values)
    shape = v.shape if parts == 1 else v.shape[:-1]
    numbers = v if parts == 1 else np.moveaxis(v, -1, 0)
    stored = numbers.astype(of)
    bits = stored.itemsize * 8 * parts
    sizes = np.sqrt((np.asarray(form)[:3, :3] ** 2).sum(0)).tolist()
    given = {"sform": form, "sizes": sizes, "datatype": code, "bitpix": bits} | more
    head = bytearray(nifti(shape, version=version, big=big, extension=extension, data=False, **given))  # fmt: skip
    at, how = (112, "2f") if version == 1 else (176, "2d")
    head[at : at + struct.calcsize(how)] = struct.pack((">" if big else "<") + how, *slope)
    data = stored.astype(stored.dtype.newbyteorder(">")) if big and of != "g" else stored
    raw = data.tobytes(order="F")
    if big and of == "g":
        raw = np.frombuffer(raw, "u1").reshape(-1, 16)[:, ::-1].tobytes()
    out = bytes(head) + raw[: len(raw) - cut]
    return gzip.compress(out, 6, mtime=0) if zipped else out


def _values(shape: tuple[int, ...], seed: int = 3) -> np.ndarray:
    """Smooth values with some noise, of both signs."""
    rng = np.random.default_rng(seed)
    grid = np.meshgrid(*[np.arange(float(n)) for n in shape], indexing="ij")
    return sum(np.sin(g * f + 0.3) * 40 for g, f in zip(grid, (0.5, 0.7, 0.4, 1.3, 2.1), strict=False)) + rng.normal(size=shape) * 5  # fmt: skip


def _region(shape: tuple[int, int, int] = SHAPE, form: np.ndarray = FORM) -> np.ndarray:
    """Where a voxel's middle is between 7 and 13 mm from the origin."""
    at = np.stack(np.meshgrid(*map(np.arange, shape), indexing="ij"), -1) @ form[:3, :3].T
    away = np.sqrt(((at + form[:3, 3]) ** 2).sum(-1))
    return (away > 7) & (away < 13)


_SHEARED = FORM.copy()
_SHEARED[0, 1] = 0.4
_TURN = np.linalg.qr(np.random.default_rng(8).normal(size=(3, 3)))[0]
_TILTED = np.eye(4)
_TILTED[:3, :3] = _TURN * [2.1, 1.9, 2.4]
_TILTED[:3, 3] = -_TILTED[:3, :3] @ [7.5, 7, 6.5]
_SIDE = np.array([[0, 0, 2.0, -13], [0, -2.0, 0, 14], [2.0, 0, 0, -15], [0, 0, 0, 1]])
_FRONT = np.array([[-2.0, 0, 0, 15], [0, 0, 2.0, -13], [0, -2.0, 0, 14], [0, 0, 0, 1]])
_NEAR = FORM * [1.0005, 1, 1, 1]
_FAR = FORM * [1.002, 1, 1, 1]
_LABELS = "<LabelTable>{}</LabelTable><VolumeType>Label</VolumeType>"
_TABLE = '<Label Key="0" Red="1" Green="1" Blue="1" Alpha="0">{}</Label><Label Key="7" Red="1" Green="0" Blue="0" Alpha="1">{}</Label>'
_HIERARCHY = (
    "<MetaData><MD><Name>CaretHierarchy</Name><Value><![CDATA[{}]]></Value></MD></MetaData>"
)


def _named(*names: str) -> bytes:
    return described(*[f"<GuiLabel><![CDATA[{n}]]></GuiLabel>" for n in names])


#: What Caret's extension may hold, and may not.
EXTENSIONS: dict[str, bytes] = {
    "names": _named("first", "second one", "3"), "same": _named("x", "x", ""), "fewer": _named("only"), "more": _named("a", "b", "c", "d", "e"), "last-first": caret('<CaretExtension><VolumeInformation Index="2"><GuiLabel>third</GuiLabel></VolumeInformation><VolumeInformation Index="0"><GuiLabel>zeroth</GuiLabel></VolumeInformation></CaretExtension>'),
    "metadata": described("<GuiLabel>m</GuiLabel><MetaData><MD><Name>a</Name><Value>b</Value></MD></MetaData>", first="<MetaData><MD><Name>Provenance</Name><Value>made by hand</Value></MD><MD><Name>x</Name><Value>y</Value></MD></MetaData><Comment>c</Comment>"),
    "types": described(*[f"<VolumeType>{t}</VolumeType><GuiLabel>{t}</GuiLabel>" for t in ("Functional", "RGB", "Segmentation")]), "links": described("<StudyMetaDataLinkSet><StudyMetaDataLink>x<y/></StudyMetaDataLink></StudyMetaDataLinkSet><GuiLabel>after</GuiLabel><Comment>q</Comment>"),
    "palette": described(PALETTES["full"] + "<GuiLabel>p</GuiLabel>", PALETTES["invert"] + "<GuiLabel>q</GuiLabel>"), "palette-bad": described("<GuiLabel>p</GuiLabel>", PALETTES["short"] + "<GuiLabel>q</GuiLabel>", "<GuiLabel>r</GuiLabel>"), "palette-new": described(PALETTES["version"] + "<GuiLabel>q</GuiLabel>"),
    "labels": described(_LABELS.format(_TABLE.format("???", "V1"))), "labels-moved": described(_LABELS.format(_TABLE.format("V2", "???"))), "labels-none": described(_LABELS.format(_TABLE.format("V2", "V1"))), "labels-each": described(*[_LABELS.format(_TABLE.format(a, b)) for a, b in (("???", "x"), ("y", "???"), ("z", "w"))]), "labels-unknown": described(_LABELS.format(_TABLE.format("Unknown", "???"))),
    "labels-dense": described(_LABELS.format("".join(f'<Label Key="{k}">L{k}</Label>' for k in (-3, -1, 0, 1, 2)))), "labels-later": described("<VolumeType>Anatomy</VolumeType>", _LABELS.format(_TABLE.format("V2", "???"))), "labels-bare": described("<VolumeType>Label</VolumeType>"), "labels-other": described(_LABELS.format(_TABLE.format("V2", "???")), "<VolumeType>Anatomy</VolumeType>"), "labels-first-gone": caret('<CaretExtension><VolumeInformation Index="1">' + _LABELS.format(_TABLE.format("V2", "???")) + "</VolumeInformation></CaretExtension>"),
    "labels-bad": described("<GuiLabel>one</GuiLabel>" + _LABELS.format("<Label Red='1'>x</Label>")), "labels-child": described("<GuiLabel>one</GuiLabel>" + _LABELS.format("<Lobel/>"), "<GuiLabel>two</GuiLabel>"),
    "hierarchy": described(_LABELS.format(_TABLE.format("???", "V1")) + _HIERARCHY.format('<?xml version="1.0"?><CaretHierarchy Version="1"><Item Name="V1"><Info><InfoItem Key="a" Value="b"/></Info></Item></CaretHierarchy>')), "hierarchy-version": described(_LABELS.format(_TABLE.format("???", "V1")) + _HIERARCHY.format('<CaretHierarchy Version="3"/>')), "hierarchy-twice": described(_LABELS.format(_TABLE.format("???", "V1")) + _HIERARCHY.format('<CaretHierarchy Version="1"><Item Name="V1"/><Item Name="V1"/></CaretHierarchy>')),
    "hierarchy-cut": described(_LABELS.format(_TABLE.format("???", "V1")) + _HIERARCHY.format('<CaretHierarchy Version="1"><Item Name="V1"/>')), "hierarchy-other": described("<VolumeType>Anatomy</VolumeType>" + _HIERARCHY.format("nothing")), "hierarchy-mismatch": described(_LABELS.format(_TABLE.format("???", "V1")) + _HIERARCHY.format('<CaretHierarchy Version="1"><Item Name="V1"></Itom></CaretHierarchy>')),
    "unexpected": described('<Extra a="1" b="2">text<c>more</c>  </Extra><GuiLabel>g</GuiLabel>', first='<New x="y"/><Newer>\n  <a/>\n  b &amp; c\n</Newer>'), "nested": described("<GuiLabel>a<b>c</b>d</GuiLabel>"), "comment-child": described("<GuiLabel>n</GuiLabel>", first="<Comment>x<y/></Comment>"), "unexpected-twice": described("<A/><GuiLabel>n</GuiLabel><A>1<B>2</B>3</A>"),
    "index-text": caret('<CaretExtension><VolumeInformation Index="0"><GuiLabel>g</GuiLabel></VolumeInformation><VolumeInformation Index="one"/></CaretExtension>'), "index-none": caret("<CaretExtension><VolumeInformation><GuiLabel>g</GuiLabel></VolumeInformation></CaretExtension>"), "index-minus": caret('<CaretExtension><VolumeInformation Index="0"><GuiLabel>g</GuiLabel></VolumeInformation><VolumeInformation Index="-1"/></CaretExtension>'), "index-again": caret('<CaretExtension><VolumeInformation Index="0"><GuiLabel>g</GuiLabel></VolumeInformation><VolumeInformation Index="0"><Comment>h</Comment></VolumeInformation></CaretExtension>'),
    "root": caret("<Caret/>"), "words": caret("no xml"), "empty": caret(""), "cut": caret(_named("first", "second")[8:].rstrip(b"\0")[:220]), "mismatch": caret('<CaretExtension><VolumeInformation Index="0"><GuiLabel>g</GuiLabel></VolumeInformations></CaretExtension>'), "utf8": _named("épaisseur 𝄞"), "utf8-bad": caret(b'<CaretExtension><VolumeInformation Index="0"><GuiLabel>a\xe9\xffb</GuiLabel></VolumeInformation></CaretExtension>'), "mark": caret(b"\xef\xbb\xbf" + _named("m")[8:].rstrip(b"\0")),
    "nul": caret(b"<CaretExtension/>\0<junk>"), "other": caret("<x/>", 6), "two": caret("a comment", 6) + _named("n1") + _named("n2"), "cifti": caret("<CIFTI/>", 32), "cifti-too": _named("n") + caret("<CIFTI/>", 32), "bare": struct.pack("<2i", 16, 30) + b"\0" * 8, "size-8": struct.pack("<2i", 8, 30) + _named("n"), "size-0": struct.pack("<2i", 0, 30) + b"\0" * 8, "size-large": struct.pack("<2i", 640, 30) + b"\0" * 8,
}  # fmt: skip


def _volumes() -> dict[str, bytes]:
    """Volumes of every kind around the origin."""
    v = _values(SHAPE)
    four = _values((*SHAPE, 3), 4)
    out = {"one.nii.gz": volume(v, zipped=True), "four.nii.gz": volume(four, zipped=True), "whole.nii": volume(np.rint(v), "int16"), "five.nii": volume(_values((*SHAPE, 2, 3), 5)), "seven.nii": volume(_values((8, 8, 8, 1, 2, 1, 2), 5), form=FORM * [1.9, 1.9, 1.9, 1])}  # fmt: skip
    for kind, (_, of, parts) in KINDS.items():
        low, high = WHOLE.get(kind, (-1e5, 1e5))
        shape = SHAPE if parts == 1 else (*SHAPE, parts)
        w = _values(shape, 6)
        w = low + (w - w.min()) / (w.max() - w.min()) * (high - low) if parts == 1 else w if kind != "rgb24" else np.abs(w)  # fmt: skip
        w = np.abs(w) if of[0] == "u" else w
        w = np.rint(w) if of[0] in "iu" else w
        for name, more in {"": {}, "-scaled": {"slope": (0.1, -3.7)}, "-big": {"big": True}, "-big-scaled": {"big": True, "slope": (-1 / 3, 1e4)}, "-v2": {"version": 2, "slope": (0.1, 1e-3)}}.items():  # fmt: skip
            out[f"t/{kind}{name}.nii"] = volume(w, kind, **more)
    for k, s in enumerate([(0, 5), (1, 0), (1, 1e-7), (-1, 0), (np.nan, 1), (1, np.nan), (np.inf, 0), (2, np.inf), (1e-38, 0), (1e30, -1e30), (3, 7), (0.0030518043, 100), (1e38, 0)]):  # fmt: skip
        out[f"s/{k}.nii"] = volume(np.rint(v * 30), "int16", slope=s)
        out[f"s/{k}f.nii"] = volume(v, "float32", slope=s)
    out["s/d.nii"] = volume(v, "float64", slope=(1e300, 1), version=2)
    big = np.where(np.arange(v.size).reshape(v.shape) % 2, 2.0**63, 2.0**62 + 1024)
    out["s/u64.nii"], out["s/i64.nii"] = volume(big, "uint64", slope=(0.5, 1)), volume(-big, "int64", slope=(0.1, 1))  # fmt: skip
    out |= {f"e/{k}.nii": volume(four, extension=e) for k, e in EXTENSIONS.items()}
    out["e/v2.nii"] = volume(four, extension=EXTENSIONS["names"], version=2)
    out["e/named.nii.gz"] = volume(four, extension=EXTENSIONS["names"], zipped=True)
    for name, form in {
        "sheared": _SHEARED,
        "tilted": _TILTED,
        "side": _SIDE,
        "front": _FRONT,
    }.items():
        out[f"{name}.nii"] = volume(v, form=form)
        out[f"{name}-roi.nii"] = volume(_region(form=form).astype(float), "uint8", form=form)
    odd = np.where(np.arange(v.size).reshape(v.shape) % 97 == 0, np.nan, v)
    out |= {"nan.nii": volume(odd), "inf.nii": volume(np.where(np.isnan(odd), np.inf, v)), "infs.nii": volume(np.where(np.isnan(odd), np.where(v > 0, np.inf, -np.inf), v)), "mixed.nii": volume(np.where(np.isnan(odd), np.where(v > 9, np.nan, np.where(v > 0, np.inf, -np.inf)), v)), "large.nii": volume(np.where(np.isnan(odd), 3e38, v)), "flat.nii": volume(v * 0 + 3), "minus-zero.nii": volume(v * -0.0)}  # fmt: skip
    thin = {"slice.nii": (16, 15, 1), "slice-i.nii": (1, 15, 14), "row.nii": (16, 1, 1), "voxel.nii": (1, 1, 1), "two.nii": (2, 2, 2), "three.nii": (3, 2, 4)}  # fmt: skip
    out |= {k: volume(_values(s, 9), form=np.array([[4.0, 0, 0, -4], [0, 4, 0, -4], [0, 0, 4, -2], [0, 0, 0, 1]])) for k, s in thin.items()}  # fmt: skip
    out |= {"plane.nii": volume(_values((16, 15), 9)), "line.nii": volume(_values((16,), 9)), "cut.nii": volume(v, cut=40), "cut.nii.gz": volume(v, zipped=True)[:-900], "cut-map.nii.gz": volume(four, cut=5000, zipped=True), "plain.gz": volume(v), "late.nii": volume(v, offset=1000.0)[:352] + bytes(648) + volume(v)[352:]}  # fmt: skip
    out |= {"singular.nii": volume(v, form=np.diag([2.0, 2, 0, 1])), "zero-form.nii": volume(v, form=np.zeros((4, 4))), "voxels-10001.nii": volume(np.zeros((1, 1, 1, 10001)))}  # fmt: skip
    region = _region().astype(float)
    rng = np.random.default_rng(12)
    out |= {"roi.nii.gz": volume(region, "uint8", zipped=True), "weights.nii": volume(region * rng.random(SHAPE)), "roi-odd.nii": volume(np.where(rng.random(SHAPE) < 0.2, np.nan, region - (rng.random(SHAPE) < 0.2) * 2)), "roi-none.nii": volume(region * 0), "roi-four.nii": volume(np.stack([region, 1 - region], -1)), "roi-near.nii": volume(region, form=_NEAR), "roi-far.nii": volume(region, form=_FAR), "roi-small.nii": volume(region[:-1]), "roi-inf.nii": volume(np.where(rng.random(SHAPE) < 0.1, np.inf, region))}  # fmt: skip
    return out


def _surfaces() -> dict[str, str]:
    """Pairs of surfaces about 2 mm apart with the one between them, and what does not fit them."""
    out = {}
    turn = np.linalg.qr(np.random.default_rng(6).normal(size=(3, 3)))[0]
    for name, n in (("fine", 10), ("coarse", 3)):
        points, triangles = ball(n)
        rng = np.random.default_rng(n)
        size = 1 + 0.15 * np.sin(points @ turn * 4).sum(1, keepdims=True) / 3
        inner = points @ turn * size * 9 + rng.normal(size=points.shape) * 0.1
        outer = points @ turn * size * (11 + rng.random((len(points), 1)))
        each = {"in": inner, "out": outer, "mid": (inner + outer) / 2}
        out |= {f"{name}.{k}": surface(p, triangles) for k, p in each.items()}
        if name == "fine":
            shuffled = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
            odd = inner.copy()
            odd[7] = np.nan
            far = outer.copy()
            far[9] = [1e12, 3, 2]
            joined = inner.copy()
            joined[triangles[4][0]] = joined[triangles[4][1]]
            out |= {"shuffled.in": surface(inner, shuffled), "turned.in": surface(inner, triangles[:, ::-1]), "fewer.in": surface(inner, triangles[1:]), "fewer.out": surface(outer, triangles[1:]), "fewer.mid": surface((inner + outer) / 2, triangles[1:]), "nan.in": surface(odd, triangles), "far.out": surface(far, triangles), "joined.in": surface(joined, triangles), "joined.mid": surface((joined + outer) / 2, triangles),
                    "wide.out": surface(outer * 3, triangles), "whole.in": surface(np.rint(inner), triangles), "whole.out": surface(np.rint(outer), triangles), "whole.mid": surface(np.rint(inner + outer) / 2, triangles), "right.mid": surface((inner + outer) / 2, triangles, first={"names": {"AnatomicalStructurePrimary": "CortexRight"}}), "loose.mid": surface(np.vstack([(inner + outer) / 2, [[1, 2, 3]]]), triangles), "loose.in": surface(np.vstack([inner, [[1, 2, 2]]]), triangles), "loose.out": surface(np.vstack([outer, [[1, 2, 5]]]), triangles), "beyond.mid": surface(inner * 1.6, triangles)}  # fmt: skip
    points, triangles = ball(2)
    grid = np.array([[i, j, k] for i in (0, 7.5, 15) for j in (0, 7, 14) for k in (-0.005, 6.5, 13)] + [[-0.02, 3, 3], [15.005, 7, 7], [15.02, 7, 7], [0.5, 0.5, 0.5], [3, 14.009, 12.991], [np.nan, 1, 1], [1, np.inf, 1]])  # fmt: skip
    at = grid * 2 + FORM[:3, 3]
    out["edges.mid"] = surface(at, np.array([[i, i + 1, i + 2] for i in range(len(at) - 2)]))
    return out


FILES, MESHES = _volumes(), _surfaces()


def _thickness() -> dict[str, str]:
    n = {k: len(ball(m)[0]) for k, m in (("fine", 10), ("coarse", 3))}
    rng = np.random.default_rng(2)
    out = {f"{k}.thickness": gifti(array(rng.random(c) * 3 + 1.5)) for k, c in n.items()}
    v = rng.random(n["fine"]) * 3 + 1.5
    out |= {"zero.thickness": gifti(array(v * 0)), "minus.thickness": gifti(array(-v)), "nan.thickness": gifti(array(np.where(np.arange(len(v)) % 5, v, np.nan))), "large.thickness": gifti(array(np.where(np.arange(len(v)) % 5, v, 40.0))), "larger.thickness": gifti(array(np.where(np.arange(len(v)) % 5, v, 1e12))), "more.thickness": gifti(array(np.append(v, 3.0))), "less.thickness": gifti(array(v[:-3])), "none.thickness": gifti()}  # fmt: skip
    return out


def mapping_files(where: Path) -> None:
    """The volumes, surfaces and metrics of ``-volume-to-surface-mapping``."""
    write(where, {k: c for k, c in FILES.items()} | {f"v/{k}": c for k, c in VOLUMES.items()})
    write(where, {f"{k}.surf.gii": c for k, c in MESHES.items()} | {f"{k}.shape.gii": c for k, c in _thickness().items()})  # fmt: skip
    write(where, {"dir/x": "", "readonly.func.gii": "kept", "readonly.txt": "kept", "v/dir.nii/x": "", "other.surf.gii": SURFACES["plain"]})  # fmt: skip


BAD, SHOW, TEXT = "-bad-vertices-out bad.func.gii", "-output-weights 5 weights.nii.gz", "-output-weights-text weights.txt"  # fmt: skip


def _map(volume: str = "one.nii.gz", more: str = "-trilinear", mesh: str = "fine", out: str = "out.func.gii") -> str:  # fmt: skip
    return f"{volume} {mesh}.mid.surf.gii {out} {more}".strip()


def _ribbon(more: str = "", volume: str = "one.nii.gz", mesh: str = "fine", inner: str = "", outer: str = "", out: str = "out.func.gii") -> str:  # fmt: skip
    return _map(volume, f"-ribbon-constrained {inner or mesh}.in.surf.gii {outer or mesh}.out.surf.gii {more}", mesh, out)  # fmt: skip


def _myelin(more: str = "1.5", volume: str = "one.nii.gz", roi: str = "roi.nii.gz", mesh: str = "fine", thick: str = "") -> str:  # fmt: skip
    return _map(volume, f"-myelin-style {roi} {thick or mesh}.thickness.shape.gii {more}", mesh)


_METHODS = ("-trilinear", "-enclosing", "-cubic")
_INSIDE = ("TRILINEAR", "ENCLOSING_VOXEL", "CUBIC")
MAPPING: dict[str, tuple[str, list[str]]] = {
    "calls": ("fMRIPrep's call", [_ribbon("-volume-roi roi.nii.gz", v, m) for v in ("four.nii.gz", "one.nii.gz") for m in ("fine", "coarse")] + [_ribbon("-volume-roi roi.nii.gz -disable-provenance"), _ribbon(), _ribbon(volume="four.nii.gz")]),
    "methods": ("a value at each vertex", [_map(v, m, s) for v in ("one.nii.gz", "four.nii.gz", "five.nii", "seven.nii", "sheared.nii", "tilted.nii", "side.nii", "front.nii", "nan.nii", "inf.nii", "infs.nii", "mixed.nii", "large.nii", "flat.nii", "minus-zero.nii", "slice.nii", "slice-i.nii", "row.nii", "voxel.nii", "two.nii", "three.nii", "plane.nii", "line.nii", "singular.nii", "zero-form.nii") for m in _METHODS for s in ("fine", "edges")] + [_map("one.nii.gz", m, "beyond") for m in _METHODS]),
    "types": ("volumes of every type, scale and byte order", [_map(f, m) for f in FILES if f[:2] in ("t/", "s/") for m in ("-enclosing", "-trilinear")] + [_map(f"t/{k}.nii", "-cubic") for k in KINDS] + [_ribbon(volume=f"t/{k}-scaled.nii", mesh="coarse") for k in KINDS] + [_myelin(volume=f"t/{k}.nii") for k in ("complex64", "rgb24", "int16")] + [_ribbon("-interpolate TRILINEAR", f"t/{k}.nii", "coarse") for k in ("complex128", "rgb24")]),
    "headers": ("headers of every kind", [_map(f"v/{k}", "-trilinear", "coarse") for k in VOLUMES] + [_map(k, "-enclosing", "coarse") for k in ("cut.nii", "cut.nii.gz", "cut-map.nii.gz", "plain.gz", "late.nii", "voxels-10001.nii", "nosuch.nii", "v/dir.nii", "dir", "''", "fine.mid.surf.gii")]),
    "extensions": ("Caret's extension", [_map(f"e/{k}.nii", "-enclosing", "edges") for k in EXTENSIONS] + [_map(f"e/{k}.nii", "-trilinear", "edges") for k in ("v2", "names", "labels-moved")] + [_map("e/named.nii.gz", "-cubic"), _ribbon(volume="e/named.nii.gz"), _myelin(volume="e/named.nii.gz"), _ribbon("-interpolate CUBIC", "e/labels-moved.nii", outer="wide"), _ribbon("-interpolate ENCLOSING_VOXEL -volume-roi roi.nii.gz -weighted", "e/labels-each.nii", outer="wide")]),
    "select": ("one map of several", [_map(v, f"-enclosing -subvol-select {k}", "coarse") for v in ("e/names.nii", "five.nii") for k in ("1", "3", "4", "0", "-1", "first", "'second one'", "Second", "''", "1.0", "+2", "' 2'", "x", "99999999999", "6")] + [_map("e/same.nii", "-cubic -subvol-select x", "coarse"), _ribbon("-subvol-select 2", "four.nii.gz"), _ribbon("-interpolate TRILINEAR -subvol-select 3", "four.nii.gz"), _myelin("2 -subvol-select 2", "four.nii.gz"), _map("t/complex64.nii", "-trilinear -subvol-select 1"), _ribbon("-subvol-select 1", "t/rgb24.nii"), _ribbon(f"-subvol-select 2 {BAD} -dilate-missing 3", "five.nii", "coarse")]),
    "ribbon": ("the ribbon and its options", [_ribbon(f"-volume-roi {r} {w} {BAD} {SHOW} {TEXT}") for r in ("roi.nii.gz", "weights.nii", "roi-odd.nii", "roi-none.nii", "roi-four.nii", "roi-near.nii", "roi-far.nii", "roi-small.nii", "roi-inf.nii") for w in ("", "-weighted")] + [_ribbon(f"-voxel-subdiv {n} {t} {TEXT}", mesh=m) for n in (1, 2, 4, 5) for t in ("", "-thin-columns") for m in ("fine", "coarse")]
               + [_ribbon(f"{t} {BAD} {TEXT}", f"{g}.nii", m) for g in ("sheared", "tilted", "side", "front", "slice", "row", "two", "voxel", "plane", "nan", "infs", "mixed", "large") for t in ("", "-thin-columns") for m in ("fine", "coarse")] + [_ribbon(f"-volume-roi {g}-roi.nii {SHOW}", f"{g}.nii") for g in ("sheared", "tilted", "side", "front")] + [_ribbon(f"{t} {TEXT}", "whole.nii", "whole") for t in ("", "-thin-columns", "-voxel-subdiv 2")]),
    "surfaces": ("surfaces of every kind", [_ribbon(f"{t} {BAD} {TEXT}", inner=a, outer=b) for t in ("", "-thin-columns") for a, b in (("shuffled", ""), ("turned", ""), ("nan", ""), ("", "far"), ("joined", ""), ("", "wide"), ("whole", "whole"))] + [_ribbon(BAD, inner="fewer"), _ribbon(BAD, outer="fewer"), _ribbon(BAD, mesh="fewer"), _ribbon(BAD, inner="coarse"), _ribbon(BAD, mesh="loose"), _ribbon(f"{BAD} -dilate-missing 2", mesh="loose"), _ribbon(BAD, mesh="right", inner="fine", outer="fine"), f"one.nii.gz fine.mid.surf.gii out.func.gii -ribbon-constrained fine.mid.surf.gii fine.mid.surf.gii {BAD}", f"one.nii.gz fine.mid.surf.gii out.func.gii -ribbon-constrained fine.out.surf.gii fine.in.surf.gii {BAD}", "one.nii.gz fine.mid.surf.gii out.func.gii -ribbon-constrained fine.mid.surf.gii fine.mid.surf.gii -gaussian 1"]),
    "gaussian": ("less weight away from the surface", [_ribbon(f"-gaussian {g} {o} {TEXT}", mesh=m) for g in ("1", "0.4", "0.2", "0.05", "10", "1e10") for o in ("", "-volume-roi weights.nii -weighted", "-thin-columns") for m in ("fine", "coarse")] + [_ribbon(f"-gaussian {g}") for g in ("0", "-1", "nan", "inf", "1e-30", "x")] + [_ribbon(f"-gaussian 0.5 {TEXT}", inner="joined", mesh="joined", outer="fine"), _ribbon(f"-gaussian 0.5 {TEXT}", inner="nan"), _ribbon(f"-gaussian 0.3 {TEXT}", "tilted.nii"), _ribbon("-gaussian 0.5 -interpolate TRILINEAR", inner="joined", mesh="joined", outer="fine")]),
    "interpolate": ("values at points inside the ribbon", [_ribbon(f"-interpolate {i} {o} {BAD}", v, m) for i in _INSIDE for v, m in (("one.nii.gz", "fine"), ("four.nii.gz", "coarse"), ("tilted.nii", "fine"), ("nan.nii", "coarse"), ("infs.nii", "coarse"), ("mixed.nii", "fine"), ("mixed.nii", "coarse"), ("slice.nii", "coarse")) for o in ("", "-thin-columns -voxel-subdiv 2", "-gaussian 0.4")] + [_ribbon(f"-interpolate {i} -volume-roi {r} {w} -gaussian 0.7 {BAD}") for i in _INSIDE for r in ("weights.nii", "roi-odd.nii", "roi-near.nii", "roi-none.nii", "roi-inf.nii", "roi-far.nii") for w in ("", "-weighted")]
                    + [_ribbon(f"-interpolate {i}") for i in ("cubic", "", "LINEAR")] + [_ribbon(f"-interpolate CUBIC {o}") for o in (SHOW, TEXT)] + [_ribbon(BAD + " -interpolate TRILINEAR", inner="nan"), _ribbon("-interpolate TRILINEAR", outer="wide"), _ribbon("-interpolate CUBIC", mesh="fewer")]),
    "dilate": ("values for vertices that miss", [_ribbon(f"-volume-roi weights.nii -dilate-missing {d} {k} {BAD} {o}", "four.nii.gz", m) for d in ("0", "1", "4", "30") for k in ("", "-nearest") for m, o in (("fine", ""), ("coarse", "-thin-columns -voxel-subdiv 1"), ("fine", "-interpolate TRILINEAR"))] + [_ribbon(f"-dilate-missing {d}") for d in ("-1", "nan", "inf", "x")] + [_ribbon("-volume-roi roi-none.nii -dilate-missing 3 " + BAD), _ribbon("-volume-roi roi.nii.gz -dilate-missing 3 -nearest", "nan.nii", "coarse")]),
    "weights": ("the weights of one vertex and of all", [_ribbon(f"-output-weights {v} w.nii.gz", mesh="coarse") for v in ("0", "37", "38", "-1", "4294967301", "x")] + [_ribbon(f"-output-weights 3 {o}", mesh="coarse") for o in ("w.nii", "w", "dir", "nosuch/w.nii", "out.func.gii")] + [_ribbon(f"-output-weights-text {o}", mesh="coarse") for o in ("w.txt", "dir/w.txt", "nosuch/w.txt", "dir", "''", "out.func.gii", "one.nii.gz", "readonly.txt")] + [_ribbon("-output-weights-text w.txt", mesh="coarse", inner="fewer"), "!-nifti-output-datatype INT16 -nifti-output-range 0 1 -volume-to-surface-mapping " + _ribbon("-output-weights 3 w.nii", mesh="coarse")]),
    "myelin": ("the cylinder around each vertex", [_myelin(f"{s} {o}", mesh=m) for s in ("1.5", "0.3", "5", "-2") for o in ("", "-legacy-bug") for m in ("fine", "coarse")] + [_myelin(f"2 {o}", f"{g}.nii", f"{g}-roi.nii") for g in ("sheared", "tilted", "side", "front") for o in ("", "-legacy-bug")] + [_myelin(f"2 {o}", roi=r) for r in ("weights.nii", "roi-odd.nii", "roi-none.nii", "roi-four.nii", "roi-near.nii", "roi-far.nii", "roi-small.nii") for o in ("", "-legacy-bug")]
               + [_myelin(f"2 {o}", thick=t) for t in ("zero", "minus", "nan", "large", "larger", "more", "less", "coarse", "none") for o in ("", "-legacy-bug")] + [_myelin(s) for s in ("0", "nan", "inf", "1e-30", "x")] + [_myelin("2", v) for v in ("four.nii.gz", "nan.nii", "infs.nii", "mixed.nii", "large.nii", "slice.nii")] + [_myelin("2", mesh="edges", thick="coarse"), _myelin("2", mesh="loose", thick="more")]),
    "outputs": ("names of outputs", [_map(more="-enclosing", mesh="coarse", out=o) for o in ("out.gii", "dir/out.func.gii", "dir", "nosuch/out.func.gii", "readonly.func.gii", "coarse.mid.surf.gii", "<DIR>/out.shape.gii", "''")] + [_ribbon("-bad-vertices-out out.func.gii", mesh="coarse"), _ribbon("-bad-vertices-out bad.gii", mesh="coarse", out="dir"), _ribbon("-output-weights 1 a.nii -bad-vertices-out b.func.gii", mesh="coarse")]),
    "arguments": ("wrong arguments", ["", "one.nii.gz", "one.nii.gz fine.mid.surf.gii", _map(more=""), _map(more="-trilinear -enclosing"), _map(more="-enclosing -cubic"), _ribbon("-trilinear"), _ribbon("-cubic"), _myelin("1 -cubic"), _myelin("1 -enclosing"), _map(more="-trilinear -trilinear"), _map(more="-trilinear x"), _map(more="-linear"), _map(more="-ribbon-constrained"), _map(more="-ribbon-constrained fine.in.surf.gii"), _map(more="-ribbon-constrained nosuch.gii fine.out.surf.gii"), _map("nosuch.nii", "-trilinear", "nosuch"), _map(more="-trilinear", mesh="nosuch"), _map("fine.mid.surf.gii"), "one.nii.gz one.nii.gz out.func.gii -trilinear", _ribbon("-volume-roi nosuch.nii"), _ribbon("-volume-roi"), _ribbon("-weighted"), _ribbon("-voxel-subdiv 0"), _ribbon("-voxel-subdiv -3"), _ribbon("-voxel-subdiv 4294967297", mesh="coarse"), _ribbon("-voxel-subdiv x"), _ribbon("-dilate-missing -1 -voxel-subdiv 0"), _ribbon("-voxel-subdiv 0 -gaussian 0"), _ribbon("-gaussian 0 -interpolate X"),
                  _map(more="-subvol-select 9"), _map(more="-subvol-select 1"), "-trilinear one.nii.gz -subvol-select 1 fine.mid.surf.gii out.func.gii", _myelin("1", roi="nosuch.nii"), _myelin("1", thick="nosuch"), _myelin(""), _map(more="-legacy-bug"), "!-completion -volume-to-surface-mapping a b c -ribbon-constrained", "!-completion -volume-to-surface-mapping a b c -ribbon-constrained d e -volume-roi", "!-completion -volume-to-surface-mapping a", "!-volume-to-surface-mapping"]),
}  # fmt: skip


def _drawn_form(rng: np.random.Generator, shape: tuple[int, ...], centre: np.ndarray) -> np.ndarray:  # fmt: skip
    step = np.round(rng.uniform(1.2, 4, 3), int(rng.integers(0, 4))) + 0.0
    way = rng.random()
    turn = np.eye(3)[rng.permutation(3)] * rng.choice([-1.0, 1.0], 3) if way < 0.6 else np.linalg.qr(rng.normal(size=(3, 3)))[0]  # fmt: skip
    turn = turn @ (np.eye(3) + rng.normal(size=(3, 3)) * 0.1) if way > 0.9 else turn
    form = np.eye(4)
    form[:3, :3] = turn * step
    form[:3, 3] = centre - form[:3, :3] @ ((np.array(shape[:3]) - 1) / 2)
    return form


def _drawn_mesh(rng: np.random.Generator) -> tuple[np.ndarray, np.ndarray]:
    points, triangles = ball(int(rng.integers(1, 9)))
    triangles = np.array([np.roll(t, k) for t, k in zip(triangles, rng.integers(0, 3, len(triangles)), strict=True)])[rng.permutation(len(triangles))]  # fmt: skip
    if rng.random() < 0.15:
        triangles = triangles[: max(1, len(triangles) * 2 // 3)]
    return points * rng.uniform(4, 13, 3), triangles


def _drawn_values(rng: np.random.Generator, shape: tuple[int, ...], form: np.ndarray, name: str) -> tuple[str, bytes]:  # fmt: skip
    """A volume of a type, scale and layout drawn at random."""
    kind = str(
        rng.choice(list(KINDS), p=np.array([2, 4, 1, 6, 1, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1]) / 25)
    )
    _, of, parts = KINDS[kind]
    v = rng.normal(size=shape if parts == 1 else (*shape, parts)) * float(rng.choice([1, 30, 1000]))
    v = np.abs(v) if of[0] == "u" else v
    if of[0] in "iu":
        limits = np.iinfo(of)
        v = np.clip(np.rint(v), limits.min, limits.max)
    elif rng.random() < 0.1:
        v = np.where(rng.random(v.shape) < 0.01, float(rng.choice([np.nan, np.inf])), v)
    slope = (1.0, 0.0) if rng.random() < 0.5 else (float(np.float32(rng.normal() * 0.1)), float(np.float32(rng.normal() * 100)))  # fmt: skip
    names = _named(*[str(rng.choice(["a", "b b", "", "3"])) for _ in range(int(np.prod(shape[3:])))]) if rng.random() < 0.3 else b""  # fmt: skip
    zipped = bool(rng.random() < 0.5)
    return f"{name}.nii{'.gz' if zipped else ''}", volume(v, kind, form=form, slope=slope, big=bool(rng.random() < 0.2), version=int(rng.choice([1, 1, 2])), extension=names, zipped=zipped)  # fmt: skip


def draw_mapping(rng: np.random.Generator, where: Path) -> str:
    """Two surfaces around the origin in a volume drawn at random, by any method."""
    points, triangles = _drawn_mesh(rng)
    size = 1 + rng.uniform(0.02, 0.5) * rng.random((len(points), 1))
    noise = float(rng.choice([0, 0.05, 0.6]))
    inner, outer = (points * s + rng.normal(size=points.shape) * noise for s in (1, size))
    if rng.random() < 0.3:
        inner, outer = np.rint(inner), np.rint(outer)
    middle = (inner + outer) / 2
    shape = tuple(int(n) for n in rng.integers(1 if rng.random() < 0.1 else 4, 18, 3)) + tuple(int(n) for n in rng.integers(1, 4, int(rng.choice([0, 0, 1, 2]))))  # fmt: skip
    form = _drawn_form(rng, shape, np.round(rng.normal(size=3) * 3, int(rng.integers(0, 3))))
    name, content = _drawn_values(rng, shape, form, "drawn")
    region = np.where(rng.random(shape[:3]) < rng.uniform(0.3, 1), rng.random(shape[:3]) if rng.random() < 0.5 else 1.0, 0.0)  # fmt: skip
    write(where, {name: content, "drawn-roi.nii": volume(region, form=form), "drawn-thick.shape.gii": gifti(array(np.sqrt(((outer - inner) ** 2).sum(1)) + 0.5))}
          | {f"drawn-{k}.surf.gii": surface(p, triangles) for k, p in (("in", inner), ("out", outer), ("mid", middle))})  # fmt: skip
    line = f"{name} drawn-mid.surf.gii out.func.gii"
    if rng.random() < 0.15:
        line += f" -subvol-select {rng.integers(1, 3)}"
    way = rng.random()
    if way < 0.25:
        return f"{line} {rng.choice(_METHODS)}"
    if way < 0.4:
        return f"{line} -myelin-style drawn-roi.nii drawn-thick.shape.gii {rng.uniform(0.3, 5):.3g} {'-legacy-bug' if rng.random() < 0.3 else ''}"  # fmt: skip
    inside = rng.random() < 0.35
    options = [
        f"-volume-roi drawn-roi.nii {'-weighted' if rng.random() < 0.5 else ''}",
        f"-voxel-subdiv {rng.integers(1, 5)}",
        "-thin-columns",
        f"-gaussian {rng.uniform(0.1, 2):.3g}",
        f"-dilate-missing {rng.uniform(0, 8):.3g} {'-nearest' if rng.random() < 0.5 else ''}",
        BAD,
        f"-interpolate {rng.choice(_INSIDE)}" if inside else f"-output-weights 2 w.nii.gz {TEXT}",
    ]
    return f"{line} -ribbon-constrained drawn-in.surf.gii drawn-out.surf.gii {' '.join(o for o in options if rng.random() < 0.5)}"


# ---- fields of displacements -------------------------------------------------------------------


def _field(shape: tuple[int, ...] = SHAPE, seed: int = 1) -> np.ndarray:
    return _values((*shape, 3), seed) / 20


def warp_files(where: Path) -> None:
    """Surfaces and fields of ``-surface-apply-warpfield``."""
    f = _field()
    fields = {
        "field.nii.gz": volume(f, zipped=True), "scaled.nii": volume(np.rint(f * 1000), "int16", slope=(0.001, 0.5)), "tilted.nii": volume(f, form=_TILTED), "sheared.nii": volume(f, form=_SHEARED), "side.nii": volume(f, form=_SIDE), "big.nii": volume(f, "float64", big=True), "v2.nii": volume(f, version=2), "vector.nii": volume(f[:, :, :, None], form=FORM), "six.nii": volume(np.concatenate([f, f], -1)), "two.nii": volume(f[..., :2]), "three.nii": volume(f[..., 0]), "colour.nii": volume(np.abs(np.rint(f[..., None] * [1, 2, 3])), "rgb24"), "pairs.nii": volume(np.stack([f, f], -1), "complex64"),
        "nan.nii": volume(np.where(np.arange(f.size).reshape(f.shape) % 301, f, np.nan)), "infs.nii": volume(np.where(np.arange(f.size).reshape(f.shape) % 301, f, np.where(f > 0, np.inf, -np.inf))), "slice.nii": volume(_field((16, 15, 1)), form=np.array([[2.0, 0, 0, -15], [0, 2, 0, -14], [0, 0, 40, 0], [0, 0, 0, 1]])), "small.nii": volume(f[4:9, 4:9, 4:9]), "small-labels.nii": volume(f[4:9, 4:9, 4:9], extension=EXTENSIONS["labels"]), "names.nii": volume(f, extension=EXTENSIONS["names"]), "bad-names.nii": volume(f, extension=EXTENSIONS["mismatch"]), "cut.nii.gz": volume(f, zipped=True)[:-2000], "cut.nii": volume(f, cut=9),
        "forward.nii.gz": volume(np.zeros((9, 10, 11, 3)), form=np.diag([-3.0, 3, 3, 1]) + np.pad(np.array([[12.0], [-13], [-14]]), ((0, 1), (3, 0)))), "forward-tilted.nii": volume(np.zeros((9, 10, 11)), form=_TILTED), "forward-bare.nii": volume(np.zeros((9, 10, 11)), form=np.zeros((4, 4))), "forward-plane.nii": volume(np.zeros((9, 10))), "left.nii": volume(f, form=FORM * [[-1], [1], [1], [1]]),
        "microns.nii": volume(f, form=FORM * [[1000], [1000], [1000], [1]], units=3, sizes=(2000.0, 2000.0, 2000.0)), "qform.nii": volume(f, sform=None, qform=(0.1, 0.2, 0.05, -12, -13, -14)), "mismatch.nii": volume(f, sizes=(3.0, 2.0, 2.0)),
    }  # fmt: skip
    write(where, fields | {f"v/{k}": c for k, c in VOLUMES.items()} | {f"{k}.surf.gii": c for k, c in MESHES.items()})  # fmt: skip
    write(where, {f"m/{k}.surf.gii": SURFACES[k] for k in list(SURFACES)[:12]} | {"dir/x": "", "readonly.surf.gii": "kept"})  # fmt: skip


def _warp(field: str = "field.nii.gz", mesh: str = "fine.mid", more: str = "", out: str = "out.surf.gii") -> str:  # fmt: skip
    return f"{mesh}.surf.gii {field} {out} {more}".strip()


_FIELDS = ("field.nii.gz", "scaled.nii", "tilted.nii", "sheared.nii", "side.nii", "left.nii", "big.nii", "v2.nii", "vector.nii", "six.nii", "two.nii", "three.nii", "colour.nii", "pairs.nii", "nan.nii", "infs.nii", "slice.nii", "small.nii", "small-labels.nii", "names.nii", "bad-names.nii", "cut.nii.gz", "cut.nii", "microns.nii", "qform.nii", "mismatch.nii", "nosuch.nii", "dir", "''", "fine.mid.surf.gii")  # fmt: skip
WARP: dict[str, tuple[str, list[str]]] = {
    "calls": ("a field in millimetres", [_warp(f) for f in _FIELDS] + [_warp(mesh="coarse.in"), _warp(more="-disable-provenance")]),
    "fnirt": ("FNIRT's field", [_warp(f, "coarse.in", f"-fnirt {k}") for f in _FIELDS for k in ("forward.nii.gz", "forward-tilted.nii")] + [_warp(more=f"-fnirt {k}") for k in ("field.nii.gz", "left.nii", "forward-bare.nii", "forward-plane.nii", "microns.nii", "mismatch.nii", "qform.nii", "nosuch.nii", "dir", "''", "cut.nii.gz")] + [_warp(more=f"-fnirt v/{k}") for k in VOLUMES]),
    "surfaces": ("surfaces of every kind", [_warp(mesh=m) for m in ("edges.mid", "nan.in", "far.out", "loose.mid", "right.mid", "beyond.mid", "whole.in")] + [_warp(mesh=f"m/{k}") for k in list(SURFACES)[:12]]),
    "arguments": ("wrong arguments and files", ["", "fine.mid.surf.gii", "fine.mid.surf.gii field.nii.gz", _warp(mesh="nosuch"), _warp("nosuch.nii", "nosuch"), _warp(more="x"), _warp(more="-fnirt"), _warp(more="-flirt a"), _warp(out="dir"), _warp(out="out.gii"), _warp(out="readonly.surf.gii"), _warp(out="fine.mid.surf.gii"), "-fnirt forward.nii.gz fine.mid.surf.gii field.nii.gz out.surf.gii", "!-completion -surface-apply-warpfield a b", "!-surface-apply-warpfield"]),
}  # fmt: skip


def draw_warp(rng: np.random.Generator, where: Path) -> str:
    """A surface and a field around it drawn at random."""
    points, triangles = _drawn_mesh(rng)
    shape = tuple(int(n) for n in rng.integers(2, 14, 3))
    forms = [_drawn_form(rng, shape, rng.normal(size=3) * 2) for _ in range(2)]
    reach = np.abs(np.linalg.inv(forms[0][:3, :3]) @ points.T).max(1) + 3
    size = tuple(int(n) for n in np.ceil(2 * reach)) if rng.random() < 0.85 else shape
    centre = forms[0][:3, :3] @ ((np.array(shape) - 1) / 2) + forms[0][:3, 3]
    forms[0][:3, 3] = centre - forms[0][:3, :3] @ ((np.array(size) - 1) / 2)
    kind, scale = (("float32", 1.0), ("float64", 1.0), ("int16", 0.01))[int(rng.integers(0, 3))]
    values = rng.normal(size=(*size, 3)) * float(rng.choice([0.1, 3])) / scale
    write(where, {"drawn.surf.gii": surface(points, triangles), "drawn.nii.gz": volume(np.rint(values) if kind == "int16" else values, kind, form=forms[0], slope=(scale, 0), zipped=True), "drawn-forward.nii": volume(np.zeros(shape), form=forms[1])})  # fmt: skip
    return f"drawn.surf.gii drawn.nii.gz out.surf.gii {'-fnirt drawn-forward.nii' if rng.random() < 0.4 else ''}"


_REAL = "bold.nii.gz @.midthickness.surf.gii out.func.gii"
COMMANDS = (
    Command("volume-to-surface-mapping", mapping_files, MAPPING, draw_mapping, {"smoke": (20, 101), "standard": (400, 102), "full": (4000, 103)}, rounded=True, series=6,
            real=(f"{_REAL} -ribbon-constrained @.white.surf.gii @.pial.surf.gii -volume-roi good.nii.gz", f"{_REAL} -trilinear", f"{_REAL} -cubic -subvol-select 2",
                  f"{_REAL} -ribbon-constrained @.white.surf.gii @.pial.surf.gii -volume-roi weights.nii.gz -weighted -thin-columns -gaussian 0.8 -dilate-missing 2 -bad-vertices-out bad.func.gii -subvol-select 1",
                  f"{_REAL} -ribbon-constrained @.white.surf.gii @.pial.surf.gii -interpolate TRILINEAR -volume-roi good.nii.gz -subvol-select 3", f"{_REAL} -myelin-style good.nii.gz @.thickness.shape.gii 1.7 -subvol-select 1")),
    Command("surface-apply-warpfield", warp_files, WARP, draw_warp, {"smoke": (10, 111), "standard": (200, 112), "full": (2000, 113)}),
)  # fmt: skip
