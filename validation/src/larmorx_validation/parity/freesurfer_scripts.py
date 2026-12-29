# SPDX-License-Identifier: Apache-2.0
"""What the suites of FreeSurfer's scripts share (the clean rooms of crate larmorx-fs-scripts): a folder whose links are compared too and whose
logs lose what the machine and the moment say, FreeSurfer's own folder by a name of the case's, lines whose names start in the folder.

The official scripts are text files: they are run, never opened.
"""

from __future__ import annotations

import contextlib
import os
import re
import shlex
import shutil
from collections import Counter
from collections.abc import Callable, Iterator, Sequence
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    Files,
    Folder,
    Lines,
    compare_lines,
    first_difference,
    folder,
    folder_then,
    run,
    undated,
)
from larmorx_validation.parity.harness import Case, CheckList

#: The folder's own name in a line.
HERE = "@D"
DATE = re.compile(r"\b[A-Z][a-z]{2} [A-Z][a-z]{2} [ \d]\d \d\d:\d\d:\d\d \S+ \d{4}\b")
#: The same as recon-all's recordings have it, made in another locale.
RECORDED_DATE = re.compile(r"\b[a-záé]{3} \d\d [a-z]{3} \d{4} \d\d:\d\d:\d\d \S+")
#: A log's name ends with the minute it was begun in.
MINUTE = re.compile(r"Y\d{4}\.M\d\d\.D\d\d\.H\d\d\.M\d\d")
RUN_TIME = re.compile(r"(?m)^(\S+-Run-Time-(?:Sec|Min|Hours)) [\d.]+$")
#: `fs_time`'s two lines: the program, its count of arguments and the form of the figures stay.
FSTIME = re.compile(
    r"(?m)^@#@FSTIME  [\d:]{19} (\S+ N \d+) e \d+\.\d\d S \d+\.\d\d U \d+\.\d\d P \d+% M \d+ F \d+ R \d+ W 0 c \d+ w \d+ I \d+ O \d+ (?:(L) \d+\.\d\d \d+\.\d\d \d+\.\d\d)?$"
)
FSLOAD = re.compile(r"(?m)^@#@FSLOADPOST [\d:]{19} (\S+ N \d+) \d+\.\d\d \d+\.\d\d \d+\.\d\d$")


#: The name of a temporary folder that FreeSurfer's `fs_temp_dir` makes.
TEMPORARY = re.compile(rb"\btmp\.[A-Za-z0-9]{6}\b(?!\.)")


def mask(text: str) -> str:
    """Hides dates, times, the process's number, the figures of `fs_time` (not their form) and where the script itself lies."""
    text = MINUTE.sub("<minute>", DATE.sub("<date>", text))
    text = re.sub(r"(?m)^pid \d+$", "pid *", text)
    text = FSLOAD.sub(r"@#@FSLOADPOST \1", FSTIME.sub(r"@#@FSTIME \1 \2", text))
    return RUN_TIME.sub(r"\1 *", re.sub(r"\S*bin/([a-z0-9_.-]+)", r"\1", text))


class Kept(Folder):
    """A folder whose links are compared as their targets, and whose logs without what :func:`mask` hides. A file whose name ends
    with ``~new`` in :attr:`newer` is dated a second after the others."""

    #: Names of files that are newer than all others.
    newer: tuple[str, ...] = ()
    hide: Callable[[str], str] = staticmethod(mask)
    #: What the names of the files end with in which that is hidden.
    texts: tuple[str, ...] = (".log",)
    #: The same of volumes whose tags hold a command with the name of a temporary folder, the only thing hidden in them.
    volumes: tuple[str, ...] = (".mgh", ".mgz", ".nii", ".nii.gz")

    def _age(self, p: Path) -> tuple[int, int, int]:
        at = 10**18 + (10**9 if str(p.relative_to(self.where)) in self.newer else 0)
        os.utime(p, ns=(at, at))
        return self._stamp(p)

    def _links(self) -> dict[Path, str]:
        return {p: os.readlink(p) for p in self.where.rglob("*") if p.is_symlink()}

    def freeze(self) -> None:
        super().freeze()
        self.links = self._links()

    def written(self) -> Files:
        now = self._links()
        out = {
            str(p.relative_to(self.where)): b"-> " + to.encode()
            for p, to in now.items()
            if self.links.get(p) != to
        }
        out |= {str(p.relative_to(self.where)): b"gone" for p in self.links if p not in now}
        for p in now:
            p.unlink()
        for d in sorted(d for d in self.folders if not d.is_dir()):
            out[f"{d.relative_to(self.where)}/"] = b"gone"
            d.mkdir()
        found = super().written()
        for p, to in self.links.items():
            p.symlink_to(to)
        for name, b in found.items():
            if name.endswith(self.texts):
                b = self.hide(b.decode("latin-1")).encode("latin-1")
            elif name.endswith(self.volumes):
                b = TEMPORARY.sub(lambda m: b"tmp." + b"*" * (len(m[0]) - 4), b)
            out[self.hide(name)] = b
        return out


