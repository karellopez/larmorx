# SPDX-License-Identifier: Apache-2.0
"""Parity of the image formats ANTs' programs read and write (ITK 5.4.5's registered readers and
writers, :mod:`larmorx_io::itk_image`): MetaImage, NRRD, VTK, GIPL, Stimulate, MRC, MGH, HDF5, BMP,
PNG, JPEG, TIFF, LSM, BioRad and NIfTI's text header, DICOM, MINC, JPEG 2000, GE's and Bruker's.

- ``write``: each ending with ImageMath (one 32-bit float image in 2D, 3D and 4D, its header's
  fields kept by an operation in place, and 8-bit integers) and, through antsApplyTransforms, each
  pixel type; vectors and tensors where a format holds them. The files are compared byte for byte,
  their compressed parts opened first.
- ``read``: made files of every kind a format has (:mod:`~larmorx_validation.parity.ants_format_files`),
  each doubled into a NIfTI file and normalized in place into an NRRD file, which holds every entry
  of ITK's dictionary.
- ``programs``: each program reads one of these formats and writes another.
- ``dicom-written``: DICOM files (:mod:`~larmorx_validation.parity.ants_dicom_written`).
- ``dicom``, ``minc``, ``jpeg2000``, ``scanners``, ``tiff``, ``jpeg``: every made file of these formats, which have more kinds than the others.
- ``fields``: displacement fields in the formats that hold vectors, and what ANTs' build does not
  take (``.xfm``).
"""

from __future__ import annotations

import functools

from larmorx_validation.parity import ants_dicom_files as dicom_files
from larmorx_validation.parity import ants_dicom_written as dicom_written
from larmorx_validation.parity import ants_jpeg2000_files as wavelets
from larmorx_validation.parity import ants_jpeg_files as jpegs
from larmorx_validation.parity import ants_minc_files as minc_files
from larmorx_validation.parity import ants_scanner_files as scanner_files
from larmorx_validation.parity import ants_tiff_files as tiffs
from larmorx_validation.parity.ants_programs import AntsCase, make_suite

F3, F2, F4 = "{gen:tiny-4}", "{gen:slice-2d-small}", "{gen:series-4d-short}"

#: Endings and the dimensions ANTs writes them in from ImageMath's float images; where it writes
#: none (it throws), the case expects an error of both.
WRITTEN = {
    ".mha": "234",
    ".mhd": "234",
    ".nrrd": "234",
    ".nhdr": "234",
    ".vtk": "23",
    ".gipl": "23",
    ".gipl.gz": "3",
    ".mgh": "3",
    ".mgz": "3",
    ".mrc": "23",
    ".rec": "3",
    ".spr": "234",
    ".h5": "234",
    ".hdf5": "3",
    ".nia": "234",
    ".tif": "23",
    ".png": "",
    ".jpg": "",
    ".bmp": "",
    ".lsm": "",
    ".pic": "",
    ".mnc": "23",
    ".mnc2": "3",
}
#: Formats of one 2D picture (PNG, TIFF and LSM take a stack).
PICTURES = (".jpg", ".bmp")

#: Notices that change nothing in the file: the direction a format cannot hold (ITK-135).
QUIET = ("ITK-135",)


def math(category: str, cid: str, what: str, dim: str, out: str, op: str, image: str, *rest, **kw):
    """``ImageMath <dim> o<out> <op> <image> ...``."""
    name = f"{{out:o{out}}}"
    kw = {"silent_ok": QUIET} | kw
    return AntsCase(
        f"{category}/{cid}",
        category,
        what,
        "ImageMath",
        (dim, name, op, image, *rest),
        outputs=(name,),
        **kw,
    )


