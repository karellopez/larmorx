# SPDX-License-Identifier: Apache-2.0
"""The comparison loop of ``specs/freesurfer-filter.md``'s open plans (§41 onwards): seeded and fixed cases of what
``mri_segment``, ``mri_normalize`` and ``mri_fill`` use of FreeSurfer 8.2.0's volume filters, run on the probe
``fs_filter_probe`` (a black box) and on a candidate program that takes the same commands (README.md beside this file).

    python -P compare.py list    --scratch DIR                      the cases, one line each
    python -P compare.py refs    --probe P --scratch DIR            the reference hashes per group
    python -P compare.py compare --probe P --candidate C --scratch DIR [--mode reproduce|fix]

The loop itself (the four runs of each batch, the oracle-output cache, the memory lines, what may differ, ``--groups``,
``--seed``, ``--dump``) is the fs.volume probe's (``../freesurfer-volume-probe/compare.py``, imported from its folder),
with two changes the fs.io probe's loop made: every probe run starts without address-space randomization, and the batch
file is named relative to the working folder, so that the hashes depend on neither.
"""

from __future__ import annotations

import importlib.util
import math
import os
import random
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
_spec = importlib.util.spec_from_file_location(
    "fs_volume_loop", HERE.parent / "freesurfer-volume-probe" / "compare.py"
)
assert _spec is not None and _spec.loader is not None
vol = importlib.util.module_from_spec(_spec)
sys.modules["fs_volume_loop"] = vol
_spec.loader.exec_module(vol)

Batch, f32, f64, fixed_w, xs = vol.Batch, vol.f32, vol.f64, vol.fixed_w, vol.xs

#: The commands here that can reach FreeSurfer's licence check (``licence_reach.py`` of the fs.volume probe): never with
#: a diagnostic level above 0
LICENCE = {"bbi", "ccs", "hsc", "hsl", "n3d", "n3g", "sbb", "thk", "vor"}

#: What a line may differ in, in both modes, by group (the spec's §41.3)
MEM_VOLUME = "FS-52,FS-53,FS-58,FS-163,FS-252"

UCHAR, INT, LONG, FLOAT, SHORT, USHRT = 0, 1, 2, 3, 4, 10
FMT = {UCHAR: "B", INT: "i", LONG: "q", FLOAT: "f", SHORT: "h", USHRT: "H"}

WHITE, NOT_WHITE, AMBIGUOUS = 255, 1, 128


def packed(vals: list[float], t: int) -> str:
    """The values as a volume's buffer holds them (columns fastest, then rows, slices, frames)."""
    if t == FLOAT:
        return xs(struct.pack(f"<{len(vals)}f", *vals))
    return xs(struct.pack(f"<{len(vals)}{FMT[t]}", *(int(v) for v in vals)))


def bvol(
    ext: tuple[int, int, int],
    vals: list[float],
    t: int = UCHAR,
    f: int = 1,
    head: str | None = None,
) -> str:
    """B (README.md): a volume of these values with a plain header, or with the given W's."""
    return f"b {packed(vals, t)} {head or fixed_w(*ext, t, f)}"


def grid(ext: tuple[int, int, int]):
    return ((x, y, z) for z in range(ext[2]) for y in range(ext[1]) for x in range(ext[0]))


class Runner(vol.Runner):
    """The fs.volume loop's runner without address-space randomization, the batch named relatively."""

    def argv(self, prog: Path, path: Path) -> list[str]:
        return ["setarch", "-R", str(prog), "batch", os.path.relpath(path, self.work)]

    def probe_runs(self, b: vol.Batch, path: Path) -> tuple[list[bytes], list[bool]]:
        vol.licence_guard(b)
        env, name = dict(vol.BASE_ENV, **b.env), "freesurfer-filter-probe"
        argv = self.argv(self.probe, path)
        plain = vol.parse(self._run(argv, env, b.never, name))
        others = [vol.parse(self._run(argv, dict(env, MALLOC_PERTURB_="0"), b.never, name))]
        for mode, fill in vol.GUARDS if b.guards else ():
            genv = dict(env, LD_PRELOAD=str(self.guard), MALLOC_GUARD_=mode, MALLOC_PERTURB_=fill)
            others.append(vol.parse(self._run(argv, genv, b.never, name)))
        return plain, [any(o[i] != plain[i] for o in others) for i in range(len(plain))]

    def candidate_run(self, cand: Path, b: vol.Batch, path: Path, mode: str) -> list[bytes]:
        vol.licence_guard(b)
        env = dict(vol.BASE_ENV, **b.env, LARMORX_UPSTREAM_DEFECTS=mode)
        p = subprocess.run(
            self.argv(cand, path), env=env, cwd=self.work, capture_output=True, timeout=7200, check=False
        )  # fmt: skip
        return vol.parse(p.stdout)


