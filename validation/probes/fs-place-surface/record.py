# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface's validation record from the replica's runs:
``docs/validation/freesurfer-mris-place-surface.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the logs of ``heads.py`` (both modes), of ``prog.py`` (``--golden``, ``--unit``, ``--placed``, ``--step``,
``--defects``), the memory test's printed lines, ``validation/probes/fs-speed/time_steps.py``'s JSON files (its ``--base`` the
clean room) and ``again.py``'s JSON lines (the calls recon-all does not make, on a real head), and writes the record with the commit the runs were made from (a clean one: a record stamped
``-dirty`` is redone).

    python -P validation/probes/fs-place-surface/record.py --heads <reproduce.log> <fix.log> --golden <log> --unit <log> \\
        --placed <log> --step <log> --defects <log> --memory <log> --speed <times.json>... --speed-note "..." --real <lines>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer import record_cases  # noqa: E402

NAME = "freesurfer-mris-place-surface"
GOLDEN = "crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_place_surface_golden.rs"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def log(p: Path) -> list[str]:
    return p.read_text(encoding="utf-8", errors="replace").splitlines()


def cases(p: Path, same: str, differ: str, end: str) -> dict:
    lines = log(p)
    return {
        "same": sum(bool(re.search(same, x)) for x in lines),
        "differ": [x[:120] for x in lines if re.search(differ, x)],
        "passed": end in lines,
    }


def heads(p: Path) -> dict:
    """The replays of one mode: placements (files and standard output) and maps."""
    lines = log(p)
    # (a log may hold several of ``heads.py``'s runs, one after the other)
    ends = [x for x in lines if x.startswith("HEADS-")]
    out: dict = {"passed": bool(ends) and set(ends) == {"HEADS-PASS"}, "differ": []}
    second = r"^(\S+) (\d+) placement: REPRODUCED.* ([\d.]+) s recorded, ([\d.]+) s now.*\(on the (\w+) image\)"
    out["second"] = [
        (f"{m[5]} (step {m[2]} of {m[1]})", m[3], m[4]) for x in lines if (m := re.match(second, x))
    ]
    for kind in ("placement", "map"):
        of = [x for x in lines if f" {kind}: " in x]
        good = [x for x in of if "REPRODUCED;" in x and (kind == "map" or "stream SAME" in x)]
        out[kind] = {"calls": len(of), "same": len(good)}
        out["differ"] += [x[:160] for x in of if x not in good]
    m = re.search(r"^(\w+), (\d+) thread", "\n".join(lines), re.M)
    out["mode"], out["threads"] = (m.group(1), int(m.group(2))) if m else ("?", 0)
    return out


#: recon-all's calls by what they write: what each is.
CALLS = {
    "white.preaparc": "the first white surface",
    "white": "the white surface, with the regions of the cortex known",
    "pial.T1": "the pial surface",
    "pial.T2": "the pial surface placed again on the T2-weighted image",
    "pial.FLAIR": "the pial surface placed again on the FLAIR image",
    "curv": "the white surface's curvature",
    "curv.pial": "the pial surface's curvature",
    "area": "the white surface's areas",
    "area.pial": "the pial surface's areas",
    "thickness": "the cortex's thickness",
}


def steps(logs: list[Path]) -> tuple[list[dict], dict]:
    """Each recorded call of each mode's replay, and what each is: (description, command) by run and place."""
    from larmorx_validation.freesurfer.recording import Recording
    from larmorx_validation.oracle_cache.store import workspace

    out, what = [], {}
    for p in logs:
        text = log(p)
        mode = re.search(r"^(\w+), \d+ thread", "\n".join(text), re.M)[1]
        for x in text:
            m = re.match(r"(\S+) (\d+) (placement|map): (.*)", x)
            if m:
                good = "REPRODUCED;" in m[4] and (m[3] == "map" or "stream SAME" in m[4])
                out.append({"run": m[1], "step": f"{int(m[2]):04d}-mris_place_surface", "mode": mode,
                            "verdict": "reproduced" if good else "different"})  # fmt: skip
    runs = workspace() / "oracles" / "freesurfer-8.2.0" / "runs"
    order = record_cases.kinds(out)
    for run in {s["run"] for s in out}:
        for st in Recording(runs / run).steps:
            place = order.get((run, st.label))
            if place:
                target = Path(st.argv[st.argv.index("--o") + 1] if "--o" in st.argv else st.argv[-1]).name  # fmt: skip
                hemi, _, kind = target.partition(".")
                side = "left" if hemi == "lh" else "right"
                args = [a.removeprefix("../surf/").removeprefix("../label/") for a in st.argv[1:]]
                what[f"{run}/{place}"] = (f"{CALLS.get(kind, kind)}, {side}", record_cases.command("mris_place_surface", args))  # fmt: skip
    return out, what


