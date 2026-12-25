# SPDX-License-Identifier: Apache-2.0
"""The ``larmorprepx`` command: fMRIPrep's words where the meaning is the same
(docs/larmorprepx/design.md, "The command").

    larmorprepx BIDS_DIR OUTPUT_DIR participant --anat-only [options]

This version runs the anatomy without surfaces. Options of fMRIPrep's that change nothing here
(:data:`NO_MEANING`, and :data:`FUNCTIONAL` with ``--anat-only``) are accepted and said in one line, so
an fMRIPrep command line runs as it is; what is not there yet is refused with a message. The
parser's options are after fMRIPrep 25.2.6's ``cli/parser.py`` (Apache-2.0, the NiPreps developers).
"""

from __future__ import annotations

import argparse
import logging
import os
import sys
from collections.abc import Sequence
from pathlib import Path
from typing import Any

from larmorx import __version__

#: Where the pipeline's plan is.
ROADMAP = "https://github.com/karellopez/larmorx/blob/main/docs/next-steps.md"

#: Top-level modules provided by the ``[prep]`` extra (PLAN.md §2.2). The anatomy needs the first
#: alone, and only without ``--templates``.
PREP_MODULES = ("templateflow", "matplotlib", "nilearn", "pandas", "jinja2")

ANATOMY_ONLY = (
    f"larmorprepx {__version__} processes the anatomy only, without surfaces: add --anat-only. The "
    f"functional images come in a later release ({ROADMAP})"
)

