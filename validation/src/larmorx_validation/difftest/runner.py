# SPDX-License-Identifier: Apache-2.0
"""Running random cases: one case in a worker, a night of them across tools.

A **case** (:func:`run_case`) is drawn from (tool, seed, case number), run through the tool's
parity runner for each implementation, judged (:func:`~larmorx_validation.difftest.core.judge`)
and, where it differs, re-run with CORE-MATH preloaded into the original (the ANTs programs
whose suite compares only with ANTs as built) and shrunk
(:mod:`~larmorx_validation.difftest.shrink`). It runs in a worker process of its own process
group, with one thread for the original and larmorx (``--threads``), so a hung program is
stopped by killing the group.

**The oracle cache** (``docs/validation/difftest.md``): random cases run the originals with the
cache off (``LARMORX_ORACLE_CACHE_MODE=off``: nothing is read or stored), so random inputs
never make it grow; a case that differs is run once more, shrunk, with the cache on, so its
reproducer's original runs are stored and replay exactly (the parity suites then find them).
A part's short trial may run them with the cache in ``use`` mode instead
(``LARMORX_DIFFTEST_CACHE_MODE=use``, :func:`explore_mode`): its original runs are stored, and
its replays and re-checks are served from the cache (every FSL run of a part through the cache,
2026-11-03).

**A night** (:func:`night`): tools take turns by their weight until the time budget is spent,
``--jobs`` cases at a time; each case's line goes to ``results.jsonl`` as it ends, each
difference to ``findings/<tool>/``, and ``report.md`` and ``summary.json`` are written at the
end (:mod:`~larmorx_validation.difftest.report`).

**Limits** (:mod:`~larmorx_validation.difftest.limits`): a night runs in a memory box, and each
worker, with every process it starts, in a control group of its own with a hard memory limit and
no swap; a run the kernel stops for memory is the verdict ``memory`` ("the original ... exceeds
3 GiB", "larmorx exceeds 3 GiB"), and the night goes on. Each run has its alarm and each case its
deadline (``timeout``).
"""

from __future__ import annotations

import contextlib
import io
import json
import multiprocessing
import os
import re
import signal
import sys
import tempfile
import time
import traceback
from multiprocessing.connection import Connection, wait
from pathlib import Path

from larmorx_validation import address_space
from larmorx_validation.difftest import core, gen, inputs, limits, tools
from larmorx_validation.difftest.core import DIFFER, EXPLAINED, NOTICE, SKIP, Judgement
from larmorx_validation.parity import harness

TIMEOUT = "timeout"
#: A run the kernel stopped because it exceeded its memory limit (:mod:`limits`).
MEMORY = limits.MEMORY
#: A case predicted over the case's memory limit: not compared; larmorx's default stopped at
#: once with its guard's error (ANTS-162, AFNI-75), the prediction recorded (``sizing``).
GUARD = "guard"
#: How many cases with the same difference (tool, implementation, failed checks) are shrunk in a
#: night; later ones are counted and kept unshrunk (shrinking is the night's costliest part).
SHRINKS_PER_SIGNATURE = 2
#: Shrinks per tool and implementation in a night: past them, a new difference of the same
#: implementation is counted and kept unshrunk (a clean-room original whose differences vary in
#: their checks from case to case would otherwise spend the night shrinking).
SHRINKS_PER_IMPLEMENTATION = 8


#: The share of a tool's time limit counted for a case until it reports.
RESERVED = 0.05


class CaseTimeout(BaseException):
    """A case ran past its time (raised by an alarm; not an ``Exception``, so the parity
    harness does not turn it into a failed check)."""


def _alarm(signum, frame):
    raise CaseTimeout()


# ------------------------------------------------------------------------------------------------
# One case, in this process


def limit_threads(threads: int) -> None:
    """The suites' thread counts for larmorx and the originals, at ``threads`` (random cases
    compare at one thread; the thread bands stay the parity suites' job)."""
    from larmorx_validation.parity import (
        afni_replica,
        ants_ai,
        ants_atropos,
        ants_programs,
        ants_registration,
        ants_threaded,
        mri_hmc,
    )

    ants_programs.THREADS = threads
    ants_threaded.LX_THREADS = threads
    ants_registration.LX_THREADS = threads
    ants_ai.LX_THREADS = threads
    ants_atropos.LX_THREADS = threads
    mri_hmc.LX_THREADS = threads
    os.environ["ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS"] = str(threads)
    os.environ["OMP_NUM_THREADS"] = str(threads)
    os.environ["LARMORX_PARITY_BAND_THREADS"] = ""
    _ = afni_replica


