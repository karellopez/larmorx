# SPDX-License-Identifier: Apache-2.0
"""The checker by value put to the test (README.md): Workbench's own answers for drawn lines, or for the suite's lines
on a real head, must be among the choices that the proof of ties works out from the specifications (``choices``)."""

import argparse
import shutil
from collections import Counter

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import (
    workbench,
    workbench_real,
    workbench_ties,
    workbench_values,
)
from larmorx_validation.parity.workbench_content import Gifti

SUITES = ("metric-dilate", "volume-to-surface-mapping", "metric-resample", "surface-resample", "surface-sphere-project-unproject")  # fmt: skip

#: The defects of Workbench's that the proof of ties knows how to repeat.
REPEATED = {"WB-11", "WB-25", "WB-27"}


def among(choices: list[workbench_ties.Choice], x: np.ndarray, limit: float) -> bool:
    """Whether an answer is among the choices."""
    with np.errstate(all="ignore"):
        near = [(c.value == x) | (np.abs(c.value - x) <= c.slack + limit) | (np.isnan(c.value) & np.isnan(x)) for c in choices]  # fmt: skip
    return any(bool(n.all()) for n in near)


class Look:
    """What was seen at the vertices of several lines."""

    def __init__(self, seed: int, vertices: int) -> None:
        self.rng, self.vertices = np.random.default_rng(seed), vertices
        self.how: Counter[str] = Counter()
        self.worst = 0.0
        self.lines_wrong: list[str] = []

    def line(self, at: workbench.Folder, text: str, name: str) -> None:
        """One line: Workbench's answers at some of its vertices, drawn."""
        before = self.how["WRONG"]
        self._line(at, text, name)
        if self.how["WRONG"] > before:
            self.lines_wrong.append(f"{self.how['WRONG'] - before} wrong: {text}")

    def _line(self, at: workbench.Folder, text: str, name: str) -> None:
        words = [f"-{name}", *text.split()]
        (code, _, _, files), _ = at.run(words, "official")
        (_, _, _, corrected), notices = at.run(words, "fix")
        if {*workbench.ids(notices)} - REPEATED:
            # (the specification says what is right; these defects of Workbench's are not repeated here)
            files = corrected
            self.how["(lines with a defect of Workbench's, corrected)"] += 1
        line = workbench_ties.Line.of(words, at.given)
        # (without its arguments a command prints its help)
        role = {} if code or len(line.params) < 3 else workbench_values._roles(line)
        role = {n: r for n, r in role.items() if r in ("metric", "surface") and n in files}
        if not role:
            self.how["(lines without an answer to look at)"] += 1
            return
        ((out, kind),) = role.items()
        answer = Gifti.of(files[out].raw)
        assert answer is not None
        if kind == "surface":
            b = answer.surface()[0]
            limits = np.full(3, workbench_values.MILLIMETRES[line.command] * workbench_values.size(b))  # fmt: skip
        else:
            b = answer.columns()
            shares = workbench_values.SHARE
            share = shares.get(line.command) or next(shares[m] for m in shares if m in line.options)
            limits = workbench_values.within(b, share)
        choices = workbench_values._provers()[line.command](line)
        for v in self.rng.integers(0, len(b), min(self.vertices, len(b))):
            for c in [-1] if kind == "surface" else range(b.shape[1]):
                y = b[v] if c < 0 else b[v, c : c + 1]
                self._vertex(choices(int(v), c, y.astype(float)), y, float(limits[max(c, 0)]), f"vertex {v}, column {c}: {text}")  # fmt: skip

    def _vertex(self, found: list[workbench_ties.Choice], y: np.ndarray, limit: float, where: str) -> None:  # fmt: skip
        if not found:
            self.how["nothing to compare"] += 1
        elif not among(found, y, limit):
            self.how["WRONG"] += 1
            if self.how["WRONG"] <= 12:
                print(f"{y} / {[(x.value.tolist(), x.slack) for x in found[:4]]}, {where}"[:500])
        elif any(np.abs(x.value - found[0].value).max() + x.slack > limit for x in found):
            self.how["a tie"] += 1
        else:
            self.how["the answer"] += 1
            with np.errstate(all="ignore"):
                away = np.abs(found[0].value - y).max() / max(limit, 1e-30)
            self.worst = max(self.worst, float(away) if np.isfinite(away) else 0.0)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=SUITES)
    parser.add_argument("--lines", type=int, default=50)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--vertices", type=int, default=40, help="of each line, drawn")
    parser.add_argument(
        "--head", help="the suite's lines on a real head, in the place of drawn ones"
    )
    parser.add_argument("--chosen", nargs="*", help="the chosen lines of these groups (none: all) instead")  # fmt: skip
    args = parser.parse_args()
    command = workbench.commands()[f"workbench-{args.command}"]
    oracle_cache.begin_case("by-value")
    np.seterr(all="ignore")
    look = Look(args.seed, args.vertices)
    if args.head:
        lines = [x.replace("@", side) for x in command.real for side in "LR"]
        source = workbench_real.series(args.head, command.series) if command.series else None
        at = workbench.Folder(
            lambda where: (
                shutil.copytree(source, where, dirs_exist_ok=True)
                if source
                else workbench_real.fill(args.head, where)
            )
        )
        for line in lines:
            look.line(at, line, command.name)
        at.close()
    if args.chosen is not None:
        at = workbench.Folder(command.fill)
        for name in args.chosen or command.groups:
            for text in command.groups[name][1]:
                if not text.startswith("!") and "<DIR>" not in text and "''" not in text:
                    look.line(at, text, command.name)
        at.close()
    for _ in range(0 if args.head or args.chosen is not None else args.lines):
        drawn: list[str] = []
        at = workbench.Folder(lambda where, drawn=drawn: drawn.append(command.draw(look.rng, where)))  # fmt: skip
        look.line(at, drawn[0], command.name)
        at.close()
    print("\n".join(look.lines_wrong[:60]))
    print(args.command, args.head or "", dict(look.how), f"farthest from the answer: {look.worst:.2g} of the threshold")  # fmt: skip


if __name__ == "__main__":
    main()
