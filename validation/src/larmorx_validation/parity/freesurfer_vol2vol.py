# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_vol2vol`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_vol2vol.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes, registrations, transforms, morphs and a subject made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`): chosen lines for every option, its values that are
no numbers and its failures, and seeded volumes with options drawn in twos and threes.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mask as masks
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_calc import odd_values
from larmorx_validation.parity.freesurfer_convert import geometry, lta, turned, volume
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines, compare, folder, times_of_calls
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-vol2vol"
PROGRAM = "mri_vol2vol"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = (
    "FS-52",
    "FS-53",
    "FS-167",
    "FS-482",
    "FS-931",
    "FS-1184",
    "FS-1185",
    "FS-1187",
    "FS-1192",
)
#: Those by which it crashes where larmorx ends with an error in both modes.
CRASHES = ("FS-309",)
#: Where the programs look for the package, the subjects and FSL.
HOME = "FREESURFER_HOME=home SUBJECTS_DIR=. FSLDIR=fsl "


def mask(text: str) -> str:
    """The peak of memory, the seconds, and the seed drawn from the clock hidden."""
    text = re.sub(r"(VmPeak +)\d+", r"\1*", text)
    text = re.sub(r"(MRIvol2volGCAM: t=)[\d.]+", r"\1*", text)
    return re.sub(r"(SynthSeed +)-?\d{4,}|(?<=SynthSeed  )1$", r"\1*", text, flags=re.M)


SHAPE = (7, 6, 5)
#: The target's grid.
TO = ((8, 9, 6), (1.2, 0.8, 1.5), (4, -3, 3))
FROM = (SHAPE, (1, 1.5, 2), (3, -4, 5))
MOVED = np.array([[1.02, 0.05, -0.01, 1.5], [-0.04, 0.97, 0.03, -1.25], [0.02, -0.02, 1.01, 0.75], [0, 0, 0, 1]])  # fmt: skip


def register(m: np.ndarray, subject: str = "sub", method: str = "round", sizes: str = "1.0\n2.0") -> str:  # fmt: skip
    rows = "\n".join(" ".join(f"{v:.6f}" for v in r) for r in m)
    return f"{subject}\n{sizes}\n0.15\n{rows}\n{method}\n"


def mni(m: np.ndarray) -> str:
    rows = "\n".join(" ".join(f"{v:.6f}" for v in r) for r in m[:3])
    return f"MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n{rows};\n"


