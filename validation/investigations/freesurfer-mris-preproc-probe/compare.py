# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer 8.2.0's ``mris_preproc`` as a black box against a candidate: every option, message and failure of
``specs/mris_preproc.md`` on made subjects, and calls drawn at random.

Open to FreeSurfer clean-room implementers (``README.md``): it holds no FreeSurfer code; it runs the official script and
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

from larmorx_validation.freesurfer import blackbox
from larmorx_validation.freesurfer.blackbox import Case, Probe

_spec = importlib.util.spec_from_file_location(
    "surf2surf_probe",
    Path(__file__).resolve().parents[1] / "freesurfer-mri-surf2surf-probe" / "compare.py",
)
made = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(made)

AB = ["--s", "a", "--s", "b"]
OUT = ["--out", "out.mgh"]


def of(*words: str, sub: list[str] = AB, out: list[str] = OUT, hemi: str = "lh") -> list[str]:
    """A call: the subjects, the hemisphere, the options, the output."""
    return [*sub, "--hemi", hemi, *words, *out]


T = ["--meas", "thickness"]
V = ["--iv", "func.mgz", "reg.dat", "--iv", "func.mgz", "regb.dat"]
SMALL: list[tuple[str, list[str]]] = [
    ("thickness", of(*T)),
    ("target", of(*T, "--target", "c", "--surfreg", "sphere.reg")),
    ("target-own", of(*T, "--target", "c")),
    ("subject-word", of(*T, sub=["--subject", "a", "--subject", "b"])),
    ("one", of(*T, sub=["--s", "a"])),
    ("file", of(*T, sub=["--f", "list.txt"])),
    ("fsgd", of(*T, sub=["--fsgd", "group.fsgd"])),
    ("qdec", of(*T, sub=["--qdec", "qdec.dat"])),
    ("qdec-long", of(*T, sub=["--qdec-long", "long.dat"])),
    ("file-missing", of(*T, sub=["--f", "none.txt"])),
    ("fsgd-missing", of(*T, sub=["--fsgd", "none.fsgd"])),
    # the values
    ("area-meas", of("--meas", "area")),
    ("area-no-jac", of("--meas", "area", "--no-jac")),
    ("jac", of(*T, "--jac")),
    ("area-surface", of("--area", "white")),
    ("tal-xyz", of("--tal-xyz", "white", sub=["--s", "a"])),
    ("label", of("--label", "aparc.annot")),
    ("label-mgz", of("--label", "parts")),
    ("measdir", of("--meas", "extra", "--measdir", "other")),
    ("surfdir", of(*T, "--surfdir", "surf")),
    ("is", of("--is", "a/surf/lh.thickness", "--is", "b/surf/lh.thickness", "--srcfmt", "curv")),
    ("is-volume", of("--is", "v1.mgh", "--is", "vb.mgh")),
    ("is-count", of("--is", "v1.mgh")),
    ("is-missing", of("--is", "none.mgh")),
    ("is-and-meas", of(*T, "--is", "v1.mgh", "--is", "vb.mgh")),
    ("iv", ["--hemi", "lh", *V, *OUT]),
    ("iv-projfrac", ["--hemi", "lh", *V, "--projfrac", "0.5", *OUT]),
    ("iv-projfrac-max", ["--hemi", "lh", *V, "--projfrac-max", "0", "1", "0.5", *OUT]),
    ("iv-projfrac-avg", ["--hemi", "lh", *V, "--projfrac-avg", "0", "1", "0.5", *OUT]),
    ("iv-two-projections", ["--hemi", "lh", *V, "--projfrac", "0.5", "--projfrac-avg", "0", "1", "0.5", *OUT]),
    ("iv-no-mask", ["--hemi", "lh", *V, "--no-mask-non-cortex", *OUT]),
    ("iv-synth", ["--hemi", "lh", *V, "--synth", "--dontrun", *OUT]),
    ("iv-and-s", ["--hemi", "lh", *V, *AB, *OUT]),
    ("iv-missing", ["--hemi", "lh", "--iv", "none.mgz", "reg.dat", *OUT]),
    ("iv-reg-missing", ["--hemi", "lh", "--iv", "func.mgz", "none.dat", *OUT]),
    ("iv-and-meas", of(*T, "--iv", "func.mgz", "reg.dat", sub=["--s", "b"])),
    ("etiv", of(*T, "--etiv")),
    ("etiv-missing", of(*T, "--etiv", sub=["--s", "c"])),
    ("synth", of(*T, "--synth", "--dontrun")),
    # the mapping and the smoothing
    ("surfreg", of(*T, "--surfreg", "sphere.two")),
    ("srcsurfreg", of(*T, "--srcsurfreg", "sphere.two", "--trgsurfreg", "sphere.reg")),
    ("trghemi", of(*T, "--trghemi", "rh")),
    ("srchemi", of(*T, "--srchemi", "rh", sub=["--s", "b"])),
    ("dual-hemi", of(*T, "--dual-hemi", "--trghemi", "rh", sub=["--s", "a"])),
    ("no-hash", of(*T, "--no-hash", sub=["--s", "b"])),
    ("fwhm", of(*T, "--fwhm", "10")),
    ("fwhm-src", of(*T, "--fwhm-src", "10")),
    ("niters", of(*T, "--niters", "3")),
    ("niters-src", of(*T, "--niters-src", "3")),
    ("fwhm-and-niters", of(*T, "--fwhm", "10", "--niters", "3")),
    ("fwhm-and-niters-src", of(*T, "--fwhm-src", "10", "--niters-src", "3")),
    ("no-cortex-only", of(*T, "--no-cortex-only", "--fwhm", "5")),
    # several subjects into one
    ("mean", of(*T, "--mean")),
    ("std", of(*T, "--std")),
    ("mean-and-std", of(*T, "--mean", "--std")),
    ("paired-diff", of(*T, "--paired-diff")),
    ("paired-diff-odd", of(*T, "--paired-diff", sub=["--s", "a"])),
    ("paired-diff-norm", of(*T, "--paired-diff-norm")),
    ("paired-diff-norm1", of(*T, "--paired-diff-norm1")),
    ("paired-diff-norm2", of(*T, "--paired-diff-norm2")),
    ("no-prune", of(*T, "--no-prune")),
    ("xhemi", of(*T, "--xhemi", "--paired-diff", sub=["--s", "x"])),
    ("xhemi-rh", of(*T, "--xhemi", "--paired-diff", sub=["--s", "x"], hemi="rh")),
    ("xhemi-only", of(*T, "--xhemi-only", sub=["--s", "x"])),
    ("xhemi-missing", of(*T, "--xhemi", sub=["--s", "a"])),
    # the output
    ("out-mgz", of(*T, out=["--o", "out.mgz"])),
    ("out-nii", of(*T, out=["--out", "deep/er/out.nii.gz"])),
    ("out-w", of(*T, out=["--out", "out.w"])),
    ("out-unknown", of(*T, out=["--out", "out.xyz"])),
    ("reshape", of(*T, "--reshape")),
    ("mgz", of(*T, "--mgz", "--nocleanup", "--tmpdir", "tmp/work")),
    ("tmpdir", of(*T, "--tmpdir", "keep")),
    ("log", of(*T, "--log", "my.log")),
    ("nolog", of(*T, "--nolog")),
    ("dontrun", of(*T, "--dontrun")),
    # the cache
    ("cache-out", of(*T, "--cache-out", "thick.cache", "--fwhm", "5")),
    ("cache-out-only", of(*T, "--cache-out", "thick.cache", "--cache-out-only", "work", out=[])),
    ("cache-out-update", of(*T, "--cache-out", "there", "--cache-out-update", "work", out=[])),
    ("cache-in", of("--cache-in", "there")),
    ("cache-in-missing", of("--cache-in", "none")),
    ("cache-in-and-meas", of(*T, "--cache-in", "there")),
    # what is refused
    ("nothing", []),
    ("help", ["--help"]),
    ("version", ["--version"]),
    ("no-subject", ["--hemi", "lh", *T, *OUT]),
    ("no-hemi", [*AB, *T, *OUT]),
    ("only-srchemi", [*AB, "--srchemi", "lh", *T, *OUT]),
    ("no-out", of(*T, out=[])),
    ("no-input", of()),
    ("target-missing", of(*T, "--target", "nobody")),
    ("subject-missing", of(*T, sub=["--s", "nobody"])),
    ("meas-missing", of("--meas", "none")),
    ("meas-and-projfrac", of(*T, "--projfrac", "0.5")),
    ("f-and-fsgd", of(*T, sub=["--f", "list.txt", "--fsgd", "group.fsgd"])),
    ("unknown", of(*T, "--what")),
    ("value-missing", [*AB, "--hemi", "lh", *T, "--out"]),
    ("values-missing", [*AB, "--iv", "func.mgz"]),
    ("three-missing", [*AB, "--projfrac-max", "0"]),
    ("sf-alone", ["--sf", "sessions", "--hemi", "lh", *OUT]),
    ("df-missing", ["--df", "none", "--hemi", "lh", *OUT]),
    ("subjects-dir", of(*T, "--SUBJECTS_DIR", "sub", sub=["--s", "e"])),
]  # fmt: skip


