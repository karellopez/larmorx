# SPDX-License-Identifier: Apache-2.0
"""Parity of ``fslregister`` and ``mni152reg`` (the clean rooms of crate larmorx-fs-cortex, written from ``specs/fslregister.md``) with FreeSurfer 8.2.0's
scripts, which are run, never opened.

With ``reproduce`` larmorx starts the copy of FLIRT that FreeSurfer's script starts, and everything is the same. By default it runs its own FLIRT (its own
record: ``fsl-flirt-clean-room``): the registrations are compared by how far they move the head's points apart."""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import time
from collections import Counter
from collections.abc import Callable
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity import freesurfer_bbregister as bbregister
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    first_difference,
    folder,
    ids,
    official,
    run,
)
from larmorx_validation.parity.freesurfer_scripts import HERE, Kept, mask, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-fslregister-clean-room"
#: How far apart two registrations of a made head may move its points, on average (mm; its voxels are of 3 mm, and FLIRT's search is cut to one start); of a
#: recorded one with the whole search.
NEAR, NEAR_HEAD = 2.0, 0.5


def fill(where: Path) -> None:
    """``freesurfer-bbregister``'s subject ``s1`` and its volumes; the same by names that are arithmetic (``sub-01``) and an error of it (``Bert``); ``r`` without
    surfaces; a volume stored the other way round; what stands for FSL's standard brains."""
    bbregister.fill(where)
    (where / "fs").unlink()
    for name in ("empty", "feat"):
        shutil.rmtree(where / name)
    s = where / "s1"
    (s / "mri/transforms").mkdir()
    (s / "scripts").mkdir()
    shutil.copyfile(s / "mri/brainmask.mgz", s / "mri/both.mgz")
    brain = nib.load(s / "mri/brainmask.mgz")
    voxels = np.asanyarray(brain.dataobj)
    nib.save(nib.Nifti1Image(voxels, brain.affine), s / "mri/both.nii")
    (s / "surf/lh.orig").write_bytes((s / "surf/lh.white").read_bytes())
    for name in ("sub-01", "Bert", "r"):
        shutil.copytree(s, where / name)
    shutil.rmtree(where / "r/surf")
    shutil.copyfile(s / "mri/T1.mgz", where / "r/mri/rawavg.mgz")
    image = nib.load(where / "bold.mgz")
    turn = np.diag([-1.0, 1, 1, 1])
    turn[0, 3] = image.shape[0] - 1
    nib.save(nib.Nifti1Image(np.asanyarray(image.dataobj)[::-1], image.affine @ turn), where / "turned.nii.gz")  # fmt: skip
    standard = where / "fsl/data/standard"
    standard.mkdir(parents=True)
    shift = np.eye(4)
    shift[:3, 3] = (3, -2, 1.5)
    np.savetxt(where / "init.mat", shift, fmt="%.8f")
    for size, step in (("1", 1), ("2", 2)):
        for form in ("", "_symmetric"):
            v = voxels[::step, ::step, ::step].astype(np.float32)
            v = (v + v[::-1]) / 2 if form else v
            grid = shift @ brain.affine @ np.diag([step, step, step, 1.0])
            nib.save(nib.Nifti1Image(v, grid), standard / f"MNI152_T1_{size}mm_brain{form}.nii.gz")
    (where / "old.dat").write_text("a registration before\n")
    (where / "old.dat.fslregister.log").write_text("a log before\n")
    (where / "file").write_text("a file\n")


OWN = "PATH=@D/fs/bin:/usr/bin:/bin FREESURFER_HOME=@D/fs TZ=UTC"
#: One short run of FLIRT: the searches of the full schedule take their time.
SHORT = "--no-trans --maxangle 0 --tmp keep --cleanup"


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D {OWN} {t}" for t in texts]


def calls(*texts: str, s: str = "s1", mov: str = "bold.mgz") -> list[str]:
    return lines(*(f"--s {s} --mov {mov} --reg out.dat {SHORT} {t}".strip() for t in texts))


def standard(*texts: str) -> list[str]:
    return [f"FSLDIR=fsl {x}" for x in lines(*texts)]


