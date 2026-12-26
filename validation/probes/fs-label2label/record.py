# SPDX-License-Identifier: Apache-2.0
"""mri_label2label's validation record from the replica's runs: ``docs/validation/freesurfer-mri-label2label.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mri_label2label`` steps (the replay tool's text output, one file
per mode, every recorded step of every recorded run), ``prog.py --golden --compare``'s output, the
memory figures of ``tests/parity/test_memory_peak.py`` (its printed lines), the timings of
``validation/probes/fs-speed/time_steps.py`` (its ``--json``) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-label2label/record.py --replay-reproduce <out> --replay-fix <out> \\
        --golden-log <golden.log> --memory <memory.log> --times <times.json> --golden <sha> \\
        --golden-fix <sha> --build <commit> --beside "<what else ran during the timings>"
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
NAME = "freesurfer-mri-label2label"
STEP = re.compile(
    r"^(\S+) (\S+) \((\w+), (\d+) thread\): (\w+); exit (\d+) recorded, (\d+) replayed; "
    r"([\d.]+) s recorded, ([\d.]+) s now$",
    re.M,
)


def commit() -> str:
    def git(*a: str) -> str:
        return subprocess.run(
            ["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True
        ).stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def replays(path: Path) -> dict:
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
    out = []
    for n in sorted({r["threads"] for r in rows}):
        sel = [r for r in rows if r["threads"] == n]
        fs = [statistics.median(r["freesurfer"]) for r in sel]
        po = [statistics.median(r["port"]) for r in sel]
        out.append(
            {
                "threads": n,
                "steps": [f"{r['run']} {r['step']}" for r in sel],
                "rounds": min(len(r["port"]) for r in sel),
                "freesurfer_s": round(sum(fs), 2),
                "port_s": round(sum(po), 2),
                "per_step_s": [[round(f, 2), round(p, 2)] for f, p in zip(fs, po, strict=True)],
                "port_faster_in_every_step": all(p < f for p, f in zip(po, fs, strict=True)),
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
    ap.add_argument("--build", required=True, help="the commit the measured binary was built from")
    ap.add_argument("--beside", default="", help="what else ran on the machine during the timings")
    ap.add_argument("--times-build", default="", help="the commit the timed binary was built from")
    ap.add_argument("--extra-log", type=Path, help="prog.py --extra's output (the real-head cases)")
    ap.add_argument("--out", type=Path, default=REPO / "docs" / "validation")
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
    a = ap.parse_args(argv)
    stamp = a.commit or commit()
    rep = {"reproduce": replays(a.replay_reproduce), "fix": replays(a.replay_fix)}
    gl = a.golden_log.read_text("utf-8")
    m = re.search(r"golden OFFICIAL_SHA256 ([0-9a-f]{64})", gl)
    official = m[1] if m else ""
    c = re.search(r"COMPARE (\d+) cases differ", gl)
    ncases = len(re.findall(r"^case \d+: exit", gl, re.M))
    not_run = len(re.findall(r"^case \d+: NOT RUN", gl, re.M))
    memory = [
        {"case": mm[1], "mode": mm[2], "larmorx_mib": float(mm[3]), "freesurfer_mib": float(mm[4])}
        for mm in re.finditer(
            r"(mri_label2label \S+ \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)",
            a.memory.read_text(encoding="utf-8"),
        )
    ]
    times = speed(json.loads(a.times.read_text(encoding="utf-8")))
    extra = []
    if a.extra_log:
        el = a.extra_log.read_text(encoding="utf-8")
        extra = [
            {"case": em[1], "official_exit": int(em[2]), "verdict": em[3], "default": em[4]}
            for em in re.finditer(r"^(x\d+): official exit (\d+): (\w+); default (.+)$", el, re.M)
        ]
    payload = {
        "name": NAME,
        "tool": "mri_label2label (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "build_commit": a.build,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-topology (src/mri_label2label/) on "
        "larmorx-freesurfer-surf (cortexlabel.rs, labelmap.rs, the surface reader, hash tables and "
        "label functions), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_label2label) and "
        "its recon-all runs' recorded mri_label2label steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "golden": {
            "cases": ncases + not_run,
            "not_run": not_run,
            "reproduce": a.golden,
            "fix": a.golden_fix,
            "official": official,
            "cases_differ": int(c[1]) if c else None,
        },
        "memory": memory,
        "extra": extra,
        "speed": {"rows": times, "beside": a.beside, "build_commit": a.times_build or a.build},
        "not_ported": [],
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mri_label2label` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-label2label/record.py` (queue item 3.4-29; the "
        f"whole program: every option, message and exit status); the binary measured was built "
        f"from `{a.build}`.",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mri_label2label ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's 74 calls per head (72 `fsaverage` labels mapped by the surface registration, two "
        "`--label-cortex`) replayed by the replay tool on each recorded run (the written labels "
        "compared), one thread:",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not."
        )
    lines += [
        "",
        "## Golden cases",
        "",
        f"`crates-freesurfer/larmorx-freesurfer-topology/tests/mri_label2label_golden.rs`: {ncases + not_run} "
        "cases on two tessellated balls as subjects (`fs_label2label_golden`: labels with vertices, "
        "without, at the vertex count, far, in scanner RAS; transforms, a registration, an LTA, a "
        "segmentation with ventricle, putamen, thalamus and lesion; path files, masks of each kind, "
        "an annotation and its volume, an octahedron as the icosahedron of order 0), every option "
        "and the errors, on every platform: `reproduce` "
        + (
            f"`{a.golden}`, the official program's value on the same inputs as recorded on 2026-12-20; "
            f"case by case again (`prog.py --golden --compare`) {payload['golden']['cases_differ']} of "
            f"{ncases} differ, and {not_run} with `--debug` is not run any more: with a debug option the "
            "official program would print the licence file (`larmorx_validation.licence_words`)"
            if not_run
            else f"`{a.golden}`; the official program's value on the same inputs (`prog.py --golden`): "
            f"`{official}` ({'the same' if official == a.golden else 'DIFFERENT'}; case by case "
            f"`--compare`: {payload['golden']['cases_differ']} differ)"
        )
        + f"; the default `{a.golden_fix}` "
        "(FS-1453, FS-1454, FS-1456, FS-1458, FS-1491, FS-1495 to FS-1502 corrected).",
        "",
    ]
    if extra:
        lines += [
            "## Real-head cases",
            "",
            "`prog.py --extra` on `ds000005-sub-01-classic` (its subjects folder read in place, "
            "FreeSurfer's own home; the official program against the port's `reproduce`, the "
            "default beside): x1 a mask of `lh.w-g.pct.mgh`, x2 `lh.thickness` as a paint mask with "
            "`pos`, x3 the icosahedron of order 7, x4 `--direct` of `lh.aparc.annot` onto "
            "`fsaverage`, x5 `--baryfill` of `lh.BA1_exvivo.label`, x6 `--baryfill` of a label "
            "with a point at vertex -1 (FS-1502), x7 a path file of that label:",
            "",
        ]
        lines += [
            f"- {e['case']}: official exit {e['official_exit']}, **{e['verdict']}**; the default "
            f"{e['default']}."
            for e in extra
        ]
        lines += [""]
    lines += [
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py::test_mri_label2label_replica_needs_no_more_memory_than_"
        "freesurfer` (recon-all's calls on the recorded heads' files, one thread; the rule: at most "
        "10 % above FreeSurfer's peak plus 8 MiB):",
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
        "`validation/probes/fs-speed/time_steps.py` (FreeSurfer's program and the port alternating "
        "in each round, the same thread count on both sides, medians; seconds, FreeSurfer then the "
        f"port; the binary built from `{a.times_build or a.build}`): {a.beside}",
        "",
    ]
    for t in times:
        per = ", ".join(f"{f} / {p}" for f, p in t["per_step_s"])
        lines.append(
            f"- {t['threads']} thread(s), {len(t['steps'])} steps, {t['rounds']} rounds: FreeSurfer "
            f"{t['freesurfer_s']} s, port {t['port_s']} s (per step {per}); faster in every step: "
            f"{t['port_faster_in_every_step']}."
        )
    lines += [
        "",
        "Findings: `docs/findings/freesurfer-mri-label2label.md`.",
        "",
    ]
    (a.out / f"{NAME}.md").write_text("\n".join(lines), encoding="utf-8")
    print(f"record {NAME} from {stamp}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
