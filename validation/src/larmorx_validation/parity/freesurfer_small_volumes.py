# SPDX-License-Identifier: Apache-2.0
"""Parity of FreeSurfer 8.2.0's small programs of volumes (the clean rooms of crate larmorx-fs-volumes, written from
``specs/freesurfer-longitudinal.md`` §3 to §5 and ``specs/freesurfer-small-scripts.md`` §5 and §15) with the official programs, which are run,
never opened: ``mri_diff``, ``mri_seg_diff``, ``mri_compile_edits``, ``mri_fuse_segmentations`` and ``mri_add_new_tp``.

Each line runs in a folder of small volumes made for it. ``--debug`` is never given (with a setting of debugging an official program can print
the licence file); ``mri_diff --verbose`` is its list of what differs.
"""

from __future__ import annotations

import gzip
import re
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import (
    freesurfer_morph,
    freesurfer_recorded_calls,
    freesurfer_small,
)
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_robust_register import decided
from larmorx_validation.parity.freesurfer_small import with_home
from larmorx_validation.parity.harness import Case, CheckList, Suite

SUITE = "freesurfer-small-volumes"
__all__ = ["PROGRAMS", "available", "suite"]


def run_itself(text: str) -> str:
    """The lines that tell of the run and not of its work hidden: when, where, on which machine and by whom."""
    return re.sub(r"(?m)^(cwd|timestamp|sysname|hostname|machine|user) +.*$", r"\1 *", text)


# ---------------------------------------------------------------- mri_diff

SIZE = (5, 6, 7)
TABLE = [
    (0, "Unknown", 0, 0, 0, 0),
    (2, "Left-White", 245, 245, 245, 0),
    (5, "Vent", 196, 58, 250, 0),
]
TABLES = {
    "table": TABLE,
    "table-names": [*TABLE[:2], (5, "Other", 196, 58, 250, 0)],
    "table-colours": [TABLE[0], (2, "Left-White", 245, 0, 245, 0), (4, "New", 1, 2, 3, 0), (5, "Vent", 196, 58, 250, 9)],
    "table-short": TABLE[:2],
}  # fmt: skip
IMAGE = ((5, 6, 7), (1, 1, 1), mgh.CORONAL, (0, 0, 0))
ATLAS = ((8, 8, 8), (1, 1.5, 1), mgh.CORONAL, (1, 2, 3))


def small(data: np.ndarray, **more) -> bytes:
    return mgh.mgh(data, **more)


def fill_diff(where: Path) -> None:
    rng = np.random.default_rng(11)
    base = rng.integers(0, 90, SIZE).astype(float)
    base[0, 0, 0] = 7
    other = base.copy()
    other[1, 2, 3] += 5
    other[3, 0, 0] -= 7
    other[4, 5, 6] = 0
    turned = ((0.0, 0.0, 1.0), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0))
    noise = rng.normal(0, 3, SIZE)
    frames = np.stack([base, other, base + 1], axis=-1)
    made: dict[str, bytes] = {
        "a": small(base, kind=mgh.UCHAR), "copy": small(base, kind=mgh.UCHAR), "b": small(other, kind=mgh.UCHAR), "int": small(base, kind=mgh.INT), "short": small(other, kind=mgh.SHORT), "float": small(base + noise), "float2": small(base + noise * 1.25), "near": small(base + noise * 1.0001),
        "neg": small(-base - 0.5), "zero": small(base * 0), "less": small(np.maximum(base - 9, 0)), "flat": small(base[:, :, :5], kind=mgh.UCHAR), "frames": small(frames), "frames2": small(frames[..., ::-1]), "fourth": small(frames[..., 0], kind=mgh.UCHAR), "wide": small(base, kind=mgh.UCHAR, voxel=(1, 1.5, 1)),
        "scan": small(base, kind=mgh.UCHAR, scan=(2300, 0.2, 3, 900, 0)), "scan2": small(base, kind=mgh.UCHAR, scan=(2300, 0.2, 3.5, 900, 0)), "moved": small(base, kind=mgh.UCHAR, centre=(0, 0.25, -1)), "turned": small(base, kind=mgh.UCHAR, axes=turned), "noras": small(base, kind=mgh.UCHAR, good=0),
        "all": small(other, kind=mgh.SHORT, voxel=(2, 1, 1), scan=(1, 0, 0, 0, 0), axes=turned), "nan": small(np.where(noise > 3, np.nan, np.where(noise < -3, np.inf, base))), "complex": small(base + 1j * other, kind=mgh.COMPLEX), "complex2": small(base + 1j * base, kind=mgh.COMPLEX), "rgb": small(base * 65793, kind=mgh.RGB), "rgb2": small(other * 65793, kind=mgh.RGB),
        "seg": small(np.where(base > 60, 17, np.where(base > 30, 2, 0)), kind=mgh.UCHAR), "seg2": small(np.where(other > 55, 17, np.where(other > 30, 2, 0)), kind=mgh.INT), "segs": small(np.stack([base > 60, base > 30], -1) * 2.0),
        **{name: small(base, kind=mgh.UCHAR, tags=[mgh.colour_table(t)]) for name, t in TABLES.items()},
    }  # fmt: skip
    for name, b in made.items():
        mgh.write(where / f"{name}.mgz", b)
    (where / "a.mgh").write_bytes(made["a"])
    (where / "text.mgz").write_text("hello\n")
    (where / "dir").mkdir()
    (where / "l.log").write_text("old\n")
    (where / "odd.log").mkdir()
    morphs(where)


