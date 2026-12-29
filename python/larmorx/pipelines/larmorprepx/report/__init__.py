# SPDX-License-Identifier: Apache-2.0
"""The report of a participant: one HTML file that opens without a network, and its numbers as a JSON file beside it (a pilot).

It is made from a finished folder of derivatives alone, larmorprepx's or fMRIPrep's, so it can be made again at any time::

    from larmorx.pipelines.larmorprepx.report import write_report
    write_report("derivatives", "01", "reports")

or ``python -m larmorx.pipelines.larmorprepx.report derivatives --participant-label 01 -o reports``. What it shows, how it is made and where
its limits come from: docs/larmorprepx/report.md.
"""

from __future__ import annotations

import json
import logging
import os
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from larmorx import __version__
from larmorx.pipelines.larmorprepx.report import private
from larmorx.pipelines.larmorprepx.report.folder import Folder, FolderError, participants
from larmorx.pipelines.larmorprepx.report.private import PrivateError
from larmorx.pipelines.larmorprepx.templates import Templates

__all__ = ["FolderError", "PrivateError", "Report", "participants", "write_report"]

_LOGGER = logging.getLogger("larmorx.larmorprepx")


@dataclass(frozen=True)
class Report:
    """A report: the page, its numbers, how many of these lie beyond a limit, its size (bytes) and how long it took (seconds)."""

    page: Path
    numbers: Path
    beyond: int
    size: int
    seconds: float


def write_report(
    derivatives: str | os.PathLike[str],
    participant: str,
    out: str | os.PathLike[str] | None = None,
    *,
    templates: Templates | None = None,
    n_threads: int = 1,
) -> Report:
    """Write ``sub-<participant>_report.html`` and ``sub-<participant>_report.json`` into ``out`` (the folder of derivatives itself when it is not
    given: the names are nobody else's, fMRIPrep's ``sub-<participant>.html`` stays). ``templates``: where the templates' heads come from, for the
    comparison with them (``None``: TemplateFlow's client). :class:`FolderError` when the folder has nothing to make a report of."""
    from larmorx.pipelines.larmorprepx.report.gather import gather
    from larmorx.pipelines.larmorprepx.report.methods import methods
    from larmorx.pipelines.larmorprepx.report.page import build

    start = time.perf_counter()
    folder = Folder.read(Path(derivatives), participant)
    record, log = folder.log()
    doc, blobs = gather(folder, templates or Templates(), n_threads=n_threads, say=lambda s: _LOGGER.debug("the report: %s", s))  # fmt: skip
    tools: dict[str, str] = {}
    for f in folder.files:
        for made in f.about().get("GeneratedBy") or []:
            for t in made.get("Tools", []) if isinstance(made, dict) else []:
                tools.setdefault(t["Name"], t.get("Port", "port"))
    page, steps = build(folder, doc, blobs, record, log, methods(doc, record, folder.dataset, tools))  # fmt: skip
    to = Path(derivatives if out is None else out)
    to.mkdir(parents=True, exist_ok=True)
    name = f"sub-{folder.label}_report"
    made_by = (folder.dataset.get("GeneratedBy") or [{}])[0]
    numbers: dict[str, Any] = {
        "Participant": folder.label,
        "ReportBy": {"Name": "larmorprepx", "Version": __version__},
        "ProcessedBy": {k: made_by[k] for k in ("Name", "Version") if k in made_by},
        "Verdicts": [
            {"Name": s.key, "Title": s.title, "Of": s.of or "anatomy", "Value": s.value, "Limit": s.limit, "Verdict": s.verdict or "no limit", "Says": s.says}
            for s in steps
        ],
        "Measured": doc["measured"],
    }  # fmt: skip
    text = private.clean(json.dumps(numbers, indent=1, ensure_ascii=False)) + "\n"
    private.check(text)
    _put(to / f"{name}.json", text)
    size = _put(to / f"{name}.html", page)
    beyond = sum(s.verdict == "look" for s in steps)
    return Report(to / f"{name}.html", to / f"{name}.json", beyond, size, time.perf_counter() - start)  # fmt: skip


def _put(path: Path, text: str) -> int:
    """A file, whole or not at all; its size."""
    data = text.encode("utf-8")
    partial = path.with_name(f".{path.name}.part")
    partial.write_bytes(data)
    partial.replace(path)
    return len(data)
