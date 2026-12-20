# SPDX-License-Identifier: Apache-2.0
"""mris_euler_number's validation record from the replica's runs: ``docs/validation/freesurfer-mris-euler-number.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads ``prog.py --real``'s output (recon-all's recorded calls and three other forms on the
recorded surfaces, official against the port in both modes and against recon-all's log),
``prog.py --golden --compare``'s output (the golden cases), ``prog.py --extra``'s output, the
memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines), ``prog.py --time``'s
``--json`` and the golden values, and writes the record with the commit it was made from (a clean
one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-euler-number/record.py --real <real.log> \\
        --golden-log <compare.log> --extra <extra.log> --memory <memory.log> \\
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
NAME = "freesurfer-mris-euler-number"
REAL = re.compile(
    r"^(\S+) (lh|rh) ([\w-]+): (SAME|DIFF) \(exit (\d+);.*?\)(?:; official == recon-all's log (\w+))?$",
    re.M,
)
CASE = re.compile(r"^case (\d+): exit (\d+), .*?(SAME|DIFF)", re.M)
EXTRA = re.compile(r"^([\w-]+): (SAME|DIFF); the default (differs|is the same)$", re.M)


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
    real_text = a.real.read_text(encoding="utf-8")
    rows = REAL.findall(real_text)
    forms = Counter(r[2] for r in rows)
    real = {
        "runs": sorted({r[0] for r in rows}),
        "calls": len(rows),
        "same": sum(r[3] == "SAME" for r in rows),
        "forms": dict(forms),
        "recorded_same_as_log": sum(r[5] == "True" for r in rows),
        "recorded_with_log": sum(r[5] != "" for r in rows),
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
    extra = [{"case": e[0], "verdict": e[1], "default": e[2]} for e in EXTRA.findall(extra_text)]
    limits = re.findall(r"^read-limit (\d+) official: exit (\d+)", extra_text, re.M)
    memory = []
    pat = re.compile(
        r"(mris_euler_number \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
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
        "tool": "mris_euler_number (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mris_euler_number/: the "
        "program and MRISremoveTopologicalDefects) on larmorx-freesurfer-surf (MRISread, "
        "MRIScomputeEulerNumber, MRIStopologicalDefectIndex, mrisComputeTangentPlanes, "
        "mrisRemoveLink, MRISwritePatch), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_euler_number) "
        "and the text its recon-all runs' logs hold for recon-all's calls "
        "(oracles/freesurfer-8.2.0/runs/)",
        "real": real,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix, "official": official},
        "golden_cases": cases,
        "golden_compare_pass": "COMPARE-PASS" in golden_text,
        "extra": extra,
        "read_limit": {k: int(v) for k, v in limits},
        "memory": memory,
        "speed": {"rows": times, "beside": a.beside},
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mris_euler_number` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-euler-number/record.py` (queue item 3.4-25; "
        "the whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mris_euler_number ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded calls",
        "",
        "recon-all's two calls in both streams (`mris_euler_number ../surf/lh.orig.premesh` and "
        "the same with `rh.`; they write no file, their text goes into recon-all's log) run on "
        "each recorded run's surface by the official program and the port in both modes "
        "(`validation/probes/fs-euler-number/prog.py --real`, one thread), the exit status and "
        "both streams compared, and the official text against the log's; on every third run "
        "also `-p -o holes.txt` on the same surface (the patch's and the holes file's bytes), "
        "the counts of the surface before the topology fix (`?h.orig.nofix`, with `-o`) and "
        "`-p` on it:",
        "",
        f"- {real['calls']} calls on {len(real['runs'])} runs ("
        + ", ".join(f"{v} {k}" for k, v in sorted(real["forms"].items()))
        + f"): **{real['same']} of {real['calls']} the same** in the official program, "
        "`reproduce` and the default (no defect is reached);",
        f"- the official text equals recon-all's log for **{real['recorded_same_as_log']} of "
        f"{real['recorded_with_log']}** recorded calls.",
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-topology/tests/mris_euler_number_golden.rs`: "
        f"{len(cases)} cases on triangle files made with exact arithmetic (written by the example "
        "`fs_euler_number_golden`: the boundaries of unit-voxel sets, two triangles per square: a "
        "6 x 6 x 6 cube, a slab with one hole, a slab with two holes, the cube without two "
        "triangles, the cube with a spike): the counts of each, `-o` (twice), `-p` with the "
        "default threshold, `-t 0.25`, `-T 100` and `-t abc`, with `-o`; the help in its "
        "spellings, `-help`, no argument, `-o` alone, an unknown option, `-version`, `--version` "
        "alone and before a surface, a missing surface, extra arguments, `-t` without its value "
        "(FS-1516), `-o` into a missing folder with and without `-p` (FS-1517); on every platform: "
        f"`reproduce` `{a.golden}`; the official program's value on the same inputs (`prog.py "
        f"--golden`, one thread): `{official}` "
        f"({'the same' if official == a.golden else 'DIFFERENT'}); case by case (`prog.py "
        f"--compare`): {sum(c['verdict'] == 'SAME' for c in cases)} of {len(cases)} the same. "
        f"The default `{a.golden_fix}`.",
        "",
        "## Linux-only cases",
        "",
        "`prog.py --extra`, the official program against the port in both modes:",
        "",
    ]
    for e in extra:
        lines.append(
            f"- {e['case']}: `reproduce` {'the same' if e['verdict'] == 'SAME' else 'DIFFERENT'}"
            f"; the default {e['default']}."
        )
    if limits:
        lines += [
            "",
            "Measured on the official program alone (the surface read's own limit, fs.surf's "
            "FS-356): "
            + ", ".join(f"a {k}-byte name exits {v}" for k, v in limits)
            + " (their folders 991 and 992 bytes).",
        ]
    lines += [
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mris_euler_number_replica_needs_no_more_memory_"
        "than_freesurfer` (recon-all's call on ds000005 sub-01's and ds004173 sub-603309's "
        "classic surfaces and `-p` on the latter, one thread; the rule: at most 10 % above "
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
        "`prog.py --time`: recon-all's call on four runs (both hemispheres), FreeSurfer's program "
        "and the port alternating in the same rounds at the same thread count "
        "(`OMP_NUM_THREADS` for FreeSurfer, whose surface read has OpenMP loops; `--n-threads` "
        "for the port), each call's median over the rounds, summed. Beside the timings: "
        f"{a.beside or 'not stated'}.",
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
