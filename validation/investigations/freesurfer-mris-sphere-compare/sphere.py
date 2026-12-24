# SPDX-License-Identifier: Apache-2.0
"""mris_sphere as a black box: FreeSurfer 8.2.0's own spread, and a candidate measured against it.

An open comparison tool (``README.md``; the spec is ``specs/freesurfer-mris-sphere.md``). It holds no
FreeSurfer code: the official programs are run, never read, through the oracle-output cache
(``docs/validation/oracle-cache.md``). Inputs are the six recorded heads' files
(``<workspace>/oracles/freesurfer-8.2.0/runs/<head>-classic-1thread/subjects/<subject>``), the heads of
``../freesurfer-mri-ca-register-compare/compare.py``, whose helpers this file uses. Each hemisphere has
recon-all's two calls:

- ``quick``: ``-q -p 6 -a 128 -seed 1234 ../surf/?h.inflated.nofix ../surf/?h.qsphere.nofix``, read by
  ``mris_fix_topology``;
- ``full``: ``-threads <n> -seed 1234 ../surf/?h.inflated ../surf/?h.sphere``, read by ``mris_register``.

Variants of the inputs:

- ``recorded``: the recorded files;
- ``e<k>``: one last bit: in 1 % of the inflated surface's vertices every coordinate moved to the next
  larger or smaller 32-bit number (seed ``k``);
- ``u<k>`` (``full`` only): one unit of noise upstream: ``brain.finalsurfs.mgz`` with a quarter of its
  voxels moved by one unit (the trial's rule, seed ``k``), and recon-all's steps from it to the
  inflated surface run again on the recorded mesh (``UPSTREAM``);
- ``s<k>`` (``full`` only): the recorded files, ``-seed <k>`` in place of 1234 (other sampled distances);
- ``t<n>``: the recorded files again.

Commands:

- ``heads``: the heads and whether their files are there;
- ``queue``: the band's jobs, one command line each, for any queue runner;
- ``job``: one run and, with ``--after``, the programs that read its sphere (``AFTER``);
- ``base``: the atlas's values at the recorded registrations (what ``band`` compares correlations with);
- ``band``: every finished run measured against the recorded one (``band.json`` with ``--write``);
- ``measure``: one sphere file against another;
- ``candidate``: a candidate program in place of ``mris_sphere`` on one input, then the official programs
  after it, measured against FreeSurfer's run on the same input;
- ``trial``: every head, hemisphere and call of a candidate, and the spec's section 6.3 item by item;
- ``limits``: FreeSurfer's own spread as that rule pools it; ``tables``: the same and FreeSurfer's runs as the
  spec's §6.3 and §6.4 print them; ``chance``: how often a program as good as
  FreeSurfer, or worse by a factor, stays within its displacements' limits;
- ``speed``: FreeSurfer and a candidate in turns at the same thread counts;
- ``cli``: short command lines, FreeSurfer's status and output beside a candidate's;
- ``diagnostics``: ``-v``, ``-w``, ``-debug`` and ``-expand``, against a prebuilt program (``DIAGNOSTICS``);
- ``forms``: a run's kinds of lines beside the recorded run's.
"""

from __future__ import annotations

import argparse
import difflib
import json
import math
import os
import re
import shlex
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np
from scipy import sparse
from scipy.sparse import csgraph
from scipy.spatial import cKDTree
from scipy.stats import rankdata

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

from compare import HEADS, fs_home, official_env, perturb_mgz, subject_mri, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

HEMIS = ("lh", "rh")
BAND_FILE = HERE / "band.json"
RADIUS = 100.0
#: recon-all's two calls: the arguments, the surfaces they read, the sphere they write.
CALLS = {
    "quick": {
        "args": ["-q", "-p", "6", "-a", "128", "-seed", "1234", "../surf/{h}.inflated.nofix",
                 "../surf/{h}.qsphere.nofix"],
        "input": "inflated.nofix", "original": "orig.nofix", "out": "qsphere.nofix",
        "files": ("inflated.nofix",),
    },
    "full": {
        "args": ["-threads", "{n}", "-seed", "1234", "../surf/{h}.inflated", "../surf/{h}.sphere"],
        "input": "inflated", "original": "smoothwm", "out": "sphere",
        "files": ("inflated", "smoothwm"),
    },
}  # fmt: skip
FOLDING = "{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
PARCELLATIONS = {
    "aparc": "{h}.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs",
    "aparc.a2009s": "{h}.CDaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs",
}
#: recon-all's steps from the volume to the inflated surface (``u<k>``), each with its folder, the
#: files it reads beyond those its arguments name, and the files it writes.
UPSTREAM = [
    ("mri", ["mris_autodet_gwstats", "--o", "../surf/autodet.gw.stats.{h}.dat", "--i",
             "brain.finalsurfs.mgz", "--wm", "wm.mgz", "--surf", "../surf/{h}.orig.premesh"]),
    ("mri", ["mris_place_surface", "--adgws-in", "../surf/autodet.gw.stats.{h}.dat", "--wm", "wm.mgz",
             "--threads", "{n}", "--invol", "brain.finalsurfs.mgz", "--{h}", "--i", "../surf/{h}.orig",
             "--o", "../surf/{h}.white.preaparc", "--white", "--seg", "aseg.presurf.mgz", "--nsmooth",
             "5"]),
    ("scripts", ["mris_smooth", "-n", "3", "-nw", "-seed", "1234", "../surf/{h}.white.preaparc",
                 "../surf/{h}.smoothwm"]),
    ("scripts", ["mris_inflate", "../surf/{h}.smoothwm", "../surf/{h}.inflated"]),
    ("surf", ["mris_curvature", "-seed", "1234", "-thresh", ".999", "-n", "-a", "5", "-w",
              "-distances", "10", "10", "{h}.inflated"]),
]  # fmt: skip
#: The programs that read the full sphere: recon-all's calls, then the atlas's mean sulcal depth and
#: curvature painted at the registered vertices (its frames 3 and 6).
AFTER = {
    "full": [
        ("scripts", ["mris_register", "-curv", "-threads", "{n}", "../surf/{h}.sphere",
                     "{average}/" + FOLDING, "../surf/{h}.sphere.reg"]),
        ("scripts", ["mris_jacobian", "../surf/{h}.white.preaparc", "../surf/{h}.sphere.reg",
                     "../surf/{h}.jacobian_white"]),
        ("scripts", ["mrisp_paint", "{average}/" + FOLDING + "#3", "../surf/{h}.sphere.reg",
                     "../surf/{h}.atlas_sulc"]),
        ("scripts", ["mrisp_paint", "{average}/" + FOLDING + "#6", "../surf/{h}.sphere.reg",
                     "../surf/{h}.atlas_curv"]),
        *[("scripts", ["mris_ca_label", "-l", "../label/{h}.cortex.label", "-aseg",
                       "../mri/aseg.presurf.mgz", "-seed", "1234", "{s}", "{h}", "../surf/{h}.sphere.reg",
                       "{average}/" + gcs, "../label/{h}." + name + ".annot"])
          for name, gcs in PARCELLATIONS.items()],
    ],
    "quick": [
        ("scripts", ["mris_fix_topology", "-threads", "{n}", "-mgz", "-sphere", "qsphere.nofix",
                     "-inflated", "inflated.nofix", "-orig", "orig.nofix", "-out", "orig.premesh", "-ga",
                     "-seed", "1234", "{s}", "{h}"]),
    ],
}  # fmt: skip
#: The recorded files each stage starts from (``surf`` names without the hemisphere).
NEEDS = {
    "full": {"surf": ("inflated", "smoothwm"), "mri": (), "label": ()},
    "quick": {"surf": ("inflated.nofix",), "mri": (), "label": ()},
    "upstream": {"surf": ("orig", "orig.premesh"),
                 "mri": ("brain.finalsurfs.mgz", "wm.mgz", "aseg.presurf.mgz"), "label": ()},
    "after-full": {"surf": ("sulc", "inflated.H", "white.preaparc"), "mri": ("aseg.presurf.mgz",),
                   "label": ("cortex.label",)},
    "after-quick": {"surf": ("orig.nofix",), "mri": ("brain.mgz", "wm.mgz"), "label": ()},
}  # fmt: skip
#: What the official programs print that changes from run to run without changing the result.
VOLATILE = (
    r"[^\n]*VmPeak[^\n]*",
    r"#VMPC#[^\n]*",
    r"FSRUNTIME@[^\n]*",
    r"[^\n]*(?:took|elapsed)[^\n]*",
    r"[^\n]*[ \t][\d.]+ (?:min|minutes|hours|sec)\b[^\n]*",
)


# ---------------------------------------------------------------- places


def recorded(head: str) -> Path:
    """The head's recorded subject folder."""
    return subject_mri(head).parent


def folder(head: str, variant: str, call: str, hemi: str) -> Path:
    """The run's folder (``SUBJECTS_DIR`` of its programs); the subject keeps its recorded name."""
    return ws() / "oracles" / "inputs" / "fs-sphere-compare" / head / variant / f"{call}-{hemi}"


def subject(head: str, variant: str, call: str, hemi: str) -> Path:
    return recorded(head) if variant == "recorded" else (
        folder(head, variant, call, hemi) / HEADS[head]
    )  # fmt: skip


