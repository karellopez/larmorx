# SPDX-License-Identifier: Apache-2.0
"""Transforms put together: FreeSurfer 8.2.0's mri_concatenate_lta, mri_matrix_multiply, avi2talxfm and talairach_afd beside their
clean rooms, on the transforms of recorded heads. Their answers are a few numbers each, so the page is tables."""

from __future__ import annotations

import re
from pathlib import Path

from larmorx_validation.evidence import common, core
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence.freesurfer_clean_room import CALLED, ONE, Call, Program

TOOL = "freesurfer-transforms"
CONCAT, MULTIPLY, AVI, AFD = (
    "mri_concatenate_lta",
    "mri_matrix_multiply",
    "avi2talxfm",
    "talairach_afd",
)
PROGRAMS = [
    Program(p, "freesurfer-small-transforms", prefix=p) for p in (CONCAT, MULTIPLY, AVI, AFD)
]
BASE = "ds000114-sub-01-classic-base"
FOLDER = "sub-01_base/mri/transforms"
RUNS = ("ds000005-sub-01-classic", "ds000114-sub-01-classic-tp1", "ds000114-sub-01-classic-tp2", BASE, "ds000228-sub-pixar008-classic", "ds000256-sub-CTS203-classic-t2pial",
        "ds002422-sub-02-classic", "ds004173-sub-603309-classic", "ds005003-sub-RS001-classic", "ds005454-sub-16-classic")  # fmt: skip
SESSIONS = {
    "-tp1": ", first session",
    "-tp2": ", second session",
    "-base": ", the template of both",
}


def matrix(path: Path) -> list[str]:
    """The numbers of a transform's file as they stand in it, a row each: an .xfm's three, any other's four."""
    text = path.read_text(encoding="utf-8")
    parts = re.split(r"^\d+ 4 4\s*$|^Linear_Transform = ?$", text, flags=re.M)
    after = parts[-1] if len(parts) > 1 else text
    return [" ".join(x.rstrip(" ;").split()) for x in after.splitlines() if x.strip()][
        : 4 if "4 4" in text else 3
    ]


def told(path: Path) -> list[str]:
    """A transform's file without the lines that name who wrote it, when and where from."""
    return [
        x
        for x in path.read_text(encoding="utf-8").splitlines()
        if not x.startswith(("# created by", "# transform file", "filename"))
    ]


def rows(entry, sides: list, out: str) -> list[dict]:
    """A transform's rows: FreeSurfer's numbers, and whether every run of the clean room wrote the same file."""
    same = all(told(entry.dir / s.label / out) == told(entry.dir / "fs" / out) for s in sides)
    return [{"head": f"row {k + 1}", "cells": [{"text": f"`{line}`"}, {"text": "the same" if same else "other numbers"}], "verdict": "bit-identical" if same else "open"} for k, line in enumerate(matrix(entry.dir / "fs" / out))]  # fmt: skip


def transform_table(
    tid: str, title: str, parts: list[tuple[str, object, list, str]], note: str
) -> dict:
    out = []
    for name, entry, sides, file in parts:
        for k, r in enumerate(rows(entry, sides, file)):
            out.append({**r, "head": name if k == 0 else "", "sub": r["head"]})
    return common.table(tid, title, ["Transform", "FreeSurfer's numbers, as its file holds them", "clean room, both modes, 1 and 4 threads"], out, note)  # fmt: skip


