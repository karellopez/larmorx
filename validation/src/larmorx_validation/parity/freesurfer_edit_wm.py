# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_edit_wm_with_aseg`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_edit_wm_with_aseg.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`):
heads of boxes, two hemispheres with the structures of the medial temporal lobe where they lie in a
head, and volumes of blocks with any label beside any other. The minutes of ``auto filling took`` and
the time stamps are masked. No run is stored in the oracle-output cache: the key does not hold the
folder's files.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare,
    folder,
    logged_calls,
    times,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-edit-wm"
PROGRAM = "mri_edit_wm_with_aseg"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-52", "FS-53", "FS-1236")

#: Labels of the left hemisphere and of the right one, and of neither.
LEFT = (2, 3, 4, 5, 7, 8, 10, 11, 12, 13, 17, 18, 26, 28, 30, 31, 25, 78)
RIGHT = (41, 42, 43, 44, 46, 47, 49, 50, 51, 52, 53, 54, 58, 60, 62, 63, 57, 79)
NEITHER = (0, 0, 0, 16, 6, 45, 77, 80, 81, 82, 85, 24, 14, 251, 254, 186, 187, 99, 1, 9)
WHITE = (2, 41, 28, 60, 7, 46, 251, 254, 186, 187)


def mask(text: str) -> str:
    """The time taken and the time stamp of ``--all-info`` hidden; and FreeSurfer's line on random colours that
    ``-fix-acj`` draws and keeps nowhere (it begins with the process' name; larmorx draws none by default)."""
    text = re.sub(r"(?m)^\S+ supposed to be reproducible but seed not set\n", "", text)
    text = re.sub(r"(auto filling took )\d+\.\d\d", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def blocks(rng: np.random.Generator, shape: tuple[int, ...]) -> np.ndarray:
    """Blocks of a few voxels, each with a label: those of the medial temporal lobe most often."""
    few = rng.random() < 0.6
    names = (0, 0, 2, 2, 3, 3, 5, 17, 17, 18, 18, 28, 31, 4, 41, 42, 42, 53, 53, 54, 44)
    names = names if few else (*LEFT, *RIGHT, *NEITHER)
    size = [int(rng.integers(1, 7)) for _ in shape]
    grid = rng.choice(names, [n // s + 1 for n, s in zip(shape, size, strict=True)])
    for a, s in enumerate(size):
        grid = np.repeat(grid, s, a)
    return grid[tuple(slice(n) for n in shape)]


def inner(labels: np.ndarray) -> np.ndarray:
    """The labels without those of two voxels at each border (FreeSurfer reads outside the volume there)."""
    out = np.zeros_like(labels)
    middle = (slice(2, -2),) * 3
    out[middle] = labels[middle]
    return out


def head(rng: np.random.Generator, shape: tuple[int, ...]) -> np.ndarray:
    """A head of boxes: rows from the top down, slices from the back to the front, the left
    hemisphere at the larger columns."""
    w, h, d = shape
    out = np.zeros(shape, int)
    half = w // 2
    n = lambda low, high: int(rng.integers(low, high))  # noqa: E731
    for right in (0, 1):
        side = (lambda left: RIGHT[LEFT.index(left)]) if right else (lambda left: left)
        v = np.zeros((half, h, d), int)  # columns from the middle outwards

        def box(label, x, y, z, v=v, side=side):
            v[max(x[0], 0) : x[1], max(y[0], 0) : y[1], max(z[0], 0) : z[1]] = (
                side(label) if label in LEFT else label
            )

        box(3, (0, half - n(0, 2)), (n(0, 3), h - n(0, 3)), (n(0, 3), d - n(0, 3)))
        box(2, (1, half - n(2, 5)), (n(2, 4), h - n(3, 7)), (n(2, 4), d - n(2, 4)))
        x, y, z = n(1, 5), h // 2 + n(-3, 4), n(2, 6)
        for label in (28, 10, 12, 11, 26, 4, 30):  # above the hippocampus
            a, b, c = n(0, half - 3), n(1, y - 1), n(1, d - 4)
            box(label, (a, a + n(1, 5)), (b, b + n(1, 5)), (c, c + n(2, 8)))
        wide, tall, long = n(2, 6), n(2, 5), n(4, max(5, d - z - 6))
        below = int(rng.choice([0, 3, 2, 8]))
        box(below, (x - 1, x + wide + 3), (y + tall, y + tall + n(1, 7)), (z - 1, z + long + 6))
        box(17, (x, x + wide), (y, y + tall), (z, z + long))
        box(5, (x + wide - 1, x + wide + n(0, 3)), (y - n(0, 2), y + n(1, tall + 1)), (z, z + long))
        front = z + long - n(0, 4)
        box(18, (x + n(-1, 2), x + wide + n(-1, 2)), (y - n(0, 3), y + tall - n(0, 2)),
            (front, front + n(2, 7)))  # fmt: skip
        for label in (31, 25, 78, 5, 0, 3):
            a, b, c = n(0, half - 2), n(1, h - 3), n(1, d - 3)
            box(label, (a, a + n(1, 4)), (b, b + n(1, 4)), (c, c + n(1, 4)))
        if rng.random() < 0.7:
            box(7, (0, n(3, half)), (h - n(3, 7), h - 1), (0, n(4, 9)))
        out[half : 2 * half] = v if not right else out[half : 2 * half]
        if right:
            out[:half] = v[::-1]
    out[half - 1 : half + 1, h - 8 :, d // 3 : d // 2] = 16
    out[half - 2 : half + 2, h // 2 : h // 2 + 2, -6:-3] = 85
    spots = rng.random(shape) < 0.02
    return np.where(spots, rng.choice(NEITHER, shape), out)


def white_of(rng: np.random.Generator, labels: np.ndarray) -> np.ndarray:
    """A white matter's segmentation: most of its labels, holes in it, strays outside, edits."""
    on = np.isin(labels, WHITE) & (rng.random(labels.shape) < rng.uniform(0.5, 1))
    on |= rng.random(labels.shape) < rng.choice([0, 0.03, 0.2])
    v = np.where(on, rng.choice([110, 255, 5, 250], labels.shape, p=[0.9, 0.04, 0.03, 0.03]), 0)
    return np.where(rng.random(labels.shape) < 0.03, rng.choice([1, 4], labels.shape), v)


def brain_of(rng: np.random.Generator, labels: np.ndarray) -> np.ndarray:
    base = np.where(labels == 0, 20, np.where(np.isin(labels, WHITE), 110, 70))
    return np.clip(np.round(base + rng.normal(size=labels.shape) * 20), 0, 255)


def entorhinal_of(rng: np.random.Generator, shape: tuple[int, ...]) -> np.ndarray:
    names = (0, 0, 0, 3006, 3201, 4006, 4201, 3007, 7030, 7031, -3)
    return rng.choice(names, shape)


SHAPE = (36, 34, 30)


def fill(where: Path) -> None:
    rng = np.random.default_rng(12)
    (where / "dir").mkdir()
    labels = head(rng, SHAPE)
    wm, brain = white_of(rng, labels), brain_of(rng, labels)
    mixed = inner(blocks(rng, SHAPE))
    part = labels + np.where(rng.random(SHAPE) < 0.2, rng.choice([0.4, 0.6, -0.3], SHAPE), 0.0)
    odd = labels.astype(float)
    odd[rng.random(SHAPE) < 0.02] = np.nan
    odd[rng.random(SHAPE) < 0.01] = 1e12
    lesions = np.where(rng.random(SHAPE) < 0.1, rng.choice([77, 78, 79, 99, 80, 25], SHAPE), 0)
    kept = np.where(rng.random(SHAPE) < 0.1, rng.choice([255, 1, 254, 2], SHAPE), 110)
    entorhinal = entorhinal_of(rng, SHAPE)
    byte = {"kind": mgh.UCHAR}
    whole = {"kind": mgh.INT}
    files = {
        "wm.mgz": mgh.mgh(wm, **byte), "brain.mgz": mgh.mgh(brain, **byte), "aseg.mgz": mgh.mgh(labels, **whole), "aseg8.mgz": mgh.mgh(labels, **byte), "asegf.mgz": mgh.mgh(labels), "asegs.mgz": mgh.mgh(labels, kind=mgh.SHORT),
        "part.mgz": mgh.mgh(part), "odd.mgz": mgh.mgh(odd), "mixed.mgz": mgh.mgh(mixed, **whole), "mixed8.mgz": mgh.mgh(mixed, **byte), "wmf.mgz": mgh.mgh(wm), "wmi.mgz": mgh.mgh(wm, **whole), "brainf.mgz": mgh.mgh(brain * 2.3 - 40.7),
        "braini.mgz": mgh.mgh(brain * 100, **whole), "brains.mgz": mgh.mgh(brain, kind=mgh.SHORT), "edits.mgz": mgh.mgh(kept, **byte), "editsf.mgz": mgh.mgh(kept), "ento.mgz": mgh.mgh(entorhinal, **whole), "entof.mgz": mgh.mgh(entorhinal),
        "wmsa.mgz": mgh.mgh(lesions, **byte), "wmsaf.mgz": mgh.mgh(lesions + 0.5), "small.mgz": mgh.mgh(labels[:18, :17, :15], **whole), "smallb.mgz": mgh.mgh(brain[:18, :17, :15], **byte), "none.mgz": mgh.mgh(labels * 0, **whole),
        "frames.mgz": mgh.mgh(np.stack([wm, 255 - wm], -1), **byte), "asegs2.mgz": mgh.mgh(np.stack([labels, mixed], -1), **whole), "one.mgz": mgh.mgh(np.full((1, 1, 1), 17), **byte), "slice.mgz": mgh.mgh(labels[:, :, :1], **byte),
        "cut.mgz": mgh.mgh(wm)[:700], "text.mgz": b"hello\n", "tags.mgz": mgh.mgh(wm, tags=[mgh.tag(31, b"id.xfm\0"), mgh.tag(3, b"mri_x y\0")], **byte),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)


#: (which NaN FreeSurfer names first depends on its threads, FS-841)
ONE = "OMP_NUM_THREADS=1"
V = "wm.mgz brain.mgz aseg.mgz out.mgz"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options and missing names", [
        "", "--help", "-help", "--usage", "-usage", "--HELP", "-h", "-u", "-U", "-?", "-Hello 1", "-", "--", "-zzz", "--x", "-1", "wm.mgz", "wm.mgz brain.mgz", "wm.mgz brain.mgz aseg.mgz", f"{V} more", f"{V} -lh", "--version", "-version", "--all-info",
        f"--version {V}", f"{V} --version", "--version wm.mgz", "--version --version", "-keep --version", f"--all-info {V}", f"-dilate {V}", f"-DILATE {V}", "-lh -help", "-FILLVEN 0", f"-FILLVEN 0 {V}", f"-Fillven 0 {V}", f"-Keep-In {V}"]),
    "values": ("options without all their values, and values that do not read", [
        "-fillven", "-fix-scm-ha", "-fix-scm-ha-only", "-fix-scm-ha-only aseg.mgz", "-fix-scm-ha-only aseg.mgz wm.mgz", "-fix-scm-ha-only aseg.mgz wm.mgz 1", "-fix-scm-ha-only missing.mgz", "-fix-ento-wm", "-fix-ento-wm ento.mgz", "-fix-ento-wm ento.mgz 3",
        "-fix-ento-wm ento.mgz 3 255", "-fix-ento-wm missing.mgz", "-sa-fix-ento-wm", "-sa-fix-ento-wm ento.mgz 3 255", "-sa-fix-ento-wm ento.mgz 3 255 127", "-sa-fix-ento-wm ento.mgz 3 255 127 wm.mgz", "-label-acj", "-label-acj aseg.mgz", "-fix-acj", "-fix-acj aseg.mgz",
        "-fix-acj aseg.mgz 255", "-sa-fix-acj", "-sa-fix-acj aseg.mgz 255 127", "-sa-fix-acj aseg.mgz 255 127 wm.mgz", "-keep-hailvcp", "-keep-hailvcp 1", "-debug_voxel", "-debug_voxel 1 2", "-wmsa", "-lh -fillven", "-fix-scm-ha 1 -fillven",
        *(f"-{o} aseg.mgz x y {V}" for o in ("fix-acj",)), *(f"-fix-ento-wm ento.mgz {v} {V}" for v in ("x 255 127", "3 x 127", "3 255 x", "'' '' ''", "3.7 1e2 .5e1", "+3 nan 127", "3 300 -4", "3 0x10 127")),
        f"-fix-ento-wm ento.mgz 3 100 50 -fix-ento-wm ento.mgz x y z {V}", f"-fix-acj aseg.mgz 100 50 -fix-acj aseg.mgz x y {V}", f"-fix-ento-wm ento.mgz 3 100 50 -fix-acj aseg.mgz x y {V}", f"-fix-acj aseg.mgz 100 50 -fix-ento-wm ento.mgz x y z {V}",
        f"-fillven x {V}", f"-fillven 2 {V}", f"-fillven -1 {V}"]),
    "volumes": ("every kind of white matter, intensities and segmentation", [
        *(f"{ONE if a == 'odd' else ''} {o} wm.mgz brain.mgz {a}.mgz out.mgz" for a in ("aseg", "aseg8", "asegf", "asegs", "part", "odd", "mixed", "mixed8", "none", "asegs2") for o in ("", "-fill-seg-wm -fillven 0", "-keep-in -fcd")),
        *(f"wm.mgz {b}.mgz {a}.mgz out.mgz" for b in ("brainf", "braini", "brains") for a in ("aseg8", "mixed")), f"FS_LEAVE_NANS=1 {ONE} wm.mgz brain.mgz odd.mgz out.mgz", "frames.mgz brain.mgz aseg.mgz out.mgz", "tags.mgz brain.mgz aseg.mgz out.mgz",
        "one.mgz one.mgz one.mgz out.mgz", "slice.mgz slice.mgz slice.mgz out.mgz", "wm.mgz brain.mgz small.mgz out.mgz", "wm.mgz smallb.mgz aseg.mgz out.mgz", "smallb.mgz brain.mgz aseg.mgz out.mgz", "wmf.mgz brain.mgz aseg.mgz out.mgz", "wmi.mgz brain.mgz aseg.mgz out.mgz"]),
    "edits": ("the options one by one and together", [
        *(f"{o} wm.mgz brain.mgz {a}.mgz {t}.mgz" for o in ("-keep", "-keep-in", "-keep -keep-in", "-keep-in -keep") for a in ("aseg",) for t in ("edits", "editsf", "smallb", "text", "missing", "frames")),
        *(f"{o} {V}" for o in ("-lh", "-rh", "-lh -rh", "-fcd", "-fill-seg-wm", "-fill-seg-wm -no-fill-seg-wm", "-no-fill-seg-wm", "-fix-scm-ha 0", "-fix-scm-ha 1", "-fix-scm-ha 3", "-fix-scm-ha -2", "-keep-hailvcp 200 100", "-keep-hailvcp -200 100", "-keep-hailvcp 0.5 300",
          "-wmsa wmsa.mgz", "-wmsa wmsaf.mgz", "-wmsa missing.mgz", "-wmsa smallb.mgz", "-wmsa aseg.mgz -lh", *(f"-fix-ento-wm {e}.mgz {n} 255 127" for e in ("ento", "entof") for n in (0, 1, 2, 3, 4)), "-fix-ento-wm small.mgz 3 255 127", "-fix-acj aseg.mgz 255 127",
          "-fix-acj asegf.mgz 255 127", "-fix-acj mixed8.mgz 12.5 -1", "-fix-acj part.mgz 255 127", "-fix-acj small.mgz 255 127", "-keep-in -fix-ento-wm ento.mgz 3 255 255 -fix-acj aseg.mgz 255 255 -fill-seg-wm -fix-scm-ha 1", "-lh -fix-ento-wm ento.mgz 3 255 127 -wmsa wmsa.mgz")),
        *(f"-debug_voxel {x} {y} {z} {V}" for x, y, z in ((5, 6, 7), (-1, 0, 0), (18, 17, 15), (8, 16, 2), (9, 30, 20), (8, 15, 2), (8, 28, 19), (8, 30, 21), (21, 12, 20), (12, 19, 8), (1, 16, 25), (32, 6, 24), (3, 13, 26)))]),
    "alone": ("the options that are programs of their own", [
        *(f"-label-acj {a}.mgz out.{t}" for a in ("aseg", "asegf", "aseg8", "part", "mixed", "none", "one", "slice", "asegs2") for t in ("mgz",)), "-label-acj missing.mgz out.mgz", "-label-acj aseg.mgz no/out.mgz", "-label-acj aseg.mgz out.foo", "-label-acj aseg.mgz out.nii",
        *(f"-fix-scm-ha-only {a}.mgz {m}.mgz {n} out.mgz" for a, m in (("aseg", "wm"), ("asegf", "wmf"), ("mixed8", "wmi"), ("small", "wm"), ("aseg", "smallb"), ("aseg", "frames")) for n in (0, 1, 2)), "-fix-scm-ha-only aseg.mgz missing.mgz 1 out.mgz", "-fix-scm-ha-only aseg.mgz wm.mgz 1 no/out.mgz",
        *(f"-sa-fix-ento-wm {e}.mgz {n} 255 127 {m}.mgz out.mgz" for e, m in (("ento", "wm"), ("entof", "wmf"), ("ento", "wmi"), ("ento", "smallb"), ("small", "wm"), ("ento", "frames")) for n in (1, 2, 3)), "-sa-fix-ento-wm ento.mgz 3 1.5 -2.5 brains.mgz out.mgz",
        "-sa-fix-ento-wm ento.mgz 3 1e20 nan brainf.mgz out.mgz", "-sa-fix-ento-wm ento.mgz 3 255 255 wm.mgz wm.mgz", "-sa-fix-ento-wm ento.mgz 3 255 255 missing.mgz wm.mgz", "-sa-fix-ento-wm ento.mgz 3 255 255 wm.mgz no/wm.mgz",
        *(f"-sa-fix-acj {a}.mgz 255 127 {m}.mgz out.mgz" for a, m in (("aseg", "wm"), ("mixed", "wmf"), ("aseg8", "wmi"), ("aseg", "smallb"), ("small", "wm"), ("aseg", "tags"))), "-sa-fix-acj aseg.mgz 255 255 brain.mgz brain.mgz", "-sa-fix-acj missing.mgz 1 2 wm.mgz out.mgz",
        "-lh -sa-fix-acj aseg.mgz 255 127 wm.mgz out.mgz more", "-fix-acj aseg.mgz 1 2 -label-acj mixed.mgz out.mgz"]),
    "files": ("what cannot be read or written, and in place", [
        *(f"{v} brain.mgz aseg.mgz out.mgz" for v in ("missing.mgz", "cut.mgz", "text.mgz", "dir", "wm.nosuch", "''")), *(f"wm.mgz {v} aseg.mgz out.mgz" for v in ("missing.mgz", "text.mgz", "''")), *(f"wm.mgz brain.mgz {v} out.mgz" for v in ("missing.mgz", "text.mgz", "dir")),
        *(f"wm.mgz brain.mgz aseg.mgz {o}" for o in ("wm.mgz", "aseg.mgz", "out.mgh", "out.nii", "out.nii.gz", "no/out.mgz", "dir", "out.foo", "''"))]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (40, 1), "standard": (1200, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A segmentation, a white matter and intensities in the folder, and a line with them."""
    if rng.random() < 0.6:
        shape = (
            int(2 * rng.integers(13, 40)),
            int(rng.integers(22, 44)),
            int(rng.integers(18, 40)),
        )
        labels = head(rng, shape)
    else:
        shape = tuple(int(n) for n in rng.integers(1, [70 if rng.random() < 0.3 else 30, 40, 30]))
        labels = blocks(rng, shape)
        labels = inner(labels) if rng.random() < 0.8 else labels
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT], p=[0.55, 0.25, 0.15, 0.05]))
    if kind == mgh.FLOAT and rng.random() < 0.5:  # (values between the labels)
        labels = labels + np.where(
            rng.random(shape) < 0.2, rng.choice([0.4, 0.6, -0.3], shape), 0.0
        )
    mgh.write(where / "r.mgz", mgh.mgh(labels, kind=kind))
    mgh.write(where / "rwm.mgz", mgh.mgh(white_of(rng, labels), kind=mgh.UCHAR))
    mgh.write(where / "rt1.mgz", mgh.mgh(brain_of(rng, labels), kind=mgh.UCHAR))
    mgh.write(where / "rento.mgz", mgh.mgh(entorhinal_of(rng, shape), kind=mgh.INT))
    options = {
        "-fill-seg-wm": 0.3, "-fillven 0": 0.2, "-fcd": 0.2, "-keep-in": 0.3, "-lh": 0.05, "-rh": 0.05, "-fix-scm-ha 1": 0.2, "-fix-ento-wm rento.mgz 3 255 127": 0.1, "-fix-acj r.mgz 255 127": 0.2,
        "-wmsa r.mgz": 0.1, "-keep-hailvcp 200 100": 0.0, "-debug_voxel " + " ".join(str(rng.integers(0, n)) for n in shape): 0.3,
    }  # fmt: skip
    return " ".join([*(o for o, q in options.items() if rng.random() < q), "rwm.mgz rt1.mgz r.mgz rout.mgz"])  # fmt: skip


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head (both programs from the files it kept)."""
    for words in logged_calls(head, PROGRAM):
        with folder(lambda where: None) as at:
            line = " ".join([*words[:-1], "out.mgz"])
            problem, how = compare(PROGRAM, line, at, mask=mask, memory=MEMORY)
            name = " ".join(w.replace(f"{head}/mri/", "") for w in words)
            fine = not problem and how in ("the same", "FS-1237")
            checks(name, fine, detail=f"{problem or how}"[:900])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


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
    heads = [h for h in recorded() if "1thread" not in str(h)]
    heads = heads[:2] if tier == "smoke" else heads
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_edit_wm_with_aseg: the clean room",
        tool="larmorx freesurfer mri_edit_wm_with_aseg (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_edit_wm_with_aseg, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_edit_wm_with_aseg.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of white matter, segmentation and intensities, and the failures), seeded volumes with seeded options, "
            "and recon-all's calls on 12 recordings: exit status, both streams and every file written.",
            *times(PROGRAM),
        ],
    )
