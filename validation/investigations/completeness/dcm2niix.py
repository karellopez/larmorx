# SPDX-License-Identifier: Apache-2.0
"""dcm2niix's table: ``docs/completeness/dcm2niix.md``.

    python -P validation/investigations/completeness/dcm2niix.py [--command CMD] [--jobs N] [--check]

A row for every option of the program and every value it takes, every code of a file's name, every key of its
settings file; every transfer syntax of DICOM and every form of voxels in it; every version of Philips'
PAR files and every type of ECAT 7 files; every format and type of voxels it writes; every exit status.
The options are read from the program's own source (``validation/investigations/dcm2niix/options.py``).
Each row is proved by runs of both programs on small made files, with ``reproduce``: the exit status, every
line and every file must be the program's (``compare_command.py``). ``--check`` fails when the page in the
repository has another set of items or an item that is not complete.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import random
import re
import shutil
import struct
import sys
import tempfile
import tomllib
from collections import Counter
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent))
sys.path.append(str(Path(__file__).resolve().parents[1] / "dcm2niix"))
import completeness_table as table
import made_codecs
import made_foreign
import made_series
import made_voxels
import options as known
from completeness_table import Row
from larmorx_validation.parity import dcm2niix as suite

ROOT = Path(__file__).resolve().parents[3]
TOOLS = ROOT / "validation/investigations/dcm2niix"
table.STATES["on purpose"] = (
    True,
    "larmorx answers in a way of its own, on purpose (the detail says how)",
)
PAGE = ROOT / "docs/completeness/dcm2niix.md"
P = "dcm2niix"
OUT = ["-o", "out"]
#: How many runs that give a file prove a row, and how many files are made for one at most.
ENOUGH, MOST = 3, 8
#: The values of each option (``None``: it takes none).
VALUES: dict[str, list[str] | None] = {
    "-a": ["y", "n"], "-b": ["y", "n", "o", "i"], "-ba": ["y", "n"], "-bi": ["M2"], "-bv": ["A"],
    "-c": ["a comment", ""], "-d": ["0", "1", "9"], "-e": ["n", "y", "o", "j", "b"], "-f": ["%p_%s"],
    "-g": ["y", "o", "i"], "-h": None, "-i": ["y", "n"], "-j": ["y", "n"], "-l": ["y", "n", "o"],
    "-m": ["n", "y", "2", "o"], "-n": ["1", "-1"], "-o": ["out"], "-p": ["y", "n"], "-q": ["y", "l", "n"],
    "-r": ["y", "n"], "-s": ["y", "n"], "-t": ["y", "n"], "-v": ["n", "y", "h", "0", "1", "2"],
    "-w": ["0", "1", "2"], "-x": ["y", "n", "i"], "-y": ["y", "n"], "-z": ["y", "o", "i", "n", "3"],
    "--big-endian": ["y", "n", "o"], "--diffCyclingModeGE": ["0", "1", "2", "3"], "--ignore_trigger_times": None,
    "--progress": ["y", "n", "2"], "--terse": None, "--version": None, "--xml": None,
}  # fmt: skip
SETTINGS = {
    "isGZ": "01",
    "isMaximize16BitRange": "012",
    "isBIDS": "01",
    "filename": ["%s_own", "%f %p"],
}
#: The transfer syntaxes of DICOM's part 6 (images), and the makers' own the program knows.
SYNTAXES = {
    "1.2.840.10008.1.2": "implicit, little endian", "1.2.840.10008.1.2.1": "explicit, little endian",
    "1.2.840.10008.1.2.1.98": "encapsulated uncompressed", "1.2.840.10008.1.2.1.99": "the whole data set deflated",
    "1.2.840.10008.1.2.2": "explicit, big endian", "1.2.840.10008.1.2.4.50": "JPEG, baseline (process 1)",
    "1.2.840.10008.1.2.4.51": "JPEG, extended (2 and 4)", "1.2.840.10008.1.2.4.57": "JPEG, lossless (14)",
    "1.2.840.10008.1.2.4.70": "JPEG, lossless, first-order prediction", "1.2.840.10008.1.2.4.80": "JPEG-LS, lossless",
    "1.2.840.10008.1.2.4.81": "JPEG-LS, near-lossless", "1.2.840.10008.1.2.4.90": "JPEG 2000, lossless only",
    "1.2.840.10008.1.2.4.91": "JPEG 2000", "1.2.840.10008.1.2.4.92": "JPEG 2000 part 2, lossless only",
    "1.2.840.10008.1.2.4.93": "JPEG 2000 part 2", "1.2.840.10008.1.2.4.94": "JPIP referenced",
    "1.2.840.10008.1.2.4.95": "JPIP referenced, deflated", "1.2.840.10008.1.2.4.100": "MPEG2, main level",
    "1.2.840.10008.1.2.4.101": "MPEG2, high level", "1.2.840.10008.1.2.4.102": "MPEG-4, level 4.1",
    "1.2.840.10008.1.2.4.107": "HEVC, main profile", "1.2.840.10008.1.2.4.110": "JPEG XL, lossless",
    "1.2.840.10008.1.2.4.112": "JPEG XL", "1.2.840.10008.1.2.4.201": "high-throughput JPEG 2000, lossless only",
    "1.2.840.10008.1.2.4.202": "... with RPCL options", "1.2.840.10008.1.2.4.203": "high-throughput JPEG 2000",
    "1.2.840.10008.1.2.5": "run lengths", "1.3.46.670589.33.1.4.1": "Philips' own run lengths (PMSCT_RLE1)",
}  # fmt: skip
#: What a file must show for the runs to prove a decoder, and what is proved where the program refuses it.
FORMATS = {
    "NIfTI, `.nii`": ["-e", "n"], "NIfTI, `.nii.gz`": ["-z", "y"], "NIfTI, highest byte first": ["--big-endian", "y"],
    "NRRD, `.nrrd`": ["-e", "y"], "NRRD, `.nhdr` with `.raw.gz`": ["-e", "y", "-z", "y"], "MGH, `.mgh`": ["-e", "o"],
    "MGH, `.mgz`": ["-e", "o", "-z", "y"], "JNIfTI as text, `.jnii`": ["-e", "j"],
    "JNIfTI as text, compressed": ["-e", "j", "-z", "y"], "JNIfTI in binary form, `.bnii`": ["-e", "b"],
    "JNIfTI in binary form, compressed": ["-e", "b", "-z", "y"],
}  # fmt: skip


def short(data: bytes, element: int, syntax: str) -> int:
    """A whole number of group 0028 in a made file."""
    big, implicit = syntax.endswith("1.2.2"), syntax == "1.2.840.10008.1.2"
    order = ">" if big else "<"
    key = struct.pack(f"{order}HH", 0x28, element) + (b"" if implicit else b"US")
    at = data.rfind(key)
    if at < 0:
        return 0
    return struct.unpack_from(f"{order}H", data, at + 8)[0]


def syntax_of(data: bytes) -> str:
    at = data.index(b"\x02\x00\x10\x00UI")
    n = struct.unpack_from("<H", data, at + 6)[0]
    return data[at + 8 : at + 8 + n].rstrip(b"\0 ").decode()


def with_syntax(data: bytes, uid: str) -> bytes:
    """The file with another transfer syntax told."""
    at = data.index(b"\x02\x00\x10\x00UI")
    n = struct.unpack_from("<H", data, at + 6)[0]
    value = uid.encode() + b"\0" * (len(uid) % 2)
    out = data[: at + 6] + struct.pack("<H", len(value)) + value + data[at + 8 + n :]
    group = data.index(b"\x02\x00\x00\x00UL") + 8
    length = struct.unpack_from("<I", data, group)[0] + len(value) - n
    return out[:group] + struct.pack("<I", length) + out[group + 4 :]


class Probe:
    """Runs of both programs; what they say of a row."""

    def __init__(self, at: Path, command: str) -> None:
        self.args = suite.settings(at)
        self.args.command = command
        self.judge = suite.tool("compare_command").judge

    def __call__(self, runs: list[tuple[list[str], str | None, list[Path]]]) -> tuple[str, str]:
        """The state and its detail: the first :data:`ENOUGH` runs that give a file, of all that are there;
        where none does, every run."""
        kinds: Counter = Counter()
        statuses, wrong, good = Counter(), "", 0
        for given, own, data in runs:
            kind, what, status, _ = self.judge([*given, *map(str, data)], own, data, self.args)
            kinds[kind] += 1
            statuses[status] += kind == "same"
            wrong = wrong or (what if kind == "different" else "")
            good += kind == "same" and status == 0
            if good >= ENOUGH:
                break
        n = sum(kinds.values())
        told = f"{n} run" + "s" * (n > 1)
        ends = sorted(s for s, k in statuses.items() if k)
        told += "" if set(ends) <= {0} else f", status {', '.join(str(s) for s in ends)}"
        odd = kinds["crashed"] + kinds["never set"]
        told += f"; {odd} more crash or show memory never set" if odd and kinds["same"] else ""
        if kinds["different"]:
            return "differs", f"{told}: {wrong}"
        if kinds["same"]:
            return "same" if good else "both fail", told
        return "memory", f"{told}: the program crashes, or its answer hangs on memory it never set"


def samples(at: Path) -> dict[str, list[Path]]:
    """Folders of made files, by what they hold."""
    out: dict[str, list[Path]] = {"series": [], "par": [], "ecat": [], "codecs": []}
    for i in range(8):
        made_series.folder(at / f"s{i}", i, 77, clean=False, told=i % 2 == 0)
        out["series"].append(at / f"s{i}")
    for i in range(4):
        made_foreign.folder(at / f"p{i}", i, 78, clean=True, kind="par")
        out["par"].append(at / f"p{i}")
        made_foreign.folder(at / f"e{i}", i, 79, clean=True, kind="ecat")
        out["ecat"].append(at / f"e{i}")
    return out


def alone(at: Path, name: str, data: bytes) -> Path:
    folder = at / name
    folder.mkdir(parents=True)
    (folder / "1.dcm").write_bytes(data)
    return folder


def uneven() -> bytes:
    """A Philips file of several frames that tells one location less than it has frames."""
    for i in range(1000):
        data, _ = made_voxels.made(i, 4711)
        found = re.search(rb"\x28\x00\x08\x00IS(..)", data, re.S)
        end = data.rfind(b"\xe0\x7f\x10\x00")
        if syntax_of(data) == "1.2.840.10008.1.2.1" and found and end > 0:
            n = struct.unpack("<H", found[1])[0]
            frames = int(data[found.end() : found.end() + n].strip(b"\0 "))
            if frames > 2:
                maker = struct.pack("<HH2sH8s", 0x0008, 0x0070, b"LO", 8, b"Philips ")
                locations = struct.pack("<HH2sHi", 0x2001, 0x1018, b"SL", 4, frames - 1)
                return data[:end] + maker + locations + data[end:]
    raise SystemExit("no file of several frames was made")


def options_rows(at: Path, probe: Probe) -> list:
    """(section, item, where, runs) of the options, names, settings and exit statuses."""
    entries = tomllib.loads((TOOLS / "options.toml").read_text("utf-8"))
    source = known.source()
    if source is None:
        raise SystemExit("dcm2niix's source is not here (tags/dcm2niix-v1.0.20241211)")
    names = known.found(source)
    data = samples(at)
    several = [*data["series"][:4], data["par"][0], data["ecat"][0]]
    out = []

    def what(kind: str, name: str) -> str:
        for part in entries.values():
            if isinstance(part, dict) and name in part:
                return part[name]["what"]
        return kind

    for name in names["option"]:
        if name == "-1..-9":
            for n in range(1, 12):
                runs = [([*OUT, "-z", "y", f"-{n}"], None, [d]) for d in data["series"][:2]]
                out.append(("options", f"`-{n}`", "the compression's level", runs))
            continue
        if name == "-u":
            detail = "larmorx never asks the internet: it says so and ends with 3, the program's status without an answer"
            out.append(("options", "`-u`", what("option", name), ("on purpose", detail)))
            continue
        if name not in VALUES:
            raise SystemExit(f"no values for {name}: add them to VALUES")
        for value in VALUES[name] or [None]:
            given = [name] if value is None else [name, value]
            runs = [([*(OUT if name != "-o" else []), *given], None, [d]) for d in several]
            item = f"`{name}`" if value is None else f"`{name} {value or chr(34) * 2}`"
            out.append(("options", item, what("option", name), runs))
    for name in names["name"]:
        runs = [([*OUT, "-f", f"x_{name}"], None, [d]) for d in several]
        out.append(("codes of a file's name", f"`{name}`", what("name", name), runs))
    for name in names["setting"]:
        for value in SETTINGS[name]:
            runs = [([*OUT], f"{name}={value}\n", [d]) for d in several[:3]]
            out.append(("the settings file", f"`{name}={value}`", what("setting", name), runs))
    one = data["series"][0]
    nothing = at / "nothing"
    nothing.mkdir()
    (nothing / "a.txt").write_text("no image")
    silent, both = (
        at / "silent",
        at / "both",
    )  # (a PAR file without its voxels; beside a good series)
    silent.mkdir()
    shutil.copy(next(p for p in data["par"][0].iterdir() if p.suffix == ".PAR"), silent)
    shutil.copytree(one, both)
    shutil.copy(next(silent.iterdir()), both)
    closed = at / "closed"  # (a folder nobody may write to, or read)
    shutil.copytree(one, closed / "series")
    (closed / "series/no").mkdir()
    (closed / "out").mkdir()
    (closed / "out").chmod(0o555)
    (closed / "series/no").chmod(0)
    statuses = {
        0: ("done", ([*OUT], None, [one])), 1: ("an error", ([*OUT], None, [silent])),
        2: ("no DICOM images found", ([*OUT], None, [nothing])), 3: ("the version was asked for", (["--version"], None, [])),
        5: ("no such folder", ([*OUT, "nowhere"], None, [])), 6: ("no such output folder", (["-o", "missing"], None, [one])),
        7: ("an output folder that cannot be written", (["-o", str(closed / "out")], None, [one])),
        8: ("some series converted, others not", ([*OUT], None, [both])),
        9: ("files that cannot be renamed", (["-r", "y", "-f", "%s_%r", *OUT, str(closed / "series")], None, [])),
        10: ("an image of incomplete volumes", ([*OUT, "-s", "y", str(alone(at, "uneven", uneven()) / "1.dcm")], None, [])),
    }  # fmt: skip
    for status, (meaning, run) in statuses.items():
        out.append(("exit statuses", f"`{status}`", meaning, [run]))
    out.append(("inputs", "a folder", "searched to the depth asked for", [([*OUT], None, [one])]))
    slashed = [([*OUT, f"{one}/"], None, [])]
    out.append(("inputs", "a folder with a `/` behind it", "", slashed))
    first = sorted(one.iterdir())[0]
    out.append(
        ("inputs", "a file of a folder", "its whole folder", [([*OUT, str(first)], None, [])])
    )
    single = [([*OUT, "-s", "y", str(first)], None, [])]
    out.append(("inputs", "a single file (`-s y`)", "", single))
    par = next(p for p in data["par"][0].iterdir() if p.suffix == ".PAR")
    for path, item in ((par, "a `.PAR` file"), (par.with_suffix(".REC"), "a `.REC` file")):
        out.append(("inputs", item, "its pair", [([*OUT, str(path)], None, [])]))
    pet = next(data["ecat"][0].iterdir())
    out.append(("inputs", "a `.v` file", "ECAT 7", [([*OUT, str(pet)], None, [])]))
    return out


def syntax_rows(at: Path) -> list:
    """The transfer syntaxes and the forms of voxels in them."""
    found: dict[str, dict[tuple, list[bytes]]] = {}

    def keep(uid: str, form: tuple, data: bytes) -> None:
        its = found.setdefault(uid, {}).setdefault(form, [])
        if len(its) < MOST:
            its.append(data)

    for i in range(4000):
        data, _ = made_voxels.made(i, 4711)
        uid = syntax_of(data)
        form = tuple(short(data, e, uid) for e in (0x100, 0x101, 0x103, 0x02, 0x06))
        if uid.endswith((".57", ".70")) and form[1] < 8:
            form = (form[0], 0, *form[2:])  # (two to seven bits: one row)
        keep(uid, form, data)
    for i in range(300):
        made_codecs.folder(at / "codecs" / f"{i:03d}", i, 4712)
        data = (at / "codecs" / f"{i:03d}" / "1.dcm").read_bytes()
        uid = syntax_of(data)
        form = tuple(short(data, e, uid) for e in (0x100, 0x101, 0x103, 0x02, 0x06))
        keep(uid, form, data)
    out = []
    like = {".92": ".90", ".93": ".91", ".201": ".90", ".202": ".90", ".203": ".91", ".51": ".50"}
    for uid, name in SYNTAXES.items():
        own = found.get(uid)
        if own is None:
            tail = next((t for t in like if uid.endswith(t)), None)
            other = uid[: -len(tail)] + like[tail] if tail else "1.2.840.10008.1.2.1"
            own = {f: [with_syntax(d, uid) for d in ds] for f, ds in found[other].items()}
        firsts = [ds[k] for k in range(MOST) for ds in own.values() if k < len(ds)]
        its = [alone(at / "syntax", f"{uid}-{k}", d) for k, d in enumerate(firsts[:MOST])]
        runs = [([*OUT, "-v", "1"], None, [d]) for d in its]
        out.append(("transfer syntaxes of DICOM", f"{name} (`{uid}`)", "", runs))
    for uid, forms in sorted(found.items()):
        for k, ((bits, stored, signed, samples, planar), its) in enumerate(sorted(forms.items())):
            item = f"{SYNTAXES[uid]}: {bits} bits" + (
                f", {stored or '2 to 7'} stored" if stored != bits else ""
            )
            item += ", with a sign" if signed else ""
            item += (", colour by planes" if planar else ", colour") if samples == 3 else ""
            folders = [alone(at / "forms", f"{uid}-{k}-{n}", d) for n, d in enumerate(its)]
            runs = [([*OUT, *more], None, [f]) for f in folders for more in ([], ["-y", "n"])]
            out.append(("forms of voxels", item, "", runs))
    return out


def other_rows(at: Path) -> list:
    """PAR/REC versions and contents, ECAT types, the formats written."""
    out = []
    seen: dict[str, list[Path]] = {}

    def note(item: str, folder: Path) -> None:
        its = seen.setdefault(item, [])
        if len(its) < MOST and folder not in its:
            its.append(folder)

    for i in range(700):
        folder = at / "par" / f"{i:03d}"
        about = made_foreign.folder(folder, i, 4713, clean=i % 2 == 0, kind="par")
        for one in about.split("; ")[:1]:
            m = re.match(
                r"PAR (\S+) \((.*?)\) kinds \[(.*?)\] (\w+) scales (\w+) orient (\d) (.*)", one
            )
            if not m or ";" in about:
                continue
            version, counts, kinds, order, scales, orient, changes = m.groups()
            counts = [int(n) for n in counts.split(",")]
            plain = changes == "[]"
            if changes in ("['no version']", "['zero byte']") or "['zero" in changes:
                continue
            note(f"version {version}", folder)
            if not plain:
                continue
            for n, name in zip(counts, ("slices", "dynamic scans", "echoes", "cardiac phases", "b-values", "directions", "label types"), strict=True):  # fmt: skip
                if n > 1:
                    note(f"several {name}", folder)
            for kind in kinds.split(", "):
                name = {
                    "0": "magnitude",
                    "1": "real",
                    "2": "imaginary",
                    "3": "phase",
                    "18": "a field map in Hz",
                }
                note(f"kind {kind} ({name.get(kind, 'no name')})", folder)
            note(f"{['', 'transverse', 'sagittal', 'coronal'][int(orient)]} slices", folder)
            note({"one": "one scale", "volume": "a scale for each volume", "slice": "a scale for each slice", "kind": "a scale for each kind"}[scales], folder)  # fmt: skip
            note(
                f"lines by {order}" if order in ("volumes", "slices") else "lines in another order",
                folder,
            )
    for item, folders in sorted(seen.items()):
        out.append(
            (
                "Philips PAR/REC",
                item,
                "nii_dicom.cpp:1830",
                [([*OUT, "-b", "y"], None, [f]) for f in folders],
            )
        )
    seen.clear()
    for i in range(500):
        folder = at / "ecat" / f"{i:03d}"
        about = made_foreign.folder(folder, i, 4714, clean=False, kind="ecat")
        m = re.match(
            r"ECAT type (\d+) data (\d+) (.) \S+ frames (\d+) scaled (\w+) deleted (.*)", about
        )
        if not m or ";" in about or int(m[4]) in (31, 62):
            continue
        types = {"1": "bytes", "2": "VAX, 16 bits", "5": "floats", "6": "16 bits", "7": "32 bits"}
        note(f"file type {m[1]}", folder)
        note(f"voxels of type {m[2]} ({types[m[2]]})", folder)
        note("the highest byte first" if m[3] == ">" else "the lowest byte first", folder)
        note(
            "one frame"
            if m[4] == "1"
            else "several frames"
            if int(m[4]) < 32
            else "several lists of frames",
            folder,
        )
        if m[5] == "True":
            note("a scale for each frame", folder)
    for item, folders in sorted(seen.items()):
        out.append(
            (
                "ECAT 7",
                item,
                "nii_foreign.cpp:62",
                [([*OUT, "-b", "y"], None, [f]) for f in folders],
            )
        )
    kinds: dict[str, Path] = {}
    for i in range(1200):
        data, _ = made_voxels.made(i, 4715)
        uid = syntax_of(data)
        if uid not in ("1.2.840.10008.1.2.1", "1.2.840.10008.1.2.4.70"):
            continue
        bits, stored, signed, samples = (short(data, e, uid) for e in (0x100, 0x101, 0x103, 0x02))
        name = (
            "colours"
            if samples == 3
            else f"{bits} bits" + (", signed" if signed or 1 < stored < 16 < bits + 1 else "")
        )
        if name not in kinds:
            kinds[name] = alone(at / "kinds", str(i), data)
    for form, given in FORMATS.items():
        for name, folder in sorted(kinds.items()):
            runs = [([*OUT, *given], None, [folder])]
            out.append(
                ("formats written, from each type of voxels", f"{form}, from {name}", "", runs)
            )
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--command", default=f"{sys.executable} -P -m larmorx dcm2niix")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--version", default="", help="what larmorx's build is called on the page")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--check", action="store_true", help="only compare the page's items and states")
    args = ap.parse_args()
    if why := suite.available():
        raise SystemExit(why)
    made_foreign.ENDLESS = False
    random.seed(0)
    with tempfile.TemporaryDirectory(dir=args.scratch) as name:
        at = Path(name).resolve()
        (at / "runs").mkdir()
        probe = Probe(at / "runs", args.command)
        wanted = [*options_rows(at, probe), *syntax_rows(at), *other_rows(at)]
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            states = list(
                pool.map(lambda w: w[3] if isinstance(w[3], tuple) else probe(w[3]), wanted)
            )
        for path in ("closed/out", "closed/series/no"):  # (so that they can be removed)
            (at / path).chmod(0o755)
    for (section, item, _, _), (_, detail) in zip(wanted, states, strict=True):
        told = re.search(r"status (\d+)", detail)
        if section == "exit statuses" and item != f"`{told[1] if told else 0}`":
            raise SystemExit(f"the call for status {item} ends otherwise: {detail}")
    # (A status asked for is no failure.)
    meant = [w[0] == "exit statuses" or w[1] == "`--version`" for w in wanted]
    states = [
        ("same", s[1]) if m and s[0] == "both fail" else s
        for m, s in zip(meant, states, strict=True)
    ]
    rows = [
        Row(P, section, item, where or "as DICOM has it", state, detail)
        for (section, item, where, _), (state, detail) in zip(wanted, states, strict=True)
    ]
    intro = [
        "Everything dcm2niix v1.0.20241211 does, with the decoders of its own releases (JPEG 2000, JPEG-LS), beside",
        "what `larmorx dcm2niix` does of it. Made by `validation/investigations/completeness/dcm2niix.py` from the",
        f"program's source and runs of both on small made files{f'; larmorx {args.version}' if args.version else ''}. Not edited by hand.",
        "",
        "*same*: with `--upstream-defects reproduce` the exit status, every line printed and every byte of every",
        "file are the program's; *both fail*: likewise, and the program refuses the file. How larger sets compare:",
        "`docs/dcm2niix.md`.",
    ]
    notes = [
        "**Not here, and why:** `dcm2niibatch`, a second program that takes its jobs from a YAML file; exit statuses",
        "4 and 11, which the program names and never ends with; FreeSurfer's switch, whose caller is",
        "`mri_convert` (`docs/completeness/freesurfer.md`).",
    ]
    page = table.render("dcm2niix: what is complete and what is not", intro, rows, notes)
    open_ = [r for r in rows if not r.complete]
    for r in open_:
        print(f"open: {r.section}: {r.item}: {r.state} {r.detail}"[:300])
    print(f"{len(rows)} items, {len(rows) - len(open_)} complete")
    if args.check:
        items = {
            x.split(" | ")[0] for x in PAGE.read_text("utf-8").splitlines() if x.startswith("| ")
        }
        missing = [r.item for r in rows if f"| {table._cell(r.item)}" not in items]
        return int(bool(missing or open_))
    PAGE.write_text(page, "utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
