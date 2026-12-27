# SPDX-License-Identifier: Apache-2.0
"""A field map from two images of opposite phase encoding, by sdcflows 2.15.1 (fMRIPrep 25.2.6's) and by 2.17.1: where each puts the
shift between the two images, in the field or in a movement of the head.

    python -P opposed_images.py RUN [RUN ...] [--json FILE]
    python -P opposed_images.py --positions KEPT [KEPT ...]

Two such images lie apart along the phase encoding for one of two reasons that they themselves cannot tell from each other: the head moved, or the whole
field is off by some Hz. 2.15.1 lays them on each other first (``3dvolreg``), so the shift counts as movement; 2.17.1 lets ``topup``
estimate the movement along the other axes and the turns, so the shift counts as field. For every estimator of a recorded run: the shift
``3dvolreg`` finds along the phase encoding, along the two other axes, and the turn; the median of each way's map in the brain; and, where the
participant has a field map measured from phases as well, its median before sdcflows takes it away (a phase says how fast the field makes
the spins turn, so it is no guess).

``--positions``: folders kept by ``prep --steps bold-chain-map --keep``, with ``--releases newest`` or ``fmriprep-25.2.6``. How far the
registration to the T1w moves each run's brain from where the scanner put it: a head that lay still between the two scans moves by nothing, so
the map that needs the smaller step along the phase encoding is the likelier one.
"""

import argparse
import json
import re
import tempfile
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep import series_steps
from larmorx_validation.prep.record import Recorded

from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.sdcflows.pepolar import get_trt, topup_workflow
from larmorx.sdcflows.phase import phdiff_workflow
from larmorx.sdcflows.workflows import magnitude_workflow


def volreg(path: str) -> list[np.ndarray]:
    """``3dvolreg``'s matrices, each volume's from the base's points to its own (DICOM's axes: left, back, up)."""
    rows = np.atleast_2d(np.loadtxt(path))
    return [np.vstack([r.reshape(3, 4), (0, 0, 0, 1)]) for r in rows]


def apart(moves: list[np.ndarray], first: int, second: int, centre: np.ndarray, axis: int) -> dict:
    """How far ``second`` lies from ``first`` at the brain's centre: along ``axis``, along the others, and the turn."""
    way = moves[second] @ np.linalg.inv(moves[first])
    here = np.append(centre, 1.0)
    d = (way @ here - here)[:3]
    turn = np.degrees(np.arccos(np.clip((np.trace(way[:3, :3]) - 1) / 2, -1, 1)))
    others = np.delete(d, axis)
    return {"along": float(d[axis]), "across": [float(v) for v in others], "turn": float(turn)}


def measured(run: Recorded, folder: Path) -> list[dict]:
    """The field maps from phases among the raw images: the median before anything is taken away (Hz)."""
    data = Path(run.run.mounts["/data"])
    out = []
    phases = sorted(p for p in data.glob("sub-*/**/fmap/*phase*.nii.gz"))
    for start in dict.fromkeys(re.sub(r"_(phase1|phase2|phasediff)\.nii\.gz", "", str(p)) for p in phases):  # fmt: skip
        files = [p for p in phases if str(p).startswith(start + "_phase")]
        about = [json.loads(Path(str(p).replace(".nii.gz", ".json")).read_text("utf-8")) for p in files]  # fmt: skip
        place = folder / Path(start).name
        place.mkdir(parents=True)
        magnitude = magnitude_workflow([f"{start}_magnitude1.nii.gz"], out_dir=place / "m")
        made = phdiff_workflow(
            magnitude.fmap_ref, files, about, magnitude.fmap_mask, out_dir=place,
            prelude_implementation="clean-room", n_threads=2,
        )  # fmt: skip
        inside = np.asarray(read(magnitude.fmap_mask).data) > 0
        values = np.asarray(made.fieldmap.image.data).reshape(inside.shape)[inside]
        out.append({"name": Path(start).name, "median": float(np.median(values))})
    return out


