# SPDX-License-Identifier: Apache-2.0
"""Parity of ``bbregister`` (the clean room of crate larmorx-fs-cortex, written from ``specs/bbregister.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

import contextlib
import re
import tempfile
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity import freesurfer_segreg as segreg
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    Files,
    Folder,
    Lines,
    first_difference,
    folder,
    run,
    undated,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-bbr"
PROGRAM = "bbregister"


def fill(folder: Path, level: int = 3) -> None:
    """The subject and the volumes of ``freesurfer-segreg``, with what the first registrations read: a brain, its regions, spheres."""
    segreg.fill(folder, level)
    s = folder / "s1"
    surfaces = {h: nib.freesurfer.read_geometry(s / f"surf/{h}.white") for h in ("lh", "rh")}
    a = segreg.geometry()
    ijk = np.stack(np.meshgrid(*[np.arange(64)] * 3, indexing="ij"), -1).reshape(-1, 3)
    ras = ijk @ a[:3, :3].T + a[:3, 3] - (3, -4, 5)
    brain, regions = np.zeros(len(ras)), np.zeros(len(ras), int)
    r = np.random.default_rng(5)
    for h, (at, _) in surfaces.items():
        c = at.mean(0)
        near = np.flatnonzero(np.abs(ras - c).max(1) < 34)
        d2 = ((ras[near, None] - at[None, ::2]) ** 2).sum(-1)
        i = 2 * d2.argmin(1)
        depth = np.sqrt(d2.min(1)) * np.sign(
            np.linalg.norm(at[i] - c, axis=1) - np.linalg.norm(ras[near] - c, axis=1)
        )
        white, grey = depth > 0, (depth <= 0) & (depth > -4)
        brain[near[white]], regions[near[white]] = 110, 2 if h == "lh" else 41
        brain[near[grey]], regions[near[grey]] = 70, 1002 if h == "lh" else 2002
    noisy = np.where(brain > 0, brain + r.normal(0, 3, len(brain)), 0).clip(0, 255)
    shape = (64, 64, 64)
    for name in ("brainmask", "T1", "nu", "norm"):
        nib.save(nib.MGHImage(noisy.reshape(shape).astype(np.uint8), a), s / f"mri/{name}.mgz")
    nib.save(nib.MGHImage(regions.reshape(shape).astype(np.int32), a), s / "mri/aparc+aseg.mgz")
    for h, (at, faces) in surfaces.items():
        unit = at - at.mean(0)
        unit /= np.linalg.norm(unit, axis=1)[:, None]
        nib.freesurfer.write_geometry(
            s / f"surf/{h}.sphere.reg", 100 * unit, faces, "made by larmorx"
        )
    # FreeSurfer's own folder, which the script asks for (a name of the test's, so that the texts do not hold this machine's)
    (folder / "fs").symlink_to(freesurfer_env()["FREESURFER_HOME"])
    (folder / "to.xfm").write_text(
        "MNI Transform File\n% made by larmorx\n\nTransform_Type = Linear;\nLinear_Transform =\n1 0 0 1\n0 1 0 2\n0 0 1 3;\n"
    )
    text = (folder / "vsm.lta").read_text().replace("cras   = 3 -4 5\ndst", "cras   = 3 -4 5\ndst")
    (folder / "start.lta").write_text(f"{text}subject s1\nfscale 0.15\n")
    for name in ("empty", "feat"):
        (folder / name / "reg/freesurfer").mkdir(parents=True)
    (folder / "feat/example_func.mgz").write_bytes((folder / "bold.mgz").read_bytes())


# ---------------------------------------------------------------- the lines

DATE = re.compile(r"\b[A-Z][a-z]{2} [A-Z][a-z]{2} [ \d]\d \d\d:\d\d:\d\d \S+ \d{4}\b")
TIMES = re.compile(r"(?m)^(BBR-Run-Time-Sec|OptTimeSec|OptTimeMin|mri_coreg RunTimeSec) .*$")


def mask(text: str) -> str:
    """What the machine and the moment say hidden: the process's number in names, dates, times, the script's own place."""
    text = re.sub(
        r"(tmp\.bbregister\.|islta\.|init\.reg\.|/reg0\.|mni152reg\.)\d+", r"\1*", segreg.mask(text)
    )
    # (`--init-rr`: mri_robust_register's own last line)
    text = re.sub(r"(took) \d+ (minutes and) \d+ (seconds)", r"\1 * \2 * \3", text)
    return TIMES.sub(r"\1 *", DATE.sub("<date>", re.sub(r"\S*bin/bbregister", "bbregister", text)))


def temporary(file: bytes) -> bytes:
    """A volume's tags with the temporary folder's number hidden, and the length of the tag that holds it (its
    8 bytes stand before the program's name): the number has as many digits as the system's counter just then."""
    if b"tmp.bbregister." not in file:
        return file
    file = re.sub(rb"(?s)(\x00\x00\x00\x03).{8}(?=ProgramName: )", rb"\1" + b"*" * 8, file)
    return re.sub(rb"(tmp\.bbregister\.)\d+", rb"\1*", file)


class Masked(Folder):
    """A folder whose text files, and the names of whose files, are compared without the same."""

    def written(self) -> Files:
        texts = (".sum", ".log", ".old")
        return {
            mask(k): mask(v.decode("latin-1")).encode("latin-1")
            if k.endswith(texts)
            else temporary(v)
            for k, v in super().written().items()
        }


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Masked
        yield at


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=. FREESURFER_HOME=fs TZ=UTC {t}" for t in texts]


MOV = "--s s1 --mov bold.mgz"
REG = "--reg out.dat"
QUICK = "--tol 1e-2 --tol1d 1e-1 --nmax 1"
ALL = f"{MOV} --bold {REG} {QUICK}"
HEAD = f"{ALL} --init-header"


def installed_fsl() -> Path | None:
    """FSL, where this machine has it: FreeSurfer's copy of BET is a script that needs its programs."""
    return next((p for p in (Path.home() / f for f in ("fsl-6.0.7.23", "fsl")) if (p / "bin").is_dir()), None)  # fmt: skip


def path(first: str) -> str:
    """Where the script finds FLIRT and BET: in FreeSurfer's programs, then FSL's."""
    fsl = installed_fsl()
    more = [f"{fsl}/share/fsl/bin"] if fsl else []
    return ":".join([first, *more, "/usr/bin", "/bin"])


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "FREESURFER_HOME=fs SUBJECTS_DIR=.", "FREESURFER_HOME=fs --s s1 --mov bold.mgz",
        *lines("--help", "-u me", "--help x --version", f"{MOV} -version", "--s sub-version", "--bogus x", f"{MOV} x", MOV, "--mov bold.mgz --bold", f"--s nobody --mov bold.mgz --bold {REG}", f"{MOV} --bold", f"{MOV} --bold --reg", f"{MOV} --mask a", f"{MOV} --mask lh.mask.mgz",
               f"{MOV} --target-volume", f"{ALL} --frame 1 --mid-frame", f"{ALL} --init-surf-cost-only", f"{ALL} --init-best --init-header", f"{ALL} --init-best --init-best-header", f"--s s1 --bold {REG}", f"{MOV} --cost-fail",
               *(f"{MOV} --{o} none" for o in ("mov", "int", "vsm", "vsm-reg", "init-reg", "s-from-reg", "label", "feat")), f"{ALL} --init-reg to.xfm", f"{ALL} --init-reg vsm.lta", f"{ALL} --sd nowhere", "--feat empty", f"{MOV} --mask lh.mask.mgz none")]),
    "first": ("the first registration: every way larmorx has, one given, an intermediate volume, the one written", lines(
        HEAD, ALL, f"{ALL} --init-coreg --9", f"{ALL} --coreg-dof 9 --no-coreg-ref-mask", f"--s s2 --mov bold.mgz --bold {REG} {QUICK} --init-header", f"{HEAD} --init-reg-out out.first", *(f"{ALL} --init-reg {r} --s s1" for r in ("tk.dat", "round.dat", "start.lta", "vsm.lta", "to.xfm", "bare.dat")),
        f"{ALL} --init-reg start.lta", f"{HEAD} --int four.mgz", f"{ALL} --int bold.nii.gz", f"{ALL} --init-reg round.dat --int four.mgz", f"{HEAD} --s-from-reg start.lta", f"{HEAD} --int bold.nii.gz", f"{ALL} --init-best --init-best-header --init-best-coreg", f"{ALL} --init-best --init-best-coreg --init-best-header --lta out.lta --cost-fail 0.01",
        f"{ALL} --init-best-header", f"{ALL} --init-header --init-coreg", f"{ALL} --init-coreg --init-header", f"{HEAD} --init-reg tk.dat --s s1", f"{ALL} --init-reg tk.dat --init-header --s s1", f"{ALL} --init-reg round.dat --s s1 --init-best --init-best-header --init-best-coreg", f"{ALL} --init-best-header --init-best --init-best-header", f"{ALL} --init-best --init-best-spm --no-init-best --init-best", f"{ALL} --init-best", f"{ALL} --init-fsl", f"{ALL} --init-spm", f"{ALL} --init-rr")),
    "volume": ("the volume: its kinds, frames, smoothing, a map of shifts, the target", lines(
        *(f"--s s1 --mov {v} --bold {REG} {QUICK} --init-header" for v in ("bold.nii.gz", "short.mgz", "four.mgz", "four.mgz --frame 2", "four.mgz --mid-frame --template-out out.mgh", "four.mgz --frame 9")), f"{HEAD} --fwhm 4", f"{HEAD} --fwhm 0", f"{HEAD} --nearest", f"{HEAD} --trilin", f"{HEAD} --vsm vsm.mgz", f"{HEAD} --vsm vsm.mgz --vsm-pedir -1 --vsm-mul 2 --no-epi-mask",
        f"{HEAD} --vsm vsm.mgz --vsm-reg vsm.lta", f"{HEAD} --vsm vsm-other.mgz", f"{HEAD} --target-volume bold.mgz --lta out.lta --o out.mgz", f"{ALL} --init-reg tk.dat --s nobody --target-volume bold.mgz", f"{HEAD} --include-zero-voxels", f"{HEAD} --no-include-zero-voxels")),
    "vertices": ("the surfaces, the distances, labels and masks", lines(
        f"{HEAD} --lh-only", f"{HEAD} --rh-only --rms out.rms", f"{HEAD} --gm-proj-frac 0.3 --wm-proj-abs 1", f"{HEAD} --gm-proj-abs 1", f"{HEAD} --proj-abs 1.5", f"{HEAD} --surf none", f"{HEAD} --label lh.part.label", f"{HEAD} --mask lh.mask.mgz rh.mask.mgz", f"{HEAD} --epi-mask", f"{HEAD} --no-cortex-label", f"{HEAD} --epi-mask --no-epi-mask")),
    "passes": ("the cost's form and the two searches", lines(
        f"--s s1 --mov t1.mgz --t1 {REG} {QUICK} --init-header", f"{HEAD} --abs", f"{HEAD} --abs --initcost out.i", f"{HEAD} --slope1 0.3 --slope2 0.8 --offset2 2", f"{HEAD} --brute1max 2 --brute1delta 1 --subsamp1 200", f"{HEAD} --no-pass1", f"{HEAD} --no-brute2 --no-save-cur-reg", f"{HEAD} --nsub 5 --12", f"{HEAD} --subsamp 3 --9", f"{MOV} --t2 {REG} --init-header",
        f"BBR_TEST_TOLERANCE=1e-2 {MOV} --bold {REG} --init-header --nmax 1")),
    "reports": ("the files asked for, where they go and where they cannot", [*lines(
        f"{HEAD} --initcost out.i --rms out.r --rms0 out.r0 --init-surf-cost out.s --surf-cost out.c --surf-con out.d", f"{HEAD} --init-surf-cost out.s --init-surf-cost-only", f"{HEAD} --init-surf-cost out.s --init-surf-cost-only --no-pass1", f"{MOV} --bold --lta out.lta {QUICK} --init-header", f"{MOV} --bold --reg out.lta {QUICK} --init-header", f"{MOV} --bold --lta out.xyz {QUICK} --init-header",
        f"{HEAD} --fslmat out.mat", f"{HEAD} --lta deep/out.lta", f"{MOV} --bold --reg deep/er/out.dat {QUICK} --init-header", f"{HEAD} --cost-fail 0.01", f"{HEAD} --cost-fail 100", f"{HEAD} --cost-fail 1e-3", f"{ALL} --init-best --init-best-header --init-best-coreg --cost-fail 100", f"{HEAD} --tmp here", f"{HEAD} --nocleanup", f"{HEAD} --tmpdir here --cleanup", f"{HEAD} --nolog", f"{HEAD} --initcost none/x", f"{HEAD} --threads 2",
        f"{MOV} --bold --reg round.dat {QUICK} --init-header"), f"FSLOUTPUTTYPE=NIFTI_GZ SUBJECTS_DIR=. FREESURFER_HOME=fs TZ=UTC {HEAD} --fslmat out.mat --lta out.lta", f"FSLOUTPUTTYPE=NIFTI_GZ SUBJECTS_DIR=. FREESURFER_HOME=fs TZ=UTC {HEAD} --target-volume bold.mgz --fslmat out.mat", f"FS_OMP_NUM_THREADS=2 {lines(ALL)[0]}"]),
    "feat": ("an FSL folder", lines(f"--feat feat --s s1 {QUICK} --init-coreg", f"FSLDIR=nowhere --feat feat --s s1 {QUICK} --init-header")),
    "fsl": ("begun with fslregister: by FreeSurfer's own copy of FLIRT with `reproduce`, by larmorx's own FLIRT and BET by default", [f"PATH={path('fs/bin')} FSLDIR={(installed_fsl() or 'fsl') if x.endswith('bet-mov') else 'fsl'} {x}" for x in lines(
        f"{ALL} --init-fsl", f"{ALL} --init-fsl --fsl-dof 9 --fsl-swap-trans --lta out.lta", f"{ALL} --init-fsl --fsl-bet-mov", f"{ALL} --init-fsl --fsl-bet-mov --no-fsl-bet-mov --fsvol norm --nolog", f"{ALL} --init-fsl --int four.mgz", f"{ALL} --init-best --init-best-fsl --init-best-header",
        f"--feat feat --s s1 {QUICK} --init-fsl")]),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    parts = [f"--s s1 --mov {one('bold.mgz', 'four.mgz', 'bold.nii.gz', 'short.mgz')}", one("--bold", "--t1"), REG, one("--init-header", "--init-coreg", "--init-reg start.lta", "--init-reg round.dat --s s1"),
             f"--nmax {one(1, 2)} --tol {one('1e-2', '1e-3')} --tol1d {one('1e-1', '1e-2')}"]  # fmt: skip
    more = ["--lta out.lta", "--no-pass1", "--no-brute2", one("--6", "--9", "--12"), "--mid-frame", f"--fwhm {rng.uniform(1, 5):.1f}", f"--gm-proj-frac {rng.uniform(0, 1.2):.2f}", f"--gm-proj-abs {rng.uniform(0, 3):.2f}", f"--wm-proj-abs {rng.uniform(0, 3):.2f}", one("--lh-only", "--rh-only"),
            "--epi-mask", "--no-cortex-label", "--label lh.part.label", f"--slope1 {rng.uniform(0.1, 1):.2f}", f"--slope2 {rng.uniform(0.1, 1):.2f}", f"--offset2 {rng.uniform(-3, 3):.1f}", f"--nsub {rng.integers(1, 9)}", f"--subsamp1 {rng.integers(20, 200)}", "--include-zero-voxels", "--nearest",
            "--rms out.r", "--initcost out.i", "--surf-cost out.c", "--o out.mgz", f"--vsm vsm.mgz --vsm-pedir {one(1, -1, 2, -2, 3, -3)}", "--mask lh.mask.mgz rh.mask.mgz", "--int bold.nii.gz", "--cost-fail 0.5"]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 7), replace=False)
    return lines(" ".join([*parts, *(more[k] for k in chosen)]))[0]


LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (4, 1), "standard": (80, 2)}, draw, {"mask": mask})

# ---------------------------------------------------------------- begun with FSL's FLIRT

#: How much larger the final cost of a registration may be that began with larmorx's own FLIRT, as a part of FreeSurfer's (the made head is two balls: searches cut
#: short stop some mm apart on it, with costs that differ by some hundredths), and how far apart the two may move a real head's points on average (mm).
COSTLIER, NEAR = 0.02, 0.1


def fill_fsl(where: Path) -> None:
    """The subject, and what stands for FSL's standard brain."""
    fill(where)
    standard = where / "fsl/data/standard"
    standard.mkdir(parents=True)
    brain = nib.load(where / "s1/mri/brainmask.mgz")
    image = nib.Nifti1Image(np.asanyarray(brain.dataobj)[::2, ::2, ::2], brain.affine @ np.diag([2, 2, 2, 1.0]))  # fmt: skip
    nib.save(image, standard / "MNI152_T1_2mm_brain.nii.gz")


def costlier(mine: Files, theirs: Files) -> float:
    """How much larger a run's final cost is, as a part of FreeSurfer's; other files than FreeSurfer's: endless."""
    if set(mine) != set(theirs):
        return float("inf")
    costs = [[float(f[k].split()[0]) for k in sorted(f) if k.endswith(".mincost")] for f in (mine, theirs)]  # fmt: skip
    return max((a / b - 1 for a, b in zip(*costs, strict=True)), default=0.0)


