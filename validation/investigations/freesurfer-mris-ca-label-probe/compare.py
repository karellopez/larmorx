# SPDX-License-Identifier: Apache-2.0
"""mris_ca_label as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official
program, never reads it. The behaviour it checks is ``specs/mris_ca_label.md``'s.

Two subjects, each case in a folder of its own (``subj/surf``, ``subj/label``, ``subj/mri``):

- ``big``: the left hemisphere of a recorded head (``ds000005-sub-01-classic``: ``lh.smoothwm``,
  ``lh.sphere.reg``, ``lh.sulc``, ``aseg.presurf.mgz``, ``lh.cortex.label``) with the distribution's own
  atlases (one input and two), and copies of one atlas cut short or without its colour table;
- ``small``: a bumpy sphere of 2,562 vertices made here (``make_small``) with small atlases made here
  (``make_atlas``: one to three inputs, the priors on 642 nodes, the likelihoods on 162; labels
  without a likelihood, nodes with one label or none, singular and ill-conditioned covariances,
  neighbour priors of 0), so that every rule of the labelling is met in a second a run.

The official program runs by name, one thread, ``FS_DISABLE_LANG=1``, through the oracle-output cache;
the candidate in another folder, once per mode (``{mode}`` in its command line: ``reproduce``,
FreeSurfer's results, then ``fix``, the default). Compared: the exit status, both streams (the
candidate's ``larmorx:`` notice lines set apart) and every file the run leaves. Masked: the seconds the
classification took, the time stamp and the byte 0 FreeSurfer's error lines end with. No case gives the official program a diagnostic setting, nor ``-v`` a vertex above
0: its licence check then prints the licence file.

    python -P validation/investigations/freesurfer-mris-ca-label-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_ca_label' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

One line per case and mode: ``SAME``; ``FIXED`` (``fix`` only: different, with a notice); else
``DIFFERS``, each with what differs and the vertices whose annotation does. ``--random <n>`` adds ``n``
small atlases drawn at random. ``COMPARE-PASS`` or ``COMPARE-FAIL <n>``. Run it boxed.
"""

from __future__ import annotations

import argparse
import re
import shlex
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402
from larmorx_validation.freesurfer.files import same_result  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

TOOK = r"classification took \d+ minutes and \d+ seconds"
POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=(TOOK,))
RUN = "ds000005-sub-01-classic"
DK = "lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs"
D2009 = "lh.destrieux.simple.2009-07-29.gcs"
SULC1 = "lh_trans_toSulc.gcs"
S = ["-seed", "1234"]
POS = ["subj", "lh", "lh.sphere.reg"]
OUT = "subj/label/out.annot"
ASEG = ["-aseg", "subj/mri/aseg.presurf.mgz"]
CORTEX = ["-l", "subj/label/lh.cortex.label"]


def at(name: str) -> str:
    return f"@FS@/average/{name}"


BIG: list[tuple[str, list[str]]] = [
    ("recon", [*CORTEX, *ASEG, *S, *POS, at(DK), OUT]),
    ("plain", [*S, *POS, at(DK), OUT]),
    ("two-inputs", [*ASEG, *S, *POS, at(D2009), OUT]),
    ("two-inputs-normalized", [*CORTEX, *S, *POS, at(SULC1), OUT]),
    (
        "vertex0",
        [*S, "-v", "0", "-w", "4", "snap", *ASEG, *CORTEX, "-p", "p.mgz", *POS, at(DK), OUT],
    ),
    ("no-table", [*S, *POS, "noct.gcs", OUT]),
    ("no-table-aseg", [*ASEG, *S, *POS, "noct.gcs", OUT]),
    ("no-table-cortex", [*CORTEX, *S, *POS, "noct.gcs", OUT]),
    ("cut-classes", [*S, *POS, "cutclass.gcs", OUT]),
    ("cut-table", [*S, *POS, "cutct.gcs", OUT]),
]

