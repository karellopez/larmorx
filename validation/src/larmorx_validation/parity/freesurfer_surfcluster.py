# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_surfcluster`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_surfcluster.md`` and
``specs/freesurfer-surfio.md`` §132) with FreeSurfer 8.2.0's program, which is run, never opened."""

from __future__ import annotations

import contextlib
import re
import shutil
from collections import Counter
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_surf2surf as surf2surf
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_segreg import ball, run_lines
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-surfcluster"
PROGRAM = "mri_surfcluster"


def blobs(r: np.random.Generator, unit: np.ndarray, n: int) -> np.ndarray:
    """A map with `n` hills and hollows of some significance over small noise."""
    v = r.normal(0, 0.25, len(unit))
    for k in range(n):
        d = r.normal(size=3)
        d /= np.linalg.norm(d)
        v += (-1) ** k * r.uniform(2, 6) * np.exp((unit @ d - 1) * r.uniform(8, 40))
    return v.astype(np.float32)


def simulations(
    name: Path, r: np.random.Generator, n: int, largest: float, seed: int, **said: object
) -> None:
    """A file of ``mri_glmfit --sim``'s: the largest cluster and the largest significance of each of `n` simulations."""
    head = {
        "simtype": "null-z", "anattype": "surface  s1 lh", "FixGroupSubjectArea": 0, "merged": 0, "contrast": "osgm", "seed": seed, "thresh": "1.300000",
        "threshsign": "0.000000", "searchspace": "1868.250000", "nullfwhm": "5.000000", "varfwhm": "0.000000", "nrepetitions": n,
    } | said  # fmt: skip
    text = "".join(f"# {k} {v}\n" for k, v in head.items() if v is not None)
    text += "# NOTE: nreps and nrepetitions are both valid for volume data.\n"
    if "nreps" not in said:
        text += "# nreps       -1\n"
    text += "# LoopNo nClusters MaxClustSize        MaxSig    MaxStat\n"
    for k in range(n):
        size = largest * r.random() ** 2
        text += f"{k:7d}       {r.integers(0, 9):3d}      {size:g}          {r.uniform(1.5, 5) * r.choice((-1, 1)):g}     {r.uniform(2, 6):g}\n"
    name.write_text(text)


