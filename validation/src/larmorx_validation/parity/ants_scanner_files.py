# SPDX-License-Identifier: Apache-2.0
"""Files of three scanners' own formats for the parity suites, made here from what ITK's readers look at: GE's Signa 4.x and
5.x slices (``{gen:fmt/ge/<volume>/<file>}``) and Bruker's reconstructed images (``{gen:fmt/br/<image>/2dseq}``).

:func:`build` writes them into a folder; the names below say what ANTs makes of them.
"""

from __future__ import annotations

import struct
from pathlib import Path

import numpy as np

#: One file of each volume.
GE = [
    "axial4/s1",
    "sagittal4/s1",
    "coronal4/s1",
    "oblique4/s2",
    "mixed4/s1",
    "lone4/s1",
    "axial5/s1",
    "back5/s1",
    "old5/s1",
    "bare5/s1",
    "ct5/s2",
    "plane5/s1",
    # Cut short: of version 4 ITK takes the file's last bytes, wherever they are.
    "cut4/s1",
    # Large enough for the programs that smooth.
    "wide4/s1",
    "wide5/s1",
]
GE_REFUSED = ["words4/s1", "cut5/s1", "small5/s1"]
BRUKER = [
    "slices",
    "volumes",
    "echoes",
    "frames",
    "float",
    "big",
    "bytes",
    "unsigned",
    "int",
    "reversed",
    "coronal",
    "method",
    "lone",
    "spectrum",
    "wide",
]
BRUKER_REFUSED = ["no_order", "strange", "broken", "short"]


def paths(names: list[str], kind: str) -> list[str]:
    """The files of the volumes ``names`` in :func:`~larmorx_validation.parity.ants_format_files.folder`."""
    own = {"method": "method/scan/pdata/1"}
    return [f"br/{own.get(n, n)}/2dseq" if kind == "br" else f"ge/{n}" for n in names]


def _data_general(v: float) -> bytes:
    """A number of Data General's: a sign, an exponent of 16 and 24 bits after the point."""
    sign, v, e = (0x80 if v < 0 else 0), abs(v), 64
    if v == 0:
        return bytes(4)
    while v >= 1:
        v, e = v / 16, e + 1
    while v < 1 / 16:
        v, e = v * 16, e - 1
    return bytes([sign | e]) + int(v * (1 << 24)).to_bytes(3, "big")


def _voxels(shape: tuple[int, int], k: int) -> bytes:
    rng = np.random.default_rng(100 + k)
    return rng.integers(-500, 3000, shape).astype(">i2").tobytes()


def _signa4(
    k: int, plane: str, *, step: float = 1.25, echo: int = 1, series: str = "7", size=(6, 5)
) -> bytes:
    b = bytearray(7000)

    def put(at: int, value: bytes) -> None:
        b[at : at + len(value)] = value

    study, sequence, image = 3072, 4096, 5120
    put(study + 64, b"12345\0")
    put(study + 78, b"02-JAN-90\0")
    put(study + 108, b"SOME HOSPITAL\0")
    put(study + 140, b"NO-ONE 7\0")
    put(sequence + 62, series.encode() + b"\0")
    put(sequence + 278, plane.encode())
    put(sequence + 302, _data_general(240.0))
    put(image + 88, f"{k}\0".encode())
    put(image + 600, b"1\0")
    for at, v in (
        (73, 10.5 - 3 * k),
        (77, 3.0),
        (79, 0.5),
        (82, 500.0),
        (86, 15.0),
        (139, step),
        (146, 1.0),
    ):
        put(image + 2 * at, _data_general(v))
    put(image + 196, struct.pack(">hhh", 1, echo, 3))
    put(image + 274, struct.pack(">hh", *size))
    return bytes(b) + _voxels(size[::-1], k)