SMALL: list[tuple[str, list[str]]] = [
    ("one", [*S, *POS, "a1.gcs", OUT]),
    ("all", [*CORTEX, *ASEG, *S, *POS, "a1.gcs", OUT]),
    ("two", [*CORTEX, *ASEG, *S, *POS, "a2.gcs", OUT]),
    ("three", [*CORTEX, *ASEG, *S, *POS, "a3.gcs", OUT]),
    ("four", [*S, *POS, "a4.gcs", OUT]),
    ("averages2", [*S, *POS, "avg2.gcs", OUT]),
    ("averages3", [*S, *POS, "avg3.gcs", OUT]),
    ("no-curvature-file", [*S, *POS, "nofile.gcs", OUT]),
    ("few-examples", [*S, *POS, "few.gcs", OUT]),
    ("medial-wall", [*CORTEX, *ASEG, *S, *POS, "wall.gcs", OUT]),
    ("sphere-of-another-size", [*S, "subj", "lh", "lh.other", "a1.gcs", OUT]),
    # the options
    ("seed2", ["-seed", "7", *POS, "a1.gcs", OUT]),
    ("vertex0", [*S, "-v", "0", *CORTEX, *ASEG, *POS, "a2.gcs", OUT]),
    ("vertex0-no-class", [*S, "-v", "0", *POS, "lack.gcs", OUT]),
    ("snapshots", [*S, "-w", "1", "snap", *POS, "a1.gcs", OUT]),
    ("snapshots-3", [*S, "-w", "-3", "snap", *POS, "a1.gcs", OUT]),
    ("snapshots0", [*S, "-w", "0", "snap", *POS, "a1.gcs", OUT]),
    ("probabilities", [*S, "-p", "p.mgz", *POS, "a2.gcs", OUT]),
    ("probabilities-nii", [*S, "-p", "p.nii.gz", *POS, "a1.gcs", OUT]),
    ("probabilities-nodir", [*S, "-p", "nodir/p.mgz", *POS, "a1.gcs", OUT]),
    ("filter0", [*S, "-f", "0", *POS, "a1.gcs", OUT]),
    ("filter3", [*S, "-F", "3", *POS, "a1.gcs", OUT]),
    ("filter-negative", [*S, "-f", "-2", *POS, "a1.gcs", OUT]),
    ("minarea0", [*S, "-minarea", "0", *POS, "a1.gcs", OUT]),
    ("minarea1", [*S, "-MINAREA", "1", *POS, "a1.gcs", OUT]),
    ("minarea-half", [*S, "-minarea", "0.5", *CORTEX, *POS, "a2.gcs", OUT]),
    ("minarea-bad", [*S, "-minarea", "1.5", *POS, "a1.gcs", OUT]),
    ("minarea-text", [*S, "-minarea", "x", *POS, "a1.gcs", OUT]),
    ("novar", [*S, "-novar", *CORTEX, *POS, "a2.gcs", OUT]),
    ("nbrs1", [*S, "-nbrs", "1", *POS, "a1.gcs", OUT]),
    ("nbrs3", [*S, "-nbrs", "3", *POS, "a1.gcs", OUT]),
    ("nbrs0", [*S, "-nbrs", "0", *POS, "a1.gcs", OUT]),
    ("orig", [*S, "-orig", "sphere.reg", *POS, "a1.gcs", OUT]),
    ("orig-missing", [*S, "-orig", "nosuch", *POS, "a1.gcs", OUT]),
    ("surf-dir", [*S, "-surf_dir", "label/../surf", *POS, "a1.gcs", OUT]),
    ("sdir", [*S, "-sdir", "@DIR@", *POS, "a1.gcs", OUT]),
    ("sdir-missing", [*S, "-sdir", "nosuch", *POS, "a1.gcs", OUT]),
    ("table", [*S, "-t", "@DIR@/names.txt", *POS, "a1.gcs", OUT]),
    ("table-missing", [*S, "-t", "nosuch.txt", *POS, "a1.gcs", OUT]),
    # an annotation that is read
    ("read", [*S, "-r", "given.annot", *POS, "a1.gcs", OUT]),
    ("read-path", [*S, "-r", "subj/label/lh.given.annot", *CORTEX, *POS, "a1.gcs", OUT]),
    ("read-long", [*S, "-r", "given.annot", "-long", "-w", "2", "snap", *POS, "a1.gcs", OUT]),
    ("read-missing", [*S, "-r", "subj/label/nosuch.annot", *POS, "a1.gcs", OUT]),
    ("read-probabilities", [*S, "-r", "given.annot", "-p", "p.mgz", *POS, "a1.gcs", OUT]),
    # the output's formats
    ("out-gii", [*S, *POS, "a1.gcs", "subj/label/out.annot.gii"]),
    ("out-mgz", [*S, *POS, "a1.gcs", "subj/label/out.mgz"]),
    ("out-relative", [*S, *POS, "a1.gcs", "out.annot"]),
    ("out-nodir", [*S, *POS, "a1.gcs", "nodir/out.annot"]),
    # what cannot be read
    ("no-atlas", [*S, *POS, "nosuch.gcs", OUT]),
    ("bad-magic", [*S, *POS, "badmagic.gcs", OUT]),
    ("no-sphere", [*S, "subj", "lh", "lh.nosuch", "a1.gcs", OUT]),
    ("no-hemisphere", [*S, "subj", "rh", "rh.sphere.reg", "a1.gcs", OUT]),
    ("no-aseg", ["-aseg", "nosuch.mgz", *POS, "a1.gcs", OUT]),
    ("no-label", ["-l", "nosuch.label", *POS, "a1.gcs", OUT]),
    # the most likely labels of an icosahedron
    ("ml-annot", ["-ml-annot", DK, "4", "./ml.annot"]),
    ("ml-annot-few", ["-ml-annot", DK, "4"]),
    ("ml-annot-order", ["-ml-annot", "nosuch.gcs", "9", "ml.annot"]),
    ("ml-annot-atlas", ["-ml-annot", "nosuch.gcs", "3", "ml.annot"]),
    ("ml-annot-text", ["-ml-annot", "nosuch.gcs", "x", "ml.annot"]),
    # the command line
    ("noargs", []),
    ("four-args", ["subj", "lh", "lh.sphere.reg", "a1.gcs"]),
    ("help", ["--help"]),
    ("help1", ["-help"]),
    ("usage", ["--usage"]),
    ("u", ["-u"]),
    ("version", ["--version"]),
    ("version-dash", ["-version"]),
    ("all-info", ["--all-info"]),
    ("version-and-more", ["--version", *S, *POS, "a1.gcs", OUT]),
    ("unknown", ["-zz", *POS, "a1.gcs", OUT]),
    ("question", ["-?", *POS]),
    ("dash", ["-", *POS]),
    ("norm", ["-norm", *POS, "a1.gcs", OUT]),
    ("sulc", ["-sulc", *POS, "a1.gcs", OUT]),
    ("a", ["-a", "3", *POS, "a1.gcs", OUT]),
    *[(f"last-{o}", [f"-{o}"]) for o in ("sdir", "aseg", "surf_dir", "minarea", "orig", "nbrs", "seed",
                                          "f", "l", "t", "v", "w", "r", "p")],
    ("last-w2", ["-w", "3"]),
]  # fmt: skip

