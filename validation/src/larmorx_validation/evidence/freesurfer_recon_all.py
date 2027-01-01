# SPDX-License-Identifier: Apache-2.0
"""recon-all itself: a whole head from one image, every step on the files of the step before, FreeSurfer 8.2.0's recorded run beside the
clean room's. With ``reproduce`` the clean room ends at FreeSurfer's files. By default several programs go quicker ways and correct defects, and
small differences add up along some 190 steps: what the page shows is how far apart the two end, with FreeSurfer's own spread (its run on the same
image with a hundredth of the voxels one grey level up or down) as the yardstick.

The numbers of every head come from ``validation/investigations/freesurfer-cleanroom-recon-all/heads.json`` (``heads.py --json``), the times
from ``validation/investigations/freesurfer-recon-all-times``; the examples run the clean room's ``recon-all`` once more, for the figures cache."""

from __future__ import annotations

import csv
import json
import os
import re
import shutil
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from larmorx_validation.evidence import common, core, surface_cut
from larmorx_validation.evidence import freesurfer_clean_room as clean
from larmorx_validation.evidence import freesurfer_cortex_page as cortex_page
from larmorx_validation.evidence import freesurfer_page as page
from larmorx_validation.evidence import freesurfer_step as fs
from larmorx_validation.evidence import freesurfer_surface as cortex
from larmorx_validation.evidence.freesurfer_clean_room import Layer, Program
from larmorx_validation.evidence.freesurfer_step import Side
from larmorx_validation.figures import cache as fcache
from larmorx_validation.figures.core import sha256

TOOL = "freesurfer-recon-all"
SCRIPT = "recon-all"
ORIGINAL = fs.original_name(SCRIPT)
PROGRAMS = [Program(SCRIPT, "freesurfer-recon-all-clean-room", replica="freesurfer-recon-all")]
HEADS = "validation/investigations/freesurfer-cleanroom-recon-all/heads.json"
TIMES = "validation/investigations/freesurfer-recon-all-times"
WHOLE = f"{TIMES}/whole-command.json"
THREADS = (1, 4, 8)
SIDES = [
    Side("fs", "original", 4),
    Side("clean-fix", "clean-room", 8, "fix"),
    Side("clean", "clean-room", 8),
]
HEMI = "lh"
#: What an example keeps of a finished head, and what of FreeSurfer's run is shown beside it.
KEPT = {f: f"mri/{f}" for f in ("orig.mgz", "aseg.mgz")} | {f"{HEMI}.{f}": f"surf/{HEMI}.{f}" for f in ("white", "pial", "thickness")}  # fmt: skip
KEPT |= {f"{HEMI}.aparc.annot": f"label/{HEMI}.aparc.annot"}
SHOWN = {f: f"mri/{f}" for f in ("orig.mgz", "T1.mgz", "brainmask.mgz")}
STRUCTURES = (
    ("Thalamus", (10, 49)), ("Caudate", (11, 50)), ("Putamen", (12, 51)), ("Pallidum", (13, 52)), ("Hippocampus", (17, 53)), ("Amygdala", (18, 54)),
    ("Accumbens", (26, 58)), ("Lateral ventricles", (4, 43)), ("Cerebellum, cortex", (8, 47)), ("Cerebellum, white matter", (7, 46)), ("Brain stem", (16,)),
)  # fmt: skip


@dataclass(frozen=True)
class Spread:
    """How far two runs on a head lie apart, from ``heads.json``; left and right hemisphere where there are two."""

    aseg: float  # % of the voxels
    dice: float
    white: tuple[float, float]
    white95: tuple[float, float]
    outer: tuple[float, float]
    outer95: tuple[float, float]
    thickness: tuple[float, float]  # by region, the mean size of the difference
    bias: tuple[float, float]
    volumes: float  # the median region of aseg.stats, %

    @classmethod
    def of(cls, row: dict) -> Spread:
        return cls(**{k: tuple(v) if isinstance(v, list) else v for k, v in row["numbers"].items() if k != "r"})  # fmt: skip


def heads(ctx: core.Context) -> dict:
    return json.loads((ctx.repo / HEADS).read_text(encoding="utf-8"))


# ------------------------------------------------------------------------------------- the runs


