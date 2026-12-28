# SPDX-License-Identifier: Apache-2.0
"""The functions of FreeSurfer's programs written from their descriptions, and the hand-written ones
with ``implementation="replica"``: a stand-in for the program ``larmorx-freesurfer`` (a small Python
script that records its arguments and environment and writes the outputs)."""

from __future__ import annotations

import base64
import dataclasses
import inspect
import json
import os
import subprocess
import sys
import zlib
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core, _replica
from larmorx.freesurfer import _engine

fs = lx.freesurfer

STUB = """\
import json, os, shutil, sys
from pathlib import Path

# (a line ends as the real program's, on Windows too)
for stream in (sys.stdout, sys.stderr):
    stream.reconfigure(newline="\\n")
here = Path(__file__).parent
args = sys.argv[1:]
with open(here / "calls.jsonl", "a", encoding="utf-8") as f:
    f.write(json.dumps({"args": args, "env": dict(os.environ), "cwd": os.getcwd()}) + "\\n")
if args == ["--version"]:
    print("larmorx-freesurfer 9.9.9")
    sys.exit(0)
assert args[0] == "freesurfer", args
tool, a = args[1], args[2:]
mode = (here / "mode.txt").read_text() if (here / "mode.txt").exists() else ""
print(f"{tool} says")
if mode == "fail":
    print("ERROR: what is wrong", file=sys.stderr)
    sys.exit(3)
if mode == "nothing":
    sys.exit(0)
sys.stderr.write("larmorx: upstream defect FS-1016 (FreeSurfer) corrected: a detail "
                 "[LARMORX_UPSTREAM_DEFECTS=reproduce gives FreeSurfer's result]\\na word\\n")
if tool == "mri_watershed":
    shutil.copyfile(a[-2], a[-1])
elif tool == "mri_mask":
    shutil.copyfile(a[-3], a[-1])
elif tool == "mri_nu_correct.mni":
    shutil.copyfile(a[a.index("--i") + 1], a[a.index("--o") + 1])
elif tool == "mris_inflate":
    shutil.copyfile(a[-2], a[-1])
    name = a[a.index("-sulc") + 1] if "-sulc" in a else "sulc"
    if "-no-save-sulc" not in a:
        shutil.copyfile(here / "sulc", Path(a[-1]).parent / f"{Path(a[-2]).name[:2]}.{name}")
elif tool == "mris_smooth":
    shutil.copyfile(a[-2], a[-1])
    if "-nw" not in a:
        surface = Path(a[-2])
        hemisphere = "lh" if surface.name.startswith("lh.") else "rh"
        for option, name in (("-c", "curv"), ("-b", "area")):
            name = a[a.index(option) + 1] if option in a else name
            shutil.copyfile(here / "sulc", surface.parent / f"{hemisphere}.{name}")
elif tool == "mris_place_surface":
    if "--thickness" in a:
        shutil.copyfile(here / "sulc", a[-1])
    else:
        shutil.copyfile(a[a.index("--i") + 1], a[a.index("--o") + 1])
elif tool == "mri_coreg":
    shutil.copyfile(here / "out.lta", a[a.index("--reg") + 1])
    if "--params" in a:
        Path(a[a.index("--params") + 1]).write_text("1 2 3\\n")
elif tool == "mris_anatomical_stats":
    shutil.copyfile(here / "table.stats", a[a.index("-f") + 1])
"""

TABLE = """\
# Table of FreeSurfer cortical parcellation anatomical statistics
# hemi lh
# Measure Cortex, NumVert, Number of Vertices, 1234, unitless
# Measure Cortex, MeanThickness, Mean Thickness, 2.51, mm
# NTableCols 3
# ColHeaders StructName NumVert ThickAvg
bankssts                                 10  2.500
cuneus                                   20  1.750
"""


