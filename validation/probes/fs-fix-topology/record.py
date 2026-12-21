# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's validation record from the replica's runs: ``docs/validation/freesurfer-mris-fix-topology.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mris_fix_topology`` steps with ``reproduce`` (the replay tool's
first output line per step), the default mode's surfaces against ``reproduce``'s
(``surfdiff.py``'s lines), the messages against recon-all.log (``cmplog.py``'s lines),
``prog.py --compare``'s output (the golden cases, official against the port) and ``--extra``'s, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), the timings of
``validation/probes/fs-speed/time_steps.py`` (its ``--json``) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-fix-topology/record.py --replay-reproduce <out> \\
        --fix-surfaces <out> --logs <out> --golden-log <compare.log> --extra-log <extra.log> \\
        --memory <memory.log> --times <times.json> --golden <sha> --golden-fix <sha> \\
        --beside "<what else ran during the timings>"
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
import subprocess
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
NAME = "freesurfer-mris-fix-topology"
STEP = re.compile(
    r"^(\S+) (\S+) \((\w+), (\d+) thread\): (\w+); exit (\d+) recorded, (\d+) replayed; "
    r"([\d.]+) s recorded, ([\d.]+) s now$",
    re.M,
)
CASE = re.compile(r"^case (\d+): exit (\d+), .*?(SAME|DIFF)", re.M)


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


def replays(path: Path) -> dict:
    """The ``mris_fix_topology`` steps of the replay output: verdicts and times."""
    rows = [m.groups() for m in STEP.finditer(path.read_text(encoding="utf-8"))]
    return {
        "runs": sorted({r[0] for r in rows}),
        "steps": len(rows),
        "verdicts": dict(Counter(r[4] for r in rows)),
        "seconds": {
            "recorded": round(sum(float(r[7]) for r in rows), 1),
            "replayed": round(sum(float(r[8]) for r in rows), 1),
        },
    }


