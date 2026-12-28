# SPDX-License-Identifier: Apache-2.0
"""The commits of larmorx that the site and the records name must be ones a reader can look up.

A page says from which commit each program was built and each record was made. A commit that was
only ever on a branch of this machine (one whose work was taken over later as another commit) can never be
found by anybody else. ``python -m larmorx_validation evidence commits --site <site>`` looks at every page's JSON,
text and data and at every record of ``docs/validation/`` and ``docs/benchmarks/``, and names the commits
of this repository that are neither in the published ``main`` (``origin/main``) nor behind ``HEAD``
(a branch that will be merged); status 1 when there are any."""

from __future__ import annotations

import bisect
import re
import subprocess
from pathlib import Path

#: A word that can be a commit's name: 7 to 40 of git's digits, letters and numbers both among them, standing alone.
NAME = re.compile(r"(?<![0-9A-Za-z#/_.-])(?=[0-9]*[a-f])(?=[a-f]*[0-9])[0-9a-f]{7,40}(?![0-9A-Za-z_])")  # fmt: skip
#: The audit of the clean rooms names every commit it has read, private branches' too: that is what it is for.
AUDIT = "clean-room-audit"


def _git(repo: Path, *args: str, given: str | None = None) -> str:
    return subprocess.run(
        ["git", "-C", str(repo), *args], input=given, capture_output=True, text=True, check=False
    ).stdout


def names(files: list[Path], root: Path) -> dict[str, set[str]]:
    """Each word that can be a commit, and the files that hold it."""
    out: dict[str, set[str]] = {}
    for f in files:
        for n in set(NAME.findall(f.read_text(encoding="utf-8", errors="replace"))):
            out.setdefault(n, set()).add(f.relative_to(root).as_posix())
    return out


def private(repo: Path, found: dict[str, set[str]], refs: tuple[str, ...]) -> dict[str, set[str]]:
    """Of these words, the commits of the repository that no ``refs`` holds."""
    public: set[str] = set()
    for ref in refs:
        public |= set(_git(repo, "rev-list", ref).split())
    order = sorted(public)

    def known(n: str) -> bool:
        i = bisect.bisect_left(order, n)
        return i < len(order) and order[i].startswith(n)

    rest = sorted(n for n in found if not known(n))
    if not rest:
        return {}
    kinds = _git(repo, "cat-file", "--batch-check=%(objecttype)", given="\n".join(rest) + "\n")
    return {n: found[n] for n, k in zip(rest, kinds.splitlines(), strict=True) if k == "commit"}


def site_files(site: Path) -> list[Path]:
    return sorted([*site.glob("static/evidence/*.json"), *site.glob("content/**/*.md"), *site.glob("data/*.yml"), site / "site.yml"])  # fmt: skip


def record_files(repo: Path) -> list[Path]:
    docs = repo / "docs"
    return sorted(f for d in ("validation", "benchmarks") for f in (docs / d).rglob("*")
                  if f.suffix in (".json", ".md") and AUDIT not in f.name)  # fmt: skip


def main(repo: Path, site: Path) -> int:
    refs = ("origin/main", "HEAD")
    bad = 0
    for root, files in ((site, site_files(site)), (repo, record_files(repo))):
        found = private(repo, names(files, root), refs)
        for n, where in found.items():
            print(f"PRIVATE COMMIT {n}: {', '.join(sorted(where))}")
        bad += len(found)
    print(f"commits named: {bad} that nobody else can look up")
    return 1 if bad else 0
