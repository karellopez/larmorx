# SPDX-License-Identifier: Apache-2.0
"""`mri_ca_normalize` on real heads with FreeSurfer's own atlas (README.md).

    python -P heads.py recorded --candidate '<command line>' [--only <heads>]
        recon-all's call on the recorded heads, against the files and the lines recon-all recorded; FreeSurfer does not run
    python -P heads.py changed --candidate '<command line>' [--only <names>] [--jobs 2]
        FreeSurfer's program beside the candidate on heads changed by the case's own seed (a ramp of 6 % from side to
        side, noise of 1.5), so that nothing can be fitted to them beforehand; in both of larmorx's modes

A candidate's ``{mode}`` becomes ``reproduce`` (which must give FreeSurfer's results) and ``fix``.
"""

from __future__ import annotations

import argparse
import gzip
import importlib.util
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zlib
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from larmorx_validation.parity import freesurfer_words

HERE = Path(__file__).resolve().parent
N = 256


def load(name: str, path: Path) -> object:
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


probe = load("canorm_probe", HERE.parent / "freesurfer-mri-ca-normalize-probe" / "compare.py")
probe.DIAG_ARG = freesurfer_words.WATCHING  # (what no official program is given)

HEADS = ("ds000005", "ds000228", "ds002422", "ds004173", "ds005003", "ds005454")
CALL = "-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz"
END = "-mask brainmask.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz"
#: Each case: the head, its arguments.
CASES = {
    **{f"plain-{h[2:]}": (h, CALL) for h in HEADS},
    "halves": ("ds000005", f"-fsamples fs.mgz -n 2 -c c.mgz {END}"),
    "halves-morph": ("ds005003", "-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz"),
    "samples-morph": ("ds004173", "-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz"),
    "samples-float": ("ds002422", "-fsamples fs.mgz -n 2 -c c.mgz -mask brainmask.mgz float.mgz {atlas} transforms/talairach.m3z norm.mgz"),
    "samples": ("ds005454", f"-fsamples fs.mgz -nsamples ns.mgz -W -n 2 {END}"),
    "novar-prior": ("ds000228", f"-novar -prior 0.4 -extra_norm 0.15 -n 4 -c c.mgz {END}"),
    "example": ("ds004173", f"-example ex.mgz exseg.mgz -c c.mgz {END}"),
    "renorm": ("ds002422", f"-renorm re.txt -rh -c c.mgz {END}"),
    "left-out": ("ds000005", f"-lh -nocerebellum -c c.mgz {END}"),
    "aseg": ("ds005003", f"-aseg aseg.mgz 0.5 -c c.mgz {END}"),
    "seg": ("ds000228", f"-seg aseg.mgz {END}"),
    "seg-float": ("ds005454", "-seg aseg.mgz -mask brainmask.mgz float.mgz none none norm.mgz"),
    "long": ("ds004173", f"-long aseg.mgz -n 2 -nsamples ns.mgz {END}"),
    "read-control": ("ds002422", f"-r given.mgz -n 2 -c c.mgz {END}"),
    "file": ("ds000005", f"-f control.dat -sigma 3 -n 2 -c c.mgz {END}"),
    "file-only": ("ds005454", f"-fonly control.dat {END}"),
    "tissues": ("ds000228", f"-flash fp.txt -tr 20 -alpha 30 -te 3 -c c.mgz {END}"),
    "edits": ("ds005003", f"-noedit 1 -dilate 2 -n 1 {END}"),
    "t2": ("ds004173", "-amask aseg.mgz t2.mgz 120 -c c.mgz nu.mgz {atlas} transforms/talairach.lta norm.mgz"),
    "float": ("ds000005", "-c c.mgz -mask brainmask.mgz float.mgz {atlas} transforms/talairach.lta norm.mgz"),
    "short": ("ds002422", "-c c.mgz -mask brainmask.mgz short.mgz {atlas} transforms/talairach.lta norm.mgz"),
    "odd": ("ds005454", "-c c.mgz -mask oddmask.mgz odd.mgz {atlas} transforms/talairach.lta norm.mgz"),
    "odd-seg": ("ds000228", "-seg oddseg.mgz -mask oddmask.mgz odd.mgz none none norm.mgz"),
    "morph": ("ds005454", "-c c.mgz -mask brainmask.mgz nu.mgz {atlas} transforms/talairach.m3z norm.mgz"),
}  # fmt: skip
WRITTEN = {
    "re.txt": "2 104\n41 103\n10 91\n49 90\n4 24\n43 25\n17 72\n53 71\n",
    "fp.txt": "2 790 1050\n41 790 1050\n3 1250 980\n42 1250 980\n4 2900 1100\n43 2900 1100\n",
    "control.dat": "28 -20 30\n-30 -22 31\n25 10 28\n-26 9 27\n24 -60 25\ninfo\nnumpoints 5\nuseRealRAS 0\n",
}


def runs() -> Path:
    return probe.workspace() / "oracles" / "freesurfer-8.2.0" / "runs"


