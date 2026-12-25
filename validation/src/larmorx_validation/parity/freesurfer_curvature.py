# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_curvature`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/freesurfer-mris-curvature.md`` and ``specs/mris_curvature.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs on small made surfaces (a ball with folds, noise and corners on top of each other) with a sphere and another surface
beside them; recon-all's own calls run on copies of the recorded heads' files and are compared with the maps and the lines it kept.
Never ``-v``: FreeSurfer's programs may print their licence file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

import nibabel.freesurfer as nf
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place import spelled
from larmorx_validation.parity.freesurfer_place_heads import ball, radius
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-curvature"
PROGRAM = "mris_curvature"
#: The name's hemisphere, where FreeSurfer's message holds memory.
MEMORY = ("FS-1605",)
#: What FreeSurfer crashes on, reading and writing outside a list, and larmorx refuses in both modes.
CRASHES = ("FS-976",)

#: The made surfaces: how fine the ball is, its radius in mm, its folds, its noise, whether some corners lie on others.
SURFACES: dict[str, dict] = {
    "a": {"steps": 3},
    "fine": {"steps": 4, "size": 20.0, "folds": 0.2},
    "large": {"steps": 3, "size": 60.0, "noise": 1.0},
    "crushed": {"steps": 3, "crush": True, "noise": 0.4},
    "few": {"steps": 1},
    "smooth": {"steps": 3, "folds": 0.0, "noise": 0.0},
}


def make(home: Path, seed: int, steps: int = 3, size: float = 12.0, folds: float = 0.12, noise: float = 0.15, crush: bool = False) -> None:  # fmt: skip
    """``lh.in`` in ``home``, with ``lh.sphere`` and ``lh.smoothwm`` of the same faces beside it."""
    r = np.random.default_rng(seed)
    home.mkdir(parents=True)
    v, f = ball(steps)
    far = radius(v, size, folds)[:, None]
    at = v * far + noise * (r.random(v.shape) - 0.5)
    if crush:
        some = r.integers(6, len(v), max(len(v) // 40, 2))
        at[some] = at[some - 1] + 1e-3 * (r.random((len(some), 3)) - 0.5)
        at[r.integers(6, len(v), max(len(v) // 40, 2))] += 1.5 * (r.random(3) - 0.5)
    for name, x in (("in", at), ("sphere", v * 100.0), ("smoothwm", 0.97 * v * far)):
        nf.write_geometry(home / f"lh.{name}", x, f, create_stamp="made by freesurfer_curvature.py")


def fill(where: Path) -> None:
    for name, how in SURFACES.items():
        make(where / name, seed=sum(name.encode()), **how)
    (where / "bad").mkdir()
    (where / "bad" / "lh.text").write_text("hello\n")
    shutil.copyfile(where / "a/lh.in", where / "a/nodot")
    shutil.copyfile(where / "a/lh.in", where / "a/rh.in.more")
    shutil.copyfile(where / "a/lh.in", where / "bad/lh.alone")


KINDS = "-diff -ratio -contrast -neg -max -min -stretch"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, names", [
        "", "-?", "-u", "--help", "-help", "--usage", "-Usage", "--version", "--all-info", "---version", "--version a/lh.in", "-x a/lh.in", "- a/lh.in", "-w", "-suffix", "-w -n -a 2", "-a", "-nbrs", "-thresh", "-distances 3", "-distances", "-distance", "-seed", "-nparam",
        "-w a/lh.none", "-w bad/lh.text", "-w a/nodot", "a/rh.in.more -w", "a/lh.in more -w", "-a 3 a/lh.in -a", "-nparam a/lh.in#3 -w", "-nparam -w a/lh.in", "-nparam -n#4 -w a/lh.in", "-Normal -White a/lh.in", "-seed 12x a/lh.in", "-seed x a/lh.in", "-seed -5 a/lh.in"]),
    "maps": ("the maps on every kind of surface", [f"{m} {h}/lh.in" for h in SURFACES for m in ("-w", f"{KINDS} -suffix .s", f"-a 2 -n {KINDS} -w", "-n -median -a 1 -mgz -w -max")]),
    "sizes": ("neighbourhoods of other sizes", [f"-nbrs {n} -w {h}/lh.in" for h in ("a", "crushed") for n in ("1", "2", "3", "x", "-1", "0", "4")]),
    "share": ("the extremes cut", [f"-thresh {t} -w {h}/lh.in" for h in ("a", "crushed", "few", "smooth") for t in ("0", ".5", ".9", ".999", "1", "2", "-0.5", "x")]),
    "sampled": ("neighbours drawn from far rings", [
        "-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10 fine/lh.in", *(f"-seed {s} -distances {d} -w {h}/lh.in" for h, s, d in (("a", 1, "4 3"), ("a", 2, "12 1"), ("fine", 3, "7 6"), ("large", 4, "10 25"), ("crushed", 5, "6 10"), ("few", 6, "5 2"), ("a", 7, "0 5"), ("a", 8, "3 0"), ("a", 9, "1 5"), ("smooth", 10, "9 8"))),
        "-seed 1 -VNum 3 4 -thresh .9 -w a/lh.in", "-seed 1 -distances 100 3 -w a/lh.in", "-seed 1 -distances 200 3 -w a/lh.in", "-seed 1 -distances 5 -3 -w a/lh.in", "-distances 3 3 -seed 5 -w a/lh.in"]),
    "sphere": ("neighbours by their distance on the sphere", [*(f"-distance {d} -w {h}/lh.in" for h, d in (("a", 3), ("a", 0.5), ("a", 0), ("a", "x"), ("fine", 4.5), ("large", 20), ("crushed", 5))), "-distance 5 -w bad/lh.alone", "-stretch bad/lh.alone", "-seed 2 -distances 4 3 -distance 4 -w a/lh.in"]),
    "names": ("other places and names", ["-mgh -w -suffix .more.x a/lh.in", "--MGZ -w a/lh.in", "-suffix /none/x -w a/lh.in", "-suffix /none/x -diff a/lh.in", "-w ./a/../a/lh.in"]),
}  # fmt: skip

#: Seeded surfaces of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (250, 2)}
#: What may stand in a line, each with its chance.
CHOICES: tuple[tuple[str, float], ...] = (
    ("-w", 0.8), ("-n", 0.35), ("-median", 0.2), ("-a {0:6}", 0.35), ("-nbrs {1:3}", 0.35), ("-thresh {0.3:1.0}", 0.3), ("-thresh -1", 0.05), ("-mgz", 0.1), ("-suffix .s", 0.1),
    ("-distances {1:11} {1:12}", 0.35), ("-distance {0.5:9.0}", 0.2), *((k, 0.12) for k in ["-diff", "-ratio", "-contrast", "-neg", "-max", "-min"]),
)  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface in the folder, and a line that measures it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    how = {"steps": int(rng.choice([1, 2, 3, 4])), "size": float(rng.choice([6.0, 12.0, 25.0, 70.0])), "folds": float(rng.uniform(0, 0.25)), "noise": float(rng.choice([0.0, 0.1, 0.8])), "crush": bool(rng.random() < 0.25)}  # fmt: skip
    make(where / "r", seed=int(rng.integers(1 << 30)), **how)

    def number(low: float, high: float, whole: bool) -> float:
        return rng.integers(low, high + 1) if whole else rng.uniform(low, high)

    more = [spelled(c, number) for c, chance in CHOICES if rng.random() < chance]
    return " ".join([f"-seed {rng.integers(1, 1 << 20)}", *more, "r/lh.in"])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"memory": MEMORY, "crashes": CRASHES})
