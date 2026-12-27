# SPDX-License-Identifier: Apache-2.0
"""Parity of FreeSurfer 8.2.0's small programs of linear transforms (the clean rooms of crate larmorx-fs-volumes, written from
``specs/freesurfer-longitudinal.md`` §1 and §2 and ``specs/freesurfer-classic-small.md`` §1, §2 and §4) with the official programs, which are
run, never opened: ``mri_concatenate_lta``, ``mri_map_cpdat``, ``mri_matrix_multiply``, ``avi2talxfm`` and ``talairach_afd``.

Each line runs in a folder of small volumes, transform files and points made for it.
"""

from __future__ import annotations

import re
import shlex
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_lta_convert as lta
from larmorx_validation.parity import freesurfer_recorded_calls, freesurfer_small
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import Case, CheckList, Suite

SUITE = "freesurfer-small-transforms"
__all__ = ["PROGRAMS", "available", "suite"]
#: The defects by which FreeSurfer answers from memory that is not the file's.
MEMORY = (*lta.MEMORY, "FS-859", "FS-1168", "FS-2087")


def _home(line: str) -> str:
    """A line with FreeSurfer's folder, where the training set stands."""
    return f"FREESURFER_HOME={shlex.quote(freesurfer_env().get('FREESURFER_HOME', ''))} {line}"


# ---------------------------------------------------------------- mri_concatenate_lta

KINDS = ("ras", "vox", "tk", "phys", "fsl", "cor", "odd")
OTHERS = ("nosrc.lta", "nodst.lta", "voxno.lta", "two.lta", "sing.lta", "none.lta", "cut.lta", "damaged.lta", "line.lta", "empty.lta", "missing.lta", "dir.lta", "turn.fslmat", "good.dat", "short.dat", "plain.xfm", "named.xfm",
          "inv.xfm", "damaged.xfm", "wrong.xfm", "missing.xfm", "x.y", "other", "ax.mgz", "missing.m3z", "text.mgz", "a.nii.gz", "identity.nofile", "sub/identity.nofile")  # fmt: skip
