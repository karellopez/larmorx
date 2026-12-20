# SPDX-License-Identifier: Apache-2.0
"""mri_ca_register's library calls on the recorded heads: FreeSurfer 8.2.0 (``fscareg``) against
the port (fs.gca's example ``careg_probe``), one function at a time.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).

For every recorded classic run (``oracles/freesurfer-8.2.0/runs/*-classic*``: recon-all's one
``mri_ca_register`` step; a one-thread run is kept only when its inputs differ from the run's at
four threads) the step's inputs (``norm.mgz``, ``brainmask.mgz``, ``transforms/talairach.lta``)
and its recorded output (``transforms/talairach.m3z``, a realistic deformed state) are copied
from the recording's blobs into ``<workspace>/oracles/inputs/fs-careg/<run>/``, and an op set
(``SETS`` below; ``fscareg.cpp`` describes every op) runs on both sides: the official functions
through the oracle-output cache (``OMP_NUM_THREADS`` from ``--threads``, one by default), the
port's example with the same thread count, in both modes. Compared: every printed line (the
per-field hashes of the morph's nodes, the energies' bits, the returns) and every file an op
writes (byte for byte). A difference names the first op and line; ``--dump`` then re-runs both
sides with ``dump`` in place of ``hash`` (uncached, about 540 MB per dump) and prints the first
nodes and fields that differ.

    python -P validation/probes/fs-careg/check.py [--set init] [--runs ds000005,...] \\
        [--port <careg_probe>] [--threads N] [--dump] [--json out.json]

Without ``--port`` only the official side runs (its outputs cached for later relays). Run it inside
``scripts/orchestration/boxed.sh`` (each side holds the atlas, about 1 GiB, and the morph's two
million nodes: 8 GiB per run at a time).
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.recording import Recording  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

GCA = "average/RB_all_2020-01-02.gca"

# The op sets: each a list of ops after the set-up (fscareg.cpp). Later relays add their own.
SETS: dict[str, list[str]] = {
    # GCAMinit's state, its .m3z, the energies at the start and on the recorded final positions
    "init": [
        "hash",
        "write",
        "init.m3z",
        "energy",
        "pos",
        "talairach.m3z",
        "metric",
        "hash",
        "energy",
        "sse",
    ],
    # the smoothness and Jacobian terms of the gradient on the recorded final positions
    "terms": [
        "pos",
        "talairach.m3z",
        "metric",
        "clear",
        "tsmooth",
        "hash",
        "clear",
        "tjac",
        "hash",
        "smooth",
        "2",
        "clear",
        "tll",
        "hash",
    ],
    # the label term (white matter under the hippocampus) at GCAMinit's positions and at the
    # recorded final ones, with the label energy after each
    "label": [
        "clear",
        "tlabel",
        "hash",
        "energy",
        "pos",
        "talairach.m3z",
        "metric",
        "clear",
        "tlabel",
        "hash",
        "energy",
    ],
    # the whole gradient (gcamComputeGradient: the terms, the magnitude limit, the smoothing over
    # navgs, the faces) and the RMS, at GCAMinit's positions and at the recorded final ones
    "grad": [
        "smooth",
        "2",
        "grad",
        "hash",
        "rms",
        "pos",
        "talairach.m3z",
        "metric",
        "grad",
        "hash",
        "rms",
    ],
    # the small synthetic case (--small): GCAMinit's state, its .m3z, the energies, a moved state,
    # its energies, SSE and the two terms
    "small": [
        "hash",
        "write",
        "small.m3z",
        "energy",
        "jitter",
        "1",
        "metric",
        "hash",
        "energy",
        "sse",
        "clear",
        "tsmooth",
        "hash",
        "clear",
        "tjac",
        "hash",
        "jitter",
        "3",
        "metric",
        "energy",
        "parm",
        "l_smoothness",
        "40",
        "sse",
        "clear",
        "tsmooth",
        "tjac",
        "hash",
        "smooth",
        "2",
        "clear",
        "tll",
        "hash",
        "jitter",
        "2",
        "metric",
        "clear",
        "tll",
        "hash",
        "apply",
        "hash",
        "apply",
        "hash",
        "undo",
        "hash",
        "nomomentum",
        "apply",
        "metric",
        "energy",
        "hash",
        "grad",
        "hash",
        "rms",
        "parm",
        "navgs",
        "2",
        "parm",
        "max_grad",
        "0.001",
        "grad",
        "hash",
        "rms",
        # relay 66: the time-step search, then two levels of the registration
        "fots",
        "hash",
        "rms",
        "parm",
        "niterations",
        "3",
        "level",
        "hash",
        "parm",
        "tol",
        "5",
        "parm",
        "niterations",
        "4",
        "level",
        "hash",
        "rms",
        "parm",
        "levels",
        "2",
        "parm",
        "navgs",
        "4",
        "parm",
        "niterations",
        "2",
        "register",
        "hash",
        "rms",
        # relay 67: the removal of folds after jitter's folds
        "jitter",
        "5",
        "metric",
        "unfold",
        "hash",
        "rms",
    ],
}

# The time-step search (gcamFindOptimalTimeStep, relay 66) on the whole gradient at GCAMinit's
# positions and at the recorded final ones, then with gcam_write_grad 2 (the folded nodes listed) and
# a time step of 0 (taken as 1e-6 with its message). At several threads FreeSurfer's RMS values follow
# its thread count (FS-1402) and so may its steps: compare those with --self.
SETS["fots"] = ["smooth", "2", "grad", "fots", "hash", "rms",
                "pos", "talairach.m3z", "metric", "grad", "fots", "hash", "rms",
                "parm", "dt", "0", "grad", "parm", "gcam_write_grad", "2", "fots", "hash"]  # fmt: skip
# The same search with SHOW_NEG in the environment (each step's folds and the metric properties'
# first negative node printed).
SETS["fotsneg"] = ["pos", "talairach.m3z", "metric", "smooth", "2", "grad", "fots", "hash"]
# One level of the registration (GCAMregisterLevel) with the first level's coefficients, three
# steps, then six with a tolerance that makes every step small (the integration types switching and
# the level ending early).
SETS["level"] = ["parm", "l_smoothness", "0.15564202334630353", "parm", "tol", "0.25",
                 "parm", "niterations", "3", "smooth", "2", "level", "hash", "rms",
                 "parm", "tol", "5", "parm", "niterations", "6", "level", "hash", "rms"]  # fmt: skip
# The registration's passes and levels (GCAMregister): two levels of two blurs (two steps each),
# then three levels from four averages (one step each; the last level, at 0 averages, resets the
# metric properties). Its two timings are masked (TIMES).
SETS["register"] = ["parm", "levels", "2", "parm", "niterations", "2", "parm", "l_smoothness", "40",
                    "register", "hash", "rms",
                    "parm", "levels", "3", "parm", "navgs", "4", "parm", "niterations", "1",
                    "register", "hash"]  # fmt: skip
# One level of two steps with GCAM_CHECK in the environment (gcamCheck: the original properties
# recomputed and the first node whose original areas are off by more than 1 % printed).
SETS["levelcheck"] = ["parm", "niterations", "2", "smooth", "2", "level", "hash"]
# -align's structure volumes (relay 76): GCAbuildMostLikelyVolumeForStructure for the borders the
# linear branch gives (white matter WM_BORDER_SIZE 5, BORDER_SIZE 2, grey 0, the subcortical
# structures 3) and the border-less calls, on labels of both sides (and a border of 1)
SETS["mlvs"] = [x for lb in ((2, 5), (41, 5), (2, 2), (2, 0), (41, 1), (3, 0), (42, 0), (4, 2), (43, 2), (17, 3),
                             (53, 3), (10, 2), (11, 3), (12, 3), (13, 3), (18, 3), (24, 2), (14, 2),
                             (16, 2), (7, 2), (8, 2), (0, 2), (5, 2))
                for x in ("mlvs", str(lb[0]), str(lb[1]))]  # fmt: skip
# The removal of folds (GCAMremoveNegativeNodes, relay 67) after the probe's own folds: one node
# nudged (removed in the first round), two nudged (the neighbourhood grown once), a corner node
# folded on an exact lattice, and jitter's 16,224 folds on ds000005 (21 rounds there).
SETS["unfold"] = ["pos", "talairach.m3z", "metric",
                  "nudge", "64", "64", "64", "3", "0", "0", "metric", "unfold", "hash",
                  "nudge", "64", "64", "64", "3", "2.5", "-1", "nudge", "70", "60", "66", "-2", "3", "1.5",
                  "metric", "unfold", "hash",
                  "lattice", "2", "set", "0", "0", "0", "3", "3", "3", "metric", "unfold", "hash",
                  "pos", "talairach.m3z", "jitter", "1", "metric", "unfold", "hash", "rms"]  # fmt: skip
# Two levels from nudged folds: with noneg 1 (the step retried at halved time steps, then the folds
# removed) and with noneg 0 (removed at once).
SETS["levelfold"] = ["pos", "talairach.m3z",
                     "nudge", "64", "64", "64", "3", "2.5", "-1", "nudge", "70", "60", "66", "-2", "3", "1.5",
                     "parm", "l_smoothness", "0.15564202334630353", "parm", "niterations", "2",
                     "smooth", "2", "level", "hash",
                     "nudge", "60", "64", "70", "-3", "1", "2", "parm", "noneg", "0", "level", "hash",
                     "rms"]  # fmt: skip


def reflected_lattice(
    sp: float, f: float, width: int = 10, height: int = 8, depth: int = 8
) -> list[str]:
    """``lattice <sp>``, then every node set to its lattice position reflected along x (its x
    position ``sp * f * (width - 1 - x)``): every node folded (relay 71)."""
    ops = ["lattice", repr(sp)]
    for x in range(width):
        for y in range(height):
            for z in range(depth):
                p = (sp * f * (width - 1 - x), sp * y, sp * z)
                ops += ["set", str(x), str(y), str(z), *(repr(v) for v in p)]
    return ops


# The Jacobian-only descent of GCAMremoveNegativeNodes (relay 71; run with --small): a registration
# of no levels first (it sets the morph's exp_k as mri_ca_register's registrations do), then the
# small case's whole lattice reflected along x (594 folded nodes), whose folds survive the 1,000
# smoothing rounds (the neighbourhood grown to 15 and reset; 583 left), so the descent starts and
# ends after one step (the smoothing has collapsed the lattice: no time step lowers the RMS);
# `orig_dt` 0 first, then the default, and a reflection of 0.003 times the spacing.
SETS["descent"] = ["parm", "levels", "0", "register", *reflected_lattice(2.0, 1.0),
                   "metric", "parm", "orig_dt", "0", "unfold", "hash", "rms",
                   *reflected_lattice(2.0, 0.003), "metric", "parm", "orig_dt", "1e-6", "unfold",
                   "hash", "rms"]  # fmt: skip
SET_ENV: dict[str, dict[str, str]] = {
    "fotsneg": {"SHOW_NEG": "1"},
    "levelcheck": {"GCAM_CHECK": "1"},
}

# The dump's node record: (name, struct format) in order (fscareg.cpp's FIELDS).
_D1 = "x y z origx origy origz saved_origx saved_origy saved_origz xs ys zs xs2 ys2 zs2"
_F1 = "log_p dx dy dz odx ody odz jx jy jz area area1 area2 orig_area orig_area1 orig_area2"
FIELDS = (
    [("invalid", "i"), ("label", "i")]
    + [(n, "d") for n in _D1.split(" ")]
    + [(n, "i") for n in ("xn", "yn", "zn", "n")]
    + [("prior", "f"), ("gc_node", "i"), ("gc_index", "i")]
    + [(n, "f") for n in _F1.split(" ")]
    + [("status", "i"), ("label_dist", "f"), ("last_se", "f"), ("predicted_val", "f")]
    + [("sum_ci_vi_ui", "d"), ("sum_ci_vi", "d"), ("target_dist", "f")]
)
NODE = struct.Struct("<" + "".join(f for _, f in FIELDS))
HEADER = 8 + 8 * 4 + 2 * 8 + 4 + 16 * 4 + 3 * (3 * 4 + 8)


def probe_binary(ws: Path) -> Path:
    exe = ws / "oracles" / "freesurfer-8.2.0-probes" / "fs-careg" / "fscareg"
    if not exe.is_file():
        raise SystemExit(f"no {exe}: run validation/probes/fs-careg/build.sh first")
    return exe


def careg_runs(ws: Path, only: list[str] | None) -> list[tuple[str, dict[str, Path]]]:
    """Each run's name and its case files (copied once into ``oracles/inputs/fs-careg/<run>``)."""
    out: list[tuple[str, dict[str, Path]]] = []
    seen: set[tuple[str, ...]] = set()
    root = ws / "oracles" / "freesurfer-8.2.0" / "runs"
    for d in sorted(root.glob("*-classic*")):
        if only and not any(d.name.startswith(o) for o in only):
            continue
        run = Recording(d)
        step = run.select("mri_ca_register")
        want = {"norm.mgz": "mri/norm.mgz", "brainmask.mgz": "mri/brainmask.mgz",
                "talairach.lta": "mri/transforms/talairach.lta"}  # fmt: skip
        shas = {k: step.before[v] for k, v in want.items()}
        key = tuple(shas[k] for k in sorted(shas))
        if key in seen:
            continue
        seen.add(key)
        shas["talairach.m3z"] = step.outputs["mri/transforms/talairach.m3z"]
        case = ws / "oracles" / "inputs" / "fs-careg" / d.name
        case.mkdir(parents=True, exist_ok=True)
        files = {}
        for k, sha in shas.items():
            p = case / k
            if not p.is_file():
                shutil.copyfile(run.blob(sha), p)
            files[k] = p
        out.append((d.name, files))
    return out


