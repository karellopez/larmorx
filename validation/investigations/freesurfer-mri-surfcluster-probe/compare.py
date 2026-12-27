# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer 8.2.0's ``mri_surfcluster`` as a black box against a candidate: every option, message and failure of
``specs/mri_surfcluster.md`` on made subjects, calls drawn at random, and two calls on a recorded head.

Open to FreeSurfer clean-room implementers (``README.md``): it holds no FreeSurfer code; it runs the official program and
never reads it. The driver, its verdicts and its options: ``larmorx_validation.freesurfer.blackbox``.
"""

from __future__ import annotations

import importlib.util
import re
import shutil
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import RUNS, Case, Probe  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "surf2surf_probe",
    Path(__file__).resolve().parents[1] / "freesurfer-mri-surf2surf-probe" / "compare.py",
)
made = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(made)

RUN = "ds000005-sub-01-classic"
S = ["--subject", "a", "--hemi", "lh"]
SUM = ["--sum", "s.txt"]


def of(*words: str, sub: list[str] = S, val: str = "v1.mgh", out: list[str] = SUM) -> list[str]:
    """A call: the values, the subject, the options, the summary."""
    return ["--in", val, *sub, *words, *out]


T = ["--thmin", "1"]
SMALL: list[tuple[str, list[str]]] = [
    # the threshold and its sign
    ("abs", of(*T)),
    ("pos", of(*T, "--sign", "pos")),
    ("neg", of(*T, "--sign", "neg")),
    ("pos-no-adjust", of(*T, "--sign", "pos", "--no-adjust")),
    ("thmax", of(*T, "--thmax", "1.8")),
    ("thmax-pos", of(*T, "--thmax", "1.8", "--sign", "pos")),
    ("thmin-0", of("--thmin", "0")),
    ("none", of("--thmin", "50")),
    ("minarea", of(*T, "--minarea", "300")),
    ("nclusters", of(*T, "--nclusters-max", "3", "--ocn", "n.mgh")),
    ("frame", of(*T, "--frame", "1", val="v3.mgh")),
    ("frame-too-far", of(*T, "--frame", "9", val="v3.mgh")),
    ("frame-minus", of(*T, "--frame", "-2", val="v3.mgh")),
    ("fdr", of("--fdr", "0.05", val="p.mgh")),
    ("fdr-pos", of("--fdr", "0.05", "--sign", "pos", val="p.mgh")),
    ("fdr-log10", of("--fdr-log10", "2", "--sign", "neg", val="p.mgh")),
    ("fdr-nothing", of("--fdr", "0.05", "--sign", "neg", val="up.mgh")),
    ("fdr-and-thmin", of("--fdr", "0.05", *T, val="p.mgh")),
    # the surface, the place, the table
    ("surf", of(*T, "--surf", "orig")),
    ("surfpath", of(*T, sub=["--surfpath", "a/surf/lh.white"])),
    ("surfpath-subject", of(*T, "--surfpath", "a/surf/lh.orig")),
    ("surfpath-missing", of(*T, sub=["--surfpath", "a/surf/lh.none"])),
    ("surf-missing", of(*T, "--surf", "none")),
    ("no-fixmni", of(*T, "--nofixmni")),
    ("centroid", of(*T, "--centroid")),
    ("xfm", of(*T, "--xfm", "other.xfm")),
    ("xfm-missing", of(*T, "--xfm", "none.xfm")),
    ("no-xfm", of(*T, sub=["--subject", "c", "--hemi", "lh"], val="vb.mgh")),
    ("annot", of(*T, "--annot", "aparc")),
    ("annot-missing", of(*T, "--annot", "none")),
    ("sig2p", of(*T, "--sig2p-max")),
    ("sig2p-bonferroni", of(*T, "--sig2p-max", "--bonferroni-max", "3")),
    ("debug-less", of(*T, "--synth", "x", "--nth", "3", "--csdpdf-only")),
    ("average", of(*T, "--use-avg-vertex-area")),
    ("average-not", of(*T, "--no-use-avg-vertex-area")),
    ("no-fix-area", of(*T, "--no-fix-vertex-area")),
    ("average7", of(*T, sub=["--subject", "average7", "--hemi", "lh"])),
    ("average7-really", of(*T, sub=["--really-use-average7", "--subject", "average7", "--hemi", "lh"])),
    # the values
    ("curv", ["--in", "sulc", "curv", *S, *T, *SUM]),
    ("curv-missing", ["--in", "none", "curv", *S, *T, *SUM]),
    ("paint", ["--in", "v1.w", "paint", *S, *T, *SUM]),
    ("paint-frame", ["--in", "v1.w", "paint", *S, *T, "--frame", "1", *SUM]),
    ("w-missing", ["--in", "none.w", "w", *S, *T, *SUM]),
    ("mgh-named", ["--in", "v1.mgh", "mgh", *S, *T, *SUM]),
    ("format-unknown", ["--in", "v1.mgh", "xyz", *S, *T, *SUM]),
    ("nifti", of(*T, val="v3.nii.gz")),
    ("cube", of(*T, val="cube.mgh")),
    ("int", of("--thmin", "50", val="int.mgh")),
    ("odd", of(*T, val="odd.mgh")),
    ("missing", of(*T, val="none.mgh")),
    ("zero", of(*T, val="zero.mgh")),
    # where it looks
    ("cortex", of(*T, "--cortex")),
    ("clabel", of(*T, "--clabel", "part.label")),
    ("clabel-inv", of(*T, "--clabel", "part.label", "--clabelinv")),
    ("clabel-missing", of(*T, "--clabel", "none.label")),
    ("mask", of(*T, "--mask", "mask.mgh")),
    ("mask-inv", of(*T, "--mask", "mask.mgh", "--mask-inv")),
    ("mask-thresh", of(*T, "--mask", "v1.mgh", "--mask-thresh", "1.2")),
    ("mask-sign", of(*T, "--mask", "v1.mgh", "--mask-thresh", "1.2", "--mask-sign", "neg")),
    ("mask-empty", of(*T, "--mask", "zero.mgh")),
    ("mask-missing", of(*T, "--mask", "none.mgh")),
    ("mask-and-clabel", of(*T, "--mask", "mask.mgh", "--clabel", "part.label")),
    ("cortex-and-clabel", of(*T, "--cortex", "--clabel", "part.label")),
    ("inv-alone", of(*T, "--mask-inv")),
    # the outputs
    ("o", of(*T, "--o", "o.mgh")),
    ("o-w", of(*T, "--o", "o.w")),
    ("o-paint", of(*T, "--o", "o.any", "paint")),
    ("o-nii", of(*T, "--o", "o.nii.gz")),
    ("ocn", of(*T, "--ocn", "n.mgh")),
    ("ocn-w", of(*T, "--ocn", "n.w", "w")),
    ("olab", of("--thmin", "2", "--olab", "lab")),
    ("olab-ocn", of("--thmin", "2", "--olab", "lab", "--ocn", "n.mgh")),
    ("oannot", of("--thmin", "2", "--oannot", "lh.out.annot")),
    ("pointset", of("--thmin", "2", "--pointset", "points.dat")),
    ("maxarea", of(*T, "--maxareafile", "area.txt")),
    ("maxarea-none", of("--thmin", "50", "--maxareafile", "area.txt")),
    ("no-sum", of(*T, out=[])),
    ("sum-no-folder", of(*T, out=["--sum", "no/s.txt"])),
    ("o-no-folder", of(*T, "--o", "no/o.mgh")),
    ("olab-no-folder", of("--thmin", "2", "--olab", "no/lab")),
    # the probabilities of a random field
    ("fwhm", of("--thmin", "2", "--fwhm", "8")),
    ("fwhm-pos", of("--thmin", "2", "--fwhm", "8", "--sign", "pos", "--cwsig", "c.mgh")),
    ("fwhm-prune", of("--thmin", "2", "--fwhm", "8", "--cwpvalthresh", "0.3", "--o", "o.mgh", "--ocn", "n.mgh")),
    ("fwhmdat", of("--thmin", "2", "--fwhmdat", "fwhm.dat")),
    ("fwhmdat-missing", of("--thmin", "2", "--fwhmdat", "none.dat")),
    ("fwhm-bonferroni", of("--thmin", "2", "--fwhm", "8", "--bonferroni", "2")),
    ("fwhm-map", of("--thmin", "2", "--fwhm-map", "map.mgh")),
    ("fwhm-map-missing", of("--thmin", "2", "--fwhm-map", "none.mgh")),
    ("cwsig-alone", of("--thmin", "2", "--cwsig", "c.mgh")),
    ("maxcwpval", of("--thmin", "2", "--fwhm", "8", "--maxcwpval", "p.txt")),
    ("maxcwpval-one", of("--thmin", "0.4", "--fwhm", "8", "--maxcwpval", "p.txt", val="one.mgh")),
    ("maxcwpval-none", of("--thmin", "50", "--fwhm", "8", "--maxcwpval", "p.txt")),
    # simulations
    ("csd", ["--in", "v1.mgh", "--csd", "a.csd", *SUM]),
    ("csd-all", ["--in", "v1.mgh", "--csd", "a.csd", *SUM, "--cwsig", "c.mgh", "--vwsig", "vw.mgh", "--vwsigmax", "vw.txt", "--ocn", "n.mgh", "--o", "o.mgh", "--annot", "aparc", "--maxcwpval", "p.txt"]),
    ("csd-prune", ["--in", "v1.mgh", "--csd", "a.csd", *SUM, "--cwpvalthresh", "0.4", "--cwsig", "c.mgh", "--ocn", "n.mgh"]),
    ("csd-two", ["--in", "v1.mgh", "--csd", "a.csd", "--csd", "b.csd", *SUM, "--csd-out", "ab.csd"]),
    ("csd-three", ["--in", "v1.mgh", "--csd", "a.csd", "--csd", "b.csd", "--csd", "c.csd", *SUM, "--csd-out", "abc.csd", "--bonferroni", "2"]),
    ("csd-same-seed", ["--in", "v1.mgh", "--csd", "a.csd", "--csd", "a.csd", *SUM]),
    ("csd-other-thresh", ["--in", "v1.mgh", "--csd", "a.csd", "--csd", "thresh.csd", *SUM]),
    ("csd-pdf", ["--in", "v1.mgh", "--csd", "a.csd", *SUM, "--csdpdf", "pdf.txt"]),
    ("csd-pdf-only", ["--in", "v1.mgh", "--csd", "a.csd", *SUM, "--csdpdf", "pdf.txt", "--csdpdf-only"]),
    ("csd-pos", ["--in", "v1.mgh", "--csd", "pos.csd", *SUM, "--cwsig", "c.mgh", "--vwsig", "vw.mgh"]),
    ("csd-neg", ["--in", "v1.mgh", "--csd", "neg.csd", *SUM, "--cwsig", "c.mgh", "--vwsig", "vw.mgh", "--csdpdf", "pdf.txt"]),
    ("csd-neg-sign-pos", ["--in", "v1.mgh", "--csd", "neg.csd", "--sign", "pos", *SUM]),
    ("csd-hemi", ["--in", "v1.mgh", "--csd", "a.csd", "--hemi", "rh", *SUM]),
    ("csd-subject", ["--in", "v1.mgh", "--csd", "a.csd", "--subject", "b", *SUM]),
    ("csd-thmin", ["--in", "v1.mgh", "--csd", "a.csd", "--thmin", "1.5", *SUM]),
    ("csd-minarea", ["--in", "v1.mgh", "--csd", "a.csd", "--minarea", "5", *SUM]),
    ("csd-volume", ["--in", "v1.mgh", "--csd", "volume.csd", *SUM]),
    ("csd-old", ["--in", "v1.mgh", "--csd", "old.csd", *SUM]),
    ("csd-missing", ["--in", "v1.mgh", "--csd", "none.csd", *SUM]),
    ("csd-gte", ["--in", "v1.mgh", "--csd", "a.csd", *SUM]),
    ("csd-out-alone", of(*T, "--csd-out", "x.csd")),
    ("csdpdf-alone", of(*T, "--csdpdf", "x.txt")),
    ("vwsig-alone", of(*T, "--vwsig", "x.mgh")),
    ("csd-no-count", ["--in", "v1.mgh", "--csd", "nocount.csd", *SUM]),
    ("csd-more-rows", ["--in", "v1.mgh", "--csd", "more.csd", *SUM]),
    ("csd-fewer-rows", ["--in", "v1.mgh", "--csd", "fewer.csd", *SUM]),
    # what cannot be written, and vertices that are not there
    ("cwsig-no-folder", of("--thmin", "2", "--fwhm", "8", "--cwsig", "no/c.mgh")),
    ("maxcwpval-no-folder", of("--thmin", "2", "--fwhm", "8", "--maxcwpval", "no/p.txt")),
    ("maxarea-no-folder", of("--thmin", "2", "--maxareafile", "no/a.txt")),
    ("oannot-no-folder", of("--thmin", "2", "--oannot", "no/lh.x.annot")),
    ("clabel-beyond", of(*T, "--clabel", "beyond.label")),
    # what is refused
    ("nothing", []),
    ("help", ["--help"]),
    ("version", ["--version"]),
    ("version-later", of(*T, "--version")),
    ("no-in", [*S, *T]),
    ("no-hemi", ["--in", "v1.mgh", "--subject", "a", *T]),
    ("no-subject", ["--in", "v1.mgh", "--hemi", "lh", *T]),
    ("no-thmin", of()),
    ("hemi-other", ["--in", "v1.mgh", "--subject", "a", "--hemi", "xh", *T]),
    ("sign-other", of(*T, "--sign", "both")),
    ("thmin-minus", of("--thmin", "-1")),
    ("thmax-minus", of(*T, "--thmax", "-1")),
    ("mask-sign-other", of(*T, "--mask-sign", "both")),
    ("mask-thresh-minus", of(*T, "--mask-thresh", "-1")),
    ("unknown", of(*T, "--what")),
    ("one-dash", of(*T, "-sum", "x")),
    ("value-missing", of(*T, "--sum", out=[])),
    ("sd", of(*T, "--sd", "sub", sub=["--subject", "e", "--hemi", "lh"], val="vb.mgh")),
]  # fmt: skip


def csd(path: Path, seed: int, n: int, size: tuple[float, float], *, sign: float = 0, thresh: float = 1,
        kind: str = "surface  a lh", nreps: int = -1) -> None:  # fmt: skip
    """A simulation's file as ``mri_glmfit --sim`` writes one."""
    rng = np.random.default_rng(seed)
    area = np.round(rng.gamma(2.0, size[1], n) + size[0], 3)
    sig = np.round(1.5 + rng.gamma(2.0, 0.35, n), 4) * (1 if sign > 0 else -1 if sign < 0 else 1)
    if sign == 0:
        sig *= rng.choice([-1, 1], n)
    rows = "".join(
        f"{i:7d}       {rng.integers(1, 40):3d}      {a:g}          {s:g}     {abs(s) * 1.3:g}\n"
        for i, (a, s) in enumerate(zip(area, sig, strict=True))
    )
    path.write_text(
        f"# simtype mc-z\n# anattype {kind}\n# FixGroupSubjectArea 1\n# merged      0\n# contrast    mean\n"
        f"# seed        {seed}\n# thresh      {thresh:f}\n# threshsign  {sign:f}\n# searchspace 20000.000000\n"
        f"# nullfwhm    8.000000\n# varfwhm     -1.000000\n# nrepetitions {n}\n# NOTE: made\n# nreps       {nreps}\n"
        f"# FixSurfClusterArea 1\n# LoopNo nClusters MaxClustSize        MaxSig    MaxStat\n{rows}",
        encoding="utf-8",
    )