CONCATENATE: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, missing values, names", [
        "", "-help", "-HELP x", "--help", "--version", "-version", "--version --version", "--version ras.lta vox.lta o.lta", "--all-info", "-", "--", "-x", "-x ras.lta vox.lta o.lta", "ras.lta", "ras.lta vox.lta", "ras.lta vox.lta o.lta x", "ras.lta -invert1 vox.lta o.lta", "ras.lta vox.lta o.lta -invert1",
        "--invert1 ras.lta vox.lta o.lta", "-INVERT1 ras.lta vox.lta o.lta", "'' ras.lta vox.lta", "-invert1", "-out_type", "-tal", "-tal ax.mgz", "-rmsdiff", "-rmsdiff 3", "-subject", "-invert2 -subject", "-tal missing.mgz ax.mgz ras.lta vox.lta o.lta", "-tal ax.mgz missing.mgz ras.lta vox.lta o.lta",
        "-tal text.mgz ax.mgz ras.lta vox.lta o.lta", "-tal ax.mgz cor.mgz", "-out_type x ras.lta vox.lta o.lta", "-out_type 1x ras.lta vox.lta o.lta", "-invert1 -help", "-subject -help ras.lta vox.lta o.lta",
    ]),
    "first": ("each kind of file as the first transform", [f"{o} {a} vox.lta o.lta".strip() for a in (*(f"{k}.lta" for k in KINDS), *OTHERS) for o in ("", "-invert1")]),
    "second": ("each kind of file as the second transform", [f"{o} vox.lta {b} o.lta".strip() for b in (*(f"{k}.lta" for k in KINDS), *OTHERS) for o in ("", "-invert2")]),
    "outputs": ("the types and files of the output", [
        *(f"-out_type {n} {a} {b} o.lta" for n in (0, 1, 2, 14, 15, 21, 7, -1) for a, b in (("ras.lta", "vox.lta"), ("vox.lta", "identity.nofile"))), *(f"{o} ras.lta vox.lta {out}" for o in ("", "-invertout", "-subject me") for out in ("o.xfm", "o.XFM", "o.dat", "o.fslmat", "o", "o.mgz", "none/o.lta", "none/o.xfm", "dir", "dir.xfm")),
        *(f"{o} {a} identity.nofile o.xfm".strip() for a in ("tk.lta", "fsl.lta", "ras.lta", "nosrc.lta", "voxno.lta", "phys.lta", "two.lta") for o in ("", "-invert1")), "-invertout vox.lta identity.nofile o.lta", "-invertout sing.lta vox.lta o.lta", "-invertout -out_type 1 ras.lta nodst.lta o.lta", "-out_type 1 -invertout nosrc.lta ras.lta o.lta",
        "-subject me vox.lta identity.nofile o.lta", "-subject subject-unknown ras.lta vox.lta o.lta", "-subject '' ras.lta vox.lta o.lta", "turn.fslmat plain.xfm o.lta", "identity.nofile identity.nofile o.lta", "-out_type 1 identity.nofile identity.nofile o.lta", "-out_type 1 nosrc.lta vox.lta o.lta", "nosrc.lta vox.lta o.xfm",
        f"-subject {'s' * 1100} ras.lta vox.lta o.lta", "ras.lta vox.lta ras.lta", "good.dat x.y o.lta", "-out_type 1 good.dat identity.nofile o.lta",
    ]),
    "talairach": ("an .xfm as the second transform, and the volumes it goes between", [
        *(f"{t} vox.lta {x} {o}".strip() for t in ("", "-tal ax.mgz cor.mgz", "-tal cor.mgz ax.mgz") for x in ("plain.xfm", "named.xfm", "inv.xfm", "damaged.xfm", "missing.xfm", "sing.xfm", "N.XFM", "lta.xfm") for o in ("o.lta", "o.xfm")),
        "-tal noras.mgz ob.mgz ras.lta plain.xfm o.lta", "-tal ax.mgz cor.mgz ras.lta vox.lta o.lta", "-tal ax.mgz cor.mgz plain.xfm ras.lta o.lta", "-tal ax.mgz cor.mgz -invert2 ras.lta plain.xfm o.lta", "-invert2 vox.lta missing.xfm o.lta", "USE_AVERAGE305=1 vox.lta plain.xfm o.lta", "-tal ax.mgz cor.mgz -invert1 -invertout vox.lta plain.xfm o.lta",
        "-tal ax.mgz ax.mgz -out_type 14 ras.lta named.xfm o.lta",
    ]),
    "distance": ("the distance between two transforms", [
        *(f"-rmsdiff {r} {f} {a} {b}" for r, f, a, b in ((70, "d.txt", "ras.lta", "vox.lta"), (70, "nofile", "ras.lta", "tk.lta"), (0, "d", "vox.lta", "vox.lta"), ("x", "nofile", "vox.lta", "ras.lta"), ("-3", "d", "vox.lta", "ras.lta"), ("1e3", "d", "fsl.lta", "good.dat"), ("nan", "d", "vox.lta", "ras.lta"), (70, "none/d", "ras.lta", "vox.lta"),
          (70, "dir", "ras.lta", "vox.lta"), (70, "d", "ras.lta", "identity.nofile"), (70, "d", "identity.nofile", "ras.lta"), (70, "d", "nosrc.lta", "ras.lta"), (70, "d", "ras.lta", "nodst.lta"), (70, "d", "ras.lta", "plain.xfm"), (70, "d", "sing.lta", "ras.lta"), (70, "d", "two.lta", "ras.lta"))),
        "-rmsdiff 70 d ras.lta", "-rmsdiff 70 d ras.lta vox.lta o.lta", "-rmsdiff 70 d -invert1 -invert2 ras.lta vox.lta", "-rmsdiff 70 d -tal ax.mgz cor.mgz ras.lta plain.xfm", "-rmsdiff 70 d -invertout -out_type 1 ras.lta vox.lta", "-rmsdiff 70 d ras.lta missing.lta",
    ]),
}  # fmt: skip


def fill_transforms(where: Path) -> None:
    lta.fill(where)
    text = (where / "plain.xfm").read_text()
    (where / "N.XFM").write_text(text)
    (where / "lta.xfm").write_text(lta.lta(lta.TURN, 0))
    (where / "dir.xfm").mkdir()


def drawn_matrix(rng: np.random.Generator) -> np.ndarray:
    m = np.eye(4)
    m[:3, :3] += rng.normal(0, rng.choice([0.01, 0.2, 1.0]), (3, 3))
    m[:3, 3] = rng.normal(0, 30, 3)
    return m


