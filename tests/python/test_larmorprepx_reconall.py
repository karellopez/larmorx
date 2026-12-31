# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's reconstruction of the cortex without FreeSurfer (no data, no program): a stand-in for ``recon-all`` that writes
files with FreeSurfer's names, the stage that goes on where it stopped, the brain it is given, and what the command does with
the folders it finds."""

from __future__ import annotations

import dataclasses
import gzip
import hashlib
import json
import os
import subprocess
import sys
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _fetch, _replica
from larmorx.cli import own_program
from larmorx.image import Image
from larmorx.io.mgh import read_mgh, write_mgh
from larmorx.pipelines.larmorprepx import cli, reconall, run, surfaces
from larmorx.pipelines.larmorprepx.participants import Group
from larmorx.pipelines.larmorprepx.settings import FMRIPREP_25_2_6, Settings
from larmorx.pipelines.larmorprepx.tools import MissingToolError, Tool
from larmorx.pipelines.larmorprepx.work import Busy, Steps, Work, alone, stage

FIX = Settings(implementation="replica", n_threads=4)
CLEAN = dataclasses.replace(FIX, implementation="clean-room")
REPRODUCE = dataclasses.replace(FIX, upstream_defects="reproduce", versions=FMRIPREP_25_2_6)


# -- a stage that goes on where it stopped ---------------------------------------------------------


def _put(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _files(folder: Path) -> dict[str, str]:
    return {
        p.relative_to(folder).as_posix(): p.read_text("utf-8")
        for p in sorted(folder.rglob("*"))
        if p.is_file()
    }


def _three(folder: Path, ran: list[str], *, stop: str = "", of: str = "x") -> Steps:
    """Three steps in ``folder``; ``stop``: the one that fails in its middle."""
    steps = Steps(folder / "steps.json", folder / "sub", of, apart=("scripts",))
    sub = folder / "sub"

    def step(name: str) -> None:
        ran.append(name)
        with (sub / "scripts/log").open("a", encoding="utf-8") if (sub / "scripts").is_dir() else open(os.devnull, "w") as log:  # fmt: skip
            log.write(name)
        _put(sub / f"{name}.txt", f"{name} begun")
        if stop == name:
            raise RuntimeError("stopped here")
        _put(sub / f"{name}.txt", f"{name} done")
        if name == "b":
            (sub / "a-only.txt").unlink()
            lx._defects.warn([("PIPE-113", "a tool", "fix", "in b")])
        if name == "a":
            _put(sub / "a-only.txt", "for b")
            _put(sub / "scripts/log", "a")

    for name in "abc":
        steps.run(name, lambda name=name: step(name))
    return steps


def test_steps_go_on_where_they_stopped(tmp_path):
    ran: list[str] = []
    with pytest.raises(RuntimeError, match="stopped here"), pytest.warns(lx.UpstreamDefectWarning):
        _three(tmp_path, ran, stop="c")
    assert ran == ["a", "b", "c"] and (tmp_path / "sub/c.txt").read_text() == "c begun"
    # what the third had begun goes, the two others are not run again, and what was told is told again
    ran.clear()
    with pytest.warns(lx.UpstreamDefectWarning, match="in b"):
        _three(tmp_path, ran)
    assert ran == ["c"]
    assert _files(tmp_path / "sub") == {"a.txt": "a done", "b.txt": "b done", "c.txt": "c done", "scripts/log": "abcc"}  # fmt: skip
    ran.clear()
    with pytest.warns(lx.UpstreamDefectWarning):
        steps = _three(tmp_path, ran)
    assert ran == [] and [s["name"] for s in steps.done] == ["a", "b", "c"]
    assert steps.done[1]["removed"] == ["a-only.txt"]


@pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
def test_steps_begin_again_when_they_cannot_go_on(tmp_path, caplog):
    ran: list[str] = []
    _three(tmp_path, ran)
    # a copy, whose files have other times: what is in them counts
    for p in (tmp_path / "sub").rglob("*.txt"):
        os.utime(p, (1, 1))
    ran.clear()
    _three(tmp_path, ran)
    assert ran == []
    _put(tmp_path / "sub/a.txt", "a dono")
    # (its own time: Windows' file times move every 16 ms, and the whole test may lie within one: GitHub, 2026-12-31)
    os.utime(tmp_path / "sub/a.txt", (2, 2))
    _three(tmp_path, ran)
    assert ran == ["a", "b", "c"] and "a.txt is not as it was left" in caplog.text
    ran.clear()
    _three(tmp_path, ran, of="y")
    assert ran == ["a", "b", "c"] and "begun with other inputs" in caplog.text
    # a first step that was stopped leaves nothing behind
    ran.clear()
    with pytest.raises(RuntimeError):
        _three(tmp_path / "new", ran, stop="a")
    _put(tmp_path / "new/sub/scripts/build", "")
    _three(tmp_path / "new", ran)
    assert ran == ["a", "a", "b", "c"] and not (tmp_path / "new/sub/scripts/build").exists()


def test_steps_leave_a_folder_of_somebody_else(tmp_path):
    _put(tmp_path / "sub/mine.txt", "years of work")
    with pytest.raises(FileExistsError, match="was not begun here"):
        Steps(tmp_path / "steps.json", tmp_path / "sub", "x")
    assert (tmp_path / "sub/mine.txt").read_text() == "years of work"


def test_one_process_works_in_a_folder(tmp_path):
    with alone(tmp_path), pytest.raises(Busy, match="another run of larmorprepx"), alone(tmp_path):
        pass
    with alone(tmp_path):
        pass
    # one that was killed leaves no mark
    text = "import os, sys\nfrom pathlib import Path\nfrom larmorx.pipelines.larmorprepx.work import alone\n"
    text += "with alone(Path(sys.argv[1])):\n    os._exit(3)\n"
    assert subprocess.run([sys.executable, "-P", "-c", text, str(tmp_path)]).returncode == 3
    with alone(tmp_path):
        pass


@stage("long", version=1, goes_on=True)
def _long(source: Path, *, fail: list[str], out_dir: Path, settings: Settings) -> Path:
    steps = Steps(out_dir / "steps.json", out_dir / "made", source)
    for name in ("one", "two"):

        def step(name: str = name) -> None:
            if name in fail:
                raise RuntimeError(name)
            _put(out_dir / "made" / name, name)

        steps.run(name, step)
    return out_dir / "made" / "two"


def test_work_keeps_a_stage_that_goes_on(tmp_path, caplog):
    source = tmp_path / "source"
    source.write_text("s")
    work, fail = Work(tmp_path / "work"), ["two"]
    # (the key has the list as it is: the same words, whatever is in it later)
    key = work.key(_long, (source,), {"fail": [], "settings": FIX})
    call = lambda w: w.run(_long, source, fail=[], settings=FIX)  # noqa: E731
    folder = work.folder / f"long-{key[:12]}"
    folder.mkdir(parents=True)
    with pytest.raises(RuntimeError, match="two"):
        _long(source, fail=fail, out_dir=folder, settings=FIX)
    assert (folder / "made/one").is_file() and not (folder / "result.json").exists()
    before = (folder / "made/one").stat().st_mtime_ns
    with caplog.at_level("INFO", logger="larmorx.larmorprepx"):
        assert call(work) == folder / "made/two"
    assert (
        folder / "made/one"
    ).stat().st_mtime_ns == before and "one: there already" in caplog.text
    again = Work(tmp_path / "work")
    assert call(again) == folder / "made/two" and again.history[0].read
    # not wanted: from nothing
    assert call(Work(tmp_path / "work", reuse=False)) == folder / "made/two"
    assert (folder / "made/one").stat().st_mtime_ns != before
    with alone(folder):
        assert call(again) == folder / "made/two"  # finished: whoever holds it


# -- the brain that recon-all is given --------------------------------------------------------------


def _head(folder: Path) -> Path:
    """A head of bytes as FreeSurfer writes it: left, inferior, anterior."""
    affine = np.array([[-1.0, 0, 0, 15.25], [0, 0, 1, -14], [0, -1, 0, 16.5], [0, 0, 0, 1]])
    values = (np.arange(32 * 32 * 32) % 200 + 20).reshape(32, 32, 32).astype(np.uint8)
    folder.mkdir(parents=True, exist_ok=True)
    write_mgh(Image(values, affine), folder / "T1.mgz")
    return folder / "T1.mgz"


def _brain(path: Path, size: tuple[float, float, float] = (1.0, 1.5, 1.25), n: int = 24) -> Path:
    affine = np.diag([*size, 1.0])
    affine[:3, 3] = [-12, -16, -14]
    grid = np.stack(np.meshgrid(*(np.arange(n),) * 3, indexing="ij"), -1) - (n - 1) / 2
    values = np.where((grid**2).sum(-1) < (n / 3) ** 2, 80.0, 0.0).astype(np.float32)
    values[n // 2, n // 2, n // 2] = -1  # (a voxel of the brain that is dark: left out)
    lx.save(Image(values, affine), path)
    return path


def test_the_brain_in_the_place_of_freesurfers(tmp_path):
    head, brain = _head(tmp_path), _brain(tmp_path / "brain.nii.gz")
    reconall.put_brain(head, brain, tmp_path, FIX)
    made = (tmp_path / "brainmask.mgz").read_bytes()
    assert made == (tmp_path / "brainmask.auto.mgz").read_bytes()
    inside, t1 = read_mgh(tmp_path / "brainmask.mgz"), read_mgh(head)
    assert np.allclose(inside.affine, t1.affine) and inside.data.dtype == np.uint8
    # each voxel by hand: the brain's nearest
    source = lx.load(brain)
    points = np.argwhere(np.ones(t1.shape)) @ t1.affine[:3, :3].T + t1.affine[:3, 3]
    at = np.linalg.solve(source.affine[:3, :3], (points - source.affine[:3, 3]).T).T
    clear = (np.abs(at - np.floor(at) - 0.5) > 1e-3).all(axis=1)  # (not halfway between two)
    near = np.rint(at).astype(int)
    there = ((near >= 0) & (near < source.shape)).all(axis=1)
    expected = np.zeros(len(points), bool)
    expected[there] = np.asarray(source.data)[tuple(near[there].T)] > 0
    ours, theirs = np.asarray(inside.data).ravel(), np.asarray(t1.data).ravel()
    assert np.array_equal(ours[clear], np.where(expected, theirs, 0)[clear])
    assert 1000 < (ours > 0).sum() < (theirs > 0).sum()
    raw = gzip.decompress(made)
    assert len(raw) == 284 + 32**3 + 20 and raw[90:284] == bytes(194) and raw[-20:] == bytes(20)
    write_mgh(Image(np.zeros((4, 4, 4), np.float32), np.eye(4)), tmp_path / "T1.mgz")
    with pytest.raises(ValueError, match="a volume of bytes"):
        reconall.put_brain(head, brain, tmp_path, FIX)


@pytest.mark.parametrize(
    ("size", "n", "fine", "wide"),
    [((0.8, 0.8, 0.8), 24, True, False), ((0.8, 0.8, 0.95), 24, False, False), ((8.0, 0.5, 0.5), 40, False, True)],
)  # fmt: skip
def test_what_the_voxels_ask_for(tmp_path, size, n, fine, wide):
    image = _brain(tmp_path / "t1w.nii.gz", size, n)
    assert reconall.high_resolution(image) is fine and reconall.wide(image) is wide


# -- recon-all --------------------------------------------------------------------------------------


#: Some of the files that recon-all reads, and what they hold here.
READ = ("SubCorticalMassLUT.txt", "average/atlas.gca", "subjects/fsaverage/label/lh.V1.label")


@pytest.fixture
def home(tmp_path, monkeypatch) -> Path:
    """An installed FreeSurfer, with the files that are read there."""
    folder, table = tmp_path / "freesurfer", {}
    for name in READ:
        _put(folder / name, name)
        table[name] = (len(name), hashlib.sha256(name.encode()).hexdigest())
    monkeypatch.setattr(reconall, "_table", lambda: table)
    monkeypatch.setenv("FREESURFER_HOME", str(folder))
    monkeypatch.setattr(_replica, "search_dirs", lambda: [str(tmp_path / "scripts")])
    program = tmp_path / "scripts" / ("larmorx.exe" if os.name == "nt" else "larmorx")
    _put(program, "")
    program.chmod(0o755)
    return folder


class Program:
    """A stand-in for ``recon-all``: every call is noted, and writes files of FreeSurfer's names. ``stop``: the flag of the call that
    fails after it has begun."""

    def __init__(self, implementation: str = "replica") -> None:
        self.calls: list[tuple[list[str], dict]] = []
        self.stop, self.implementation = "", implementation

    def __call__(self, said, subjects_dir, *, home, settings):
        words: dict = {"-parallel": False}
        flags, given = [], iter(map(str, said))
        for word in given:
            if word in ("-s", "-openmp", "-i", "-expert", "-T2", "-FLAIR"):
                words[word] = next(given)
            elif word in ("-parallel", "-no-v8", "-autorecon1"):
                words[word] = True
            else:
                flags.append(word)
        self.calls.append((flags, words))
        assert words["-no-v8"] and home.is_dir()
        images, folder = words.get("-i"), Path(subjects_dir) / words["-s"]
        if images and folder.exists():
            raise RuntimeError("you are trying to re-run an existing subject")
        scripts = folder / "scripts"
        scripts.mkdir(parents=True, exist_ok=True)
        assert not list(scripts.glob("IsRunning*"))
        _put(scripts / "IsRunning.lh+rh", "HEMI lh rh\nPROCESSID 999999999 \n")
        _put(folder / "surf" / f"{len(flags)}-{flags[-1]}", "half")
        if self.stop in flags:
            raise RuntimeError(f"recon-all stopped in {self.stop}")
        (folder / "surf" / f"{len(flags)}-{flags[-1]}").unlink()
        if images:
            assert words["-autorecon1"] is True
            _head(folder / "mri")
            average = Path(subjects_dir) / "fsaverage"
            if os.name == "nt":  # recon-all could not make the link, and finds the files
                assert (average / "label/lh.V1.label").is_file()
            else:
                average.symlink_to(folder)
        if "-segstats" in flags:
            for name in surfaces.VOLUMES:
                if name not in ("mri/T1.mgz", "mri/brainmask.mgz"):
                    _put(folder / name, name)
            for h in ("lh", "rh"):
                _put(folder / f"label/{h}.cortex.label", h)
                for name in surfaces.ON_SURFACE:
                    _put(folder / f"surf/{h}.{name}", name)
        (scripts / "IsRunning.lh+rh").unlink()


def _program(monkeypatch, implementation: str) -> Program:
    made = Program(implementation)

    def middle(found, h, out, settings):
        _put(out / f"{h}.midthickness", "middle")
        return out / f"{h}.midthickness", None

    def port(family, name, settings):
        return implementation, Tool(name, implementation, "package", "1")

    monkeypatch.setattr(reconall, "_recon_all", made)
    monkeypatch.setattr(surfaces, "_middle", middle)
    monkeypatch.setattr(reconall, "port", port)
    return made


@pytest.fixture
def program(monkeypatch, home) -> Program:
    return _program(monkeypatch, "replica")


def _images(folder: Path, size: tuple[float, float, float] = (1.0, 1.5, 1.25)) -> tuple[Path, Path]:
    folder.mkdir(parents=True, exist_ok=True)
    return _brain(folder / "t1w.nii.gz", size, 26), _brain(folder / "brain.nii.gz", size)


def test_the_reconstruction(tmp_path, program):
    t1w, brain = _images(tmp_path / "in")
    work = Work(tmp_path / "work")
    made = work.run(reconall.reconstruct, t1w, brain, subject="sub-01", settings=FIX)
    first, *second = program.calls
    assert first[0] == ["-noskullstrip", "-noT2pial", "-noFLAIRpial"] and "-expert" not in first[1]
    asked = [f for flags, _ in second for f in flags]
    assert len(asked) == len(set(asked)) == 40 and asked[:3] == ["-gcareg", "-canorm", "-careg"]
    for flags, words in second:
        # the hemispheres side by side share the threads
        side = "-sphere" in flags or "-fix" in flags or words["-parallel"]
        assert (words["-parallel"], words["-openmp"]) == ((True, "2") if side else (False, "4")), flags  # fmt: skip
    assert made.folder.name == "sub-01" and "surf/lh.midthickness" in made.files
    assert (made.folder / "mri/brainmask.mgz").is_file()
    assert not (made.folder.parent / "fsaverage").exists()
    one = Work(tmp_path / "one")
    program.calls.clear()
    one.run(reconall.reconstruct, t1w, brain, subject="sub-01", settings=dataclasses.replace(FIX, n_threads=1))  # fmt: skip
    assert {(w["-parallel"], w["-openmp"]) for _, w in program.calls} == {(False, "1")}
    assert one.key(reconall.reconstruct, (t1w,), {"settings": FIX}) == work.key(
        reconall.reconstruct, (t1w,), {"settings": dataclasses.replace(FIX, n_threads=1)}
    )


def test_the_reconstruction_by_the_clean_room(tmp_path, home, monkeypatch):
    """The same steps in two calls, each with all of the threads: recon-all's clean room knows itself what can go side by side."""
    program = _program(monkeypatch, "clean-room")
    t1w, brain = _images(tmp_path / "in")
    made = Work(tmp_path / "work").run(
        reconall.reconstruct, t1w, brain, subject="sub-01", settings=FIX
    )
    first, *second = program.calls
    assert first[0] == ["-noskullstrip", "-noT2pial", "-noFLAIRpial"] and len(second) == 2
    assert [f for flags, _ in second for f in flags] == [f for c in reconall.SECOND for f in c.flags]  # fmt: skip
    assert second[0][0] == ["-gcareg", "-canorm", "-careg"]
    assert {(w["-parallel"], w["-openmp"]) for _, w in program.calls} == {(False, "4")}
    assert made.tools[0].port == "clean-room"
    assert not (made.folder.parent / "fsaverage").exists()
    # nothing of the replica's is asked for
    monkeypatch.setattr(_replica, "search_dirs", lambda: [])
    monkeypatch.setattr(_replica, "find", lambda family, name: None)
    monkeypatch.setenv("PATH", str(tmp_path / "nothing"))
    assert reconall.atlases(FIX, contrast=True) == home
    assert reconall.memory(FIX) < 3


