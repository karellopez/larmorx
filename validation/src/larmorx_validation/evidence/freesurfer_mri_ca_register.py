# SPDX-License-Identifier: Apache-2.0
"""mri_ca_register's evidence page: FreeSurfer 8.2.0 bends a labelled atlas onto a head; its replica and its clean room on recon-all's own
call. With ``reproduce`` both ports give FreeSurfer's morph, every node; by default the clean room goes a quick way of its own, whose
morphs lie from FreeSurfer's as far as FreeSurfer's own lie from each other when the head's voxels change by one unit."""

from __future__ import annotations

import json
import re
from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_atlas_space as space
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-ca-register"
PROGRAM = "mri_ca_register"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-ca-register"
CLEAN_RECORD = "freesurfer-mri-ca-register-clean-room"
MORPH, NORM, MASK, LTA = "talairach.m3z", "norm.mgz", "brainmask.mgz", "talairach.lta"
#: FreeSurfer's run on the same head with some of its voxels changed by one unit (the trial's first such copy).
MOVED = "inputs/fs-ca-register/{}/p1/mri/transforms"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-moved", "original", 4, file=MOVED),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
]
COMMAND = "mri_ca_register -nobigventricles -T transforms/talairach.lta -align-after -mask brainmask.mgz norm.mgz RB_all_2020-01-02.gca transforms/talairach.m3z"
STRUCTURES = (
    ("Hippocampus", (17, 53)), ("Amygdala", (18, 54)), ("Thalamus", (10, 49)), ("Caudate", (11, 50)), ("Putamen", (12, 51)), ("Pallidum", (13, 52)),
    ("Lateral ventricles", (4, 43)), ("White matter of the cerebrum", (2, 41)), ("Cortex of the cerebrum", (3, 42)), ("Cerebellum", (7, 8, 46, 47)), ("Brain stem", (16,)),
)  # fmt: skip
PAIRS = "validation/investigations/freesurfer-cleanroom-careg/results/ventricles-pairs.json"


