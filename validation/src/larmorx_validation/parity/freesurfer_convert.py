# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_convert`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_convert.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes, transforms, tables and names made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`): chosen lines for every option, its values that
are no numbers and its failures, and seeded volumes with options drawn in twos and threes.
"""

from __future__ import annotations

import re
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mask as masks
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_calc import odd_values
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    Lines,
    compare,
    content,
    folder,
    ids,
    recon_all_log,
    times_of_calls,
)
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-convert"
PROGRAM = "mri_convert"
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = ("FS-13", "FS-52", "FS-53", "FS-325", "FS-330", "FS-441", "FS-671", "FS-937", "FS-1032", "FS-1036", "FS-1037", "FS-1040", "FS-1055", "FS-1057", "FS-1141", "FS-1142")  # fmt: skip
#: Those by which it crashes where larmorx ends with an error in both modes.
CRASHES = ("FS-163", "FS-309", "FS-1031", "FS-1035", "FS-1038", "FS-1042", "FS-1043", "FS-1047", "FS-1049", "FS-1050", "FS-1052", "FS-1054", "FS-1744")  # fmt: skip


def mask(text: str) -> str:
    """The time stamp of ``--all-info`` hidden, and the number printed as ``valid``, which FreeSurfer
    never sets (FS-1053)."""
    text = re.sub(r"(?m)^(valid +: ).*$", r"\1*", text)
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def turned(a: float, b: float, c: float) -> tuple[tuple[float, ...], ...]:
    """Three axes turned by angles around x, y and z (exact cosines of Pythagoras' triples)."""
    m = np.array(mgh.CORONAL).T
    for axis, (cos, sin) in enumerate(((a, (1 - a * a) ** 0.5), (b, (1 - b * b) ** 0.5), (c, (1 - c * c) ** 0.5))):  # fmt: skip
        r = np.eye(3)
        i, j = [(1, 2), (0, 2), (0, 1)][axis]
        r[i, i], r[j, j], r[i, j], r[j, i] = cos, cos, -sin, sin
        m = r @ m
    return tuple(tuple(float(v) for v in column) for column in m.T)


def lta(m: np.ndarray, kind: int, src: str, dst: str) -> str:
    rows = "\n".join(" ".join(f"{v:.15e}" for v in row) + " " for row in m)
    return (f"type      = {kind}\nnxforms   = 1\nmean      = 0.0000 0.0000 0.0000\nsigma     = 1.0000\n1 4 4\n{rows}\n"
            f"src volume info\n{src}dst volume info\n{dst}")  # fmt: skip


def geometry(size: tuple[int, ...], voxel: tuple[float, ...], centre: tuple[float, ...], axes=mgh.CORONAL, valid: int = 1) -> str:  # fmt: skip
    if not valid:
        return "valid = 0  # volume info invalid\n"
    names = zip("xyzc", (*axes, centre), strict=True)
    rows = "".join(f"{n}ras   = {' '.join(f'{v:.15e}' for v in a)}\n" for n, a in names)
    return (f"valid = 1  # volume info valid\nfilename = a.mgz\nvolume = {' '.join(map(str, size))}\n"
            f"voxelsize = {' '.join(f'{v:.15e}' for v in voxel)}\n{rows}")  # fmt: skip


SHAPE = (7, 6, 5)

#: The colour table of the outlines.
OUTLINED = "0 Unknown 0 0 0 0\n2 Left-White 9 9 9 0\n3 Left-Cerebral-Cortex 1 2 3 0\n10 thalamus 1 1 1 0\n11 --Odd-- 1 1 1 0\n12 Caudate 1 5 1 0\n17 caudate 2 2 2 0\n5307 rh-unc 3 3 3 0\n6000 far 4 4 4 0\n"  # fmt: skip


def around(x0: int, y0: int, x1: int, y1: int) -> list[tuple[int, int]]:
    """The points of a rectangle's outline, one beside the other."""
    top = [(x, y0) for x in range(x0, x1)] + [(x1, y) for y in range(y0, y1)]
    return top + [(x, y1) for x in range(x1, x0, -1)] + [(x0, y) for y in range(y1, y0, -1)]


def drawn(label: str, points: list[tuple[int, int]], seed: tuple[int, int] | None = None, *, kind: str = "ascii short", rows: int | None = None, columns: str = "COL_NUM 2\n", end: str = "END POINTS\n") -> bytes:  # fmt: skip
    """An outline of a ``.otl`` file."""
    if seed is None:
        seed = (points[0][0] + 1, points[0][1] + 1)
    head = f"START GDF HEADER\nROW_NUM {len(points) if rows is None else rows}\n{columns}"
    head += (f"TYPE {kind}\n" if kind else "") + f"SEED {seed[0]} {seed[1]}\nLABEL {label}\nEND GDF HEADER\nSTART POINTS\n"  # fmt: skip
    if kind == "short":
        body = b"".join(struct.pack(">2h", *q) for q in points)
    else:
        body = "".join(f"{x} {y}\n" for x, y in points).encode()
    return head.encode() + body + end.encode()


def slice_of(outlines: list[bytes], *, first: str = "GDF FILE VERSION 3\n", main: str | None = None, count: int | None = None) -> bytes:  # fmt: skip
    if main is None:
        main = f"START MAIN HEADER\nONUM {len(outlines) if count is None else count}\nCOL_NUM 2\nTYPE ascii short\nEND MAIN HEADER\n"  # fmt: skip
    return (first + main).encode() + b"".join(outlines)


def outline_files(where: Path) -> None:
    a, b, c = around(40, 50, 200, 180), around(180, 100, 390, 300), around(100, 20, 260, 390)
    small = around(120, 120, 130, 128)
    plain = drawn("Left White", a)
    files = {
        "p1": slice_of([plain, drawn("caudate", b), drawn("right-Caudate", small)]), "p2": slice_of([drawn("Left-Cerebral-Exterior rest", c, kind="short"), drawn("nothing known", b), drawn("NOTHING known", b)]),
        "p4": slice_of([drawn("rh-unc", a), drawn("Left-White", b), drawn("thalamus", c)]), "q1": slice_of([drawn("exterior", a), drawn("thalamus", b), drawn("Left-Cerebral-exterior", c), drawn("Exterior cortex", a)]),
        "many1": slice_of([drawn(w, a) for w in ("Left-White", "caudate", "thalamus", "Odd", "Caudate", "rh-unc", "left-white", "Unknown", "Left-Cerebral-Cortex", "caudate", "thalamus", "Left-White")]),
        "far1": slice_of([drawn("far", a), drawn("caudate", b)]), "seeds1": slice_of([drawn("caudate", a, (40, 50)), drawn("thalamus", b, (5, 5)), drawn("Left-White", c, (511, 511))]),
        "out1": slice_of([drawn("caudate", [*a, (600, 20)]), drawn("thalamus", [*b, (20, 505)])]), "empty1": slice_of([drawn("", a), drawn("caudate", b)]), "none1": slice_of([]), "less1": slice_of([], count=-5),
        "words1": slice_of([plain, drawn("caudate", b)], main="START MAIN HEADER\nONUM\nTYPE short\nONUM 2 3\nCOL_NUM 2\nEND MAIN HEADER ONUM 4\n"), "notype1": slice_of([drawn("caudate", a, kind="")]),
        "over1": slice_of([drawn(f"label {k}", small) for k in range(104)]), "blank1": b"", "nogdf1": b"hello\n", "nohead1": b"GDF FILE VERSION 3\nhello\n", "noend1": b"GDF FILE VERSION 3\nSTART MAIN HEADER\nONUM 1\n",
        "nonum1": slice_of([plain], main="START MAIN HEADER\nCOL_NUM 2\nEND MAIN HEADER\n"), "short1": slice_of([plain], count=2), "nogdfh1": slice_of([b"START GDF HEADER\nROW_NUM 3\n"]), "norow1": slice_of([drawn("x", a, rows=-1)]),
        "nocol1": slice_of([drawn("x", a, columns="")], main="START MAIN HEADER\nONUM 1\nEND MAIN HEADER\n"), "col31": slice_of([drawn("x", a, columns="COL_NUM 3\n")]), "seed1": slice_of([drawn("x", a, (512, 3))]), "seed-1": slice_of([drawn("x", a, (3, -1))]),
        "type1": slice_of([drawn("x", a, kind="float")]), "notypes1": slice_of([drawn("x", a, kind="")], main="START MAIN HEADER\nONUM 1\nCOL_NUM 2\nEND MAIN HEADER\n"), "nopoints1": slice_of([drawn("caudate", a).split(b"START POINTS")[0]]),
        "cutp1": slice_of([drawn("caudate", a)[:900]]), "cuts1": slice_of([drawn("caudate", a, kind="short")[:900]]), "noendp1": slice_of([drawn("caudate", a, end="END\n")]), "more1": slice_of([drawn("caudate", a, rows=30)]), "odd1": slice_of([drawn("caudate", a), b"\njunk\n", drawn("thalamus", b)]),
    }  # fmt: skip
    for name, content_ in files.items():
        (where / f"{name}.otl").write_bytes(content_)
    (where / "123.otl").write_bytes(files["p1"])
    (where / "names.txt").write_text(OUTLINED)
    for name, shape in (("s256", (256, 256, 4)), ("s200", (200, 240, 1)), ("s512", (512, 300, 1))):
        mgh.write(where / f"{name}.mgz", mgh.mgh(np.zeros(shape), kind=mgh.UCHAR, centre=(1, 2, 3), voxel=(1, 1, 5)))  # fmt: skip


def fill(where: Path) -> None:
    import nibabel as nib

    rng = np.random.default_rng(31)
    (where / "dir").mkdir()
    (where / "sub" / "mri" / "transforms").mkdir(parents=True)
    real = np.round(rng.normal(size=SHAPE) * 40 + 60, 3)
    labels = rng.choice([0, 0, 2, 3, 17, 41, 42, 53], SHAPE)
    scan = (2300.0, 0.15707963, 2.98, 900.0, 256.0)
    table = mgh.colour_table([(0, "none", 0, 0, 0, 0), (2, "two", 9, 9, 9, 0), (41, "forty one", 5, 6, 7, 0)])  # fmt: skip
    oblique = turned(0.8, 0.96, 0.6)
    axial = ((-1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))
    sagittal = ((0.0, 0.0, -1.0), (0.0, 1.0, 0.0), (-1.0, 0.0, 0.0))
    skewed = ((-1.0, 0.0, 0.0), (0.0, 0.0, -1.0), (0.0, 0.8, 0.6))
    files = {
        "a.mgz": mgh.mgh(real, scan=scan, voxel=(1, 1.5, 2), centre=(3, -4, 5)),
        "ob.mgz": mgh.mgh(real, scan=scan, voxel=(1.1, 0.9, 1.3), axes=oblique, centre=(1.25, 2.5, -3)),
        "ax.mgz": mgh.mgh(rng.integers(0, 900, SHAPE), kind=mgh.SHORT, axes=axial),
        "sg.mgz": mgh.mgh(rng.integers(0, 900, SHAPE), kind=mgh.SHORT, axes=sagittal, voxel=(2, 1, 1)),
        "sk.mgz": mgh.mgh(real, axes=skewed), "nogood.mgz": mgh.mgh(real, good=0),
        "u.mgz": mgh.mgh(rng.integers(0, 256, SHAPE), kind=mgh.UCHAR), "i.mgz": mgh.mgh(rng.integers(-9, 9, SHAPE) * 100001, kind=mgh.INT),
        "seg.mgz": mgh.mgh(labels, kind=mgh.INT, tags=[table]), "segu.mgz": mgh.mgh(labels, kind=mgh.UCHAR),
        "four.mgz": mgh.mgh(np.round(rng.normal(size=(*SHAPE, 4)) * 30, 3), scan=scan), "two.mgz": mgh.mgh(rng.integers(0, 99, (*SHAPE, 2)), kind=mgh.SHORT),
        "odd.mgz": mgh.mgh(odd_values(rng, 210).view(np.float32).reshape(SHAPE)), "neg.mgz": mgh.mgh(real - 90), "zero.mgz": mgh.mgh(np.zeros(SHAPE)),
        "slice.mgz": mgh.mgh(rng.normal(size=(8, 9, 1)) * 9), "big.mgz": mgh.mgh(np.round(rng.normal(size=(12, 11, 10)) * 40 + 60, 2), voxel=(0.7, 0.8, 0.9)),
        "coarse.mgz": mgh.mgh(np.round(rng.normal(size=(5, 5, 4)) * 9 + 20, 2), voxel=(2.5, 2, 3), centre=(1, 1, 1)), "cut.mgh": mgh.mgh(real)[:500], "text.mgz": b"hello\n",
        "row.mgz": mgh.mgh(np.round(rng.normal(size=(5, 1, 1, 3)) * 9000, 4)),
        "mask.mgz": mgh.mgh((rng.random(SHAPE) < 0.6).astype(int), kind=mgh.UCHAR),
        "sub/mri/orig.mgz": mgh.mgh(rng.integers(0, 256, SHAPE), kind=mgh.UCHAR, centre=(2, 3, 4)),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    (where / "a.mgh").write_bytes(files["a.mgz"])
    affine = np.array([[-1.5, 0, 0, 10], [0, 0, 1, -9], [0, -1, 0, 8], [0, 0, 0, 1.0]])
    for name in ("n.nii", "n.nii.gz"):
        nib.Nifti1Image(rng.integers(0, 900, SHAPE).astype(np.int16), affine).to_filename(where / name)  # fmt: skip
    moved = np.array([[1.02, 0.05, -0.01, 1.5], [-0.04, 0.97, 0.03, -2.25], [0.02, -0.02, 1.01, 0.75], [0, 0, 0, 1]])  # fmt: skip
    good = geometry(SHAPE, (1, 1.5, 2), (3, -4, 5))
    to = geometry((6, 7, 8), (1.5, 1, 1), (0, 0, 0))
    none = geometry(SHAPE, (1, 1, 1), (0, 0, 0), valid=0)
    singular = moved.copy()
    singular[2] = 0
    texts = {
        "t.lta": lta(moved, 1, good, to), "v.lta": lta(moved, 0, good, to), "nosrc.lta": lta(moved, 1, none, to), "nodst.lta": lta(moved, 1, good, none), "none.lta": lta(moved, 1, none, none),
        "sing.lta": lta(singular, 1, good, to), "bad.lta": "hello\n", "same.lta": lta(np.eye(4), 1, good, good), "r.dat": "sub\n1.0\n1.5\n0.15\n" + "\n".join(" ".join(f"{v:.6f}" for v in r) for r in moved) + "\nround\n",
        "t.xfm": "MNI Transform File\n% made\n\nTransform_Type = Linear;\nLinear_Transform =\n" + "\n".join(" ".join(f"{v:.6f}" for v in r) for r in moved[:3]) + ";\n",
        "t.fslmat": "\n".join("  ".join(f"{v:.8f}" for v in r) for r in moved) + "\n", "t.txt": "1 0 0 0\n",
        "align.txt": "0.9 0.1 0 1\n-0.1 0.9 0 2\n0 0 1 3\n0 0 0 1\n", "lh.txt": "2\n3\n17\n", "rh.txt": "41\n42\n53\n", "rh2.txt": "41\n42\n", "lut.txt": "0 A 0 0 0 0\n1 B 9 8 7 0\n3 C 1 2 3 0\n", "badlut.txt": "hello\n",
        "s.txt": "Measure:volume a b c\nsub1 1 2 3.5\nsub2 4 5e2 -6\n", "sblank.txt": "Measure:volume a b c\nsub1 1 2 3.5\n\nsub2 4 5e2 -6\n\n", "sbad.txt": "M a b\ns1 1 x\n", "sshort.txt": "M a b\ns1 1 2\ns2 3\n", "sempty.txt": "", "sone.txt": "M\n", "snone": "M a\ns 1\n",
        "like.txt": "Measure:thick c1 c2 c3 c4 c5\ns1 0 0 0 0 0\ns2 0\ns3 0 0 0\n", "like4.txt": "M a b c d\ns1\ns2\ns3\n", "like2.txt": "M a b c d e\ns1\ns2\n", "like5.txt": "M a b c d e\ns1 1\n  s2 2\n\ns3\ns4\n",
        "s.csv": 'M,a,"b,1",c\ns1,1,2.5,3\ns2,"4",5x,-6,7\n', "sbad.csv": "M,a,b\ns1,1,x\n", "sfew.csv": "M,a,b\ns1,1\n", "snum.csv": "M,a,b\ns1,1e40,2\n", "ssmall.csv": "M,a\ns1,1e-40\n", "sempty.csv": "", "s.tsv": "a\tb\n1\t2\n3\t4\n", "s.tac": "start[s]\tend[kBq/cc]\tx\ty\n0\t1\t2\t3\n1\t2\t4\t5\n", "s1.tac": "a\n1\n", "s2.TAC": "a\tb\n1\t2\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    outline_files(where)
    # (the transforms and morphs of mri_mask's suite, with a volume on each of their grids; not in the lines:
    # an array without numbers, whose count of transforms is memory contents in FreeSurfer, and a morph cut
    # short written again, whose missing nodes are)
    for name, text in masks.transforms().items():
        if "/" not in name and name != "m.m3z":
            (where / f"g-{name}").write_text(text, newline="")
    for name, b in masks.morphs().items():
        (where / name).write_bytes(b)
    for name, (shape, voxel, axes, centre) in (("here", masks.HERE), ("there", masks.THERE)):
        v = rng.normal(size=(*shape, 2)) * 40 + 90
        for end, data, kind in (("", v[..., 0], mgh.FLOAT), ("u", v[..., 0].clip(0, 255), mgh.UCHAR), ("2", v, mgh.FLOAT)):  # fmt: skip
            mgh.write(where / f"{name}{end}.mgz", mgh.mgh(data, kind=kind, voxel=voxel, axes=axes, centre=centre))  # fmt: skip


NUMBERS = ("2", "-1.5", "x", "-", "+3", "''", ".5", "nan", "-inf", "1e400", "0", "-0", "9e9", "2147483648", "2x", "' 2'", "'2 '")  # fmt: skip
#: The options by the kind of their arguments.
INTEGERS = {"-oval": 1, "-r": 3, "-r4": 4, "--shift": 3, "--crop": 3, "--cropsize": 3, "--slice-crop": 2, "--upsample": 1, "-oni": 1, "-onj": 1, "-onk": 1, "-ini": 1, "-ink": 1, "-ns": 1, "-nth": 1, "--nskip": 1, "--ndrop": 1, "--fsubsample": 3, "--erode-seg": 1, "--dil-seg": 1, "--cutends": 1, "--reduce": 1, "-sp": 1, "--nslices-override": 1, "--ncols-override": 1, "--nrows-override": 1, "--threads": 1, "-f": 1}  # fmt: skip
FLOATS = {"-ut": 1, "--invert_contrast": 1, "-cs": 1, "-iis": 1, "-ojs": 1, "-iid": 3, "-okd": 3, "-ic": 3, "-dic": 3, "-oc": 3, "-vs": 3, "-ds": 3, "-dsold": 3, "--fwhm": 1, "-tr": 1, "-TI": 1, "-te": 1, "-flip_angle": 1, "--slice-bias": 1}  # fmt: skip
NAMES = ("-i", "-o", "-at", "-ait", "-T", "--like", "-rl", "-il", "-sn", "-gis", "-it", "-ot", "-tt", "-odt", "-rt", "-io", "-oo", "--ctab", "--new-transform-fname", "--devolvexfm", "--autoalign", "--left-right-mirror", "--left-right-keep", "--left-right-swap-label-table", "--dil-seg-mask", "--first-dicom", "-cf", "--status", "--statusfile", "--sdcmlist", "--nspmzeropad", "--out_nspmzeropad", "--in_nspmzeropad", "-dcm2niix-outdir", "-dcm2niix-info-dump", "-dcm2niix-dicom-flist", "-dcm2niix-opts", "--rescale", "-sc", "-osc", "--rescale-voxel")  # fmt: skip
FORMATS = ("cor", "COR", "mgh", "mgz", "nii", "niigz", "nifti1", "analyze", "analyze4d", "spm", "bshort", "bfloat", "bvolume", "minc", "afni", "brik", "dicom", "siemens", "siemens_dicom", "ge", "gelx", "sdt", "otl", "gdf", "nrrd", "gii", "img", "xyz", "curv", "gca", "m3z", "itk", "npy", "bruker", "ximg", "signa", "lx", "genesis", "bhdr", "image", "raw", "vtk", "label", "annot")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, options short of their values, names missing, refused combinations", [
        "", "-u", "--help", "-h", "--usage", "--HELP", "--version", "-version2", "--version a.mgz x.mgz", "--all-info", "a.mgz", "-ro a.mgz", "-nw a.mgz", "a.mgz x.mgz y.mgz", "a.mgz x.mgz y.mgz z.mgz", "'' a.mgz x.mgz", "--foo", "a.mgz --foo x.mgz", "-", "a.mgz x.mgz --debug", "--debug", "-i a.mgz -o x.mgz", "-i a.mgz -i u.mgz x.mgz", "--input_volume a.mgz --output_volume x.mgz",
        *(f"a.mgz x.mgz {o}" for o in (*INTEGERS, *FLOATS, *NAMES)), *(f"a.mgz x.mgz {o} {'1 ' * (n - 1)}" for o, n in (INTEGERS | FLOATS).items() if n > 1), "a.mgz x.mgz --rescale-voxel 1 1", "a.mgz x.mgz -r '' x 1", "a.mgz x.mgz -r x '' 1", "a.mgz x.mgz -vs 1 '' x", "a.mgz x.mgz -f 1 '' 2", "a.mgz x.mgz -gis ''", "a.mgz x.mgz -sp 13", "a.mgz x.mgz -sp 27", "a.mgz x.mgz --fsubsample 0 0 1", "a.mgz x.mgz --nskip -1", "a.mgz x.mgz --ndrop -1", "a.mgz x.mgz --slice-crop 3 2",
        "a.mgz x.mgz --left-right-mirror LH", "a.mgz x.mgz --left-right-keep x", "a.mgz x.mgz -odt long", "a.mgz x.mgz -odt Double", "a.mgz x.mgz -rt sinc", "a.mgz x.mgz -io LAX", "a.mgz x.mgz -oo LL", "a.mgz x.mgz -io LRS", "a.mgz x.mgz -io ''", "a.mgz x.mgz -iid 0 0 0", "a.mgz x.mgz -okd 0 0 0", "a.mgz x.mgz -ait missing.lta", "a.mgz x.mgz --autoalign missing.txt", "a.mgz x.mgz --sdcmlist missing", "a.mgz x.mgz --sdcmlist s.txt", "a.mgz x.mgz --status st.txt", "a.mgz x.mgz --statusfile no/st.txt",
        *(f"a.mgz x.mgz {o}" for o in ("-no-dcm2niix -createBIDS", "-createBIDS", "-dcm2niix-createBIDS", "--no-dcm2niix --dcm2niix-outdir d", "-no-dcm2niix -dcm2niix", "-no-dcm2niix -dcm2niix-no-ForceStackSameSeries", "-no-dcm2niix --dcm2niix-info-dump d", "--antialias", "--antialias -vs 2 2 2 --fwhm 3", "--force_ras_good -iid 1 0 0", "-ds 2 2 2 -dsold 2 2 2", "-dicomread3 -dicomread2 -dicomread0 -siemens-ascii-dump -siemens-ascii-alt-dump", "--mra --auto-slice-res", "-siemensBVecsCross -no-siemensBVecsCross", "--no-dwi --no-rescale-dicom --bvec-scanner --bvec-voxel --no-analyze-rescale --bfile-little-endian --mosaic-fix-noascii", "-zgez", "-nozgez", "-roi", "-cg", "--first-dicom f.txt", "--nslices-override 3 --ncols-override 4 --nrows-override 5")),
        *(f"a.mgz x.mgz {o} {v}" for o in ("-iis", "-ojs") for v in ("0", "-1", "nan", "-0")), "a.mgz x.mgz -iis 0 -oks -2 -ijs 1", "a.mgz x.mgz --out_stats_table"]),
    "values": ("the options' numbers that are none, or odd ones", [
        *(f"a.mgz x.mgz {o} {' '.join([v] * n)}" for o, n in INTEGERS.items() for v in NUMBERS if (o, v) not in {(k, w) for k in ("--upsample", "-oni", "-onj", "-onk", "--cropsize", "--reduce", "--threads") for w in ("2147483648",)} and not (o in ("--threads", "--dil-seg", "--erode-seg") and v in ("0", "-0", "2147483648"))),
        *(f"a.mgz x.mgz {o} {' '.join([v] * n)}" for o, n in FLOATS.items() for v in NUMBERS if (o, v) not in {("-cs", "9e9"), ("-cs", ".5"), ("-cs", "2147483648")}), *(f"a.mgz x.mgz {o} {v}" for o in ("--rescale", "-sc", "-osc") for v in NUMBERS), *(f"a.mgz x.mgz --rescale-voxel {v}" for v in ("1 1 1", "x 1 1", "9 9 9", "-1 0 0", "2x 1 0")), "zero.mgz x.mgz --rescale-voxel 1 1 1"]),
    "reports": ("the command line read only, the volumes' reports", [
        *(f"{i} x.mgz -po" for i in ("a.mgz", "a.mgz@mgh", "a.mgz#1", "a.mgz#1@mgz", "a.mgz --no-strip-pound", "'a.mgz#1' --no-strip-pound", "missing.mgz")), "a.mgz x.mgz -po -c -cs 2 -ii -oi -im -om -sn me --invert_contrast 30 -r 1 2 3 -r4 1 2 3 4 -nt", "a.mgz cor -ot cor -po", "a.mgz x -po", "-ro a.mgz -po", "-ro a.mgz x.mgz -oi -po", *(f"a.mgz x.mgz -{k} {t} -po" for k in ("it", "ot", "tt") for t in FORMATS),
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "ob.mgz", "u.mgz", "four.mgz", "nogood.mgz", "i.mgz") for o in ("-ii", "-oi", "-ti", "-is", "-os", "-im", "-om")), *(f"-ro {i} {o}" for i in ("a.mgz", "n.nii.gz", "four.mgz") for o in ("", "-ii", "-im", "-is", "-ii -is", "-oi", "-ti", "x.mgz -om")), "-nw a.mgz -om", "-nw a.mgz x.mgz"]),
    "input": ("the inputs: formats, names, frames, failures", [
        *(f"{i} x.mgz" for i in ("a.mgz", "a.mgh", "n.nii", "n.nii.gz", "odd.mgz", "i.mgz", "nogood.mgz", "missing.mgz", "missing", "dir", "text.mgz", "cut.mgh", "lut.txt", "a.mgz@mgh", "four.mgz#2", "four.mgz#1:2", "four.mgz#9", "'four.mgz#2' --no-strip-pound", "?.mgz", "a*.mgz", "sub/mri/orig.mgz", "seg.mgz", "slice.mgz")), *(f"{i} x.mgz -it {t}" for i in ("a.mgz", "n.nii.gz") for t in ("mgz", "nii", "niigz", "cor", "analyze")), *(f"four.mgz x.mgz -nth {n}" for n in (0, 3, 4, -1)), "a.mgz x.mgz -nth 1", "four.mgz#2 x.mgz -nth 1", "'four.mgz#2' x.mgz -nth 1", "n.nii x.mgz -nth 0", "four.mgz@mgh x.mgz -nth 2", "'four.mgz#1@mgz' x.mgz -nth 2", "'four.mgz#1' x.mgz -nth 2 --no-strip-pound",
        *(f"a.mgz x.mgz -il {v}" for v in ("ob.mgz", "u.mgz", "four.mgz", "big.mgz", "missing.mgz", "nogood.mgz")), "four.mgz x.mgz -il a.mgz", "seg.mgz x.mgz -il a.mgz", "nogood.mgz x.mgz --force_ras_good", "nogood.mgz x.mgz -iid 1 0 0 -ijd 0 1 0 -ikd 0 0 1", "nogood.mgz x.mgz -c", "nogood.mgz x.mgz -vs 2 2 2", "a.mgz x.mgz -fp -sp 15", "a.mgz x.mgz -cf lut.txt -nt -zo", "FS_LEAVE_NANS=1 odd.mgz x.mgz", "odd.mgz x.mgz -odt uchar"]),
    "header": ("the input's header from the command line", [
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "ob.mgz") for o in ("-iis 2", "-ijs 0.7 -iks 3", "-iid 1 0 0", "-iid 0.5 0.5 0", "-ijd 0 3 4", "-ikd 1 1 1", "--in_i_size 1.3 --in_k_direction 0 1 0", "-io LPS", "-io ras", "-io LIAX", "-ic 1 2 3", "-dic 0.1 0.2 -0.3", "-ic 1 2 3 -dic 1 1 1", "-sn someone", "-tr 1000 -TI 2 -te 3.5 -flip_angle 0.5", "--delete-cmds", "--new-transform-fname other.xfm", "-ini 3 -inj 4 -ink 5", "--in_center 9 8 7 --in_orientation SRA")), "sk.mgz x.mgz", "sk.mgz x.mgz -c", "a.mgz x.mgz -ikd 0.1 0 1", "a.mgz x.mgz -iid 1 0 0.01"]),
    "voxels": ("the steps on the input", [
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "seg.mgz", "four.mgz") for o in ("-ut 40", "-ut 0", "-oval 7", "-oval -7", "--upsample 2", "--upsample 1", "--slice-crop 1 3", "--slice-crop 0 9", "--slice-crop -1 2", "--flip-cols", "--slice-reverse", "--slice-bias 1.5", "--slice-bias 0", "--fwhm 2", "--fwhm 0", "--rescale 110", "--rescale 1", "-sc 2.5", "-sc -1", "-osc 0.1", "-osc 1", "--left-right-swap-label", "-so", "--invert_contrast 50")), "segu.mgz x.mgz --invert_contrast 40", "u.mgz x.mgz --invert_contrast 100.5", "u.mgz x.mgz --invert_contrast 0",
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "ax.mgz", "sg.mgz", "ob.mgz", "nogood.mgz") for o in ("--left-right-reverse", "--left-right-reverse-pix", "--left-right-mirror lh", "--left-right-mirror rh", "--left-right-keep lh", "--left-right-keep rh", "--left-right-keep rh --left-right-mirror lh", "--left-right-mirror lh --left-right-keep rh")), "a.mgz x.mgz --left-right-reverse -io PIL", "a.mgz x.mgz --left-right-reverse -io SAP", "seg.mgz x.mgz --left-right-swap-label-table lh.txt rh.txt", "seg.mgz x.mgz --left-right-swap-label-table lh.txt rh.txt --left-right-reverse-pix", "seg.mgz x.mgz --left-right-swap-label-table lh.txt rh2.txt", "seg.mgz x.mgz --left-right-swap-label-table lh.txt missing.txt", "a.mgz x.mgz --antialias -vs 2 2 3", "a.mgz x.mgz --antialias -vs 0.5 0.5 0.5", "a.mgz x.mgz --antialias -vs 2 1 1", "slice.mgz x.mgz --slice-bias 1", "u.mgz x.mgz --fwhm 1.5", "u.mgz x.mgz -sc 3", "odd.mgz x.mgz -ut 4", "odd.mgz x.mgz --rescale 9",
        *(f"{i} x.mgz --reduce {n}" for i in ("a.mgz", "big.mgz", "slice.mgz", "four.mgz", "u.mgz") for n in (1, 2, 0)), "a.mgz x.mgz -sc 2 -osc 3 --rescale 5 -ut 60 --slice-reverse --flip-cols"]),
    "grids": ("the template: conformed, of other voxels, another volume's", [
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "coarse.mgz", "ob.mgz") for o in ("-c", "-c -odt float", "-cs 2", "-cm", "--cw256 -cs 2", "--conform-dc", "--conform-dc -cs 1.5")), "nogood.mgz x.mgz --conform-dc", "u.mgz x.mgz -c", "seg.mgz x.mgz -c -rt nearest", "big.mgz x.mgz -c -odt uchar -ns 1", "a.mgz x.mgz -cs 300", "a.mgz x -ot cor", "coarse.mgz cor.d -ot cor",
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "seg.mgz", "four.mgz", "ob.mgz") for o in ("-vs 2 2 2", "-vs 0.5 1 1", "-vs 1 1.5 2", "-ds 2 2 2", "-ds 2 1 1", "-ds 1.5 1.5 1", "-dsold 2 2 2", "-dsold 1.5 1 3", "-ois 2 -ojs 1 -oks 1.5", "-oni 5", "-onj 9 -onk 3", "-oni 3 -ois 3", "-oid 1 0 0 -ojd 0 1 0 -okd 0 0 1", "-oid 1 1 0", "-oo LPS", "-oo RAS -oc 1 2 3", "-oc 0 0 0", "-rl big.mgz", "-rl coarse.mgz", "-rl a.mgz")), *(f"{i} x.mgz -rl {t} -rt {r}" for i in ("a.mgz", "seg.mgz", "u.mgz", "i.mgz", "four.mgz") for t in ("coarse.mgz", "big.mgz") for r in ("nearest", "interpolate", "vote", "weighted", "cubic", "NEAREST")), "a.mgz x.mgz -rl missing.mgz", "a.mgz x.mgz -rl big.mgz -tt mgz", "a.mgz x.mgz -rl n.nii.gz -tt nii", "a.mgz x.mgz -rl big.mgz -tt nii", "a.mgz x.mgz -rl big.mgz -c", "a.mgz x.mgz -rl big.mgz -vs 2 2 2 -ti", "a.mgz x.mgz -oval 9 -rl big.mgz",
        *(f"{i} x.mgz --like {t} {r}" for i in ("a.mgz", "u.mgz", "four.mgz", "seg.mgz") for t in ("big.mgz", "a.mgz", "coarse.mgz") for r in ("", "-rt nearest", "-rt cubic", "-rt vote", "-c")), "a.mgz x.mgz --like missing.mgz", *(f"a.mgz x.mgz --like big.mgz {o}" for o in ("-ijs 0.7", "-iid 0 1 0", "-io SRA", "-ic 1 2 3", "-dic 1 0 0", "--left-right-reverse", "--slice-reverse", "-il ob.mgz", "--upsample 2", "-iis 1")), "a.mgz x.mgz -oval 5 --like big.mgz", "a.mgz x.mgz --like nogood.mgz", "nogood.mgz x.mgz --like a.mgz"]),
    "types": ("the change of type", [
        *(f"{i} x.mgz -odt {t} {n}" for i in ("a.mgz", "neg.mgz", "u.mgz", "i.mgz", "seg.mgz", "zero.mgz", "odd.mgz", "four.mgz", "two.mgz") for t in ("uchar", "short", "int", "float", "rgb") for n in ("", "-ns 1", "-ns 2")), "a.mgz x.mgz -odt uchar -nc", "a.mgz x.mgz -odt UCHAR", "a.mgz x.mgz -odt uchar -ns 0"]),
    "transforms": ("linear transforms", [
        *(f"{i} x.mgz -{w} {t}" for i in ("a.mgz", "four.mgz") for w in ("at", "ait") for t in ("t.lta", "v.lta", "nosrc.lta", "nodst.lta", "none.lta", "sing.lta", "bad.lta", "same.lta", "r.dat", "t.xfm", "t.txt", "missing.lta", "dir", "identity.nofile")), *(f"a.mgz x.mgz -at t.lta {o}" for o in ("-rl big.mgz", "-rl big.mgz -tt mgz", "--like big.mgz", "--like missing.mgz", "-oc 1 2 3", "-odt uchar", "-rt nearest", "-rt cubic", "-rt vote", "-rt weighted", "-c", "-vs 2 2 2", "-nc", "-oval 9", "--ctab lut.txt", "-oo LPS")), *(f"a.mgz x.mgz -{w} t.fslmat {o}" for w in ("at", "ait") for o in ("", "--like big.mgz", "--like missing.mgz")), "SUBJECTS_DIR=. a.mgz x.mgz -at t.xfm --devolvexfm sub", "a.mgz x.mgz -at t.xfm --devolvexfm sub", "SUBJECTS_DIR=. a.mgz x.mgz -at t.xfm --devolvexfm nobody", "a.mgz x.mgz -T t.xfm -rl big.mgz", "a.mgz x.mgz --apply_transform t.xfm -oc 4 5 6 -rt nearest"]),
    "arrays": ("every kind of transform array, both ways", [
        *(f"{v}.mgz x.mgz -{w} g-{t} {o}".strip() for t in masks.transforms() if "/" not in t and t not in ("m.m3z", "damaged.lta") for v, w, o in (("there", "at", ""), ("here", "ait", ""), ("thereu", "at", "-rl here.mgz -rt nearest"), ("there2", "at", "--like here.mgz")))]),
    "morphs": ("morphs applied, inverted, and as the input", [
        *(f"there{k}.mgz x.mgz -at {t} {o}".strip() for t in masks.morphs() for k, o in (("", ""), ("u", "-rt nearest"))), *(f"here{k}.mgz x.mgz -ait {t} {o}".strip() for t in ("on.m3z", "tags.m3z", "coarse.m3z", "same.m3z", "from.m3z", "nosrc.m3z", "bare.m3z") for k, o in (("", ""), ("u", "-rt nearest"))), "there2.mgz x.mgz -at on.m3z", "there.mgz x.mgz -at missing.m3z", "there.mgz x.mgz -ait missing.m3z", *(f"there.mgz x.mgz -at on.m3z {o}" for o in ("-odt uchar", "-rl a.mgz", "-oc 1 2 3", "--like a.mgz", "-c", "-vs 2 2 2", "-rt cubic", "-rt vote", "-rt weighted", "-oval 5")),
        *(f"{t} y.m3z" for t in masks.morphs() if not t.startswith("cut")), "on.m3z y.m3d", "on.m3z y.mgz", "on.m3z y.nii.gz", "on.m3z no/y.m3z", *(f"{t} y.m3z -ds2" for t in masks.morphs() if not t.startswith("cut")), "coarse.m3z y.m3z --downsample2", "on.m3z y.m3d -ds2", "on.m3z y.mgz -ds2", "on.m3z y.nii.gz -ds2", "on.m3z no/y.m3z -ds2", "on.m3z x.mgz -it mgz", "a.mgz y.m3z", "on.m3z -ro", "on.m3z y.m3z -ii"]),
    "after": ("the steps after the grid", [
        *(f"{i} x.mgz {o}" for i in ("a.mgz", "seg.mgz", "four.mgz") for o in ("--shift 1 2 1", "--shift 3 -1 0", "--shift 4 1 0", "-r 1 3 2", "-r -1 2 3", "-r 3 -1 2", "-r 1 1 2", "-r4 2 1 3 4", "-r4 4 2 3 1", "-r4 1 2 3 5", "--erode-seg 1", "--dil-seg 1", "--dil-seg 2 --dil-seg-mask mask.mgz", "--dil-seg 1 --dil-seg-mask missing.mgz", "--dil-seg-mask mask.mgz", "--cutends 1", "--cutends 3", "--crop 3 3 2 --cropsize 4 4 2", "--crop 1 1 1", "--cropsize 3 3 3", "--crop 3 3 2 --cropsize 20 4 4", "--sphinx", "--autoalign align.txt", "--ctab lut.txt", "--ctab remove", "--no-ctab", "--remove-ctab", "--ctab badlut.txt", "--ctab missing.txt", "--rescale-voxel 1 2 3")), "a.mgz x.mgz -c --sphinx", "a.mgz x.mgz --rescale-voxel 1 2 3 -osc 2",
        *(f"four.mgz x.mgz {o}" for o in ("-f 0", "-f 3 1 1 0", "-f 4", "-f -1", "-f 1 2x", "-f 1 -f 2", "--mid-frame", "-f 0 --mid-frame", "--nskip 1", "--nskip 4", "--ndrop 2", "--ndrop 4", "--nskip 1 --ndrop 2", "--nskip 2 --ndrop 2", "--fsubsample 0 2 3", "--fsubsample 0 3 2", "--fsubsample 0 1 0", "--fsubsample 1 1 -1", "--fsubsample 3 -1 0", "--fsubsample 0 1 9", "-f 2 --nskip 1", "-f 3 2 1 --fsubsample 0 2 2 --ndrop 1")), "-f 0 a.mgz x.mgz", "two.mgz x.mgz --mid-frame", "a.mgz x.mgz --mid-frame"]),
    "output": ("the output: names, formats, text, a file a frame", [
        *(f"{i} {o}" for i in ("a.mgz", "seg.mgz", "four.mgz") for o in ("x.mgh", "x.nii", "x.nii.gz", "x.img", "x.hdr", "no/x.mgz", "dir", "x", "x.txt", "dir/x.mgz", "x_000.bshort", "x_000.bfloat", "x.bhdr", "x.mgz@mgh", "x.mnc", "x.gii", "x.nrrd", "x.HEAD", "x.gdf")), *(f"a.mgz x{e} -ot {t}" for t in FORMATS if t not in ("cor", "COR") for e in ("", ".mgz")), *(f"{i} x.txt {o}" for i in ("a.mgz", "four.mgz", "seg.mgz", "odd.mgz") for o in ("--ascii", "--ascii+crsf", "--ascii-fcol")), "a.mgz no/x.txt --ascii", "a.mgz x.txt --ascii --ascii-fcol", "a.mgz x.txt --ascii -ot mgz", "a.mgz x.mgz --ascii -ot xyz", *(f"{i} {o} --split" for i in ("a.mgz", "four.mgz") for o in ("x.mgz", "x.nii.gz", "x", "no/x.mgz", "x.mgh")), "a.mgz x.mgz -gis stem", "a.mgz x.gdf -gis stem", "a.mgz x.mgz -so -at t.lta", "a.mgz x.mgz -so -iis 3 -nw", "a.mgz x.mgz -nw", "a.mgz a.mgz", "OMP_NUM_THREADS=3 a.mgz x.mgz -c", "a.mgz x.mgz --threads 2 -c"]),
    "tables": ("tables of statistics", [
        *(f"--in_stats_table {t} x.mgz" for t in ("s.txt", "sblank.txt", "sbad.txt", "sshort.txt", "sempty.txt", "sone.txt", "snone", "missing.txt", "s.csv", "sbad.csv", "sfew.csv", "snum.csv", "ssmall.csv", "sempty.csv", "missing.csv", "s.tsv", "s.tac", "s1.tac", "s2.TAC", "missing.tsv", "dir", "a.mgz")), "--in_stats_table s.txt x.mgz -ii -is", "--in_stats_table s.txt x.txt --ascii", "--in_stats_table s.txt x.mgz -c", *(f"row.mgz --out_stats_table {o} --like {t}" for t in ("like.txt", "like4.txt", "like2.txt", "like5.txt", "sempty.txt", "missing.txt", "''", "dir") for o in ("x.txt",)), "row.mgz --out_stats_table no/x.txt --like like.txt", "a.mgz --out_stats_table x.txt --like ''", "--in_stats_table s.txt --out_stats_table x.txt --like s.txt", "row.mgz x.txt --out_stats_table --like like.txt -ot mgz"]),
    "outlines": ("series of outlines", [
        *(f"p1.otl x.mgz -il s256.mgz -cf names.txt {o}" for o in ("-fp", "", "-nt", "-zo", "-sp 14", "-sp 26 -fp", "-ink 2", "-c", "-odt uchar", "-rl s200.mgz", "-ii -is", "-iis 2 -iid 0 1 0")), *(f"{f}1.otl x.mgz -il s200.mgz -cf names.txt -fp" for f in ("p", "q", "many", "far", "seeds", "out", "empty", "none", "less", "words", "notype", "over", "blank", "nogdf", "nohead", "noend", "nonum", "short", "nogdfh", "norow", "nocol", "col3", "seed", "seed-", "type", "notypes", "nopoints", "cutp", "cuts", "noendp", "more", "odd")),
        "p3.otl x.mgz -il s256.mgz -cf names.txt -fp", "p.otl x.mgz -il s256.mgz -cf names.txt", "p1.otl x.mgz -il s512.mgz -cf names.txt -fp", "p1.otl x.mgz -ink 2 -cf names.txt -fp", "p1.otl x.mgz -ink 0 -cf names.txt -fp", "q1.otl x.mgz -il s256.mgz -cf names.txt -fp -nt", "p1.otl x.mgz -cf names.txt", "p1.otl x.mgz -il s256.mgz", "p1.otl x.mgz -il s256.mgz -cf missing.txt", "p1.otl x.mgz -il s256.mgz -cf badlut.txt", "missing1.otl x.mgz -il s256.mgz -cf names.txt", "123.otl x.mgz -il s256.mgz -cf names.txt", "p1.otl -ro -ii -il s256.mgz -cf names.txt", "p1.otl -ro -im -is -il s256.mgz -cf names.txt", "p1.otl x.mgz -it otl -il s200.mgz -cf names.txt -fp", "a.mgz x.mgz -it otl -il s200.mgz -cf names.txt -fp", "p1.otl x.mgz -il s256.mgz -cf names.txt -zo -sp 20 -nt"]),
}  # fmt: skip
#: Seeded volumes of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (600, 2)}