def written() -> list[AntsCase]:
    out = []
    images = {"2": F2, "3": F3, "4": F4}
    for ending, dims in WRITTEN.items():
        name = ending[1:].replace(".", "-")
        for dim, image in images.items():
            fails = {} if dim in dims else {"expect": "error"}
            if fails and ending in (".mgh", ".mgz"):
                continue  # ITK-131: what ANTs writes depends on memory
            if fails and dim != "3":
                continue
            out.append(
                math(
                    "write",
                    f"{name}-{dim}d",
                    f"32-bit floats in {dim}D as {ending}",
                    dim,
                    ending,
                    "m",
                    image,
                    "2",
                    **fails,
                )
            )
        if "3" in dims:
            out.append(
                math(
                    "write",
                    f"{name}-kept",
                    f"an image normalized in place as {ending}: ITK's dictionary goes with it",
                    "3",
                    ending,
                    "Normalize",
                    F3,
                )
            )
        for dim, image in (("2", F2), ("3", F3)):
            if ending in (".mgh", ".mgz", ".gipl.gz") and dim == "2":
                continue
            fails = {}
            if ending in PICTURES and dim == "3":
                fails = {"expect": "error"}
            what = f"8-bit integers in {dim}D as {ending}"
            out.append(
                math("write", f"{name}-uchar-{dim}d", what, dim, ending, "Byte", image, **fails)
            )
    return out


def first_slices() -> list[AntsCase]:
    """A series as LSM: ITK writes its first slice (ITK-146), as a PNG file of a volume."""
    return [
        math(
            "write",
            "lsm-uchar-4d",
            "an 8-bit series as .lsm: its first slice alone (ITK-146)",
            "4",
            ".lsm",
            "Byte",
            F4,
        )
    ]


def pixel_types() -> list[AntsCase]:
    """The pixel types antsApplyTransforms writes (``-u``), some of which a format refuses."""
    out = []
    refused = {
        ".mgz": ("char", "double"),
        ".gipl": ("int",),
        ".mrc": ("char", "int", "double"),
        ".tif": ("int", "double"),
    }
    for ending in (".mha", ".nrrd", ".vtk", ".gipl", ".mgz", ".mrc", ".spr", ".h5", ".nia", ".tif", ".mnc"):  # fmt: skip
        for pixel in ("char", "uchar", "short", "int", "double"):
            name = f"{{out:o{ending}}}"
            args = ("-d", "3", "-i", F3, "-r", F3, "-n", "NearestNeighbor", "-t", "identity")
            kw = {"expect": "error"} if pixel in refused.get(ending, ()) else {}
            out.append(
                AntsCase(
                    f"types/{ending[1:]}-{pixel}",
                    "types",
                    f"-u {pixel} as {ending}",
                    "antsApplyTransforms",
                    (*args, "-u", pixel, "-o", name),
                    outputs=(name,),
                    silent_ok=QUIET,
                    **kw,
                )
            )
    return out


def vectors() -> list[AntsCase]:
    out = []
    for kind, code, image, endings in (
        ("vectors", "1", "{gen:at-vectors}", (".mha", ".nrrd", ".vtk", ".h5", ".nia", ".mnc")),
        ("tensors", "2", "{gen:at-tensors}", (".mha", ".nrrd", ".vtk", ".h5", ".nia", ".mnc")),
        ("channels", "4", "{gen:at-channels}", (".mha", ".nrrd", ".h5", ".mnc")),
    ):
        for ending in endings:
            name = f"{{out:o{ending}}}"
            args = ("-d", "3", "-e", code, "-i", image, "-r", image, "-n", "NearestNeighbor")
            if kind == "tensors":
                # Copied, not resampled: a tensor's logarithm goes through the maths library.
                program, args = "MultiplyImages", ("3", image, "1", name)
            else:
                program, args = "antsApplyTransforms", (*args, "-t", "identity", "-o", name)
            out.append(
                AntsCase(
                    f"components/{ending[1:]}-{kind}",
                    "components",
                    f"{kind} as {ending}",
                    program,
                    args,
                    outputs=(name,),
                    silent_ok=QUIET,
                )
            )
    return out


def _read(names: str, dim: str, **kw) -> list[tuple[str, str, dict]]:
    return [(name, dim, kw) for name in names.split()]


