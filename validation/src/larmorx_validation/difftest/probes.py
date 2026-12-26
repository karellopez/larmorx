# SPDX-License-Identifier: Apache-2.0
"""Random testing of FreeSurfer's programs from their black-box probes: a probe that draws its own calls
(:attr:`larmorx_validation.freesurfer.blackbox.Probe.drawn`) becomes a tool of this package with one line,
:func:`probe_tool`.

A FreeSurfer program's probe (``validation/investigations/freesurfer-<program>-probe/compare.py``) already
holds what a descriptor needs: the inputs it makes, a generator of random calls, what to mask, what the
official program is never given. The bridge adds the rest:

- **the recipe**: the seed of the call (from which the probe's generator gives its words, its environment and
  what it changes in the inputs, the same on any machine) and the words themselves, which shrinking makes
  fewer;
- **the run**: a copy of the probe's inputs for each side; FreeSurfer's program; then the candidate with each
  mode, one thread;
- **the checks**, one per thing that can differ, so a difference has a name: ``reproduce: exit status``,
  ``reproduce: stdout``, ``reproduce: files left``, ``reproduce: file lh.out``, ...; by default the same,
  where a difference without a notice fails (``fix, without a notice: ...``) and one with a notice is what
  a correction is for (the case then passes and says which defects). A notice where nothing differs is the
  verdict *notice* (``D13 fix pass``, as for every tool). A call both programs refuse alike agrees;
- **what FreeSurfer's memory held**: a defect named while reproducing that is in
  :data:`larmorx_validation.difftest.runner.UNDEFINED_DEFECTS` makes the verdict *undefined*;
- **shrinking**: an option with its values taken away, one at a time.

The inputs are made once and shared by the workers
(``<workspace>/oracles/inputs/difftest-probes/<program>-<probe's hash>/``); a case's folder is beside them, so a
finding's official run is stored in the oracle-output cache and replays. Open to FreeSurfer clean-room
implementers, as the driver is: it runs programs and reads none.
"""

from __future__ import annotations

import dataclasses
import hashlib
import importlib.util
import os
import re
import shutil
import sys
import tempfile
from collections.abc import Callable, Iterator, Sequence
from pathlib import Path

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, deep, required
from larmorx_validation.freesurfer import blackbox
from larmorx_validation.freesurfer_unit import FS_HOME
from larmorx_validation.oracle_cache.store import workspace

REPO = Path(__file__).resolve().parents[4]
#: An option word (a number may be negative).
OPTION = re.compile(r"--?[A-Za-z?]")
DEFECT = re.compile(r"[A-Z]+-\d+")


def load(folder: str, attribute: str = "PROBE") -> blackbox.Probe:
    """The probe of ``validation/investigations/<folder>/compare.py``."""
    return getattr(_module(folder), attribute)


def _module(folder: str):
    name = "_larmorx_probe_" + re.sub(r"\W", "_", folder)
    if name not in sys.modules:
        path = REPO / "validation" / "investigations" / folder / "compare.py"
        spec = importlib.util.spec_from_file_location(name, path)
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        try:
            spec.loader.exec_module(module)
        except BaseException:
            del sys.modules[name]
            raise
    return sys.modules[name]


def replica(program: str) -> Callable[[str], list[str]]:
    """The command of ``larmorx-freesurfer``'s ``program`` in a mode: ``LARMORX_FREESURFER_BIN``, else this
    checkout's release build."""

    def command(mode: str) -> list[str]:
        return [str(replica_binary()), "--n-threads", "1", "--upstream-defects", mode, "freesurfer", program]  # fmt: skip

    return command


def replica_binary() -> Path:
    built = REPO / "crates-freesurfer/target/release/larmorx-freesurfer"
    return Path(os.environ.get("LARMORX_FREESURFER_BIN") or built)


def _made(probe: blackbox.Probe, folder: str, kind: str, ws: Path) -> Path:
    """The probe's inputs ``kind``, made once (by whichever worker comes first)."""
    path = REPO / "validation" / "investigations" / folder / "compare.py"
    sha = hashlib.sha256(path.read_bytes()).hexdigest()[:12]
    base = ws / "oracles/inputs/difftest-probes" / f"{probe.program}-{sha}"
    made = base / kind
    if not made.is_dir():
        base.mkdir(parents=True, exist_ok=True)
        part = Path(tempfile.mkdtemp(prefix=f"making-{kind}-", dir=base))
        try:
            probe.inputs[kind](ws, part)
            part.chmod(0o755)
            part.rename(made)
        except OSError:
            if not made.is_dir():
                raise
        finally:
            shutil.rmtree(part, ignore_errors=True)
    return made


def _shrink(recipe: dict) -> Iterator[dict]:
    """The call with an option less: the word with everything up to the next option, then with fewer of the
    words after it (what it takes is the program's to know: a call that shows the difference stays)."""
    words = arguments(recipe)
    at = [i for i, w in enumerate(words) if OPTION.match(w)]
    ends = [*at[1:], len(words)] if at else []
    for i, end in zip(reversed(at), reversed(ends), strict=True):
        for stop in range(end, i, -1):
            r = deep(recipe)
            r["groups"] = [required("words", *words[:i], *words[stop:])]
            yield r


