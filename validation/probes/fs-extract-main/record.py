# SPDX-License-Identifier: Apache-2.0
"""mris_extract_main_component's validation record from the replica's runs: ``docs/validation/freesurfer-mris-extract-main-component.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mris_extract_main_component`` steps (the replay tool's text
output, one file per mode: ``freesurfer-replay run <run> mris_extract_main_component
mris_extract_main_component:2`` for each recorded run),
``prog.py --golden``'s and ``prog.py --extra``'s output, the memory figures of
``tests/parity/test_memory_peak.py`` (its printed lines), the timings of
``validation/probes/fs-speed/time_steps.py`` (its ``--json``) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-extract-main/record.py --replay-reproduce <out> \\
        --replay-fix <out> --golden-log <golden.log> --extra-log <extra.log> \\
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
NAME = "freesurfer-mris-extract-main-component"
STEP = re.compile(
    r"^(\S+) (\S+) \((\w+), (\d+) thread\): (\w+); exit (\d+) recorded, (\d+) replayed; "
    r"([\d.]+) s recorded, ([\d.]+) s now$",
    re.M,
)
EXTRA = re.compile(r"^(\S+): (SAME|DIFF) \(official exit (\d+), port (\d+); (\d+) lines\)$", re.M)
DEFAULT = re.compile(r"^(\S+) \(default\): (.*)$", re.M)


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
    """The ``mris_extract_main_component`` steps of one mode's replay output: verdicts and times."""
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
    ap.add_argument("--extra-log", type=Path, required=True)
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
    extra_text = a.extra_log.read_text(encoding="utf-8")
    extra = [
        {
            "case": e[0],
            "verdict": e[1],
            "official_exit": int(e[2]),
            "port_exit": int(e[3]),
            "lines": int(e[4]),
        }
        for e in EXTRA.findall(extra_text)
    ]
    defaults = {d[0]: d[1] for d in DEFAULT.findall(extra_text)}
    memory = []
    pat = re.compile(
        r"(mris_extract_main_component \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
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
        "tool": "mris_extract_main_component (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mris_extract_main_component/) "
        "on larmorx-freesurfer-deform (src/extract.rs: MRISextractMainComponent, "
        "MRISextractMarkedVertices) and larmorx-freesurfer-surf (MRISread, MRISwrite), the "
        "larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program "
        "($FREESURFER_HOME/bin/mris_extract_main_component) and its recon-all runs' recorded "
        "mris_extract_main_component steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "extra": extra,
        "extra_default": defaults,
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_extract_main_component` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-extract-main/record.py` (queue item 3.4-14; "
        "the whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mris_extract_main_component ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's two calls in both streams (`../surf/lh.orig.nofix ../surf/lh.orig.nofix`, in "
        "place, and the same with `rh.`) replayed by the replay tool on each recorded run (the "
        "written surfaces compared, FreeSurfer's provenance aside: the triangle file's `created by` "
        "line), one thread:",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not; "
            f"{r['seconds']['replayed']:.1f} s in all (recorded {r['seconds']['recorded']:.1f} s, "
            "FreeSurfer at 4 threads)."
        )
    lines += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_extract_main_component_golden.rs`: "
        "16 cases on surfaces made with integer arithmetic (written by the example "
        "`fs_extract_main_golden`: the tessellations of a 32^3 volume holding seven separate "
        "pieces (two balls, a 2^3 cube, a lone voxel, two voxels meeting at an edge, two at a "
        "corner, a ring) and of one ball, in tkregister and in scanner space, and a triangle file "
        "of a lone vertex, two tetrahedra and a strip (a tie); the ASCII, GIFTI, STL and VTK "
        "outputs, recon-all's call in place, the help with no argument and with one, a missing "
        "input, a volume as the input, an output into a missing folder as a triangle file and as "
        "STL (FS-1396), an argument more), on every platform: `reproduce` "
        f"`{a.golden}`; the official program's value on the same inputs (`prog.py --golden`): "
        f"`{official}` ({'the same' if official == a.golden else 'DIFFERENT'}); the default "
        f"`{a.golden_fix}`.",
        "",
        "## Cases the golden test cannot hold",
        "",
        "`validation/probes/fs-extract-main/prog.py --extra`: the official program and the port "
        "(`reproduce`) side by side; exit status, both streams and each output's digest compared "
        "(`many`: 32,769 tetrahedra, then an octahedron, FS-1397; `nan`: a coordinate that is a "
        "NaN, built from its bits; `longname`: an output name of 1,100 bytes; `fsgii`: "
        "`FS_GII=.gii`):",
        "",
    ]
    for e in extra:
        lines.append(
            f"- `{e['case']}`: {e['verdict']} (exit {e['official_exit']} official, "
            f"{e['port_exit']} port; {e['lines']} lines of standard error and output)."
        )
    for k, v in defaults.items():
        lines.append(f"- `{k}` with the default (FS-1397 corrected): {v}.")
    lines += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_extract_main_component_replica_needs_no_more_"
        "memory_than_freesurfer` (recon-all's two calls on ds000005 sub-01's classic surfaces as "
        "`mri_tessellate` wrote them, one thread; the rule: at most 10 % above FreeSurfer's peak "
        "plus 8 MiB):",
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
