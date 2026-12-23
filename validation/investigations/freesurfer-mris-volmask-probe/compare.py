# SPDX-License-Identifier: Apache-2.0
"""mris_volmask as a black box (open probe): FreeSurfer 8.2.0's official program against a candidate.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official program,
never reads it. The behaviour it checks is ``specs/mris_volmask.md``'s; the driver, its verdicts and its
options are ``larmorx_validation.freesurfer.blackbox``'s.

Two subjects, each case in a folder of its own (``subj/surf``, ``subj/mri``):

- ``small``: a volume of 44 x 40 x 36 voxels made here with the white and pial surfaces of two hemispheres (bumpy
  spheres of 642 vertices), and more surfaces by other names: one that crosses itself, one near the volume's
  faces, one partly outside it, one outside, one turned inside out, one of another geometry, one without a
  volume geometry, one with a flat face; ``--random <n>`` adds ``n`` subjects drawn at random;
- ``big``: a recorded head (``ds000005-sub-01-classic``), recon-all's call.

    python -P validation/investigations/freesurfer-mris-volmask-probe/compare.py \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mris_volmask' \\
        [--modes reproduce,fix] [--only <case,...>] [--random <n>] [--seed <s>] [--no-big]

Masked: the seconds a run took, and the order of the lines the threads of ``--parallel`` print. The official
program is never given ``--verbose`` (a diagnostic setting; see the driver). Run it boxed.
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
LABELS = ["--label_left_white", "2", "--label_left_ribbon", "3", "--label_right_white", "41",
          "--label_right_ribbon", "42"]  # fmt: skip
RECON = ["--aseg_name", "aseg.presurf", *LABELS, "--save_ribbon", "--parallel", "subj"]
TOOK = r"mris_volmask took [0-9.]+ seconds"
DIMS = (44, 40, 36)
#: Voxel to tkregister and scanner RAS of the made volume (1 mm; x to the left, y down, z to the front).
AFFINE = np.array([[-1.0, 0, 0, 22], [0, 0, 1.0, -18], [0, -1.0, 0, 20], [0, 0, 0, 1]])


def surfaces(name: str, *words: str) -> list[str]:
    return ["--surf_white", f"{name}w", "--surf_pial", f"{name}p", *words, "subj"]


SMALL: list[tuple[str, list[str]]] = [
    ("recon", RECON),
    ("defaults", ["subj"]),
    ("save-ribbon", ["--save_ribbon", "subj"]),
    ("save-distance", ["--save_distance", "subj"]),
    ("save-both-parallel", ["--save_distance", "--save_ribbon", "--parallel", "subj"]),
    ("lh-only", ["--lh-only", "--save_ribbon", "--save_distance", "subj"]),
    ("rh-only", ["--rh-only", "--save_ribbon", "--save_distance", "subj"]),
    ("lh-parallel", ["--lh-only", "--parallel", "--save_ribbon", "subj"]),
    ("both-only", ["--lh-only", "--rh-only", "subj"]),
    ("out-root", ["--out_root", "mask", "--save_ribbon", "--save_distance", "subj"]),
    ("cap1", ["--cap_distance", "1", "--save_distance", "subj"]),
    ("cap-half", ["--cap_distance", "0.5", "--save_distance", "subj"]),
    ("cap8", ["--cap_distance", "8", "--save_distance", "subj"]),
    ("cap0", ["--cap_distance", "0", "--save_distance", "subj"]),
    ("cap-negative", ["--cap_distance", "-2", "--save_distance", "subj"]),
    ("cap-text", ["--cap_distance", "x", "--save_distance", "subj"]),
    ("background", ["--label_background", "5", "subj"]),
    ("background-ribbon", ["--label_background", "5", "--save_ribbon", "subj"]),
    ("labels", [*LABELS, "subj"]),
    ("labels-equal-background", ["--label_left_white", "0", "subj"]),
    ("labels-ribbon-background", ["--label_left_ribbon", "0", "--save_ribbon", "subj"]),
    ("labels-large", ["--label_left_white", "300", "--label_right_white", "-1", "subj"]),
    ("labels-text", ["--label_left_white", "x7", "--label_right_white", "7x", "subj"]),
    ("aseg-name", ["--aseg_name", "aseg.presurf", "subj"]),
    ("aseg-float", ["--aseg_name", "float2", "--save_ribbon", "subj"]),
    ("aseg-shifted", ["--aseg_name", "shifted", "--save_ribbon", "--save_distance", "subj"]),
    ("aseg-coarse", ["--aseg_name", "coarse", "--save_distance", "subj"]),
    ("edit-aseg", ["--edit_aseg", "subj"]),
    ("edit-aseg-lh", ["--edit_aseg", "--lh-only", "subj"]),
    ("edit-aseg-rh", ["--edit_aseg", "--rh-only", "subj"]),
    ("edit-aseg-both", ["--edit_aseg", "--lh-only", "--rh-only", "subj"]),
    ("edit-aseg-presurf", ["--edit_aseg", "--aseg_name", "aseg.presurf", "--out_root", "x", "subj"]),
    ("crossing", surfaces("cross", "--save_distance", "--save_ribbon")),
    ("near", surfaces("near", "--save_distance", "--save_ribbon")),
    ("near-first-slice", surfaces("low", "--save_distance", "--save_ribbon")),
    ("near-parallel", surfaces("near", "--save_distance", "--parallel")),
    ("partly-outside", surfaces("part", "--save_distance")),
    ("outside", surfaces("out", "--save_distance")),
    ("inside-out", surfaces("turn", "--save_distance")),
    ("other-geometry", surfaces("other", "--save_distance")),
    ("no-geometry", surfaces("none", "--save_distance")),
    ("mirrored-geometry", surfaces("mirror", "--save_distance")),
    ("flat-face", surfaces("flat", "--save_distance")),
    ("first-face-flat", surfaces("flat0", "--save_distance")),
    ("not-finite", surfaces("nan", "--save_distance")),
    ("missing-white", ["--surf_white", "nosuch", "subj"]),
    ("missing-pial", ["--surf_pial", "nosuch", "subj"]),
    ("missing-aseg", ["--aseg_name", "nosuch", "subj"]),
    ("missing-right", ["--surf_white", "onlyleft", "subj"]),
    ("missing-right-lh-only", ["--surf_white", "onlyleft", "--lh-only", "subj"]),
    ("missing-subject", ["nobody"]),
    ("sd", ["--sd", "@DIR@", "subj"]),
    ("sd-missing", ["--sd", "nosuch", "subj"]),
    ("sd-empty", ["--sd", "", "subj"]),
    ("two-subjects", ["subj", "other"]),
    ("option-after", ["subj", "--save_ribbon"]),
    ("no-subject", ["--save_ribbon"]),
    # the command line
    ("noargs", []),
    ("help", ["--help"]),
    ("usage", ["--usage"]),
    ("help-and-more", ["--help", "--save_ribbon", "subj"]),
    ("version", ["--version"]),
    ("all-info", ["--all-info"]),
    ("version-and-more", ["--version", "subj"]),
    ("unknown", ["--zz", "subj"]),
    ("dashes", ["--", "subj"]),
    ("one-dash", ["-save_ribbon", "subj"]),
    *[(f"last-{o}", [f"--{o}"]) for o in ("surf_white", "surf_pial", "aseg_name", "out_root", "label_background",
                                           "label_left_white", "cap_distance", "sd")],
]  # fmt: skip


def ball(order: int, ws: Path) -> tuple[np.ndarray, np.ndarray]:
    """The distribution's icosahedron of an order: its unit vertices and its faces."""
    t = (ws / FS_HOME / f"lib/bem/ic{order}.tri").read_text(encoding="utf-8").split()
    n = int(t[0])
    v = np.array(t[1 : 1 + 4 * n], float).reshape(n, 4)[:, 1:]
    m = int(t[1 + 4 * n])
    f = np.array(t[2 + 4 * n : 2 + 4 * n + 4 * m], int).reshape(m, 4)[:, 1:] - 1
    return v / np.linalg.norm(v, axis=1)[:, None], f


