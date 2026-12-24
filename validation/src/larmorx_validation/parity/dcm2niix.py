# SPDX-License-Identifier: Apache-2.0
"""Parity of ``larmorx dcm2niix`` and ``lx.dcm2niix`` with dcm2niix v1.0.20241211.

The comparisons are the port's own tools (``validation/investigations/dcm2niix/``, its README), run here on the
command as it is installed:

- ``public``: whole public validation sets of dcm2niix's authors (``fetch_dcm_qa.py``; those that keep their
  files compressed also unpacked, ``--unpack``), five sets of options each;
- ``made``: folders of small series made from a seed (``made_series.py``): every maker, order and
  contradiction, with what scanners tell beside an image, and some with damaged files;
- ``samples``: nibabel's PAR files of Philips scanners, most with made voxels;
- ``foreign``: folders of made PAR/REC and ECAT 7 files (``made_foreign.py``), a third as scanners write them,
  a third with contradictions, a third damaged; by default every slice of the first third, and of the
  samples, stands where its own line puts it, for nibabel's formula (``check_foreign.py``);
- ``codecs``: made series in JPEG 2000 and JPEG-LS (``made_codecs.py``), whose voxels are known;
- ``command``: calls with random arguments, right and wrong ones, with and without a settings file
  (``compare_command.py``): the exit status, every line, every file left;
- ``function``: ``lx.dcm2niix``'s files and images in memory against the command's files
  (``check_python.py``).

With ``reproduce`` every file and every line is the program's; by default too, or a defect is named (both
programs then get the files in the order of their names, as larmorx takes a folder's by default). The program
runs beside larmorx on the same folder: no run is stored in the oracle-output cache, because the
program takes a folder's files as the disk lists them, which its key does not hold.
"""

from __future__ import annotations

import argparse
import functools
import importlib
import random
import re
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

from larmorx_validation import oracle_cache
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite, in_tier

SUITE = "dcm2niix"
TOOLS = Path(__file__).resolve().parents[4] / "validation/investigations/dcm2niix"
PROGRAM = "oracles/dcm2niix-1.0.20241211-codecs"
PUBLIC = "oracles/inputs/dcm2niix/qa"
UNPACKED = "oracles/inputs/dcm2niix/unpacked"

#: Every option set of a public set's case: names and sidecars with the person; the options that change an
#: image; the other formats, compressed or not.
OPTIONS = (
    "-b y -ba n -f %s_%r_%d",
    "-b y -v 1 -m y -y n -x y -l y -p n -f %p_%t_%s",
    "-e y -z y -f %s_%r",
    "-e o -t y -f %s_%r",
    "-e j -z y -i y -f %s",
)
MADE = (
    "-b y -ba n -f %s_%r",
    "-m n -x y -l y -f %d_%a_%c",
    "-b o -v 2 -f %f_%p_%t_%s",
    "-z 3 -a y -f %s_%e",
    "-e b -b y -f %s_%n_%i",
    "-b y -z i -9 --terse -f Fuß_%s_ä脑_%p_%d",
)
#: The public sets of the smoke tier: the smallest ones that hold different things.
SMALL = ("dcm_qa_rgb", "dcm_qa_seg", "dcm_qa_parametermap", "dcm_qa_12bit", "dcm_qa_ts")
#: Folders of made series and calls: (cases, in each) by tier.
FOLDERS = {"smoke": (2, 25), "standard": (18, 100)}
CALLS = {"smoke": (2, 50), "standard": (20, 250)}
FOREIGN = {"smoke": (2, 30), "standard": (12, 120)}
CODECS = {"smoke": (1, 30), "standard": (4, 150)}
SAMPLES = "nibabel/nibabel/tests/data"
#: The option sets of PAR/REC and ECAT files.
OTHER = (
    "-b y -ba n -v 1 -f %p_%s_%t",
    "-b y -ba n -f %i_%n_%g_%d -m n",
    "-e y -b y -f %p_%s",
    "-z i -c hello --ignore_trigger_times -f %f_%p",
    "-b o -y n -p n -x y -f %d_%s",
    "-e o -z 3 -f %p",
)
WHY = "the program takes a folder's files as the disk lists them"


@functools.cache
def tool(name: str):
    """A module of the port's tools."""
    if str(TOOLS) not in sys.path:
        sys.path.append(str(TOOLS))
    module = importlib.import_module(name)
    if hasattr(module, "START"):
        module.START = start
    return module


