# SPDX-License-Identifier: Apache-2.0
"""Folders of made-up Philips PAR/REC and ECAT 7 files, the two kinds dcm2niix reads beside DICOM.

    python -P validation/investigations/dcm2niix/made_foreign.py FOLDER [--count N] [--seed N] [--clean]
        [--damaged] [--kind par|ecat]

Each folder holds one to three scans made from a seed, small ones whose every slice is another picture. A PAR
file has any version (3.0 to 4.2, and some that dcm2niix refuses), any number of slices, dynamic scans, echoes,
cardiac phases, b-values, directions, labels, kinds of image and sequences, its rows in any order, scales
for all or for each slice, angles, names of several words and long ones; ``--clean``: what a scanner writes,
nothing left out or contradicted. An ECAT file has any type and byte order, 1 to 70 frames in its lists, in
any order, some deleted. ``--damaged`` changes some bytes afterwards, or cuts a file.

``rows(par)`` reads a PAR file's rows by itself, for the checks (``check_foreign.py``).
"""

from __future__ import annotations

import argparse
import math
import random
import shutil
import struct
from pathlib import Path

import numpy as np

TEXTS = [
    "phantom", "WIP fMRI rest eyes open run 2", "EPI_asc CLEAR", "T1 3D/TFE, 1mm", "Müller Größe", "Ünal^Ç", "a",
    "", "x" * 49, "y" * 50, "Long_" + "z" * 58, "w" * 70 + " tail of it", "50% *star* \\back", "_ _ a __ b _",
    "one two three four five six", "é", " ".join(["word" * 3] * 5), "k" * 130,
]  # fmt: skip
TOP = """# === DATA DESCRIPTION FILE ======================================================
#
# CAUTION - Investigational device.
# Limited by Federal Law to investigational use.
#
# Dataset name: E:\\Export\\{file}
#
# CLINICAL TRYOUT             Research image export tool     V{version}
#
# === GENERAL INFORMATION ========================================================
#
"""


# Whether some files are such that the program never ends (DCM-113, 117).
ENDLESS = True


def line(key: str, value: object) -> str:
    return f".    {key:<35}:   {value}\n"


