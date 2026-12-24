# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_coreg`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_coreg.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes of one made-up head, registrations, points and a subject
(:mod:`~larmorx_validation.parity.freesurfer_lines`): chosen lines for every option, its values that are
no numbers and its failures, and seeded pairs of volumes with options drawn in twos and threes. No line
raises FreeSurfer's diagnostic level (``--diag`` with a number above 0): the program then prints the
licence file.
"""

from __future__ import annotations

import re
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_calc import odd_values
from larmorx_validation.parity.freesurfer_convert import geometry, lta, turned
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-coreg"
PROGRAM = "mri_coreg"
#: The defects by which FreeSurfer answers from memory that is not the file's, or never ends.
MEMORY = ("FS-52", "FS-53", "FS-167", "FS-1313", "FS-1314", "FS-1316", "FS-1318", "FS-1319", "FS-1320", "FS-1321", "FS-1322", "FS-1323", "FS-1325", "FS-1326")  # fmt: skip
#: Where the programs look for the package and the subjects.
HOME = "FREESURFER_HOME=home SUBJECTS_DIR=. OMP_NUM_THREADS=1 "


def mask(text: str) -> str:
    """The seconds hidden."""
    text = re.sub(r"(OptTimeSec|OptTimeMin|RunTimeSec) +[\d.]+", r"\1 *", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


#: The moving volume and the reference: their extent, voxels and centre.
FROM = ((20, 20, 14), (2.4, 2.4, 2.4), (1.0, -2.0, 1.5))
TO = ((32, 32, 32), (1.5, 1.5, 1.5), (0.0, 1.0, -1.0))
MOVED = np.array([[0.996, -0.05, 0.07, 1.5], [0.052, 0.998, -0.03, -1.0], [-0.068, 0.034, 0.997, 0.5], [0, 0, 0, 1]])  # fmt: skip


def head(at: np.ndarray, size: float = 1.0) -> np.ndarray:
    """The tissue of a made-up head at points in mm: 0 outside, 1 to 4 inside."""
    x, y, z = at[..., 0] / (17 * size), at[..., 1] / (21 * size), at[..., 2] / (16 * size)
    r = np.sqrt(x * x + y * y + z * z) + 0.06 * np.sin(5 * x + 3 * z) * np.cos(4 * y)
    hole = np.sqrt((3 * x - 0.4) ** 2 + (2.2 * y + 0.3) ** 2 + (3 * z - 0.2) ** 2) < 0.6
    return np.select([hole, r < 0.6, r < 0.8, r < 0.95], [4, 1, 2, 3], 0)


def points(shape: tuple[int, ...], voxel: tuple[float, ...], centre: tuple[float, ...], axes: tuple = mgh.CORONAL) -> np.ndarray:  # fmt: skip
    """The scanner's coordinates of every voxel."""
    grid = np.stack(np.meshgrid(*[np.arange(n) - n / 2 for n in shape], indexing="ij"), -1)
    return (grid * np.array(voxel)) @ np.array(axes) + np.array(centre)


def contrast(rng: np.random.Generator, tissue: np.ndarray, levels: tuple[float, ...], noise: float) -> np.ndarray:  # fmt: skip
    v = np.array(levels)[tissue] + rng.normal(size=tissue.shape) * noise
    return np.clip(np.round(v, 2), 0, None)


T1 = (2.0, 110.0, 75.0, 35.0, 25.0)
BOLD = (15.0, 420.0, 560.0, 700.0, 900.0)


