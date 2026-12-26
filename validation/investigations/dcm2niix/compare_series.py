# SPDX-License-Identifier: Apache-2.0
"""Compare the images larmorx makes of whole folders with dcm2niix's own, byte by byte.

    python -P validation/investigations/dcm2niix/compare_series.py [--data FOLDER ...] [options]

Each folder goes through the program (``scripts/build_dcm2niix_oracle.sh``) and through larmorx
(``cargo build --release -p larmorx-dcm2niix --example convert``) with the same arguments. Compared:
the names of the files each makes, every byte of them (NIfTI images, gradient tables), what each
prints and the exit status. ``--data`` names folders to convert; with ``--each`` every folder below
them that holds files (the default for the public validation sets: their top folders).

The program runs twice, the second time with its memory filled with a pattern: what differs between the
two was never set by the program, and is counted apart. The outputs are best kept in memory (``--scratch
/dev/shm/<a folder>``): each folder's go as soon as it is compared, and at most ``--room`` GB are there. ``--options "-m y -x y"`` adds arguments (may be
given several times: each a run of its own); ``--command "larmorx dcm2niix"`` compares the command itself, as it is
installed, in place of the crate's example; ``--fix`` compares larmorx's corrected answer and
tells which defects changed it. Exit status 1 when something differs.

``--freesurfer`` compares what FreeSurfer gets for the series of single files (``series_dump_fs``; ``--theirs
<oracle>/bin/series_dump_fs82``: FreeSurfer 8.2.0's own library): the image's header and voxels as
hashes, the gradients, the name's endings and every line printed; ``--options "m=n"`` are then the
wrapper's. ``--per-folder``: how many files of a folder begin a series.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import contextlib
import filecmp
import gzip
import os
import re
import shlex
import subprocess
import sys
import tempfile
import threading
from collections.abc import Iterator
from pathlib import Path

import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
# The program with the decoders of its own releases (scripts/build_dcm2niix_codecs_oracle.sh).
PROGRAM = WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs/bin/dcm2niix"
# What a run prints of itself.
OWN = re.compile(
    rb"(Conversion required) [\d.]+ seconds \([\d.]+ (for core code\)\.\n)"
    rb"|(Stage \d [^\n]* required) [\d.]+ (seconds\.\n)"
)

# Larmorx's own words, by default.
OURS = re.compile(
    rb"larmorx \S+, a port of (Chris Rorden's dcm2niiX version v1\.0\.20241211) [^\n]*|larmorx (\(dcm2niix\))"
    rb"|(v1\.0\.20241211) \(larmorx [^)\n]*\)|larmorx \S+ \((dcm2niix v1\.0\.20241211)\)"
)
# How the program's build names itself behind its version.
BUILD = re.compile(rb"  (?:\(JP2:OpenJPEG\) \(JP-LS:CharLS\) )?GCC14\.3\.0 x86-64")
# How long a run may take, s: some made files keep the program going for ever (DCM-113, 117).
PATIENCE = [1800.0]
# How the program and larmorx are run (the parity suite puts the oracle cache's way in its place).
START = subprocess.run


def larmorx(args: argparse.Namespace) -> tuple[list[str], dict[str, str]]:
    """Larmorx's command, and what it finds in its environment."""
    command = getattr(args, "command", None)
    mode = "fix" if args.fix else "reproduce"
    env = {"LARMORX_UPSTREAM_DEFECTS": mode, "OMP_NUM_THREADS": str(args.threads)}
    return (shlex.split(command) if command else [str(args.port)]), env


class Room:
    """At most so many bytes of outputs at a time; what needs more than half of them runs alone."""

    def __init__(self, most: int) -> None:
        self.most, self.used, self.changed = most, 0, threading.Condition()

    @contextlib.contextmanager
    def of(self, folder: Path) -> Iterator[None]:
        # Two or three outputs beside one another, each larger than its files (floats, tilted images).
        need = 5 * sum(p.stat().st_size for p in folder.rglob("*") if p.is_file())
        need = self.most if need > self.most // 2 else need
        with self.changed:
            self.changed.wait_for(lambda: self.used + need <= self.most)
            self.used += need
        try:
            yield
        finally:
            with self.changed:
                self.used -= need
                self.changed.notify_all()


