# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_info`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_info.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Every case makes small volumes in a folder of its own and runs both programs there, larmorx in both
modes. With ``reproduce`` the exit status, standard output, standard error and the files written
must be FreeSurfer's (compressed files by their content). By default they must be the same too, but
for the byte 0 that ends FreeSurfer's error lines (FS-01), unless larmorx names a defect: those
answers have their own case. A line FreeSurfer crashes on, or answers from memory that is not the
volume's, is counted and not compared.

No run is stored in the oracle-output cache: the key does not hold the folder's files, and a run
takes some 15 ms.
"""

from __future__ import annotations

import contextlib
import gzip
import json
import os
import re
import shlex
import shutil
import struct
import tempfile
from collections import Counter
from collections.abc import Iterator
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer.recording import Recording
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import Answer, available, larmorx, official
from larmorx_validation.parity.freesurfer_lines import CRASHES, capped
from larmorx_validation.parity.freesurfer_morph import morph
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-mri-info"
TIMES = (Path(__file__).resolve().parents[3]
         / "investigations" / "freesurfer-cleanroom-volumes" / "results" / "info-time.json")  # fmt: skip

# ---------------------------------------------------------------- the volumes

OBLIQUE = ((-0.9, 0.1, 0.42), (0.05, -0.2, -0.97), (0.0, 0.98, -0.2))
MATRIX = np.array([[0.5, 0.1, -0.25, 3], [0, 1, 0.125, -4], [0.3, 0, 1, 5.5], [0, 0, 0, 1]])
FRAMES = [(17, "hippo", 0.5), (0, "second", 0.0), (9999, "none", -2.25)]
COLOURS = [(0, "Unknown", 0, 0, 0, 0), (4, "Left-Lateral-Ventricle", 120, 18, 134, 0),
           (17, "Left Hippocampus", 220, 216, 20, 10)]  # fmt: skip


def header_tags() -> list[bytes]:
    """One of every tag a volume's header can hold."""
    return [
        mgh.tag(31, b"/some/where/talairach.xfm\0"),
        mgh.tag(33, mgh.matrix_text(MATRIX)),
        mgh.tag(41, b"ROW\0"),
        mgh.tag(44, mgh.matrix_text(MATRIX.T)),
        mgh.tag(43, struct.pack("<f", 2.89)),
        mgh.frames_tag(FRAMES),
        mgh.colour_table(COLOURS),
        mgh.tag(3, b"mri_convert a b \0"),
        mgh.tag(3, b"mri_mask c \0"),
    ]


def morph_tags(field: int, *, extra: bool = True) -> list[bytes]:
    """The tags of a warp field: its format, and the geometries, matrix and labels of its morph."""
    image = ((5, 6, 7), (1, 1.5, 2), mgh.CORONAL, (1, 2, 3), "/im/age.mgz")
    atlas = ((4, 4, 4), (2, 2, 2), OBLIQUE, (4, 5, 6), "atlas.mgz")
    meta = mgh.tag(13, struct.pack(">iif", field, 2, 0.05))
    if not extra:
        return [meta]
    sheared = mgh.geometry(*image, shears=(0.1, 0, 0))
    sheared += mgh.geometry(*atlas, valid=0, shears=(0, 0, 0.25))
    return [
        mgh.tag(10, mgh.geometry(*image) + mgh.geometry(*atlas), length=False),
        mgh.tag(15, sheared),
        meta,
        mgh.tag(14, mgh.matrix_text(MATRIX)),
        mgh.tag(12, struct.pack(">8i", *range(8)), length=False),
    ]


def morphs() -> dict[str, bytes]:
    """GCA morphs: every type, tag and kind of name, and damaged ones."""
    image = ((7, 6, 5), (1, 1.5, 2), mgh.CORONAL, (1, 2, 3))
    atlas = ((4, 5, 6), (1.25, 1, 0.5), OBLIQUE, (4, -5.5, 6))
    whole = morph(image, atlas)
    return {
        "a.m3z": whole, "a.m3d": morph(image, atlas, packed=False), "UP.M3Z": whole, "UP.M3D": morph(image, atlas, packed=False), "mixed.M3z": whole, "mixed.m3D": morph(image, atlas, packed=False), "x.am3zb": whole,
        "ras.m3z": morph(image, atlas, kind=1), "seven.m3z": morph(image, atlas, kind=7), "notype.m3z": morph(image, atlas, kind=None), "bare.m3z": morph(None, None, size=(4, 4, 4)), "half.m3z": morph(None, atlas, 2),
        "tags.m3z": morph(image, atlas, labels=np.arange(120) % 80, affine=MATRIX), "singular.m3z": morph(image, atlas, affine=np.diag([1.0, 0, 1, 1])), "two.m3z": morph(image, atlas, 2), "empty.m3z": morph(image, atlas, size=(0, 3, 3)),
        "version.m3z": morph(image, atlas, version=1.5), "cut.m3z": whole[:300], "cut.m3d": morph(image, atlas, packed=False)[:700], "text.m3z": b"hello\n", "none.m3z": b"",
    }  # fmt: skip


