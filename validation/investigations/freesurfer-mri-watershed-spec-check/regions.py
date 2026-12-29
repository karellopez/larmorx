# SPDX-License-Identifier: Apache-2.0
"""``specs/mri_watershed.md`` §3.0 and §5.4 (steps 2, 4 and 5) as small programs, beside FreeSurfer 8.2.0's own numbers.

    python -P regions.py weighting <head> <T1.mgz> <brain map.f32.gz>
    python -P regions.py histograms <head> <T1.mgz>
    python -P regions.py values <head>

``<head>``: the text file that a printing copy of FreeSurfer's program wrote (README.md): its lines are
the coarse surface (``V``), the histograms (``F_raw``, ``G_raw``, ``B_before`` ...) and each region's
numbers. (The surface's volume is the weighted one too: the template's weight is a switch, its weighting §3.0's.) The weighted volumes are bytes (``weighting``: ``<head>`` without its ending plus ``.weighted.u8.gz``).
"""

import gzip
import re
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

F32 = np.float32
NAMES = ("F_raw", "F_smooth", "F_final", "G_raw", "G_done", "B_before", "B_done")


def read(path: Path) -> dict:
    """The lines of ``<head>``: histograms by (name, region), the surface, the state, each region's numbers."""
    out: dict = {"h": {}, "v": [], "n": {}, "t": [], "half": {}}
    for line in path.read_text().splitlines():
        w = line.split()
        if w[0] in NAMES:
            out["h"][w[0], int(w[1])] = np.array(w[2:], float)
        elif w[0] == "V":
            out["v"].append([float(w[i]) for i in (2, 3, 4, 6, 7, 8, 10, 12, 13, 14, 16, 17, 18)])
        elif w[0] == "state":
            out["state"] = {
                "c": int(w[2]),
                "imax": int(w[4]),
                "lo": int(w[6]),
                "hi": int(w[8]),
                "var": int(w[10]),
            }
        elif w[:2] == ["T", "row"]:
            out["t"].append([F32(v) for v in w[3:]])
        elif w[:2] == ["prior", "grid"]:
            out["grid"], out["w"] = tuple(int(v) for v in w[2:5]), F32(w[6])
        elif m := re.match(r"region (\d) (peak|g|first|T|second)", line):
            out["n"][int(m[1]), m[2]] = w
            if m[2] == "peak":
                out["half"][int(m[1])] = int(w[5])
    return out


def volume(path: Path, kind: type, shape: tuple[int, int, int]) -> np.ndarray:
    """A raw volume, columns fastest."""
    return (
        np.frombuffer(gzip.decompress(path.read_bytes()), kind)
        .reshape(shape[::-1])
        .transpose(2, 1, 0)
    )


def weighting(d: dict, head: Path, t1: Path, brain: Path) -> None:
    """§3.0: how many voxels of the weighted volume differ, by the way a half is rounded."""
    t, grid, w = np.array(d["t"], F32), d["grid"], d["w"]
    m, v = volume(brain, F32, grid), np.asarray(nib.load(t1).dataobj).astype(np.uint8)
    want = volume(head.with_name(head.stem + ".weighted.u8.gz"), np.uint8, v.shape)
    x, y, z = np.meshgrid(*[np.arange(n, dtype=F32) for n in v.shape], indexing="ij")
    c = [
        np.floor(((t[r, 0] * x + t[r, 1] * y) + t[r, 2] * z) + t[r, 3]).astype(int)
        for r in range(3)
    ]
    ok = np.ones(v.shape, bool)
    for i in range(3):
        c[i] = np.clip(c[i], 0, grid[i] - 1)
        ok &= (c[i] > 0) & (c[i] < 128)
    val = np.where(ok, v.astype(F32) * (w + (F32(1) - w) * m[c[0], c[1], c[2]]), F32(0)).astype(F32)
    for name, r in (
        ("a half goes up", np.floor(val.astype(float) + 0.5)),
        ("to the even number", np.rint(val)),
    ):
        print(
            f"{head.name}: {name}: {int((r.astype(np.uint8) != want).sum())} of {v.size} voxels differ"
        )


