# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_jacobian`` (the clean room of crate larmorx-fs-measures, written from ``specs/mris_jacobian.md``) with FreeSurfer
8.2.0's program, which is run, never opened.

Each line runs in a folder with surfaces made for it: a folded ball, its sphere, surfaces with flat and with turned faces, with a coordinate that is
no number. recon-all's own calls are run again on the recorded heads
(:mod:`~larmorx_validation.parity.freesurfer_recorded_calls`). ``-v`` is never given (FreeSurfer's licence check takes it
for a level of debugging).
"""

from __future__ import annotations

import shlex
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_recorded_calls
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_inflate import folded, gifti, sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-jacobian"
PROGRAM = "mris_jacobian"


def make(where: Path, rng: np.random.Generator, name: str, steps: int, noise: float) -> None:
    """A folded ball ``lh.<name>`` and its sphere ``lh.<name>.sphere``, some of the sphere's faces turned over by noise."""
    at, f = folded(rng, steps, float(rng.uniform(0, 0.3)), 0.1)
    u, _ = sphere(steps)
    ball = u + rng.normal(size=u.shape) * noise
    ball *= rng.uniform(1, 110) / np.linalg.norm(ball, axis=1)[:, None]
    (where / f"lh.{name}").write_bytes(surface(at, f, 1.0))
    (where / f"lh.{name}.sphere").write_bytes(surface(ball, f, 1.0))


def fill(where: Path) -> None:
    rng = np.random.default_rng(8)
    make(where, rng, "a", 3, 0.02)
    make(where, rng, "b", 4, 0.0)
    at, f = folded(rng, 3, 0.1, 0.1)
    u, _ = sphere(3)
    flat = np.round(at / 9) * 9
    (where / "rh.flat").write_bytes(surface(flat, f, 1.0))
    (where / "rh.point").write_bytes(surface(at * 0, f, 1.0))
    for name, v in (("nan", np.nan), ("inf", np.inf)):
        bad = u * 100
        bad[17, 1] = v
        (where / f"lh.{name}").write_bytes(surface(bad, f, 1.0))
    (where / "lh.g.gii").write_bytes(gifti(at, f))
    (where / "text.asc").write_text(f"#!ascii version of lh.x\n{len(at)} {len(f)}\n" + "".join(f"{x:.6f} {y:.6f} {z:.6f} 0\n" for x, y, z in at) + "".join(f"{a} {b} {c} 0\n" for a, b, c in f))  # fmt: skip


A = "lh.a lh.a.sphere"
LINES: dict[str, tuple[str, list[str]]] = {
    "calls": ("the areas' ratio, its logarithm and its inverse, with and without the whole areas", [
        f"{A} lh.out", *(f"{o} {A} lh.out" for o in ("-log", "-invert", "-noscale", "-LOG -Invert", "-noscale -log -invert", "-n", "-Nothing", "-invert -log -N")), "lh.b lh.b.sphere lh.out", "-log lh.b lh.b.sphere lh.out", "lh.a.sphere lh.a lh.out", "-invert lh.a.sphere lh.a lh.out", f"{A} lh.out more", f"{A} out.mgh", f"{A} lh.out.gii", f"{A} out.asc",
        f"{A} sub/lh.out", f"{A} out", "rh.flat lh.a rh.out", "lh.a rh.flat lh.out", "-log lh.a rh.flat lh.out", "-invert lh.a rh.flat lh.out", "-noscale rh.point lh.a rh.out", "lh.a rh.point lh.out", "-log rh.point rh.point lh.out", "lh.g.gii lh.a.sphere lh.out", "lh.a lh.g.gii lh.out", "text.asc lh.a lh.out", "lh.a text.asc lh.out", "lh.a lh.a lh.out",
    ]),
    "messages": ("the command line and files that cannot be read", [
        "", "-help", "--help", "-usage", "--usage", "-?", "-h", "-u", "-version", "--version", "---version", "--all-info", f"--version {A} lh.out", "-x", "-", "--", "-lo", "-noscale", A, f"-log {A}", "nosuch lh.a lh.out", "lh.a nosuch lh.out", "lh.a lh.b.sphere lh.out", "lh.nan lh.a lh.out", "lh.a lh.nan lh.out", "lh.a lh.inf lh.out", "lh.inf lh.a lh.out", "-Usage", "-hello",
    ]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (10, 1), "standard": (150, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A ball and a sphere of its own and a call on them."""
    make(where, rng, "r", int(rng.integers(2, 5)), float(rng.choice([0, 0.01, 0.05, 0.3])))
    words = [w for w, p in (("-log", 0.4), ("-invert", 0.4), ("-noscale", 0.3)) if rng.random() < p]
    names = ["lh.r", "lh.r.sphere"]
    if rng.random() < 0.3:
        names.reverse()
    return " ".join([*words, *names, "lh.out"])


def _here(line: str) -> str:
    home = shlex.quote(freesurfer_env().get("FREESURFER_HOME", ""))
    return f"SUBJECTS_DIR=. FREESURFER_HOME={home} {line}"


def _drawn(rng: np.random.Generator, where: Path) -> str:
    return _here(draw(rng, where))


CALLED = {k: (what, [_here(x) for x in lines]) for k, (what, lines) in LINES.items()}
LINES_OF = Lines(PROGRAM, fill, CALLED, RANDOM, _drawn, {"aborts": True})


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
        title="FreeSurfer mris_jacobian: the clean room",
        tool="larmorx freesurfer mris_jacobian (the clean room, crates/larmorx-fs-measures)",
        reference="FreeSurfer 8.2.0's mris_jacobian, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the file written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0 and the last bit of a logarithm, or the spec's answer with the defect named"),
            ("recon-all's calls", "every file it left, in both modes"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_jacobian.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in CALLED.values())} chosen lines (every option, format and failure) and seeded surfaces with seeded calls: exit status, both streams and the file written.",
        ],
    )  # fmt: skip
