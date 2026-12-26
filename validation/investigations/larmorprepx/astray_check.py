# SPDX-License-Identifier: Apache-2.0
"""Several T1w images of a recorded participant made into one reference with larmorprepx's defaults: how
each was moved, and how well it agrees with the reference where the reference says it lies (PIPE-95).

    python -P astray_check.py FOLDER ds005454-sub-16 ds004173-sub-603309 [--threads 1]
"""

import argparse
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep import steps
from larmorx_validation.prep.record import Recorded

import larmorx as lx
from larmorx import ants
from larmorx.pipelines.larmorprepx import anatomy
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings


def report(name: str, reference: Path, images: list[Path], ways: list[Path]) -> None:
    """Every image brought to the reference by its transform, against the reference."""
    target = np.asarray(read(reference).data, dtype=float)
    head = target > target.mean()
    for i, (image, way) in enumerate(zip(images, ways, strict=True), 1):
        (t,) = lx.transforms.read(way)
        rotation = t.parameters[:9].reshape(3, 3)
        angle = np.degrees(np.arccos(np.clip((np.trace(rotation) - 1) / 2, -1, 1)))
        moved = np.asarray(ants.apply_transforms(image, reference, [way]).data, dtype=float)
        r = np.corrcoef(moved[head], target[head])[0, 1]
        shift = np.linalg.norm(t.parameters[9:])
        print(f"| {name} | {i} | {angle:.2f} | {shift:.2f} | {r:.3f} |", flush=True)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("folder", type=Path)
    p.add_argument("runs", nargs="+")
    p.add_argument("--threads", type=int, default=1)
    a = p.parse_args()
    print("| Reference | Image | Turned (degrees) | Moved (mm) | r with the reference |")
    print("|---|---:|---:|---:|---:|")
    for name in a.runs:
        run = Recorded(name)
        images = run.outputs(f"{steps.TEMPLATE_WF}/anat_conform")
        report(
            f"{run.short}, fMRIPrep's",
            run.reference,
            images,
            run.outputs(f"{steps.TEMPLATE_WF}/concat_xfms", "out_xfm"),
        )
        out = a.folder.absolute() / run.short
        out.mkdir(parents=True, exist_ok=True)
        with warnings.catch_warnings(record=True) as said:
            warnings.simplefilter("always")
            made = anatomy.anatomical_reference(
                run.t1w, out_dir=out, settings=Settings(n_threads=a.threads)
            )
        report(f"{run.short}, larmorprepx's", made.image, images, list(made.transforms))
        for w in said:
            if "PIPE-95" in str(w.message):
                print(f"\n{w.message}\n")


if __name__ == "__main__":
    main()
