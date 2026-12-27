# SPDX-License-Identifier: Apache-2.0
"""A drawn line of a suite looked at closely: its folder made again from the seed, FreeSurfer's program and a candidate run on it (or on other lines
in the same folder), what each said and which files differ, both programs' files kept side by side.

python -P drawn.py <suite's module, freesurfer_surface_convert, or <module>:<program>> <seed> --candidate '<program>' [--text <words of the line>] [--mode reproduce|fix]
                   [--out <folder>] [--limit <seconds>] [<line> ...]

A difference of random testing names its seed (`recipe.extra.seed`): the line is that seed's first. With --text the draws go on until a line holds the
words. Without a candidate only FreeSurfer's answers are shown.
"""

from __future__ import annotations

import argparse
import importlib
import subprocess
import sys
from pathlib import Path

import numpy as np
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_lines as fl
from larmorx_validation.parity.freesurfer_file_names import official

sys.path.insert(0, str(Path(__file__).resolve().parent))
import fs


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("suite")
    ap.add_argument("seed", type=int)
    ap.add_argument("lines", nargs="*")
    ap.add_argument("--candidate", default="")
    ap.add_argument("--text", default="")
    ap.add_argument("--mode", default="reproduce")
    ap.add_argument("--out", type=Path)
    ap.add_argument("--limit", type=float, default=60)
    args = ap.parse_args()
    module, _, one = args.suite.partition(":")
    suite = importlib.import_module(f"larmorx_validation.parity.{module}")
    of = suite.PROGRAMS[one] if one else suite.LINES_OF
    here = getattr(suite, "_here", str)
    mask = of.more.get("mask", str)
    rng = np.random.default_rng(args.seed)
    with fl.folder(of.fill) as at:
        line = of.draw(rng, at.where)
        while args.text not in line:
            line = of.draw(rng, at.where)
        at.freeze()
        for given in args.lines or [line]:
            words, env = fl.words_of(here(given) if args.lines else given)
            fs.refuse(["", *words], env)
            code, out, err = official(of.program, words, at.where, env, args.limit)
            files = at.written()
            print(f"== {' '.join(words)}\nFreeSurfer: status {code}\n{out}--\n{err}")
            mine = {}
            if args.candidate:
                given = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", **freesurfer_env(), **env, "LARMORX_UPSTREAM_DEFECTS": args.mode}  # fmt: skip
                d = subprocess.run([args.candidate, of.program, *words], cwd=at.where, env=given, capture_output=True, text=True, errors="replace")  # fmt: skip
                mine = at.written()
                same = "the same" if mask(d.stdout) == mask(out) else d.stdout
                print(f"the candidate: status {d.returncode}\n{same}\n--\n{d.stderr}")
            for name in sorted({*files, *mine}):
                if args.candidate:
                    print(f"   {name}: {'equal' if files.get(name) == mine.get(name) else 'DIFFERS'}")  # fmt: skip
                for who, kept in (("freesurfer", files), ("candidate", mine)):
                    if args.out and name in kept and not name.endswith("/"):
                        to = args.out / who / name
                        to.parent.mkdir(parents=True, exist_ok=True)
                        to.write_bytes(kept[name])


if __name__ == "__main__":
    main()
