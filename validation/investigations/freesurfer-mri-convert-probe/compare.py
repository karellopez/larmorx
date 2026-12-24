# SPDX-License-Identifier: Apache-2.0
"""mri_convert as a black box: FreeSurfer 8.2.0's official program against a candidate (open: README.md).

It writes small seeded volumes into ``<workspace>/oracles/inputs/fs-convert-prog/<seed>/s/`` and runs each case's command
line through the official program (by the oracle-output cache, one thread) and through the candidate (``--candidate``, a
command line whose ``{mode}`` becomes ``reproduce`` and then ``fix``), each in a folder of its own holding a copy of the
inputs. Compared: the exit status, standard output and error, and every file written (FreeSurfer's provenance aside:
``larmorx_validation.freesurfer.files``). ``reproduce`` must give FreeSurfer's on every case; ``fix`` may differ only with
a notice. Cases 0 to 999: every option once and its errors; ``--random <n>``: from 1000 on, ``n`` seeded calls of two to
four options that may stand together.

No case gives the official program a diagnostic setting (``--diag``, ``--diag-debug``, a ``DIAG`` variable): its licence
check would print the licence file.

    python -P validation/investigations/freesurfer-mri-convert-probe/compare.py --seed 1 --random 200 \\
        --candidate '<program> --upstream-defects {mode} freesurfer mri_convert'
"""

from __future__ import annotations

import argparse
import concurrent.futures
import importlib.util
import json
import os
import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
# the runner's parts are mri_fill's (the same rules)
_spec = importlib.util.spec_from_file_location(
    "fill_compare", HERE.parent / "freesurfer-mri-fill-probe" / "compare.py"
)
fc = importlib.util.module_from_spec(_spec)
sys.modules["fill_compare"] = fc
_spec.loader.exec_module(fc)
Case = fc.Case
#: Defects whose cases are counted, not compared: FreeSurfer reads or prints memory it does not own or never set.
MEMORY = fc.NOT_COMPARABLE | {"FS-1053"}

POLICY = fc.oracle_cache.Policy(
    threads=1, family="freesurfer", formats="freesurfer", volatile=(r"TimeStamp: \S+",)
)


def lta(kind: int, m: np.ndarray, src: str, dst: str) -> str:
    rows = "\n".join(" ".join(f"{v:.15e}" for v in r) for r in m)
    return (
        f"type      = {kind}\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows}\n"
        f"src volume info\n{src}dst volume info\n{dst}subject probe\nfscale 0.150000\n"
    )


def geometry(name: str, img: nib.MGHImage) -> str:
    h, a = img.header, img.affine
    size = h.get_zooms()[:3]
    axes = [a[:3, k] / size[k] for k in range(3)]
    c = a @ np.array([*(n / 2 for n in img.shape[:3]), 1.0])
    line = lambda k, v: f"{k:6s} = {v[0]:.15e} {v[1]:.15e} {v[2]:.15e}\n"  # noqa: E731
    return (
        f"valid = 1\nfilename = {name}\nvolume = {img.shape[0]} {img.shape[1]} {img.shape[2]}\n"
        + line("voxelsize", size) + line("xras", axes[0]) + line("yras", axes[1]) + line("zras", axes[2])
        + line("cras", c[:3])
    )  # fmt: skip


NONE = "valid = 0\nfilename = none\nvolume = 0 0 0\nvoxelsize = 1 1 1\nxras = 1 0 0\nyras = 0 1 0\nzras = 0 0 1\ncras = 0 0 0\n"  # fmt: skip


def outline(slice_no: int, points: list[tuple[int, int]], seed: tuple[int, int], label: str) -> str:
    return (
        "GDF FILE VERSION3\nSTART MAIN HEADER\nIMAGE_NUM "
        + str(slice_no)
        + "\nONUM 1\nCOL_NUM 2\nTYPE ascii short\n"
        "END MAIN HEADER\nSTART GDF HEADER\n"
        f"ROW_NUM {len(points)}\nCOL_NUM 2\nTYPE ascii short\nSEED {seed[0]} {seed[1]}\nLABEL {label}\n"
        "END GDF HEADER\nSTART POINTS\n" + "".join(f"{x} {y}\n" for x, y in points) + "END POINTS\n"
    )