def morphs(where: Path) -> None:
    """Morphs that differ from one another in one thing each."""
    rng = np.random.default_rng(12)
    grid = (3, 4, 5)
    noise = rng.normal(0, 0.2, (60, 3))
    affine = np.eye(4) + rng.normal(0, 0.02, (4, 4))
    affine[3] = (0, 0, 0, 1)
    labels = rng.integers(0, 50, grid)
    changed = labels.copy()
    changed[0, 1, 2] += 1

    def of(by: float = 0, edit: dict[int, bytes] | None = None, **other) -> bytes:
        """A morph whose nodes are moved by the noise and ``by``, with the bytes of ``edit`` put into its file."""
        more = {
            "image": IMAGE,
            "atlas": ATLAS,
            "affine": affine,
            "labels": labels,
            "size": grid,
        } | other
        b = bytearray(
            freesurfer_morph.morph(
                moved=lambda at: at + noise[: len(at)] + by, packed=False, **more
            )
        )
        for at, new in (edit or {}).items():
            b[at : at + len(new)] = new
        return bytes(b)

    node = 24 + 36 * 7
    made = {
        "m": of(), "same": of(), "now": of(0.125), "labels": of(labels=changed), "affine": of(affine=affine * 1.01), "noaffine": of(affine=None), "nolabels": of(labels=None), "image": of(image=ATLAS), "atlas": of(atlas=IMAGE), "bare": of(image=None, atlas=None, affine=None, labels=None), "ras": of(kind=1),
        "short": of(size=(2, 4, 5), labels=labels[:2]), "spacing": of(spacing=2), "stiff": of(edit={20: struct.pack(">f", 3.25)}), "orig": of(edit={node: struct.pack(">f", 9.5)}), "own": of(edit={node + 24: struct.pack(">3i", 9, 8, 7)}), "invalid": of(edit={node: struct.pack(">6f", *[0.0] * 6)}), "nokind": of(kind=None),
    }  # fmt: skip
    for name, b in made.items():
        (where / f"{name}.m3z").write_bytes(gzip.compress(b, 6, mtime=0))


ONE_VALUE = ("v1", "v2", "thresh", "count-thresh", "res-thresh", "geo-thresh", "rgb-thresh", "log", "diff-file", "diff", "avg-diff", "diff_label_suspicious", "segdiff", "merge-edits")  # fmt: skip
WHOLE = "--no-exit-on-diff --log o.log"
DIFF: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, missing values, names", [
        "", "--help", "--HELP", "a.mgz --help", "--version", "--version --version", "--all-info", "a.mgz --version", "a.mgz b.mgz --version", "a.mgz --Version", "--checkopts", "a.mgz --checkopts", "a.mgz b.mgz --checkopts", "a.mgz b.mgz --checkopts --nocheckopts", "a.mgz", "--v1 a.mgz", "--v2 a.mgz", "--v1 a.mgz --v2 b.mgz", "--v1 a.mgz b.mgz",
        "--v2 b.mgz a.mgz", "a.mgz b.mgz copy.mgz", "a.mgz b.mgz --v1 copy.mgz", "a.mgz b.mgz -c", "a.mgz b.mgz --foo", "--foo", "-", "'' a.mgz", *(f"--{o}" for o in ONE_VALUE), "a.mgz b.mgz --log", "--segdiff 2", "--merge-edits a.mgz b.mgz copy.mgz", "a.mgz missing.mgz", "missing.mgz a.mgz", "a.mgz text.mgz", "a.mgz dir", "a.mgz m.m3z", "m.m3z a.mgz",
        "a.mgz copy.mgz --log l.log", "a.mgz b.mgz --log l.log", "a.mgz b.mgz --log odd.log", "a.mgz b.mgz --log none/x.log", "a.mgz b.mgz --log dir", "--A.mgz b.mgz", "A.mgz a.mgz",
    ]),
    "headers": ("volumes that differ in their headers", [f"{x} {o}".strip() for x in ("a.mgz flat.mgz", "a.mgz frames.mgz", "a.mgz wide.mgz", "a.mgz scan.mgz", "scan.mgz scan2.mgz", "a.mgz moved.mgz", "a.mgz turned.mgz", "a.mgz noras.mgz", "noras.mgz noras.mgz", "a.mgz int.mgz", "a.mgz all.mgz", "a.mgz a.mgh", "all.mgz wide.mgz")
        for o in ("", "--log o.log", WHOLE, "--qa", "--pix-only", "--notallow-geo --log o.log", "--res-thresh 0.75 --geo-thresh 0.3", f"{WHOLE} --no-exit-on-error --thresh 3")]),
    "checks": ("the checks turned off and on", [
        *(f"a.mgz all.mgz {o}" for o in ("--notallow-res", "--notallow-res --notallow-acq", "--notallow-res --notallow-acq --notallow-geo", "--notallow-res --notallow-acq --notallow-geo --notallow-prec", "--notallow-res --notallow-acq --notallow-geo --notallow-prec --notallow-pix", "--notallow-res --notallow-acq --notallow-geo --notallow-prec --notallow-pix --notallow-ori --notallow-type",
          "--pixonly", "--po", "--PO", "--pix-only --rgb-thresh 3", "--pix-only --res-thresh 0.1", "--pix-only --geo-thresh 0.1 --no-exit-on-diff", "--qa --count", "--qa --rms", "--qa --diff d.mgz", "--qa --ssd --avg-diff m.txt", "--res-thresh x --geo-thresh 1e9 --no-exit-on-diff", "--res-thresh nan --no-exit-on-diff")),
    ]),
    "values": ("the values, their measures and the files", [f"{x} --notallow-prec {o}".strip() for x in ("a.mgz b.mgz", "float.mgz float2.mgz", "less.mgz a.mgz", "frames.mgz frames2.mgz", "neg.mgz float.mgz")
        for o in ("", "--log o.log", "--verbose", "--count --ssd --rms", "--thresh 2.5 --ssd", "--thresh 1e6 --verbose", "--thresh x", "--count-thresh 2", "--count-thresh 100000 --log o.log", "--no-absdiff --diff d.mgz --avg-diff m.txt", "--diffabs --diff d.mgz --avg-diff m.txt --diff_label_suspicious s.mgz", "--diffpct --diff d.mgz --avg-diff m.txt --ssd",
          "--diffpct --diffabs --thresh 20", "--no-absdiff --absdiff --diff d.mgz", "--rss --diff d.mgz --avg-diff m.txt --diff_label_suspicious s.mgz", "--rss --diffpct --diff d.mgz --rms", "--diff d.mgz --avg-diff m.txt --diff_label_suspicious s.mgz", "--diff d.nii.gz --thresh 1")]),
    "kinds": ("volumes of every type", [
        *(f"{x} {o}".strip() for x in ("complex.mgz complex2.mgz", "complex.mgz a.mgz", "rgb.mgz rgb2.mgz", "nan.mgz a.mgz", "nan.mgz nan.mgz", "int.mgz short.mgz", "zero.mgz zero.mgz", "zero.mgz a.mgz") for o in ("--notallow-prec", "--notallow-prec --diff-imag --diff d.mgz", "--notallow-prec --rms --ssd --diffpct --avg-diff m.txt", "--rgb-thresh 9 --no-exit-on-diff --verbose")),
        "FS_LEAVE_NANS=1 nan.mgz a.mgz --notallow-prec --rms", "FS_LEAVE_NANS=1 a.mgz nan.mgz --notallow-prec --diff d.mgz",
    ]),
    "unwritten": ("files that cannot be written", ["a.mgz b.mgz --diff none/d.mgz", "a.mgz copy.mgz --diff none/d.mgz", "a.mgz b.mgz --avg-diff none/m.txt", "a.mgz copy.mgz --avg-diff dir", "a.mgz b.mgz --diff_label_suspicious none/s.mgz --log o.log", "seg.mgz seg2.mgz --notallow-prec --segdiff 2 none/o.mgz", "a.mgz b.mgz --diff d.txt"]),
    "labels": ("--segdiff", [f"seg.mgz {b} --segdiff {n} o.mgz {o}".strip() for b, o in (("seg2.mgz", ""), ("seg2.mgz", "--notallow-prec"), ("seg2.mgz", "--no-exit-on-diff --notallow-ori"), ("seg.mgz", "--count"), ("seg.mgz", "--log o.log")) for n in (2, 17, 0, 3, -1, -2, "x")] + ["segs.mgz segs.mgz --segdiff 2 o.mgz", "frames.mgz frames2.mgz --segdiff -1 o.mgz", "a.mgz float.mgz --segdiff -1 o.mgz --notallow-prec", "float.mgz float2.mgz --segdiff 3 o.mgz", "neg.mgz float.mgz --segdiff -1 o.mgz", "neg.mgz neg.mgz --segdiff -3 o.mgz", "neg.mgz float.mgz --segdiff 0 o.mgz"]),
    "tables": ("--diff-ctab", [f"{a}.mgz {b}.mgz --diff-ctab {o}".strip() for a, b in (("table", "table"), ("a", "table"), ("a", "b"), ("table", "table-names"), ("table", "table-colours"), ("table-colours", "table"), ("table", "table-short"), ("table-short", "table-names")) for o in ("", "--verbose", "--no-exit-on-diff --log o.log")]),
    "edits": ("--merge-edits", [f"--merge-edits {w}" for w in ("a.mgz copy.mgz b.mgz o.mgz", "b.mgz a.mgz seg.mgz o.mgz", "float.mgz float2.mgz near.mgz o.mgz", "a.mgz a.mgz float.mgz o.mgz", "frames.mgz frames2.mgz frames.mgz o.mgz", "a.mgz copy.mgz b.mgz none/o.mgz", "missing.mgz copy.mgz b.mgz o.mgz", "a.mgz missing.mgz b.mgz o.mgz", "a.mgz copy.mgz missing.mgz o.mgz", "a.mgz copy.mgz b.mgz o.nii.gz x", "seg.mgz seg.mgz seg2.mgz o.mgz")] + ["--foo --merge-edits a.mgz copy.mgz b.mgz o.mgz"]),
    "morphs": ("two morphs", [f"m.m3z {b}.m3z {o}".strip() for b in ("same", "now", "orig", "own", "invalid", "labels", "bare", "ras", "nokind", "affine", "noaffine", "nolabels", "image", "atlas", "short", "spacing", "stiff", "missing") for o in ("", "--verbose", "--thresh 0.13 --geo-thresh 0.05 --log o.log --no-exit-on-diff")]
        + ["bare.m3z m.m3z", "short.m3z m.m3z --verbose", "missing.m3z m.m3z", "nolabels.m3z m.m3z", "noaffine.m3z m.m3z", "a.m3d m.m3z", "m.m3z --diff d.mgz same.m3z --rms"]),
}  # fmt: skip


