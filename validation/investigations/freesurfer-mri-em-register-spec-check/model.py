# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-mri-em-register.md``'s atlas model, samples and criterion (§3.3, §4.2, §4.4, §4.5) as a
model, written from the spec's text by the spec's writer. CLOSED to the clean-room implementer of
``mri_em_register`` (``README.md``): the comparison tool runs it (``score.py``), nobody of the clean room
reads it.
"""

from __future__ import annotations

import struct
from pathlib import Path

import numpy as np

OUTSIDE = -1000000.0
CLAMP = 6.0


class Atlas:
    """A one-input atlas of version 4.0 or 5.0: per class its node, label, mean, variance and training
    count; per prior point its labels and priors (flat arrays with offsets)."""

    def __init__(self, path: Path, cache: Path | None = None) -> None:
        self.path = Path(path)
        if cache is not None and cache.is_file():
            z = np.load(cache)
            self.__dict__.update({k: z[k] for k in z.files})
            self.s_p, self.s_n = float(z["s_p"]), float(z["s_n"])
            self.regularised = False
            return
        raw = self.path.read_bytes()
        version, s_p, s_n = struct.unpack_from(">3f", raw, 0)
        if version not in (4.0, 5.0):
            raise SystemExit(f"{path}: version {version}")
        *_stored, nw, nh, nd, ninputs, flags = struct.unpack_from(">8i", raw, 12)
        if ninputs != 1:
            raise SystemExit(f"{path}: {ninputs} inputs, one expected")
        size = [int(s_n * n) for n in (nw, nh, nd)]
        self.node_dims = np.array([int(w / s_n + 0.99) for w in size])
        self.prior_dims = np.array([int(w / s_p + 0.99) for w in size])
        self.s_p, self.s_n = s_p, s_n
        off = 44
        short = version == 4.0
        node_off = [0]
        node_total, label, mean, var = [], [], [], []
        i2, i1, f1 = struct.Struct(">2i"), struct.Struct(">i"), struct.Struct(">f")
        ff = struct.Struct(">2f")
        for _ in range(int(np.prod(self.node_dims))):
            n, total = i2.unpack_from(raw, off)
            off += 8
            node_total.append(total)
            for _k in range(n):
                if short:
                    label.append(raw[off])
                    off += 1
                else:
                    label.append(i1.unpack_from(raw, off)[0])
                    off += 4
                m, v = ff.unpack_from(raw, off)
                mean.append(m)
                var.append(v)
                off += 8
                if not flags & 1:
                    for _g in range(6):
                        off += 4 + 8 * i1.unpack_from(raw, off)[0]
            node_off.append(len(label))
        prior_off = [0]
        prior_total, plabel, prior = [], [], []
        for _ in range(int(np.prod(self.prior_dims))):
            n, total = i2.unpack_from(raw, off)
            off += 8
            prior_total.append(total)
            for _k in range(n):
                if short:
                    plabel.append(raw[off])
                    off += 1
                else:
                    plabel.append(i1.unpack_from(raw, off)[0])
                    off += 4
                prior.append(f1.unpack_from(raw, off)[0])
                off += 4
            prior_off.append(len(plabel))
        self.node_off, self.node_total = np.array(node_off), np.array(node_total)
        self.label, self.mean = np.array(label), np.array(mean, dtype=np.float32)
        self.var = np.array(var, dtype=np.float32)
        self.prior_off, self.prior_total = np.array(prior_off), np.array(prior_total)
        self.plabel, self.prior = np.array(plabel), np.array(prior, dtype=np.float32)
        self.regularised = False
        if cache is not None:
            cache.parent.mkdir(parents=True, exist_ok=True)
            np.savez(
                cache,
                **{k: v for k, v in self.__dict__.items() if k not in ("path", "regularised")},
            )

    # -------------------------------------------------- the atlas's model (spec §4.2)

    def node_of_prior(self, p: np.ndarray) -> np.ndarray:
        """The node holding each prior point (rows of ``p``), as a flat index."""
        n = (p.astype(np.float64) * self.s_p / self.s_n).astype(np.int64)
        d = self.node_dims
        return (n[:, 0] * d[1] + n[:, 1]) * d[2] + n[:, 2]

    def class_training(self) -> np.ndarray:
        """Each class's training count: the node's total times its label's prior at the node's own prior
        point, truncated (the prior of a label the point has not stored: ``0.1 / t``, or 1e-10)."""
        nd, pd = self.node_dims, self.prior_dims
        node = np.repeat(np.arange(len(self.node_total)), np.diff(self.node_off))
        x, y, z = node // (nd[1] * nd[2]), node // nd[2] % nd[1], node % nd[2]
        r = self.s_n / self.s_p
        px, py, pz = ((a * r).astype(np.int64) for a in (x, y, z))
        point = (px * pd[1] + py) * pd[2] + pz
        prior = np.zeros(len(node), dtype=np.float32)
        a, b = self.prior_off[point], self.prior_off[point + 1]
        found = np.zeros(len(node), dtype=bool)
        for k in range(int((b - a).max())):
            i = np.minimum(a + k, len(self.plabel) - 1)
            hit = (a + k < b) & ~found & (self.plabel[i] == self.label)
            prior[hit] = self.prior[i[hit]]
            found |= hit
        total = self.prior_total[point]
        prior[found & (np.abs(prior.astype(np.float64)) < 1e-15)] = 1e-10
        miss = ~found
        prior[miss] = np.where(total[miss] > 0, 0.1 / np.maximum(total[miss], 1), 1e-10)
        return (self.node_total[node].astype(np.float32) * prior).astype(np.int64)

    def regularise(self) -> dict:
        """The variances' repair: every class whose variance is not above 0, or is below a tenth of the
        average, or is below 0.1 with fewer than 4 training counts, gets the average added."""
        nt, v = self.class_training(), self.var.astype(np.float64)
        enough = ((nt == 0) & (v > 1)) | (nt > 5)
        average = float(v[enough].mean())
        singular = v <= 0
        ill = ~singular & (((nt < 4) & (v < 0.1)) | (v < average / 10))
        self.var = np.where(singular | ill, (v + average).astype(np.float32), self.var)
        self.regularised = True
        return {"average_std": average**0.5, "min_det": average / 10, "singular": int(singular.sum()),
                "ill": int(ill.sum())}  # fmt: skip

    def mean_volume_centre(self, extent: tuple[int, int, int] = (256, 256, 256)) -> np.ndarray:
        """The centre of mass of the atlas's mean volume on a byte grid of the input's extent (§4.6)."""
        d = self.prior_dims
        node = self.node_of_prior(np.stack(np.unravel_index(np.arange(int(np.prod(d))), d), axis=1))
        a, b = self.prior_off[:-1], self.prior_off[1:]
        na, nb = self.node_off[node], self.node_off[node + 1]
        val = np.zeros(len(a), dtype=np.float32)
        for k in range(int((b - a).max())):
            at = np.nonzero(a + k < b)[0]
            e = a[at] + k
            open_ = np.ones(len(at), dtype=bool)
            for j in range(int((nb - na).max())):
                i = np.minimum(na[at] + j, len(self.label) - 1)
                hit = open_ & (na[at] + j < nb[at]) & (self.label[i] == self.plabel[e])
                val[at[hit]] += self.mean[i[hit]] * self.prior[e[hit]]
                open_ &= ~hit
        byte = np.clip(np.floor(val.astype(np.float64) + 0.5), 0, 255).reshape(d)
        idx = [np.minimum(np.floor(np.arange(n) / self.s_p + 0.5).astype(int), d[k] - 1)
               for k, n in enumerate(extent)]  # fmt: skip
        per = [np.bincount(i, minlength=d[k]).astype(float) for k, i in enumerate(idx)]
        first = [
            np.bincount(i, weights=np.arange(len(i)), minlength=d[k]) for k, i in enumerate(idx)
        ]
        w = np.einsum("ijk,i,j,k->", byte, *per)
        c = [np.einsum("ijk,i,j,k->", byte, *[first[q] if q == k else per[q] for q in range(3)]) / w
             for k in range(3)]  # fmt: skip
        return np.array(c)

    # -------------------------------------------------- the samples of the final alignment (§4.4)

    def likely(self) -> tuple[np.ndarray, np.ndarray]:
        """Per prior point its most likely label (the last of the largest priors; -1 without labels) and
        that prior."""
        n = len(self.prior_total)
        lab, best = np.full(n, -1), np.zeros(n, dtype=np.float32)
        a, b = self.prior_off[:-1], self.prior_off[1:]
        for k in range(int((b - a).max())):
            at = np.nonzero(a + k < b)[0]
            p = self.prior[a[at] + k]
            up = (p >= best[at]) | (lab[at] < 0)
            lab[at[up]], best[at[up]] = self.plabel[a[at[up]] + k], p[up]
        return lab, best

    def all_samples(self, unknown_spacing: int) -> dict:
        """Every labelled prior point but the unknown ones with no other label within
        ``unknown_spacing`` points; each with its label's class at its node, else at the nearest node
        that has one."""
        from scipy import ndimage

        lab, best = self.likely()
        d = self.prior_dims
        known = ((lab != 0) & (lab >= 0)).reshape(d)
        near = ndimage.maximum_filter(
            known, size=2 * unknown_spacing + 1, mode="constant", cval=False
        )
        keep = (lab > 0) | ((lab == 0) & near.ravel())
        at = np.nonzero(keep)[0]
        p = np.stack([at // (d[1] * d[2]), at // d[2] % d[1], at % d[2]], axis=1)
        return self.attach(p, lab[at], best[at])

    def attach(self, p: np.ndarray, labels: np.ndarray, priors: np.ndarray) -> dict:
        """The samples' classes: mean and variance."""
        node = self.node_of_prior(p)
        a, b = self.node_off[node], self.node_off[node + 1]
        cls = np.full(len(p), -1)
        for k in range(int((b - a).max())):
            i = np.minimum(a + k, len(self.label) - 1)
            hit = (a + k < b) & (cls < 0) & (self.label[i] == labels)
            cls[hit] = i[hit]
        missing = np.nonzero(cls < 0)[0]
        if len(missing):
            nd = self.node_dims
            owner = np.repeat(np.arange(len(self.node_total)), np.diff(self.node_off))
            xyz = np.stack(
                [owner // (nd[1] * nd[2]), owner // nd[2] % nd[1], owner % nd[2]], axis=1
            )
            for lab in np.unique(labels[missing]):
                have = np.nonzero((self.label == lab) & (self.var > 0))[0]
                rows = missing[labels[missing] == lab]
                if not len(have):
                    continue
                n = node[rows]
                q = np.stack([n // (nd[1] * nd[2]), n // nd[2] % nd[1], n % nd[2]], axis=1)
                for r, c in zip(rows, q, strict=True):
                    cls[r] = have[np.argmin(((xyz[have] - c) ** 2).sum(axis=1))]
        ok = cls >= 0
        return {"p": p, "label": labels, "prior": priors, "missing": int((~ok).sum()),
                "nearest": len(missing) - int((~ok).sum()),
                "mean": np.where(ok, self.mean[cls], 0.0).astype(np.float32),
                "var": np.where(ok, self.var[cls], 1.0).astype(np.float32)}  # fmt: skip

    def stable_samples(
        self, spacing: int, unknown_spacing: int, min_prior: float = 0.5, seed: int = -1
    ) -> dict:
        """The thinned samples of a pass (§4.4), with the random draws of a program seeded with ``seed``
        (-1 in FreeSurfer's; another value: the same rule with other draws)."""
        d = self.prior_dims
        stride = spacing / self.s_p
        half = int(stride / 2)
        factor = np.float32(0.5 if stride >= 2.5 else 0.75 if stride >= 1.5 else 0.9)
        labels = np.unique(self.plabel)
        col = np.full(int(labels.max()) + 1, -1)
        col[labels] = np.arange(len(labels))
        g = [np.arange(0, d[k], stride).astype(np.int64) for k in range(3)]
        gx, gy, gz = (a.ravel() for a in np.meshgrid(*g, indexing="ij"))
        weight = np.zeros((len(gx), len(labels)), dtype=np.float32)
        means = np.zeros_like(weight)
        trained = np.zeros(len(gx), dtype=np.int64)
        a, b = self.prior_off[:-1], self.prior_off[1:]
        point = np.repeat(np.arange(len(a)), b - a)
        xyz = np.stack([point // (d[1] * d[2]), point // d[2] % d[1], point % d[2]], axis=1)
        owner = self.node_of_prior(xyz)
        cls = np.full(len(point), -1)  # each stored label's class at the point's node (the first)
        na, nb = self.node_off[owner], self.node_off[owner + 1]
        for k in range(int((nb - na).max())):
            i = np.minimum(na + k, len(self.label) - 1)
            hit = (na + k < nb) & (cls < 0) & (self.label[i] == self.plabel)
            cls[hit] = i[hit]
        self._entry_class = cls
        most = int((b - a).max())
        window = [(i, j, k) for i in range(-half, half + 1) for j in range(-half, half + 1)
                  for k in range(-half, half + 1)]  # fmt: skip
        for dx, dy, dz in window:
            x, y, z = gx + dx, gy + dy, gz + dz
            ok = np.nonzero((x >= 0) & (x < d[0]) & (y >= 0) & (y < d[1]) & (z >= 0) & (z < d[2]))[
                0
            ]
            q = (x[ok] * d[1] + y[ok]) * d[2] + z[ok]
            trained[ok] += self.prior_total[q]
            for n in range(most):
                e = a[q] + n
                hit = np.nonzero(e < b[q])[0]
                hit = hit[cls[e[hit]] >= 0]
                w = self.prior[e[hit]] * self.prior_total[q[hit]].astype(np.float32)
                at = (ok[hit], col[self.plabel[e[hit]]])
                weight[at] += w
                means[at] += w * self.mean[cls[e[hit]]]
        with np.errstate(invalid="ignore", divide="ignore"):
            means = np.where(weight > 0, means / weight, 0)
            share = np.where(weight > 0, weight / trained[:, None].astype(np.float32), 0)
        share = share.astype(np.float32)
        largest = np.zeros(len(labels), dtype=np.float32)
        np.maximum.at(largest, col[self.plabel], self.prior)
        lab, _best = self.likely()
        known = (lab != 0) & (lab >= 0)
        from scipy import ndimage

        near = ndimage.maximum_filter(
            known.reshape(d), size=2 * unknown_spacing + 1, mode="constant"
        )
        rng = Draws(seed)
        count = dict.fromkeys(labels.tolist(), 0)
        out: list[tuple] = []
        zeros, total = 0, 0.0
        mp = np.float32(min_prior)
        for i in range(len(gx)):
            s = share[i]
            ok = ~(((s < mp) & (s < factor * largest)) | (s < 0.5 * mp))
            ok[col[0]] = False
            pick, top = -1, -1.0
            if near[gx[i], gy[i], gz[i]] and s[col[0]] >= mp and s[col[0]] >= 0.5 * largest[col[0]]:
                pick = 0
            for c in np.nonzero(ok)[0]:
                v, la = float(s[c]), int(labels[c])
                if (
                    pick == 0
                    or v > top
                    or (abs(v - top) < 2.0**-23 and count.get(pick, 0) > count[la])
                ):
                    pick, top = la, v
            if out and rng.number() < count.get(pick, 0) / len(out):
                continue
            if pick < 0:
                continue
            found = self._best_entry(gx[i], gy[i], gz[i], pick, half)
            if found is None:
                continue
            zeros += pick == 0
            total += 0.0 if pick == 0 else float(means[i, col[pick]])
            count[pick] += 1
            out.append(found)
        e = np.array(out)
        q = point[e]
        p = np.stack([q // (d[1] * d[2]), q // d[2] % d[1], q % d[2]], axis=1)
        c = cls[e]
        return {"p": p, "label": self.plabel[e], "prior": self.prior[e], "mean": self.mean[c],
                "var": self.var[c], "missing": 0, "nearest": 0, "zeros": zeros,
                "sample_mean": total / (len(out) - zeros)}  # fmt: skip

    def _best_entry(self, x: int, y: int, z: int, lab: int, half: int) -> int | None:
        """The window's entry of ``lab`` with a class and the largest prior (the first of equal ones)."""
        d, best, at = self.prior_dims, 0.0, None
        for i in range(max(0, x - half), min(d[0], x + half + 1)):
            for j in range(max(0, y - half), min(d[1], y + half + 1)):
                for k in range(max(0, z - half), min(d[2], z + half + 1)):
                    q = (i * d[1] + j) * d[2] + k
                    for e in range(self.prior_off[q], self.prior_off[q + 1]):
                        if (
                            self.plabel[e] == lab
                            and self._entry_class[e] >= 0
                            and self.prior[e] > best
                        ):
                            best, at = self.prior[e], e
        return at


class Draws:
    """The library's uniform numbers between 0 and 1 (``specs/freesurfer-core.md`` §9: ``vnl_random``'s
    64-bit draws rounded to ``float``, the first one after seeding dropped)."""

    def __init__(self, seed: int) -> None:
        self.at, self.borrow = 0, 0
        prev = seed & 0xFFFFFFFFFFFFFFFF
        self.a = []
        for _ in range(37):
            prev = (prev * 1664525 + 1) & 0xFFFFFFFF
            self.a.append(prev)
        for _ in range(1000):
            self._word()
        self.number()

    def _word(self) -> int:
        p1 = self.a[(37 + self.at - 24) % 37]
        p2 = (p1 - self.a[self.at] - self.borrow) & 0xFFFFFFFF
        self.borrow = 0 if p2 < p1 else 1 if p2 > p1 else self.borrow
        self.a[self.at] = p2
        self.at = (self.at + 1) % 37
        return p2

    def number(self) -> float:
        m = 4294967295.0
        hi = self._word() / m
        return float(np.float32(hi + self._word() / (m * m)))


class Scorer:
    """The mean log probability of samples in a volume under a voxel-to-voxel transform (§4.5)."""

    def __init__(
        self, atlas: Atlas, samples: dict, volume: np.ndarray, clamp: float = CLAMP
    ) -> None:
        self.vol = volume
        self.dims = np.array(volume.shape)
        self.clamp = clamp
        self.x = np.concatenate(
            [samples["p"] * atlas.s_p, np.ones((len(samples["p"]), 1))], axis=1
        ).T
        self.mean = samples["mean"]
        self.var = samples["var"].astype(np.float64)
        self.const = -0.5 * np.log(self.var) + np.log(samples["prior"].astype(np.float64))

    def terms(self, lta: np.ndarray) -> np.ndarray:
        v = np.linalg.inv(lta)[:3] @ self.x
        i = np.floor(np.abs(v) + 0.5) * np.sign(v)  # the nearest integer, halves away from 0
        i = i.astype(np.int64)
        inside = ((i >= 0) & (i < self.dims[:, None])).all(axis=0)
        out = np.full(self.x.shape[1], OUTSIDE)
        j = i[:, inside]
        d = (self.vol[j[0], j[1], j[2]].astype(np.float32) - self.mean[inside]).astype(np.float64)
        out[inside] = np.maximum(self.const[inside] - 0.5 * d * d / self.var[inside], -self.clamp)
        return out

    def __call__(self, lta: np.ndarray) -> float:
        return float(self.terms(lta).mean())


def read_lta(path: Path) -> np.ndarray:
    """The matrix of a one-transform ``.lta`` file."""
    lines = Path(path).read_text().splitlines()
    at = next(i for i, s in enumerate(lines) if s.split() == ["1", "4", "4"]) + 1
    return np.array([[float(v) for v in lines[at + r].split()] for r in range(4)])


# ------------------------------------------------------ FreeSurfer's search (spec §4.6)


def rotation(axis: int, a: float) -> np.ndarray:
    m, c, s = np.eye(4), np.cos(a), np.sin(a)
    i, j = [(1, 2), (0, 2), (0, 1)][axis]
    m[i, i] = m[j, j] = c
    m[i, j], m[j, i] = (s, -s) if axis != 1 else (-s, s)
    return m


def about(o: np.ndarray, m: np.ndarray) -> np.ndarray:
    t, u = np.eye(4), np.eye(4)
    t[:3, 3], u[:3, 3] = o, -o
    return t @ m @ u


def steps(lo: float, hi: float, n: int) -> np.ndarray:
    d = (hi - lo) / (n - 1)
    out, v = [], lo
    while v <= hi:
        out.append(v)
        v += d
    return np.array(out)


class Search:
    """The translation search and the nine-parameter search, each candidate's criterion computed for all its
    translations at once."""

    def __init__(self, sc: Scorer, centre: np.ndarray) -> None:
        self.sc, self.o = sc, centre
        d = np.array(sc.vol.shape)
        pad = np.full(d + 2, 256, dtype=np.int16)  # one voxel around the volume: "outside"
        pad[1:-1, 1:-1, 1:-1] = sc.vol
        self.pad, self.top = pad.ravel(), (d + 1).astype(np.float32)[None, :, None]
        self.stride = np.array([(d[1] + 2) * (d[2] + 2), d[2] + 2, 1])
        e = np.arange(256, dtype=np.float32)[None] - sc.mean[:, None]
        lp = sc.const[:, None] - 0.5 * e.astype(np.float64) ** 2 / sc.var[:, None]
        n = len(sc.mean)
        self.table = np.concatenate(
            [np.maximum(lp, -sc.clamp), np.full((n, 1), OUTSIDE)], axis=1
        ).ravel()
        self.row = 257 * np.arange(n)
        self.x = sc.x

    def many(self, lin: np.ndarray, shifts: np.ndarray) -> np.ndarray:
        """The criterion of ``T(shift) x lin`` for every row of ``shifts``."""
        inv = np.linalg.inv(lin)
        base = (inv[:3] @ self.x + 1.5).astype(np.float32)  # the padding's 1, the rounding's half
        v = base[None] - (shifts @ inv[:3, :3].T).astype(np.float32)[:, :, None]
        np.clip(v, 0, self.top, out=v)
        i = v.astype(np.int32)
        at = i[:, 0] * self.stride[0] + i[:, 1] * self.stride[1] + i[:, 2]
        return self.table[self.row + self.pad[at]].mean(axis=1)

    def translation(self, lta: np.ndarray, say) -> tuple[np.ndarray, float]:
        lo, hi, best = -200.0, 200.0, self.many(lta, np.zeros((1, 3)))[0]
        for _ in range(8):
            g = lo + (hi - lo) / 19 * np.arange(20)
            t = np.stack([a.ravel() for a in np.meshgrid(g, g, g, indexing="ij")], axis=1)
            s = np.concatenate([self.many(lta, t[k : k + 400]) for k in range(0, len(t), 400)])
            k = int(np.argmax(s))
            move = t[k] if s[k] > best else np.zeros(3)
            lta = shift(move) @ lta
            best = self.many(lta, np.zeros((1, 3)))[0]
            say(f"max log p = {best:12.6f} @ ({move[0]:4.3f}, {move[1]:4.3f}, {move[2]:4.3f})")
            mid, half = (hi + lo) / 2, (hi - lo) / 4
            lo, hi = mid - half, mid + half
        return lta, best

    def nine(self, lta, angle, scales, trans, n_scale=3, n_angle=5, n_trans=3, reductions=2):
        best = self.many(lta, np.zeros((1, 3)))[0]
        a0, a1, s0, s1, t0, t1 = -angle, angle, *scales, -trans, trans
        for _ in range(reductions):
            sg, ag, tg = steps(s0, s1, n_scale), steps(a0, a1, n_angle), steps(t0, t1, n_trans)
            t = np.stack([a.ravel() for a in np.meshgrid(tg, tg, tg, indexing="ij")], axis=1)
            rots = [
                about(self.o, rotation(2, z) @ (rotation(1, y) @ rotation(0, x)))
                for x in ag
                for y in ag
                for z in ag
            ]
            win = (np.eye(4), np.eye(4), np.zeros(3))
            for sx in sg:
                for sy in sg:
                    for sz in sg:
                        sm = about(self.o, np.diag([sx, sy, sz, 1.0]))
                        for r in rots:
                            v = self.many(sm @ r @ lta, t)
                            k = int(np.argmax(v))
                            if v[k] > best:
                                best, win = v[k], (sm, r, t[k])
            lta = shift(win[2]) @ win[0] @ win[1] @ lta
            s0, s1 = halve(s0, s1)
            a0, a1 = halve(a0, a1)
            t0, t1 = halve(t0, t1)
        return lta, best

    def run(
        self, lta: np.ndarray, best: float, spacing: int, say, tol: float = 0.001
    ) -> np.ndarray:
        scale, s0, s1, it, nscales, good, done = 1.0, 0.85, 1.15, 0, 0, False, False
        low = 0.025 if spacing >= 8 else 0.1
        while True:
            old = best
            lta, best = self.nine(lta, np.radians(30) * scale, (s0, s1), scale * spacing / 16 * 30)
            say(f"iteration {it}: scale {scale:2.3f}: max_log_p={best:2.3f}, old {old:2.3f}")
            for r in lta[:3]:
                say(" ".join(f"{v:9.5f}" for v in r))
            if best < old + abs(tol * old):
                scale *= 0.25
                if scale < low:
                    return lta
                half = (s1 - s0) / 2
                s0, s1 = 1 - half * scale, 1 + half * scale
                done, good = not good, False
                nscales += 1
            else:
                good = True
            it += 1
            if nscales >= 3 and done:
                return lta


def shift(t: np.ndarray) -> np.ndarray:
    m = np.eye(4)
    m[:3, 3] = t
    return m


def halve(lo: float, hi: float) -> tuple[float, float]:
    mid, q = (hi + lo) / 2, (hi - lo) / 4
    return mid - q, mid + q
