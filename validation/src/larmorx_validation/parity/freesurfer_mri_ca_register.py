# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_register``'s clean room (crate larmorx-fs-atlas, a program-level clean room written from
``specs/freesurfer-mri-ca-register.md``) against FreeSurfer 8.2.0's program, judged against
FreeSurfer's own spread by the rule the user decided (the spec's §6.3).

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The measures and
the rule are the open tool's (``validation/investigations/freesurfer-mri-ca-register-compare/compare.py``).
The clean room runs through ``larmorx._core.freesurfer_run``, the code of ``larmorx freesurfer
mri_ca_register`` and of ``lx.freesurfer.mri_ca_register``.

The cases:

``trial``
    each of the six recorded heads: recon-all's call on its recorded inputs and on six copies with
    voxels moved by one unit, each run measured against FreeSurfer's run on the same inputs, then
    ``mri_ca_label`` on both morphs (§6.3); and the rule over the six heads together. A trial is 42
    registrations and 42 labellings of several minutes each: it is made beforehand
    (``validation/investigations/freesurfer-cleanroom-careg/tools/trial_chain.sh``, the runs tagged
    :data:`TRIAL`) and judged here. That is the quick way, larmorx's default since 2026-12-30. The same 42 calls with
    ``--upstream-defects reproduce`` (tagged :data:`EXACT`) are compared node by node: how many of a head's morphs are
    FreeSurfer's to the last bit. Since trial r44 larmorx's own ``mri_ca_label`` makes the candidate's
    labels, in seconds instead of half an hour (it gives FreeSurfer's labels voxel for voxel:
    ``docs/validation/freesurfer-mri-ca-label-clean-room.md``), but for two runs chosen before the trial that
    FreeSurfer's program labels; ``trial-labels`` compares the two programs there;
``program``
    recon-all's call on one head through larmorx itself: the trial's morph, so the trial speaks for
    the program installed;
``steps``
    one step per registration (``-levels 1 -N 1``) on each head against FreeSurfer's: the energy
    before and after the first step to four digits (§6.3 item 9), and how far the two morphs are;
``path``
    runs that do not depend on the step search's last digits, so that the two programs can be compared node by node:
    fixed steps through the whole schedule (every level, blur and registration, the renormalisation of the
    atlas), the label term with the momentum, large steps, folds and their removal; five searched steps per
    registration; and, on each head, one unsmoothed step whose file holds the direction of every node, the label
    term's among them. With ``--upstream-defects reproduce`` every node of FreeSurfer's morph is larmorx's to the last
    bit (since 2026-12-29); by default the farthest node is told;
