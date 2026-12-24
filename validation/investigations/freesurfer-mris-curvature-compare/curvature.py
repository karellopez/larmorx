# SPDX-License-Identifier: Apache-2.0
"""``mris_curvature`` as a black box: a candidate against FreeSurfer 8.2.0's program, file for file.

An open comparison tool (``README.md``; the specs are ``specs/freesurfer-mris-curvature.md`` and ``specs/mris_curvature.md``). It holds
no FreeSurfer code: the official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``).

- ``recorded``: recon-all's four calls on the six recorded heads, 24 in all: both curvature files of each and both streams;
- ``cases``: short calls on fsaverage5's left white surface (10,242 vertices) and command lines that end early: the same, and the exit status;
- ``speed``: both programs in turns.

No call sets a diagnostic level (``-v``, the variable ``DIAG``): FreeSurfer's licence check would print the licence file.
"""

from __future__ import annotations

import argparse
import gzip
import os
import re
import shlex
import shutil
import statistics
import struct
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-inflate-compare"))

import inflate as inf  # noqa: E402  (its folder; it puts the sphere tool's folder on the path)
import sphere as sp  # noqa: E402
from compare import HEADS, fs_home, official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

#: recon-all's two calls a hemisphere (made in the subject's ``surf`` folder) and the surface each reads
CALLS = {
    "white": (["-w", "-seed", "1234", "{h}.white.preaparc"], "{h}.white.preaparc"),
    "inflated": (["-seed", "1234", "-thresh", ".999", "-n", "-a", "5", "-w", "-distances", "10", "10", "{h}.inflated"], "{h}.inflated"),
}  # fmt: skip


def top() -> Path:
    return ws() / "oracles" / "inputs" / "fs-curvature-compare"


def values(path: Path) -> np.ndarray | None:
    """A curvature file's numbers, or none for another kind of file."""
    b = path.read_bytes()
    return np.frombuffer(b, ">f4", offset=15).astype(float) if b[:3] == b"\xff\xff\xff" else None


def compare_files(a: Path, b: Path) -> str:
    """What differs between two files, or nothing."""
    if a.is_file() and b.is_file() and (x := values(a)) is not None and (y := values(b)) is not None:  # fmt: skip
        if a.read_bytes() == b.read_bytes():
            return ""
        if len(x) != len(y):
            return "another length"
        s = float(np.std(x)) or 1.0
        return f"{int((x != y).sum())} of {len(x)} values, largest {np.abs(x - y).max():.3g} ({np.abs(x - y).max() / s:.2g} standard deviations)"
    if a.is_file() and b.is_file() and a.name.endswith(".mgz"):  # zlib's own bytes are free
        return "" if gzip.decompress(a.read_bytes()) == gzip.decompress(b.read_bytes()) else "another volume"  # fmt: skip
    return inf.compare_files(a, b)


def stream(text: str) -> list[str]:
    """A stream's lines, the work folder's own name hidden, a candidate's notices of defects left out."""
    lines = (re.sub(r"\S*/(fs-curvature-compare)/\S*?-(fs|candidate)/", "<work>/", x.rstrip()) for x in re.split(r"[\n\r]", text))  # fmt: skip
    return [x for x in lines if "upstream defect FS-" not in x]


def run_official(argv: list[str], cwd: Path, inputs: list[Path], outputs: list[Path], threads: int, timeout: int = 1800):  # type: ignore[no-untyped-def]  # fmt: skip
    return oracle_cache.run(["mris_curvature", *argv], env=official_env(threads, cwd), cwd=cwd, outputs=outputs, policy=sp.policy(threads),
                            timeout=timeout, runner="fs-curvature-compare", inputs=inputs)  # fmt: skip


