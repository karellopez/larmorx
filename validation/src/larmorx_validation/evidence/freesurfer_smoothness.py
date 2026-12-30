# SPDX-License-Identifier: Apache-2.0
"""How smooth an image is, and an image made smoother: FreeSurfer 8.2.0's mri_fwhm beside its clean room, on functional images of fMRIPrep's
runs; and the mask whose voxel size spoils a smoothed image, which the clean room corrects."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Program
from larmorx_validation.evidence.freesurfer_cortex_page import document

TOOL = "freesurfer-smoothness"
FWHM = "mri_fwhm"
PROGRAMS = [Program(FWHM, "freesurfer-fwhm")]
HEAD = "ds000005-sub-01"
#: fMRIPrep's functional series: the head -> the run's files, without their endings.
SERIES = {
    HEAD: "sub-01/func/sub-01_task-mixedgamblestask_run-01",
    "ds002422-sub-02": "sub-02/func/sub-02_task-arithm_run-01",
    "ds005003-sub-RS001": "sub-RS001/ses-1/func/sub-RS001_ses-1_task-rest",
}


def prepared(head: str, what: str) -> Path:
    return common.oracles() / f"fmriprep-25.2.6/{head}-noreconall/out/{SERIES[head]}_{what}.nii.gz"


def smooth(ctx: core.Context, case: str, image: str, mask: str) -> object:
    """An image smoothed by 6 mm within the brain. ``image``: the functional reference or a volume of ones; ``mask``: the brain as fMRIPrep
    saved it, or the same voxels in a file that says 1 mm."""
    import nibabel as nib

    files = {"reference.nii.gz": prepared(HEAD, "desc-coreg_boldref"), "brain.nii.gz": prepared(HEAD, "desc-brain_mask")}  # fmt: skip

    def make(where: Path) -> None:
        a, b = (nib.load(str(where / n)) for n in files)
        v, k = np.asanyarray(a.dataobj).astype(np.float32), (np.asanyarray(b.dataobj) > 0).astype(np.float32)  # fmt: skip
        nib.save(nib.MGHImage(v if image == "image" else np.ones_like(v), a.affine), str(where / "image.mgz"))  # fmt: skip
        nib.save(nib.MGHImage(k, a.affine if mask == "own" else np.eye(4)), str(where / "mask.mgz"))

    argv = (FWHM, "--i", "image.mgz", "--mask", "mask.mgz", "--fwhm", "6", "--smooth-only", "--o", "smoothed.mgz")  # fmt: skip
    entry = clean.calls(ctx, TOOL, case, f"{FWHM} --smooth-only on {HEAD}'s functional image: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {"smoothed.mgz": "smoothed.mgz"}, prepare=make))  # fmt: skip
    if not (entry.dir / "in/image.mgz").is_file():
        make(entry.dir / "in")
    return entry


ARGV = f"{FWHM} --i image.mgz --mask mask.mgz --fwhm 6 --smooth-only --o smoothed.mgz"
BASE = clean.Layer("image", "image.mgz", "The input", "fMRIPrep 25.2.6's reference image of the series")  # fmt: skip


def example(ctx: core.Context, entry, **more) -> dict:
    inside = clean.read(entry.dir / "in/mask.mgz") > 0
    return clean.volumes(ctx, tool=TOOL, program=FWHM, entry=entry, sides=CALLED, head=HEAD, base=BASE, layers=[], out="smoothed.mgz", command=ARGV, view="volume", plane="axial", unit="", labels=False, region=inside,
                         where={"label": "Call", "text": "made for this page, on fMRIPrep's image and brain mask of the recorded run"}, caption="Shown inside the brain mask.", **more)  # fmt: skip


def corrected(ctx: core.Context, right, wrong) -> tuple[dict, tuple[dict, list]]:
    """The mask that says 1 mm, beside the same mask with the image's own voxel size."""
    out = "smoothed.mgz"
    good = clean.read(right.dir / "fs" / out)
    bad = clean.read(wrong.dir / "fs" / out)
    inside = clean.read(right.dir / "in/mask.mgz") > 0
    if not np.array_equal(clean.read(wrong.dir / "clean-fix" / out), good):
        raise ValueError("the correction is not FreeSurfer's result with the right mask")
    off = np.abs(bad.astype(np.float64) - good)[inside]
    reason = f"FS-2492: FreeSurfer smooths the mask by the voxel size that the mask's own file says. The clean room takes the image's: every one of its values is the one that FreeSurfer's program gives with the mask saved rightly ({int(inside.sum()):,} voxels, none differs)."  # fmt: skip

    def verdict(x: dict) -> dict:
        return {"verdict": "d13", "reason": reason}

    ex = example(
        ctx, wrong, ex_id="mask-ds000005", title="A mask saved with another voxel size", facts=[{"label": "The mask", "text": "fMRIPrep's brain mask, its voxels unchanged, in a file whose header says 1 x 1 x 1 mm (the image's are 3.1 x 3.1 x 4)"}],
        summary="Many tools save a mask and lose its voxel size. Smoothing within a mask divides by the smoothed mask, and FreeSurfer smooths that one by the size that the mask's file says: the two no longer belong together, and every value is wrong. Nothing says so.",
        shows=f"FreeSurfer's values are {100 * (bad[inside].mean() / good[inside].mean() - 1):.0f} % too high on average, by up to {off.max():.0f} at the brain's edge. The clean room gives by default what FreeSurfer gives with a rightly saved mask, and says that it does.",
        verdict=verdict,
    )  # fmt: skip
    ones = {k: smooth(ctx, f"ones-{k}", "ones", k) for k in ("own", "1mm")}
    rows = []
    for k, e, what in (("own", right, "the image's own voxel size"), ("1mm", wrong, "a voxel size of 1 mm")):  # fmt: skip
        one = {s: clean.read(ones[k].dir / s / out)[inside] for s in ("fs", "clean", "clean-fix")}
        mean = {s: clean.read(e.dir / s / out)[inside].mean(dtype="f8") for s in ("fs", "clean", "clean-fix")}  # fmt: skip
        if one["clean"].tobytes() != one["fs"].tobytes() or mean["clean"] != mean["fs"]:
            raise ValueError("reproduce differs")
        say = lambda v: f"{v.min():.2f} to {v.max():.2f}"  # noqa: E731
        rows.append({"head": f"The mask's file says {what}", "cells": [{"text": f"{mean['fs']:.1f}"}, {"text": say(one["fs"])}, {"text": f"{mean['clean-fix']:.1f}"}, {"text": say(one["clean-fix"])}, {"text": ""}],
                     "verdict": "d13" if mean["fs"] != mean["clean-fix"] else "bit-identical"})  # fmt: skip
    table = common.table("ones", f"How an old result can be tested: a volume of ones smoothed within the same mask. Clean room against the original: FreeSurfer `{FWHM}` 8.2.0", ["Mask", "FreeSurfer: the image's mean", "FreeSurfer: a volume of ones", "clean room (`fix`): the image's mean", "clean room (`fix`): a volume of ones", "Verdict"], rows,
                         "Inside the mask a smoothed volume of ones holds nothing but ones. With `reproduce` the clean room writes FreeSurfer's numbers in every row.")  # fmt: skip
    return ex, (table, [*ones.values()])