def images(run: str) -> tuple[str, list[Path]]:
    """The subject of a recorded run and its T1-weighted image, then its T2-weighted one, from the run's own command line."""
    done = page.finished(run, "scripts/recon-all.done")
    words = re.search(r"^CMDARGS (.*)$", done.read_text(errors="replace"), re.M)[1].split()
    return done.parents[1].name, [Path(words[i + 1]) for o in ("-i", "-T2") for i, w in enumerate(words) if w == o]  # fmt: skip


def whole(ctx: core.Context, run: str, sides: list[Side]):
    """A whole head: FreeSurfer's files as its recorded run left them, the clean room's ``recon-all`` run once a side."""
    subject, (t1, *t2) = images(run)
    second = [w for x in t2 for w in ("-T2", str(x), "-T2pial")]

    def go(e: fcache.Entry) -> None:
        repo, home = ctx.repo, clean.installation()
        (e.dir / "in").mkdir(exist_ok=True)
        for x in (t1, *t2):
            e.input(x.name, x)
        for name, rel in SHOWN.items():
            shutil.copyfile(e.input(name, page.finished(run, rel)), e.dir / "in" / name)
        for s in sides:
            (e.dir / s.label).mkdir(exist_ok=True)
            if s.who == "original":
                for name, rel in KEPT.items():
                    shutil.copyfile(e.input(f"fs/{name}", page.finished(run, rel)), e.dir / s.label / name)  # fmt: skip
                # (no time: the recorded run had other work beside it)
                e.runs.append(fcache.Run(s.label, [SCRIPT, "-s", subject, "-i", t1.name, "-all", "-no-v8"], {}, 0, 0.0))  # fmt: skip
                continue
            work = Path(os.environ.get("LARMORX_EVIDENCE_WORK") or e.dir / "work") / e.case
            shutil.rmtree(work, ignore_errors=True)
            (work / "tmp").mkdir(parents=True)
            argv, own = fs.command(repo, s, [SCRIPT, "-s", subject, "-i", str(t1), *second, "-all", "-no-v8", "-openmp", str(s.threads)])  # fmt: skip
            env = {"PATH": "/usr/bin:/bin", "FREESURFER_HOME": str(home), "SUBJECTS_DIR": str(work), "HOME": str(work), "TMPDIR": str(work / "tmp"), **own}  # fmt: skip
            r = e.run(s.label, argv, env=env, unset=list(os.environ), cwd=work)
            r.env = {k: v for k, v in r.env.items() if k.startswith("LARMORX_")}
            for name, rel in KEPT.items():
                shutil.copyfile(work / subject / rel, e.dir / s.label / name)
            shutil.rmtree(work)
        e.finish(versions=fs.versions(repo, sides), step_argv=[SCRIPT, "-s", subject, "-i", t1.name, "-all", "-no-v8"], load=os.getloadavg()[0])  # fmt: skip

    return fcache.entry(ctx.figures_context(), TOOL, f"whole-{page.head_of(run)}", f"recon-all on {run}: FreeSurfer 8.2.0's recorded run and LARMORX's clean room", go)  # fmt: skip


def command(run: str) -> str:
    subject, (t1, *t2) = images(run)
    more = f" -T2 {t2[0].name} -T2pial" if t2 else ""
    return f"{SCRIPT} -s {subject} -i {t1.name}{more} -all -no-v8"


# ------------------------------------------------------------------- a surface on another's vertices


def nearest(p: np.ndarray, q: np.ndarray, g: np.ndarray, many: int = 48) -> tuple[np.ndarray, np.ndarray, np.ndarray]:  # fmt: skip
    """For each point the nearest place on a surface (``q``, its faces ``g``): the place, its face's corners and their weights there.
    Looked for among the ``many`` faces whose middles are nearest."""
    from scipy.spatial import cKDTree

    p, tri = p.astype(np.float64), q[g].astype(np.float64)
    _, near = cKDTree(tri.mean(1)).query(p, k=many, workers=-1)
    best = np.full(len(p), np.inf)
    face, weight = np.zeros(len(p), dtype=np.int64), np.zeros((len(p), 3))

    def dot(u: np.ndarray, v: np.ndarray) -> np.ndarray:
        return np.einsum("ij,ij->i", u, v)

    def offer(w: np.ndarray, f: np.ndarray, ok: np.ndarray | None = None) -> None:
        d = np.linalg.norm(np.einsum("ij,ijk->ik", w, tri[f]) - p, axis=1)
        better = d < best if ok is None else ok & (d < best)
        best[better], face[better], weight[better] = d[better], f[better], w[better]

    for f in near.T:
        a, b, c = tri[f, 0], tri[f, 1], tri[f, 2]
        for i, j, start, end in ((0, 1, a, b), (1, 2, b, c), (2, 0, c, a)):
            e = end - start
            t = np.clip(dot(p - start, e) / np.maximum(dot(e, e), 1e-30), 0, 1)
            w = np.zeros((len(p), 3))
            w[:, i], w[:, j] = 1 - t, t
            offer(w, f)
        n = np.cross(b - a, c - a)
        size = np.maximum(dot(n, n), 1e-30)
        v, u = dot(np.cross(p - a, c - a), n) / size, dot(np.cross(b - a, p - a), n) / size
        offer(np.stack([1 - u - v, v, u], 1), f, (u >= 0) & (v >= 0) & (u + v <= 1))
    return np.einsum("ij,ijk->ik", weight, tri[face]), g[face], weight


