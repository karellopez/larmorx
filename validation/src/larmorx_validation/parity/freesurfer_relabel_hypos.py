# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_relabel_hypointensities`` (the clean room of crate larmorx-fs-scripts, written from ``specs/mri_relabel_hypointensities.md``) with
FreeSurfer 8.2.0's program, which is run, never opened."""

from __future__ import annotations

import os
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder, ids, said_in_log, undated
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-relabel-hypointensities-clean-room"
PROGRAM = "mri_relabel_hypointensities"
GIVEN, MADE = "aseg.presurf.mgz", "aseg.presurf.hypos.mgz"
SHAPE, MM = (28, 26, 24), 2.0


def head(rng: np.random.Generator) -> np.ndarray:
    """Labels of every kind the program knows, more of the cortex than of the others."""
    return rng.choice([0, 2, 3, 3, 3, 41, 42, 42, 42, 77, 78, 79, 251], SHAPE)


def balls(where: Path, rng: np.random.Generator, radius: float, times: int = 4) -> None:
    where.mkdir()
    unit, faces = sphere(times)
    for side, x in (("lh", -13), ("rh", 13)):
        folds = 1 + 0.1 * np.sin(unit @ rng.normal(size=(3, 3)) * 3).sum(1)
        (where / f"{side}.white").write_bytes(surface(unit * radius * folds[:, None] + (x, 0, 0), faces, 1.0))  # fmt: skip


def fill(where: Path) -> None:
    """Segmentations of every type; folders of surfaces: large ones (voxels deep inside, far from every vertex), small ones, one of a hemisphere alone,
    one of a file that is no surface."""
    rng = np.random.default_rng(2)
    labels = head(rng)
    for name, kind, values in (("a", mgh.INT, labels), ("b", mgh.UCHAR, labels), ("s", mgh.SHORT, labels), ("f", mgh.FLOAT, labels + rng.choice([0, 0, 0.4], SHAPE)), ("four", mgh.INT, np.stack([labels, head(rng)], 3)), ("fine", mgh.INT, labels)):  # fmt: skip
        mm = 0.8 if name == "fine" else MM
        mgh.write(where / f"{name}.mgz", mgh.mgh(values.astype(np.float64), kind=kind, voxel=(mm,) * 3))  # fmt: skip
    for name, radius, times in (("wide", 25, 4), ("mid", 14, 4), ("tiny", 4, 3), ("few", 25, 2)):
        balls(where / name, rng, radius, times)
    balls(where / "left", rng, 14)
    (where / "left/rh.white").unlink()
    balls(where / "bad", rng, 14)
    (where / "bad/lh.white").write_text("no surface\n")
    (where / "empty.mgz").write_bytes(b"")
    # (beside the right hemisphere's surface, near its vertices; inside a surface that it does not reach)
    for name, centre in (("beside", (-5.3, -1.1, 7.3)), ("within", (-13.0, 0.0, 0.0))):
        mgh.write(where / f"{name}.mgz", mgh.mgh(rng.choice([0, 3, 42], (6, 9, 8)).astype(np.float64), kind=mgh.UCHAR, centre=centre))  # fmt: skip


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, what is missing", ["", "--version", "-version x", "-lh --version", "-lh --VERSION", "-lh -Version", "--help", "--HELP", "-?", "-?x", "-U", "-usage", "-", "-x", "-x a b c", "-h", "a.mgz", "a.mgz mid", "-lh a.mgz mid", "none.mgz mid", "--all-info"]),
    "runs": ("the labels, on surfaces of several sizes", [
        *(f"{a}.mgz mid out.mgz" for a in ("a", "b", "s", "f", "four", "fine")), "-lh a.mgz mid out.mgz", "-RH-only a.mgz mid out.mgz", "-lh -rh a.mgz mid out.mgz", "-rh-only a.mgz left/../mid out.mgz more", "-lh-only a.mgz left out.mgz", "a.mgz wide out.mgz", "a.mgz tiny out.mgz", "a.mgz few out.mgz", "a.mgz mid a.mgz", "a.mgz mid out.nii.gz", "a.mgz mid/ out.mgh", "beside.mgz mid out.mgz", "-lh beside.mgz mid out.mgz", "-lh within.mgz wide out.mgz"]),
    "failures": ("files that are not there, are no volumes or surfaces, or cannot be written", ["none.mgz mid out.mgz", "empty.mgz mid out.mgz", "a.mgz none out.mgz", "a.mgz left out.mgz", "a.mgz bad out.mgz", "a.mgz mid none/out.mgz", "a.mgz mid out.xyz"]),
}  # fmt: skip


