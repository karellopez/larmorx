# SPDX-License-Identifier: Apache-2.0
"""mri_pretess's evidence page: the few voxels FreeSurfer 8.2.0 adds to the white matter so that no two of its voxels
touch only at an edge or a corner, its replica and its clean room, on recon-all's own calls. Both ports give FreeSurfer's
volume, every voxel."""

from __future__ import annotations

from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-mri-pretess"
PROGRAM = "mri_pretess"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-pretess"
CLEAN_RECORD = "freesurfer-pretess"
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
]
#: A call: its place among recon-all's, its input, output and label, and how its input is told from the rest.
CALLS = {
    "wm": (1, "wm.asegedit.mgz", "wm.mgz", "wm"),
    "left": (2, "filled.mgz", "filled-pretess255.mgz", "255"),
}


def touching(on: np.ndarray) -> tuple[int, int]:
    """Of a volume's voxels, the pairs that touch only at an edge and only at a corner: no voxel beside both joins them."""
    edge = corner = 0
    a = np.pad(on, 1)

    def at(d: tuple[int, int, int]) -> np.ndarray:
        return a[tuple(slice(1 + k, n - 1 + k) for k, n in zip(d, a.shape, strict=True))]

    for d in ((1, 1, 0), (1, -1, 0), (1, 0, 1), (1, 0, -1), (0, 1, 1), (0, 1, -1)):
        i, j = (k for k in range(3) if d[k])
        one, other = ([0, 0, 0] for _ in range(2))
        one[i], other[j] = d[i], d[j]
        edge += int(np.count_nonzero(on & at(d) & ~at(tuple(one)) & ~at(tuple(other))))
    for d in ((1, 1, 1), (1, 1, -1), (1, -1, 1), (1, -1, -1)):
        pair = on & at(d)
        # joined when a way of three steps through sides leads from one to the other
        joined = np.zeros_like(pair)
        for first in range(3):
            for second in range(3):
                if first == second:
                    continue
                s1, s2 = [0, 0, 0], [0, 0, 0]
                s1[first] = d[first]
                s2[first], s2[second] = d[first], d[second]
                joined |= at(tuple(s1)) & at(tuple(s2))
        corner += int(np.count_nonzero(pair & ~joined))
    return edge, corner


def step(ctx: core.Context, run: str, call: str):
    place, source, target, _ = CALLS[call]
    sides = [replace(s, recording=s.recording.format(run)) for s in SIDES]
    return fcache.entry(ctx.figures_context(), TOOL, f"{call}-{run}", f"recon-all's {PROGRAM} call for {target} on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
                        fs.compute(run, f"{PROGRAM}:{place}", sides, {f: f"mri/{f}" for f in (source, "norm.mgz")}, {target: f"mri/{target}"}))  # fmt: skip


