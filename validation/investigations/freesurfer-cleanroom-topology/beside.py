# SPDX-License-Identifier: Apache-2.0
"""``mris_fix_topology``'s clean room beside FreeSurfer's official program, from outside (``README.md``)."""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mris-fix-topology-compare"))

import topology as t  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

#: The options that are known to be harmless; a debugging option of an official program prints the licence file.
HARMLESS = frozenset(
    ["-threads", "-mgz", "-genetic", "-optimize", "-random", "-variable", "-edge_table", "-add", "-noadd", "-movie", "-intersect", "-s", "-s0", "-rusage", "-sphere_smooth", "-mappings", "-verbose", "-warnings", "-errors", "-openmp", "-sdir", "-name", "-nomgz", "-sphere", "-inflated", "-orig", "-out", "-ga", "-seed", "-verbose_low", "-niters", "-patches", "-generations", "-save", "-int", "-smooth", "-match", "-select", "-eliminate", "-keep", "-brain", "-wm", "-surf", "-suffix", "-defect", "-correct_defect", "-wi", "-mri", "-curv", "-qcurv", "-unmri", "-vol"]
)  # fmt: skip
FILES = t.LEFT
LINES = re.compile(
    r"X=|fll=|generation |for the patch|CROSS|repl|Worst|Delet|CORRECTING|After |best fit|      |\d+ ambig|\d+ def|\d+ vert|\d+: |term|before |after "
)


def refuse(argv: list[str]) -> None:
    bad = [a for a in argv[1:] if a.startswith("-") and a not in HARMLESS and not re.fullmatch(r"-\d+", a)]  # fmt: skip
    if bad:
        raise SystemExit(f"refused: {bad}")


def subject(home: Path, head: str, hemi: str) -> Path:
    """A copy of what the program reads of a recorded head."""
    sub = home / t.HEADS[head]
    for d in ("surf", "mri", "label", "scripts/out"):
        (sub / d).mkdir(parents=True)
    for kind, names in t.NEEDS.items():
        for name in names:
            file = name if kind == "mri" else f"{hemi}.{name}"
            shutil.copyfile(t.sp.recorded(head) / kind / file, sub / kind / file)
    return sub


def recon_call(more: list[str], threads: int) -> list[str]:
    call = [a.replace("{n}", str(threads)).replace("{seed}", "1234") for a in t.ARGS]
    return ["mris_fix_topology", *call, "-verbose_low", *more]


def official(home: Path, cwd: Path, argv: list[str]) -> tuple[int, str]:
    refuse(argv)
    env = {**t.official_env(1, home), "SUBJECTS_DIR": str(home)}
    given = sorted(p for p in home.rglob("*") if p.is_file())
    done = oracle_cache.run(argv, env=env, cwd=cwd, outputs=[home], policy=t.sp.policy(1), timeout=7200, runner="fs-topology-cleanroom", inputs=given)  # fmt: skip
    return done.returncode, done.stdout + done.stderr


def ours(
    program: str, home: Path, cwd: Path, argv: list[str], threads: int
) -> tuple[int, str, float]:
    env = {**t.official_env(threads, home), "SUBJECTS_DIR": str(home)}
    env["LARMORX_UPSTREAM_DEFECTS"] = os.environ.get("LARMORX_UPSTREAM_DEFECTS", "reproduce")
    t0 = time.monotonic()
    done = subprocess.run([*shlex.split(program), *argv], cwd=cwd, env=env, capture_output=True, text=True, check=False)  # fmt: skip
    return done.returncode, done.stdout + done.stderr, time.monotonic() - t0


def told(text: str) -> list[str]:
    """The lines about the work, without paths and times."""
    return [x for x in text.splitlines() if LINES.match(x) and "/" not in x]


def beside(a: str, b: str) -> str:
    """How two runs' lines differ: standard error's and standard output's are looked at as one set."""
    x, y = told(a), told(b)
    off = [p for p in x if p not in set(y)] + [q for q in y if q not in set(x)]
    first = f": {off[0][:110]}" if off else ""
    return f"{len(x)} lines, {len(y)} the official run's, {len(off)} in one alone{first}"


