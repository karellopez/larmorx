# SPDX-License-Identifier: Apache-2.0
"""The contrast between white and grey matter and the cortex's volume at every vertex: FreeSurfer 8.2.0's scripts pctsurfcon and
vertexvol beside their clean rooms, on recon-all's own calls."""

from __future__ import annotations

import re

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_scripts as scripts
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import ONE, Program
from larmorx_validation.evidence.freesurfer_scripts import Value

TOOL = "freesurfer-contrast-volume"
CONTRAST, VOLUME = "pctsurfcon", "vertexvol"
PROGRAMS = [
    Program(CONTRAST, "freesurfer-pctsurfcon-clean-room", replica="freesurfer-pctsurfcon"),
    Program(VOLUME, "freesurfer-vertexvol-clean-room", replica="freesurfer-vertexvol"),
]
#: Regions whose cortex holds little myelin and much of it, and one between.
REGIONS = {
    "insula": "insula",
    "superiortemporal": "superior temporal",
    "superiorfrontal": "superior frontal",
    "precentral": "precentral: the primary motor cortex",
    "postcentral": "postcentral: the primary sensory cortex",
    "pericalcarine": "pericalcarine: the primary visual cortex",
}
HEADS = (
    "ds000005-sub-01",
    "ds000228-sub-pixar008",
    "ds002422-sub-02",
    "ds004173-sub-603309",
    "ds005003-sub-RS001",
    "ds005454-sub-16",
)


def rows_of(entry, side: str, name: str) -> dict[str, list[str]]:
    """The table of a statistics file: region -> its columns."""
    lines = (entry.dir / side / name).read_text(encoding="utf-8").splitlines()
    return {w[4]: w for w in (x.split() for x in lines if x and x[0] != "#")}


def body(text: bytes) -> bytes:
    """A statistics file without what differs between any two runs: the time, the machine, the folders and the commands' names."""
    text = re.sub(rb"(?m)^# (CreationTime|ColorTable|cmdline|sysname|hostname|machine|user|cvs_version|mrisurf.c|SUBJECTS_DIR|\S*TimeStamp|InVolFileTimeStamp|SegVolFileTimeStamp|CreationTimeStamp).*\n", b"", text)  # fmt: skip
    return re.sub(rb"\S*/(\S+)", rb"\1", text)


def contrast(ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str, shows: str, regions: dict[str, str] = REGIONS) -> tuple[dict, object]:  # fmt: skip
    stats = f"{hemi}.w-g.pct.stats"
    out = Value("contrast", f"surf/{hemi}.w-g.pct.mgh", "Contrast", "%", scripts.map_of, "the contrast each program wrote")  # fmt: skip

    def table(entry) -> list[dict]:
        scripts.same_lines(entry, stats, body)
        own, port = rows_of(entry, "fs", stats), rows_of(entry, "clean-fix", stats)
        rows = [{"head": text, "sub": name, "cells": [common.cell(int(own[name][2]), "count"), common.cell(float(own[name][5])), common.cell(float(port[name][5])), common.cell(float(own[name][10])), common.cell(float(port[name][10]))],
                 "verdict": "bit-identical" if own[name][1:] == port[name][1:] else "open"} for name, text in regions.items()]  # fmt: skip
        return [{
            "id": f"{ex_id}-regions", "title": f"The contrast by region, the clean room against the original: `{stats}`",
            "columns": [{"label": "Region"}, {"label": "Vertices", "num": True}, {"label": "FreeSurfer: mean, %", "num": True}, {"label": "clean room", "num": True}, {"label": "FreeSurfer: signal to noise", "num": True}, {"label": "clean room", "num": True}],
            "rows": rows,
            "note": f"{len(regions)} of the {len(own)} rows of the script's table. The others are the same too: every line but those that name the time, the machine and the folder.",
        }]  # fmt: skip

    def facts(own: dict, entry) -> list[dict]:
        v = own["contrast"]
        lo, mid, hi = np.percentile(v[v != 0], [5, 50, 95])
        return [{"label": "The map", "text": f"{lo:.0f} to {hi:.0f} % at nine of ten vertices, {mid:.0f} % in the middle; 0 outside the cortex's label, where nothing is measured"}]  # fmt: skip

    return scripts.on_a_hemisphere(
        ctx, TOOL, CONTRAST, ex_id, run, hemi, 1 if hemi == "lh" else 2, [out], title=title, summary=summary, shows=shows, facts=facts, tables=table, more={stats: f"stats/{stats}"},
        command=f"{CONTRAST} --s {run.split('-classic')[0].split('-', 1)[1]} --{hemi}-only", vertex=lambda own: (own["contrast"] > np.percentile(own["contrast"], 60)).astype(float),
    )  # fmt: skip