``small``
    the options that recon-all does not use, on an atlas of 64³ voxels and small heads of plain arithmetic (``small.py``
    beside the trial's tools): the input and its masks, an earlier morph, every change of the atlas, the other
    terms, the schedule, several images, the names of the output. With ``--upstream-defects reproduce`` every file and
    line is FreeSurfer's, the morph too, byte for byte, but for the cases that ``small.py``'s ``LAST`` names; in the corrected mode
    too but for what :data:`BY_DEFAULT` names;
``command``
    the 23 command lines of §6.6: the messages, the failures, the exit statuses, in both modes of the
    defects;
``threads``
    the same bytes at 1, 2, 3 and 8 threads, and the Python function's numbers.
"""

from __future__ import annotations

import functools
import gzip
import importlib.util
import json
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
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-mri-ca-register-clean-room"
INVESTIGATIONS = Path(__file__).resolve().parents[3] / "investigations"
RESULTS = INVESTIGATIONS / "freesurfer-cleanroom-careg" / "results"

#: The trial judged: the tag of its runs, and the last commit that changed what the program computes.
TRIAL, TRIAL_COMMIT = "r51", "TRIALCOMMIT"
#: The same runs with ``--upstream-defects reproduce``.
EXACT, EXACT_COMMIT = "r51e", "TRIALCOMMIT"
SMOKE_HEAD = "ds000005-sub-01"

#: The ``path`` cases on one head: the tag of FreeSurfer's run (``compare.py experiment``), the options before
#: recon-all's arguments, whether those keep ``-align-after``, what the case covers.
PATHS = {
    "path-schedule": ("r39fix3", "-FIXED -N 3", True,
                      "the whole schedule in fixed steps: four registrations, six levels, two blurs, the renormalised atlas"),
    "path-label-momentum": ("r39momlab", "-levels 1 -N 12 -FIXED", False, "twelve momentum steps with the label term, twelve without"),
    "path-large-steps": ("r39d1lab", "-FIXED -N 3 -DT 1 -levels 2 -SMOOTH 40", False, "steps twenty times larger on two levels"),
    "path-unfolding": ("r39unf", "-LABEL 0 -FIXED -N 4 -DT 2 -NONEG 0", False, "folds allowed, five of them removed"),
    "path-searched": ("r39s5", "-levels 1 -N 5", True, "five searched steps in each of the four registrations"),
}  # fmt: skip
#: How far the quick way's nodes may lie from FreeSurfer's on average after such a run (voxels).
PATH_MEAN = 1e-3
#: One unsmoothed step of the label and likelihood terms: the file's original positions are those after it.
DIRECTIONS = (
    "r39lab0",
    "-LL 0.2 -J 0 -SMOOTH 0 -A 0 -FIXED -DT 0.5 -MAX_GRAD 1000 -NONEG -1 -levels 1 -N 1",
)
TOOL = "mri_ca_register"

#: What larmorx prints otherwise than FreeSurfer, by case (the defects of the spec's §8): in both modes
#: where FreeSurfer crashes or writes outside its memory, in the corrected one only otherwise.
CORRECTED = "FS-01: no NUL byte after an error's text"
KEPT = {
    "mask-missing": "FS-271: an option without its file ends the program with a message; FreeSurfer goes on with (null)",
    "l-one-argument": "FS-271: an option without its second file ends the program with a message; FreeSurfer goes on with (null)",
    "dt-missing": "FS-271: an option without its number ends the program with a message; FreeSurfer crashes",
    "t-missing": "FS-271: an option without its file ends the program with a message; FreeSurfer crashes",
}
NEVER = {
    "ri-101": "FS-273: more than 100 -ri files end the program with a message; FreeSurfer writes past its table",
}


def _compare() -> ModuleType:
    """The open comparison tool."""
    key = "_freesurfer_mri_ca_register_compare"
    if key not in sys.modules:
        path = INVESTIGATIONS / "freesurfer-mri-ca-register-compare" / "compare.py"
        spec = importlib.util.spec_from_file_location(key, path)
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    return sys.modules[key]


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


def larmorx(args: list[str], cwd: Path, *, mode: str = "fix", threads: int = 1,
            given: dict[str, str] | None = None) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    env = [*_compare().official_env(threads, cwd).items(), ("LARMORX_UPSTREAM_DEFECTS", mode),
           *(given or {}).items()]  # fmt: skip
    return _core.freesurfer_run(TOOL, args, env, str(cwd))


def _head(folder: Path, head: str) -> Path:
    """A fresh ``mri/`` folder with the head's three inputs."""
    tool = _compare()
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "transforms").mkdir(parents=True)
    for name in ("brainmask.mgz", "norm.mgz", "transforms/talairach.lta"):
        shutil.copyfile(tool.subject_mri(head) / name, folder / name)
    return folder


def _limit(checks: CheckList, name: str, value: float, limit: float) -> None:
    checks(name, value <= limit, metric="max", value=float(f"{value:.4g}"), threshold=float(f"{limit:.4g}"))  # fmt: skip


# ----------------------------------------------------------------------------------- the trial


@functools.cache
def judged(head: str) -> dict | None:
    """The trial's seven runs on ``head`` judged by the tool: its summary, each run's measures, the
    limits; ``None`` when a run is missing."""
    tool = _compare()
    runs, other = {}, {}
    for r in tool.REALISATIONS:
        variant = tool.cand_variant(TRIAL, r)
        m = tool.variant_measures(head, variant, r)
        if m is None:
            return None
        log = (tool.work(head, variant) / "register.log").read_text(errors="replace")
        runs[r] = (m, log.splitlines())
        exact = tool.cand_variant(EXACT, r)
        if not (tool.work(head, exact) / "mri" / "transforms" / "talairach.m3z").is_file():
            return None
        a, b = (tool.read_m3z(tool.work(head, v) / "mri" / "transforms" / "talairach.m3z") if v else
                tool.read_m3z(tool.subject_mri(head) / "transforms" / "talairach.m3z")
                for v in ("" if r == "recorded" else r, exact))  # fmt: skip
        other[r] = int((a["pos"] != b["pos"]).any(-1).sum())
    band = tool.head_band(head)
    ok, lines, summary = tool.trial_judge(head, runs, band, False, tool.first_judge(head, TRIAL))
    if not summary["complete"]:
        return None
    brain = [m["morph"]["brain"] for m, _ in runs.values()]
    return {
        "every_check": ok,
        "lines": lines,
        "summary": summary,
        "mean_mm": float(np.mean([b["mean_mm"] for b in brain])),
        "p95_mm": float(np.mean([b["p95_mm"] for b in brain])),
        "limits": tool.limits(band),
        "agree": float(np.mean([m["labels"]["agree"] for m, _ in runs.values()])),
        "structures": len(tool.judged_structures(head)),
        "other": other,
    }