def numbers(path: Path) -> bytes:
    """A surface's vertices and faces, or a whole file."""
    b = path.read_bytes()
    if not b.startswith(b"\xff\xff\xfe"):
        return b
    i = b.index(b"\n\n") + 2
    n, m = np.frombuffer(b, ">i4", 2, i)
    return b[i : i + 8 + 12 * (int(n) + int(m))]


def recorded(args: argparse.Namespace) -> int:
    bad = 0
    for head in args.heads.split(","):
        for hemi in t.sp.HEMIS:
            with tempfile.TemporaryDirectory(dir=args.scratch) as home:
                sub = subject(Path(home), head, hemi)
                argv = [*recon_call([], args.threads), t.HEADS[head], hemi]
                status, text, seconds = ours(args.program, Path(home), sub / "scripts", argv, args.threads)  # fmt: skip
                want = t.sp.recorded(head) / "surf"
                same = [
                    (sub / "surf" / f"{hemi}.{n}").is_file()
                    and numbers(sub / "surf" / f"{hemi}.{n}") == numbers(want / f"{hemi}.{n}")
                    for n in FILES
                ]
                logs = [t.folder(head, hemi, "r", w) / "run.log" for w in ("fs", "replica")]
                log = next((x.read_text() for x in logs if x.is_file()), "")
                print(f"{head} {hemi}: status {status}, {sum(same)} of {len(same)} files the recorded ones, {beside(text, log)}; {seconds:.1f} s at {args.threads} threads", flush=True)  # fmt: skip
                bad += status != 0 or not all(same)
    return bad


def both(args: argparse.Namespace, more: list[str], home: Path) -> tuple[Path, Path]:
    """Both programs on one call; their folders."""
    subs = []
    for who in ("official", "ours"):
        place = home / who
        sub = subject(place, args.head, args.hemi)
        argv = [*recon_call(more, 1), t.HEADS[args.head], args.hemi]
        if who == "official":
            status, text = official(place, sub / "scripts", argv)
        else:
            status, text, _ = ours(args.program, place, sub / "scripts", argv, args.threads)
        (place / "run.log").write_text(text)
        print(f"{who}: status {status}")
        subs.append(sub)
    return subs[0], subs[1]


def one(args: argparse.Namespace) -> int:
    with tempfile.TemporaryDirectory(dir=args.scratch) as home:
        both(args, args.more, Path(home))
        a, b = ((Path(home) / w / "run.log").read_text() for w in ("ours", "official"))
        x, y = (re.findall(r"for the patch #\d+, we have fitness = (-?[\d.]+)", q) for q in (a, b))
        off = [(k, p, q) for k, (p, q) in enumerate(zip(x, y, strict=False)) if p != q]
        print(f"first patches: {len(y) - len(off)} of {len(y)} with the official fitness", off[:5])
        print(beside(a, b))
        return int(bool(off) or len(x) != len(y))


def patches(args: argparse.Namespace) -> int:
    with tempfile.TemporaryDirectory(dir=args.scratch) as home:
        d = str(args.defect)
        a, b = both(args, [*args.more, "-correct_defect", d, "-save", "out", d], Path(home))
        bad = n = 0
        for f in sorted((a / "scripts" / "out").glob(f"rh.defect_{d}_select*")):
            n += 1
            g = b / "scripts" / "out" / f.name
            if not g.is_file() or numbers(f) != numbers(g):
                bad += 1
                print(f"{f.name}: different")
        print(f"{n - bad} of {n} saved surfaces the official ones, bit for bit")
        return bad


