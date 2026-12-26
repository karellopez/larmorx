# SPDX-License-Identifier: Apache-2.0
"""Make folders of small DICOM series: every way in which files belong together or do not.

    python -P made_series.py <folder> [--count N] [--seed S] [--keys]

Each folder holds one study of one to three series: slices in any orientation and order (ascending,
descending, interleaved, by volume or by slice, none), several volumes, uneven or missing slices,
files twice, tilted gantries, scales that differ from file to file, floats and 12 bits, mosaics,
multi-frame files beside single ones, diffusion directions, positron emission frames, drawn regions; of
all makers. In half of the folders one key of some files is another (echo, repetition, flip angle, coil,
protocol, series or study number, date, kind of image, ...).

``--damaged``: some bytes of some files are changed after. ``--clean``: only series whose files agree with one another, in any order: every slice of them must be
found at its place (``check_series.py``).

``--keys``: instead, one folder for each key and each maker: ten slices of which five have another
value of this one key; the folder's name tells it. ``compare_series.py --data <folder>/*`` compares the program
and larmorx on them, ``check_series.py --data <folder>/*`` looks for every slice where its file says.
``<folder>/about.txt`` says what is in each. The same seed gives the same files.
"""

from __future__ import annotations

import argparse
import gzip
import random
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).parent))
from made_told import protocol_lines, tell
from made_up import Writer
from made_voxels import csa_of, directions, number

MAKERS = [
    "SIEMENS",
    "GE MEDICAL SYSTEMS",
    "Philips Medical Systems",
    "TOSHIBA",
    "Canon Medical",
    "UIH",
    "Bruker",
    "Hitachi",
    "Mediso",
    "Nobody",
]

# The keys files are told apart by: element, representation, two values.
KEYS = {
    "series number": (0x00200011, b"IS", "5", "6"),
    "series UID": (0x0020000E, b"UI", "1.2.3.4", "1.2.3.5"),
    "study UID": (0x0020000D, b"UI", "1.2.3", "1.2.4"),
    "study date": (0x00080020, b"DA", "20240102", "20240103"),
    "study time": (0x00080030, b"TM", "101010", "111010"),
    "acquisition number": (0x00200012, b"IS", "1", "2"),
    "acquisition time": (0x00080032, b"TM", "101112.5", "101212.5"),
    "acquisition date": (0x00080022, b"DA", "20240102", "20240103"),
    "modality": (0x00080060, b"CS", "MR", "CT"),
    "maker": (0x00080070, b"LO", "", "Elscint"),
    "derived": (0x00080008, b"CS", "ORIGINAL\\PRIMARY\\M\\ND", "DERIVED\\SECONDARY\\M\\ND"),
    "phase": (0x00080008, b"CS", "ORIGINAL\\PRIMARY\\M\\ND", "ORIGINAL\\PRIMARY\\P\\ND"),
    "real": (
        0x00080008,
        b"CS",
        "ORIGINAL\\PRIMARY\\M_FFE\\M\\FFE",
        "ORIGINAL\\PRIMARY\\R_FFE\\R\\FFE",
    ),
    "imaginary": (
        0x00080008,
        b"CS",
        "ORIGINAL\\PRIMARY\\M\\NONE",
        "ORIGINAL\\PRIMARY\\IMAGINARY\\NONE",
    ),
    "echo number": (0x00180086, b"IS", "1", "2"),
    "echo time": (0x00180081, b"DS", "3.5", "7"),
    "repetition time": (0x00180080, b"DS", "2000", "2100"),
    "inversion time": (0x00180082, b"DS", "800", "900"),
    "flip angle": (0x00181314, b"DS", "15", "30"),
    "coil": (0x00181250, b"SH", "HE1-4", "HE2"),
    "protocol": (0x00181030, b"LO", "t1_mpr", "t2_tse"),
    "no protocol": (0x00181030, b"LO", "", ""),
    "series description": (0x0008103E, b"LO", "one", "two"),
    "sequence name": (0x00180024, b"SH", "*ep_b0", "*ep_b1000#1"),
    "trigger time": (0x00181060, b"DS", "0", "500"),
    "temporal position": (0x00200100, b"IS", "1", "2"),
    "slope": (0x00281053, b"DS", "1", "2.5"),
    "intercept": (0x00281052, b"DS", "0", "-10"),
    "software": (0x00181020, b"LO", "syngo MR B17", "syngo MR B19"),
    "slice thickness": (0x00180050, b"DS", "2", "3"),
    "bits stored": (0x00280101, b"US", 16, 12),
    "sign": (0x00280103, b"US", 0, 1),
    "comment": (0x00204000, b"LT", "one", "Scale Factor: 2.000"),
    "patient position": (0x00185100, b"CS", "HFS", "FFS"),
    "exposure": (0x00181152, b"IS", "100", "200"),
}