def volumes() -> dict[str, bytes]:
    """The chosen cases' files."""
    rng = np.random.default_rng(5)
    data = (rng.normal(size=(4, 3, 2, 3)) * 10).astype(np.float32)
    small = rng.integers(-200, 200, (3, 4, 5))
    field = rng.normal(size=(2, 2, 2, 3))
    scan = (2300, 0.15707963, 2.98, 900, 256)
    warp = 1 | (3 << 8)
    holes = data.copy()
    holes[1, 2, 1, 0], holes[1, 0, 0, 2] = np.nan, np.inf
    spread = holes.copy()
    spread[3, 1, 0, 1] = -np.inf
    out = {
        "all.mgz": mgh.mgh(data, voxel=(1.5, 1.25, 2), axes=OBLIQUE, centre=(3.25, -7.5, 11), dof=7,
                           scan=scan, tags=header_tags()),
        "bare.mgh": mgh.mgh(abs(small), kind=mgh.UCHAR, scan=None),
        "three.mgh.gz": mgh.mgh(small, kind=mgh.SHORT, scan=scan, voxel=(1, 1, 3)),
        "UP.MGZ": mgh.mgh(small, kind=mgh.INT),
        "norot.mgz": mgh.mgh(small, kind=mgh.SHORT, good=0),
        "conf.mgz": mgh.mgh(np.zeros((256, 256, 256), np.uint8), kind=mgh.UCHAR, centre=(1, 2, 3),
                            voxel=(1, 1.00004, 1)),
        "near.mgz": mgh.mgh(np.zeros((256, 256, 256), np.uint8), kind=mgh.UCHAR, voxel=(1, 1, 1.0006)),
        "axial.mgz": mgh.mgh(small, axes=((1, 0, 0), (0, 1, 0), (0, 0, 1)), voxel=(1, 1.0009, 0.9991)),
        "cube.mgz": mgh.mgh(np.zeros((3, 3, 3)), voxel=(2, 2, 2)),
        "flat.mgz": mgh.mgh(data, voxel=(0, 1, 1)),
        "holes.mgz": mgh.mgh(holes),
        "spread.mgz": mgh.mgh(spread),
        "cut.mgz": mgh.mgh(data)[:400],
        "text.mgz": b"hello world!\n",
        "warpbare.mgz": mgh.mgh(field, version=warp),
        "likewarp.mgz": mgh.mgh(field, tags=[*morph_tags(3), mgh.tag(3, b"x y \0")]),
        "likewarp2.mgh": mgh.mgh(field, tags=morph_tags(0, extra=False)),
        "label.mgz": mgh.mgh(small, version=1 | (1 << 8)),
        "odd.mgz": mgh.mgh(small, version=1 | (77 << 8)),
        "noext": b"x",
        "note.txt": b"text\n",
    }  # fmt: skip
    out |= morphs()
    for f in range(5):
        out[f"warp{f}.mgz"] = mgh.mgh(field, version=warp, tags=morph_tags(f))
    for kind in (*mgh.STORED, 99):
        frames = 9 if kind == mgh.TENSOR else 2
        grid = np.arange(8 * frames).reshape(2, 2, 2, frames)
        out[f"kind{kind}.mgh"] = mgh.mgh(grid, kind=kind)
    return out


@contextlib.contextmanager
def folder(files: dict[str, bytes] | None = None) -> Iterator[Path]:
    """A new folder with the files, and ``dir`` and ``dir.x`` in it."""
    where = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-info-")))
    try:
        for d in ("dir", "dir.x"):
            (where / d).mkdir()
        for name, content in (volumes() if files is None else files).items():
            mgh.write(where / name, content)
        yield where
    finally:
        shutil.rmtree(where)