def case_list(a: argparse.Namespace, recorded: list[dict], what: dict) -> list[dict]:
    """Every comparison, one entry each, for the documentation site."""
    out = record_cases.recorded(recorded, what)
    same = "FreeSurfer's exit status, lines and files, every one, in `reproduce`"
    kinds = (
        ("golden", a.golden, "a call that ends before a placement, or a map, on a small made head"),
        ("placed", a.placed, "a whole placement on a small made head"),
    )

    def add(name: str, k: int, text: str, args: str, outcome: str, why: str) -> None:
        out.append(record_cases.entry(f"options/{name}-{k:03d}", "options", text, f"mris_place_surface {args}", outcome,
                                      "0/1" if outcome == "fail" else "1/1", why))  # fmt: skip

    for name, path, text in kinds:
        for x in log(path):
            if m := re.match(r"case (\d+): exit (\d+) (SAME|DIFF|VARIES)[^:]*: (.*)", x):
                good = m[3] == "SAME"
                add(name, int(m[1]), text, m[4], "fail" if not good else "both-error" if m[2] != "0" else "pass", same if good else "not the same")  # fmt: skip
    for x in log(a.unit):
        if m := re.match(r"unit (\d+): exit (\d+).* runs (SAME|DIFF|VARIES)[^:]*: (.*)", x):
            add("before", int(m[1]), "the surface before each positioning, on a small made head", m[4], "pass" if m[3] == "SAME" else "fail",
                "24 numbers of every vertex as FreeSurfer's program holds them, every one, in `reproduce`")  # fmt: skip
    for k, x in enumerate(y for y in log(a.defects) if re.match(r"(SAME|DIFF) ", y)):
        m = re.match(r"(SAME|DIFF) \((.*?); default (.*?)\): (.*)", x) or re.match(r"(SAME|DIFF) ()()(.*)", x)  # fmt: skip
        end = f"FreeSurfer crashes or reads memory it does not own ({m[2]}): `reproduce` ends the same way; the default: {m[3]}"  # fmt: skip
        add("defect", k, "a call that crashes the original or makes it use memory never written", m[4], "corrected" if m[1] == "SAME" else "fail", end)  # fmt: skip
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--heads", type=Path, nargs="+", required=True)
    for name in ("golden", "unit", "placed", "step", "defects", "memory", "real"):
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--speed", type=Path, nargs="+", required=True, help="time_steps.py's files")
    ap.add_argument(
        "--speed-note", required=True, help="where and beside what the times were taken"
    )
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    a = ap.parse_args(argv)

    test = (REPO / GOLDEN).read_text(encoding="utf-8")
    sums = dict(re.findall(r'const (\w+)_SHA256: &str =\s*"([0-9a-f]{64})"', test))
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"mris_place_surface ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
            "\n".join(log(a.memory)),
        )
    ]
    recorded, what = steps(a.heads)
    speed = record_cases.speed_from(
        a.speed,
        {"1": "the first white surface, left", "5": "the pial surface, left"},
        recorded,
    )
    real = [json.loads(line) for line in log(a.real)]
    replays = [heads(p) for p in a.heads]
    prog = {
        "golden": cases(a.golden, r": exit \d+ SAME", r": exit \d+ (DIFF|VARIES)", "GOLDEN-PASS"),
        "placed": cases(a.placed, r": exit \d+ SAME", r": exit \d+ (DIFF|VARIES)", "PLACED-PASS"),
        "unit": cases(a.unit, r" runs SAME:", r" runs (DIFF|VARIES)", "UNIT-PASS"),
        "step": cases(a.step, r"^step SAME", r"^step DIFF", "STEP-PASS"),
        "defects": cases(a.defects, r"^SAME ", r"^DIFF ", "DEFECTS-PASS"),
    }
    compared = [(r[k]["calls"], r[k]["same"]) for r in replays for k in ("placement", "map")]
    compared += [(p["same"] + len(p["differ"]), p["same"]) for p in prog.values()]
    compared += [(len(real), sum(r["same"] for r in real))]
    rec = {
        "tool": "mris_place_surface",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.5-07 to 3.5-11 (mris_place_surface: complete)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "compared": sum(n for n, _ in compared),
        "pass": sum(n for _, n in compared),
        # (what the generated tables read)
        "summary": {
            "pass": sum(n for _, n in compared),
            "fail": sum(n for n, _ in compared) - sum(n for _, n in compared),
        },
        "recorded_calls": replays,
        "synthetic": prog,
        "other_options_on_a_head": real,
        "golden_sums": sums,
        "memory": memory,
        "steps": recorded,
        "cases": case_list(a, recorded, what),
        "speed": speed,
        "speed_note": a.speed_note,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    g, p, u, s, d = (prog[k] for k in ("golden", "placed", "unit", "step", "defects"))
    n = lambda c: f"{c['same']} of {c['same'] + len(c['differ'])}"  # noqa: E731
    md = [
        "# Validation: FreeSurfer's `mris_place_surface` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-place-surface/record.py` (queue items 3.5-07 "
        "to 3.5-11: the whole program, every option; the lines of a diagnostic vertex are not "
        "compared: the official program cannot be given one here).",
        "",
        f"**{rec['pass']} of {rec['compared']} compared cases are FreeSurfer's**, to the last bit "
        "of every coordinate and value (the messages are compared where a section says so).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (src/mris_place_surface/: the "
        "program, its options, the preprocessing, what must not move, the targets on a second "
        "contrast) on larmorx-freesurfer-deform (the target intensities, the forces, the time "
        "step, the positioning) and larmorx-freesurfer-surf, the larmorx-freesurfer program "
        "(`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_place_surface ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_place_surface).",
        "",
        "## recon-all's calls on the recorded heads",
        "",
        "`heads.py`: every recorded call (`white.preaparc`, `white`, `pial.T1`; the curvature, area and "
        "thickness maps) on six heads in both streams, on the two sessions, the template and the longitudinal run of "
        "ds000114's sub-01, and on ds000256's sub-CTS203, whose "
        "classic recon-all was given its T2w image too (`-T2 ... -T2pial`: `pial.T2` besides, the pial "
        "surface placed on the T2). Each in a copy of its subject as it was before the step; the files "
        "it wrote against the recording's, and a placement's standard output (times and memory aside) "
        "against recon-all's own:",
        "",
    ]
    for r in replays:
        what = "`reproduce`" if r["mode"] == "reproduce" else "the default"
        md.append(
            f"- {what}, {r['threads']} thread{'s' if r['threads'] > 1 else ''}: "
            f"{r['placement']['same']} of {r['placement']['calls']} placements and "
            f"{r['map']['same']} of {r['map']['calls']} maps identical"
            + (f" (different: {'; '.join(r['differ'])})." if r["differ"] else ".")
        )
    for r in replays:
        for where, x, y in r["second"]:
            md.append(
                f"- the pial surface on the {where}, {r['threads']} thread{'s' if r['threads'] > 1 else ''}: "
                f"{x} s in recon-all's own run (4 threads, beside other work), {y} s here."
            )
    md += [
        "",
        "## Every option against the official program",
        "",
        "`prog.py`, on a small synthetic head (a surface of 866 vertices, volumes of 32^3), "
        "`reproduce`:",
        "",
        f"- whole placements (every weight, target, second output and format): {n(p)} identical, "
        "FreeSurfer run 20 times each with one answer when the case was made;",
        f"- calls that end before a placement (the parser, the checks, the maps): {n(g)} identical;",
        f"- the surface before each positioning, 24 numbers of every vertex: {n(u)} identical, "
        "FreeSurfer run 20 times each;",
        f"- the time step alone with random gradients, one by one and at once on 1 and 4 threads: "
        f"{n(s)} identical;",
        f"- calls that crash the official program or make it use memory never written: {n(d)} "
        "end the same way with `reproduce`; by default each ends with a message and status 1, or "
        "goes on where it can.",
        "",
        "## The options recon-all does not use, on a real head",
        "",
        "`real_head.py` and `again.py`: ds000005's left hemisphere (123,004 vertices), 4 threads on "
        "both sides: the surface of FreeSurfer's program, run once per call when the option was "
        "ported, and the one of this commit's replica, compared by their digests. The times are "
        "first estimates: each program's own run beside other work, not side by side. This head has "
        "no T2w or FLAIR image: the ones here are made from its T1 (a real T2w: the seventh head above).",
        "",
        "| Call | Surface | FreeSurfer (s) | larmorx (s) |",
        "|---|---|---|---|",
    ]
    for r in real:
        md.append(
            f"| `{r['options']}` | {'identical' if r['same'] else 'DIFFERENT'} | "
            f"{r['official_s']:.0f} | {r['port_s']:.0f} |"
        )
    md += [
        "",
        "## Golden cases",
        "",
        f"`{GOLDEN}`, on every platform: `reproduce` gives the official program's values "
        f"(`{sums['OFFICIAL'][:16]}...`, `{sums['UNIT'][:16]}...`, `{sums['PLACED'][:16]}...`, the "
        f"time step's `{sums['STEP'][:16]}...`), the default larmorx's own "
        f"(`{sums['FIX'][:16]}...`, `{sums['PLACED_FIX'][:16]}...`).",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (recon-all's pial call, one thread; the rule: at most "
        "10 % above FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    md += [
        f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer "
        f"{m['freesurfer_mib']} MiB."
        for m in memory
    ]
    md += [
        "",
        "## Speed",
        "",
        "`validation/probes/fs-speed/time_steps.py`: recon-all's first white and its pial placement of a left "
        "hemisphere, FreeSurfer, the replica and the clean room in turns in one memory box, the same thread count "
        f"for all. {a.speed_note}",
        "",
        *record_cases.speed_lines(speed),
    ]
    md += [
        "",
        "## Defects",
        "",
        "FS-1140, FS-1235, FS-1464, FS-1478 to FS-1480, FS-1549 to FS-1560 and FS-1860 to FS-1881 "
        "(`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mris-place-surface.md`). The default, which corrects them where the "
        "rules say so and computes with exactly rounded functions, gives FreeSurfer's files on "
        f"{replays[-1]['placement']['same'] + replays[-1]['map']['same']} of "
        f"{replays[-1]['placement']['calls'] + replays[-1]['map']['calls']} recorded calls.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']}): {rec['pass']} of {rec['compared']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
