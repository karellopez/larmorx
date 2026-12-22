# SPDX-License-Identifier: Apache-2.0
"""Parity of ``talairach_avi``'s clean room (crate larmorx-fs-classic, written from
``specs/freesurfer-talairach.md``) with FreeSurfer 8.2.0's program, judged by the rule decided
before the clean room was written (the spec's §6.3).

Written by the clean-room implementers: FreeSurfer's programs are run, never opened. The tools are
the part's own (``validation/investigations/freesurfer-cleanroom-talairach/``: ``probe.py`` makes the
inputs and runs FreeSurfer through the oracle-output cache, ``candidate.py`` compares the files'
forms). The clean room runs through ``larmorx._core.freesurfer_run``, the code of ``larmorx
freesurfer talairach_avi`` and of ``lx.freesurfer.talairach_avi``.

The cases:

``head``
    each of the six recorded heads: recon-all's call on its ``orig_nu.mgz`` and on six copies with
    voxels moved by one unit (§6.3 items 1 to 4: each run, and the means over the seven), and on
    six copies whose header is moved (item 6: the transform follows the head);
``command``
    the command line, the messages, the failures and the synthetic volumes of §2.2;
``grid``
    odd and even crops of a head, and an atlas on another grid (§4.4);
``threads``
    the same bytes at 1, 2, 3 and 8 threads (item 7), and the Python function's numbers.

The blurred image and the voxel map (item 5) are compared by ``candidate.py trial``, which needs
FreeSurfer's intermediate files (its record: ``results/candidate.json``).
"""

from __future__ import annotations

import importlib.util
import json
import os
import re
import shutil
import sys
from pathlib import Path
from types import ModuleType

import numpy as np

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.harness import (
    BOTH_ERROR,
    EXPECTED,
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-talairach"
TOOLS = (Path(__file__).resolve().parents[3]
         / "investigations" / "freesurfer-cleanroom-talairach")  # fmt: skip
ATLASGRID = "a FREESURFER_HOME of links: the key does not hold its files"

#: Cases of the smoke tier besides one head: a success per output form, and every failure.
SMOKE = ("missing_input", "no_xfm", "no_input", "unknown_option", "version", "not_an_image", "zeros",
         "atlas_711_2B", "xfm_elsewhere", "ras_order", "voxels_2mm", "log_option", "atlas_missing",
         "i_no_value", "unknown_before_input")  # fmt: skip
SMOKE_HEAD = "ds000005-sub-01"


def _tool(name: str) -> ModuleType:
    """A module of the part's folder, under a name of its own, its work folder this suite's."""
    key = f"_freesurfer_talairach_{name}"
    if key not in sys.modules:
        if str(TOOLS) not in sys.path:
            sys.path.insert(0, str(TOOLS))
        spec = importlib.util.spec_from_file_location(key, TOOLS / f"{name}.py")
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        sys.modules[key] = module
        spec.loader.exec_module(module)
        # (they import ``probe`` by its own name: one module for all, its work folder this suite's)
        sys.modules["probe"].work = work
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
            atlases: Path | None = None) -> tuple[int, str, str]:  # fmt: skip
    """The clean room as the command line runs it: exit status, standard output and error."""
    from larmorx import _core

    probe = _tool("candidate").probe
    env = [("OMP_NUM_THREADS", str(threads)), ("LARMORX_UPSTREAM_DEFECTS", mode)]
    folder = atlases or probe.fs_home() / "average"
    return _core.freesurfer_run("talairach_avi", args, env, str(cwd), str(folder))


def _fresh(folder: Path) -> Path:
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    return folder


CALL = ["--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"]