def run_fsl(checks: CheckList) -> None:
    """Every line by both: with ``reproduce`` all is the same; by default the same files, and registrations no worse than FreeSurfer's."""
    wrong, more = [], []
    with subject(fill_fsl) as at:
        chosen = GROUPS["fsl"][1]
        for line in chosen:
            r = run(PROGRAM, line, at, mask, 300)
            if r.reproduce != r.theirs:
                option = line.split("TZ=UTC ")[-1]
                wrong.append(f"{option}: {first_difference(r.reproduce, r.theirs)}")
            same = r.default[0][0] == r.theirs[0][0]
            more.append(costlier(r.default[1], r.theirs[1]) if same else float("inf"))
    checks(f"{len(chosen)} lines (reproduce)", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:2000])  # fmt: skip
    checks("the final cost after larmorx's own FLIRT", max(more) <= COSTLIER, metric="part more", value=round(max(more), 4), threshold=COSTLIER, detail=", ".join(f"{x:+.3f}" for x in more))  # fmt: skip


# ---------------------------------------------------------------- whole runs on real heads

#: FreeSurfer's own whole runs, kept by ``validation/investigations/freesurfer-cleanroom-cortex/heads.py whole``.
WHOLE = segreg.ROOT / "whole"
#: Head and call: fMRIPrep's (`--init-coreg`, `--init-header`, an array of `mri_coreg`; 6 and 9 parameters), sMRIPrep's for a T2w image, one
#: begun with `mri_robust_register` and two with `fslregister`, FSL beside FreeSurfer (its BET takes part in the second).
CALLS = {
    "sub-01.coreg": "--t2 --6 --init-coreg --initcost @/out.initcost",
    "sub-02.header9": "--t2 --9 --init-header --initcost @/out.initcost",
    "sub-16.array": "--t2 --6 --init-reg {root}/bbr/sub-16/tmp/mri_coreg.lta --initcost @/out.initcost",
    "sub-16.robust": "--t2 --6 --init-rr --initcost @/out.initcost",
    "sub-01.fsl": "--t2 --6 --init-fsl --initcost @/out.initcost",
    "sub-RS001.fsl-bet": "--bold --6 --init-fsl --fsl-bet-mov --initcost @/out.initcost",
    "sub-RS001.reports": "--bold --12 --init-coreg --o @/out.mgz --fslmat @/out.mat --rms @/out.rms --surf-cost @/out.cost --epi-mask",
    "sub-CTS203.t2w": "--t2 --init-coreg --6 --gm-proj-abs 2 --wm-proj-abs 1",
}  # fmt: skip