def fill(args: list[str], head: str, hemi: str, threads: int) -> list[str]:
    names = {
        "{h}": hemi,
        "{n}": str(threads),
        "{s}": HEADS[head],
        "{average}": str(fs_home() / "average"),
    }
    out = []
    for a in args:
        for k, v in names.items():
            a = a.replace(k, v)
        out.append(a)
    return out


def call_args(call: str, variant: str, head: str, hemi: str, threads: int) -> list[str]:
    """The call's arguments, with the variant's seed."""
    argv = fill(CALLS[call]["args"], head, hemi, threads)
    if re.fullmatch(r"s\d+", variant):
        argv[argv.index("-seed") + 1] = variant[1:]
    return argv


# ---------------------------------------------------------------- surfaces


def read_surface(path: Path) -> tuple[np.ndarray, np.ndarray]:
    xyz, faces = nf.read_geometry(path)
    return xyz.astype(np.float64), faces.astype(np.int64)


def nudge(path: Path, seed: int) -> int:
    """The last bit of the coordinates of 1 % of a surface file's vertices, up or down at random; the
    file's other bytes unchanged. The count of vertices changed."""
    raw = bytearray(path.read_bytes())
    if raw[:3] != b"\xff\xff\xfe":
        raise SystemExit(f"{path}: not a triangle file")
    at = raw.index(b"\n\n") + 2
    n = int.from_bytes(raw[at : at + 4], "big")
    first = at + 8
    xyz = (
        np.frombuffer(bytes(raw[first : first + 12 * n]), dtype=">f4")
        .astype(np.float32)
        .reshape(n, 3)
    )
    rng = np.random.default_rng(seed)
    chosen = rng.random(n) < 0.01
    way = np.where(rng.random((n, 3)) < 0.5, np.float32(-np.inf), np.float32(np.inf))
    new = np.where(chosen[:, None], np.nextafter(xyz, way), xyz)
    raw[first : first + 12 * n] = new.astype(">f4").tobytes()
    path.write_bytes(bytes(raw))
    return int((new != xyz).any(axis=1).sum())


def face_areas(xyz: np.ndarray, faces: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Every face's area and its cross product (twice the area, along the normal)."""
    a, b, c = (xyz[faces[:, i]] for i in range(3))
    cross = np.cross(b - a, c - a)
    return np.sqrt((cross**2).sum(axis=1)) / 2, cross


def to_sphere(xyz: np.ndarray) -> np.ndarray:
    return xyz / np.sqrt((xyz**2).sum(axis=1))[:, None]


def angles(u: np.ndarray, v: np.ndarray) -> np.ndarray:
    """The angle between unit vectors, exact also when they nearly agree."""
    return 2 * np.arctan2(np.sqrt(((u - v) ** 2).sum(-1)), np.sqrt(((u + v) ** 2).sum(-1)))


def best_rotation(u: np.ndarray, v: np.ndarray) -> np.ndarray:
    """The rotation of ``v`` nearest to ``u`` in the least-squares sense."""
    w, _, z = np.linalg.svd(v.T @ u)
    d = np.sign(np.linalg.det(w @ z))
    return (w @ np.diag([1.0, 1.0, d]) @ z).T


class Metric:
    """The original surface's metric: its face areas and, from 2,000 fixed source vertices, the
    distances along its edges to every vertex within seven edges (the spec's section 6.2)."""

    def __init__(self, xyz: np.ndarray, faces: np.ndarray, sources: int = 2000) -> None:
        self.faces = faces
        self.area, _ = face_areas(xyz, faces)
        e = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
        e = np.unique(np.sort(e, axis=1), axis=0)
        self.edges = e
        self.edge_length = np.sqrt(((xyz[e[:, 0]] - xyz[e[:, 1]]) ** 2).sum(axis=1))
        n = len(xyz)
        i, j = np.concatenate([e[:, 0], e[:, 1]]), np.concatenate([e[:, 1], e[:, 0]])
        length = np.concatenate([self.edge_length, self.edge_length])
        graph = sparse.csr_matrix((np.maximum(length, 1e-6), (i, j)), shape=(n, n))
        hop = sparse.csr_matrix((np.ones(len(i), dtype=np.int32), (i, j)), shape=(n, n))
        src = np.sort(np.random.default_rng(0).choice(n, size=min(sources, n), replace=False))
        near = sparse.identity(n, format="csr", dtype=np.int32)[src]
        for _ in range(7):
            near = near + near @ hop
            near.data[:] = 1
        near = near.tocsr()
        a, b, d = [], [], []
        for start in range(0, len(src), 250):
            part = src[start : start + 250]
            far = csgraph.dijkstra(graph, indices=part, limit=60.0)
            sub = near[start : start + 250].tocoo()
            keep = sub.col != part[sub.row]
            r, c = sub.row[keep], sub.col[keep]
            a.append(part[r])
            b.append(c)
            d.append(far[r, c])
        self.a, self.b, self.d = np.concatenate(a), np.concatenate(b), np.concatenate(d)
        ok = np.isfinite(self.d)
        self.a, self.b, self.d = self.a[ok], self.b[ok], self.d[ok]


def sphere_measures(xyz: np.ndarray, metric: Metric) -> dict:
    """One sphere by itself: folds and distortion against the original surface."""
    area, cross = face_areas(xyz, metric.faces)
    centre = xyz[metric.faces].sum(axis=1)
    side = (cross * centre).sum(axis=1)
    negative = side < 0
    total = float(area[~negative].sum())
    scale = np.sqrt(metric.area.sum() / total)
    u = to_sphere(xyz)
    r = float(np.sqrt((xyz**2).sum(axis=1)).mean())
    near = angles(u[metric.edges[:, 0]], u[metric.edges[:, 1]]) * r * scale
    far = angles(u[metric.a], u[metric.b]) * r * scale
    ratio = area * scale**2
    fine = (metric.area > 1e-6) & ~negative & (ratio > 1e-9)
    log = np.log2(ratio[fine] / metric.area[fine])
    weight = metric.area[fine] / metric.area[fine].sum()
    return {
        "folded": int(negative.sum()),
        "folded_area_percent": 100 * float(area[negative].sum()) / float(area.sum()),
        "distance_error": 100 * float(np.abs(far - metric.d).sum() / metric.d.sum()),
        "edge_error": 100
        * float(np.abs(near - metric.edge_length).sum() / metric.edge_length.sum()),
        "area_error": float((np.abs(log) * weight).sum()),
        "radius": [float(v) for v in np.percentile(np.sqrt((xyz**2).sum(axis=1)), [0, 100])],
    }


def displacement(ref: np.ndarray, other: np.ndarray) -> dict:
    """How far apart two spheres put the same vertex (mm along the sphere of radius 100), as they are
    and after the best rotation."""
    u, v = to_sphere(ref), to_sphere(other)
    d = RADIUS * angles(u, v)
    turned = RADIUS * angles(u, v @ best_rotation(u, v).T)
    return {"mean": float(d.mean()), "p95": float(np.percentile(d, 95)), "max": float(d.max()),
            "turned_mean": float(turned.mean()), "turned_p95": float(np.percentile(turned, 95))}  # fmt: skip


def annotation_measures(ref: Path, other: Path) -> dict:
    a, _, names = nf.read_annot(ref)
    b, _, other_names = nf.read_annot(other)
    if names != other_names:
        raise SystemExit(f"{other}: other label names than {ref}")
    dice = []
    for k in np.unique(a[a >= 0]):
        x, y = a == k, b == k
        dice.append(2 * int((x & y).sum()) / (int(x.sum()) + int(y.sum())))
    return {
        "agree": float((a == b).mean()),
        "dice": float(np.mean(dice)),
        "dice_min": float(min(dice)),
    }


def correlation(a: Path, b: Path, where: np.ndarray) -> float:
    x, y = (rankdata(nf.read_morph_data(p)[where]) for p in (a, b))
    return float(np.corrcoef(x, y)[0, 1])


# ---------------------------------------------------------------- runs


def policy(threads: int) -> oracle_cache.Policy:
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE
    )


def official(sub: Path, where: str, argv: list[str], threads: int, log: Path, **more: str) -> None:  # fmt: skip
    """One official program in the run's subject folder, through the cache; every file of the folder
    is part of the key; ``more``: environment variables besides. Ends the job when it fails."""
    env = {**official_env(threads, sub.parent), **more}
    env["SUBJECTS_DIR"] = str(sub.parent)
    given = [p for d in ("surf", "mri", "label") for p in sorted((sub / d).iterdir())]
    t0 = time.monotonic()
    done = oracle_cache.run(
        argv,
        env=env,
        cwd=sub / where,
        outputs=[sub],
        policy=policy(threads),
        timeout=3 * 3600,
        runner="fs-sphere-band",
        inputs=given,
    )
    with log.open("a") as fh:
        fh.write(f"== {shlex.join(argv)}\n{done.stdout}{done.stderr}"
                 f"== status {done.returncode}, {time.monotonic() - t0:.1f} s, served {done.cached}\n")  # fmt: skip
    if done.returncode != 0:
        raise SystemExit(f"{argv[0]}: status {done.returncode} ({log})")


