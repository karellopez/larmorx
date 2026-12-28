# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_volsynth`` (the clean room of crate larmorx-fs-scripts, written from ``specs/mri_volsynth.md``) with FreeSurfer 8.2.0's program,
which is run, never opened."""

from __future__ import annotations

import contextlib
import re
import struct
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder, run
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_register import values
from larmorx_validation.parity.freesurfer_scripts import Kept, run_lines, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-volsynth-clean-room"
PROGRAM = "mri_volsynth"
SCAN = (2000.0, 0.1, 3.0, 900.0, 0.0)


def fill(where: Path) -> None:
    """Volumes as grids (one frame, several, a cube, sizes that are powers of 2), a subject's hemisphere with a thickness, points, a colour table, residuals and their
    mask."""
    rng = np.random.default_rng(2)
    turned = ((-0.6, 0.0, 0.8), (0.0, 1.0, 0.0), (0.8, 0.0, 0.6))
    made = {"t": ((9, 8, 7), (1.5, 1, 2)), "four": ((6, 5, 4, 3), (2, 2, 2)), "cube": ((16, 16, 16), (1, 1, 1)), "slab": ((8, 16, 4), (1, 1, 2)), "big": ((21, 21, 21), (1, 1, 1))}  # fmt: skip
    for name, (size, voxel) in made.items():
        axes = turned if name == "t" else mgh.CORONAL
        mgh.write(where / f"{name}.mgz", mgh.mgh(rng.normal(size=size).astype(np.float32), kind=mgh.FLOAT, voxel=voxel, axes=axes, centre=(3, -2, 5), scan=SCAN))  # fmt: skip
    mgh.write(where / "int.mgz", mgh.mgh(rng.integers(0, 99, (5, 6, 7)), kind=mgh.INT, scan=SCAN))
    unit, faces = sphere(2)
    for subject_ in ("s1", "s2"):
        (where / subject_ / "surf").mkdir(parents=True)
        for name in ("orig", "white"):
            (where / subject_ / f"surf/lh.{name}").write_bytes(surface(unit * 30, faces, 1.0))
    (where / "s1/surf/lh.thickness").write_bytes(values(unit[:, 0], len(faces)))
    (where / "s2/surf/lh.thickness").write_bytes(values(unit[:50, 0], 90))
    (where / "cp.dat").write_text("1 1 1\n-1 0 2\n2 -2 1\n1 1 1.2\ninfo\nnumpoints 4\nuseRealRAS 0\n")  # fmt: skip
    (where / "real.dat").write_text("3 -2 5\n4 -1 6\n3 -2 3\ninfo\nnumpoints 3\nuseRealRAS 1\n")
    (where / "far.dat").write_text("1 1 1\n900 0 0\ninfo\nnumpoints 2\nuseRealRAS 0\n")
    (where / "lut.txt").write_text("0 Unknown 0 0 0 0\n1 One 1 2 3 0\n")
    mgh.write(where / "res.mgz", mgh.mgh(rng.normal(size=(6, 5, 4, 7)) * rng.uniform(0.5, 3, 7), scan=SCAN))  # fmt: skip
    mgh.write(where / "mask.mgz", mgh.mgh(rng.choice([0, 0, 1, 0.4], (6, 5, 4))))
    (where / "d").mkdir()


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D {t}" for t in texts]


G, T, F = "--dim 5 4 3 2 --seed 7 --o out.mgz", "--template t.mgz --seed 7 --o out.mgz", "--template four.mgz --seed 7 --o out.mgz"  # fmt: skip
DRAWN = ("gaussian", "uniform", "const", "sphere", "delta", "chi2", "z", "t", "F", "tr", "Fr", "voxcrs", "crs", "sliceno", "indexno", "boundingbox", "checker", "grid", "cube", "cp", "nothing")  # fmt: skip
VALUES = {1: ("o", "vol", "template", "temp", "dim-surf", "nframes", "tr", "TR", "seed", "seedfile", "pdf", "gmean", "gstd", "dof", "dof-den", "dof-num", "val-a", "val-b", "vox-radius", "radius", "mm-radius", "delta-val", "delta-val-off", "cube", "cp", "sum2", "fwhm", "spike", "precision", "ctab"),
          2: ("curv", "hsc"), 3: ("vox-size", "cdircos", "rdircos", "sdircos", "c_ras", "p0", "sphere-center", "grid"), 4: ("dim", "res", "delta-crsf", "hsynth"), 6: ("bb",)}  # fmt: skip
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, unknown options, missing values, the checks and their order", lines(
        "", "--version", "--Version", "--help", "--HELP", "-help", "--foo", "-foo", "foo", *(f"--{o}{' 1' * (n - 1)}" for n, os in VALUES.items() for o in os), "--dim 3 3 3 1", "--seed 1 --no-output", f"{T} --curv s1 lh", "--val-b x", "--val-b .5", "--val-b -2 --foo", "--curv s1 lh --nframes 2 --o x", "--curv s1 rh --o x", "--curv none lh --o x",
        "--o out.xyz --dim 2 2 2 1", "--o out.mgz nothing --dim 2 2 2 1", f"{G} --precision double", f"{G} --seedfile none/x", "--template none.mgz --o out.mgz --seed 1", "--template t.mgz nothing --o out.mgz --seed 1", "--dim-surf none", f"{G} --seedfile out.seed")),
    "distributions": ("every distribution, on a grid of its own and on a volume's", lines(*(f"{g} --pdf {name}" for name in DRAWN for g in (G, T, F)), *(f"{G} --pdf {x}" for x in ("t --dof 3", "t --dof 1", "chi2 --dof 3", "chi2 --dof 1", "chi2 --dof 40", "F --dof-num 5 --dof-den 9", "Fr --dof-num 5 --dof-den 9", "tr --dof 4", "gaussian --gmean 5 --gstd 0.3", "const --val-a -2.5", "t --dof x")))),
    "shapes": ("the shapes and their numbers", lines(*(f"{T} {x}" for x in (
        "--pdf sphere --radius 3", "--pdf sphere --mm-radius 4 --val-a 7", "--pdf sphere --vox-radius 2.5 --sphere-center 2 3 4", "--pdf sphere --radius 0", "--pdf sphere --sphere-center 2.9 .9 1e1 --radius 2.23606797", "--pdf sphere --sphere-center -1.6 x 2 --radius 3.1", "--pdf sphere --radius 2.96858552", "--pdf sphere --mm-radius 4.0155946", "--pdf sphere --sphere-center 46341 2 2 --radius 9", "--pdf sphere --sphere-center 46340 46340 2 --radius 9", "--pdf sphere --sphere-center 3000000000 2 2 --radius 9", "--pdf delta --delta-crsf 1 2 3 0 --delta-val 5", "--pdf delta --delta-val-off 2", "--delta-crsf 1 2 9 0 --pdf delta", "--bb 1 2 3 2 2 2", "--bb 1 2 3 2 2 2 --val-a 4 --val-b -1", "--bb -1 0 0 1 1 1", "--bb 0 0 0 -1 -1 -1", "--bb 9 0 0 1 1 1", "--bb 1 1 1 9 9 9", "--bb 0 9 9 1 1 1", "--bb 1 1 1 1 1 9",
        "--checker", "--grid 2 3 1", "--grid 2 3 1 --val-a 9", "--grid 0 1 1", "--grid -1 1 1", "--cp cp.dat", "--cp real.dat", "--cp far.dat", "--cp none.dat")), f"{G} --cp cp.dat", f"{G} --checker", f"{F} --checker", *(f"--dim {d} --seed 1 --o out.mgz --pdf sphere" for d in ("10 5 4 1", "12 10 4 1", "9 7 11 1", "16 8 5 1")), "--dim 5 5 5 1 --res 1.1 1.3 1.7 2 --seed 1 --o out.mgz --pdf sphere --mm-radius 123456.7", "--dim 5 5 5 1 --res 0.8 0.8 0.9 2 --seed 1 --o out.mgz --pdf sphere --mm-radius 98765.43", *(f"--template big.mgz --seed 1 --o out.mgz {x}" for x in ("--cube 9", "--cube 9 --val-a 3", "--cube 40", "--cube 0")))),
    "grids": ("the size, the voxels, the directions, the place", lines(
        *(f"{G} {x}" for x in ("--res 2 3 1.5 4", "--tr 5", "--cdircos 0 1 0 --rdircos 1 0 0 --sdircos 0 0 -1", "--c_ras 1 2 3", "--p0 1 2 3", "--p0 1 2 3 --res 2 1 1 5", "--nframes 4", "--vox-size 2 2 2", "--vox-size 2 2 2 9")), "--dim-surf lh.white --o out.mgz --seed 1".replace("lh.white", "s1/surf/lh.white"), "--dim-surf s1/surf/lh.white --nframes 3 --o out.mgz --seed 1",
        *(f"{t} {x}" for t in (T, F) for x in ("--res 2 3 1.5 4", "--tr 5", "--TR 5 --nframes 2", "--nframes 4", "--dim 4 4 4 2", "--dim 4 4 4 2 --nframes 3", "--vox-size 2 2 2", "--vox-size 2 2 2 --pdf const", "--vox-size 1 1 1 3", "--c_ras 1 2 3", "--p0 1 2 3")), "--template int.mgz --o out.mgz --seed 1", "--template t.mgz --o out.nii.gz --seed 1", "--template t.mgz --o out.img nii --seed 1", "--temp t.mgz mgz --vol out.mgh --seed 1",
        *(f"{F} --nframes 4 --pdf {x}" for x in ("voxcrs", "crs", "sliceno", "indexno", "boundingbox")), f"{T} --nframes 2 --pdf voxcrs", "--dim 0 4 4 1 --o out.mgz --seed 1", "--nframes 4 --dim 5 4 3 2 --o out.mgz --seed 1", "--template t.mgz --pdf const --o out.mgz", f"{T} --vox-size 40 1 1 1", f"{T} --vox-size 40 1 1 1 --spike 2", f"{F} --dim 4 0 4 2 --spike 2", f"{F} --dim 4 4 4 2 --spike 2")),
    "afterwards": ("what is done to the values", lines(
        *(f"{g} --fwhm 3 {x}" for g in (T, F) for x in ("", "--rescale", "--pdf z --rescale", "--pdf t --rescale", "--pdf chi2 --dof 5 --rescale", "--pdf F --dof-num 5 --dof-den 12 --rescale", "--pdf tr --rescale", "--pdf Fr --dof-num 5 --rescale", "--rescale --norescale", "--nogmnnorm")),
        *(f"{F} {x}" for x in ("--hsc 0.5 2", "--hsc 1 1 --pdf const", "--offset", "--offset-mid", "--offset --dim 3 3 3 2", "--spike 1", "--spike 0", "--spike 2 --abs", "--spike 3", "--spike 9", "--abs", "--precision uchar", "--precision SHORT --gstd 50", "--precision int --gstd 50", "--precision float", "--ctab lut.txt", "--ctab none.txt", "--sum2 out.txt", "--no-output", "--abs --hsc 1 3 --offset-mid --precision short")),
        f"{G} --spike 1", f"{G} --spike 5", f"{G} --offset", f"{G} --sum2 none/x", "--dim 8 8 8 2 --sum2 out.txt --fwhm 2 --seed 1", f"{G} --o none/out.mgz", "--dim 1 1 1 1 --fwhm 3 --fft --seed 1 --o out.mgz")),
    "surfaces": ("values of a surface's vertices", lines("--curv s1 lh --seed 4 --o out.curv", "--curv s1 lh --seed 4 --o ./out.curv --pdf z", "--curv s2 lh --seed 4 --o out.curv", "--curv s1 lh --seed 4 --no-output --o x", "--curv s1 lh --seed 4 --fwhm 5 --o out.curv")),
    "residuals": ("noise like a series' residuals", lines("--hsynth res.mgz mask.mgz 0 out.mgz", "--hsynth res.mgz mask.mgz 1 out.mgz", "--hsynth none.mgz mask.mgz 0 out.mgz", "--hsynth res.mgz none.mgz 0 out.mgz", "--hsynth res.mgz mask.mgz 0 none/out.mgz")),
}  # fmt: skip


def hide(text: str) -> str:
    """The clock's seeds hidden."""
    return re.sub(r"(?m)^seed 1[789]\d{8}$", "seed *", text)


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    grid = one("--dim 5 4 3 2", "--dim 7 6 1 1", "--template t.mgz", "--template four.mgz", "--template cube.mgz", "--template int.mgz")  # fmt: skip
    more = [f"--fwhm {one('1.5', '3', '6')}", f"--fwhm {one('1.5', '3')} --rescale", "--hsc 0.5 2", "--abs", f"--precision {one('uchar', 'short', 'int', 'float')}", f"--spike {rng.integers(0, 3)}", "--gmean 5 --gstd 2", f"--dof {rng.integers(3, 30)}", f"--dof-num {rng.integers(3, 9)} --dof-den {rng.integers(5, 30)}", f"--nframes {rng.integers(1, 5)}",
            "--res 2 1 1.5 3", "--val-a 4 --val-b -1", f"--radius {rng.uniform(0, 5):.2f}", "--tr 3", "--c_ras 1 2 3"]  # fmt: skip
    if "template" in grid:
        more += [
            "--offset",
            "--offset-mid",
            "--vox-size 2 2 2 1",
            f"--dim {rng.integers(1, 9)} 5 4 2",
        ]
    chosen = rng.choice(len(more), rng.integers(0, 5), replace=False)
    name = one(*DRAWN[:16], "grid", "checker")
    out = one("out.mgz", "out.mgh", "out.nii.gz")
    return lines(f"{grid} --seed {rng.integers(1, 10**6)} --pdf {name} {' '.join(more[k] for k in chosen)} --o {out}")[0]  # fmt: skip


