# SPDX-License-Identifier: Apache-2.0
"""What the evidence pages of FreeSurfer's programs share: the heads they show, a replica's and a clean
room's record read as cases, the charts and tables made of them (:mod:`freesurfer_step` runs the
steps; :mod:`freesurfer_surface` holds the examples on a cortical surface)."""

from __future__ import annotations

import json
import re

from larmorx_validation.evidence import common, core, words
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures.core import sha256

#: The heads shown: what they are; their datasets and licences come from the test data's catalog.
HEADS = {
    "ds000005-sub-01": "an adult, 3 T",
    "ds005003-sub-RS001": "an adult with a glioma",
    "ds004173-sub-603309": "an adult, still",
    "ds000228-sub-pixar008": "a child of three and a half years",
    "ds000256-sub-CTS203": "a child, with a T2-weighted image",
    "ds000114-sub-01": "an adult scanned twice",
    "ds002422-sub-02": "an adult, 1.5 T",
    "ds005454-sub-16": "an adult, multiband",
}


#: The runs of one person's two sessions, in recon-all's longitudinal way.
LONGITUDINAL = {
    "-tp1": ", the first of two sessions",
    "-tp2": ", the second of two sessions",
    "-base": ", the template of both sessions",
    "-long": ", a session from that template",
}


def data_of(head: str) -> dict:
    """A head's dataset, subject and licence, from larmorx-testdata's catalog."""
    from larmorx_validation.evidence.credits import _catalog

    accession, subject = head.split("-", 1)
    licence = _catalog().collections[f"openneuro-{accession}"].licence
    return {"dataset": f"OpenNeuro {accession}", "subject": subject, "licence": licence}


def head_of(run: str) -> str:
    return re.sub(r"-(classic|v8)(-.*)?$", "", run)


def finished(run: str, name: str):
    """A file of the recorded head's finished folder."""
    from larmorx_validation.evidence.common import oracles

    root = oracles() / "freesurfer-8.2.0" / "runs" / run / "subjects"
    return next(p for p in root.glob(f"*/{name}") if "fsaverage" not in str(p))


def seconds(program: str, sides: list, info: dict) -> str:
    """FreeSurfer's own times of the step (recon-all's recorded runs). The ports' runs of an example
    are made beside other work, so they are no comparison: that is the speed chart's, the programs in turns."""
    sec = fs.seconds(info)
    own = [f"{sec[s.label]:.1f} s on {fs.threads(s.threads)}" for s in sides if s.who == "original" and sec[s.label]]  # fmt: skip
    return f"FreeSurfer's {program} took {' and '.join(own)} in recon-all's own run{'s' if len(own) > 1 else ''}. The ports beside it, the programs in turns on one machine: [speed](#speed)"  # fmt: skip


# --------------------------------------------------------------------------------- the records


def load(ctx: core.Context, name: str) -> dict:
    return json.loads(
        fs.repo_file(ctx.repo, f"docs/validation/{name}.json").read_text(encoding="utf-8")
    )


def source(ctx: core.Context, name: str, rec: dict) -> list[dict]:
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