# ----------------------------------------------------------------------------------- the examples


def millimetres(v: tuple[float, float]) -> str:
    return f"{v[0]:.2f} and {v[1]:.2f} mm"


def structures(ex_id: str, v: dict[str, np.ndarray]) -> dict:
    """Each structure's volume in both segmentations and how much of it they share."""
    rows = []
    for name, labels in STRUCTURES:
        a, b = (np.isin(v[k], labels) for k in ("fs", "clean-fix"))
        n, m = int(a.sum()), int(b.sum())
        rows.append({"head": name, "sub": "both sides" if len(labels) == 2 else "", "cells": [
            {"text": f"{n / 1000:.2f} mL"}, {"text": f"{m / 1000:.2f} mL"}, {"text": f"{100 * (m - n) / n:+.1f} %"}, {"text": f"{2 * int((a & b).sum()) / (n + m):.3f}"}]})  # fmt: skip
    return common.table(
        f"{ex_id}-structures", f"The structures' volumes, clean room against the original: {ORIGINAL}",
        ["Structure", {"label": "FreeSurfer", "num": True}, {"label": "clean room", "num": True}, {"label": "difference", "num": True}, {"label": "Dice: the share in both", "num": True}],
        rows, "Counted in `aseg.mgz`, voxels of 1 mm. The tables of `stats/` weigh a structure's border voxels by what lies beside them, so their volumes are a little different from these.",
    )  # fmt: skip


def segmentation(ctx: core.Context, run: str, *, title: str, summary: str, shows: str) -> tuple[dict, object]:  # fmt: skip
    from scipy import ndimage

    entry = whole(ctx, run, SIDES)
    d, head, ex_id = entry.dir, page.head_of(run), f"volumes-{run.split('-')[0]}"
    first = clean.read(d / "in/orig.mgz")
    if not all(np.array_equal(first, clean.read(d / s.label / "orig.mgz")) for s in SIDES):
        raise ValueError(f"{run}: another image at the start")
    brain = ndimage.binary_dilation(clean.read(d / "in/brainmask.mgz") > 1, iterations=2)
    v = {s.label: clean.read(d / s.label / "aseg.mgz") for s in SIDES}
    data = heads(ctx)
    own = Spread.of(data["freesurfer"])

    def verdict(x: dict) -> dict:
        if x["kind"] == "check":
            return {"verdict": "within-variability", "reason": "With `reproduce` the volume is FreeSurfer's, so this is the comparison above once more: what the default's quicker ways and corrected defects change."}  # fmt: skip
        part = 100 * float((v[x["a"]] != v[x["b"]]).mean())
        near = round(part, 2) <= round(own.aseg, 2)
        return {"verdict": "within-variability" if near else "open",
                "reason": f"Another label at {part:.2f} % of the head's voxels, nearly all of them at the border between two structures. FreeSurfer's own run on this image with a hundredth of the voxels one grey level up or down gives another label at {own.aseg:.2f} %."}  # fmt: skip

    table = structures(ex_id, v)
    ex = clean.volumes(
        ctx, ex_id=ex_id, tool=TOOL, program=SCRIPT, entry=entry, sides=SIDES, head=head, base=Layer("orig", "orig.mgz", "the image", "what goes in, on FreeSurfer's grid of 1 mm voxels"), layers=[], out="aseg.mgz",
        title=title, summary=summary, shows="", command=command(run), view="slices", plane="coronal", caption="the crosshair in the hippocampus.", facts=[], unit="label", region=brain,
        at=lambda a: clean.most(np.isin(a["fs"], (17, 53)), "coronal"), verdict=verdict, tables=[table],
        where={"label": "Call", "text": "the whole of recon-all's classic stream: FreeSurfer's own recorded run, and the clean room's one call on its own files"},
    )  # fmt: skip
    share = {k: 100 * float((v[k] != v["fs"]).mean()) for k in ("clean-fix", "clean")}
    ex["shows"]["text"] = shows.format(part=f"{share['clean-fix']:.2f}", own=f"{own.aseg:.2f}", reproduce=f"{share['clean']:.2f}")  # fmt: skip
    ex["facts"] = [x for x in ex["facts"] if x["label"] != "Seconds"]
    ex["metrics_note"] = ex["metrics_note"].split(" The record's threshold")[0]
    return ex, entry


