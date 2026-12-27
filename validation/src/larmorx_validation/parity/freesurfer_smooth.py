# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_smooth`` (the clean room of crate larmorx-fs-surfaces, written from ``specs/mris_smooth.md``) with FreeSurfer 8.2.0's
program, which is run, never opened.

Each line runs on the small made surfaces of ``mris_curvature``'s suite (:mod:`~larmorx_validation.parity.freesurfer_curvature`);
recon-all's own calls run on copies of the recorded heads' files and are compared with the surfaces it kept. Never ``-v`` nor ``-w``:
FreeSurfer's programs may print their licence file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer import files as fsfiles
from larmorx_validation.parity.freesurfer_curvature import FLAT, SURFACES, make, make_flat, mask
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place import spelled
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-smooth"
PROGRAM = "mris_smooth"


def fill(where: Path) -> None:
    for name, how in SURFACES.items():
        make(where / name, seed=sum(name.encode()), **how)
    for name in FLAT:
        make_flat(where / name, name)
    shutil.copyfile(where / "a/lh.in", where / "a/rh.in")
    shutil.copyfile(where / "a/lh.in", where / "a/surface")


def on(name: str, more: str, output: str = "lh.out") -> str:
    return f"{more} {name}/lh.in {output}".strip()


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, names", [
        "", "--help", "--usage", "-?", "-u", "-help", "-uns", "--version", "--all-info", "--version a/lh.in lh.out", "-n 1 --version a/lh.in lh.out", "-zzz a/lh.in lh.out", "- a/lh.in lh.out", "a/lh.in", "-n 3 a/lh.in", "-n", "-g 20", "-gt", "-a 3 -c", "-area -m",
        "-seed", "-nbrs", "a/lh.none lh.out", "a/lh.in none/lh.out", "a/lh.in lh.out more -n 3", "-N 2 -NW a/lh.in lh.out", "-nfoo 2 -curv k -blub r a/lh.in lh.out", "-seed 12x -nw a/lh.in lh.out", "-area -m 0.5 -d 3 -p 2 -n 1 -nw a/lh.in lh.out"]),
    "surfaces": ("recon-all's two calls and the maps on every kind of surface", [on(h, m) for h in SURFACES for m in ("-nw -seed 1234", "-n 3 -nw -seed 1234", "", "-n 2 -a 3 -normalize -r")]),
    "options": ("averages, neighbourhoods, names, other formats", [
        *(on("a", f"-n {n} -nw") for n in ("0", "1", "25", "150", "-2", "x")), *(on("crushed", f"-nbrs {n} -n 1") for n in ("1", "2", "3", "0", "4")), *(on("a", f"-n 1 -a {a}") for a in ("0", "1", "-3")), on("a", "-r -n 5 -nw"), on("large", "-r -n 0 -nw"),
        "-n 1 a/rh.in rh.out", "-n 1 a/surface out", "-n 1 -c c.mgz -b b.mgz a/lh.in lh.out", on("a", "-n 1 -nw", "lh.out.gii"), on("a", "-n 1 -nw", "lh.out.asc"), on("a", "-n 1", "a/lh.two")]),
    "bends": ("the vertices that bend most alone (-gt)", [on(h, m) for h in ("a", "crushed", "fine") for m in ("-gt 0.9", "-gt 0.5 -d 0 -p 3", "-gt 0.99 -d 2 -p 2", "-gt 1", "-gt 2", "-gt 0.2 -nbrs 1 -p 0")]),
    "drawn": ("the vertices that bend most drawn to their neighbours (-g)", [on(h, m) for h in ("a", "crushed", "few") for m in ("-g 20 2 -n 1 -nw", "-g 5 4 -m 0.5 -n 1", "-g 1 8 -m 0.9 -n 2 -nw -nbrs 3")]),
    "flat": ("surfaces without a fold or a size", [on(h, m) for h in FLAT for m in ("-n 1", "-n 1 -normalize", "-n 1 -a 2 -normalize -r", "-gt 0.9", "-n 0 -r -nw", "-g 5 4 -n 1", "-g 5 4 -n 1 -normalize -r")]),
}  # fmt: skip