class Gen(vol.Gen23):
    # -- volumes that look like a head's -------------------------------------------------------------

    @staticmethod
    def folded(r: random.Random, ext: tuple[int, int, int], wm: float = 0.55, gm: float = 0.8) -> list[float]:  # fmt: skip
        """A distance-like number per voxel of a folded ball: below 0 white matter, 0 to 1 cortex, above 1 outside."""
        c = [(e - 1) / 2 + r.uniform(-0.6, 0.6) for e in ext]
        k, a, ph = r.choice([2, 3, 4, 5]), r.uniform(0.05, 0.3), r.uniform(0, 6.3)
        out = []
        for x, y, z in grid(ext):
            d = [(v - m) / (e / 2) for v, m, e in zip((x, y, z), c, ext, strict=True)]
            q = math.sqrt(sum(v * v for v in d)) + a * math.sin(k * math.atan2(d[1], d[0]) + ph + 3 * d[2])  # fmt: skip
            out.append((q - wm) / (gm - wm))
        return out

    def t1(self, r: random.Random, shape: list[float], noise: float = 4.0, white: float = 110.0, gray: float = 75.0) -> list[float]:  # fmt: skip
        """Whole intensities of the folded ball: white matter, cortex, dark outside, noise."""
        out = []
        for q in shape:
            m = white if q < 0 else gray if q < 1 else 12.0
            if abs(q) < 0.25:  # partial volumes at the border
                m = (white + gray) / 2 + (gray - white) * q * 2
            out.append(min(255.0, max(0.0, float(round(r.gauss(m, noise))))))
        return out

    @staticmethod
    def labels(r: random.Random, shape: list[float], amb: float = 0.3) -> list[float]:
        """The three labels of the folded ball: ambiguous near the border of the white matter."""
        return [
            float(AMBIGUOUS) if abs(q) < amb or r.random() < 0.02 else float(WHITE) if q < 0 else float(NOT_WHITE)
            for q in shape
        ]  # fmt: skip

    def cube(self, r: random.Random, lo: int, hi: int) -> tuple[int, int, int]:
        return tuple(r.randint(lo, hi) for _ in range(3))  # type: ignore[return-value]

    @staticmethod
    def pts(r: random.Random, ext: tuple[int, int, int], n: int, past: float = 0.0) -> str:
        """n points: a count, then x y z each, now and then past the volume's edge."""
        p = []
        for _ in range(n):
            q = [r.randrange(e) for e in ext]
            if r.random() < past:
                i = r.randrange(3)
                q[i] = r.choice([-1, -2, ext[i], ext[i] + 1])
            p += [str(v) for v in q]
        return " ".join([str(n), *p])

    # -- §9: the Gaussian kernel and the convolutions ------------------------------------------------

    SIGMA = (0.0, 0.1, 0.25, 0.3, 0.5, 0.75, 1.0, 1.5, 2.0, 2.5, 3.7, 8.0)

    def kernel(self, r: random.Random) -> str:
        n = r.choice([1, 1, 2, 3, 3, 4, 5, 5, 7, 9, 11])
        k = [self.fv(r, 0.04, 2.0) if r.random() < 0.3 else f32(r.uniform(-0.2, 0.6)) for _ in range(n)]  # fmt: skip
        return " ".join([str(n), *k])

    def cdst(self, r: random.Random, s: str) -> str:
        """A destination of a convolution: none, or the source's extent and frames in some type."""
        if r.random() < 0.45:
            return "new"
        v = s.split()
        t = r.choice([FLOAT, FLOAT, UCHAR, SHORT, INT, LONG, USHRT, 7])
        return self.rvol(r, shape=" ".join([*v[:3], str(t), v[4], "0"]), ct=0.0)

    def fgau(self) -> list[vol.Batch]:
        """§9: Gaussian kernels of any width and cut; 1-D convolutions along each axis of every type into every type;
        the separable smoothing with a Gaussian's or any kernel."""
        r = self.rng("fgau")
        L = []
        for _ in range(120):
            s = self.fv(r, 0.1) if r.random() < 0.2 else f32(r.choice(self.SIGMA) if r.random() < 0.6 else r.uniform(0, 12))  # fmt: skip
            n = r.choice([-1, -1, 0, 1, 2, 3, 5, 6, 11, 1000])
            if struct.unpack(">f", bytes.fromhex(s))[0] > 1e5:
                s = f32(3.0)
            L.append(f"g1d {s} {n}")
        for _ in range(220):
            sh = self.vshape(r, types=vol.NUMERIC, ext=(1, 7), frames=(1, 3))
            f = int(sh.split()[4])
            c = r.choice(["cv1"] * 6 + ["cvb", "cvs", "cvi"])
            w, d = self.rvol(r, shape=sh, ct=0.0), self.cdst(r, sh)
            df = r.randrange(f) if d != "new" else 0
            ax = r.choice([0, 1, 2]) if r.random() < 0.96 else r.choice([3, -1])
            L.append(f"{c} {w} {d} {self.kernel(r)} {ax} {r.randrange(f)} {df}")
        for _ in range(160):
            sh = self.vshape(r, types=vol.NUMERIC, ext=(1, 8), frames=(1, 3))
            k = f"g {f32(r.choice(self.SIGMA))} {r.choice([-1, -1, -1, 3, 11])}"
            if r.random() < 0.15:
                n = r.choice([1, 3, 4, 5])
                k = bvol((n, 1, 1), [r.uniform(0, 0.5) for _ in range(n)], FLOAT)
            v = sh.split()
            t = v[3] if r.random() < 0.97 else str(r.choice(vol.NUMERIC))
            d = r.choice(["new", "new", "self", self.rvol(r, shape=" ".join([*v[:3], t, v[4], "0"]), ct=0.0)])  # fmt: skip
            L.append(f"cvg {self.rvol(r, shape=sh, ct=0.0)} {d} {k}")
        return [Batch("fgau", "fgau", L, both=MEM_VOLUME + ",FS-546,FS-548,FS-549,FS-550")]

    # -- §14: the white-matter border classification -------------------------------------------------

    def ltype(self, r: random.Random) -> int:
        return UCHAR if r.random() < 0.8 else r.choice([INT, SHORT, FLOAT])

    def fbdr(self) -> list[vol.Batch]:
        """§14: border labels, one voxel's classification, the reclassification of the voxels between two intensities, and
        the class statistics, on folded balls of 1 to 14 voxels a side."""
        r = self.rng("fbdr")
        L = []
        for _ in range(240):
            c = r.choice(["mbv", "bcv", "rcl", "rcl", "ccs", "ccs"])
            e = self.cube(r, 1, 6) if r.random() < 0.25 else self.cube(r, 7, 14)
            s = self.folded(r, e)
            v, q = self.t1(r, s, r.choice([1.0, 4.0, 9.0])), self.labels(r, s)
            if r.random() < 0.12:
                q = [float(r.choice([0, 1, 2, 128, 254, 255])) for _ in q]
            tv, tq = self.ltype(r), self.ltype(r)
            if tv == FLOAT:
                v = [x + r.choice([0.0, 0.25, 0.5, 0.75]) for x in v]
            A, Q = bvol(e, v, tv), bvol(e, q, tq)
            p = "+gdiag=40 " if r.random() < 0.1 else ""
            if c == "mbv":
                d = r.choice(["new", "new", bvol(e, [7.0] * len(q), tq)])
                L.append(f"{p}mbv {Q} {d}")
            elif c == "bcv":
                w = r.choice([3, 5, 5, 7, 9, 13, 4, 1])
                L.append(f"bcv {A} {Q} {w} {' '.join(str(r.randrange(x)) for x in e)}")
            elif c == "rcl":
                d = r.choice(["other", "other", "other", "new", bvol(e, [3.0] * len(q), r.choice([UCHAR, tq]))])  # fmt: skip
                lo, hi = r.choice([(79.0, 125.0), (90.0, 100.0), (60.5, 110.5), (0.0, 255.0), (100.0, 90.0)])  # fmt: skip
                L.append(f"{p}rcl {A} {Q} {d} {f32(lo)} {f32(hi)} {r.choice([5, 5, 3, 7])}")
            else:
                lo, hi = r.choice([(30.0, 96.0), (79.0, 125.0), (-1.0, 100.0), (60.5, 90.5), (200.0, 210.0)])  # fmt: skip
                L.append(f"{p}ccs {A} {Q} {f32(lo)} {f32(hi)}")
        return [Batch("fbdr", "fbdr", L, both=MEM_VOLUME + ",FS-549,FS-559,FS-560")]

    # -- §20: the non-parametric classification, and §39's class statistics ----------------------------

    def fnpr(self) -> list[vol.Batch]:
        """§20 and §39's MRIcomputeClassStatisticsSeg: segmentations of a folded ball with a margin (the classes' labels of
        both sides, the corpus callosum's), intensities whole or not, a class missing at times."""
        r = self.rng("fnpr")
        L = []
        for _ in range(150):
            e = self.cube(r, 6, 13)
            s = self.folded(r, e)
            v = self.t1(r, s, r.choice([2.0, 6.0, 12.0]))
            t = r.choice([FLOAT, FLOAT, UCHAR, INT])
            if t == FLOAT and r.random() < 0.7:
                v = [x + r.randrange(8) / 8 for x in v]
            seg = []
            for (x, y, z), q in zip(grid(e), s, strict=True):
                edge = x in (0, e[0] - 1) or y in (0, e[1] - 1) or z in (0, e[2] - 1)
                left = x < e[0] / 2
                n = 0
                if q < 0:
                    n = r.choice([251, 253, 255]) if r.random() < 0.03 else 2 if left else 41
                elif q < 1:
                    n = 3 if left else 42
                seg.append(0.0 if edge and r.random() < 0.98 else float(n if r.random() < 0.97 else r.choice([0, 17, 2, 42])))  # fmt: skip
            k = r.random()
            if k < 0.04:
                seg = [0.0 if x in (2, 41, 251, 253, 255) else x for x in seg]
            elif k < 0.08:
                seg = [0.0 if x in (3, 42) else x for x in seg]
            A, S = bvol(e, v, t), bvol(e, seg, r.choice([INT, INT, UCHAR, FLOAT]))
            c = r.choice(["rwc", "rwc", "amb", "amb", "css"])
            if c == "rwc":
                d = r.choice(["new", "new", "new", bvol(e, [9.0] * len(seg), INT), "self"])
                L.append(f"rwc {A} {S} {r.choice([0, 1, 2, 5, 100])} {d}")
            elif c == "amb":
                q = [r.choice([0.1, 0.5, 1.0, 2.0, 0.05]) for _ in range(2)]
                L.append(f"amb {A} {S} same {f64(q[0])} {f64(q[1])} {r.choice([1, 1, 2, 3])} {r.choice([1, 1, 2])}")  # fmt: skip
            else:
                L.append(f"css {A} {S}")
        return [Batch("fnpr", "fnpr", L, both=MEM_VOLUME + ",FS-573,FS-575,FS-1231")]

    # -- §22: the connected segments -----------------------------------------------------------------

    def blobs(self, r: random.Random, e: tuple[int, int, int], p: float) -> list[float]:
        """Random voxels above 0 (their share p), joined into blobs by a second pass."""
        v = [float(r.choice([1, 5, 200, 255])) if r.random() < p else 0.0 for _ in range(e[0] * e[1] * e[2])]  # fmt: skip
        if r.random() < 0.5:
            for i in range(1, len(v)):
                if v[i - 1] and not v[i] and r.random() < 0.4:
                    v[i] = v[i - 1]
        return v

    def fseg(self) -> list[vol.Batch]:
        """§22: MRIsegment of random blobs and folded balls, then up to five operations on the segments."""
        r = self.rng("fseg")
        L = []
        for _ in range(260):
            e = self.cube(r, 1, 9)
            v = self.blobs(r, e, r.choice([0.05, 0.2, 0.35, 0.6]))
            t = r.choice([UCHAR, UCHAR, UCHAR, FLOAT, INT, SHORT])
            head = self.rvol(r, shape=f"{e[0]} {e[1]} {e[2]} {t} 1 0", ct=0.0) if r.random() < 0.4 else None  # fmt: skip
            A = bvol(e, v, t, head=head)
            lo, hi = r.choice([(1.0, 255.0), (1.0, 255.0), (5.0, 200.0), (0.0, 0.0), (0.5, 1.5), (3.0, 1.0)])  # fmt: skip
            ops = []
            for _ in range(r.choice([0, 1, 1, 2, 3, 5])):
                o = r.choice(["dil", "dil", "dth", "rms", "ers", "img", "fil", "val", "max", "mxn", "ign", "clr", "cmp", "put"])  # fmt: skip
                b = r.choice(["self", bvol(e, self.blobs(r, e, 0.5), t)])
                s = r.choice([-1, 0, 0, 1, 2, 900])
                d = r.choice(["new", "new", "self", bvol(e, [4.0] * len(v), t)])
                if o == "dil":
                    ops.append(f"dil {b}")
                elif o == "dth":
                    ops.append(f"dth {b} self {r.choice([1, 100])} {r.choice([200, 255])}")
                elif o == "rms":
                    ops.append(f"rms {r.choice([0, 1, 2, 3, 10])}")
                elif o == "ers":
                    ops.append(f"ers {b} {r.choice([1, 2, 4, 10])}")
                elif o == "img":
                    ops.append(f"img {s} {d}")
                elif o == "fil":
                    ops.append(f"fil {s} {d} {f32(r.choice([7.0, 255.0, 2.5]))}")
                elif o == "val":
                    ops.append(f"val {max(s, 0) if s < 900 else 0} {f32(9.0)}")
                elif o == "ign":
                    ops.append(f"ign {r.choice([0, 1])}")
                else:
                    ops.append(o)
            L.append(" ".join(["sgm", A, f32(lo), f32(hi), *ops]))
        return [Batch("fseg", "fseg", L, both=MEM_VOLUME + ",FS-579,FS-582")]

    # -- §39: the planes of least variance -----------------------------------------------------------

    def fpol(self) -> list[vol.Batch]:
        """§39: the plane's direction, median and median curve at single voxels, the labels of the ambiguous voxels, the
        labels by intensity, the masks, the islands, the strands' tests, on folded balls."""
        r = self.rng("fpol")
        L = []
        for _ in range(260):
            c = r.choice(
                ["plv", "plv", "pmd", "pmd", "pcv", "pcs", "isg", "msk", "ris", "pmw", "paq"]
            )
            e = self.cube(r, 1, 6) if r.random() < 0.15 else self.cube(r, 7, 14)
            s = self.folded(r, e)
            v, q = self.t1(r, s, r.choice([0.0, 2.0, 6.0])), self.labels(r, s)
            A, Q = bvol(e, v), bvol(e, q)
            w = r.choice([5, 5, 5, 3, 7, 9])
            if c == "plv":
                L.append(f"plv {A} {w} {self.pts(r, e, 8)}")
            elif c == "pmd":
                p = [f"{r.randrange(22)} " + " ".join(f32(x + r.choice([0.0, 0.25, -0.5, r.uniform(-1, 1)])) for x in (r.randrange(k) for k in e)) for _ in range(8)]  # fmt: skip
                L.append(f"pmd {A} {w} 8 {' '.join(p)}")
            elif c == "pcv":
                L.append(f"pcv {A} {Q} {w} {f32(r.choice([3.0, 3.0, 1.0, 5.5]))} {f32(98.0)} {f32(79.0)} {self.pts(r, e, 6)}")  # fmt: skip
            elif c == "pcs":
                L.append(f"pcs {A} {Q} {r.choice([5, 5, 3])} {f32(3.0)} {f32(r.choice([98.0, 90.5]))} {f32(79.0)}")  # fmt: skip
            elif c == "isg":
                t = r.choice([UCHAR, UCHAR, FLOAT, SHORT])
                if t == FLOAT:
                    v = [x + r.choice([0.0, 0.5]) if r.random() < 0.98 else float("nan") for x in v]
                m = r.choice(["null", "null", Q, bvol(e, q, SHORT)])
                L.append(f"isg {bvol(e, v, t)} {m} {f32(90.0)} {f32(125.0)} {f32(100.0)}")
            elif c == "msk":
                q = [
                    255.0 if x == 255 else 128.0 if x == 128 else float(r.choice([0, 1, 200]))
                    for x in q
                ]
                d = r.choice(["new", "self", "self", bvol(e, [6.0] * len(q))])
                L.append(f"msk {A} {bvol(e, q, self.ltype(r))} {d}")
            elif c == "ris":
                b = self.blobs(r, e, r.choice([0.1, 0.5, 0.9]))
                L.append(f"ris {bvol(e, b, self.ltype(r))} {r.choice([3, 3, 5, 1])} {r.choice([24, 24, 14, 5, 27])}")  # fmt: skip
            else:
                b = [1.0 if x == 255 or r.random() < 0.05 else 0.0 for x in q]
                if c == "paq" or r.random() < 0.5:  # a sheet with holes and its plane through it
                    b = self.sheet(e, e[1] / 2 - 0.5, 1.0, 0.0, 0.25, r)
                p = self.pts(r, e, 8).split()
                if c == "paq":
                    p = [p[0]] + [x for i in range(8) for x in (*p[1 + 3 * i : 4 + 3 * i], str(r.randrange(22)))]  # fmt: skip
                L.append(f"{c} {bvol(e, b)} {r.choice([5, 5, 3, 7])} {' '.join(p)}")
        return [Batch("fpol", "fpol", L, both=MEM_VOLUME + ",FS-1216,FS-1217,FS-1218")]

    @staticmethod
    def sheet(e: tuple[int, int, int], y0: float, thick: float, tilt: float, gap: float, r: random.Random) -> list[float]:  # fmt: skip
        """A sheet of white matter across the rows (its height tilted along the columns) with a stalk and holes."""
        out = []
        for x, y, z in grid(e):
            c = y0 + tilt * x
            on = abs(y - c) <= thick / 2 and 2 <= x < e[0] - 2 and 2 <= z < e[2] - 2
            stalk = y > c and abs(x - e[0] / 2) < 2 and abs(z - e[2] / 2) < 2 and y < e[1] - 2
            out.append(1.0 if (on and r.random() >= gap) or stalk else 0.0)
        return out

    def fthk(self) -> list[vol.Batch]:
        """§39: the thin strands thickened: sheets of one to four voxels, tilted, holed, with a stalk, in a T1 of grey or
        bright voxels around them."""
        r = self.rng("fthk")
        L = []
        for _ in range(70):
            e = (r.randint(10, 18), r.randint(10, 18), r.randint(10, 16))
            on = self.sheet(e, r.uniform(3, e[1] - 5), r.choice([0.9, 1.0, 1.5, 2.0, 3.0, 4.0]), r.choice([0, 0, 0.2, -0.3, 0.5]), r.choice([0, 0.02, 0.1]), r)  # fmt: skip
            t1 = [min(255, max(0, round(r.gauss(110 if x else r.choice([85, 85, 130]), 5)))) for x in on]  # fmt: skip
            m = [t if x else 0.0 for x, t in zip(on, t1, strict=True)]
            L.append(f"thk {bvol(e, t1)} {bvol(e, m)} {r.choice([4, 4, 4, 2, 6])} {r.choice([20, 20, 1, 3])} {f32(r.choice([125.0, 125.0, 100.0]))}")  # fmt: skip
        return [Batch("fthk", "fthk", L, both=MEM_VOLUME)]

    @staticmethod
    def frules1() -> list[vol.Batch]:
        """Fixed cases of §9, §14, §20, §22 and §39: kernels at their rounding's edges; a kernel of even length and one
        longer than the volume; labels of odd values and equal or empty classes; the segments' merges, orders, table growth
        and 16-bit order of voxels; windows of even, large and negative width; curves of
        more than 200 positions; planes of constant volumes; strands of each thickness."""
        L = []
        nan = float("nan")
        # §9: 8 sigma around whole and half numbers, the cut lengths, a sigma of 0 and below
        for v in (0.0, 0.05, 0.0624, 0.0625, 0.0626, 0.1875, 0.3125, 0.4375, 0.5, 0.5625, 1.0, 2.0, 5.1, -1.0, -0.05, 1e-30, nan):  # fmt: skip
            for n in (-1, 0, 1, 2, 4, 7, 8, 50):
                L.append(f"g1d {f32(v)} {n}")
        ramp = [float(v) for v in range(24)]
        for t in (UCHAR, INT, FLOAT, SHORT, USHRT, LONG):
            for ax in (0, 1, 2):
                for k in ([0.25, 0.5, 0.25], [0.5, 0.5], [1.0, 0.0, 0.0], [0.1] * 11):
                    L.append(
                        f"cv1 {bvol((4, 3, 2), ramp, t)} new {len(k)} {' '.join(map(f32, k))} {ax} 0 0"
                    )
        for t in (UCHAR, SHORT, INT, FLOAT):
            half = bvol((4, 3, 2), [v + 0.5 if t == FLOAT else v for v in ramp], t)
            for d in ("new", "self"):
                for sg in (0.5, 1.0, 2.0):
                    L.append(f"cvg {half} {d} g {f32(sg)} -1")
        # §14: one white voxel among others and the reverse; values equal to the two limits; equal probabilities
        for a, b in ((255, 1), (1, 255), (255, 128), (128, 1), (0, 255), (1, 1), (255, 255)):
            q = [float(a)] * 125
            q[62] = float(b)
            v = [float(80 + i % 41) for i in range(125)]
            L.append(f"+gdiag=40 mbv {bvol((5, 5, 5), q)} new")
            L.append(f"bcv {bvol((5, 5, 5), v)} {bvol((5, 5, 5), q)} 5 2 2 2")
            L.append(
                f"rcl {bvol((5, 5, 5), v)} {bvol((5, 5, 5), q)} other {f32(80.0)} {f32(120.0)} 5"
            )
            L.append(f"ccs {bvol((5, 5, 5), v)} {bvol((5, 5, 5), q)} {f32(80.0)} {f32(120.0)}")
        q = [255.0 if i % 5 < 2 else 1.0 for i in range(125)]
        for v in (
            [100.0] * 125,
            [110.0 if x == 255 else 70.0 for x in q],
            [90.0 + (i % 3) for i in range(125)],
        ):
            for w in (1, 2, 3, 5, 9):
                L.append(f"bcv {bvol((5, 5, 5), v)} {bvol((5, 5, 5), q)} {w} 2 2 2")
            L.append(
                f"rcl {bvol((5, 5, 5), v)} {bvol((5, 5, 5), q)} other {f32(60.0)} {f32(120.0)} 5"
            )
        for v in (nan, float("inf"), 3e9, -5.0):
            f = [v if i in (0, 62, 63) else 80.0 + i % 30 for i in range(125)]
            L.append(f"bcv {bvol((5, 5, 5), f, FLOAT)} {bvol((5, 5, 5), q)} 5 2 2 2")
            L.append(
                f"rcl {bvol((5, 5, 5), f, FLOAT)} {bvol((5, 5, 5), q)} other {f32(80.0)} {f32(120.0)} 5"
            )
            L.append(
                f"ccs {bvol((5, 5, 5), f, FLOAT)} {bvol((5, 5, 5), q)} {f32(80.0)} {f32(120.0)}"
            )
        # §20: two flat classes, their thresholds between them; one voxel a class; no class at all
        seg = [0.0] * 343
        for x, y, z in grid((7, 7, 7)):
            if 0 < x < 6 and 0 < y < 6 and 0 < z < 6:
                seg[x + 7 * (y + 7 * z)] = 2.0 if x < 3 else 3.0
        for a, b in ((110.0, 70.0), (70.0, 110.0), (100.0, 100.0), (110.5, 70.25)):
            v = [
                a + (i % 7) if s == 2 else b + (i % 5) if s == 3 else 5.0 for i, s in enumerate(seg)
            ]
            for n in (1, 2, 10):
                L.append(f"rwc {bvol((7, 7, 7), v, FLOAT)} {bvol((7, 7, 7), seg, INT)} {n} new")
            for qw, qc in ((0.1, 0.1), (0.5, 2.0), (1.0, 1.0)):
                L.append(
                    f"amb {bvol((7, 7, 7), v, FLOAT)} {bvol((7, 7, 7), seg, INT)} same {f64(qw)} {f64(qc)} 1 1"
                )
            L.append(f"css {bvol((7, 7, 7), v, FLOAT)} {bvol((7, 7, 7), seg, INT)}")
        one = [0.0] * 343
        one[171], one[172] = 41.0, 42.0
        for s in (one, [0.0] * 343, [2.0 if x else 0.0 for x in one]):
            for c in ("rwc", "amb", "css"):
                tail = {"rwc": " 3 new", "amb": f" same {f64(0.5)} {f64(0.5)} 1 1", "css": ""}[c]
                L.append(f"{c} {bvol((7, 7, 7), [50.0 + i % 9 for i in range(343)], FLOAT)} {bvol((7, 7, 7), s, INT)}{tail}")  # fmt: skip
        # §22: a U, a comb and a ring (labels that meet late), a checkerboard past the table's 8,000 slots
        shapes = {
            "u": lambda x, y, z: y == 5 or x in (1, 4),
            "comb": lambda x, y, z: z == 3 or (x % 2 == 0 and y % 2 == 0),
            "ring": lambda x, y, z: x in (0, 6) or y in (0, 6),
            "rows": lambda x, y, z: x == 3 or y % 2 == 0,
            "all": lambda x, y, z: True,
            "none": lambda x, y, z: False,
        }
        for f in shapes.values():
            for flip in (False, True):
                v = [1.0 if f(*((6 - x, 6 - y, 6 - z) if flip else (x, y, z))) else 0.0 for x, y, z in grid((7, 7, 7))]  # fmt: skip
                A = bvol((7, 7, 7), v)
                L.append(f"sgm {A} {f32(1.0)} {f32(255.0)}")
                L.append(
                    f"sgm {A} {f32(0.0)} {f32(0.0)} max mxn ign 0 max clr max rms 5 put dil self"
                )
                L.append(f"sgm {A} {f32(1.0)} {f32(1.0)} dth {bvol((7, 7, 7), [200.0] * 343)} {bvol((7, 7, 7), [float(i % 250) for i in range(343)])} 10 100")  # fmt: skip
        n = 26
        chk = [float((x + y + z) % 2) for x, y, z in grid((n, n, n))]
        L.append(f"@60 sgm {bvol((n, n, n), chk)} {f32(1.0)} {f32(1.0)} max mxn rms 2")
        # §39
        flat = bvol((9, 9, 9), [100.0] * 729)
        r = random.Random("frules1")
        noisy = bvol((9, 9, 9), [float(r.randint(60, 130)) for _ in range(729)])
        lab = bvol((9, 9, 9), [128.0] * 729)
        for A in (flat, noisy):
            for w in (-3, 0, 1, 2, 3, 4, 5, 15):
                L.append(f"plv {A} {w} 3 4 4 4 0 0 0 8 4 1")
                L.append(f"pmw {A} {w} 2 4 4 4 0 8 0")
                L.append(f"paq {A} {w} 2 4 4 4 0 4 4 4 17")
            for w in (1, 2, 3, 4, 5, 7, 15, 17):
                L.append(f"pmd {A} {w} 3 0 {' '.join([f32(4.0)] * 3)} 5 {f32(4.5)} {f32(3.25)} {f32(4.0)} 21 {f32(0.0)} {f32(8.0)} {f32(8.5)}")  # fmt: skip
            for ln in (0.0, 0.25, 1.0, 3.0, 24.75, 25.0, 30.0):
                for hi, lo in ((98.0, 79.0), (79.0, 98.0), (100.0, 100.0)):
                    L.append(f"pcv {A} {lab} 5 {f32(ln)} {f32(hi)} {f32(lo)} 2 4 4 4 1 7 4")
        for y0, th in (
            (6, 0.9),
            (6, 1.0),
            (6.5, 2.0),
            (6, 3.0),
            (6.5, 4.0),
            (6, 5.0),
            (0.5, 1.0),
            (12, 0.9),
        ):
            e = (14, 14, 12)
            on = Gen.sheet(e, y0, th, 0.0, 0.0, r)
            for t in (80.0, 124.0, 125.0, 130.0):
                L.append(f"thk {bvol(e, [110.0 if x else t for x in on])} {bvol(e, [110.0 * x for x in on])} 4 20 {f32(125.0)}")  # fmt: skip
        return [Batch("frules1", "frules1", L, both=SEGMENT)]


#: What a line may differ in, in both modes, in the fixed cases: the groups' own defects together
SEGMENT = MEM_VOLUME + ",FS-546,FS-548,FS-549,FS-550,FS-559,FS-560,FS-573,FS-575,FS-579,FS-582,FS-1216,FS-1217,FS-1218,FS-1231"  # fmt: skip

#: The groups, in the order of the spec's plans
GROUPS = ["fgau", "fbdr", "fnpr", "fseg", "fpol", "fthk", "frules1"]


def main() -> int:
    vol.GROUPS, vol.Gen, vol.Runner = GROUPS, Gen, Runner
    vol.LICENCE_COMMANDS = vol.LICENCE_COMMANDS | LICENCE
    vol.__doc__ = __doc__
    return vol.main()


if __name__ == "__main__":
    sys.exit(main())
