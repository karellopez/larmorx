# SPDX-License-Identifier: Apache-2.0
"""``mris_anatomical_stats`` (queue item 3.5-20) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded calls (``mris_anatomical_stats -no-th3 -mgz [-cortex ../label/<h>.cortex.label] -f
../stats/<h>.<atlas>.stats -b -a ../label/<h>.<atlas>.annot -c ../label/<table>.ctab <subject> <h>
<surface>``) on every recorded run, both hemispheres; on every third run also the vertices' own
volumes (``-th3``) of the whole surface, the cortex's label with a smoothed thickness and the log,
and the brain volume statistics counted again (no ``stats/brainvol.stats``).

    python -P validation/probes/fs-cortex/mris_anatomical_stats.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import posixpath
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps, text_digest, values

PROGRAM = "mris_anatomical_stats"
#: What a call reads whatever its arguments.
SURFACES = ("white", "pial", "thickness")


def calls(record: Path, n: int) -> list[Call]:
    out = []
    seen = set()
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        subject, hemi, surf = words[-3:]
        cwd = f"{subject}/{Path(step['cwd']).name}"
        before = {**step["before"], **step.get("between", {})}
        needed = [f"surf/{hemi}.{x}" for x in SURFACES]
        needed += ["mri/transforms/talairach.xfm", "stats/brainvol.stats"]
        for option in ("-cortex", "-a"):
            if option in words:
                name = words[words.index(option) + 1]
                needed.append(posixpath.normpath(posixpath.join(Path(step["cwd"]).name, name)))
        files = {f"{subject}/{x}": before[x] for x in needed}
        for keep in ("stats", "label", "scripts"):
            files[f"{subject}/{keep}/.keep"] = Path(__file__)
        env = {"SUBJECTS_DIR": "../.."}
        table = words[words.index("-f") + 1]
        ctab = words[words.index("-c") + 1]
        outs = [f"{subject}/{posixpath.normpath(posixpath.join(Path(step['cwd']).name, x))}"
                for x in (table, ctab)]  # fmt: skip
        recorded = {f"{subject}/{o}": s for o, s in step["outputs"].items()}
        atlas = Path(table).name.removeprefix(f"{hemi}.").removesuffix(".stats")
        out.append(Call(f"{hemi} {atlas.replace('.', '-')}", words, files, outs, cwd=cwd,
                        recorded=recorded, env=env))  # fmt: skip
        if n % 3 == 0 and hemi not in seen:
            seen.add(hemi)
            label = f"label/{hemi}.cortex.label"
            more = {**files, f"{subject}/{label}": before[label]}
            counted = {k: v for k, v in more.items() if not k.endswith("brainvol.stats")}
            for x in [f"surf/{h}.{s}" for h in ("lh", "rh") for s in ("white", "pial")]:
                counted[f"{subject}/{x}"] = before[x]
            for x in ("aseg.presurf.mgz", "ribbon.mgz", "brainmask.mgz"):
                counted[f"{subject}/mri/{x}"] = before[f"mri/{x}"]
            t = f"{subject}/stats/t"
            out += [
                Call(f"{hemi} th3", ["-f", "../stats/t", subject, hemi], more, [t], cwd=cwd,
                     env=env),
                Call(f"{hemi} label", ["-l", f"{hemi}.cortex.label", "-nsmooth", "5", "-log",
                                       "../stats/l", "-noglobal", "-f", "../stats/t", subject,
                                       hemi, surf], more, [t, f"{subject}/stats/l"], cwd=cwd,
                     env=env),
                Call(f"{hemi} counted", ["-no-th3", "-f", "../stats/t", subject, hemi], counted,
                     [t, f"{subject}/stats/brainvol.stats"], cwd=cwd, env=env),
            ]  # fmt: skip
    return out


def time_calls(record: Path) -> list[Call]:
    """The first atlas's calls (the white and pial surfaces) and the vertices' own volumes."""
    return [c for c in calls(record, 0) if c.form.endswith((" aparc", " aparc-pial", " th3"))]


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=time_calls,
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("long-subjects-folder", ["-sdir", "d" * 1024, "subj", "lh"]),
        ("folder-just-short", ["-sdir", "d" * 1015, "subj", "lh"]),
        ("long-subject", ["s" * 1010, "lh"]),
        ("table-in-missing-folder", ["-no-th3", "-f", "nodir/t", "subj", "lh"]),
        ("surfaces-of-different-sizes", ["odd", "lh"]),
    ],
    refused=lambda a: a[:1] == "-" and a[1:2].upper() == "V",
    digest=text_digest,
    values=values,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
