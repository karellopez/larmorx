# SPDX-License-Identifier: Apache-2.0
"""larmorprepx's templates without ``--templates``: TemplateFlow's folder says which files there are, larmorx's table which
version of them is read (:mod:`larmorx.pipelines.larmorprepx.templates`). Nothing here leaves the computer."""

from __future__ import annotations

import dataclasses
from pathlib import Path
from types import SimpleNamespace

import pytest

from larmorx import _core, _fetch
from larmorx.pipelines.larmorprepx import cli, run
from larmorx.pipelines.larmorprepx.derivatives import Derivatives
from larmorx.pipelines.larmorprepx.settings import Settings
from larmorx.pipelines.larmorprepx.templates import Space, TemplateError, Templates, templates_of

MASK = "tpl-MNI152NLin2009cAsym/tpl-MNI152NLin2009cAsym_res-02_desc-brain_mask.nii.gz"
SPACE = "MNI152NLin2009cAsym"


def _table() -> dict[str, int]:
    """The set's files with their sizes."""
    rows = {row[0]: row[7] for row in _core.assets_table()}["templateflow-larmorprepx"]
    return {path: size for path, size, *_ in rows}


class _Client:
    """TemplateFlow's client: its folder, and what it was asked for."""

    def __init__(self, root: Path) -> None:
        self.cache = SimpleNamespace(config=SimpleNamespace(root=root))
        self.asked: list[str] = []

    def get(self, template: str, **entities: object) -> None:
        self.asked.append(template)
        for p in (self.cache.config.root / f"tpl-{template}").iterdir():
            p.write_bytes(b"the newest")


@pytest.fixture
def ours(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Templates:
    """Templates on a folder of TemplateFlow's in which no file was fetched yet, an empty data cache, and no downloads."""
    for name in ("TEMPLATEFLOW_HOME", "FREESURFER_HOME"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "data"))
    monkeypatch.setenv("LARMORX_OFFLINE", "1")
    root = tmp_path / "theirs"
    for name in [*_table(), "tpl-Other/tpl-Other_res-01_T1w.nii.gz"]:
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        (root / name).write_bytes(b"")
    templates = templates_of(None)
    templates.__dict__["_client"] = _Client(root)
    return templates


def test_a_file_in_the_version_of_the_table(ours: Templates, tmp_path: Path) -> None:
    def mask() -> Path | None:
        return ours.get(SPACE, resolution=2, desc="brain", suffix="mask")

    # nowhere: the places, the way out, and --templates
    with pytest.raises(TemplateError) as e:
        mask()
    for word in (MASK.split("/")[1], "TEMPLATEFLOW_HOME", "LARMORX_OFFLINE is set", "`larmorx fetch templateflow-larmorprepx`", "--templates"):  # fmt: skip
        assert word in str(e.value)
    assert "another version" not in str(e.value)
    # TemplateFlow's folder has a newer one: it is not taken
    (ours.root / MASK).write_bytes(b"newer")
    with pytest.raises(TemplateError, match=r"desc-brain_mask\.nii\.gz \(another version\)"):
        mask()
    assert ours.used == {}
    # the data cache has it (what lies there is known by its size)
    here = tmp_path / "data" / "templateflow-1" / MASK
    here.parent.mkdir(parents=True)
    here.write_bytes(b"\0" * _table()[MASK])
    assert mask() == here and ours.used == {MASK: here}
    assert ours._client.asked == []
    # its name in the JSON files is TemplateFlow's, wherever it lies
    out = Derivatives(tmp_path / "out", ours, Settings(), None)
    assert out.uri(here) == f"bids:templateflow:{MASK}"
    assert out.uri(ours.root / "tpl-Other" / "x") == "bids:templateflow:tpl-Other/x"