def subject(head: str) -> Path:
    folder = next(iter(sorted(runs().glob(f"{head}*-classic")))) / "subjects"
    return next(p for p in folder.glob("sub-*") if (p / "mri/norm.mgz").is_file())


def atlas() -> str:
    return str(probe.workspace() / probe.FS_HOME / "average" / probe.ATLAS)


# ------------------------------------------------------------------------------------ the changed heads


def volume(path: Path) -> tuple[bytes, np.ndarray, bytes]:
    """An image of 256 voxels a side: its header, its voxels (z, y, x), what follows them."""
    data = gzip.decompress(path.read_bytes())
    kind = {0: ">u1", 1: ">i4", 3: ">f4", 4: ">i2"}[struct.unpack(">5i", data[4:24])[4]]
    assert struct.unpack(">4i", data[4:20]) == (N, N, N, 1), path
    a = np.frombuffer(data, kind, N**3, 284).reshape(N, N, N)
    return data[:284], a, data[284 + a.nbytes :]


def packed(head: bytes, a: np.ndarray, tail: bytes) -> bytes:
    kind = {"u1": 0, "i4": 1, "f4": 3, "i2": 4}[a.dtype.str[1:]]
    d, h, w = a.shape
    head = head[:4] + struct.pack(">5i", w, h, d, 1, kind) + head[24:]
    return gzip.compress(head + a.tobytes() + tail, 1, mtime=0)


def changed(name: str, head: str) -> tuple[bytes, np.ndarray, bytes]:
    """The head's image with the case's ramp and noise, as real numbers."""
    first, a, tail = volume(subject(head) / "mri" / "nu.mgz")
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    ramp = 1 + 0.06 * (np.arange(N) - 127.5) / 127.5
    return first, np.where(a > 0, a * ramp + rng.normal(0, 1.5, a.shape), 0), tail


def dark_edges(a: np.ndarray) -> np.ndarray:
    """An image of bytes with dark outermost voxels (beside a bright one there FreeSurfer reads past the volume)."""
    a = a.astype(np.uint8)
    for k in (0, 1, -2, -1):
        a[k], a[:, k], a[:, :, k] = 0, 0, 0
    return a


def shifted(a: np.ndarray, size: tuple[int, int, int]) -> np.ndarray:
    return a[: size[0], : size[1], : size[2]]


def halves(text: str) -> str:
    """A transform whose way back has three decimals: some of the atlas's points fall on the edge between two voxels."""
    rows = text.split("1 4 4\n")[1].split("\n")
    m = np.array([[float(v) for v in r.split()] for r in rows[:4]])
    back = np.linalg.inv(m) @ np.diag([2.0, 2, 2, 1])
    back[:3] = np.round(back[:3], 3)
    m = np.diag([2.0, 2, 2, 1]) @ np.linalg.inv(back)
    new = [" ".join(f"{v:.15e}" for v in r) + " " for r in m]
    return text.replace("\n".join(rows[:4]), "\n".join(new))


def inputs(d: Path, name: str) -> None:
    """The files the case's arguments name."""
    head, args = CASES[name]
    mri = subject(head) / "mri"
    words = set(args.split())
    shutil.rmtree(d, ignore_errors=True)
    (d / "transforms").mkdir(parents=True)
    other = subject("ds000005" if head != "ds000005" else "ds005454") / "mri"
    first, a, tail = changed(name, head)
    whole = np.clip(np.rint(a), 0, 255).astype(np.uint8)
    size = (N, N - 1, N - 1)
    make: dict[str, Callable[[], bytes]] = {
        "nu.mgz": lambda: packed(first, whole, tail),
        "float.mgz": lambda: packed(first, a.astype(">f4"), tail),
        "short.mgz": lambda: packed(first, np.rint(a * 1.7 - 20).astype(">i2"), tail),
        "odd.mgz": lambda: packed(first, shifted(whole, size), tail),
        "t2.mgz": lambda: packed(first, dark_edges(np.where(whole > 0, 255 - whole, 0)), tail),
        "aseg.mgz": lambda: (mri / "aseg.auto_noCCseg.mgz").read_bytes(),
        "brainmask.mgz": lambda: (mri / "brainmask.mgz").read_bytes(),
        "given.mgz": lambda: (mri / "ctrl_pts.mgz").read_bytes(),
        "ex.mgz": lambda: (other / "nu.mgz").read_bytes(),
        "exseg.mgz": lambda: (other / "aseg.auto_noCCseg.mgz").read_bytes(),
        "oddmask.mgz": lambda: odd(mri / "brainmask.mgz", size),
        "oddseg.mgz": lambda: odd(mri / "aseg.auto_noCCseg.mgz", size),
        "transforms/talairach.m3z": lambda: (mri / "transforms/talairach.m3z").read_bytes(),
        "transforms/talairach.lta": lambda: lta(name, mri).encode(),
    }
    for word in words:
        if word in make:
            (d / word).write_bytes(make[word]())
        elif word in WRITTEN:
            (d / word).write_text(WRITTEN[word], encoding="utf-8")


def lta(name: str, mri: Path) -> str:
    text = (mri / "transforms/talairach.lta").read_text(encoding="utf-8")
    return halves(text) if name == "halves" else text


