# SPDX-License-Identifier: Apache-2.0
"""``lx.freesurfer.talairach_avi`` and its command line, on a small synthetic atlas (32³ voxels of
8 mm, given by ``atlas_dir``), and the checked download of FreeSurfer's (:mod:`larmorx._fetch`),
from a server of this machine. How close the transform is to FreeSurfer's: ``docs/validation/``."""

from __future__ import annotations

import hashlib
import http.server
import os
import threading
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core, _fetch, cli

MASK = "711-2B_as_mni_average_305_mask"
SIDE, MM = 32, 8.0
#: The conformed axes (left, inferior, anterior) of 8 mm, the grid centred near the origin.
CONFORMED = np.array([[-8.0, 0, 0, 132], [0, 0, 8, -131], [0, -8, 0, 130.5], [0, 0, 0, 1]])


def _brightness(x: np.ndarray, y: np.ndarray, z: np.ndarray) -> np.ndarray:
    """A head-like image at places (mm) of the registration's frame: smooth, not symmetric."""

    def bump(cx: float, cy: float, cz: float, r: float) -> np.ndarray:
        d = ((x - cx) ** 2 + (y - cy) ** 2 + (z - cz) ** 2) / r**2
        return np.where(d < 1, (1 - d) * (1 - d), 0.0)

    head = 3000 * bump(0, 0, 0, 100) + 900 * bump(30, 20, 25, 45) + 700 * bump(-35, -20, 10, 40)
    return head - 600 * bump(10, 5, -30, 30)


def _places(scale: float = 1.0, shift: tuple[float, float, float] = (0, 0, 0)) -> list[np.ndarray]:
    i, j, k = np.indices((SIDE,) * 3, dtype=np.float64)
    frame = (MM * (16 - i), MM * (16 - j), MM * (k - 15))
    return [(v - s) / scale for v, s in zip(frame, shift, strict=True)]


def _write_4dfp(folder: Path, name: str, data: np.ndarray) -> None:
    (folder / f"{name}.4dfp.img").write_bytes(data.astype("<f4").tobytes(order="F"))
    header = ["INTERFILE\t:=", "number format\t:= float", "imagedata byte order\t:= littleendian"]
    for a in (1, 2, 3):
        header += [f"matrix size [{a}]\t:= {SIDE}", f"scaling factor (mm/pixel) [{a}]\t:= {MM:.6f}"]
    (folder / f"{name}.4dfp.ifh").write_text("\n".join(header) + "\n", encoding="utf-8")


@pytest.fixture(scope="module")
def atlas_dir(tmp_path_factory: pytest.TempPathFactory) -> Path:
    folder = tmp_path_factory.mktemp("atlas ~ folder")
    x, y, z = _places()
    _write_4dfp(folder, "small", _brightness(x, y, z))
    _write_4dfp(folder, MASK, np.where(x * x + y * y + z * z < 75.0**2, 15.0, 0.0))
    return folder


@pytest.fixture(scope="module")
def head() -> np.ndarray:
    """The atlas made 10 % larger and moved by (4, -6, 8) mm."""
    return np.rint(_brightness(*_places(1.1, (4, -6, 8))) / 20).clip(0, 255).astype(np.uint8)


def _run(image: object, atlas_dir: Path, *args: object, **options: object):
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        r = lx.freesurfer.talairach_avi(image, *args, atlas="small", atlas_dir=atlas_dir, **options)
    return r, [w.message.entry for w in seen if isinstance(w.message, lx.UpstreamDefectWarning)]


