# SPDX-License-Identifier: Apache-2.0
"""The method of ``specs/Atropos.md`` (section 4) as a model in numpy, laid beside ANTs 2.6.5 on small images and on
fMRIPrep's calls. CLOSED to the implementer of the clean room (written by the spec writer, who has read ANTs' source):
``python -P model.py small | real CASE``. With ``-g 0`` nothing in ANTs is drawn, and the two must give the same numbers;
with the sweeps the order of the voxels differs (here eight fixed colours)."""

import argparse
import itertools
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import nibabel as nb
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "ants-head-compare"))
ORACLES = Path(os.environ["LARMORX_WORKSPACE"]) / "oracles"
ANTS = str(ORACLES / "ants-2.6.5/bin/Atropos")
EPS = 1e-10


def kmeans(values: np.ndarray, centres: np.ndarray) -> np.ndarray:
    """Lloyd's iterations on sorted values with running sums."""
    v = np.sort(values.astype(np.float64))
    total = np.concatenate([[0.0], np.cumsum(v)])
    for _ in range(200):
        cuts = np.searchsorted(v, (centres[1:] + centres[:-1]) / 2, side="right")
        edges = np.concatenate([[0], cuts, [v.size]])
        n = np.diff(edges)
        new = np.where(n > 0, np.diff(total[edges]) / np.maximum(n, 1), centres)
        if (new == centres).all():
            break
        centres = new
    return centres


def neighbours(labels: np.ndarray, classes: int, radius, spacing) -> np.ndarray:
    """For each class the sum over the neighbours with its label of 1/distance (mm)."""
    pad = np.pad(labels, [(r, r) for r in radius])
    out = np.zeros((classes, *labels.shape))
    for o in itertools.product(*[range(-r, r + 1) for r in radius]):
        if any(o):
            d = 1 / np.sqrt(sum((a * s) ** 2 for a, s in zip(o, spacing, strict=True)))
            cut = tuple(
                slice(r + a, r + a + n) for r, a, n in zip(radius, o, labels.shape, strict=True)
            )
            shifted = pad[cut]
            for k in range(classes):
                out[k] += d * (shifted == k + 1)
    return out


def segment(image, mask, spacing, *, classes=3, beta=0.3, radius=(1, 1, 1), iterations=5, threshold=1e-3, sweeps=1,
            centres=None, trace=None):  # fmt: skip
    inside = mask != 0
    x = image[inside].astype(np.float64)
    if centres is None:
        centres = x.min() + (x.max() - x.min()) * (np.arange(classes) + 0.5) / classes
    centres = np.sort(kmeans(x, np.asarray(centres, float)))
    labels = np.zeros(image.shape, np.int8)
    labels[inside] = np.argmin(np.abs(x[None] - centres[:, None]), axis=0) + 1
    mean = np.array([x[labels[inside] == k + 1].mean() for k in range(classes)])
    var = np.array([x[labels[inside] == k + 1].var(ddof=1) for k in range(classes)])
    full = image.astype(np.float64)

    def likelihood() -> np.ndarray:
        d = full[None] - mean[:, None, None, None]
        v = var[:, None, None, None]
        return np.maximum(np.exp(-0.5 * d**2 / v) / np.sqrt(2 * np.pi * v), EPS)

    def joint(like) -> np.ndarray:
        if beta <= 0:
            return like.copy()
        m = np.exp(beta * neighbours(labels, classes, radius, spacing))
        return like * np.maximum(m / m.sum(0), EPS)

    old = -np.inf
    colours = [np.s_[a::2, b::2, c::2] for a in (0, 1) for b in (0, 1) for c in (0, 1)]
    for _ in range(iterations):
        like = likelihood()
        value, before, done = 0.0, -1.0, 0
        while value > before and done < sweeps:
            before, value, done = value, 0.0, done + 1
            for c in colours:
                p = joint(like)[(slice(None), *c)]
                here = inside[c]
                labels[c] = np.where(here, p.argmax(0) + 1, 0)
                value += (p.max(0) / p.sum(0))[here].sum()
        p = joint(like)
        p = np.where(inside, p / p.sum(0), 0)
        labels = np.where(inside, p.argmax(0) + 1, 0).astype(np.int8)
        if not sweeps:
            value = p.max(0)[inside].sum()
        for k in range(classes):
            w = p[k][inside]
            mean[k] = (w * x).sum() / w.sum()
            var[k] = (w * (x - mean[k]) ** 2).sum() / (w.sum() - (w**2).sum() / w.sum())
        value /= x.size
        if trace is not None:
            trace.append(value)
        if value - old < threshold:
            break
        old = value
    p = joint(likelihood())
    return labels, np.where(inside, p / p.sum(0), 0), mean, var