def test_a_reconstruction_that_was_stopped(tmp_path, program):
    t1w, brain = _images(tmp_path / "in")
    program.stop = "-sphere"

    def go() -> surfaces.Reconstruction:
        return Work(tmp_path / "work").run(
            reconall.reconstruct, t1w, brain, subject="sub-01", settings=FIX
        )

    with pytest.raises(RuntimeError, match="stopped in -sphere"):
        go()
    (folder,) = (tmp_path / "work").glob("reconall-*")
    assert (folder / "sub-01/surf/1--sphere").is_file()
    count, program.stop = len(program.calls), ""
    program.calls.clear()
    made = go()
    assert program.calls[0][0] == ["-sphere"] and count + len(program.calls) == 1 + len(reconall.SECOND) + 1  # fmt: skip
    assert not (made.folder / "surf/1--sphere").exists()
    # a recon-all whose larmorprepx was killed works on
    program.stop = "-sphere"
    with pytest.raises(RuntimeError):
        Work(tmp_path / "other").run(reconall.reconstruct, t1w, brain, subject="s", settings=FIX)
    (folder,) = (tmp_path / "other").glob("reconall-*")
    _put(folder / "s/scripts/IsRunning.lh+rh", f"PROCESSID {os.getppid()}\n")
    with pytest.raises(Busy, match=f"process {os.getppid()}"):
        Work(tmp_path / "other").run(reconall.reconstruct, t1w, brain, subject="s", settings=FIX)
    # (the mark of a call that failed in this process is none)
    _put(folder / "s/scripts/IsRunning.lh+rh", f"PROCESSID {os.getpid()}\n")
    program.stop = ""
    Work(tmp_path / "other").run(reconall.reconstruct, t1w, brain, subject="s", settings=FIX)