def run(
    command: list[str], folder: Path, out: Path, perturb: int = 0, own: dict | None = None
) -> tuple:
    """The exit status and what was printed, the output's folder masked. ``own``: larmorx's variables."""
    # (Nobody's own settings file.)
    env = dict(os.environ) | {"HOME": str(out.parent)} | (own or {})
    if perturb:
        env |= {"MALLOC_PERTURB_": str(perturb), "GLIBC_TUNABLES": "glibc.malloc.tcache_count=0"}
    out.mkdir(parents=True)
    command = [*command, "-o", str(out), str(folder)]
    try:
        done = START(command, capture_output=True, env=env, timeout=PATIENCE[0])
    except subprocess.TimeoutExpired:
        return "no end", [], [], []
    if done.returncode is None:  # (as the oracle cache tells it)
        return "no end", [], [], []

    def lines(text: bytes) -> list[bytes]:
        text = said(OWN.sub(rb"\1\2\3\4", whole(text.replace(bytes(out), b"OUT"))))
        its = text.splitlines()
        return [named(line) for line in its]

    # (Larmorx's notices follow the last error, which may have no end of line.)
    errors, notice, notes = done.stderr.partition(b"larmorx: upstream defect ")
    noted = [x.decode() for x in (notice + notes).splitlines()]
    return done.returncode, lines(done.stdout), lines(errors), noted


def said(text: bytes) -> bytes:
    """What larmorx says of itself by default, and the program of itself, alike."""
    text = re.sub(
        rb"(dcm2niiX version v1\.0\.20241211) (?: \(JP2:OpenJPEG\) \(JP-LS:CharLS\))? *\S+ \S+ \([^)\n]*\)",
        rb"\1",
        text,
    )
    return OURS.sub(lambda m: m[1] or m[3] or m[4] or b"dcm2niix", text)


def files(folder: Path) -> dict[str, Path]:
    its = {str(p.relative_to(folder)): p for p in sorted(folder.rglob("*")) if p.is_file()}
    return {named(whole(os.fsencode(name))).decode(): p for name, p in its.items()}


def alike(a: Path, b: Path) -> bool:
    if a.name in ("README.md", "dataset_description.json") and b"larmorx" in b.read_bytes():
        return True  # (larmorx's own words, by default)
    if a.suffix == ".json":
        return whole(a.read_bytes()) == said(whole(b.read_bytes()))
    if a.suffix == ".txt":  # its line begins with its own path
        own = [
            re.sub(rb"^.*?/tmp\w+/(?:c\d/)?[abc]/", b"OUT/", whole(p.read_bytes())) for p in (a, b)
        ]
        return own[0] == own[1] or BUILD.sub(b"", own[0]) == said(own[1])
    if a.suffix in (".nhdr", ".nrrd"):  # the first names the file with the voxels
        return whole(a.read_bytes()) == said(whole(b.read_bytes()))
    image = a.name.endswith((".nii", ".nii.gz"))
    return filecmp.cmp(a, b, False) or (image and header(a) == header(b))


def unpacked(path: Path) -> bytes:
    """A file's bytes; a compressed image's own."""
    data = path.read_bytes()
    return gzip.decompress(data) if path.name.endswith(".nii.gz") else data


def header(path: Path) -> tuple[bytes, bytes]:
    """An image: its header, where no number (``nan``) has no sign, and its voxels."""
    data = unpacked(path)
    big = data[:4] == b"\0\0\x01\x5c"  # (--big-endian y)
    its = np.frombuffer(data[:352], ">f4" if big else "<f4").copy()
    its[np.isnan(its)] = np.nan
    return its.tobytes(), data[352:]