def example(ctx: core.Context, ex_id: str, run: str, call: str, *, title: str, summary: str, shows: str, plane: str) -> tuple[dict, object]:  # fmt: skip
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    _, source, target, label = CALLS[call]
    entry = step(ctx, run, call)
    info, d, head = entry.info(), entry.dir, page.head_of(run)

    def read(p):
        return np.asanyarray(nib.load(str(p)).dataobj)

    img = nib.load(str(d / "fs" / target))
    arrays = {s.label: read(d / s.label / target) for s in SIDES}
    before, brain = read(d / "in" / source), read(d / "in" / "norm.mgz")
    value = 255 if label == "255" else None
    on = {k: (v == value if value else v >= 5) for k, v in (("in", before), ("fs", arrays["fs"]))}
    region = ndimage.binary_dilation(brain > 0, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view="slices")
    out, over = "volume", {"volume": {"on": "brain", "window": [0.0, 160.0], **({"tints": {"127": "second"}} if value else {})}}  # fmt: skip
    ex.add(exm.Panel("brain", "input", "an input: norm.mgz", "the brain the volume is drawn over", {"all": brain}))  # fmt: skip
    ex.add(exm.Panel("before", "input", f"the input: {source}", "the white matter as the programs before left it" if not value else "the two halves of the white matter, 255 left (sand) and 127 right (blue)", {out: before}, overlay=over))  # fmt: skip
    for s in SIDES:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub, {out: arrays[s.label]}, overlay=over))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, SIDES, "fs")
    effect = {"id": "fs-before", "a": "fs", "b": "before", "kind": "effect", "label": f"{ORIGINAL} − its input", "port": "original", "links": [], "verdict": None,
              "role_label": "the original against its input: what the program changed"}  # fmt: skip
    diffs.append(effect)
    outputs = [{"id": out, "label": target, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs[:-1], same, f"`{target}`", PROGRAM)
    new = on["fs"] & ~on["in"]
    n = int(np.count_nonzero(new))
    ways = [touching(on[k]) for k in ("in", "fs")]
    effect["reason"] = f"What the program does to this head: it adds {n:,} voxel{'' if n == 1 else 's'} and takes none away."  # fmt: skip
    if np.any(on["in"] & ~on["fs"]):
        raise ValueError(f"{run}: a voxel is taken away")
    effect["range"] = {out: 255.0}
    effect["range_note"] = "255, the largest value a voxel can have"
    # the added voxel with the most others near it
    where = grid.take(new)
    near = np.where(where, ndimage.uniform_filter(where.astype(np.float32), 7), 0)
    at = [int(v) for v in np.unravel_index(int(np.argmax(near)), near.shape)]
    default = {
        "output": out, "plane": plane, "voxel": at, "panels": ["before", "fs", "replica-fix", "clean-fix"], "zoom": 7,
        "diffs": ["fs-before", "replica-fix-fs", "clean-fix-fs"], "compare": {"a": "before", "b": "fs"},
    }  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel="fs", input_windows={"brain": "zero"}, caption="the crosshair on a voxel that the program added.")  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in SIDES if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = page.data_of(head)
    by = {x["id"]: x for x in diffs}
    ok = all(same[x["id"]] for x in diffs[:-1])
    told = {"n": f"{n:,}", "of": f"{np.count_nonzero(on['in']):,}", "edge": f"{ways[0][0]:,}", "corner": f"{ways[0][1]:,}", "edge1": f"{ways[1][0]:,}", "corner1": f"{ways[1][1]:,}",
            "left": f"{ways[1][0]:,} and {ways[1][1]:,}" if any(ways[1]) else "none"}  # fmt: skip
    return {
        "id": ex_id, "title": title, "summary": summary.format(**told),
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain, dilated by 2 voxels"},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{PROGRAM} {source} {label} norm.mgz {target}`"},
            {"label": "Loose contacts", "text": f"pairs of voxels that touch only at an edge: {told['edge']} before, {told['edge1']} after; only at a corner: {told['corner']} before, {told['corner1']} after"},
            {"label": "Seconds", "text": page.seconds(PROGRAM, SIDES, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None,
        "metrics_note": f"Δ is A − B in the units of `{target}`, computed over all {img.shape[0] * img.shape[1] * img.shape[2]:,} voxels of the files, not only those shown. "
        "The records' threshold for both ports: every voxel FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its input: what the program changed", ["fs-before"]]]),
        "shows": {"text": shows.format(**told) + " Both ports give FreeSurfer's volume, every voxel, in both modes." if ok else "The outputs differ; see the metrics.",
                  "verdicts": [{"diff": f"{p}-fix-fs", "port": by[f"{p}-fix-fs"]["port"], "verdict": by[f"{p}-fix-fs"]["verdict"]} for p in ("replica", "clean")]},
    }, entry  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    made = [
        example(ctx, "wm-ds000228", "ds000228-sub-pixar008-classic", "wm", plane="coronal", title="recon-all's first call, on a child's head: voxels joined",
                shows="{n} voxels are added to {of}. Before, {edge} pairs of voxels touched only at an edge and {corner} only at a corner; after, {left}.",
                summary="A surface is laid around the voxels of the white matter along their sides. Where two of them touch only at an edge or a corner, it would touch itself there and would no longer be a sheet. The program fills one of the voxels beside such a place, "
                "the brighter one, and looks again until nothing is left to do. The view is enlarged: the crosshair is on an added voxel."),
        example(ctx, "left-ds000005", "ds000005-sub-01-classic", "left", plane="coronal", title="The second call: the left half, before its surface is made",
                shows="{n} voxels here: the programs in between cut the halves apart and filled their holes, and that left a few such places again.",
                summary="The same for one half alone, right before its surface is made. A voxel may even come from the other half: each half gets a volume of its own."),
    ]  # fmt: skip
    return [e for e, _ in made], [c for _, c in made]


def export(ctx: core.Context) -> dict:
    rep, clean = page.load(ctx, REPLICA_RECORD), page.load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    shown = {"calls-ds000005-sub-01-classic": "left-ds000005", "calls-ds000228-sub-pixar008-classic": "wm-ds000228"}  # fmt: skip
    cases = page.merged(
        fs.cases_of(rep, "replica"),
        page.clean_cases(ctx, clean, CLEAN_RECORD, shown, "FreeSurfer's three volumes of {head}, every voxel, in both modes"),
    )  # fmt: skip
    heads = page.heads_table(rep, clean, PROGRAM, "volumes", "Three calls a run, in both streams: the white matter, then each half. A call counts when the volume it writes holds FreeSurfer's values and header, every byte but the command line the file keeps, and the exit status is the same.")  # fmt: skip
    return page.document(ctx, TOOL, PROGRAM, replica=REPLICA_RECORD, clean=CLEAN_RECORD, cases=cases, examples=exs, entries=entries, tables=[heads])  # fmt: skip
