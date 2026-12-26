# SPDX-License-Identifier: Apache-2.0
"""mris_sphere's validation record from the replica's runs: ``docs/validation/freesurfer-mris-sphere.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the closed probe's log (``check.py``: one line per case),
the replay tool's reports of the recorded steps (``larmorx_validation freesurfer-replay run --json``,
one file per run and mode: only their verdicts and exit statuses are kept, never their paths), the
golden values, the memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines) and the
speed JSON of ``validation/probes/fs-speed/time_steps.py`` (each step's runs on both sides), and
writes the record with the commit the runs were made from (a clean one: a record stamped ``-dirty``
is redone).

    python -P validation/probes/fs-sphere/record.py --check <check.log> \\
        --replay reproduce:<dir> fix:<dir> --memory <memory.log> --speed <time.json>... \\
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

from larmorx_validation.freesurfer import record_cases  # noqa: E402

NAME = "freesurfer-mris-sphere"
QUICK = (
    "recon-all's quick call: the sphere on which the surface's holes are found",
    "mris_sphere -q -p 6 -a 128 -seed 1234 ?h.inflated.nofix ?h.qsphere.nofix",
)
FULL = (
    "recon-all's full call: the sphere that is registered to the average brain",
    "mris_sphere -seed 1234 ?h.inflated ?h.sphere",
)
#: recon-all's four calls a run, in its order: what they do, the command
CALLS = {"1": QUICK, "2": QUICK, "3": FULL, "4": FULL}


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


def probe_cases(log: Path) -> list[dict]:
    """The probe's command lines (``check.py``'s log), one case each."""
    import check

    args = {c[0]: c[1] for c in check.CASES}
    out = []
    for line in log.read_text(encoding="utf-8", errors="replace").splitlines():
        m = re.match(
            r"^(\S+): (SAME \(exit (\d+), (\d+) files\)|port only, exit (\d+)|DIFFERS: (.*))", line
        )
        if not m:
            continue
        cmd = record_cases.command("mris_sphere", args[m[1]])
        if m[2].startswith("SAME"):
            n = int(m[4])
            outcome = "both-error" if int(m[3]) else "pass"
            why = f"FreeSurfer's exit status and lines and the {n} file{'' if n == 1 else 's'} it writes, every one, in `reproduce`"
            checks = "1/1"
        elif m[2].startswith("port only"):
            outcome, checks = "expected-divergence", "0/0"
            why = "not a call to compare: a diagnostic option (compared with FreeSurfer's library by the open tool of the specification), a run without a seed, or one that FreeSurfer runs for 2^31 steps"
        else:
            outcome, why, checks = "fail", m[6][:240], "0/1"
        out.append(
            record_cases.entry(
                f"options/{m[1]}",
                "options",
                "small spheres and hemispheres (2,562 and 10,242 vertices)",
                cmd,
                outcome,
                checks,
                why,
            )
        )
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", type=Path, required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", type=Path, nargs="+", required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument(
        "--measured",
        default="",
        help="where the memory and speed figures were measured, when not at the record's commit",
    )
    ap.add_argument("--speed-note", default="", help="where and beside what the times were taken")
    a = ap.parse_args(argv)
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    mem = re.findall(
        r"mris_sphere ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    per = {}
    for f in a.speed:
        for r in json.loads(f.read_text(encoding="utf-8")):
            per[(r["run"], r["step"], int(r["threads"]))] = r
    labels = {
        "1": "the quick call, left",
        "2": "the quick call, right",
        "3": "the full call, left",
        "4": "the full call, right",
    }
    rec = {
        "tool": "mris_sphere",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.4-17 (mris_sphere: complete)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "check_probe": check_probe(a.check),
        "recorded_steps": steps,
        "golden": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "speed": record_cases.speed_rows(per, labels, steps),
        "speed_note": a.speed_note,
        "cases": record_cases.recorded(steps, CALLS) + probe_cases(a.check),
        "memory_speed_measured": a.measured,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mris_sphere` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-sphere/record.py` (queue item 3.4-17: the "
        "program with the quick spherical unfolding (`-q`), the unfolding, the removal of negative "
        "faces by smoothing and every option, `-T` and `-expand` among them: complete since relay 73 "
        "of track D).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_sphere/) on "
        "larmorx-freesurfer-deform (the inflation to a sphere with the convexity term, the "
        "integration and its epochs, the quick spherical unfolding, the unfolding, the removal of "
        "negative area and of negative faces by smoothing, the area, nonlinear area and angle terms, "
        "the line minimization, the SSE) and the surface functions of larmorx-freesurfer-surf (the "
        "read and write, the original surface, the neighbourhoods and the sampled distances, the "
        "metric properties, the gradients' averaging, the projection onto a sphere), the "
        "larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] "
        "freesurfer mris_sphere ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_sphere) and "
        "recon-all's recorded calls on the six FreeSurfer reference heads.",
        "",
        "## recon-all's recorded steps",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's four `mris_sphere` "
        "calls per run (`-q -p 6 -a 128 -seed 1234 <hemi>.inflated.nofix <hemi>.qsphere.nofix` and "
        "`-threads 4 -seed 1234 <hemi>.inflated <hemi>.sphere`, both hemispheres; both streams), "
        "replayed with the port (the step's thread option set to the replay's count); the output "
        "surface (its command lines aside) and the exit status compared:",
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
        "`validation/probes/fs-sphere/check.py` (`reproduce`): the command line's cases and every "
        "option on fsaverage4's and fsaverage5's inflated surfaces with their `smoothwm` and `white` "
        "beside them, the official program at one thread through the oracle-output cache; exit "
        "status, both streams (the hours and the peak memory masked) and every file the run leaves "
        f"(a surface's command lines aside), case by case: {cp['same']} identical, {cp['differ']} "
        f"different, {cp['port_only']} on the port only (the diagnostic options, which the official "
        "program cannot be given, a run without a seed, and `-expand` with inflation averages, whose "
        "next round FreeSurfer runs for 2^31 steps: FS-1536)"
        + (" (CHECK-PASS)." if cp["passed"] else "."),
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_sphere_golden.rs`: 11 cases on a "
        "218-vertex closed surface made with integer arithmetic (recon-all's quick call, the "
        "unfolding with few averages and steps, the quick path with the angle and convexity weights "
        "and `-RA`, the unfolding with the nonlinear area weight, a missing value, an unknown option, "
        "no arguments, `--version`, a missing input, the quick path with `-expand` (FreeSurfer's "
        "crash in `reproduce`) and after `-T` (a 32^3 volume and a voxel-to-voxel transform)), on "
        f"every platform: `reproduce` `{a.golden}` (the official program's value on the same inputs, "
        f"`check.py --golden`), `fix` `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRIS_SPHERE_CASES`: recon-all's quick call on "
        "ds000005's left surface, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 "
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
        "one memory box, the same thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the "
        "medians of the rounds in seconds per call (other agents ran beside them)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for s in rec["speed"]:
        parts = [
            f"{t} thread{'s' if t != '1' else ''}: FreeSurfer {v['official_s']} s, larmorx "
            f"{v['port_s']} s"
            + (f", the clean room {v['clean_s']} s" if "clean_s" in v else "")
            + f" ({v['runs']} runs each)"
            for t, v in s["threads"].items()
        ]
        md.append(f"- {s['head']} {s['step']}: " + "; ".join(parts) + ".")
    md += [
        "",
        "## Defects",
        "",
        "FS-1531 to FS-1537, FS-1751 and FS-1882 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mris-sphere.md`), with FS-01 and FS-04 from the library "
        "modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
