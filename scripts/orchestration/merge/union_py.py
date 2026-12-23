# SPDX-License-Identifier: Apache-2.0
# ruff: noqa: E741 (the small functions are used only inside the turn of the loop that makes them)
"""union_py.py <file>: resolve a conflicted Python file statement by statement (git interleaves neighbouring tests when two
branches add tests at one place). From the index: base (:1:), ours (:2:), theirs (:3:). The result is OURS, with each top-level
statement that THEIRS adds (with the comments above it) placed after the statement it follows there, and each one that only
THEIRS changed replaced. A statement both changed differently is an error, named. UNION_BASES="<sha> <sha>": the real
merge bases when git's own (:1:) is itself a conflicted merge of several. Nothing else is printed."""

import ast
import os
import subprocess
import sys
import tempfile
from pathlib import Path


def by_lines(ours, olds, theirs):
    """One statement changed on both sides, joined line by line as git does (against each old version in turn); None when they overlap."""
    with tempfile.TemporaryDirectory() as d:
        for old in olds:
            n = [os.path.join(d, x) for x in "obt"]
            for name, s in zip(n, (ours, old, theirs), strict=True):
                Path(name).write_text(encoding="utf-8", data=s.strip("\n") + "\n")
            r = subprocess.run(["git", "merge-file", "-p", *n], capture_output=True, text=True)
            if r.returncode == 0:
                return (
                    ours[: len(ours) - len(ours.lstrip("\n"))]
                    + r.stdout.rstrip("\n")
                    + ours[len(ours.rstrip("\n")) :]
                )


def blocks(text):
    """[(key, source with the comments and blank lines above it)] of the top-level statements"""
    lines, out, at = text.splitlines(keepends=True), [], 0
    for s in ast.parse(text).body:
        if isinstance(s, (ast.FunctionDef, ast.ClassDef, ast.AsyncFunctionDef)):
            k = s.name
        elif isinstance(s, (ast.Assign, ast.AnnAssign)):
            k = ast.unparse(s.targets[0] if isinstance(s, ast.Assign) else s.target)
        elif isinstance(s, (ast.Import, ast.ImportFrom)):
            k = ast.unparse(s)
        else:
            k = f"{type(s).__name__}:{ast.unparse(s)[:60]}"
        out.append((k, "".join(lines[at : s.end_lineno])))
        at = s.end_lineno
    return out, "".join(lines[at:])


for f in sys.argv[1:]:
    v = [
        subprocess.run(
            ["git", "show", f":{i}:{f}"], capture_output=True, text=True, check=True
        ).stdout
        for i in (1, 2, 3)
    ]
    bases = [
        subprocess.run(
            ["git", "show", f"{c}:{f}"], capture_output=True, text=True, check=True
        ).stdout
        for c in os.environ.get("UNION_BASES", "").split()
    ] or v[:1]
    b, (o, tail), (t, _) = [x for s in bases for x in blocks(s)[0]], *map(blocks, v[1:])
    O, T = dict(o), dict(t)
    B = {}
    for k, s in b:
        B.setdefault(k, set()).add(s.strip())
    for name, d in (("ours", o), ("theirs", t)):
        if len(dict(d)) != len(d):
            sys.exit(
                f"{f}: {name}: a name defined twice: {sorted({k for k, _ in d if [x for x, _ in d].count(k) > 1})}"
            )
    res, clash, added, changed, joined = list(o), [], [], [], []
    for i, (k, src) in enumerate(t):
        if src.strip() in B.get(k, ()):
            continue
        if k in O:
            if O[k].strip() == src.strip():
                continue
            if O[k].strip() in B.get(k, ()):
                res[[x for x, _ in res].index(k)] = (k, src)
                changed.append(k)
            elif j := by_lines(O[k], B.get(k, ()), src):
                res[[x for x, _ in res].index(k)] = (k, j)
                joined.append(k)
            else:
                clash.append(k)
            continue
        if k in B:
            clash.append(k + " (deleted in ours)")
            continue
        names = [x for x, _ in res]
        at = len(res)
        for prev in reversed([x for x, _ in t[:i]]):
            if prev in names:
                at = names.index(prev) + 1
                while at < len(res) and res[at][0] not in T:
                    at += 1  # after what ours added at the same place
                break
        res.insert(at, (k, src if src.startswith("\n") else "\n\n" + src))
        added.append(k)
    if clash:
        sys.exit(f"{f}: changed on both sides: {clash}")
    text = "".join(s for _, s in res) + tail
    ast.parse(text)
    Path(f).write_text(encoding="utf-8", data=text)
    print(
        f"{f}: {len(added)} statements added, {len(changed)} replaced, {len(joined)} joined by lines, {len(res)} in all"
    )
