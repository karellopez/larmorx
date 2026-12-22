# SPDX-License-Identifier: Apache-2.0
"""Parity of ``AntsN4BiasFieldCorrectionFs`` (the clean room of crate larmorx-fs-volumes, written
from ``specs/AntsN4BiasFieldCorrectionFs.md`` around larmorx's own N4 filter) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`).
FreeSurfer runs on one thread, its default: with more its output changes with their number
(FS-1332). No run of the small volumes is stored in the oracle-output cache: the key does not hold
the folder's files.
"""

from __future__ import annotations

import re
import struct
import tempfile
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Files, Lines, content, ids, times_on_threads
from larmorx_validation.parity.freesurfer_mri_info import draw_axes, recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-ants-n4"
PROGRAM = "AntsN4BiasFieldCorrectionFs"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-167", "FS-504")
#: Those that the program keeps by default, and names.
KEPT = ("FS-1335", "FS-1332")
#: The words for a default that differs from FreeSurfer's by the C library's last bits only.
LAST_BITS = "the C library's last bits (GLIBC-07)"


def mask(text: str) -> str:
    """An object's address in ITK's message hidden, and the date of ``--all-info``."""
    return re.sub(r"\(0x[0-9a-f]+\)", "(0x)", text)


def voxels(b: bytes) -> tuple[np.ndarray, bytes] | None:
    """An MGH or NIfTI file's voxels, and everything else in it."""
    if len(b) >= 284 and b[:4] == bytes((0, 0, 0, 1)):
        *shape, kind = struct.unpack(">5i", b[4:24])
        stored, start = mgh.STORED[kind], 284
    elif len(b) >= 352 and b[344:347] == b"n+1":
        end = "<" if b[:4] == struct.pack("<i", 348) else ">"
        shape, kind = struct.unpack(f"{end}8h", b[40:56])[1:], struct.unpack(f"{end}h", b[70:72])[0]
        stored, start = end + {2: "u1", 4: "i2", 8: "i4", 16: "f4", 512: "u2"}[kind], 0
        start = int(struct.unpack(f"{end}f", b[108:112])[0])
    else:
        return None
    count = int(np.prod(np.maximum(shape, 1)))
    end = start + count * np.dtype(stored).itemsize
    return np.frombuffer(b, stored, count, start), b[:start] + b[end:]


#: The largest difference of the default's voxels in the small volumes, as a part of the largest value:
#: the filter's own grid has few voxels there (3 x 8 x 2 in the case that came nearest to 1e-2).
NEAR = 2e-2


def near(mine: Files, theirs: Files) -> str:
    """By default the logarithm and the exponential are correctly rounded, not glibc's: the bias field
    then differs in its last digits (the headers and what follows the voxels are the same)."""
    if sorted(mine) != sorted(theirs):
        return ""
    for name in mine:
        a, b = voxels(mine[name]), voxels(theirs[name])
        if a is None or b is None or a[1] != b[1]:
            return ""
        x, y = (v[0].astype(np.float64) for v in (a, b))
        if not np.array_equal(np.isnan(x), np.isnan(y)):
            return ""
        apart = np.nan_to_num(np.abs(x - y))
        size = np.nanmax(np.abs(y), initial=0)
        # (a whole number may be rounded to the next one, and a rescale multiplies that)
        few = b[0].dtype.kind != "f" and np.mean(apart > 0) < 0.01
        if apart.max(initial=0) > (max(1, size / 30) if few else NEAR * size):
            return ""
    return LAST_BITS


MORE = {"mask": mask, "kept": KEPT, "aborts": True, "near": near}


def head(rng: np.random.Generator, shape: tuple[int, ...], kind: int = mgh.FLOAT) -> np.ndarray:
    """Two tissues and noise in a slow variation of intensity, dark around."""
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape[:3]], indexing="ij"))
    inside = (grid**2).sum(0) < 1.1
    tissue = np.where(np.sin(4 * grid[0] + 1) * np.cos(3 * grid[1]) + grid[2] > 0.1, 100.0, 60.0)
    slow = 1 + 0.35 * grid[0] - 0.2 * grid[1] * grid[2]
    v = np.where(inside, tissue * slow, 3) + rng.normal(size=shape[:3]) * 2
    v = np.stack([v * (f + 1) for f in range(shape[3] if len(shape) > 3 else 1)], axis=-1)
    return np.clip(np.rint(v), 0, 255) if kind == mgh.UCHAR else v


