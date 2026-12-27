# SPDX-License-Identifier: Apache-2.0
"""mris_smooth's validation record from the replica's runs: ``docs/validation/freesurfer-mris-smooth.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the open probe's log (``validation/investigations/freesurfer-mris-smooth-probe/compare.py
--heads``: one line per case and mode), the closed probe's log (``check.py``: one line per case),
the replay tool's reports of the recorded steps (``larmorx_validation freesurfer-replay run --json``,
one file per run and mode: only their verdicts and exit statuses are kept, never their paths), the
golden values, the memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines) and the
speed JSON of ``validation/probes/fs-speed/time_steps.py`` (each step's runs on both sides), and
writes the record with the commit the runs were made from (a clean one: a record stamped ``-dirty``
is redone).

    python -P validation/probes/fs-smooth/record.py --open <compare.log> --check <check.log> \\
        --replay reproduce:<dir> fix:<dir> --memory <memory.log> --speed <time.json> \\
        --golden <official sha> --golden-fix <sha> [--commit <sha>] [--measured <text>]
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
sys.path.insert(0, str(HERE))

import check as probe  # noqa: E402
from larmorx_validation.freesurfer import record_cases  # noqa: E402

NAME = "freesurfer-mris-smooth"
FIRST = (
    "recon-all's first call: the surface as it was cut out of the voxels",
    "mris_smooth -nw -seed 1234 ?h.orig.nofix ?h.smoothwm.nofix",
)
SECOND = (
    "recon-all's second call: the white surface, smoothed a little",
    "mris_smooth -n 3 -nw -seed 1234 ?h.white.preaparc ?h.smoothwm",
)
#: recon-all's four calls a run, in its order: what they do, the command
CALLS = {"1": FIRST, "2": FIRST, "3": SECOND, "4": SECOND}
LABELS = {"1": "the first call, left", "2": "the first call, right", "3": "the second call, left", "4": "the second call, right"}  # fmt: skip


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def replays(mode: str, d: Path) -> list[dict]:
    rows = []
    for f in sorted(d.glob("*.json")):
        for step in json.loads(f.read_text(encoding="utf-8")):
            rows.append(
                {
                    "run": step["run"],
                    "step": step["step"],
                    "mode": mode,
                    "verdict": step["verdict"],
                    "exit": step["exit"]["replayed"],
                }
            )
    return rows


def open_probe(log: Path) -> dict:
    counts: dict[str, dict[str, int]] = {}
    cases = set()
    passed = False
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.match(r"^(\S+) \[(reproduce|fix)\]: (SAME|FIXED|DIFFERS|candidate only)", line)
        if m:
            cases.add(m.group(1))
            c = counts.setdefault(m.group(2), {})
            c[m.group(3)] = c.get(m.group(3), 0) + 1
        passed = passed or line.strip() == "COMPARE-PASS"
    return {"cases": len(cases), "modes": counts, "passed": passed}


def check_probe(log: Path) -> dict:
    same = only = differ = 0
    passed = False
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        if re.match(r"^\S+: SAME", line):
            same += 1
        elif re.match(r"^\S+: port only", line):
            only += 1
        elif re.match(r"^\S+: DIFFERS", line):
            differ += 1
        passed = passed or line.strip() == "CHECK-PASS"
    return {"same": same, "port_only": only, "differ": differ, "passed": passed}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--open", type=Path, required=True)
    ap.add_argument("--check", type=Path, required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", type=Path, nargs="+", required=True)
    ap.add_argument("--speed-note", default="", help="where and beside what the times were taken")
    ap.add_argument("--threads", type=int, default=1, help="the replays' threads")
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument(
        "--measured",
        default="",
        help="where the memory and speed figures were measured, when not at the record's commit",
    )
    a = ap.parse_args(argv)
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    mem = re.findall(
        r"mris_smooth ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    rec = {
        "tool": "mris_smooth",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.4-15 (mris_smooth, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "open_probe": open_probe(a.open),
        "check_probe": check_probe(a.check),
        "recorded_steps": steps,
        "golden": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "speed": record_cases.speed_from(a.speed, LABELS, steps),
        "speed_note": a.speed_note,
        "cases": record_cases.recorded(steps, CALLS)
        + record_cases.check_log(
            a.check.read_text(encoding="utf-8", errors="replace"),
            {c[0]: c[1] for c in probe.CASES},
            "mris_smooth",
            "a small cortical surface (10,242 vertices)",
            "a call that FreeSurfer never ends (FS-1137): there is no answer to compare",
        ),
        "memory_speed_measured": a.measured,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mris_smooth` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-smooth/record.py` (queue item 3.4-15: the "
        "whole program, every option and path).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_smooth/) on the "
        "surface functions of larmorx-freesurfer-surf (the read and write, the metric properties, the "
        "second fundamental form, the averaging of positions and curvatures) and "
        "larmorx-freesurfer-deform (the marked spring term, the momentum time step), the "
        "larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] "
        "freesurfer mris_smooth ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_smooth) and "
        f"recon-all's recorded calls on {len({re.sub(r'-(classic|v8).*$', '', s['run']) for s in steps})} FreeSurfer reference heads.",
        "",
        "## recon-all's recorded steps",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_smooth` calls "
        "per run (`-nw -seed 1234 <hemi>.orig.nofix <hemi>.smoothwm.nofix` and `-n 3 -nw -seed 1234 "
        "<hemi>.white.preaparc <hemi>.smoothwm`, both hemispheres; both streams), replayed with the "
        f"port at {a.threads} thread{'' if a.threads == 1 else 's'}; the output surface (its command lines aside) and the exit status "
        "compared:",
        "",
    ]
    for mode in ("reproduce", "fix"):
        rows = [s for s in steps if s["mode"] == mode]
        ok = sum(s["verdict"] == "reproduced" for s in rows)
        runs = len({s["run"] for s in rows})
        bad = ", ".join(
            f"{s['run']} {s['step']} {s['verdict']}" for s in rows if s["verdict"] != "reproduced"
        )
        md.append(
            f"- `{mode}`: {ok} of {len(rows)} steps reproduced on {runs} runs"
            + (f" (not: {bad})" if bad else "")
            + "."
        )
    op, cp = rec["open_probe"], rec["check_probe"]
    r, f = op["modes"].get("reproduce", {}), op["modes"].get("fix", {})
    md += [
        "",
        "## The whole program against the official one",
        "",
        "The open probe `validation/investigations/freesurfer-mris-smooth-probe/compare.py --heads` "
        "(its README): the command line's cases, every option and path on fsaverage5's `lh.white` "
        "(10,242 vertices), and recon-all's four calls on ds000005's and ds000228's classic heads; the "
        "official program at one thread through the oracle-output cache; exit status, both streams "
        "and every file the run leaves (a surface's command lines aside), case by case: "
        f"{op['cases']} cases; `reproduce` {r.get('SAME', 0)} identical, {r.get('DIFFERS', 0)} "
        f"different, {r.get('candidate only', 0)} on the port only (`-g 20 3`: FreeSurfer never "
        f"ends, FS-1137); `fix` {f.get('SAME', 0)} identical, {f.get('FIXED', 0)} different with a "
        f"notice, {f.get('DIFFERS', 0)} without" + (" (COMPARE-PASS)." if op["passed"] else "."),
        "",
        "`validation/probes/fs-smooth/check.py` (the same cases without the heads, `reproduce`): "
        f"{cp['same']} identical, {cp['differ']} different, {cp['port_only']} on the port only"
        + (" (CHECK-PASS)." if cp["passed"] else "."),
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_smooth_golden.rs`: 14 cases on a "
        "218-vertex closed surface made with integer arithmetic (recon-all's two calls, the defaults, "
        "`-a -normalize -r -c -b -n`, `-nbrs 3` on a right hemisphere, `-gt -d -p`, `-g` with 2 and "
        "with 4 steps, `-nbrs 4`, a missing value, an unknown option, no arguments, `--version`, a "
        "missing input), on every platform: "
        f"`reproduce` `{a.golden}` (the official program's value on the same inputs, `check.py "
        f"--golden`), `fix` `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRIS_SMOOTH_CASES`: recon-all's two calls on ds000005's "
        "left surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for m in memory:
        md.append(
            f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer "
            f"{m['freesurfer_mib']} MiB."
        )
    md += [
        "",
        "## Speed",
        "",
        "`validation/probes/fs-speed/time_steps.py`: recon-all's calls, the programs in turns "
        "in one memory box, the same thread count on every side (FreeSurfer's "
        "`OMP_NUM_THREADS`), the medians in seconds a call (other work ran beside them: a first "
        "estimate)" + (f"; {a.measured}" if a.measured else "") + ":",
        "",
    ]
    md += record_cases.speed_lines(rec["speed"])
    md += [
        "",
        "## Defects",
        "",
        "FS-1136 to FS-1139 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mris-smooth.md`), with FS-01, FS-03, FS-20 and FS-134 from the "
        "library modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
