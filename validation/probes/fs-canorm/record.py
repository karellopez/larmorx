# SPDX-License-Identifier: Apache-2.0
"""mri_ca_normalize's validation record from the replica's runs: ``docs/validation/freesurfer-mri-ca-normalize.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the probe's summaries (``check.py --json``), the replay tool's reports of the recorded steps
(``larmorx_validation freesurfer-replay run --json``, one file per run and mode: only their verdicts and
exit statuses are kept, never their paths), the golden values, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines) and the speed logs of
``validation/probes/fs-speed/time_ca_normalize.sh`` (one per head: medians of each thread count), and writes
the record with the commit the runs were made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-canorm/record.py --probe <s1.json> <s2.json> \\
        --replay reproduce:<dir> fix:<dir> --memory <memory.log> \\
        --speed <head>:<time.log> ... --golden <official sha> --golden-fix <sha> [--commit <sha>] \\
        [--morph <open probe's morph cases, compare.py --json>]
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "freesurfer-mri-ca-normalize"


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


def speed(head: str, log: Path) -> dict:
    per: dict[int, dict[str, list[float]]] = {}
    for line in log.read_text(encoding="utf-8").splitlines():
        m = re.match(
            r"\d+ (\w+) threads=(\d+) \| official rc=0 ([\d.]+) \| port rc=0 ([\d.]+) \| same", line
        )
        if not m:
            continue
        t = int(m.group(2))
        per.setdefault(t, {"official": [], "port": []})
        per[t]["official"].append(float(m.group(3)))
        per[t]["port"].append(float(m.group(4)))
    return {
        "head": head,
        "threads": {
            str(t): {
                "runs": len(v["port"]),
                "official_median_s": round(statistics.median(v["official"]), 1),
                "port_median_s": round(statistics.median(v["port"]), 1),
            }
            for t, v in sorted(per.items())
        },
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--probe", type=Path, nargs="+", required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", nargs="+", required=True, help="<head>:<time log>")
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument("--prelude", type=int, default=73, help="the prelude's case count")
    ap.add_argument(
        "--morph",
        type=Path,
        help="the open probe's morph cases (compare.py --heads --only 1007,...,1016 --json; relay 64)",
    )
    ap.add_argument(
        "--measured",
        default="",
        help="where the memory and speed figures were measured, when not at the record's commit",
    )
    a = ap.parse_args(argv)
    keys = ("seed", "family", "cases", "reproduce_equal", "reproduce_differ", "skipped",
            "skipped_but_identical", "not_ported", "fix_differ", "fix_differ_without_notice",
            "official_sha256_skip")  # fmt: skip
    probes = [
        {k: json.loads(p.read_text(encoding="utf-8")).get(k, 0) for k in keys} for p in a.probe
    ]
    steps = []
    for r in a.replay:
        mode, _, d = r.partition(":")
        steps += replays(mode, Path(d))
    mem = re.findall(
        r"mri_ca_normalize ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
        a.memory.read_text(encoding="utf-8", errors="replace"),
    )
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in mem
    ]
    speeds = []
    for s in a.speed:
        head, _, log = s.partition(":")
        speeds.append(speed(head, Path(log)))
    rec = {
        "tool": "mri_ca_normalize",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.3-14 (mri_ca_normalize, the whole program)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "probe": probes,
        "recorded_steps": steps,
        "golden": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "speed": speeds,
        "memory_speed_measured": a.measured,
    }
    if a.morph:
        mj = json.loads(a.morph.read_text(encoding="utf-8"))
        rec["morph"] = {"cases": mj["cases"], "verdicts": mj["verdicts"]}
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    md = [
        "# Validation: FreeSurfer's `mri_ca_normalize` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-canorm/record.py` (queue item 3.3-14: the "
        "whole program, every option, with a voxel-to-voxel transform or a nonlinear morph).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-atlas (src/mri_ca_normalize/) on the "
        "atlas functions of larmorx-freesurfer-gca (normchan.rs and track C's samples, outliers, "
        "ranking, histogram scaling and FLASH mapping), the volume and filter functions of "
        "larmorx-freesurfer-volume and -filter, the larmorx-freesurfer program (`larmorx-freesurfer "
        "[--upstream-defects reproduce|fix] freesurfer mri_ca_normalize ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_ca_normalize) "
        "and recon-all's recorded calls on the six FreeSurfer reference heads.",
        "",
        "## recon-all's recorded steps",
        "",
        "The replay tool (`larmorx_validation freesurfer-replay`): recon-all's `mri_ca_normalize` call "
        "(`-c ctrl_pts.mgz -mask brainmask.mgz nu.mgz RB_all_2020-01-02.gca transforms/talairach.lta "
        "norm.mgz`, both streams), replayed with the port at one thread; `norm.mgz`, `ctrl_pts.mgz` "
        "(their provenance aside) and the exit status compared:",
        "",
    ]
    for mode in ("reproduce", "fix"):
        rows = [s for s in steps if s["mode"] == mode]
        ok = sum(s["verdict"] == "reproduced" for s in rows)
        runs = len({s["run"] for s in rows})
        md.append(
            f"- `{mode}`: {ok} of {len(rows)} steps reproduced on {runs} runs"
            + (
                ""
                if ok == len(rows)
                else f" (the other {len(rows) - ok} differ"
                + (
                    " where the defects the default corrects change them: FS-1461, GLIBC-07)"
                    if mode == "fix"
                    else ": "
                    + ", ".join(
                        f"{s['run']} {s['step']} {s['verdict']}"
                        for s in rows
                        if s["verdict"] != "reproduced"
                    )
                    + ")"
                )
            )
            + "."
        )
    md += [
        "",
        "## The whole program against the official one",
        "",
        "`validation/probes/fs-canorm/check.py`: the command line, then every option on the fs-emreg "
        "probe's 32^3 head (most on the masked head, as recon-all runs it) with its small atlas (and "
        "its FLASH and parameter atlases), a control-point file and a precomputed control-point "
        "volume, then seeded combinations of options; the official program at one thread through the "
        "oracle-output cache. Exit status, both streams and every file written (volumes decompressed, "
        "their command lines left out), case by case; counted apart: the cases whose result in "
        "FreeSurfer is undefined (`check.py`'s `SKIP`: memory contents, heap corruption; some of them "
        "identical anyway):",
        "",
    ]
    for p in probes:
        n = p["cases"] - a.prelude
        what = (
            "the prelude"
            if n == 0
            else f"the prelude and {n} seeded combinations, seed {p['seed']}"
        )
        md.append(
            f"- {what}: {p['cases']} cases; `reproduce` {p['reproduce_equal']} identical, "
            f"{p['reproduce_differ']} different, {p['skipped']} undefined "
            f"({p['skipped_but_identical']} of them identical anyway), {p['not_ported']} not ported; "
            f"`fix` {p['fix_differ'] - p['fix_differ_without_notice']} different with a notice, "
            f"{p['fix_differ_without_notice']} without."
        )
    if a.morph:
        v = rec["morph"]["verdicts"]
        md += [
            "",
            "## A nonlinear morph",
            "",
            "The open probe `validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py "
            "--heads` (cases 1007 to 1016): recon-all's call with each classic head's "
            "`transforms/talairach.m3z` in place of the linear transform on the six reference heads, "
            "and on ds000005 `-n 2`, `-fsamples`, `-nsamples` and `-debug_voxel`; the official program "
            "through the oracle-output cache: "
            f"{rec['morph']['cases']} cases, `reproduce` {v.get('identical', 0)} identical, "
            f"{v.get('different', 0)} different; `fix` {v.get('fix-identical', 0)} identical, "
            f"{v.get('fix-explained', 0)} different with a notice, {v.get('fix-unexplained', 0)} "
            "without.",
        ]
    md += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-atlas/tests/mri_ca_normalize_golden.rs`: 7 cases on the "
        "probe's masked head (recon-all's call with `-c`, a float input with two regions, `-f`'s "
        "control points with `-fsamples`, `-aseg`, `-r`'s precomputed control points; then through a "
        "nonlinear morph of the atlas's nodes recon-all's call and the float input with `-fsamples`), "
        "on every platform and at 1 and 3 threads: "
        f"`reproduce` `{a.golden}` (the official program's value on the same inputs, `check.py "
        f"--golden`), `fix` `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_CA_NORMALIZE_CASES`: recon-all's call on ds000005, "
        "and the same with its nonlinear morph, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB)"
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
        "`validation/probes/fs-speed/time_ca_normalize.sh`: recon-all's call (with `XFORM=talairach.m3z` "
        "the head's nonlinear morph), both programs "
        "alternating in one memory box, the same thread count on both sides (FreeSurfer's "
        "`OMP_NUM_THREADS`), medians in seconds (other agents ran beside them)"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for s in speeds:
        parts = [
            f"{t} thread{'s' if t != '1' else ''}: FreeSurfer {v['official_median_s']} s, larmorx "
            f"{v['port_median_s']} s ({v['runs']} runs)"
            for t, v in s["threads"].items()
        ]
        md.append(f"- {s['head']}: " + "; ".join(parts) + ".")
    md += [
        "",
        "## Defects",
        "",
        "FS-1461 to FS-1477 but FS-1464 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mri-ca-normalize.md`), with FS-286, FS-01, FS-615, FS-22, FS-52, "
        "FS-435, FS-1378, FS-1385, FS-1450 and GLIBC-07 from the library modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
