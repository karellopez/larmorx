# SPDX-License-Identifier: Apache-2.0
"""mris_defects_pointset's validation record from the replica's runs: ``docs/validation/freesurfer-mris-defects-pointset.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads ``prog.py --real``'s, ``--golden``'s and ``--extra``'s output, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), ``prog.py --time``'s JSON and the golden
values, and writes the record with the commit it was made from (a clean one: a record stamped
``-dirty`` is redone).

    python -P validation/probes/fs-defects-pointset/record.py --real-log <real.log> \\
        --golden-log <golden.log> --extra-log <extra.log> --memory <memory.log> \\
        --times <times.json> --golden <sha> --golden-fix <sha> \\
        --beside "<what else ran during the timings>"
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
NAME = "freesurfer-mris-defects-pointset"
CALL = re.compile(
    r"^(\S+) (lh|rh) (\w+): (SAME|DIFF) \(exit (\d+)\)(?:; official == recorded (\w+))?$", re.M
)
SIDE = re.compile(r"^(official|reproduce|fix): exit (\d+), big.json \S+, (\d+) points$", re.M)


def commit() -> str:
    head = subprocess.run(
        ["git", "-C", str(REPO), "rev-parse", "--short=12", "HEAD"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    dirty = subprocess.run(
        ["git", "-C", str(REPO), "status", "--porcelain", "--untracked-files=no"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    return head + ("-dirty" if dirty else "")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--real-log", type=Path, required=True)
    ap.add_argument("--golden-log", type=Path, required=True)
    ap.add_argument("--extra-log", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    calls = [m.groups() for m in CALL.finditer(a.real_log.read_text(encoding="utf-8"))]
    recorded = [c for c in calls if c[2] == "recorded"]
    real = {
        "runs": sorted({c[0] for c in calls}),
        "calls": len(calls),
        "same": sum(c[3] == "SAME" for c in calls),
        "recorded_calls": len(recorded),
        "official_equals_recorded": sum(c[5] == "True" for c in recorded),
        "forms": sorted({c[2] for c in calls}),
    }
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", a.golden_log.read_text("utf-8"))
    official = m[1] if m else ""
    extra = {
        s[0]: {"exit": int(s[1]), "points": int(s[2])}
        for s in SIDE.findall(a.extra_log.read_text("utf-8"))
    }
    memory = []
    pat = re.compile(
        r"mris_defects_pointset (\S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
    )
    for mm in pat.finditer(a.memory.read_text(encoding="utf-8")):
        memory.append(
            {
                "case": mm[1],
                "mode": mm[2],
                "larmorx_mib": float(mm[3]),
                "freesurfer_mib": float(mm[4]),
            }
        )
    times = json.loads(a.times.read_text(encoding="utf-8"))
    speed = []
    for n in sorted(times, key=int):
        t = times[n]
        fs = list(t["medians"]["freesurfer"].values())
        po = list(t["medians"]["port"].values())
        speed.append(
            {
                "threads": int(n),
                "calls": t["calls"],
                "rounds": t["rounds"],
                "freesurfer_s": round(t["total"]["freesurfer"], 2),
                "port_s": round(t["total"]["port"], 2),
                "port_faster_in_every_call": t["port_faster_every_call"],
                "call_medians_s": {
                    "freesurfer": [round(min(fs), 3), round(max(fs), 3)],
                    "port": [round(min(po), 3), round(max(po), 3)],
                },
                "exit_ok": t["exits_ok"],
            }
        )
    payload = {
        "name": NAME,
        "tool": "mris_defects_pointset (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mris_defects_pointset/) on "
        "larmorx-freesurfer-surf (MRISread, MRISlabel2Mask) and larmorx-freesurfer-io (MRIread, "
        "LabelRead, the point-set writers), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program "
        "($FREESURFER_HOME/bin/mris_defects_pointset) and the point sets its recon-all runs "
        "recorded (oracles/freesurfer-8.2.0/runs/, surf/?h.defects.pointset)",
        "real": real,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "extra": extra,
        "memory": memory,
        "speed": {"rows": speed, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_defects_pointset` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-defects-pointset/record.py` (queue item "
        "3.4-30; the whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mris_defects_pointset ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded calls",
        "",
        "recon-all runs the program only inside `defect2seg --s <subject> --cortex` (`-s "
        "surf/<hemi>.orig.nofix -d surf/<hemi>.defect_labels -o surf/<hemi>.defects.pointset "
        "--label label/<hemi>.nofix.cortex.label`). `validation/probes/fs-defects-pointset/"
        "prog.py --real`: that call on each recorded run's own files, both hemispheres, the "
        "official program against the port with `reproduce` and with the default (exit status, "
        "both streams with the `#VMPC#` peak masked, the point set byte for byte), one thread; "
        "on three runs also without `--label` and with `-c`:",
        "",
        f"- {real['calls']} calls on {len(real['runs'])} runs ({', '.join(real['forms'])}): "
        f"**{real['same']} the same** in both modes.",
        f"- The official point set equal to the run's recorded `surf/<hemi>.defects.pointset`: "
        f"{real['official_equals_recorded']} of {real['recorded_calls']}.",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_defects_pointset_golden.rs`: "
        "20 cases on inputs made with integer arithmetic (written by the example "
        "`fs_defects_pointset_golden`: `mris_extract_main_component`'s tessellated 32^3 volume "
        "with a valid geometry and its 13-vertex triangle surface without one; float, int and "
        "curvature overlays with defects 1, 2 and 4, numbers between 0 and 1 with and without "
        "whole defects (FS-1398), NaN from its bits, 3e9, -5, 2.5, -0.5 (FS-17); a label, a label "
        "beyond the surface (FS-1399), an output in a missing folder (FS-1400), `-c` and "
        "`--control`, a short overlay, missing surface, overlay and label, no argument, `-h`, a "
        "missing `-o`, an unknown option, `--version`, a geometry with voxel size 0), on every "
        "platform at 1 and 4 threads: `reproduce` "
        f"`{a.golden}`; the official program's value on the same inputs (`prog.py --golden`): "
        f"`{official}` ({'the same' if official == a.golden else 'DIFFERENT'}); the default "
        f"`{a.golden_fix}`.",
        "",
        "## The case the golden test cannot hold",
        "",
        "`prog.py --extra`: a defect number of 16,777,220 on the 13-vertex surface (FS-1398: "
        "FreeSurfer's `float` minus 1 rounds back up, the vertex is placed past its list of "
        "16,777,220 defects):",
        "",
    ]
    for side, e in extra.items():
        lines.append(f"- {side}: exit {e['exit']}, {e['points']} points.")
    lines += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_defects_pointset_replica_needs_no_more_"
        "memory_than_freesurfer` (`defect2seg`'s two calls on ds000005 sub-01's classic files, "
        "one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for mm in memory:
        lines.append(
            f"- {mm['case']} ({mm['mode']}): {mm['larmorx_mib']:.1f} MiB, FreeSurfer "
            f"{mm['freesurfer_mib']:.1f} MiB."
        )
    lines += [
        "",
        "## Speed",
        "",
        "`prog.py --time`: the recorded call on four runs (both hemispheres), FreeSurfer's "
        "program and the port alternating in the same rounds at the same thread count "
        "(`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` "
        "for the port), each call's median over the rounds, summed. Beside the timings: "
        f"{a.beside or 'not stated'}.",
        "",
    ]
    for t in speed:
        lines.append(
            f"- {t['threads']} thread{'s' if t['threads'] > 1 else ''}: {t['calls']} calls, "
            f"{t['rounds']} rounds; FreeSurfer {t['freesurfer_s']:.2f} s, port "
            f"**{t['port_s']:.2f} s** (each call {t['call_medians_s']['port'][0]:.3f} to "
            f"{t['call_medians_s']['port'][1]:.3f} s against "
            f"{t['call_medians_s']['freesurfer'][0]:.3f} to "
            f"{t['call_medians_s']['freesurfer'][1]:.3f} s; the port faster in every call: "
            f"{'yes' if t['port_faster_in_every_call'] else 'no'}; exit statuses 0: "
            f"{'yes' if t['exit_ok'] else 'no'})."
        )
    lines += [
        "",
        "## Defects",
        "",
        "FS-1398 (a number between 0 and 1, and one whose `float` minus 1 rounds up, placed in "
        "another defect than its count says), FS-1399 (a label beyond the surface: FreeSurfer "
        "crashes), FS-1400 (an unwritten point set ends with status 0); FS-17 for values beyond "
        "`int`. Each corrected by default, FreeSurfer's behaviour with `reproduce` "
        "(`docs/findings/freesurfer-mris-defects-pointset.md`, closed to clean-room implementers; "
        "the behaviour in `specs/mris_defects_pointset.md` §7).",
        "",
    ]
    (a.out / f"{NAME}.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
