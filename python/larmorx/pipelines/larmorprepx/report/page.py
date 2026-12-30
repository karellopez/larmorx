# SPDX-License-Identifier: Apache-2.0
"""The report as one HTML file: the words and tables here, the images and figures by the scripts of ``assets/``.

What is said (the overview, the facts, where each file comes from, the methods, the messages) is plain HTML, so it is there without
JavaScript, for a screen reader and for a search. The file asks no computer for anything: its own policy forbids it to the browser.
"""

from __future__ import annotations

import html
import json
import re
import shlex
from collections.abc import Mapping, Sequence
from pathlib import Path
from typing import Any

from larmorx.pipelines.larmorprepx.report import private, verdicts
from larmorx.pipelines.larmorprepx.report.folder import File, Folder
from larmorx.pipelines.larmorprepx.report.methods import Text
from larmorx.pipelines.larmorprepx.report.pack import Blobs
from larmorx.pipelines.larmorprepx.report.verdicts import Step

__all__ = ["build"]

_SCRIPTS = ("core.js", "slices.js", "cortex.js", "time.js", "charts.js", "page.js")
#: What the page may do: run its own scripts and styles, nothing else.
POLICY = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; base-uri 'none'; form-action 'none'"
_ICONS = {
    "good": '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M2.5 8.5l3.6 3.7L13.5 4" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
    "look": '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.6L15 14.4H1z" fill="currentColor"/><path d="M8 6v4M8 11.8v.9" stroke="var(--card)" stroke-width="1.7" stroke-linecap="round"/></svg>',
    "none": '<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="2.6" fill="currentColor"/></svg>',
}
_WORDS = {"good": "Good", "look": "Look here", "none": "No limit"}


def e(value: Any) -> str:
    """Text for HTML, with nothing private in it."""
    return html.escape(private.clean(str(value)))


def _strip(step: Step) -> str:
    """Where a number lies among the recorded runs: a line for each of them, the limit dashed, this one as a diamond."""
    values = [*step.others, step.value, *([] if step.limit is None else [step.limit])]
    low, high = min(values), max(values)
    room = (high - low) * 0.04 or 1.0
    low, high = low - room, high + room

    def x(v: float) -> float:
        return round(4 + (v - low) / (high - low) * 162, 1)

    marks = "".join(f'<line class="all" x1="{x(v)}" x2="{x(v)}" y1="7" y2="19"/>' for v in step.others)  # fmt: skip
    limit = "" if step.limit is None else f'<line class="limit" x1="{x(step.limit)}" x2="{x(step.limit)}" y1="1" y2="25"/>'  # fmt: skip
    at = x(step.value)
    about = verdicts.limits()["measures"][step.key]
    scale, digits = about.get("scale", 1), about["digits"]
    said = f"{step.text}; the recorded runs lie from {min(step.others) * scale:.{digits}f} to {max(step.others) * scale:.{digits}f}" if step.others else step.text  # fmt: skip
    if step.limit is not None:
        said += f"; the limit is {step.limit * scale:.{digits}f}"
    return (
        f'<svg class="strip" viewBox="0 0 170 26" role="img" aria-label="{e(said)}"><title>{e(said)}</title><line class="base" x1="0" x2="170" y1="13" y2="13"/>{marks}{limit}'
        f'<path class="own" d="M{at} 5l7 8l-7 8l-7 -8z"/></svg>'
    )


def _again(key: str) -> str:
    """How far a number moves by itself: between fMRIPrep's recordings of the same head."""
    about = verdicts.limits()["measures"][key]
    if "again" not in about:
        return ""
    most = f"{about['again']['most'] * about.get('scale', 1):.{about['digits'] + 1}f}"
    unit = f" {about['unit']}" if about["unit"] else ""
    heads = about["again"]["heads"]
    seen = "in one head" if heads == 1 else f"in {heads} heads"
    return e(f". By processing the same images again it moved by up to {most}{unit} ({seen}).")


def _verdict(step: Step) -> str:
    kind = step.verdict or "none"
    return f'<span class="verdict {kind}">{_ICONS[kind]}{_WORDS[kind]}</span>'


