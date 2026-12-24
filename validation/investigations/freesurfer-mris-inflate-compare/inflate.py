# SPDX-License-Identifier: Apache-2.0
"""``mris_inflate`` as a black box: a candidate against FreeSurfer 8.2.0's program, file for file.

An open comparison tool (``README.md``; the specs are ``specs/freesurfer-mris-inflate.md`` and ``specs/mris_inflate.md``). It holds
no FreeSurfer code: the official program is run, never read, through the oracle-output cache (``docs/validation/oracle-cache.md``).

- ``recorded``: recon-all's four calls on the six recorded heads, 24 in all: every coordinate, every value of the sulcal depth, the faces,
  the surface file's tags and both streams;
- ``cases``: short calls on fsaverage5's left white surface (10,242 vertices) and command lines that end early: the same, and the exit status;
- ``speed``: both programs in turns.

No call sets a diagnostic level (``-v``, ``-w``, the variable ``DIAG``): FreeSurfer's licence check would print the licence file.
"""

from __future__ import annotations

import argparse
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
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-sphere-compare"))

import sphere as sp  # noqa: E402
from compare import HEADS, fs_home, official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

#: recon-all's two calls a hemisphere, and the files each reads and leaves
CALLS = {
    "nofix": (["-no-save-sulc", "../surf/{h}.smoothwm.nofix", "../surf/{h}.inflated.nofix"], "{h}.smoothwm.nofix", ["{h}.inflated.nofix"]),
    "final": (["../surf/{h}.smoothwm", "../surf/{h}.inflated"], "{h}.smoothwm", ["{h}.inflated", "{h}.sulc"]),
}  # fmt: skip


def top() -> Path:
    return ws() / "oracles" / "inputs" / "fs-inflate-compare"


# ---------------------------------------------------------------- files and streams


def parts(path: Path) -> dict[str, object]:
    """A triangle file cut into what is compared: the counts, coordinates and faces as bytes, and the tags after them, the
    creator's line left out, the command lines up to their time stamps, the last one without its program's name."""
    b = path.read_bytes()
    if b[:3] != b"\xff\xff\xfe":
        return {"bytes": b}
    at = b.index(b"\n\n") + 2
    nv, nf = struct.unpack(">2i", b[at : at + 8])
    x, f = at + 8, at + 8 + 12 * nv
    out: dict[str, object] = {
        "counts": (nv, nf),
        "coordinates": b[x:f],
        "faces": b[f : f + 12 * nf],
    }
    t, k, lines = b[f + 12 * nf :], 0, []
    other = b""
    while k + 12 <= len(t):
        tag = struct.unpack(">i", t[k : k + 4])[0]
        if tag == 3:
            n = struct.unpack(">q", t[k + 4 : k + 12])[0]
            lines.append(t[k + 12 : k + 12 + n].split(b"\0")[0].decode("latin-1"))
            k += 12 + n
        else:
            e = t.find(b"\0\0\0\x03\0\0\0\0", k)
            e = len(t) if e < 0 else e
            other += t[k:e]
            k = e
    # the version, date, user and machine of the run are its own
    lines = [re.sub(r"  TimeStamp: .*", "", x) for x in lines]
    if lines:
        lines[-1] = re.sub(r"(ProgramArguments: )\S+", r"\1<program>", lines[-1])
    return {**out, "tags": other, "command lines": lines}


