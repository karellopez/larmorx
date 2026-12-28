# SPDX-License-Identifier: Apache-2.0
"""Parity of ``tkregister2_cmdl`` (the clean room of crate larmorx-fs-cortex, written from ``specs/tkregister2_cmdl.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with three small subjects and volumes that hold no image (the program reads headers only):
a conformed target, a coronal one of another size, an oblique axial one; every source of a registration with every form it is
written in, every option, message and failure of the specification."""

from __future__ import annotations

import contextlib
import re
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, folder
from larmorx_validation.parity.freesurfer_segreg import run_lines
from larmorx_validation.parity.harness import CaseResult, Suite

SUITE = "freesurfer-tkreg"
PROGRAM = "tkregister2_cmdl"

CORONAL = np.array([[-1.0, 0, 0], [0, 0, 1], [0, -1, 0]])


def turned(x: float, y: float, z: float) -> np.ndarray:
    """A turn by three small angles, from whole numbers and square roots alone."""
    out = np.eye(3)
    for (i, j), t in (((1, 2), x), ((0, 2), y), ((0, 1), z)):
        c = np.sqrt(1 - t * t)
        r = np.eye(3)
        r[i, i], r[j, j], r[i, j], r[j, i] = c, c, -t, t
        out = out @ r
    return out


def header(name: Path, shape: tuple[int, ...], axes: np.ndarray, size: tuple[float, ...], centre: tuple[float, ...]) -> None:  # fmt: skip
    a = np.eye(4)
    a[:3, :3] = axes * np.array(size)
    a[:3, 3] = np.array(centre) - a[:3, :3] @ (np.array(shape[:3]) / 2)
    data = np.zeros(shape, np.uint8)
    if name.name.endswith((".nii", ".nii.gz")):
        nib.save(nib.Nifti1Image(data, a), name)
    else:
        nib.save(nib.MGHImage(data, a), name)


