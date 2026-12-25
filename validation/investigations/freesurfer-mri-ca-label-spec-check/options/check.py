# SPDX-License-Identifier: Apache-2.0
"""``specs/mri_ca_label.md`` §5's options (§5.2, §5.3, §5.6, §5.7, §5.9, §5.14, §5.15, §5.17, §5.19, §5.20) as a model, against
FreeSurfer 8.2.0's own ``mri_ca_label`` on small inputs. CLOSED to the clean room (``../README.md``).

    python -P validation/investigations/freesurfer-mri-ca-label-spec-check/options/check.py [iter smooth histo filter grow wmsa images aqueduct several late surf two gradients]

The inputs are the replica probes' (``<workspace>/oracles/inputs/fs-careg``, ``fs-calabel-program``) and what this file makes of
them (noise from a fixed seed), in ``<workspace>/oracles/inputs/fs-ca-label-options/``. FreeSurfer runs through the oracle cache at
one thread; no call sets a diagnostic level. Run it in a memory box of 4 GiB. ``several`` (§4.14) needs ``several.cpp`` built
(``../../freesurfer-volume-probe/build.sh``) and its name in ``SEVERAL``.
"""

from __future__ import annotations

import itertools
import os
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "freesurfer-mri-ca-register-compare")]

import aqueduct  # noqa: E402
import compare as careg  # noqa: E402
import edits  # noqa: E402
import gsm  # noqa: E402
import histnorm  # noqa: E402
import lap  # noqa: E402
import late  # noqa: E402
import probs  # noqa: E402
import renorm  # noqa: E402
import several  # noqa: E402
import wmsa  # noqa: E402
from base import Place, matrix, names, pool, smooth_means, volume  # noqa: E402
from gca import Atlas, F  # noqa: E402
from hist import nint  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

ROOT = careg.ws() / "oracles" / "inputs"
HOME = ROOT / "fs-ca-label-options"
IN = HOME / "in"
BAD = []
#: the program's resource lines, beside the registration tool's
VOLATILE = (
    *careg.VOLATILE,
    r"mri_ca_label (?:utimesec|stimesec|ru_\w+) +\S+",
    r"mri_ca_label took \d+ minutes and \d+ seconds\.",
)


def say(what: str, compared: int, differ: int, more: str = "") -> None:
    if differ:
        BAD.append(what)
    print(f"{what}: {compared} compared, {differ} differ{more}", flush=True)


def labels(path: Path) -> np.ndarray:
    return np.asarray(nib.load(path).dataobj).astype(int)


def save(name: str, a: np.ndarray, affine) -> None:
    nib.save(nib.MGHImage(a, affine), IN / name)


def inputs() -> None:
    """The probes' small volumes and atlases, and noisy images of them."""
    if (IN / "DONE").is_file():
        return
    IN.mkdir(parents=True, exist_ok=True)
    for folder in ("small", "renorm", "mapren", "renorm2"):
        for f in (ROOT / "fs-careg" / folder).iterdir():
            if f.is_file():
                shutil.copyfile(f, IN / f.name)
    for f in (ROOT / "fs-calabel-program").glob("*.[mg]*"):
        shutil.copyfile(f, IN / f.name)
    im = nib.load(IN / "mapren.mgh")
    a = np.asarray(im.dataobj).astype(float)
    s = labels(fs("plain", ["-nogibbs", "-nohippo", *head("mapren.mgh")]) / "out.mgz")
    rng = np.random.default_rng(3)
    # label 251 keeps one clear peak: without a label above 100 that has one FreeSurfer's loop never ends (FS-1352)
    for k, (sigma, gain, shift) in enumerate(((1.5, 1, 0), (3, 0.85, 6), (6, 1.1, -8), (9, 1, 0))):
        b = a * gain + shift + rng.normal(0, np.where(s == 251, 0.4, sigma))
        save(
            f"n{k}.mgh",
            np.where(a == 0, 0, np.clip(np.rint(b), 1, 255)).astype(np.uint8),
            im.affine,
        )
        b = a * gain + shift + rng.normal(0, min(sigma, 2), a.shape)
        save(f"f{k}.mgh", np.where(a == 0, 0, b).astype(F), im.affine)
    im = nib.load(IN / "renorm.mgh")
    a = np.asarray(im.dataobj).astype(float)
    for k, (sigma, shift) in enumerate(((7, 0), (4, -8), (10, -4))):
        b = a + np.where(a > 0, shift + rng.normal(0, sigma, a.shape), 0)
        save(f"r{k}.mgh", np.clip(np.rint(b), 0, 255).astype(np.uint8), im.affine)
        save(f"g{k}.mgh", b.astype(F), im.affine)
    for k in "ab":
        im = nib.load(IN / f"renorm2{k}.mgh")
        a = np.asarray(im.dataobj).astype(float)
        b = np.rint(a + np.where(a > 0, rng.normal(0, 6, a.shape), 0))
        save(f"t{k}.mgh", np.clip(b, 0, 255).astype(np.uint8), im.affine)
    # an atlas of mixed priors: FreeSurfer's own smoothed one
    d = fs("mixed", ["-gsmooth", "1.5", "-renormalize_iter", "9", "1", "-save_gca", "s.gca", *head("n1.mgh")])  # fmt: skip
    shutil.copyfile(d / "s.gca", IN / "mixed.gca")
    # the aqueduct's volumes turned, with unequal extents
    m = np.array([[0, 0, -1.0, 12], [-1, 0, 0, 14], [0, 1, 0, -11], [0, 0, 0, 1]])
    for n in ("aqras", "aqt1"):
        a = np.asarray(nib.load(IN / f"{n}.mgz").dataobj)
        c = np.zeros((32, 28, 32), a.dtype)
        for v in np.ndindex(c.shape):
            c[v] = a[31 - v[2], 31 - v[0], min(v[1] + 2, 31)]
        save(f"{n}_turned.mgz", c, m)
    (IN / "DONE").write_text("made by check.py\n")