@pytest.fixture
def program(monkeypatch, no_replica, tmp_path) -> Path:
    """The stand-in, where the search for replicas finds it; its folder."""
    d = tmp_path / "stub folder"
    d.mkdir()
    (d / "stub.py").write_text(STUB, encoding="utf-8")
    fs.write_values(np.arange(4, dtype=np.float32), d / "sulc")
    (d / "table.stats").write_text(TABLE, encoding="utf-8")
    matrix = np.eye(4)
    matrix[:3, 3] = 1.5, -2, 0.25
    from larmorx.freesurfer.transforms import _lta

    (d / "out.lta").write_text(_lta(matrix), encoding="utf-8")
    if os.name == "nt":
        text = f'@echo off\r\n"{sys.executable}" "{d / "stub.py"}" %*\r\nexit /b %ERRORLEVEL%\r\n'
        (d / "larmorx-freesurfer.cmd").write_bytes(text.encode("utf-8"))
    else:
        p = d / "larmorx-freesurfer"
        p.write_text(f'#!/bin/sh\nexec "{sys.executable}" "{d / "stub.py"}" "$@"\n', "utf-8")
        p.chmod(0o755)
    monkeypatch.setattr(_replica, "search_dirs", lambda: [str(d)])
    return d


def calls(d: Path) -> list[dict]:
    lines = (d / "calls.jsonl").read_text(encoding="utf-8").splitlines()
    return [c for c in map(json.loads, lines) if c["args"] != ["--version"]]


def head(shape=(5, 4, 3)) -> tuple[np.ndarray, np.ndarray]:
    data = np.arange(np.prod(shape), dtype=np.uint8).reshape(shape, order="F")
    return data, np.array([[-1.0, 0, 0, 2.5], [0, 0, 1.0, -1.5], [0, -1.0, 0, 2.0], [0, 0, 0, 1]])


def tetrahedron(hemisphere: str | None = "rh") -> fs.Surface:
    vertices = np.array([[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1]], np.float32)
    faces = np.array([[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]], np.int32)
    return fs.Surface(vertices, faces, hemisphere, "created by a test", b"\0\0\0\x02tags")


