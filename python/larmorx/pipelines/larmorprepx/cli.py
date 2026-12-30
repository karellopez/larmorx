# SPDX-License-Identifier: Apache-2.0
"""The ``larmorprepx`` command: fMRIPrep's words where the meaning is the same
(docs/larmorprepx/design.md, "The command").

    larmorprepx BIDS_DIR OUTPUT_DIR participant [options]

It runs the anatomy, FreeSurfer's reconstruction of the cortex among it (larmorx's own recon-all; ``--fs-no-reconall`` leaves it
out), and the functional images in the volume and on the cortex. Options of
fMRIPrep's that change nothing here (:data:`NO_MEANING`) are accepted and said in one line, so an
fMRIPrep command line runs as it is; what is not there yet is refused with a message. The
parser's options are after fMRIPrep 25.2.6's ``cli/parser.py`` (Apache-2.0, the NiPreps developers).
"""

from __future__ import annotations

import argparse
import logging
import os
import re
import sys
import tomllib
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from larmorx import __version__

#: Where the pipeline's plan is.
ROADMAP = "https://github.com/karellopez/larmorx/blob/main/docs/next-steps.md"

#: Top-level modules provided by the ``[prep]`` extra (PLAN.md §2.2). The volume part needs the first
#: alone, and only without ``--templates``.
PREP_MODULES = ("templateflow", "matplotlib", "nilearn", "pandas", "jinja2")

SURFACES = (
    "The cortex' surfaces come from recon-all, larmorx's own of FreeSurfer 8.2.0's: each participant's is made, unless a finished one is "
    "in --fs-subjects-dir; --fs-no-reconall leaves them out, and everything is processed in the volume alone"
)


#: fMRIPrep's options that mean nothing here, with the number of their values.
NO_MEANING: dict[tuple[str, ...], int | str] = {
    ("--skip-bids-validation", "--skip_bids_validation"): 0,
    ("--skull-strip-fixed-seed",): 0,
    ("--track-sessions",): 0,
    ("--no-track-sessions",): 0,
    ("--fs-license-file",): 1,
    ("--use-plugin", "--nipype-plugin-file"): 1,
    ("--low-mem",): 0,
    ("--resource-monitor",): 0,
    ("--write-graph",): 0,
    ("--notrack",): 0,
    ("--track-carbon",): 0,
    ("--country-code",): 1,
    ("--md-only-boilerplate",): 0,
    ("--bids-database-dir",): 1,
    ("--fmap-bspline",): 0,
    ("--fmap-no-demean",): 0,
}
#: fMRIPrep's options larmorprepx does not have (yet).
NOT_THERE: dict[tuple[str, ...], int | str] = {
    ("--boilerplate-only", "--boilerplate_only"): 0,
    ("--debug",): "+",
    ("--aggregate-session-reports",): 1,
}


#: The fields of fMRIPrep's configuration file that have an option here. (The others say what its computer had, or mean nothing here.)
CONFIG = {
    "execution": {
        "participant_label": "--participant-label", "session_label": "--session-label", "task_id": "--task-id",
        "echo_idx": "--echo-idx", "output_spaces": "--output-spaces", "me_output_echos": "--me-output-echos", "sloppy": "--sloppy",
    },
    "workflow": {
        "anat_only": "--anat-only", "bold2anat_dof": "--bold2anat-dof", "bold2anat_init": "--bold2anat-init",
        "cifti_output": "--cifti-output", "dummy_scans": "--dummy-scans", "force_syn": "--force-syn",
        "fallback_total_readout_time": "--fallback-total-readout-time", "fs_no_resume": "--fs-no-resume", "ignore": "--ignore",
        "force": "--force", "level": "--level", "medial_surface_nan": "--medial-surface-nan",
        "project_goodvoxels": "--project-goodvoxels", "regressors_all_comps": "--return-all-components",
        "regressors_dvars_th": "--dvars-spike-threshold", "regressors_fd_th": "--fd-spike-threshold",
        "skull_strip_template": "--skull-strip-template", "skull_strip_t1w": "--skull-strip-t1w",
        "slice_time_ref": "--slice-time-ref", "subject_anatomical_reference": "--subject-anatomical-reference",
        "use_syn_sdc": "--use-syn-sdc", "me_t2s_fit_method": "--me-t2s-fit-method",
        # two words: when it is false
        "run_reconall": ("", "--fs-no-reconall"), "hires": ("", "--no-submm-recon"), "run_msmsulc": ("", "--no-msm"),
        "use_bbr": ("--force-bbr", "--force-no-bbr"),
    },
    "nipype": {"stop_on_first_crash": "--stop-on-first-crash"},
    "seeds": {"master": "--random-seed"},
}  # fmt: skip


