# SPDX-License-Identifier: Apache-2.0
"""Parity of ``lta_convert`` (the clean room of crate larmorx-fs-volumes, written from
``specs/lta_convert.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes and transform files made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`). No run is stored in the oracle-output cache:
the key does not hold the folder's files, and a run takes some 15 ms.
"""

from __future__ import annotations

import itertools
import shlex
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    compare,
    compare_lines,
    folder,
    logged_calls,
    times,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-lta-convert"
PROGRAM = "lta_convert"
#: The defects by which FreeSurfer answers from memory that is not the file's, or crashes where the
#: library's clean room ends with an error in both modes.
MEMORY = ("FS-308", "FS-309", "FS-310", "FS-504", "FS-508", "FS-178", "FS-1165")

# ---------------------------------------------------------------- the files

AXIAL = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
_C, _S = np.cos(np.pi / 6), np.sin(np.pi / 6)
OBLIQUE = ((_C, _S, 0), (-_S, _C, 0), (0, 0, 1))
_D = np.sqrt(0.5)
DIAGONAL = ((_D, _D, 0), (_D, -_D, 0), (0, 0, -1))
TURN = np.array(
    [[0.98, 0.17, -0.1, 4.5], [-0.18, 0.97, 0.12, -7.25], [0.11, -0.1, 0.99, 12], [0, 0, 0, 1]]
)


def volumes(rng: np.random.Generator) -> dict[str, bytes]:
    def small(shape, **more) -> bytes:
        return mgh.mgh(rng.integers(0, 200, shape), kind=mgh.UCHAR, **more)

    ax = small((4, 5, 6), axes=AXIAL, voxel=(1, 1.5, 2), centre=(3, -4, 5.5))
    return {
        "ax.mgz": ax, "cor.mgz": small((6, 4, 5), centre=(1, 2, 3)), "ob.mgz": small((4, 6, 8), axes=OBLIQUE, voxel=(0.7, 0.8, 1.1)),
        "diag.mgz": small((4, 5, 6), axes=DIAGONAL), "noras.mgz": small((4, 5, 6), good=0),
        "flatx.mgz": small((1, 5, 6), axes=AXIAL), "flatx2.mgz": small((1, 6, 4), axes=AXIAL, voxel=(3, 1, 1)),
        "flaty.mgz": small((5, 1, 6), axes=AXIAL), "flatz.mgz": small((5, 6, 1), axes=AXIAL, voxel=(1, 1, 5)),
        "zero.mgz": small((4, 5, 6), voxel=(0, 1, 1)), "big.mgz": small((30, 20, 24), axes=AXIAL, voxel=(12, 9, 10)),
        "fine.mgz": small((8, 12, 16), voxel=(0.5, 0.6, 0.75)), "cut.mgz": ax[:100], "noext": ax, "a.b/c": ax, "trail.": ax,
        "U.MGZ": ax, "text.mgz": b"hello\n",
        **{f"names-{n}.mgz": small((3, 4, 5), tags=[mgh.tag(31, f"{n}.xfm\0".encode())]) for n in ("damaged", "wrong", "plain", "missing")},
    }  # fmt: skip


def rows(m: np.ndarray, fmt: str = "%.8f", end: str = "\n") -> str:
    return end.join(" ".join(fmt % v for v in r) for r in m) + "\n"


def lta(m: np.ndarray, kind: int, *, valid: tuple[int, int] = (1, 1), count: int = 1) -> str:
    def side(name: str, ok: int, size, voxel, axes, centre) -> str:
        text = f"{name} volume info\nvalid = {ok}  # volume info {'valid' if ok else 'invalid'}\nfilename = {name}.mgz\n"
        text += f"volume = {size[0]} {size[1]} {size[2]}\nvoxelsize = {voxel[0]:.9f} {voxel[1]:.9f} {voxel[2]:.9f}\n"
        for axis, v in zip("xyz", axes, strict=True):
            text += f"{axis}ras   = {v[0]:.9f} {v[1]:.9f} {v[2]:.9f}\n"
        return text + "cras   = {:.9f} {:.9f} {:.9f}\n".format(*centre)

    head = f"type      = {kind} # some type\nnxforms   = {count}\n"
    body = "".join(
        f"mean      = 1.0000 2.5000 {k}\nsigma     = 12.0000\n1 4 4\n{rows(m, '%.15e')}"
        for k in range(count)
    )
    sides = side("src", valid[0], (5, 6, 7), (1, 1.25, 1.5), AXIAL, (1, 2, 3))
    sides += side("dst", valid[1], (8, 8, 9), (1, 1, 1), mgh.CORONAL, (-1, 0, 4))
    return head + body + sides * count + "subject bert\nfscale 0.250000\n"