def fill(where: Path) -> None:
    import nibabel as nib

    rng = np.random.default_rng(38)
    mri = where / "sub" / "mri"
    for d in ("home/average", "fsl/data/standard", "sub/mri/transforms", "bare/mri", "dir"):
        (where / d).mkdir(parents=True)
    real = np.round(rng.normal(size=SHAPE) * 40 + 60, 3)
    labels = rng.choice([0, 0, 2, 3, 17, 41, 42, 53], SHAPE)
    scan = (2300.0, 0.15707963, 2.98, 900.0, 256.0)
    other = (500.0, 0.3, 7.5, 11.0, 200.0)
    table = mgh.colour_table([(0, "none", 0, 0, 0, 0), (2, "two", 9, 9, 9, 0), (41, "forty one", 5, 6, 7, 0)])  # fmt: skip
    oblique = turned(0.8, 0.96, 0.6)
    size, voxel, centre = TO
    here, like = {"voxel": FROM[1], "centre": FROM[2]}, {"voxel": voxel, "centre": centre}
    at_target = rng.choice([0, 2, 3, 41, 42, 77], size)
    box = np.zeros(SHAPE)
    box[2:5, 1:4, 1:3] = rng.integers(1, 90, (3, 3, 2))
    edge = box.copy()
    edge[6, 5, 4] = 7
    files = {
        "a.mgz": mgh.mgh(real, scan=scan, **here), "u.mgz": mgh.mgh(rng.integers(0, 256, SHAPE), kind=mgh.UCHAR, **here), "s.mgz": mgh.mgh(rng.integers(-900, 900, SHAPE), kind=mgh.SHORT, **here),
        "i.mgz": mgh.mgh(rng.integers(-9, 9, SHAPE) * 100001, kind=mgh.INT, **here), "seg.mgz": mgh.mgh(labels, kind=mgh.INT, tags=[table], **here), "neg.mgz": mgh.mgh(real - 90, **here),
        "four.mgz": mgh.mgh(np.round(rng.normal(size=(*SHAPE, 4)) * 30, 3), scan=scan, **here), "odd.mgz": mgh.mgh(odd_values(rng, 210).view(np.float32).reshape(SHAPE), **here),
        "zero.mgz": mgh.mgh(np.zeros(SHAPE), **here), "box.mgz": mgh.mgh(box, kind=mgh.UCHAR, **here), "edge.mgz": mgh.mgh(edge, **here), "slice.mgz": mgh.mgh(rng.normal(size=(8, 9, 1)) * 9, **here),
        "t.mgz": mgh.mgh(np.round(rng.normal(size=size) * 9 + 50, 2), scan=other, **like), "tu.mgz": mgh.mgh(rng.integers(0, 200, size), kind=mgh.UCHAR, scan=other, tags=[table], **like),
        "ob.mgz": mgh.mgh(np.round(rng.normal(size=size) * 9 + 50, 2), axes=oblique, voxel=(1.1, 0.9, 1.3), centre=(1.25, -2.5, 3)), "t2.mgz": mgh.mgh(rng.integers(0, 200, (*size, 2)), kind=mgh.SHORT, **like),
        "nogood.mgz": mgh.mgh(real, good=0), "text.mgz": b"hello\n", "cut.mgh": mgh.mgh(real)[:500], "ctl.mgz": mgh.mgh(rng.random(SHAPE) < 0.2, kind=mgh.UCHAR, **here), "ctlf.mgz": mgh.mgh((rng.random(SHAPE) < 0.2) * 0.9, **here),
        "vsm.mgz": mgh.mgh(np.round(rng.normal(size=SHAPE), 2) * (rng.random(SHAPE) < 0.97), **here), "vsmbig.mgz": mgh.mgh(np.round(rng.normal(size=size), 2) + 0.1, **like), "vsmu.mgz": mgh.mgh(np.ones(SHAPE), kind=mgh.UCHAR, **here), "vsm0.mgz": mgh.mgh(np.zeros(SHAPE), **here),
        "sub/mri/orig.mgz": mgh.mgh(rng.integers(0, 256, size), kind=mgh.UCHAR, **like), "sub/mri/other.mgz": mgh.mgh(rng.integers(0, 256, size), kind=mgh.UCHAR, **like), "sub/mri/regseg.mgz": mgh.mgh(at_target, kind=mgh.INT, **like),
        "home/average/mni305.cor.subfov1.mgz": mgh.mgh(rng.integers(0, 99, (9, 8, 7)), kind=mgh.UCHAR, centre=(1, 2, 3)), "home/average/mni305.cor.subfov2.mgz": mgh.mgh(rng.integers(0, 99, (6, 5, 4)), kind=mgh.UCHAR, voxel=(2, 2, 2), centre=(1, 2, 3)),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    affine = np.array([[-1.5, 0, 0, 10], [0, 0, 1, -9], [0, -1, 0, 8], [0, 0, 0, 1.0]])
    for name in ("n.nii", "n.nii.gz", "fsl/data/standard/MNI152_T1_2mm.nii.gz"):
        nib.Nifti1Image(rng.integers(0, 900, SHAPE).astype(np.int16), affine).to_filename(where / name)  # fmt: skip
    good, to, none = geometry(*FROM), geometry(*TO), geometry(*FROM, valid=0)
    singular = MOVED.copy()
    singular[2] = 0
    turn = np.array([[0.9, 0.1, 0, 0.5], [-0.1, 0.9, 0, 1], [0, 0, 1, -0.5], [0, 0, 0, 1]])
    ras = lta(MOVED, 1, good, to)
    texts = {
        "t.lta": ras, "T.LTA": ras, "v.lta": lta(MOVED, 0, good, to), "back.lta": lta(turn, 1, to, good), "same.lta": lta(np.eye(4), 1, good, good), "tt.lta": lta(turn, 1, to, to), "nosrc.lta": lta(MOVED, 1, none, to), "nodst.lta": lta(MOVED, 1, good, none),
        "sing.lta": lta(singular, 1, good, to), "bad.lta": "hello\n", "named.lta": ras + "subject someone\nfscale 0.15\n", "t.txt": ras, "r.dat": register(MOVED), "tk.dat": register(turn, method="tkregister"), "f.dat": register(turn, method="floor"), "short.dat": "sub\n1\n2\n0.15\n1 0 0 0\n",
        "t.xfm": mni(MOVED), "bad.xfm": "hello\n", "t.fsl": "\n".join("  ".join(f"{v:.8f}" for v in r) for r in MOVED) + "\n", "u.fsl": "\n".join("  ".join(f"{v:.8f}" for v in r) for r in turn) + "\n", "short.fsl": "1 0 0 0\n0 1 0 x\n", "sing.fsl": "0 " * 16,
        "lut.txt": "0 A 0 0 0 0\n1 B 9 8 7 0\n3 C 1 2 3 0\n", "badlut.txt": "hello\n",
        "home/average/mni305.cor.subfov1.reg": register(turn, "fsaverage"), "home/average/mni305.cor.subfov2.reg": register(MOVED, "fsaverage"), "home/average/mni152.register.dat": register(turn, "fsaverage"),
        "sub/mri/transforms/talairach.xfm": mni(turn), "sub/mri/transforms/other.xfm": mni(MOVED), "sub/mri/transforms/reg.mni152.2mm.dat": register(turn),
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    # (the morphs and arrays of mri_mask's suite, with a volume on each of their grids)
    for name, text in masks.transforms().items():
        if "/" not in name and name != "m.m3z":
            (where / f"g-{name}").write_text(text, newline="")
    for name, b in masks.morphs().items():
        (where / name).write_bytes(b)
    (mri / "transforms" / "talairach.m3z").write_bytes(masks.morphs()["on.m3z"])
    (mri / "transforms" / "talairach.m3d.m3z").write_bytes(b"hello")
    for name, (shape, voxel, axes, centre) in (("here", masks.HERE), ("there", masks.THERE)):
        v = np.round(rng.normal(size=(*shape, 2)) * 40 + 90, 2)
        kinds = (("", v[..., 0], mgh.FLOAT), ("u", v[..., 0].clip(0, 255), mgh.UCHAR), ("2", v, mgh.FLOAT), ("n", v[..., 0] - 90, mgh.FLOAT), ("l", rng.integers(0, 4, shape), mgh.INT), ("v", np.round(rng.normal(size=shape), 2), mgh.FLOAT))  # fmt: skip
        for end, data, kind in kinds:
            mgh.write(where / f"{name}{end}.mgz", mgh.mgh(data, kind=kind, voxel=voxel, axes=axes, centre=centre))  # fmt: skip


NUMBERS = ("2", "-1.5", "x", "0", "nan", "9e9", "2x", "''")
REGHEADER = "--mov a.mgz --targ t.mgz --regheader --o x.mgz"
#: The options with their count of values.
VALUES = {"--no-resample-scale": 1, "--soap": 2, "--fill-upsample": 1, "--downsample": 3, "--m3z": 1, "--mov": 1, "--vsm": 1, "--vsm-reg": 1, "--vsm-pedir": 1, "--targ": 1, "--reg": 1, "--lta": 1, "--lta-inv": 1, "--reg-final": 1, "--s": 1, "--fsl": 1, "--fslreg": 1, "--xfm": 1, "--talxfm": 1, "--out": 1, "--o": 1, "--disp": 1, "--talres": 1, "--crop": 1, "--mul": 1, "--slice-crop": 2, "--slice-bias": 1, "--interp": 1, "--precision": 1, "--seed": 1, "--sd": 1, "--ctab": 1, "--rot": 3, "--trans": 3, "--shear": 3, "--vg-thresh": 1, "--gdiagno": 1, "--subject": 1, "--cost": 1, "--spm-warp": 5, "--gcam": 7, "--gcam0": 7, "--map-point": 7, "--map-point-inv-lta": 7}  # fmt: skip
METHODS = ("--nearest", "--trilin", "--cubic", "--interp nearest", "--interp trilinear", "--interp cubic", "--interp sinc", "--interp sinc 3")  # fmt: skip


def lines(*groups: object) -> list[str]:
    """Every line with the variables before it."""
    out: list[str] = []
    for g in groups:
        out += [g] if isinstance(g, str) else list(g)  # type: ignore[call-overload]
    return [line if line.startswith("RAW ") else HOME + line for line in dict.fromkeys(out)]


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, options short of their values, checks", lines(
        "", "--help", "--HELP", "--version", "-version", "--version --version", "--version2", "--all-info", f"--version {REGHEADER}", f"{REGHEADER} --version", f"--mov a.mgz --version {REGHEADER}", "--foo", "-mov a.mgz", "-", "x", "''", f"--debug {REGHEADER}", f"{REGHEADER} --Debug",
        (f"{REGHEADER} {o}" for o in VALUES), (f"{o} {'1 ' * (n - 1)}" for o, n in VALUES.items() if n > 1), (f"{REGHEADER} {o}" for o in ("--neares", "--near", "--NEAREST", "--trilx", "--tri", "--INTERP nearest", "--interpolate nearest", "--ctabx lut.txt", "--CT lut.txt", "--VSM-PEDIR 1", "--MUL 2", "--FILTER", "--Copy-ctab", "--copy-ctab", "--Slice-Crop2 0 1", "--talresx 1", "--sdx .", "--GDIAGNO 0", "--Vg-thresh 1", "--cropx 1", "--Regheader")),
        "--targ t.mgz --regheader --o x.mgz", "--mov a.mgz --regheader --o x.mgz", "--mov a.mgz --targ t.mgz --regheader", "--mov a.mgz --targ t.mgz --o x.mgz", "--mov a.mgz --targ t.mgz --tal --o x.mgz", "--mov a.mgz --targ t.mgz --fstarg --o x.mgz", "--mov a.mgz --tal --fstarg --o x.mgz", "--mov a.mgz --tal --regheader --o x.mgz", "--mov a.mgz --fstarg --o x.mgz --regheader", "--mov a.mgz --targ t.mgz --reg t.lta --xfm t.xfm --o x.mgz", "--mov a.mgz --targ t.mgz --reg t.lta --regheader --o x.mgz", "--mov a.mgz --targ t.mgz --crop 1 --o x.mgz", "--mov a.mgz --targ t.mgz --downsample 1 1 1 --o x.mgz",
        (f"--mov {m} --targ {t} --regheader --o x.mgz" for m, t in (("missing.mgz", "t.mgz"), ("a.mgz", "missing.mgz"), ("text.mgz", "t.mgz"), ("a.mgz", "text.mgz"), ("dir", "t.mgz"), ("cut.mgh", "t.mgz"), ("a.mgz", "cut.mgh"), ("nogood.mgz", "t.mgz"), ("a.mgz", "nogood.mgz"))),
        (f"--mov a.mgz --targ t.mgz --regheader --o {o}" for o in ("new/x.mgz", "new/deep/x.mgz", "dir/x.mgz", "dir", "x", "x.nii.gz", "x.nii", "x.mgh", "x.img", "text.mgz/x.mgz", "new/x")), f"{REGHEADER} --interp foo", f"{REGHEADER} --interp si", f"{REGHEADER} --interp CUBE", f"{REGHEADER} --precision foo", f"{REGHEADER} --precision LONG", f"{REGHEADER} --talres 3", f"{REGHEADER} --talres x",
        )),
    "registrations": ("every way to register", lines(
        (f"--mov a.mgz --targ {t} {r} --o x.mgz {o}".strip() for t in ("t.mgz", "ob.mgz") for r in ("--regheader", "--xfm t.xfm", "--reg r.dat", "--reg tk.dat", "--reg t.lta", "--reg v.lta", "--reg back.lta", "--reg named.lta", "--lta t.lta", "--lta v.lta", "--lta-inv t.lta", "--lta-inv back.lta", "--lta named.lta", "--fsl t.fsl", "--fsl t.fsl u.fsl", "--fslreg u.fsl", "--s sub", "--s sub --reg t.lta", "--reg t.lta --s sub", "--noDefM3zPath", "--lta t.lta --noDefM3zPath") for o in ("", "--inv")),
        (f"--mov a.mgz {r} --o x.mgz" for r in ("--lta t.lta", "--lta v.lta", "--lta-inv back.lta", "--reg t.lta", "--reg r.dat", "--reg f.dat", "--lta T.LTA", "--lta same.lta")), (f"--targ t.mgz --inv {r} --o x.mgz" for r in ("--lta t.lta", "--lta v.lta", "--lta-inv back.lta", "--reg t.lta", "--reg r.dat")), "--targ t.mgz --inv --regheader --o x.mgz",
        (f"--mov a.mgz --targ t.mgz {r} --o x.mgz" for r in ("--lta t.txt", "--lta missing.lta", "--lta bad.lta", "--lta nosrc.lta", "--lta nodst.lta", "--lta sing.lta", "--lta-inv sing.lta", "--lta identity.nofile", "--lta r.dat", "--reg missing.dat", "--reg missing.lta", "--reg bad.lta", "--reg short.dat", "--reg nosrc.lta", "--reg sing.lta", "--reg t.xfm", "--reg t.fsl", "--reg identity.nofile", "--reg dir", "--xfm missing.xfm", "--xfm bad.xfm", "--xfm dir", "--fsl missing.fsl", "--fsl short.fsl", "--fsl t.fsl missing.fsl", "--fsl sing.fsl", "--fsl dir", "--fsl t.fsl short.fsl", "--reg t.lta --xfm t.xfm", "--lta t.lta --regheader", "--lta t.lta --xfm t.xfm", "--fsl t.fsl --regheader", "--lta t.lta --fsl t.fsl")),
        (f"--mov a.mgz --targ t.mgz --regheader --o x.mgz {o}" for o in ("--rot 10 0 0", "--rot 0 10 5", "--rot x 1 1", "--rot 1 1 1 --rot x x 2", "--trans 1 2 3", "--trans 1 x 3", "--shear 0.1 0.2 0.3", "--shear x 0.2 0", "--rot 5 5 5 --trans 1 0 -1 --shear 0.1 0 0", "--rot 5 5 5 --trans 1 0 -1 --inv", "--reg-final f.dat", "--reg-final f.lta", "--reg-final no/f.dat", "--reg-final f.dat --subject me --rot 1 2 3", "--reg-final f.dat --inv", "--vg-thresh 1", "--vg-thresh x", "--trans nan 0 0", "--rot 1e300 0 0")), "--mov a.mgz --targ t.mgz --s sub --reg-final f.dat --o x.mgz", "--mov a.mgz --targ t.mgz --lta named.lta --reg-final f.dat --o x.mgz --save-reg",
        )),
    "volumes": ("every kind of volume, every way of sampling", lines(
        (f"--mov {v} --targ t.mgz --lta t.lta --o x.mgz {m}" for v in ("a.mgz", "u.mgz", "s.mgz", "i.mgz", "seg.mgz", "four.mgz", "odd.mgz", "neg.mgz", "slice.mgz", "n.nii.gz", "zero.mgz") for m in METHODS), (f"--mov {v} --targ {t} --regheader --o x.nii.gz {m}" for v in ("a.mgz", "four.mgz", "seg.mgz") for t in ("ob.mgz", "n.nii", "t2.mgz", "slice.mgz", "tu.mgz", "a.mgz") for m in ("--nearest", "")),
        (f"--mov {v} --targ t.mgz --regheader --o x.mgz --precision {k} {m}" for v in ("a.mgz", "neg.mgz", "i.mgz", "odd.mgz") for k in ("uchar", "short", "int", "float", "UCHAR", "ushrt") for m in ("", "--nearest")), (f"--mov {v} --targ t.mgz --regheader --o x.mgz --keep-precision {m}" for v in ("a.mgz", "u.mgz", "s.mgz", "i.mgz", "seg.mgz", "n.nii") for m in ("", "--nearest", "--cubic")), "--mov missing.mgz --targ t.mgz --regheader --o x.mgz --keep-precision", "--targ t.mgz --inv --lta t.lta --o x.mgz --keep-precision", "--targ t.mgz --lta t.lta --o x.mgz --inv --mov a.mgz --keep-precision",
        (f"--mov {v} --targ {t} --inv --lta t.lta --o x.mgz {m}" for v, t in (("a.mgz", "t.mgz"), ("four.mgz", "t2.mgz"), ("u.mgz", "tu.mgz")) for m in ("--nearest", "", "--cubic", "--interp sinc")), (f"{REGHEADER} {o}" for o in ("--mr", "--nomr", "--mr --nomr", "--interp sinc x", "--interp SINC 2", "--interp sinc -1", "--interp sinc 0", "--interp sinc --mr", "OMP", "--gdiagno 0", "--gdiagno x", "--subject me")), f"OMP_NUM_THREADS=3 {REGHEADER} --nearest", f"OMP_NUM_THREADS=3 {REGHEADER}",
        )),
    "ways": ("the kernel, the displacement, the fills, the shift map, the grid kept", lines(
        (f"--mov {v} --targ t.mgz --regheader --o x.mgz {o}" for v in ("a.mgz", "seg.mgz", "four.mgz") for o in ("--kernel", "--delta", "--fill-average", "--fill-conserve", "--fill-average --fill-upsample 3", "--fill-upsample 0 --fill-average", "--fill-upsample x --fill-conserve", "--fill-conserve --precision uchar", "--new", "--new --nearest", "--new --cubic", "--new --interp sinc", "--vsm vsm.mgz", "--vsm vsm.mgz 1 --nearest", "--vsm vsm.mgz 3", "--vsm vsm.mgz -2", "--vsm vsm.mgz 4", "--vsm vsm.mgz 0", "--vsm vsm.mgz x", "--vsm vsm.mgz --vsm-pedir 1", "--vsm vsm.mgz --vsm-pedir -3 --cubic", "--vsm vsmbig.mgz", "--vsm vsmu.mgz", "--vsm vsm0.mgz", "--vsm missing.mgz", "--vsm vsm.mgz --vsm-reg same.lta", "--vsm vsm.mgz --vsm-reg v.lta", "--vsm-reg missing.lta", "--vsm-reg nosrc.lta --vsm vsm.mgz", "--vsm-reg t.lta")),
        (f"--mov {v} --downsample {d} --o x.mgz" for v in ("a.mgz", "four.mgz", "s.mgz") for d in ("2 2 1", "1 1 1", "2 3 5", "0 1 1", "1 0 1", "1 1 0", "-1 1 1", "9 1 1", "x 1 1", "2 x 1")), "--mov a.mgz --downsample 2 2 2 --o x.mgz --fill-conserve", "--mov a.mgz --downsample 2 2 2 --o x.mgz --fill-upsample 1", "--mov a.mgz --fill-upsample 1 --downsample 2 2 2 --o x.mgz", "--mov a.mgz --downsample 2 2 2 --o x.mgz --reg r.dat", "--mov a.mgz --downsample 2 2 2 --o x.mgz --save-reg", "--mov a.mgz --downsample 2 2 2 --o x.mgz --inv", "--mov a.mgz --downsample 2 2 2 --o x.mgz --no-resample",
        (f"--mov {v} --targ t.mgz {r} --o x.mgz --no-resample {o}".strip() for v in ("a.mgz", "seg.mgz", "four.mgz") for r in ("--regheader", "--lta t.lta") for o in ("", "--inv", "--slice-crop 1 3", "--slice-crop 0 9", "--slice-crop 3 1", "--slice-crop x 2", "--slice-reverse", "--slice-bias 1.5", "--slice-bias 0", "--slice-bias x", "--slice-crop 0 3 --slice-reverse --slice-bias 0.5", "--ctab lut.txt --mul 3 --save-reg")), "--mov a.mgz --lta t.lta --no-resample --o x.mgz", "--mov a.mgz --targ t.mgz --fsl t.fsl --no-resample --o no/no/x.mgz", (f"--mov a.mgz --targ t.mgz --lta t.lta --no-resample-scale {n} --o x.mgz" for n in ("0", "1", "2", "x", "1e-9")),
        )),
    "after": ("what follows the resampling", lines(
        (f"--mov {v} --targ t.mgz --regheader --o x.mgz {o}" for v in ("a.mgz", "seg.mgz", "four.mgz") for o in ("--slice-crop 1 3", "--slice-crop 0 5", "--slice-crop -1 3", "--slice-crop 2 6", "--slice-crop 2 2", "--mul 2", "--mul -0.5", "--mul .5", "--mul +3", "--mul 1e3 --precision uchar", "--mul x", "--mul ''", "--mul 0", "--mul -", "--mul 2x --precision int", "--slice-crop 1 2 --mul 2 --save-reg", "--ctab lut.txt", "--ctab badlut.txt", "--ctab missing.txt", "--ctab lut.txt --nearest --precision int", "--save-reg", "--save-reg --no-save-reg", "--no-save-reg --save-reg --subject me", "--slice-reverse", "--slice-bias 2")),
        "--mov seg.mgz --targ tu.mgz --inv --regheader --nearest --precision int --o x.mgz", "--mov a.mgz --targ tu.mgz --inv --regheader --o x.mgz", "--mov a.mgz --targ t.mgz --lta t.lta --o dir/x.mgz --save-reg", "--mov a.mgz --lta t.lta --o x.nii --save-reg", "--mov a.mgz --targ t.mgz --inv --lta named.lta --o x.nii --save-reg",
        (f"--mov {v} --targ t.mgz --regheader --o x.mgz --synth {o}" for v in ("a.mgz", "four.mgz", "u.mgz") for o in ("--seed 3", "--seed 0", "--seed 99999")), "--mov a.mgz --targ t.mgz --regheader --o x.mgz --seed 7 --nearest", "--mov a.mgz --targ t.mgz --regheader --o x.mgz --seed 7 --no-resample", "--mov u.mgz --targ t.mgz --regheader --o x.mgz --synth",
        (f"--mov a.mgz --targ t.mgz {r} --disp d.mgz {o}".strip() for r in ("--regheader", "--lta t.lta", "--regheader --rot 5 0 0") for o in ("", "--o x.mgz", "--inv", "--no-resample --o x.mgz")), "--mov a.mgz --targ t.mgz --regheader --disp no/no/d.mgz", "--mov four.mgz --targ t.mgz --regheader --disp d.nii",
        (f"--mov {v} --targ t.mgz --regheader --soap {c} {n} --o x.mgz" for v in ("a.mgz", "u.mgz", "four.mgz", "s.mgz", "i.mgz") for c in ("ctl.mgz", "ctlf.mgz") for n in ("0", "1", "5", "x", "-1", "-7")), f"{REGHEADER} --soap missing.mgz 3", f"{REGHEADER} --soap text.mgz 3", f"{REGHEADER} --soap ctl.mgz 2 --tal", f"{REGHEADER} --soap ctl.mgz 2 --inv", f"{REGHEADER} --soap ctl.mgz -2 --inv",
        )),
    "crop": ("the crop and its scale", lines(
        (f"--mov {v} --crop {s} --o x.mgz {o}".strip() for v in ("a.mgz", "box.mgz", "edge.mgz", "zero.mgz", "neg.mgz", "four.mgz", "odd.mgz") for s in ("1", "2", "0.5", "0", "-1", "0.01", "x", "1.7") for o in ("", "--downsample 1 1 1", "--lta same.lta")), "--mov missing.mgz --crop 1 --downsample 1 1 1 --o x.mgz", "--mov box.mgz --cropscale 2 --downsample 1 1 1 --o x.mgz", "--mov box.mgz --crop 2 --lta same.lta --o no/x.mgz", "--mov box.mgz --crop 2 --lta same.lta --o no/no/x.mgz", "--mov box.mgz --crop 2 --lta same.lta --disp x.mgz",
        )),
    "subject": ("the subject's volumes, the atlases", lines(
        (f"--mov a.mgz {s} --o x.mgz {f}" for s in ("--s sub", "--s sub --reg t.lta", "--reg r.dat", "--reg tk.dat", "--s bare", "--s missing", "--subject sub", "--regheader --subject sub", "--subject sub --noDefM3zPath") for f in ("--fstarg", "--fstarg other.mgz", "--fstarg missing.mgz", "--fstarg --inv")), "--mov a.mgz --fstarg --regheader --subject sub --o x.mgz --sd dir", "--mov a.mgz --fstarg --s sub --o x.mgz --sd ./.", "SUBJECTS_DIR= --mov a.mgz --fstarg --s sub --o x.mgz",
        (f"--mov a.mgz --tal {r} --o x.mgz {o}".strip() for r in ("--s sub", "--reg r.dat", "--reg t.lta", "--lta t.lta --subject sub", "--subject sub", "--s bare", "--s missing", "") for o in ("", "--talres 1", "--talxfm other.xfm", "--talxfm missing.xfm", "--inv", "--save-reg")), "--mov a.mgz --talxfm other.xfm --s sub --o x.mgz --nearest", "FREESURFER_HOME=dir --mov a.mgz --tal --s sub --o x.mgz",
        (f"--mov a.mgz --mni152reg {r} --o x.mgz {o}".strip() for r in ("", "--reg r.dat", "--reg t.lta", "--s sub", "--s bare", "--regheader") for o in ("", "--inv", "--save-reg")), "FSLDIR=dir --mov a.mgz --mni152reg --o x.mgz", "--targ t.mgz --mov a.mgz --mni152reg --o x.mgz", "--mov a.mgz --mni152reg --targ t.mgz --o x.mgz",
        )),
    "cost": ("the cost of a boundary", lines(
        (f"--mov {v} --targ t.mgz --regheader --o x.mgz --cost c.dat {o}".strip() for v in ("a.mgz", "four.mgz", "neg.mgz", "zero.mgz") for o in ("--subject sub", "--subject sub --cost-only", "--subject sub --rot 1 2 3 --trans 4 5 6", "--subject sub --precision uchar", "--subject sub --nearest", "--subject bare", "")), "--mov a.mgz --targ t.mgz --regheader --o x.mgz --cost no/c.dat --subject sub", "--mov a.mgz --targ ob.mgz --regheader --o x.mgz --cost c.dat --subject sub", "--mov a.mgz --targ here.mgz --regheader --o x.mgz --cost c.dat --subject sub", "--mov a.mgz --targ t.mgz --regheader --o x.mgz --cost-only", "--mov a.mgz --targ t.mgz --regheader --o x.mgz --cost lut.txt --subject sub",
        )),
}  # fmt: skip
#: The morphs that hold every node.
MORPHS = [t for t in masks.morphs() if not t.startswith("cut")]
GCAM = [(m, s, g, d, v) for m, s, g, d, v in (
    ("there.mgz", "0", "on.m3z", "0", "0"), ("there2.mgz", "0", "on.m3z", "0", "0"), *(("there.mgz", "0", g, "0", "0") for g in MORPHS if g != "on.m3z"), ("thereu.mgz", "0", "on.m3z", "0", "0"), ("there.mgz", "0", "missing.m3z", "0", "0"), ("missing.mgz", "0", "on.m3z", "0", "0"),
    ("a.mgz", "0", "0", "t.lta", "0"), ("a.mgz", "0", "0", "v.lta", "0"), ("t.mgz", "0", "0", "t.lta", "0"), ("ob.mgz", "0", "0", "t.lta", "0"), ("a.mgz", "0", "0", "0", "0"), ("a.mgz", "0", "0", "missing.lta", "0"),
    ("a.mgz", "t.lta", "0", "back.lta", "0"), ("a.mgz", "t.lta", "0", "tt.lta", "0"), ("t.mgz", "t.lta", "0", "back.lta", "0"), ("t.mgz", "t.lta", "0", "same.lta", "0"), ("a.mgz", "same.lta", "0", "t.lta", "0"), ("ob.mgz", "t.lta", "0", "t.lta", "0"), ("a.mgz", "t.lta", "0", "same.lta", "0"), ("a.mgz", "missing.lta", "0", "t.lta", "0"), ("a.mgz", "nosrc.lta", "0", "t.lta", "0"),
    ("a.mgz", "t.lta", "on.m3z", "0", "0"), ("there.mgz", "g-ras.lta", "on.m3z", "0", "0"), ("there.mgz", "g-vox.lta", "on.m3z", "0", "0"), ("there.mgz", "0", "on.m3z", "g-ras.lta", "0"), ("there.mgz", "0", "on.m3z", "t.lta", "0"), ("there.mgz", "0", "on.m3z", "0", "therev.mgz"), ("a.mgz", "0", "0", "t.lta", "vsm.mgz"), ("a.mgz", "0", "0", "t.lta", "vsmbig.mgz"), ("a.mgz", "0", "0", "t.lta", "vsm0.mgz"), ("a.mgz", "0", "0", "t.lta", "missing.mgz"),
)]  # fmt: skip
LINES |= {
    "morphs": ("the subject's morph, its inverse, the mode filter", lines(
        (f"--mov {v} --s sub --o x.mgz --morph {o}".strip() for v in ("there.mgz", "thereu.mgz", "there2.mgz", "therel.mgz", "theren.mgz") for o in ("", "--nearest", "--cubic", "--interp sinc", "--filter", "--nearest --filter", "--precision uchar", "--save-reg", "--mul 2 --slice-crop 0 2")), (f"--mov there.mgz --o x.mgz --targ here.mgz --noDefM3zPath --m3z {m}" for m in (*MORPHS, "missing.m3z", "bad.lta")),
        "--mov there.mgz --s bare --o x.mgz --morph", "--mov there.mgz --s sub --o x.mgz --m3z missing.m3z --fstarg", "--mov there.mgz --s sub --o x.mgz --m3z talairach.m3d.m3z --fstarg", "--mov there.mgz --regheader --subject sub --o x.mgz --morph", "--mov there.mgz --targ here.mgz --lta g-ras.lta --m3z on.m3z --noDefM3zPath --o x.mgz", "--mov there.mgz --s sub --morph --cost c.dat --o x.mgz", "--mov there.mgz --s sub --morph --keep-precision --o x.mgz",
        (f"--mov there.mgz --targ {v} --s sub --o x.mgz --inv-morph {o}".strip() for v in ("here.mgz", "hereu.mgz", "here2.mgz", "herel.mgz", "heren.mgz") for o in ("", "--nearest", "--cubic", "--interp sinc", "--filter", "--nearest --filter", "--save-reg")), (f"--mov there.mgz --targ here.mgz --o x.mgz --noDefM3zPath --inv-morph --m3z {m}" for m in MORPHS if m not in ("bare.m3z", "nosrc.m3z")), "--mov there.mgz --s sub --o x.mgz --inv-morph", "--mov there.mgz --s sub --fstarg --o x.mgz --inv-morph --nearest", "--mov there.mgz --targ here.mgz --regheader --subject sub --inv-morph --rot 3 4 5 --o x.mgz",
        )),
    "gcam": ("a chain of transforms, a morph and a shift map", lines(
        (f"--gcam {m} {s} {g} {d} {v} {i} x.mgz" for m, s, g, d, v in GCAM for i in ("0", "1")), (f"--gcam there.mgz 0 on.m3z 0 0 {i} x.mgz" for i in ("2", "3", "5", "x", "7", "-1")), (f"--gcam there2.mgz 0 on.m3z 0 0 {i} x.mgz" for i in ("5", "0")), (f"--vsm-pedir {p} --gcam a.mgz 0 0 t.lta vsm.mgz 1 x.mgz" for p in range(-4, 7)), "--vg-thresh 9 --gcam ob.mgz 0 0 t.lta 0 1 x.mgz", "--debug --gcam a.mgz 0 0 t.lta 0 1 x.mgz", "--GCAM a.mgz 0 0 t.lta 0 1 x.mgz", "--gcam a.mgz 0 0 t.lta 0 1 no/x.mgz", "--gcam a.mgz 0 0 t.lta 0 1 x.nii.gz",
        (f"{e}--gcam0 {m} {s} {g} {d} {v} 1 x.mgz" for e in ("", "MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT=1 ") for m, s, g, d, v in GCAM), "MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT=1 --gcam a.mgz t.lta 0 t.lta 0 0 x.mgz",
        )),
    "warp": ("SPM's warp", lines(
        (f"--spm-warp {m} {t} {w} {i} x.mgz" for m, t in (("a.mgz", "0"), ("a.mgz", "t.lta"), ("t.mgz", "t.lta"), ("four.mgz", "0"), ("a.mgz", "missing.lta"), ("missing.mgz", "0")) for w in ("four.mgz", "a.mgz", "missing.mgz") for i in ("0", "1", "2", "x")), "--spm-warp a.mgz 0 four.mgz 1 no/x.mgz",
        )),
    "points": ("one point through a transform", lines(
        (f"--{o} 1 2.5 -3 {a} {t} {b} nofile" for o in ("map-point", "map-point-inv-lta") for t in ("t.lta", "v.lta") for a in range(5) for b in range(5)), (f"--map-point 1 2 3 {a} {t} {b} p.txt" for t in ("nosrc.lta", "nodst.lta", "sing.lta", "r.dat", "t.fsl", "t.xfm", "missing.lta", "bad.lta", "g-two.lta", "identity.nofile") for a, b in ((1, 1), (2, 2), (3, 3), (2, 3))), (f"--map-point {v} 1 1 1 t.lta 1 nofile" for v in NUMBERS), "--map-point 1 2 3 x t.lta 1 nofile", "--map-point 1 2 3 1 t.lta x nofile", "--map-point 1 2 3 1 t.lta 1 no/p.txt", "--map-point 1 2 3 1 t.lta 1 dir/p.txt",
        )),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (600, 2)}
