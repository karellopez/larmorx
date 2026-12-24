# SPDX-License-Identifier: Apache-2.0
"""mri_normalize's evidence page: FreeSurfer 8.2.0's intensity normalisation, its replica and its
clean room, on recon-all's own calls (the pilot of FreeSurfer's pages, 2026-12-24).

The worked examples are recorded heads' steps, run again by the three programs
(:mod:`freesurfer_step`): recon-all's first call (the whole head, ``nu.mgz`` to ``T1.mgz``), its
second (the brain with its segmentation, ``norm.mgz`` to ``brain.mgz``) and the call on a second image
(``-surface``, on the head that has a T2). Every number comes from those files or from the records."""

from __future__ import annotations

import json
import re
from dataclasses import replace

import numpy as np

from larmorx_validation.evidence import common, core, words
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures.core import sha256

TOOL = "freesurfer-mri-normalize"
PROGRAM = "mri_normalize"
ORIGINAL = fs.original_name(PROGRAM)
REPLICA_RECORD = "freesurfer-mri-normalize"
CLEAN_RECORD = "freesurfer-normalize"
MAIN = "fs"

SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("replica-fix", "replica", 4, "fix"),
    Side("replica", "replica", 4),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
REPLICA_ONLY = [s for s in SIDES if s.who != "clean-room" and s.label != "fs-1"]

#: The heads shown: what they are; their datasets and licences come from the test data's catalog.
HEADS = {
    "ds000005-sub-01": "an adult, 3 T",
    "ds005003-sub-RS001": "an adult with a glioma",
    "ds004173-sub-603309": "an adult, still",
    "ds000228-sub-pixar008": "a child of three and a half years",
    "ds000256-sub-CTS203": "a child, with a T2-weighted image",
}


def data_of(head: str) -> dict:
    """A head's dataset, subject and licence, from larmorx-testdata's catalog."""
    from larmorx_validation.evidence.credits import _catalog

    accession, subject = head.split("-", 1)
    licence = _catalog().collections[f"openneuro-{accession}"].licence
    return {"dataset": f"OpenNeuro {accession}", "subject": subject, "licence": licence}


def head_of(run: str) -> str:
    return re.sub(r"-(classic|v8)(-.*)?$", "", run)


def _entry(ctx: core.Context, run: str, call: str, step: str, sides, inputs, outputs, what: str):
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(
        ctx.figures_context(),
        TOOL,
        f"{call}-{head_of(run)}",
        f"{what} on {run}: FreeSurfer 8.2.0's program and LARMORX's ports",
        fs.compute(run, step, sides, inputs, outputs),
    )


def first_call(ctx: core.Context, run: str):
    return _entry(ctx, run, "t1", "mri_normalize", SIDES, {"nu.mgz": "mri/nu.mgz"},
                  {"T1.mgz": "mri/T1.mgz"}, "recon-all's first mri_normalize call")  # fmt: skip


def second_call(ctx: core.Context, run: str):
    return _entry(ctx, run, "brain", "mri_normalize:2", SIDES,
                  {"norm.mgz": "mri/norm.mgz", "aseg.presurf.mgz": "mri/aseg.presurf.mgz",
                   "brainmask.mgz": "mri/brainmask.mgz"},
                  {"brain.mgz": "mri/brain.mgz"}, "recon-all's second mri_normalize call")  # fmt: skip


def second_image(ctx: core.Context, run: str):
    return _entry(ctx, run, "t2", "mri_normalize:3", REPLICA_ONLY,
                  {"T2.prenorm.mgz": "mri/T2.prenorm.mgz", "aseg.presurf.mgz": "mri/aseg.presurf.mgz"},
                  {"T2.norm.mgz": "mri/T2.norm.mgz"}, "recon-all's mri_normalize call on a T2-weighted image")  # fmt: skip


def finished(run: str, name: str):
    """A file of the recorded head's finished folder."""
    from larmorx_validation.evidence.common import oracles

    root = oracles() / "freesurfer-8.2.0" / "runs" / run / "subjects"
    return next(p for p in root.glob(f"*/{name}") if "fsaverage" not in str(p))


