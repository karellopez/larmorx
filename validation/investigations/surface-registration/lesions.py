# SPDX-License-Identifier: Apache-2.0
"""``python -P lesions.py make|surfaces|mixed|patches|measure``: lesions of our own making laid over healthy heads, where the
right answer is known: the place each vertex outside of the lesion goes to without it.

``make`` takes four of the recorded heads (complete surfaces, no tumour) and gives each hemisphere one lesion; which
kind and size is a fixed list (:data:`LESIONS`), where it lies is drawn at random (a fixed seed) among the places
whose border to the medial wall is far enough. All vertices of the smoothed white surface within a distance along the
surface move, the mesh stays:

- *cavity* (an old stroke, a resection): the folds are gone, the patch spans its rim like a membrane and sinks
  inwards; its sulcal depth becomes that of one wide, deep sulcus;
- *swelling* (a tumour under the cortex): the folds are gone and the patch bulges outwards.

``surfaces`` runs FreeSurfer 8.2.0's own programs on the changed surface, as recon-all does: ``mris_inflate`` (it
writes the sulcal depth), ``mris_sphere``, ``mris_register``. So the lesion also changes the sphere all around it, as
a real one does (``spheres``: without the last program). The results are heads of the bench (``<head>-lesion``) that ``originals.py`` and ``ours.py``
take like any other, with two weights: ``outside`` (0 in the lesion, 1 elsewhere) and, for a border drawn
too wide or too narrow, ``outside+5`` and ``outside-5`` (mm).

``mixed`` asks which of the two does the harm: heads ``<head>-lesionmap`` (the healthy head's sphere with the lesioned
one's sulcal depth) and ``<head>-lesionsphere`` (the other way round), for ``ours.py``; ``measure --how lesionmap``.

``patches`` changes the map alone, on many more hemispheres (``--heads``, default the fifty with hand-drawn parcels): the sphere
stays, and in a patch of 20, 30 or 40 mm the sulcal depth becomes, five millimetres within the rim, *flat* (the mean), *deep* (0.8 of
its spread below) or *wrong* (the patch's own folds, turned half round its middle). Heads ``<head>-patch``.

``measure <method>[=<healthy method>] ... [--heads GROUP]``: how far each vertex outside of the lesion lies from where the same method puts it on the
healthy head (mm on fsLR's sphere of 100 mm), by its distance from the lesion's rim, each vertex counted by its area."""

from __future__ import annotations

import argparse
import json
import os
import shutil
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from pathlib import Path

import nibabel as nb
import numpy as np
from common import (
    FS_HEMI,
    HEADS,
    HEMIS,
    RADIUS,
    RUNS,
    WORK,
    Locator,
    folder,
    load_head,
    named,
    on_sphere,
    read_surface,
    sample,
    save_json,
    vertex_areas,
    write_map,
    write_surface,
)

SEED = 20261224
#: head, hemisphere: the kind and how far it reaches along the surface (mm).
LESIONS = {
    ("ds000005", "L"): ("cavity", 40),
    ("ds000005", "R"): ("swelling", 20),
    ("ds000228", "L"): ("swelling", 40),
    ("ds000228", "R"): ("cavity", 20),
    ("ds002422", "L"): ("cavity", 20),
    ("ds002422", "R"): ("swelling", 40),
    ("ds004173", "L"): ("swelling", 20),
    ("ds004173", "R"): ("cavity", 40),
}
#: How far the patch sinks or bulges, as a share of how far the lesion reaches.
DEPTH = {"cavity": 0.5, "swelling": -0.2}
RINGS = ((0, 10), (10, 20), (20, 40), (40, np.inf))


def name(head: str) -> str:
    return f"{head}-lesion"


def surf(head: str) -> Path:
    run, subject, _ = HEADS[head]
    return RUNS / run / "subjects" / subject / "surf"


def edges(xyz: np.ndarray, faces: np.ndarray):
    """The mesh's edges as a sparse matrix of their lengths."""
    from scipy.sparse import csr_matrix

    a, b = faces.ravel(), faces[:, [1, 2, 0]].ravel()
    a, b = np.r_[a, b], np.r_[b, a]
    # (each edge comes from its two triangles: kept once)
    keep = np.unique(a * len(xyz) + b, return_index=True)[1]
    a, b = a[keep], b[keep]
    return csr_matrix((np.linalg.norm(xyz[a] - xyz[b], axis=1) + 1e-9, (a, b)), (len(xyz),) * 2)


def along(graph, start: np.ndarray, limit: float = np.inf) -> np.ndarray:
    """The distance along the mesh from the nearest of ``start``."""
    from scipy.sparse.csgraph import dijkstra

    return dijkstra(graph, indices=start, limit=limit, min_only=True)