def give(head: str, hemi: str, sub: Path, stage: str) -> None:
    """The recorded files the stage starts from, those already there kept."""
    src = recorded(head)
    for kind, names in NEEDS[stage].items():
        for name in names:
            file = name if kind == "mri" else f"{hemi}.{name}"
            if not (sub / kind / file).exists():
                shutil.copyfile(src / kind / file, sub / kind / file)


def job(args: argparse.Namespace) -> int:
    """One variant of one call on one hemisphere; with ``--after`` also the programs that read it."""
    head, variant, call, hemi, n = args.head, args.variant, args.call, args.hemi, args.threads
    home = folder(head, variant, call, hemi)
    sub = home / HEADS[head]
    log = home / "run.log"
    marks = {s: home / f"DONE-{s}" for s in ("sphere", "after")}
    if not marks["sphere"].is_file():
        if home.exists():
            shutil.rmtree(home)
        for d in ("surf", "mri", "label", "scripts"):
            (sub / d).mkdir(parents=True)
        seed = int(re.sub(r"\D", "", variant) or 0)
        if variant.startswith("u"):
            give(head, hemi, sub, "upstream")
            perturb_mgz(recorded(head) / "mri" / "brain.finalsurfs.mgz", sub / "mri" / "brain.finalsurfs.mgz",
                        seed)  # fmt: skip
            for where, argv in UPSTREAM:
                official(sub, where, fill(argv, head, hemi, n), n, log)
        give(head, hemi, sub, call)
        if variant.startswith("e"):
            nudge(sub / "surf" / f"{hemi}.{CALLS[call]['input']}", seed)
        argv = call_args(call, variant, head, hemi, n)
        official(sub, "scripts", ["mris_sphere", *argv], n, log)
        marks["sphere"].write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    if args.after and not marks["after"].is_file():
        give(head, hemi, sub, f"after-{call}")
        for where, argv in AFTER[call]:
            official(sub, where, fill(argv, head, hemi, n), n, log)
        marks["after"].write_text(time.strftime("%Y-%m-%dT%H:%M:%S\n"))
    print(
        json.dumps(
            {"head": head, "variant": variant, "call": call, "hemi": hemi, "after": args.after}
        )
    )
    return 0


def queue(args: argparse.Namespace) -> int:
    """The jobs' command lines, one per line (run by any queue runner, one thread each)."""
    for variant in args.variants.split(","):
        for head in args.heads.split(","):
            for hemi in HEMIS:
                print(f"job --head {head} --variant {variant} --call {args.call} --hemi {hemi} --threads "
                      f"{args.threads}{' --after' if args.after else ''}")  # fmt: skip
    return 0


# ---------------------------------------------------------------- measures of a run


def base(_args: argparse.Namespace) -> int:
    """The atlas's sulcal depth and curvature at the recorded registrations (two official programs a
    surface, seconds)."""
    for head in HEADS:
        for hemi in HEMIS:
            home = folder(head, "recorded", "full", hemi)
            sub = home / HEADS[head]
            if (home / "DONE-base").is_file():
                continue
            for d in ("surf", "mri", "label", "scripts"):
                (sub / d).mkdir(parents=True, exist_ok=True)
            shutil.copyfile(
                recorded(head) / "surf" / f"{hemi}.sphere.reg", sub / "surf" / f"{hemi}.sphere.reg"
            )
            for where, argv in AFTER["full"]:
                if argv[0] == "mrisp_paint":
                    official(sub, where, fill(argv, head, hemi, 1), 1, home / "run.log")
            (home / "DONE-base").write_text("\n")
    return 0


def original_metric(head: str, variant: str, hemi: str) -> Metric:
    """The full call's original surface's metric (kept beside the runs: 20 seconds a surface)."""
    path = subject(head, variant, "full", hemi) / "surf" / f"{hemi}.smoothwm"
    if not variant.startswith("u"):
        variant, path = "recorded", recorded(head) / "surf" / f"{hemi}.smoothwm"
    xyz, faces = read_surface(path)
    kept = folder(head, variant, "full", hemi) / "metric.npz"
    if kept.is_file():
        z = np.load(kept)
        m = Metric.__new__(Metric)
        m.faces = faces
        for name in ("area", "edges", "edge_length", "a", "b", "d"):
            setattr(m, name, z[name])
        return m
    m = Metric(xyz, faces)
    kept.parent.mkdir(parents=True, exist_ok=True)
    np.savez(kept, area=m.area, edges=m.edges, edge_length=m.edge_length, a=m.a, b=m.b, d=m.d)
    return m


def surface_distance(a: np.ndarray, b: np.ndarray) -> dict:
    """The distance from each vertex of either surface to the nearest vertex of the other (mm)."""
    d = np.concatenate([cKDTree(a).query(b)[0], cKDTree(b).query(a)[0]])
    return {
        "mean": float(d.mean()),
        "p95": float(np.percentile(d, 95)),
        "far": float((d > 1).mean()),
    }


def defects(path: Path) -> np.ndarray:
    return nf.read_morph_data(path) > 0


def atlas_agreement(head: str, sub: Path, hemi: str, home: Path) -> dict:
    """The correlation, over the recorded cortex, of the subject's own sulcal depth and smoothed curvature (``?h.curv``)
    with the atlas's at the registered vertices."""
    cortex = np.unique(nf.read_label(recorded(head) / "label" / f"{hemi}.cortex.label"))
    own = recorded(head) / "surf"
    return {
        "sulc_r": correlation(own / f"{hemi}.sulc", home / HEADS[head] / "surf" / f"{hemi}.atlas_sulc", cortex),
        "curv_r": correlation(own / f"{hemi}.curv", home / HEADS[head] / "surf" / f"{hemi}.atlas_curv",
                              cortex),
    }  # fmt: skip


def one(head: str, hemi: str, call: str, variant: str, against: str = "recorded") -> dict | None:
    """A run's measures (the spec's section 6.2) against FreeSurfer's run ``against`` on the same input;
    ``None`` while it is not there."""
    home = folder(head, variant, call, hemi)
    if not (home / "DONE-sphere").is_file():
        return None
    sub, ref = home / HEADS[head], subject(head, against, call, hemi)
    out = f"{hemi}.{CALLS[call]['out']}"
    a, faces = read_surface(ref / "surf" / out)
    b, other_faces = read_surface(sub / "surf" / out)
    r = {
        "displacement": displacement(a, b),
        "same_faces": bool(np.array_equal(faces, other_faces)),
        "seconds": last_seconds(home / "run.log", "mris_sphere"),
    }
    if call == "full":
        m = original_metric(
            head, variant.split("-")[-1] if variant.startswith("cand") else variant, hemi
        )
        r["sphere"], r["reference"] = sphere_measures(b, m), sphere_measures(a, m)
    else:
        fa, fb = folded(a, faces), folded(b, faces)
        r["folded"] = [int(fa.sum()), int(fb.sum())]
        r["folded_dice"] = 2 * int((fa & fb).sum()) / max(int(fa.sum()) + int(fb.sum()), 1)
    if (home / "DONE-after").is_file():
        if call == "full":
            reg = f"surf/{hemi}.sphere.reg"
            r["registered"] = displacement(read_surface(ref / reg)[0], read_surface(sub / reg)[0])
            r["labels"] = {
                n: annotation_measures(ref / "label" / f"{hemi}.{n}.annot", sub / "label" / f"{hemi}.{n}.annot")
                for n in PARCELLATIONS
            }  # fmt: skip
            r["atlas"] = atlas_agreement(head, sub, hemi, home)
            r["atlas_reference"] = atlas_agreement(
                head, ref, hemi, folder(head, against, call, hemi)
            )
        else:
            da, db = (defects(d / "surf" / f"{hemi}.defect_labels") for d in (ref, sub))
            r["defects"] = [
                int(nf.read_morph_data(d / "surf" / f"{hemi}.defect_labels").max())
                for d in (ref, sub)
            ]
            r["defect_dice"] = 2 * int((da & db).sum()) / max(int(da.sum()) + int(db.sum()), 1)
            r["corrected"] = surface_distance(
                *(read_surface(d / "surf" / f"{hemi}.orig.premesh")[0] for d in (ref, sub))
            )
    return r