def _white_matter(run: str) -> np.ndarray:
    seg = common.load(str(finished(run, "mri/aseg.mgz")))
    return np.isin(seg, (2, 41))


def _histogram(wm: np.ndarray, before: np.ndarray, after: dict[str, np.ndarray], what: str) -> dict:
    """The white matter's intensities before and after: the share of its voxels up to each one."""
    n = int(np.count_nonzero(wm))

    def share(a: np.ndarray) -> list[float]:
        h = np.bincount(np.clip(np.rint(a[wm]).astype(int), 0, 255), minlength=256)
        return [round(float(100.0 * v / n), 4) for v in np.cumsum(h)[40:181]]

    marks = {"fs": (ORIGINAL, "original"), "replica-fix": ("replica, fix", "replica"),
             "clean-fix": ("clean room, fix", "clean-room")}  # fmt: skip
    series = [{"label": "the input", "mark": "input", "y": share(before)}]
    series += [
        {"label": marks[k][0], "mark": marks[k][1], "y": share(v)}
        for k, v in after.items()
        if k in marks
    ]
    return {
        "title": f"The white matter's intensities before and after, both ports against the original: {ORIGINAL}",
        "x_label": "intensity",
        "x": list(range(40, 181)),
        "key": [{"label": s["label"], "mark": s["mark"]} for s in series],
        "panels": [
            {"label": "% of the white matter's voxels at or below each intensity", "series": series}
        ],
        "note": f"{n:,} voxels labelled white matter in the finished head's `aseg.mgz`, {what}. The three "
        "lines after normalisation lie on each other: the outputs are the same values. The steeper the line around 110, the more alike the white matter is.",
    }


def _changed(before: np.ndarray, after: np.ndarray, wm: np.ndarray) -> dict:
    return {
        "median_before": float(np.median(before[wm])),
        "median_after": float(np.median(after[wm])),
        "iqr_before": float(np.subtract(*np.percentile(before[wm], [75, 25]))),
        "iqr_after": float(np.subtract(*np.percentile(after[wm], [75, 25]))),
        "voxels": int(np.count_nonzero(wm)),
    }


def _start(ex, wm: np.ndarray, a: str, b: str, out: str, plane: str) -> list[int]:
    """The voxel the page opens with: in the slice with the most white matter, the white-matter voxel that
    the program changed most."""
    from larmorx_validation.evidence.example import PLANE_AXES

    s = PLANE_AXES[plane][0]
    k = int(np.argmax(wm.sum(axis=tuple(i for i in range(3) if i != s))))
    change = np.abs(ex.values(ex.key(a, out)) - ex.values(ex.key(b, out)))
    inside = np.where(np.take(wm, k, axis=s), np.take(change, k, axis=s), -1.0)
    i, j = np.unravel_index(int(np.argmax(inside)), inside.shape)
    at = [int(i), int(j)]
    at.insert(s, k)
    return at


