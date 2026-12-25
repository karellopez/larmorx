# SPDX-License-Identifier: Apache-2.0
"""Time of the calls of ``mri_convert`` or ``mri_vol2vol`` in recon-all and fMRIPrep, and of their slowest options,
on a recorded head's volumes, reading and writing included: by the clock and of the processor, FreeSurfer's one run
and the median of larmorx's three, into ``results/convert-time.json`` or ``results/vol2vol-time.json``.
FreeSurfer's program works on one thread; larmorx's is timed on 1, 4 and 8. Each output is compared with
FreeSurfer's. Everything is written into a temporary folder.

    python -P validation/investigations/freesurfer-cleanroom-volumes/convert_time.py <mri folder> <larmorx> [mri_vol2vol]
"""

from __future__ import annotations

import gzip
import json
import os
import re
import statistics
import struct
import sys
import tempfile
from pathlib import Path

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import undated

sys.path.insert(0, str(Path(__file__).resolve().parent))
from writers_time import one

RESULTS = Path(__file__).resolve().parent / "results"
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
#: Those of ``mri_vol2vol``; a call whose files a head does not have is left out.
OTHERS = {
    "labels on the first image (fMRIPrep)": "--mov aseg.mgz --targ rawavg.mgz --lta-inv rawavg2orig.lta --interp nearest --o {o}.nii.gz",
    "onto another grid": "--mov nu.mgz --targ rawavg.mgz --regheader --o {o}.mgz",
    "onto a finer grid": "--mov rawavg.mgz --targ nu.mgz --regheader --o {o}.mgz",
    "without compression": "--mov rawavg.mgz --targ nu.mgz --regheader --o {o}.mgh",
    "cubic B-spline": "--mov nu.mgz --targ rawavg.mgz --regheader --cubic --o {o}.mgz",
    "a fill": "--mov rawavg.mgz --targ nu.mgz --regheader --fill-average --o {o}.mgz",
    "a morph": "--gcam norm.mgz 0 transforms/talairach.m3z 0 0 1 {o}.mgz",
    "a morph's inverse": "--mov orig.mgz --targ norm.mgz --m3z transforms/talairach.m3z --noDefM3zPath --inv-morph --o {o}.mgz",
}  # fmt: skip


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
    other = sys.argv[3:] == ["mri_vol2vol"]
    program, calls = ("mri_vol2vol", OTHERS) if other else ("mri_convert", CALLS)
    results = RESULTS / ("vol2vol-time.json" if other else "convert-time.json")
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", **home}  # fmt: skip
    rows = {}
    with tempfile.TemporaryDirectory() as folder:
        env["SUBJECTS_DIR"] = folder
        for what, line in calls.items():
            files = [w for w in line.split() if re.search(r"\.(mgz|lta|m3z)$", w)]
            if not all((mri / w).is_file() for w in files if "{o}" not in w):
                continue

            def words(name: str, line: str = line) -> list[str]:
                line = line.format(o=f"{folder}/{name}")
                return [str(mri / w) if (mri / w).is_file() else w for w in line.split()]

            env["OMP_NUM_THREADS"] = "1"
            theirs = one([program, *words("theirs")], env)
            made = next(Path(folder).glob("theirs*"))
            by = {}
            for threads in (1, 4, 8):
                env["OMP_NUM_THREADS"] = str(threads)
                runs = []
                for _ in range(3):
                    runs.append(one([larmorx, "freesurfer", program, *words("ours")], env))
                ours = made.with_name(made.name.replace("theirs", "ours"))
                if voxels(ours) != voxels(made):
                    print(f"{line}: another output than FreeSurfer's on {threads} threads")
                    return 1
                by[str(threads)] = [statistics.median(r[k] for r in runs) for k in (0, 1)]
            rows[what] = {"call": f"{program} {line.format(o='out')}", "freesurfer": theirs, "larmorx": by}  # fmt: skip
            print(what, rows[what], flush=True)
            for path in Path(folder).iterdir():
                path.unlink()
    results.write_text(json.dumps({"load": os.getloadavg()[0], "calls": rows}, indent=1) + "\n", encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