def draw_diff(rng: np.random.Generator, where: Path) -> str:
    """Two random volumes, alike or not, and random options."""
    size = tuple(int(n) for n in rng.integers(1, 20, 3)) + (
        (int(rng.integers(2, 4)),) if rng.random() < 0.3 else ()
    )
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.FLOAT, mgh.SHORT]))
    top = rng.choice([3, 120])
    a = rng.uniform(-top if kind != mgh.UCHAR else 0, top, size)
    b = np.where(
        rng.random(size) < rng.choice([0.02, 0.5, 1]),
        a + rng.normal(0, rng.choice([0.01, 5]), size),
        a,
    )
    more = {"voxel": tuple(rng.choice([1, 1.25], 3))} if rng.random() < 0.3 else {}
    for name, v in (("r1.mgz", a), ("r2.mgz", np.clip(b, 0, 255) if kind == mgh.UCHAR else b)):
        mgh.write(where / name, mgh.mgh(np.round(v) if kind != mgh.FLOAT else v, kind=kind, **more))
    options = ("--no-absdiff", "--diffabs", "--diffpct", "--rss", "--ssd", "--rms", "--verbose", "--count", "--diff d.mgz", "--avg-diff m.txt", "--diff_label_suspicious s.mgz", f"--thresh {rng.uniform(0, 4):.3f}", f"--count-thresh {rng.integers(0, 40)}", "--log o.log", "--no-exit-on-diff", "--segdiff 1 o.mgz")  # fmt: skip
    chosen = [
        o
        for o in options
        if rng.random() < 0.22 and not (o.startswith("--segdiff") and rng.random() < 0.5)
    ]
    return " ".join(["r1.mgz", "r2.mgz", *chosen])


# ---------------------------------------------------------------- mri_seg_diff