def make_small(ws: Path, d: Path) -> None:
    made.make_small(ws, d)
    a = nb.freesurfer.read_geometry(d / "a/surf/lh.white")[0]
    v = np.asarray(nb.load(d / "v1.mgh").dataobj).ravel()
    n = len(v)
    rng = np.random.default_rng(21)
    # significances: mostly small, three patches of large ones
    p = rng.exponential(0.43, n) * rng.choice([-1, 1], n)
    unit = a / np.linalg.norm(a, axis=1)[:, None]
    for k, s in (((1, 0, 0), 4.0), ((0, 1, 0), 3.0), ((0, 0, 1), -5.0)):
        p = np.where(unit @ np.array(k, float) > 0.93, s + p, p)
    made.values(d / "p.mgh", p)
    made.values(d / "up.mgh", np.abs(p) + 0.01)
    made.values(d / "one.mgh", np.where(unit[:, 0] > 0.8, unit[:, 0], 0))
    made.values(d / "map.mgh", np.where(unit[:, 2] > 0.9, 0, 6 + 3 * unit[:, 1]))
    (d / "fwhm.dat").write_text("7.5\n", encoding="utf-8")
    inside = np.flatnonzero(unit[:, 1] > 0.1)
    (d / "part.label").write_text(
        f"#!ascii label  , from subject a vox2ras=TkReg\n{len(inside)}\n"
        + "".join(f"{i} {a[i, 0]:.3f} {a[i, 1]:.3f} {a[i, 2]:.3f} 0.0\n" for i in inside),
        encoding="utf-8",
    )
    (d / "beyond.label").write_text(
        "#!ascii label  , from subject a vox2ras=TkReg\n2\n5 0 0 0 0\n90000000 0 0 0 0\n",
        encoding="utf-8",
    )
    t = d / "a/mri/transforms"
    (t / "other.xfm").write_text(
        (t / "talairach.xfm").read_text(encoding="utf-8").replace("Linear_Transform =\n", "Linear_Transform =\n", 1),
        encoding="utf-8",
    )  # fmt: skip
    (d / "average7/surf").mkdir(parents=True)
    (d / "average7/mri/transforms").mkdir(parents=True)
    shutil.copyfile(d / "a/surf/lh.white", d / "average7/surf/lh.white")
    shutil.copyfile(d / "a/mri/orig.mgz", d / "average7/mri/orig.mgz")
    shutil.copyfile(t / "talairach.xfm", d / "average7/mri/transforms/talairach.xfm")
    for name, seed, k in (("a", 5, 60), ("b", 6, 40), ("c", 7, 25)):
        csd(d / f"{name}.csd", seed, k, (20, 60))
    csd(d / "pos.csd", 8, 50, (20, 60), sign=1)
    csd(d / "neg.csd", 9, 50, (20, 60), sign=-1)
    csd(d / "thresh.csd", 10, 20, (20, 60), thresh=1.3)
    csd(d / "volume.csd", 11, 20, (20, 60), kind="volume", nreps=20)
    csd(d / "old.csd", 12, 20, (20, 60), nreps=20)
    lines = (d / "a.csd").read_text(encoding="utf-8").splitlines(keepends=True)
    count = next(i for i, x in enumerate(lines) if "nrepetitions" in x)
    (d / "nocount.csd").write_text("".join(lines[:count] + lines[count + 1 :]), encoding="utf-8")
    (d / "fewer.csd").write_text("".join(lines[:-20]), encoding="utf-8")
    lines[count] = "# nrepetitions 50\n"
    (d / "more.csd").write_text("".join(lines), encoding="utf-8")


