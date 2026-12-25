# SPDX-License-Identifier: Apache-2.0
"""``python -P tumours.py choose|fetch|weights|measure``: real lesions with a mask of their own.

OpenNeuro's ds001226 (Aerts and others 2018, eNeuro 5(3), doi 10.1523/ENEURO.0083-18.2018; CC0) holds people with a brain
tumour and healthy partners of theirs, scanned alike; its authors give each tumour's mask, on the standard head (MNI).

``choose`` writes ``tumour_heads.json`` before anything of them is downloaded: every patient whose tumour measures 10 cm3 or
more by the dataset's table, and all eleven partners. ``fetch`` downloads what the bench reads of them (as ``new_heads.py``),
each patient's mask and the transform of their head to the standard one. ``weights`` makes each hemisphere's weight, 0 where the cortex lies in
the tumour (``lx.surface.lesion_weight``, the surfaces taken to the standard head by FreeSurfer's own linear transform), and how
far each vertex lies from the tumour along the surface.

``measure <method> ...``: nobody knows where a patient's cortex belongs, so the judge is the partners' cortex: of each hemisphere with
at least :data:`LEAST` cm2 of cortex in the tumour, the cortex up to 40 mm around it, laid on the partners': the curvature and
the thickness (as in ``measure.py``: neither is given to the registration) and the distance of the same point in two
heads, after the affine transform that fits the two whole hemispheres best without the tumour."""

from __future__ import annotations

import argparse
import hashlib
import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from common import (
    FS_HEMI,
    HEMIS,
    HERE,
    WORK,
    Locator,
    folder,
    read_surface,
    sample,
    save_json,
    vertex_areas,
    write_map,
)
from new_heads import SOURCE, fetch_into, files, get, listing

LIST = HERE / "tumour_heads.json"
DATASET = "ds001226"
#: A hemisphere counts with this much of its cortex in the tumour (cm2).
LEAST = 2.0
#: FreeSurfer's published matrix from its standard head (MNI305) to MNI152.
TO_152 = np.array(
    [
        [0.9975, -0.0073, 0.0176, -0.0429],
        [0.0146, 1.0009, -0.0024, 1.5496],
        [-0.0130, -0.0093, 0.9971, 1.1840],
        [0, 0, 0, 1],
    ]
)


def choose() -> None:
    if LIST.is_file():
        raise SystemExit(f"{LIST} is there: the choice was made")
    rows = get(f"{SOURCE}/{DATASET}/participants.tsv").decode("utf-8-sig").splitlines()
    heads = {}
    for row in rows[1:]:
        cells = [c.strip() for c in row.split("\t")]
        name, sex, age, kind, size, place = cells[:6]
        partner = name.startswith("sub-CON")
        if not partner and float(size) < 10:
            continue
        keys = files(DATASET, name, film=False)
        base = f"fmriprep/{DATASET}-fmriprep/sourcedata/freesurfer/{name}/mri/transforms/"
        moved = {k: v for k, v in listing(base).items() if k.endswith("/talairach.xfm")}
        if not keys or not moved:
            print(name, "passed over: a file lacks")
            continue
        who = {"dataset": DATASET, "subject": name, "sex": sex, "age": float(age)}
        if not partner:
            who |= {"tumour": kind, "cm3": float(size), "place": place}
        heads[f"{DATASET}-{name.removeprefix('sub-')}"] = who | {"files": keys | moved}
    save_json(LIST, {"heads": heads})
    size = sum(sum(v["files"].values()) for v in heads.values())
    print(len(heads), "heads,", sum("cm3" in v for v in heads.values()), "with a tumour,")
    print(round(size / 1e9, 2), "GB")


def mask_path(head: str) -> Path:
    return WORK / "downloads" / head / "tumour.nii"


def fetch() -> None:
    fetch_into(LIST, [])
    whole = json.loads(LIST.read_text(encoding="utf-8"))

    def one(head: str) -> None:
        v = whole["heads"][head]
        s = v["subject"]
        key = f"{DATASET}/derivatives/tumor_masks/{s}/anat/{s}_space_MNI_label-tumor.nii"
        data = get(f"{SOURCE}/{key}")
        mask_path(head).write_bytes(data)
        value = hashlib.sha256(data).hexdigest()
        assert v["sha256"].setdefault("tumour.nii", value) == value, f"{head}: the mask changed"

    with ThreadPoolExecutor(4) as pool:
        list(pool.map(one, [h for h, v in whole["heads"].items() if "cm3" in v]))
    save_json(LIST, whole)
    print("FETCHED", flush=True)


def matrix(path: Path) -> np.ndarray:
    """An MNI transform file's 3 by 4 matrix."""
    text = path.read_text().split("Linear_Transform =")[1].replace(";", " ")
    return np.vstack([np.array(text.split(), float).reshape(3, 4), [0, 0, 0, 1]])