def test_a_volume_in_memory(program: Path) -> None:
    data, affine = head()
    with pytest.warns(lx.UpstreamDefectWarning, match="FS-1016") as said:
        r = fs.mri_watershed((data, affine), t1=True, brain_atlas=("atlas.gca", np.eye(4)), preflooding_height=20,
                             seed_points=[(1, 2, 3), (3, 2, 1)], xmask=(data, affine), n_threads=3)  # fmt: skip
    assert said[0].filename == __file__
    (call,) = calls(program)
    a = call["args"]
    assert a[:2] == ["freesurfer", "mri_watershed"]
    folder = Path(a[-2]).parent
    assert a[2:] == ["-T1", "-brain_atlas", os.path.abspath("atlas.gca"), str(folder / "brain_atlas-1.lta"), "-h", "20",
                     "-s", "1", "2", "3", "-s", "3", "2", "1", "-xmask", str(folder / "xmask.mgh"),
                     str(folder / "image.mgh"), str(folder / "out" / "output.mgh")]  # fmt: skip
    assert Path(call["cwd"]).resolve() == folder.resolve() and not folder.exists()
    assert np.array_equal(r.output.data, data) and np.allclose(r.output.affine, affine)
    assert r.log == "mri_watershed says\n" and r.messages == "a word\n"
    i = r.implementation
    assert (i.kind, i.package, i.version, i.licence) == ("replica", "larmorx-freesurfer", "9.9.9", "LicenseRef-FreeSurfer")  # fmt: skip


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_files_are_named_and_not_read(program: Path, tmp_path: Path, monkeypatch) -> None:
    monkeypatch.chdir(tmp_path)
    source = tmp_path / "with space" / "in.nii"
    source.parent.mkdir()
    lx.save(head(), source)
    r = fs.mri_watershed("with space/in.nii", "out.mgz", brain_atlas=("a.gca", "identity.nofile"), shk_br_surf=(2, "lh.brain"),
                         masks=[(source, "one.mgz"), (head(), "two.mgz")])  # fmt: skip
    a = calls(program)[0]["args"]
    folder = Path(a[9]).parent
    assert a[2:] == ["-brain_atlas", str(tmp_path / "a.gca"), "identity.nofile", "-mask", str(source), str(tmp_path / "one.mgz"),
                     "-mask", str(folder / "masks-1-0.mgh"), str(tmp_path / "two.mgz"), "-shk_br_surf", "2", str(tmp_path / "lh.brain"),
                     str(source), str(tmp_path / "out.mgz")]  # fmt: skip
    assert r.output == tmp_path / "out.mgz" and r.output.read_bytes() == source.read_bytes()


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_surface_and_what_is_written_beside_it(program: Path, tmp_path: Path) -> None:
    surface = tetrahedron()
    r = fs.mris_inflate(surface, steps=5, dist=0.1)
    a = calls(program)[0]["args"]
    folder = Path(a[-2]).parent
    assert a[2:] == ["-n", "5", "-dist", "0.1", str(folder / "rh.surface"), str(folder / "out" / "rh.output")]  # fmt: skip
    assert np.array_equal(r.output.vertices, surface.vertices) and np.array_equal(r.output.faces, surface.faces)  # fmt: skip
    assert (r.output.hemisphere, r.output.created, r.output.tags) == ("rh", "created by a test", surface.tags)  # fmt: skip
    assert r.sulcal_depth.tolist() == [0, 1, 2, 3]
    # named: the sulcal depth beside the output, by the name it is given
    fs.write_surface(surface, tmp_path / "lh.smoothwm")
    r = fs.mris_inflate(tmp_path / "lh.smoothwm", tmp_path / "lh.inflated", sulc="depth")
    assert (r.output, r.sulcal_depth) == (tmp_path / "lh.inflated", tmp_path / "lh.depth")
    r = fs.mris_inflate(tmp_path / "lh.smoothwm", save_sulc=False)
    assert r.sulcal_depth is None and calls(program)[-1]["args"][2] == "-no-save-sulc"


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_what_is_written_beside_an_input(program: Path, tmp_path: Path) -> None:
    """In memory: beside a copy of it; with a name for the output: where the program writes it."""
    folder = tmp_path / "surf"
    folder.mkdir()
    for name in ("lh.white", "white"):
        fs.write_surface(tetrahedron(None), folder / name)
        for surface in (folder / name, tetrahedron("lh" if name[0] == "l" else "rh")):
            r = fs.mris_smooth(surface, curvature_name="c")
            assert r.curvature.tolist() == r.area.tolist() == [0, 1, 2, 3]
    assert sorted(os.listdir(folder)) == ["lh.white", "white"]
    r = fs.mris_smooth(folder / "lh.white", tmp_path / "lh.s", curvature_name="c")
    assert (r.curvature, r.area) == (folder / "lh.c", folder / "lh.area")
    assert fs.mris_smooth(folder / "lh.white", surface_alone=True).curvature is None


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_mode_that_measures_alone(program: Path, tmp_path: Path) -> None:
    """An output made from the values before it, and no main output beside it."""
    white = tmp_path / "rh.white"
    fs.write_surface(tetrahedron(), white)
    r = fs.mris_place_surface(thickness=(white, tetrahedron(), 20, 5))
    a = calls(program)[0]["args"]
    folder = Path(a[4]).parent
    assert a[2:] == ["--thickness", str(white), str(folder / "rh.thickness-1"), "20", "5.0", str(folder / "out" / "rh.thickness")]  # fmt: skip
    assert r.output is None and r.thickness.tolist() == [0, 1, 2, 3]
    r = fs.mris_place_surface(thickness=(white, white, 20, 5, tmp_path / "t"))
    assert r.thickness == tmp_path / "t" and fs.read_values(r.thickness).tolist() == [0, 1, 2, 3]
    r = fs.mris_place_surface(white, white=True, rh=True)
    assert r.output.vertices.shape == (4, 3) and r.thickness is None
    with pytest.raises(ValueError, match="thickness takes 4 values"):
        fs.mris_place_surface(thickness=(white, white))
    with pytest.raises(TypeError, match="thickness takes surface, surface, int, float"):
        fs.mris_place_surface(thickness=True)


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_transform(program: Path) -> None:
    r = fs.mri_coreg(head(), head(), dof=6, separations=[4, 2], trans=(1, 2, 3), params=True, init_reg=np.eye(4), cras0=False)  # fmt: skip
    a = calls(program)[0]["args"]
    folder = Path(a[3]).parent
    assert a[2:] == ["--mov", str(folder / "moving.mgh"), "--ref", str(folder / "reference.mgh"), "--reg", str(folder / "out" / "output.lta"),
                     "--dof", "6", "--sep", "4", "--sep", "2", "--no-cras0", "--trans", "1.0", "2.0", "3.0", "--init-reg", str(folder / "init_reg.lta"),
                     "--params", str(folder / "out" / "params.txt")]  # fmt: skip
    assert r.output.matrix[:3, 3].tolist() == [1.5, -2, 0.25] and r.params == "1 2 3\n"
    assert r.movout is None and r.init_reg_save is None


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_table_and_the_folder_of_the_subjects(program: Path, tmp_path: Path, monkeypatch) -> None:
    monkeypatch.setenv("SUBJECTS_DIR", str(tmp_path / "process"))
    monkeypatch.setenv("FS_LICENSE", "/nowhere")
    monkeypatch.setenv("LARMORX_IMPLEMENTATION", "clean-room")
    r = fs.mris_anatomical_stats("sub-01", "lh", surface="pial", thickness_range=(0, 5), subjects_dir=tmp_path,
                                 th3=True, upstream_defects="reproduce", rounding="exact")  # fmt: skip
    (call,) = calls(program)
    folder = Path(call["args"][3]).parent.parent
    assert call["args"][2:] == ["-f", str(folder / "out" / "table.stats"), "-th3", "-i", "0.0", "5.0", "sub-01", "lh", "pial"]  # fmt: skip
    env = call["env"]
    assert env["SUBJECTS_DIR"] == str(tmp_path) and env["OMP_NUM_THREADS"] == "1"
    assert (env["LARMORX_UPSTREAM_DEFECTS"], env["LARMORX_ROUNDING"]) == ("reproduce", "exact")
    assert "FS_LICENSE" not in env and "LARMORX_IMPLEMENTATION" not in env
    t = r.table
    assert t.columns["StructName"].tolist() == ["bankssts", "cuneus"]
    assert t.columns["NumVert"].dtype == np.int64 and t.columns["ThickAvg"].tolist() == [2.5, 1.75]
    assert t.measures["MeanThickness"] == (2.51, "mm", "Mean Thickness")
    assert t.rows[1] == {"StructName": "cuneus", "NumVert": 20, "ThickAvg": 1.75}
    assert t.head.startswith("# Table of FreeSurfer")
    fs.mris_anatomical_stats("sub-01", "rh")
    assert calls(program)[-1]["env"]["SUBJECTS_DIR"] == str(tmp_path / "process")


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_script(program: Path) -> None:
    r = fs.mri_nu_correct_mni(head(), ants_n4=True, repetitions=1, proto_iters=1000, distance=50, uchar="t.xfm")  # fmt: skip
    a = calls(program)[0]["args"]
    assert a[1] == "mri_nu_correct.mni" and a[2] == "--i" and a[4] == "--o"
    assert a[6:] == ["--ants-n4", "--uchar", os.path.abspath("t.xfm"), "--n", "1", "--proto-iters", "1000", "--distance", "50.0"]  # fmt: skip
    assert np.array_equal(r.output.data, head()[0])


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_a_hand_written_function_runs_the_replica(program: Path) -> None:
    data, affine = head()
    out = fs.mri_mask((data, affine), (data, affine), implementation="replica", rounding="original")
    (call,) = calls(program)
    assert call["args"][:2] == ["freesurfer", "mri_mask"] and np.array_equal(out.data, data)
    assert call["env"]["LARMORX_ROUNDING"] == "original"
    # "auto" takes it where it is found; the clean room has no such option
    fs.mri_mask((data, affine), (data, affine))
    assert len(calls(program)) == 2
    fs.mri_mask((data, affine), (data, affine), implementation="clean-room")
    assert len(calls(program)) == 2
    with pytest.raises(ValueError, match="only FreeSurfer's exact replicas"):
        fs.mri_mask((data, affine), (data, affine), implementation="clean-room", rounding="exact")
    with pytest.raises(NotImplementedError, match="4dfp"):
        fs.talairach_avi((data, affine), implementation="replica")