def numbers(folder: Path) -> list[str]:
    """The lines of a run's report that hold what was measured."""
    text = (folder / "report.txt").read_text(encoding="utf-8")
    return [x for x in text.splitlines() if x.split() and x.split()[0] in KEPT]


def measured(ctx: core.Context) -> tuple[dict, list]:
    """How smooth three series are, along each axis."""
    rows, entries = [], []
    for head in SERIES:
        argv = (FWHM, "--i", "series.nii.gz", "--mask", "mask.nii.gz", "--detrend", "2", "--sum", "report.txt", "--fwhmdat", "axes.txt")  # fmt: skip
        files = {"series.nii.gz": prepared(head, "desc-preproc_bold"), "mask.nii.gz": prepared(head, "desc-brain_mask")}  # fmt: skip
        e = clean.calls(ctx, TOOL, f"series-{head}", f"{FWHM} on {head}'s functional series: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {"report.txt": "report.txt", "axes.txt": "axes.txt"}))  # fmt: skip
        entries.append(e)
        said = dict(x.split(None, 1) for x in (e.dir / "fs/report.txt").read_text(encoding="utf-8").splitlines() if len(x.split(None, 1)) == 2)  # fmt: skip
        same = all(numbers(e.dir / s.label) == numbers(e.dir / "fs") and (e.dir / s.label / "axes.txt").read_bytes() == (e.dir / "fs/axes.txt").read_bytes() for s in CALLED)  # fmt: skip
        rows.append({"head": head, "sub": page.HEADS[head], "cells": [{"text": " x ".join(f"{float(x):.4g}" for x in said["voxelsize_mm"].split()) + " mm"}, *({"text": f"{float(said[k]):.4f}"} for k in ("colfwhm_mm", "rowfwhm_mm", "slicefwhm_mm", "outfwhm_mm")), {"text": f"{float(said['nresels']):,.0f}"}, {"text": "the same numbers" if same else "other numbers"}], "verdict": "bit-identical" if same else "open"})  # fmt: skip
    return common.table("measured", f"How smooth a functional series is, in mm, clean room against the original: FreeSurfer `{FWHM}` 8.2.0", ["Series", "Voxels", "Along the columns", "Along the rows", "Across the slices", "Together", "Independent pieces (resels)", "clean room, both modes, 1 and 4 threads"], rows,
                        "`mri_fwhm --i <series> --mask <brain> --detrend 2`: each voxel's slow drift is taken out, then the likeness of neighbouring voxels says how wide the image is smoothed (the width of a Gaussian at half its height). Shown to four places; compared: every digit of the program's report."), entries  # fmt: skip


#: The lines of the report that hold what was measured.
KEPT = ("searchspace_vox", "searchspace_mm3", "voxelvolume_mm3", "voxelsize_mm", "ar1mn", "colfwhm_mm", "rowfwhm_mm", "slicefwhm_mm", "outfwhm_mm", "reselvolume_mm3", "nresels", "nvox_per_resel")  # fmt: skip


def export(ctx: core.Context) -> dict:
    right, wrong = smooth(ctx, "smoothed-ds000005", "image", "own"), smooth(ctx, "mask-ds000005", "image", "1mm")  # fmt: skip
    first = example(
        ctx, right, ex_id="smoothed-ds000005", title="A functional image smoothed within the brain", facts=[],
        summary="A Gaussian of 6 mm along each axis. Only voxels of the brain count: what lies outside the mask is left out, and the values at the edge are divided by how much of the Gaussian lay inside, so that the brain's edge does not darken.",
        shows="Every voxel gets FreeSurfer's number.",
    )  # fmt: skip
    second, ones = corrected(ctx, right, wrong)
    return document(ctx, TOOL, "mri_fwhm", PROGRAMS, [(first, right), (second, wrong)], [measured(ctx), ones], {})  # fmt: skip
