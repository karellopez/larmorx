# SPDX-License-Identifier: Apache-2.0
"""The validation record of mri_nu_correct.mni: ``docs/validation/freesurfer-mri-nu-correct``
(``.json`` and ``.md``).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the probe's summaries (``check.py --json``: the script's cases, and ``--heavy`` for the two
256^3 ones), the replays of recon-all's recorded steps (``replay.sh``'s JSON reports, one folder
per mode and step set), the equal-thread timings (``validation/probes/fs-speed/time_steps.py
--json``) and the memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines), and
writes the record with the commit it was made from (a clean one: a record stamped ``-dirty`` is
redone).

    python -P validation/probes/fs-scripts/record_nu.py --probe nu.json heavy.json \\
        --replays <work>/replay-reproduce <work>/replay-fix <work2>/replay-reproduce \\
        <work2>/replay-fix --times times.json --memory memory.log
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
PROG = "mri_nu_correct.mni"


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--probe", type=Path, nargs="+", required=True)
    ap.add_argument("--replays", type=Path, nargs="+", required=True)
    ap.add_argument("--times", type=Path, required=True)
    ap.add_argument("--memory", type=Path)
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    rows = []
    sums = {}
    for p in a.probe:
        d = json.loads(p.read_text(encoding="utf-8"))
        rows += [r for r in d["rows"] if r["prog"] == PROG]
        if d.get("nu_official_cases", 0) > 2:
            sums = d
    v = Counter(r["verdict"] for r in rows)
    fv = Counter(r["fix"] for r in rows)
    per_mode: dict[str, Counter] = {}
    for folder in a.replays:
        mode = folder.name.removeprefix("replay-")
        c = per_mode.setdefault(mode, Counter())
        for p in sorted(folder.glob("*.json")):
            for step in json.loads(p.read_text(encoding="utf-8")):
                c[str(step.get("verdict", "?")).lower()] += 1
    times = json.loads(a.times.read_text(encoding="utf-8"))
    speed = []
    for n in sorted({r["threads"] for r in times}):
        sel = [r for r in times if r["threads"] == n]
        speed.append({
            "threads": n,
            "steps": len(sel),
            "freesurfer_s": round(sum(statistics.median(r["freesurfer"]) for r in sel), 1),
            "port_s": round(sum(statistics.median(r["port"]) for r in sel), 1),
            "rounds": min(len(r["port"]) for r in sel),
            "exits_ok": all(r["exit_ok"] for r in sel),
        })  # fmt: skip
    memory = []
    if a.memory and a.memory.is_file():
        pat = re.compile(
            r"mri_nu_correct\.mni (\w+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
        )
        for line in a.memory.read_text(encoding="utf-8").splitlines():
            m = pat.search(line)
            if m:
                memory.append({"case": m[1], "mode": m[2], "larmorx_mib": float(m[3]),
                               "freesurfer_mib": float(m[4])})  # fmt: skip
    payload = {
        "name": "freesurfer-mri-nu-correct",
        "tool": f"{PROG} (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_nu_correct/, "
        "src/script.rs), the larmorx-freesurfer program",
        "reference": f"FreeSurfer 8.2.0's official script ($FREESURFER_HOME/bin/{PROG}, /bin/tcsh "
        "6.21.00, GNU coreutils 8.32, GNU bc 1.07.1; MNI's nu_correct not on the PATH)",
        "queue_item": "3.2-23",
        "cases": len(rows),
        "verdicts": dict(v),
        "fix": dict(fv),
        "official_sha256_all": sums.get("nu_official_sha256"),
        "official_sha256_quick": sums.get("nu_official_sha256_quick"),
        "recorded_steps": {k: dict(c) for k, c in per_mode.items()},
        "speed": speed,
        "memory": memory,
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / "freesurfer-mri-nu-correct.json").write_text(
        json.dumps(payload, indent=1) + "\n", encoding="utf-8"
    )
    lines = [
        f"# Validation: FreeSurfer's `{PROG}` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-scripts/record_nu.py` (queue item 3.2-23).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        f"reproduce|fix] freesurfer {PROG} ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## recon-all's recorded steps",
        "",
        "The 18 mri_nu_correct.mni steps of the recordings (the six heads; classic: `--no-rescale "
        "... --ants-n4 --n 1 --proto-iters 1000 --distance 50` and the `--uchar` call; v8: the "
        "`--uchar` call), one thread (`replay.sh`, `STEPS=mri_nu_correct.mni` and, classic, "
        "`mri_nu_correct.mni:2`): the subject rebuilt before the step, the step run, `orig_nu.mgz` "
        "or `nu.mgz` and the log compared, FreeSurfer's provenance and the log's machine lines "
        "aside:",
        "",
    ]
    for mode, c in per_mode.items():
        lines.append(f"- `{mode}`: {dict(c)}.")
    lines += [
        "",
        "The default's differences are the last bits of AntsN4BiasFieldCorrectionFs's correctly "
        "rounded C library functions on two heads (ds000005, ds000228; "
        "`docs/findings/freesurfer-ants-n4.md` §7).",
        "",
        "## The script against the official one",
        "",
        f"`validation/probes/fs-scripts/check.py` ({PROG}'s cases of "
        "`crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_scripts/cases.rs`: every option, "
        "message and failure, the environment's variables, recon-all's calls, MNI's N3 path with "
        "nu_correct missing, NaN, zero and 4D inputs, bc's line length; 32^3 volumes, two cases "
        "conformed to 256^3): status, both streams, the log and every file written. "
        f"{len(rows)} cases: `reproduce` {dict(v)}; the default {dict(fv)}. Not reproduced: "
        "FreeSurfer's N4 on several threads (its result depends on the thread count, FS-1332), "
        "`--debug`'s trace, and N4's two streams' order in the log for an input holding NaNs (the "
        "port writes N4's standard output at its end).",
        "",
        "Recorded: `tests/fs_nucorrect_official.rs` (every case but the heavy ones "
        f"`{str(payload['official_sha256_all'])[:8]}...`, a debug build's quick set with recon-all's "
        f"call `{str(payload['official_sha256_quick'])[:8]}...`).",
        "",
        "## Speed at equal thread counts",
        "",
        "`validation/probes/fs-speed/time_steps.py` on ds000005's three recorded calls (classic "
        "two, v8 one), FreeSurfer's script and the port alternately, medians of the rounds "
        "(FreeSurfer's script runs its N4 on one thread at every count; the port's N4 on the run's "
        "threads with the one-thread answer):",
        "",
    ]
    for s in speed:
        lines.append(
            f"- {s['threads']} thread(s), {s['steps']} steps, {s['rounds']} rounds: FreeSurfer "
            f"{s['freesurfer_s']} s, the port {s['port_s']} s"
            f"{'' if s['exits_ok'] else ' (an exit status differs)'}."
        )
    lines.append("")
    if memory:
        lines += [
            "## Memory",
            "",
            "`tests/parity/test_memory_peak.py::test_nu_correct_replica_needs_no_more_memory_than_"
            "freesurfer` (recon-all's v8 call on ds000005; at most 10 % above FreeSurfer's peak "
            "plus 8 MiB; the same output with `reproduce`):",
            "",
        ]
        for e in memory:
            lines.append(
                f"- {e['mode']}: larmorx {e['larmorx_mib']} MiB, FreeSurfer "
                f"{e['freesurfer_mib']} MiB (its largest program)."
            )
        lines.append("")
    (a.out / "freesurfer-mri-nu-correct.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote the record ({stamp})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