def start(command: list[str], *, capture_output: bool = True, env=None, cwd=None, timeout=None):
    """The program through the oracle-output cache (never stored), larmorx as it is."""
    if Path(command[0]).name != "dcm2niix":
        return subprocess.run(command, capture_output=True, env=env, cwd=cwd, timeout=timeout)
    policy = oracle_cache.Policy(threads=1, never=WHY)
    done = oracle_cache.run(command, env=env, cwd=cwd, policy=policy, timeout=timeout, runner=SUITE)
    return argparse.Namespace(
        returncode=done.returncode, stdout=done.stdout_bytes, stderr=done.stderr_bytes
    )


def available() -> str:
    """Why the program cannot run here, or nothing."""
    ws = workspace()
    if ws is None or not (ws / PROGRAM / "bin/dcm2niix").is_file():
        return "dcm2niix v1.0.20241211 is not on this machine (scripts/build_dcm2niix_codecs_oracle.sh)"
    return ""


def settings(scratch: Path, *, fix: bool = False) -> argparse.Namespace:
    """What the tools take from their command lines."""
    python = f"{sys.executable} -P -m larmorx dcm2niix"
    return argparse.Namespace(
        oracle=workspace() / PROGRAM,
        command=python,
        port=Path(),
        fix=fix,
        listed=fix,  # (larmorx takes them by name by default: DCM-44)
        threads=1,
        scratch=scratch,
        room=tool("compare_series").Room(int(4e9)),
    )


def series(
    folder: Path, options: str, scratch: Path, modes: tuple[str, ...], count: Counter
) -> list[str]:
    """A folder through both programs; what is wrong."""
    wrong = []
    for mode in modes:
        args = settings(scratch, fix=mode == "fix")
        made, different, unset, notes = tool("compare_series").compare(folder, options, args)
        count["runs"] += 1
        count["files"] += made
        if any("the program crashed" in x for x in unset):
            count["the program crashed"] += 1
            continue
        if unset and mode == "reproduce":
            count["hang on memory it never set"] += 1
        if different and mode == "fix":
            count["corrected"] += 1
            if any(re.search(r"DCM-\d+", x) for x in notes):
                continue
        wrong += [f"{mode}: {folder.name} {options}: {x}" for x in different[:2]]
    return wrong


def made_folders(at: Path, seed: int, count: int) -> list[Path]:
    """Folders of made series: a third plain, a third with more told, a third of those told damaged."""
    make = tool("made_series")
    out = []
    for i in range(count):
        folder = at / f"{i:03d}"
        make.folder(folder, i, seed, clean=False, told=i % 3 > 0)
        if i % 3 == 2:
            make.damage(folder, random.Random(seed * 1000 + i))
        out.append(folder)
    return out


def placed(folders: list[Path], scratch: Path, count: Counter) -> list[str]:
    """Where the slices of PAR files and the frames of ECAT files stand by default, against their own words."""
    check = tool("check_foreign")
    args = settings(scratch, fix=True)
    args.program = args.verbose = False
    wrong = []
    for folder in folders:
        for path in sorted(p for p in folder.iterdir() if p.is_file()):
            one = check.par if path.suffix.lower() == ".par" else check.ecat
            if path.suffix.lower() == ".rec":
                continue
            wrong += [f"{folder.name}/{path.name}: {x}" for x in one(path, args, count)[:2]]
    return wrong


def foreign(at: Path, seed: int, folders: int, count: Counter) -> list[str]:
    """Folders of made PAR/REC and ECAT files."""
    make = tool("made_foreign")
    patience = tool("compare_series").PATIENCE
    before, patience[0] = patience[0], 15  # (some files keep the program going for ever)
    wrong, clean = [], []
    try:
        for i in range(folders):
            folder = at / f"{i:03d}"
            make.folder(folder, i, seed, clean=i % 3 == 0)
            if i % 3 == 0:
                clean.append(folder)
            if i % 3 == 2:
                make.damage(folder, random.Random(seed * 1000 + i))
            options = OTHER[i % len(OTHER)]
            wrong += series(folder, options, at, ("reproduce", "fix"), count)
    finally:
        patience[0] = before
    return wrong + placed(clean, at, count)