def step(ctx: core.Context, run: str):
    head = page.head_of(run)
    sides = [replace(s, file=s.file.format(head)) for s in SIDES]
    return fcache.entry(ctx.figures_context(), TOOL, f"morph-{run}", f"recon-all's {PROGRAM} call on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, PROGRAM, sides, {NORM: f"mri/{NORM}", MASK: f"mri/{MASK}", LTA: f"mri/transforms/{LTA}"}, {MORPH: f"mri/transforms/{MORPH}"}))  # fmt: skip


def spread(head: str, brain: np.ndarray) -> list[float]:
    """How far apart FreeSurfer's own morphs of a head lie, each two of the seven (its recorded run, and six on copies with voxels changed
    by one unit), on average over the nodes in the brain (mm)."""
    root = common.oracles() / "inputs/fs-ca-register" / head
    files = [page.finished(f"{head}-classic", f"mri/transforms/{MORPH}"), *(root / f"p{k}/mri/transforms" / MORPH for k in range(1, 7))]  # fmt: skip
    at = [space.morph(f)[0][brain] for f in files]
    return [float(space.apart(a, b).mean()) for i, a in enumerate(at) for b in at[:i]]


def by_structure(ex_id: str, labels: np.ndarray, pos: dict[str, np.ndarray], first: np.ndarray) -> dict:  # fmt: skip
    rows = []
    for name, of in STRUCTURES:
        m = np.isin(labels, of)
        cells = [float(space.apart(a[m], b[m]).mean()) for a, b in ((pos["fs"], first), (pos["fs-moved"], pos["fs"]), (pos["clean-fix"], pos["fs"]), (pos["clean"], pos["fs"]))]  # fmt: skip
        rows.append({"head": name, "sub": f"{np.count_nonzero(m):,} nodes", "cells": [*({"text": f"{v:.2f} mm"} for v in cells[:3]), {"text": "0" if cells[3] == 0 else f"{cells[3]:.4f} mm"}]})  # fmt: skip
    return common.table(
        f"{ex_id}-structures", f"How far the nodes of each structure move, and how far apart the morphs put them: {ORIGINAL}",
        ["Structure of the atlas", {"label": "the morph's way from the linear place", "num": True}, {"label": "FreeSurfer: a head changed by one unit", "num": True},
         {"label": "clean room, fix, from FreeSurfer", "num": True}, {"label": "clean room, reproduce", "num": True}],
        rows, "Averages over the nodes that the atlas gives the structure's label. The third column is the yardstick: FreeSurfer's program on the same head with a quarter of its voxels one unit brighter or darker, against its own run on the head itself.",
    )  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str, structure: tuple[int, ...]) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    entry = step(ctx, run)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    norm, mask = read(d / "in" / NORM), read(d / "in" / MASK) > 1
    inside = np.where(mask, norm, 0)
    first = space.linear(space.matrix(d / "in" / LTA))
    morphs = {s.label: space.morph(d / s.label / MORPH) for s in SIDES}
    pos, labels = {k: v[0] for k, v in morphs.items()}, morphs["fs"][1]
    brain = space.carried(mask.astype(np.uint8) * 255, pos["fs"]) > 127
    region = ndimage.binary_dilation(brain, iterations=1)
    ex = exm.Example(ctx, core.Grid.around(space.as_image(brain.astype(np.uint8)), region), region, view=view)  # fmt: skip
    outputs = [
        {"id": "head", "label": "the head on the atlas's grid", "unit": ""},
        {"id": "way", "label": "how far the node moved from its linear place", "unit": "mm"},
    ]

    def of(places: np.ndarray) -> dict:
        far = np.rint(20 * space.apart(places, first)).astype(np.float32) / 20
        return {"head": space.carried(inside, places), "way": np.where(region, far, 0).astype("<f4")}  # fmt: skip

    ex.add(exm.Panel("linear", "input", "the start: the linear transform alone", "norm.mgz carried onto the atlas's grid by talairach.lta", of(first)))  # fmt: skip
    for s in SIDES:
        name, sub = fs.label(PROGRAM, s)
        if s.label == "fs-moved":
            sub = "the same head, a quarter of its voxels one unit brighter or darker"
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, of(pos[s.label])))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, SIDES, "fs")
    effect = {"id": "fs-linear", "a": "fs", "b": "linear", "kind": "effect", "label": f"{ORIGINAL} − its start", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its start: what the morph changed"}  # fmt: skip
    diffs.append(effect)
    common.compare_all(ex, diffs, outputs)
    own = spread(head, brain)
    low, high, middle = min(own), max(own), float(np.mean(own))
    far = {k: float(space.apart(pos[k], pos["fs"])[brain].mean()) for k in pos}
    told = {"low": f"{low:.2f}", "high": f"{high:.2f}", "middle": f"{middle:.2f}", "ours": f"{far['clean-fix']:.2f}", "way": f"{space.apart(pos['fs'], first)[brain].mean():.1f}"}  # fmt: skip
    for x in diffs[:-1]:
        same = np.array_equal(pos[x["a"]], pos[x["b"]])
        apart = float(space.apart(pos[x["a"]], pos[x["b"]])[brain].mean())
        if x["kind"] == "variability":
            x["verdict"] = None
            x["label"] = f"{ORIGINAL}: a head changed by one unit − the head"
            x["role_label"] = "the original against itself: the yardstick"
            x["reason"] = f"{apart:.2f} mm apart on average in the brain. A quarter of the head's voxels are one unit brighter or darker, less than a scanner's noise; every two of FreeSurfer's seven runs of this kind lie {low:.2f} to {high:.2f} mm apart."  # fmt: skip
        elif same:
            x["verdict"] = "bit-identical"
            x["reason"] = "The same place for every one of the 2,097,152 nodes, to the last bit."
        elif apart <= high:
            x["verdict"] = "within-variability"
            x["reason"] = f"{apart:.2f} mm apart on average in the brain, no farther than FreeSurfer's own runs from each other when the head's voxels change by one unit ({low:.2f} to {high:.2f} mm). A registration makes some 500 steps, and the size of each hangs on the last digits of sums over two million nodes."  # fmt: skip
        else:
            x["verdict"] = "open"
            x["reason"] = f"{apart:.2f} mm apart on average in the brain, FreeSurfer's own runs {low:.2f} to {high:.2f} mm."  # fmt: skip
    effect["reason"] = "What the program does: the linear transform lays the whole head on the atlas, the morph then moves each node on its own, some millimetres, to where the head's brightness fits the structure the atlas has there."  # fmt: skip
    for out in ("head", "way"):
        change = np.abs(
            ex.values(ex.key("fs", out)).astype(float) - ex.values(ex.key("linear", out))
        )
        effect.setdefault("range", {})[out] = float(np.percentile(change[change > 0], 98))
    s = exm.PLANE_AXES[plane][0]
    target = ex.grid.take(np.isin(labels, structure) & brain)
    k = int(np.argmax(target.sum(axis=tuple(i for i in range(3) if i != s))))
    depth = ndimage.distance_transform_edt(np.take(target, k, axis=s))
    at = [int(v) for v in np.unravel_index(int(np.argmax(depth)), depth.shape)]
    at.insert(s, k)
    default = {
        "output": "head", "plane": plane, "voxel": at, "panels": ["linear", "fs", "replica", "clean-fix"],
        "diffs": ["fs-linear", "fs-moved-fs", "clean-fix-fs", "clean-fs", "replica-fs"], "compare": {"a": "linear", "b": "fs"},
    }  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={}, caption="the crosshair in the structure named above.")  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in SIDES if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds, by = page.data_of(head), {x["id"]: x for x in diffs}
    ok = all(by[f"{p}-fs"]["verdict"] == "bit-identical" for p in ("replica", "clean")) and by["clean-fix-fs"]["verdict"] == "within-variability"  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain mask"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head (classic stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{COMMAND}`"},
            {"label": "The answer", "text": f"`{MORPH}`: for each of 128 × 128 × 128 nodes of the atlas, 2 mm apart, a place in the head. The panels show the head's brightness at those places, to a whole number, and how far each lies from where the linear transform alone puts the node, to a twentieth of a millimetre"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, [s for s in SIDES if not s.file], info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": "the atlas's nodes, 2 mm apart, those around the brain"},
        ],
        **parts,
        "chain": None, "tables": [by_structure(ex_id, np.where(brain, labels, -1), pos, first)],
        "metrics_note": "Δ is A − B on the atlas's grid, over all its 2,097,152 nodes, not only those shown. The verdicts are decided by the nodes' places themselves, as the files hold them, not by the brightness found there.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its start: what the morph changed", ["fs-linear"]]]),
        "shows": {"text": shows.format(**told) if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fs", "port": by[f"{p}-fs"]["port"], "verdict": by[f"{p}-fs"]["verdict"], "mode": "reproduce"} for p in ("replica", "clean")]
                  + [{"diff": "clean-fix-fs", "port": "clean-room", "verdict": by["clean-fix-fs"]["verdict"], "mode": "fix"}]},
    }, entry  # fmt: skip


