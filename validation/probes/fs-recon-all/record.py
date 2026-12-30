# SPDX-License-Identifier: Apache-2.0
"""The validation record ``docs/validation/freesurfer-recon-all`` (``.json`` and ``.md``): recon-all's command
line, checks, records and first steps, its helpers, and mri_seg_diff.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads the replica's probe results).

Reads the numbers of ``check.py`` (``helpers.json``, ``records.json``, ``steps.json``), ``variables.py``
(``calls.json``, ``flags.json``, ``random.json``) and ``seg_diff_real.py`` (``segdiff.json``) from one folder, and the
memory test's lines, and writes the record with the commit they were made from (a clean one).

    python -P validation/probes/fs-recon-all/record.py <folder> --memory memory.log
"""

from __future__ import annotations

import argparse
import datetime
import json
import platform
import subprocess
from collections import Counter
from pathlib import Path
from statistics import median

REPO = Path(__file__).resolve().parents[3]
OUT = REPO / "docs" / "validation" / "freesurfer-recon-all"
SETS = {
    "helpers": "UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version, rca-config, rca-config2csh, csvprint "
    "and mri_seg_diff: every option, message and failure; the status, both streams and every file",
    "records": "recon-all from its first line to its last without a step: the subject's folders and records, "
    "-clean and -superclean, the points, the guards, -onlyversions; the status, both streams and every file",
    "steps": "recon-all's first steps (-i, -T2, -FLAIR, -xmask, -motioncor), with -dontrun and run on small "
    "volumes; the status, both streams and every file",
    "volumes": "every step on the volumes (from -synthstrip to -fill), printed with -dontrun: on a new subject, on one an "
    "earlier run made and on one with newer files, with every flag of theirs, both streams, sMRIPrep's calls; and real "
    "runs that end at their first program; the same",
    "surfaces": "every step on the surfaces, printed with -dontrun: on a new subject, on one an earlier run made and on one with "
    "newer files, with every flag of theirs; the same",
    "last": "whole streams (-all) and the last steps (from -curvstats to -termscript), printed with -dontrun, sMRIPrep's "
    "calls among them; the same",
    "runs": "whole real runs with stand-ins in the programs' places (each writes down its call and makes its files): both "
    "streams, the retries of the Talairach check, edits, a failure at the first and at the second call of every program; "
    "the same, and each program's arguments, folder and thread counts",
    "surface-runs": "real runs of the steps on the surfaces with stand-ins: one hemisphere after the other and side by side, the "
    "second fix of the topology, a person's points, a failure at three calls of every program; the same",
    "last-runs": "real runs with stand-ins of recon-all -all from the image to the last table, and of the last steps, a "
    "failure at three calls of every program; the same",
    "random-runs": "random real runs with stand-ins: a subject in one of five states, one to six flags, a program that "
    "fails in a third of them, a quarter with -dontrun; the same",
    "random-surfaces": "the same for the steps on the surfaces",
    "random-last": "the same for the groups of steps and the last ones",
    "long": "the scripts of the longitudinal stream's start (rca-long-tp-init, rca-base-init, longmc, mri_add_new_tp, make_upright, "
    "fname2stem) with stand-ins for their programs: every option, message and failure; the status, both streams, every file and its mode",
    "long-runs": "recon-all -base, -long, -long-samseg, -addtp and -restart with stand-ins: a base made, a time point from it, both again "
    "after edits, a failure at their programs; the same",
    "random-long": "random calls of -base and -long with the steps' flags, a program that fails in a third of them; the same",
    "edits": "recon-all -show-edits on a subject edited by hand, with FreeSurfer's and larmorx's own mri_compile_edits, and "
    "SET_FS_CMD_TIMING's two files; the same",
    "sbatch": "recon-all -sbatch with a program in the queue's place that writes down what it is given: the account, the job's name, the "
    "threads, no account, no queue, a queue that fails; the status, both streams and every file",
    "calls": "recon-all's calls: sMRIPrep's and the reference runs', the longitudinal stream's, every refusal; the "
    "status, the messages and every variable of the script once its checks are done",
    "flags": "every flag of recon-all by each of its names and every parameter, in both streams; the same",
    "random": "random calls of three to eight flags; the same",
}