def transforms() -> dict[str, str]:
    shift = np.eye(4)
    shift[:3, 3] = (3, -2.5, 7)
    singular = TURN.copy()
    singular[1] = singular[0]
    xfm = "MNI Transform File\n%s\n\nTransform_Type = Linear;\n%sLinear_Transform =\n%s;\n"
    three = rows(TURN[:3])[:-1]
    itk = "#Insight Transform File V1.0\n#Transform 0\nTransform: {}\nParameters: {}\n"
    turn = " ".join(f"{v:.12g}" for v in [*TURN[:3, :3].ravel(), *TURN[:3, 3]])
    kind = "AffineTransform_double_3_3"
    out = {
        "ras.lta": lta(TURN, 1), "vox.lta": lta(TURN, 0), "tk.lta": lta(TURN, 14), "phys.lta": lta(TURN, 2), "fsl.lta": lta(TURN, 15),
        "cor.lta": lta(TURN, 21), "odd.lta": lta(TURN, 7), "nosrc.lta": lta(TURN, 1, valid=(0, 1)), "nodst.lta": lta(TURN, 1, valid=(1, 0)),
        "two.lta": lta(TURN, 1, count=2), "none.lta": lta(TURN, 1, count=0), "sing.lta": lta(singular, 1), "cut.lta": lta(TURN, 1)[:200],
        "damaged.lta": "hello\nworld\n", "line.lta": "type = 1\n", "empty.lta": "", "voxno.lta": lta(TURN, 0, valid=(0, 0)),
        "shift.mat": rows(shift), "turn.fslmat": rows(TURN), "short.mat": rows(TURN[:2]), "sing.mat": rows(singular), "empty.mat": "",
        "plain.xfm": xfm % ("% a comment", "", three), "inv.xfm": xfm % ("%x", "Invert_Flag = True;\n", three),
        "named.xfm": xfm % ("%Generated by x src ax.mgz dst average_305.mnc", "", three), "damaged.xfm": "MNI Transform File\n\n",
        "wrong.xfm": "hello\n", "other": xfm % ("%x", "", three), "x.y": xfm % ("%x", "", three), "sing.xfm": xfm % ("%x", "", rows(singular[:3])[:-1]),
        "good.dat": f"bert\n1.25\n2.5\n0.15\n{rows(TURN)}round\n", "short.dat": "bert\n1.25\n", "tk.dat": f"b\n1\n1\n1\n{rows(TURN)}tkregister\n",
        "bad.dat": f"b\n1\n1\n1\n{rows(TURN)}foo\n", "reg.txt": f"bert\n1.25\n2.5\n0.15\n{rows(TURN)}",
        "nr.txt": rows(TURN)[:-1], "nrn.txt": rows(TURN), "nr3.txt": rows(TURN[:3])[:-1], "nr3n.txt": rows(TURN[:3]), "nr2.txt": "0.9 0.2 3\n-0.2 0.95 4",
        "nr2n.txt": "0.9 0.2 3\n-0.2 0.95 4\n", "nr2s.txt": "0.9 0.2 3\n-0.2", "nrs.txt": rows(singular), "nrw.txt": "1 0 0 4\n0 x 0 5\n0 0 1 6\n0 0 0 1\n",
        "nre.txt": "", "nrb.txt": "  \n", "nrh.txt": "1 0 0 1e50\n0 1 0 0\n0 0 1 0\n0 0 0 1", "nrc.txt": "1,0,0,4\n",
        "itk.txt": itk.format(kind, turn) + "FixedParameters: 10.5 -20.25 3.125\n", "itk-end.txt": itk.format(kind, turn) + "FixedParameters: 10.5 -20.25 3.125",
        "itk0.txt": itk.format(kind, turn) + "FixedParameters: 0 0 0\n", "itk-id.txt": itk.format(kind, "1 0 0 0 1 0 0 0 1 0 0 0") + "FixedParameters: 0 0 0\n",
        "itk-mo.txt": itk.format("MatrixOffsetTransformBase_double_3_3", turn) + "FixedParameters: 1 2 3\n", "itk-nofix.txt": itk.format(kind, turn),
        "itk-nofix-end.txt": itk.format(kind, turn)[:-1], "itk2.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3 4") + "FixedParameters: 0 0\n",
        "itk2c.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3 4") + "FixedParameters: 1 0.5\n",
        "itk2-end.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3 4") + "FixedParameters: 0 0",
        "itk2-nofix.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3 4"),
        "itk2-short.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3")[:-1],
        "itk-32.txt": itk.format("AffineTransform_double_2_2", "0.9 0.2 -0.2 0.95 3 4") + itk.format(kind, turn)[45:] + "FixedParameters: 0 0 0",
        "itk-type.txt": itk.format("BSplineTransform_double_3_3", "1 2"), "itk-word.txt": itk.format(kind, turn) + "Foo: 1\n",
        "itk-tlast.txt": "Transform: " + kind + "\n", "itk-tend.txt": "Transform: " + kind, "itk-tbare.txt": "Transform:\n", "itk-comment.txt": itk.format(kind, turn) + "# the end\n",
        "itk-mid.txt": itk.format(kind, turn) + "# more\nFixedParameters: 0 0 0", "itk-six.txt": itk.format(kind, "1 2 3 4 5 6"), "itk-six-end.txt": itk.format(kind, "1 2 3 4 5 6")[:-1],
        "itk-nan.txt": itk.format(kind, turn.replace("0.97", "abc")) + "FixedParameters: 0 0 0\n", "itk-empty.txt": "", "itk-only.txt": "# a comment\n",
        "itk-fix.txt": "FixedParameters: 1 2 3", "itk-two.txt": itk.format(kind, turn) + "FixedParameters: 1 2 3\nFixedParameters: 4 5 6\n  ",
        "itk-blank.txt": "\n \n" + itk.format(kind, turn)[45:] + "\n\nFixedParameters: 1 2 3 \n",
        "vox.txt": rows(np.array([[1, 0.25, 0, 2], [0, 1.5, 0, 1], [0, 0, 2, -1], [0, 0, 0, 1]])), "vox0.txt": "0 " * 16, "voxs.txt": "1 0 0 1\n0 2 0 2\n0 0 1 3\n",
        "vox3.txt": "1 0 0 1\n0 2 0 2\n0 0 1 3", "voxw.txt": "1 0 0 1\n0 2 a 2\n0 0 1 3\n0 0 0 1",
    }  # fmt: skip
    return out


