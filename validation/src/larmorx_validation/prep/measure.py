# SPDX-License-Identifier: Apache-2.0
"""How far two results of a step are from each other, as one line and as numbers.

Images voxel by voxel (labels by their Dice), transforms by where they send points of the brain,
plain values by equality. The limits are PLAN.md §11.3's.
"""

from __future__ import annotations

import gzip
import json
import re
from collections.abc import Iterator, Sequence
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

import numpy as np

from larmorx_validation.stages.compare import compare_files, load

__all__ = ["Difference", "Transform", "compare"]

#: PLAN.md §11.3 for what the anatomy writes.
NCC = 0.995
DICE = {"mask": 0.98, "1": 0.95, "2": 0.95, "3": 0.90}
#: The confounds whose agreement is judged: the others are their derivatives and squares, or components, whose
#: signs and order are free.
MAIN = ("global_signal", "white_matter", "csf", "dvars", "framewise_displacement")
#: The displacement of brain points (mm): mean and 95th percentile.
POINTS = (0.2, 0.5)


@dataclass(frozen=True)
class Transform:
    """Transforms to compare by what they do to points: ``files`` in ``antsApplyTransforms``'
    order, with their inversion flags, and the mask whose voxels are the points."""

    files: tuple[Path, ...]
    mask: Path
    invert: tuple[bool, ...] | None = None


@dataclass(frozen=True)
class Difference:
    """``exact``: no difference at all; ``within``: inside PLAN.md §11.3's limit; ``text``: the
    measure in words; ``numbers``: the same as data."""

    exact: bool
    within: bool
    text: str
    numbers: dict[str, Any] = field(default_factory=dict)

    @property
    def verdict(self) -> str:
        return "exact" if self.exact else "within" if self.within else "BEYOND"


def _points(mask: Path, step: float = 5.0) -> np.ndarray:
    """Points of a mask about every ``step`` mm (scanner coordinates, RAS)."""
    data, affine, _ = load(mask)
    sizes = np.sqrt((affine[:3, :3] ** 2).sum(axis=0))
    every = np.maximum(np.rint(step / sizes).astype(int), 1)
    ijk = np.stack(np.nonzero(data[:: every[0], :: every[1], :: every[2]]), axis=1) * every
    return ijk @ affine[:3, :3].T + affine[:3, 3]


def _transforms(a: Transform, b: Transform) -> Difference:
    from larmorx import ants

    points = _points(a.mask)
    moved = [
        ants.apply_transforms_to_points(points, list(t.files), invert=t.invert, coordinates="ras")
        for t in (a, b)
    ]
    d = np.sqrt(((moved[0] - moved[1]) ** 2).sum(axis=1))
    mean, p95, largest = float(d.mean()), float(np.percentile(d, 95)), float(d.max())
    text = f"points move {mean:.3g} mm (95 %: {p95:.3g}, most: {largest:.3g})"
    return Difference(
        bool(largest == 0),
        mean <= POINTS[0] and p95 <= POINTS[1],
        "the same points" if largest == 0 else text,
        {"points": len(points), "mean_mm": mean, "p95_mm": p95, "max_mm": largest},
    )


def _volumes(path: Path) -> Iterator[np.ndarray]:
    """A series' volumes one by one (float64), its file read once from start to end."""
    import nibabel as nb

    image = nb.load(path)
    header = image.header
    kind, shape = header.get_data_dtype(), header.get_data_shape()
    slope, start = header.get_slope_inter()
    size = int(np.prod(shape[:3])) * kind.itemsize
    with (gzip.open if path.suffix == ".gz" else open)(path, "rb") as f:
        f.read(image.dataobj.offset)
        for _ in range(shape[3]):
            values = np.frombuffer(f.read(size), kind).astype(np.float64)
            yield values if slope is None else values * slope + (start or 0.0)


