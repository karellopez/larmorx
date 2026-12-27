# SPDX-License-Identifier: Apache-2.0
"""How often FreeSurfer passes the judging rule itself: whole runs of its own in the candidate's place (``README.md``).

An open comparison tool: no FreeSurfer code. ``whole_runs.py <folder of rule.py measure's files, twelve runs a hemisphere> <draws>``.
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

import rule as q

std = json.loads(q.SPREAD_FILE.read_text())
lim = q.limits_of(q.Table(std), 7, 5, np.random.default_rng(1))
got = {}
for f in sorted(Path(sys.argv[1]).glob("*.json")):
    got |= json.loads(f.read_text())
keys = [k for k in got if len(got[k]["runs"]) == 12]
print(len(keys), "hemispheres of 12 runs", sum(len(got[k]["vertices"]) for k in keys), "defects")
got = {k: got[k] for k in keys}
t = q.Table(got)
hem = [i for i, k in enumerate(keys) for _ in got[k]["vertices"]]
assert len(hem) == len(t.size)
rng = np.random.default_rng(56)
N = int(sys.argv[2])
ok = {n: 0 for n in q.NAMES}
fix = dict(ok)
whole = wholefix = 0
L = []
for _ in range(N):
    P = [rng.permutation(12) for _ in keys]
    own, mine, ac, be = [], [], [], []
    for h, o, b in zip(hem, t.own, t.between):  # noqa: B905
        c, f = P[h][:5], P[h][5:]
        own.append([o[k] for k in f])
        mine.append([o[k] for k in c])
        ac.append(b[np.ix_(f, c)])
        be.append(b[np.ix_(f, f)])
    v = q.values(t.size, own, mine, ac, be)[1]
    g = q.pooled(v)
    L.append(
        [g[n] - (float(np.nanmean(v[n + ", own"])) if n + ", own" in v else 0) for n in q.NAMES]
    )
    a = b_ = True
    for n in q.NAMES:
        l = lim[n]["limit"]  # noqa: E741
        ld = float(np.nanmean(v[n + ", own"])) + l - lim[n]["own"] if n + ", own" in v else l
        p = g[n] >= ld if n in q.HIGHER else g[n] <= ld
        r = g[n] >= l if n in q.HIGHER else g[n] <= l
        ok[n] += p
        fix[n] += r
        a &= p
        b_ &= r
    whole += a
    wholefix += b_
print(
    f"DECIDES: all at once {whole / N:.4f}; " + ", ".join(f"{k} {x / N:.3f}" for k, x in ok.items())
)
print(f"fixed limits: {wholefix / N:.4f}; " + ", ".join(f"{k} {x / N:.3f}" for k, x in fix.items()))
for n, x in zip(q.NAMES, np.array(L).T):  # noqa: B905
    print(
        f"{n:18s} mean {x.mean():+.4g} sd {x.std():.3g} worst 1 % {np.quantile(x, 0.01 if n in q.HIGHER else 0.99):+.4g} margin {lim[n]['limit'] - lim[n]['own']:+.4g} se {lim[n]['se']:.3g}"
    )
# rule.py's own way: a deal a defect, 5 of 12
lim2 = q.limits_of(t, 7, 5, np.random.default_rng(2))
w = 0
for _ in range(400):
    v = q.split(t, rng, 5)
    g = q.pooled(v)
    a = True
    for n in q.NAMES:
        l = lim2[n]["limit"]  # noqa: E741
        l = float(np.nanmean(v[n + ", own"])) + l - lim2[n]["own"] if n + ", own" in v else l  # noqa: E741
        a &= g[n] >= l if n in q.HIGHER else g[n] <= l
    w += a
print("a deal a defect, limits made for it:", w / 400)
q.say(lim2)