UNDEFINED = "undefined"
#: Defects whose original result depends on memory it never wrote (or on the clock): the oracle
#: cache's list, and the class (a) reads beyond a buffer the register names. When larmorx names
#: one while reproducing the original, the values are not comparable (the parity suites'
#: ``undefined_values``): the verdict is ``undefined``.
UNDEFINED_DEFECTS: dict[str, str] = {
    "ANTS-07": "a smaller second image is read beyond its voxels (memory)",
    "ANTS-19": "FillHoles reads outside the image (memory)",
    "ANTS-55": "antsAI reads a translation grid past the end of its extents (memory)",
    "ANTS-63": "the VTK reader's labels are uninitialised memory",
    "ANTS-77": "a B-spline mesh read past the end of its list (garbage indices)",
    "ITK-25": "the manifold Parzen windows read past the end of their neighbours (memory)",
    "SCI-01": "map_coordinates reads outside the array for huge or NaN coordinates (memory)",
    "AFNI-04": "a shift beyond the series reads past it (memory)",
    "ANTS-163": "a mask of another size is read outside its buffer (memory)",
    "ITK-98": "B-spline interpolation on a short axis reads outside the coefficients (memory)",
    "ITK-99": "a sampled metric writes a derivative past the end of its array (memory)",
    "FSL-51": "betsurf's profile searches read past their samples (memory)",
    "FSL-53": "betsurf uses the matrix entries it could not read (memory)",
    "FSL-55": "the 98th percentile's selection over NaNs runs outside its vector (memory)",
    "FSL-268": "prelude's percentile sort over NaN magnitudes runs outside its values (memory)",
    "FSL-269": "prelude's sort of slice differences over NaN phases runs outside them (memory)",
    # FreeSurfer's programs (difftest/probes.py): a line for each defect whose original output is memory's
    "FS-22": "a histogram's bin outside its arrays is read (memory)",
    "FS-52": "a voxel outside a volume is read (memory)",
    "FS-53": "a frame outside a volume is read or written (memory)",
    "FS-615": "a T2 mask without a segmentation: a crash at the first bright voxel",
    "FS-343": "mri_ca_register -INSERT after -GSMOOTH writes past a point's classes and aborts (memory)",
    "FS-340": "mris_ca_label -aseg reads voxels outside the segmentation's volume (memory)",
    "FS-1462": "mri_ca_normalize counts intensities past its histogram's end (memory)",
    "FS-1463": "mri_ca_normalize reads a histogram without a peak before its first bin (memory)",
    "FS-1467": "mri_ca_normalize -long with a label of 1000 or more writes past its tables (memory)",
    "FS-1472": "mri_ca_normalize with several inputs copies means past the class's (memory)",
    "FS-1474": "mri_ca_normalize reads the environment for an option's missing values (memory)",
    "FS-1477": "mri_ca_normalize -renorm with a bad first line uses numbers never set (memory)",
    "FS-1676": "a matrix that cannot be inverted: the file's name in the message is what memory held",
    # wb_command's commands (difftest/tools/workbench.py)
    "WB-15": "the normal beyond an open surface's border edge is what memory held",
    "WB-21": "-match-maps without -column takes a map before the first one (memory)",
    "WB-22": "a map that the region of bad vertices does not have is read from memory",
    "WB-24": "a thickness for fewer vertices is read past its end (memory)",
    # (DICOM series, freesurfer-dicom-series-probe)
    "DCM-11": "a GE table position that no element told (memory)",
    "DCM-12": "a name of 65 characters or more without its end (memory)",
    "DCM-13": "a header value at the end of a piece of the file (memory)",
    "DCM-14": "more than 1,024 times (memory)",
    "DCM-17": "ICE dimensions of a single item: a crash",
    "DCM-18": "a frame's scale and echo time that were never set (memory)",
    "DCM-19": "a Siemens image header read past its end (memory)",
    "DCM-20": "an orientation told again with fewer than six numbers (memory)",
    "DCM-21": "slice times that were never set (memory)",
    "DCM-22": "a Siemens header's number without an end mark (memory)",
    "DCM-26": "a compressed file of several frames decoded in part (memory)",
    "DCM-30": "a JPEG image that is not what its header says (memory)",
    "DCM-31": "a damaged lossless JPEG image read past its data (memory)",
    "DCM-34": "run lengths that end too soon, or decode to too much (memory)",
    "DCM-38": "the scales of a series of colour images (memory)",
    "DCM-39": "a file of several mosaics, or of one with too few pixels (memory)",
    "DCM-41": "a pixel spacing of one number (memory)",
    "DCM-43": "a sort of more slices than there are files (memory)",
    "DCM-46": "a division by 0: a crash",
    "DCM-51": "files with fewer volumes than the first one, read past their end (memory)",
    "DCM-62": "a study date or time that is no number: a crash",
    "DCM-69": "a sidecar with text that was never set (memory)",
    "DCM-73": "an acceleration between slices that was never set (memory)",
    "DCM-130": "a diffusion series whose first file lies nowhere (memory)",
    "FS-2019": "a DICOM file with fewer pixels than its size says, read past its end (memory)",
    "FS-2103": "an image of a DICOM series written after it was freed (memory)",
    "FS-2123": "slices past the last scale factor (memory)",
    "FS-441": "the tags of a volume without frames (memory)",
    "FS-2125": "the older DICOM loader's sorting time (memory never written)",
    "FS-2126": "the oldest DICOM loader's place of a file that does not tell it (memory never written)",
    "FS-2144": "the older DICOM loaders' directions of a file that does not tell them (another file's, or memory)",
    "FS-2139": "the older DICOM loader's b-value and field of view (memory never written)",
}

#: A refusal that names its defect (``... an error (ANTS-160)``): larmorx refuses a class (a)
#: case in both modes, so no notice names it while reproducing.
_REFUSAL = re.compile(r"\(([A-Z]+-\d+)\)")

#: The D13 notices larmorx's in-process runs printed in ``reproduce`` mode during a case.
_NOTICES: list[str] = []


def note_defects(*ids: str) -> None:
    """Defects a suite saw larmorx name while reproducing the original in a program of its own
    (a replica's refusal of a class (a) case, ``larmorx-nc``): judged as the notices of
    larmorx's in-process runs are (:func:`_watch_notices`)."""
    _NOTICES.extend(ids)


class _Copy(io.StringIO):
    """Standard error that keeps what passes through it."""

    def __init__(self, stream) -> None:
        super().__init__()
        self.stream = stream

    def write(self, text: str) -> int:
        self.stream.write(text)
        return super().write(text)

    def flush(self) -> None:
        self.stream.flush()


@contextlib.contextmanager
def _copied_stderr():
    with contextlib.redirect_stderr(_Copy(sys.stderr)) as copy:
        yield copy


def _watch_notices() -> None:
    """Wraps ``larmorx._core.cli_main`` (every suite's in-process larmorx run goes through it) so
    the defects larmorx names while reproducing the original are known to the verdict: a
    defect whose original result depends on memory it never wrote or on the clock
    (:data:`~larmorx_validation.oracle_cache.policy.VARYING_DEFECTS`) makes the values
    incomparable, as the parity suites' ``undefined_values`` says."""
    from larmorx import _core

    if getattr(_core.cli_main, "_difftest", False):
        return
    original = _core.cli_main

    def cli_main(*args, **kw):
        # With ``stream`` (the console script's way) the output goes to ``sys.stderr`` while the
        # program runs, and the strings returned are empty: a copy is kept.
        with _copied_stderr() as copy:
            code, out, err = original(*args, **kw)
        err = f"{err}{copy.getvalue()}"
        if os.environ.get("LARMORX_UPSTREAM_DEFECTS") == "reproduce":
            from larmorx_validation.parity.defects import notices_in

            # Reads of another image's voxels that all lie in its memory are defined: compared.
            defined = [n for n in err.splitlines() if "; 0 of these reads lie beyond" not in n]
            _NOTICES.extend(notices_in("\n".join(defined)))
            # A class (a) case larmorx refuses in both modes names its defect in the error.
            if code != 0:
                _NOTICES.extend(_REFUSAL.findall(err))
        return code, out, err

    cli_main._difftest = True
    _core.cli_main = cli_main