def config_words(path: Path) -> list[str]:
    """The options that fMRIPrep's configuration file (``fmriprep.toml``, which it leaves in each participant's ``log`` folder) stands
    for. ``ValueError`` for a file that is none."""
    try:
        said = tomllib.loads(path.read_text(encoding="utf-8"))
    except (tomllib.TOMLDecodeError, UnicodeDecodeError) as exc:
        raise ValueError(f"--config-file {path}: no TOML file ({exc})") from exc
    if not any(isinstance(said.get(section), dict) for section in CONFIG):
        raise ValueError(f"--config-file {path} is no configuration file of fMRIPrep's (no [workflow], no [execution])")  # fmt: skip
    if (said.get("execution") or {}).get("bids_filters"):
        raise ValueError(f"--config-file {path} chooses among the images (bids_filters): give that choice by --bids-filter-file")  # fmt: skip
    words = []
    for section, fields in CONFIG.items():
        for name, option in fields.items():
            value = (said.get(section) or {}).get(name)
            if value is None or value == []:
                continue
            if isinstance(option, tuple):
                words += [option[not value]] if option[not value] else []
            elif isinstance(value, bool):
                words += [option] if value else []
            elif isinstance(value, list):
                words += [option, *map(str, value)]
            else:
                words += [option, *(str(value).split() if name == "output_spaces" else [str(value)])]  # fmt: skip
    return words


class _Folders(argparse.Action):
    """fMRIPrep's ``--derivatives``: folders, each with a name (its own unless ``NAME=`` is before it)."""

    def __call__(
        self, parser: Any, namespace: Any, values: Any, option_string: str | None = None
    ) -> None:
        found: dict[str, Path] = {}
        for text in values:
            name, equals, folder = text.partition("=")
            path = Path(folder if equals else text).absolute()
            name = name if equals else path.name
            if not path.is_dir():
                parser.error(f"{option_string}: there is no folder {folder if equals else text}")
            if not re.fullmatch(r"[A-Za-z0-9._+-]+", name) or name in ("raw", "templateflow"):
                parser.error(f"{option_string}: {name!r} cannot be a name here: give another one, NAME={text.rpartition('=')[2]}")  # fmt: skip
            if name in found:
                parser.error(f"{option_string}: two folders have the name {name}: give NAME=FOLDER")
            found[name] = path
        setattr(namespace, self.dest, found)


class _Said(argparse.Action):
    """An option that is accepted and named afterwards."""

    def __call__(
        self, parser: Any, namespace: Any, values: Any, option_string: str | None = None
    ) -> None:
        setattr(namespace, self.dest, [*getattr(namespace, self.dest), option_string])


class _Refused(argparse.Action):
    def __call__(
        self, parser: Any, namespace: Any, values: Any, option_string: str | None = None
    ) -> None:
        parser.error(f"larmorprepx {__version__} does not have {option_string} ({ROADMAP})")


def _label(prefix: str) -> Any:
    def label(text: str) -> str:
        return text.removeprefix(prefix)

    return label


def _count(text: str) -> int:
    value = int(text)
    if value < 1:
        raise argparse.ArgumentTypeError(f"{text} is not 1 or more")
    return value


def _gigabytes(text: str) -> float:
    """fMRIPrep's ``--mem``: megabytes, or a number with K, M, G or T."""
    digits = text.rstrip("KMGTBkmgtb")
    unit = text[len(digits) :].upper()[:1] or "M"
    try:
        value = float(digits) * {"T": 1e3, "G": 1.0, "M": 1e-3, "K": 1e-6, "B": 1e-9}[unit]
    except ValueError:
        value = 0.0
    if value <= 0:
        raise argparse.ArgumentTypeError(
            f"{text!r} is no amount of memory: 16G, or 16000 (megabytes)"
        )
    return value


def _part(text: str) -> float:
    """fMRIPrep's ``--slice-time-ref``: ``start``, ``middle`` or a number from 0 to 1."""
    try:
        value = {"start": 0.0, "middle": 0.5}.get(text)
        value = float(text) if value is None else value
    except ValueError:
        value = -1.0
    if not 0 <= value <= 1:
        raise argparse.ArgumentTypeError(f"{text!r} is not start, middle or a number from 0 to 1")
    return value