def fill(folder: Path) -> None:
    """The subjects of ``mri_surf2surf``'s suite with maps of significance, masks, maps of the smoothness and files of simulations."""
    surf2surf.fill(folder)
    r = np.random.default_rng(83)
    unit, _ = ball(3)
    small, _ = ball(2)

    def save(name: str, v: np.ndarray, shape: tuple[int, int, int] | None = None) -> None:
        shape = shape or (len(v), 1, 1)
        v = v.reshape((*shape, -1) if v.ndim > 1 else shape, order="F")
        make = nib.Nifti1Image if ".nii" in name else nib.MGHImage
        nib.save(make(v, np.diag((-1.0, 1, 1, 1))), folder / name)

    sig = np.column_stack([blobs(r, unit, n) for n in (7, 12, 2)])
    save("sig.mgh", sig)
    save("sig.mgz", sig, (107, 1, 6))
    save("sig.nii.gz", np.round(sig[:, :1] * 10).astype(np.int16), (642, 1, 1))
    save("sig2.mgh", blobs(r, small, 6))
    noise = r.normal(0, 1.4, 642).astype(np.float32)
    save("noise.mgh", noise)
    odd = sig[:, 0].copy()
    odd[[3, 90, 200, 201]] = np.nan, np.inf, -np.inf, np.nan
    odd[::9] = -0.0
    save("odd.mgh", odd)
    save("same.mgh", np.where(unit[:, 2] > 0.8, 3, np.where(unit[:, 2] < -0.8, -3, 0)).astype(np.float32))  # fmt: skip
    save("lone.mgh", np.where(unit[:, 2] > 0.8, 3, 0).astype(np.float32))
    save("whole.mgh", np.full(642, 2, np.float32))
    thresholds = np.zeros(642, np.float32)
    third = np.float32(np.log10(2))
    at = np.flatnonzero(np.abs(unit).max(1) > 0.995)[:6]
    thresholds[at] = 1.3, -1.3, 1.3 - third, 3.1, -3.1, np.nextafter(np.float32(3.1), np.float32(4))
    save("edge.mgh", thresholds)
    surf2surf.paint(folder / "sig.w", sig[:, 0])
    for s in ("s1", "s3"):
        nib.freesurfer.write_morph_data(folder / f"{s}/surf/lh.sig", sig[:, 0])
    mask = np.where(unit[:, 1] > 0, 1, np.where(unit[:, 1] < -0.6, -1, 0.4)).astype(np.float32)
    save("mask.mgh", mask)
    save("mask3.mgz", mask, (107, 6, 1))
    save("mask2.mgh", np.ones(162, np.float32))
    wide = np.where(np.arange(642) % 11, r.uniform(3, 9, 642), 0).astype(np.float32)
    wide[5] = -2
    save("wide.mgh", wide)
    save("wide2.mgh", np.ones(162, np.float32))
    (folder / "fwhm.dat").write_text("6.5 and more\n")
    (folder / "none.dat").write_text("none\n")
    shutil.copytree(folder / "s1", folder / "average7")
    for name, n, largest, seed, said in (
        ("a", 40, 300, 1234, {}), ("b", 25, 500, 99, {}), ("tiny", 30, 2, 5, {}), ("huge", 30, 5000, 6, {}), ("one", 1, 100, 8, {}), ("long", 400, 260, 7, {}),
        ("pos", 40, 300, 21, {"threshsign": "1.000000"}), ("neg", 40, 300, 22, {"threshsign": "-1.000000", "thresh": "2"}), ("neg2", 9, 300, 23, {"threshsign": "-1.000000", "thresh": "2"}),
        ("right", 20, 300, 3, {"anattype": "surface s2 rh"}), ("volume", 20, 300, 3, {"anattype": "volume", "nreps": 20, "nrepetitions": None}), ("old", 20, 300, 3, {"nreps": 20}),
        ("sim", 9, 300, 3, {"simtype": "perm"}), ("con", 9, 300, 3, {"contrast": "other"}), ("thr", 9, 300, 3, {"thresh": "2.000000"}), ("space", 9, 300, 3, {"searchspace": "1869.0"}),
        ("near", 9, 300, 3, {"searchspace": "1868.255"}), ("null", 9, 300, 3, {"nullfwhm": "6"}), ("var", 9, 300, 3, {"varfwhm": "6"}), ("fix", 9, 300, 3, {"FixGroupSubjectArea": 1}),
        ("more", 9, 300, 13, {"nrepetitions": 12}), ("fewer", 12, 300, 14, {"nrepetitions": 9}), ("late", 9, 300, 15, {"nrepetitions": None}), ("empty", 0, 300, 16, {}),
    ):  # fmt: skip
        simulations(folder / f"{name}.csd", r, n, largest, seed, **said)
    (folder / "words.csd").write_text("# simtype\n")
    (folder / "nothing.csd").write_text("")


def mask(text: str) -> str:
    """What differs from run to run hidden: clocks, the machine, the program's own path."""
    text = re.sub(r"(?m)^(# (?:CreationTime|cwd|hostname|sysname |machine ) ).*$", r"\1*", text)
    return re.sub(r"(?m)^(# cmdline )\S*(mri_surfcluster)", r"\1\2", text)


class Masked(Folder):
    """A folder whose tables are compared without what differs from run to run."""

    def written(self) -> Files:
        table = b"# Cluster Growing Summary"
        text = lambda b: mask(b.decode("latin-1")).encode("latin-1")  # noqa: E731
        return {k: text(v) if v.startswith(table) else v for k, v in super().written().items()}


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Masked
        yield at


# ---------------------------------------------------------------- the lines

S1 = "--subject s1 --hemi lh"
SIG = f"--in sig.mgh {S1}"
T = f"{SIG} --thmin 1.3"
CSD = f"{SIG} --csd a.csd"
SUM = "--sum out.sum"
MAPS = "--o out.mgh --ocn out-n.mgh --cwsig out-p.mgh --olab ./out --oannot ./out.annot --pointset out.points"