def execute(
    tool: core.Tool, recipe: dict, impl: str, *, timeout: float | None = None, **case_kw
) -> tuple[Judgement, float, harness.CaseResult | None]:
    """Runs one implementation of ``recipe`` through its parity runner and judges it."""
    from larmorx_validation.oracle_cache.policy import VARYING_DEFECTS

    undefined_defects = {**VARYING_DEFECTS, **UNDEFINED_DEFECTS}
    _watch_notices()
    _NOTICES.clear()
    case = tool.case(recipe, impl, **case_kw)
    suite = harness.Suite(
        name=f"difftest-{tool.name}",
        title=tool.title,
        tool=tool.title,
        reference="",
        thresholds=[],
        cases=lambda tier: [],
        run_case=tool.run(impl),
    )
    start = time.monotonic()
    limit = int(max(1, round(timeout if timeout is not None else tool.timeout)))
    # A heavy case's runs of the original may take its whole limit (the suites' own is 30 min).
    previous_run_timeout = os.environ.get("LARMORX_PARITY_RUN_TIMEOUT")
    os.environ["LARMORX_PARITY_RUN_TIMEOUT"] = str(limit)
    leaf = limits.current()
    oom_before = leaf.oom_kills() if leaf else 0
    limits.clear()
    previous = signal.signal(signal.SIGALRM, _alarm)
    signal.alarm(limit)
    try:
        result = harness.run_one(suite, case)
    except CaseTimeout:
        if leaf is not None:
            leaf.stop_others()  # an original's own children, orphaned by the alarm
        return (
            Judgement(TIMEOUT, ("timeout",), f"no result within {limit} s"),
            time.monotonic() - start,
            None,
        )
    except BaseException as e:
        if type(e).__name__ != "PanicException":
            raise
        return (
            Judgement(DIFFER, ("larmorx panicked",), f"PanicException: {e}"[:600], "fail"),
            time.monotonic() - start,
            None,
        )
    finally:
        signal.alarm(0)
        if previous_run_timeout is None:
            os.environ.pop("LARMORX_PARITY_RUN_TIMEOUT", None)
        else:
            os.environ["LARMORX_PARITY_RUN_TIMEOUT"] = previous_run_timeout
        signal.signal(signal.SIGALRM, previous)
        inputs.release(f"run/{gen.digest(recipe['inputs'])}")
    if leaf is not None and leaf.oom_kills() > oom_before:
        # A process of this run (the original, or a larmorx program run apart) was stopped by
        # the memory limit; this process, and so larmorx running in it, survived.
        who = limits.culprit()
        return (
            memory_judgement(who, leaf.limit, "the kernel stopped it (no swap)"),
            time.monotonic() - start,
            result,
        )
    j = core.judge(tool, impl, result)
    # The defects larmorx named while reproducing, and those the descriptor knows the drawn
    # case meets (``extra["undefined"]``: e.g. a clock-seeded sampling, ANTS-82).
    named = {*_NOTICES, *recipe.get("extra", {}).get("undefined", ())}
    varying = sorted({n for n in named if n in undefined_defects})
    if j.verdict == DIFFER and varying:
        j = Judgement(
            UNDEFINED,
            tuple(f"undefined: {n}" for n in varying),
            f"{', '.join(varying)}: {undefined_defects[varying[0]]}; {j.detail}",
            j.status,
            j.checks,
        )
    return j, time.monotonic() - start, result


def memory_judgement(who: str, limit: int, how: str) -> Judgement:
    """The verdict of a run stopped by the memory limit: ``who`` (``larmorx``, ``the original
    N4BiasFieldCorrection``) exceeds ``limit`` bytes."""
    side = "larmorx" if who == "larmorx" else "original"
    return Judgement(
        MEMORY,
        (f"{side} exceeds the memory limit",),
        f"{limits.exceeded(who, limit)}: {how}",
        MEMORY,
    )


@contextlib.contextmanager
def _correctly_rounded():
    from larmorx_validation.parity.ants_programs import crmath_preload

    lib = crmath_preload()
    saved = os.environ.get("LD_PRELOAD")
    if lib is not None:
        os.environ["LD_PRELOAD"] = str(lib)
    try:
        yield lib is not None
    finally:
        if saved is None:
            os.environ.pop("LD_PRELOAD", None)
        else:
            os.environ["LD_PRELOAD"] = saved


#: The cache's mode for random cases: ``off`` (the default) or ``use`` (module docstring).
ENV_EXPLORE = "LARMORX_DIFFTEST_CACHE_MODE"


def explore_mode() -> str:
    """The oracle cache's mode for random cases: ``LARMORX_DIFFTEST_CACHE_MODE``, ``off`` by
    default (random inputs never make the cache grow), ``use`` for a part's short trial."""
    mode = os.environ.get(ENV_EXPLORE) or "off"
    if mode not in ("off", "use"):
        raise ValueError(f"{ENV_EXPLORE} must be 'off' or 'use', not {mode!r}")
    return mode


@contextlib.contextmanager
def cache_mode(mode: str):
    from larmorx_validation import oracle_cache

    with oracle_cache.using(mode):
        yield


def judge_once(
    tool: core.Tool,
    recipe: dict,
    impl: str,
    explore_mode: str = "off",
    timeout: float | None = None,
    case_kw: dict | None = None,
) -> Judgement:
    """The verdict of ``recipe`` (CORE-MATH's explanation included), as shrinking needs it;
    ``timeout``: seconds for each run (default: the tool's); ``case_kw``: the suite case's
    own fields (a permanent case's expectation)."""
    with cache_mode(explore_mode):
        j, _, _ = execute(tool, recipe, impl, timeout=timeout, **(case_kw or {}))
        if j.verdict == DIFFER and tool.crash_kw and _original_crashed(j):
            # The original crashed or aborted: compared the suite's way for such a run.
            j2, _, _ = execute(tool, recipe, impl, **tool.crash_kw)
            if j2.verdict != DIFFER or set(j2.signature) != set(j.signature):
                j = j2
        if j.verdict == DIFFER and tool.crmath_retry:
            with _correctly_rounded() as ok:
                if ok:
                    j2, _, _ = execute(tool, recipe, impl)
                    if j2.verdict == core.AGREE:
                        return Judgement(
                            EXPLAINED,
                            j.signature,
                            "identical with CORE-MATH preloaded into the original: " + j.detail,
                            j.status,
                            j.checks,
                        )
    return j


#: The original crashed: ANTs' exit statuses and signals, AFNI's crash banner ("Fatal Signal
#: 11 (SIGSEGV) received": 3dvolreg's AFNI-89 and AFNI-97, since 2026-11-06).
_CRASHED = re.compile(
    r"ANTs (?:exit )?-\d+\b|ANTs killed by signal|ANTs \(?signal|by signal \d+|ANTs crash"
    r"|Fatal Signal \d+"
)


def _original_crashed(j: Judgement) -> bool:
    return bool(_CRASHED.search(j.detail)) or any(
        _CRASHED.search(str(c.get("detail", ""))) for c in j.checks if not c.get("passed")
    )


