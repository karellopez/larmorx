# SPDX-License-Identifier: Apache-2.0
"""mris_expand as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official program,
never reads it. The behaviour it checks is ``specs/mris_expand.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

The inputs of a case (each in a folder of its own):

- ``small``: a bumpy ball of 2,562 vertices with a white and a pial surface (a cap where the two are the
  same), a sphere whose vertices are a little displaced, thickness, both hemispheres; a ball with a narrow
  groove, whose walls meet when it is expanded; the same without volume information; labels, maps of shares,
  a volume; ``--random <n>`` adds ``n`` calls drawn at random;
- ``big``: a recorded head (``ds000005-sub-01-classic``, left hemisphere) with sMRIPrep's call (some 15
  minutes of the official program).

    python -P validation/investigations/freesurfer-mris-expand-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_expand' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

The time it prints, the peak memory and the address of a map in memory are masked. ``-tmap random`` draws from a
seed of the clock: its numbers are checked by ``seeded.py`` beside this file, here only its messages.
The official program is never given ``-W`` (a diagnostic setting), nor ``-V`` above 0. Run it boxed.
"""

from __future__ import annotations

import re
import shutil
import sys
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import RUNS, Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

RUN = "ds000005-sub-01-classic"

#: The volume info of the made surfaces (their anatomical volume).
INFO = {"head": np.array([2, 0, 20], np.int32), "valid": "1  # volume info valid", "filename": "made.mgz",
        "volume": np.array([64, 64, 64]), "voxelsize": np.array([3.0, 3.0, 3.0]), "xras": np.array([-1.0, 0, 0]),
        "yras": np.array([0, 0, -1.0]), "zras": np.array([0, 1.0, 0]), "cras": np.array([1.0, -2.0, 3.0])}  # fmt: skip

T = ["-thickness"]
#: Fewer rounds of averages: a third of the time.
Q = ["-thickness", "-navgs", "2", "0"]


def by(*words: str, surf: str = "lh.white", mm: str = "0.5", out: str = "lh.out") -> list[str]:
    """A call: the options, the surface, the distance or share, the output."""
    return [*words, surf, mm, out]


