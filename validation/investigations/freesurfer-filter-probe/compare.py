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
import re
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


def thick_w(ext: tuple[int, int, int], t: int, thick: float) -> str:
    """fixed_w's header with this slice thickness."""
    w = fixed_w(*ext, t).split(" ")
    w[34] = f32(thick)
    return " ".join(w)


def grid(ext: tuple[int, int, int]):
    return ((x, y, z) for z in range(ext[2]) for y in range(ext[1]) for x in range(ext[0]))


#: Why ``mxs``'s runs are never cached
HEAP_NEVER = "MRImaxsegment prints the process's memory use"
HEAP = re.compile(rb"heap usage = \d+ Kbytes")


def masked(line: bytes) -> bytes:
    """A result line with the process's memory use, which changes from run to run, masked (``mxs``)."""
    head, bar, streams = line.rpartition(b" | ")
    if b" " not in streams:
        return line
    texts = [
        bytes.fromhex(x[1:].decode()) if x.startswith(b"x") else x for x in streams.split(b" ", 1)
    ]
    if HEAP.search(texts[0]) is None:
        return line
    texts[0] = HEAP.sub(b"heap usage = <n> Kbytes", texts[0])
    return head + bar + b" ".join(b"x" + t.hex().encode() for t in texts)


def parse(out: bytes) -> list[bytes]:
    return [masked(x) for x in vol.parse(out)]


