# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_normalize``'s clean room (crate larmorx-fs-atlas, ``src/canorm``, a program-level clean room
written from ``specs/mri_ca_normalize.md``) against FreeSurfer 8.2.0's program.

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The clean room runs
through ``larmorx._core.freesurfer_run``, the code of ``larmorx freesurfer mri_ca_normalize``. With
``--upstream-defects reproduce`` it must give FreeSurfer's exit status, both streams (the time apart) and every
file's header and voxels; by default it may differ only where it names the defect that it corrects.

``recorded``
    recon-all's call on the six recorded heads against the files and the lines recon-all recorded; FreeSurfer
    does not run;
``heads``
    recon-all's call and the options on the recorded heads with FreeSurfer's own atlas, each head changed by the
    case's seed (``validation/investigations/freesurfer-cleanroom-canorm/heads.py``);
``probe``
    the open probe's calls (``validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py``): the
    command line's failures, every option and thirty drawn sets of options on a small atlas;
``small``
    more small cases (``validation/investigations/freesurfer-cleanroom-canorm/small.py``): noisy heads, every type
    of volume, odd extents, masks on another grid, several inputs;
``threads``
    the same files at 1, 2, 3 and 8 threads.
"""

from __future__ import annotations

import gzip
import importlib.util
import shutil
import sys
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

SUITE = "freesurfer-mri-ca-normalize-clean-room"
INVESTIGATIONS = Path(__file__).resolve().parents[3] / "investigations"
TOOL = "mri_ca_normalize"
SEED = 1
#: The probe's cases of the smoke tier: no arguments, the help, an unknown option, a missing value, two inputs, and
#: one of each kind of option.
SMOKE_PROBE = (0, 2, 10, 13, 20, 23, 26, 32, 39, 41, 47, 53, 58, 61, 63, 67, 81, 82)
SMOKE_SMALL = ("noise-1", "far-3", "seg-ushort", "odd-real", "several-real", "long-sides")


def _module(name: str, *path: str) -> ModuleType:
    key = f"_{name}_for_{TOOL}"
    if key not in sys.modules:
        spec = importlib.util.spec_from_file_location(key, INVESTIGATIONS.joinpath(*path))
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
    return sys.modules[key]


def _heads() -> ModuleType:
    return _module("heads", "freesurfer-cleanroom-canorm", "heads.py")


def _small() -> ModuleType:
    folder = str(INVESTIGATIONS / "freesurfer-cleanroom-canorm")
    if folder not in sys.path:
        sys.path.insert(0, folder)  # (small.py takes the probe from heads.py)
    return _module("small", "freesurfer-cleanroom-canorm", "small.py")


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


def larmorx(args: list[str], env: dict[str, str], cwd: Path, mode: str, threads: int = 2) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    env = env | {"OMP_NUM_THREADS": str(threads), "LARMORX_UPSTREAM_DEFECTS": mode}
    return _core.freesurfer_run(TOOL, args, list(env.items()), str(cwd))


def _without_empty_frames(file: Path) -> Path:
    """The volume ``file``, a copy of the case's, without its frames' tag where that holds nothing (FS-441: of a volume
    without frames, which `-c` writes when no control point is asked for, FreeSurfer writes it or not by what its memory
    holds: 339 or 351 bytes in seven runs of one call)."""
    if file.suffix == ".mgz":
        raw = gzip.decompress(file.read_bytes())
        empty = b"\x00\x00\x00\x2a" + bytes(8)
        if raw[:4] == b"\x00\x00\x00\x01" and raw[16:20] == bytes(4) and raw.endswith(empty):
            file.write_bytes(gzip.compress(raw.removesuffix(empty)))
    return file


def _apart(probe: ModuleType, a: tuple, b: tuple, folders: tuple[Path, Path], before: tuple[dict, dict]) -> list[str]:  # fmt: skip
    """What two runs differ in: FreeSurfer's (``a``) and the clean room's."""
    off = [] if a[0] == b[0] else [f"exit status {a[0]} / {b[0]}"]
    for k, what in ((1, "standard output"), (2, "standard error")):
        x, y = (
            probe.mask(run[k], port, folder)
            for run, port, folder in zip((a, b), (False, True), folders, strict=True)
        )
        # (larmorx has made relative names whole where a message comes from the volumes' writer)
        x, y = (text.replace("<folder>/", "") for text in (x, y))
        if x != y:
            pairs = zip(x.splitlines(), y.splitlines(), strict=False)
            first = next((f"{p!r} / {q!r}" for p, q in pairs if p != q), "one is longer")
            off.append(f"{what}: {first[:200]}")
    wrote = [probe.written(d, was) for d, was in zip(folders, before, strict=True)]
    if sorted(wrote[0]) != sorted(wrote[1]):
        off.append(f"files {sorted(wrote[0])} / {sorted(wrote[1])}")
    ctx = probe.fsfiles.Context(any_directory=True)
    for name in sorted(set(wrote[0]) & set(wrote[1])):
        x, y = (_without_empty_frames(w[name]) for w in wrote)
        c = probe.fsfiles.compare(x, y, ctx, name=Path(name).name)
        if not c.same:
            off.append(f"{name}: {c.verdict} {c.detail[:200]}")
    return off


def _beside(checks: CheckList, probe: ModuleType, case: object, source: Path, root: Path, home: Path, runner: str) -> None:  # fmt: skip
    """FreeSurfer's program beside the clean room in both modes, each in a copy of the case's folder."""
    env = probe.base_env(home) | case.env | {"FS_PROBE_ARGS": " ".join(case.args)}
    shutil.rmtree(root, ignore_errors=True)
    try:
        theirs = root / "official"
        before = probe.prepare(source, theirs, case)
        given = sorted(p for p in theirs.rglob("*") if p.is_file())
        given += [Path(a) for a in case.args if a.startswith("/") and Path(a).is_file()]
        freesurfer_words.refuse(case.args, case.env)
        done = oracle_cache.run([TOOL, *case.args], env=env, cwd=theirs, outputs=[theirs], policy=probe.POLICY,
                                timeout=1800, runner=runner, inputs=given)  # fmt: skip
        official = (probe.status(done.returncode), done.stdout, done.stderr)
        undefined: list[str] = []
        corrected: list[str] = []
        for mode in ("reproduce", "fix"):
            mine = root / mode
            was = probe.prepare(source, mine, case)
            got = larmorx(case.args, env, mine, mode)
            off = _apart(probe, official, got, (theirs, mine), (before, was))
            notices = probe.notices(got[2])
            if mode == "reproduce":
                undefined = sorted(set(notices) & probe.NOT_COMPARABLE) if off else []
                checks("reproduce: FreeSurfer's exit status, streams and files", not off or bool(undefined),
                       detail="; ".join(off)[:500])  # fmt: skip
            else:
                corrected = notices if off else []
                checks("by default: FreeSurfer's, or a defect named", not off or bool(notices), detail="; ".join(off)[:500])  # fmt: skip
        passed = all(c.passed for c in checks.checks)
        if undefined and passed:
            raise Outcome(
                EXPECTED, f"{', '.join(undefined)}: FreeSurfer's result is what its memory held"
            )
        if corrected and passed:
            checks(f"corrected by default: {', '.join(corrected)}", True)
    finally:
        shutil.rmtree(root, ignore_errors=True)


def run_probe(case: Case, checks: CheckList) -> None:
    probe = _heads().probe
    ws = workspace()
    home = ws / "oracles" / "inputs" / "fs-canorm-open" / f"work-candidate-{SEED}"
    one = probe.cases(SEED, 30)[case.payload]
    _beside(checks, probe, one, probe.inputs(ws, SEED), work() / case.id, home, "fs-canorm-open")


def run_small(case: Case, checks: CheckList) -> None:
    small = _small()
    probe = small.probe
    root = workspace() / "oracles" / "inputs" / "fs-canorm-small"
    small.inputs(root)
    one = probe.Case(small.CASES[case.payload].split(), folder="s")
    _beside(checks, probe, one, root, work() / case.id, root, "fs-canorm-small")


def run_heads(case: Case, checks: CheckList) -> None:
    heads, name = _heads(), case.payload
    root = workspace() / "oracles" / "inputs" / "fs-canorm-heads"
    source = root / "in-suite" / name
    try:
        heads.inputs(source, name)
        words = [w.replace("{atlas}", heads.atlas()) for w in heads.CASES[name][1].split()]
        one = heads.probe.Case(words, folder=f"in-suite/{name}")
        _beside(checks, heads.probe, one, root, work() / case.id, root, "fs-canorm-heads")
    finally:
        shutil.rmtree(source, ignore_errors=True)


def run_recorded(case: Case, checks: CheckList) -> None:
    heads = _heads()
    probe, subject = heads.probe, heads.subject(case.payload)
    folder = work() / case.id
    shutil.rmtree(folder, ignore_errors=True)
    try:
        (folder / "transforms").mkdir(parents=True)
        for f in ("nu.mgz", "brainmask.mgz", "transforms/talairach.lta"):
            shutil.copyfile(subject / "mri" / f, folder / f)
        argv = heads.CALL.replace("{atlas}", heads.atlas()).split()
        code, out, err = larmorx(argv, probe.base_env(folder), folder, "reproduce", 4)
        checks("exit status 0", code == 0, detail=(out + err)[-300:])
        ctx = probe.fsfiles.Context(any_directory=True)
        for f in ("norm.mgz", "ctrl_pts.mgz"):
            if (folder / f).is_file():
                c = probe.fsfiles.compare(subject / "mri" / f, folder / f, ctx, name=f)
                checks(f"{f}: recon-all's header and every voxel", c.same, detail=f"{c.verdict} {c.detail[:300]}")  # fmt: skip
            else:
                checks(f"{f}: written", False)
        log = (subject / "scripts/recon-all.log").read_text(encoding="utf-8", errors="replace")
        theirs, mine = heads.lines_of_the_step(log), heads.lines_of_the_step(out)
        n = sum(a != b for a, b in zip(theirs, mine, strict=False)) + abs(len(theirs) - len(mine))
        checks(f"the output: recon-all's {len(theirs)} lines", bool(theirs) and n == 0, detail=f"{n} lines differ")  # fmt: skip
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def run_threads(case: Case, checks: CheckList) -> None:
    small = _small()
    probe = small.probe
    root = workspace() / "oracles" / "inputs" / "fs-canorm-small"
    small.inputs(root)
    folder = work() / case.id
    try:
        for args in ("-n 2 -c c.mgz -fsamples fs.mgz -mask mask.mgz noise1.mgz atlas.gca init.lta out.mgz",
                     "-aseg aseg.mgz 0.5 -f control.dat -mask oddmask.mgz oddreal.mgz atlas.gca init.lta out.mgz",
                     "-n 1 -mask mask.mgz flash20.mgz flash25.mgz atlas_flash2.gca init.lta a.mgz b.mgz"):  # fmt: skip
            one = probe.Case(args.split(), folder="s")
            first = None
            for n in (1, 2, 3, 8):
                here = folder / str(n)
                before = probe.prepare(root, here, one)
                got = larmorx(one.args, probe.base_env(root), here, "fix", n)
                if first is None:
                    first = (got, here, before)
                    checks(f"`{args}`: exit status 0", got[0] == 0, detail=got[2][-300:])
                    continue
                ours = (*got[:2], "")
                off = _apart(probe, (*first[0][:2], ""), ours, (first[1], here), (first[2], before))
                checks(f"{n} threads: the same files and output", not off, detail="; ".join(off)[:300])  # fmt: skip
    finally:
        shutil.rmtree(folder, ignore_errors=True)


RUN = {
    "recorded": run_recorded,
    "heads": run_heads,
    "probe": run_probe,
    "small": run_small,
    "threads": run_threads,
}


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads, small = _heads(), _small()
    out = []

    def add(name: str, category: str, what: str, payload: object, smoke: bool) -> None:
        if in_tier("smoke" if smoke else "standard", tier):
            out.append(Case(name, category, what, payload))

    for head in heads.HEADS:
        add(f"recorded-{head}", "recorded", "recon-all's call on the recorded head", head, head == "ds005454")  # fmt: skip
    for name, (head, args) in heads.CASES.items():
        add(f"heads-{name}", "heads", f"`{args}` on {head}, changed by a seed", name, name == "edits")  # fmt: skip
    for k, one in enumerate(heads.probe.cases(SEED, 30)):
        if freesurfer_words.watching(one.args):
            continue
        what = f"`{' '.join(one.args)}`" if one.args else "no arguments"
        add(f"probe-{k:03d}", "probe", what, k, k in SMOKE_PROBE)
    for name, args in small.CASES.items():
        add(f"small-{name}", "small", f"`{args}`", name, name in SMOKE_SMALL)
    add("threads", "threads", "1, 2, 3 and 8 threads", None, True)
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_ca_normalize: the clean room",
        tool="larmorx freesurfer mri_ca_normalize (the clean room, crates/larmorx-fs-atlas)",
        reference="FreeSurfer 8.2.0's mri_ca_normalize, on the same input (oracle cache), and recon-all's recorded step",
        thresholds=[
            ("recon-all's call on six heads: the normalised head and the control points", "recon-all's, every voxel"),
            ("recon-all's call: the output", "recon-all's, line by line, but for the time"),
            ("every option, failure and type of volume", "FreeSurfer's exit status, output, messages and files with --upstream-defects reproduce"),
            ("the default", "the same, or a defect named"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="A program-level clean room that rounds where FreeSurfer's rounding decides, so every voxel can be asked "
        "for. The volumes' headers and voxels are compared, the command line with its date apart. How it was found: "
        "`validation/investigations/freesurfer-cleanroom-canorm/README.md`. The replica will be in `larmorx-freesurfer`.",
        packages=("nibabel",),
    )  # fmt: skip


__all__ = ["available", "cases", "run_case", "suite"]