CUT = "ITK-136: the voxels past the file's end"
#: The made files, the dimension to read them in, and how the case differs from the others.
READ: list[tuple[str, str, dict]] = [
    *_read("m_ascii.mha m_asciif.mha m_msb.mha m_msb2.mha m_ext.mhd m_end.mhd m_list.mhd", "3"),
    *_read("m_pat.mhd m_vec.mha m_long.mha m_ll.mha m_size.mha", "3"),
    *_read("n_ras.nrrd n_las.nrrd n_asc.nrrd n_ascf.nrrd n_hex.nrrd n_gz.nrrd n_det.nhdr", "3"),
    *_read("n_list.nhdr n_pat.nhdr n_plain.nrrd n_mins.nrrd n_vec.nrrd n_vecl.nrrd", "3"),
    *_read("n_sym.nrrd n_mask.nrrd n_rgb.nrrd", "3"),
    *_read("v_asc.vtk v_ascf.vtk v_vec.vtk v_col.vtk v_ten.vtk v_asct.vtk v_nolut.vtk", "3"),
    *_read("g_int.mgh g_tags.mgz g_noras.mgh", "3"),
    # The frames are a series by default (ITK-132) and one image of channels to ITK.
    *_read("g_frames.mgz g_vec.mgz", "3", one_mode=("ITK-02", "ITK-124")),
    *_read("c_be.mrc c_i8.mrc c_u8.mrc c_ext.mrc c_cx.mrc c_noext.bin", "3"),
    *_read("p_8.pic p_16.pic p_notes.pic p_deep.pic p_after.pic", "3"),
    *_read("h_float.h5 h_vec.hdf5 w_short.gipl w_float.gipl w_pack.gipl.gz w_a.spr", "3"),
    *_read("t_multi.tif", "3"),
    *_read("v_2.vtk p_flat.PIC h_flat.hdf n_ras.nrrd g_int.mgh", "2"),
    *_read("z_g8.png z_rgb.png z_rgba.png z_1.png z_la.png z_pal.png z_palt.png z_g16.png", "2"),
    *_read("z_gt.png z_sbit.png z_4.png z_il.png", "2"),
    *_read("b_8.bmp b_24.bmp b_32.bmp b_pal.bmp b_top.bmp b_rle.bmp", "2"),
    *_read("j_base.jpg j_prog.jpg j_big.jpg", "2"),
    *_read("t_s_raw.tif t_s_lzw.tif t_s_def.tif t_s_pb.tif t_rgb_raw.tif t_rgb_lzw.tif", "2"),
    *_read("t_rgb_def.tif t_rgb_pb.tif t_pred.tif t_predc.tif t_rgba.tif t_la.tif", "2"),
    *_read("t_pal.tif t_name.tif t_u16.tif t_f32.tif t_be.tif t_bes.tif t_bef.tif", "2"),
    *_read("t_bot.tif t_white.tif", "2"),
    *_read("m_4.mha n_4.nrrd h_series.h5", "4"),
    *_read("m_bad.mha m_noorder.mha m_short.mha n_noend.nrrd n_dup.nrrd", "3", expect="error"),
    *_read("n_bz.nrrd h_be.h5 h_other.h5", "3", expect="error"),
    *_read("z_trunc.png t_cut.tif", "2", expect="error"),
    *_read("w_cut.gipl v_short.vtk", "3", undefined_values=CUT),
]


def read() -> list[AntsCase]:
    out = []
    for name, dim, kw in READ:
        cid = f"{name.replace('.', '-')}-{dim}d"
        image = f"{{gen:fmt/{name}}}"
        what = f"{name}, doubled"
        out.append(math("read", cid, what, dim, ".nii.gz", "m", image, "2", **kw))
        if not kw.keys() - {"one_mode"}:
            what = f"{name}, normalized in place into an NRRD file with ITK's dictionary"
            kept = f"{cid}-kept"
            out.append(math("read", kept, what, dim, ".nrrd", "Normalize", image, **kw))
    return out


#: The DICOM files whose values ANTs takes from memory it never wrote, and why.
DICOM_MEMORY = {
    "bits_rest": "ITK-152: the bits after the last whole byte",
    "dark_u32": "ITK-150: GDCM inverts 32-bit values in a buffer it never filled",
    "too_few": "ITK-148: the voxels past the file's end",
}
#: The files of the quick tier: one of each kind of thing GDCM does.
DICOM_QUICK = (
    "implicit",
    "big",
    "deflated",
    "i12",
    "rgb",
    "palette",
    "rle16",
    "jpeg_16",
    "jpeg_lossy_rgb1",
    "too_few",
    "cut",
    "ct_positive",
)


