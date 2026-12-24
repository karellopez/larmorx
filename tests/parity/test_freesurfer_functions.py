# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer``'s functions with FreeSurfer's exact replicas, on a recorded head of recon-all:
the calls recon-all made of five programs of different kinds (a volume, a surface, a table, a script;
and a registration that recon-all does not run), against the files it wrote; and the hand-written
functions, whose replica and clean room must give the same values.

It needs the program ``larmorx-freesurfer`` (``LARMORX_FREESURFER_BIN``, or built in
``crates-freesurfer/target/release``) and the recorded heads, which are only read.
"""

from __future__ import annotations

import os
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _replica

REPO = Path(__file__).resolve().parents[2]
BUILT = REPO / "crates-freesurfer/target/release/larmorx-freesurfer"


def _workspace() -> Path:
    for p in REPO.parents:
        if (p / "oracles/freesurfer-8.2.0/runs").is_dir():
            return p
    return Path(os.environ.get("LARMORX_WORKSPACE", "/nonexistent"))


HEAD = _workspace() / "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01"
if not HEAD.is_dir():
    pytest.skip("no recorded head", allow_module_level=True)
if "LARMORX_FREESURFER_BIN" not in os.environ and not BUILT.is_file():
    pytest.skip("larmorx-freesurfer is not built", allow_module_level=True)

pytestmark = pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
fs = lx.freesurfer
FAITHFUL = {"upstream_defects": "reproduce", "n_threads": 4}


@pytest.fixture(autouse=True)
def program(monkeypatch):
    monkeypatch.setenv(
        "LARMORX_FREESURFER_BIN", os.environ.get("LARMORX_FREESURFER_BIN", str(BUILT))
    )
    monkeypatch.delenv("LARMORX_IMPLEMENTATION", raising=False)
    # the atlases and the colour tables of the recorded release
    monkeypatch.setenv(
        "FREESURFER_HOME",
        str(_workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"),
    )


def voxels(path: Path) -> np.ndarray:
    return fs._run.read_volume(str(path)).data


def test_mri_watershed() -> None:
    atlas = Path(os.environ["FREESURFER_HOME"]) / "average/RB_all_withskull_2020_01_02.gca"
    lta = HEAD / "mri/transforms/talairach_with_skull.lta"
    r = fs.mri_watershed(HEAD / "mri/T1.mgz", t1=True, brain_atlas=(atlas, lta), **FAITHFUL)
    assert np.array_equal(r.output.data, voxels(HEAD / "mri/brainmask.auto.mgz"))
    assert r.implementation.package == "larmorx-freesurfer"


def test_mri_nu_correct_mni(tmp_path: Path) -> None:
    out = tmp_path / "nu.mgz"
    r = fs.mri_nu_correct_mni(
        HEAD / "mri/orig.mgz",
        out,
        uchar=HEAD / "mri/transforms/talairach.xfm",
        repetitions=2,
        ants_n4=True,
        **FAITHFUL,
    )
    assert r.output == out and np.array_equal(voxels(out), voxels(HEAD / "mri/nu.mgz"))


@pytest.mark.parametrize("memory", [False, True])
def test_mris_inflate(tmp_path: Path, memory: bool) -> None:
    """The same surface from the file, and from the file read into memory."""
    smooth = HEAD / "surf/lh.smoothwm"
    r = fs.mris_inflate(fs.read_surface(smooth) if memory else smooth, **FAITHFUL)
    recorded = fs.read_surface(HEAD / "surf/lh.inflated")
    assert r.output.vertices.tobytes() == recorded.vertices.tobytes()
    assert np.array_equal(r.output.faces, recorded.faces) and r.output.hemisphere == "lh"
    assert r.sulcal_depth.tobytes() == fs.read_values(HEAD / "surf/lh.sulc").tobytes()


def test_mris_anatomical_stats() -> None:
    r = fs.mris_anatomical_stats(
        "sub-01",
        "lh",
        surface="white",
        th3=False,
        mgz=True,
        cortex=HEAD / "label/lh.cortex.label",
        annotation=HEAD / "label/lh.aparc.annot",
        tabular=True,
        color_table=True,
        subjects_dir=HEAD.parent,
        **FAITHFUL,
    )
    recorded = fs.read_stats(HEAD / "stats/lh.aparc.stats")
    assert list(r.table.columns) == list(recorded.columns) and len(r.table.rows) == 34
    assert r.table.rows == recorded.rows and r.table.measures == recorded.measures
    assert r.color_table.split() == (HEAD / "label/aparc.annot.ctab").read_text().split()


def test_mri_coreg(tmp_path: Path) -> None:
    """The function and the command: the same transform (the program against FreeSurfer's is its
    record's, docs/validation/freesurfer-mri-coreg.md)."""
    nu, t1 = HEAD / "mri/nu.mgz", HEAD / "mri/T1.mgz"
    given = {"dof": 6, "separations": [8], "bf": False, "trans": (3, 0, -2)}
    r = fs.mri_coreg(nu, t1, params=True, **given, **FAITHFUL)
    selected = _replica.select("freesurfer", "mri_coreg", "replica")
    args = [
        "--mov",
        str(nu),
        "--ref",
        str(t1),
        "--reg",
        "o.lta",
        "--dof",
        "6",
        "--sep",
        "8",
        "--no-bf",
        "--trans",
        "3",
        "0",
        "-2",
        "--params",
        "p.txt",
    ]
    _replica.run(selected, args, cwd=tmp_path, n_threads=4, upstream_defects="reproduce")
    direct = fs.lta_convert(tmp_path / "o.lta", implementation="clean-room")
    assert np.array_equal(r.output.matrix, direct.matrix)
    assert r.params == (tmp_path / "p.txt").read_text()
    # the same head twice: the transform ends near the identity
    assert np.allclose(r.output.matrix, np.eye(4), atol=0.5)


T1, BRAIN, ASEG = HEAD / "mri/T1.mgz", HEAD / "mri/brainmask.mgz", HEAD / "mri/aseg.presurf.mgz"
#: The hand-written functions: a call of each, and what is compared of its result.
BOTH = {
    "mri_mask": lambda **k: fs.mri_mask(T1, BRAIN, **k).data,
    "mri_binarize": lambda **k: fs.mri_binarize(ASEG, match=[2, 41], dilate=1, **k).data,
    "mri_concat": lambda **k: fs.mri_concat([T1, BRAIN], reduction="mean", **k).data,
    "mri_pretess": lambda **k: (
        fs.mri_pretess(HEAD / "mri/wm.asegedit.mgz", "wm", HEAD / "mri/norm.mgz", **k).data
    ),
    "mri_edit_wm_with_aseg": lambda **k: (
        fs.mri_edit_wm_with_aseg(HEAD / "mri/wm.seg.mgz", HEAD / "mri/brain.mgz", ASEG, **k).data
    ),
    "mri_make_uchar": lambda **k: (
        fs.mri_make_uchar(HEAD / "mri/orig.mgz", HEAD / "mri/transforms/talairach.xfm", **k).data
    ),
    "mris_calc": lambda **k: fs.mris_calc(HEAD / "surf/lh.sulc", "mul", 2, **k),
    "mris_calc_stats": lambda **k: fs.mris_calc_stats(HEAD / "surf/lh.sulc", **k),
    "mri_segstats": lambda **k: fs.mri_segstats(ASEG, T1, **k).rows,
    "mri_info": lambda **k: fs.mri_info(T1, **k).report,
    "lta_convert": lambda **k: (
        fs.lta_convert(HEAD / "mri/transforms/talairach.lta", invert=True, **k).matrix
    ),
    "getfullpath": lambda **k: fs.getfullpath(HEAD / "surf/../mri/T1.mgz", **k),
    "ants_denoise_image_fs": lambda **k: fs.ants_denoise_image_fs(BRAIN, **k).data,
}


@pytest.mark.parametrize("name", list(BOTH))
def test_the_replica_and_the_clean_room(name: str) -> None:
    given = {"upstream_defects": "reproduce"}
    a, b = (BOTH[name](implementation=i, **given) for i in ("replica", "clean-room"))
    same = np.array_equal(a, b) if isinstance(a, np.ndarray) else a == b
    assert same, (a, b)
    if isinstance(a, np.ndarray):
        assert a.dtype == b.dtype and a.any()