def arguments(name: str, to: Path) -> list[str]:
    """A whole run's arguments, its results in a folder."""
    head, _ = name.split(".")
    moving = next((segreg.ROOT / "heads" / head).glob("mov.*"))
    more = CALLS[name].format(root=segreg.ROOT).replace("@/", f"{to}/").split()
    return ["--s", head, "--mov", str(moving), *more, "--reg", f"{to}/out.dat", "--lta", f"{to}/out.lta", "--tmp", f"{to}/tmp"]  # fmt: skip


def results(to: Path) -> dict[str, bytes]:
    """What a run left in its folder, its place, dates and times hidden."""
    out = {}
    for p in sorted(p for p in to.rglob("*") if p.is_file() and p.name != "seconds"):
        name = re.sub(r"\d{3,}", "*", str(p.relative_to(to)))
        b = undated(p.read_bytes()).replace(str(to).encode(), b"<dir>")
        if p.suffix in (".sum", ".log", ".said"):
            b = "\n".join(steady(b.decode("latin-1"))).encode("latin-1")
        elif p.suffix in (".mgh", ".mgz"):
            image = nib.MGHImage.from_bytes(p.read_bytes()) if p.suffix == ".mgh" else nib.load(p)
            b = image.header.binaryblock[:284] + np.asarray(image.dataobj).tobytes()
        elif p.suffix == ".nii":
            # (what follows the header holds the command line, the folder's name in it)
            image = nib.load(p)
            image.header["vox_offset"] = 0
            b = image.header.binaryblock + np.asarray(image.dataobj).tobytes()
        out[name] = b
    return out


