# SPDX-License-Identifier: Apache-2.0
"""A volume registered to a subject's anatomy by FSL's FLIRT: FreeSurfer 8.2.0's script fslregister beside its clean room, on
fMRIPrep's reference of a BOLD series.

With ``reproduce`` the clean room starts FreeSurfer's own copy of FLIRT, as the script does; by default it runs larmorx's FLIRT, a clean
room too, which ends in a slightly different place. The yardstick is FreeSurfer's script on the same image with the last bits of one
in a hundred of its values changed."""

from __future__ import annotations

import os
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import example as exm
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_scripts as scripts
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Program
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL, SCRIPT = "freesurfer-fslregister", "fslregister"
PROGRAMS = [Program(SCRIPT, "freesurfer-fslregister-clean-room", replica="freesurfer-fslregister")]
RUN, HEAD = "ds000005-sub-01-classic", "ds000005-sub-01"
OUT, MATRIX = "bold.dat", "bold.mat"
CHANGED = 3  # how many times the image's last bits are changed


def nudged(source: Path, seed: int):
    """The image with one in a hundred of its values moved to the next number up or down."""

    def prepare(where: Path) -> None:
        import nibabel as nib

        img = nib.load(str(source))
        a = np.array(img.dataobj, dtype="<f4", order="C")
        rng = np.random.default_rng(seed)
        flat = a.reshape(-1)
        at = rng.choice(flat.size, flat.size // 100, replace=False)
        flat[at] = np.nextafter(flat[at], np.where(rng.random(at.size) < 0.5, -np.inf, np.inf).astype("<f4"))  # fmt: skip
        nib.save(nib.Nifti1Image(a, img.affine, img.header), str(where / "bold.nii.gz"))

    return prepare


def call(parameters: int, seed: int = 0) -> Call:
    from larmorx_validation.parity.freesurfer_fslregister import reference

    files = {"sub-01/mri/brainmask.mgz": page.finished(RUN, "mri/brainmask.mgz"), "bold.nii.gz": reference()}  # fmt: skip
    argv = (SCRIPT, "--s", "sub-01", "--mov", "bold.nii.gz", "--reg", OUT, "--dof", str(parameters), "--fslmat", MATRIX)  # fmt: skip
    return Call(argv, files, {OUT: OUT, MATRIX: MATRIX}, prepare=nudged(files["bold.nii.gz"], seed) if seed else None)  # fmt: skip


def costs(ctx: core.Context, entry, parameters: int) -> dict[str, float]:
    """How well each registration fits by FLIRT's own measure, the correlation ratio's cost (0 the best, 1 the worst), worked out for both by FreeSurfer's
    copy of FLIRT and a schedule of FSL's that only measures."""

    def go(e: fcache.Entry) -> None:
        import nibabel as nib

        for name, file in (("head", "sub-01/mri/brainmask.mgz"), ("bold", "bold.nii.gz")):
            img = nib.load(str(entry.dir / "in" / file))
            nib.save(nib.Nifti1Image(np.asarray(img.dataobj, dtype="<f4"), img.affine), str(e.dir / f"{name}.nii"))  # fmt: skip
        home = clean.installation()
        env = {"PATH": f"{home}/bin:/usr/bin:/bin", "FSLOUTPUTTYPE": "NIFTI"}
        for side in ("fs", "clean-fix"):
            shutil.copyfile(entry.dir / side / MATRIX, e.dir / f"{side}.mat")
            e.input(f"{side}.mat", e.dir / f"{side}.mat")
            r = e.run(side, ["flirt.fsl", "-ref", "head.nii", "-in", "bold.nii", "-schedule", str(Path.home() / "fsl/etc/flirtsch/measurecost1.sch"), "-init", f"{side}.mat"], env=env, unset=list(os.environ), cwd=e.dir)  # fmt: skip
            r.argv = ["<FSL>/etc/flirtsch/measurecost1.sch" if a.endswith("measurecost1.sch") else a for a in r.argv]  # fmt: skip
            r.env = {}
        for name in ("head", "bold"):
            (e.dir / f"{name}.nii").unlink()
        e.finish(versions={"original": "FreeSurfer 8.2.0's copy of FSL's FLIRT"})

    e = fcache.entry(ctx.figures_context(), TOOL, f"costs-{parameters}", f"FLIRT's own cost of the registrations with {parameters} parameters", go)  # fmt: skip
    said = {k: (e.dir / f"{k}.log").read_text(encoding="utf-8") for k in ("fs", "clean-fix")}
    return {k: float(v.split("--- stdout\n", 1)[1].split()[0]) for k, v in said.items()}


def tkr(img) -> np.ndarray:
    """A voxel's place as FreeSurfer's registrations count it: from the middle of the volume, in mm."""
    x, y, z = (float(v) for v in img.header.get_zooms()[:3])
    a, b, c = (n / 2 for n in img.shape[:3])
    return np.array([[-x, 0, 0, x * a], [0, 0, z, -z * c], [0, -y, 0, y * b], [0, 0, 0, 1.0]])


def laid(img, target, registration: np.ndarray) -> np.ndarray:
    """The image on the head's grid by a registration, between voxels in a straight line; 0 outside it."""
    from scipy import ndimage

    to = np.linalg.inv(tkr(img)) @ registration @ tkr(target)
    return ndimage.affine_transform(np.asarray(img.dataobj, dtype=np.float32), to[:3, :3], to[:3, 3], output_shape=target.shape[:3], order=1).astype("<f4")  # fmt: skip


def export(ctx: core.Context) -> dict:
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.parity.freesurfer_fslregister import apart, registration

    entries, rows, made = [], [], {}
    for parameters in (6, 12):
        entry = clean.calls(ctx, TOOL, f"bold-{parameters}", f"{SCRIPT} with {parameters} parameters on fMRIPrep's reference of {HEAD}'s BOLD series: FreeSurfer 8.2.0's script and LARMORX's clean room", call(parameters))  # fmt: skip
        own = (entry.dir / "fs" / OUT).read_bytes()
        others = []
        for k in range(1, CHANGED + 1):
            e = clean.calls(ctx, TOOL, f"bold-{parameters}-changed-{k}", f"the same on the image with its last bits changed ({k})", call(parameters, k), [Side("fs", "original", 1)])  # fmt: skip
            others.append(apart(own, (e.dir / "fs" / OUT).read_bytes()))
            entries.append(e)
        entries.append(entry)
        cost = costs(ctx, entry, parameters)
        made[parameters] = (entry, others, cost)
        for s in CALLED[1:]:
            text = (entry.dir / s.label / OUT).read_bytes()
            mean, most = apart(own, text) if text != own else (0.0, 0.0)
            verdict = "bit-identical" if text == own else "within-variability" if mean <= max(o[0] for o in others) else "divergence"  # fmt: skip
            rows.append({"head": f"{parameters} parameters", "sub": fs.label(SCRIPT, s)[1].split(" · ", 1)[1], "cells": [common.cell(mean), common.cell(most), common.cell(cost.get(s.label, cost["fs"]), "sig6")], "verdict": verdict})  # fmt: skip
        mean, most = (max(o[i] for o in others) for i in (0, 1))
        rows.append({"head": f"{parameters} parameters", "sub": f"FreeSurfer itself, the farthest of {CHANGED} runs with the image's last bits changed", "cells": [common.cell(mean), common.cell(most), common.cell(None)]})  # fmt: skip
    table = {
        "id": "distances", "title": f"How far a registration moves the head from where FreeSurfer's puts it: {fs.original_name(SCRIPT)}",
        "columns": [{"label": "Registration"}, {"label": "average, mm", "num": True}, {"label": "at most, mm", "num": True}, {"label": "FLIRT's own cost", "num": True}], "rows": rows,
        "note": "Over points 20 mm apart inside a ball of 75 mm radius, about a head's size. The voxels of the BOLD image are "
        + " × ".join(f"{v:.3g}" for v in nib.load(str(call(6).files["bold.nii.gz"])).header.get_zooms()[:3]) + " mm. The cost is FLIRT's own measure of how badly the images fit, 0 the best and 1 the worst, worked out for every registration by FreeSurfer's copy of FLIRT; FreeSurfer's own registration has the cost of the rows with `reproduce`.",
    }  # fmt: skip
    entry, others, cost = made[6]
    info, d = entry.info(), entry.dir
    head, bold = nib.load(str(d / "in/sub-01/mri/brainmask.mgz")), nib.load(str(d / "in/bold.nii.gz"))  # fmt: skip
    brain = np.asanyarray(head.dataobj)
    region = ndimage.binary_dilation(brain > 0, iterations=2)
    grid = core.Grid.around(head, region)
    ex = exm.Example(ctx, grid, region, view="slices")
    ex.add(exm.Panel("brain", "input", "the head: brainmask.mgz", "the T1-weighted image's brain, what the BOLD image is registered to", {"all": brain}))  # fmt: skip
    arrays = {s.label: np.where(region, laid(bold, head, registration((d / s.label / OUT).read_bytes())), 0).astype("<f4") for s in CALLED}  # fmt: skip
    for s in CALLED:
        name, sub = fs.label(SCRIPT, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {"laid": arrays[s.label]}))  # fmt: skip
    diffs = fs.comparisons(SCRIPT, CALLED, "fs")
    outputs = [{"id": "laid", "label": "the BOLD image on the head's grid", "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs, same, "the image laid on the head by the registration", SCRIPT)
    mean, most = apart((d / "fs" / OUT).read_bytes(), (d / "clean-fix" / OUT).read_bytes())
    spread = max(o[0] for o in others)
    better = "FreeSurfer's" if cost["fs"] < cost["clean-fix"] else "the clean room's"
    for x in diffs:
        if not same[x["id"]] and x["kind"] != "variability":
            near = "" if mean > spread else " That is no more than FreeSurfer's own answer moves when the image's last bits change."  # fmt: skip
            x["verdict"] = "within-variability" if mean <= spread else "divergence"
            x["reason"] = f"By default the clean room runs larmorx's own FLIRT, whatever is installed. It moves a point of the head by {mean:.2f} mm on average, {most:.2f} mm at most, from where FreeSurfer's copy of FLIRT puts it. By FLIRT's own measure {better} registration fits a little better: a cost of {cost['fs']:.4f} for FreeSurfer's and {cost['clean-fix']:.4f} for the clean room's (0 is the best).{near}"  # fmt: skip
    default = {"output": "laid", "plane": "sagittal", "voxel": [int(v) for v in common.centre_view(ex, "sagittal")[0]], "panels": ["brain", "fs", "clean-fix"], "diffs": ["clean-fix-fs"], "compare": {"a": "brain", "b": "clean-fix"}}  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption="the crosshair in the middle of the brain.")  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in CALLED if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    by, ds = {x["id"]: x for x in diffs}, page.data_of(HEAD)
    example = {
        "id": "bold-ds000005", "title": "A BOLD image laid on the head",
        "summary": "FLIRT looks for the turn and the shift that make the BOLD image's values fit the head's tissues best. Each panel shows the BOLD image where a registration puts it; slide between the head and a panel to see the ventricles and the outline of the brain meet.",
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[HEAD]}; the reference image that fMRIPrep 25.2.6 made of a BOLD series; shown inside the brain"},
            clean.step_facts(info, HEAD),
            {"label": "Command", "text": f"`{' '.join(call(6).argv)}`"},
            {"label": "The image", "text": "laid on the head's grid here, by each program's `bold.dat`, with straight lines between voxels"},
            {"label": "Seconds", "text": clean.seconds(SCRIPT, CALLED, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(head, grid.shape).replace(" around the brain", "")},
        ],
        **parts, "chain": None,
        "metrics_note": f"Δ is A − B in the BOLD image's units, over all {int(np.prod(head.shape)):,} voxels of the head's grid. The record's threshold: with `reproduce` every byte of `bold.dat`; by default at most 0.5 mm on average.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs),
        "shows": {"text": f"With `reproduce` the registration is FreeSurfer's, byte for byte. By default it lies {mean:.2f} mm away on average, a small part of the BOLD image's voxel.",
                  "verdicts": [{"diff": k, "port": "clean-room", "verdict": by[k]["verdict"]} for k in ("clean-fix-fs",)]},
        "tables": [table],
    }  # fmt: skip
    return clean.document(ctx, TOOL, SCRIPT, PROGRAMS, examples=[example], entries=entries, tables=[], shown={SCRIPT: {"head-6": "bold-ds000005"}}, times=scripts.TIMES)  # fmt: skip