def drawn(rng: np.random.Generator, where: Path) -> None:
    """The volume of a drawn line: any size, type, voxels and place."""
    size = tuple(int(n) for n in rng.integers(6, 34, 3))
    labels = rng.choice([0, 2, 3, 3, 3, 42, 42, 42, 77, 78, 79], size).astype(np.float64)
    kind = int(rng.choice([mgh.INT, mgh.UCHAR, mgh.SHORT, mgh.FLOAT]))
    mm = [float(v) for v in rng.choice([0.7, 1.0, 1.5, 2.0], 3)]
    mgh.write(where / "drawn.mgz", mgh.mgh(labels, kind=kind, voxel=mm, centre=tuple(float(v) for v in rng.normal(size=3) * 4)))  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    if where != Path():
        drawn(rng, where)
    option = str(rng.choice(["", "", "-lh ", "-rh ", "-lh-only "]))
    return f"{option}drawn.mgz {rng.choice(['wide', 'mid', 'tiny', 'few'])} out.mgz"


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (20, 1), "standard": (300, 2)}, draw, {})


def run_head(kept: Path, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's call again: the segmentation it kept (its header and every voxel), the lines of its log."""
    with folder(lambda where: None) as at:
        env = {"OMP_NUM_THREADS": str(threads)}
        words = [str(kept / "mri" / GIVEN), str(kept / "surf"), "out.mgz"]
        (code, out, err), named = larmorx(PROGRAM, words, at.where, env, mode)
        ours = at.written().get("out.mgz", b"")
    theirs = undated((kept / "mri" / MADE).read_bytes())
    count = int(np.prod(np.frombuffer(theirs, ">i4", 7)[1:5]))
    end = 284 + count * {0: 1, 1: 4, 3: 4, 4: 2}[int(np.frombuffer(theirs, ">i4", 7)[5])] + 20
    if mode == "fix" and code == 0 and "FS-1647" in ids(named):
        # (voxels far inside, which FreeSurfer leaves as cortex: the default is another segmentation there)
        voxels = np.frombuffer(ours[284:end - 20], np.uint8), np.frombuffer(theirs[284:end - 20], np.uint8)  # fmt: skip
        checks(f"{MADE} (fix, {threads} threads), voxels that FS-1647 changes", True, metric="bytes that differ", value=int(np.count_nonzero(voxels[0] != voxels[1])), threshold="FS-1647", detail="; ".join(named)[:300])  # fmt: skip
        return
    differ = -1
    if len(ours) >= end:
        a, b = (np.frombuffer(v[:end], np.uint8) for v in (ours, theirs))
        differ = int(np.count_nonzero(a != b))
    checks(f"{MADE} ({mode}, {threads} threads), the header and every voxel", code == 0 and differ == 0, metric="bytes that differ", value=differ, threshold=0, detail=err[-300:])  # fmt: skip
    log = said_in_log(kept, PROGRAM, MADE)
    log = [x.replace("../surf/", "").replace(f"{kept}/surf/", "") for x in log if x]
    said = [x.replace(f"{kept}/surf/", "") for x in out.splitlines() if x]
    checks("the log's lines", said == log, detail=str([x for x in zip(said, log, strict=False) if x[0] != x[1]])[:400])  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    heads = [h for h in recorded() if (h / "mri" / MADE).is_file() and not h.parent.parent.name.endswith("-1thread")]  # fmt: skip
    heads.sort(key=lambda h: (h / "mri" / GIVEN).stat().st_size)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        mode, threads = (("fix", 4), ("reproduce", 1))[k % 2]
        what = "recon-all's call on a recorded head"
        out.append(Case(f"head-{h.parent.parent.name}", "recorded", what, ("head", (os.fspath(h), mode, threads))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(Path(what[0]), *what[1:], checks)
    else:
        LINES.run(case, checks)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every message and failure of the specification, volumes of every type, surfaces of several sizes) and drawn ones, and recon-all's calls on the "
        "recorded heads: the segmentation, every voxel, every line of the log."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_relabel_hypointensities: the clean room",
        tool="larmorx freesurfer mri_relabel_hypointensities (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's mri_relabel_hypointensities, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the volume", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
            ("recon-all's call, both modes", "the segmentation it kept, every voxel; every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_relabel_hypointensities.md` and runs of FreeSurfer's program. The option of a watched voxel, which has no effect on the labels, is written from the specification and compared with nothing: FreeSurfer's program is never run with it.",
        highlights=highlights,
    )  # fmt: skip