def nifti_files(where: Path) -> None:
    """NIfTI files in the folder: every voxel type, the two transforms and none, both byte orders,
    compressed, a pair, times in seconds, five dimensions, cut short, and FreeSurfer's own (its
    ``mri_convert`` of ``all.mgz`` and of a warp field), whose extension holds the header's tags."""
    import nibabel as nib

    rng = np.random.default_rng(11)
    affine = np.eye(4)
    affine[:3, :3] = np.array(OBLIQUE).T * (1.5, 1.25, 2)
    affine[:3, 3] = (3.25, -7.5, 11)
    data = np.round(rng.normal(size=(4, 3, 2, 3)) * 50)

    def save(name: str, kind: str, shape=None, sform=1, qform=1, big=False, **header) -> None:
        values = data if shape is None else np.resize(data, shape)
        values = abs(values) if kind.startswith("u") else values
        h = nib.Nifti1Header(endianness=">" if big else "<")
        h.set_data_dtype(kind)
        image = nib.Nifti1Image(values.astype(kind), None, h)
        image.header.set_sform(affine if sform else None, sform)
        image.header.set_qform(affine if qform else None, qform)
        for key, value in header.items():
            image.header[key] = value
        pair = name.endswith(".img")
        nib.save(nib.Nifti1Pair(image.dataobj, None, image.header) if pair else image, where / name)

    for kind in (
        "uint8",
        "int8",
        "int16",
        "uint16",
        "int32",
        "uint32",
        "int64",
        "float32",
        "float64",
        "complex64",
    ):
        save(f"{kind}.nii", kind, (3, 2, 2))
    save(
        "plain.nii",
        "float32",
        xyzt_units=2 | 8,
        pixdim=[1, 1.5, 1.25, 2, 2.3, 0, 0, 0],
        descrip=b"larmorx",
    )
    save(
        "small.nii.gz",
        "int16",
        sform=0,
        xyzt_units=2 | 16,
        pixdim=[-1, 1.5, 1.25, 2, 2300, 0, 0, 0],
    )
    save("only-s.nii", "int16", qform=0, scl_slope=0.5, scl_inter=3)
    save("none.nii", "int16", sform=0, qform=0)
    save("big.nii", "int16", big=True)
    save("micron.nii", "int16", xyzt_units=3)
    save("five.nii", "float32", (3, 2, 2, 1, 3), intent_code=1007)
    save("pair.img", "int16", xyzt_units=2 | 8)
    save("bare.img", "int16")
    whole = (where / "plain.nii").read_bytes()
    (where / "short.nii").write_bytes(whole[:200])
    (where / "novoxels.nii").write_bytes(whole[:380])
    (where / "isnii.mgz").write_bytes(whole)
    (where / "isnii").write_bytes(whole)
    for source, name in (
        ("all.mgz", "tags.nii"),
        ("all.mgz", "tags.nii.gz"),
        ("warp1.mgz", "warp.nii"),
    ):
        official("mri_convert", [source, name], where, {})


# ---------------------------------------------------------------- the comparison

#: What larmorx says of an answer FreeSurfer takes from memory that is not the volume's.
MEMORY = re.compile(r"FS-178 |outside the volume|FreeSurfer crashes|ends at once")


def files_written(where: Path) -> dict[str, bytes]:
    """The files named ``out-*``, a compressed one by its content, which are then deleted."""
    out = {}
    for path in sorted(where.glob("out-*")):
        b = path.read_bytes()
        out[path.name] = gzip.decompress(b) if b[:2] == b"\x1f\x8b" else b
        path.unlink()
    return out


def without_time(text: str) -> str:
    return re.sub(r"(TimeStamp|User|Machine|PlatformVersion): \S+", r"\1: *", text)


def runs(line: str, where: Path) -> tuple[tuple[Answer, dict[str, bytes]], ...]:
    """FreeSurfer's answer to a line and larmorx's two, each with the files it wrote; larmorx's
    notices are the fourth and fifth values."""
    words = shlex.split(line)
    env = {}
    while words and re.match(r"[A-Z_]+=", words[0]):
        name, value = words.pop(0).split("=", 1)
        env[name] = value
    out = []
    notices = []
    for who in ("freesurfer", "reproduce", "fix"):
        if who == "freesurfer":
            with capped():
                code, *texts = official("mri_info", words, where, env)
        else:
            (code, *texts), said = larmorx("mri_info", words, where, env, who)
            notices.append(said)
        out.append(((code, *map(without_time, texts)), files_written(where)))
    return *out, *notices


def first_difference(mine, theirs) -> str:
    """Where two answers part, in short."""
    if mine[0][0] != theirs[0][0]:
        return f"status {mine[0][0]} / {theirs[0][0]}, {mine[0][2]!r} / {theirs[0][2]!r}"
    for k, stream in ((1, "out"), (2, "err")):
        a, b = mine[0][k], theirs[0][k]
        if a != b:
            n = next(
                (i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y),
                min(len(a), len(b)),
            )
            return (
                f"{stream} at {n}: {a[max(n - 30, 0) : n + 60]!r} / {b[max(n - 30, 0) : n + 60]!r}"
            )
    return f"files {sorted(mine[1])} / {sorted(theirs[1])}"


#: A tag whose length no memory holds: FreeSurfer ends with exit status 254, larmorx's library goes on
#: (2026-12-22, asked of the library). Counted by this name, in both modes, until it does.
WAITS = re.compile(r"FStagsIO::skip_tag\(\): tag=.*failed to calloc")


