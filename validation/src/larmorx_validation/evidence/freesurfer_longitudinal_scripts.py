# SPDX-License-Identifier: Apache-2.0
"""The scripts at the start of recon-all's longitudinal stream: FreeSurfer 8.2.0's rca-base-init, rca-long-tp-init and longmc, and
make_upright, beside their clean rooms.

The recorded longitudinal head (OpenNeuro ds000114) states no licence, so nothing of its images is shown: numbers alone."""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_scripts as scripts
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, Call, Layer
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache

TOOL = "freesurfer-longitudinal-scripts"
START, UPRIGHT = "rca-long-tp-init", "make_upright"
SCRIPTS = scripts.Group(
    "longitudinal scripts",
    "freesurfer-longitudinal-clean-room",
    replica="freesurfer-longitudinal",
)
RUN = "ds000114-sub-01-classic-long"
PORTS = [
    Side("clean-fix", "clean-room", 4, "fix"),
    Side("clean", "clean-room", 4),
    Side("clean-1", "clean-room", 1),
]


def begun(ctx: core.Context):
    """recon-all's first step of a session from its template: what FreeSurfer's run left, and the clean room's own runs from the same two subjects."""
    from larmorx_validation.parity.freesurfer_longitudinal import begun_from

    kept = next(p for p in (common.oracles() / "freesurfer-8.2.0/runs" / RUN / "subjects").iterdir() if ".long." in p.name)  # fmt: skip
    point, base = kept.name.split(".long.")
    files = {
        "mri/orig.mgz": "the T1-weighted image in the template's space, whole numbers",
        "mri/rawavg.mgz": "the same with the values it was measured with",
        f"mri/brainmask_{base}.mgz": "the template's brain",
        f"mri/aseg_{base}.mgz": "the template's segmentation",
        **{f"surf/{h}.{n}": f"the template's {what}, {side}" for h, side in (("lh", "left"), ("rh", "right")) for n, what in (("orig_white", "inner surface"), ("orig_pial", "outer surface"), ("sphere", "sphere"))},
    }  # fmt: skip

    def go(e: fcache.Entry) -> None:
        for name in files:
            (e.dir / "fs" / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(kept / name, e.dir / "fs" / name)
            e.input(f"fs/{name} (recorded: {RUN})", kept / name)
        for s in PORTS:
            where = Path(os.environ.get("LARMORX_EVIDENCE_WORK") or e.dir / "work") / e.case
            shutil.rmtree(where, ignore_errors=True)
            where.mkdir(parents=True)
            begun_from(kept, where)
            argv, own = fs.command(e.ctx.repo, s, [START, "-long", point, base, "-s", kept.name])
            home = str(clean.installation())
            env = {"PATH": f"{home}/bin:/usr/bin:/bin", "FREESURFER_HOME": home, "SUBJECTS_DIR": str(where), "OMP_NUM_THREADS": str(s.threads), "HOME": str(where), **own}  # fmt: skip
            r = e.run(s.label, argv, env=env, unset=list(os.environ), cwd=where)
            r.env = {k: v for k, v in r.env.items() if k.startswith(("OMP_", "LARMORX_"))}
            for name in files:
                (e.dir / s.label / name).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(where / kept.name / name, e.dir / s.label / name)
            shutil.rmtree(where)
        e.finish(versions=fs.versions(e.ctx.repo, PORTS), step_argv=[START, "-long", point, base, "-s", kept.name], load=os.getloadavg()[0])  # fmt: skip

    entry = fcache.entry(ctx.figures_context(), TOOL, "begun-ds000114", f"{START} on {RUN}: FreeSurfer 8.2.0's own run and LARMORX's clean room", go)  # fmt: skip
    return entry, files, base


def numbers(path: Path) -> np.ndarray:
    return clean.read(path) if path.suffix == ".mgz" else fs.surface(path)[0]


def session(ctx: core.Context) -> tuple[dict, object]:
    """A file a row: how many numbers it holds, and how many of the clean room's are others."""
    entry, files, base = begun(ctx)
    rows = []
    for name, what in files.items():
        own = numbers(entry.dir / "fs" / name)
        differ = [int(np.count_nonzero(numbers(entry.dir / s.label / name) != own)) for s in PORTS]
        rows.append({"head": f"`{name.replace(base, '<template>')}`", "sub": what, "cells": [common.cell(int(own.size), "count"), *(common.cell(d, "count") for d in differ)],
                     "verdict": "open" if any(differ) else "bit-identical"})  # fmt: skip
    return {
        "id": "begun", "title": f"A session begun from its template, the clean room against the original: {fs.original_name(START)}",
        "columns": [{"label": "File"}, {"label": "Numbers in it", "num": True}, {"label": "others: by default", "num": True}, {"label": "with reproduce", "num": True}, {"label": "on 1 thread", "num": True}],
        "rows": rows,
        "note": "One of the two sessions of ds000114's first participant (recon-all's classic stream). A volume's numbers are its voxels, a surface's its coordinates. The dataset states no licence, so its images are not shown. "
        "The record compares the headers, the lists of sessions and every line of `longmc.log` too.",
    }, entry  # fmt: skip


def upright(ctx: core.Context, ex_id: str, run: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    head = run.split("-classic")[0]
    call = Call((UPRIGHT, "norm.mgz", "upright.mgz", "upright.lta"), {"norm.mgz": page.finished(run, "mri/norm.mgz")}, {"upright.mgz": "upright.mgz", "upright.lta": "upright.lta"})  # fmt: skip
    entry = clean.calls(ctx, TOOL, ex_id, f"{UPRIGHT} on {run}: FreeSurfer 8.2.0's script and LARMORX's clean room", call)  # fmt: skip
    lines = (entry.dir / "fs" / "upright.lta").read_text(encoding="utf-8").splitlines()
    at = next(k for k, x in enumerate(lines) if x.split() == ["1", "4", "4"]) + 1
    m = np.array([[float(v) for v in x.split()] for x in lines[at : at + 3]])
    angle = float(np.degrees(np.arccos(np.clip((np.trace(m[:, :3]) - 1) / 2, -1, 1))))
    # (its first lines tell the time, and one names the script's temporary folder by its process's number)
    scripts.same_lines(entry, "upright.lta", lambda b: re.sub(rb"(?m)^#.*\n|(?<=tmp\.make_upright\.)\d+", b"", b))  # fmt: skip
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=UPRIGHT, entry=entry, sides=CALLED, head=head, base=Layer("norm", "norm.mgz", "the input: norm.mgz", "the brain as the head lay in the scanner"), layers=[], out="upright.mgz",
        title=title, summary=summary, shows=shows.format(angle=f"{angle:.1f}"), command=" ".join(call.argv), view="slices", plane="coronal", caption="the crosshair in the middle of the brain.", unit="", labels=False, first="norm",
        facts=[{"label": "The turn", "text": f"{angle:.1f}°, and {np.linalg.norm(m[:, 3]):.1f} mm: half of what lays the head on its mirror image; every line of `upright.lta` is FreeSurfer's"}],
    )  # fmt: skip
    return ex, entry


def export(ctx: core.Context) -> dict:
    ex, one = upright(
        ctx, "upright-ds000005", "ds000005-sub-01-classic", title="A head turned upright",
        summary="A head never lies quite straight in the scanner. The script registers the image to its own left-right mirror image and goes half of the way: there the two halves lie even. This is not one of recon-all's calls on this head.",
        shows="The head turns by {angle}°. Every voxel of the clean room's image is FreeSurfer's.",
    )  # fmt: skip
    table, two = session(ctx)
    doc = clean.document(ctx, TOOL, "rca-base-init, rca-long-tp-init, longmc and make_upright", [SCRIPTS], examples=[ex], entries=[one, two], tables=[table], times=scripts.TIMES)  # fmt: skip
    # (the chart's rows are the scripts' own names)
    timed = [clean.Program(name, SCRIPTS.record) for name in (START, UPRIGHT)]
    title = f"Speed, clean rooms against the original: FreeSurfer {fs.VERSION}"
    return {**doc, "speed": clean.speed(ctx, timed, title, scripts.TIMES)}
