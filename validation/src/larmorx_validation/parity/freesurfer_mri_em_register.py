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
    an atlas of 64³ voxels and small heads of plain arithmetic, 53 sets of options: the transform, the log and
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


#: A line of the option sets' output that FreeSurfer fills from memory it never set.
FROM_MEMORY = {
    "rh": (
        re.compile(r"resetting wm mean\[0\]: +\d+ -->"),
        "FS-1385: the white matter mean printed before it is reset, a value FreeSurfer never set",
    ),
}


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


def larmorx(args: list[str], cwd: Path, *, mode: str = "fix", threads: int = 2) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    env = [*_tool().official_env(threads, cwd).items(), ("LARMORX_UPSTREAM_DEFECTS", mode)]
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
    argv = [*small.CASES[name].split(), "a.gca", "o.lta"]
    try:
        for d in folders:
            shutil.rmtree(d, ignore_errors=True)
            small.inputs(d)
        theirs, mine = folders
        done = oracle_cache.run([TOOL, *argv], env=tool.official_env(1, theirs), cwd=theirs, outputs=[theirs],
                                policy=tool.policy(1), timeout=3600, runner="fs-em-register-small")  # fmt: skip
        memory = FROM_MEMORY.get(name)
        for mode in ("reproduce", "fix"):
            shutil.rmtree(mine)
            small.inputs(mine)
            code, out, err = larmorx(argv, mine, mode=mode)
            a = small.read(theirs, done)
            b = small.read(mine, subprocess.CompletedProcess([], code, out, err))
            checks(
                f"{mode}: exit status",
                a["status"] == b["status"],
                detail=f"{a['status']} / {b['status']}",
            )
            if memory and mode == "fix":
                for texts in (a, b):
                    texts["output"] = memory[0].sub("resetting wm mean", texts["output"])
            for key in ("transform", "log", "output"):
                _equal(checks, f"{mode}: the {key}", a[key].splitlines(), b[key].splitlines())
            checks(f"{mode}: standard error", a["errors"] == b["errors"], detail=b["errors"][:200])
        if memory:
            raise Outcome(EXPECTED, memory[1])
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
    for name, _ in tool.cli_cases(folder):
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