class File:
    """One file's elements."""

    def __init__(self, r: random.Random) -> None:
        self.w = Writer("<", True, r)
        self.its: dict[int, tuple[bytes, object]] = {}
        self.uid = ""

    def set(self, tag: int, vr: bytes, value: object) -> None:
        self.its[tag] = (vr, value)

    def write(self, path: Path, uid: str) -> None:
        w, body = self.w, b""
        for tag, (vr, value) in sorted(self.its.items()):
            if isinstance(value, str):
                data = value.encode("latin-1")
            elif isinstance(value, bytes):
                data = value
            elif isinstance(value, list) and value and isinstance(value[0], bytes):
                body += w.sequence(tag >> 16, tag & 0xFFFF, value)
                continue
            else:
                data = w.number(vr, *(value if isinstance(value, (list, tuple)) else [value]))
            data += (b"\0" if vr in (b"UI", b"OB", b"OW") else b" ") * (len(data) % 2)
            body += w.head(tag >> 16, tag & 0xFFFF, vr, len(data)) + data
        meta = w.element(0x0002, 0x0002, b"UI", b"1.2.840.10008.5.1.4.1.1.4\0")
        meta += w.element(0x0002, 0x0003, b"UI", uid.encode() + b"\0" * (len(uid) % 2))
        meta += w.element(0x0002, 0x0010, b"UI", b"1.2.840.10008.1.2.1\0")
        head = w.element(0x0002, 0x0000, b"UL", struct.pack("<I", len(meta))) + meta
        path.write_bytes(bytes(128) + b"DICM" + head + body)


def text(values: list[float]) -> str:
    return "\\".join(number(v) for v in values)


def protocol_ge(r: random.Random, slices: int) -> bytes:
    """GE's compressed protocol."""
    lines = [
        f'set SLICEORDER "{r.choice([0, 1])}"',
        f'set VIEWORDER "{r.choice([1, 2])}"',
        f'set MBACCEL "{r.choice([1, 1, 2, 3])}"',
        f'set NOSLC "{r.choice([slices, slices, slices + 1])}"',
        f'set DELACQ "{r.choice(["Minimum", "500"])}"',
        f'set DELACQNOAV "{r.choice(["0.0", "0.0", "0.5"])}"',
        f'set PSEQ "{r.choice(["EPI", "Gradient Echo", "Spin Echo", "FSE"])}"',
        f'set IOPT "{r.choice(["EDR, FMRI", "EDR, MPh", "MPhVar", "DIFF", "EPI"])}"',
    ]
    data = "\n".join(["", *lines, ""]).encode()
    packed = gzip.compress(data, mtime=0)
    if r.random() < 0.3:  # with a file name in its head
        packed = packed[:3] + bytes([8]) + packed[4:10] + b"protocol\0" + packed[10:]
    return struct.pack("<I", len(packed)) + packed


