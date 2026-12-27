# SPDX-License-Identifier: Apache-2.0
"""Whose is a difference that random testing found? Each finding's own call again: ANTs three times, twice with its memory filled
beforehand, and larmorx in both modes. Where ANTs answers alike three times the answer is defined, and `reproduce` owes it.

    python again.py --larmorx <program> <findings folder> [--operations <regex>]
"""

from __future__ import annotations

import argparse
import collections
import gzip
import json
import os
import re
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from larmorx_validation.difftest import inputs
from larmorx_validation.parity.ants_programs import ants_bin

#: glibc fills what it gives out with these bytes, and lays its heap out otherwise.
MEMORY = ({}, {"MALLOC_PERTURB_": "85"}, {"MALLOC_PERTURB_": "191", "MALLOC_TOP_PAD_": "4000000"})


def body(path: Path) -> bytes:
    data = path.read_bytes()
    return gzip.decompress(data) if data[:2] == b"\x1f\x8b" else data


def run(words: list[str], folder: Path, env: dict[str, str]) -> tuple:
    folder.mkdir()
    try:
        p = subprocess.run(
            words, cwd=folder, env=env, capture_output=True, check=False, timeout=170
        )
    except subprocess.TimeoutExpired:
        return "never ends", {}, "", ""
    said = re.sub(rb"0x[0-9a-f]+", b"0x", p.stdout)
    files = {f.name: body(f) for f in sorted(folder.iterdir())}
    return p.returncode, files, said, p.stderr.decode("utf-8", "replace")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--larmorx", required=True, help="the standalone program")
    parser.add_argument("findings", type=Path, help="<night>/findings/ants-image-math")
    parser.add_argument("--operations", default=".*", help="those whose name matches")
    parser.add_argument("--jobs", type=int, default=3)
    a = parser.parse_args()
    ours = [str(Path(a.larmorx).resolve()), "--n-threads", "1", "ants", "ImageMath"]
    base = os.environ | {"ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS": "1"}

    def one(path: Path) -> tuple | None:
        recipe = json.loads(path.read_text(encoding="utf-8"))["recipe"]
        words = [w for g in recipe["groups"] for w in g["args"]]
        if not re.fullmatch(a.operations, words[2]):
            return None
        with tempfile.TemporaryDirectory(prefix="lx-again-") as tmp:
            top = Path(tmp)
            made = {
                k: str(inputs.materialize(v, top / "in" / (k + v.get("suffix", ".nii.gz"))))
                for k, v in recipe["inputs"].items()
            }
            words = [re.sub(r"\{in:([^}]+)\}", lambda m: made[m[1]], w) for w in words]
            words = [re.sub(r"\{out(:([^}]+))?\}", lambda m: m[2] or "o.nii.gz", w) for w in words]
            theirs = [
                run([str(ants_bin() / "ImageMath"), *words], top / f"ants{k}", base | more)
                for k, more in enumerate(MEMORY)
            ]
            mine = [
                run([*ours, *words], top / mode, base | {"LARMORX_UPSTREAM_DEFECTS": mode})
                for mode in ("reproduce", "fix")
            ]
        defined = all(t[:2] == theirs[0][:2] for t in theirs)

        def agrees(x: tuple) -> bool:
            return any(x[:2] == t[:2] and (bool(x[1]) or x[2] == t[2]) for t in theirs)

        shapes = ["x".join(map(str, v["shape"])) for v in recipe["inputs"].values()]
        named = sorted(set(re.findall(r"[A-Z]+-\d+", mine[0][3])))
        return (
            "defined" if defined else "varies",
            "agrees" if agrees(mine[0]) else "DIFFERS",
            words[2],
            path.name,
            shapes,
            f"ANTs {theirs[0][0]}, reproduce {mine[0][0]}, fix {mine[1][0]}",
            named,
        )

    with ThreadPoolExecutor(a.jobs) as ex:
        rows = [r for r in ex.map(one, sorted(a.findings.glob("*.json"))) if r]
    for r in sorted(rows, key=str):
        print(*r)
    print(collections.Counter(r[:2] for r in rows))


if __name__ == "__main__":
    main()