def run_case(
    tool_name: str,
    seed: str,
    n: int,
    *,
    shrink: bool = True,
    shrink_budget: float = 600.0,
    recipe: dict | None = None,
    store_findings: bool = True,
    shrunk_enough: list | None = None,
    timeout: float | None = None,
) -> dict:
    """Case ``n`` of ``tool_name`` for ``seed``: every implementation, judged; differences
    shrunk. Returns the case's line for ``results.jsonl`` (with the findings' details).
    ``timeout``: each run's seconds (``--case --case-timeout``; the tool's own by default)."""
    from larmorx_validation.difftest import shrink as shrinking

    tool = tools.get(tool_name)
    start = time.monotonic()
    line: dict = {"tool": tool_name, "seed": seed, "n": n}
    try:
        recipe = recipe or core.make_recipe(tool, seed, n)
    except Exception:
        line.update(verdict="draw-error", detail=traceback.format_exc(limit=4)[-800:])
        return line
    line["recipe_id"] = core.recipe_id(recipe)
    line["options"] = recipe["options"]
    line["features"] = recipe.get("features", {})
    line["impls"] = {}
    line["findings"] = []
    predicted = predict_case(tool_name, recipe)
    if predicted is not None:
        line["predicted"] = predicted
        for impl in tool.implementations:
            line["impls"][impl] = guard_case(tool, recipe, impl, predicted)
        line["seconds"] = round(time.monotonic() - start, 2)
        verdicts = [e["verdict"] for e in line["impls"].values()]
        line["verdict"] = next((v for v in (DIFFER, MEMORY, GUARD) if v in verdicts), GUARD)
        return line
    for impl in tool.implementations:
        j = judge_once(tool, recipe, impl, explore_mode=explore_mode(), timeout=timeout)
        entry: dict = {
            "verdict": j.verdict,
            "signature": list(j.signature),
            "detail": j.detail[:600],
            "status": j.status,
        }
        again = [impl, *sorted(j.signature)] in (shrunk_enough or []) or [impl] in (
            shrunk_enough or []
        )
        if j.verdict == MEMORY:
            line["findings"].append(
                {
                    "tool": tool_name,
                    "implementation": impl,
                    "seed": seed,
                    "n": n,
                    "signature": list(j.signature),
                    "detail": j.detail,
                    "checks": j.checks,
                    "recipe": recipe,
                    "shrunk": recipe,
                    "shrink_moves": [],
                    "shrink_runs": 0,
                    "not_shrunk": True,
                }
            )
        elif j.verdict == DIFFER and again:
            # This difference was shrunk often enough tonight: counted, its recipe kept, not shrunk.
            entry["not_shrunk"] = "shrunk often enough tonight"
            line["findings"].append(
                {
                    "tool": tool_name,
                    "implementation": impl,
                    "seed": seed,
                    "n": n,
                    "signature": list(j.signature),
                    "detail": j.detail,
                    "checks": j.checks,
                    "recipe": recipe,
                    "shrunk": recipe,
                    "shrink_moves": [],
                    "shrink_runs": 0,
                    "not_shrunk": True,
                }
            )
        elif j.verdict == DIFFER and shrink:

            def attempt(r: dict, impl: str = impl) -> Judgement:
                return judge_once(tool, r, impl, explore_mode=explore_mode(), timeout=timeout)

            small, kept, last, runs = shrinking.shrink(
                recipe, j.signature, attempt, budget_s=shrink_budget, extra=tool.shrink
            )
            finding = {
                "tool": tool_name,
                "implementation": impl,
                "seed": seed,
                "n": n,
                "signature": list(j.signature),
                "detail": j.detail,
                "checks": j.checks,
                "recipe": recipe,
                "shrunk": small,
                "shrink_moves": kept,
                "shrink_runs": runs,
                "shrunk_detail": (last.detail if last else j.detail),
                "shrunk_checks": (last.checks if last else j.checks),
            }
            if store_findings:
                # The shrunk reproducer's original runs go into the oracle cache, so it replays.
                with cache_mode("use"):
                    stored, _, _ = execute(tool, small, impl)
                finding["stored_verdict"] = stored.verdict
            line["findings"].append(finding)
            entry["shrunk_moves"] = len(kept)
        line["impls"][impl] = entry
    line["seconds"] = round(time.monotonic() - start, 2)
    verdicts = [e["verdict"] for e in line["impls"].values()]
    line["verdict"] = next(
        (v for v in (DIFFER, MEMORY, TIMEOUT, UNDEFINED, NOTICE, EXPLAINED, SKIP) if v in verdicts),
        core.AGREE,
    )
    return line


def case_limit() -> int:
    """The memory limit of a case here: this worker's leaf's, else :data:`limits.CASE_GIB`."""
    leaf = limits.current()
    return leaf.limit if leaf is not None else int(limits.CASE_GIB * limits.GIB)


def predict_case(tool_name: str, recipe: dict) -> dict | None:
    """The case's predicted need (``sizing``) when it exceeds the case's memory limit, else
    ``None`` (the case runs)."""
    from larmorx_validation.difftest import sizing

    p = sizing.predict(tool_name, recipe)
    if p is None:
        return None
    limit = case_limit() / limits.GIB
    if max(p["ants_gib"], p["larmorx_gib"]) <= limit:
        return None
    out = {
        "law": p["law"],
        "limit_gib": round(limit, 3),
        "ants_gib": round(p["ants_gib"], 4),
        "larmorx_gib": round(p["larmorx_gib"], 4),
    }
    for k in ("ants_hours", "larmorx_hours"):
        if k in p:
            out[k] = round(p[k], 4)
    return out


#: The implementations whose default checks a size before allocating it (ANTS-162, AFNI-75).
GUARDED = {
    "ants-n4": ("port",),
    "ants-resample-image": ("port",),
    "ants-resample-image-by-spacing": ("port",),
    # Both implementations since 2026-10-30 (the clean-room original's guard, specs/3dUnifize.md
    # §9.1).
    "afni-unifize": ("replica", "original"),
}


def guard_case(tool: core.Tool, recipe: dict, impl: str, predicted: dict) -> dict:
    """One implementation of a case predicted over the case's memory limit: not compared with
    the original (whose prediction is recorded, and which ``difftest --heavy`` runs later).
    Where larmorx's own need is over the limit too, its default runs alone with the limit as
    ``LARMORX_MEMORY_LIMIT`` and must stop at once with its guard's error (verdict ``guard``;
    a finding if it does not). Where it fits, or has no guard, nothing runs (``memory``)."""
    limit = case_limit()
    what = (
        f"predicted ({predicted['law']}): the original about {predicted['ants_gib']:.4g} GiB, "
        f"larmorx about {predicted['larmorx_gib']:.4g} GiB, over the case's limit of "
        f"{limits.gib(limit)}"
    )
    guarded = impl in GUARDED.get(tool.name, ())
    if not guarded or predicted["larmorx_gib"] <= limit / limits.GIB:
        why = (
            "larmorx's need fits; the original's does not"
            if guarded
            else "this implementation has no guard"
        )
        return {
            "verdict": MEMORY,
            "signature": ["predicted over the memory limit"],
            "detail": f"{what}; not run ({why}): queued for the heavy box",
            "status": MEMORY,
        }
    saved = os.environ.get("LARMORX_MEMORY_LIMIT")
    os.environ["LARMORX_MEMORY_LIMIT"] = str(limit)
    try:
        j, _, _ = execute(tool, recipe, impl, expect="guard")
    finally:
        if saved is None:
            os.environ.pop("LARMORX_MEMORY_LIMIT", None)
        else:
            os.environ["LARMORX_MEMORY_LIMIT"] = saved
    if j.verdict == core.AGREE:
        return {
            "verdict": GUARD,
            "signature": ["guard"],
            "detail": f"{what}; larmorx's default stopped at once with its guard's error",
            "status": GUARD,
        }
    return {
        "verdict": DIFFER,
        "signature": ["guard missing"],
        "detail": f"{what}; larmorx's default did not stop with its guard's error: {j.detail}"[
            :600
        ],
        "status": "fail",
    }


