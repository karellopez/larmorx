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

Commands: ``queue`` (the band's jobs, one command line each), ``job`` (one run and the programs after
it), ``band`` (every run measured against the recorded one, ``band.json`` with ``--write``), ``measure``
(one sphere file against another).
"""

from __future__ import annotations

import argparse
import json
import re
import shlex
import shutil
import sys
import time
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np
from scipy import sparse
from scipy.sparse import csgraph

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

from compare import HEADS, fs_home, official_env, perturb_mgz, subject_mri, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

HEMIS = ("lh", "rh")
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
    return float(np.corrcoef(nf.read_morph_data(a)[where], nf.read_morph_data(b)[where])[0, 1])


# ---------------------------------------------------------------- runs


def policy(threads: int) -> oracle_cache.Policy:
    return oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=VOLATILE
    )


def official(sub: Path, where: str, argv: list[str], threads: int, log: Path) -> None:
    """One official program in the run's subject folder, through the cache; every file of the folder
    is part of the key. Ends the job when it fails."""
    env = official_env(threads, sub.parent)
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
        argv = fill(CALLS[call]["args"], head, hemi, n)
        if variant.startswith("s"):
            argv[argv.index("-seed") + 1] = str(seed)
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
    m = s.add_parser("measure")
    for name in ("reference", "other", "original"):
        m.add_argument(name)
    m.set_defaults(run=measure)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    raise SystemExit(main())