def draw_concatenate(rng: np.random.Generator, where: Path) -> str:
    """Two transforms of random numbers and kinds, and a call on them."""
    for name in ("r1.lta", "r2.lta"):
        valid = (int(rng.random() < 0.98), int(rng.random() < 0.98))
        kind = int(rng.choice([0, 1, 2, 14, 15], p=[0.5, 0.44, 0.02, 0.02, 0.02]))
        (where / name).write_text(lta.lta(drawn_matrix(rng), kind, valid=valid))
    words = [w for w, p in (("-invert1", 0.4), ("-invert2", 0.3), ("-invertout", 0.3), (f"-out_type {rng.choice([0, 1, 14, 15])}", 0.5), ("-subject x", 0.2)) if rng.random() < p]  # fmt: skip
    names = [str(rng.choice(["r1.lta", "r1.lta", "r1.lta", "r1.lta", "good.dat", "named.xfm"])), str(rng.choice(["r2.lta", "r2.lta", "r2.lta", "identity.nofile", "plain.xfm"]))]  # fmt: skip
    if names[1] == "plain.xfm" or rng.random() < 0.1:
        words.append("-tal ax.mgz ob.mgz")
    if rng.random() < 0.15:
        return " ".join([*words, f"-rmsdiff {rng.uniform(0, 90):.2f} d.txt", *names])
    return " ".join([*words, *names, str(rng.choice(["o.lta", "o.lta", "o.xfm"]))])


# ---------------------------------------------------------------- mri_map_cpdat

POINTS = "1.5 2 3\n-10 20.25 3e1\n0 0 0\ninfo\nnumpoints 3\nuseRealRAS {}\n"
ANY = "-in p0.dat -out o.dat"
MAP: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, unknown options, missing values, what is lacking", [
        "", "--help", "--help x", "-h x", "--version", "--version x", "--all-info", "x", "-in", "-in p0.dat", "-in p0.dat -out", "-in p0.dat -out o.dat", "-in p0.dat -out o.dat -lta", "-out o.dat", "-out o.dat -lta vox.lta", "-lta vox.lta -in p0.dat", "-slf list.txt", "-slf list.txt -out", "-foo x", "--Foo x", "---in x", "- x", "-- x", "-in -out o.dat -lta vox.lta",
        "-in p0.dat -out o.dat -tomni305", "x -in p0.dat -out o.dat -lta vox.lta", f"{ANY} -lta vox.lta x y", "--IN p0.dat --OUT o.dat --LTA vox.lta", f"{ANY} -lta vox.lta -in p1.dat", f"{ANY} '' x",
    ]),
    "points": ("files of points", [f"-in {q} -out o.dat -lta {t}" for q in ("p0.dat", "p1.dat", "p2.dat", "p-1.dat", "none.dat", "empty.dat", "missing.dat", "words.dat", "long.dat", "far.dat", "p.label", "bad.label", "dir") for t in ("vox.lta", "ras.lta")]),
    "transforms": ("each kind of transform", [f"-in {q} -out o.dat -lta {t}" for q in ("p0.dat", "p1.dat") for t in (*(f"{k}.lta" for k in KINDS), *(o for o in OTHERS if o != "text.mgz"))]),
    "subjects": ("a subject's transform to and from MNI305, and lists of subjects", [
        *(f"SUBJECTS_DIR=sd -in {q} -out o.dat {o} {s}" for q in ("p0.dat", "p1.dat") for o in ("-tomni305", "-frommni305") for s in ("bert", "ann", "nobody", "noxfm", "noorig", "singular")), "SUBJECTS_DIR=sd -in p0.dat -out o.dat -tomni305 bert -lta missing.lta", "SUBJECTS_DIR=sd -in p0.dat -out o.dat -tomni305 bert -frommni305 ann",
        "SUBJECTS_DIR=nowhere -in p0.dat -out o.dat -tomni305 bert", *(f"SUBJECTS_DIR=sd -slf {x} -out o.dat" for x in ("list.txt", "one.txt", "real.txt", "none.txt", "nobody.txt", "missing.txt", "noxfm.txt", "noorig.txt", "bad.txt", "dir")), "SUBJECTS_DIR=sd -slf list.txt -out none/o.dat", "SUBJECTS_DIR=sd -slf list.txt -out o.dat -in p0.dat -lta vox.lta",
        "SUBJECTS_DIR=nowhere -slf list.txt -out o.dat", "SUBJECTS_DIR=sd -slf list.txt -out o.dat -tomni305 bert", *(f"SUBJECTS_DIR=sd2 {x} -out o.dat" for x in ("-slf bert.txt", "-slf nobody.txt", "-in p0.dat -tomni305 bert", "-in p0.dat -frommni305 bert", "-in p0.dat -tomni305 noorig")), "-in p0.dat -out o.dat -tomni305 bert", "-slf bert.txt -out o.dat",
    ]),
    "outputs": ("files that cannot be written", [f"-in p0.dat -out {o} -lta vox.lta" for o in ("none/o.dat", "dir", "p0.dat", "o.label", "''")]),
}  # fmt: skip


