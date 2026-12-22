# SPDX-License-Identifier: Apache-2.0
"""mris_curvature's validation record from the replica's runs: ``docs/validation/freesurfer-mris-curvature.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays' summary lines (``rsafe.sh``'s last line for each mode: recon-all's recorded
steps replayed by the port and compared with the recorded files), ``prog.py --real``'s output (the
recorded calls, official against the port in both modes, streams and files), ``prog.py --golden
--compare``'s output, ``prog.py --extra``'s output, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), ``prog.py --time``'s ``--json`` and the
golden values, and writes the record with the commit it was made from (a clean one: a record
stamped ``-dirty`` is redone).

    python -P validation/probes/fs-curvature/record.py --replays <summary lines file> \\
        --real <real.log> --golden-log <compare.log> --extra <extra.log> --memory <memory.log> \\
        --times <times.json> --golden <sha> --golden-fix <sha> --beside "<what else ran>"
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "freesurfer-mris-curvature"
PROGRAM = "mris_curvature"
REAL = re.compile(
    r"^(\S+) ((?:lh|rh) [\w-]+): (SAME|DIFF) \(exit (\d+)\)(?:; == the run's files (\w+))?$", re.M
)
CASE = re.compile(r"^case (\d+): exit (\d+), .*?(SAME|DIFF)", re.M)
EXTRA = re.compile(r"^([\w-]+): (SAME|DIFF[^;\n]*)(?:; the default (differs|is the same))?$", re.M)
REPLAY = re.compile(r"^\S+ (\w+) t(\d+) \(\w+\):\s+(\d+) \): REPRODUCED;\s+skipped: (\d+)", re.M)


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


def speed(result: dict) -> list:
    """Per thread count: the calls, the rounds, the sums of each call's median, and whether the
    port was faster in every call."""
    out = []
    for n, r in sorted(result.items(), key=lambda kv: int(kv[0])):
        fs, po = r["medians"]["freesurfer"], r["medians"]["port"]
        out.append(
            {
                "threads": int(n),
                "calls": r["calls"],
                "rounds": r["rounds"],
                "freesurfer_s": round(r["total"]["freesurfer"], 2),
                "port_s": round(r["total"]["port"], 2),
                "port_faster_in_every_call": r["port_faster_every_call"],
                "call_medians_s": {
                    "freesurfer": [round(min(fs.values()), 3), round(max(fs.values()), 3)],
                    "port": [round(min(po.values()), 3), round(max(po.values()), 3)],
                },
                "exit_ok": r["exits_ok"],
            }
        )
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--replays", type=Path, required=True)
    ap.add_argument("--real", type=Path, required=True)
    ap.add_argument("--golden-log", type=Path, required=True)
    ap.add_argument("--extra", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    replays = [
        {"mode": m[0], "threads": int(m[1]), "reproduced": int(m[2]), "skipped": int(m[3])}
        for m in REPLAY.findall(a.replays.read_text(encoding="utf-8"))
    ]
    real_text = a.real.read_text(encoding="utf-8")
    rows = REAL.findall(real_text)
    forms = Counter(r[1].split()[1] for r in rows)
    real = {
        "runs": sorted({r[0] for r in rows}),
        "calls": len(rows),
        "same": sum(r[2] == "SAME" for r in rows),
        "forms": dict(forms),
        "recorded_same_as_run": sum(r[4] == "True" for r in rows),
        "recorded_with_file": sum(r[4] != "" for r in rows),
        "pass": "REAL-PASS" in real_text,
    }
    golden_text = a.golden_log.read_text(encoding="utf-8")
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", golden_text)
    official = m[1] if m else ""
    cases = [
        {"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]}
        for c in CASE.findall(golden_text)
    ]
    extra_text = a.extra.read_text(encoding="utf-8")
    extra = [
        {"case": e[0], "verdict": e[1], "default": e[2] or "not compared"}
        for e in EXTRA.findall(extra_text)
    ]
    memory = []
    pat = re.compile(rf"({PROGRAM} \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)")
    for mm in pat.finditer(a.memory.read_text(encoding="utf-8")):
        memory.append(
            {
                "case": mm[1],
                "mode": mm[2],
                "larmorx_mib": float(mm[3]),
                "freesurfer_mib": float(mm[4]),
            }
        )
    times = speed(json.loads(a.times.read_text(encoding="utf-8")))
    payload = {
        "name": NAME,
        "tool": f"{PROGRAM} (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_curvature/: the program "
        "and MRIScomputeNeighbors) on larmorx-freesurfer-surf (MRISread, MRISreadPatch, the "
        "neighbourhoods, MRISsampleAtEachDistance, the second fundamental forms, the curvature "
        "indices, the total variation, the curvature selections, averaging, normalization and "
        "writer), -io (MRIwrite), the larmorx-freesurfer program",
        "reference": f"FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/{PROGRAM}) and "
        "the files its recon-all runs wrote (oracles/freesurfer-8.2.0/runs/)",
        "replays": replays,
        "real": real,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": "COMPARE-PASS" in golden_text,
        "extra": extra,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        f"# Validation: FreeSurfer's `{PROGRAM}` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-curvature/record.py` (queue item "
        "3.5-12; the whole program but `-param`).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        f"reproduce|fix] freesurfer {PROGRAM} ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps, replayed",
        "",
        "Every recorded call of recon-all (`mris_curvature -w -seed 1234 <hemi>.white.preaparc` and "
        "`mris_curvature -seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 <hemi>.inflated`, both "
        "hemispheres, six classic and six v8 runs and the six classic runs again at one thread; "
        "the classic and v8 runs recorded at 4 threads) replayed by the port in the subject "
        "folder as it was before the step (`larmorx_validation freesurfer-replay`), the two "
        "files compared with the recorded ones:",
        "",
    ]
    for r in replays:
        lines.append(
            f"- `{r['mode']}`, the port at {r['threads']} thread: **{r['reproduced']} "
            f"reproduced** (skipped for disk space: {r['skipped']})."
        )
    lines += [
        "",
        "## The recorded calls, official against the port",
        "",
        "The white call on every recorded run and the inflated call on every sixth, both "
        "hemispheres, in a copy of the surface as the step read it, run by the official program "
        "(one thread, through the oracle-output cache) and the port in both modes (`prog.py "
        "--real`): the exit status, both streams and the two files compared, and the official "
        "files against the run's own:",
        "",
        f"- {real['calls']} calls on {len(real['runs'])} runs ("
        + ", ".join(f"{v} {k}" for k, v in sorted(real["forms"].items()))
        + f"): **{real['same']} of {real['calls']} the same** in the official program, "
        "`reproduce` and the default (no defect is reached);",
        f"- the official files equal the run's own for **{real['recorded_same_as_run']} of "
        f"{real['recorded_with_file']}** calls.",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_curvature_golden.rs`: "
        f"{len(cases)} cases on surfaces made with exact arithmetic (written by the example "
        "`fs_curvature_golden`: a ball of unit voxels' boundary, a rounder copy in quarter steps, "
        "a patch of it): recon-all's two calls, every output kind, the averaging and "
        "normalizations, `-mgz`, the thresholds, `-nbrs`, `-vnum`, `-distance`, `-p`, the "
        "`-curvs` family, `-nparam`, `-param` on small maps, the help, the version options, the errors and the missing "
        "values (FS-1608); on every platform: "
        f"`reproduce` `{a.golden}`; the official program's value on the same inputs (`prog.py "
        f"--golden`, one thread): `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); case by case (`prog.py "
        f"--compare`): {sum(c['verdict'] == 'SAME' for c in cases)} of {len(cases)} the same. "
        f"The default (with FS-1605, FS-1606, FS-1609 and the unseeded draws, FS-04) `{a.golden_fix}`.",
        "",
        "## Linux-only cases",
        "",
        "`prog.py --extra`, the official program against the port in both modes:",
        "",
    ]
    for e in extra:
        verdict = "the same" if e["verdict"] == "SAME" else e["verdict"]
        lines.append(f"- {e['case']}: `reproduce` {verdict}; the default {e['default']}.")
    lines += [
        "",
        "## Memory",
        "",
        f"`tests/parity/test_memory_peak.py::test_{PROGRAM}_replica_needs_no_more_memory_than_"
        "freesurfer` (recon-all's two calls on ds000005 sub-01's classic left hemisphere, one "
        "thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):",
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
        "`prog.py --time`: recon-all's two calls on the runs timed (both hemispheres), FreeSurfer's program "
        "and the port alternating in the same rounds at the same thread count "
        "(`OMP_NUM_THREADS` for FreeSurfer, whose surface read and metric properties have OpenMP "
        "loops; the sampled distances are serial in both; `--n-threads` for the port), each call's "
        "median over the rounds, summed. Beside "
        f"the timings: {a.beside or 'not stated'}.",
        "",
    ]
    for t in times:
        lines.append(
            f"- {t['threads']} thread{'s' if t['threads'] > 1 else ''}: {t['calls']} calls, "
            f"{t['rounds']} rounds; FreeSurfer {t['freesurfer_s']:.2f} s, port "
            f"**{t['port_s']:.2f} s** (each call {t['call_medians_s']['port'][0]:.3f} to "
            f"{t['call_medians_s']['port'][1]:.3f} s against "
            f"{t['call_medians_s']['freesurfer'][0]:.3f} to "
            f"{t['call_medians_s']['freesurfer'][1]:.3f} s; the port faster in every call: "
            f"{'yes' if t['port_faster_in_every_call'] else 'no'}; exit statuses 0: "
            f"{'yes' if t['exit_ok'] else 'NO'})."
        )
    (a.out / f"{NAME}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 1 if stamp.endswith("-dirty") else 0


if __name__ == "__main__":
    raise SystemExit(main())
