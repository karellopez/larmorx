# SPDX-License-Identifier: Apache-2.0
"""Parity of ``vertexvol`` (the clean room of crate larmorx-fs-scripts, written from ``specs/vertexvol.md``) with FreeSurfer 8.2.0's script, which is
run, never opened. (An area's file that is cut short is not among the cases: FreeSurfer goes on with what its memory held.)"""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import time
from collections.abc import Callable
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity import freesurfer_segreg as segreg
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_scripts import (
    Kept,
    mask,
    run_lines,
    subject,
    without_home,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-vertexvol-clean-room"
PROGRAM = "vertexvol"
SIDES = ("lh", "rh")


def values(where: Path, v: np.ndarray) -> None:
    v = v.astype(np.float32)
    if where.suffix == ".gii":
        array = nib.gifti.GiftiDataArray(v, intent="NIFTI_INTENT_SHAPE", datatype="NIFTI_TYPE_FLOAT32")  # fmt: skip
        nib.save(nib.GiftiImage(darrays=[array]), where)
    else:
        nib.freesurfer.write_morph_data(where, v)


def fill(where: Path) -> None:
    """Subjects: ``s1`` with two surfaces, their areas and the thickness; ``made`` with the results too, ``older`` and ``oldest`` whose results are older than
    a label and an area (:data:`NEWER`); ``gii`` with GIFTI's files beside; the others with a part missing or broken."""
    segreg.fill(where, 3)
    for p in where.iterdir():
        if p.name != "s1":
            shutil.rmtree(p) if p.is_dir() else p.unlink()
    s, rng = where / "s1", np.random.default_rng(7)
    shutil.rmtree(s / "mri")
    for side in SIDES:
        at, faces, info = nib.freesurfer.read_geometry(s / f"surf/{side}.white", read_metadata=True)  # fmt: skip
        middle = at.mean(0)
        wide = 1 + rng.uniform(0.04, 0.12, len(at))[:, None]
        nib.freesurfer.write_geometry(s / f"surf/{side}.pial", middle + (at - middle) * wide, faces, "made by larmorx", info)  # fmt: skip
        for name in ("area", "area.pial"):
            values(s / f"surf/{side}.{name}", rng.uniform(0.2, 1.5, len(at)))
    for name in ("made", "older", "oldest", "gii", "label", "area", "pial", "thick", "wrong", "file", "none"):  # fmt: skip
        shutil.copytree(s, where / name)
    for name in ("made", "older", "oldest"):
        for side in SIDES:
            for made in ("area.mid", "volume"):
                shutil.copyfile(s / f"surf/{side}.area", where / name / f"surf/{side}.{made}")
    for side in SIDES:
        for name in ("area", "area.pial", "thickness"):
            v = nib.freesurfer.read_morph_data(s / f"surf/{side}.{name}")
            values(where / f"gii/surf/{side}.{name}.gii", v)
        (where / f"label/label/{side}.cortex.label").unlink()
        (where / f"area/surf/{side}.area").unlink()
        (where / f"pial/surf/{side}.pial").unlink()
        (where / f"thick/surf/{side}.thickness").unlink()
        shutil.copyfile(s / f"surf/{side}.white", where / f"wrong/surf/{side}.area")
    for name in ("file", "none"):
        shutil.rmtree(where / name / "surf")
    (where / "file/surf").write_text("a file\n")
    (where / "x").write_text("a file\n")


#: The files that are newer than all others.
NEWER = ("older/label/lh.cortex.label", "oldest/surf/lh.area.pial")


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=@D/fs TZ=UTC {t}" for t in texts]


GII = "FS_GII=.gii SUBJECTS_DIR=@D FREESURFER_HOME=@D/fs TZ=UTC --s gii --lh"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        "FREESURFER_HOME=nowhere", "FREESURFER_HOME=nowhere --version", "FREESURFER_HOME=@D/fs --s s1 --lh", "FREESURFER_HOME=@D/fs --s s1", "SUBJECTS_DIR=nowhere FREESURFER_HOME=@D/fs --s s1 --lh",
        *lines("", "--help", "-help", "--version", "--lh --version --help", "x-version", "--s s1-help --lh", "--bogus x y", "--lh", "--s s1", "--s nobody", "--s nobody --rh", *(f"--s s1 {o}" for o in ("--s", "--o", "--log", "--tmp", "--tmpdir")), "-s s1 --lh", "--s x --lh", "--s file --lh", "--s none --lh", '--s "" --lh', r'--s "a\tb" --lh')]),
    "runs": ("the area and the volume: every option", [*lines(
        "--s s1 --lh", "--s s1 --rh", "--s s1 --lh --rh --no-th3", "--s s1 --rh --lh --no-th3 --th3 --log a --nolog --no-log --tmp b --tmpdir c --cleanup --nocleanup", "--s s1/ --lh", "--s ./s1 --rh --no-th3", "--s s1 --lh --o v", "--s s1 --lh --o lh.v", "--s s1 --lh --o v --no-th3", "--s s1 --lh --o @D/v.x --no-th3", "--s s1 --lh --o ../v --no-th3", "--s s1 --lh --o v.mgh", "--s s1 --rh --o rh.v.mgz",
        "--s s1 --lh --o v.asc --no-th3", "--s s1 --lh --o -n --no-th3"), "SUBJECTS_DIR=. FREESURFER_HOME=@D/fs TZ=UTC --s s1 --rh --no-th3", "FS_GII= SUBJECTS_DIR=@D/ FREESURFER_HOME=@D/fs TZ=UTC --s s1 --lh"]),
    "made": ("what is there already", lines("--s made --lh", "--s made --lh --no-th3", "--s older --lh", "--s older --rh", "--s oldest --lh", "--s oldest --rh", "--s made --lh --o other", "--s made --lh --o area.mid", "--s made --lh --o lh.thickness")),
    "gifti": ("GIFTI's files (`FS_GII`)", [GII, f"{GII} --no-th3", f"{GII} --o lh.v", f"{GII} --o v", f"{GII} --o lh.v --no-th3", f"{GII} --o lh.v.gii --no-th3"]),
    "failures": ("what is not there, what cannot be read or written", [*lines(
        "--s label --lh", "--s area --lh", "--s pial --lh", "--s thick --lh --no-th3", "--s thick --lh", "--s wrong --rh", "--s s1 --lh --o @D/v.x", "--s s1 --lh --o sub/lh.v", "--s s1 --lh --o sub/v --no-th3", "--s s1 --lh --o v.mgh --no-th3"), "SUBJECTS_DIR=. FREESURFER_HOME=@D/fs TZ=UTC --s s1 --lh"]),
}  # fmt: skip


