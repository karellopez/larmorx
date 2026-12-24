# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_cc`` (the clean room of crate larmorx-fs-volumes, written from ``specs/mri_cc.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with a subject made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`): a
small turned head of two hemispheres, a callosum between them and a fornix below it. The minutes taken, the
memory's peak and the time stamps are masked. No run is stored in the oracle-output cache: the key does not hold
the folder's files.
"""

from __future__ import annotations

import re
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    folder,
    larmorx,
    said_in_log,
    times_on_threads,
    undated,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import Case, CheckList, Suite

SUITE = "freesurfer-cc"
PROGRAM = "mri_cc"
#: What is not compared: the slab past the volume's columns, tables of FreeSurfer's written past their ends.
MEMORY = ("FS-53", "FS-1201", "FS-1206")


def mask(text: str) -> str:
    """The time taken, the peak of the memory and the time stamp of ``--all-info`` hidden."""
    text = re.sub(r"(segmentation took )\d+\.\d", r"\1*", text)
    text = re.sub(r"(VmPeak  )\d+", r"\1*", text)
    # (the kernel's version is the machine's)
    text = re.sub(r"PlatformVersion: \S+", "PlatformVersion: *", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


#: The seeded heads' volume, and about where the middle of the head lies in it: upright, FreeSurfer
#: puts it at voxel 128.
GRID = ((152, 160, 168), (102, 108, 112))
#: Where the callosum is found by the white matter: its sagittal slices are searched as if they had 256 rows
#: and columns.
TALL = ((140, 256, 256), (70, 120, 132))


def head(rng: np.random.Generator, grid_of: tuple = GRID) -> dict[str, np.ndarray]:
    """A small turned head: two hemispheres of white matter in cortex, a callosum between them with a
    fornix below it. Its labels, its intensities, its white matter as ``mri_fill`` takes it."""
    shape, middle = grid_of
    middle = np.array(middle) + rng.integers(-4, 5, 3)
    grid = np.meshgrid(
        *[np.arange(n) - m for n, m in zip(shape, middle, strict=True)], indexing="ij"
    )
    a, b = np.deg2rad(rng.uniform(-6, 6, 2))
    x = grid[0] * np.cos(a) + grid[1] * np.sin(a)
    y = grid[1] * np.cos(a) - grid[0] * np.sin(a)
    x, z = x * np.cos(b) + grid[2] * np.sin(b), grid[2] * np.cos(b) - x * np.sin(b)
    left = x > 0
    brain = (np.abs(x) < 24) & ((y / 42) ** 2 + (z / 46) ** 2 < 1)
    white = (
        (np.abs(x) > rng.uniform(2.5, 4)) & (np.abs(x) < 20) & ((y / 36) ** 2 + (z / 40) ** 2 < 1)
    )
    top = -10 + z**2 / rng.uniform(70, 130)
    thick = rng.uniform(6, 11)
    long = rng.uniform(22, 30)
    callosum = (np.abs(x) < 8) & (y > top) & (y < top + thick) & (np.abs(z) < long)
    slant = rng.uniform(-0.6, 0.6)
    at = rng.uniform(-12, 8)
    fornix = (
        (np.abs(x) < 2.6)
        & (y > -5)
        & (y < rng.uniform(4, 22))
        & (np.abs(z - at - slant * y) < rng.uniform(1.5, 4))
    )
    if rng.random() < 0.15:
        fornix = fornix & False
    inside = white | callosum | fornix
    # the two sides' labels run into each other in the middle
    left = np.where(
        callosum | fornix, x + rng.normal(size=x.shape) * rng.uniform(0.2, 1.2) > 0, left
    )
    labels = np.where(brain, np.where(left, 3, 42), 0)
    labels = np.where(inside, np.where(left, 2, 41), labels)
    for label, share in ((0, 0.004), (4, 0.004), (77, 0.004), (251, 0.0002), (24, 0.003)):
        labels = np.where((labels > 0) & (rng.random(x.shape) < share), label, labels)
    norm = np.where(
        inside,
        rng.integers(95, 125, x.shape),
        np.where(brain, rng.integers(50, 80, x.shape), rng.integers(0, 12, x.shape)),
    )
    norm = np.where(rng.random(x.shape) < rng.choice([0, 0.01, 0.05]), 30, norm)
    wm = np.where(inside, norm, 0)
    for value in (255, 200, 210, 220, 230, 240, 250, 5):
        wm = np.where((wm > 0) & (rng.random(x.shape) < 0.001), value, wm)
    return {"labels": labels, "norm": norm, "wm": wm}


def place(size: float, grid_of: tuple = GRID) -> dict[str, tuple[float, ...]]:
    """The volume's place: the head's middle at 0."""
    [x, y, z] = [(m - n / 2) * size for m, n in zip(grid_of[1], grid_of[0], strict=True)]
    return {"voxel": (size,) * 3, "centre": (x, -z, y)}


XFM = "MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n{};\n"


def transform(rng: np.random.Generator) -> str:
    m = np.eye(3, 4) + np.hstack([rng.normal(size=(3, 3)) * 0.03, rng.normal(size=(3, 1)) * 2])
    return XFM.format("\n".join(" ".join(f"{v:.6f}" for v in row) for row in m))


def nifti(v: np.ndarray, size: float, kind: type, grid_of: tuple = TALL) -> bytes:
    """An uncompressed NIfTI file on the same grid (the white matter's file has a name without an end)."""
    affine = np.eye(4) * [-size, size, -size, 1]
    affine = np.array([[-1, 0, 0, 0], [0, 0, 1, 0], [0, -1, 0, 0], [0, 0, 0, 1]]) * [
        size,
        size,
        size,
        1,
    ]
    affine[:3, 3] = np.array(place(size, grid_of)["centre"]) - affine[:3, :3] @ (
        np.array(v.shape) / 2
    )
    return nib.Nifti1Image(v.astype(kind), affine).to_bytes()


def subject(where: Path, rng: np.random.Generator, kind: int = mgh.INT) -> None:
    """A subject's folder with a seeded head's segmentation and intensities."""
    mri = where / "mri"
    (mri / "transforms").mkdir(parents=True, exist_ok=True)
    made, how = head(rng), place(1.0)
    mgh.write(mri / "aseg.mgz", mgh.mgh(made["labels"], kind=kind, **how))
    mgh.write(mri / "norm.mgz", mgh.mgh(made["norm"], kind=mgh.UCHAR, **how))


def white_subject(where: Path, content: bytes, rng: np.random.Generator) -> None:
    """A subject's folder with white matter and a transform."""
    (where / "mri" / "transforms").mkdir(parents=True, exist_ok=True)
    (where / "mri" / "wm").write_bytes(content)
    (where / "mri" / "transforms" / "talairach.xfm").write_text(transform(rng), encoding="utf-8")


def fill(where: Path) -> None:
    rng = np.random.default_rng(5)
    subject(where / "s", rng)
    mri = where / "s" / "mri"
    labels, how = mgh_values(mri / "aseg.mgz"), place(1.0)
    norm = mgh_values(mri / "norm.mgz")
    noisy = labels + np.where(rng.random(labels.shape) < 0.01, 0.5, 0)
    noisy[3, 3, 3], noisy[60, 60, 60] = np.nan, np.inf
    files = {
        "bytes.mgz": mgh.mgh(labels, kind=mgh.UCHAR, **how), "short.mgz": mgh.mgh(labels, kind=mgh.SHORT, **how), "float.mgz": mgh.mgh(noisy, **how), "has.mgz": mgh.mgh(np.where((labels == 2) & (rng.random(labels.shape) < 0.001), 253, labels), kind=mgh.INT, **how),
        "one.mgz": mgh.mgh(np.where(np.isin(labels, (41, 42)), 0, labels), kind=mgh.INT, **how), "none.mgz": mgh.mgh(labels * 0, kind=mgh.UCHAR, **how), "dark.mgz": mgh.mgh(norm * 0, kind=mgh.UCHAR, **how), "part.mgz": mgh.mgh(norm[:140, :150], kind=mgh.UCHAR, **how), "normf.mgz": mgh.mgh(norm + 0.4, **how),
        "touching.mgz": mgh.mgh(np.where((labels == 2) & (rng.random(labels.shape) < 0.3), 41, labels), kind=mgh.INT, **how), "cut.mgz": mgh.mgh(labels)[:900], "text.mgz": b"hello\n",
    }  # fmt: skip
    for name, content in files.items():
        mgh.write(mri / name, content)
    # the white matter of other subjects: floats, coarser and finer voxels, none, not a volume, turned far
    wm = head(rng, TALL)["wm"]
    noisy = wm + rng.normal(size=wm.shape) * 0.4
    noisy[4, 4, 4], noisy[100, 100, 100] = np.nan, -np.inf
    whites = {"b": nifti(wm, 1.0, np.uint8), "f": nifti(noisy, 1.0, np.float32), "h": nifti(wm, 1.4, np.int16), "z": nifti(wm * 0, 1.0, np.uint8), "t": b"hello\n", "e": nifti(wm[::2, ::2, ::2], 0.4, np.uint8)}  # fmt: skip
    for name, content in whites.items():
        white_subject(where / name, content, rng)
    (where / "x" / "mri").mkdir(parents=True)
    (where / "x" / "mri" / "wm").write_bytes(whites["z"])


def mgh_values(name: Path) -> np.ndarray:
    return np.asarray(nib.load(name).dataobj)


HERE, FAST = "SUBJECTS_DIR=.", "-m 1"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, names", [
        "", "s", "SUBJECTS_DIR= s", f"{HERE}", f"{HERE} a b", "--help", "--usage", "-help", "-u", "-Hello", "-?", "--HELP", "--version", "--all-info", f"{HERE} --version none", "-", "--x", "-xyz", "-q 1", "-sdir . none", f"{HERE} -SDIR no s", f"{HERE} -force -f -lh none", f"{HERE} -RH -Fornix none", f"{HERE} -mx 3 -m x none",
        f"{HERE} -m nan -m 1e9 none", f"{HERE} -d 3 -divs 50 -s 1 -skip 2 none", f"{HERE} -d 51 none", f"{HERE} -d 0 none", f"{HERE} -d -3 none", f"{HERE} -a 1 -a 0 -a x none", f"{HERE} -t 3 -thick -1 -t 2147483647 none", f"{HERE} -o a -output b -aseg c -ASEG d -norm e -lta f none", f"{HERE} -DEBUG_VOXEL 1 2 x none"]),
    "values": ("options without all their values", [
        *(f"{HERE} -{o}" for o in ("sdir", "debug_voxel", "debug_voxel 1 2", "aseg", "norm", "lta", "m", "d", "s", "a", "o", "t")), f"{HERE} -aseg " + "a" * 1023 + " s", f"{HERE} -aseg " + "a" * 1024 + " s", f"{HERE} -lh -o " + "b" * 1024 + " s", f"SUBJECTS_DIR={'c' * 1024} s", "-sdir " + "d/" * 520 + " s"]),
    "segmentation": ("the callosum by the segmentation", [
        *(f"{HERE} {FAST} {o} s" for o in ("", "-f", "-lta out.lta", "-lta out.xfm", "-lta out.dat -f", "-d 3", "-d 7 -t 3", "-d 1 -t 0", "-d 50", "-d 30 -t 1", "-d 0", "-d -2", "-t -1", "-t 5 -f", "-t 900", "-s 1", "-s 3", "-force", "-o new.mgz", "-o new.nii", "-lh", "-rh -o new.mgz")),
        f"{HERE} s", f"{HERE} -m 0 s", f"{HERE} -m nan s", f"{HERE} -m 3 -s 2 s", *(f"{HERE} {FAST} -aseg {v}.mgz {o} s" for v, o in (("bytes", ""), ("bytes", "-d 30"), ("short", "-f"), ("float", ""), ("has", ""), ("has", "-force"), ("one", ""), ("none", ""), ("touching", ""), ("touching", "-f -t 4"))),
        *(f"{HERE} {FAST} -norm {v}.mgz s" for v in ("dark", "part", "normf", "aseg")), f"FS_LEAVE_NANS=1 {HERE} {FAST} -aseg float.mgz s", f"OMP_NUM_THREADS=4 {HERE} {FAST} -f -lta out.lta s"]),
    "white": ("the callosum by the white matter", [
        *(f"{HERE} -a 0 {o} b" for o in ("", "-d 7 -t 3", "-d 1 -t 0", "-d 0", "-t -1", "-t 900", "-f -lh -force -o n.mgz -lta n.lta", "-DEBUG_VOXEL 100 100 100")), *(f"{HERE} -a 0 {s}" for s in ("f", "h", "z", "t", "e", "x", "none")), f"FS_LEAVE_NANS=1 {HERE} -a 0 f", f"NO_AVERAGE305=1 {HERE} -a 0 b", f"OMP_NUM_THREADS=4 {HERE} -a 0 b"]),
    "files": ("what cannot be read or written", [
        *(f"{HERE} {FAST} -aseg {v} s" for v in ("missing.mgz", "cut.mgz", "text.mgz", "transforms", "aseg.nosuch")), *(f"{HERE} {FAST} -norm {v} s" for v in ("missing.mgz", "text.mgz")), *(f"{HERE} {FAST} -o {v} s" for v in ("no/a.mgz", "transforms", "a.foo", "aseg.mgz")), f"{HERE} {FAST} -lta no/a.lta s", f"{HERE} {FAST} -lta s s", f"{HERE} -lh -o no/a.mgz s"]),
}  # fmt: skip
LINES = {
    k: (what, [line if "OMP_NUM" in line else f"OMP_NUM_THREADS=1 {line}" for line in lines])
    for k, (what, lines) in LINES.items()
}
#: Seeded heads of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (4, 1), "standard": (80, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head in the folder, and a line with it."""
    white = rng.random() < 0.35
    if white:
        size = float(rng.choice([1.0, 1.0, 1.1, 0.9]))
        content = nifti(head(rng, TALL)["wm"], size, np.uint8)
        white_subject(where / "r", content, rng)
    else:
        subject(where / "r", rng, int(rng.choice([mgh.INT, mgh.UCHAR])))
    options = {
        f"-t {rng.integers(0, 6)}": 0.3, f"-d {rng.integers(1, 12)}": 0.25, "-f": 0.3, "-lta out.lta": 0.3, "-s 1": 0.1, "-force": 0.3,
    }  # fmt: skip
    chosen = [o for o, q in options.items() if rng.random() < q]
    how = "-a 0" if white else f"-m {rng.choice([0.5, 1, 2, 4])}"
    threads = rng.choice([1, 1, 2, 4])
    return " ".join([f"OMP_NUM_THREADS={threads}", HERE, how, *chosen, "r"])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_head(kept: Path, checks: CheckList) -> None:
    """recon-all's own call on a head, against what the recording kept: the segmentation, the transform and
    the lines. The call runs in a folder of its own that holds copies of the two volumes it reads."""
    mri = kept / "mri"
    volume = undated((mri / "aseg.auto.mgz").read_bytes())
    count = int(np.prod(np.frombuffer(volume, ">i4", 7)[1:5]))
    end = 284 + count * {0: 1, 1: 4, 3: 4, 4: 2}[int(np.frombuffer(volume, ">i4", 7)[5])] + 20
    log = said_in_log(kept, PROGRAM, kept.name)
    line = "-aseg aseg.auto_noCCseg.mgz -o aseg.auto.mgz -lta transforms/cc_up.lta"
    for mode, threads in (("reproduce", 1), ("fix", 4)):

        def copies(where: Path) -> None:
            (where / "r" / "mri").mkdir(parents=True)
            (where / "transforms").mkdir()
            for name in ("aseg.auto_noCCseg.mgz", "norm.mgz"):
                (where / "r" / "mri" / name).write_bytes((mri / name).read_bytes())

        with folder(copies) as at:
            env = {"OMP_NUM_THREADS": str(threads), "SUBJECTS_DIR": "."}
            (code, out, _), _named = larmorx(PROGRAM, [*line.split(), "r"], at.where, env, mode)
            files = at.written()
        mine = files.get("r/mri/aseg.auto.mgz", b"")
        differ = -1
        if len(mine) >= end:
            a, b = (np.frombuffer(v[:end], np.uint8) for v in (mine, volume))
            differ = int(np.count_nonzero(a != b))
        checks(f"{line} ({mode}, {threads} threads): the recorded segmentation, every byte",
               code == 0 and differ == 0, metric="bytes that differ", value=differ, threshold=0,
               detail=f"status {code}")  # fmt: skip
        # (the files' names, and the first lines' times, are the recording's own)
        plain = lambda b: [x for x in b.decode().splitlines() if not x.startswith(("#", "filename"))]  # noqa: E731  # fmt: skip
        ours = plain(files.get("transforms/cc_up.lta", b""))
        theirs = plain((mri / "transforms" / "cc_up.lta").read_bytes())
        checks(f"{line} ({mode}): the recorded transform", ours == theirs)
        said = [mask(x) for x in re.split(r"[\r\n]", out) if x and "/mri/" not in x and "transforms/" not in x]  # fmt: skip
        rest = iter([mask(x) for y in log for x in re.split(r"[\r\n]", y)])
        missing = next((x for x in said if not any(x == y for y in rest)), "")
        checks(f"{line} ({mode}): the recorded output's lines", not missing, detail=missing[:300])


def run_case(case: Case, checks: CheckList) -> None:
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if "1thread" not in str(h)]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's call on a recorded head"
    return [
        *LINES_OF.cases(tier),
        *(
            Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h)))
            for h in heads
        ),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_cc: the clean room",
        tool="larmorx freesurfer mri_cc (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_cc, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_cc.md` and runs of FreeSurfer's program. Not compared: a slab past the volume's last column (FS-1215: FreeSurfer reads on into other memory) and its tables written past their ends (FS-1201, FS-1206).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, both ways to the callosum, kinds of volume, and the failures), seeded heads with seeded options: exit status, both streams and every file written.",
            "Recon-all's call on 12 recordings, against what the recordings kept: every byte of the segmentations, the transforms and the log's lines, in both modes, on one thread and on four.",
            *times_on_threads("mri_cc", "cc-time.json"),
        ],
    )
