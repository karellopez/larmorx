# SPDX-License-Identifier: Apache-2.0
"""mris_register's validation record from the replica's runs: ``docs/validation/freesurfer-mris-register.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads ``replay.py``'s output (recon-all's 24 recorded calls, with ``reproduce`` and by default),
``pieces.py``'s (FreeSurfer's library
function by function), ``prog.py --compare``'s (the golden cases, the official program against the
port), ``--extra``'s and ``--writes``', ``default_distance.py``'s results (the exactly rounded functions
beside FreeSurfer's own spread), the memory figures of ``tests/parity/test_memory_peak.py`` (its printed
line), the timings (lines ``threads <n> round <k>: FreeSurfer <s> s <u> user <m> kB | port ... | load
<l>``) and the golden values, and writes the record with the commit it was made from (a clean one:
a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-register/record.py --replay <log> --replay-fix <log> --pieces <log> --golden-log <log> \\
        --extra-log <log> --held-log <log> --writes-log <log> --distance <jsonl> --memory <log> --times <log> \\
        --golden <sha> --golden-fix <sha> --beside "<what else ran during the timings>"
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(HERE))

from default_distance import table  # noqa: E402

NAME = "freesurfer-mris-register"
CASE = re.compile(r"^case (\d+): exit (\d+), .*?(SAME|DIFF)", re.M)
WRITE = re.compile(r"^case (\d+): exit (\d+), (\d+) files (SAME|DIFF)", re.M)
CALL = re.compile(r"^(\S+) ([lr]h): (REPRODUCED|DIFFERS), messages (SAME|DIFFER), (\d+) s", re.M)
TIME = re.compile(
    r"^threads (\d+) round \d+: FreeSurfer ([\d.]+) s ([\d.]+) user \d+ kB \| "
    r"port ([\d.]+) s ([\d.]+) user \d+ kB \| load ([\d.,]+)",
    re.M,
)


def commit() -> str:
    def git(*args: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *args], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def cases(text: str) -> list[dict]:
    return [
        {"case": int(c[0]), "official_exit": int(c[1]), "verdict": c[2]} for c in CASE.findall(text)
    ]


def same(rows: list[dict]) -> str:
    return f"{sum(r['verdict'] == 'SAME' for r in rows)} of {len(rows)}"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    for name in ("replay", "replay-fix", "pieces", "golden-log", "extra-log", "writes-log", "distance", "memory",
                 "times", "held-log"):  # fmt: skip
        ap.add_argument(f"--{name}", type=Path, required=True)
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()

    def read(p: Path) -> str:
        return p.read_text(encoding="utf-8")

    replay = read(a.replay)

    def recorded(text: str) -> list[dict]:
        return [
            {"run": m[0], "hemi": m[1], "surface": m[2], "messages": m[3], "seconds": int(m[4])}
            for m in CALL.findall(text)
        ]

    calls, default = recorded(replay), recorded(read(a.replay_fix))
    one_thread = len(re.findall(r"-1thread: inputs and results the SAME as", replay))
    pieces = read(a.pieces)
    golden_text = read(a.golden_log)
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", golden_text)
    official = m[1] if m else ""
    golden, extra = cases(golden_text), cases(read(a.extra_log))
    held = cases(read(a.held_log))
    writes = [
        {"case": int(c[0]), "official_exit": int(c[1]), "files": int(c[2]), "verdict": c[3]}
        for c in WRITE.findall(read(a.writes_log))
    ]
    distance = [json.loads(x) for x in read(a.distance).splitlines()]
    memory = re.findall(
        r"mris_register \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)", read(a.memory)
    )
    times = []
    for n in sorted({int(t[0]) for t in TIME.findall(read(a.times))}):
        rows = [t for t in TIME.findall(read(a.times)) if int(t[0]) == n]
        med = [statistics.median(float(t[k]) for t in rows) for k in range(1, 5)]
        times.append(
            {
                "threads": n,
                "rounds": len(rows),
                "freesurfer_s": round(med[0], 1),
                "freesurfer_cpu_s": round(med[1], 1),
                "port_s": round(med[2], 1),
                "port_cpu_s": round(med[3], 1),
                "loads": [t[5] for t in rows],
            }
        )

    def counted(rows: list[dict]) -> str:
        good = sum(c["surface"] == "REPRODUCED" for c in rows)
        said = sum(c["messages"] == "SAME" for c in rows)
        return f"**{good} of {len(rows)} reproduced**, the messages the same in {said}"

    payload = {
        "name": NAME,
        "tool": "mris_register (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-cortex (src/mris_register/: the program) on "
        "larmorx-freesurfer-deform (register, rigid, corr, fields, integrate, trial, averages, overlap) "
        "and larmorx-freesurfer-surf (mrisp, mrisp_make, mrisp_fields); every option",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_register), its "
        "library, and its recon-all runs' recorded calls (oracles/freesurfer-8.2.0/runs/)",
        "calls": calls,
        "calls_default": default,
        "one_thread_recordings_the_same": one_thread,
        "pieces": next((x for x in pieces.splitlines() if x.startswith("PIECES ")), ""),
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": golden,
        "extra_cases": extra,
        "held_cases": held,
        "write_cases": writes,
        "default_distance": distance,
        "memory": [
            {"mode": x[0], "larmorx_mib": float(x[1]), "freesurfer_mib": float(x[2])}
            for x in memory
        ],
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_register` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from commit "
        f"`{stamp}` with `validation/probes/fs-register/record.py` (queue items 3.5-13 and 3.5-14).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects reproduce|fix] "
        "freesurfer mris_register ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## recon-all's calls",
        "",
        "`mris_register -curv -threads N ?h.sphere ?h.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif "
        "?h.sphere.reg` on each recorded hemisphere (`replay.py`), the registered sphere compared byte for "
        "byte (the line of the user and the date and the command lines aside), "
        f"{len({c['run'] for c in calls})} runs, both streams: with `reproduce` {counted(calls)}; by "
        f"default (`fix`: no defect is corrected on this call) {counted(default)}. The {one_thread} "
        "recordings made at one thread have the same inputs and results as the ones at four.",
        "",
        "FreeSurfer's library called function by function (`pieces.py`: the map of a surface, its blurs, "
        "the way back, the correlation's error and gradient, the best rotation): "
        f"`{payload['pieces']}`.",
        "",
        "## Options and messages",
        "",
        "On a subject of 162 vertices made with plain arithmetic, the official program against the port "
        "(status, messages, files; `prog.py --compare`):",
        "",
        f"- the golden cases, which every platform runs: {same(golden)} the same; `reproduce` "
        f"`{a.golden}`, the official program `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); the default `{a.golden_fix}`;",
        f"- every option, the several fields' registrations, FreeSurfer's variables and the failures "
        f"(`--extra`): {same(extra)}; the others are FreeSurfer's own crashes from memory it does not "
        "own (long-range distances, FS-1760; `-vsmooth`'s end, FS-1761, after the same surface);",
        f"- a label held in place by a classifier (`-L`, `--held`): {same(held)};",
        f"- `-w`, every file left compared (`--writes`): {same(writes)} "
        f"({sum(w['files'] for w in writes)} files).",
        "",
        "## With the exactly rounded functions (`--rounding exact`)",
        "",
        "By default mris_register computes with the C library's own functions, as FreeSurfer's build does (the "
        "user's decision of 2026-12-23). `--rounding exact` takes the exactly rounded ones, which differ from "
        "them in the last bit of some values. The registration is an optimization with many turns: one last "
        "bit anywhere moves its end. Each row: that result's distance (the default's until 2026-12-23) "
        "from FreeSurfer's `?h.sphere.reg`, vertex by vertex, beside FreeSurfer's own when ONE "
        "vertex of the input, or 1 % of them, moves by one last bit (three draws each), and the share of "
        "vertices whose `aparc` label (the official `mris_ca_label` on each sphere) changes "
        "(`default_distance.py`):",
        "",
        table(distance),
        "",
        "## Memory and speed",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_register_replica_needs_no_more_memory_than_freesurfer` "
        "(one step a round, one thread): "
        + "; ".join(
            f"{x['mode']}: larmorx {x['larmorx_mib']:.0f} MiB, FreeSurfer {x['freesurfer_mib']:.0f} MiB"
            for x in payload["memory"]
        )
        + ".",
        "",
        "recon-all's call on ds000228's left hemisphere, FreeSurfer and the port alternating in one box, "
        "the same thread count on both sides" + (f" ({a.beside})" if a.beside else "") + ":",
        "",
        "| Threads | Rounds | FreeSurfer, s | port, s | FreeSurfer, processor s | port, processor s |",
        "|---|---|---|---|---|---|",
    ]
    lines += [
        f"| {t['threads']} | {t['rounds']} | {t['freesurfer_s']} | {t['port_s']} | "
        f"{t['freesurfer_cpu_s']} | {t['port_cpu_s']} |"
        for t in times
    ]
    lines.append("")
    (a.out / f"{NAME}.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"record written from {stamp}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
