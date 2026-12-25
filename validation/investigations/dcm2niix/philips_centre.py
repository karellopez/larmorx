#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Which voxel Philips' "offcentre" names: the middle of the image, or the one half a voxel beyond it.

Philips tells where an image lies by its centre: `Off Centre midslice` and `image offcentre` in a PAR
file, private elements in DICOM. DICOM files also tell the centre of their first voxel (Image Position
Patient, defined by the standard). Both together say which voxel the scanner's software means:

    python -P philips_centre.py <folder> [<folder> ...]           # DICOM files, by the scanner's release
    python -P philips_centre.py --par <nitest-balls1's folder>    # one scan as PAR/REC, DICOM and NIfTI

It needs pydicom (`pip install --target <folder> pydicom`, `PYTHONPATH=<folder>`) and nibabel. Public
data: dcm_qa_philips (fetch_dcm_qa.py), GDCM's test data (github.com/malaterre/gdcmData, 9b38ac7a),
nitest-balls1 (github.com/yarikoptic/nitest-balls1, 2cd07d86, PDDL), nibabel's `philips_mprage.dcm.gz`.
"""

import argparse
import warnings
from collections import defaultdict
from pathlib import Path

import numpy as np
import pydicom

STACK, IMAGE = (0x7A, 0x78, 0x79), (0x0A, 0x08, 0x09)  # RL, AP, FH in Philips' private group 2005
FLAT = 0.01  # mm: further out of the slice's plane the centre is not this slice's


def private(data, found: dict) -> None:
    for e in data:
        if e.tag.group == 0x2005 and e.tag.elem >= 0x1000 and e.VR in ("FL", "FD", "DS"):
            value = e.value if np.isscalar(e.value) else (e.value or [None])[0]
            if (e.tag.elem & 0xFF) in STACK + IMAGE and value is not None:
                found.setdefault(e.tag.elem & 0xFF, float(value))  # the first block's
        if e.VR == "SQ":
            for item in e.value[:1]:
                private(item, found)


def beyond(position, directions, spacing, centre, size) -> tuple[np.ndarray, float]:
    """The centre's voxel less the middle voxel (columns, rows), and how far it is from the plane."""
    way = np.array(directions, float)
    r = np.stack([way[:3] * float(spacing[1]), way[3:] * float(spacing[0])], 1)
    step = np.array(centre, float) - np.array(position, float)
    voxel = np.linalg.lstsq(r, step, rcond=None)[0]
    return voxel - (np.array(size) - 1) / 2, float(np.linalg.norm(r @ voxel - step))


def geometry(d):
    """(position, directions, spacing, private elements) of the first frame; None where not told."""
    if "PerFrameFunctionalGroupsSequence" not in d:
        found: dict = {}
        private(d, found)
        return d.ImagePositionPatient, d.ImageOrientationPatient, d.PixelSpacing, found
    frame, found = d.PerFrameFunctionalGroupsSequence[0], {}
    private(frame, found)
    private(d, found)
    return (
        frame.PlanePositionSequence[0].ImagePositionPatient,
        frame.PlaneOrientationSequence[0].ImageOrientationPatient,
        frame.PixelMeasuresSequence[0].PixelSpacing,
        found,
    )


def dicoms(folders: list[Path]) -> None:
    seen = defaultdict(list)
    for folder in folders:
        for f in folder.rglob("*"):
            if ".git" in f.parts or not f.is_file() or f.suffix in (".json", ".gz", ".nii", ".md"):
                continue
            try:
                d = pydicom.dcmread(f, stop_before_pixels=True)
                if "hilips" not in str(d.get("Manufacturer", "")):
                    continue
                position, directions, spacing, found = geometry(d)
            except Exception:  # not DICOM, or without a place
                continue
            size = (d.Columns, d.Rows)
            several = "PerFrameFunctionalGroupsSequence" in d
            for what, keys in (("the image's", IMAGE), ("the stack's", STACK)):
                if not all(k in found for k in keys):
                    continue
                off, out = beyond(position, directions, spacing, [found[k] for k in keys], size)
                if out > FLAT and what == "the image's":
                    continue
                if what == "the stack's" and not several:
                    continue
                versions = d.get("SoftwareVersions", "?")
                version = versions if isinstance(versions, str) else versions[0]
                seen[(version, what)].append(off)
    print(
        "release | whose centre | files | voxels beyond the middle one (columns, rows): least, most"
    )
    for (version, what), off in sorted(seen.items()):
        off = np.round(np.array(off), 3) + 0.0
        print(f"{version} | {what} | {len(off)} | {off.min(0).tolist()} {off.max(0).tolist()}")


def par(folder: Path) -> None:
    import nibabel as nib

    print(
        "scan | the first voxel in nibabel's voxels of the PAR file: the DICOM's | Philips' NIfTI's"
    )
    for p in sorted((folder / "PARREC").glob("*.PAR")):
        dcm = folder / "DICOM" / f"{p.stem}.dcm"
        if not dcm.exists():
            continue
        back = np.linalg.inv(nib.load(p, strict_sort=True, scaling="fp").affine)
        d = pydicom.dcmread(dcm, stop_before_pixels=True)
        at = []
        for frame in d.PerFrameFunctionalGroupsSequence:
            x, y, z = map(float, frame.PlanePositionSequence[0].ImagePositionPatient)
            at.append((back @ [-x, -y, z, 1])[:3])
        first = min(at, key=lambda v: abs(v[2]))
        nii = folder / "NIFTI" / f"{p.stem}.nii.gz"
        theirs = (back @ nib.load(nii).affine[:, 3])[:3].round(3).tolist() if nii.exists() else "-"
        print(f"{p.stem} | {(first.round(3) + 0.0).tolist()} | {theirs}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folders", nargs="+", type=Path)
    parser.add_argument("--par", action="store_true", help="a folder with PARREC, DICOM and NIFTI")
    args = parser.parse_args()
    warnings.filterwarnings("ignore")
    if args.par:
        for folder in args.folders:
            par(folder)
    else:
        dicoms(args.folders)


if __name__ == "__main__":
    main()