def compare(line: str, where: Path) -> tuple[str, str]:
    """:func:`compare_once`; a difference where FreeSurfer's own runs differ, or that waits for the
    library, is counted by that name."""
    got = runs(line, where)
    problem, how = compare_once(got)
    if not problem:
        return problem, how
    words = shlex.split(line)
    if any("=" in w for w in words[:1]):
        return problem, how
    # (what differs by chance may agree twice; the first run, the one compared, is one of them)
    answers = [got[0][0]]
    for _ in range(8):
        with capped():
            code, *texts = official("mri_info", words, where, {})
        answers.append((code, *map(without_time, texts)))
        files_written(where)
        if answers[-1] != answers[0]:
            return "", "FreeSurfer's own runs differ"
    if WAITS.search(answers[0][2]):
        return "", "waits for the library (a tag of an impossible length)"
    return problem, how


def compare_once(got: tuple) -> tuple[str, str]:
    """What is wrong with larmorx's answers to a line (:func:`runs`; empty: nothing), and how it was
    compared."""
    theirs, same, default, said, named = got
    if theirs[0][0] < 0 and -theirs[0][0] not in CRASHES:
        return f"FreeSurfer was stopped by signal {-theirs[0][0]}: no answer to compare", ""
    if theirs[0][0] < 0:
        return "", "FreeSurfer crashes"
    if same != theirs and (memory := [n.split()[3] for n in said if MEMORY.search(n)]):
        return "", f"memory contents ({memory[0]})"
    if same != theirs:
        return "reproduce: " + first_difference(same, theirs), ""
    (code, out, err), files = theirs
    if default == ((code, out, err.replace("\0", "")), files):
        return "", "the same"
    defects = [n.split()[3] for n in named]
    return ("", defects[0]) if defects else ("default: " + first_difference(default, theirs), "")


# ---------------------------------------------------------------- the lines

ANSWERS = ["--dump", "--tr", "--te", "--ti", "--fa", "--flip_angle", "--fad", "--pedir", "--cres", "--xsize", "--rres", "--sres", "--voxvol", "--type", "--is-1mm-iso", "--conformed", "--conformed-to-min", "--ncols", "--width", "--nrows", "--height", "--nslices", "--depth", "--dim", "--res", "--min-res", "--dof", "--cdc", "--rdc", "--sdc", "--vox2ras", "--ras2vox", "--vox2ras-tkr", "--ras2vox-tkr", "--vox2ras-fsl", "--tkr2scanner", "--scanner2tkr", "--ctab", "--ras_good", "--cras", "--center", "--p0", "--det", "--nframes", "--mid-frame", "--format", "--orientation", "--ori", "--slicedirection", "--autoalign", "--orig_ras2vox", "--entropy", "--voxvolsum", "--stats", "--cmds", "--zero-cras"]  # fmt: skip
WARPS = [f"warp{f}.mgz" for f in range(5)]