def run_head(case: Case, checks: CheckList) -> None:
    candidate = _tool("candidate")
    probe, head = candidate.probe, case.payload
    pts = probe.brain_points(head)
    rows, own = [], None
    try:
        for name in (*candidate.RUNS, *candidate.MOVES):
            seed = int(name[1:]) if name[0] == "p" else None
            move = int(name[1:]) if name[0] == "m" else None
            probe.talairach(head, name, "classic-1thread", seed, move=move)
            theirs = work() / "heads" / head / name / "mri"
            mine = _fresh(work() / "heads" / head / name / "larmorx")
            os.symlink(theirs / "orig_nu.mgz", mine / "orig_nu.mgz")
            code, out, err = larmorx(CALL, mine)
            checks(f"{name}: exit status 0, nothing on standard error", (code, err) == (0, ""),
                   detail=f"exit {code}: {out[-300:]} {err[-300:]}")  # fmt: skip
            if code != 0:
                continue
            c = candidate.xfm(mine / "transforms")
            if move is not None:
                moved = json.loads((theirs.parent / "MOVED.json").read_text())["move"]
                m = probe.measures(own @ np.linalg.inv(np.array(moved)), c, np.array(moved) @ pts)
                _limit(checks, f"{name}: follows the head's move, largest (mm)", m["disp_max_mm"],
                       candidate.FOLLOW_MM)  # fmt: skip
                continue
            m = probe.measures(candidate.xfm(theirs / "transforms"), c, pts)
            rows.append(m)
            _limit(checks, f"{name}: 95th percentile (mm)", m["disp_p95_mm"], candidate.RUN_P95_MM)
            _limit(checks, f"{name}: eTIV (relative)", abs(m["etiv_rel"]), candidate.RUN_ETIV)
            checks(f"{name}: not a mirror", bool(np.linalg.det(c[:3, :3]) > 0))
            a = probe.afd(mine / "transforms" / "talairach.auto.xfm")
            b = probe.afd(theirs / "transforms" / "talairach.auto.xfm")
            checks(f"{name}: talairach_afd's verdict", a["ok"] == b["ok"], detail=f"{a} / {b}")
            official = (theirs.parent / "run0.log").read_text()
            official = official.split("--- standard output\n")[1].split("--- standard error")[0]
            forms = candidate.forms(mine / "transforms", theirs / "transforms", out, official)
            wrong = [k for k, v in forms.items() if not v]
            checks(f"{name}: the files', messages' and log's forms", not wrong, detail=f"{wrong}")
            if name == "recorded":
                own = c
                q, o = (candidate.quality(p / "transforms" / "talairach_avi.log")
                        for p in (mine, theirs))  # fmt: skip
                far = max(abs(x - y) for x, y in zip(q["curvatures"], o["curvatures"], strict=True))
                checks("recon-all's QA: the twelve curvatures, largest difference", True, metric="abs",
                       value=far, threshold="reported")  # fmt: skip
                checks("recon-all's QA: eta", True, metric="abs", value=abs(q["eta"] - o["eta"]),
                       threshold="reported", detail=f"{q['eta']} / {o['eta']}")  # fmt: skip
        mean = {k: float(np.mean([abs(r[k]) for r in rows]))
                for k in ("disp_mean_mm", "disp_p95_mm", "etiv_rel")}  # fmt: skip
        _limit(
            checks,
            "the seven runs: mean displacement (mm)",
            mean["disp_mean_mm"],
            candidate.MEAN_MM,
        )
        _limit(
            checks, "the seven runs: 95th percentile (mm)", mean["disp_p95_mm"], candidate.P95_MM
        )
        _limit(checks, "the seven runs: eTIV (relative)", mean["etiv_rel"], candidate.ETIV_MEAN)
        checks("largest displacement of a run (mm)", True, metric="max", threshold="reported",
               value=round(max(r["disp_max_mm"] for r in rows), 4))  # fmt: skip
    finally:
        shutil.rmtree(work() / "heads" / head, ignore_errors=True)


def _limit(checks: CheckList, name: str, value: float, limit: float) -> None:
    checks(name, value <= limit, metric="max", value=float(f"{value:.3g}"), threshold=limit,
           detail=f"{value:.6g} against {limit:g}")  # fmt: skip


