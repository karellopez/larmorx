# SPDX-License-Identifier: Apache-2.0
"""The shell scripts that agents read in (``source env.sh``, ``. env.sh``): their texts as they were at the time of the call.

A script read in runs in the shell that reads it: its ``cd`` and its variables stay in force for the rest of the command, so a relative name
after it means a file of the folder the script changed to. Until 2026-12-27 the audit knew only the scripts that the same agent had
written, and forgot even their ``cd``: relative names of closed files were filed under the agent's notes (found by the orchestrator, judged by
hand, told on the public page).

A script's text at a call is looked for in this order (:meth:`Sourced.text`): what the same agent wrote before; the file on the disk, when it
has not changed since the call; the newest version before the call that any agent wrote with ``Write``, ``Edit`` or a here-document; the file as
it is today; the hourly copy of the notes' folders; for the repository's own script in a worktree that is gone, the main checkout's. A script found nowhere is counted (``sourced_scripts_unknown`` among the scan's gaps).
"""

from __future__ import annotations

import gzip
import json
import os
import posixpath
import re
from dataclasses import dataclass, field
from datetime import UTC, datetime
from pathlib import Path

#: A script named after ``source`` or a lone dot, in a command.
READ_IN = re.compile(r"(?:^|[;&|({\s])(?:source|\.)\s+[\"']?([^\s;&|)\"']+)")
SHELL_FILE = (".sh", ".bash")
MAX_TEXT = 200_000

_DIR = r"\$\(\s*dirname\s+(?:--\s+)?\"?\$(?:0|\{0\}|BASH_SOURCE|\{BASH_SOURCE(?:\[0\])?\})\"?\s*\)"
_CD_PWD = re.compile(r"\$\(\s*cd\s+(?:-P\s+)?\"?([^\"$()&;]+)\"?\s*(?:&&|;)\s*pwd(?:\s+-P)?\s*\)")


def epoch(ts: str) -> float:
    return datetime.fromisoformat(ts.replace("Z", "+00:00")).timestamp() if ts else 0.0


def settle(text: str, path: str) -> str:
    """A script's text with its own folder written out: ``$(dirname "$0")`` and ``$(cd DIR && pwd)``."""
    here = posixpath.dirname(path)
    text = re.sub(_DIR, lambda _: here, text)
    return _CD_PWD.sub(lambda m: posixpath.normpath(posixpath.join(here, m[1].strip())), text)


@dataclass
class Sourced:
    """Every version of the scripts that some command read in: path -> [(time, text)], oldest first."""

    versions: dict[str, list[tuple[str, str]]] = field(default_factory=dict)
    copies: tuple[str, ...] = ()  # folders that hold copies of the notes' folder
    disk: bool = True
    _seen: dict[str, tuple[float, str] | None] = field(default_factory=dict, repr=False)

    def text(self, path: str, ts: str) -> tuple[str | None, str]:
        """The script's text at ``ts`` and where it comes from: ``unchanged file``, ``written before``, ``file of today``, ``copy``,
        ``main checkout`` or ``unknown``."""
        now = self._file(path)
        if now and ts and now[0] <= epoch(ts):
            return now[1], "unchanged file"
        before = [v for v in self.versions.get(path, ()) if not ts or v[0] <= ts]
        if before:
            return before[-1][1], "written before"
        if now:
            return now[1], "file of today"
        m = re.match(r"^/tmp/claude-\d+/[^/]+/([^/]+/scratchpad/.*)$", path)
        for root in self.copies if m else ():
            if kept := self._file(posixpath.join(root, m[1])):  # type: ignore[index]
                return kept[1], "copy"
        # the repository's own script in a worktree that is gone: the main checkout's
        m = re.match(r"^(.*/larmorx)/\.claude/worktrees/[^/]+/(.*)$", path)
        if m and (kept := self._file(posixpath.join(m[1], m[2]))):
            return kept[1], "main checkout"
        return None, "unknown"

    def _file(self, path: str) -> tuple[float, str] | None:
        if not self.disk:
            return None
        if path not in self._seen:
            self._seen[path] = None
            try:
                if os.path.isfile(path) and os.path.getsize(path) <= MAX_TEXT:
                    with open(path, encoding="utf-8", errors="replace") as f:
                        self._seen[path] = (os.path.getmtime(path), f.read())
            except OSError:
                pass
        return self._seen[path]

    def save(self, path: Path) -> None:
        with gzip.open(path, "wt", encoding="utf-8") as f:
            json.dump({"versions": self.versions, "copies": list(self.copies)}, f)

    @classmethod
    def load(cls, path: str | Path) -> Sourced:
        with gzip.open(path, "rt", encoding="utf-8") as f:
            d = json.load(f)
        return cls(
            {k: [(t, x) for t, x in v] for k, v in d["versions"].items()}, tuple(d["copies"])
        )


