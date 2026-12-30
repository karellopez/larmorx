# SPDX-License-Identifier: Apache-2.0
"""``mris_topo_fixer`` on whole recorded heads: FreeSurfer's official program beside the clean room, every loop and every byte.

    P="--program '<command of larmorx, the program's name follows>'"
    fixer_heads.py loops --run ds005003-sub-RS001-classic --hemi lh --seeds 1-12 [--keep loops.pkl] $P     # one loop at every hole of every defect
    fixer_heads.py defects --cases 100 --seed 1 [--largest 500] $P                                          # whole corrections of single defects, drawn
    fixer_heads.py caps --cases 200 --seed 1 $P                                                             # made balls whose sphere is folded back

`loops`: with `-write` the program writes each patch it keeps, and with one try a hole each patch is the one before cut along one loop, whose faces are read back
from the two (:func:`cut`). One run of a minute shows a hundred loops, where a run a loop took ten seconds each; only the first loop that differs in a
defect says something, the later ones are looked for in another patch. No option of debugging is used. Run it in a memory box.
"""

from __future__ import annotations

import argparse
import os
import pickle
import re
import shlex
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from larmorx_validation.parity.freesurfer_file_names import official
from larmorx_validation.parity.freesurfer_lines import undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_topo_fixer import (  # fmt: skip
    ONE_LOOP,
    PROGRAM,
    copy_head,
    made,
    read_surface,
)

NAMES = ["-orig_name", "orig.nofix", "-out_name", "new"]
HOW = ("-minimal", "-pct .02 -nmin 3 -loop_pct .05", "-pct .05 -nmin 2 -loop_pct 0", "-minimal -match 0", "-minimal -int", "-minimal -curv 0",
       "-minimal -unmri 0", "-pct .02 -loop_pct .01 -smooth 1", "-minimal -usual_contrast -nmin 4", "-minimal -inverted_contrast", "-minimal -curv 1.5 -unmri 2.5")  # fmt: skip


def ours(program: str, words: list[str], where: Path) -> tuple[int, str]:
    # (no name of who runs it: a surface's first line would hold it)
    env = {"PATH": os.environ["PATH"], "PYTHONPATH": os.environ.get("PYTHONPATH", ""), "SUBJECTS_DIR": ".", "LARMORX_UPSTREAM_DEFECTS": "reproduce"}  # fmt: skip
    r = subprocess.run([*shlex.split(program), PROGRAM, *words], cwd=where, env=env, capture_output=True, timeout=900, check=False)  # fmt: skip
    return r.returncode, r.stderr.decode("utf-8", "replace")


def patch(p: Path) -> tuple[int, np.ndarray]:
    """A patch written as text: how many vertices it has, and its faces."""
    lines = p.read_text().split("\n")
    n, f = map(int, lines[1].split())
    return n, np.array([s.split()[:3] for s in lines[2 + n : 2 + n + f]], int)


def cut(before: tuple[int, np.ndarray], after: tuple[int, np.ndarray]) -> list[int | None]:
    """The faces a cut went through, one after the other: each became three, of which two were added in the loop's order."""
    (n, old), (_, new) = before, after
    own = {}
    for f in np.flatnonzero((old != new[: len(old)]).any(1)):
        own.update({(int(old[f][k]), int(old[f][(k + 1) % 3])): int(f) for k in range(3)})
    out, i, more = [], 0, new[len(old) :]
    while i + 1 < len(more) and max(more[i][:2]) < n <= more[i][2] and more[i + 1][0] == more[i][1] and more[i + 1][1] >= n:  # fmt: skip
        out.append(own.get((int(more[i][0]), int(more[i][1]))))
        i += 2
    return out


def every_cut(where: Path, hemi: str, faces: np.ndarray) -> dict[int, list]:
    """Each defect's loops, from the patches written into a folder (which are taken away)."""
    surf = where / f"s/surf/{hemi}.defects"
    defect = np.frombuffer(surf.read_bytes(), ">f4", -1, 15).astype(int)
    found = {}
    for d in sorted({int(p.name.split("_")[1]) for p in where.glob("defect_*_0.asc")}):
        inside = defect == d
        number = np.cumsum(inside) - 1
        last, loops = (int(inside.sum()), number[faces[inside[faces].all(1)]]), []
        while (p := where / f"defect_{d}_{len(loops)}.asc").is_file():
            now = patch(p)
            loops.append(cut(last, now))
            last = now
        found[d] = loops
    for p in where.glob("defect_*.asc"):
        p.unlink()
    return found


def loops(o: argparse.Namespace) -> None:
    head = next(h for h in recorded() if h.parent.parent.name == o.run)
    known = pickle.loads(o.keep.read_bytes()) if o.keep and o.keep.is_file() else {}
    first, last = (int(s) for s in (o.seeds + "-" + o.seeds).split("-")[:2])
    faces = np.array(read_surface(head / f"surf/{o.hemi}.orig.nofix")[1])

    def one(seed: int) -> tuple[int, dict, dict]:
        with tempfile.TemporaryDirectory() as folder:
            where = Path(folder)
            copy_head(head, o.hemi, where / "s")
            words = [*ONE_LOOP.format(seed).split(), "s", o.hemi]
            if seed not in known:
                official(PROGRAM, words, where, {"SUBJECTS_DIR": "."}, 1800)
                known[seed] = every_cut(where, o.hemi, faces)
            ours(o.program, words, where)
            return seed, known[seed], every_cut(where, o.hemi, faces)

    cuts = wrong = 0
    with ThreadPoolExecutor(3) as pool:
        for seed, theirs, mine in pool.map(one, range(first, last + 1)):
            for d, want in theirs.items():
                got = mine.get(d, [])
                same = next((k for k, (a, b) in enumerate(zip(want, got, strict=False)) if a != b), min(len(want), len(got)))  # fmt: skip
                cuts += min(same + 1, len(want))
                if want != got:
                    wrong += 1
                    print(
                        f"seed {seed}, defect {d}, cut {same + 1}: {len(want)} and {len(got)} cuts"
                    )
    print(f"{o.run} {o.hemi}: {cuts} loops compared, {wrong} defects with another one")
    if o.keep:
        o.keep.write_bytes(pickle.dumps(known))