SMALL: list[tuple[str, list[str]]] = [
    # sMRIPrep's call
    ("smriprep", by(*T, out="lh.midthickness")),
    ("smriprep-rh", by(*T, surf="rh.white", out="rh.midthickness")),
    ("smriprep-path", by(*T, surf="@DIR@/lh.white", out="@DIR@/sub/lh.midthickness")),
    # the share and the distance
    ("share-1", by(*Q, mm="1")),
    ("share-0", by(*Q, mm="0")),
    ("share-minus", by(*Q, mm="-0.3")),
    ("share-2", by(*Q, mm="2")),
    ("mm", by(mm="1")),
    ("mm-minus", by(mm="-1.5")),
    ("mm-0", by(mm="0")),
    ("mm-text", by(mm="x")),
    ("mm-rh", by(surf="rh.white", mm="0.8", out="rh.out")),
    ("groove", by(surf="lh.groove", mm="2.5")),
    ("groove-far", by(surf="lh.groove", mm="6")),
    ("groove-in", by(surf="lh.groove", mm="-3")),
    ("sheets", by(surf="lh.sheets", mm="2")),
    ("sheets-spring", by("-navgs", "4", "1", "-s", "0.3", surf="lh.sheets", mm="1.5")),
    ("no-info", by(surf="lh.bare", mm="0.6")),
    ("no-info-share", by("-thickness", "-navgs", "2", "0", "-pial", "lh.barepial", surf="lh.bare")),
    ("folder", by(*Q, surf="sub/lh.white", out="sub/lh.out")),
    # the names of the files beside the surface
    ("thickness-name", by(*Q, "-thickness_name", "thin")),
    ("thickness-missing", by(*Q, "-thickness_name", "nosuch")),
    ("thickness-short", by(*Q, "-thickness_name", "short")),
    ("pial-name", by(*Q, "-pial", "outer")),
    ("pial-missing", by(*Q, "-pial", "nosuch")),
    ("pial-other", by(*Q, "-pial", "lh.groove")),
    ("sphere-missing", by(*Q, surf="alone/lh.white")),
    ("surface-missing", by(surf="lh.nosuch")),
    ("surface-volume", by(surf="map.mgz")),
    ("orig", by("-o", "outer", "-s", "0.2", "-navgs", "8", "2", mm="1")),
    ("orig-angle", by("-orig", "outer", "-angle", "0.1", mm="0.5")),
    ("orig-missing", by("-o", "nosuch", mm="0.5")),
    # the averages and the steps
    ("navgs", by(*T, "-navgs", "4", "1")),
    ("navgs-mm", by("-navgs", "8", "3", mm="1")),
    ("navgs-one", by("-navgs", "1", "1", mm="1")),
    ("navgs-large", by("-navgs", "100", "20", mm="1")),
    ("navgs-fraction", by("-navgs", "4.9", "0.9", mm="1")),
    ("navgs-0", by("-navgs", "0", "0", mm="1")),
    ("navgs-0-share", by(*T, "-navgs", "0", "0")),
    ("navgs-less", by("-navgs", "2", "8", mm="1")),
    ("navgs-minus", by("-navgs", "4", "-1", mm="1")),
    ("dt", by("-t", "0.5", mm="1")),
    ("dt-share", by(*Q, "-t", "1")),
    ("dt-large", by("-t", "5", mm="1")),
    ("dt-0", by("-t", "0", mm="1")),
    ("nbrs-1", by("-nbrs", "1", *Q)),
    ("nbrs-3", by("-nbrs", "3", *Q)),
    ("nbrs-1-mm", by("-nbrs", "1", mm="1")),
    ("nbrs-3-curv", by("-nbrs", "3", "-curv", "0.5", mm="1")),
    ("smooth", by("-a", "5", mm="1")),
    ("smooth-share", by(*Q, "-a", "3")),
    # the weights
    ("spring", by("-s", "0.5", "-navgs", "16", "4", mm="1")),
    ("spring-unused", by("-s", "0.5", mm="1")),
    ("convex", by("-convex", "0.5", mm="1")),
    ("norm", by("-norm", "0.5", surf="lh.groove", mm="2.5")),
    ("norm-sheets", by("-norm", "1", surf="lh.sheets", mm="2")),
    ("max-spring", by("-max_spring", "0.2", mm="1")),
    ("curv", by("-curv", "1", mm="1")),
    ("curv-share", by(*Q, "-curv", "0.3")),
    ("location", by("-location", "0.4", mm="1")),
    ("location-share", by(*Q, "-location", "0.4")),
    ("location-0", by("-location", "0", *Q)),
    ("nspring", by("-nspring", "0.4", mm="1")),
    ("tspring", by("-tspring", "0.4", mm="1")),
    ("spring-norm", by("-spring_norm", "0.4", mm="1")),
    ("angle", by("-angle", "0.2", mm="1")),
    ("pangle", by("-pangle", "0.2", mm="0.5")),
    ("angle-pangle", by("-angle", "0.2", "-pangle", "0.3", mm="0.5")),
    ("nltspring", by("-nltspring", "0.5", mm="0.5")),
    ("repulse", by("-r", "3", mm="0.5")),
    ("repulse-0", by("-r", "0", mm="0.5")),
    ("surf-repulse", by("-surf_repulse", "3", mm="0.5")),
    ("all-weights", by("-convex", "0.1", "-curv", "0.2", "-nspring", "0.1", "-tspring", "0.2", "-spring_norm", "0.1", "-angle", "0.05",
                       "-max_spring", "0.05", "-norm", "0.2", "-s", "0.2", "-navgs", "4", "1", surf="lh.groove", mm="2")),
    ("all-weights-share", by(*Q, "-convex", "0.1", "-curv", "0.2", "-nspring", "0.1", "-tspring", "0.2", "-angle", "0.05")),
    ("weights-text", by("-convex", "x", "-norm", "y", "-max_spring", "z", "-curv", "w", mm="0.5")),
    # the label
    ("label", by("-label", "part.label", mm="1")),
    ("label-share", by(*Q, "-label", "part.label")),
    ("label-curv", by("-label", "part.label", "-curv", "0.5", mm="1")),
    ("label-all", by("-label", "all.label", mm="0.5")),
    ("label-empty", by("-label", "none.label", mm="0.5")),
    ("label-empty-share", by(*Q, "-label", "none.label")),
    ("label-missing", by("-label", "nosuch.label", mm="1")),
    # the map of shares
    ("tmap", by("-tmap", "map.mgz")),
    ("tmap-navgs", by("-tmap", "map.mgz", "-navgs", "2", "0", mm="0.8")),
    ("tmap-mgh", by("-tmap", "map.mgh", "-navgs", "2", "0")),
    ("tmap-nifti", by("-tmap", "map.nii.gz", "-navgs", "2", "0")),
    ("tmap-bytes", by("-tmap", "bytes.mgz", "-navgs", "2", "0")),
    ("tmap-short", by("-tmap", "small.mgz")),
    ("tmap-missing", by("-tmap", "nosuch.mgz")),
    ("tmap-then-thickness", by("-tmap", "map.mgz", *Q)),
    ("tmap-surfaces", by("-tmap", "map.mgz", "-navgs", "1", "0", "-n", "2", out="lh.part")),
    ("tmap-random-std0", by("-tmap", "random", "0", ".25", ".75", "3", "-navgs", "2", "0")),
    # several surfaces
    ("surfaces", by("-n", "3", mm="1.5", out="lh.layer")),
    ("surfaces-share", by(*Q, "-n", "2", out="lh.layer")),
    ("surfaces-share-1", by(*Q, "-n", "4", mm="1", out="lh.layer")),
    ("surfaces-rh", by("-n", "2", surf="rh.white", mm="1", out="rh.layer.x")),
    ("surfaces-nodot", by("-n", "2", mm="1", out="layer")),
    ("surfaces-smooth", by(*Q, "-n", "2", "-a", "2", out="lh.layer")),
    ("surfaces-smooth-mm", by("-n", "2", "-a", "2", mm="1", out="lh.layer")),
    ("surfaces-0", by("-n", "0", mm="1")),
    ("surfaces-minus", by("-n", "-2", mm="1")),
    # the intensity a vertex stops at
    ("intensity", by("-intensity", "110", "t1.mgz", mm="3")),
    ("intensity-share", by(*Q, "-intensity", "110", "t1.mgz", mm="1")),
    ("intensity-low", by("-intensity", "40", "t1.mgz", mm="2")),
    ("intensity-minus", by("-intensity", "-5", "t1.mgz", mm="1")),
    ("intensity-missing", by("-intensity", "110", "nosuch.mgz")),
    ("intensity-max-spring", by("-intensity", "110", "t1.mgz", "-max_spring", "0.1", mm="2")),
    ("intensity-no-info", by("-intensity", "110", "t1.mgz", surf="lh.bare", mm="2")),
    # the vertex shown
    ("vertex-0", by("-v", "0", "-navgs", "1", "0", "-s", "0.1", mm="1")),
    ("vertex-0-share", by(*T, "-v", "0", "-navgs", "1", "0")),
    ("vertex-0-weights", by("-v", "0", "-navgs", "1", "0", "-convex", "0.1", "-curv", "0.2", "-nspring", "0.1", "-tspring", "0.2",
                            "-spring_norm", "0.1", "-angle", "0.05", "-max_spring", "0.05", "-norm", "0.2", "-pangle", "0.1", mm="1")),
    ("vertex-0-intensity", by("-v", "0", "-navgs", "1", "0", "-intensity", "110", "t1.mgz", mm="2")),
    ("vertex-minus", by("-v", "-1", mm="0.5")),
    # what is written
    ("out-nodir", by(mm="0.5", out="nodir/lh.out")),
    ("out-gifti", by(mm="0.5", out="lh.out.gii")),
    ("out-asc", by(mm="0.5", out="lh.out.asc")),
    ("out-same", by(mm="0.5", out="lh.white")),
    # the command line
    ("noargs", []),
    ("two", ["lh.white", "0.5"]),
    ("four", ["lh.white", "0.5", "lh.out", "more"]),
    ("options-after", ["lh.white", "0.5", "lh.out", "-thickness"]),
    ("help", ["-u"]),
    ("question", ["-?"]),
    ("help-long", ["--help"]),
    ("version", ["--version"]),
    ("version-short", ["-version"]),
    ("all-info", ["-all-info"]),
    ("unknown", by("-zz")),
    ("dash", by("-")),
    ("upper", by("-THICKNESS", "-NAVGS", "1", "0")),
    ("letters", by("-Ssomething", "0.1", "-Rx", "0.1", "-Tt", "0.5", "-Aa", "1", "-Nn", "1", mm="0.5")),
    *[(f"last-{o}", [f"-{o}"]) for o in ("label", "convex", "norm", "max_spring", "nbrs", "thickness_name", "navgs", "intensity", "curv",
                                          "location", "nspring", "angle", "pangle", "spring_norm", "nltspring", "tspring", "surf_repulse",
                                          "wd", "pial", "tmap", "o", "v", "r", "s", "t", "a", "n")],
    ("last-navgs-2", ["-navgs", "3"]),
    ("last-intensity-2", ["-intensity", "3"]),
    ("last-random", ["-tmap", "random"]),
    ("last-random-3", ["-tmap", "random", "1", "2", "3"]),
]  # fmt: skip