def fill_points(where: Path) -> None:
    fill_transforms(where)
    for real in (0, 1, 2, -1):
        (where / f"p{real}.dat").write_text(POINTS.format(real))
    many = "".join(
        f"{x:.4f} {y:.4f} {z:.4f}\n" for x, y, z in np.random.default_rng(3).normal(0, 60, (400, 3))
    )
    label = "#!ascii label {}\n2\n0 1.5 2.25 -3 0.5\n4 10 -20 30 0\n"
    texts = {
        "none.dat": "info\nnumpoints 0\nuseRealRAS 0\n", "empty.dat": "", "words.dat": "a b c\n1 2\n1 2 3 4\n useRealRAS 1\n", "long.dat": many + "useRealRAS 1\n", "far.dat": "1e30 -1e38 1e39\nnan inf 0\nuseRealRAS 0\n",
        "p.label": label.format("  , from subject s vox2ras=TkReg"), "bad.label": "x\n", "list.txt": "bert nobody\n\n ann\tbert\n", "one.txt": "ann", "real.txt": "real\nbert\n", "none.txt": " \n", "nobody.txt": "nobody\n", "bert.txt": "bert\n", "noxfm.txt": "noxfm\n", "noorig.txt": "bert noorig\n", "bad.txt": "bad\n",
    }  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)
    volumes = lta.volumes(np.random.default_rng(8))
    for s, volume in (("fsaverage", "cor.mgz"), ("bert", "ax.mgz"), ("ann", "ob.mgz"), ("real", "diag.mgz"), ("noxfm", "ax.mgz"), ("noorig", ""), ("singular", "ax.mgz"), ("bad", "ax.mgz")):  # fmt: skip
        for d in ("mri/transforms", "tmp"):
            (where / "sd" / s / d).mkdir(parents=True)
        if volume:
            lta.mgh.write(where / "sd" / s / "mri/orig.mgz", volumes[volume])
        xfm = {"noxfm": "", "singular": "sing.xfm"}.get(s, "plain.xfm")
        if xfm and s != "fsaverage":
            (where / "sd" / s / "mri/transforms/talairach.xfm").write_text(
                (where / xfm).read_text()
            )
        real = {"real": 1, "bad": 3}.get(s, 0)
        (where / "sd" / s / "tmp/control.dat").write_text(POINTS.format(real) + "4 5 6.5\n")
    # (a folder of subjects without fsaverage)
    for s in ("bert", "noorig"):
        shutil.copytree(where / "sd" / s, where / "sd2" / s)


def draw_map(rng: np.random.Generator, where: Path) -> str:
    """Random points brought through a random transform."""
    points = rng.normal(0, rng.choice([1, 50, 1e4]), (int(rng.integers(1, 30)), 3))
    text = "".join(" ".join(f"{v:.{rng.integers(0, 7)}f}" for v in q) + "\n" for q in points)
    (where / "r.dat").write_text(text + f"useRealRAS {rng.integers(0, 2)}\n")
    (where / "r.lta").write_text(lta.lta(drawn_matrix(rng), int(rng.choice([0, 1, 14, 15]))))
    if rng.random() < 0.2:
        return f"SUBJECTS_DIR=sd -in r.dat -out o.dat {rng.choice(['-tomni305', '-frommni305'])} {rng.choice(['bert', 'ann'])}"
    return "-in r.dat -out o.dat -lta r.lta"


# ---------------------------------------------------------------- mri_matrix_multiply

