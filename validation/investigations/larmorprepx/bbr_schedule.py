# SPDX-License-Identifier: Apache-2.0
"""Which schedule, among the readings of the words of specs/flirt.md 7.4, gives the results of FSL's
``bbr.sch``: every reading on three made-up heads, compared with FSL's file by flirt's matrix alone.

FSL's file is handed to flirt by its path and never opened here: larmorprepx's own schedule
(``python/larmorx/pipelines/larmorprepx/data/bbr.sch``) is written from the specification.

    FSLDIR=... python -P bbr_schedule.py        # about a minute
"""

import importlib.util
import itertools
import os
import sys
import tempfile
import warnings
from pathlib import Path

import numpy as np

from larmorx import fsl
from larmorx.pipelines.larmorprepx import bold
from larmorx.pipelines.larmorprepx._images import data_path, read

warnings.simplefilter("ignore")
ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location(
    "heads", ROOT / "tests/python/test_larmorprepx_bold.py"
)
heads = importlib.util.module_from_spec(spec)
sys.modules["heads"] = heads
spec.loader.exec_module(heads)

STILL = "0 0 0 0 0 0 rel"
#: (the functional image's shift, the start's error), mm
CASES = (((4, -2, 0), (0, 0, 2)), ((-3, 1, 2), (2, -1, 0)), ((0, 5, -3), (-2, 2, 1)))


def make(folder: Path) -> list[tuple[Path, Path, Path, Path]]:
    axis = (np.arange(heads.SIZE) - (heads.SIZE - 1) / 2) * heads.ZOOM
    x, y, z = np.meshgrid(axis, axis, axis, indexing="ij")
    white = (x / 0.75) ** 2 + (y / 1.05) ** 2 + (z / 0.85) ** 2 < 22**2
    white &= ~heads._folds(x, y, z)
    out = []
    for i, (shift, error) in enumerate(CASES):
        at = folder / str(i)
        moving = heads._save(at / "ref.nii.gz", heads._head(shift, functional=True, seed=1 + i))
        brain = heads._head(functional=False, seed=20 + i) * heads._inside()
        target = heads._save(at / "t1.nii.gz", brain)
        wm = heads._save(at / "wm.nii.gz", white.astype(np.uint8))
        start = np.eye(4)
        start[:3, 3] = -np.array(shift) + error
        m, t = (bold._fsl_grid(read(f)) for f in (moving, target))
        np.savetxt(at / "start.mat", t @ start @ np.linalg.inv(m), "%.10g")
        out.append((moving, target, at / "start.mat", wm))
    return out


def run(schedule: Path, case: tuple[Path, Path, Path, Path]) -> np.ndarray:
    moving, target, start, wm = case
    return fsl.flirt(
        moving, target, init=start, dof=6, search_cost="bbr", schedule=schedule, wm_seg=wm,
        base_scale=1, out=False, implementation="clean-room",
    ).matrix  # fmt: skip


def reading(powell: str, brent: str, powell2: str, brent2: str, finer: bool, step: str) -> str:
    """larmorprepx's schedule with one choice for each open word."""
    text = data_path("bbr.sch").read_text("utf-8")

    def put(old: str, new: str) -> None:
        nonlocal text
        assert text.count(old) == 1, old
        text = text.replace(old, new)

    put(f"optimise 6 U:1 {STILL} 8", f"optimise 6 {powell} {STILL} 8")
    put(f"optimise 6 U:2 {STILL} 4", f"optimise 6 {brent} {STILL} 4")
    put(f"optimise 12 U:1 {STILL} 8", f"optimise 12 {powell2} {STILL} 8")
    put(f"optimise 12 U:2 {STILL} 4", f"optimise 12 {brent2} {STILL} 4")
    if not finer:
        put("setoption tolerance 0.0002 0.0002 0.0002", "setoption tolerance 0.0005 0.0005 0.0005")
    if step == "after":
        lines = [line for line in text.splitlines() if line != "setoption bbrstep 2"]
        at = next(i for i, line in enumerate(lines) if line.startswith("gridmeasurecost 6 UN:1"))
        text = "\n".join([*lines[: at + 1], "setoption bbrstep 2", *lines[at + 1 :]]) + "\n"
    return text


def main() -> None:
    theirs = Path(os.environ["FSLDIR"]) / "etc/flirtsch/bbr.sch"
    with tempfile.TemporaryDirectory() as folder:
        cases = make(Path(folder))
        target = [run(theirs, c) for c in cases]
        found = []
        choices = (
            ("U:1", "UG:1"), ("U:2", "UG:2", "UG:1"), ("U:1", "UF:1"), ("U:2", "UF:2", "UF:1"),
            (True, False), ("before", "after"),
        )  # fmt: skip
        for choice in itertools.product(*choices):
            schedule = Path(folder) / "reading.sch"
            schedule.write_text(reading(*choice), "utf-8")
            d = [
                float(np.abs(run(schedule, c) - t).max())
                for c, t in zip(cases, target, strict=True)
            ]
            found.append((max(d), choice))
    found.sort(key=lambda f: f[0])
    print(f"{len(found)} readings; the largest difference of flirt's matrix from FSL's schedule's:")
    for d, choice in found[:5]:
        print(f"  {d:.6f}  {choice}")


if __name__ == "__main__":
    main()