def balls(args: argparse.Namespace) -> int:
    """The crate's own cases (``LARMORX_KEEP_TOPOLOGY``) by the official program: the same sums of its files."""
    call = "-nomgz -brain brain.mgh -wm wm.mgh -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh"

    def total(b: bytes) -> str:
        return hashlib.sha256(b).hexdigest()[:16]

    bad = 0
    for case in sorted(Path(args.folder).iterdir()):
        words, _, got = (case / "ours.txt").read_text().splitlines()[:3]
        with tempfile.TemporaryDirectory(dir=args.scratch) as home:
            sub = Path(home) / "s"
            shutil.copytree(case / "s", sub)
            (sub / "surf" / "saved").mkdir()
            status, _ = official(Path(home), sub / "surf", ["mris_fix_topology", *call.split(), *words.split(), "-verbose_low", "s", "lh"])  # fmt: skip
            theirs = [total(numbers(sub / "surf" / f"lh.{n}")) for n in FILES]
            saved = sorted((sub / "surf" / "saved").iterdir())
            if saved:
                theirs.append(total(b"".join(f.name.encode() + total(numbers(f)).encode() for f in saved)))  # fmt: skip
        same = got.split() == theirs
        bad += not same
        print(f"{case.name}: status {status}, {'the same files' if same else 'different files'}")
    return bad


def kept(home: Path) -> dict[str, bytes]:
    """Every file below a folder: a surface's vertices and faces, or the whole file."""
    return {str(f.relative_to(home)): numbers(f) for f in sorted(home.rglob("*")) if f.is_file()}


def stream(text: str, home: Path) -> list[str]:
    """A stream's lines, without what differs between two runs of one program."""
    text = text.replace(str(home), "<home>")
    text = re.sub(r"(topology fixing took|FSRUNTIME@.*?h) +[\d.]+", r"\1 <time>", text)
    text = re.sub(r"(VmPeak +)\d+", r"\1<n>", text)
    text = re.sub(r"\d+ threads\n", "<n> threads\n", text)
    return [x for x in text.split("\n") if not x.startswith("larmorx: ")]


def far(a: bytes, b: bytes) -> str:
    """How two surfaces of the same size differ."""
    if len(a) != len(b) or len(a) < 8:
        return f"{len(a)} and {len(b)} bytes"
    n = int(np.frombuffer(a, ">i4", 1)[0])
    if not 0 < n <= len(a) // 12:
        return f"{sum(x != y for x, y in zip(a, b, strict=True))} bytes"
    x, y = (np.frombuffer(q, ">f4", 3 * n, 8).reshape(-1, 3) for q in (a, b))
    d = np.abs(x - y).max(axis=1)
    faces = a[8 + 12 * n :] != b[8 + 12 * n :]
    return f"{int((d > 0).sum())} of {n} vertices, up to {d.max():.4f}{', other faces' if faces else ''}"