def siemens_text(r: random.Random, told: bool = False) -> bytes:
    """The series header with the protocol's text."""
    file = r.choice(
        [
            "tfl",
            "ep2d_bold",
            "ep2d_diff",
            "tse_vfl",
            "gre_field_mapping",
            "gre",
            "tse",
            "resolve",
            "b1map",
            "haste",
            "ep2d_se",
            "fairest",
        ]
    )
    lines = [
        "### ASCCONV BEGIN ###",
        f'tSequenceFileName = ""%SiemensSeq%\\{file}""',
        f'tProtocolName = ""{r.choice(["rescued_name", "t1"])}""',
        f"sSliceArray.ucMode = 0x{r.choice([1, 2, 4])}",
        f"lDelayTimeInTR = {r.choice([0, 500000])}",
        f"alTI[0] = {r.choice([800000, 900000])}",
        *([f"alTI[1] = {r.choice([2500000, 0])}"] if r.random() < 0.4 else []),
        f"lContrasts = {r.choice([1, 4])}",
        *([f"lInvContrasts = {r.choice([1, 2])}"] if r.random() < 0.3 else []),
        "### ASCCONV END ###",
        "",
    ]
    if told:
        lines = [lines[0], *protocol_lines(r), *lines[-2:]]
    out = b"SV10\4\3\2\1" + struct.pack("<II", 2, 77)
    for name, items in (("Other", [b"1.5\0"]), ("MrPhoenixProtocol", ["\n".join(lines).encode()])):
        out += name.encode().ljust(64, b"\0") + struct.pack(
            "<I4sIII", 1, b"UN\0\0", 0, len(items), 77
        )
        for item in items:
            out += struct.pack("<IIII", len(item), len(item), 77, len(item))
            out += item.ljust((len(item) + 3) // 4 * 4, b"\0")
    return out


def series(r: random.Random, study: dict, n: int, plain: bool = False) -> list[File]:
    """The files of one series."""
    maker = study["maker"]
    siemens, ge, philips = (maker.startswith(m) for m in ("SIEMENS", "GE", "Philips"))
    slices, volumes = r.choice([1, 2, 3, 4, 5, 7, 10]), r.choice([1, 1, 1, 2, 3, 5])
    if plain:
        slices, volumes = 10, 1
    kind = "MR" if plain else r.choice(["MR"] * 6 + ["CT", "CT", "PT", ""])
    across, down = directions(r)
    normal = np.cross(across, down)
    y, x = r.choice([(4, 6), (8, 8), (5, 4)])
    spacing = [r.uniform(0.5, 3), r.uniform(0.5, 3), r.uniform(1, 5)]
    origin = np.array([r.uniform(-90, 90) for _ in range(3)])
    step = normal * spacing[2] * r.choice([1, -1])
    tilted = kind == "CT" and r.random() < 0.5
    if tilted:  # the bed moves aslant to the slices' plane
        slant = r.choice([1, -1]) * np.tan(np.radians(r.uniform(3, 28))) * spacing[2]
        step = (
            step
            + slant * np.array(down)
            + (r.random() < 0.1 and not study["clean"]) * 0.7 * slant * np.array(across)
        )
    places = np.arange(slices, dtype=float)
    irregular = not plain and not study["clean"] and slices > 2 and r.random() < 0.12
    if irregular:
        places = np.sort(places + np.array([r.choice([0, 0, 0.4, 1.5]) for _ in places]).cumsum())
    order = [(v, s) for v in range(volumes) for s in range(slices)]
    how = (
        "volumes"
        if plain
        else r.choice(
            ["volumes"] * 5 + ["slices", "slices", "backwards", "interleaved", "mixed", "none"]
        )
    )
    if how == "slices":
        order.sort(key=lambda o: (o[1], o[0]))
    elif how == "backwards":
        order.sort(key=lambda o: (o[0], -o[1]))
    elif how == "interleaved":
        order.sort(key=lambda o: (o[0], o[1] % 2, o[1]))
    elif how == "mixed":
        r.shuffle(order)
    if not plain and not study["clean"] and len(order) > 3 and r.random() < 0.08:  # one is missing
        order.pop(r.randrange(len(order)))
    diffusion = not plain and volumes > 1 and kind == "MR" and r.random() < 0.5
    weights = [
        0 if v == 0 or r.random() < 0.2 else r.choice([700, 1000, 2000]) for v in range(volumes)
    ]
    turns = [np.array([r.gauss(0, 1) for _ in range(3)]) for _ in range(volumes)]
    turns = [t / np.linalg.norm(t) if r.random() < 0.9 else 0 * t for t in turns]
    scales = not plain and r.random() < (0.5 if philips or kind == "PT" else 0.1)
    signed, bits = r.choice([0, 1]), r.choice([12, 16, 16])
    three_d = r.random() < 0.3
    comment = r.random() < 0.2
    regions = not plain and r.random() < 0.05
    ti, tr = r.choice([0, 800]), r.choice([2000, 9.5, 0])
    protocol = r.choice(["t1_mprage", "ep2d bold/rest", "Caf\xe9 [DTI]", "", "AX T2 FLAIR"])
    sequence = r.choice(["*tfl3d1", "ep_b1000", "_fl2d1", "epfid2d1_64", "*tir2d1", ""])
    image_type = r.choice(
        [
            "ORIGINAL\\PRIMARY\\M\\ND",
            "ORIGINAL\\PRIMARY\\M_FFE\\M\\FFE",
            "DERIVED\\PRIMARY\\ADC",
            "ORIGINAL\\PRIMARY\\P\\ND",
        ]
    )
    private = siemens_text(r, study["tell"]) if siemens and r.random() < 0.6 else b""
    block = protocol_ge(r, slices) if ge and r.random() < 0.8 else b""
    mosaic = not plain and siemens and kind == "MR" and slices > 1 and r.random() < 0.3
    tilt_told = r.random() < 0.7
    epi = r.random() < 0.5
    version = {
        "S": ["syngo MR B17", "syngo MR E11", "syngo MR XA30"],
        "G": [
            "27\\LX\\MR Software release:RX27.0_R02_1831.a",
            "28\\LX\\MR29.1_EA_2039.g",
            "30\\LX\\SIGNA_LX1.MR30.0_R01_2236.d",
            "DV24",
        ],
    }.get(maker[0], ["5.1.7", "V6"])
    software = r.choice(version)
    began = r.choice([101010.0, 235950.0, 80000.0])
    files = []
    study["about"].append(
        f"series {n}: {maker.split()[0]} {kind or 'no modality'}, {slices} slices, {volumes} volumes, order {how}"
        + ", one missing" * (len(order) < slices * volumes)
        + ", uneven" * irregular
        + ", tilted" * tilted
        + ", scales" * scales
        + ", mosaic" * mosaic
        + ", diffusion" * diffusion
        + ", 12 bits" * (bits == 12)
        + ", 3D" * three_d
    )
    for k, (v, s) in enumerate(order):
        f = File(r)
        if mosaic and s:
            continue
        at = origin + step * places[s]
        rng = np.random.default_rng([study["seed"], n, v, s])
        top = 4000 if bits == 12 else 30000
        tiles = int(np.ceil(np.sqrt(slices))) if mosaic else 1
        low = -2000 if signed and bits == 12 else 0
        top = 2000 if low else top
        pixels = rng.integers(low, top, (y * tiles, x * tiles)).astype("<i2" if signed else "<u2")
        f.uid = f"1.2.{study['seed']}.{n}.{k}"
        seconds = began + v * 2.5 + (s % 2 * (slices // 2 + 1) + s // 2) * 0.1
        if seconds % 100 >= 60:
            seconds += 40
        f.set(0x00080008, b"CS", image_type)
        f.set(0x00080020, b"DA", "20240102")
        f.set(0x00080022, b"DA", "20240102")
        f.set(0x00080030, b"TM", "101010")
        f.set(0x00080032, b"TM", f"{seconds:013.6f}")
        if kind:
            f.set(0x00080060, b"CS", kind)
        f.set(0x00080070, b"LO", maker)
        f.set(0x0008103E, b"LO", r.choice(["desc", "desc"]) + str(n))
        f.set(0x00100010, b"PN", "Made^Up")
        f.set(0x00180020, b"CS", study["scanning"])
        f.set(0x00180021, b"CS", study["variant"])
        f.set(0x00180023, b"CS", "3D" if three_d else "2D")
        f.set(0x00180024, b"SH", sequence)
        f.set(0x00180050, b"DS", number(spacing[2]))
        f.set(0x00180080, b"DS", str(tr))
        f.set(0x00180081, b"DS", "3.5")
        f.set(0x00180082, b"DS", str(ti))
        f.set(0x00180086, b"IS", "1")
        if r.random() < 0.97:
            f.set(0x00180088, b"DS", number(spacing[2]))
        f.set(0x00181020, b"LO", software)
        f.set(0x00181030, b"LO", protocol)
        f.set(0x00181250, b"SH", "HE1-4")
        f.set(0x00181312, b"CS", study["encoding"])
        f.set(0x00181314, b"DS", "15")
        f.set(0x00185100, b"CS", study["lying"])
        f.set(0x0020000D, b"UI", f"1.2.{study['seed']}")
        f.set(0x0020000E, b"UI", f"1.2.{study['seed']}.{n}")
        f.set(0x00200011, b"IS", str(n))
        f.set(0x00200012, b"IS", str(v + 1))
        if how != "none":
            f.set(0x00200013, b"IS", str(k + 1))
        f.set(0x00200032, b"DS", text(list(at)))
        f.set(0x00200037, b"DS", text([*across, *down]))
        f.set(0x00280002, b"US", 1)
        f.set(0x00280004, b"CS", "MONOCHROME2")
        f.set(0x00280010, b"US", y * tiles)
        f.set(0x00280011, b"US", x * tiles)
        f.set(0x00280030, b"DS", text([spacing[1], spacing[0]]))
        f.set(0x00280100, b"US", 16)
        f.set(0x00280101, b"US", bits)
        f.set(0x00280103, b"US", signed)
        slope = [1.0, 0.0]
        if scales:
            slope = [0.5 + r.random(), r.choice([0.0, 0.0, -r.uniform(1, 9)])]
            f.set(0x00281052, b"DS", number(slope[1]))
            f.set(0x00281053, b"DS", number(slope[0]))
        if comment:
            f.set(0x00204000, b"LT", "Scale Factor: 1.500")
        if tilted and tilt_told:
            f.set(0x00181120, b"DS", number(float(np.degrees(np.arctan2(slant, spacing[2])))))
        if tilted and r.random() < 0.01:
            f.set(0x00280120, b"US", 0)
        if kind == "PT":
            f.set(0x00541300, b"DS", str(1000 * v + 10))
            f.set(0x00181242, b"IS", str(r.choice([1000, 1000, 2000])))
            f.set(0x00541321, b"DS", number(1 + v / 10))
        if siemens:
            if private:
                f.set(0x00290010, b"LO", "SIEMENS CSA HEADER")
                f.set(0x00291020, b"OB", private)
            f.set(0x00190010, b"LO", "SIEMENS MR HEADER")
            if diffusion:
                f.set(0x0019100C, b"IS", str(weights[v]))
                if weights[v]:
                    f.set(0x0019100E, b"FD", [float(t) for t in turns[v]])
            if mosaic:
                f.set(0x0019100A, b"US", slices)
                f.set(0x00291010, b"OB", csa_of([float(q) for q in normal], slices))
                f.set(0x00290010, b"LO", "SIEMENS CSA HEADER")
        if ge:
            f.set(0x00190010, b"LO", "GEMS_ACQU_01")
            f.set(0x00210010, b"LO", "GEMS_RELA_01")
            f.set(0x0019109C, b"LO", r.choice(["epi", "epi"]))
            f.set(0x0021104F, b"SS", study["told"](slices, volumes))
            f.set(0x0021105E, b"DS", number(v * 2.0 + s * 0.1))
            f.set(0x00201002, b"IS", str(study["told"](slices, volumes)))
            f.set(0x001910A2, b"SL" if r.random() < 0.0 else b"DS", str(v + 1))
            if block:
                f.set(0x00250010, b"LO", "GEMS_SERS_01")
                f.set(0x0025101B, b"OB", block)
            if diffusion:
                f.set(0x00430010, b"LO", "GEMS_PARM_01")
                f.set(0x00431039, b"IS", f"{weights[v]}\\8\\0\\0")
                for i in range(3):
                    f.set(0x001910BB + i, b"DS", number(float(turns[v][i])))
                f.set(0x001910E0, b"DS", study["directions"])
        if philips:
            f.set(0x20010010, b"LO", "Philips Imaging DD 001")
            f.set(0x20050010, b"LO", "Philips MR Imaging DD 001")
            if scales or study["philips"]:
                f.set(0x2005100E, b"FL", 0.01 + (r.random() if scales else 0.3))
            f.set(0x2001100A, b"IS", str(s + 1))
            f.set(0x00200100, b"IS", str(v + 1))
            if diffusion:
                f.set(0x20011003, b"FL", float(weights[v]))
                for i in range(3):
                    f.set(0x200510B0 + i, b"FL", float(turns[v][i]))
        if maker[0] in "TCUMHB" and diffusion:
            f.set(0x00189087, b"FD", float(weights[v]))
            if weights[v]:
                f.set(0x00189089, b"FD", [float(t) for t in turns[v]])
        if epi:
            f.set(0x00180022, b"CS", "EPI_GEMS" if ge else "EP")
        if regions:
            f.set(0x60000010, b"US", y)
            f.set(0x60000011, b"US", x)
            f.set(0x60000040, b"CS", "G")
            f.set(0x60000050, b"SS", [1, 1])
            f.set(0x60000100, b"US", 1)
            f.set(0x60000102, b"US", 0)
            f.set(
                0x60003000, b"OW", rng.integers(0, 256, (y * x + 15) // 16 * 2, np.uint8).tobytes()
            )
        f.set(0x7FE00010, b"OW", pixels.tobytes())
        files.append(f)
        if not plain and r.random() < 0.01:
            files.append(f)
            study["about"][-1] += ", one twice"
    return files


def frames_file(r: random.Random, study: dict, n: int) -> File:
    """A multi-frame file in the folder of the others."""
    f = File(r)
    w = f.w
    frames = r.choice([4, 6, 8])
    for tag, vr, value in (
        (0x00080008, b"CS", "ORIGINAL\\PRIMARY\\M\\ND"),
        (0x00080060, b"CS", "MR"),
        (0x00080070, b"LO", study["maker"]),
        (0x00180050, b"DS", "2"),
        (0x00180081, b"DS", "3.5"),
        (0x00181030, b"LO", "frames"),
        (0x00185100, b"CS", "HFS"),
        (0x0020000D, b"UI", f"1.2.{study['seed']}"),
        (0x0020000E, b"UI", f"1.2.{study['seed']}.{n}"),
        (0x00200011, b"IS", str(n)),
        (0x00200013, b"IS", "1"),
        (0x00200037, b"DS", "1\\0\\0\\0\\1\\0"),
        (0x00280002, b"US", 1),
        (0x00280004, b"CS", "MONOCHROME2"),
        (0x00280008, b"IS", str(frames)),
        (0x00280010, b"US", 4),
        (0x00280011, b"US", 4),
        (0x00280030, b"DS", "1\\1"),
        (0x00280100, b"US", 16),
        (0x00280101, b"US", 16),
        (0x00280103, b"US", 0),
    ):
        f.set(tag, vr, value)
    places = list(range(frames))
    r.shuffle(places)
    items = []
    e = w.element
    for z in places:
        inner = e(0x0020, 0x9057, b"UL", w.number(b"UL", z + 1))
        inner += e(0x0020, 0x9157, b"UL", w.number(b"UL", 1, z + 1))
        item = w.sequence(0x0020, 0x9111, [inner])
        item += w.sequence(
            0x0020, 0x9113, [e(0x0020, 0x0032, b"DS", text([0, 0, 2.0 * z]).encode())]
        )
        items.append(item)
    f.set(0x52009230, b"SQ", items)
    rng = np.random.default_rng([study["seed"], n])
    f.set(0x7FE00010, b"OW", rng.integers(0, 60000, (frames, 4, 4)).astype("<u2").tobytes())
    return f


def folder(at: Path, i: int, seed: int, clean: bool, told: bool = False) -> str:
    """Makes a folder; what is in it."""
    r = random.Random(seed * 1_000_003 + i)
    study = {
        "seed": seed * 100_000 + i,
        "about": [],
        "clean": clean,
        "tell": told,
        "maker": r.choice(MAKERS[:3] * 4 + MAKERS),
        "scanning": r.choice(["EP\\GR", "EP\\SE", "GR\\IR", "SE", "EP\\RM"]),
        "variant": r.choice(["SK", "SP\\MP", "SS", "SK\\SP"]),
        "encoding": r.choice(["ROW", "COL", "COL"]),
        "lying": r.choice(["HFS", "HFS", "FFS", "HFP", ""]),
        "directions": r.choice(["0", "6"]),
        "philips": r.random() < 0.7,
        "told": r.choice([lambda s, v: s, lambda s, v: s, lambda s, v: s * v, lambda s, v: 1]),
    }
    if clean:
        study["told"] = lambda s, v: s
    files = []
    numbers = r.sample(range(1, 40), r.choice([1, 1, 2, 3]))
    for n in numbers:
        its = series(r, study, n)
        if told:
            tell(r, its, study["maker"])
        if r.random() < 0.5 and its and not clean:
            key, (tag, vr, _, other) = r.choice(list(KEYS.items()))
            study["about"][-1] += f", another {key}"
            changed = r.sample(its, max(1, len(its) // r.choice([2, 2, 3, 5])))
            for f in changed:
                if other or vr != b"US":
                    f.set(tag, vr, other)
        files += its
    if r.random() < 0.1:
        files.append(frames_file(r, study, 50))
        study["about"].append("a multi-frame file")
    at.mkdir(parents=True)
    names = r.sample(range(1000), len(files))
    for k, (f, name) in enumerate(zip(files, names, strict=True)):
        f.write(at / f"{name:03d}.dcm", f.uid or f"1.2.{study['seed']}.{k}")
    return "; ".join(study["about"])


def damage(at: Path, r: random.Random) -> None:
    """Changes some bytes of some files: numbers, lengths, tags."""
    files = sorted(at.glob("*.dcm"))
    for path in r.sample(files, max(1, len(files) // 2) if files else 0):
        data = bytearray(path.read_bytes())
        for _ in range(r.randint(1, 6)):
            k = r.randrange(132, len(data))
            digits = [i for i in range(k, min(k + 400, len(data))) if 48 <= data[i] < 58]
            if digits and r.random() < 0.7:  # another number
                data[r.choice(digits)] = r.choice(b"0123456789-.eE")
            else:
                data[k] = r.choice([0, 255, r.randrange(256), data[k] ^ 1 << r.randrange(8)])
        path.write_bytes(bytes(data))


def keys(out: Path) -> None:
    """One folder for each key and maker."""
    for maker in MAKERS[:3]:
        for key, (tag, vr, one, other) in KEYS.items():
            r = random.Random(f"{maker} {key}")
            study = {
                "seed": 7, "about": [], "clean": True, "maker": maker, "scanning": "GR", "variant": "SP", "encoding": "COL",
                "lying": "HFS", "directions": "6", "philips": True, "told": lambda s, v: s,
            }  # fmt: skip
            files = series(r, study, 5, plain=True)
            at = out / f"{maker.split()[0]}, {key}"
            at.mkdir(parents=True)
            for k, f in enumerate(files):
                f.set(0x00080008, b"CS", "ORIGINAL\\PRIMARY\\M\\ND")
                f.set(0x00181030, b"LO", "t1_mpr")
                if one or key == "no protocol":
                    f.set(tag, vr, one if k < 5 else other)
                elif k >= 5:
                    f.set(tag, vr, other)
                f.write(at / f"{k:03d}.dcm", f"1.2.7.{k}")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--keys", action="store_true")
    ap.add_argument("--damaged", action="store_true", help="some bytes of some files changed")
    ap.add_argument("--clean", action="store_true", help="series without contradictions")
    ap.add_argument("--told", action="store_true", help="with what scanners tell beside an image")
    args = ap.parse_args()
    if args.keys:
        keys(args.folder)
        return
    args.folder.mkdir(parents=True, exist_ok=True)
    with open(args.folder / "about.txt", "w") as about:
        for i in range(args.count):
            print(
                f"{i:05d}",
                folder(args.folder / f"{i:05d}", i, args.seed, args.clean, args.told),
                file=about,
            )


if __name__ == "__main__":
    main()