NAMES = [
    "unknown",
    "corpuscallosum",
    "Medial_wall",
    "red",
    "green",
    "blue",
    "olive",
    "pink",
    "teal",
]
COLOURS = [(25, 5, 25), (120, 70, 50), (75, 75, 75), (200, 20, 20), (20, 200, 20), (20, 20, 200), (110, 120, 30),
           (220, 130, 150), (20, 120, 130)]  # fmt: skip


#: Cases whose messages hold what the official program's memory held (an atlas without its colour table
#: looked up, one cut inside it, an order that is not a number): their streams are not compared, nor their runs cached.
MEMORY = {"big-no-table-aseg", "big-cut-table", "small-ml-annot-text"}


def annotation(i: int) -> int:
    r, g, b = COLOURS[i]
    return r + (g << 8) + (b << 16)


def sphere_vertices(ws: Path, order: int) -> tuple[np.ndarray, np.ndarray]:
    """The distribution's icosahedron of an order: its unit vertices and its faces."""
    t = (ws / FS_HOME / f"lib/bem/ic{order}.tri").read_text(encoding="utf-8").split()
    n = int(t[0])
    v = np.array(t[1 : 1 + 4 * n], float).reshape(n, 4)[:, 1:]
    m = int(t[1 + 4 * n])
    f = np.array(t[2 + 4 * n : 2 + 4 * n + 4 * m], int).reshape(m, 4)[:, 1:] - 1
    return v / np.linalg.norm(v, axis=1)[:, None], f


