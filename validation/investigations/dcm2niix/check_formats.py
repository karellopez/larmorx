# SPDX-License-Identifier: Apache-2.0
"""Whether the images in the other formats (NRRD, MGH, JNIfTI) are the NIfTI ones, for readers that others wrote.

    pip install --target READERS jdata bjdata pynrrd      # beside nibabel and SimpleITK
    PYTHONPATH=READERS python -P validation/investigations/dcm2niix/check_formats.py [--data FOLDER ...]

Every folder is converted by larmorx into NIfTI (read by nibabel) and into each other format, compressed and
not: NRRD is read by ITK (SimpleITK) and, for the gradients, by pynrrd; MGH by nibabel; JNIfTI by the
format's authors' own jdata and bjdata. Compared: every value with its scale, the place of the image in the
scanner, and for diffusion series each volume's direction in the scanner against the one FSL's tables
give (whose rule this script applies by itself). ``--program`` does the same with the images dcm2niix makes:
which of its files a reader refuses or takes for something else.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import os
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

WORKTREE = Path(__file__).resolve().parents[3]
WORKSPACE = Path(os.environ.get("LARMORX_WORKSPACE", WORKTREE.parent))
FORMATS = {"y": [".nrrd", ".nhdr"], "o": [".mgh", ".mgz"], "j": [".jnii"] * 2, "b": [".bnii"] * 2}


def values(image: nib.Nifti1Image) -> np.ndarray:
    data = np.asanyarray(image.dataobj)
    if data.dtype.fields:  # colours: a last axis of 3
        data = np.stack([data[c] for c in "RGB"], axis=-1)
    return np.asarray(data, float)


def directions(affine: np.ndarray, base: Path) -> np.ndarray | None:
    """Each volume's b-value and direction in the scanner (right, front, up), as FSL's tables tell them: along
    the image's axes, the first turned round where these are right-handed."""
    if not (Path(f"{base}.bval").exists() and Path(f"{base}.bvec").exists()):
        return None
    b, v = (np.loadtxt(f"{base}.{k}", ndmin=2) for k in ("bval", "bvec"))
    axes = affine[:3, :3] / np.linalg.norm(affine[:3, :3], axis=0)
    if np.linalg.det(axes) > 0:
        axes[:, 0] *= -1
    return np.column_stack([b[0], (axes @ v).T])


def nrrd(path: Path) -> tuple:
    import nrrd as reader
    import SimpleITK as sitk

    image = sitk.ReadImage(str(path))
    data = sitk.GetArrayFromImage(image)
    header = reader.read_header(str(path))
    if image.GetNumberOfComponentsPerPixel() > 1:  # colours, or volumes
        data = data.transpose(*range(data.ndim - 1)[::-1], data.ndim - 1)
    else:
        data = data.T
    size, n = np.array(image.GetSpacing()[:3]), image.GetDimension()
    turn = np.array(image.GetDirection()).reshape(n, n)[:3, :3]
    affine = np.eye(4)
    affine[:3, :3] = np.diag([-1, -1, 1]) @ turn @ np.diag(size)  # ITK's axes: left, back, up
    affine[:3, 3] = np.diag([-1, -1, 1]) @ np.array(image.GetOrigin()[:3])
    table = None
    if header.get("modality") == "DWMRI":
        frame = np.array(header["measurement frame"]).T
        most = float(header["DWMRI_b-value"])
        rows = []
        for k in sorted(k for k in header if k.startswith("DWMRI_gradient_")):
            text = header[k]
            if text.startswith("isotropic"):
                own = float(text.split("=")[1]) if "=" in text else most
                rows.append([own, 0, 0, 0])
                continue
            g = np.array([float(x) for x in text.split()])
            length = np.linalg.norm(g)
            own = most * length**2
            rows.append([own, *(frame @ (g / length if length else g))])
        table = np.array(rows)
    old = [float(header[k]) for k in ("old min", "old max", "oldmin", "oldmax") if k in header]
    return data, affine, table, old


def jnifti(path: Path) -> tuple:
    import jdata

    its = jdata.load(str(path)) if path.suffix == ".jnii" else jdata.loadb(str(path))
    header = its["NIFTIHeader"]
    data = np.asarray(its["NIFTIData"], float)
    affine = np.vstack([np.array(header["Affine"], float).reshape(3, 4), [0, 0, 0, 1]])
    return data * float(header["ScaleSlope"]) + float(header["ScaleOffset"]), affine, None, []


def read(path: Path) -> tuple:
    if path.suffix in (".nrrd", ".nhdr"):
        return nrrd(path)
    if path.suffix in (".mgh", ".mgz"):
        if path.suffix == ".mgz":
            done = subprocess.run(["gzip", "-t", str(path)], capture_output=True, text=True)
            if done.returncode:
                raise ValueError(f"gzip -t:{done.stderr.rsplit(':', 1)[1].rstrip()}")
        image = nib.load(path)
        data = np.asarray(image.dataobj, float)
        base = Path(str(path)[: -len(path.suffix)])
        return data, image.affine, directions(image.affine, base), []
    data, affine, _, old = jnifti(path)
    base = Path(str(path)[: -len(path.suffix)])

    return data, affine, directions(affine, base), old


