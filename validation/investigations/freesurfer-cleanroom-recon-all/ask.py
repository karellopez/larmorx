# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's answers to many command lines of ``recon-all``, with stand-ins (``recon.py``), kept in a JSON file:

    python -P ask.py <stand-in> <lines> <answers.json> [--jobs 4] [--mode freesurfer|reproduce|fix --ours <command>]

A line of the file: the scene's name, then recon-all's words, parted by ``--`` where a second call follows; ``@fail=...`` and ``@say=...`` among
them set the stand-ins. A line that has its answer already is not asked again."""

import argparse
import json
import shlex
import sys
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import recon
import scenes


def ask(r: recon.Recon, who: str, mode: str, line: str) -> list[dict]:
    scene, *words = shlex.split(line)
    calls, fail, say, env = [[]], "", "", {}
    for w in words:
        if w == "--":
            calls.append([])
        elif w.startswith("@fail="):
            fail = w[6:]
        elif w.startswith("@say="):
            say = w[5:]
        elif w.startswith("@env="):
            name, value = w[5:].split("=", 1)
            env[name] = value
        else:
            calls[-1].append(w)
    # (`done+<file>`: the scene with a file that is younger than the others)
    scene, *younger = scene.split("+/")
    s = scenes.SCENES[scene]
    s = recon.Scene(s.files, s.env, s.ages | dict.fromkeys(younger, 100.0))
    return [
        asdict(x)
        for x in r.run(who, recon.Scene(s.files, s.env | env, s.ages), calls, fail, say, mode)
    ]


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("stand", type=Path)
    p.add_argument("lines", type=Path)
    p.add_argument("answers", type=Path)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--mode", default="freesurfer")
    p.add_argument("--ours")
    a = p.parse_args()
    known = json.loads(a.answers.read_text()) if a.answers.exists() else {}
    lines = [
        x
        for x in a.lines.read_text().splitlines()
        if x.strip() and not x.startswith("#") and x not in known
    ]
    lines = list(dict.fromkeys(lines))
    r = recon.Recon(a.stand, shlex.split(a.ours) if a.ours else None)
    who = "freesurfer" if a.mode == "freesurfer" else "larmorx"

    def one(line: str) -> tuple[str, list[dict] | str]:
        try:
            return line, ask(r, who, a.mode, line)
        except Exception as e:
            return line, f"{type(e).__name__}: {e}"

    with ThreadPoolExecutor(a.jobs) as pool:
        for line, answer in pool.map(one, lines):
            if isinstance(answer, str):
                print(line, "->", answer[:300])
                continue
            known[line] = answer
            a.answers.write_text(json.dumps(known))
    print(f"{len(lines)} asked, {len(known)} known")


if __name__ == "__main__":
    main()
