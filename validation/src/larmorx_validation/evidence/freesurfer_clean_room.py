# SPDX-License-Identifier: Apache-2.0
"""What the evidence pages of FreeSurfer's smaller programs share: a page for a group of programs, each with its clean
room (``larmorx``) beside FreeSurfer's own (:mod:`freesurfer_step` runs a recorded step of recon-all, :func:`calls` any other
command on a recorded head's files); the clean rooms' records read as cases, a chart and an explorer a program; first times.

The replicas of these programs (``larmorx-freesurfer``) have records of their own; these pages name them and show
the clean rooms, which larmorx's wheel runs."""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
from collections.abc import Callable, Iterable
from dataclasses import dataclass, replace
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, words
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures.core import sha256

#: FreeSurfer at 4 threads and at 1 (two recorded runs of recon-all), the clean room by default and with ``reproduce``, and on 1 thread.
SIDES = [
    Side("fs", "original", 4),
    Side("fs-1", "original", 1, recording="{}-1thread"),
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]
#: The same where FreeSurfer was recorded on one thread count.
ONE = [s for s in SIDES if s.label != "fs-1"]
#: A command that this page's export runs, both programs on one thread and the clean room on 4 too.
CALLED = [
    Side("fs", "original", 1),
    Side("clean-fix", "clean-room", 1, "fix"),
    Side("clean", "clean-room", 1),
    Side("clean-4", "clean-room", 4),
]
TIMES = "validation/investigations/freesurfer-cleanroom-measures/page_times.json"
REGISTER = "docs/findings/upstream-defects.md"
WM_WINDOW = [0.0, 160.0]


def read(path: Path) -> np.ndarray:
    import nibabel as nib

    return np.asanyarray(nib.load(str(path)).dataobj)


# ------------------------------------------------------------------------------------ the runs


def step(ctx: core.Context, tool: str, case: str, run: str, which: str, sides: list[Side], inputs: dict[str, str], outputs: dict[str, str]):  # fmt: skip
    """A recorded step of recon-all: FreeSurfer's files as its run wrote them, the clean room run on the step's folder."""
    sides = [replace(s, recording=s.recording.format(run)) for s in sides]
    return fcache.entry(ctx.figures_context(), tool, case, f"recon-all's {which.split(':')[0]} call on {run}: FreeSurfer 8.2.0's program and LARMORX's clean room",
                        fs.compute(run, which, sides, inputs, outputs))  # fmt: skip


def installation() -> Path:
    return common.oracles() / "freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"


def recorded_file(run: str, name: str) -> Path:
    """A file of a recorded head's finished folder, by its name in the subject's folder ("mri/norm.mgz"), or by a subject's name before it."""
    root = common.oracles() / "freesurfer-8.2.0/runs" / run / "subjects"
    return root / name if (root / name).is_file() else page.finished(run, name)


@dataclass(frozen=True)
class Call:
    """A command run by every side in a folder of its own that holds copies of ``files`` (name there -> a file); ``outputs``: name on the
    page -> the file it writes there; ``status``: the exit statuses that are its answer."""

    argv: tuple[str, ...]
    files: dict[str, Path]
    outputs: dict[str, str]
    status: tuple[int, ...] = (0,)
    prepare: Callable[[Path], None] | None = None
    folder: str = ""  # where in the folder it is started


#: FreeSurfer's own program with the C library's functions correctly rounded (:func:`rounded`).
ROUNDED = Side("fs-cr", "original", 1, args=(("maths", "correctly rounded"),))


def rounded(work: Path) -> str:
    """``LD_PRELOAD`` of :data:`ROUNDED`: CORE-MATH's functions, and the single-precision angles made of them
    (``rounded_angles.c``), which FreeSurfer's programs ask the C library for."""
    source = (
        Path(__file__).parents[4]
        / "validation/investigations/freesurfer-cleanroom-measures/rounded_angles.c"
    )
    work.mkdir(parents=True, exist_ok=True)
    lib = work / "librounded_angles.so"
    subprocess.run(
        ["gcc", "-O2", "-fno-builtin", "-shared", "-fPIC", "-o", lib, source, "-lm"], check=True
    )
    return f"{lib} {common.oracles() / 'core-math-preload/libcrmath.so'}"