def clean_cases(
    ctx: core.Context, rec: dict, record: str, examples: dict[str, str], what_of_a_head: str
) -> list[dict]:
    """The comparison suite's cases: each one a group of command lines. ``examples``: the cases shown as worked examples;
    ``what_of_a_head``: what of a recorded head's calls was found the same."""
    text = fs.repo_file(ctx.repo, f"docs/validation/{record}.md").read_text(encoding="utf-8")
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
        example = examples.get(r["case"])
        case = {
            "id": r["case"], "category": "recon-all" if r["category"] == "recorded" else r["category"],
            "description": n + what.get(r["case"], ""), "command": "",
            "results": {"clean-room": {
                "outcome": r["status"], "verdict": "bit-identical" if ok else "open",
                "checks": f"{r['checks_passed']}/{r['checks_total']}",
                "reason": (what_of_a_head.format(head=head) if r["category"] == "recorded"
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


def implementation(cases: list[dict], impl: str, record: str, program: str) -> dict:
    name = impl.replace("-", " ")
    return common.implementation(
        cases, impl, f"{name} against the original: {fs.original_name(program)} (standard comparison)", name, f"docs/validation/{record}.md",
        "experimental", title=f"Agreement, {name} against the original: FreeSurfer `{program}` {fs.VERSION}",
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


#: The clean rooms' times over every step of one head's recon-all, nothing else running on the machine
#: (``validation/probes/fs-speed/stream_times.py --long 0``), a file a thread count.
QUIET = "validation/probes/fs-speed/quiet-clean-rooms-2026-12-26-{}-threads.json"
QUIET_RUN = "ds000005-sub-01-classic"


def quiet_table(ctx: core.Context, program: str, rep: dict) -> dict | None:
    """The clean room's times on a quiet machine beside FreeSurfer's own recon-all run, a row a recorded call; ``None`` without
    these files or this program in them."""
    seconds: dict[str, dict[int, tuple[float, float]]] = {}
    for n in (1, 4, 8):
        path = ctx.repo / QUIET.format(n)
        for row in json.loads(path.read_text(encoding="utf-8")) if path.is_file() else []:
            if row["program"] == program and row.get("port") and row.get("exit_ok"):
                seconds.setdefault(row["step"], {})[n] = (row["recorded"], min(row["port"]))
    if not seconds:
        return None
    what = {c["id"].split("/", 1)[1]: c["description"] for c in rep.get("cases", []) if c["id"].startswith(f"{QUIET_RUN}/")}  # fmt: skip

    def text(v: float) -> dict:
        return {"text": f"{v:.0f}" if v >= 100 else f"{v:.1f}" if v >= 10 else f"{v:.2f}"}

    rows = []
    for step, by in sorted(seconds.items()):
        fs1, fs4 = by[1][0], by[4][0]
        rows.append({"head": what.get(step, step).removeprefix("recon-all's ").capitalize().split(":")[0], "sub": f"step {int(step.split('-')[0])}", "cells": [
            text(fs1), text(fs4), *(text(by[n][1]) for n in (1, 4, 8)), {"text": f"{fs4 / by[4][1]:.0f} times"}]})  # fmt: skip
    return {
        "id": "quiet", "title": f"Seconds on a quiet machine, the clean room beside the original: FreeSurfer `{program}` {fs.VERSION}",
        "columns": [{"label": "recon-all's call on ds000005"}, *({"label": x, "num": True} for x in (
            "FreeSurfer, 1 thread", "4 threads", "clean room, 1 thread", "4 threads", "8 threads", "faster, on 4"))],
        "rows": rows,
        "note": "Seconds for the whole program on one machine (16 cores, AMD Ryzen 9 7945HX). The clean room: nothing else running, the better of two runs, 2026-12-26. FreeSurfer: its own runs of recon-all on one thread and on four, which had other runs beside them, so by itself it would be somewhat faster.",
    }  # fmt: skip


#: Every step of one head's recon-all by both programs, one after the other, nothing else running on the machine, on 1, 4 and 8 threads.
BOTH = "validation/investigations/freesurfer-recon-all-times/ds000005-sub-01.csv"
BOTH_DAY = "2026-12-28"


def both_table(ctx: core.Context, program: str, rep: dict) -> dict | None:
    """Both programs' times on a quiet machine, on the same numbers of threads, a row a recorded call; ``None`` without this program in them."""
    import csv

    path = ctx.repo / BOTH
    with path.open(encoding="utf-8", newline="") as fp:
        steps = [r for r in csv.DictReader(fp) if r["program"] == program]
    if not steps:
        return None
    cases = [c for c in rep.get("cases", []) if c["id"].startswith(f"{QUIET_RUN}/")]
    what = {int(c["id"].split("/", 1)[1].split("-")[0]): c["description"] for c in cases}
    rows = []
    for r in steps:
        n = int(r["step"])
        theirs, ours = ({t: float(r[f"{who}_{t}_s"]) for t in (1, 4, 8)} for who in ("freesurfer", "clean_room"))  # fmt: skip
        rows.append({"head": what.get(n, program).removeprefix("recon-all's ").capitalize().split(":")[0], "sub": f"step {n}", "cells": [
            *({"text": f"{v:.0f}" if v >= 100 else f"{v:.1f}"} for v in (*theirs.values(), *ours.values())),
            *({"text": f"{theirs[t] / ours[t]:.0f} times" if ours[t] >= 0.5 else "–"} for t in (1, 8))]})  # fmt: skip
    return {
        "id": "quiet", "title": f"Seconds on a quiet machine, the clean room beside the original: FreeSurfer `{program}` {fs.VERSION}",
        "columns": [{"label": "recon-all's call on ds000005"}, *({"label": x, "num": True} for x in (
            "FreeSurfer, 1 thread", "4 threads", "8 threads", "clean room, 1 thread", "4 threads", "8 threads", "faster, on 1", "on 8"))],
        "rows": rows,
        "note": f"Seconds for the whole program on one machine (16 cores, AMD Ryzen 9 7945HX) with nothing else to do, {BOTH_DAY}: every step once, by FreeSurfer's program and by the clean room (its default mode) from the same files, on 1, 4 and 8 threads. "
        "The times are taken to a tenth of a second, so no factor is given where the clean room needs less than half of one.",
    }  # fmt: skip


def heads_table(
    rep: dict,
    clean: dict | None,
    program: str,
    file: str,
    what: str,
    every: str = "every call, both modes",
) -> dict:
    """recon-all's calls on every recorded head: what the two records hold. ``file``: what a call writes, for the
    columns' heads; ``what``: when a call counts, for the note; ``every``: what the clean room's column says of a head whose case passes. The rows stand behind one line when they all say the same."""
    rows = []
    by = {r["case"]: r for r in clean["results"]} if clean else {}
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
            else "the classic stream"
            + (
                ", with a T2"
                if "t2pial" in run
                else ", FreeSurfer at 1 thread"
                if run.endswith("1thread")
                else next((t for end, t in LONGITUDINAL.items() if run.endswith(end)), "")
            )
        )
        rows.append({"head": head_of(run), "sub": stream, "cells": [
            {"v": n["reproduce"], "fmt": "count"},
            {"text": f"{good['reproduce']} of {n['reproduce']}"}, {"text": f"{good['fix']} of {n['fix']}" if n["fix"] else "–"},
            *([{"text": every if c and c["status"] == "pass" else "not in its record yet"}] if clean else []),
        ], "verdict": "bit-identical" if good["reproduce"] == n["reproduce"] and good["fix"] == n["fix"] else "open"})  # fmt: skip
    cols = [{"label": "Head"}, {"label": "Calls", "num": True}, {"label": f"replica, reproduce: FreeSurfer's {file}"},
            {"label": f"replica, fix: FreeSurfer's {file}"}, *([{"label": f"clean room: FreeSurfer's {file}"}] if clean else [])]  # fmt: skip
    calls = sum(r["cells"][0]["v"] for r in rows)
    alike = all(r["verdict"] == "bit-identical" for r in rows)
    lacking = [r for r in rows if clean and r["cells"][-1]["text"].startswith("not")]
    ports = "both ports" if clean else "the replica"
    line = (
        f"**{calls} calls in {len(rows)} runs of recon-all**: FreeSurfer's {file}, every one, from {ports}"
        + (
            f"; the clean room's record does not hold {len(lacking)} of the runs yet"
            if lacking
            else ""
        )
        + "."
    )
    return {"id": "heads", "title": f"recon-all's calls on every recorded head, {ports} against the original: FreeSurfer `{program}` {fs.VERSION}",
            "columns": cols, "rows": rows, "note": what, **({"fold": line} if alike else {})}  # fmt: skip


def document(ctx: core.Context, tool: str, program: str, *, replica: str, clean: str, cases: list[dict], examples: list[dict], entries: list,
             tables: list[dict], notes: dict | None = None, both: bool = False) -> dict:  # fmt: skip
    """The page's JSON. ``replica`` and ``clean``: the two records' names (no clean room yet: ""); ``both``: the times of
    both programs on the quiet machine (:func:`both_table`) in place of the clean room's beside recon-all's own."""
    rep = load(ctx, replica)
    dated = {
        **rep,
        "larmorx_commit": rep.get("larmorx_commit") or rep["commit"],
        "generated": rep.get("generated") or rep["date"],
    }
    records = source(ctx, replica, dated)
    impls = [implementation(cases, "replica", replica, program)]
    # (an older record's rows have no label: `freesurfer_atlas_space.with_speed` reads them)
    timed = [r for r in rep.get("speed", []) if "label" in r]
    times = both_table if both else quiet_table
    if clean and (quiet := times(ctx, program, rep)):
        tables = [*tables, quiet]
    if clean:
        records += source(ctx, clean, load(ctx, clean))
        impls.append(implementation(cases, "clean-room", clean, program))
    return {
        "schema": 1,
        "tool": tool,
        "title": program,
        "provenance": {
            "exporter": core.tree_hash(ctx.repo, "validation/src/larmorx_validation/evidence"),
            "records": records,
            "benchmarks": [],
            "cache": [fcache.provenance(x) for x in entries],
            "command": f"python -m larmorx_validation evidence {tool} --site <site>",
        },
        "implementations": impls,
        "category_labels": CATEGORIES,
        "cases": cases,
        "cases_total": len(cases),
        "tables": tables,
        "examples": examples,
        "speed": speed_chart(
            [r for r in rep.get("speed", []) if "label" in r], program, rep.get("speed_note", "")
        ),  # fmt: skip
        "presentation": words.PRESENTATION,
        "fold_same": True,
        **(notes or {}),
    }
