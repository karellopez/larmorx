# SPDX-License-Identifier: Apache-2.0
"""mri_normalize's validation record from the replica's runs: ``docs/validation/freesurfer-mri-normalize.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's recorded calls (``freesurfer-replay run ... --json``, one file per
run and mode), the whole-program probe's summaries (``prog.py --json``, one per seed), and the
memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines), and writes the record
with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-normalize/record.py --replays <dir> --modes reproduce,fix \\
        --prog <prog1.json> <prog2.json> --memory <memory.log> --golden <sha>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer import record_cases  # noqa: E402

NAME = "freesurfer-mri-normalize"
#: recon-all's calls: their place among a run's mri_normalize steps -> what they do, the command
CALLS = {
    "1": ("recon-all's first call: the head after the correction of its slow brightness changes", "mri_normalize -g 1 -seed 1234 -mprage nu.mgz T1.mgz"),
    "2": ("recon-all's second call: the brain, with its segmentation and its mask", "mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz norm.mgz brain.mgz"),
    "3": ("recon-all's call on a T2-weighted image, inside the white surfaces", "mri_normalize -seed 1234 -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg aseg.presurf.mgz -surface rh.white identity.nofile -surface lh.white identity.nofile T2.prenorm.mgz T2.norm.mgz"),
}  # fmt: skip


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


#: The defects through which an answer of FreeSurfer's comes from memory it does not own, or is a crash.
COUNTED = ("FS-597", "FS-601", "FS-1016")


def probe_cases(progs: list[dict]) -> list[dict]:
    """The probe's command lines (``prog.py``'s rows), one case each."""
    out = []
    for p in progs:
        for r in p["rows"]:
            rep, fix = r["reproduce"], r.get("fix")
            ids = ", ".join(x for x in rep["notices"] if x in COUNTED)
            cmd = record_cases.command("mri_normalize", r["args"])
            crashed = r["official_exit"] < 0
            if rep.get("skip") and crashed:
                outcome, why = (
                    "expected-divergence",
                    f"FreeSurfer crashes ({ids}): there is no answer to compare",
                )
            elif rep.get("skip") and rep["differ"] == ["stdout"]:
                outcome, why = (
                    "expected-divergence",
                    (
                        f"FreeSurfer's exit status and files, every one; a line it prints holds a number read from memory it does not own ({ids})"
                    ),
                )
            elif rep.get("skip") and rep["differ"]:
                outcome, why = (
                    "expected-divergence",
                    f"FreeSurfer reads memory it does not own ({ids}): its answer is not one to compare",
                )
            elif rep["differ"]:
                outcome, why = "fail", "; ".join(rep["differ"])[:240]
            else:
                outcome = "both-error" if r["official_exit"] else "pass"
                why = "FreeSurfer's exit status, lines and files, every one"
            if fix and not fix.get("skip"):
                why += (
                    "; in `fix` the same"
                    if not fix["differ"]
                    else f"; in `fix` the corrections it names: {', '.join(fix['notices'])}"
                )
            n = (
                int(rep["exit"] == r["official_exit"])
                if rep.get("skip")
                else int(not rep["differ"])
            )
            out.append(record_cases.entry(f"options/{p['seed']}-{r['case']:03d}", "options",
                f"made-up volumes (seed {p['seed']}), FreeSurfer's exit status {r['official_exit']}", cmd, outcome, f"{n}/1", why))  # fmt: skip
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--replays", type=Path, required=True, help="<dir>/replay-<mode>/<run>.json")
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--prog", type=Path, nargs="+", required=True)
    ap.add_argument("--memory", type=Path)
    ap.add_argument("--replay-threads", type=int, default=1)
    ap.add_argument("--golden", required=True)
    ap.add_argument(
        "--speed",
        type=Path,
        nargs="*",
        default=[],
        help="time_steps.py's JSON files (its --base the clean room)",
    )
    ap.add_argument("--speed-note", default="", help="where and beside what the times were taken")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    a = ap.parse_args(argv)
    stamp = commit()
    steps = {}
    for mode in a.modes.split(","):
        rows = []
        for f in sorted((a.replays / f"replay-{mode}").glob("*.json")):
            rows.extend(json.loads(f.read_text(encoding="utf-8")))
        steps[mode] = rows
    progs = [json.loads(p.read_text(encoding="utf-8")) for p in a.prog]
    memory = []
    if a.memory and a.memory.is_file():
        pat = re.compile(
            r"mri_normalize (\w+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
        )
        for m in pat.finditer(a.memory.read_text(encoding="utf-8")):
            memory.append(
                {
                    "case": m[1],
                    "mode": m[2],
                    "larmorx_mib": float(m[3]),
                    "freesurfer_mib": float(m[4]),
                }
            )
    payload = {
        "name": NAME,
        "tool": "mri_normalize (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_normalize/), the "
        "larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's recon-all runs (oracles/freesurfer-8.2.0/runs/) and the "
        "unit oracle's bin/mri_normalize (byte-identical to the official program)",
        "replay": {
            mode: {
                "steps": len(rows),
                "reproduced": sum(r["verdict"] == "reproduced" for r in rows),
                "runs": sorted({r["run"] for r in rows}),
                "seconds_replayed": round(sum(r["seconds"]["replayed"] for r in rows), 1),
                "seconds_recorded": round(sum(r["seconds"]["recorded"] for r in rows), 1),
            }
            for mode, rows in steps.items()
        },
        "program": [
            {"seed": p["seed"], "cases": p["cases"], "verdicts": p["verdicts"]} for p in progs
        ],
        "golden_sha256": a.golden,
        "memory": memory,
    }
    payload["steps"] = [
        {"run": r["run"], "step": r["step"], "mode": mode, "verdict": r["verdict"]}
        for mode, rows in steps.items()
        for r in rows
    ]
    payload["cases"] = record_cases.recorded(payload["steps"], CALLS) + probe_cases(progs)
    per = {}
    for f in a.speed:
        for r in json.loads(f.read_text(encoding="utf-8")):
            per[(r["run"], r["step"], int(r["threads"]))] = r
    payload["speed"] = record_cases.speed_rows(
        per,
        {
            "1": "the first call (T1.mgz)",
            "2": "the second call (brain.mgz)",
            "3": "the call on a T2",
        },
        payload["steps"],
    )
    payload["speed_note"] = a.speed_note
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    r = payload["replay"]
    lines = [
        "# Validation: FreeSurfer's `mri_normalize` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-normalize/record.py` (queue item 3.2-25).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mri_normalize ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## recon-all's calls, replayed",
        "",
        f"Every recorded `mri_normalize` step of the {len({s['run'] for s in payload['steps']})} runs (the classic and v8 streams, and "
        "recon-all's call on a T2-weighted image; "
        "`-g 1 -seed 1234 -mprage nu.mgz T1.mgz` and `-seed 1234 -mprage -aseg aseg.presurf.mgz "
        "-mask brainmask.mgz norm.mgz brain.mgz`), rebuilt and run by the replay tool "
        f"(`docs/validation/freesurfer-replay.md`) at {a.replay_threads} thread{'s' if a.replay_threads > 1 else ''}:",
        "",
    ]
    for mode, v in r.items():
        lines.append(
            f"- `{mode}`: **{v['reproduced']} of {v['steps']} steps reproduced** (the output "
            f"identical to the recorded one, FreeSurfer's provenance aside, and the exit status); "
            f"{v['seconds_replayed']:.0f} s for all ({v['seconds_recorded']:.0f} s recorded, "
            "FreeSurfer at four threads)."
        )
    lines += [
        "",
        "## The whole program against the official binary",
        "",
        "`validation/probes/fs-normalize/prog.py` (the open probe's 82 command lines, "
        "`validation/investigations/freesurfer-mri-normalize-probe/`): every option, the three "
        "programs of their own (`-renorm`, `-surface`, `-r`), the failures; exit status, standard "
        "output and error, and every file written compared:",
        "",
    ]
    for p in payload["program"]:
        v = p["verdicts"]
        lines.append(
            f"- seed {p['seed']}: {p['cases']} cases; `reproduce` {v.get('identical', 0)} "
            f"identical, {v.get('different', 0)} different, {v.get('reproduce-skip', 0)} counted "
            "(FreeSurfer reads memory it does not own or crashes there: FS-597, FS-601, FS-1016); "
            f"`fix` {v.get('fix-identical', 0)} identical, {v.get('fix-explained', 0)} "
            f"different with a notice, {v.get('fix-unexplained', 0)} without."
        )
    lines += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_normalize_golden.rs`: recon-all's "
        "two calls and `-w` on 32^3 inputs made with integer arithmetic, on every platform, both "
        f"modes: `{a.golden}`, the official program's value on the same inputs (`prog.py "
        "--golden`).",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mri_normalize_replica_needs_no_more_memory_than_"
        "freesurfer` (ds000005 sub-01's inputs, one thread; the rule: at most 10 % above "
        "FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for m in memory:
        lines.append(
            f"- {m['case']} ({m['mode']}): {m['larmorx_mib']:.0f} MiB, FreeSurfer "
            f"{m['freesurfer_mib']:.0f} MiB."
        )
    if payload["speed"]:
        counts = sorted({int(n) for r in payload["speed"] for n in r["threads"]})
        lines += [
            "",
            "## Speed",
            "",
            "`validation/probes/fs-speed/time_steps.py`: recon-all's calls, the programs in turns in one memory box, "
            f"the same thread count on every side, the medians in seconds a call. {a.speed_note}",
            "",
            "| call | "
            + " | ".join(
                f"{n} thread{'s' if n > 1 else ''}: FreeSurfer, replica, clean room" for n in counts
            )
            + " |",
            "|---|" + "---|" * len(counts),
        ]
        for r in payload["speed"]:
            cells = []
            for n in counts:
                x = r["threads"].get(str(n))
                cells.append(
                    f"{x['official_s']}, {x['port_s']}, {x.get('clean_s', '–')}" if x else ""
                )
            lines.append(f"| {r['label']} | " + " | ".join(cells) + " |")
    (a.out / f"{NAME}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 1 if stamp.endswith("-dirty") else 0


if __name__ == "__main__":
    raise SystemExit(main())