def run_labels(case: Case, checks: CheckList) -> None:
    """Which program labelled the trial's runs, and larmorx's labels where FreeSurfer's program did."""
    from larmorx_validation.parity import freesurfer_mri_ca_label as labels

    tool = _compare()
    again = labels._module("again", "freesurfer-cleanroom-calabel", "again.py")
    ours = re.compile(rf"/cand-{TRIAL}(-p\d)?$")
    controls = [(run, name) for run, name in again.kept(f"cand-{TRIAL}") if ours.search(name)]
    if not controls:
        raise Outcome(SKIPPED, f"the runs of trial {TRIAL} are not here")
    runs = len(tool.TRIAL_HEADS) * len(tool.REALISATIONS)
    names = ", ".join(
        name.replace(f"cand-{TRIAL}", "").replace("/-", " ").rstrip("/") for _, name in controls
    )
    checks(f"runs of the trial labelled by FreeSurfer's mri_ca_label (of {runs}; the others by larmorx's)", True,
           metric="runs", value=float(len(controls)), threshold="reported", detail=names)  # fmt: skip

    def label(argv: list[str], folder: Path) -> tuple[int, str]:
        code, out, err = labels.larmorx(argv, folder)
        return code, out + err

    for run, name in controls:
        text = again.apart(run, work() / "labels" / name.replace("/", "-"), label)
        checks(
            f"{name}: larmorx's labels are FreeSurfer's, every voxel, number and line",
            not text,
            detail=text,
        )


def run_trial(case: Case, checks: CheckList) -> None:
    if case.payload == "labels":
        return run_labels(case, checks)
    tool = _compare()
    heads = [case.payload] if case.payload else list(tool.TRIAL_HEADS)
    results = {h: judged(h) for h in heads}
    if missing := [h for h, j in results.items() if j is None]:
        raise Outcome(SKIPPED, f"the runs of the trials {TRIAL} and {EXACT} are not all here ({', '.join(missing)}): tools/trial_chain.sh makes them")  # fmt: skip
    if case.payload:
        j = results[case.payload]
        assert j is not None
        s, wide = j["summary"], j["summary"]["wide"]
        checks("each run: the fixed fields FreeSurfer's, no folded node, the messages' forms", s["runs_ok"])  # fmt: skip
        checks("the first steps' energies FreeSurfer's to four digits", s["first"])
        _limit(checks, "displacement in the brain, mean (mm), within the wide limit", j["mean_mm"], wide[0])  # fmt: skip
        _limit(checks, "displacement, 95th percentile (mm), within the wide limit", j["p95_mm"], wide[1])  # fmt: skip
        for k, what in ((0, "mean_mm"), (1, "p95_mm")):
            checks(f"displacement, {('mean', '95th percentile')[k]} (mm), against the 95 % limit", True,
                   metric="abs", value=float(f"{j[what]:.4g}"),
                   threshold=f"reported; {j['limits'][k]:.4g}")  # fmt: skip
        _limit(checks, "structures with a Dice or a volume outside FreeSurfer's spread", len(s["misses"]),
               tool.WHOLE_RULE["misses_per_head"])  # fmt: skip
        exact = sum(n == 0 for n in j["other"].values())
        checks("reproduce: runs whose morph is FreeSurfer's, every node to the last bit", True, metric="abs", value=exact,
               threshold="reported",
               detail="nodes other: " + ", ".join(f"{r} {n:,}" for r, n in j["other"].items()))  # fmt: skip
        checks("voxels whose label is the same, percent", True, metric="abs",
               value=round(100 * j["agree"], 3), threshold="reported",
               detail=f"{j['structures']} structures judged; outside: {', '.join(s['misses']) or 'none'}")  # fmt: skip
        return
    whole, lines = tool.whole_trial({h: j["summary"] for h, j in results.items() if j})
    for line in lines[1:]:
        state, _, text = line.strip().partition(": ")
        if state in ("ok", "FAILS"):
            what, _, found = text.partition(": ")
            checks(what, state == "ok", detail=found)
    checks("the whole trial", whole is True, detail=lines[0])


# ----------------------------------------------------------------------------------- the program