def _facts(rows: Sequence[tuple[str, Any]]) -> str:
    cells = "".join(f"<div><dt>{e(k)}</dt><dd>{e(v)}</dd></div>" for k, v in rows if v not in (None, "", []))  # fmt: skip
    return f'<dl class="facts">{cells}</dl>'


def _more(title: str, *paragraphs: str) -> str:
    """An explanation that is there when it is asked for. ``paragraphs``: HTML of this module's own."""
    return f"<details><summary>{html.escape(title)}</summary>{''.join(f'<p>{p}</p>' for p in paragraphs)}</details>"  # fmt: skip


def _count(n: int, one: str, many: str | None = None) -> str:
    return f"{n} {one if n == 1 else many or one + 's'}"


def _duration(seconds: float) -> str:
    return f"{seconds:.0f} s" if seconds < 90 else f"{seconds / 60:.0f} min" if seconds < 5400 else f"{seconds / 3600:.1f} h"  # fmt: skip


class Page:
    def __init__(self, folder: Folder, doc: dict[str, Any], blobs: Blobs, record: Mapping[str, Any], log: str, text: Text) -> None:  # fmt: skip
        self.folder, self.doc, self.blobs, self.record, self.log, self.text = folder, doc, blobs, record, log, text  # fmt: skip
        self.steps = verdicts.steps(doc)
        self.stages = {s["Folder"]: s for s in record.get("Stages", [])}
        self.links: list[tuple[str, str]] = []

    # -- the parts --------------------------------------------------------------------------------

    def section(self, name: str, title: str, intro: str, body: str, short: str = "") -> str:
        self.links.append((name, short or title))
        return f'<section id="{name}"><h2>{title}</h2>{f"<p class=intro>{intro}</p>" if intro else ""}{body}</section>'  # fmt: skip

    def _who(self) -> str:
        made = (self.folder.dataset.get("GeneratedBy") or [{}])[0]
        return " ".join(str(made[k]) for k in ("Name", "Version") if made.get(k)) or "an unnamed program"  # fmt: skip

    def overview(self) -> str:
        d, r = self.doc, self.record
        runs = [x["name"] for x in d["runs"]]
        tasks: dict[str, int] = {}
        for name in runs:
            task = next((p[5:] for p in name.split("_") if p.startswith("task-")), name)
            tasks[task] = tasks.get(task, 0) + 1
        spaces = [t["name"] for t in d["template"]]
        stages = r.get("Stages", [])
        cortex = None
        if d["surfaces"]:
            here = any(s["Name"] == "reconall" for s in stages)
            cortex = "reconstructed here (recon-all)" if here else "from a FreeSurfer reconstruction that was there" if stages else "from FreeSurfer"  # fmt: skip
        date = re.match(r"(\d{4}-\d\d-\d\d)", self.log)
        most = [s["Memory"] for s in stages if s.get("Memory")]
        images = d["anatomy"]["images"]
        again = any(s.get("ReadFromBefore") for s in stages)  # (some were made by an earlier run)
        rows = [
            ("T1-weighted images", None if images is None else str(len(images))),
            ("Images left out", ", ".join(d["anatomy"]["left_out"] or []) or (None if images is None else "none")),
            ("Functional runs", f"{len(runs)}: " + ", ".join(f"{k} ({v})" for k, v in tasks.items()) if runs else "none"),
            ("Field maps", str(len(d["fieldmaps"])) if d["fieldmaps"] else "none"),
            ("Templates", ", ".join(spaces) or "none"),
            ("Surfaces of the cortex", cortex or "none: the volume alone"),
            ("Processed by", self._who()),
            ("Processed on", date[1] if date else None),
            ("Its steps took" if again else "Time it took", _duration(sum(s["Seconds"] for s in stages) if again else r["Seconds"]) + f" on {_count(r['Threads'], 'processor')}" + (", one after the other" if again else "") if r.get("Seconds") else None),
            ("Most memory", f"{max(most):.1f} GB" if most else None),
        ]  # fmt: skip
        self.links.append(("overview", "Overview"))
        looks = [s for s in self.steps if s.verdict == "look"]
        judged = [s for s in self.steps if s.verdict]
        if looks:
            said = f"{_count(len(looks), 'number lies', 'numbers lie')} beyond a limit: " + ", ".join(s.title.lower() + (f" ({s.of})" if s.of else "") for s in looks) + "."  # fmt: skip
        else:
            said = f"All {len(judged)} numbers with a measured limit are within it." if judged else "No number here has a measured limit."  # fmt: skip
        return (
            f'<header id="overview"><h1>sub-{e(d["label"])}</h1><p class="lede">{e(said)} A number beyond its limit says where to look; it does not say that the data cannot be used.</p>'
            f"{_facts(rows)}</header>{self._errors()}{self._table()}"
        )

    def _errors(self) -> str:
        found = self.folder.crashes()
        wrong = self.record.get("Error")
        if not found and not wrong:
            return ""
        return f'<div class="card"><h3>{_ICONS["look"].replace("<svg", "<svg width=16 height=16 style=vertical-align:-2px;color:var(--look)")} Something failed</h3><p>{e(wrong or "Files of a crash lie in the output.")}</p><p><a href="#messages">What was said</a></p></div>'  # fmt: skip

    def _table(self) -> str:
        whole = [s for s in self.steps if s.of is None]
        rows = "".join(
            f'<tr><th scope="row"><a href="#{s.go["part"]}">{e(s.title)}</a><small>{e(verdicts.limits()["measures"][s.key]["what"])}{_again(s.key)}</small></th>'
            f'<td><span class="value">{e(s.text)}</span></td><td>{_strip(s)}</td><td>{_verdict(s)}</td><td class="says">{e(s.says)}</td></tr>'
            for s in whole
        )  # fmt: skip
        out = f'<h2>Step by step</h2><p class="intro">Each number beside the same number in recorded fMRIPrep runs of public data (the grey lines; the diamond is this participant), and a verdict where its limit was measured (the dashed line).</p>{self._how()}<div class="card scroll"><table class="steps"><thead><tr><th>The anatomy</th><th>Number</th><th>Among the recorded</th><th>Verdict</th><th></th></tr></thead><tbody>{rows}</tbody></table></div>'  # fmt: skip
        if self.doc["runs"]:
            keys = [k for k in ("place", "coverage", "correction", "motion", "steadiness") if any(s.key == k for s in self.steps)]  # fmt: skip
            measures = verdicts.limits()["measures"]
            head = "".join(f"<th>{e(measures[k]['title'])}</th>" for k in keys)
            body = ""
            for i, run in enumerate(self.doc["runs"]):
                cells = ""
                for k in keys:
                    s = next((s for s in self.steps if s.key == k and s.of == run["name"]), None)
                    shown = f"<small>{'moved too little to tell' if k == 'correction' and run.get('fieldmap') else 'not measured' if k != 'correction' else 'no field map'}</small>" if s is None else f'<span class="value">{e(s.text)}</span>{_strip(s)}{_verdict(s)}'  # fmt: skip
                    cells += f'<td data-name="{e(measures[k]["title"])}">{shown}</td>'
                go = html.escape(json.dumps({"run": i, **({"volume": run["worst"]} if "worst" in run else {})}))  # fmt: skip
                marked = f"<small>{len(run.get('marked', []))} of {run['volumes']} volumes marked</small>" if run.get("volumes") else ""  # fmt: skip
                body += f'<tr data-run="{i}"><th scope="row"><a href="#runs" data-go="{go}">{e(run["name"].replace("_", " "))}</a>{marked}</th>{cells}</tr>'
            what = "".join(f"<li><b>{e(measures[k]['title'])}</b>: {e(measures[k]['what'])}.</li>" for k in keys)  # fmt: skip
            out += f'<div class="card scroll"><table class="steps runs"><thead><tr><th>The functional runs</th>{head}</tr></thead><tbody>{body}</tbody></table><details><summary>What each number is</summary><ul>{what}</ul></details></div>'  # fmt: skip
        return out

    def _how(self) -> str:
        found = []
        for about in verdicts.limits()["measures"].values():
            if "found" not in about:
                continue
            good, wrong = about["found"]["good"], about["found"]["wrong"]
            bad = sum(v["count"] for v in wrong.values())
            missed = bad - sum(v["beyond"] for v in wrong.values())
            digits, unit = about["digits"], f" {about['unit']}" if about["unit"] else ""
            kinds = ", ".join(wrong)
            found.append(
                f"<li><b>{e(about['title'])}</b>, {about['limit']:.{digits}f}{unit}: {good['count']} recorded results lie from {good['low']:.{digits}f} to {good['high']:.{digits}f}, {good['beyond'] or 'none'} beyond it; "
                f"of {bad} made wrong ({e(kinds)}), {missed or 'none'} would have been missed.</li>"
            )  # fmt: skip
        return f"<details><summary>Where the limits come from</summary><p>Results of recorded runs were made wrong on purpose, by known amounts, and the limit was put between them and the good ones:</p><ul>{''.join(found)}</ul><p>The other numbers have no limit: how much motion or noise is too much depends on what the data are for. Among the recorded are a child of 3.5 years, a stroke and a glioma, none of 7 tesla.</p></details>"  # fmt: skip

    def anatomy(self) -> str:
        a, m = self.doc["anatomy"], self.doc["measured"]
        t = m.get("tissues_ml", {})
        sizes = " x ".join(str(v) for v in a["voxel"])
        rows = [
            ("Size", " x ".join(str(v) for v in a["size"]) + " voxels"), ("Voxels", f"{sizes} mm"), ("Header", a["header"] or ("nothing to correct" if self.record else None)),
            ("Brain", f"{m['brain_ml']:.0f} ml"), *((words, f"{t[k]:.0f} ml") for k, words in (("GM", "Grey matter"), ("WM", "White matter"), ("CSF", "Fluid")) if k in t),
        ]  # fmt: skip
        surfaces = " and the two surfaces of the cortex" if self.doc["surfaces"] else ""
        return self.section("anatomy", "Anatomy", f"The T1-weighted image after its preparation, with the outline of the brain mask{surfaces}.", '<div class="card"><div id="v-anatomy"></div>' + _more(
            "What to look for", "The dashed line should follow the outside of the brain: no skull or dura inside, no brain outside, at the temporal poles, the cerebellum and the top of the head above all.",
            "The blue line is the border of the white matter, the orange one the outside of the cortex. Both should lie on edges that you see in the image. Thin bridges and a missing gyrus show best when you go through the cuts (Page Up and Page Down on a cut that you have clicked).",
            "The head is shown within 10 mm of the brain. The rest was left out of this file, so that no face can be made from it.",
        ) + f"{_facts(rows)}</div>")  # fmt: skip

    def template(self) -> str:
        if not self.doc["template"]:
            return ""
        return self.section("template", "On the template", "The participant's T1w, laid on the template by the registration, beside the template itself. Drag the bar across, or switch.", '<div class="card"><div id="v-template"></div>' + _more(
            "What to look for", "The ventricles, the outline of the brain, the central sulcus and the cerebellum should go on without a step where the bar divides the two images. Folds of the cortex differ between people, and need not match.",
            "<b>Misfit</b> colours each part of the brain by how far it would have to move (up to 6 mm along each axis) to fit the template best. A lesion or large ventricles leave a true misfit there. The cross starts at the worst place.",
        ) + "</div>")  # fmt: skip

    def surfaces(self) -> str:
        s = self.doc["measured"].get("surfaces")
        if not s:
            return ""
        rows = [
            ("Mean thickness", f"{s['thickness_mm']:.2f} mm" if s["thickness_mm"] else None), ("Area of the white surface", f"{s['area_cm2']:.0f} cm²"), ("Points", f"{s['vertices']:,}"),
            ("Holes that were mended", s["holes"]),
        ]  # fmt: skip
        return self.section("surfaces", "The cortex", "Both halves with every point of their surfaces. Drag to turn; a point that you select is shown in every image.", '<div class="card"><div id="v-cortex"></div>' + _more(
            "What to look for", "The surface should be smooth, without spikes, craters or bridges between folds. A place that looks torn is best judged on the cuts: select it, and go to the anatomy.",
            "<b>Thickness</b> is 1 to 4.5 mm in a healthy adult, thinnest in the floors of the folds and in the visual and sensory cortex. Flat patches of zero mean that the two surfaces touch there. <b>Steadiness</b> is that of the run chosen below: the front and the underside of the temporal lobes are low in most runs, where the air in the head distorts the field.",
        ) + f"{_facts(rows)}</div>")  # fmt: skip

    def fieldmaps(self) -> str:
        if not self.doc["fieldmaps"]:
            return ""
        words = {"PHASEDIFF": "a phase difference", "PHASES": "two phases", "MAPPED": "a measured field", "PEPOLAR": "images of opposite phase encoding", "ANAT": "the T1w (no field map was acquired)"}  # fmt: skip
        rows = "".join(
            f'<tr><th scope="row">{e(f["id"])}</th><td>{e(words.get(f["kind"], f["kind"] or "not said"))}</td><td>{e(", ".join(f["sources"]) or "not said")}</td><td>{e(", ".join(r["name"] for r in self.doc["runs"] if r.get("fieldmap", {}).get("id") == f["id"]) or "no run")}</td>'
            f'<td class="n">{f["numbers"]["low"]:.0f} to {f["numbers"]["high"]:.0f} Hz</td></tr>'
            for f in self.doc["fieldmaps"]
        )  # fmt: skip
        return self.section("fieldmaps", "Field maps", "How far the magnetic field is from even, in Hz, on the field map's own reference image. The echo-planar images are stretched and squeezed by it along the phase encoding.", '<div class="card"><div id="v-fieldmaps"></div>' + _more(
            "What to look for", "The field should change slowly from place to place, with its extremes above the nose and beside the ears. A jump from one voxel to the next, or a patch of another sign, is a mistake in the unwrapping of the phase.",
            "Select a point for its value. What the field did to a run is seen in the run's own part, <i>Before and after the correction</i>.",
        ) + f'<div class="scroll"><table class="plain"><thead><tr><th>Name</th><th>Made from</th><th>Images</th><th>Used for</th><th class="n">98 % of the brain</th></tr></thead><tbody>{rows}</tbody></table></div></div>')  # fmt: skip

    def runs(self) -> str:
        if not self.doc["runs"]:
            return ""
        said = [
            ("place", _more("What to look for", "On the left of the bar is the run, on its right the T1w; the line is the border of the white matter in the T1w. Where the run is dark and bright changes should follow the line, above all at the front, the back and the ventricles.",
                "<b>Before and after the correction</b>: the tissue should move towards the line, most at the front of the brain and beside the ears. <b>Field map and run</b>: the two images of the same head should lie on each other. <b>Where the components come from</b>: the regions of fluid and white matter should hold no grey matter; the voxels of most variance are often vessels and the brain's edge.",
                "<b>Steadiness</b> colours each voxel by its signal over its noise in time (tSNR).")),
            ("decay", _more("What to look for", "At 3 tesla most of the grey matter lies between 30 and 70 ms, at 1.5 tesla higher, at 7 lower. Many voxels near 0, or a heap at the end of the figure, are failed fits. On the image above (<b>T2*</b>) the values are low at the front and beside the ears, where the field is uneven.")),
            ("time", _more("How to read it", "Everything here has one axis, the volumes of the run. Point for the values; click to choose a volume: its image is shown beside. Orange bands are volumes that the table of confounds marks (motion over 0.5 mm or a change over 1.5, unless the run was asked otherwise).",
                "<b>The carpet</b> has a line for every few voxels, group after group, dark below and bright above their own mean, slow drifts taken out. A band across all groups is a change of the whole image: motion, a breath, the scanner. A band in the grey matter alone may be the brain's. Click a line for its place in the head.",
                "<b>The volume</b> shows the change of each voxel from its own mean, in per cent of the brain's mean signal. After motion the brain's edge lights up, on one side in red, on the other in blue; stripes from slice to slice are motion within the volume.")),
            ("components", _more("What it is", "The noise in the fluid, in the white matter, in the voxels of most variance and in the rim around the brain, each described by a few courses over time (CompCor). The curves say how many are needed for a share of that noise. Those that explain the first half are in the table of confounds; of the rim, 24.")),
            ("together", _more("What it is", "How each signal goes with every other (r: 1 together, -1 opposite, 0 not at all), for the twenty that go most with the mean signal of the brain. Two signals that nearly repeat each other add little to a model together. A strong tie between motion and the mean signal means that motion changed the whole image.")),
        ]  # fmt: skip
        templates = "".join(f'<template id="t-{k}">{v}</template>' for k, v in said)
        templates += "".join(f'<template id="run-facts-{i}">{self._run_facts(r)}</template>' for i, r in enumerate(self.doc["runs"]))  # fmt: skip
        return self.section("runs", "Functional runs", "", f'<div id="run-names"></div><div class="card" id="v-runs"></div>{templates}')  # fmt: skip

    def _run_facts(self, run: Mapping[str, Any]) -> str:
        a, n = run["about"], run.get("numbers", {})
        way = a.get("Registration", {})
        echoes = [t for t in a.get("EchoTimes", []) if t]
        turned, moved = way.get("FromFirstStep"), n.get("correction")
        rows = [
            ("Volumes", f"{run.get('volumes') or a.get('Volumes')}, one every {run['repetition']:g} s" if run.get("repetition") else run.get("volumes")),
            ("Voxels", " x ".join(f"{v:g}" for v in run["voxel"]) + " mm, " + " x ".join(str(v) for v in run["size"])),
            ("Orientation of the raw image", a.get("Orientation")),
            ("Phase encoding", f"{a['PhaseEncoding']} ({a['PhaseEncodingDirection']})" if a.get("PhaseEncoding") else None),
            ("Echoes", ", ".join(f"{1000 * t:.3g} ms" for t in echoes) if echoes else None),
            ("Slice times", None if not a else "corrected" if a.get("SliceTimingCorrected") else "not corrected"),
            ("Distortion", f"corrected with {a['FieldMap']}" if a.get("FieldMap") else "corrected" if run.get("fieldmap") else "not corrected: no field map"),
            ("Moved by the correction", f"{moved['moved']:.1f} mm or more in half of the brain, {moved['moved_p95']:.1f} in a twentieth" if moved else None),
            ("Registered to the T1w by", f"{way['Program']}, {way['DegreesOfFreedom']} degrees of freedom" + (f", {turned} mm from its first step" if turned is not None else "") if way.get("Program") else None),
            ("Volumes left out at the start", None if "DummyScans" not in a else str(a["DummyScans"]) + ("" if a["DummyScans"] == a.get("DummyScansFound") else f" (found: {a.get('DummyScansFound')})")),
            ("Header", a.get("HeaderNote") or ("nothing to correct" if a else None)),
            ("T2* of the grey matter", f"{n['t2star_ms']:.0f} ms (median)" if n.get("t2star_ms") else None),
            ("Highest motion between volumes", f"{n['motion']['fd_max']:.2f} mm" if n.get("motion", {}).get("fd_max") is not None else None),
        ]  # fmt: skip
        return _facts(rows)

    # -- where everything comes from --------------------------------------------------------------

    def files(self) -> str:
        groups: dict[str, list[File]] = {"The anatomy": [], "The field maps": []}
        for f in self.folder.files:
            kind = f.path.parent.name
            if kind == "func":
                run = next((r["name"] for r in self.doc["runs"] if set(r["name"].split("_")) <= {f"{k}-{v}" for k, v in f.entities.items()}), "Other functional files")  # fmt: skip
                groups.setdefault(run, []).append(f)
            else:
                groups["The field maps" if kind == "fmap" else "The anatomy"].append(f)
        command = self.record.get("Command")
        out = ""
        if command:
            out += f'<div class="card"><h3>To make all of it again</h3><code class="code">{e(_joined(command))}</code><p class="intro">With the same version the files come out the same, whatever the computer and the number of processors. <code>&lt;dataset&gt;</code> and the like stand for this computer\'s folders.</p></div>'  # fmt: skip
        for name, files in groups.items():
            if not files:
                continue
            again = ""
            if command and name == "The anatomy":
                again = f'<details><summary>To make this part alone</summary><code class="code">{e(_joined([*command, *([] if "--anat-only" in command else ["--anat-only"])]))}</code></details>'  # fmt: skip
            elif (command and name.startswith("task-")) or "_task-" in name:
                task = next(p[5:] for p in name.split("_") if p.startswith("task-"))
                again = f'<details><summary>To make the runs of this task alone</summary><code class="code">{e(_joined([*(command or []), "--task-id", task]))}</code><p>The finished steps of the anatomy are read from the working folder.</p></details>' if command else ""  # fmt: skip
            rows = "".join(self._row(f) for f in files)
            out += f'<div class="card files"><h3>{e(name.replace("_", " "))}</h3><details><summary>{_count(len(files), "file")}</summary><div class="scroll"><table><thead><tr><th>File</th><th>Made by</th><th class="n">Time</th><th class="n">Memory</th><th class="n">Size</th></tr></thead><tbody>{rows}</tbody></table></div></details>{again}</div>'  # fmt: skip
        return self.section("files", "Where each file comes from", "Every file of the output, the programs that made it with their version, the step's options, how long the step took and how much memory it held. <i>Clean room</i> and <i>replica</i> are larmorx's two kinds of reimplementation; a program without either word has one alone.", out, "Files")  # fmt: skip

    def _row(self, f: File) -> str:
        made = (f.about().get("GeneratedBy") or [{}])[0]
        tools = made.get("Tools", [])
        said = ", ".join(t["Name"] + (f" ({t['Port'].replace('-', ' ')})" if t.get("Port") in ("clean-room", "replica") else "") for t in tools)  # fmt: skip
        versions = sorted({f"{t.get('Package')} {t.get('Version')}" for t in tools})
        stage = self.stages.get(made.get("Stage", ""), {})
        seconds, memory = stage.get("Seconds"), stage.get("Memory")
        size = f.path.stat().st_size
        shown = f"{size / 1e6:.1f} MB" if size >= 1e5 else f"{size / 1e3:.1f} kB"
        name = f.path.relative_to(self.folder.root / f"sub-{self.folder.label}").as_posix()
        chosen = ", ".join(f"{k} {_said(v)}" for k, v in stage.get("Options", {}).items())
        said_of = [", ".join(versions), f"step {stage['Name']}" if stage else "", chosen]
        more = "".join(f"<small>{e(s)}</small>" for s in ("; ".join(s for s in said_of[:2] if s), said_of[2]) if s)  # fmt: skip
        return f'<tr><th scope="row">{e(name)}</th><td>{e(said or "not said")}{more}</td><td class="n">{_duration(seconds) if seconds is not None else ""}</td><td class="n">{f"{memory:.1f} GB" if memory else ""}</td><td class="n">{shown}</td></tr>'  # fmt: skip

    def methods(self) -> str:
        parts = "".join((f"<h3>{e(t)}</h3>" if t else "") + f"<p>{e(p)}</p>" for t, p in self.text.parts)  # fmt: skip
        listed = "".join(f"<li>{e(r)}</li>" for r in self.text.references)
        return self.section("methods", "Methods", "For an article: free to be copied as it is." if self.record else "", f'<div class="card methods">{parts}{f"<h3>References</h3><ol>{listed}</ol>" if listed else ""}</div>')  # fmt: skip

    def messages(self) -> str:
        out = ""
        for text in [*self.folder.crashes()]:
            out += f'<h3>What a failure left</h3><code class="code">{e(text[-6000:])}</code>'
        if wrong := self.record.get("Error"):
            out += f"<p>{e(wrong)}</p>"
        lines = [m for m in self.log.splitlines() if re.match(r"\S+ \S+ (WARNING|ERROR) ", m)]
        said = list(dict.fromkeys(line.split(" ", 3)[3] for line in lines))
        out += "<h3>Warnings</h3>" + ("<ul>" + "".join(f"<li>{e(s)}</li>" for s in said) + "</ul>" if said else "<p>None.</p>" if self.record else "<p>This folder holds no messages of larmorprepx.</p>")  # fmt: skip
        if self.doc["left_out"]:
            out += "<h3>What this page could not show</h3><ul>" + "".join(f"<li>{e(s)}</li>" for s in dict.fromkeys(self.doc["left_out"])) + "</ul>"  # fmt: skip
        known = _known(self.log)
        if known:
            mode = self.record.get("UpstreamDefects", {}).get("Mode")
            rows = "".join(f'<tr><th scope="row">{e(k)}</th><td>{e(tool)}</td><td>{e(what)}</td></tr>' for k, (tool, what) in known.items())  # fmt: skip
            out += f'<h3>Known errors of the original programs, {"corrected" if mode == "fix" else "kept as they are"}</h3><p class="intro">Where a program that larmorx follows has an error that changes a result, larmorprepx corrects it unless it is asked not to (<code>--upstream-defects reproduce</code>). These were met in this participant.</p><details><summary>{_count(len(known), "error")}</summary><div class="scroll"><table class="plain"><thead><tr><th>Entry</th><th>Program</th><th>What was done</th></tr></thead><tbody>{rows}</tbody></table></div></details>'  # fmt: skip
        return self.section("messages", "Messages", "", f'<div class="card">{out}</div>')

    # -- the whole --------------------------------------------------------------------------------

    def html(self) -> str:
        parts = [self.overview(), self.anatomy(), self.template(), self.surfaces(), self.fieldmaps(), self.runs(), self.files(), self.methods(), self.messages()]  # fmt: skip
        links = "".join(f'<a href="#{k}">{html.escape(v)}</a>' for k, v in self.links)
        read = lambda n: (Path(__file__).parent / "assets" / n).read_text(encoding="utf-8")  # noqa: E731
        said = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{POLICY}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="larmorprepx {e(self.doc["report"])}">