def fill(where: Path) -> None:
    (where / "a.b").mkdir()
    for name, b in volumes(np.random.default_rng(7)).items():
        mgh.write(where / name, b)
    for name, text in transforms().items():
        (where / name).write_text(text, newline="")
    for d in ("dir", "dir.lta", "sub"):
        (where / d).mkdir()
    (where / "sub" / "identity.nofile").write_text("not read\n")


# ---------------------------------------------------------------- the lines

VOLS = "--src ax.mgz --trg cor.mgz"
OUTPUTS = ["--outlta", "--outfsl", "--outmni", "--outreg", "--outniftyreg", "--outitk", "--outvox"]
ALL = " ".join(f"{o} out{k}" for k, o in enumerate(OUTPUTS))
NEED = ["--inlta", "--infsl", "--inmni", "--inxfm", "--inreg", "--inniftyreg", "--inras", "--inniftyreg2d", "--initk", "--inlps",
        "--invox", "--subject", *OUTPUTS, "--outras", "--outlps", "--src", "--trg", "--srcconform-size", "--srcupsample",
        "--srcdownsample", "--trgconform-size", "--trgupsample", "--trgdownsample"]  # fmt: skip
GEOMETRY = ["conform", "conform-dc", "conform-min", "conform-size 0.5", "conform-size 1.7", "conform-size 0", "conform-size -1", "conform-size nan",
            *(f"{w}sample {n}" for w in ("up", "down") for n in (0, -1, -2, 1, 2, 3, 5))]  # fmt: skip


