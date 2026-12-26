# SPDX-License-Identifier: Apache-2.0
"""``lx.dcm2niix`` and ``lx.dicom``: the options by their meaning, files and memory, results and refusals. What
the images hold is compared with dcm2niix itself elsewhere (``docs/validation/dcm2niix.md``)."""

from __future__ import annotations

import importlib.util
import json
import pickle
import sys
import warnings
from pathlib import Path

import numpy as np
import pytest

import larmorx as lx
from larmorx import _core
from larmorx.dicom import DicomError, DicomWarning

pytestmark = pytest.mark.filterwarnings("ignore:DCM-100")


def _registry():
    path = Path(__file__).parents[1] / "golden/registry.py"
    spec = importlib.util.spec_from_file_location("larmorx_dicom_registry", path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def scan(tmp_path_factory) -> Path:
    """12 files of series 3 (3 volumes of 4 slices), and in ``more`` 12 of series 5 (diffusion) and one of
    series 9 (colour)."""
    return _registry().dicom_folder(tmp_path_factory.mktemp("dicom"))


def test_in_memory(scan):
    done = lx.dcm2niix(scan, name="%s_%p")
    assert (done.status, len(done), len(done.files)) == (0, 3, 25)
    assert "Convert 12 DICOM as 3_Kopf_Ubersicht" in done.messages
    by_number = {s.number: s for s in done}
    assert set(by_number) == {3, 5, 9}
    bold = by_number[3]
    assert (bold.name, bold.path, bold.uid) == ("3_Kopf_Ubersicht", None, "1.2.3.3")
    assert bold.image.shape == (8, 6, 4, 3)
    assert bold.image.data.dtype == np.int16
    assert bold.image.voxel_sizes == (2.5, 2.0, 3.0)
    assert bold.image.tr == 2.0
    assert bold.sidecar["RepetitionTime"] == 2
    assert bold.sidecar["SliceTiming"] == [0, 1, 0.5, 1.5]
    assert bold.sidecar["ProtocolName"] == "Kopf Übersicht"
    assert len(bold.files) == 12
    assert bold.gradients is None
    assert bold.load() is bold.image
    weighted = by_number[5].gradients
    assert weighted.bvals.tolist() == [0, 1000, 1000, 1000]
    assert weighted.bvecs.shape == (4, 3)
    np.testing.assert_allclose(np.linalg.norm(weighted.bvecs, axis=1), [0, 1, 1, 1], atol=1e-6)
    colour = by_number[9].image
    assert (colour.shape, colour.data.dtype, colour.header) == ((8, 6, 1, 3), np.uint8, None)
    assert repr(done).startswith("Conversion(['")
    assert repr(bold) == "DicomSeries('3_Kopf_Ubersicht', (8, 6, 4, 3), 12 files)"
    assert lx.dcm2niix is lx.dicom.dcm2niix


def test_files_hold_the_same(scan, tmp_path):
    memory = lx.dcm2niix(scan, name="%p/%s", crop=True)
    files = lx.dcm2niix(str(scan), tmp_path, name="%p/%s", compress=1, crop=True, n_threads=3)
    for a, b in zip(memory, files, strict=True):
        assert (a.name, a.sidecar_text, a.files) == (b.name, b.sidecar_text, b.files)
        assert b.image is None
        assert b.path == tmp_path / f"{a.name}.nii.gz"
        assert json.loads((tmp_path / f"{a.name}.json").read_text("utf-8")) == b.sidecar
        if a.number == 9:
            continue
        read = b.load()
        np.testing.assert_array_equal(read.data, a.image.data)
        np.testing.assert_array_equal(read.affine, a.image.affine)
        assert read.header.to_dict() == a.image.header.to_dict()
    bvec = np.loadtxt(tmp_path / "diff/5.bvec")
    np.testing.assert_allclose(bvec.T, {s.number: s for s in memory}[5].gradients.bvecs, atol=1e-6)


def test_as_the_command(scan, tmp_path):
    """The function's files are the command's."""
    calls = [
        ({"name": "%s", "sidecar": False}, ["-b", "n", "-f", "%s"]),
        ({"name": "%d_%s", "split_volumes": True}, ["-z", "3", "-f", "%d_%s"]),
        ({"format": "mgh", "compress": True, "series": None}, ["-e", "o", "-z", "y"]),
        ({"format": "jnifti", "comment": ""}, ["-e", "j", "-c", ""]),
        ({"format": "bjnifti", "comment": "a word"}, ["-e", "b", "-c", "a word"]),
        ({"anonymous": False, "person_text": True}, ["-ba", "n", "-t", "y"]),
        ({"turn_rows": False, "turn_3d": False}, ["-y", "n", "-x", "i"]),
        ({"range16": "stretched", "big_endian": True}, ["-l", "y", "--big-endian", "y"]),
        ({"folder_is_series": True, "depth": 1, "name": "%s"}, ["-a", "y", "-d", "1", "-f", "%s"]),
        ({"stack": "series-number", "stack_varying": False}, ["-m", "2", "-m", "o"]),
        ({"name": "%h", "subject": "01", "session": "a"}, ["-f", "%h", "-bi", "01", "-bv", "a"]),
        ({"ignore_derived": True, "name_endings": False}, ["-i", "y", "--terse"]),
        ({"ge_gradient_cycling": 2, "verbose": 1}, ["--diffCyclingModeGE", "2", "-v", "1"]),
    ]
    for k, (options, args) in enumerate(calls):
        ours, theirs = tmp_path / f"f{k}", tmp_path / f"c{k}"
        ours.mkdir()
        theirs.mkdir()
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            done = lx.dcm2niix(scan, ours, **options)
        call = ["larmorx", "dcm2niix", "-g", "i", *args, "-o", str(theirs), str(scan)]
        status, _, _ = _core.cli_main(call)
        assert status == done.status, options

        def held(at: Path) -> dict[str, bytes]:
            files = (p for p in at.rglob("*") if p.is_file())
            own = str(at).encode()  # (which -t writes)
            return {p.relative_to(at).as_posix(): p.read_bytes().replace(own, b"") for p in files}

        assert held(ours) == held(theirs), options
        assert held(ours), options


def test_split_volumes(scan):
    done = {s.number: s for s in lx.dcm2niix(scan, name="%s", split_volumes=True)}
    bold = done[3]
    assert bold.image is None
    assert len(bold.others) == 3
    whole = {s.number: s for s in lx.dcm2niix(scan, name="%s")}[3].image.data
    for v, image in enumerate(bold.others.values()):
        np.testing.assert_array_equal(image.data.reshape(8, 6, 4), whole[..., v])
    with pytest.raises(ValueError, match="no image was made"):
        bold.load()


def test_some_of_it(scan, tmp_path):
    done = lx.dcm2niix(scan, name="%s")
    keys = {s.number: s.key for s in done}
    assert [s.number for s in lx.dcm2niix(scan, series=keys[5])] == [5]
    assert {s.number for s in lx.dcm2niix(scan, series=[keys[3], keys[9]])} == {3, 9}
    files = [p for s in done if s.number == 5 for p in s.files]
    from_files = lx.dcm2niix(files, name="%s")
    assert [s.number for s in from_files] == [5]
    assert from_files[0].files == tuple(files)
    one = lx.dcm2niix(files[0], name="%s", single_file=True)
    assert [len(s.files) for s in one] == [1]
    only = lx.dcm2niix(scan, name="%s", sidecar="only")
    assert {s.name for s in only} == {"3", "5", "9"}
    assert all(s.image is None and s.sidecar["Modality"] == "MR" for s in only)
    assert all(s.sidecar is None for s in lx.dcm2niix(scan, name="%s", sidecar=False))


def test_names_that_are_taken(scan, tmp_path):
    for existing, want in [("letter", "3a"), ("overwrite", "3")]:
        for expected in ("3", want):
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                done = lx.dcm2niix(scan, tmp_path, name="%s", existing=existing)
            names = {s.number: s.name for s in done}
            if expected == want:
                assert names[3] == want
    memory = lx.dcm2niix(scan, name="same")
    assert sorted(s.name for s in memory) == ["same", "samea", "sameb"]


def test_threads_change_nothing(scan):
    one = lx.dcm2niix(scan, n_threads=1)
    for n_threads in (2, 4):
        more = lx.dcm2niix(scan, n_threads=n_threads)
        assert more.messages == one.messages
        for a, b in zip(one, more, strict=True):
            assert (a.name, a.files, a.sidecar_text) == (b.name, b.files, b.sidecar_text)
            np.testing.assert_array_equal(a.image.data, b.image.data)


def test_defects(scan):
    with pytest.warns(lx.UpstreamDefectWarning, match="DCM-100"):
        fixed = lx.dcm2niix(scan, name="%p_%s")
    with pytest.warns(lx.UpstreamDefectWarning, match="reproduced"):
        reproduced = lx.dcm2niix(scan, name="%p_%s", upstream_defects="reproduce")
    assert {s.number: s.name for s in fixed}[3] == "Kopf_Ubersicht_3"
    assert {s.number: s.name for s in reproduced}[3] == "Kopf_A_bersicht_3"
    with pytest.raises(ValueError, match="upstream_defects"):
        lx.dcm2niix(scan, upstream_defects="maybe")


def test_the_users_own_defaults_are_not_read(scan, tmp_path, monkeypatch):
    (tmp_path / ".dcm2nii.ini").write_text("filename=mine\nisBIDS=0\n", encoding="utf-8")
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("USERPROFILE", str(tmp_path))
    done = lx.dcm2niix(scan)
    assert not any("mine" in s.name for s in done)
    assert all(s.sidecar for s in done)


def test_refusals(scan, tmp_path):
    with pytest.raises(DicomError, match="no DICOM files were found") as e:
        lx.dcm2niix(tmp_path)
    assert e.value.status == 2
    assert "Unable to find any DICOM images" in e.value.messages
    back = pickle.loads(pickle.dumps(e.value))
    assert (back.status, back.messages, str(back)) == (2, e.value.messages, str(e.value))
    with pytest.raises(FileNotFoundError, match="no such file or folder"):
        lx.dcm2niix(tmp_path / "missing")
    with pytest.raises(FileNotFoundError, match="no such folder for the images"):
        lx.dcm2niix(scan, tmp_path / "missing")
    with pytest.raises(FileNotFoundError, match="no such file"):
        lx.dcm2niix([tmp_path / "missing.dcm"])
    with pytest.raises(ValueError, match="no files were given"):
        lx.dcm2niix([])
    for options, said in [
        ({"compress": True}, "compress is for files"),
        ({"existing": "skip"}, "existing is for files"),
        ({"format": "mgh"}, "format is for files"),
        ({"sidecar": "none"}, "sidecar is"),
        ({"depth": 10}, "depth is"),
        ({"stack": "maybe"}, "stack cannot be"),
        ({"range16": "all"}, "range16 cannot be"),
        ({"ge_gradient_cycling": 4}, "ge_gradient_cycling is"),
    ]:
        with pytest.raises(ValueError, match=said):
            lx.dcm2niix(scan, **options)
    for options, said in [({"compress": 10}, "compress is"), ({"format": "png"}, "format cannot")]:
        with pytest.raises(ValueError, match=said):
            lx.dcm2niix(scan, tmp_path, **options)


def test_a_part_that_fails(scan, tmp_path):
    """A colour image in an MGH file: the other series are made, and a warning says so."""
    with pytest.warns(DicomWarning, match="could not be converted"):
        done = lx.dcm2niix(scan, tmp_path, name="%s", format="mgh")
    assert done.status == 8
    assert {s.number for s in done if s.path} == {3, 5}


def test_find_and_rename(scan, tmp_path):
    found = lx.dicom.find_files(scan)
    assert len(found) == 25
    assert found == tuple(sorted(found, key=lambda p: p.parts))
    assert len(lx.dicom.find_files(scan, depth=0)) == 12
    assert lx.dicom.find_files(tmp_path) == ()
    said = lx.dicom.rename_files(scan, tmp_path, name="%s/%4r.dcm")
    assert "Converted 25 DICOMs" in said
    names = [p.relative_to(tmp_path).as_posix() for p in tmp_path.rglob("*") if p.is_file()]
    assert len(names) == 25
    assert "5/0012.dcm" in names
    assert len(lx.dicom.find_files(tmp_path)) == 25
    with pytest.raises(TypeError, match="takes a folder"):
        lx.dicom.rename_files([scan], tmp_path)


def par_rec(folder: Path, name: str = "scan") -> np.ndarray:
    """A small Philips scan: two volumes of three slices of 4 x 5 pixels, 3 mm apart. The voxels."""
    top = {
        "Protocol name": "EPI", "Acquisition nr": 4, "Max. number of echoes": 1, "Max. number of slices/locations": 3,
        "Max. number of dynamics": 2, "Repetition time [ms]": 2000.0, "Angulation midslice(ap,fh,rl)[degr]": "0 0 0",
        "Off Centre midslice(ap,fh,rl) [mm]": "0 0 0",
    }  # fmt: skip
    text = "# CLINICAL TRYOUT   Research image export tool   V4.2\n"
    text += (
        "".join(f".    {k:<35}:   {v}\n" for k, v in top.items()) + "# === IMAGE INFORMATION ===\n"
    )
    for n in range(6):
        k, t = n % 3, n // 3
        text += (
            f"{k + 1} 1 {t + 1} 1 0 1 {n} 16 100 4 5 0.0 1.0 1.0 1 2 0 0 0 0.0 {3.0 * (k - 1)} 0.0 "
            f"3.0 0.0 0 1 0 2 2.0 2.0 30.0 {2.0 * t} 0.0 0.0 1 90.0 0 0 0 1 0.0 1 1 8 0 0 0 0 1\n"
        )
    voxels = np.arange(6 * 5 * 4, dtype="<i2").reshape(6, 5, 4)
    folder.mkdir()
    (folder / f"{name}.PAR").write_text(text, encoding="utf-8")
    (folder / f"{name}.REC").write_bytes(voxels.tobytes())
    return voxels


def test_philips_par_rec(tmp_path):
    voxels = par_rec(tmp_path / "par")
    for given in (tmp_path / "par", tmp_path / "par/scan.PAR", tmp_path / "par/scan.REC"):
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            (one,) = lx.dcm2niix(given)
        assert one.image.shape == (4, 5, 3, 2)
        assert one.sidecar["RepetitionTime"] == 2.0
        # Each volume's slices, the last row first.
        found = np.asarray(one.image.data).transpose(3, 2, 1, 0)[:, :, ::-1]
        assert np.array_equal(found.reshape(6, 5, 4), voxels)
        # The middle of the image lies in the middle of the scanner.
        assert np.allclose(one.image.affine @ [1.5, 2, 1, 1], [0, 0, 0, 1], atol=1e-4)
