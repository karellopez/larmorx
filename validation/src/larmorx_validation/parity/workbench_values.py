# SPDX-License-Identifier: Apache-2.0
"""Judging ``wb_command``'s answers by value: what a clean room of its commands is held to (``specs/wb-command.md``
§10 and each command's "Judging a clean room"; decided 2026-12-24). The second mode of the suites
(``workbench.compare(..., by_value=True)``). Open to clean-room implementers: it is written from the specifications.

An answer agrees when it has Workbench's exit status, messages (``workbench_content.messages``: the words of the XML
parser's own errors and of the help are not compared) and files, and in each file:

- the same content but for the numbers of its arrays: metadata, label table, palettes, matrices, attributes and
  triangles of a GIFTI file, every field of a volume's header, Caret's extension;
- the same numbers where nothing is computed or a list is made: regions, masks, vertices or voxels without data,
  ``-enclosing``;
- else numbers within the command's threshold (:data:`SHARE` of the column's range, :data:`MILLIMETRES`). A vertex
  farther away counts as a **tie** only when ``workbench_ties.py`` proves it, and on a real surface (more than
  :data:`REAL` vertices) at most one in a thousand may be one.
"""

from __future__ import annotations

import posixpath
import re
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity import workbench_ties
from larmorx_validation.parity.workbench_content import (
    Gifti,
    Volume,
    messages,
    numbers,
    unlike,
    unlike_volumes,
)
from larmorx_validation.parity.workbench_ties import Choice, Line, is_tie

#: A value's distance from Workbench's, as a share of the range of the column's finite values (at least a millionth
#: of the largest one: single precision's own steps).
SHARE = {
    "metric-resample": 1e-5,
    "-trilinear": 1e-5,
    "-cubic": 1e-5,
    "-myelin-style": 1e-5,
    "metric-dilate": 1e-4,
    "-ribbon-constrained": 1e-4,
}
#: A coordinate's distance from Workbench's, for a surface of a head's size (:func:`size`), and a voxel's.
MILLIMETRES = {
    "surface-apply-affine": 1e-4,
    "surface-apply-warpfield": 1e-4,
    "surface-modify-sphere": 1e-4,
    "surface-resample": 1e-3,
    "surface-sphere-project-unproject": 1e-3,
    "create-signed-distance-volume": 1e-3,
}
#: An affine's number, as a share of its row's largest one.
AFFINE = 1e-5
#: From this number of vertices on a surface is a real one, and at most this share of them may be ties.
REAL, TIES = 10_000, 1e-3
#: What is said in the parsers' own words: only that the file is refused is compared.
_PARSERS = re.compile(
    r"(File is not a valid GIFTI file: |Failed to parse Palette XML|std::bad_alloc|(?<=Failed to parse caret volume extension: )).*"
)


def judge(words: list[str], at: Path, mine: tuple, theirs: tuple) -> tuple[str, int]:
    """What is wrong with an answer to the line ``words`` in the folder ``at`` of its inputs (empty: nothing), and how
    many vertices are ties. The answers: :data:`larmorx_validation.parity.workbench.Answer`, Workbench's second."""
    if mine[0] != theirs[0]:
        return f"status {mine[0]} / {theirs[0]}; {mine[2][-200:]!r} / {theirs[2][-200:]!r}", 0
    asks = "-completion" in words
    if mine[1] != theirs[1] if asks else bool(mine[1]) != bool(theirs[1]):
        return f"out: {mine[1][:200]!r} / {theirs[1][:200]!r}", 0
    said = [[(lv, _PARSERS.sub(r"\1", t)) for lv, t in messages(a[2])] for a in (mine, theirs)]
    if said[0] != said[1]:
        return f"err: {said[0]} / {said[1]}"[:600], 0
    if sorted(mine[3]) != sorted(theirs[3]):
        return f"files {sorted(mine[3])} / {sorted(theirs[3])}", 0
    line, ties = Line.of(words, at), 0
    for name, b in theirs[3].items():
        problem, proven = _file(line, name, _raw(mine[3][name]), _raw(b))
        ties += proven
        if problem:
            return f"file {name}: {problem}"[:600], ties
    return "", ties


