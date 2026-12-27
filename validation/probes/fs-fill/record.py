# SPDX-License-Identifier: Apache-2.0
"""mri_fill's validation record from the replica's runs: ``docs/validation/freesurfer-mri-fill.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mri_fill`` steps (the replay tool's text output, one file per
mode: ``freesurfer-replay run <run> <its steps>`` for each recorded run), the open probe's
summaries (``validation/investigations/freesurfer-mri-fill-probe/compare.py --json``, one per
seed; the heads' cases with ``--heads`` in one of them or a file of their own), the memory figures
of ``tests/parity/test_memory_peak.py`` (its printed lines) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-fill/record.py --replay-reproduce <out> --replay-fix <out> \\
        --probe <seed1.json> <seed2.json> <heads.json> --memory <memory.log> \\
        --golden <sha> --golden-fix <sha>
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation.freesurfer import record_cases  # noqa: E402

NAME = "freesurfer-mri-fill"
#: The defects by which FreeSurfer reads or writes memory it does not own (the probe counts those cases).
MEMORY = ("FS-52", "FS-53", "FS-1300")
#: recon-all's one call, in both streams: what it is and its command.
CALL = (
    "recon-all's call: the two hemispheres' white matter, cut apart and made solid",
    "mri_fill -a ../scripts/ponscc.cut.log -xform transforms/talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt wm.mgz filled.mgz",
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
    """The ``mri_fill`` steps of one mode's replay output: verdicts and times."""
    rows = [m.groups() for m in record_cases.STEP.finditer(path.read_text(encoding="utf-8"))]
    return {
        "runs": sorted({r[0] for r in rows}),
        "steps": len(rows),
        "threads": sorted({int(r[3]) for r in rows}),
        "verdicts": dict(Counter(r[4] for r in rows)),
        "seconds": {
            "recorded": round(sum(float(r[7]) for r in rows), 1),
            "replayed": round(sum(float(r[8]) for r in rows), 1),
        },
    }