LINES: dict[str, tuple[str, list[str]]] = {
    "report": ("the report of every kind of header", [
        "all.mgz", "bare.mgh", "three.mgh.gz", "UP.MGZ", "norot.mgz", "conf.mgz", "axial.mgz", "flat.mgz", "holes.mgz",
        "label.mgz", "odd.mgz", "warpbare.mgz", "likewarp.mgz", "likewarp2.mgh", "./all.mgz bare.mgh", "all.mgz@mgh",
        "bare.mgh#0", *WARPS, *(f"kind{k}.mgh" for k in mgh.STORED), "all.mgz --o out-a", "bare.mgh norot.mgz --o out-a",
        "warp1.mgz --o out-a", "all.mgz --zero-cras", "warp1.mgz --zero-cras --dim --format"]),
    "answers": ("each answer flag on six volumes", [
        f"all.mgz bare.mgh norot.mgz axial.mgz cube.mgz conf.mgz {a}" for a in ANSWERS]),
    "types": ("every voxel type, in the answers that read voxels", [
        *(f"kind{k}.mgh {a}" for k in mgh.STORED for a in ("--type --dump", "--type", "--stats", "--voxvolsum",
          "--entropy", "--voxel 1 1 1")), "UP.MGZ --stats", "three.mgh.gz --stats", "all.mgz#1:2 --stats",
        "all.mgz#1 --entropy", "bare.mgh#0 --stats", "near.mgz --conformed"]),
    "order": ("several answers asked at once", [
        "all.mgz --tr --te --ti --fa --fad --type", "all.mgz --tr --dim", "all.mgz --dim --ti", "all.mgz --is-1mm-iso --te",
        "all.mgz --dump --tr", "all.mgz --type --conformed", "all.mgz --pedir --res", "all.mgz --det --cras --dim",
        "all.mgz --ras_good --vox2ras", "all.mgz --ras_good --ras2vox", "all.mgz --stats --entropy --voxvolsum",
        "all.mgz --voxel 0 1 1 --stats", "all.mgz --cmds --voxel 0 1 1", "all.mgz --ctab --cmds", "all.mgz --format --dim",
        "all.mgz --format --o out-a", "all.mgz --cmds --o out-a", "all.mgz --ctab --o out-a", "all.mgz --stats --o out-a",
        "all.mgz --autoalign --o out-a", "bare.mgh --autoalign --o out-a", "bare.mgh --orig_ras2vox --o out-a",
        "all.mgz --DIM", "--dim all.mgz bare.mgh", "bare.mgh --Voxel 2 3 4 all.mgz", "all.mgz --o out-a --dim --o out-b"]),
    "tags": ("the tag report and the file of the tags", [
        "all.mgz --otags out-t.mgz", "all.mgz --otags out-t", "all.mgz --otags out-t.mgh --o out-a", "bare.mgh --otags out-t",
        "bare.mgh --otags out-t --o out-a", "likewarp.mgz --otags out-t.z", "likewarp.mgz --otags out-t --o out-a",
        "likewarp2.mgh --otags out-t", "all.mgz bare.mgh --otags out-t", "all.mgz --otags out-t --dim", "warp1.mgz --otags out-t",
        "all.mgz --dim --otags", "norot.mgz --otags out-t"]),
    "nans": ("voxels that are not finite", [
        "holes.mgz --stats", "holes.mgz holes.mgz all.mgz holes.mgz --voxvolsum", "holes.mgz --entropy",
        "holes.mgz --voxel 1 2 1", "FS_LEAVE_NANS=1 holes.mgz --voxel 1 2 1", "FS_LEAVE_NANS= holes.mgz --voxel 1 2 1",
        "holes.mgz --dim", "FS_LEAVE_NANS=1 holes.mgz --stats", "FS_LEAVE_NANS=1 holes.mgz --voxvolsum",
        "ho*.mgz --stats", "[h]o*.mgz --stats", "spread.mgz --stats"]),
    "messages": ("the usage, the help, the versions and the errors", [
        "", "--help", "all.mgz --help", "--HELP", "--version", "--Version", "--version all.mgz --dim", "--all-info",
        "--all-info --dim bare.mgh", "all.mgz --version2 --dim", "--dim", "--debug", "--debug --dim", "--o out-a", "--o no/such",
        "all.mgz --o no/such", "all.mgz --o", "all.mgz --o dir", "all.mgz --o ''", "--debug all.mgz --DIM bare.mgh --o out-a",
        "--debug all.mgz --voxel 0 0 0 --Debug bare.mgh", "--voxel 1 2", "--VOXEL", "all.mgz --voxel a 1x 1",
        "all.mgz --voxel --dim 1 0", "all.mgz --voxel 1 1 1 --voxel x ' 2' 0", "missing.mgz", "missing.mgz --stats",
        "nosuch*.mgz --stats", "al*.mgz --dim", "noext", "noext.", "dir", "dir/", "dir.x", "dir.x/", "dir.x/no", "''",
        "-h", "--foo", "note.txt", "note.txt --stats", "note.txt --format", "note.txt.gz", "cut.mgz --stats", "cut.mgz",
        "text.mgz", "all.mgz missing.mgz bare.mgh --dim", "missing.nosuch", "all.mgz@nosuch --dim", "all.mgz@nosuch",
        "all.mgz#x --stats", "all.mgz#7 --stats", "all.mgz/x.mgz", "flat.mgz --tkr2scanner", "flat.mgz --scanner2tkr",
        "flat.mgz --det", "flat.mgz --dump", "FS_SKIP_TAGS=1 all.mgz", "kind99.mgh --stats"]),
    "nifti": ("NIfTI files, compressed files and pairs, with and without FreeSurfer's extension", [
        *(f"{k}.nii {a}" for k in ("uint8", "int8", "int16", "uint16", "int32", "uint32", "int64", "float32", "float64",
          "complex64") for a in ("", "--stats", "--voxel 1 1 1")), "plain.nii small.nii.gz only-s.nii none.nii big.nii",
        "micron.nii five.nii pair.hdr", "bare.hdr", "bare.img@nifti1", "tags.nii", "tags.nii.gz", "warp.nii", "isnii", "./isnii.x", "isnii.mgz",
        "plain.nii small.nii.gz only-s.nii none.nii big.nii micron.nii five.nii pair.hdr tags.nii --dump",
        *(f"plain.nii small.nii.gz none.nii pair.hdr tags.nii.gz {a}" for a in ("--format", "--vox2ras", "--ras_good", "--tr",
          "--pedir", "--cmds", "--ctab", "--dof", "--autoalign", "--orig_ras2vox", "--entropy", "--voxvolsum", "--conformed")),
        "only-s.nii --stats", "tags.nii --otags out-t", "warp.nii --otags out-t", "plain.nii --otags out-t.mgz",
        "tags.nii.gz --stats", "plain.nii#1 --stats", "plain.nii@nii --dim", "pair.img@nifti1 --stats", "short.nii",
        "novoxels.nii", "novoxels.nii --stats", "missing.nii", "missing.nii.gz --dim", "all.mgz plain.nii --res",
        "--diag-debug plain.nii", "--diag-debug tags.nii.gz --dim", "FS_SKIP_TAGS=1 tags.nii"]),
    "morphs": ("the report of a morph, by its name", [
        *(f"{m} {a}".strip() for m in morphs() for a in ("", "--dim")), "a.m3z all.mgz a.m3d --o out-a", "a.m3z --stats", "a.m3z --format", "a.m3z --otags out-t", "-it mgz a.m3z", "-it m3z a.m3z", "-it m3z all.mgz", "a.m3z@m3z", "missing.m3z",
        "a.m3z#0", "all.mgz@m3z", "a.m3z --zero-cras", "SHOW_NEG=1 a.m3z", "FS_SKIP_TAGS=1 a.m3z", "dir.m3z", "warp1.mgz@m3z"]),
    "diagnostics": ("--diag-debug: the library's lines and the report's digits", [
        "--diag-debug all.mgz", "--diag-debug bare.mgh --det", "--diag-debug warp1.mgz", "--diag-debug all.mgz --ctab",
        "--diag-debug all.mgz --ctab --o out-a", "--diag-debug all.mgz --otags out-t", "--diag-debug likewarp.mgz --otags out-t",
        "all.mgz --diag-debug --autoalign"]),
}  # fmt: skip


