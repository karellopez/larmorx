# SPDX-License-Identifier: Apache-2.0
"""What every step of the surface-registration bench shares: where things are, the heads, the
meshes and maps, the container the original programs run in, and the geometry on the sphere.

The recorded heads are read only (``oracles/freesurfer-8.2.0/runs``): ``prepare.py`` copies what
the bench reads into ``oracles/inputs/surface-registration/`` and everything after works there.
"""

from __future__ import annotations

import json
import os
from dataclasses import dataclass
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent


def workspace() -> Path:
    for p in HERE.parents:
        if (p / "oracles").is_dir() and (p / "tags").is_dir():
            return p
    raise SystemExit("the workspace (the folder that holds oracles/ and tags/) was not found")


WS = workspace()
RUNS = WS / "oracles/freesurfer-8.2.0/runs"
IMAGE = WS / "oracles/images/fmriprep-25.2.6.sif"
WORK = WS / "oracles/inputs/surface-registration"
#: The six recorded heads: name in the tables -> (recording, subject, who).
HEADS = {
    "ds000005": ("ds000005-sub-01-classic", "sub-01", "adult, 3 T"),
    "ds000228": ("ds000228-sub-pixar008-classic", "sub-pixar008", "child of 3.5 years"),
    "ds002422": ("ds002422-sub-02-classic", "sub-02", "adult, 1.5 T"),
    "ds004173": ("ds004173-sub-603309-classic", "sub-603309", "strong motion"),
    "ds005003": ("ds005003-sub-RS001-classic", "sub-RS001", "glioma"),
    "ds005454": ("ds005454-sub-16-classic", "sub-16", "adult, 3 T"),
}
#: The same six heads, from the same images, with the surfaces of recon-all's other stream (v8's
#: networks): the same person twice, by two ways that share little (``again.py``).
AGAIN = {
    f"{h}-v8": (run.replace("-classic", "-v8"), subject, who)
    for h, (run, subject, who) in HEADS.items()
}
#: Forty people never used to choose a price (``new_heads.py``): name -> what it chose and fetched.
NEW = json.loads((HERE / "new_heads.json").read_text(encoding="utf-8"))["heads"]
#: Of them: one table's worth of ages, field strengths and tumours; those who saw the film; those MSM ran.
TABLE = tuple(h for h, v in NEW.items() if v["table"])
FILM = tuple(h for h, v in NEW.items() if v["film"])
MSM_TABLE = tuple(h for h, v in NEW.items() if v["msm"] == "table")
MSM_FILM = tuple(h for h, v in NEW.items() if v["msm"] and v["film"])
#: Fifty people whose parcels were drawn by hand (``drawn_heads.py``).
DRAWN = json.loads((HERE / "drawn_heads.json").read_text(encoding="utf-8"))["heads"]
MSM_DRAWN = tuple(h for h, v in DRAWN.items() if v["msm"])
#: Sixty people an average of larmorx's own is made of (``standard_heads.py``); never measured.
STANDARD = json.loads((HERE / "standard_heads.json").read_text(encoding="utf-8"))["heads"]
#: People with a brain tumour and their healthy partners (``tumours.py``).
TUMOURS = json.loads((HERE / "tumour_heads.json").read_text(encoding="utf-8"))["heads"]
HEMIS = ("L", "R")
FS_HEMI = {"L": "lh", "R": "rh"}
RADIUS = 100.0


def named(names: list[str] | None) -> list[str]:
    """Heads by name, or by the name of a group: ``new``, ``table``, ``film``, ``msm-table``, ``msm-film``,
    ``drawn``, ``msm-drawn``, ``standard``, ``tumours``, ``patients`` (of them); ``drawn-patch``: their patched maps (``lesions.py``)."""
    groups = {"new": tuple(NEW), "table": TABLE, "film": FILM}
    groups |= {"standard": tuple(STANDARD), "drawn-patch": tuple(f"{h}-patch" for h in DRAWN)}
    groups |= {"tumours": tuple(TUMOURS)}
    groups |= {"patients": tuple(h for h, v in TUMOURS.items() if "cm3" in v)}
    groups |= {"msm-table": MSM_TABLE, "msm-film": MSM_FILM}
    groups |= {"drawn": tuple(DRAWN), "msm-drawn": MSM_DRAWN}
    return [h for n in names or HEADS for h in groups.get(n, (n,))]