def test_the_head_is_found(head: np.ndarray, atlas_dir: Path, tmp_path: Path) -> None:
    before = sorted(os.listdir())
    r, defects = _run((head, CONFORMED), atlas_dir)
    assert defects == ["FS-1736"]  # an atlas on another grid than MNI305's: corrected, and said
    assert sorted(os.listdir()) == before
    assert r.xfm.shape == r.voxel_map.shape == (4, 4)
    # 10 % larger than the atlas: a tenth smaller in MNI305's space
    assert np.allclose(np.linalg.det(r.xfm[:3, :3]), 1.1**-3, rtol=0.05)
    assert r.etiv == pytest.approx(1948106 / np.linalg.det(r.xfm[:3, :3]))
    assert 0.99 < r.eta <= 1
    assert len(r.curvatures) == 12 and all(isinstance(c, int) for c in r.curvatures)
    assert r.files == {}
    assert r.implementation.kind == "clean-room"
    assert r.log.splitlines()[-1] == "talairach_avi done"
    assert "type      = 1" in r.lta
    # the files: FreeSurfer's names, the folder made; the same numbers at any thread count
    out = tmp_path / "transforms" / "talairach.auto.xfm"
    for n in (0, 2, 3):
        w, _ = _run((head, CONFORMED), atlas_dir, out, n_threads=n)
        assert np.array_equal(w.xfm, r.xfm) and np.array_equal(w.voxel_map, r.voxel_map)
        assert (w.eta, w.curvatures) == (r.eta, r.curvatures)
    assert w.files["xfm"] == str(out)
    assert {Path(p).name for p in w.files.values()} == {
        "talairach.auto.xfm",
        "talairach.auto.xfm.lta",
        "talsrcimg_to_small_t4_vox2vox.txt",
        "talairach_avi.log",
    }
    assert {Path(p).name for p in w.files.values()} == set(os.listdir(out.parent))
    assert out.read_text(encoding="utf-8").startswith("MNI Transform File\n% avi2talxfm\n")
    # another log
    w, _ = _run((head, CONFORMED), atlas_dir, out, log=tmp_path / "my.log")
    assert Path(w.files["log"]).read_text(encoding="utf-8") == w.log


def test_an_input_is_the_same_from_memory_and_from_files(
    head: np.ndarray, atlas_dir: Path, tmp_path: Path
) -> None:
    from larmorx.freesurfer._run import volume

    want = _run((head, CONFORMED), atlas_dir)[0].xfm
    mgh = Path(volume((head, CONFORMED), str(tmp_path)))
    assert mgh.name == "input.mgh" and mgh.stat().st_size == 284 + SIDE**3
    assert np.array_equal(_run(mgh, atlas_dir)[0].xfm, want)
    for data in (
        head.astype(np.int16),
        head.astype(np.uint16),
        head.astype(np.int32),
        head.astype(np.float32),
        head.astype(np.float64),
        np.stack([head, 255 - head], axis=-1),  # its first volume
    ):
        assert np.array_equal(_run((data, CONFORMED), atlas_dir)[0].xfm, want), data.dtype
    nii = tmp_path / "head.nii.gz"
    lx.save(lx.as_image((head, CONFORMED)), nii)
    assert np.allclose(_run(nii, atlas_dir)[0].xfm, want, atol=2e-6)
    with pytest.raises(FileNotFoundError, match=r"absent\.mgz does not exist"):
        _run("absent.mgz", atlas_dir)
    with pytest.raises(ValueError, match="three dimensions"):
        _run((head[:, :, 0], CONFORMED), atlas_dir)


def test_the_defects(head: np.ndarray, atlas_dir: Path, tmp_path: Path) -> None:
    want = _run((head, CONFORMED), atlas_dir)[0].xfm
    # FS-1736 reproduced: the atlas's 8 mm voxels taken as MNI305's of 1 mm
    r, defects = _run((head, CONFORMED), atlas_dir, upstream_defects="reproduce")
    assert defects == ["FS-1736"]
    assert np.linalg.det(want[:3, :3]) / np.linalg.det(r.xfm[:3, :3]) == pytest.approx(
        512, rel=1e-3
    )
    # FS-1730: the same head stored in RAS order
    ras = head[::-1, ::-1, :].transpose(0, 2, 1)
    affine = np.array(
        [[8.0, 0, 0, 132 - 248], [0, 8, 0, -131], [0, 0, 8, 130.5 - 248], [0, 0, 0, 1]]
    )
    r, defects = _run((ras, affine), atlas_dir)
    assert defects == ["FS-1730", "FS-1736"]
    assert np.allclose(r.xfm, want, atol=2e-6)
    r, defects = _run((ras, affine), atlas_dir, upstream_defects="reproduce")
    assert defects == ["FS-1730", "FS-1736"]
    assert not np.allclose(r.xfm * 8, want, atol=0.1)
    # FS-1731: an input that is not a volume; an image of zeros
    bad = tmp_path / "bad.mgz"
    bad.write_text("not an image\n", encoding="utf-8")
    with (
        pytest.warns(lx.UpstreamDefectWarning, match="FS-1731"),
        pytest.raises(RuntimeError, match="ERROR: converting to Analyze"),
    ):
        lx.freesurfer.talairach_avi(bad, atlas="small", atlas_dir=atlas_dir)
    with pytest.raises(RuntimeError, match="ERROR: mpr2mni305 failed, see"):
        _run((np.zeros_like(head), CONFORMED), atlas_dir)