def _series(a: Path, b: Path) -> Difference:
    """Two series of volumes, without either in memory whole: how many values differ, the largest difference,
    the correlation of all values; and where a brain mask lies beside the recorded one (``a``), inside it the correlation
    of the mean images and of each voxel's time course."""
    import nibabel as nb

    x, y = nb.load(a), nb.load(b)
    if x.shape != y.shape:
        return Difference(False, False, f"the size {x.shape} against {y.shape}")
    beside = a.with_name(a.name.replace("desc-preproc_bold", "desc-brain_mask"))
    brain = None
    if beside != a and beside.is_file():
        brain = np.asarray(nb.load(beside).dataobj).ravel(order="F") > 0
    n, each = np.zeros(6), np.zeros((5, 0 if brain is None else int(brain.sum())))
    differ, largest, count = 0, 0.0, 0
    for p, q in zip(_volumes(a), _volumes(b), strict=True):
        gap = np.abs(p - q)
        differ += int(np.count_nonzero((gap != 0) & ~(np.isnan(p) & np.isnan(q))))
        largest = max(largest, float(np.nanmax(gap)))
        count += p.size
        n += [p.sum(), q.sum(), p @ p, q @ q, p @ q, 0]
        if brain is not None:
            u, v = p[brain], q[brain]
            each += [u, v, u * u, v * v, u * v]
    spread = (n[2] - n[0] ** 2 / count) * (n[3] - n[1] ** 2 / count)
    r = float((n[4] - n[0] * n[1] / count) / np.sqrt(spread)) if spread > 0 else float(differ == 0)
    affine = float(np.abs(x.affine - y.affine).max())
    numbers = {"ncc": r, "n_diff": differ, "n": count, "max_abs": largest, "affine_diff": affine}
    if differ == 0:
        text = "every value" + (f"; the affines differ by {affine:.2g}" if affine else "")
        return Difference(affine == 0, affine < 1e-4, text, numbers)
    text = f"{differ:,} of {count:,} values differ, at most {largest:.3g}, r = 1 - {1 - r:.2g}"
    if brain is not None:
        t = x.shape[3]
        with np.errstate(divide="ignore", invalid="ignore"):
            courses = (each[4] - each[0] * each[1] / t) / np.sqrt(
                (each[2] - each[0] ** 2 / t) * (each[3] - each[1] ** 2 / t)
            )
        courses = courses[np.isfinite(courses)]
        numbers["brain_mean_image"] = float(np.corrcoef(each[0], each[1])[0, 1])
        numbers["brain_courses"] = [float(v) for v in np.percentile(courses, [50, 5])]
        text += f"; in the brain: mean image r = {numbers['brain_mean_image']:.4f}, a voxel's time course r = "
        text += "{:.4f} (median), {:.4f} (5 %)".format(*numbers["brain_courses"])
    return Difference(False, r >= NCC and affine < 1e-4, text, numbers)


def _field(a: Path, b: Path) -> Difference:
    """Two field maps (Hz), inside the brain mask beside the recorded one (``a``): how far apart they lie as a
    whole, and how much they differ besides."""
    (x, first, _), (y, second, _) = load(a), load(b)
    x, y = np.asarray(x, dtype=np.float64), np.asarray(y, dtype=np.float64)
    if x.shape != y.shape:
        return Difference(False, False, f"the size {x.shape} against {y.shape}")
    affine = float(np.abs(first - second).max())
    if np.array_equal(x, y) and affine == 0:
        return Difference(True, True, "every value")
    mask = a.with_name(re.sub(r"desc-[^_]+_fieldmap", "desc-brain_mask", a.name))
    inside = np.asarray(load(mask)[0]).reshape(x.shape) > 0
    gap = (y - x)[inside]
    middle, r = float(np.median(gap)), float(np.corrcoef(x[inside], y[inside])[0, 1])
    rest = float(np.sqrt(np.mean((gap - middle) ** 2)))
    text = f"in the brain {middle:+.3g} Hz from fMRIPrep's (median), {rest:.3g} Hz besides, r = {r:.5f}"
    numbers = {"ncc": r, "median_hz": middle, "rest_hz": rest, "affine_diff": affine}
    return Difference(False, r >= NCC and abs(middle) < 1 and affine < 1e-4, text, numbers)