def ring(x0: int, y0: int, n: int) -> list[tuple[int, int]]:
    side = range(n + 1)
    return (
        [(x0 + t, y0) for t in side] + [(x0 + n, y0 + t) for t in side]
        + [(x0 + n - t, y0 + n) for t in side] + [(x0, y0 + n - t) for t in side]
    )  # fmt: skip


def make(d: Path, rng: np.random.Generator) -> None:
    s = d / "s"
    s.mkdir(parents=True)

    def mgh(name: str, data: np.ndarray, affine: np.ndarray, pulse: bool = False) -> nib.MGHImage:
        img = nib.MGHImage(data, affine)
        if pulse:
            img.header["tr"], img.header["te"], img.header["ti"] = 2300.0, 2.98, 900.0
            img.header["flip_angle"] = 0.15625
        nib.save(img, str(s / name))
        return img

    # turned by whole-number triples, no sines: the same files on every machine
    turn = np.array([[0.8, -0.6, 0], [0.48, 0.64, -0.6], [0.36, 0.48, 0.8]])
    oblique = np.eye(4)
    oblique[:3, :3] = turn * np.array([1.5, 1.25, 2.0])
    oblique[:3, 3] = (-4.5, 3.25, -7.0)
    f = (rng.random((9, 8, 7, 3)) * 200 - 20).astype(np.float32)
    a = mgh("a.mgz", f, oblique, pulse=True)
    b = mgh("b.mgz", rng.integers(0, 256, (12, 10, 8)).astype(np.uint8), fc.lia((12, 10, 8), 2.0))
    mgh("s.mgz", rng.integers(-900, 900, (6, 7, 9)).astype(np.int16), fc.lia((6, 7, 9), 1.5))
    mgh("i.mgz", rng.integers(-70000, 70000, (5, 6, 4)).astype(np.int32), oblique)
    mgh("one.mgz", (rng.random((10, 9, 1)) * 90).astype(np.float32), fc.lia((10, 9, 1), 1.0))
    labels = np.array([0, 2, 3, 4, 17, 41, 42, 43, 53, 251, 1002, 2002], np.int32)
    seg = np.repeat(np.repeat(np.repeat(rng.choice(labels, (4, 4, 4)), 3, 0), 3, 1), 3, 2)
    mgh("seg.mgz", seg.astype(np.int32), fc.lia((12, 12, 12), 1.0))
    mgh("mask.mgz", (rng.random((12, 12, 12)) > 0.4).astype(np.uint8), fc.lia((12, 12, 12), 1.0))
    mgh("like8.mgz", rng.integers(0, 9, (9, 8, 7)).astype(np.uint8), fc.lia((9, 8, 7), 1.0))
    mgh("big.mgz", (rng.random((40, 36, 30)) * 100).astype(np.float32), fc.lia((40, 36, 30), 1.0))
    nan = fc.with_bits(f[..., 0], [((1, 1, 1), 0x7FC00000), ((2, 3, 4), 0x7F800000), ((0, 0, 0), 0xFF800000)])  # fmt: skip
    mgh("nan.mgz", nan, oblique)
    for name, code in (("n.nii.gz", 1), ("noorient.nii", 0)):
        n = nib.Nifti1Image(rng.integers(0, 3000, (7, 8, 6, 2)).astype(np.int16), oblique)
        n.header.set_xyzt_units("mm", "sec")
        n.header.set_zooms((1.5, 1.25, 2.0, 2.5))
        n.set_sform(oblique if code else None, code)
        n.set_qform(oblique if code else None, code)
        nib.save(n, str(s / name))
    move = np.array(
        [[1, 0.02, 0, 2.5], [-0.02, 1, 0.01, -1.25], [0, -0.01, 1, 3.0], [0, 0, 0, 1.0]]
    )
    ga, gb = geometry("a.mgz", a), geometry("b.mgz", b)
    (s / "r2r.lta").write_text(lta(1, move, ga, gb))
    (s / "v2v.lta").write_text(lta(0, move, ga, gb))
    (s / "novg.lta").write_text(lta(1, move, NONE, NONE))
    (s / "flat.lta").write_text(lta(1, np.diag([1.0, 1.0, 0.0, 1.0]), ga, gb))
    tail = "\n".join(" ".join(f"{v:.6f}" for v in r) for r in move[:3])
    (s / "tal.xfm").write_text(f"MNI Transform File\n% probe\n\nTransform_Type = Linear;\nLinear_Transform =\n{tail};\n")  # fmt: skip
    (s / "bad.xfm").write_text("MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n1 2\n")  # fmt: skip
    (s / "fsl.fslmat").write_text("\n".join(" ".join(f"{v:.6f}" for v in r) for r in move) + "\n")
    (s / "aa.txt").write_text("1 0 0 1\n0 1 0 2\n0 0 1 3\n0 0 0 1\n")
    names = ["Unknown", "Left-Cortex", "left-thalamus", "Putamen", "Left-Interior", "Brain-Stem"]
    lut = "".join(
        f"{i:4d}  {n:20s} {40 * i % 256} {30 * i} {9 * i} 0\n" for i, n in enumerate(names)
    )
    (s / "lut.txt").write_text(lut)
    (s / "swap_l.txt").write_text("2\n3\n17\n")
    (s / "swap_r.txt").write_text("41\n42\n53\n")
    rows = "".join(
        f"sub{r}\t" + "\t".join(f"{v:.4f}" for v in rng.random(4) * 1e4) + "\n" for r in range(3)
    )
    (s / "t.dat").write_text("Measure:volume\tone\ttwo\tthree\tfour\n" + rows)
    (s / "t.csv").write_text(("Measure:volume\tone\ttwo\tthree\tfour\n" + rows).replace("\t", ","))
    (s / "t.tsv").write_text("one\ttwo\n1\t2\n3.5\t4e3\n")
    (s / "t.tac").write_text(
        "start[seconds]\tend[kBq/cc]\tone\ttwo\n0\t10\t1\t2\n10\t20\t3.5\t4e3\n"
    )
    (s / "short.dat").write_text("m a b\ns1 1\n")
    (s / "o1.otl").write_text(outline(1, ring(100, 120, 200), (150, 170), "Left-Exterior"))
    (s / "o2.otl").write_text(outline(2, ring(40, 60, 90), (60, 80), "Putamen"))
    (s / "o3.otl").write_text(outline(3, ring(200, 60, 90), (260, 80), "Nothing Known"))
    mgh("otl_like.mgz", np.zeros((256, 256, 3), np.uint8), fc.lia((256, 256, 3), 1.0))
    (s / "empty.mgz").write_bytes(b"")
    (s / "note.txt").write_text("not a volume\n")
    (d / ".complete-v1").write_text("complete\n")