def hemisphere(ctx: core.Context, run: str, sides: list[Side], *, title: str, summary: str, shows: str, near: bool, why: str, both: bool = True) -> tuple[dict, object]:  # fmt: skip
    """The left hemisphere's two surfaces, thickness and regions: FreeSurfer's, and the clean room's read at the place of its surface that is
    nearest to each of FreeSurfer's vertices (two runs that part anywhere end with other vertices). ``both``: the outer surface and the
    thickness too, else the white surface alone."""
    import nibabel.freesurfer as nfs

    entry = whole(ctx, run, SIDES)
    d, head, ex_id = entry.dir, page.head_of(run), f"surfaces-{run.split('-')[0]}"
    m = clean.mesh(run, HEMI)
    data = heads(ctx)
    ours = Spread.of(data["heads"][head])
    runs, outer, same = {}, {}, {}
    _, table, names = nfs.read_annot(str(d / "fs" / f"{HEMI}.aparc.annot"))
    for s in sides:
        at = d / s.label
        white, faces = fs.surface(at / f"{HEMI}.white")
        pial, _ = fs.surface(at / f"{HEMI}.pial")
        thick = fs.curvature(at / f"{HEMI}.thickness")
        region = nfs.read_annot(str(at / f"{HEMI}.aparc.annot"))[0]
        if s.label != "fs" and not (np.array_equal(faces, m.faces) and len(white) == len(m.white)):
            place, corners, w = nearest(m.white, white, faces)
            heaviest = np.take_along_axis(corners, w.argmax(1)[:, None], 1)[:, 0]
            thick, region = np.einsum("ij,ij->i", w, thick[corners]), region[heaviest]
            white, pial = place, nearest(fs.surface(d / "fs" / f"{HEMI}.pial")[0], pial, faces)[0]
        runs[s.label] = {"position": white.astype("<f4"), "thickness": thick.astype("<f4"), "region": region.astype("<f4")}  # fmt: skip
        outer[s.label] = pial.astype("<f4")
    own = runs["fs"]
    thick_enough = own["thickness"] > 1.5
    same = {k: 100 * float((v["region"] == own["region"]).mean()) for k, v in runs.items()}
    sf = cortex_page.compact(ctx, m, exact=("region",))
    if both:
        sf.shape("pial-fs", "FreeSurfer's outer surface", outer["fs"])
        sf.shape("pial-clean", "the clean room's outer surface", outer["clean-fix"])
        sf.paint("thickness", "Thickness", None, 4.5, "sequential", "mm", "from the white to the outer surface, in each run", instead="folds")  # fmt: skip
    colors = {k: (*(int(c) for c in table[k][:3]), names[k].decode()) for k in range(len(names)) if (own["region"] == k).any() and names[k] != b"unknown"}  # fmt: skip
    sf.paint("region", "Regions", None, 1.0, "regions", "", "the regions of the Desikan-Killiany atlas, in each run", instead="folds", colors=colors)  # fmt: skip
    m.fold(sf)
    cortex_ = own["region"] > 0
    far = {k: np.linalg.norm(v["position"].astype(np.float64) - own["position"], axis=1) for k, v in runs.items()}  # fmt: skip
    told = {
        "mean": f"{far['clean-fix'][cortex_].mean():.2f}", "half": f"{np.median(far['clean-fix'][cortex_]):.2f}", "most": f"{100 * float((far['clean-fix'][cortex_] < 0.5).mean()):.0f}",
        "regions": f"{same['clean-fix']:.0f}", "thick": f"{np.abs(runs['clean-fix']['thickness'] - own['thickness'])[cortex_].mean():.2f}", "white": millimetres(ours.white),
    }  # fmt: skip

    def judge(x: dict) -> dict | None:
        if all(q["identical"] for q in x["metrics"].values()):
            return None
        if x["kind"] == "check":
            return {"verdict": "within-variability" if near else "open", "reason": "With `reproduce` the surface is FreeSurfer's, so this is the comparison with FreeSurfer once more: what the default's quicker ways and corrected defects change along some 190 steps."}  # fmt: skip
        mm = x["maps"]["position"]["mean"]
        return {"verdict": "within-variability" if near else "open", "reason": f"The white surfaces lie {mm:.2f} mm apart on average over this hemisphere. {why}"}  # fmt: skip

    box = [outer["fs"], outer["clean-fix"]] if both else [own["position"], runs["clean-fix"]["position"]]  # fmt: skip
    borders = [surface_cut.Line("shapes:pial-fs", "FreeSurfer, outer surface", "original"), surface_cut.Line("shapes:pial-clean", "clean room, outer surface", "clean-room")]  # fmt: skip
    cut = surface_cut.Cut(
        [surface_cut.Image("T1", "The head", "FreeSurfer's evened image of the head (`T1.mgz`), within 5 mm of the brain", d / "in/T1.mgz", (0.0, 130.0), brain=d / "in/brainmask.mgz")],
        [surface_cut.Line("fs", "FreeSurfer, white surface", "original"), surface_cut.Line("clean-fix", "clean room, white surface", "clean-room"), *(borders if both else [])],
        fields=(40, 90), around=box,
        note="Both borders of the cortex on the head itself: the inner line between white and grey matter, the outer one at the brain's edge." if both else "The border between white and grey matter as each run placed it, on the head itself.",
    )  # fmt: skip
    outs = [
        cortex.Out("position", f"surf/{HEMI}.white", "position", "White surface", "mm", "its place in the head", "How far the other run's white surface lies from each vertex"),
        cortex.Out("thickness", f"surf/{HEMI}.thickness", "value", "Thickness", "mm", "the cortex's thickness there", "The two thicknesses' difference, A − B"),
    ]  # fmt: skip
    if not both:
        outs = outs[:1]
        for x in runs.values():
            del x["thickness"]
    paint = "thickness" if both else "region"
    wanted = np.where(cortex_ & thick_enough, far["clean-fix"], 0)
    ex = cortex.example(
        ctx, ex_id=ex_id, program=SCRIPT, tool=TOOL, entry=entry, sides=sides, head=head, hemi=HEMI, faces=m.faces, sf=sf,
        source=("the folds", "FreeSurfer's hemisphere, inflated", {}, "inflated"), outs=outs, runs=runs, effect=None, shape="inflated", paint=paint,
        vertex=clean.facing(m, wanted if not near else np.where(wanted > 0, 1.0, 0.0)), title=title, summary=summary, shows="", command=command(run),
        note=f"FreeSurfer's {len(m.white):,} vertices; the clean room's surface has others, so it is read at its place nearest to each of them: Δ is that place less the vertex{", or the thickness there less the vertex's" if both else ""}. With `reproduce` the vertices are FreeSurfer's own. The table of the heads measures both ways, over both hemispheres.",
        caption=f"The left hemisphere, inflated, from its outer side, painted with {'the thickness of the cortex' if both else 'the regions of the atlas'}.",
        facts=[{"label": "Regions", "text": f"{same['clean-fix']:.1f} % of the vertices have the same region of the Desikan-Killiany atlas in both runs"}],
        where={"label": "Call", "text": "the whole of recon-all's classic stream: FreeSurfer's own recorded run, and the clean room's one call on its own files"},
        cut=cut, judge=judge, times="Both programs: [speed](#speed)",
    )  # fmt: skip
    ex["shows"]["text"] = shows.format(**told)
    return ex, entry