def head_args(ws: Path, files: dict[str, Path]) -> list[str]:
    """The set-up's four arguments: the recorded step's, or the small case's."""
    if "small.gca" in files:
        return ["small.mgh", "-", "small.gca", "small.lta"]
    return ["norm.mgz", "brainmask.mgz", str(ws / FS_HOME / GCA), "talairach.lta"]


def small_case(ws: Path, port: Path) -> tuple[str, dict[str, Path]]:
    """The official test's small inputs, written by the port's ``careg_probe small``."""
    case = ws / "oracles" / "inputs" / "fs-careg" / "small"
    case.mkdir(parents=True, exist_ok=True)
    subprocess.run([str(port), "small", str(case)], check=True)
    return "small", {k: case / k for k in ("small.mgh", "small.gca", "small.lta")}


# The set's name in the work folders' names, so that several sets can run at once (relay 66).
WORK_TAG = [""]


def written(ops: list[str]) -> list[str]:
    return [ops[i + 1] for i, op in enumerate(ops[:-1]) if op in ("write", "dump")]


def run_official(exe: Path, ws: Path, name: str, files: dict[str, Path], ops: list[str],
                 threads: int, cache: bool = True,
                 extra_env: dict[str, str] | None = None) -> tuple[int, str, str, dict[str, bytes]]:  # fmt: skip
    work = ws / "oracles" / "inputs" / "fs-careg" / name / f"official-{WORK_TAG[0]}t{threads}"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    for k, src in files.items():
        shutil.copyfile(src, work / k)
    args = [*head_args(ws, files), *ops]
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "FS_DISABLE_LANG": "1",
           "OMP_NUM_THREADS": str(threads), **freesurfer_env(), **(extra_env or {})}  # fmt: skip
    outs = [work / f for f in written(ops)]
    if cache:
        done = oracle_cache.run([str(exe), *args], env=env, cwd=work, outputs=outs,
                                policy=oracle_cache.Policy(threads=threads, family="freesurfer"),
                                timeout=3600, runner="fs-careg-probe",
                                inputs=[work / k for k in files])  # fmt: skip
        rc, so, se = done.returncode, done.stdout, done.stderr
    else:
        p = subprocess.run([str(exe), *args], env=env, cwd=work, capture_output=True, text=True,
                           timeout=3600, check=False)  # fmt: skip
        rc, so, se = p.returncode, p.stdout, p.stderr
    return rc, so, se, {f: (work / f).read_bytes() for f in written(ops) if (work / f).is_file()}


