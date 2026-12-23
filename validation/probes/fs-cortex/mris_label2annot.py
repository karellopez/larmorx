# SPDX-License-Identifier: Apache-2.0
"""``mris_label2annot`` (queue item 3.5-21) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The recorded calls (``mris_label2annot --s <subject> --hemi <h> --ctab <table> --l <label> ... --a
<atlas> --maxstatwinner --noverbose``: the exvivo areas, their thresholded labels, the visual areas)
on every recorded run, both hemispheres; on every third run also the exvivo labels with the report,
the later label over the earlier and the count of labels (``--nhits``), with the unknown value and
one area grown into the unknown vertices, and found through the table (``--ldir .``).

    python -P validation/probes/fs-cortex/mris_label2annot.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps

PROGRAM = "mris_label2annot"
#: A name longer than the program's buffer of 1,000 bytes.
LONG = "/".join(["d" * 200] * 5)


def calls(record: Path, n: int) -> list[Call]:
    out = []
    for step in steps(record, PROGRAM):
        words = step["argv"][1:]
        subject = words[words.index("--s") + 1]
        hemi = words[words.index("--hemi") + 1]
        table = words[words.index("--ctab") + 1]
        atlas = words[words.index("--a") + 1]
        before = {**step["before"], **step.get("between", {})}
        labels = [w for k, w in enumerate(words) if k and words[k - 1] == "--l"]
        files = {f"{subject}/label/{x}": before[f"label/{x}"] for x in labels}
        files[f"{subject}/surf/{hemi}.orig"] = before[f"surf/{hemi}.orig"]
        recorded = {f"{subject}/{o}": s for o, s in step["outputs"].items()}
        cwd = f"{subject}/label"
        env = {"SUBJECTS_DIR": "../..", "FREESURFER_SEED": "7"}
        out.append(Call(f"{hemi} {atlas.replace('.', '-')}", words, files, sorted(recorded),
                        cwd=cwd, recorded=recorded, env=env))  # fmt: skip
        if n % 3 == 0 and atlas == "BA_exvivo":
            head = ["--s", subject, "--hemi", hemi, "--ctab", table, "--a", "x"]
            each = [w for x in labels for w in ("--l", x)]
            annot = f"{subject}/label/{hemi}.x.annot"
            grow = ["--maxstatwinner", "--do-unknown-stat", "--no-unknown", "--dilate-into-unknown",
                    "BA6_exvivo"]  # fmt: skip
            out += [
                Call(f"{hemi} report", [*head, *each, "--nhits", "hits.mgz"], files,
                     [annot, f"{cwd}/hits.mgz"], cwd=cwd, env=env),
                Call(f"{hemi} grown", [*head, *each, *grow], files, [annot], cwd=cwd, env=env),
                Call(f"{hemi} table", [*head, "--ldir", ".", "--noverbose"], files, [annot],
                     cwd=cwd, env=env),
            ]  # fmt: skip
    return out


def time_calls(record: Path) -> list[Call]:
    """The recorded calls of one run."""
    return calls(record, 1)


SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=time_calls,
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("every-entry-has-a-label", ["--s", "subj", "--h", "lh", "--ctab", "three.txt", "--a", "x",
                                     "--ldir", "full"]),
        ("labels-1001", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x",
                         *["--l", "lh.a.label"] * 1001, "--noverbose"]),
        ("labels-1002", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x",
                         *["--l", "lh.a.label"] * 1002, "--noverbose"]),
        ("labels-1005", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x",
                         *["--l", "lh.a.label"] * 1005, "--noverbose"]),
        ("labels-1002-then-hemi", ["--ctab", "t.txt", "--a", "x", *["--l", "lh.a.label"] * 1002,
                                   "--s", "subj", "--h", "lh", "--noverbose"]),
        ("report-of-240-labels", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x",
                                  *["--l", "lh.a.label"] * 240]),
        ("long-hemisphere", ["--s", "subj", "--h", "abcdefghijklmno", "--ctab", "t.txt", "--a", "x",
                             "--l", "lh.a.label"]),
        ("long-subject", ["--s", LONG, "--h", "lh", "--ctab", "t.txt", "--a", "x", "--l",
                          "lh.a.label"]),
        ("long-surface", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x", "--surf",
                          LONG, "--l", "lh.a.label"]),
        ("long-folder-of-labels", ["--s", "subj", "--h", "lh", "--ctab", "z.txt", "--a", "x",
                                   "--ldir", LONG]),
        ("a-vertex-past-the-last", ["--s", "subj", "--h", "lh", "--ctab", "t.txt", "--a", "x",
                                    "--l", "lh.end.label"]),
    ],
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