TURN = "1 0.1 0 4\n0 1 0.05 5\n0 -0.02 1.1 6"
MATRICES = {
    "a.dat": f"bert\n1.25\n2.5\n0.15\n{TURN}\n0 0 0 1\nround\n", "b.reg": "sub-01\n1\n1.5\n0.1\n0.9 0 -0.1 1e1\n0 1.2 0 -20\n.1 0 +1.0 0x1p-2\n0 0 0 1\n", "c.xfm": f"MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n{TURN};\n",
    "d.xfm": "MNI\n  Linear_Transform = \nLinear_Transform = x\n1 2 3 4 5 6 7 8.5 9 10 11 12.25", "nolin.xfm": "MNI\nxx\n", "short.xfm": "Linear_Transform\n1 0.1 0 4\n0 1", "empty.xfm": "", "word.dat": "x", "empty.dat": "", "three.dat": f"s 1 1 1\n{TURN}\n", "wrong.dat": "s 1 1 1\n1 0 0 1\n0 x 1 3\n",
    "sing.dat": "s 1 1 1\n1 0 0 1\n1 0 0 1\n0 0.5 1 3\n0 0 0 1\n", "odd.dat": "s 1 1 1 1 0 0 1 0 1 0 2 0 0 1 3 0.5 0 0 2", "nan.dat": "s 1 1 1\n1 nan 0 1\ninf 1 0 0\n0 -inf 1 0\n0 0 0 1\n", "signs.dat": "s 1 1 1\n0.5 0.51 -0.5 7\n-0.51 0.2 -3 7\n1 -0.0 1e-9 7\n0 0 0 1\n",
    "f": f"{TURN}\n0 0 0 1\n", "g.txt": "0.5 0.51 -0.5 7 -0.51 0.2 -3 7 1 0 1 7 0 0 0 1", "short.txt": "1 2 3 4 5",
}  # fmt: skip
MULTIPLY: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: unknown words, what is lacking, missing files, names", [
        "", "x", "--help", "--version", "-im a.dat", "-om o.dat", "-im", "-om", "-im a.dat -om", "-im a.dat -om o.dat -im", "-iim a.dat -om o.dat -iim", "-im a.dat -om o.dat -s", "-s", "-im a.dat x --zz -om o.dat", "-IM a.dat -om o.dat", "-im none.dat -om o.dat", "-im none.xfm -om o.dat", "-im none.mat -om o.dat", "-fsl -im none -om o",
        "-im dat -om o.dat", "-im a.dat -om dat", "-im a.dat -om o.mat", "-im a.dat -om none/o.dat -om p.dat", "-im a.dat -om dir -om p.xfm", "-im dir.dat -om p.xfm", "-im dir -om p.xfm", "-im a.dat -om o.reg", "-im a.dat -om o.DAT", "-im a.dat -om .dat", "-im A.DAT -om o.dat", *(f"-im a.dat {' '.join(['-im b.reg'] * n)} -om o.dat" for n in (30, 99)),
    ]),
    "files": ("each kind of file, first, second and inverted", [f"{first} {o} {m} -om o.dat -om o.xfm" for m in (*(k for k in MATRICES if k[-4:] in (".dat", ".reg", ".xfm")), "four.mat", "five.mat", "small.mat", "large.mat", "wide.mat", "strings.mat") for first, o in (("", "-im"), ("", "-iim"), ("-im a.dat", "-im"), ("-im a.dat", "-iim"))]),
    "fsl": ("FSL's matrices", [f"-fsl {w}" for w in ("-im f -om o", "-iim f -om o", "-im f -im g.txt -om o -om p.dat", "-im g.txt -iim f -bin -om o", "-im short.txt -om o", "-im f -im short.txt -om o", "-im a.dat -om o", "-im four.mat -om o", "-bin -im g.txt -om o", "-s x -im f -om o.dat", "-im f -om none/o")]),
    "options": ("the options", [
        "-bin -im signs.dat -om o.dat", "-bin -im signs.dat -im b.reg -om o.xfm", "-bin -im nan.dat -om o.dat", "-s me -im a.dat -om o.dat", "-im a.dat -om o.dat -s you", "-s '' -im a.dat -om o.dat", "-s me -s you -im a.dat -im b.reg -om o.dat", "-s me -im c.xfm -om o.dat", "-im a.dat -om o.dat -fsl",
        "-im a.dat -im c.xfm -im b.reg -om o.dat", "-im c.xfm -im a.dat -om o.dat", "-im c.xfm -im c.xfm -im c.xfm -om o.xfm", "-im odd.dat -im c.xfm -om o.dat", "-iim c.xfm -im a.dat -om o.xfm", "-im b.reg -iim c.xfm -iim a.dat -om o.dat", "-im a.dat -om a.dat", "-im a.dat -im c.xfm -im small.mat -om o.dat",
    ]),
}  # fmt: skip


