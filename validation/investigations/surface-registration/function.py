# SPDX-License-Identifier: Apache-2.0
"""``python -P function.py film|follow <method> ... [--heads ...]``: function as the judge. No
registration here saw a BOLD series; one that lays the same places of two people on each other
makes their function agree.

- ``film``: eighteen people of ds000228 (twelve adults, six children) saw the same short film
  (``new_heads.py``; OpenNeuro's own fMRIPrep 21.0.2 series on each person's T1w). At each point of the
  standard: the correlation of two people's series, second by second. No model, no map and no
  choice of a contrast: the film is the clock. Saved for each pair: the mean over the cortex, and
  over the places the film drives (the quarter of the cortex where the correlation, averaged over
  every pair and every registration compared, is highest: the same places for all of them).
- ``follow``: one map a head from whatever it did in the scanner (the film, a task, rest): how closely
  each place follows the mean of the whole cortex (their correlation). Saved for each pair: the two maps'
  correlation over the cortex, after what each head's own folding explains is taken away
  (``measure.unfolded``). For the recorded heads the series are those of the fMRIPrep 25.2.6 runs.

A series is read at the person's own middle surface (straight lines between the voxels' centres, no
smoothing); a constant, fMRIPrep's slow cosines, the six motion numbers with their
derivatives, and the mean of the CSF and of the white matter are taken away (least squares).
``results/function-<film|follow>[-<name>].json``."""

from __future__ import annotations

import argparse
import csv
import itertools
import warnings
from functools import lru_cache

import nibabel as nb
import numpy as np
from common import (
    FILM,
    HEADS,
    HEMIS,
    RUNS,
    WORK,
    WS,
    Locator,
    folder,
    load_head,
    named,
    read_surface,
    sample,
    save_json,
)
from measure import correlation, target, unfolded

#: The recorded heads with a BOLD series: the fMRIPrep run, and the series (rest where there is one).
#: ds004173 has none.
RECORDED = {
    "ds000005": ("ds000005-sub-01-noreconall", "sub-01_task-mixedgamblestask_run-01"),
    "ds000228": ("ds000228-sub-pixar008-noreconall", "sub-pixar008_task-pixar"),
    "ds002422": ("ds002422-sub-02-noreconall", "sub-02_task-rest"),
    "ds005003": ("ds005003-sub-RS001-noreconall", "sub-RS001_ses-1_task-rest"),
    "ds005454": ("ds005454-sub-16-noreconall", "sub-16_task-rest"),
}
SHARE = 0.25


def places(head: str, hemi: str) -> np.ndarray:
    """The middle surface's vertices in the BOLD series' space (mm)."""
    if head in FILM:
        path = next((WORK / "downloads" / head).glob(f"*_hemi-{hemi}_midthickness.surf.gii"))
        return read_surface(path)[0]
    run, subject, _ = HEADS[head]
    # from FreeSurfer's surface coordinates to the scanner's, which fMRIPrep's T1w keeps
    mgh = nb.load(RUNS / run / "subjects" / subject / "mri/orig.mgz")
    to = mgh.affine @ np.linalg.inv(mgh.header.get_vox2ras_tkr())
    return load_head(head, hemi).maps["middle"] @ to[:3, :3].T + to[:3, 3]


def files(head: str):
    """The BOLD series on the T1w and its confounds."""
    if head in FILM:
        base = WORK / "downloads" / head
        return (
            next(base.glob("*space-T1w_desc-preproc_bold.nii.gz")),
            next(base.glob("*desc-confounds_timeseries.tsv")),
        )
    run, name = RECORDED[head]
    base = WS / "oracles/fmriprep-25.2.6" / run / "out"
    return (
        next(base.rglob(f"{name}_space-T1w_desc-preproc_bold.nii.gz")),
        next(base.rglob(f"{name}_desc-confounds_timeseries.tsv")),
    )


def nuisance(path) -> np.ndarray:
    with open(path, encoding="utf-8") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    motion = [f"{a}_{b}" for a in ("trans", "rot") for b in "xyz"]
    names = [*motion, *(f"{m}_derivative1" for m in motion), "csf", "white_matter"]
    names += [c for c in rows[0] if c.startswith("cosine")]
    # (a derivative's first value is "n/a")
    table = [[0.0 if r[c] == "n/a" else float(r[c]) for c in names] for r in rows]
    x = np.array(table)
    x = (x - x.mean(0)) / np.maximum(x.std(0), 1e-12)
    return np.c_[np.ones(len(x)), x]


@lru_cache(maxsize=1)
def volumes(head: str) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    bold, confounds = files(head)
    image = nb.load(bold)
    x = nuisance(confounds)
    return np.asarray(image.dataobj, np.float32), np.linalg.inv(image.affine), x


