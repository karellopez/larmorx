# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's ``recon-all`` and larmorx's clean room of it, both over small stand-ins in the place of every program they start: what recon-all does by
itself (which steps, in which order, with which words, folders, files and records) compared call by call, a whole run in seconds.

``stand_in.rs`` is the stand-in (built once by :func:`stand_in`), ``scenes.py`` the made subjects, ``calls.txt`` the calls, ``recon.py`` runs one of
them in a folder and a ``/tmp`` of its own, ``compare.py`` holds two answers beside each other, ``draw.py`` draws calls by chance, ``recorded.py``
takes those of the recorded real heads. The suite: :mod:`larmorx_validation.parity.freesurfer_recon_all`."""

import hashlib
import subprocess
from pathlib import Path

from larmorx_validation.oracle_cache.store import workspace

HERE = Path(__file__).parent


def stand_in() -> Path:
    """The compiled stand-in, built when its source has changed."""
    source = HERE / "stand_in.rs"
    name = hashlib.sha256(source.read_bytes()).hexdigest()[:16]
    made = workspace() / "oracles/inputs/freesurfer-recon-all" / f"stand_in-{name}"
    if not made.exists():
        made.parent.mkdir(parents=True, exist_ok=True)
        new = made.with_suffix(".new")
        subprocess.run(["rustc", "-O", "--edition", "2024", "-o", new, source], check=True)
        new.replace(made)
    return made


def calls() -> dict[str, list[str]]:
    """The calls by group."""
    groups: dict[str, list[str]] = {}
    for line in (HERE / "calls.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("## "):
            group = groups.setdefault(line[3:].split(":")[0], [])
        elif line.strip():
            group.append(line)
    return groups
