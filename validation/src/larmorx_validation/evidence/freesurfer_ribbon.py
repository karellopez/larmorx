# SPDX-License-Identifier: Apache-2.0
"""The cortex and its regions as volumes: FreeSurfer 8.2.0's mris_volmask (the ribbon) and mri_surf2volseg (the labels completed by
the surfaces and the regions of the cortex) beside their clean rooms, on recon-all's own calls."""

from __future__ import annotations

import numpy as np

from larmorx_validation.evidence import core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence.freesurfer_clean_room import SIDES, Layer, Program

TOOL = "freesurfer-ribbon"
VOLMASK, SEG = "mris_volmask", "mri_surf2volseg"
PROGRAMS = [Program(VOLMASK, "freesurfer-volmask"), Program(SEG, "freesurfer-surf2volseg")]
BASE = Layer("brain", "brain.mgz", "an input: brain.mgz", "the brain, white matter at 110")
CORTEX = {"2": [233, 224, 200, "left white matter"], "3": [204, 82, 74, "left cortex"], "41": [150, 178, 214, "right white matter"], "42": [66, 104, 186, "right cortex"]}  # fmt: skip


def ribbon(
    ctx: core.Context,
    ex_id: str,
    run: str,
    *,
    title: str,
    summary: str,
    shows: str,
    view: str,
    caption: str,
) -> tuple[dict, object]:
    head = run.split("-classic")[0]
    files = ("ribbon.mgz", "lh.ribbon.mgz", "rh.ribbon.mgz")
    entry = clean.step(ctx, TOOL, f"ribbon-{run}", run, VOLMASK, SIDES, {"brain.mgz": "mri/brain.mgz", "aseg.presurf.mgz": "mri/aseg.presurf.mgz"}, {f: f"mri/{f}" for f in files})  # fmt: skip
    own = clean.read(entry.dir / "fs" / "ribbon.mgz")
    for s in SIDES:  # each hemisphere's own ribbon beside the page's volume
        for f in files[1:]:
            if not np.array_equal(
                clean.read(entry.dir / s.label / f), clean.read(entry.dir / "fs" / f)
            ):
                raise ValueError(f"{run}: {s.label}'s {f} differs")
    n = {k: int(np.count_nonzero(own == k)) for k in (2, 3, 41, 42)}
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=VOLMASK, entry=entry, sides=SIDES, head=head, base=BASE, layers=[], out="ribbon.mgz", title=title, summary=summary, shows=shows,
        command="mris_volmask --aseg_name aseg.presurf --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 --save_ribbon --parallel <subject>",
        view=view, plane="coronal", caption=caption, unit="", colors=CORTEX, at=lambda a: clean.most(np.isin(a["fs"], (3, 42)), "coronal", 0.55),
        facts=[{"label": "The ribbon", "text": f"cortex {n[3]:,} voxels on the left and {n[42]:,} on the right; white matter {n[2]:,} and {n[41]:,}; the two hemispheres' own volumes (`lh.ribbon.mgz`, `rh.ribbon.mgz`) are FreeSurfer's too"}],
    )  # fmt: skip
    return ex, entry


def regions(ctx: core.Context, ex_id: str, run: str, which: int, out: str, before: str, *, title: str, summary: str, shows: str, view: str, plane: str, caption: str, command: str,
            sides: list, at) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    entry = clean.step(ctx, TOOL, f"{ex_id}-{run}", run, f"{SEG}:{which}", sides, {"brain.mgz": "mri/brain.mgz", before: f"mri/{before}"}, {out: f"mri/{out}"})  # fmt: skip
    own, was = clean.read(entry.dir / "fs" / out), clean.read(entry.dir / "in" / before)
    changed = int(np.count_nonzero(own != was))
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=SEG, entry=entry, sides=sides, head=head, base=BASE,
        layers=[Layer("before", before, f"the input: {before}", "the labels before the call", labels=True)], out=out, title=title, summary=summary, shows=shows.format(changed=f"{changed:,}"),
        command=command, view=view, plane=plane, caption=caption, unit="", first="before", at=at,
        facts=[{"label": "What it changed", "text": f"{changed:,} of {own.size:,} voxels got another label; the volume holds {len(np.unique(own)) - 1} labels, {len(np.unique(was)) - 1} before"}],
    )  # fmt: skip
    return ex, entry