def run_port(port: Path, ws: Path, name: str, files: dict[str, Path], ops: list[str],
             threads: int, mode: str,
             extra_env: dict[str, str] | None = None) -> tuple[int, str, str, dict[str, bytes]]:  # fmt: skip
    work = ws / "oracles" / "inputs" / "fs-careg" / name / f"port-{mode}-{WORK_TAG[0]}t{threads}"
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    for k, src in files.items():
        shutil.copyfile(src, work / k)
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    env.update(freesurfer_env())
    env.update(extra_env or {})
    args = [str(port), mode, str(threads), *head_args(ws, files), *ops]
    p = subprocess.run(args, env=env, cwd=work, capture_output=True, text=True, timeout=3600,
                       check=False)  # fmt: skip
    return (
        p.returncode,
        p.stdout,
        p.stderr,
        {f: (work / f).read_bytes() for f in written(ops) if (work / f).is_file()},
    )


def first_dump_differences(a: bytes, b: bytes, limit: int = 8) -> list[str]:
    out = []
    if a[:HEADER] != b[:HEADER]:
        out.append("header differs")
    n = (min(len(a), len(b)) - HEADER) // NODE.size
    for i in range(n):
        o = HEADER + i * NODE.size
        ra, rb = a[o : o + NODE.size], b[o : o + NODE.size]
        if ra == rb:
            continue
        va, vb = NODE.unpack(ra), NODE.unpack(rb)
        diff = [
            f"{FIELDS[k][0]} {va[k]!r} != {vb[k]!r}" for k in range(len(FIELDS)) if va[k] != vb[k]
        ]
        out.append(f"node {i}: " + "; ".join(diff[:6]))
        if len(out) >= limit:
            break
    if len(a) != len(b):
        out.append(f"sizes {len(a)} != {len(b)}")
    return out