def geometry_lines() -> list[str]:
    out = []
    for src, trg in (("ax", "cor"), ("ob", "big"), ("fine", "diag"), ("noras", "ax")):
        base = f"--inlta ras.lta --src {src}.mgz --trg {trg}.mgz --outlta out.lta --outvox v"
        for side in ("src", "trg"):
            for g in GEOMETRY:
                # (FreeSurfer ignores what follows a conform size: it is the last option)
                out.append(f"{base} --{side}{g}")
            out += [f"{base} --{side}conform-min --{side}conform-dc", f"{base} --{side}conform --{side}conform-dc --{side}conform-min",
                    f"{base} --{side}conform-dc --{side}conform-size 0.8", f"{base} --{side}conform-min --{side}upsample 2",
                    f"{base} --{side}upsample 2 --{side}downsample 2", f"{base} --{side}downsample 2 --{side}upsample 3",
                    f"{base} --{side}upsample 0 --{side}downsample 2", f"{base} --{side}upsample 600000000"]  # fmt: skip
        out += [
            f"{base} --srcconform-dc --trgconform-dc --invert",
            f"{base} --srcupsample 2 --trgdownsample 2",
        ]
    return out


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, words", [
        "", "--help", "-HELP", "--Help x", "--inlta ras.lta --help", "--version", "--version --version", "--version --foo", "--VERSION", "--foo-bar",
        "-", "--", "---x", "-foo", "''", "x", "--inlta ras.lta x --outlta o.lta", "x --inlta ras.lta", "--inlta ras.lta '' --outlta o",
        "--INLTA ras.lta --OutLTA o.lta", "-inlta ras.lta -outlta o.lta", "--inlta ras.lta --outlta", "--inlta --outlta o.lta",
        "--outlta o.lta", "--regheader", "--regheader --outlta o.lta", "--infsl a --inlta ras.lta --outlta o.lta", "--all-info --foo"]),
    "values": ("every option that takes a value, given last", NEED),
    "lta": ("FreeSurfer's own transforms, of every type", [
        *(f"--inlta {n}.lta --outlta o.lta" for n in ("ras", "vox", "tk", "phys", "fsl", "cor", "odd", "nosrc", "nodst", "two", "sing", "cut", "damaged",
          "line", "empty", "voxno", "missing")),
        *(f"--inlta {n} {VOLS} {ALL}" for n in ("ras.lta", "vox.lta", "tk.lta", "nosrc.lta", "plain.xfm", "good.dat", "turn.fslmat", "identity.nofile")),
        f"--inlta none.lta {VOLS}", "--inlta identity.nofile --outlta o.lta", "--inlta sub/identity.nofile --outlta o.lta", "--inlta named.xfm --outlta o.lta", "--inlta dir.lta", "--inlta dir",
        f"--inlta ras.lta {VOLS} --outlta o --ltavox2vox", f"--inlta ras.lta {VOLS} --outlta o --ltatkreg", f"--inlta ras.lta {VOLS} --ltatkreg {ALL}",
        f"--inlta ras.lta {VOLS} --ltavox2vox --outmni o.xfm --outlta o.lta", f"--inlta ras.lta {VOLS} --ltatkreg --outmni o.xfm --outlta o.lta",
        "--inlta nosrc.lta --outlta o.lta --ltavox2vox", "--inlta nodst.lta --src ax.mgz --outlta o.lta --ltatkreg",
        "--inlta ras.lta --src ax.mgz --outlta o.lta", "--inlta ras.lta --trg ax.mgz --outlta o.lta", "--inlta two.lta --src ax.mgz --outlta o.lta --invert",
        "--inlta plain.xfm --outlta o.lta --ltavox2vox", "USE_AVERAGE305=1 --inlta plain.xfm --outlta o.lta", "USE_AVERAGE305=1 --inlta named.xfm --outlta o.lta"]),
    "fsl": ("FSL's and tkregister's matrices", [
        *(f"FSLOUTPUTTYPE={t} --infsl {n} --src {s}.mgz --trg {d}.mgz --outlta o.lta --outfsl o.mat"
          for t in ("NIFTI_GZ", "NIFTI", "ANALYZE") for n in ("shift.mat", "turn.fslmat") for s, d in (("ax", "cor"), ("ob", "ax"))),
        f"--infsl shift.mat {VOLS} --outlta o.lta", f"--infsl shift.mat {VOLS}", f"--inlta ras.lta {VOLS} --outfsl o", "FSLOUTPUTTYPE=NIFTI --infsl shift.mat",
        "FSLOUTPUTTYPE=NIFTI --infsl shift.mat --src ax.mgz", f"FSLOUTPUTTYPE=NIFTI --infsl short.mat {VOLS}", f"FSLOUTPUTTYPE=NIFTI --infsl missing {VOLS}",
        f"FSLOUTPUTTYPE=NIFTI --infsl empty.mat {VOLS}", f"FSLOUTPUTTYPE=NIFTI --infsl sing.mat {VOLS} --outlta o.lta", f"FSLOUTPUTTYPE=NIFTI --infsl dir {VOLS}",
        f"FSLOUTPUTTYPE=FOO --infsl shift.mat {VOLS} --outlta o", f"FSLOUTPUTTYPE=NIFTI --infsl ras.lta {VOLS} --outlta o",
        *(f"--inreg {n} {VOLS} --outlta o.lta --outreg o.dat" for n in ("good.dat", "tk.dat", "reg.txt", "short.dat", "bad.dat", "missing.dat", "dir", "plain.xfm")),
        *(f"--inreg {n}.lta {VOLS} --outreg o.dat --outlta o.lta" for n in ("two", "ras", "vox", "tk", "fsl", "sing", "missing")), "--inreg good.dat", "--inreg good.dat --src ax.mgz", "--inreg missing.dat --src missing.mgz", "--inreg missing.dat"]),
    "minc": ("MINC's transforms", [
        *(f"--inmni {n} {VOLS} --outmni o.xfm --outlta o.lta" for n in ("plain.xfm", "inv.xfm", "named.xfm", "damaged.xfm", "wrong.xfm", "other", "x.y",
          "missing.xfm", "missing", "dir", "sing.xfm", "good.dat")),
        "--inxfm plain.xfm --src missing.mgz", "--inxfm plain.xfm --src ax.mgz --trg missing.mgz", "--inxfm plain.xfm", f"--inxfm sing.xfm {VOLS} --invert",
        f"USE_AVERAGE305=1 --inxfm plain.xfm {VOLS} --outlta o.lta"]),
    "niftyreg": ("NiftyReg's matrices", [
        *(f"--inniftyreg {n}.txt {VOLS} --outniftyreg o.txt --outlta o.lta" for n in ("nr", "nrn", "nr3", "nr3n", "nrs", "nrw", "nre", "nrb", "nrh", "nrc", "missing")),
        *(f"--inniftyreg2d {n}.txt {VOLS} --outniftyreg o.txt" for n in ("nr", "nr2", "nr2n", "nr2s", "nre", "missing")),
        f"--inniftyreg2d nr2.txt --inniftyreg nr.txt {VOLS} --outras o.txt", f"--inras nr.txt {VOLS}", f"--inniftyreg dir {VOLS}", "--inras nr.txt --src ax.mgz",
        "--inras nr.txt --trg ax.mgz", f"--inniftyreg nrs.txt {VOLS}", *(f"--inniftyreg nrs.txt {VOLS} {o} o" for o in OUTPUTS), f"--inras nrs.txt {VOLS} --sqrt",
        f"--inras nrs.txt {VOLS} --invert", f"FSLOUTPUTTYPE=NIFTI --inras nrs.txt {VOLS} --outfsl o", f"--inras nrs.txt {VOLS} --ltavox2vox --outlta o"]),
    "itk": ("ITK's text", [
        *(f"--initk {n}.txt {VOLS} --outitk o.txt --outlta o.lta" for n in ("itk", "itk-end", "itk0", "itk-id", "itk-mo", "itk-nofix", "itk-nofix-end", "itk2", "itk-32",
          "itk-type", "itk-word", "itk-tlast", "itk-tend", "itk-tbare", "itk-comment", "itk-mid", "itk-six", "itk-six-end", "itk-nan", "itk-empty", "itk-only", "itk-fix",
          "itk-two", "itk-blank", "missing")),
        *(f"--initk {n}.txt --src {a}.mgz --trg {b}.mgz --outlta o.lta --outitk o.txt" for n in ("itk2", "itk2-end", "itk2c", "itk2-nofix", "itk2-short", "itk", "itk-32")
          for a, b in (("flatx", "flatx2"), ("flaty", "flaty"), ("flatz", "flatz"), ("flatx", "flatz"))),
        "--initk itk2.txt --src flatx.mgz --trg ax.mgz", "--inlps itk.txt --src missing.mgz", "--inlps itk.txt --src ax.mgz --trg missing.mgz", f"--inlps dir {VOLS} --outlps o",
        "--initk itk.txt"]),
    "voxels": ("a matrix between voxels", [
        *(f"--invox {n}.txt {VOLS} --outvox o.txt --outlta o.lta" for n in ("vox", "vox0", "voxs", "vox3", "voxw", "nre", "missing")),
        "--invox vox.txt --src ob.mgz --trg fine.mgz --outvox o.txt --outitk o2.txt", "--invox vox.txt --src zero.mgz --trg cor.mgz --outvox o.txt",
        "--invox vox.txt", f"--invox dir {VOLS}", "--inlta ras.lta --src zero.mgz --outvox o.txt"]),
    "volumes": ("the volumes' names and what is in them", [
        *(f"--inlta ras.lta --src {n} --outlta o.lta" for n in ("ob.mgz", "noras.mgz", "zero.mgz", "cut.mgz", "text.mgz", "noext", "a.b/c", "trail.", "U.MGZ", "missing.mgz",
          "dir", "nr.txt", "./ax.mgz", "sub/../ax.mgz", *(f"names-{n}.mgz" for n in ("damaged", "wrong", "plain", "missing")))),
        "--inlta ras.lta --src names-missing.mgz --outlta no/such", "--inlta nosrc.lta --trg names-missing.mgz --outlta o.lta --ltavox2vox",
        *(f"--inxfm plain.xfm --src {n} --trg {n} --outlta o.lta --ltavox2vox" for n in ("ob.mgz", "noras.mgz", "zero.mgz", "cut.mgz", "diag.mgz"))]),
    "outputs": ("every output from three kinds of input, and those that cannot be written", [
        *(f"FSLOUTPUTTYPE=NIFTI_GZ {i} {VOLS} {o} o{e}" for i in ("--initk itk.txt", "--inlta ras.lta", "--inmni plain.xfm") for o in OUTPUTS for e in ("", ".lta", ".xfm", ".dat")),
        *(f"--inlta ras.lta {VOLS} {o} {w}" for o in OUTPUTS for w in ("no/such", "dir")), f"FSLOUTPUTTYPE=NIFTI --inlta ras.lta {VOLS} --outfsl no/such",
        f"FSLOUTPUTTYPE=NIFTI --inlta ras.lta {VOLS} {ALL}", f"FSLOUTPUTTYPE=NIFTI --inlta ras.lta {VOLS} {ALL} --invert --subject x",
        f"--inlta ras.lta {VOLS} --sqrt --outlta o --outmni o.xfm --outreg o.dat --outitk o.txt", f"--inlta ras.lta {VOLS} --sqrt --outvox o --outniftyreg o2",
        "--regheader --sqrt --outmni o.xfm", f"--inlta sing.lta {VOLS} --sqrt --outmni o.xfm", *(f"FSLOUTPUTTYPE=NIFTI --inlta sing.lta {VOLS} {o} o" for o in OUTPUTS),
        f"--inlta sing.lta {VOLS} --invert --outlta o", f"--inlta ras.lta {VOLS} --invert --outlta o.lta --outitk o.txt", "--inlta ras.lta --invert --outlta o.lta",
        "--inlta nosrc.lta --invert --outlta o.lta", f"--inlta ras.lta {VOLS} --subject {'s' * 1030} --outlta o.lta", f"--inlta ras.lta {VOLS} --subject '' --outlta o.lta",
        f"--inlta ras.lta {VOLS} --subject 'a b' --outlta o.lta --outreg o.dat", f"--inlta ras.lta {VOLS} --outlta ras.lta"]),
    "geometry": ("the volumes conformed and sampled anew", geometry_lines()),
}  # fmt: skip

