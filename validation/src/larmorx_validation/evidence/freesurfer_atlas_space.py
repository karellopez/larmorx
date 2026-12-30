# SPDX-License-Identifier: Apache-2.0
"""A head carried onto FreeSurfer's labelled atlas, for the pages of the two programs that find the way: ``mri_em_register`` (a linear
transform) and ``mri_ca_register`` (a morph, a place in the head for each of the atlas's 128³ nodes, 2 mm apart). What a page shows is
the head as each program's answer carries it there: at every node the brightness of the head where the answer puts the node."""

from __future__ import annotations

import gzip
from pathlib import Path

import numpy as np

#: Nodes along each side of the atlas, and the millimetres between them.
NODES, SPACING = 128, 2.0
#: The atlas's nodes in millimetres: right to left, top to bottom, back to front, as every conformed head of FreeSurfer's lies.
AFFINE = np.array([[-SPACING, 0, 0, 128.0], [0, 0, SPACING, -128.0], [0, -SPACING, 0, 128.0], [0, 0, 0, 1.0]])  # fmt: skip


def matrix(lta: Path) -> np.ndarray:
    """The 4 x 4 matrix of a linear transform file, from the head's voxels to the atlas's."""
    after = lta.read_text(encoding="utf-8", errors="replace").split("1 4 4\n", 1)[1]
    return np.array([[float(v) for v in line.split()] for line in after.splitlines()[:4]])


def linear(m: np.ndarray) -> np.ndarray:
    """Where the transform puts every node: its place in the head's voxels."""
    n = np.stack(np.meshgrid(*[np.arange(NODES)] * 3, indexing="ij"), -1).astype(np.float64)
    back = np.linalg.inv(m)
    return SPACING * n @ back[:3, :3].T + back[:3, 3]


def morph(path: Path) -> tuple[np.ndarray, np.ndarray]:
    """A morph file's places in the head's voxels, and its nodes' labels."""
    raw = gzip.decompress(path.read_bytes())
    dims = tuple(int(v) for v in np.frombuffer(raw, ">i4", 3, 4))
    node = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("n", ">i4", 3)])
    count = int(np.prod(dims))
    at = 24
    pos = np.frombuffer(raw, node, count, at)["pos"].astype("<f4").reshape(*dims, 3)
    at += count * node.itemsize
    # (the tagged parts after the nodes, §3.4 of the specification: two volumes' geometries, a kind, the nodes' labels)
    for tag, size in ((GEOMETRIES, 2 * 588), (KIND, 4)):
        if int(np.frombuffer(raw, ">i4", 1, at)[0]) != tag:
            raise ValueError(f"{path}: another layout")
        at += 4 + size
    if int(np.frombuffer(raw, ">i4", 1, at)[0]) != LABELS:
        raise ValueError(f"{path}: no labels")
    labels = np.frombuffer(raw, ">i4", count, at + 4).astype("<i4").reshape(dims)
    return pos, labels


#: The tags of a morph file's parts.
GEOMETRIES, KIND, LABELS = 10, 11, 12


def carried(image: np.ndarray, places: np.ndarray) -> np.ndarray:
    """The head's brightness at the places, to a whole number."""
    from scipy import ndimage

    v = ndimage.map_coordinates(image.astype(np.float32), np.moveaxis(places, -1, 0), order=1)
    return np.clip(np.rint(v), 0, 255).astype(np.uint8)


def as_image(values: np.ndarray):
    import nibabel as nib

    return nib.Nifti1Image(values, AFFINE)


def apart(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    """How far apart two answers put each node (mm: the heads' voxels are 1 mm)."""
    return np.linalg.norm(a.astype(np.float64) - b, axis=-1)


# ------------------------------------------------------------------------- the replicas' records


def replica_cases(rep: dict, description: dict[str, str], reason: str) -> list[dict]:
    """The recorded calls of a replica's record as the case explorer lists them. ``description``: a call, by its step's number."""
    calls: dict[str, list[dict]] = {}
    for s in rep["recorded_steps"]:
        calls.setdefault(f"{s['run']}/{s['step']}", []).append(s)
    out = []
    for name, runs in sorted(calls.items()):
        run, step = name.split("/")
        good = [r for r in runs if r["verdict"] == "reproduced"]
        modes = " and ".join(f"`{r['mode']}`" for r in runs)
        out.append({
            "id": name, "category": "recon-all", "description": f"{description.get(step.split('-')[0], 'recon-all' + chr(39) + 's call')}: {run}", "command": "",
            "results": {"replica": {
                "outcome": "reproduced" if len(good) == len(runs) else "differs", "verdict": "bit-identical" if len(good) == len(runs) else "open",
                "checks": f"{len(good)}/{len(runs)}", "reason": reason.format(modes=modes),
            }},
        })  # fmt: skip
    return out


def with_speed(rep: dict, labels: list[str]) -> dict:
    """A replica's record whose speed is told as the chart reads it (``labels``: its rows' names)."""
    rows = []
    for r, label in zip(rep["speed"], labels, strict=True):
        threads = {n: {"official_s": t["official_median_s"], "port_s": t["port_median_s"]} for n, t in r["threads"].items() if n.isdigit()}  # fmt: skip
        rows.append({"label": label, "threads": threads})
    note = "The original and the replica in turns, on a machine busy with other work: first estimates. The clean room's times are in the table below."  # fmt: skip
    return {**rep, "speed": rows, "speed_note": note}


def document(ctx, rep: dict, tool: str, program: str, **parts) -> dict:
    """:func:`freesurfer_page.document` with the replica's record as given."""
    from larmorx_validation.evidence import freesurfer_page as page

    doc = page.document(ctx, tool, program, **parts)
    return {**doc, "speed": page.speed_chart(rep["speed"], program, rep["speed_note"])}
