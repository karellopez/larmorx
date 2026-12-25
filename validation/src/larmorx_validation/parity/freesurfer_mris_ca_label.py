# SPDX-License-Identifier: Apache-2.0
"""``mris_ca_label``'s clean room (crate larmorx-fs-atlas, ``src/cortex``, a program-level clean room written from
``specs/mris_ca_label.md``) against FreeSurfer 8.2.0's program.

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The clean room runs
through ``larmorx._core.freesurfer_run``, the code of ``larmorx freesurfer mris_ca_label``. With
``--upstream-defects reproduce`` it must give FreeSurfer's exit status, both streams (the time apart) and every
file; by default it may differ only where it names the defect that it corrects.

``recorded``
    recon-all's six calls (three atlases, two hemispheres) on the six recorded heads against the annotations and
    the lines recon-all recorded; FreeSurfer does not run;
``heads``
    recon-all's call, other atlases and the options on the recorded heads, each changed by the case's seed
    (``validation/investigations/freesurfer-cleanroom-mris-ca-label/heads.py``);
``probe``
    the open probe's calls (``validation/investigations/freesurfer-mris-ca-label-probe/compare.py``): every
    option, message and failure, most on a small subject with small atlases;
``random``
    the open probe's atlases drawn at random: one to three inputs, regions without a class or a prior, singular
    covariances;
``threads``
    the same files at 1, 2, 3 and 8 threads.
"""

from __future__ import annotations

import importlib.util
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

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

SUITE = "freesurfer-mris-ca-label-clean-room"
FOLDER = (
    Path(__file__).resolve().parents[3] / "investigations" / "freesurfer-cleanroom-mris-ca-label"
)
TOOL = "mris_ca_label"
#: The probe's cases of the smoke tier: one of each kind of option, message and failure.
SMOKE = ("one", "all", "three", "averages2", "few-examples", "sphere-of-another-size", "probabilities", "minarea-half",
         "novar", "nbrs3", "table", "read-path", "read-missing", "out-gii", "out-mgz", "bad-magic", "no-sphere",
         "no-label", "ml-annot", "noargs", "version-and-more", "unknown", "last-r")  # fmt: skip
RANDOM = range(100, 160)


def heads() -> ModuleType:
    """The clean room's tool on the recorded heads; it holds the open probe (``heads().probe``)."""
    key = f"_heads_for_{TOOL}"
    if key not in sys.modules:
        kept = sys.modules.pop("probe", None)
        spec = importlib.util.spec_from_file_location(key, FOLDER / "heads.py")
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
        sys.modules.pop("probe", None)
        if kept is not None:
            sys.modules["probe"] = kept
    return sys.modules[key]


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


def work() -> Path:
    root = workspace()
    assert root is not None
    return root / "oracles" / "inputs" / SUITE


def larmorx(args: list[str], env: dict[str, str], cwd: Path, mode: str, threads: int = 2) -> subprocess.CompletedProcess:  # fmt: skip
    """The clean room as the command line runs it."""
    from larmorx import _core

    env = env | {"OMP_NUM_THREADS": str(threads), "LARMORX_UPSTREAM_DEFECTS": mode}
    return subprocess.CompletedProcess(
        args, *_core.freesurfer_run(TOOL, args, list(env.items()), str(cwd))
    )


def apart(theirs: subprocess.CompletedProcess, ours: subprocess.CompletedProcess, folders: tuple[Path, Path],
          given: set[str], streams: bool = True) -> tuple[list[str], list[str]]:  # fmt: skip
    """What two runs in ``folders`` differ in, and the defects larmorx named. ``given``: the files that were there."""
    probe = heads().probe
    a, b = (probe.status(p.returncode) for p in (theirs, ours))
    off = [] if a == b else [f"exit status {a} / {b}"]
    err, notes = probe.split_notices(ours.stderr)
    both = ((theirs.stdout, ours.stdout, "standard output"), (theirs.stderr, err, "standard error"))
    for x, y, what in both if streams else ():
        x, y = (
            probe.mask(t).replace(str(d), "<folder>").replace("\0", "")
            for t, d in zip((x, y), folders, strict=True)
        )
        # (larmorx has made relative names whole where a message comes from the library's readers and writers)
        x, y = (t.replace("<folder>/", "").replace("./", "") for t in (x, y))
        if x != y:
            pairs = zip(x.splitlines(), y.splitlines(), strict=False)
            first = next((f"{p!r} / {q!r}" for p, q in pairs if p != q), "one is longer")
            off.append(f"{what}: {first[:240]}")
    wrote = [probe.files_of(d, given) for d in folders]
    if sorted(wrote[0]) != sorted(wrote[1]):
        off.append(f"files {sorted(wrote[0])} / {sorted(wrote[1])}")
    for name in sorted(set(wrote[0]) & set(wrote[1])):
        if why := heads().difference(wrote[0][name], wrote[1][name]):
            off.append(f"{name}: {why[:200]}")
    return off, [n for n in notes if n.startswith("FS-")]