def head(image: str, atlas: str = "mapren_s.gca", lta: str = "mapren.lta") -> list[str]:
    return [str(IN / image), str(IN / lta), str(IN / atlas), "out.mgz"]


def fs(name: str, args: list[str], **more: str) -> Path:
    """FreeSurfer's run in a folder of its own; its standard output is kept as out.txt."""
    d = HOME / "runs" / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    p = oracle_cache.run(
        ["mri_ca_label", *args],
        env={**careg.official_env(1, d), **more},
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", volatile=VOLATILE),
        timeout=1200,
        runner="fs-ca-label-options",
    )  # fmt: skip
    if p.returncode not in (0, 1):
        raise SystemExit(f"{name}: status {p.returncode}")
    (d / "out.txt").write_text(p.stdout)
    return d


def between(d: Path, first: str, last: str) -> list[str]:
    t = (d / "out.txt").read_text().splitlines()
    i = next(k for k, x in enumerate(t) if x.startswith(first))
    return t[i : next(k for k, x in enumerate(t) if k > i and x.startswith(last))]


def compare_atlas(what: str, a: Atlas, b: Atlas, lines: int, wrong: int) -> None:
    n = off = 0
    for q, nd in a.nodes.items():
        for c, e in zip(nd.classes, b.nodes[q].classes, strict=True):
            n += 1
            same = c.label == e.label and (c.means == e.means).all() and (c.cov == e.cov).all()
            off += not (same and c.sides == e.sides)
        n += 1
        off += nd.training != b.nodes[q].training
    for q, pt in a.points.items():
        n += 1
        o = b.points[q]
        off += not (pt.labels == o.labels and pt.priors == o.priors and pt.training == o.training)
    say(what, n + lines, off + wrong, f" ({lines} lines)")


def scaled(name: str, image: str, options: list[str], tissue: bool, averages: int, sigma: float = 0) -> None:  # fmt: skip
    d = fs(name, [*options, "-save_gca", "s.gca", *head(image)])
    a = Atlas(IN / "mapren_s.gca")
    if sigma:
        a = gsm.smooth_atlas(a, sigma)
    smooth_means(a, averages)
    if averages:
        pool(a, 0.5)
    im = volume(IN / image)
    p = Place(a, matrix(IN / "mapren.lta"), im.shape)
    mine = renorm.by_class(a, im, p) if tissue else renorm.by_label(a, im, p, 100)
    theirs = between(d, "renormalizing input", "relabeling volume")
    wrong = sum(x != y for x, y in zip(theirs, mine, strict=False)) + abs(len(theirs) - len(mine))
    b = Atlas(d / "s.gca")
    if averages:  # the variances written are the regularised ones: not compared
        for q, nd in a.nodes.items():
            for c, e in zip(nd.classes, b.nodes[q].classes, strict=True):
                c.cov = e.cov
    compare_atlas(name, a, b, len(mine), wrong)


def group_iter() -> None:
    for k in range(4):
        scaled(f"iter-n{k}", f"n{k}.mgh", ["-renormalize_iter", "9", "1"], False, 0)
        scaled(f"iter-f{k}", f"f{k}.mgh", ["-renormalize_iter", "9", "1"], False, 0)
    for k in (1, 3):
        scaled(f"cross-n{k}", f"n{k}.mgh", ["-cross-sequence"], False, 2)
        scaled(f"cross-new-n{k}", f"n{k}.mgh", ["-cross-sequence-new"], True, 2)
        scaled(f"cross-new-f{k}", f"f{k}.mgh", ["-cross-sequence-new"], True, 2)


def group_smooth() -> None:
    scaled("smooth-1.5", "n1.mgh", ["-gsmooth", "1.5", "-renormalize_iter", "9", "1"], False, 0, 1.5)  # fmt: skip
    scaled("smooth-3", "n1.mgh", ["-gsmooth", "3", "-cross-sequence-new"], True, 2, 3)


def group_histo() -> None:
    for image in ("renorm_s.mgh", "r1.mgh", "g2.mgh"):
        where = head(image, "renorm_s.gca", "renorm.lta")
        d = fs(f"histo-{image[:-4]}", ["-histo-norm", "-cross-sequence-new", "-save_gca", "s.gca", *where])  # fmt: skip
        a, im = Atlas(IN / "renorm_s.gca"), volume(IN / image)
        smooth_means(a, 2)
        pool(a, 0.5)
        mine = histnorm.run(a, im, careg.fs_home() / "average" / "label_scales.dat")
        mine += renorm.by_class(a, im, Place(a, matrix(IN / "renorm.lta"), im.shape))
        theirs = [x for x in between(d, "reading label histos", "relabeling volume") if x != "labeling volume..."]  # fmt: skip
        wrong = sum(x != y for x, y in zip(theirs, mine, strict=False)) + abs(len(theirs) - len(mine))  # fmt: skip
        compare_atlas(f"histo-{image[:-4]}", a, Atlas(d / "s.gca"), len(mine), wrong)