def _readout(text: str) -> float | str:
    """fMRIPrep's ``--fallback-total-readout-time``: ``estimated`` or seconds."""
    if text == "estimated":
        return text
    try:
        value = float(text)
    except ValueError:
        value = 0.0
    if value <= 0:
        raise argparse.ArgumentTypeError(f"{text!r} is not 'estimated' or a time in seconds")
    return value


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="larmorprepx",
        description="Functional MRI preprocessed with larmorx: a BIDS dataset in, fMRIPrep-compatible "
        f"derivatives out. {SURFACES}.",
    )
    parser.set_defaults(no_meaning=[])
    parser.add_argument("bids_dir", type=Path, help="the BIDS dataset (its folder)")
    parser.add_argument("output_dir", type=Path, help="the folder of the derivatives")
    parser.add_argument("analysis_level", choices=["participant"], help="'participant'")
    parser.add_argument("-V", "--version", action="version", version=f"larmorprepx {__version__}")

    g = parser.add_argument_group("what to process")
    g.add_argument(
        "--participant-label", "--participant_label", nargs="+", type=_label("sub-"), metavar="LABEL",
        help="the participants (default: all)",
    )  # fmt: skip
    g.add_argument(
        "--session-label", nargs="+", type=_label("ses-"), metavar="LABEL",
        help="the sessions (default: all)",
    )  # fmt: skip
    g.add_argument(
        "--bids-filter-file", type=Path, metavar="FILE",
        help='a JSON file that chooses among the images: {"t1w": {"acquisition": "highres"}}',
    )  # fmt: skip
    g.add_argument(
        "-d", "--derivatives", action=_Folders, nargs="+", default={}, metavar="NAME=FOLDER",
        help="take what an earlier run (larmorprepx's, fMRIPrep's or sMRIPrep's) left of the anatomy in FOLDER/sub-01/anat, in the place of making "
        "it: the T1w without its bias field, the brain mask, the tissues, the ways to the templates and to FreeSurfer's head, the sphere on "
        "fsLR. Of several folders a later one goes before. The functional images are processed anew",
    )  # fmt: skip
    g.add_argument(
        "--config-file", type=Path, metavar="FILE",
        help="the choices of a run of fMRIPrep's: its fmriprep.toml (OUTPUT/sub-01/log/*/fmriprep.toml). What this command line says as well "
        "goes before it; folders, processors and memory are not taken from it",
    )  # fmt: skip
    g.add_argument("-t", "--task-id", metavar="TASK", help="only this task's functional images")
    g.add_argument(
        "--echo-idx", type=_count, metavar="N",
        help="only this echo of images with several (needed when there are two)",
    )  # fmt: skip
    g.add_argument("--anat-only", action="store_true", help="the anatomy only")
    g.add_argument(
        "--level", choices=("minimal", "resampling", "full"), default="full",
        help="'full' writes the images in the output spaces and the confounds (default); 'minimal' only what is "
        "needed to make them: references, masks and transforms",
    )  # fmt: skip
    g.add_argument(
        "--ignore", nargs="+", default=[], metavar="WHAT",
        choices=("fieldmaps", "slicetiming", "sbref", "t2w", "flair", "fmap-jacobian"),
        help="leave out: fieldmaps, slicetiming, sbref, fmap-jacobian; t2w, flair (used with the cortex' surfaces alone)",
    )  # fmt: skip

    g = parser.add_argument_group("how")
    g.add_argument(
        "--output-spaces", nargs="*", metavar="SPACE",
        help="templates to write the results in, by TemplateFlow's names: MNI152NLin2009cAsym:res-2, "
        "MNIPediatricAsym:cohort-3 (without res-: the T1w's own voxel size). "
        "Default: MNI152NLin2009cAsym. T1w (or anat): the functional images in the T1w's space; func: in their "
        "own; fsnative, fsaverage, fsaverage6, fsaverage5, fsaverage4: on FreeSurfer's surfaces, onavg:den-10k, fsLR:den-32k: on "
        "these templates' (not with --fs-no-reconall). "
        "The anatomy is always written in the T1w's",
    )  # fmt: skip
    g.add_argument(
        "--fs-subjects-dir", type=Path, metavar="FOLDER",
        help="FreeSurfer's folder of participants (FOLDER/sub-01, ...), default OUTPUT/sourcedata/freesurfer: a finished reconstruction "
        "there, FreeSurfer's own or fMRIPrep's, is used as it is; one that is missing is made there",
    )  # fmt: skip
    g.add_argument(
        "--fs-no-reconall", action="store_true",
        help="no reconstruction of the cortex: the volume alone, whatever --fs-subjects-dir says (without it larmorx's own recon-all makes "
        "one, FreeSurfer 8.2.0's classic stream with the brain mask found here: some minutes a participant; FreeSurfer's atlases are "
        "fetched once, 760 MB, from its server. A run that is stopped goes on where it was)",
    )  # fmt: skip
    g.add_argument(
        "--fs-no-resume", action="store_true",
        help="with --fs-subjects-dir: use the finished reconstructions and make none; a participant without one is left out",
    )  # fmt: skip
    g.add_argument(
        "--fs-reconall", action="store_true", help=argparse.SUPPRESS
    )  # (the default now)
    g.add_argument(
        "--submm-recon", action=argparse.BooleanOptionalAction, default=True,
        help="a head with voxels under 0.95 mm is reconstructed at that size (default), or, with "
        "--no-submm-recon, at 1 mm",
    )  # fmt: skip
    g.add_argument(
        "--cifti-output", nargs="?", choices=("91k", "170k"), const="91k", metavar="KIND",
        help="write the functional images on fsLR's cortex and in the structures below it as CIFTI files too (91k: 2 mm, the "
        "default; 170k: 1.6 mm), with the surfaces and their curvature, depth and thickness there; not with --fs-no-reconall",
    )  # fmt: skip
    g.add_argument(
        "--msm", action=argparse.BooleanOptionalAction, default=None,
        help="the way to fsLR: refined by the folds with larmorx's own registration, in the place of fMRIPrep's MSM (default), or, "
        "with --no-msm, FreeSurfer's registration alone",
    )  # fmt: skip
    g.add_argument(
        "--fslr-distortion", choices=("gentle", "moderate"), default="gentle",
        help="how much that refinement may stretch the cortex: 'gentle', as much as MSM (default, for functional images), or 'moderate', "
        "which lays the folds of two people better on each other (for thickness and folds)",
    )  # fmt: skip
    g.add_argument(
        "--project-goodvoxels", action="store_true",
        help="for the CIFTI files and the templates' surfaces: voxels whose signal varies much more than the cortex' near them give nothing to the surface",
    )  # fmt: skip
    g.add_argument(
        "--medial-surface-nan", action="store_true",
        help="on FreeSurfer's surfaces: 'not a number' where the middle wall is, which is no cortex",
    )  # fmt: skip
    g.add_argument(
        "--subject-anatomical-reference", choices=("first-lex", "unbiased", "sessionwise"),
        default="first-lex",
        help="several T1w images: averaged on the first one's position (default), on a position in "
        "the middle, or each session alone",
    )  # fmt: skip
    g.add_argument("--longitudinal", action="store_true", help="the same as '... unbiased'")
    g.add_argument(
        "--skull-strip-t1w", "--skull-strip-mode", choices=("auto", "skip", "force"), default="force",
        help="'force' extracts the brain (default), 'skip' takes the T1w as a brain already, 'auto' looks",
    )  # fmt: skip
    g.add_argument(
        "--skull-strip-template", default="OASIS30ANTs", metavar="TEMPLATE",
        help="the brain extraction's template (default: OASIS30ANTs)",
    )  # fmt: skip
    g.add_argument(
        "--force", nargs="+", default=[], metavar="WHAT",
        choices=("bbr", "no-bbr", "syn-sdc", "fmap-jacobian"),
        help="bbr or no-bbr: the registration to the T1w on the white matter's boundary, always or never (default: "
        "kept unless it goes astray); syn-sdc: a field map from the T1w for every run; fmap-jacobian: "
        "brightness corrected for the distortion with every kind of field map",
    )  # fmt: skip
    g.add_argument("--force-bbr", action="store_true", help=argparse.SUPPRESS)
    g.add_argument("--force-no-bbr", action="store_true", help=argparse.SUPPRESS)
    g.add_argument("--force-syn", action="store_true", help=argparse.SUPPRESS)
    g.add_argument(
        "--bold2anat-init", choices=("auto", "t1w", "t2w", "header"), default="auto",
        help="with the cortex' surfaces, what the functional images are first registered to: the T2w image if the reconstruction was made with "
        "one, else the T1w (auto); the T1w; the T2w; or nothing, the scanner's positions (header)",
    )  # fmt: skip
    g.add_argument(
        "--bold2anat-dof", type=int, choices=(6, 9, 12), default=6,
        help="the degrees of freedom of that registration (default: 6)",
    )  # fmt: skip
    g.add_argument(
        "--slice-time-ref", type=_part, default=0.5, metavar="PART",
        help="the time the slices are corrected to: start, middle or a part of the acquisition from 0 to 1 "
        "(default: 0.5)",
    )  # fmt: skip
    g.add_argument(
        "--dummy-scans", type=int, metavar="N",
        help="volumes to leave out at the start of each run (default: found in the image)",
    )  # fmt: skip
    g.add_argument(
        "--fallback-total-readout-time", type=_readout, metavar="SECONDS",
        help="the readout time of images whose metadata give none, or 'estimated'",
    )  # fmt: skip
    g.add_argument(
        "--use-syn-sdc", nargs="?", choices=("warn", "error"), const="error", default=False,
        help="without a field map, estimate the distortion from the T1w",
    )  # fmt: skip
    g.add_argument(
        "--me-t2s-fit-method", choices=("curvefit", "loglin"), default="curvefit",
        help="several echoes: how the signal's decay is fitted (default: curvefit)",
    )  # fmt: skip
    g.add_argument("--me-output-echos", action="store_true", help="write each echo's images too")
    g.add_argument(
        "--return-all-components", action="store_true",
        help="all of the confounds' components, not only those that explain half of the variance",
    )  # fmt: skip
    g.add_argument(
        "--fd-spike-threshold", type=float, default=0.5, metavar="MM",
        help="motion from which a volume is marked as an outlier (framewise displacement, default: 0.5)",
    )  # fmt: skip
    g.add_argument(
        "--dvars-spike-threshold", type=float, default=1.5, metavar="N",
        help="change of the signal from which it is (standardised DVARS, default: 1.5)",
    )  # fmt: skip
    g.add_argument(
        "--random-seed", type=int, default=0, metavar="N",
        help="the registrations' seed (default: 0; two runs of one command are equal)",
    )  # fmt: skip
    g.add_argument(
        "--sloppy", action="store_true", help="fast and poor registrations, for tests only"
    )
    g.add_argument(
        "--implementation", choices=("clean-room", "replica"), default="clean-room",
        help="'replica' runs the exact replicas of FSL's and FreeSurfer's programs, of the packages "
        "with their licences (default: larmorx's own)",
    )  # fmt: skip
    g.add_argument(
        "--upstream-defects", choices=("fix", "reproduce"), default="fix",
        help="'reproduce' keeps the errors of the original programs, to compare with fMRIPrep 25.2.6",
    )  # fmt: skip
    g.add_argument(
        "--releases", choices=("newest", "fmriprep-25.2.6"),
        help="where fMRIPrep's own steps changed between releases (the field map from images of opposite phase "
        "encoding, for one), which to follow: the newest (default), or those inside fMRIPrep 25.2.6 (default with "
        "'--upstream-defects reproduce')",
    )  # fmt: skip

    g = parser.add_argument_group("the report (a pilot: its form may change)")
    g.add_argument(
        "--report-pilot", action="store_true",
        help="write OUTPUT/sub-01_report.html as well: one file that opens without a network, with every image to look through, the runs "
        "over time, a verdict where its limit was measured, and where each file comes from; and its numbers as sub-01_report.json. "
        "About a minute a participant, 10 to 60 MB",
    )  # fmt: skip
    g.add_argument(
        "--reports-only", action="store_true",
        help="make these reports from a finished OUTPUT, larmorprepx's or fMRIPrep's, and nothing else",
    )  # fmt: skip

    g = parser.add_argument_group("the computer")
    g.add_argument(
        "-w", "--work-dir", type=Path, default=Path("work"), metavar="FOLDER",
        help="where the steps' results are kept: a run started again goes on from them (default: work)",
    )  # fmt: skip
    g.add_argument(
        "--n-threads", "--nthreads", "--nprocs", "--n-cpus", "--n_cpus", type=_count, metavar="N",
        help="processors to use (default: all). The results do not depend on it",
    )  # fmt: skip
    g.add_argument("--omp-nthreads", type=_count, metavar="N", help="the most one program may use")
    g.add_argument(
        "--mem", "--mem-mb", "--mem_mb", type=_gigabytes, metavar="MEMORY",
        help="the memory it may use: 16G, or megabytes. The anatomy takes about 3G, long runs more; the "
        "command says so when this is less",
    )  # fmt: skip
    g.add_argument(
        "--templates", type=Path, metavar="FOLDER",
        help="a folder laid out as TemplateFlow's, for a computer without a network: nothing is downloaded, and a file that is "
        "not there is named, with its address",
    )  # fmt: skip
    g.add_argument(
        "--stop-on-first-crash", action="store_true", help="stop when one participant fails"
    )
    g.add_argument("-v", "--verbose", action="count", default=0, help="more messages")
    g.add_argument("--output-layout", choices=("bids",), default="bids", help=argparse.SUPPRESS)

    for flags, count in NO_MEANING.items():
        _add(parser, flags, count, _Said, "no_meaning")
    for flags, count in NOT_THERE.items():
        _add(parser, flags, count, _Refused, "refused")
    return parser