# ------------------------------------------------------------------------------------------------
# Crashes: a case that kills its process (larmorx aborting) runs in a child process of its own


CRASH = "crash"


def isolated_judge(
    tool_name: str, recipe: dict, impl: str, timeout: float, case_timeout: float | None = None
) -> Judgement:
    """The verdict of ``recipe`` judged in a child process; a child killed by a signal (an
    abort, a segmentation fault) is a difference with the signature ``crash``, one the memory
    limit stopped the verdict ``memory``. ``case_timeout``: each run's seconds in the child."""
    import subprocess
    import sys

    leaf = limits.current()
    oom_before = leaf.oom_kills() if leaf else 0
    with tempfile.TemporaryDirectory(prefix="lx-dt-crash-") as t:
        path = Path(t) / "recipe.json"
        path.write_text(json.dumps({"tool": tool_name, "recipe": recipe}), encoding="utf-8")
        env = {
            **os.environ,
            "LARMORX_ORACLE_CACHE_MODE": os.environ.get("LARMORX_ORACLE_CACHE_MODE", "off"),
        }
        try:
            p = subprocess.run(
                [
                    sys.executable,
                    "-m",
                    "larmorx_validation",
                    "difftest",
                    "--judge-recipe",
                    str(path),
                    "--impl",
                    impl,
                    *(["--case-timeout", str(case_timeout)] if case_timeout else []),
                ],
                capture_output=True,
                text=True,
                errors="replace",
                env=env,
                timeout=timeout,
                check=False,
            )
        except subprocess.TimeoutExpired:
            if leaf is not None:
                leaf.stop_others()  # what the killed child had started
            return Judgement(TIMEOUT, ("timeout",), f"no result within {timeout:.0f} s")
    if p.returncode == -signal.SIGKILL and leaf is not None and leaf.oom_kills() > oom_before:
        # The child itself was stopped: larmorx runs in it, and so does the comparison of the
        # outputs (both count toward the limit; the heavy run measures larmorx's own peak).
        return memory_judgement(
            "larmorx",
            leaf.limit,
            "the kernel stopped the process that runs larmorx and compares the outputs (both count)",
        )
    if p.returncode < 0 or not p.stdout.strip().startswith("{"):
        tail = " ".join(p.stderr.strip().splitlines()[-3:])[-400:]
        return Judgement(
            DIFFER,
            (CRASH,),
            f"the process ended by signal {-p.returncode}: {tail}"
            if p.returncode < 0
            else f"exit {p.returncode}: {tail}",
            "crash",
        )
    d = json.loads(p.stdout.strip().splitlines()[-1])
    return Judgement(
        d["verdict"], tuple(d["signature"]), d["detail"], d.get("status", ""), d.get("checks", [])
    )


def crash_case(tool_name: str, seed: str, n: int, *, shrink_budget: float = 600.0, **_) -> dict:
    """A case whose run killed its worker: each implementation judged in a child process, the
    crash shrunk the same way (each candidate in a child of its own)."""
    from larmorx_validation.difftest import shrink as shrinking

    tool = tools.get(tool_name)
    recipe = core.make_recipe(tool, seed, n)
    line: dict = {
        "tool": tool_name,
        "seed": seed,
        "n": n,
        "recipe_id": core.recipe_id(recipe),
        "options": recipe["options"],
        "features": recipe.get("features", {}),
        "impls": {},
        "findings": [],
        "isolated": True,
    }
    start = time.monotonic()
    for impl in tool.implementations:
        j = isolated_judge(tool_name, recipe, impl, tool.timeout * 2)
        line["impls"][impl] = {
            "verdict": j.verdict,
            "signature": list(j.signature),
            "detail": j.detail[:600],
            "status": j.status,
        }
        if j.verdict == MEMORY:
            line["findings"].append(
                {
                    "tool": tool_name,
                    "implementation": impl,
                    "seed": seed,
                    "n": n,
                    "signature": list(j.signature),
                    "detail": j.detail,
                    "checks": j.checks,
                    "recipe": recipe,
                    "shrunk": recipe,
                    "shrink_moves": [],
                    "shrink_runs": 0,
                    "not_shrunk": True,
                }
            )
        if j.verdict == DIFFER:

            def attempt(r: dict, impl: str = impl) -> Judgement:
                return isolated_judge(tool_name, r, impl, tool.timeout * 2)

            small, kept, last, runs = shrinking.shrink(
                recipe, j.signature, attempt, budget_s=shrink_budget, extra=tool.shrink
            )
            line["findings"].append(
                {
                    "tool": tool_name,
                    "implementation": impl,
                    "seed": seed,
                    "n": n,
                    "signature": list(j.signature),
                    "detail": j.detail,
                    "checks": j.checks,
                    "recipe": recipe,
                    "shrunk": small,
                    "shrink_moves": kept,
                    "shrink_runs": runs,
                    "shrunk_detail": last.detail if last else j.detail,
                    "shrunk_checks": last.checks if last else j.checks,
                }
            )
    line["seconds"] = round(time.monotonic() - start, 2)
    verdicts = [e["verdict"] for e in line["impls"].values()]
    line["verdict"] = (
        CRASH
        if any(e["signature"] == [CRASH] for e in line["impls"].values())
        else next(
            (
                v
                for v in (DIFFER, MEMORY, TIMEOUT, UNDEFINED, NOTICE, EXPLAINED, SKIP)
                if v in verdicts
            ),
            core.AGREE,
        )
    )
    return line


# ------------------------------------------------------------------------------------------------
# Workers


def _worker(conn: Connection, threads: int, leaf: limits.Leaf | None = None) -> None:
    os.setpgrp()
    if leaf is not None:
        # Before anything runs: every process this worker starts is held in its leaf.
        leaf.enter()
    limits.watch_exits()
    os.environ["LARMORX_ORACLE_CACHE_MODE"] = explore_mode()
    limit_threads(threads)
    while True:
        try:
            task = conn.recv()
        except EOFError:
            return
        if task is None:
            return
        try:
            kind = task.pop("kind", "case")
            line = crash_case(**task) if kind == CRASH else run_case(**task)
        except BaseException:
            line = {
                **{k: task.get(k) for k in ("tool_name", "seed", "n")},
                "verdict": "harness-error",
                "detail": traceback.format_exc(limit=6)[-1500:],
            }
        conn.send(line)


