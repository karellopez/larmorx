# SPDX-License-Identifier: Apache-2.0
"""What every program of a whole run really opened, asked for, wrote and removed, as strace saw it (README.md, "The table of files").

    python -P traces.py <folder with *.call and *.trace> [--subject <folder>] [--plan <plan.tsv>]

Without ``--plan``: a line for every call. With it: every file that the table of ``crates/larmorx-fs-recon/src/files.rs`` did not name for a
call of the same words, beside what the plan says; exit status 1 when there is one."""

from __future__ import annotations

import argparse
import os
import re
import sys
from pathlib import Path

CALL = re.compile(r"^(\d+)\s+(\w+)\((.*)\)\s+= (-?\d+|\?)(.*)$")
NAME = re.compile(r'"((?:[^"\\]|\\.)*)"')
WRITES = re.compile(r"O_WRONLY|O_RDWR|O_CREAT|O_TRUNC")


def files(trace: Path, folder: str) -> tuple[set[str], set[str]]:
    """The names read (or asked for) and those written, moved or removed."""
    read, wrote, at = set(), set(), {}
    waiting: dict[str, str] = {}
    for line in trace.read_text(errors="replace").splitlines():
        pid = line.split(" ", 1)[0]
        if line.endswith("<unfinished ...>"):
            waiting[pid] = line[: -len(" <unfinished ...>")]
            continue
        if m := re.match(r"^\d+\s+<\.\.\. \w+ resumed>(.*)$", line):
            line = waiting.pop(pid, "") + m[1]
        m = CALL.match(line)
        if not m:
            continue
        name, args, status = m[2], m[3], m[4]
        names = [os.path.normpath(os.path.join(at.get(0, folder), n)) for n in NAME.findall(args)]
        if name == "chdir" and status == "0":
            at[0] = names[0]
        elif name in ("openat", "open", "creat"):
            (wrote if name == "creat" or WRITES.search(args) else read).update(names[:1])
        elif name.startswith(
            ("rename", "unlink", "symlink", "link", "mkdir", "truncate", "utimens")
        ):
            if status == "0":
                wrote.update(names if not name.startswith("symlink") else names[1:])
        else:
            read.update(names[:1])
    return read, wrote


def calls(folder: Path):
    for c in sorted(folder.glob("*.call")):
        name, where, *args = c.read_bytes().rstrip(b"\0").decode().split("\0")
        yield name, where, args, *files(c.with_suffix(".trace"), where)


def main() -> int:
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("folder", type=Path)
    a.add_argument("--subject", type=Path, required=True)
    a.add_argument("--plan", type=Path)
    o = a.parse_args()
    top = str(o.subject.resolve()) + "/"
    plan: dict[str, tuple[set[str], set[str], bool]] = {}
    if o.plan:
        for row in o.plan.read_text().splitlines():
            line, alone, reads, writes = row.split("\t")[:4]
            old = plan.get(line, (set(), set(), False))
            plan[line] = (
                old[0] | set(reads.split()),
                old[1] | set(writes.split()),
                alone == "alone",
            )
    wrong = count = 0
    made: set[str] = set()
    rows = list(calls(o.folder))
    for *_, wrote in rows:
        made |= {w for w in wrote if w.startswith(top)}
    for name, where, args, read, wrote in rows:
        count += 1
        line = " ".join([name, *args])
        named = {os.path.normpath(os.path.join(where, w)) for w in args}
        # (a name that the run never made needs no order; what recon-all makes itself, `cp` and `ln`, no program's trace tells)
        read = {
            r
            for r in read
            if r.startswith(top) and (r in made or Path(r).is_file()) and r not in wrote
        }
        wrote = {w for w in wrote if w.startswith(top)}
        if o.plan:
            reads, writes, alone = plan.get(line, (set(), set(), False))
            if line not in plan:
                print("not in the plan:", line[:200])
                wrong += 1
            elif not alone:
                r, w = read - reads - writes, wrote - writes
                # (what is there for the program alone: made and gone again, or in a folder of its own)
                w = {
                    x
                    for x in w
                    if Path(x).exists() or any(x in q[3] for q in rows if q[2] is not args)
                }
                # (a log with the moment or the process in its name is nobody else's)
                own = re.compile(r"\.Y\d{4}\.M\d\d\.|/scripts/log$|/tmp[\w.]*[./]\w+")
                r, w = ({x for x in s if not own.search(x[len(top) - 1 :])} for s in (r, w))
                if r or w:
                    wrong += 1
                    print(
                        line[:160],
                        "\n   read:",
                        *sorted(x[len(top) :] for x in r),
                        "\n   wrote:",
                        *sorted(x[len(top) :] for x in w),
                    )
            continue
        short = " ".join(w if len(w) < 60 else "..." + w[-30:] for w in [name, *args])
        rest = sorted(r[len(top) :] for r in read - named)
        print(
            f"{short}\n   R {' '.join(rest)}\n   W {' '.join(('' if w in named else '*') + w[len(top) :] for w in sorted(wrote))}"
        )
    if o.plan:
        print(f"{count} calls, {wrong} with a file that the table does not name")
    return int(wrong > 0)


if __name__ == "__main__":
    sys.exit(main())