def run_program(case: Case, checks: CheckList) -> None:
    tool, head = _compare(), case.payload
    folder = _head(work() / "program" / head, head)
    try:
        code, out, _ = larmorx(tool.fill(tool.ARGS), folder, threads=8)
        checks("exit status 0", code == 0, detail=out[-300:])
        mine = tool.work(head, tool.cand_variant(TRIAL, "recorded")) / "mri"
        if not (mine / "transforms" / "talairach.m3z").is_file():
            raise Outcome(SKIPPED, f"the runs of trial {TRIAL} are not here")
        for name in ("transforms/talairach.m3z", "talairach.label_intensities.txt"):
            a, b = ((d / name).read_bytes() for d in (folder, mine))
            if name.endswith("z"):
                a, b = gzip.decompress(a), gzip.decompress(b)
            checks(f"{name}: the trial's, byte for byte", a == b)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def run_steps(case: Case, checks: CheckList) -> None:
    tool, head = _compare(), case.payload
    variant = tool.fs_first_variant(1)
    theirs = tool.first_values(head, variant)
    if theirs is None:
        raise Outcome(SKIPPED, "FreeSurfer's first-steps runs are not here (compare.py first-steps --fs)")  # fmt: skip
    folder = _head(work() / "steps" / head, head)
    try:
        code, out, _ = larmorx([*tool.first_extra(1), *tool.fill(tool.ARGS)], folder, threads=4)
        checks("exit status 0", code == 0, detail=out[-300:])
        mine = tool.init_rms(out.splitlines())
        checks("as many registration levels", len(mine) == len(theirs), detail=f"{len(mine)} / {len(theirs)}")  # fmt: skip
        n = tool.FIRST_JUDGED
        checks("the energies before and after the first step (relative)",
               tool.rel_diff(mine[:n], theirs[:n]) <= tool.FIRST_TOL, metric="max",
               value=float(f"{tool.rel_diff(mine[:n], theirs[:n]):.3g}"), threshold=tool.FIRST_TOL)  # fmt: skip
        morph = tool.work(head, variant) / "mri" / "transforms" / "talairach.m3z"
        if morph.is_file():
            a, b = (tool.read_m3z(p) for p in (morph, folder / "transforms" / "talairach.m3z"))
            d = np.linalg.norm(b["pos"].astype(np.float64) - a["pos"], axis=-1)
            for what, v in (("mean", d.mean()), ("largest", d.max())):
                checks(f"the two morphs after four steps, {what} distance (voxels of 1 mm)", True,
                       metric="abs", value=float(f"{v:.3g}"), threshold="reported")  # fmt: skip
            checks("the nodes' labels: FreeSurfer's", a["tags"][12] == b["tags"][12])
            _limit(checks, "the nodes' positions before the registration, largest difference (voxels)",
                   float(np.abs(a["orig"] - b["orig"]).max()), 1e-4)  # fmt: skip
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the path


def run_path(case: Case, checks: CheckList) -> None:
    """FreeSurfer's morph and larmorx's of the same call, node by node."""
    tool = _compare()
    head, tag, options, align = case.payload
    extra, drop = tuple(options.split()), () if align else ("-align-after",)
    # (one thread: the cache serves such a run after the first; FreeSurfer's morph is the same at any count)
    done = tool.register(head, f"exp-{tag}", 1, None, extra, drop=drop)
    checks("FreeSurfer: exit status 0", done["status"] == 0)
    folder = work() / "path" / case.id
    argv = [*extra, *(a for a in tool.fill(tool.ARGS) if a not in drop)]
    try:
        for mode in ("reproduce", "fix"):
            _head(folder, head)
            code, out, _ = larmorx(argv, folder, mode=mode, threads=4)
            checks(f"{mode}: exit status 0", code == 0, detail=out[-300:])
            name = "transforms/talairach.m3z"
            a, b = (
                tool.read_m3z(d / name) for d in (tool.work(head, f"exp-{tag}") / "mri", folder)
            )
            for key, what in (("pos", "final"), ("orig", "original")):
                other = int((a[key] != b[key]).any(-1).sum())
                if mode == "reproduce":
                    checks(f"reproduce: the nodes' {what} positions: FreeSurfer's, every bit", other == 0, metric="max",
                           value=other, threshold=0, detail=f"{other} of {a[key][..., 0].size} other")  # fmt: skip
                else:
                    far = np.linalg.norm(a[key].astype(np.float64) - b[key], axis=-1)
                    name_ = f"fix: the nodes' {what} positions, mean distance (voxels of 1 mm)"
                    if "-FIXED" in extra:
                        _limit(checks, name_, far.mean(), PATH_MEAN)
                    else:
                        # (a searched size hangs on the last digits of five sums, FreeSurfer's own runs too)
                        checks(name_, True, metric="abs", value=float(f"{far.mean():.3g}"), threshold="reported")  # fmt: skip
                    checks(f"fix: the nodes' {what} positions, farthest (voxels)", True, metric="abs",
                           value=float(f"{far.max():.3g}"), threshold="reported", detail=f"{other} nodes other")  # fmt: skip
            checks(f"{mode}: the nodes' labels: FreeSurfer's", a["tags"][12] == b["tags"][12])
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the command line