def probe_tool(
    program: str,
    folder: str,
    *,
    name: str = "",
    attribute: str = "PROBE",
    implementation: str = "replica",
    command: Callable[[str], list[str]] | None = None,
    modes: Sequence[str] = ("reproduce", "fix"),
    timeout: float = 900.0,
    weight: float = 1.0,
    needs: Sequence[str] = (),
    notes: str = "",
) -> Tool:
    """The tool of a program whose probe draws calls.

    ``folder``: the probe's, under ``validation/investigations/``; ``attribute``: the probe's name in its
    ``compare.py``. ``command``: the candidate's command line for a mode (default: the replica's,
    :func:`replica`); a clean room gives its own, with ``implementation="clean-room"``. ``modes``: those
    compared. ``needs``: paths in the workspace without which the tool cannot run here. ``timeout``: seconds
    for a case (FreeSurfer's run and one for each mode)."""
    command = command or replica(program)

    def probe() -> blackbox.Probe:
        return load(folder, attribute)

    def draw(d: gen.Draw) -> dict:
        seed = d.seed()
        case = blackbox.random_case(probe(), seed)
        words = [str(w) for w in case.words]
        options = {w for w in words if OPTION.match(w)}
        return {
            "groups": [required("words", *words)],
            "options": sorted(options | {f"environment {k}" for k in case.env}),
            "extra": {"seed": seed},
        }

    def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
        from larmorx_validation.difftest.tools import _ants
        from larmorx_validation.parity.harness import Case

        payload = {"recipe": recipe, **kw}
        return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip

    def run(case, checks) -> None:
        compare(probe(), folder, command, modes, timeout, case, checks)

    def unavailable() -> str:
        ws = workspace()
        if ws is None or not (ws / FS_HOME).is_dir():
            return "FreeSurfer 8.2.0 is not on this machine"
        if missing := [n for n in needs if not (ws / n).exists()]:
            return f"{missing[0]} is not in the workspace"
        binary = Path(command("fix")[0])
        if not binary.is_file() and shutil.which(str(binary)) is None:
            return f"{binary} is not built"
        return ""

    return Tool(
        name=name or f"freesurfer-{program.replace('_', '-')}",
        title=f"{program} ({'replica' if implementation == 'replica' else 'clean room'})",
        suite="freesurfer-probes",
        implementations=(implementation,),
        draw=draw,
        case=case,
        run=lambda impl: run,
        exact=lambda impl: False,
        exact_checks=(),
        shrink=_shrink,
        # (a case is a run of each side; a case's own time is a little more than their sum)
        timeout=timeout,
        weight=weight,
        unavailable=unavailable,
        family="freesurfer",
        notes=notes,
    )


def compare(
    probe, folder: str, command, modes: Sequence[str], timeout: float, case, checks
) -> None:
    """One recipe: FreeSurfer's program, then the candidate in each of ``modes``, judged."""
    from larmorx_validation.difftest import runner
    from larmorx_validation.parity.harness import BOTH_ERROR, EXPECTED, Outcome

    ws = workspace()
    recipe = case.payload["recipe"]
    drawn = blackbox.random_case(probe, recipe["extra"]["seed"])
    drawn = dataclasses.replace(drawn, words=arguments(recipe))
    inputs = _made(probe, folder, drawn.inputs, ws)
    root = Path(tempfile.mkdtemp(prefix="case-", dir=inputs.parent))
    try:
        got = {}
        for side in ("fs", *modes):
            candidate = command(side) if side != "fs" else None
            # (FreeSurfer's program may never end, where it reads freed memory: larmorx's still has its time)
            limit = timeout if side != "fs" else timeout / 2
            got[side] = blackbox.run_side(probe, drawn, candidate, inputs, root, ws, limit)
        corrected: list[str] = []
        for mode in modes:
            # (a line of larmorx's own without a defect's ID is no correction)
            notes = [n for n in got[mode][3] if DEFECT.fullmatch(n)]
            found = blackbox.differences(drawn, mode, got["fs"], got[mode], probe)
            if mode == "reproduce":
                runner.note_defects(*notes)
                for what, detail in found:
                    checks(f"reproduce: {what}", False, detail=detail)
                checks("reproduce: FreeSurfer's", not found)
            elif found and notes:
                corrected += notes
            elif found:
                for what, detail in found:
                    checks(f"fix, without a notice: {what}", False, detail=detail)
            elif notes:
                named = ", ".join(dict.fromkeys(notes))
                checks("D13 fix pass", False, detail=f"{named}: no values changed")
            else:
                checks("fix: FreeSurfer's", True)
    finally:
        shutil.rmtree(root, ignore_errors=True)
    if any(not c.passed for c in checks.checks):
        return
    if corrected:
        raise Outcome(EXPECTED, f"corrected: {', '.join(dict.fromkeys(corrected))}")
    code, _, err = got["fs"][:3]
    if code != 0:
        raise Outcome(BOTH_ERROR, f"exit {code}: {(err.splitlines() or ['no message'])[-1][:200]}")
    if case.payload.get("expect") == "divergence":
        raise Outcome(EXPECTED, case.payload.get("reason", ""))


__all__ = ["compare", "load", "probe_tool", "replica", "replica_binary"]