S = "SUBJECTS_DIR=."
SEG_DIFF: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, missing values, what is lacking and what is too much", [
        "", "--help", "--HELP", "--version", "--version --version", "--seg1 a --Version", "--seg1 a --version --seg2 b", "--all-info", "x", "-x", "-seg1 x", "--seg3 x", "''", *(f"--{o}" for o in ("seg", "seg1", "seg2", "diff", "diff-in", "merged")), "--diff-force", "--checkopts", "--SEG a.mgz --seg2 b.mgz --DIFF d.mgz --checkopts",
        "--diff d", "--seg1 a --seg2 b", "--seg1 a --diff d --diff-in e", "--seg1 a --diff d", "--seg1 a --seg2 b --diff d --merged m", "--seg a --diff-in d", "--seg a --diff-in d --merged m --seg2 b", "--seg1 a.mgz --seg2 b.mgz --diff d.mgz",
    ]),
    "difference": ("a difference", [f"{S} --seg1 {a}.mgz --seg2 {b}.mgz --diff d.mgz {o}".strip() for a, b in (("seg", "seg2"), ("seg", "seg"), ("seg2", "seg"), ("a", "float"), ("float", "neg"), ("a", "frames"), ("frames", "a"), ("a", "moved"), ("zero", "far"), ("far", "a"), ("table", "table-names"), ("complex", "a"), ("rgb", "rgb2"), ("nan", "a"), ("missing", "a"), ("a", "missing"), ("a", "text"), ("a", "flat"), ("flat", "a")) for o in ("", "--diff-force")]),
    "merge": ("a difference put into a segmentation", [f"{S} --seg {a}.mgz --diff-in {b}.mgz --merged m.mgz" for a, b in (("seg", "edits"), ("float", "edits"), ("a", "far"), ("frames", "edits"), ("table", "edits"), ("seg", "frames"), ("missing", "a"), ("a", "missing"), ("a", "flat"), ("moved", "edits"))]),
    "outputs": ("kinds of output and files that cannot be written", [*(f"{S} --seg1 seg.mgz --seg2 seg2.mgz --diff {d}" for d in ("none/d.mgz", "d.nii.gz", "d.mgh", "d.txt", "dir", "''")), *(f"{S} --seg seg.mgz --diff-in edits.mgz --merged {d}" for d in ("none/d.mgz", "seg.mgz", "m.nii"))]),
}  # fmt: skip


def fill_seg_diff(where: Path) -> None:
    fill_diff(where)
    rng = np.random.default_rng(13)
    edits = np.where(rng.random(SIZE) < 0.1, rng.integers(0, 1000, SIZE), 256)
    mgh.write(where / "edits.mgz", small(edits, kind=mgh.INT))
    far = rng.choice([1e12, -3e10, 2.5, -2.5, 256.75, 255.99, 2147483520.0], SIZE)
    mgh.write(where / "far.mgz", small(far))


def draw_seg_diff(rng: np.random.Generator, where: Path) -> str:
    """Two random segmentations and their difference, or a random difference put into one."""
    size = tuple(int(n) for n in rng.integers(1, 20, 3))
    for name in ("r1.mgz", "r2.mgz"):
        kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT]))
        values = rng.choice([0, 2, 41, 250, 256, 1001, -7, 3.75], size)
        mgh.write(where / name, mgh.mgh(np.clip(values, 0, 255) if kind == mgh.UCHAR else values, kind=kind, centre=tuple(rng.normal(size=3))))  # fmt: skip
    if rng.random() < 0.5:
        return f"{S} --seg1 r1.mgz --seg2 r2.mgz --diff d.mgz"
    return f"{S} --seg r1.mgz --diff-in r2.mgz --merged m.mgz"


# ---------------------------------------------------------------- mri_compile_edits

EDITS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, the usage, unknown options, missing values, what is lacking", [
        "", "--version", "--version bert", "--all-info", "-u", "-usage", "-U", "-?", "--help", "-help", "-x", "-x bert", "-", "-sdir", "-sdir sd", "-SDIR sd -u", "bert", "SUBJECTS_DIR=sd nobody", "SUBJECTS_DIR=nowhere bert", "SUBJECTS_DIR=sd bert e.mgz x", "SUBJECTS_DIR=sd bert -sdir x",
    ]),
    "subjects": ("subjects with edits of every kind, without, and with volumes that do not fit", [
        *(f"{o} {s} e.mgz".strip() for o in ("SUBJECTS_DIR=sd", "-sdir sd", "SUBJECTS_DIR=sd FREESURFER_SEED=7") for s in ("bert", "none", "aseg", "mask", "lonely", "floats", "frames", "kinds", "nan", "broken")), *(f"SUBJECTS_DIR=sd {s} e.mgz" for s in ("height", "width", "depth", "pair", "alone", "alone-first", "frames-pair")), "SUBJECTS_DIR=sd bert", "SUBJECTS_DIR=sd/ bert/ e.mgz",
        f"SUBJECTS_DIR=sd {'x' * 1100} e.mgz",
    ]),
    "outputs": ("kinds of output and files that cannot be written", [f"SUBJECTS_DIR=sd {s} {o}" for s, o in (("bert", "none/e.mgz"), ("bert", "e.nii.gz"), ("bert", "e.mgh"), ("bert", "e.txt"), ("bert", "sd"), ("table", "e.mgz"), ("bert", "sd/bert/mri/brain.mgz"))]),
}  # fmt: skip


def subject(rng: np.random.Generator, folder: Path, *, without: tuple[str, ...] = (), size=SIZE, kinds=(mgh.UCHAR,), edits: float = 0.05, **odd: tuple) -> None:  # fmt: skip
    """A subject's volumes with random edits; ``odd``: the volumes of another size."""
    folder.mkdir(parents=True)
    base = rng.integers(2, 200, size).astype(float)
    for name in (
        "brain",
        "wm",
        "brainmask",
        "brainmask.auto",
        "brain.finalsurfs",
        "aseg",
        "aseg.auto",
    ):
        if name in without:
            continue
        v = base.copy()
        at = rng.random(size) < edits
        if name in ("brain", "wm", "brain.finalsurfs"):
            v[at] = rng.choice([1, 255], int(at.sum()))
        elif not name.endswith("auto"):
            v[at] += 1
        for axis, n in enumerate(odd.get(name.replace(".", "_"), ())):
            v = v.take(range(n), axis=axis)
        mgh.write(folder / f"{name}.mgz", mgh.mgh(v, kind=int(rng.choice(kinds)), centre=tuple(rng.normal(size=3))))  # fmt: skip


