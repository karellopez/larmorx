# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of ``crates/larmorx-fs-measures`` under random testing, by the programs' open black-box probes
(:mod:`larmorx_validation.difftest.probes`): the ``larmorx`` program of this checkout's release build
(``cargo build --release -p larmorx-cli``), or ``LARMORX_BIN``.
"""

from __future__ import annotations

import importlib
import os
from collections import Counter
from collections.abc import Callable
from types import ModuleType

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool
from larmorx_validation.difftest.probes import REPO, probe_tool
from larmorx_validation.difftest.tools.freesurfer_place import case


def clean_room(program: str) -> Callable[[str], list[str]]:
    """The command of the clean room of ``program`` in a mode, two threads."""
    binary = os.environ.get("LARMORX_BIN") or str(REPO / "target/release/larmorx")

    def command(mode: str) -> list[str]:
        return [binary, "--n-threads", "2", "--implementation", "clean-room", "--upstream-defects", mode, "freesurfer", program]  # fmt: skip

    return command


MRIS_VOLMASK = probe_tool(
    "mris_volmask",
    "freesurfer-mris-volmask-probe",
    name="freesurfer-mris-volmask-clean-room",
    implementation="clean-room",
    command=clean_room("mris_volmask"),
    timeout=300,
)


def by_lines(program: str, module: str) -> Tool:
    """A clean room by the lines that its parity suite draws, one seed a case (its inputs and its words come from that seed): the
    installed package against FreeSurfer's program, in both modes. (A suite of several small programs has them in ``PROGRAMS``.)"""

    def suite() -> ModuleType:
        return importlib.import_module(f"larmorx_validation.parity.{module}")

    def draw(d: gen.Draw) -> dict:
        return {"groups": [], "inputs": {}, "options": [], "extra": {"seed": d.seed()}}

    def run(case, checks) -> None:
        import numpy as np

        from larmorx_validation.parity.freesurfer_lines import compare_lines, folder
        from larmorx_validation.parity.harness import EXPECTED, Outcome

        of = getattr(suite(), "PROGRAMS", {}).get(program) or suite().LINES_OF
        if why := suite().available():
            raise Outcome("skipped", why)
        ways: Counter[str] = Counter()
        with folder(of.fill) as at:
            line = of.draw(np.random.default_rng(case.payload["recipe"]["extra"]["seed"]), at.where)
            at.freeze()
            wrong = compare_lines(of.program, [line], at, ways, **of.more)
        checks("the answer", not wrong, detail="; ".join(wrong)[:2000])
        corrected = [k for k in ways if k and k != "the same"]
        if not wrong and corrected:
            raise Outcome(EXPECTED, corrected[0])

    return Tool(
        name=f"freesurfer-{program.replace('_', '-')}-clean-room",
        title=f"{program} (clean room)",
        suite=module.replace("_", "-"),
        implementations=("clean-room",),
        draw=draw,
        case=case,
        run=lambda impl: run,
        exact=lambda impl: True,
        exact_checks=("the answer",),
        group_differences="implementation",
        timeout=300,
        weight=0.3,
        unavailable=lambda: suite().available(),
        family="freesurfer",
        notes="needs FreeSurfer 8.2.0's package",
    )


MRI_LABEL2LABEL = by_lines("mri_label2label", "freesurfer_label2label")
MRI_SURF2VOLSEG = by_lines("mri_surf2volseg", "freesurfer_surf2volseg")
MRIS_LABEL2ANNOT = by_lines("mris_label2annot", "freesurfer_label2annot")
MRIS_CONVERT = by_lines("mris_convert", "freesurfer_surface_convert")
MRIS_JACOBIAN = by_lines("mris_jacobian", "freesurfer_jacobian")
MRISP_PAINT = by_lines("mrisp_paint", "freesurfer_paint")
MRIS_CURVATURE_STATS = by_lines("mris_curvature_stats", "freesurfer_curvature_stats")
MRI_BRAINVOL_STATS = by_lines("mri_brainvol_stats", "freesurfer_brainvol_stats")
MRI_DIFF = by_lines("mri_diff", "freesurfer_small_volumes")
MRI_SEG_DIFF = by_lines("mri_seg_diff", "freesurfer_small_volumes")
MRI_COMPILE_EDITS = by_lines("mri_compile_edits", "freesurfer_small_volumes")
MRI_FUSE_SEGMENTATIONS = by_lines("mri_fuse_segmentations", "freesurfer_small_volumes")
MRI_ADD_NEW_TP = by_lines("mri_add_new_tp", "freesurfer_small_volumes")
MRI_CONCATENATE_LTA = by_lines("mri_concatenate_lta", "freesurfer_small_transforms")
MRI_MAP_CPDAT = by_lines("mri_map_cpdat", "freesurfer_small_transforms")
MRI_MATRIX_MULTIPLY = by_lines("mri_matrix_multiply", "freesurfer_small_transforms")
AVI2TALXFM = by_lines("avi2talxfm", "freesurfer_small_transforms")
TALAIRACH_AFD = by_lines("talairach_afd", "freesurfer_small_transforms")