def trial(ctx: core.Context, rec: dict) -> dict:
    """The record's trial, a row a head (the limits stand in the record's text)."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    line = re.compile(r"^\| (ds\S+) \| ([\d.]+) \(([\d.]+)\) \| ([\d.]+) \(([\d.]+)\) \| ([\d.]+) % \| (\d+) of \d+ \| (\d) of 7 \|$", re.M)  # fmt: skip
    status = {r["case"].removeprefix("trial-"): r["status"] for r in rec["results"]}
    rows = []
    for head, mean, limit, p95, limit95, same, _, exact in line.findall(text):
        cells = [f"{float(mean):.2f} mm", f"{float(limit):.2f} mm", f"{float(p95):.2f} mm", f"{float(limit95):.2f} mm", f"{float(same):.1f} %", f"{exact} of 7"]  # fmt: skip
        rows.append({"head": head, "sub": page.HEADS[head], "cells": [{"text": c} for c in cells], "verdict": "within-variability" if status[head] == "pass" else "open"})  # fmt: skip
    if len(rows) != 6:
        raise ValueError(f"the trial's table in {CLEAN_RECORD}.md holds {len(rows)} heads")
    return common.table(
        "trial", f"Seven registrations of each of six heads, the clean room against the original: {ORIGINAL}",
        ["Head", {"label": "fix: from FreeSurfer's morph, mean in the brain", "num": True}, {"label": "limit", "num": True}, {"label": "95 % of the nodes within", "num": True}, {"label": "limit", "num": True},
         {"label": "voxels with the same label after it", "num": True}, {"label": "reproduce: FreeSurfer's morph, every bit", "num": True}],
        rows, "recon-all's call on each head as recorded and on six copies with a quarter of the voxels one unit brighter or darker, each run against FreeSurfer's on the same input; the averages of the seven. The limits were set before the first trial: FreeSurfer's own runs of this kind, the average distance of two of them and a 95 % margin. The labels are `mri_ca_label`'s, from both morphs.",
    )  # fmt: skip


def pairs(ctx: core.Context) -> dict:
    """``-bigventricles``: how far each two runs lie apart, FreeSurfer's, the clean room's and one of each."""
    data = json.loads(fs.repo_file(ctx.repo, PAIRS).read_text(encoding="utf-8"))
    panels = []
    top = max(v for h in data["heads"] for g in h["pairs"].values() for v in g)
    x = [round(top * 1.05 * k / 60, 4) for k in range(61)]
    names = (("freesurfer", "two runs of FreeSurfer's", "original"), ("larmorx", "two of the clean room's", "clean-room"), ("between", "one of each", "input"))  # fmt: skip
    for h in data["heads"]:
        rows = [{"label": label, "mark": mark, "y": [round(100 * float(np.mean(np.asarray(h["pairs"][k]) <= t)), 2) for t in x]} for k, label, mark in names]  # fmt: skip
        panels.append({"label": f"% of the pairs, {h['name']}", "series": rows})
    return {
        "title": f"-bigventricles: how far apart two runs lie, clean room and original: {ORIGINAL}", "x_label": "distance of the two morphs, average over the nodes (mm)", "x": x,
        "key": [{"label": label, "mark": mark} for _, label, mark in names], "panels": panels, "note": data["note"],
    }  # fmt: skip


#: The groups of the clean room's cases.
GROUPS = {"trial": "recon-all", "program": "recon-all", "steps": "recon-all", "path": "recon-all", "small": "options", "inverse": "options", "command": "options", "threads": "options"}  # fmt: skip


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    """The comparison suite's cases, with its own words for each."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \S+ \| [^|]+ \| (.+?) \|$", text, re.M))
    out = []
    for r in rec["results"]:
        ok, divergence = r["status"] == "pass", r["status"] == "expected-divergence"
        spread_ = r["category"] in ("trial", "program", "steps")
        verdict = "within-variability" if spread_ else "bit-identical"
        reason = "inside FreeSurfer's own spread, the messages' forms and the file's fixed fields FreeSurfer's" if spread_ else "FreeSurfer's morph, files and lines, every one, in `reproduce`"  # fmt: skip
        both = r["status"] == "both-error"
        case = {
            "id": r["case"], "category": GROUPS.get(r["category"], "random"), "description": what.get(r["case"], r["case"]), "command": "",
            "results": {"clean-room": {
                "outcome": "corrected" if divergence else r["status"], "verdict": verdict if ok else "d13" if divergence else "both-reject" if both else "open",
                "checks": f"{r['checks_passed']}/{r['checks_total']}", "reason": r["reason"] or reason,
            }},
        }  # fmt: skip
        if r["case"] in SHOWN:
            case["example"] = SHOWN[r["case"]]
        out.append(case)
    return out