def geometry(affine: np.ndarray, dims: tuple[int, ...], valid: bool = True) -> dict:
    size = np.linalg.norm(affine[:3, :3], axis=0)
    centre = affine @ np.array([*(np.array(dims) / 2), 1.0])
    axes = affine[:3, :3] / size
    return {"head": np.array([2, 0, 20], np.int32), "valid": f"{int(valid)}  # volume info valid",
            "filename": "made.mgz", "volume": np.array(dims), "voxelsize": size, "xras": axes[:, 0],
            "yras": axes[:, 1], "zras": axes[:, 2], "cras": centre[:3]}  # fmt: skip


def save_surface(
    path: Path, voxels: np.ndarray, faces: np.ndarray, info: dict | None = None
) -> None:
    """A surface given by its vertices in the made volume's voxels, in tkregister RAS."""
    centre = AFFINE[:3, :3] @ (np.array(DIMS) / 2)
    xyz = voxels @ AFFINE[:3, :3].T - centre
    nb.freesurfer.write_geometry(
        path, xyz, faces, create_stamp="made", volume_info=info or geometry(AFFINE, DIMS)
    )


def bumpy(
    unit: np.ndarray, centre, radius: float, bump: float, rng: np.random.Generator
) -> np.ndarray:
    k = rng.normal(size=(3, 3)) * 2.0
    r = radius + bump * np.sin(unit @ k.T + rng.random(3) * 6).sum(axis=1) / 3
    return np.asarray(centre) + unit * r[:, None]