def odd(path: Path, size: tuple[int, int, int]) -> bytes:
    head, a, tail = volume(path)
    return packed(head, shifted(a, size), tail)


def one(name: str, args: argparse.Namespace) -> tuple[bool, str]:
    root = probe.workspace() / "oracles" / "inputs" / "fs-canorm-heads"
    inputs(root / "in" / name, name)
    # (each input's name in the first line of a copy would differ: the call's own words)
    words = [w.replace("{atlas}", atlas()) for w in CASES[name][1].split()]
    case = probe.Case(words, folder=f"in/{name}")
    work = root / f"work-{args.tag}"
    env = probe.base_env(root) | {"OMP_NUM_THREADS": "1"}
    probe.KEEP = args.keep
    ctx = probe.fsfiles.Context(any_directory=True)
    since = time.monotonic()
    number = list(CASES).index(name)
    modes = ("reproduce", "fix")
    row = probe.run_case(number, case, root, work, env, args.candidate.split(), modes, ctx, "fs-canorm-heads")  # fmt: skip
    if not args.keep:
        shutil.rmtree(work / f"{number:04d}", ignore_errors=True)
    exact = row["reproduce"]
    fix = row["fix"]
    undefined = sorted(set(exact["notices"]) & probe.NOT_COMPARABLE)
    good = not exact["differ"] and (not fix["differ"] or bool(fix["notices"]))
    said = "same" if not exact["differ"] else "DIFFERENT: " + "; ".join(exact["differ"])
    if exact["differ"] and undefined:
        said = "undefined (" + ", ".join(undefined) + "): " + said
        good = True
    text = f"{name}: status {row['official_exit']}, {said} ({time.monotonic() - since:.0f} s)"
    if fix["differ"]:
        text += (
            f"\n    fix: {'; '.join(fix['differ'])} [{', '.join(fix['notices']) or 'NO NOTICE'}]"
        )
    return good, text


# ------------------------------------------------------------------------------------ the recorded heads


def lines_of_the_step(log: str) -> list[str]:
    """What the step printed, from its first line to its last."""
    out: list[str] = []
    for line in log.splitlines():
        if line.startswith("writing control point volume to"):
            out = []
        out.append(line)
        if line.startswith("normalization took") and out[0].startswith("writing control point"):
            return out[:-1]
    return []


def recorded(name: str, args: argparse.Namespace) -> tuple[bool, str]:
    s = subject(name)
    with tempfile.TemporaryDirectory(prefix="canorm-", dir=args.scratch) as tmp:
        d = Path(tmp)
        (d / "transforms").mkdir()
        for f in ("nu.mgz", "brainmask.mgz", "transforms/talairach.lta"):
            shutil.copyfile(s / "mri" / f, d / f)
        call = CALL.replace("{atlas}", atlas()).split()
        since = time.monotonic()
        p = subprocess.run([*args.candidate.replace("{mode}", "reproduce").split(), *call], cwd=d,
                           env=probe.base_env(d), capture_output=True, text=True, stdin=subprocess.DEVNULL)  # fmt: skip
        took = time.monotonic() - since
        off = [] if p.returncode == 0 else [f"status {p.returncode}"]
        ctx = probe.fsfiles.Context(any_directory=True)
        for f in ("norm.mgz", "ctrl_pts.mgz"):
            if not (d / f).is_file():
                off.append(f"{f} is missing")
                continue
            c = probe.fsfiles.compare(s / "mri" / f, d / f, ctx, name=f)
            if not c.same:
                off.append(f"{f}: {c.verdict} {c.detail[:200]}")
        log = (s / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
        lines = lines_of_the_step(log)
        mine = lines_of_the_step(p.stdout)
        if not lines or lines != mine:
            n = sum(a != b for a, b in zip(lines, mine, strict=False)) + abs(len(lines) - len(mine))
            off.append(f"{n} of {len(lines)} lines")
    m = re.search(r"normalization took (\d+) minutes and (\d+) seconds", log)
    theirs = 60 * int(m[1]) + int(m[2]) if m else -1
    said = "same" if not off else "DIFFERENT: " + "; ".join(off)
    return (
        not off,
        f"{name}: {said} ({len(lines)} lines; {took:.1f} s, recon-all's log {theirs} s)",
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("what", choices=("recorded", "changed"))
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--jobs", type=int, default=2, help="cases at once")
    ap.add_argument("--tag", default="candidate", help="the name of the work folder")
    ap.add_argument("--keep", action="store_true", help="keep every side's files there")
    ap.add_argument("--scratch", help="where the recorded heads' copies go")
    args = ap.parse_args()
    all_names = HEADS if args.what == "recorded" else tuple(CASES)
    names = [n for n in all_names if not args.only or n in args.only.split(",")]
    run = recorded if args.what == "recorded" else one
    differ = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for same, text in pool.map(lambda n: run(n, args), names):
            differ += not same
            print(text, flush=True)
    print(f"HEADSDONE {differ} of {len(names)} differ")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main())