def _add(parser: Any, flags: tuple[str, ...], count: int | str, action: Any, dest: str) -> None:
    nargs = None if count == 1 else count
    parser.add_argument(
        *flags,
        action=action,
        nargs=nargs,
        dest=dest,
        help=argparse.SUPPRESS,
        default=argparse.SUPPRESS,
    )


def _processors() -> int:
    """The processors this process may use."""
    if hasattr(os, "sched_getaffinity"):
        return len(os.sched_getaffinity(0))
    return os.cpu_count() or 1


def _request(args: argparse.Namespace, words: Sequence[str]) -> Any:
    from larmorx.pipelines.larmorprepx.functional import Options
    from larmorx.pipelines.larmorprepx.run import ALWAYS, Request
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, Versions
    from larmorx.pipelines.larmorprepx.templates import (
        OWN_SPACES,
        parse_space,
        parse_spaces,
        parse_surfaces,
        templates_of,
    )

    log = logging.getLogger("larmorx.larmorprepx")
    spaces, own, on = [], set(), list[str]()
    for text in args.output_spaces if args.output_spaces is not None else [ALWAYS.template]:
        if names := parse_surfaces(text):
            on += [n for n in names if n not in on]
            continue
        for space in parse_spaces(text):
            if space.template in OWN_SPACES:
                own.add(space.template)
                continue
            spaces.append(space)
    force = {*args.force}
    force |= {"bbr"} if args.force_bbr else set()
    force |= {"no-bbr"} if args.force_no_bbr else set()
    force |= {"syn-sdc"} if args.force_syn else set()
    if {"bbr", "no-bbr"} <= force:
        raise ValueError("--force takes bbr or no-bbr, not both")
    if args.fs_no_reconall and args.fs_reconall:
        raise ValueError(
            "--fs-reconall makes the reconstructions and --fs-no-reconall leaves them out: not both"
        )
    volume = args.fs_no_reconall
    if args.bold2anat_init == "header" and not args.anat_only:
        if volume:
            raise ValueError(
                "--bold2anat-init header needs the cortex' surfaces, and --fs-no-reconall leaves them out"
            )
        if "no-bbr" in force:
            raise ValueError(
                "--bold2anat-init header needs the registration on the boundary, and --force no-bbr leaves it out"
            )
    if args.bold2anat_init == "t2w" and not args.anat_only and volume:
        log.warning(
            "--bold2anat-init t2w: without the cortex' surfaces the T1w is used, as in fMRIPrep"
        )
    reconstruct = not (volume or args.fs_no_resume)
    reconstructions = None
    if not volume:
        reconstructions = args.output_dir.absolute() / "sourcedata" / "freesurfer"
        if args.fs_subjects_dir is not None:
            reconstructions = args.fs_subjects_dir.absolute()
        if not reconstruct and not reconstructions.is_dir():
            raise ValueError(f"--fs-no-resume: there is no folder {args.fs_subjects_dir or reconstructions} with finished reconstructions")  # fmt: skip
    if args.project_goodvoxels and args.cifti_output is None and not any(":" in n for n in on):
        raise ValueError(
            "--project-goodvoxels is for CIFTI files and the templates' surfaces: it needs --cifti-output, or "
            "onavg:den-10k or fsLR:den-32k among --output-spaces"
        )
    if args.cifti_output is not None and reconstructions is None:
        raise ValueError(
            "--cifti-output needs the cortex' surfaces, and --fs-no-reconall leaves them out"
        )
    if on and args.anat_only:
        log.info("%s: a space of the functional images, no effect with --anat-only", ", ".join(on))
    elif on and reconstructions is None:
        # (fMRIPrep with --fs-no-reconall leaves them out and says nothing)
        log.warning("%s: left out, as --fs-no-reconall makes no surfaces", ", ".join(on))
        on = []
    if args.medial_surface_nan and all(":" in n for n in on):
        log.info(
            "--medial-surface-nan: no effect without fsnative or fsaverage among --output-spaces"
        )
    jacobian = True if "fmap-jacobian" in force else None
    if jacobian is None and "fmap-jacobian" in args.ignore:
        jacobian = False
    functional = Options(
        task=None if args.task_id is None else args.task_id.removeprefix("task-"),
        echo=args.echo_idx,
        sbref="sbref" not in args.ignore,
        dummy_scans=args.dummy_scans,
        slice_timing="slicetiming" not in args.ignore,
        slice_time_ref=args.slice_time_ref,
        dof=args.bold2anat_dof,
        boundary=True if "bbr" in force else False if "no-bbr" in force else None,
        start=args.bold2anat_init,
        fieldmaps="fieldmaps" not in args.ignore,
        without_fieldmap=args.use_syn_sdc,
        also_without="syn-sdc" in force,
        jacobian=jacobian,
        fallback_readout=args.fallback_total_readout_time,
        fit=args.me_t2s_fit_method,
        save_echoes=args.me_output_echos,
        all_components=args.return_all_components,
        fd_threshold=args.fd_spike_threshold,
        dvars_threshold=args.dvars_spike_threshold,
        good_voxels=args.project_goodvoxels,
        wall_nan=args.medial_surface_nan,
    )
    releases = args.releases or (
        "fmriprep-25.2.6" if args.upstream_defects == "reproduce" else "newest"
    )
    threads = args.n_threads or _processors()
    if args.omp_nthreads:
        threads = min(threads, args.omp_nthreads)
    settings = Settings(
        implementation=args.implementation,
        upstream_defects=args.upstream_defects,
        n_threads=threads,
        random_seed=args.random_seed,
        sloppy=args.sloppy,
        versions=Versions() if releases == "newest" else FMRIPREP_25_2_6,
    )
    return Request(
        dataset=args.bids_dir.absolute(),
        output=args.output_dir.absolute(),
        work=args.work_dir.absolute(),
        settings=settings,
        templates=templates_of(args.templates),
        participants=tuple(args.participant_label) if args.participant_label else None,
        sessions=tuple(args.session_label) if args.session_label else None,
        spaces=tuple(spaces),
        level=args.level,
        functional=None if args.anat_only else functional,
        native=bool(own & {"func", "run", "bold", "boldref", "sbref"}),
        in_t1w=bool(own & {"anat", "T1w"}),
        surfaces=tuple(on),
        reference="unbiased" if args.longitudinal else args.subject_anatomical_reference,
        skull_strip=args.skull_strip_t1w,
        skull_strip_template=parse_space(args.skull_strip_template),
        filters=args.bids_filter_file,
        memory=args.mem,
        reconstructions=reconstructions,
        reconstruct=reconstruct,
        submillimetre=args.submm_recon,
        contrasts=tuple(k for k in ("t2w", "flair") if k not in args.ignore),
        cifti=args.cifti_output,
        folds=None if args.msm is False else args.fslr_distortion,
        stop_on_error=args.stop_on_first_crash,
        derivatives=tuple(args.derivatives.items()),
        command=("larmorprepx", *words),
    )