def make_big(ws: Path, d: Path) -> None:
    src = ws / RUNS / RUN / "subjects/sub-01"
    for f in ("surf/lh.white", "label/lh.aparc.annot", "label/lh.cortex.label", "mri/transforms/talairach.xfm",
              "mri/orig.mgz", "surf/lh.sulc"):  # fmt: skip
        (d / "sub-01" / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / f, d / "sub-01" / f)


BIG: list[tuple[str, list[str]]] = [
    ("sulc", ["--in", "sulc", "curv", "--subject", "sub-01", "--hemi", "lh", "--thmin", "6", "--annot", "aparc", "--cortex", "--sum", "s.txt", "--o", "o.mgh"]),
    ("sulc-pos", ["--in", "sulc", "curv", "--subject", "sub-01", "--hemi", "lh", "--thmin", "4", "--sign", "pos", "--no-adjust", "--minarea", "50", "--sum", "s.txt", "--fwhm", "10", "--ocn", "n.mgh"]),
]  # fmt: skip


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the values, a threshold, a sign, where it looks, the table's columns, the outputs."""
    val = ["v1.mgh", "p.mgh", "one.mgh", "v3.mgh"][rng.integers(4)]
    w = ["--in", val, *S, "--thmin", f"{rng.uniform(0.2, 2.5):.2f}"]
    some = lambda q: rng.random() < q  # noqa: E731
    if some(0.6):
        w += ["--sign", ["abs", "pos", "neg"][rng.integers(3)]]
    if some(0.2):
        w += ["--no-adjust"]
    if some(0.2):
        w += ["--thmax", f"{rng.uniform(1, 3):.2f}"]
    if some(0.3):
        w += ["--minarea", f"{rng.uniform(0, 400):.0f}"]
    if some(0.2):
        w += ["--nclusters-max", str(rng.integers(1, 6))]
    if some(0.4):
        w += [["--cortex"], ["--clabel", "part.label"], ["--mask", "mask.mgh"]][rng.integers(3)]
        if some(0.3):
            w += ["--mask-inv"]
    if some(0.3):
        w += ["--annot", "aparc"]
    if some(0.4):
        w += ["--fwhm", f"{rng.uniform(2, 15):.1f}"]
        if some(0.5):
            w += ["--cwpvalthresh", f"{rng.uniform(0.01, 0.9):.2f}"]
        if some(0.4):
            w += ["--cwsig", "c.mgh"]
    if some(0.2):
        w += ["--bonferroni", str(rng.integers(1, 4))]
    for o, q in ((["--centroid"], 0.2), (["--nofixmni"], 0.2), (["--sig2p-max"], 0.2), (["--o", "o.mgh"], 0.4),
                 (["--ocn", "n.mgh"], 0.3), (["--fwhm-map", "map.mgh"], 0.2), (["--surf", "orig"], 0.2)):  # fmt: skip
        if some(q):
            w += o
    return [*w, *SUM]