def make_small(ws: Path, d: Path) -> None:
    made.make_small(ws, d)
    v3, f3 = made.ball(3, ws)
    made.subject(d, "fsaverage", v3, f3, 9, ("lh", "rh"))
    made.subject(d / "sub", "fsaverage", v3, f3, 9)
    # a subject with its mirrored self
    made.subject(d, "x", v3, f3, 11, ("lh", "rh"))
    made.subject(d / "x", "xhemi", v3, f3, 12, ("lh", "rh"))
    rng = np.random.default_rng(31)
    for name in ("a", "b", "fsaverage", "x"):
        for hemi in ("lh", "rh"):
            f = d / name / "surf" / f"{hemi}.white"
            if not f.exists():
                continue
            n = len(nb.freesurfer.read_geometry(f)[0])
            nb.freesurfer.write_morph_data(
                f.with_name(f"{hemi}.area"), (0.5 + rng.random(n)).astype(np.float32), fnum=2 * n
            )
    for name, n in (("a", 2562), ("b", 642)):
        (d / name / "other").mkdir()
        nb.freesurfer.write_morph_data(
            d / name / "other/lh.extra", rng.normal(size=n).astype(np.float32), fnum=2 * n
        )
        (d / name / "stats").mkdir()
        (d / name / "stats/aseg.stats").write_text(
            "# Measure EstimatedTotalIntraCranialVol, eTIV, Estimated Total Intracranial Volume, "
            f"{1400000 + 1000 * n}.250000, mm^3\n",
            encoding="utf-8",
        )
        nb.save(
            nb.MGHImage(rng.integers(1, 4, (n, 1, 1)).astype(np.int32), np.eye(4)),
            d / name / "label/lh.parts.mgz",
        )
        values = rng.normal(size=(642, 1, 1)).astype(np.float32)
        nb.save(nb.MGHImage(values, np.eye(4)), d / name / "surf/lh.there.mgh")
    # what the right hemisphere's registration of the left one is called
    shutil.copyfile(d / "a/surf/lh.sphere.reg", d / "a/surf/lh.rh.sphere.reg")
    made.register(d / "regb.dat", "b", made.moved(6, 0.05))
    for name in ("fsaverage.sphere.reg", "c.sphere.reg"):
        for s in ("a", "b"):
            shutil.copyfile(d / s / "surf/lh.sphere.two", d / s / "surf" / f"lh.{name}")
    (d / "list.txt").write_text("a\nb\n", encoding="utf-8")
    (d / "group.fsgd").write_text(
        "GroupDescriptorFile 1\nTitle made\nClass One\nVariables Age\nInput a One 30\nInput b One 40\n",
        encoding="utf-8",
    )
    (d / "qdec.dat").write_text("fsid age\n# a comment\na 30\n\nb 40\n", encoding="utf-8")
    (d / "long.dat").write_text("fsid fsid-base age\na one 30\n", encoding="utf-8")
    shutil.copytree(d / "a", d / "a.long.one")
    (d / "keep").mkdir()
    (d / "keep/mine.txt").write_text("mine\n", encoding="utf-8")
    (d / "work").mkdir()
    (d / "work/mine.txt").write_text("mine\n", encoding="utf-8")


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the values, the subjects, a registration, smoothing, what is made of them."""
    some = lambda q: rng.random() < q  # noqa: E731
    sub = [["--s", "a", "--s", "b"], ["--s", "b", "--s", "a", "--s", "x"], ["--f", "list.txt"], ["--s", "b"]][rng.integers(4)]  # fmt: skip
    w = ["--meas", ["thickness", "sulc", "area"][rng.integers(3)]]
    if some(0.3):
        w += [["--surfreg", "sphere.two"], ["--trgsurfreg", "sphere.two"], ["--srcsurfreg", "sphere.two"]][rng.integers(3)]  # fmt: skip
    if some(0.4):
        w += [["--fwhm", str(rng.integers(1, 25))], ["--niters", str(rng.integers(1, 9))]][rng.integers(2)]  # fmt: skip
    if some(0.3):
        w += [["--fwhm-src", str(rng.integers(1, 25))], ["--niters-src", str(rng.integers(1, 9))]][rng.integers(2)]  # fmt: skip
    for o, q in ((["--no-cortex-only"], 0.3), (["--no-prune"], 0.3), (["--jac"], 0.2), (["--no-jac"], 0.2),
                 (["--no-hash"], 0.1), (["--reshape"], 0.1)):  # fmt: skip
        if some(q):
            w += o
    if some(0.4):
        w += [["--mean"], ["--std"], ["--paired-diff"], ["--paired-diff-norm"], ["--paired-diff-norm1"], ["--paired-diff-norm2"]][rng.integers(6)]  # fmt: skip
    return of(*w, sub=sub, out=["--out", ["out.mgh", "out.mgz", "o/out.nii.gz"][rng.integers(3)]])


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(k, w) for k, w in SMALL]
    draws = np.random.default_rng(seed)
    return out + [Case(f"random-{i}", drawn(draws)) for i in range(n)]


def mask(text: str) -> str:
    """The times, the process number of the temporary folder, the computer, what ``ls`` tells of a file."""
    text = re.sub(r"tmp\.mris_preproc\.\d+", "tmp.mris_preproc.N", text)
    text = re.sub(r"(?m)^.*\b(?:19|20)\d\d$", "DATE", text)
    text = re.sub(r"(?m)^(#@# \S+ \S+ ).* (-+)$", r"\1T \2", text)
    text = re.sub(r"(?m)^Linux .*$", "UNAME", text)
    text = re.sub(r"(?m)^-r\S+ .* (\S+)$", r"LS \1", text)
    text = re.sub(r"(?m)^(?:sysname|hostname|machine|user) .*$", "SYSTEM", text)
    text = re.sub(r"(?m)^(.*(?:seed|Seed).*?)\d{4,}", r"\1N", text)
    return re.sub(r"(?m)^\S*/(mris_preproc )", r"\1", text)


PROBE = Probe(
    program="mris_preproc",
    cases=cases,
    inputs={"small": make_small},
    mask=mask,
    mask_files=mask,
    drawn=drawn,
)

if __name__ == "__main__":
    raise SystemExit(blackbox.main(PROBE, __doc__))