def not_reproduced(where: Path) -> list[str]:
    """The defects: what is wrong with larmorx's default answer, and FreeSurfer's answer to the
    line that asks the same without the defect."""
    wrong = []

    def check(what: bool, text: str) -> None:
        if not what:
            wrong.append(text)

    for option, same in (("--ysize", "--rres"), ("--zsize", "--sres")):
        line = f"all.mgz bare.mgh {option}"
        theirs, mine, default, said, named = runs(line, where)
        check(mine == theirs, f"{line}: {first_difference(mine, theirs)}")
        right = official("mri_info", shlex.split(f"all.mgz bare.mgh {same}"), where, {})
        check(default[0] == right, f"{line}: {default} / {right}")
        check("FS-1146" in "".join(said) and "FS-1146" in "".join(named), f"{line}: {said} {named}")
    for line in (
        "all.mgz --rres --zsize",
        "all.mgz --ysize --pedir",
        "all.mgz -it foo --dim",
        "all.mgz -it nii --format",
    ):
        theirs, mine, *_ = runs(line, where)
        check(mine == theirs, f"{line}: {first_difference(mine, theirs)}")
    #: line -> (defect, the end of the default's messages)
    ends = {
        "all.mgz -it foo --dim": ("FS-1147", "ERROR: -it: unknown type foo\n"),
        "all.mgz -it": ("FS-1150", "ERROR: -it flag needs 1 argument\n"),
        "all.mgz --otags": ("FS-1150", "ERROR: --otags flag needs 1 argument\n"),
        "all.mgz --otags no/such": ("FS-1151", "ERROR: could not open no/such\n"),
        "flat.mgz --ras2vox": ("FS-1152", "ERROR: the voxel-to-RAS matrix cannot be inverted: <DIR>/flat.mgz\n"),
        "flat.mgz --ras2vox-tkr": ("FS-1152", "ERROR: the voxel-to-RAS matrix cannot be inverted: <DIR>/flat.mgz\n"),
    }  # fmt: skip
    for line, (defect, end) in ends.items():
        theirs, mine, ((code, out, err), files), _, named = runs(line, where)
        said = (out + err).replace(str(where), "<DIR>")
        check(code == 1 and said.endswith(end) and not files and defect in "".join(named),
              f"{line}: {code} {said[-90:]!r} {named}")  # fmt: skip
        if defect == "FS-1151":
            check(mine == theirs, f"{line}: {first_difference(mine, theirs)}")
        elif defect in ("FS-1150", "FS-1152"):
            check(theirs[0][0] < 0 and mine[0][0] == 1, f"{line}: {mine[0]} / {theirs[0]}")
    many = " ".join(["bare.mgh"] * 101)
    _, mine, default, said, _ = runs(f"{many} --dim", where)
    check(mine == default and mine[0][1] == "3   4   5   1  \n" * 101 and "FS-1149" in "".join(said),
          f"101 inputs: {mine[0][0]} {said}")  # fmt: skip
    return wrong


# ---------------------------------------------------------------- random volumes and lines

#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (150, 1), "standard": (3000, 2)}
#: Seeded volumes damaged after their voxels, three questions each: a question about the grid alone
#: must fail, crash or complain where FreeSurfer does.
DAMAGED = {"smoke": (40, 3), "standard": (500, 4)}


def draw_axes(rng: np.random.Generator) -> np.ndarray:
    """Direction cosines: signed permutations, oblique, with ties, degenerate."""
    kind = rng.integers(5)
    if kind <= 1:
        return np.eye(3)[rng.permutation(3)] * rng.choice([-1, 1], (3, 1))
    if kind == 2:
        return np.linalg.qr(rng.normal(size=(3, 3)))[0]
    if kind == 3:
        return rng.choice([-1, -0.5, 0, 0.5, 1], (3, 3))
    return rng.normal(size=(3, 3)) * rng.choice([0, 1, 1], (3, 1))


