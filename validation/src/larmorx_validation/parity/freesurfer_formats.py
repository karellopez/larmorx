# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's volume programs (the clean rooms of crate larmorx-fs-volumes) on the volume formats
other than MGH: COR folders, ANALYZE, bshort and bfloat slices, NIfTI, as every input of every
program and as its output, against FreeSurfer 8.2.0's programs, which are run, never opened.

The formats themselves are the library's (``crates/larmorx-fs-core``, its own comparisons); here
each program meets them: the messages in their place, the types of voxels they bring, the exit
status when one cannot be written. Machinery: :mod:`~larmorx_validation.parity.freesurfer_lines`.
"""

from __future__ import annotations

import re
import struct
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_ants_n4 as n4
from larmorx_validation.parity import freesurfer_calc as calc
from larmorx_validation.parity import freesurfer_edit_wm as edit
from larmorx_validation.parity import freesurfer_make_uchar as uchar
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-formats"
SHAPE = (24, 22, 20)

#: Each program's lines: ``{i}`` an input in a format, ``{o}`` an output.
PROGRAMS: dict[str, list[str]] = {
    "lta_convert": ["--inlta identity.nofile --src {i} --trg wm.mgz --outlta {o}.lta", "--inlta identity.nofile --src wm.mgz --trg {i} --outlta {o}.lta"],
    "mri_add_xform_to_header": ["-c t.xfm {i} {o}", "t.xfm {i} {o}", "-v t.xfm {i} empty", "-c t.xfm {i}"],
    "mri_binarize": ["--i {i} --min 1 --o {o}", "--i wm.mgz --mask {i} --min 1 --o {o}", "--i {i} --match 2 41 --o {o} --uchar"],
    "mri_edit_wm_with_aseg": ["{i} brain.mgz aseg.mgz {o}", "-keep-in wm.mgz {i} aseg.mgz {o}", "wm.mgz brain.mgz {i} {o}", "-wmsa {i} wm.mgz brain.mgz aseg.mgz {o}", "-label-acj {i} {o}", "-sa-fix-acj aseg.mgz 255 127 {i} {o}"],
    "mri_info": ["{i}", "--stats {i}", "--vox2ras {i} --type"],
    "mri_make_uchar": ["{i} t.xfm {o}"],
    "mri_mask": ["{i} wm.mgz {o}", "-T 0.5 brain.mgz {i} {o}", "-BB 1 {i} wm.mgz {o}"],
    "mri_pretess": ["{i} wm brain.mgz {o}", "wm.mgz wm {i} {o}"],
    "mri_normalize": ["-seed 1 -no1d -n 1 {i} {o}", "-seed 1 -n 0 -aseg {i} -mask {i} brain.mgz {o}"],
    "mri_segment": ["-n 0 {i} {o}"],
    "AntsDenoiseImageFs": ["-i {i} -o {o}"],
    "AntsN4BiasFieldCorrectionFs": ["-i {i} -o {o} -t 2 -d uchar", "-i brain.mgz -m {i} -o {o} -t 2"],
}  # fmt: skip
INPUTS = ("cor", "cor/COR-001", "cor/COR-.info", "a.img", "a.hdr", "s.img", "b_000.bshort", "b_", "b.bhdr", "f_000.bfloat", "a.nii", "a.nii.gz", "wm.mgz")  # fmt: skip
#: The values of a surface's vertices (``lh.thickness``, ``lh.area``, ...) as volumes of one row: each program's lines.
VALUES: dict[str, list[str]] = {
    "mri_concat": ["{a} {b} --o {o}", "{a} {b} {a} --mean --o {o}", "--i {a} --i {b} --paired-diff-norm --mul 100 --o {o}", "{a} m.mgz --o {o}", "{a} short.mgz --o {o}", "{a} {b} --mask {b} --max --o {o}"],
    "mri_info": ["{a}", "--stats {a}", "--dim {a} {b}"],
    "mri_binarize": ["--i {a} --min 0.5 --o {o}", "--i m.mgz --mask {a} --min 1 --o {o}", "--i {a} --match 1 2 --o {o}"],
    "mri_mask": ["{a} {b} {o}", "-T 0.5 {a} {b} {o}", "m.mgz {a} {o}"],
    "mri_segstats": ["--seg seg.mgz --i {a} --sum {o}.txt", "--seg {b} --i {a} --id 1 2 --sum {o}.txt"],
    "mris_calc": ["-o {o} {a} mul {b}", "{a} mean", "-o {o} m.mgz add {a}"],
}  # fmt: skip
VALUE_FILES = ("lh.thickness", "lh.area", "surf/rh.curv", "./lh.sulc", "lh.old.curv", "lh.cut.area", "lh.nan.thickness", "lh.empty.curv", "lh.white", "lh.none.area", "lh.many.curv")  # fmt: skip
OUTPUTS = ("out", "empty", "out.img", "out.hdr", "out_000.bshort", "out.bfloat", "out.bhdr", "out.nii", "no/out.img", "no/out.bshort")  # fmt: skip


def cor(where: Path, v: np.ndarray) -> None:
    """A folder of coronal slices with its header."""
    w, h, d = v.shape
    where.mkdir()
    half = [n / 2000 for n in (w, h, d)]
    ends = "".join(f"strt{a} {-n:f}\nend{a} {n:f}\n" for a, n in zip("xyz", half, strict=True))
    text = (f"imnr0 1\nimnr1 {d}\nptype 2\nx {w}\ny {h}\nfov {w / 1000:f}\nthick 0.001\npsiz 0.001\nlocatn 0\n{ends}"
            "tr 0.0\nte 0.0\nti 0.0\nflip angle 0.0\nras_good_flag 1\nx_ras -1 0 0\ny_ras 0 0 -1\nz_ras 0 1 0\nc_ras 1 2 3\n")  # fmt: skip
    (where / "COR-.info").write_text(text)
    for z in range(d):
        (where / f"COR-{z + 1:03d}").write_bytes(v[:, :, z].astype(np.uint8).tobytes(order="F"))


def bvolume(where: Path, stem: str, v: np.ndarray, kind: str) -> None:
    """One file per slice, with its header of four numbers."""
    stored, ending = {"short": (">i2", "bshort"), "float": (">f4", "bfloat")}[kind]
    for z in range(v.shape[2]):
        (where / f"{stem}_{z:03d}.hdr").write_text(f"{v.shape[1]} {v.shape[0]} 1 0\n")
        (where / f"{stem}_{z:03d}.{ending}").write_bytes(
            v[:, :, z].astype(stored).tobytes(order="F")
        )


def analyze(where: Path, stem: str, v: np.ndarray, code: int, stored: str) -> None:
    """ANALYZE's header and voxels."""
    head = bytearray(348)
    struct.pack_into("<i", head, 0, 348)
    struct.pack_into("<8h", head, 40, 3, *v.shape, 1, 0, 0, 0)
    struct.pack_into("<2h", head, 70, code, 8 * np.dtype(stored).itemsize)
    struct.pack_into("<8f", head, 76, 0, 1, 1.5, 2, 0, 0, 0, 0)
    (where / f"{stem}.hdr").write_bytes(head)
    (where / f"{stem}.img").write_bytes(v.astype(stored).tobytes(order="F"))