def recorded(args: argparse.Namespace) -> int:
    good = total = 0
    for head in args.heads.split(","):
        surf = sp.recorded(head) / "surf"
        for h in sp.HEMIS:
            for call in args.calls.split(","):
                argv, given = CALLS[call]
                argv, given = [a.replace("{h}", h) for a in argv], given.replace("{h}", h)
                sides = {}
                for who in ("fs", "candidate"):
                    d = inf.fresh(top() / head / f"{call}-{h}-{who}")
                    shutil.copyfile(surf / given, d / given)
                    sides[who] = (d, run_official(argv, d, [d / given], [d], args.threads) if who == "fs" else inf.run_candidate(args.candidate, argv, d))  # fmt: skip
                (a, x), (b, y) = sides["fs"], sides["candidate"]
                left = [f"{given}.{k}" for k in "KH"]
                again = [f for f in left if compare_files(surf / f, a / f)]
                if again:
                    print(f"  FreeSurfer's own run differs from the recorded one: {', '.join(again)}")  # fmt: skip
                good += inf.verdict(f"{head} {h} {call}", [(f, compare_files(a / f, b / f)) for f in left],
                                    (stream(x.stdout) == stream(y.stdout), stream(x.stderr) == stream(y.stderr)), (x.returncode, y.returncode))  # fmt: skip
                total += 1
    print(f"{good} of {total} equal")
    return 0 if good == total else 1


def patch(surface: Path, to: Path) -> None:
    """A patch file of the surface: its vertices above the middle of its box, those beside a vertex left out marked as the border."""
    x, f = sp.read_surface(surface)
    keep = x[:, 2] > (x[:, 2].min() + x[:, 2].max()) / 2
    cut = np.zeros(len(x), bool)
    inside = keep[f]
    cut[f[inside.any(1) & ~inside.all(1)].ravel()] = True
    out = [struct.pack(">2i", -1, int(keep.sum()))]
    for v in np.flatnonzero(keep):
        out.append(struct.pack(">i3f", -(v + 1) if cut[v] else v + 1, *(float(c) for c in x[v])))
    to.write_bytes(b"".join(out))


def case_list() -> list[tuple[str, list[str]]]:
    """Calls on fsaverage5's ``lh.white`` (``lh.in``), with ``lh.smoothwm``, ``lh.sphere``, ``lh.orig`` and a patch beside it."""
    s = "lh.in"
    out = [("recon-all-white", ["-w", "-seed", "1234", s]), ("recon-all-inflated", [*CALLS["inflated"][0][:-1], s]), ("plain", [s]), ("w", ["-w", s])]  # fmt: skip
    out += [(f"nbrs={n}", ["-nbrs", n, "-w", s]) for n in ("1", "3", "0", "4")]
    out += [(f"thresh={p}", ["-thresh", p, "-w", s]) for p in ("0", "0.5", "0.9", "1", "-1")]
    out += [("average", ["-a", "3", "-w", s]), ("normalize", ["-n", "-w", s]), ("median", ["-median", "-n", "-w", s]), ("suffix", ["-suffix", ".s", "-w", s]),
            ("all-kinds", ["-diff", "-ratio", "-contrast", "-max", "-min", s]), ("all-kinds-normalized", ["-ratio", "-contrast", "-max", "-min", "-a", "2", "-n", s]),
            ("stretch", ["-stretch", s]), ("negative", ["-neg", s]), ("mgz", ["-mgz", "-w", s]), ("distances-few", ["-seed", "7", "-distances", "4", "3", "-w", s]),
            ("vnum", ["-vnum", "5", "6", "-seed", "-7", "-w", s]), ("distance", ["-distance", "4", "-w", s]), ("patch", ["-p", "-w", "-neg", "lh.patch"]),
            ("extra-argument", ["-w", s, "-n"])]  # fmt: skip
    out += [(f"curvs-{k}", [f"-{k}", s, "2", f"out.{k}"]) for k in ("curvs", "H", "K", "k1", "k2", "k1k2")]  # fmt: skip
    out += [("no-arguments", []), ("w-alone", ["-w"]), ("help", ["--help"]), ("question", ["-?"]), ("u", ["-u"]), ("unknown", ["-zzz", s]), ("dash", ["-", s]),
            ("missing-value", ["-a"]), ("missing-surface", ["-w", "lh.none"]), ("curvs-missing", ["-curvs", "lh.none", "2", "x"]), ("version-later", ["---version", s])]  # fmt: skip
    return out