#: FS-2007: FreeSurfer reads outside a volume whose sizes are different powers of 2. A distribution without a mean or a deviation: the sign of a NaN is not compared.
LINES = Lines(PROGRAM, fill, GROUPS, {"smoke": (25, 1), "standard": (400, 2)}, draw, {"mask": hide, "memory": ("FS-2007", "FS-2003", "FS-2004", "FS-2009", "FS-2519")})  # fmt: skip


def opened(made: Callable[[Path], None]) -> contextlib.AbstractContextManager[Kept]:
    return subject(made, (), hide)


#: Smoothing through the Fourier transform: FreeSurfer's bits are those of its own transform in single precision, so the values are compared.
FOURIER = ("--template cube.mgz --fwhm 3", "--template t.mgz --fwhm 4", "--template four.mgz --fwhm 5 --pdf z", "--dim 16 16 16 2 --fwhm 2.5", "--dim 5 3 2 1 --fwhm 3", "--dim 8 8 8 1 --pdf delta --fwhm 3", "--template cube.mgz --fwhm 3 --rescale --pdf t")  # fmt: skip


def floats(b: bytes) -> np.ndarray:
    n = int(np.prod(struct.unpack(">4i", b[4:20])))
    return np.frombuffer(b, ">f4", n, 284).astype(float)


