# SPDX-License-Identifier: Apache-2.0
"""``python -m larmorx.pipelines.larmorprepx.report DERIVATIVES [--participant-label 01 ...] [-o FOLDER] [--templates FOLDER] [--n-threads N]``."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from larmorx.pipelines.larmorprepx.report import FolderError, participants, write_report
from larmorx.pipelines.larmorprepx.templates import templates_of


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(prog="python -m larmorx.pipelines.larmorprepx.report", description="The report (a pilot) of participants that are processed already, by larmorprepx or fMRIPrep.")  # fmt: skip
    p.add_argument("derivatives", type=Path, help="the folder of the derivatives")
    p.add_argument("--participant-label", nargs="+", metavar="LABEL", help="the participants (default: all)")  # fmt: skip
    p.add_argument("-o", "--output", type=Path, metavar="FOLDER", help="where the reports are written (default: the folder of the derivatives)")  # fmt: skip
    p.add_argument("--templates", type=Path, metavar="FOLDER", help="a folder laid out as TemplateFlow's: nothing is downloaded")  # fmt: skip
    p.add_argument("--n-threads", type=int, default=1, metavar="N")
    a = p.parse_args(argv)
    labels = [s.removeprefix("sub-") for s in a.participant_label or participants(a.derivatives)]
    failed = not labels
    if not labels:
        print(f"{a.derivatives} holds no participant (no folder sub-...)", file=sys.stderr)
    for label in labels:
        try:
            made = write_report(a.derivatives, label, a.output, templates=templates_of(a.templates), n_threads=a.n_threads)  # fmt: skip
        except FolderError as exc:
            print(exc, file=sys.stderr)
            failed = True
            continue
        print(f"{made.page} ({made.size / 1e6:.1f} MB, {made.seconds:.0f} s)")
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