def fill(where: Path) -> None:
    rng = np.random.default_rng(18)
    (where / "dir").mkdir()
    shape = (17, 15, 13)
    v = head(rng, shape)
    zeros = np.where(v < 30, 0, v)
    odd = v.copy()
    odd[3, 4, 5], odd[6, 7, 5], odd[8, 8, 4] = np.nan, np.inf, -np.inf
    inside = (zeros[..., 0] > 0).astype(float)
    some = inside * (0.5 + np.arange(shape[0])[:, None, None] % 3 * 0.25)
    labels = np.where(v[..., 0] > 80, 3, 2) * inside
    other = {"voxel": (1.1, 1.0, 1.0)}
    files = {
        "float.mgz": mgh.mgh(v), "bytes.mgz": mgh.mgh(head(rng, shape, mgh.UCHAR), kind=mgh.UCHAR), "short.mgz": mgh.mgh(v * 20 - 300, kind=mgh.SHORT),
        "int.mgz": mgh.mgh(v * 1000, kind=mgh.INT), "ushort.mgz": mgh.mgh(abs(v) * 300, kind=mgh.USHRT), "zeros.mgz": mgh.mgh(zeros), "odd.mgz": mgh.mgh(odd),
        "frames.mgz": mgh.mgh(head(rng, (12, 12, 12, 2))), "sizes.mgz": mgh.mgh(v, voxel=(0.8, 1.25, 3)), "slab.mgz": mgh.mgh(v[:, :, :3]), "slice.mgz": mgh.mgh(v[:, :, :1]),
        "flat.mgz": mgh.mgh(np.full(shape, 7.0)), "black.mgz": mgh.mgh(np.zeros(shape)), "neg.mgz": mgh.mgh(v - 60), "two.mgz": mgh.mgh(np.where(v > 50, 100.0, 20.0)),
        "oblique.mgz": mgh.mgh(v, axes=((-0.98, 0.1, 0.17), (0.17, 0.05, -0.98), (-0.1, 0.99, 0.03)), centre=(4, -10, 12)), "norot.mgz": mgh.mgh(v, good=0),
        "nosize.mgz": mgh.mgh(v, voxel=(1, 0, 1)), "huge.mgz": mgh.mgh(v * 1e30), "tiny.mgz": mgh.mgh(v * 1e-30), "tags.mgz": mgh.mgh(v, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")]),
        "cut.mgz": mgh.mgh(v)[:900], "text.mgz": b"hello\n", "one.mgz": mgh.mgh(np.full((1, 1, 1), 50.0)), "small.mgz": mgh.mgh(v[:8, :8, :8]),
        "mask.mgz": mgh.mgh(inside, kind=mgh.UCHAR), "part.mgz": mgh.mgh(some), "no.mgz": mgh.mgh(inside * 0), "minus.mgz": mgh.mgh(inside * 2 - 1), "nans.mgz": mgh.mgh(np.where(inside > 0, 1, np.nan)),
        "large.mgz": mgh.mgh(np.pad(inside, ((0, 4), (0, 4), (0, 4)))), "less.mgz": mgh.mgh(inside[:12, :, :]), "wider.mgz": mgh.mgh(inside, **other), "smallmask.mgz": mgh.mgh(inside[:8, :8, :8]),
        "nosizemask.mgz": mgh.mgh(inside, voxel=(1, 1, 0)), "elsewhere.mgz": mgh.mgh(inside, centre=(30, 20, 10)), "few.mgz": mgh.mgh((np.arange(inside.size).reshape(shape) == 1000) * 1.0),
        "next.mgz": mgh.mgh(np.pad(inside, ((0, 1), (0, 0), (0, 2)))),
        "seg.mgz": mgh.mgh(labels, kind=mgh.INT), "fseg.mgz": mgh.mgh(np.where(labels == 3, 1e12, labels + 0.7)), "segframes.mgz": mgh.mgh(np.stack([labels, labels * 0], -1)),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)


#: (which NaN FreeSurfer names first depends on its threads, FS-841)
ONE = "OMP_NUM_THREADS=1"
VOLUMES = ["float", "bytes", "short", "int", "ushort", "zeros", "odd", "sizes", "slab", "flat", "black",
           "neg", "two", "oblique", "norot", "huge", "tiny", "tags", "small"]  # fmt: skip
MASKS = ["mask", "part", "no", "minus", "nans", "large", "less", "wider", "elsewhere", "few", "next", "nosizemask", "frames"]  # fmt: skip
Q = "-t 5 3"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, missing and wrong words", [
        "", "--help", "-h", "--version", "--version --version", "--version -h", "-i", "-i float.mgz", "-o out.mgz", "-i float.mgz -o", "-i -o out.mgz", "float.mgz out.mgz", "-i float.mgz x -o out.mgz",
        "-i float.mgz -o out.mgz x", "--foo", "-x -i float.mgz -o out.mgz", "-i float.mgz -o out.mgz -s", "-i float.mgz -o out.mgz -s x", "-i float.mgz -o out.mgz -s 2.9 -t 1", "-i float.mgz -o out.mgz -s ' +2x' -t 1",
        "-i float.mgz -o out.mgz -s 99999999999", "-i float.mgz -o out.mgz -t", "-i float.mgz -o out.mgz -t 1 x", "-i float.mgz -o out.mgz -t -d uchar", "-i float.mgz -o out.mgz -r 1 2", "-i float.mgz -r 1 2 -o out.mgz",
        "-i float.mgz -o out.mgz -r 1 2 3 4", "-i float.mgz -o out.mgz -r 1 y 3", "-i float.mgz -o out.mgz -r 1e39 1 1", "-i float.mgz -o out.mgz -r 1e-45 1 1", "-i float.mgz -o out.mgz -e 1.5 -t 1", "-i float.mgz -o out.mgz -e q",
        "-i float.mgz -o out.mgz -d", "-i float.mgz -o out.mgz -d short", "-i float.mgz -o out.mgz -d ''", "-i float.mgz -o out.mgz -d UCHAR -t 1", "-i float.mgz -o out.mgz --dtype Float -t 1", "-i float.mgz -o out.mgz -d iNt -t 1",
        "-i float.mgz -o out.mgz -c", "-i float.mgz -o out.mgz -c 100", "-i float.mgz -o out.mgz -c 100 seg.mgz", "-i float.mgz -o out.mgz --rescale-only", "-i float.mgz -o out.mgz --rescale-only x", "--rescale-only",
        "-i float.mgz -i bytes.mgz -o out.mgz -o o2.mgz -t 1", "-i float.mgz -o out.mgz -t 1 -t 2 1", "-i float.mgz -o out.mgz -d uchar -d int -t 1", "-i float.mgz -o out.mgz --rescale-only -c 1 missing.mgz 2 -d foo",
        "-i float.mgz -o out.mgz -d foo -c 5 seg.mgz 2 -e 3", "-i missing.mgz -o out.mgz -d foo"]),
    "volumes": ("every kind of volume, the three types of output", [f"{ONE if v == 'odd' else ''} -i {v}.mgz -o out.mgz {Q} -d {d}" for v in VOLUMES for d in ("float", "uchar", "int")] + [
        "OMP_NUM_THREADS=1 FS_LEAVE_NANS=1 -i odd.mgz -o out.mgz -t 3", "OMP_NUM_THREADS=1 FS_LEAVE_NANS=1 -i odd.mgz -o out.mgz -t 3 -d uchar", "-i float.mgz -o out.mgz", "-i bytes.mgz -o out.mgz --dtype uchar", "-i zeros.mgz -o out.mgz -s 2 -t 10 10 10"]),
    "masks": ("every kind of mask, on the volume's grid and others", [f"-i {v}.mgz -m {m}.mgz -o out.mgz {o}" for v in ("float", "zeros") for m in MASKS for o in ("-t 4 3", "-s 2 -t 3")] + [
        "-i small.mgz -m smallmask.mgz -o out.mgz -s 2 -t 4", "-i small.mgz -m mask.mgz -o out.mgz -s 1 -t 2", "-i nosize.mgz -m nosizemask.mgz -o out.mgz -t 2", "-i slice.mgz -m less.mgz -o out.mgz", "FS_LEAVE_NANS=1 -i float.mgz -m nans.mgz -o out.mgz -t 3"]),
    "levels": ("the shrink factor and the iterations", [f"-i {v}.mgz -o out.mgz -s {s} -t {t}" for v in ("float", "bytes") for s in (-1, 0, 1, 2, 3, 5, 6, 8, 17, 100) for t in ("2", "3 2 1")] + [
        f"-i float.mgz -o out.mgz -t {t}" for t in ("0", "0 3", "3 0", "1 0 1", "2 0 0 2", "1 1 1 1 1", "50", "6 6 6 6")]),
    "zeros": ("the zeros replaced by noise", [f"-i {v}.mgz -o out.mgz -r {r} -t 3 {o}" for v in ("zeros", "bytes", "black", "neg", "short", "float") for r in ("50 10 1", "50 10 0", "-5 0 1", "0 0 2") for o in ("", "-m mask.mgz -d uchar")] + [
        "-i frames.mgz -o out.mgz -r 1 2 3", "-i zeros.mgz -o out.mgz -r 5 1 1 -r 9 9 0 -t 2", "OMP_NUM_THREADS=1 FS_LEAVE_NANS=1 -i odd.mgz -o out.mgz -r 5 1 1 -t 2", "-i zeros.mgz -o out.mgz -r nan 1 1 -t 2", "-i zeros.mgz -o out.mgz -r inf 1 1 -t 2 -d int"]),
    "rescale": ("the scaling by a segment's mean", [f"-i {v}.mgz -o out.mgz -c {c} {o}" for v in ("float", "bytes") for c in ("110 seg.mgz 3", "50.5 seg.mgz 2 3", "x seg.mgz 3 z", "100 fseg.mgz 2", "1 seg.mgz 9", "100 smallmask.mgz 1", "-3e2 segframes.mgz 3")
          for o in ("-t 2", "--rescale-only", "--rescale-only -m part.mgz", "-t 2 -m part.mgz -d int", "--rescale-only -m missing.mgz")] + [
        "-i frames.mgz -o out.mgz --rescale-only -c 100 frames.mgz 2 3 4 5", "-i black.mgz -o out.mgz --rescale-only -c 100 seg.mgz 3", "-i float.mgz -o out.mgz --rescale-only -c 100 fseg.mgz -2147483648", "-i float.mgz -o out.mgz --rescale-only -c 100 fseg.mgz 2147483647",
        "-i float.mgz -o out.mgz --rescale-only -c 100 missing.mgz 3", "-i zeros.mgz -o out.mgz -r 20 5 1 -c 100 seg.mgz 3 -m mask.mgz -t 2", "-i float.mgz -o out.mgz -c 100 seg.mgz -t 2 3", "-i float.mgz -o no/out.mgz --rescale-only -c 100 seg.mgz 3",
        "-i float.mgz -o out.mgz -c 100 seg.mgz 3 -m large.mgz -t 2", "-i float.mgz -o out.mgz -c 100 seg.mgz 3 --rescale-only -m nans.mgz", "-i float.mgz -o out.mgz -c 100 seg.mgz -c 3 -t 2"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"-i {v} -o out.mgz -t 1" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "float.nosuch", "''", "frames.mgz", "slice.mgz", "one.mgz", "nosize.mgz")), *(f"-i float.mgz -m {m} -o out.mgz -t 1" for m in ("missing.mgz", "cut.mgz", "text.mgz", "dir")),
        *(f"-i float.mgz -t 1 -o {o}" for o in ("float.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "out", "''")), "-i missing.mgz -m missing2.mgz -o out.mgz"]),
    "threads": ("several threads asked for (FreeSurfer runs on one: its output changes with them)", [
        "-i float.mgz -o out.mgz -t 0 -e 4", "-i missing.mgz -o out.mgz -e 2", "-i frames.mgz -o out.mgz -e 3", "-i float.mgz -o out.mgz -t 2 -e 0", "-i float.mgz -o out.mgz -t 2 -e -1", "OMP_NUM_THREADS=3 -i float.mgz -o out.mgz -t 5"]),
}  # fmt: skip

#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (40, 1), "standard": (1200, 2)}


def random_volume(rng: np.random.Generator, shape: tuple[int, ...], voxel: np.ndarray) -> bytes:
    """A small head of any type and orientation, its background dark, zero or negative."""
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.FLOAT, mgh.SHORT, mgh.USHRT]))
    v = head(rng, shape) * float(rng.choice([1, 0.01, 30])) - float(rng.choice([0, 0, 5, 40]))
    if rng.random() < 0.5:
        v = np.where(v < 20, 0, v)
    if kind in (mgh.UCHAR, mgh.USHRT):
        v = abs(v) % (256 if kind == mgh.UCHAR else 65536)
    axes = mgh.CORONAL if rng.random() < 0.7 else draw_axes(rng)
    return mgh.mgh(v, kind=kind, axes=axes, voxel=voxel, centre=rng.normal(size=3) * 15)


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume ``r.mgz``, a mask and a segmentation in the folder, and a line with them."""
    shape = tuple(int(n) for n in rng.integers(5, 26, 3))
    voxel = rng.choice([np.ones(3), rng.uniform(0.5, 3, 3)])
    mgh.write(where / "r.mgz", random_volume(rng, shape, voxel))
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape], indexing="ij"))
    inside = ((grid**2).sum(0) < rng.uniform(0.3, 2)).astype(float)
    mgh.write(where / "rmask.mgz", mgh.mgh(inside, kind=mgh.UCHAR, voxel=voxel))
    mgh.write(where / "rseg.mgz", mgh.mgh(rng.integers(0, 4, shape), kind=mgh.INT, voxel=voxel))
    levels = " ".join(str(n) for n in rng.integers(1, 8, rng.integers(1, 5)))
    options = [
        f"-s {rng.integers(1, 5)}", "-m rmask.mgz", f"-d {rng.choice(['uchar', 'int', 'float'])}",
        f"-r {rng.uniform(1, 60):.2f} {rng.uniform(0, 9):.2f} {rng.integers(0, 2)}",
        f"-c {rng.uniform(1, 200):.2f} rseg.mgz {rng.integers(0, 5)} {rng.integers(0, 5)}",
    ]  # fmt: skip
    chosen = rng.choice(options, rng.integers(0, 5), replace=False)
    out = rng.choice(["out.mgz", "r.mgz", "out.nii"])
    return " ".join(["-i r.mgz", *(str(o) for o in chosen), f"-t {levels} -o {out}"])


# ---------------------------------------------------------------- the recorded heads


def heads() -> list[Path]:
    """One recording of recon-all for each of the six heads."""
    return [h for h in recorded() if h.parent.parent.name.endswith("-classic")]


def official_head(head: Path, dtype: str, threads: int = 1) -> tuple[bytes, float]:
    """The content of what FreeSurfer's program writes for a head's conformed volume, and the seconds
    it took (when it was run, not when the cache served it)."""
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    policy = oracle_cache.Policy(threads=threads, family="freesurfer", formats="freesurfer")
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder) / "nu0.mgz"
        words = [PROGRAM, "-i", str(head / "mri" / "orig.mgz"), "-o", str(out), "--dtype", dtype]
        words += ["-e", str(threads)] if threads > 1 else []
        done = oracle_cache.run(words, env=env, cwd=Path(folder), outputs=[out], policy=policy, runner=SUITE)  # fmt: skip
        if done.returncode != 0:
            raise RuntimeError(f"{' '.join(words)}: {done.returncode}, {done.text('stderr')}")
        return content(out.read_bytes()), done.seconds


def larmorx_head(head: Path, dtype: str, mode: str, threads: int) -> tuple[bytes, list[str]]:
    """The same by the clean room, and its notices."""
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder) / "nu0.mgz"
        words = ["-i", str(head / "mri" / "orig.mgz"), "-o", str(out), "--dtype", dtype]
        env = {"OMP_NUM_THREADS": str(threads)}
        (code, _, err), said = larmorx(PROGRAM, words, Path(folder), env, mode)
        if code != 0:
            raise RuntimeError(f"{PROGRAM} {' '.join(words)}: {code}, {err}")
        return content(out.read_bytes()), said


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's call on a head: every byte with ``reproduce``, on one and four threads; how far
    the default is, voxel by voxel, beside how far FreeSurfer's own output is from itself on four
    threads."""
    call = "-i orig.mgz -o nu0.mgz --dtype"
    for dtype in ("uchar", "float"):
        theirs, _ = official_head(head, dtype)
        for threads in (1, 4):
            mine, _ = larmorx_head(head, dtype, "reproduce", threads)
            checks(f"{call} {dtype}, {threads} thread(s), reproduce: every byte", mine == theirs)
        mine, said = larmorx_head(head, dtype, "fix", 4)
        names = sorted(set(ids(said)))
        checks(f"{dtype}: the default's notices", names == ["FS-1335"], detail=", ".join(names))
        pairs = [("the default", mine)]
        if dtype == "float":
            pairs.append(("FreeSurfer's own program on 4 threads", official_head(head, dtype, 4)[0]))  # fmt: skip
        x = voxels(theirs)[0].astype(np.float64)
        for who, b in pairs:
            y = voxels(b)[0].astype(np.float64)
            apart = np.abs(x - y)
            whole = dtype == "uchar"
            limit = 1 if whole else 0.05
            checks(f"{dtype}: {who} against FreeSurfer's on one thread, the largest difference",
                   apart.max() <= limit, metric="intensity", value=float(f"{apart.max():.3g}"), threshold=limit,
                   detail=f"{int((apart > 0).sum())} of {apart.size} voxels differ, mean {apart.mean():.2g}")  # fmt: skip