def group_filter() -> None:
    for image in ("renorm_s.mgh", "segf.mgz", "n3.mgh"):
        d = fs(f"filter-{image[:-4]}", ["-f", *head(image, "renorm_s.gca", "renorm.lta")])
        a = np.asarray(nib.load(IN / image).dataobj)
        t = np.vectorize(lambda x: F(F(127) * F(F(1) + F(lap.tanhf(F(F(x) / F(30)))))), otypes=[F])(lap.derivative2(a))  # fmt: skip
        theirs = np.asarray(nib.load(d / "lap.mgz").dataobj)
        if a.dtype == np.uint8:
            t = np.vectorize(nint)(t)
        say(f"filter-{image[:-4]} lap.mgz", t.size, int((t != theirs).sum()))
        if a.dtype == np.uint8:
            v = np.clip(a.astype(F) * (t.astype(F) / F(128)), 0, 255)
            theirs = np.asarray(nib.load(d / "filtered.mgz").dataobj)
            say(f"filter-{image[:-4]} filtered.mgz", v.size, int((np.floor(v.astype(float) + 0.5) != theirs).sum()))  # fmt: skip


def group_grow() -> None:
    for image in ("n1.mgh", "n2.mgh", "n3.mgh", "f3.mgh"):
        for atlas in ("mapren_s.gca", "mixed.gca"):
            # a heavy weight of the neighbours leaves labels that disagree with the values
            name = f"{image[:-4]}-{atlas[:-4]}"
            d = fs(f"grow-{name}", ["-w", "1", "step", "-prior", "60", "-e", "1", *head(image, atlas)])  # fmt: skip
            a, im = Atlas(IN / atlas), volume(IN / image)
            p = Place(a, matrix(IN / "mapren.lta"), im.shape)
            last = max(d.glob("step_iter*.mgz"), key=lambda q: int(q.stem[9:]))
            lab, theirs = labels(last), labels(d / "step_post.mgz")
            start = lab.copy()
            mine, passes = edits.expand_cortex(a, im, lab, p)
            t = (d / "out.txt").read_text().splitlines()
            wrong = int((lab != theirs).sum()) + (mine[1] not in t)
            wrong += not any(x.replace("  ", " ").strip() == mine[0] for x in t)
            say(f"-e {name}", lab.size + 2, wrong, f" ({int((start != lab).sum())} voxels changed, {mine[1]}, {passes} passes)")  # fmt: skip
        before = fs(f"plain-{image[:-4]}", ["-nogibbs", "-w", "1", "step", *head(image)])
        after = fs(f"ventricle-{image[:-4]}", ["-nogibbs", "-w", "1", "step", "-expand", *head(image)])  # fmt: skip
        a = Atlas(IN / "mapren_s.gca")
        p = Place(a, matrix(IN / "mapren.lta"), im.shape)
        lab, theirs = labels(before / "step_post.mgz"), labels(after / "step_post.mgz")
        start = lab.copy()
        for label in (4, 43):
            edits.expand_ventricle(a, im, lab, p, label)
        say(f"-expand {image[:-4]}", lab.size, int((lab != theirs).sum()), f" ({int((start != lab).sum())} voxels changed)")  # fmt: skip


def group_wmsa() -> None:
    a = Atlas(IN / "renorm_h.gca")
    for image in ("renorm_s.mgh", "r0.mgh", "r1.mgh", "r2.mgh", "g0.mgh", "g1.mgh", "g2.mgh"):
        where = ["-prior", ".1", *head(image, "renorm_h.gca", "renorm.lta")]
        src = labels(fs(f"wmsa-before-{image[:-4]}", where) / "out.mgz")
        theirs = labels(fs(f"wmsa-{image[:-4]}", ["-wmsa", *where]) / "out.mgz")
        im = volume(IN / image)
        mine = wmsa.relabel(a, im, src, Place(a, matrix(IN / "renorm.lta"), im.shape))
        say(f"-wmsa {image[:-4]}", mine.size, int((mine != theirs).sum()), f" ({int((mine != src).sum())} voxels changed)")  # fmt: skip


def ball(path: Path, centre, radius: float, like) -> None:
    """A closed surface file: FreeSurfer's icosahedron of order 4 as a ball in the surface coordinates of ``like``'s grid."""
    t = (careg.fs_home() / "lib" / "bem" / "ic4.tri").read_text().split("\n")
    n = int(t[0])
    xyz = np.array([x.split()[1:4] for x in t[1 : n + 1]], float)
    m = int(t[n + 1])
    faces = np.array([x.split()[1:4] for x in t[n + 2 : n + 2 + m]], int) - 1
    h = like.header
    info = {"head": np.array([2, 0, 20]), "valid": "1  # volume info valid", "filename": "x.mgz", "volume": np.array(like.shape[:3]),
            "voxelsize": np.array(h.get_zooms()[:3]), "xras": h["Mdc"][0], "yras": h["Mdc"][1], "zras": h["Mdc"][2], "cras": h["Pxyz_c"]}  # fmt: skip
    xyz = xyz / np.sqrt((xyz**2).sum(1, keepdims=True)) * radius + centre
    p = xyz[faces]
    if (np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]) * (p.mean(1) - centre)).sum() < 0:
        faces = faces[:, [0, 2, 1]]
    nib.freesurfer.write_geometry(path, xyz, faces, volume_info=info)


