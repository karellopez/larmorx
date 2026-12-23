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
from pathlib import Path
from statistics import median

REPO = Path(__file__).resolve().parents[3]
OUT = REPO / "docs" / "validation" / "freesurfer-recon-all"
SETS = {
    "helpers": "UpdateNeeded, fsr-checkxopts, fs-check-os, fs-check-version, rca-config, rca-config2csh and "
    "mri_seg_diff: every option, message and failure; the status, both streams and every file",
    "records": "recon-all from its first line to its last without a step: the subject's folders and records, "
    "-clean and -superclean, the points, the guards, -onlyversions; the status, both streams and every file",
    "steps": "recon-all's first steps (-i, -T2, -FLAIR, -xmask, -motioncor), with -dontrun and run on small "
    "volumes; the status, both streams and every file",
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


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("folder", type=Path)
    p.add_argument("--memory", type=Path, required=True)
    a = p.parse_args()
    sets = {k: json.loads((a.folder / f"{k}.json").read_text()) for k in SETS}
    real = json.loads((a.folder / "segdiff.json").read_text())
    lines = [x.lstrip(".") for x in a.memory.read_text().splitlines()]
    memory = [x for x in lines if x.startswith("mri_seg_diff ")]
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
    text = f"""# Validation: FreeSurfer's `recon-all` (command line, records, first steps), its helpers and `mri_seg_diff` (replica)

Status `experimental`. Generated {day} on Linux x86_64 from commit `{stamp}` with
`validation/probes/fs-recon-all/record.py` (queue items 3.7-01, 3.7-07 to 3.7-13 and the start of 3.7-02).

- **Replica:** `crates-freesurfer/larmorx-freesurfer-recon`, the larmorx-freesurfer program (`larmorx-freesurfer
  [--upstream-defects reproduce|fix] freesurfer recon-all ...`).
- **Reference:** FreeSurfer 8.2.0's official scripts and `mri_seg_diff` (Ubuntu 22.04, `/bin/tcsh` 6.21.00).
- **Not in this record:** the steps after `orig.mgz`: recon-all's port stops before it writes anything when a call asks
  for one, and names it.

## Against the official programs

`reproduce` must give FreeSurfer's result; the default may differ only where it names a defect it corrects. "Not
reproduced": tcsh's trace of its own lines (`-debug`, `-verbose`, `-echo`) and `-umask`.

| Set | What is compared | Cases | `reproduce` identical | not reproduced | different | default identical | different, with a notice | without |
|---|---|---|---|---|---|---|---|---|
{rows}
{variables:,} variables compared in the last three sets. Masked on both sides: dates, process numbers, temporary names, the
system's name, limits and memory, `ls -l`'s lines, the figures of `fs_time`.

Recorded: `tests/recon_official.rs` (the digests of the official runs; the default's on every system).

## `mri_seg_diff` on the recorded heads

recon-all runs it only on a second run after a person's edit, which no recording has: here with recon-all's own relabelling
of the hypointensities in the place of the edit, on the six classic recordings (the difference of two equal segmentations,
of two different ones, and the difference merged back): {good} of {len(real)} calls give FreeSurfer's volumes, voxels and header, in
both modes. Wall times, medians of the six heads, one run each beside other jobs (a first estimate): {times}.

## Memory

{chr(10).join("- " + m for m in memory)}
"""
    OUT.with_suffix(".md").write_text(text)
    print(OUT.with_suffix(".md"))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