def beside(program: str, words: list[str], where: Path) -> list[str]:
    """What differs between the two programs' answers to one call: the exit status, the lines of standard error, the files."""
    have = set(where.rglob("*"))

    def written() -> dict[str, bytes]:
        new = [p for p in where.rglob("*") if p.is_file() and p not in have]
        files = {p.name: undated(p.read_bytes()) for p in new}
        for p in new:
            p.unlink()
        return files

    def lines(text: str) -> list[str]:
        return [s for s in re.sub(r"took \S+", "", text).split("\n") if not s.startswith("larmorx")]

    status, _, err = official(PROGRAM, words, where, {"SUBJECTS_DIR": "."}, 900)
    theirs = written()
    own_status, own_err = ours(program, words, where)
    mine = written()
    out = [] if status == own_status else [f"status {status} {own_status}"]
    a, b = lines(err), lines(own_err)
    if a != b:
        k = next(
            (k for k, (s, t) in enumerate(zip(a, b, strict=False)) if s != t), min(len(a), len(b))
        )
        out.append(f"line {k + 1}: {a[k : k + 1]} / {b[k : k + 1]}")
    return out + [n for n in sorted({*theirs, *mine}) if theirs.get(n) != mine.get(n)]


def defects(o: argparse.Namespace) -> None:
    """A head, a side, a defect of at most `--largest` vertices, options and a seed drawn for each case."""
    rng = np.random.default_rng(o.seed)
    heads = [
        h
        for h in recorded()
        if "-classic" in h.parent.parent.name and "1thread" not in h.parent.parent.name
    ]
    sizes: dict = {}

    def one(case: tuple) -> tuple:
        head, hemi, defect, words = case
        with tempfile.TemporaryDirectory() as folder:
            copy_head(head, hemi, Path(folder) / "s")
            return head.parent.parent.name, hemi, defect, words, beside(o.program, [*words, "s", hemi, str(defect)], Path(folder))  # fmt: skip

    cases = []
    while len(cases) < o.cases:
        head, hemi = heads[rng.integers(len(heads))], str(rng.choice(["lh", "rh"]))
        if (head, hemi) not in sizes:
            with tempfile.TemporaryDirectory() as folder:
                copy_head(head, hemi, Path(folder) / "s")
                ours(o.program, [*NAMES, "-int", "s", hemi, "30000"], Path(folder))
                found = np.frombuffer((Path(folder) / f"s/surf/{hemi}.defects").read_bytes(), ">f4", -1, 15).astype(int)  # fmt: skip
            sizes[head, hemi] = [
                d for d, n in enumerate(np.bincount(found)) if d and n <= o.largest
            ]
        words = [*NAMES, *HOW[rng.integers(len(HOW))].split(), "-errors", "-seed", str(rng.integers(1, 100_000))]  # fmt: skip
        cases.append((head, hemi, int(rng.choice(sizes[head, hemi])), words))
    report(one, cases)


def caps(o: argparse.Namespace) -> None:
    rng = np.random.default_rng(o.seed)

    def one(case: tuple) -> tuple:
        how, words = case
        with tempfile.TemporaryDirectory() as folder:
            try:
                made(Path(folder) / "s", **how)
            except (StopIteration, ValueError):  # (no room for so many handles)
                return how, "not made", []
            return how, " ".join(words), beside(o.program, [*words, "s", "lh"], Path(folder))

    def draw() -> tuple:
        pick = lambda *of: of[int(rng.integers(len(of)))]  # noqa: E731
        how = {"side": int(rng.integers(10, 28)), "tubes": int(rng.integers(3, 16)), "folds": int(rng.integers(0, 30)), "seed": int(rng.integers(1, 10**6)), "wide": pick(20, 30, 40, 60), "deep": pick(-0.3, 0, 0.4), "dent": pick(0, 0.1, 0.3), "cap": pick(20, 40, 60, 75)}  # fmt: skip
        options = pick("-minimal -int -match 0 -pct .0001 -loop_pct 0 -nmin 1 -write", "-minimal -int", "-int -pct .05 -nmin 2", "-minimal -errors", "-pct .03 -nmin 3 -loop_pct .1 -errors")  # fmt: skip
        return how, [*NAMES, *options.split(), "-seed", str(rng.integers(1, 10**6))]

    report(one, [draw() for _ in range(o.cases)])


def report(one, cases: list) -> None:
    wrong = 0
    with ThreadPoolExecutor(3) as pool:
        for *what, differs in pool.map(one, cases):
            if differs:
                wrong += 1
                print(*what, "|", *differs, flush=True)
    print(f"{len(cases)} calls, {wrong} differ")


def main() -> None:
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    a.add_argument("what", choices=["loops", "defects", "caps"])
    a.add_argument("--program", required=True)
    a.add_argument("--run", default="ds005003-sub-RS001-classic")
    a.add_argument("--hemi", default="lh")
    a.add_argument("--seeds", default="1-12")
    a.add_argument("--keep", type=Path)
    a.add_argument("--cases", type=int, default=100)
    a.add_argument("--seed", type=int, default=1)
    a.add_argument("--largest", type=int, default=500)
    o = a.parse_args()
    {"loops": loops, "defects": defects, "caps": caps}[o.what](o)


if __name__ == "__main__":
    main()
