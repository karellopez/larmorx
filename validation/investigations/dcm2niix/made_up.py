# SPDX-License-Identifier: Apache-2.0
"""Make DICOM files that no scanner made, to compare the header readers on every element.

    python -P made_up.py <folder> [--count N] [--seed S]            made from nothing
    python -P made_up.py <folder> --changed <files' folder> [...]   real headers, damaged

Made from nothing: random files of every maker and transfer syntax (explicit and implicit little
endian, explicit big endian, a bare data set without the preamble), each with some of the elements
the reader knows (``crates/larmorx-dcm2niix/src/tags.rs``), their values drawn from numbers, the words
the reader looks for and nothing at all; a third are multi-frame files with dimension indices, some
with private blocks moved as an archive moves them. Damaged: the first 300,000 bytes of real files
with bytes changed, lengths changed, elements cut out or repeated. The same seed gives the same
files.
"""

from __future__ import annotations

import argparse
import random
import re
import struct
from pathlib import Path

CRATE = Path(__file__).resolve().parents[3] / "crates/larmorx-dcm2niix"
TAGS = CRATE / "src/tags.rs"
MAKERS = [
    "SIEMENS",
    "Siemens Healthineers",
    "GE MEDICAL SYSTEMS",
    "Philips Medical Systems",
    "TOSHIBA",
    "UIH",
    "Bruker BioSpin",
    "Hitachi",
    "Canon Medical",
    "Mediso",
    "MR Solutions",
    "Hyperfine",
    "CPS",
    "Unknown Co",
    "",
]
WORDS = [
    "ORIGINAL\\PRIMARY\\M\\ND\\MOSAIC",
    "DERIVED\\PRIMARY\\DIFFUSION\\ADC\\X",
    "ORIGINAL\\PRIMARY\\P\\ND",
    "ORIGINAL\\PRIMARY\\PHASE MAP\\FFE",
    "ORIGINAL\\PRIMARY\\B0\\MAP",
    "ORIGINAL\\PRIMARY\\R_\\REAL\\I",
    "YES",
    "NO",
    "NONE",
    "RF",
    "GRADIENT",
    "RF_AND_GRADIENT",
    "INV",
    "DIRECTIONAL",
    "BMATRIX",
    "ISOTROPIC",
    "MR",
    "CT",
    "PT",
    "CR",
    "US",
    "REAL",
    "PHASE",
    "MAGNITUDE",
    "IMAGINARY",
    "ROW",
    "COL",
    "M",
    "F",
    "O",
    "3D",
    "2D",
    "EP\\SE",
    "IR",
    "GR",
    "epi",
    "epi2",
    "epiRT",
    "epi_pepolar",
    "b0map",
    "EPI",
    "EPI2",
    "B0map",
    "p2s4",
    "p2",
    "s3",
    "p2 s4",
    "F:2S",
    "X_4_1_1_1_1_160_1_1_1_1_1_277",
    "29_1_1_1_1_1_7_1",
    "H12",
    "HEA;HEP",
    "C:A32",
    "PFF",
    "FS\\PFF",
    "MEDCOM_RESAMPLED",
    "PALETTE_COLOR",
    "MONOCHROME2",
    "QUADRUPED",
    "DICOMANON 1",
    "MATLAB IPT",
    "XA10A",
    "XA31",
    "XA60",
    "syngo MR E11",
    "oasis",
    "LABEL",
    "CONTROL",
    "PSEUDOCONTINUOUS",
    "CONTINUOUS",
    "PULSED",
    "3D continuous",
    "3D pulsed continuous",
    "CS_SENSE_AI",
    "none",
    "0.75\\High",
    "TRANSVERSAL",
    "SAGITTAL",
    "CORONAL",
    "OFF_RESONANCE",
    "ON_RESONANCE",
    "LINEAR",
    "REVERSE_LINEAR",
    "PHASE",
    "FREQUENCY",
    "SLICE_SELECT",
    "COMBINATION",
    "DIFFUSION",
    "PERFUSION",
    "fldyn3d1",
    "fl2d1",
    "AAHScout",
    "gre_fsp",
    "b1map",
    "b=1000(0.5,-0.5,0.7)",
    "Scale Factor: 1.5",
    "Premier",
    "SIGNA UHP",
    "SIGNA 7.0T",
    "MR750",
    "GEIIS",
    "20201231",
    "19000101",
    "101500.250",
    "20201231101500.25",
    "1.2.840.10008.5.1.4.1.1.4",
    "1.2.840.10008.5.1.4.1.1.66.4",
    "1.2.840.10008.5.1.4.1.1.66",
    "1.3.46.670589.11.0.0.12.1",
    "1.2.840.10008.5.1.4.1.1.11.1",
    "a long description of more than sixty-four characters, cut_at_the_end_of_its_room__",
    "0.5\\0.25\\7",
    "960.5\\400\\17.9108\\0\\-9999",
    "1\\0\\0\\0\\1\\0",
    "0\\1\\0\\0\\0\\-1",
    "-100.5\\-120\\30.25",
    "-10.5 \\-20 \\30.25",
    "0.5 \\0.75",
    "1\\\\2",
    "[nii] a series (1) name",
    "1000000750\\8\\0\\0",
    "0",
    "1",
    "2",
    "3",
    "16",
    "256",
    "-5",
    "1.5",
    "2000",
    "0.72",
    "1e3",
    " 12 ",
    "12abc",
    "nan",
    "inf",
]
SYNTAXES = {
    "1.2.840.10008.1.2.1": "<e",
    "1.2.840.10008.1.2": "<i",
    "1.2.840.10008.1.2.2": ">e",
}
OTHERS = [
    "1.2.840.10008.1.2.4.50",
    "1.2.840.10008.1.2.4.51",
    "1.2.840.10008.1.2.4.57",
    "1.2.840.10008.1.2.4.70",
    "1.2.840.10008.1.2.4.80",
    "1.3.46.670589.33.1.4.1",
    "1.2.840.10008.1.2.4.90",
    "1.2.840.10008.1.2.1.99",
    "1.2.840.10008.1.2.4.201",
    "1.2.840.10008.1.2.5",
    "1.2.3.4",
    "",
    "",
]
CREATORS = {
    0x0019: ["SIEMENS MR HEADER", "GEMS_ACQU_01"],
    0x0021: ["SIEMENS MR SDS 01", "SIEMENS MR SDI 02", "GEMS_RELA_01"],
    0x0025: ["GEMS_SERS_01"],
    0x0029: ["SIEMENS CSA HEADER"],
    0x0043: ["GEMS_PARM_01"],
    0x0051: ["SIEMENS MR HEADER"],
    0x0065: ["Image Private Header"],
    0x2001: ["Philips Imaging DD 001", "Philips Imaging DD 002"],
    0x2005: ["Philips MR Imaging DD 001", "Philips MR Imaging DD 005"],
}
LONG = {b"OB", b"OW", b"UN", b"UT", b"OF", b"OD"}


