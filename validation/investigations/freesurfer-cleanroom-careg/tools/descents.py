# SPDX-License-Identifier: Apache-2.0
"""The descents of FreeSurfer's runs and a candidate tag's runs side by side (relay 36, where ds000228-sub-pixar008's
runs part from FreeSurfer's): each descent's `init RMS` and step count from the logs (compare.py's readers), over one
head's seven runs (the recorded inputs and `p1` to `p6`, each against FreeSurfer's run on the same inputs) or the six
heads' 42 runs.

    python -P descents.py pairs  --head <head> --tag <tag> [--threshold 2e-3]  # where each run pair parts
    python -P descents.py table  --head <head> --tag <tag> [--steps]           # all 48 descents, both sides
    python -P descents.py window --head <head> --tag <tag> --range 13-24       # per run, a window of descents
    python -P descents.py heads  --tag <tag>        # per descent over 42 runs: medians, short descents, totals
    python -P descents.py null   --tag <tag>        # descents that change nothing, by their step count
    python -P descents.py pick   --tag <tag> --descents 45   # chosen descents per head and run
    python -P descents.py last   --tag <tag>        # each registration's last init RMS per head
    python -P descents.py unfold --tag <tag>        # unfoldings and their negative nodes per head
    python -P descents.py first  --tags r35b,r36    # the first-steps runs' values against FreeSurfer's

It reads only the open tool's files (compare.py's readers) and the runs' logs.
"""

import argparse
import re
import statistics as st
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "freesurfer-mri-ca-register-compare"))
import compare

HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
RUNS = ["recorded", "p1", "p2", "p3", "p4", "p5", "p6"]


def lines(head: str, variant: str) -> list[str]:
    if variant == "recorded":
        return compare.recorded_log(head)
    return (compare.work(head, variant) / "register.log").read_text(errors="replace").splitlines()


def descents(head: str, variant: str) -> list[dict]:
    return compare.log_descents(lines(head, variant))


def cand(tag: str, run: str) -> str:
    return compare.cand_variant(tag, run)


def pairs(a: argparse.Namespace) -> None:
    for r in RUNS:
        fs, ca = descents(a.head, r), descents(a.head, cand(a.tag, r))
        first, rows = None, []
        for k, (x, y) in enumerate(zip(fs, ca, strict=False)):
            fx, fy = float(x["init"]), float(y["init"])
            rel = (fy - fx) / fx
            rows.append((k + 1, x, fx, fy, rel, x["steps"], y["steps"]))
            if first is None and abs(rel) > a.threshold:
                first = k + 1
        print(f"{r}: total steps FreeSurfer {sum(d['steps'] for d in fs)}, candidate "
              f"{sum(d['steps'] for d in ca)}; first descent with |relative| > {a.threshold}: {first}")  # fmt: skip
        for k, x, fx, fy, rel, sa, sb in rows:
            if k <= 3 or (first and first - 2 <= k <= first + 2):
                print(f"   {k:2d} reg {x['reg']} level {x['level'][0]}.{x['level'][1]}: {fx:.6f} / {fy:.6f} "
                      f"({rel:+.2e}), steps {sa} / {sb}")  # fmt: skip


def table(a: argparse.Namespace) -> None:
    fs = [descents(a.head, r) for r in RUNS]
    ca = [descents(a.head, cand(a.tag, r)) for r in RUNS]
    key = "steps" if a.steps else "init"
    print("descent reg level | FreeSurfer recorded, p1..p6 | candidate recorded, p1..p6")
    for k in range(len(fs[0])):
        d = fs[0][k]
        f = [x[k][key] if k < len(x) else "-" for x in fs]
        c = [x[k][key] if k < len(x) else "-" for x in ca]
        if a.steps:
            print(f"{k + 1:2d} {d['reg']} {d['level'][0]}.{d['level'][1]} | " + " ".join(f"{v:>3}" for v in f)
                  + " | " + " ".join(f"{v:>3}" for v in c))  # fmt: skip
        else:
            fv = [float(v) for v in f if v != "-"]
            print(f"{k + 1:2d} {d['reg']} {d['level'][0]}.{d['level'][1]} | {min(fv):.4f}-{max(fv):.4f} | "
                  + " ".join(f"{float(v):.4f}" if v != "-" else "-" for v in c))  # fmt: skip


def window(a: argparse.Namespace) -> None:
    lo, hi = (int(x) for x in a.range.split("-"))
    for side in ("FreeSurfer", "candidate"):
        for r in RUNS:
            d = descents(a.head, r if side == "FreeSurfer" else cand(a.tag, r))
            print(f"{side:10} {r:8} " + "  ".join(f"{k}:{float(d[k - 1]['init']):.4f}/{d[k - 1]['steps']}"
                                                 for k in range(lo, hi + 1)))  # fmt: skip


def heads(a: argparse.Namespace) -> None:
    fs = {h: [descents(h, r) for r in RUNS] for h in HEADS}
    ca = {h: [descents(h, cand(a.tag, r)) for r in RUNS] for h in HEADS}
    print("descent reg level | FreeSurfer median / short / mean | candidate median / short / mean  (short: below "
          "a third of FreeSurfer's median)")  # fmt: skip
    tot_f, tot_c, sf_all, sc_all = Counter(), Counter(), 0, 0
    for k in range(len(fs[HEADS[0]][0])):
        f = [x[k]["steps"] for h in HEADS for x in fs[h]]
        c = [x[k]["steps"] for h in HEADS for x in ca[h]]
        d = fs[HEADS[0]][0][k]
        med = st.median(f)
        sf = sum(v < med / 3 for v in f)
        sc = sum(v < med / 3 for v in c)
        sf_all, sc_all = sf_all + sf, sc_all + sc
        tot_f[d["reg"]] += sum(f)
        tot_c[d["reg"]] += sum(c)
        print(f"{k + 1:2d} {d['reg']} {d['level'][0]}.{d['level'][1]} | {med:5.1f} {sf:2d} {st.mean(f):6.1f} | "
              f"{st.median(c):5.1f} {sc:2d} {st.mean(c):6.1f}")  # fmt: skip
    print(f"steps per registration (42 runs): FreeSurfer {[tot_f[r] for r in sorted(tot_f)]}, candidate "
          f"{[tot_c[r] for r in sorted(tot_c)]}; short descents {sf_all} / {sc_all}")  # fmt: skip