def signed_axes(rng: np.random.Generator) -> tuple[tuple[float, ...], ...]:
    """A signed permutation of the three directions."""
    m = np.eye(3)[rng.permutation(3)] * rng.choice([-1, 1], (3, 1))
    return tuple(tuple(float(v) for v in row) for row in m)


def volume(rng: np.random.Generator, shape: tuple[int, ...] | None = None) -> bytes:
    shape = shape or tuple(int(k) for k in rng.integers(1, [9, 8, 7]))
    frames = int(rng.choice([1, 1, 1, 2, 3, 4]))
    kind = int(rng.choice([mgh.FLOAT, mgh.FLOAT, mgh.UCHAR, mgh.SHORT, mgh.INT]))
    v = rng.normal(size=(*shape, frames)) * 50 + 40
    if kind != mgh.FLOAT or rng.random() < 0.3:
        v = rng.integers(0, int(rng.choice([2, 60, 250])), v.shape)
    v = np.where(rng.random(v.shape) < 0.1, 0, v)
    axes = [mgh.CORONAL, signed_axes(rng), turned(0.8, 0.96, 0.6)][int(rng.integers(3))]
    voxel = [(1.0, 1.0, 1.0), tuple(float(k) for k in rng.choice([0.5, 1, 1.2, 2, 3], 3))][int(rng.integers(2))]  # fmt: skip
    centre = tuple(float(k) for k in np.round(rng.normal(size=3) * 5, 2))
    return mgh.mgh(v, kind=kind, axes=axes, voxel=voxel, centre=centre, good=int(rng.random() < 0.95), scan=(2300.0, 0.15, 2.98, 900.0, 256.0))  # fmt: skip