def fitting() -> dict[tuple[int, int], list[str]]:
    """The values that mean something to an element (the golden test's own list)."""
    found = {}
    for line in (CRATE / "tests/shared/words.txt").read_text("utf-8").splitlines():
        if not line.startswith("#"):
            name, _, values = line.partition(" ")
            group, element = name.split(",")
            found[int(group, 16), int(element, 16)] = values.split("|")
    return found


FITTING = fitting()


class Writer:
    """Elements in one byte order and form."""

    def __init__(self, order: str, explicit: bool, r: random.Random) -> None:
        self.order, self.explicit, self.r = order, explicit, r

    def head(self, group: int, element: int, vr: bytes, length: int) -> bytes:
        tag = struct.pack(self.order + "HH", group, element)
        if not self.explicit or group == 0xFFFE:
            return tag + struct.pack(self.order + "I", length)
        if vr in LONG or vr == b"SQ":
            return tag + vr + b"\0\0" + struct.pack(self.order + "I", length)
        return tag + vr + struct.pack(self.order + "H", length & 0xFFFF)

    def element(self, group: int, element: int, vr: bytes, value: bytes) -> bytes:
        if len(value) % 2 and self.r.random() < 0.97:
            value += b"\0" if vr in (b"UI", b"OB") else b" "
        return self.head(group, element, vr, len(value)) + value

    def number(self, vr: bytes, *values: float) -> bytes:
        code = {b"US": "H", b"SS": "h", b"UL": "I", b"SL": "i", b"FL": "f", b"FD": "d"}[vr]
        return struct.pack(f"{self.order}{len(values)}{code}", *values)

    def sequence(self, group: int, element: int, items: list[bytes]) -> bytes:
        """Items of told or untold length."""
        told = self.r.random() < 0.5
        body = b""
        for item in items:
            if self.r.random() < 0.5:
                body += self.head(0xFFFE, 0xE000, b"", len(item)) + item
            else:
                body += self.head(0xFFFE, 0xE000, b"", 0xFFFFFFFF) + item
                body += self.head(0xFFFE, 0xE00D, b"", 0)
        if told:
            return self.head(group, element, b"SQ", len(body)) + body
        end = self.head(0xFFFE, 0xE0DD, b"", 0)
        return self.head(group, element, b"SQ", 0xFFFFFFFF) + body + end

    def random_value(self) -> tuple[bytes, bytes]:
        r = self.r
        kind = r.random()
        if kind < 0.07:
            return r.choice([b"DS", b"US", b"CS", b"LO", b"UN"]), b""
        if kind < 0.45:
            return r.choice([b"CS", b"LO", b"DS", b"IS", b"SH", b"UI"]), r.choice(WORDS).encode()
        if kind < 0.6:
            n = r.choice([1, 1, 2, 3, 6])
            text = "\\".join(f"{r.uniform(-200, 2000):.{r.randrange(5)}f}" for _ in range(n))
            return r.choice([b"DS", b"IS"]), text.encode()
        vr = r.choice([b"US", b"SS", b"UL", b"SL", b"FL", b"FD", b"FD"])
        n = r.choice([1, 1, 1, 2, 3, 4])
        whole = {b"US": (0, 700), b"SS": (-300, 300), b"UL": (0, 70000), b"SL": (-9, 70000)}
        if vr in whole:
            values = [
                r.randint(*whole[vr]) if r.random() < 0.5 else r.randint(0, 3) for _ in range(n)
            ]
        else:
            values = [
                r.choice([0.0, 1.0, -0.5, 0.7, 1000.0, r.uniform(-3, 3000)]) for _ in range(n)
            ]
        return vr, self.number(vr, *values)