def positions(folders: list[str]) -> None:
    from larmorx.pipelines.larmorprepx.surfaces import _way

    def step(path: Path) -> str:
        mask = read(
            next(path.parent.glob(path.name.split("_from-")[0] + "_desc-brain_mask.nii.gz"))
        )
        middle = np.argwhere(np.asarray(mask.data) > 0).mean(axis=0)
        here = np.append(mask.affine[:3, :3] @ middle + mask.affine[:3, 3], 1)
        # the way holds the points' road from the T1w to the run: the image moves the other way
        d = (np.linalg.inv(_way(path)) @ here - here)[:3]
        return "right {:+.2f}, front {:+.2f}, up {:+.2f} mm".format(*d)

    first = Path(folders[0])
    for file in sorted(first.glob("*/*/out/**/*_from-boldref_to-T1w_*_xfm.txt")):
        inside = file.relative_to(first)
        record = Recorded(inside.parts[0].split("-bold-chain")[0]).run.root / Path(
            *inside.parts[2:]
        )
        print(file.name.split("_from-")[0])
        for name, path in (("fMRIPrep's record", record), *((Path(f).name, Path(f) / inside) for f in folders)):  # fmt: skip
            print(f"    {name}: {step(path) if path.is_file() else 'not there'}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("runs", nargs="*")
    p.add_argument("--positions", nargs="+", metavar="KEPT")
    p.add_argument("--json")
    p.add_argument("--threads", type=int, default=4)
    args = p.parse_args()
    warnings.simplefilter("ignore")
    if args.positions:
        positions(args.positions)
        return
    settings = Settings(n_threads=args.threads)
    for name in args.runs:
        run = Recorded(name)
        with tempfile.TemporaryDirectory() as scratch:
            phases = measured(run, Path(scratch) / "phases")
            for x in phases:
                print(
                    f"{run.short} {x['name']}: measured from phases, median {x['median']:+.1f} Hz"
                )
            for key, e in series_steps._estimators(run, settings)[0].items():
                if e.kind != "PEPOLAR":
                    continue
                files, about = [str(f) for f in e.sources], [dict(m) for m in e.metadata]
                about = [{k: v for k, v in m.items() if v is not None} for m in about]
                row = {"run": run.short, "estimator": key, "images": [Path(f).name for f in files]}
                row["phases"], maps = phases, {}
                for wiring in ("2.15", "2.17"):
                    place = Path(scratch) / f"{key}-{wiring}"
                    made = topup_workflow(
                        files, about, wiring=wiring, out_dir=place, topup_implementation="clean-room",
                        n_threads=args.threads,
                    )  # fmt: skip
                    inside = np.asarray(read(made.fmap_mask).data) > 0
                    field = np.asarray(read(made.fmap).data).reshape(inside.shape)
                    maps[wiring] = field
                    row[f"median {wiring}"] = float(np.median(field[inside]))
                    srt = made.nodes["sort_pe_blips"]
                    ways = list(srt.pe_dirs)
                    other = next(i for i, d in enumerate(ways) if d != ways[0])
                    if wiring == "2.15":
                        axis = "ijk".index(ways[0][0])
                        affine = np.asarray(read(made.fmap_mask).affine)
                        centre = affine[:3, :3] @ np.argwhere(inside).mean(axis=0) + affine[:3, 3]
                        world = int(np.argmax(np.abs(affine[:3, axis])))
                        moves = volreg(made.nodes["setwise_avg"].out_hmc)
                        row |= apart(moves, 0, other, centre * (-1, -1, 1), world)
                        size = float(np.linalg.norm(affine[:3, axis]))
                        row["voxel"] = size
                        # what a field of 1 Hz moves the two images apart (mm)
                        times = [get_trt(m, f) for m, f in zip(about, files, strict=True)]
                        row["mm per Hz"] = float(sum(times[:2]) * size)
                    else:
                        moves = np.atleast_2d(np.loadtxt(made.nodes["topup"].out_movpar))
                        row["movement"] = [float(v) for v in moves[other]]
                gap = (maps["2.17"] - maps["2.15"])[inside]
                row["between the maps"] = [float(np.median(gap)), float(gap.std())]
                print(
                    f"{run.short} {key} ({', '.join(row['images'])}): 3dvolreg finds the second image {row['along']:+.2f} mm away along the phase "
                    f"encoding, {row['across'][0]:+.2f} and {row['across'][1]:+.2f} along the others, turned by {row['turn']:.2f} degrees; "
                    f"the map's median {row['median 2.15']:+.1f} Hz by 2.15.1, {row['median 2.17']:+.1f} by 2.17.1 "
                    f"({row['median 2.17'] * row['mm per Hz']:+.2f} mm between the images); the maps differ by {gap.std():.1f} Hz besides; "
                    f"topup's movement {[round(v, 3) for v in row['movement']]}",
                    flush=True,
                )
                if args.json:
                    with open(args.json, "a", encoding="utf-8") as f:
                        f.write(json.dumps(row) + "\n")


if __name__ == "__main__":
    main()