def run_command(case: Case, checks: CheckList) -> None:
    candidate = _tool("candidate")
    probe, name = candidate.probe, case.payload
    theirs, mine = (_fresh(work() / "cases" / name / side) for side in ("freesurfer", "larmorx"))
    try:
        args = probe._case_inputs(theirs, name)
        for f in theirs.iterdir():
            os.symlink(f, mine / f.name)
        done = probe.run(
            ["talairach_avi", *args], theirs, "fs-talairach-cleanroom-cases", timeout=900
        )
        official = done.text("stdout")
        code, out, err = larmorx(args, mine)
        left, want = (sorted(str(p.relative_to(d)) for p in d.rglob("*") if p.is_file())
                      for d in (mine, theirs))  # fmt: skip
        same = {
            "exit status": (code == done.returncode, f"{code} / {done.returncode}"),
            "standard output": (candidate.masked(out) == candidate.masked(official),
                                f"{out[-300:]!r} / {official[-300:]!r}"),
            "files left": (left == want, f"{left} / {want}"),
        }  # fmt: skip
        transform = next((f for f in want if f.endswith(".xfm")), None)
        if transform is not None and code == 0:
            m = probe.measures(probe.read_xfm(theirs / transform), probe.read_xfm(mine / transform),
                               probe.brain_points(SMOKE_HEAD))  # fmt: skip
            ok = m["disp_mean_mm"] <= candidate.MEAN_MM and m["disp_p95_mm"] <= candidate.P95_MM
            same["transform"] = (ok, f"mean {m['disp_mean_mm']:.4f} mm, 95th percentile {m['disp_p95_mm']:.4f}")  # fmt: skip
        why = candidate.EXPECTED.get(name, {})
        met = []
        for what, (ok, detail) in same.items():
            reason = why.get({"exit status": "status", "standard output": "stdout",
                              "files left": "files"}.get(what, what))  # fmt: skip
            if not ok and reason:
                met.append(reason)
                detail = f"expected ({reason}): {detail}"
            checks(what, ok or reason is not None, detail=detail)
        if name == "ras_order":
            _voxel_order(checks, candidate, theirs, mine, args)
        if all(c.passed for c in checks.checks):
            if met:
                raise Outcome(EXPECTED, "; ".join(dict.fromkeys(met)))
            if code != 0:
                raise Outcome(BOTH_ERROR, (out.splitlines() or ["the help text"])[0])
        del err
    finally:
        shutil.rmtree(work() / "cases" / name, ignore_errors=True)


def _voxel_order(checks: CheckList, candidate: ModuleType, theirs: Path, mine: Path,
                 args: list[str]) -> None:  # fmt: skip
    """§6.3 item 6: the head stored in RAS order gives its conformed copy's transform, and
    FreeSurfer's mirrored one reproduced."""
    probe = candidate.probe
    pts = probe.brain_points(SMOKE_HEAD)
    corrected = probe.read_xfm(mine / args[3])
    shutil.copyfile(probe.subject_mri(SMOKE_HEAD) / "orig_nu.mgz", mine / "conformed.mgz")
    larmorx(["--i", "conformed.mgz", "--xfm", "c/t.xfm"], mine)
    m = probe.measures(probe.read_xfm(mine / "c" / "t.xfm"), corrected, pts)
    _limit(checks, "corrected (FS-1730): the conformed head's transform, largest (mm)",
           m["disp_max_mm"], candidate.FOLLOW_MM)  # fmt: skip
    larmorx([*args[:3], "r/t.xfm"], mine, mode="reproduce")
    m = probe.measures(probe.read_xfm(theirs / args[3]), probe.read_xfm(mine / "r" / "t.xfm"), pts)
    _limit(checks, "reproduced: FreeSurfer's mirrored transform, mean (mm)", m["disp_mean_mm"],
           candidate.MEAN_MM)  # fmt: skip
    _limit(checks, "reproduced: 95th percentile (mm)", m["disp_p95_mm"], candidate.P95_MM)


def run_grid(case: Case, checks: CheckList) -> None:
    kind, what = case.payload
    (_crop if kind == "crop" else _small_atlas)(what, checks)