def dicom() -> list[AntsCase]:
    """Every made DICOM file (:mod:`~larmorx_validation.parity.ants_dicom_files`): its values and geometry in a NIfTI
    file, its elements in an NRRD file's dictionary, the colours as channels; and the elements about a person, which
    stay as in ANTs or, asked for, go."""
    out = []
    for name in (*dicom_files.GREY, *dicom_files.COLOURS, *dicom_files.REFUSED):
        image = f"{{gen:fmt/d_{name}.dcm}}"
        kw = {"tier": "smoke" if name in DICOM_QUICK else "standard"}
        if why := DICOM_MEMORY.get(name):
            kw["undefined_values"] = why
        if name in dicom_files.REFUSED:
            kw["expect"] = "error"
        what = f"DICOM file {name}"
        out.append(math("dicom", name, f"{what}, doubled", "3", ".nii.gz", "m", image, "2", **kw))
        if name in dicom_files.REFUSED:
            continue
        if name not in DICOM_MEMORY:
            kept = f"{what}, normalized in place into an NRRD file with its elements"
            out.append(math("dicom", f"{name}-kept", kept, "3", ".nrrd", "Normalize", image, **kw))
        if name in dicom_files.COLOURS:
            args = ("-d", "3", "-e", "4", "-i", image, "-r", image, "-u", "float", "-o", "{out}")
            out.append(
                AntsCase(
                    f"dicom/{name}-channels",
                    "dicom",
                    f"{what}, its colours as channels",
                    "antsApplyTransforms",
                    args,
                    **kw,
                )
            )
    return out


#: The MINC files of the quick tier.
MINC_QUICK = (
    "i2",
    "slices",
    "rows",
    "yxz_back",
    "time",
    "notes",
    "vector",
    "label",
    "notes_new",
    "time_one",
    "longer",
)


def minc() -> list[AntsCase]:
    """Every made MINC file (:mod:`~larmorx_validation.parity.ants_minc_files`): doubled, normalized in place into an NRRD
    file and, with its order, directions, stored type and variables, into another MINC file."""
    out = []
    for name in (*minc_files.GREY.split(), *minc_files.SERIES.split(), *minc_files.COMPONENTS.split(), *minc_files.REFUSED.split()):  # fmt: skip
        image = f"{{gen:fmt/x_{name if '.' in name else name + '.mnc'}}}"
        kw = {"tier": "smoke" if name in MINC_QUICK else "standard"}
        if name in minc_files.SERIES.split():
            # A series by default (ITK-156) and one image of channels to ITK.
            kw["one_mode"] = ("ITK-02", "ITK-124")
        refused = name in minc_files.REFUSED.split()
        if refused:
            kw["expect"] = "error"
        cid = name.replace(".", "-")
        what = f"MINC file {name}"
        out.append(math("minc", cid, f"{what}, doubled", "3", ".nii.gz", "m", image, "2", **kw))
        if refused:
            continue
        for ending in (".nrrd", ".mnc"):
            kept = f"{what}, normalized in place into {ending} with its dictionary"
            out.append(
                math(
                    "minc",
                    f"{cid}-kept{ending.replace('.', '-')}",
                    kept,
                    "3",
                    ending,
                    "Normalize",
                    image,
                    **kw,
                )
            )
        if name in minc_files.COMPONENTS.split():
            name_out = "{out:o.mnc}"
            args = ("-d", "3", "-e", "4", "-i", image, "-r", image, "-u", "float", "-o", name_out)
            out.append(
                AntsCase(
                    f"minc/{cid}-channels",
                    "minc",
                    f"{what}, its components as channels",
                    "antsApplyTransforms",
                    args,
                    outputs=(name_out,),
                    **kw,
                )
            )
    return out


#: The JPEG 2000 files of the quick tier.
JPEG2000_QUICK = ("plain", "wide16", "lossy", "tiles", "signed", "rgb", "shifted", "rgb_lrcp", "style_every.j2k", "cut.j2k", "stream.jpt")  # fmt: skip