def fill(where: Path) -> None:
    import nibabel as nib

    rng = np.random.default_rng(41)
    mri = where / "sub" / "mri"
    for d in ("home", "sub/mri", "bare/mri", "dir"):
        (where / d).mkdir(parents=True)
    (where / "home" / "FreeSurferColorLUT.txt").write_text("0 Unknown 0 0 0 0\n2 WM 245 245 245 0\n")
    (shape, voxel, centre), (size, small, middle) = FROM, TO
    here, like = {"voxel": voxel, "centre": centre}, {"voxel": small, "centre": middle}
    there = points(shape, voxel, centre)
    moved = there @ MOVED[:3, :3].T + MOVED[:3, 3]
    tissue, inside = head(moved), head(points(size, small, middle))
    bold, t1 = contrast(rng, tissue, BOLD, 12), contrast(rng, inside, T1, 2)
    labels = np.select([inside == 1, inside == 2, inside == 4], [2, 3, 4], 0)
    four = np.stack([bold, bold * 0.9, bold + 30], -1)
    oblique = turned(0.8, 0.96, 0.6)
    tilted = contrast(rng, head(points(size, small, middle, oblique)), T1, 2)
    files = {
        "m.mgz": mgh.mgh(bold, **here), "ms.mgz": mgh.mgh(np.round(bold), kind=mgh.SHORT, **here), "mu.mgz": mgh.mgh(np.clip(np.round(bold / 4), 0, 255), kind=mgh.UCHAR, **here), "mi.mgz": mgh.mgh(np.round(bold) * 1000, kind=mgh.INT, **here),
        "m4.mgz": mgh.mgh(four, **here), "mneg.mgz": mgh.mgh(bold - 300, **here), "mone.mgz": mgh.mgh(np.full(shape, 7.0), **here), "mzero.mgz": mgh.mgh(np.zeros(shape), **here), "mplane.mgz": mgh.mgh(bold[:, :, 6:7], **here),
        "modd.mgz": mgh.mgh(np.where(rng.random(shape) < 0.01, odd_values(rng, 5600).view(np.float32).reshape(shape), bold), **here), "mfar.mgz": mgh.mgh(bold, voxel=voxel, centre=(500, 0, 0)), "mthick.mgz": mgh.mgh(bold[:, :, ::3], voxel=(2.4, 2.4, 7.2), centre=centre),
        "mdither.mgz": mgh.mgh(np.round(rng.random(shape), 3), **here), "mmask.mgz": mgh.mgh(tissue > 0, kind=mgh.UCHAR, **here), "mmaskf.mgz": mgh.mgh((tissue > 0) * 0.7 + (tissue == 1) * 0.7, **here), "mnogood.mgz": mgh.mgh(bold, good=0),
        "r.mgz": mgh.mgh(np.clip(np.round(t1), 0, 255), kind=mgh.UCHAR, **like), "rf.mgz": mgh.mgh(t1, **like), "rs.mgz": mgh.mgh(np.round(t1 * 10), kind=mgh.SHORT, **like), "rob.mgz": mgh.mgh(tilted, voxel=small, centre=middle, axes=oblique),
        "rmask.mgz": mgh.mgh(inside > 0, kind=mgh.UCHAR, **like), "rmaskf.mgz": mgh.mgh(np.round(rng.normal(size=size) + (inside > 0), 2), **like), "rsmall.mgz": mgh.mgh(inside[:9, :9, :9] > 0, kind=mgh.UCHAR, **like), "rnogood.mgz": mgh.mgh(t1, good=0), "rzero.mgz": mgh.mgh(np.zeros(size), **like),
        "sub/mri/brainmask.mgz": mgh.mgh(np.where(inside == 3, 0, np.clip(np.round(t1), 0, 255)), kind=mgh.UCHAR, **like), "sub/mri/aparc+aseg.mgz": mgh.mgh(labels, kind=mgh.INT, **like), "sub/mri/other.mgz": mgh.mgh(t1, **like), "bare/mri/brainmask.mgz": mgh.mgh(t1, **like),
        "text.mgz": b"hello\n", "cut.mgh": mgh.mgh(bold)[:500],
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    affine = np.array([[-2.4, 0, 0, 24], [0, 0, 2.4, -20], [0, -2.4, 0, 22], [0, 0, 0, 1.0]])
    nib.Nifti1Image(np.round(bold).astype(np.int16), affine).to_filename(where / "m.nii.gz")
    good, to, none = geometry(*FROM), geometry(*TO), geometry(*FROM, valid=0)
    turn = np.array([[0.9, 0.1, 0, 0.5], [-0.1, 0.9, 0, 1], [0, 0, 1, -0.5], [0, 0, 0, 1]])
    singular = MOVED.copy()
    singular[2] = 0
    flat = geometry(FROM[0], (2.4, 2.4, 2.4), (1, 2, 3), axes=((0, 1, 0), (0, -1, 0), (0, 0, 1)))
    texts = {
        "t.lta": lta(MOVED, 1, good, to), "v.lta": lta(MOVED, 0, good, to), "turn.lta": lta(turn, 1, good, to), "sing.lta": lta(singular, 1, good, to), "none.lta": lta(MOVED, 1, none, to), "bad.lta": "hello\n", "noleft.lta": lta(MOVED, 1, flat, to),
        "named.lta": lta(MOVED, 1, good, to) + "subject someone\nfscale 0.15\n",
        "r.dat": "sub\n2.4\n2.4\n0.15\n" + "\n".join(" ".join(f"{v:.6f}" for v in r) for r in MOVED) + "\nround\n",
    }  # fmt: skip
    rows = rng.uniform(-15, 15, (6, 3)).round(2)
    after = (rows @ MOVED[:3, :3].T + MOVED[:3, 3] + rng.normal(size=(6, 3)) * 0.2).round(3)
    pair = [f"{k} {' '.join(map(str, a))} {k} {' '.join(map(str, b))}" for k, (a, b) in enumerate(zip(rows, after, strict=True))]  # fmt: skip
    texts |= {
        "p.txt": "\n".join(pair) + "\n", "p3.txt": "\n".join(pair[:3]) + "\n", "p2.txt": "\n".join(pair[:2]) + "\n", "pgap.txt": "\n".join([*pair[:4], "", *pair[4:]]) + "\n", "pshort.txt": "\n".join([*pair[:4], "5 1 2", *pair[4:]]) + "\n", "pbad.txt": "1 2 x\n" + "\n".join(pair) + "\n", "pempty.txt": "",
        **{f"{n}.json": points_text(v) for n, v in (("a", rows), ("b", after), ("few", after[:4]))},
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    _ = mri


def points_text(rows: np.ndarray) -> str:
    """A set of points as FreeSurfer's viewer saves it."""
    all_of = ",\n".join('{"coordinates": {"x": %s, "y": %s, "z": %s}, "legacy_stat": 1}' % tuple(r) for r in rows)  # fmt: skip
    return '{"data_type": "fs_pointset", "points": [\n%s\n], "vox2ras": "scanner_ras"}\n' % all_of


BASE = "--mov m.mgz --ref r.mgz --reg o.lta"
#: Enough for a look at an option: one coarse separation, a short search.
SHORT = f"{BASE} --sep 4 --ftol 0.001 --linmintol 0.1 --nitersmax 1"
QUICK = f"{SHORT} --bf-nsamp 3"
"""The options with their count of values."""


def lines(*groups: object) -> list[str]:
    """Every line with the variables before it."""
    out: list[str] = []
    for g in groups:
        out += [g] if isinstance(g, str) else list(g)  # type: ignore[call-overload]
    return [line if line.startswith("RAW ") else HOME + line for line in dict.fromkeys(out)]


LINES: dict[str, tuple[str, list[str]]] = {
    "cost": ("the cost before a search", lines(
        (f"{BASE} --init-cost-only c.txt {o}".strip() for o in ("", "--no-dither", "--no-coord-dither", "--no-intensity-dither", "--no-smooth", "--no-smooth --no-dither", "--sep 2", "--sep 1", "--sep 1 --no-smooth", "--sep 3 --sep 5", "--sat 95", "--sat 50 --no-dither", "--seed 7", "--mov-oob")),
        (f"--mov {m} --ref {r} --reg o.lta --init-cost-only c.txt" for m in ("m.mgz", "ms.mgz", "mu.mgz", "mi.mgz", "m4.mgz", "mneg.mgz", "mthick.mgz", "m.nii.gz") for r in ("r.mgz", "rf.mgz", "rs.mgz", "rob.mgz")),
        )),
    "search": ("whole registrations", lines(BASE, QUICK, SHORT, f"{BASE} --sep 4", f"{BASE} --sep 2 --no-bf", f"{BASE} --params p.txt --final-cost c.txt --log-cost l.txt --regdat o.dat", f"--mov ms.mgz --ref rf.mgz --reg o.lta --dof 12 --sep 4", f"--mov m.mgz --ref rob.mgz --reg o.lta --dof 9 --sep 4 --ras2ras")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    return HOME + QUICK


RANDOM = {"smoke": (0, 1)}
LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})