# Values of a sidecar the program may take from memory it never set: a defect's name, the keys.
UNSET = {
    "DCM-11": ["TablePosition"],
    "DCM-67": ["PatientBirthDate"],
    "DCM-69": ["TagPlane", "DecayFactor", "FrameTimesStart", "FrameDuration", "FrameReferenceTime"],
    "DCM-73": ["ParallelReductionFactorOutOfPlane"],
    "DCM-80": ["NumberOfDiffusionT2GE"],
    "DCM-104": ["RepetitionTime", "PhilipsRWVSlope", "PhilipsRWVIntercept"],
    "DCM-122": ["FrameDuration", "RepetitionTime"],
}


def entries(text: bytes) -> list[tuple[str, bytes]]:
    """A sidecar's keys, each with its lines."""
    parts = re.split(rb'^\t"([^"]*)"', text, flags=re.MULTILINE)
    return [(k.decode(errors="replace"), v) for k, v in zip(parts[1::2], parts[2::2], strict=True)]


def never_set(a: bytes, b: bytes, noted: list[str]) -> bool:
    """Whether two sidecars differ in such values only."""
    keys = [k for name, its in UNSET.items() if any(name in x for x in noted) for k in its]
    kept = [[e for e in entries(whole(t)) if not e[0].startswith(tuple(keys))] for t in (a, b)]
    return bool(keys) and kept[0] == kept[1]


def hangs_on_memory(noted: str, given: list[str]) -> bool:
    """Whether the program's whole answer hangs on memory it never set: a voxel's size (DCM-41), a PAR file's
    version from the file before (DCM-113); the range of an image whose other frames are such memory, where
    the voxels are stretched over their type's range (DCM-26 and ``-l``)."""
    return "DCM-41" in noted or "DCM-113" in noted or ("DCM-26" in noted and "-l" in given)


# A line whose test reads memory never set (DCM-21).
ORDER = b"Warning: Unable to determine slice order from CSA tag MosaicRefAcqTimes"


# The same in JNIfTI files, as text and in binary form.
ORDER_TOLD = re.compile(
    rb'"SliceType":\t"[^"]*"|(?<=SliceTypeSU)(\x00|[\x04\x05](?:seq|alt2?)[+-])'
)


def whole(text: bytes) -> bytes:
    """A number too large for an ``int``, as x86 turns it and as larmorx's clamps do; and what is no number
    without its sign."""
    return text.replace(b"-2147483648", b"2147483647").replace(b"-nan", b"nan")


def ascii_only(text: bytes) -> bytes:
    """What a command that prints text can give of a file's own bytes (Python's streams hold no others)."""
    return re.sub(rb"[\x80-\xff]+", b"?", text)


def named(text: bytes) -> bytes:
    """A line or a name in UTF-8: the program makes folders of a study's own bytes."""
    try:
        text.decode()
    except UnicodeDecodeError:
        return text.decode("latin-1").encode()
    return text


def first(a: list[bytes], b: list[bytes]) -> str:
    for i in range(max(len(a), len(b))):
        x, y = (v[i] if i < len(v) else b"(nothing)" for v in (a, b))
        if x != y:
            return f"line {i + 1}: {x[:220]!r} | {y[:220]!r}"
    return ""


def listed(folder: Path, name: Path) -> Path:
    """The folder's DICOM files in the order of their names, as a list both programs take."""
    from larmorx import dicom

    name.write_text("".join(f"{p}\n" for p in dicom.find_files(folder)), "utf-8")
    return name


