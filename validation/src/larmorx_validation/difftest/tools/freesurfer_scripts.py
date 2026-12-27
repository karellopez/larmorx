# SPDX-License-Identifier: Apache-2.0
"""The clean rooms of ``crates/larmorx-fs-scripts`` under random testing: `rca-surfreg`, `label-cortex` and `mri_mergelabels`, by their
implementers (FreeSurfer's scripts are run, never opened).

A case is a line of options as the script's suite draws them, in a folder made for the case from a seed: other surfaces, spheres and atlases for
`rca-surfreg`, other surfaces and segmentations for `label-cortex` (its label then differs from case to case), other label files, some of them
odd, for `mri_mergelabels`. The suite's own comparison decides (:func:`larmorx_validation.parity.freesurfer_lines.compare`): with ``reproduce``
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


#: Each script: its suite, what a line begins with in every case, the folder's change.
SCRIPTS: dict[str, tuple[str, str, World]] = {
    "rca-surfreg": ("freesurfer_rca_surfreg", "FREESURFER_fastApproxAtan2f_use_atanf2=1 SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC", _spheres),
    "label-cortex": ("freesurfer_label_cortex", "SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC", _heads),
    "mri_mergelabels": ("freesurfer_mergelabels", "FREESURFER_HOME=fs", _labels),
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
        kept = ("--s", "--tif-path", "--tif-name", "-o")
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
        from larmorx_validation.parity.freesurfer_lines import compare

        suite, scripts = _suite(module), _suite("freesurfer_scripts")
        recipe = case.payload[1]

        def fill(folder: Path) -> None:
            suite.fill(folder)
            world(folder, np.random.default_rng(recipe["extra"]["world"] + 1))

        line = f"{env} {shlex.join(arguments(recipe))}"
        with suite.opened(fill) as at:
            line = line.replace(scripts.HERE, str(at.where))
            problem, how = compare(script, line, at, **suite.LINES.more)
        checks("as FreeSurfer's, or a defect named", not problem, metric="problem", value=int(bool(problem)), threshold=0, detail=problem[:1500])  # fmt: skip
        checks("how it compares", True, metric="how", value=how or problem[:80], threshold="reported")  # fmt: skip

    def unavailable() -> str:
        return _suite("freesurfer_file_names").available()

    return Tool(
        name=f"freesurfer-{script.replace('_', '-')}-clean-room", title=f"{script} (the clean room)", suite=_suite(module).SUITE, implementations=("clean-room",), draw=draw, case=case,
        run=lambda impl: run_case, exact=lambda impl: False, exact_checks=(), timeout=timeout, weight=weight, unavailable=unavailable, family="freesurfer",
    )  # fmt: skip


RCA_SURFREG = _tool("rca-surfreg", 1.0, 900)
LABEL_CORTEX = _tool("label-cortex", 1.0, 300)
MERGELABELS = _tool("mri_mergelabels", 0.5, 300)