#: What a seeded line may ask for.
DRAWN = ("--rot 3 -5 8", "--trans 0.5 -1 2", "--shear 0.1 0 0.05", "--precision uchar", "--precision short", "--precision int", "--keep-precision", "--mr", "--mul 1.7", "--mul -1", "--save-reg", "--slice-crop 0 0", "--disp d.mgz", "--reg-final f.dat", "--fill-average", "--fill-conserve", "--no-resample", "--slice-reverse --no-resample", "--slice-bias 0.7 --no-resample", "--new", "--vsm vsm.mgz 1", "--vsm vsm.mgz -2", "--inv", "--inv", "--ctab lut.txt", "--kernel", "--delta", "--seed 5", "OMP_NUM_THREADS=3")  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """Two volumes, a transform between them, and a line with some options."""
    for name in ("i.mgz", "r.mgz", "vsm.mgz"):
        mgh.write(where / name, volume(rng))
    m = np.eye(4)
    m[:3] += np.round(rng.normal(size=(3, 4)) * (0.05, 0.05, 0.05, 1), 4)
    ends = [geometry(tuple(int(k) for k in rng.integers(2, 9, 3)), tuple(float(k) for k in rng.choice([1, 1.5, 2], 3)), (1, 2, 3)) for _ in range(2)]  # fmt: skip
    (where / "t.lta").write_text(lta(m, int(rng.integers(0, 2)), *ends))
    (where / "t.xfm").write_text(mni(m))
    (where / "r.dat").write_text(register(m))
    (where / "t.fsl").write_text("\n".join(" ".join(f"{v:.8f}" for v in r) for r in m) + "\n")
    options = [str(o) for o in rng.choice(DRAWN, int(rng.choice([0, 1, 1, 2, 2, 3])), replace=False)]  # fmt: skip
    threads = [o for o in options if "=" in o]
    options = list(dict.fromkeys(o for o in options if "=" not in o))
    how = str(rng.choice(["--regheader", "--regheader", "--lta t.lta", "--lta-inv t.lta", "--reg t.lta", "--reg r.dat", "--xfm t.xfm", "--fsl t.fsl"]))  # fmt: skip
    method = str(rng.choice(["--nearest", "", "", "--cubic", "--interp sinc 2"], p=[0.35, 0.25, 0.2, 0.1, 0.1]))  # fmt: skip
    target = "" if "lta t" in how and "--inv" not in options and rng.random() < 0.3 else "--targ r.mgz"  # fmt: skip
    name = str(rng.choice(["x.mgz", "x.mgh", "x.nii", "x.nii.gz"]))
    return " ".join([HOME.strip(), *threads, "--mov i.mgz", target, how, method, "--o", name, *options])  # fmt: skip