def make_atlas(ws: Path, path: Path, seed: int, ninputs: int, *, names: list[int], navgs2: int = 0, navgs3: int = 0,
               flags: int = 0, few: bool = False, files: tuple[str, str] = ("sulc", "thickness"), table: bool = True,
               odd: float = 0.06) -> None:  # fmt: skip
    """A small atlas: the priors on order 3, the likelihoods on order 2; each label has a centre, and its
    priors fall with the distance from it. ``odd``: the share of nodes with something unusual."""
    rng = np.random.default_rng([seed, ninputs])
    prior_xyz, _ = sphere_vertices(ws, 3)
    class_xyz, _ = sphere_vertices(ws, 2)
    centres = rng.normal(size=(3 * len(names), 3))
    centres /= np.linalg.norm(centres, axis=1)[:, None]
    of = [names[k % len(names)] for k in range(len(centres))]
    i4 = lambda *v: struct.pack(f">{len(v)}i", *v)  # noqa: E731
    f4 = lambda v: struct.pack(">f", v)  # noqa: E731

    def near(p: np.ndarray, k: int) -> list[int]:
        order = np.argsort(-(centres @ p), kind="stable")
        return list(dict.fromkeys(of[j] for j in order[: k + 2]))[:k]

    out = [i4(struct.unpack(">i", b"\xab\xab\xcd\xcd")[0], ninputs, 2, 3)]
    for k in range(ninputs):
        name = (["mean_curvature", *files, "extra"][k] + "\0").encode()
        out.append(i4(0 if k == 0 else 1, len(name)) + name + i4([2, navgs2, navgs3, 0][k], flags))
    matrix = lambda m: (  # noqa: E731
        f"1 {m.shape[0]} {m.shape[1]}\n"
        + "".join("".join(f"{x:+f}  " for x in r) + "\n" for r in m)
    ).encode()
    for p in class_xyz:
        labels = near(p, 4)
        if rng.random() < odd:
            labels = labels[1:]  # a prior's label without its likelihood
        out.append(i4(len(labels), 40))
        for lab in labels:
            n = int(rng.integers(0, 4)) if few or rng.random() < 0.2 else int(rng.integers(20, 90))
            mean = rng.normal(scale=0.12, size=(ninputs, 1)) + 0.02 * (lab - 4)
            a = rng.normal(scale=0.2, size=(ninputs, ninputs))
            cov = a @ a.T + np.eye(ninputs) * 0.01
            if rng.random() < odd:
                cov = np.zeros_like(cov) if rng.random() < 0.5 else np.full_like(cov, 0.04)
            out.append(i4(annotation(lab), n) + matrix(mean) + matrix(cov))
    for p in prior_xyz:
        labels = near(p, int(rng.integers(1, 5)))
        if rng.random() < odd / 3:
            labels = []
        w = rng.random(len(labels)) + 0.05
        w /= w.sum() or 1
        out.append(i4(len(labels), 40))
        for lab, prior in zip(labels, w, strict=True):
            out.append(i4(annotation(lab)) + f4(prior))
            for d in range(4):
                about = near(p, 4) if d % 2 == 0 else []
                about = [x for x in about if rng.random() < 0.9]
                q = rng.random(len(about)) + 0.01
                q /= q.sum() or 1
                out.append(i4(6 * len(about), len(about)))
                for x, y in zip(about, q, strict=True):
                    out.append(i4(annotation(x)) + f4(0.0 if rng.random() < odd else y))
    if table:
        text = lambda s: i4(len(s) + 1) + s.encode() + b"\0"  # noqa: E731
        out.append(i4(1, -2, len(NAMES)) + text("made.ctab") + i4(len(NAMES)))
        for k, (n, c) in enumerate(zip(NAMES, COLOURS, strict=True)):
            out.append(i4(k) + text(n) + i4(*c, 0))
    path.write_bytes(b"".join(out))