def recorded_log(head: Path, name: str, log: Path | None = None) -> tuple[list[str], str]:
    """A recorded head's own log of a script (``log``, or the newest ``scripts/<name>*.log``): the script's arguments, and the text with the head's folder
    as it is named now, its dates and the lines that name the machine's files hidden."""
    log = log or max((head / "scripts").glob(f"{name}*.log"), key=lambda p: p.stat().st_mtime)
    text = log.read_text(encoding="utf-8", errors="replace")
    text = text.replace(f"{folder_then(head).rsplit('/', 1)[0]}", str(head.parent))
    call = re.search(rf"(?m)^\S*bin/{re.escape(name)} (.*)$", text)
    # (that locale's decimal comma: in the run times, and what the shell made of the loads)
    text = re.sub(r"(?m)^(\S+-Run-Time-\S+ \d+),", r"\1.", text)
    text = re.sub(r"(?m)^(@#@FS.* )\d+ \d+ \d+$", r"\g<1>0.00 0.00 0.00", text)
    return call[1].split() if call else [], RECORDED_DATE.sub("<date>", text)


@contextlib.contextmanager
def subject(
    fill: Callable[[Path], None], newer: tuple[str, ...] = (), hide: Callable[[str], str] = mask, texts: tuple[str, ...] = (".log",),
) -> Iterator[Kept]:  # fmt: skip
    """A made folder, with FreeSurfer's own folder as ``fs`` (a name of the case's, so that no text holds this machine's)."""

    def filled(where: Path) -> None:
        fill(where)
        (where / "fs").symlink_to(freesurfer_env()["FREESURFER_HOME"])

    with folder(filled) as at:
        at.__class__ = Kept
        at.newer, at.hide, at.texts = newer, hide, texts
        at.freeze()
        yield at


def without_home(checks: CheckList, lines: Lines, opened: Callable, *asked: str) -> None:
    """Lines without FreeSurfer's folder, and with one that is not there (FS-2023): with ``reproduce`` FreeSurfer's end, by default what the line
    gives with the folder."""
    hide = lines.more.get("mask", str)
    with opened(lines.fill) as at:
        for line in (x.replace(HERE, str(at.where)) for x in asked):
            whole = run(lines.program, f"FREESURFER_HOME=fs {line}", at, hide).default
            for home in ("", "FREESURFER_HOME=nowhere "):
                r = run(lines.program, home + line, at, hide)
                # (without the variable `official` gives FreeSurfer's script its own)
                if home:
                    checks(f"{home}{line}: reproduce", r.reproduce == r.theirs, detail=first_difference(r.reproduce, r.theirs))  # fmt: skip
                checks(f"{home}{line}: the default", r.default == whole and r.default[0][0] == 0, detail=first_difference(r.default, whole))  # fmt: skip


def without_freesurfer(checks: CheckList, lines: Lines, opened: Callable, asked: str, needs: Sequence[str], made: Sequence[str]) -> None:  # fmt: skip
    """A line where FreeSurfer is not installed, by default: its data files (``needs``) from larmorx's data cache, which is never filled here from
    outside; what it makes (``made``) is what it makes with FreeSurfer's own folder. Without the files it says what is missing, and nothing is made."""
    home = Path(freesurfer_env()["FREESURFER_HOME"])
    held: dict[str, list[bytes]] = {}
    for which in ("FreeSurfer's folder", "larmorx's data cache", "nowhere"):
        with opened(lines.fill) as at:
            env = {"SUBJECTS_DIR": str(at.where), "TZ": "UTC", "LARMORX_OFFLINE": "1", "LARMORX_DATA_DIR": str(at.where / "data")}  # fmt: skip
            if which.startswith("FreeSurfer"):
                env["FREESURFER_HOME"] = str(home)
            elif which.startswith("larmorx"):
                for name in needs:
                    to = at.where / "data/freesurfer-8.2.0" / name
                    to.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(home / name, to)
            (code, out, err), notices = larmorx(
                lines.program, shlex.split(asked), at.where, env, "fix"
            )
            told = "".join(notices)
            if which == "nowhere":
                missing = "LARMORX_OFFLINE is set" in err and "larmorx fetch" in err
                checks(f"{asked}: {which}", code == 1 and missing and not any((at.where / m).exists() for m in made), detail=(out + err)[-300:])  # fmt: skip
                continue
            checks(f"{asked}: with {which}", code == 0, detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
            if code == 0:
                held[which] = [undated((at.where / m).read_bytes()) for m in made]
                checks(f"{asked}: nothing fetched with {which}", "fetching" not in told, detail=told[:300])  # fmt: skip
    # (the names of the files' own folders stand in the tags behind a volume's voxels)
    alike = len(held) == 2 and all(_data(a) == _data(b) for a, b in zip(*held.values(), strict=True))  # fmt: skip
    checks(f"{asked}: the same files with both", alike)


def _data(held: bytes) -> bytes:
    """A volume's header and voxels, or another file whole but for the text at its end that names folders."""
    if held[:4] == b"\0\0\0\1":
        n = np.frombuffer(held, ">i4", 7)
        return held[: 284 + int(np.prod(n[1:5])) * {0: 1, 1: 4, 3: 4, 4: 2}[int(n[5])] + 20]
    from larmorx_validation.parity import freesurfer_register

    return freesurfer_register.told(held)[0]


def run_lines(case: Case, checks: CheckList, lines: Lines, opened: Callable) -> None:
    """A case of chosen or drawn lines in one folder that ``opened`` makes."""
    kind, what = case.payload
    how: Counter[str] = Counter()
    with opened(lines.fill) as at:
        if kind == "lines":
            chosen = lines.groups[what][1]
        else:
            n, seed = what
            rng = np.random.default_rng(seed)
            chosen = [lines.draw(rng, at.where) for _ in range(n)]
        chosen = [line.replace(HERE, str(at.where)) for line in chosen]
        wrong = compare_lines(lines.program, chosen, at, how, **lines.more)
    checks(f"{len(chosen)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip
