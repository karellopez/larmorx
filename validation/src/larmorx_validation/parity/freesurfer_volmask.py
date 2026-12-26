# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_volmask`` (the clean room of crate larmorx-fs-measures, written from ``specs/mris_volmask.md``)
with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with one subject made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`): a small
volume with the surfaces of two hemispheres and more surfaces by other names, those of the open probe
(``validation/investigations/freesurfer-mris-volmask-probe``) and surfaces with a side in, or a hair's breadth from, the
voxels' centres, which show the last bits of a distance and of a crossing. recon-all's own call runs on the recorded
heads. ``--verbose`` is never given (the official program's licence check could then print the licence file).
"""

from __future__ import annotations

import os
import shlex
import shutil
from pathlib import Path

import nibabel as nb
import numpy as np

from larmorx_validation.difftest import probes
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-volmask"
PROGRAM = "mris_volmask"
#: The end FreeSurfer's tree of boxes comes to at some faces without area (the specification leaves it out).
ENDS = ("FS-2431",)


def probe():
    """The open probe's module: its subjects and lines."""
    return probes._module("freesurfer-mris-volmask-probe")


def mask(text: str) -> str:
    """The seconds a run took hidden, and the lines of ``--parallel``'s threads in one order."""
    return probe().mask(text)


def surfaces(name: str, *words: str) -> str:
    return " ".join(["--surf_white", f"{name}w", "--surf_pial", f"{name}p", *words, "subj"])


def fill(where: Path) -> None:
    """The probe's subject with more surfaces and segmentations."""
    vm = probe()
    ws = workspace()
    vm.make_small(ws, where)
    surf, mri = where / "subj/surf", where / "subj/mri"
    unit, faces = vm.ball(4, ws)
    rng = np.random.default_rng(6)
    mirror = vm.AFFINE.copy()
    mirror[0] *= -1
    info = vm.geometry(mirror, vm.DIMS)
    for name, noise in (("exact", (0, 0)), ("hair", (1e-3, 3e-5)), ("breath", (3e-8, 1e-6))):
        for hemi, slope in (("lh", 0.0), ("rh", 0.5)):
            for kind, eps in zip("wp", noise, strict=True):
                xy = unit[:, :2] * (9, 13) + (22, 20) + rng.normal(size=(len(unit), 2)) * 0.05
                xy = np.round(xy * 64) / 64
                plane = 18 + (xy[:, 0] - 22) * slope
                top = plane + eps * rng.normal(size=len(unit))
                z = np.where(unit[:, 2] > 0, top, plane + 6 * unit[:, 2])
                vm.save_surface(surf / f"{hemi}.{name}{kind}", np.c_[xy, z], faces)
                vm.save_surface(surf / f"{hemi}.m{name}{kind}", np.c_[xy, z], faces, info)
    seg = np.asarray(nb.load(mri / "aseg.mgz").dataobj)
    types = {"short": (np.int16, 0), "int": (np.int32, 0), "float": (np.float32, 0.0), "half": (np.float32, 0.5), "below": (np.float32, -0.25)}  # fmt: skip
    for name, (kind, add) in types.items():
        nb.save(nb.MGHImage((seg + add).astype(kind), vm.AFFINE), mri / f"{name}.mgz")
    nb.save(nb.MGHImage(np.stack([seg, seg[::-1]], axis=3), vm.AFFINE), mri / "two.mgz")
    (where / "closed").mkdir()


PLANES = ("exact", "hair", "breath")
SHAPES = ("cross", "near", "low", "part", "out", "turn", "other", "none", "mirror", "flat")
LABELS = "--label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42"
VALUES = {
    "label_background": ("5", "x", "256"), "label_left_white": ("300", "0", "x7", "7x", "+7", "-0", "-1"), "label_left_ribbon": ("0", "20"), "label_right_white": ("-1", "9"), "label_right_ribbon": ("4",),
    "cap_distance": ("1", "0.5", "8", "0", "-2", "x", "nan", "1.0000001", "0.9999999", "4", "4.5", "0x1p4", "2147483648", "1e10", "1e30", "inf"),
    "aseg_name": ("aseg.presurf", "float2", "shifted", "coarse", "nosuch", "short"), "out_root": ("mask", "a/b", "../x"), "surf_white": ("nosuch", "onlyleft", "../surf/white"), "surf_pial": ("nosuch", "white"),
    "sd": (".", "nosuch", "''"),
}  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing names and values", [
        "", "--help", "--usage", "--help --save_ribbon subj", "--version", "-version", "--all-info", "--version subj", "--zz subj", "-- subj", "-save_ribbon subj", "subj other", "subj --save_ribbon", "--save_ribbon", "nobody", "--Save_Ribbon subj",
        *(f"--{o}" for o in VALUES), *(f"--save_ribbon --{o}" for o in ("cap_distance", "sd"))]),
    "options": ("every option with a value", [f"--{o} {v} --save_distance --save_ribbon subj" for o, values in VALUES.items() for v in values]),
    "flags": ("the options without a value, and several together", [
        "subj", "--save_ribbon subj", "--save_distance subj", "--save_distance --save_ribbon --parallel subj", f"--aseg_name aseg.presurf {LABELS} --save_ribbon --parallel subj", f"{LABELS} subj", "--label_background 5 --save_ribbon subj", "--label_background 5 subj",
        *(f"{h} {o} subj" for h in ("--lh-only", "--rh-only", "--lh-only --rh-only") for o in ("", "--save_ribbon --save_distance", "--parallel --save_ribbon", "--edit_aseg")), "--out_root " + "o" * 230 + " --save_ribbon --save_distance subj"]),
    "surfaces": ("surfaces that cross themselves, lie across and outside the volume, are turned inside out, have another geometry or none", [surfaces(s, "--save_distance", "--save_ribbon", *o) for s in SHAPES for o in ((), ("--cap_distance", "1"))] + [surfaces("nan"), surfaces("near", "--cap_distance", "12", "--save_distance")]),
    "planes": ("surfaces in, or a hair's breadth from, the voxels' centres", [surfaces(f"{m}{s}", "--save_distance", *o) for m in ("", "m") for s in PLANES for o in ((), ("--cap_distance", "1", "--save_ribbon"))]),
    "edit": ("the segmentation's cortex set from the surfaces", [f"--edit_aseg --aseg_name {n} subj" for n in ("aseg", "aseg.presurf", "short", "int", "float", "half", "below", "two", "float2", "shifted", "coarse")]
        + [surfaces(s, "--edit_aseg") for s in (*SHAPES, *PLANES, *(f"m{s}" for s in PLANES))] + ["--edit_aseg --out_root x --save_ribbon --save_distance subj"]),
}  # fmt: skip
#: Seeded heads of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (30, 1), "standard": (400, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """Two hemispheres of any size and place in the volume, crossing each other and its faces, and a line.

    One head in five has corners in quarters of a voxel, so that voxels lie exactly on its surfaces. Its distances are not asked for: the sign
    of a distance of exactly 0 is FreeSurfer's in 34 of 36 such voxels (2026-12-25), and no mask depends on it."""
    vm = probe()
    unit, faces = vm.ball(int(rng.choice([1, 2, 3])), workspace())
    round_ = rng.random() < 0.2
    for hemi in ("lh", "rh"):
        centre = rng.uniform((4, 4, 4), (40, 36, 32))
        for kind in "wp":
            at = centre + rng.normal(size=3) * 0.7
            v = vm.bumpy(unit, at, rng.uniform(2, 12), rng.uniform(0, 6), rng)
            v = np.round(v * 4) / 4 if round_ else v
            vm.save_surface(where / f"subj/surf/{hemi}.r{kind}", v, faces)
    words = [
        w for w, p in (("--save_ribbon", 0.5), ("--parallel", 0.3), ("--lh-only", 0.1)) if rng.random() < p
    ]  # fmt: skip
    if rng.random() < 0.2:
        return surfaces("r", *words, "--edit_aseg")
    if round_:
        return surfaces("r", *words)
    limit = ["--cap_distance", str(rng.choice([0.7, 1.5, 3, 5]))] if rng.random() < 0.7 else []
    return surfaces("r", *words, "--save_distance", *limit)


# ---------------------------------------------------------------- recon-all's call

GIVEN = ("surf/lh.white", "surf/lh.pial", "surf/rh.white", "surf/rh.pial", "mri/aseg.presurf.mgz", "mri/transforms/talairach.xfm")  # fmt: skip
LEFT = ("ribbon.mgz", "lh.ribbon.mgz", "rh.ribbon.mgz")


def run_head(head: Path, threads: str, checks: CheckList) -> None:
    """recon-all's own call on a head: the three masks it kept, every voxel, the header and the tags."""
    from larmorx_validation.freesurfer import files

    for mode in ("fix", "reproduce"):
        with folder(lambda where: None) as at:
            for name in GIVEN:
                if (head / name).is_file():
                    (at.where / "subj" / name).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(head / name, at.where / "subj" / name)
            line = f"--aseg_name aseg.presurf {LABELS} --save_ribbon --parallel subj"
            home = freesurfer_env()["FREESURFER_HOME"]
            env = {
                "OMP_NUM_THREADS": threads,
                "SUBJECTS_DIR": str(at.where),
                "FREESURFER_HOME": home,
            }
            (code, _, err), _ = larmorx(PROGRAM, line.split(), at.where, env, mode)
            wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
            for name in LEFT if code == 0 else ():
                mine, theirs = at.where / "subj/mri" / name, head / "mri" / name
                same = files.compare(theirs, mine, files.Context(any_directory=True), name=name)
                if not same.same:
                    wrong.append(f"{name}: {same.verdict} {same.detail}")
        checks(f"recon-all's call, {mode}", not wrong, detail="; ".join(wrong)[:900])


def _here(line: str) -> str:
    """A line with the folder's subject, and FreeSurfer's folder for its colour table."""
    home = freesurfer_env().get("FREESURFER_HOME", "")
    return f"FREESURFER_HOME={shlex.quote(home)} SUBJECTS_DIR=. {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


#: The lines as they run; one without the subjects' folder.
CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["messages"][1].append(_here("subj").replace(" SUBJECTS_DIR=.", ""))
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "memory": ENDS})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), case.payload[2], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "mri/lh.ribbon.mgz").is_file()]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h), t))
        for h, t in zip(heads, ["4", "1", "2", "8", "3"] * len(heads), strict=False)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_volmask: the clean room",
        tool="larmorx freesurfer mris_volmask (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mris_volmask, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
            ("recon-all's call", "every voxel, the header and the tags of the three masks it kept, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_volmask.md` and runs of FreeSurfer's program. Never run here: `--verbose`. Not compared: a small surface with a face whose "
        "corners coincide, at which FreeSurfer's tree of boxes mostly ends the run (FS-2431, which the specification leaves out); the sign of a distance of exactly 0, where a voxel's centre lies on a surface of round coordinates (34 of 36 such voxels equal; no mask depends on it).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, kind of surface and failure), seeded heads with seeded options, "
            "and recon-all's call on the recorded heads, on 1 to 8 threads: exit status, both streams and every file written, the distances to the last bit.",
        ],
    )  # fmt: skip