def jpeg2000() -> list[AntsCase]:
    """Every made JPEG 2000 file (:mod:`~larmorx_validation.parity.ants_jpeg2000_files`), and what ITK writes as one."""
    out = []
    for name in (*wavelets.GREY, *wavelets.COLOURS, *wavelets.MEMORY, *wavelets.REFUSED):
        image = f"{{gen:fmt/{wavelets.file_name(name)}}}"
        kw = {"tier": "smoke" if name in JPEG2000_QUICK else "standard"}
        if name in wavelets.REFUSED:
            kw["expect"] = "error"
            if name.startswith("rgb"):
                # Colours laid out as ITK does not read them, where larmorx's default refuses colours anyway.
                kw["silent_ok"] = ("ITK-147", "ITK-124")
        if name in wavelets.MEMORY:
            kw["undefined_values"] = "ITK-147, ITK-159: samples ITK never fills"
        cid = name.replace(".", "-")
        what = f"JPEG 2000 file {name}"
        out.append(math("jpeg2000", cid, f"{what}, doubled", "2", ".nii.gz", "m", image, "2", **kw))
        if name in wavelets.COLOURS:
            args = ("-d", "2", "-e", "4", "-i", image, "-r", image, "-u", "float", "-o", "{out}")
            channels = f"{what}, its colours as channels"
            out.append(
                AntsCase(
                    f"jpeg2000/{cid}-channels",
                    "jpeg2000",
                    channels,
                    "antsApplyTransforms",
                    args,
                    **kw,
                )
            )
    halves = "{gen:fmt/k_halves.j2k}"
    why = "ITK-147: colours at half the size are read out of the memory beside them"
    what = "a JPEG 2000 file with colours at half the size"
    out.append(
        math(
            "jpeg2000",
            "halves",
            what,
            "2",
            ".nii.gz",
            "m",
            halves,
            "2",
            expect="divergence",
            reason=why,
            nondeterministic="it holds the memory beside the colours",
        )
    )
    for ending in (".jp2", ".j2k"):
        name = ending[1:]
        for dim, image in (("2", F2), ("3", F3), ("4", F4)):
            what = f"8-bit integers in {dim}D as {ending}: the first slice"
            out.append(math("jpeg2000", f"write-{name}-{dim}d", what, dim, ending, "Byte", image))
        what = f"32-bit floats as {ending}: a file without a picture (ITK-159)"
        out.append(math("jpeg2000", f"write-{name}-float", what, "2", ending, "m", F2, "2"))
        what = f"a tensor image's colours as {ending}: the first slice"
        out.append(
            math(
                "jpeg2000",
                f"write-{name}-colours",
                what,
                "3",
                ending,
                "TensorColor",
                "{gen:tensors}",
            )
        )
    return out


#: The TIFF and JPEG files of the quick tier.
PICTURES_QUICK = ("g8-tiles", "g16-tiles", "f32-pred3-tiles", "rgb-tiles", "rgb-planes", "rgba2-tiles", "la1-tiles", "g1-0", "pal2-tiles", "pal8-extra-tiles", "group3-0", "group4-1", "cmyk-strips", "lab-strips", "ycc22-21x35-strips", "ycc42-21x35-tiles", "jpeg-tiles", "g8-turned3", "ink", "rgb420", "cmyk", "ycc41", "ycc31", "ycck", "wide-ycc", "cut-progressive", "two")  # fmt: skip


def pictures() -> list[AntsCase]:
    """Every made TIFF file of a rarer layout (:mod:`~larmorx_validation.parity.ants_tiff_files`) and JPEG file with
    colours (:mod:`~larmorx_validation.parity.ants_jpeg_files`), and the values of the gray ones that ITK reads as
    8-bit colours against the ones they were made from."""
    out = []
    for kind, made, prefix, ending in (("tiff", tiffs, "u_", "tif"), ("jpeg", jpegs, "q_", "jpg")):
        for name in made.names():
            image = f"{{gen:fmt/{prefix}{name}.{ending}}}"
            dim = "3" if name.startswith("pages") else "2"
            kw: dict = {"tier": "smoke" if name in PICTURES_QUICK else "standard"}
            if name in made.REFUSED:
                kw["expect"] = "error"
            if kind == "tiff":
                # The default reads some as gray or as they are, where ITK makes colours of them.
                kw["one_mode"] = ("ITK-124", "ITK-142", "ITK-172")
                if why := tiffs.MEMORY.get(name):
                    kw["undefined_values"] = why
                if name in tiffs.GRAY:
                    kw["fix_expect"] = functools.partial(_as_made, name)
            what = f"{kind.upper()} file {name}"
            out.append(math(kind, name, f"{what}, doubled", dim, ".nii.gz", "m", image, "2", **kw))
            gray = name in made.REFUSED or name.startswith(("g", "f32", "u32", "pages"))
            if not gray:
                args = (
                    "-d",
                    "2",
                    "-e",
                    "4",
                    "-i",
                    image,
                    "-r",
                    image,
                    "-u",
                    "float",
                    "-o",
                    "{out}",
                )
                channels = f"{what}, its colours as channels"
                cid = f"{kind}/{name}-channels"
                out.append(AntsCase(cid, kind, channels, "antsApplyTransforms", args, **kw))
    return out


