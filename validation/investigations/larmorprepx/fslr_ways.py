# SPDX-License-Identifier: Apache-2.0
"""The way to fsLR four ways, on the three participants fMRIPrep 25.2.6 was recorded with surfaces of:

- ``plain``: FreeSurfer's registration, carried on to fsLR (fMRIPrep's ``--no-msm``), as recorded;
- ``msm``: the same refined with MSM (fMRIPrep's default), as recorded;
- ``gentle``, ``moderate``: larmorx's own registration by the folds (``lx.surface.register``) at its two distortions, from the recorded
  sphere and sulcal depth. ``gentle`` is larmorprepx's stage (``surfaces.refine_by_folds``);
- ``msm-bit``: MSM once more on the recorded input with the last bit of its coordinates changed: how far MSM lies from itself.

    LARMORX_FMRIPREP_RUNS=.../fmriprep-25.2.6-yardstick python -P fslr_ways.py FOLDER register   # the spheres, into FOLDER
    ... fslr_ways.py FOLDER msm --jobs 2      # msm-bit: half an hour a hemisphere (fMRIPrep's image, a black box, one thread)
    ... fslr_ways.py FOLDER near              # each way against fMRIPrep's record: spheres, surfaces, maps, CIFTI files
    ... fslr_ways.py FOLDER people            # what needs no fMRIPrep: between the people, and the distortion
    ... fslr_ways.py FOLDER table             # both as the tables of docs/larmorprepx/comparison.md

``people`` is the bench of ``validation/investigations/surface-registration`` (``measure.py`` says what each number is), given these
spheres. The results: ``fslr_ways.json`` beside this file.
"""

from __future__ import annotations

import argparse
import json
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from functools import partial
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.prep import bold_steps, surface_steps
from larmorx_validation.prep.record import Recorded

from larmorx import surface
from larmorx.pipelines.larmorprepx import _cifti, _gifti, grayordinates, surfaces
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Templates

HERE = Path(__file__).resolve().parent
BENCH = HERE.parent / "surface-registration"
RESULT = HERE / "fslr_ways.json"
PEOPLE = ("ds000005-sub-01", "ds002422-sub-02", "ds000228-sub-pixar008")
WAYS = ("plain", "msm", "gentle", "moderate", "msm-bit")
SETTINGS = Settings(n_threads=2)


def bench(folder: Path):
    """The bench's modules, working in ``folder`` (its own one is another's)."""
    sys.path.insert(0, str(BENCH))
    import common

    theirs = common.WORK / "smriprep"
    common.WORK = folder
    if not (folder / "smriprep").is_dir():
        shutil.copytree(theirs, folder / "smriprep")
    import measure
    import originals
    import prepare

    return common, measure, originals, prepare


def recorded(person: str) -> Recorded:
    return Recorded(f"{person}-surfaces")


def spheres(folder: Path, person: str, way: str) -> surfaces.Pair:
    left, right = (folder / "heads" / person / h / f"{way}.surf.gii" for h in "LR")
    return left, right


# -- the spheres ------------------------------------------------------------------------------------