#: What a seeded line may ask for: options with values drawn from these.
DRAWN = ("-iis 2", "-ijs 0.7", "-iid 0 1 0", "-io LPS", "-io SAR", "-ic 1 2 3", "-dic 0.5 0 -1", "-tr 500", "-ut 40", "-oval 7", "--upsample 2", "--flip-cols", "--slice-reverse", "--slice-bias 0.7", "--fwhm 1.7", "--rescale 80", "-sc 1.7", "-osc 0.3", "--left-right-reverse", "--left-right-reverse-pix", "--left-right-mirror lh", "--left-right-keep rh", "--left-right-swap-label", "-so", "-c", "-cs 40", "-cs 30 --cw256", "-vs 2 2 2", "-vs 1 0.8 1.5", "-ds 2 1 2", "-dsold 2 2 1", "-ois 1.5", "-oni 4", "-onk 6", "-oo RAS", "-oo LIA", "-oc 0 1 0", "-rl r.mgz", "-rl r.mgz", "--like r.mgz", "-at t.lta", "-ait t.lta", "-at t.xfm", "-ait t.xfm", "-odt uchar", "-odt short", "-odt float", "-odt int", "-ns 1", "-rt nearest", "-rt nearest", "-rt cubic", "-rt vote", "-rt weighted", "--shift 1 1 1", "-r 2 1 3", "-r -3 1 2", "-r4 1 2 4 3", "-f 0", "--mid-frame", "--ndrop 1", "--nskip 1", "--cutends 1", "--crop 2 2 2 --cropsize 3 3 3", "--sphinx", "--ctab lut.txt", "-oi", "-om", "-ti", "-os", "-nc", "--erode-seg 1", "--dil-seg 1", "--reduce 1", "OMP_NUM_THREADS=3")  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume, another one's grid, a transform, and a line with two or three options."""
    mgh.write(where / "i.mgz", volume(rng))
    mgh.write(where / "r.mgz", volume(rng))
    m = np.eye(4)
    m[:3] += np.round(rng.normal(size=(3, 4)) * (0.05, 0.05, 0.05, 2), 4)
    ends = [geometry(tuple(int(k) for k in rng.integers(2, 9, 3)), tuple(float(k) for k in rng.choice([1, 1.5, 2], 3)), (1, 2, 3), valid=int(rng.random() < 0.8)) for _ in range(2)]  # fmt: skip
    (where / "t.lta").write_text(lta(m, int(rng.integers(0, 2)), *ends))
    (where / "t.xfm").write_text("MNI Transform File\nTransform_Type = Linear;\nLinear_Transform =\n" + "\n".join(" ".join(f"{v:.6f}" for v in r) for r in m[:3]) + ";\n")  # fmt: skip
    (where / "lut.txt").write_text("0 A 0 0 0 0\n1 B 9 8 7 0\n3 C 1 2 3 0\n")
    options = [str(o) for o in rng.choice(DRAWN, int(rng.choice([1, 2, 2, 3, 3, 4])), replace=False)]  # fmt: skip
    threads = [o for o in options if "=" in o]
    options = [o for o in options if "=" not in o]
    if "-rt vote" in options and any(o in ("-c", "-cs 40", "-cs 30 --cw256") for o in options):
        # (FreeSurfer's votes for 256 x 256 x 256 voxels take 4 GiB)
        options.remove("-rt vote")
    if {"--like r.mgz", "-rl r.mgz"} <= set(options):
        options.remove("--like r.mgz")
    name = str(rng.choice(["x.mgz", "x.mgh", "x.nii", "x.nii.gz", "x.img"], p=[0.4, 0.2, 0.2, 0.1, 0.1]))  # fmt: skip
    return " ".join([*threads, "i.mgz", name, *options])