def fill_edits(where: Path) -> None:
    rng = np.random.default_rng(14)
    sd = where / "sd"
    every = (mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT)
    subject(rng, sd / "bert/mri")
    subject(rng, sd / "none/mri", edits=0)
    subject(rng, sd / "aseg/mri", without=("brain", "wm", "brainmask", "brain.finalsurfs"))
    subject(rng, sd / "mask/mri", without=("brain", "wm", "brainmask.auto", "aseg.auto"))
    subject(
        rng,
        sd / "lonely/mri",
        without=("brain", "wm", "brainmask.auto", "aseg.auto", "brain.finalsurfs"),
    )
    subject(rng, sd / "floats/mri", kinds=(mgh.FLOAT,))
    subject(rng, sd / "kinds/mri", kinds=every)
    subject(rng, sd / "table/mri")
    subject(rng, sd / "height/mri", wm=(5, 4, 7))
    subject(rng, sd / "width/mri", brainmask=(4, 6, 7), brainmask_auto=(4, 6, 7))
    subject(rng, sd / "depth/mri", brain_finalsurfs=(3, 6, 2))
    subject(rng, sd / "pair/mri", aseg_auto=(5, 6, 6))
    subject(rng, sd / "alone/mri", aseg=(5, 3, 7), without=("aseg.auto",))
    subject(
        rng, sd / "alone-first/mri", brainmask=(5, 3, 7), without=("brain", "wm", "brainmask.auto")
    )
    for name in ("frames", "frames-pair", "nan", "broken"):
        subject(rng, sd / name / "mri")
    two = np.stack([np.full(SIZE, 1.0), np.full(SIZE, 255.0)], -1)
    mgh.write(sd / "frames/mri/brain.mgz", small(two))
    mgh.write(sd / "frames-pair/mri/aseg.mgz", small(two))
    mgh.write(sd / "nan/mri/brain.mgz", small(np.where(rng.random(SIZE) < 0.3, np.nan, 1.0)))
    (sd / "broken/mri/wm.mgz").write_text("x\n")
    mgh.write(sd / "table/mri/brain.mgz", small(np.full(SIZE, 1.0), kind=mgh.UCHAR, tags=[mgh.colour_table(TABLE)]))  # fmt: skip


def draw_edits(rng: np.random.Generator, where: Path) -> str:
    """A subject of random size, types and edits, with some of its volumes."""
    import shutil

    shutil.rmtree(where / "sd/r", ignore_errors=True)
    names = ("brain", "wm", "brainmask", "brainmask.auto", "brain.finalsurfs", "aseg", "aseg.auto")
    size = tuple(int(n) for n in rng.integers(1, 15, 3))
    subject(rng, where / "sd/r/mri", size=size, kinds=(mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT), edits=float(rng.choice([0, 0.01, 0.3])), without=tuple(n for n in names if rng.random() < 0.12))  # fmt: skip
    return "SUBJECTS_DIR=sd r e.mgz"


# ---------------------------------------------------------------- mri_fuse_segmentations

THREE = "-a a1.mgz a2.mgz a3.mgz -c c1.mgz c2.mgz c3.mgz -n n1.mgz n2.mgz n3.mgz"
ONE = "-a a1.mgz -c c1.mgz -n n1.mgz"
FUSE: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, missing values, what does not match", [
        "", "--help", "-h", "--version", "--version x", "--all-info", "x", "in.mgz out.mgz", "in.mgz -s", "-s 3", "-a x y in.mgz out.mgz", "-a x y -n z in.mgz out.mgz", "-a x -n z in.mgz out.mgz", "-a x -n z -c w -t p q in.mgz out.mgz", "-s -a x in.mgz out.mgz", "-x in.mgz out.mgz", "-A x in.mgz out.mgz", "x -a y in.mgz out.mgz", "-d 1 2 in.mgz out.mgz", "-a in.mgz out.mgz",
        f"{ONE} missing.mgz out.mgz", "-a missing.mgz -c c1.mgz -n n1.mgz in.mgz out.mgz", "-a a1.mgz -c missing.mgz -n n1.mgz in.mgz out.mgz", "-a a1.mgz -c c1.mgz -n missing.mgz in.mgz out.mgz", f"{ONE} -s 2 3 in.mgz out.mgz", f"{ONE} -s x in.mgz out.mgz",
    ]),
    "votes": ("the votes of one time point and of several, at several widths", [f"{w} {o} {i} out.mgz".replace("  ", " ") for w in (THREE, ONE, "--aseg a1.mgz --aseg a2.mgz --nocc c1.mgz c2.mgz --norm n1.mgz --norm n2.mgz") for o in ("", "-s 8", "--sigma 0.5", "-s 0", "-s -3", "-s 1e-8", "-s nan", "-s 200") for i in ("in.mgz", "int.mgz", "float.mgz")]),
    "odd": ("labels and volumes that are out of the ordinary", [
        *(f"-a {a}.mgz -c {c}.mgz -n n1.mgz {i}.mgz out.mgz" for a, c in (("cc", "seven"), ("cc", "c1"), ("big", "c1"), ("huge", "c1"), ("minus", "c1"), ("a1", "minus"), ("half", "c1"), ("cc", "none")) for i in ("in", "int")), "-a a1.mgz a2.mgz -c c1.mgz c2.mgz -n far.mgz far.mgz in.mgz out.mgz", "-a other.mgz -c c1.mgz -n n1.mgz in.mgz out.mgz", "-a a1.mgz -c c1.mgz -n other.mgz in.mgz out.mgz", f"{ONE} other.mgz out.mgz",
        "-a frames.mgz -c frames.mgz -n frames.mgz in.mgz out.mgz", f"{ONE} frames.mgz out.mgz", "-a table.mgz -c c1.mgz -n n1.mgz table.mgz out.mgz",
    ]),
    "transforms": ("time points in other spaces", [f"-a b{s} -c b{s} -n m{s} -t {t} {o} in.mgz out.mgz".replace("  ", " ") for s, t in ((".mgz", "to.lta"), (".mgz", "back.lta"), (".mgz", "ras.lta"), (".mgz", "two.lta"), (".mgz", "other.lta"), (".mgz", "missing.lta"), (".mgz", "bad.lta"), (".mgz", "m.m3z"), (".mgz", "back.m3z"), (".mgz", "other.m3z"), (".mgz", "missing.m3z"), (".mgz", "tk.lta")) for o in ("", "-s 20")]
        + [f"-a b.mgz -c b.mgz -n bytes.mgz -t {t} {o} in.mgz out.mgz".replace("  ", " ") for t in ("to.lta", "back.lta", "ras.lta", "m.m3z") for o in ("", "-s 20")]
        + [f"{THREE} -t identity.nofile identity.nofile identity.nofile in.mgz out.mgz", f"{ONE} -t sub/identity.nofile in.mgz out.mgz", "-a a1.mgz b.mgz -c c1.mgz b.mgz -n n1.mgz m.mgz -t identity.nofile to.lta in.mgz out.mgz"]),
    "outputs": ("kinds of output and files that cannot be written", [f"{THREE} in.mgz {o}" for o in ("none/out.mgz", "out.nii.gz", "out.txt", "dir", "in.mgz")]),
}  # fmt: skip
HEAD = (9, 8, 7)


