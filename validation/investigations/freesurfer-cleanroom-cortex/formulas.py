# SPDX-License-Identifier: Apache-2.0
"""`tkregister2_cmdl`'s registrations by default (every defect corrected) beside the specification's formulas (`specs/tkregister2_cmdl.md`
§4 to §6), computed here in double precision: the largest movement of a point of the target volume, in mm.

``PYTHONPATH=python:validation/src python -P formulas.py``: every source on three kinds of targets, `--reg`, `--ltaout`, `--xfmout`, `--fslregout`.
"""

import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.parity import freesurfer_tkregister2 as suite
from larmorx_validation.parity.freesurfer_file_names import larmorx

inv = np.linalg.inv


def volume(name: Path) -> tuple[np.ndarray, np.ndarray, np.ndarray, np.ndarray]:
    """A volume's scanner matrix, tkregister's, its voxel sizes on the diagonal and FSL's (the first axis turned over for NIfTI and a
    positive determinant)."""
    v = nib.load(name)
    t, (w, h, d) = v.affine, v.shape[:3]
    x, y, z = np.linalg.norm(t[:3, :3], axis=0)
    k = np.array([[-x, 0, 0, w * x / 2], [0, 0, z, -d * z / 2], [0, -y, 0, h * y / 2], [0, 0, 0, 1]])  # fmt: skip
    s = np.diag([x, y, z, 1.0])
    if np.linalg.det(t) > 0:
        s = s @ np.array([[-1.0, 0, 0, w - 1], [0, 1, 0, 0], [0, 0, 1, 0], [0, 0, 0, 1]])
    return t, k, np.diag([x, y, z, 1.0]), s


def rows(text: str) -> np.ndarray:
    m = np.eye(4)
    found = [[float(w) for w in x.rstrip(";").split()] for x in text.splitlines()]
    m[: len(found)] = found
    return m


def register(name: Path) -> np.ndarray:
    return rows("\n".join(name.read_text().splitlines()[4:8]))


def array(name: Path) -> np.ndarray:
    lines = name.read_text().splitlines()
    at = lines.index("1 4 4")
    return rows("\n".join(lines[at + 1 : at + 5]))


def moved(a: np.ndarray, b: np.ndarray, corners: np.ndarray) -> float:
    return float(np.linalg.norm(((a - b) @ corners)[:3], axis=0).max())


def main() -> int:
    worst = 0.0
    with tempfile.TemporaryDirectory() as folder:
        at = Path(folder)
        suite.fill(at)
        xfm = rows("\n".join((at / "to.xfm").read_text().splitlines()[5:8]))
        given, v2v = rows((at / "matrix").read_text()), np.loadtxt(at / "v2v")
        ti, ki, *_ = volume(at / "whole.nii")
        for target, words in (("s1/mri/orig.mgz", "--s s1"), ("s2/mri/orig.mgz", "--s s2"), ("s3/mri/orig.mgz", "--s s3"), ("plus.nii.gz", "--targ plus.nii.gz")):  # fmt: skip
            for moving in ("mov.mgz", "plus.nii.gz"):
                (tt, kt, _, st), (tm, km, _, sm) = volume(at / target), volume(at / moving)
                header = lambda d, km=km, tm=tm, tt=tt, kt=kt: km @ inv(tm) @ inv(d) @ tt @ inv(kt)  # noqa: E731
                sources = {
                    "--regheader": header(np.eye(4)), "--xfm to.xfm": header(xfm), "--ixfm to.xfm": header(inv(xfm)), "--fsl matrix": km @ inv(sm) @ inv(given) @ st @ inv(kt),
                    "--vox2vox v2v": km @ v2v @ inv(kt), "--int whole.nii round.dat": km @ inv(tm) @ ti @ inv(ki) @ register(at / "round.dat"), "--reg round.dat": register(at / "round.dat"),
                }  # fmt: skip
                shape = np.array(nib.load(at / target).shape[:3])
                corners = kt @ np.array([[i, j, k, 1] for i in (0, shape[0]) for j in (0, shape[1]) for k in (0, shape[2])]).T  # fmt: skip
                for source, r in sources.items():
                    out = "" if source.startswith("--reg ") else "--reg out.dat "
                    line = f"--mov {moving} {words} {source} {out}--ltaout out.lta --xfmout out.xfm --fslregout out.mat"
                    kept = (at / "round.dat").read_text()
                    env = {"SUBJECTS_DIR": ".", "FREESURFER_HOME": "fs", "FSLOUTPUTTYPE": "NIFTI_GZ"}  # fmt: skip
                    (code, *_), _ = larmorx(suite.PROGRAM, line.split(), at, env, "fix")
                    assert code == 0, line
                    found = {
                        "register.dat": (register(at / (out.split() or [0, "round.dat"])[1]), r),
                        "lta": (km @ inv(array(at / "out.lta")) @ inv(kt), r),
                        "xfm": (header(rows("\n".join((at / "out.xfm").read_text().splitlines()[5:8]))), r),
                        "fsl": (km @ inv(sm) @ inv(np.loadtxt(at / "out.mat")) @ st @ inv(kt), r),
                    }  # fmt: skip
                    (at / "round.dat").write_text(kept)
                    far = {k: moved(a, b, corners) for k, (a, b) in found.items()}
                    worst = max(worst, *far.values())
                    bad = {k: round(v, 5) for k, v in far.items() if v > 1e-3}
                    if bad:
                        print(target, moving, source, bad)
    print(f"FORMULAS-DONE: the largest movement {worst:.6f} mm")
    return int(worst > 1e-3)


if __name__ == "__main__":
    raise SystemExit(main())