#: Cases whose end depends on what the official program's memory held.
MEMORY: set[str] = {"intensity-missing"}
#: Cases the official program had not ended after 25 minutes: no averages with a share of the thickness (its coordinates
#: are then not numbers), a time step of 0 (2^31 steps); after 8 minutes: several surfaces smoothed without a share (every
#: vertex at one point).
ENDLESS: set[str] = {"navgs-0-share", "dt-0", "surfaces-smooth-mm"}
#: FreeSurfer's home without its icosahedron.
HOMES: list[tuple[str, list[str], str | None]] = [
    ("home-empty", by(*Q), "home"),
    ("home-empty-mm", by(mm="0.5"), "home"),
]


def ball(order: int, ws: Path) -> tuple[np.ndarray, np.ndarray]:
    """The distribution's icosahedron of an order: its unit vertices and its faces, turned so that the normals point
    outwards."""
    t = (ws / FS_HOME / f"lib/bem/ic{order}.tri").read_text(encoding="utf-8").split()
    n = int(t[0])
    v = np.array(t[1 : 1 + 4 * n], float).reshape(n, 4)[:, 1:]
    m = int(t[1 + 4 * n])
    f = np.array(t[2 + 4 * n : 2 + 4 * n + 4 * m], int).reshape(m, 4)[:, :0:-1] - 1
    return v / np.linalg.norm(v, axis=1)[:, None], f