@pytest.mark.parametrize("settings", [FIX, REPRODUCE])
def test_small_voxels(tmp_path, program, settings):
    """fMRIPrep says ``-hires`` to the first call alone (PIPE-113)."""
    t1w, brain = _images(tmp_path / "in", (0.8, 0.8, 0.8))
    with pytest.warns(lx.UpstreamDefectWarning, match="PIPE-113"):
        reconall.reconstruct(t1w, brain, subject="s", out_dir=tmp_path / "out", settings=settings)
    first, *second = program.calls
    assert first[0][0] == "-hires"
    assert Path(first[1]["-expert"]).read_text() == "mris_inflate -n 50\n"
    assert {"-hires" in flags for flags, _ in second} == {not settings.reproduce}
    program.calls.clear()
    with warnings.catch_warnings():
        warnings.simplefilter("error", lx.UpstreamDefectWarning)
        reconall.reconstruct(
            t1w, brain, subject="s", submillimetre=False, out_dir=tmp_path / "coarse", settings=settings
        )  # fmt: skip
    assert not any("-hires" in flags for flags, _ in program.calls)


def test_long_names():
    """FreeSurfer's own programs end in such folders, and so do their replicas with ``"reproduce"``."""
    short, long = Path("w") / ("a" * 100), Path("w") / ("a" * 140)
    reconall.check_folder(long, "sub-01", FIX)
    reconall.check_folder(short, "sub-01", REPRODUCE)
    with pytest.raises(ValueError, match="choose a shorter working folder"):
        reconall.check_folder(long, "sub-01", REPRODUCE)


