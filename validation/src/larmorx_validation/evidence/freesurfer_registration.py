# SPDX-License-Identifier: Apache-2.0
"""A functional or T2-weighted image brought onto a head by the border of its cortex: FreeSurfer 8.2.0's bbregister, with the two programs
it is made of (mri_segreg, tkregister2_cmdl), beside their clean rooms, on fMRIPrep's and sMRIPrep's own calls."""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, surface_cut
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Program
from larmorx_validation.evidence.freesurfer_cortex_page import (
    compact,
    document,
    own,
    subject_of,
    values,
)

TOOL = "freesurfer-registration"
BBR, SEGREG, TK = "bbregister", "mri_segreg", "tkregister2_cmdl"
PROGRAMS = [
    Program(BBR, "freesurfer-bbr"),
    Program(SEGREG, "freesurfer-segreg"),
    Program(TK, "freesurfer-tkreg"),
]
#: What bbregister reads of a head.
FILES = [f"surf/{h}.{f}" for h in ("lh", "rh") for f in ("white", "thickness")]
FILES += [f"label/{h}.cortex.label" for h in ("lh", "rh")]
FILES += [f"mri/{f}.mgz" for f in ("orig", "brainmask", "aparc+aseg")]


@dataclass(frozen=True)
class Image:
    """An image to register: the head's recording, where the image comes from and what it is."""

    run: str
    file: Path
    what: str
    options: tuple[str, ...]
    window: float  # the brightest value shown, as a percentile of the brain's
    source: str
    whose: str = "fMRIPrep 25.2.6's"

    @property
    def subject(self) -> str:
        return subject_of(self.run)

    @property
    def head(self) -> str:
        return self.run.split("-classic")[0]


def prepared(name: str) -> Path:
    """An image of fMRIPrep's recorded runs."""
    return common.oracles() / "fmriprep-25.2.6" / name


def images() -> dict[str, Image]:
    raw = common.oracles() / "freesurfer-8.2.0/runs"
    fmri = ("--t2", "--6", "--init-coreg")
    return {
        "bold-ds000005": Image("ds000005-sub-01-classic", prepared("ds000005-sub-01-noreconall/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_desc-coreg_boldref.nii.gz"),
                               "the reference image of a functional series", fmri, 99.5, "made by fMRIPrep 25.2.6 of the head's BOLD series: 64 x 64 x 34 voxels of 3.1 x 3.1 x 4 mm"),
        "bold-ds005003": Image("ds005003-sub-RS001-classic", prepared("ds005003-sub-RS001-noreconall/out/sub-RS001/ses-1/func/sub-RS001_ses-1_task-rest_desc-coreg_boldref.nii.gz"),
                               "the reference image of a functional series", fmri, 99.5, "made by fMRIPrep 25.2.6 of the head's BOLD series"),
        "t2w-ds000256": Image("ds000256-sub-CTS203-classic-t2pial", raw / "ds000256-sub-CTS203-classic-t2pial/subjects/sub-CTS203/mri/orig/T2raw.mgz",
                              "a T2-weighted image", ("--t2", "--init-coreg", "--6", "--gm-proj-abs", "2", "--wm-proj-abs", "1"), 99.0, "the head's own, 224 x 256 x 256 voxels", "sMRIPrep's"),
    }  # fmt: skip


def matrix(path: Path) -> np.ndarray:
    """A register.dat's matrix: from the head's surface coordinates to the image's."""
    lines = path.read_text(encoding="utf-8").splitlines()
    return np.array([x.split() for x in lines[4:8]], dtype=np.float64)


def moved(xyz: np.ndarray, m: np.ndarray) -> np.ndarray:
    return (xyz.astype(np.float64) @ m[:3, :3].T + m[:3, 3]).astype("<f4")


def brain_in(shown: Path, brain: Path, way: np.ndarray, to: Path) -> Path:
    """The head's brain on the image's grid, by a registration: what the page shows of an image that holds more than the brain."""
    import nibabel as nib

    if not to.is_file():
        image, own = nib.load(str(shown)), nib.load(str(brain))
        back = np.linalg.inv(own.header.get_vox2ras_tkr()) @ np.linalg.inv(way) @ image.header.get_vox2ras_tkr()  # fmt: skip
        grid = np.indices(image.shape).reshape(3, -1)
        at = np.rint(back[:3, :3] @ grid + back[:3, 3:]).astype(int)
        inside = ((at >= 0) & (at < np.array(own.shape)[:, None])).all(0)
        out = np.zeros(grid.shape[1], dtype=np.uint8)
        out[inside] = np.asanyarray(own.dataobj)[tuple(at[:, inside])] > 0
        nib.save(nib.MGHImage(out.reshape(image.shape), image.affine), str(to))
    return to