# -------------------------------------------------------------------------------------- the tables

#: Every head of the table: its key in ``heads.json`` and what it is (``ds000114`` states no licence for its images: numbers alone).
ROWS = (
    ("ds000005-sub-01", "an adult, 3 T"),
    ("ds000114-test", "an adult, the first of two sessions"),
    ("ds000114-retest", "the same person, the second session"),
    ("ds000228-sub-pixar008", "a child of three and a half years"),
    ("ds002422-sub-02", "an adult, 1.5 T, large ventricles"),
    ("ds005003-sub-RS001", "an adult with a glioma"),
    ("ds005454-sub-16", "an adult, a denoised image whose right side is hard to segment"),
    ("ds004173-sub-603309", "an adult asked to move in the scanner"),
    ("ds000256-sub-CTS203", "a child who moved, with a T2-weighted image"),
    ("ds000114-base", "the template of both sessions"),
    ("ds000114-long", "the first session again, from that template"),
)


#: What the record's groups of calls hold, in words (those whose name does not say it).
GROUPS = {"alone": "each flag by itself", "all2": "each flag after `-all`", "flags": "the rarer flags, by themselves and after `-all`", "edits": "heads with a person's own corrections",
          "batch": "`-sbatch`, the call given to a cluster's queue", "restart": "`-restart`, the later steps again from a kept folder", "age": "files of other ages: what is done again"}  # fmt: skip


