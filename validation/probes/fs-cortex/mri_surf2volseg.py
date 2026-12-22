# SPDX-License-Identifier: Apache-2.0
"""``mri_surf2volseg`` (queue item 3.5-02) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded calls (``aseg.mgz`` from the ribbon, ``aparc+aseg.mgz`` and the two other atlases' from
the annotations, ``wmparc.mgz``) with one thread (FreeSurfer prints its columns in the order its
threads take them): the ribbon's and the white matter's on every recorded run, the atlases' (one to
four minutes each for FreeSurfer) on two runs; the replays compare every recorded step. On every
third run also one hemisphere alone, the white matter farther from the cortex and in a table of 4
mm buckets, the hypointensities as white matter with the ribbon.

    python -P validation/probes/fs-cortex/mri_surf2volseg.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps
from mri_relabel_hypointensities import contents, voxels

PROGRAM = "mri_surf2volseg"
#: The runs whose atlases' calls are run (the replays cover the others).
ATLASES = ("ds005454-sub-16-classic", "ds004173-sub-603309-v8")


def relative(words: list[str], subject_dir: str) -> list[str]:
    """The arguments with the subject's folder as ``..``, one thread."""
    out = [w.replace(subject_dir + "/", "../") for w in words]
    out[out.index("--threads") + 1] = "1"
    return out


def calls(record: Path, n: int, atlases: bool | None = None) -> list[Call]:
    out = []
    if atlases is None:
        atlases = record.parent.name in ATLASES
    for step in steps(record, PROGRAM):
        subject_dir = str(Path(step["cwd"]).parent)
        words = relative(step["argv"][1:], subject_dir)
        before = {**step["before"], **step.get("between", {})}
        output = words[words.index("--o") + 1]
        files = {"mri/" + words[words.index("--i") + 1]: ""}
        files |= {w.removeprefix("../"): "" for w in words if w.startswith("../")}
        files = {x: before[x] for x in files}
        recorded = dict(step["outputs"])
        form = output.removesuffix(".mgz").replace("+", "-").replace(".", "-")
        env = {"SUBJECTS_DIR": ".."}
        if atlases or output in ("aseg.mgz", "wmparc.mgz"):
            out.append(Call(form, words, files, sorted(recorded), cwd="mri", recorded=recorded,
                            env=env))  # fmt: skip
        if n % 3:
            continue
        more = {
            "aseg.mgz": [("ribbon-hypo-as-wm", ["--hypo-as-wm"]), ("ribbon-rh", ["--rh"])],
            "wmparc.mgz": [("wm-far", ["--wmparc-dmax", "12", "--hashres", "4"]),
                           ("wm-lh", ["--lh", "--label-wm-unknown", "11", "12"])],
        }  # fmt: skip
        for form, options in more.get(output, []):
            out.append(Call(form, [*words, *options], files, sorted(recorded), cwd="mri", env=env))
    return out


SURFACES = [w for h in ("lh", "rh") for w in (f"--{h}-white", f"{h}.white", f"--{h}-pial", f"{h}.pial",
                                              f"--{h}-cortex-mask", f"{h}.cortex.label")]  # fmt: skip

SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 1, True),
    time_runs=["ds005454-sub-16-classic"],
    extra=[
        ("missing-segmentation", ["--o", "o.mgh", "--ctab", "t.txt", "--i", "missing.mgh",
                                  "--fix-presurf-with-ribbon", "ribbon.mgh", *SURFACES]),
        ("missing-segmentation-with-src", ["--o", "o.mgh", "--ctab", "t.txt", "--i", "missing.mgh",
                                           "--src", "float.mgh", "--fix-presurf-with-ribbon",
                                           "ribbon.mgh", *SURFACES]),
        ("missing-ribbon", ["--o", "o.mgh", "--ctab", "t.txt", "--i", "aseg.mgh",
                            "--fix-presurf-with-ribbon", "missing.mgh", *SURFACES]),
        ("missing-src", ["--src", "missing.mgh"]),
        ("hashres-0", ["--o", "o.mgh", "--ctab", "t.txt", "--i", "aseg.mgh", "--hashres", "0",
                       "--fix-presurf-with-ribbon", "ribbon.mgh", *SURFACES]),
        ("hashres-negative", ["--o", "o.mgh", "--ctab", "t.txt", "--i", "aseg.mgh", "--hashres",
                              "-4", "--fix-presurf-with-ribbon", "ribbon.mgh", *SURFACES]),
    ],
    digest=lambda p: hashlib.sha256(contents(p)).hexdigest(),
    values=voxels,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