#: Options that may stand together, for the seeded calls: each group gives at most one.
GROUPS: tuple[tuple[list[str], ...], ...] = (
    (["-odt", "uchar"], ["-odt", "short"], ["-odt", "int"], ["-odt", "float"], ["-nc"], ["-ns", "1", "-odt", "uchar"]),
    (["-c"], ["-cm"], ["-cs", "2", "-c"], ["-vs", "1", "1.5", "2"], ["-ds", "2", "2", "1"], ["-dsold", "2", "1.5", "1"],
     ["-rl", "b.mgz"], ["--like", "b.mgz"], ["--conform-dc"], ["--cw256", "-c"], ["-oni", "14"], ["-ois", "0.75"]),
    (["-rt", "nearest"], ["-rt", "cubic"], ["-rt", "interpolate"], ["-rt", "weighted"], ["-rt", "vote"]),
    (["-at", "r2r.lta"], ["-ait", "r2r.lta"], ["-at", "v2v.lta"], ["-ait", "v2v.lta"], ["-at", "tal.xfm"], ["-ait", "tal.xfm"]),
    (["--upsample", "2"], ["--slice-reverse"], ["--left-right-reverse"], ["--left-right-reverse-pix"], ["--flip-cols"],
     ["--left-right-mirror", "lh"], ["--left-right-keep", "rh"], ["--slice-crop", "1", "4"]),
    (["--fwhm", "2.5"], ["--reduce", "1"], ["--slice-bias", "0.5"], ["-ut", "60"], ["--rescale", "50"], ["-sc", "1.7"]),
    (["-r", "2", "1", "3"], ["-r", "-1", "3", "-2"], ["--shift", "1", "2", "1"], ["--cutends", "1"], ["--sphinx"],
     ["--crop", "4", "4", "4", "--cropsize", "5", "4", "3"]),
    (["-f", "0"], ["--mid-frame"], ["--nskip", "0"], ["--fsubsample", "0", "2", "2"], ["-nth", "0"]),
    (["-io", "RAS"], ["-oo", "LPI"], ["-ic", "1", "2", "3"], ["-dic", "1", "0", "-2.5"], ["-oc", "3", "2", "1"], ["-iis", "1.25"]),
    (["-tr", "2000"], ["-te", "30"], ["-flip_angle", "0.5"], ["-sn", "someone"], ["-osc", "0.5"], ["--delete-cmds"]),
    (["-ii"], ["-oi"], ["-ti"], ["-im"], ["-om"], ["-is"], ["-os"]),
)  # fmt: skip