class Scan:
    """What a made scan is."""

    def __init__(self, r: random.Random, clean: bool) -> None:
        def some(most: int, often: float) -> int:
            return r.randint(2, most) if r.random() < often else 1

        self.r, self.clean = r, clean
        versions = ["3", "4", "4.1", "4.2", "4.2", "4.2"]
        self.version = r.choice(
            versions if clean else [*versions, "3.0", "4.1", "2.9", "5.0", "4.25"]
        )
        self.v = float(self.version)
        self.slices = some(6, 0.85)
        self.dynamics = some(4, 0.5)
        self.echoes = some(3, 0.25)
        self.cardiac = some(3, 0.15)
        self.labels = 2 if self.v >= 4.2 and r.random() < 0.1 else 1
        self.b_values, self.gradients = 1, 1
        if r.random() < 0.3 and (self.v > 4 or not clean):
            self.b_values, self.gradients = r.choice([(2, 1), (2, 3), (2, 6), (3, 2), (1, 3)])
            if clean:
                self.b_values, self.gradients = 2, r.choice([3, 6])
        named = [[0], [0], [0], [0, 3], [0, 1, 2, 3], [3], [0, 18], [1]]
        self.kinds = r.choice(
            named if clean else [*named, [11], [16, 17], [0, 4], [0, 11], [17], [5, 1]]
        )
        self.sequences = r.choice(
            [[1], [1], [1], [2], [0]] + ([] if clean else [[1, 2], [2, 0, 1]])
        )
        self.x, self.y = r.choice([(4, 4), (6, 4), (5, 7), (8, 8)])
        self.bits = r.choice([16, 16, 16, 8])
        self.orient = r.choice([1, 1, 2, 3])
        turned = r.random() < 0.6
        self.angles = [round(r.uniform(-30, 30), 2) if turned else 0.0 for _ in range(3)]
        self.centre = [round(r.uniform(-60, 60), 3) for _ in range(3)]  # AP, FH, RL
        self.mm = [r.choice([1.0, 2.5, 3.75]), r.choice([1.0, 2.5, 3.75])]
        self.thick, self.gap = r.choice([(3.0, 0.0), (6.0, 2.0), (2.5, 0.25)])
        self.tr = r.choice([2000.0, 9.816, 34481.42, 3000.5])
        self.te = r.choice([30.0, 4.6, 1.42])
        self.scales = r.choice(["one", "one", "one", "volume", "slice", "kind"])
        # The order of the slices' positions: up or down the axis.
        self.down = r.random() < 0.5
        self.changes: set[str] = set()
        if not clean:
            odd = [
                "no heading", "less slices", "more slices", "other counts", "lost rows", "cut", "no centre", "part", "moved",
                "other order", "size differs", "no version", "zero echo", "slices from 0", "slices from 5", "dynamics from 0",
                "capital", "several directions", "blank lines", "crlf", "no TR", "triggers", "wrong orient",
                "no voxels", "short voxels", "nan", "two TR", "mixes", "long line",
            ]  # fmt: skip
            self.changes = {c for c in odd if r.random() < 0.06}
            if ENDLESS and r.random() < 0.003:
                self.changes.add("zero byte")  # (the program never ends)

    def turn(self) -> np.ndarray:
        """Columns, rows and slices along L, P and H, as dicm2nii's authors found them."""
        ap, fh, rl = (math.radians(a) for a in self.angles)
        c, s = math.cos, math.sin
        x = np.array([[1, 0, 0], [0, c(rl), -s(rl)], [0, s(rl), c(rl)]])
        y = np.array([[c(ap), 0, s(ap)], [0, 1, 0], [-s(ap), 0, c(ap)]])
        z = np.array([[c(fh), -s(fh), 0], [s(fh), c(fh), 0], [0, 0, 1]])
        m = x @ y @ z
        if self.orient == 2:
            return np.stack([m[:, 1], -m[:, 2], -m[:, 0]], 1)
        if self.orient == 3:
            return np.stack([m[:, 0], -m[:, 2], m[:, 1]], 1)
        return m

    def position(self, k: int) -> list[float]:
        """The middle of slice ``k`` (from 0) along AP, FH and RL."""
        ap, fh, rl = self.centre
        step = (k - (self.slices - 1) / 2) * (self.thick + self.gap) * (-1 if self.down else 1)
        at = np.array([rl, ap, fh]) + self.turn()[:, 2] * step
        return [round(float(at[1]), 2), round(float(at[2]), 2), round(float(at[0]), 2)]


