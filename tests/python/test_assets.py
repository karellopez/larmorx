# SPDX-License-Identifier: Apache-2.0
"""The files from outside: ``lx.assets``, ``lx.fetch``, ``larmorx fetch`` and what a program gets
(:mod:`larmorx._assets`, :mod:`larmorx._fetch`). Nothing here leaves the computer: the downloads
themselves are tested against a server of the test's own in ``crates/larmorx-core/src/assets/tests.rs``
and in ``test_freesurfer_talairach.py``."""

from __future__ import annotations

from pathlib import Path

import pytest

import larmorx as lx
from larmorx import _core, _fetch, cli

STAMP = b"freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45\n"


@pytest.fixture
def cache(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """An empty data cache, and no downloads."""
    for name in ("FREESURFER_HOME", "FSLDIR", "LARMORX_FSL_DATA_PACKAGE", "LARMORX_SDCFLOWS_ATLAS"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "data"))
    monkeypatch.setenv("LARMORX_OFFLINE", "1")
    return tmp_path / "data"


def test_the_list(cache: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    sets = {a.name: a for a in lx.assets()}
    families = {"freesurfer", "fsl", "sdcflows", "surface", "templateflow"}
    assert {a.family for a in sets.values()} >= families
    fsl = sets["fsl-standard"]
    assert (fsl.files, fsl.size, fsl.download) == (3, 1_420_897, 196_312_969)
    assert (fsl.present, fsl.complete, fsl.installed) == (0, False, None)
    assert fsl.folder == cache / "fsl" / "fsl-data_standard-2208.0-0"
    assert "FSL Licence" in fsl.licence and "Oxford" in fsl.owner
    # an installed original with every file
    home = tmp_path / "fsl"
    for row in _core.assets_table():
        if row[0] == "fsl-standard":
            for path, *_ in row[7]:
                (home / "data" / path).parent.mkdir(parents=True, exist_ok=True)
                (home / "data" / path).write_bytes(b"")
    monkeypatch.setenv("FSLDIR", str(home))
    assert {a.name: a.installed for a in lx.assets()}["fsl-standard"] == home / "data"
    # the files of one program's folder lie as in FreeSurfer's own
    freesurfer = [a for a in sets.values() if a.family == "freesurfer"]
    assert {a.folder for a in freesurfer} == {cache / "freesurfer-8.2.0"}
    assert sum(a.files for a in freesurfer) == 109


def test_a_file_for_a_program(cache: Path, tmp_path: Path, monkeypatch) -> None:
    # one that the table holds itself: it comes without a network
    said: list[str] = []
    path = Path(_fetch.need("freesurfer", "build-stamp.txt", say=said.append))
    assert path == cache / "freesurfer-8.2.0" / "build-stamp.txt" and path.read_bytes() == STAMP
    assert said == []
    listed = (cache / "freesurfer-8.2.0" / "MANIFEST.tsv").read_text(encoding="utf-8")
    assert listed.splitlines()[1].startswith("build-stamp.txt\t56\t")
    # one that is nowhere: the places and the way out are named
    atlas = "average/RB_all_2020-01-02.gca"
    with pytest.raises(lx.FetchError) as e:
        _fetch.need("freesurfer", atlas)
    for word in (atlas, "FREESURFER_HOME (not set)", "LARMORX_OFFLINE", "`larmorx fetch freesurfer-atlases`"):  # fmt: skip
        assert word in str(e.value)
    # an installed original's, as it is
    (tmp_path / "average").mkdir()
    (tmp_path / atlas).write_bytes(b"another release's")
    monkeypatch.setenv("FREESURFER_HOME", str(tmp_path))
    assert Path(_fetch.need("freesurfer", atlas)) == tmp_path / atlas
    with pytest.raises(lx.FetchError, match="knows no file nosuch"):
        _fetch.need("freesurfer", "nosuch")


def test_fetch_and_check(cache: Path, tmp_path: Path, capsys) -> None:
    with pytest.raises(ValueError, match="name what to fetch: all, freesurfer, freesurfer-atlases"):
        lx.fetch()
    with pytest.raises(ValueError, match="nothing to fetch is named 'nosuch'"):
        lx.fetch("fsl", "nosuch")
    with pytest.raises(lx.FetchError, match="LARMORX_OFFLINE is set"):
        lx.fetch("all")
    package = tmp_path / "not-the-package.tar.bz2"
    package.write_bytes(b"not FSL's package")
    with pytest.raises(lx.FetchError, match=r"not FSL's fsl-data_standard-2208\.0-0"):
        lx.fetch("fsl", fsl_package=package, quiet=True)
    assert "not-the-package" not in capsys.readouterr().err
    # nothing is there: an error only where it is asked for by name
    assert set(lx.fetch(check=True)) == {a.name for a in lx.assets()}
    with pytest.raises(lx.FetchError, match=r"sdcflows-syn: fmap_atlas\.nii\.gz is not there"):
        lx.fetch("sdcflows", check=True)
    damaged = cache / "sdcflows-2.17.1" / "fmap_atlas.nii.gz"
    damaged.parent.mkdir(parents=True)
    damaged.write_bytes(b"\0" * 5_801_500)
    assert {a.name: a.complete for a in lx.assets()}["sdcflows-syn"]
    with pytest.raises(lx.FetchError, match=r"fmap_atlas\.nii\.gz is damaged: its SHA-256 is"):
        lx.fetch(check=True)
    # sdcflows' prior: a damaged copy is not taken, and the other ways are named
    with pytest.raises(lx.FetchError, match=r"LARMORX_OFFLINE is set.*LARMORX_SDCFLOWS_ATLAS"):
        lx.sdcflows.fmap_atlas()


def test_the_command(cache: Path, capsys) -> None:
    assert cli.run(["larmorx", "fetch"]) == 0
    out, err = capsys.readouterr()
    assert err == "" and str(cache) in out and "LARMORX_OFFLINE is set" in out
    for a in lx.assets():
        assert any(line.split()[:2] == [a.name, a.family] for line in out.splitlines())
    assert cli.run(["lx", "fetch", "fsl"]) == 1
    out, err = capsys.readouterr()
    assert out == "" and err.startswith("error: LARMORX_OFFLINE is set")
    assert cli.run(["lx", "fetch", "--check", "surface"]) == 1
    assert capsys.readouterr().out == "fslr-164k: not there\nfslr-fsaverage: not there\n"
    assert cli.run(["lx", "fetch", "nosuch"]) == 2


def test_an_original_whose_files_change(cache: Path, tmp_path: Path, monkeypatch) -> None:
    """TemplateFlow's folder counts only where its file is the table's."""
    name = "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-02_desc-brain_mask.nii.gz"
    theirs = tmp_path / "theirs"
    (theirs / name).parent.mkdir(parents=True)
    (theirs / name).write_bytes(b"a newer one")
    monkeypatch.setenv("TEMPLATEFLOW_HOME", str(theirs))
    with pytest.raises(lx.FetchError, match=r"TEMPLATEFLOW_HOME .*\(another version\)"):
        _fetch.need("templateflow", name)
    # (a folder that the call names, in the place of the variable's)
    with pytest.raises(lx.FetchError) as e:
        _fetch.need("templateflow", name, home=tmp_path / "nowhere")
    assert "nowhere" in str(e.value) and "another version" not in str(e.value)
    assert {a.name: a.installed for a in lx.assets()}["templateflow-larmorprepx"] is None
    assert _fetch.known("templateflow")[name][1].startswith(
        "https://templateflow.s3.amazonaws.com/"
    )
    assert _fetch.offline()
