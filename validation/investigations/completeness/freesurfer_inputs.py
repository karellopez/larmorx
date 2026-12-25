# SPDX-License-Identifier: Apache-2.0
"""The small inputs of the completeness table's calls made by hand, by name: volumes, texts, one file of each kind
FreeSurfer reads. Everything is made here from numbers; nothing is copied from FreeSurfer's data."""

from __future__ import annotations

import contextlib
import functools
import re
import shutil
import struct
import subprocess
from collections.abc import Callable
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env
from PIL import Image

AFFINE = np.array([[-2.0, 0, 0, 10], [0, 0, 2.5, -10], [0, -2.0, 0, 9], [0, 0, 0, 1]])


XFM = "MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n 1 0 0 1.5\n 0 1 0 0\n 0 0 1 -2;\n"


def nothing(ws: Path, d: Path) -> None:
    """An empty folder."""


def volumes(ws: Path, d: Path) -> None:
    """A volume of 10 x 9 x 8 voxels, two frames of it, a mask, another grid, transforms, small texts and tables."""
    rng = np.random.default_rng(1)
    two = rng.integers(0, 200, (10, 9, 8, 2)).astype(np.float32)
    nb.save(nb.MGHImage(two, AFFINE), str(d / "two.mgz"))
    nb.save(nb.MGHImage(two[..., 0], AFFINE), str(d / "in.mgz"))
    nb.save(nb.MGHImage(two[..., 1], AFFINE), str(d / "b.mgz"))
    nb.save(nb.MGHImage((two[..., 0] > 90).astype(np.uint8), AFFINE), str(d / "mask.mgz"))
    nb.save(nb.MGHImage(two[..., 0].astype(np.uint8), AFFINE), str(d / "u8.mgz"))
    nb.save(nb.MGHImage(two[:, :, :1, 0].astype(np.uint8), AFFINE), str(d / "slice.mgz"))
    nb.save(
        nb.MGHImage(rng.normal(0, 1, (10, 9, 8, 3)).astype(np.float32), AFFINE),
        str(d / "three.mgz"),
    )
    like = np.diag([1.5, 1.5, 3.0, 1.0])
    like[:3, 3] = (-9, -9, -9)
    nb.save(nb.MGHImage(np.zeros((12, 12, 6), np.uint8), like), str(d / "like.mgz"))
    (d / "x.txt").write_text("1 0 0 1\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", encoding="utf-8")
    (d / "lut.txt").write_text("0 Unknown 0 0 0 0\n1 One 9 8 7 0\n", encoding="utf-8")
    (d / "t.xfm").write_text(XFM, encoding="utf-8")
    (d / "t.csv").write_text(
        "RID,VISCODE,Label,v,w\n1,bl,a,3,4\n2,m06,b,5,6\n10,bl,c,7,8\n", encoding="utf-8"
    )
    (d / "vox2vox.txt").write_text(
        "# a comment\n1 0 0 0\n0 1 0 0\n0 0 1 0\n0 0 0 1\n", encoding="utf-8"
    )
    (d / "avi.txt").write_text(
        "eta,q 0.98765 1\nsecond partial in parameter space\n 1 2 3 4 5 6\n 7 8 9 10 11 12\n",
        encoding="utf-8",
    )


def _nrrd(path: Path, v: np.ndarray) -> None:
    head = (
        f"NRRD0004\ntype: short\ndimension: 3\nspace: right-anterior-superior\nsizes: {' '.join(map(str, v.shape))}\n"
        "space directions: (2,0,0) (0,2,0) (0,0,2)\nkinds: domain domain domain\nendian: little\nencoding: raw\n"
        "space origin: (-9,-8,-7)\n\n"
    )
    path.write_bytes(head.encode() + v.astype("<i2").tobytes("F"))