class Pool:
    """Worker processes, each in its own process group (and, with ``leaves``, its own memory
    limit); a task past its deadline kills its group (the worker and any original program it
    started) and a new worker takes its place, as after a worker the memory limit stopped."""

    def __init__(self, jobs: int, threads: int, leaves: list[limits.Leaf] | None = None):
        self.ctx = multiprocessing.get_context("spawn")
        self.threads = threads
        self.leaves = leaves or [None] * jobs
        self.workers: list[dict] = [self._start(k) for k in range(jobs)]

    def _start(self, slot: int) -> dict:
        parent, child = self.ctx.Pipe()
        leaf = self.leaves[slot]
        p = self.ctx.Process(target=_worker, args=(child, self.threads, leaf), daemon=True)
        p.start()
        child.close()
        return {
            "proc": p,
            "conn": parent,
            "task": None,
            "deadline": None,
            "started": None,
            "slot": slot,
            "oom": 0,
        }

    def idle(self) -> list[dict]:
        return [w for w in self.workers if w["task"] is None]

    def submit(self, w: dict, task: dict, deadline_s: float) -> None:
        w["task"], w["started"] = task, time.monotonic()
        w["deadline"] = w["started"] + deadline_s
        leaf = self.leaves[w["slot"]]
        w["oom"] = leaf.oom_kills() if leaf else 0
        w["conn"].send(dict(task))

    def busy(self) -> int:
        return sum(w["task"] is not None for w in self.workers)

    def collect(self, timeout: float = 5.0) -> list[tuple[dict, dict]]:
        """Finished (task, line) pairs; tasks past their deadline as timeouts."""
        out = []
        conns = [w["conn"] for w in self.workers if w["task"] is not None]
        ready = wait(conns, timeout=timeout) if conns else []
        for w in self.workers:
            if w["task"] is None:
                continue
            if w["conn"] in ready:
                task = w["task"]
                try:
                    line = w["conn"].recv()
                except (EOFError, OSError):
                    w["proc"].join(timeout=10)
                    code = w["proc"].exitcode
                    leaf = self.leaves[w["slot"]]
                    if leaf is not None and leaf.oom_kills() > w["oom"]:
                        line = {
                            "verdict": MEMORY,
                            "detail": f"{limits.exceeded('larmorx', leaf.limit)}: the kernel "
                            "stopped the worker running it (no swap)",
                            "isolate": True,
                        }
                    else:
                        line = {
                            "verdict": CRASH,
                            "detail": f"the worker died (exit code {code}): larmorx or the harness crashed",
                            "isolate": True,
                        }
                    self._replace(w)
                out.append((task, line))
                w["task"] = None
            elif time.monotonic() > w["deadline"]:
                task, started = w["task"], w["started"]
                self._replace(w)
                out.append(
                    (
                        task,
                        {
                            "verdict": TIMEOUT,
                            "detail": f"killed after {time.monotonic() - started:.0f} s",
                        },
                    )
                )
        return out

    def _replace(self, w: dict) -> None:
        with contextlib.suppress(ProcessLookupError, PermissionError):
            os.killpg(w["proc"].pid, signal.SIGKILL)
        w["proc"].join(timeout=10)
        leaf = self.leaves[w["slot"]]
        if leaf is not None:
            leaf.stop_others()  # the worker's runs in other process groups
        fresh = self._start(w["slot"])
        w.update(fresh)

    def close(self) -> None:
        for w in self.workers:
            with contextlib.suppress(OSError, BrokenPipeError):
                w["conn"].send(None)
        for w in self.workers:
            w["proc"].join(timeout=10)
            if w["proc"].is_alive():
                with contextlib.suppress(ProcessLookupError, PermissionError):
                    os.killpg(w["proc"].pid, signal.SIGKILL)


# ------------------------------------------------------------------------------------------------
# A night


def night(
    out: Path,
    *,
    tool_names: list[str],
    seed: str,
    budget_s: float,
    jobs: int,
    threads: int = 1,
    shrink_budget: float = 600.0,
    max_cases: int | None = None,
    memory_gib: float = limits.CASE_GIB,
    log=print,
) -> dict:
    """Runs random cases of ``tool_names`` for ``budget_s`` seconds, ``jobs`` at a time, into
    ``out`` (see the module's documentation). Returns the run's description."""
    from larmorx_validation.difftest import report

    leaves = None
    box = limits.MemoryBox.find()
    if memory_gib:
        if box is None:
            raise RuntimeError(
                "a night runs in a memory box: scripts/orchestration/boxed.sh <GiB> ... (or "
                "python -m larmorx_validation difftest, which boxes itself with systemd-run); "
                "--memory-gib 0 runs without limits"
            )
        box.nest()
        leaves = [box.leaf(f"worker-{k}", int(memory_gib * limits.GIB)) for k in range(jobs)]
    # the address-space limit of the originals (and of larmorx's in-process ANTs runs) follows the
    # case's memory limit: twice it, never below the measured 64 GiB (threads' and OpenMP's
    # stacks make the virtual size far larger than the resident one); an explicit
    # LARMORX_ADDRESS_SPACE_LIMIT is kept
    os.environ.setdefault(
        address_space.ENV, str(address_space.for_memory(int((memory_gib or 0) * limits.GIB)))
    )
    out.mkdir(parents=True, exist_ok=True)
    selected = []
    skipped = {}
    for name in tool_names:
        t = tools.get(name)
        why = t.unavailable()
        if why:
            skipped[name] = why
        else:
            selected.append(t)
    info = {
        "command": "python -m larmorx_validation difftest",
        "seed": seed,
        "budget_s": budget_s,
        "jobs": jobs,
        "threads": threads,
        "shrink_budget_s": shrink_budget,
        "memory": {
            "box": limits.gib(box.limit) if box else None,
            "case": limits.gib(int(memory_gib * limits.GIB)) if leaves else None,
        },
        "tools": [t.name for t in selected],
        "unavailable": skipped,
        "extreme_share": gen.EXTREME_SHARE,
        "started": time.strftime("%Y-%m-%dT%H:%M:%S"),
        "environment": _environment(),
    }
    (out / "run.json").write_text(json.dumps(info, indent=1), encoding="utf-8")
    results = (out / "results.jsonl").open("a", encoding="utf-8")
    spent = {t.name: 0.0 for t in selected}
    counts = {t.name: 0 for t in selected}
    next_n = {t.name: _resume(out, t.name) for t in selected}
    pool = Pool(jobs, threads, leaves)
    queued = {(h["tool"], h["seed"], h["n"]) for h in report.heavy(out)}
    crashes: list[dict] = []
    shrinks: dict[tuple, int] = {}
    started = time.monotonic()
    try:
        while True:
            elapsed = time.monotonic() - started
            open_tools = [t for t in selected if max_cases is None or counts[t.name] < max_cases]
            for w in pool.idle():
                if crashes:
                    task = crashes.pop(0)
                    ct = tools.get(task["tool_name"])
                    pool.submit(
                        w,
                        task,
                        deadline_s=ct.timeout * 4 * len(ct.implementations)
                        + shrink_budget * 2
                        + 300,
                    )
                    continue
                if elapsed >= budget_s or not open_tools:
                    break
                t = min(open_tools, key=lambda t: (spent[t.name] / t.weight, t.name))
                n = next_n[t.name]
                next_n[t.name] += 1
                counts[t.name] += 1
                spent[t.name] += t.timeout * RESERVED
                task = {
                    "tool_name": t.name,
                    "seed": seed,
                    "n": n,
                    "shrink_budget": shrink_budget,
                    "shrunk_enough": [
                        list(k[1:])
                        for k, c in shrinks.items()
                        if k[0] == t.name and c >= SHRINKS_PER_SIGNATURE
                    ]
                    + [
                        [impl]
                        for impl in t.implementations
                        if sum(c for k, c in shrinks.items() if k[:2] == (t.name, impl))
                        >= SHRINKS_PER_IMPLEMENTATION
                    ],
                }
                pool.submit(
                    w,
                    task,
                    deadline_s=t.timeout * len(t.implementations) * 3 + shrink_budget * 2 + 120,
                )
                open_tools = [
                    t for t in selected if max_cases is None or counts[t.name] < max_cases
                ]
            if pool.busy() == 0 and not crashes and (elapsed >= budget_s or not open_tools):
                break
            for task, line in pool.collect():
                line = {"tool": task["tool_name"], "seed": task["seed"], "n": task["n"], **line}
                if task.get("kind") != CRASH:
                    # (the case reports: its reservation back)
                    spent[line["tool"]] -= tools.get(line["tool"]).timeout * RESERVED
                spent[line["tool"]] += float(line.get("seconds") or 0.0)
                if line.get("verdict") == TIMEOUT and "seconds" not in line:
                    spent[line["tool"]] += tools.get(line["tool"]).timeout
                if line.pop("isolate", False) and task.get("kind") != CRASH:
                    # The worker died (a crash, or larmorx stopped by the memory limit): each
                    # implementation again in a child process of its own.
                    crashes.append(
                        {
                            "kind": CRASH,
                            "tool_name": task["tool_name"],
                            "seed": task["seed"],
                            "n": task["n"],
                            "shrink_budget": shrink_budget,
                        }
                    )
                if line.get("impls") and any(
                    e.get("verdict") in (MEMORY, GUARD) for e in line["impls"].values()
                ):
                    _queue_heavy(out, line, queued)
                findings = line.pop("findings", [])
                for f in findings:
                    if not f.get("not_shrunk"):
                        k = (f["tool"], f["implementation"], *sorted(f["signature"]))
                        shrinks[k] = shrinks.get(k, 0) + 1
                    path = _write_finding(out, f)
                    line.setdefault("finding_files", []).append(str(path.relative_to(out)))
                results.write(json.dumps(line, sort_keys=True) + "\n")
                results.flush()
                if line.get("verdict") not in (core.AGREE,):
                    log(
                        f"{line['tool']} #{line['n']}: {line.get('verdict')} {line.get('impls', '')}"[
                            :300
                        ]
                    )
    finally:
        pool.close()
        results.close()
        for leaf in leaves or ():
            info.setdefault("memory", {}).setdefault("peaks", []).append(
                None if leaf.peak() is None else limits.gib(leaf.peak())
            )
            leaf.remove()
    info["ended"] = time.strftime("%Y-%m-%dT%H:%M:%S")
    info["elapsed_s"] = round(time.monotonic() - started, 1)
    (out / "run.json").write_text(json.dumps(info, indent=1), encoding="utf-8")
    report.write(out)
    return info