@pytest.fixture
def replica_only(monkeypatch) -> str:
    """A program that has a replica and no clean room, whichever have one today: ``mri_volsynth``, its clean room taken away."""
    key = ("freesurfer", "mri_volsynth")
    entries = dict(_replica.registry())
    entries[key] = dataclasses.replace(entries[key], original=False)
    monkeypatch.setattr(_replica, "registry", lambda: entries)
    return key[1]


def test_what_can_go_wrong(program: Path, tmp_path: Path, replica_only: str) -> None:
    (program / "mode.txt").write_text("fail", encoding="utf-8")
    with pytest.raises(lx.ReplicaError, match=r"mri_watershed failed with exit code 3:\nmri_watershed says\nERROR: what is wrong") as e:  # fmt: skip
        fs.mri_watershed(head())
    assert e.value.returncode == 3 and isinstance(e.value, RuntimeError)
    (program / "mode.txt").write_text("nothing", encoding="utf-8")
    with pytest.raises(RuntimeError, match="without its output"):
        fs.mri_watershed(head())
    with pytest.raises(FileNotFoundError):
        fs.mri_watershed(tmp_path / "absent.mgz")
    with pytest.raises(ValueError, match="hemisphere must be one of 'lh', 'rh'"):
        fs.mris_anatomical_stats("sub-01", "left")
    with pytest.raises(ValueError, match="trans takes 3 values"):
        fs.mri_coreg(head(), head(), trans=(1, 2))
    with pytest.raises(TypeError, match="trans takes float float float"):
        fs.mri_coreg(head(), head(), trans=1)
    with pytest.raises(TypeError):
        fs.mri_coreg(head(), head(), dof=6.5)
    with pytest.raises(ValueError, match="4 × 4"):
        fs.mri_coreg(head(), head(), init_reg=np.eye(3))
    with pytest.raises(TypeError, match="a surface is a file's name"):
        fs.mris_inflate(3)
    with pytest.raises(ValueError, match="n_threads"):
        fs.mri_watershed(head(), n_threads=-1)
    for name in ("rounding", "upstream_defects", "implementation"):
        with pytest.raises(ValueError, match=name):
            fs.mri_watershed(head(), **{name: "x"})
    with pytest.raises(
        NotImplementedError, match=f"no clean room of freesurfer {replica_only} yet"
    ):
        getattr(fs, replica_only)(head(), implementation="clean-room")


