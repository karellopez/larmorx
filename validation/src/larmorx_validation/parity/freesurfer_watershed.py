# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_watershed`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_watershed.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of heads made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`): white
and grey matter, fluid, bone and scalp with folds and noise, as ``T1.mgz`` and as a scanner leaves them, and what the
options read. The atlas, its transform and the volumes of six real heads come from the recordings. What changes from
run to run is masked: the memory that the search for the largest piece tells, the size of the main basin with
seed points (FS-1656). No run is stored in the oracle-output cache: the key does not hold the folder's files.
"""

from __future__ import annotations

import re
import shutil
from dataclasses import replace
from pathlib import Path

import nibabel as nib
import numpy as np
from scipy import ndimage

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare_recorded,
    logged_calls,
    times_on_threads,
)
from larmorx_validation.parity.freesurfer_mask import lta
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-watershed"
PROGRAM = "mri_watershed"
#: The defects by which FreeSurfer answers from memory that is not the file's (or crashes on it).
MEMORY = ("FS-1650", "FS-1651", "FS-1652", "FS-1653", "FS-1658")
#: Kept by default.
KEPT = ("FS-1664",)
GCA = "average/RB_all_withskull_2020_01_02.gca"


def mask(text: str) -> str:
    """The memory used, the main basin's size where seeds change it, the time stamp of ``--all-info``."""
    text = re.sub(r"heap usage = \d+ Kbytes", "heap usage = * Kbytes", text)
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    seeded = "main basin size=" in text and "Looking for seedpoints" in text
    if seeded or re.search(r"main basin size=\s*\d{12,}", text):
        text = re.sub(r"(main basin size=) *\d+( voxels.*\n *= )*\d+ mmm3 = *[\d.]+ cm3", r"\1*\2*", text)  # fmt: skip
    return text


def masked_line(line: str) -> str:
    """A line of a log, without the main basin's size (its call has the atlas's seeds)."""
    line = re.sub(r"(main basin size=) *\d+", r"\1*", mask(line))
    return re.sub(r"^( *= )\d+ mmm3 = *[\d.]+ cm3$", r"\1*", line)


def head(rng: np.random.Generator, n: int, voxel: float, normalized: bool = True) -> np.ndarray:
    """A head in ``n`` voxels a side: a folded brain, fluid, bone, scalp, a neck; ``T1.mgz``'s intensities or
    a scanner's with a shading."""
    at = (np.arange(n) - n / 2 + 0.5) * voxel
    x, y, z = np.meshgrid(at, at + 8, at, indexing="ij")
    wide = rng.uniform(0.94, 1.06, 3)
    waves = ndimage.gaussian_filter(rng.normal(size=(n,) * 3), 5 / voxel)
    waves /= waves.std()
    r = np.sqrt((x / (62 * wide[0])) ** 2 + (y / (55 * wide[1])) ** 2 + (z / (74 * wide[2])) ** 2)
    v = np.zeros((n,) * 3)
    neck = (np.abs(x) < 45) & (np.abs(z) < 50) & (y > 40)
    v = np.where((r < 1.27) | neck, rng.uniform(80, 130), v)
    v = np.where(r < 1.19, 14, v)
    v = np.where(r < 1.07 + 0.02 * waves, 26, v)
    folded = r + 0.035 * waves
    v = np.where(folded < 1.0, 66, v)
    v = np.where(folded < 0.94, 110, v)
    ventricle = (np.abs(np.abs(x) - 10) < 6) & (np.abs(y) < 9) & (np.abs(z) < 28)
    v = np.where(ventricle, 22, v)
    v = np.where(r < 0.9, ndimage.gaussian_filter(v, 0.5 / voxel), v)
    noise = rng.normal(size=v.shape) * rng.uniform(1.5, 3)
    v = np.where(v > 0, v + np.where(np.abs(v - 110) < 1.5, 0, noise), np.abs(noise) * 0.7)
    if not normalized:
        shade = 1 + 0.12 * x / at[-1] - 0.1 * z / at[-1]
        v = v * shade * rng.uniform(4, 6) + rng.normal(size=v.shape) * 3
    return np.clip(np.rint(v), 0, 255 if normalized else 30000)