def lines(*texts: str) -> list[str]:
    """Calls in the made folder; those that draw colours with a seed (without one they are the clock's)."""
    seed = lambda t: "FREESURFER_SEED=3 " if re.search("--ocn|--oannot", t) and "SEED" not in t else ""  # noqa: E731
    return [f"{seed(t)}FREESURFER_HOME=home SUBJECTS_DIR=. {t}" for t in texts]


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks, the settings", [
        "", "--bogus", "FREESURFER_HOME=home --in sig.mgh --surfpath s1/surf/lh.white --thmin 1", *lines(
            "", "--help", "--HELP x", "--version", f"{T} --VERSION", "-version", f"{T} -version", "--all-info --bogus", "-s", "-help", "bogus", "--bogus", "--Hemi lh", "--IN x", "-", "--", "--thmin",
            *(f"--{o}" for o in ("in", "subject", "hemi", "surf", "surfpath", "frame", "thmax", "sign", "fdr", "fdr-log10", "minarea", "nclusters-max", "clabel", "mask", "mask-thresh", "mask-sign", "csd", "csd-out", "csdpdf", "fwhm", "fwhmdat", "fwhm-map", "BONFERRONI", "cwpvalthresh",
              "sum", "pointset", "maxareafile", "maxcwpval", "o", "ocn", "cwsig", "ocp", "vwsig", "vwsigmax", "olab", "oannot", "annot", "bonferroni-max", "xfm", "sd", "subjectsdir", "nth", "synth")),
            "--in sig.mgh", "--in sig.mgh curv --hemi lh", "--in sig.mgh --hemi xh", "--sign foo", "--thsign Abs", "--thmin -1", "--thmax -2", "--thmin x --bogus", "--thmin 1 --thmin x --bogus", "--mask-thresh -1", "--mask-thresh x --bogus", "--mask-sign x", "--fwhmdat missing", "--fwhmdat none.dat --bogus", "--subject average7", "--srcsubj average7",
            "--really-use-average7 --subject average7 --bogus", f"--in sig.mgh --really-use-average7 --subject average7 --hemi lh --thmin 1.3 {SUM}", "--fwhm-map missing.mgh", "--fwhm-map wide.mgh --bogus", "--no-fix-vertex-area --bogus", "--NO-ADJUST --FixMNI --NoFixMNI --No-FixMNI --CLABELINV --Mask-Inv --Bonferroni 3 --BONFERRONI-MAX 2 --bogus",
            "--sum x --o y --ocn z --cwsig a --ocp b --bogus", "--csdpdf-only --csdpdf x", "--csd-out x", SIG, f"{SIG} --fdr 0", f"{SIG} --fdr -1", f"{SIG} --thmin 0", *(f"{T} --{o} nowhere/x.mgh" for o in ("sum", "o", "ocn")), f"{T} --vwsig x.mgh", f"{T} --vwsigmax x", f"{T} --csd a.csd --minarea 3", f"{CSD} --minarea 3", f"{CSD} --minarea 0",
            f"--in sig.w paint {S1} --thmin 1 --frame 2", f"--in sig.w w {S1} --thmin 1 --frame 2", f"{T} --cortex --clabel x", f"{T} --cortex --mask x", f"{T} --clabel x --mask x", f"{T} --mask-inv", f"{T} --clabelinv", "--in sig.mgh --subject s1 --hemi rh --csd a.csd", "--in sig.mgh --subject s2 --hemi lh --csd a.csd", f"{T} --csd neg.csd", f"{SIG} --thmin 1.30000001 --csd a.csd",
            f"{S1} --thmin 1", "--in sig.mgh --hemi lh --thmin 1", "--in sig.mgh --subject s1 --thmin 1", "--in sig.mgh --surfpath s1/surf/lh.white --subject s1 --thmin 1.3", f"{T} --nth 3 --synth f", f"{T} --nth x --frame x", f"{T} --clabel s1/label/lh.part.label --bonferroni 3 --o out.w --ocn out.xyz --fdr .01 --xfm none.xfm", f"{T} --sd s1",
            "--in sig.mgh --subject nobody --hemi lh --thmin 1.3", f"{T} --subjectsdir ./", f"{T} --o ./out.mgh --ocn /nowhere/x", f"{T} --o /out.mgh")]),
    "values": ("the values: volumes, curvature and paint files, frames, what cannot be read", lines(
        *(f"--in {v} {S1} --thmin 1.3 {SUM}" for v in ("sig.mgz", "sig.nii.gz", "sig.w paint", "sig.w w", "sig curv", "s1/surf/lh.sig curv", "nosig curv", "nosig.w paint", "short.w paint", "sig.mgh bogus", "sig.mgh mgh", "sig.mgh nii", "sig2.mgh", "missing.mgh", "missing.mgh mgh", "missing", "bad.mgh", "odd.mgh", "same.mgh", "whole.mgh", "zero.mgh", "sig.mgh paint",
          "s1/surf/lh.sig", "s1/label/lh.regions.annot", "over.label", "s2/surf/lh.depth", "empty.w paint", "tagged.mgz")), f"--in sig2.mgh --subject s2 --hemi lh --thmin 1.3 {SUM}", *(f"{T} {SUM} {o}" for o in ("--frame 1", "--srcframe 2", "--frame 3", "--frame -2", "--frame x")), *(f"--in sig2.mgh --subject s2 --hemi rh --thmin 1.3 {o} {SUM}" for o in ("", "--centroid", "--surf pial")))),
    "surface": ("the surface: a file of its own, a group's areas, the vertices' halves, the transform, what cannot be read", lines(
        *(f"{T} {SUM} {o}" for o in ("--surf pial", "--srcsurf inflated", "--surf nope", "--xfm none.xfm", "--xfm ../orig.mgz", "--no-fix-vertex-area", "--use-avg-vertex-area", "--use-avg-vertex-area --no-use-avg-vertex-area", "--no-fix-vertex-area --use-avg-vertex-area", "--centroid", "--centroid --nofixmni", "--nofixmni", "--nofixmni --fixmni", "--annot regions", "--annot nope", "--annot plain", "--annot regions --centroid --pointset out.points")),
        f"FS_CLUSTER_USE_AVG_VERTEX_AREA=2x {T} {SUM}", f"FS_CLUSTER_USE_AVG_VERTEX_AREA=x {T} {SUM}", f"--in sig.mgh --subject s3 --hemi lh --thmin 1.3 {SUM}", *(f"--in sig.mgh --surfpath {o} --thmin 1.3 {SUM}" for o in ("s1/surf/lh.white", "s1/surf/lh.nope", "s1/surf/lh.white --hemi lh", "s1/surf/lh.white --hemi rh --subject s1", "s1/surf/lh.white --annot regions", "s1/surf/lh.white --cortex",
          "s3/surf/lh.white --subject s1", "s3/surf/lh.white", "s3/surf/lh.white --use-avg-vertex-area", "s3/surf/lh.white --minarea 100", "s1/surf/lh.white --centroid --olab lab", "s1/surf/lh.white --hemi lh --oannot an.annot --olab ./lab", "s1/surf/lh.white --csd a.csd", "s1/surf/lh.white --fixmni")), *(f"--in sig2.mgh --subject s2 --hemi lh --thmin 1.3 {o} {SUM}" for o in ("--use-avg-vertex-area", "--minarea 60", "--no-fix-vertex-area", "--fwhm 5", "--fwhm-map wide2.mgh")))),
    "search": ("where it looks: labels, masks, the others, what the surface does not have", lines(
        *(f"{T} {SUM} {o}" for o in ("--mask mask.mgh", "--mask zero.mgh", "--mask mask3.mgz --mask-inv", "--mask missing.mgh", "--mask mask2.mgh", "--mask mask.mgh --mask-thresh .4", "--mask mask.mgh --mask-thresh .39999999", "--mask mask.mgh --mask-thresh 0", "--mask mask.mgh --mask-sign pos", "--mask mask.mgh --mask-sign neg", "--mask mask.mgh --mask-sign abs", "--mask odd.mgh", "--mask v1.mgz --mask-inv", "--clabel s1/label/lh.part.label", "--clabel lh.part.label",
          "--clabel missing.label", "--clabel s1/label/lh.part", "--clabel over.label", "--clabel over.label --clabelinv", "--cortex", "--cortex --clabelinv", "--cortex --mask-inv --centroid", "--mask sig2.mgh --mask-sign neg", "--mask wide.mgh --mask-sign neg --mask-inv")), f"{T} --mask mask.mgh {MAPS}", f"{T} --cortex --clabelinv --o out.mgh --ocn out-n.mgh")),
    "threshold": ("the thresholds: signs, upper ones, one-sided tests, false discovery rates, small clusters, only the largest", lines(
        *(f"{SIG} {SUM} {o}" for o in ("--thmin 1.3 --sign pos", "--thmin 1.3 --sign neg", "--thmin 1.3 --sign pos --no-adjust", "--thmin 1.3 --thmax 3", "--thmin 1.3 --thmax 3 --sign pos", "--thmin 1.3 --thmax .2 --sign pos", "--thmin 1.3 --thmax 0", "--thmin 9", "--thmin .1 --sign pos", "--thmin .1 --sign neg", "--thmin 0", "--thmin 0 --sign pos --no-adjust", "--thmin 1e-3 --minarea 1",
          "--fdr .05", "--fdr .05 --sign neg", "--fdr .05 --sign pos --no-adjust", "--fdr 1e-9", "--fdr 2", "--fdr-log10 2", "--fdr-log10 x", "--fdr .05 --thmin 3 --cortex", "--fdr .05 --mask mask.mgh --mask-inv --sign neg", "--thmin 1.3 --minarea 50", "--thmin 1.3 --minarea 368.71929", "--thmin 1.3 --minarea 368.7193", "--thmin 1.3 --minarea -3", "--thmin 1.3 --minarea 1e9", "--thmin 1.3 --nclusters-max 2", "--thmin 1.3 --nclusters-max 5", "--thmin 1.3 --nclusters-max 0",
          "--thmin 1.3 --nclusters-max 1 --minarea 9", f"--thmin 1.3 --nclusters-max 2 {MAPS}")), f"--in zero.mgh {S1} --fdr .05 --sign pos {SUM}", f"--in same.mgh {S1} --fdr .05 {SUM}", *(f"--in edge.mgh {S1} {SUM} {o}" for o in ("--thmin 1.3", "--thmin 1.3 --thmax 3.1", "--thmin 1.3 --sign pos", "--thmin 1.3 --sign neg --thmax 3.1 --no-adjust", "--thmin 1.3 --sig2p-max --bonferroni-max 40", "--thmin 1.3 --sig2p-max --bonferroni-max 1", "--thmin 1.3 --bonferroni-max 4")), f"--in noise.mgh {S1} --thmin .8 {SUM} {MAPS}",
        f"--in lone.mgh {S1} --thmin 3 {SUM}", f"--in odd.mgh {S1} --thmin 1.3 --sign neg {SUM} {MAPS}")),
    "simulations": ("probabilities by simulations: files put together, written, spread, refused; limits, corrections, pruning, each vertex's own", lines(
        *(f"{SIG} {SUM} {o}" for o in (*(f"--csd {c}.csd" for c in ("a", "b", "tiny", "huge", "one", "long", "pos", "neg", "more", "near")), "--csd a.csd --csd b.csd", "--csd a.csd --csd b.csd --csd near.csd --csd-out out.csd --csdpdf out.pdf", "--csd a.csd --bonferroni 3", "--csd tiny.csd --bonferroni 2", "--csd huge.csd --BONFERRONI 1", "--csd a.csd --cwpvalthresh .4", "--csd a.csd --cwpvalthresh .325", "--csd a.csd --cwpvalthresh .625", "--csd a.csd --cwpvalthresh 0", "--csd a.csd --cwpvalthresh x",
          f"--csd a.csd --cwpvalthresh .4 {MAPS}", "--csd a.csd --nclusters-max 2 --cwpvalthresh .1", "--csd a.csd --maxcwpval out.p --maxareafile out.a", "--csd long.csd --maxcwpval out.p --cwpvalthresh .001", "--csd a.csd --sign neg --thmin 1.3", "--csd pos.csd --sign neg", "--csd a.csd --no-adjust", "--csd a.csd --fwhm 6", "--csd a.csd --annot regions --centroid", "--csd a.csd --csd right.csd --csd-out out.csd")),
        *(f"--csd {c}.csd" for c in ("missing", "volume", "old", "words", "nothing", "late", "s1")), *(f"--csd {c}.csd --bogus" for c in ("a", "more", "empty")), *(f"{CSD} --csd {c}.csd" for c in ("a", "sim", "con", "thr", "pos", "space", "null", "var", "fix", "missing")), f"FS_CSDPVALCLUSTSIZE_GTE=0 {CSD} {SUM}", f"FS_CSDPVALCLUSTSIZE_GTE= {SIG} --csd huge.csd {SUM} --cwpvalthresh .9", f"FS_CSDPVALCLUSTSIZE_GTE=1 {SIG} --csd tiny.csd {SUM}",
        f"--in sig.mgh --csd a.csd {SUM}", f"--in sig.mgh --hemi lh --csd a.csd {SUM}", *(f"--csd {c}.csd --csdpdf out.pdf --csdpdf-only --csd-out out.csd" for c in ("a", "one", "long", "neg", "huge")), "--csd b.csd --csdpdf nowhere/x --csdpdf-only", "--csd b.csd --csd-out nowhere/x", "--csd b.csd --csdpdf out.pdf", "--csdpdf-only --csd b.csd", f"{CSD} --csdpdf nowhere/x {SUM}",
        *(f"{SIG} --csd {c}.csd --vwsig out.mgh --vwsigmax out.v {o}" for c in ("a", "pos", "neg", "long") for o in ("", "--bonferroni 3 --cortex")), f"{CSD} --vwsig out.nii.gz", f"{CSD} --vwsig nowhere/x.mgh", f"{CSD} --vwsig out.mgh --vwsigmax nowhere/x", f"{CSD} --vwsig out.xyz", f"--in zero.mgh {S1} --csd a.csd --vwsig out.mgh --vwsigmax out.v", f"--in odd.mgh {S1} --csd a.csd --vwsig out.mgh --vwsigmax out.v", f"--in sig curv {S1} --csd a.csd --vwsig out.mgh",
        *(f"--in {v}.mgh {S1} --csd {c}.csd --maxcwpval out.p --maxareafile out.a {SUM} {MAPS}" for v in ("lone", "zero", "same", "noise") for c in ("a", "huge")), f"{SIG} --csd empty.csd {SUM}", f"{SIG} --csd empty.csd --vwsig out.mgh {SUM}", f"FS_CSDPVALCLUSTSIZE_GTE=1 {SIG} --csd empty.csd {SUM}", f"{CSD} --maxcwpval nowhere/x", f"{SIG} --csd empty.csd --csdpdf out.pdf --csdpdf-only", f"{SIG} --csd fewer.csd {SUM}")),
    "fields": ("probabilities by the theory of random fields, maps of the smoothness", lines(
        *(f"{T} {SUM} {o}" for o in ("--fwhm 6", "--fwhm 6 --sign pos", "--fwhm 12.5 --sign neg --no-adjust", "--fwhm 3 --cortex", "--fwhm 0", "--fwhm -2", "--fwhm x", "--fwhmdat fwhm.dat", "--fwhm 9 --fwhmdat none.dat", "--fwhm 6 --bonferroni 2 --cwpvalthresh .5", f"--fwhm 8 {MAPS}", "--fwhm 30 --maxcwpval out.p", "--fwhm 2 --mask mask.mgh --mask-inv",
          "--fwhm-map wide.mgh", "--fwhm-map wide.mgh --minarea 50", "--fwhm-map zero.mgh", "--fwhm-map wide.mgh --use-avg-vertex-area --csd a.csd", "--fwhm-map wide.mgh --fwhm 6 --annot regions")), *(f"{SIG} --thmin {t} --fwhm {w} {SUM} {o}" for t, w, o in (("2.5", "6", ""), ("4", "5", "--sign pos"), (".5", "4", ""), (".31", "4", ""), (".3", "4", ""), (".1", "6", "--sign pos"), ("0", "6", ""), ("5.7", "10", "--sign pos"))), f"{SIG} --fdr .01 --fwhm 6 {SUM}",
        # (the clusters in another order by their probability than by their area)
        *(f"--in v1.mgh {S1} --thmin 1.3 --fwhm 11.09 --fwhm-map wide.mgh {SUM} {o}" for o in ("", "--ocn out.mgh --cwsig out-p.mgh", "--olab ./out", "--oannot ./out.annot --cwpvalthresh .9 --olab ./out")), f"--in noise.mgh --subject s1 --hemi rh --thmin 1.22 --no-adjust --surf pial --fwhm 5.27 --clabel s1/label/rh.cortex.label --olab ./out {SUM}", f"--in noise.mgh {S1} --thmin 1 --fwhm 3 {SUM}")),
    "outputs": ("the outputs: maps in every format, numbers with colours, labels, annotations, what cannot be written", lines(
        *(f"{T} --o {o}" for o in ("out", "out.w", "out.mgz", "out.nii.gz", "out.gii", "out.img", "out mgh", "out.curv curv", "out.mgh bogus", "out.mgh paint", "./out paint", "s1/surf/lh.out w", "out.annot", "out.label")), *(f"{T} --ocn {o}" for o in ("out", "out.w", "out.mgz", "out.nii.gz", "out.gii", "out mgh", "out.mgh paint", "out.annot")), f"FREESURFER_SEED=7 {T} --ocn out.mgh --oannot ./out.annot", f"FREESURFER_SEED=x {T} --oannot ./out.annot",
        *(f"{CSD} --cwsig {o}" for o in ("out.mgh", "out.nii.gz", "out.gii", "out.mgh curv", "out", "nowhere/x.mgh")), f"{CSD} --ocp out.mgh mgh", f"{T} --cwsig out.mgh", f"{T} --fwhm 0 --ocp out.mgh", f"--in sig.w paint {S1} --thmin 1.3 {MAPS}", f"--in sig curv {S1} --thmin 1.3 --csd a.csd {MAPS}", f"--in sig.mgz {S1} --thmin 1.3 --csd a.csd {MAPS} --frame 1", f"--in sig.nii.gz {S1} --thmin 13 --o out.nii.gz --ocn out-n.nii.gz",
        f"--in tagged.mgz {S1} --thmin 100 --o out.mgz --ocn out-n.mgz", f"{T} --olab ./out", f"{T} --olab out", f"{T} --olab s1/label/out.label", f"{T} --olab nowhere/out", f"{T} --olab ./out --ocn out.mgh", f"{CSD} --olab ./out --cwsig out.mgh", f"{CSD} --olab ./out --cwsig out.mgh --ocn out.w", f"{T} --olab ./out --o out.mgh", f"{T} --oannot out", f"{T} --oannot out.annot", f"{T} --oannot lh.out.annot", f"{T} --oannot ./out.gii", f"{T} --oannot ./out.mgz", f"{T} --oannot nowhere/out", f"{T} --annot regions --oannot ./out.annot --ocn out.mgh {SUM}",
        f"{T} --pointset out.points", f"{T} --pointset nowhere/x", f"{T} --maxareafile out.a", f"{T} --maxareafile nowhere/x", f"{T} --maxcwpval out.p", f"{T} --maxcwpval nowhere/x", f"{T} --sum s1", f"{T} --sum out.sum --thmin 9 {MAPS} --maxareafile out.a --maxcwpval out.p", f"{T} --sign pos --no-adjust --fdr .05 --bonferroni 2 --cwpvalthresh .5 --clabel s1/label/lh.part.label --clabelinv --synth f --annot regions --nofixmni {SUM}", f"{T} --o nowhere/x --sum x", f"{T} --o s1 --ocn s2")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    x = lambda a, b: f"{rng.uniform(a, b):.2f}"  # noqa: E731
    small = rng.random() < 0.15
    subject = "s2" if small else "s1"
    values = one("sig.mgh", "sig.mgh", "sig.mgz", "noise.mgh", "same.mgh", "lone.mgh", "odd.mgh", "sig.w w", "sig curv", "v1.mgh")  # fmt: skip
    if small:
        values = "sig2.mgh"
    side = "lh" if values == "sig curv" else one("lh", "lh", "rh")
    who = f"--subject {subject} --hemi {side}"
    if not small and values != "sig curv" and rng.random() < 0.1:
        who = f"--surfpath {one('s1/surf/lh.white', 's3/surf/lh.white', 's1/surf/rh.pial')}"
    simulated = not small and side == "lh" and "subject" in who and rng.random() < 0.5
    if simulated:
        files = rng.choice(["a", "b", "tiny", "huge", "one", "long", "near"], rng.integers(1, 4), replace=False)  # fmt: skip
        least = " ".join(f"--csd {f}.csd" for f in files)
        if rng.random() < 0.3:
            least = f"--csd {one('pos', 'neg')}.csd"
    else:
        least = one(f"--thmin {x(0, 4)}", f"--thmin {x(0.5, 2.5)}", f"--fdr {x(0.01, 0.4)}")
    more = [
        f"--sign {one('pos', 'neg', 'abs')}", "--no-adjust", f"--thmax {x(2, 6)}", f"--nclusters-max {rng.integers(1, 6)}", one("--mask mask.mgh", "--mask mask3.mgz", "--clabel s1/label/lh.part.label", "--clabel s1/label/rh.cortex.label") if not small else "--mask mask2.mgh",
        f"--fwhm {x(2, 14)}", f"--fwhm-map {'wide2' if small else 'wide'}.mgh", f"--bonferroni {rng.integers(1, 5)}", f"--cwpvalthresh {x(0, 1)}", "--centroid", "--sig2p-max", f"--bonferroni-max {rng.integers(1, 30)}", "--nofixmni", "--use-avg-vertex-area", "--no-fix-vertex-area", "--pointset out.points", "--maxareafile out.a", "--maxcwpval out.p",
        f"--o {one('out.mgh', 'out.w', 'out.nii.gz')}", f"--ocn {one('out-n.mgh', 'out-n.w', 'out-n.mgz')}", f"--cwsig {one('out-p.mgh', 'out-p.nii')}", "--olab ./out", "--oannot ./out.annot", *(["--annot regions"] if "subject" in who else []), *(["--vwsig out-v.mgh --vwsigmax out.v", "--csd-out out.csd", "--csdpdf out.pdf"] if simulated else [f"--minarea {x(0, 120)}"]),
        "--surf pial", f"--frame {rng.integers(0, 3)}" if values in ("sig.mgh", "sig.mgz", "v1.mgh") else "",
    ]  # fmt: skip
    chosen = [more[k] for k in rng.choice(len(more), rng.integers(0, 9), replace=False)]
    if any(m.startswith(("--mask", "--clabel")) for m in chosen) and rng.random() < 0.4:
        chosen.append("--mask-inv")
    if least.startswith("--thmin 0.") and float(least.split()[1]) < 0.31:
        # (a random field's formula has no meaning there: FS-2393, chosen lines)
        chosen = [m for m in chosen if not m.startswith("--fwhm ")]
    return lines(" ".join([f"--in {values}", who, least, SUM, *chosen]))[0]


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (40, 1), "standard": (600, 2)},
    draw,
    {"mask": mask, "memory": ("FS-2386", "FS-2389", "FS-2383", "FS-504", "FS-2377"), "crashes": ("FS-2387",), "kept": ("FS-2391",), "before": True, "wild": ("FS-2377",)},
)  # fmt: skip