def heads_table(results: list[CaseResult]) -> list[str]:
    """How far the default is from FreeSurfer on each head, beside how far FreeSurfer is from itself."""
    rows = []
    for r in results:
        found = {c.name.split(" against")[0]: c for c in r.checks if "largest difference" in c.name}
        if len(found) != 3:
            continue
        cells = [r.case.id.removeprefix("head-").removesuffix("-classic")]
        for name in ("uchar: the default", "float: the default", "float: FreeSurfer's own program on 4 threads"):  # fmt: skip
            count, rest = found[name].detail.split(" of ", 1)
            cells.append(f"{int(count):,}; {found[name].value:g}; {rest.split('mean ')[1]}")
        rows.append("| " + " | ".join(cells) + " |")
    if not rows:
        return []
    return ["", "**On the heads**, `reproduce` gives every byte of FreeSurfer's one-thread output, with bytes and with floats, on one and on four threads. "
            "The default, whose logarithms and exponentials are correctly rounded, is nearer to it than FreeSurfer's own program is on four threads "
            "(of 16,777,216 voxels: how many differ; the largest difference; the mean one):", "",
            "| Head | larmorx's default, bytes | larmorx's default, floats | FreeSurfer on 4 threads, floats |", "|---|---|---|---|", *rows]  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {**MORE, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    chosen = heads()[:1] if tier == "smoke" else heads()
    what = "recon-all's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"head-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in chosen
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer AntsN4BiasFieldCorrectionFs: the clean room",
        tool="larmorx freesurfer AntsN4BiasFieldCorrectionFs (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's AntsN4BiasFieldCorrectionFs (ITK 4.13.2 inside) on one thread, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, both streams (ITK's messages at an abort too), the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "the same, or the spec's answer with the defect named, or the C library's last bits: in a head at most 1 (bytes) or 0.05 (floats)",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/AntsN4BiasFieldCorrectionFs.md` and runs of FreeSurfer's program, around larmorx's own N4 filter (a port of ITK 5.4.5's). "
        "With `reproduce` its output is that of FreeSurfer's ITK 4.13.2 byte for byte on every volume here: the two versions of ITK compute the same.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of volume and mask, and the failures), seeded volumes with seeded options, "
            "and recon-all's call on the six recorded heads, with bytes and with floats: exit status, both streams and every file written.",
            *heads_table(results),
            *times_on_threads(PROGRAM),
        ],
    )


if __name__ == "__main__":
    # FreeSurfer's runs on the heads, stored in the oracle-output cache (they take minutes each)
    import sys

    for head_ in heads():
        for word in sys.argv[1:]:
            dtype_, n = word.split(":")
            _, seconds = official_head(head_, dtype_, int(n))
            print(f"{head_.name} {word} {seconds:.0f} s", flush=True)