def draw_volume(rng: np.random.Generator) -> bytes:
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT, mgh.USHRT]))
    shape = (*rng.integers(1, 6, 3), rng.integers(1, 4))
    data = rng.normal(size=shape) * rng.choice([1, 100, 1e4])
    if kind in (mgh.UCHAR, mgh.USHRT):
        data = abs(data) % 250
    if kind == mgh.FLOAT and rng.random() < 0.3:
        data[tuple(rng.integers(0, shape))] = rng.choice([np.nan, np.inf, -np.inf])
    tags = [t for t in header_tags() if rng.random() < 0.3]
    if any(t[:4] == struct.pack(">i", 42) for t in tags):
        tags = [t for t in tags if t[:4] != struct.pack(">i", 42)]
        tags.append(mgh.frames_tag([(int(rng.choice([0, 0, 17, 53, 1005, 123456])), "f" * int(rng.integers(5)),
                                     float(rng.choice([0, 1e-9, -3.14159, 0.05, np.nan]))) for _ in range(shape[3])]))  # fmt: skip
    if rng.random() < 0.1:
        tags = morph_tags(int(rng.integers(-1, 6)), extra=False)
    content = mgh.mgh(
        data, kind=kind, axes=draw_axes(rng), good=int(rng.random() < 0.85), dof=int(rng.integers(3)),
        voxel=rng.choice([1, 1, 1, 0.8, 1.0004, 2.5, 0.3333, 0], 3, p=[0.2, 0.2, 0.2, 0.1, 0.1, 0.1, 0.09, 0.01]),
        centre=rng.normal(size=3) * 40, version=1 | int(rng.choice([0, 0, 0, 0, 1, 3, 5])) << 8,
        scan=None if not tags and rng.random() < 0.3 else rng.normal(size=5) * (2000, 1, 5, 900, 200), tags=tags,
    )  # fmt: skip
    return content


def damaged(rng: np.random.Generator) -> bytes:
    """A volume whose file is cut, or has other bytes, after its voxels: in its scan parameters or
    its tags."""
    while True:
        whole = bytearray(draw_volume(rng))
        head = np.frombuffer(bytes(whole[4:24]), ">i4")
        size = {mgh.UCHAR: 1, mgh.SHORT: 2, mgh.USHRT: 2}.get(int(head[4]), 4)
        end = 284 + int(np.prod(head[:4])) * size
        if len(whole) > end + 21:
            break
    if rng.random() < 0.5:
        return bytes(whole[: int(rng.integers(end, len(whole)))])
    for _ in range(int(rng.integers(1, 4))):
        whole[int(rng.integers(end + 20, len(whole)))] = int(rng.integers(256))
    return bytes(whole)


def draw_line(rng: np.random.Generator, names: list[str]) -> str:
    words = [str(n) for n in rng.choice(names, rng.integers(1, 4))]
    for _ in range(rng.integers(0, 4)):
        a = str(rng.choice([*ANSWERS, "--voxel", "--otags", "--diag-debug", "--debug", "--o"]))
        if a == "--voxel":
            a += " " + " ".join(str(v) for v in rng.integers(0, 2, 3))
        if a in ("--o", "--otags"):
            a += f" out-{a[2:]}" + str(rng.choice(["", ".mgz"]))
        words.insert(int(rng.integers(len(words) + 1)), a)
    return " ".join(words)


# ---------------------------------------------------------------- recon-all's calls


def recorded() -> list[Path]:
    """The recorded heads' folders of recon-all, FreeSurfer's ``fsaverage`` aside."""
    root = workspace()
    runs_ = (
        (root / "oracles" / "freesurfer-8.2.0" / "runs").glob("*/subjects/*/mri") if root else []
    )
    return sorted(p.parent for p in runs_ if p.parent.name != "fsaverage")


