# SPDX-License-Identifier: Apache-2.0
"""mri_watershed's validation record from the replica's runs: ``docs/validation/freesurfer-mri-watershed.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the log of one validation run (``golden.py``, ``cmp_unit.sh`` on the six heads, the replays'
summary lines, the memory test, the open probe's ``compare.py --heads``, one after the other), the
replay tool's reports (one JSON file per run and mode) and ``time_steps.py``'s JSON, and writes the
record with the commit the runs were made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-watershed/record.py --log <run.log> --speed <timing.json> \\
        --replay reproduce:<dir> fix:<dir> --exact <compare.log> --commit <sha> [--load <text>]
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
NAME = "freesurfer-mri-watershed"


def replays(mode: str, d: Path) -> list[dict]:
    rows = []
    for f in sorted(d.glob("*.json")):
        for s in json.loads(f.read_text(encoding="utf-8")):
            rows.append({"run": s["run"], "step": s["step"], "mode": mode, "verdict": s["verdict"],
                         "exit": s["exit"]["replayed"]})  # fmt: skip
    return rows


def brains(log: str) -> dict[str, float]:
    """Per case of the open probe in the default mode, the least Dice of its volumes with the official
    program's (1.0: every file the same, only messages or nothing differ)."""
    got = {}
    for m in re.finditer(r"^(\S+) \[fix\]: (?:SAME|FIXED|CLOSE|DIFFERS)(.*)$", log, re.M):
        got[m[1]] = min([float(x) for x in re.findall(r"Dice ([\d.]+)", m[2])], default=1.0)
    return got


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--log", type=Path, required=True)
    ap.add_argument("--speed", type=Path, required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--commit", required=True)
    ap.add_argument("--load", default="")
    ap.add_argument("--exact", type=Path, required=True,
                    help="compare.py --modes fix --heads of the program with --rounding exact")  # fmt: skip
    a = ap.parse_args()
    log = a.log.read_text(encoding="utf-8", errors="replace")
    steps = [r for w in a.replay for r in replays(w.partition(":")[0], Path(w.partition(":")[2]))]
    counts: dict[str, dict[str, int]] = {}
    dices = {}
    for m in re.finditer(r"^(\S+) \[(reproduce|fix)\]: (SAME|FIXED|CLOSE|DIFFERS)(.*)$", log, re.M):
        c = counts.setdefault(m[2], {})
        c[m[3]] = c.get(m[3], 0) + 1
        o = re.search(r"brainmask\.auto\.mgz: Dice ([\d.]+)", m[4])
        if m[1].startswith("head-") and m[2] == "fix":
            dices[m[1][5:]] = float(o[1]) if o else 1.0
    changed = {h: d for h, d in dices.items() if d < 1.0}
    exact_log = a.exact.read_text(encoding="utf-8", errors="replace")
    default, exact = brains(log), brains(exact_log)
    if set(default) != set(exact):
        raise SystemExit(f"--exact is not the same cases: {sorted(set(default) ^ set(exact))}")
    causes = {
        k: {"default": default[k], "rounding_exact": d}
        for k, d in sorted(exact.items(), key=lambda x: x[1])
        if d < 1.0 or default[k] < 1.0
    }
    only_rounding = [k for k, c in causes.items() if c["default"] == 1.0]
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"mri_watershed ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)", log
        )
    ]
    speed: dict[str, dict[str, dict]] = {}
    for r in json.loads(a.speed.read_text(encoding="utf-8")):
        speed.setdefault(r["run"], {})[str(r["threads"])] = {
            "runs": len(r["port"]),
            "official_s": round(statistics.median(r["freesurfer"]), 2),
            "port_s": round(statistics.median(r["port"]), 2),
        }
    golden = {
        "reproduce": re.search(r"^OFFICIAL_SHA256 (\w+)", log, re.M)[1],
        "fix": re.search(r"^FIX_SHA256 (\w+)", log, re.M)[1],
        "passed": "GOLDEN-PASS" in log,
    }
    unit = len(re.findall(r"^\S+: SAME, brainmask\.auto\.mgz the same", log, re.M))
    rec = {
        "tool": "mri_watershed",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.6-02 to 3.6-06 (mri_watershed, the whole program)",
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "recorded_steps": steps,
        "unit_checks": {"heads": unit, "passed": "UNIT-PASS" in log},
        "open_probe": {
            "counts": counts,
            "passed": "COMPARE-PASS" in log,
            "fix_dice": dices,
            "causes": causes,
        },
        "golden": golden,
        "memory": memory,
        "speed": speed,
        "speed_load": a.load,
    }
    out = REPO / "docs" / "validation"
    (out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def reproduced(mode: str) -> str:
        rows = [s for s in steps if s["mode"] == mode]
        return f"{sum(s['verdict'] == 'reproduced' for s in rows)} of {len(rows)}"

    rep, fix = counts.get("reproduce", {}), counts.get("fix", {})
    md = [
        "# Validation: FreeSurfer's `mri_watershed` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` with "
        "`validation/probes/fs-watershed/record.py` (queue items 3.6-02 to 3.6-06: the whole program).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-classic (src/mri_watershed/), with the "
        "spherical parameterizations of larmorx-freesurfer-surf (`mrisp`, `mrisp_val`); the larmorx-freesurfer "
        "program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_watershed ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_watershed), one "
        "thread, and recon-all's recorded calls on the six FreeSurfer reference heads (classic stream).",
        "",
        "## recon-all's recorded steps",
        "",
        "The skull strip of the classic stream (`-T1 -brain_atlas RB_all_withskull_2020_01_02.gca "
        "transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz`), replayed "
        "(`larmorx_validation freesurfer-replay`); the output volume and the exit status compared:",
        "",
        f"- `reproduce`: {reproduced('reproduce')} byte for byte (the provenance aside).",
        f"- `fix` (the default): {reproduced('fix')}. It computes with the C library's own functions, as "
        "FreeSurfer's build does (the user's decision of 2026-12-23); on the other heads FS-1661 or FS-1663 "
        "is corrected; the brain's overlap with FreeSurfer's there (Dice): "
        + ", ".join(f"{h} {d:.4f}" for h, d in changed.items())
        + ". FreeSurfer's strip of ds005454-sub-16 fails (its atlas registration is wrong there): "
        "`docs/findings/freesurfer-mri-watershed.md` section 5.",
        "",
        "## Step by step",
        "",
        "`validation/probes/fs-watershed/cmp_unit.sh`: FreeSurfer's own source with its state printed at "
        f"15 points (volumes, basins, surfaces, histograms, fields, by hash) against the port's: {unit} of "
        "6 heads the same at every point, with every printed line and the output volume.",
        "",
        "## The whole program against the official one",
        "",
        "The open probe `validation/investigations/freesurfer-mri-watershed-probe/compare.py --heads` (its "
        "README): the exit status, both streams and every file, case by case: "
        f"`reproduce` {rep.get('SAME', 0)} the same, {rep.get('DIFFERS', 0)} different; `fix` "
        f"{fix.get('SAME', 0)} the same, {fix.get('FIXED', 0)} different with a notice, "
        f"{fix.get('CLOSE', 0)} within Dice 0.99 without one, {fix.get('DIFFERS', 0)} other"
        + (" (COMPARE-PASS)." if "COMPARE-PASS" in log else "."),
        "",
        "The brains that differ from FreeSurfer's by default or with `--rounding exact` (the exactly rounded "
        "`tanh`, `tanhf` and `atan2f`: the default until 2026-12-23): where the default gives FreeSurfer's brain "
        f"(1), as in {len(only_rounding)} of the {len(causes)}, the last bit of these functions is the only "
        "cause of the other column; elsewhere the defects' corrections are what is left. The least "
        "Dice from the last bit alone: "
        f"{min((causes[k]['rounding_exact'] for k in only_rounding), default=1.0):.4f}.",
        "",
        "| case | Dice, the default | Dice, `--rounding exact` |",
        "|---|---|---|",
        *[
            f"| `{k}` | " + ("1" if c["default"] == 1.0 else f"{c['default']:.4f}")
            + f" | {c['rounding_exact']:.4f} |"
            for k, c in causes.items()
        ],
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-classic/tests/mri_watershed_golden.rs`: nine cases on a head "
        "of 88^3 voxels made with integer arithmetic, with its own atlas, sphere and shape template, on "
        f"every platform: `reproduce` `{golden['reproduce']}` (FreeSurfer's code on the same inputs: "
        f"`golden.py`), `fix` `{golden['fix']}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_WATERSHED_CASES`, ds000005, one thread; the rule: at most "
        "10 % above FreeSurfer's peak plus 8 MiB):",
        "",
        *[
            f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer "
            f"{m['freesurfer_mib']} MiB."
            for m in memory
        ],
        "",
        "## Speed",
        "",
        "`validation/probes/fs-speed/time_steps.py`: the recorded call on each head, both programs "
        "alternating in one memory box at the same thread count (FreeSurfer's `OMP_NUM_THREADS`), "
        f"medians in seconds{a.load}:",
        "",
        "| head | 1 thread: FreeSurfer / larmorx | 4 threads | 8 threads |",
        "|---|---|---|---|",
        *[
            f"| {run} | "
            + " | ".join(
                f"{t[n]['official_s']} / {t[n]['port_s']}" if n in t else "-" for n in ("1", "4", "8")
            )
            + " |"
            for run, t in sorted(speed.items())
        ],
        "",
        "## Defects",
        "",
        "FS-1650 to FS-1671 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mri-watershed.md`).",
        "",
    ]  # fmt: skip
    (out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({a.commit})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
