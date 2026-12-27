# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_curvature_stats`` (the clean room of crate larmorx-fs-measures, written from ``specs/mris_curvature_stats.md``) with
FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with one subject made for it: a folded ball, curvature files of eighths and of any numbers, with a NaN, an infinity,
one too short; labels of a part, of one vertex, of none, with points that name no vertex; a ball of twelve vertices, an open sheet. recon-all's own
calls are run again on the recorded heads (:mod:`~larmorx_validation.parity.freesurfer_recorded_calls`). ``-v`` is never given (FreeSurfer's
licence check takes it for a level of debugging).
"""

from __future__ import annotations

import re
import shlex
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import folded, sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.freesurfer_paint import curvature
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-curvature-stats"
PROGRAM = "mris_curvature_stats"


def label(points: list[tuple], subject: str = "s") -> str:
    rows = "".join(f"{v}  {x:.3f}  {y:.3f}  {z:.3f} {s:.10f}\n" for v, x, y, z, s in points)
    return f"#!ascii label  , from subject {subject} vox2ras=TkReg\n{len(points)}\n{rows}"


def sheet(n: int) -> tuple[np.ndarray, np.ndarray]:
    """An open sheet of n x n vertices, waves on it."""
    i, j = np.meshgrid(np.arange(n), np.arange(n), indexing="ij")
    at = np.stack([i, j, np.sin(i / 3) + np.cos(j / 2)], 2).reshape(-1, 3) * 2.0
    a = (i * n + j)[:-1, :-1].ravel()
    return at, np.concatenate([np.stack([a, a + n, a + n + 1], 1), np.stack([a, a + n + 1, a + 1], 1)])  # fmt: skip


def fill(where: Path) -> None:
    rng = np.random.default_rng(85)
    surf, labels = where / "sd/s/surf", where / "sd/s/label"
    for d in (surf, labels, where / "sd/small/surf", where / "sd/open/surf", where / "sd/bare/surf", where / "out"):  # fmt: skip
        d.mkdir(parents=True)
    at, f = folded(rng, 3, 0.25, 0.1)
    n = len(at)
    for hemi in ("lh", "rh"):
        (surf / f"{hemi}.smoothwm").write_bytes(surface(at, f, 1.0))
        (surf / f"{hemi}.curv").write_bytes(curvature(np.round(rng.normal(size=n) * 8) / 8, len(f)))
        (surf / f"{hemi}.sulc").write_bytes(curvature(rng.normal(size=n) * 5, len(f)))
    (surf / "lh.white").write_bytes(surface(at * 1.1, f, 1.0))
    ball, _ = sphere(3)
    (surf / "lh.ball").write_bytes(surface(ball * 40, f, 1.0))
    values = {"one": np.ones(n), "zero": np.zeros(n), "minus": -np.abs(rng.normal(size=n)), "large": rng.normal(size=n) * 1e6, "short": rng.normal(size=n - 9), "steps": np.arange(n) % 7 - 3.0, "hundredths": np.round(rng.uniform(-0.7, 0.7, n), 2)}  # fmt: skip
    values["nan"] = rng.normal(size=n)
    values["nan"][[0, 40]] = np.nan
    values["inf"] = rng.normal(size=n)
    values["inf"][9] = np.inf
    for name, v in values.items():
        (surf / f"lh.{name}").write_bytes(curvature(np.asarray(v, float), len(f)))
    (surf / "lh.text").write_text("no numbers\n")
    part = np.flatnonzero(at[:, 2] > 5)
    points = [(int(v), *at[v], float(rng.uniform())) for v in part if v]
    (labels / "lh.part.label").write_text(label(points))
    (labels / "lh.lone.label").write_text(label(points[3:4]))
    (labels / "lh.none.label").write_text(label([]))
    loose = [(-1, *(np.array(q[1:4]) + 0.2), 0.0) for q in points[:30]] + points[40:60]
    loose += [(-1, 500.0, 0.0, 0.0, 0.0), (n + 3, *points[70][1:4], 0.0)]
    (labels / "lh.loose.label").write_text(label(loose))
    (where / "here.label").write_text(label(points[::2]))
    small, g = sphere(0)
    (where / "sd/small/surf/lh.smoothwm").write_bytes(surface(small * 9, g, 1.0))
    (where / "sd/small/surf/lh.curv").write_bytes(curvature(np.arange(12.0) / 4, 20))
    flat, h = sheet(9)
    (where / "sd/open/surf/lh.smoothwm").write_bytes(surface(flat, h, 1.0))
    (where / "sd/open/surf/lh.curv").write_bytes(curvature(np.arange(81.0) / 8 - 5, len(h)))
    (where / "old.txt").write_text("a line\n")
    # (800 vertices: one is an eighth of a hundredth, halfway between two printed shares)
    wide, h = sheet(40)
    kept = (h < 800).all(1)
    (where / "sd/half/surf").mkdir(parents=True)
    (where / "sd/half/surf/lh.smoothwm").write_bytes(surface(wide[:800], h[kept], 1.0))
    for k in (1, 3, 5, 7, 401, 603):
        v = np.where(np.arange(800) < k, 1.0, -1.0)
        (where / f"sd/half/surf/lh.p{k}").write_bytes(curvature(v, int(kept.sum())))


T = "s lh curv"
LONG = ("lowPassFilter", "highPassFilter", "lowPassFilterGaussian", "highPassFilterGaussian", "postScale", "filterLabel")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, what is lacking", [
        "", "-u", "-?", "-U", "--version", "--all-info", f"--version {T}", "--help", f"--help {T}", f"--nonsense {T}", f"-x {T}", "-k 3", "-", "s", "s lh", f"-t {T}", "-y", "-r",
        *(f"--{o}" for o in LONG), *(f"-{o}" for o in "ofacdeshpbijzql"), "-h 0", "-h x", "-h 3.7", f"-p 0 {T}", "-lookhere", "nobody lh curv", "s xh curv", "s lh nosuch", "s lh curv nosuch sulc", "s lh text curv", "s lh short curv", f"-f nosuch {T}", f"-f -x {T}", f"-l nosuch {T}",
        f"SUBJECTS_DIR=nosuch {T}",
    ]),
    "files": ("curvature files: read, averaged, scaled, normalized", [
        T, "s lh curv sulc", "s rh curv", "s lh one", "s lh zero", "s lh minus", "s lh large", "s lh nan", "s lh inf", "s lh steps", "half lh p1 p3 p5 p7 p401 p603", *(f"{o} s lh curv sulc" for o in ("-m", "-n", "-n -m", "-a 1", "-a 5 -m", "-a -3", "-a x", "-c 2.5", "-c 0 -m", "-c -1 -m", "-d -2 -e 3", "-d -2", "-e 3", "-d 3 -e -2 -m", "-c 2 -d 0 -e 1 -n -m", "-s 4")),
        *(f"-m s lh {c}" for c in ("one", "zero", "minus", "nan", "inf", "steps", "large")), *(f"-n s lh {c}" for c in ("one", "nan", "inf", "steps")), f"-f white {T}", f"-fwhite white {T}", f"-m --postScale 3 {T}", f"--postScale x {T}", f"-z 5 -m {T}", "-z 0 -m s lh one", f"-z 5000 {T}", f"-z 641 -m {T}", "-d -1 -e 1 s lh one", "-c 2 s lh nan", "--vertexAreaNormalize -m s lh curv", "--vertexAreaWeigh -n -m --writeCurvatureFiles s lh curv", "--vertexAreaNormalizeFrac --writeCurvatureFiles -c 2 s lh curv sulc", "--vertexAreaWeighFrac -d 0 -e 2 --writeCurvatureFiles s lh curv",
    ]),
    "surface": ("the surface's own curvatures", [
        "-G s lh", "-G s lh curv", "-g -m s lh curv sulc", "-G --shapeIndex s lh", "-G --continuous s lh", "-G --continuous --shapeIndex -m s lh curv", "-G --discrete s lh", "-G --continuous --discrete s lh", "-G --signedPrincipals -m s lh", "-G --signedPrincipals --shapeIndex -m s lh curv",
        *(f"-G -m --{w} s lh" for w in ("vertexAreaNormalize", "vertexAreaWeigh", "vertexAreaNormalizeFrac", "vertexAreaWeighFrac")), "-G --vertexAreaNormalize --vertexAreaWeigh --vertexAreaNormalizeFrac --vertexAreaWeighFrac s lh", "-G -a 3 -n -m s lh curv", "-G -c 3 -m s lh curv", "-G --postScale 0.5 s lh", "-G -m -f ball s lh", "-G -f white s lh curv", "-G -m s lh nosuch",
        "-G -m small lh", "-m small lh curv", "-G -m open lh", "-G --continuous -m open lh curv", "-G -z 3 -m s lh curv", "-G -z 3 -m s lh",
    ]),
    "written": ("the table in a file, the curvatures' files", [
        f"-o out/t.txt {T}", f"-o old.txt {T}", "-o t.txt -m --writeCurvatureFiles -G -F smoothwm s lh curv sulc", "-o out/t -G -m --shapeIndex s lh", "-o no/t.txt s lh curv", f"--writeCurvatureFiles {T}", "--writeCurvatureFiles -G s lh", "-o t -c 2 s lh curv sulc", "-o t -n s lh curv", "-o t -d 0 -e 1 s lh curv", "-o t -c 2 -d 0 -e 1 -n s lh curv", "-o t -G -l lh.part s lh curv", "-o t -G --continuous s lh curv", "-o sd s lh curv",
    ]),
    "label": ("a label's vertices alone", [
        *(f"-l {q} {o} s lh curv" for q in ("lh.part", "lh.lone", "lh.none", "lh.loose", "./here.label", "lh.part.label", "part") for o in ("", "-m")), "-l lh.part -G -m s lh", "-l lh.none -G s lh", "-l lh.none -G --continuous s lh curv", "--highPassFilter 99 -G -m s lh curv sulc", "-l lh.part -G -m s lh curv sulc", "-l lh.part --regionalPercentages s lh curv", "-l lh.lone -G s lh curv", "-l lh.part -a 2 -n -m s lh curv", "-l lh.part -c 2 -m s lh curv", "-l lh.loose -G -m s lh", "-l lh.part --filterLabel out/f.label s lh curv", "--filterLabel out/f.label s lh curv", "-l lh.part --filterLabel no/f.label s lh curv", "--filterLabel f.label -G s lh",
    ]),
    "filters": ("vertices left out by their values", [
        *(f"--{o} {x} {m} s lh curv" for o in LONG[:4] for x in ("0.5", "-0.5", "0") for m in ("", "-m")), "--lowPassFilter 1 --highPassFilter 0.25 -m s lh curv sulc", "--lowPassFilter 1 -G -m s lh", "--lowPassFilter 1 -G -m s lh curv", "--highPassFilter 1 -G s lh curv sulc", "--lowPassFilterGaussian 0.01 -G -m s lh curv", "--highPassFilterGaussian 0.001 -G s lh", "--lowPassFilter 1 --regionalPercentages -m s lh curv", "--lowPassFilter 0.7 -l lh.part -m s lh curv sulc", "--lowPassFilter 1 s lh nan", "--lowPassFilter 1 --filterLabel f.label s lh curv", "--lowPassFilter x s lh curv", "--highPassFilter 99 -m s lh curv", "--lowPassFilter 1 -c 2 -n -m s lh curv",
    ]),
    "histograms": ("histograms", [
        *(f"{h} s lh {c}" for h in ("-h 5", "-p 5", "-h 1", "-h 100") for c in ("curv", "sulc", "steps", "one", "large", "minus")), *(f"-h 6 {o} s lh curv" for o in ("-b 0.5", "-b 3", "-b 0", "-b -1", "-i -1", "-j 1", "-i -1 -j 1", "-i -99", "-j 99", "-i 2 -j 1", "-i 1 -j -1", "-q 1", "-q 0", "-q -1", "-q 100", "-n", "-c 2", "-o t", "-o t -n", "-o t -c 2", "-o t -d 0 -e 1", "-m")),
        "-h 6 -G s lh", "-p 9 -G --shapeIndex -o t s lh curv", "-h 6 -G -o t s lh", "-h 6 -l lh.part s lh curv", "-p 6 -l lh.part -o t s lh curv", "-h 6 --lowPassFilter 1 s lh curv", "-h 6 -G --continuous -o t s lh curv sulc", "-h 6 s lh nan", "-h 6 s lh inf", "-h 50 -q 3 s lh sulc", *(f"-h {n} {q} s lh hundredths" for n in (7, 14, 30) for q in ("", "-q 0", "-q 1")), "-p 4 -o no/t s lh curv",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (15, 1), "standard": (200, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A folded ball with curvatures and a label of its own, and a call on it."""
    surf = where / "sd/r/surf"
    surf.mkdir(parents=True, exist_ok=True)
    (where / "sd/r/label").mkdir(exist_ok=True)
    at, f = folded(rng, int(rng.integers(2, 5)), float(rng.uniform(0, 0.4)), 0.1)
    (surf / "lh.smoothwm").write_bytes(surface(at, f, 1.0))
    for name in ("curv", "sulc"):
        v = rng.normal(size=len(at)) * rng.choice([0.1, 1, 9])
        (surf / f"lh.{name}").write_bytes(
            curvature(np.round(v, int(rng.integers(1, 7))) + 0.0, len(f))
        )
    part = np.flatnonzero(at @ rng.normal(size=3) > rng.uniform(-20, 20))
    (where / "sd/r/label/lh.l.label").write_text(label([(int(v), *at[v], 0.0) for v in part], "r"))
    x = lambda a, b: f"{rng.uniform(a, b):.3f}"  # noqa: E731
    choices = [
        ("-m", 0.5), ("-G", 0.5), ("-n", 0.2), (f"-a {rng.integers(0, 6)}", 0.2), (f"-c {x(-2, 3)}", 0.15), (f"-d {x(-3, 0)} -e {x(0, 3)}", 0.15), ("-l lh.l", 0.3), (f"--lowPassFilter {x(0, 3)}", 0.2), (f"--highPassFilter {x(0, 1)}", 0.2), (f"--lowPassFilterGaussian {x(0, 0.1)}", 0.1),
        ("--regionalPercentages", 0.2), ("--shapeIndex", 0.2), ("--continuous", 0.3), ("--signedPrincipals", 0.2), ("--vertexAreaNormalize", 0.1), ("--vertexAreaWeighFrac", 0.1), (f"--postScale {x(0, 3)}", 0.1), (f"-h {rng.integers(1, 30)}", 0.2), (f"-p {rng.integers(1, 30)}", 0.1), ("-o t", 0.3), ("--writeCurvatureFiles", 0.2), ("--filterLabel f.label", 0.1), (f"-q {rng.integers(0, 9)}", 0.1),
    ]  # fmt: skip
    words = [w for w, p in choices if rng.random() < p]
    files = ["curv", "sulc"][: rng.integers(0, 3)]
    return " ".join([*words, "r", "lh", *files])


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    sd = "" if line.startswith("SUBJECTS_DIR=") else "SUBJECTS_DIR=sd "
    return f"{sd}FREESURFER_HOME={home} {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["messages"][1].append(T)
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"aborts": True})


def corrected(text: str) -> str:
    """FreeSurfer's warnings of extremes that are not the map's (FS-375), which larmorx has no reason for by default, hidden."""
    return re.sub(r"(?m)^WARN:.*\n", "", text)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        freesurfer_recorded_calls.run(PROGRAM, case, checks, near=(freesurfer_recorded_calls.SHARE, 0.1), corrected=corrected)  # fmt: skip
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return LINES_OF.cases(tier) + freesurfer_recorded_calls.cases(tier)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_curvature_stats: the clean room",
        tool="larmorx freesurfer mris_curvature_stats (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mris_curvature_stats, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0 and the last bits that correctly rounded angles give, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left with `reproduce`, by default at most one line in ten of the table with other last digits, and some hundred curvatures; every line it said, but by default the warnings of FS-375"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_curvature_stats.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, kind of curvature, label and failure) and seeded surfaces with seeded calls: exit status, both streams and the files written.",
        ],
    )  # fmt: skip