LINES_OF = Lines(
    PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY, "crashes": CRASHES}
)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def run_head(head: Path, checks: CheckList) -> None:
    """The calls of fMRIPrep and of recon-all on a recorded head, FreeSurfer's program beside: the
    segmentation on the first image's grid by a transform, volumes between the grids, and the morph."""
    mri = f"{head}/mri"
    to_first = f"--mov {mri}/aseg.mgz --targ {mri}/rawavg.mgz"
    lines = [
        f"{to_first} --regheader --interp nearest --o seg.nii.gz",
        f"--regheader --mov {mri}/nu.mgz --targ {mri}/rawavg.mgz --o x.nii.gz",
        f"--regheader --mov {mri}/rawavg.mgz --targ {mri}/nu.mgz --o x.mgh --keep-precision",
        f"--mov {mri}/norm.mgz --downsample 2 2 2 --o x.mgh",
    ]
    if Path(f"{mri}/rawavg2orig.lta").is_file():
        # (fMRIPrep's: a transform between the two images)
        lines[0] = f"{to_first} --lta-inv {mri}/rawavg2orig.lta --interp nearest --o seg.nii.gz"
    morph = f"{mri}/transforms/talairach.m3z"
    if Path(morph).is_file():
        lines += [
            f"--gcam {mri}/norm.mgz 0 {morph} 0 0 1 x.mgh",
            f"--mov {mri}/aseg.mgz --targ {mri}/orig.mgz --m3z {morph} --noDefM3zPath --nearest --o x.mgh",
            f"--mov {mri}/norm.mgz --targ {mri}/aseg.mgz --m3z {morph} --noDefM3zPath --inv-morph --nearest --o x.mgh",
        ]  # fmt: skip
    for line in lines:
        with folder(lambda where: (where / "home").mkdir()) as at:
            problem, how = compare(PROGRAM, HOME + line, at, **LINES_OF.more)
            checks(line.replace(f"{mri}/", ""), not problem, detail=f"{problem or how}"[:900])


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if h.parent.parent.name.endswith(("-classic", "-v8"))]
    heads = heads[:1] if tier == "smoke" else heads
    what = "fMRIPrep's and recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_vol2vol: the clean room",
        tool="larmorx freesurfer mri_vol2vol (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_vol2vol, run beside larmorx in a folder made for the case",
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
        notes="The clean room was written from `specs/mri_vol2vol.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, registration, way of sampling, morph and chain, with values that are no numbers, missing ones and names of nothing), "
            "seeded volumes with options drawn in twos and threes, and the calls of fMRIPrep and recon-all on the recorded heads: exit status, both streams and every file written.",
            *times_of_calls("vol2vol-time.json"),
        ],
    )