def run_fourier(checks: CheckList) -> None:
    with folder(fill) as at:
        for line in FOURIER:
            r = run(PROGRAM, f"{line} --fft --seed 3 --o out.mgz", at)
            same = r.reproduce[0] == r.theirs[0] and r.default[0][0] == 0
            a, b = (floats(x[1]["out.mgz"]) for x in (r.reproduce, r.theirs))
            worst = float(np.abs(a - b).max() / np.abs(b).max())
            checks(f"--fft {line}: the same lines, the values", same and worst < 2e-5, metric="largest difference", value=worst, threshold=2e-5)  # fmt: skip
            checks(f"--fft {line}: the default names FS-2006", any("FS-2006" in n for n in r.named))  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return [*LINES.cases(tier), Case("fourier", "lines", "smoothing through the Fourier transform", ("fourier", ""))]  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.id == "fourier":
        run_fourier(checks)
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every distribution, option, message and failure of the specification) and drawn ones, each with a seed: the volume, every byte. "
        "Smoothing with `--fft`, whose bits are those of FreeSurfer's own transform in single precision: every value, to 2 hundred-thousandths of the largest."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_volsynth: the clean room",
        tool="larmorx freesurfer mri_volsynth (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's mri_volsynth, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
            ("`--fft` with `reproduce`", "the same lines; every value within 2e-5 of the largest"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_volsynth.md` and runs of FreeSurfer's program. A seed that the clock gives is hidden. `--debug` is written from the specification and compared with nothing: FreeSurfer's program is never run with it.",
        highlights=highlights,
    )  # fmt: skip