def top(s: Scan, name: str) -> str:
    r = s.r
    text = r.choice(TEXTS) if not s.clean else "phantom one"
    protocol = r.choice(TEXTS) if not s.clean else r.choice(["WIP EPI", "T2W_TSE", "DTI SENSE"])
    counts = {
        "slices": s.slices, "dynamics": s.dynamics, "echoes": s.echoes, "cardiac": s.cardiac, "b": s.b_values,
        "gradients": s.gradients,
    }  # fmt: skip
    if "less slices" in s.changes:
        counts["slices"] = max(counts["slices"] - 1, 0)
    if "more slices" in s.changes:
        counts["slices"] += r.randint(1, 3)
    if "other counts" in s.changes:
        for key in r.sample(sorted(counts), 2):
            counts[key] = max(counts[key] + r.choice([-1, 1, 2]), 0)
    ap, fh, rl = s.centre
    out = TOP.format(file=name, version=s.version)
    if "no version" in s.changes:
        out = out.replace(f"V{s.version}", r.choice(["", s.version, f"V {s.version}", "Vx"]))
    out += line("Patient name", text)
    out += line("Examination name", r.choice(TEXTS))
    out += line("Protocol name", protocol)
    out += line(
        "Examination date/time",
        r.choice(["2014.02.14 / 09:00:57", "2025.09.01 / 16:53:36.9758980"]),
    )
    out += line("Series Type", r.choice(["Image   MRSERIES", "", r.choice(TEXTS)]))
    out += line("Acquisition nr", r.randint(1, 30))
    out += line("Reconstruction nr", 1)
    out += line("Max. number of cardiac phases", counts["cardiac"])
    out += line("Max. number of echoes", counts["echoes"])
    out += line("Max. number of slices/locations", counts["slices"])
    out += line("Max. number of dynamics", counts["dynamics"])
    out += line("Max. number of mixes", 2 if "mixes" in s.changes else 1)
    if s.v < 4:
        out += line("Image pixel size [8 or 16 bits]", s.bits)
    out += line("Patient position", r.choice(["Head First Supine", "Feet First Prone", "Head", ""]))
    out += line("Preparation direction", "Anterior-Posterior")
    out += line("Technique", r.choice(["FEEPI", "TSE", "T1TFE", r.choice(TEXTS)]))
    out += line("Scan resolution  (x, y)", f"{s.x}  {s.y}")
    if "no TR" not in s.changes:
        more = "  3000.000" if "two TR" in s.changes else ""
        unit = "msec" if s.v < 4 else "ms"
        out += line(f"Repetition time [{unit}]", f"{s.tr:.3f}{more}")
    if s.v < 4:
        out += line("Recon resolution (x, y)", f"{s.x}  {s.y}")
        out += line("Slice thickness [mm]", f"{s.thick:.2f}")
        out += line("Slice gap [mm]", f"{s.gap:.2f}")
    out += line("Angulation midslice(ap,fh,rl)[degr]", "  ".join(f"{a:.3f}" for a in s.angles))
    if "no centre" not in s.changes:
        out += line("Off Centre midslice(ap,fh,rl) [mm]", f"{ap:.3f}  {fh:.3f}  {rl:.3f}")
    if s.v >= 4 or s.b_values > 1:
        d = "D" if "capital" in s.changes else "d"
        out += line(f"Max. number of {d}iffusion values", counts["b"])
        out += line("Max. number of gradient orients", counts["gradients"])
    if s.v >= 4.2:
        out += line("Number of label types   <0=no ASL>", s.labels if s.labels > 1 else 0)
    out += "#\n# === IMAGE INFORMATION DEFINITION ===\n#  slice number      (integer)\n#\n"
    if "long line" in s.changes:
        out += "#  " + "long " * 700 + "\n"
    if "zero byte" in s.changes:
        out += "\0\n"
    if "no heading" not in s.changes:
        out += "# === IMAGE INFORMATION =====\n#  sl ec  dyn ph ty    idx pix scan% rec size                (re)scale\n"
    return out + "\n"


