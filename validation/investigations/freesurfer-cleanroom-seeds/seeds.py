#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Other seeds, and other numbers, for the comparison loops of fs.maths, fs.mri and fs.volume.

    seeds.py run <module> <seed> <groups|all>        compare.py in both modes (fs.core's too)
    seeds.py diff <module> <seed> <groups|all> <mode>  its unexplained lines, gathered by where they differ
    seeds.py nan <module> <seed> <groups|all> <mode>   the same lines with two to four NaNs of different payloads
    seeds.py scaled maths <seed> <groups|all> <mode>   the same lines with matrices of badly scaled numbers (1e-22 to 1e22),
                                                       some of them singular
    seeds.py args <module> <seed> <groups|all> <mode>  the same lines with special numbers as the call's last ones
    seeds.py geometry volume <seed> <groups> <mode>    the same lines with geometries that tell apart the two ways
                                                       FreeSurfer sums a voxel-to-RAS translation

``--workspace`` holds ``oracles/``, ``--candidates`` the built programs ``fs-<module>-candidate``, ``--scratch`` a
folder of the run's own (two runs must not share one). Run it with ``PYTHONPATH=validation/src`` in a memory box."""

from __future__ import annotations

import argparse
import importlib.util
import random
import re
import struct
import subprocess
import sys
from collections import Counter, defaultdict
from pathlib import Path

INVESTIGATIONS = Path(__file__).resolve().parents[1]
NANS = [0x7FC00A01, 0xFFC00B02, 0x7FC00C03, 0xFFC00D04]
PLAIN = [0x3F800000, 0x40000000, 0x3F000000, 0x40A00000, 0xBF800000, 0x41200000, 0x3E800000]
SPECIAL8 = [
    "7fc00a01",
    "ffc00000",
    "7f800000",
    "ff800000",
    "80000000",
    "00000001",
    "4f000000",
    "cf000000",
    "501502f9",
    "3effffff",
]
SPECIAL16 = [
    "7ff8014020000000",
    "fff8000000000000",
    "7ff0000000000000",
    "fff0000000000000",
    "8000000000000000",
    "0000000000000001",
    "41dfffffffe00000",
    "4202a05f20000000",
    "c202a05f20000000",
    "3fdfffffffffffff",
]
HEX8 = r"[0-9a-f]{8}"


def load(module: str):
    path = INVESTIGATIONS / f"freesurfer-{module}-probe" / "compare.py"
    spec = importlib.util.spec_from_file_location(f"compare_{module}", path)
    loop = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = loop
    spec.loader.exec_module(loop)
    return loop


# ---- lines with other numbers ------------------------------------------------------------------------------------


def nan_volumes(rng: random.Random, line: str) -> str | None:
    """The float volumes of a line with NaNs among plain numbers."""
    t, i, met = line.split(), 0, False
    while i + 6 < len(t):
        try:
            w, h, d, kind, frames, header = (int(x) for x in t[i : i + 6])
        except ValueError:
            i += 1
            continue
        n = w * h * d * frames
        fill = re.fullmatch(r"-?\d+|[tir][-\d,]+", t[i + 6])
        if kind == 3 and header == 0 and min(w, h, d, frames) > 0 and 1 < n <= 400 and fill:
            v = [rng.choice(PLAIN) for _ in range(n)]
            for j, at in enumerate(rng.sample(range(n), min(n, rng.choice([2, 2, 3, 4])))):
                v[at] = NANS[j]
            t[i + 6] = "i" + ",".join(map(str, v))
            met = True
            i += 7
        else:
            i += 1
    return " ".join(t) if met else None


def nan_matrices(rng: random.Random, line: str) -> str | None:
    """The matrices of a line with NaNs among their numbers."""
    t, i, met = line.split(), 1, 0
    while i + 3 < len(t):
        if not all(re.fullmatch(r"\d+", x) for x in t[i : i + 3]) or t[i] not in "12":
            i += 1
            continue
        kind, rows, cols = (int(x) for x in t[i : i + 3])
        n, first = kind * rows * cols, i + 3
        numbers = t[first : first + n]
        if n > 1 and len(numbers) == n and all(re.fullmatch(HEX8, x) for x in numbers):
            for j, at in enumerate(rng.sample(range(n), min(n, rng.choice([2, 2, 3, 4])))):
                t[first + at] = f"{NANS[(j + met) % 4]:08x}"
            met += 1
            i = first + n
        else:
            i += 1
    return " ".join(t) if met else None


def scaled_matrices(rng: random.Random, line: str) -> str | None:
    """The matrices of a line with numbers of very different sizes (by the number, the row or the column), now and then
    with a column of zeros or one that repeats another: products that overflow, vanish or cancel."""
    t, i, met = line.split(), 1, 0
    while i + 3 < len(t):
        if not all(re.fullmatch(r"\d+", x) for x in t[i : i + 3]) or t[i] not in "12":
            i += 1
            continue
        kind, rows, cols = (int(x) for x in t[i : i + 3])
        n, first, width = kind * rows * cols, i + 3, kind * cols
        numbers = t[first : first + n]
        if n > 1 and len(numbers) == n and all(re.fullmatch(HEX8 + "|0", x) for x in numbers):
            how, most = rng.choice(["number", "row", "column"]), rng.choice([4, 10, 16, 22])
            power = [rng.uniform(-most, most) for _ in range(n)]
            v = []
            for k in range(n):
                p = power[k if how == "number" else k // width if how == "row" else k % width]
                x = rng.choice([1, -1]) * rng.choice([rng.randint(1, 9), rng.uniform(1, 10)])
                v.append(x * 10.0**p)
            if rng.random() < 0.4:
                to, of = rng.randrange(width), rng.choice([-1, rng.randrange(width)])
                for r in range(rows):
                    v[r * width + to] = v[r * width + of] if of >= 0 else 0.0
            if rng.random() < 0.3:
                v[rng.randrange(n)] = rng.choice([0.0, 1e38, -3e38, 1e-38, 1e-45])
            t[first : first + n] = [struct.pack(">f", x).hex() for x in v]
            met += 1
            i = first + n
        else:
            i += 1
    return "@2 " + " ".join(x for x in t if x[0] != "@") if met else None


def nan_numbers(rng: random.Random, line: str) -> str | None:
    """The float arguments of a line with NaNs among them."""
    t = line.split()
    at = [i for i, x in enumerate(t) if re.fullmatch(HEX8, x)]
    if not 2 <= len(at) <= 40:
        return None
    for j, i in enumerate(rng.sample(at, rng.choice([2, 2, 3]) if len(at) > 2 else 2)):
        t[i] = f"{NANS[j]:08x}"
    return " ".join(t)


def special_arguments(rng: random.Random, line: str) -> str | None:
    """One or two of a call's last floats or doubles special."""
    t = line.split()
    last = range(max(1, len(t) - 14), len(t))
    at = [i for i in last if re.fullmatch(f"{HEX8}|[0-9a-f]{{16}}", t[i])]
    if not at:
        return None
    for i in rng.sample(at, min(len(at), rng.choice([1, 1, 2]))):
        t[i] = rng.choice(SPECIAL8 if len(t[i]) == 8 else SPECIAL16)
    return "@2 " + " ".join(x for x in t if x[0] != "@")


def hard_geometry(rng: random.Random, dims: list[int]) -> tuple[str, str, str]:
    """Sizes, cosines and a centre for which the translation summed in single precision differs from the one summed
    in double precision, in two rows or more."""
    import numpy as np

    f = np.float32
    show = lambda v: " ".join(struct.pack(">f", float(x)).hex() for x in v) + " "  # noqa: E731
    half = [f(d / 2) for d in dims]
    for _ in range(4000):
        turn = np.linalg.qr(np.array([[rng.gauss(0, 1) for _ in range(3)] for _ in range(3)]))[0]
        turn = turn.astype(f)
        sizes = [f(rng.choice([0.5, 1, 1.25, 0.9375, 2, 1.1])) for _ in range(3)]
        centre = [f(rng.uniform(-9, 9)) for _ in range(3)]
        differ = 0
        for r in range(3):
            row = [f(turn[r, j] * sizes[j]) for j in range(3)]
            single = f(0)
            for m, n in zip(row, half, strict=True):
                single = f(single + f(m * n))
            double = f(sum(float(m) * float(n) for m, n in zip(row, half, strict=True)))
            differ += f(centre[r] - single) != f(float(centre[r]) - float(double))
        if differ >= 2:
            break
    return show(sizes), show([turn[r, j] for j in range(3) for r in range(3)]), show(centre)


def hard_geometries(rng: random.Random, line: str) -> str | None:
    """Every geometry of a line replaced by a hard one."""
    tail = rf"((?:{HEX8} ){{3}})(\d+ )((?:{HEX8} ){{9}})((?:{HEX8} ){{3}})((?:{HEX8} ){{3}})"
    volume = re.compile(rf"(?<=\s)((?:\d+ ){{3}}\d+ \d+ [01] \S+ ){tail}")
    alone = re.compile(rf"(?<=\s)(\d+ \d+ \d+ ){tail}")

    def other(m: re.Match[str]) -> str:
        dims = [int(x) for x in m[1].split()[:3]]
        if min(dims) < 1:
            return m[0]
        sizes, turn, centre = hard_geometry(rng, dims)
        return m[1] + sizes + m[3] + turn + centre + m[6]

    new = alone.sub(other, volume.sub(other, line + " ")).rstrip()
    return new if new != line else None


def other_lines(what: str, module: str, seed: int, loop, groups: list[str]):
    rng = random.Random(1000 + seed)
    if what == "scaled":
        makers = (scaled_matrices,)
    elif what == "nan":
        makers = (nan_matrices, nan_numbers) if module == "maths" else (nan_volumes,)
    else:
        makers = (special_arguments,) if what == "args" else (hard_geometries,)
    for b in loop.all_batches(loop.Gen(seed), groups):
        lines = [n for ln in b.lines for make in makers if (n := make(rng, ln)) and n != ln]
        if what == "args" and len(lines) > 60:
            lines = rng.sample(lines, 60)
        if lines:
            new = loop.Batch(f"{what}-{b.group}", f"{what}-{seed}-{b.name}", lines, dict(b.env))
            for field in ("both", "both_lines"):
                if hasattr(b, field):
                    setattr(new, field, getattr(b, field))
            yield new


# ---- comparing -----------------------------------------------------------------------------------------------------


def differences(loop, runner, candidate: Path, scratch: Path, batches, mode: str):
    """The lines the loop would call unexplained: (batch, line, FreeSurfer's answer, the candidate's)."""
    for b in batches:
        path = loop.write_batch(scratch, b)
        plain, memory = runner.probe_runs(b, path)
        answers = runner.candidate_run(candidate, b, path, mode)
        for line, p, q, mem in zip(b.lines, plain, answers, memory, strict=True):
            x, y = loop.decode(p), loop.decode(q)
            ids = {i.decode() for i in re.findall(rb"^upstream defect (\S+) ", y[2], re.M)}
            y = (y[0], y[1], loop.NOTICE.sub(b"", y[2]))
            both = f"{getattr(b, 'both', '')},{getattr(b, 'both_lines', {}).get(line, '')}"
            unfinished = x[0].startswith((b"CRASH", b"TIMEOUT"))
            if x == y or mem or unfinished or (mode == "fix" and ids) or ids & set(both.split(",")):
                continue
            yield b, line, x, y
        print(f"{b.name}: {len(b.lines)} lines", file=sys.stderr, flush=True)


def report(found) -> int:
    kinds = defaultdict(list)
    for b, line, x, y in found:
        a, d = x[0].split(), y[0].split()
        at = tuple(i for i, (u, v) in enumerate(zip(a, d, strict=False)) if u != v)[:6]
        command = next(t for t in line.split() if t[0] not in "@+")
        kinds[b.group, command, at, x[1] != y[1], x[2] != y[2]].append((line, a, d, x, y))
    total = Counter()
    for (group, command, at, *_), lines in sorted(kinds.items(), key=lambda k: -len(k[1])):
        line, a, d, x, y = lines[0]
        total[group] += len(lines)
        print(f"--- {len(lines)} x {group} {command}: {line[:160]}")
        print("   ", [(i, a[i][:40], d[i][:40]) for i in at], (len(a), len(d)))
        for k, name in ((1, "output"), (2, "error")):
            if x[k] != y[k]:
                print(f"    {name}: {x[k][:160]!r} against {y[k][:160]!r}")
    print(f"{sum(total.values())} lines differ")
    return int(bool(total))


def main() -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("what", choices=["run", "diff", "nan", "scaled", "args", "geometry"])
    ap.add_argument("module", choices=["core", "maths", "mri", "volume"])
    ap.add_argument("seed", type=int)
    ap.add_argument("groups")
    ap.add_argument("mode", nargs="?", default="reproduce", choices=["reproduce", "fix"])
    ap.add_argument("--workspace", type=Path, required=True)
    ap.add_argument("--candidates", type=Path, required=True)
    ap.add_argument("--scratch", type=Path, required=True)
    a = ap.parse_args()
    probe = a.workspace.resolve() / f"oracles/freesurfer-8.2.0-unit/probes/fs_{a.module}_probe"
    candidate = a.candidates.resolve() / f"fs-{a.module}-candidate"
    scratch = a.scratch.resolve()
    scratch.mkdir(parents=True, exist_ok=True)
    if a.what == "run":
        loop = INVESTIGATIONS / f"freesurfer-{a.module}-probe" / "compare.py"
        argv = [sys.executable, "-P", str(loop), "compare", "--probe", str(probe)]
        argv += ["--candidate", str(candidate), "--scratch", str(scratch), "--seed", str(a.seed)]
        argv += [] if a.groups == "all" else ["--groups", a.groups]
        argv += ["--workspace", str(a.workspace.resolve())] if a.module == "core" else []
        return max(
            subprocess.run([*argv, "--mode", m], check=False).returncode
            for m in ("reproduce", "fix")
        )
    if a.module == "core":
        ap.error("fs.core's loop has runs, not lines: only `run`")
    loop = load(a.module)
    groups = list(loop.GROUPS) if a.groups == "all" else a.groups.split(",")
    if a.what == "diff":
        batches = loop.all_batches(loop.Gen(a.seed), groups)
    else:
        batches = other_lines(a.what, a.module, a.seed, loop, groups)
    runner = loop.Runner(probe, scratch, True)
    return report(differences(loop, runner, candidate, scratch, batches, a.mode))


if __name__ == "__main__":
    sys.exit(main())
