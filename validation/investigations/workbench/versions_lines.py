# SPDX-License-Identifier: Apache-2.0
"""The suites' chosen lines by Workbench 2.0.1 and 2.2.1 (README.md): where the two versions' answers differ. The older
program is fMRIPrep's own, copied out of its image: ``LARMORX_WORKBENCH_OLD`` names it."""

import argparse
import os
import re
import shlex
import shutil
import subprocess
from collections import Counter
from pathlib import Path

import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import workbench
from larmorx_validation.parity.workbench_content import (  # fmt: skip
    Gifti,
    Volume,
    messages,
    unlike,
    unlike_volumes,
)


def answer(program: str, at: workbench.Folder, words: list[str]) -> workbench.Answer:
    """The older program's answer to a line."""
    run = at.root / "run"
    shutil.copytree(at.given, run, symlinks=True)
    for p in run.rglob("*"):
        if p.is_file() and not p.is_symlink():
            os.utime(p, ns=(10**18, 10**18))
            if p.name.startswith(("readonly", "closed")):
                p.chmod(0o444 if p.name.startswith("readonly") else 0)
    env = {"PATH": "/usr/bin:/bin", "HOME": "/nonexistent", "LC_ALL": "C.UTF-8", "OMP_NUM_THREADS": "1"}  # fmt: skip
    words = [w.replace("<DIR>", str(run)) for w in words]
    try:
        p = subprocess.run([program, *words], env=env, cwd=run, capture_output=True, text=True, errors="replace", timeout=300, check=False)  # fmt: skip
        files = {str(q.relative_to(run)): workbench.Content.of(q.read_bytes(), program) for q in sorted(run.rglob("*"))
                 if q.is_file() and q.stat().st_mtime_ns != 10**18 and os.access(q, os.R_OK)}  # fmt: skip
    finally:
        shutil.rmtree(run)
    out, err = (t.replace(program, "wb_command").replace(str(run), "<DIR>") for t in (p.stdout, p.stderr))  # fmt: skip
    return p.returncode, out, err, files


def plain(g: Gifti) -> Gifti:
    """A file without what files of the older version have otherwise wherever nothing else is said: the colours of the
    label ``???`` and an empty ``MetaData``."""
    for table in g.root.iter("LabelTable"):
        for label in [x for x in table if x.get("Key") == "0" and x.text == "???"]:
            table.remove(label)
    for node in list(g.root.iter()):
        for m in [x for x in node if x.tag == "MetaData" and not len(x)]:
            node.remove(m)
    return g


def differs(old: workbench.Answer, new: workbench.Answer, program: str, official: str) -> str:
    """What differs between two answers, in a few words."""
    if old[0] != new[0]:
        return f"status {old[0]} / {new[0]}: {messages(old[2])[-1:]} / {messages(new[2])[-1:]}"
    if old[1] != new[1]:
        return "standard output"
    if messages(old[2]) != messages(new[2]):
        return f"messages {messages(old[2])} / {messages(new[2])}"
    if sorted(old[3]) != sorted(new[3]):
        return f"files {sorted(old[3])} / {sorted(new[3])}"
    for name, b in new[3].items():
        a = old[3][name]
        if a == b:
            continue
        # (and a palette's own thresholds where a file has none)
        p, q = (Gifti.of(re.sub(rb"<Threshold(Test|NormalValues|RangeMode)>[^<]*</Threshold(Test|NormalValues|RangeMode)>", b"", x.raw)) for x in (a, b))  # fmt: skip
        if p is not None and q is not None:
            why = unlike(plain(p).root, plain(q).root, (program, official))
            x, y = p.arrays, q.arrays
        elif (u := Volume.of(a.raw)) is not None and (v := Volume.of(b.raw)) is not None:
            for w in (u, v):
                w.header.pop("descrip")
                for node in list(w.extension.iter()) if w.extension is not None else []:
                    for x in [x for x in node if x.tag.startswith("Threshold")]:
                        node.remove(x)
            why = unlike_volumes(u, v, (program, official))
            x, y = [u.raw], [v.raw]
        else:
            return f"text {name}: {bytes(a)[:80]!r} / {bytes(b)[:80]!r}"
        if why:
            return f"content: {why}"
        for u, v in zip(x, y, strict=True):
            other = ~((u == v) | ((u != u) & (v != v)))
            if other.any():
                with np.errstate(all="ignore"):
                    far = np.nanmax(np.abs(u.astype(float) - v)[other])
                return f"numbers: {int(other.sum())} of {u.size}, by {far:.3g}"
    return ""


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("suites", nargs="*", help="(default: every command)")
    args = parser.parse_args()
    program = os.environ.get("LARMORX_WORKBENCH_OLD", "")
    found = workbench.official()
    if not Path(program).is_file() or found is None:
        raise SystemExit("LARMORX_WORKBENCH_OLD names no program")
    oracle_cache.begin_case("versions")
    for name, command in workbench.commands().items():
        if args.suites and name not in args.suites:
            continue
        at, how = workbench.Folder(command.fill), Counter()
        for group, (_, lines) in command.groups.items():
            for line in lines:
                words = [f"-{command.name}", *shlex.split(line)] if not line.startswith("!") else shlex.split(line[1:])  # fmt: skip
                new = at.run(words, "official")[0]
                said = differs(answer(program, at, words), new, program, str(found[0]))
                how[said.split(":")[0].split(" ")[0] or "the same"] += 1
                if said:
                    print(f"{name} {group}: {line}: {said}"[:420], flush=True)
        at.close()
        print(f"== {name}: {dict(how)}", flush=True)


if __name__ == "__main__":
    main()