HEMIS = "--lh-annot lh.aparc.annot 1000 --lh-cortex-mask lh.cortex.label --lh-white lh.white --lh-pial lh.pial --rh-annot rh.aparc.annot 2000 --rh-cortex-mask rh.cortex.label --rh-white rh.white --rh-pial rh.pial"


def export(ctx: core.Context) -> dict:
    made = [
        ribbon(ctx, "ribbon-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: the cortex between two surfaces", view="volume",
               caption="the crosshair in the cortex.",
               summary="The program gives each voxel a side: inside the white surface, between the white and the pial surface, or outside. The voxels between the two are the cortex, the ribbon that gives the file its name.",
               shows="Every voxel of the clean room's ribbon is FreeSurfer's, by default and with `reproduce`, on one thread and on four."),
        ribbon(ctx, "ribbon-ds005003", "ds005003-sub-RS001-classic", title="A brain with a glioma", view="slices",
               caption="the crosshair in the cortex.",
               summary="The same call on a head whose left frontal lobe holds a tumour of about 70 ml: the surfaces take unusual ways there, and the ribbon follows them.",
               shows="Every voxel is FreeSurfer's here too."),
        regions(ctx, "aparc-ds000005", "ds000005-sub-01-classic", 2, "aparc+aseg.mgz", "aseg.mgz", view="volume", plane="coronal", sides=SIDES,
                title="The regions of the cortex in the volume: aparc+aseg.mgz", caption="the crosshair in the cortex, whose one label becomes a region's.",
                summary="Before the call the cortex has one label on each side. The regions are known on the surface, vertex by vertex. Each voxel of the cortex gets the region of the vertex it belongs to. fMRIPrep takes this volume over into its results.",
                shows="{changed} voxels get another label, all of them the ones FreeSurfer gives.", command=f"{SEG} --o aparc+aseg.mgz --label-cortex --i aseg.mgz --threads 4 {HEMIS}",
                at=lambda a: clean.most((a["fs"] != a["before"]) & (a["fs"] > 1000), "coronal", 0.55)),
        regions(ctx, "wmparc-ds005003", "ds005003-sub-RS001-classic", 5, "wmparc.mgz", "aparc+aseg.mgz", view="slices", plane="axial", sides=SIDES,
                title="The white matter below each region, in the brain with a glioma: wmparc.mgz", caption="the crosshair in white matter that takes the name of the nearest region.",
                summary="The last of recon-all's calls: white matter within 5 mm of the cortex takes the name of the region it lies below.",
                shows="{changed} voxels get another label, all of them the ones FreeSurfer gives.",
                command=f"{SEG} --o wmparc.mgz --label-wm --i aparc+aseg.mgz --threads 4 --lh-annot lh.aparc.annot 3000 --lh-cortex-mask lh.cortex.label --lh-white lh.white --lh-pial lh.pial --rh-annot rh.aparc.annot 4000 --rh-cortex-mask rh.cortex.label --rh-white rh.white --rh-pial rh.pial",
                at=lambda a: clean.most((a["fs"] != a["before"]) & (a["fs"] > 3000), "axial", 0.6)),
    ]  # fmt: skip
    shown = {
        VOLMASK: {"calls-ds000005-sub-01-classic": "ribbon-ds000005", "calls-ds005003-sub-RS001-classic": "ribbon-ds005003"},
        SEG: {"recorded-ds000005-sub-01-classic": "aparc-ds000005", "recorded-ds005003-sub-RS001-classic": "wmparc-ds005003"},
    }  # fmt: skip
    return clean.document(ctx, TOOL, "mris_volmask and mri_surf2volseg", PROGRAMS, examples=[e for e, _ in made], entries=[c for _, c in made], tables=[], shown=shown)  # fmt: skip
