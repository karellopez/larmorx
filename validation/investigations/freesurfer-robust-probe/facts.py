# SPDX-License-Identifier: Apache-2.0
"""``mri_robust_register`` and ``mri_robust_template`` as black boxes (open probe): the sentences of their
specifications that no list of calls would show, each asked of FreeSurfer 8.2.0's official programs on small made heads.

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs, never reads
them. The behaviour is ``specs/freesurfer-robust.md``'s, ``specs/mri_robust_register.md``'s and
``specs/mri_robust_template.md``'s; every line names its place there.

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-robust-probe/facts.py [--endless]

``--endless`` adds the calls that never end (each stopped after 30 seconds). No call holds ``--debug``.
"""

from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

REGISTER, TEMPLATE = "mri_robust_register", "mri_robust_template"
REFUSED = ("debug", "diag")


def turn(axis: int, angle: float) -> np.ndarray:
    m = np.eye(3)
    i, j = [(1, 2), (2, 0), (0, 1)][axis]
    m[i, i] = m[j, j] = np.cos(angle)
    m[i, j], m[j, i] = -np.sin(angle), np.sin(angle)
    return m


def about(axis: tuple[float, float, float], angle: float) -> np.ndarray:
    u = np.array(axis) / np.linalg.norm(axis)
    k = np.array([[0, -u[2], u[1]], [u[2], 0, -u[0]], [-u[1], u[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def head(path: Path, n: tuple[int, int, int], size: float = 2.0, *, dirs=None, centre=(0, 0, 0), kind="uint8", move=None,
         seed=1, ellipsoid=None, fill=None) -> np.ndarray:  # fmt: skip
    """A made head in scanner millimetres (blobs, or an ellipsoid's bell) on a grid of its own; its voxel-to-RAS matrix."""
    a = np.eye(4)
    a[:3, :3] = (np.eye(3) if dirs is None else np.array(dirs, float)) * size
    a[:3, 3] = np.array(centre) - a[:3, :3] @ (np.array(n) / 2)
    at = (
        np.stack(np.meshgrid(*[np.arange(k) for k in n], indexing="ij"), -1) @ a[:3, :3].T
        + a[:3, 3]
    )
    if move is not None:
        at = at @ move[0].T + np.array(move[1])
    if fill is not None:
        v = np.array(fill, float)
    elif ellipsoid is not None:
        v = 200 * np.exp(-(((at @ ellipsoid) / np.array([15.0, 10, 6])) ** 2).sum(-1))
    else:
        g, v = np.random.default_rng(5), 0.0
        for _ in range(7):
            c, w, high = g.uniform(-17, 17, 3), g.uniform(5, 12), g.uniform(30, 70)
            v = v + high * np.exp(-((at - c) ** 2).sum(-1) / (2 * w * w))
        v = np.where(np.sqrt((at**2).sum(-1)) > 27, 0.1 * v, v)
        v = v + np.random.default_rng(seed).normal(0, 1, n)
    if kind != "float32":
        v = np.clip(np.rint(v), 0 if kind == "uint8" else -32768, 255 if kind == "uint8" else 32767)
    nb.save(nb.MGHImage(v.astype(kind), a), str(path))
    return a


class Asked:
    """The official programs on one folder of inputs, and the count of sentences that hold."""

    def __init__(self, root: Path) -> None:
        self.ws = blackbox.workspace()
        if self.ws is None:
            raise SystemExit("no workspace with oracles/")
        self.inputs, self.root, self.held, self.wrong = root / "inputs", root, 0, 0
        self.inputs.mkdir()

    def run(self, program: str, *words: str, timeout: float = 1200) -> tuple:
        if any(r in w.lower() for w in words for r in REFUSED):
            raise SystemExit(f"never given to an official program: {words}")
        case = Case(words[0], list(words))
        return blackbox.run_side(
            Probe(program, lambda *_: [], {}), case, None, self.inputs, self.root, self.ws, timeout
        )

    def endless(self, program: str, *words: str) -> bool:
        """Whether the call still runs after 30 seconds (its last line is no result)."""
        exe = self.ws / FS_HOME / "bin" / program
        with tempfile.TemporaryDirectory(dir=self.root) as d:
            for f in self.inputs.iterdir():
                (Path(d) / f.name).symlink_to(f)
            try:
                subprocess.run(
                    [str(exe), *words],
                    cwd=d,
                    env=blackbox.environment(self.ws),
                    capture_output=True,
                    timeout=30,
                )
            except subprocess.TimeoutExpired:
                return True
        return False

    def fact(self, place: str, holds: bool, told: object = "") -> None:
        self.held += bool(holds)
        self.wrong += not holds
        print(
            f"{'holds' if holds else 'WRONG':5s}  {place}" + (f"   [{told}]" if not holds else ""),
            flush=True,
        )


def having(text: str, *keys: str) -> list[str]:
    return [line for line in text.splitlines() if any(k in line for k in keys)]


def voxels(path: Path) -> np.ndarray:
    return np.asarray(nb.load(path).dataobj).astype(float)


def matrix(text: str, name: str) -> np.ndarray:
    lines = text.splitlines()
    k = lines.index(f"{name} = [ ...")
    return np.array(
        [[float(x) for x in line.replace("]", " ").split()] for line in lines[k + 1 : k + 5]]
    )


def register(ask: Asked, endless: bool) -> None:
    d = ask.inputs
    head(d / "m.mgz", (34, 34, 34))
    head(d / "t.mgz", (34, 34, 34), seed=2, move=(turn(2, 0.05), (1.0, 0, 0)))
    head(d / "far.mgz", (40, 38, 42), seed=2, centre=(4, -2, 6), move=(turn(2, 0.05), (1.0, 0, 0)))
    for name, axis, angle in (
        ("odd", (0.1, 0.7, 0.7), 1.8),
        ("even", (0, 0, 1), 2.6),
        ("over", (0, 0, 1), 1.52),
        ("e", (0, 0, 1), 0.0),
    ):
        head(d / f"{name}.mgz", (40, 40, 40), ellipsoid=about(axis, angle))
    pair = ["--mov", "m.mgz", "--dst", "t.mgz", "--lta", "o.lta"]

    a, b = (
        ask.run(REGISTER, *pair, "--sat", "6", "--weights", "w.mgz", *w)
        for w in ([], ["--whitebgmov", "--whitebgdst"])
    )
    lines = [
        [x for x in r[1].splitlines() if ("whitebg" not in x or "WARNING" in x) and "took" not in x]
        for r in (a, b)
    ]
    ask.fact("robust 16.1, 6: --whitebgmov and --whitebgdst change no line and no weight", lines[0] == lines[1] and
             np.array_equal(voxels(a[4]["w.mgz"]), voxels(b[4]["w.mgz"])))  # fmt: skip
    ask.fact("register 3, 7: '... overlay the weights:' without an image, no freeview line",
             len(having(a[1], "overlay the weights")) == 1 and not having(a[1], "freeview"))  # fmt: skip

    r = ask.run(REGISTER, "--mov", "m.mgz", "--dst", "t.mgz", "--iscaleonly", "--sat", "6")
    ask.fact("register 3, 2: --iscaleonly without --lta writes to a file without a name, status 0", r[0] == 0 and
             "writing output transformation to  ..." in r[1] and "error: LTAwrite(): can't create file" in r[2], r[2])  # fmt: skip
    r = ask.run(
        REGISTER,
        "--mov",
        "m.mgz",
        "--dst",
        "far.mgz",
        "--iscaleonly",
        "--sat",
        "6",
        "--lta",
        "o.lta",
        "--vox2vox",
        "--verbose",
        "2",
    )
    ti, tf = matrix(r[1], "Ti"), matrix(r[1], "M")
    size = np.array(
        [3.0, 2, 4]
    )  # half the difference of the two extents: resliced to one extent about its own centre each
    ask.fact("robust 16.4: intensity only with symmetry: the initial transform is lost, the result is the resliced voxels' identity",
             np.allclose(ti[:3, 3], -np.array([4.0, -2, 6]) / 2) and np.array_equal(tf[:3, 3], size), (ti[:3, 3], tf[:3, 3]))  # fmt: skip

    r = ask.run(REGISTER, *pair, "--sat", "6", "--maxsize", "0")
    ask.fact(
        "register 1: --maxsize 0 is a limit: the pyramid begins at its coarsest level",
        bool(having(r[1], "min steps: 1 max steps: 1")),
    )
    r = ask.run(REGISTER, *pair, "--sat", "6", "--highit", "0", "--verbose", "0")
    ask.fact(
        "robust 16.5: '  skipping (highit == 0) ...' at verbosity 0",
        "  skipping (highit == 0) ..." in r[1].splitlines(),
    )
    r = ask.run(
        REGISTER, *pair, "--sat", "6", "--highit", "2", "--epsit", "1e-9", "--subsample", "20"
    )
    ask.fact(
        "robust 16.5: 'did not converge in 2 steps' counts the last level's",
        bool(having(r[1], "did not converge in 2 steps!")),
    )
    ask.fact("robust 16.4: ' (subsample 20) ' stands before the next line's text",
             len([x for x in r[1].splitlines() if x.startswith(" (subsample 20)      -- diff.")]) == 2)  # fmt: skip
    r = ask.run(
        REGISTER, "--mov", "m.mgz", "--dst", "t.mgz", "--lta", "o.lta", "--cost", "NCC", "--nomulti"
    )
    end = [float(x.split("=")[1]) for x in having(r[1], " final e = ")]
    met = [float(x.split("=")[-1]) for x in having(r[1], "powell nthiter")]
    ask.fact(
        "register 2.2, 7: 'final e' is not above any iteration's value",
        bool(end) and end[0] <= min(met) + 5e-7,
        (end, met),
    )

    for name, way, status, negated, words in (
        ("odd", "one axis negated: a reflection, the end after the first level (FS-2205)", 1, 1, []),
        ("odd", "the same with --nosym", 1, 1, ["--nosym"]),
        ("even", "two axes negated: a rotation", 0, 2, []),
    ):  # fmt: skip
        r = ask.run(
            REGISTER,
            "--mov",
            f"{name}.mgz",
            "--dst",
            "e.mgz",
            "--lta",
            "o.lta",
            "--sat",
            "6",
            "--initorient",
            "--verbose",
            "2",
            *words,
        )
        ask.fact(f"robust 16.2: --initorient, {way}", (r[0], len(having(r[1], "--- flipping column"))) == (status, negated) and
                 (np.linalg.det(matrix(r[1], "Ti")) < 0) == (negated == 1) and ("MatrixSqrt Internal Error" in r[2]) == (status == 1), r[0])  # fmt: skip
    r = ask.run(
        REGISTER, "--mov", "over.mgz", "--dst", "e.mgz", "--lta", "o.lta", "--satit", "--initorient"
    )
    ask.fact("robust 16.2: orientation given up stays given up: tried once, the translation taken twice",
             [len(having(r[1], k)) for k in ("trying to use orientation", "Over 84 degree", "using translation info")] == [1, 1, 2])  # fmt: skip
    for w in ("0", "0.99"):
        r = ask.run(REGISTER, *pair, "--satit", "--wlimit", w)
        ask.fact(f"robust 16.6: --wlimit {w} ends", r[0] == 0 and bool(having(r[1], "final SAT")))
    if endless:
        for w in ("-0.1", "1", "2"):
            ask.fact(
                f"robust 16.6: --wlimit {w} never ends",
                ask.endless(REGISTER, *pair, "--satit", "--wlimit", w),
            )


def template(ask: Asked) -> None:
    d = ask.inputs
    names = ["a.mgz", "b.mgz", "c.mgz"]
    head(d / "a.mgz", (36, 36, 36))
    head(d / "b.mgz", (36, 36, 36), kind="int16", seed=2, move=(turn(2, 0.05), (1.0, 0, 0)))
    head(d / "c.mgz", (36, 34, 38), kind="float32", seed=3, move=(turn(0, -0.04), (0, 1.0, 1)))
    ltas, maps = ["a.lta", "b.lta", "c.lta"], ["am.mgz", "bm.mgz", "cm.mgz"]
    base = [
        "--mov",
        *names,
        "--inittp",
        "1",
        "--sat",
        "6",
        "--template",
        "t.mgz",
        "--mapmov",
        *maps,
        "--lta",
        *ltas,
    ]

    def kinds(r: tuple) -> list[str]:
        return [str(nb.load(r[4][m]).get_data_dtype().newbyteorder("=")) for m in maps]

    r = ask.run(TEMPLATE, *base, "--maxit", "2", "--epsit", "0.0001")
    ask.fact("template 4.3: with transforms 'noxformits' stands in iterations 1 and 2, as 3 and 1",
             having(r[1], "global iteration", "noxformits") == ["Working on global iteration : 1", "  noxformits = 3",
                                                                 "Working on global iteration : 2", "  noxformits = 1"])  # fmt: skip
    ask.fact(
        "template 4.3: a mapped image of the iterations has the template's type (the first input's)",
        kinds(r) == ["uint8"] * 3,
        kinds(r),
    )
    r = ask.run(TEMPLATE, *base, "--noit", "--affine", "--fixtp", "--transonly")
    ask.fact(
        "template 4.5: a mapped image without iterations has its input's type",
        kinds(r) == ["uint8", "int16", "float32"],
        kinds(r),
    )
    ask.fact(
        "template 5: the decomposition follows --affine, --transonly given too",
        len(having(r[1], "Decompose into")) == 3,
    )
    for name in ltas:
        (d / name).write_bytes(Path(r[4][name]).read_bytes())
    given = ["--mov", *names, "--ixforms", *ltas, "--sat", "6", "--template", "t.mgz"]
    for n, done in (("0", 0), ("-3", 1)):
        r = ask.run(TEMPLATE, *given, "--maxit", n)
        ask.fact(f"template 4.3: --maxit {n}: ' DONE : computeTemplate ' {done} times, no iteration",
                 len(having(r[1], "DONE : computeTemplate")) == done and not having(r[1], "global iteration"))  # fmt: skip

    # the averages, on images of 384 voxels
    values = np.random.default_rng(3).uniform(20, 60, (8, 8, 6)).astype("float32")
    for k in range(3):
        head(d / f"s{k}.mgz", (8, 8, 6), 4.0, kind="float32", fill=values + (0, 1, 3)[k])
        bright = values + (0, 1, 3)[k]
        bright[3, 3, 3] += 900
        head(d / f"h{k}.mgz", (8, 8, 6), 4.0, kind="float32", fill=bright)

    def average(first: str, *words: str) -> tuple[tuple, np.ndarray | None]:
        three = [f"{first}{k}.mgz" for k in range(3)]
        r = ask.run(
            TEMPLATE,
            "--mov",
            *three,
            "--ixforms",
            *["identity.nofile"] * 3,
            "--noit",
            "--template",
            "t.mgz",
            *words,
        )
        return r, voxels(r[4]["t.mgz"]) if "t.mgz" in r[4] else None

    mean = values + 4 / 3
    r, v = average("s", "--sat", "4.685", "--average", "0")
    ask.fact("template 4.6: --average 0 of three images: the mean, 3 degrees of freedom",
             np.abs(v - mean).max() < 1e-4 and int(nb.load(r[4]["t.mgz"]).header["dof"]) == 3)  # fmt: skip
    r, v = average("s", "--sat", "4.685", "--average", "3")
    ask.fact("template 8, FS-1841: --average 3 with a --sat is a robust mean where no voxel is beyond it in every image",
             np.abs(v - mean).max() < 0.2 and "rank-deficient" not in r[2], np.abs(v - mean).max())  # fmt: skip
    for words in (["--satit"], [], ["--sat", "0.5"]):
        r, v = average("s", *words, "--average", "3")
        ask.fact(f"template 8, FS-1841: --average 3 {' '.join(words) or 'without --sat'}: 0 at every voxel, VNL's line on the rank",
                 not v.any() and "rank-deficient by 384" in r[2])  # fmt: skip
    r, v = average("h", "--sat", "4.685", "--average", "3")
    ask.fact("template 8, FS-1841: one voxel beyond the saturation in every image: 'rank-deficient by 220' (its place), voxels wrong",
             "rank-deficient by 220" in r[2] and np.abs(v - mean).max() > 100, r[2][-80:])  # fmt: skip
    (d / "same.mgz").write_bytes((d / "s0.mgz").read_bytes())
    r = ask.run(TEMPLATE, "--mov", "same.mgz", "same.mgz", "--ixforms", *["identity.nofile"] * 2, "--noit", "--sat", "4.685",
                "--average", "2", "--template", "t.mgz")  # fmt: skip
    ask.fact(
        "template 4.6: --average 2 of equal images gives them within 1e-5",
        r[0] == 0 and np.abs(voxels(r[4]["t.mgz"]) - values).max() < 1e-5,
    )

    # intensity only on images of different extents
    head(d / "b8.mgz", (36, 36, 36), seed=2, move=(turn(2, 0.05), (1.0, 0, 0)))
    head(d / "c8.mgz", (36, 34, 38), seed=3, move=(turn(0, -0.04), (0, 1.0, 1)))
    only = [
        "--iscaleonly",
        "--inittp",
        "1",
        "--sat",
        "6",
        "--noit",
        "--average",
        "0",
        "--template",
        "t.mgz",
    ]
    r = ask.run(TEMPLATE, "--mov", "a.mgz", "c8.mgz", "b8.mgz", *only)
    scale = [
        float(np.median(x))
        for x in [
            voxels(r[4]["t.mgz"])[8:28, 8:28, 8:28]
            * 3
            / np.maximum(voxels(d / "b8.mgz")[8:28, 8:28, 8:28], 1)
        ]
    ]
    ask.fact("template 4.6: a mean lost at an image of another extent begins again: the last image over 3",
             "MRIaverage: incompatible volume dimensions" in r[2] and 0.7 < scale[0] < 1.3, scale)  # fmt: skip
    r = ask.run(TEMPLATE, "--mov", "a.mgz", "b8.mgz", "c8.mgz", *only)
    ask.fact("template 4.6: the last image of another extent: a crash (139)", r[0] == 139, r[0])

    # no initial transform: three passes on level 3, the template's place
    small = [
        "--inittp",
        "0",
        "--sat",
        "6",
        "--maxit",
        "2",
        "--epsit",
        "0.0001",
        "--pairmaxit",
        "2",
        "--average",
        "0",
        "--template",
        "t.mgz",
    ]
    for n in (134, 136):
        three = [f"n{n}{k}.mgz" for k in range(3)]
        places = [head(d / three[0], (n,) * 3, 0.6, centre=(5, -3, 2), dirs=[[-1, 0, 0], [0, 0, 1], [0, -1, 0]]),
                  head(d / three[1], (n,) * 3, 0.6, centre=(1, 2, -4), seed=2, move=(turn(2, 0.05), (1.0, 0, 0))),
                  head(d / three[2], (n,) * 3, 0.6, seed=3, move=(turn(0, -0.04), (0, 1.0, 1)))]  # fmt: skip
        r = ask.run(TEMPLATE, "--mov", *three, *small)
        if n == 134:
            ask.fact("template 4.3: --inittp 0 on 134 voxels a side: too few levels, status 251",
                     r[0] == 251 and "insufficient resoltuion" in r[2], r[0])  # fmt: skip
            continue
        steps = having(r[1], "noxformits", "Global Iteration", "Computing new template")
        want = [x for m, k in ((3, 0), (2, 0), (1, 1), (1, 2)) for x in
                (f"  noxformits = {m}", f"Global Iteration {k} Distances: ", f"Computing new template {k}")]  # fmt: skip
        ask.fact(
            "template 4.3: --inittp 0: three passes counted 0, 0, 1, then iteration 2",
            steps == want,
            steps,
        )
        middles = []
        for name, a in zip(three, places, strict=True):
            v, at = voxels(d / name), np.indices((n,) * 3) + 1
            middles.append((a @ np.append((at * v).reshape(3, -1).sum(1) / v.sum(), 1))[:3])
        t = nb.load(r[4]["t.mgz"])
        put = (places[0] @ np.append(np.mean(middles, 0), 1))[:3]
        ask.fact("template 4.3, FS-1840: the template's centre is the first input's matrix times the mean centroid",
                 np.abs(t.header["Pxyz_c"] - put).max() < 0.001, (t.header["Pxyz_c"], put))  # fmt: skip
        ask.fact(
            "template 4.6: --average 0 counts every average: 15 degrees of freedom",
            int(t.header["dof"]) == 15,
            t.header["dof"],
        )


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="robust-") as folder:
        for k, part in enumerate((lambda a: register(a, "--endless" in sys.argv), template)):
            root = Path(folder) / str(k)
            root.mkdir()
            ask = Asked(root)
            part(ask)
            print(f"{ask.held} hold, {ask.wrong} wrong", flush=True)
            if ask.wrong:
                return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