#: fMRIPrep's options that mean nothing here, with the number of their values.
NO_MEANING: dict[tuple[str, ...], int | str] = {
    ("--skip-bids-validation", "--skip_bids_validation"): 0,
    ("--skull-strip-fixed-seed",): 0,
    ("--track-sessions",): 0,
    ("--no-track-sessions",): 0,
    ("--fs-license-file",): 1,
    ("--fs-no-reconall",): 0,
    ("--use-plugin", "--nipype-plugin-file"): 1,
    ("--low-mem",): 0,
    ("--resource-monitor",): 0,
    ("--write-graph",): 0,
    ("--notrack",): 0,
    ("--track-carbon",): 0,
    ("--country-code",): 1,
    ("--md-only-boilerplate",): 0,
    ("--bids-database-dir",): 1,
}
#: fMRIPrep's options about the functional images and the surfaces.
FUNCTIONAL: dict[tuple[str, ...], int | str] = {
    ("-t", "--task-id"): 1,
    ("--echo-idx",): 1,
    ("--ignore",): "+",
    ("--force",): "+",
    ("--bold2anat-init",): 1,
    ("--bold2anat-dof",): 1,
    ("--force-bbr",): 0,
    ("--force-no-bbr",): 0,
    ("--slice-time-ref",): 1,
    ("--dummy-scans",): 1,
    ("--fallback-total-readout-time",): 1,
    ("--me-t2s-fit-method",): 1,
    ("--me-output-echos",): 0,
    ("--medial-surface-nan",): 0,
    ("--project-goodvoxels",): 0,
    ("--cifti-output",): "?",
    ("--msm",): 0,
    ("--no-msm",): 0,
    ("--return-all-components",): 0,
    ("--fd-spike-threshold",): 1,
    ("--dvars-spike-threshold",): 1,
    ("--fmap-bspline",): 0,
    ("--fmap-no-demean",): 0,
    ("--use-syn-sdc",): "?",
    ("--force-syn",): 0,
    ("--fs-subjects-dir",): 1,
    ("--submm-recon",): 0,
    ("--no-submm-recon",): 0,
    ("--fs-no-resume",): 0,
}
#: fMRIPrep's options larmorprepx does not have (yet).
NOT_THERE: dict[tuple[str, ...], int | str] = {
    ("-d", "--derivatives"): "+",
    ("--reports-only",): 0,
    ("--boilerplate-only", "--boilerplate_only"): 0,
    ("--config-file",): 1,
    ("--debug",): "+",
    ("--aggregate-session-reports",): 1,
}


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


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="larmorprepx",
        description="Functional MRI preprocessed with larmorx: a BIDS dataset in, fMRIPrep-compatible "
        f"derivatives out. {ANATOMY_ONLY}.",
    )
    parser.set_defaults(no_meaning=[], functional=[])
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
    g.add_argument("--anat-only", action="store_true", help="the anatomy only (needed for now)")
    g.add_argument(
        "--level", choices=("minimal", "resampling", "full"), default="full",
        help="'full' also writes the T1w images in the output spaces (default)",
    )  # fmt: skip

    g = parser.add_argument_group("how")
    g.add_argument(
        "--output-spaces", nargs="*", metavar="SPACE",
        help="templates to write the results in, by TemplateFlow's names: MNI152NLin2009cAsym:res-2, "
        "MNIPediatricAsym:cohort-3 (without res-: the T1w's own voxel size). "
        "Default: MNI152NLin2009cAsym. T1w, anat and func are accepted: the T1w's own space is always written",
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
        help="the memory it may use: 16G, or megabytes. The anatomy takes about 3G; the command says "
        "so when this is less",
    )  # fmt: skip
    g.add_argument(
        "--templates", type=Path, metavar="FOLDER",
        help="a folder laid out as TemplateFlow's, for a computer without a network",
    )  # fmt: skip
    g.add_argument(
        "--stop-on-first-crash", action="store_true", help="stop when one participant fails"
    )
    g.add_argument("-v", "--verbose", action="count", default=0, help="more messages")
    g.add_argument("--output-layout", choices=("bids",), default="bids", help=argparse.SUPPRESS)

    for options, dest in ((NO_MEANING, "no_meaning"), (FUNCTIONAL, "functional")):
        for flags, count in options.items():
            _add(parser, flags, count, _Said, dest)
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
    from larmorx.pipelines.larmorprepx.run import ALWAYS, Request
    from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings, Versions
    from larmorx.pipelines.larmorprepx.templates import (
        OWN_SPACES,
        parse_space,
        parse_spaces,
        templates_of,
    )

    log = logging.getLogger("larmorx.larmorprepx")
    spaces = []
    for text in args.output_spaces if args.output_spaces is not None else [ALWAYS.template]:
        for space in parse_spaces(text):
            if space.template in OWN_SPACES:
                continue
            if space.template.startswith("fs"):
                log.warning(
                    "%s is a surface: larmorprepx has no surfaces yet, it is left out", text
                )
                continue
            spaces.append(space)
    reproduce = args.upstream_defects == "reproduce"
    threads = args.n_threads or _processors()
    if args.omp_nthreads:
        threads = min(threads, args.omp_nthreads)
    settings = Settings(
        implementation=args.implementation,
        upstream_defects=args.upstream_defects,
        n_threads=threads,
        random_seed=args.random_seed,
        sloppy=args.sloppy,
        versions=FMRIPREP_25_2_6 if reproduce else Versions(),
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
        reference="unbiased" if args.longitudinal else args.subject_anatomical_reference,
        skull_strip=args.skull_strip_t1w,
        skull_strip_template=parse_space(args.skull_strip_template),
        filters=args.bids_filter_file,
        memory=args.mem,
        stop_on_error=args.stop_on_first_crash,
        command=("larmorprepx", *words),
    )


def main(argv: Sequence[str] | None = None) -> int:
    """Console-script entry point of ``larmorprepx``; returns the exit code: 0, 1 when a participant
    failed, 2 when the command cannot run as it is, 127 when a program is missing, 130 when it was
    interrupted."""
    words = list(sys.argv[1:] if argv is None else argv)
    parser = build_parser()
    if not words:
        parser.print_usage(sys.stderr)
        print(f"larmorprepx: {ANATOMY_ONLY}", file=sys.stderr)
        return 2
    args = parser.parse_args(words)
    if not args.anat_only:
        parser.error(ANATOMY_ONLY)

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
    if args.functional:
        log.info("no effect with --anat-only: %s", " ".join(dict.fromkeys(args.functional)))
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
    done = len(outcomes) - len(failed)
    log.info("%d of %d done; the results are in %s", done, len(outcomes), request.output)
    return 1 if failed else 0