#: Each group: the script, what its lines are, the lines.
GROUPS: dict[str, tuple[str, str, list[str]]] = {
    "messages": ("fslregister", "the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        f"{OWN} --s s1 --mov bold.mgz --reg out.dat", "FREESURFER_HOME=nowhere --version", "FREESURFER_HOME=nowhere",
        *lines("", "--help", "--version", "--help --version", "-help", "x--help", "--s x--version", "--bogus x", "--s", "--mov bold.mgz --reg out.dat", "--s none", "--s s1", "--s s1 --mov none", "--s s1 --mov bold.mgz", "--s s1 --mov bold.mgz --reg out.dat --initfslmat none", "--s s1 --mov bold.mgz --reg out.dat --initfslmat init.mat --initxfm",
               *(f"--{o}" for o in ("fsvol", "mov", "out", "dof", "bins", "niters", "cost", "maxangle", "betfvalue", "initfslmat", "fslmat", "template-out", "frame", "reg", "lta", "bbr", "segreg", "tmp")))]),
    "runs": ("fslregister", "registrations: the start, FLIRT's words, what is written", [
        *lines("--s s1 --mov bold.mgz --reg out.dat --maxangle 0 --tmp keep --cleanup"), *calls("", "--noinitxfm", "--initfslmat init.mat --fslmat my.mat", "--dof 7 --bins 64 --cost mutualinfo", "--niters 2 --out moved.mgz --lta out.lta", "--no-new-schedule --fsvol nu", "--frame 2 --template-out t.mgz --fsvol T1.mgz", "--fsvol both", "--reg old.dat --nolog", "--reg old.dat --nocleanup"),
        *calls("--mid-frame", mov="four.mgz"), *calls("", s="sub-01"), *calls("--no-log", s="Bert"), *calls("", s="r"), *calls("--no-allow-swap", mov="turned.nii.gz")]),
    "failures": ("fslregister", "what is not there, what a step says no to", [
        *calls("--fsvol none", "--cost none", "--frame 99", "--reg none/out.dat", "--bbr bbr.dat --bbr-no-mask"), *calls("", mov="tk.dat"), *calls("--bbr bbr.dat", s="r"), *calls("", mov="turned.nii.gz"), *calls("--betref"), *calls("--betfunc")]),
    "standard": ("mni152reg", "FSL's standard brain: every option, the messages", [
        *standard("--s s1", "--s s1 --1 --o std.dat", "--s sub-01 --sym --save-vol", "--s s1 --o none/std.dat", "", "--help", "-version", "--version --help", "--s x-help", "--bogus", "--1", "--s none", "--s", "--s s1 --o"), *lines("--s s1"), *[f"FSLDIR=. {x}" for x in lines("--s s1")]]),
}  # fmt: skip


def hide(text: str) -> str:
    """What the machine and the moment say hidden, and the numbers of processes in names."""
    text = re.sub(r"((?:tmp\.fslregister|reg0|mni152reg)\.)\d+", r"\1*", bbregister.mask(mask(text)))  # fmt: skip
    text = re.sub(r"(?m)^(Started at|Ended at) .*$", r"\1 *", text)
    text = re.sub(r"(\.dat)\.\d{10}\b", r"\1.<minute>", text)
    return re.sub(rf"(?m)^{re.escape(os.uname().nodename)}$", "<machine>", text) if hasattr(os, "uname") else text  # fmt: skip


def registration(text: bytes) -> np.ndarray:
    return np.array([x.split() for x in text.decode("latin-1").splitlines()[4:8]], float)


def apart(a: bytes, b: bytes) -> tuple[float, float]:
    """How far two registrations move the points of a head apart: on average, at most (mm)."""
    axis = np.arange(-70, 71, 20)
    p = np.stack(np.meshgrid(axis, axis, axis, indexing="ij"), -1).reshape(-1, 3)
    p = np.c_[p[np.linalg.norm(p, axis=1) < 75], np.ones(np.sum(np.linalg.norm(p, axis=1) < 75))]
    far = (p @ (np.linalg.inv(registration(a)) @ registration(b)).T - p)[:, :3]
    far = np.linalg.norm(far, axis=1)
    return float(far.mean()), float(far.max())


def compare(script: str, line: str, at: Kept, near: float = NEAR) -> tuple[str, str]:
    """What is wrong with larmorx's answers to a line (empty: nothing), and how it was compared. ``near``: how far apart the registrations may be."""
    r = run(script, line, at, hide, 300)
    if r.reproduce != r.theirs:
        return "reproduce: " + first_difference(r.reproduce, r.theirs), ""
    if r.default == r.theirs:
        return "", "the same"
    if named := [d for d in ids(r.named) if d not in ("FS-01", "FS-2354", "FS-29")]:
        return "", named[0]
    (code, said, _), files = r.theirs
    if code == 1 and "fslval: not found" in said and r.default[0][0] == 0:
        # (FreeSurfer turns a volume over by the user's FSL, which is not named here)
        return "", "FreeSurfer's needs FSL"
    names = [n for n in files if n.endswith(".dat") and len(files[n].splitlines()) == 9]
    if r.default[0][0] != code or not names or set(files) != set(r.default[1]):
        return "default: " + first_difference(r.default, r.theirs), ""
    far = max(apart(files[n], r.default[1][n])[0] for n in names)
    return ("", "by larmorx's own FLIRT") if far <= near else (f"default: {far:.2f} mm away", "")


def compare_line(script: str, line: str, at: Kept) -> tuple[str, str]:
    """Random testing's comparison (difftest/tools/freesurfer_scripts.py): the scripts, not FLIRT, which has its own: from one start on a volume moved and full
    of noise, FSL's FLIRT and larmorx's may end in two places (86 mm apart twice in 274 drawn calls, larmorx's the better one by FSL's own cost)."""
    return compare(script, line, at, float("inf"))


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    more = [f"--dof {one('3', '6', '7', '9', '12')}", f"--bins {one('32', '100')}", f"--cost {one('mutualinfo', 'normcorr', 'normmi', 'leastsq')}", "--fsvol nu", "--out moved.mgz", "--lta out.lta", "--fslmat my.mat", "--template-out t.nii.gz", "--noinitxfm", "--nolog", "--nocleanup", "--no-new-schedule"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 5), replace=False)
    first = {"s": one("s1", "s1", "sub-01", "r"), "mov": one("bold.mgz", "bold.nii.gz", "t1.mgz", "four.mgz")}  # fmt: skip
    return calls(" ".join(more[k] for k in chosen), **first)[0]


