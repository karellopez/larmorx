# SPDX-License-Identifier: Apache-2.0
"""``mri_em_register``'s clean room (crate larmorx-fs-atlas, ``src/em``, a program-level clean room
written from ``specs/freesurfer-mri-em-register.md``) against FreeSurfer 8.2.0's program.

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The heads and
FreeSurfer's runs on them are the open tool's
(``validation/investigations/freesurfer-mri-em-register-compare/emreg.py``), the small atlas and its
option sets ``validation/investigations/freesurfer-cleanroom-emreg/small.py``'s. The clean room runs
through ``larmorx._core.freesurfer_run``, the code of ``larmorx freesurfer mri_em_register`` and of
``lx.freesurfer.mri_em_register``.

The spec's rule (§6.3) allows a clean room FreeSurfer's own spread; this one gives FreeSurfer's
transform to the last digit, so the cases ask for that.

``head``
    recon-all's two calls on each of the six recorded heads, on the recorded input and on six copies
    with voxels moved by one unit (84 runs): the transform's file, and the output line by line;
``options``
    an atlas of 64³ voxels and small heads of plain arithmetic, every option of the program (185 command lines): the transform, the log and
    the output;
``command``
    25 short command lines (the spec's §6.7): the messages, the failures, the exit statuses, in both
    modes of the defects;
``threads``
    the same files at 1, 2, 3 and 8 threads, and the Python function's numbers.
"""

from __future__ import annotations