def test_without_the_package(no_replica, replica_only: str) -> None:
    for implementation in ("auto", "replica"):
        with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
            getattr(fs, replica_only)(head(), implementation=implementation)
    data, affine = head()
    assert fs.mri_mask((data, affine), (data, affine)).data.shape == data.shape  # the clean room
    with pytest.raises(lx.ReplicaNotFoundError, match="larmorx-freesurfer"):
        fs.mri_mask((data, affine), (data, affine), implementation="replica")


def test_every_function_has_its_program_s_arguments() -> None:
    """A function's arguments are those its program's table names, and the common ones."""
    from larmorx.freesurfer import _programs

    functions = [getattr(_programs, n) for n in _programs.__all__ if n[0].islower()]
    assert len(functions) >= 5
    for f in functions:
        module = sys.modules[f.__module__]
        program = module.PROGRAM
        names = {a.name for a in program.arguments} | {"n_threads", "implementation", "rounding", "upstream_defects"}  # fmt: skip
        names |= {"subjects_dir"} if program.subjects else set()
        assert set(inspect.signature(f).parameters) == names, f.__name__
        # (tkregister2_cmdl is CorTechs Labs': its replica has a package of its own)
        package = "larmorx-nc-tkregister2" if program.tool == "tkregister2_cmdl" else "larmorx-freesurfer"  # fmt: skip
        own = _replica.registry().get(("freesurfer", program.tool))
        # (a program whose replica is not written yet says so)
        assert own.package == package if own else _core.freesurfer_no_replica(program.tool)
        kinds = {w.removesuffix("*") for a in program.arguments for w in a.kind.split()}
        assert kinds <= {"flag", "int", "float", "str", "file", "folder", "volume", "surface", "values",
                         "transform", "stats", "text", "label", "annotation", "overlay"}, f.__name__  # fmt: skip
        assert getattr(fs, f.__name__) is f and _engine.ProgramResult in inspect.signature(f, eval_str=True).return_annotation.__mro__  # fmt: skip