def radius(unit: np.ndarray, seed: int) -> np.ndarray:
    k = np.random.default_rng(seed).normal(size=(5, 3)) * 2.6
    return 22 + 1.5 * np.sin(unit @ k.T).sum(axis=1)


def thick(unit: np.ndarray) -> np.ndarray:
    """2 to 3 mm, none on a cap."""
    return np.where(unit[:, 0] > 0.93, 0.0, 2.6 + 0.5 * np.sin(3 * unit[:, 0] + 2 * unit[:, 1]))


def write_label(path: Path, inside: np.ndarray, white: np.ndarray) -> None:
    path.write_text(
        f"#!ascii label  , from subject a vox2ras=TkReg\n{len(inside)}\n"
        + "".join(
            "{} {:.3f} {:.3f} {:.3f} 0.0\n".format(i, *white[i % len(white)]) for i in inside
        ),
        encoding="utf-8",
    )


def surface(path: Path, v: np.ndarray, f: np.ndarray, info: bool = True) -> None:
    kind = {"volume_info": INFO} if info else {}
    nb.freesurfer.write_geometry(path, v, f, create_stamp="made", **kind)


def hemisphere(d: Path, hemi: str, v: np.ndarray, f: np.ndarray, seed: int) -> np.ndarray:
    """A white and a pial surface, the sphere they were unfolded on, the thickness."""
    d.mkdir(exist_ok=True)
    rng = np.random.default_rng(seed)
    white = v * radius(v, seed)[:, None]
    t = thick(v)
    pial = white + v * t[:, None]
    surface(d / f"{hemi}.white", white, f)
    surface(d / f"{hemi}.pial", pial, f)
    surface(d / f"{hemi}.outer", white + v * (1.4 * t)[:, None], f)
    moved = v + rng.normal(size=v.shape) * 0.012
    surface(d / f"{hemi}.sphere", 100 * moved / np.linalg.norm(moved, axis=1)[:, None], f)
    nb.freesurfer.write_morph_data(d / f"{hemi}.thickness", t.astype(np.float32), fnum=len(f))
    nb.freesurfer.write_morph_data(d / f"{hemi}.thin", (t / 2).astype(np.float32), fnum=len(f))
    nb.freesurfer.write_morph_data(d / f"{hemi}.short", t[:700].astype(np.float32), fnum=len(f))
    return white