import importlib.util
import re
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_words
from larmorx_validation.parity.harness import (
    EXPECTED,
    SKIPPED,
    Case,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-mri-em-register-clean-room"
INVESTIGATIONS = Path(__file__).resolve().parents[3] / "investigations"
SMOKE_HEAD = "ds000005-sub-01"
TOOL = "mri_em_register"
REALISATIONS = ("recorded", "p1", "p2", "p3", "p4", "p5", "p6")
#: The option sets of the smoke tier: one of each kind of code.
SMOKE_OPTIONS = (
    "plain",
    "mask",
    "skull",
    "float",
    "s",
    "scales-2",
    "rigid",
    "novar",
    "t",
    "l",
    "lh",
    "lscale",
    "blur",
)

CORRECTED = "FS-01: no NUL byte after an error's text"
#: What larmorx prints otherwise than FreeSurfer in both modes, by case (the defects of the spec's §8).
ALWAYS = {
    "clamp-missing-value": "FS-1375: an option without its value ends the program with a message; FreeSurfer crashes",
    "t-missing-value": "FS-1375: an option without its file ends the program with a message; FreeSurfer crashes",
    "t-ras2ras": "FS-1381: the refused transform's type; FreeSurfer prints part of a memory address",
}
#: ... in the corrected mode only.
BY_DEFAULT = {
    "mask-missing-value": "FS-1375: an option without its file ends the program with a message; FreeSurfer goes on with (null)",
}


#: An option set whose output differs in both modes: the library ends the fit's window with the histogram. FreeSurfer's
#: answer to it is the same in every run, whatever its memory holds: ``reproduce`` is not FreeSurfer's here.
CUT = {
    "two-robust": "FS-1721: the robust fit's window ends with the histogram, with `reproduce` too; FreeSurfer's reaches past it"
}
#: The option sets whose result larmorx corrects by default, and why; in ``reproduce`` they are FreeSurfer's too.
#: Those that end otherwise: ``ENDS``.
T2 = "FS-615: a T2 mask without a segmentation; FreeSurfer crashes"
SEVERAL = "FS-1450: the whole covariances of several inputs; FreeSurfer leaves half of each at 0"
CLOSE = "FS-335: samples nearer to one another than the atlas's points; FreeSurfer crashes"
BESIDE = "FS-1445: an atlas without neighbour statistics brought to the input's sequences; FreeSurfer crashes"
EXVIVO = "FS-1441, FS-1442: the ex vivo means from the registration's own places; FreeSurfer's from the start's, or a crash"
TIFF = "FS-874: the TIFF images' sample format"
CORRECTIONS = {
    "spacing-1": CLOSE, "rigid-scales-4": CLOSE,
    "rh": "FS-1385: the white matter mean printed before it is reset, a value FreeSurfer never set",
    "d-r-float": "FS-301: a volume of reals moved; FreeSurfer writes bytes among them",
    "r-short": "FS-301: a volume of 16 bits turned; FreeSurfer writes bytes among them",
    "samples": "FS-1387: each pass's samples written; FreeSurfer crashes before the first",
    "norm-odd": "FS-1388: a normalised volume of odd extent; FreeSurfer reads outside its field and crashes here",
    "baby-two": "FS-336: a tissue rescaled in an atlas of several inputs; FreeSurfer writes past an array and is stopped",
    "renormalize-bad": "FS-1384: a line without two numbers ends the program; FreeSurfer goes on with the line before",
    "example-few": "FS-333: a label of a few voxels left out; FreeSurfer takes the sum of its intensities",
    "amask-float": "FS-334: the neighbours in a T2 mask made from reals; FreeSurfer reads their bytes",
    "t2mask": T2, "t2mask-low": T2,
    "t2mask-missing": "FS-1380: the T2 volume's name in its message; FreeSurfer prints the mask's",
    "two": SEVERAL, "two-clamp": SEVERAL, "two-mask": SEVERAL, "two-files": SEVERAL, "two-norm": SEVERAL,
    "two-noiscale": SEVERAL, "parameters-two": SEVERAL, "flash-atlas-two": SEVERAL, "flash-atlas-nomap": SEVERAL,
    "frames-two": "FS-337: every input moved; FreeSurfer empties all but the first",
    "parameters-no-beside": BESIDE, "flash-atlas-no-beside": BESIDE,
    "exvivo": EXVIVO, "exvivo-aligned": EXVIVO, "exvivo-aligned-t": EXVIVO, "exvivo-beside": EXVIVO, "exvivo-t": EXVIVO,
    "exvivo-two": "FS-336: a tissue rescaled in an atlas of several inputs; FreeSurfer writes past an array and is stopped",
    "name-100": "FS-1374: an output's name of 100 characters; FreeSurfer is stopped at once",
    "contrast": "FS-1383: a clear error; FreeSurfer says the same and crashes",
    **{f"w{k}": TIFF for k in ("", "-3", "-negative", "-insert", "-t", "-lh", "-two", "-cropped", "-long")},
}  # fmt: skip
#: The default's exit status in the cases above where it is not 0.
ENDS = {"renormalize-bad": 1, "contrast": 1, "t2mask-missing": 255}


def _module(name: str, *path: str) -> ModuleType:
    key = f"_{name}_for_{TOOL}"
    if key not in sys.modules:
        spec = importlib.util.spec_from_file_location(key, INVESTIGATIONS.joinpath(*path))
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    return sys.modules[key]


def _tool() -> ModuleType:
    """The open comparison tool."""
    return _module("emreg", "freesurfer-mri-em-register-compare", "emreg.py")


def _small() -> ModuleType:
    """The small atlas, its heads and option sets."""
    return _module("small", "freesurfer-cleanroom-emreg", "small.py")


def work() -> Path:
    root = workspace()
    assert root is not None
    return root / "oracles" / "inputs" / SUITE


def available() -> str:
    """Why the suite cannot run here, or an empty text."""
    try:
        from larmorx import _core
    except ImportError:
        return "larmorx is not built"
    if not hasattr(_core, "freesurfer_run"):
        return "larmorx._core.freesurfer_run is not built"
    root = workspace()
    if root is None or not (root / "oracles" / "freesurfer-8.2.0" / "runs").is_dir():
        return "FreeSurfer 8.2.0's recordings are not on this machine"
    return ""


def larmorx(args: list[str], cwd: Path, *, mode: str = "fix", threads: int = 2, variables: dict[str, str] | None = None) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    env = [*(_tool().official_env(threads, cwd) | (variables or {})).items(), ("LARMORX_UPSTREAM_DEFECTS", mode)]  # fmt: skip
    return _core.freesurfer_run(TOOL, args, env, str(cwd))


def _transform(path: Path) -> list[str]:
    """A transform file's lines but its comments (the name as given, the user and the date)."""
    if not path.is_file():
        return []
    return [s for s in path.read_text().splitlines() if not s.startswith("# ")]


def _equal(checks: CheckList, what: str, a: list[str], b: list[str]) -> None:
    n = sum(x != y for x, y in zip(a, b, strict=False)) + abs(len(a) - len(b))
    first = next((f"{x!r} / {y!r}" for x, y in zip(a, b, strict=False) if x != y), "")
    checks(f"{what}: FreeSurfer's, line by line", bool(a) and n == 0,
           detail=f"{n} of {len(a)} lines differ: {first[:300]}" if n else f"{len(a)} lines")  # fmt: skip


# ----------------------------------------------------------------------------------- the heads


#: The line search's reason for stopping in the alignment whose result the program discards (FS-1371).
REASON = re.compile(r"INFO= *\d")


def run_head(case: Case, checks: CheckList) -> None:
    tool, small = _tool(), _small()
    head, call, realisation = case.payload
    ref, log = tool.reference(head, call, realisation)
    if not ref.is_file():
        raise Outcome(SKIPPED, "FreeSurfer's run is not here (emreg.py runs)")
    src = tool.subject_mri(head) if realisation == "recorded" else tool.work(head, realisation, call)  # fmt: skip
    folder = work() / "head" / case.id
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "transforms").mkdir(parents=True)
    try:
        for name in tool.CALLS[call]["files"]:
            shutil.copyfile(src / name, folder / name)
        code, out, err = larmorx(tool.fill(tool.CALLS[call]["args"], call), folder)
        checks("exit status 0", code == 0, detail=(out + err)[-300:])
        mine = folder / tool.CALLS[call]["out"]
        _equal(checks, "the transform's file", _transform(ref), _transform(mine))
        # (recon-all's log has a blank line before the program's own first)
        texts = [REASON.sub("INFO", small.masked(t.lstrip("\n"))).splitlines() for t in (log, out)]
        _equal(checks, "the output", *texts)
        points, sizes = tool.brain_points(head)
        d = tool.displacement(tool.read_lta(ref), tool.read_lta(mine), points, sizes)
        checks("displacement in the brain, largest (mm)", d["max"] < 1e-9, metric="max",
               value=float(f"{d['max']:.2g}"), threshold=1e-9)  # fmt: skip
        if realisation == "recorded":
            code, out, err = larmorx(
                tool.fill(tool.CALLS[call]["args"], call), folder, mode="reproduce"
            )
            _equal(checks, "the transform's file (reproduce)", _transform(ref), _transform(mine))
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the options