def folded(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    _, cross = face_areas(xyz, faces)
    return (cross * xyz[faces].sum(axis=1)).sum(axis=1) < 0


def last_seconds(log: Path, program: str) -> float | None:
    text = log.read_text(errors="replace")
    at = text.rfind(f"== {program} ")
    found = re.search(r"^== status \d+, ([\d.]+) s, served (\w+)", text[at:], re.M)
    return float(found[1]) if found and found[2] == "False" else None


def leaf(r: dict, name: str) -> float | None:
    """A measure by its dotted name (``registered.mean``, ``labels.aparc.dice``)."""
    for part in name.split("."):
        if not isinstance(r, dict) or part not in r:
            return None
        r = r[part]
    return float(r)


#: What the tables show and the rule pools, per call.
SHOWN = {
    "full": ("displacement.turned_mean", "displacement.turned_p95",
        "displacement.mean", "sphere.folded", "sphere.distance_error", "sphere.area_error",
             "registered.mean", "registered.p95", "labels.aparc.agree", "labels.aparc.dice",
             "labels.aparc.a2009s.agree", "atlas.sulc_r", "atlas.curv_r"),
    "quick": ("displacement.turned_mean", "displacement.turned_p95",
        "displacement.mean", "folded_dice", "defect_dice", "corrected.mean", "corrected.far"),
}  # fmt: skip


#: FreeSurfer's runs of a call that the rule knows (the spec's section 6.3): the recorded one, then four with other
#: random numbers (full) or with a last bit of the input changed (quick, which draws none).
RUNS_OF = {
    "full": ("recorded", "s1", "s2", "s3", "s4"),
    "quick": ("recorded", "e1", "e2", "e3", "e4"),
}
#: What the ten pairs of FreeSurfer's five runs count for in a distance's margin, and its four runs in the margin of
#: a difference: the largest multiples of a half that keep a program exactly as good as FreeSurfer within every limit
#: of its kind in at least 98 % of simulated trials (``chance``, ``covered``). The pairs share their runs: they are not
#: ten independent values.
COUNT = {"pairs": 1.5, "runs": 4.0}


def pairs_of(call: str) -> list[tuple[str, str]]:
    """The pairs of FreeSurfer's runs other than the recorded one: (run, the run it is measured against)."""
    others = RUNS_OF[call][1:]
    return [(b, a) for i, a in enumerate(others) for b in others[i + 1 :]]


def leaf_of(r: dict, name: str) -> float | None:
    if name.startswith("labels."):
        _, rest = name.split(".", 1)
        parc, what = rest.rsplit(".", 1)
        return leaf(r.get("labels", {}).get(parc, {}), what) if "labels" in r else None
    return leaf(r, name)


def band(args: argparse.Namespace) -> int:
    """Every finished variant's measures; with ``--write`` into ``band.json``."""
    data = json.loads(BAND_FILE.read_text()) if BAND_FILE.is_file() else {}
    for call in args.calls.split(","):
        print(f"\n{call}: " + " ".join(SHOWN[call]))
        for head in HEADS:
            for hemi in HEMIS:
                root = folder(head, "x", call, hemi).parents[1]
                names = sorted(d.name for d in root.iterdir() if re.fullmatch(r"[eust]\d+", d.name))
                pairs = [(n, "recorded") for n in names]
                pairs += [(b, a) for b, a in pairs_of(call) if {a, b} <= set(names)]
                for variant, against in pairs:
                    key = variant if against == "recorded" else f"{variant}~{against}"
                    known = data.setdefault(call, {}).setdefault(f"{head} {hemi}", {})
                    if key in known and args.new:
                        continue
                    r = one(head, hemi, call, variant, against)
                    if r is None:
                        continue
                    if against != "recorded":
                        r["pair"], variant = True, key
                    known[key] = r
                    v = [leaf_of(r, n) for n in SHOWN[call]]
                    print(f"{head:22s} {hemi} {variant:4s} " + " ".join("-" if x is None else f"{x:.4g}" for x in v),
                          flush=True)  # fmt: skip
    if args.write:
        BAND_FILE.write_text(json.dumps(rounded(data), indent=1, sort_keys=True) + "\n")
    return 0


def rounded(x):
    """Floats with six significant digits, so that a rewritten ``band.json`` changes only where it must."""
    if isinstance(x, dict):
        return {k: rounded(v) for k, v in x.items() if k != "seconds"}
    if isinstance(x, list):
        return [rounded(v) for v in x]
    return float(f"{x:.6g}") if isinstance(x, float) else x


def heads(_args: argparse.Namespace) -> int:
    for head in HEADS:
        missing = [f"{h}.{f}" for h in HEMIS for c in CALLS.values() for f in (*c["files"], c["out"])
                   if not (recorded(head) / "surf" / f"{h}.{f}").is_file()]  # fmt: skip
        print(head, "missing: " + ", ".join(missing) if missing else "complete")
    return 0


def measure(args: argparse.Namespace) -> int:
    ref, faces = read_surface(Path(args.reference))
    other, _ = read_surface(Path(args.other))
    orig, _ = read_surface(Path(args.original))
    m = Metric(orig, faces)
    print(json.dumps({"reference": sphere_measures(ref, m), "other": sphere_measures(other, m),
                      "displacement": displacement(ref, other)}, indent=1))  # fmt: skip
    return 0


# ---------------------------------------------------------------- a candidate


def cand_variant(tag: str, given: str) -> str:
    return f"cand-{tag}-{given}"


def run_candidate(head: str, hemi: str, call: str, given: str, tag: str, command: str, threads: int, after: bool) -> bool:  # fmt: skip
    """The candidate on FreeSurfer's inputs of the variant ``given``; with ``after`` the official
    programs that read its sphere. False when it fails."""
    home = folder(head, cand_variant(tag, given), call, hemi)
    sub = home / HEADS[head]
    if not (home / "DONE-sphere").is_file():
        if home.exists():
            shutil.rmtree(home)
        for d in ("surf", "mri", "label", "scripts"):
            (sub / d).mkdir(parents=True)
        src = subject(head, given, call, hemi)
        for name in CALLS[call]["files"]:
            shutil.copyfile(src / "surf" / f"{hemi}.{name}", sub / "surf" / f"{hemi}.{name}")
        argv = [*shlex.split(command), *call_args(call, given, head, hemi, threads)]
        t0 = time.monotonic()
        done = subprocess.run(argv, cwd=sub / "scripts", capture_output=True, text=True, errors="replace",
                              env={**os.environ, "SUBJECTS_DIR": str(home)})  # fmt: skip
        with (home / "run.log").open("a") as fh:
            fh.write(f"== mris_sphere (candidate: {shlex.join(argv)})\n{done.stdout}{done.stderr}"
                     f"== status {done.returncode}, {time.monotonic() - t0:.1f} s, served False\n")  # fmt: skip
        if done.returncode != 0 or not (sub / "surf" / f"{hemi}.{CALLS[call]['out']}").is_file():
            print(f"{head} {hemi} {call} {given}: status {done.returncode} ({home / 'run.log'})")
            return False
        (home / "DONE-sphere").write_text("\n")
    if after and not (home / "DONE-after").is_file():
        if call == "full" and given.startswith("u"):  # what that run's upstream steps made
            src = subject(head, given, call, hemi)
            for name in NEEDS["after-full"]["surf"]:
                shutil.copyfile(src / "surf" / f"{hemi}.{name}", sub / "surf" / f"{hemi}.{name}")
        give(head, hemi, sub, f"after-{call}")
        for where, argv in AFTER[call]:
            official(sub, where, fill(argv, head, hemi, 1), 1, home / "run.log")
        (home / "DONE-after").write_text("\n")
    return True


def show_run(head: str, hemi: str, call: str, tag: str, given: str) -> dict | None:
    r = one(head, hemi, call, cand_variant(tag, given), given)
    if r:
        values = [(n, leaf_of(r, n)) for n in SHOWN[call]]
        print(f"{head} {hemi} {call} {given}: " + ", ".join(f"{n} {v:.4g}" for n, v in values if v is not None)
              + f"; forms {forms_text(head, hemi, call, cand_variant(tag, given), given)}", flush=True)  # fmt: skip
    return r


def candidate(args: argparse.Namespace) -> int:
    ok = run_candidate(
        args.head,
        args.hemi,
        args.call,
        args.input,
        args.tag,
        args.candidate,
        args.threads,
        args.after,
    )
    r = show_run(args.head, args.hemi, args.call, args.tag, args.input) if ok else None
    if args.json and r:
        Path(args.json).write_text(json.dumps(r, indent=1) + "\n")
    return 0 if ok else 1


# ---------------------------------------------------------------- the rule (the spec's section 6.3)

#: Per call: the measure, whether less or more is better, the smallest margin that counts as a difference.
POOLED = {
    "full": (("displacement.turned_mean", "less"), ("displacement.turned_p95", "less"), ("registered.mean", "less"),
             ("registered.p95", "less"), ("labels.aparc.agree", "more"), ("labels.aparc.dice", "more"),
             ("labels.aparc.a2009s.agree", "more")),
    "quick": (("displacement.turned_mean", "less"), ("folded_dice", "more"), ("defect_dice", "more"), ("corrected.mean", "less")),
}  # fmt: skip
#: The measure of a surface far off: at most twice the largest of FreeSurfer's own runs.
FAR = "displacement.turned_mean"
#: The margin of each averaged measure: one-sided 99 %. The rule holds sixteen of them at once: with 95 % each
#: (1.6449) a program exactly as good as FreeSurfer fails the whole in about one trial of three (``chance``).
Z = 2.3263
#: A registration somewhere else: more than this from the recorded one, on average (mm). FreeSurfer's runs lie
#: 0.3 to 1.2 mm from it, or 19.5: its search for the first rotation ended in another minimum.
ELSEWHERE = 5.0
#: FreeSurfer's runs that a candidate's stand beside: with other random numbers (full), with a last bit
#: changed (quick, which draws none); and the inputs of a trial: each beside FreeSurfer's own run on it.
SPREAD = {"full": "s", "quick": "e"}
TRIAL = {"full": ("recorded", "s1", "s2"), "quick": ("recorded", "e1", "e2")}
#: Measures of a sphere by itself: the candidate's less FreeSurfer's on the same input.
OWN = {"full": (("sphere.folded", "less"), ("sphere.distance_error", "less"), ("sphere.area_error", "less"), ("atlas.sulc_r", "more"),
                ("atlas.curv_r", "more"))}  # fmt: skip


def difference(r: dict, name: str) -> float | None:
    top, rest = name.split(".", 1)
    other = {"sphere": "reference", "atlas": "atlas_reference"}[top]
    a, b = leaf_of(r, name), leaf(r, f"{other}.{rest}")
    return None if a is None or b is None else a - b


def own_runs(call: str) -> dict[str, list[dict]]:
    """FreeSurfer's runs of the kind ``SPREAD``, by surface: each against the recorded run, then every two of them against
    each other (``pairs_of``). Without those pairs a recorded run that lies apart makes the others look alike and the
    margin too small."""
    data = json.loads(BAND_FILE.read_text()).get(call, {})
    found = {s: [r for k, r in by.items() if k.startswith(SPREAD[call])] for s, by in data.items()}
    return {s: rs for s, rs in found.items() if rs}


def elsewhere(call: str) -> set[str]:
    """The surfaces that one of FreeSurfer's own runs registers somewhere else (``ELSEWHERE``): left out of
    the measures ``after`` the registration. FreeSurfer's runs alone decide it, never a candidate's."""
    return {s for s, rs in own_runs(call).items() if any((leaf_of(r, "registered.mean") or 0) > ELSEWHERE for r in rs)}  # fmt: skip


def registered_apart(surface: str, call: str, variant: str, against: str) -> float:
    """The mean distance between two registered spheres of a surface, as they are (mm)."""
    head, hemi = surface.split(" ")
    a, b = (
        read_surface(subject(head, v, call, hemi) / "surf" / f"{hemi}.sphere.reg")[0]
        for v in (against, variant)
    )
    return displacement(a, b)["mean"]


def after(name: str) -> bool:
    return name.startswith(("registered.", "labels."))


def spread(call: str, name: str, own: bool, runs: int, every: bool = False) -> dict | None:
    """FreeSurfer's own values of a measure over its runs of the kind ``SPREAD``, per surface, and the
    limit for a candidate's ``runs`` runs a surface: the pooled average and a one-sided 99 % margin (``Z``), its
    values counted as ``COUNT`` says."""
    out = elsewhere(call) if after(name) and not every else set()
    values = []
    for surface, rs in own_runs(call).items():
        if surface in out:
            continue
        # a sphere's own measure less another's: the pair adds nothing to the two against the recorded run
        v = [
            difference(r, name) if own else leaf_of(r, name)
            for r in rs
            if not (own and r.get("pair"))
        ]
        v = [x for x in v if x is not None]
        if v:
            values.append(v)
    if not values:
        return None
    k = min(len(v) for v in values)
    count = COUNT["runs" if own else "pairs"]
    var = sum(statistics.variance(v) for v in values) * (1 / count + 1 / runs) / len(values) ** 2
    mean = statistics.mean(statistics.mean(v) for v in values)
    return {"surfaces": len(values), "runs": k, "mean": mean, "margin": Z * math.sqrt(var),
            "largest": max(max(v) for v in values), "least": min(min(v) for v in values)}  # fmt: skip


def limits(args: argparse.Namespace) -> int:
    """FreeSurfer's pooled averages, margins and limits from ``band.json``."""
    for call in CALLS:
        if out := elsewhere(call):
            print(f"{call}: FreeSurfer's own runs register elsewhere on {', '.join(sorted(out))}: left out of the "
                  f"measures after the registration{' (here kept: --every)' if args.every else ''}")  # fmt: skip
        for name, better, own in [(*x, False) for x in POOLED[call]] + [
            (*x, True) for x in OWN.get(call, ())
        ]:
            q = spread(call, name, own, args.runs, args.every)
            if q is None:
                continue
            at = (
                q["margin"]
                if own
                else q["mean"] + (q["margin"] if better == "less" else -q["margin"])
            )
            at = -at if own and better == "more" else at
            print(f"{call:5s} {name:26s} {'(less FreeSurfer)' if own else '':18s} {q['surfaces']} surfaces x {q['runs']}: "
                  f"average {q['mean']:.5g}, {q['least']:.5g} to {q['largest']:.5g}; limit {'<=' if better == 'less' else '>='} "
                  f"{at:.5g}")  # fmt: skip
    return 0


def tables(args: argparse.Namespace) -> int:
    """The spec's two tables from ``band.json``: the limits (§6.3) and FreeSurfer's runs (§6.4)."""
    print(
        "| call | measure | surfaces, runs each | FreeSurfer's own: average (least to largest) | limit | with every surface |"
    )
    print("|---|---|---|---|---|---|")
    for call in CALLS:
        for name, better, own in [(*x, False) for x in POOLED[call]] + [
            (*x, True) for x in OWN.get(call, ())
        ]:
            q, whole = (spread(call, name, own, args.runs, every) for every in (False, True))
            if q is None:
                continue
            at, other = (
                (0.0 if own else x["mean"]) + (x["margin"] if better == "less" else -x["margin"])
                for x in (q, whole)
            )
            print(
                f"| {call} | {name}{', less its own' if own else ''} | {q['surfaces']}, {q['runs']} | {q['mean']:.4g} "
                f"({q['least']:.4g} to {q['largest']:.4g}) | {'<=' if better == 'less' else '>='} {at:.4g} | "
                f"{f'{other:.4g}' if whole['surfaces'] != q['surfaces'] else ''} |"
            )
    data = json.loads(BAND_FILE.read_text())
    for call in CALLS:
        print(
            f"\n| surface | run | {' | '.join(SHOWN[call])} |\n|---|---|{'---|' * len(SHOWN[call])}"
        )
        for surface, by in data.get(call, {}).items():
            for run, r in by.items():
                if "~" not in run:
                    cells = [leaf_of(r, n) for n in SHOWN[call]]
                    print(
                        f"| {surface} | {run} | "
                        + " | ".join("" if c is None else f"{c:.4g}" for c in cells)
                        + " |"
                    )
            pairs = [r for run, r in by.items() if "~" in run]
            if pairs:
                cells = [[leaf_of(r, n) for r in pairs] for n in SHOWN[call]]
                print(
                    f"| {surface} | {len(pairs)} pairs of them, average | "
                    + " | ".join("" if None in c else f"{statistics.mean(c):.4g}" for c in cells)
                    + " |"
                )
    return 0


def whole(rng: np.random.Generator, draws: int, runs: int) -> None:
    """How often a program exactly as good as FreeSurfer passes every averaged measure at once, from FreeSurfer's own
    runs: on each input of a trial (``TRIAL``) the program gives what FreeSurfer gave in another of its five runs on
    that surface, taken at random, and is measured against FreeSurfer's on this one, all measures together.
    ``as set``: the limits as they stand; ``procedure``: which run counts as the recorded one is drawn too, and the limits
    are computed from that draw."""
    for z in (1.6449, Z):
        passed = {"as set": 1.0, "procedure": 1.0}
        worst = {}
        for call in CALLS:
            names = [(n, b, False) for n, b in POOLED[call]] + [
                (n, b, True) for n, b in OWN.get(call, ())
            ]
            data = json.loads(BAND_FILE.read_text())[call]
            out, m = elsewhere(call), len(RUNS_OF[call])
            surfaces = sorted(own_runs(call))
            # for each surface: what the candidate gives on each input, and the run that counts as recorded
            picks = {
                s: (np.arange(runs) + rng.integers(1, m, size=(draws, runs))) % m for s in surfaces
            }
            centre = {s: rng.integers(0, m, draws) for s in surfaces}
            ok = {k: np.ones(draws, bool) for k in passed}
            for name, better, own in names:
                sign = 1.0 if better == "less" else -1.0
                kept = [s for s in surfaces if not (after(name) and s in out)]
                mine, avg, var = [], {k: [] for k in passed}, {k: [] for k in passed}
                for s in kept:
                    t = np.zeros(
                        (m, m)
                    )  # the measure of run i against run j (a difference: i less j)
                    for i in range(m):
                        for j in range(i):
                            key = RUNS_OF[call][i] + ("" if j == 0 else f"~{RUNS_OF[call][j]}")
                            v = data[s][key]
                            t[i, j] = difference(v, name) if own else leaf_of(v, name)
                            t[j, i] = -t[i, j] if own else t[i, j]
                    mine.append(t[picks[s], np.arange(runs)].mean(axis=1))
                    if own:  # each other run less the recorded one
                        at = np.array([np.delete(t[:, c], c) for c in range(m)])
                        mean, v2 = np.zeros(m), at.var(axis=1, ddof=1)
                    else:  # every pair, whichever run is the recorded one
                        at = t[np.tril_indices(m, -1)]
                        mean, v2 = np.full(m, at.mean()), np.full(m, at.var(ddof=1))
                    for k, c in (("as set", np.zeros(draws, int)), ("procedure", centre[s])):
                        avg[k].append(mean[c])
                        var[k].append(v2[c])
                got = np.mean(mine, axis=0) * sign
                count = COUNT["runs" if own else "pairs"]
                for k in passed:
                    margin = (
                        z * np.sqrt(np.sum(var[k], axis=0) * (1 / count + 1 / runs)) / len(kept)
                    )
                    good = got <= np.mean(avg[k], axis=0) * sign + margin
                    ok[k] &= good
                    if k == "procedure":
                        worst[f"{call} {name}"] = float(good.mean())
            for k in passed:
                passed[k] *= float(ok[k].mean())
        low = sorted(worst.items(), key=lambda x: x[1])[:3]
        print(f"every averaged measure at once, margins of {z:g} deviations: a program as good as FreeSurfer passes "
              f"{passed['as set']:.3f} against the limits as set, {passed['procedure']:.3f} of the whole procedure; the measures that fail most: "
              + ", ".join(f"{n} {v:.3f}" for n, v in low))  # fmt: skip


COUNTS = (10, 5, 4, 3, 2.5, 2, 1.5, 1, 0.5)


def covered(rng: np.random.Generator, draws: int, runs: int) -> None:
    """How often a program exactly as good as FreeSurfer stays within one measure's limit, the limit's own
    procedure simulated for FreeSurfer's five runs a surface. A distance: each run lies ``r`` from its surface's centre
    (log-normal, its spread fitted to the scatter of FreeSurfer's pairs), two runs ``sqrt(r1^2 + r2^2)`` apart; a
    difference: each run's value is normal. The candidate's runs are each compared with one of FreeSurfer's first ones."""

    def apart(a, b):
        return np.sqrt(a * a + b * b)

    m = len(RUNS_OF["full"])
    two = [(i, j) for i in range(m) for j in range(i)]

    def five(sigma: float, k: int, n: int):
        r = np.exp(sigma * rng.standard_normal((k, n, m)))
        return r, np.stack([apart(r[..., i], r[..., j]) for i, j in two], -1)

    low = dict.fromkeys(COUNTS, 1.0)
    for call in CALLS:
        for name in [n for n, better in POOLED[call] if better == "less"]:
            out = elsewhere(call) if after(name) else set()
            v = [[leaf_of(r, name) for r in rs] for s, rs in own_runs(call).items() if s not in out]
            if any(len(x) != len(two) or None in x for x in v):
                print(f"{call:5s} {name:26s} not every pair is there yet")
                continue
            v = np.array(v)
            n, centre = len(v), v.mean(axis=1)
            scatter = math.sqrt((v.var(axis=1, ddof=1) / centre**2).mean())
            lo, hi = 0.0, 3.0
            for _ in range(30):
                sigma = (lo + hi) / 2
                q = five(sigma, 3000, n)[1]
                less = math.sqrt((q.var(-1, ddof=1) / q.mean(-1) ** 2).mean()) < scatter
                lo, hi = (sigma, hi) if less else (lo, sigma)
            weight = centre / centre.mean()
            theirs, q = five(sigma, draws, n)
            mine = np.exp(sigma * rng.standard_normal((draws, n, runs)))
            mine = (apart(mine, theirs[..., :runs]).mean(-1) * weight).mean(-1)
            mean, var = (q.mean(-1) * weight).mean(-1), (q.var(-1, ddof=1) * weight**2).sum(-1)
            text = []
            for c in COUNTS:
                share = float((mine <= mean + Z * np.sqrt(var * (1 / c + 1 / runs)) / n).mean())
                low[c] = min(low[c], share)
                text.append(f"{c:g} {share:.3f}")
            print(
                f"{call:5s} {name:26s} within its limit, the ten pairs counted as "
                + ", ".join(text)
            )
    best = max((c for c in COUNTS if low[c] >= 0.98), default=None)
    print(f"the largest count that keeps every distance at 98 %: {best} (used: {COUNT['pairs']:g})")
    n = 12
    x = rng.standard_normal((draws, n, m))
    own = x[..., 1:] - x[..., :1]
    mine = (rng.standard_normal((draws, n, runs)) - x[..., :runs]).mean(-1).mean(-1)
    text, best = [], None
    for c in (4, 3.5, 3, 2.5, 2, 1.5, 1):
        share = float(
            (mine <= Z * np.sqrt(own.var(-1, ddof=1).sum(-1) * (1 / c + 1 / runs)) / n).mean()
        )
        best = c if best is None and share >= 0.98 else best
        text.append(f"{c:g} {share:.3f}")
    print("a difference within its limit, FreeSurfer's four runs counted as " + ", ".join(text)
          + f"; the largest at 98 %: {best} (used: {COUNT['runs']:g})")  # fmt: skip


def chance(args: argparse.Namespace) -> int:
    """The rule's chances for its displacements: how often a program whose runs are drawn from FreeSurfer's
    own on each surface, multiplied by a factor, stays within the pooled limit."""
    rng = np.random.default_rng(1)
    whole(rng, min(args.draws, 40000), args.runs)
    covered(rng, min(args.draws, 40000), args.runs)
    for call in CALLS:
        for name, better in POOLED[call]:
            if better != "less":
                continue
            q = spread(call, name, False, args.runs)
            out = elsewhere(call) if after(name) else set()
            values = [[leaf_of(r, name) for r in rs if leaf_of(r, name) is not None]
                      for s, rs in own_runs(call).items() if s not in out]  # fmt: skip
            values = [v for v in values if v]
            if q is None:
                continue
            at = q["mean"] + q["margin"]
            text = []
            for factor in (1.0, 1.25, 1.5, 2.0):
                draws = np.mean(
                    [rng.choice(v, size=(args.draws, args.runs)).mean(axis=1) for v in values],
                    axis=0,
                )
                text.append(f"{factor:g} times {np.mean(factor * draws <= at):.2f}")
            print(f"{call:5s} {name:26s} limit {at:.4g}: " + ", ".join(text))
    return 0


def trial(args: argparse.Namespace) -> int:
    """A candidate on every head, hemisphere and call, one run per input, and the rule item by item."""
    ok, rows = True, {"full": [], "quick": []}
    for call in args.calls.split(","):
        for head in args.heads.split(","):
            for hemi in HEMIS:
                for g in TRIAL[call]:
                    if args.candidate:
                        ok &= run_candidate(
                            head, hemi, call, g, args.tag, args.candidate, args.threads, args.after
                        )
                    r = show_run(head, hemi, call, args.tag, g)
                    if r:
                        rows[call].append((f"{head} {hemi}", g, r))
    for call, rs in rows.items():
        if not rs:
            continue
        surfaces = sorted({s for s, _, _ in rs})
        whole = len(surfaces) == 12 and len(rs) == 12 * len(TRIAL[call])
        print(
            f"\n{call}: {len(rs)} runs on {len(surfaces)} surfaces"
            + ("" if whole else " (not the whole trial: no verdict)")
        )
        bad = [f"{s} {g}" for s, g, r in rs if not r["same_faces"]]
        ok &= verdict(whole, "the same faces in the same order", not bad, ", ".join(bad[:4]))
        if call == "full":
            mine, theirs = (
                sum(leaf(r, f"{k}.folded") for _, _, r in rs) for k in ("sphere", "reference")
            )
            print(f"  folded faces in all: {mine:.0f}, FreeSurfer {theirs:.0f}")
            for k, who in (("sphere", "the candidate"), ("reference", "FreeSurfer")):
                s, g, n = max(
                    ((s, g, leaf(r, f"{k}.folded")) for s, g, r in rs), key=lambda x: x[2]
                )
                print(f"  most folded faces of {who}: {n:.0f} on {s}, {g}")
        # a candidate's own registration elsewhere is named, never left out
        gone = [f"{s} {g}" for s, g, r in rs if (leaf_of(r, "registered.mean") or 0) > ELSEWHERE]
        if out := elsewhere(call):
            print(
                f"  left out after the registration (FreeSurfer's own runs differ there): {', '.join(sorted(out))}"
            )
        if gone:
            print(f"  the candidate registers elsewhere than FreeSurfer: {', '.join(gone)}")
        for s in sorted(out & set(surfaces)):  # item 7: a surface left out is still watched
            text, good = [], True
            for x, g, r in rs:
                if x != s or "registered" not in r:
                    continue
                d = {
                    k: registered_apart(s, call, cand_variant(args.tag, g), k)
                    for k in RUNS_OF[call]
                }
                k = min(d, key=d.get)
                good &= d[k] <= ELSEWHERE
                text.append(f"{g} {d[k]:.3g} mm from {k}")
            if text:
                ok &= verdict(whole, f"{s} (left out): each registered sphere within {ELSEWHERE:g} mm of one of FreeSurfer's runs",
                              good, ", ".join(text))  # fmt: skip
        for name, better, own in [(*x, False) for x in POOLED[call]] + [
            (*x, True) for x in OWN.get(call, ())
        ]:
            q = spread(call, name, own, len(TRIAL[call]))
            per = {}
            for surface, _, r in rs:
                if after(name) and surface in out:
                    continue
                v = difference(r, name) if own else leaf_of(r, name)
                if v is not None:
                    per.setdefault(surface, []).append(v)
            if q is None or not per:
                print(f"  {name}: not there yet")
                continue
            mean = statistics.mean(statistics.mean(v) for v in per.values())
            at = (0.0 if own else q["mean"]) + (q["margin"] if better == "less" else -q["margin"])
            ok &= verdict(whole, f"{name}{' less FreeSurfer' if own else ''}, average", mean <= at if better == "less" else mean >= at,
                    f"{mean:.5g}, limit {at:.5g} (FreeSurfer's own {q['mean']:.5g})")  # fmt: skip
        far = [(s, statistics.mean(leaf_of(r, FAR) for x, _, r in rs if x == s)) for s in surfaces]
        q = spread(call, FAR, False, len(TRIAL[call]))
        if q:
            s, v = max(far, key=lambda x: x[1])
            ok &= verdict(
                whole,
                "no surface far off",
                v <= 2 * q["largest"],
                f"{s} {v:.4g}, limit {2 * q['largest']:.4g}",
            )
    return 0 if ok else 1


def verdict(whole: bool, what: str, good: bool, text: str) -> bool:
    """One item, printed; ``False`` only where a whole trial fails it."""
    print(f"  {('pass' if good else 'FAIL') if whole else '-':4s} {what}: {text}")
    return good or not whole


# ---------------------------------------------------------------- the lines printed, short command lines

NUMBER = re.compile(r"(?<![A-Za-z_])[-+]?(?:\d+\.\d*|\.\d+|\d+)(?:[eE][-+]?\d+)?|\bnan\b|\binf\b")
#: The lines whose count follows the descent (the spec's section 5: search).
FREE_LINES = re.compile(r"^(<n>: dt=<n>,\s+<n> negative triangles|expanding nbhd size|singular matrix in|taking momentum"
                        r"|<n>: <n> negative triangles|pass <n> complete|epoch <n>|terminating loop)")  # fmt: skip


def own_output(log: Path) -> str:
    """The sphere program's own output in a run's log."""
    text = log.read_text(errors="replace")
    at = text.rfind("== mris_sphere")
    return text[text.index("\n", at) + 1 : text.index("\n== status", at) + 1]


def line_forms(text: str) -> list[str]:
    out = []
    for line in text.splitlines():
        line = re.sub(
            r"host=\S+",
            "host=<h>",
            re.sub(r"(writing spherical brain to|reading) \S+", r"\1 <name>", line),
        )
        f = NUMBER.sub("<n>", line.rstrip())
        if not FREE_LINES.match(f):
            out.append(f)
    return out


def forms_text(head: str, hemi: str, call: str, variant: str, against: str, show: int = 0) -> str:
    logs = [
        folder(head, v, call, hemi) / "run.log"
        for v in (against if against != "recorded" else "e1", variant)
    ]
    if not all(x.is_file() for x in logs):
        return "-"
    a, b = (line_forms(own_output(x)) for x in logs)
    ops = [
        o
        for o in difflib.SequenceMatcher(a=a, b=b, autojunk=False).get_opcodes()
        if o[0] != "equal"
    ]
    text = "the same" if not ops else f"{len(ops)} differences"
    for tag, i1, i2, j1, j2 in ops[:show]:
        text += f"\n    {tag}: {a[i1:i2][:3]} -> {b[j1:j2][:3]}"
    return text


def forms(args: argparse.Namespace) -> int:
    for call in args.calls.split(","):
        for variant in args.variants.split(","):
            print(args.head, args.hemi, call, variant,
                  forms_text(args.head, args.hemi, call, variant, args.against, args.show))  # fmt: skip
    return 0


def cli_cases() -> list[tuple[str, list[str]]]:
    """Short command lines on fsaverage4's surfaces (2,562 vertices) and none."""
    run = ["surf/lh.inflated", "surf/out"]
    return [
        ("no-arguments", []), ("one-argument", run[:1]), ("three-arguments", [*run, "x"]),
        ("help-letter", ["-help"]), ("usage-letter", ["-u"]), ("question", ["-?"]), ("h", ["-h"]),
        ("double-dash-help", ["--help"]), ("double-dash-usage", ["--usage"]), ("version", ["--version"]),
        ("unknown", ["-zzz", *run]), ("dash", ["-", *run]), ("tol-no-number", ["-tol", "x", *run]),
        ("input-missing", ["surf/none", "surf/out"]), ("input-not-a-surface", ["surf/lh.sulc", "surf/out"]),
        ("no-original", ["-O", "none", *run]), ("a-missing-value", ["-a"]), ("seed-missing-value", ["-seed"]),
        ("quick", ["-q", "-p", "6", "-a", "128", "-seed", "1234", *run]), ("full", ["-seed", "1234", *run]),
        ("quick-any-case", ["-Q", "-Seed", "5", "-A", "8", *run]), ("keep-folds", ["-remove_negative", "0", *run]),
        ("no-geometry", ["-q", "-no-vol-geom", *run]), ("letter", ["-Anything", "4", "-q", *run]),
        ("output-unmade", ["-q", "surf/lh.inflated", "nofolder/out"]),
    ]  # fmt: skip


def cli(args: argparse.Namespace) -> int:
    d = ws() / "oracles" / "inputs" / "fs-sphere-compare" / "cli"
    (d / "surf").mkdir(parents=True, exist_ok=True)
    for name in ("inflated", "smoothwm", "sulc"):
        shutil.copyfile(
            fs_home() / "subjects" / "fsaverage4" / "surf" / f"lh.{name}", d / "surf" / f"lh.{name}"
        )
    differ = 0
    for name, argv in cli_cases():
        if args.only and name not in args.only.split(","):
            continue
        out = d / "surf" / "out"
        out.unlink(missing_ok=True)
        done = oracle_cache.run(["mris_sphere", *argv], env=official_env(1, d), cwd=d, outputs=[d], policy=policy(1),
                                timeout=600, runner="fs-sphere-cli", inputs=sorted((d / "surf").glob("lh.*")))  # fmt: skip
        made = out.is_file()
        text = f"{name}: status {done.returncode}, {'an' if made else 'no'} output"
        if args.show:
            for label, t in (("out", done.stdout), ("err", done.stderr)):
                text += "".join(f"\n    {label}| {x}" for x in t.splitlines()[-args.show :])
        if args.candidate:
            out.unlink(missing_ok=True)
            c = subprocess.run([*shlex.split(args.candidate), *argv], cwd=d, capture_output=True, text=True,
                               errors="replace", timeout=600)  # fmt: skip
            same = (c.returncode, out.is_file()) == (done.returncode, made)
            streams = [
                line_forms(a) == line_forms(b)
                for a, b in ((done.stdout, c.stdout), (done.stderr, c.stderr))
            ]
            differ += not (same and all(streams))
            text += f"; the candidate: status {c.returncode}, {'an' if out.is_file() else 'no'} output, standard output " \
                    f"{'the same' if streams[0] else 'DIFFERS'}, standard error {'the same' if streams[1] else 'DIFFERS'}"  # fmt: skip
        print(text, flush=True)
    return 1 if differ else 0


#: FreeSurfer's library behind ``-v``, ``-w`` and ``-debug``: its switches are turned on after the surfaces are read, so that no licence
#: file is ever opened; with ``-expand`` it leaves the expansion before the inflation out, as the default does (FS-1536)
DIAGNOSTICS = ws() / "oracles" / "freesurfer-8.2.0-unit" / "probes" / "fs_sphere_diagnostics"


def diagnostic_list() -> list[tuple[str, list[str], dict[str, str]]]:
    """Calls with a diagnostic option, or with ``-expand``: a name, the arguments, variables of the environment."""
    run = ["surf/lh.inflated", "surf/lh.out"]
    q = ["-q", "-seed", "1"]
    few = ["-seed", "1", "-a", "16", "-n", "3"]
    every = ["-angle", "0.5", "-spring", "0.25", "-tspring", "0.5", "-NLDIST", "0.5"]
    log = {"HOST": "abc"}
    return [
        ("quick-vertex", ["-v", "100", *q, "-in", "3", "-n", "2", *run], {}),
        ("quick-vertex-weights", ["-v", "7", *q, "-in", "2", "-n", "2", "-ispring", "0.5", "-itspring", "0.5", "-iarea", "0.5", "-inlarea", "0.5", "-area", "1", *run], {}),
        ("quick-log", ["-w", "50", *q, *run], log),
        ("quick-log-name", ["-w", "0", "-name", "abc", *q, "-in", "5", *run], {"HOST": "a-long-name"}),
        ("quick-debug", ["-debug", *q, *run], {}),
        ("quick-debug-log", ["-debug", "-w", "20", *q, *run], log),
        ("quick-adaptive", ["-debug", "-adaptive", *q, "-n", "20", "-dt", "0.5", *run], {}),
        ("quick-search", ["-debug", "-lm", *q, "-in", "20", *run], {}),
        ("full-vertex", ["-v", "100", *few, *run], {}),
        ("full-vertex-weights", ["-v", "1000", *few, *every, "-PAREA", "0.5", *run], {}),
        ("full-vertex-smoothing", ["-v", "1", "-debug", "-a", "0", "-n", "1", "-seed", "1", *run], {}),
        ("full-log", ["-w", "5", *few, *run], log),
        ("full-log-weights", ["-w", "0", *few, *every, "-curv", "0.5", "-NLAREA", "0.5", "-PAREA", "0.5", *run], log),
        ("full-debug", ["-debug", *few, *run], {}),
        ("full-debug-log", ["-debug", "-w", "4", *few, "-p", "2", *run], log),
        ("full-rotate", ["-debug", "-rotate", "20", "-30", "50", *few, *run], {}),
        ("expand", ["-expand", "0.5", *q, "-in", "20", *run], {}),
        ("expand-averages", ["-expand", "1", "-iavgs", "4", "-ispring", "0.5", "-i", "-in", "10", *few, *run], {}),
        ("expand-log", ["-expand", "0.5", "-w", "5", *q, "-in", "10", *run], log),
        ("expand-vertex", ["-expand", "0.5", "-v", "100", *q, "-in", "2", "-n", "1", *run], {}),
    ]  # fmt: skip


def same_file(a: Path, b: Path) -> bool:
    """A surface by its positions and faces, any other file by its bytes."""
    if not a.is_file() or not b.is_file():
        return False
    if a.read_bytes()[:3] == b.read_bytes()[:3] == b"\xff\xff\xfe":
        return all(
            np.array_equal(x, y) for x, y in zip(read_surface(a), read_surface(b), strict=True)
        )
    return a.read_bytes() == b.read_bytes()


def diagnostics(args: argparse.Namespace) -> int:
    # the lines about time and memory, and the program's name, are each program's own
    own = re.compile(r"FSRUNTIME@|#VMPC#|mris_sphere done|spherical transformation took|larmorx: |unfolding took")  # fmt: skip
    vm = re.compile(r"VmPeak +\d+")
    good = total = 0
    for name, argv, extra in diagnostic_list():
        if args.only and name not in args.only.split(","):
            continue
        sides = {}
        for who, command in (("fs", str(DIAGNOSTICS)), ("candidate", args.candidate)):
            if not command:
                continue
            d = ws() / "oracles" / "inputs" / "fs-sphere-compare" / "diagnostics" / f"{name}-{who}"
            shutil.rmtree(d, ignore_errors=True)
            (d / "surf").mkdir(parents=True)
            for f in ("inflated", "smoothwm"):
                shutil.copyfile(fs_home() / "subjects" / "fsaverage4" / "surf" / f"lh.{f}", d / "surf" / f"lh.{f}")  # fmt: skip
            env = {k: v for k, v in os.environ.items() if not k.startswith(("DIAG", "FREESURFER", "HOST"))}  # fmt: skip
            env |= {"LC_ALL": "C", "USER": "probe", "OMP_NUM_THREADS": "1", **extra}
            ran = subprocess.run([*shlex.split(command), *argv], cwd=d, capture_output=True, text=True, errors="replace", env=env, timeout=900)  # fmt: skip
            texts = [
                [vm.sub("VmPeak <n>", x) for x in t.splitlines() if not own.match(x)]
                for t in (ran.stdout, ran.stderr)
            ]
            sides[who] = (d, ran.returncode, texts)
        a, status, texts = sides["fs"]
        made = sorted(str(p.relative_to(a)) for p in a.rglob("*") if p.is_file())
        if not args.candidate:
            print(f"{name}: status {status}, {len(texts[0])} and {len(texts[1])} lines, files {' '.join(made)}")  # fmt: skip
            continue
        b, theirs, others = sides["candidate"]
        made += [m for m in sorted(str(p.relative_to(b)) for p in b.rglob("*") if p.is_file()) if m not in made]  # fmt: skip
        faults = [m for m in made if not same_file(a / m, b / m)]
        faults += [w for w, x, y in zip(("standard output", "standard error"), texts, others, strict=True) if x != y]  # fmt: skip
        faults += [f"status {theirs} for {status}"] if theirs != status else []
        print(f"{name}: {'DIFFER: ' + ', '.join(faults) if faults else 'equal'}", flush=True)
        for x, y in zip(texts, others, strict=True) if args.show else ():
            print("\n".join([z for z in difflib.unified_diff(x, y, lineterm="", n=0) if not z.startswith("@@")][: args.show]))  # fmt: skip
        good += not faults
        total += 1
    if args.candidate:
        print(f"{good} of {total} equal")
    return 0 if good == total else 1


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer's program (never served from the cache) and the candidate in turns."""
    for call in args.calls.split(","):
        for n in (int(x) for x in args.threads.split(",")):
            times: dict[str, list[float]] = {"FreeSurfer": [], "candidate": []}
            for _ in range(args.repeats):
                for who in times:
                    home = folder(args.head, f"speed-{who}", call, args.hemi)
                    sub = home / HEADS[args.head]
                    for d in ("surf", "scripts"):
                        (sub / d).mkdir(parents=True, exist_ok=True)
                    for name in CALLS[call]["files"]:
                        file = f"{args.hemi}.{name}"
                        shutil.copyfile(recorded(args.head) / "surf" / file, sub / "surf" / file)
                    argv = fill(CALLS[call]["args"], args.head, args.hemi, n)
                    program = (
                        [str(fs_home() / "bin" / "mris_sphere")]
                        if who == "FreeSurfer"
                        else shlex.split(args.candidate)
                    )
                    env = official_env(n, home) if who == "FreeSurfer" else dict(os.environ)
                    t0 = time.monotonic()
                    subprocess.run(
                        [*program, *argv],
                        cwd=sub / "scripts",
                        env=env,
                        capture_output=True,
                        check=True,
                    )
                    times[who].append(time.monotonic() - t0)
            m = {w: statistics.median(t) for w, t in times.items()}
            print(f"{args.head} {args.hemi} {call} {n} threads: FreeSurfer {m['FreeSurfer']:.1f} s, candidate {m['candidate']:.1f} s "
                  f"({m['FreeSurfer'] / m['candidate']:.2f} times)", flush=True)  # fmt: skip
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    s = p.add_subparsers(dest="command", required=True)
    s.add_parser("heads").set_defaults(run=heads)
    q = s.add_parser("queue")
    q.add_argument("--variants", required=True)
    q.add_argument("--heads", default=",".join(HEADS))
    q.add_argument("--call", choices=list(CALLS), required=True)
    q.add_argument("--threads", type=int, default=1)
    q.add_argument("--after", action="store_true")
    q.set_defaults(run=queue)
    j = s.add_parser("job")
    j.add_argument("--head", required=True, choices=list(HEADS))
    j.add_argument("--variant", required=True)
    j.add_argument("--call", choices=list(CALLS), required=True)
    j.add_argument("--hemi", choices=HEMIS, required=True)
    j.add_argument("--threads", type=int, default=1)
    j.add_argument("--after", action="store_true")
    j.set_defaults(run=job)
    s.add_parser("base").set_defaults(run=base)
    b = s.add_parser("band")
    b.add_argument("--calls", default="full,quick")
    b.add_argument("--write", action="store_true")
    b.add_argument("--new", action="store_true", help="only the runs and pairs band.json lacks")
    b.set_defaults(run=band)
    n = s.add_parser("limits")
    n.add_argument("--runs", type=int, default=3, help="a candidate's runs a surface")
    n.add_argument(
        "--every", action="store_true", help="keep the surfaces that FreeSurfer registers elsewhere"
    )
    n.set_defaults(run=limits)
    b = s.add_parser("tables")
    b.add_argument("--runs", type=int, default=3)
    b.set_defaults(run=tables)
    h = s.add_parser("chance")
    h.add_argument("--runs", type=int, default=3)
    h.add_argument("--draws", type=int, default=100000)
    h.set_defaults(run=chance)
    c = s.add_parser("candidate")
    c.add_argument("--head", required=True, choices=list(HEADS))
    c.add_argument("--hemi", choices=HEMIS, required=True)
    c.add_argument("--call", choices=list(CALLS), required=True)
    c.add_argument("--input", default="recorded")
    c.add_argument("--json")
    t = s.add_parser("trial")
    t.add_argument("--heads", default=",".join(HEADS))
    t.add_argument("--calls", default="full,quick")
    for x, needed in ((c, True), (t, False)):
        x.add_argument("--tag", required=True)
        x.add_argument("--candidate", required=needed)
        x.add_argument("--threads", type=int, default=4)
        x.add_argument("--after", action="store_true")
    c.set_defaults(run=candidate)
    t.set_defaults(run=trial)
    f = s.add_parser("forms")
    f.add_argument("--head", required=True, choices=list(HEADS))
    f.add_argument("--hemi", choices=HEMIS, required=True)
    f.add_argument("--calls", default="full,quick")
    f.add_argument("--variants", required=True)
    f.add_argument("--against", default="e1")
    f.add_argument("--show", type=int, default=0)
    f.set_defaults(run=forms)
    i = s.add_parser("cli")
    i.add_argument("--candidate")
    i.add_argument("--only")
    i.add_argument("--show", type=int, default=0)
    i.set_defaults(run=cli)
    g = s.add_parser("diagnostics")
    g.add_argument("--candidate")
    g.add_argument("--only")
    g.add_argument("--show", type=int, default=0)
    g.set_defaults(run=diagnostics)
    v = s.add_parser("speed")
    v.add_argument("--head", required=True, choices=list(HEADS))
    v.add_argument("--hemi", choices=HEMIS, required=True)
    v.add_argument("--calls", default="full,quick")
    v.add_argument("--threads", default="1,4,8")
    v.add_argument("--repeats", type=int, default=3)
    v.add_argument("--candidate", required=True)
    v.set_defaults(run=speed)
    m = s.add_parser("measure")
    for name in ("reference", "other", "original"):
        m.add_argument(name)
    m.set_defaults(run=measure)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