def histograms(d: dict, head: Path, t1: Path) -> None:
    """§5.4 steps 2 and 4: the fluid's and the grey matter's counts from FreeSurfer's coarse surface."""
    img = nib.load(t1)
    inv, src, st = (
        np.linalg.inv(img.affine),
        volume(head.with_name(head.stem + ".weighted.u8.gz"), np.uint8, img.shape),
        d["state"],
    )
    s = np.array(d["v"])
    x, n, region, e1, e2 = s[:, :3], s[:, 3:6], s[:, 6].astype(int), s[:, 7:10], s[:, 10:13]
    a = np.array([[i, j] for i in (-1, 0, 1) for j in (-1, 0, 1)])

    def at(p: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
        i = np.trunc(p @ inv[:3, :3].T + inv[:3, 3] + 0.5).astype(int)
        ok = ((i >= 0) & (i < np.array(src.shape))).all(-1)
        i = np.where(ok[..., None], i, 0)
        return np.where(ok, src[i[..., 0], i[..., 1], i[..., 2]], 0).astype(int), ok

    def across(q: np.ndarray, h: np.ndarray) -> np.ndarray:
        p = (x[q] - np.asarray(h).reshape(-1, 1) * n[q])[:, None, :]
        return p + a[None, :, :1] * e1[q][:, None, :] + a[None, :, 1:] * e2[q][:, None, :]

    def count(v: np.ndarray, ok: np.ndarray, r: np.ndarray) -> np.ndarray:
        out, r = np.zeros((6, 256)), np.broadcast_to(r[:, None], v.shape)
        np.add.at(out[0], v[ok], 1)
        np.add.at(out, (r[ok & (r > 0)], v[ok & (r > 0)]), 1)
        return out

    hs, every = np.arange(-2, 2), np.arange(len(x))
    near = [at(x - h * n) for h in hs]
    v = np.stack([np.where(ok, w, 999) for w, ok in near], 1)
    dark, where = v.min(1), hs[v.argmin(1)]
    where, dark = np.where(dark < st["imax"], where, 0), np.minimum(dark, st["imax"])
    q = every[dark < 3 * st["c"]]
    fluid = 2 * count(*at(across(q, where[q])), region[q])

    lo, hi, var = st["lo"], st["hi"], st["var"]
    deep = np.stack([at(across(every, np.full(len(x), h)))[0] for h in range(30)], 1).astype(float)
    line = [at(x - h * n) for h in range(26)]
    val, inside = np.stack([w for w, _ in line], 1), np.stack([o for _, o in line], 1)

    def grey(shift: int) -> np.ndarray:
        found = []
        for q in every:
            for h in range(26):
                t = deep[q, h : h + 4]
                if lo <= t.mean() <= hi and np.sqrt(((t - t.mean()) ** 2).mean()) <= var:
                    break
            else:
                continue
            while h >= 0 and not (inside[q, h] and val[q, h] < lo - var // 2):
                h -= 1
            c, half = h, d["half"].get(region[q], d["half"][0]) + shift
            while c >= 0 and not (inside[q, c] and val[q, c] < half):
                c -= 1
            found += [(q, z) for z in range(c, h)]
        q, z = np.array(found).T
        v, ok = at(across(q, z))
        return count(v, ok & (v < lo - var // 2) & (v > lo // 4), region[q])

    tries = [
        ("F_raw", fluid),
        ("G_raw", grey(0)),
        ("G_raw with H - 1", grey(-1)),
        ("G_raw with H + 1", grey(1)),
    ]
    for name, got in tries:
        rows = [(r, d["h"][name.split()[0], r]) for r in range(6) if (name.split()[0], r) in d["h"]]
        print(
            name,
            "counts off, of:",
            [(r, int(np.abs(got[r] - h).sum()), int(h.sum())) for r, h in rows],
        )


def smooth(t: list[int]) -> list[int]:
    """Step 3's smoothing."""
    return [sum(v // 5 for v in t[k - 2 : k + 3]) if 2 <= k <= 253 else 0 for k in range(256)]


def less_fluid(tab: list[int], fluid: list[int], c: int) -> list[int]:
    """The fluid's share taken off, 0 below ``c``."""
    s, b = F32(0), F32(0)
    for k in range(-2, 3):
        s, b = F32(s + F32(tab[c + k])), F32(b + F32(fluid[c + k]))
    left = [float(F32(F32(tab[k]) - F32(F32(s * F32(fluid[k])) / b))) for k in range(c, 256)]
    return [0] * c + [
        int(max(0, v)) if np.isfinite(v) else 2**63 if np.isnan(v) else 0 for v in left
    ]


def crossing(t: list, a: int, b: int, double: bool) -> int | None:
    """Where the least-squares line through the counts from ``a`` to ``b`` crosses 0, cut; none without a line."""
    n = b - a + 1
    sxy = sx = sy = sxx = F32(0)
    for k in range(a, b + 1):
        if double:
            sxy, sy = F32(float(sxy) + float(k) * float(t[k])), F32(float(sy) + float(t[k]))
        else:
            sxy, sy = F32(sxy + F32(F32(k) * F32(t[k]))), F32(sy + F32(t[k]))
        sx, sxx = F32(sx + F32(k)), F32(sxx + F32(k * k))
    slope = F32(F32(F32(n * sxy) - F32(sy * sx)) / F32(F32(n * sxx) - F32(sx * sx)))
    at = F32(-F32(F32(slope * sx) - sy) / n)
    return int(max(0, -at / slope)) if np.isfinite(slope) and abs(slope) >= 1e-15 else None


def values(d: dict, name: str) -> None:
    """§5.4 step 5: every region's numbers from FreeSurfer's F, G and B."""
    c, wm = int(d["n"][0, "peak"][3]), int(d["n"][0, "g"][7])
    b, good, seen = [int(v) for v in d["h"]["B_before", 0]], 0, 0
    for r in range(6):
        if ("G_raw", r) not in d["h"]:
            continue
        fluid = [int(v) for v in d["h"]["F_final", r]]
        g = less_fluid(smooth([int(v) for v in d["h"]["G_raw", r]]), fluid, c)
        b = less_fluid(smooth(b), fluid, c)
        off = [
            sum(abs(p - q) for p, q in zip(x, d["h"][k, r], strict=True))
            for x, k in ((g, "G_done"), (b, "B_done"))
        ]
        top = int(np.argmax(b))
        half = k = top
        while k > 0 and b[k] >= b[top] // 2:
            half, k = k, k - 1
        first = crossing(b, half, top, False)
        if sum(b) < 100000:
            b = [1] * 256
        t = [float(p) * float(q) for p, q in zip(b, g, strict=True)]
        peak, best = top, 0.0
        for k in range(wm):
            if t[k] > best:
                peak, best = k, t[k]
        low = peak - 1
        for k in range(peak, -1, -1):
            if t[k] < t[peak] / 4:
                break
            low = k - 1
        start = max(3 * low // 2 - peak // 2, 0)
        second = crossing(t, start, peak, True)
        got = (top, half, first or 0, peak, start, first or 0 if second is None else second)
        n = d["n"]
        want = tuple(
            int(v)
            for v in (
                n[r, "g"][3],
                n[r, "g"][5],
                n[r, "first"][4],
                n[r, "T"][5],
                n[r, "T"][7],
                n[r, "second"][4],
            )
        )
        seen, good = seen + 1, good + (got == want and off == [0, 0])
        if got != want or off != [0, 0]:
            print(name, "region", r, "histograms off", off, "numbers", got, "FreeSurfer's", want)
    print(f"{name}: {good} of {seen} regions as FreeSurfer has them")


def main() -> None:
    what, head = sys.argv[1], Path(sys.argv[2])
    d = read(head)
    with np.errstate(all="ignore"):
        if what == "weighting":
            weighting(d, head, Path(sys.argv[3]), Path(sys.argv[4]))
        elif what == "histograms":
            histograms(d, head, Path(sys.argv[3]))
        else:
            for p in sys.argv[2:]:
                values(read(Path(p)), Path(p).stem)


if __name__ == "__main__":
    main()
