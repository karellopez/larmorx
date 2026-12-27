# SPDX-License-Identifier: Apache-2.0
"""mri_edit_wm_with_aseg's validation record from the replica's runs: ``docs/validation/freesurfer-mri-edit-wm-with-aseg.{json,md}``.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the replays of recon-all's ``mri_edit_wm_with_aseg`` steps (the replay tool's text output, one file per
mode: ``freesurfer-replay run <run> <its steps>`` for each recorded run), the open probe's
summaries (``validation/investigations/freesurfer-mri-edit-wm-with-aseg-probe/compare.py --json``, one per
seed; the heads' cases with ``--heads`` in one of them or a file of their own), the memory figures
of ``tests/parity/test_memory_peak.py`` (its printed lines) and the golden values, and writes the
record with the commit it was made from (a clean one: a record stamped ``-dirty`` is redone).

    python -P validation/probes/fs-editwm/record.py --replay-reproduce <out> --replay-fix <out> \\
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

NAME = "freesurfer-mri-edit-wm-with-aseg"
STEP = re.compile(
    r"^(\S+) (\S+) \((\w+), (\d+) thread\): (\w+); exit (\d+) recorded, (\d+) replayed; "
    r"([\d.]+) s recorded, ([\d.]+) s now$",
    re.M,
)


CLASSIC = (
    "recon-all's call: the white matter corrected by the labels",
    "mri_edit_wm_with_aseg -keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz wm.asegedit.mgz",
)
#: FreeSurfer 8's stream: five calls a run, in its order
V8 = {
    "1": ("FreeSurfer 8's stream: the entorhinal cortex's white matter in the image", "mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 255 255 brain.finalsurfs.mgz brain.finalsurfs.mgz"),
    "2": ("FreeSurfer 8's stream: the junction of amygdala and cortex in the image", "mri_edit_wm_with_aseg -sa-fix-acj aseg.presurf.mgz 255 255 brain.finalsurfs.mgz brain.finalsurfs.mgz"),
    "3": ("FreeSurfer 8's stream: the white matter corrected by the labels", "mri_edit_wm_with_aseg -keep-in -fix-ento-wm entowm.mgz 3 255 255 -fix-acj aseg.presurf.mgz 255 255 -fill-seg-wm -fix-scm-ha 1 wm.seg.mgz brain.mgz aseg.presurf.mgz wm.asegedit.mgz"),
    "4": ("FreeSurfer 8's stream: the entorhinal cortex's white matter in the final volume", "mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 3 255 255 wm.mgz wm.mgz"),
    "5": ("FreeSurfer 8's stream: the junction of amygdala and cortex in the final volume", "mri_edit_wm_with_aseg -sa-fix-acj aseg.presurf.mgz 255 255 wm.mgz wm.mgz"),
}  # fmt: skip


def recorded_steps(texts: dict[str, Path]) -> list[dict]:
    """Each recorded step of each mode's replay: its run, name and verdict."""
    return [
        {"run": m[1], "step": m[2], "mode": mode, "verdict": m[5].lower()}
        for mode, path in texts.items()
        for m in STEP.finditer(path.read_text(encoding="utf-8"))
    ]