def run_command(case: Case, checks: CheckList) -> None:
    tool, name = _compare(), case.payload
    folder = work() / "command" / name
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    try:
        shutil.copyfile(tool.subject_mri(SMOKE_HEAD) / "norm.mgz", folder / "norm.mgz")
        argv = dict(tool.cli_cases(folder))[name]
        freesurfer_words.refuse(argv)
        done = oracle_cache.run(
            [TOOL, *argv], env=tool.official_env(1, folder), cwd=folder, outputs=[folder],
            policy=oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer",
                                       volatile=tool.VOLATILE),
            timeout=600, runner="fs-ca-register-cli",
        )  # fmt: skip
        official = (done.returncode, done.stdout, done.stderr)

        def answer(mode: str) -> tuple[int, str, str]:
            code, out, err = larmorx(argv, folder, mode=mode)
            # (a run in this process is given its folder and tells some names whole)
            return code, out.replace(f"{folder}/", ""), freesurfer_words.untold(err)

        same = answer("reproduce") == official
        checks("reproduce: exit status, standard output and error", same or name in NEVER,
               detail="" if same else f"expected ({NEVER.get(name)})")  # fmt: skip
        reason = NEVER.get(name) or KEPT.get(name)
        nul = "\0" in official[1] + official[2]
        fixed = answer("fix") == (official[0], *(t.replace("\0", "") for t in official[1:]))
        checks("fix: the same without the NUL byte" if nul else "fix: exit status, standard output and error",
               fixed or reason is not None, detail="" if fixed else f"expected ({reason})")  # fmt: skip
        if reason or nul:
            raise Outcome(EXPECTED, reason or CORRECTED)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the inverse

#: The small cases of the smoke tier: one of each kind of code.
SMALL_SMOKE = ("without-transform", "small-input", "aseg-mask", "longitudinal-ras", "white-matter-first", "left-smooth",
               "flash-parameters", "sequence-new", "aligned-twice", "terms-together", "control-points", "relabelled",
               "aligned-start", "uncompress", "ventricles-then-all", "ventricles-placed", "two-map", "two-aligned-before", "volume-nifti", "another-ending", "inverse-volume")  # fmt: skip
#: What the corrected mode does otherwise than FreeSurfer, by small case.
_WHY = {
    "FS-615: the exterior's voxels are removed; FreeSurfer crashes where a voxel is left": ("t2-mask",),
    "FS-2320: a missing T2 volume is named; FreeSurfer says (null)": ("t2-mask-missing",),
    "FS-2323: the earlier morph is kept; FreeSurfer starts from the temporal lobe's": (
        "temporal-lobe-earlier", "temporal-lobe-earlier-map", "temporal-lobe-earlier-two", "temporal-lobe-barrier"),
    "FS-1354, FS-1355: a label the list has not keeps its means, the first subject counts": (
        "subjects-histograms", "subjects-histograms-dark"),
    "FS-1352: every label of the atlas is looked at; FreeSurfer crashes without a label above 100": ("sequence", "map-means"),
    "FS-2321: the voxels are sorted by the earlier morph; FreeSurfer finds none and scales by 1": ("sequence-new-given",),
    "FS-2324: the option ends the program with a message; FreeSurfer always crashes in it": ("no-bright",),
    "FS-2327: near the image's faces the slope at the node itself; FreeSurfer takes another place's, or none": (
        "terms-together", "likelihood", "likelihood-alone"),
    "FS-279: every input's means are fitted by their own histograms; FS-341: the second input's structures are found in "
    "images of bytes too": ("two-aligned", "two-aligned-before"),
    "FS-2325: the structure's inputs vary by themselves; FreeSurfer's covariance has no inverse": (
        "two-inserted", "two-inserted-aligned"),
    "FS-2326: a name that is no morph's is refused at once; FreeSurfer registers, writes nothing and ends with status 0": (
        "another-ending", "inverse-another-ending"),
    "FS-2328: an atlas of derivatives is refused; FreeSurfer goes on with the first image alone, or crashes": (
        "derivative", "derivatives", "derivative-aligned", "derivatives-of-two"),
    "FS-2460: the nodes are drawn to where their structures were found; FreeSurfer loses those places after one step": (
        "aligned-start", "aligned-start-float", "aligned-start-loose", "aligned-start-terms", "aligned-asked-again"),
    "FS-2465: the border of an earlier morph's grid stays; FreeSurfer draws it inwards when it undoes folds": (
        "folds-given",),
    "FS-20: the voxels of whole numbers count, so that the ventricles grow; FreeSurfer's histograms stay empty": (
        "ventricles", "ventricles-none", "ventricles-placed", "ventricles-given"),
    "FS-856: a volume that cannot be written gives its status; FreeSurfer's is 0": ("no-folder-volume",),
}  # fmt: skip
BY_DEFAULT = {name: why for why, names in _WHY.items() for name in names}