class Runner(vol.Runner):
    """The fs.volume loop's runner without address-space randomization, the batch named relatively."""

    def argv(self, prog: Path, path: Path) -> list[str]:
        return ["setarch", "-R", str(prog), "batch", os.path.relpath(path, self.work)]

    def probe_runs(self, b: vol.Batch, path: Path) -> tuple[list[bytes], list[bool]]:
        vol.licence_guard(b)
        env, name = dict(vol.BASE_ENV, **b.env), "freesurfer-filter-probe"
        argv = self.argv(self.probe, path)
        plain = parse(self._run(argv, env, b.never, name))
        others = [parse(self._run(argv, dict(env, MALLOC_PERTURB_="0"), b.never, name))]
        for mode, fill in vol.GUARDS if b.guards else ():
            genv = dict(env, LD_PRELOAD=str(self.guard), MALLOC_GUARD_=mode, MALLOC_PERTURB_=fill)
            others.append(parse(self._run(argv, genv, b.never, name)))
        return plain, [any(o[i] != plain[i] for o in others) for i in range(len(plain))]

    def candidate_run(self, cand: Path, b: vol.Batch, path: Path, mode: str) -> list[bytes]:
        vol.licence_guard(b)
        env = dict(vol.BASE_ENV, **b.env, LARMORX_UPSTREAM_DEFECTS=mode)
        p = subprocess.run(
            self.argv(cand, path), env=env, cwd=self.work, capture_output=True, timeout=7200, check=False
        )  # fmt: skip
        return parse(p.stdout)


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

    def fmxs(self) -> list[vol.Batch]:
        """§22: MRImaxsegment of random blobs of every type (values truncated toward zero), then operations."""
        r = self.rng("fmxs")
        L = []
        for _ in range(120):
            e = self.cube(r, 1, 9)
            t = r.choice([UCHAR, UCHAR, FLOAT, FLOAT, INT, SHORT])
            v = self.blobs(r, e, r.choice([0.05, 0.2, 0.35, 0.6]))
            if t == FLOAT:
                v = [x + r.choice([0.0, 0.0, 0.4, -0.6, 0.999]) for x in v]
                if r.random() < 0.1:
                    v[r.randrange(len(v))] = r.choice([float("nan"), float("inf"), -3e9])
            lo, hi = r.choice([(1.0, 255.0), (1.0, 255.0), (5.0, 200.0), (0.0, 0.0), (0.5, 1.5), (3.0, 1.0)])  # fmt: skip
            ops = [r.choice(["max", "mxn", "put", "rms 2", "ers self 4", "cmp"]) for _ in range(r.choice([0, 0, 1, 2]))]  # fmt: skip
            L.append(" ".join(["mxs", bvol(e, v, t), f32(lo), f32(hi), *ops]))
        return [
            Batch("fmxs", "fmxs", L, both=MEM_VOLUME + ",FS-17,FS-579,FS-582", never=HEAP_NEVER)
        ]

    # -- §19: the volume clusters --------------------------------------------------------------------

    def signed(self, r: random.Random, e: tuple[int, int, int], t: int) -> list[float]:
        """Blobs with values of both signs and many ties, non-finite ones now and then."""
        v = [x * r.choice([1, 1, -1]) / r.choice([1, 1, 50]) if x else 0.0 for x in self.blobs(r, e, r.choice([0.1, 0.3, 0.6]))]  # fmt: skip
        if t == FLOAT and r.random() < 0.15:
            v[r.randrange(len(v))] = r.choice([float("nan"), float("inf"), float("-inf")])
        return [max(0.0, x) for x in v] if t in (UCHAR, USHRT) else v

    def fclu(self) -> list[vol.Batch]:
        """§19: clusters of one frame by threshold, sign, mask, size and neighbours; pruned; written into a volume."""
        r = self.rng("fclu")
        L = []
        for _ in range(240):
            e = self.cube(r, 1, 8)
            n = e[0] * e[1] * e[2]
            t = r.choice([FLOAT, FLOAT, FLOAT, UCHAR, INT, SHORT])
            nf = r.choice([1, 1, 2])
            head = self.rvol(r, shape=f"{e[0]} {e[1]} {e[2]} {t} {nf} 0", ct=0.0) if r.random() < 0.3 else None  # fmt: skip
            v = [x for _ in range(nf) for x in self.signed(r, e, t)]
            mask = "null" if r.random() < 0.6 else bvol(e, [r.choice([0.0, 1.0, 1.0, 1.0, 0.7, -1.0]) for _ in range(n)], FLOAT)  # fmt: skip
            lo = r.choice([0.5, 1.0, 2.0, 5.0, 100.0, 0.0])
            hi = r.choice([0.0, 0.0, 0.0, -1.0, 150.0, lo])
            ops = []
            turn = [r.choice([1.0, -2.0, 0.5]) if i % 5 == 0 else r.choice([0.0, 0.0, 0.25]) for i in range(12)]  # fmt: skip
            X = "null" if r.random() < 0.5 else "m " + " ".join(f32(x) for x in [*turn, 0.0, 0.0, 0.0, 1.0])  # fmt: skip
            for _ in range(r.choice([0, 0, 1, 2])):
                o = r.choice(["pds", "psz", "vol", "vol"] if X != "null" else ["psz", "vol", "vol"])
                if o == "pds":
                    ops.append(f"pds {f32(r.choice([0.0, 1.0, 2.5, 6.0, 100.0]))}")
                elif o == "psz":
                    ops.append(
                        f"psz {f32(r.choice([1.0, 0.5]))} {f32(r.choice([0.0, 1.0, 2.0, 10.0]))}"
                    )
                else:
                    b = r.choice(["self", "self", bvol(e, [0.0] * n * 2, UCHAR, f=2)])
                    ops.append(f"vol {b} 0 {r.choice([0, 0, 1])}")
            L.append(" ".join(["clu", bvol(e, v, t, f=nf, head=head), mask, str(r.randrange(nf)), f32(lo), f32(hi),
                               str(r.choice([1, 1, 0, -1, 2])), f32(r.choice([0.0, 0.0, 1.0, 3.0, 8.0])), str(r.choice([0, 0, 1])), X, *ops]))  # fmt: skip
        return [Batch("fclu", "fclu", L, both=CLUSTERS)]

    def fisl(self) -> list[vol.Batch]:
        """§19: islands and holes removed from masks, into a new volume, in place or into a given one."""
        r = self.rng("fisl")
        L = []
        for _ in range(240):
            e = self.cube(r, 1, 9)
            t = r.choice([UCHAR, UCHAR, INT, FLOAT, SHORT])
            one = r.choice([1.0, 1.0, 255.0, 3.0])
            p = r.choice([0.2, 0.4, 0.7, 0.9])
            v = [one if r.random() < p else 0.0 for _ in range(e[0] * e[1] * e[2])]
            if r.random() < 0.3:
                v = self.signed(r, e, t)
            d = r.choice(["new", "new", "self", bvol(e, [4.0] * len(v), r.choice([UCHAR, FLOAT])), bvol((e[0] + 1, e[1], e[2]), [0.0] * (len(v) + e[1] * e[2]))])  # fmt: skip
            th, k = r.choice([0.5, one - 0.5, 0.0, 1.0]), r.choice([1, 1, 1, 2, 3, 100, -1])
            A = bvol(e, v, t)
            if r.random() < 0.5:
                L.append(f"isl {A} {f64(th)} {k} {d}")
            else:
                L.append(f"hol {A} {f64(th)} {k} {f64(r.choice([one, 1.0, 7.5]))} {d}")
        return [Batch("fisl", "fisl", L, both=CLUSTERS)]

    @staticmethod
    def frules4() -> list[vol.Batch]:
        """Fixed cases of §19 and of §22's largest segment: the range test, ties of size and of value, the orders of the
        members, every sign, masks about the truncation's edges, nothing in range, no cluster kept; islands and holes of
        one shape by every count; a table of more than 8,800 segments, with small ones removed on the way."""
        L = []
        nan, inf = float("nan"), float("inf")
        values = " ".join(
            f32(x) for x in (-3.0, -2.0, -1.0, 0.0, -0.0, 1.0, 1.5, 2.0, 3.0, nan, inf, -inf)
        )
        for sign in (1, 0, -1, 2, -2):
            for lo, hi in ((1.0, 0.0), (1.0, 2.0), (0.0, 0.0), (2.0, 1.0), (nan, 0.0), (1.0, nan), (-2.0, 0.0)):  # fmt: skip
                L.append(f"cvr {f32(lo)} {f32(hi)} {sign} {values}")
        e = (7, 6, 5)

        def shape(
            cells: dict[tuple[int, int, int], float], ext: tuple[int, int, int] = e
        ) -> list[float]:
            return [cells.get(q, 0.0) for q in grid(ext)]

        two = shape({(1, 1, 1): 3.0, (2, 1, 1): 5.0, (4, 4, 3): 5.0, (5, 4, 3): -5.0, (3, 2, 2): 2.0, (0, 5, 4): 9.0, (6, 0, 0): 9.0})  # fmt: skip
        one = "m " + " ".join(f32(1.0 if i % 5 == 0 else 0.0) for i in range(16))
        for sign in (1, 0, -1, 2):
            for diag in (0, 1):
                for least in (0.0, 1.5, 2.0, 2.5):
                    L.append(f"clu {bvol(e, two, FLOAT)} null 0 {f32(1.0)} {f32(0.0)} {sign} {f32(least)} {diag} {one} vol self 0 0 vol self 0 1 pds {f32(4.0)}")  # fmt: skip
        L.append(f"clu {bvol(e, two, FLOAT)} null 0 {f32(50.0)} {f32(0.0)} 1 {f32(0.0)} 0 null")
        L.append(
            f"clu {bvol(e, two, FLOAT)} null 0 {f32(1.0)} {f32(0.0)} 1 {f32(99.0)} 0 null vol self 0 0"
        )
        L.append(
            f"clu {bvol(e, [2.0] * 210, FLOAT)} null 0 {f32(1.0)} {f32(0.0)} 1 {f32(0.0)} 0 null"
        )
        for m in (0.0, 0.5, 0.999, 1.0, -0.999, -1.0, nan):
            L.append(f"clu {bvol(e, [2.0] * 210, FLOAT)} {bvol(e, [m] * 210, FLOAT)} 0 {f32(1.0)} {f32(0.0)} 1 {f32(0.0)} 0 null")  # fmt: skip
        ball = [1.0 if 2 <= (x - 3) ** 2 + (y - 3) ** 2 + (z - 3) ** 2 <= 9 else 0.0 for x, y, z in grid((7, 7, 7))]  # fmt: skip
        ball[0] = ball[6] = 1.0
        for t in (UCHAR, INT, FLOAT, SHORT):
            for k in (0, 1, 2, 3, -1):
                for d in ("new", "self"):
                    L.append(f"isl {bvol((7, 7, 7), ball, t)} {f64(0.5)} {k} {d}")
                    L.append(f"hol {bvol((7, 7, 7), ball, t)} {f64(0.5)} {k} {f64(1.0)} {d}")
        for v in (0.0, 1.0):
            L.append(f"isl {bvol((3, 3, 3), [v] * 27)} {f64(0.5)} 1 new")
            L.append(f"hol {bvol((3, 3, 3), [v] * 27)} {f64(0.5)} 1 {f64(1.0)} new")
        A, clusters, L = bvol((7, 7, 7), ball, FLOAT), L, []
        for ops in ("", "max mxn", "rms 2", "ers self 2", "put cmp"):
            L.append(f"mxs {A} {f32(1.0)} {f32(255.0)} {ops}".rstrip())
        n = 27
        chk = [1.0 if (x + y + z) % 2 == 0 else 0.0 for x, y, z in grid((n, n, n))]
        L.append(f"@60 mxs {bvol((n, n, n), chk)} {f32(1.0)} {f32(1.0)} max mxn")
        big = [1.0 if (x + y + z) % 2 == 0 or z > 20 else 0.0 for x, y, z in grid((n, n, n))]
        L.append(f"@60 mxs {bvol((n, n, n), big)} {f32(1.0)} {f32(1.0)} max mxn")
        L.append(f"@60 mxs {bvol((n, n, n), big[::-1])} {f32(1.0)} {f32(1.0)} max mxn")
        return [
            Batch("frules4", "frules4", clusters, both=CLUSTERS),
            Batch("frules4", "frules4m", L, both=CLUSTERS, never=HEAP_NEVER),
        ]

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

    # -- §2 to §6: the distance maps -----------------------------------------------------------------

    def fmap(self) -> list[vol.Batch]:
        """§2 to §6: distances to a label's border in volumes of 1 to 12 voxels a side: blobs, folded balls, one voxel, none;
        every mode, limits of any size, masks, given destinations."""
        r = self.rng("fmap")
        L = []
        for _ in range(260):
            e = self.cube(r, 1, 5) if r.random() < 0.2 else self.cube(r, 3, 12)
            k = r.random()
            v = [1.0 if q < 0 else 0.0 for q in self.folded(r, e, r.uniform(0.2, 0.9), 1.2)] if k < 0.5 else [min(x, 1.0) for x in self.blobs(r, e, r.choice([0.02, 0.1, 0.5]))]  # fmt: skip
            lab = r.choice([1, 1, 1, 0, 2])
            if r.random() < 0.3:
                v = [x * 110 if r.random() < 0.9 else 7.0 for x in v]
                lab = r.choice([110, 110, 7])
            t = r.choice([UCHAR, UCHAR, FLOAT, INT, SHORT])
            head = self.rvol(r, shape=f"{e[0]} {e[1]} {e[2]} {t} 1 0", special=0.0, ct=0.0) if r.random() < 0.3 else None  # fmt: skip
            m = "null"
            if r.random() < 0.3:
                m = bvol(e, [float(r.random() < 0.8) for _ in v], r.choice([UCHAR, FLOAT]))
            mx = f32(r.choice([1.0, 2.5, 5.0, 99.0, 1000.0, 0.0, -1.0]))
            c = r.choice(["dtr", "dtr", "dtr", "edm"])
            d = "new" if r.random() < 0.8 else bvol(e, [3.0] * len(v), FLOAT)
            L.append(
                f"{c} {bvol(e, v, t, head=head)} {d} {lab} {mx} {r.choice([1, 1, 2, 3, 4])} {m}"
            )
        return [Batch("fmap", "fmap", L, both=MEM_VOLUME + ",FS-539,FS-540,FS-541,FS-551")]

    # -- §10, §11, §13: smoothing, window statistics, derivatives ----------------------------------------

    def fsmo(self) -> list[vol.Batch]:
        """§10, §11 and §13: the matrix smoothing by one deviation or three, the window means and deviations, the Sobel
        derivatives, on volumes of every type and 1 to 3 frames."""
        r = self.rng("fsmo")
        L = []
        sd = (0.0, 0.3, 0.5, 1.0, 1.27, 2.0, 5.0, 20.0)
        for _ in range(260):
            sh = self.vshape(r, types=vol.NUMERIC, ext=(1, 9), frames=(1, 3))
            v = sh.split()
            A = self.rvol(r, shape=sh, ct=0.0)
            if r.random() < 0.5:  # ordinary intensities
                e = self.cube(r, 3, 10)
                A = bvol(e, self.t1(r, self.folded(r, e)), r.choice([UCHAR, FLOAT]))
                v = [*map(str, e), A.split()[5], "1"]
            c = r.choice(["gsm", "gsm", "gsn", "mea", "std", "sob", "sob"])
            same = " ".join([*v[:3], str(FLOAT), v[4], "0"])
            d = r.choice(["new", "new", "self", self.rvol(r, shape=same, ct=0.0)])
            if c == "gsm":
                L.append(f"gsm {A} {d} {f64(r.choice(sd))} {r.choice([1, 1, 1, 1, 0])}")
            elif c == "gsn":
                L.append(f"gsn {A} {d} {' '.join(f64(r.choice(sd)) for _ in range(3))}")
            elif c == "mea":
                L.append(f"mea {A} {'new' if d == 'self' else d} {r.choice([1, 3, 5, 7])}")
            elif c == "std":
                L.append(f"std {A} {'new' if d == 'self' else d} {self.rvol(r, shape=same, ct=0.0)} {r.choice([3, 5, 7])}")  # fmt: skip
            else:
                g = r.choice(["null", self.rvol(r, shape=" ".join([*v[:3], "3 3 0"]), ct=0.0)])
                m = r.choice(["null", self.rvol(r, shape=" ".join([*v[:3], r.choice(["3", "3", "0"]), "1 0"]), ct=0.0)])  # fmt: skip
                L.append(f"sob {A} {g} {m}")
        return [Batch("fsmo", "fsmo", L, both=MEM_VOLUME + ",FS-551,FS-555,FS-549")]

    # -- §24: the Voronoi diagram and the soap bubble ---------------------------------------------------

    def fvor(self) -> list[vol.Batch]:
        """§24: the diagram of a few control points or many, and the soap bubble over it, of every type; in place and into
        given volumes."""
        r = self.rng("fvor")
        L = []
        for _ in range(240):
            e = self.cube(r, 1, 11)
            n = e[0] * e[1] * e[2]
            t = r.choice([FLOAT, FLOAT, FLOAT, UCHAR, SHORT, INT])
            f = r.choice([1, 1, 1, 2]) if t == FLOAT else 1
            v = [float(r.randint(0, 200)) + (r.randrange(4) / 4 if t == FLOAT else 0) for _ in range(n * f)]  # fmt: skip
            p = r.choice([0.0, 0.01, 0.05, 0.3, 1.0])
            k = [float(r.choice([1, 1, 1, 1, 2, 3])) if r.random() < p else 0.0 for _ in range(n)]
            if p and not any(k):
                k[r.randrange(n)] = 1.0
            A, K = bvol(e, v, t, f), bvol(e, k, r.choice([UCHAR, UCHAR, UCHAR, INT]))
            d = r.choice(["new", "new", bvol(e, [5.0] * (n * f), t, f)])
            if t == SHORT and d == "new":
                d = bvol(e, [5.0] * n, t)
            if r.random() < 0.5:
                L.append(f"vor {A} {K} {d}")
            else:
                K = bvol(e, k)
                L.append(f"sbb {A} {K} {r.choice([d, 'self', 'self'])} {r.choice([0, 1, 2, 5, 25])} {f32(r.choice([-1.0, 0.01, 0.5, 5.0]))}")  # fmt: skip
        return [Batch("fvor", "fvor", L, both=MEM_VOLUME + ",FS-583,FS-586")]

    # -- §26, §28, §30: the intensity normalisation -----------------------------------------------------

    def head(self, r: random.Random, lo: int = 22, hi: int = 34) -> tuple[tuple[int, int, int], list[float], list[float]]:  # fmt: skip
        """A head with enough white matter for the control points' windows, darkened across it; its shape numbers."""
        e = self.cube(r, lo, hi)
        s = self.folded(r, e, r.uniform(0.6, 0.8), r.uniform(0.85, 1.0))
        v = self.t1(r, s, r.choice([1.0, 2.0, 3.0]), r.choice([100.0, 110.0, 118.0]), r.choice([70.0, 80.0]))  # fmt: skip
        a = r.choice([0.0, 0.05, 0.15])
        return e, [float(round(min(255.0, x * (1 + a * (y / e[1] - 0.5))))) for x, (_, y, _z) in zip(v, grid(e), strict=True)], s  # fmt: skip

    @staticmethod
    def pair(r: random.Random, sd: float) -> tuple[tuple[int, int, int], list[float]]:
        """Two bright, even blocks of 32 voxels a side in a dark, uneven surrounding: more than 20,000 voxels of high
        signal over spread, in two segments."""
        e = (72, 36, 35)
        m = (r.choice([108.0, 112.0]), r.choice([104.0, 115.0]))
        out = []
        for x, y, z in grid(e):
            i = 0 if 2 <= x < 34 else 1 if 38 <= x < 70 else -1
            on = i >= 0 and 2 <= y < 34 and 1 <= z < 33
            out.append(float(max(0, round(r.gauss(m[i], sd) if on else r.gauss(20.0, 9.0)))))
        return e, out

    def cps(self, r: random.Random, e: tuple[int, int, int], s: list[float]) -> str:
        """Control points: none, or a label of a few, mostly in the white matter, some outside the volume."""
        if r.random() < 0.6:
            return "none"
        w = [p for p, q in zip(grid(e), s, strict=True) if q < 0] or [(0, 0, 0)]
        p = [r.choice(w) if r.random() < 0.85 else tuple(r.choice([-1, x, x // 2]) for x in e) for _ in range(r.choice([0, 1, 3, 8]))]  # fmt: skip
        return " ".join(["l", str(len(p)), *(f32(c + r.choice([0.0, 0.4])) for q in p for c in q)])

    def fnm1(self) -> list[vol.Batch]:
        """§26: the windows, the gentle control points, the file's points, the bias image, the gentle normalisation, the
        bias correction, on heads of 22 to 34 voxels a side and small volumes."""
        r = self.rng("fnm1")
        L = []
        for _ in range(150):
            c = r.choice(["nin", "gcp", "gcp", "afc", "bbi", "bbi", "n3g", "n3g", "abc", "abc"])
            e, v, s = self.head(r, *((6, 12) if c in ("afc", "bbi", "abc") else (22, 30)))
            t = r.choice([UCHAR, UCHAR, FLOAT])
            A = bvol(e, v, t)
            ctl = [float(q < -0.3 and r.random() < 0.6) for q in s]
            nk = bvol(e, [float(r.random() < 0.1) for _ in s]) if r.random() < 0.2 else "null"
            if c == "nin":
                L.append(f"nin {A} {r.choice([0, 0, 14, 5])} {r.choice([0, 0, 9, 4])} {r.choice([0, 0, 10, 7])} {r.choice([0, 110, 100])} {f32(r.choice([0.0, 2.0, 1.0]))}")  # fmt: skip
            elif c == "gcp":
                k = bvol(e, ctl) if r.random() < 0.3 else "null"
                L.append(f"gcp {A} {self.cps(r, e, s)} {f32(110.0)} {f32(r.choice([25.0, 10.0, 12.5]))} {f32(r.choice([5.0, 10.0]))} {k} {nk}")  # fmt: skip
            elif c == "afc":
                L.append(f"afc {bvol(e, ctl)} {r.choice(['null', A])} {self.cps(r, e, s)} {r.choice([255, 1, 300])} {r.choice([1, 2])}")  # fmt: skip
            elif c == "bbi":
                L.append(f"bbi {A} {bvol(e, ctl if any(ctl) else [1.0, *ctl[1:]])} {f32(r.choice([8.0, 1.0, 2.0, 0.0]))}")  # fmt: skip
            elif c == "n3g":
                b = bvol(e, [x * 0.9 + 5 for x in v], FLOAT) if r.random() < 0.3 else "null"
                d = r.choice(["new", "self", bvol(e, [0.0] * len(v), r.choice([UCHAR, FLOAT]))])
                p = self.cps(r, e, s)
                L.append(f"n3g {A} {b} {p} {f32(110.0)} {d} {f32(r.choice([25.0, 12.5]))} {f32(5.0)} {int(p != 'none' and r.random() < 0.3)} {f32(8.0)} {nk}")  # fmt: skip
            else:
                b = bvol(e, [r.choice([100.0, 90.5, 0.0, 110.0]) if r.random() < 0.1 else 95.0 + x / 16 for x in v], FLOAT)  # fmt: skip
                L.append(f"abc {A} {b} {r.choice(['new', 'self', 'other'])} {f32(110.0)}")
        return [
            Batch(
                "fnm1",
                "fnm1",
                L,
                both=MEM_VOLUME + ",FS-587,FS-588,FS-589,FS-591,FS-593,FS-595,FS-596",
            )
        ]

    def fnm2(self) -> list[vol.Batch]:
        """§28 and §30: the control-point search with its histogram steps, the three-dimensional and one-dimensional
        normalisations, the high-signal search and normalisation, on heads of 22 to 34 voxels a side."""
        r = self.rng("fnm2")
        L = []
        for _ in range(90):
            c = r.choice(["fcp", "fcp", "n3d", "n3d", "n3d", "nrm", "hsc", "hsl"])
            e, v, s = self.head(r)
            if c in ("hsc", "hsl"):
                e, v = self.pair(r, r.choice([1.5, 2.0, 3.0]))
            t = r.choice([UCHAR, UCHAR, FLOAT])
            A = bvol(e, v, t, head=thick_w(e, t, r.choice([1.0, 1.0, 1.0, 2.0])))
            nk = (
                bvol(e, [float(r.random() < 0.1) for _ in s])
                if r.random() < 0.15 and len(s) == len(v)
                else "null"
            )
            hi, lo = f32(r.choice([25.0, 10.0, 15.0])), f32(r.choice([10.0, 15.0, 5.0]))
            if c == "fcp":
                L.append(
                    f"fcp {A} {self.cps(r, e, s)} {f32(110.0)} {hi} {lo} null {r.choice([0, 1, 2, 2])} 0 {nk}"
                )
            elif c == "n3d":
                p = self.cps(r, e, s)
                d = r.choice(["new", "self", bvol(e, [0.0] * len(v), r.choice([UCHAR, FLOAT]))])
                L.append(f"n3d {A} orig {p} {f32(110.0)} {d} {hi} {lo} {int(p != 'none' and r.random() < 0.2)} {r.choice([0, 1])} {f32(r.choice([8.0, 4.0]))} 0 {nk}")  # fmt: skip
            elif c == "nrm":
                L.append(f"nrm {A} {r.choice(['new', 'self'])} 0 0 0 0 {f32(0.0)}")
            elif c == "hsc":
                L.append(f"hsc {A} null")
            else:
                L.append(f"hsl {A} {r.choice(['new', 'self'])} {f32(8.0)} {f32(110.0)}")
        return [
            Batch(
                "fnm2",
                "fnm2",
                L,
                both=MEM_VOLUME
                + ",FS-588,FS-589,FS-591,FS-595,FS-596,FS-597,FS-598,FS-600,FS-601,FS-602,FS-603",
            )
        ]

    # -- §15: the connected components --------------------------------------------------------------

    def fcmp(self) -> list[vol.Batch]:
        """§15: holes filled, the largest component by faces and by faces and edges, of blobs, folded balls with bubbles and
        fixed shapes, of every type."""
        r = self.rng("fcmp")
        L = []
        for _ in range(260):
            e = self.cube(r, 1, 6) if r.random() < 0.3 else self.cube(r, 5, 13)
            if r.random() < 0.5:
                v = self.blobs(r, e, r.choice([0.05, 0.2, 0.35, 0.6, 0.85]))
            else:
                s = self.folded(r, e, r.uniform(0.3, 0.9), 1.0)
                v = [255.0 if q < 0 and r.random() > 0.08 else 0.0 for q in s]
            t = r.choice([UCHAR, UCHAR, UCHAR, INT, SHORT, FLOAT])
            if t == FLOAT:
                v = [
                    r.choice([x, x, x / 2, 0.25]) if x else r.choice([0.0, 0.0, 0.0, -0.0, -3.0])
                    for x in v
                ]
            f = 2 if r.random() < 0.05 else 1
            L.append(f"{r.choice(['rmh', 'lc6', 'l18', 'l18'])} {bvol(e, v * f, t, f)}")
        e = (5, 4, 3)
        n = 60
        for c in ("rmh", "lc6", "l18"):
            for t in (UCHAR, FLOAT):
                L.append(f"{c} {bvol(e, [0.0] * n, t)}")
                L.append(f"{c} {bvol(e, [1.0] * n, t)}")
                # two components of the same size, apart along each axis; two voxels that share an edge, a corner
                for q in (
                    [0, 4],
                    [0, 15],
                    [0, 40],
                    [4, 55],
                    [0, 6],
                    [0, 21],
                    [0, 26],
                    [0, 27, 58],
                    [0, 1, 58, 59],
                ):
                    L.append(f"{c} {bvol(e, [200.0 if i in q else 0.0 for i in range(n)], t)}")
            L.append(
                f"{c} {bvol(e, [float('nan') if i % 7 == 3 else float(i % 3 == 0) for i in range(n)], FLOAT)}"
            )
        for seal in (0, 1, 2, 3):  # a hollow box: closed, open by a face, by an edge, by a corner
            v = [
                1.0 if max(abs(x - 3), abs(y - 3), abs(z - 3)) == 2 else 0.0
                for x, y, z in grid((7, 7, 7))
            ]
            hole = {1: (3, 3, 1), 2: (1, 1, 3), 3: (1, 1, 1)}.get(seal)
            if hole:
                v[hole[0] + 7 * (hole[1] + 7 * hole[2])] = 0.0
            L += [f"{c} {bvol((7, 7, 7), v)}" for c in ("rmh", "lc6", "l18")]
        return [Batch("fcmp", "fcmp", L, both=MEM_VOLUME + ",FS-561")]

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
            for w in (1, 3, 5, 7, 15, 17):  # an even width reads memory never written (FS-1217)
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

    @staticmethod
    def frules2() -> list[vol.Batch]:
        """Fixed cases of §2 to §6, §10, §11, §13, §24, §26 and §30: distances from a voxel, a plane, a cube, an edge and two
        points, in every mode and with a mask; smoothing of one bright voxel; windows wider than the volume; ramps;
        diagrams of points at equal distances; bubbles over one point; bias values of 0; windows and heads of the
        normalisation; control points on the volume's faces and outside it with and without the pruning."""
        L = []
        e = (9, 9, 9)
        c = 4 + 9 * (4 + 9 * 4)
        dot = [0.0] * 729
        dot[c] = 1.0
        shapes = {
            "dot": dot,
            "corner": [1.0] + [0.0] * 728,
            "two": [1.0 if i in (c - 3, c + 3) else 0.0 for i in range(729)],
            "plane": [1.0 if x == 4 else 0.0 for x, _, _ in grid(e)],
            "half": [1.0 if z < 4 else 0.0 for _, _, z in grid(e)],
            "cube": [1.0 if max(abs(x - 4), abs(y - 4), abs(z - 4)) <= 2 else 0.0 for x, y, z in grid(e)],
            "all": [1.0] * 729,
            "none": [0.0] * 729,
        }  # fmt: skip
        wall = bvol(e, [0.0 if x == 6 and y != 0 else 1.0 for x, y, _ in grid(e)])
        for v in shapes.values():
            for m in (1, 2, 3, 4):
                L.append(f"dtr {bvol(e, v)} new 1 {f32(100.0)} {m} null")
                L.append(f"edm {bvol(e, v)} new 1 {f32(3.0)} {m} null")
            L.append(f"dtr {bvol(e, v)} new 1 {f32(100.0)} 1 {wall}")
            L.append(f"edm {bvol(e, v)} new 1 {f32(0.0)} 3 {wall}")
        for ext in ((1, 9, 9), (9, 1, 9), (9, 9, 1), (1, 1, 9), (2, 2, 2)):
            n = ext[0] * ext[1] * ext[2]
            L.append(
                f"dtr {bvol(ext, [float(i == n // 2) for i in range(n)])} new 1 {f32(50.0)} 1 null"
            )
        for m in (0, 5):
            L.append(f"dtr {bvol(e, dot)} new 1 {f32(9.0)} {m} null")
        spot = [200.0 * x for x in dot]
        ramp = [float((3 * x + 5 * y + 7 * z) % 256) for x, y, z in grid(e)]
        for t in (UCHAR, FLOAT, SHORT):
            for v in (spot, ramp, [77.0] * 729):
                A = bvol(e, v, t)
                for sd in (0.5, 1.0, 3.0, 50.0):
                    L.append(f"gsm {A} new {f64(sd)} 1")
                L.append(f"gsn {A} new {f64(1.0)} {f64(0.0)} {f64(2.0)}")
                L.append(f"sob {A} null {bvol(e, [0.0] * 729, FLOAT)}")
                for w in (1, 3, 4, 7, 21):
                    L.append(f"mea {A} new {w}")
                    L.append(f"std {A} new {bvol(e, [60.0] * 729, FLOAT)} {w}")
        two = bvol(e, [1.0 if i in (c - 2, c + 2) else 0.0 for i in range(729)])
        for t in (UCHAR, FLOAT, SHORT):
            A = bvol(e, ramp, t)
            D = bvol(e, [0.0] * 729, t)
            for k in (
                two,
                bvol(e, dot),
                bvol(e, shapes["plane"]),
                bvol(e, shapes["none"]),
                bvol(e, shapes["all"]),
            ):
                L.append(f"vor {A} {k} {D}")
                for n, mn in ((1, -1.0), (10, -1.0), (50, 1.0)):
                    L.append(f"sbb {A} {k} self {n} {f32(mn)}")
        # the bias
        b = bvol(e, [0.0 if i % 7 == 0 else float("nan") if i % 11 == 0 else 100.0 + i % 9 for i in range(729)], FLOAT)  # fmt: skip
        for t in (UCHAR, FLOAT):
            for d in ("new", "self"):
                L.append(f"abc {bvol(e, ramp, t)} {b} {d} {f32(110.0)}")
                L.append(
                    f"n3g {bvol(e, ramp, t)} {b} none {f32(110.0)} {d} {f32(25.0)} {f32(10.0)} 0 {f32(8.0)} null"
                )
        # the normalisations of one head
        r = random.Random("frules2")
        g = Gen(1)
        e2, v2, _ = g.head(r, 30, 30)
        A = bvol(e2, v2, UCHAR, head=thick_w(e2, UCHAR, 1.0))
        inside = " ".join(
            ["l 4", *(f32(float(x)) for x in (15, 15, 15, 14, 15, 15, 0, 0, 0, 29, 29, 29))]
        )
        outside = " ".join(["l 2", *(f32(float(x)) for x in (15, 15, 15, 30, 15, 15))])
        for p in ("none", inside, outside):
            for pr in (0, 1):
                for only in (0, 1):
                    L.append(
                        f"n3d {A} orig {p} {f32(110.0)} new {f32(25.0)} {f32(10.0)} {only} {pr} {f32(8.0)} 0 null"
                    )
            for which in (0, 1, 2):
                L.append(f"fcp {A} {p} {f32(110.0)} {f32(10.0)} {f32(10.0)} null {which} 0 null")
            L.append(f"gcp {A} {p} {f32(110.0)} {f32(12.5)} {f32(5.0)} null null")
            L.append(f"n3g {A} null {p} {f32(110.0)} new {f32(25.0)} {f32(5.0)} 0 {f32(8.0)} null")
        for a in ("0 0 0 0", "14 9 10 110", "3 2 20 100", "1 1 4 110", "20 20 5 110"):
            L.append(f"nin {A} {a} {f32(0.0)}")
            L.append(f"nrm {A} new {a} {f32(2.0)}")
        ep, vp = Gen.pair(r, 2.0)
        for th in (0.7, 1.0, 1.4, 1.41, 2.0, 3.5, 3.6, 8.0, 0.0, -1.0):
            L.append(f"hsc {bvol(ep, vp, UCHAR, head=thick_w(ep, UCHAR, th))} null")
        L.append(
            f"hsl {bvol(ep, vp, UCHAR, head=thick_w(ep, UCHAR, 1.0))} new {f32(8.0)} {f32(110.0)}"
        )
        # one segment or none (FS-601), and no control point for the tissue levels
        L.append(f"hsc {A} null")
        L.append(f"hsc {bvol(e2, [90.0] * len(v2), UCHAR, head=thick_w(e2, UCHAR, 1.0))} null")
        return [Batch("frules2", "frules2", L, both=NORMALIZE)]


#: The same for the normalisation's fixed cases
NORMALIZE = MEM_VOLUME + ",FS-539,FS-540,FS-541,FS-549,FS-551,FS-555,FS-583,FS-586,FS-587,FS-588,FS-589,FS-591,FS-595,FS-596,FS-597,FS-598,FS-600,FS-601,FS-602,FS-603"  # fmt: skip

#: What a line may differ in, in both modes, in the fixed cases: the groups' own defects together
SEGMENT = MEM_VOLUME + ",FS-546,FS-548,FS-549,FS-550,FS-559,FS-560,FS-573,FS-575,FS-579,FS-582,FS-1216,FS-1217,FS-1218,FS-1231"  # fmt: skip

#: The same for the clusters and the largest segment
CLUSTERS = MEM_VOLUME + ",FS-17,FS-570,FS-571,FS-579,FS-582"

#: The groups, in the order of the spec's plans
GROUPS = [
    "fgau",
    "fbdr",
    "fnpr",
    "fseg",
    "fpol",
    "fthk",
    "frules1",
    "fmap",
    "fsmo",
    "fvor",
    "fnm1",
    "fnm2",
    "frules2",
    "fcmp",
    "fmxs",
    "fclu",
    "fisl",
    "frules4",
]


def main() -> int:
    vol.GROUPS, vol.Gen, vol.Runner = GROUPS, Gen, Runner
    vol.LICENCE_COMMANDS = vol.LICENCE_COMMANDS | LICENCE
    vol.__doc__ = __doc__
    return vol.main()


if __name__ == "__main__":
    sys.exit(main())
