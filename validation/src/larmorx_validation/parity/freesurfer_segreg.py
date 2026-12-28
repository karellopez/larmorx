# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_segreg`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mri_segreg.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with a small made subject and volumes (:func:`fill`;
:mod:`~larmorx_validation.parity.freesurfer_lines`): the status, both streams and every file, the summary included, what the
machine and the moment say hidden. ``bbregister``'s two calls run on real heads whose FreeSurfer's results were kept
(``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``).
"""

from __future__ import annotations

import contextlib
import re
import shutil
import tempfile
from collections import Counter
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, compare_lines, folder
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-segreg"
PROGRAM = "mri_segreg"
#: The defects by which FreeSurfer shows or uses what its memory held.
MEMORY = ("FS-1938", "FS-1936", "FS-2350")

REGIONS = [
    "unknown", "bankssts", "caudalanteriorcingulate", "corpuscallosum", "cuneus", "entorhinal", "fusiform",
    "medialorbitofrontal", "middletemporal", "inferiortemporal", "precentral", "rostralanteriorcingulate",
    "superiorfrontal", "temporalpole", "insula",
]  # fmt: skip


def ball(level: int) -> tuple[np.ndarray, np.ndarray]:
    """An icosahedron divided `level` times: unit vertices and faces, the outside's order."""
    t = (1 + 5**0.5) / 2
    v = [(-1, t, 0), (1, t, 0), (-1, -t, 0), (1, -t, 0), (0, -1, t), (0, 1, t), (0, -1, -t), (0, 1, -t), (t, 0, -1), (t, 0, 1), (-t, 0, -1), (-t, 0, 1)]  # fmt: skip
    f = [(0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11), (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8), (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9), (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1)]  # fmt: skip
    v = [np.array(x, float) / np.linalg.norm(x) for x in v]
    for _ in range(level):
        seen, faces = {}, []

        def middle(a, b, seen=seen):
            k = (min(a, b), max(a, b))
            if k not in seen:
                m = v[a] + v[b]
                seen[k] = len(v)
                v.append(m / np.linalg.norm(m))
            return seen[k]

        for a, b, c in f:
            x, y, z = middle(a, b), middle(b, c), middle(c, a)
            faces += [(a, x, z), (b, y, x), (c, z, y), (x, y, z)]
        f = faces
    return np.array(v), np.array(f)


def geometry(width: int = 64) -> np.ndarray:
    """The anatomical volume's: tkregister's axes, `width` voxels of 2 mm."""
    k = np.array([[-2.0, 0, 0, width], [0, 0, 2.0, -width], [0, -2.0, 0, width], [0, 0, 0, 1]])
    k[:3, 3] += (3.0, -4.0, 5.0)  # the scanner's centre is not the volume's
    return k