def cases() -> list:
    io = ["a.mgz", "out.mgz"]
    c = [
        Case([]),
        Case(["a.mgz"]),
        Case([*io, "x"]),
        Case([*io, "x", "y"]),
        Case(["-zzz", *io]),
        Case(["-u"]),
        Case(["--help"]),
    ]
    c += [
        Case(["--version"]),
        Case(["--all-info"]),
        Case(["-version2", *io]),
        Case(["", "out.mgz"]),
        Case(["--debug", *io]),
    ]
    # the numbers' and names' errors, one option of each rule
    for o in ("-r", "-f", "-tr", "-iid", "--like", "-odt", "--rescale", "-sc", "--nskip", "--statusfile", "--sdcmlist", "--in_nspmzeropad"):  # fmt: skip
        c += [
            Case([*io, o]),
            Case([*io, o, ""]),
            Case([*io, o, "x"]),
            Case([*io, o, "12x", "3", "4"]),
        ]
    for g in GROUPS:
        for o in g:
            c += [Case([*o, *io]), Case([*o, "b.mgz", "out.nii.gz"])]
    for t in (
        "-iis",
        "-ijs",
        "-iks",
        "-ois",
        "-ojs",
        "-oks",
        "-oni",
        "-onj",
        "-onk",
        "-ini",
        "-inj",
        "-ink",
    ):
        c += [Case([t, "3", *io]), Case([t, "0", *io]), Case([t, "-1", *io])]
    for t in ("-iid", "-ijd", "-ikd", "-oid", "-ojd", "-okd"):
        c += [
            Case([t, "0", "1", "0", *io]),
            Case([t, "3", "4", "0", *io]),
            Case([t, "0", "0", "0", *io]),
        ]
    for v in ("s.mgz", "i.mgz", "one.mgz", "nan.mgz", "n.nii.gz", "noorient.nii", "seg.mgz", "empty.mgz", "note.txt", "missing.mgz"):  # fmt: skip
        c += [
            Case([v, "out.mgz"]),
            Case([v, "out.img"]),
            Case(["-ii", "-is", "-im", "-ro", v]),
            Case(["-c", v, "out.nii"]),
        ]
    lab = ["seg.mgz", "out.mgz"]
    words = [
        ["-po", *io], ["-po", "-it", "mgh", "-r", "1", "2", "3", *io], ["-ro", *io], ["-ro", "-oi", "a.mgz"], ["-nw", "a.mgz"], ["-nw", "-oi", *io],
        ["--split", "a.mgz", "part.nii.gz"], ["--split", "a.mgz", "part"], ["a.mgz", "nofolder/out.mgz"], ["a.mgz", "out"], ["a.mgz", "out.zzz"],
        ["--ascii", "i.mgz", "out.txt"], ["--ascii+crsf", *io[:1], "out.txt"], ["--ascii-fcol", "a.mgz", "out.txt"],
        ["-it", "nii", "a.mgz", "out.mgz"], ["-it", "zzz", *io], ["-ot", "nii", "a.mgz", "out.x"], ["-ot", "zzz", *io], ["-tt", "zzz", *io], ["-tt", "mgh", "-rl", "b.mgz", *io],
        ["a.mgz@mgh", "out.mgz"], ["a.mgz#1", "out.mgz"], ["--no-strip-pound", "a.mgz#1", "out.mgz"],
        ["-il", "like8.mgz", *io], ["-il", "b.mgz", *io], ["-il", "missing.mgz", *io], ["--like", "missing.mgz", *io], ["-rl", "missing.mgz", *io],
        ["-at", "missing.lta", *io], ["-ait", "missing.lta", *io], ["-at", "bad.xfm", *io], ["-at", "note.txt", *io], ["-ait", "flat.lta", *io], ["-ait", "novg.lta", *io], ["-at", "novg.lta", *io],
        ["-at", "fsl.fslmat", *io], ["-at", "fsl.fslmat", "--like", "b.mgz", *io], ["-ait", "fsl.fslmat", "--like", "b.mgz", *io], ["-at", "r2r.lta", "--like", "b.mgz", *io], ["-at", "r2r.lta", "-oc", "1", "2", "3", *io], ["-at", "r2r.lta", "-rl", "b.mgz", *io],
        ["--devolvexfm", "nobody", "-at", "tal.xfm", *io], ["--autoalign", "aa.txt", *io], ["--autoalign", "note.txt", *io], ["--new-transform-fname", "other.xfm", *io], ["-so", *io],
        ["--ctab", "lut.txt", *lab], ["--ctab", "missing.txt", *lab], ["--ctab", "remove", *lab], ["--no-ctab", *lab],
        ["--left-right-swap-label", *lab], ["--left-right-swap-label-table", "swap_l.txt", "swap_r.txt", *lab], ["--left-right-mirror", "xx", *lab],
        ["--erode-seg", "1", *lab], ["--dil-seg", "1", *lab], ["--dil-seg", "1", "--dil-seg-mask", "mask.mgz", *lab], ["--dil-seg", "1", "--dil-seg-mask", "missing.mgz", *lab], ["-rt", "vote", "-vs", "2", "2", "2", *lab],
        ["--invert_contrast", "40", *io], ["-oval", "7", "-at", "r2r.lta", *io], ["-oval", "7", "-vs", "3", "3", "3", *io], ["--rescale-voxel", "2", "3", "4", *io], ["--rescale-voxel", "2", *io], ["--rescale-voxel", "x", "3", "4", *io],
        ["-f", "0", "2", *io], ["-f", "2", "1", "0", "1", *io], ["-f", "9", *io], ["--ndrop", "1", *io], ["--ndrop", "3", *io], ["--ndrop", "-1", *io], ["--nskip", "2", *io], ["--nskip", "3", *io], ["--fsubsample", "0", "0", "1", *io], ["--fsubsample", "1", "1", "-1", *io], ["-nth", "2", *io], ["-nth", "9", *io],
        ["-r4", "4", "1", "2", "3", *io], ["-r4", "1", "1", "2", "3", *io], ["-r", "1", "1", "2", *io], ["--reduce", "1", "one.mgz", "out.mgz"], ["--reduce", "2", "big.mgz", "out.mgz"],
        ["--antialias", "-vs", "3", "3", "3", "big.mgz", "out.mgz"], ["--antialias", *io], ["--antialias", "-vs", "3", "3", "3", "--fwhm", "2", *io], ["--fwhm", "4", "big.mgz", "out.mgz"],
        ["-c", "big.mgz", "out.mgz"], ["-c", "-ns", "1", "big.mgz", "out.mgz"], ["-c", "-rt", "cubic", "big.mgz", "out.mgz"], ["-cm", "s.mgz", "out.mgz"], ["-ds2", *io], ["-ds", "2", "2", "2", "-dsold", "2", "2", "2", *io],
        ["--slice-crop", "4", "1", *io], ["--slice-crop", "1", "40", *io], ["--force_ras_good", "noorient.nii", "out.mgz"], ["--force_ras_good", "-iid", "1", "0", "0", *io], ["-iid", "1", "0", "0", "noorient.nii", "out.mgz"],
        ["-io", "XYZ", *io], ["-oo", "RAR", *io], ["-ot", "gdf", *io], ["-gis", "", *io], ["-roi", *io], ["-zgez", *io], ["-fp", "-sp", "15", *io], ["-sp", "3", *io], ["--first-dicom", "f.txt", *io], ["-createBIDS", *io], ["--no-dcm2niix", "-createBIDS", *io],
        ["--in_stats_table", "t.dat", "out.mgz"], ["--in_stats_table", "t.csv", "out.mgz"], ["--in_stats_table", "t.tsv", "out.mgz"], ["--in_stats_table", "t.tac", "out.mgz"], ["--in_stats_table", "short.dat", "out.mgz"], ["--in_stats_table", "missing.dat", "out.mgz"],
        ["--out_stats_table", "a.mgz", "out.dat"], ["--out_stats_table", "--like", "t.dat", "a.mgz", "out.dat"], ["--out_stats_table", "--in_stats_table", "--like", "t.dat", "t.dat", "out.dat"],
        ["o1.otl", "out.mgz"], ["-ink", "3", "o1.otl", "out.mgz"], ["-il", "otl_like.mgz", "-cf", "lut.txt", "o1.otl", "out.mgz"], ["-il", "otl_like.mgz", "-cf", "lut.txt", "-fp", "-zo", "-nt", "o1.otl", "out.mgz"],
        ["-il", "otl_like.mgz", "-cf", "lut.txt", "-fp", "-sp", "14", "o1.otl", "out.mgz"], ["-il", "otl_like.mgz", "-cf", "missing.txt", "o1.otl", "out.mgz"],
    ]  # fmt: skip
    return c + [Case(w) for w in words]