def calls(
    ctx: core.Context, tool: str, case: str, what: str, call: Call, sides: list[Side] | None = None
):
    """The figures-cache entry of a command that no recording holds: both programs run on copies of the files; what each wrote
    on standard output is kept as ``<side>/stdout``."""
    sides = sides or CALLED

    def go(e: fcache.Entry) -> None:
        from larmorx_validation.parity import freesurfer_words

        freesurfer_words.refuse(call.argv)
        repo, home = ctx.repo, installation()
        (e.dir / "in").mkdir(exist_ok=True)
        for name, src in call.files.items():
            e.input(name, src)
        for s in sides:
            where = (
                Path(os.environ.get("LARMORX_EVIDENCE_WORK") or e.dir / "work")
                / case  # (the same name for every side: a program may print it)
            )
            shutil.rmtree(where, ignore_errors=True)
            for name, src in call.files.items():
                (where / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(src, where / name)
            if call.prepare:
                call.prepare(where)
            if s.who == "original":
                argv, own = (
                    list(call.argv),
                    {},
                )  # (by its name alone, found on the PATH: some write it into their files)
            else:
                argv, own = fs.command(repo, s, list(call.argv))
            env = {"PATH": f"{home}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(home), "FS_LICENSE": "/usr/local/freesurfer/license.txt",
                   "SUBJECTS_DIR": str(where), "OMP_NUM_THREADS": str(s.threads), "HOME": str(where), **own}  # fmt: skip
            if s.label == ROUNDED.label:
                env["LD_PRELOAD"] = rounded(e.dir / "maths")
            r = e.run(
                s.label, argv, env=env, unset=list(os.environ), check=False, cwd=where / call.folder
            )
            if r.exit not in call.status:
                raise RuntimeError(f"{case}, {s.label}: status {r.exit}: {r.stderr_tail[-500:]}")
            r.env = {k: v for k, v in r.env.items() if k.startswith(("OMP_", "LARMORX_"))}
            if s.label == ROUNDED.label:
                r.env["LD_PRELOAD"] = "librounded_angles.so libcrmath.so"
            (e.dir / s.label).mkdir(exist_ok=True)
            log = (e.dir / f"{s.label}.log").read_text(encoding="utf-8")
            said = log.split("--- stdout\n", 1)[1].rsplit("\n--- stderr\n", 1)[0]
            (e.dir / s.label / "stdout").write_text(said, encoding="utf-8")
            for name, rel in call.outputs.items():
                shutil.copyfile(where / rel, e.dir / s.label / name)
            if s is sides[0]:
                for name in call.files:
                    (e.dir / "in" / name).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(where / name, e.dir / "in" / name)
            shutil.rmtree(where)
        e.finish(
            versions=fs.versions(repo, sides), step_argv=list(call.argv), load=os.getloadavg()[0]
        )

    return fcache.entry(ctx.figures_context(), tool, case, what, go)


def said(entry, side: str) -> str:
    """What a side wrote on standard output, without what differs between any two runs: the folder before the program's own name
    and the made-up end of a temporary file's."""
    text = (entry.dir / side / "stdout").read_text(encoding="utf-8")
    text = re.sub(r"\S*/freesurfer/8\.2\.0/bin/", "", text)
    return re.sub(r"(/tmp/\w+\.\w+\.)\w{6}\b", r"\1*", text)


def corrected(entry, side: str = "clean-fix") -> list[str]:
    """The defects a side of the clean room says it corrected (``FS-...``)."""
    from larmorx_validation.parity.freesurfer_words import told

    return told(
        (entry.dir / f"{side}.log").read_text(encoding="utf-8").split("\n--- stderr\n", 1)[1]
    )


def judged(table: dict) -> dict:
    """A table whose rows' verdicts can be read: in the last cell before its words ("the same" says no more than the verdict does), or
    in a column of their own behind a number. A row without a head goes on with the row above and does not repeat its verdict."""
    if table.get("judged") or not any(r.get("verdict") for r in table["rows"]):
        return table
    table["judged"] = True
    behind = bool(table["columns"][-1].get("num"))
    if behind:
        table["columns"].append({"label": "Verdict"})
    last = None
    for r in table["rows"]:
        verdict, r["head"] = r.get("verdict"), r["head"] or ""
        words = "" if behind else r["cells"].pop().get("text", "")
        if verdict and (r["head"] or verdict != last):
            r["cells"].append({"verdict": verdict, **({} if words in ("", "the same") else {"text": words})})  # fmt: skip
        else:
            r["cells"].append({"text": words})
        last = verdict
    return table


def seconds(program: str, sides: list[Side], info: dict) -> str:
    sec = fs.seconds(info)
    own = [
        f"{sec[s.label]:.1f} s on {fs.threads(s.threads)}"
        for s in sides
        if s.who == "original" and s.label != ROUNDED.label and sec.get(s.label)
    ]
    if not own:
        return "Both programs beside each other: [speed](#speed)"
    where = (
        "in recon-all's own run"
        if "recording" in info
        else "here, on a machine busy with other work"
    )
    return f"FreeSurfer's {program} took {' and '.join(own)} {where}{'s' if len(own) > 1 and 'recording' in info else ''}. Both programs in turns: [speed](#speed)"  # fmt: skip


def step_facts(info: dict, head: str) -> dict:
    """The facts' line on where a call comes from."""
    if "recording" not in info:
        return {
            "label": "Call",
            "text": "not one of recon-all's: run for this page on a recorded head's files",
        }
    n = info["step"].split("-")[0].lstrip("0")
    stream = info["recording"].replace(head + "-", "")
    return {"label": "Step", "text": f"recon-all's step {n} on this head ({stream} stream), its folder rebuilt as it was before the step"}  # fmt: skip


# --------------------------------------------------------------------- examples on volumes of labels


def colour_table(values: Iterable[int]) -> dict[str, list]:
    """FreeSurfer's own colours and names of these labels (FreeSurferColorLUT.txt), 0 left out."""
    want, out = {int(v) for v in values} - {0}, {}
    for line in (
        (installation() / "FreeSurferColorLUT.txt")
        .read_text(encoding="utf-8", errors="replace")
        .splitlines()
    ):
        w = line.split()
        if len(w) >= 5 and w[0].isdigit() and int(w[0]) in want:
            out[w[0]] = [int(w[2]), int(w[3]), int(w[4]), w[1]]
    return out


@dataclass(frozen=True)
class Layer:
    """An input of an example on volumes: a file of the entry's ``in``, how it is called, and whether it holds labels."""

    id: str
    file: str
    label: str
    sub: str
    labels: bool = False


def volumes(ctx: core.Context, *, ex_id: str, tool: str, program: str, entry, sides: list[Side], head: str, base: Layer, layers: list[Layer], out: str,
            title: str, summary: str, shows: str, command: str, view: str, plane: str, caption: str, facts: list[dict], unit: str, labels: bool = True,
            at: Callable | None = None, region: np.ndarray | None = None, first: str = "", colors: dict | None = None, zoom: float = 0,
            verdict: Callable | None = None, tables: list | None = None, plain: int = 0, where: dict | None = None) -> dict:  # fmt: skip
    """An example whose output is a volume (of labels, drawn over ``base`` in FreeSurfer's colours; else of numbers). ``at``: the crosshair, from
    the shown arrays (``fs``, the inputs' ids); ``verdict``: the reasons where a comparison is not the same, else every one must be;
    ``plain``: the label that says of a voxel that nothing is the matter with it; ``where``: the facts' line on the call."""
    import nibabel as nib
    from scipy import ndimage

    from larmorx_validation.evidence import example as exm

    info, d = entry.info(), entry.dir
    img = nib.load(str(d / sides[0].label / out))
    arrays = {s.label: read(d / s.label / out) for s in sides}
    inputs = {x.id: read(d / "in" / x.file) for x in (base, *layers)}
    if region is None:
        region = ndimage.binary_dilation(inputs[base.id] > 0, iterations=2)
    grid = core.Grid.around(img, region)
    ex = exm.Example(ctx, grid, region, view=view)
    key = "volume"
    found = (
        np.unique(
            np.concatenate(
                [
                    np.unique(v)
                    for v in (*arrays.values(), *(inputs[x.id] for x in layers if x.labels))
                ]
            )
        )
        if labels
        else []
    )
    over = {key: {"on": base.id, "window": WM_WINDOW, "colors": colors or colour_table(found), **({"plain": plain} if plain else {})}} if labels else None  # fmt: skip
    ex.add(exm.Panel(base.id, "input", base.label, base.sub, {"all": inputs[base.id]}))
    for x in layers:
        ex.add(
            exm.Panel(
                x.id,
                "input",
                x.label,
                x.sub,
                {key if x.labels else "all": inputs[x.id]},
                overlay=over if x.labels else None,
            )
        )
    for s in sides:
        name, sub = fs.label(program, s)
        ex.add(
            exm.Panel(
                s.label,
                "original" if s.who == "original" else "larmorx",
                name,
                sub,
                {key: arrays[s.label]},
                overlay=over,
            )
        )
    diffs = fs.comparisons(program, sides, sides[0].label)
    outputs = [{"id": key, "label": out, "unit": unit}]
    common.compare_all(ex, diffs, outputs)
    same = common.identical(diffs)
    fs.exact_verdicts(diffs, same, f"`{out}`", program)
    if verdict:
        for x in diffs:
            if not same[x["id"]] and x["kind"] != "variability":
                x.update(verdict(x))
    shown = {k: grid.take(v) for k, v in {**inputs, **arrays}.items()}
    spot = at(shown) if at else common.centre_view(ex, plane)[0]
    default = {"output": key, "plane": plane, "voxel": [int(v) for v in spot], "panels": [base.id, *(x.id for x in layers), sides[0].label, "clean-fix"],
               "diffs": ["clean-fix-fs"], "compare": {"a": first or sides[0].label, "b": "clean-fix"}, **({"zoom": zoom} if zoom else {})}  # fmt: skip
    parts = common.finish(ctx, ex, diffs, outputs, default=default, window_panel=sides[0].label, input_windows={base.id: "zero"}, caption=caption)  # fmt: skip
    for p in parts["panels"]:
        side = next((s for s in sides if s.label == p["id"]), None)
        p["port"] = side.who if side else "input"
    by = {x["id"]: x for x in diffs}
    ds = page.data_of(head)
    good = all(
        x["verdict"] in ("bit-identical", "d13", "identical-cr")
        for x in diffs
        if x["kind"] == "main"
    )
    return {
        "id": ex_id, "title": title, "summary": summary,
        "facts": [
            {"label": "Data", "text": f"{ds['dataset']}, {ds['subject']} ({ds['licence']}): {page.HEADS[head]}; shown inside the brain"},
            where or step_facts(info, head),
            {"label": "Command", "text": f"`{command}`"},
            *facts,
            {"label": "Seconds", "text": seconds(program, sides, info)},
            {"label": "Programs", "text": "; ".join(info["versions"].values())},
            {"label": "Grid", "text": common.describe_grid(img, grid.shape).replace(" around the brain", "")},
        ],
        **parts, "chain": None,
        "metrics_note": f"Δ is A − B {'in label numbers (no size, only another label)' if labels else 'in the units of the file'}, computed over all {int(np.prod(img.shape)):,} voxels of `{out}`, not only those shown. "
        "The record's threshold: every voxel FreeSurfer's with `reproduce`.",
        "provenance": common.provenance(info, f"{tool}/{entry.case}", [ds]),
        "order": fs.order(parts["panels"], diffs),
        "shows": {"text": shows if good else "The outputs differ; see the metrics.", "verdicts": [{"diff": "clean-fix-fs", "port": "clean-room", "verdict": by["clean-fix-fs"]["verdict"]}]},
        **({"tables": tables} if tables else {}),
    }  # fmt: skip


def most(mask: np.ndarray, plane: str, middle: float | None = None) -> list[int]:
    """In the slice of ``plane`` with the most of ``mask`` (``middle``: in the slice at that part of the way through the brain), the mask's voxel farthest
    from its edge."""
    from scipy import ndimage

    from larmorx_validation.evidence.example import PLANE_AXES

    s = PLANE_AXES[plane][0]
    if middle is None:
        k = int(np.argmax(mask.sum(axis=tuple(i for i in range(3) if i != s))))
    else:
        k = round(middle * (mask.shape[s] - 1))
    depth = ndimage.distance_transform_edt(np.take(mask, k, axis=s))
    at = [int(v) for v in np.unravel_index(int(np.argmax(depth)), depth.shape)]
    at.insert(s, k)
    return at


# ----------------------------------------------------------------------------------- the records


@dataclass(frozen=True)
class Program:
    """A program of a page: its record, and how the record's cases of it begin when it holds several programs'."""

    name: str
    record: str
    spec: str = ""
    prefix: str = ""
    replica: str = ""  # the replica's record

    @property
    def id(self) -> str:
        return self.name.replace("_", "-").replace(".", "-")


CATEGORIES = {
    "recon-all": "recon-all's recorded calls",
    "options": "whole volumes and surfaces",
    "lines": "chosen command lines, in groups",
    "random": "command lines drawn at random",
}


def cases_of(ctx: core.Context, p: Program, shown: dict[str, str]) -> list[dict]:
    rec = page.load(ctx, p.record)
    if p.prefix:
        rec = {**rec, "results": [r for r in rec["results"] if re.match(re.escape(p.name) + r"(-| on a head)", r["case"])]}  # fmt: skip
    out = page.clean_cases(ctx, rec, p.record, {}, "FreeSurfer's files, lines and exit status of every call on {head}, in `reproduce`; in `fix` the same but for what the page names")  # fmt: skip
    for c in out:
        c["results"] = {p.id: c["results"].pop("clean-room")}
        c["results"][p.id]["reason"] = (
            c["results"][p.id]["reason"].replace("calls-", "").replace(f"{p.name}-recorded-", "")
        )
        c["description"] = re.sub(
            rf"^((?:\d+ command lines: )?){re.escape(p.name)}(?: on a head)?: ",
            r"\1",
            c["description"],
        )
        c["description"] = re.sub(r"^(\d+) command lines: \1 lines drawn", r"\1 command lines drawn", c["description"])  # fmt: skip
        if c["id"].split("-ds0")[0] in ("calls", "recorded", "whole", f"{p.name}-recorded"):
            c["category"] = "recon-all"
        if c["id"] in shown:
            c["example"] = shown[c["id"]]
        c["id"] = f"{p.id}/{c['id'].removeprefix(p.name + '-')}"
    return out


def implementation(cases: list[dict], p: Program) -> dict:
    return common.implementation(
        cases, p.id, f"clean room against the original: {fs.original_name(p.name)} (standard comparison)", f"clean room: {p.name}", f"docs/validation/{p.record}.md",
        "experimental", title=f"Agreement, clean room against the original: FreeSurfer `{p.name}` {fs.VERSION}", comparison="standard comparison", port="clean-room", program=p.name,
    )  # fmt: skip


def speed(ctx: core.Context, programs: list[Program], title: str, times: str = TIMES) -> dict | None:  # fmt: skip
    """First times (``page_times.py`` in the clean room's investigations; ``times``: the file it wrote): both programs in turns, whole
    programs, the least of the rounds."""
    path = ctx.repo / times
    if not path.is_file():
        return None
    data = json.loads(path.read_text(encoding="utf-8"))
    names = {p.name for p in programs}
    rows = [r for r in data["calls"] if r["program"] in names]
    if not rows:
        return None
    series = [{"id": f"{port}|{n}", "label": f"{name}, {fs.threads(n)}", "mark": port if n == 1 else f"{port}-open", "port": port}
              for port, name in (("original", f"FreeSurfer {fs.VERSION}"), ("clean-room", "clean room")) for n in (1, 4)]  # fmt: skip
    out = []
    for r in rows:
        s = {f"original|{n}": r["seconds"][str(n)]["original"] for n in (1, 4)} | {f"clean-room|{n}": r["seconds"][str(n)]["clean-room"] for n in (1, 4)}  # fmt: skip
        out.append({"label": f"{r['program']}: {r['label']}", "input": r["label"], "seconds": s, "speedup": s["original|4"] / s["clean-room|4"]})  # fmt: skip
    axis, ticks = common.ticks_log([v for r in out for v in r["seconds"].values()], " s")
    return {"title": title, "axis": axis, "ticks": ticks, "series": series, "rows": out,
            "note": f"{data['date']}, "
            + ("on a machine with nothing else to do" if data["quiet"] else f"first times, on a machine busy with other work (32 threads, load {data['load']}); times on a quiet machine replace them")
            + f". The two programs in turns, the least of {data['rounds']} runs each; FreeSurfer's one run where it takes more than half a minute.",
            "caption": "Seconds for the whole program (starting, reading, computing, writing), on a log scale. The factor is how many times faster the clean room is than FreeSurfer, both on four threads."}  # fmt: skip


def document(ctx: core.Context, tool: str, title: str, programs: list[Program], *, examples: list[dict], entries: list, tables: list[dict],
             shown: dict[str, dict[str, str]] | None = None, times: str = TIMES) -> dict:  # fmt: skip
    """The page's JSON. ``shown``: program -> a case of its record -> the example that shows it; ``times``: where its first times stand."""
    cases, impls, records, seen = [], [], [], set()
    for p in programs:
        mine = cases_of(ctx, p, (shown or {}).get(p.name, {}))
        cases += mine
        impls.append(implementation(mine, p))
        if p.record not in seen:
            seen.add(p.record)
            records += page.source(ctx, p.record, page.load(ctx, p.record))
    for t in (*tables, *(t for e in examples for t in e.get("tables") or [])):
        judged(t)
    timed = ctx.repo / times
    return {
        "schema": 1, "tool": tool, "title": title,
        "provenance": {
            "exporter": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
            "records": records,
            "benchmarks": [{"path": times, "sha256": sha256(timed)}] if timed.is_file() else [],
            "cache": [fcache.provenance(x) for x in entries],
            "command": f"python -m larmorx_validation evidence {tool} --site <site>",
        },
        "implementations": impls, "category_labels": CATEGORIES, "cases": cases, "cases_total": len(cases), "tables": tables, "examples": examples,
        "speed": speed(ctx, programs, f"Speed, clean rooms against the original: FreeSurfer {fs.VERSION}", times),
        "presentation": words.PRESENTATION, "fold_same": True,
    }  # fmt: skip


# ----------------------------------------------------------------------- examples on a hemisphere


@dataclass(frozen=True)
class Mesh:
    """A recorded head's hemisphere for an example: its white surface (folded) and its inflated one."""

    run: str
    hemi: str
    faces: np.ndarray
    white: np.ndarray
    inflated: np.ndarray
    folds: np.ndarray

    def surface(self, ctx: core.Context):
        """The example's surface, with its two shapes."""
        from larmorx_validation.evidence import surface

        sf = surface.Surface(ctx, self.hemi, self.faces)
        sf.shape("inflated", "Inflated", self.inflated)
        sf.shape("white", "Folded", self.white)
        return sf

    def fold(self, sf) -> None:
        """The last paint: the folds."""
        sf.paint("folds", "Folds", self.folds, float(np.percentile(np.abs(self.folds), 90)), "folds", "mm",
                 "how far each vertex of the folded surface lies below its neighbours, computed here, valleys dark")  # fmt: skip


def mesh(run: str, hemi: str) -> Mesh:
    from larmorx_validation.evidence import surface

    white, faces = fs.surface(page.finished(run, f"surf/{hemi}.white"))
    inflated, other = fs.surface(page.finished(run, f"surf/{hemi}.inflated"))
    if not np.array_equal(faces, other):
        raise ValueError(f"{run}: another mesh")
    return Mesh(run, hemi, faces, white, inflated, surface.bends(white, faces))


def facing(m: Mesh, wanted: np.ndarray, side: str = "lateral") -> int:
    """The vertex of ``wanted`` (a mask, or how much one is wanted) that looks at the reader from the inflated surface's ``side``."""
    from larmorx_validation.evidence import surface

    towards = surface.normals(m.inflated, m.faces) @ surface.camera(m.hemi, side)[2]
    return int(np.argmax(np.where(wanted != 0, towards * np.abs(wanted.astype(np.float64)), -2.0)))
