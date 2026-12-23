# SPDX-License-Identifier: Apache-2.0
"""``mri_cor2label`` (queue item 3.5-05) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all runs it inside ``label-cortex`` (``mri_cor2label --i <mask> --l <label> --surf-path
<white surface> --id 1 --thresh 0.5``), so no step records its call alone: ``--real`` runs it on
every recorded run's own files, both hemispheres: that call on the cortex's thickness, a structure
of ``aseg.mgz`` (the whole volume), the thickness kept as the label's values with a binary overlay;
on every third run also a label grown, eroded and without its holes, and a ring.

    python -P validation/probes/fs-cortex/mri_cor2label.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps

PROGRAM = "mri_cor2label"


def calls(record: Path, n: int) -> list[Call]:
    out = []
    # the files as the statistics' steps found them
    before: dict[str, str] = {}
    for step in steps(record, "mris_anatomical_stats"):
        before |= {**step["before"], **step.get("between", {})}
    env = {"SUBJECTS_DIR": "../.."}
    subject = "subj"
    for hemi in ("lh", "rh"):
        surf = {f"{subject}/surf/{hemi}.{x}": before[f"surf/{hemi}.{x}"]
                for x in ("white", "thickness")}  # fmt: skip
        head = ["--i", f"../surf/{hemi}.thickness", "--l", "./o.label"]
        white = ["--surf-path", f"../surf/{hemi}.white"]
        cwd = f"{subject}/scripts"
        label = f"{cwd}/o.label"

        def call(form: str, args: list[str], outputs: list[str], files=surf, hemi=hemi, cwd=cwd):
            out.append(Call(f"{hemi} {form}", args, files, outputs, cwd=cwd, env=env))

        call("threshold", [*head, *white, "--id", "1", "--thresh", "0.5"], [label])
        call("values", [*head, "--surf", subject, hemi, "--stat", "--m", "m.mgh", "2"],
             [label, f"{cwd}/m.mgh"])  # fmt: skip
        if n % 3 == 0:
            clean = ["--remove-holes-islands", "--dilate", "2", "--erode", "3"]
            call("shaped", [*head, *white, "--thresh", "2.5", *clean], [label])
            call("ring", [*head, *white, "--thresh", "3", "--ring", "3"], [label])
    aseg = {f"{subject}/mri/aseg.mgz": before["mri/aseg.presurf.mgz"]}
    out.append(Call("structure", ["--i", "../mri/aseg.mgz", "--id", "17", "--l", "./o.label",
                                  "--v", "o.txt"], aseg,
                    [f"{subject}/scripts/o.label", f"{subject}/scripts/o.txt"],
                    cwd=f"{subject}/scripts", env=env))  # fmt: skip
    return out


LONG = "/".join(["d" * 200] * 10)

SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 0),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("missing-input", ["--i", "missing.mgh", "--id", "1", "--l", "./o.label"]),
        ("missing-map", ["--i", "prob.mgh", "--l", "./o.label", "--opt", "40", "0.1",
                         "missing.mgh"]),
        ("long-surface-path", ["--i", "patch.mgh", "--l", "./o.label", "--surf-path", LONG,
                               "--id", "1"]),
        ("long-surface-name", ["--i", "patch.mgh", "--l", "./o.label", "--surf", "subj", "lh",
                               LONG, "--id", "1"]),
    ],
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