def make_small(ws: Path, d: Path) -> None:
    v, f = ball(4, ws)
    white = hemisphere(d, "lh", v, f, 3)
    hemisphere(d, "rh", v, f, 4)
    hemisphere(d / "sub", "lh", v, f, 5)
    (d / "alone").mkdir()
    for name in ("white", "pial", "thickness"):
        shutil.copyfile(d / f"lh.{name}", d / "alone" / f"lh.{name}")
    # a groove around the ball whose walls are some 4 mm from each other
    away = v[:, 2] - 0.15 * v[:, 0]
    groove = v * (22 + v[:, 1] - 9 * np.exp(-((away / 0.11) ** 2)))[:, None]
    surface(d / "lh.groove", groove, f)
    # two halves pressed together: sheets less than a millimetre from each other, many faces near many
    flat = v * np.array([20.0, 20.0, 20.0])
    flat[:, 2] = np.where(
        np.abs(v[:, 2]) < 0.02, 0, np.sign(v[:, 2]) * (0.4 + 0.3 * np.cos(9 * v[:, 0]))
    ) + 2 * np.sin(4 * v[:, 1])
    surface(d / "lh.sheets", flat, f)
    surface(d / "lh.bare", white, f, info=False)
    surface(d / "lh.barepial", white + v * thick(v)[:, None], f, info=False)
    keep = np.flatnonzero((v[:, 1] > -0.2) & (v[:, 0] < 0.8))
    write_label(d / "part.label", keep, white)
    write_label(d / "none.label", keep[:0], white)
    write_label(d / "all.label", np.arange(len(v)), white)
    share = 0.5 + 0.3 * np.sin(4 * v[:, 1] + v[:, 2])
    share[:40] = 0
    eye = np.diag([-1.0, 1, 1, 1])
    column = lambda x: x.reshape(-1, 1, 1)  # noqa: E731
    for name in ("map.mgz", "map.mgh"):
        nb.save(nb.MGHImage(column(share).astype(np.float32), eye), d / name)
    nb.save(nb.Nifti1Image(column(share).astype(np.float32), eye), d / "map.nii.gz")
    nb.save(nb.MGHImage(column(share > 0.4).astype(np.uint8), eye), d / "bytes.mgz")
    nb.save(nb.MGHImage(column(share[:900]).astype(np.float32), eye), d / "small.mgz")
    # bright inside, dark outside, in the surfaces' own volume (3 mm voxels, 64 each way)
    m = np.array([[-3.0, 0, 0, 97], [0, 0, 3, -98], [0, -3, 0, 99], [0, 0, 0, 1]])
    tk = np.array([[-3.0, 0, 0, 96], [0, 0, 3, -96], [0, -3, 0, 96], [0, 0, 0, 1]])
    ijk = np.stack(np.meshgrid(*[np.arange(64)] * 3, indexing="ij"), axis=-1).reshape(-1, 3)
    p = (np.c_[ijk, np.ones(len(ijk))] @ tk.T)[:, :3]
    far = np.linalg.norm(p, axis=1)
    out = far - radius(p / np.maximum(far, 1e-6)[:, None], 3)
    t1 = 150 / (1 + np.exp((out - 1.2) / 1.5)) + np.random.default_rng(9).normal(size=len(p)) * 2
    nb.save(nb.MGHImage(np.clip(t1, 0, 255).astype(np.uint8).reshape(64, 64, 64), m), d / "t1.mgz")
    (d / "home").mkdir()