def steady(text: str) -> list[str]:
    hidden = ("cd ", "cwd ", "user ", "hostname ", "Linux ", "FREESURFER_HOME ", "larmorx: ")
    text = re.sub(r"(--nthreads |(?m:^)nthreads )\d+", r"\1*", mask(text))
    # (`fslregister` names the folder it was started in)
    text = re.sub(r"(?m)^/\S+$", "<folder>", text)
    return [x for x in text.splitlines() if not x.startswith(hidden)]


def again(name: str, run: Callable[[list[str]], str]) -> dict[str, bytes]:
    """The results of a whole run by ``run`` (the arguments to the standard output)."""
    with tempfile.TemporaryDirectory() as made:
        to = Path(made)
        said = run(arguments(name, to))
        (to / "out.said").write_text(said)
        return results(to)


def compare_whole(name: str, run: Callable[[list[str]], str]) -> list[str]:
    """A whole run again: the files and lines that differ from FreeSurfer's."""
    theirs, mine = results(WHOLE / name), again(name, run)
    return [k for k in sorted(set(mine) | set(theirs)) if mine.get(k) != theirs.get(k)]


def away(name: str, run: Callable[[list[str]], str]) -> float:
    """A whole run again: how far its registration moves the head's points from where FreeSurfer's puts them, on average (mm)."""
    from larmorx_validation.parity.freesurfer_fslregister import apart

    return apart(results(WHOLE / name)["out.dat"], again(name, run)["out.dat"])[0]


