# SPDX-License-Identifier: Apache-2.0
"""Runs of an original program and of larmorx on the same small inputs, for the completeness
tables: what each did, and whether the files they wrote are the same."""

from __future__ import annotations

import hashlib
import os
import re
import shutil
import subprocess
import zlib
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Run:
    """One run: its exit status, the files it wrote (name -> SHA-256 of the uncompressed
    bytes) and its last line of text."""

    code: int
    files: dict[str, str]
    last: str
    text: str

    @property
    def wrote(self) -> bool:
        return self.code == 0 and bool(self.files)


def _content(path: Path) -> bytes:
    """A file's bytes, its compressed parts opened (those of ITK's image formats too)."""
    from larmorx_validation.parity.ants_format_files import opened

    # Some headers name their own file: its folder, another one for each program, is left out.
    data = path.read_bytes().replace(f"{path.parent}/".encode(), b"")
    try:
        return opened(path.name, data)
    except (OSError, EOFError, ValueError, zlib.error):
        return data


def run(
    argv: list[str],
    out: Path,
    env: dict[str, str],
    timeout: float = 120,
    before: dict[str, str] | None = None,
) -> Run:
    """Run ``argv`` (every ``{out}`` is the folder ``out``, new and empty but for the files
    ``before``: name -> source) and collect what it wrote."""
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    for name, source in (before or {}).items():
        shutil.copyfile(source, out / name)
    argv = [a.replace("{out}", str(out)) for a in argv]
    try:
        p = subprocess.run(
            argv,
            env={**os.environ, **env},
            capture_output=True,
            timeout=timeout,
            cwd=out,
            check=False,
        )
        code, text = p.returncode, (p.stderr or b"") + b"\n" + (p.stdout or b"")
    except subprocess.TimeoutExpired:
        code, text = 124, f"stopped after {timeout:g} s".encode()
    s = text.decode("utf-8", "replace")
    lines = [ln.strip() for ln in s.splitlines() if ln.strip()]
    files = {
        str(p.relative_to(out)): hashlib.sha256(_content(p)).hexdigest()
        for p in sorted(out.rglob("*"))
        if p.is_file()
    }
    last = re.sub(r"/\S*/", "", lines[-1]) if lines else ""
    return Run(code, files, last[:160], s)


def state(original: Run, larmorx: Run) -> tuple[str, str]:
    """The table's state for a pair of runs, and its detail."""
    # larmorx's notices of corrected or reproduced defects are no answer.
    said = [
        ln.strip() for ln in larmorx.text.splitlines() if ln.strip() and "upstream defect" not in ln
    ]
    refusal = r"not supported|only NIfTI|not ported|not implemented|not a NIfTI file name"
    refused = next((ln for ln in said if re.search(refusal, ln)), "")
    if not original.wrote:
        how = f"exit {original.code}" if original.code >= 0 else f"signal {-original.code}"
        if larmorx.wrote:
            return "differs", f"the original fails ({how}: {original.last}); larmorx writes"
        return "both fail", f"the original: {how}: {original.last}"
    if larmorx.wrote:
        if larmorx.files == original.files:
            return "same", ""
        return "differs", "the files differ: " + ", ".join(
            sorted(
                k
                for k in {*original.files, *larmorx.files}
                if original.files.get(k) != larmorx.files.get(k)
            )
        )
    if refused:
        return "refused", re.sub(r"/\S*/", "", refused)[:200]
    return "fails", f"exit {larmorx.code}: " + re.sub(r"/\S*/", "", said[-1] if said else "")[:200]