def null(a: argparse.Namespace) -> None:
    for side in ("FreeSurfer", "candidate"):
        cnt, where = Counter(), Counter()
        for h in HEADS:
            for r in RUNS:
                d = descents(h, r if side == "FreeSurfer" else cand(a.tag, r))
                for k in range(len(d) - 1):
                    same_level = (
                        d[k]["reg"] == d[k + 1]["reg"] and d[k]["level"][0] == d[k + 1]["level"][0]
                    )
                    if same_level and d[k]["init"] == d[k + 1]["init"]:
                        cnt[d[k]["steps"]] += 1
                        if d[k]["steps"] >= 2:
                            where[(d[k]["reg"], ".".join(d[k]["level"]))] += 1
        print(f"{side}: descents that change nothing, by steps: {dict(sorted(cnt.items()))}")
        print(f"   with 2 or more steps, by (registration, level): {dict(sorted(where.items()))}")


def pick(a: argparse.Namespace) -> None:
    ks = [int(x) for x in a.descents.split(",")]
    for h in HEADS:
        for side in ("FreeSurfer", "candidate"):
            row = []
            for r in RUNS:
                d = descents(h, r if side == "FreeSurfer" else cand(a.tag, r))
                row.append(
                    " ".join(f"{d[k - 1]['steps']}:{d[k - 1]['init']}" for k in [*ks, ks[-1] + 1])
                )
            print(f"{h[:8]} {side:10} | " + " | ".join(row))


def last(a: argparse.Namespace) -> None:
    for h in HEADS:
        out = []
        for side in ("FreeSurfer", "candidate"):
            runs = [descents(h, r if side == "FreeSurfer" else cand(a.tag, r)) for r in RUNS]
            cols = []
            for k in (12, 24, 36, 48):
                v = [float(d[k - 1]["init"]) for d in runs]
                cols.append(f"{st.mean(v):.4f}[{min(v):.4f}-{max(v):.4f}]")
            out.append(f"{side} " + " ".join(cols))
        print(h[:8], " | ".join(out))


def unfold(a: argparse.Namespace) -> None:
    for h in HEADS:
        out = []
        for side in ("FreeSurfer", "candidate"):
            n, s, mx, it = [], [], [], []
            for r in RUNS:
                text = lines(h, r if side == "FreeSurfer" else cand(a.tag, r))
                neg = [
                    int(m.group(1))
                    for x in text
                    if (m := re.match(r"iter 0, gcam->neg = (\d+)", x))
                ]
                its = [
                    int(m.group(1)) for x in text if (m := re.match(r"after (\d+) iterations", x))
                ]
                n.append(len(neg))
                s.append(sum(neg))
                mx.append(max(neg, default=0))
                it.append(sum(its))
            out.append(f"{side}: unfoldings {st.mean(n):5.1f} [{min(n)}-{max(n)}], negative nodes {st.mean(s):6.0f} "
                       f"(largest {max(mx)}), rounds {st.mean(it):5.0f}")  # fmt: skip
        print(h[:8], " | ".join(out))


def first(a: argparse.Namespace) -> None:
    tags = a.tags.split(",")
    tot = {t: [0.0, 0] for t in tags}
    for h in HEADS:
        for k in (1, 2):
            fs = compare.first_values(h, f"fs-first-n{k}")
            row = f"{h[:8]} -N {k}:"
            for t in tags:
                c = compare.first_values(h, compare.cand_first_variant(t, k))
                if c is None or fs is None:
                    row += f" | {t} -"
                    continue
                d = [abs(y - x) / x for x, y in zip(fs, c, strict=False)]
                tot[t][0] += sum(d[1:])
                tot[t][1] += len(d) - 1
                row += f" | {t} " + " ".join(f"{x:.1e}" for x in d[1:])
            print(row)
    print("mean relative difference of the values after the start: "
          + ", ".join(f"{t} {v[0] / max(v[1], 1):.2e}" for t, v in tot.items()))  # fmt: skip


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, fn in (("pairs", pairs), ("table", table), ("window", window)):
        p = sub.add_parser(name)
        p.add_argument("--head", required=True)
        p.add_argument("--tag", required=True)
        p.set_defaults(fn=fn)
        if name == "pairs":
            p.add_argument("--threshold", type=float, default=2e-3)
        if name == "table":
            p.add_argument("--steps", action="store_true")
        if name == "window":
            p.add_argument("--range", required=True)
    for name, fn in (
        ("heads", heads),
        ("null", null),
        ("pick", pick),
        ("last", last),
        ("unfold", unfold),
    ):
        p = sub.add_parser(name)
        p.add_argument("--tag", required=True)
        p.set_defaults(fn=fn)
        if name == "pick":
            p.add_argument("--descents", required=True)
    p = sub.add_parser("first")
    p.add_argument("--tags", required=True)
    p.set_defaults(fn=first)
    a = ap.parse_args()
    a.fn(a)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
