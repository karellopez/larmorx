# SPDX-License-Identifier: Apache-2.0
"""What one program reaches, against the port's sources and a branch's: every function the call graph
reaches from the program's ``main``, by file, with its lines and ``ported.py``'s status in this
checkout (``ported``, ``module``, ``neg``, ``miss``) and, with ``--other <checkout>``, in another
one (another track's worktree: its ``crates-freesurfer``), so a relay sees what is left and who has
it. A reading aid as ``ported.py`` (names matched as words; every line checked by hand before it
goes into a plan). Track A's relay 63 (``mri_ca_register``'s inventory).

    python -P validation/investigations/freesurfer-inventory/program_reach.py <scratch>/core.json \\
        <scratch>/edges.json . mri_ca_register [--other <worktree>] [--files gcamorph.cpp gca.cpp]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

TOK = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
ITEM_LINE = re.compile(
    r"^\s*(pub(\([a-z]+\))? )?(const )?(fn|struct|enum|impl|const|static|type|trait|mod)\b"
)
NEG = re.compile(r"Not here|not ported|\bwaits?\b|Left out|not yet", re.I)


class Port:
    """``ported.py``'s status of a name in one checkout's ``crates-freesurfer/*/src``."""

    def __init__(self, repo: Path) -> None:
        self.src: dict[Path, list[str]] = {}
        self.idx: dict[str, list[tuple[Path, int, str]]] = defaultdict(list)
        for p in sorted((repo / "crates-freesurfer").glob("*/src/**/*.rs")):
            self.src[p] = p.read_text(encoding="utf-8", errors="replace").splitlines()
            for i, line in enumerate(self.src[p]):
                for t in set(TOK.findall(line)):
                    self.idx[t].append((p, i + 1, line.strip()))

    def status(self, name: str) -> str:
        base = name.split("::")[-1]
        hits = self.idx.get(base, [])
        if len(base) < 4:
            hits = [h for h in hits if f"`{base}`" in h[2]]
        if not hits:
            return "miss"
        for p, ln, line in hits:
            if re.search(r"\bfn\s+" + re.escape(base) + r"\b", line):
                return "ported"
            if line.startswith("///"):
                j = ln
                body = self.src[p]
                while j < len(body) and body[j].strip().startswith(("///", "#[")):
                    j += 1
                if j < len(body) and ITEM_LINE.match(body[j]):
                    return "ported"
        for p, ln, _ in hits:
            if NEG.search(" ".join(x.strip() for x in self.src[p][max(0, ln - 3) : ln])):
                return "neg"
        return "module"


def main(argv: list[str]) -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("core", type=Path)
    ap.add_argument("edges", type=Path)
    ap.add_argument("repo", type=Path)
    ap.add_argument("program")
    ap.add_argument("--other", type=Path, help="another checkout (a track's worktree)")
    ap.add_argument("--files", nargs="*", default=[], help="only these files (base names)")
    a = ap.parse_args(argv)
    core = json.loads(a.core.read_text(encoding="utf-8"))
    edges = json.loads(a.edges.read_text(encoding="utf-8"))
    lines_of = {k: v.get("lines", 0) for k, v in core["functions"].items()}
    mains = [k for k in edges if k.endswith(":main") and Path(k.split(":")[0]).stem == a.program]
    if not mains:
        print(f"no main of {a.program} in the call graph", file=sys.stderr)
        return 2
    seen, st = set(mains), list(mains)
    while st:
        for c in edges.get(st.pop(), ()):
            if c not in seen:
                seen.add(c)
                st.append(c)
    here = Port(a.repo)
    other = Port(a.other) if a.other else None
    by_file: dict[str, list[str]] = defaultdict(list)
    for k in seen:
        f, _, name = k.split(":", 2)
        if name.startswith("#"):
            continue
        if a.files and f.split("/")[-1] not in a.files:
            continue
        by_file[f].append(k)
    total: Counter = Counter()
    for f in sorted(by_file):
        keys = sorted(by_file[f], key=lambda k: int(k.split(":")[1]))
        rows = []
        cnt: Counter = Counter()
        for k in keys:
            name = k.split(":", 2)[2]
            s = here.status(name)
            o = other.status(name) if other else ""
            if s in ("ported", "module"):
                key = "here"
            elif o in ("ported", "module"):
                key = "other"
            else:
                key = "left"
            cnt[key] += lines_of.get(k, 0)
            rows.append((k, s, o))
        total.update(cnt)
        print(
            f"== {f}: {len(keys)} functions; lines here {cnt['here']}, other {cnt['other']}, "
            f"left {cnt['left']}"
        )
        for k, s, o in rows:
            if s in ("ported", "module"):
                continue
            _, ln, name = k.split(":", 2)
            mark = f" (other: {o})" if other else ""
            print(f"  {s:4} {name} :{ln} {lines_of.get(k, 0)} lines{mark}")
    print(f"TOTAL lines here {total['here']}, other {total['other']}, left {total['left']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