def group_surf() -> None:
    """§5.9 with ``-surf``; ``surfdist.cpp`` built (``../../freesurfer-volume-probe/build.sh``), its name in ``SURFDIST``."""
    a = Atlas(IN / "renorm_h.gca")
    balls = HOME / "balls"
    balls.mkdir(exist_ok=True)
    for image in ("renorm_s.mgh", "r0.mgh", "r1.mgh", "r2.mgh", "g0.mgh", "g1.mgh"):
        # three voxels in ten given as cortex, wherever they lie: some have values like the hypointensities'
        given = IN / f"rs-{image[:-4]}.mgz"
        if not given.is_file():
            first = nib.load(fs(f"wmsa-before-{image[:-4]}", ["-prior", ".1", *head(image, "renorm_h.gca", "renorm.lta")]) / "out.mgz")  # fmt: skip
            v, r = (
                labels(Path(first.get_filename())),
                np.random.default_rng(54).random((32, 32, 32)),
            )
            save(given.name, np.where(r < 0.15, 3, np.where(r < 0.3, 42, v)).astype(np.int32), first.affine)  # fmt: skip
        where = ["-r", str(given), "-nogibbs", "-n", "0", "-prior", ".1", *head(image, "renorm_h.gca", "renorm.lta")]  # fmt: skip
        before = fs(f"wmsa-given-{image[:-4]}", where)
        lab, im = labels(before / "out.mgz"), volume(IN / image)
        for h, x in (("lh", 7), ("rh", -7)):
            ball(balls / f"{h}.ball", (x, 0, 2), 9, nib.load(before / "out.mgz"))
        theirs = fs(f"wmsa-surf-{image[:-4]}", ["-wmsa", "-surf", str(balls), "ball", *where])
        deep = np.zeros(lab.shape, bool)
        for h in ("lh", "rh"):
            subprocess.run([os.environ["SURFDIST"], str(before / "out.mgz"), str(balls / f"{h}.ball"), str(balls / f"{h}.mgz")],
                           check=True, capture_output=True, env=careg.official_env(1, HOME))  # fmt: skip
            deep |= np.asarray(nib.load(balls / f"{h}.mgz").dataobj) < -1.5
        mine = lab.copy()
        count = late.deep_cortex(im, mine, deep)
        mine = wmsa.relabel(a, im, mine, Place(a, matrix(IN / "renorm.lta"), im.shape))
        text = f"{count} voxels interior to surface changed from cortex to WMSA"
        wrong = int((mine != labels(theirs / "out.mgz")).sum()) + (text not in (theirs / "out.txt").read_text())  # fmt: skip
        say(f"-wmsa -surf {image[:-4]}", mine.size + 1, wrong, f" ({count} by the surfaces, {int((mine != lab).sum())} changed, {int(deep.sum())} voxels deep)")  # fmt: skip


def group_two() -> None:
    """§4.14, item 7: ``-bigventricles`` and ``-fcd`` with two inputs whose covariances are not 0."""
    a0 = IN / "renorm2.gca"
    atlas = IN / "corr2.gca"
    several.correlated(a0, atlas)
    a, aff = Atlas(atlas), nib.load(IN / "renorm2a.mgh").affine
    rng = np.random.default_rng(55)
    for pair_ in (("renorm2a", "renorm2b"), ("ta", "tb")):
        given, one = IN / f"r2-{pair_[0]}.mgz", IN / f"two-{pair_[0]}.mgh"
        end = [str(IN / "renorm2.lta"), str(atlas), "out.mgz"]
        if not given.is_file():
            lab = labels(fs(f"two-first-{pair_[0]}", ["-nogibbs", "-nohippo", *[str(IN / f"{x}.mgh") for x in pair_], *end]) / "out.mgz")  # fmt: skip
            vent = np.isin(lab, (4, 43))
            near = np.any([np.roll(np.pad(vent, 4), k, ax)[4:-4, 4:-4, 4:-4] for ax in range(3) for k in range(-4, 5)], 0) & ~vent  # fmt: skip
            save(given.name, np.where(near, rng.choice([2, 3, 10, 41, 42, 51], lab.shape), lab).astype(np.int32), aff)  # fmt: skip
            v = np.where(rng.random(lab.shape) < 0.5, 30, 90) + rng.normal(0, 15, lab.shape)
            save(one.name, np.clip(np.rint(np.where(near, v, volume(IN / f"{pair_[0]}.mgh")[..., 0])), 1, 255).astype(np.uint8), aff)  # fmt: skip
        files = [str(one), str(IN / f"{pair_[1]}.mgh")]
        im = np.concatenate([volume(x) for x in files], 3)
        p = Place(a, matrix(IN / "renorm2.lta"), im.shape)
        where = [
            "-w",
            "1",
            "step",
            "-r",
            str(given),
            "-nogibbs",
            "-n",
            "0",
            "-nohippo",
            *files,
            *end,
        ]
        before = fs(f"two-before-{pair_[0]}", where)
        after = fs(f"two-big-{pair_[0]}", ["-bigventricles", *where])
        lab, theirs = labels(before / "step_post.mgz"), labels(after / "step_post.mgz")
        mine, other = lab.copy(), lab.copy()
        late.big_ventricles(a, im, mine)
        late.big_ventricles(a, im, other, False)
        say(f"-bigventricles, two inputs {pair_[0]}", mine.size, int((mine != theirs).sum()), f" ({int((theirs != lab).sum())} changed; with the variance alone {int((other != theirs).sum())} would differ)")  # fmt: skip
        after = fs(f"two-fcd-{pair_[0]}", ["-fcd", *where])
        lab, theirs = labels(before / "out.mgz"), labels(after / "out.mgz")
        mine = lab.copy()
        line, _ = late.dysplasia(a, im, mine, p)
        wrong = int((mine != theirs).sum()) + (line not in (after / "out.txt").read_text())
        say(f"-fcd, two inputs {pair_[0]}", mine.size + 1, wrong, f" ({int((theirs != lab).sum())} changed, {line})")  # fmt: skip


