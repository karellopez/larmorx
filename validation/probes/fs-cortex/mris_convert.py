# SPDX-License-Identifier: Apache-2.0
"""``mris_convert`` (queue item 3.5-22) against the port: the commands are :mod:`harness`'s.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all runs it inside ``vertexvol`` (``mris_convert --volume <subject> <hemi> <output>``), fMRIPrep
through sMRIPrep (surfaces and overlays as GIFTI), so no step records its call alone: ``--real`` runs
these calls on every recorded run's own files, both hemispheres (``vertexvol``'s against the volume the
run left); on every third run also the surface in scanner coordinates, in text, its areas, an annotation
as GIFTI, two overlays in one file.

    python -P validation/probes/fs-cortex/mris_convert.py --golden \\
        --compare <larmorx-freesurfer>
"""

from __future__ import annotations

import hashlib
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from harness import Call, Spec, main, steps

PROGRAM = "mris_convert"


def digest(p: Path) -> str:
    """An output's SHA-256 without what differs in every run: the command line's text from its
    version on, a GIFTI file's user and date, a triangle file's first line."""
    b = p.read_bytes()
    b = re.sub(rb"  ProgramVersion.*?CompilerVersion: [\d.]+", b"", b, flags=re.S)
    b = re.sub(rb"(CDATA\[(?:UserName|Date)\]\]></Name>\s*<Value>).*?</Value>", rb"\1", b)
    if b[:3] == b"\xff\xff\xfe":
        b = b[:3] + b[b.index(b"\n\n") :]
        # (the tag that holds the command line has its length before it)
        b = re.sub(rb".{8}(?=ProgramName: )", b"", b, flags=re.S)
    return hashlib.sha256(b).hexdigest()


def calls(record: Path, n: int) -> list[Call]:
    out = []
    before: dict[str, str] = {}
    for step in steps(record, "mris_anatomical_stats"):
        before |= {**step["before"], **step.get("between", {})}
    volumes = {k: v for s in steps(record, "vertexvol") for k, v in s["outputs"].items()}
    env = {"SUBJECTS_DIR": "../.."}
    subject = "subj"
    for hemi in ("lh", "rh"):
        cwd = f"{subject}/scripts"

        def files(*names: str) -> dict[str, str]:
            return {f"{subject}/{x}": before[x] for x in names}

        white, pial, thick = (f"surf/{hemi}.{x}" for x in ("white", "pial", "thickness"))

        def call(form: str, args: list[str], outputs: list[str], needs, hemi=hemi, cwd=cwd,
                 recorded=None):  # fmt: skip
            out.append(Call(f"{hemi} {form}", args, needs, outputs, cwd=cwd, env=env,
                            recorded=recorded or {}))  # fmt: skip

        name = f"{subject}/surf/{hemi}.volume"
        volume = volumes.get(f"surf/{hemi}.volume")
        recorded = {name: volume} if volume else {}
        call("volume", ["--volume", subject, hemi, f"../surf/{hemi}.volume"], [name],
             files(white, pial, f"label/{hemi}.cortex.label"), recorded=recorded)  # fmt: skip
        call("gifti", [f"../{white}", f"{hemi}.o.gii"], [f"{cwd}/{hemi}.o.gii"], files(white))
        call("overlay", ["-c", f"../{thick}", f"../{white}", "o.gii"], [f"{cwd}/o.gii"],
             files(white, thick))  # fmt: skip
        if n % 3:
            continue
        call("scanner", ["--to-scanner", f"../{pial}", f"{hemi}.o.gii"], [f"{cwd}/{hemi}.o.gii"],
             files(pial))  # fmt: skip
        call("text", [f"../{white}", f"{hemi}.o.asc"], [f"{cwd}/{hemi}.o.asc"], files(white))
        call("area", ["--area", f"../{white}", "o.mgh"], [f"{cwd}/o.mgh"], files(white))
        call("annotation", ["--annot", f"../label/{hemi}.aparc.annot", f"../{white}", "o.gii"],
             [f"{cwd}/o.gii"], files(white, f"label/{hemi}.aparc.annot"))  # fmt: skip
        call("merged", ["-c", f"../{thick}", f"../surf/{hemi}.curv", "--mergegifti",
                        f"../{white}", "o.gii"], [f"{cwd}/o.gii"],
             files(white, thick, f"surf/{hemi}.curv"))  # fmt: skip
    return out


LONG = "lh." + "d" * 120

SPEC = Spec(
    program=PROGRAM,
    calls=calls,
    time_calls=lambda record: calls(record, 1),
    time_runs=["ds000005-sub-01-classic", "ds000228-sub-pixar008-v8"],
    extra=[
        ("missing-volume", ["-f", "missing.mgh", "subj/surf/lh.white", "o.mgh"]),
        ("missing-annotation", ["--annot", "missing.annot", "subj/surf/lh.white", "o.gii"]),
        ("missing-label", ["--label", "missing.label", "part", "subj/surf/lh.white", "o.gii"]),
        ("missing-overlay-volume", ["--to-curv", "missing.mgh", "subj/surf/lh.white", "lh.o"]),
        ("missing-geometry", ["--vol-geom", "missing.mgh", "subj/surf/lh.white", "o"]),
        ("split-without-a-surface", ["--splitgifti", "--giftioutdir", "split", "map.gii", "o"]),
        ("long-patch", ["-p", LONG, "o"]),
        ("one-line-to-paint", ["one.txt", "o.w"]),
        ("angle-without-geometry", ["--angle", "plain", "o.mgh"]),
    ],
    digest=digest,
)  # fmt: skip

if __name__ == "__main__":
    raise SystemExit(main(SPEC))