def cases(args: argparse.Namespace) -> int:
    good = total = 0
    five = fs_home() / "subjects" / "fsaverage5" / "surf"
    for name, argv in case_list():
        if args.only and name not in args.only.split(","):
            continue
        sides = {}
        for who in ("fs", "candidate") if args.candidate else ("fs",):
            d = inf.fresh(top() / "cases" / f"{name}-{who}")
            for g, f in (("lh.in", "lh.white"), ("lh.smoothwm", "lh.smoothwm"), ("lh.sphere", "lh.sphere"), ("lh.orig", "lh.orig")):  # fmt: skip
                shutil.copyfile(five / f, d / g)
            patch(d / "lh.in", d / "lh.patch")
            given = sorted(d.iterdir())
            sides[who] = (d, run_official(argv, d, given, [d], 1) if who == "fs" else inf.run_candidate(args.candidate, argv, d))  # fmt: skip
        a, x = sides["fs"]
        inputs = {g.name for g in given}
        made = sorted(p.name for p in a.iterdir() if p.name not in inputs)
        if not args.candidate:
            print(f"{name}: status {x.returncode}, files {' '.join(made)}")
            continue
        b, y = sides["candidate"]
        made += [m for m in sorted(p.name for p in b.iterdir() if p.name not in inputs) if m not in made]  # fmt: skip
        good += inf.verdict(name, [(m, compare_files(a / m, b / m)) for m in made], (stream(x.stdout) == stream(y.stdout), stream(x.stderr) == stream(y.stderr)),
                            (x.returncode, y.returncode))  # fmt: skip
        total += 1
    if args.candidate:
        print(f"{good} of {total} equal")
    return 0 if good == total else 1


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer's program (never served from the cache) and the candidate in turns, recon-all's calls."""
    for n in (int(x) for x in args.threads.split(",")):
        for call in args.calls.split(","):
            argv, given = CALLS[call]
            argv, given = [a.replace("{h}", args.hemi) for a in argv], given.replace("{h}", args.hemi)  # fmt: skip
            times: dict[str, list[float]] = {}
            for _ in range(args.repeats):
                for who in ("FreeSurfer", "candidate"):
                    d = inf.fresh(top() / args.head / f"speed-{who}")
                    shutil.copyfile(sp.recorded(args.head) / "surf" / given, d / given)
                    program = [str(fs_home() / "bin" / "mris_curvature")] if who == "FreeSurfer" else shlex.split(args.candidate.replace("{threads}", str(n)))  # fmt: skip
                    env = official_env(n, d) if who == "FreeSurfer" else dict(os.environ, OMP_NUM_THREADS=str(n))  # fmt: skip
                    t0 = time.monotonic()
                    subprocess.run([*program, *argv], cwd=d, env=env, capture_output=True, check=True)  # fmt: skip
                    times.setdefault(who, []).append(time.monotonic() - t0)
            f, c = (statistics.median(times[w]) for w in ("FreeSurfer", "candidate"))
            print(f"{args.head} {args.hemi} {call} {n} threads: FreeSurfer {f:.2f} s, candidate {c:.2f} s ({f / c:.1f} times)", flush=True)  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    r = sub.add_parser("recorded")
    r.add_argument("--candidate", required=True)
    r.add_argument("--heads", default=",".join(HEADS))
    r.add_argument("--calls", default="white,inflated")
    r.add_argument("--threads", type=int, default=1, help="FreeSurfer's")
    r.set_defaults(run=recorded)
    c = sub.add_parser("cases")
    c.add_argument("--candidate")
    c.add_argument("--only")
    c.set_defaults(run=cases)
    s = sub.add_parser("speed")
    s.add_argument("--candidate", required=True, help="{threads} in it becomes the count")
    s.add_argument("--head", default="ds000005-sub-01")
    s.add_argument("--hemi", default="lh")
    s.add_argument("--calls", default="white,inflated")
    s.add_argument("--threads", default="1,4,8")
    s.add_argument("--repeats", type=int, default=3)
    s.set_defaults(run=speed)
    args = ap.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