def test_surfaces_and_values_are_written_as_they_were_read(tmp_path: Path) -> None:
    s = tetrahedron(None)
    fs.write_surface(s, tmp_path / "lh.a")
    again = fs.read_surface(tmp_path / "lh.a")
    assert again.hemisphere == "lh" and np.array_equal(again.vertices, s.vertices)
    fs.write_surface(again, tmp_path / "b")
    assert (tmp_path / "b").read_bytes() == (tmp_path / "lh.a").read_bytes()
    assert fs.read_surface(tmp_path / "b").hemisphere is None
    values = np.array([1.5, -2.25], np.float32)
    fs.write_values(values, tmp_path / "v", faces=7)
    assert (tmp_path / "v").read_bytes()[:15] == b"\xff\xff\xff\0\0\0\x02\0\0\0\x07\0\0\0\x01"
    assert np.array_equal(fs.read_values(tmp_path / "v"), values)
    for read in (fs.read_surface, fs.read_values):
        with pytest.raises(ValueError, match="is not a"):
            read(__file__)
    with pytest.raises(ValueError, match="names a vertex"):
        fs.write_surface(fs.Surface(s.vertices[:3], s.faces), tmp_path / "c")
    with pytest.raises(ValueError, match="one value a vertex"):
        fs.write_values(np.zeros((2, 2)), tmp_path / "c")


GIFTI = """<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE GIFTI SYSTEM "http://www.nitrc.org/frs/download.php/115/gifti.dtd">
<GIFTI Version="1.0" NumberOfDataArrays="2">{arrays}
</GIFTI>
"""
ARRAY = """
<DataArray Intent="NIFTI_INTENT_{intent}" DataType="NIFTI_TYPE_{type}" ArrayIndexingOrder="{order}MajorOrder"
 Dimensionality="2" Dim0="{shape[0]}" Dim1="{shape[1]}" Encoding="{encoding}" Endian="{endian}Endian">
<MetaData><MD><Name><![CDATA[AnatomicalStructurePrimary]]></Name><Value><![CDATA[CortexRight]]></Value></MD></MetaData>
<Data>{data}</Data></DataArray>"""


@pytest.mark.parametrize("encoding", ["ASCII", "Base64Binary", "GZipBase64Binary"])
@pytest.mark.parametrize("endian", ["Little", "Big"])
def test_a_gifti_surface(tmp_path: Path, encoding: str, endian: str) -> None:
    s = tetrahedron()
    arrays = ""
    for intent, a, order in (("TRIANGLE", s.faces, "ColumnMajor"), ("POINTSET", s.vertices, "RowMajor")):  # fmt: skip
        order = order.removesuffix("Major")
        flat = a.ravel(order="F" if order == "Column" else "C")
        raw = flat.astype(flat.dtype.newbyteorder("<" if endian == "Little" else ">")).tobytes()
        raw = zlib.compress(raw) if encoding[0] == "G" else raw
        data = " ".join(map(str, flat)) if encoding == "ASCII" else base64.b64encode(raw).decode()
        kind = "INT32" if a.dtype == np.int32 else "FLOAT32"
        arrays += ARRAY.format(intent=intent, type=kind, order=order, shape=a.shape, encoding=encoding, endian=endian, data=data)  # fmt: skip
    path = tmp_path / "s.surf.gii"
    path.write_text(GIFTI.format(arrays=arrays), encoding="utf-8")
    r = fs.read_surface(path)
    assert np.array_equal(r.vertices, s.vertices) and np.array_equal(r.faces, s.faces)
    assert (r.vertices.dtype, r.faces.dtype, r.hemisphere) == (np.float32, np.int32, "rh")
    path.write_text(GIFTI.format(arrays=""), encoding="utf-8")
    with pytest.raises(OSError, match="no positions"):
        fs.read_surface(path)
    path.write_text("no xml", encoding="utf-8")
    with pytest.raises(OSError, match=r"s\.surf\.gii"):
        fs.read_surface(path)