def fill_matrices(where: Path) -> None:
    import scipy.io

    for name, text in MATRICES.items():
        (where / name).write_text(text)
    m = np.array([[1, 0, 0, 3], [0, 1.5, 0.25, 4], [0.1, 0, 1, 5], [0, 0, 0, 1]])
    large = np.arange(25.0).reshape(5, 5)
    for name, a, form in (("four", m, "4"), ("five", m, "5"), ("small", m[:3, :3], "4"), ("large", large, "4"), ("wide", large[:2], "4"), ("strings", "text", "4")):  # fmt: skip
        scipy.io.savemat(where / f"{name}.mat", {"M": a}, format=form)
    for d in ("dir", "dir.dat"):
        (where / d).mkdir()


def number(rng: np.random.Generator, v: float) -> str:
    return str(rng.choice([f"{v:.6f}", f"{v:.15e}", f"{v:g}", f"{v:+.3f}", repr(float(v))]))


def text_of(rng: np.random.Generator, m: np.ndarray) -> str:
    return "\n".join(str(rng.choice([" ", "\t", "   "])).join(number(rng, v) for v in r) for r in m)


def draw_multiply(rng: np.random.Generator, where: Path) -> str:
    """Matrices of random numbers in random formats, and a call that multiplies them."""
    fsl = rng.random() < 0.25
    words = ["-fsl"] if fsl else []
    words += [w for w, p in (("-bin", 0.1), ("-s x", 0.2)) if rng.random() < p]
    for k in range(int(rng.integers(1, 5))):
        end = "txt" if fsl else str(rng.choice(["dat", "reg", "xfm"]))
        m = drawn_matrix(rng)
        text = {
            "txt": text_of(rng, m) + "\n",
            "xfm": f"MNI\nLinear_Transform =\n{text_of(rng, m[:3])};\n",
        }
        register = f"s{k}\n{text_of(rng, rng.uniform(0.1, 4, (3, 1)))}\n{text_of(rng, m)}\nround\n"
        (where / f"r{k}.{end}").write_text(text.get(end, register))
        words.append(f"{rng.choice(['-im', '-im', '-iim'])} r{k}.{end}")
    return " ".join(
        [*words, *(f"-om {o}" for o in ("o.dat", "o.xfm") if rng.random() < 0.8 or o == "o.xfm")]
    )


# ---------------------------------------------------------------- talairach_afd

TRAINING = ("TalairachingMean", "TalairachingCovariance", "TalairachingProbas")
AFD: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, help, unknown options, missing values, what is lacking", [
        "", "--help", "--HELP", "--usage", "-h", "-?", "-u", "-Tx 3", "-version", "--version", "--version -xfm t.xfm", "-x", "--foo", "-", "-xfm", "-subj", "-afd", "-T", "-threshold", "-T 0.5", "-T 0.5 -xfm", "x -xfm t.xfm", "-xfm t.xfm x", "-xfm missing.xfm", "-subj missing", "SUBJECTS_DIR=. -xfm missing.xfm", "SUBJECTS_DIR=sd -subj missing",
        "SUBJECTS_DIR=sd -subj one", "SUBJECTS_DIR=sd -xfm one/mri/transforms/talairach.xfm", "SUBJECTS_DIR=sd -subj broken", "-subj sd/one", "-subj sd/one/", "-subj ./sd/one -xfm far.xfm", "-xfm sd/one/mri/transforms/talairach.xfm", f"-xfm {'t' * 1100}.xfm", f"-xfm t.xfm -afd {'a' * 1100}",
    ]),
    "transforms": ("each kind of transform", [f"-xfm {t}" for t in ("t.xfm", "far.xfm", "empty.xfm", "wrong.xfm", *(f"{k}.lta" for k in KINDS), "none.lta", "two.lta", "sing.lta", "good.dat", "turn.fslmat", "identity.nofile", "missing.lta", "missing.dat", "dir.xfm", "a.m3z")]),
    "thresholds": ("the threshold", [f"{o} {v} -xfm {t}" for o, v in (("-T", 0.005), ("-t", 0.3), ("-THRESHOLD", 0.28172), ("-T", 1), ("-T", "x"), ("-T", "-1"), ("-T", "nan"), ("-T", "5e-1")) for t in ("t.xfm", "far.xfm")]),
    "training": ("training sets of the user's", [f"-xfm t.xfm -afd {d}" for d in ("copy", "few-mean", "few-cov", "few-prob", "more-mean", "more-cov", "more-prob", "no-mean", "no-cov", "no-prob", "no-count", "late-count", "header", "no-numbers", "zero-cov", "words", "flat", "none")]),
}  # fmt: skip