@lru_cache(maxsize=2)
def series(head: str, hemi: str) -> np.ndarray:
    """Each vertex's series (vertices, time), cleaned, mean 0 and spread 1 (0 where there is none)."""
    data, inverse, x = volumes(head)
    v = places(head, hemi) @ inverse[:3, :3].T + inverse[:3, 3]
    low = np.floor(v).astype(int)
    out = np.zeros((len(v), data.shape[3]), np.float32)
    inside = ((low >= 0) & (low + 1 < data.shape[:3])).all(1)
    w = v - low
    for corner in itertools.product((0, 1), repeat=3):
        c = np.array(corner)
        much = np.where(c == 1, w, 1 - w).prod(1).astype(np.float32)
        at = low[inside] + c
        out[inside] += much[inside, None] * data[at[:, 0], at[:, 1], at[:, 2]]
    known = out.mean(1) > 0.3 * np.median(out.mean(1))
    y = out.T.astype(np.float64)
    y -= x @ np.linalg.lstsq(x, y, rcond=None)[0]
    spread = y.std(0)
    y /= np.where(spread > 0, spread, 1)
    y[:, ~known | (spread == 0)] = 0
    return y.T.astype(np.float32)


def on_standard(head: str, hemi: str, method: str):
    """Where the standard's vertices lie in the head's mesh, and which of them are cortex."""
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    face, weight = Locator(moved, faces).find(target(hemi)[0])
    cortex = sample(load_head(head, hemi).maps["cortex"].astype(float), faces, face, weight)
    return faces[face], weight.astype(np.float32), cortex > 0.999


def film(methods: list[str], heads: list[str]) -> dict:
    out: dict = {m: {} for m in methods}
    for hemi in HEMIS:
        mask = target(hemi)[1]
        kept = {}
        rows, known = {m: [] for m in methods}, {m: [] for m in methods}
        for h in heads:
            own = series(h, hemi)
            for m in methods:
                corner, weight, cortex = on_standard(h, hemi, m)
                s = np.einsum("ijk,ij->ik", own[corner[mask]], weight[mask])
                spread = np.linalg.norm(s, axis=1)
                known[m].append(cortex[mask] & (spread > 0))
                rows[m].append((s / np.maximum(spread, 1e-12)[:, None]).astype(np.float32))
        for m in methods:
            pairs = {}
            for i, j in itertools.combinations(range(len(heads)), 2):
                r = np.einsum("ij,ij->i", rows[m][i], rows[m][j])
                both = known[m][i] & known[m][j]
                pairs[f"{heads[i]} {heads[j]} {hemi}"] = np.where(both, r, np.nan)
            kept[m] = pairs
            print("film", hemi, m, round(float(np.nanmean(list(pairs.values()))), 4), flush=True)
        # the places the film drives, the same for every registration
        with np.errstate(invalid="ignore"), warnings.catch_warnings():
            warnings.simplefilter("ignore", RuntimeWarning)  # (places no pair has)
            level = np.mean([np.nanmean(list(p.values()), axis=0) for p in kept.values()], axis=0)
        driven = level >= np.nanquantile(level, 1 - SHARE)
        for m, pairs in kept.items():
            for k, r in pairs.items():
                out[m][k] = {
                    "film_all": float(np.nanmean(r)),
                    "film": float(np.nanmean(r[driven])),
                }
    return out


def follow(methods: list[str], heads: list[str]) -> dict:
    out: dict = {m: {} for m in methods}
    maps: dict = {}
    for h in heads:
        both = [series(h, x) for x in HEMIS]
        cortex = [load_head(h, x).maps["cortex"] for x in HEMIS]
        mean = np.concatenate([s[c] for s, c in zip(both, cortex, strict=True)]).mean(0)
        mean = (mean - mean.mean()) / mean.std()
        for x, s in zip(HEMIS, both, strict=True):
            maps[h, x] = (s @ mean / len(mean)).astype(np.float64)
    for hemi in HEMIS:
        mask = target(hemi)[1]
        for m in methods:
            rows, known = {}, {}
            for h in heads:
                corner, weight, cortex = on_standard(h, hemi, m)
                head = load_head(h, hemi)
                at = {
                    k: np.einsum("ij,ij->i", v[corner], weight)
                    for k, v in (
                        ("map", maps[h, hemi]),
                        ("sulc", head.maps["sulc"]),
                        ("curv", head.maps["curv"]),
                    )
                }
                known[h] = mask & cortex & (at["map"] != 0)
                rows[h] = unfolded(at["map"], at["sulc"], at["curv"], known[h])
            for a, b in itertools.combinations(heads, 2):
                both = known[a] & known[b]
                out[m][f"{a} {b} {hemi}"] = {"follow": correlation(rows[a][both], rows[b][both])}
    return out


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("what", choices=("film", "follow"))
    p.add_argument("methods", nargs="+")
    p.add_argument("--heads", nargs="*")
    p.add_argument("--save-as", default="")
    a = p.parse_args()
    heads = named(a.heads or (["film"] if a.what == "film" else list(RECORDED)))
    out = (film if a.what == "film" else follow)(a.methods, heads)
    save_json(WORK / "results" / f"function-{a.what}{a.save_as}.json", {"pairs": out})
    for m, pairs in out.items():
        for k in next(iter(pairs.values())):
            print(a.what, m, k, round(float(np.mean([v[k] for v in pairs.values()])), 4))


if __name__ == "__main__":
    main()