<title>sub-{e(self.doc["label"])}: larmorprepx's report</title>
<style>{_without_notes(read("report.css"))}</style>
</head>
<body>
<a class="skip" href="#anatomy">To the images</a>
<nav aria-label="Parts of the report"><b>sub-{e(self.doc["label"])}</b><div class="links">{links}</div><button type="button" id="theme" hidden></button></nav>
<main>
{"".join(parts)}
<details class="foot"><summary>By keyboard</summary><p>Tab goes from one control to the next. On a cut: the arrow keys move the cross by 1 mm (with Shift, 5), Page Up and Page Down go to the next cut, S switches between the two images. On the figure over time: the arrow keys go to the next volume (with Shift, ten), Home and End to the first and last, Space plays. On the cortex: the arrow keys turn it.</p></details>
<p class="foot">Made by larmorprepx {e(self.doc["report"])} from the folder of derivatives alone. A pilot: its form may change. This file needs no network and sends nothing anywhere. It names no computer and no person; it holds images of the participant's brain, and is to be handled like them.</p>
</main>
<noscript><style>.card > div:empty::after {{ content: "The images of this part need JavaScript."; color: var(--ink-3); }}</style></noscript>
"""  # fmt: skip
        page = {k: v for k, v in self.doc.items() if k not in ("measured", "left_out")}
        data = private.clean(json.dumps(page, separators=(",", ":"), ensure_ascii=False)).replace("</", "<\\/")  # fmt: skip
        scripts = "\n".join(_without_notes(read(n)) for n in _SCRIPTS)
        private.check(said)
        private.check(data)
        private.check(scripts)
        blobs = "".join(f'<script type="text/plain" id="b-{k}">{v}</script>\n' for k, v in self.blobs.texts.items())  # fmt: skip
        return f'{said}<script type="application/json" id="doc">{data}</script>\n{blobs}<script>{scripts}</script>\n</body>\n</html>\n'


def _without_notes(code: str) -> str:
    """A script or a style without its first note's licence line repeated: the notes stay, one line says whose they are."""
    return code