LINES_OF = Lines(
    PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY, "crashes": CRASHES}
)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def told(text: str) -> list[str]:
    """What a call said, a line each, without the folders and the output's name."""
    text = re.sub(r"(?m)^writing to .*$", "writing to *", mask(text))
    return [line for line in re.sub(r"/\S*/", "", text).splitlines() if line]


def against_recording(head: Path, words: list[str], name: str, checks: CheckList) -> None:
    """larmorx's answer to a call whose input and output the recording kept, in both modes, on one thread and
    on four: the header, every voxel and the scan parameters (but the field of view, which a later step of
    recon-all wrote again); and what it says against the recording's log. FreeSurfer is not run again."""
    kept = content((head / "mri" / name).read_bytes())
    size = np.frombuffer(kept, ">i4", 7)
    end = 284 + int(np.prod(size[1:5])) * {0: 1, 1: 4, 3: 4, 4: 2}[int(size[5])] + 16
    log = recon_all_log(head)
    call = re.search(rf"(?m)^mri_convert .*/{re.escape(name)}.*$", log)
    log = log[call.end() :].split("@#@FSTIME", 1)[0] if call else ""
    line = " ".join(re.sub(r"^/\S*/", "", w) for w in words)
    for mode, threads in (("reproduce", 1), ("fix", 4)):
        with folder(lambda where: None) as at:
            env = {"OMP_NUM_THREADS": str(threads)}
            where = "out.mgz"
            (code, out, err), named = larmorx(PROGRAM, [*words, "-o", where], at.where, env, mode)
            mine = at.written().get(where, b"")
        differ = -1
        if len(mine) >= end:
            a, b = (np.frombuffer(v[:end], np.uint8) for v in (mine, kept))
            differ = int(np.count_nonzero(a != b))
        checks(f"{line} ({mode}, {threads} threads): the recorded {name}, every byte",
               code == 0 and differ == 0, metric="bytes that differ", value=differ, threshold=0,
               detail=f"status {code}; {', '.join(ids(named))}")  # fmt: skip
        # (the log holds both streams)
        mine, theirs = sorted(told(out.split("\n", 1)[1] + err)), sorted(told(log))
        checks(f"{line} ({mode}): what it says", mine == theirs, detail=f"{mine} / {theirs}"[:900])


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's calls on a head: those whose inputs the recording kept against the volumes it kept, the
    others (N3's output on the head's grid, the check of SynthMorph's warp, fMRIPrep's conversions) with the
    recording's volumes, FreeSurfer's program beside."""
    mri = f"{head}/mri"
    log = recon_all_log(head)
    first = re.search(r"(?m)^ ?mri_convert (\S+) \S+/orig/001\.mgz *$", log)
    if first and Path(first.group(1)).is_file():
        against_recording(head, [first.group(1)], "orig/001.mgz", checks)
    against_recording(head, [f"{mri}/rawavg.mgz", "--conform"], "orig.mgz", checks)
    if Path(f"{mri}/orig/T2raw.mgz").is_file():
        # (-T2pial: the second image as it was given, then on the first one's grid)
        first = re.search(r"(?m)^ ?mri_convert (--no_scale 1 (\S+)) \S+/orig/T2raw\.mgz *$", log)
        if first and Path(first.group(2)).is_file():
            against_recording(head, first.group(1).split(), "orig/T2raw.mgz", checks)
        moved = f"-odt float -at {mri}/transforms/T2raw.lta -rl {mri}/orig.mgz {mri}/orig/T2raw.mgz"
        against_recording(head, moved.split(), "T2.prenorm.mgz", checks)
    lines = [
        f"{mri}/nu.mgz x.mgz --like {mri}/orig.mgz",
        f"{mri}/nu.mgz x.mgz --like {mri}/orig.mgz --conform",
        f"--out_type niigz --input_volume {mri}/T1.mgz --output_volume x.nii.gz",
        f"--out_type mgz --input_volume {mri}/ribbon.mgz --output_volume x.mgz",
        f"--out_type niigz --input_volume {mri}/aseg.mgz --output_volume x.nii.gz --reslice_like {mri}/rawavg.mgz --resample_type nearest",
    ]  # fmt: skip
    warp = f"{mri}/transforms/synthmorph.1.0mm.1.0mm/warp.to.mni152.1.0mm.1.0mm.nii.gz"
    if Path(warp).is_file():
        lines.append(f"-rt nearest {mri}/orig.mgz -at {warp} x.nii.gz")
    for line in lines:
        with folder(lambda where: None) as at:
            problem, how = compare(PROGRAM, line, at, **LINES_OF.more)
            # (a defect named, by default, counts: FS-932, a warp whose first slices lie inside a head)
            checks(line.replace(f"{mri}/", ""), not problem, detail=f"{problem or how}"[:900])


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if h.parent.parent.name.endswith(("-classic", "-v8", "-t2pial"))]
    heads = heads[:1] if tier == "smoke" else heads
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", str(h))) for h in heads
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_convert: the clean room",
        tool="larmorx freesurfer mri_convert (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_convert, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_convert.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option alone, with values that are no numbers, missing ones and names of nothing), "
            "seeded volumes with options drawn in twos and threes, and recon-all's own calls on the recorded heads: exit status, both streams and every file written.",
            *times_of_calls("convert-time.json"),
        ],
    )