def _as_made(name: str, args: list[str], outputs: list, tmp) -> tuple[bool, str, int]:
    """larmorx's default on a gray TIFF file, doubled, beside twice the values the file was made of."""
    import nibabel as nib
    import numpy as np

    got = np.asanyarray(nib.load(outputs[0]).dataobj)
    made = tiffs.expected(name).astype("f4") * np.float32(2)
    differ = int((got.reshape(made.shape) != made).sum()) if got.size == made.size else made.size
    return differ == 0, f"{differ} of {made.size} values differ from the file's", differ


#: The scanners' files of the quick tier.
SCANNER_QUICK = ("axial4/s1", "axial5/s1", "slices", "echoes", "broken")


def scanners() -> list[AntsCase]:
    """GE's slices and Bruker's images (:mod:`~larmorx_validation.parity.ants_scanner_files`)."""
    out = []
    ge, bruker = (
        (*scanner_files.GE, *scanner_files.GE_REFUSED),
        (*scanner_files.BRUKER, *scanner_files.BRUKER_REFUSED),
    )
    for kind, names, refused in (
        ("ge", ge, scanner_files.GE_REFUSED),
        ("br", bruker, scanner_files.BRUKER_REFUSED),
    ):
        for name, file in zip(names, scanner_files.paths(list(names), kind), strict=True):
            image = f"{{gen:fmt/{file}}}"
            cid = f"{kind}-{name.replace('/', '-')}"
            kw = {
                "tier": "smoke" if name in SCANNER_QUICK else "standard",
                "nondeterministic": "it reads the files beside the one named, which the oracle cache's key does not hold",
            }
            if name in refused:
                kw["expect"] = "error"
            what = f"{'GE' if kind == 'ge' else 'Bruker'} file {name}"
            for dim in "3" if kind == "ge" else "34":
                doubled = f"{what}, doubled in {dim}D"
                out.append(
                    math(
                        "scanners", f"{cid}-{dim}d", doubled, dim, ".nii.gz", "m", image, "2", **kw
                    )
                )
            if name not in refused:
                # (The date in version 5's slices is in the machine's time zone: not compared.)
                ending = (
                    ".mha" if kind == "br" else ".nrrd" if name.endswith(("4/s1", "4/s2")) else ""
                )
                if ending:
                    kept = f"{what}, normalized in place into {ending}"
                    # ITK's writer of MetaImage files crashes at an empty list of Bruker's (ITK-158).
                    own = kw | ({"expect": "error"} if kind == "br" else {})
                    out.append(
                        math(
                            "scanners", f"{cid}-kept", kept, "3", ending, "Normalize", image, **own
                        )
                    )
    beside = "{gen:fmt/br/slices/other.nii}"
    what = "a NIfTI file beside a visu_pars, which ITK reads as Bruker's (ITK-158)"
    out.append(
        math(
            "scanners",
            "br-other",
            what,
            "3",
            ".nii.gz",
            "m",
            beside,
            "2",
            nondeterministic="as the others",
        )
    )
    return out