def seeded(seed: int, n: int) -> list:
    rng = np.random.default_rng([seed, 77])
    out = []
    for _ in range(n):
        picks = rng.choice(len(GROUPS), int(rng.integers(2, 5)), replace=False)
        args = [w for g in picks for w in GROUPS[g][int(rng.integers(len(GROUPS[g])))]]
        src = ["a.mgz", "b.mgz", "s.mgz", "i.mgz", "n.nii.gz", "nan.mgz"][int(rng.integers(6))]
        dst = ["out.mgz", "out.mgh", "out.nii", "out.nii.gz", "out.img"][int(rng.integers(5))]
        out.append(Case([*args, src, dst]))
    return out


def one(
    i: int,
    case,
    src: Path,
    work: Path,
    env: dict,
    candidate: list[str],
    modes: tuple[str, ...],
    ctx,
) -> dict:
    if any(fc.DIAG_ARG.match(a) for a in case.args):
        raise SystemExit(f"case {i}: a diagnostic setting on the official program")
    got = {}
    for side in ("official", *modes):
        d = work / f"{i:04d}" / side
        before = fc.prepare(src, d, case)
        if side == "official":
            p = fc.oracle_cache.run(
                ["mri_convert", *case.args], env=env, cwd=d, outputs=[d], policy=POLICY, timeout=300,
                runner="fs-convert-prog", inputs=sorted(q for q in d.rglob("*") if q.is_file()),
            )  # fmt: skip
        else:
            p = subprocess.run(
                [*(w.replace("{mode}", side) for w in candidate), *case.args], env=env, cwd=d,
                capture_output=True, text=True, errors="surrogateescape", timeout=300, check=False,
            )  # fmt: skip
        port = side != "official"
        got[side] = (fc.status(p.returncode), fc.mask(p.stdout, port, d), fc.mask(p.stderr, port, d),
                     fc.written(d, before), fc.notices(p.stderr))  # fmt: skip
    oc, oo, oe, of, _ = got["official"]
    row = {"case": i, "args": case.args, "official_exit": oc}
    for side in modes:
        pc, po, pe, pf, said = got[side]
        diffs = [f"exit {pc} != {oc}"] if pc != oc else []
        diffs += [n for n, x, y in (("stdout", oo, po), ("stderr", oe, pe)) if x != y]
        if sorted(of) != sorted(pf):
            diffs.append(f"files {sorted(of)} != {sorted(pf)}")
        for name in sorted(set(of) & set(pf)):
            same = fc.fsfiles.compare(of[name], pf[name], ctx, name=Path(name).name)
            if not same.same:
                diffs.append(f"{name}: {same.verdict} {same.detail[:160]}")
        row[side] = {"exit": pc, "differ": diffs, "notices": said}
        if diffs:
            row[side]["tails"] = [oo[-200:], po[-200:], oe[-200:], pe[-200:]]
    shutil.rmtree(work / f"{i:04d}", ignore_errors=True)
    return row


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument(
        "--random", type=int, default=0, help="this many seeded calls of several options"
    )
    ap.add_argument("--candidate", required=True, help="the command line; {mode} is replaced")
    ap.add_argument("--only", help="comma-separated case numbers")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    os.environ.pop("FSLDIR", None)
    ws = fc.workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    root = ws / "oracles" / "inputs" / "fs-convert-prog"
    src = root / str(a.seed)
    if not (src / ".complete-v1").exists():
        shutil.rmtree(src, ignore_errors=True)
        make(src, np.random.default_rng(a.seed))
    work = root / f"work-{a.seed}"
    work.mkdir(parents=True, exist_ok=True)
    todo = list(enumerate(cases())) + [
        (1000 + i, c) for i, c in enumerate(seeded(a.seed, a.random))
    ]
    keep = {int(x) for x in a.only.split(",")} if a.only else None
    todo = [t for t in todo if keep is None or t[0] in keep]
    modes = ("reproduce", "fix")
    env, ctx, count, rows = fc.base_env(work), fc.fsfiles.Context(any_directory=True), Counter(), []
    with concurrent.futures.ThreadPoolExecutor(max(1, a.jobs)) as pool:
        futures = [
            pool.submit(one, i, c, src, work, env, a.candidate.split(), modes, ctx) for i, c in todo
        ]
        for f in concurrent.futures.as_completed(futures):
            row = f.result()
            rows.append(row)
            for m in modes:
                r = row[m]
                word = (
                    "same"
                    if not r["differ"]
                    else ("noted" if m == "fix" and r["notices"] else "DIFFERENT")
                )
                if r["differ"] and MEMORY & set(row[modes[0]]["notices"]):
                    word = "not compared (memory FreeSurfer does not own or never set)"
                if word == "DIFFERENT" and (row["official_exit"] or 0) >= 128 and r["notices"]:
                    word = "a clear error where FreeSurfer crashes"
                count[f"{m} {word}"] += 1
                if word == "DIFFERENT":
                    print(f"{row['case']:4d} {m} (exit {row['official_exit']}): {' '.join(row['args'])}\n"
                          f"     {r['differ']} {r['notices']}", flush=True)  # fmt: skip
    rows.sort(key=lambda r: r["case"])
    print(f"{len(rows)} cases:", ", ".join(f"{k} {v}" for k, v in sorted(count.items())))
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    return int(any("DIFFERENT" in k for k in count))


if __name__ == "__main__":
    raise SystemExit(main())