def _options() -> ModuleType:
    """The small cases of this program."""
    key = "_freesurfer_mri_ca_register_small"
    if key not in sys.modules:
        path = INVESTIGATIONS / "freesurfer-cleanroom-careg" / "small.py"
        spec = importlib.util.spec_from_file_location(key, path)
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    return sys.modules[key]


def run_small(case: Case, checks: CheckList) -> None:
    small, name = _options(), case.payload
    folder = work() / "small" / name
    given, argv = small.call(name)
    try:
        official = small.official(folder, name)
        reason = BY_DEFAULT.get(name)
        for mode in ("reproduce", "fix"):
            small.clean(folder)
            small.inputs(folder, argv)
            code, out, err = larmorx(argv, folder, mode=mode, given=given)
            got = small.read(folder, argv, subprocess.CompletedProcess([], code, out, err))
            off = small.differences(official, got, name, quick=mode == "fix")
            excused = mode == "fix" and reason is not None
            text = "; ".join(f"{k}: {v.strip()}" for k, v in off.items())
            checks(f"{mode}: exit status, both streams and {len(official) - 3} files", not off or excused,
                   detail=(f"expected ({reason}): " if excused and off else "") + text[:400])  # fmt: skip
            if excused:
                checks("fix: what is corrected is told", bool(off) and freesurfer_words.explained(err, reason),
                       detail=", ".join(freesurfer_words.told(err)))  # fmt: skip
        if reason:
            raise Outcome(EXPECTED, reason)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


#: The small morphs of ``freesurfer-cleanroom-calabel/small.py`` that ``-invert-and-save`` inverts.
INVERSES = {
    "inverse": ("h.m3z", "i.m3d", "a morph of 32³ nodes on 64³ voxels"),
    "inverse-past-the-faces": (
        "p.m3z",
        "i.m3d",
        "the same spread out: a third of its nodes past the volume's faces",
    ),
    "inverse-compressed": ("p.m3z", "i.m3z", "the same, written compressed"),
}


def _small() -> ModuleType:
    """The small atlas, heads and morphs (made by plain arithmetic)."""
    from .freesurfer_mri_ca_label import _small as small

    return small()


def run_inverse(case: Case, checks: CheckList) -> None:
    tool, small, (morph, inverse) = _compare(), _small(), case.payload
    folder = work() / "inverse" / case.id
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    argv = ["-invert-and-save", morph, inverse]
    try:
        (folder / morph).write_bytes(small.data_of(morph))
        freesurfer_words.refuse(argv)
        done = oracle_cache.run(
            [TOOL, *argv], env=tool.official_env(1, folder), cwd=folder, outputs=[folder],
            policy=oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer",
                                       volatile=tool.VOLATILE),
            timeout=600, runner="fs-ca-register-inverse",
        )  # fmt: skip

        def file() -> bytes:
            data = (folder / inverse).read_bytes()
            return gzip.decompress(data) if inverse.endswith("z") else data

        want = file()
        for mode in ("fix", "reproduce"):
            (folder / inverse).unlink()
            code, out, err = larmorx(argv, folder, mode=mode)
            checks(f"{mode}: exit status, standard output and error",
                   (code, out, freesurfer_words.untold(err)) == (done.returncode, done.stdout, done.stderr), detail=out[-200:])  # fmt: skip
            checks(f"{mode}: the inverse's file, every byte", file() == want)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


# ----------------------------------------------------------------------------------- the threads


#: The lines that hold a time, the memory or the thread count.
RUN_LINES = re.compile(r"tsec| min|took|^#VMPC#|^FSRUNTIME@|^Calls to|Number of threads")