def test_the_arguments(head: np.ndarray, atlas_dir: Path, tmp_path: Path) -> None:
    image = (head, CONFORMED)
    with pytest.raises(NotImplementedError, match=r"has no replica: .*4dfp"):
        _run(image, atlas_dir, implementation="replica")
    with pytest.raises(ValueError, match="implementation must be"):
        _run(image, atlas_dir, implementation="exact")
    with pytest.raises(ValueError, match="upstream_defects must be"):
        _run(image, atlas_dir, upstream_defects="keep")
    with pytest.raises(ValueError, match="n_threads"):
        _run(image, atlas_dir, n_threads=-1)
    with pytest.raises(ValueError, match="give xfm too"):
        _run(image, atlas_dir, log="a.log")
    with pytest.raises(RuntimeError, match=r"the atlas nosuch and its mask .* were not found"):
        lx.freesurfer.talairach_avi(image, atlas="nosuch", atlas_dir=atlas_dir)
    # a mask on another grid than the atlas's
    other = tmp_path / "other"
    other.mkdir()
    for p in atlas_dir.iterdir():
        (other / p.name).write_bytes(p.read_bytes())
    ifh = other / f"{MASK}.4dfp.ifh"
    ifh.write_text(
        ifh.read_text(encoding="utf-8").replace("8.000000", "4.000000"), encoding="utf-8"
    )
    log = tmp_path / "m.log"
    with pytest.raises(RuntimeError, match="mpr2mni305 failed"):
        _run(image, other, tmp_path / "t.xfm", log=log)
    assert f"{MASK} mismatch" in log.read_text(encoding="utf-8")


def test_the_command_line(
    head: np.ndarray, atlas_dir: Path, tmp_path: Path, monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:  # fmt: skip
    from larmorx.freesurfer._run import volume

    want, _ = _run((head, CONFORMED), atlas_dir)
    volume((head, CONFORMED), str(tmp_path))
    home = tmp_path / "home"
    home.mkdir()
    atlas_dir_link = home / "average"
    atlas_dir_link.mkdir()
    for p in atlas_dir.iterdir():
        (atlas_dir_link / p.name).write_bytes(p.read_bytes())
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("FREESURFER_HOME", str(home))
    tool = ["freesurfer", "talairach_avi"]
    argv = [*tool, "--i", "input.mgh", "--xfm", "t/a.xfm", "--atlas", "small"]
    assert cli.run(["larmorx", "--n-threads", "2", *argv]) == 0
    out, err = capsys.readouterr()
    assert out.startswith("mv -f ") and out.endswith("talairach_avi done\n")
    assert "FS-1736" in err
    numbers = Path("t/a.xfm").read_text(encoding="utf-8").split("Linear_Transform =", 1)[1]
    assert np.array_equal(np.array(numbers.replace(";", "").split(), float), want.xfm[:3].ravel())
    assert cli.run(["larmorx", "--implementation", "replica", *argv]) == 127
    assert "has no replica" in capsys.readouterr().err
    assert cli.run(["larmorx", *tool, "--xfm", "a.xfm"]) == 1
    assert capsys.readouterr().out == "ERROR: must specify an input volume\n"


# ---------------------------------------------------------------- the download


@pytest.fixture
def server(tmp_path: Path):
    """A web server of this machine: ``/good`` (1.5 MB), ``/short`` (closed before its end)."""
    body = bytes(range(256)) * 6000

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path not in ("/good", "/short"):
                self.send_error(404)
                return
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body if self.path == "/good" else body[:1000])

        def log_message(self, *args: object) -> None:
            pass

    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{s.server_address[1]}", body
    s.shutdown()
    s.server_close()