def _write_reports(args: argparse.Namespace, names: Sequence[str], log: logging.Logger) -> int:
    """A report for each participant of ``names`` that left something to report; how many could not be made."""
    from larmorx.pipelines.larmorprepx.report import FolderError, PrivateError, write_report
    from larmorx.pipelines.larmorprepx.templates import templates_of

    failed = 0
    for label in dict.fromkeys(n.removeprefix("sub-").split("_")[0] for n in names):
        try:
            made = write_report(
                args.output_dir, label, templates=templates_of(args.templates), n_threads=args.n_threads or _processors()
            )  # fmt: skip
        except (FolderError, PrivateError, OSError, ValueError) as exc:
            log.error("no report of sub-%s: %s", label, exc)
            failed += 1
            continue
        beyond = "" if not made.beyond else f"; {made.beyond} number{'s' * (made.beyond > 1)} beyond a limit: look there"  # fmt: skip
        log.info("report: %s (%.0f MB, %.0f s)%s", made.page, made.size / 1e6, made.seconds, beyond)  # fmt: skip
    return failed


def _reports(args: argparse.Namespace, log: logging.Logger) -> int:
    """``--reports-only``."""
    from larmorx.pipelines.larmorprepx.report import participants

    there = participants(args.output_dir)
    names = args.participant_label or there
    if not there:
        log.error("larmorprepx: %s holds no participant (no folder sub-...)", args.output_dir)
        return 2
    return 1 if _write_reports(args, names, log) else 0