def _afni(stem: Path, v: np.ndarray) -> None:
    def ints(name: str, x: list[int]) -> str:
        return (
            f"\ntype = integer-attribute\nname = {name}\ncount = {len(x)}\n "
            + " ".join(map(str, x))
            + "\n"
        )

    def floats(name: str, x: list[float]) -> str:
        return (
            f"\ntype = float-attribute\nname = {name}\ncount = {len(x)}\n "
            + " ".join(f"{y:g}" for y in x)
            + "\n"
        )

    def text(name: str, x: str) -> str:
        return f"\ntype = string-attribute\nname = {name}\ncount = {len(x) + 1}\n'{x}~\n"

    head = text("TYPESTRING", "3DIM_HEAD_ANAT") + text("BYTEORDER_STRING", "LSB_FIRST")
    head += ints("DATASET_RANK", [3, 1, 0, 0, 0, 0, 0, 0]) + ints(
        "DATASET_DIMENSIONS", [*v.shape, 0, 0]
    )
    head += (
        ints("ORIENT_SPECIFIC", [0, 3, 4])
        + ints("BRICK_TYPES", [1])
        + ints("SCENE_DATA", [0, 2, 0, -999, -999, -999, -999, -999])
    )
    head += (
        floats("ORIGIN", [-9, -8, -7])
        + floats("DELTA", [2, 2, 2])
        + floats("BRICK_FLOAT_FACS", [0])
    )
    head += floats("BRICK_STATS", [float(v.min()), float(v.max())])
    stem.with_name(stem.name + ".HEAD").write_text(head, encoding="utf-8")
    stem.with_name(stem.name + ".BRIK").write_bytes(v.astype("<i2").tobytes("F"))


def _tiff(path: Path, v: np.ndarray) -> None:
    """One strip of 8-bit grey."""
    data = v.astype(np.uint8).tobytes()
    tags = [(256, 3, 1, v.shape[1]), (257, 3, 1, v.shape[0]), (258, 3, 1, 8), (259, 3, 1, 1), (262, 3, 1, 1),
            (273, 4, 1, 8), (277, 3, 1, 1), (278, 3, 1, v.shape[0]), (279, 4, 1, len(data)), (284, 3, 1, 1)]  # fmt: skip
    at = 8 + len(data) + len(data) % 2
    ifd = struct.pack("<H", len(tags))
    for tag, kind, n, value in tags:
        ifd += struct.pack("<HHI", tag, kind, n) + (
            struct.pack("<HH", value, 0) if kind == 3 else struct.pack("<I", value)
        )
    path.write_bytes(
        b"II*\0"
        + struct.pack("<I", at)
        + data
        + b"\0" * (len(data) % 2)
        + ifd
        + struct.pack("<I", 0)
    )


def _curv(path: Path, n: int) -> None:
    values = np.linspace(-1, 1, n).astype(">f4")
    path.write_bytes(b"\xff\xff\xff" + struct.pack(">iii", n, 2 * n - 4, 1) + values.tobytes())


#: What FreeSurfer's mri_convert writes for the reading rows: the type's name -> its file.
WRITTEN = {
    "cor": "out.cor", "minc": "out.minc", "mnc": "out.mnc", "spm": "out.spm", "img": "out.img", "mgh": "out.mgh",
    "mgz": "out.mgz", "bhdr": "out.bhdr", "nifti1": "out.nifti1", "nii": "out.nii", "gii": "out.gii",
    "analyze": "a3.img", "analyze3d": "a3d.img", "bshort": "bs_000.bshort", "bfloat": "bf_000.bfloat",
}  # fmt: skip


