# SPDX-License-Identifier: Apache-2.0
"""The open probe (``../freesurfer-mris-ca-label-probe/compare.py``) for the clean room, in a work folder of its own and
without the calls no official program is given (a watched vertex, ``-v``; ``-w``).

python -P probe.py --candidate '<program> --upstream-defects {mode}' [--modes reproduce,fix] [--only <case,...>]
    [--random <n>] [--seed <s>] [--no-big]
"""

from __future__ import annotations

import importlib.util
import pathlib
import sys
from types import ModuleType

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_words

OPEN = pathlib.Path(__file__).resolve().parents[1] / "freesurfer-mris-ca-label-probe" / "compare.py"
#: The open probe's work folder, and this one's.
THEIRS, OURS = "oracles/inputs/fs-ca-label/cases", "oracles/inputs/fs-ca-label-clean-room/cases"


class Workspace(type(pathlib.Path())):
    """The workspace, but for the probe's work folder."""

    def __truediv__(self, other: object) -> pathlib.Path:
        return pathlib.Path(str(self), OURS if other == THEIRS else str(other))


def watched(words: list[str]) -> bool:
    return bool(freesurfer_words.watching(words)) or any(w.lower() == "-w" for w in words)


def load() -> ModuleType:
    """The open probe, its lists of cases cut."""
    if "cortex_probe" in sys.modules:
        return sys.modules["cortex_probe"]
    spec = importlib.util.spec_from_file_location("cortex_probe", OPEN)
    assert spec is not None and spec.loader is not None
    probe = importlib.util.module_from_spec(spec)
    sys.modules["cortex_probe"] = probe
    spec.loader.exec_module(probe)
    probe.BIG = [c for c in probe.BIG if not watched(c[1])]
    probe.SMALL = [c for c in probe.SMALL if not watched(c[1])]
    root = workspace()
    probe.workspace = lambda: None if root is None else Workspace(str(root))
    return probe


if __name__ == "__main__":
    raise SystemExit(load().main())
