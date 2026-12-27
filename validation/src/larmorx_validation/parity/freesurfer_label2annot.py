# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_label2annot`` (the clean room of crate larmorx-fs-measures, written from
``specs/mris_label2annot.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with one subject made for it: a folded ball, labels that overlap, with values above and below 0, a vertex twice, colour
tables with holes in their numbers. recon-all's own calls are run again on the recorded heads
(:mod:`~larmorx_validation.parity.freesurfer_recorded_calls`). ``--debug`` is never given (with a setting of debugging the
official program can print the licence file).
"""

from __future__ import annotations

import re
import shlex
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-label2annot"
PROGRAM = "mris_label2annot"


def mask(text: str) -> str:
    """The line of the run itself hidden: its folder, the program's name in it, the machine and its user."""
    return re.sub(r"(?m)^(cwd|cmdline|sysname|hostname|machine|user) +.*$", r"\1 *", text)


def label(points: list[tuple]) -> str:
    rows = "".join(f"{v}  {x:.3f}  {y:.3f}  {z:.3f} {s:.10f}\n" for v, x, y, z, s in points)
    return f"#!ascii label  , from subject s vox2ras=TkReg\n{len(points)}\n{rows}"


TABLES = {
    "t": "0  unknown  25 5 25 0\n1  A.x  200 10 30 0\n2  b  10 60 250 0\n5  Cc  70 80 90 0\n7  far  1 2 3 0\n",
    "black": "0  unknown  0 0 0 0\n1  A.x  200 10 30 0\n2  b  10 60 250 0\n5  Cc  70 80 90 0\n",
    "holes": "3  b  10 60 250 0\n9  Cc  70 80 90 10\n",
    "wide": "0  unknown  25 5 25 0\n12  A.x  200 10 30 0\n345  b  10 60 250 0\n1678  Cc  70 80 90 0\n",
    "full": "0  A.x  25 5 25 0\n1  b  10 60 250 0\n2  Cc  1 1 1 0\n",
    "bad": "x y z\n",
}


def fill(where: Path) -> None:
    rng = np.random.default_rng(5)
    u, f = sphere(3)
    n = len(u)
    at = u * (30 + rng.normal(size=n)[:, None])
    for d in ("s/surf", "s/label", "s/mri", "more", "none/surf"):
        (where / d).mkdir(parents=True)
    for hemi in ("lh", "rh"):
        for name in ("orig", "white"):
            (where / f"s/surf/{hemi}.{name}").write_bytes(surface(at, f, 1.0))

    def patch(centre: int, size: float, low: float = 0.0) -> list[tuple]:
        inside = np.flatnonzero(u @ u[centre] > size)
        rng.shuffle(inside)
        return [(int(v), *at[v], float(s)) for v, s in zip(inside, rng.uniform(low, 1, len(inside)), strict=True)]  # fmt: skip

    labels = {"A.x": patch(5, 0.7), "b": patch(80, 0.7), "Cc": patch(40, 0.75, -0.8), "far": [], "nameless": patch(300, 0.9)}  # fmt: skip
    labels["b"] += labels["b"][:4] + labels["A.x"][:9]
    for name, points in labels.items():
        for hemi in ("lh", "rh"):
            (where / f"s/label/{hemi}.{name}.label").write_text(label(points))
        (where / f"more/lh.{name}.label").write_text(label(points[::2]))
    (where / "b.label").write_text(label(labels["b"]))
    (where / "lh.B.LABEL.label").write_text(label(labels["b"]))
    for name, v in (("beyond", n + 4), ("minus", -1)):
        (where / f"lh.{name}.label").write_text(label([*labels["b"][:3], (v, 0, 0, 0, 0.5)]))
    (where / "bb").mkdir()
    for name, v in (("beyond", n + 4), ("minus", -1)):
        (where / f"bb/lh.b.{name}").write_text(label([*labels["b"][:3], (v, 0, 0, 0, 0.5)]))
    for name, text in TABLES.items():
        (where / f"{name}.ctab").write_text(text)
    (where / "s/label/lh.old.annot").write_text("x")


