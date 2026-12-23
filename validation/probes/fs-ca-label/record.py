# SPDX-License-Identifier: Apache-2.0
"""mris_ca_label's validation record from the replica's runs: ``docs/validation/freesurfer-mris-ca-label.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe and replay results).

Reads the log of one validation run (``golden.py``, the memory test, the open probe's ``compare.py --random``, one
after the other), the replay tool's reports (one JSON file per run, a folder per mode), ``spread.py``'s JSON and
``time_steps.py``'s, and writes the record with the commit the runs were made from (a clean one: a record
stamped ``-dirty`` is redone).

    python -P validation/probes/fs-ca-label/record.py --log <run.log> --replay reproduce:<dir> fix:<dir>
        --spread <spread.json> --speed <timing.json> --load <text> --commit <sha>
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
NAME = "freesurfer-mris-ca-label"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--log", type=Path, required=True)
    ap.add_argument("--replay", nargs="+", required=True, help="<mode>:<folder of reports>")
    ap.add_argument("--spread", type=Path, required=True)
    ap.add_argument("--speed", type=Path, required=True)
    ap.add_argument("--load", required=True)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    log = a.log.read_text(encoding="utf-8", errors="replace")
    steps = []
    for w in a.replay:
        mode, _, folder = w.partition(":")
        for f in sorted(Path(folder).glob("*.json")):
            for s in json.loads(f.read_text(encoding="utf-8")):
                steps.append({"run": s["run"], "step": s["step"], "mode": mode, "verdict": s["verdict"],
                              "exit": s["exit"]["replayed"]})  # fmt: skip
    counts: dict[str, dict[str, int]] = {}
    for m in re.finditer(r"^(\S+) \[(reproduce|fix)\]: (SAME|FIXED|DIFFERS)", log, re.M):
        kind = counts.setdefault(m[2], {})
        kind[m[3]] = kind.get(m[3], 0) + 1
    spread = json.loads(a.spread.read_text(encoding="utf-8"))
    memory = [
        {"case": c, "mode": m, "larmorx_mib": float(x), "freesurfer_mib": float(y)}
        for c, m, x, y in re.findall(
            r"mris_ca_label (\S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)", log
        )
    ]
    speed: dict[str, dict[str, dict]] = {}
    for r in json.loads(a.speed.read_text(encoding="utf-8")):
        cell = speed.setdefault(f"{r['run']} {r['step']}", {}).setdefault(str(r["threads"]), {})
        cell |= {"runs": len(r["port"]), "official_s": round(statistics.median(r["freesurfer"]), 2),
                 "port_s": round(statistics.median(r["port"]), 2)}  # fmt: skip
    golden = {
        "reproduce": re.search(r"^OFFICIAL_SHA256 (\w+)", log, re.M)[1],
        "fix": re.search(r"^FIX_SHA256 (\w+)", log, re.M)[1],
        "passed": "GOLDEN-PASS" in log,
    }
    rec = {
        "tool": "mris_ca_label",
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.5-17 (mris_ca_label, the whole program)",
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "recorded_steps": steps,
        "open_probe": {"counts": counts, "passed": "COMPARE-PASS" in log},
        "spread": spread,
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

    default = [r["default"][0] for r in spread]
    seeds = [v[0] / r["vertices"] for r in spread for v in r["seeds"].values()]
    worst = max(spread, key=lambda r: r["default"][0])
    atlases = list(dict.fromkeys(r["atlas"] for r in spread))
    rep, fix = counts.get("reproduce", {}), counts.get("fix", {})

    def total(t: str, side: str) -> float:
        return sum(c[t][side] for c in speed.values() if t in c)

    md = [
        "# Validation: FreeSurfer's `mris_ca_label` (replica)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` with "
        "`validation/probes/fs-ca-label/record.py` (queue item 3.5-17: the whole program).",
        "",
        "- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mris_ca_label/`) on larmorx-freesurfer-surf's "
        "`gcsa`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer "
        "mris_ca_label ...`).",
        "- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_ca_label), one thread, and "
        "recon-all's recorded calls on the six FreeSurfer reference heads (classic and v8 streams).",
        "",
        "## recon-all's recorded steps",
        "",
        "The cortical parcellation with the three atlases (`aparc`, `aparc.a2009s`, `aparc.DKTatlas`), both hemispheres, "
        "replayed (`larmorx_validation freesurfer-replay`); the annotation and the exit status compared:",
        "",
        f"- `reproduce`: {reproduced('reproduce')} byte for byte.",
        f"- `fix` (the default): {reproduced('fix')}; elsewhere FS-1685 gives a few vertices of small islands the more likely "
        f"of two labels: at most {max(default)} of {worst['vertices']:,} vertices on the {len(spread)} annotations of the classic "
        "stream (below).",
        "",
        "## The default beside FreeSurfer's own spread",
        "",
        "recon-all gives the seed 1234, which orders the vertices of the relabelling. `validation/probes/fs-ca-label/spread.py`: "
        "the vertices labelled differently from recon-all's annotation by the default, and by the official program itself "
        "with three other seeds:",
        "",
        "| annotation | the default, vertices (largest of 12) | FreeSurfer with another seed (36 runs) |",
        "|---|---|---|",
    ]  # fmt: skip
    for name in atlases:
        rows = [r for r in spread if r["atlas"] == name]
        v = [x[0] for r in rows for x in r["seeds"].values()]
        p = [100 * x[0] / r["vertices"] for r in rows for x in r["seeds"].values()]
        md.append(
            f"| `{name}` | 0 to {max(r['default'][0] for r in rows)} | {min(v)} to {max(v)} ({min(p):.2f} to {max(p):.2f} %) |"
        )
    md += [
        "",
        f"The default's change is under {100 * max(d / r['vertices'] for d, r in zip(default, spread, strict=True)):.3f} % of the "
        f"vertices; another seed changes {100 * min(seeds):.2f} to {100 * max(seeds):.2f} %.",
        "",
        "## The whole program against the official one",
        "",
        "The open probe `validation/investigations/freesurfer-mris-ca-label-probe/compare.py --random 300` (its README): every "
        "option, message and failure, and 300 small atlases drawn at random; the exit status, both streams (but of three "
        "cases that print what FreeSurfer's memory held, with `reproduce`) and every "
        f"file: `reproduce` {rep.get('SAME', 0)} the same, {rep.get('DIFFERS', 0)} different; `fix` {fix.get('SAME', 0)} the same, "
        f"{fix.get('FIXED', 0)} different with a notice, {fix.get('DIFFERS', 0)} without one"
        + (" (COMPARE-PASS)." if "COMPARE-PASS" in log else "."),
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_ca_label_golden.rs`: eight cases on a subject of 578 vertices "
        "with its own atlases and icosahedra, made with whole numbers, on every platform: `reproduce` "
        f"`{golden['reproduce']}` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `{golden['fix']}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRIS_CA_LABEL_CASES`, ds000005, left hemisphere, one thread; the rule: at most 10 % "
        "above FreeSurfer's peak plus 8 MiB):",
        "",
        *[
            f"- `{m['case']}` ({m['mode']}): larmorx {m['larmorx_mib']} MiB, FreeSurfer {m['freesurfer_mib']} MiB."
            for m in memory
        ],
        "",
        "## Speed",
        "",
        "`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in one memory box at the same "
        f"thread count (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds; {a.load}:",
        "",
        "| step | 1 thread: FreeSurfer / larmorx | 4 threads | 8 threads |",
        "|---|---|---|---|",
        *[
            f"| {k} | "
            + " | ".join(f"{t[n]['official_s']} / {t[n]['port_s']}" if n in t else "-" for n in ("1", "4", "8"))
            + " |"
            for k, t in sorted(speed.items())
        ],
        "",
        "Together: "
        + "; ".join(
            f"{n} thread{'s' if n != '1' else ''} {total(n, 'port_s') / total(n, 'official_s'):.2f} of FreeSurfer's time"
            for n in ("1", "4", "8")
            if total(n, "official_s") > 0
        )
        + ".",
        "",
        "## Defects",
        "",
        "FS-1681 to FS-1697 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-ca-label.md`).",
        "",
    ]  # fmt: skip
    (out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({a.commit})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
