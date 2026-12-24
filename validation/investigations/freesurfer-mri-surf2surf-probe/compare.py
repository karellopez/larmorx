# SPDX-License-Identifier: Apache-2.0
"""mri_surf2surf as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official program,
never reads it. The behaviour it checks is ``specs/mri_surf2surf.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

The subjects of a case (each in a folder of its own):

- ``small``: subjects ``a`` (2,562 vertices), ``b`` (642) and ``c`` (642, the same count as ``b``), made here: a
  registration sphere, a white and a pial surface, thickness, sulcal depth, a cortex label, an annotation,
  a Talairach transform; values as volumes of one and three frames, as a cube, as integers, as ``.w`` files;
  registrations (``register.dat``, LTA); ``--random <n>`` adds ``n`` calls drawn at random;
- ``big``: a recorded head (``ds000005-sub-01-classic``) and the distribution's ``fsaverage5``: ``bbregister``'s call, a thickness
  taken to ``fsaverage5`` and to an icosahedron, an annotation.

    python -P validation/investigations/freesurfer-mri-surf2surf-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_surf2surf' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

The official program is never given ``--debug`` (it only prints its options). Run it boxed.
"""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import RUNS, Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

RUN = "ds000005-sub-01-classic"
AB = ["--srcsubject", "a", "--trgsubject", "b", "--hemi", "lh"]
AA = ["--s", "a", "--hemi", "lh"]
XYZ = [*AA, "--sval-xyz", "white"]
REG = ["--reg", "reg.dat"]


def to(*words: str, sub: list[str] = AB, val: str = "v1.mgh", out: str = "out.mgh") -> list[str]:
    return [*sub, "--sval", val, "--tval", out, *words]