def cost(path: Path) -> list[float]:
    """A cost file's numbers: the cost, the mean brightness inside and outside the border, their contrast in percent."""
    return [float(x) for x in path.read_text(encoding="utf-8").split()]


def run(ctx: core.Context, case: str, image: Image, options: tuple[str, ...] | None = None):
    ending = ".mgz" if image.file.suffix == ".mgz" else ".nii.gz"
    s = image.subject
    files = own(image.run, *FILES) | {f"image{ending}": image.file}
    argv = (BBR, "--s", s, "--mov", f"image{ending}", *(options or image.options), "--reg", "out.dat", "--lta", "out.lta", "--initcost", "start.cost",
            "--init-reg-out", "start.dat", "--init-surf-cost", "start", "--surf-cost", "end")  # fmt: skip
    outputs = {k: k for k in ("out.dat", "out.lta", "start.dat", "start.cost", *(f"{a}.{h}.mgh" for a in ("start", "end") for h in ("lh", "rh")))} | {"end.cost": "out.dat.mincost"}  # fmt: skip
    return clean.calls(ctx, TOOL, case, f"bbregister on {image.what} of {image.head}: FreeSurfer 8.2.0's script and LARMORX's clean room", Call(argv, files, outputs)), argv  # fmt: skip


def example(ctx: core.Context, ex_id: str, image: Image, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib

    entry, argv = run(ctx, ex_id, image)
    d, hemi = entry.dir, "lh"
    m = clean.mesh(image.run, hemi)
    sf = compact(ctx, m)
    ways = {s.label: matrix(d / s.label / "out.dat") for s in CALLED}
    start = matrix(d / "fs" / "start.dat")
    runs = {s.label: {"position": moved(m.white, ways[s.label]), "cost": values(d / s.label / f"end.{hemi}.mgh")} for s in CALLED}  # fmt: skip
    source = {
        "position": moved(m.white, start),
        "cost": values(d / "fs" / f"start.{hemi}.mgh"),
    }
    sf.paint("cost", "The cost", None, 2.0, "sequential", "", "what a vertex adds to the cost: 0 where the grey matter outside the border is brighter than the white matter inside, 2 where it is the other way round")  # fmt: skip
    m.fold(sf)
    # the image in the coordinates of its own grid, as the registration takes it
    own = nib.load(str(image.file))
    data = np.asanyarray(own.dataobj).astype("<f4").reshape(own.shape[:3])
    shown = d / "image.mgz"
    if not shown.is_file():
        nib.save(nib.MGHImage(data, own.affine), str(shown))
    brain = brain_in(shown, d / "in" / image.subject / "mri/brainmask.mgz", ways["fs"], d / "brain.mgz")  # fmt: skip
    top = float(np.percentile(data[clean.read(brain) > 0], image.window))
    cut = surface_cut.Cut(
        [surface_cut.Image("image", "The image", f"{image.what}, along its own axes, within 4 mm of the brain", shown, (0.0, top), brain=brain, beyond=4.0, steps=100)],
        [surface_cut.Line("in", "where the search began", "input"), surface_cut.Line("fs", "FreeSurfer", "original"), surface_cut.Line("clean-fix", "clean room", "clean-room")],
        fields=(60, 140), note="The surface between white and grey matter in the image's own space: where the first, coarse registration put it, and where both programs do in the end.",
    )  # fmt: skip
    outs = [
        cortex.Out("position", "surf/lh.white", "position", "The border's place", "mm", "its place in the image", "How far apart the two registrations put each vertex"),
        cortex.Out("cost", "end.lh.mgh", "value", "The cost", "", "its cost", "The two costs' difference, A − B"),
    ]  # fmt: skip
    cortex_label = np.loadtxt(d / "in" / image.subject / f"label/{hemi}.cortex.label", skiprows=2)
    inside = cortex_label[:, 0].astype(int)
    first, last = (float(x["cost"][inside].mean()) for x in (source, runs["fs"]))
    far = np.linalg.norm(runs["fs"]["position"] - source["position"], axis=1)
    table = common.table(
        f"{ex_id}-costs", f"The search in numbers, clean room against the original: FreeSurfer `{BBR}` 8.2.0", ["Where", "Cost", "White matter's brightness", "Grey matter's", "Contrast", "clean room, both modes, 1 and 4 threads"],
        [{"head": head, "cells": [*({"text": f"{v:.6g}"} for v in cost(d / "fs" / name)), {"text": "the same" if same else "other numbers"}], "verdict": "bit-identical" if same else "open"}
         for head, name in (("after the first search", "start.cost"), ("after the second", "end.cost")) for same in [all((d / s.label / name).read_bytes() == (d / "fs" / name).read_bytes() for s in CALLED)]],
        "The four numbers that both programs write into their files (`--initcost`, `<reg>.mincost`), both hemispheres together. The first search takes every hundredth vertex and does most of the way, the second every one.",
    )  # fmt: skip
    ex = cortex.example(
        ctx, ex_id=ex_id, program=BBR, tool=TOOL, entry=entry, sides=CALLED, head=image.head, hemi=hemi, faces=m.faces, sf=sf,
        source=("The start", "where mri_coreg put the border", source, "inflated"), outs=outs, runs=runs,
        effect=("the border's way", "What the search along the border changed: the start is the registration of the two whole images by `mri_coreg`."), shape="inflated", paint="cost",
        vertex=clean.facing(m, far * (np.abs(source["cost"] - 1) > 0.5)), times=clean.seconds(BBR, CALLED, entry.info()), title=title, summary=summary,
        shows=shows.format(first=f"{first:.2f}", last=f"{last:.2f}", mean=f"{far.mean():.1f}", most=f"{far.max():.1f}"), command=" ".join(argv),
        note=f"Δ is A − B over the {len(m.white):,} vertices of the left hemisphere, each put into the image by the matrix that the program wrote. The record's threshold: every file and line FreeSurfer's with `reproduce`.",
        caption="The left hemisphere, inflated, from its outer side.", facts=[{"label": "Image", "text": f"{image.what}, {image.source}"}], where={"label": "Call", "text": f"{image.whose}, run for this page with a few files more asked for (`--init-reg-out`, `--init-surf-cost`, `--surf-cost`)"}, tables=[table], cut=cut,
    )  # fmt: skip
    return ex, entry


#: Ways to begin the search, and what each is.
WAYS = {
    "coreg": (("--init-coreg",), "the two whole images registered by `mri_coreg` (fMRIPrep's way)"),
    "fsl": (("--init-fsl",), "the two whole images registered by FSL's FLIRT (`fslregister`)"),
    "robust": (("--init-rr",), "the two whole images registered by `mri_robust_register`"),
    "header": (("--init-header",), "the scanner's coordinates, as the two files' headers have them"),
}  # fmt: skip
#: A search has found the border when its cost ends within this part of the lowest of all.
FOUND = 0.01


def ways(ctx: core.Context, image: Image) -> tuple[dict, list]:
    """One image brought onto its head from every start: how far apart FreeSurfer's own results lie (those that found the border), and the
    clean room's from them."""
    white = clean.mesh(image.run, "lh").white
    entries, places, costs = [], {}, {}
    for k, (options, _) in WAYS.items():
        entry, _ = run(ctx, f"start-{k}", image, ("--t2", "--6", *options))
        entries.append(entry)
        places[k] = {s.label: moved(white, matrix(entry.dir / s.label / "out.dat")) for s in CALLED} | {"start": moved(white, matrix(entry.dir / "fs" / "start.dat"))}  # fmt: skip
        costs[k] = cost(entry.dir / "fs" / "end.cost")[0]
    apart = lambda a, b: float(np.linalg.norm(a.astype(np.float64) - b, axis=1).mean())  # noqa: E731
    found = [k for k in WAYS if costs[k] <= (1 + FOUND) * min(costs.values())]
    spread = max(apart(places[a]["fs"], places[b]["fs"]) for a in found for b in found)
    rows = []
    for (k, (options, what)), entry in zip(WAYS.items(), entries, strict=True):
        p = places[k]
        same = all((entry.dir / s.label / "out.dat").read_bytes() == (entry.dir / "fs" / "out.dat").read_bytes() for s in CALLED if s.mode == "reproduce")  # fmt: skip
        if not same:
            raise ValueError(f"{k}: reproduce differs")
        away = apart(p["clean-fix"], p["fs"])
        said = "the same matrix, both modes" if away == 0 else f"`reproduce`: the same matrix; `fix`: {away:.3f} mm away, begun with LARMORX's own FLIRT"  # fmt: skip
        verdict = "bit-identical" if away == 0 else "within-variability" if k in found and away <= spread else "divergence"  # fmt: skip
        ended = f"{costs[k]:.4f}" if k in found else f"{costs[k]:.4f}: another place"
        rows.append({"head": f"`{' '.join(options)}`", "sub": what, "cells": [{"text": f"{apart(p['start'], p['fs']):.2f} mm"}, {"text": ended}, {"text": "(this one)" if k == "coreg" else f"{apart(p['fs'], places['coreg']['fs']):.3f} mm"}, {"text": said}], "verdict": verdict})  # fmt: skip
    lost = len(WAYS) - len(found)
    note = f"{image.head}, {image.what}. Distances: the average over the left hemisphere's vertices, each put into the image by a run's matrix. "  # fmt: skip
    note += f"{len(found)} of the {len(WAYS)} starts lead FreeSurfer to the border; its own results from them lie {spread:.3f} mm apart, a hundredth of a voxel. "  # fmt: skip
    note += f"From the other {lost} the search stops somewhere else, at a cost near 1 (no step in brightness on average), in both programs. fMRIPrep begins with `mri_coreg`." if lost else ""  # fmt: skip
    return common.table("starts", f"The same image from {len(WAYS)} starts, clean room against the original: FreeSurfer `{BBR}` 8.2.0", ["How the search began", "The start's distance from the end", "The cost at the end", "This end from the first row's", "clean room, 1 and 4 threads"], rows, note), entries  # fmt: skip


def forms(ctx: core.Context, image: Image, entry) -> tuple[dict, list]:
    """A registration in the forms that other programs read: calls of ``tkregister2_cmdl``, of which ``bbregister`` makes the first at its end."""
    from larmorx_validation.evidence.freesurfer_transforms import transform_table

    s = image.subject
    files = own(image.run, "mri/orig.mgz") | {"image.nii.gz": image.file, "out.dat": entry.dir / "fs/out.dat"}  # fmt: skip
    parts, entries = [], []
    for name, option, out in (("`--ltaout`: a transform of FreeSurfer's, voxels to voxels, both grids in the file", "--ltaout", "out.lta"), ("`--xfmout`: a transform file of the MNI's programs, in scanner coordinates", "--xfmout", "out.xfm")):  # fmt: skip
        argv = (TK, "--s", s, "--mov", "image.nii.gz", "--reg", "out.dat", "--noedit", option, out)
        e = clean.calls(ctx, TOOL, f"form{out[3:].replace('.', '-')}", f"{TK} {option} on {image.head}'s registration: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {out: out}))  # fmt: skip
        entries.append(e)
        parts.append((name, e, CALLED, out))
    note = f"The registration that the first example ends with ({image.head}), read by `{TK} --s {s} --mov <image> --reg out.dat --noedit` and written anew. Compared: every line of the files but the ones that name who wrote them, when and from which file."  # fmt: skip
    return transform_table("forms", f"One registration in two other forms, clean room against the original: FreeSurfer `{TK}` 8.2.0", parts, note), entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    every = images()
    made = [
        example(ctx, "bold-ds000005", every["bold-ds000005"], title="A functional image and its head",
                summary="A functional image shows folds only faintly, but across the border between white and grey matter its brightness steps up everywhere. The script begins with a coarse registration of the two whole images, then moves the border, known from the anatomy, until that step is as sharp as it gets.",
                shows="The mean cost of the cortex's vertices falls from {first} to {last}; the border moves by {mean} mm on average, {most} mm at most. FreeSurfer and the clean room end at the same place, to the last digit."),
        example(ctx, "t2w-ds000256", every["t2w-ds000256"], title="A T2-weighted image and its head",
                summary="sMRIPrep brings a T2-weighted image onto the head in the same way, so that the outer border of the cortex can be found with it. The brightness is read 1 mm inside and 2 mm outside the border.",
                shows="The mean cost of the cortex's vertices falls from {first} to {last}; the border moves by {mean} mm on average, {most} mm at most, to the same place in both programs."),
    ]  # fmt: skip
    shown = {BBR: {"whole-sub-01.coreg": "bold-ds000005", "whole-sub-CTS203.t2w": "t2w-ds000256"}}
    return document(ctx, TOOL, "bbregister, mri_segreg and tkregister2_cmdl", PROGRAMS, made, [ways(ctx, every["bold-ds000005"]), forms(ctx, every["bold-ds000005"], made[0][1])], shown)  # fmt: skip