def _signa5(k: int, *, version: int = 3, header: bool = True, modality: str = "MR", plane: int = 2, turn: int = 1,
            size=(6, 5), exam: int = 4, corners=None) -> bytes:  # fmt: skip
    old = header and version == 2
    places = (
        ((240, 1040), (1280, 1028), (2308, 1044))
        if old
        else ((2418, 1024), (3442, 1020), (4462, 1022))
    )
    if not header:
        places = ((114, 1024), (1138, 1020), (2158, 1022))
    length = 7900
    b = bytearray(length)

    def put(at: int, kind: str, *values) -> None:
        struct.pack_into(">" + kind, b, at, *values)

    if header:
        put(0, "4siiii", b"IMGF", length, *size, 16)
        put(52, "h", version)
        for i, (p, n) in enumerate(places):
            put(132 + 8 * i, "ii", p, n)
    else:
        put(7, "13s", b"SIGNA")
    e, s, i = (p for p, _ in places)
    at = lambda new, first: first if old else new  # noqa: E731
    put(e + 8, "h34s", exam, b"SOME HOSPITAL")
    put(e + at(84, 88), "13s25s", b"NO-ONE-12", b"NOBODY")
    put(e + at(305, 309), "3s", modality.encode())
    put(s + 10, "hi", 3, 700000000)
    put(i + 12, "h", k)
    put(i + at(26, 28), "f", 4.0)
    put(i + at(30, 32), "hh", *size)
    put(i + at(50, 52), "ff", 1.25, 1.5)
    put(i + at(114, 116), "h", plane)
    put(i + at(126, 132), "f", 5.0 + 4.5 * k)
    top = (20.0, 30.0, 5.0 + 4.5 * k)
    x, y = (-0.96, -0.28, 0.0), (0.28, -0.96, 0.0)
    left = corners or top
    right = tuple(a + 7.5 * d for a, d in zip(left, x, strict=True))
    below = tuple(a + 7.5 * d for a, d in zip(right, y, strict=True))
    normal = (0.0, 0.0, float(turn))
    if old:
        # The first version's normal has a gap after its first number.
        put(i + 146, "f", normal[0])
        put(i + 152, "ff", *normal[1:])
        put(i + 160, "9f", *left, *right, *below)
        put(i + 218, "h", 1)
    else:
        put(i + 142, "3f", *normal)
        put(i + 154, "9f", *left, *right, *below)
        put(i + 212, "h", 1)
    return bytes(b) + _voxels(size[::-1], k)


def _ge(folder: Path) -> None:
    def volume(name: str, files: dict[str, bytes]) -> None:
        (folder / name).mkdir(parents=True)
        for file, data in files.items():
            (folder / name / file).write_bytes(data)

    for name, plane in (
        ("axial4", "AXIAL"),
        ("sagittal4", "SAGITTAL"),
        ("coronal4", "CORONAL"),
        ("oblique4", "OBLIQUE"),
    ):
        volume(name, {f"s{k}": _signa4(k, plane) for k in (1, 2, 3)})
    others = {
        "s4": _signa4(4, "AXIAL", echo=2),
        "s5": _signa4(5, "AXIAL", series="8"),
        "s6": _signa4(6, "AXIAL", size=(5, 6)),
        "s7": _signa4(7, "AXIAL", step=1.5),
        "note.txt": b"no slice",
    }
    volume("mixed4", {f"s{k}": _signa4(k, "AXIAL") for k in (1, 2)} | others)
    volume("lone4", {"s1": _signa4(1, "AXIAL")})
    volume("words4", {"s1": _signa4(1, "AXIAL", series="x")})
    volume("cut4", {"s1": _signa4(1, "AXIAL")[:6000]})
    volume("axial5", {f"s{k}": _signa5(k) for k in (1, 2, 3)})
    volume("back5", {f"s{k}": _signa5(k, turn=-1) for k in (1, 2, 3)})
    volume("old5", {f"s{k}": _signa5(k, version=2) for k in (1, 2, 3)})
    volume("bare5", {f"s{k}": _signa5(k, header=False) for k in (1, 2, 3)})
    volume("ct5", {f"s{k}": _signa5(k, modality="CT", exam=4 + (k > 2)) for k in (1, 2, 3)})
    volume("plane5", {f"s{k}": _signa5(k, plane=4) for k in (1, 2)})
    volume("cut5", {"s1": _signa5(1)[:-9]})
    volume("wide4", {f"s{k}": _signa4(k, "AXIAL", size=(14, 12)) for k in range(1, 9)})
    volume("wide5", {f"s{k}": _signa5(k, size=(14, 12)) for k in range(1, 9)})
    volume("small5", {"s1": _signa5(1)[:4000]})


HEAD = """##TITLE=Parameter List, ParaVision 6.0.1
##JCAMPDX=4.24
##DATATYPE=Parameter Values
##$ORIGIN=Bruker BioSpin MRI GmbH
##OWNER=nobody
$$ 2016-01-01 12:00:00.000 +0100  nobody@nowhere
$$ /opt/data/visu_pars
$$ process
"""


def _jcamp(values: dict) -> str:
    """Parameters as ParaVision writes them: numbers and words after the name, lists on the next lines."""
    out = [HEAD.rstrip("\n")]
    for name, v in values.items():
        if isinstance(v, np.ndarray):
            words = [f"{x:.10g}" for x in v.ravel()]
            lines = [" ".join(words[i : i + 7]) + " " for i in range(0, len(words), 7)]
            out += [f"##${name}=( {', '.join(map(str, v.shape))} )", *lines]
        elif isinstance(v, tuple):
            out += [f"##${name}=( {len(v)} )", *v]
        else:
            out.append(f"##${name}={v}")
    return "\n".join([*out, "##END=", ""])


