# SPDX-License-Identifier: Apache-2.0
"""``lx.dcm2niix`` against the command ``larmorx dcm2niix`` on whole folders: the images in memory are those of
the command's files as ``lx.load`` (and nibabel) reads them, the gradients those of its ``.bval`` and ``.bvec``
files, the sidecars its ``.json`` files; and the function's own files are the command's, byte for byte.

    python -P check_python.py --scratch <folder> --data <folder of DICOM folders> ... [--jobs 3]
"""

from __future__ import annotations

import argparse
import json
import shutil
import tempfile
import warnings
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import nibabel as nib
import numpy as np

import larmorx as lx
from larmorx import _core

NAME = "%s_%d_%z"
SETS = [
    ([], {}),
    (["-x", "y", "-l", "y", "-p", "n"], {"crop": True, "range16": "stretched", "philips_precise": False}),
    (["-m", "y", "-y", "n", "-ba", "n"], {"stack": "always", "turn_rows": False, "anonymous": False}),
]  # fmt: skip


def same(a: np.ndarray, b: np.ndarray) -> bool:
    return a.dtype == b.dtype and a.shape == b.shape and np.array_equal(a, b, equal_nan=True)


def one(folder: Path, args: list[str], options: dict, mode: str, scratch: Path) -> tuple[int, list[str]]:
    """The images compared, and what differs."""
    wrong: list[str] = []
    with tempfile.TemporaryDirectory(dir=scratch) as tmp:
        theirs, ours = Path(tmp, "command"), Path(tmp, "function")
        theirs.mkdir()
        ours.mkdir()
        call = ["larmorx", "--n-threads", "1", "--upstream-defects", mode, "dcm2niix", "-g", "i"]
        status, _, _ = _core.cli_main([*call, "-f", NAME, *args, "-o", str(theirs), str(folder)])
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            keep = {"name": NAME, "upstream_defects": mode, **options}
            try:
                files = lx.dcm2niix(folder, ours, **keep)
                memory = lx.dcm2niix(folder, **keep)
            except lx.dicom.DicomError as e:
                made = list(theirs.iterdir())
                return 0, [f"refused ({e.status}, the command {status}, {len(made)} files)"] if (
                    e.status != status or any(p.suffix == ".nii" for p in made)
                ) else []
        if files.status != status or memory.status != status:
            wrong.append(f"status {files.status} {memory.status}, the command {status}")
        a = {p.relative_to(theirs): p.read_bytes() for p in theirs.rglob("*") if p.is_file()}
        b = {p.relative_to(ours): p.read_bytes() for p in ours.rglob("*") if p.is_file()}
        if a != b:
            wrong.append(f"files {sorted(map(str, set(a) ^ set(b)))[:4]}")
        n = 0
        seen = set()
        for f, m in zip(files, memory, strict=True):
            images = [("", f.path, m.image)] if f.path else []
            images += [(k, f.others[k], m.others.get(k)) for k in f.others]
            for ending, path, image in images:
                n += 1
                seen.add(path)
                where = f"{m.name}{ending}"
                if image is None or Path(ours, where + ".nii") != path:
                    wrong.append(f"{where}: {path}")
                    continue
                other = nib.load(path)
                data = np.asanyarray(other.dataobj)
                if data.dtype.fields:
                    data = np.stack([data[c] for c in "RGB"], axis=-1)
                elif not same(lx.load(path).data, image.data):
                    wrong.append(f"{where}: lx.load")
                elif repr(lx.load(path).header) != repr(image.header):  # (numbers that are none)
                    wrong.append(f"{where}: the header")
                if not same(data, image.data) or not np.array_equal(other.affine, image.affine):
                    wrong.append(f"{where}: nibabel")
            text = Path(ours, m.name + ".json").read_text("utf-8", "replace")
            if (f.sidecar_text, m.sidecar_text) != (text, text):
                wrong.append(f"{m.name}: the sidecar's text")
            if mode == "fix" and not (m.sidecar == f.sidecar == json.loads(text)):
                wrong.append(f"{m.name}: the sidecar")
            tables = Path(ours, m.name + ".bval")
            if (m.gradients is not None) != tables.is_file():
                wrong.append(f"{m.name}: gradients")
            elif m.gradients is not None:
                bvals = np.loadtxt(tables, ndmin=1)
                if not np.allclose(bvals, m.gradients.bvals, rtol=1e-5, atol=1e-5):
                    wrong.append(f"{m.name}: b-values")
                kind = ".mvec" if m.gradients.from_matrix else ".bvec"
                if m.gradients.bvecs is not None:
                    bvecs = np.loadtxt(Path(ours, m.name + kind), ndmin=2).T
                    if not np.allclose(bvecs, m.gradients.bvecs, rtol=1e-5, atol=1e-5):
                        wrong.append(f"{m.name}: directions")
            if not all(p.is_file() for p in m.files) or not m.files:
                wrong.append(f"{m.name}: its files")
        if lost := {p for p in ours.rglob("*.nii")} - seen:
            wrong.append(f"not told: {sorted(lost)[:3]}")
        return n, wrong


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--scratch", type=Path, required=True)
    p.add_argument("--data", type=Path, nargs="+", required=True)
    p.add_argument("--jobs", type=int, default=3)
    args = p.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    work = [
        (folder, *options, mode, args.scratch)
        for folder in args.data
        for options in SETS
        for mode in ("fix", "reproduce")
    ]
    images = bad = 0
    with ProcessPoolExecutor(args.jobs) as pool:
        for job, (n, wrong) in zip(work, pool.map(one, *zip(*work, strict=True)), strict=True):
            images += n
            bad += bool(wrong)
            for line in wrong[:4]:
                print(job[0].name, job[1], job[3], line)
    print(f"runs {len(work)}, images {images}, runs with a difference {bad}")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