#: The rows of the speed chart.
SPEED = ["recon-all's call, ds000005", "with -bigventricles, one step a registration", "with -align, one step a registration"]  # fmt: skip

SHOWN = {"trial-ds000005-sub-01": "morph-ds000005", "trial-ds002422-sub-02": "morph-ds002422"}


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    made = [
        example(ctx, "morph-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005: the hippocampus", view="volume", plane="coronal", structure=(17, 53),
                summary="The atlas knows how bright each structure is and where it usually lies. The linear transform lays the head on it as a whole; the morph then moves every node of the atlas by itself, {way} mm on average here, but never so that two change places.",
                shows="With `reproduce` both ports put every node where FreeSurfer puts it. By default the clean room goes a quicker way, and its morph lies {ours} mm from FreeSurfer's on average in the brain. That is as near as FreeSurfer's program comes to itself: when a quarter of the head's voxels change by one unit, its own morphs lie {low} to {high} mm apart."),
        example(ctx, "morph-ds002422", "ds002422-sub-02-classic", title="A head with large ventricles", view="slices", plane="axial", structure=(4, 43),
                summary="The atlas's ventricles are those of an average head; this head's hold 154 mL, several times as much. The nodes around them have a long way to go, {way} mm on average over the brain.",
                shows="With `reproduce` every node is FreeSurfer's. By default the clean room's morph lies {ours} mm from it on average, FreeSurfer's own seven lie {low} to {high} mm from each other."),
    ]  # fmt: skip
    exs, entries = [e for e, _ in made], [c for _, c in made]
    cases = page.merged(space.replica_cases(rep, {}, "FreeSurfer's morph, every node, in {modes}"), clean_cases(ctx, clean))  # fmt: skip
    doc = space.document(ctx, space.with_speed(rep, SPEED), TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[trial(ctx, clean)], both=True)  # fmt: skip
    doc["lines"] = {"ventricles": pairs(ctx)}
    return doc