def fill(folder: Path) -> None:
    axial = turned(0.1, -0.05, 0.2) @ np.diag([-1.0, 1, 1])
    for s, shape, axes, size, centre in (
        ("s1", (256, 256, 256), CORONAL, (1.0, 1, 1), (3, -4, 5)),
        ("s2", (32, 40, 36), CORONAL, (2.0, 2, 1.5), (3, -4, 5)),
        ("s3", (40, 44, 30), axial, (1.5, 1.4, 2), (-7, 2, 11)),
    ):
        (folder / s / "mri/transforms").mkdir(parents=True)
        for v in ("orig", "T1", "nu"):
            header(folder / s / f"mri/{v}.mgz", shape, axes, size, centre)
        rows = "1.05 0.02 -0.01 2.5\n0.03 0.98 0.1 -7.25\n-0.02 -0.11 1.02 4.125"
        (folder / s / "mri/transforms/talairach.xfm").write_text(
            f"MNI Transform File\n% made by larmorx\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n"
        )
        write_lta(folder / s / "mri/transforms/talairach.lta", folder / s / "mri/nu.mgz", folder / "mov.mgz", 0)  # fmt: skip
        write_lta(folder / s / "mri/transforms/talairach_with_skull.lta", folder / s / "mri/nu.mgz", folder / "mov.mgz", 1)  # fmt: skip
    header(folder / "mov.mgz", (20, 24, 18), axial, (3.0, 3.2, 3.5), (1, 2, 3))
    header(folder / "plus.nii.gz", (24, 20, 16, 2), turned(-0.1, 0.12, 0.05), (2.5, 2.5, 4), (-4, 1, 2))  # fmt: skip
    header(folder / "whole.nii", (30, 30, 20), turned(0.02, 0.03, -0.1) @ np.diag([-1.0, 1, 1]), (4.0, 4, 5), (0, 0, 1))  # fmt: skip
    rows = "0.99 0.1 -0.02 3.5\n0.015 -0.06 0.998 -2.25\n0.1 -0.994 -0.06 1.75\n0 0 0 1\n"
    for name, end in (("tk", "tkregister\n"), ("round", "round\n"), ("floor", "floor\n"), ("bare", ""), ("odd", "zork\n")):  # fmt: skip
        (folder / f"{name}.dat").write_text(f"s2\n3.0\n3.5\n0.15\n{rows}{end}")
    (folder / "a b.dat").write_text("kept\n")
    (folder / "short.dat").write_text("s2\n3.0\n3.5\n0.15\n1 0 0\n")
    (folder / "dark.dat").write_text(f"s2\n3.0\n3.5\n0\n{rows}round\n")
    (folder / "matrix").write_text(rows)
    (folder / "short.mat").write_text("1 0 0 0\n0 1 0 zork\n")
    (folder / "flat.mat").write_text("0 0 0 0\n" * 3 + "0 0 0 1\n")
    (folder / "v2v").write_text(
        "# voxels to voxels\n0.5 0.01 0 1\n0 0.45 0.02 2\n# more\n0.01 0 0.4 -1\n0 0 0 1\n"
    )
    (folder / "v2v.short").write_text("0.5 0.01 0 1\n0 0.45\n")
    (folder / "v2v.word").write_text("0.5 0.01 0 1\n0 zork\n")
    (folder / "to.xfm").write_text((folder / "s1/mri/transforms/talairach.xfm").read_text())
    (folder / "bad.xfm").write_text("not a transform\n")
    for name, kind in (("vox.lta", 0), ("ras.lta", 1), ("tkr.lta", 14)):
        write_lta(folder / name, folder / "mov.mgz", folder / "s2/mri/orig.mgz", kind)
    (folder / "feat/reg/freesurfer").mkdir(parents=True)
    header(folder / "feat/example_func.nii.gz", (20, 20, 14), np.diag([-1.0, 1, 1]), (3.0, 3, 4), (0, 0, 0))  # fmt: skip
    (folder / "feat/reg/example_func2standard.mat").write_text(rows)
    (folder / "feat/reg/freesurfer/register.dat").write_text((folder / "round.dat").read_text())
    (folder / "empty/reg/freesurfer").mkdir(parents=True)
    (folder / "empty/reg/example_func2standard.mat").write_text(rows)
    (folder / "empty/reg/freesurfer/register.dat").write_text((folder / "round.dat").read_text())
    (folder / "fsl/data/standard").mkdir(parents=True)
    (folder / "fs/average").mkdir(parents=True)
    header(folder / "fs/average/mni305.cor.mgz", (256, 256, 256), CORONAL, (1.0, 1, 1), (0, 0, 0))
    header(folder / "fs/average/other.mgz", (32, 40, 36), CORONAL, (2.0, 2, 1.5), (3, -4, 5))
    (folder / "fs/FreeSurferColorLUT.txt").write_text("0 Unknown 0 0 0 0\n2 White 245 245 245 0\n")
    header(folder / "s2/mri/aseg.mgz", (32, 40, 36), CORONAL, (2.0, 2, 1.5), (3, -4, 5))
    header(folder / "fsl/data/standard/avg152T1.nii.gz", (46, 55, 46), np.diag([-1.0, 1, 1]), (4.0, 4, 4), (1, -17, 19))  # fmt: skip


def write_lta(name: Path, src: Path, dst: Path, kind: int) -> None:
    rows = "0.98 0.1 -0.02 1.5\n0.05 1.01 0.03 -2.5\n0.01 -0.04 0.99 0.75\n0 0 0 1\n"
    text = f"type      = {kind}\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n{rows}"
    for side, v in (("src", src), ("dst", dst)):
        shape, a = ((20, 24, 18), np.eye(4)) if not v.exists() else nib_header(v)
        size = np.linalg.norm(a[:3, :3], axis=0)
        cosines = a[:3, :3] / size
        c = a[:3, :3] @ (np.array(shape[:3]) / 2) + a[:3, 3]
        text += f"{side} volume info\nvalid = 1  # volume info valid\nfilename = {v.name}\nvolume = {shape[0]} {shape[1]} {shape[2]}\n"
        text += "voxelsize = {:.15e} {:.15e} {:.15e}\n".format(*size)
        for axis, k in (("xras", 0), ("yras", 1), ("zras", 2)):
            text += "{}   = {:.15e} {:.15e} {:.15e}\n".format(axis, *cosines[:, k])
        text += "cras   = {:.15e} {:.15e} {:.15e}\n".format(*c)
    name.write_text(f"{text}subject s2\nfscale 0.1\n")