def pair(surf: Path, name: str, unit, faces, centres, radii=(6.0, 8.0), bumps=(1.0, 1.0), seed=3, info=None,
         change=lambda v, f: (v, f)) -> None:  # fmt: skip
    rng = np.random.default_rng(seed)
    for hemi, centre in zip(("lh", "rh"), centres, strict=True):
        for kind, radius, bump in zip("wp", radii, bumps, strict=True):
            v, f = change(bumpy(unit, centre, radius, bump, rng), faces.copy())
            save_surface(surf / f"{hemi}.{name}{kind}", v, f, info)


def made_aseg(rng: np.random.Generator) -> np.ndarray:
    seg = np.zeros(DIMS, np.uint8)
    x, y, z = np.indices(DIMS)
    for cx, wm, gm in ((31.5, 2, 3), (12.5, 41, 42)):
        r = np.sqrt((x - cx) ** 2 + (y - 20) ** 2 + (z - 18) ** 2)
        seg[r < 9.5] = gm
        seg[r < 6.5] = wm
    seg[29:32, 18:22, 16:20] = 17
    seg[12:14, 19:21, 10:13] = 43
    seg[21:23, 18:24, 14:20] = 251
    odd = rng.random(DIMS) < 0.02
    seg[odd] = rng.choice([2, 3, 41, 42, 10, 0, 77], size=int(odd.sum()))
    return seg


def make_small(ws: Path, d: Path) -> None:
    surf, mri = d / "subj/surf", d / "subj/mri"
    surf.mkdir(parents=True)
    mri.mkdir()
    u, f = ball(3, ws)
    # the tkregister axes of the volume: x of the voxels runs to the left
    left, right = (31.3, 20.2, 17.9), (12.6, 19.7, 18.3)
    pair(surf, "", u, f, (left, right), (6.0, 8.6))
    for h in ("lh", "rh"):
        (surf / f"{h}.w").rename(surf / f"{h}.white")
        (surf / f"{h}.p").rename(surf / f"{h}.pial")
    shutil.copyfile(surf / "lh.white", surf / "lh.onlyleft")
    pair(surf, "cross", u, f, ((25.0, 20, 18), (18.5, 20, 18)), (7.0, 7.5), (4.0, 5.0), 11)
    pair(surf, "near", u, f, ((33.5, 9.6, 9.4), (9.8, 30.4, 26.4)), (6.0, 8.2), seed=5)
    pair(surf, "low", u, f, ((30.0, 20.0, 9.3), (11.0, 9.3, 20.0)), (6.0, 8.2), seed=6)
    pair(surf, "part", u, f, ((41.0, 33.0, 18.0), (8.0, 20.0, 33.0)), seed=7)
    pair(surf, "out", u, f, ((60.0, 20.0, 18.0), (12.0, 20.0, 60.0)), seed=8)
    pair(surf, "turn", u, f, (left, right), seed=9, change=lambda v, f: (v, f[:, ::-1]))
    turned = AFFINE.copy()
    turned[:3, 3] += (3.0, -2.0, 1.5)
    pair(surf, "other", u, f, (left, right), seed=9, info=geometry(turned, DIMS))
    pair(surf, "none", u, f, (left, right), seed=9, info=geometry(AFFINE, DIMS, valid=False))
    mirror = AFFINE.copy()
    mirror[0] *= -1
    pair(surf, "mirror", u, f, (left, right), seed=9, info=geometry(mirror, DIMS))

    def flat(at: int):
        def change(v: np.ndarray, f: np.ndarray):
            a, b, c = f[at]
            v = v.copy()
            v[c] = (v[a] + v[b]) / 2 if at else v[a]
            return v, f

        return change

    pair(surf, "flat", u, f, (left, right), seed=12, change=flat(700))
    pair(surf, "flat0", u, f, (left, right), seed=12, change=flat(0))

    def broken(v: np.ndarray, f: np.ndarray):
        v = v.copy()
        v[100, 1] = np.nan
        return v, f

    pair(surf, "nan", u, f, (left, right), seed=13, change=broken)
    rng = np.random.default_rng(1)
    seg = made_aseg(rng)
    nb.save(nb.MGHImage(seg, AFFINE), mri / "aseg.mgz")
    nb.save(
        nb.MGHImage(np.where(seg == 77, 4, seg).astype(np.int32), AFFINE), mri / "aseg.presurf.mgz"
    )
    two = np.stack([seg, seg[::-1]], axis=3).astype(np.float32) + 0.25
    nb.save(nb.MGHImage(two, AFFINE), mri / "float2.mgz")
    shifted = AFFINE.copy()
    shifted[:3, 3] += (0.4, 1.3, -0.7)
    nb.save(nb.MGHImage(seg, shifted), mri / "shifted.mgz")
    coarse = AFFINE @ np.diag([2.0, 1.6, 2.4, 1.0])
    nb.save(nb.MGHImage(np.ones((22, 25, 15), np.int16), coarse), mri / "coarse.mgz")