def test_labels_and_annotations(tmp_path: Path) -> None:
    """Written and read again, and as another reader sees them."""
    label = fs.Label(np.array([4, 0, 7]), np.arange(9).reshape(3, 3) / 8, np.array([0.5, 1, 0]))
    path = tmp_path / "lh.some.label"
    fs.write_label(label, path)
    back = fs.read_label(path)
    assert np.array_equal(back.vertices, label.vertices) and back.head == label.head
    assert np.array_equal(back.positions, label.positions)
    assert np.array_equal(back.values, label.values)
    fs.write_label(fs.Label(np.array([], dtype=int)), path)
    assert fs.read_label(path).vertices.shape == (0,)
    with pytest.raises(ValueError, match="positions"):
        fs.write_label(fs.Label(np.array([1]), np.zeros((2, 3))), path)

    names = {0: "unknown", 1: "a region", 5: "another"}
    colors = {0: (0, 0, 0, 0), 1: (25, 5, 25, 0), 5: (220, 100, 160, 0)}
    regions = np.array([1, 5, 5, 0, -1, 1])
    path = tmp_path / "lh.some.annot"
    fs.write_annotation(fs.Annotation(regions, names, colors), path)
    back = fs.read_annotation(path)
    # (a vertex without a region has the number 0, which is this table's first colour)
    assert back.regions.tolist() == [1, 5, 5, 0, 0, 1]
    assert back.names == names and back.colors == colors
    nib = pytest.importorskip("nibabel")
    _, table, said = nib.freesurfer.read_annot(path)
    assert [n.decode() for n in said if n] == list(names.values())
    assert table[5, :3].tolist() == [220, 100, 160]
    with pytest.raises(ValueError, match=r"without a name: \[3\]"):
        fs.write_annotation(fs.Annotation(np.array([3]), names, colors), path)
    path.write_bytes(path.read_bytes()[:50])
    with pytest.raises(ValueError, match="not an annotation"):
        fs.read_annotation(path)


def test_the_command_reaches_the_program(program: Path) -> None:
    """``larmorx --rounding original freesurfer recon-all`` runs the replica's program with the
    options in its environment, for a program that has no page of its own yet too."""
    env = {**os.environ, "LARMORX_FREESURFER_BIN": str(next(p for p in program.iterdir() if p.stem == "larmorx-freesurfer"))}  # fmt: skip
    code = "import sys; from larmorx.cli import main; sys.exit(main())"
    options = ["--rounding", "original", "--n-threads", "2", "--upstream-defects", "reproduce"]
    p = subprocess.run([sys.executable, "-c", code, *options, "freesurfer", "recon-all", "-s", "x"],
                       env=env, capture_output=True, text=True, check=False)  # fmt: skip
    assert (p.returncode, p.stdout) == (0, "recon-all says\n"), p.stderr
    (call,) = calls(program)
    assert call["args"] == ["freesurfer", "recon-all", "-s", "x"]
    got = {k: call["env"][k] for k in ("LARMORX_ROUNDING", "OMP_NUM_THREADS", "LARMORX_UPSTREAM_DEFECTS")}  # fmt: skip
    assert got == {"LARMORX_ROUNDING": "original", "OMP_NUM_THREADS": "2", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip
