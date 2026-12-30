# SPDX-License-Identifier: Apache-2.0
"""`mri_watershed` on an input that it conforms first (FS-1851, FS-1853): FreeSurfer, the replica and the clean room.

    compare.py <out folder> <larmorx-freesurfer> <larmorx> [head ...]

For each recorded head its T1.mgz on the scanner's grid (rawavg.mgz's) and the atlas's transform joined to start from
that grid; then the call with `-brain_atlas`, and one with `-surf` and `-brainsurf`: FreeSurfer's program, the replica
with `reproduce` and by default, the clean room by default. Run it in a memory box."""

import os
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from larmorx_validation.oracle_cache.store import workspace

HEADS = ["ds000005-sub-01", "ds005454-sub-16", "ds002422-sub-02"]


def values(p: Path) -> np.ndarray:
    if p.suffix == ".mgz":
        return np.asarray(nib.load(p).dataobj)
    return nib.freesurfer.read_geometry(str(p))[0]


def same(a: tuple, b: tuple) -> bool:
    """Two calls that ended well with the same files, value by value."""
    (s, x), (t, y) = a, b
    alike = x.keys() == y.keys() and all(map(np.array_equal, x.values(), y.values()))
    return s == t == 0 and alike


def main() -> int:
    out, replica, clean, *heads = sys.argv[1:]
    ws = workspace()
    home = ws / FS_HOME
    env = os.environ | freesurfer_env()
    env |= {"FREESURFER_HOME": str(home), "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1"}
    ways = {
        "freesurfer": [str(home / "bin/mri_watershed")],
        "reproduce": [replica, "--upstream-defects", "reproduce", "freesurfer", "mri_watershed"],
        "default": [replica, "freesurfer", "mri_watershed"],
        "clean": [clean, "--implementation", "clean-room", "freesurfer", "mri_watershed"],
    }
    differ = 0
    for head in heads or HEADS:
        subject = next(
            (ws / f"oracles/freesurfer-8.2.0/runs/{head}-classic/subjects").glob("sub-*")
        )
        mri, d = subject / "mri", Path(out).absolute() / head
        d.mkdir(parents=True, exist_ok=True)

        def run(*words: object, at: Path = d) -> int:
            with (at / "log").open("ab") as log:
                cmd = [str(w) for w in words]
                quiet = {"stdin": subprocess.DEVNULL, "stdout": log, "stderr": log}
                return subprocess.run(cmd, cwd=at, env=env, check=False, **quiet).returncode

        ours = [replica, "freesurfer"]
        grid = mri / "rawavg.mgz"
        run(
            *ours,
            "mri_vol2vol",
            "--regheader",
            "--mov",
            mri / "T1.mgz",
            "--targ",
            grid,
            "--o",
            "t1.mgz",
        )
        run(
            *ours,
            "lta_convert",
            "--inlta",
            "identity.nofile",
            "--src",
            grid,
            "--trg",
            mri / "T1.mgz",
            "--outlta",
            "id.lta",
        )
        skull = mri / "transforms/talairach_with_skull.lta"
        run(*ours, "mri_concatenate_lta", "-out_type", 0, "id.lta", skull, "atlas.lta")
        atlas = [home / "average/RB_all_withskull_2020_01_02.gca", d / "atlas.lta"]
        for name, options in {
            "brain": ["-T1", "-brain_atlas", *atlas],
            "surfaces": ["-T1", "-surf", "a", "-brainsurf", "b"],
        }.items():
            got = {}
            for way, words in ways.items():
                at = d / name / way
                at.mkdir(parents=True, exist_ok=True)
                status = run(*words, *options, d / "t1.mgz", "o.mgz", at=at)
                files = sorted(p for p in at.iterdir() if p.name != "log")
                got[way] = (status, {p.name: values(p) for p in files})

            pairs = [("reproduce", "freesurfer"), ("default", "clean")]
            differ += sum(not same(got[a], got[b]) for a, b in pairs)
            print(
                f"{head} {name}, {len(got['default'][1])} files:",
                ", ".join(f"{a} == {b}: {same(got[a], got[b])}" for a, b in pairs),
                flush=True,
            )
            moved = [
                np.abs(x.astype(float) - got["freesurfer"][1][k]).max()
                for k, x in got["default"][1].items()
                if x.ndim == 2
            ]
            if moved:
                print(f"  the default's surfaces lie up to {max(moved):.1f} mm from FreeSurfer's")
            (a, b) = (got[k][1]["o.mgz"] > 0 for k in ("default", "freesurfer"))
            print(
                f"  the brain by default and FreeSurfer's: Dice {2 * (a & b).sum() / (a.sum() + b.sum()):.4f}"
            )
    return differ


if __name__ == "__main__":
    sys.exit(main())
