# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of ``crates/larmorx-fs-scripts`` under random testing: `rca-surfreg`, `label-cortex`, `mri_mergelabels`, `fscalc`, `mergeseg`,
`seg2cc`, `vertexvol`, `pctsurfcon`, `defect2seg`, `fslregister`, `mri_cor2label`, `mri_relabel_hypointensities`, `mri_volsynth`, the small scripts of names, tables and parameters and those of the
longitudinal stream, by their implementers (FreeSurfer's scripts and programs are run, never opened).

A case is a line of options as the script's suite draws them, in a folder made for the case from a seed: other surfaces, spheres and atlases for
`rca-surfreg`, other surfaces and segmentations for `label-cortex` (its label then differs from case to case), other label files, some of them
odd, for `mri_mergelabels`, other volumes and overlays for the others. The suite's own comparison decides (:func:`larmorx_validation.parity.freesurfer_lines.compare`): with ``reproduce``
everything as FreeSurfer's, by default the same or the defect named.
"""

from __future__ import annotations

import importlib
import shlex
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, group, recipe_id, required

World = Callable[[Path, np.random.Generator], None]


def _suite(name: str):
    return importlib.import_module(f"larmorx_validation.parity.{name}")


def _spheres(folder: Path, r: np.random.Generator) -> None:
    """Other folded surfaces on spheres, some with faces turned over, another atlas."""
    register, mgh = _suite("freesurfer_register"), _suite("freesurfer_mgh")
    noise = float(r.choice([0.0, 1.0, 4.0, 10.0]))
    for name in ("s1", "done", "half", "late", "bad", "long", "more/s1"):
        surf = folder / name / "surf"
        there = {p.name for p in surf.iterdir()}
        for side in ("lh", "rh"):
            register.subject(r, surf, 1, noise, side)
        for p in [p for p in surf.iterdir() if p.name not in there]:
            p.unlink()
    for side in ("lh", "rh"):
        mgh.write(folder / "at" / f"{side}.m.mgh", register.atlas(r, int(r.choice([16, 32, 40]))))


def _heads(folder: Path, r: np.random.Generator) -> None:
    """Another head: its folds, its segmentation, voxels of another size, a few of them of any label."""
    suite = _suite("freesurfer_label_cortex")
    times, size = int(r.choice([2, 3])), int(r.choice([32, 40, 48]))
    made = folder / "other"
    suite.head(made, r, times, size)
    for name in ("s1", "done", "old", "ento", "bare", "bad", "gii"):
        for p in made.rglob("*"):
            at = folder / name / p.relative_to(made)
            if p.is_file() and at.is_file() and at.stat().st_size > 1000:
                at.write_bytes(p.read_bytes())


def _labels(folder: Path, r: np.random.Generator) -> None:
    """Other label files: their headers' blanks, their counts, true or not, their last line's end."""
    for path in [*folder.glob("*.label"), *(folder / "d").glob("*.label")]:
        if r.random() < 0.4:
            continue
        # (few: with an output that is a later input, more than 4,096 bytes of them keep FreeSurfer's script writing until the disk is full)
        rows = int(r.integers(0, 9))
        count = str(r.choice([str(rows), f" {rows} ", str(rows + 1), f"{rows}.5", "x1", ""], p=[0.6, 0.15, 0.1, 0.05, 0.05, 0.05]))  # fmt: skip
        first = str(
            r.choice(["#!ascii label  , from subject s vox2ras=TkReg", "", "  a \t b ", "#"])
        )
        text = "".join(f"{v}  {a:.3f}  {b:.3f} 0 0.0\n" for v, a, b in zip(range(rows), r.normal(size=rows), r.normal(size=rows), strict=True))  # fmt: skip
        path.write_text(f"{first}\n{count}\n{text[: -1 if r.random() < 0.3 else None]}")


def _volumes(folder: Path, r: np.random.Generator) -> None:
    """Other volumes: their voxels, and for half of the folders another size and other voxels of all but the odd one."""
    fscalc, mgh = _suite("freesurfer_fscalc"), _suite("freesurfer_mgh")
    fscalc.volumes(folder, r)
    if r.random() < 0.5:
        return
    size = tuple(int(n) for n in r.integers(2, 20, 3))
    voxel = tuple(float(v) for v in r.choice([0.5, 1.0, 1.3], 3))
    kinds = {"f.mgz": mgh.FLOAT, "g.mgh": mgh.FLOAT, "x.mgz": mgh.FLOAT, "seg.mgz": mgh.INT, "s.mgz": mgh.SHORT, "bin.mgz": mgh.UCHAR, "m.mgh": mgh.UCHAR}  # fmt: skip
    for name, kind in kinds.items():
        values = r.choice([0, 0, 1, 5, 40, 251], size) if kind != mgh.FLOAT else r.normal(size=size) * 9  # fmt: skip
        mgh.write(folder / name, mgh.mgh(values.astype(np.float64), kind=kind, voxel=voxel))


def _callosum(folder: Path, r: np.random.Generator) -> None:
    """Other labels and intensities of the small subjects."""
    suite, mgh = _suite("freesurfer_seg2cc"), _suite("freesurfer_mgh")
    n = int(r.choice([16, 32, 40]))
    labels, norm = r.choice([0, 2, 41, 251], (n,) * 3), r.integers(0, 130, (n,) * 3)
    for name in ("s1", "done", "old", "norm"):
        mgh.write(folder / name / "mri" / suite.GIVEN, mgh.mgh(labels, kind=mgh.INT))
        mgh.write(folder / name / "mri/norm.mgz", mgh.mgh(norm, kind=mgh.UCHAR))


def _overlays(folder: Path, r: np.random.Generator) -> None:
    """Other overlays of the sphere: patches where a smooth map is high, holes in them; other small volumes."""
    suite, mgh = _suite("freesurfer_cor2label"), _suite("freesurfer_mgh")
    unit, _ = _suite("freesurfer_inflate").sphere(3)
    smooth = np.sin(unit @ r.normal(size=(3, 5)) * r.uniform(1, 6)).sum(1)
    patch = (smooth > np.quantile(smooth, r.uniform(0.2, 0.95))) & (r.random(len(unit)) > r.choice([0, 0.05, 0.3]))  # fmt: skip
    suite.overlay(folder, "on.mgz", patch)
    suite.overlay(folder, "ints.mgz", patch * r.integers(1, 4, len(unit)), mgh.INT)
    suite.overlay(folder, "stat.mgz", patch * r.normal(size=len(unit)))
    suite.overlay(folder, "prob.mgz", np.clip(smooth / 5 + 0.5, 0, 1))
    size = tuple(int(n) for n in r.integers(1, 12, 3))
    voxel = tuple(float(v) for v in r.choice([0.5, 1.0, 1.3], 3))
    mgh.write(folder / "seg.mgz", mgh.mgh(r.choice([0, 1, 12, -3], size), kind=mgh.INT, voxel=voxel))  # fmt: skip
    mgh.write(folder / "vol.mgz", mgh.mgh(r.choice([0, 0.3, 1, 12], size), voxel=voxel))


def _cortices(folder: Path, r: np.random.Generator) -> None:
    """Other surfaces (their folds, their size) and the volume that the line names, of any type, size and place."""
    suite = _suite("freesurfer_relabel_hypos")
    for name, radius, times in (("wide", 25, 4), ("mid", 14, 4), ("tiny", 4, 3), ("few", 25, 2)):
        other = folder / f"{name}.new"
        suite.balls(other, r, radius * r.uniform(0.7, 1.2), times)
        for p in other.iterdir():
            (folder / name / p.name).write_bytes(p.read_bytes())
    suite.drawn(r, folder)


def _measured(folder: Path, r: np.random.Generator) -> None:
    """Other surfaces, areas and thicknesses of the subjects, and other voxels of the images: some without a value."""
    import nibabel as nib

    files = nib.freesurfer
    for surf in {p.parent for p in folder.glob("*/surf/?h.white")}:
        for side in ("lh", "rh"):
            at, faces, info = files.read_geometry(surf / f"{side}.white", read_metadata=True)
            middle = at.mean(0)
            out = (at - middle) * (1 + r.normal(0, r.choice([0, 0.01, 0.1]), len(at)))[:, None]
            files.write_geometry(surf / f"{side}.white", middle + out, faces, "made by larmorx", info)  # fmt: skip
            if (surf / f"{side}.pial").is_file():
                files.write_geometry(surf / f"{side}.pial", middle + out * r.uniform(0.9, 1.3), faces, "made by larmorx", info)  # fmt: skip
            for name, scale in (("area", 1), ("area.pial", 1), ("thickness", 5)):
                if (surf / f"{side}.{name}").is_file():
                    files.write_morph_data(surf / f"{side}.{name}", (r.random(len(at)) * scale).astype(np.float32))  # fmt: skip
    for name in ("t1.mgz", "bold.mgz", "four.mgz", "s1/mri/rawavg.mgz", "part/mri/rawavg.mgz"):
        if (path := folder / name).is_file():
            image = nib.load(path)
            v = np.asarray(image.dataobj, np.float32)
            v = np.where(r.random(v.shape) < 0.02, 0, v + r.normal(0, 20, v.shape))
            nib.save(nib.MGHImage(v.astype(np.float32), image.affine), path)


def _defects(folder: Path, r: np.random.Generator) -> None:
    """Another head before the correction of its surfaces, with other defects."""
    made = folder / "other"
    _suite("freesurfer_defect2seg").uncorrected(made, r, int(r.choice([2, 3])), int(r.choice([32, 40, 48])))  # fmt: skip
    for name in ("s1", "bare", "half", "bad"):
        for p in [p for p in made.rglob("*") if p.is_file()]:
            at = folder / name / p.relative_to(made)
            if at.is_file() and at.stat().st_size > 1000:
                at.write_bytes(p.read_bytes())
    for name in ("surf/lh.orig.nofix", "surf/lh.defect_labels", "mri/orig.mgz"):
        (folder / name.rsplit("/", 1)[1]).write_bytes((made / name).read_bytes())


def _moved(folder: Path, r: np.random.Generator) -> None:
    """The images moved a little in space, with other noise."""
    import nibabel as nib

    for name in ("bold.mgz", "bold.nii.gz", "t1.mgz", "four.mgz"):
        image = nib.load(folder / name)
        shift = np.eye(4)
        shift[:3, 3] = r.normal(0, 2, 3)
        v = np.asarray(image.dataobj, np.float32)
        v = np.where(v > 0, v + r.normal(0, r.choice([1, 5, 15]), v.shape), 0).astype(np.float32)
        kind = nib.Nifti1Image if name.endswith(".nii.gz") else nib.MGHImage
        nib.save(kind(v, shift @ image.affine), folder / name)


def _grids(folder: Path, r: np.random.Generator) -> None:
    """Other volumes as grids: their sizes, voxels, directions, types and frames."""
    mgh = _suite("freesurfer_mgh")
    for name in ("t", "four", "cube", "int"):
        size = tuple(int(n) for n in r.integers(1, 14, 3))
        shape = (*size, int(r.integers(1, 5))) if name == "four" else size
        voxel = tuple(float(v) for v in r.choice([0.5, 0.9, 1.0, 1.3, 2.0], 3))
        axes = np.linalg.qr(r.normal(size=(3, 3)))[0]
        kind = mgh.INT if name == "int" else mgh.FLOAT
        mgh.write(folder / f"{name}.mgz", mgh.mgh(r.integers(-9, 99, shape).astype(np.float64), kind=kind, voxel=voxel, axes=[[float(v) for v in a] for a in axes], centre=tuple(float(v) for v in r.normal(size=3) * 20), scan=(float(r.integers(0, 3000)), 0.1, 3.0, 900.0, 0.0)))  # fmt: skip


#: Each script: its suite, what a line begins with in every case, the folder's change.
SCRIPTS: dict[str, tuple[str, str, World]] = {
    "rca-surfreg": ("freesurfer_rca_surfreg", "FREESURFER_fastApproxAtan2f_use_atanf2=1 SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC", _spheres),
    "label-cortex": ("freesurfer_label_cortex", "SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC", _heads),
    "mri_mergelabels": ("freesurfer_mergelabels", "FREESURFER_HOME=fs", _labels),
    "fscalc": ("freesurfer_fscalc", "FREESURFER_HOME=fs TZ=UTC", _volumes),
    "mergeseg": ("freesurfer_mergeseg", "SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC", _volumes),
    "seg2cc": ("freesurfer_seg2cc", "SUBJECTS_DIR=@D FREESURFER_HOME=@D/fs TZ=UTC", _callosum),
    "vertexvol": ("freesurfer_vertexvol", "SUBJECTS_DIR=@D FREESURFER_HOME=@D/fs TZ=UTC", _measured),
    "pctsurfcon": ("freesurfer_pctsurfcon", "SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC", _measured),
    "defect2seg": ("freesurfer_defect2seg", "SUBJECTS_DIR=@D FREESURFER_HOME=fs TZ=UTC FREESURFER_SEED=1234", _defects),
    "fslregister": ("freesurfer_fslregister", "SUBJECTS_DIR=@D PATH=@D/fs/bin:/usr/bin:/bin FREESURFER_HOME=@D/fs TZ=UTC", _moved),
    "mri_cor2label": ("freesurfer_cor2label", "SUBJECTS_DIR=@D", _overlays),
    "mri_relabel_hypointensities": ("freesurfer_relabel_hypos", "", _cortices),
    "mri_volsynth": ("freesurfer_volsynth", "SUBJECTS_DIR=@D", _grids),
}  # fmt: skip


def _tool(script: str, weight: float, timeout: int) -> Tool:
    module, env, world = SCRIPTS[script]

    def draw(d: gen.Draw) -> dict:
        seed = int(d.rng.integers(2**31))
        words = shlex.split(_suite(module).draw(np.random.default_rng(seed), Path()))
        while "=" in words[0]:
            words.pop(0)
        groups: list[list[str]] = []
        for w in words:
            if w.startswith("-") or not groups:
                groups.append([])
            groups[-1].append(w)
        kept = ("--s", "--mov", "--reg", "--tif-path", "--tif-name", "-o", "--src", "--merge", "--o", "--i", "--l", "--surf", "--surf-path")  # fmt: skip
        return {
            "groups": [(required if g[0] in kept else group)(g[0].lstrip("-"), *g) for g in groups],
            "options": [g[0] for g in groups],
            "extra": {"world": seed},
        }

    def case(recipe: dict, impl: str, **kw):
        from larmorx_validation.parity.harness import Case

        del impl, kw
        return Case(recipe_id(recipe), "random", "a line drawn, in a folder made for it", ("recipe", recipe))  # fmt: skip

    def run_case(case, checks) -> None:
        from larmorx_validation.parity.freesurfer_lines import compare, folder

        suite, scripts = _suite(module), _suite("freesurfer_scripts")
        recipe = case.payload[1]

        def fill(folder: Path) -> None:
            suite.LINES.fill(folder)
            world(folder, np.random.default_rng(recipe["extra"]["world"] + 1))

        line = f"{env} {shlex.join(arguments(recipe))}"
        with getattr(suite, "opened", folder)(fill) as at:
            line = line.replace(scripts.HERE, str(at.where))
            own = getattr(suite, "compare_line", None)
            problem, how = own(script, line, at) if own else compare(script, line, at, **suite.LINES.more)  # fmt: skip
        checks("as FreeSurfer's, or a defect named", not problem, metric="problem", value=int(bool(problem)), threshold=0, detail=problem[:1500])  # fmt: skip
        checks("how it compares", True, metric="how", value=how or problem[:80], threshold="reported")  # fmt: skip

    def unavailable() -> str:
        return _suite("freesurfer_file_names").available()

    return Tool(
        name=f"freesurfer-{script.replace('_', '-')}-clean-room", title=f"{script} (the clean room)", suite=_suite(module).SUITE, implementations=("clean-room",), draw=draw, case=case,
        run=lambda impl: run_case, exact=lambda impl: False, exact_checks=(), timeout=timeout, weight=weight, unavailable=unavailable, family="freesurfer",
    )  # fmt: skip


def _several(name: str, title: str, module: str, weight: float) -> Tool:
    """The scripts of a suite that draws the script too: the line with the file that it reads, or on heads made for the case."""

    def draw(d: gen.Draw) -> dict:
        seed = int(d.rng.integers(2**31))
        suite, rng = _suite(module), np.random.default_rng(seed)
        made = {}
        if hasattr(suite, "draw_script"):
            script, line, made = suite.draw_script(rng, "r")
        else:
            script, line = suite.draw_line(rng)
        extra = {"script": script, "line": line, "files": made, "world": seed}
        return {"groups": [group(script, line)], "options": [script], "extra": extra}

    def case(recipe: dict, impl: str, **kw):
        from larmorx_validation.parity.harness import Case

        del impl, kw
        return Case(recipe_id(recipe), "random", "a line drawn, with the files made for it", ("recipe", recipe))  # fmt: skip

    def run_case(case, checks) -> None:
        suite, extra = _suite(module), case.payload[1]["extra"]
        # (the files that a line needs, or the movements of the heads)
        world = extra["files"] if hasattr(suite, "draw_script") else np.random.default_rng(extra["world"] + 1)  # fmt: skip
        if isinstance(world, dict):
            suite.compare_all(extra["script"], [extra["line"]], world, checks)
        else:
            suite.compare_all(extra["script"], [extra["line"]], checks, world)

    def unavailable() -> str:
        return _suite("freesurfer_file_names").available()

    return Tool(
        name=name, title=title, suite=_suite(module).SUITE, implementations=("clean-room",), draw=draw, case=case,
        run=lambda impl: run_case, exact=lambda impl: False, exact_checks=(), timeout=600, weight=weight, unavailable=unavailable, family="freesurfer",
    )  # fmt: skip


SMALL_SCRIPTS = _several("freesurfer-small-scripts-clean-room", "fname2stem, csvprint, rca-config and rca-config2csh (the clean rooms)", "freesurfer_small_scripts", 1.0)  # fmt: skip
LONGITUDINAL = _several("freesurfer-longitudinal-clean-room", "make_upright, longmc, rca-base-init and rca-long-tp-init (the clean rooms)", "freesurfer_longitudinal", 1.0)  # fmt: skip
RCA_SURFREG = _tool("rca-surfreg", 1.0, 900)
LABEL_CORTEX = _tool("label-cortex", 1.0, 300)
MERGELABELS = _tool("mri_mergelabels", 0.5, 300)
FSCALC = _tool("fscalc", 1.0, 300)
MERGESEG = _tool("mergeseg", 1.0, 300)
SEG2CC = _tool("seg2cc", 1.0, 300)
VERTEXVOL = _tool("vertexvol", 1.0, 300)
PCTSURFCON = _tool("pctsurfcon", 1.0, 300)
DEFECT2SEG = _tool("defect2seg", 1.0, 300)
FSLREGISTER = _tool("fslregister", 1.0, 600)
COR2LABEL = _tool("mri_cor2label", 1.0, 300)
RELABEL_HYPOS = _tool("mri_relabel_hypointensities", 1.0, 300)
VOLSYNTH = _tool("mri_volsynth", 1.0, 300)