def formats(ws: Path, d: Path) -> None:
    """One file of each kind: those FreeSurfer writes itself, written by it from ``in.mgz``; the others made here."""
    volumes(ws, d)
    fs = ws / FS_HOME
    env = {
        "PATH": f"{fs / 'bin'}:/usr/bin:/bin",
        "LC_ALL": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "probe",
        "FS_DISABLE_LANG": "1",
    }
    env.update(freesurfer_env())
    for kind, name in WRITTEN.items():
        subprocess.run(
            [str(fs / "bin/mri_convert"), "-ot", kind, "in.mgz", name],
            cwd=d,
            env=env,
            capture_output=True,
            check=False,
        )
    v = np.random.default_rng(2).integers(0, 300, (10, 9, 8)).astype(np.int16)
    _nrrd(d / "in.nrrd", v)
    _afni(d / "in+orig", v)
    _tiff(d / "in.tif", v[..., 0] % 256)
    shutil.copyfile(d / "in.tif", d / "in.tiff")
    shutil.copyfile(d / "in.tif", d / "in.svs")
    # MATLAB's version 4: a matrix of doubles named x
    head = struct.pack("<5i", 0, 6, 5, 0, 2)
    (d / "in.mat").write_bytes(head + b"x\0" + np.arange(30, dtype="<f8").tobytes())
    _curv(d / "lh.curv", 42)
    img = v[..., 0].astype(np.uint8)
    (d / "in.pgm").write_bytes(b"P5\n%d %d\n255\n" % (img.shape[1], img.shape[0]) + img.tobytes())
    for name in ("in.jpg", "in.jpeg"):
        Image.fromarray(img).save(d / name)
    rgb = np.repeat(img[..., None], 3, axis=2)
    (d / "in.ppm").write_bytes(b"P6\n%d %d\n255\n" % (img.shape[1], img.shape[0]) + rgb.tobytes())
    nb.save(nb.Nifti1Pair(v, np.diag([2.0, 2, 2, 1])), str(d / "a4.img"))
    # Varian: a text header beside the numbers
    (d / "in.sdt").write_bytes(v.astype("<i2").tobytes("F"))
    (d / "in.spr").write_text(
        "numDim: 3\ndim: 10 9 8\norigin: 0 0 0\nfov: 20 18 16\ninterval: 2 2 2\ndataType: WORD\nsdtOrient: ax\nendian: ieee-le\n",
        encoding="utf-8",
    )


def official(ws: Path, d: Path, program: str, *words: str) -> None:
    """An official program run while inputs are made."""
    fs = ws / FS_HOME
    env = {
        "PATH": f"{fs / 'bin'}:/usr/bin:/bin",
        "LC_ALL": "C",
        "OMP_NUM_THREADS": "1",
        "USER": "probe",
        "FS_DISABLE_LANG": "1",
    }
    subprocess.run(
        [str(fs / "bin" / program), *words],
        cwd=d,
        env={**env, **freesurfer_env()},
        capture_output=True,
        check=True,
    )


def gifti_subject(ws: Path, d: Path) -> None:
    """The golden subject of ``label-cortex`` with its surfaces in GIFTI too."""
    make("golden:label_cortex", ws, d)
    for h in ("lh", "rh"):
        for s in ("white.preaparc", "white", "pial"):
            if (d / f"subj/surf/{h}.{s}").is_file():
                official(ws, d, "mris_convert", f"subj/surf/{h}.{s}", f"./subj/surf/{h}.{s}.gii")
    for q in (d / "subj/surf").glob("*.gii"):  # (FreeSurfer refuses a folder that holds both)
        q.with_suffix("").unlink(missing_ok=True)


#: The kinds of surface files, by their names' ends (``MRISfileNameType``); ``plain``: FreeSurfer's binary one.
SURFACES = {
    k: f"lh.out.{k}" for k in ("asc", "geo", "tri", "ico", "vtk", "stl", "gii", "mgh", "mgz")
} | {"plain": "lh.plain"}


def surfaces(ws: Path, d: Path) -> None:
    """The golden inputs of ``mris_convert``, and a surface of each kind FreeSurfer writes, written by it."""
    make("golden:mris_convert", ws, d)
    for name in SURFACES.values():
        with contextlib.suppress(subprocess.CalledProcessError):
            official(ws, d, "mris_convert", "subj/surf/lh.white", f"./{name}")