def compare_files(a: Path, b: Path) -> str:
    """What differs between two files, or nothing."""
    if a.is_file() != b.is_file():
        return "only FreeSurfer's is there" if a.is_file() else "only the candidate's is there"
    if not a.is_file():
        return ""
    if a.name.endswith((".sulc", ".depth")):
        x, y = a.read_bytes(), b.read_bytes()
        if x == y:
            return ""
        if len(x) != len(y) or x[:15] != y[:15]:
            return "another header or length"
        u, v = (np.frombuffer(z, ">f4", offset=15).astype(float) for z in (x, y))
        return f"{int((u != v).sum())} of {len(u)} values, largest {np.abs(u - v).max():.3g} mm"
    p, q = parts(a), parts(b)
    text = []
    for k in p.keys() | q.keys():
        if p.get(k) == q.get(k):
            continue
        if k == "coordinates" and p["counts"] == q.get("counts"):
            u, v = (np.frombuffer(z[k], ">f4").reshape(-1, 3).astype(float) for z in (p, q))  # type: ignore[arg-type]
            d = np.sqrt(((u - v) ** 2).sum(1))
            text.append(
                f"{int((d > 0).sum())} of {len(d)} vertices, mean {d.mean():.3g}, largest {d.max():.3g} mm"
            )
        else:
            text.append(str(k))
    return "; ".join(text)


def stream(text: str) -> list[str]:
    """A stream's lines, the resource usage's values and the minutes hidden, a candidate's notices of defects left out."""
    out = []
    for line in re.split(r"[\n\r]", text):
        line = re.sub(r"^(mris_inflate \w+)\s+\S.*$", r"\1 <n>", line.rstrip())
        line = re.sub(r"inflation took [\d.]+ minutes", "inflation took <n> minutes", line)
        if "upstream defect FS-" not in line:
            out.append(line)
    return out


def verdict(name: str, files: list[tuple[str, str]], streams: tuple[bool, bool], status: tuple[int, int]) -> bool:  # fmt: skip
    if status[0] < 0:  # FreeSurfer crashed: any ending is as good
        print(f"{name}: FreeSurfer ends with signal {-status[0]}, the candidate with status {status[1]}", flush=True)  # fmt: skip
        return True
    bad = [f"{n}: {t}" for n, t in files if t]
    if status[0] != status[1]:
        bad.append(f"status {status[1]}, FreeSurfer's {status[0]}")
    bad += [f"{w} differs" for w, s in zip(("standard output", "standard error"), streams, strict=True) if not s]  # fmt: skip
    print(f"{name}: " + ("equal" if not bad else "; ".join(bad)), flush=True)
    return not bad


# ---------------------------------------------------------------- the two programs


def run_official(argv: list[str], cwd: Path, home: Path, inputs: list[Path], outputs: list[Path], threads: int, timeout: int = 1800):  # type: ignore[no-untyped-def]  # fmt: skip
    return oracle_cache.run(["mris_inflate", *argv], env=official_env(threads, home), cwd=cwd, outputs=outputs, policy=sp.policy(threads),
                            timeout=timeout, runner="fs-inflate-compare", inputs=inputs)  # fmt: skip


def run_candidate(command: str, argv: list[str], cwd: Path, timeout: int = 1800) -> subprocess.CompletedProcess[str]:  # fmt: skip
    env = {k: v for k, v in os.environ.items() if not k.startswith(("DIAG", "FREESURFER"))}
    env |= {"LC_ALL": "C", "USER": "probe"}
    return subprocess.run([*shlex.split(command), *argv], cwd=cwd, capture_output=True, text=True, errors="replace", env=env, timeout=timeout)  # fmt: skip


def fresh(folder: Path) -> Path:
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    return folder