#: Seeded surfaces of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (10, 1), "standard": (150, 2)}
#: What may stand in a line, each with its chance.
CHOICES: tuple[tuple[str, float], ...] = (
    ("-n {0:14}", 0.8), ("-nw", 0.4), ("-a {0:12}", 0.4), ("-normalize", 0.3), ("-r", 0.25), ("-nbrs {1:3}", 0.4), ("-gt {0.1:1.0} -p {1:3} -d {0:4}", 0.15), ("-g {0.5:20.0} 2 -n 1", 0.12),
    ("-m {0.0:0.9}", 0.2), ("-c k -b r", 0.15),
)  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A surface in the folder, and a line that smooths it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    how = {"steps": int(rng.choice([1, 2, 3, 4])), "size": float(rng.choice([6.0, 12.0, 25.0, 70.0])), "folds": float(rng.uniform(0, 0.25)), "noise": float(rng.choice([0.0, 0.1, 0.8])), "crush": bool(rng.random() < 0.25)}  # fmt: skip
    make(where / "r", seed=int(rng.integers(1 << 30)), **how)

    def number(low: float, high: float, whole: bool) -> float:
        return rng.integers(low, high + 1) if whole else rng.uniform(low, high)

    more = [spelled(c, number) for c, chance in CHOICES if rng.random() < chance]
    return " ".join([*more, "r/lh.in lh.out"])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask})
#: recon-all's two calls a hemisphere: the options, what is read, what is written.
CALLS = (
    ("-nw -seed 1234", "orig.nofix", "smoothwm.nofix"),
    ("-n 3 -nw -seed 1234", "white.preaparc", "smoothwm"),
)


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head: the surfaces it kept, the lines of its log."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    for side in ("lh", "rh"):
        for words, given, made in CALLS:
            given, made = f"../surf/{side}.{given}", f"../surf/{side}.{made}"
            argv = [*words.split(), given, made]
            said = re.search(rf"\n {re.escape(' '.join([PROGRAM, *argv]))} ?\n(.*?)@#@FSTIME", log, re.S)  # fmt: skip
            for mode in ("reproduce", "fix"):
                with folder(lambda where: None) as at:
                    sub = at.where / head.name
                    for d in ("scripts", "surf"):
                        (sub / d).mkdir(parents=True)
                    shutil.copyfile(head / "scripts" / given, sub / "scripts" / given)
                    (code, out, err), _ = larmorx(PROGRAM, argv, sub / "scripts", {}, mode)
                    wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                    mine = sub / "scripts" / made
                    same = fsfiles.compare(head / "scripts" / made, mine, fsfiles.Context(any_directory=True), name=mine.name) if mine.is_file() else None  # fmt: skip
                    if same is None or not same.same:
                        wrong.append("no surface" if same is None else f"{same.verdict} {same.detail[:300]}")  # fmt: skip
                if not said:
                    wrong.append("the log holds no such call")
                elif sorted(filter(None, said.group(1).splitlines())) != sorted(filter(None, (out + err).splitlines())):  # fmt: skip
                    wrong.append("other lines")
                checks(f"{Path(made).name}, {mode}", not wrong, detail="; ".join(wrong)[:900])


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
    heads = [h for h in recorded() if (h / "surf" / "lh.smoothwm.nofix").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h)))
        for h in (heads[:1] if tier == "smoke" else heads)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_smooth: the clean room",
        tool="larmorx freesurfer mris_smooth (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_smooth, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("recon-all's calls", "every byte of the surfaces but their dates, and every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_smooth.md` and runs of FreeSurfer's program. Not compared: `-w` (snapshots on the way of `-g`) and `-v`, "
        "with which FreeSurfer's licence check may print the licence file; `-v` prints its own line here and nothing about the vertex.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(SURFACES) + len(FLAT)} made surfaces, seeded surfaces with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
