# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E401, E741, F401, I001, SIM115
"""The findings of a random-testing trial by operation and kind: trial_classes.py <the trial's folder>."""

import json, os, glob, collections, sys

D = sys.argv[1]
c = collections.defaultdict(list)
n = collections.Counter()
notes = collections.Counter()
for l in open(D + "/results.jsonl"):
    r = json.loads(l)
    n[r["tool"], r["verdict"]] += 1
    for v in r["impls"].values():
        if v["verdict"] == "notice":
            notes[r["tool"], v["signature"][0]] += 1
print(dict(n))
print("notices", dict(notes))
for tool in ("ants-image-math", "ants-apply-transforms"):
    for f in sorted(glob.glob(f"{D}/findings/{tool}/*.json")):
        r = json.load(open(f))
        rec = r["recipe"]
        op = next(
            (g["args"][0] for g in rec["groups"] if g["name"] == "operation"),
            "aat "
            + " ".join(
                a
                for g in rec["groups"]
                for a in g["args"]
                if g["name"] in ("call", "interpolation")
            )[:90]
            if tool.endswith("forms")
            else "?",
        )
        sh = [tuple(v["shape"]) for v in rec["inputs"].values() if "shape" in v]
        c[
            (
                op,
                r["signature"][0][:40],
                "other size" if len({s[:3] for s in sh}) > 1 else "",
                "short axis" if min(sh[0][:3] or (9,)) <= 3 else "",
            )
        ].append((r["n"], r["detail"][-200:].replace("\n", " ")))
for k, v in sorted(c.items()):
    if k[2]:
        continue
    print(len(v), k, [m for m, _ in v][:6])
    print("     ", v[0][1][:200])
print(
    "with an operand of another size:",
    sum(len(v) for k, v in c.items() if k[2]),
    sorted({k[0] for k in c if k[2]}),
)