def fill(where: Path) -> None:
    import nibabel as nib

    rng = np.random.default_rng(77)
    labels = edit.head(rng, SHAPE)
    wm, brain = edit.white_of(rng, labels), edit.brain_of(rng, labels)
    for name, v, kind in (("wm", wm, mgh.UCHAR), ("brain", brain, mgh.UCHAR), ("aseg", labels, mgh.INT)):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(v, kind=kind))
    (where / "t.xfm").write_text(uchar.transforms()["tal.xfm"])
    (where / "empty").mkdir()
    # (labels are a white matter, intensities, a mask and a segmentation alike)
    cor(where / "cor", labels)
    analyze(where, "a", labels, 2, "u1")
    analyze(where, "s", labels, 4, "<i2")
    bvolume(where, "b", labels, "short")
    bvolume(where, "f", labels + 0.25, "float")
    affine = np.array([[-1.0, 0, 0, 10], [0, 0, 1, -9], [0, -1, 0, 8], [0, 0, 0, 1]])
    for name in ("a.nii", "a.nii.gz"):
        nib.Nifti1Image(labels.astype(np.uint8), affine).to_filename(where / name)


def values(v: np.ndarray, count: int | None = None, each: int = 1) -> bytes:
    """A file of one number a vertex, as FreeSurfer writes ``lh.thickness``."""
    head = b"\xff\xff\xff" + struct.pack(
        ">3i", len(v) if count is None else count, 2 * len(v), each
    )
    return head + np.asarray(v, ">f4").tobytes()