def programs() -> list[AntsCase]:
    """Each program from one of the formats into another (N4BiasFieldCorrection, DenoiseImage and
    antsAI in their own suites, which know how their results depend on threads and maths)."""
    s = "{gen:fmt/w_short.gipl}"
    d = "{gen:fmt/m_msb.mha}"
    cases = {
        "ThresholdImage": ("3", d, "{out:o.nhdr}", "0", "70"),
        "MultiplyImages": ("3", d, s, "{out:o.mhd}"),
        "SmoothImage": ("2", "{gen:fmt/t_f32.tif}", "1", "{out:o.nrrd}"),
        "ResampleImage": ("3", d, "{out:o.vtk}", "7x7x7", "1", "0"),
        "ResampleImageBySpacing": ("3", d, "{out:o.mgz}", "1.5", "1.5", "1.5"),
        "antsApplyTransforms": (
            "-d",
            "3",
            "-i",
            d,
            "-r",
            s,
            "-t",
            "identity",
            "-o",
            "{out:o.gipl}",
        ),
        "Atropos": (
            *("-d", "2", "-a", "{gen:fmt/t_u16.tif}", "-x", "{gen:fmt/t_white.tif}"),
            *("-i", "KMeans[2]", "-c", "[1,0]", "-r", "0", "-o", "{out:o.spr}"),
        ),
        "antsAffineInitializer": (
            *("2", "{gen:fmt/z_g8.png}", "{gen:fmt/b_8.bmp}", "{out:o.mat}"),
            *("180", "0.1", "0", "1"),
        ),
        "antsRegistration": (
            *("-d", "2", "-m", "MeanSquares[{gen:fmt/z_g8.png},{gen:fmt/b_8.bmp},1]"),
            *("-t", "Translation[0.1]", "-c", "2", "-s", "0", "-f", "1"),
            *("-o", "[{out:x},{out:o.mha}]"),
        ),
    }
    out = []
    for program, args in cases.items():
        name = next(w for a in args for w in _outputs(a) if w != "{out:x}")
        out.append(
            AntsCase(
                f"programs/{program}",
                "programs",
                f"{program} on files of ITK's other formats",
                program,
                args,
                outputs=(name,),
                silent_ok=QUIET,
            )
        )
    return out


def _outputs(argument: str) -> list[str]:
    import re

    return re.findall(r"\{out[^}]*\}", argument)


def fields() -> list[AntsCase]:
    out = []
    image = "{gen:fmt/m_msb.mha}"
    for name in ("m_vec.mha", "n_vec.nrrd", "v_vec.vtk", "h_vec.hdf5"):
        kw = {"expect": "error"} if name == "h_vec.hdf5" else {}
        out.append(
            AntsCase(
                f"fields/{name.replace('.', '-')}",
                "fields",
                f"{name} as the displacement field of -t",
                "antsApplyTransforms",
                ("-d", "3", "-i", image, "-r", image, "-t", f"{{gen:fmt/{name}}}", "-o", "{out}"),
                **kw,
            )
        )
    for ending in (".mha", ".hdf"):
        name = f"{{out:o{ending}}}"
        chain = ("-t", "{gen:fmt/m_vec.mha}", "-o", f"[{name},1]")
        out.append(
            AntsCase(
                f"fields/written{ending.replace('.', '-')}",
                "fields",
                f"the chain's displacement field as {ending}",
                "antsApplyTransforms",
                ("-d", "3", "-i", image, "-r", image, *chain),
                outputs=(name,),
                silent_ok=QUIET,
            )
        )
    linear = "MNI Transform File\n%x\n\nTransform_Type = Linear;\nLinear_Transform =\n"
    linear += " 1 0 0 1\n 0 1 0 2\n 0 0 1 3;\n"
    common = ("-d", "3", "-i", image, "-r", image)
    out.append(
        AntsCase(
            "fields/xfm-read",
            "fields",
            "a MINC transform (.xfm): ANTs' build has no reader of it",
            "antsApplyTransforms",
            (*common, "-t", "{tmp}/a.xfm", "-o", "{out}"),
            files=(("a.xfm", linear),),
            expect="error",
        )
    )
    out.append(
        AntsCase(
            "fields/xfm-written",
            "fields",
            "a displacement field as .xfm: ANTs' build has no writer of it",
            "antsApplyTransforms",
            (*common, "-t", "{gen:fmt/m_vec.mha}", "-o", "[{out:o.xfm},1]"),
            outputs=("{out:o.xfm}",),
            expect="error",
        )
    )
    return out


def all_cases() -> list[AntsCase]:
    return [
        *written(),
        *first_slices(),
        *pixel_types(),
        *vectors(),
        *read(),
        *dicom(),
        *dicom_written.cases(),
        *minc(),
        *jpeg2000(),
        *pictures(),
        *scanners(),
        *programs(),
        *fields(),
    ]


def suite():
    return make_suite(
        "ants-image-formats",
        "ITK's image formats",
        "`larmorx ants ...` / `lx.ants` on every image format (crates larmorx-io's `itk_image` and "
        "larmorx-ants)",
        all_cases,
        notes="Files of other formats than NIfTI are compared byte for byte with the files written "
        "beside them, their compressed parts opened first (`ants_format_files.difference`); `.h5` "
        "files as the list of what they hold.",
    )