def recorded(args: argparse.Namespace) -> int:
    good = total = 0
    for head in args.heads.split(","):
        for h in sp.HEMIS:
            for call in args.calls.split(","):
                argv, given, left = CALLS[call]
                argv = [a.replace("{h}", h) for a in argv]
                sides = {}
                for who in ("fs", "candidate"):
                    sub = fresh(top() / head / f"{call}-{h}-{who}") / HEADS[head]
                    for d in ("surf", "scripts"):
                        (sub / d).mkdir(parents=True)
                    name = given.replace("{h}", h)
                    shutil.copyfile(sp.recorded(head) / "surf" / name, sub / "surf" / name)
                    if who == "fs":
                        ran = run_official(argv, sub / "scripts", sub.parent, [sub / "surf" / name], [sub / "surf"], args.threads)  # fmt: skip
                    else:
                        ran = run_candidate(args.candidate, argv, sub / "scripts")
                    sides[who] = (sub, ran)
                (a, x), (b, y) = sides["fs"], sides["candidate"]
                files = [(f, compare_files(a / "surf" / f, b / "surf" / f)) for f in (n.replace("{h}", h) for n in left)]  # fmt: skip
                # FreeSurfer's run here is recon-all's own again
                again = [f for f in (n.replace("{h}", h) for n in left) if compare_files(sp.recorded(head) / "surf" / f, a / "surf" / f)]  # fmt: skip
                if again:
                    print(
                        f"  FreeSurfer's own run differs from the recorded one: {', '.join(again)}"
                    )
                good += verdict(f"{head} {h} {call}", files, (stream(x.stdout) == stream(y.stdout), stream(x.stderr) == stream(y.stderr)),
                                (x.returncode, y.returncode))  # fmt: skip
                total += 1
    print(f"{good} of {total} equal")
    return 0 if good == total else 1


def case_list() -> list[tuple[str, list[str]]]:
    """Calls on fsaverage5's ``lh.white`` (``surf/lh.in``), most of ten steps in all or fewer, and command lines that end early."""
    run = ["surf/lh.in", "surf/lh.out"]
    few = ["-n", "2"]
    with_value = {
        "f": ["0.1"], "dist": ["0.5"], "spring": ["0.3"], "nspring": ["0.4"], "tspring": ["0.5"], "dt": ["0.5"], "m": ["0.5"], "b": ["2"],
        "e": ["0.1"], "tol": ["0.5"], "error_ratio": ["1.5"], "dt_inc": ["1.2"], "dt_dec": ["0.4"], "angle": ["0.5"], "area": ["0.5"], "avgs": ["3"],
        "curv": ["0.5"], "seed": ["7"], "threads": ["2"], "name": ["abc"], "sulc": ["depth"],
    }  # fmt: skip
    out = [
        ("recon-all", run),
        ("recon-all-nofix", ["-no-save-sulc", *run]),
        ("steps-0", ["-n", "0", *run]),
    ]
    out += [(f"a={v}", ["-a", v, *few, *run]) for v in ("0", "-1", "4", "3")]
    out += [(f"nbrs={v}", ["-nbrs", v, *few, *run]) for v in ("1", "3")]
    out += [(f"spring_norm={v}", ["-spring_norm", v, *few, *run]) for v in ("0.5", "0")]
    out += [(k, [f"-{k}", *v, *few, *run]) for k, v in with_value.items()]
    out += [(k, [f"-{k}", *few, *run]) for k in ("hvariable", "mm", "save-sulc", "lh", "rh", "T")]
    out += [("scale-0", ["-scale", "0", *few, *run]), ("scale_brain-0", ["-scale_brain", "0", *few, *run]), ("dist-no-number", ["-dist", "x", *few, *run])]  # fmt: skip
    out += [("to-the-target", ["-f", "0.12", *run]), ("lm", ["-lm", *few, *run]), ("sphere", ["-sphere", "0.5", *few, *run]), ("upper-case", ["-N", "2", "-A", "1", *run])]  # fmt: skip
    out += [
        ("bare-output", [*few, run[0], "lh.out"]),
        ("no-hemisphere", [*few, "surf/in", "surf/out"]),
    ]
    out += [("no-arguments", []), ("one-argument", run[:1]), ("help", ["--help"]), ("usage-letter", ["-u"]), ("question", ["-?"]), ("h", ["-h"]), ("dash", ["-", *run]),
            ("unknown", ["-zzz", *run]), ("missing-value", ["-n"]), ("input-missing", ["surf/none", run[1]]), ("output-unmade", ["-n", "0", run[0], "nofolder/lh.out"])]  # fmt: skip
    return out