def csa(r: random.Random) -> bytes:
    """A Siemens image header with some of the tags the reader knows."""
    names = [
        "ImageHistory",
        "ICE_Dims",
        "NumberOfImagesInMosaic",
        "B_value",
        "DiffusionGradientDirection",
        "SliceNormalVector",
        "SliceMeasurementDuration",
        "BandwidthPerPixelPhaseEncode",
        "ImaRelTablePosition",
        "MosaicRefAcqTimes",
        "ProtocolSliceNumber",
        "PhaseEncodingDirectionPositive",
        "Other",
    ]
    chosen = r.sample(names, r.randint(1, len(names)))
    out = b"SV10\4\3\2\1" + struct.pack("<II", len(chosen), 77)
    for name in chosen:
        count = r.choice([0, 1, 3, 6, 6, 12, 24])
        items = []
        for i in range(count):
            text = r.choice(
                ["", f"{r.uniform(-1, 1):.8f}", f"{r.choice([0, 0.5, 1, i]) * 97.5:.4f}"]
            )
            if name == "ImageHistory" and r.random() < 0.3:
                text = "CC:ComplexAdd"
            if name == "ICE_Dims":
                text = r.choice(["X_1_1_1_1_1", "29_1_1_1_1_1_7_1"])
            items.append(text.encode() + b"\0" if text else b"")
        out += name.encode().ljust(64, b"\0") + struct.pack(
            "<I4sIII", count, b"FD\0\0", 4, count, 77
        )
        for item in items:
            out += struct.pack("<IIII", len(item), len(item), 77, len(item))
            out += item.ljust((len(item) + 3) // 4 * 4, b"\0")
    return out[: r.randrange(40, len(out))] if r.random() < 0.05 and len(out) > 41 else out


def frames(w: Writer, r: random.Random) -> tuple[list[tuple[int, bytes]], int]:
    """The per-frame groups of a multi-frame file."""
    slices, volumes = r.randint(1, 5), r.randint(1, 4)
    order = [(s, v) for v in range(volumes) for s in range(slices)]
    if r.random() < 0.5:
        r.shuffle(order)
    philips = r.random() < 0.5
    swapped, short = r.random() < 0.4, r.random() < 0.05
    items = []
    for s, v in order[: len(order) - short]:
        index = [v + 1, s + 1] if swapped else [s + 1, v + 1]
        index = [1] * r.choice([0, 0, 1]) + index
        inner = w.element(0x0020, 0x9057, b"UL", w.number(b"UL", s + 1))
        if r.random() < 0.9:
            inner += w.element(0x0020, 0x9128, b"UL", w.number(b"UL", v + 1))
        inner += w.element(0x0020, 0x9157, b"UL", w.number(b"UL", *index))
        where = f"{-100.5}\\{-90.25}\\{3.3 * s}".encode()
        place = w.sequence(0x0020, 0x9113, [w.element(0x0020, 0x0032, b"DS", where)])
        item = place + w.sequence(0x0020, 0x9111, [inner])
        if r.random() < 0.8:
            direction = w.number(b"FD", *(r.choice([0.0, 0.6, -0.8]) for _ in range(3)))
            b = w.element(0x0018, 0x9087, b"FD", w.number(b"FD", r.choice([0.0, 1000.0])))
            b += w.element(0x0018, 0x9075, b"CS", r.choice([b"DIRECTIONAL", b"NONE", b"ISOTROPIC"]))
            b += w.sequence(0x0018, 0x9076, [w.element(0x0018, 0x9089, b"FD", direction)])
            item += w.sequence(0x0018, 0x9117, [b])
        te = w.element(0x0018, 0x9082, b"FD", w.number(b"FD", 10.0 * (1 + v)))
        item += w.sequence(0x0018, 0x9114, [te])
        if philips:
            private = w.element(0x0018, 0x0081, b"DS", str(10.0 * (1 + v % 2)).encode())
            private += w.element(0x2001, 0x100A, b"IS", str(s + 1).encode())
            private += w.element(0x2005, 0x10A0, b"FL", w.number(b"FL", 2.0 * v))
            item += w.sequence(0x2005, 0x140F, [private])
        items.append(item)
    count = len(items) if r.random() < 0.95 else r.randint(0, 9)
    return [(0x52009230, w.sequence(0x5200, 0x9230, items))], count


def tags() -> list[tuple[int, int]]:
    found = re.findall(r"tag\(0x(\w{4}), 0x(\w{4})\);", TAGS.read_text("utf-8"))
    pairs = [(int(g, 16), int(e, 16)) for g, e in found]
    return [p for p in pairs if p[0] not in (0x0001, 0x0002, 0xFFFE, 0x7FE0, 0x5600, 0x5400)]


def made(r: random.Random, known: list[tuple[int, int]]) -> bytes:
    syntax = r.choice(list(SYNTAXES))
    order, form = SYNTAXES[syntax]
    bare = r.random() < 0.1
    if bare:
        order, form = "<", r.choice("ei")
    w = Writer(order, form == "e", r)
    maker = r.choice(MAKERS).encode()
    elements = [
        (0x00080008, w.element(0x0008, 0x0008, b"CS", r.choice(WORDS[:6]).encode())),
        (0x00080070, w.element(0x0008, 0x0070, b"LO", maker)),
        (0x00280010, w.element(0x0028, 0x0010, b"US", w.number(b"US", r.choice([4, 6, 12])))),
        (0x00280011, w.element(0x0028, 0x0011, b"US", w.number(b"US", r.choice([4, 6, 12])))),
        (0x00280030, w.element(0x0028, 0x0030, b"DS", b"2.5\\2.25")),
        (0x00200032, w.element(0x0020, 0x0032, b"DS", b"-10\\-20.5\\30")),
        (
            0x00200037,
            w.element(0x0020, 0x0037, b"DS", r.choice([b"1\\0\\0\\0\\1\\0", b"0\\1\\0\\0\\0\\-1"])),
        ),
    ]
    for group, element in r.sample(known, r.randint(3, 45)):
        vr, value = w.random_value()
        if (group, element) in FITTING and r.random() < 0.6:
            vr, value = r.choice([b"CS", b"LO", b"DS"]), r.choice(FITTING[group, element]).encode()
        if (group, element) == (0x0029, 0x1010):
            vr, value = b"OB", csa(r)
        one = w.element(group, element, vr, value)
        if r.random() < 0.05:
            one = w.sequence(group, element, [one, one][: r.randint(0, 2)])
        elements.append(((group << 16) | element, one))
    if r.random() < 0.3:
        more, count = frames(w, r)
        elements += more
        elements.append((0x00280008, w.element(0x0028, 0x0008, b"IS", str(count).encode())))
        if r.random() < 0.7:
            pointer = [struct.pack(order + "HH", 0x0020, e) for e in (0x9057, 0x9128)]
            r.shuffle(pointer)
            items = [w.element(0x0020, 0x9165, b"AT", p) for p in pointer]
            elements.append((0x00209222, w.sequence(0x0020, 0x9222, items)))
    for group, names in CREATORS.items():
        if r.random() < 0.15:
            block = r.choice([0x10, 0x11, 0x12, 0x20])
            creator = w.element(group, block, b"LO", r.choice(names).encode())
            elements.append(((group << 16) | block, creator))
            for g, e in r.sample(known, len(known)):
                if g == group and r.random() < 0.3:
                    vr, value = w.random_value()
                    place = (block << 8) | (e & 0xFF)
                    elements.append(((g << 16) | place, w.element(g, place, vr, value)))
    if r.random() < 0.97:
        elements.sort(key=lambda x: x[0])
    body = b"".join(e for _, e in elements)
    voxels = bytes(r.randrange(256) for _ in range(4 * 4 * 2))
    kind = r.random()
    if kind < 0.9:
        body += w.element(0x7FE0, 0x0010, b"OW", voxels)
    elif kind < 0.95:
        body += w.sequence(0x7FE0, 0x0010, [b"", voxels, voxels][: r.randint(1, 3)])
    elif kind < 0.97:
        body += w.element(0x7FE0, r.choice([8, 9]), b"OF", voxels)
    if bare:
        return body.ljust(256, b"\0") if form == "i" or r.random() < 0.5 else body
    if r.random() < 0.08:
        syntax = r.choice(OTHERS)
    meta = Writer("<", True, r)
    head = meta.element(
        0x0002, 0x0002, b"UI", r.choice(WORDS[-32:-27]).encode() if r.random() < 0.1 else b"1.2.3"
    )
    head += meta.element(0x0002, 0x0003, b"UI", f"1.2.{r.randrange(9999)}".encode())
    head += meta.element(0x0002, 0x0010, b"UI", syntax.encode())
    if r.random() < 0.1:
        head += meta.element(0x0002, 0x0013, b"SH", r.choice([b"MATLAB IPT", b"XA10A SYNGO", b"X"]))
        head += meta.element(0x0002, 0x0016, b"AE", r.choice([b"segami oasis", b"X"]))
    head = meta.element(0x0002, 0x0000, b"UL", struct.pack("<I", len(head))) + head
    return bytes(128) + b"DICM" + head + body


def changed(r: random.Random, data: bytearray) -> bytes:
    """A real header with a few faults."""
    for _ in range(r.randint(1, 12)):
        at = r.randrange(132, max(133, min(len(data), r.choice([600, 4000, 20000, 300000]))))
        kind = r.random()
        if kind < 0.5:
            data[at] = r.choice([0, 1, 2, 32, 255, r.randrange(256)])
        elif kind < 0.7:
            data[at] ^= 1 << r.randrange(8)
        elif kind < 0.85:
            del data[at : at + r.choice([1, 2, 8, 40])]
        else:
            data[at:at] = data[at : at + r.choice([2, 8, 64])]
    return bytes(data)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--changed", nargs="+", type=Path)
    args = ap.parse_args()
    args.folder.mkdir(parents=True, exist_ok=True)
    known = tags()
    real = []
    for root in args.changed or []:
        by_folder = {}
        for p in sorted(root.rglob("*")):
            if p.stat().st_size > 1000 and p.suffix.lower() in (".dcm", "", ".ima") and p.is_file():
                by_folder.setdefault(p.parent, []).append(p)
        real += [group[len(group) // 2] for group in by_folder.values()]
    for i in range(args.count):
        r = random.Random(f"{args.seed}-{i}")
        if real:
            with open(r.choice(real), "rb") as f:
                data = changed(r, bytearray(f.read(300_000)))
        else:
            data = made(r, known)
        (args.folder / f"{i:06d}.dcm").write_bytes(data)


if __name__ == "__main__":
    main()
