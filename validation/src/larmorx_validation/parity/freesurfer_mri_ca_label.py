# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_label``'s clean room (crate larmorx-fs-atlas, ``src/ca``, a program-level clean room
written from ``specs/mri_ca_label.md``) against FreeSurfer 8.2.0's program.

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The heads and
FreeSurfer's runs on them are the open tool's
(``validation/investigations/freesurfer-mri-ca-label-compare/calabel.py``), the small atlas and its
cases ``validation/investigations/freesurfer-cleanroom-calabel/small.py``'s. The clean room runs
through ``larmorx._core.freesurfer_run``, the code of ``larmorx freesurfer mri_ca_label`` and of
``lx.freesurfer.mri_ca_label``.

The specification (§7.3) lets a clean room that gives FreeSurfer's labels voxel for voxel pass without
statistics; the cases ask for that.

``head``
    recon-all's call on each of the six recorded heads: on the recorded files with the labels after every
    step of the method written as volumes (``steps``), with voxels moved by one unit (``n1``), with the
    last bit of some of the morph's positions changed (``b1``): every volume, the label intensities, the
    renormalised atlas, the output line by line;
``options on heads``
    the options on the recorded heads with FreeSurfer's own atlas, each head changed by the case's seed
    (``validation/investigations/freesurfer-cleanroom-calabel/heads.py``): what reads the whole atlas or the
    whole image shows there, not on a small one; every file, both streams, the exit status;
``options``
    an atlas of 64³ voxels, small heads, a morph and an affine of plain arithmetic: the options, the
    failures and the short command lines, in both modes of the defects: every file, both streams, the
    exit status;
``threads``
    the same files at 1, 2, 3 and 8 threads, and the Python function's labels.
