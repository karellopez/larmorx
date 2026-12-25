# SPDX-License-Identifier: Apache-2.0
"""Does every slice of a DICOM series lie, in the volume ``mri_convert`` makes, where its file puts it?

    python -P validation/probes/fs-dicom-series/places.py [--data FOLDER ...] [--show 20]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

No comparison with a program: each slice's place, pixels and scale come from its own file
(``validation/investigations/dcm2niix/check_series.py``), and must be found, with their values, at the
voxels that place falls on by the volume's own geometry. Told for FreeSurfer 8.2.0's program and for
larmorx, defects corrected. A series is what lies in one folder under one number. Where a file's comment
tells the factor an MGH scanner multiplied its values by, the values wanted are those before it."""

from __future__ import annotations

import argparse
import collections
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.append(str(HERE.parents[1] / "investigations" / "dcm2niix"))

from check import FS_HOME, PORT, freesurfer_env, workspace  # noqa: E402
from check_series import WORKSPACE, holds, places, slices, straight  # noqa: E402


def volumes(program: list[str], file: str, scratch: Path) -> tuple[list[dict], bool]:
    """The volumes of a file's series, and whether dcm2niix set a tilted gantry's straight."""
    env = {"PATH": "/usr/bin:/bin", "FS_DISABLE_LANG": "1", **freesurfer_env()}
    out = []
    with tempfile.TemporaryDirectory(dir=scratch) as at:
        command = [*program, file, "o.mgz"]
        done = subprocess.run(command, cwd=at, env=env, capture_output=True, check=False)
        for path in sorted(Path(at).glob("*.mgz")):
            image = nib.load(path)
            data = np.asanyarray(image.dataobj)
            data = data.reshape(*data.shape[:3], -1).transpose(3, 2, 1, 0)
            if np.isfinite(image.affine).all():
                out.append({"m": image.affine, "voxels": data, "scale": (1.0, 0.0)})
    return out, b"images have gantry tilt" in done.stdout


def factor(name: str) -> float:
    """The scale factor in the comment of a slice's file."""
    with open(name, "rb") as f:
        found = re.search(rb"Scale Factor: ([0-9.]+)", f.read(200_000))
    return float(found[1]) if found else 1.0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument("--per-folder", type=int, default=24)
    ap.add_argument("--port", type=Path, default=PORT)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--show", type=int, default=20, help="slices of larmorx's to name")
    ap.add_argument("--json", type=Path)
    args = ap.parse_args()
    args.oracle = WORKSPACE / "oracles" / "dcm2niix-1.0.20241211"
    qa = workspace() / "oracles" / "inputs" / "dcm2niix" / "qa"
    programs = {
        "FreeSurfer": [str(workspace() / FS_HOME / "bin" / "mri_convert")],
        "larmorx": [str(args.port.resolve()), "--n-threads", "1", "freesurfer", "mri_convert"],
    }
    totals = {name: collections.Counter() for name in programs}
    shown = 0
    for top in args.data or sorted(p for p in qa.iterdir() if p.is_dir()):
        series = collections.defaultdict(list)
        for s in slices(top, args):
            # (undone before the file's own scale, or after it where every file has another)
            f, (slope, inter) = factor(s["name"]), s["scale"]
            if s["philips"]:
                s["philips"] *= f
            else:
                s["scale"] = (slope / f, inter)
            s["after"] = {**s, "scale": (s["scale"][0], inter / f)}
            series[str(Path(s["name"]).parent), s["series"]].append(s)
        for its in series.values():
            for name, program in programs.items():
                made, tilted = volumes(program, its[0]["name"], args.scratch)
                rng = np.random.default_rng(9)
                answers = []
                for s in its:
                    at, values = places(s, rng)
                    found = {holds(v, x, at, values) for v in made for x in (s, s["after"])}
                    order = ("yes", "other values", "elsewhere", "no")
                    answers.append(next((a for a in order if a in found), "no volume"))
                if tilted and made and set(answers) != {"yes"}:
                    # (set straight, its voxels lie between those of the files: each must have a value
                    # between theirs)
                    good, bad = map(sum, zip(*(straight(v, its, rng) for v in made), strict=True))
                    totals[name]["voxels set straight"] += good
                    totals[name]["voxels set straight, wrong"] += bad
                    if bad and name == "larmorx" and shown < args.show:
                        shown += 1
                        print(f"set straight, {good} right, {bad} wrong: {its[0]['name']}")
                    continue
                for s, best in zip(its, answers, strict=True):
                    totals[name][best] += 1
                    if name == "larmorx" and best != "yes" and shown < args.show:
                        shown += 1
                        print(f"{best}: {s['name']}", flush=True)
    for name, told in totals.items():
        n = sum(v for k, v in told.items() if "voxels" not in k)
        print(f"{name}: {told['yes']} of {n} slices in their place; {dict(told)}")
    if args.json:
        args.json.write_text(
            json.dumps({name: dict(told) for name, told in totals.items()}, indent=1) + "\n",
            encoding="utf-8",
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
