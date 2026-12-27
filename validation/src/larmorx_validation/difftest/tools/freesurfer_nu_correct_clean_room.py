# SPDX-License-Identifier: Apache-2.0
"""``mri_nu_correct.mni``: the clean room (``crates/larmorx-fs-volumes``, written from ``specs/mri_nu_correct.mni.md``)
against FreeSurfer 8.2.0's script, by the clean-room implementers (FreeSurfer's programs are run, never opened).

A case is a head of three tissues with a slow variation of intensity, drawn: its extents (9 to 33 voxels) and voxels, its
type and range, its noise, a part of it empty, now and then a value that is no number; and a command line with ANTs' N4 and
up to six options. Without ``--cm`` the result has 256³ voxels, so few cases leave it out.

Judged as the suite judges a line (:mod:`larmorx_validation.parity.freesurfer_nu_correct`): with ``reproduce`` FreeSurfer's
exit status, both streams, the script's log and every other file; by default the same, or a defect named, or the C
library's last bits as N4 shows them. A run of FreeSurfer's takes some ten seconds. Inputs are written in a temporary
folder; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

import os
import shutil
import tempfile
from collections import Counter
from collections.abc import Iterator
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, deep, group, required

NAME = "freesurfer-mri-nu-correct"
KINDS = {"uint8": "UCHAR", "int16": "SHORT", "int32": "INT", "float32": "FLOAT"}


def draw(d: gen.Draw) -> dict:
    kind = d.choice("dtype", tuple(KINDS), (0.4, 0.2, 0.15, 0.25))
    spec = {
        "seed": d.seed(),
        "shape": [d.integer(f"extent {a}", 9, 33) for a in "xyz"],
        "voxel": [d.integer(f"tenths of a millimetre {a}", 40, 90) / 10 for a in "xyz"],
        "dtype": kind,
        "gain": 1 if kind == "uint8" else d.choice("gain", (0.01, 1, 5, 40), (0.1, 0.4, 0.3, 0.2)),
        "noise": d.choice("noise", (0, 1, 3, 8), (0.1, 0.3, 0.4, 0.2)),
        "empty": d.choice("empty slices", (0, 2, 5), (0.7, 0.2, 0.1)),
        "holes": kind == "float32" and d.chance("no numbers", 0.08),
    }
    pool = [
        group("--uchar", "--uchar", "t.xfm"),
        group("--no-rescale", "--no-rescale"),
        group("--ants-no-char", "--ants-no-char"),
        group("--no-float", "--no-float"),
        group("--mask", "--mask", d.choice("mask", ("r-mask.mgz", "r-all.mgz"), (0.8, 0.2))),
        group("--mask-dilate", "--mask-dilate", str(d.integer("dilations", 1, 3))),
        group("--ants-n4-replace-zeros", "--ants-n4-replace-zeros"),
        group("--n", "--n", str(d.integer("repetitions", 1, 3))),
        group("--distance", "--distance", str(d.choice("distance", (30, 50, 200)))),
        group("--log", "--log", "l.txt"),
        group("--tmp", "--tmp", "work"),
        group("--no-cleanup", "--no-cleanup"),
    ]
    options = [g for g in pool if d.chance(f"option {g['name']}", 0.16)]
    if d.chance("option --cm", 0.94):
        options.append(group("--cm", "--cm"))
    output = f"out.{d.choice('format', ('mgz', 'mgh', 'nii', 'nii.gz'), (0.55, 0.15, 0.15, 0.15))}"
    groups = [required("files", "--i", "r.mgz", "--o", output, "--ants-n4"), *options]
    return {
        "groups": groups,
        "options": sorted(g["name"] for g in groups if g["name"] != "files"),
        "extra": {"head": spec},
    }


def _suite():
    from larmorx_validation.parity import freesurfer_nu_correct

    return freesurfer_nu_correct


def write_head(spec: dict, folder: Path) -> None:
    """``r.mgz``, a mask of its brighter part and one of every voxel."""
    from larmorx_validation.parity import freesurfer_mgh as mgh

    rng = np.random.default_rng(spec["seed"])
    shape = tuple(spec["shape"])
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape], indexing="ij"))
    r = np.sqrt((grid**2).sum(0))
    v = np.where(r < 0.9, 40.0, 0) + np.where(r < 0.7, 30, 0) + np.where(r < 0.45, 35, 0)
    v = v * _suite().bias(shape)
    v = np.clip(v + np.where(r < 0.9, rng.normal(size=shape) * spec["noise"], 0), 0, 250)
    v[: spec["empty"]] = 0
    bright = v > 45
    v = v * spec["gain"]
    if spec["holes"]:
        v[tuple(n // 2 for n in shape)] = np.nan
    write = {
        "r.mgz": (v, getattr(mgh, KINDS[spec["dtype"]])),
        "r-mask.mgz": (bright, mgh.UCHAR),
        "r-all.mgz": (np.ones(shape), mgh.UCHAR),
    }
    for name, (values, kind) in write.items():
        mgh.write(folder / name, mgh.mgh(values, kind=kind, voxel=tuple(spec["voxel"])))


def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {"recipe": recipe, **kw}
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.difftest import runner
    from larmorx_validation.parity.harness import EXPECTED, Outcome

    suite, recipe = _suite(), case.payload["recipe"]
    line = " ".join(arguments(recipe))
    where = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-nu-")))
    how: Counter[str] = Counter()
    try:
        (where / "t.xfm").write_text(suite.transforms()["tal.xfm"], newline="")
        write_head(recipe["extra"]["head"], where)
        wrong = suite.compared([line], suite.Work(where), how)
    finally:
        shutil.rmtree(where, ignore_errors=True)
    answer = next(iter(how), "")
    checks("FreeSurfer's, or a defect named", not wrong, detail="; ".join(wrong)[:600])
    if not wrong and answer != "the same":
        if named := [
            word.strip("(),") for word in answer.split() if word.startswith(("FS-", "(FS-"))
        ]:
            runner.note_defects(*named)
        raise Outcome(EXPECTED, answer)


def shrink(recipe: dict) -> Iterator[dict]:
    """Without one option, then a simpler head."""
    for i, g in enumerate(recipe["groups"]):
        if g["name"] not in ("files", "--cm"):
            r = deep(recipe)
            del r["groups"][i]
            yield r
    head = recipe["extra"]["head"]
    for key, plain in (("holes", False), ("empty", 0), ("noise", 1), ("gain", 1), ("shape", [12, 12, 12]),
                       ("voxel", [6.0, 6.0, 6.0]), ("dtype", "uint8")):  # fmt: skip
        if head[key] != plain:
            r = deep(recipe)
            r["extra"]["head"][key] = plain
            yield r


def _unavailable() -> str:
    return _suite().available()


TOOL = Tool(
    name=NAME,
    title="mri_nu_correct.mni (clean room)",
    suite="freesurfer-mri-nu-correct-clean-room",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: False,
    exact_checks=(),
    shrink=shrink,
    payload_fields=("tier", "expect", "reason"),
    timeout=900,
    weight=1.0,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0",
)