def timepoint(rng: np.random.Generator, size: tuple[int, ...]) -> tuple[np.ndarray, np.ndarray]:
    """A segmentation with a corpus callosum, and the one without."""
    labels = rng.choice([0, 2, 10, 41, 251, 253, 255], size)
    return labels, np.where(labels > 250, rng.choice([2, 41, 7], size), labels)


def fill_fuse(where: Path) -> None:
    from larmorx_validation.parity.freesurfer_lta_convert import TURN, rows

    rng = np.random.default_rng(15)
    base = rng.integers(0, 120, HEAD).astype(float)
    made = {"in": small(base, kind=mgh.UCHAR), "int": small(base, kind=mgh.INT), "float": small(base + 0.25), "far": small(base + 150), "other": small(base[:, :5], kind=mgh.UCHAR), "frames": small(np.stack([base, base], -1)), "table": small(base, kind=mgh.UCHAR, tags=[mgh.colour_table(TABLE)])}  # fmt: skip
    for k in (1, 2, 3):
        labels, plain = timepoint(rng, HEAD)
        made |= {
            f"a{k}": small(labels, kind=mgh.UCHAR),
            f"c{k}": small(plain, kind=mgh.UCHAR),
            f"n{k}": small(base + rng.normal(0, 4, HEAD)),
        }
    full = np.ones(HEAD)
    odd = {
        "cc": full * 251,
        "seven": full * 7,
        "big": rng.choice([2, 1001, 2035, 5307], HEAD),
        "huge": full * 11101,
        "minus": full * -2,
        "half": rng.choice([2.75, 41.25, 251.5], HEAD),
        "none": full * 0,
    }
    made |= {
        name: small(v, kind=mgh.FLOAT if name == "half" else mgh.INT) for name, v in odd.items()
    }
    # (a time point with a grid of its own)
    own = {"voxel": (1.2, 1, 1.1), "centre": (2, -1, 0.5)}
    labels, _ = timepoint(rng, (8, 9, 8))
    made |= {
        "b": small(labels, kind=mgh.UCHAR, **own),
        "m": small(rng.uniform(0, 120, (8, 9, 8)), **own),
    }
    for name, b in made.items():
        mgh.write(where / f"{name}.mgz", b)
    for d in ("dir", "sub"):
        (where / d).mkdir()

    def side(size, voxel, centre) -> str:
        text = f"valid = 1  # volume info valid\nfilename = x.mgz\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = {voxel[0]:.9f} {voxel[1]:.9f} {voxel[2]:.9f}\n"
        for axis, v in zip("xyz", mgh.CORONAL, strict=True):
            text += f"{axis}ras   = {v[0]:.9f} {v[1]:.9f} {v[2]:.9f}\n"
        return text + "cras   = {:.9f} {:.9f} {:.9f}\n".format(*centre)

    time, head = side((8, 9, 8), own["voxel"], own["centre"]), side(HEAD, (1, 1, 1), (0, 0, 0))
    near = np.eye(4) + 0.1 * (TURN - np.eye(4))

    def lta(kind: int, src: str, dst: str, count: int = 1) -> str:
        one = f"mean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows(near, '%.15e')}"
        return (
            f"type      = {kind}\nnxforms   = {count}\n"
            + one * count
            + (f"src volume info\n{src}dst volume info\n{dst}") * count
            + "subject b\nfscale 0.1\n"
        )

    texts = {
        "to": lta(1, time, head),
        "back": lta(1, head, time),
        "ras": lta(0, time, head),
        "two": lta(1, head, head, 2),
        "other": lta(1, time, time),
        "bad": "x\n",
        "tk": lta(14, time, head),
    }
    for name, text in texts.items():
        (where / f"{name}.lta").write_text(text)
    image, atlas = (
        ((8, 9, 8), own["voxel"], mgh.CORONAL, own["centre"]),
        (HEAD, (1, 1, 1), mgh.CORONAL, (0, 0, 0)),
    )
    for name, sides in {
        "m": (image, atlas),
        "back": (atlas, image),
        "other": (image, image),
    }.items():
        (where / f"{name}.m3z").write_bytes(freesurfer_morph.morph(*sides))


def small_move(rng: np.random.Generator, size: tuple[int, ...]) -> str:
    """A transform's file between two volumes of one size at one place: a small shift and turn."""
    from larmorx_validation.parity.freesurfer_lta_convert import rows

    m = np.eye(4)
    m[:3, :3] += rng.normal(0, 0.02, (3, 3))
    m[:3, 3] = rng.normal(0, 0.7, 3)
    side = f"valid = 1\nfilename = x.mgz\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = 1 1 1\nxras = -1 0 0\nyras = 0 0 -1\nzras = 0 1 0\ncras = 0 0 0\n"
    head = f"type      = {rng.integers(0, 2)}\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
    return f"{head}{rows(m, '%.15e')}src volume info\n{side}dst volume info\n{side}subject b\nfscale 0.1\n"