def collect_file(args: tuple) -> tuple[set[str], list[tuple[str, str, str, str | None]]]:
    """One transcript (for a process pool): the names of the scripts its commands read in, and what it wrote into shell scripts:
    (path, time, new text, the text it replaces or None for a whole file)."""
    from larmorx_validation.cleanroom_audit import accesses as acc
    from larmorx_validation.cleanroom_audit.restrictions import Context

    path, cdict = args
    ctx = Context(cdict["workspace"], cdict["home"], tuple(cdict["fsldirs"]), cdict["freesurfer"])
    names: set[str] = set()
    wrote: list[tuple[str, str, str, str | None]] = []
    with open(path, "rb") as fh:
        for raw in fh:
            if b'"tool_use"' not in raw or not (b".sh" in raw or b".bash" in raw):
                continue
            try:
                r = json.loads(raw)
            except ValueError:
                continue
            content = (r.get("message") or {}).get("content") if isinstance(r, dict) else None
            if r.get("type") != "assistant" or not isinstance(content, list):
                continue
            ts, cwd = r.get("timestamp") or "", r.get("cwd") or ""
            for b in content:
                inp = (
                    b.get("input") if isinstance(b, dict) and b.get("type") == "tool_use" else None
                )
                if not isinstance(inp, dict):
                    continue
                file = str(inp.get("file_path") or "")
                if b.get("name") == "Write" and file.endswith(SHELL_FILE):
                    wrote.append((file, ts, str(inp.get("content", ""))[:MAX_TEXT], None))
                elif b.get("name") == "Edit" and file.endswith(SHELL_FILE):
                    wrote.append((file, ts, str(inp.get("new_string", "")), str(inp.get("old_string", ""))))  # fmt: skip
                elif b.get("name") in ("Bash", "Monitor") and isinstance(inp.get("command"), str):
                    cmd = inp["command"]
                    names.update(posixpath.basename(m[1]) for m in READ_IN.finditer(cmd))
                    if "<<" in cmd:
                        made = acc.call_accesses("Bash", inp, "", cwd, ctx).made
                        wrote.extend((p, ts, t[:MAX_TEXT], None) for p, t in made if p.endswith(SHELL_FILE))  # fmt: skip
    return {n for n in names if n.endswith(SHELL_FILE)}, wrote


def assemble(parts: list, copies: tuple[str, ...] = ()) -> Sourced:
    """The versions of every script that some command read in, from :func:`collect_file`'s parts."""
    names = set().union(*(p[0] for p in parts)) if parts else set()
    # (a transcript and its archived copies tell the same writes)
    wrote = sorted({w for p in parts for w in p[1] if posixpath.basename(w[0]) in names}, key=lambda w: (w[1], w[0], w[3] or ""))  # fmt: skip
    versions: dict[str, list[tuple[str, str]]] = {}
    for path, ts, new, old in wrote:
        known = versions.setdefault(posixpath.normpath(path), [])
        if old is not None:
            if not known or old not in known[-1][1]:
                continue
            new = known[-1][1].replace(old, new, 1)
        known.append((ts, new))
    return Sourced({k: v for k, v in versions.items() if v}, copies)


def utc(seconds: float) -> str:
    return datetime.fromtimestamp(seconds, UTC).isoformat()