def two(v: tuple[float, float], digits: int = 2) -> dict:
    return {"text": f"{v[0]:.{digits}f} / {v[1]:.{digits}f}"}


def cells(s: Spread) -> list[dict]:
    return [{"text": f"{s.aseg:.2f} %"}, two(s.white), two(s.outer), two(s.thickness), {"text": f"{s.volumes:.1f} %"}]  # fmt: skip


def inside(a: Spread, b: Spread) -> bool:
    """Whether the distances of ``a`` are no larger than those of ``b``, both hemispheres together, to a hundredth of a millimetre."""
    at = lambda s: (round(s.aseg, 2), *(round(sum(v) / 2, 2) for v in (s.white, s.outer, s.thickness)))  # noqa: E731  # fmt: skip
    return all(x <= y for x, y in zip(at(a), at(b), strict=True))


def every_head(ctx: core.Context) -> dict:
    data = heads(ctx)
    yard = Spread.of(data["freesurfer"])
    rows = []
    for key, what in ROWS:
        ours = Spread.of(data["heads"][key])
        own = Spread.of(data["own"][key]) if key in data["own"] else None
        near = inside(ours, yard)
        if key == "ds000005-sub-01":
            said = "no farther than" if near else "farther than"
            said += " FreeSurfer's own spread on this head, below"
        elif near:
            said = "no farther than FreeSurfer's own spread on ds000005"
        elif own:
            said = f"farther; the clean room's own spread on this head: {own.white[0]:.2f} / {own.white[1]:.2f} mm (white surface)"
        else:
            said = "a little farther than FreeSurfer's own spread on ds000005"
        rep = data["reproduce"].get(key)
        exact = rep is not None and not rep["others"]
        rows.append({"head": key.replace("-", " ", 1), "sub": what, "cells": [*cells(ours), {"text": said}, {"text": f"all {rep['files'] - rep['stats']} files" if rep else "not run"}],
                     **({"verdict": "bit-identical" if exact else "open"} if rep else {})})  # fmt: skip
    rows.append({"head": "**FreeSurfer against itself**", "sub": "ds000005, the yardstick", "cells": [*cells(yard), {"text": "a hundredth of the image's voxels one grey level up or down"}, {"text": ""}]})  # fmt: skip
    for key, row in data["own"].items():
        rows.append({"head": "The clean room against itself", "sub": key.replace("-", " ", 1), "cells": [*cells(Spread.of(row)), {"text": "the same small change"}, {"text": ""}]})  # fmt: skip
    return common.table(
        "heads", f"Every head from its image alone, clean room against the original: {ORIGINAL}",
        ["Head", {"label": "aseg: voxels with another label", "num": True}, {"label": "white surface, mm, left / right", "num": True}, {"label": "outer surface, mm", "num": True},
         {"label": "thickness of a region, mm", "num": True}, {"label": "volume of a structure", "num": True}, "Beside the yardstick", "With reproduce: volumes, surfaces, maps, labels"],
        rows, "The clean room by default, both runs on their own files from the first step to the last. Surfaces: the average distance from a vertex to the nearest place on the other surface, both ways; the outer one as the T1-weighted image alone gives it. Thickness: the average size of the difference "
        "over the 34 regions of `aparc.stats`. Volume: the median difference over the structures of `aseg.stats`. FreeSurfer's own spread takes some hours a head: so far it is measured on one. The yardstick's column looks at the labels, the surfaces and the thickness, each as the average of both hemispheres. The last column: the clean room's second run on each head, with `--upstream-defects reproduce`; its volumes, surfaces, maps, annotations and labels hold FreeSurfer's numbers, every one. So do its tables but for one value, the estimated intracranial volume (in `aseg.stats` with its two ratios), which comes from LARMORX's own Talairach step. ds000114 states no licence for its images; its numbers alone are shown.",
    )  # fmt: skip