def _queue_heavy(out: Path, line: dict, queued: set) -> None:
    """Adds a case that exceeded its memory limit to the night's heavy queue (``heavy.jsonl``):
    ``difftest --heavy`` runs it to its end later (user, 2026-10-25: heavy cases are run, not
    avoided)."""
    key = (line["tool"], line["seed"], line["n"])
    if key in queued:
        return
    queued.add(key)
    # The recipe itself, drawn by this night's generator: a later generator draws another case
    # from the same (tool, seed, n), and --heavy runs it later (night_recipe).
    recipe = core.make_recipe(tools.get(line["tool"]), line["seed"], line["n"])
    entry = {
        "tool": line["tool"],
        "seed": line["seed"],
        "n": line["n"],
        "recipe_id": line.get("recipe_id"),
        "recipe": recipe if core.recipe_id(recipe) == line.get("recipe_id") else None,
        "options": line.get("options", []),
        "detail": "; ".join(
            f"{impl}: {e.get('detail', '')}"
            for impl, e in line["impls"].items()
            if e.get("verdict") in (MEMORY, GUARD)
        ),
        "predicted": line.get("predicted"),
        "queued": time.strftime("%Y-%m-%dT%H:%M:%S"),
    }
    with (out / "heavy.jsonl").open("a", encoding="utf-8") as f:
        f.write(json.dumps(entry, sort_keys=True) + "\n")


def night_recipe(out: Path, h: dict) -> dict | None:
    """The recipe a queued case ``h`` ran with in the night ``out``: the queue line's own, else
    the night's finding of that case with the same recipe id, else the generator's draw when it
    still gives that id; ``None`` when none does. A seed and case number name a case only for the
    generator of the night's commit (``run.json``): the generator changes (2026-10-25: realistic
    cases and the extreme share), and every recipe of the first night's heavy queue is drawn
    differently since, while its findings keep each one whole."""
    want = h.get("recipe_id")
    if isinstance(h.get("recipe"), dict):
        return h["recipe"]
    d = out / "findings" / h["tool"]
    for p in sorted(d.glob(f"{h['seed']}-{int(h['n']):05d}-*.json")) if d.is_dir() else ():
        try:
            r = json.loads(p.read_text(encoding="utf-8")).get("recipe")
        except (OSError, ValueError):
            continue
        if isinstance(r, dict) and (want is None or core.recipe_id(r) == want):
            return r
    r = core.make_recipe(tools.get(h["tool"]), h["seed"], int(h["n"]), night_extreme_share(out))
    return r if want is None or core.recipe_id(r) == want else None