def run_threads(case: Case, checks: CheckList) -> None:
    import larmorx as lx

    tool = _compare()
    folder = _head(work() / "threads", SMOKE_HEAD)
    short = ["-levels", "1", "-N", "2", *tool.fill(tool.ARGS)]
    files = ("transforms/talairach.m3z", "talairach.label_intensities.txt")
    try:
        first: list | None = None
        for n in (1, 2, 3, 8):
            code, out, _ = larmorx(short, folder, threads=n)
            got = [*((folder / f).read_bytes() for f in files),
                   [s for s in out.splitlines() if not RUN_LINES.search(s)]]  # fmt: skip
            first = first or got
            checks(f"{n} thread(s): the same files and messages", code == 0 and got == first)
        r = lx.freesurfer.mri_ca_register(
            folder / "norm.mgz",
            tool.fs_home() / "average" / tool.ATLAS,
            transform=folder / "transforms" / "talairach.lta",
            mask=folder / "brainmask.mgz",
            align_after=True,
            levels=1,
            iterations=2,
            n_threads=4,
        )
        m = tool.read_m3z(folder / files[0])
        checks("lx.freesurfer.mri_ca_register: the same morph",
               np.array_equal(r.positions.reshape(-1, 3), m["pos"].reshape(-1, 3))
               and np.array_equal(r.original.reshape(-1, 3), m["orig"].reshape(-1, 3))
               and np.array_equal(r.labels.ravel(), np.frombuffer(m["tags"][12], ">i4")))  # fmt: skip
        want = tool.read_intensities(folder / files[1])
        # (the tool's reader takes the fields after the second: the offset and the peak alone where
        # the label has no name)
        mine = {k: (v.scale, v.offset, v.peak)[0 if v.name else 1:] for k, v in r.label_intensities.items()}  # fmt: skip
        checks("lx.freesurfer.mri_ca_register: the same label intensities", mine == want)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