def test_a_second_contrast(tmp_path, program, monkeypatch):
    monkeypatch.setattr(_replica, "find", lambda family, name: "there")
    t1w, brain = _images(tmp_path / "in")
    fine, thick = _brain(tmp_path / "in/t2w.nii.gz", (1, 1, 1.15)), _brain(tmp_path / "in/f.nii.gz", (1, 1, 1.2))  # fmt: skip
    assert reconall.contrast((fine, thick), (fine,)) == (fine, None)
    assert reconall.contrast((thick, fine), (fine,)) == (None, fine)
    assert reconall.contrast((), (thick,)) == reconall.contrast((), ()) == (None, None)
    for kind, flag in (("t2w", "-T2pial"), ("flair", "-FLAIRpial")):
        program.calls.clear()
        out = tmp_path / kind
        reconall.reconstruct(t1w, brain, subject="s", out_dir=out, settings=FIX, **{kind: fine})
        first, *second = program.calls
        assert first[1]["-T2" if kind == "t2w" else "-FLAIR"] == str(fine)
        assert ("-FLAIR" if kind == "t2w" else "-T2") not in first[1]
        assert [flags for flags, _ in second if flag in flags] == [[flag, "-white", "-pial"]]
    with pytest.raises(ValueError, match="not by both"):
        reconall.reconstruct(t1w, brain, subject="s", t2w=fine, flair=fine, out_dir=tmp_path / "x", settings=FIX)  # fmt: skip
    # not the same reconstruction
    what, work = reconall.ToMake(tmp_path / "fs/s"), Work(tmp_path / "work")
    reconall.obtain(what, t1w, brain, work, FIX)
    program.calls.clear()
    reconall.obtain(what, t1w, brain, work, FIX, t2w=fine)
    assert len(program.calls) == 1 + len(reconall.SECOND)
    # the program that recon-all's replica starts for it
    monkeypatch.setattr(_replica, "find", lambda family, name: None)
    with pytest.raises(MissingToolError, match="starts tkregister2_cmdl, which is not installed"):
        reconall.atlases(FIX, contrast=True)
    assert reconall.atlases(FIX)