def fill_values(where: Path) -> None:
    rng = np.random.default_rng(78)
    v = np.round(rng.normal(size=60) * 2, 3)
    w = rng.integers(0, 4, 60)
    (where / "surf").mkdir()
    holes = v.copy()
    holes[7] = np.nan
    old = struct.pack(">I", 60)[1:] + struct.pack(">I", 116)[1:]
    files = {
        "lh.thickness": values(v), "lh.area": values(w), "surf/rh.curv": values(v[::-1]), "lh.sulc": values(-v), "lh.old.curv": old + (v * 100).astype(">i2").tobytes(), "lh.cut.area": values(v)[:120],
        "lh.nan.thickness": values(holes), "lh.empty.curv": b"", "lh.white": values(v), "lh.many.curv": values(np.concatenate([v, w]), 60, 2),
    }  # fmt: skip
    for name, b in files.items():
        (where / name).write_bytes(b)
    for name, data, kind in (("m", v, mgh.FLOAT), ("seg", w, mgh.INT), ("short", v[:50], mgh.FLOAT)):  # fmt: skip
        mgh.write(where / f"{name}.mgz", mgh.mgh(data.reshape(-1, 1, 1), kind=kind))


def value_lines(program: str) -> list[str]:
    out = []
    for t in VALUES[program]:
        out += [t.format(a=a, b="lh.area", o="out.mgz") for a in VALUE_FILES]
        out += [t.format(a="lh.thickness", b=b, o="out.mgz") for b in VALUE_FILES if "{b}" in t]
        if "{o}" in t and "{o}.txt" not in t:
            out += [t.format(a="lh.thickness", b="lh.area", o=o) for o in ("lh.out", "lh.out.curv", "surf/lh.thickness", "out.nii")]  # fmt: skip
    return [f"OMP_NUM_THREADS=1 {line}" for line in dict.fromkeys(out)]


def lines(program: str) -> list[str]:
    """Every input in every format, and every output from one input."""
    if program.startswith("values: "):
        return value_lines(program.removeprefix("values: "))
    out = []
    for t in PROGRAMS[program]:
        end = "" if program == "lta_convert" else ".mgz"
        out += [t.format(i=i, o=f"out{end}") for i in INPUTS]
        if "{o}" in t and program != "lta_convert":
            out += [t.format(i="wm.mgz", o=o) for o in OUTPUTS]
    return [f"OMP_NUM_THREADS=1 {line}" for line in dict.fromkeys(out)]


def mask(text: str) -> str:
    """What differs from run to run in the programs' streams hidden."""
    text = re.sub(r"\S+ seconds", "* seconds", edit.mask(text))
    text = re.sub(r"(segmentation took )\d+\.\d", r"\1*", text)
    return re.sub(r"(?m)^(FreeSurfer|create|modif).*(\d\d:\d\d:\d\d).*$", r"\1 *", text)


#: (FS-58: a volume of a header alone written by its name, a crash of FreeSurfer's)
MEMORY = ("FS-52", "FS-53", "FS-58", "FS-167", "FS-504", "FS-597", "FS-600", "FS-1236")


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    how: Counter[str] = Counter()
    of = lines(case.payload)
    program = case.payload.removeprefix("values: ")
    more = {"mask": calc.mask if program == calc.PROGRAM else mask}
    if "Ants" in program:
        more = {**n4.MORE, "mask": lambda t: mask(n4.MORE["mask"](t))}
    with folder(fill if program == case.payload else fill_values) as at:
        wrong = compare_lines(program, of, at, how, memory=MEMORY, **more)
    checks(f"{len(of)} lines", not wrong, metric="count", value=len(wrong), threshold=0,
           detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported",
           detail=counts)  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    what = "every input and output in the formats other than MGH"
    values = "every input as a surface's file of one number a vertex"
    return [Case(p, "program", what, p) for p in PROGRAMS] + [
        Case(f"values-{p}", "program", values, f"values: {p}") for p in VALUES
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's volume programs on COR, ANALYZE, bshort, bfloat and NIfTI volumes: the clean rooms",
        tool="larmorx freesurfer <program> (the clean rooms, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case",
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
        notes="Each program's own suite compares its options on MGH volumes; the library's own comparisons hold every form of these formats.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(lines(p)) for p in PROGRAMS)} lines: {len(PROGRAMS)} programs, each of their inputs in {len(INPUTS)} forms, their output in {len(OUTPUTS)}; "
            f"and {sum(len(value_lines(p)) for p in VALUES)} lines: {len(VALUES)} programs on a surface's files of one number a vertex (`lh.thickness`, ...) in {len(VALUE_FILES)} forms.",
        ],
    )