def _crop(high: tuple[int, int, int], checks: CheckList) -> None:
    candidate, grid = _tool("candidate"), _tool("atlasgrid")
    probe = candidate.probe
    folder = _fresh(work() / "crops" / "x".join(map(str, high)))
    try:
        grid.write_crop(folder / "in.mgz", SMOKE_HEAD, high)
        args = ["--i", "in.mgz", "--xfm", "out/t.xfm"]
        probe.run(["talairach_avi", *args], folder, "fs-talairach-cleanroom-odd",
                  inputs=[*probe.atlas_inputs(), folder / "in.mgz"], outputs=[folder / "out"])  # fmt: skip
        code, out, _ = larmorx(["--i", "in.mgz", "--xfm", "mine/t.xfm"], folder)
        checks("exit status 0", code == 0, detail=out[-300:])
        m = probe.measures(probe.read_xfm(folder / "out" / "t.xfm"),
                           probe.read_xfm(folder / "mine" / "t.xfm"), probe.brain_points(SMOKE_HEAD))  # fmt: skip
        _limit(checks, "mean displacement (mm)", m["disp_mean_mm"], candidate.MEAN_MM)
        _limit(checks, "95th percentile (mm)", m["disp_p95_mm"], candidate.P95_MM)
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def _small_atlas(small_mask: bool, checks: CheckList) -> None:
    candidate, grid = _tool("candidate"), _tool("atlasgrid")
    probe = candidate.probe
    folder = _fresh(work() / "small-atlas" / ("small-mask" if small_mask else "standard-mask"))
    try:
        home = folder / "home"
        files = grid.linked_home(home, small_mask)
        grid.write_head(folder / "in.mgz")
        args = ["--i", "in.mgz", "--xfm", "out/t.xfm", "--atlas", "small"]
        done = probe.run(["talairach_avi", *args], folder, "fs-talairach-cleanroom-atlasgrid",
                         inputs=[*probe.atlas_inputs(), *files, folder / "in.mgz"],
                         env_extra={"FREESURFER_HOME": str(home), "FREESURFER": str(home)},
                         never=ATLASGRID)  # fmt: skip
        result = {}
        for mode in ("reproduce", "fix"):
            args[3] = f"{mode}/t.xfm"
            result[mode] = larmorx(args, folder, mode=mode, atlases=home / "average")
            code = result[mode][0]
            checks(f"{mode}: exit status", code == done.returncode, detail=f"{code} / {done.returncode}")  # fmt: skip
        if not small_mask:
            for d in ("out", "fix"):
                log = (folder / d / "talairach_avi.log").read_text()
                checks(f"{d}: the log's mismatch line", bool(re.search(r"_mask mismatch$", log, re.M)))  # fmt: skip
            raise Outcome(BOTH_ERROR, result["fix"][1].splitlines()[0])
        for mode, d in grid.distances(folder / "out" / "t.xfm", folder).items():
            _limit(checks, f"{mode}: mean displacement (mm)", d["mean"], candidate.MEAN_MM)
            _limit(checks, f"{mode}: largest (mm)", d["max"], candidate.P95_MM)
            checks(f"{mode}: FS-1736 named", "FS-1736" in result[mode][2])
    finally:
        shutil.rmtree(folder, ignore_errors=True)


GRIDS = (
    ("crop-248x248x248", "a head cropped to even sizes", (252, 254, 250)),
    ("crop-247x248x248", "odd along the first axis", (251, 254, 250)),
    ("crop-248x247x248", "odd along the second axis", (252, 253, 250)),
    ("crop-248x248x247", "odd along the third axis", (252, 254, 249)),
    ("crop-247x247x247", "odd along every axis", (251, 253, 249)),
)


def run_threads(case: Case, checks: CheckList) -> None:
    candidate = _tool("candidate")
    probe = candidate.probe
    folder = _fresh(work() / "threads")
    try:
        head = probe.subject_mri(SMOKE_HEAD) / "orig_nu.mgz"
        os.symlink(head, folder / "orig_nu.mgz")
        first: list | None = None
        for n in (1, 2, 3, 8):
            code, _, _ = larmorx(CALL, folder, threads=n)
            t = folder / "transforms"
            log = re.sub(r"(?m)^(.* at |start time|end\t\ttime|[A-Z][a-z]{2} [A-Z][a-z]{2} ).*$", "",
                         (t / "talairach_avi.log").read_text())  # fmt: skip
            got = [*((t / f).read_bytes() for f in ("talairach.auto.xfm", candidate.LTA, probe.VOX2VOX)), log]  # fmt: skip
            first = first or got
            checks(f"{n} thread(s): the same files and log", code == 0 and got == first)
        import larmorx as lx

        r = lx.freesurfer.talairach_avi(head, atlas_dir=probe.fs_home() / "average", n_threads=4)
        checks("lx.freesurfer.talairach_avi: the same transform",
               np.array_equal(r.xfm, probe.read_xfm(folder / "transforms" / "talairach.auto.xfm")))  # fmt: skip
    finally:
        shutil.rmtree(folder, ignore_errors=True)