def codecs(at: Path, seed: int, folders: int, count: Counter) -> list[str]:
    """Made series in JPEG 2000 and JPEG-LS."""
    make = tool("made_codecs")
    wrong = []
    for i in range(folders):
        make.folder(at / f"{i:03d}", i, seed)
        wrong += series(at / f"{i:03d}", "-b y -v 1", at, ("reproduce",), count)
    found, more = make.judged(at, settings(at).command.split(), at)
    count["series with their own voxels"] += found["right"]
    return wrong + more


def calls(at: Path, seed: int, count: int) -> tuple[list[str], Counter]:
    """Random calls of the command, by both."""
    command = tool("compare_command")
    data = made_folders(at / "data", seed, 6)
    rng = random.Random(seed)
    args = settings(at)
    wrong, how = [], Counter()
    for _ in range(count):
        given, own = command.call(rng, data)
        kind, what, _, _ = command.judge(given, own, data, args)
        how[kind] += 1
        if kind == "different":
            wrong.append(f"{' '.join(given)} [{own!r}]: {what}")
    return wrong, how


def functions(folders: list[Path], scratch: Path, count: Counter) -> list[str]:
    """``lx.dcm2niix`` against the command."""
    check = tool("check_python")
    wrong = []
    for folder in folders:
        for given, options in check.SETS:
            for mode in ("fix", "reproduce"):
                images, found = check.one(folder, given, options, mode, scratch)
                count["runs"] += 1
                count["images"] += images
                wrong += [f"{mode}: {folder.name} {given}: {x}" for x in found[:2]]
    return wrong


def report(checks: CheckList, name: str, wrong: list[str], count: Counter) -> None:
    checks(name, not wrong, metric="count", value=len(wrong), threshold=0, detail=" | ".join(wrong[:6])[:1500])  # fmt: skip
    for what, n in count.items():
        checks(what, True, metric="count", value=n)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if isinstance(
        case.payload, dict
    ):  # one of random testing's (validation/difftest/cases/dcm2niix/)
        from larmorx_validation.difftest.tools import dcm2niix as drawn

        return drawn.run(case, checks)
    kind, *what = case.payload
    count: Counter = Counter()
    with tempfile.TemporaryDirectory(prefix="lx-dcm2niix-") as name:
        at = Path(name).resolve()
        if kind == "public":
            folder = workspace() / what[0]
            if not folder.is_dir():
                raise Outcome(SKIPPED, f"{folder.name} is not here (fetch_dcm_qa.py)")
            wrong = []
            for options in OPTIONS:
                wrong += series(folder, options, at, ("reproduce", "fix"), count)
            wrong += functions([folder], at, count)
            report(checks, "files and lines", wrong, count)
        elif kind == "made":
            wrong = []
            for i, folder in enumerate(made_folders(at / "made", *what)):
                options = MADE[i % len(MADE)]
                wrong += series(folder, options, at, ("reproduce", "fix"), count)
            report(checks, "files and lines", wrong, count)
        elif kind == "samples":
            source = workspace() / what[0]
            if not source.is_dir():
                raise Outcome(SKIPPED, "nibabel's own files are not here")
            folders = tool("made_foreign").samples(source, at / "samples")
            wrong = []
            for options in OTHER[:3]:
                for folder in folders:
                    wrong += series(folder, options, at, ("reproduce", "fix"), count)
            wrong += placed(folders, at, count)
            report(checks, "files, lines and places", wrong, count)
        elif kind in ("foreign", "codecs"):
            wrong = (foreign if kind == "foreign" else codecs)(at / "made", *what, count)
            report(checks, "files, lines and places", wrong, count)
        elif kind == "command":
            wrong, how = calls(at, *what)
            report(checks, "calls that differ", wrong, how)
        else:
            wrong = functions(made_folders(at / "made", *what), at, count)
            report(checks, "the function and the command", wrong, count)