def make_small(ws: Path, d: Path) -> None:
    """The small subject and its atlases, in ``d``."""
    for s in ("surf", "label", "mri"):
        (d / "subj" / s).mkdir(parents=True)
    v, f = sphere_vertices(ws, 4)
    k = np.array([[3, 1, 2], [-2, 4, 1], [1, -3, 4], [5, 2, -3]], float)
    bump = np.sin(v @ k.T * 2.0).sum(axis=1)
    info = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz",
            "volume": np.array([64, 64, 64]), "voxelsize": np.array([2.0, 2.0, 2.0]),
            "xras": np.array([-1.0, 0, 0]), "yras": np.array([0, 0, -1.0]), "zras": np.array([0, 1.0, 0]),
            "cras": np.array([0.0, 0, 0])}  # fmt: skip
    save = lambda name, xyz: nb.freesurfer.write_geometry(  # noqa: E731
        d / "subj/surf" / name, xyz, f, create_stamp="made", volume_info=info
    )
    save("lh.smoothwm", v * (44 + 3.0 * bump)[:, None])
    turn = np.linalg.qr(np.eye(3) + 0.1 * np.array([[0, 1, -2], [-1, 0, 1], [2, -1, 0]], float))[0]
    turn *= np.sign(np.diag(turn))
    save("lh.sphere.reg", v @ turn.T * 100)
    big, g = sphere_vertices(ws, 3)
    nb.freesurfer.write_geometry(
        d / "subj/surf/lh.other", big * 100, g, create_stamp="made", volume_info=info
    )
    for name, s in (
        ("lh.sulc", np.cos(v @ k.T).sum(axis=1)),
        ("lh.thickness", 2.5 + np.sin(v @ k.T).sum(axis=1)),
    ):
        nb.freesurfer.write_morph_data(d / "subj/surf" / name, s.astype(np.float32), fnum=len(f))
    aseg = np.zeros((64, 64, 64), np.uint8)
    aseg[20:44, 30:34, 10:20] = 253  # the corpus callosum
    aseg[8:16, 20:40, 20:40] = 4  # a ventricle
    aseg[40:58, 40:58, 40:58] = 10  # the thalamus
    aseg[44:60, 10:30, 10:30] = 50  # a caudate
    affine = np.array([[-2.0, 0, 0, 64], [0, 0, 2.0, -64], [0, -2.0, 0, 64], [0, 0, 0, 1]])
    nb.save(nb.MGHImage(aseg, affine), d / "subj/mri/aseg.presurf.mgz")
    inside = np.flatnonzero(v[:, 0] > -0.6)
    lines = [f"{i} {v[i, 0]:.3f} {v[i, 1]:.3f} {v[i, 2]:.3f} 0.0" for i in inside]
    (d / "subj/label/lh.cortex.label").write_text(
        f"#!ascii label  , from subject subj vox2ras=TkReg\n{len(inside)}\n"
        + "\n".join(lines)
        + "\n",
        encoding="utf-8",
    )
    lab = np.where(v[:, 2] > 0.2, 3, np.where(v[:, 1] > 0, 4, 1))
    rng = np.random.default_rng(5)
    lab[rng.integers(len(v), size=150)] = 6
    with (d / "subj/label/lh.given.annot").open("wb") as fp:
        pairs = np.stack([np.arange(len(v)), [annotation(i) for i in lab]], axis=1).astype(">i4")
        fp.write(struct.pack(">i", len(v)) + pairs.tobytes())
    (d / "names.txt").write_text(
        "".join(f"{i} name{i} {r} {g} {b} 0\n" for i, (r, g, b) in enumerate(COLOURS)),
        encoding="utf-8",
    )
    usual = [0, 1, 3, 4, 5, 6, 7, 8]
    make_atlas(ws, d / "a1.gcs", 1, 1, names=usual)
    make_atlas(ws, d / "a2.gcs", 2, 2, names=usual)
    make_atlas(ws, d / "a3.gcs", 3, 3, names=usual, flags=1)
    make_atlas(ws, d / "a4.gcs", 4, 4, names=usual)
    make_atlas(ws, d / "avg2.gcs", 5, 2, names=usual, navgs2=3)
    make_atlas(ws, d / "avg3.gcs", 6, 3, names=usual, navgs3=2)
    make_atlas(ws, d / "nofile.gcs", 7, 2, names=usual, files=("nosuch", "x"))
    make_atlas(ws, d / "few.gcs", 8, 2, names=usual, few=True)
    make_atlas(ws, d / "lack.gcs", 10, 1, names=usual, odd=1.0)
    make_atlas(ws, d / "wall.gcs", 9, 1, names=[2, 3, 4, 5])
    (d / "badmagic.gcs").write_bytes(b"\1\2\3\4" + (d / "a1.gcs").read_bytes()[4:])


