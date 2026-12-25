# SPDX-License-Identifier: Apache-2.0
"""mris_place_surface's validation record from the replica's runs:
``docs/validation/freesurfer-mris-place-surface.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the logs of ``heads.py`` (both modes), of ``prog.py`` (``--golden``, ``--unit``, ``--placed``, ``--step``,
``--defects``), the memory test's printed lines, ``time_place.sh``'s and ``again.py``'s JSON lines (the calls recon-all does
not make, on a real head), and writes the record with the commit the runs were made from (a clean one: a record stamped
``-dirty`` is redone).

    python -P validation/probes/fs-place-surface/record.py --heads <reproduce.log> <fix.log> --golden <log> --unit <log> \\
        --placed <log> --step <log> --defects <log> --memory <log> --speed <log> --real <lines>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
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
    out: dict = {"passed": "HEADS-PASS" in lines, "differ": []}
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


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--heads", type=Path, nargs="+", required=True)
    for name in ("golden", "unit", "placed", "step", "defects", "memory", "speed", "real"):
        ap.add_argument(f"--{name}", type=Path, required=True)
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
    text = "\n".join(log(a.speed))
    loads = [float(x) for x in re.findall(r" load ([\d.]+)$", text, re.M)]
    rounds = len(loads) // 12
    measured = (
        f"{rounds} round{'s' if rounds > 1 else ''}, the machine's load {min(loads):.0f} to {max(loads):.0f}"
        + (": first estimates" if max(loads) > 10 else "")
    )
    speed = [
        {
            "step": int(s),
            "call": "white.preaparc" if k == 0 else "pial",
            "threads": int(t),
            "official_s": float(x),
            "port_s": float(y),
        }
        for k, block in enumerate(re.findall(r"((?:^step .*\n){3})", text + "\n", re.M))
        for s, t, x, y in re.findall(
            r"step (\d+), (\d+) threads: FreeSurfer ([\d.]+) s, larmorx ([\d.]+) s", block
        )
    ]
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
        "speed": speed,
        "speed_same_surfaces": "the same surfaces" in text,
        "speed_measured": measured,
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
        "thickness maps) on six heads in both streams and on a seventh, ds000256's sub-CTS203, whose "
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
        "`time_place.sh`: recon-all's first white and pial placement of ds000005's left hemisphere, "
        "both programs in turn in one memory box, the same thread count on both sides"
        + f"; {measured}"
        + (". Every surface was the same:" if rec["speed_same_surfaces"] else ":"),
        "",
        "| Call | Threads | FreeSurfer (s) | larmorx (s) | Times faster |",
        "|---|---|---|---|---|",
    ]
    md += [
        f"| {s['call']} | {s['threads']} | {s['official_s']} | {s['port_s']} | "
        f"{s['official_s'] / s['port_s']:.1f} |"
        for s in speed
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