def night_extreme_share(out: Path) -> float:
    """The share of extreme cases the night in ``out`` drew (its ``run.json``; a night from before
    2026-11-02 names none and drew ``gen.EXTREME_SHARE_BEFORE_2026_11_02``)."""
    try:
        info = json.loads((out / "run.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        info = {}
    share = info.get("extreme_share")
    return gen.EXTREME_SHARE_BEFORE_2026_11_02 if share is None else float(share)


def run_heavy(
    out: Path,
    *,
    memory_gib: float = limits.HEAVY_GIB,
    swap_gib: float = limits.HEAVY_SWAP_GIB,
    hours: float = 2.0,
    only: set[str] | None = None,
    log=print,
) -> list[dict]:
    """Runs the heavy queue of the night in ``out`` (``heavy.jsonl``) to its end, one case at a
    time: each implementation in a child process of its own, in a leaf of ``memory_gib`` GiB and
    ``swap_gib`` GiB of swap, for at most ``hours`` each; the results go to
    ``heavy-results.jsonl`` with each run's peak memory. Cases with a result are skipped, and with
    ``only`` (``tool:seed:n``) every case not named; the queue runs in order of its predicted
    time (``heavy_queue``)."""
    from larmorx_validation.difftest import report

    box = limits.MemoryBox.find()
    if box is None:
        raise RuntimeError("difftest --heavy runs in a memory box (it makes one with systemd-run)")
    box.nest()
    limits.watch_exits()
    # larmorx's ANTS-162 guard plans for the heavy box (memory and swap), not the machine's
    # physical memory: what fits the box runs in both modes.
    os.environ["LARMORX_MEMORY_LIMIT"] = str(int((memory_gib + swap_gib) * limits.GIB))
    # and the address-space limit the originals run under fits it too (heavy cases run to their
    # end; an explicit LARMORX_ADDRESS_SPACE_LIMIT is kept)
    os.environ.setdefault(
        address_space.ENV, str(address_space.for_memory(int((memory_gib + swap_gib) * limits.GIB)))
    )
    done = []
    for k, h in enumerate(heavy_queue(out, only)):
        tool = tools.get(h["tool"])
        recipe = night_recipe(out, h)
        if recipe is None:
            skipped = {
                "tool": h["tool"],
                "seed": h["seed"],
                "n": h["n"],
                "recipe_id": h.get("recipe_id"),
                "impls": {},
                "verdict": SKIP,
                "detail": "the night kept no recipe of this case and the generator draws another "
                "one since: run it with the night's commit (run.json)",
            }
            with (out / "heavy-results.jsonl").open("a", encoding="utf-8") as f:
                f.write(json.dumps(skipped, sort_keys=True) + "\n")
            log(f"heavy {h['tool']}:{h['seed']}:{h['n']}: {skipped['detail']}")
            done.append(skipped)
            continue
        line: dict = {
            "tool": h["tool"],
            "seed": h["seed"],
            "n": h["n"],
            "recipe_id": core.recipe_id(recipe),
            "options": recipe["options"],
            "impls": {},
            "limit": f"{limits.gib(int(memory_gib * limits.GIB))} + "
            f"{limits.gib(int(swap_gib * limits.GIB))} swap",
        }
        start = time.monotonic()
        peaks = []
        for impl in tool.implementations:
            leaf = box.leaf(
                f"heavy-{k}-{impl}",
                int(memory_gib * limits.GIB),
                swap=int(swap_gib * limits.GIB),
            )
            leaf.enter()
            log(f"heavy {h['tool']}:{h['seed']}:{h['n']} ({impl}): running")
            t0 = time.monotonic()
            j = isolated_judge(
                h["tool"], recipe, impl, hours * 3600.0 * 2 + 600, case_timeout=hours * 3600.0
            )
            (box.root / "harness" / "cgroup.procs").write_text("0", encoding="ascii")
            peak = leaf.peak()
            leaf.remove()
            peaks.append(peak or 0)
            line["impls"][impl] = {
                "verdict": j.verdict,
                "signature": list(j.signature),
                "detail": j.detail[:600],
                "status": j.status,
                "peak": None if peak is None else limits.gib(peak),
                "seconds": round(time.monotonic() - t0, 1),
            }
            log(f"heavy {h['tool']}:{h['seed']}:{h['n']} ({impl}): {j.verdict} {j.detail[:200]}")
        verdicts = [e["verdict"] for e in line["impls"].values()]
        line["verdict"] = next(
            (
                v
                for v in (DIFFER, MEMORY, TIMEOUT, CRASH, UNDEFINED, NOTICE, EXPLAINED, SKIP)
                if v in verdicts
            ),
            core.AGREE,
        )
        line["peak"] = limits.gib(max(peaks)) if peaks else None
        line["seconds"] = round(time.monotonic() - start, 1)
        with (out / "heavy-results.jsonl").open("a", encoding="utf-8") as f:
            f.write(json.dumps(line, sort_keys=True) + "\n")
        done.append(line)
    report.write(out)
    return done


def heavy_queue(out: Path, only: set[str] | None = None) -> list[dict]:
    """The heavy cases of ``out`` still without a result (and named in ``only``, which also
    runs a named case again: "pending: larger machine", or any but "beyond ..."), the quickest
    first by their predicted hours (``heavy-prediction.json``, from ``heavy_predict.py``; a case
    without a prediction after those with one, in queue order)."""
    from larmorx_validation.difftest import report

    predicted: dict[str, float] = {}
    path = out / "heavy-prediction.json"
    if path.is_file():
        for row in json.loads(path.read_text(encoding="utf-8")):
            hours = (row.get("ants_hours") or 0.0) + 2 * (row.get("larmorx_hours") or 0.0)
            predicted[row["case"]] = hours if "ants_gib" in row else float("inf")
    rows = []
    for i, h in enumerate(report.heavy(out)):
        name = f"{h['tool']}:{h['seed']}:{h['n']}"
        if only is not None and name not in only:
            continue
        # A case with a result runs again only where it is named (a case recorded "pending:
        # larger machine" on that machine; any other after a fix of the harness, its new result
        # superseding the old), never one predicted beyond the heavy box ("beyond ...").
        verdict = str((h.get("result") or {}).get("verdict", ""))
        if h.get("result") and (only is None or verdict.startswith("beyond")):
            continue
        rows.append((predicted.get(name, float("inf")), i, h))
    return [h for _, _, h in sorted(rows, key=lambda r: (r[0], r[1]))]


def _resume(out: Path, tool: str) -> int:
    """The next case number of ``tool`` in a night that already ran some (a run resumed)."""
    path = out / "results.jsonl"
    if not path.is_file():
        return 0
    ns = [
        json.loads(ln).get("n", -1)
        for ln in path.read_text(encoding="utf-8").splitlines()
        if f'"tool": "{tool}"' in ln
    ]
    return max(ns, default=-1) + 1


def _write_finding(out: Path, f: dict) -> Path:
    d = out / "findings" / f["tool"]
    d.mkdir(parents=True, exist_ok=True)
    path = d / f"{f['seed']}-{f['n']:05d}-{f['implementation']}.json"
    path.write_text(json.dumps(f, indent=1, sort_keys=True, default=str), encoding="utf-8")
    return path


def _environment() -> dict:
    import platform
    import subprocess

    from larmorx_validation import environment

    repo = Path(__file__).resolve().parents[4]
    # A night run from an exported copy of a commit (no .git) names it in LARMORX_COMMIT.
    commit = os.environ.get("LARMORX_COMMIT", "")
    try:
        commit = (
            commit
            or subprocess.run(
                ["git", "-C", str(repo), "describe", "--always", "--dirty", "--abbrev=12"],
                capture_output=True,
                text=True,
                check=False,
            ).stdout.strip()
        )
    except OSError:
        commit = ""
    env = {"larmorx_commit": commit, "machine": platform.machine(), "cpus": os.cpu_count()}
    with contextlib.suppress(Exception):
        env["packages"] = environment.describe(("nibabel", "numpy"))
    return env


__all__ = [
    "CRASH",
    "MEMORY",
    "TIMEOUT",
    "UNDEFINED",
    "CaseTimeout",
    "Pool",
    "crash_case",
    "execute",
    "isolated_judge",
    "judge_once",
    "limit_threads",
    "memory_judgement",
    "night",
    "run_case",
    "run_heavy",
]