def make_big(ws: Path, d: Path) -> None:
    """The recorded head's files and the damaged atlases, in ``d``."""
    src = ws / "oracles/freesurfer-8.2.0/runs" / RUN / "subjects/sub-01"
    for f in ("surf/lh.smoothwm", "surf/lh.sphere.reg", "surf/lh.sulc", "mri/aseg.presurf.mgz", "label/lh.cortex.label",
              "mri/transforms/talairach.xfm"):  # fmt: skip
        (d / "subj" / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / f, d / "subj" / f)
    b = (ws / FS_HOME / "average" / DK).read_bytes()
    table = b.rfind(b"\0\0\0\1\xff\xff\xff\xfe")
    (d / "noct.gcs").write_bytes(b[:table])
    (d / "cutct.gcs").write_bytes(b[: table + 300])
    (d / "cutclass.gcs").write_bytes(b[:200000])


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def mask(text: str) -> str:
    return re.sub(r"TimeStamp: \S+", "TimeStamp: T", re.sub(TOOK, "classification took T", text))


def split_notices(text: str) -> tuple[str, list[str]]:
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        (notes if ln.startswith("larmorx: ") else keep).append(ln)
    ids = [m.group(1) for n in notes if (m := re.search(r"defect ([A-Z]+-\d+)", n))]
    return "".join(keep), sorted(set(ids)) + [n.strip() for n in notes if "defect " not in n]


def files_of(d: Path, given: set[str]) -> dict[str, Path]:
    return {
        str(p.relative_to(d)): p
        for p in sorted(d.rglob("*"))
        if p.is_file() and str(p.relative_to(d)) not in given
    }


def vertices(a: Path, b: Path) -> str:
    """How many vertices two annotation files label differently."""
    try:
        x, y = (np.frombuffer(p.read_bytes(), ">i4", offset=4) for p in (a, b))
        n = struct.unpack(">i", a.read_bytes()[:4])[0]
        return f"{int((x[1 : 2 * n : 2] != y[1 : 2 * n : 2]).sum())} of {n} vertices"
    except Exception:
        return "no annotation"


def random_words(rng: np.random.Generator) -> list[str]:
    """A call at random with the atlas ``random.gcs``."""
    return [*(CORTEX if rng.random() < 0.6 else []), *(ASEG if rng.random() < 0.6 else []),
            *(["-novar"] if rng.random() < 0.1 else []), "-minarea", f"{rng.choice([0.02, 0.1, 0.3, 0.7])}",
            "-seed", str(int(rng.integers(1, 99999))), "-p", "p.mgz", *POS, "random.gcs", OUT]  # fmt: skip


def random_atlas(ws: Path, path: Path, seed: int) -> None:
    """A small atlas at random: its labels, inputs, flags, and what is odd in it."""
    rng = np.random.default_rng([seed, 1])
    labs = sorted(rng.choice(9, size=int(rng.integers(3, 10)), replace=False).tolist())
    make_atlas(ws, path, seed, int(rng.integers(1, 4)), names=labs, few=rng.random() < 0.15,
               flags=int(rng.random() < 0.3), odd=float(rng.choice([0.0, 0.05, 0.3])))  # fmt: skip


def drawn(rng: np.random.Generator) -> Case:
    """A call at random with an atlas drawn for it, for random testing (``docs/validation/difftest.md``)."""
    words = random_words(rng)
    seed = int(rng.integers(2**31))

    def prepare(d: Path) -> None:
        random_atlas(blackbox.workspace(), d / "random.gcs", seed)

    return Case("", words, prepare=prepare)