def probe_cases(probes: list[dict]) -> list[dict]:
    """The probe's command lines (``compare.py``'s rows), one case each."""
    out = []
    for p in probes:
        for r in p["rows"]:
            rep, fix, v = r["reproduce"], r["fix"], r["verdict"]
            ids = ", ".join(x for x in rep["notices"] if x in ("FS-52", "FS-53", "FS-1236"))
            if v["reproduce"].endswith("skip"):
                outcome, why = "expected-divergence", f"FreeSurfer reads or writes memory it does not own ({ids}): its answer is not one to compare"  # fmt: skip
            elif rep["differ"]:
                outcome, why = "fail", "; ".join(rep["differ"])[:240]
            else:
                outcome = "both-error" if r["official_exit"] else "pass"
                why = "FreeSurfer's exit status, lines and files, every one, in `reproduce`"
                why += "; in `fix` the same" if not fix["differ"] else f"; in `fix` the corrections it names: {', '.join(fix['notices'])}"  # fmt: skip
            head = r["case"] >= 1000
            what = f"a recorded head ({r['folder']})" if head else f"a made-up head (seed {p['seed']})"  # fmt: skip
            out.append(record_cases.entry(f"options/{p['seed']}-{r['case']:03d}", "options", what,
                       record_cases.command("mri_edit_wm_with_aseg", r["args"]), outcome, "0/1" if outcome == "fail" else "1/1", why))  # fmt: skip
    return out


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
    """The ``mri_edit_wm_with_aseg`` steps of one mode's replay output: verdicts and times."""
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
    steps = recorded_steps({"reproduce": a.replay_reproduce, "fix": a.replay_fix})
    rep = {"reproduce": replays(a.replay_reproduce), "fix": replays(a.replay_fix)}
    memory = []
    if a.memory and a.memory.is_file():
        pat = re.compile(
            r"(mri_edit_wm_with_aseg \S+) \((\w+)\): larmorx ([\d.]+) MiB, FreeSurfer ([\d.]+)"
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
        "tool": "mri_edit_wm_with_aseg (FreeSurfer 8.2.0)",
        "status": "experimental",
        "larmorx_commit": stamp,
        "generated": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "replica": "crates-freesurfer/larmorx-freesurfer-volumes (src/mri_edit_wm_with_aseg/) on "
        "larmorx-freesurfer-volume (label copies, dilations, FixSubCortMassHA, MRIfixEntoWM, "
        "LabelAmygalaCortalJunction), the larmorx-freesurfer program",
        "reference": "FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_edit_wm_with_aseg) "
        "and its recon-all runs' recorded mri_edit_wm_with_aseg steps (oracles/freesurfer-8.2.0/runs/)",
        "replay": rep,
        "program": probes,
        "golden_sha256": {"reproduce": a.golden, "fix": a.golden_fix},
        "memory": memory,
        "steps": steps,
        "cases": record_cases.recorded(
            steps,
            {
                "": CLASSIC,
                **{
                    f"{r}/{k}": v
                    for r in {s["run"] for s in steps}
                    if r.endswith("-v8")
                    for k, v in V8.items()
                },
            },
            corrected="FS-1237",
        )
        + probe_cases(raw),
        "speed": record_cases.speed_from(a.speed, {"1": "the classic stream's call"}, steps),
        "speed_note": a.speed_note,
    }
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / f"{NAME}.json").write_text(json.dumps(payload, indent=1) + "\n", encoding="utf-8")
    lines = [
        "# Validation: FreeSurfer's `mri_edit_wm_with_aseg` (replica)",
        "",
        f"Status `experimental`. Generated {payload['generated']} on {payload['platform']} from "
        f"commit `{stamp}` with `validation/probes/fs-editwm/record.py` (queue item 3.2-32; the "
        "whole program).",
        "",
        f"- **Replica:** {payload['replica']} (`larmorx-freesurfer [--upstream-defects "
        "reproduce|fix] freesurfer mri_edit_wm_with_aseg ...`).",
        f"- **Reference:** {payload['reference']}.",
        "",
        "## The recorded steps",
        "",
        "recon-all's calls (the classic stream's `-keep-in wm.seg.mgz brain.mgz aseg.presurf.mgz "
        "wm.asegedit.mgz`; v8's five: the stand-alone entorhinal and amygdala-cortical-junction "
        "fills of `brain.finalsurfs.mgz` and `wm.mgz` and the main call with `-fix-ento-wm`, "
        "`-fix-acj`, `-fill-seg-wm`, `-fix-scm-ha 1`) replayed by the replay tool on each recorded "
        "run (the written volumes compared, FreeSurfer's provenance aside; the default differs by "
        "FS-1237's voxels):",
        "",
    ]
    for mode, r in rep.items():
        v = r["verdicts"]
        lines.append(
            f"- `{mode}`: {r['steps']} steps of {len(r['runs'])} runs, **{v.get('REPRODUCED', 0)} "
            f"reproduced**, {r['steps'] - v.get('REPRODUCED', 0)} not; at one thread "
            f"{r['seconds']['replayed']:.0f} s in all (recorded {r['seconds']['recorded']:.0f} s)."
        )
    lines += [
        "",
        "## The whole program against the official binary (the open probe)",
        "",
        "`validation/investigations/freesurfer-mri-edit-wm-with-aseg-probe/compare.py` with the "
        "replica as the candidate: every option, given last or with too few values, by its first "
        "letter; a two-hemisphere head with every label the program edits by, its segmentation as "
        "`int`, bytes (the search for paths to cortex then runs) and `float`, a `float` T1 with "
        "NaNs and infinities, a `float` white matter, volumes of another extent, a head down to the "
        "first slice; the stand-alone options, `-keep`, unwritable outputs; exit status, standard "
        "output and error (the time masked) and every file written compared:",
        "",
    ]
    for p in probes:
        v = p["verdicts"]
        if p["cases"]:
            lines.append(
                f"- seed {p['seed']}: {p['cases']} cases; `reproduce` {v.get('identical', 0)} "
                f"identical, {v.get('different', 0)} different, {v.get('reproduce-skip', 0)} "
                "counted (FreeSurfer reads or writes memory it does not own: FS-52, FS-53, "
                "FS-1236); `fix` "
                f"{v.get('fix-identical', 0)} identical, {v.get('fix-explained', 0)} different "
                f"with a notice, {v.get('fix-unexplained', 0)} without."
            )
        if p["heads"]:
            h = p["heads_verdicts"]
            lines.append(
                f"- With `--heads`, options recon-all does not give (`-fcd`, `-lh`, `-fill-seg-wm`, "
                f"`-fillven 0`) and recon-all's calls with the segmentation as bytes, on two "
                f"recorded heads ({p['heads']} "
                f"calls): `reproduce` {h.get('identical', 0)} identical, "
                f"{h.get('different', 0)} different; `fix` {h.get('fix-identical', 0)} "
                f"identical, {h.get('fix-explained', 0)} with a notice, "
                f"{h.get('fix-unexplained', 0)} without."
            )
    lines += [
        "",
        "## Golden cases",
        "",
        "`crates-freesurfer/larmorx-freesurfer-volumes/tests/mri_edit_wm_with_aseg_golden.rs`: nine "
        "cases on 32^3 volumes made with integer arithmetic (recon-all's classic call, its v8 call "
        "without `-fix-acj`, the segmentation as bytes, the stand-alone entorhinal fill, `-lh -fcd "
        "-fillven 0 -keep`, `-keep-hailvcp` (FS-1238) into a missing folder (FS-1240), `-wmsa -rh` "
        "with a `float` T1 with NaNs and infinities by their bits, an option without its value "
        "(FS-1239), `-fix-scm-ha-only`), on every "
        f"platform: `reproduce` `{a.golden}`, the official program's value on the same inputs "
        f"(`prog.py --golden`); the default `{a.golden_fix}`.",
        "",
        "## Memory",
        "",
        "`tests/parity/test_memory_peak.py` (`MRI_EDIT_WM_WITH_ASEG_CASES`: recon-all's classic "
        "and v8 calls on ds000005 sub-01's files, one thread; the rule: at most 10 % above "
        "FreeSurfer's peak plus 8 MiB):",
        "",
    ]
    for m in memory:
        lines.append(
            f"- {m['case']} ({m['mode']}): {m['larmorx_mib']:.0f} MiB, FreeSurfer "
            f"{m['freesurfer_mib']:.0f} MiB."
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
