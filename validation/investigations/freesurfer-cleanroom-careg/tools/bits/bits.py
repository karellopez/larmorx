# SPDX-License-Identifier: Apache-2.0
"""How FreeSurfer's ``mri_ca_register`` computes, to the last bit, seen from outside.

A constant image of 10,000 against a small atlas makes every step of the program stay, however large: once the nodes have
left the image its likelihood is far lower. With ``-NONEG -1 -MAX_GRAD 1e9 -A 0 -DT 1000`` and nodes moved at random
(``-X``) the file then holds the program's direction with all its bits, term by term, and a model of a term in numpy
either gives every number of it or not.

    python -P bits.py barrier | smoothness | limit | likelihood | area | mixture --candidate <binary>
    python -P bits.py call --candidate <binary> '<options>' ...   # any small call: how many numbers of the morph differ

FreeSurfer runs through the oracle-output cache. Each model prints how many of the numbers it does not give (0: found).
"""

from __future__ import annotations

import argparse
import gzip
import importlib.util
import itertools
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location("careg_small", HERE.parents[1] / "small.py")
small = importlib.util.module_from_spec(_spec)
sys.modules["careg_small"] = small
_spec.loader.exec_module(small)

F = np.float32
N = 32  # the small atlas's nodes along each axis
NODE = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])
#: A cell's volume at the start of the small earlier morph ``h.m3z``: its spacing cubed over its affine's determinant.
CELL = F(7.818881511688232)
np.seterr(all="ignore")


def moved(seed: int, size: float) -> bytes:
    """The small earlier morph with every node moved at random by up to ``size`` voxels an axis."""
    raw = bytearray(gzip.decompress(small.data_of("h.m3z")))
    nodes = np.frombuffer(raw, NODE, N**3, 24).copy()
    nodes["pos"] += np.random.default_rng(seed).uniform(-size, size, nodes["pos"].shape)
    raw[24 : 24 + nodes.nbytes] = nodes.tobytes()
    return gzip.compress(bytes(raw), mtime=0)


def image(of) -> bytes:
    """The small floating-point head with its voxels made by ``of(values)``."""
    raw = bytearray(small.data_of("f.mgh"))
    n = int(np.prod(np.frombuffer(raw[4:16], ">i4")))
    values = np.asarray(of(np.frombuffer(raw, ">f4", n, 284)), ">f4")
    raw[284 : 284 + 4 * n] = values.tobytes()
    return bytes(raw)


def _rough(values: np.ndarray) -> np.ndarray:
    return np.random.default_rng(6).uniform(200, 900, values.size)


small.OWN |= {
    "moved1.m3z": lambda: moved(1, 0.4),
    "moved2.m3z": lambda: moved(2, 0.8),
    "constant.mgh": lambda: image(lambda v: np.full(v.size, 1e4)),
    "bright.mgh": lambda: image(lambda v: np.full(v.size, 1e7)),
    "rough.mgh": lambda: image(_rough),
    "head20.mgh": lambda: image(lambda v: 20 * v),
}


# --------------------------------------------------------------------------------------------- the runs


def _run(argv: list[str], binary: str | None = None) -> dict:
    """The files of a call: FreeSurfer's (through the cache), or a candidate's with FreeSurfer's behaviour asked for."""
    with tempfile.TemporaryDirectory(prefix="bits-", dir=small.root()) as folder:
        d = Path(folder) if binary else small.root() / "bits"
        if binary is None:
            small.clean(d)
            small.inputs(d, argv)
            env = small.compare.official_env(1, d)
            small.freesurfer_words.refuse(argv, env)
            p = small.oracle_cache.run(
                ["mri_ca_register", *argv], env=env, cwd=d, outputs=[d], policy=small.policy(), timeout=7200,
                runner="fs-ca-register-small", inputs=[d / n for n in small.names(argv)],
            )  # fmt: skip
        else:
            small.inputs(d, argv)
            env = small.compare.official_env(1, d) | {"PATH": "/usr/bin:/bin"}
            env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CAREG_")}
            words = [*shlex.split(binary), "--upstream-defects", "reproduce", *argv]
            p = subprocess.run(words, cwd=d, env=env, capture_output=True, text=True)
        return small.read(d, argv, p)


