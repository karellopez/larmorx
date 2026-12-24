# SPDX-License-Identifier: Apache-2.0
"""Time of ``mri_convert``'s calls in recon-all and fMRIPrep, and of its slowest options, on a recorded head's
volumes, reading and writing included: by the clock and of the processor, FreeSurfer's one run and the median of
larmorx's three, into ``results/convert-time.json`` (the record of the suite ``freesurfer-convert`` reads it).
FreeSurfer's program works on one thread; larmorx's is timed on 1, 4 and 8. Each output is compared with
FreeSurfer's. Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/convert_time.py <mri folder> <larmorx>
"""

from __future__ import annotations

import gzip
import json
import os
import statistics
import struct
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results" / "convert-time.json"
#: What is timed, and the calls (``{o}``: the output).
CALLS = {
    "conformed (recon-all's orig.mgz)": "rawavg.mgz {o}.mgz --conform",
    "to NIfTI (fMRIPrep)": "T1.mgz {o}.nii.gz",
    "onto another grid, nearest": "aseg.mgz {o}.mgz -rl rawavg.mgz -rt nearest",
    "onto another grid": "nu.mgz {o}.mgz -rl rawavg.mgz",
    "to Talairach space": "nu.mgz {o}.mgz -at transforms/talairach.lta",
    "cubic B-spline": "nu.mgz {o}.mgz -rl rawavg.mgz -rt cubic",
    "smoothed by 3 mm": "nu.mgz {o}.mgz --fwhm 3",
    "labels eroded": "aseg.mgz {o}.mgz --erode-seg 1",
    "twice as many voxels an axis": "nu.mgz {o}.mgz --upsample 2",
    "as text": "nu.mgz {o}.txt --ascii",
}


def voxels(path: Path) -> bytes:
    """A file's content but what names the program and the hour (an MGZ volume's tail)."""
    whole = path.read_bytes()
    whole = gzip.decompress(whole) if whole[:2] == b"\x1f\x8b" else whole
    if path.suffix == ".gz":
        # (NIfTI: the voxels' place depends on the length of the call kept before them)
        return whole[:108] + whole[int(struct.unpack_from("<f", whole, 108)[0]) :]
    if path.suffix != ".mgz":
        return whole
    sizes = [int.from_bytes(whole[k : k + 4], "big") for k in range(4, 24, 4)]
    width = {0: 1, 1: 4, 3: 4, 4: 2, 10: 2}[sizes[4]]
    return undated(whole)[: 284 + width * sizes[0] * sizes[1] * sizes[2] * sizes[3]]


def main() -> int:
    mri, larmorx = Path(sys.argv[1]).resolve(), sys.argv[2]
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    rows = {}
    with tempfile.TemporaryDirectory() as folder:
        for what, line in CALLS.items():

            def words(name: str, line: str = line) -> list[str]:
                line = line.format(o=f"{folder}/{name}")
                return [str(mri / w) if (mri / w).is_file() else w for w in line.split()]

            env["OMP_NUM_THREADS"] = "1"
            theirs = one(["mri_convert", *words("theirs")], env)
            made = next(Path(folder).glob("theirs*"))
            by = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                runs = []
                for _ in range(3):
                    runs.append(one([larmorx, "freesurfer", "mri_convert", *words("ours")], env))
                ours = made.with_name(made.name.replace("theirs", "ours"))
                if voxels(ours) != voxels(made):
                    print(f"{line}: another output than FreeSurfer's on {threads} threads")
                    return 1
                by[str(threads)] = [statistics.median(r[k] for r in runs) for k in (0, 1)]
            rows[what] = {"call": f"mri_convert {line.format(o='out')}", "freesurfer": theirs, "larmorx": by}  # fmt: skip
            print(what, rows[what], flush=True)
            for path in Path(folder).iterdir():
                path.unlink()
    RESULTS.write_text(json.dumps({"load": os.getloadavg()[0], "calls": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
