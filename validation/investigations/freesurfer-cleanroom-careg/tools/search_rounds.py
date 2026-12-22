# SPDX-License-Identifier: Apache-2.0
"""The step search's rounds (spec §4.7) from the candidate's trace (relay 37): per searched step, the rounds'
candidates, how many come after their round's best, and how many a round would save if it stopped at its K-th
consecutive rise of the RMS (each candidate above the one before it), with the rounds whose best that would change.
The trace prints nine digits: a rise in the last bits, where the RMS is flat, does not show there, so the rounds with
two neighbouring candidates equal in those digits before the round's best are counted apart (the stop may act there).
The trace is the candidate's standard error with `LARMORX_CAREG_TRACE=1 LARMORX_CAREG_TRACE_SEARCH=1` (a line per
trial, `trace try <dt> rms <r> neg <n>`, and a line per step, `trace step <k> kind <s|m> ...`). The fold descent's
searches inside a step count as further rounds of that step.

    python -P search_rounds.py <trace.log>
"""

import sys


def main(path: str) -> None:
    steps: list[tuple[str, list[tuple[str, float, float, int]]]] = []
    cur: list[tuple[str, float, float, int]] = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            f = line.split()
            if line.startswith("trace try "):
                cur.append(("try", float(f[2]), float(f[4]), int(f[6])))
            elif line.startswith(("trace refine ", "trace vertex ")):
                cur.append((f[1], float(f[2]), float(f[4]), int(f[6])))
            elif line.startswith("trace step "):
                steps.append((f[4], cur))
                cur = []
    searched = [c for k, c in steps if k == "s"]
    tries_total = refine_total = after_best = rounds_total = 0
    saved = {1: 0, 2: 0}
    changed = {1: 0, 2: 0}
    flat = 0
    for c in searched:
        tries = [t for t in c if t[0] == "try"]
        tries_total += len(tries)
        refine_total += len(c) - len(tries)
        # a new round starts where the candidate step falls
        rounds: list[list[tuple[str, float, float, int]]] = []
        for t in tries:
            if not rounds or t[1] < rounds[-1][-1][1] * 0.999:
                rounds.append([])
            rounds[-1].append(t)
        rounds_total += len(rounds)
        for r in rounds:
            rms = [t[2] for t in r]
            best = rms.index(min(rms))
            after_best += len(r) - 1 - best
            flat += any(rms[j] == rms[j - 1] for j in range(1, best + 1))
            for k in (1, 2):
                rises, stop = 0, len(r)
                for j in range(1, len(r)):
                    rises = rises + 1 if rms[j] > rms[j - 1] else 0
                    if rises >= k:
                        stop = j + 1
                        break
                saved[k] += len(r) - stop
                if min(rms[:stop]) != min(rms):
                    changed[k] += 1
    n = max(len(searched), 1)
    print(
        f"searched steps {len(searched)} of {len(steps)}; round candidates {tries_total} "
        f"({tries_total / n:.2f} per searched step), refinement and vertex {refine_total}; rounds {rounds_total}"
    )
    print(f"candidates after their round's best: {after_best}")
    for k in (1, 2):
        share = 100 * saved[k] / max(tries_total, 1)
        print(
            f"stopping at {k} rise(s): {saved[k]} candidates saved ({share:.1f} % of the rounds'), "
            f"rounds whose best would change {changed[k]}"
        )
    print(
        f"rounds flat in the trace's nine digits before their best (a last-bit rise may stop them): {flat}"
    )


if __name__ == "__main__":
    main(sys.argv[1])