def register(folder: Path, person: str) -> str:
    """The bench's inputs of a participant, and larmorx's two registrations."""
    common, _, _, prepare = bench(folder)
    run = recorded(person)
    native, made = surface_steps._native(run), surface_steps._made(run).folder
    plain = surface_steps._pair(run, "space-fsLR_desc-reg_sphere.surf.gii")
    refined = surface_steps._sphere(run)
    start = run.nodes("anat_fit_wf/msm_sulc_wf/modify_sphere")
    turned = run.nodes("anat_fit_wf/msm_sulc_wf/invert_sulc")
    for i, letter in enumerate("LR"):
        h, out = common.FS_HEMI[letter], common.folder(person, letter)
        (out / "msm-start").mkdir(parents=True, exist_ok=True)
        for source, name in (
            (native.sphere[i], "sphere.surf.gii"),
            (plain[i], "plain.surf.gii"),
            (refined[i], "msm.surf.gii"),
            (run._paths(start[i].outputs["out_surface"])[0], "msm-start/start.surf.gii"),
            (run._paths(turned[i].outputs["metric_file"])[0], "sulc.shape.gii"),
        ):
            shutil.copyfile(source, out / name)
        count = len(_gifti.read(native.sphere[i]).of("POINTSET").data)
        cortex = np.zeros(count, bool)
        cortex[nb.freesurfer.read_label(made / f"label/{h}.cortex.label")] = True
        values = {k: nb.freesurfer.read_morph_data(made / f"surf/{h}.{k}").astype(np.float64) for k in ("sulc", "curv", "thickness")}  # fmt: skip
        white, middle = (_gifti.read(p[i]).of("POINTSET").data for p in (native.white, native.midthickness))  # fmt: skip
        np.savez_compressed(
            out / "maps.npz",
            **{**values, "sulc": -values["sulc"]},
            contrast=np.asarray(nb.load(made / f"surf/{h}.w-g.pct.mgh").dataobj).ravel().astype(np.float64),
            aparc=prepare.parcels(made / f"label/{h}.aparc.annot"),
            a2009s=prepare.parcels(made / f"label/{h}.aparc.a2009s.annot"),
            cortex=cortex, white=white, middle=middle,
        )  # fmt: skip
    template = Templates().fslr()
    work = folder / "stage" / person
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir(parents=True)
    done = surfaces.refine_by_folds(
        native.sphere, native.sulc, plain, template, out_dir=work, settings=SETTINGS
    )
    for source, to in zip(done.sphere, spheres(folder, person, "gentle"), strict=True):
        shutil.copyfile(source, to)
    for i, to in enumerate(spheres(folder, person, "moderate")):
        surface.register(
            native.sphere[i], native.sulc[i], template.fine[i], template.folds[i], invert=True, n_threads=2
        ).sphere.save_sphere(to)  # fmt: skip
    return f"{person}: {done}"


def again(folder: Path, person: str, letter: str) -> str:
    _, _, originals, _ = bench(folder)
    originals.msm(person, letter, "msm-bit")
    return f"{person} {letter}"


# -- against fMRIPrep's record ----------------------------------------------------------------------


def _points(path: Path) -> np.ndarray:
    return np.asarray(_gifti.read(path).of("POINTSET").data, dtype=np.float64)


def _far(d: np.ndarray) -> list[float]:
    return [round(float(v), 3) for v in (d.mean(), np.percentile(d, 95), d.max())]


def _r(x: np.ndarray, y: np.ndarray) -> np.ndarray:
    """Each column's correlation, where both vary."""
    x, y = (np.asarray(v, dtype=np.float64) for v in (x, y))
    x, y = x - x.mean(axis=0), y - y.mean(axis=0)
    size = np.sqrt((x**2).sum(axis=0) * (y**2).sum(axis=0))
    return (x * y).sum(axis=0)[size > 0] / size[size > 0]


