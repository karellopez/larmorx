# SPDX-License-Identifier: Apache-2.0
"""The candidate's trace (standard error with `LARMORX_CAREG_TRACE=1`, and the step search's trials with
`LARMORX_CAREG_TRACE_SEARCH=1`) read per descent (relay 36): a descent starts at its `trace step 0` line (the 48 of
recon-all's call, in order; the trace lines printed while a step's gradient is computed come before that step's own
`trace step` line).

    python -P trace_steps.py steps <trace.log> --descents 17,18,19 [--all]   # the steps (--all: every trace line)
    python -P trace_steps.py null  <trace.log>...    # the searched steps that moved nothing, by registration

It reads only the given trace files.
"""

import argparse
from collections import Counter


def by_descent(path: str):
    k = 0
    with open(path, errors="replace") as fh:
        for s in fh:
            if s.startswith("trace step 0 "):
                k += 1
            if s.startswith("trace "):
                yield k, s.rstrip()


def steps(a: argparse.Namespace) -> None:
    want = {int(x) for x in a.descents.split(",")}
    for k, s in by_descent(a.trace[0]):
        if k in want and (a.all or s.startswith("trace step")):
            print(f"{k:2d} {s[6:]}")


def null(a: argparse.Namespace) -> None:
    for path in a.trace:
        out, prev = Counter(), None
        for k, s in by_descent(path):
            if not s.startswith("trace step "):
                continue
            t = s.split()
            kv = dict(zip(t[3::2], t[4::2], strict=False))
            if t[2] == "0":
                prev = None
            if kv["kind"] == "s" and float(kv["dt"]) == 0.0:
                before = "at the start" if prev is None else f"good before: {prev['good']}"
                out[
                    (
                        (k - 1) // 12 + 1,
                        "first" if t[2] == "0" else "later",
                        kv["undone"],
                        before,
                        kv["ended"],
                    )
                ] += 1
            prev = kv
        print(path)
        for key, n in sorted(out.items()):
            reg, where, undone, before, ended = key
            print(
                f"   registration {reg}, {where} step, undone {undone}, {before}, ended {ended}: {n}"
            )


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("steps")
    p.add_argument("trace", nargs=1)
    p.add_argument("--descents", required=True)
    p.add_argument("--all", action="store_true")
    p.set_defaults(fn=steps)
    p = sub.add_parser("null")
    p.add_argument("trace", nargs="+")
    p.set_defaults(fn=null)
    a = ap.parse_args()
    a.fn(a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