def _raw(content: bytes) -> bytes:
    return getattr(content, "raw", content)


def _programs() -> tuple[str, str]:
    from larmorx_validation.parity import workbench

    found = workbench.official()
    return "wb_command", str(found[0]) if found else "wb_command"


def _file(line: Line, name: str, a: bytes, b: bytes) -> tuple[str, int]:
    """One file."""
    try:
        roles = {posixpath.normpath(k): v for k, v in _roles(line).items()}
        role = roles.get(name, "same")
    except (IndexError, KeyError):
        role = "same"
    if (q := Gifti.of(b)) is not None:
        p = Gifti.of(a)
        if p is None:
            return "no GIFTI file", 0
        if why := unlike(p.root, q.root, _programs()):
            return why, 0
        if any(x.shape != y.shape for x, y in zip(p.arrays, q.arrays, strict=True)):
            return "arrays of other sizes", 0
        if role == "surface":
            return _surface(line, p, q)
        if role == "metric":
            return _metric(line, p, q)
        return ("" if all(_same(x, y).all() for x, y in zip(p.arrays, q.arrays, strict=True)) else "values", 0)  # fmt: skip
    if (v := Volume.of(b)) is not None:
        u = Volume.of(a)
        if u is None:
            return "no volume", 0
        if why := unlike_volumes(u, v, _programs()):
            return why, 0
        return _volume(line, role, u, v)
    if b"<GIFTI" in b:
        # (no XML, by a defect of the original's: the same text around the same values)
        from larmorx_validation.parity.workbench import masked

        a, b = (masked(x, p, True) for x, p in zip((a, b), _programs(), strict=True))
        return ("" if a == b else "another text"), 0
    texts = [x.decode("utf-8", "replace") for x in (a, b)]
    if role == "affine":
        return _affine(line, *texts), 0
    if role == "weights":
        return _weights(line, *texts)
    return ("another text" if a != b else ""), 0


def _roles(line: Line) -> dict[str, str]:
    """What each output is to be judged as (not here: the same numbers)."""
    p, o = line.params, line.options
    if line.command in ("surface-apply-affine", "surface-apply-warpfield", "surface-modify-sphere"):
        return {p[2]: "surface"}
    if line.command == "surface-sphere-project-unproject":
        return {p[3]: "surface"}
    if line.command == "surface-resample":
        return {p[4]: "surface"}
    if line.command == "metric-resample":
        return {p[4]: "metric"}
    if line.command == "metric-dilate":
        return {p[3]: "metric"}
    if line.command == "surface-affine-regression":
        return {p[2]: "affine"}
    if line.command == "create-signed-distance-volume":
        return {p[2]: "distance"}
    if line.command == "volume-to-surface-mapping" and "-enclosing" not in o:
        return {
            p[2]: "metric",
            o.get("-output-weights", ["", ""])[1]: "shares",
            o.get("-output-weights-text", [""])[0]: "weights",
        }
    return {}