# ---------------------------------------------------------------- seeded lines

#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (150, 1), "standard": (3000, 2)}


#: Files left to the chosen lines. FreeSurfer never ends on ``itk-nan.txt``. ``none.lta`` and
#: ``damaged.lta`` hold no transform: with ``--trg`` and without ``--src`` FreeSurfer takes a matrix's
#: size from memory it does not own and asks for 7.9 GiB (measured 2026-12-22), so its answer depends
#: on the machine's memory, not on the file. The chosen lines give both volumes or none.
NOT_DRAWN = ("itk-nan.txt", "none.lta", "damaged.lta")


def draw(rng: np.random.Generator) -> str:
    """A line: an input, its volumes, options of the geometry, switches, one to three outputs."""
    names = [n for n in transforms() if n not in NOT_DRAWN]
    usual = {"--inlta": [n for n in names if n.endswith((".lta", ".xfm"))], "--infsl": ["shift.mat", "turn.fslmat"], "--inmni": ["plain.xfm", "inv.xfm", "other"],
             "--inreg": ["good.dat", "tk.dat", "reg.txt"], "--inniftyreg": [n for n in names if n.startswith("nr")], "--inniftyreg2d": ["nr2.txt", "nr.txt"],
             "--initk": [n for n in names if n.startswith("itk")], "--invox": [n for n in names if n.startswith("vox") and n.endswith("txt")]}  # fmt: skip
    option = str(rng.choice(list(usual)))
    file = str(rng.choice(usual[option] if rng.random() < 0.95 else names))
    words = [[option, file]]
    vols = ["ax", "cor", "ob", "diag", "fine", "big", "noras", "flatx", "flatz", "zero"]
    for side in ("src", "trg"):
        if rng.random() < 0.93:
            words.append(
                [
                    f"--{side}",
                    f"{rng.choice(vols, p=[0.2, 0.2, 0.2, 0.1, 0.1, 0.08, 0.05, 0.03, 0.03, 0.01])}.mgz",
                ]
            )
        if rng.random() < 0.3:
            words.append(f"--{side}{rng.choice(GEOMETRY)}".split())
    for flag, p in (
        ("--invert", 0.3),
        ("--sqrt", 0.1),
        ("--ltavox2vox", 0.2),
        ("--ltatkreg", 0.15),
    ):
        if rng.random() < p:
            words.append([flag])
    if rng.random() < 0.2:
        words.append(["--subject", str(rng.choice(["bert", "a b", "x"]))])
    for o in rng.choice(OUTPUTS, rng.integers(1, 4), replace=False):
        words.append(
            [
                str(o),
                f"o-{str(o)[5:]}"
                + str(
                    rng.choice(["", ".lta", ".xfm", ".dat", ".txt"], p=[0.6, 0.1, 0.1, 0.1, 0.1])
                ),
            ]
        )
    order = rng.permutation(len(words))
    words = [list(words[k]) for k in order]
    for w in words:
        if rng.random() < 0.1:
            w[0] = w[0].upper() if rng.random() < 0.5 else w[0][1:]
    line = " ".join(shlex.quote(x) for w in words for x in w)
    kind = rng.choice(["NIFTI_GZ", "NIFTI", "ANALYZE", ""], p=[0.7, 0.1, 0.1, 0.1])
    return f"FSLOUTPUTTYPE={kind} {line}" if kind else line


