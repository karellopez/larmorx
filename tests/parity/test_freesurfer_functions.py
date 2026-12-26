# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer``'s functions with FreeSurfer's exact replicas, on a recorded head of recon-all:
the calls recon-all made, against the files it wrote; the programs it does not call by themselves, against
the command ``larmorx-freesurfer freesurfer <program> ...`` with the same options; and the hand-written
functions, whose replica and clean room must give the same values.

It needs the program ``larmorx-freesurfer`` (``LARMORX_FREESURFER_BIN``, or built in
``crates-freesurfer/target/release``) and the recorded heads, which are only read: every call here has a copy
of the subject (a name without a folder may go into the subject's own: ``mri_surf2surf --tval b.annot``).
"""

from __future__ import annotations

import json
import os
import shutil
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


RECORDED = _workspace() / "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01"
if not RECORDED.is_dir():
    pytest.skip("no recorded head", allow_module_level=True)
if "LARMORX_FREESURFER_BIN" not in os.environ and not BUILT.is_file():
    pytest.skip("larmorx-freesurfer is not built", allow_module_level=True)

pytestmark = pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
fs = lx.freesurfer
FAITHFUL = {"upstream_defects": "reproduce", "n_threads": 4}


@pytest.fixture(scope="module", autouse=True)
def head(tmp_path_factory):
    """The copy of the recorded subject that the tests use, as ``HEAD``."""
    global HEAD, T1, BRAIN, ASEG, IN
    subjects = tmp_path_factory.mktemp("subjects")
    HEAD = subjects / RECORDED.name
    for part in ("surf", "label", "stats", "mri/transforms", "mri/orig"):
        shutil.copytree(RECORDED / part, HEAD / part)
    for volume in (RECORDED / "mri").glob("*.mgz"):
        shutil.copyfile(volume, HEAD / "mri" / volume.name)
    average = os.path.realpath(RECORDED.parent / "fsaverage")
    shutil.copytree(average, subjects / "fsaverage", ignore=shutil.ignore_patterns("mri*", "xhemi"))
    IN = {"subjects_dir": subjects, **FAITHFUL}
    T1, BRAIN, ASEG = (HEAD / f"mri/{n}.mgz" for n in ("T1", "brainmask", "aseg.presurf"))
    yield
    shutil.rmtree(subjects)


@pytest.fixture(autouse=True)
def program(monkeypatch):
    monkeypatch.setenv(
        "LARMORX_FREESURFER_BIN", os.environ.get("LARMORX_FREESURFER_BIN", str(BUILT))
    )
    # bbregister and recon-all start CorTechs Labs' tkregister2_cmdl, a program of its own
    helper = Path(__file__).parents[2] / "crates-nc/target/release/larmorx-nc-tkregister2"
    if "LARMORX_NC_TKREGISTER2_BIN" not in os.environ and helper.is_file():
        monkeypatch.setenv("LARMORX_NC_TKREGISTER2_BIN", str(helper))
    monkeypatch.delenv("LARMORX_IMPLEMENTATION", raising=False)
    # the atlases and the colour tables of the recorded release
    monkeypatch.setenv(
        "FREESURFER_HOME",
        str(_workspace() / "oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"),
    )


HEAD = RECORDED  # (the copy, once a test runs)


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


def command(folder: Path, tool: str, said: str) -> None:
    """The program ``tool`` run with the words of ``said`` in ``folder``, the head's subjects its own."""
    _replica.run(
        _replica.select("freesurfer", tool, "replica"),
        said.format(head=HEAD).split(),
        cwd=folder,
        env={"SUBJECTS_DIR": str(HEAD.parent)},
        n_threads=4,
        upstream_defects="reproduce",
    )


@pytest.mark.parametrize("memory", [False, True])
def test_mri_convert(memory: bool) -> None:
    """recon-all's second step, from the file and from the file read into memory."""
    raw = HEAD / "mri/rawavg.mgz"
    r = fs.mri_convert(lx.load(raw) if memory else raw, conform=True, **FAITHFUL)
    recorded = lx.load(HEAD / "mri/orig.mgz")
    assert r.output.data.dtype == np.uint8 and np.array_equal(r.output.data, recorded.data)
    assert np.allclose(r.output.affine, recorded.affine, atol=1e-5)


def test_mri_vol2vol(tmp_path: Path) -> None:
    raw, orig = HEAD / "mri/rawavg.mgz", HEAD / "mri/orig.mgz"
    r = fs.mri_vol2vol(orig, raw, regheader=True, interp="nearest", trans=(1, 0, 0), **IN)
    said = "--mov {head}/mri/orig.mgz --targ {head}/mri/rawavg.mgz --regheader --interp nearest"
    command(tmp_path, "mri_vol2vol", f"{said} --trans 1 0 0 --o o.mgz")
    assert np.array_equal(r.output.data, voxels(tmp_path / "o.mgz")) and r.output.data.any()
    assert r.output.data.shape == voxels(raw).shape


def test_mri_vol2surf(tmp_path: Path) -> None:
    given = {"regheader": "sub-01", "projfrac": 0.5, "interp": "trilinear", "cortex": True}
    r = fs.mri_vol2surf(HEAD / "mri/norm.mgz", "lh", nvox=True, **given, **IN)
    said = "--mov {head}/mri/norm.mgz --regheader sub-01 --hemi lh --projfrac 0.5 --cortex"
    command(tmp_path, "mri_vol2surf", f"{said} --interp trilinear --o o.mgh --nvox n.txt")
    assert np.array_equal(r.output, voxels(tmp_path / "o.mgh").ravel()) and r.output.any()
    assert r.nvox == (tmp_path / "n.txt").read_text()
    # a vertex of the middle of the cortex: between the mean of white matter (110) and fluid
    assert 60 < np.median(r.output[r.output > 0]) < 110


def test_mri_surf2surf(tmp_path: Path) -> None:
    given = {"sval": HEAD / "surf/lh.thickness", "sfmt": "curv", "nsmooth_out": 3}
    r = fs.mri_surf2surf("sub-01", "fsaverage", "lh", **given, **IN)
    said = "--srcsubject sub-01 --trgsubject fsaverage --hemi lh --sfmt curv --nsmooth-out 3"
    command(tmp_path, "mri_surf2surf", f"{said} --sval {{head}}/surf/lh.thickness --tval o.mgh")
    assert np.array_equal(r.output, voxels(tmp_path / "o.mgh").ravel())
    assert r.output.shape == (163842,) and 1 < np.median(r.output) < 4
    # the same from an array
    given = {"sval": fs.read_values(HEAD / "surf/lh.thickness"), "nsmooth_out": 3}
    again = fs.mri_surf2surf("sub-01", "fsaverage", "lh", **given, **IN)
    assert np.array_equal(again.output, r.output)
    # an annotation back from fsaverage
    named = tmp_path / "a.annot"
    fs.mri_surf2surf("fsaverage", "sub-01", "lh", named, sval_annot="aparc", **IN)
    said = "--srcsubject fsaverage --trgsubject sub-01 --hemi lh --sval-annot aparc"
    command(tmp_path, "mri_surf2surf", f"{said} --tval ./b.annot")
    assert named.read_bytes() == (tmp_path / "b.annot").read_bytes()


def test_mris_convert(tmp_path: Path) -> None:
    white = HEAD / "surf/lh.white"
    r = fs.mris_convert(white, to_scanner=True, **FAITHFUL)
    command(tmp_path, "mris_convert", "--to-scanner {head}/surf/lh.white ./lh.o")
    direct = fs.read_surface(tmp_path / "lh.o")
    assert r.output.vertices.tobytes() == direct.vertices.tobytes()
    assert np.array_equal(r.output.faces, direct.faces)
    # there and back through GIFTI
    fs.mris_convert(white, tmp_path / "lh.w.gii", **FAITHFUL)
    back = fs.mris_convert(tmp_path / "lh.w.gii", **FAITHFUL).output
    assert back.vertices.tobytes() == fs.read_surface(white).vertices.tobytes()
    # an overlay
    out = tmp_path / "lh.t.asc"
    fs.mris_convert(white, out, overlays=[HEAD / "surf/lh.thickness"], **FAITHFUL)
    said = "-c {head}/surf/lh.thickness {head}/surf/lh.white ./lh.u.asc"
    command(tmp_path, "mris_convert", said)
    assert out.read_text() == (tmp_path / "lh.u.asc").read_text()
    column = np.loadtxt(out)[:, -1]
    assert np.allclose(column, fs.read_values(HEAD / "surf/lh.thickness"), atol=1e-4)


def test_bbregister(tmp_path: Path) -> None:
    given = {"init_header": True, "t1": True, "lh_only": True, "nsub": 50, "nmax": 1}
    r = fs.bbregister(HEAD / "mri/norm.mgz", "sub-01", no_brute2=True, initcost=True, **given, **IN)
    said = "--s sub-01 --mov {head}/mri/norm.mgz --init-header --t1 --lh-only --nsub 50 --nmax 1"
    command(tmp_path, "bbregister", f"{said} --no-brute2 --lta o.lta --initcost c.txt")
    direct = fs.lta_convert(tmp_path / "o.lta", implementation="clean-room")
    assert np.array_equal(r.output.matrix, direct.matrix)
    assert r.initcost == (tmp_path / "c.txt").read_text() and "MinCost: " in r.log
    # the subject's own volume: the transform ends near the identity
    assert np.allclose(r.output.matrix, np.eye(4), atol=0.5)


def test_mri_label2label(tmp_path: Path) -> None:
    """recon-all's call for one of fsaverage's labels, against the label it wrote."""
    given = {"hemisphere": "lh", "regmethod": "surface"}
    label = HEAD.parent / "fsaverage/label/lh.BA1_exvivo.label"
    r = fs.mri_label2label(label, "fsaverage", "sub-01", **given, outmask=True, **IN)
    recorded = fs.read_label(HEAD / "label/lh.BA1_exvivo.label")
    assert np.array_equal(r.output.vertices, recorded.vertices)
    assert np.array_equal(r.output.positions, recorded.positions)
    assert np.array_equal(np.flatnonzero(r.outmask), np.unique(recorded.vertices))
    # from memory
    again = fs.mri_label2label(fs.read_label(label), "fsaverage", "sub-01", **given, **IN)
    assert np.array_equal(again.output.vertices, recorded.vertices)


def test_mri_label2vol(tmp_path: Path) -> None:
    labels = [HEAD / f"label/lh.{n}.label" for n in ("BA1_exvivo", "V1_exvivo")]
    given = {"identity": True, "fillthresh": 0.3, "hemisphere": "lh", "subject": "sub-01"}
    norm = HEAD / "mri/norm.mgz"
    r = fs.mri_label2vol(norm, labels=labels, proj=("frac", 0, 1, 0.1), hits=True, **given, **IN)
    said = "--temp {head}/mri/norm.mgz --label {head}/label/lh.BA1_exvivo.label --identity"
    said += " --label {head}/label/lh.V1_exvivo.label --fillthresh 0.3 --hemi lh --subject sub-01"
    command(tmp_path, "mri_label2vol", f"{said} --proj frac 0 1 0.1 --o o.mgz --hits h.mgz")
    assert np.array_equal(r.output.data, voxels(tmp_path / "o.mgz"))
    assert np.array_equal(r.hits.data, voxels(tmp_path / "h.mgz"))
    assert sorted(np.unique(r.output.data)) == [0, 1, 2]


def test_mri_volsynth(tmp_path: Path) -> None:
    given = {"dim": (20, 18, 16, 2), "res": (2, 2, 3, 2), "seed": 53, "fwhm": 5}
    r = fs.mri_volsynth(pdf="gaussian", **given, **FAITHFUL)
    said = "--dim 20 18 16 2 --res 2 2 3 2 --pdf gaussian --seed 53 --fwhm 5 --o o.mgh"
    command(tmp_path, "mri_volsynth", said)
    assert np.array_equal(r.output.data, voxels(tmp_path / "o.mgh"))
    assert r.output.data.shape == (20, 18, 16, 2) and r.output.data.any()


def test_mri_robust_register(tmp_path: Path) -> None:
    nu, t1 = HEAD / "mri/nu.mgz", HEAD / "mri/T1.mgz"
    given = {"satit": True, "iscale": True, "maxsize": 64}
    r = fs.mri_robust_register(nu, t1, weights=True, **given, **FAITHFUL)
    said = "--mov {head}/mri/nu.mgz --dst {head}/mri/T1.mgz --satit --iscale --maxsize 64"
    command(tmp_path, "mri_robust_register", f"{said} --lta o.lta --weights w.mgz")
    direct = fs.lta_convert(tmp_path / "o.lta", implementation="clean-room")
    assert np.array_equal(r.output.matrix, direct.matrix)
    assert np.array_equal(r.weights.data, voxels(tmp_path / "w.mgz"))
    assert np.allclose(r.output.matrix, np.eye(4), atol=0.5)


def test_mri_robust_template(tmp_path: Path) -> None:
    pair = [HEAD / "mri/nu.mgz", HEAD / "mri/T1.mgz"]
    ltas = [tmp_path / "a.lta", tmp_path / "b.lta"]
    given = {"satit": True, "iscale": True, "average": 1, "inittp": 1, "noit": True}
    r = fs.mri_robust_template(pair, subsample=100, transforms=ltas, **given, **FAITHFUL)
    said = "--mov {head}/mri/nu.mgz {head}/mri/T1.mgz --satit --iscale --average 1 --inittp 1"
    said += " --noit --subsample 100 --template o.mgz --lta c.lta d.lta"
    command(tmp_path, "mri_robust_template", said)
    assert np.array_equal(r.output.data, voxels(tmp_path / "o.mgz")) and r.output.data.any()
    for a, b in zip(ltas, ("c.lta", "d.lta"), strict=True):
        matrices = [
            fs.lta_convert(p, implementation="clean-room").matrix for p in (a, tmp_path / b)
        ]
        assert np.array_equal(*matrices)


def test_recon_all(tmp_path: Path) -> None:
    """recon-all's first steps on the recorded head's image, against the volume it made; and the steps
    the first two parts would take."""
    given = {"v8": False, "openmp": 2, "subjects_dir": tmp_path, **FAITHFUL}
    raw = HEAD / "mri/orig/001.mgz"
    r = fs.recon_all("new", images=[lx.load(raw)], flags=["-motioncor"], **given)
    assert r.folder == tmp_path / "new" and "finished without error" in r.log
    assert np.array_equal(voxels(r.folder / "mri/orig.mgz"), voxels(HEAD / "mri/orig.mgz"))
    r = fs.recon_all("new", autorecon1=True, autorecon2=True, dontrun=True, **given)
    steps = [line for line in r.log.splitlines() if line.startswith("#@# ")]
    assert len(steps) > 25 and any("Tessellate lh" in s for s in steps), steps


def test_mris_smooth(tmp_path: Path) -> None:
    """recon-all's call on the white surface, against the surface it wrote; the curvature and the areas,
    which the program writes beside its input."""
    r = fs.mris_smooth(
        HEAD / "surf/lh.white.preaparc", iterations=3, surface_alone=True, **FAITHFUL
    )
    recorded = fs.read_surface(HEAD / "surf/lh.smoothwm")
    assert r.output.vertices.tobytes() == recorded.vertices.tobytes()
    assert r.curvature is None and r.area is None
    white = shutil.copyfile(HEAD / "surf/lh.white", tmp_path / "lh.white")
    for surface in (white, fs.read_surface(white)):
        r = fs.mris_smooth(surface, iterations=1, **FAITHFUL)
        assert r.curvature.shape == r.area.shape == (len(recorded.vertices),)
        assert 0.3 < r.area.mean() < 1.5  # (about a square millimetre a vertex)
    assert os.listdir(tmp_path) == ["lh.white"]
    (tmp_path / "out").mkdir()
    named = fs.mris_smooth(white, tmp_path / "out/lh.s", iterations=1, area_name="A", **FAITHFUL)
    assert (named.curvature, named.area) == (tmp_path / "lh.curv", tmp_path / "lh.A")
    assert np.array_equal(fs.read_values(named.curvature), r.curvature)


def test_mris_sphere(tmp_path: Path) -> None:
    """The quick form, cut short, against the command (whole hemispheres are the program's record)."""
    surface = HEAD / "surf/rh.inflated.nofix"
    r = fs.mris_sphere(
        surface,
        quick=True,
        max_passes=1,
        averages=2,
        steps=2,
        inflation_steps=10,
        seed=1234,
        **FAITHFUL,
    )
    said = "-q -p 1 -a 2 -n 2 -in 10 -seed 1234 {head}/surf/rh.inflated.nofix rh.sphere"
    command(tmp_path, "mris_sphere", said)
    commanded = fs.read_surface(tmp_path / "rh.sphere")
    assert r.output.hemisphere == "rh"
    assert r.output.vertices.tobytes() == commanded.vertices.tobytes()
    assert not np.array_equal(r.output.vertices, fs.read_surface(surface).vertices)


def test_mris_register(tmp_path: Path) -> None:
    """The turn of the whole sphere (no step after it), against the command."""
    atlas = (
        Path(os.environ["FREESURFER_HOME"])
        / "average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
    )
    r = fs.mris_register(HEAD / "surf/lh.sphere", atlas, steps=0, jacobian=True, **FAITHFUL)
    command(tmp_path, "mris_register", f"-n 0 {{head}}/surf/lh.sphere {atlas} lh.reg")
    assert r.output.vertices.tobytes() == fs.read_surface(tmp_path / "lh.reg").vertices.tobytes()
    assert np.linalg.norm(r.output.vertices, axis=1) == pytest.approx(100, abs=0.01)
    assert r.jacobian.shape == (len(r.output.vertices),)


def test_mris_fix_topology() -> None:
    """The defects recon-all's call finds (the correction itself is the program's record)."""
    r = fs.mris_fix_topology(
        "sub-01", "lh", genetic=True, seed=1234, defects_only=True, defect_name="again", **IN
    )
    assert r.output is not None and r.defect_labels == HEAD / "surf/lh.again_labels"
    ours, recorded = (fs.read_values(p) for p in (r.defect_labels, HEAD / "surf/lh.defect_labels"))
    assert np.array_equal(ours, recorded) and ours.max() > 1


def test_mris_place_surface(tmp_path: Path) -> None:
    """Its three small modes and the first placement of the white surface, against recon-all's files."""
    white, pial = HEAD / "surf/lh.white", HEAD / "surf/lh.pial"
    r = fs.mris_place_surface(thickness=(white, pial, 20, 5), **IN)
    assert r.output is None
    assert np.array_equal(r.thickness, fs.read_values(HEAD / "surf/lh.thickness"))
    r = fs.mris_place_surface(curv_map=(fs.read_surface(white), 2, 10), **IN)
    assert np.array_equal(r.curv_map, fs.read_values(HEAD / "surf/lh.curv"))
    r = fs.mris_place_surface(area_map=(white, tmp_path / "lh.area"), **IN)
    assert r.area_map == tmp_path / "lh.area"
    assert np.array_equal(fs.read_values(r.area_map), fs.read_values(HEAD / "surf/lh.area"))
    r = fs.mris_place_surface(
        HEAD / "surf/lh.orig",
        white=True,
        lh=True,
        adgws_in=HEAD / "surf/autodet.gw.stats.lh.dat",
        invol=HEAD / "mri/brain.finalsurfs.mgz",
        wm=HEAD / "mri/wm.mgz",
        seg=ASEG,
        nsmooth=5,
        ripflag=True,
        local_max=True,
        **IN,
    )
    recorded = fs.read_surface(HEAD / "surf/lh.white.preaparc")
    assert r.output.vertices.tobytes() == recorded.vertices.tobytes()
    assert r.ripflag.shape == r.local_max.shape == (len(recorded.vertices),)
    assert 0 < r.ripflag.mean() < 0.3 < r.local_max.mean() <= 1


def fs_home(name: str) -> Path:
    return Path(os.environ["FREESURFER_HOME"]) / name


def test_mri_ca_normalize() -> None:
    """recon-all's call."""
    lta = HEAD / "mri/transforms/talairach.lta"
    r = fs.mri_ca_normalize(
        HEAD / "mri/nu.mgz",
        fs_home("average/RB_all_2020-01-02.gca"),
        lta,
        mask=BRAIN,
        control_points=True,
        **FAITHFUL,
    )
    assert np.array_equal(r.output.data, voxels(HEAD / "mri/norm.mgz"))
    assert np.array_equal(r.control_points.data, voxels(HEAD / "mri/ctrl_pts.mgz"))


def test_mri_surf2volseg() -> None:
    """recon-all's call for the 34 regions of the cortex."""
    sides = {}
    for h, offset in (("lh", 1000), ("rh", 2000)):
        sides[f"{h}_white"] = HEAD / f"surf/{h}.white"
        sides[f"{h}_pial"] = HEAD / f"surf/{h}.pial"
        sides[f"{h}_cortex_mask"] = HEAD / f"label/{h}.cortex.label"
        sides[f"{h}_annot"] = (HEAD / f"label/{h}.aparc.annot", offset)
    r = fs.mri_surf2volseg(HEAD / "mri/aseg.mgz", label_cortex=True, **sides, **IN)
    assert np.array_equal(r.output.data, voxels(HEAD / "mri/aparc+aseg.mgz"))


def test_mris_ca_label() -> None:
    """recon-all's call for them."""
    atlas = fs_home("average/lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs")
    r = fs.mris_ca_label(
        "sub-01",
        "lh",
        HEAD / "surf/lh.sphere.reg",
        atlas,
        cortex=HEAD / "label/lh.cortex.label",
        aseg=ASEG,
        seed=1234,
        probability=True,
        **IN,
    )
    recorded = fs.read_annotation(HEAD / "label/lh.aparc.annot")
    assert np.array_equal(r.output.regions, recorded.regions)
    assert r.output.names == recorded.names
    assert r.probability.shape == (len(recorded.regions), 3)


def test_mris_volmask() -> None:
    """recon-all's call, under another name."""
    r = fs.mris_volmask(
        "sub-01",
        aseg_name="aseg.presurf",
        label_left_white=2,
        label_left_ribbon=3,
        label_right_white=41,
        label_right_ribbon=42,
        save_ribbon=True,
        name="again",
        **IN,
    )
    assert r.ribbon == HEAD / "mri/again.mgz" and r.rh_ribbon == HEAD / "mri/rh.again.mgz"
    assert np.array_equal(voxels(r.ribbon), voxels(HEAD / "mri/ribbon.mgz"))
    assert np.array_equal(voxels(r.lh_ribbon), voxels(HEAD / "mri/lh.ribbon.mgz"))


def test_mri_tessellate(tmp_path: Path) -> None:
    """The left hippocampus, against the command: a file of quadrangles, halved when read."""
    r = fs.mri_tessellate(HEAD / "mri/aseg.mgz", 17, **FAITHFUL)
    command(tmp_path, "mri_tessellate", "{head}/mri/aseg.mgz 17 lh.hippocampus")
    command(tmp_path, "mris_convert", "lh.hippocampus lh.hippocampus.gii")
    commanded = fs.read_surface(tmp_path / "lh.hippocampus.gii")
    assert np.array_equal(r.output.faces, commanded.faces) and len(commanded.faces) > 1000
    assert r.output.vertices.tobytes() == commanded.vertices.tobytes()
    with pytest.raises(ValueError, match="mris_convert makes"):
        fs.read_surface(tmp_path / "lh.hippocampus")


def test_mri_segreg(tmp_path: Path) -> None:
    """A short search from the scanner's coordinates, against the command; the file's two volumes the right way
    round by default (FS-2024), so that the matrix between scanner coordinates is near the one it began from."""
    raw = HEAD / "mri/rawavg.mgz"
    options = dict(regheader="sub-01", t1=True, nsub=50, nmax=2, mincost=True, summary=True)
    r = fs.mri_segreg(raw, **options, **IN)
    said = "--mov {head}/mri/rawavg.mgz --regheader sub-01 --T1 --nsub 50 --nmax 2 --out-reg r.lta"
    command(tmp_path, "mri_segreg", said + " --mincost m.dat")
    assert np.array_equal(r.output.matrix, fs.lta_convert(tmp_path / "r.lta").matrix)
    assert r.mincost == (tmp_path / "m.dat").read_text() and "nsubsamp" in r.summary
    default = fs.mri_segreg(raw, **options, **{**IN, "upstream_defects": "fix"})
    assert np.allclose(default.output.matrix, np.eye(4), atol=0.1)
    assert not np.allclose(r.output.matrix, np.eye(4), atol=0.1)


def test_mris_remesh_and_remove_intersection() -> None:
    """recon-all's two calls between the topology's correction and the white surface, in memory."""
    even = fs.mris_remesh(HEAD / "surf/lh.orig.premesh", remesh=True, iters=3, **FAITHFUL).output
    r = fs.mris_remove_intersection(even, **FAITHFUL)
    recorded = fs.read_surface(HEAD / "surf/lh.orig")
    assert np.array_equal(r.output.faces, recorded.faces)
    assert r.output.vertices.tobytes() == recorded.vertices.tobytes()


def test_mris_euler_number() -> None:
    holes = {
        name: int(
            fs.mris_euler_number(HEAD / f"surf/lh.{name}", holes_file=True, **FAITHFUL).holes_file
        )
        for name in ("orig.nofix", "orig")
    }
    assert holes["orig"] == 0 < holes["orig.nofix"]


@pytest.mark.parametrize("memory", [False, True])
def test_mris_curvature(tmp_path: Path, memory: bool) -> None:
    """recon-all's call on the white surface: files beside it, or arrays."""
    name = "lh.white.preaparc"
    copy = shutil.copyfile(HEAD / "surf" / name, tmp_path / name)
    surface = fs.read_surface(copy) if memory else copy
    r = fs.mris_curvature(surface, write=True, seed=1234, **FAITHFUL)
    if memory:
        assert os.listdir(tmp_path) == [name]
        mean, gaussian = r.mean, r.gaussian
    else:
        assert (r.mean, r.gaussian) == (tmp_path / f"{name}.H", tmp_path / f"{name}.K")
        mean, gaussian = fs.read_values(r.mean), fs.read_values(r.gaussian)
    assert np.array_equal(mean, fs.read_values(HEAD / f"surf/{name}.H"))
    assert np.array_equal(gaussian, fs.read_values(HEAD / f"surf/{name}.K"))
    assert r.maximum is None


def test_mris_label2annot() -> None:
    """recon-all's call for the Brodmann areas."""
    names = [f"BA{n}" for n in ("1", "2", "3a", "3b", "4a", "4p", "6", "44", "45")]
    names += ["V1", "V2", "MT", "perirhinal", "entorhinal"]
    r = fs.mris_label2annot(
        "sub-01",
        "lh",
        ctab=fs_home("average/colortable_BA.txt"),
        labels=[HEAD / f"label/lh.{n}_exvivo.label" for n in names],
        maxstatwinner=True,
        nhits=True,
        **IN,
    )
    recorded = fs.read_annotation(HEAD / "label/lh.BA_exvivo.annot")
    assert np.array_equal(r.output.regions, recorded.regions) and r.output.names == recorded.names
    assert r.nhits.max() > 1


def test_mri_brainvol_stats() -> None:
    table = HEAD / "stats/brainvol.stats"
    recorded = table.read_bytes()
    table.unlink()
    assert fs.mri_brainvol_stats("sub-01", **IN).table == table
    assert table.read_bytes() == recorded
    assert fs.read_stats(table).measures["MaskVol"].value > 1e6


def test_mris_expand(tmp_path: Path) -> None:
    """sMRIPrep's call for the surface in the middle of the cortex, in a few large steps, against the command."""
    white = HEAD / "surf/lh.white"
    r = fs.mris_expand(white, 0.5, thickness=True, averages=(1, 1), dt=1, **FAITHFUL)
    said = "-thickness -navgs 1 1 -t 1 {head}/surf/lh.white 0.5 lh.midthickness"
    command(tmp_path, "mris_expand", said)
    commanded = fs.read_surface(tmp_path / "lh.midthickness")
    assert r.output.vertices.tobytes() == commanded.vertices.tobytes()
    moved = np.linalg.norm(r.output.vertices - fs.read_surface(white).vertices, axis=1)
    assert 0.5 < moved.mean() < 2


def test_mri_fwhm(tmp_path: Path) -> None:
    """A noise of our own: smoothed, and its smoothness measured, against the command."""
    data = np.random.default_rng(1).normal(size=(24, 24, 24, 12)).astype(np.float32)
    affine = np.diag([2.0, 2, 2, 1])
    r = fs.mri_fwhm((data, affine), smooth_only=True, fwhm=6, output=True, **FAITHFUL)
    assert r.dat is None and r.output.data.std() < 0.2 * data.std()
    lx.save(lx.Image(r.output.data, r.output.affine), tmp_path / "s.mgz")
    ours = fs.mri_fwhm(tmp_path / "s.mgz", dat=True, ar_n=(3,), nframesmin=5, **FAITHFUL)
    command(tmp_path, "mri_fwhm", "--i s.mgz --dat w.dat --arN 3 ar.mgz --nframesmin 5")
    assert ours.dat == (tmp_path / "w.dat").read_text() and 4.5 < float(ours.dat) < 7.5
    assert np.array_equal(ours.ar_n.data, voxels(tmp_path / "ar.mgz"))


def test_mris_autodet_gwstats() -> None:
    """recon-all's call; the files' names, which its file holds, aside."""
    r = fs.mris_autodet_gwstats(
        HEAD / "mri/brain.finalsurfs.mgz",
        wm=HEAD / "mri/wm.mgz",
        surf=HEAD / "surf/lh.orig.premesh",
        **FAITHFUL,
    )
    recorded = (HEAD / "surf/autodet.gw.stats.lh.dat").read_text()

    def limits(text: str) -> list[str]:
        return [s for s in text.splitlines() if "/" not in s and ".mgz" not in s]

    assert limits(r.output) == limits(recorded) and len(limits(recorded)) > 15


def test_mri_cor2label(tmp_path: Path) -> None:
    r = fs.mri_cor2label(HEAD / "mri/aseg.mgz", id=17, volume=True, **IN)
    command(tmp_path, "mri_cor2label", "--i {head}/mri/aseg.mgz --id 17 --l h.label")
    commanded = fs.read_label(tmp_path / "h.label")
    assert np.array_equal(r.output.positions, commanded.positions)
    assert float(r.volume.split()[0]) == len(commanded.positions) > 1000


def test_mris_jacobian_and_mrisp_paint() -> None:
    """recon-all's two calls on the registered sphere."""
    sphere = HEAD / "surf/lh.sphere.reg"
    r = fs.mris_jacobian(HEAD / "surf/lh.white.preaparc", sphere, **FAITHFUL)
    assert np.array_equal(r.output, fs.read_values(HEAD / "surf/lh.jacobian_white"))
    atlas = fs_home("average/lh.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif")
    r = fs.mrisp_paint(atlas, sphere, frame=6, averages=5, **FAITHFUL)
    assert np.array_equal(r.output, fs.read_values(HEAD / "surf/lh.avg_curv"))


def test_scripts_on_a_subject() -> None:
    """label-cortex, vertexvol and pctsurfcon as recon-all calls them, against the files it wrote."""
    files = ["label/lh.cortex.label", "surf/lh.volume", "surf/lh.area.mid", "surf/lh.w-g.pct.mgh"]
    recorded = {name: (HEAD / name).read_bytes() for name in files}
    for name in files:
        (HEAD / name).unlink()
    # (FreeSurfer's label-cortex needs a variable that its own set-up makes, FS-1995)
    scripts = {**IN, "upstream_defects": "fix"}
    r = fs.label_cortex("sub-01", left=True, **scripts)
    assert r.lh == HEAD / files[0] and r.rh == HEAD / "label/rh.cortex.label"
    r = fs.vertexvol("sub-01", left=True, **scripts)
    assert (r.lh_volume, r.lh_area) == (HEAD / files[1], HEAD / files[2])
    r = fs.pctsurfcon("sub-01", lh_only=True, **scripts)
    assert r.lh_map == HEAD / files[3] and np.median(fs.read_stats(r.lh_table).columns["Mean"]) > 5
    for name, content in recorded.items():
        if name.endswith((".label", ".mgh")):
            # (the label's first line and the map's last tags name the subject's folder)
            read = fs.read_label if name.endswith("label") else fs.formats.read_overlay
            (HEAD / "again").write_bytes(content)
            again = shutil.copyfile(HEAD / "again", (HEAD / name).with_name("lh.again.mgh"))
            a, b = read(HEAD / name), read(again)
            if name.endswith("label"):
                assert np.array_equal(a.vertices, b.vertices)
            else:
                assert np.array_equal(a, b)
        else:
            assert (HEAD / name).read_bytes() == content, name


def test_mri_mergelabels() -> None:
    names = [HEAD / f"label/lh.{n}_exvivo.label" for n in ("V1", "V2")]
    r = fs.mri_mergelabels(labels=names, **FAITHFUL)
    both = np.concatenate([fs.read_label(n).vertices for n in names])
    assert np.array_equal(r.output.vertices, both)


def test_mri_relabel_hypointensities() -> None:
    """recon-all's call."""
    r = fs.mri_relabel_hypointensities(ASEG, HEAD / "surf", **FAITHFUL)
    assert np.array_equal(r.output.data, voxels(HEAD / "mri/aseg.presurf.hypos.mgz"))


def test_mris_extract_main_component() -> None:
    whole = fs.read_surface(HEAD / "surf/lh.orig")
    n = len(whole.vertices)
    two = fs.Surface(
        np.concatenate([whole.vertices, whole.vertices[:3] + 500]),
        np.concatenate([whole.faces, [[n, n + 1, n + 2]]]).astype(np.int32),
        "lh",
    )
    r = fs.mris_extract_main_component(two, **FAITHFUL)
    assert r.output.vertices.tobytes() == whole.vertices.tobytes()
    assert np.array_equal(r.output.faces, whole.faces)


def test_defects_as_points_and_as_a_volume(tmp_path: Path) -> None:
    """recon-all's call of the script, and the program that makes its points."""
    volume, points = HEAD / "mri/surface.defects.mgz", HEAD / "surf/lh.defects.pointset"
    voxels_before, points_before = voxels(volume), points.read_text()
    scripts = {**IN, "upstream_defects": "fix"}
    (HEAD / "scripts").mkdir(exist_ok=True)  # (its log's folder)
    r = fs.defect2seg("sub-01", cortex=True, **scripts)
    assert (r.volume, r.lh_points) == (volume, points)
    assert np.array_equal(voxels(volume), voxels_before) and points.read_text() == points_before
    surface, defects = HEAD / "surf/lh.orig.nofix", HEAD / "surf/lh.defect_labels"
    r = fs.mris_defects_pointset(surface, defects=defects, **FAITHFUL)
    command(tmp_path, "mris_defects_pointset", f"-s {surface} -d {defects} -o p.json")
    assert r.output == (tmp_path / "p.json").read_text()
    assert len(json.loads(r.output)["points"]) == fs.read_values(defects).max() > 10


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
