# SPDX-License-Identifier: Apache-2.0
"""The longitudinal programs' validation record: ``docs/validation/freesurfer-longitudinal.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replicas' probe results).

Reads ``check.py``'s JSON files (one per seed), ``check.py --golden``'s output and ``real.py``'s JSON;
every number and verdict of the page comes from them.

    python -P validation/probes/fs-longitudinal/record.py --check <json>... --golden <log> --real <json> --commit <sha>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
NAME = "freesurfer-longitudinal"
PROGRAMS = {
    "mri_concatenate_lta": "N-07",
    "mri_diff": "N-09",
    "mri_map_cpdat": "3.7-20",
    "mri_fuse_segmentations": "3.7-18",
    "mri_compile_edits": "3.7-19",
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--check", type=Path, nargs="+", required=True)
    ap.add_argument("--golden", type=Path, required=True)
    ap.add_argument("--real", type=Path, required=True)
    ap.add_argument("--commit", required=True)
    a = ap.parse_args()
    seeds = [json.loads(p.read_text(encoding="utf-8")) for p in a.check]
    golden = a.golden.read_text(encoding="utf-8")
    sums = dict(re.findall(r"^golden (\w+) (\w{64})", golden, re.M))
    ncases = int(re.search(r"\((\d+) cases\)", golden)[1])
    real = json.loads(a.real.read_text(encoding="utf-8"))
    totals: dict[str, dict[str, int]] = {}
    for p in PROGRAMS:
        t = totals[p] = {}
        for s in seeds:
            for k, v in s["programs"].get(p, {}).items():
                t[k] = t.get(k, 0) + v
    rec = {
        "tools": list(PROGRAMS),
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": ", ".join(PROGRAMS.values()),
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "seeds": [{"seed": s["seed"], "cases": s["cases"], "skipped": s["skipped"]} for s in seeds],
        "programs": totals,
        "golden": {"cases": ncases, **sums},
        "real": real,
    }
    out = REPO / "docs" / "validation"
    (out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def row(p: str) -> str:
        t = totals[p]
        cells = [
            t.get(k, 0)
            for k in (
                "cases",
                "reproduce_same",
                "skipped",
                "reproduce_differ",
                "fix_noted",
                "fix_differ",
            )
        ]
        return f"| `{p}` | " + " | ".join(f"{c:,}" for c in cells) + " |"

    def call(c: dict) -> str:
        s, m = c["seconds"], c["memory_mib"]
        words = c["call"] if len(c["call"]) < 90 else c["call"][:87] + "..."
        return (
            f"| `{words}` | {c['reproduce']} | {c['fix']} | {s['fs']:.2f} | {s['port']:.2f} | {m['fs']:.0f} | "
            f"{m['port']:.0f} |"
        )

    loads = [c["load"] for c in real["calls"].values()]
    md = [
        "# Validation: the longitudinal stream's last programs (FreeSurfer, replicas)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` with "
        "`validation/probes/fs-longitudinal/record.py`.",
        "",
        "`mri_concatenate_lta`, `mri_map_cpdat` and `mri_fuse_segmentations` (`recon-all -long`, `-base`), `mri_diff` "
        "(`mri_add_new_tp`, `-base`) and `mri_compile_edits` (`-show-edits`): "
        "crates-freesurfer/larmorx-freesurfer-volumes, the larmorx-freesurfer program.",
        "",
        "## Against FreeSurfer's programs",
        "",
        "`check.py` (its README), seeds "
        + " and ".join(f"{s['seed']} ({s['cases']:,} cases)" for s in seeds)
        + ": exit status, both streams and every file. Not compared: FreeSurfer crashes, or reads memory it does "
        "not own. By default a result differs only with a notice that names the defect.",
        "",
        "| program | cases | reproduce: same | not compared | different | default: different, noted | without a notice |",
        "|---|---|---|---|---|---|---|",
        *[row(p) for p in PROGRAMS],
        "",
        "## On a head's own volumes",
        "",
        f"`real.py` on `{real['run']}`'s volumes (256 voxels a side), one thread on both sides, medians of "
        f"{real['rounds']} rounds, FreeSurfer and larmorx in turn; the machine's load {min(loads):.0f} to {max(loads):.0f}: "
        "first estimates of the times.",
        "",
        "| call | reproduce | default | FreeSurfer, s | larmorx, s | FreeSurfer, MiB | larmorx, MiB |",
        "|---|---|---|---|---|---|---|",
        *[call(c) for c in real["calls"].values()],
        "",
        "## Golden cases",
        "",
        f"`tests/longitudinal_golden.rs`: {ncases} cases on volumes of a few voxels, on every platform: `reproduce` "
        f"`{sums['OFFICIAL_SHA256']}` (FreeSurfer's programs on the same inputs), default `{sums['FIX_SHA256']}`. "
        "`tests/fs_longitudinal_official.rs`: seed 1's 700 cases.",
        "",
        "## Defects",
        "",
        "FS-2086 to FS-2095, FS-2098, FS-2100 to FS-2102 (`docs/findings/upstream-defects.md`; "
        "`docs/findings/freesurfer-longitudinal.md`).",
        "",
    ]
    (out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({a.commit})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