def draw_fuse(rng: np.random.Generator, where: Path) -> str:
    """Several time points of random labels and intensities, at a random width."""
    size = tuple(int(n) for n in rng.integers(1, 14, 3))
    base = rng.uniform(0, 110, size)
    n = int(rng.integers(1, 6))
    for k in range(n):
        labels, plain = timepoint(rng, size)
        if rng.random() < 0.2:
            labels = np.where(rng.random(size) < 0.2, 1002, labels)
        for name, v, kind in (("a", labels, mgh.INT), ("c", plain, mgh.UCHAR), ("n", base + rng.normal(0, rng.choice([1, 15]), size), int(rng.choice([mgh.FLOAT, mgh.UCHAR])))):  # fmt: skip
            v = np.clip(np.round(v), 0, 255) if kind == mgh.UCHAR else v
            mgh.write(where / f"r{name}{k}.mgz", mgh.mgh(v, kind=kind))
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT]))
    mgh.write(where / "r.mgz", mgh.mgh(np.round(base) if kind != mgh.FLOAT else base, kind=kind))
    lists = [f"-{o} " + " ".join(f"r{o}{k}.mgz" for k in range(n)) for o in "acn"]
    if rng.random() < 0.5:
        # (every time point moved a little, by a transform one way or the other)
        for k in range(n):
            (where / f"r{k}.lta").write_text(small_move(rng, size))
        lists.append("-t " + " ".join(f"r{k}.lta" for k in range(n)))
    width = f"-s {rng.uniform(0.3, 12):.2f}" if rng.random() < 0.7 else ""
    return " ".join([*lists, width, "r.mgz out.mgz"])


def run_time(text: str) -> str:
    """The run's time and memory hidden."""
    text = re.sub(r"took \d+ minutes and \d+ seconds", "took *", text)
    return re.sub(r"(VmPeak +)\d+", r"\1*", text)


# ---------------------------------------------------------------- mri_add_new_tp

ADD: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line, and what is not there", [
        "", "b", "--help", "--version", "b three", *(f"SUBJECTS_DIR=sd {w}" for w in ("nobase three", "b nopoint", "b one", "b two", "b empty-point", "nolist three", "emptylist three", "b three/x")), "SUBJECTS_DIR=nowhere b three", "SUBJECTS_DIR=sd/ nobase three",
    ]),
    "work": ("a time point added to a base, and steps that fail", [f"USER=me SUBJECTS_DIR=sd {w}" for w in ("b three", "affine three", "b three more", "gap three", "b broken", "affine broken", "nonorm three", "b/ three", "b three/")]),
}  # fmt: skip
SHAPE = (36, 38, 34)


def head_like(shift: tuple[float, ...], turn: float) -> tuple[np.ndarray, np.ndarray]:
    """A small head with folds, moved and turned a little."""
    grid = np.stack(np.meshgrid(*(np.arange(n, dtype=float) for n in SHAPE), indexing="ij"), axis=-1)  # fmt: skip
    c, s = np.cos(turn), np.sin(turn)
    x, y, z = np.moveaxis(grid - np.array(SHAPE) / 2 - np.array(shift), -1, 0)
    x, y = c * x - s * y, s * x + c * y
    r = np.sqrt((x / 12) ** 2 + (y / 14) ** 2 + (z / 11) ** 2)
    white, gray = 110 * np.exp(-((r / 0.7) ** 4)), 70 * np.exp(-(((r - 0.85) / 0.12) ** 2))
    folds = 12 * np.sin(x / 2.1) * np.cos(y / 2.7 + 0.4) * np.sin(z / 2.4 + 1) * (r < 1)
    nose = 60 * np.exp(-(((x - 3) / 3) ** 2 + ((y + 15) / 3) ** 2 + ((z - 4) / 3) ** 2))
    return np.clip(white + gray + folds + nose, 0, 255), r < 1


def fill_base(where: Path) -> None:
    import shutil

    from larmorx_validation.parity.freesurfer_lta_convert import rows

    sd, size, voxel = where / "sd", SHAPE, (4.0, 4.0, 4.0)
    moves = {"one": ((0, 0, 0), 0), "two": ((0.7, -0.5, 0.3), 0.03), "three": ((-0.6, 0.4, 0.8), -0.04), "b": ((0.3, -0.2, 0.1), 0.01)}  # fmt: skip
    for name, (shift, turn) in moves.items():
        image, brain = head_like(shift, turn)
        (sd / name / "mri").mkdir(parents=True)
        for file, v in (("T1", image), ("norm", np.where(brain, image, 0))):
            mgh.write(sd / name / f"mri/{file}.mgz", mgh.mgh(np.round(v), kind=mgh.UCHAR, voxel=voxel))  # fmt: skip
    (sd / "b/mri/transforms").mkdir()
    for name, shift in (("one", (0.3, -0.2, 0.1)), ("two", (-0.4, 0.3, -0.2))):
        m = np.eye(4)
        m[:3, 3] = shift
        text = "type      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n" + rows(m, "%.15e")  # fmt: skip
        for which, file in (("src", f"sd/{name}/mri/norm.mgz"), ("dst", "sd/b/mri/norm.mgz")):
            text += f"{which} volume info\nvalid = 1  # volume info valid\nfilename = {file}\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = 4.0 4.0 4.0\n"
            text += "xras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\ncras   = 0.0 0.0 0.0\n"
        (sd / f"b/mri/transforms/{name}_to_b.lta").write_text(text + "subject \nfscale 0.000000\n")
    (sd / "b/base-tps").write_text("one\ntwo\n")
    for name in ("affine", "nolist", "emptylist", "gap", "nonorm"):
        shutil.copytree(sd / "b", sd / name)
        for one in ("one", "two"):
            (sd / name / f"mri/transforms/{one}_to_b.lta").rename(sd / name / f"mri/transforms/{one}_to_{name}.lta")  # fmt: skip
    shutil.copy(sd / "affine/mri/transforms/one_to_affine.lta", sd / "affine/mri/transforms/one_to_affine_affine.lta")  # fmt: skip
    (sd / "nolist/base-tps").unlink()
    (sd / "emptylist/base-tps").write_text("\n")
    (sd / "gap/base-tps").write_text("one\ngone\n")
    (sd / "nonorm/mri/norm.mgz").unlink()
    (sd / "empty-point/mri").mkdir(parents=True)
    shutil.copytree(sd / "three", sd / "broken")
    (sd / "broken/mri/T1.mgz").write_text("x\n")
    (sd / "broken/mri/norm.mgz").write_text("x\n")


