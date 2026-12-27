# SPDX-License-Identifier: Apache-2.0
"""mri_ca_normalize's evidence page: FreeSurfer 8.2.0 brings a head's brightness to its atlas's, by control points in the
white matter and the brain stem; its replica and its clean room, on recon-all's own calls. With ``reproduce`` both ports give FreeSurfer's image, every
voxel; by default they correct a slip in the choice of the control points (FS-1461), whose effect the page shows."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_edit_wm import REGISTER
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-ca-normalize"
PROGRAM = "mri_ca_normalize"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-ca-normalize"
CLEAN_RECORD = "freesurfer-mri-ca-normalize-clean-room"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
IN, MASK, OUT, POINTS = "nu.mgz", "brainmask.mgz", "norm.mgz", "ctrl_pts.mgz"
COMMAND = "mri_ca_normalize -c ctrl_pts.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta norm.mgz"
STRUCTURES = (
    ("White matter of the cerebrum", (2, 41)), ("White matter of the cerebellum", (7, 46)), ("Brain stem", (16,)), ("Cortex of the cerebrum", (3, 42)), ("Cortex of the cerebellum", (8, 47)),
    ("Thalamus", (10, 49)), ("Putamen", (12, 51)), ("Caudate", (11, 50)), ("Pallidum", (13, 52)), ("Hippocampus", (17, 53)), ("Lateral ventricles", (4, 43)),
)  # fmt: skip
POINT = "a control point moved to an even spot beside it lands on another voxel than the one found (FS-1461)"


def step(ctx: core.Context, run: str, sides: list[Side]):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), TOOL, f"norm-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {IN: f"mri/{IN}", MASK: f"mri/{MASK}"}, {OUT: f"mri/{OUT}", POINTS: f"mri/{POINTS}"}))  # fmt: skip


def by_structure(ex_id: str, seg: np.ndarray, before: np.ndarray, after: np.ndarray, points: np.ndarray) -> dict:  # fmt: skip
    """The structures' middle brightness before and after, and the control points in them."""
    rows = []
    for name, labels in STRUCTURES:
        m = np.isin(seg, labels)
        a, b = (float(np.median(v[m])) for v in (before, after))
        rows.append({"head": name, "sub": f"{np.count_nonzero(m):,} voxels", "cells": [
            {"v": a, "fmt": "sig"}, {"v": b, "fmt": "sig"}, {"text": f"{100 * (b / a - 1):+.0f} %"}, {"v": int(np.count_nonzero(points[m])), "fmt": "count"}]})  # fmt: skip
    return {"id": f"{ex_id}-structures", "title": f"The brightness of the structures before and after: {ORIGINAL}",
            "columns": [{"label": "Structure"}, *({"label": x, "num": True} for x in (f"middle brightness in {IN}", f"in {OUT}", "change", "control points in it"))],
            "rows": rows, "note": f"The middle (median) brightness of each structure's voxels, by the labels of the finished head (`aseg.mgz`); the control points of the last pass by `{POINTS}`."}  # fmt: skip


def verdicts(diffs: list[dict], same: dict[str, bool], arrays: dict[str, np.ndarray], brain: np.ndarray) -> dict[str, dict]:  # fmt: skip
    """FreeSurfer's voxels with ``reproduce``; by default the corrected ones."""
    fs.exact_verdicts(diffs, same, f"`{OUT}` and `{POINTS}`", PROGRAM)
    fixed = {}
    for x in diffs:
        if x["kind"] == "variability" or same[x["id"]] or x["a"] not in ("replica-fix", "clean-fix"):  # fmt: skip
            continue
        if not same[f"{x['a'].removesuffix('-fix')}-fs"]:
            continue  # stays open
        d = np.abs(arrays[x["a"]].astype(int) - arrays[x["b"]].astype(int))[brain]
        fixed[x["a"]] = {"n": int(np.count_nonzero(d)), "of": int(d.size), "most": int(d.max()), "one": int(np.count_nonzero(d == 1))}  # fmt: skip
        f = fixed[x["a"]]
        x["verdict"] = "d13"
        x["links"] = [{"label": "FS-1461", "href": REGISTER}]
        x["reason"] = (f"{f['n']:,} of the brain's {f['of']:,} voxels, {f['one']:,} of them by 1, none by more than {f['most']}. In FreeSurfer {POINT}; the default takes the one found, so the curve through the control points "
                       "is a little different everywhere near them. With `reproduce` every voxel is FreeSurfer's.")  # fmt: skip
    return fixed