def probe(p: dict) -> dict:
    synth = [r for r in p["rows"] if r["case"] < 1000]
    heads = [r for r in p["rows"] if r["case"] >= 1000]

    def count(rows: list) -> dict:
        return dict(Counter(v for r in rows for v in r["verdict"].values()))

    return {
        "seed": p["seed"],
        "cases": len(synth),
        "verdicts": count(synth),
        "heads": len(heads),
        "heads_verdicts": count(heads),
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--replay-reproduce", type=Path, required=True)
    ap.add_argument("--replay-fix", type=Path, required=True)
    ap.add_argument("--probe", type=Path, nargs="+", required=True)
    ap.add_argument("--memory", type=Path)
    ap.add_argument("--atlas", type=Path, help="time_atlas.py's --json")
    ap.add_argument(
        "--atlas-commit",
        default="",
        help="the commit those times were taken at, when an earlier one",
    )
    ap.add_argument("--golden", required=True)
    ap.add_argument("--golden-fix", required=True)
    ap.add_argument("--commit", help="the clean commit the runs were made from (default: HEAD's)")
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
    stamp = a.commit or commit()
    raw = [json.loads(p.read_text(encoding="utf-8")) for p in a.probe]
    probes = [probe(p) for p in raw]
    steps = record_cases.recorded_steps({"reproduce": a.replay_reproduce, "fix": a.replay_fix})
    rep = {"reproduce": replays(a.replay_reproduce), "fix": replays(a.replay_fix)}
    memory = []
    if a.memory and a.memory.is_file():
        pat = re.compile(r"(mri_fill \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)")
        for m in pat.finditer(a.memory.read_text(encoding="utf-8")):
            memory.append(
                {
                    "case": m[1],
                    "mode": m[2],
                    "larmorx_mib": float(m[3]),
                    "freesurfer_mib": float(m[4]),
                }
            )
    atlas = json.loads(a.atlas.read_text(encoding="utf-8")) if a.atlas else []
    payload = {
        "name": NAME,
        "tool": "mri_fill (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_fill/) on "
        "larmorx-freesurfer-volume (the Talairach resamplings, the planes, masks and labels), "
        "larmorx-freesurfer-filter (the distance transform, the Voronoi diagram, the largest "
        "connected component, MRIsegment), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_fill) "
        "and its recon-all runs' recorded mri_fill steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "program": probes,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "steps": steps,
        "cases": record_cases.recorded(steps, {"": CALL})
        + record_cases.probe_cases("mri_fill", raw, MEMORY),
        "speed": record_cases.speed_from(a.speed, {"1": "recon-all's call"}, steps),
        "speed_note": a.speed_note,
        "atlas_times": atlas,
        **({"atlas_commit": a.atlas_commit} if a.atlas_commit else {}),
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mri_fill` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-fill/record.py` (queue items 3.2-34 to "
        "3.2-37; the whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mri_fill ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's call in both streams (`-a ../scripts/ponscc.cut.log -xform "
        "transforms/talairach.lta -segmentation aseg.presurf.mgz -ctab SubCorticalMassLUT.txt "
        "wm.mgz filled.mgz`) replayed by the replay tool on each recorded run (`filled.mgz` "
        "compared with FreeSurfer's provenance aside, the cutting planes' log byte for byte):",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not; on {' and '.join(map(str, r['threads']))} thread{'' if r['threads'] == [1] else 's'} "
            f"{r['seconds']['replayed']:.0f} s in all (recorded {r['seconds']['recorded']:.0f} s)."
        )
    lines += [
        "",
        "## The whole program against the official binary (the open probe)",
        "",
        "`validation/investigations/freesurfer-mri-fill-probe/compare.py` with the "
        "replica as the candidate: every option (with its values, without them), the "
        "segmentation's path and the fill without a segmentation on synthetic heads of 2 mm "
        "voxels (two hemispheres, a bridge, a brainstem), seeds inside and outside, `-lhonly`, "
        "`-rhonly`, `-topofix`, `-auto-man`, `-fillonly`, `-pointset`, `float` white matter "
        "(NaNs and infinities by their bits, kept with `FS_LEAVE_NANS`), two frames, 1 mm, 2^3 "
        "and one-slice volumes, unreadable inputs and unwritable outputs; `-atlas` (the ventricles "
        "filled from an atlas; FreeSurfer ships none: made atlases and morphs, near the identity, "
        "coarse, with NaNs and infinities, cut short, volumes that do not fit); exit status, standard "
        "output and error and every file written compared:",
        "",
    ]
    for p in probes:
        v = p["verdicts"]
        if p["cases"]:
            lines.append(
                f"- seed {p['seed']}: {p['cases']} cases; `reproduce` {v.get('identical', 0)} "
                f"identical, {v.get('different', 0)} different, {v.get('reproduce-skip', 0)} "
                "counted (FreeSurfer reads or writes memory it does not own: FS-53, FS-1300); `fix` "
                f"{v.get('fix-identical', 0)} identical, {v.get('fix-explained', 0)} different "
                f"with a notice, {v.get('fix-unexplained', 0)} without."
            )
        if p["heads"]:
            h = p["heads_verdicts"]
            lines.append(
                f"- With `--heads`, options recon-all does not give (the fill without a "
                f"segmentation, `-ccmask -T 3`, `-topofix`, `-lhonly`, `-rhonly -rval 120`, `-C`/"
                f"`-P` seeds with the logs and `-D`, `-CV`, `-fillonly -rhv`, `-auto-man` with "
                f"`-ctab`, `-atlas` with an atlas made from the head's own segmentation, with and "
                f"without `-segmentation`) on two recorded heads ({p['heads']} "
                f"calls): `reproduce` {h.get('identical', 0)} identical, "
                f"{h.get('different', 0)} different; `fix` {h.get('fix-identical', 0)} "
                f"identical, {h.get('fix-explained', 0)} with a notice, "
                f"{h.get('fix-unexplained', 0)} without."
            )
    lines += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_fill_golden.rs`: twelve "
        "cases on 32^3 volumes of 2 mm made with integer arithmetic (recon-all's call with the "
        "log and a colour table, the fill without a segmentation with `-L`, `-topofix`, "
        "`-fillonly -rhv`, a `float` white matter with NaNs by their bits, `-lhonly` without a "
        "segmentation (FS-1301), `-rval` without its value (FS-1292), an output into a missing "
        "folder (FS-1299); `-atlas` on 56 x 24 x 24 volumes of 4 mm, with its morph and with one "
        "cut short (FS-2070); the hole filling with `-T` 100 and 27 (FS-1296: it ends)), on every "
        f"platform: `reproduce` `{a.golden}`, the official program's value on the same inputs "
        f"(`prog.py --golden`); the default `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_FILL_CASES`: recon-all's call and the fill "
        "without a segmentation on ds000005 sub-01's classic files, one thread; the rule: at "
        "most 10 % above FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for m in memory:
        lines.append(
            f"- {m['case']} ({m['mode']}): {m['larmorx_mib']:.0f} MiB, FreeSurfer "
            f"{m['freesurfer_mib']:.0f} MiB."
        )
    if atlas:
        lines += [
            "",
            "## `-atlas` on a head",
            "",
            "`validation/probes/fs-fill/time_atlas.py`: the head with an atlas of its own ventricles, "
            "recon-all's segmentation, both programs in the same loop (a first estimate: other jobs "
            f"ran beside it{f'; taken at commit `{a.atlas_commit}`' if a.atlas_commit else ''}):",
            "",
        ]
        for t in atlas:
            f, x = t["freesurfer"], t["larmorx"]
            lines.append(
                f"- {t['threads']} thread(s), {t['rounds']} round(s), load {t['load']:.0f}: "
                f"FreeSurfer {f['seconds']:.0f} s and {f['peak_mib']:.0f} MiB, larmorx "
                f"{x['seconds']:.0f} s and {x['peak_mib']:.0f} MiB."
            )
    if payload["speed"]:
        lines += [
            "",
            "## Speed",
            "",
            "`validation/probes/fs-speed/time_steps.py`: recon-all's call, the programs in turns in one memory box, the same thread "
            f"count on every side, the medians in seconds. {a.speed_note}",
            "",
            *record_cases.speed_lines(payload["speed"]),
        ]
    (a.out / f"{NAME}.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {a.out / NAME}.json and .md from {stamp}")
    return 1 if stamp.endswith("-dirty") else 0


if __name__ == "__main__":
    raise SystemExit(main())