# ---------------------------------------------------------------- recon-all's and fMRIPrep's calls


def fmriprep_calls(head: Path) -> list[str]:
    """fMRIPrep's calls on a head's files, every other output, and the ITK and FSL files back."""
    mri = head / "mri"
    raw, orig = mri / "rawavg.mgz", mri / "orig.mgz"
    own = next(
        p
        for p in (mri / "rawavg2orig.lta", mri / "transforms" / "talairach.xfm.lta")
        if p.is_file()
    )
    vols = f"--src {raw} --trg {orig}"
    lines = [f"--inlta {own} --outfsl a.mat", f"--inlta identity.nofile {vols} --outlta b.lta", f"--inlta {own} --outlta c.lta", f"--inlta {own} --outreg d.dat",
             f"--inlta {own} --outitk e.txt --outvox f.txt --outmni g.xfm --outniftyreg h.txt", f"--inxfm {mri}/transforms/talairach.xfm {vols} --outitk e.txt --outfsl a.mat",
             f"--inlta {own} --invert --outlta i.lta --ltavox2vox", f"--inlta identity.nofile {vols} --outlta b.lta --srcconform-dc --trgconform-min"]  # fmt: skip
    return [f"FSLOUTPUTTYPE=NIFTI_GZ {line}" for line in lines]