def _decay(a: Path, b: Path) -> Difference:
    """Two T2* maps (s): the voxels where both are below a second, which hold brain, and how many are not in
    one of the two (fits that failed, whose values are any number)."""
    x, y = (np.asarray(load(f)[0], dtype=np.float64) for f in (a, b))
    if x.shape != y.shape:
        return Difference(False, False, f"the size {x.shape} against {y.shape}")
    good, failed = (x < 1) & (y < 1), (x < 1) != (y < 1)
    differ = int(np.count_nonzero(x != y))
    if not differ:
        return Difference(True, True, "every value")
    r = float(np.corrcoef(x[good], y[good])[0, 1])
    much = int(np.count_nonzero(np.abs(x - y)[good] > 0.01 * np.maximum(x, y)[good]))
    text = f"{differ:,} of {x.size:,} voxels differ, {much:,} by more than 1 %, {int(failed.sum()):,} fits failed in one; "
    text += f"r = 1 - {1 - r:.2g} below 1 s"
    numbers = {"ncc": r, "n_diff": differ, "more_than_1_percent": much, "failed": int(failed.sum())}
    return Difference(False, r >= NCC, text, numbers)


def _images(name: str, a: Path, b: Path) -> Difference:
    import nibabel as nb

    if name == "field map":
        return _field(a, b)
    if len(nb.load(a).shape) > 3:
        return _series(a, b)
    if "T2" in name:
        return _decay(a, b)
    labels = name.endswith(("mask", "labels")) or name == "segmentation"
    d = compare_files(a, b, "labels" if labels else "intensity")
    text = d.summary()
    if d.note:
        return Difference(False, False, d.note, {"note": d.note})
    if d.affine_diff:
        text += f"; the affines differ by {d.affine_diff:.2g}"
    if d.dtype_ref != d.dtype_test:
        text += f"; {d.dtype_ref} against {d.dtype_test}"
    if labels:
        dices = d.dice_labels or {"mask": d.dice or 0.0}
        within = all(v >= DICE.get(k, 0.9) for k, v in dices.items())
        if d.dice_labels and not d.identical:
            text += " (" + ", ".join(f"{k}: {v:.5f}" for k, v in dices.items()) + ")"
    else:
        within = d.ncc >= NCC
    exact = d.identical and d.affine_diff == 0
    return Difference(exact, exact or (within and d.affine_diff < 1e-4), text, d.to_dict())


def _gifti_files(a: Path, b: Path) -> Difference:
    """Two GIFTI files: a surface's points by how far apart they lie (mm), a measure's values one by one, and the metadata but for
    what names a computer or a time."""
    from larmorx.pipelines.larmorprepx import _gifti
    from larmorx.pipelines.larmorprepx.surfaces import _PRIVATE

    x, y = _gifti.read(a), _gifti.read(b)
    shapes = [[(v.intent, v.data.shape) for v in f.arrays] for f in (x, y)]
    if [s[1] for s in shapes[0]] != [s[1] for s in shapes[1]]:
        return Difference(False, False, f"the arrays {shapes[0]} against {shapes[1]}")
    texts, numbers, exact, within = [], {}, True, True
    for p, q in zip(x.arrays, y.arrays, strict=True):
        if np.array_equal(p.data, q.data):
            continue
        exact = False
        if p.intent == "NIFTI_INTENT_POINTSET":
            d = np.sqrt(((p.data.astype(np.float64) - q.data) ** 2).sum(axis=1))
            mean, p95, largest = float(d.mean()), float(np.percentile(d, 95)), float(d.max())
            texts.append(
                f"the points lie {mean:.3g} mm apart (95 %: {p95:.3g}, most: {largest:.3g})"
            )
            numbers |= {"mean_mm": mean, "p95_mm": p95, "max_mm": largest}
            within &= mean <= POINTS[0] and p95 <= POINTS[1]
        elif p.intent == "NIFTI_INTENT_TRIANGLE":
            texts.append("other triangles")
            within = False
        else:
            differ = int(np.count_nonzero(p.data != q.data))
            r = float(np.corrcoef(p.data.ravel(), q.data.ravel())[0, 1])
            most = float(np.abs(p.data.astype(np.float64) - q.data).max())
            texts.append(
                f"{differ:,} of {p.data.size:,} values differ, at most {most:.3g}, r = 1 - {1 - r:.2g}"
            )
            numbers |= {"ncc": r, "n_diff": differ, "max_abs": most}
            within &= r >= NCC
    own = {*_PRIVATE, "Name", "gifticlib-version", "Version", "Parent Provenance"}
    said = []
    for f in (x, y):
        entries = [("file", f.metadata), *((v.intent, v.metadata) for v in f.arrays)]
        said.append(
            {
                (k, n, v)
                for k, m in entries
                for n, v in m.items()
                if n not in own and "TAG_CMDLINE" not in n
            }
        )
    if other := said[0] ^ said[1]:
        names = sorted({n for _, n, _ in other})
        texts.append(
            f"the values are {'' if texts else 'the same, '}the metadata differ in {', '.join(names[:6])}"
        )
        numbers["metadata"] = names
    return Difference(exact, within, "; ".join(texts) or "every value and its metadata", numbers)