def compare(folder: Path, options: str, args: argparse.Namespace) -> tuple:
    given = shlex.split(options)
    with args.room.of(folder), tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
        at = Path(scratch)
        if getattr(args, "listed", False):
            folder, given = listed(folder, at / "list.txt"), ["-s", "y", *given]
        program = [str(getattr(args, "program", PROGRAM)), "-b", "n", "-z", "n", *given]
        port, own = larmorx(args)
        theirs = run(program, folder, at / "a")
        ours = run([*port, "-b", "n", "-z", "n", *given], folder, at / "b", own=own)
        if getattr(args, "command", None):
            theirs, ours = (
                (x[0], [ascii_only(t) for t in x[1]], [ascii_only(t) for t in x[2]], x[3])
                for x in (theirs, ours)
            )
        made, found = files(at / "a"), files(at / "b")
        different, unset = [], []
        if isinstance(theirs[0], int) and theirs[0] < 0:
            return len(made), [], [f"the program crashed ({theirs[0]})"], ours[3]
        if theirs[0] == "no end" != ours[0]:
            return len(made), [], ["the program crashed (it never ends)"], ours[3]
        other = [n for n in made if n in found and not alike(made[n], found[n])]
        if set(made) != set(found) or other or theirs[:3] != ours[:3]:
            # (What stands in memory never set is not the same every time: up to three more runs.)
            for k, perturb in enumerate((165, 0, 90)):
                again = run(program, folder, at / f"c{k}" / "c", perturb)
                if getattr(args, "command", None):
                    again = again[0], *([ascii_only(t) for t in x] for x in again[1:3]), again[3]
                filled = files(at / f"c{k}" / "c")
                if again[:3] != theirs[:3] or set(filled) != set(made):
                    break
                if not all(alike(made[n], filled[n]) for n in made):
                    break
            steady = set(made) == set(filled)  # or which images there are hangs on memory never set
            for name in sorted(set(made) ^ set(found)):
                what = f"{name} only {'the program' if name in made else 'larmorx'}"
                (different if steady else unset).append(what)
            for name in other:
                same = name in filled and alike(made[name], filled[name])
                a, b = (unpacked(its[name]) for its in (made, found))
                same = same and not (name.endswith(".json") and never_set(a, b, ours[3]))
                if any("DCM-21" in x for x in ours[3]):  # the order of the slices (slice_code)
                    same = same and not (a[:122] == b[:122] and a[123:] == b[123:])
                    same = same and ORDER_TOLD.sub(b"", a) != ORDER_TOLD.sub(b"", b)
                if any("DCM-104" in x for x in ours[3]) and name.endswith((".nii", ".nii.gz")):
                    same = same and not (
                        a[:92] == b[:92] and a[96:] == b[96:]
                    )  # (the volumes' step)
                where = next(
                    (i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y),
                    min(len(a), len(b)),
                )
                what = f"{name} byte {where} of {len(a)} ({len(b)})"
                (different if same else unset).append(what)
            for i, what in ((0, "status"), (1, "printed"), (2, "errors")):
                if theirs[i] == ours[i]:
                    continue
                text = f"{theirs[0]} {ours[0]}" if i == 0 else first(theirs[i], ours[i])
                same = theirs[i] == again[i]
                if same and i and any("DCM-21" in x for x in ours[3]):
                    a, b = ([x for x in v[i] if x != ORDER] for v in (theirs, ours))
                    same = a != b
                (different if same else unset).append(f"{what} {text}")
        if hangs_on_memory(" ".join(ours[3]), given):
            different, unset = [], [*unset, *different]
        return len(made), different, unset, ours[3]


