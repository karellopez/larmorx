# SPDX-License-Identifier: Apache-2.0
"""MRIfaridAlignImages: FreeSurfer's (fsfarid, built by build.sh) against the port's
(fs_farid_probe, the example of larmorx-freesurfer-gca) on generated volume pairs (track A relay 76).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions). The inputs are
generated here (quadratic blobs, plain arithmetic) into <workspace>/oracles/inputs/fs-farid/<case>/;
the official probe runs through the oracle-output cache (one thread; FREESURFER_HOME and FS_LICENSE
for MRIread's licence check, no diagnostic level); both standard outputs (the
program's lines and the 16 elements' bits) and exit statuses are compared. Run it inside
scripts/orchestration/boxed.sh.

    python -P validation/probes/fs-farid/check.py <fs_farid_probe> [--only a,b]
"""

import argparse
import json
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "src"))
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

N = 32


def blob(center, k, peak, stretch=(1.0, 1.0, 1.0)):
    """A quadratic blob: peak - k r^2 (r in voxels, each axis divided by its stretch), 0 outside."""
    z, y, x = np.meshgrid(np.arange(N), np.arange(N), np.arange(N), indexing="ij")
    d = [(x - center[0]) / stretch[0], (y - center[1]) / stretch[1], (z - center[2]) / stretch[2]]
    r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
    return np.maximum(peak - k * r2, 0.0)


def save(path, data, dtype):
    # nibabel's MGH holds (x, y, z): the blobs are built (z, y, x)
    vol = np.ascontiguousarray(np.transpose(data, (2, 1, 0))).astype(dtype)
    nib.save(nib.MGHImage(vol, np.diag([1.0, 1.0, 1.0, 1.0])), str(path))


def cases():
    tgt = blob((16, 16, 16), 3.0, 200.0)
    yield "shift", np.rint(0.9 * blob((17.5, 15, 16.5), 3.0, 200.0)), np.rint(tgt), np.uint8
    yield (
        "stretch",
        np.rint(blob((16, 16, 16), 3.0, 200.0, (1.1, 1.0, 0.95))),
        np.rint(tgt),
        np.uint8,
    )
    yield "float", 0.75 * blob((16.25, 16.5, 15.5), 2.5, 180.0), tgt, np.float32
    yield "short", np.rint(9.0 * blob((15, 17, 16), 3.0, 200.0)), np.rint(10.0 * tgt), np.int16
    yield "same", np.rint(tgt), np.rint(tgt), np.uint8
    yield "empty", np.zeros_like(tgt), np.rint(tgt), np.uint8


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("port")
    ap.add_argument("--only", default="")
    ap.add_argument("--pair", nargs=3, metavar=("NAME", "SOURCE", "TARGET"),
                    help="relay 77: one pair of volume files (copied) instead of the generated ones")  # fmt: skip
    ap.add_argument("--json", type=Path,
                    help="relay 78: a summary in fs-careg check.py's form (for its record.py)")  # fmt: skip
    a = ap.parse_args()
    ws = workspace()
    exe = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-farid" / "fsfarid"
    only = {c for c in a.only.split(",") if c}
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "FS_DISABLE_LANG": "1",
           "OMP_NUM_THREADS": "1", **freesurfer_env()}  # fmt: skip
    bad = 0
    n = 0
    same_by_mode = {"reproduce": 0, "fix": 0}
    official_ok = 0
    pairs = cases() if a.pair is None else [(a.pair[0], Path(a.pair[1]), Path(a.pair[2]), None)]
    for name, src, tgt, dtype in pairs:
        if only and name not in only:
            continue
        n += 1
        work = ws / "oracles" / "inputs" / "fs-farid" / name
        work.mkdir(parents=True, exist_ok=True)
        args = ["src.mgz", "tgt.mgz"]
        if dtype is None:
            # the files' own formats kept (named by their suffixes)
            args = ["src" + "".join(src.suffixes), "tgt" + "".join(tgt.suffixes)]
            shutil.copyfile(src, work / args[0])
            shutil.copyfile(tgt, work / args[1])
        else:
            save(work / "src.mgz", src, dtype)
            save(work / "tgt.mgz", tgt, dtype)
        done = oracle_cache.run([str(exe), *args], env=env, cwd=work,
                                policy=oracle_cache.Policy(threads=1, family="freesurfer"),
                                timeout=600, runner="fs-farid-probe",
                                inputs=[work / x for x in args])  # fmt: skip
        official_ok += done.returncode == 0
        for mode in ("reproduce", "fix"):
            p = subprocess.run([a.port, *args, mode], cwd=work, capture_output=True, text=True,
                               timeout=600, check=False)  # fmt: skip
            same = p.returncode == done.returncode and p.stdout == done.stdout
            if not same:
                bad += 1
                print(f"DIFF {name} {mode}: status {done.returncode}/{p.returncode}")
                for x, y in zip(done.stdout.splitlines(), p.stdout.splitlines(), strict=False):
                    if x != y:
                        print(f"  official {x!r}\n  port     {y!r}")
                        break
            else:
                same_by_mode[mode] += 1
                notes = p.stderr.strip().replace("\n", " | ")[:120]
                last = [ln for ln in done.stdout.splitlines() if not ln.startswith("m ")]
                print(
                    f"case {name} {mode}: identical ({'; '.join(last)[:80]}){' notes ' + notes if notes else ''}"
                )
    print(f"{n} cases, {bad} differences")
    if a.json:
        summary = {"set": "farid", "threads": 1, "runs": n, "official_ok": official_ok,
                   "reproduce_identical": same_by_mode["reproduce"],
                   "fix_identical": same_by_mode["fix"]}  # fmt: skip
        a.json.write_text(json.dumps({"summary": summary}, indent=1) + "\n", encoding="utf-8")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