def concatenated(ctx: core.Context) -> tuple[dict, list]:
    one = "sub-01_base_to_sub-01_ses-test.lta"
    recorded = clean.step(ctx, TOOL, "inverse-test", BASE, f"{CONCAT}:1", ONE, {"test_to_base.lta": "mri/transforms/sub-01_ses-test_to_sub-01_base.lta"}, {"inverse.lta": f"mri/transforms/{one}"})  # fmt: skip
    files = {"test_to_base.lta": clean.recorded_file(BASE, f"{FOLDER}/sub-01_ses-test_to_sub-01_base.lta"), "base_to_retest.lta": clean.recorded_file(BASE, f"{FOLDER}/sub-01_base_to_sub-01_ses-retest.lta")}  # fmt: skip
    both = clean.calls(ctx, TOOL, "test-to-retest", f"{CONCAT} on two transforms of {BASE}: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((CONCAT, "test_to_base.lta", "base_to_retest.lta", "test_to_retest.lta"), files, {"both.lta": "test_to_retest.lta"}))  # fmt: skip
    return transform_table("concatenated", f"Transforms turned round and put together, clean room against the original: FreeSurfer `{CONCAT}` 8.2.0",
                           [("recon-all's call: the first session's way to the template, turned round (`-invert1`)", recorded, ONE, "inverse.lta"), ("from the first session straight to the second: through the template", both, CALLED, "both.lta")],
                           "ds000114, one person's two sessions and the template between them (recon-all's longitudinal way). Compared: every line of the files but the ones that name who wrote them, when and from which file."), [recorded, both]  # fmt: skip


def multiplied(ctx: core.Context) -> tuple[dict, list]:
    ways = {
        f"{k}.lta": clean.recorded_file(BASE, f"{FOLDER}/sub-01_ses-{s}_to_sub-01_base.lta")
        for k, s in (("one", "test"), ("two", "retest"))
    }

    def plain(where: Path) -> None:
        """The two transforms as FSL keeps one: four rows of numbers."""
        for k in ("one", "two"):
            (where / f"{k}.mat").write_text(
                "\n".join(matrix(where / f"{k}.lta")) + "\n", encoding="utf-8"
            )

    product = clean.calls(ctx, TOOL, "product", f"{MULTIPLY} on the ways of ds000114's two sessions to their template: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((MULTIPLY, "-fsl", "-im", "one.mat", "-iim", "two.mat", "-om", "product.mat"), ways, {"product.mat": "product.mat"}, prepare=plain))  # fmt: skip
    talairach = {f"{h}.xfm": clean.recorded_file(run, "mri/transforms/talairach.xfm") for h, run in (("one", RUNS[1]), ("two", RUNS[2]))}  # fmt: skip
    lost = clean.calls(ctx, TOOL, "lost-row", f"{MULTIPLY} on two .xfm files: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((MULTIPLY, "-im", "one.xfm", "-im", "two.xfm", "-om", "product.xfm"), talairach, {"product.xfm": "product.xfm"}))  # fmt: skip
    base = {"vox2vox.txt": clean.recorded_file("ds000005-sub-01-classic", "mri/transforms/talsrcimg_to_711-2C_as_mni_average_305_t4_vox2vox.txt"), "orig_nu.mgz": clean.recorded_file("ds000005-sub-01-classic", "mri/orig_nu.mgz")}  # fmt: skip
    average = clean.installation() / "average"
    name = "711-2C_as_mni_average_305.4dfp"
    target = {
        f"{name}.{x}": average / f"{name}.{x}"
        for x in ("img", "ifh", "hdr", "img.rec")
        if (average / f"{name}.{x}").is_file()
    }
    avi = clean.calls(ctx, TOOL, "avi2talxfm", f"{AVI} on ds000005's head: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((AVI, "orig_nu.mgz", f"{name}.img", "vox2vox.txt", "talairach.xfm"), {**base, **target}, {"talairach.xfm": "talairach.xfm"}))  # fmt: skip
    table = transform_table("products", f"Matrices multiplied and rewritten, clean room against the original: FreeSurfer `{MULTIPLY}` and `{AVI}` 8.2.0",
                            [(f"`{MULTIPLY} -fsl -im one.mat -iim two.mat -om product.mat`: from one session to the other, near the identity", product, CALLED, "product.mat"), (f"`{AVI} orig_nu.mgz <average head> vox2vox.txt talairach.xfm`: a transform between voxels made one in millimetres", avi, CALLED, "talairach.xfm")],
                            "The first from ds000114's two sessions and their template, the second from ds000005, with the file that recon-all's registration to the average head left. The third is where the clean room corrects FreeSurfer.")  # fmt: skip
    if told(lost.dir / "clean" / "product.xfm") != told(lost.dir / "fs" / "product.xfm"):
        raise ValueError("the product of two .xfm files")
    for k, (a, b) in enumerate(
        zip(
            matrix(lost.dir / "fs" / "product.xfm"),
            matrix(lost.dir / "clean-fix" / "product.xfm"),
            strict=True,
        )
    ):
        table["rows"].append({"head": f"`{MULTIPLY} -im one.xfm -im two.xfm -om product.xfm`: the same with files of three rows (FS-1675)" if k == 0 else "", "sub": f"row {k + 1}", "cells": [{"text": f"`{a}`"}, {"text": f"`reproduce`: the same; `fix`: `{b}`" if a != b else "the same"}], "verdict": "d13" if a != b else "bit-identical"})  # fmt: skip
    return table, [product, lost, avi]


def checked(ctx: core.Context) -> tuple[dict, list]:
    """talairach_afd's answer on every recorded head, and on one whose transform is wrong."""

    def turned(where: Path) -> None:
        """A transform that nobody's head needs: the head upside down."""
        path = where / "talairach.xfm"
        lines = path.read_text(encoding="utf-8").splitlines(keepends=True)
        at = next(i for i, x in enumerate(lines) if x.startswith("Linear_Transform")) + 1
        for k in (at + 1, at + 2):
            lines[k] = (
                " ".join(f"{-float(v.rstrip(';')):.6f}" for v in lines[k].split())
                + (";" if ";" in lines[k] else "")
                + "\n"
            )
        path.write_text("".join(lines), encoding="utf-8")

    out, entries = [], []
    for run in (*RUNS, "upside-down"):
        source = RUNS[0] if run == "upside-down" else run
        e = clean.calls(ctx, TOOL, f"afd-{run}", f"{AFD} on {source}'s transform: FreeSurfer 8.2.0's program and LARMORX's clean room", Call((AFD, "-T", "0.005", "-xfm", "talairach.xfm"), {"talairach.xfm": clean.recorded_file(source, "mri/transforms/talairach.xfm")}, {}, status=(0, 1), prepare=turned if run == "upside-down" else None))  # fmt: skip
        entries.append(e)
        runs = {r["label"]: r for r in e.info()["runs"]}
        answer = [x for x in clean.said(e, "fs").splitlines() if x.strip()]
        same = all(
            clean.said(e, s.label) == clean.said(e, "fs")
            and runs[s.label]["exit"] == runs["fs"]["exit"]
            for s in CALLED
        )
        head = page.head_of(source)
        sub = (
            "its transform turned upside down for this page"
            if run == "upside-down"
            else page.HEADS.get(head, "")
            + next((t for end, t in SESSIONS.items() if run.endswith(end)), "")
        )
        out.append({"head": head, "sub": sub, "cells": [{"text": f"`{' '.join(answer)}`"}, {"text": f"{runs['fs']['exit']}"}, {"text": "the same line and status" if same else "another answer"}], "verdict": "bit-identical" if same else "open"})  # fmt: skip
    return common.table("checked", f"Is the way to Talairach space a likely one? Clean room against the original: FreeSurfer `{AFD}` 8.2.0", ["Head", "FreeSurfer says", "Exit status", "clean room, both modes, 1 and 4 threads"], out,
                        "recon-all's own call, `talairach_afd -T 0.005 -xfm transforms/talairach.xfm`, on the transform of each recorded head."), entries  # fmt: skip


def export(ctx: core.Context) -> dict:
    parts = [concatenated(ctx), multiplied(ctx), checked(ctx)]
    return clean.document(ctx, TOOL, "Transforms put together", PROGRAMS, examples=[], entries=[e for _, es in parts for e in es], tables=[t for t, _ in parts])  # fmt: skip