def places(argv: str | list[str], binary: str | None = None) -> np.ndarray:
    """Where a call leaves the nodes, as its file has them."""
    argv = argv.split() if isinstance(argv, str) else argv
    files = _run(argv, binary)
    found = (small.morph(v) for v in files.values() if isinstance(v, bytes))
    return next(m for m in found if m)["pos"].reshape(N, N, N, 3).astype(float)


def start(seed: int) -> np.ndarray:
    m = small.morph(gzip.decompress(small.data_of(f"moved{seed}.m3z")))
    return m["pos"].reshape(N, N, N, 3).astype(float)


ALONE = "-levels 1 -FIXED -NONEG -1 -A 0 -LABEL 0"
INNER = np.zeros((N, N, N, 3), bool)
INNER[4:-4, 4:-4, 4:-4] = True


def seen(p: np.ndarray, q: np.ndarray) -> np.ndarray:
    """The numbers whose moves are far larger than the places they started from: every bit of a move shows."""
    return INNER & (np.abs(q) > 8 * np.abs(p))


def told(what: str, tries: dict[str, np.ndarray], q: np.ndarray, where: np.ndarray) -> None:
    print(f"{what}: {where.sum()} numbers")
    for name, y in sorted(tries.items(), key=lambda t: int((t[1] != q)[where].sum())):
        print(f"  {int((y != q)[where].sum()):7d} others  {name}")


# ---------------------------------------------------------------------------------- the arithmetic found


