# SPDX-License-Identifier: Apache-2.0
"""The checker by value put to the test (README.md): Workbench's own answers for drawn lines must be among the choices
that the proof of ties works out from the specifications (``choices``)."""

import argparse
from collections import Counter

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench, workbench_ties, workbench_values
from larmorx_validation.parity.workbench_content import Gifti

SUITES = ("metric-dilate", "volume-to-surface-mapping", "metric-resample", "surface-resample", "surface-sphere-project-unproject")  # fmt: skip


def among(choices: list[workbench_ties.Choice], x: np.ndarray, limit: float) -> bool:
    """Whether an answer is among the choices."""
    with np.errstate(all="ignore"):
        return any(bool(((np.abs(c.value - x) <= c.slack + limit) | (np.isnan(c.value) & np.isnan(x))).all()) for c in choices)  # fmt: skip


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=SUITES)
    parser.add_argument("--lines", type=int, default=50)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--vertices", type=int, default=40, help="of each line, drawn")
    args = parser.parse_args()
    command = workbench.commands()[f"workbench-{args.command}"]
    prover = workbench_values._provers()[args.command]
    oracle_cache.begin_case("by-value")
    rng, how = np.random.default_rng(args.seed), Counter()
    for i in range(args.lines):
        drawn: list[str] = []
        at = workbench.Folder(lambda where, drawn=drawn: drawn.append(command.draw(rng, where)))
        words = [f"-{command.name}", *drawn[0].split()]
        try:
            (code, _, _, files), _ = at.run(words, "official")
            line = workbench_ties.Line.of(words, at.given)
            role = {n: r for n, r in workbench_values._roles(line).items() if r in ("metric", "surface")}  # fmt: skip
            if code or not role:
                how["no answer to look at"] += 1
                continue
            (name, kind), = role.items()  # fmt: skip
            answer = Gifti.of(files[name].raw)
            assert answer is not None
            if kind == "surface":
                b = answer.surface()[0]
                limits = np.full(3, workbench_values.MILLIMETRES[line.command] * workbench_values.size(b))  # fmt: skip
            else:
                b = answer.columns()
                share = workbench_values.SHARE.get(line.command) or next(workbench_values.SHARE[m] for m in workbench_values.SHARE if m in line.options)  # fmt: skip
                limits = workbench_values.within(b, share)
            choices = prover(line)
            for v in rng.integers(0, len(b), min(args.vertices, len(b))):
                for c in [-1] if kind == "surface" else range(b.shape[1]):
                    y = b[v] if c < 0 else b[v, c : c + 1]
                    found = choices(int(v), c, y.astype(float))
                    if not found:
                        how["no choices"] += 1
                    elif among(found, y, limits[c] if c >= 0 else limits[0]):
                        how["among several" if len(found) > 1 or found[0].slack else "the choice"] += 1  # fmt: skip
                    else:
                        how["WRONG"] += 1
                        if how["WRONG"] <= 12:
                            print(f"[{i}] vertex {v}, column {c}: {y} / {[(x.value.tolist(), x.slack) for x in found[:4]]}: {drawn[0]}"[:500])  # fmt: skip
        finally:
            at.close()
    print(args.command, dict(how))


if __name__ == "__main__":
    main()