def commit() -> str:
    def git(*a: str) -> str:
        r = subprocess.run(["git", "-C", str(REPO), *a], check=True, capture_output=True, text=True)
        return r.stdout.strip()

    dirty = git("status", "--porcelain", "--untracked-files=no")
    return git("rev-parse", "--short=12", "HEAD") + ("-dirty" if dirty else "")


def joined(folder: Path, name: str) -> dict:
    """A set's numbers; of the random runs, every seed's together."""
    parts = [json.loads(f.read_text()) for f in sorted(folder.glob(f"{name}.json"))]
    parts += [json.loads(f.read_text()) for f in sorted(folder.glob(f"{name}:*.json"))]
    s = dict(parts[0])
    if len(parts) > 1:
        s["cases"] = sum(x["cases"] for x in parts)
        s["runs_of_other_seeds"] = len(parts) - 1
        for key in ("counts", "defects"):
            n: Counter[str] = Counter()
            for x in parts:
                n.update(x[key])
            s[key] = dict(n)
    # (the cases one by one stay with the run)
    s.pop("rows", None)
    return s


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("folder", type=Path)
    p.add_argument("--memory", type=Path, required=True)
    a = p.parse_args()
    sets = {k: joined(a.folder, k) for k in SETS}
    played = json.loads((a.folder / "recorded-steps.json").read_text())
    printed = json.loads((a.folder / "recorded-dontrun.json").read_text())
    prep = json.loads((a.folder / "smriprep.json").read_text())
    real = json.loads((a.folder / "segdiff.json").read_text())
    lines = [x.lstrip(".") for x in a.memory.read_text().splitlines()]
    memory = [x for x in lines if x.startswith(("mri_seg_diff ", "recon-all's last "))]
    day = datetime.date.today().isoformat()
    stamp = commit()
    data = {
        "tool": "recon-all (part), its helpers, mri_seg_diff",
        "status": "experimental",
        "date": day,
        "commit": stamp,
        "system": f"{platform.system()} {platform.machine()}",
        "reference": "FreeSurfer 8.2.0 (freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45), tcsh 6.21.00",
        "sets": sets,
        "recorded_runs_played": played,
        "recorded_subjects_dontrun": printed,
        "smriprep_calls": prep,
        "mri_seg_diff_on_heads": real,
        "memory": memory,
    }
    OUT.with_suffix(".json").write_text(json.dumps(data, indent=1) + "\n")

    def number(s: dict, start: str, word: str) -> int:
        return sum(n for k, n in s["counts"].items() if k.startswith(start) and word in k)

    rows = ""
    for k, what in SETS.items():
        s = sets[k]
        fix = "fix" if "variables" in s else "default"
        rows += (
            f"| `{k}` | {what} | {s['cases']} | {number(s, 'reproduce', 'identical')} | "
            f"{number(s, 'reproduce', 'not reproduced')} | {number(s, 'reproduce', 'DIFFERENT')} | "
            f"{number(s, fix, 'identical')} | {number(s, fix, 'with a notice')} | {number(s, fix, 'DIFFERENT')} |\n"
        )
    variables = sum(s.get("variables", 0) for s in sets.values())
    good = sum(r["reproduce"] and r["fix"] for r in real)
    times = "; ".join(
        f"{c}: FreeSurfer {median(r['official_s'] for r in real if r['call'] == c):.2f} s, larmorx "
        f"{median(r['fix_s'] for r in real if r['call'] == c):.2f} s"
        for c in ("equal", "diff", "merge")
    )
    same = sum(not r["rows"] for r in played)
    seen = sum(r["steps"] for r in played)
    calls = sum(sum(n for k, n in r["counts"].items() if k != "commands") for r in printed)
    alike = sum(r["counts"].get("identical", 0) for r in printed)
    fails = {r["scenario"]["fail"] for r in prep if r["scenario"].get("fail")}
    prep_calls = sum(r["calls"] for r in prep)
    prep_same = sum(not r["different"] for r in prep)
    text = f"""# Validation: FreeSurfer's `recon-all`, its helpers and `mri_seg_diff` (replica)

Status `experimental`. Generated {day} on Linux x86_64 from commit `{stamp}` with
`validation/probes/fs-recon-all/record.py` (queue items 3.7-01 to 3.7-13).

- **Replica:** `crates-freesurfer/larmorx-freesurfer-recon`, the larmorx-freesurfer program (`larmorx-freesurfer
  [--upstream-defects reproduce|fix] freesurfer recon-all ...`).
- **Reference:** FreeSurfer 8.2.0's official scripts and `mri_seg_diff` (Ubuntu 22.04, `/bin/tcsh` 6.21.00).
- **Not in this record:** the programs themselves: each has its own record; whole heads with larmorx's programs:
  `validation/investigations/freesurfer-whole-stream`. The longitudinal stream's own programs: `freesurfer-longitudinal.md`;
  a whole head through that stream has not been compared yet.

## Against the official programs

`reproduce` must give FreeSurfer's result; the default may differ only where it names a defect it corrects. "Not
reproduced": tcsh's trace of its own lines (`-debug`, `-verbose`, `-echo`), a name with a blank, which FreeSurfer splits, and the links of `-curvHK -parallel`, which FreeSurfer now and then loses (FS-1833). In the whole runs (all sets but the last three) every file's mode is compared too.

| Set | What is compared | Cases | `reproduce` identical | not reproduced | different | default identical | different, with a notice | without |
|---|---|---|---|---|---|---|---|---|
{rows}
{variables:,} variables compared in the last three sets. Masked on both sides: dates, process numbers, temporary names, the
system's name, limits and memory, `ls -l`'s lines, the figures of `fs_time`.

Recorded: `tests/recon_official.rs` (the digests of the official runs; the default's on every system).

## The recorded runs

Six heads, each recorded three times (the classic stream with 4 threads and with 1, FreeSurfer 8's stream), a seventh with its
T2-weighted image, and an eighth longitudinally (two time points, their base, one of them again from the base). larmorx's recon-all ran from the
T1-weighted image with every program played from the recording (`recorded.py steps`): {same} of {len(played)} runs without a difference in {seen}
recorded calls: the program, its arguments, folder and environment, every file of the subject's folder before the call, the list of commands and the
state at the end. (Not compared: the environment's dump, `touch/nu.touch`'s date, the logs that hold a run's times (`rca-base-init.log`, `rca-long-tp-init.log`, `orig_nu.log`), and `talairach_avi_QA.log`, which the
recorded session's language made `0,00000`: FS-1679.)

`-dontrun` on the finished recorded subjects (`recorded.py dontrun`: every name, link and time), twelve calls each, sMRIPrep's among them, against
the official script: {alike} of {calls} identical, output and folder.

## sMRIPrep's calls one after the other

sMRIPrep (0.20) runs recon-all in nine calls and, before each, looks at the subject's files and their times to leave out what is there. Its own interface asked for the
calls, once on a subject FreeSurfer's script works on and once on larmorx's (`smriprep_calls.py`, the programs replaced by stand-ins): {len(prep)} scenarios (one image or two, a T2 or a FLAIR image,
voxels under 1 mm, a wide field of view, both streams, everything again on the finished subject, a failure at one of {len(fails)} programs and a second run that goes on), {prep_calls} calls with
`reproduce`: {prep_same} of {len(prep)} scenarios the same, each call's command, status, streams, files and modes. The default goes on where FreeSurfer 8.2.0 stops for images with voxels under 1 mm (FS-1834).

## `mri_seg_diff` on the recorded heads

recon-all runs it only on a second run after a person's edit, which no recording has: here with recon-all's own relabelling
of the hypointensities in the place of the edit, on the six classic recordings (the difference of two equal segmentations,
of two different ones, and the difference merged back): {good} of {len(real)} calls give FreeSurfer's volumes, voxels and header, in
both modes. Wall times, medians of the six heads, one run each beside other jobs (a first estimate): {times}. (Measured by
relay 81 on `b0be2a30e`, the program unchanged since.)

## Memory

{chr(10).join("- " + m for m in memory)}
"""
    OUT.with_suffix(".md").write_text(text)
    print(OUT.with_suffix(".md"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
