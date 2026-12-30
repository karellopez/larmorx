# SPDX-License-Identifier: Apache-2.0
"""Values between an image and the cortex, and from one cortex to another: FreeSurfer 8.2.0's mri_vol2surf, mri_surf2surf and mri_label2vol
beside their clean rooms, on a functional series as fMRIPrep samples it and on recorded heads."""

from __future__ import annotations

import hashlib
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, surface_cut
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Program
from larmorx_validation.evidence.freesurfer_cortex_page import compact, document, own, values

TOOL = "freesurfer-image-surface"
V2S, S2S, L2V = "mri_vol2surf", "mri_surf2surf", "mri_label2vol"
PROGRAMS = [
    Program(V2S, "freesurfer-vol2surf"),
    Program(S2S, "freesurfer-surf2surf"),
    Program(L2V, "freesurfer-label2vol"),
]
RUN, HEAD, SUBJECT = "ds000005-sub-01-classic", "ds000005-sub-01", "sub-01"
OTHER = "ds002422-sub-02-classic"
CALLED_HERE = {"label": "Call", "text": "made for this page, on files of recorded recon-all runs"}
#: fMRIPrep's functional images in the head's own space.
SPACE_T1W = "fmriprep-25.2.6-yardstick/ds000005-sub-01-surfaces/out/sub-01/func/sub-01_task-mixedgamblestask_run-01_space-T1w_{}.nii.gz"


def prepared(what: str) -> Path:
    return common.oracles() / SPACE_T1W.format(what)


def on_the_head(image: Path, head: Path, to: Path) -> Path:
    """An image's first volume on the head's own grid of 1 mm, every voxel as it is."""
    import nibabel as nib

    if not to.is_file():
        a, b = nib.load(str(image)), nib.load(str(head))
        v = np.asarray(a.dataobj[..., 0] if a.ndim == 4 else a.dataobj, dtype=np.float32)
        way = np.linalg.inv(a.affine) @ b.affine
        at = np.rint(way[:3, :3] @ np.indices(b.shape).reshape(3, -1) + way[:3, 3:]).astype(int)
        inside = ((at >= 0) & (at < np.array(v.shape)[:, None])).all(0)
        out = np.zeros(at.shape[1], dtype=np.float32)
        out[inside] = v[tuple(at[:, inside])]
        nib.save(nib.MGHImage(out.reshape(b.shape), b.affine), str(to))
    return to


# ------------------------------------------------------------------------------- a series on the cortex


def reduced(entry, out: str) -> dict[str, dict]:
    """What this page needs of each program's sampled series (300 MB each, which are not kept): its first volume, each vertex's standard
    deviation over the volumes, its size and the SHA-256 of all its numbers."""
    made = {}
    for s in CALLED:
        folder = entry.dir / s.label
        kept = folder / "series.npz"
        if not kept.is_file():
            v = np.asarray(clean.read(folder / out))
            v = v.reshape(-1, v.shape[-1]).astype(">f4")
            np.savez(kept, first=v[:, 0].astype("<f4"), sd=v.astype("<f8").std(1).astype("<f4"), shape=np.array(v.shape), digest=hashlib.sha256(v.tobytes()).hexdigest())  # fmt: skip
            (folder / out).unlink()
        with np.load(kept) as z:
            made[s.label] = {k: z[k] for k in z.files}
    return made


