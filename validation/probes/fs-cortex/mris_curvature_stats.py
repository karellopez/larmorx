# SPDX-License-Identifier: Apache-2.0
"""``mris_curvature_stats`` (queue item 3.5-18) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded call (``mris_curvature_stats -m --writeCurvatureFiles -G -o ../stats/<h>.curv.stats
-F smoothwm <subject> <h> curv sulc`` in the subject's ``surf`` folder) on every recorded run, both
hemispheres; on every third run also the maps by the second fundamental form in histograms, the
cortex's label with its shares, and the filters.

    python -P validation/probes/fs-cortex/mris_curvature_stats.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps, values

PROGRAM = "mris_curvature_stats"


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        subject, hemi = words[-4], words[-3]
        needed = [f"surf/{hemi}.{x}" for x in ("smoothwm", "curv", "sulc")]
        files = {f"{subject}/{x}": step["before"][x] for x in needed}
        files[f"{subject}/stats/.keep"] = Path(__file__)
        label = f"label/{hemi}.cortex.label"
        env = {"SUBJECTS_DIR": "../.."}
        cwd = f"{subject}/surf"
        recorded = {f"{subject}/{o}": s for o, s in step["outputs"].items()}
        if len(recorded) > 9:
            raise SystemExit(f"{record}: outputs not known: {sorted(recorded)}")
        out.append(Call(f"{hemi} recorded", words, files, sorted(recorded), cwd=cwd,
                        recorded=recorded, env=env))  # fmt: skip
        if n % 3 == 0:
            with_label = {**files, f"{subject}/{label}": step["before"][label]}
            hist = [f"{subject}/surf/h.{hemi}.smoothwm.{k}.hist" for k in
                    ("K", "H", "K1", "K2", "S", "C", "BE", "FI", "SI")]  # fmt: skip
            logs = [f"{subject}/surf/h"]
            out += [
                Call(f"{hemi} continuous", ["-G", "--continuous", "--shapeIndex", "-h", "50", "-o",
                                            "h", subject, hemi, "curv"], files, hist + logs,
                     cwd=cwd, env=env),
                Call(f"{hemi} label", ["-l", f"../label/{hemi}.cortex.label", "-m",
                                       "--regionalPercentages", "-G", subject, hemi, "curv"],
                     with_label, [], cwd=cwd, env=env),
                Call(f"{hemi} filters", ["--lowPassFilter", "0.2", "--highPassFilterGaussian",
                                         "0.001", "-G", "-p", "9", subject, hemi],
                     files, [], cwd=cwd, env=env),
            ]  # fmt: skip
    return out


def time_calls(record: Path) -> list[Call]:
    return [c for c in calls(record, 1) if c.form.endswith("recorded")]


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=time_calls,
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8",
               "ds004173-sub-603309-classic", "ds005454-sub-16-v8"],
    extra=[
        ("log-not-opened", ["-o", "nodir/log", "subj", "lh", "curv"]),
        ("long-surface-name", ["-F", "s" * 65536, "subj", "lh", "curv"]),
        ("long-subject", ["s" * 16400, "lh", "curv"]),
        ("subject-of-a-buffer", ["s" * 16366, "lh", "curv"]),
        ("a-thousand-files", ["subj", "lh", *["curv"] * 1002]),
        ("label-not-written", ["--filterLabel", "nodir/hits.label", "subj", "lh", "curv"]),
        ("vertex-before-the-first", ["-z", "-1", "subj", "lh", "curv"]),
        ("vertex-after-the-last", ["-z", "482", "subj", "lh", "curv"]),
    ],
    values=values,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
