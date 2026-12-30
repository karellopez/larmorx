# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer``'s scripts where FreeSurfer is not installed."""

from __future__ import annotations

import pytest

import larmorx as lx


def test_the_atlases_are_asked_of_the_data_cache(tmp_path, monkeypatch):
    """Without FreeSurfer's folder `rca_surfreg` looks into larmorx's data cache; with downloads forbidden it says what is missing and how to get
    it, and makes nothing."""
    monkeypatch.delenv("FREESURFER_HOME", raising=False)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "data"))
    monkeypatch.setenv("LARMORX_OFFLINE", "1")
    (tmp_path / "s/scripts").mkdir(parents=True)
    with pytest.raises(Exception, match=r"rh\.folding\.atlas.*`larmorx fetch`") as told:
        lx.freesurfer.rca_surfreg("s", right=True, subjects_dir=tmp_path, implementation="clean-room")  # fmt: skip
    assert "LARMORX_OFFLINE is set" in str(told.value)
    assert not any((tmp_path / "s/scripts").iterdir())
