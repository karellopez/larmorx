# SPDX-License-Identifier: Apache-2.0
"""A program's validation record from the replica's runs: ``docs/validation/freesurfer-<program>.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the log of one validation run (``golden.py``, the memory test, the open probe's ``compare.py``, one after the
other), the replay tool's reports (one JSON file per run, a folder per mode) and ``time_steps.py``'s times (or a
file of the same form), and writes the record; ``--cases`` (the probe's ``--json``) lists every comparison for the
documentation site, and ``--times`` (``time_steps.py`` with the clean room as its ``--base``) gives its speed chart. It writes with the commit the runs were made from (a clean one: a
record stamped ``-dirty`` is redone). What is said of the program is in ``records.toml``.

    python -P validation/probes/fs-blackbox-golden/record.py <program> --log <run.log>
        [--replay reproduce:<dir> fix:<dir>] [--speed <timing.json>] --load <text> --commit <sha>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer import record_cases  # noqa: E402


def registrations(heads: list[dict]) -> list[str]:
    """How far fMRIPrep's registrations are from FreeSurfer's (``validation/probes/fs-segreg/heads.py``)."""
    mm = lambda c: "the same" if c["same"] else f"{c['mean_mm']:.4f} / {c['max_mm']:.4f}"  # noqa: E731
    rows = []
    for h in heads:
        spread = [
            max((h[k] for k in h if k.startswith(kind)), key=lambda c: c["mean_mm"]) for kind in ("voxels", "start")
        ]  # fmt: skip
        rows.append(f"| {h['run']} | {h['cost']:.4f} | {mm(h['reproduce'])} | {mm(h['fix'])} | {mm(spread[0])} | {mm(spread[1])} |")  # fmt: skip
    return [
        "## The registrations of real heads",
        "",
        "fMRIPrep's call of `bbregister` (from `mri_coreg`'s LTA, 6 parameters) on a BOLD reference of each head: how far apart two "
        "registrations put the vertices of the white surfaces, mean / largest, in mm (`validation/probes/fs-segreg/heads.py`). The last two "
        "columns are FreeSurfer against itself, the farthest of three draws: one voxel in a thousand moved by a thousandth of the "
        "volume's mean; the first registration moved by 0.01 mm and 0.01 degrees.",
        "",
        "| head | FreeSurfer's cost | `reproduce` | the default | FreeSurfer, voxels moved | FreeSurfer, start moved |",
        "|---|---|---|---|---|---|",
        *rows,
        "",
    ]


def surfaces(heads: list[dict], spread: list[dict]) -> list[str]:
    """How far the surfaces of real heads are from FreeSurfer's (``validation/probes/fs-expand/heads.py``, ``spread.py``)."""

    def cell(c: dict) -> str:
        if c["same surface"] and c["same output"]:
            return "the same"
        return (
            f"{c['moved']} vertices, {c['mean']:.2g} / {c['largest']:.2g}"
            if c["moved"]
            else "the same surface"
        )

    kinds = [k for k in ("reproduce", "fix", "official-threads") if any(k in h for h in heads)]
    title = {
        "reproduce": "`reproduce`",
        "fix": "the default",
        "official-threads": "FreeSurfer on several threads",
    }
    out = [
        "## The surfaces of real heads",
        "",
        "sMRIPrep's call on the recorded heads (`validation/probes/fs-expand/heads.py`): the surface byte for byte but its provenance, and the "
        "standard output but the time and the memory; else the vertices that differ and by how much, mean / largest, in mm.",
        "",
        "| head | vertices | " + " | ".join(title[k] for k in kinds) + " |",
        "|---|---|" + "---|" * len(kinds),
        *(f"| {h['head']} {h['hemi']} | {h['vertices']} | " + " | ".join(cell(h[k]) if k in h else "-" for k in kinds) + " |" for h in heads),
        "",
    ]  # fmt: skip
    if spread:
        out += [
            "FreeSurfer's own spread, a vertex in a thousand of the white and of the pial surface moved by 0.001 mm (`spread.py`, through the replica):",
            "",
            *(f"- {h['head']} {h['hemi']}, {h['draws']} draws: at most {h['moved']} vertices moved, mean {h['mean']:.2g} mm, largest {h['largest']:.2g} mm."
              for h in spread),
            "",
        ]  # fmt: skip
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program")
    ap.add_argument("--log", type=Path, required=True)
    ap.add_argument("--replay", nargs="*", default=[], help="<mode>:<folder of reports>")
    ap.add_argument("--speed", type=Path)
    ap.add_argument(
        "--heads", type=Path, help="fs-segreg/heads.py's distances, or fs-expand/heads.py's"
    )
    ap.add_argument("--spread", type=Path, help="fs-expand/spread.py's distances")
    ap.add_argument("--cases", type=Path, help="the open probe's --json: every line's comparison")
    ap.add_argument(
        "--times",
        type=Path,
        nargs="*",
        default=[],
        help="time_steps.py's files, its --base the clean room",
    )
    ap.add_argument("--times-note", default="", help="where and beside what these were taken")
    ap.add_argument("--load", default="")
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    say = tomllib.loads((HERE / "records.toml").read_text(encoding="utf-8"))[a.program]
    name = "freesurfer-" + a.program.replace("_", "-")
    log = a.log.read_text(encoding="utf-8", errors="replace")
    steps = []
    for w in a.replay:
        mode, _, folder = w.partition(":")
        for f in sorted(Path(folder).glob("*.json")):
            for s in json.loads(f.read_text(encoding="utf-8")):
                steps.append({"run": s["run"], "step": s["step"], "mode": mode, "verdict": s["verdict"],
                              "exit": s["exit"]["replayed"]})  # fmt: skip
    counts: dict[str, dict[str, int]] = {}
    notices: dict[str, int] = {}
    for m in re.finditer(r"^(\S+) \[(reproduce|fix)\]: (SAME|FIXED|DIFFERS|DECIDED)(?: \([\w-]+\))? \(.*?notices \[(.*?)\]\)", log, re.M):  # fmt: skip
        kind = counts.setdefault(m[2], {})
        kind[m[3]] = kind.get(m[3], 0) + 1
        if m[2] == "fix":
            for i in re.findall(r"FS-\d+", m[4]):
                notices[i] = notices.get(i, 0) + 1
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"^\.?(\S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)", log, re.M
        )
    ]
    speed: dict[str, dict[str, dict]] = {}
    for r in json.loads(a.speed.read_text(encoding="utf-8")) if a.speed else []:
        cell = speed.setdefault(
            r["step"] if r["run"] == a.program else f"{r['run']} {r['step']}", {}
        ).setdefault(str(r["threads"]), {})
        cell |= {"runs": len(r["port"]), "official_s": round(statistics.median(r["freesurfer"]), 2),
                 "port_s": round(statistics.median(r["port"]), 2)}  # fmt: skip
    golden = {
        "reproduce": re.search(r"^OFFICIAL_SHA256 (\w+)", log, re.M)[1],
        "fix": re.search(r"^FIX_SHA256 (\w+)", log, re.M)[1],
        "passed": "GOLDEN-PASS" in log,
    }
    rec = {
        "tool": a.program,
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": say["queue"],
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "recorded_steps": steps,
        "open_probe": {"counts": counts, "default_notices": notices, "passed": "COMPARE-PASS" in log},
        "golden": golden,
        "memory": memory,
        "heads": json.loads(a.heads.read_text(encoding="utf-8")) if a.heads else [],
        "spread": json.loads(a.spread.read_text(encoding="utf-8")) if a.spread else [],
        "speed": speed,
        "speed_load": a.load,
    }  # fmt: skip
    if a.cases:
        calls = {str(k): tuple(v) for k, v in say["calls"].items()}
        rec["steps"] = steps
        rec["cases"] = record_cases.recorded(steps, calls)
        rec["cases"] += record_cases.black_box(a.program, json.loads(a.cases.read_text(encoding="utf-8")), say["inputs"])  # fmt: skip
    if a.times:
        rec["speed"] = record_cases.speed_from(a.times, {k: v[0].split(":")[0] for k, v in say["calls"].items()}, steps)  # fmt: skip
        rec["speed_note"] = a.times_note
    out = REPO / "docs" / "validation"
    (out / f"{name}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def reproduced(mode: str) -> str:
        rows = [s for s in steps if s["mode"] == mode]
        return f"{sum(s['verdict'] == 'reproduced' for s in rows)} of {len(rows)}"

    rep, fix = counts.get("reproduce", {}), counts.get("fix", {})
    md = [
        f"# Validation: FreeSurfer's `{a.program}` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` with "
        f"`validation/probes/fs-blackbox-golden/record.py` (queue item {say['queue']}).",
        "",
        f"- **Replica:** crates-freesurfer/{say.get('crate', 'larmorx-freesurfer-cortex')} ({say['where']}`; the larmorx-freesurfer program "
        f"(`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer {a.program} ...`).",
        f"- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/{a.program})"
        + (
            ", and the calls recorded on the FreeSurfer reference heads (classic and v8 streams)."
            if steps
            else "."
        ),
        "",
    ]
    if steps:
        md += [
            "## The recorded steps",
            "",
            f"{say['steps']}, replayed (`larmorx_validation freesurfer-replay`); the files and the exit status compared:",
            "",
            f"- `reproduce`: {reproduced('reproduce')} the same (volumes by their contents: the times and command lines in "
            "them left out).",
            f"- `fix` (the default): {reproduced('fix')}; {say['default']}.",
            "",
        ]
    md += [
        "## The whole program against the official one",
        "",
        f"The open probe `validation/investigations/freesurfer-{say.get('probe_of', a.program).replace('_', '-')}-probe/compare.py` (its README): "
        f"{say['probe']}; the exit status, both streams and every file: `reproduce` {rep.get('SAME', 0)} the same, "
        f"{rep.get('DIFFERS', 0)} different; `fix` {fix.get('SAME', 0)} the same, {fix.get('FIXED', 0)} different with a notice, "
        f"{fix.get('DIFFERS', 0)} without one"
        + (f", {fix['DECIDED']} by a decision" if fix.get("DECIDED") else "") + (" (COMPARE-PASS)." if "COMPARE-PASS" in log else "."),
        "",
        "## Golden cases",
        "",
        f"`crates-freesurfer/{say.get('crate', 'larmorx-freesurfer-cortex')}/tests/{a.program}_golden.rs`: {say['golden']}, on every platform: `reproduce` "
        f"`{golden['reproduce']}` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `{golden['fix']}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`FREESURFER_CORTEX_CASES`, ds000005 sub-01, one thread; the rule: at most 10 % "
        "above FreeSurfer's peak plus 8 MiB)" + (":" if memory else f": {say.get('memory', 'not measured')}."),
        "",
        *[f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer {m['freesurfer_mib']} MiB." for m in memory],
        "",
    ]  # fmt: skip
    if a.times:
        md += ["## Speed", "", f"`validation/probes/fs-speed/time_steps.py`: FreeSurfer, the replica and the clean room. {a.times_note}", "",
               *record_cases.speed_lines(rec["speed"]), ""]  # fmt: skip
    elif speed:
        md += [
            "## Speed",
            "",
            "Both programs alternating in one memory box at the same thread count, medians in seconds (FreeSurfer / "
            f"larmorx, `reproduce`); {a.load}. {say['threads']}",
            "",
            "| call | 1 thread | 4 threads | 8 threads |",
            "|---|---|---|---|",
        ]
        for k, c in speed.items():
            cells = [f"{c[t]['official_s']} / {c[t]['port_s']}" if t in c else "-" for t in ("1", "4", "8")]  # fmt: skip
            md.append(f"| {k} | {' | '.join(cells)} |")
        ratios = []
        for t in ("1", "4", "8"):
            rows = [c[t] for c in speed.values() if t in c]
            if rows:
                x = sum(r["port_s"] for r in rows) / sum(r["official_s"] for r in rows)
                ratios.append(f"{t} thread{'s' if t != '1' else ''} {x:.2f}")
        md += ["", f"larmorx's time as a part of FreeSurfer's, all calls together: {'; '.join(ratios)}.", ""]  # fmt: skip
    if rec["heads"]:
        md += (
            surfaces(rec["heads"], rec["spread"])
            if "hemi" in rec["heads"][0]
            else registrations(rec["heads"])
        )
    md += [
        "## Defects",
        "",
        f"{say['defects']} (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/{say.get('findings', name)}.md`).",
        "",
    ]
    (out / f"{name}.md").write_text("\n".join(md), encoding="utf-8")
    print(out / f"{name}.md")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
