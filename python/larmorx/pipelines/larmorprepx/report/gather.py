# SPDX-License-Identifier: Apache-2.0
"""The content of a report: every number and every array of the page, from a folder of derivatives.

:func:`gather` gives a dictionary for the page (its ``doc``) and the arrays as text (:class:`.pack.Blobs`). What stands in it for the
page's viewers:

- an *image* has its grid (a matrix from voxels to millimetres of the space it lies in). A *layer* names an image and, when it lies in another
  space than the viewer's, the matrix that carries it there. A run stays on its own voxels: the viewer lays it on the T1w by its
  registration, so what is seen is what was measured.
- the T1w and the field map's reference are kept only within :data:`MARGIN` mm of the brain: enough to see whether the mask misses
  something, and no face (docs/larmorprepx/report.md).
- a run's *film* is the change of every voxel in every volume, in whole steps of a part of its own noise; the carpet, the volumes and a
  voxel's course on the page are all read from it.
"""

from __future__ import annotations

import json
import logging
import re
from collections.abc import Callable, Mapping, Sequence
from itertools import permutations
from pathlib import Path
from typing import Any

import numpy as np

from larmorx import __version__
from larmorx.pipelines.larmorprepx import _gifti
from larmorx.pipelines.larmorprepx.confounds import select_cols
from larmorx.pipelines.larmorprepx.report import measure, regions
from larmorx.pipelines.larmorprepx.report.folder import File, Folder, Run
from larmorx.pipelines.larmorprepx.report.grids import (
    Grid,
    apply,
    blurred,
    centres,
    grown,
    itk_affine,
    load,
    sample,
    voxel_sizes,
)
from larmorx.pipelines.larmorprepx.report.pack import Blobs, columns, ordered_mesh, rounded
from larmorx.pipelines.larmorprepx.templates import Space, TemplateError, Templates

