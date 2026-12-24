# SPDX-License-Identifier: Apache-2.0
"""The validation record of FreeSurfer's programs on DICOM series: ``docs/validation/freesurfer-dicom-series.{json,md}``.

    python -P validation/probes/fs-dicom-series/record.py <folder of the JSON files and golden.log> --commit <sha>

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS. Every number of the page comes from the files the README's
commands write: ``plain``, ``options``, ``programs``, ``made``, ``fix``, ``places``, ``places-made``, ``gradients``,
``gradients-official``, ``heads``, ``autorecon1``, ``trial`` (``.json``) and ``golden.log``."""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import re
from pathlib import Path

REPO = Path(__file__).resolve().parents[3]
NAME = "freesurfer-dicom-series"
FILES = (
    "plain",
    "options",
    "programs",
    "made",
    "fix",
    "places",
    "places-made",
    "gradients",
    "gradients-official",
    "heads",
    "autorecon1",
    "trial",
)


def total(d: dict, *keys: str) -> int:
    return sum(d.get(k, 0) for k in keys)


def row(what: str, n: dict) -> str:
    crash = total(n, "crash", "crash_known")
    return (
        f"| {what} | {sum(n.values()):,} | {n.get('same', 0):,} | {crash:,} | {n.get('never_set', 0):,} | "
        f"{total(n, 'different', 'crash_not_here'):,} |"
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("folder", type=Path)
    ap.add_argument("--commit", required=True)
    ap.add_argument(
        "--golden-commit",
        default="",
        help="that of the further calls, the seeded cases and random testing, when it is later",
    )
    a = ap.parse_args()
    d = {f: json.loads((a.folder / f"{f}.json").read_text(encoding="utf-8")) for f in FILES}
    golden = (a.folder / "golden.log").read_text(encoding="utf-8")
    official, skipped = re.search(
        r"^OFFICIAL_SHA256 (\w{64}) \(skipped (\d+)\)", golden, re.M
    ).groups()
    fix = re.search(r"^FIX_SHA256 (\w{64})", golden, re.M)[1]
    ncases = int(
        re.search(
            r"const N: usize = (\d+);",
            (
                REPO
                / "crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series_official.rs"
            ).read_text(encoding="utf-8"),
        )[1]
    )
    cases = REPO / "crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series/cases.rs"
    ncalls = re.search(r"CALLS: \[&str; (\d+)\]", cases.read_text(encoding="utf-8"))[1]
    rec = {
        "tools": ["mri_convert", "mri_info"],
        "upstream": "FreeSurfer 8.2.0",
        "status": "experimental",
        "queue": "3.7-16, 3.7-17",
        "commit": a.commit,
        "date": datetime.date.today().isoformat(),
        "platform": f"{platform.system()} {platform.machine()}",
        "golden": {
            "commit": a.golden_commit or a.commit,
            "cases": ncases,
            "skipped": int(skipped),
            "OFFICIAL_SHA256": official,
            "FIX_SHA256": fix,
        },
        **d,
    }
    out = REPO / "docs" / "validation"
    (out / f"{NAME}.json").write_text(json.dumps(rec, indent=1) + "\n", encoding="utf-8")

    def place(name: str, told: dict) -> str:
        cells = []
        for side in ("FreeSurfer", "larmorx"):
            t = told[side]
            slices = sum(v for k, v in t.items() if "voxels" not in k)
            good, bad = t.get("voxels set straight", 0), t.get("voxels set straight, wrong", 0)
            cells += [f"{t.get('yes', 0):,} of {slices:,}", f"{good:,} of {good + bad:,}"]
        return f"| {name} | " + " | ".join(cells) + " |"

    def head(h: dict) -> str:
        s, m = h["seconds"], h["memory_mib"]
        sides = ("FreeSurfer", "larmorx")
        times = " | ".join(f"{s[x]['1']:.2f}, {s[x]['4']:.2f}" for x in sides)
        r = h["recon_all"]
        end = "ends" if r["status"]["official"] == 0 else "refuses several frames"
        return (
            f"| {h['what']} | {h['files']} | {times} | {m['FreeSurfer']['1']:.0f} | {m['larmorx']['1']:.0f} | "
            f"{end}: {r['reproduce'].lower()}, {r['fix'].lower()} |"
        )

    def step(r: dict) -> str:
        return (
            f"| {r['step']} | `{r['program']}` | {r['FreeSurfer']:.1f} | {r['reproduce']['seconds in the run']:.1f}, "
            f"{r['fix']['seconds in the run']:.1f} | {r['reproduce']['alone'] or '–'} | {r['fix']['alone'] or '–'} |"
        )

    def told(verdict: str) -> int:
        its = d["trial"]["tools"].values()
        return sum(t["implementations"]["replica"].get(verdict, 0) for t in its)

    ar = d["autorecon1"]
    same = {
        m: sum(n for v, n in w["files"].items() if v != "differs") for m, w in ar["whole"].items()
    }
    changed = next(x for x in ar["whole"]["fix"]["differ"] if "brainmask.mgz" in x)
    all_s = [
        sum(r["FreeSurfer"] for r in ar["steps"]),
        *(sum(r[m]["seconds in the run"] for r in ar["steps"]) for m in ("reproduce", "fix")),
    ]
    f = d["fix"]["all"]
    off = {k: d[k] for k in ("gradients", "gradients-official")}
    worst = max((r for r in off["gradients-official"]["by"]), key=lambda r: r[4])
    ours = max(r[4] for r in off["gradients"]["by"])
    md = [
        "# Validation: FreeSurfer's programs on DICOM series (replicas)",
        "",
        f"Status `experimental`. Generated {rec['date']} on {rec['platform']} from commit `{a.commit}` with "
        "`validation/probes/fs-dicom-series/record.py`"
        + (
            f"; the further calls, the seeded cases and random testing from `{a.golden_commit}`."
            if a.golden_commit
            else "."
        ),
        "",
        "Every FreeSurfer program that is given a DICOM file reads its whole series with dcm2niix. In larmorx: "
        "crates-freesurfer/larmorx-freesurfer-io on the main package's port of dcm2niix (`docs/dcm2niix.md`); behaviour "
        "`specs/freesurfer-dicom-series.md`.",
        "",
        "## Against FreeSurfer's programs, `reproduce`",
        "",
        "Exit status, every line, every file and byte. FreeSurfer crashes, or gives memory contents (told by a second "
        "run with other memory): counted apart.",
        "",
        "| what | runs | the same | FreeSurfer crashes | memory contents | different |",
        "|---|---:|---:|---:|---:|---:|",
        *[
            row(f"`{c.replace('@', '<file>')}`, the public sets", n)
            for c, n in d["plain"]["calls"].items()
        ],
        row(
            f"`mri_convert`, {len(d['options']['calls'])} ways to ask it, the public sets",
            d["options"]["all"],
        ),
        row(
            f"{len(d['programs']['calls'])} further calls (other programs, other names for the file, what follows the reading), four series",
            d["programs"]["all"],
        ),
        row("`mri_convert`, made-up series", d["made"]["all"]),
        f"| the seeded cases, on every platform (`tests/fs_dicom_series_official.rs`) | {ncases} | {ncases - int(skipped)} | "
        f"{skipped}, with memory contents | | 0 |",
        "",
        "A second DICOM series in one run crashes FreeSurfer (FS-2106): so do `mri_mask`, `mri_diff`, `mri_segstats` with two DICOM files and "
        "`mri_concat` with one, which it reads twice.",
        "",
        "## By default, against what the files say",
        "",
        f"On the public sets {f.get('same', 0):,} of {sum(f.values()):,} runs of `mri_convert` and `mri_info` give FreeSurfer's result; {f.get('noted', 0):,} "
        f"another one with a notice of the defect, {f.get('different', 0)} without.",
        "",
        "`places.py`: is every slice at the voxels its own file puts it, with its values? A tilted gantry's image is set straight, its voxels must lie "
        "between their neighbours' values.",
        "",
        "| series | FreeSurfer: slices | straightened voxels | larmorx: slices | straightened voxels |",
        "|---|---:|---:|---:|---:|",
        place("made up, their files agreeing with one another", d["places-made"]),
        place("the public sets, up to 24 files a folder", d["places"]),
        "",
        "The slices larmorx has not: volumes computed from others (a mean of a diffusion series), which dcm2niix leaves out; in the public sets also GE's reversed "
        "volumes, turned as dcm2niix turns them (48), slices at uneven distances, which no volume can hold (6), and series that give no volume, with an error (87): "
        "localizers in three planes, which FreeSurfer's settings stack (`--dcm2niix-no-ForceStackSameSeries` gives a volume of each plane), and a gantry tilted along the rows. "
        "The straightened voxels counted wrong lie at the edge of a CT's field of view, where dcm2niix takes the nearer value rather than one between it and the filling.",
        "",
        f"`gradients.py`, {off['gradients']['series']} diffusion series whose files tell their directions: in the axes the table names, the largest angle between a direction and "
        f"the files' own is {ours:.2f} degrees; FreeSurfer's {worst[4]:.2f} ({worst[0]}, FS-2119).",
        "",
        "## Whole heads",
        "",
        f"`heads.py`, the machine's load {d['heads']['load']:.0f}: first estimates of the times. `mri_convert` in seconds (1 thread, 4 threads) and MiB; `recon-all -i <file> "
        "-motioncor`, the classic stream: its volumes and status against FreeSurfer's with `reproduce` and by default.",
        "",
        "| head | files | FreeSurfer, s | larmorx, s | FreeSurfer, MiB | larmorx, MiB | `recon-all` |",
        "|---|---:|---:|---:|---:|---:|---|",
        *[head(h) for h in d["heads"]["heads"].values()],
        "",
        "## `recon-all -i <file> -autorecon1`",
        "",
        "The first head above, the classic stream, from the DICOM files to `brainmask.mgz`: larmorx's own `recon-all` with every program larmorx's, against FreeSurfer's own recorded run "
        f"({ar['threads']} threads on both sides). With `reproduce` (FreeSurfer's own `talairach_avi`, of which larmorx has a clean room alone) every one of the {same['reproduce']} files of the finished "
        f"subject is FreeSurfer's; by default {len(ar['whole']['fix']['differ'])} differ: the bias correction's `exp` rounded exactly (steps 5 and 8), the Talairach matrix of the clean room, and what is made of them: "
        f"`brainmask.mgz`, {changed.split('; ')[-1]}.",
        "",
        "| step | program | FreeSurfer, s | larmorx, s: `reproduce`, default | the step alone from FreeSurfer's inputs: `reproduce` | default |",
        "|---:|---|---:|---:|---|---|",
        *[step(r) for r in ar["steps"]],
        f"| | all | {all_s[0]:.0f} | {all_s[1]:.0f}, {all_s[2]:.0f} | | |",
        "",
        "The times are first estimates (a machine with much other work, each side once).",
        "",
        "## Random testing",
        "",
        f"`freesurfer-mri-convert-dicom` and `freesurfer-mri-info-dicom` (`docs/validation/difftest.md`): series made for each call, one in six with damaged bytes, seed `{d['trial']['seed']}`, "
        f"{d['trial']['cases']:,} calls: {told('agree'):,} agree, {told('notice'):,} name a correction that changed nothing, {told('undefined'):,} are undefined (FreeSurfer's memory, crashes), "
        f"{told('timeout'):,} ended at the time limit (FreeSurfer hangs on an image it has freed, FS-2103), {told('differ'):,} differ, on damaged files: `validation/difftest/triage.toml` says why.",
        "",
        "## Golden cases",
        "",
        f"`crates-freesurfer/larmorx-freesurfer-volumes/tests/fs_dicom_series_official.rs`: {ncases} small series under {ncalls} calls: `reproduce` `{official}` (the official programs' own), "
        f"default `{fix}`.",
        "",
        "## Defects",
        "",
        "FS-2103 to FS-2126 (`docs/findings/upstream-defects.md`; `docs/findings/freesurfer-dicom-series.md`), and dcm2niix's own (`DCM-01` and on).",
        "",
    ]
    (out / f"{NAME}.md").write_text("\n".join(md), encoding="utf-8")
    print(f"wrote {NAME}.json and .md ({a.commit})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
