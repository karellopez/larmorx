# SPDX-License-Identifier: Apache-2.0
"""recon-all's ``mri_ca_label`` call of a longitudinal time point, replayed with the replica.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The call reads the labels' brightness of ANOTHER subject, the template of both sessions (``-ri``), which the replay tool
does not bring (it rebuilds the step's own subject). Here the step's folder is rebuilt, that one file is taken from the
template's recorded run, and the labels and their brightness are compared with the recorded ones, their provenance aside.
The report has the replay tool's form, for ``record.py --replay``.

    scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-calabel/longitudinal.py <larmorx-freesurfer> \\
        --mode reproduce|fix --threads 4 --work <short folder> --json <report>
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
from pathlib import Path

from larmorx_validation.freesurfer import replay
from larmorx_validation.freesurfer.files import same_result
from larmorx_validation.freesurfer.recording import Recording
from larmorx_validation.oracle_cache.store import workspace

RUN, TEMPLATE = "ds000114-sub-01-classic-long", "ds000114-sub-01-classic-base"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("port", type=Path)
    ap.add_argument("--mode", choices=("reproduce", "fix"), required=True)
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("--json", type=Path, required=True)
    a = ap.parse_args()
    runs = workspace() / "oracles" / "freesurfer-8.2.0" / "runs"
    rec = Recording(runs / RUN)
    step = rec.select("mri_ca_label")
    shutil.rmtree(a.work, ignore_errors=True)
    rb = replay.rebuild(rec, step, a.work, threads=a.threads)
    wanted = Path(rb.argv[rb.argv.index("-ri") + 1])
    subject = wanted.parents[1].name
    if (
        other := wanted.parents[1]
    ).is_symlink():  # (the run's own link to the template: nothing is written through it)
        other.unlink()
    wanted.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(runs / TEMPLATE / "subjects" / subject / "mri" / wanted.name, wanted)
    outputs = {k: v for k, v in step.after().items() if step.before.get(k) != v and v}
    for name in outputs:
        (rb.subject_dir / name).unlink(missing_ok=True)
    done = subprocess.run([str(a.port.resolve()), "--n-threads", str(a.threads), "--upstream-defects", a.mode, "freesurfer", *rb.argv],
                          cwd=rb.cwd, env=rb.env, capture_output=True, text=True, check=False)  # fmt: skip
    files = {}
    for name, sha in outputs.items():
        mine = rb.subject_dir / name
        files[name] = mine.is_file() and same_result(mine, rec.blob(sha))[0]
    good = done.returncode == step.exit and bool(files) and all(files.values())
    shutil.rmtree(a.work)
    row = {"run": RUN, "step": step.label, "threads": a.threads, "verdict": "reproduced" if good else "differs",
           "exit": {"recorded": step.exit, "replayed": done.returncode}, "files": files}  # fmt: skip
    a.json.write_text(json.dumps([row], indent=1) + "\n", encoding="utf-8")
    print(f"{RUN} {step.label} ({a.mode}): {row['verdict'].upper()}; {files}")
    return 0 if good else 1


if __name__ == "__main__":
    raise SystemExit(main())
