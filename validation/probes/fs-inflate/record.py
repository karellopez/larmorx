# SPDX-License-Identifier: Apache-2.0
"""mris_inflate's validation record from the replica's runs: ``docs/validation/freesurfer-mris-inflate.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the closed probe's log (``check.py``: one line per case),
the replay tool's reports of the recorded steps (``larmorx_validation freesurfer-replay run --json``,
one file per run and mode: only their verdicts and exit statuses are kept, never their paths), the
golden values, the memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines) and the
speed JSON of ``validation/probes/fs-speed/time_steps.py`` (each step's runs on both sides), and
writes the record with the commit the runs were made from (a clean one: a record stamped ``-dirty``
is redone).

    python -P validation/probes/fs-inflate/record.py --check <check.log> \\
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

NAME = "freesurfer-mris-inflate"
QUICK = (
    "recon-all's first call: the surface before its holes are repaired",
    "mris_inflate -no-save-sulc ?h.smoothwm.nofix ?h.inflated.nofix",
)
FULL = (
    "recon-all's full call: the inflated surface and the sulcal depth",
    "mris_inflate ?h.smoothwm ?h.inflated",
)
#: recon-all's four calls a run, in its order: what they do, the command
CALLS = {"1": QUICK, "2": QUICK, "3": FULL, "4": FULL}
LABELS = {"1": "the first call, left", "2": "the first call, right", "3": "the full call, left", "4": "the full call, right"}  # fmt: skip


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
        r"mris_inflate ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    rec = {
        "tool": "mris_inflate",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.4-16 (mris_inflate, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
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
            "mris_inflate",
            "a small cortical surface (10,242 vertices)",
            "not a call to compare: a diagnostic option (compared with FreeSurfer's library by the open tool of the specification) or a name longer than a disk takes",
        ),
        "memory_speed_measured": a.measured,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mris_inflate` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-inflate/record.py` (queue item 3.4-16: the "
        "whole program, every path an option reaches: the inflation by momentum steps or by line "
        "minimization (`-lm`) with the curvature term (`-curv`), the inflation to a sphere (`-sphere` "
        "without `-explode`) and the exploding form (`-explode`, which stops at its first step as "
        "FreeSurfer 8.2.0 does, FS-1307).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_inflate/) on "
        "larmorx-freesurfer-deform (the inflation by momentum steps or line minimization, the "
        "inflation to a sphere, the gradient terms, the tear, the SSE, the integration parameters "
        "and their log, the snapshots) and the surface functions of "
        "larmorx-freesurfer-surf (the read and write, the neighbourhood and its distances, the metric "
        "properties, the gradients' averaging, the RMS height above the tangent planes), the "
        "larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] "
        "freesurfer mris_inflate ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_inflate) and "
        f"recon-all's recorded calls on {len({re.sub(r'-(classic|v8).*$', '', s['run']) for s in steps})} FreeSurfer reference heads.",
        "",
        "## recon-all's recorded steps",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_inflate` "
        "calls per run (`-no-save-sulc <hemi>.smoothwm.nofix <hemi>.inflated.nofix` and "
        "`<hemi>.smoothwm <hemi>.inflated`, both hemispheres; both streams), replayed with the port at "
        f"{a.threads} thread{'' if a.threads == 1 else 's'}; the output surface (its command lines aside), the sulcal depth and the exit "
        "status compared:",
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
    cp = rec["check_probe"]
    md += [
        "",
        "## The whole program against the official one",
        "",
        "`validation/probes/fs-inflate/check.py` (`reproduce`): the command line's cases and every "
        "option on fsaverage5's `lh.white` (10,242 vertices, whose steps reach the 1 mm limit), the "
        "official program at one thread through the oracle-output cache; exit status, both streams "
        "(the resource usage's values and the minutes masked) and every file the run leaves (a "
        f"surface's command lines aside), case by case: {cp['same']} identical, {cp['differ']} "
        f"different, {cp['port_only']} on the port only (the diagnostic options, which the official "
        "program cannot be given, and a name no file system takes)"
        + (" (CHECK-PASS)." if cp["passed"] else "."),
        "",
        "`validation/probes/fs-inflate/realhead.py`: `-curv 0.5`, `-sphere 0.5 -n 3` and `-lm -spring "
        "0.3 -n 2` on ds000005-sub-01-classic's `lh.smoothwm` (about 123,000 vertices), the port at "
        "8 threads: the same files (relay 71 of track D).",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_inflate_golden.rs`: 16 cases on a "
        "218-vertex closed surface made with integer arithmetic (recon-all's two calls, the weights "
        "and steps on a right hemisphere, the SSE weights with 3 hops and `-mm -scale 0`, a missing "
        "value, an unknown option, no arguments, `--version`, a missing input, an early stop, "
        "`-curv`, `-sphere`, `-lm`, `-explode` (its failed assertion), `-explode -n 0`, a `-name` of "
        "1,024 bytes (FS-1310's abort)), on "
        f"every platform: `reproduce` `{a.golden}` (the official program's value on the same inputs, "
        f"`check.py --golden`), `fix` `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRIS_INFLATE_CASES`: recon-all's two calls on "
        "ds000005's left surfaces, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 "
        "MiB)" + (f"; {a.measured}" if a.measured else "") + ":",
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
        "`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in "
        "one memory box, the same thread count on every side (FreeSurfer's `OMP_NUM_THREADS`), the "
        "medians in seconds a call (other work ran beside them: a first estimate)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    md += record_cases.speed_lines(rec["speed"])
    md += [
        "",
        "## Defects",
        "",
        "FS-1303 and FS-1305 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mris-inflate.md`), with FS-01 and FS-134 from the library "
        "modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