__all__ = ["MARGIN", "gather"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")
#: How much of the head around the brain is kept (mm).
MARGIN = 10.0
#: The most numbers in one run's film, and in all of them together: above it voxels are joined within their slice.
FILM, FILMS = 14_000_000, 60_000_000
#: Which voxels are joined, in the order tried (along the slice's two axes, and across the slices).
JOINED = ((1, 1, 1), (2, 2, 1), (3, 3, 1), (3, 3, 2), (4, 4, 2), (5, 5, 3), (6, 6, 4), (8, 8, 5))
#: The groups of the carpet, from top to bottom: a code, its name.
GROUPS = {
    1: "Left cortex", 2: "Right cortex", 3: "Grey matter", 4: "Deep grey matter", 5: "Left cerebellum", 6: "Right cerebellum",
    7: "Brainstem", 8: "White matter", 9: "Fluid", 10: "Rest of the mask", 11: "Rim around the brain",
}  # fmt: skip
#: FreeSurfer's structures by these groups.
_STRUCTURES = {
    1: (3,), 2: (42,), 4: (10, 11, 12, 13, 17, 18, 26, 28, 49, 50, 51, 52, 53, 54, 58, 60), 5: (7, 8), 6: (46, 47),
    7: (16,), 8: (2, 41, 77, 85, 251, 252, 253, 254, 255), 9: (4, 5, 14, 15, 24, 31, 43, 44, 63, 72),
}  # fmt: skip


def _r(value: float | None, digits: int = 4) -> float | None:
    """A number for the page's own text (the data are kept apart, whole)."""
    if value is None or not np.isfinite(value):
        return None
    return float(f"{float(value):.{digits}g}")


def _matrix(m: np.ndarray) -> list[list[float]]:
    return [[round(float(v), 7) for v in row] for row in np.asarray(m)[:3]]


def frame(affine: np.ndarray) -> list[list[float]]:
    """The three directions a viewer cuts along: the image's own axes, named and turned as near as can be to right, front and
    above. As columns of a matrix from the viewer's millimetres to the space's."""
    axes = np.asarray(affine)[:3, :3] / voxel_sizes(affine)
    best = max(permutations(range(3)), key=lambda p: sum(abs(axes[r, c]) for r, c in enumerate(p)))
    out = np.stack([axes[:, c] * np.sign(axes[r, c]) for r, c in enumerate(best)], axis=1)
    return [[round(float(v), 7) for v in row] for row in out]


class Gatherer:
    """One participant's content on the way. ``doc``: what is said; ``blobs``: the arrays."""

    def __init__(self, folder: Folder, templates: Templates | None, n_threads: int) -> None:
        self.folder, self.templates, self.n_threads = folder, templates, n_threads
        self.blobs = Blobs()
        self.images: dict[str, Any] = {}
        self.measured: dict[str, Any] = {}
        self.left_out: list[str] = []
        self.record, self.messages = folder.log()
        self.t1w = self._anat("T1w", desc="preproc")
        self.mask = self._anat("mask", np.uint8, desc="brain")
        self.maps = {
            k: load(f.path, n_threads=n_threads)
            for k in ("GM", "WM", "CSF")
            if (f := folder.anat("probseg", label=k)) is not None
        }
        self.edge: measure.Boundary | None = None
        if {"GM", "WM"} <= self.maps.keys():
            self.edge = measure.boundary(self.maps["WM"], self.maps["GM"])

    def _anat(self, suffix: str, dtype: Any = np.float32, **wanted: Any) -> Grid:
        found = self.folder.anat(suffix, **wanted)
        assert found is not None  # (Folder.read has looked)
        return load(found.path, dtype, self.n_threads)

    def _optional(self, suffix: str, dtype: Any, **wanted: Any) -> Grid | None:
        found = self.folder.anat(suffix, **wanted)
        return None if found is None else load(found.path, dtype, self.n_threads)

    # -- images -----------------------------------------------------------------------------------

    def picture(self, name: str, image: Grid, words: str, *, top: float | None = None, keep: np.ndarray | None = None) -> str:  # fmt: skip
        """A grey image in 255 steps up to ``top`` (the 99.9th percentile of what is above zero), within ``keep``. It is looked at: no
        number is read from it."""
        data = np.nan_to_num(image.data) if keep is None else np.where(keep, image.data, 0)
        if top is None:
            above = data[data > 0]
            top = float(np.percentile(above, 99.9)) if above.size else 1.0
        step = top / 255
        made = self.blobs.volume(name, image.like(rounded(np.maximum(data, 0), step, np.uint8)), step=_r(step, 6) or 1.0)  # fmt: skip
        self.images[name] = {**made, "name": words, "kind": "picture", "top": 255}
        return name

    def numbers(self, name: str, image: Grid, words: str, unit: str, step: float, keep: np.ndarray, **more: Any) -> str:  # fmt: skip
        """An image of numbers that are read: kept in steps of the last digit shown."""
        whole = np.where(keep & np.isfinite(image.data), rounded(np.where(keep, image.data, 0), step, np.int16), 0)  # fmt: skip
        made = self.blobs.volume(name, image.like(whole), step=step)
        self.images[name] = {**made, "name": words, "kind": "numbers", "unit": unit, **more}
        return name

    def labels(self, name: str, image: Grid, words: str, **more: Any) -> str:
        made = self.blobs.volume(name, image, smooth=False)
        self.images[name] = {**made, "name": words, "kind": "labels", **more}
        return name

    # -- the anatomy ------------------------------------------------------------------------------

    def anatomy(self) -> dict[str, Any]:
        t1w, mask = self.t1w, self.mask
        near = grown(mask.data > 0, mask.sizes, MARGIN)
        inside = t1w.data[mask.data > 0]
        top = float(np.percentile(inside, 99.9))
        self.picture("t1w", t1w, "T1w", top=top, keep=near)
        self.labels("mask", mask, "Brain mask")
        layers = [{"image": "mask", "codes": {"1": "Brain mask"}}]
        if (tissues := self._optional("dseg", np.uint8, desc=None)) is not None:
            self.labels("tissues", tissues, "Tissues")
        names = self._names()
        for desc, words in (("aseg", "Structures"), ("aparcaseg", "Structures and parcels")):
            found = self._optional("dseg", np.int32, desc=desc)
            if found is None:
                continue
            codes = np.unique(found.data)
            codes = codes[codes != 0]
            place = np.zeros(int(codes.max(initial=0)) + 1, np.int64)
            place[codes] = np.arange(1, len(codes) + 1)
            table = [list(names.get(int(c), (f"Structure {c}", "#888888"))) for c in codes]
            self.labels(desc, found.like(place[found.data]), words, table=table)
            if desc == "aseg":
                self.structures: Grid | None = found
        self.measured |= {
            "brain_ml": float((mask.data > 0).sum()) * mask.voxel / 1000,
            "tissues_ml": measure.tissues(self.maps),
        }
        if {"GM", "WM"} <= self.maps.keys():
            self.measured |= measure.contrast(t1w, self.maps["GM"], self.maps["WM"])
        index = np.argwhere(mask.data > 0)
        centre = apply(t1w.affine, index.mean(axis=0)[None])[0]
        turn = np.array(frame(t1w.affine))
        corners = apply(t1w.affine, np.array([index.min(axis=0), index.max(axis=0)], np.float64))
        reach = np.abs((corners - centre) @ turn).max(axis=0) + MARGIN
        at = centre + turn @ np.array([0.22 * reach[0], 0.0, 0.05 * reach[2]])
        about = self.record.get("Anatomy", {})
        return {
            "frame": frame(t1w.affine),
            "centre": [round(float(v), 2) for v in centre],
            "reach": [round(float(v), 1) for v in reach],
            "at": [round(float(v), 2) for v in at],
            "layers": layers,
            "size": list(t1w.data.shape),
            "voxel": [_r(v) for v in t1w.sizes],
            "images": about.get("Images"),
            "left_out": about.get("LeftOut"),
            "header": about.get("HeaderNote"),
        }

    structures: Grid | None = None

    def _names(self) -> dict[int, tuple[str, str]]:
        """The structures' names and colours, from the folder's own table."""
        for name in ("desc-aparcaseg_dseg.tsv", "desc-aseg_dseg.tsv"):
            try:
                rows = (self.folder.root / name).read_text(encoding="utf-8").splitlines()[1:]
            except OSError:
                continue
            out = {}
            for row in rows:
                code, label, colour = [*row.split("\t"), "", ""][:3]
                if code.isdigit():
                    out[int(code)] = (label.strip('"'), colour or "#888888")
            return out
        return {}

    # -- the template -----------------------------------------------------------------------------

    def template(self) -> list[dict[str, Any]]:
        """The T1w on each template it was written on, beside the template's own head."""
        out = []
        for i, (name, which) in enumerate(self.folder.standard()):
            image = self._anat("T1w", desc="preproc", **which)
            mask = self._optional("mask", np.uint8, desc="brain", **which)
            inside = image.data != 0 if mask is None else mask.data > 0
            key = f"std{i}"
            entry: dict[str, Any] = {
                "name": name, "template": which["space"], "frame": frame(image.affine),
                "own": self.picture(f"{key}-t1w", image, "T1w of the participant", keep=inside),
            }  # fmt: skip
            tissues = self._optional("dseg", np.uint8, desc=None, **which)
            if tissues is not None:
                entry["tissues"] = self.labels(f"{key}-tissues", tissues, "Tissues of the participant")  # fmt: skip
            entry["outline"] = self.labels(f"{key}-mask", image.like(inside.astype(np.uint8)), "Brain mask of the participant")  # fmt: skip
            index = np.argwhere(inside)
            entry["centre"] = [round(float(v), 2) for v in apply(image.affine, index.mean(axis=0)[None])[0]]  # fmt: skip
            corners = apply(image.affine, np.array([index.min(axis=0), index.max(axis=0)], np.float64))  # fmt: skip
            entry["reach"] = [round(float(v), 1) for v in np.abs(np.diff(corners, axis=0)[0]) / 2 + 8]  # fmt: skip
            head = self._head(which, image)
            if head is not None:
                there, brain = head
                entry["head"] = self.picture(f"{key}-head", there, f"Template {which['space']}", keep=brain > 0)  # fmt: skip
                found = measure.shifts(image, there, inside & (brain > 0))
                part = tuple(slice(1, None, max(1, round(4 / s))) for s in image.sizes)
                thin = image.affine.copy()
                thin[:3, 3] = apply(image.affine, np.ones((1, 3)))[0]
                thin[:3, :3] = image.affine[:3, :3] * [s.step for s in part]
                shown = Grid(found["map"][part], thin)
                self.numbers(f"{key}-shift", shown, "How far each part would have to move to fit the template best", "mm", 0.1, np.isfinite(shown.data), range=[0, 6], smooth=True)  # fmt: skip
                entry["shift"] = f"{key}-shift"
                numbers = {k: v for k, v in found.items() if k != "map"}
                numbers["mask_dice"] = measure.overlap(inside, brain)
                worst = np.nan_to_num(np.where(inside, found["map"], 0))
                worst = blurred(worst, 4 / image.sizes)
                entry["worst"] = [round(float(v), 1) for v in apply(image.affine, np.array(np.unravel_index(int(worst.argmax()), worst.shape), np.float64)[None])[0]]  # fmt: skip
                if i == 0:
                    self.measured["template"] = {"space": name, **numbers}
                entry["numbers"] = {k: _r(v) for k, v in numbers.items()}
            entry |= self._warp(which["space"])
            out.append(entry)
        return out

    def _head(self, which: Mapping[str, str], like: Grid) -> tuple[Grid, np.ndarray] | None:
        """The template's T1w and brain mask on the grid of ``like``, ``None`` when they are not to be had."""
        if self.templates is None:
            return None
        res = which.get("res", "")
        try:
            space = Space(which["space"], which.get("cohort"))
            head = self.templates.head(space, int(res) if res.isdigit() else 1)
        except (TemplateError, OSError, ValueError) as exc:
            _LOGGER.warning("the report has no head of %s to compare with: %s", which["space"], exc)
            self.left_out.append(f"The template {which['space']} was not to be had, so the T1w is shown alone there")  # fmt: skip
            return None
        there = load(head.head, n_threads=self.n_threads)
        brain = load(head.brain_mask, np.uint8, self.n_threads)
        if there.data.shape != like.data.shape or not np.allclose(there.affine, like.affine, atol=1e-3):  # fmt: skip
            points = centres(like.data.shape, like.affine)
            there = like.like(sample(there, points, n_threads=self.n_threads).reshape(like.data.shape))  # fmt: skip
            brain = like.like(sample(brain, points, order=0, n_threads=self.n_threads).reshape(like.data.shape))  # fmt: skip
        return there, brain.data

    def _warp(self, space: str) -> dict[str, Any]:
        """The way between the T1w and the template as two coarse grids of points (6 mm), for one crosshair in both."""
        from larmorx.transforms import load_transforms

        out: dict[str, Any] = {}
        for word, of, to, inside in (
            # (an image goes from A to B by the way of B's points to A's)
            ("to_template", space, "T1w", self.mask),
            ("from_template", "T1w", space, None),
        ):
            found = self.folder.anat("xfm", from_=of, to=to, ending=".h5")
            if found is None:
                return {}
            if inside is None:
                corners = np.array([[-80.0, -114, -76], [80, 82, 90]])
            else:
                index = np.argwhere(inside.data > 0)
                box = np.array(np.meshgrid(*zip(index.min(axis=0), index.max(axis=0), strict=True))).reshape(3, -1).T  # fmt: skip
                points = apply(inside.affine, box.astype(np.float64))
                corners = np.array([points.min(axis=0) - 6, points.max(axis=0) + 6])
            shape = np.ceil((corners[1] - corners[0]) / 6).astype(int) + 1
            grid = np.diag([6.0, 6, 6, 1])
            grid[:3, 3] = corners[0]
            points = centres(shape, grid)
            moved = load_transforms([found.path]).map(points, n_threads=self.n_threads)
            step = np.rint((moved - points) / 0.05).astype(np.int64)
            # (x fastest, one coordinate after the other)
            order = np.arange(len(points)).reshape(shape).ravel(order="F")
            out[word] = {
                **self.blobs.whole(f"{space}-{word}", columns(step[order]), along=True),
                "grid": [int(v) for v in shape], "origin": [round(float(v), 3) for v in corners[0]], "spacing": 6, "step": 0.05,
            }  # fmt: skip
        return out

    # -- the surfaces -----------------------------------------------------------------------------

    def surfaces(self) -> dict[str, Any] | None:
        """Both hemispheres' white, outer and inflated surfaces with the maps on them, every vertex of them."""
        out: dict[str, Any] = {"halves": {}}
        area, thick, holes, counts = 0.0, [], None, 0
        freesurfer = self.folder.freesurfer()
        for h in "LR":
            shapes = {k: self.folder.anat(k, hemi=h, desc=None, ending=".surf.gii") for k in ("white", "pial", "inflated", "sphere")}  # fmt: skip
            if any(v is None for v in shapes.values()):
                return None
            points: dict[str, np.ndarray] = {}
            faces = np.empty((0, 3), np.int64)
            for k, f in shapes.items():
                assert f is not None
                gifti = _gifti.read(f.path)
                points[k], faces = (np.asarray(a.data) for a in gifti.arrays[:2])
            order, triangles = ordered_mesh(faces, points["sphere"])
            half: dict[str, Any] = {
                "vertices": len(order), "triangles": len(triangles),
                "faces": self.blobs.whole(f"faces-{h}", np.diff(columns(triangles).reshape(3, -1), axis=1, prepend=0)), "shapes": {}, "maps": {},
            }  # fmt: skip
            for k in ("white", "pial", "inflated"):
                whole = np.rint(points[k][order] / 0.01).astype(np.int64)
                half["shapes"][k] = {**self.blobs.whole(f"{k}-{h}", np.diff(columns(whole).reshape(3, -1), axis=1, prepend=0)), "step": 0.01}  # fmt: skip
            cortex = np.ones(len(order), bool)
            if (f := self.folder.anat("mask", hemi=h, desc="cortex", ending=".label.gii")) is not None:  # fmt: skip
                cortex = np.asarray(_gifti.read(f.path).arrays[0].data).ravel() > 0
            half["cortex"] = self.blobs.whole(f"cortex-{h}", cortex[order].astype(np.uint8))
            for k, step in (("sulc", 0.01), ("curv", 0.001), ("thickness", 0.001)):
                f = self.folder.anat(k, hemi=h, ending=".shape.gii")
                if f is None:
                    continue
                values = np.asarray(_gifti.read(f.path).arrays[0].data).ravel()
                half["maps"][k] = {**self.blobs.whole(f"{k}-{h}", rounded(values[order], step, np.int16)), "step": step}  # fmt: skip
                if k == "thickness":
                    thick.append(values[cortex])
            half |= self._parcels(h, points, faces, order, freesurfer)
            a, b, c = (points["white"][faces[:, k]].astype(np.float64) for k in range(3))
            size = np.linalg.norm(np.cross(b - a, c - a), axis=1) / 2
            area += float(size[cortex[faces].all(axis=1)].sum())
            counts += len(order)
            out["halves"][h] = half
        if freesurfer is not None and (table := freesurfer / "stats/aseg.stats").is_file():
            found = re.search(r"# Measure SurfaceHoles, SurfaceHoles, [^,]*, (\d+)", table.read_text(encoding="utf-8", errors="replace"))  # fmt: skip
            holes = None if found is None else int(found[1])
        self.measured["surfaces"] = {
            "area_cm2": area / 100, "thickness_mm": float(np.mean(np.concatenate(thick))) if thick else None, "holes": holes, "vertices": counts,
        }  # fmt: skip
        return out

    def _parcels(self, h: str, points: Mapping[str, np.ndarray], faces: np.ndarray, order: np.ndarray, freesurfer: Path | None) -> dict[str, Any]:  # fmt: skip
        """The Desikan-Killiany parcel of each vertex: FreeSurfer's own annotation when its folder is there, else what the
        segmentation holds in the middle of the cortex, a vertex between others' parcels given the one most of its neighbours are of."""
        names: list[list[str]] = []
        if freesurfer is not None and (path := freesurfer / f"label/{'lh' if h == 'L' else 'rh'}.aparc.annot").is_file():  # fmt: skip
            from larmorx.freesurfer.formats import read_annotation

            made = read_annotation(path)
            which = np.asarray(made.regions)
            names = [["", "#888888"] for _ in range(max(made.names, default=-1) + 1)]
            for k, name in made.names.items():
                names[k] = [name, "#{:02x}{:02x}{:02x}".format(*made.colors[k][:3])]
        else:
            segmentation = self._optional("dseg", np.int32, desc="aparcaseg")
            if segmentation is None:
                return {}
            which = np.full(len(order), -1)
            base = 1000 if h == "L" else 2000
            for depth in (0.5, 0.3, 0.7, 0.1, 0.9):
                left = np.flatnonzero(which < 0)
                at = points["white"][left] * (1 - depth) + points["pial"][left] * depth
                found = sample(segmentation, at, order=0) - base
                good = (found > 0) & (found < 100)
                which[left[good]] = found[good]
            which = _agreed(which, faces)
            table = self._names()
            top = int(which.max(initial=0))
            names = [list(table.get(base + k, ("", "#888888"))) for k in range(top + 1)]
        return {"parcels": self.blobs.whole(f"parcels-{h}", np.maximum(which, -1)[order] + 1), "names": names}  # fmt: skip

    # -- the field maps ---------------------------------------------------------------------------

    def fieldmaps(self) -> list[dict[str, Any]]:
        out = []
        kinds = self.record.get("Anatomy", {}).get("FieldMaps", {})
        for key, files in self.folder.fieldmaps().items():
            field = load(files["field"].path, n_threads=self.n_threads)
            about = files["field"].about()
            mask = load(files["mask"].path, np.uint8, self.n_threads).data > 0 if "mask" in files else field.data != 0  # fmt: skip
            near = grown(mask, field.sizes, MARGIN)
            name = f"fmap-{key}"
            top = float(np.ceil(np.percentile(np.abs(field.data[mask]), 99) / 10) * 10) or 10.0
            self.numbers(name, field, "Field", "Hz", 0.1, near, range=[-top, top], diverging=True)
            entry: dict[str, Any] = {
                "id": key, "field": name, "frame": frame(field.affine), "mask": self.labels(f"{name}-mask", field.like(mask.astype(np.uint8)), "Brain mask of the field map"),
                "for": [re.sub(r"_(echo-\d+_)?bold\.nii(\.gz)?$", "", Path(p).name).split("_", 1)[-1] for p in about.get("IntendedFor", []) if isinstance(p, str)],
                "sources": [Path(p).name for p in about.get("RawSources", [])], "kind": next((v for k, v in kinds.items() if re.sub(r"[^a-zA-Z0-9]", "", k) == key), None),
            }  # fmt: skip
            if "reference" in files:
                reference = load(files["reference"].path, n_threads=self.n_threads)
                entry["reference"] = self.picture(f"{name}-reference", reference, "Reference image of the field map", keep=near if near.shape == reference.data.shape else None)  # fmt: skip
            inside = field.data[mask]
            entry["numbers"] = {
                "low": _r(float(np.percentile(inside, 1))), "high": _r(float(np.percentile(inside, 99))), "spread": _r(float(inside.std())),
            }  # fmt: skip
            index = np.argwhere(mask)
            entry["centre"] = [round(float(v), 2) for v in apply(field.affine, index.mean(axis=0)[None])[0]]  # fmt: skip
            out.append(entry)
        return out

    # -- the functional runs ----------------------------------------------------------------------

    def runs(self) -> list[dict[str, Any]]:
        found = [r for r in self.folder.runs() if r.find("boldref", desc="coreg") is not None]
        self.measured["runs"] = {}
        most = min(FILM, FILMS // max(len(found), 1))
        return [self._run(i, r, most) for i, r in enumerate(found)]

    def _run(self, i: int, run: Run, most: int) -> dict[str, Any]:
        key, n = f"run{i}", self.n_threads
        about = self.record.get("Runs", {}).get(run.name, {})
        measured: dict[str, Any] = {}
        self.measured["runs"][run.name] = measured
        entry: dict[str, Any] = {"id": key, "name": run.name, "about": about}

        def grid(suffix: str, dtype: Any = np.float32, **wanted: Any) -> Grid | None:
            f = run.find(suffix, **wanted)
            return None if f is None else load(f.path, dtype, n)

        reference = grid("boldref", desc="coreg")
        assert reference is not None
        mask = grid("mask", np.uint8, desc="brain", space=None)
        inside = reference.data > 0 if mask is None else mask.data > 0
        entry["reference"] = self.picture(f"{key}-reference", reference, "Reference image of the run")  # fmt: skip
        entry["mask"] = self.labels(f"{key}-mask", reference.like(inside.astype(np.uint8)), "Brain mask of the run")  # fmt: skip
        if (before := grid("boldref", desc="hmc")) is not None:
            entry["before"] = self.picture(f"{key}-before", before, "Reference image before the correction")  # fmt: skip
        way = run.find("xfm", from_="boldref", to="T1w", ending=".txt")
        place = np.eye(4)
        if way is not None:
            there = itk_affine(way.path)
            place = np.linalg.inv(there)
            measured["coverage"] = measure.coverage(self.mask, reference, there, inside)
            if self.edge is not None:
                p = measure.better_place(reference, self.edge, there, n_threads=n)
                measured["place"] = {"cost": p.cost, "best": p.best, "distance": p.distance}
                if before is not None and run.find("xfm", from_="boldref", desc="fmap", ending=".txt") is not None:  # fmt: skip
                    measured["correction"] = measure.correction(before, reference, inside, self.edge, there, n_threads=n)  # fmt: skip
        entry["place"] = _matrix(place)
        # the viewer's directions for the run: its own slices
        entry["frame"] = frame(place @ reference.affine)
        entry["voxel"] = [_r(v) for v in reference.sizes]
        entry["size"] = list(reference.data.shape)
        if (decay := grid("T2starmap", space="boldref")) is not None and decay.data.shape == inside.shape:  # fmt: skip
            entry |= self._decay(key, decay, inside, place, measured)
        for f in run.files:
            if f.suffix == "xfm" and f.entities.get("desc") == "fmap" and f.ending == ".txt":
                entry["fieldmap"] = {"id": f.entities["to"], "place": _matrix(place @ itk_affine(f.path))}  # fmt: skip
        table_file = run.find("timeseries", desc="confounds", ending=".tsv")
        table = {} if table_file is None else measure.read_table(table_file.path)
        if table and table_file is not None:
            measured["motion"] = measure.motion(table)
            entry |= self._signals(key, table_file, table)
        entry["repetition"] = about.get("RepetitionTime") or self._repetition(run)
        entry |= self._film(key, run, reference, inside, place, measured, most, entry["repetition"], entry.get("components", {}))  # fmt: skip
        entry["numbers"] = json.loads(json.dumps(measured), parse_float=lambda v: _r(float(v)))
        return entry

    def _repetition(self, run: Run) -> float | None:
        for f in run.files:
            if f.suffix == "bold" and (tr := f.about().get("RepetitionTime")):
                return float(tr)
        return None

    def _decay(self, key: str, decay: Grid, inside: np.ndarray, place: np.ndarray, measured: dict[str, Any]) -> dict[str, Any]:  # fmt: skip
        """T2* of a run with several echoes (ms): its map, and how often each value is found in the grey matter."""
        ms = decay.data * 1000
        out: dict[str, Any] = {"decay": self.numbers(f"{key}-decay", decay.like(ms), "T2*", "ms", 0.1, inside & (ms > 0), range=[0, 100])}  # fmt: skip
        if "GM" in self.maps:
            grey = sample(self.maps["GM"], centres(ms.shape, place @ decay.affine, inside), n_threads=self.n_threads) > 0.8  # fmt: skip
            values = ms[inside][grey & (ms[inside] > 0)]
            if len(values):
                measured["t2star_ms"] = float(np.median(values))
                counts, _ = np.histogram(values, bins=50, range=(0, 100))
                out["decays"] = {"counts": [int(c) for c in counts], "width": 2, "above": int((values > 100).sum())}  # fmt: skip
        return out

    def _signals(self, key: str, file: File, table: Mapping[str, np.ndarray]) -> dict[str, Any]:
        """The run's columns, but those that are other columns' differences and squares and the marks of single volumes."""
        names = [n for n in table if not re.search(r"_derivative1|_power2|^(motion|non_steady_state)_outlier", n)]  # fmt: skip
        marks = sorted({int(np.flatnonzero(v)[0]) for n, v in table.items() if n.startswith("motion_outlier") and v.any()})  # fmt: skip
        unsteady = sum(n.startswith("non_steady_state_outlier") for n in table)
        about = file.about()
        shares: dict[str, list[tuple[int, float, bool]]] = {}
        for name, said in about.items():
            if isinstance(said, dict) and "CumulativeVarianceExplained" in said:
                kind = {"CSF": "fluid", "WM": "white matter", "combined": "fluid and white matter", "Edge": "rim"}.get(str(said.get("Mask")), "most variance")  # fmt: skip
                order = int(re.sub(r"\D", "", name) or 0) + (
                    10**6 if name.startswith("dropped") else 0
                )
                shares.setdefault(kind, []).append((order, float(said["CumulativeVarianceExplained"]), bool(said.get("Retained"))))  # fmt: skip
        parts = {}
        for kind, rows in shares.items():
            values = sorted(v for _, v, _ in rows)
            parts[kind] = {"share": [round(v, 5) for v in values], "kept": sum(k for _, _, k in rows)}  # fmt: skip
        chosen = [c for c in select_cols(file.path) if c in names]
        fd = table.get("framewise_displacement")
        worst = {} if fd is None or not np.isfinite(fd).any() else {"worst": int(np.nanargmax(fd))}
        return {
            **worst, "volumes": len(next(iter(table.values()))),
            "signals": {"names": names, **self.blobs.numbers(f"{key}-signals", np.stack([table[c] for c in names]))},
            "marked": marks, "unsteady": unsteady, "components": parts, "correlated": self._correlated(table, chosen, unsteady),
        }  # fmt: skip

    @staticmethod
    def _correlated(table: Mapping[str, np.ndarray], names: Sequence[str], skip: int) -> list[str]:  # fmt: skip
        """The twenty signals that go most with the global one, in the table's order: those fMRIPrep's figure shows."""
        if "global_signal" not in table:
            return []
        whole, found = table["global_signal"][skip:], {}
        for n in dict.fromkeys([*names, "global_signal"]):
            v = table[n][skip:]
            good = np.isfinite(v) & np.isfinite(whole)
            if good.sum() > 2 and not np.isclose(np.nanvar(v, ddof=1), 0):
                found[n] = abs(float(np.corrcoef(v[good], whole[good])[0, 1]))
        top = sorted(found, key=lambda n: -found[n])[:20]
        return [n for n in found if n in top]

    def _film(self, key: str, run: Run, reference: Grid, inside: np.ndarray, place: np.ndarray, measured: dict[str, Any], most: int, repetition: float | None, components: dict[str, Any]) -> dict[str, Any]:  # fmt: skip
        """The run's volumes, its mean and steadiness, and where its components come from."""
        out: dict[str, Any] = {}
        file = run.find("bold", desc="preproc", space=None)
        series = None if file is None else load(file.path, n_threads=self.n_threads)
        if series is not None and (series.data.ndim != 4 or series.data.shape[:3] != inside.shape):
            series = None
        way = run.find("xfm", from_="boldref", to="T1w", ending=".txt")
        mask_file, t1w_mask = run.find("mask", desc="brain", space=None), self.folder.anat("mask", desc="brain")  # fmt: skip
        maps = [self.folder.anat("probseg", label=k) for k in ("GM", "WM", "CSF")]
        kinds = np.zeros(inside.shape, np.uint8)
        skip = int(measured.get("motion", {}).get("unsteady", 0))
        if way is not None and mask_file is not None and t1w_mask is not None and None not in maps:
            kinds, shares = regions.component_regions(
                None if series is None else series.data, mask_file.path, t1w_mask.path, [m.path for m in maps if m is not None], way.path,
                reconstructed=self.structures is not None, repetition=repetition, skip=skip, n_threads=self.n_threads,
            )  # fmt: skip
            for name, share in shares.items():  # (the table of confounds names the kept ones alone)
                if name in components:
                    components[name]["share"] = [round(x, 5) for x in share]
            out["regions"] = self.labels(f"{key}-regions", reference.like(kinds), "Where the components come from", bits=True)  # fmt: skip
        if series is None:
            self.left_out.append(f"{run.name}: its volumes are not in the output (the space 'func' was not asked for), so there is no carpet and no steadiness")  # fmt: skip
            return out
        rim = (kinds & regions.RIM) > 0
        held = inside | rim
        mean, spread = measure.steadiness(series.data, held, skip)
        level = float(np.median(mean[inside[held]]))
        steady = measure.noise(mean, spread)
        whole = np.zeros(inside.shape)
        whole[held] = steady
        out["steady"] = self.numbers(f"{key}-steady", reference.like(whole), "Steadiness (tSNR)", "", 0.1, held, range=[0, float(np.ceil(np.percentile(steady[inside[held]], 98) / 10) * 10)])  # fmt: skip
        points = centres(inside.shape, place @ reference.affine, held)
        if "GM" in self.maps:
            grey = sample(self.maps["GM"], points, n_threads=self.n_threads) > 0.8
            grey &= inside[held]
            if grey.any():
                measured["tsnr"] = {"grey": float(np.median(steady[grey])), "brain": float(np.median(steady[inside[held]]))}  # fmt: skip
        full = np.zeros(inside.shape)
        full[...] = series.data[..., skip:].mean(axis=-1)
        out["mean"] = self.picture(f"{key}-mean", reference.like(full), "Mean of the run")
        groups = np.zeros(inside.shape, np.uint8)
        groups[held] = self._groups(points, rim[held] & ~inside[held])
        out["film"] = self._cells(key, series.data, groups, reference, mean, level, held, most)  # fmt: skip
        return out

    def _groups(self, points: np.ndarray, rim: np.ndarray) -> np.ndarray:
        """Which group of the carpet each voxel is of (:data:`GROUPS`)."""
        out = np.full(len(points), 10, np.uint8)
        if self.structures is not None:
            codes = sample(self.structures, points, order=0)
            for group, members in _STRUCTURES.items():
                out[np.isin(codes, members)] = group
        elif (tissues := self._optional("dseg", np.uint8, desc=None)) is not None:
            codes = sample(tissues, points, order=0)
            for code, group in ((1, 3), (2, 8), (3, 9)):
                out[codes == code] = group
        out[rim] = 11
        return out

    def _cells(self, key: str, series: np.ndarray, groups: np.ndarray, reference: Grid, mean: np.ndarray, level: float, held: np.ndarray, most: int) -> dict[str, Any]:  # fmt: skip
        """The film: each cell's change from its own mean, in per cent of the brain's (``level``)."""
        volumes = series.shape[3]
        for joined in JOINED:
            cells, of = _joined(groups, joined)
            if int((cells > 0).sum()) * volumes <= most:
                break
        order = np.argsort(cells.ravel(order="F"), kind="stable")
        order = order[cells.ravel(order="F")[order] > 0]  # (group after group, x fastest within)
        number = np.full(cells.size, -1, np.int64)
        number[order] = np.arange(len(order))
        row = number.reshape(cells.shape, order="F")[of]  # each voxel's cell
        row = np.where(held, row, -1)
        change = np.zeros((len(order), volumes), np.float32)
        count = np.bincount(row[row >= 0], minlength=len(order)).astype(np.float32)
        at, rows = np.nonzero(row >= 0), row[row >= 0]
        centre = np.zeros(held.shape, np.float32)
        centre[held] = mean
        for t in range(volumes):
            v = series[..., t][at] - centre[at]
            change[:, t] = np.bincount(rows, weights=v, minlength=len(order)) / count
        change *= 100 / level
        # (the cells' own noise: joined voxels have less)
        every = np.ones((len(change[:: max(1, len(change) // 5000)]), 1, 1), bool)
        _, spread = measure.steadiness(
            change[:: max(1, len(change) // 5000)][:, None, None, :], every
        )
        noise = float(np.median(spread))
        step = float(f"{max(0.5 * noise, 0.01):.1g}")
        affine = reference.affine.copy()
        affine[:3, 3] = apply(reference.affine, (np.array(joined, np.float64)[None] - 1) / 2)[0]
        affine[:3, :3] = reference.affine[:3, :3] * joined
        present = [int(g) for g in np.unique(cells) if g]
        return {
            "cells": self.labels(f"{key}-cells", Grid(cells, affine), "Groups of the carpet"),
            "change": self.blobs.bytes(f"{key}-change", np.clip(np.rint(change / step), -127, 127).astype(np.int8)),
            "step": step, "level": _r(level), "joined": list(joined), "volumes": volumes,
            "groups": [[g, GROUPS[g], int((cells == g).sum())] for g in present],
        }  # fmt: skip


def _agreed(labels: np.ndarray, faces: np.ndarray, times: int = 3) -> np.ndarray:
    """Labels read from a volume, where the voxels leave a grain on the surface: each vertex gets the label that most of its neighbours and
    itself have (-1: none, which does not count)."""
    pairs = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]).astype(np.int64)
    pairs = np.concatenate([pairs, pairs[:, ::-1]])
    n, out = len(labels), labels.astype(np.int64)
    top = int(out.max(initial=0)) + 2
    for _ in range(times):
        at = np.concatenate([pairs[:, 0], np.arange(n)])
        votes = np.bincount(at * top + np.concatenate([out[pairs[:, 1]], out]) + 1, minlength=n * top).reshape(n, top)  # fmt: skip
        votes[:, 0] = 0
        out = np.where(votes.max(axis=1) > 0, votes.argmax(axis=1) - 1, -1)
    return out


def _joined(groups: np.ndarray, by: Sequence[int]) -> tuple[np.ndarray, tuple[np.ndarray, ...]]:
    """The voxels of a slice joined to cells: the group most of a cell's voxels are of (0 when fewer than half are of any), and each voxel's
    cell as an index."""
    index = np.indices(groups.shape)
    of = tuple(index[k] // by[k] for k in range(3))
    if tuple(by) == (1, 1, 1):
        return groups, of
    shape = tuple(-(-n // b) for n, b in zip(groups.shape, by, strict=True))
    flat = np.ravel_multi_index(of, shape).ravel()
    top = int(groups.max(initial=0)) + 1
    votes = np.stack([np.bincount(flat, weights=(groups == g).ravel(), minlength=int(np.prod(shape))) for g in range(1, top)])  # fmt: skip
    size = np.bincount(flat, minlength=int(np.prod(shape)))
    cells = np.where(votes.sum(axis=0) * 2 >= size, votes.argmax(axis=0) + 1, 0)
    return cells.reshape(shape).astype(np.uint8), of


def gather(folder: Folder, templates: Templates | None = None, *, n_threads: int = 1, say: Callable[[str], None] = _LOGGER.info) -> tuple[dict[str, Any], Blobs]:  # fmt: skip
    """The page's content (its ``doc``) and its arrays. ``templates``: where the templates' heads come from (``None``: the T1w is shown
    without them); ``say``: told what is being made."""
    g = Gatherer(folder, templates, n_threads)
    say("the anatomy")
    doc: dict[str, Any] = {"label": folder.label, "report": __version__, "anatomy": g.anatomy()}
    say("the template")
    doc["template"] = g.template()
    say("the surfaces")
    doc["surfaces"] = g.surfaces()
    say("the field maps")
    doc["fieldmaps"] = g.fieldmaps()
    say("the functional runs")
    doc["runs"] = g.runs()
    doc["images"] = g.images
    doc["measured"] = g.measured
    doc["left_out"] = g.left_out
    return doc, g.blobs