BYTE = {"kind": mgh.UCHAR}


def mirrored(rng: np.random.Generator, v: np.ndarray) -> np.ndarray:
    """The white matter in the middle of a head as copies of one small block, each turned and mirrored by chance:
    the volume is as flat in one as in the other, and only the order of a sum tells them apart."""
    n = 64
    out, block = 110 + rng.integers(-3, 4, (n,) * 3), 110 + rng.integers(-1, 2, (7,) * 3)
    middle = block[2:5, 2:5, 2:5]
    while (left := 110 * 27 - middle.sum()) != 0:
        middle[tuple(rng.integers(0, 3, 3))] += np.sign(left)
    for i, j, k in np.ndindex((n // 8,) * 3):
        turned = np.transpose(block, rng.permutation(3))
        turned = np.flip(turned, tuple(np.flatnonzero(rng.random(3) < 0.5)))
        out[8 * i : 8 * i + 7, 8 * j : 8 * j + 7, 8 * k : 8 * k + 7] = turned
    v = v.copy()
    v[(slice(96, 160), slice(86, 150), slice(96, 160))] = out
    return v


def fill(where: Path) -> None:
    rng = np.random.default_rng(31)
    v = head(rng, 256, 1.0)
    coarse = head(rng, 48, 4.5, normalized=False)
    files = {
        "T1.mgz": mgh.mgh(v, **BYTE), "float.mgz": mgh.mgh(v), "centre.mgz": mgh.mgh(v, **BYTE, centre=(3, -7, 12)),
        "scan.mgz": mgh.mgh(coarse, kind=mgh.SHORT, voxel=(4.5, 4.5, 4.5)), "scanc.mgz": mgh.mgh(coarse, voxel=(4.5, 4.5, 4.5), centre=(4, -9, 6)),
        "x.mgz": mgh.mgh(np.where(v == 110, 1, 0) * (rng.random(v.shape) < 0.3), **BYTE), "small.mgz": mgh.mgh(coarse), "zero.mgz": mgh.mgh(v * 0, **BYTE), "text.mgz": b"hello\n",
    }  # fmt: skip
    before = np.where(v > 60, v, 0)
    after = before.copy()
    after[100:110, 100:110, 100:110] = 1
    after[90:95, 120:125, 120:125] = 255
    files |= {"pre.mgz": mgh.mgh(before, **BYTE), "post.mgz": mgh.mgh(after, **BYTE)}
    noisy = v * 0.7 + rng.normal(0, 0.8, v.shape)
    files |= {
        "dark.mgz": mgh.mgh(np.where(v > 0, np.rint(noisy), 0).clip(0), **BYTE),
        "mirrors.mgz": mgh.mgh(mirrored(rng, v), **BYTE),
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(where / name, content)
    (where / "dir").mkdir()
    real = next(h for h in recorded() if "1thread" not in str(h)) / "mri"
    for name, to in (("T1.mgz", "real.mgz"), ("nu.mgz", "realnu.mgz"), ("orig/001.mgz", "realscan.mgz"), ("transforms/talairach_with_skull.lta", "t.lta")):  # fmt: skip
        shutil.copyfile(real / name, where / to)
    turn = np.eye(4)
    turn[:3] = [[1.02, -0.006, 0.017, 4.7], [0, 1.07, 0.36, 16], [-0.017, -0.36, 1.06, 5.8]]
    here = ((256,) * 3, (1.0,) * 3, mgh.CORONAL, (0, 0, 0))
    there = ((256,) * 3, (1.0,) * 3, mgh.CORONAL, (0.0, 0, 0))
    (where / "ras.lta").write_text(lta(1, [turn], [(here, there)]), encoding="utf-8")


IO = "T1.mgz o.mgz"
_HOME = freesurfer_env()["FREESURFER_HOME"] if not available() else "."
A = f"-brain_atlas {_HOME}/{GCA} t.lta"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "T1.mgz", "--help", "--usage", "-help", "-usage", "--version", "-version", "--all-info", "-zz T1.mgz o.mgz", "-z T1.mgz o.mgz", "- T1.mgz o.mgz", "-T1 -zz", "-t1 T1.mgz o.mgz", "-WAT T1.mgz o.mgz", "-copy -T1 -noT1 -less -more -LABEL -surf_debug -useSRAS -zz", "-s 1 2 T1.mgz o.mgz", "-S -1 2 3 T1.mgz o.mgz",
        "-s 1 -2 3 T1.mgz o.mgz", "-s 1 2 -3 T1.mgz o.mgz", "-c 1 2 o.mgz", "-r 7 o.mgz", "-h 7 o.mgz", "-t 7 o.mgz", "-b 1", "-w 1 o.mgz", "-w 0.5 -w 0.5 T1.mgz o.mgz", "-xmask missing.mgz T1.mgz o.mgz", "-keep missing.mgz post.mgz k.mgz T1.mgz o.mgz", "-keep pre.mgz missing.mgz k.mgz T1.mgz o.mgz", "-b 0.3 T1.mgz o.mgz", "-w 0.7 T1.mgz o.mgz",
        " ".join(f"-s {k} 5 5" for k in range(31)) + " T1.mgz o.mgz", f"{' -mask T1.mgz m.mgz' * 51} T1.mgz o.mgz", "-dark 2 -man 1 2 3 -xthresh 3 -xthresh x -brainsurf a -shk_br_surf 2 b -surf c -rusage u -n -N -mask a b -wat+temp -first_temp -wat -no_ta -no_wta -atlas -no_seedpt -zz"]),
    "values": ("options without all their values", [
        *(f"-{o}" for o in ("brain_atlas", "brain_atlas a", "mask", "mask a", "xmask", "sa-xmask", "sa-xmask scan.mgz", "rusage", "brainsurf", "surf", "shk_br_surf", "shk_br_surf 3", "dark", "man", "man 1 2", "xthresh", "keep", "keep pre.mgz", "s", "c", "b", "w", "r", "h", "t"))]),
    "files": ("what cannot be read or written, copies, and volumes that masks take voxels from", [
        "missing.mgz o.mgz", "text.mgz o.mgz", "dir o.mgz", "-copy T1.mgz o.mgz", "-copy scan.mgz o.nii.gz", "-copy missing.mgz o.mgz", "-copy T1.mgz no/o.mgz", "-copy -rusage u.txt scan.mgz o.mgz", "-sa-xmask T1.mgz o.mgz x.mgz", "-sa-xmask T1.mgz o.mgz x.mgz x.mgz", "-sa-xmask T1.mgz o.mgz", "-sa-xmask T1.mgz o.mgz small.mgz", "-sa-xmask T1.mgz o.mgz missing.mgz",
        "-sa-xmask missing.mgz o.mgz x.mgz", "-brain_atlas missing.gca t.lta T1.mgz o.mgz", f"-brain_atlas {_HOME}/{GCA} missing.lta T1.mgz o.mgz", "zero.mgz o.mgz", "-T1 zero.mgz o.mgz"]),
    "basins": ("the watershed alone, and what the masks and edits do to its brain", [
        *(f"-wat {o} {IO}" for o in ("", "-T1", "-noT1", "-n", "-h 40", "-h 300", "-t 20", "-r 60", "-c 120 125 130", "-s 128 120 128 -s 100 120 128", "-s 1 1 1", "-xthresh 100.5", "-xmask x.mgz", "-xmask small.mgz", "-mask float.mgz m.mgz -mask scan.mgz n.mgz", "-mask missing.mgz m.mgz", "-keep pre.mgz post.mgz k.mgz")), "-wat T1.mgz no/o.mgz", "-wat scan.mgz o.mgz", "-wat float.mgz o.mgz", "-wat -noT1 centre.mgz o.nii"]),
    "made": ("heads made for the test through to the end", [
        f"{IO}", f"-surf ./s {IO}", f"-less -brainsurf ./s {IO}", f"-more -shk_br_surf 2 ./s {IO}", f"-LABEL -useSRAS {IO}", f"-first_temp -dark 0 {IO}", f"-wat+temp {IO}", f"-man 30 45 60 -dark 3 {IO}", f"-surf_debug -brainsurf ./s {IO}", "-surf ./s scanc.mgz o.mgz", "-LABEL centre.mgz o.mgz", "float.mgz o.mgz", f"-atlas {IO}", f"OMP_NUM_THREADS=4 -r 75 {IO}",
        "dark.mgz o.mgz", "-wat dark.mgz o.mgz", "-wat -noT1 mirrors.mgz o.mgz",
        *(f"-wat+temp {o} {IO}" for o in ("-brainsurf ./s", "-surf ./s", "-shk_br_surf 2 ./s -surf_debug", "-LABEL"))]),
    "real": ("a real head with the atlas: every way that the atlas is used", [
        *(f"{o} {A} real.mgz o.mgz" for o in ("-T1", "-T1 -less -surf ./s", "-T1 -more -LABEL -surf ./s", "-T1 -atlas", "-T1 -b 0.5 -w 0.6", "-T1 -no_ta", "-T1 -no_seedpt", "-T1 -no_wta", "-T1 -wat -s 100 120 128", "OMP_NUM_THREADS=4 -T1 -first_temp", "-T1 -wat+temp")), f"{A} realnu.mgz o.mgz", f"{A} realscan.mgz o.mgz", "realscan.mgz o.mgz", *(f"{o} -brain_atlas {_HOME}/{GCA} ras.lta {v} o.mgz" for o, v in (("-T1", "real.mgz"), ("-wat", "realscan.mgz"), ("", "realscan.mgz")))]),
}  # fmt: skip
LINES = {
    k: (what, [line if "OMP_NUM" in line else f"OMP_NUM_THREADS=1 {line}" for line in lines])
    for k, (what, lines) in LINES.items()
}
LINES = {
    k: (what, [f"FREESURFER_HOME={_HOME} {line}" for line in lines])
    for k, (what, lines) in LINES.items()
}
SMOKE = ("messages", "values", "files")
#: Heads of each tier made with a seed, each with one line: their count and seed.
RANDOM = {"smoke": (3, 1), "standard": (40, 2)}
#: Further heads of the standard tier: the 38th's last fit ends on the first pass whose measure is not 0.999 but 1.0004.
FURTHER = (46, 77)
#: Recorded heads changed by chance (a shading, noise, a lesion, no neck ...), each with one line.
CHANGED = (30, 1804)


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head in the folder, and a line with it."""
    fine = rng.random() < 0.5
    v = head(rng, 256, 1.0) if fine else head(rng, 48, 4.5, normalized=False)
    centre = tuple(np.round(rng.normal(size=3) * 8, 1)) if rng.random() < 0.4 else (0, 0, 0)
    kind = int(rng.choice([mgh.UCHAR, mgh.FLOAT])) if fine else mgh.SHORT
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, voxel=(1.0 if fine else 4.5,) * 3, centre=centre))  # fmt: skip
    options = {
        "-T1": 0.3 if fine else 0, "-noT1": 0.1, "-less": 0.15, "-more": 0.15, "-wat": 0.15, "-wat+temp": 0.05, "-first_temp": 0.1, "-n": 0.1, f"-h {rng.integers(5, 45)}": 0.2, f"-t {rng.integers(10, 150)}": 0.2, f"-r {rng.integers(45, 95)}": 0.2,
        "-c {} {} {}".format(*rng.integers(120, 137, 3)): 0.15, f"-dark {rng.integers(0, 8)}": 0.3, "-man {} {} {}".format(*np.sort(rng.integers(20, 80, 3))): 0.1, "-surf ./s": 0.2, "-brainsurf ./b": 0.2, "-shk_br_surf 2 ./c": 0.1, "-LABEL": 0.15, "-surf_debug": 0.1, "-useSRAS": 0.15, "-atlas": 0.1,
        "-s 128 120 128": 0.1, "-xthresh 105": 0.05,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    threads = f"OMP_NUM_THREADS={rng.choice([1, 1, 2, 4])}"
    return " ".join([f"FREESURFER_HOME={_HOME}", threads, *chosen, "r.mgz rout.mgz"])


HOW = {"mask": mask, "memory": MEMORY, "kept": KEPT}
LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, HOW)


def changed(rng: np.random.Generator, v: np.ndarray, brain: np.ndarray) -> np.ndarray:
    """A real head's voxels as another scanner or another person would give them: a shading, noise, a
    lesion, no neck, another place in the volume (its transform is a little wrong then), brighter or darker."""
    x, y, z = np.ogrid[tuple(slice(-1, 1, n * 1j) for n in v.shape)]
    if rng.random() < 0.6:
        a, b, c, d = (float(k) for k in rng.uniform(-0.15, 0.15, 4))
        v = v * (1 + a * x + b * y + c * z + d * (x * x + y * y + z * z)).astype(np.float32)
    if rng.random() < 0.5:
        sigma = float(rng.uniform(0.3, 5))
        inside = 1 if rng.random() < 0.5 else (v > 0)
        v = np.abs(v + sigma * inside * rng.standard_normal(v.shape, np.float32))
    if rng.random() < 0.3:
        middle = [
            int(rng.choice(np.flatnonzero(brain.any(axis=k)))) for k in ((1, 2), (0, 2), (0, 1))
        ]
        i, j, k = np.ogrid[tuple(slice(0, n) for n in v.shape)]
        far = (i - middle[0]) ** 2 + (j - middle[1]) ** 2 + (k - middle[2]) ** 2
        v = np.where(far < rng.integers(5, 20) ** 2, float(rng.choice([12, 40, 75, 140])), v)
    if rng.random() < 0.15 and v.shape == (256,) * 3:
        lowest = int(np.flatnonzero(brain.any(axis=(0, 2))).max())
        v = np.where(np.arange(v.shape[1])[None, :, None] > lowest + rng.integers(-15, 15), 0, v)
    if rng.random() < 0.3:
        v = np.roll(v, tuple(int(k) for k in rng.integers(-12, 13, 3)), axis=(0, 1, 2))
    if rng.random() < 0.3:
        v = v * float(rng.uniform(0.6, 1.5))
    return v


def draw_real(rng: np.random.Generator, where: Path) -> str:
    """A recorded head changed, and a line with it: most with the atlas, whose regions a change of the head
    leaves without fluid or without grey matter."""
    heads = [h / "mri" for h in recorded() if h.parent.parent.name.endswith("-classic")]
    mri = heads[int(rng.integers(len(heads)))]
    names = ["T1.mgz", "T1.mgz", "nu.mgz", "orig.mgz", "orig/001.mgz"]
    name = str(rng.choice(names, p=[0.25, 0.25, 0.2, 0.2, 0.1]))
    scanned = name == names[-1]
    image = nib.load(mri / name)
    v = np.asarray(image.dataobj).astype(np.float32)
    brain = v > 2 * v.mean() if scanned else np.asarray(nib.load(mri / "brainmask.auto.mgz").dataobj) > 0  # fmt: skip
    v = changed(rng, v, brain)
    kind = int(rng.choice([mgh.UCHAR, mgh.UCHAR, mgh.SHORT, mgh.FLOAT]))
    kind = mgh.SHORT if scanned and kind == mgh.UCHAR else kind
    if kind != mgh.FLOAT:
        v = np.clip(np.rint(v), 0, 255 if kind == mgh.UCHAR else 30000)
    head = image.header
    axes = [tuple(float(k) for k in row) for row in head["Mdc"]]
    place = {"voxel": tuple(map(float, head["delta"])), "axes": axes, "centre": tuple(map(float, head["Pxyz_c"]))}  # fmt: skip
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, **place))
    shutil.copyfile(mri / "transforms" / "talairach_with_skull.lta", where / "t.lta")
    options = {
        # (a scanner's own file with the atlas: a few voxels at the borders of the priors' grid are not FreeSurfer's yet)
        A: 0 if scanned else 0.85, "-T1": 0.7 if name == "T1.mgz" else 0.1, "-noT1": 0.1, "-less": 0.15, "-more": 0.15, "-atlas": 0.15, f"-b {rng.uniform(0.1, 0.6):.2f}": 0.15, f"-w {rng.uniform(0.3, 1):.2f}": 0.15, "-no_ta": 0.1, "-no_wta": 0.1, "-no_seedpt": 0.1,
        "-wat+temp": 0.05, "-first_temp": 0.1, "-n": 0.1, f"-h {rng.integers(5, 45)}": 0.2, f"-t {rng.integers(10, 150)}": 0.1, f"-dark {rng.integers(0, 8)}": 0.1, "-surf ./s": 0.15, "-brainsurf ./b": 0.2, "-LABEL": 0.1, "-xthresh 180": 0.1, "-mask r.mgz m.mgz": 0.1,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    if A not in chosen:
        chosen = [o for o in chosen if not o.startswith(("-b ", "-w ", "-no_"))]
    threads = f"OMP_NUM_THREADS={rng.choice([1, 1, 4])}"
    return " ".join([f"FREESURFER_HOME={_HOME}", threads, *chosen, "r.mgz rout.mgz"])


REAL_OF = Lines(PROGRAM, lambda where: None, {}, {}, draw_real, HOW)


def run_head(at: Path, checks: CheckList) -> None:
    """recon-all's own call on a head, against what the recording kept."""
    for words in logged_calls(at, PROGRAM):
        env = {"FREESURFER_HOME": _HOME}
        compare_recorded(PROGRAM, words, at, checks, mask=masked_line, env=env, corrected=("FS-1661", "FS-1663"))  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    elif case.payload[0] == "changed":
        REAL_OF.run(replace(case, payload=("random", case.payload[1])), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    smoke = tier == "smoke"
    # (version 8 strips the skull by another program, a longitudinal run takes its base's)
    heads = [h for h in recorded() if "1thread" not in str(h) and logged_calls(h, PROGRAM)]
    lines = [
        c for c in LINES_OF.cases(tier) if not smoke or c.id in SMOKE or c.id == "random-smoke"
    ]
    if tier == "standard":
        lines.append(Case("random-further", "random", "further heads made with a seed", ("random", FURTHER)))  # fmt: skip
        lines.append(Case("random-changed", "changed", "recorded heads changed with a seed", ("changed", CHANGED)))  # fmt: skip
    return [
        *lines,
        *(
            Case(f"calls-{h.parent.parent.name}", "recorded", "recon-all's call on a recorded head", ("recorded", str(h)))
            for h in (heads[:2] if smoke else heads)
        ),
    ]  # fmt: skip


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_watershed: the clean room",
        tool="larmorx freesurfer mri_watershed (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_watershed, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_watershed.md` and runs of FreeSurfer's program. Masked: the memory that the search for the largest piece tells, and the main basin's printed size with seed points, which FreeSurfer adds from memory of its own (FS-1656). On two of the recorded heads a defect that larmorx corrects changes the brain by default (FS-1661, FS-1663): there the recorded volume is `reproduce`'s. Known to differ: a scanner's own file (one that is conformed first) with an atlas: some voxels on the borders of the atlas's grid of priors fall into the neighbouring prior, so the brain can come out a little different in about half of such calls; recon-all gives its own conformed volume.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, on heads made for the test and on a real one with recon-all's atlas, and the failures), heads made with a seed and seeded options: exit status, both streams and every file written, the surfaces among them.",
            f"**Real heads changed by chance** ({CHANGED[0]} here, 600 besides): recorded heads with a shading, noise, a lesion, no neck, moved, brighter or darker, stored in another kind, most with the atlas.",
            "Recon-all's call on the recorded heads, against what the recordings kept: every byte of the volume and the log's lines, in both modes, on one thread and on four.",
            *times_on_threads("mri_watershed", "watershed-time.json"),
        ],
    )