def group_gradients() -> None:
    """§4.14, item 9; ``gradframes.cpp`` and ``several.cpp`` built, their names in ``GRADFRAMES`` and ``SEVERAL``."""
    tool = os.environ["SEVERAL"]
    several.with_gradients(IN / "renorm_s.gca", IN / "grad.gca")
    a = Atlas(IN / "grad.gca")
    for image in ("renorm_s.mgh", "r0.mgh", "r1.mgh", "g1.mgh", "g2.mgh"):
        d = fs(f"grad-{image[:-4]}", ["-nogibbs", "-nohippo", "-w", "1", "step", *head(image, "grad.gca", "renorm.lta")])  # fmt: skip
        subprocess.run([os.environ["GRADFRAMES"], str(IN / image), str(d / "g.mgz")], check=True, capture_output=True, env=careg.official_env(1, HOME))  # fmt: skip
        im = np.concatenate([volume(IN / image).astype(F), volume(d / "g.mgz").astype(F)], 3)
        p = Place(a, matrix(IN / "renorm.lta"), im.shape)
        lab, sure = several.first(a, im, p, tool, d)
        plain, _ = several.first(Atlas(IN / "renorm_s.gca"), im[..., :1], p, tool, d)
        theirs = labels(d / "step_pre.mgz")
        say(f"an atlas with gradients, {image[:-4]}", int(sure.sum()), int((lab != theirs)[sure].sum()), f" ({int((plain != theirs)[sure].sum())} other than without them)")  # fmt: skip


def group_images() -> None:
    a = Atlas(IN / "renorm_h.gca")
    im = volume(IN / "renorm_s.mgh")
    p = Place(a, matrix(IN / "renorm.lta"), im.shape)
    d = fs("wmsa-probs", ["-wmsa_probs", "w", *head("renorm_s.mgh", "renorm_h.gca", "renorm.lta")])
    mine = probs.hypo(a, p, im.shape[:3])
    say("-wmsa_probs", mine.size, int((np.asarray(nib.load(d / "w.mgz").dataobj) != mine).sum()))
    d = fs("likely", ["-mri", "m.mgz", *head("renorm_s.mgh", "renorm_h.gca", "renorm.lta")])
    mine = probs.likely_image(a, im)[..., 0]
    say("-mri", mine.size, int((np.asarray(nib.load(d / "m.mgz").dataobj) != mine).sum()))
    a = Atlas(IN / "renorm2.gca")
    for pair in (("renorm2a.mgh", "renorm2b.mgh"), ("ta.mgh", "tb.mgh")):
        where = [str(IN / pair[0]), *head(pair[1], "renorm2.gca", "renorm2.lta")]
        d = fs(f"second-{pair[0][:-4]}", ["-normpd", "-write_likelihood", "lik.mgz", *where])
        im = np.concatenate([volume(IN / x) for x in pair], 3).copy()
        p = Place(a, matrix(IN / "renorm2.lta"), im.shape)
        line, k = probs.second_input(a, im, p)
        im[..., 1] = np.clip(im[..., 1].astype(F) * F(k), 0, 255).astype(np.uint8)
        mine = probs.likelihood(a, im, labels(d / "out.mgz"), p)
        theirs = np.asarray(nib.load(d / "lik.mgz").dataobj)
        wrong = int((np.abs(theirs[..., 0] - mine) > 1e-5).sum()) + int((theirs[..., 1] != 0).sum())
        wrong += line not in (d / "out.txt").read_text()
        say(f"-normpd, -write_likelihood {pair[0][:-4]}", mine.size, wrong, " (the density to 1e-5)")  # fmt: skip