def fill_training(where: Path) -> None:
    fill_transforms(where)
    home = Path(freesurfer_env()["FREESURFER_HOME"]) / "fsafd"
    texts = {name: (home / f"{name}.adf").read_text() for name in TRAINING}
    mean, cov, prob = TRAINING
    sets: dict[str, dict[str, str | None]] = {
        "copy": {}, "few-mean": {mean: "1 2 3\n"}, "few-cov": {cov: "1 2\n"}, "few-prob": {prob: "# nrows 5\n1 2 3\n"}, "more-mean": {mean: texts[mean] + "1 2\n"}, "more-cov": {cov: texts[cov] + "1 2 3\n"}, "more-prob": {prob: "# nrows 3\n0.1 0.2 0.3 0.4 0.5\n"},
        "no-mean": {mean: None}, "no-cov": {cov: None}, "no-prob": {prob: None}, "no-count": {prob: "1 2 3\n"}, "late-count": {prob: "# a 9\n# nrowz 3\n0.1 0.2 0.3\n# z 4\n"}, "header": {mean: "1 2 3 # 4 5\n4 5 6 7 8 9\n"}, "no-numbers": {prob: "# nrows 0\n"}, "zero-cov": {cov: "0 " * 81},
        "words": {mean: "# a\n1.1 x 0 0 1.1 0 0 0 1.1"}, "flat": {prob: "# nrows 4\n1 1 -3 7\n"},
    }  # fmt: skip
    for name, changed in sets.items():
        (where / name).mkdir()
        for file, text in (texts | changed).items():
            if text is not None:
                (where / name / f"{file}.adf").write_text(text)
    head = "MNI Transform File\n% x\n\nTransform_Type = Linear;\nLinear_Transform =\n"
    near = head + "1.12 0.01 -0.05 1\n0.02 1.1 0.12 -30\n0.04 -0.15 1.15 4;\n"
    (where / "t.xfm").write_text(near)
    (where / "far.xfm").write_text(
        head + "2.12 0.01 -0.05 1\n0.02 0.3 0.12 -30\n0.04 -0.9 1.15 4;\n"
    )
    (where / "empty.xfm").write_text("")
    for s, text in (("one", near), ("broken", "x\n")):
        (where / f"sd/{s}/mri/transforms").mkdir(parents=True)
        (where / f"sd/{s}/mri/transforms/talairach.xfm").write_text(text)


def draw_afd(rng: np.random.Generator, where: Path) -> str:
    """A random transform, near the training set or not, and a threshold; a training set of random numbers now and then."""
    m = np.eye(4)
    far = rng.choice([0.03, 0.15, 0.4])
    m[:3, :3] = np.diag(rng.normal(1.1, far, 3)) + rng.normal(0, far, (3, 3))
    (where / "r.xfm").write_text(
        f"MNI Transform File\n\nTransform_Type = Linear;\nLinear_Transform =\n{text_of(rng, m[:3])};\n"
    )
    words = [f"-T {rng.uniform(0, 0.6):.4f}"] if rng.random() < 0.6 else []
    if rng.random() < 0.4:
        a = rng.normal(0, 0.3, (9, 12))
        n = int(rng.integers(1, 200))
        rows = {
            TRAINING[0]: text_of(rng, m[:3, :3] + rng.normal(0, 0.2, (3, 3))),
            TRAINING[1]: text_of(rng, a @ a.T),
            TRAINING[2]: f"# nrows {n}\n{text_of(rng, rng.random((n, 1)))}",
        }
        (where / "r").mkdir(exist_ok=True)
        for name, text in rows.items():
            (where / "r" / f"{name}.adf").write_text(text + "\n")
        words.append("-afd r")
    return " ".join([*words, "-xfm r.xfm"])


# ---------------------------------------------------------------- avi2talxfm

AVI: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line, and files that are not there or cannot be made", [
        "", "--help", "--version", "a b c", "a b c d e", "x.mgz ax.mgz v.txt o.xfm", "ax.mgz x.mgz v.txt o.xfm", "ax.mgz ob.mgz x.txt o.xfm", "x.mgz y.mgz x.txt o.xfm", "x.mgz y.mgz x.txt dir", "ax.mgz ob.mgz v.txt none/o.xfm", "ax.mgz ob.mgz v.txt dir", "ax.mgz ob.mgz dir o.xfm", "text.mgz ob.mgz v.txt o.xfm", "v.txt v.txt v.txt o.xfm", "-x ob.mgz v.txt o.xfm", "ax.mgz ob.mgz v.txt v.txt",
    ]),
    "matrices": ("volumes and matrices", [f"{a} {b} {v} o.xfm" for a, b in (("ax.mgz", "ob.mgz"), ("ob.mgz", "cor.mgz"), ("noras.mgz", "ax.mgz"), ("zero.mgz", "ax.mgz"), ("big.mgz", "fine.mgz")) for v in ("v.txt", "comments.txt", "sing.txt", "few.txt", "empty.txt", "nan.txt")]),
}  # fmt: skip


