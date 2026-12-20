# SPDX-License-Identifier: Apache-2.0
"""mris_remove_intersection's validation record from the replica's runs: ``docs/validation/freesurfer-mris-remove-intersection.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mris_remove_intersection`` steps (the replay tool's text
output, one file per mode: ``freesurfer-replay run <run> <step>`` for each recorded step),
``prog.py --compare``'s output (the golden cases, official against the port), the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), the timings of
``validation/probes/fs-speed/time_steps.py`` (its ``--json``) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-remove-intersection/record.py --replay-reproduce <out> \\
        --replay-fix <out> --golden-log <compare.log> \\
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
NAME = "freesurfer-mris-remove-intersection"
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
    """The ``mris_remove_intersection`` steps of one mode's replay output: verdicts and times."""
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
    ap.add_argument("--replay-fix", type=Path, required=True)
    ap.add_argument("--golden-log", type=Path, required=True)
    ap.add_argument("--memory", type=Path, required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    rep = {"reproduce": replays(a.replay_reproduce), "fix": replays(a.replay_fix)}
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
        r"(mris_remove_intersection \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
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
        "tool": "mris_remove_intersection (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mris_remove_intersection/) "
        "on larmorx-freesurfer-deform (src/intersect.rs: MRISremoveIntersections; src/hinges.rs: "
        "MRISremoveHighAngleHinges) and larmorx-freesurfer-surf (MRISread, mrisMarkIntersections, "
        "MRISmarkEdge, MRISwrite), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program "
        "($FREESURFER_HOME/bin/mris_remove_intersection) and its recon-all runs' recorded "
        "mris_remove_intersection steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": compare,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_remove_intersection` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-remove-intersection/record.py` (queue item 3.4-33; "
        "the whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mris_remove_intersection ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's two calls in both streams (`../surf/lh.orig ../surf/lh.orig`, in place, and "
        "the same with `rh.`) replayed by the replay tool on each recorded run (the written "
        "surfaces compared, FreeSurfer's provenance aside: the creation stamp and the command-line "
        "records), one thread:",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not; "
            f"{r['seconds']['replayed']:.1f} s in all (recorded {r['seconds']['recorded']:.1f} s, "
            "FreeSurfer at 4 threads, or 1 in the one-thread runs)."
        )
    lines += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_remove_intersection_golden.rs`: "
        f"{len(cases)} cases on triangle files made with exact arithmetic (written by the example "
        "`fs_remove_intersection_golden`: the surface of a 6 x 6 x 6 cube, the cube with its top "
        "face's centre pushed through its bottom face, two such cubes overlapping; a label of every "
        "vertex and one beyond the surface): the default path on each (removed; no progress and "
        "the best positions restored), with `-fill-holes`, `-V 0`, `-V -1`, to ASCII, in place; "
        "`-map` without and with a projection, without its map and alone (crashes, FS-1510); "
        "`-notches` with every vertex, with cluster limits and a pial surface, without the cluster "
        "volume, with a label beyond the surface (FS-1513), a missing label, outputs into a missing "
        "folder (FS-1512); `-remove-hah` to a triangle file, to STL (FS-1515), without the mask "
        "(a crash), the mask into a missing folder, a missing surface; the help in five spellings, "
        "no argument, one, an unknown option, `-version`, `--version`, `-V` without its value, a "
        "missing input, an output into a missing folder (FS-1509); on every platform: `reproduce` "
        f"`{a.golden}`; the official program's value on the same inputs (`prog.py --golden`, one "
        f"thread, `FREESURFER_SEED=1234`): `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); case by case (`prog.py "
        f"--compare`): {sum(c['verdict'] == 'SAME' for c in cases)} of {len(cases)} the same. "
        f"The default `{a.golden_fix}` (the same cases, then five on which FreeSurfer's answer "
        "depends on memory or the environment: FS-1510 past the list's end twice, FS-1511 twice, "
        "FS-1514).",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_remove_intersection_replica_needs_no_more_"
        "memory_than_freesurfer` (recon-all's left-hemisphere call on ds000005 sub-01's and "
        "ds004173 sub-603309's classic surfaces, one thread; the rule: at most 10 % above "
        "FreeSurfer's peak plus 8 MiB):",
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
        "`validation/probes/fs-speed/time_steps.py`: the recorded steps of four runs (both "
        "hemispheres), FreeSurfer's program and the port alternating in the same rounds at the "
        "same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP "
        "loops; `--n-threads` for the port), each step's median over the rounds, summed. Beside "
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