def make_big(ws: Path, d: Path) -> None:
    src = ws / RUNS / RUN / "subjects/sub-01/surf"
    for f in ("white", "pial", "sphere", "thickness"):
        shutil.copyfile(src / f"lh.{f}", d / f"lh.{f}")


def drawn(rng: np.random.Generator) -> list[str]:
    """A call at random: the surface, the distance, the averages, the weights together."""
    chance = lambda p: rng.random() < p  # noqa: E731
    pick = lambda *x: str(x[rng.integers(len(x))])  # noqa: E731
    number = lambda lo, hi: f"{rng.uniform(lo, hi):.3f}"  # noqa: E731
    share = chance(0.35)
    words: list[str] = []
    if share:
        words += ["-tmap", pick("map.mgz", "map.nii.gz")] if chance(0.3) else ["-thickness"]
        surf, mm = pick("lh.white", "rh.white", "sub/lh.white"), number(-0.2, 1.2)
        words += ["-pial", "outer"] if chance(0.2) else []
    else:
        surf, mm = pick("lh.white", "lh.groove", "lh.sheets", "rh.white"), number(-2, 3)
    most = int(pick(1, 2, 3, 5)) if share else int(pick(1, 3, 8, 16, 30))
    words += ["-navgs", str(most), str(rng.integers(0, most + 1))]
    for option, p, value in (
        ("-s", 0.4, lambda: number(0, 0.6)), ("-t", 0.3, lambda: number(0.15, 0.8)), ("-a", 0.2, lambda: pick(1, 3)),
        ("-curv", 0.25, lambda: number(0, 1)), ("-nspring", 0.2, lambda: number(0, 0.5)), ("-tspring", 0.2, lambda: number(0, 0.5)),
        ("-spring_norm", 0.15, lambda: number(0, 0.3)), ("-convex", 0.15, lambda: number(0, 0.4)), ("-norm", 0.2, lambda: number(0, 1)),
        ("-max_spring", 0.15, lambda: number(0, 0.15)), ("-angle", 0.15, lambda: number(0, 0.1)), ("-location", 0.2, lambda: number(0.3, 1.5)),
        ("-nbrs", 0.2, lambda: pick(1, 2, 3)), ("-n", 0.15, lambda: pick(2, 3)), ("-label", 0.15, lambda: "part.label"),
    ):  # fmt: skip
        words += [option, value()] if chance(p) else []
    if chance(0.15) and not share:
        words += ["-intensity", number(60, 130), "t1.mgz"]
    return [*words, surf, mm, "lh.out"]


#: The time the program takes, its peak memory, a map's address.
TIMES = (
    (r"surface expansion took \d+ minutes and \d+ seconds", "surface expansion took T"),
    (r"VmPeak \d+", "VmPeak M"),
    (r"mri_dtrans [1-9a-f][0-9a-f]*", "mri_dtrans A"),
    (r"(?m)^(surface expansion took) .*$", r"\1 T"),
)


def mask(text: str) -> str:
    for pattern, to in TIMES:
        text = re.sub(pattern, to, text)
    return text


def cases(random: int, seed: int) -> list[Case]:
    out = [Case(n, w, memory=n in MEMORY) for n, w in SMALL if n not in ENDLESS]
    out += [Case(n, w, env={"FREESURFER_HOME": h}) for n, w, h in HOMES]
    rng = np.random.default_rng(seed)
    out += [Case(f"random-{seed}-{k}", drawn(rng)) for k in range(random)]
    out.append(Case("big", by(*T, out="lh.midthickness"), inputs="big"))
    return out


PROBE = Probe(
    program="mris_expand",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=tuple(p for p, _ in TIMES[:3]),
    mask=mask,
    refused=("-w",),
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
