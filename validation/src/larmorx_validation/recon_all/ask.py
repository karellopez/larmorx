# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's answers to many command lines of ``recon-all``, with stand-ins (``recon.py``), kept in a JSON file:

    python -m larmorx_validation.recon_all.ask <stand-in> <lines> <answers.json> [--jobs 4] [--mode freesurfer|reproduce|fix --ours <command>]

A line of the file: the scene's name, then recon-all's words, parted by ``--`` where a second call follows; ``@fail=...`` and ``@say=...`` among
them set the stand-ins, ``@sbatch`` puts one of ``sbatch`` on the search path (and none of the other programs: a call given to it starts none). A line
that has its answer already is not asked again."""

import argparse
import json
import re
import shlex
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import asdict
from pathlib import Path

from larmorx_validation.recon_all import recon, scenes, stand_in

#: What a file holds that a person has put into a subject (`numpoints`: the control points' last lines).
NEW = "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 0\n"
#: SLURM's program: it writes its call into the list of calls, says a line on either stream and ends with the status that ``@fail=sbatch=<n>`` names.
SBATCH = """#!/bin/sh
{ printf '%s\\t%s\\tsbatch' "$PWD" "${OMP_NUM_THREADS:--}"; for a; do printf '\\t%s' "$a"; done; echo; } >> "$STAND_LIST"
echo 'Submitted batch job 4711'
echo 'sbatch: said on standard error' >&2
case "$STAND_FAIL" in sbatch=*) exit "${STAND_FAIL#sbatch=}";; esac
"""


def ask(r: recon.Recon, who: str, mode: str, line: str) -> list[dict]:
    """The answers of one of the two scripts to a line's calls."""
    if " @sbatch" not in line:
        return asked(r, who, mode, line, {})
    with tempfile.TemporaryDirectory(prefix="lx-sbatch-", dir=stand_in().parent) as d:
        program = Path(d) / "sbatch"
        program.write_text(SBATCH)
        program.chmod(0o755)
        usual = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
        line = line.replace(" @sbatch", "")
        return asked(r, who, mode, line, {"PATH": f"{d}:{recon.HOME}/bin:{usual}"})


def asked(r: recon.Recon, who: str, mode: str, line: str, env: dict[str, str]) -> list[dict]:
    scene, *words = shlex.split(line)
    if printing := {"-verbose", "-echo", "-debug"} & set(words):
        # (FreeSurfer's shell prints its script with them, which no clean room reads)
        raise ValueError(f"never asked of FreeSurfer's script: {printing}")
    calls, fail, say, env = [[]], "", "", dict(env)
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
    # (`done+/<file>`: the scene with a file that is younger than the others; `done+new/<file>`: with one more file, younger too)
    scene, *younger = re.split(r"\+(?=new/|/)", scene)
    s = scenes.SCENES[scene]
    more = {n[4:]: NEW for n in younger if n.startswith("new/")}
    younger = [n.removeprefix("new").removeprefix("/") for n in younger]
    s = recon.Scene(s.files | more, s.env, s.ages | dict.fromkeys(younger, 100.0))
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
