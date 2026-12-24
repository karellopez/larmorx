# SPDX-License-Identifier: Apache-2.0
"""mris_fix_topology's validation record from the replica's runs: ``docs/validation/freesurfer-mris-fix-topology.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mris_fix_topology`` steps with ``reproduce`` and by default (the
replay tool's first output line per step), the surfaces with ``--rounding exact`` against
``reproduce``'s (``surfdiff.py``'s lines, of the default until 2026-12-23, when it was exact), the messages against recon-all.log (``cmplog.py``'s lines),
``prog.py --compare``'s output (the golden cases, official against the port), ``--extra``'s,
``--greedy``'s and ``--save``'s, ``greedy.py``'s output (the default search on the recorded steps'
inputs), ``save_cases.py``'s and ``env_cases.py``'s, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), the timings of
``validation/probes/fs-speed/time_steps.py`` (its ``--json``) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-fix-topology/record.py --replay-reproduce <out> \\
        --replay-fix <out> \\
        --fix-surfaces <out> --logs <out> --golden-log <compare.log> --extra-log <extra.log> \\
        --greedy-golden-log <compare.log> --save-golden-log <compare.log> \\
        --crossing-golden-log <compare.log> --crossings <crossings.py's --json> \\
        --greedy-log <greedy.py's> --save-log <save_cases.py's> --env-log <env_cases.py's> \\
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
SAVE = re.compile(r"^case (\d+) \[(\w+)\] (.*?): exit (\d+), (\d+) files (SAME|DIFF)", re.M)
GREEDY = re.compile(
    r"^(\S+) (\d+) ([lr]h) \[.*?\]: official exit (\d+); reproduce exit (\d+), streams (\w+), "
    r"outputs (\S+) \(([\d.]+) s\)(?:; fix exit (\d+), outputs (\S+) \(([\d.]+) s\))?; "
    r"official (?:([\d.]+) s|(.*))$",
    re.M,
)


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


def golden(path: Path) -> dict:
    """``prog.py --golden --compare``'s output: the official program's value and the cases."""
    text = path.read_text(encoding="utf-8")
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", text)
    return {
        "official": m[1] if m else "",
        "cases": [
            {"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]}
            for c in CASE.findall(text)
        ],
        "compare_pass": "COMPARE-PASS" in text,
    }


def default_search(path: Path) -> dict:
    """``greedy.py --fix``'s lines: the default (greedy) search on the recorded steps' inputs."""
    rows = [m.groups() for m in GREEDY.finditer(path.read_text(encoding="utf-8"))]
    timed = [r for r in rows if r[11]]
    return {
        "steps": len(rows),
        "reproduce_same": sum(r[3] == r[4] and r[5] == "SAME" and set(r[6]) == {"="} for r in rows),
        "fix_outputs_same": sum(r[9] is not None and set(r[9]) == {"="} for r in rows),
        "seconds": {
            "steps": len(timed),
            "official": round(sum(float(r[11]) for r in timed), 1),
            "port": round(sum(float(r[7]) for r in timed), 1),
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
    ap.add_argument("--replay-fix", type=Path, required=True)
    ap.add_argument("--fix-surfaces", type=Path, required=True)
    ap.add_argument("--logs", type=Path, required=True)
    ap.add_argument("--golden-log", type=Path, required=True)
    ap.add_argument("--extra-log", type=Path, required=True)
    ap.add_argument("--greedy-golden-log", type=Path, required=True)
    ap.add_argument("--save-golden-log", type=Path, required=True)
    ap.add_argument("--crossing-golden-log", type=Path, required=True)
    ap.add_argument("--crossings", type=Path, required=True)
    ap.add_argument("--greedy-log", type=Path, required=True)
    ap.add_argument("--save-log", type=Path, required=True)
    ap.add_argument("--env-log", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    ap.add_argument(
        "--commit",
        default="",
        help="the clean commit of the program that ran, where HEAD is a later one",
    )
    a = ap.parse_args(argv)
    stamp = a.commit or commit()
    rep = {"reproduce": replays(a.replay_reproduce), "fix": replays(a.replay_fix)}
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
    main_golden = golden(a.golden_log)
    official, cases = main_golden["official"], main_golden["cases"]
    others = {
        "greedy": golden(a.greedy_golden_log),
        "save": golden(a.save_golden_log),
        "crossing": golden(a.crossing_golden_log),
    }
    crossings = json.loads(a.crossings.read_text(encoding="utf-8"))
    default = default_search(a.greedy_log)
    saved = [
        {"case": int(c[0]), "mode": c[1], "options": c[2], "official_exit": int(c[3]),
         "files": int(c[4]), "verdict": c[5]}
        for c in SAVE.findall(a.save_log.read_text(encoding="utf-8"))
    ]  # fmt: skip
    env_text = a.env_log.read_text(encoding="utf-8")
    env = {
        "compared": len(re.findall(r": (?:SAME|DIFF)$", env_text, re.M)),
        "same": len(re.findall(r": SAME$", env_text, re.M)),
        "pass": "ENV-PASS" in env_text,
    }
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
        "surface, the statistics, the genetic, random and greedy searches, -save's files, the end of "
        "MRIScorrectTopology), "
        "larmorx-freesurfer-surf and larmorx-freesurfer-deform (MRISsmoothOnSphere, mrisAddFace, "
        "MRISremoveRippedSurfaceElements, MRISremoveIntersections), the larmorx-freesurfer program; "
        "the whole program: every option (-mappings, which always crashes in FreeSurfer 8.2.0, is "
        "an error by default: FS-1579)",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_fix_topology) "
        "and its recon-all runs' recorded mris_fix_topology steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "exact_rounding_surfaces": fix,
        "crossings": crossings,
        "messages": logs,
        "extra_cases": extra,
        "extra_compare_pass": "COMPARE-PASS" in extra_text,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": main_golden["compare_pass"],
        "other_golden": others,
        "default_search": default,
        "save_cases": saved,
        "env_cases": env,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    sec = default["seconds"]
    timed = (
        f"; the port {sec['port']:.1f} s against FreeSurfer's {sec['official']:.1f} s on the "
        f"{sec['steps']} steps whose official run was not served by the oracle-output cache"
        if sec["steps"]
        else " (the official runs served by the oracle-output cache: not timed)"
    )
    lines = [
        "# Validation: FreeSurfer's `mris_fix_topology` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-fix-topology/record.py` (queue items "
        "3.4-09 and 3.4-18 to 3.4-24: the whole program).",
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
        "- `fix` is the default: it computes with the C library's own functions, as FreeSurfer's build "
        "does (the user's decision of 2026-12-23). One correction changes these steps: the faces that cut "
        "each other are taken out of the surface that is written (FS-1756, below). The defect files are "
        "FreeSurfer's in every step.",
        "- `reproduce` leaves out the runs at one thread (`-1thread`): their calls and inputs are the classic runs'.",
        "- With the exactly rounded functions (`--rounding exact`; the default until then; the surface "
        f"against `reproduce`'s, `surfdiff.py`): {fix['same_as_reproduce']} of {fix['steps']} the same surface, "
        f"{fix['same_faces_moved']} the same faces with vertices moved, {fix['other_topology']} "
        "another retessellation (the genetic search's path follows the last bit of a fitness).",
        "",
        "## The faces that cut each other (FS-1756)",
        "",
        "FreeSurfer's last step takes them out of other positions than those it writes, so its files hold "
        f"them: {min(c['crossing_faces'] for c in crossings)} to "
        f"{max(c['crossing_faces'] for c in crossings)} faces in the {len(crossings)} recorded files, "
        f"{statistics.median(c['crossing_faces'] for c in crossings):g} in the middle. larmorx's default "
        "takes them out of the file. `crossings.py`: its surface is the one that FreeSurfer's own program "
        "`mris_remove_intersection` makes of FreeSurfer's file, within 0.0001 mm at every vertex, in "
        f"**{sum(c['same_as_mris_remove_intersection'] for c in crossings)} of {len(crossings)}**. "
        f"{sum(c['left'] == 0 for c in crossings)} files hold none any more; in the others FreeSurfer's "
        f"method gives up with {min((c['left'] for c in crossings if c['left']), default=0)} to "
        f"{max(c['left'] for c in crossings)} left, fewer than there were. "
        f"{min(c['moved'] for c in crossings)} to {max(c['moved'] for c in crossings)} vertices of "
        f"{min(c['vertices'] for c in crossings):,} to {max(c['vertices'] for c in crossings):,} moved, by "
        f"{min(c['median_mm'] for c in crossings):.2f} to {max(c['median_mm'] for c in crossings):.2f} mm in "
        f"the middle and {max(c['largest_mm'] for c in crossings):.1f} at most (the point of a spike).",
        "",
        "The program's default (no `-ga`: the greedy search, then `-add`'s division of long "
        "edges), which recon-all never calls, on the same steps' rebuilt inputs (`greedy.py`, "
        "the official program against the port, one thread): "
        f"**{default['reproduce_same']} of {default['steps']}** the same with `reproduce` (exit "
        "status, messages and the four outputs), the outputs the same in the default mode too on "
        f"{default['fix_outputs_same']}, where there is nothing to take out, and all but the surface (FS-1756) on the "
        f"others{timed}.",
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
        "`-smooth 1 -match 0`, `-diagonly`, the greedy and random searches, `-variable 1`, "
        "`-patches 0`): "
        f"{sum(c['verdict'] == 'SAME' for c in extra)} of {len(extra)} the same as the official "
        "program.",
        "",
        "Three more golden tests on the same inputs: `mris_fix_topology_crossing_golden.rs` (a white surface "
        "that crosses itself, without and with `-int`; the official program's value "
        f"`{others['crossing']['official']}`, "
        f"{sum(c['verdict'] == 'SAME' for c in others['crossing']['cases'])} of "
        f"{len(others['crossing']['cases'])} cases the same; the default another surface without the "
        "crossings), `mris_fix_topology_greedy_golden.rs` (the greedy "
        f"search; the official program's value `{others['greedy']['official']}`, "
        f"{sum(c['verdict'] == 'SAME' for c in others['greedy']['cases'])} of "
        f"{len(others['greedy']['cases'])} cases the same) and `mris_fix_topology_save_golden.rs` "
        f"(`-save`, `-movie`, `-mappings`; `{others['save']['official']}`, "
        f"{sum(c['verdict'] == 'SAME' for c in others['save']['cases'])} of "
        f"{len(others['save']['cases'])}).",
        "",
        "`-save`, `-movie` and `-mappings` case by case (`save_cases.py`, every file either side "
        "writes compared): "
        f"{sum(c['verdict'] == 'SAME' for c in saved)} of {len(saved)} cases the same "
        f"({sum(c['files'] for c in saved)} files, up to "
        f"{max((c['files'] for c in saved), default=0)} in one run; the end's orientation files on "
        "inputs with a face turned inside out; `-mappings` with FreeSurfer's status 139). The "
        "environment's switches (`env_cases.py`: `FS_DEBUG_PATCH`, "
        "`FREESURFER_intersectDefectEdges_stats`, `_old`, `_new`): "
        f"{env['same']} of {env['compared']} the same. The genetic search's diagnostic snapshot "
        "(bit 0x1000000) has the port's own test only: no official program runs with a diagnostic "
        "level, since its licence check would print the licence file.",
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