def weights() -> None:
    from lesions import along, edges

    import larmorx as lx
    from larmorx import _core

    heads = json.loads(LIST.read_text(encoding="utf-8"))["heads"]
    for head, v in heads.items():
        if "cm3" not in v:
            continue
        d = WORK / "downloads" / head
        image = lx.io.load(mask_path(head))
        mask = np.asarray(image.data) > 0.5
        cm3 = mask.sum() * abs(np.linalg.det(image.affine[:3, :3])) / 1000
        to = TO_152 @ matrix(d / "talairach.xfm")
        said = []
        for x in HEMIS:
            pair = []
            for name in ("white", "pial"):
                path = d / f"{FS_HEMI[x]}.{name}"
                (points, faces), _ = _core.surface_read_anatomy(path)
                pair.append(lx.surface.Surface(points @ to[:3, :3].T + to[:3, 3], faces))
            known = lx.surface.lesion_weight((mask, image.affine), *pair)
            out = folder(head, x)
            write_map(out / "outside.shape.gii", known, x, "outside")
            (white, faces), _ = _core.surface_read_anatomy(d / f"{FS_HEMI[x]}.white")
            hidden = known == 0
            rim = np.full(len(known), np.inf)
            if hidden.any():
                rim = np.where(hidden, 0, along(edges(white, faces), np.flatnonzero(hidden)))
            cm2 = float(vertex_areas(white, faces)[hidden].sum()) / 100
            np.savez_compressed(out / "lesion.npz", rim=rim.astype(np.float32))
            save_json(out / "lesion.json", {"cm2": round(cm2, 2), "cm3": round(float(cm3), 2)})
            said.append(f"{x} {cm2:.1f} cm2")
        print(head, v["tumour"], v["place"], f"{v['cm3']} cm3 (mask {cm3:.1f}):", *said, flush=True)


def around(head: str, hemi: str, method: str, partners: list[str], maps: dict) -> dict:
    """The cortex up to 40 mm around the tumour of one hemisphere, laid on the partners'."""
    from measure import correlation, hemisphere, target

    out, own = hemisphere(head, hemi, method)
    xyz, mask, _ = target(hemi)
    moved, faces = read_surface(folder(head, hemi) / f"{method}.surf.gii")
    face, weight = Locator(moved, faces).find(xyz)
    with np.load(folder(head, hemi) / "lesion.npz") as z:
        rim = np.minimum(z["rim"].astype(float), 1e3)
    rim = sample(rim, faces, face, weight)
    rows = []
    for p in partners:
        other = maps[p]
        both = mask & own["cortex"] & other["cortex"]
        ring, sound = both & (rim > 0) & (rim <= 40), both & (rim > 0)
        base = np.c_[own["middle"], np.ones(len(rim))]
        fit = np.linalg.lstsq(base[sound], other["middle"][sound], rcond=None)[0]
        away = np.linalg.norm(base @ fit - other["middle"], axis=1)
        rows.append(
            {
                "curv": correlation(own["curv"][ring], other["curv"][ring]),
                "thickness": correlation(own["thickness"][ring], other["thickness"][ring]),
                "apart": float(away[ring].mean()),
                "beyond": float(away[both & (rim > 40)].mean()),
            }
        )
    row = {k: float(np.mean([r[k] for r in rows])) for k in rows[0]}
    row |= {k: out[k] for k in ("area_mean", "shape_mean", "folded")}
    return row


def measure(methods: list[str]) -> None:
    from measure import hemisphere

    heads = json.loads(LIST.read_text(encoding="utf-8"))["heads"]
    partners = [h for h, v in heads.items() if "cm3" not in v]
    whom = []
    for h, v in heads.items():
        for x in HEMIS:
            path = folder(h, x) / "lesion.json"
            if "cm3" in v and json.loads(path.read_text())["cm2"] >= LEAST:
                whom.append((h, x))
    for method in methods:
        rows = {}
        # (the partners have no lesion: a weighted run of theirs is the plain one)
        plain = method.split("-")[0]
        for x in HEMIS:
            maps = {p: hemisphere(p, x, plain)[1] for p in partners}
            for h in [h for h, y in whom if y == x]:
                rows[f"{h} {x}"] = around(h, x, method, partners, maps)
        means = {
            k: float(np.mean([r[k] for r in rows.values()])) for k in next(iter(rows.values()))
        }
        save_json(WORK / "results" / f"tumour-{method}.json", {"rows": rows, "means": means})
        print(method, len(rows), {k: round(v, 4) for k, v in means.items()}, flush=True)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("step", choices=("choose", "fetch", "weights", "measure"))
    p.add_argument("methods", nargs="*")
    a = p.parse_args()
    if a.step == "measure":
        measure(a.methods)
    else:
        {"choose": choose, "fetch": fetch, "weights": weights}[a.step]()


if __name__ == "__main__":
    main()
