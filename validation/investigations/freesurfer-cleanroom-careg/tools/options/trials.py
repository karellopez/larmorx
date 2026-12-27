# SPDX-License-Identifier: Apache-2.0
# ruff: noqa
"""The runs of the trials beside it: FreeSurfer's program (through the oracle-output cache) or a candidate
on small made atlases, heads and morphs, and the energies and directions in numpy."""

import os

HERE = os.path.dirname(os.path.abspath(__file__))
import sys, os, pathlib, shutil

sys.path.insert(0, HERE)
from morphs import *
from larmorx_validation import oracle_cache


def run(line, extra=None, tag="own", bin=None, mode="reproduce", threads=1):
    import fcntl, subprocess

    d = small.root() / tag
    small.root().mkdir(parents=True, exist_ok=True)
    with (small.root() / f"LOCK-{tag}").open("w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        given, argv = small.call(line)
        small.clean(d)
        small.inputs(d, argv)
        for k, v in (extra or {}).items():
            (d / k).write_bytes(v)
        env = small.compare.official_env(1, d) | given
        small.freesurfer_words.refuse(argv, env)
        if bin:
            env["PATH"] = "/usr/bin:/bin"
            env["OMP_NUM_THREADS"] = str(threads)
            env |= {k: v for k, v in os.environ.items() if k.startswith("LARMORX_CAREG_")}
            p = subprocess.run(
                [bin, "--upstream-defects", mode, *argv],
                cwd=d,
                env=env,
                capture_output=True,
                text=True,
            )
        else:
            p = oracle_cache.run(
                ["mri_ca_register", *argv],
                env=env,
                cwd=d,
                outputs=[d],
                policy=small.policy(),
                timeout=7200,
                runner="fs-ca-register-small",
                inputs=[d / n for n in [*small.names(argv), *(extra or {})]],
            )
        r = small.read(d, argv, p)
        for k in list(r):
            if k in (extra or {}):
                r.pop(k)
        for k in list(r):
            if k.endswith((".m3z", ".m3d")):
                (S / "own.m3z").write_bytes(r[k])
                r["morph"] = mo(S / "own.m3z")
            if k.endswith((".mgz", ".mgh")):
                (S / "own.mgh").write_bytes(r[k])
                r[k] = rd(S / "own.mgh")
            if k == "v.txt":
                r["vf"] = (
                    np.array([s.split() for s in r[k].decode().splitlines()], float)
                    if len(r[k])
                    else None
                )
                r["vf"] = (
                    r["vf"].reshape(32, 32, 32, 4)
                    if r["vf"] is not None and r["vf"].size == 4 * N
                    else r["vf"]
                )
        return r


F = "-levels 1 -N 2 -FIXED -VF v.txt "
E0 = " h.mgh a.gca o.m3z"
E1 = " -T h.lta h.mgh a.gca o.m3z"
import re


def init(r):
    return [float(x) for x in re.findall(r"init RMS ([-0-9.e+naif]+)", r["output"])]


def barrier(p, a0, k=20.0, use=None):
    a1, a2 = areas(p, np.float64)
    e = 0
    for a, o, hi in ((a1, a0, 0.0), (a2, a0, 200.0)):
        x = -k * a / o
        f = np.where(x > 200, hi, np.logaddexp(0, np.minimum(x, 200)))
        f = np.where(np.isnan(a), 0, f)
        if use is not None:
            f = np.where(use, f, 0)
        e += f.sum()
    return e


def smooth(p, o, use=None):
    d = (p - o).astype(np.float32).astype(float)
    n = d.shape[0]
    e = np.zeros(d.shape[:3])
    ix = np.arange(n)
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            for c in (-1, 0, 1):
                if a == b == c == 0:
                    continue
                q = d[
                    np.ix_(
                        np.clip(ix + a, 0, n - 1),
                        np.clip(ix + b, 0, n - 1),
                        np.clip(ix + c, 0, n - 1),
                    )
                ]
                e += ((q - d) ** 2).sum(-1)
    e /= 26
    if use is not None:
        e = np.where(use, e, 0)
    return e.sum()


N = 32**3


def bgrad(p, a0, k=20.0, owner=None, member=None):
    """-dE_J/dphi: owner: nodes whose parallelepipeds count; member: nodes all four of a cell's corners must be in"""
    n = p.shape[0]
    g = np.zeros_like(p)
    a1, a2 = areas(p, np.float64)
    for sgn, a in ((1, a1), (-1, a2)):
        ok = ~np.isnan(a)
        if owner is not None:
            ok &= owner
        I = np.argwhere(ok)
        if member is not None:
            m = member[tuple(I.T)]
            for e in np.eye(3, dtype=int):
                m &= member[tuple((I + sgn * e).T)]
            I = I[m]
        c = p[tuple(I.T)]
        v = [sgn * (p[tuple((I + sgn * e).T)] - c) for e in np.eye(3, dtype=int)]
        w = (k / a0) / (1 + np.exp(np.minimum(k * a[tuple(I.T)] / a0, 200)))
        d = [np.cross(v[1], v[2]), np.cross(v[2], v[0]), np.cross(v[0], v[1])]
        s = 0
        for j, e in enumerate(np.eye(3, dtype=int)):
            np.add.at(g, tuple((I + sgn * e).T), sgn * w[:, None] * d[j])
            s = s + d[j]
        np.add.at(g, tuple(I.T), -sgn * w[:, None] * s)
    return g


def bord(g):
    g = g.copy()
    g[:, :, 0] = g[:, :, 1]
    g[:, :, -1] = g[:, :, -2]
    g[:, 0] = g[:, 1]
    g[:, -1] = g[:, -2]
    g[0] = g[1]
    g[-1] = g[-2]
    return g


RAW = bytes(gzip.decompress(small.data_of("h.m3z")))
REC = np.dtype([("orig", ">f4", 3), ("pos", ">f4", 3), ("node", ">i4", 3)])


def edited(f, affine=True, labels=None):
    b = bytearray(RAW)
    n = np.frombuffer(b, REC, N, 24).copy().reshape(32, 32, 32)
    f(n)
    b[24 : 24 + 36 * N] = n.tobytes()
    if not affine:
        b = b[: bytes(b).rfind(struct.pack(">2i", 31, 31), 24 + 36 * N)]
    if labels is not None:
        b = b + struct.pack(">i", 12) + np.asarray(labels, ">i4").tobytes()
    return gzip.compress(bytes(b))


def squeeze(n):  # a ball of nodes pulled to its middle
    i = np.stack(np.meshgrid(*[np.arange(32)] * 3, indexing="ij"), -1)
    c = np.array([14, 16, 16])
    r = np.sqrt(((i - c) ** 2).sum(-1))
    w = np.clip((6 - r) / 6, 0, 1)[..., None] * 0.9
    n["pos"] = n["pos"] * (1 - w) + n["pos"][14, 16, 16] * w


def show(r, skip="Calls to"):
    print("status", r["status"])
    print("\n".join(l[:200] for l in r["output"].splitlines() if not l.startswith(skip)))
    print("--", r["errors"][:1500])


def flow(
    r,
    start="logging results",
    drop=r"^type|^gca peak|^mri peak|linear fit|^ ?-?[0-9.]+ +-?[0-9]|^l_|^tol=|^$|^#GC|^npasses|^blurring input image with G|^setting smooth|^enabling zero|GCAMRegisterLevel|^Calls|^#pass|: gca peak|^inserting label .* at (prior|node)|FSRUNTIME|VMPC|took\.$",
    cut=110,
):
    seen = False
    print("status", r["status"])
    last = None
    k = 0
    for l in r["output"].splitlines():
        seen |= l.startswith(start)
        if not seen or re.search(drop, l):
            continue
        m = re.sub(r"(rescaling|aligning) \S+( from .*)?$", r"\1 ...", l)
        if m == last:
            k += 1
            continue
        if k:
            print("   (... %d more)" % k)
            k = 0
        print("  ", m[:cut])
        last = m
    print("  --", r["errors"].replace("label assignment complete, 0 changed (0.00%)\n", "L ")[:700])


MORE = r"^type|^gca peak|^mri peak|linear fit|^ ?-?[0-9.]+ +-?[0-9]|^l_|^tol=|^$|^#GC|^npasses|^blurring input image with G|^setting smooth|^enabling zero|GCAMRegisterLevel|^Calls|^#pass|: gca peak|^inserting label .* at (prior|node)|FSRUNTIME|VMPC|took\.$|scaling by|mode = |^label |^det|^aligning|^final contr|^rescaling|^invalid trans|^insufficient|^overlap|^uniform|^estimating|^subject|^setting label|unreasonable|too bright"


def errs(r, n=500):
    return r["errors"].replace("label assignment complete, 0 changed (0.00%)\n", "L ")[:n]


A44 = small.label_small.affine()
IA = np.linalg.inv(A44)


def placed():
    return small.label_small.grid(32, 2.0) @ IA[:3, :3].T + IA[:3, 3]


def vol(name):
    (S / "own.vol").write_bytes(small.data_of(name))
    return rd(S / "own.vol").astype(float)


def tri(v, p):
    n = np.array(v.shape)
    f = np.floor(p)
    d = p - f
    i = f.astype(int)
    out = np.zeros(p.shape[:-1])
    for a in (0, 1):
        for b in (0, 1):
            for c in (0, 1):
                j = i + np.array([a, b, c])
                w = np.prod(np.where([a, b, c], d, 1 - d), -1)
                jj = np.clip(j, 0, n - 1)
                out += w * v[tuple(np.moveaxis(jj, -1, 0))]
    o = ((p < -0.5) | (p > n - 0.5)).any(-1)
    out[o] = 0
    return out


def skipped(lab):
    n = lab.shape[0]
    ix = np.arange(n)
    same = np.ones(lab.shape, bool)
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            for c in (-1, 0, 1):
                same &= (
                    lab[
                        np.ix_(
                            np.clip(ix + a, 0, n - 1),
                            np.clip(ix + b, 0, n - 1),
                            np.clip(ix + c, 0, n - 1),
                        )
                    ]
                    == lab
                )
    return same & np.isin(lab, (0, 190, 191, 255))


def vertex(ts, ys):
    f = np.float32
    X = [[f(t * t), f(2 * t), f(1)] for t in ts]
    y = [f(v) for v in ys]

    def dot(a, b):
        s = f(0)
        for u, v in zip(a, b):
            s = f(s + f(u * v))
        return s

    col = lambda j: [r[j] for r in X]
    M = [[dot(col(i), col(j)) for j in range(3)] for i in range(3)]
    v = [dot(col(i), y) for i in range(3)]
    a, b, c = M[0]
    d, e, g = M[1]
    h, i, k = M[2]
    det = f(
        f(f(a * f(f(e * k) - f(g * i))) - f(b * f(f(d * k) - f(g * h))))
        + f(c * f(f(d * i) - f(e * h)))
    )
    inv = [
        [
            f(f(f(e * k) - f(g * i)) / det),
            f(f(f(c * i) - f(b * k)) / det),
            f(f(f(b * g) - f(c * e)) / det),
        ],
        [
            f(f(f(g * h) - f(d * k)) / det),
            f(f(f(a * k) - f(c * h)) / det),
            f(f(f(c * d) - f(a * g)) / det),
        ],
    ]
    p = [dot(r, v) for r in inv]
    return float(-p[1] / p[0])


def vertex2(ts, ys, pseudo=False, basis2=True):
    f = np.float32
    X = [[f(t * t), f((2 if basis2 else 1) * t), f(1)] for t in ts]
    y = [f(v) for v in ys]

    def dot(a, b):
        s = f(0)
        for u, v in zip(a, b):
            s = f(s + f(u * v))
        return s

    col = lambda j: [r[j] for r in X]
    M = [[dot(col(i), col(j)) for j in range(3)] for i in range(3)]
    a, b, c = M[0]
    d, e, g = M[1]
    h, i, k = M[2]
    det = f(
        f(f(a * f(f(e * k) - f(g * i))) - f(b * f(f(d * k) - f(g * h))))
        + f(c * f(f(d * i) - f(e * h)))
    )
    inv = [
        [
            f(f(f(e * k) - f(g * i)) / det),
            f(f(f(c * i) - f(b * k)) / det),
            f(f(f(b * g) - f(c * e)) / det),
        ],
        [
            f(f(f(g * h) - f(d * k)) / det),
            f(f(f(a * k) - f(c * h)) / det),
            f(f(f(c * d) - f(a * g)) / det),
        ],
    ]
    if pseudo:
        P = [[dot(r, x) for x in X] for r in inv]
        p = [dot(r, y) for r in P]
    else:
        v = [dot(col(j), y) for j in range(3)]
        p = [dot(r, v) for r in inv]
    return float(-p[1] / p[0]) if basis2 else float(-p[1] / (2 * p[0]))


def gca(name="a.gca"):
    b = small.data_of(name)
    o = 0
    ver, ps, ns = struct.unpack(">3f", b[:12])
    pd = struct.unpack(">3i", b[12:24])
    nd = struct.unpack(">3i", b[24:36])
    ni, fl = struct.unpack(">2i", b[36:44])
    o = 44
    nc = ni * (ni + 1) // 2
    nodes = {}
    for x in range(nd[0]):
        for y in range(nd[1]):
            for z in range(nd[2]):
                k, t = struct.unpack(">2i", b[o : o + 8])
                o += 8
                L = []
                for _ in range(k):
                    (l,) = struct.unpack(">i", b[o : o + 4])
                    m = struct.unpack(f">{ni + nc}f", b[o + 4 : o + 4 + 4 * (ni + nc)])
                    o += 4 + 4 * (ni + nc)
                    if not fl & 1:
                        for _ in range(6):
                            (q,) = struct.unpack(">i", b[o : o + 4])
                            o += 4 + 8 * q
                    L.append((l, m))
                nodes[x, y, z] = (L, t)
    pri = {}
    for x in range(pd[0]):
        for y in range(pd[1]):
            for z in range(pd[2]):
                k, t = struct.unpack(">2i", b[o : o + 8])
                o += 8
                pri[x, y, z] = (
                    [struct.unpack(">if", b[o + 8 * i : o + 8 * i + 8]) for i in range(k)],
                    t,
                )
                o += 8 * k
    return nodes, pri


def mkgca(classes, priors, train=100, ptotal=100):
    """a made atlas: classes(x,y,z)->[(label,mean,var)], priors(x,y,z)->[(label,p)]"""
    b = [struct.pack(">fff3i3i2i", 5.0, 2.0, 4.0, 32, 32, 32, 16, 16, 16, 1, 1)]
    for x in range(16):
        for y in range(16):
            for z in range(16):
                c = classes(x, y, z)
                b.append(struct.pack(">2i", len(c), train))
                b += [struct.pack(">iff", *k) for k in c]
    for x in range(32):
        for y in range(32):
            for z in range(32):
                c = priors(x, y, z)
                b.append(struct.pack(">2i", len(c), ptotal))
                b += [struct.pack(">if", *k) for k in c]
    b.append(struct.pack(">5i", 0xAB2C, 2, 1, 0, 3))
    b.append(struct.pack(">12f", -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0))
    b.append(struct.pack(">3i3f", 64, 64, 64, 1, 1, 1))
    return b"".join(b)


def mkvol(v):
    return small.label_small.volume_bytes(np.asarray(v))


def ener(w, vol_, atl, ex="-VF v.txt "):
    r = run(
        "-levels 1 -N 0 -LL 0 -J 0 -SMOOTH 0 -LABEL 0 " + ex + w + " i.mgh m.gca o.m3z",
        {"i.mgh": vol_, "m.gca": atl},
    )
    return init(r)[0] ** 2 * N, r


C0 = 0.5 * np.log(25) + 0.5 * np.log(2 * np.pi)


def mape(I, nodes, pri, shape=(32, 32, 32)):
    e = np.zeros(shape)
    for i in np.ndindex(*shape):
        d = dict((l, mm[0]) for l, mm in nodes[i[0] // 2, i[1] // 2, i[2] // 2][0])
        s = sum(np.exp(-((I[i] - d[l]) ** 2) / 50 - C0) for l, q in pri[i][0] if l in d)
        e[i] = -np.log(s)
    return e


def merged(line, extra=None):
    """both streams in their order (a shell joins them), through the cache"""
    import shlex as sh

    d = small.root() / "merged"
    given, argv = small.call(line)
    small.clean(d)
    small.inputs(d, argv)
    for k, v in (extra or {}).items():
        (d / k).write_bytes(v)
    env = small.compare.official_env(1, d) | given
    small.freesurfer_words.refuse(argv, env)
    p = oracle_cache.run(
        ["bash", "-c", "exec mri_ca_register " + sh.join(argv) + " 2>&1"],
        env=env,
        cwd=d,
        outputs=[d],
        policy=small.policy(),
        timeout=7200,
        runner="fs-ca-register-small",
        inputs=[d / n for n in [*small.names(argv), *(extra or {})]],
    )
    return p.stdout


def seq(line, extra=None):
    o = []
    for l in merged(line, extra).splitlines():
        if l.startswith("label ass"):
            o.append("LAB " + l.split(",")[1].split()[0])
        elif l.startswith("Starting"):
            o.append(l)
        elif l.startswith("#GCAMreg"):
            o.append("sub" + re.sub(r".*level1 (\d+) level2 (\d+).*", r"\1.\2", l))
        elif "init RMS" in l:
            o.append("RMS")
        elif l.startswith(
            ("freeing", "resetting", "setting smooth", "writing out", "enabling", "blurring")
        ):
            o.append(l.split()[0])
    print(line[:70], "::", " ".join(o))