def draw_base(rng: np.random.Generator, where: Path) -> str:
    """A new time point moved at random."""
    image, brain = head_like(tuple(rng.normal(0, 1, 3)), float(rng.normal(0, 0.05)))
    v = np.where(brain, image * rng.uniform(0.8, 1.1), 0)
    mgh.write(where / "sd/three/mri/norm.mgz", mgh.mgh(np.round(np.clip(v, 0, 255)), kind=mgh.UCHAR, voxel=(4.0, 4.0, 4.0)))  # fmt: skip
    return f"USER=me SUBJECTS_DIR=sd {rng.choice(['b', 'affine'])} three"


PROGRAMS: freesurfer_small.Programs = {
    "mri_diff": with_home(Lines("mri_diff", fill_diff, DIFF, {"smoke": (20, 1), "standard": (400, 2)}, draw_diff, {"mask": run_itself, "memory": ("FS-2088", "FS-2102")})),
    "mri_seg_diff": Lines("mri_seg_diff", fill_seg_diff, SEG_DIFF, {"smoke": (20, 1), "standard": (300, 2)}, draw_seg_diff, {"mask": run_itself, "memory": ("FS-1807",)}),
    "mri_compile_edits": Lines("mri_compile_edits", fill_edits, EDITS, {"smoke": (20, 1), "standard": (300, 2)}, draw_edits, {"memory": ("FS-2091",)}),
    "mri_fuse_segmentations": Lines("mri_fuse_segmentations", fill_fuse, FUSE, {"smoke": (20, 1), "standard": (300, 2)}, draw_fuse, {"mask": run_time, "memory": ("FS-2093", "FS-2094", "FS-308", "FS-309", "FS-310", "FS-504")}),
    "mri_add_new_tp": with_home(Lines("mri_add_new_tp", fill_base, ADD, {"smoke": (1, 1), "standard": (6, 2)}, draw_base, {}), decided()),
}  # fmt: skip


# ---------------------------------------------------------------- on recorded heads

HEAD_RUN = "ds000005-sub-01-classic/sub-01"
LONG = "ds000114-sub-01-classic-long"


def fill_head(where: Path) -> None:
    freesurfer_small.head(HEAD_RUN, where)
    for name in ("sub-01_ses-test", "sub-01_ses-retest", "sub-01_base", "sub-01_ses-test.long.sub-01_base"):  # fmt: skip
        freesurfer_small.head(f"{LONG}/{name}", where, name)
    (where / "o").mkdir()


def fuse_call() -> str:
    """recon-all's call of ``mri_fuse_segmentations`` in a longitudinal run."""
    lists = [f"-{o} " + " ".join(f"sub-01_{s}/mri/{file}.mgz" for s in ("ses-test", "ses-retest")) for o, file in (("a", "aseg.presurf"), ("c", "aseg.auto_noCCseg"), ("n", "norm"))]  # fmt: skip
    ltas = " ".join(f"sub-01_base/mri/transforms/sub-01_{s}_to_sub-01_base.lta" for s in ("ses-test", "ses-retest"))  # fmt: skip
    return " ".join(
        [*lists, "-t", ltas, "sub-01_ses-test.long.sub-01_base/mri/norm.mgz o/fused.mgz"]
    )


M = "h/mri"
ON_A_HEAD: dict[str, list[str]] = {
    "mri_diff": [
        f"{M}/norm.mgz {M}/norm.mgz", f"{M}/norm.mgz {M}/nu.mgz --ssd --rms --diff o/d.mgz --avg-diff o/m.txt", f"{M}/nu.mgz {M}/brain.mgz --no-exit-on-diff --thresh 3 --count-thresh 1000 --log o/l.log", f"{M}/aseg.auto.mgz {M}/aseg.mgz --segdiff -1 o/s.mgz", f"{M}/aseg.mgz {M}/wmparc.mgz --pix-only --diff_label_suspicious o/s.mgz",
        f"{M}/transforms/talairach.m3z {M}/transforms/talairach.m3z", "--notallow-pix --notallow-geo sub-01_ses-retest/mri/rawavg.mgz sub-01_ses-test/mri/rawavg.mgz", "--pix-only --ssd sub-01_base/mri/norm.mgz sub-01_ses-test.long.sub-01_base/mri/norm.mgz",
    ],
    "mri_seg_diff": [f"{S} --seg1 {M}/aseg.auto.mgz --seg2 {M}/aseg.mgz --diff o/d.mgz --diff-force", f"{S} --seg {M}/aseg.auto.mgz --diff-in {M}/aparc+aseg.mgz --merged o/m.mgz", f"{S} --seg1 {M}/aseg.presurf.mgz --seg2 {M}/wmparc.mgz --diff o/d.mgz"],
    "mri_compile_edits": [f"{S} {s} o/e.mgz" for s in ("h", "sub-01_ses-test", "sub-01_base", "sub-01_ses-test.long.sub-01_base")],
    "mri_fuse_segmentations": [fuse_call(), fuse_call().replace("-t ", "-s 8 -t ")],
}  # fmt: skip


def on_a_head() -> freesurfer_small.Programs:
    """The programs' calls on recorded heads."""
    what = "calls on recorded heads, volumes of 256³ voxels"
    return {f"{p} on a head": with_home(Lines(p, fill_head, {"calls": (what, lines)}, {}, PROGRAMS[p].draw, PROGRAMS[p].more)) for p, lines in ON_A_HEAD.items()}  # fmt: skip


def cases(tier: str) -> list[Case]:
    out = freesurfer_small.cases(PROGRAMS, tier)
    if tier != "smoke" and freesurfer_recorded_calls.heads():
        out += freesurfer_small.cases(on_a_head(), tier)
    return out


def run_case(case: Case, checks: CheckList) -> None:
    freesurfer_small.run_case(PROGRAMS | on_a_head(), case, checks)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's small programs of volumes: the clean rooms",
        tool="larmorx freesurfer " + ", ".join(PROGRAMS) + " (the clean rooms, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-longitudinal.md` and `specs/freesurfer-small-scripts.md` and runs of FreeSurfer's programs.",
        highlights=lambda results: [
            f"**Compared:** {freesurfer_small.chosen(PROGRAMS)} chosen lines (every option, kind of file and failure) and seeded volumes with seeded calls: exit status, both streams and the files written.",
        ],
    )  # fmt: skip