def plain_subject(ws: Path, d: Path) -> None:
    """The golden subject of ``pctsurfcon`` with one thickness file only."""
    make("golden:pctsurfcon", ws, d)
    (d / "subj/surf/lh.thickness.gii").unlink()


def annotations(ws: Path, d: Path) -> None:
    """The golden subject of ``mris_anatomical_stats`` with its annotation under another atlas's name."""
    make("golden:mris_anatomical_stats", ws, d)
    shutil.copyfile(d / "subj/label/lh.parts.annot", d / "subj/label/lh.aparc.a2005s.annot")


def preaparc(ws: Path, d: Path) -> None:
    """The golden subject of ``mris_place_surface`` with its white surface under the name it has before the parcellation."""
    make("golden:place_surface", ws, d)
    shutil.copyfile(d / "subj/surf/lh.white", d / "subj/surf/lh.white.preaparc")


def feat(ws: Path, d: Path) -> None:
    """The golden volumes of ``bbregister`` with a FEAT folder."""
    make("golden:bbregister", ws, d)
    (d / "run.feat/reg").mkdir(parents=True)
    shutil.copyfile(d / "a/mri/orig.mgz", d / "a/mri/brainmask.mgz")
    official(ws, d, "mri_convert", "func.mgh", "run.feat/example_func.nii")


def normalize(ws: Path, d: Path) -> None:
    """The golden volumes of ``mri_normalize``, a label of three points and a transform."""
    make("golden:normalize", ws, d)
    (d / "t.xfm").write_text(XFM, encoding="utf-8")
    official(
        ws,
        d,
        "lta_convert",
        "--inxfm",
        "t.xfm",
        "--src",
        "in.mgz",
        "--trg",
        "in.mgz",
        "--outlta",
        "t.lta",
        "--ltavox2vox",
    )
    (d / "pts.label").write_text(
        "#!ascii label  , from subject \n3\n-1  0.000  0.000  0.000 0.0\n-1  1.000  2.000  0.000 0.0\n-1  -2.000  1.000  3.000 0.0\n",
        encoding="utf-8",
    )


def head(ws: Path, d: Path) -> None:
    """ds000005 sub-01's volumes for ``seg2cc``, copied from the recording (which is only read)."""
    mri = ws / "oracles/freesurfer-8.2.0/runs/ds000005-sub-01-classic/subjects/sub-01/mri"
    for name in ("norm.mgz", "aseg.auto_noCCseg.mgz"):
        (d / "s/mri/transforms").mkdir(parents=True, exist_ok=True)
        (d / "s/scripts").mkdir(exist_ok=True)
        (d / "s/scripts/none").write_text("", encoding="utf-8")
        (d / "s/mri/transforms/none").write_text("", encoding="utf-8")
        shutil.copyfile(mri / name, d / "s/mri" / name)
    shutil.copyfile(mri / "nu.mgz", d / "s/mri/nu.mgz")
    shutil.copyfile(mri / "transforms/talairach.lta", d / "s/mri/transforms/talairach.lta")
    (d / "xopts.txt").write_text("mri_cc -force\n", encoding="utf-8")


def fslregister(ws: Path, d: Path) -> None:
    """The made subject of ``fslregister``'s own probe (BET needs a volume of some size)."""
    import importlib.util

    where = Path(__file__).resolve().parents[1] / "freesurfer-fslregister-probe/compare.py"
    spec = importlib.util.spec_from_file_location("fslregister_probe", where)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.make_small(ws, d)


def points(ws: Path, d: Path) -> None:
    """Two subjects of small volumes with their transforms to MNI305 and their control points."""
    for name in ("s", "fsaverage"):
        (d / name / "mri/transforms").mkdir(parents=True)
        (d / name / "tmp").mkdir()
        x = np.arange(16**3, dtype=np.uint8).reshape(16, 16, 16)
        affine = np.array(
            [[-1.0, 0, 0, 8], [0, 0, 1, -8], [0, -1, 0, 8 if name == "s" else 9], [0, 0, 0, 1]]
        )
        nb.save(nb.MGHImage(x, affine), d / name / "mri/orig.mgz")
        (d / name / "mri/transforms/talairach.xfm").write_text(XFM, encoding="utf-8")
        for q in (d / name / "tmp/control.dat", d / f"{name}.dat"):
            q.write_text("1 2 3\n-4 5.5 6\ninfo\nnumpoints 2\nuseRealRAS 1\n", encoding="utf-8")
    (d / "list.txt").write_text("s\nfsaverage\n", encoding="utf-8")