def test_the_folder_of_freesurfer(tmp_path, program, caplog):
    t1w, brain = _images(tmp_path / "in")
    what = reconall.ToMake(tmp_path / "fs/sub-01")
    made = reconall.obtain(what, t1w, brain, Work(tmp_path / "work"), FIX)
    assert made.folder == what.place and reconall.is_ours(what.place)
    assert not reconall.is_ours(tmp_path / "work") and [p.name for p in what.place.parent.iterdir()] == ["sub-01"]  # fmt: skip
    record = json.loads((what.place / reconall.RECORD).read_text("utf-8"))
    assert record["Tools"][0] == {
        "name": "recon-all",
        "port": "replica",
        "package": "package",
        "version": "1",
    }
    assert [t.name for t in made.tools] == ["recon-all", "mris_expand"]
    # made of the same images: the one that is there, with what somebody has changed in it, and no working folder is needed
    _put(what.place / "surf/lh.white", "by hand")
    program.calls.clear()
    work = Work(tmp_path / "another")
    again = reconall.obtain(what, t1w, brain, work, FIX)
    assert program.calls == [] and again["surf/lh.white"].read_text() == "by hand"
    assert again.tools == made.tools
    assert work.history[0].read and not (tmp_path / "another").exists()
    # what it took stands beside it, for the record and the report of a run that finds it there
    assert record["Seconds"] == work.history[0].seconds and "Memory" in record
    assert work.history[0].options == {"subject": "sub-01", "submillimetre": True}
    # of other images: made anew, and the first one is kept
    other = _brain(tmp_path / "in/other.nii.gz", (1.0, 1.4, 1.2))
    made = reconall.obtain(what, t1w, other, work, FIX)
    aside = [p for p in what.place.parent.iterdir() if p.name != "sub-01"]
    assert len(program.calls) == 1 + len(reconall.SECOND) and made["surf/lh.white"].read_text() == "white"  # fmt: skip
    assert len(aside) == 1 and (aside[0] / "surf/lh.white").read_text() == "by hand"
    assert "was made of another T1w or brain mask" in caplog.text


