# SPDX-License-Identifier: Apache-2.0
"""The small inputs of the completeness table's calls made by hand, by name: volumes, a subject's folder, texts."""

from __future__ import annotations

from collections.abc import Callable
from pathlib import Path


def nothing(ws: Path, d: Path) -> None:
    """An empty folder."""


INPUTS: dict[str, Callable[[Path, Path], None]] = {"nothing": nothing}