def example(ctx: core.Context, ex_id: str, entry, run: str, *, title: str, output: str, inputs: list,
            show: str, view: str, sides, plane: str, shows: str, summary: str, call: str,
            facts: list | None = None, through: tuple | None = None) -> dict:  # fmt: skip
    """One step's worked example. ``inputs``: (panel id, the entry's input file, label, second line,
    overlay on) in order; ``show``: "head" (the whole field where an array is not 0) or "brain"."""
    import nibabel as nib

    from larmorx_validation.evidence import example as exm

    info = entry.info()
    d = entry.dir
    img = nib.load(str(d / MAIN / output))
    arrays = {s.label: np.asanyarray(nib.load(str(d / s.label / output)).dataobj) for s in sides}
    first = np.asanyarray(nib.load(str(d / "in" / inputs[0][1])).dataobj)
    if show == "head":
        region = common.unmasked(first, arrays[MAIN])
    else:
        from scipy import ndimage

        mask = np.asanyarray(nib.load(str(finished(run, "mri/brainmask.mgz"))).dataobj) > 0
        region = ndimage.binary_dilation(mask, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    out = "volume"
    for pid, file, name, sub, over in inputs:
        a = np.asanyarray(nib.load(str(d / "in" / file)).dataobj)
        if over:  # the segmentation's white matter drawn over the image
            a = np.isin(a, (2, 41, 77, 251, 252, 253, 254, 255)).astype(np.uint8)
        lo, hi = 0.0, 160.0
        ex.add(exm.Panel(pid, "input", name, sub, {"all": a},
                         overlay={out: {"on": over, "window": [lo, hi]}} if over else None))  # fmt: skip
    for s in sides:
        name, sub = fs.label(PROGRAM, s)
        ex.add(exm.Panel(s.label, "original" if s.who == "original" else "larmorx", name, sub,
                         {out: arrays[s.label]}))  # fmt: skip
    diffs = fs.comparisons(PROGRAM, sides, MAIN)
    base = inputs[0][0]
    diffs.append({"id": f"{MAIN}-{base}", "a": MAIN, "b": base, "kind": "effect",
                  "label": f"{ORIGINAL} − its input", "port": "original", "links": [],
                  "role_label": "the original against its input: what the program changed"})  # fmt: skip
    outputs = [{"id": out, "label": output, "unit": ""}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts([x for x in diffs if x["kind"] != "effect"], same, f"`{output}`", PROGRAM)
    diffs[-1]["verdict"] = None
    m = diffs[-1]["metrics"][out]
    change = np.abs(ex.values(ex.key(MAIN, out)) - ex.values(ex.key(base, out)))
    diffs[-1]["range"] = {out: float(np.percentile(change[change > 0], 99.5))}
    diffs[-1]["reason"] = (
        f"What the normalisation does to this image: {m['differ']:,} of {m['voxels']:,} voxels change, by up to "
        f"{m['max_abs']:g} units of 255."
    )
    wm = _white_matter(run)
    if through:  # a place in the head (scanner mm) the page is about
        at = [int(v) for v in np.rint(np.linalg.inv(grid.affine()) @ [*through, 1])[:3]]
    else:
        at = _start(ex, grid.take(wm) & ex.m, MAIN, base, out, plane)
    ports = [s.label for s in sides if s.who != "original" and s.mode == "fix"]
    default = {
        "output": out,
        "plane": plane,
        "voxel": at,
        "panels": [i[0] for i in inputs] + [MAIN, *ports],
        "diffs": [f"{MAIN}-{base}"] + [f"{p}-{MAIN}" for p in ports],
        "compare": {"a": base, "b": MAIN},
    }
    parts = common.finish(
        ctx, ex, diffs, outputs, default=default, window_panel=MAIN,
        input_windows={i[0]: "zero" for i in inputs if not i[4]},
        caption="the crosshair in the tumour." if through else "the crosshair where the normalisation changed the white matter most in this slice.",
    )  # fmt: skip
    if show == "head":
        for o in parts["outputs"]:
            for w in o["windows"]:
                w["label"] = w["label"].replace("brain", "head")
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    ds = data_of(head_of(run))
    c = _changed(first, arrays[MAIN], wm)
    if through:  # the 10 mm around that place (voxels of 1 mm)
        x, y, z = (np.arange(n) - v for n, v in zip(ex.m.shape, at, strict=True))
        near = x[:, None, None] ** 2 + y[None, :, None] ** 2 + z[None, None, :] ** 2 <= 100
        c["near_before"] = float(ex.values(ex.key(base, out))[near].mean())
        c["near_after"] = float(ex.values(ex.key(MAIN, out))[near].mean())
    sec = fs.seconds(info)
    times = "; ".join(f"{fs.label(PROGRAM, s)[0]} ({s.mode + ', ' if s.who != 'original' else ''}{fs.threads(s.threads)}) {sec[s.label]:.1f}"
                      for s in sides)  # fmt: skip
    lines = {}
    if output != "T2.norm.mgz":
        lines["white-matter"] = _histogram(
            wm, first, arrays, f"on `{inputs[0][1]}` and on `{output}`"
        )
    ok = all(same[x["id"]] for x in diffs if x["kind"] == "main")
    return {
        "id": ex_id,
        "title": title,
        "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {HEADS[head_of(run)]}; "
             + ("the whole head: the scan was defaced before it was published" if show == "head"
                else "shown inside the brain mask, dilated by 2 voxels")},
            {"label": "Step", "text": f"recon-all's step {info['step'].split('-')[0].lstrip('0')} on this head ({info['recording'].replace(head_of(run) + '-', '')} stream), its folder rebuilt as it was before the step"},
            {"label": "Command", "text": f"`{call}`"},
            {"label": "White matter", "text": f"median {c['median_before']:.3g} before and {c['median_after']:.3g} after; the middle half of its {c['voxels']:,} voxels "
             f"spans {c['iqr_before']:.2g} units before and {c['iqr_after']:.2g} after"},
            *(facts or []),
            {"label": "Seconds", "text": f"{times}. FreeSurfer's are recon-all's own run; the ports ran beside other work (load {info['load']:.0f}): a first estimate"},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts,
        "chain": None,
        "metrics_note": f"Δ is A − B in `{output}`'s units (0 to 255), computed over all {int(np.prod(img.shape[:3])):,} voxels of the files, "
        "not only those shown. The records' threshold for both ports: every value FreeSurfer's.",
        "provenance": common.provenance(info, f"{TOOL}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs, [["The original against its input: what the program changed", [f"{MAIN}-{base}"]]]),
        "shows": {
            "text": shows.format(ports="Both ports give" if len(ports) == 2 else "The replica gives", **c).replace(", and Both", ", and both") if ok else "The outputs differ; see the metrics.",
            "verdicts": [
                {"diff": f"{p}-{MAIN}", "port": next(s.who for s in sides if s.label == p),
                 "verdict": next(x["verdict"] for x in diffs if x["id"] == f"{p}-{MAIN}")}
                for p in ports
            ],
        },
        **({"lines": lines} if lines else {}),
    }  # fmt: skip


NU = (
    "nu",
    "nu.mgz",
    "the input: nu.mgz",
    "the head after the correction of its slow brightness changes (1 mm voxels, 0 to 255)",
    "",
)
NORM = (
    "norm",
    "norm.mgz",
    "the input: norm.mgz",
    "the brain, normalised by the atlas's control points before",
    "",
)
ASEG = (
    "aseg",
    "aseg.presurf.mgz",
    "the segmentation's white matter",
    "aseg.presurf.mgz: where the program may place its control points, over norm.mgz",
    "norm",
)
T2IN = (
    "prenorm",
    "T2.prenorm.mgz",
    "the input: T2.prenorm.mgz",
    "the T2-weighted image on the head's grid",
    "",
)
FIRST = "mri_normalize -g 1 -seed 1234 -mprage nu.mgz T1.mgz"
SECOND = (
    "mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz"
)
THIRD = ("mri_normalize -seed 1234 -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg aseg.presurf.mgz -surface rh.white identity.nofile "
         "-surface lh.white identity.nofile T2.prenorm.mgz T2.norm.mgz")  # fmt: skip


def examples(ctx: core.Context) -> tuple[list[dict], list]:
    a = first_call(ctx, "ds000005-sub-01-classic")
    b = second_call(ctx, "ds000005-sub-01-classic")
    g = second_call(ctx, "ds005003-sub-RS001-classic")
    k = first_call(ctx, "ds000228-sub-pixar008-classic")
    t = second_image(ctx, "ds000256-sub-CTS203-classic-t2pial")
    moved = (
        "The white matter's median goes from {median_before:.3g} to {median_after:.3g}; the middle half of its voxels "
        "spans {iqr_after:.2g} units ({iqr_before:.2g} before)."
    )
    exs = [
        example(ctx, "t1-ds000005", a, "ds000005-sub-01-classic", title="recon-all's first call: the whole head of ds000005",
                output="T1.mgz", inputs=[NU], show="head", view="volume", sides=SIDES, plane="coronal", call=FIRST,
                shows="recon-all's first normalisation brings the white matter towards one brightness, 110. " + moved + " {ports} FreeSurfer's `T1.mgz`, every voxel.",
                summary="The program looks for voxels that are surely white matter (the control points), asks for each the factor that makes it 110, "
                "spreads those factors over the head and multiplies. The difference panel *its output − its input* shows what that did here: "
                "where the scan was darker it is brightened more."),
        example(ctx, "brain-ds000005", b, "ds000005-sub-01-classic", title="recon-all's second call: the brain of ds000005, with its segmentation",
                output="brain.mgz", inputs=[NORM, ASEG], show="brain", view="volume", sides=SIDES, plane="coronal", call=SECOND,
                shows="The second normalisation takes its control points from the segmentation's white matter. " + moved + " {ports} FreeSurfer's `brain.mgz`, every voxel.",
                summary="By now recon-all has labelled the brain, so the program no longer guesses where the white matter is. The surfaces of the cortex are "
                "built on this image, so a value that differs here would move them."),
        example(ctx, "brain-ds005003", g, "ds005003-sub-RS001-classic", title="The second call on a brain with a glioma",
                output="brain.mgz", inputs=[NORM, ASEG], show="brain", view="slices", sides=SIDES, plane="axial", call=SECOND,
                shows="FreeSurfer's segmentation has no label for a tumour: it calls this one partly cortex and partly white matter. So the program brightens it as if it were darkened white matter: from "
                "{near_before:.0f} to {near_after:.0f} on average within 10 mm of the crosshair. That is FreeSurfer's behaviour, and {ports} its `brain.mgz`, every voxel.",
                summary="The three slices go through the tumour, a 70 ml frontal glioma. The segmentation's white matter, drawn over the input, shows which part of it the program was told to treat "
                "as white matter.", through=(-24.4, 40.0, 45.0)),
        example(ctx, "t1-ds000228", k, "ds000228-sub-pixar008-classic", title="The first call on a child of three and a half years",
                output="T1.mgz", inputs=[NU], show="head", view="slices", sides=SIDES, plane="coronal", call=FIRST,
                shows="At this age the white matter is still maturing and its contrast is lower. " + moved + " {ports} FreeSurfer's `T1.mgz`, every voxel.",
                summary="The three slices go through the white-matter voxel the normalisation changed most."),
        example(ctx, "t2-ds000256", t, "ds000256-sub-CTS203-classic-t2pial", title="The call on a second image: the T2-weighted scan of a child",
                output="T2.norm.mgz", inputs=[T2IN], show="brain", view="slices", sides=REPLICA_ONLY, plane="coronal", call=THIRD,
                shows="With `-T2pial`, recon-all normalises the T2-weighted image inside the white surfaces before it places the outer one. {ports} FreeSurfer's `T2.norm.mgz`, "
                "every voxel. The clean room does not have `-surface` yet and says so.",
                summary="The control points come from the voxels inside the two hemispheres' white surfaces (`-surface`). Only the replica runs this call today."),
    ]  # fmt: skip
    return exs, [a, b, g, k, t]


# --------------------------------------------------------------------------------- the records


def _load(ctx: core.Context, name: str) -> dict:
    return json.loads(
        fs.repo_file(ctx.repo, f"docs/validation/{name}.json").read_text(encoding="utf-8")
    )


def _source(ctx: core.Context, name: str, rec: dict) -> list[dict]:
    commit = rec.get("larmorx_commit") or rec["environment"]["larmorx_commit"]
    out = []
    text = fs.repo_file(ctx.repo, f"docs/validation/{name}.md").read_text(encoding="utf-8")
    day = rec.get("generated") or re.search(r"\*\*Generated:\*\* (\S+)", text).group(1)
    for ext in ("json", "md"):
        path = f"docs/validation/{name}.{ext}"
        out.append(
            {
                "path": path,
                "sha256": sha256(fs.repo_file(ctx.repo, path)),
                "generated": day,
                "larmorx_commit": commit,
            }
        )
    return out


CATEGORIES = {
    "recon-all": "recon-all's recorded calls",
    "options": "options, volumes and failures",
    "lines": "chosen command lines, in groups",
    "random": "command lines drawn at random",
    "recorded": "recon-all's recorded calls",
}


def clean_cases(ctx: core.Context, rec: dict) -> list[dict]:
    """The comparison suite's cases: each one a group of command lines."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{CLEAN_RECORD}.md").read_text(encoding="utf-8")
    what = dict(re.findall(r"^\| `([^`]+)` \| \w+ \| [^|]+ \| (.+?) \|$", text, re.M))
    out = []
    for r in rec["results"]:
        lines = next(
            (
                re.match(r"(\d+) lines", k)
                for k in r.get("measured", {})
                if re.match(r"\d+ lines", k)
            ),
            None,
        )
        head = head_of(r["case"].removeprefix("calls-"))
        n = f"{lines.group(1)} command lines: " if lines else ""
        ok = r["status"] == "pass"
        example = {"calls-ds000005-sub-01-classic": "t1-ds000005", "calls-ds005003-sub-RS001-classic": "brain-ds005003",
                   "calls-ds000228-sub-pixar008-classic": "t1-ds000228"}.get(r["case"])  # fmt: skip
        case = {
            "id": r["case"], "category": "recon-all" if r["category"] == "recorded" else r["category"],
            "description": n + what.get(r["case"], ""), "command": "",
            "results": {"clean-room": {
                "outcome": r["status"], "verdict": "bit-identical" if ok else "open",
                "checks": f"{r['checks_passed']}/{r['checks_total']}",
                "reason": (f"FreeSurfer's volumes of {head}, every byte, in `reproduce` and in `fix`, on one thread and on four" if r["category"] == "recorded"
                           else "FreeSurfer's exit status, lines and files, every one, in `reproduce`; in `fix` the same but for the corrections it names"),
            }},
        }  # fmt: skip
        if example:
            case["example"] = example
        out.append(case)
    return out


def merged(replica: list[dict], clean: list[dict]) -> list[dict]:
    """The two records' cases, a case both hold on one line."""
    by = {c["id"]: c for c in replica}
    out = list(replica)
    for c in clean:
        if c["id"] in by:
            by[c["id"]]["results"].update(c["results"])
            by[c["id"]].setdefault("example", c.get("example"))
        else:
            out.append(c)
    return out


def implementation(cases: list[dict], impl: str, record: str) -> dict:
    name = impl.replace("-", " ")
    return common.implementation(
        cases, impl, f"{name} against the original: {ORIGINAL} (standard comparison)", name, f"docs/validation/{record}.md",
        "experimental", title=f"Agreement, {name} against the original: FreeSurfer `{PROGRAM}` {fs.VERSION}",
        comparison="standard comparison", port=impl,
    )  # fmt: skip


def speed_chart(rows: list[dict], program: str, note: str) -> dict | None:
    """The speed chart from a replica's record (``speed``: each call's medians a thread count)."""
    rows = [r for r in rows if r.get("clean_room")] or rows
    if not rows:
        return None
    counts = sorted({int(n) for r in rows for n in r["threads"]})
    series, out = [], []
    names = (("official_s", "original", f"FreeSurfer {program} {fs.VERSION}"), ("port_s", "replica", "replica"),
             ("clean_s", "clean-room", "clean room"))  # fmt: skip
    use = [c for c in (1, 4) if c in counts]
    for key, port, name in names:
        for n in use:
            if any(key in r["threads"].get(str(n), {}) for r in rows):
                mark = port if n == 1 else f"{port}-open"
                series.append(
                    {
                        "id": f"{port}|{n}",
                        "label": f"{name}, {fs.threads(n)}",
                        "mark": mark,
                        "port": port,
                    }
                )
    for r in rows:
        s = {f"{port}|{n}": r["threads"][str(n)][key] for key, port, _n in names for n in use
             if key in r["threads"].get(str(n), {})}  # fmt: skip
        best = "clean-room|4" if "clean-room|4" in s else "replica|4"
        out.append(
            {
                "label": r["label"],
                "input": r["label"],
                "seconds": s,
                "speedup": s["original|4"] / s[best],
            }
        )
    axis, ticks = common.ticks_log([v for r in out for v in r["seconds"].values()], " s")
    return {"title": f"Speed, both ports against the original: FreeSurfer `{program}` {fs.VERSION}", "axis": axis, "ticks": ticks,
            "series": series, "rows": out, "note": note.replace("other agents' work", "other work"),
            "caption": "Seconds for the whole program (starting, reading, computing, writing), the median of the runs, on a log scale. The factor is how many times faster "
            "the clean room is than FreeSurfer, both on four threads; without a clean room's time, the replica."}  # fmt: skip


def heads_table(rep: dict, clean: dict) -> dict:
    """recon-all's calls on every recorded head: what the two records hold."""
    rows = []
    by = {r["case"]: r for r in clean["results"]}
    for run in sorted({s["run"] for s in rep["steps"]}):
        steps = [s for s in rep["steps"] if s["run"] == run]
        good = {
            m: sum(s["verdict"] == "reproduced" for s in steps if s["mode"] == m)
            for m in ("reproduce", "fix")
        }
        n = {m: sum(1 for s in steps if s["mode"] == m) for m in ("reproduce", "fix")}
        c = by.get(f"calls-{run}")
        stream = (
            "FreeSurfer 8's stream"
            if run.endswith("-v8")
            else "the classic stream" + (", with a T2" if "t2pial" in run else "")
        )
        rows.append({"head": head_of(run), "sub": stream, "cells": [
            {"v": n["reproduce"], "fmt": "count"},
            {"text": f"{good['reproduce']} of {n['reproduce']}"}, {"text": f"{good['fix']} of {n['fix']}" if n["fix"] else "–"},
            {"text": "every call, both modes" if c and c["status"] == "pass" else "not in its record yet"},
        ], "verdict": "bit-identical" if good["reproduce"] == n["reproduce"] and good["fix"] == n["fix"] else "open"})  # fmt: skip
    cols = [{"label": "Head"}, {"label": "Calls", "num": True}, {"label": "replica, reproduce: FreeSurfer's volume"},
            {"label": "replica, fix: FreeSurfer's volume"}, {"label": "clean room: FreeSurfer's volume"}]  # fmt: skip
    return {"id": "heads", "title": f"recon-all's calls on every recorded head, both ports against the original: FreeSurfer `{PROGRAM}` {fs.VERSION}",
            "columns": cols, "rows": rows,
            "note": "A call counts when the volume it writes holds FreeSurfer's values and header, every byte but the command line the file keeps, and "
            "the exit status is the same."}  # fmt: skip


def export(ctx: core.Context) -> dict:
    rep, clean = _load(ctx, REPLICA_RECORD), _load(ctx, CLEAN_RECORD)
    exs, entries = examples(ctx)
    cs = merged(fs.cases_of(rep, "replica"), clean_cases(ctx, clean))
    return {
        "schema": 1,
        "tool": TOOL,
        "title": PROGRAM,
        "provenance": {
            "exporter": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
            "records": _source(ctx, REPLICA_RECORD, rep) + _source(ctx, CLEAN_RECORD, clean),
            "benchmarks": [],
            "cache": [fcache.provenance(x) for x in entries],
            "command": f"python -m larmorx_validation evidence {TOOL} --site <site>",
        },
        "implementations": [
            implementation(cs, "replica", REPLICA_RECORD),
            implementation(cs, "clean-room", CLEAN_RECORD),
        ],
        "category_labels": CATEGORIES,
        "cases": cs,
        "cases_total": len(cs),
        "tables": [heads_table(rep, clean)],
        "examples": exs,
        "speed": speed_chart(rep.get("speed", []), PROGRAM, rep.get("speed_note", "")),
        "presentation": words.PRESENTATION,
    }