RUN = {"head": run_head, "command": run_command, "grid": run_grid, "threads": run_threads}


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    candidate = _tool("candidate")
    out = []

    def add(name: str, category: str, what: str, payload: object, smoke: bool) -> None:
        if in_tier("smoke" if smoke else "standard", tier):
            out.append(Case(name, category, what, payload))

    for head in candidate.probe.HEADS:
        add(f"head-{head}", "head", "recon-all's call on seven inputs, and on six moved headers",
            head, head == SMOKE_HEAD)  # fmt: skip
    for name in candidate.probe.CASES:
        add(name, "command", f"specs/freesurfer-talairach.md §2.2: {name}", name, name in SMOKE)
    for name, what, high in GRIDS:
        add(name, "grid", what, ("crop", high), name.endswith("247x247x247"))
    add("atlas-32-8mm", "grid", "an atlas of 32³ voxels of 8 mm, its mask alike", ("atlas", True), True)  # fmt: skip
    add("atlas-32-8mm-standard-mask", "grid", "the same atlas, the standard mask", ("atlas", False), True)  # fmt: skip
    add("threads", "threads", "1, 2, 3 and 8 threads", None, True)
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    """The heads' means, and the time (``results/candidate-time.json``)."""
    rows = ["| Head | Displacement in the brain: mean / 95th percentile (mm) | eTIV | Largest displacement (mm) |",
            "|---|---|---|---|"]  # fmt: skip
    for r in results:
        value = {c.name: c.value for c in r.checks}
        if r.category == "head" and "the seven runs: eTIV (relative)" in value:
            rows.append(
                f"| {r.case.removeprefix('head-')} | {value['the seven runs: mean displacement (mm)']:.4f} / "
                f"{value['the seven runs: 95th percentile (mm)']:.4f} | "
                f"{100 * float(value['the seven runs: eTIV (relative)'] or 0):.4f} % | "
                f"{value['largest displacement of a run (mm)']} |"
            )
    out = ["**The transform against FreeSurfer's on the same input**, the means over each head's seven runs "
           "(limits 0.2 mm, 0.5 mm and 0.5 %; FreeSurfer's own change when the input's voxels move by one "
           "unit: 0.007 to 0.012 mm on average):", "", *rows, ""]  # fmt: skip
    times = TOOLS / "results" / "candidate-time.json"
    if times.exists():
        t = json.loads(times.read_text())
        f, own = t["freesurfer"], {n: t[n] for n in ("1", "4", "8")}
        out += [
            "**Time** (ds000005-sub-01, medians of five runs in turns with FreeSurfer's, other jobs on the "
            f"machine): FreeSurfer's step takes {f['elapsed_median']:.1f} s by the clock, of which six seconds "
            "are waiting (its script sleeps one second before each of its six registration stages), and "
            f"{f['cpu_median']:.1f} s of processor time; it runs on one thread at any setting. The clean "
            f"room takes {own['1']['elapsed_median']:.2f} s by the clock and {own['1']['cpu_median']:.2f} s "
            f"of processor time at one thread: {f['cpu_median'] / own['1']['cpu_median']:.0f} times less "
            "computing, which is the fair comparison; the waiting it leaves out is not a gain in speed. "
            f"At 4 and 8 threads it takes {own['4']['elapsed_median']:.2f} and "
            f"{own['8']['elapsed_median']:.2f} s by the clock.",
        ]  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer talairach_avi: the clean room",
        tool="larmorx freesurfer talairach_avi (the clean room, crates/larmorx-fs-classic)",
        reference="FreeSurfer 8.2.0's talairach_avi, on the same input (oracle cache)",
        thresholds=[
            ("displacement of the brain's voxels in MNI305 space, mean of a head's seven runs",
             "≤ 0.2 mm (mean), ≤ 0.5 mm (95th percentile): PLAN.md §11.3"),
            ("eTIV (recon-all's intracranial volume), the same mean", "≤ 0.5 %"),
            ("each run", "95th percentile ≤ 1.0 mm, eTIV ≤ 1 %, not a mirror, talairach_afd's verdict the same"),
            ("a header moved", "the transform moved alike, ≤ 0.01 mm"),
            ("exit status, messages, files, the log's lines recon-all reads", "FreeSurfer's (numbers and dates aside)"),
            ("threads", "identical files at 1, 2, 3 and 8 threads"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The limits were decided before the clean room was written "
        "(`specs/freesurfer-talairach.md` §6; FreeSurfer's own spread: §6.2). The clean room was "
        "written from black-box runs and public documents only, so its transform is not FreeSurfer's bit "
        "for bit; there is no replica (Washington University's 4dfp tools, which FreeSurfer's program "
        "runs, forbid reproducing their source). The blurred image and the voxel map against "
        "FreeSurfer's: `validation/investigations/freesurfer-cleanroom-talairach/results/candidate.json`.",
        packages=("nibabel",),
        highlights=highlights,
    )  # fmt: skip