#: recon-all's two calls a hemisphere.
CALLS = (
    ("-w -seed 1234", "white.preaparc"),
    ("-seed 1234 -thresh .999 -n -a 5 -w -distances 10 10", "inflated"),
)


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head: the maps it kept, the lines of its log."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    for side in ("lh", "rh"):
        for words, name in CALLS:
            given = f"{side}.{name}"
            call = f"{PROGRAM} {words} {given}"
            said = re.search(rf"\n {re.escape(call)} \n(.*?done\.\n)@#@FSTIME", log, re.S)
            for mode in ("reproduce", "fix"):
                with folder(lambda where: None) as at:
                    shutil.copyfile(head / "surf" / given, at.where / given)
                    argv = [*words.split(), given]
                    (code, out, err), _ = larmorx(PROGRAM, argv, at.where, {}, mode)
                    wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                    for letter in "KH":
                        mine, kept = at.where / f"{given}.{letter}", head / "surf" / f"{given}.{letter}"  # fmt: skip
                        if not mine.is_file() or mine.read_bytes() != kept.read_bytes():
                            wrong.append(f"{mine.name} differs")
                if not said:
                    wrong.append("the log holds no such call")
                elif sorted(filter(None, said.group(1).splitlines())) != sorted(filter(None, (out + err).splitlines())):  # fmt: skip
                    wrong.append("other lines")
                checks(f"{given}, {mode}", not wrong, detail="; ".join(wrong)[:900])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "lh.inflated.K").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h)))
        for h in (heads[:1] if tier == "smoke" else heads)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_curvature: the clean room",
        tool="larmorx freesurfer mris_curvature (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_curvature, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("recon-all's calls", "every byte of the maps and every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-curvature.md`, `specs/mris_curvature.md` and runs of FreeSurfer's program. "
        "Not in it yet, refused by name: `-p` (patches), `-param`, and the `-curvs`, `-H`, `-K`, `-k1`, `-k2`, `-k1k2` volumes.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(SURFACES)} made surfaces, seeded surfaces with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