INPUTS: dict[str, Callable[[Path, Path], None]] = {
    "nothing": nothing,
    "volumes": volumes,
    "formats": formats,
    "gifti-subject": gifti_subject,
    "head": head,
    "points": points,
    "fslregister": fslregister,
    "normalize": normalize,
    "plain-subject": plain_subject,
    "feat": feat,
    "preaparc": preaparc,
    "annotations": annotations,
    "surfaces": surfaces,
}


#: The case generator of the replica's reader tests (``crates-freesurfer/larmorx-freesurfer-io/tests/fs_io``: files of every kind
#: FreeSurfer reads, built byte by byte): its cases carry their files.
GENERATOR = Path("crates-freesurfer/target/release/examples/fs_io_probe")


@functools.cache
def _samples(tag: str) -> list[tuple[str, dict[str, bytes]]]:
    """The cases of one reader: the name read, the files (their bytes)."""
    out = []
    text = subprocess.run(
        [str(GENERATOR), "recorded"], capture_output=True, text=True, check=True
    ).stdout
    for ln in text.splitlines():
        if not ln.startswith(tag + " "):
            continue
        if m := re.fullmatch(r"npy \S+ - ([0-9a-f]+)", ln):  # a whole file, without a name
            out.append(("in.npy", {"in.npy": bytes.fromhex(m[1])}))
            continue
        name = re.search(r" x([0-9a-f]+)", ln)
        files = {}
        for hexed, size, parts in re.findall(r"\bF([0-9a-f]+):(\d+)((?:\+\d+:[0-9a-f]*)*)", ln):
            data = bytearray(int(size))
            for at, piece in re.findall(r"\+(\d+):([0-9a-f]*)", parts):
                b = bytes.fromhex(piece)
                data[int(at) : int(at) + len(b)] = b
            files[bytes.fromhex(hexed).decode("latin1")] = bytes(data)
        for hexed in re.findall(r"\bD([0-9a-f]+)", ln):  # a folder
            files.setdefault(bytes.fromhex(hexed).decode("latin1") + "/", b"")
        if name and files:
            read = re.split(r"[@#]", bytes.fromhex(name[1]).decode("latin1"))[0]
            out.append((read, files))
    return out


def sample_names(tag: str) -> list[str]:
    """The names the cases of a reader read (none without the generator: ``cargo build --release --example fs_io_probe``)."""
    return [n for n, _ in _samples(tag)] if GENERATOR.is_file() else []


def sample(tag: str, k: int, d: Path) -> None:
    """The files of a reader's ``k``-th case."""
    for name, data in _samples(tag)[k][1].items():
        if name.endswith("/"):
            (d / name).mkdir(parents=True, exist_ok=True)
            continue
        (d / name).parent.mkdir(parents=True, exist_ok=True)
        (d / name).write_bytes(data)


def make(kind: str, ws: Path, d: Path) -> None:
    """The inputs of a kind: :data:`INPUTS`, ``sample:<reader>:<case>``, or ``golden:<program>`` (what the replica's golden
    test of a program writes: its example's ``inputs``)."""
    if kind.startswith("sample:"):
        _, tag, k = kind.split(":")
        sample(tag, int(k), d)
    elif kind.startswith("golden:"):
        subprocess.run(
            [str(GENERATOR.with_name(f"fs_{kind[7:]}_golden")), "inputs", str(d)], check=True
        )
    else:
        INPUTS[kind](ws, d)