def group_several() -> None:
    """Two and three inputs of real numbers; the third's variances so small that the inverse drops it."""
    tool = os.environ["SEVERAL"]
    rng = np.random.default_rng(52)
    aff = nib.load(IN / "renorm2a.mgh").affine
    for name in ("renorm2a", "renorm2b", "ta", "tb"):
        v = volume(IN / f"{name}.mgh")[..., 0].astype(F)
        if not (IN / f"r_{name}.mgh").is_file():
            save(f"r_{name}.mgh", v + rng.normal(0, 3, v.shape).astype(F), aff)
    # a second input with much noise: the two distances then disagree (three_wide)
    if not (IN / "r_noisy.mgh").is_file():
        save("r_noisy.mgh", volume(IN / "tb.mgh")[..., 0] + rng.normal(0, 60, v.shape).astype(F), aff)  # fmt: skip
    if not (IN / "r_third.mgh").is_file():
        save("r_third.mgh", rng.uniform(0, 0.5, v.shape).astype(F), aff)
    for name, small, second in (("three", 0.002, 1), ("three_near", 2.0, 1), ("three_wide", 2.0, 400)):  # fmt: skip
        several.widened(IN / "renorm2.gca", IN / f"{name}.gca", small, second)
    for atlas in ("renorm2", "three", "three_near", "three_wide"):
        for pair in (("renorm2a", "renorm2b"), ("ta", "noisy" if atlas == "three_wide" else "tb")):  # fmt: skip
            names_ = [f"r_{x}.mgh" for x in pair] + (["r_third.mgh"] if atlas != "renorm2" else [])
            files = [str(IN / x) for x in names_]
            d = fs(f"several-{atlas}-{pair[0]}", ["-nogibbs", "-nohippo", "-w", "1", "step", "-write_likelihood", "lik.mgz", *files, str(IN / "renorm2.lta"), str(IN / f"{atlas}.gca"), "out.mgz"])  # fmt: skip
            a = Atlas(IN / f"{atlas}.gca")
            im = np.concatenate([volume(x) for x in files], 3)
            p = Place(a, matrix(IN / "renorm2.lta"), im.shape)
            lab, sure = several.first(a, im, p, tool, d)
            mine = several.cortex(a, im, lab, p)
            theirs = labels(d / "step_cortex.mgz")
            say(f"{atlas} {pair[0]}: the first labelling and cortex against white matter", int(sure.sum()), int((mine != theirs)[sure].sum()), f" ({int((mine != lab).sum())} changed by the second)")  # fmt: skip
            lik = np.asarray(nib.load(d / "lik.mgz").dataobj)[..., 0]
            got = several.likelihood(a, im, labels(d / "out.mgz"), p, tool, d)
            other = several.likelihood(a, im, labels(d / "out.mgz"), p, tool, d, True)
            say(f"{atlas} {pair[0]}: -write_likelihood", lik.size, int((got != lik).sum()), f" (with the plain inverse {int((other != lik).sum())} would)")  # fmt: skip

            if atlas != "three_wide":
                continue
            # §5.6's cortex and §5.7's ventricles on three inputs, each from FreeSurfer's labels before the step
            where = [*files, str(IN / "renorm2.lta"), str(IN / f"{atlas}.gca"), "out.mgz"]
            d = fs(f"several-grow-{pair[0]}", ["-nohippo", "-w", "1", "step", "-prior", "60", "-e", "1", *where])  # fmt: skip
            last = max(d.glob("step_iter*.mgz"), key=lambda q: int(q.stem[9:]))
            lab, theirs = labels(last), labels(d / "step_post.mgz")
            start = lab.copy()
            line, passes = edits.expand_cortex(a, im, lab, p)
            wrong = int((lab != theirs).sum()) + (line[1] not in (d / "out.txt").read_text())
            say(f"{atlas} {pair[0]}: -e, the cortex", lab.size + 1, wrong, f" ({int((start != lab).sum())} voxels changed, {line[1]}, {passes} passes)")  # fmt: skip
            head_ = [
                x for x in (d / "out.txt").read_text().splitlines() if x.startswith("cortex mean")
            ]
            print("   ", head_, line[0])
            before = labels(fs(f"several-plain-{pair[0]}", ["-nohippo", "-nogibbs", "-w", "1", "step", *where]) / "step_post.mgz")  # fmt: skip
            d = fs(f"several-ventricle-{pair[0]}", ["-nohippo", "-nogibbs", "-w", "1", "step", "-expand", *where])  # fmt: skip
            lab, theirs = before.copy(), labels(d / "step_post.mgz")
            text = [edits.expand_ventricle(a, im, lab, p, label) for label in (4, 43)]
            told = [x for x in (d / "out.txt").read_text().splitlines() if x.startswith("ventricle int")]  # fmt: skip
            say(f"{atlas} {pair[0]}: -expand", lab.size, int((lab != theirs).sum()), f" ({int((before != lab).sum())} voxels changed)")  # fmt: skip
            print("   ", told, [x[0] for x in text])


def group_aqueduct() -> None:
    for lab, image in (("aq.mgz", "renorm.mgh"), ("aqras.mgz", "aqt1.mgz"), ("aqras_turned.mgz", "aqt1_turned.mgz")):  # fmt: skip
        d = fs(f"aqueduct-{lab[:-4]}", ["-sa-aqueduct", str(IN / lab), str(IN / image), "out.mgz"])
        im = nib.load(IN / lab)
        byte = im.get_data_dtype() == np.uint8
        a, mine = aqueduct.segment(np.asarray(im.dataobj), im.affine, np.asarray(nib.load(IN / image).dataobj), byte)  # fmt: skip
        first = "Changing" if byte else "Orientation"
        theirs = [x for x in between(d, first, "Writing to") if not x.startswith("SUBJECTS")]
        wrong = sum(x != y for x, y in zip(theirs, mine, strict=False)) + abs(len(theirs) - len(mine))  # fmt: skip
        say(f"-sa-aqueduct {lab[:-4]}", a.size + len(mine), wrong + int((a != labels(d / "out.mgz")).sum()))  # fmt: skip


def pair(name: str, image: str, atlas: str, lta: str, more: list[str], keep: list[str], which: str):
    """FreeSurfer's labels without and with an option (``which``: the file compared), and the second run's lines."""
    where = [*keep, *head(image, atlas, lta)]
    before = fs(f"late-{image[:-4]}-{atlas[:-4]}-{len(keep)}", ["-w", "1", "step", *where])
    after = fs(f"late-{name}-{image[:-4]}-{atlas[:-4]}", ["-w", "1", "step", *more, *where])
    return (
        labels(before / which),
        labels(after / which),
        (after / "out.txt").read_text().splitlines(),
    )