def cases(args: argparse.Namespace) -> int:
    good = total = 0
    for name, argv in case_list():
        if args.only and name not in args.only.split(","):
            continue
        sides = {}
        for who in ("fs", "candidate") if args.candidate else ("fs",):
            d = fresh(top() / "cases" / f"{name}-{who}")
            (d / "surf").mkdir()
            white = fs_home() / "subjects" / "fsaverage5" / "surf" / "lh.white"
            given = [d / "surf" / "lh.in", d / "surf" / "in"]
            for g in given:
                shutil.copyfile(white, g)
            sides[who] = (d, run_official(argv, d, d, given, [d], 1) if who == "fs" else run_candidate(args.candidate, argv, d))  # fmt: skip
        a, x = sides["fs"]
        made = sorted(str(p.relative_to(a)) for p in a.rglob("*") if p.is_file())
        if not args.candidate:
            print(f"{name}: status {x.returncode}, files {' '.join(m for m in made if m not in ('surf/lh.in', 'surf/in'))}")  # fmt: skip
            continue
        b, y = sides["candidate"]
        made += [m for m in sorted(str(p.relative_to(b)) for p in b.rglob("*") if p.is_file()) if m not in made]  # fmt: skip
        good += verdict(name, [(m, compare_files(a / m, b / m)) for m in made], (stream(x.stdout) == stream(y.stdout), stream(x.stderr) == stream(y.stderr)),
                        (x.returncode, y.returncode))  # fmt: skip
        total += 1
    if args.candidate:
        print(f"{good} of {total} equal")
    return 0 if good == total else 1


def speed(args: argparse.Namespace) -> int:
    """FreeSurfer's program (never served from the cache) and the candidate in turns, recon-all's calls."""
    for n in (int(x) for x in args.threads.split(",")):
        times: dict[tuple[str, str], list[float]] = {}
        for _ in range(args.repeats):
            for call in args.calls.split(","):
                argv, given, _left = CALLS[call]
                argv = [a.replace("{h}", args.hemi) for a in argv]
                for who in ("FreeSurfer", "candidate"):
                    sub = fresh(top() / args.head / f"speed-{who}") / HEADS[args.head]
                    for d in ("surf", "scripts"):
                        (sub / d).mkdir(parents=True)
                    name = given.replace("{h}", args.hemi)
                    shutil.copyfile(sp.recorded(args.head) / "surf" / name, sub / "surf" / name)
                    program = [str(fs_home() / "bin" / "mris_inflate")] if who == "FreeSurfer" else shlex.split(args.candidate)  # fmt: skip
                    env = official_env(n, sub.parent) if who == "FreeSurfer" else dict(os.environ)
                    t0 = time.monotonic()
                    subprocess.run([*program, "-threads", str(n), *argv], cwd=sub / "scripts", env=env, capture_output=True, check=True)  # fmt: skip
                    times.setdefault((call, who), []).append(time.monotonic() - t0)
        for call in args.calls.split(","):
            f, c = (statistics.median(times[call, w]) for w in ("FreeSurfer", "candidate"))
            print(f"{args.head} {args.hemi} {call} {n} threads: FreeSurfer {f:.2f} s, candidate {c:.2f} s ({f / c:.1f} times)", flush=True)  # fmt: skip
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    sub = ap.add_subparsers(required=True)
    r = sub.add_parser("recorded")
    r.add_argument("--candidate", required=True)
    r.add_argument("--heads", default=",".join(HEADS))
    r.add_argument("--calls", default="nofix,final")
    r.add_argument("--threads", type=int, default=1, help="FreeSurfer's")
    r.set_defaults(run=recorded)
    c = sub.add_parser("cases")
    c.add_argument("--candidate")
    c.add_argument("--only")
    c.set_defaults(run=cases)
    s = sub.add_parser("speed")
    s.add_argument("--candidate", required=True)
    s.add_argument("--head", default="ds000005-sub-01")
    s.add_argument("--hemi", default="lh")
    s.add_argument("--calls", default="nofix,final")
    s.add_argument("--threads", default="1,4,8")
    s.add_argument("--repeats", type=int, default=3)
    s.set_defaults(run=speed)
    args = ap.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