def times(ctx: core.Context) -> dict:
    return json.loads((ctx.repo / WHOLE).read_text(encoding="utf-8"))


def whole_times(ctx: core.Context) -> dict:
    rows = []
    for r in times(ctx)["whole"]:
        a, b = r["freesurfer"], r["clean_room"]
        rows.append({"head": r["name"], "sub": r["what"], "cells": [
            *({"text": f"{a[str(n)]:,}" if str(n) in a else "–"} for n in THREADS), *({"text": f"{b[str(n)]:,}" if str(n) in b else "–"} for n in THREADS),
            *({"text": f"{a[str(n)] / b[str(n)]:.0f} times" if str(n) in a and str(n) in b else "–"} for n in THREADS)]})  # fmt: skip
    return common.table(
        "times", f"Seconds from the image to the last table, clean room against the original: {ORIGINAL}",
        ["Head and computer", *({"label": f"{who}{n} thread{'s' if n > 1 else ''}", "num": True} for who in ("FreeSurfer, ", "clean room, ", "faster on ") for n in THREADS)],
        rows, "The same runs as above, on four threads too.",
    )  # fmt: skip


def step_times(ctx: core.Context) -> dict:
    """The programs that take FreeSurfer longest, all their calls in one head together."""
    with (ctx.repo / TIMES / "ds000005-sub-01.csv").open(encoding="utf-8", newline="") as fp:
        steps = list(csv.DictReader(fp))
    new = times(ctx)["mri_ca_register"]["ds000005-sub-01"]
    sums: dict[str, list[float]] = {}
    calls: dict[str, int] = {}
    for r in steps:
        own = [float(r[f"clean_room_{n}_s"]) for n in THREADS]
        if r["program"] == "mri_ca_register":
            own = [new[str(n)] for n in THREADS]
        v = [*(float(r[f"freesurfer_{n}_s"]) for n in THREADS), *own]
        sums[r["program"]] = [a + b for a, b in zip(sums.get(r["program"], [0.0] * 6), v, strict=True)]  # fmt: skip
        calls[r["program"]] = calls.get(r["program"], 0) + 1
    first = sorted(sums, key=lambda k: -sums[k][0])[:10]
    rest = [k for k in sums if k not in first]

    def row(head: str, sub: str, v: list[float]) -> dict:
        return {"head": head, "sub": sub, "cells": [*({"text": f"{x:,.0f}" if x >= 100 else f"{x:.1f}"} for x in v), {"text": f"{v[1] / v[4]:.0f} times" if v[4] >= 0.5 else "–"}]}  # fmt: skip

    rows = [row(f"`{k}`", f"{calls[k]} call{'s' if calls[k] > 1 else ''}", sums[k]) for k in first]
    rows.append(row("All others", f"{len(rest)} programs, {sum(calls[k] for k in rest)} calls", [sum(x) for x in zip(*(sums[k] for k in rest), strict=True)]))  # fmt: skip
    total = [sum(x) for x in zip(*sums.values(), strict=True)]
    rows.append(row("**Together**", f"{len(steps)} steps, one after the other", total))
    return common.table(
        "steps", f"Seconds in each program of one head, clean rooms against the original: FreeSurfer {fs.VERSION}",
        ["Program", *({"label": f"{who}{n} thread{'s' if n > 1 else ''}", "num": True} for who in ("FreeSurfer, ", "clean room, ") for n in THREADS), {"label": "faster, on 4", "num": True}],
        rows, times(ctx)["steps_note"],
    )  # fmt: skip