def group_late() -> None:
    rng = np.random.default_rng(53)
    aff = nib.load(IN / "n1.mgh").affine
    if not (IN / "wmseg.mgz").is_file():
        save("wmseg.mgz", rng.choice([0, 4, 5, 110, 199, 200, 250], (32, 32, 32)).astype(np.uint8), aff)  # fmt: skip
        save("other.mgz", rng.choice([0, 2, 3, 4, 24, 41, 42, 43, 7, 8, 46, 47], (32, 32, 32)).astype(np.int32), aff)  # fmt: skip
    keep = ["-nogibbs", "-nohippo"]
    seg = labels(IN / "wmseg.mgz")
    # white matter between putamen and cortex, on files (the small atlases keep the two apart)
    if not (IN / "putamen.mgz").is_file():
        save("putamen.mgz", rng.choice([0, 2, 3, 12, 41, 42, 51], (32, 32, 32), p=[0.75, 0.05, 0.01, 0.08, 0.05, 0.01, 0.05]).astype(np.int32), aff)  # fmt: skip
    for n in (1, 2, 3):
        d = fs(f"late-putamen{n}", ["-sa-insert-wm-bet-putctx", str(IN / "putamen.mgz"), str(n), "out.mgz"])  # fmt: skip
        # (at the volume's edge FreeSurfer reads what lies beyond: FS-52, FS-53)
        mine, count = late.putamen(labels(IN / "putamen.mgz"), n)
        inner = (slice(1, -1),) * 3
        wrong = int((mine != labels(d / "out.mgz"))[inner].sum())
        say(f"-sa-insert-wm-bet-putctx {n}", mine[inner].size, wrong, f" ({count} changed)")
    for image, small in itertools.product(("n1.mgh", "n2.mgh", "n3.mgh", "f3.mgh"), (("mapren_s.gca", "mapren.lta"), ("mixed.gca", "mapren.lta"))):  # fmt: skip
        im = volume(IN / image)
        # §5.4: the first labelling is the snapshot before cortex against white matter
        lab, theirs, said = pair("wm", image, *small, ["-wm", str(IN / "wmseg.mgz")], keep, "step_pre.mgz")  # fmt: skip
        a = Atlas(IN / small[0])
        p = Place(a, matrix(IN / small[1]), im.shape)
        mine = lab.copy()
        count, _ = late.white_from(a, mine, seg, p)
        wrong = int((mine != theirs).sum()) + (f"{count} labels changed to wm" not in said)
        say(f"-wm {image[:-4]} {small[0][:-4]}", mine.size + 1, wrong, f" ({count} changed)")
        # §5.16: the labels before cortex against white matter, from the log densities of an atlas of mixed priors
        d = fs(f"late-mixture-{image[:-4]}-{small[0][:-4]}", ["-w", "1", "step", *keep, *head(image, *small)], USE_PARTIAL_VOLUME_STUFF="1")  # fmt: skip
        plain, mine, sure = late.mixtures(a, im, p)
        theirs = labels(d / "step_pre.mgz")
        wrong = int((plain != lab)[sure].sum()) + int((mine != theirs)[sure].sum())
        say(f"USE_PARTIAL_VOLUME_STUFF {image[:-4]} {small[0][:-4]}", 2 * int(sure.sum()), wrong, f" ({int((mine != plain)[sure].sum())} changed, {int((~sure).sum())} left out)")  # fmt: skip
        # §5.10 where nodes lack classes: the global means decide (FS-1428); half the voxels get values like cortex, the labels stay
        given, gray = f"rf-{small[0][:-4]}-{image[:-4]}.mgz", f"f-{small[0][:-4]}-{image}"
        if not (IN / given).is_file():
            save(given, lab.astype(np.int32), aff)
            v = np.where(rng.random(lab.shape) < 0.5, rng.normal(60, 9, lab.shape), im[..., 0])
            save(gray, np.clip(np.rint(v), 1, 255).astype(np.uint8) if im.dtype == np.uint8 else v.astype(F), aff)  # fmt: skip
        gim = volume(IN / gray)
        before, theirs, said = pair("fcd", gray, *small, ["-fcd"], ["-r", str(IN / given), "-n", "0", *keep], "out.mgz")  # fmt: skip
        mine = before.copy()
        line, passes = late.dysplasia(a, gim, mine, p)
        told = [f"iter 0: {k} changed" for k in passes]
        wrong = int((mine != theirs).sum()) + (line not in said) + (told != [x for x in said if x.startswith("iter 0:")])  # fmt: skip
        say(f"-fcd {image[:-4]} {small[0][:-4]}", mine.size + 1 + len(told), wrong, f" ({int((mine != before).sum())} changed; {told})")  # fmt: skip
        if small[0] != "mapren_s.gca":
            continue
        # §5.8, from given labels (-r): the ventricles among other tissues whose values are partly like theirs
        given, grown = f"rv-{image[:-4]}.mgz", f"v-{image}"
        if not (IN / given).is_file():
            vent = np.isin(lab, (4, 43))
            near = np.any([np.roll(np.pad(vent, 4), k, ax)[4:-4, 4:-4, 4:-4] for ax in range(3) for k in range(-4, 5)], 0) & ~vent  # fmt: skip
            tissue = rng.choice([2, 3, 10, 41, 42, 51, 5, 44, 0], lab.shape)
            v = np.where(rng.random(lab.shape) < 0.5, 18, 90) + rng.normal(0, 7, lab.shape)
            save(given, np.where(near, tissue, lab).astype(np.int32), aff)
            v = np.where(near, v, im[..., 0])
            save(grown, np.clip(np.rint(v), 1, 255).astype(np.uint8) if im.dtype == np.uint8 else v.astype(F), aff)  # fmt: skip
        gim = volume(IN / grown)
        lab, theirs, said = pair("big", grown, *small, ["-bigventricles"], ["-r", str(IN / given), *keep], "step_post.mgz")  # fmt: skip
        mine = lab.copy()
        mean, sd, added = late.big_ventricles(a, gim, mine)
        told = [x for x in said if "expanding ventricles" in x or "ventricular labels" in x]
        say(f"-bigventricles {grown[:-4]}", mine.size, int((mine != theirs).sum()), f" ({int((mine != lab).sum())} changed, FreeSurfer {int((lab != theirs).sum())}; {told}; {mean:.1f} {sd:.1f} {added})")  # fmt: skip
    for image in ("renorm_s.mgh", "r0.mgh", "r1.mgh", "r2.mgh", "g1.mgh"):
        im = volume(IN / image)
        for n in (1, 2, 3):
            lab, theirs, said = pair(f"putamen{n}", image, "renorm_s.gca", "renorm.lta", ["-insert-wm-bet-putctx", str(n)], keep, "out.mgz")  # fmt: skip
            mine, count = late.putamen(lab, n)
            wrong = int((mine != theirs).sum()) + (f"#INSERT_WM_BET_PUTCTX {count} putamen voxels changed to WM" not in said)  # fmt: skip
            say(f"-insert-wm-bet-putctx {n} {image[:-4]}", mine.size + 1, wrong, f" ({count} changed)")  # fmt: skip
        for i, m, n in ((0, 0, 1), (3, 0, 1), (-1, 40, 2), (5, 0, 3)):
            lab, theirs, said = pair(f"vents{i}_{m}_{n}", image, "renorm_s.gca", "renorm.lta", ["-vent-fix", str(i), str(m), str(n)], keep, "out.mgz")  # fmt: skip
            mine = lab.copy()
            lines = late.holes(mine, im[..., 0], i, m, n, nib.load(IN / image).affine)
            at = said.index(lines[0]) if lines[0] in said else len(said)
            wrong = int((mine != theirs).sum()) + sum(x != y for x, y in zip(lines, said[at : at + len(lines)] + [None] * len(lines), strict=False))  # fmt: skip
            say(f"-vent-fix {i} {m} {n} {image[:-4]}", mine.size + len(lines), wrong, f" ({int((mine != lab).sum())} changed)")  # fmt: skip
        # §5.1, seen in the first labelling
        lab, theirs, _ = pair("nowmsa", image, "renorm_h.gca", "renorm.lta", ["-nowmsa"], keep, "step_pre.mgz")  # fmt: skip
        a = Atlas(IN / "renorm_h.gca")
        late.without_hypo(a)
        plain, _, sure = late.mixtures(a, im, Place(a, matrix(IN / "renorm.lta"), im.shape))
        say(f"-nowmsa {image[:-4]}", int(sure.sum()), int((plain != theirs)[sure].sum()), f" ({int((lab != theirs).sum())} changed)")  # fmt: skip
        lab, theirs, said = pair("fcd", image, "renorm_h.gca", "renorm.lta", ["-fcd"], keep, "out.mgz")  # fmt: skip
        a = Atlas(IN / "renorm_h.gca")
        mine = lab.copy()
        line, passes = late.dysplasia(a, im, mine, Place(a, matrix(IN / "renorm.lta"), im.shape))
        told = [f"iter 0: {k} changed" for k in passes]
        have = [x for x in said if x.startswith("iter 0:")]
        wrong = int((mine != theirs).sum()) + (line not in said) + (told != have)
        say(f"-fcd {image[:-4]}", mine.size + 1 + len(told), wrong, f" ({int((mine != lab).sum())} changed; {told}, {have})")  # fmt: skip
        other = labels(IN / "other.mgz")
        for name, args, given, which in (("from", ["-insert-from-seg", str(IN / "other.mgz"), "3", "41", "43"], other, (3, 41, 43)),
                                         ("cblum", ["-cblum-from-seg", str(IN / "other.mgz")], np.where(other == 24, 0, other), (7, 8, 46, 47))):  # fmt: skip
            lab, theirs, said = pair(
                name, image, "renorm_s.gca", "renorm.lta", args, keep, "out.mgz"
            )
            mine, count = late.from_other(lab, given, which)
            wrong = int((mine != theirs).sum()) + (f"MRIinsertFromSeg() changed {count}" not in said)  # fmt: skip
            say(f"-{args[0][1:]} {image[:-4]}", mine.size + 1, wrong, f" ({count} changed)")


def main() -> int:
    names(careg.fs_home() / "FreeSurferColorLUT.txt")
    inputs()
    groups = {k[6:]: f for k, f in globals().items() if k.startswith("group_")}
    for k in sys.argv[1:] or groups:
        groups[k]()
    print(f"DONE: {len(BAD)} comparisons with a difference", *BAD)
    return 1 if BAD else 0


if __name__ == "__main__":
    raise SystemExit(main())