def test_a_template_that_the_table_does_not_know(ours: Templates, monkeypatch) -> None:
    with pytest.raises(TemplateError, match=r"tpl-Other_res-01_T1w.*LARMORX_OFFLINE is set"):
        ours.get("Other", suffix="T1w")
    assert ours._client.asked == []
    monkeypatch.setenv("LARMORX_OFFLINE", "0")
    path = ours.get("Other", suffix="T1w")
    assert path is not None and path.read_bytes() == b"the newest"
    assert ours._client.asked == ["Other"]
    # there already: as it is
    monkeypatch.setenv("LARMORX_OFFLINE", "1")
    assert Templates().used == {} and ours.get("Other", suffix="T1w") == path


def test_a_folder_of_one_s_own_is_taken_as_it_is(ours: Templates) -> None:
    (ours.root / MASK).write_bytes(b"newer")
    own = templates_of(ours.root)
    assert own.get(SPACE, resolution=2, desc="brain", suffix="mask") == ours.root / MASK
    with pytest.raises(TemplateError, match="empty placeholder"):
        own.get(SPACE, resolution=1, desc="brain", suffix="mask")
    with pytest.raises(TemplateError) as e:
        own._fsaverage_on_fslr()
    assert str(e.value).count("https://raw.githubusercontent.com/Washington-University/") == 2
    with pytest.raises(TemplateError, match="--no-msm") as e:
        own._fslr_folds()
    assert str(e.value).count("https://raw.githubusercontent.com/Washington-University/") == 4


def test_the_table_has_what_the_runs_read(ours: Templates, monkeypatch) -> None:
    """The set is what larmorprepx's own choices ask for, neither less (a run without a network would stop) nor more."""
    asked: dict[str, set[str]] = {"templateflow": set(), "surface": set()}

    def need(family: str, path: str, **_: object) -> str:
        assert path in _fetch.known(family)
        asked[family].add(path)
        return str(ours.root / path)

    monkeypatch.setattr(_fetch, "need", need)
    ours.brain()
    ours.bold()
    for space in (SPACE, "MNI152NLin6Asym"):
        for resolution in (1, 2):
            ours.head(Space(space), resolution)
    for kind in ("91k", "170k"):
        assert len(ours.fslr(kind).folds or ()) == 2
    for name in ("fsaverage", "fsaverage6", "fsaverage5", "fsaverage4"):
        ours.surface(name, parcels=True)
    for name in ("fsLR:den-32k", "fsLR:den-59k", "fsLR:den-164k", "onavg:den-10k", "onavg:den-41k"):
        ours.surface(name)
    ours.names_of_labels()
    assert asked["templateflow"] == set(_table())
    assert asked["surface"] == set(_fetch.known("surface"))
    assert ours._client.asked == []


@pytest.mark.parametrize("kind", ["91k", "170k"])
@pytest.mark.parametrize("mode", ["fix", "reproduce"])
def test_what_a_run_with_cifti_files_reads(
    ours: Templates, monkeypatch, kind: str, mode: str
) -> None:
    """Everything a run asks for before its first stage is there: at 1.6 mm TemplateFlow has the structures below the cortex
    alone (``--cifti-output 170k`` looked for a head there and stopped)."""
    monkeypatch.setattr(_fetch, "need", lambda family, path, **_: str(ours.root / path))
    words = ["d", "o", "participant", "--cifti-output", kind, "--upstream-defects", mode]
    request = cli._request(cli.build_parser().parse_args(words), [])
    made = run._spaces(dataclasses.replace(request, templates=ours))
    assert made.fslr is not None and made.below is not None
    assert made.fslr.subcortex.name.endswith(f"_res-{'02' if kind == '91k' else '06'}_atlas-HCP_dseg.nii.gz")  # fmt: skip
    grid = {"91k": "res-02_desc-brain_mask", "170k": "res-01_desc-brain_mask"}[kind]
    if kind == "170k" and mode == "fix":
        grid = "res-06_atlas-HCP_dseg"
    assert made.below.brain_mask.name == f"tpl-MNI152NLin6Asym_{grid}.nii.gz"