def _said(value: Any) -> str:
    """An option's value in words."""
    if isinstance(value, bool):
        return "yes" if value else "no"
    return ", ".join(str(v) for v in value) if isinstance(value, list) else str(value)


def _joined(words: Sequence[str]) -> str:
    """A command line; the words that stand for folders (``<dataset>``) are left without quotes."""
    return " ".join(w if re.fullmatch(r"<[a-z]+>(/\S*)?", w) else shlex.quote(w) for w in words)


def _known(log: str) -> dict[str, tuple[str, str]]:
    """The entries of the register that the run's messages name, the program and what was done, each once."""
    out: dict[str, tuple[str, str]] = {}
    for m in re.finditer(r"(?:DEBUG|INFO|WARNING) (?:\S+: )?([A-Z]+-\d+) \(([^)]+(?:\([^)]*\)[^)]*)?)\) (?:corrected|reproduced): (.*?)(?: upstream_defects=.*)?$", log, re.MULTILINE):  # fmt: skip
        out.setdefault(m[1], (m[2], m[3]))
    return dict(sorted(out.items()))


def build(folder: Folder, doc: dict[str, Any], blobs: Blobs, record: Mapping[str, Any], log: str, text: Text) -> tuple[str, list[Step]]:  # fmt: skip
    page = Page(folder, doc, blobs, record, log, text)
    return page.html(), page.steps