def near(folder: Path, ways: tuple[str, ...], person: str) -> dict:
    """Each way's sphere, surfaces, maps and CIFTI files beside the recorded ones, made from the same recorded surfaces and volumes."""
    run, template = recorded(person), Templates().fslr()
    native, vertices = surface_steps._native(run), surface_steps._pair(run, "desc-cortex_mask.label.gii")  # fmt: skip
    there = surface_steps._on_fslr_recorded(run)
    theirs = [_points(p) / 100 for p in spheres(folder, person, "msm")]
    rows = surfaces.cortex_rows(template)
    count = sum(map(len, rows))
    out: dict = {}
    for way in ways:
        sphere = spheres(folder, person, way)
        if not all(p.is_file() for p in sphere):
            continue
        work = folder / "near" / person / way
        shutil.rmtree(work, ignore_errors=True)
        work.mkdir(parents=True)
        on_fslr = surfaces.surfaces_on_fslr(native.white, native.pial, native.midthickness, sphere, template, out_dir=work, settings=SETTINGS)  # fmt: skip
        maps = surfaces.maps_on_fslr(native, vertices, sphere, on_fslr.midthickness, template, subject="sub", out_dir=work, settings=SETTINGS)  # fmt: skip
        apart, middle = [], []
        for i, letter in enumerate("LR"):
            inside = np.asarray(_gifti.read(vertices[i]).arrays[0].data) > 0
            mine = _points(sphere[i])
            mine /= np.linalg.norm(mine, axis=1, keepdims=True)
            chord = np.linalg.norm(mine - theirs[i] / np.linalg.norm(theirs[i], axis=1, keepdims=True), axis=1)  # fmt: skip
            apart.append((200 * np.arcsin(np.minimum(chord / 2, 1)))[inside])
            two = [_points(p)[rows[i].vertices] for p in (on_fslr.midthickness[i], there[f"midthickness on fsLR {letter}"])]  # fmt: skip
            middle.append(np.linalg.norm(two[0] - two[1], axis=1))
        found: dict = {
            "sphere_mm": _far(np.concatenate(apart)),
            "middle_mm": _far(np.concatenate(middle)),
        }
        for name in ("curv", "sulc", "thickness"):
            made = getattr(maps, "curvature" if name == "curv" else name)
            a, b = (_cifti.read_matrix(p)[0][0] for p in (made, there[f"{name} on fsLR"]))
            found[name] = round(float(_r(a[:, None], b[:, None])[0]), 4)
        for b in run.bold_runs:
            in_t1w = run.input(run.node(f"bold_{b}_wf/bold_fsLR_resampling_wf/_hemi_L/volume_to_surface"), "volume_file")  # fmt: skip
            in_mni = run.input(run.node(f"bold_{b}_wf/bold_grayords_wf/gen_cifti"), "bold_file")
            gray = grayordinates.on_grayordinates(
                in_t1w, in_mni, native.white, native.pial, native.midthickness, on_fslr.midthickness, sphere, vertices, template, 2.0,
                out_dir=work, settings=SETTINGS,
            )  # fmt: skip
            record = bold_steps._files(run, b)["space-fsLR_den-91k_bold"]
            a, c = (_cifti.read_matrix(p)[0][:, :count] for p in (gray.image, record))
            r = _r(a, c)
            found[f"bold {b}"] = [round(float(np.median(r)), 4), round(float(np.percentile(r, 5)), 4), round(float(_r(a.mean(0)[:, None], c.mean(0)[:, None])[0]), 4)]  # fmt: skip
            gray.image.unlink()
        out[way] = found
        print(person, way, found, flush=True)
    return out


# -- what needs no fMRIPrep -------------------------------------------------------------------------


def people(folder: Path) -> dict:
    _, measure, _, _ = bench(folder)
    out = {}
    for way in WAYS:
        if all(p.is_file() for person in PEOPLE for p in spheres(folder, person, way)):
            found = measure.measure(way, PEOPLE)
            for row in found["pairs"].values():
                row.pop("dice", None)
            out[way] = {**found, "means": measure.means(found)}
    return out


# -- the tables -------------------------------------------------------------------------------------

NEAR = (
    ("sphere_mm", "a vertex of the participant on fsLR's sphere, mm (radius 100)"),
    ("middle_mm", "the middle surface at fsLR's vertices, mm"),
    ("curv", "curvature, r over the cortex"),
    ("sulc", "the folds' depth, r"),
    ("thickness", "thickness, r"),
)
OWN = (
    ("fit", "the folds' depth, with the average person's (r)", 3),
    ("sulc", "the folds' depth, between two people (r)", 3),
    ("curv", "curvature, between two people (r)", 3),
    ("thickness", "not seen: thickness, between two people (r)", 3),
    ("contrast", "not seen: grey-white contrast, between two people (r)", 3),
    ("apart", "not seen: the same point of fsLR in two heads (mm)", 2),
    ("place", "not seen: the same, from the average head (mm)", 2),
    ("amount", "not seen: the amount of cortex at each point, from the average's", 3),
    ("aparc", "parcels of `aparc` that agree (FreeSurfer drew them with its own registration)", 3),
    ("area_mean", "area changed, mean (1: doubled or halved)", 3),
    ("area_p95", "area changed, 95 % below", 3),
    ("shape_mean", "shape changed, mean", 3),
    ("shape_p95", "shape changed, 95 % below", 3),
    ("folded", "triangles newly turned over, in all", 0),
)
NAMES = {
    "plain": "FreeSurfer's (`--no-msm`)",
    "gentle": "larmorprepx",
    "moderate": "larmorx, `moderate`",
    "msm": "MSM (fMRIPrep's)",
    "msm-bit": "MSM against itself",
}