H = "--s s --h lh --ctab t.ctab"
L = "--l s/label/lh.A.x.label --l s/label/lh.b.label --l s/label/lh.Cc.label"
A = "--annot-path ./o.annot"
VALUED = ("s", "subject", "h", "hemi", "sd", "surf", "ctab", "l", "ldir", "a", "annot", "annot-path", "thresh", "offset", "nhits", "prn-ctab")  # fmt: skip
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the help, versions, unknown options, missing values, what is lacking", [
        "", "--help", "--version", "--all-info", "--zz", "-zz", "-", "x", *(f"--{o}" for o in VALUED), "--h lh", "--s s", "--s s --h lh", H, f"{H} --annot a --annot-path b", f"--subject s --ctab t.ctab {A}", "--ctab nosuch", "--ctab bad.ctab --s s --h lh --a x", "--l nosuch", f"{H} {A} {L} --checkopts", f"{H} {A} --ldir-default --checkopts",
        f"{H} {A} {L} --checkopts --nocheckopts --checkopts", f"{H} --a new", f"--s nosuch --h lh --ctab t.ctab {A} {L}", f"--s none --h lh --ctab t.ctab {A} {L}", f"{H} --a old {L}", f"{H} {L} --a new --sd nosuch", "--HELP",
    ]),
    "options": ("the labels and what decides between them", [
        f"{H} {L} --a new", *(f"{H} {L} {A} {o}" for o in ("", "--maxstatwinner", "--maxstatwinner --noverbose", "--noverbose", "--thresh 0.4", "--thresh 0.4 --maxstatwinner", "--thresh x", "--offset 3", "--maxstatwinner --do-unknown-stat", "--maxstatwinner --do-unknown-stat --noverbose", "--maxstatwinner --do-unknown-stat --thresh 0.2",
            "--do-unknown-stat", "--no-unknown", "--no-unknown --maxstatwinner --do-unknown-stat", "--nhits n.mgh", "--prn-ctab p.txt", "--maxstatwinner --nhits n.mgz --prn-ctab p.txt", "--surf white", "--surf nosuch", "--ctab black.ctab", "--ctab holes.ctab", "--dilate-into-unknown b", "--dilate-into-unknown nosuch", "--dilate-into-unknown",
            "--dilate-into-unknown b --no-unknown", "--dilate-into-unknown Cc --ctab black.ctab", "--dilate-into-unknown A.x --maxstatwinner --nhits n.mgh")),
        *(f"--s s --h lh --ctab wide.ctab {L} {A} {o}" for o in ("", "--maxstatwinner --noverbose --prn-ctab p.txt")), f"{H} {A} {' '.join(['--l s/label/lh.b.label'] * 12)}", f"--s s --hemi rh --ctab t.ctab --l s/label/rh.b.label {A}", f"{H} --l lh.b.label --l lh.Cc.label {A}", f"{H} --l b.label {A}", f"{H} --l lh.B.LABEL.label {A}", f"{H} --l s/label/lh.nameless.label {A}", f"{H} --l bb/lh.b.beyond {A}", f"{H} --l bb/lh.b.minus {A}", f"{H} --l s/label/lh.far.label {A}", f"{H} --l s/label/lh.b.label --l s/label/lh.b.label {A}",
        f"{H} --l s/label/lh.b.label --annot-path ./o.mgz", f"{H} --l s/label/lh.b.label --annot-path ./o.gii", f"{H} --l s/label/lh.b.label --annot-path no/o.annot", f"{H} --l s/label/lh.b.label {A} --nhits no/n.mgh", f"{H} --l s/label/lh.b.label {A} --prn-ctab no/p", f"{H} --l s/label/lh.b.label --a sub/new", f"{H} --l s/label/lh.b.label --a new.mgz", *(f"--s s --h lh --ctab holes.ctab --l s/label/lh.b.label --l s/label/lh.Cc.label {A} {o}" for o in ("", "--maxstatwinner --do-unknown-stat", "--dilate-into-unknown b", "--no-unknown", "--prn-ctab p.txt")),
    ]),
    "table": ("the labels that the table names", [
        *(f"--s s --h {h} --ctab {t}.ctab {d} {A}" for h in ("lh", "rh") for t in ("t", "black", "holes", "wide") for d in ("--ldir s/label", "--ldir-default")), f"{H} --ldir more {A}", f"{H} {A}", f"{H} --ldir nosuch {A}", f"--s s --h lh --ctab full.ctab --ldir-default {A}",
        f"{H} --ldir-default {A} --maxstatwinner --prn-ctab p.txt", f"{H} --ldir-default {A} --dilate-into-unknown b --no-unknown",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (20, 1), "standard": (200, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """Labels of random patches with random values and a call on them."""
    from nibabel.freesurfer import read_geometry

    at, _ = read_geometry(where / "s/surf/lh.orig")
    u = at / np.linalg.norm(at, axis=1)[:, None]
    names = ["A.x", "b", "Cc", "far"]
    words = [f"--s s --h lh {A} --ctab {rng.choice(['t', 'wide', 'black'])}.ctab"]
    for name in names[: rng.integers(1, 4)]:
        inside = np.flatnonzero(u @ u[rng.integers(len(u))] > rng.uniform(0.3, 1))
        rng.shuffle(inside)
        values = np.round(rng.uniform(rng.choice([0, 0, -1]), 1, len(inside)), int(rng.integers(1, 6)))  # fmt: skip
        (where / f"r/lh.{name}.label").parent.mkdir(exist_ok=True)
        (where / f"r/lh.{name}.label").write_text(label([(int(v), *at[v], float(s)) for v, s in zip(inside, values, strict=True)]))  # fmt: skip
        words.append(f"--l r/lh.{name}.label")
    for w, p in (("--maxstatwinner", 0.6), ("--do-unknown-stat", 0.3), ("--noverbose", 0.4), ("--no-unknown", 0.3), (f"--thresh {rng.uniform(-0.5, 1):.2f}", 0.3), ("--nhits n.mgh", 0.4), ("--dilate-into-unknown b", 0.15)):  # fmt: skip
        if rng.random() < p and (w != "--dilate-into-unknown b" or len(words) > 2):
            words.append(w)
    return " ".join(words)


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    return f"SUBJECTS_DIR=. FREESURFER_HOME={home} FREESURFER_SEED=7 {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
CALLED["messages"][1].append(f"{H} {A} {L}")
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"mask": mask, "aborts": True})


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        freesurfer_recorded_calls.run(PROGRAM, case, checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    return LINES_OF.cases(tier) + freesurfer_recorded_calls.cases(tier)


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_label2annot: the clean room",
        tool="larmorx freesurfer mris_label2annot (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mris_label2annot, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_label2annot.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, kind of label and failure) and seeded labels with seeded calls: exit status, both streams and the files written.",
        ],
    )  # fmt: skip
