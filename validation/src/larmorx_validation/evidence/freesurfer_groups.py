# SPDX-License-Identifier: Apache-2.0
"""Many heads on one cortex, and what stands out there: FreeSurfer 8.2.0's mris_preproc and mri_surfcluster beside their clean rooms, on the
thickness of five recorded heads."""

from __future__ import annotations

from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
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

TOOL = "freesurfer-groups"
PREPROC, CLUSTER = "mris_preproc", "mri_surfcluster"
PROGRAMS = [Program(PREPROC, "freesurfer-preproc"), Program(CLUSTER, "freesurfer-surfcluster")]
RUNS = ("ds000005-sub-01-classic", "ds002422-sub-02-classic", "ds005003-sub-RS001-classic", "ds004173-sub-603309-classic", "ds000256-sub-CTS203-classic-t2pial")  # fmt: skip
TARGET, HEAD = "sub-01", "ds000005-sub-01"
OTHERS = "OpenNeuro ds002422 sub-02, ds005003 sub-RS001, ds004173 sub-603309 (CC0-1.0) and ds000256 sub-CTS203 (PDDL-1.0)"
#: The thickness that the significance below is about, in mm.
AGAINST = 2.4
CALLED_HERE = {"label": "Call", "text": "made for this page, on files of the heads' recorded recon-all runs"}  # fmt: skip


def group(ctx: core.Context) -> tuple[dict, object]:
    out = "lh.group.thickness.mgh"
    heads = [x for run in RUNS for x in ("--s", subject_of(run))]
    argv = (PREPROC, *heads, "--target", TARGET, "--surfreg", "sphere.reg", "--hemi", "lh", "--meas", "thickness", "--fwhm", "10", "--out", out)  # fmt: skip
    files = {k: v for run in RUNS for k, v in own(run, "surf/lh.thickness", "surf/lh.sphere.reg", "surf/lh.white", "label/lh.cortex.label").items()}  # fmt: skip
    entry = clean.calls(ctx, TOOL, "thickness-five", f"{PREPROC} on five heads' thickness: FreeSurfer 8.2.0's script and LARMORX's clean room", Call(argv, files, {out: out}))  # fmt: skip
    every = {s.label: clean.read(entry.dir / s.label / out).reshape(-1, len(RUNS)).astype("<f4") for s in CALLED}  # fmt: skip
    if any(not np.array_equal(v, every["fs"]) for v in every.values()):
        raise ValueError("the heads' values differ")
    runs = {k: {"mean": v.astype("<f8").mean(1).astype("<f4"), "sd": v.astype("<f8").std(1, ddof=1).astype("<f4")} for k, v in every.items()}  # fmt: skip
    m = clean.mesh(RUNS[0], "lh")
    sf = compact(ctx, m)
    for r in runs.values():
        r["about"] = r["mean"] - np.float32(AGAINST)
    sf.paint("about", f"About {AGAINST} mm", None, 1.0, "diverging", "mm", f"the mean of the five heads less {AGAINST} mm, computed here from each program's file: thicker cortex orange, thinner blue", instead="folds")  # fmt: skip
    sf.paint("mean", "Mean thickness", None, 4.0, "sequential", "mm", "the mean of the five heads, computed here from each program's file", instead="folds")  # fmt: skip
    sf.paint("sd", "How the heads differ", None, float(np.percentile(runs["fs"]["sd"], 98)), "sequential", "mm", "the standard deviation over the five heads, computed here from each program's file", instead="folds")  # fmt: skip
    m.fold(sf)
    outs = [
        cortex.Out("mean", out, "value", "Mean thickness", "mm", "the mean of the five heads", "The two values' difference, A − B"),
        cortex.Out("sd", out, "value", "How the heads differ", "mm", "the standard deviation over the heads", "The two values' difference, A − B"),
    ]  # fmt: skip
    ex = cortex.example(
        ctx, ex_id="thickness-five", program=PREPROC, tool=TOOL, entry=entry, sides=CALLED, head=HEAD, hemi="lh", faces=m.faces, sf=sf, source=("The common head", "its folds, inflated", {}, "inflated"),
        outs=outs, runs=runs, effect=None, shape="inflated", paint="about", vertex=clean.facing(m, runs["fs"]["mean"]), times=clean.seconds(PREPROC, CALLED, entry.info()), title="Five heads' thickness on one head's cortex",
        summary="The script carries each head's thickness to the common head by the spheres' alignment, puts the maps into one file, a frame a head, and smooths them to 10 mm. recon-all's `-qcache` runs it on one head and FreeSurfer's average; here a real head stands in its place.",
        shows=f"The same number for every head at every vertex: {every['fs'].size:,} numbers, none differs.", command=" ".join(argv),
        note=f"Δ is A − B in mm over the {len(m.white):,} vertices, for the mean and the standard deviation; the file's {len(RUNS)} frames are compared number by number. The record's threshold: every byte FreeSurfer's.",
        caption="The left hemisphere of the common head, inflated, from its outer side.", facts=[{"label": "The other heads", "text": OTHERS}], where=CALLED_HERE,
    )  # fmt: skip
    return ex, entry


def significance(maps: np.ndarray) -> np.ndarray:
    """-log10 of the chance that the heads' mean differs so far from :data:`AGAINST` (a t test over the heads), with its sign."""
    from scipy import stats

    v = maps.astype(np.float64)
    moving = v.std(1) > 0
    t, p = stats.ttest_1samp(v[moving], AGAINST, axis=1)
    out = np.zeros(len(v))
    out[moving] = -np.log10(np.maximum(p, 1e-12)) * np.sign(t)
    return out.astype("<f4")


