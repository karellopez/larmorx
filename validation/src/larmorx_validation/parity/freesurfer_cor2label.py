# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_cor2label`` (the clean room of crate larmorx-fs-scripts, written from ``specs/mri_cor2label.md``) with FreeSurfer 8.2.0's program,
which is run, never opened."""

from __future__ import annotations

import contextlib
import os
import re
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_register import values
from larmorx_validation.parity.freesurfer_scripts import Kept, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-cor2label-clean-room"
PROGRAM = "mri_cor2label"


def overlay(where: Path, name: str, a: np.ndarray, kind: int = mgh.FLOAT) -> None:
    mgh.write(where / name, mgh.mgh(np.asarray(a, float).reshape(-1, 1, 1), kind=kind))


def fill(where: Path) -> None:
    """A subject with a left hemisphere's surfaces, overlays of it (patches with holes and islands, a probability, an area) and small volumes of labels and of
    numbers around 0."""
    rng = np.random.default_rng(2)
    for d in ("s1/surf", "s1/label", "d"):
        (where / d).mkdir(parents=True)
    unit, faces = sphere(3)
    n = len(unit)
    folds = 1 + 0.1 * np.sin(unit @ rng.normal(size=(3, 3)) * 3).sum(1)
    for name, radius in (("white", 40), ("orig", 30)):
        (where / f"s1/surf/lh.{name}").write_bytes(surface(unit * radius * folds[:, None], faces, 1.0))  # fmt: skip
    (where / "lh.white").write_bytes((where / "s1/surf/lh.white").read_bytes())
    away = np.arccos(np.clip(unit @ [0.0, 0.0, 1.0], -1, 1))
    patch = (away < 0.8) & (away > 0.2) | (unit[:, 0] > 0.97) | (unit[:, 1] < -0.98)
    overlay(where, "on.mgz", patch)
    overlay(where, "ints.mgz", patch * rng.integers(1, 4, n), mgh.INT)
    overlay(where, "stat.mgz", patch * rng.normal(size=n))
    overlay(where, "all.mgz", np.ones(n))
    overlay(where, "small.mgz", np.ones(5))
    prob = np.clip(1 - away / 1.5 + rng.normal(size=n) * 0.05, 0, 1)
    overlay(where, "prob.mgz", prob)
    overlay(where, "area.mgz", rng.uniform(0.5, 1.5, n))
    (where / "s1/surf/lh.thick").write_bytes(values(prob * 3, len(faces)))
    shape = (9, 7, 5)
    numbers = rng.choice([0, 0.25, -0.25, 1, 2, 12], shape)
    numbers[2, 2, 2] = np.nan
    mgh.write(where / "vol.mgz", mgh.mgh(numbers, kind=mgh.FLOAT, voxel=(1.0, 2.0, 1.5), centre=(3, -2, 1)))  # fmt: skip
    mgh.write(where / "seg.mgz", mgh.mgh(rng.choice([0, 1, 12, -3], shape), kind=mgh.INT))
    mgh.write(where / "four.mgz", mgh.mgh(rng.choice([0, 1, 12], (*shape, 2)), kind=mgh.UCHAR))
    (where / "empty.mgz").write_bytes(b"")
    (where / "bad.white").write_text("no surface\n")


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D {t}" for t in texts]


#: The surface's two names, a label in the folder.
S, F, L = "--surf s1 lh", "--surf-path lh.white", "--l ./out.label"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        "--i seg.mgz --id 1 --l ./x", f"--i on.mgz {S} --id 1 {L}", f"--i on.mgz {F} --id 1 --l x.label",
        *lines("", "--version", "--version --i seg.mgz", "--help", "--HELP", "--VERSION", "--bogus", "x", "--i", "--c", "--id", "--thresh", "--l", "--v", "--sd", "--dilate", "--erode", "--ring", "--m", "--m a", "--m a 3", "--m a x", "--opt", "--opt 1 2", "--surf", "--surf s1", "--i seg.mgz", "--l x", "--i seg.mgz --l x", "--i seg.mgz --l x --id 1 --stat",
               "--i seg.mgz --l x --thresh 1 --stat", "--i seg.mgz --id 1", "--i seg.mgz --l x --id one", "--i seg.mgz --l x --id -1", *(f"--i seg.mgz {L} --id 1 {x}" for x in ("--dilate 2", "--dilate 0", "--erode 1", "--erode 2 --remove-holes-islands", "--remove-holes-islands --dilate 1", "--ring 2", "--m m.mgz 3")))]),
    "volumes": ("points of voxels", lines(*(f"--i {v} {L}" for v in ("seg.mgz --id 12", "seg.mgz --id -3", "seg.mgz --id 0", "seg.mgz --id 7", "seg.mgz --stat", "vol.mgz --id 12", "vol.mgz --id 0", "vol.mgz --thresh 0.25", "vol.mgz --thresh -1", "vol.mgz --thresh x", "vol.mgz --stat", "four.mgz --id 12", "seg.mgz --id 12 --synthlabel")),
               "--c seg.mgz --id 12 --l out", "--i seg.mgz --id 12 --l d/out.LABEL", "--i seg.mgz --id 12 --l none/out", "--i seg.mgz --id 12 --v vol.txt", f"--i seg.mgz --id 12 --v vol.txt {L}", f"--i seg.mgz --id 12 {L} --verbose")),
    "surfaces": ("points of vertices", lines(
        f"--i on.mgz {F} --id 1 --thresh 0.5 --l out.label", f"--i on.mgz {S} --id 1 --l out", f"--i on.mgz {S} --id 1 --l out.label", f"--i on.mgz {S} orig --id 1 {L}", f"--i ints.mgz {S} --id 2 {L}", f"--i stat.mgz {S} --stat {L}", f"--i stat.mgz {S} --thresh 0.5 {L}", f"--i s1/surf/lh.thick {F} --thresh 2 {L}", f"--i small.mgz {S} --id 1 {L}",
        f"--i seg.mgz {S} --id 1 {L}", f"--i on.mgz {S} --id 9 {L}", f"--i on.mgz {S} --id 1 {L} --m mask.mgz 7", f"--i s1/surf/lh.thick {S} --thresh 1 {L} --m mask.mgz 7", f"--i on.mgz {S} --id 1 --m mask.nii.gz -2 {L} --dilate 1", f"--i on.mgz {F} --id 1 {L} --m none/m.mgz 1", f"--sd none --i on.mgz {S} --id 1 {L}", f"--i on.mgz --surf-path @D/s1/surf/lh.orig --id 1 {L}")),
    "shaped": ("a label grown, eroded, cleaned", lines(*(f"--i on.mgz {S} --id 1 {L} {x}" for x in (
        "--dilate 1", "--dilate 3", "--dilate -1", "--erode 1", "--erode 9", "--erode -2", "--dilate 2 --erode 1", "--ring 1", "--ring 3", "--ring -1", "--erode 1 --ring 2", "--dilate 1 --erode 2 --ring 1 --m mask.mgz 3", "--remove-holes-islands", "--remove-holes-islands --dilate 1", "--remove-holes-islands --erode 1 --ring 1")),
        f"--i stat.mgz {S} --stat {L} --remove-holes-islands", f"--i stat.mgz {F} --stat {L} --remove-holes-islands --dilate 1", f"--i all.mgz {S} --id 1 {L} --remove-holes-islands", f"--i stat.mgz {S} --thresh 1 {L} --remove-holes-islands")),
    "best threshold": ("the threshold looked for", lines(*(f"--i prob.mgz {S} orig --opt {x} area.mgz {L}" for x in ("100 .05", "50 .01", "1e6 .1", "0 .3", "30 2", "x .1", "100 0", "100 -1", "100 x")), f"--i prob.mgz --opt 100 .05 area.mgz {L}", f"--i prob.mgz --opt 100 .05 small.mgz {L}", f"--i prob.mgz --opt 100 .05 none.mgz {L}", f"--i vol.mgz --opt 20 .1 seg.mgz {L}", f"--i ints.mgz {S} --opt 100 .25 area.mgz {L}", f"--opt 100 .05 area.mgz --thresh 0.3 --i prob.mgz {S} {L}")),
    "defects": ("options that FreeSurfer reads wrong, files that are not there", lines(
        f"--i on.mgz --id 1 {L} --stat {F}", f"{F} --i on.mgz --id 1 {L}", f"--i on.mgz --id 1 --remove-holes-islands {F} {L}", f"--i on.mgz --m m.mgz 3 {F} --id 1 {L}", f"--i on.mgz --id 1 {S} {L} {F}", f"--i on.mgz --id 1 {S} orig {L} {F}", f"--i on.mgz --id 1 {F} {S} {L}", f"--i on.mgz --id 1 {L} --surf --stat", f"--i on.mgz --id 1 {L} --surf-path", f"--i on.mgz --id 1 {L} --surf s1", f"--i none.mgz --id 1 {L}", f"--i empty.mgz --id 1 {L}",
        f"--i on.mgz --surf-path none --id 1 {L}", f"--i on.mgz --surf s1 rh --id 1 {L}", f"--i on.mgz --surf s1 lh none --id 1 {L}", f"--i on.mgz {S} --id 1 --l none/x", "--i on.mgz --surf-path bad.white --id 1 --l ./x", f"--i on.mgz --surf-path {'x' * 2100} --id 1 {L}")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    if rng.random() < 0.3:
        words = [f"--i {one('seg.mgz', 'vol.mgz', 'four.mgz')}", one("--id 12", "--id 0", "--id 1", "--stat", "--thresh 0.3", "--thresh 1")]  # fmt: skip
        return lines(" ".join([*words, one(L, "--l d/x", "--l y.label")]))[0]
    words = [f"--i {one('on.mgz', 'ints.mgz', 'stat.mgz', 'prob.mgz', 's1/surf/lh.thick')}", one(S, f"{S} orig", F), one("--id 1", "--id 1", "--stat", "--thresh 0.2", "--thresh 1.1"), one(L, "--l x.label")]  # fmt: skip
    more = ["--remove-holes-islands", f"--dilate {rng.integers(0, 4)}", f"--erode {rng.integers(0, 3)}", f"--ring {rng.integers(0, 3)}", "--m m.mgz 4"]  # fmt: skip
    words += [more[k] for k in rng.choice(len(more), rng.integers(0, 4), replace=False)]
    # (FS-1955: FreeSurfer reads `--surf-path` right only behind an option of one value)
    behind = [w for w in words if w != F]
    behind = [behind[k] for k in rng.permutation(len(behind))]
    if F in words:
        at = next(k for k, w in enumerate(behind) if w.startswith(("--i", "--l")))
        behind.insert(at + 1, F)
    return lines(" ".join(behind))[0]


LINES = Lines(
    PROGRAM, fill, GROUPS, {"smoke": (20, 1), "standard": (400, 2)}, draw, {"memory": ("FS-1959",)}
)


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), str)


#: The call of `label-cortex` and calls with every step after it, on a recorded hemisphere.
CALLS = ("--i {t} --surf-path {w} --id 1 --thresh 0.5 --l ./out.label", "--i {t} --surf-path {w} --thresh 3 --l ./out.label --remove-holes-islands --dilate 2 --erode 1", "--i {t} --surf-path {w} --stat --l ./out.label --m m.mgz 1", "--i {t} --surf-path {w} --thresh 3.5 --l ./out.label --ring 2")  # fmt: skip


def run_heads(kept: Path, checks: CheckList) -> None:
    how: Counter[str] = Counter()
    chosen = [c.format(t=kept / f"surf/{side}.thickness", w=kept / f"surf/{side}.white") for side in ("lh", "rh") for c in CALLS]  # fmt: skip
    with folder(lambda where: None) as at:
        wrong = compare_lines(PROGRAM, chosen, at, how)
    wrong = [w.replace(f"{kept}/", "") for w in wrong]
    checks(f"{len(chosen)} calls on both hemispheres", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:1500])  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if re.search(r"-classic(-long)?$", h.parent.parent.name)]
    heads.sort(key=lambda h: (h / "surf/lh.white").stat().st_size)
    what = "label-cortex's call and others on a recorded head's thickness"
    return [*LINES.cases(tier), *(Case(f"head-{h.parent.parent.name}", "recorded", what, ("head", os.fspath(h))) for h in heads[: 1 if tier == "smoke" else None])]  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "head":
        run_heads(Path(case.payload[1]), checks)
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small volumes and overlays, and calls on the recorded heads' "
        "thickness: the label and the overlay, every byte."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_cor2label: the clean room",
        tool="larmorx freesurfer mri_cor2label (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's mri_cor2label, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_cor2label.md` and runs of FreeSurfer's program. `--v` and `--verbose` are written from the specification and compared with nothing: the rule that keeps FreeSurfer's programs from options of that name holds here too.",
        highlights=highlights,
    )  # fmt: skip