LINES = Lines("fslregister", fill, {k: (what, all_) for k, (_, what, all_) in GROUPS.items()}, {"smoke": (4, 1), "standard": (40, 2)}, draw, {"mask": hide})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), hide, (".log", ".old", ".sum", ".lta"))


# ---------------------------------------------------------------- a recorded head

#: fMRIPrep's reference of a BOLD series, and the recorded head it belongs to.
RUNS = ("oracles/fmriprep-25.2.6/ds000005-sub-01-noreconall", "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic")  # fmt: skip


def reference() -> Path | None:
    from larmorx_validation.parity.freesurfer_segreg import workspace

    found = sorted((workspace() / RUNS[0]).rglob("sub-01*_desc-coreg_boldref.nii.gz"))
    return found[0] if found and (workspace() / RUNS[1]).is_dir() else None


def run_head(parameters: str, threads: int, checks: CheckList) -> None:
    """The whole search on a recorded head: with ``reproduce`` FreeSurfer's registration, by default one as near as FLIRT's own are."""
    from larmorx_validation.parity.freesurfer_segreg import workspace

    home = freesurfer_env()["FREESURFER_HOME"]
    head = workspace() / RUNS[1] / "subjects/sub-01"
    with folder(lambda where: None) as at:
        (at.where / "sub-01/mri").mkdir(parents=True)
        shutil.copyfile(head / "mri/brainmask.mgz", at.where / "sub-01/mri/brainmask.mgz")
        shutil.copyfile(reference(), at.where / "bold.nii.gz")
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "PATH": f"{home}/bin:/usr/bin:/bin", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        words = ["--s", "sub-01", "--mov", "bold.nii.gz", "--dof", parameters]
        made: dict[str, bytes] = {}
        for who in ("freesurfer", "reproduce", "fix"):
            begun = time.perf_counter()
            call = [*words, "--reg", f"{who}.dat"]
            if who == "freesurfer":
                code, *said = official("fslregister", call, at.where, env, 600)
            else:
                (code, *said), _ = larmorx("fslregister", call, at.where, env, who)
            seconds = round(time.perf_counter() - begun, 1)
            checks(f"{who} ({threads} threads)", code == 0, metric="s", value=seconds, threshold="reported", detail="" if code == 0 else "".join(said)[-300:])  # fmt: skip
            if code:
                return
            made[who] = (at.where / f"{who}.dat").read_bytes()
        checks("reproduce: the registration, every byte", made["reproduce"] == made["freesurfer"])
        mean, most = apart(made["freesurfer"], made["fix"])
        checks("the default: how far from FreeSurfer's", mean <= NEAR_HEAD * int(parameters) / 6, metric="mm on average", value=round(mean, 3), threshold=NEAR_HEAD * int(parameters) / 6, detail=f"at most {most:.2f} mm")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    if reference():
        heads = [("6", 4)] if tier == "smoke" else [("6", 4), ("12", 1)]
        out += [Case(f"head-{n}", "recorded", f"fMRIPrep's BOLD reference and a recorded head, {n} parameters", ("head", (n, t))) for n, t in heads]  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(*what, checks)
        return
    how: Counter[str] = Counter()
    wrong = []
    with opened(fill) as at:
        if kind == "lines":
            script, _, chosen = GROUPS[what]
        else:
            rng, script = np.random.default_rng(what[1]), "fslregister"
            chosen = [draw(rng, at.where) for _ in range(what[0])]
        for line in chosen:
            problem, answer = compare(script, line.replace(HERE, str(at.where)), at)
            how[answer] += 1
            if problem:
                wrong.append(f"{line!r}: {problem}".replace(str(at.where), "<DIR>"))
    checks(f"{len(chosen)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification but those that need the user's own FSL, which the open probe "
        "`validation/investigations/freesurfer-fslregister-probe` holds) and drawn ones on a small made subject; the whole search on a recorded head.",
        "**The default** runs larmorx's own FLIRT: its registrations are compared by how far they move the points of a head from where FreeSurfer's put them.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer fslregister and mni152reg: the clean rooms",
        tool="larmorx freesurfer fslregister, mni152reg (the clean rooms, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files, the logs", "identical with `reproduce`"),
            ("the default", f"identical, the defect named, or a registration that moves the head's points at most {NEAR:g} mm from FreeSurfer's on average (voxels of 3 mm, one start of the search)"),
            ("a recorded head by default", f"{NEAR_HEAD:g} mm on average with 6 parameters, {2 * NEAR_HEAD:g} with 12"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/fslregister.md` and runs of FreeSurfer's scripts, which were never opened.",
        highlights=highlights,
    )  # fmt: skip
