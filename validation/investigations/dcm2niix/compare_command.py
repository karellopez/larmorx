# SPDX-License-Identifier: Apache-2.0
"""Compare the command ``larmorx dcm2niix`` with the program, call by call: random arguments, right ones
and wrong ones, in every order.

    python -P validation/investigations/dcm2niix/compare_command.py --data FOLDER ... [--count N] [--seed S]

Each call runs in a folder of its own with a home of its own, half of them with a settings file, on one of
``--data``'s folders (``made_series.py``), a file of one, none, or one that is not there. Compared: the
exit status, both streams (times masked), and every file left, the settings file and new folders included.
A call that differs runs once more with the program's memory filled with a pattern: what the program never
set is counted apart. ``--command "larmorx dcm2niix"``: the command itself, as it is installed, in place of the
crate's example (the name in the usage's line is each program's own). ``-u`` is never among the arguments: the program asks the internet then. Exit status
1 when something differs.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import gzip
import os
import random
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from compare_series import ORDER, ascii_only, larmorx, named, never_set, whole

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
TIMES = re.compile(rb"(required) [\d.]+ (seconds)(?: \([\d.]+ (for core code\)))?")
# (The help calls the program by its name, larmorx's command by its own.)
USAGE = re.compile(rb"^(usage: |  )larmorx (?=dcm2niix )", re.MULTILINE)
YES_NO = ["y", "n", "Y", "N", "0", "1", "2", "3", "4", "o", "O", "i", "I", "l", "j", "b", "h", "H"]
# How the program and larmorx are run (the parity suite puts the oracle cache's way in its place).
START = subprocess.run
ODD = ["", "q", "yes", "no", "-", "9", "é", "x y"]
NAMES = [
    "%s", "%s_%r", "%f_%p_%t_%s", "%s.dcm", "", "%", "x%5s", "%4r_%o.dcm", "a/%s", "%t/%s_%p", ".%s", "%h",
    "%v_%s", "%z%q%x%y%w", "%u", "%A%B%C%D%E%G%I%J%K%L%M%N", "../%s", "%s%%", "%d", "a b$c`d", "%2s%3r",
]  # fmt: skip
LETTERS = "abdegijlmnpqrstvwxyz"
SETTINGS = [
    "isGZ=1\nisMaximize16BitRange=1\nisBIDS=0\nfilename=%s_own\n",
    "isGZ=0\nisMaximize16BitRange=0\nisBIDS=1\nfilename=%f %s\n",
    "filename=%d\nisMaximize16BitRange=7\n\n  isGZ=1\nisBIDS\n",
    "isGZ= 1x\nother=3\nisBIDS=-1\nfilename=\nisGZ=0\n",
    "",
    "nothing here",
]


def option(rng: random.Random) -> list[str]:
    """One option, mostly with a value it takes."""
    value = rng.choice(YES_NO if rng.random() < 0.93 else ODD)
    kind = rng.random()
    if kind < 0.6:
        return [f"-{rng.choice(LETTERS)}", value]
    if kind < 0.7:
        return ["-f", rng.choice(NAMES)]
    if kind < 0.75:
        return [rng.choice(["-ba", "-bi", "-bv", "-bx", "-by"]), rng.choice([value, "M2", "a-b"])]
    if kind < 0.8:
        return ["-c", rng.choice(["", "VIP", "a comment of more than twenty-four letters", "Café"])]
    if kind < 0.84:
        return ["-n", rng.choice(["-1", "1", "2", "3.0", "17", "word", "1e1", ""])]
    if kind < 0.88:
        return [rng.choice(["-1", "-2", "-6", "-9", "-10", "-11", "-15", "-3x"])]
    if kind < 0.92:
        return [rng.choice(["--terse", "--ignore_trigger_times", "--big-endian", "--progress"])]
    if kind < 0.96:
        return [rng.choice(["--big-endian", "--progress", "--diffCyclingModeGE"]), value]
    return [
        rng.choice(["-h", "--help", "-help", "--version", "--xml", "-", "--", "-k", "-O", "word"])
    ]


def call(rng: random.Random, data: list[Path]) -> tuple[list[str], str | None]:
    """The arguments of a call and the settings file it finds."""
    args = [a for _ in range(rng.choice([0, 1, 1, 2, 3, 4, 6])) for a in option(rng)]
    folder = str(rng.choice(data))
    where = rng.random()
    if where < 0.7:
        args += [folder + rng.choice(["", "", "/"])]
    elif where < 0.75:
        its = sorted(p for p in Path(folder).rglob("*") if p.is_file())
        args += [str(rng.choice(its))] if its else []
    elif where < 0.79:
        args += [rng.choice(["nowhere", "", "/", "own/.dcm2nii.ini"][:2])]
    elif where < 0.83:
        args += [folder, folder]
    out = rng.random()
    if out < 0.75:
        args = ["-o", rng.choice(["out", "out/", "out"]), *args]
    elif out < 0.79:
        args = ["-o", "missing", *args]
    return args, rng.choice(SETTINGS) if rng.random() < 0.3 else None


def run(
    command: list[str],
    settings: str | None,
    scratch: Path,
    data: list[Path],
    perturb: bool = False,
    own: dict[str, str] | None = None,
) -> tuple:
    with tempfile.TemporaryDirectory(dir=scratch) as name:
        at = Path(name)
        for folder in ("own", "work", "work/out"):
            (at / folder).mkdir()
        # (A copy of the data: without ``-o`` the images go beside them. The files are made in one order, as
        # the disk may list them by it.)
        used = [p for p in data if any(str(p) in a for a in command)]
        for folder in used:
            shutil.copytree(folder, at / "data" / folder.name)
        for folder in used:
            command = [a.replace(str(folder), str(at / "data" / folder.name)) for a in command]
        if settings is not None:
            (at / "own/.dcm2nii.ini").write_text(settings)
        env = dict(os.environ) | {"HOME": str(at / "own")} | (own or {})
        if perturb:
            env |= {"MALLOC_PERTURB_": "165", "GLIBC_TUNABLES": "glibc.malloc.tcache_count=0"}
        done = START(command, capture_output=True, env=env, cwd=at / "work", timeout=300)
        streams = [
            TIMES.sub(rb"\1 # \2 \3", USAGE.sub(rb"\1", whole(s.replace(os.fsencode(at), b"AT"))))
            for s in (done.stdout, done.stderr)
        ]
        errors, notice, notes = streams[1].partition(b"larmorx: upstream defect ")
        left = {
            named(whole(os.fsencode(p.relative_to(at)))): whole(
                p.read_bytes().replace(os.fsencode(at), b"AT")
            )
            if p.is_file()
            else None
            for p in sorted(at.rglob("*"))
        }
        return done.returncode, streams[0], errors, left, (notice + notes).decode()


def settled(name: bytes, data: bytes, noted: str) -> bytes:
    """An image whose numbers that are none have no sign, and without the order of its slices where that
    hangs on memory never set (DCM-21)."""
    if not name.endswith((b".nii", b".nii.gz")):
        return data
    data = bytearray(gzip.decompress(data) if name.endswith(b".gz") else data)
    its = np.frombuffer(data, "<f4", 88)
    its[np.isnan(its)] = np.nan
    if "DCM-21" in noted and len(data) > 122:
        data[122] = 0
    return bytes(data)


def difference(a: tuple, b: tuple, text: bool = False) -> str:
    """The first thing that differs; ``text``: the streams are text (:func:`ascii_only`)."""
    if a[0] != b[0]:
        return f"status {a[0]} | {b[0]}"
    for which in (1, 2):
        x, y = (ascii_only(v[which]) if text else v[which] for v in (a, b))
        x, y = x.splitlines(), y.splitlines()
        if "DCM-21" in b[4]:  # (a line whose test reads memory never set)
            x, y = ([line for line in v if line != ORDER] for v in (x, y))
        for i in range(max(len(x), len(y))):
            p, q = (v[i] if i < len(v) else b"(nothing)" for v in (x, y))
            if p != q:
                return f"stream {which} line {i + 1}: {p[:160]!r} | {q[:160]!r}"
    if set(a[3]) != set(b[3]):
        return f"files only one makes: {sorted(set(a[3]) ^ set(b[3]))[:4]}"
    other = [n for n in a[3] if a[3][n] != b[3][n]]
    other = [
        n
        for n in other
        if not (a[3][n] and b[3][n] and settled(n, a[3][n], b[4]) == settled(n, b[3][n], b[4]))
    ]
    noted = b[4].splitlines()
    other = [
        n
        for n in other
        if not (n.endswith(b".json") and never_set(a[3][n] or b"", b[3][n] or b"", noted))
    ]
    return f"file {other[0]!r}" if other else ""


def judge(
    given: list[str], settings: str | None, data: list[Path], args: argparse.Namespace
) -> tuple[str, str, int, str]:
    """One call by both: ``same``, ``different``, ``crashed`` or ``never set``, what differs, the program's
    status and larmorx's notices."""
    program = str(args.oracle / "bin/dcm2niix")
    port, own = larmorx(args)
    theirs = run([program, *given], settings, args.scratch, data)
    # (The program names itself by its path's last part.)
    ours = run([*port, *given], settings, args.scratch, data, own=own)
    text = bool(getattr(args, "command", None))
    what = difference(theirs, ours, text)
    kind = "same"
    if what and "DCM-41" in ours[4]:  # (a voxel's size from memory never set)
        kind = "never set"
    elif what:
        kind = "crashed" if theirs[0] < 0 else "different"
        for perturb in (True, False, False):
            if kind == "different":
                again = run([program, *given], settings, args.scratch, data, perturb)
                kind = "never set" if difference(theirs, again, text) else kind
    return kind, what, theirs[0], ours[4]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path, required=True)
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--show", type=int, default=20)
    ap.add_argument("--unset", action="store_true", help="show what the program never set too")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument(
        "--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211-codecs"
    )
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--command", help="larmorx's command, in place of --port's example")
    args = ap.parse_args()
    data = [p.resolve() for p in args.data]
    rng = random.Random(args.seed)
    calls = [call(rng, data) for _ in range(args.count)]
    args.port, args.fix, args.threads = args.port.resolve(), False, 1

    def one(its: tuple[list[str], str | None]) -> tuple:
        return judge(*its, data, args)

    counts, statuses, noted = (collections.Counter() for _ in range(3))
    shown = 0
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for (given, settings), (kind, what, status, notes) in zip(
            calls, pool.map(one, calls), strict=True
        ):
            counts[kind] += 1
            statuses[status] += 1
            noted.update(set(re.findall(r"DCM-\d+", notes)))
            if (kind == "different" or (args.unset and kind == "never set")) and shown < args.show:
                shown += 1
                print(f"{shlex.join(given)}   [{settings!r}]\n     {what}")
    print(f"calls {len(calls)}: {dict(counts)}")
    print(f"exit statuses of the program: {dict(sorted(statuses.items()))}")
    print(f"defects noted: {dict(sorted(noted.items()))}")
    return int(counts["different"] > 0)


if __name__ == "__main__":
    sys.exit(main())