def row(s: Scan, n: int, slice_: int, key: tuple, scale: tuple[float, float, float]) -> str:
    """The line of the slice stored as number ``n``."""
    kind, sequence, label, cardiac, echo, b, gradient, dynamic = key
    r = s.r
    where = s.position(slice_)
    if "moved" in s.changes:
        where = [round(p + dynamic * 0.3, 2) for p in where]
    if "other order" in s.changes:
        where = [where[2], where[0], where[1]]
    orient = s.orient
    if "wrong orient" in s.changes:
        orient = orient % 3 + 1
    angles = s.angles
    if "several directions" in s.changes and slice_ >= s.slices // 2:
        orient = orient % 3 + 1
    te = 0.0 if "zero echo" in s.changes and kind else s.te * echo
    trigger = 100.0 * cardiac if s.cardiac > 1 or "triggers" in s.changes else 0.0
    if "triggers" in s.changes:
        trigger += dynamic
    begins = (dynamic - 1) * s.tr / 1000 if s.dynamics > 1 else 0.0
    low = {"slices from 0": 0, "slices from 5": 5}
    first = next((v for k, v in low.items() if k in s.changes), 1)
    dyn = dynamic - ("dynamics from 0" in s.changes)
    shown = "nan" if "nan" in s.changes and r.random() < 0.2 else f"{scale[1]:.5f}"
    head = [slice_ + first, echo, dyn, cardiac, kind, sequence, n]
    size = [s.x, s.y + (1 if "size differs" in s.changes and n == 3 else 0)]
    place = [*(f"{a:.2f}" for a in angles), *(f"{p:.2f}" for p in where)]
    values = [f"{scale[0]:.5f}", shown, f"{scale[2]:.5e}", 1070, 1860]
    weight = (
        0.0
        if b < 2 and s.b_values > 1
        else (1000.0 * max(b - 1, 1) if s.gradients > 1 or s.b_values > 1 else 0.0)
    )
    if s.v < 4:
        rest = [
            0,
            orient,
            0,
            2,
            *s.mm,
            f"{te:.2f}",
            f"{begins:.2f}",
            f"{trigger:.2f}",
            f"{weight:.2f}",
            1,
            "90.00",
        ]
        return " ".join(str(v) for v in [*head, *values, *place, *rest]) + "\n"
    out = [
        *head, s.bits, 62, *size, *values, *place, f"{s.thick:.3f}", f"{s.gap:.3f}", 0, orient, 0, 2,
        f"{s.mm[0]:.3f}", f"{s.mm[1]:.3f}", f"{te:.2f}", f"{begins:.2f}", f"{trigger:.2f}", f"{weight:.2f}", 0, "90.00", 0, 0,
        0, 39, "0.0",
    ]  # fmt: skip
    if s.v > 4:
        way = [0.0, 0.0, 0.0]
        if weight > 0 and gradient <= s.gradients:
            a = gradient * 1.1
            way = [math.cos(a) * 0.8, math.sin(a) * 0.8, 0.6]
        if weight > 0 and not s.clean and gradient == s.gradients and s.dynamics == 1:
            way = [0.0, 0.0, 0.0]  # an isotropic image or a diffusion coefficient
        out += [b, gradient, 8, 0, *(f"{v:.3f}" for v in way)]
    if s.v >= 4.2:
        out.append(label)
    return "  " + "  ".join(str(v) for v in out) + "\n"