def main(argv: Sequence[str] | None = None) -> int:
    """Console-script entry point of ``larmorprepx``; returns the exit code: 0, 1 when a participant
    failed, 2 when the command cannot run as it is, 127 when a program is missing, 130 when it was
    interrupted."""
    words = list(sys.argv[1:] if argv is None else argv)
    parser = build_parser()
    if not words:
        parser.print_usage(sys.stderr)
        print(f"larmorprepx: a BIDS dataset in, fMRIPrep-compatible derivatives out. {SURFACES}. ({ROADMAP})", file=sys.stderr)  # fmt: skip
        return 2
    args = parser.parse_args(words)
    from_file: list[str] = []
    if args.config_file is not None:
        try:
            from_file = config_words(args.config_file)
        except (OSError, ValueError) as exc:
            parser.error(str(exc))
        bare = ["dataset", "output", "participant"]
        plain, chosen = (vars(parser.parse_args([*bare, *w])) for w in ([], from_file))
        parser.set_defaults(**{k: v for k, v in chosen.items() if v != plain[k]})
        args = parser.parse_args(words)

    log = logging.getLogger("larmorx.larmorprepx")
    screen = logging.StreamHandler(sys.stderr)
    screen.setLevel(logging.DEBUG if args.verbose else logging.INFO)
    screen.setFormatter(logging.Formatter("%(asctime)s %(message)s", "%H:%M:%S"))
    # The library's own messages (a type changed, a file named) are not for this screen
    quiet, library = logging.NullHandler(), logging.getLogger("larmorx")
    library.addHandler(quiet)
    level, propagate = log.level, log.propagate
    log.addHandler(screen)
    log.setLevel(logging.DEBUG)
    log.propagate = False
    try:
        if args.config_file is not None:
            log.info("from %s: %s", args.config_file.name, " ".join(from_file))
        return _main(args, words, log)
    except KeyboardInterrupt:
        log.error("stopped: the same command goes on from the steps that are complete")
        return 130
    finally:
        log.removeHandler(screen)
        library.removeHandler(quiet)
        log.setLevel(level)
        log.propagate = propagate