def table(found: dict) -> str:
    near_, own = found["near"], found["people"]
    order = [w for w in ("plain", "gentle", "moderate", "msm-bit") if all(w in v for v in near_.values())]  # fmt: skip
    lines = [
        "| Distance from fMRIPrep's record (its MSM) | "
        + " | ".join(NAMES[w] for w in order)
        + " |"
    ]
    lines.append("|---|" + "---:|" * len(order))
    for key, words in NEAR:
        cells = []
        for w in order:
            values = [v[w][key] for v in near_.values()]
            cells.append(
                f"{np.mean([v[0] for v in values]):.2f} (95 %: {np.mean([v[1] for v in values]):.1f})"
                if isinstance(values[0], list)
                else f"{np.mean(values):.3f}"
            )
        lines.append(f"| {words} | " + " | ".join(cells) + " |")
    runs = [(p, k) for p, v in near_.items() for k in v[order[0]] if k.startswith("bold ")]
    for at, words in ((0, "a run's time courses on the cortex, r (median)"), (1, "the same, the lowest twentieth"), (2, "a run's mean image on the cortex, r")):  # fmt: skip
        cells = [f"{np.mean([near_[p][w][k][at] for p, k in runs]):.3f}" for w in order]
        lines.append(f"| {words} | " + " | ".join(cells) + " |")
    order = [w for w in ("plain", "msm", "gentle", "moderate") if w in own]
    lines += [
        "",
        f"| Between the three people, and the distortion | {' | '.join(NAMES[w] for w in order)} |",
        "|---|" + "---:|" * len(order),
    ]
    for key, words, digits in OWN:
        cells = [f"{own[w]['means'][key]:.{digits}f}" for w in order]
        lines.append(f"| {words} | " + " | ".join(cells) + " |")
    return "\n".join(lines)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    p.add_argument("folder", type=Path)
    p.add_argument("step", choices=("register", "msm", "near", "people", "table"))
    p.add_argument("--jobs", type=int, default=1)
    p.add_argument("--ways", nargs="+", default=WAYS, choices=WAYS, help="near: only these")
    a = p.parse_args()
    folder = a.folder.absolute()
    folder.mkdir(parents=True, exist_ok=True)
    if a.step == "register":
        bench(folder)
        for person in PEOPLE:
            print(register(folder, person), flush=True)
    elif a.step == "msm":
        jobs = [(person, h) for person in PEOPLE for h in "LR"]
        with ProcessPoolExecutor(a.jobs) as pool:
            for done in pool.map(partial(again, folder), *zip(*jobs, strict=True)):
                print("done", done, flush=True)
    elif a.step == "near":
        with ProcessPoolExecutor(a.jobs) as pool:
            made = dict(zip(PEOPLE, pool.map(partial(near, folder, tuple(a.ways)), PEOPLE), strict=True))  # fmt: skip
        there = json.loads(RESULT.read_text("utf-8")).get("near", {}) if RESULT.is_file() else {}
        _keep(near={person: there.get(person, {}) | found for person, found in made.items()})
    elif a.step == "people":
        _keep(people=people(folder))
    else:
        print(table(json.loads(RESULT.read_text("utf-8"))))
        return
    print("WAYS-END", a.step, flush=True)


def _keep(**found: dict) -> None:
    """Into the file of results, beside what is there."""
    kept = json.loads(RESULT.read_text("utf-8")) if RESULT.is_file() else {}
    RESULT.write_text(json.dumps(kept | found, indent=1, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
