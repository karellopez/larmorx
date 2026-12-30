# SPDX-License-Identifier: Apache-2.0
"""mri_em_register's evidence page: FreeSurfer 8.2.0 lays a head on a labelled atlas with one linear transform; its replica and its clean
room on recon-all's own calls. Both ports give FreeSurfer's transform, every digit of the file."""

from __future__ import annotations

import re

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_atlas_space as space
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-em-register"
PROGRAM = "mri_em_register"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-em-register"
CLEAN_RECORD = "freesurfer-mri-em-register-clean-room"
SIDES = [
    Side("fs", "original", 4),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
]
IMAGE, MASK = "nu.mgz", "brainmask.mgz"
#: recon-all's two calls: the step, the file it writes, what it is for.
CALLS = {
    "skull": ("mri_em_register", "talairach_with_skull.lta", "with the skull, before it is taken off"),
    "brain": ("mri_em_register:2", "talairach.lta", "the brain alone, after that"),
}  # fmt: skip
COMMAND = "mri_em_register -uns 3 -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta"


def step(ctx: core.Context, run: str, call: str):
    which, out, what = CALLS[call]
    inputs = {IMAGE: f"mri/{IMAGE}"} | ({MASK: f"mri/{MASK}"} if call == "brain" else {})
    return fcache.entry(ctx.figures_context(), TOOL, f"{call}-{run}", f"recon-all's {PROGRAM} call on {run}, {what}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, which, SIDES, inputs, {out: f"mri/transforms/{out}"}))  # fmt: skip


def parts_of(m: np.ndarray) -> dict[str, list[float]]:
    """A transform as a turn about each axis (degrees), a scale along each and the way of the head's middle (mm), in the atlas's axes:
    right-left, back-front, bottom-top."""
    # (the head's and the atlas's voxels run right to left, top to bottom, back to front)
    axes = np.array([[-1.0, 0, 0], [0, 0, 1.0], [0, -1.0, 0]])
    a = axes @ m[:3, :3] @ axes.T
    u, s, vt = np.linalg.svd(a)
    turn, size = u @ vt, vt.T @ np.diag(s) @ vt
    x = np.arctan2(turn[2, 1], turn[2, 2])
    y = np.arcsin(np.clip(-turn[2, 0], -1, 1))
    z = np.arctan2(turn[1, 0], turn[0, 0])
    middle = np.array([128.0, 128.0, 128.0])
    way = axes @ (m[:3, :3] @ middle + m[:3, 3] - middle)
    return {"turn": [float(np.degrees(v)) for v in (x, y, z)], "size": [float(v) for v in np.diag(size)], "way": [float(v) for v in way]}  # fmt: skip


def same(entry, name: str) -> dict[str, bool]:
    ms = {s.label: space.matrix(entry.dir / s.label / name) for s in SIDES}
    return {k: np.array_equal(v, ms["fs"]) for k, v in ms.items()}


def numbers(entries: dict[tuple[str, str], object]) -> dict:
    """What the transforms do, a row a head and call."""
    rows = []
    for (run, call), entry in entries.items():
        _, name, what = CALLS[call]
        p = parts_of(space.matrix(entry.dir / "fs" / name))
        ok = all(same(entry, name).values())
        three = lambda v, form: " · ".join(form.format(x) for x in v)  # noqa: E731
        rows.append({"head": page.head_of(run), "sub": what, "cells": [
            {"text": three(p["turn"], "{:+.1f}°")}, {"text": three(p["way"], "{:+.1f}")}, {"text": three(p["size"], "{:.3f}")},
            {"text": "the same twelve numbers" if ok else "other numbers"}], "verdict": "bit-identical" if ok else "open"})  # fmt: skip
    return common.table(
        "transforms", f"recon-all's transforms in plain numbers, both ports against the original: {ORIGINAL}",
        ["Head and call", "turned about the axes right-left · back-front · bottom-top", "moved along them, mm", "stretched along them", "replica; clean room in both modes"],
        rows, "A transform is twelve numbers. Here they are taken apart: how far the head is turned to lie as the atlas does, how far its middle moves, how much it grows or shrinks along each axis. The last column compares the numbers as the files hold them.",
    )  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str, view: str, plane: str) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    entry, name = step(ctx, run, "brain"), CALLS["brain"][1]
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    image, mask = read(d / "in" / IMAGE), read(d / "in" / MASK) > 1
    inside = np.where(mask, image, 0)
    ways = {s.label: space.matrix(d / s.label / name) for s in SIDES}
    start = np.eye(4)
    brains = [space.carried(mask.astype(np.uint8) * 255, space.linear(m)) > 127 for m in (start, ways["fs"])]  # fmt: skip
    region = ndimage.binary_dilation(brains[0] | brains[1], iterations=1)
    ex = exm.Example(ctx, core.Grid.around(space.as_image(region.astype(np.uint8)), region), region, view=view)  # fmt: skip
    out = "head"
    ex.add(exm.Panel("start", "input", "the start: the head as it lay in the scanner", "nu.mgz on the atlas's grid, neither turned nor stretched", {out: space.carried(inside, space.linear(start))}))  # fmt: skip
    for s in SIDES:
        label, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", label, sub, {out: space.carried(inside, space.linear(ways[s.label]))}))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, SIDES, "fs")
    effect = {"id": "fs-start", "a": "fs", "b": "start", "kind": "effect", "label": f"{ORIGINAL} − its start", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its start: what the transform changed"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": "the head on the atlas's grid", "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    fs.exact_verdicts(diffs[:-1], {x["id"]: np.array_equal(ways[x["a"]], ways[x["b"]]) for x in diffs[:-1]}, f"`{name}`: its twelve numbers", PROGRAM)  # fmt: skip
    effect["reason"] = "What the program does: the head is turned, moved and stretched as a whole until its brightness fits the structures of the atlas."  # fmt: skip
    change = np.abs(ex.values(ex.key("fs", out)).astype(float) - ex.values(ex.key("start", out)))
    effect["range"] = {out: float(np.percentile(change[change > 0], 98))}
    centre, _ = common.centre_view(ex, plane)
    default = {
        "output": out, "plane": plane, "voxel": centre, "panels": ["start", "fs", "replica", "clean-fix"],
        "diffs": ["fs-start", "replica-fs", "clean-fix-fs", "clean-fs"], "compare": {"a": "start", "b": "fs"},
    }  # fmt: skip
    made = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={}, caption="through the middle of the brain.")  # fmt: skip
    for p in made["panels"]:
        side = next((s for s in SIDES if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds, by, p = page.data_of(head), {x["id"]: x for x in diffs}, parts_of(ways["fs"])
    ok = all(by[f"{k}-fs"]["verdict"] == "bit-identical" for k in ("replica", "clean", "clean-fix"))
    told = {"nod": f"{abs(p['turn'][0]):.0f}", "tall": f"{100 * (p['size'][2] - 1):+.0f} %", "wide": f"{100 * (p['size'][0] - 1):+.0f} %", "long": f"{100 * (p['size'][1] - 1):+.0f} %"}  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain mask"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head (classic stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{COMMAND}`"},
            {"label": "The answer", "text": f"`{name}`: twelve numbers. The panels show the head's brightness where they put each node of the atlas's grid, to a whole number"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, SIDES, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": "the atlas's nodes, 2 mm apart, those around the brain"},
        ],
        **made,
        "chain": None, "tables": [],
        "metrics_note": "Δ is A − B on the atlas's grid, over all its 2,097,152 nodes, not only those shown. The verdicts are decided by the transform's twelve numbers as the files hold them.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(made["panels"], diffs, [["The original against its start: what the transform changed", ["fs-start"]]]),
        "shows": {"text": shows.format(**told) if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{k}-fs", "port": by[f"{k}-fs"]["port"], "verdict": by[f"{k}-fs"]["verdict"], "mode": mode} for k, mode in (("replica", "reproduce"), ("clean", "reproduce"), ("clean-fix", "fix"))]},
    }, entry  # fmt: skip


SHOWN = {"ds000005-sub-01-brain-recorded": "affine-ds000005", "ds000228-sub-pixar008-brain-recorded": "affine-ds000228"}  # fmt: skip


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    """The comparison suite's cases, with its own words for each."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \S+ \| [^|]+ \| (.+?) \|$", text, re.M))
    verdict = {"pass": "bit-identical", "expected-divergence": "d13", "both-error": "both-reject"}
    out = []
    for r in rec["results"]:
        case = {
            "id": r["case"], "category": "recon-all" if r["category"] == "head" else "options", "description": what.get(r["case"], r["case"]), "command": "",
            "results": {"clean-room": {
                "outcome": "corrected" if r["status"] == "expected-divergence" else r["status"], "verdict": verdict.get(r["status"], "open"), "checks": f"{r['checks_passed']}/{r['checks_total']}",
                "reason": r["reason"] or "FreeSurfer's transform, files and lines, every one, in `reproduce`",
            }},
        }  # fmt: skip
        if r["case"] in SHOWN:
            case["example"] = SHOWN[r["case"]]
        out.append(case)
    return out


#: recon-all's calls by their step's number (version 8's stream has only the one with the skull), and the rows of the speed chart.
WHAT = {"0011": "recon-all's call with the skull", "0012": "recon-all's call, FreeSurfer 8's stream", "0013": "recon-all's call on the brain"}  # fmt: skip
SPEED = ["with the skull, ds000005", "the brain alone, ds000005"]

#: The heads of the table of transforms.
HEADS = ("ds000005-sub-01", "ds000228-sub-pixar008", "ds005003-sub-RS001", "ds002422-sub-02")


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    made = [
        example(ctx, "affine-ds000005", "ds000005-sub-01-classic", title="recon-all's call on ds000005", view="volume", plane="sagittal",
                summary="Every head lies in the scanner a little differently and has a size of its own. One transform for the whole head, twelve numbers, lays it on the atlas: this one is turned by {nod}° as in a nod, and stretched: {wide} from side to side, {long} from back to front, {tall} from bottom to top.",
                shows="Both ports write FreeSurfer's twelve numbers, to the last digit of the file, by default as with `reproduce`."),
        example(ctx, "affine-ds000228", "ds000228-sub-pixar008-classic", title="A child of three and a half years", view="slices", plane="sagittal",
                summary="The atlas was made from adults. This child's brain is stretched by {wide} from side to side, {long} from back to front and {tall} from bottom to top to lie on it, and turned by {nod}°.",
                shows="The same twelve numbers from FreeSurfer, the replica and the clean room."),
    ]  # fmt: skip
    exs, entries = [e for e, _ in made], [c for _, c in made]
    table = {(f"{h}-classic", call): step(ctx, f"{h}-classic", call) for h in HEADS for call in CALLS}  # fmt: skip
    entries += [e for e in table.values() if e.case not in {x.case for x in entries}]
    cases = page.merged(space.replica_cases(rep, WHAT, "FreeSurfer's transform, every number of the file, in {modes}"), clean_cases(ctx, clean))  # fmt: skip
    return space.document(ctx, space.with_speed(rep, SPEED), TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[numbers(table)], both=True)  # fmt: skip