def membrane(xyz: np.ndarray, graph, inside: np.ndarray) -> np.ndarray:
    """``xyz`` with the vertices ``inside`` in the middle of their neighbours, the others where they are."""
    from scipy.sparse import diags
    from scipy.sparse.linalg import splu

    ones = graph.copy()
    ones.data[:] = 1.0
    rows = ones[inside]
    count = np.asarray(rows.sum(1)).ravel()
    system = diags(count) - rows[:, inside]
    right = rows[:, ~inside] @ xyz[~inside]
    out = xyz.copy()
    out[inside] = splu(system.tocsc()).solve(right)
    return out


def make(head: str, hemi: str, rng: np.random.Generator) -> None:
    kind, reach = LESIONS[head, hemi]
    h = FS_HEMI[hemi]
    healthy = load_head(head, hemi)
    path = surf(head) / f"{h}.smoothwm"
    xyz, faces, info = nb.freesurfer.read_geometry(path, read_metadata=True)
    faces = faces.astype(np.int64)
    graph = edges(xyz, faces)
    cortex = healthy.maps["cortex"]
    far = along(graph, np.flatnonzero(~cortex)) > 0.6 * reach
    area = vertex_areas(xyz, faces) * far
    centre = int(rng.choice(len(xyz), p=area / area.sum()))
    distance = along(graph, np.array([centre]))
    inside = distance < reach
    flat = membrane(xyz, graph, inside)
    # inwards: from the patch's middle towards the hemisphere's
    inwards = xyz.mean(0) - flat[inside].mean(0)
    inwards /= np.linalg.norm(inwards)
    from_rim = along(graph, np.flatnonzero(~inside))
    bump = np.sin(0.5 * np.pi * np.clip(from_rim / from_rim[inside].max(), 0, 1))
    moved = flat + (DEPTH[kind] * reach * bump)[:, None] * inwards
    out = folder(name(head), hemi)
    subject = out / "subject" / "surf"
    if subject.exists():
        shutil.rmtree(subject.parent)
    subject.mkdir(parents=True)
    nb.freesurfer.write_geometry(subject / f"{h}.smoothwm", moved, faces, volume_info=info)
    # the distance along the healthy surface from the lesion's rim: below 0 inside
    rim = np.where(inside, -from_rim, along(graph, np.flatnonzero(inside)))
    for text, more in (("outside", 0), ("outside+5", 5), ("outside-5", -5)):
        write_map(out / f"{text}.shape.gii", (rim > more).astype(float), hemi, text)
    np.savez_compressed(out / "lesion.npz", rim=rim.astype(np.float32), centre=centre)
    whole = vertex_areas(xyz, faces)
    save_json(
        out / "lesion.json",
        {
            "kind": kind,
            "reach": reach,
            "centre": centre,
            "vertices": int(inside.sum()),
            "cm2": round(float(whole[inside].sum()) / 100, 1),
            "cm2_after": round(float(vertex_areas(moved, faces)[inside].sum()) / 100, 1),
            "share": round(float(whole[inside].sum() / whole.sum()), 4),
        },
    )
    print(head, hemi, (out / "lesion.json").read_text().replace("\n", ""), flush=True)