def _bruker(folder: Path) -> None:
    rng = np.random.default_rng(31)
    turn = np.array([[0.8, 0.6, 0.0], [-0.6, 0.8, 0.0], [0.0, 0.0, 1.0]])
    kinds = {
        "i1": "_8BIT_SGN_INT",
        "u1": "_8BIT_UNSGN_INT",
        "i2": "_16BIT_SGN_INT",
        "i4": "_32BIT_SGN_INT",
        "f4": "_32BIT_FLOAT",
    }

    def image(
        name: str,
        *,
        kind: str = "i2",
        big: bool = False,
        size=(5, 4),
        frames: int = 3,
        positions: int = 3,
        groups: tuple[str, ...] | None = ("(3, <FG_SLICE>, <>, 0, 2)",),
        axis=(0.0, 0.0, 1.2),
        method: dict | None = None,
        cut: int = 0,
        text: str = "",
        **more,
    ) -> None:
        base = folder / name if method is None else folder / name / "scan" / "pdata" / "1"
        base.mkdir(parents=True)
        dims = len(size)
        p = {
            "VisuVersion": 3,
            "VisuCoreFrameCount": frames,
            "VisuCoreDim": dims,
            "VisuCoreSize": np.array(size),
            "VisuCoreDimDesc": ("spatial " * dims,),
            "VisuCoreExtent": np.array([s * 0.35 for s in size]),
            "VisuCoreFrameThickness": np.array([1.1]),
            "VisuCoreUnits": ("<mm> <mm> <mm>",),
            "VisuCoreOrientation": np.tile(turn.ravel(), (positions if dims == 2 else 1, 1)),
            "VisuCorePosition": np.array(
                [[-3.1, 2.4, 5.5 - 2 * k] + np.array(axis) * k for k in range(positions)]
            ),
            "VisuCoreDataMin": np.zeros(frames),
            "VisuCoreDataOffs": np.arange(frames) * 0.5 - 1,
            "VisuCoreDataSlope": 0.25 + np.arange(frames) * 0.125,
            "VisuCoreWordType": kinds[kind],
            "VisuCoreByteOrder": "bigEndian" if big else "littleEndian",
            "VisuAcqRepetitionTime": np.array([1500.0]),
            "VisuSubjectName": ("<nobody>",),
            "VisuNumbers": ("(1, 2) (3, 4)",),
            "VisuNothing": ("",),
        }
        if groups is not None:
            p["VisuFGOrderDesc"] = groups
        p = {k: v for k, v in (p | more).items() if v is not None}
        (base / "visu_pars").write_text(_jcamp(p) + text)
        n = int(np.prod(size)) * frames
        t = np.dtype((">" if big else "<") + kind)
        x = rng.integers(0, 120, n).astype(t) if kind != "f4" else (rng.random(n) * 9).astype(t)
        (base / "2dseq").write_bytes(x.tobytes()[: x.nbytes - cut])
        if method is not None:
            (folder / name / "scan" / "method").write_text(_jcamp(method))

    image("slices")
    image("float", kind="f4")
    image("big", big=True)
    image("bytes", kind="i1")
    image("unsigned", kind="u1")
    image("int", kind="i4", big=True)
    image("volumes", frames=12, groups=("(3, <FG_SLICE>, <>, 0, 2) (4, <FG_CYCLE>, <>, 2, 0)",))
    image(
        "echoes",
        frames=12,
        groups=("(2, <FG_ECHO>, <>, 0, 1) (3, <FG_SLICE>, <>, 1, 2) ", "(2, <FG_CYCLE>, <>, 3, 0)"),
    )
    image("frames", size=(5, 4, 3), frames=2, positions=1, groups=None)
    image(
        "reversed",
        size=(5, 4, 3),
        frames=2,
        positions=1,
        groups=None,
        VisuCoreDiskSliceOrder="disk_reverse_slice_order",
    )
    image("coronal", axis=(0.0, 1.5, 2.0))
    image(
        "lone",
        frames=1,
        positions=1,
        groups=("(1, <FG_SLICE>, <>, 0, 2)",),
        VisuAcqRepetitionTime=None,
    )
    image("method", method={"Method": "<Bruker:FLASH>", "PVM_EchoTime": 3.5})
    image("no_order", groups=None)
    image("spectrum", size=(20,), frames=1, positions=1)
    image("strange", VisuCoreWordType="_64BIT_FLOAT")
    image("broken", text="a line of its own\n")
    image("short", cut=7)
    image("wide", size=(14, 12), frames=8, positions=8, groups=("(8, <FG_SLICE>, <>, 0, 2)",))
    # A NIfTI image that happens to lie beside a visu_pars.
    import nibabel as nib

    nib.save(
        nib.Nifti1Image(np.arange(60.0, dtype="f4").reshape(5, 4, 3), np.eye(4)),
        folder / "slices" / "other.nii",
    )


def build(folder: Path) -> None:
    _ge(folder / "ge")
    _bruker(folder / "br")