def beside(name: str, mine, theirs: Path, inside) -> None:
    labels = np.asarray(nb.load(theirs / "l.nii").dataobj)
    k = mine[1].shape[0]
    p = np.stack(
        [np.asarray(nb.load(theirs / f"p{i:02d}.nii").dataobj, float) for i in range(1, k + 1)]
    )
    d = np.abs(p - mine[1])
    print(
        f"{name:28} labels differ {int((labels != mine[0]).sum())} of {int(inside.sum())}; posteriors: largest "
        f"difference {d.max():.1e}, mean {d[:, inside].mean():.1e}",
        flush=True,
    )


def small() -> None:
    rng = np.random.default_rng(3)
    n, s = (32, 30, 26), (1.0, 1.25, 1.5)
    g = np.stack(np.meshgrid(*[np.linspace(-1, 1, k) for k in n], indexing="ij"))
    r = np.sqrt((g**2).sum(0))
    tissue = np.select([r < 0.3, r < 0.6, r < 0.85], [30.0, 160.0, 100.0], 30.0)
    image = np.float32(tissue + rng.normal(0, 14, n))
    mask = np.uint8(r < 0.95)
    cases = {
        "no sweep, MRF 0.1": (["-g", "0", "-m", "[0.1,1x1x1]", "-c", "[3,0]"], {"beta": 0.1, "iterations": 3, "threshold": 0, "sweeps": 0}),
        "no sweep, no MRF": (["-g", "0", "-m", "[0,1x1x1]", "-c", "[4,0]"], {"beta": 0, "iterations": 4, "threshold": 0, "sweeps": 0}),
        "no sweep, MRF 0.3, radius 2": (["-g", "0", "-m", "[0.3,2x1x2]", "-c", "[3,0]"], {"beta": 0.3, "radius": (2, 1, 2), "iterations": 3, "threshold": 0, "sweeps": 0}),
        "no sweep, the threshold": (["-g", "0"], {"sweeps": 0}),
        "one sweep, MRF 0.1": (["-m", "[0.1,1x1x1]", "-c", "[3,0]"], {"beta": 0.1, "iterations": 3, "threshold": 0}),
        "the defaults": ([], {}),
        "five sweeps": (["-g", "1[1,5]", "-c", "[3,0]"], {"iterations": 3, "threshold": 0, "sweeps": 5}),
    }  # fmt: skip
    with tempfile.TemporaryDirectory() as t:
        folder = Path(t)
        for name, data in {"i": image, "m": mask}.items():
            nb.save(nb.Nifti1Image(data, np.diag([*s, 1.0])), folder / f"{name}.nii")
        for name, (words, options) in cases.items():
            call = [
                ANTS,
                "-d",
                "3",
                "-a",
                "i.nii",
                "-x",
                "m.nii",
                "-i",
                "KMeans[3]",
                "-r",
                "0",
                *words,
            ]
            call += ["-o", "[l.nii,p%02d.nii]"]
            subprocess.run([*call, "-v", "1"], cwd=folder, check=True, capture_output=True)
            beside(name, segment(image, mask, s, **options), folder, mask != 0)


def real(case: str) -> None:
    import compare

    words = compare.words_of(case)
    image = nb.load(compare.image_of(case, words))
    mask = np.asarray(nb.load(words[words.index("--mask-image") + 1]).dataobj)
    start = time.process_time()
    x = np.asarray(image.dataobj, np.float32)
    mine = segment(x, mask, image.header.get_zooms()[:3], beta=0.1, iterations=3, threshold=0)
    seconds = time.process_time() - start
    folder = compare.WORK / case / "ants-t4"
    with tempfile.TemporaryDirectory() as t:
        (Path(t) / "l.nii").symlink_to(folder / "labels.nii.gz")
        for k in (1, 2, 3):
            (Path(t) / f"p{k:02d}.nii").symlink_to(folder / f"posterior_{k:02d}.nii.gz")
        out = Path(t)
        for link in list(out.iterdir()):
            nb.save(nb.load(link.resolve()), out / f"plain_{link.name}")
            link.unlink()
            (out / f"plain_{link.name}").rename(out / link.name)
        beside(case, mine, out, mask != 0)
    print(f"   {seconds:.0f} s of processor time")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("what", choices=("small", "real"))
    p.add_argument("case", nargs="*")
    a = p.parse_args()
    if a.what == "small":
        small()
    else:
        for case in a.case:
            real(case)