def speed(rows: list) -> list:
    """Per thread count: the steps, the sums of each step's median over the rounds, the rounds."""
    out = []
    for n in sorted({r["threads"] for r in rows}):
        sel = [r for r in rows if r["threads"] == n]
        fs = [statistics.median(r["freesurfer"]) for r in sel]
        po = [statistics.median(r["port"]) for r in sel]
        out.append(
            {
                "threads": n,
                "steps": len(sel),
                "rounds": min(len(r["port"]) for r in sel),
                "runs": sorted({r["run"] for r in sel}),
                "freesurfer_s": round(sum(fs), 2),
                "port_s": round(sum(po), 2),
                "port_faster_in_every_step": all(p < f for p, f in zip(po, fs, strict=True)),
                "step_medians_s": {
                    "freesurfer": [round(min(fs), 2), round(max(fs), 2)],
                    "port": [round(min(po), 2), round(max(po), 2)],
                },
                "exit_ok": all(r["exit_ok"] for r in sel),
            }
        )
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--replay-reproduce", type=Path, required=True)
    ap.add_argument("--fix-surfaces", type=Path, required=True)
    ap.add_argument("--logs", type=Path, required=True)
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
    rep = {"reproduce": replays(a.replay_reproduce)}
    fixrows = a.fix_surfaces.read_text(encoding="utf-8").splitlines()
    fix = {
        "steps": len(fixrows),
        "same_as_reproduce": sum("moved 0 of" in r for r in fixrows),
        "same_faces_moved": sum("same faces; vertices moved" in r and "moved 0 of" not in r
                                for r in fixrows),
        "other_topology": sum("topology differs" in r or "faces differ" in r for r in fixrows),
    }  # fmt: skip
    logrows = a.logs.read_text(encoding="utf-8").splitlines()
    logs = {"steps": len(logrows), "same": sum(" LOG SAME " in r for r in logrows)}
    extra_text = a.extra_log.read_text(encoding="utf-8")
    extra = [
        {"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]}
        for c in CASE.findall(extra_text)
    ]
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", a.golden_log.read_text("utf-8"))
    official = m[1] if m else ""
    golden_text = a.golden_log.read_text(encoding="utf-8")
    cases = [
        {"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]}
        for c in CASE.findall(golden_text)
    ]
    compare = "COMPARE-PASS" in golden_text
    memory = []
    pat = re.compile(
        r"(mris_fix_topology \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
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
    times = speed(json.loads(a.times.read_text(encoding="utf-8")))
    payload = {
        "name": NAME,
        "tool": "mris_fix_topology (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mris_fix_topology/: the "
        "program) on larmorx-freesurfer-defect (utils/mrisurf_defect.cpp: the defects, the corrected "
        "surface, the statistics, the genetic search, the end of MRIScorrectTopology), "
        "larmorx-freesurfer-surf and larmorx-freesurfer-deform (MRISsmoothOnSphere, mrisAddFace, "
        "MRISremoveRippedSurfaceElements, MRISremoveIntersections), the larmorx-freesurfer program; "
        "the genetic search's path (-ga, recon-all's call) whole",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_fix_topology) "
        "and its recon-all runs' recorded mris_fix_topology steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "fix_surfaces": fix,
        "messages": logs,
        "extra_cases": extra,
        "extra_compare_pass": "COMPARE-PASS" in extra_text,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": compare,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_fix_topology` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-fix-topology/record.py` (queue items "
        "3.4-09 and 3.4-18 to 3.4-24; the genetic search's path whole: the greedy and random "
        "searches, `-add`, `-mappings`, `-save` not ported yet).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mris_fix_topology ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's two calls in both streams (`-threads 1 -mgz -sphere qsphere.nofix -inflated "
        "inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <subject> lh` and `rh`) "
        "replayed by the replay tool on each recorded run (`?h.orig.premesh` and the three defect "
        "files compared, FreeSurfer's provenance aside: the creation stamp), one thread:",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not; "
            f"{r['seconds']['replayed']:.1f} s in all (recorded {r['seconds']['recorded']:.1f} s, "
            "FreeSurfer at 1 thread: recon-all's `-threads 1`)."
        )
    lines += [
        f"- The messages (standard output and error, merged) against recon-all.log's (as "
        "multisets of lines; paths, times and larmorx's notices aside; `cmplog.py`): "
        f"**{logs['same']} of {logs['steps']}** the same.",
        f"- The default mode (larmorx's correctly rounded maths; its surface against `reproduce`'s, "
        f"`surfdiff.py`): {fix['same_as_reproduce']} of {fix['steps']} the same surface, "
        f"{fix['same_faces_moved']} the same faces with vertices moved, {fix['other_topology']} "
        "another retessellation (the genetic search's path follows the last bit of a fitness).",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_fix_topology_golden.rs`: "
        f"{len(cases)} cases on a subject made with exact arithmetic (written by the example "
        "`fs_fix_topology_golden`: a 98-vertex sphere with a handle, genus 1, as white, inflated "
        "and sphere surfaces; 32^3 brain and white-matter volumes): recon-all's call with `-niters "
        "3 -patches 4` (one defect retessellated), a missing subject, no hemisphere; on every "
        f"platform: `reproduce` `{a.golden}`; the official program's value on the same inputs "
        f"(`prog.py --golden`, one thread): `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); case by case (`prog.py "
        f"--compare`): {sum(c['verdict'] == 'SAME' for c in cases)} of {len(cases)} the same. "
        f"The default `{a.golden_fix}`. Further cases (`prog.py --extra --compare`: the verbose "
        "modes, `-intersect 1`, `-correct_defect 0`, `-wi -suffix .x`, `-int`, recon-all's whole "
        "call, `-patches 3`, `-eliminate 0`, `-select 0`, `-unmri 0`, `-seed 7`, `-generations 2`, "
        "`-smooth 1 -match 0`, `-diagonly`): "
        f"{sum(c['verdict'] == 'SAME' for c in extra)} of {len(extra)} the same as the official "
        "program.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_fix_topology_replica_needs_no_more_memory_"
        "than_freesurfer` (recon-all's right-hemisphere call on ds000005 sub-01's classic "
        "inputs, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):",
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
        "`validation/probes/fs-speed/time_steps.py`: recorded steps (recon-all's call with "
        "`-threads <n>`), FreeSurfer's program and the port alternating in the same rounds at the "
        "same thread count (`-threads`, `OMP_NUM_THREADS` for FreeSurfer, whose volume term runs "
        "on OpenMP threads; `--n-threads` and `-threads` for the port), each step's median over "
        "the rounds, summed. Beside "
        f"the timings: {a.beside or 'not stated'}.",
        "",
    ]
    for t in times:
        lines.append(
            f"- {t['threads']} thread{'s' if t['threads'] > 1 else ''}: {t['steps']} steps, "
            f"{t['rounds']} rounds; FreeSurfer {t['freesurfer_s']:.2f} s, port "
            f"**{t['port_s']:.2f} s** (each step {t['step_medians_s']['port'][0]:.2f} to "
            f"{t['step_medians_s']['port'][1]:.2f} s against "
            f"{t['step_medians_s']['freesurfer'][0]:.2f} to "
            f"{t['step_medians_s']['freesurfer'][1]:.2f} s; the port faster in every step: "
            f"{'yes' if t['port_faster_in_every_step'] else 'no'}; exit statuses as recorded: "
            f"{'yes' if t['exit_ok'] else 'NO'})."
        )
    (a.out / f"{NAME}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 1 if stamp.endswith("-dirty") else 0


if __name__ == "__main__":
    raise SystemExit(main())