def folder(head: str, hemi: str) -> Path:
    return WORK / "heads" / head / hemi


def atlas(name: str) -> Path:
    """A file of sMRIPrep's atlas folder (Apache-2.0 package data; prepare.py copies it from the
    image, the same bytes as the clone's)."""
    return WORK / "smriprep" / "atlases" / name


def ref_sphere(hemi: str) -> Path:
    return atlas(f"fsaverage.{hemi}_LR.spherical_std.164k_fs_LR.surf.gii")


def ref_sulc(hemi: str) -> Path:
    return atlas(f"{hemi}.refsulc.164k_fs_LR.shape.gii")


def fslr(hemi: str, what: str) -> Path:
    """A file of TemplateFlow's fsLR template with 32k vertices (the image's copy)."""
    base = WORK / "smriprep" / "tpl-fsLR"
    return (
        base
        / {
            "sphere": f"tpl-fsLR_hemi-{hemi}_den-32k_sphere.surf.gii",
            "roi": f"tpl-fsLR_hemi-{hemi}_den-32k_desc-nomedialwall_dparc.label.gii",
            "middle": f"tpl-fsLR_den-32k_hemi-{hemi}_midthickness.surf.gii",
            "area": f"tpl-fsLR_hemi-{hemi}_den-32k_desc-vaavg_midthickness.shape.gii",
            "inflated": f"tpl-fsLR_den-32k_hemi-{hemi}_inflated.surf.gii",
            "very_inflated": f"tpl-fsLR_den-32k_hemi-{hemi}_veryinflated.surf.gii",
        }[what]
    )


# ------------------------------------------------------------------------------------- files