PROBE = Probe(
    program="mris_ca_label",
    cases=lambda n, seed: [blackbox.random_case(PROBE, k) for k in range(seed, seed + n)],
    inputs={"small": lambda ws, d: make_small(ws, d)},
    volatile=(TOOK,),
    mask=mask,
    refused=("-v",),
    what_differs=lambda name, a, b: vertices(a, b) if name.endswith(".annot") else None,
    drawn=drawn,
)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="")
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--random", type=int, default=0)
    ap.add_argument("--seed", type=int, default=100)
    ap.add_argument("--no-big", action="store_true")
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")
    root = ws / "oracles/inputs/fs-ca-label/cases"
    if root.exists():
        shutil.rmtree(root)
    make_small(ws, root / "small")
    if not a.no_big:
        make_big(ws, root / "big")
    only, modes = set(filter(None, a.only.split(","))), a.modes.split(",")
    cases = [(f"small-{n}", w, "small", None) for n, w in SMALL]
    if not a.no_big:
        cases += [(f"big-{n}", w, "big", None) for n, w in BIG]
    for k in range(a.random):
        seed = a.seed + k
        cases.append((f"random-{seed}", random_words(np.random.default_rng(seed)), "small", seed))
    bad = 0
    for name, words, inputs, seed in cases:
        if only and name not in only:
            continue
        got = {}
        for side in ("fs", *modes):
            d = root / f"{name}-{side}"
            shutil.copytree(root / inputs, d, copy_function=lambda s, t: Path(t).hardlink_to(s))
            if seed is not None:
                random_atlas(ws, d / "random.gcs", seed)
            given = {str(p.relative_to(d)) for p in d.rglob("*") if p.is_file()}
            args = [w.replace("@FS@", str(fs)).replace("@DIR@", str(d)) for w in words]
            if side == "fs":
                low = [x.lower() for x in args]
                if any(
                    x == "-v" and i + 1 < len(args) and int(args[i + 1]) > 0
                    for i, x in enumerate(low)
                ):
                    raise SystemExit("-v above 0 prints the licence file")
                p = oracle_cache.run(["mris_ca_label", *args], env=dict(env), cwd=d, outputs=[d],
                                     policy=POLICY.but_never("prints memory contents" if name in MEMORY else ""),
                                     timeout=1800, runner="mris-ca-label-probe",
                                     inputs=sorted(q for q in d.rglob("*") if q.is_file()))  # fmt: skip
            else:
                p = subprocess.run([*shlex.split(a.candidate.replace("{mode}", side)), *args], env=dict(env), cwd=d,
                                   capture_output=True, text=True, errors="replace", timeout=1800)  # fmt: skip
            out, err = (t.replace(str(d), "@DIR@") for t in (p.stdout, p.stderr))
            err, notes = split_notices(err)
            err = err.replace("\0", "")
            got[side] = (
                status(p.returncode),
                mask(out),
                err,
                notes,
                files_of(d, given),
            )
        rc0, o0, e0, _, f0 = got["fs"]
        for mode in modes:
            rc1, o1, e1, notes, f1 = got[mode]
            diffs = [] if rc0 == rc1 else [f"exit {rc0} vs {rc1}"]
            for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
                if x != y and not (mode == "reproduce" and name in MEMORY):
                    xl, yl = x.splitlines(), y.splitlines()
                    n = next(
                        (i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                        min(len(xl), len(yl)),
                    )
                    diffs.append(f"{tag} line {n}: {xl[n : n + 1]} vs {yl[n : n + 1]}"[:260])
            if set(f0) != set(f1):
                diffs.append(f"files {sorted(f0)} vs {sorted(f1)}")
            for k in sorted(set(f0) & set(f1)):
                same, why = same_result(f0[k], f1[k])
                if not same:
                    diffs.append(
                        f"{k}: " + (vertices(f0[k], f1[k]) if k.endswith(".annot") else why)
                    )
            verdict = "SAME" if not diffs else "FIXED" if mode == "fix" and notes else "DIFFERS"
            bad += verdict == "DIFFERS"
            tail = f"exit {rc0}, {len(f0)} files; notices {notes}"
            print(
                f"{name} [{mode}]: {verdict} ({tail})" + (f": {'; '.join(diffs)}" if diffs else ""),
                flush=True,
            )
        for side in ("fs", *modes):
            shutil.rmtree(root / f"{name}-{side}")
    shutil.rmtree(root)
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