"""

from __future__ import annotations

import gzip
import importlib.util
import shutil
import subprocess
import sys
from pathlib import Path
from types import ModuleType

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_words
from larmorx_validation.parity.freesurfer_mri_ca_register import TRIAL
from larmorx_validation.parity.harness import (
    EXPECTED,
    SKIPPED,
    Case,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-mri-ca-label-clean-room"
INVESTIGATIONS = Path(__file__).resolve().parents[3] / "investigations"
SMOKE_HEAD = "ds005454-sub-16"
TOOL = "mri_ca_label"
INPUTS = {
    "steps": "the recorded files, the labels after every step",
    "n1": "voxels moved by one unit",
    "n2": "voxels moved by one unit, other ones",
    "b1": "the last bit of some of the morph's positions changed",
}
#: The small cases of the smoke tier: one of each kind of code.
SMOKE = ("steps", "nogibbs", "lh", "nowmsa", "insert", "putamen-lines", "lscale-align", "previous-align", "affine",
         "alone-insert", "no-arguments", "help", "unknown", "letter-l", "no-atlas", "no-input", "no-transform",
         "two-inputs", "no-intensities", "no-folder", "two-steps", "two-normpd-align", "derivatives", "partial", "count-labels")  # fmt: skip

CORRECTED = "FS-01: no NUL byte after an error's text"
#: What the corrected mode does otherwise than FreeSurfer, by case.
_WHY = {
    "FS-332: the output keeps its colour table and command lines; FreeSurfer loses them with an error": (
        "putamen", "putamen-3", "putamen-lines"),
    "FS-1426: the segmentation's own values are read; FreeSurfer reads any as bytes": ("wm-integers", "fwm-integers"),
    "FS-1427, FS-1428: hypointensities keep their side, white matter is compared with its own side's cortex": (
        "fcd", "fcd-plain", "wmsa-previous", "two-fcd", "three-fcd"),
    "FS-1431, FS-1432: a voxel is held against its own label's class, white matter that stays is not counted": (
        "edges", "edges-plain", "edges-all", "edges-steps", "two-edges", "three-options"),
    "FS-1435: the white matter's own covariance, and a missing caudate told by its name; FS-2191: the priors of all "
    "the hypointensities of a node": ("wmsa", "wmsa-dark", "two-wmsa"),
    "FS-2190: a smoothed atlas keeps the training counts of its prior points": ("gsmooth", "gsmooth-align", "gsmooth-tissue"),
    "FS-2192: 0 where the atlas has no class of the likeliest label; FreeSurfer leaves the input's values": ("mri-lh-smooth",),
    "FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts": ("histo-norm", "histo-norm-align", "two-histo-norm-plain"),
    "FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100": ("iterate-crash", "iterate-float", "two-iterate", "two-cross-sequence"),
    "FS-1438: the aqueduct is not continued to a ventricle that is not there; FreeSurfer crashes": ("alone-aqueduct",),
    "FS-608: a surface outside the volume named as the reason; FreeSurfer says that it could not allocate memory": (
        "wmsa-surf-off",),
    "FS-1440: the temporal lobe's step is done; FreeSurfer always crashes in it": ("temporal-lobe",),
    "FS-1804: the distance inside the atlas's own ventricle counts; FreeSurfer multiplies it by a number it never sets": (
        "affine-align-ventricles",),
    "FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in "
    "images of bytes too": (
        "two-align", "two-float-first", "two-affine-align", "two-affine-align-float", "three-affine-align", "two-lh", "two-lh-bright",
        "two-nowmsa", "two-novar", "two-lscale", "two-normpd-align", "two-gsmooth", "two-histo-norm", "three-align", "thin-align",
        "derivative-z", "derivatives-align"),
    "FS-342: the derivatives of several images are made; FreeSurfer crashes": ("derivatives-of-two",),
    "FS-291: an input that is not of bytes is refused; FreeSurfer reads it as bytes": ("letter-f-float", "letter-f-short"),
}  # fmt: skip
BY_DEFAULT = {name: why for why, names in _WHY.items() for name in names}
#: ... and both modes.
ALWAYS = {
    **dict.fromkeys(
        (
            "two-histogram",
            "two-flash",
            "two-flash-align",
            "two-tissue",
            "two-tissue-steps",
            "two-flash-raw",
        ),
        "FS-1721: the width of the second input's peak, which FreeSurfer sums over the memory beside its histogram",
    ),
    "not-an-atlas": "FS-339: a file that is no atlas ends the program with a message; FreeSurfer crashes after lines that depend on its bytes",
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
    return _module("calabel", "freesurfer-mri-ca-label-compare", "calabel.py")


def _small() -> ModuleType:
    """The small atlas, its heads and cases."""
    return _module("small", "freesurfer-cleanroom-calabel", "small.py")


def _heads() -> ModuleType:
    """The options on the recorded heads."""
    _small()
    return _module("heads", "freesurfer-cleanroom-calabel", "heads.py")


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


def larmorx(args: list[str], cwd: Path, *, mode: str = "fix", threads: int = 2, given: dict[str, str] | None = None) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    env = [*(_tool().official_env(threads, cwd) | (given or {})).items(), ("LARMORX_UPSTREAM_DEFECTS", mode)]  # fmt: skip
    return _core.freesurfer_run(TOOL, args, env, str(cwd))


def _equal(checks: CheckList, what: str, a: list[str], b: list[str]) -> None:
    n = sum(x != y for x, y in zip(a, b, strict=False)) + abs(len(a) - len(b))
    first = next((f"{x!r} / {y!r}" for x, y in zip(a, b, strict=False) if x != y), "")
    checks(f"{what}: FreeSurfer's, line by line", bool(a) and n == 0,
           detail=f"{n} of {len(a)} lines differ: {first[:300]}" if n else f"{len(a)} lines")  # fmt: skip


# ----------------------------------------------------------------------------------- the heads


def _labels(path: Path) -> np.ndarray:
    data = gzip.decompress(path.read_bytes())
    w, h, d = np.frombuffer(data, ">i4", 3, 4)
    return np.frombuffer(data, ">i4", w * h * d, 284)


def run_head(case: Case, checks: CheckList) -> None:
    tool, small = _tool(), _small()
    head, given = case.payload
    ref = tool.work(head, given)
    if not (ref / "DONE.json").is_file():
        raise Outcome(SKIPPED, "FreeSurfer's run is not here (calabel.py job)")
    theirs, mine = ref / "mri", work() / "head" / case.id / "mri"
    shutil.rmtree(mine.parent, ignore_errors=True)
    (mine / "transforms").mkdir(parents=True)
    try:
        for name in ("norm.mgz", "transforms/talairach.m3z"):
            shutil.copyfile(theirs / name, mine / name)
        argv = [*(tool.STEPS if given == "steps" else []), *tool.careg.fill(tool.careg.LABEL_ARGS)]
        code, out, err = larmorx(argv, mine)
        checks("exit status 0", code == 0, detail=(out + err)[-300:])
        volumes = sorted(p.name for p in theirs.glob("*.mgz") if p.name != "norm.mgz")
        apart, header = {}, []
        for name in volumes:
            if not (mine / name).is_file():
                apart[name] = -1
                continue
            apart[name] = int((_labels(theirs / name) != _labels(mine / name)).sum())
            a, b = (gzip.decompress((d / name).read_bytes())[:284] for d in (theirs, mine))
            header += [name] if a != b else []
        off = {k: n for k, n in apart.items() if n}
        checks("the labels" if len(volumes) == 1 else f"the labels after each step ({len(volumes)} volumes): voxels that differ",
               not off, detail=str(off) if off else ", ".join(volumes), metric="voxels",
               value=float(sum(apart.values())), threshold=0.0)  # fmt: skip
        checks("the volumes' headers", not header, detail=", ".join(header))
        for name in (tool.INTENSITIES, *(["renorm.gca"] if given == "steps" else [])):
            same = (theirs / name).read_bytes() == (mine / name).read_bytes()
            checks(f"{'the label intensities' if name == tool.INTENSITIES else 'the renormalised atlas'}: the same bytes", same)  # fmt: skip
        texts = []
        for text, folder in (((ref / "run.log").read_text(errors="replace"), theirs), (out + err, mine)):  # fmt: skip
            texts.append(small.masked(text, folder).splitlines())
        _equal(checks, "the output", *texts)
    finally:
        shutil.rmtree(mine.parent, ignore_errors=True)


# ----------------------------------------------------------------------------------- other morphs


def run_morphs(case: Case, checks: CheckList) -> None:
    again = _module("again", "freesurfer-cleanroom-calabel", "again.py")
    runs = again.kept(case.payload)
    if not runs:
        raise Outcome(SKIPPED, "FreeSurfer's labellings of mri_ca_register's trial are not here")

    def label(argv: list[str], folder: Path) -> tuple[int, str]:
        code, out, err = larmorx(argv, folder)
        return code, out + err

    off = {
        name: text
        for run, name in runs
        if (text := again.apart(run, work() / "morphs" / case.id / name.split("/")[1], label))
    }
    checks(f"the labels, their intensities and the output of {len(runs)} runs: runs that differ", not off,
           detail=str(off)[:400] if off else ", ".join(n.split("/")[1] for _, n in runs), metric="runs",
           value=float(len(off)), threshold=0.0)  # fmt: skip


# ----------------------------------------------------------------------------------- the options


def run_options(case: Case, checks: CheckList) -> None:
    tool, small, name = _tool(), _small(), case.payload
    # (one folder for all: the volumes keep the command line and the names in it)
    folder = work() / "options" / name
    given, argv = small.call(name)

    def fresh() -> None:
        shutil.rmtree(folder, ignore_errors=True)
        small.inputs(folder, argv)

    try:
        fresh()
        freesurfer_words.refuse(argv)
        done = oracle_cache.run([TOOL, *argv], env=tool.official_env(1, folder) | given, cwd=folder, outputs=[folder],
                                policy=tool.policy(1), timeout=3600, runner="fs-ca-label-small",
                                inputs=small.named(folder, argv))  # fmt: skip
        official = small.read(folder, done)
        reason = ALWAYS.get(name) or BY_DEFAULT.get(name)
        for mode in ("reproduce", "fix"):
            fresh()
            code, out, err = larmorx(argv, folder, mode=mode, given=given)
            got = small.read(folder, subprocess.CompletedProcess([], code, out, err))
            if mode == "reproduce":
                small.same_until_crash(official, got)
            off = [k for k in {**official, **got} if official.get(k) != got.get(k)]
            excused = name in ALWAYS or (mode == "fix" and name in BY_DEFAULT)
            text = "; ".join(f"{k}: {small.difference(official.get(k), got.get(k))}" for k in off)
            checks(f"{mode}: exit status, both streams and {len(official) - 3} files", not off or excused,
                   detail=(f"expected ({reason}): " if excused and off else "") + text[:400])  # fmt: skip
            if off and reason and mode == "fix":
                checks("fix: what is corrected is told", freesurfer_words.explained(err, reason),
                       detail=", ".join(freesurfer_words.told(err)))  # fmt: skip
            if mode == "reproduce" and "\0" in done.stderr:
                checks("reproduce: the NUL bytes of FreeSurfer's errors", err.count("\0") == done.stderr.count("\0") or excused)  # fmt: skip
        if reason or "\0" in done.stderr:
            raise Outcome(EXPECTED, reason or CORRECTED)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the options on heads


def run_heads(case: Case, checks: CheckList) -> None:
    heads, name = _heads(), case.payload
    folder = heads.root() / name
    try:
        done = heads.official(folder, name)
        official = heads.written(folder, name, done)
        heads.clear(folder)
        heads.inputs(folder, name)
        code, out, err = larmorx(heads.fill(heads.CASES[name][1]), folder, mode="reproduce")
        got = heads.written(folder, name, subprocess.CompletedProcess([], code, out, err))
        off = [k for k in {**official, **got} if official.get(k) != got.get(k)]
        text = "; ".join(f"{k}: {heads.small.difference(official.get(k), got.get(k))}" for k in off)
        checks(
            "FreeSurfer's run ended with status 0 and wrote a file",
            official["status"] == "0" and len(official) > 3,
        )
        checks(f"reproduce: exit status, both streams ({len(official['output'].splitlines())} lines) and {len(official) - 3} files",
               not off, detail=text[:400])  # fmt: skip
    finally:
        heads.clear(folder)


# ----------------------------------------------------------------------------------- the threads


def run_threads(case: Case, checks: CheckList) -> None:
    import larmorx as lx

    small = _small()
    folder = work() / "threads"
    shutil.rmtree(folder, ignore_errors=True)
    argv = small.CASES["steps"].split()
    try:
        first: dict | None = None
        for n in (1, 2, 3, 8):
            shutil.rmtree(folder, ignore_errors=True)
            small.inputs(folder, argv)
            code, out, err = larmorx(argv, folder, threads=n)
            got = small.read(folder, subprocess.CompletedProcess([], code, out, err))
            first = first or got
            checks(f"{n} thread(s): the same files and messages", code == 0 and got == first)
        r = lx.freesurfer.mri_ca_label(
            folder / "h.mgh", folder / "h.m3z", folder / "a.gca", align=True, prior=0.5,
            relabel_unlikely=(9, 0.3), n_threads=4,
        )  # fmt: skip
        want = np.frombuffer((folder / "o.mgh").read_bytes(), ">i4", r.labels.data.size, 284)
        checks("lx.freesurfer.mri_ca_label: the same labels",
               np.array_equal(np.asarray(r.labels.data).ravel(order="F"), want))  # fmt: skip
    finally:
        shutil.rmtree(folder, ignore_errors=True)


RUN = {
    "heads": run_heads,
    "head": run_head,
    "morphs": run_morphs,
    "options": run_options,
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
        for given, what in INPUTS.items():
            add(f"{head}-{given}", "head", f"recon-all's call: {what}", (head, given),
                head == SMOKE_HEAD and given == "steps")  # fmt: skip
    for head in tool.HEADS:
        add(f"{head}-morphs", "morphs", "recon-all's call with FreeSurfer's morphs of six moved inputs and the clean room's seven of mri_ca_register's trial",
            rf"^{head}/(p[1-6]|cand-{TRIAL}(-p[1-6])?)$", False)  # fmt: skip
    for name, (head, case) in _heads().CASES.items():
        add(f"heads-{name}", "heads", f"`{case}` on {head}", name, name == "mri-lh")
    for name, case in small.CASES.items():
        add(
            f"options-{name}",
            "options",
            f"`{case}`" if case else "no arguments",
            name,
            name in SMOKE,
        )
    add("threads", "threads", "1, 2, 3 and 8 threads; the Python function", None, True)
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_ca_label: the clean room",
        tool="larmorx freesurfer mri_ca_label (the clean room, crates/larmorx-fs-atlas)",
        reference="FreeSurfer 8.2.0's mri_ca_label, on the same input (oracle cache)",
        thresholds=[
            ("the labels, and the labels after every step of the method", "FreeSurfer's, every voxel"),
            ("the label intensities, the renormalised atlas", "FreeSurfer's, every byte"),
            ("recon-all's call with thirteen other morphs of each head", "FreeSurfer's labels, intensities and output"),
            ("the output", "FreeSurfer's, line by line, but for times, memory and thread counts"),
            ("the options on the recorded heads, changed by a seed, with FreeSurfer's atlas", "FreeSurfer's exit status, output and files, with --upstream-defects reproduce"),
            ("the options and the command line", "FreeSurfer's exit status, output, messages and files (the date apart; every defect with --upstream-defects reproduce)"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="A program-level clean room. The specification's rule (`specs/mri_ca_label.md` §7.3) would judge one with "
        "visiting orders of its own against FreeSurfer's labels with other orders (one labelled voxel in a hundred "
        "changes); this one visits the voxels in FreeSurfer's orders and rounds where FreeSurfer's rounding decides, "
        "so every voxel can be asked for. How: `validation/investigations/freesurfer-cleanroom-calabel/README.md`. The "
        "replica will be in `larmorx-freesurfer`.",
        packages=("nibabel",),
    )  # fmt: skip


__all__ = ["available", "cases", "run_case", "suite"]