def fill_avi(where: Path) -> None:
    fill_transforms(where)
    rows = "1.1 0 0 2\n0 0.9 0.1 -1\n0 -0.1 1 0.5\n0 0 0 1\n"
    texts = {"v.txt": "#the matrix\n" + rows + "scale: 1.1\n", "comments.txt": f"# a\n{rows[:10]}2 # b\n{rows}", "sing.txt": "1 0 0 0\n" * 3 + "0 0 0 1\n", "few.txt": rows[:30], "empty.txt": "", "nan.txt": rows.replace("0.9", "nan")}  # fmt: skip
    for name, text in texts.items():
        (where / name).write_text(text)


def draw_avi(rng: np.random.Generator, where: Path) -> str:
    """Two volumes and a random matrix between them."""
    (where / "r.txt").write_text("# made\n" + text_of(rng, drawn_matrix(rng)) + "\n")
    for name in ("r1.mgz", "r2.mgz"):
        q, _ = np.linalg.qr(rng.normal(size=(3, 3)))
        made = lta.mgh.mgh(rng.integers(0, 9, rng.integers(1, 9, 3)), kind=0, axes=q, voxel=rng.uniform(0.5, 3, 3), centre=rng.normal(0, 40, 3))  # fmt: skip
        lta.mgh.write(where / name, made)
    return "r1.mgz r2.mgz r.txt o.xfm"


def temporary(text: str) -> str:
    """The name of the script's temporary folder hidden."""
    return re.sub(r"[^\s']*/tmp\.\w{6}", "TMP", text)


PROGRAMS: freesurfer_small.Programs = {
    "mri_concatenate_lta": Lines("mri_concatenate_lta", fill_transforms, CONCATENATE, {"smoke": (20, 1), "standard": (300, 2)}, draw_concatenate, {"memory": MEMORY}),
    "mri_map_cpdat": Lines("mri_map_cpdat", fill_points, MAP, {"smoke": (20, 1), "standard": (300, 2)}, draw_map, {"memory": MEMORY}),
    "mri_matrix_multiply": Lines("mri_matrix_multiply", fill_matrices, MULTIPLY, {"smoke": (20, 1), "standard": (300, 2)}, draw_multiply, {"memory": ("FS-1676", "FS-1677")}),
    "avi2talxfm": Lines("avi2talxfm", fill_avi, AVI, {"smoke": (20, 1), "standard": (300, 2)}, draw_avi, {"mask": temporary, "memory": ("FS-1676",)}),
    "talairach_afd": Lines("talairach_afd", fill_training, {k: (what, [_home(x) for x in lines]) for k, (what, lines) in AFD.items()}, {"smoke": (20, 1), "standard": (300, 2)}, lambda rng, where: _home(draw_afd(rng, where)), {"memory": (*MEMORY, "FS-1674")}),
}  # fmt: skip


def cases(tier: str) -> list[Case]:
    out = freesurfer_small.cases(PROGRAMS, tier)
    if tier != "smoke" and not available():
        # (recon-all's own calls)
        out += freesurfer_small.recorded("talairach_afd", freesurfer_recorded_calls.heads())
        out += freesurfer_small.recorded("mri_concatenate_lta", ["ds000114-sub-01-classic-base"])
    return out


def run_case(case: Case, checks: CheckList) -> None:
    freesurfer_small.run_case(PROGRAMS, case, checks)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer's small programs of linear transforms: the clean rooms",
        tool="larmorx freesurfer " + ", ".join(PROGRAMS) + " (the clean rooms, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's programs, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-longitudinal.md` and `specs/freesurfer-classic-small.md` and runs of FreeSurfer's programs.",
        highlights=lambda results: [
            f"**Compared:** {freesurfer_small.chosen(PROGRAMS)} chosen lines (every option, kind of file and failure) and seeded files with seeded calls: exit status, both streams and the files written.",
        ],
    )  # fmt: skip