def test_recon_all_starts_this_larmorx_again(tmp_path):
    """The clean room runs its programs in processes of larmorx's own, which do not get this process's variables: they are of this very
    package, not of another larmorx that is installed."""
    env = {k: v for k, v in os.environ.items() if k != "PYTHONPATH"}
    command = [*own_program().split("\x1f"), "--version"]
    done = subprocess.run(
        command, env=env, cwd=tmp_path, capture_output=True, text=True, check=True
    )
    assert done.stdout.strip() == f"larmorx {lx.__version__}"
    here = os.path.dirname(os.path.dirname(os.path.abspath(lx.__file__)))
    assert repr(here) in command[3]


# -- the command -----------------------------------------------------------------------------------


def _request(*words: str) -> run.Request:
    return cli._request(cli.build_parser().parse_args(["d", "o", "participant", *words]), [])


def test_words_about_the_reconstruction(tmp_path):
    """fMRIPrep's words: a reconstruction by default."""
    made = _request("--cifti-output")
    assert made.reconstruct and made.submillimetre
    assert made.reconstructions == Path("o").absolute() / "sourcedata/freesurfer"
    assert _request("--fs-reconall").reconstruct  # (said before it was the default)
    made = _request("--fs-subjects-dir", str(tmp_path / "new"), "--no-submm-recon")
    assert made.reconstruct and made.reconstructions == tmp_path / "new" and not made.submillimetre
    made = _request("--fs-no-reconall", "--fs-subjects-dir", str(tmp_path))
    assert not made.reconstruct and made.reconstructions is None
    with pytest.raises(ValueError, match="not both"):
        _request("--fs-reconall", "--fs-no-reconall")
    # finished ones alone
    made = _request("--fs-subjects-dir", str(tmp_path), "--fs-no-resume")
    assert not made.reconstruct and made.reconstructions == tmp_path
    with pytest.raises(ValueError, match="there is no folder"):
        _request("--fs-subjects-dir", str(tmp_path / "none"), "--fs-no-resume")
    # the images of other contrasts, and what a functional run is laid on first
    assert _request().contrasts == ("t2w", "flair")
    assert _request("--ignore", "t2w").contrasts == ("flair",)
    assert _request("--bold2anat-init", "header").functional.start == "header"
    with pytest.raises(ValueError, match="--fs-no-reconall leaves them out"):
        _request("--bold2anat-init", "header", "--fs-no-reconall")
    with pytest.raises(ValueError, match="no-bbr leaves it out"):
        _request("--bold2anat-init", "header", "--force", "no-bbr")
    r, group = _request("--ignore", "flair"), Group("01", None, {"t2w": ("a",), "flair": ("b",)})
    assert run._contrasts(r, group) == (("a",), ())