def speed(ctx: core.Context) -> dict:
    series = [{"id": f"{port}|{n}", "label": f"{name}, {fs.threads(n)}", "mark": port if n == 1 else f"{port}-open", "port": port}
              for port, name in (("original", f"FreeSurfer {fs.VERSION}"), ("clean-room", "clean room")) for n in (1, 8)]  # fmt: skip
    out = []
    for r in times(ctx)["whole"]:
        s = {f"{port}|{n}": r[key][str(n)] for port, key in (("original", "freesurfer"), ("clean-room", "clean_room")) for n in (1, 8) if str(n) in r[key]}  # fmt: skip
        if len(s) == 4:
            out.append({"label": r["name"], "input": r["what"], "seconds": s, "speedup": s["original|8"] / s["clean-room|8"]})  # fmt: skip
    axis, ticks = common.ticks_log([v for r in out for v in r["seconds"].values()], " s")
    return {"title": f"Speed, a whole head, clean room against the original: {ORIGINAL}", "axis": axis, "ticks": ticks, "series": series, "rows": out, "note": times(ctx)["note"],
            "caption": "Seconds from the image to the last table, on a log scale. The factor is how many times faster the clean room is than FreeSurfer, both on eight threads."}  # fmt: skip


def export(ctx: core.Context) -> dict:
    data = heads(ctx)
    own, far = Spread.of(data["freesurfer"]), Spread.of(data["own"]["ds000256-sub-CTS203"])
    child = Spread.of(data["heads"]["ds000256-sub-CTS203"])
    made = [
        segmentation(ctx, "ds000005-sub-01-classic", title="The structures of a head",
                     summary="From the image alone recon-all names every voxel of the brain: some forty structures, white matter and cortex on both sides. The cortex in it comes from the finished surfaces, so that most of the stream stands behind this one volume.",
                     shows="With `reproduce` every voxel has FreeSurfer's label. By default the clean room's volume has another one at {part} % of the head's voxels. FreeSurfer's own volume changes at {own} % when a hundredth of the image's voxels are one grey level brighter or darker."),
        hemisphere(ctx, "ds000005-sub-01-classic", SIDES, near=inside(Spread.of(data["heads"]["ds000005-sub-01"]), own), title="Two borders of the cortex, its thickness and its regions",
                   summary="The white surface runs between white and grey matter, the outer one along the brain's edge; the thickness is the way between them. Each region is a part of the surface, named by the folds.",
                   shows="With `reproduce` every vertex is FreeSurfer's. By default the two white surfaces lie {mean} mm apart on average in the cortex, half of it under {half} mm; the voxels of the image are 1 mm wide. The thickness differs by {thick} mm on average at a vertex, and {regions} % of the vertices have the same region.",
                   why=f"Over both hemispheres, measured both ways, FreeSurfer's own run on the image with a hundredth of its voxels one grey level up or down lies {millimetres(own.white)} from its run on the image itself."),
        hemisphere(ctx, "ds000256-sub-CTS203-classic-t2pial", SIDES, near=False, title="A head that leaves the answer open: a child who moved",
                   summary="Movement in the scanner blurs the image: the border of the white matter is lost in places, and there each run has to guess. The cut is placed where the two runs lie far apart.",
                   shows="With `reproduce` every vertex is FreeSurfer's. By default the two white surfaces lie {mean} mm apart on average in the cortex, {most} % of it under half a millimetre; most of the rest lies at the base of the frontal lobe and in the temporal lobe, where one run follows white matter that the other leaves out, as in the cut below.",
                   why=f"Over both hemispheres, measured both ways, it is {millimetres(child.white)}. The clean room's own surfaces move by {millimetres(far.white)} when a hundredth of this image's voxels change by one grey level: here the image leaves the answer open, and small changes of arithmetic lead elsewhere. FreeSurfer's own spread on this head is not measured, so the difference stays open.", both=False),
    ]  # fmt: skip
    doc = clean.document(ctx, TOOL, "recon-all", PROGRAMS, examples=[e for e, _ in made], entries=[c for _, c in {id(c): (e, c) for e, c in made}.values()], tables=[every_head(ctx), whole_times(ctx), step_times(ctx)], times="validation/none.json")  # fmt: skip
    for c in doc["cases"]:
        c["description"] = re.sub(r"calls of the group (\w+)", lambda g: f"calls: {GROUPS[g[1]]}" if g[1] in GROUPS else g[0], c["description"])  # fmt: skip
    doc["category_labels"] = {**doc["category_labels"], "calls": "chosen calls, in groups"}
    doc["speed"] = speed(ctx)
    doc["provenance"]["benchmarks"] = [{"path": p, "sha256": sha256(ctx.repo / p)} for p in (HEADS, WHOLE, f"{TIMES}/ds000005-sub-01.csv")]  # fmt: skip
    return doc
