# SPDX-License-Identifier: Apache-2.0
"""mris_topo_fixer's validation record from the replica's runs:
``docs/validation/freesurfer-mris-topo-fixer.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the closed probe's logs (``check.py``'s 15 cases, its ``--heads`` and ``--golden`` runs), the
unit probe's (``cmp_ident.sh --fit``, ``cmp_unit.sh --cut`` on ``make_handles.py``'s surfaces), the
golden values from ``tests/mris_topo_fixer_golden.rs``, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines) and the speed JSON of ``time_heads.py``,
and writes the record with the commit the runs were made from (a clean one: a record stamped
``-dirty`` is redone).

    python -P validation/probes/fs-topo-fixer/record.py --check <check.log> --heads <heads.log> \\
        --golden <golden.log> --fit <fit.log> --handles <handles.log>... --memory <memory.log> \\
        --speed <times.json> [--commit <sha>] [--measured <text>]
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
NAME = "freesurfer-mris-topo-fixer"
GOLDEN = "crates-freesurfer/larmorx-freesurfer-topology/tests/mris_topo_fixer_golden.rs"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def log(p: Path) -> list[str]:
    return p.read_text(encoding="utf-8", errors="replace").splitlines()


def cases(p: Path, end: str) -> dict:
    """The counts of a probe log (one line per case) and whether it ended with ``end``."""
    lines = log(p)
    same = [m.group(1) for ln in lines if (m := re.match(r"^(\S.*?): SAME", ln))]
    differ = [m.group(1) for ln in lines if (m := re.match(r"^(\S.*?): DIFFERS", ln))]
    return {"same": len(same), "differ": differ, "passed": end in lines, "cases": same}


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", type=Path, required=True)
    ap.add_argument("--heads", type=Path, required=True)
    ap.add_argument("--golden", type=Path, required=True)
    ap.add_argument("--fit", type=Path, required=True)
    ap.add_argument("--handles", type=Path, nargs="+", required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--speed", type=Path, required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    ap.add_argument("--measured", default="", help="what else ran beside the speed figures")
    a = ap.parse_args(argv)

    test = (REPO / GOLDEN).read_text(encoding="utf-8")
    golden = dict(re.findall(r'const (OFFICIAL|FIX)_SHA256: &str = "([0-9a-f]{64})"', test))
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"mris_topo_fixer ([\w-]+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
            "\n".join(log(a.memory)),
        )
    ]
    speed = []
    for r in json.loads(a.speed.read_text(encoding="utf-8")):
        med = {
            k: round(statistics.median(r[k]), 1)
            for k in ("freesurfer", "port", "freesurfer_cpu", "port_cpu")
        }
        speed.append(
            {
                "case": r["case"],
                "threads": r["threads"],
                "runs": len(r["port"]),
                "official_s": med["freesurfer"],
                "port_s": med["port"],
                "official_cpu_s": med["freesurfer_cpu"],
                "port_cpu_s": med["port_cpu"],
                "load": [min(r["load"]), max(r["load"])],
                "same_surface": r["same"],
            }
        )
    heads = cases(a.heads, "HEADS-PASS")
    fixed = [c for c in heads["cases"] if c.endswith("(fix)")]
    handles = [cases(h, "UNIT-PASS") for h in a.handles]
    rec = {
        "tool": "mris_topo_fixer",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.4-26 to 3.4-28 (mris_topo_fixer: complete)",
        "commit": a.commit or commit(),
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "check_probe": cases(a.check, "CHECK-PASS"),
        "heads": heads,
        "golden_probe": cases(a.golden, "GOLDEN-PASS"),
        "golden": {"reproduce": golden["OFFICIAL"], "fix": golden["FIX"]},
        "fitness_probe": cases(a.fit, "IDENT-PASS"),
        "loop_probe": {
            "same": sum(h["same"] for h in handles),
            "differ": [Path(d).name for h in handles for d in h["differ"]],
        },
        "memory": memory,
        "speed": speed,
        "speed_measured": a.measured,
    }
    out = REPO / "docs" / "validation" / f"{NAME}.json"
    out.write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    cp, gp, fp, lp = (
        rec[k] for k in ("check_probe", "golden_probe", "fitness_probe", "loop_probe")
    )
    md = [
        "# Validation: FreeSurfer's `mris_topo_fixer` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit "
        f"`{rec['commit']}` with `validation/probes/fs-topo-fixer/record.py` (queue items 3.4-26 to "
        "3.4-28: the whole program and every option but the debugging output of `-V` and "
        "`-verbose`, which the official program cannot be given here).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/mris_topo_fixer/: the "
        "program, its own surface, the loop finder, the cuts, the patches and their correction) on "
        "larmorx-freesurfer-defect (the defects' identification, their statistics and volumes, the "
        "fitness and the matching to the intensities), the larmorx-freesurfer program "
        "(`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_topo_fixer ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_topo_fixer). "
        "recon-all runs it only when `mris_fix_topology` leaves a defect, so no recording holds a "
        "call: the comparisons run it on the recorded inputs of `mris_fix_topology`.",
        "",
        "## recon-all's call on the six reference heads",
        "",
        "`check.py --heads`: `-orig_name orig.nofix -out_name orig.premesh -mgz -warnings -seed 1234` "
        "on both hemispheres of the six heads (their recorded `orig.nofix`, `qsphere.nofix`, "
        "`brain.mgz` and `wm.mgz`), the official program at one thread; exit status, both streams "
        "(the minutes masked) and the three files (`<hemi>.input`, `<hemi>.defects`, "
        "`<hemi>.orig.premesh`, their provenance aside):",
        "",
        f"- `reproduce`: {heads['same'] - len(fixed)} of 12 identical;",
        f"- the default: {len(fixed)} of 12 identical"
        + (f" (different: {', '.join(heads['differ'])})." if heads["differ"] else "."),
        "",
        "## The whole program against the official one",
        "",
        "`check.py` (`reproduce`): recon-all's call, a subject whose sphere folds one defect into "
        "another, a surface without defects, every option, missing values and inputs, a "
        f"self-intersecting surface, no and a too long SUBJECTS_DIR: {cp['same']} cases identical, "
        f"{len(cp['differ'])} different" + (" (CHECK-PASS)." if cp["passed"] else "."),
        "",
        "## Its parts against FreeSurfer's library",
        "",
        "- The fitness (`cmp_ident.sh --fit`): every defect's statistics, volumes, initial fitness, "
        "one cut per loop with its fitness, the matching and the fitness again, on the 36 recorded "
        f"`orig.nofix` surfaces (six heads, both streams, 11 to 107 defects each): {fp['same']} "
        f"identical, {len(fp['differ'])} different.",
        "- The loop finder and the cuts (`cmp_unit.sh --cut`) on small surfaces of high genus "
        f"(`make_handles.py`): {lp['same']} identical, {len(lp['differ'])} different"
        + (
            f" ({', '.join(lp['differ'])}: FreeSurfer follows a number it never set, FS-1547)."
            if lp["differ"]
            else "."
        ),
        "",
        "## Golden cases",
        "",
        f"`{GOLDEN}`: recon-all's call on a sphere with a handle (98 vertices, 32^3 volumes; the "
        "surface intersects itself, so the program stops) and the same without the intersection "
        f"checks, on every platform: `reproduce` `{golden['OFFICIAL']}` (the official program's "
        f"value on the same inputs, `check.py --golden`: {gp['same']} cases identical, one more "
        f"there), `fix` `{golden['FIX']}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRIS_TOPO_FIXER_CASES`: recon-all's call on ds000005's "
        "left surface, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):",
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
        "`time_heads.py`: recon-all's call, both programs alternating in one memory box, the same "
        "thread count on both sides (FreeSurfer's `OMP_NUM_THREADS`), the medians of the rounds in "
        "seconds (the processor's seconds in brackets), the surfaces identical in every round"
        + (f"; {a.measured}" if a.measured else "")
        + ":",
        "",
    ]
    for s in speed:
        md.append(
            f"- {s['case']}, {s['threads']} thread{'s' if s['threads'] > 1 else ''}: FreeSurfer "
            f"{s['official_s']} ({s['official_cpu_s']}), larmorx {s['port_s']} ({s['port_cpu_s']}), "
            f"{s['runs']} runs each, load {s['load'][0]} to {s['load'][1]}."
        )
    md += [
        "",
        "## Defects",
        "",
        "FS-1541 to FS-1548 (`docs/findings/upstream-defects.md`; the mechanisms in "
        "`docs/findings/freesurfer-mris-topo-fixer.md`), with FS-01 and FS-627 from the library "
        "modules.",
        "",
    ]
    (REPO / "docs" / "validation" / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({rec['commit']})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
