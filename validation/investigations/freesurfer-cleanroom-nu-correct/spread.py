# SPDX-License-Identifier: Apache-2.0
"""How far FreeSurfer's own ``nu.mgz`` lies from the recorded one (README.md): recon-all's call on a recorded head by its
script on 1 and 4 threads, with correctly rounded logarithms and exponentials (``oracles/core-math-preload``) and with one
voxel of the head a grey level brighter; and larmorx's, by default and with ``reproduce``.

    python -P spread.py --work <folder> <run> ...      (runs of oracles/freesurfer-8.2.0/runs, minutes a line)
"""

from __future__ import annotations

import argparse
import gzip
import os
import shutil
import subprocess
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_nu_correct as nu
from larmorx_validation.parity import freesurfer_words
from larmorx_validation.parity.freesurfer_mri_info import recorded

HEAD, SIZE = 284, 256**3
MIDDLE = HEAD + 128 * (256 * 256 + 256 + 1)


def voxels(data: bytes) -> np.ndarray:
    return np.frombuffer(gzip.decompress(data), np.uint8)[HEAD : HEAD + SIZE].astype(int)


def theirs(d: Path, words: list[str], threads: int, preload: Path | None = None) -> np.ndarray:
    env = {**freesurfer_env(), **nu.around(), "OMP_NUM_THREADS": str(threads), "FS_OMP_NUM_THREADS": str(threads),
           "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": str(threads), "HOME": str(d), "USER": "probe", "LC_ALL": "C", "FS_DISABLE_LANG": "1"}  # fmt: skip
    if preload:
        env["LD_PRELOAD"] = str(preload)
    freesurfer_words.refuse(words, env)
    (d / "nu.mgz").unlink(missing_ok=True)
    program = f"{env['FREESURFER_HOME']}/bin/{nu.PROGRAM}"
    subprocess.run([program, *words], cwd=d, env=env, capture_output=True, check=True)
    return voxels((d / "nu.mgz").read_bytes())


def ours(d: Path, words: list[str], threads: int, mode: str) -> np.ndarray:
    (d / "nu.mgz").unlink(missing_ok=True)
    (code, _, err), _ = nu.larmorx(
        nu.PROGRAM, words, d, {"OMP_NUM_THREADS": str(threads), **nu.around()}, mode
    )
    if code:
        raise SystemExit(str(err)[-500:])
    return voxels((d / "nu.mgz").read_bytes())


def say(name: str, mine: np.ndarray, kept: np.ndarray) -> np.ndarray:
    n = np.bincount(np.abs(mine - kept), minlength=4)
    print(f"   {name:45} {n[1:].sum():4} voxels differ: by 1 {n[1]}, 2 {n[2]}, 3 {n[3]}, more {n[4:].sum()}", flush=True)  # fmt: skip
    return mine


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--work", type=Path, required=True)
    ap.add_argument("runs", nargs="+")
    args = ap.parse_args()
    rounded = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles/core-math-preload/libcrmath.so"
    for h in recorded():
        run = h.parent.parent.name
        if run not in args.runs:
            continue
        calls = nu.logged_calls(h, nu.PROGRAM)
        words = next(w for w in calls if w[w.index("--o") + 1].endswith("/nu.mgz"))
        words = [w.replace(f"{h}/mri/", "") for w in words]
        d = args.work / run
        shutil.rmtree(d, ignore_errors=True)
        (d / "transforms").mkdir(parents=True)
        for name in ("orig.mgz", "transforms/talairach.xfm"):
            shutil.copyfile(h / "mri" / name, d / name)
        kept = voxels((h / "mri/nu.mgz").read_bytes())
        print("==", run, " ".join(words), flush=True)
        for threads in (1, 4):
            say(f"FreeSurfer, {threads} thread(s)", theirs(d, words, threads), kept)
        exact = say("FreeSurfer, correctly rounded maths", theirs(d, words, 1, rounded), kept)
        raw = gzip.decompress((d / "orig.mgz").read_bytes())
        for what, at in (("the middle voxel", MIDDLE), ("a voxel 20 rows on", MIDDLE + 20 * 256)):
            changed = bytearray(raw)
            changed[at] += 1 if changed[at] < 255 else -1
            (d / "brighter.mgz").write_bytes(gzip.compress(bytes(changed), 1))
            other = [w.replace("orig.mgz", "brighter.mgz") for w in words]
            say(f"FreeSurfer, {what} a grey level brighter", theirs(d, other, 1), kept)
        for mode, threads in (("fix", 1), ("fix", 4), ("reproduce", 1)):
            mine = say(f"larmorx, {mode}, {threads} thread(s)", ours(d, words, threads, mode), kept)
            if mode == "fix":
                print(
                    f"      against FreeSurfer's with correctly rounded maths: {(mine != exact).sum()} voxels"
                )


if __name__ == "__main__":
    main()