def _cifti_files(a: Path, b: Path) -> Difference:
    """Two CIFTI files: the words that say what each row is, and the values."""
    from larmorx.pipelines.larmorprepx._cifti import read_matrix

    (x, first), (y, second) = read_matrix(a), read_matrix(b)
    if x.shape != y.shape:
        return Difference(False, False, f"the size {x.shape} against {y.shape}")
    same = first == second
    words = "" if same else "; the words that describe the rows differ"
    if not same and first.replace("LEFT_CORTEX", "CORTEX_LEFT").replace("RIGHT_CORTEX", "CORTEX_RIGHT") == second:  # fmt: skip
        same, words = True, "; the cortex' surfaces under the format's own names (PIPE-109)"
    differ = int(np.count_nonzero((x != y) & ~(np.isnan(x) & np.isnan(y))))
    if not differ:
        return Difference(same, same, "every value" + words, {"n_diff": 0, "ncc": 1.0})
    p, q = x.astype(np.float64), y.astype(np.float64)
    r = float(np.corrcoef(p.ravel(), q.ravel())[0, 1])
    most = float(np.abs(p - q).max())
    text = f"{differ:,} of {x.size:,} values differ, at most {most:.3g}, r = 1 - {1 - r:.2g}"
    numbers: dict[str, Any] = {"ncc": r, "n_diff": differ, "max_abs": most}
    if len(p) > 2:
        p, q = p - p.mean(axis=0), q - q.mean(axis=0)
        with np.errstate(divide="ignore", invalid="ignore"):
            courses = (p * q).sum(axis=0) / np.sqrt((p**2).sum(axis=0) * (q**2).sum(axis=0))
        courses = courses[np.isfinite(courses)]
        numbers["courses"] = [float(v) for v in np.percentile(courses, [50, 5])]
        text += "; a row's time course r = {:.4f} (median), {:.4f} (5 %)".format(
            *numbers["courses"]
        )
    return Difference(False, r >= NCC, text + words, numbers)


def _linear_files(a: Path, b: Path) -> Difference:
    """Text files of rigid transforms, one or one a volume: the same text, or how far apart they
    move six points on the outside of a head."""
    if a.read_bytes() == b.read_bytes():
        return Difference(True, True, "the same text")
    from larmorx.transforms.chain import _parse_itk_text

    x, y = (np.stack([t.to_ras() for t in _parse_itk_text(f.read_text("utf-8"))]) for f in (a, b))
    if x.shape != y.shape:
        return Difference(False, False, f"{len(x)} transforms against {len(y)}")
    points = np.vstack([np.hstack([np.diag([70, 70, 75]), np.diag([-70, -110, -45])]), np.ones(6)])
    d = np.sqrt((((x - y) @ points)[:, :3] ** 2).sum(axis=1)).max(axis=1)
    mean, p95, largest = float(d.mean()), float(np.percentile(d, 95)), float(d.max())
    text = f"a head's outside moves {mean:.3g} mm (95 %: {p95:.3g}, most: {largest:.3g})"
    numbers = {"transforms": len(d), "mean_mm": mean, "p95_mm": p95, "max_mm": largest}
    return Difference(False, mean <= POINTS[0] and p95 <= POINTS[1], text, numbers)