def series(ctx: core.Context) -> tuple[dict, object]:
    hemi, out = "lh", "lh.series.mgh"
    argv = (V2S, "--mov", "series.nii.gz", "--regheader", SUBJECT, "--hemi", hemi, "--interp", "trilinear", "--projfrac-avg", "0", "1", "0.2", "--o", out)  # fmt: skip
    files = {"series.nii.gz": prepared("desc-preproc_bold")} | own(RUN, "mri/orig.mgz", "surf/lh.white", "surf/lh.thickness")  # fmt: skip
    entry = clean.calls(ctx, TOOL, "series-ds000005", f"{V2S} on a functional series of {HEAD}: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {out: out}))  # fmt: skip
    kept = reduced(entry, out)
    n, volumes = (int(x) for x in kept["fs"]["shape"])
    if len({str(k["digest"]) for k in kept.values()}) != 1:
        raise ValueError("the sampled series differ")
    m = clean.mesh(RUN, hemi)
    sf = compact(ctx, m)
    pial, _ = fs.surface(page.finished(RUN, f"surf/{hemi}.pial"))
    sf.shape("pial", "Pial", pial)
    runs = {k: {"first": v["first"], "sd": v["sd"]} for k, v in kept.items()}
    first = runs["fs"]["first"]
    middle = np.float32(np.median(first))
    for r in runs.values():
        r["about"] = 100 * (r["first"] / middle - 1)
    sf.paint("about", "The first volume, about its middle", None, 40.0, "diverging", "%", f"the brightness each program wrote for the first volume, as a difference from the hemisphere's middle value ({middle:.0f}): brighter orange, darker blue", instead="folds")  # fmt: skip
    sf.paint("first", "Its brightness", None, float(np.percentile(first, 99)), "sequential", "", "the brightness each program wrote for the first volume", instead="folds")  # fmt: skip
    sf.paint("sd", "Change over time", None, float(np.percentile(runs["fs"]["sd"], 97)), "sequential", "", f"the standard deviation of a vertex over the {volumes} volumes, computed here from each program's file", instead="folds")  # fmt: skip
    m.fold(sf)
    outs = [
        cortex.Out("first", out, "value", "The first volume", "", "its brightness in the first volume", "The two values' difference, A − B"),
        cortex.Out("sd", out, "value", "Change over time", "", "its standard deviation over the volumes", "The two values' difference, A − B"),
    ]  # fmt: skip
    shown = on_the_head(prepared("desc-preproc_bold"), page.finished(RUN, "mri/orig.mgz"), entry.dir / "first.mgz")  # fmt: skip
    data = clean.read(shown)
    cut = surface_cut.Cut(
        [surface_cut.Image("image", "The first volume", "each voxel as it is, 3.1 x 3.1 x 4 mm, in the head's space", shown, (0.0, float(np.percentile(data[data > 0], 99))), brain=page.finished(RUN, "mri/brainmask.mgz"), steps=127)],
        [surface_cut.Line("shapes:white", "the white surface", "input"), surface_cut.Line("shapes:pial", "the pial surface", "other")],
        follow="shapes:white", fields=(40, 90), note="The program reads the image at six points between the two surfaces, along each vertex's normal, and takes their mean.",
    )  # fmt: skip
    ex = cortex.example(
        ctx, ex_id="series-ds000005", program=V2S, tool=TOOL, entry=entry, sides=CALLED, head=HEAD, hemi=hemi, faces=m.faces, sf=sf, source=("The hemisphere", "its folds, inflated", {}, "inflated"),
        outs=outs, runs=runs, effect=None, shape="inflated", paint="about", vertex=clean.facing(m, runs["fs"]["sd"]), times=clean.seconds(V2S, CALLED, entry.info()), title="A functional series read on the cortex",
        summary="fMRIPrep asks for this call for every functional series and hemisphere when surfaces are wanted. The image is coarse, the cortex about 2.5 mm thick and folded: each vertex takes the mean of six points between the inner and the outer surface.",
        shows=f"The clean room writes the same number for every vertex and every volume: {n * volumes:,} numbers, none differs.", command=" ".join(argv),
        note=f"Δ is A − B over the {n:,} vertices, for the volume shown and the standard deviation; the whole file of {volumes} volumes ({n * volumes:,} numbers) is compared by its bytes. The record's threshold: every byte FreeSurfer's.",
        caption="The left hemisphere, inflated, from its outer side.", facts=[{"label": "Image", "text": f"fMRIPrep 25.2.6's series in the head's space, {volumes} volumes of 48 x 53 x 37 voxels"}],
        where={"label": "Call", "text": "fMRIPrep's for a functional series on the person's own surfaces (`--regheader` in place of its registration file), run for this page"}, cut=cut,
    )  # fmt: skip
    return ex, entry


# ------------------------------------------------------------------------------- from cortex to cortex


def smoothed(ctx: core.Context) -> tuple[dict, object]:
    hemi, out = "lh", "lh.thickness.fwhm10.mgh"
    argv = (S2S, "--s", SUBJECT, "--hemi", hemi, "--sval", f"{SUBJECT}/surf/lh.thickness", "--sfmt", "curv", "--fwhm", "10", "--cortex", "--tval", out)  # fmt: skip
    files = own(RUN, "surf/lh.thickness", "surf/lh.white", "surf/lh.sphere.reg", "label/lh.cortex.label")  # fmt: skip
    entry = clean.calls(ctx, TOOL, "thickness-ds000005", f"{S2S} on {HEAD}'s thickness: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {out: out}))  # fmt: skip
    m = clean.mesh(RUN, hemi)
    sf = compact(ctx, m)
    raw = fs.curvature(page.finished(RUN, "surf/lh.thickness"))
    runs = {s.label: {"value": values(entry.dir / s.label / out)} for s in CALLED}
    for r in runs.values():
        r["about"] = r["value"] - np.float32(2.5)
    sf.paint("about", "About 2.5 mm", None, 1.5, "diverging", "mm", "the thickness less 2.5 mm: thicker cortex orange, thinner blue; the input's as recon-all measured it, the others smoothed", instead="folds")  # fmt: skip
    sf.paint("value", "Thickness", None, 5.0, "sequential", "mm", "the input's as recon-all measured it, the others smoothed", instead="folds")  # fmt: skip
    m.fold(sf)
    outs = [cortex.Out("value", out, "value", "Thickness", "mm", "its thickness", "The two values' difference, A − B")]  # fmt: skip
    ex = cortex.example(
        ctx, ex_id="thickness-ds000005", program=S2S, tool=TOOL, entry=entry, sides=CALLED, head=HEAD, hemi=hemi, faces=m.faces, sf=sf, source=("The input", "surf/lh.thickness", {"value": raw, "about": raw - np.float32(2.5)}, "inflated"),
        outs=outs, runs=runs, effect=("smoothing", "What the smoothing changed: the smoothed thickness less the thickness as measured."), shape="inflated", paint="about", vertex=clean.facing(m, np.abs(runs["fs"]["value"] - raw)),
        times=clean.seconds(S2S, CALLED, entry.info()), title="Thickness smoothed along the cortex",
        summary="Before heads are compared, the thickness is smoothed along the surface, never across a fold: recon-all's `-qcache` does it to six widths for each measure. Here to a width of 10 mm, within the cortex.",
        shows="Every vertex gets FreeSurfer's number.", command=" ".join(argv), note=f"Δ is A − B in mm over the {len(m.white):,} vertices. The record's threshold: every byte FreeSurfer's.",
        caption="The left hemisphere, inflated, from its outer side.", facts=[], where=CALLED_HERE,
    )  # fmt: skip
    return ex, entry


def carried(ctx: core.Context) -> tuple[dict, object]:
    hemi, out = "lh", "lh.sulc.on-sub-02.mgh"
    argv = (S2S, "--srcsubject", SUBJECT, "--trgsubject", "sub-02", "--hemi", hemi, "--sval", f"{SUBJECT}/surf/lh.sulc", "--sfmt", "curv", "--tval", out)  # fmt: skip
    files = own(RUN, "surf/lh.sulc", "surf/lh.sphere.reg", "surf/lh.white") | own(OTHER, "surf/lh.sphere.reg", "surf/lh.white")  # fmt: skip
    entry = clean.calls(ctx, TOOL, "sulc-to-ds002422", f"{S2S} from {HEAD} to {OTHER.removesuffix('-classic')}: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {out: out}))  # fmt: skip
    m = clean.mesh(OTHER, hemi)
    sf = compact(ctx, m)
    raw = fs.curvature(page.finished(OTHER, "surf/lh.sulc"))
    runs = {s.label: {"value": values(entry.dir / s.label / out)} for s in CALLED}
    sf.paint("value", "Depth of the folds", None, float(np.percentile(np.abs(raw), 97)), "folds", "mm", "how deep a vertex lies: the target head's own (the first panel) and the other head's, carried over", instead="folds")  # fmt: skip
    m.fold(sf)
    outs = [cortex.Out("value", out, "value", "Depth of the folds", "mm", "its depth", "The two values' difference, A − B")]  # fmt: skip
    near = float(np.corrcoef(raw, runs["fs"]["value"])[0, 1])
    ex = cortex.example(
        ctx, ex_id="sulc-to-ds002422", program=S2S, tool=TOOL, entry=entry, sides=CALLED, head=OTHER.removesuffix("-classic"), hemi=hemi, faces=m.faces, sf=sf, source=("The target's own folds", "sub-02's surf/lh.sulc", {"value": raw}, "inflated"),
        outs=outs, runs=runs, effect=None, shape="inflated", paint="value", vertex=clean.facing(m, raw), times=clean.seconds(S2S, CALLED, entry.info()), title="One head's folds on another head's cortex",
        summary="Both heads' surfaces were aligned as spheres, by their folds. Each vertex of the second head takes the value of the nearest one of the first, and a vertex of the first that nobody chose gives its value to its nearest as well.",
        shows=f"The first head's folds land in the second's (correlation {near:.2f}), at every vertex with FreeSurfer's number.", command=" ".join(argv), note=f"Δ is A − B in mm over the {len(m.white):,} vertices of sub-02's hemisphere. The record's threshold: every byte FreeSurfer's.",
        caption="The left hemisphere of the second head, inflated, from its outer side.", facts=[{"label": "The other head", "text": "OpenNeuro ds000005, sub-01 (PDDL-1.0)"}], where=CALLED_HERE,
    )  # fmt: skip
    return ex, entry


# ------------------------------------------------------------------------------- regions as voxels


def regions(ctx: core.Context) -> tuple[dict, object]:
    import nibabel.freesurfer as nfs

    argv = (L2V, "--annot", f"{SUBJECT}/label/lh.aparc.annot", "--temp", "image.mgz", "--regheader", f"{SUBJECT}/mri/orig.mgz", "--subject", SUBJECT, "--hemi", "lh", "--proj", "frac", "0", "1", "0.1", "--fillthresh", "0.3", "--o", "regions.mgz")  # fmt: skip
    files = {"image.nii.gz": prepared("boldref")} | own(RUN, "mri/orig.mgz", "surf/lh.white", "surf/lh.thickness", "label/lh.aparc.annot")  # fmt: skip

    def as_mgz(where: Path) -> None:
        import nibabel as nib

        # (the program takes the image's grid alone; its values are scaled to what the page's labels are drawn over)
        a = nib.load(str(where / "image.nii.gz"))
        v = np.asanyarray(a.dataobj).astype(np.float32)
        v = np.clip(np.rint(v / np.percentile(v[v > v.mean()], 99) * 150), 0, 255)
        nib.save(nib.MGHImage(v.astype(np.uint8), a.affine), str(where / "image.mgz"))

    entry = clean.calls(ctx, TOOL, "regions-ds000005", f"{L2V} on {HEAD}'s regions and a functional image: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {"regions.mgz": "regions.mgz"}, prepare=as_mgz))  # fmt: skip
    if not (entry.dir / "in/image.mgz").is_file():
        as_mgz(entry.dir / "in")
    _, table, names = nfs.read_annot(str(entry.dir / "in" / SUBJECT / "label/lh.aparc.annot"))
    colors = {str(k): [int(c) for c in table[k][:3]] + [names[k].decode()] for k in range(1, len(names))}  # fmt: skip
    base = clean.Layer("image", "image.mgz", "The functional image", "fMRIPrep 25.2.6's reference image in the head's space, its brightness scaled to 150")  # fmt: skip
    ex = clean.volumes(
        ctx, ex_id="regions-ds000005", tool=TOOL, program=L2V, entry=entry, sides=CALLED, head=HEAD, base=base, layers=[], out="regions.mgz", title="The cortex's regions on a functional image",
        summary="To average a functional image over a region, its voxels are needed. The program goes from the white surface outwards in steps of a tenth of the thickness, counts for each voxel how often each region met it, and keeps a voxel that a region fills to 30 % and more.",
        shows="Every voxel gets the region that FreeSurfer gives it.", command=" ".join(argv), view="volume", plane="coronal", caption="Regions of the left hemisphere in FreeSurfer's colours.", facts=[], unit="", colors=colors, where=CALLED_HERE,
        at=lambda shown: clean.most(shown["fs"] > 0, "coronal"),
    )  # fmt: skip
    return ex, entry


# ------------------------------------------------------------------------------- what is corrected


def corrections(ctx: core.Context) -> tuple[dict, list]:
    """Two ways to read between the voxels that go wrong in FreeSurfer, on the first three volumes of the series."""

    def three(where: Path) -> None:
        import nibabel as nib

        a = nib.load(str(where / "series.nii.gz"))
        nib.save(nib.MGHImage(np.asarray(a.dataobj[..., :3], dtype=np.float32), a.affine), str(where / "three.mgz"))  # fmt: skip
        (where / "series.nii.gz").unlink()
        (where / "series.nii.gz").write_bytes(b"")

    files = {"series.nii.gz": prepared("desc-preproc_bold")} | own(RUN, "mri/orig.mgz", "surf/lh.white", "surf/lh.thickness")  # fmt: skip
    rows, entries = [], []
    for how, defect, what in (("trilinear", "", ""), ("sinc", "FS-1978", "every volume gets the first one's values"), ("cubic", "FS-1979", "every vertex gets 0")):  # fmt: skip
        argv = (V2S, "--mov", "three.mgz", "--regheader", SUBJECT, "--hemi", "lh", "--interp", how, "--projfrac", "0.5", "--o", "out.mgh")  # fmt: skip
        e = clean.calls(ctx, TOOL, f"three-{how}", f"{V2S} --interp {how} on three volumes of {HEAD}: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, {"out.mgh": "out.mgh"}, prepare=three))  # fmt: skip
        entries.append(e)
        v = {s.label: clean.read(e.dir / s.label / "out.mgh").reshape(-1, 3) for s in CALLED}
        if any(not np.array_equal(v[s.label], v["fs"]) for s in CALLED if s.mode == "reproduce"):
            raise ValueError(f"{how}: reproduce differs")
        say = lambda x: " · ".join(f"{t:.2f}" for t in x.astype(np.float64).mean(0))  # noqa: E731
        same = np.array_equal(v["clean-fix"], v["fs"])
        if same == bool(defect):
            raise ValueError(f"{how}: not what the page says")
        rows.append({"head": f"`--interp {how}`", "sub": f"{defect}: {what}" if defect else "as fMRIPrep asks for it", "cells": [{"text": say(v["fs"])}, {"text": say(v["clean"])}, {"text": say(v["clean-fix"])}], "verdict": "bit-identical" if same else "d13"})  # fmt: skip
    return common.table("interpolation", f"The mean of three volumes on the cortex, by how the image is read: clean room against the original: FreeSurfer `{V2S}` 8.2.0", ["How it is read", "FreeSurfer", "clean room, `reproduce`", "clean room, `fix` (the default)", "Verdict"], [{**r, "cells": [*r["cells"], {"text": ""}]} for r in rows],
                        f"{HEAD}, the left hemisphere, the first three volumes of the series above, at half the cortex's depth. Each cell: the mean over the vertices of the first, second and third volume."), entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    made = [series(ctx), smoothed(ctx), carried(ctx), regions(ctx)]
    shown = {V2S: {"calls-series": "series-ds000005"}}
    return document(ctx, TOOL, "mri_vol2surf, mri_surf2surf and mri_label2vol", PROGRAMS, made, [corrections(ctx)], shown)  # fmt: skip
