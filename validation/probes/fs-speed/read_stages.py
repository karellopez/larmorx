# SPDX-License-Identifier: Apache-2.0
# Part of larmorx (validation tooling; closed to FreeSurfer clean-room implementers: it runs the replica).
"""The surface read's stages on both sides, alternating (relay 65 of track D): FreeSurfer's read_bench
(build_read_bench.sh) and the port's example fs_read_timing, each run <rounds> times per thread count,
FreeSurfer first then the port, again and again; prints each stage's median over the runs' medians, both
sides, and the port's digests (the same in every run, or a line saying they differ), and whether
FreeSurfer's are the same (relay 66). Inside a memory box.

    python3 read_stages.py <surface> <fs_read_timing> <runs> <threads,...> [stage rounds per run (3)] [stages]

`stages` (a comma-separated choice of mp, normals, dist) times only those stages after one read on each side:
relay 65 compared them on fsaverage5's lh.white (10,242 vertices, its arrays in the cache) with 201 rounds.

`<fs_read_timing>` may name several builds, `label=path,label=path` (relay 68 of track D: the port before and
after a change, in the same alternating loop: FreeSurfer, then each build in turn); each build gets its own
column and its own digest lines.
"""

import os
import re
import statistics
import subprocess
import sys

here = os.path.dirname(os.path.abspath(__file__))
ws = os.environ.get("LARMORX_WORKSPACE") or (
    here.split("/larmorx/.claude/worktrees/")[0]
    if "/larmorx/.claude/worktrees/" in here
    else os.path.abspath(os.path.join(here, "../../../.."))
)
surf, runs, threads = sys.argv[1], int(sys.argv[3]), sys.argv[4].split(",")
ports = [tuple(x.split("=", 1)) if "=" in x else ("port", x) for x in sys.argv[2].split(",") if x]
rounds = sys.argv[5] if len(sys.argv) > 5 else "3"
only = sys.argv[6:7]
bench = f"{ws}/oracles/freesurfer-8.2.0-probes/fs-speed/read_bench"
env = dict(
    os.environ,
    FREESURFER_HOME=f"{ws}/oracles/freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0",
    LC_ALL="C",
    LANG="C",
    FS_DISABLE_LANG="1",
    SURFER_SIDEDOOR="1",
)
env.setdefault("FS_LICENSE", "/usr/local/freesurfer/license.txt")
for k in [k for k in env if k.startswith("DIAG")]:
    del env[k]


def stages(text):
    out, dig = {}, []
    for ln in text.splitlines():
        m = re.match(r"^(.*\S) ([0-9.]+) s$", ln)
        if m:
            out[m.group(1)] = float(m.group(2))
        elif ln.startswith("digest"):
            dig.append(ln)
    return out, dig


for t in threads:
    got = {"FreeSurfer": {}} | {label: {} for label, _ in ports}
    digs = {label: set() for label, _ in ports}
    fsdigs = set()
    for _ in range(runs):
        for side, cmd in [("FreeSurfer", [bench, surf, rounds, *only])] + [
            (label, [path, surf, rounds, t, *only]) for label, path in ports
        ]:
            e = dict(env, OMP_NUM_THREADS=t)
            r = subprocess.run(cmd, env=e, capture_output=True, text=True, check=True)
            st, dg = stages(r.stdout)
            if side == "FreeSurfer":
                fsdigs.add(tuple(dg))
            else:
                digs[side].add(tuple(dg))
            for name, v in st.items():
                got[side].setdefault(name, []).append(v)
    labels = [label for label, _ in ports]
    print(
        f"threads {t} ({runs} runs of {rounds} rounds, medians): stage | FreeSurfer | "
        + " | ".join(f"{x} | {x}/FS" for x in labels)
    )
    for name, vs in got["FreeSurfer"].items():
        a = statistics.median(vs)
        cols = ""
        for x in labels:
            b = statistics.median(got[x].get(name, [float("nan")]))
            cols += f" {b:10.6f} {b / a:6.2f}"
        print(f"  {name:28s} {a:10.6f}{cols}")
    for x in labels:
        d = digs[x]
        print(
            f"  {x} digests:",
            " ".join(y.split()[-1] for y in next(iter(d))) if len(d) == 1 else f"DIFFER {d}",
        )
        # relay 66 of track D: the two benches hash the same values (vtotal entries of each list)
        print(f"  {x} digests the same as FreeSurfer's:", d == fsdigs)