def test_what_is_made_and_what_is_used(tmp_path, caplog):
    r = _request("--fs-subjects-dir", str(tmp_path))
    group = Group("01", None, {"t1w": []})
    place = tmp_path / "sub-01"
    assert run._reconstruction(r, tmp_path, group) == reconall.ToMake(place)
    # one that another program began
    _put(place / "mri/orig.mgz", "")
    with pytest.raises(
        surfaces.ReconstructionError, match="larmorprepx did not make it: finish it"
    ):
        run._reconstruction(r, tmp_path, group)
    # finished, by another program
    for name in (*surfaces.VOLUMES, "label/lh.cortex.label", "label/rh.cortex.label"):
        _put(place / name, "")
    for h in ("lh", "rh"):
        for name in surfaces.ON_SURFACE:
            _put(place / f"surf/{h}.{name}", "")
    with caplog.at_level("INFO", logger="larmorx.larmorprepx"):
        found = run._reconstruction(r, tmp_path, group)
    assert isinstance(found, surfaces.Reconstruction) and "is used as it is" in caplog.text
    # finished, by larmorprepx: whether of the same images is seen when they are there
    _put(place / reconall.RECORD, '{"MadeOf": "k", "Tools": []}')
    assert run._reconstruction(r, tmp_path, group) == reconall.ToMake(place)
    only = _request("--fs-subjects-dir", str(tmp_path), "--fs-no-resume")
    assert isinstance(run._reconstruction(only, tmp_path, group), surfaces.Reconstruction)


