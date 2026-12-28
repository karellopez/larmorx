# SPDX-License-Identifier: Apache-2.0
"""What niworkflows meant and what it does (PIPE-97): the functional reference's bias field fitted on an image shrunk
by 2, and by N4's own 4, in every recorded functional run.

    python -P n4_shrink.py [--threads 4] [--json FILE]

Both from the brain larmorprepx expects (the recorded one, or the image's own crude mask where that lies elsewhere: PIPE-101).
For each: the time; how evenly the white matter shines afterwards (its standard deviation over its mean, the T1w's
segmentation laid on the reference by fMRIPrep's own registration); the mask made from it against the T1w's
brain (Dice); how far apart the two registrations to the T1w end (mm, on a head's outside); and how well each lays
the *uncorrected* reference on the T1w, the same image for both: the mean contrast across the white matter's
boundary (%, 2 mm outside against 2 mm inside, where grey matter is the brighter one: the larger the better).
"""

import argparse
import json
import tempfile
import time
import warnings
from pathlib import Path

import numpy as np
from larmorx_validation.prep.bold_steps import COREG, MASK
from larmorx_validation.prep.measure import _linear_files
from larmorx_validation.prep.record import Recorded, all_runs

from larmorx import ants
from larmorx.pipelines.larmorprepx import bold
from larmorx.pipelines.larmorprepx._images import read
from larmorx.pipelines.larmorprepx.settings import Settings

warnings.simplefilter("ignore")
TWINS = ("-syn", "-epi", "-direct", "-pepolar")


def dice(a: np.ndarray, b: np.ndarray) -> float:
    return 2 * np.count_nonzero(a & b) / (np.count_nonzero(a) + np.count_nonzero(b))


def boundary(reference: Path, way: Path, t1w: Path, white: np.ndarray, affine: np.ndarray) -> float:
    """The mean contrast of ``reference``, laid on the T1w by ``way``, across the white matter's surface."""
    from scipy import ndimage

    laid = np.asarray(ants.apply_transforms(reference, t1w, [way]).data, dtype=np.float64)
    size = np.sqrt((affine[:3, :3] ** 2).sum(axis=0))
    slope = np.stack(np.gradient(ndimage.gaussian_filter(white.astype(float), 1), *size))
    rim = white & ~ndimage.binary_erosion(white)
    at = np.argwhere(rim).T
    normal = slope[(slice(None), *at)]
    length = np.linalg.norm(normal, axis=0)
    at, normal = at[:, length > 0], normal[:, length > 0] / length[length > 0]
    step = normal * 2 / size[:, None]  # towards the white matter
    inside, outside = (ndimage.map_coordinates(laid, at + k * step, order=1) for k in (1, -1))
    seen = (inside > 0) & (outside > 0)
    contrast = 200 * (outside - inside)[seen] / (outside + inside)[seen]
    return float(contrast.mean())


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--json", type=Path)
    a = p.parse_args()
    settings, rows = Settings(n_threads=a.threads), []
    print(
        "| Run | s, 4 | s, 2 | White matter, before | 4 | 2 | Mask and T1w's brain, 4 | 2 | Ways to the T1w apart | Contrast across the boundary, 4 | 2 |"
    )
    print("|---|" + "---:|" * 10)
    for name in all_runs():
        if name.endswith(TWINS):
            continue
        run = Recorded(name)
        t1w, brain, labels = (
            run.derivative(f"*_{k}.nii.gz") for k in ("desc-preproc_T1w", "desc-brain_mask", "dseg")
        )
        for b in run.bold_runs:
            reference = run.input(run.node(f"{MASK.format(b)}/n4_correct"), "input_image")
            assert reference is not None
            way = str(run.output(f"{COREG.format(b)}/xfm2itk", "out_xfm"))

            def laid(image: Path, reference=reference, way=way) -> np.ndarray:
                on = ants.apply_transforms(
                    image, reference, [way], invert=[True], interpolation="MultiLabel"
                )
                return np.rint(np.asarray(on.data)).astype(int)

            head, white = laid(brain) > 0, laid(labels) == 2
            expected = bold._checked_brain(
                reference, read(run.output(f"{MASK.format(b)}/fix_header")), settings
            )
            before = np.asarray(read(reference).data, dtype=np.float64)[white]
            row = {"run": f"{run.short} {b}", "white before": float(before.std() / before.mean())}
            with tempfile.TemporaryDirectory() as folder:
                ways = []
                for shrink in (4, 2):
                    place = Path(folder) / str(shrink)
                    place.mkdir()
                    start = time.perf_counter()
                    image = bold._without_bias(
                        reference, expected, place / "image.nii.gz", settings, shrink=shrink
                    )
                    row[f"seconds {shrink}"] = time.perf_counter() - start
                    mask, _ = bold._brain_mask(image, place / "mask.nii.gz", settings)
                    values = np.asarray(read(image).data, dtype=np.float64)[white]
                    row[f"white {shrink}"] = float(values.std() / values.mean())
                    row[f"dice {shrink}"] = dice(np.asarray(read(mask).data) > 0, head)
                    out = place / "coreg"
                    out.mkdir()
                    made = bold.register_to_t1w(
                        image, t1w, brain, labels, out_dir=out, settings=settings
                    )
                    ways.append(made.transform)
                    head_t1w = read(labels)
                    row[f"contrast {shrink}"] = boundary(
                        reference, made.transform, t1w,
                        np.rint(np.asarray(head_t1w.data)) == 2, np.asarray(head_t1w.affine),
                    )  # fmt: skip
                row["apart"] = _linear_files(*ways).numbers.get("mean_mm", 0.0)
            rows.append(row)
            cells = [f"{row[f'seconds {k}']:.1f}" for k in (4, 2)]
            cells += [f"{row[k]:.4f}" for k in ("white before", "white 4", "white 2")]
            cells += [f"{row[k]:.4f}" for k in ("dice 4", "dice 2")] + [f"{row['apart']:.3f}"]
            cells += [f"{row[k]:.3f}" for k in ("contrast 4", "contrast 2")]
            print(f"| {row['run']} | " + " | ".join(cells) + " |", flush=True)
            if a.json:
                with open(a.json, "a", encoding="utf-8") as f:
                    f.write(json.dumps(row) + "\n")
    for k in ("seconds", "white", "dice", "contrast"):
        four, two = (np.array([r[f"{k} {s}"] for r in rows]) for s in (4, 2))
        print(
            f"{k}: mean {four.mean():.4f} (4), {two.mean():.4f} (2); 2 is larger in {(two > four).sum()} of {len(rows)}"
        )


if __name__ == "__main__":
    main()