THREAD_DEPENDENT = ("smooth ", "sse ", "rms ")


def masked(text: str, threads: int) -> tuple[str, list[str]]:
    """At several threads, the lines whose last bits follow FreeSurfer's thread count (FS-1402: the
    smoothness energy, the SSE that sums it and the RMS made from the SSE) taken out, returned apart."""
    if threads <= 1:
        return text, []
    keep, apart = [], []
    for line in text.splitlines(keepends=True):
        (apart if line.startswith(THREAD_DEPENDENT) else keep).append(line)
    return "".join(keep), [x.rstrip("\n") for x in apart]


TIMES = (re.compile(r"(#GCAMreg# .* tsec )\S+"), re.compile(r"(GCAMregister done in )\S+( min)"))


def untimed(text: str) -> str:
    """GCAMregister's two lines of timings with the times taken out (each side prints its own)."""
    text = TIMES[0].sub(r"\1T", text)
    return TIMES[1].sub(r"\1T\2", text)


def first_line_difference(a: str, b: str) -> str | None:
    la, lb = a.splitlines(), b.splitlines()
    for i, (x, y) in enumerate(zip(la, lb, strict=False)):
        if x != y:
            return f"line {i + 1}: {x!r} != {y!r}"
    if len(la) != len(lb):
        return f"lines {len(la)} != {len(lb)}"
    return None


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--set", default="init", choices=sorted(SETS))
    ap.add_argument("--runs", help="comma-separated run name prefixes (default: every classic run)")
    ap.add_argument("--port", type=Path, help="the port's careg_probe example")
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--dump", action="store_true", help="on a difference, compare full dumps")
    ap.add_argument(
        "--small",
        action="store_true",
        help="the official test's small inputs instead of the recorded heads",
    )
    ap.add_argument(
        "--self",
        action="store_true",
        help="compare the port at --threads with the port at one thread (no official run)",
    )
    ap.add_argument("--json", type=Path)
    a = ap.parse_args(argv)
    if a.self and a.port is None:
        raise SystemExit("--self needs --port")
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = probe_binary(ws)
    ops = SETS[a.set]
    WORK_TAG[0] = f"{a.set}-self-" if a.self else f"{a.set}-"
    rows = []
    if a.small:
        if a.port is None:
            raise SystemExit("--small needs --port (its inputs come from careg_probe small)")
        cases = [small_case(ws, a.port)]
    else:
        cases = careg_runs(ws, a.runs.split(",") if a.runs else None)
    xenv = SET_ENV.get(a.set)
    for name, files in cases:
        if a.self:
            off = (0, "", "", {})
        else:
            off = run_official(exe, ws, name, files, ops, a.threads, extra_env=xenv)
        row: dict = {"run": name, "official_status": off[0]}
        if a.small:
            row["official_sha256"] = {
                "stdout": hashlib.sha256(untimed(off[1]).encode()).hexdigest(),
                "stderr": hashlib.sha256(off[2].encode()).hexdigest(),
            }
        if off[0] != 0:
            row["official_stderr"] = off[2][-1000:]
        for mode in ("reproduce", "fix") if a.port else ():
            got = run_port(a.port, ws, name, files, ops, a.threads, mode, extra_env=xenv)
            if a.self:
                off = run_port(a.port, ws, name, files, ops, 1, mode, extra_env=xenv)
                row[f"{mode}_one_thread_status"] = off[0]
            mt = 1 if a.self else a.threads
            o_text, o_apart = masked(untimed(off[1]), mt)
            p_text, p_apart = masked(untimed(got[1]), mt)
            same = got[0] == off[0] and p_text == o_text and got[3] == off[3]
            if o_apart and mode == "reproduce":
                row["fs1402"] = sum(x != y for x, y in zip(o_apart, p_apart, strict=False))
            row[mode] = same
            if not same:
                row[f"{mode}_status"] = got[0]
                row[f"{mode}_stdout"] = first_line_difference(o_text, p_text)
                row[f"{mode}_files"] = sorted(k for k in off[3] if got[3].get(k) != off[3][k])
                if got[0] != 0:
                    row[f"{mode}_stderr"] = got[2][-1000:]
            if not same and a.dump and mode == "reproduce":
                dops = [("dump" if op == "hash" else op) for op in ops]
                k, out = 0, []
                for i, op in enumerate(dops):
                    if op == "dump":
                        dops = [*dops[: i + 1], f"d{k}.bin", *dops[i + 1 :]]
                        k += 1
                o2 = run_official(exe, ws, name, files, dops, a.threads, cache=False)
                p2 = run_port(a.port, ws, name, files, dops, a.threads, mode)
                for j in range(k):
                    f = f"d{j}.bin"
                    if f in o2[3] and f in p2[3] and o2[3][f] != p2[3][f]:
                        out.append({f: first_dump_differences(o2[3][f], p2[3][f])})
                        break
                row["dump"] = out
        rows.append(row)
        print(json.dumps(row), flush=True)
    summary = {"set": a.set, "threads": a.threads, "runs": len(rows),
               "official_ok": sum(r["official_status"] == 0 for r in rows),
               "reproduce_identical": sum(bool(r.get("reproduce")) for r in rows),
               "fix_identical": sum(bool(r.get("fix")) for r in rows)}  # fmt: skip
    print(json.dumps(summary))
    if a.json:
        a.json.write_text(json.dumps({"summary": summary, "rows": rows}, indent=1) + "\n",
                          encoding="utf-8")  # fmt: skip
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