def nib_header(v: Path) -> tuple[tuple[int, ...], np.ndarray]:
    image = nib.load(v)
    return image.shape, image.affine


def mask(text: str) -> str:
    """The random part of a temporary file's name and the version line's clock hidden."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    return re.sub(r"tmp\.[A-Za-z0-9]{6}", "tmp.*", text)


class Named(Folder):
    """A folder whose files are told without the random part of their names and the date in a transform."""

    def written(self) -> Files:
        dated = rb"(?m)^% [A-Z][a-z]{2} [A-Z][a-z]{2} [ \d]\d [\d:]{8} \d{4}$"
        return {mask(k): re.sub(dated, b"% <date>", v) for k, v in super().written().items()}


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Named
        yield at


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=. FREESURFER_HOME=fs TMPDIR=. FSLOUTPUTTYPE=NIFTI_GZ {t}" for t in texts]


OUTPUTS = "--reg out.dat --fslregout out.mat --freeview out.fv --ltaout out.lta --xfmout out.xfm --det out.det"
TARGETS = ("--s s1", "--s s2", "--s s3 --fstarg --targ orig", "--targ plus.nii.gz")
MOVABLES = ("mov.mgz", "plus.nii.gz", "s1/mri/orig.mgz")
HEAD = "--mov mov.mgz --regheader --reg out.dat"

GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "FREESURFER_HOME=fs", "FREESURFER_HOME=fs --noedit", "FREESURFER_HOME=fs --sd . --noedit", "FREESURFER_HOME= SUBJECTS_DIR=. --noedit",
        *lines("--help", "--version", "--Version", "--all-info", f"{HEAD} --s s2 --version", "--noedit", "bogus", "-mov x", "--bogus", "-x", "--mov", "--rot 1 2", "--int x", "--mov mov.mgz", "--mov mov.mgz --regheader", f"{HEAD} --s nobody", "--mov none.mgz --s s2 --regheader --reg out.dat",
               f"{HEAD} --targ none.mgz", f"{HEAD} --targ orig --fstarg --s nobody", "--mov mov.mgz zork --s s2", f"{HEAD} --s s2 --plane zork", f"{HEAD} --s s2 --volview zork", f"{HEAD} --s s2 --float2int zork", "--fstal --regheader --s s1", "--fstal --s s1 --regheader-center", "--mov mov.mgz --xfm to.xfm --fsl matrix --reg out.dat --s s2",
               f"{HEAD} --fsl matrix --s s2", f"{HEAD} --int whole.nii round.dat --s s2", "--fstal --s ''", f"{HEAD} --s s2 --size", f"{HEAD} --s s2 --targ-orientation XYZ", f"{HEAD} --s s2 --mov-orientation RAR", f"{HEAD} --s s2 --title a --tcl b --slice 3 --fov 3 --movscale 1 --movframe 0 --contrast 1 --midpoint 2 --surf-rgb 1 2 3 --surf white --surfs --plane hor --volview mov --float2int round --size 2 --fixonly --inorm --tag --2 --lh-only --mgz",
               f"{HEAD} --S s2")]),
    "sources": ("every source of a registration, on three kinds of targets, written in every form", lines(
        *(f"--mov {m} {t} --regheader {OUTPUTS}" for t in TARGETS for m in MOVABLES),
        *(f"--mov mov.mgz {t} {s} {OUTPUTS}" for t in TARGETS for s in ("--regheader-center", "--identity", "--xfm to.xfm", "--ixfm to.xfm", "--fsl matrix", "--vox2vox v2v", "--int whole.nii round.dat", "--lta vox.lta", "--lta ras.lta", "--lta tkr.lta", "--lta-inv vox.lta")),
        *(f"--mov mov.mgz --s s2 {s} {OUTPUTS}" for s in ("--fsl short.mat", "--fsl none.mat", "--vox2vox none", "--vox2vox v2v.short", "--vox2vox v2v.word", "--xfm none.xfm", "--xfm bad.xfm", "--ixfm none.xfm", "--lta none.lta", "--lta matrix", "--int none.mgz round.dat", "--int whole.nii none.dat", "--fsl flat.mat", "--fslreg matrix --identity", "--lta vox.lta --ltaout-inv")))),
    "files": ("a registration's file read: its methods, endings and faults", lines(
        *(f"--mov mov.mgz --reg {r}.dat {n}" for r in ("tk", "round", "floor", "bare", "odd", "short", "none", "dark") for n in ("", "--nofix", "--targ s3/mri/orig.mgz --fslregout out.mat --ltaout out.lta")),
        *(f"--mov mov.mgz --reg {r}.lta --s {s}" for r in ("vox", "ras", "tkr") for s in ("s1", "s3")), "--mov mov.mgz --reg round.dat --s s1 --fmov 0.7 --rot 3 -2 1 --trans 1 2 -3", "--mov mov.mgz --identity --s s3 --reg out.dat --rot 3 -2 1", f"{HEAD} --s s3 --rot 1 2 3", f"{HEAD} --s s2 --trans 1 2 3", "--mov mov.mgz --fsl matrix --s s1 --trans 1 2 3 --reg out.dat")),
    "outputs": ("where the results go, and those that cannot be written", lines(
        f"{HEAD}~x --s s2", "--mov mov.mgz --regheader --s s2 --reg out.lta", "--mov mov.mgz --regheader --s s3 --reg out.xfm", f"{HEAD} --s s3 --ltaout out.reg", f"{HEAD} --s s3 --ltaout out.d.dat", f"{HEAD} --s s2 --ltaout out.xfm", f"{HEAD} --s s2 --ltaout-inv", f"{HEAD} --s s2 --ltaout out.lta --ltaout-inv --movbright 3",
        *(f"{HEAD} --s s2 --{o} none/x" for o in ("fslregout", "freeview", "ltaout", "xfmout", "det")), "--mov mov.mgz --regheader --s s2 --reg none/x.dat", "--mov mov.mgz --regheader --s s2 --reg none/x.lta", f"{HEAD} --s s2 --fslregout out.mat --mov plus.nii.gz", "--mov mov.mgz --regheader --s s2 --check-reg", "--mov mov.mgz --regheader --s s2 --reg round.dat", "--mov mov.mgz --regheader --s s2 --reg 'a b.dat'",
        f"{HEAD} --s {'z' * 1001}", f"{HEAD} --targ {'z' * 1001}", f"{HEAD} --targ {'z' * 999}", f"--mov mov.mgz --regheader --s s2 --reg {'./' * 509}out.x", f"--mov mov.mgz --regheader --s s2 --reg {'./' * 510}out.x", f"{HEAD} --s s2 --ltaout {'./' * 510}out.x",
        f"{HEAD} --s s2 --freeview out.fv --int whole.nii round.dat", "--mov mov.mgz --int whole.nii round.dat --s s3 --reg out.dat --freeview out.fv"), ),
    "volumes": ("the two volumes: names, formats, orientations", lines(
        "--mov mov.mgz mgz --targ s2/mri/orig.mgz mgz --regheader --reg out.dat", "--mov mov.mgz nii --targ s2/mri/orig.mgz --regheader --reg out.dat", "--mov matrix --s s2 --regheader --reg out.dat", f"{HEAD} --targ matrix", f"{HEAD} --targ T1 --fstarg --s s2", f"{HEAD} --targ T1.mgz --fstarg --s s2", f"{HEAD} --targ s2/mri/T1.mgz --nofstarg",
        *(f"{HEAD} --{w}-orientation {o} --s {s} --ltaout out.lta --xfmout out.xfm" for w, o in (("targ", "LIA"), ("targ", "RAS"), ("mov", "LAS"), ("mov", "PSR")) for s in ("s1", "s3")), f"{HEAD} --conf-targ --s s3 --ltaout out.lta", f"{HEAD} --s s2 --sd nowhere", f"{HEAD} --s s2 --seg none.mgz", f"{HEAD} --s s2 --aseg", f"{HEAD} --s s2 --wmparc", "--mov mov.mgz --reg round.dat --seg s2/mri/aseg.mgz")),
    "talairach": ("the talairach mode, the atlas's transforms, FSL's folders", lines(
        *(f"--fstal --s {s}{o}" for s in ("s1", "s2", "s3") for o in ("", " --no-zero-cras", " --nofixxfm", " --ltaout out.lta --fslregout out.mat")), "--fstal-avi --s s1", "--fstal-targ none.mgz --s s1", "--fstal-targ other.mgz --s s3", "--fstal --s s1 --mov mov.mgz --reg out.dat", "--talxfmname none.xfm --s s1 --mov mov.mgz", "--talxfmname talairach.xfm --s s2 --mov mov.mgz",
        "--gca s1 --reg out.dat", "--gca s3 --reg out.dat", "--gca nobody --reg out.dat", "--gca-skull s2", "--gca-skull s2 --reg out.dat --ltaout out.lta", "--gca-skull s1", "--fsfeat feat --s s2", "--fsfeat nofeat", "--fsfeat empty", "--fsl-targ --mov mov.mgz --regheader --reg out.dat"),
        ),
    "fsl": ("FSL's templates and output types", [f"SUBJECTS_DIR=. FREESURFER_HOME=fs TMPDIR=. {t}" for t in (
        f"{HEAD} --s s2 --fslregout out.mat", "--mov mov.mgz --s s2 --fsl matrix --reg out.dat", "FSLDIR=fsl FSLOUTPUTTYPE=NIFTI --feat feat", "FSLDIR=fsl FSLOUTPUTTYPE=ANALYZE --mov plus.nii.gz --s s2 --fsl matrix --reg out.dat --fslregout out.mat",
        "FSLDIR=fsl --mov mov.mgz --fsl-targ --regheader --reg out.dat", "FSLDIR=fsl --mov mov.mgz --fsl-targ-lr --regheader --reg out.dat", f"FSLOUTPUTTYPE=NIFTI_PAIR {HEAD} --targ plus.nii.gz --mov plus.nii.gz --fslregout out.mat", "FSLDIR=nofsl FSLOUTPUTTYPE=NIFTI --feat feat", "FSLDIR=fsl FSLOUTPUTTYPE=NIFTI --feat empty", "FSLDIR=fsl FSLOUTPUTTYPE=NIFTI --feat nofeat")]),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    a, b, c = (f"{x:.3f}" for x in rng.uniform(-20, 20, 3))
    source = one("--regheader", "--regheader-center", "--identity", "--xfm to.xfm", "--ixfm to.xfm", "--fsl matrix", "--vox2vox v2v", "--int whole.nii round.dat", "--lta vox.lta", "--lta-inv ras.lta", "--reg tk.dat", "--reg round.dat", "--reg tkr.lta")  # fmt: skip
    parts = [f"--mov {one(*MOVABLES)}", one(*TARGETS), source]
    parts += ["--reg out.dat"] if not source.startswith("--reg ") else []
    more = [f"--rot {a} {b} {c}", f"--trans {a} {b} {c}", "--fslregout out.mat", "--freeview out.fv", "--ltaout out.lta", "--ltaout out.lta --ltaout-inv", "--xfmout out.xfm", "--det out.det", f"--fmov {one(0, 0.5, 3)}", f"--mov-orientation {one('LAS', 'RAS', 'LIA', 'PSR')}", f"--targ-orientation {one('LAS', 'RAS', 'LIA')}", "--nofix"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(1, 6), replace=False)
    return lines(" ".join([*parts, *(more[k] for k in chosen)]))[0]


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (40, 1), "standard": (600, 2)},
    draw,
    {"mask": mask, "memory": ("FS-1787",), "before": True},
)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification; every source of a registration with every form it is written "
        "in, on three kinds of targets) and drawn ones, on volumes that hold headers only.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer tkregister2_cmdl: the clean room",
        tool="larmorx freesurfer tkregister2_cmdl (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's tkregister2_cmdl, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=lambda tier: [] if available() else LINES.cases(tier),
        run_case=lambda case, checks: run_lines(case, checks, LINES, subject),
        notes="The clean room was written from `specs/tkregister2_cmdl.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )
