# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``recon-all``, the clean room (crate larmorx-fs-recon), on a whole recorded head where the suite's stand-ins cannot see: that a step's
program knows the words that recon-all gives it."""

import os
import shutil
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx

fs = lx.freesurfer
pytestmark = pytest.mark.filterwarnings("ignore::larmorx.UpstreamDefectWarning")
HEAD = "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01"
PLACES = [*Path(__file__).resolve().parents, Path(os.environ.get("LARMORX_WORKSPACE", "."))]
RECORDED = next((p / HEAD for p in PLACES if (p / HEAD).is_dir()), None)


@pytest.mark.skipif(RECORDED is None, reason="no recorded head")
def test_the_registration_with_a_file_of_options(tmp_path: Path, monkeypatch) -> None:
    """The registration of a whole head's surfaces with a file of expert options, really run (FreeSurfer's recon-all ends before it: FS-1834, FS-2458).
    Without a file `reproduce` gives FreeSurfer's own registration, to the last bit; words for another program
    leave larmorx's as it is without the file, words for its program are in the call and change it."""
    monkeypatch.setenv(
        "FREESURFER_HOME", str(RECORDED.parents[3] / "root/usr/local/freesurfer/8.2.0")
    )
    monkeypatch.delenv("FS_V8_XOPTS", raising=False)
    shutil.copytree(RECORDED / "surf", tmp_path / "s/surf")
    (tmp_path / "s/mri").mkdir()
    given = {"v8": False, "openmp": 4, "subjects_dir": tmp_path, "implementation": "clean-room"}
    flags = ["-surfreg", "-xopts-overwrite"]

    def registered(expert: Path | None, told: str, defects: str = "fix") -> list[np.ndarray]:
        for path in (tmp_path / "s/surf").glob("*.sphere.reg"):
            path.unlink()
        r = fs.recon_all("s", flags=flags, expert=expert, upstream_defects=defects, **given)
        assert "finished without error" in r.log
        calls = [s for s in r.log.splitlines() if s.split()[:1] == ["mris_register"]]
        assert len(calls) == 2 and all(told in s for s in calls), calls
        return [fs.read_surface(r.folder / f"surf/{h}.sphere.reg").vertices for h in ("lh", "rh")]

    other, own = tmp_path / "other.txt", tmp_path / "own.txt"
    other.write_text("mris_inflate -n 50\n")
    own.write_text("mris_inflate -n 50\nmris_register -norot\n")
    theirs = [fs.read_surface(RECORDED / f"surf/{h}.sphere.reg").vertices for h in ("lh", "rh")]
    assert all(map(np.array_equal, registered(None, "", "reproduce"), theirs))
    plain = registered(None, "")
    assert all(map(np.array_equal, registered(other, ""), plain))
    assert not any(map(np.array_equal, registered(own, " -norot "), plain))