def beside(checks: CheckList, words: list[str], env: dict[str, str], folder: Callable[[str], Path], root: Path,
           runner: str, memory: bool = False) -> None:  # fmt: skip
    """FreeSurfer's program beside the clean room in both modes, each in a folder that ``folder`` makes (its working
    folder; ``root`` levels above it hold the files). ``memory``: FreeSurfer's lines hold what its memory held."""
    probe = heads().probe
    freesurfer_words.refuse(words, env)

    def fresh(who: str) -> tuple[Path, Path, set[str], list[str]]:
        cwd = folder(who)
        top = cwd.parent if cwd.name == "scripts" else cwd
        given = {str(p.relative_to(top)) for p in top.rglob("*") if p.is_file()}
        return cwd, top, given, [w.replace("@DIR@", str(cwd)) for w in words]

    try:
        cwd, theirs, given, argv = fresh("fs")
        policy = probe.POLICY.but_never("prints memory contents" if memory else "")
        done = oracle_cache.run([TOOL, *argv], env=env, cwd=cwd, outputs=[theirs], policy=policy, timeout=1800,
                                runner=runner, inputs=sorted(p for p in theirs.rglob("*") if p.is_file()))  # fmt: skip
        corrected: list[str] = []
        for mode in ("reproduce", "fix"):
            cwd, mine, _, argv = fresh(mode)
            ours = larmorx(argv, env, cwd, mode)
            off, notes = apart(done, ours, (theirs, mine), given, not memory)
            if mode == "reproduce":
                checks("reproduce: FreeSurfer's exit status, streams and files", not off, detail="; ".join(off)[:500])  # fmt: skip
            else:
                corrected = notes if off else []
                checks("by default: FreeSurfer's, or a defect named", not off or bool(notes), detail="; ".join(off)[:500])  # fmt: skip
        if corrected and all(c.passed for c in checks.checks):
            raise Outcome(EXPECTED, f"corrected by default: {', '.join(corrected)}")
    finally:
        shutil.rmtree(root, ignore_errors=True)


def run_heads(case: Case, checks: CheckList) -> None:
    tool, name, root = heads(), case.payload, work() / case.id
    head, hemi, atlas, text = tool.CASES[name]
    beside(checks, tool.words(text, hemi, atlas), tool.environment(),
           lambda who: tool.inputs(root / who, head, hemi, name), root, "mris-ca-label-heads")  # fmt: skip


def small(d: Path, which: str) -> None:
    """The open probe's small subject or its recorded head, in ``d``."""
    probe = heads().probe
    d.mkdir(parents=True)
    (probe.make_small if which == "small" else probe.make_big)(probe.workspace(), d)


def run_probe(case: Case, checks: CheckList) -> None:
    probe, root = heads().probe, work() / case.id
    which, words, seed = case.payload

    def folder(who: str) -> Path:
        d = root / who
        shutil.rmtree(d, ignore_errors=True)
        small(d, which)
        if seed is not None:
            probe.random_atlas(probe.workspace(), d / "random.gcs", seed)
        return d

    env = heads().environment() | {"SUBJECTS_DIR": "."}
    words = [w.replace("@FS@", str(probe.workspace() / probe.FS_HOME)) for w in words]
    name = case.id.removeprefix("probe-")
    beside(checks, words, env, folder, root, "mris-ca-label-probe", name in probe.MEMORY)