def logged(head: Path, volume: str) -> str:
    """recon-all's log from what ``mri_info mri/<volume>`` printed on; the subject's folder as it is
    named now (a run may have been moved since it was recorded)."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    then = Recording(head.parents[1]).step(1).env["SUBJECTS_DIR"]
    log = log.replace(f"{then}/{head.name}/", f"{head}/")
    return log[log.index("\n", log.index(f"\n{volume} ====") + 1) + 1 :]


def run_recorded(head: Path, checks: CheckList) -> None:
    calls = ["mri/rawavg.mgz", "mri/orig.mgz", "--nframes mri/orig/001.mgz", "--conformed mri/orig.mgz",
             "--conformed-to-min mri/aseg.auto_noCCseg.mgz", "--dim --res mri/T1.mgz",
             "--tkr2scanner mri/orig.mgz", "--stats mri/brain.finalsurfs.mgz"]  # fmt: skip
    for line in calls:
        if not (head / line.split()[-1]).is_file():
            continue
        absolute = line.replace("mri/", f"{head}/mri/")
        with folder({}) as where:
            problem, how = compare(absolute, where)
            checks(f"mri_info {line}", not problem and how == "the same", detail=problem or how)
            if " " not in line:
                mine = larmorx("mri_info", [absolute], where, {}, "fix")[0][1]
                said = logged(head, Path(line).name)
                checks(f"{line}: recon-all.log's lines", said.startswith(mine), detail=said[:200])


# ---------------------------------------------------------------- the suite


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "recorded":
        run_recorded(Path(what), checks)
        return
    if kind == "defects":
        with folder() as where:
            wrong = not_reproduced(where)
        checks("the defects, in both modes", not wrong, detail="; ".join(wrong[:5])[:1500])
        return
    how: Counter[str] = Counter()
    wrong = []
    if kind == "damaged":
        count, seed = what
        rng = np.random.default_rng(seed)
        lines = [f"v.mgz {q}" for _ in range(count) for q in ("--dim", "--vox2ras", "--cmds")]
        for k in range(0, len(lines), 3):
            with folder({"v.mgz": damaged(rng)}) as where:
                for line in lines[k : k + 3]:
                    problem, answer = compare(line, where)
                    how[answer] += 1
                    if problem:
                        wrong.append(
                            f"volume {k // 3}, {line!r}: {problem}".replace(str(where), "<DIR>")
                        )
    elif kind == "lines":
        lines = LINES[what][1]
        with folder() as where:
            if what == "nifti":
                nifti_files(where)
            for line in lines:
                problem, answer = compare(line, where)
                how[answer] += 1
                if problem:
                    wrong.append(f"{line!r}: {problem}".replace(str(where), "<DIR>"))
    else:
        count, seed = what
        rng = np.random.default_rng(seed)
        lines = []
        for _ in range(count // 10):
            files = {f"v{k}{rng.choice(['.mgz', '.mgh'])}": draw_volume(rng) for k in range(4)}
            if rng.random() < 0.2:
                whole = draw_volume(rng)
                files["cut.mgz"] = whole[: int(rng.integers(20, len(whole)))]
            with folder(files) as where:
                for _ in range(10):
                    lines.append(draw_line(rng, list(files)))
                    problem, answer = compare(lines[-1], where)
                    how[answer] += 1
                    if problem:
                        wrong.append(f"{lines[-1]!r}: {problem}".replace(str(where), "<DIR>"))
    checks(f"{len(lines)} lines", not wrong, metric="count", value=len(wrong), threshold=0,
           detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in LINES.items()]
    out.append(Case("defects", "defects", "FS-1146, FS-1147, FS-1149 to FS-1152", ("defects", "")))
    for t, (count, seed) in RANDOM.items():
        if in_tier(t, tier):
            what = f"{count} seeded lines on seeded volumes"
            out.append(Case(f"random-{t}", "random", what, ("random", (count, seed))))
    for t, (count, seed) in DAMAGED.items():
        if in_tier(t, tier):
            what = f"{count} seeded volumes damaged after their voxels"
            out.append(Case(f"damaged-{t}", "random", what, ("damaged", (count, seed))))
    heads = recorded()
    if tier == "smoke":
        heads = [h for h in heads if "classic" in str(h) and "1thread" not in str(h)][:3]
    for head in heads:
        run = head.parent.parent.name
        what = "recon-all's calls on a recorded head"
        out.append(Case(f"recon-all-{run}", "recorded", what, ("recorded", str(head))))
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    """What was compared, and the time (``results/info-time.json``)."""
    del results
    lines = sum(len(v) for _, v in LINES.values())
    out = [f"**Compared:** {lines} chosen lines (every option, message and voxel type), seeded lines on seeded "
           "volumes, and recon-all's own calls on the recorded heads, the last also with recon-all's log."]  # fmt: skip
    if TIMES.exists():
        times = json.loads(TIMES.read_text(encoding="utf-8"))
        rows = (f"`{call}` {t['freesurfer'][0]:.0f} and {t['larmorx'][0]:.0f} ms"
                for call, t in times["calls"].items())  # fmt: skip
        out += ["", "**Time** of one call by the clock, FreeSurfer's and larmorx's, one thread, 256³ voxels, the "
                f"program's start included (medians of {times['about']['rounds']} calls in turns, other jobs on the "
                f"machine): {'; '.join(rows)}."]  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_info: the clean room",
        tool="larmorx freesurfer mri_info (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_info, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_info.md` and runs of FreeSurfer's program. Lines that crash "
        "FreeSurfer, or that it answers from memory outside the volume, are counted and not compared.",
        highlights=highlights,
    )  # fmt: skip