def cross(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    (x, y, z), (u, v, w) = np.moveaxis(a, -1, 0), np.moveaxis(b, -1, 0)
    return np.stack([y * w - z * v, z * u - x * w, x * v - y * u], -1)


def dot(a: np.ndarray, b: np.ndarray) -> np.ndarray:
    return (a[..., 0] * b[..., 0] + a[..., 1] * b[..., 1]) + a[..., 2] * b[..., 2]


def shift(v: np.ndarray, axis: int, by: int) -> np.ndarray:
    """``v`` as the next (``by`` 1: from the node before) or the previous node along ``axis`` has it."""
    out = np.zeros_like(v)
    a, b = [slice(None)] * 3, [slice(None)] * 3
    a[axis], b[axis] = (
        (slice(1, None), slice(None, -1)) if by > 0 else (slice(None, -1), slice(1, None))
    )
    out[tuple(a)] = v[tuple(b)]
    return out


def cells(p: np.ndarray):
    """The areas across the edges of each node's two cells, and the cells' volumes (NaN: none), all in single."""
    zero = np.zeros(p.shape, "f4")
    x, y, z = zero.copy(), zero.copy(), zero.copy()
    x[:-1] = (p[1:] - p[:-1]).astype("f4")
    y[:, :-1] = (p[:, 1:] - p[:, :-1]).astype("f4")
    z[:, :, :-1] = (p[:, :, 1:] - p[:, :, :-1]).astype("f4")
    u, v, w = shift(x, 0, 1), -shift(y, 1, 1), -shift(z, 2, 1)
    first, second = [cross(y, z), cross(z, x), cross(x, y)], [cross(v, w), cross(w, u), cross(u, v)]
    a, b = dot(x, first[0]), dot(u, second[0])
    a[-1] = a[:, -1] = a[:, :, -1] = np.nan
    b[0] = b[:, 0] = b[:, :, 0] = np.nan
    return first, second, a, b


def faces(g: np.ndarray) -> np.ndarray:
    """A direction with the grid's faces taking their inner neighbours'."""
    g = g.copy()
    for axis in (2, 1, 0):
        for to, of in ((0, 1), (-1, -2)):
            a, b = [slice(None)] * 3, [slice(None)] * 3
            a[axis], b[axis] = to, of
            g[tuple(a)] = g[tuple(b)]
    return g


def barrier(p: np.ndarray, own=(0, 2, 1), k: float = 20.0) -> np.ndarray:
    """The barrier's direction; ``own``: the order in which a node's three areas are added."""
    first, second, a, b = cells(p)

    def weight(volume: np.ndarray) -> np.ndarray:
        share = (volume / CELL).astype(float)
        w = (k / float(CELL)) / (1 + np.exp(np.minimum(k * share, 200)))
        return np.where(np.isnan(w), 0, w).astype("f4")[..., None]

    w, v = weight(a), weight(b)
    i, j, m = own
    signed = [second[0], -second[1], -second[2]]
    parts = [w * -((first[i] + first[j]) + first[m]), *(shift(w * first[a], a, 1) for a in range(3)),
             v * ((signed[i] + signed[j]) + signed[m]), shift(-v * second[0], 0, -1),
             shift(v * second[1], 1, -1), shift(v * second[2], 2, -1)]  # fmt: skip
    total = np.zeros(p.shape, "f4")
    for part in parts:
        total = total + part
    return total


def step(p: np.ndarray, g: np.ndarray, dt: float) -> np.ndarray:
    return (p + (F(dt) * faces(g.astype("f4"))).astype(float)).astype("f4")


# ------------------------------------------------------------------------------------------- the terms


def do_barrier() -> None:
    for seed in (1, 2):
        p = start(seed)
        q = places(f"{ALONE} -N 1 -MAX_GRAD 1e9 -DT 1000 -LL 1 -SMOOTH 0 -J 1 -X moved{seed}.m3z constant.mgh a.gca o.m3z")  # fmt: skip
        tries = {f"a node's own areas added as {o}": step(p, barrier(p, o), 1000) for o in ((0, 1, 2), (0, 2, 1), (1, 2, 0))}  # fmt: skip
        told(f"barrier, start {seed}", tries, q, seen(p, q))


def do_smoothness() -> None:
    # (the original places are the start's, so the term shows from the second step on)
    p, dt = start(2), 5.0
    words = f"{ALONE} -MAX_GRAD 1e9 -DT {dt} -LL 1 -SMOOTH 1.7 -J 1 -X moved2.m3z bright.mgh a.gca o.m3z"
    q = places(f"-N 2 {words}")
    first = F(dt) * faces(barrier(p))
    p1 = p + first.astype(float)
    pull = barrier(p1).astype(float)
    d = p1 - p
    tries = {}
    for name, of, kind in (("double", d, float), ("single differences", d.astype("f4"), "f4")):
        total = np.zeros(p.shape)
        for by in itertools.product((-1, 0, 1), repeat=3):
            total += (np.roll(of, tuple(-v for v in by), (0, 1, 2)) - of).astype(kind)
        for how, g in (("w t / n", 1.7 * total / 26), ("w float(t / n)", 1.7 * (total / 26).astype("f4").astype(float))):  # fmt: skip
            g = (g.astype("f4").astype(float) + pull).astype("f4")
            move = F(dt) * faces(g) + F(0.9) * first
            tries[f"{name}, {how}"] = (p1 + move.astype(float)).astype("f4")
    told(
        "smoothness (nodes near the image's faces feel its edge: some 90 numbers)", tries, q, INNER
    )


def do_limit() -> None:
    p = start(2)
    q = places(
        f"{ALONE} -N 1 -MAX_GRAD 0.3 -DT 10000 -LL 1 -SMOOTH 0 -J 1 -X moved2.m3z bright.mgh a.gca o.m3z"
    )
    g, most = barrier(p), float(F(0.3))
    wide = g.astype(float)
    tries = {}
    for name, length in (("a double length", np.sqrt((wide**2).sum(-1))), ("a single length", np.sqrt(dot(g, g)).astype(float))):  # fmt: skip
        length = length[..., None]
        for how, v in (
            ("g M / L", wide * most / length),
            ("g float(M / L)", wide * (most / length).astype("f4")),
        ):
            tries[f"{name}, {how}"] = step(p, np.where(length > most, v, wide), 10000)
    told("the length limit", tries, q, seen(p, q))


def do_area() -> None:
    p, dt = start(2), 0.02
    q = places(f"{ALONE} -N 1 -MAX_GRAD 1e9 -DT {dt} -LL 0 -SMOOTH 0 -J 0 -area 1 -X moved2.m3z bright.mgh a.gca o.m3z")  # fmt: skip
    first, second, a, b = cells(p)
    both = np.where(np.isnan(b), a, np.where(np.isnan(a), b, (a + b) / F(2)))
    lacks = (CELL - np.where(np.isnan(both), 0, both).astype("f4"))[..., None]

    def unit(v: np.ndarray, single: bool) -> np.ndarray:
        length = np.sqrt(dot(v, v)) if single else np.sqrt((v.astype(float) ** 2).sum(-1))
        of = v / length[..., None]
        return np.where(np.isfinite(of), of, 0).astype("f4")

    has, had = ~np.isnan(a)[..., None], ~np.isnan(b)[..., None]
    tries = {}
    for single, (i, j, m) in itertools.product((True, False), ((0, 2, 1), (0, 1, 2))):
        s = [second[0], -second[1], -second[2]]
        push = lambda v, where: lacks * unit(v, single) * where  # noqa: B023, E731
        parts = [push(-((first[i] + first[j]) + first[m]), has), *(shift(push(first[a], has), a, 1) for a in range(3)),
                 push((s[i] + s[j]) + s[m], had), shift(push(-second[0], had), 0, -1),
                 shift(push(second[1], had), 1, -1), shift(push(second[2], had), 2, -1)]  # fmt: skip
        g = np.zeros(p.shape, "f4")
        for part in parts:
            g = g + part
        tries[f"{'single' if single else 'double'} lengths, own areas as {(i, j, m)}"] = step(
            p, g, dt
        )
    told("-area", tries, q, INNER)


def _head(name: str) -> tuple[np.ndarray, np.ndarray]:
    raw = small.data_of(name)
    w, h, d = np.frombuffer(raw[4:16], ">i4")
    of = np.frombuffer(raw, ">f4", w * h * d, 284).reshape(d, h, w).transpose(2, 1, 0).astype(float)
    return of, np.array(of.shape)


def sample(image: np.ndarray, p: np.ndarray) -> np.ndarray:
    """FreeSurfer's trilinear samples at the places ``p``: 0 outside, the corners' sum in its order."""
    n = np.array(image.shape)
    outside = ((np.rint(p) < 0) | (np.rint(p) >= n)).any(-1)
    p = np.clip(p, 0, None)
    low = np.minimum(p.astype(int), n - 1)
    high = np.minimum(low + 1, n - 1)
    far = p - low
    total = 0.0
    for corner in itertools.product((0, 1), repeat=3):
        at = [np.where(c, high[..., a], low[..., a]) for a, c in enumerate(corner)]
        w = [far[..., a] if c else 1 - far[..., a] for a, c in enumerate(corner)]
        total = total + ((w[0] * w[1]) * w[2]) * image[tuple(at)]
    return np.where(outside, 0, total)


def slope(image: np.ndarray, p: np.ndarray) -> np.ndarray:
    return np.stack([(sample(image, p + e) - sample(image, p - e)) / 2 for e in np.eye(3)], -1)


def do_likelihood() -> None:
    p, dt = start(1), 1e6
    q = places(f"{ALONE} -N 1 -S 0 -MAX_GRAD 1e9 -DT {dt:.0f} -LL 1 -SMOOTH 0 -J 0 -X moved1.m3z rough.mgh a.gca o.m3z")  # fmt: skip
    head, _ = _head("rough.mgh")
    g = slope(head, p)
    length = np.sqrt((g**2).sum(-1))[..., None]
    value = sample(head, p).astype("f4")
    # every class of the small atlas has a variance of 25: a node's mean from its own move, where it is a whole number
    pull = np.median((q - p) / dt / (g / length), -1)
    mean = np.rint(pull * 25 + value).astype("f4")
    good = INNER[..., 0] & (q != p).any(-1) & (np.abs(pull * 25 + value - mean) < 0.02)
    e = np.clip(mean - value, -1000, 1000).astype("f4") * F(1 / 25.0)
    tries = {
        "a unit slope in single": step(p, (g / length).astype("f4") * e[..., None], dt),
        "the length of the slope in single": step(
            p, (g.astype("f4") / length.astype("f4")) * e[..., None], dt
        ),
    }
    told("the likelihood", tries, q, seen(p, q) & good[..., None])


def do_calls(calls: list[str], binary: str) -> None:
    for call in calls:
        a, b = places(call), places(call, binary)
        off = a != b
        nodes = np.argwhere(off.any(-1))
        print(f"{call}\n  {off.sum()} of {off.size} numbers differ (up to {np.abs(a - b).max():.3g} voxel)"
              + (f", the first nodes {nodes[:4].tolist()}" if len(nodes) else ""))  # fmt: skip


TERMS = {"barrier": do_barrier, "smoothness": do_smoothness, "limit": do_limit, "area": do_area, "likelihood": do_likelihood}  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("what", choices=[*TERMS, "call"])
    ap.add_argument("calls", nargs="*")
    ap.add_argument("--candidate", default="")
    args = ap.parse_args()
    small.root().mkdir(parents=True, exist_ok=True)
    if args.what == "call":
        do_calls(args.calls, args.candidate)
    else:
        TERMS[args.what]()
    return 0


if __name__ == "__main__":
    sys.exit(main())