def test_a_file_is_kept_only_when_it_is_whole_and_right(
    server, tmp_path: Path, monkeypatch
) -> None:
    for name in ("http_proxy", "HTTP_PROXY", "all_proxy", "ALL_PROXY"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "cache"))
    monkeypatch.delenv("LARMORX_OFFLINE", raising=False)
    url, body = server
    sha = hashlib.sha256(body).hexdigest()
    folder = tmp_path / "cache" / "new"
    said: list[str] = []
    _fetch.fetch("a file", folder, [("a.img", f"{url}/good", len(body), sha)], say=said.append)
    assert (folder / "a.img").read_bytes() == body
    assert os.listdir(folder) == ["a.img"]
    assert len(said) == 1 and f"{url}/good" in said[0]
    for path, size, digest, why in (
        ("good", len(body), "0" * 64, "SHA-256"),
        ("good", len(body) - 1, sha, "more bytes"),
        ("good", len(body) + 1, sha, "bytes, not"),
        ("short", len(body), sha, "gave 1000 bytes, not"),
        ("absent", len(body), sha, "404"),
    ):
        with pytest.raises(_fetch.FetchError, match=why) as e:
            _fetch.fetch("a file", folder, [("b.img", f"{url}/{path}", size, digest)])
        assert "b.img" in str(e.value) and str(folder) in str(e.value)
        assert os.listdir(folder) == ["a.img"]
    # what a killed run of an earlier larmorx left goes after a day, a running one's stays
    for name, age in (("old.part", 2 * 86400), ("new.part", 0)):
        (folder / name).write_bytes(b"")
        t = (folder / name).stat().st_mtime - age
        os.utime(folder / name, (t, t))
    (folder / "a.img").unlink()
    _fetch.fetch("a file", folder, [("a.img", f"{url}/good", len(body), sha)])
    assert sorted(os.listdir(folder)) == ["a.img", "new.part"]

    # what the listener raises ends the call
    def say(line: str) -> None:
        raise KeyError(line)

    with pytest.raises(KeyError, match="fetching a file"):
        _fetch.fetch("a file", folder, [("c.img", f"{url}/good", len(body), sha)], say=say)
    # with LARMORX_OFFLINE nobody is asked
    monkeypatch.setenv("LARMORX_OFFLINE", "1")
    with pytest.raises(_fetch.FetchError, match="LARMORX_OFFLINE is set"):
        _fetch.fetch("a file", folder, [("b.img", f"{url}/good", len(body), sha)])


def test_the_atlas_is_fetched_at_the_first_use(
    head: np.ndarray, tmp_path: Path, monkeypatch, capsys
) -> None:
    """What is asked for, by the function and by the command (the download itself above)."""
    asked: list[tuple] = []

    def fetch(what: str, folder: str, files: list, *, say=None) -> None:
        asked.append((what, folder, files))
        say("fetching")
        raise _fetch.FetchError("could not fetch it\nmore")

    monkeypatch.setattr(_fetch, "fetch", fetch)
    monkeypatch.delenv("FREESURFER_HOME", raising=False)
    monkeypatch.setenv("LARMORX_DATA_DIR", str(tmp_path / "data"))
    monkeypatch.chdir(tmp_path)
    with pytest.raises(_fetch.FetchError):
        lx.freesurfer.talairach_avi((head, CONFORMED))
    what, folder, files = asked.pop()
    assert what == "FreeSurfer's Talairach atlas"
    assert Path(folder) == tmp_path / "data" / "freesurfer-8.2.0" / "average"
    assert [f[0] for f in files] == ["711-2C_as_mni_average_305.4dfp.img", f"{MASK}.4dfp.img"]
    assert all(
        f[1].startswith("https://surfer.nmr.mgh.harvard.edu/") and f[3] in f[1] for f in files
    )
    assert all(f[2] == 256**3 * 4 for f in files)
    with pytest.raises(RuntimeError, match="were not found"):
        lx.freesurfer.talairach_avi((head, CONFORMED), download=False)
    assert asked == []
    # the command: said on standard error, then the program's own message
    (tmp_path / "in.mgz").write_bytes(b"")
    argv = ["larmorx", "freesurfer", "talairach_avi", "--i", "in.mgz", "--xfm", "t.xfm"]
    assert _core.cli_data_needed(argv) == (what, folder, files)
    assert cli.run(argv) == 1
    assert len(asked) == 1
    err = capsys.readouterr().err
    assert err.startswith("larmorx: fetching\nlarmorx: could not fetch it\n")
    for other in (argv[:3], [*argv[:3], "--version"], ["larmorx", "fsl", "bet"], ["larmorx"]):
        assert _core.cli_data_needed(other) is None