def run_options(case: Case, checks: CheckList) -> None:
    tool, small, name = _tool(), _small(), case.payload
    folders = [work() / "options" / f"{name}-{who}" for who in ("freesurfer", "larmorx")]
    variables, argv = small.arguments(name)
    why = CORRECTIONS.get(name)
    try:
        theirs, mine = folders
        given = small.folder(theirs, argv)
        freesurfer_words.refuse(argv)
        done = oracle_cache.run([TOOL, *argv], env=tool.official_env(1, theirs) | variables, cwd=theirs,
                                outputs=[theirs], policy=tool.policy(1), timeout=3600,
                                runner="fs-em-register-small")  # fmt: skip
        a = small.read(theirs, done, given, argv[-1])
        for mode in ("reproduce", "fix"):
            small.folder(mine, argv)
            code, out, err = larmorx(argv, mine, mode=mode, variables=variables)
            # some messages name the run's folder (a volume that cannot be written: only when larmorx runs
            # in another program's process, which holds the folder apart)
            err = err.replace(f"mghWrite({mine}/", "mghWrite(")
            out, err = (t.replace(str(mine), str(theirs)) for t in (out, err))
            b = small.read(mine, subprocess.CompletedProcess([], code, out, err), given, argv[-1])
            if why and mode == "fix":
                ends = ENDS.get(name, 0)
                checks(f"fix: exit status {ends}", code == ends, detail=f"{code}: {err[-200:]}")
                checks("fix: what is corrected is told", freesurfer_words.explained(err, why),
                       detail=", ".join(freesurfer_words.told(err)))  # fmt: skip
                continue
            off = small.differences(a, b, corrected=mode == "fix")
            if cut := CUT.get(name):
                told = freesurfer_words.explained(err, cut)
                checks(f"{mode}: only the output differs, and why is told", off == ["output"] and told,
                       detail=f"{', '.join(off)}; {', '.join(freesurfer_words.told(err))}")  # fmt: skip
                continue
            checks(
                f"{mode}: the exit status, the transform, the log, both streams and every other file",
                not off,
                detail=", ".join(off)[:300],
            )
        why = why or CUT.get(name)
        if why:
            raise Outcome(EXPECTED, why)
    finally:
        for d in folders:
            shutil.rmtree(d, ignore_errors=True)


# ----------------------------------------------------------------------------------- the command line


def run_command(case: Case, checks: CheckList) -> None:
    tool, small, name = _tool(), _small(), case.payload
    folder = work() / "command" / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    try:
        shutil.copyfile(tool.subject_mri(SMOKE_HEAD) / "nu.mgz", folder / "nu.mgz")
        argv = dict(tool.cli_cases(folder))[name]
        freesurfer_words.refuse(argv)
        done = oracle_cache.run(
            [TOOL, *argv],
            env=tool.official_env(1, folder),
            cwd=folder,
            outputs=[folder],
            policy=tool.policy(1),
            timeout=600,
            runner="fs-em-register-cli",
        )
        official = (done.returncode, small.masked(done.stdout), small.masked(done.stderr))

        def answer(mode: str) -> tuple[int, str, str]:
            code, out, err = larmorx(argv, folder, mode=mode, threads=1)
            return code, small.masked(out), small.masked(err)

        same = answer("reproduce") == official
        checks("reproduce: exit status, standard output and error", same or name in ALWAYS,
               detail="" if same else f"expected ({ALWAYS.get(name)})")  # fmt: skip
        reason = ALWAYS.get(name) or BY_DEFAULT.get(name)
        nul = "\0" in official[1] + official[2]
        fixed = answer("fix") == (official[0], *(t.replace("\0", "") for t in official[1:]))
        checks("fix: the same without the NUL byte" if nul else "fix: exit status, standard output and error",
               fixed or reason is not None, detail="" if fixed else f"expected ({reason})")  # fmt: skip
        if reason or nul:
            raise Outcome(EXPECTED, reason or CORRECTED)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the threads