def _main(args: argparse.Namespace, words: Sequence[str], log: logging.Logger) -> int:
    from larmorx._replica import ReplicaNotFoundError
    from larmorx.pipelines.larmorprepx.participants import ParticipantError
    from larmorx.pipelines.larmorprepx.run import RequestError, run
    from larmorx.pipelines.larmorprepx.templates import TemplateError
    from larmorx.pipelines.larmorprepx.tools import MissingToolError

    if args.no_meaning:
        log.info("no effect in larmorprepx: %s", " ".join(dict.fromkeys(args.no_meaning)))
    if args.cifti_output is not None and args.msm is not False:
        log.info(
            "fsLR: the way is refined by the folds with larmorx's own registration, in the place of fMRIPrep's MSM: a vertex of "
            "the CIFTI files lies some millimetres from the same vertex of fMRIPrep's (--no-msm: FreeSurfer's registration alone)"
        )  # fmt: skip
    if args.reports_only:
        return _reports(args, log)
    try:
        request = _request(args, words)
        outcomes = run(request)
    except (MissingToolError, ReplicaNotFoundError) as exc:
        log.error("larmorprepx: %s", exc)
        return 127
    except (RequestError, ParticipantError, TemplateError, ValueError, OSError) as exc:
        log.error("larmorprepx: %s", exc)
        return 2
    failed = [o for o in outcomes if o.error is not None]
    for o in failed:
        log.error("%s failed: %s", o.name, o.error)
    if args.report_pilot:
        _write_reports(args, [o.name for o in outcomes], log)
    done = len(outcomes) - len(failed)
    log.info("%d of %d done; the results are in %s", done, len(outcomes), request.output)
    return 1 if failed else 0
