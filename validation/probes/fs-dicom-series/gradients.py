# SPDX-License-Identifier: Apache-2.0
"""Whether the gradient directions a program gives for a DICOM series are along the axes it names.

    python -P validation/probes/fs-dicom-series/gradients.py [--data FOLDER ...] [--official]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

The truth is in the files: a volume's direction in the scanner's axes (0018,9089) and the image's axes
(0020,0037). For each series of single-frame files that tell both, ``mri_convert`` writes the volume with
its gradient tables (``<name>.voxel_space.bvecs`` or ``<name>.scanner_space.bvecs``); each direction, taken
into the scanner's axes as the table's name says (by the volume's own direction cosines), is compared with
every file's, up to its sign. Prints, per series, the table's space and the largest angle in degrees to
the nearest direction of the files."""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from check import FS_HOME, PORT, freesurfer_env, workspace


def element(data: bytes, group: int, number: int, kind: bytes) -> bytes | None:
    """The first value of an element in a file of explicit little-endian elements."""
    at = data.find(struct.pack("<HH", group, number) + kind)
    if at < 0:
        return None
    size = struct.unpack("<H", data[at + 6 : at + 8])[0]
    return data[at + 8 : at + 8 + size]


def told(folder: Path) -> dict[int, dict]:
    """Per series number: a file, the maker and the directions its files tell (right, front, up)."""
    out: dict[int, dict] = {}
    for path in sorted(p for p in folder.iterdir() if p.is_file()):
        with path.open("rb") as f:
            data = f.read(400_000)
        number = element(data, 0x0020, 0x0011, b"IS")
        if data[128:132] != b"DICM" or not number:
            continue
        maker = element(data, 0x0008, 0x0070, b"LO") or b""
        its = out.setdefault(
            int(number), {"file": path, "maker": maker.decode().strip(), "v": set()}
        )
        v = element(data, 0x0018, 0x9089, b"FD")
        if v is not None and len(v) == 24:
            x, y, z = struct.unpack("<3d", v)
            if x * x + y * y + z * z > 0.25:
                its["v"].add((-x, -y, z))
    return {k: v for k, v in out.items() if len(v["v"]) > 1}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument("--official", action="store_true", help="FreeSurfer's own program")
    ap.add_argument("--port", type=Path, default=PORT)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--json", type=Path)
    args = ap.parse_args()
    qa = workspace() / "oracles" / "inputs" / "dcm2niix" / "qa"
    tops = args.data or sorted(p for p in qa.iterdir() if p.is_dir())
    wrong = series = 0
    rows = []
    for top in tops:
        for folder in [top, *sorted(p for p in top.rglob("*") if p.is_dir())]:
            for number, its in told(folder).items():
                with tempfile.TemporaryDirectory(dir=args.scratch) as at:
                    program = [str(args.port.resolve()), "--n-threads", "1", "freesurfer"]
                    env = {"PATH": "/usr/bin:/bin", "FS_DISABLE_LANG": "1", **freesurfer_env()}
                    program += ["mri_convert"]
                    if args.official:
                        program = [str(workspace() / FS_HOME / "bin" / "mri_convert")]
                    subprocess.run(
                        [*program, str(its["file"]), "o.mgz"],
                        cwd=at,
                        env=env,
                        capture_output=True,
                        check=False,
                    )
                    tables = sorted(Path(at).glob("*.bvecs"))
                    if not tables:
                        continue
                    b = np.atleast_2d(np.loadtxt(tables[0]))
                    axes = nib.load(Path(at) / "o.mgz").header["Mdc"].T
                space = "scanner" if ".scanner_space." in tables[0].name else "voxel"
                b = b[np.linalg.norm(b, axis=1) > 0.5]
                given = b if space == "scanner" else b @ axes.T
                truth = np.array(sorted(its["v"]))
                truth /= np.linalg.norm(truth, axis=1)[:, None]
                cosine = np.abs(given @ truth.T) / np.linalg.norm(given, axis=1)[:, None]
                angle = float(np.degrees(np.arccos(np.clip(cosine.max(axis=1), 0, 1))).max())
                wrong += angle > 1
                series += 1
                name = folder.relative_to(qa) if qa in folder.parents else folder
                rows.append([str(name), its["maker"], space, len(b), round(angle, 2)])
                print(f"{its['maker']:22.22s} {space:8s} {len(b):4d} {angle:7.2f} {name} {number}")
    print(f"series with a direction more than 1 degree off: {wrong}")
    if args.json:
        args.json.write_text(
            json.dumps({"series": series, "off": wrong, "by": rows}, indent=1) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