def run_threads(case: Case, checks: CheckList) -> None:
    import larmorx as lx

    small = _small()
    folder = work() / "threads"
    shutil.rmtree(folder, ignore_errors=True)
    small.inputs(folder)
    argv = ["-steps", "3", "-skull", "h.mgh", "a.gca", "o.lta"]
    try:
        first: list | None = None
        for n in (1, 2, 3, 8):
            (folder / "o.log").unlink(missing_ok=True)
            code, out, _ = larmorx(argv, folder, threads=n)
            got = [_transform(folder / "o.lta"), (folder / "o.log").read_text(), small.masked(out)]
            first = first or got
            checks(f"{n} thread(s): the same files and messages", code == 0 and got == first)
        r = lx.freesurfer.mri_em_register(
            folder / "h.mgh", folder / "a.gca", skull=True, angle_steps=3, n_threads=4
        )
        want = _tool().read_lta(folder / "o.lta").astype(np.float32)
        checks("lx.freesurfer.mri_em_register: the same transform", np.array_equal(r.matrix, want))
    finally:
        shutil.rmtree(folder, ignore_errors=True)


RUN = {
    "head": run_head,
    "options": run_options,
    "command": run_command,
    "threads": run_threads,
}


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    tool, small = _tool(), _small()
    out = []

    def add(name: str, category: str, what: str, payload: object, smoke: bool) -> None:
        if in_tier("smoke" if smoke else "standard", tier):
            out.append(Case(name, category, what, payload))

    for head in tool.HEADS:
        for call, what in (("skull", "the whole head, the atlas with a skull"), ("brain", "the brain")):  # fmt: skip
            for r in REALISATIONS:
                text = "the recorded input" if r == "recorded" else f"voxels moved by one unit ({r})"  # fmt: skip
                add(f"{head}-{call}-{r}", "head", f"recon-all's call on {what}, {text}", (head, call, r),
                    head == SMOKE_HEAD and r == "recorded")  # fmt: skip
    for name, case in small.CASES.items():
        add(f"options-{name}", "options", f"`{case}`", name, name in SMOKE_OPTIONS)
    folder = work() / "command"
    folder.mkdir(parents=True, exist_ok=True)
    for name, words in tool.cli_cases(folder):
        if freesurfer_words.watching(words):
            continue
        add(name, "command", f"specs/freesurfer-mri-em-register.md §6.7: {name}", name, True)
    add("threads", "threads", "1, 2, 3 and 8 threads; the Python function", None, True)
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_em_register: the clean room",
        tool="larmorx freesurfer mri_em_register (the clean room, crates/larmorx-fs-atlas)",
        reference="FreeSurfer 8.2.0's mri_em_register, on the same input (oracle cache)",
        thresholds=[
            ("the transform's file", "FreeSurfer's, every digit (but the line with the user and the date)"),
            ("the output and the log", "FreeSurfer's, line by line, but for times, memory and thread counts"),
            ("the command line", "FreeSurfer's exit status and output, bytes (with --upstream-defects reproduce)"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="A program-level clean room, which the specification's rule (`specs/freesurfer-mri-em-register.md` "
        "§6.3) would judge against FreeSurfer's own spread (its transform moves by 1.3 mm on average when the "
        "input's voxels change by one unit); it follows FreeSurfer's search and rounding closely enough that every "
        "digit can be asked for. In the trial (tag em40, 84 runs: six heads, both calls, seven inputs) every transform file is "
        "FreeSurfer's but for its comment lines, so the rule's last item, the labels made from the transforms, is met by "
        "identity: the programs after it are FreeSurfer's own and read nothing else (the two chains of hours were not run). How: `validation/investigations/freesurfer-cleanroom-emreg/README.md`. The replica "
        "will be in `larmorx-freesurfer`.",
        packages=("nibabel",),
    )  # fmt: skip


__all__ = ["available", "cases", "run_case", "suite"]