def _tables(a: Path, b: Path) -> Difference:
    """Two tables of confounds: the same text, or how far the columns they share are apart."""
    if a.read_bytes() == b.read_bytes():
        return Difference(True, True, "the same text")
    cells = []
    for f in (a, b):
        names, *lines = (line.split("\t") for line in f.read_text("utf-8").splitlines())
        cells.append(dict(zip(names, zip(*lines, strict=True), strict=True)))
    if cells[0] == cells[1]:  # fMRIPrep's order of the squares follows the process (PIPE-43)
        return Difference(True, True, f"the same text in {len(cells[0])} columns, in another order")
    x, y = (np.genfromtxt(f, delimiter="\t", names=True, missing_values="n/a", deletechars="") for f in (a, b))  # fmt: skip
    shared = [c for c in x.dtype.names if c in y.dtype.names]
    extra = [f"{len(set(p.dtype.names) - set(shared))} {w}" for p, w in ((x, "only fMRIPrep's"), (y, "only ours"))]  # fmt: skip
    if len(x) != len(y):
        return Difference(False, False, f"{len(x)} rows against {len(y)}")
    r = {}
    for c in shared:
        good = np.isfinite(x[c]) & np.isfinite(y[c])
        if good.sum() > 2 and x[c][good].std() > 0 and y[c][good].std() > 0:
            r[c] = float(np.corrcoef(x[c][good], y[c][good])[0, 1])
    main = {k: r[k] for k in MAIN if k in r}
    worst = min(main, key=lambda k: main[k])
    fd = float(np.nanmean(np.abs(x["framewise_displacement"] - y["framewise_displacement"])))
    known = [v for k, v in r.items() if "comp_" not in k]
    text = f"{len(shared)} columns shared, {', '.join(extra)}; {worst} r = {main[worst]:.6f}, the lowest of "
    text += f"the main ones; the median of all but the components {np.median(known):.6f}"
    numbers = {"ncc": main[worst], "worst": worst, "shared": len(shared), "fd_mm": fd, "columns": r}
    return Difference(False, main[worst] >= 0.95, text, numbers)


def _fields(a: Path, b: Path) -> Difference:
    """Two JSON files: every field of fMRIPrep's but ``GeneratedBy``, which each fills with itself."""

    def read(path: Path) -> dict[str, Any]:
        # what is not the pipeline's: TemplateFlow's release, and a recorded anatomy given as our own
        text = re.sub(
            r"curated by TemplateFlow [\d.]+", "curated by TemplateFlow", path.read_text("utf-8")
        )
        return json.loads(re.sub(r'"/[^"]*/out/', '"bids::', text))

    x, y = read(a), read(b)
    differ = {k: (x[k], y.get(k)) for k in x if k != "GeneratedBy" and x[k] != y.get(k)}
    more = sorted(set(y) - set(x) - {"GeneratedBy"})
    if not differ and not more:
        return Difference(True, True, "the same fields")
    text = f"{len(differ)} fields differ: " + ", ".join(sorted(differ)[:6]) if differ else ""
    text += (
        f"{'; ' if text and more else ''}{len(more)} more: {', '.join(more[:6])}" if more else ""
    )
    return Difference(False, False, text, {"fields": {k: str(v)[:300] for k, v in differ.items()}})


def compare(name: str, recorded: Any, ours: Any) -> Difference:
    """The difference between a recorded result and ours."""
    if ours is None and recorded is not None:
        return Difference(False, False, "larmorprepx writes no such file")
    if isinstance(recorded, Path) and recorded.suffix == ".tsv":
        return _tables(recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix == ".json":
        return _fields(recorded, ours)
    if isinstance(recorded, Transform):
        return _transforms(recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix == ".gii":
        return _gifti_files(recorded, ours)
    if isinstance(recorded, Path) and recorded.name.endswith((".dscalar.nii", ".dtseries.nii")):
        return _cifti_files(recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix in (".nii", ".gz"):
        return _images(name, recorded, ours)
    if isinstance(recorded, Path) and recorded.suffix in (".txt", ".tfm"):
        return _linear_files(recorded, ours)
    if isinstance(recorded, Path):
        a, b = recorded.read_bytes(), ours.read_bytes()
        return Difference(a == b, a == b, "the same text" if a == b else "the text differs")
    if isinstance(recorded, Sequence) and isinstance(ours, Sequence):
        recorded, ours = tuple(recorded), tuple(ours)
    same = recorded == ours
    return Difference(same, same, "the same" if same else f"{recorded} against {ours}")
