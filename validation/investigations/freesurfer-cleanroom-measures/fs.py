# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer 8.2.0's official programs as black boxes, through the oracle-output cache (never read, never with a debugging option)."""

from __future__ import annotations

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "freesurfer-mri-ca-register-compare"))

from compare import official_env, ws  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402

RUNS = "oracles/freesurfer-8.2.0/runs"


#: An official program with a setting of debugging, or told to watch a vertex or a voxel, prints the licence file.
DEBUGGING = re.compile(r"--?(debug|diag|gdiag|verbose|v$|w$|W$).*|-v[0-9].*", re.IGNORECASE)


def refuse(words: list[str], env: dict) -> None:
    bad = [w for w in words[1:] if DEBUGGING.fullmatch(w)] + [
        k for k in env if k.upper().startswith("DIAG")
    ]
    if bad:
        raise SystemExit(f"never given to an official program: {bad}")


def home(name: str) -> Path:
    """This folder's own inputs and results."""
    return ws() / "oracles" / "inputs" / "fs-measures-cleanroom" / name


def official(words: list[str], cwd: Path, *, threads: int = 1, env: dict | None = None, volatile: tuple = (), timeout: float = 3600):  # fmt: skip
    """One official program with `cwd` its folder, its subjects' folder and everything it may read or write."""
    e = {**official_env(threads, cwd), "SUBJECTS_DIR": str(cwd), **(env or {})}
    e = {k: v for k, v in e.items() if v is not None}
    refuse(words, e)
    given = [p for p in sorted(cwd.rglob("*")) if p.is_file()]
    policy = oracle_cache.Policy(
        threads=threads, family="freesurfer", formats="freesurfer", volatile=volatile
    )
    return oracle_cache.run(words, env=e, cwd=cwd, outputs=[cwd], policy=policy, timeout=timeout, runner="fs-measures-cleanroom", inputs=given)  # fmt: skip