def patches(head: str, hemi: str, number: int) -> None:
    """The head's sulcal depth with a patch of it changed."""
    kind = ("flat", "deep", "wrong")[number % 3]
    reach = (20, 30, 40)[number // 3 % 3]
    rng = np.random.default_rng([SEED, number])
    h = load_head(head, hemi)
    middle, cortex, sulc = h.maps["middle"].astype(float), h.maps["cortex"], h.maps["sulc"]
    graph = edges(middle, h.faces)
    far = along(graph, np.flatnonzero(~cortex)) > 0.6 * reach
    area = vertex_areas(middle, h.faces) * far
    centre = int(rng.choice(len(middle), p=area / area.sum()))
    inside = along(graph, np.array([centre]), reach) < reach
    from_rim = along(graph, np.flatnonzero(~inside))
    rim = np.where(inside, -from_rim, along(graph, np.flatnonzero(inside)))
    mean, spread = sulc[cortex].mean(), sulc[cortex].std()
    new = np.full(len(sulc), mean - (0.8 * spread if kind == "deep" else 0.0))
    if kind == "wrong":
        u = on_sphere(h.sphere, 1.0)
        c = u[centre]
        face, weight = Locator(u, h.faces).find(2 * (u[inside] @ c)[:, None] * c - u[inside])
        new[inside] = sample(sulc, h.faces, face, weight)
    much = np.clip(from_rim / 5, 0, 1)
    out = folder(f"{head}-patch", hemi)
    out.mkdir(parents=True, exist_ok=True)
    sphere = out / "sphere.surf.gii"
    if not sphere.is_symlink():
        sphere.symlink_to(folder(head, hemi) / "sphere.surf.gii")
    write_map(out / "sulc.shape.gii", sulc + much * (new - sulc), hemi, f"{head}_{kind}{reach}")
    for text, more in (("outside", 0), ("outside+5", 5), ("outside-5", -5)):
        write_map(out / f"{text}.shape.gii", (rim > more).astype(float), hemi, text)
    np.savez_compressed(out / "lesion.npz", rim=rim.astype(np.float32), centre=centre)
    save_json(out / "lesion.json", {"kind": kind, "reach": reach, "centre": centre})


def freesurfer(program: str, args: list[str], threads: int, cwd: Path, inputs: list[Path]):
    """A program of FreeSurfer 8.2.0's official package as a black box, through the oracle cache."""
    from larmorx_validation import oracle_cache
    from larmorx_validation.freesurfer_unit import freesurfer_env

    env = freesurfer_env()
    env |= {
        "PATH": f"{env['FREESURFER_HOME']}/bin:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": str(threads),
        "FS_OMP_NUM_THREADS": str(threads),
        "HOME": str(cwd),
        "USER": "bench",
        "FS_DISABLE_LANG": "1",
    }
    if "LD_LIBRARY_PATH" in os.environ:
        env["LD_LIBRARY_PATH"] = os.environ["LD_LIBRARY_PATH"]
    done = oracle_cache.run(
        [program, *args],
        env=env,
        cwd=cwd,
        outputs=[cwd],
        policy=oracle_cache.Policy(threads=threads, family="freesurfer", formats="freesurfer"),
        runner="surface-registration",
        timeout=14400,
        inputs=inputs,
    )
    if done.returncode != 0:
        raise RuntimeError(f"{program} {args} -> {done.returncode}\n{done.stdout}\n{done.stderr}")
    return done


def surfaces(head: str, hemi: str, threads: int, register: bool = True) -> None:
    """The lesioned hemisphere through recon-all's three steps, and the bench's files of it. A step whose file is
    there is not repeated (a run above one thread is served from the cache only from its second time on)."""
    out = folder(name(head), hemi)
    s = out / "subject" / "surf"
    h = FS_HEMI[hemi]
    white = s / f"{h}.smoothwm"
    noted = out / "subject.json"
    seconds = json.loads(noted.read_text()) if noted.is_file() else {}

    def step(program: str, args: list[str], inputs: list[Path]) -> None:
        if program in seconds:
            return
        done = freesurfer(program, args, threads, s, inputs)
        seconds[program] = done.seconds
        save_json(noted, seconds)

    step("mris_inflate", [f"{h}.smoothwm", f"{h}.inflated"], [white])
    sphere = ["-threads", str(threads), "-seed", "1234", f"{h}.inflated", f"{h}.sphere"]
    step("mris_sphere", sphere, [white, s / f"{h}.inflated"])
    xyz, faces = nb.freesurfer.read_geometry(s / f"{h}.sphere")
    write_surface(out / "sphere.surf.gii", xyz, faces, hemi, sphere=True)
    changed_white, _ = nb.freesurfer.read_geometry(white)
    write_surface(out / "smoothwm.surf.gii", changed_white, faces, hemi, sphere=False)
    sound, _ = nb.freesurfer.read_geometry(surf(head) / f"{h}.smoothwm")
    write_surface(folder(head, hemi) / "smoothwm.surf.gii", sound, faces, hemi, sphere=False)
    sulc = -nb.freesurfer.read_morph_data(s / f"{h}.sulc")
    write_map(out / "sulc.shape.gii", sulc, hemi, f"{name(head)}_{hemi}_sulc")
    maps = load_head(head, hemi).maps
    maps["sulc"] = sulc.astype(np.float64)
    np.savez_compressed(out / "maps.npz", **maps)
    print("sphere", head, hemi, seconds, flush=True)
    if register:
        from larmorx_validation.freesurfer_unit import freesurfer_env

        atlas = f"{freesurfer_env()['FREESURFER_HOME']}/average"
        atlas += f"/{h}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif"
        more = ["-curv", "-threads", str(threads), f"{h}.sphere", atlas, f"{h}.sphere.reg"]
        step("mris_register", more, [white, s / f"{h}.sulc", s / f"{h}.sphere"])
        reg, _ = nb.freesurfer.read_geometry(s / f"{h}.sphere.reg")
        write_surface(out / "sphere.reg.surf.gii", reg, faces, hemi, sphere=True)
        print("done", head, hemi, seconds, flush=True)


def mixed(head: str, hemi: str) -> None:
    whole, hurt = folder(head, hemi), folder(name(head), hemi)
    for how, sphere, sulc in (("lesionmap", whole, hurt), ("lesionsphere", hurt, whole)):
        out = folder(f"{head}-{how}", hemi)
        out.mkdir(parents=True, exist_ok=True)
        links = {"sphere.surf.gii": sphere, "sulc.shape.gii": sulc}
        links |= {f: hurt for f in ("outside.shape.gii", "lesion.npz", "lesion.json")}
        for file, of in links.items():
            if not (out / file).is_symlink():
                (out / file).symlink_to(of / file)


def errors(head: str, hemi: str, method: str, healthy: str, how: str) -> dict:
    """How far ``method`` on the lesioned head puts each vertex from ``healthy`` on the healthy one."""
    whole, hurt = folder(head, hemi), folder(f"{head}-{how}", hemi)
    a, faces = read_surface(whole / f"{healthy}.surf.gii")
    b, _ = read_surface(hurt / f"{method}.surf.gii")
    half = np.linalg.norm(on_sphere(a, 1.0) - on_sphere(b, 1.0), axis=1) / 2
    mm = RADIUS * 2 * np.arcsin(np.clip(half, 0, 1))
    maps = load_head(head, hemi).maps
    with np.load(hurt / "lesion.npz") as z:
        rim = z["rim"]
    area = vertex_areas(maps["middle"].astype(float), faces) * maps["cortex"]
    out = {}
    for low, high in RINGS:
        ring = (rim > low) & (rim <= high) & (area > 0)
        out[f"{low}-{high}"] = float(np.average(mm[ring], weights=area[ring]))
    near = (rim > 0) & (rim <= 20) & (area > 0)
    order = np.argsort(mm[near])
    total = np.cumsum(area[near][order])
    out["p95"] = float(mm[near][order][np.searchsorted(total, 0.95 * total[-1])])
    outside = (rim > 0) & (area > 0)
    out["outside"] = float(np.average(mm[outside], weights=area[outside]))
    return out


def measure(methods: list[str], heads: list[str] | None, how: str) -> None:
    keys = [f"{a}-{b}" for a, b in RINGS] + ["p95", "outside"]
    print("| method | " + " | ".join(keys) + " |\n|" + "---|" * (len(keys) + 1))
    whom = [(h, x) for h in named(heads) for x in HEMIS] if heads else list(LESIONS)
    for text in methods:
        method, _, healthy = text.partition("=")
        rows = {
            f"{h} {x}": errors(h, x, method, healthy or method.split("-")[0], how)
            | json.loads((folder(f"{h}-{how}", x) / "lesion.json").read_text())
            for h, x in whom
            if (folder(f"{h}-{how}", x) / f"{method}.surf.gii").is_file()
        }
        means = {k: float(np.mean([r[k] for r in rows.values()])) for k in keys}
        save_json(WORK / "results" / f"{how}-{method}.json", {"rows": rows, "means": means})
        print(f"| {method} ({len(rows)}) | " + " | ".join(f"{means[k]:.2f}" for k in keys) + " |")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("step", choices=("make", "spheres", "surfaces", "mixed", "patches", "measure"))
    p.add_argument("methods", nargs="*")
    p.add_argument("--heads", nargs="*", help="of patches: heads or groups of them (common.named)")
    p.add_argument("--how", help="of measure: lesionmap, lesionsphere (mixed)")
    p.add_argument("--threads", type=int, default=2)
    p.add_argument("--jobs", type=int, default=2)
    a = p.parse_args()
    if a.step == "make":
        rng = np.random.default_rng(SEED)
        for head, hemi in LESIONS:
            make(head, hemi, rng)
    elif a.step in ("surfaces", "spheres"):
        with ThreadPoolExecutor(a.jobs) as pool:
            whom = [k for k in LESIONS if not a.heads or k[0] in a.heads]
            jobs = [pool.submit(surfaces, h, x, a.threads, a.step == "surfaces") for h, x in whom]
            for job in jobs:
                job.result()
        print("FINISHED", a.step, flush=True)
    elif a.step == "patches":
        whom = [(h, x) for h in named(a.heads or ["drawn"]) for x in HEMIS]
        with ProcessPoolExecutor(a.jobs) as pool:
            for job in [pool.submit(patches, h, x, i) for i, (h, x) in enumerate(whom)]:
                job.result()
    elif a.step == "mixed":
        for head, hemi in LESIONS:
            if (folder(name(head), hemi) / "sulc.shape.gii").is_file():
                mixed(head, hemi)
    else:
        measure(a.methods, a.heads, a.how or ("patch" if a.heads else "lesion"))


if __name__ == "__main__":
    main()