def volume(ctx: core.Context, ex_id: str, run: str, hemi: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    outs = [
        Value("volume", f"surf/{hemi}.volume", "Volume", "mm³", fs.curvature, "the volume each program wrote"),
        Value("area", f"surf/{hemi}.area.mid", "Area half way", "mm²", fs.curvature, "the area each program wrote"),
    ]  # fmt: skip

    def facts(own: dict, entry) -> list[dict]:
        v, a = own["volume"], own["area"]
        return [{"label": "The maps", "text": f"{v.sum(dtype=np.float64) / 1000:.1f} cm³ of cortex in this hemisphere, {np.median(v[v > 0]):.2f} mm³ at a vertex in the middle; the area half way between the two surfaces {a.sum(dtype=np.float64) / 100:,.0f} cm²"}]  # fmt: skip

    return scripts.on_a_hemisphere(
        ctx, TOOL, VOLUME, ex_id, run, hemi, 1 if hemi == "lh" else 2, outs, title=title, summary=summary, shows=shows, facts=facts,
        command=f"{VOLUME} --s {run.split('-classic')[0].split('-', 1)[1]} --{hemi} --th3", vertex=lambda own: (own["volume"] > np.percentile(own["volume"], 60)).astype(float),
    )  # fmt: skip


def region_mean(run: str, hemi: str, region: str) -> float:
    """The mean contrast of a region in FreeSurfer's own table of a recorded head."""
    text = page.finished(run, f"stats/{hemi}.w-g.pct.stats").read_text(encoding="utf-8")
    return next(float(x.split()[5]) for x in text.splitlines() if x[:1] != "#" and x.split()[4] == region)  # fmt: skip


def six_heads(ctx: core.Context) -> tuple[dict, list]:
    """The left hemisphere's cortex in cm³, and its average contrast, of six heads: from FreeSurfer's maps and from the clean rooms'."""
    rows, entries = [], []
    for head in HEADS:
        run = f"{head}-classic"
        vol = clean.step(ctx, TOOL, f"heads-volume-{head}", run, f"{VOLUME}:1", ONE, {"lh.white": "surf/lh.white"}, {"lh.volume": "surf/lh.volume"})  # fmt: skip
        con = clean.step(ctx, TOOL, f"heads-contrast-{head}", run, f"{CONTRAST}:1", ONE, {"lh.white": "surf/lh.white"}, {"lh.w-g.pct.mgh": "surf/lh.w-g.pct.mgh"})  # fmt: skip
        v = {s.label: fs.curvature(vol.dir / s.label / "lh.volume") for s in ONE}
        c = {s.label: scripts.map_of(con.dir / s.label / "lh.w-g.pct.mgh") for s in ONE}
        same = all(np.array_equal(x[s.label], x["fs"]) for x in (v, c) for s in ONE)
        cells = [common.cell(float(v[k].sum(dtype=np.float64) / 1000), "sig6") for k in ("fs", "clean-fix")]  # fmt: skip
        cells += [common.cell(float(c[k][c[k] != 0].mean(dtype=np.float64)), "sig6") for k in ("fs", "clean-fix")]  # fmt: skip
        rows.append({"head": page.data_of(head)["dataset"].removeprefix("OpenNeuro "), "sub": page.HEADS[head], "cells": cells, "verdict": "bit-identical" if same else "open"})  # fmt: skip
        entries += [vol, con]
    return {
        "id": "heads", "title": f"The left hemisphere of six heads, the clean rooms against the original: {fs.ORIGINAL}",
        "columns": [{"label": "Head"}, {"label": "Cortex, cm³: FreeSurfer", "num": True}, {"label": "clean room", "num": True}, {"label": "Average contrast, %: FreeSurfer", "num": True}, {"label": "clean room", "num": True}],
        "rows": rows,
        "note": "Computed here from each program's maps: the sum of the volumes, and the average of the contrast inside the cortex's label. The verdict compares every value of both maps.",
    }, entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    ill = "ds005003-sub-RS001-classic"
    left, right = (region_mean(ill, h, "caudalmiddlefrontal") for h in ("lh", "rh"))
    made = [
        contrast(ctx, "contrast-ds000005", "ds000005-sub-01-classic", "lh", title="The contrast at the border of the cortex",
                 summary="At each vertex the script reads the T1-weighted image twice: one millimetre inside the white matter, and at three tenths of the cortex's thickness. The difference, in percent of the two values' average, tells how sharply the border shows. Cortex with much myelin, as in the motor and the visual areas, "
                 "looks brighter, so the contrast is lower there. Poor images have little contrast everywhere.",
                 shows="Every value of the clean room's map is FreeSurfer's, and every number of its table by region."),
        volume(ctx, "volume-ds000005", "ds000005-sub-01-classic", "lh", title="The cortex's volume at each vertex",
               summary="The cortex lies between two surfaces with the same vertices. Each triangle of the inner surface and its partner on the outer one enclose a small block of tissue. The script gives every vertex its share of the blocks around it, and before that the area of a surface half way between the two.",
               shows="Both of the clean room's maps are FreeSurfer's files, byte for byte."),
        contrast(ctx, "contrast-ds005003", ill, "lh", title="The contrast around a glioma", regions={"caudalmiddlefrontal": "caudal middle frontal", **REGIONS},
                 summary=f"The tumour lies in the frontal lobe of this hemisphere. White matter that is ill looks darker in such an image, and the border fades: in the caudal middle frontal region the contrast is {left:.0f} % on average, on the healthy side {right:.0f} %.",
                 shows="Every value is FreeSurfer's here too, where the contrast is lost as well."),
    ]  # fmt: skip
    table, entries = six_heads(ctx)
    shown = {
        CONTRAST: {"head-ds000005-sub-01-classic-lh": "contrast-ds000005", "head-ds005003-sub-RS001-classic-lh": "contrast-ds005003"},
        VOLUME: {"head-ds000005-sub-01-classic-lh": "volume-ds000005"},
    }  # fmt: skip
    return clean.document(ctx, TOOL, f"{CONTRAST} and {VOLUME}", PROGRAMS, examples=[e for e, _ in made], entries=[*(c for _, c in made), *entries], tables=[table], shown=shown, times=scripts.TIMES)  # fmt: skip