def run_head(name: str, checks: CheckList) -> None:
    for mode, threads in (("reproduce", 1), ("fix", 4)):
        home = freesurfer_env()["FREESURFER_HOME"]
        env = {"SUBJECTS_DIR": str(segreg.ROOT / "heads"), "FS_OMP_NUM_THREADS": str(threads), "FREESURFER_HOME": home, "FSLOUTPUTTYPE": "NIFTI_GZ", "USER": "someone", "PATH": path(f"{home}/bin")}  # fmt: skip
        if fsl := installed_fsl():
            env["FSLDIR"] = str(fsl)

        def run(words: list[str], env: dict[str, str] = env, mode: str = mode) -> str:
            return larmorx(PROGRAM, words, segreg.ROOT, env, mode)[0][1]

        if mode == "fix" and "--init-fsl" in CALLS[name]:
            how_far = away(name, run)
            checks(f"{CALLS[name].split(' --initcost')[0]} ({mode}, {threads} threads): the registration after larmorx's own FLIRT", how_far <= NEAR, metric="mm", value=round(how_far, 4), threshold=NEAR)  # fmt: skip
            continue
        bad = compare_whole(name, run)
        checks(f"{CALLS[name].split(' --initcost')[0]} ({mode}, {threads} threads): every file and line", not bad, metric="differ", value=len(bad), threshold=0, detail=", ".join(bad))  # fmt: skip


# ---------------------------------------------------------------- the suite


def fslregister_there() -> bool:
    """Whether this checkout has the clean room of ``fslregister`` (the ninth chain's, batch 181), which ``--init-fsl`` runs."""
    return (Path(__file__).parents[4] / "crates/larmorx-fs-cortex/src/fslregister").is_dir()


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [c for c in LINES.cases(tier) if c.id != "fsl" or fslregister_there()]
    there = [n for n in CALLS if (WHOLE / n / "seconds").exists() and (fslregister_there() or "fsl" not in n)]  # fmt: skip
    for name in there[1:2] if tier == "smoke" else there:
        out.append(Case(f"whole-{name}", "recorded", "a whole run on a real head", ("head", name)))
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(what, checks)
    elif what == "fsl":
        run_fsl(checks)
    else:
        segreg.run_lines(case, checks, LINES, subject)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification larmorx has the programs for) and drawn ones on a small made "
        "subject; whole runs on five real heads as fMRIPrep and sMRIPrep call it (functional reference images of fMRIPrep's runs, a T2-weighted image): every "
        "file, the log and the summaries included, and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer bbregister: the clean room",
        tool="larmorx freesurfer bbregister (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's bbregister, run beside larmorx in a folder made for the case; its results on real heads kept",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/bbregister.md` and runs of FreeSurfer's script.",
        highlights=highlights,
    )