def make_big(ws: Path, d: Path) -> None:
    src = ws / RUNS / RUN / "subjects/sub-01"
    for f in ("surf/lh.white", "surf/lh.pial", "surf/rh.white", "surf/rh.pial", "mri/aseg.presurf.mgz",
              "mri/transforms/talairach.xfm"):  # fmt: skip
        (d / "subj" / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / f, d / "subj" / f)


def random_subject(seed: int, order2: tuple, order3: tuple):
    """Surfaces of any size and place, crossing each other and the volume's faces, over a made volume."""

    def prepare(d: Path) -> None:
        rng = np.random.default_rng([seed, 9])
        unit, faces = order2 if rng.random() < 0.5 else order3
        for hemi in ("lh", "rh"):
            centre = rng.uniform((4, 4, 4), (40, 36, 32))
            for name in ("white", "pial"):
                v = bumpy(
                    unit,
                    centre + rng.normal(size=3) * 0.7,
                    rng.uniform(2, 12),
                    rng.uniform(0, 6),
                    rng,
                )
                save_surface(d / f"subj/surf/{hemi}.{name}", v, faces)

    return prepare


def drawn(rng: np.random.Generator) -> Case:
    """A call at random on a subject drawn with it."""
    words = ["--save_distance"] if rng.random() < 0.7 else []
    words += (
        ["--cap_distance", f"{rng.choice([0.7, 1.5, 3, 5])}"]
        if words and rng.random() < 0.7
        else []
    )
    words += [w for w in ("--save_ribbon", "--parallel") if rng.random() < 0.5]
    words += ["--lh-only"] if rng.random() < 0.1 else ["--rh-only"] if rng.random() < 0.1 else []
    subject = int(rng.integers(2**31))

    def prepare(d: Path) -> None:
        ws = blackbox.workspace()
        random_subject(subject, ball(2, ws), ball(3, ws))(d)

    return Case("", [*words, "subj"], prepare=prepare)


def cases(n: int, seed: int) -> list[Case]:
    out = [Case(name, words) for name, words in SMALL]
    long = "o" * 240
    out += [
        Case("no-subjects-dir", ["subj"], env={"SUBJECTS_DIR": None}),
        Case("long-names", ["--save_ribbon", "--out_root", long, "subj"]),
        Case("long-names-distance", ["--save_distance", "--out_root", long, "subj"]),
        Case(
            "read-only",
            ["--save_ribbon", "--save_distance", "subj"],
            prepare=lambda d: (d / "subj/mri").chmod(0o555),
        ),
        Case("big-recon", RECON, "big"),
    ]
    if n:
        ws = blackbox.workspace()
        orders = ball(2, ws), ball(3, ws)
        for k in range(seed, seed + n):
            rng = np.random.default_rng(k)
            words = ["--save_distance", "--cap_distance", f"{rng.choice([0.7, 1.5, 3, 3, 5])}"]
            words += [w for w in ("--save_ribbon", "--parallel") if rng.random() < 0.5]
            out.append(Case(f"random-{k}", [*words, "subj"], prepare=random_subject(k, *orders)))
    return out


def mask(text: str) -> str:
    """The time masked, and the lines of the threads (``[thread <n>] ...``) put in one order."""
    lines = re.sub(TOOK, "mris_volmask took T seconds", text).splitlines(keepends=True)
    out, block = [], []
    for ln in [*lines, ""]:
        if ln.startswith("[thread "):
            block.append(ln)
        else:
            out += [*sorted(block), ln]
            block = []
    return "".join(out)


PROBE = Probe(
    program="mris_volmask",
    cases=cases,
    inputs={"small": make_small, "big": make_big},
    volatile=(TOOK,),
    mask=mask,
    refused=("--verbose",),
    drawn=drawn,
)

if __name__ == "__main__":
    sys.exit(blackbox.main(PROBE, __doc__))