ENV = {
    "csd-gte": {"FS_CSDPVALCLUSTSIZE_GTE": "1"},
    "oannot": {"FREESURFER_SEED": "7"},
    "average7-really": {},
}
#: What the official program takes from its memory in these calls.
MEMORY = ("surfpath-missing", "clabel-beyond", "csd-more-rows", "maxarea-none")


def cases(n: int, seed: int) -> list[Case]:
    out = [
        Case(k, w, memory=k in MEMORY, env={"FREESURFER_SEED": "7", **ENV.get(k, {})})
        for k, w in SMALL
    ]
    out += [Case(f"big-{k}", w, "big", env={"FREESURFER_SEED": "7"}) for k, w in BIG]
    draws = np.random.default_rng(seed)
    return out + [Case(f"random-{i}", drawn(draws), env={"FREESURFER_SEED": "7"}) for i in range(n)]


def mask(text: str) -> str:
    """The stamps of a summary: the time, the folder, the computer."""
    text = re.sub(r"(?m)^(# CreationTime ).*$", r"\1T", text)
    text = re.sub(r"(?m)^(# (?:cwd|sysname |hostname|machine ) ).*$", r"\1X", text)
    return re.sub(r"(?m)^(# cmdline ).*?mri_surfcluster ", r"\1mri_surfcluster ", text)


PROBE = Probe(
    program="mri_surfcluster",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    mask=mask,
    mask_files=mask,
    drawn=drawn,
    cut=True,
)

if __name__ == "__main__":
    raise SystemExit(blackbox.main(PROBE, __doc__))