def run_recorded(head: Path, checks: CheckList) -> None:
    calls = logged_calls(head, PROGRAM)
    with folder(lambda where: None) as at:
        n = 0
        for words in calls:
            # each file named at its place in the recording, the outputs in the case's folder
            if not all(
                Path(w).is_file() for o, w in itertools.pairwise(words) if o in ("--src", "--trg")
            ):
                continue
            words = [
                f"out-{Path(w).name}" if o.startswith("--out") else w
                for o, w in zip(["", *words], words, strict=False)
            ]
            given = [w for o, w in itertools.pairwise(words) if o in ("--inlta", "--inxfm")]
            if not all(Path(g).is_file() or g == "identity.nofile" for g in given):
                continue
            line = shlex.join(words)
            problem, how = compare(PROGRAM, line, at)
            n += 1
            checks(
                f"recon-all's call {n}",
                not problem and how == "the same",
                detail=f"{line}: {problem or how}"[:900],
            )
        for line in fmriprep_calls(head):
            problem, how = compare(PROGRAM, line, at)
            checks(
                line.split("--")[-1],
                not problem and how == "the same",
                detail=f"{line}: {problem or how}"[:900],
            )


# ---------------------------------------------------------------- the suite


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "recorded":
        run_recorded(Path(what), checks)
        return
    if kind == "lines":
        lines = LINES[what][1]
    else:
        count, seed = what
        rng = np.random.default_rng(seed)
        lines = [draw(rng) for _ in range(count)]
    how: Counter[str] = Counter()
    with folder(fill) as at:
        wrong = compare_lines(PROGRAM, lines, at, how, memory=MEMORY)
    checks(
        f"{len(lines)} lines",
        not wrong,
        metric="count",
        value=len(wrong),
        threshold=0,
        detail="; ".join(wrong[:5])[:2000],
    )
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(
        "how they compare",
        True,
        metric="lines",
        value=how["the same"],
        threshold="reported",
        detail=counts,
    )


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in LINES.items()]
    for t, (count, seed) in RANDOM.items():
        if in_tier(t, tier):
            out.append(
                Case(f"random-{t}", "random", f"{count} seeded lines", ("random", (count, seed)))
            )
    heads = recorded()
    if tier == "smoke":
        heads = [h for h in heads if "classic" in str(h) and "1thread" not in str(h)][:3]
    for head in heads:
        out.append(
            Case(
                f"calls-{head.parent.parent.name}",
                "recorded",
                "recon-all's and fMRIPrep's calls on a recorded head",
                ("recorded", str(head)),
            )
        )
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    lines = sum(len(v) for _, v in LINES.values())
    return [
        f"**Compared:** {lines} chosen lines (every option, format, message and failure), seeded lines, and recon-all's and "
        "fMRIPrep's own calls on the recorded heads: exit status, both streams and every file written.",
        *times(PROGRAM),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer lta_convert: the clean room",
        tool="larmorx freesurfer lta_convert (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's lta_convert, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/lta_convert.md` and runs of FreeSurfer's program. Where FreeSurfer crashes, "
        "`reproduce` gives the crash's exit status and the default an error that names the defect.",
        highlights=highlights,
    )
