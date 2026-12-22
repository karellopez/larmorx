# SPDX-License-Identifier: Apache-2.0
"""The small classic programs' validation record: ``docs/validation/freesurfer-classic-small.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replicas' probe and replay results).

Reads ``check.py``'s log (every case in both modes), ``check.py --golden``'s, the replay tool's reports of
the recorded ``talairach_afd`` steps (``<mode>:<file>...``) and ``time_pair.py``'s JSON of the same call.

    python -P validation/probes/fs-classic-small/record.py --check <log> --golden <log> \\
        --replay reproduce:<report>... --speed <times.json> --commit <sha>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
NAME = "freesurfer-classic-small"
PROGRAMS = {
    "afd": ("talairach_afd", "3.6-11"),
    "mul": ("mri_matrix_multiply", "3.6-12"),
    "tmp": ("fs_temp_dir", "3.6-13"),
    "avi": ("avi2talxfm", "3.6-20"),
    "awk": ("extract_talairach_avi_QA.awk", "3.6-21"),
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", type=Path, required=True)
    ap.add_argument("--golden", type=Path, required=True)
    ap.add_argument("--replay", nargs="+", required=True)
    ap.add_argument("--speed", type=Path, required=True)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    log = a.check.read_text(encoding="utf-8", errors="replace")
    cases: dict[str, dict[str, dict[str, int]]] = {}
    for m in re.finditer(r"^(\w+)-\S+ \[(\w+)\]: (SAME|FIXED|MEMORY|DIFFERS)", log, re.M):
        c = cases.setdefault(PROGRAMS[m[1]][0], {}).setdefault(m[2], {})
        c[m[3]] = c.get(m[3], 0) + 1
    steps = []
    for w in a.replay:
        mode, _, f = w.partition(":")
        for s in json.loads(Path(f).read_text(encoding="utf-8")):
            steps.append(
                {"run": s["run"], "step": s["step"], "mode": mode, "verdict": s["verdict"]}
            )
    g = a.golden.read_text(encoding="utf-8")
    golden = {
        "reproduce": re.search(r"^OFFICIAL_SHA256 (\w+)", g, re.M)[1],
        "fix": re.search(r"^FIX_SHA256 (\w+)", g, re.M)[1],
        "passed": "GOLDEN-PASS" in g,
    }
    t = json.loads(a.speed.read_text(encoding="utf-8"))[0]
    rec = {
        "tools": [p for p, _ in PROGRAMS.values()],
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": ", ".join(q for _, q in PROGRAMS.values()),
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "cases": cases,
        "passed": "CHECK-PASS" in log,
        "recorded_steps": steps,
        "golden": golden,
        "speed_talairach_afd": t,
    }
    out = REPO / "docs" / "validation"
    (out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def row(p: str) -> str:
        r, f = cases[p].get("reproduce", {}), cases[p].get("fix", {})
        cells = [r.get("SAME", 0), r.get("MEMORY", 0), r.get("DIFFERS", 0), f.get("SAME", 0),
                 f.get("FIXED", 0), f.get("MEMORY", 0), f.get("DIFFERS", 0)]  # fmt: skip
        return f"| `{p}` | " + " | ".join(str(c) for c in cells) + " |"

    def seconds(side: str) -> str:
        return f"{statistics.median(t[side]):.3f}"

    ok = sum(s["verdict"] == "reproduced" for s in steps)
    md = [
        "# Validation: the classic stream's small programs (FreeSurfer, replicas)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` "
        "with `validation/probes/fs-classic-small/record.py`.",
        "",
        "`talairach_afd` (queue item 3.6-11), `mri_matrix_multiply` (3.6-12), `fs_temp_dir` (3.6-13), "
        "`avi2talxfm` (3.6-20), `extract_talairach_avi_QA.awk` (3.6-21): "
        "crates-freesurfer/larmorx-freesurfer-classic, the larmorx-freesurfer program.",
        "",
        "## Against FreeSurfer's programs",
        "",
        "`validation/probes/fs-classic-small/check.py` (its README): the exit status, both streams and every "
        "file; the recorded heads' Talairach files and small files made by the probe. `fixed`: different, "
        "with a notice; `memory`: FreeSurfer's answer depends on memory it does not own (FS-1676).",
        "",
        "| program | reproduce: same | memory | different | fix: same | fixed | memory | different |",
        "|---|---|---|---|---|---|---|---|",
        *[row(p) for p, _ in PROGRAMS.values()],
        "",
        "## recon-all's recorded steps",
        "",
        f"`talairach_afd` on the six reference heads (classic stream), both modes: {ok} of {len(steps)} "
        "reproduced. `avi2talxfm` runs inside a recorded step of a program that is not in this package; on "
        "that step's inputs it gives the recorded `talairach.auto.xfm` byte for byte on the six heads.",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-classic/tests/classic_small_golden.rs`: 14 cases on small "
        f"files, on every platform: `reproduce` `{golden['reproduce']}` (FreeSurfer's programs on the same "
        f"inputs), `fix` `{golden['fix']}`.",
        "",
        "## Speed",
        "",
        f"`talairach_afd` on ds000005's transform, one thread (it has no more), medians of "
        f"{len(t['port'])} runs: FreeSurfer {seconds('freesurfer')} s, larmorx {seconds('port')} s. The "
        "others read and write small text files.",
        "",
        "## Defects",
        "",
        "FS-1672 to FS-1680 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-classic-small.md`).",
        "",
    ]  # fmt: skip
    (out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({a.commit})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