def calls(args: argparse.Namespace) -> int:
    """Both programs on the calls of a file: ``<name> | <folder of a ball, or head:hemi> | <NAME=value ...> | <options>``."""
    call = {
        "ball": "-sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -nomgz -brain brain.mgh -wm wm.mgh",
        "head": "-threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh",
    }
    bad = 0
    for line in Path(args.file).read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, on, more, words = (w.strip() for w in line.split("|"))
        if args.only and not re.search(args.only, name):
            continue
        extra = dict(w.split("=", 1) for w in more.split())
        with tempfile.TemporaryDirectory(dir=args.scratch) as home:
            got = []
            for who in "ab":
                place = Path(home) / who
                if ":" in on:
                    head, hemi = on.split(":")
                    sub, kind = subject(place, head, hemi), "head"
                else:
                    sub, hemi, kind = place / "s", "lh", "ball"
                    shutil.copytree(Path(args.balls) / on / "s", sub)
                (sub / "surf" / "out").mkdir(exist_ok=True)
                argv = ["mris_fix_topology", *call[kind].split(), *words.split(), sub.name, hemi]
                if who == "a":
                    refuse(argv)
                    env = {**t.official_env(1, place), "SUBJECTS_DIR": str(place), **extra}
                    given = sorted(p for p in place.rglob("*") if p.is_file())
                    done = oracle_cache.run(argv, env=env, cwd=sub / "surf", outputs=[place], policy=t.sp.policy(1), timeout=7200, runner="fs-topology-cleanroom", inputs=given)  # fmt: skip
                else:
                    env = {**t.official_env(args.threads, place), "SUBJECTS_DIR": str(place), **extra}  # fmt: skip
                    env["LARMORX_UPSTREAM_DEFECTS"] = os.environ.get("LARMORX_UPSTREAM_DEFECTS", "reproduce")  # fmt: skip
                    t0 = time.monotonic()
                    done = subprocess.run([*shlex.split(args.program), *argv], cwd=sub / "surf", env=env, capture_output=True, text=True, check=False)  # fmt: skip
                    seconds = time.monotonic() - t0
                status = (
                    139
                    if done.returncode == -11
                    else 134
                    if done.returncode == -6
                    else done.returncode
                )
                got.append((status, stream(done.stdout, place), stream(done.stderr, place), kept(place)))  # fmt: skip
                if args.keep:
                    to = Path(args.keep) / name / {"a": "official", "b": "ours"}[who]
                    shutil.rmtree(to, ignore_errors=True)
                    shutil.copytree(place, to)
                    (to / "out.txt").write_text("\n".join(got[-1][1]))
                    (to / "err.txt").write_text("\n".join(got[-1][2]))
        a, b = got
        wrong = []
        if a[0] != b[0]:
            wrong.append(f"status {a[0]} and {b[0]}")
        for k, what in ((1, "output"), (2, "errors")):
            if a[k] != b[k]:
                pairs = [(x, y) for x, y in zip(a[k], b[k], strict=False) if x != y]
                first = pairs[0] if pairs else (len(a[k]), len(b[k]))
                n = len(pairs) + abs(len(a[k]) - len(b[k]))
                wrong.append(f"{what}: {n} lines, first {first[0]!r:.150} | {first[1]!r:.150}")
        files = sorted(set(a[3]) | set(b[3]))
        off = [f for f in files if a[3].get(f) != b[3].get(f)]
        for f in off[:4]:
            if f in a[3] and f in b[3]:
                wrong.append(f"{f}: {far(a[3][f], b[3][f])}")
            else:
                wrong.append(f"{f}: only {'the official' if f in a[3] else 'our'} program's")
        if off[4:]:
            wrong.append(f"and {len(off) - 4} files more")
        bad += bool(wrong)
        print(f"{name}: status {a[0]}, {len(files)} files, {seconds:.1f} s: {'the same' if not wrong else 'DIFFERENT'}", *wrong, sep="\n    ", flush=True)  # fmt: skip
    print(f"{bad} calls differ")
    return bad


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--program", default="", help="larmorx's command line; a program's name and arguments follow")  # fmt: skip
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--scratch", help="where the copies of the subjects go")
    sub = ap.add_subparsers(required=True)
    r = sub.add_parser("recorded")
    r.add_argument("--heads", default=",".join(t.HEADS))
    r.set_defaults(run=recorded)
    for name, run in (("one", one), ("patches", patches)):
        q = sub.add_parser(name)
        q.add_argument("--head", required=True)
        q.add_argument("--hemi", required=True)
        if name == "patches":
            q.add_argument("--defect", type=int, required=True)
        q.add_argument("more", nargs="*")
        q.set_defaults(run=run)
    b = sub.add_parser("balls")
    b.add_argument("--folder", required=True)
    b.set_defaults(run=balls)
    c = sub.add_parser("calls")
    c.add_argument("--file", required=True)
    c.add_argument("--balls", default="", help="the folder of LARMORX_KEEP_TOPOLOGY")
    c.add_argument("--only", help="the calls whose names match")
    c.add_argument("--keep", help="a folder the two runs of each call are kept in")
    c.set_defaults(run=calls)
    args = ap.parse_args()
    return min(args.run(args), 1)


if __name__ == "__main__":
    sys.exit(main())