def hide(text: str) -> str:
    """What the machine says: `mris_calc`'s memory too."""
    return re.sub(r"(?m)^(#VMPC# \S+ VmPeak +)\d+$", r"\1*", segreg.mask(mask(text)))


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    more = ["--no-th3", "--th3", "--lh", "--rh", f"--o {one('v', 'lh.v', 'rh.v.mgh', 'lh.area.mid', '../v')}", "--nolog", "--tmp t", "--cleanup"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 5), replace=False)
    name = one("s1", "s1", "s1", "made", "older", "oldest", "label", "area", "pial", "thick", "wrong")  # fmt: skip
    words = [f"--s {name}", one("--lh", "--rh"), *(more[k] for k in chosen)]
    return lines(" ".join(str(w) for w in rng.permutation(words)))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (12, 1), "standard": (150, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, NEWER, hide)


# ---------------------------------------------------------------- recon-all's steps on the recorded heads


def run_head(head: Path, side: str, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step of a hemisphere again: the area half way and the volume, every byte."""
    home = freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        mine = at.where / head.name
        for d in ("surf", "label", "scripts"):
            (mine / d).mkdir(parents=True)
        for name in (*(f"surf/{side}.{n}" for n in ("white", "pial", "area", "area.pial", "thickness")), f"label/{side}.cortex.label"):  # fmt: skip
            shutil.copyfile(head / name, mine / name)
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        words = ["--s", head.name, f"--{side}", "--th3"]
        begun = time.perf_counter()
        (code, out, err), _ = larmorx(PROGRAM, words, mine / "scripts", env, mode)
        seconds = time.perf_counter() - begun
        checks(f"{' '.join(words)} ({mode}, {threads} threads)", code == 0, metric="s", value=round(seconds, 2), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        for name in (f"{side}.area.mid", f"{side}.volume"):
            made, was = ((d / "surf" / name).read_bytes() for d in (mine, head))
            checks(f"{name}: every byte", made == was, detail="" if made == was else f"{len(made)} and {len(was)} bytes")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [*LINES.cases(tier), Case("without-freesurfer", "messages", "FreeSurfer's folder not named, or not there", ("loose", None))]  # fmt: skip
    heads = [h for h in recorded() if (h / "surf/rh.volume").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h / "surf/lh.white").stat().st_size)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        for side in SIDES:
            mode, threads = (("reproduce", 1), ("fix", 4))[(k + (side == "rh")) % 2]
            what = "recon-all's step on a recorded head"
            out.append(Case(f"head-{h.parent.parent.name}-{side}", "recorded", what, ("head", (os.fspath(h), side, mode, threads))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(Path(what[0]), *what[1:], checks)
    elif kind == "loose":
        without_home(checks, LINES, opened, "SUBJECTS_DIR=@D TZ=UTC --s s1 --lh --no-th3")
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on small made subjects, and recon-all's steps on the "
        "recorded heads: the area half way and the volume, every byte.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer vertexvol: the clean room",
        tool="larmorx freesurfer vertexvol (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's vertexvol, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
            ("recon-all's step, both modes", "every byte of both files"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/vertexvol.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