SMALL: list[tuple[str, list[str]]] = [
    # the mapping
    ("map", to()),
    ("map-up", ["--srcsubject", "b", "--trgsubject", "a", "--hemi", "lh", "--sval", "vb.mgh", "--tval", "out.mgh"]),
    ("map-3-frames", to(val="v3.mgh")),
    ("map-nnf", to("--mapmethod", "nnf")),
    ("map-nohash", to("--nohash", "--mapmethod", "nnf")),
    ("map-jac", to("--jac")),
    ("map-jac-nnf", to("--jac", "--mapmethod", "nnf")),
    ("map-new", to("--new")),
    ("map-new-jac", to("--new", "--jac", val="v3.mgh")),
    ("map-new-nohash", to("--new", "--nohash", "--mapmethod", "nnf")),
    ("map-hits", to("--srchits", "./sh.w", "--srcdist", "./sd.w", "--trghits", "./th.w", "--trgdist", "td.mgh", "--vtxmap", "map.txt")),
    ("map-jac-hits", to("--jac", "--srchits", "./sh.w", "--trgdist", "td.mgh", "--vtxmap", "map.txt")),
    ("map-other-hemi", ["--srcsubject", "a", "--trgsubject", "b", "--srchemi", "lh", "--trghemi", "rh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("map-dual-hemi", ["--srcsubject", "a", "--trgsubject", "b", "--srchemi", "lh", "--trghemi", "rh", "--dual-hemi", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("map-reg-names", to("--srcsurfreg", "sphere.reg", "--trgsurfreg", "sphere.two")),
    ("map-surfreg", to("--surfreg", "sphere.two")),
    ("map-to-ico", ["--srcsubject", "a", "--trgsubject", "ico", "--trgicoorder", "3", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("map-to-ico0", ["--srcsubject", "a", "--trgsubject", "ico", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("map-from-ico", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("map-from-ico-order", ["--srcsubject", "ico", "--srcicoorder", "4", "--trgsubject", "b", "--hemi", "lh", "--sval", "./v1.w", "--sfmt", "w", "--tval", "out.mgh"]),
    ("map-from-ico-w", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "./v1.w", "--sfmt", "w", "--tval", "out.mgh"]),
    ("ico-to-ico", ["--srcsubject", "ico", "--trgsubject", "ico", "--trgicoorder", "2", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("ico-same", ["--srcsubject", "ico", "--trgsubject", "ico", "--trgicoorder", "4", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh", "--reshape"]),
    ("far-sphere", to("--trgsurfreg", "sphere.far")),
    ("far-sphere-new", to("--trgsurfreg", "sphere.far", "--new")),
    # the inputs' kinds
    ("same", to(sub=AA)),
    ("same-3-frames", to(sub=AA, val="v3.mgh")),
    ("cube", to(sub=AA, val="cube.mgh")),
    ("integers", to(sub=AA, val="int.mgh")),
    ("nifti", to(val="v3.nii.gz", out="out.nii.gz")),
    ("gifti-out", to(out="out.gii")),
    ("curv", to("--sfmt", "curv", val="thickness")),
    ("curv-path", to("--sfmt", "curv", val="a/surf/lh.sulc")),
    ("curv-missing", to("--sfmt", "curv", val="nosuch")),
    ("w-in", to("--sfmt", "w", val="./v1.w")),
    ("paint-in", to("--src_type", "paint", val="./v1.w")),
    ("w-missing", to("--sfmt", "paint", val="./nosuch.w")),
    ("wrong-count", to(sub=AA, val="vb.mgh")),
    ("missing-volume", to(val="nosuch.mgh")),
    ("unknown-type", to(val="what.xyz")),
    ("table", to(sub=AA, val="table.mgh")),
    # what a surface holds
    ("area", [*AB, "--sval-area", "white", "--tval", "out.mgh"]),
    ("area-jac", [*AB, "--sval-area", "white", "--jac", "--tval", "out.mgh"]),
    ("normals", [*AA, "--sval-nxyz", "white", "--tval", "out.mgh"]),
    ("xyz", [*XYZ, "--tval", "out.mgh"]),
    ("tal-xyz", [*AA, "--sval-tal-xyz", "white", "--tval", "out.mgh"]),
    ("tal-xyz-missing", ["--s", "b", "--hemi", "lh", "--sval-tal-xyz", "white", "--tval", "out.mgh"]),
    ("rip", [*AA, "--sval-rip", "white", "--tval", "out.mgh"]),
    ("annot", [*AB, "--sval-annot", "aparc.annot", "--tval", "b/label/lh.new.annot"]),
    ("annot-path", [*AB, "--sval-annot", "a/label/lh.aparc.annot", "--tval", "./out.annot"]),
    ("annot-missing", [*AB, "--sval-annot", "nosuch.annot", "--tval", "./out.annot"]),
    ("surface-missing", [*AA, "--sval-xyz", "nosuch", "--tval", "out.mgh"]),
    # positions into a surface
    ("tval-xyz", [*AB, "--sval-xyz", "white", "--tval-xyz", "a/mri/orig.mgz", "--tval", "./lh.white.a"]),
    ("tval-xyz-tal", [*AA, "--sval-tal-xyz", "white", "--tval-xyz", "a/mri/orig.mgz", "--tval", "./lh.tal"]),
    ("tval-xyz-reg", [*XYZ, *REG, "func.mgz", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("tval-xyz-reg-inv", [*XYZ, "--reg-inv", "reg.dat", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("tval-xyz-lta", [*XYZ, "--reg", "reg.lta", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("tval-xyz-lta-inv", [*XYZ, "--reg-inv", "reg.lta", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("lta-and-volume", [*XYZ, "--reg", "reg.lta", "func.mgz", "--tval", "./lh.func"]),
    ("lta-missing", [*XYZ, "--tval", "out.mgh", "--reg", "nosuch.lta"]),
    ("lta-missing-first", ["--reg", "nosuch.lta", *XYZ, "--tval", "out.mgh"]),
    ("reg-missing", [*XYZ, "--reg", "nosuch.dat", "--tval", "out.mgh"]),
    ("reg-volume-missing", [*XYZ, *REG, "nosuch.mgz", "--tval", "out.mgh"]),
    ("reg-mirror", [*XYZ, "--reg", "mirror.dat", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("reg-mirror-kept", [*XYZ, "--reg", "mirror.dat", "--no-rev-face-order", "--tval-xyz", "func.mgz", "--tval", "./lh.func"]),
    ("reg-lrrev", [*XYZ, "--reg-inv-lrrev", "reg.dat", "--tval", "out.mgh"]),
    ("tval-xyz-volume-missing", [*XYZ, "--tval-xyz", "nosuch.mgz", "--tval", "./x"]),
    ("tval-xyz-without-volume", [*XYZ, "--tval", "./x", "--tval-xyz"]),
    ("tval-xyz-area", [*AA, "--sval-area", "white", "--tval-xyz", "func.mgz", "--tval", "./x"]),
    ("projfrac", [*AA, "--projfrac", "white", "0.5", "--tval", "./lh.mid"]),
    ("projabs", [*AA, "--projabs", "white", "-1.25", "--tval", "./lh.in"]),
    ("projfrac-no-thickness", ["--s", "c", "--hemi", "lh", "--projfrac", "white", "0.5", "--tval", "./x"]),
    ("proj-norm", ["--proj-norm", "a/surf/lh.white", "2", "./lh.out"]),
    ("proj-norm-few", ["--proj-norm", "a/surf/lh.white", "2"]),
    ("proj-surf", ["--proj-surf", "a/surf/lh.white", "v1.mgh", "0.5", "./lh.out"]),
    ("proj-surf-few", ["--proj-surf", "a/surf/lh.white", "v1.mgh", "0.5"]),
    ("proj-surf-count", ["--proj-surf", "a/surf/lh.white", "vb.mgh", "0.5", "./lh.out"]),
    # bbregister's call
    ("rms", [*REG, "--reg-diff", "reg2.dat", "--sval-xyz", "white", "--rms", "rms.dat", *AA]),
    ("rms-mask", [*REG, "--reg-diff", "reg2.dat", "--sval-xyz", "white", "--rms", "rms.dat", "--rms-mask", "mask.mgh", *AA]),
    ("rms-mask-empty", [*REG, "--sval-xyz", "white", "--rms", "rms.dat", "--rms-mask", "zero.mgh", *AA]),
    ("rms-mask-count", [*REG, "--sval-xyz", "white", "--rms", "rms.dat", "--rms-mask", "vb.mgh", *AA]),
    ("rms-nodir", [*REG, "--sval-xyz", "white", "--rms", "nodir/rms.dat", *AA]),
    ("rms-without-reg", ["--sval-xyz", "white", "--rms", "rms.dat", *AA]),
    # patches
    ("patch", [*AB, "--patch", "cut.patch", "white", "1", "--tval", "./lh.out.patch", "--srcsurfreg", "sphere.reg"]),
    ("patch-missing", [*AB, "--patch", "nosuch.patch", "white", "1", "--tval", "./lh.out.patch"]),
    # smoothing and masks
    ("smooth-in", to("--nsmooth-in", "3", sub=AA)),
    ("smooth-out", to("--nsmooth-out", "4", val="v3.mgh")),
    ("smooth-both", to("--nsmooth-in", "2", "--nsmooth", "1")),
    ("smooth-slow", to("--nsmooth-in", "3", "--label-src", "lh.cortex.label", sub=AA)),
    ("fwhm", to("--fwhm", "8", sub=AA)),
    ("fwhm-src", to("--fwhm-src", "6", "--fwhm-trg", "10")),
    ("fwhm-and-steps", to("--fwhm", "8", "--nsmooth", "2")),
    ("fwhm-src-and-steps", to("--fwhm-src", "8", "--nsmooth-in", "2")),
    ("fwhm-missing-white", to("--fwhm", "8", sub=["--srcsubject", "a", "--trgsubject", "d", "--hemi", "lh"])),
    ("smooth0", to("--nsmooth-in", "0", sub=AA)),
    ("cortex", to("--cortex", "--nsmooth-in", "3", sub=AA)),
    ("cortex-other", to("--cortex", "--nsmooth-in", "2", "--nsmooth-out", "2")),
    ("cortex-mask-only", to("--cortex")),
    ("cortex-off", to("--cortex", "--no-cortex")),
    ("label-src", to("--label-src", "lh.cortex.label", sub=AA)),
    ("label-invert", to("--label-src", "lh.cortex.label", "--label-invert", "--nsmooth-in", "2", sub=AA)),
    ("label-trg", to("--label-trg", "lh.cortex.label")),
    ("label-missing", to("--label-src", "nosuch.label", sub=AA)),
    ("label-too-large", to("--label-trg", "a/label/lh.cortex.label")),
    ("prune", to("--prune", "--nsmooth-in", "2", sub=AA, val="v3.mgh")),
    ("prune-out-same", to("--prune", "--nsmooth-out", "2", sub=AA, val="v3.mgh")),
    ("prune-out", to("--prune", "--nsmooth-out", "2")),
    ("prune-out-equal-counts", to("--prune", "--nsmooth-out", "2", sub=["--srcsubject", "b", "--trgsubject", "c", "--hemi", "lh"], val="vb.mgh")),
    ("prune-label", to("--prune", "--nsmooth-in", "2", "--label-src", "lh.cortex.label", sub=AA)),
    ("prune-thr", to("--prune", "--prune_thr", "0.5", "--nsmooth-in", "2", sub=AA)),
    ("prune-alone", to("--prune", sub=AA)),
    ("conv", to("--conv", "--fwhm-src", "12", sub=AA)),
    ("conv-out", to("--conv", "--fwhm", "20", val="v3.mgh")),
    ("conv-steps", to("--conv", "--nsmooth-in", "2", sub=AA)),
    # the values
    ("mul", to("--mul", "2.5", sub=AA)),
    ("div", to("--div", "-3", sub=AA)),
    ("mul-text", to("--mul", "x", sub=AA)),
    ("div-zero", to("--div", "0", sub=AA)),
    ("ones", to("--ones", "--jac")),
    ("synth", to("--synth", "--seed", "77", sub=AA)),
    ("synth-norm-var", to("--synth", "--seed", "5", "--norm-var", sub=AA, val="v3.mgh")),
    ("norm-var", to("--norm-var", sub=AA)),
    # the outputs
    ("reshape", to("--reshape", sub=AA)),
    ("reshape-factor", to("--reshape-factor", "3", val="v3.mgh")),
    ("reshape-ico", ["--srcsubject", "a", "--trgsubject", "ico", "--trgicoorder", "3", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh", "--reshape"]),
    ("reshape3d", to("--reshape3d", sub=AA)),
    ("split", to("--split", val="v3.mgh", out="out.mgh")),
    ("w-out", to("--tfmt", "w", "--frame", "2", val="v3.mgh", out="./out.w")),
    ("curv-out", to("--trg_type", "curv", "--frame", "1", val="v3.mgh", out="./lh.out")),
    ("curv-out-frame", to("--trg_type", "curv", "--frame", "7", val="v3.mgh", out="./lh.out")),
    ("curv-out-subject", to("--trg_type", "curv", out="out")),
    ("out-unknown", to(out="out.xyz")),
    ("out-nodir", to(out="nodir/out.mgh")),
    ("out-nodir-w", to("--tfmt", "w", out="nodir/out.w")),
    ("out-nodir-surface", [*XYZ, "--tval-xyz", "func.mgz", "--tval", "nodir/lh.x"]),
    ("srcdump", to("--srcdump", "src.txt", "--trgdump", "trg.txt")),
    ("trgdump-nodir", to("--trgdump", "nodir/trg.txt")),
    ("sd", ["--sd", "sub", "--s", "e", "--hemi", "lh", "--sval", "vb.mgh", "--tval", "out.mgh"]),
    # what is missing
    ("no-source", ["--trgsubject", "b", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("no-target", ["--srcsubject", "a", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("no-values", [*AB, "--tval", "out.mgh"]),
    ("no-output", [*AB, "--sval", "v1.mgh"]),
    ("no-hemi", ["--s", "a", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("no-target-hemi", ["--s", "a", "--srchemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("two-values", [*XYZ, "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("no-registration", to("--srcsurfreg", "nosuch")),
    ("no-target-registration", to("--trgsurfreg", "nosuch")),
    ("no-subject", ["--srcsubject", "z", "--trgsubject", "b", "--hemi", "lh", "--sval", "v1.mgh", "--tval", "out.mgh"]),
    ("ico-without-values", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval-xyz", "white", "--tval", "out.mgh"]),
    ("ico-curv", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "a/surf/lh.sulc", "--sfmt", "curv", "--tval", "out.mgh"]),
    ("ico-wrong-count", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "odd.mgh", "--tval", "out.mgh"]),
    ("ico-w-missing", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "./nosuch.w", "--sfmt", "w", "--tval", "out.mgh"]),
    ("ico-w-empty", ["--srcsubject", "ico", "--trgsubject", "b", "--hemi", "lh", "--sval", "./empty.w", "--sfmt", "w", "--tval", "out.mgh"]),
    ("mapmethod-unknown", to("--mapmethod", "zz")),
    # the command line
    ("noargs", []),
    ("help", ["--help"]),
    ("version", ["--version"]),
    ("version-and-more", ["--version", *to()]),
    ("all-info", ["--all-info"]),
    ("unknown", ["--zz"]),
    ("one-dash", ["-sval", "v1.mgh"]),
    ("word", ["v1.mgh"]),
    ("upper", ["--S", "a", "--HEMI", "lh"]),
    *[(f"last-{o[2:]}", [o]) for o in ("--seed", "--sd", "--s", "--sval", "--sval-xyz", "--patch", "--projabs", "--reg",
                                        "--reg-diff", "--rms", "--srcicoorder", "--nsmooth-in", "--fwhm", "--label-src", "--tval",
                                        "--frame", "--hemi", "--surfreg", "--mapmethod", "--mul", "--vtxmap", "--prune_thr", "--proj-surf")],
]  # fmt: skip

#: Cases whose end depends on what the official program's memory held.
MEMORY = {"ico-w-empty"}

BIG: list[tuple[str, list[str]]] = [
    ("bbregister", ["--reg", "reg.dat", "--reg-diff", "reg2.dat", "--sval-xyz", "white", "--rms", "rms.dat", "--s", "sub-01", "--hemi", "lh"]),
    ("thickness", ["--srcsubject", "sub-01", "--trgsubject", "fsaverage5", "--hemi", "lh", "--sval", "thickness", "--sfmt", "curv", "--tval", "out.mgh"]),
    ("thickness-smooth", ["--s", "sub-01", "--hemi", "lh", "--sval", "thickness", "--sfmt", "curv", "--fwhm", "5", "--cortex", "--tval", "out.mgh"]),
    ("up", ["--srcsubject", "fsaverage5", "--trgsubject", "sub-01", "--hemi", "lh", "--sval", "thickness", "--sfmt", "curv", "--tval", "out.mgh"]),
    ("area-ico", ["--srcsubject", "sub-01", "--trgsubject", "ico", "--trgicoorder", "5", "--hemi", "lh", "--sval-area", "white", "--jac", "--tval", "out.mgh"]),
    ("annotation", ["--srcsubject", "sub-01", "--trgsubject", "fsaverage5", "--hemi", "lh", "--sval-annot", "aparc.annot", "--tval", "./out.annot"]),
    ("midthickness", ["--s", "sub-01", "--hemi", "lh", "--projfrac", "white", "0.5", "--tval", "./lh.mid"]),
]  # fmt: skip


def ball(order: int, ws: Path) -> tuple[np.ndarray, np.ndarray]:
    """The distribution's icosahedron of an order: its unit vertices and its faces."""
    t = (ws / FS_HOME / f"lib/bem/ic{order}.tri").read_text(encoding="utf-8").split()
    n = int(t[0])
    v = np.array(t[1 : 1 + 4 * n], float).reshape(n, 4)[:, 1:]
    m = int(t[1 + 4 * n])
    f = np.array(t[2 + 4 * n : 2 + 4 * n + 4 * m], int).reshape(m, 4)[:, 1:] - 1
    return v / np.linalg.norm(v, axis=1)[:, None], f


INFO = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz",
        "volume": np.array([64, 64, 64]), "voxelsize": np.array([2.0, 2.0, 2.0]), "xras": np.array([-1.0, 0, 0]),
        "yras": np.array([0, 0, -1.0]), "zras": np.array([0, 1.0, 0]), "cras": np.array([1.0, -2.0, 3.0])}  # fmt: skip


def turn(seed: int, size: float) -> np.ndarray:
    a = np.random.default_rng(seed).normal(size=(3, 3)) * size
    q = np.linalg.qr(np.eye(3) + a - a.T)[0]
    return q * np.sign(np.diag(q))


def w_file(path: Path, values: np.ndarray) -> None:
    b = (0).to_bytes(2, "big") + len(values).to_bytes(3, "big")
    for k, v in enumerate(values):
        b += k.to_bytes(3, "big") + np.array(v, ">f4").tobytes()
    path.write_bytes(b)


def values(path: Path, v: np.ndarray, dtype=np.float32) -> None:
    """Values (vertices, frames) as a volume; a cube of values (4 dimensions) as it is."""
    v = np.asarray(v)
    a = v if v.ndim > 2 else v.reshape(v.shape[0], 1, 1, -1)
    a = a[..., 0] if a.ndim == 4 and a.shape[3] == 1 else a
    nb.save(nb.MGHImage(a.astype(dtype), np.diag([-1.0, 1, 1, 1])), path)


def subject(
    d: Path, name: str, v: np.ndarray, f: np.ndarray, seed: int, hemis=("lh",), full: bool = True
) -> None:
    rng = np.random.default_rng(seed)
    surf, label = d / name / "surf", d / name / "label"
    surf.mkdir(parents=True)
    label.mkdir()
    k = rng.normal(size=(5, 3)) * 2.5
    for hemi in hemis:
        save = lambda n, xyz, h=hemi: nb.freesurfer.write_geometry(  # noqa: E731
            surf / f"{h}.{n}", xyz, f, create_stamp="made", volume_info=INFO
        )
        save("sphere.reg", v @ turn(seed, 0.05).T * 100)
        save("sphere.two", v @ turn(seed + 50, 0.2).T * 100)
        bump = np.sin(v @ k.T).sum(axis=1)
        white = v * (40 + 2.5 * bump)[:, None]
        if not full:
            continue
        save("white", white)
        save("orig", white * 1.01)
        thickness = 2.5 + np.cos(v @ k.T).sum(axis=1) / 3
        for n, s in (("thickness", thickness), ("sulc", bump)):
            nb.freesurfer.write_morph_data(surf / f"{hemi}.{n}", s.astype(np.float32), fnum=len(f))
        inside = np.flatnonzero(v[:, 0] > -0.7)
        (label / f"{hemi}.cortex.label").write_text(
            f"#!ascii label  , from subject {name} vox2ras=TkReg\n{len(inside)}\n"
            + "".join(f"{i} {white[i, 0]:.3f} {white[i, 1]:.3f} {white[i, 2]:.3f} 0.0\n" for i in inside),
            encoding="utf-8",
        )  # fmt: skip
        part = (v[:, 2] > 0.3).astype(int) + 2 * (v[:, 1] > 0)
        table = np.array([[25, 5, 25, 0], [200, 20, 20, 0], [20, 200, 20, 0], [20, 20, 200, 0]])
        nb.freesurfer.write_annot(label / f"{hemi}.aparc.annot", part, table,
                                  ["unknown", "red", "green", "blue"], fill_ctab=True)  # fmt: skip


def register(path: Path, subject: str, m: np.ndarray) -> None:
    rows = "".join(" ".join(f"{x:.6f}" for x in r) + "\n" for r in m)
    path.write_text(f"{subject}\n2.000000\n3.000000\n0.150000\n{rows}round\n", encoding="utf-8")


def moved(seed: int, size: float) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] = turn(seed, size)
    m[:3, 3] = np.random.default_rng(seed).normal(size=3) * 20 * size
    return m


def make_registrations(d: Path, subject_name: str, volume: Path) -> None:
    register(d / "reg.dat", subject_name, moved(1, 0.05))
    register(d / "reg2.dat", subject_name, moved(2, 0.02))
    mirror = moved(1, 0.05) @ np.diag([-1.0, 1, 1, 1])
    register(d / "mirror.dat", subject_name, mirror)
    affine = np.array([[-2.0, 0, 0, 44], [0, 0, 3.0, -45], [0, -2.0, 0, 41], [0, 0, 0, 1]])
    nb.save(nb.MGHImage(np.ones((40, 40, 30), np.float32), affine), d / "func.mgz")
    geometry = lambda vol, size, dc, c: (  # noqa: E731
        f"valid = 1  # volume info valid\nfilename = {vol}\nvolume = {size[0]} {size[1]} {size[2]}\nvoxelsize = "
        + " ".join(f"{s:.6f}" for s in size[3:]) + f"\n{dc}cras   = {c}\n"
    )  # fmt: skip
    axes = "xras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\n"
    rows = "".join(" ".join(f"{x:.15e}" for x in r) + "\n" for r in moved(3, 0.05))
    (d / "reg.lta").write_text(
        "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n" + rows
        + "src volume info\n" + geometry("func.mgz", (40, 40, 30, 2, 2, 3), axes, "4.0 0.0 1.0")
        + "dst volume info\n" + geometry(volume, (64, 64, 64, 2, 2, 2), axes, "1.0 -2.0 3.0")
        + f"subject {subject_name}\nfscale 0.150000\n", encoding="utf-8")  # fmt: skip


def make_small(ws: Path, d: Path) -> None:
    v4, f4 = ball(4, ws)
    v3, f3 = ball(3, ws)
    subject(d, "a", v4, f4, 1)
    subject(d, "b", v3, f3, 2, ("lh", "rh"))
    subject(d, "c", v3, f3, 3)
    (d / "c/surf/lh.thickness").unlink()
    subject(d, "d", v3, f3, 4, full=False)
    subject(d / "sub", "e", v3, f3, 5)
    s = d / "a/surf"
    nb.freesurfer.write_geometry(s / "lh.rh.sphere.reg", v4 @ turn(9, 0.1).T * 100, f4, create_stamp="made", volume_info=INFO)  # fmt: skip
    far = v3 * 100
    far[17] *= 5
    far[90] = (900.0, 20.0, -3.0)
    nb.freesurfer.write_geometry(d / "b/surf/lh.sphere.far", far, f3, create_stamp="made", volume_info=INFO)  # fmt: skip
    mri = d / "a/mri"
    (mri / "transforms").mkdir(parents=True)
    affine = np.array([[-2.0, 0, 0, 65], [0, 0, 2.0, -66], [0, -2.0, 0, 67], [0, 0, 0, 1]])
    for name in ("orig", "brain"):
        nb.save(nb.MGHImage(np.ones((64, 64, 64), np.uint8), affine), mri / f"{name}.mgz")
    rows = "\n".join(" ".join(f"{x:.6f}" for x in r) for r in moved(4, 0.08)[:3])
    (mri / "transforms/talairach.xfm").write_text(
        f"MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n",
        encoding="utf-8",
    )
    rng = np.random.default_rng(8)
    n, m = len(v4), len(v3)
    one = np.sin(v4 @ rng.normal(size=(4, 3)).T * 3).sum(axis=1)
    one[rng.integers(n, size=200)] = 0
    values(d / "v1.mgh", one)
    three = np.stack([one, rng.normal(size=n), v4[:, 2] * 7], axis=1)
    three[rng.integers(n, size=99), 1] = 0
    values(d / "v3.mgh", three)
    nb.save(
        nb.Nifti1Image(three.reshape(n, 1, 1, 3).astype(np.float32), np.eye(4)), d / "v3.nii.gz"
    )
    values(d / "vb.mgh", np.where(rng.random(m) < 0.2, 0, rng.normal(size=m)))
    values(d / "cube.mgh", three.reshape(n // 6, 3, 2, 3))
    values(d / "int.mgh", np.rint(one * 50), np.int16)
    values(d / "mask.mgh", v4[:, 0] > 0)
    values(d / "zero.mgh", np.zeros(n))
    values(d / "odd.mgh", np.zeros(100))
    values(d / "table.mgh", np.rint(one * 3), np.int32)
    w_file(d / "v1.w", one)
    w_file(d / "empty.w", one[:0])
    (d / "what.xyz").write_text("what\n", encoding="utf-8")
    # a patch: the vertices kept, those on its border negative
    keep = np.flatnonzero(v4[:, 2] > -0.5)
    b = np.array([-1, len(keep)], ">i4").tobytes()
    for k in keep:
        b += np.array(k + 1, ">i4").tobytes() + (v4[k] * 40).astype(">f4").tobytes()
    (s / "lh.cut.patch").write_bytes(b)
    make_registrations(d, "a", Path("orig.mgz"))


def make_big(ws: Path, d: Path) -> None:
    src = ws / RUNS / RUN / "subjects/sub-01"
    for f in ("surf/lh.white", "surf/lh.orig", "surf/lh.sphere.reg", "surf/lh.thickness", "label/lh.aparc.annot",
              "label/lh.cortex.label", "mri/transforms/talairach.xfm"):  # fmt: skip
        (d / "sub-01" / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / f, d / "sub-01" / f)
    av = ws / FS_HOME / "subjects/fsaverage5"
    for f in ("surf/lh.white", "surf/lh.sphere.reg", "surf/lh.thickness", "label/lh.cortex.label"):
        (d / "fsaverage5" / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(av / f, d / "fsaverage5" / f)
    make_registrations(d, "sub-01", Path("orig.mgz"))


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the mapping, the smoothing and the values' options together."""
    pairs = [
        ("a", "b", "v3.mgh"),
        ("b", "a", "vb.mgh"),
        ("a", "a", "v3.mgh"),
        ("b", "c", "vb.mgh"),
        ("a", "ico", "v1.mgh"),
    ]
    src, trg, val = pairs[rng.integers(len(pairs))]
    words = [
        "--srcsubject",
        src,
        "--trgsubject",
        trg,
        "--hemi",
        "lh",
        "--sval",
        val,
        "--tval",
        "out.mgh",
    ]
    if trg == "ico":
        words += ["--trgicoorder", str(rng.integers(1, 5))]
    chance = lambda p: rng.random() < p  # noqa: E731
    for word, p in (("--jac", 0.3), ("--new", 0.4), ("--prune", 0.2), ("--reshape", 0.15)):
        words += [word] if chance(p) else []
    if chance(0.3):
        words += ["--mapmethod", "nnf"]
    if chance(0.4):
        words += ["--nsmooth-in", str(rng.integers(1, 6))]
    if chance(0.3) and trg != "ico":
        words += ["--fwhm", str(rng.integers(3, 12))]
    if chance(0.3):
        words += ["--label-src", "lh.cortex.label"]
    if chance(0.3):
        words += ["--surfreg", "sphere.two"] if trg != "ico" else ["--srcsurfreg", "sphere.two"]
    if chance(0.3):
        words += ["--mul", f"{rng.normal() * 3:.3f}"]
    return words


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(name, words, memory=name in MEMORY) for name, words in SMALL]
    out += [Case(f"big-{name}", words, "big") for name, words in BIG]
    out += [
        Case("no-subjects-dir", to(), env={"SUBJECTS_DIR": None}),
        Case("slow-smoother", to("--nsmooth-in", "3", "--label-src", "lh.cortex.label", sub=AA),
             env={"USE_FAST_SURF_SMOOTHER": "0"}),
        Case("pairs-file", to("--new"), env={"FS_MRISAPPLYREG_STVPAIR": "pairs.txt"}),
    ]  # fmt: skip
    for k in range(seed, seed + n):
        out.append(Case(f"random-{k}", drawn(np.random.default_rng(k))))
    return out


PROBE = Probe(
    program="mri_surf2surf",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    refused=("--debug",),
    drawn=drawn,
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