def _same(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return (a == b) | ((a != a) & (b != b))


def beyond(a: np.ndarray, b: np.ndarray, limit: np.ndarray | float) -> np.ndarray:
    """Where two arrays are farther apart than ``limit`` (what is no number, or infinite, must be the same)."""
    with np.errstate(all="ignore"):
        return ~(_same(a, b) | (np.abs(a.astype(float) - b.astype(float)) <= limit))


def size(points: np.ndarray) -> float:
    """What a surface's thresholds in millimetres are multiplied by: 1 when its largest coordinate is between 10 and
    100 mm, as a head's; else in proportion."""
    largest = float(np.abs(points[np.isfinite(points)]).max(initial=0))
    return max(largest / 100, min(largest / 10, 1.0))


def _provers() -> dict[str, Callable[[Line], workbench_ties.Choices]]:
    return {
        "surface-sphere-project-unproject": workbench_ties.projected,
        "surface-resample": workbench_ties.resampled,
        "metric-resample": workbench_ties.resampled,
        "metric-dilate": workbench_ties.dilated,
        "volume-to-surface-mapping": workbench_ties.mapped,
    }


def _judged(line: Line, far: np.ndarray, a: np.ndarray, b: np.ndarray, limits: np.ndarray, whole: bool) -> tuple[str, int]:  # fmt: skip
    """The vertices farther away than their limits, each a tie or a mistake; ``whole``: a vertex's numbers are one
    place."""
    vertices = np.flatnonzero(far.any(1))
    if not len(vertices):
        return "", 0
    n = len(b)
    k = int(vertices[0])
    c = int(np.flatnonzero(far[k])[0])
    text = f"{len(vertices)} of {n} vertices beyond the threshold; vertex {k}, column {c}: {a[k, c]!r} / {b[k, c]!r}, limit {limits[c]:.3g}"  # fmt: skip
    if n >= REAL and len(vertices) > TIES * n:
        return text, 0
    prover = _provers().get(line.command)
    if prover is None or len(vertices) > 1000:
        return text, 0
    try:
        with np.errstate(all="ignore"):
            choices = prover(line)
            for v in vertices:
                for c in [-1] if whole else np.flatnonzero(far[v]):
                    at = slice(None) if whole else slice(c, c + 1)
                    x, y = a[v, at].astype(float), b[v, at].astype(float)
                    if not is_tie(choices(int(v), int(c), y), x, y, float(np.max(limits[at]))):
                        return f"{text}; no tie at vertex {v}, column {c}: {x} / {y}", 0
    except (OSError, ValueError, KeyError, IndexError, np.linalg.LinAlgError) as e:
        return f"{text}; no proof: {type(e).__name__}: {e}", 0
    return "", len(vertices)


def _surface(line: Line, p: Gifti, q: Gifti) -> tuple[str, int]:
    (a, s), (b, t) = p.surface(), q.surface()
    if (s != t).any():
        return "triangles", 0
    limit = MILLIMETRES[line.command] * size(b)
    return _judged(line, beyond(a, b, limit), a, b, np.full(3, limit), True)


def _metric(line: Line, p: Gifti, q: Gifti) -> tuple[str, int]:
    a, b = p.columns(), q.columns()
    share = SHARE.get(line.command) or next(SHARE[m] for m in SHARE if m in line.options)
    limits = within(b, share)
    return _judged(line, beyond(a, b, limits), a, b, limits, False)


def within(columns: np.ndarray, share: float) -> np.ndarray:
    """Each column's limit: ``share`` of the range of its finite values, or a millionth of the largest one."""
    found = []
    for c in columns.T:
        c = c[np.isfinite(c)].astype(float)
        found.append(max(share * np.ptp(c), 1e-6 * np.abs(c).max()) if len(c) else 0.0)
    return np.array(found)


def _volume(line: Line, role: str, u: Volume, v: Volume) -> tuple[str, int]:
    a, b = u.values(), v.values()
    if role == "shares":
        return _shares(line, a[..., 0, 0], b[..., 0, 0])
    if role != "distance":
        return "" if _same(a, b).all() else "values", 0
    # (a number stored as a whole one may fall on the next)
    limit = MILLIMETRES[line.command] + v.step * (1 + 1e-6)
    far = np.argwhere(beyond(a, b, limit))[:, :3]
    if not len(far):
        return "", 0
    i, j, k = far[0]
    text = f"{len(far)} voxels beyond the threshold; voxel {i}, {j}, {k}: {a[i, j, k, 0, 0]!r} / {b[i, j, k, 0, 0]!r}"  # fmt: skip
    turned = np.abs(np.abs(a) - np.abs(b)) <= limit
    if line.options.get("-winding") != ["NORMALS"] or not turned.all() or len(far) > 1000:
        return text, 0
    either = workbench_ties.signed(line)
    wrong = next((x for x in far if not either(x)), None)
    return (f"{text}; no choice of a sign at voxel {wrong}", 0) if wrong is not None else ("", len(far))  # fmt: skip


def _affine(line: Line, a: str, b: str) -> str:
    x, y = (np.array(numbers(t) or []) for t in (a, b))
    if x.shape != (16,) or y.shape != (16,):
        return f"no affine: {a[:200]!r} / {b[:200]!r}"
    x, y = x.reshape(4, 4), y.reshape(4, 4)
    p = line.gifti(line.params[0]).surface()[0].astype(float)
    if not np.isfinite(p).all():
        return ""
    wide = np.linalg.svd(p - p.mean(0), compute_uv=False)
    if wide[2] < 0.01 * wide[0]:
        # (so thin a surface leaves an axis open)
        return ""
    if (beyond(x, y, AFFINE * np.abs(y).max(1, keepdims=True))).any():
        return f"numbers {x.tolist()} / {y.tolist()}"
    moved = [p @ m[:3, :3].T + m[:3, 3] for m in (x, y)]
    far = float(np.abs(moved[0] - moved[1]).max())
    return f"moves a vertex {far:.3g} mm elsewhere" if far > 1e-3 * size(moved[1]) else ""


def _table(text: str) -> list[dict[tuple[int, ...], float]]:
    """The weights as a text: for each vertex its voxels."""
    found = []
    for i, row in enumerate(text.splitlines()):
        words = row.replace(",", " ").split()
        if int(words[0]) != i or len(words) != 2 + 4 * int(words[1]):
            raise ValueError(row[:100])
        four = [words[k : k + 4] for k in range(2, len(words), 4)]
        found.append({tuple(map(int, w[:3])): float(w[3]) for w in four})
    return found


def _weights(line: Line, a: str, b: str) -> tuple[str, int]:
    """The weights of every vertex: the same voxels and weights but for points on a face."""
    try:
        x, y = _table(a), _table(b)
    except ValueError as e:
        return f"no table of weights: {e}", 0
    if len(x) != len(y):
        return f"{len(x)} / {len(y)} vertices", 0
    ribbon, count, voxels = workbench_ties.Ribbon(line), 0, 0
    for v, (p, q) in enumerate(zip(x, y, strict=True)):
        voxels += len(q)
        far = [k for k in {*p, *q} if not _near_weight(p.get(k, 0.0), q.get(k, 0.0))]
        if not far:
            continue
        for k in far:
            if why := _not_reached(ribbon, v, k, p.get(k, 0.0), q.get(k, 0.0)):
                return why, count
            count += 1
    if len(y) >= REAL and count > TIES * voxels:
        return f"{count} of {voxels} voxels are ties", count
    return "", count


def _not_reached(ribbon: workbench_ties.Ribbon, v: int, voxel: tuple[int, ...], mine: float, theirs: float) -> str:  # fmt: skip
    """Why two weights of a voxel are not both such as its points on faces allow: from none to all of them more than those
    inside for certain (empty: they are)."""
    found = ribbon.column(v)
    at = np.flatnonzero((found.voxels == voxel).all(1))
    sure, on = (float(x[at].sum()) for x in (found.inside, found.on_face))
    one = float(ribbon.share(v, np.array([voxel]))[0]) / ribbon.n**3
    low, high = sorted((sure * one, (sure + on) * one))
    more = 2e-6 + 1e-5 * max(abs(low), abs(high))
    if on and all(low - more <= w <= high + more for w in (mine, theirs)):
        return ""
    return f"the weight of vertex {v} in voxel {tuple(map(int, voxel))}: {mine:g} / {theirs:g}, {sure:g} points inside and {on:.0f} on a face"  # fmt: skip


def _near_weight(a: float, b: float) -> bool:
    # (six digits; a bell's last bits)
    return a == b or (a != a and b != b) or abs(a - b) <= 2e-6 + 1e-5 * abs(b)


def _shares(line: Line, a: np.ndarray, b: np.ndarray) -> tuple[str, int]:
    """One vertex's weights as a volume."""
    far = np.argwhere(beyond(a, b, 2e-6 + 1e-5 * np.abs(b)))
    if not len(far):
        return "", 0
    ribbon, v = workbench_ties.Ribbon(line), int(line.options["-output-weights"][0])
    for k in map(tuple, far.tolist()):
        if why := _not_reached(ribbon, v, k, float(a[k]), float(b[k])):
            return why, 0
    return "", len(far)


__all__ = [
    "AFFINE",
    "MILLIMETRES",
    "REAL",
    "SHARE",
    "TIES",
    "Choice",
    "beyond",
    "judge",
    "size",
    "within",
]