RUN = {"trial": run_trial, "program": run_program, "steps": run_steps, "path": run_path,
       "command": run_command, "small": run_small, "inverse": run_inverse, "threads": run_threads}  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    tool = _compare()
    out = []

    def add(name: str, category: str, what: str, payload: object, smoke: bool) -> None:
        if in_tier("smoke" if smoke else "standard", tier):
            out.append(Case(name, category, what, payload))

    for head in tool.TRIAL_HEADS:
        add(f"trial-{head}", "trial", "recon-all's call on seven inputs, the labels made from its morphs", head, False)  # fmt: skip
    add("trial-whole", "trial", "the rule over the six heads (specs/freesurfer-mri-ca-register.md §6.3)", None, False)  # fmt: skip
    add("trial-labels", "trial", "the labels of the trial's runs: which program made them, and the two compared", "labels", False)  # fmt: skip
    add(f"program-{SMOKE_HEAD}", "program", "recon-all's call through larmorx: the trial's morph", SMOKE_HEAD, False)  # fmt: skip
    for head in tool.TRIAL_HEADS:
        add(f"steps-{head}", "steps", "one step per registration, recon-all's other settings", head, head == SMOKE_HEAD)  # fmt: skip
    for name, (tag, options, align, what) in PATHS.items():
        add(name, "path", what, (SMOKE_HEAD, tag, options, align), name == "path-label-momentum")
    for head in tool.TRIAL_HEADS:
        add(f"path-directions-{head}", "path", "one unsmoothed step: every node's direction, the label term's 731 among them",
            (head, *DIRECTIONS, False), False)  # fmt: skip
    folder = work() / "command"
    folder.mkdir(parents=True, exist_ok=True)
    for name, words in tool.cli_cases(folder):
        if freesurfer_words.watching(words):
            continue
        add(name, "command", f"specs/freesurfer-mri-ca-register.md §6.6: {name}", name, True)
    for name in _options().CASES:
        add(f"small-{name}", "small", " ".join(_options().call(name)[1]), name, name in SMALL_SMOKE)
    for name, (morph, inverse, what) in INVERSES.items():
        add(name, "inverse", what, (morph, inverse), True)
    add("threads", "threads", "1, 2, 3 and 8 threads; the Python function", None, True)
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    """The trial's table and the times (``results/timing.json``)."""
    rows = []
    for r in results:
        if r.category != "trial" or not r.case.startswith("trial-ds") or not r.checks:
            continue
        v = {c.name: c for c in r.checks}
        mean, p95 = (v[f"displacement, {k} (mm), against the 95 % limit"] for k in ("mean", "95th percentile"))  # fmt: skip
        limit = [str(c.threshold).split("; ")[1] for c in (mean, p95)]
        agree = v["voxels whose label is the same, percent"]
        misses = v["structures with a Dice or a volume outside FreeSurfer's spread"]
        exact = v["reproduce: runs whose morph is FreeSurfer's, every node to the last bit"]
        rows.append(f"| {r.case.removeprefix('trial-')} | {mean.value} ({limit[0]}) | {p95.value} ({limit[1]}) | "
                    f"{agree.value} % | {misses.value:g} of {str(agree.detail).split()[0]} | {exact.value:g} of 7 |")  # fmt: skip
    out = []
    if rows:
        out += ["**The trial** (tag " + TRIAL + f", the program at commit {TRIAL_COMMIT}): each head's seven runs "
                "against FreeSurfer's runs on the same inputs, the means over the seven; in brackets the limit "
                "from FreeSurfer's own spread (how far its morphs move when the input's voxels change by one "
                "unit, at 95 %). The column before the last counts the structures whose overlap or volume is outside that "
                "spread on this head: the rule allows eleven on a head, because so many checks at 95 % miss "
                "now and then by chance, and none on four heads or more. The last column: how many of the seven morphs are "
                "FreeSurfer's to the last bit of every node when the same call is made with `--upstream-defects reproduce` (trial "
                + EXACT + f", commit {EXACT_COMMIT}):", "",
                "| Head | Displacement in the brain, mean (mm) | 95th percentile (mm) | Voxels with the same label | Structures outside | With `reproduce`: morphs the same |",
                "|---|---|---|---|---|---|", *rows, ""]  # fmt: skip
    times = RESULTS / "timing.json"
    if times.exists():
        t = json.loads(times.read_text())
        out += [f"**Time** ({t['head']}, recon-all's call; {t['load']}): " + "; ".join(
            f"at {n} thread{'s' if n != '1' else ''} FreeSurfer {v['freesurfer'] / 60:.0f} min, larmorx "
            f"{v['larmorx'] / 60:.1f} min, {v['freesurfer'] / v['larmorx']:.1f} times as fast"
            for n, v in t["threads"].items()) + "."]  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_ca_register: the clean room",
        tool="larmorx freesurfer mri_ca_register (the clean room, crates/larmorx-fs-atlas)",
        reference="FreeSurfer 8.2.0's mri_ca_register, on the same input (oracle cache)",
        thresholds=[
            ("displacement of the morph in the brain, mean of a head's seven runs",
             "within the average of FreeSurfer's own runs on moved voxels plus a 95 % margin on at least four of the "
             "six heads, within the wide margin (99.95 %) on every head"),
            ("each structure's overlap (Dice) and volume in mri_ca_label's labels, the same means",
             "within FreeSurfer's own spread, at most 11 structures of a head outside, none on four heads or more"),
            ("each run", "the file's fixed fields FreeSurfer's, no folded node, the messages' forms FreeSurfer's"),
            ("the first steps' energies", "FreeSurfer's to 3 parts in 10,000"),
            ("the path (fixed steps, five searched steps, one unsmoothed step)",
             "with --upstream-defects reproduce FreeSurfer's morph, every node to the last bit; by default a node within 0.001 "
             "voxel of FreeSurfer's on average where the steps have a fixed size"),
            ("the options recon-all does not use, on small data (--upstream-defects reproduce)",
             "FreeSurfer's exit status, output and files, bytes; in the cases that `small.py`'s `LAST` names the morph's nodes "
             "to a last place or two of single precision"),
            ("the inverse of a morph (-invert-and-save)", "FreeSurfer's file and output, bytes"),
            ("the command line", "FreeSurfer's exit status and output, bytes (with --upstream-defects reproduce)"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="A program-level clean room, judged on the whole program's outputs by a rule that the user decided before the "
        "first trial (`specs/freesurfer-mri-ca-register.md` §6.3). By default it goes the quick way, whose sums and roundings are "
        "its own (`crates/larmorx-fs-atlas/src/quick/`); with `--upstream-defects reproduce` every number is made as FreeSurfer "
        "makes it, and its morphs are FreeSurfer's to the last bit where no rounding late in some 500 steps goes the other way: the "
        "table says how often. The runs and the earlier trials: "
        "`validation/investigations/freesurfer-cleanroom-careg/README.md`. The replica is the program of `larmorx-freesurfer`.",
        packages=("nibabel",),
        highlights=highlights,
    )  # fmt: skip


__all__ = ["available", "cases", "run_case", "suite"]