def par(at: Path, name: str, r: random.Random, clean: bool) -> str:
    """A PAR file and its voxels."""
    s = Scan(r, clean)
    keys = [
        (kind, sequence, label, cardiac, echo, b, gradient, dynamic)
        for kind in s.kinds
        for sequence in s.sequences
        for label in range(1, s.labels + 1)
        for cardiac in range(1, s.cardiac + 1)
        for echo in range(1, s.echoes + 1)
        for b in range(1, s.b_values + 1)
        for gradient in range(1, (s.gradients if b > 1 or s.b_values < 2 else 1) + 1)
        for dynamic in range(1, s.dynamics + 1)
    ][:60]
    order = r.choice(["volumes", "volumes", "slices", "down", "interleaved", "any"])
    ks = list(range(s.slices))
    if order == "down":
        ks.reverse()
    if order == "interleaved":
        ks = [*ks[::2], *ks[1::2]]
    stored = [(k, key) for key in keys for k in ks]
    if order == "slices":
        stored = [(k, key) for k in ks for key in keys]
    if order == "any":
        r.shuffle(stored)
    if "part" in s.changes:  # an export of some slices
        kept = ks[: max(s.slices // 2, 1)]
        stored = [x for x in stored if x[0] in kept]
    if "lost rows" in s.changes and len(stored) > 2:
        for _ in range(r.randint(1, 3)):
            stored.pop(r.randrange(len(stored)))
    if "cut" in s.changes and len(stored) > 2:
        stored = stored[: r.randint(1, len(stored) - 1)]
    text = top(s, name)
    picture = np.random.default_rng(r.randrange(2**32))
    dtype = "<u1" if s.bits == 8 else "<i2"
    least, most = (0, 256) if s.bits == 8 else (0, 4096)
    voxels = picture.integers(least, most, (len(stored), s.y, s.x)).astype(dtype)
    if clean and s.scales == "volume" and len(keys) > 20:
        s.scales = "kind"  # (dcm2niix makes an image of each, and has letters for 26 of one name)
    scales: dict = {}
    for n, (k, key) in enumerate(stored):
        of = {"one": 0, "volume": key, "slice": (k, key), "kind": key[0]}[s.scales]
        if of not in scales:
            slope = round(r.uniform(0.2, 5), 5)
            scales[of] = (
                r.choice([0.0, 0.0, -100.0, 12.5]),
                slope,
                r.choice([0.00428404, 0.0128441, 1.0]),
            )
        text += row(s, n, k, key, scales[of])
        if "blank lines" in s.changes and r.random() < 0.1:
            text += r.choice(["\n", "   \n", "#\n", "# a remark\n"])
    if r.random() < 0.7:
        text += "\n# === END OF DATA DESCRIPTION FILE ====\n"
    if "crlf" in s.changes:
        text = text.replace("\n", "\r\n")
    ends = (
        ("PAR", "REC")
        if clean or r.random() < 0.7
        else r.choice([("par", "rec"), ("PAR", "rec"), ("Par", "REC")])
    )
    coding = "utf-8" if r.random() < 0.5 else "latin-1"
    (at / f"{name}.{ends[0]}").write_bytes(text.encode(coding))
    data = voxels.tobytes()
    if "short voxels" in s.changes:
        data = data[:-3]
    if "no voxels" not in s.changes:
        (at / f"{name}.{ends[1]}").write_bytes(data)
    counts = (s.slices, s.dynamics, s.echoes, s.cardiac, s.b_values, s.gradients, s.labels)
    return f"PAR {s.version} {counts} kinds {s.kinds} {order} scales {s.scales} orient {s.orient} {sorted(s.changes)}"


def ecat(at: Path, name: str, r: random.Random, clean: bool) -> str:
    """An ECAT 7 file."""
    big = ">" if clean or r.random() < 0.85 else "<"
    kind = r.choice([7, 7, 7, 2, 6] if clean else [7, 7, 2, 6, 10, 14, 1, 15, 0])
    data = r.choice([6, 6, 6] if clean else [6, 6, 6, 6, 1, 7, 5, 2])
    x, y, z = r.choice([(4, 4, 3), (6, 5, 2), (3, 4, 5), (4, 4, 1), (16, 16, 4)])
    frames = r.choice(
        [1, 1, 2, 3, 5, 12, 30, 32, 40, 70] if clean else [1, 1, 1, 2, 3, 5, 8, 30, 32, 40, 63, 70]
    )
    if not clean and ENDLESS and r.random() < 0.01:
        frames = r.choice([31, 62])  # (the program never ends)
    scaled = r.random() < 0.5 and (data == 6 or not clean)

    def text(value: str, n: int) -> bytes:
        return value.encode("latin-1")[:n].ljust(n, b"\0")

    names = TEXTS if not clean else ["phantom", "PET study"]
    tilt = r.choice([0.0, 0.0, 12.5]) if not clean else 0.0
    main = struct.pack(
        f"{big}14s32sHHH10sI8sf32s4f2h2f3Hf3H12s16s32s2s3fI32s32s32s2H20s4Hf15ff3H10sH2fI2f32sH12s",
        r.choice([b"MATRIX72v", b"MATRIX70v"]) if clean or r.random() < 0.95 else b"MATRXI72v",
        text(name, 32), 72, r.choice([962, 951, 1080]), kind, b"serial", 1_400_000_000,
        text(r.choice(["F-18", "C-11", "O-15\r"]), 8), r.choice([6586.2, 1223.0]), text(r.choice(["FDG", "[11C]raclopride", "H2O 15"]), 32),
        tilt, 0.0, 10.0, 0.0, 0, 3, 100.0, 60.0, 0, 0, 0, r.choice([1.0, 20.5, 0.0033]), 1, 1, 0,
        text(r.choice(names), 12), text(r.choice(names), 16), text(r.choice(names), 32), b"M0", 40.0, 170.0, 70.0,
        0, text("doctor", 32), text("operator", 32), text(r.choice(names), 32), 4, 3, text("site", 20), z, frames, 1, 1, 5.0,
        *([0.0] * 15), 0.2, 0, 350, 650, b"user", 0, 0.1, 0.97, 1_400_000_100, 370.5, 1.0, text("Bq/cc", 32), 1, b"",
    )  # fmt: skip
    size = {1: 1, 5: 4, 7: 4}.get(data, 2)
    picture = np.random.default_rng(r.randrange(2**32))
    kinds = "u1" if size == 1 else {5: f"{big}f4", 7: f"{big}i4"}.get(data, f"{big}i2")
    volume = (x * y * z * size + 511) // 512
    blocks: dict[int, bytes] = {}
    # The lists: 31 frames in each, at block 2 and then behind the frames before.
    numbers = list(range(1, frames + 1))
    if not clean and r.random() < 0.15:
        r.shuffle(numbers)
    deleted = {n for n in numbers if not clean and frames > 1 and r.random() < 0.02}
    mixed = not clean and r.random() < 0.05
    block, listed, at_list = 3, [], 2
    lists: list[tuple[int, list]] = []
    begins = 0
    durations = {n: r.choice([1000, 5000, 60000]) for n in numbers}
    starts = {}
    for n in sorted(numbers):
        starts[n] = begins
        begins += durations[n]
    base = r.choice([1.0, 0.25, 0.0012])
    matrix = [0.0] * 9 if clean or r.random() < 0.8 else [1.0, 0, 0, 0, 1.0, 0, 0, 0, 1.0]
    for i, n in enumerate(numbers):
        if i and i % 31 == 0:
            lists.append((at_list, listed))
            at_list, listed = block, []
            block += 1
        listed.append((n | 1 << 16 | 1 << 24, block, block + volume, -1 if n in deleted else 1))
        scale = base * (1 + n) if scaled else base
        dims = (x, y, z + (1 if mixed and i == frames - 1 else 0))
        blocks[block] = struct.pack(
            f"{big}5h5f2h3f2ih7f4i3fh2f40s9f2f2h2f2h3f3h87h49h", data, 3, *dims, 0, 0, 0, 1.0, scale, 0, 32767, 0.2, 0.2, 0.425,
            durations[n], starts[n], 0, *([0.0] * 7), 0, 0, 0, 0, 0.0, 0.0, 0.0, 0, 0.0, 0.0, b"", *matrix, 0.0, 0.0, 0, 0, 0.0,
            0.0, 0, 0, 0.0, 0.0, 0.0, 0, 0, 0, *([0] * 87), *([0] * 49),
        )  # fmt: skip
        values = (
            picture.integers(0, 256, (z, y, x))
            if size == 1
            else picture.integers(-3000, 20000, (z, y, x))
        )
        blocks[block + 1] = values.astype(kinds).tobytes()
        block += 1 + volume
    lists.append((at_list, listed))
    for i, (where, its) in enumerate(lists):
        following = lists[i + 1][0] if i + 1 < len(lists) else 2
        entries = [v for e in its for v in e] + [0] * 4 * (31 - len(its))
        blocks[where] = struct.pack(f"{big}128i", 31 - len(its), following, 0, len(its), *entries)
    out = bytearray(block * 512)
    out[: min(len(main), 512)] = main[:512]
    for where, data_ in blocks.items():
        out[(where - 1) * 512 : (where - 1) * 512 + len(data_)] = data_
    if not clean and r.random() < 0.08:
        out = out[: r.choice([400, 700, 1100, 1600, 2000, len(out) - 700])]
    (at / f"{name}.{'v' if clean or r.random() < 0.8 else 'ecat'}").write_bytes(bytes(out))
    return f"ECAT type {kind} data {data} {big} {x}x{y}x{z} frames {frames} scaled {scaled} deleted {sorted(deleted)}"


def samples(source: Path, at: Path) -> list[Path]:
    """nibabel's PAR files (``nibabel/tests/data``), each in a folder of its own with its voxels, or made ones
    of the size the file tells where nibabel keeps none."""
    out = []
    for path in sorted(source.glob("*.PAR")):
        its = at / path.stem
        its.mkdir(parents=True)
        shutil.copy(path, its)
        _, lines = rows(path)
        x, y, bits = lines[0]["size"]
        rec = path.with_suffix(".REC")
        if rec.is_file() and rec.stat().st_size == len(lines) * x * y * bits // 8:
            shutil.copy(rec, its)
        else:
            base = np.random.default_rng(7).integers(0, 200 if bits == 8 else 3000, (y, x))
            most, dtype = (256, "u1") if bits == 8 else (32768, "<i2")
            stack = [((base + n) % most).astype(dtype).tobytes() for n in range(len(lines))]
            (its / rec.name).write_bytes(b"".join(stack))
        out.append(its)
    return out


def folder(at: Path, i: int, seed: int, clean: bool, kind: str | None = None) -> str:
    """The folder ``at``: its scans, in words."""
    r = random.Random(f"{seed} {i}")
    at.mkdir(parents=True, exist_ok=True)
    about = []
    names = ["scan", "a b", "Kopf_1", "x.y", "ädam"]
    for n in range(1 if clean else r.choice([1, 1, 1, 2, 3])):
        what = kind or r.choice(["par", "par", "par", "ecat"])
        name = f"{names[n] if clean else r.choice(names)}{n}"
        about.append((par if what == "par" else ecat)(at, name, r, clean))
    return "; ".join(about)


def damage(at: Path, r: random.Random) -> None:
    """Some bytes of the text files and of the ECAT files' headers changed, or an end cut off."""
    for path in sorted(p for p in at.iterdir() if p.is_file()):
        if path.suffix.lower() == ".rec" or r.random() < 0.3:
            continue
        data = bytearray(path.read_bytes())
        if not data:
            continue
        text = path.suffix.lower() == ".par"
        for _ in range(r.choice([1, 2, 5])):
            i = r.randrange(len(data) if text else min(len(data), 2048))
            data[i] = r.choice(b"0123456789 .-e#V\n\t") if text else r.randrange(256)
        if r.random() < 0.1:
            data = data[: r.randrange(len(data))]
        path.write_bytes(bytes(data))


#: Where each column stands (version 4.0 and later; version 3).
COLUMNS = {
    "slice": (0, 0), "echo": (1, 1), "dynamic": (2, 2), "cardiac": (3, 3), "kind": (4, 4), "sequence": (5, 5),
    "intercept": (11, 7), "slope": (12, 8), "scale": (13, 9), "angles": (16, 12), "position": (19, 15), "orient": (25, 19),
    "te": (30, 24), "trigger": (32, 26), "b": (33, 27), "b_number": (41, None), "gradient": (42, None), "label": (48, None),
}  # fmt: skip


def rows(path: Path) -> tuple[dict, list[dict]]:
    """The scan's lines and the rows of a PAR file, read without larmorx or dcm2niix."""
    text = path.read_bytes().decode("latin-1")
    told, out, version = {}, [], 0.0
    for each in text.splitlines():
        if each.startswith("."):
            key, _, value = each[1:].partition(":")
            told[" ".join(key.split())] = value.strip()
        elif "TRYOUT" in each:
            version = float(each.split("V")[-1])
        elif each.strip() and not each.startswith("#"):
            values = [float(v) for v in each.split()]
            old = version < 4
            row = {}
            for key, places in COLUMNS.items():
                i = places[old]
                row[key] = values[i] if i is not None and i < len(values) else 0.0
            for key in ("angles", "position"):
                i = COLUMNS[key][old]
                row[key] = values[i : i + 3]
            row["size"] = None if old else (int(values[9]), int(values[10]), int(values[7]))
            out.append(row)
    told["version"] = version
    return told, out


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--count", type=int, default=1000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--clean", action="store_true", help="what a scanner writes")
    ap.add_argument("--damaged", action="store_true", help="some bytes changed")
    ap.add_argument("--kind", choices=("par", "ecat"))
    args = ap.parse_args()
    args.folder.mkdir(parents=True, exist_ok=True)
    with open(args.folder / "about.txt", "w", encoding="utf-8") as about:
        for i in range(args.count):
            at = args.folder / f"{i:05d}"
            print(f"{i:05d}", folder(at, i, args.seed, args.clean, args.kind), file=about)
            if args.damaged:
                damage(at, random.Random(f"{args.seed} {i} damage"))


if __name__ == "__main__":
    main()