def cases(tier: str) -> list[Case]:
    """The cases of a tier; none where the program is not here."""
    if (ws := workspace()) is None or available():
        return []
    out = []
    for place, kind in ((PUBLIC, ""), (UNPACKED, "-unpacked")):
        here = sorted(p.name for p in (ws / place).iterdir()) if (ws / place).is_dir() else []
        for name in here:
            if not in_tier("smoke" if not kind and name in SMALL else "standard", tier):
                continue
            what = f"the public set {name}{', unpacked' if kind else ''}, {len(OPTIONS)} sets of options, both modes, and `lx.dcm2niix`"
            out.append(Case(f"public-{name}{kind}", "public", what, ("public", f"{place}/{name}")))
    if in_tier("smoke", tier):
        what = "nibabel's 32 PAR files, three sets of options, both modes, every slice's place"
        out.append(Case("samples-nibabel", "samples", what, ("samples", SAMPLES)))
    for at in ("smoke", "standard"):
        if not in_tier(at, tier):
            continue
        (n, folders), (m, given) = FOLDERS[at], CALLS[at]
        first = 1 if at == "smoke" else 101
        for seed in range(first, first + n):
            what = f"{folders} folders of made series (seed {seed}), both modes"
            out.append(Case(f"made-{seed}", "made", what, ("made", 7_000 + seed, folders)))
        for seed in range(first, first + m):
            what = f"{given} calls with random arguments (seed {seed})"
            out.append(Case(f"command-{seed}", "command", what, ("command", 8_000 + seed, given)))
        for kind, tiers, what in (
            (
                "foreign",
                FOREIGN,
                "folders of made PAR/REC and ECAT 7 files (seed {}), both modes, every slice's place",
            ),
            (
                "codecs",
                CODECS,
                "made series in JPEG 2000 and JPEG-LS (seed {}), their voxels known",
            ),
        ):
            n, folders_ = tiers[at]
            for seed in range(first, first + n):
                its = f"{folders_} {what.format(seed)}"
                out.append(Case(f"{kind}-{seed}", kind, its, (kind, 6_000 + seed, folders_)))
        what = f"`lx.dcm2niix` on {folders // 5} folders of made series, three sets of options, both modes"
        out.append(
            Case(f"function-{at}", "function", what, ("function", 9_000 + first, folders // 5))
        )
    return out


def highlights(results) -> list[str]:
    total: dict[str, Counter] = {}
    for r in results:
        count = total.setdefault(r.category, Counter())
        for c in r.checks:
            if c.passed and c.metric == "count" and c.threshold is None:
                count[c.name] += int(c.value or 0)

    def told(kind: str, *names: str) -> str:
        return ", ".join(f"{total[kind][n]:,} {n}" for n in names if total.get(kind, {}).get(n))

    out = []
    if "public" in total:
        out.append(
            f"**The public validation sets:** {told('public', 'runs', 'files', 'images', 'the program crashed', 'hang on memory it never set')}"
            f" (`images`: of `lx.dcm2niix`, against the command's files); by default {total['public']['corrected']:,} runs differ, each with its defect named."
        )
    if "made" in total:
        out.append(
            f"**Folders of made series:** {told('made', 'runs', 'files', 'the program crashed', 'hang on memory it never set')}; by default {total['made']['corrected']:,} runs differ, each with its defect named."
        )
    for kind, name in (
        ("samples", "nibabel's PAR files of Philips scanners"),
        ("foreign", "Folders of made PAR/REC and ECAT 7 files"),
    ):
        if kind in total:
            out.append(
                f"**{name}:** {told(kind, 'runs', 'files', 'the program crashed', 'hang on memory it never set')}; by default {told(kind, 'slices', 'slices at their place', 'frames')} (each against its own line in the file)."
            )
    if "codecs" in total:
        out.append(
            f"**JPEG 2000 and JPEG-LS:** {told('codecs', 'runs', 'files', 'series with their own voxels')}."
        )
    if "command" in total:
        c = total["command"]
        out.append(
            f"**Calls with random arguments:** {sum(c.values()):,}: {c['same']:,} the same exit status, lines and files, {c['crashed']:,} where the program crashes, {c['never set']:,} whose answer hangs on memory it never set."
        )
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="dcm2niix: DICOM files to images",
        tool="`larmorx dcm2niix` and `lx.dcm2niix` (the port, crates/larmorx-dcm2niix)",
        reference="dcm2niix v1.0.20241211, built from its own release with JPEG 2000 and JPEG-LS (scripts/build_dcm2niix_codecs_oracle.sh), run beside larmorx on the same folder",
        thresholds=[
            (
                "exit status, every line printed, every byte of the files",
                "identical with `reproduce`",
            ),
            ("the default", "identical, or the defect named"),
            (
                "`lx.dcm2niix`",
                "its files the command's; its images in memory those files as `lx.load` and nibabel read them",
            ),
        ],
        cases=cases,
        run_case=run_case,
        packages=("nibabel",),
        notes="Counted apart, never as the same: runs in which the program crashes, and answers that hang on memory it never set (told by a second run with other memory). "
        "More was compared with the crate's own tools, FreeSurfer 8.2.0's library included: `docs/dcm2niix.md`.",
        highlights=highlights,
    )
