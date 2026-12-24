# SPDX-License-Identifier: Apache-2.0
"""What the completeness table of FreeSurfer's programs is told by hand: the programs' order, the calls no probe had
made (their inputs, their words), and the few values that cannot work in FreeSurfer at all, each with its line.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it quotes lines of FreeSurfer's source).
"""

from __future__ import annotations

import dataclasses
from pathlib import Path

from freesurfer_inputs import INPUTS  # noqa: F401  (the makers of the calls' inputs, by name)

#: Every replica, in recon-all's order (the scripts' helpers and what fMRIPrep and sMRIPrep call last).
ORDER = [
    "recon-all",
    "rca-config",
    "rca-config2csh",
    "fsr-getxopts",
    "fsr-checkxopts",
    "UpdateNeeded",
    "fs-check-version",
    "fs-check-os",
    "getfullpath",
    "fs_temp_file",
    "fs_temp_dir",
    "csvprint",
    "fscalc",
    "mri_convert",
    "mri_info",
    "mri_concat",
    "mri_robust_template",
    "mri_add_xform_to_header",
    "mri_nu_correct.mni",
    "AntsN4BiasFieldCorrectionFs",
    "AntsDenoiseImageFs",
    "mri_make_uchar",
    "mri_binarize",
    "avi2talxfm",
    "lta_convert",
    "talairach_afd",
    "extract_talairach_avi_QA.awk",
    "mri_normalize",
    "mri_em_register",
    "mri_watershed",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_ca_label",
    "mri_cc",
    "seg2cc",
    "mri_mask",
    "mri_segment",
    "mri_edit_wm_with_aseg",
    "mri_pretess",
    "mri_fill",
    "mri_tessellate",
    "mris_extract_main_component",
    "mris_smooth",
    "mris_inflate",
    "mris_sphere",
    "mris_fix_topology",
    "mris_topo_fixer",
    "mris_euler_number",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_defects_pointset",
    "defect2seg",
    "mris_autodet_gwstats",
    "mris_place_surface",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_register",
    "mris_jacobian",
    "mrisp_paint",
    "mris_ca_label",
    "mris_volmask",
    "mri_label2label",
    "label-cortex",
    "mri_mergelabels",
    "mris_label2annot",
    "mri_cor2label",
    "mris_anatomical_stats",
    "mri_relabel_hypointensities",
    "mri_surf2volseg",
    "mri_brainvol_stats",
    "mri_segstats",
    "mri_seg_diff",
    "mergeseg",
    "vertexvol",
    "pctsurfcon",
    "mris_calc",
    "mris_convert",
    "rca-surfreg",
    "mri_vol2surf",
    "mri_surf2surf",
    "mri_vol2vol",
    "mri_label2vol",
    "mri_volsynth",
    "mri_matrix_multiply",
    "mri_robust_register",
    "mri_coreg",
    "mri_segreg",
    "bbregister",
    "mri_fwhm",
    "mris_expand",
]

#: The file of a program's parser, where its name does not say it.
SOURCES: dict[str, str] = {}

#: How an official program that is no executable of its own is started.
COMMANDS = {"extract_talairach_avi_QA.awk": ("awk", "-f", "@FS@/bin/extract_talairach_avi_QA.awk")}

#: Never given to an official program: diagnostic settings.
REFUSED = (
    "--diag",
    "--diag-debug",
    "-diag",
    "--diag_vertex",
    "--gdiag",
    "--gdiag_no",
    "--gdiagno",
    "-diagno",
    "--diag-show",
    "--diag-verbose",
)


@dataclasses.dataclass(frozen=True)
class Hand:
    """One call: the kind of inputs, its words; ``prints``: it prints and stops, whatever its status; ``memory``: it prints
    what its memory held (only the status is compared)."""

    inputs: str
    words: tuple[str, ...]
    env: tuple[tuple[str, str], ...] = ()
    prints: bool = False
    memory: bool = False


def H(inputs: str, *lines: str, **more) -> tuple[Hand, ...]:
    """Calls written as lines of words."""
    return tuple(Hand(inputs, tuple(ln.split()), **more) for ln in lines)


CALLS: dict[str, tuple[Hand, ...]] = {}

#: Values that cannot work: program -> name (or "name value") -> why, with the line.
DEAD: dict[str, dict[str, str]] = {}

INTRO = [
    "Every program of FreeSurfer 8.2.0 that larmorx replicates, and what is still missing of it. Made by",
    "`validation/investigations/completeness/freesurfer.py` from the programs' own parsers and from runs of both programs; not",
    "edited by hand. A row is an option, an alias, a value or a file format; it counts as shown only when FreeSurfer accepted",
    "a call with it and larmorx gave the same exit status, the same files and the same text (`--upstream-defects reproduce`).",
    "Every row: [freesurfer-options.md](freesurfer-options.md). What is not looked at here: pairs of options, and what a program",
    "does with damaged inputs (the programs' own validation records and the random testing hold those).",
]
INTRO_OPTIONS = [
    "Every row behind [freesurfer.md](freesurfer.md), where the states are explained. The call shown is the one both programs",
    "ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not edited by hand.",
]


def more_items(program: str, source: Path) -> list[tuple]:
    """Rows beyond the parser's options: (section, item, where, names, value, aliases, fold)."""
    return []


def untouched(ws: Path) -> list[str]:
    """Programs recon-all starts that have no replica, and why."""
    return []