def lines(path: Path) -> list[str]:
    """A summary's clusters: its lines that are no remarks."""
    return [x for x in path.read_text(encoding="utf-8").splitlines() if x.strip() and x[0] != "#"]


def clusters(ctx: core.Context, maps: np.ndarray) -> tuple[dict, object]:
    import nibabel as nib

    argv = (CLUSTER, "--in", "sig.mgh", "--subject", TARGET, "--hemi", "lh", "--thmin", "2", "--sign", "abs", "--fwhm", "12", "--cwpvalthresh", "0.05", "--clabel", f"{TARGET}/label/lh.cortex.label", "--annot", "aparc", "--sum", "clusters.sum", "--ocn", "clusters.mgh", "--o", "kept.mgh")  # fmt: skip
    files = own(RUNS[0], "surf/lh.white", "label/lh.cortex.label", "label/lh.aparc.annot", "mri/orig.mgz", "mri/transforms/talairach.xfm")  # fmt: skip
    sig = significance(maps)

    def add(where: Path) -> None:
        nib.save(nib.MGHImage(sig.reshape(-1, 1, 1), np.eye(4)), str(where / "sig.mgh"))

    outputs = {k: k for k in ("clusters.sum", "clusters.mgh", "kept.mgh")}
    entry = clean.calls(ctx, TOOL, "clusters-five", f"{CLUSTER} on a map of significance of five heads' thickness: FreeSurfer 8.2.0's program and LARMORX's clean room", Call(argv, files, outputs, prepare=add))  # fmt: skip
    m = clean.mesh(RUNS[0], "lh")
    sf = compact(ctx, m, exact=("number",))
    runs = {s.label: {"kept": values(entry.dir / s.label / "kept.mgh"), "number": values(entry.dir / s.label / "clusters.mgh")} for s in CALLED}  # fmt: skip
    top = 4.0
    sf.paint("kept", "Significance", None, top, "diverging", "", f"-log10 p of the mean thickness against {AGAINST} mm: thicker orange, thinner blue; the input's whole map, and what each program kept of it", instead="folds")  # fmt: skip
    m.fold(sf)
    outs = [
        cortex.Out("kept", "kept.mgh", "value", "Significance", "", "what was kept", "The two values' difference, A − B"),
        cortex.Out("number", "clusters.mgh", "value", "The cluster's number", "", "its cluster", "The two numbers' difference, A − B"),
    ]  # fmt: skip
    told = lines(entry.dir / "fs" / "clusters.sum")
    same = all(lines(entry.dir / s.label / "clusters.sum") == told for s in CALLED)
    rows = []
    for x in told:
        w = x.split()
        rows.append({"head": w[0], "cells": [{"text": w[1]}, {"text": w[3]}, {"text": " ".join(w[4:7])}, {"text": w[7]}, {"text": w[8]}, {"text": w[10]}, {"text": "the same line" if same else "another line"}], "verdict": "bit-identical" if same else "open"})  # fmt: skip
    table = common.table("clusters-five-list", f"The clusters found, clean room against the original: FreeSurfer `{CLUSTER}` 8.2.0", ["Cluster", "Its largest value", "Size (mm²)", "Its place (MNI305, mm)", "Chance of one so large", "Vertices", "Region", "clean room, both modes, 1 and 4 threads"], rows,
                         "FreeSurfer's own table (`--sum`): every line is the same but those that name who ran the program, when and where.")  # fmt: skip
    kept = runs["fs"]["kept"]
    ex = cortex.example(
        ctx, ex_id="clusters-five", program=CLUSTER, tool=TOOL, entry=entry, sides=CALLED, head=HEAD, hemi="lh", faces=m.faces, sf=sf, source=("The input", "the significance of each vertex", {"kept": sig}, "inflated"),
        outs=outs, runs=runs, effect=None, shape="inflated", paint="kept", vertex=clean.facing(m, np.abs(kept)), times=clean.seconds(CLUSTER, CALLED, entry.info()), title="What stands out: clusters of vertices",
        summary=f"A map to look for clusters in, made for this page from the five heads above: how surely their thickness differs from {AGAINST} mm. The program joins neighbouring vertices beyond a threshold (p < 0.01), and keeps a cluster when one so large is unlikely by chance on a surface as smooth as this (p < 0.05). Five heads of five studies are no group: the map shows the program at work, no finding.",
        shows=f"{len(told)} clusters, {int((kept != 0).sum()):,} vertices: the same ones, with the same sizes and chances.", command=" ".join(argv),
        note=f"Δ is A − B over the {len(m.white):,} vertices. The record's threshold: every byte and line FreeSurfer's.", caption="The left hemisphere of the common head, inflated, from its outer side.",
        facts=[{"label": "The heads", "text": f"ds000005 sub-01 and {OTHERS}"}], where=CALLED_HERE, tables=[table],
    )  # fmt: skip
    return ex, entry


def export(ctx: core.Context) -> dict:
    first = group(ctx)
    maps = clean.read(first[1].dir / "fs" / "lh.group.thickness.mgh").reshape(-1, len(RUNS))
    return document(ctx, TOOL, "mris_preproc and mri_surfcluster", PROGRAMS, [first, clusters(ctx, maps)], [], {})  # fmt: skip