def write_surface(path: Path, xyz: np.ndarray, faces: np.ndarray, hemi: str, sphere: bool) -> None:
    """A GIFTI surface as Workbench and MSM read it."""
    meta = {
        "AnatomicalStructurePrimary": {"L": "CortexLeft", "R": "CortexRight"}[hemi],
        "GeometricType": "Spherical" if sphere else "Anatomical",
    }
    image = nb.gifti.GiftiImage(
        darrays=[
            nb.gifti.GiftiDataArray(
                np.asarray(xyz, np.float32),
                intent="NIFTI_INTENT_POINTSET",
                datatype="NIFTI_TYPE_FLOAT32",
                meta=nb.gifti.GiftiMetaData(meta),
            ),
            nb.gifti.GiftiDataArray(
                np.asarray(faces, np.int32),
                intent="NIFTI_INTENT_TRIANGLE",
                datatype="NIFTI_TYPE_INT32",
            ),
        ]
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    nb.save(image, path)


def write_map(path: Path, values: np.ndarray, hemi: str, name: str) -> None:
    image = nb.gifti.GiftiImage(
        meta=nb.gifti.GiftiMetaData(
            {"AnatomicalStructurePrimary": {"L": "CortexLeft", "R": "CortexRight"}[hemi]}
        ),
        darrays=[
            nb.gifti.GiftiDataArray(
                np.asarray(values, np.float32),
                intent="NIFTI_INTENT_SHAPE",
                datatype="NIFTI_TYPE_FLOAT32",
                meta=nb.gifti.GiftiMetaData({"Name": name}),
            )
        ],
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    nb.save(image, path)


def read_surface(path: Path) -> tuple[np.ndarray, np.ndarray]:
    g = nb.load(path)
    xyz = g.get_arrays_from_intent("NIFTI_INTENT_POINTSET")[0].data.astype(np.float64)
    faces = g.get_arrays_from_intent("NIFTI_INTENT_TRIANGLE")[0].data.astype(np.int64)
    return xyz, faces


def read_map(path: Path) -> np.ndarray:
    return nb.load(path).darrays[0].data.astype(np.float64)


@dataclass
class Head:
    """One hemisphere of one head: its native mesh and maps."""

    name: str
    hemi: str
    sphere: np.ndarray
    faces: np.ndarray
    maps: dict[str, np.ndarray]


def load_head(head: str, hemi: str) -> Head:
    d = folder(head, hemi)
    xyz, faces = read_surface(d / "sphere.surf.gii")
    with np.load(d / "maps.npz") as z:
        maps = {k: z[k] for k in z.files}
    return Head(head, hemi, xyz, faces, maps)


def changed(path: Path, kind: str, hemi: str) -> Path:
    """``path``'s sphere changed by nothing real, beside it: ``bit`` moves about half of the
    coordinates by one unit in the last place of single precision, up or down at random (a fixed
    seed); ``turn`` turns the sphere by one degree about an axis."""
    xyz, faces = read_surface(path)
    if kind == "bit":
        rng = np.random.default_rng(20261223)
        x = xyz.astype(np.float32)
        x = np.where(rng.random(x.shape) < 0.5, np.nextafter(x, np.float32(-1e9)), x)
        xyz = np.where(rng.random(x.shape) < 0.5, np.nextafter(x, np.float32(1e9)), x)
    elif kind == "turn":
        a = np.array([1.0, 2.0, 2.0]) / 3.0
        k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
        angle = np.deg2rad(1.0)
        xyz = xyz @ (np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k).T
    else:
        raise ValueError(kind)
    out = path.with_name(path.name.replace(".surf.gii", f"-{kind}.surf.gii"))
    write_surface(out, xyz, faces, hemi, sphere=True)
    return out


# --------------------------------------------------------------------------- original programs


def in_image(program: str, args: list, cwd: Path, *, never: str = "", timeout: float = 14400):
    """``program`` of fMRIPrep 25.2.6's image as a black box, one thread, through the oracle
    cache (keyed by the image's SHA-256, the inputs' content and the arguments)."""
    from larmorx_validation import oracle_cache

    args = [str(a) for a in args]
    cwd.mkdir(parents=True, exist_ok=True)
    inner = {"OMP_NUM_THREADS": "1"}
    cmd = ["apptainer", "exec", "--cleanenv", "--no-home", "--pwd", str(cwd)]
    cmd += ["--bind", f"{WORK}:{WORK}", "--env", "OMP_NUM_THREADS=1", str(IMAGE), program, *args]
    done = oracle_cache.run_apptainer(
        IMAGE,
        program,
        args,
        inner,
        cmd,
        cwd=cwd,
        outputs=[cwd],
        policy=oracle_cache.Policy(threads=1, never=never),
        runner="surface-registration",
        timeout=timeout,
    )
    if done.returncode != 0:
        raise RuntimeError(f"{program} {args} -> {done.returncode}\n{done.stdout}\n{done.stderr}")
    return done


# ------------------------------------------------------------------------------------ geometry


def on_sphere(xyz: np.ndarray, radius: float = RADIUS) -> np.ndarray:
    return xyz * (radius / np.linalg.norm(xyz, axis=1, keepdims=True))


def face_volumes(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    """Six times the signed volume of (centre, triangle): below 0 the triangle is turned over."""
    a, b, c = (xyz[faces[:, k]] for k in range(3))
    return np.einsum("ij,ij->i", a, np.cross(b, c))


def face_areas(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    a, b, c = (xyz[faces[:, k]] for k in range(3))
    return 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)


def vertex_areas(xyz: np.ndarray, faces: np.ndarray) -> np.ndarray:
    third = np.repeat(face_areas(xyz, faces) / 3.0, 3)
    return np.bincount(faces.ravel(), weights=third, minlength=len(xyz))


def distortion(rest: np.ndarray, moved: np.ndarray, faces: np.ndarray):
    """Each triangle's area ratio J and shape ratio R (the larger over the smaller stretch) from
    ``rest`` to ``moved``, and the rest areas (the weights). A turned-over triangle has J below 0."""

    def frame(x):
        a, b, c = (x[faces[:, k]] for k in range(3))
        e1, e2 = b - a, c - a
        n = np.cross(e1, e2)
        # against the outward direction: a turned-over triangle gets a negative area
        sign = np.where(np.einsum("ij,ij->i", n, a + b + c) < 0, -1.0, 1.0)
        l1 = np.linalg.norm(e1, axis=1)
        u = e1 / np.maximum(l1, 1e-300)[:, None]
        x2 = np.einsum("ij,ij->i", e2, u)
        y2 = np.linalg.norm(e2 - x2[:, None] * u, axis=1) * sign
        return l1, x2, y2

    a1, b1, c1 = frame(rest)
    a2, b2, c2 = frame(moved)
    good = (a1 > 0) & (c1 > 0)
    a1, c1 = np.where(good, a1, 1), np.where(good, c1, 1)
    # F = moved . rest^-1, both upper triangular
    f00 = a2 / a1
    f01 = (b2 - f00 * b1) / c1
    f11 = c2 / c1
    j = f00 * f11
    q = f00**2 + f01**2 + f11**2
    s = np.sqrt(np.maximum(q * q - 4 * j * j, 0))
    r = np.sqrt((q + s) / np.maximum(q - s, 1e-300))
    weight = np.where(good, 0.5 * a1 * c1, 0)
    return j, r, np.abs(weight)


class Locator:
    """The triangle of a sphere's mesh that each query direction falls in, with its weights."""

    def __init__(self, xyz: np.ndarray, faces: np.ndarray):
        from scipy.spatial import cKDTree

        self.xyz, self.faces = on_sphere(xyz, 1.0), faces
        centres = self.xyz[faces].mean(axis=1)
        self.tree = cKDTree(on_sphere(centres, 1.0))

    def find(self, query: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        q = on_sphere(query, 1.0)
        n = len(q)
        face, weight = np.full(n, -1), np.zeros((n, 3))
        best = np.full(n, -np.inf)
        todo = np.arange(n)
        for k in (8, 32, 128, 512):
            _, near = self.tree.query(q[todo], k=min(k, len(self.faces)))
            for i in range(near.shape[1]):
                f = near[:, i]
                a, b, c = (self.xyz[self.faces[f, m]] for m in range(3))
                p = q[todo]
                w = np.stack(
                    [
                        np.einsum("ij,ij->i", p, np.cross(b, c)),
                        np.einsum("ij,ij->i", p, np.cross(c, a)),
                        np.einsum("ij,ij->i", p, np.cross(a, b)),
                    ],
                    axis=1,
                )
                total = w.sum(axis=1)
                w = w / np.where(np.abs(total) > 1e-300, total, 1)[:, None]
                low = np.where(total > 0, w.min(axis=1), -np.inf)
                better = low > best[todo]
                t = todo[better]
                best[t], face[t], weight[t] = low[better], f[better], w[better]
            todo = np.flatnonzero(best < -1e-9)
            if not len(todo):
                break
        weight = np.maximum(weight, 0)
        return face, weight / weight.sum(axis=1, keepdims=True)


def sample(values: np.ndarray, faces: np.ndarray, face: np.ndarray, weight: np.ndarray):
    """``values`` (one number a vertex, or several) between the corners of the triangles found."""
    return np.einsum("ij...,ij->i...", values[faces[face]], weight)


def sample_label(labels: np.ndarray, faces: np.ndarray, face: np.ndarray, weight: np.ndarray):
    """The label with the largest summed weight of the triangle's three corners."""
    corner = labels[faces[face]]
    score = np.stack([((corner == corner[:, [k]]) * weight).sum(axis=1) for k in range(3)], axis=1)
    return corner[np.arange(len(corner)), score.argmax(axis=1)]


def save_json(path: Path, value) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(f".tmp{os.getpid()}")
    tmp.write_text(json.dumps(value, indent=1, sort_keys=True) + "\n", encoding="utf-8")
    tmp.replace(path)
