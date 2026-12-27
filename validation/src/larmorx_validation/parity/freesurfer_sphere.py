# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_sphere`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/freesurfer-mris-sphere.md`` and ``specs/mris_sphere.md``) with FreeSurfer 8.2.0's program,
which is run, never opened.

The program has two ways. Every option, and every call with ``reproduce``, goes operation by operation and gives FreeSurfer's own
sphere, bit for bit: those lines are compared whole, each run in a folder of small surfaces made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`). By default recon-all's calls and those like them take a faster way whose spheres
lie as near to FreeSurfer's as its seeds do to each other: a line that sets ``FREESURFER_logSSE`` takes the exact way all the same.
The fast way is judged on heads by ``validation/investigations/freesurfer-mris-sphere-compare`` (72 runs); here one head of
it, against FreeSurfer's recorded spheres. No option that sets a diagnostic level (``-v``, ``-w``, ``-debug``): FreeSurfer's licence
check could then print the licence file.
"""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import box, quadrangles, sphere, surface, told
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_make_uchar import mgh, transforms
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-sphere"
PROGRAM = "mris_sphere"
MEMORY = ("FS-121", "FS-167")


def mask(text: str) -> str:
    """The times, the memory and the time stamps hidden."""
    text = re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)
    text = re.sub(r"took [\d.]+ hours|VmPeak +\d+", "*", text)
    # (the process's own name: larmorx runs in Python's)
    text = re.sub(r"(?m)^\S+( supposed to be reproducible)", r"*\1", text)
    return re.sub(r"(FSRUNTIME@ mris_sphere) +\S+", r"\1 *", text)


# ---------------------------------------------------------------- surfaces made for the lines


def pair(
    rng: np.random.Generator, times: int, noise: float, fold: float = 0.35
) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """A folded surface, the same inflated by hand with ``noise`` mm of roughness (above 3 it starts with folds on the sphere), the faces."""
    p, f = sphere(times)
    q = np.sin(p @ rng.normal(size=(3, 3)) * 3).sum(1) / 3
    original = p * (40 * (1 + fold * q))[:, None] + rng.normal(size=p.shape) * 0.2
    inflated = p * (60 * (1 + 0.12 * q))[:, None] * [1.1, 1.3, 0.9]
    return original, inflated + rng.normal(size=p.shape) * noise, f


def ring(rng: np.random.Generator, n: int, m: int) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """A ring: a surface with a handle, which no sphere takes without folds."""
    i, j = (a.ravel() for a in np.meshgrid(np.arange(n), np.arange(m), indexing="ij"))
    a, b = 2 * np.pi * i / n, 2 * np.pi * j / m
    r = 40 + 16 * np.cos(b)
    at = np.stack([r * np.cos(a), r * np.sin(a), 16 * np.sin(b)], 1)
    at += rng.normal(size=at.shape) * 0.3
    p, q, s, t = (((i + x) % n) * m + (j + y) % m for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)))
    faces = np.concatenate([np.stack([p, q, s], 1), np.stack([p, s, t], 1)])
    return at, at * 1.4 + rng.normal(size=at.shape) * 0.5, faces


def lay(where: Path, original: bytes, inflated: bytes, side: str = "lh") -> None:
    where.mkdir(exist_ok=True)
    (where / f"{side}.smoothwm").write_bytes(original)
    (where / f"{side}.i").write_bytes(inflated)


def fill(where: Path) -> None:
    rng = np.random.default_rng(3)
    for name, times, noise in (("a", 2, 0.4), ("f", 2, 5.0), ("t", 1, 0.4), ("m", 3, 3.5)):
        original, inflated, f = pair(rng, times, noise)
        lay(where / name, surface(original, f), surface(inflated, f, 1.0))
        if name == "a":
            lay(where / "e", surface(original, f), surface(inflated * [-1, 1, 1], f))
            lay(where / "r", surface(original, f), surface(inflated, f, 0.7), "rh")
            lay(where / "s", surface(original, f), surface(inflated * 0.3, f))
            # (many vertices at one place, and an original surface of other counts)
            lay(where / "z", surface(np.round(original / 14) * 14, f), surface(inflated, f))
            lay(where / "y", surface(np.round(original / 8) * 8, f), surface(inflated, f))
            lay(where / "w", surface(original[:-1], f[(f != len(original) - 1).all(1)]), surface(inflated, f))  # fmt: skip
            odd = inflated.copy()
            odd[7, 1] = np.nan
            lay(where / "n", surface(original, f), surface(odd, f))
            (where / "a" / "lh.other").write_bytes(surface(original * 1.1, f))
            (where / "a" / "lh.text").write_bytes(b"hello\n")
    mgh.write(where / "v.mgz", mgh.mgh(np.ones((9, 8, 7), np.uint8), kind=mgh.UCHAR))
    for name, text in transforms().items():
        (where / name).write_text(text)
    original, inflated, f = ring(rng, 14, 8)
    lay(where / "h", surface(original, f), surface(inflated, f))
    c, q = box(rng, 5)
    lay(where / "q", quadrangles(c, q), quadrangles(c * 1.5, q))


def exact(words: str) -> str:
    """A line on the exact way."""
    return f"FREESURFER_logSSE=1 {words}"


A, F, H = "a/lh.i lh.o", "f/lh.i lh.o", "h/lh.i lh.o"
SHORT = "-seed 1 -n 2 -a 1"
#: Options with a value, on a full call and, those of the inflation, on a quick one.
FULL = {
    "dist": ("0.3", "0", "x"), "area": ("0.2", "0"), "nlarea": ("0.3",), "parea": ("0.1",), "nldist": ("0.5",), "spring": ("0.3",), "tspring": ("0.3",), "curv": ("0.3",), "angle": ("0.3",), "nbrs": ("1", "3"), "avgs": ("2", "0"),
    "radius": ("80", "0", "93.7"), "vnum": ("5 4", "3 1", "2 9", "7.9 0"), "distances": ("4 3",), "p": ("2", "0", "3"), "tol": ("0.01", "50"), "m": ("0.5", "0"), "dt": ("0.2",), "b": ("2",), "s": ("3",), "error_ratio": ("1.5",),
    "dt_inc": ("1.2",), "dt_dec": ("0.4",), "d": ("0.5", "-0.2"), "remove_negative": ("0", "1"), "n": ("0", "3", "x"), "a": ("0", "5", "x"), "name": ("abc",), "o": ("other", "smoothwm"), "threads": ("3", "0"), "rusage": ("use.txt",),
}  # fmt: skip
INFLATION = {
    "iarea": ("0.5",), "itol": ("50", "85"), "in": ("0", "1", "20"), "idt": ("0.3", "5"), "iavgs": ("1", "4", "7"), "inlarea": ("0.5",), "ispring": ("0.2",), "itspring": ("0.1",), "convex": ("0", "0.4"), "spring_norm": ("0", "0.3"), "sphere": ("0", "0.1"),
}  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing names and values", [
        "", "a/lh.i", f"{A} more", "-help", "--help", "-u", "--usage", "-?", "-h", "-U", "--version", "--all-info", "-zzz", f"- {A}", f"-zzz {A}", f"-tol x {A}", "-tol", "-a", "-seed", "-vnum 7", "-rotate 1 2", "-T", "-T a", "-O", "-rusage",
        "a/none lh.o", "a/lh.text lh.o", f"-O none {A}", "w/lh.i lh.o", f"-T none none {A}", f"-q -T a/lh.i none {A}"]),
    "options": ("every option with a value, on the exact way", [exact(f"{SHORT} -{o} {v} {A}") for o, values in FULL.items() for v in values]
        + [exact(f"-seed 1 -q -in 5 -n 2 -a 1 -{o} {v} {A}") for o, values in INFLATION.items() for v in values]),
    # (without a seed FreeSurfer draws by the clock: two runs in different seconds differ)
    "flags": ("the options without a value, and several together", [exact(x if "-seed" in x else f"-seed 1 {x}") for x in (
        *(f"{SHORT} {o} {A}" for o in ("-lm", "-RA", "-left-right-reverse", "-rotate 10 20 30", "-talairach", "-notal", "-L", "-R", "-I -in 9", "-no-vol-geom", "-remove-vol-geom", "-adaptive", "-Anything 3")),
        f"-q -L {A}", f"-q -adaptive -a 1 {A}", f"-q -adaptive -a 16 -n 9 -in 3 {F}", f"-q -adaptive -dt 0.7 -b 0.3 -dt_inc 1.3 -dt_dec 0.33 -a 16 -n 9 -in 3 {F}", f"-q -adaptive -dt 0.595 -error_ratio 1.0005 -a 4 -n 7 -in 3 {H}", f"-seed 1 -m 0.595 -dt 0.595 -n 2 -a 1 {A}", f"-q -m 0.5 -n 3 -a 1 {A}", f"-q -lm -n 3 -a 1 {A}", f"-q -dist 1 -n 1 -a 0 {A}", f"-seed 1 -q -nldist 1 -n 1 -a 0 {A}", f"-q -left-right-reverse -n 2 -a 0 {A}", f"-q -radius 50 -n 2 -a 0 {A}",
        f"-q -remove_negative 1 -n 1 -a 0 {F}", f"{SHORT} -parea 0.1 -nldist 0.2 -spring 0.3 -tspring 0.4 -curv 0.5 -angle 0.6 -nlarea 0.7 {F}", f"{SHORT} -I -in 20 -iavgs 4 -nbrs 3 -avgs 1 {A}", f"MRIS_SPHERE_NEW_BEHAVIOR=1 {SHORT} {F}", f"-expand 0.3 -q -seed 1 -in 3 -n 1 -a 0 {A}",
        f"-seed 1 -I -iarea 0.5 -inlarea 0.5 -ispring 0.2 -itspring 0.1 -spring_norm 0.3 -sphere 0.1 -convex 0.4 -itol 50 -in 40 -n 1 -a 0 {A}")]),
    "unasked": ("options that take the exact way by themselves, no energy told: it then works out only what a step needs", [
        *(f"{SHORT} -{o} {v} {d}" for o in ("dist", "area", "nlarea", "parea", "nldist", "spring", "tspring", "curv", "angle", "nbrs", "radius", "m", "d") for v in FULL[o][:1] for d in (A, F)), *(f"-seed 4 -a 16 {o} {d}" for o in ("-nbrs 3", "-lm", "-RA", "-p 2") for d in (F, H)),
        f"-q -seed 1 -a 16 -radius 90 {F}", f"-q -seed 1 -a 16 -in 20 {H}", "-seed 1 -a 16 -nbrs 3 z/lh.i lh.o", "-seed 1 -vnum 3 1 -n 2 -a 1 -nbrs 1 y/lh.i lh.o"]),
    "surfaces": ("recon-all's two calls and others on every kind of surface: folded, inside out, a ring, quadrangles, vertices at one place", [exact(x) for x in (
        *(f"{o} {d}/{'rh' if d == 'r' else 'lh'}.i lh.o" for d in "aferstzhqm" for o in ("-q -p 6 -a 128 -seed 1234", "-seed 1234 -a 64")), f"-seed 3 {H}", f"-seed 5 -lm -a 4 {H}", f"-seed 5 -m 0.9 -a 4 {H}", f"-seed 2 -a 16 -area 0 {F}",
        f"-seed 2 -a 16 -nlarea 1 -area 0 {F}", f"-seed 2 -a 16 -nbrs 1 {F}", f"-seed 2 -a 16 -remove_negative 0 {F}", "-seed 1 -vnum 3 1 -n 2 -a 1 y/lh.i lh.o")]),
    "transforms": ("the surface moved through a linear transform first (`-t`)", [exact(f"-T {t} v.mgz {SHORT} {A}") for t in sorted(transforms()) if t != "line.lta"] + [exact("-T tal.xfm v.mgz -q -in 3 -n 1 -a 0 -seed 1 r/rh.i lh.o")]),
    "files": ("names, and what cannot be written", [exact(f"-seed 1 -n 1 -a 0 {x}") for x in (
        "a/lh.i a/out", "r/rh.i rh.x.y", "a/lh.i no/lh.o", "a/lh.i lh.o.gii", "a/lh.i lh.o.asc", "./a/lh.i ./lh.o", "a/lh.i a/lh.i")]),
}  # fmt: skip
#: Seeded surfaces of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (250, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface and its original one in the folder, and a line with them."""
    original, inflated, f = pair(rng, int(rng.choice([1, 2])), float(rng.choice([0, 0.5, 2, 6, 15])), float(rng.uniform(0, 0.6)))  # fmt: skip
    f = f[rng.permutation(len(f))]
    size = float(rng.choice([0.2, 1, 3]))
    lay(where / "a", surface(original, f), surface(inflated * size, f))
    quick = rng.random() < 0.35
    words = ["-q"] if quick else []
    words += ["-seed", str(rng.integers(1, 1000)), "-n", str(rng.integers(0, 7)), "-a", str(rng.choice([0, 1, 3, 16, 70]))]  # fmt: skip
    ways = {"-parea": (0, 1), "-spring": (0, 0.5), "-tspring": (0, 0.5), "-curv": (0, 0.5), "-angle": (0, 0.5), "-nlarea": (0.1, 1), "-radius": (30, 150), "-d": (0, 1), "-tol": (0.01, 5)}  # fmt: skip
    if quick:
        words += ["-in", str(rng.integers(0, 30))]
        ways |= {"-convex": (0, 2), "-spring_norm": (0, 1.5), "-sphere": (0, 0.2), "-ispring": (0, 0.5), "-itspring": (0, 0.5), "-idt": (0.1, 2), "-iavgs": (0, 6)}  # fmt: skip
    else:
        ways |= {"-nldist": (0, 0.5), "-dist": (0, 2), "-area": (0, 1), "-avgs": (0, 4), "-nbrs": (1, 3.9), "-m": (0, 1)}  # fmt: skip
        if rng.random() < 0.3:
            words += ["-vnum", str(rng.integers(1, 8)), str(rng.integers(0, 10))]
    if rng.random() < 0.7:
        for name in rng.choice(list(ways), size=rng.integers(1, 4), replace=False):
            words += [str(name), f"{rng.uniform(*ways[name]):.3f}"]
    words += [w for w, p in (("-lm", 0.15), ("-RA", 0.1), ("-left-right-reverse", 0.1)) if rng.random() < p]  # fmt: skip
    line, told = " ".join([*words, "a/lh.i", "lh.o"]), rng.random() < 0.5
    if quick and "-lm" not in words and rng.random() < 0.3:
        line = f"-adaptive -dt {rng.uniform(0.02, 2):.3f} -error_ratio {rng.choice([1, 1.001, 1.03])} {line}"  # fmt: skip
    if told:
        return exact(line)
    # (without the variable, one option at least that recon-all does not give)
    return line if quick else f"-remove_negative 1 {line.replace(' a/lh.i', ' -radius 99 a/lh.i')}" if "-radius" not in line else line  # fmt: skip


# ---------------------------------------------------------------- recon-all's calls

#: recon-all's two calls: the words, the surfaces read, the sphere it kept.
CALLS = {
    "quick": (["-q", "-p", "6", "-a", "128", "-seed", "1234", "../surf/{h}.inflated.nofix", "../surf/{h}.qsphere.nofix"], ["{h}.inflated.nofix"], "{h}.qsphere.nofix"),
    "full": (["-threads", "{n}", "-seed", "1234", "../surf/{h}.inflated", "../surf/{h}.sphere"], ["{h}.inflated", "{h}.smoothwm"], "{h}.sphere"),
}  # fmt: skip
#: How far a sphere of the fast way may lie from FreeSurfer's: twice the farthest of FreeSurfer's own runs with another seed
#: (the specification's item 6), mm on average after the best rotation.
FAR = {"quick": 3.45, "full": 7.09}


def head_call(head: Path, call: str, side: str, threads: int, where: Path, mode: str) -> tuple[Path, list[str]]:  # fmt: skip
    """larmorx's sphere of a recorded head, in a folder of its own, and what went wrong."""
    words, given, left = CALLS[call]
    of = lambda s: s.replace("{h}", side).replace("{n}", str(threads))  # noqa: E731
    for d in ("surf", "scripts"):
        (where / d).mkdir(exist_ok=True)
    for name in map(of, given):
        shutil.copyfile(head / "surf" / name, where / "surf" / name)
    env = {"OMP_NUM_THREADS": str(threads)}
    (code, _, err), _ = larmorx(PROGRAM, [of(w) for w in words], where / "scripts", env, mode)
    return where / "surf" / of(left), [] if code == 0 else [f"status {code}: {err[-300:]}"]


def run_exact(head: Path, call: str, side: str, threads: int, checks: CheckList) -> None:
    """recon-all's call with ``reproduce``: the file it kept, every coordinate and face."""
    with folder(lambda where: None) as at:
        mine, wrong = head_call(head, call, side, threads, at.where, "reproduce")
        if not wrong and told(mine.read_bytes()) != told((head / "surf" / mine.name).read_bytes()):
            wrong = [f"{mine.name} differs"]
    checks(f"{side} {call}, bit for bit", not wrong, detail="; ".join(wrong)[:900])


def run_near(head: Path, call: str, side: str, threads: int, checks: CheckList) -> None:
    """recon-all's call as larmorx makes it by default: how far from the sphere it kept."""
    import nibabel.freesurfer as nf

    with folder(lambda where: None) as at:
        mine, wrong = head_call(head, call, side, threads, at.where, "fix")
        checks(f"{side} {call} ends", not wrong, detail="; ".join(wrong)[:900])
        if wrong:
            return
        (x, f), (y, g) = nf.read_geometry(mine), nf.read_geometry(head / "surf" / mine.name)
    checks(f"{side} {call}: the same faces", bool((f == g).all()))
    u, v = (a / np.linalg.norm(a, axis=1, keepdims=True) for a in (x, y))
    # (the best rotation: Kabsch)
    a, _, b = np.linalg.svd(u.T @ v)
    a[:, -1] *= np.sign(np.linalg.det(a @ b))
    far = float(np.arccos(np.clip(((u @ a @ b) * v).sum(1), -1, 1)).mean() * 100)
    checks(f"{side} {call}: mean distance along the sphere", far <= FAR[call], metric="mm", value=far, threshold=FAR[call])  # fmt: skip
    turned = [int(((np.cross(p[:, 0], p[:, 1]) * p[:, 2]).sum(1) < 0).sum()) for p in (x[f], y[f])]
    if call == "full":
        checks(f"{side} full: folded faces left", turned[0] <= turned[1] + 21, metric="faces", value=turned[0], threshold=turned[1] + 21)  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] in ("exact", "near"):
        what, head, *more = case.payload
        (run_exact if what == "exact" else run_near)(Path(head), *more, checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "lh.inflated.nofix").is_file()]
    # (the smallest first)
    heads.sort(key=lambda h: (h / "surf" / "rh.inflated.nofix").stat().st_size)
    out = LINES_OF.cases(tier)
    for k, h in enumerate(heads[: 1 if tier == "smoke" else None]):
        name, side = h.parent.parent.name, ("rh", "lh")[k % 2]
        for call in ("quick", "full"):
            what = f"recon-all's {call} call on a recorded head"
            out.append(Case(f"near-{call}-{name}", "recorded", what, ("near", os.fspath(h), call, side, 4)))  # fmt: skip
        if tier != "smoke":
            what = "recon-all's quick call on a recorded head, with reproduce"
            out.append(Case(f"exact-quick-{name}", "recorded", what, ("exact", os.fspath(h), "quick", side, 4)))  # fmt: skip
    if tier != "smoke" and heads:
        what = "recon-all's full call on the smallest recorded head, with reproduce"
        out.append(Case("exact-full", "recorded", what, ("exact", os.fspath(heads[0]), "full", "rh", 4)))  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_sphere: the clean room",
        tool="larmorx freesurfer mris_sphere (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_sphere, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            (
                "every option, on the exact way: exit status, standard output (every energy), standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
            (
                "recon-all's calls with `reproduce`",
                "every coordinate and face of the spheres it kept",
            ),
            (
                "recon-all's calls by default",
                "the same faces; on average no farther from FreeSurfer's sphere than twice the farthest of its own seeds (3.45 mm quick, 7.09 mm full); at most 21 "
                "folded faces more. The judgement of the whole is the 72-run trial of `validation/investigations/freesurfer-mris-sphere-compare`",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-sphere.md`, `specs/mris_sphere.md` and runs of FreeSurfer's program. Never run here: `-v`, `-w` and "
        "`-debug` (FreeSurfer's licence check could print the licence file) and `-expand` with `-iavgs` (FreeSurfer's run makes 2^31 steps).",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines (every option, kind of surface and failure), seeded surfaces with seeded options, every energy the program "
            "computes among them, and recon-all's calls on the recorded heads.",
        ],
    )