def fill(folder: Path, level: int = 3) -> None:
    """The subject ``s1`` and the volumes in a folder, from seeded numbers."""
    r = np.random.default_rng(11)
    s = folder / "s1"
    for d in ("surf", "label", "mri"):
        (s / d).mkdir(parents=True, exist_ok=True)
    orig = nib.MGHImage(np.zeros((64, 64, 64), np.uint8), geometry())
    nib.save(orig, s / "mri" / "orig.mgz")
    unit, faces = ball(level)
    n = len(unit)
    places = {}
    for h, x in (("lh", -27.0), ("rh", 27.0)):
        bump = 1 + 0.12 * unit[:, 0] * unit[:, 1] + 0.1 * np.sign(unit[:, 2]) * unit[:, 2] ** 2
        at = unit * (18 + (h == "rh")) * bump[:, None] * (1.0, 1.4, 1.1) + (x, 0, 0)
        places[h] = at
        info = {
            "head": np.array([20], np.int32) * 0 + 2, "valid": "1  # volume info valid", "filename": "orig.mgz", "volume": [64, 64, 64],
            "voxelsize": [2.0, 2.0, 2.0], "xras": [-1.0, 0.0, 0.0], "yras": [0.0, 0.0, -1.0], "zras": [0.0, 1.0, 0.0], "cras": [3.0, -4.0, 5.0],
        }  # fmt: skip
        info["head"] = np.array([2, 0, 20], np.int32)
        nib.freesurfer.write_geometry(
            s / "surf" / f"{h}.white", at, faces, "made by larmorx", volume_info=info
        )
        nib.freesurfer.write_geometry(
            folder / f"{h}.elsewhere", at * 1.02, faces, "made by larmorx", volume_info=info
        )
        nib.freesurfer.write_morph_data(
            s / "surf" / f"{h}.thickness", (2.5 + r.normal(0, 0.5, n)).astype(np.float32)
        )
        region = (np.arctan2(unit[:, 1], unit[:, 2]) / (2 * np.pi) * len(REGIONS)).astype(
            int
        ) % len(REGIONS)
        table = np.array([[17 * i, 255 - 10 * i, 7 * i + 1, 0, 0] for i in range(len(REGIONS))])
        table[:, 4] = table[:, 0] + (table[:, 1] << 8) + (table[:, 2] << 16)
        nib.freesurfer.write_annot(s / "label" / f"{h}.aparc.annot", region, table, REGIONS)
        cortex = np.flatnonzero(unit[:, 0] * (1 if h == "rh" else -1) > -0.7)
        label(s / "label" / f"{h}.cortex.label", cortex, at)
        label(folder / f"{h}.part.label", cortex[::3], at)
        nib.save(
            nib.MGHImage((r.random(n) > 0.3).astype(np.float32)[:, None, None], np.eye(4)),
            folder / f"{h}.mask.mgz",
        )
        nib.save(
            nib.MGHImage(r.normal(10, 3, n).astype(np.float32)[:, None, None], np.eye(4)),
            folder / f"{h}.con.mgz",
        )
        nib.save(
            nib.MGHImage(np.ones((n // 2, 1, 1), np.float32), np.eye(4)), folder / f"{h}.short.mgz"
        )
    # the functional volumes: the distance to the nearest surface point says the tissue
    turn = np.array([[0.995, -0.0998, 0.0], [0.0998, 0.995, 0.0], [0, 0, 1.0]])
    shape = (44, 44, 30)
    a = np.eye(4)
    a[:3, :3] = turn @ np.diag((-3.0, 3.0, 3.5))
    a[:3, 3] = -a[:3, :3] @ (np.array(shape) / 2) + (3, -4, 5)
    ijk = np.stack(np.meshgrid(*map(np.arange, shape), indexing="ij"), -1).reshape(-1, 3)
    ras = ijk @ a[:3, :3].T + a[:3, 3] - (3, -4, 5)
    depth = np.full(len(ras), -99.0)
    for at in places.values():
        c = at.mean(0)
        for k in range(0, len(ras), 4000):
            d = ras[k : k + 4000, None] - at[None]
            i = (d**2).sum(-1).argmin(1)
            sign = np.sign(
                np.linalg.norm(at[i] - c, axis=1) - np.linalg.norm(ras[k : k + 4000] - c, axis=1)
            )
            depth[k : k + 4000] = np.maximum(
                depth[k : k + 4000], sign * np.sqrt((d**2).sum(-1).min(1))
            )
    inside = 1 / (1 + np.exp(-depth / 1.2))
    cortex = 1 / (1 + np.exp(-(depth + 3) / 1.2))
    for name, w, c in (("bold", 70.0, 130.0), ("t1", 140.0, 90.0)):
        v = inside * w + (cortex - inside) * c + r.normal(0, 3, len(ras))
        v = np.where(cortex > 0.02, v, 0).reshape(shape).astype(np.float32)
        nib.save(nib.MGHImage(v, a), folder / f"{name}.mgz")
        if name == "bold":
            four = np.stack(
                [v * (1 + 0.1 * k) + r.normal(0, 1, shape) * (v != 0) for k in range(4)], -1
            ).astype(np.float32)
            nib.save(nib.MGHImage(four, a), folder / "four.mgz")
            nib.save(nib.MGHImage(np.round(v - 60).astype(np.int16), a), folder / "short.mgz")
            nib.save(nib.Nifti1Image(np.round(v).astype(np.uint8), a), folder / "bold.nii.gz")
    shift = r.normal(0.4, 0.4, shape).astype(np.float32)
    shift[:4] = 0
    nib.save(nib.MGHImage(shift, a), folder / "vsm.mgz")
    nib.save(nib.MGHImage(shift[1:], a), folder / "vsm-other.mgz")
    more(folder)


def more(folder: Path) -> None:
    """Registrations, a volume of large whole numbers, a label with a vertex too many, and subjects that lack something."""
    rows = "0.99501 0.09980 0.001 0.5\n0.002 0.003 1.0 -0.7\n0.0998 -0.99501 0.004 0.3\n0 0 0 1\n"
    for name, end in (("tk", "tkregister\n"), ("round", "round\n"), ("bare", "")):
        (folder / f"{name}.dat").write_text(f"s1\n3.0\n3.5\n0.15\n{rows}{end}")
    side = "volume info\nvalid = 1\nfilename = x.mgz\nvolume = 44 44 30\nvoxelsize = 3 3 3.5\nxras   = -1 0 0\nyras   = 0 1 0\nzras   = 0 0 1\ncras   = 3 -4 5\n"
    near = "1.01 0.002 0 0.3\n-0.001 0.99 0.003 -0.4\n0 0.001 1 0.2\n0 0 0 1\n"
    head = "type      = 0\nnxforms   = 1\nmean      = 0 0 0\nsigma     = 1\n1 4 4\n"
    (folder / "vsm.lta").write_text(f"{head}{near}src {side}dst {side}")
    bold = nib.load(folder / "bold.mgz")
    large = np.round(np.asarray(bold.dataobj) * 40_000_001).clip(0, 2**31 - 200)
    nib.save(nib.MGHImage(large.astype(np.int32), bold.affine), folder / "large.mgz")
    text = (folder / "s1/label/lh.cortex.label").read_text().splitlines()
    vertices = len(nib.freesurfer.read_morph_data(folder / "s1/surf/lh.thickness"))
    over = [text[0], str(int(text[1]) + 1), *text[2:], f"{vertices} 0 0 0 0", ""]
    (folder / "over.label").write_text("\n".join(over))
    for k in (2, 3, 4):
        shutil.copytree(folder / "s1", folder / f"s{k}")
    for gone in ("surf/lh.thickness", "label/rh.aparc.annot", "label/lh.cortex.label"):
        (folder / "s2" / gone).unlink()
    (folder / "s3/surf/lh.thickness").write_bytes(
        (folder / "s1/surf/lh.thickness").read_bytes()[:1500]
    )
    # (every vertex's region, without the table of the regions' names after them)
    regions = (folder / "s1/label/lh.aparc.annot").read_bytes()[: 4 + 8 * vertices]
    (folder / "s3/label/lh.aparc.annot").write_bytes(regions)
    thickness = nib.freesurfer.read_morph_data(folder / "s1/surf/lh.thickness")
    nib.freesurfer.write_morph_data(folder / "s4/surf/lh.thickness", thickness[:300])


def label(name: Path, vertices: np.ndarray, at: np.ndarray) -> None:
    lines = [f"#!ascii label  , from subject s1 vox2ras=TkReg\n{len(vertices)}\n"]
    lines += [
        f"{v}  {at[v][0]:.3f}  {at[v][1]:.3f}  {at[v][2]:.3f} 0.0000000000\n" for v in vertices
    ]
    Path(name).write_text("".join(lines))


# ---------------------------------------------------------------- the lines

HIDDEN = re.compile(
    r"(?m)^(cd |hostname |user  *|SynthSeed |OptimizationTime |Search time |ttot = |tper = ).*$"
)
STAMP = re.compile(r"TimeStamp: [\d/:-]+-GMT")
MINUTES = re.compile(r"(?m)^( *\d+(?: +-?[\d.]+){8}) +[\d.]+$")


def mask(text: str) -> str:
    """What the machine and the moment say hidden: the folder, the seed taken from the clock, times, a grid search's minutes, the version line's clock."""
    text = MINUTES.sub(r"\1", HIDDEN.sub(r"\1*", STAMP.sub("TimeStamp: *", text)))
    return re.sub(r"Seed = \d+", "Seed = *", text)


class Masked(Folder):
    """A folder whose text files are compared without the same."""

    def written(self) -> Files:
        found = super().written()
        return {
            k: mask(v.decode("latin-1")).encode("latin-1") if k.endswith(".sum") else v
            for k, v in found.items()
        }


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Masked
        yield at


FROM = "--mov bold.mgz --regheader s1"
OUT = "--out-reg out.dat"
QUICK = "--tol 1e-3 --tol1d 1e-2"
ONCE = "--nmax 1 --tol1d 1e-2"
ALL = f"{FROM} {OUT}"


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=. {t}" for t in texts]


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "--mov bold.mgz", f"{ALL} --nmax 0",
        *lines("--help", "--version", f"{ALL} --version", f"{ALL} --all-info --nmax 0", "--mov", "--brute 1 2", "-mov x", "bogus", "--bogus", "--label", "--surf", OUT, f"--mov bold.mgz {OUT}", FROM, f"{ALL} --interp zork",
               f"{ALL} --interp", f"{ALL} --VSM-PEDIR 1", f"{ALL} --NMAX 0", f"{ALL} --vsm vsm.mgz 7", f"{ALL} --reg none.dat", f"{ALL} --label none.label", f"{ALL} --lh-mask none.mgz", f"{ALL} --vsm-reg none.lta",
               f"{ALL} --tx-mmd 1 2 0.5 --ty-mmd 0 1 1 --n1dmin 5 --cost x --nmax 0", f"{ALL} --az-mmd 2 0 1", f"{ALL} --cf out.txt", "--T1 --slope 0.2 --c0 3 --cf out.txt", "--penalty-abs 1 --cf out.txt", "--ignore-neg 1 --cf out.txt",
               f"{ALL} --profile --nsub 50", f"{ALL} --sd nowhere", f"--sd . {ALL} --nmax 0")]),
    "start": ("the registration to begin with, the changes asked for, the subject", lines(
        f"--mov bold.mgz --init-reg tk.dat {OUT} {ONCE}", f"--mov bold.mgz --reg round.dat --out-reg out.lta {ONCE}", f"--mov bold.mgz --reg bare.dat --s s1 {OUT} {ONCE}", f"--mov bold.mgz --reg tk.dat --regheader s1 {OUT} {ONCE}",
        f"{ALL} {ONCE} --rot 1 2 3 --trans 1 0 -1 --scale 1.1 1 0.9 --shear 0.1 0 -0.05", f"{ALL} --nmax 0 --rot 0 0 0", f"{ALL} --nmax 0 --scale 1 2 1", f"{ALL} {ONCE} --target-volume bold.mgz --o out.mgz", f"{ALL} --regheader nobody",
        f"{ALL} --target-volume none.mgz", f"{FROM} --out-reg out.lta {ONCE}", f"{FROM} --out-reg none/x.dat --sum out.sum --nmax 0", f"{FROM} --out-reg none/x.lta --sum out.sum --nmax 0", f"{FROM} --out-reg none/x.dat", f"{ALL} {ONCE} --cur-reg out.cur")),
    "volume": ("the volume: its kinds, frames, smoothing, absolute values, every interpolation, a shift map", lines(
        *(f"--mov {v} --regheader s1 {OUT} {QUICK}" for v in ("bold.nii.gz", "short.mgz", "t1.mgz --T1", "four.mgz", "four.mgz --frame 2", "four.mgz --mid-frame", "large.mgz")), f"--mov four.mgz --regheader s1 {OUT} --frame 9", f"--mov none.mgz --regheader s1 {OUT}",
        f"{ALL} {QUICK} --fwhm 4 --abs", f"{ALL} {ONCE} --fwhm 0", f"{ALL} {QUICK} --interp nearest", f"{ALL} {ONCE} --interp cubic --nsub 20", f"{ALL} {ONCE} --interp sinc 5 --nsub 40", f"{ALL} {ONCE} --interp tli", f"{ALL} {ONCE} --nearest-one", f"{ALL} {ONCE} --trilin",
        f"{ALL} {QUICK} --vsm vsm.mgz", f"{ALL} {ONCE} --vsm vsm.mgz 1 --vsm-scale 2 --interp cubic --nsub 20", f"{ALL} {ONCE} --vsm vsm.mgz -3 --vsm-reg vsm.lta --interp nearest", f"{ALL} {ONCE} --vsm vsm.mgz --o out.mgz", f"{ALL} --vsm vsm-other.mgz", f"{ALL} --vsm none.mgz")),
    "vertices": ("the surfaces, the distances, labels, masks and what is not there", lines(
        f"{ALL} {QUICK} --lh-only", f"{ALL} {QUICK} --rh-only", f"{ALL} {QUICK} --gm-proj-abs 1 --wm-proj-frac 0.3", f"{ALL} {ONCE} --gm-proj-frac 0.7 --wm-proj-abs 1", f"{ALL} {ONCE} --no-cortex-label", f"{ALL} {ONCE} --mask", f"{ALL} {ONCE} --mask --no-mask",
        f"{ALL} {ONCE} --lh-mask lh.mask.mgz --rh-mask rh.mask.mgz", f"{ALL} {ONCE} --lh-mask lh.mask.mgz", f"{ALL} {ONCE} --rh-only --mask", f"{ALL} {ONCE} --lh-mask lh.short.mgz --rh-mask rh.mask.mgz", f"{ALL} {ONCE} --label lh.part.label", f"{ALL} {ONCE} --label over.label",
        f"{ALL} --surf lh.elsewhere --lh-only --nmax 0", f"{ALL} --surf none", f"{ALL} --rh-only --surf rh.elsewhere", *(f"--mov bold.mgz {OUT} --nmax 0 --regheader s{k}{o}" for k in (2, 3, 4) for o in ("", " --mask --gm-proj-abs 1", " --rh-only")),
        f"{ALL} {ONCE} --trans 300 0 0", f"{ALL} {ONCE} --nsub 7", f"{ALL} --nsub -3")),
    "cost": ("the cost's forms, contrasts to come near to, zeros", lines(
        f"{ALL} {QUICK} --slope 0.2 --offset 3", f"{ALL} {QUICK} --wm-gt-gm 0.4", f"{ALL} {QUICK} --gm-gt-wm 0.7", f"{ALL} {QUICK} --penalty-abs x", f"{ALL} {QUICK} --penalty-abs --bold", f"{ALL} {QUICK} --ignore-neg x --c0 2", f"{ALL} {QUICK} --ignore-neg --T1",
        f"{ALL} {ONCE} --targ-con lh.con.mgz rh.con.mgz", f"{ALL} {ONCE} --targ-con none.mgz rh.con.mgz", f"{ALL} {ONCE} --targ-con lh.short.mgz rh.con.mgz", f"{ALL} {QUICK} --include-zero-voxels --trans 20 0 0", f"{ALL} {ONCE} --include-zero-voxels --exclude-zero-voxels")),
    "search": ("the parameters and the searches before Powell's", lines(
        *(f"{ALL} {ONCE} --dof {n}" for n in (0, 1, 3, 4, 6, 7, 9, 12, 13, -1, -2)), f"{ALL} {ONCE} --9", f"{ALL} --tol 1e-2 --tol1d 1e-1 --cost-eval out.txt --dof 12", f"{ALL} {ONCE} --1dpreopt -2 2 0.5 --preopt-dim 1 --preopt-file out.txt", f"{ALL} --1dpreopt 0 1 0.5 --preopt-only",
        f"{ALL} {ONCE} --1dpreopt 0 1 1 --preopt-dim 7", f"{ALL} {ONCE} --1dpreopt 1 0 1", f"{ALL} {ONCE} --brute -2 2 2 --subsamp-brute 10 --preopt-file out.txt", f"{ALL} --brute 0 1 1 --preopt-only", f"{ALL} {ONCE} --brute -1 1 1 --brute_trans -2 2 1", f"{ALL} {ONCE} --brute 1 0 1",
        f"{ALL} {ONCE} --brute 0 1 1 --1dpreopt -1 1 1", f"{ALL} {ONCE} --brute -1 1 1 --interp nearest", f"{ALL} {ONCE} --brute 0 1 1 --interp cubic --nsub 40", f"{ALL} {ONCE} --1dpreopt 0 1 1 --interp cubic --nsub 40")),
    "reports": ("the files asked for, and those that cannot be written", lines(
        f"{ALL} {ONCE} --mincost out.m --initcost out.i --param out.p --rms out.r --sum out.sum", f"{ALL} {ONCE} --dof 12 --param out.p --rms out.r", f"{ALL} --relcost out.txt", f"{ALL} {ONCE} --surf-cost out.c --surf-con out.d --init-surf-cost out.i --surf-cost-diff out.e",
        f"{ALL} {ONCE} --surf-cost out.c --init-surf-cost out.i --nsub 3", f"{ALL} {ONCE} --init-surf-cost out.i --surf-cost-diff out.e", f"{ALL} {ONCE} --surf-cost-diff out.e", f"{ALL} --init-surf-cost out.i --init-surf-cost-only x", f"{ALL} --init-surf-cost out.i --init-surf-cost-only --lh-only",
        *(f"{ALL} {ONCE} --{o} none/x" for o in ("mincost", "initcost", "param", "rms", "relcost", "cost-eval", "surf-cost", "o", "cur-reg", "sum")), f"{ALL} {ONCE} --1dpreopt 0 1 1 --preopt-file none/x")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A line of options drawn together, each search cut short."""
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    parts = [f"--mov {one('bold.mgz', 't1.mgz', 'four.mgz', 'bold.nii.gz')}", one("--regheader s1", "--init-reg tk.dat"), f"--out-reg {one('out.dat', 'out.lta')}",
             f"--nmax {one(0, 1, 1, 2)}", f"--tol1d {one('1e-2', '1e-3', '0.1')}", f"--tol {one('1e-3', '1e-5')}"]  # fmt: skip
    more = [
        f"--rot {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f}", f"--trans {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f} {rng.uniform(-9, 9):.2f}", one("--T1", "--T2", "--bold"), f"--nsub {rng.integers(1, 30)}",
        f"--interp {one('nearest', 'trilinear', 'tri')}", f"--gm-proj-frac {rng.uniform(0, 1.5):.2f}", f"--gm-proj-abs {rng.uniform(0, 4):.2f}", f"--wm-proj-abs {rng.uniform(0, 4):.2f}", f"--wm-proj-frac {rng.uniform(0, 1):.2f}", one("--lh-only", "--rh-only"),
        f"--slope {rng.uniform(0, 2):.3f}", f"--c0 {rng.uniform(-10, 10):.2f}", "--mask", "--no-cortex-label", "--include-zero-voxels", "--label lh.part.label", f"--dof {one(6, 9, 12)}", f"--fwhm {rng.uniform(1, 6):.1f}", "--abs", f"--vsm vsm.mgz {one(1, -1, 2, -2, 3, -3)}",
        f"--brute {one('-2 2 2', '-1 1 1', '0 3 3')} --subsamp-brute {rng.integers(5, 60)}", f"--1dpreopt -2 2 {one(0.5, 1, 1.5)} --preopt-dim {rng.integers(0, 6)}", "--surf-cost out.c", "--surf-con out.d", "--mincost out.m", "--param out.p", "--rms out.r", "--cost-eval out.e", "--o out.mgz",
    ]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 8), replace=False)
    return "SUBJECTS_DIR=. " + " ".join([*parts, *(more[k] for k in chosen)])


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (25, 1), "standard": (400, 2)},
    draw,
    {"mask": mask, "memory": MEMORY, "before": True},
)

# ---------------------------------------------------------------- bbregister's calls on real heads

HEADS = ("sub-01", "sub-02", "sub-16", "sub-RS001", "sub-CTS203")
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"
#: What the second call leaves (its registration is written again by `bbregister` afterwards, the program's kept as `bbr.dat~`).
RESULTS = {"bbr.dat": "bbr.dat~", "bbr.dat.mincost": "bbr.dat.mincost", "bbr.dat.param": "bbr.dat.param", "bbr.initcost": "bbr.initcost",
           "bbr.pass1.dat": "tmp/bbr.pass1.dat", "reg.curopt.dat": "tmp/reg.curopt.dat"}  # fmt: skip


def calls(head: str) -> list[str]:
    """The two calls of `mri_segreg` that FreeSurfer's `bbregister` made on a head."""
    text = (ROOT / "bbr" / head / "bbr.out").read_text().splitlines()
    return [line for line in text if line.startswith("mri_segreg --mov")][::2]


def steady(text: str) -> list[str]:
    """The lines of a run without the program's version, the folder, the seed and the times."""
    return [
        x
        for x in mask(text).splitlines()
        if not x.startswith(("8.2.0", "cd *", "user ", "larmorx: "))
    ]


def compare_head(head: str, run: Callable[[list[str]], str]) -> list[str]:
    """Both calls again, each by ``run`` (the arguments to the standard output): what differs from FreeSurfer's, files and lines."""
    theirs = ROOT / "bbr" / head
    with tempfile.TemporaryDirectory() as made:
        out = []
        for call in calls(head):
            words = call.split()[1:]
            kept = {str(theirs / "tmp" / f) for f in ("template.mgh", "reg.init.dat")}
            words = [
                w if w in kept else w.replace(f"{theirs}/tmp", made).replace(str(theirs), made)
                for w in words
            ]
            out.append(run(words).replace(made, "<dir>").replace(f"{theirs}/tmp", "<dir>"))
        bad = [
            f
            for f, kept in RESULTS.items()
            if (Path(made) / f).read_bytes() != (theirs / kept).read_bytes()
        ]
    text = (
        (theirs / "bbr.out")
        .read_text()
        .replace(f"{theirs}/tmp", "<dir>")
        .replace(str(theirs), "<dir>")
    )
    passes = re.findall(
        r"^mri_segreg --mov[^\n]*\n(8\.2\.0\n.*?^mri_segreg done)", text, re.S | re.M
    )
    if [steady(t) for t in passes] != [steady(t) for t in out]:
        bad.append("the lines printed")
    return bad


def run_head(head: str, checks: CheckList) -> None:
    for mode, threads in (("reproduce", 1), ("fix", 4)):
        env = {"SUBJECTS_DIR": str(ROOT / "heads"), "OMP_NUM_THREADS": str(threads)}
        bad = compare_head(
            head, lambda words, env=env, mode=mode: larmorx(PROGRAM, words, ROOT, env, mode)[0][1]
        )
        checks(f"bbregister's two calls ({mode}, {threads} threads): every file and line", not bad, metric="differ", value=len(bad), threshold=0, detail=", ".join(bad))  # fmt: skip


# ---------------------------------------------------------------- the suite


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    there = [h for h in HEADS if (ROOT / "bbr" / h / "bbr.dat~").exists()]
    for head in there[:1] if tier == "smoke" else there:
        out.append(
            Case(
                f"calls-{head}", "recorded", "bbregister's two calls on a real head", ("head", head)
            )
        )
    return out


def run_lines(case: Case, checks: CheckList, lines: Lines, subject: Callable) -> None:
    """A case of chosen or drawn lines in one made folder that ``subject`` opens (:class:`Masked` and its like)."""
    kind, what = case.payload
    how: Counter[str] = Counter()
    with subject(lines.fill) as at:
        if kind == "lines":
            chosen = lines.groups[what][1]
        else:
            n, seed = what
            rng = np.random.default_rng(seed)
            chosen = [lines.draw(rng, at.where) for _ in range(n)]
        wrong = compare_lines(lines.program, chosen, at, how, **lines.more)
    checks(f"{len(chosen)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(what, checks)
    else:
        run_lines(case, checks, LINES, subject)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification) and drawn ones on a small made subject; `bbregister`'s two "
        "calls on real heads (functional reference images of fMRIPrep's runs, a T2-weighted image): every file, the summary included, and every line.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_segreg: the clean room",
        tool="larmorx freesurfer mri_segreg (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mri_segreg, run beside larmorx in a folder made for the case; its results on real heads kept from its own bbregister",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_segreg.md` and runs of FreeSurfer's program.",
        highlights=highlights,
    )