def _shares(wm: np.ndarray, series: list[tuple[str, str, np.ndarray]], n: int) -> dict:
    x = list(range(60, 131))

    def share(a: np.ndarray) -> list[float]:
        h = np.bincount(np.clip(np.rint(a[wm]).astype(int), 0, 255), minlength=256)
        return [round(float(100 * v / n), 4) for v in np.cumsum(h)[x[0] : x[-1] + 1]]

    rows = [{"label": name, "mark": mark, "y": share(a)} for name, mark, a in series]
    return {
        "title": f"The white matter's brightness before and after, both ports against the original: {ORIGINAL}", "x_label": "brightness", "x": x,
        "key": [{"label": r["label"], "mark": r["mark"]} for r in rows], "panels": [{"label": "% of the white matter at or below it", "series": rows}],
        "note": f"{n:,} voxels labelled white matter of the cerebrum in the finished head. The steeper a line, the more alike the white matter is.",
    }  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str,
            through: tuple | None = None, caption: str) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    sides = SIDES
    entry = step(ctx, run, sides)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    img = nib.load(str(d / "fs" / OUT))
    arrays = {s.label: read(d / s.label / OUT) for s in sides}
    points = {s.label: read(d / s.label / POINTS) for s in sides}
    nu, brain = read(d / "in" / IN), read(d / "in" / MASK) > 1
    seg = np.rint(read(page.finished(run, "mri/aseg.mgz"))).astype(int)
    if any(not np.array_equal(points[k], points["fs"]) for k in ("replica", "clean", "clean-1")):
        raise ValueError(f"{run}: other control points")
    passes = [
        int(np.count_nonzero(points["fs"][..., k])) for k in range(3)
    ]  # (the labels of each pass's points; their brightness follows)
    last = points["fs"][..., 2]
    region = ndimage.binary_dilation(brain, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    out = "volume"
    cut = np.where(brain, nu, 0).astype(nu.dtype)
    ex.add(exm.Panel("nu", "input", f"the input: {IN}, inside the mask", "the head after the unevenness that a scanner's coils leave was taken out", {out: cut}))  # fmt: skip
    for s in sides:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {out: arrays[s.label]}))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, "fs")
    effect = {"id": "fs-nu", "a": "fs", "b": "nu", "kind": "effect", "label": f"{ORIGINAL} − its input", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its input: what the program changed"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": OUT, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fixed = verdicts(diffs[:-1], same, arrays, brain)
    table = by_structure(ex_id, seg, nu, arrays["fs"], last)
    effect["reason"] = "What the program does to this head: a factor for every voxel, smooth across the brain, that brings the control points to the brightness the atlas has for them."  # fmt: skip
    change = np.abs(arrays["fs"].astype(float) - cut)[brain]
    effect["range"] = {out: float(np.percentile(change, 99.5))}
    s = exm.PLANE_AXES[plane][0]
    if through:
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    else:  # in the slice with the most cerebellar white matter, the middle of it: what changes most
        of = grid.take(np.isin(seg, (7, 46)))
        k = int(np.argmax(of.sum(axis=tuple(i for i in range(3) if i != s))))
        depth = ndimage.distance_transform_edt(np.take(of, k, axis=s))
        at = [int(v) for v in np.unravel_index(int(np.argmax(depth)), depth.shape)]
        at.insert(s, k)
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["nu", "fs", "replica-fix", "clean-fix"],
        "diffs": ["fs-nu", "replica-fs", "clean-fs", "replica-fix-fs", "clean-fix-fs"], "compare": {"a": "nu", "b": "fs"},
    }  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    by = {x["id"]: x for x in diffs}
    ok = all(by[f"{p}-fs"]["verdict"] == "bit-identical" for p in ("replica", "clean")) and len(fixed) in (0, 2)  # fmt: skip
    wm = np.isin(seg, (2, 41))
    series = [("the input", "input", nu), (ORIGINAL, "original", arrays["fs"]), ("replica, fix", "replica", arrays["replica-fix"]), ("clean room, fix", "clean-room", arrays["clean-fix"])]  # fmt: skip
    med = {name: [float(np.median(v[np.isin(seg, of)])) for v in (nu, arrays["fs"])] for name, of in STRUCTURES}  # fmt: skip
    told = {"cb0": f"{med['White matter of the cerebellum'][0]:.0f}", "cb1": f"{med['White matter of the cerebellum'][1]:.0f}", "wm0": f"{med['White matter of the cerebrum'][0]:.0f}",
            "wm1": f"{med['White matter of the cerebrum'][1]:.0f}", "points": f"{passes[2]:,}"}  # fmt: skip
    if (
        through
    ):  # the control points within 15 mm of the place, and of the same place on the other side
        ijk = np.argwhere(last)
        xyz = ijk @ img.affine[:3, :3].T + img.affine[:3, 3]
        middle = float((img.affine @ [*(np.argwhere(brain).mean(0)), 1])[0])
        for key, x in (("near", through[0]), ("mirror", 2 * middle - through[0])):
            told[key] = f"{int((np.linalg.norm(xyz - [x, *through[1:]], axis=1) < 15).sum()):,}"
    f = fixed.get("replica-fix")
    tail = f" By default both also correct a slip of FreeSurfer's in the choice of the control points, which moves {100 * f['n'] / f['of']:.0f} % of the brain's voxels, {'nearly all by 1' if f['one'] > 0.99 * f['n'] else '{:.0f} % of them by 1 and none by more than {}'.format(100 * f['one'] / f['n'], f['most'])}." if f else ""  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain mask, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{COMMAND}`"},
            {"label": "Control points", "text": f"{passes[0]:,}, {passes[1]:,} and {passes[2]:,} in the program's three passes, all of them in the white matter of the cerebrum and the cerebellum and in the brain stem (`{POINTS}`; the same from every program with `reproduce`)"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None, "tables": [table],
        **({"lines": {"white-matter": _shares(wm, series, int(np.count_nonzero(wm)))}} if view == "volume" else {}),
        "metrics_note": f"Δ is A − B in the images' own units (white matter near 110), computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, not only those shown. "
        "The records' threshold for both ports: every voxel FreeSurfer's with `reproduce`.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its input: what the program changed", ["fs-nu"]]]),
        "shows": {"text": shows.format(**told) + " With `reproduce` both ports give FreeSurfer's image, every voxel." + tail if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fs", "port": by[f"{p}-fs"]["port"], "verdict": by[f"{p}-fs"]["verdict"], "mode": "reproduce"} for p in ("replica", "clean")]
                  + [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"], "mode": "fix"} for p in ("replica", "clean")]},
    }, entry  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "norm-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: the atlas's brightness", view="volume", plane="coronal",
                caption="the crosshair in the white matter of the cerebellum.",
                shows="The white matter of the cerebellum goes from {cb0} to {cb1}, that of the cerebrum only from {wm0} to {wm1}: the program does not make all white matter alike, it makes each part as bright as the atlas has it.",
                summary="The atlas knows how bright each structure was in the heads it was made from. The program looks for voxels it is nearly certain about, in white matter and in the brain stem, {points} in the last of its three passes, works out what each must be multiplied by to match the atlas, and spreads that smoothly over the brain. The other structures follow."),
        example(ctx, "norm-ds005003", "ds005003-sub-RS001-classic", title="The call on a brain with a glioma", view="slices", plane="axial", through=(-24.4, 40.0, 45.0),
                caption="the crosshair in the tumour.",
                shows="A control point must look like white matter. Within 15 mm of the middle of the tumour there are {near} of them, around the same place on the other side {mirror}: the factor in the tumour comes from the tissue around it.",
                summary="The three slices go through the tumour, a 70 ml frontal glioma."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    """The comparison suite's cases, with its own words for each."""
    import re

    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \S+ \| [^|]+ \| (.+?) \|$", text, re.M))
    out = []
    for r in rec["results"]:
        ok, divergence = r["status"] == "pass", r["status"] == "expected-divergence"
        out.append({
            "id": r["case"], "category": {"recorded": "recon-all", "threads": "options", "probe": "options", "small": "options", "heads": "options", "difftest": "random"}.get(r["category"], r["category"]),
            "description": what.get(r["case"], r["case"]), "command": "",
            "results": {"clean-room": {
                "outcome": r["status"], "verdict": "bit-identical" if ok else "divergence" if divergence else "open", "checks": f"{r['checks_passed']}/{r['checks_total']}",
                "reason": r["reason"] or "FreeSurfer's image, points and lines, every one, in `reproduce`",
            }},
        })  # fmt: skip
        if r["case"] == "recorded-ds000005":
            out[-1]["example"] = "norm-ds000005"
        if r["case"] == "recorded-ds005003":
            out[-1]["example"] = "norm-ds005003"
    return out


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    cases = page.merged(fs.cases_of(rep, "replica"), clean_cases(ctx, clean))
    heads = page.heads_table(rep, None, PROGRAM, "image", "One call a run, in both streams. A call counts when the image and the control points it writes hold FreeSurfer's values and header, every byte but the command line the files keep, and the exit status is the same. "
                             "In `fix` the images differ by the correction of the control points (FS-1461), so no call counts there.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