def test_freesurfers_files(home, monkeypatch, tmp_path, caplog):
    """An installed FreeSurfer's when they are 8.2.0's, else larmorx's own copies: the same everywhere."""
    asked, cache = [], tmp_path / "cache"

    def fetch(names, *, say):
        asked.append(names)
        return {"freesurfer-atlases": cache, "freesurfer-fsaverage": cache}

    monkeypatch.setattr(_fetch, "fetch_sets", fetch)
    assert reconall.atlases(CLEAN) == home and asked == []
    _put(home / "average/atlas.gca", "average/atlas.GCA")  # of another release, as long
    (home / "SubCorticalMassLUT.txt").unlink()
    with caplog.at_level("INFO", logger="larmorx.larmorprepx"):
        assert reconall.atlases(CLEAN) == cache and asked == [["freesurfer"]]
    assert "FREESURFER_HOME lacks SubCorticalMassLUT.txt and 1 more files" in caplog.text
    monkeypatch.delenv("FREESURFER_HOME")
    assert reconall.atlases(CLEAN) == cache

    def no(names, *, say):
        raise _fetch.FetchError("no network: save it")

    monkeypatch.setattr(_fetch, "fetch_sets", no)
    with pytest.raises(MissingToolError, match=r"no network: save it\n.*--fs-no-reconall"):
        reconall.atlases(CLEAN)


def test_the_program_that_the_replica_starts(home, program, monkeypatch, tmp_path):
    """larmorx's own: beside Python, whatever the PATH says."""
    monkeypatch.setenv("PATH", str(tmp_path / "nothing"))
    assert Path(reconall._larmorx()).parent == tmp_path / "scripts"
    monkeypatch.setattr(_replica, "search_dirs", lambda: [])
    with pytest.raises(MissingToolError, match="starts the program larmorx"):
        reconall.atlases(FIX)
    monkeypatch.setenv("PATH", str(tmp_path / "scripts"))
    assert Path(reconall._larmorx()).parent == tmp_path / "scripts"


def test_the_table_of_freesurfers_files():
    """What recon-all was seen to read is in larmorx's table of the files from outside."""
    table, sides = reconall._table(), ("lh", "rh")
    areas = ("BA1", "BA44", "V1", "MT", "entorhinal", "perirhinal")
    seen = {"SubCorticalMassLUT.txt", "WMParcStatsLUT.txt", "ASegStatsLUT.txt", "average/RB_all_2020-01-02.gca"}  # fmt: skip
    for h in sides:
        seen.add(f"average/{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif")
        seen |= {f"average/{h}.{a}aparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs" for a in ("DK", "CD", "DKT")}  # fmt: skip
        seen |= {f"subjects/fsaverage/surf/{h}.{s}" for s in ("white", "sphere.reg")}
        seen |= {f"subjects/fsaverage/label/{h}.{a}_exvivo{e}.label" for a in areas for e in ("", ".thresh")}  # fmt: skip
    assert seen <= set(table) and len(table) > 100
    assert reconall._version() == reconall._version() and len(reconall._version()) == 16