def run_recorded(case: Case, checks: CheckList) -> None:
    tool, head, root = heads(), case.payload, work() / case.id
    probe, src = tool.probe, tool.subject(case.payload)
    try:
        for hemi in ("lh", "rh"):
            for name, atlas in tool.ATLASES.items():
                cwd = tool.inputs(root, head, hemi, None)
                p = larmorx(
                    tool.words(tool.CALL, hemi, atlas), tool.environment(), cwd, "reproduce", 4
                )
                made = cwd.parent / "label" / f"{hemi}.out.annot"
                why = tool.difference(src / "label" / f"{hemi}.{name}.annot", made) if made.is_file() else "none"  # fmt: skip
                checks(f"{hemi}.{name}.annot: recon-all's, every vertex and the colours", p.returncode == 0 and not why, detail=why)  # fmt: skip
                theirs, mine = tool.lines(src, f"{hemi}.{name}.annot", p)
                n = sum(a != b for a, b in zip(theirs, mine, strict=False)) + abs(len(theirs) - len(mine))  # fmt: skip
                checks(f"{hemi}.{name}.annot: recon-all's {len(theirs)} lines", bool(theirs) and n == 0, detail=f"{n} lines differ")  # fmt: skip
        assert probe is not None
    finally:
        shutil.rmtree(root, ignore_errors=True)


def run_threads(case: Case, checks: CheckList) -> None:
    tool, root = heads(), work() / case.id
    probe = tool.probe
    calls = {
        "small": next(w for n, w in probe.SMALL if n == "two"),
        "big": next(w for n, w in probe.BIG if n == "recon"),
    }
    env = tool.environment() | {"SUBJECTS_DIR": "."}
    try:
        for which, words in calls.items():
            words = [w.replace("@FS@", str(probe.workspace() / probe.FS_HOME)) for w in words]
            first = None
            for n in (1, 2, 3, 8):
                d = root / f"{which}-{n}"
                small(d, which)
                given = {str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()}
                ours = larmorx(words, env, d, "fix", n)
                if first is None:
                    first = (ours, d)
                    checks(f"{which}: exit status 0", ours.returncode == 0, detail=ours.stderr[-300:])  # fmt: skip
                    continue
                off, _ = apart(first[0], ours, (first[1], d), given)
                off = [t for t in off if not t.startswith("standard error")]
                checks(f"{which}, {n} threads: the same files and output", not off, detail="; ".join(off)[:300])  # fmt: skip
    finally:
        shutil.rmtree(root, ignore_errors=True)


RUN = {
    "recorded": run_recorded,
    "heads": run_heads,
    "probe": run_probe,
    "random": run_probe,
    "threads": run_threads,
}


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    import numpy as np

    tool = heads()
    probe, out = tool.probe, []

    def add(name: str, category: str, what: str, payload: object, smoke: bool) -> None:
        if in_tier("smoke" if smoke else "standard", tier):
            out.append(Case(name, category, what, payload))

    for head in tool.HEADS:
        add(f"recorded-{head}", "recorded", "recon-all's six calls on the recorded head", head, head == "ds005454")  # fmt: skip
    for name, (head, hemi, atlas, args) in tool.CASES.items():
        add(f"heads-{name}", "heads", f"`{args.format(h=hemi, atlas=atlas)}` on {head}, changed by a seed", name, name == "recon-dkt")  # fmt: skip
    for which, all_ in (("small", probe.SMALL), ("big", probe.BIG)):
        for name, words in all_:
            what = f"`{' '.join(words)}`" if words else "no arguments"
            add(f"probe-{which}-{name}", "probe", what, (which, words, None), which == "small" and name in SMOKE)  # fmt: skip
    for seed in RANDOM:
        words = probe.random_words(np.random.default_rng(seed))
        add(f"random-{seed}", "random", f"`{' '.join(words)}`", ("small", words, seed), seed < RANDOM.start + 4)  # fmt: skip
    add("threads", "threads", "1, 2, 3 and 8 threads", None, True)
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_ca_label: the clean room",
        tool="larmorx freesurfer mris_ca_label (the clean room, crates/larmorx-fs-atlas)",
        reference="FreeSurfer 8.2.0's mris_ca_label, on the same input (oracle cache), and recon-all's recorded steps",
        thresholds=[
            ("recon-all's six calls on six heads: the annotations", "recon-all's, every vertex"),
            ("recon-all's calls: the output", "recon-all's, line by line, but for the time"),
            ("every option, atlas and failure", "FreeSurfer's exit status, output, messages and files with --upstream-defects reproduce"),
            ("the default", "the same, or a defect named"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="A program-level clean room that rounds where FreeSurfer's rounding decides, so every vertex can be asked "
        "for. How it was found: `validation/investigations/freesurfer-cleanroom-mris-ca-label/README.md`. `-v` and `-w` are "
        "written from the specification alone: no official program is given a watched vertex.",
        packages=("nibabel",),
    )  # fmt: skip


__all__ = ["available", "cases", "run_case", "suite"]