def check(path: Path, nifti: Path) -> str:
    """What is wrong with a file, beside the NIfTI image."""
    image = nib.load(nifti)
    want, base = values(image), Path(str(nifti)[:-4])
    try:
        data, affine, table, old = read(path)
    except Exception as e:
        return f"refused: {type(e).__name__}: {str(e).splitlines()[-1][:90] if str(e) else ''}"
    slope = image.dataobj.slope if hasattr(image.dataobj, "slope") else 1
    if old and path.suffix in (".nrrd", ".nhdr"):  # the scale is told apart
        want = (want - image.dataobj.inter) / slope
    data, want = (np.squeeze(v) for v in (data, want))
    if data.shape != want.shape:
        return f"sizes {data.shape} {want.shape}"
    # (An image set straight after a tilt is rounded after its scale was applied, or before.)
    apart = 1 + 1e-4 if "_Tilt" in nifti.name else 1e-4
    if not np.allclose(data, want, rtol=1e-5, atol=apart * abs(slope), equal_nan=True):
        return "values"
    # (nibabel takes another place where the header says that this one is not the scanner's.)
    placed = image.header.get_sform()
    if not np.allclose(affine, placed, atol=2e-3, rtol=1e-4):
        return "place"
    told = directions(placed, base)
    if (
        told is not None and table is None and not told.any()
    ):  # no weighting: tables beside each format
        table = directions(placed, Path(str(path)[: -len(path.suffix)]))
    if (told is None) != (table is None):
        return "gradients missing" if table is None else "gradients of nothing"
    if told is not None:
        if len(told) != len(table):
            return f"gradients {len(table)} of {len(told)}"
        weighted = told[:, 0] > 50
        if not np.allclose(table[weighted, 1:], told[weighted, 1:], atol=0.01):
            return "gradients' directions"
        if not np.allclose(table[weighted, 0], told[weighted, 0], rtol=0.01, atol=1):
            return "b-values"
    return ""


def one(folder: Path, args: argparse.Namespace) -> list[tuple[str, str, str]]:
    out = []
    with tempfile.TemporaryDirectory(dir=args.scratch) as name:
        at = Path(name)
        program = str(args.oracle / "bin/dcm2niix") if args.program else str(args.port)
        given = ["-f", "%s_%r", *args.options.split(), str(folder)]
        env = dict(os.environ) | {"HOME": name, "OMP_NUM_THREADS": "1"}

        def convert(*more: str) -> Path:
            to = at / "".join(more).replace("-", "")
            to.mkdir()
            subprocess.run([program, *more, "-o", str(to), *given], capture_output=True, env=env)
            return to

        plain = convert("-b", "n", "-z", "n")
        for letter, endings in FORMATS.items():
            for z in "ny":
                made = convert("-b", "n", "-z", z, "-e", letter)
                ending = endings[z == "y"]
                for nifti in sorted(plain.rglob("*.nii")):
                    path = made / (nifti.name[:-4] + ending)
                    kind = f"{ending} {'compressed' if z == 'y' else 'plain'}"
                    colour = nib.load(nifti).get_data_dtype().fields is not None
                    if not path.exists():
                        what = "colour in MGH" if colour and letter == "o" else "not made"
                    else:
                        what = check(path, nifti)
                    out.append((kind, what, f"{folder.name}/{nifti.name}"))
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument("--options", default="")
    ap.add_argument("--program", action="store_true")
    ap.add_argument("--oracle", type=Path, default=WORKSPACE / "oracles/dcm2niix-1.0.20241211")
    ap.add_argument("--port", type=Path, default=WORKTREE / "target/release/examples/convert")
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--show", type=int, default=3)
    args = ap.parse_args()
    qa = WORKSPACE / "oracles/inputs/dcm2niix/qa"
    data = args.data or sorted(p for p in qa.iterdir() if p.is_dir())
    all_of, wrong = collections.Counter(), collections.defaultdict(list)
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for its in pool.map(lambda d: one(d, args), data):
            for kind, what, name in its:
                all_of[kind] += 1
                if what:
                    wrong[kind, what].append(name)
    for kind, n in sorted(all_of.items()):
        bad = {w: names for (k, w), names in wrong.items() if k == kind}
        print(f"{kind}: {n} images, {n - sum(map(len, bad.values()))} as the NIfTI one")
        for what, names in sorted(bad.items(), key=lambda x: -len(x[1])):
            print(f"     {len(names)} {what}: {', '.join(names[: args.show])}")
    return int(bool(wrong) and not args.program)


if __name__ == "__main__":
    sys.exit(main())