def freesurfer(folder: Path, options: str, args: argparse.Namespace) -> tuple:
    """The series of some of the folder's files as FreeSurfer gets them."""
    below = [folder, *sorted(p for p in folder.rglob("*") if p.is_dir())]
    chosen = []
    for at in below:
        its = sorted(p for p in at.iterdir() if p.is_file() and p.name[0] != ".")
        its = [
            p
            for p in its
            if p.suffix not in (".json", ".md", ".sh", ".py", ".txt", ".bval", ".bvec")
        ]
        n = args.per_folder
        if len(its) > n:
            its = [its[round(i * (len(its) - 1) / max(n - 1, 1))] for i in range(n)]
        chosen += [p for p in its if p.stat().st_size > 300]
    home = args.oracle / "bin"
    port = str(args.port.with_name("freesurfer_series"))
    images, different, unset, noted = 0, [], [], []
    # Where FreeSurfer's build says where it is in its source, and its own copy's other wording.
    place = re.compile(rb"(nii_flipZ\(\) when sliceDir < 0 )\(.*\)")

    def lines(command: list[str], env: dict | None = None) -> tuple:
        # (FreeSurfer's side writes gradient tables into the folder it is run in.)
        with tempfile.TemporaryDirectory(dir=args.scratch) as own:
            done = subprocess.run(command, capture_output=True, timeout=1800, env=env, cwd=own)
        out = [place.sub(rb"\1", x) for x in done.stdout.splitlines()]
        return done.returncode, out, done.stderr.splitlines()

    for path in chosen:
        given = [str(path), *([options] if options else [])]
        theirs = lines([str(args.theirs or home / "series_dump_fs"), *given])
        fix = ["--fix"] * args.fix + ["--copy"] * bool(args.theirs)
        ours = lines([port, *fix, "--threads", str(args.threads), *given])
        noted += [x.decode() for x in ours[2] if x.startswith(b"larmorx: ")]
        images += sum(x.startswith(b"@ header") for x in ours[1])
        if theirs[0] < 0:
            unset.append(f"{path.name} the program crashed ({theirs[0]})")
        elif theirs[1] != ours[1]:
            env = dict(os.environ) | {"MALLOC_PERTURB_": "165"}
            env |= {"GLIBC_TUNABLES": "glibc.malloc.tcache_count=0"}
            again = lines([str(home / "series_dump_fs_pattern"), *given], env)
            what = f"{path.relative_to(folder)} {first(theirs[1], ours[1])}"
            plain = theirs if not args.theirs else lines([str(home / "series_dump_fs"), *given])
            memory = any(b"DCM-113" in x for x in ours[2])
            (unset if again[1] != plain[1] or memory else different).append(what)
    return images, different, unset, noted


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument("--each", action="store_true", help="every folder that holds files")
    ap.add_argument("--options", action="append")
    ap.add_argument("--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211")
    ap.add_argument("--program", type=Path, default=PROGRAM, help="dcm2niix itself")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--command", help="larmorx's command, in place of --port's example")
    ap.add_argument("--fix", action="store_true")
    ap.add_argument(
        "--listed", action="store_true", help="the files in the order of their names, for both"
    )
    ap.add_argument("--freesurfer", action="store_true")
    ap.add_argument("--theirs", type=Path, help="another build of FreeSurfer's side")
    ap.add_argument("--per-folder", type=int, default=2)
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument(
        "--room", type=float, default=4, help="GB of outputs in the scratch folder at a time"
    )
    ap.add_argument("--patience", type=float, default=PATIENCE[0], help="s a run may take")
    ap.add_argument("--show", type=int, default=6, help="differences to show of a folder")
    args = ap.parse_args()
    args.room = Room(int(args.room * 1e9))
    PATIENCE[0] = args.patience
    qa = WORKSPACE / "oracles/inputs/dcm2niix/qa"
    data = args.data or sorted(p for p in qa.iterdir() if p.is_dir())
    if args.each:
        data = [d for top in data for d in [top, *sorted(p for p in top.rglob("*") if p.is_dir())]]
        data = [d for d in data if any(p.is_file() for p in d.iterdir())]
    usual = [""] if args.freesurfer else ["-f %s_%r"]
    cases = [(d, o) for o in args.options or usual for d in data]
    noted, images, same, wrong = collections.Counter(), 0, 0, 0
    memory = crashed = 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        one = freesurfer if args.freesurfer else compare
        results = pool.map(lambda c: one(*c, args), cases)
        for (folder, options), (n, different, unset, notes) in zip(cases, results, strict=True):
            images += n
            noted.update({m.group() for x in notes if (m := re.search(r"DCM-\d+", x))})
            same += not different
            crashed += any("the program crashed" in x for x in unset)
            memory += bool(unset) and not any("the program crashed" in x for x in unset)
            if different or unset:
                print(f"{folder} {options}")
            if different:
                wrong += 1
                for line in different[: args.show]:
                    print("    ", ascii(line)[1:-1])
            for line in unset[: args.show]:
                print("     (never set by the program)", line)
    print(f"folders {len(cases)}, files {images}, the same {same}, different {wrong}")
    print(
        f"of the same ones: {memory} with something the program never set, {crashed} where it crashed"
    )
    print("defects noted:", dict(sorted(noted.items())))
    return int(bool(wrong) and not args.fix)


if __name__ == "__main__":
    sys.exit(main())
