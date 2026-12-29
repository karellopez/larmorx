# SPDX-License-Identifier: Apache-2.0
"""Command lines of a FreeSurfer program run in a folder of small files, by the official program
and by larmorx's clean room in both modes, and the comparison of the three answers: exit status,
standard output, standard error and every file made or changed (the folder is put back after each
run). Shared by the suites of the programs of ``crates/larmorx-fs-volumes`` that write files.

With ``reproduce`` everything must be FreeSurfer's (compressed files by their content). By default
it must be the same too, but for the byte 0 that ends FreeSurfer's error lines (FS-01), unless
larmorx names a defect. Where FreeSurfer crashes, ``reproduce`` gives the crash's exit status and
the default a defect's name; what FreeSurfer had printed is then lost with its buffer and is not
compared.
"""

from __future__ import annotations

import base64
import contextlib
import gzip
import json
import os
import re
import shlex
import shutil
import tempfile
import zlib
from collections import Counter
from collections.abc import Callable, Iterable, Iterator
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

from larmorx_validation import address_space
from larmorx_validation.parity.freesurfer_file_names import Answer, larmorx, official, watching
from larmorx_validation.parity.harness import Case, CheckList, in_tier

#: Notices that change only the byte 0 of an error line.
NO_CHANGE = ("FS-01",)
#: The library's words for a format whose reader or writer it does not have yet.
PENDING = re.compile(r"larmorx does not [^\n]* yet")
Files = dict[str, bytes]


class Folder:
    """A folder of files that is put back after every run."""

    def __init__(self, where: Path) -> None:
        self.where = where
        self.freeze()

    def freeze(self) -> None:
        """Takes what is in the folder now as its state."""
        self.kept = {p: (self._age(p), p.read_bytes()) for p in self._files()}
        self.folders = {p for p in self.where.rglob("*") if p.is_dir() and not p.is_symlink()}

    def _files(self) -> list[Path]:
        return sorted(p for p in self.where.rglob("*") if p.is_file() and not p.is_symlink())

    def _age(self, p: Path) -> tuple[int, int, int]:
        """The file's stamp once it is dated years ago: a run that writes as many bytes again within
        the clock's step (947 of 1,000 such writes kept their stamp) is then seen too."""
        os.utime(p, ns=(10**18, 10**18))
        return self._stamp(p)

    @staticmethod
    def _stamp(p: Path) -> tuple[int, int, int]:
        s = p.stat()
        return s.st_mtime_ns, s.st_size, s.st_ino

    def written(self) -> Files:
        """The files made, changed or removed (``b"gone"``) since; the folder put back."""
        out = {}
        now = self._files()
        for p in now:
            if p in self.kept and self.kept[p][0] == self._stamp(p):
                continue
            out[str(p.relative_to(self.where))] = undated(p.read_bytes())
            p.unlink()
        for p in self.kept:
            if not p.exists():
                out.setdefault(str(p.relative_to(self.where)), b"gone")
                p.write_bytes(self.kept[p][1])
                self.kept[p] = (self._age(p), self.kept[p][1])
        for d in sorted(self.where.rglob("*"), reverse=True):
            if d.is_dir() and not d.is_symlink() and d not in self.folders:
                d.rmdir()
                out[f"{d.relative_to(self.where)}/"] = b""
        return out


def undated(b: bytes) -> bytes:
    """A file's content with the dates a program writes hidden: that in a transform file's second
    line or a surface file's first, and those of the command lines in a volume's tags. :meth:`Folder.written` gives every
    file so; a file of a recording is compared with one of them through this function too."""
    b = re.sub(rb"(?m)^(# created by .* on ).*$", rb"\1*", content(b))
    b = re.sub(rb"\A(\xff\xff\xfecreated by .* on ).*", rb"\1*", b)
    # (the last line of a file of control points)
    b = re.sub(rb"(?m)^(written by .* on ).*$", rb"\1*", b)
    # (a program's own log)
    b = re.sub(rb"(?m)^(timestamp +)\d{4}/\S+-GMT$", rb"\1*", b)
    if b"<GIFTI" in b[:300]:
        b = plain_gifti(b)
    b = re.sub(rb"(?m)^(# CreationTime ).*$", rb"\1*", b)
    # (a table's colours in a temporary file: its drawn name, and when it was made)
    b = re.sub(rb"(# ColorTable /tmp/tmp\.)\w{6}(\.ctab \n# ColorTableTimeStamp).*", rb"\1*\2 *", b)
    return re.sub(rb"TimeStamp: [\d/:-]+-GMT", b"TimeStamp: *", b)


def unclocked(text: str) -> str:
    """What a program prints without the clock of its ``--all-info`` line: FreeSurfer's run and larmorx's may stand on two
    sides of a second (once in some 45 runs of a suite, 2026-12-28)."""
    return re.sub(r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *", text)


def plain_gifti(b: bytes) -> bytes:
    """A GIFTI file with its compressed data as numbers (zlib's bytes are free) and without its user's name and date."""

    def numbers(m: re.Match[bytes]) -> bytes:
        try:
            return b"<Data>" + zlib.decompress(base64.b64decode(m[1])).hex().encode() + b"</Data>"
        except (ValueError, zlib.error):
            return m[0]

    b = re.sub(rb"<Data>([^<]*)</Data>", numbers, b)
    return re.sub(rb"(\[(?:UserName|Date)\]\]></Name>\s*<Value><!\[CDATA\[)[^\]]*", rb"\1*", b)


def content(b: bytes) -> bytes:
    """A file's content, a compressed one's decompressed."""
    if b[:2] != b"\x1f\x8b":
        return b
    try:
        return gzip.decompress(b)
    except (EOFError, OSError):
        return b


@contextlib.contextmanager
def folder(fill: Callable[[Path], None]) -> Iterator[Folder]:
    """A new folder that ``fill`` puts files in."""
    where = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-lines-")))
    try:
        fill(where)
        yield Folder(where)
    finally:
        shutil.rmtree(where)


@dataclass(frozen=True)
class Runs:
    """A line's three answers with the files each wrote, and larmorx's notices."""

    theirs: tuple[Answer, Files]
    reproduce: tuple[Answer, Files]
    default: tuple[Answer, Files]
    said: list[str]
    named: list[str]


def words_of(line: str) -> tuple[list[str], dict[str, str]]:
    """A line's arguments, and the variables set before them."""
    words, env = shlex.split(line), {}
    while words and re.match(r"[A-Z][A-Za-z_0-9]*=", words[0]):
        name, value = words.pop(0).split("=", 1)
        env[name] = value
    return words, env


#: Which of the words after an option a program WRITES (options without regard to case): FreeSurfer's
#: ``mri_normalize -r`` writes over the two files that it names to be read (FS-1746).
WRITES: dict[str, dict[str, tuple[int, ...]]] = {
    "mri_normalize": {"-w": (1, 2), "-r": (1, 2), "-c": (1,)},
    "mri_fill": {"-a": (1,), "-l": (1,), "-auto-man": (3,)},
    "mri_watershed": {
        "-rusage": (1,),
        "-mask": (2,),
        "-keep": (3,),
        "-surf": (1,),
        "-brainsurf": (1,),
        "-shk_br_surf": (2,),
    },
}


def written_by_options(program: str, words: list[str]) -> list[int]:
    """The places of the words that a call writes, but for its last one."""
    options = WRITES.get(program, {})
    return [i + n for i, w in enumerate(words) for n in options.get(w.lower(), ()) if i + n < len(words)]  # fmt: skip


def is_recorded(word: str) -> bool:
    """Whether a word is the whole name of a file of a recorded subject (one with recon-all's log)."""
    path = Path(word)
    return path.is_absolute() and path.is_file() and any(
        (above / "scripts" / "recon-all.log").is_file() for above in list(path.parents)[:4]
    )  # fmt: skip


@contextlib.contextmanager
def recordings_kept(words: Iterable[str]) -> Iterator[None]:
    """The recordings are read only: the size and the time of every recorded file among the words are taken
    before a call and looked at after it; a file that changed is an error that names it."""

    def state(name: str) -> tuple[int, int, int] | None:
        try:
            s = os.stat(name)
        except OSError:
            return None
        return s.st_ino, s.st_size, s.st_mtime_ns

    before = {w: state(w) for w in set(words) if is_recorded(w)}
    try:
        yield
    finally:
        changed = sorted(w for w, s in before.items() if state(w) != s)
        if changed:
            raise RuntimeError(f"a call wrote into a recording: {', '.join(changed)}")


def run(
    program: str, line: str, at: Folder, mask: Callable[[str], str] = str, seconds: float = 60
) -> Runs:
    """The three answers to a line; ``mask`` hides what differs from run to run in the streams;
    ``seconds``: FreeSurfer's time limit."""
    words, env = words_of(line)
    out, notices = [], []
    with recordings_kept(words):
        for who in ("freesurfer", "reproduce", "fix"):
            if who == "freesurfer":
                with capped(next((ROOMY[w] for w in words if w in ROOMY), None)):
                    code, *texts = official(program, words, at.where, env, seconds)
            else:
                (code, *texts), said = larmorx(program, words, at.where, env, who)
                notices.append(said)
            out.append(((code, *(mask(unclocked(t)) for t in texts)), at.written()))
    return Runs(*out, *notices)


#: The address space of one run of a FreeSurfer program: far above what the suites' largest call needs
#: (0.6 GiB, a head of floats), far below the memory box of a suite. A run that asks for more is
#: refused by the system at once; without a cap it could fill the box, and the kernel then kills it.
CAP = "4G"
#: The options by which a program asks for address space again and again and uses little of it (FS-1027).
ROOMY = {"--fix-vol-topo": "1500G"}
#: The signals a program's own fault raises: illegal instruction, abort, bus error, division by 0,
#: segmentation fault. SIGKILL is none of them: the memory box's end of a run, no answer of FreeSurfer's.
CRASHES = (4, 6, 7, 8, 11)


#: The time limit, in seconds, of a run asked once more because it did not end in the usual one.
PATIENCE = 900
#: The defects by which a FreeSurfer program never ends, or may not: FS-1021 uses a volume that was freed, and of
#: 400 runs of one line on one volume 199 crashed, 149 ended with status 0, 30 with 252 and 22 did not end.
ENDLESS = ("FS-1162", "FS-1740", "FS-1021", "FS-1842", "FS-1955", "FS-1959", "FS-2004")


@contextlib.contextmanager
def capped(size: str | None = None) -> Iterator[None]:
    """The programs started here get :data:`CAP` (or ``size``) of address space each (their runs are
    never stored in the oracle-output cache: ``official``'s policy)."""
    before = os.environ.get(address_space.ENV)
    os.environ[address_space.ENV] = size or CAP
    try:
        yield
    finally:
        if before is None:
            del os.environ[address_space.ENV]
        else:
            os.environ[address_space.ENV] = before


def ids(notices: Iterable[str]) -> list[str]:
    """The defects that notices name."""
    return [m.group() for n in notices if (m := re.search(r"\b[A-Z]+-\d+", n))]


def first_difference(mine: tuple[Answer, Files], theirs: tuple[Answer, Files]) -> str:
    """Where two answers part, in short."""
    if mine[0][0] != theirs[0][0]:
        return f"status {mine[0][0]} / {theirs[0][0]}, {mine[0][2]!r} / {theirs[0][2]!r}"
    pairs = [("out", mine[0][1], theirs[0][1]), ("err", mine[0][2], theirs[0][2])]
    if sorted(mine[1]) != sorted(theirs[1]):
        return f"files {sorted(mine[1])} / {sorted(theirs[1])}"
    pairs += [(f"file {k}", mine[1][k], theirs[1][k]) for k in theirs[1]]
    for what, a, b in pairs:
        if a != b:
            n = next((i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y),
                     min(len(a), len(b)))  # fmt: skip
            start = max(n - 30, 0)
            return f"{what} at {n}: {a[start : n + 60]!r} / {b[start : n + 60]!r}"
    return ""


def compare(
    program: str, line: str, at: Folder, *, mask: Callable[[str], str] = str,
    memory: tuple[str, ...] = (), crashes: tuple[str, ...] = (), kept: tuple[str, ...] = (), aborts: bool = False,
    near: Callable[[Files, Files], str] | None = None,
    before: bool = False, wild: tuple[str, ...] = (),
) -> tuple[str, str]:  # fmt: skip
    """What is wrong with larmorx's answers to a line (empty: nothing), and how it was compared.
    ``memory`` names the defects by which FreeSurfer answers from memory that is not the file's, ``crashes``
    those by which it crashes and larmorx ends with an error in both modes,
    ``kept`` those that larmorx names and keeps by default. ``aborts``: what FreeSurfer says when it
    aborts is compared too. ``near``: how the default's files may differ from FreeSurfer's without a
    defect named (the words for it, or an empty text when they differ by more).
    ``before``: what FreeSurfer had said before it crashed is compared too, where larmorx reproduces the crash, but for the
    defects of ``wild``: they overrun memory, and where that ends the program, and with which words, is the C library's."""
    words, env = words_of(line)
    if word := watching(program, words, env):
        # (FreeSurfer's program is not started: larmorx's answer has nothing to be compared with)
        for mode in ("reproduce", "fix"):
            larmorx(program, words, at.where, env, mode)
            at.written()
        return "", f"not asked of FreeSurfer ({word.lower()})"
    r = run(program, line, at, mask)
    if r.theirs[0][0] is None and not any(d in ENDLESS for d in ids(r.named)):
        # (no defect says that it never ends: a busy machine; asked once more with time enough)
        r = run(program, line, at, mask, PATIENCE)
    if (m := PENDING.search(r.reproduce[0][2])) and PENDING.search(r.default[0][2]):
        return "", m.group()
    code = r.theirs[0][0]
    reproduced, corrected = ids(r.said), [d for d in ids(r.named) if d not in (*NO_CHANGE, *kept)]
    if code is not None and code < 0 and -code not in CRASHES:
        return f"FreeSurfer was stopped by signal {-code}: no answer to compare", ""
    if code is None or code < 0:
        if code is None:
            # (a run over its time limit is no answer: it counts only where a defect says why it never ends)
            named = any(d in ENDLESS for d in corrected)
            problem = f"FreeSurfer did not end in its time; default: {r.default[0]}"
            return ("", "FreeSurfer never ends") if named else (problem, "")
        if r.reproduce[0][0] != 128 - code:
            if met := [d for d in reproduced if d in memory + crashes]:
                return "", f"FreeSurfer crashes ({met[0]}, the same in both modes)"
            return f"reproduce: status {r.reproduce[0][0]} / {code}, {r.reproduce[0][2]!r}", ""
        if aborts and code == -6 and r.reproduce[0][2] != r.theirs[0][2]:
            return f"at the abort: {r.reproduce[0][2]!r} / {r.theirs[0][2]!r}", ""
        if before and r.reproduce[0][1:] != r.theirs[0][1:] and not set(wild) & set(reproduced):
            ours = (code, *r.reproduce[0][1:]), {}
            return "before the crash: " + first_difference(ours, (r.theirs[0], {})), ""
        if not corrected:
            return f"default at FreeSurfer's crash: {r.default[0]} {r.named}", ""
        return "", f"FreeSurfer crashes ({corrected[0]})"
    if r.reproduce != r.theirs:
        if met := [d for d in reproduced if d in memory]:
            return "", f"memory contents ({met[0]})"
        return "reproduce: " + first_difference(r.reproduce, r.theirs), ""
    (code, out, err), files = r.theirs
    err = err.replace("\0", "")
    if r.default == ((code, out, err), files):
        return "", "the same"
    if corrected:
        return "", corrected[0]
    if near and r.default[0] == (code, out, err) and (how := near(r.default[1], files)):
        return "", how
    return "default: " + first_difference(r.default, r.theirs), ""


def compare_lines(
    program: str, lines: Iterable[str], at: Folder, how: Counter[str], **more: Any
) -> list[str]:
    """:func:`compare` of several lines (``more``: its options): what is wrong, and the count of each
    way in ``how``."""
    wrong = []
    for line in lines:
        problem, answer = compare(program, line, at, **more)
        how[answer] += 1
        if problem:
            wrong.append(f"{line!r}: {problem}".replace(str(at.where), "<DIR>"))
    return wrong


@dataclass(frozen=True)
class Lines:
    """The cases of a program that runs of lines in a folder make: chosen lines by group and seeded
    ones, each with volumes drawn for it. ``more``: the options of :func:`compare`."""

    program: str
    fill: Callable[[Path], None]
    groups: dict[str, tuple[str, list[str]]]
    #: Each tier's count of seeded lines, and their seed.
    seeded: dict[str, tuple[int, int]]
    draw: Callable[[np.random.Generator, Path], str]
    more: dict[str, Any]

    def cases(self, tier: str) -> list[Case]:
        out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in self.groups.items()]
        for t, (count, seed) in self.seeded.items():
            if in_tier(t, tier):
                what = f"{count} lines drawn with volumes made for them"
                out.append(Case(f"random-{t}", "random", what, ("random", (count, seed))))
        return out

    def run(self, case: Case, checks: CheckList) -> None:
        kind, what = case.payload
        how: Counter[str] = Counter()
        wrong: list[str] = []
        with folder(self.fill) as at:
            if kind == "lines":
                n = len(self.groups[what][1])
                wrong = compare_lines(self.program, self.groups[what][1], at, how, **self.more)
            else:
                n, seed = what
                rng = np.random.default_rng(seed)
                for _ in range(n):
                    line = self.draw(rng, at.where)
                    at.freeze()
                    wrong += compare_lines(self.program, [line], at, how, **self.more)
        checks(f"{n} lines", not wrong, metric="count", value=len(wrong), threshold=0,
               detail="; ".join(wrong[:5])[:2000])  # fmt: skip
        counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
        checks("how they compare", True, metric="lines", value=how["the same"],
               threshold="reported", detail=counts)  # fmt: skip


def folder_then(head: Path) -> str:
    """A recorded head's folder when it was recorded: its files name it (a run may have been moved
    since: ds000256's T2 head, 2026-12-24)."""
    from larmorx_validation.freesurfer.recording import Recording

    return f"{Recording(head.parents[1]).step(1).env['SUBJECTS_DIR']}/{head.name}"


def recon_all_log(head: Path) -> str:
    """recon-all's log of a recorded head, the subjects' folder as it is named now."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    return log.replace(f"{Path(folder_then(head)).parent}/", f"{head.parent}/")


def logged_calls(head: Path, program: str) -> list[list[str]]:
    """recon-all's own calls of a program on a recorded head, from its log: their arguments, the
    files of the head's ``mri`` folder by their whole names; what an option writes by its bare one, so
    that no call writes into a recording. A recording made in one folder and kept in another names its own
    files where they were: they are looked for where they are."""
    log = recon_all_log(head)
    own = head.parents[1]
    moved = re.compile(rf"^/\S*/{re.escape(own.name)}/(?=subjects/)")
    calls = re.findall(
        rf"^ ?(?:/\S*/)?{re.escape(program)} (.*(?:-|/|\.mgz).*)$", log, re.MULTILINE
    )
    out = []
    for call in calls:
        words = [moved.sub(f"{own}/", w) for w in call.split()]
        writes = written_by_options(program, words)
        words = [
            Path(w).name if i in writes else str(head / "mri" / w) if (head / "mri" / w).is_file() else w
            for i, w in enumerate(words)
        ]  # fmt: skip
        if words not in out:
            out.append(words)
    return out


def said_in_log(head: Path, program: str, last: str) -> list[str]:
    """What the recorded call of a program that writes ``last`` said (both streams), from the head's log."""
    log = recon_all_log(head)
    call = re.search(rf"(?m)^ ?(?:/\S*/)?{re.escape(program)} .*{re.escape(last)} *$", log)
    return log[call.end() :].split("@#@FSTIME", 1)[0].splitlines() if call else []


def compare_recorded(
    program: str, words: list[str], head: Path, checks: CheckList, *, mask: Callable[[str], str] = str,
    beside: dict[str, Path] | None = None, env: dict[str, str] | None = None, corrected: tuple[str, ...] = (),
) -> None:  # fmt: skip
    """larmorx's answer to one of recon-all's calls on a head (its last word the output) against the volume
    that the recording kept, in both modes, on one thread and on four: the header and every voxel; and
    what it says against the log of the recording. FreeSurfer is not run again. ``beside``: other files that
    the call writes, by their names in the words, and the recorded ones. ``env``: variables that the program
    needs beside the threads'. ``corrected``: the defects that the default corrects and the recording holds: where one
    is named, the default's volume and lines are not the recording's. No word may name a file of the
    recording that the call writes: refused before the run (:data:`WRITES`), and every recorded file among
    the words looked at after it."""
    for i in written_by_options(program, words):
        if is_recorded(words[i]):
            raise ValueError(f"{program} would write into the recording: {words[i]}")

    def end_of(volume: bytes) -> int:
        """Where a volume's tags begin (after the voxels and five numbers), with the command line of either."""
        count = int(np.prod(np.frombuffer(volume, ">i4", 7)[1:5]))
        return 284 + count * {0: 1, 1: 4, 3: 4, 4: 2}[int(np.frombuffer(volume, ">i4", 7)[5])] + 20

    kept = undated((head / "mri" / words[-1]).read_bytes())
    end = end_of(kept)
    # (files are named without this machine's folders)
    plain = [w.replace(f"{head}/mri/", "").replace(f"{head}/", "") for w in words]
    call = " ".join(re.sub(r"^/.*/freesurfer/8\.2\.0/", "$FREESURFER_HOME/", w) for w in plain)
    log = [mask(line.replace(f"{head}/mri/", "")) for line in said_in_log(head, program, Path(words[-1]).name)]  # fmt: skip
    for mode, threads in (("reproduce", 1), ("fix", 4)):
        with recordings_kept(words), folder(lambda where: None) as at:
            both = {"OMP_NUM_THREADS": str(threads), **(env or {})}
            (code, out, _), named = larmorx(program, [*words[:-1], "out.mgz"], at.where, both, mode)
            files = at.written()
        mine = files.get("out.mgz", b"")
        for name, recorded in (beside or {}).items():
            whole = undated(recorded.read_bytes())
            to = end_of(whole) if recorded.suffix in (".mgz", ".mgh") else None
            same = files.get(name, b"")[:to] == whole[:to]
            checks(f"{call} ({mode}): {recorded.name}, every byte", same)
        differ = -1
        if len(mine) >= end:
            a, b = (np.frombuffer(v[:end], np.uint8) for v in (mine, kept))
            differ = int(np.count_nonzero(a != b))
        notes = f"; {', '.join(sorted(set(ids(named))))}" if named else ""
        if mode == "fix" and (met := sorted({d for d in ids(named) if d in corrected})):
            checks(f"{call} ({mode}, {threads} threads): {', '.join(met)} corrected", code == 0,
                   metric="bytes that differ", value=differ, threshold="reported")  # fmt: skip
            continue
        checks(f"{call} ({mode}, {threads} threads): the recorded volume, every byte",
               code == 0 and differ == 0, metric="bytes that differ", value=differ, threshold=0,
               detail=f"status {code}{notes}")  # fmt: skip
        out = out.replace(f"{head}/mri/", "")
        lines = [
            mask(line.replace("out.mgz", Path(words[-1]).name))
            for line in out.splitlines()
            if not line.startswith("writing output to")
        ]
        rest = iter(log)
        missing = next((line for line in lines if line and not any(line == s for s in rest)), "")
        checks(f"{call} ({mode}): the recorded output's lines", not missing, detail=missing[:300])


#: The times that ``writers_time.py`` measured.
TIMES = (Path(__file__).resolve().parents[3]
         / "investigations" / "freesurfer-cleanroom-volumes" / "results" / "writers-time.json")  # fmt: skip


def times(program: str) -> list[str]:
    """The lines of a record on the program's time."""
    if not TIMES.exists():
        return []
    found = json.loads(TIMES.read_text(encoding="utf-8"))
    row = found["calls"].get(program)
    if row is None:
        return []
    out = ["", f"**Time** of recon-all's calls on a recorded head, 256³ voxels, one thread, the program's start, reading and "
           f"writing included (medians of {found['about']['rounds']} calls in turns; a first estimate: the machine's load was "
           f"{row['load']:.0f}):", "", "| Call | FreeSurfer, ms | larmorx, ms | processor's time |", "|---|---|---|---|"]  # fmt: skip
    for call, t in row["calls"].items():
        ratio = t["freesurfer"][1] / t["larmorx"][1]
        out.append(
            f"| `{call}` | {t['freesurfer'][0]:.0f} | {t['larmorx'][0]:.0f} | {ratio:.1f} times less |"
        )
    return out


def times_on_threads(program: str, results: str = "ants-time.json") -> list[str]:
    """The lines of a record on the time of one of the two ANTs programs (``ants_time.py``), or of
    another program's call in a file of the same form."""
    path = TIMES.with_name(results)
    if not path.exists():
        return []
    row = json.loads(path.read_text(encoding="utf-8"))["calls"].get(program)
    if row is None:
        return []
    out = ["", f"**Time** of recon-all's call on a recorded head (`{row['call']}`, 256³ voxels), in seconds, the program's start, reading and "
           f"writing included (the machine's load was {row['load']:.0f}: a first estimate unless it is near 0):", "",
           "| Threads | FreeSurfer | larmorx | FreeSurfer, processor | larmorx, processor |", "|---|---|---|---|---|"]  # fmt: skip
    for threads, t in row["threads"].items():
        a, b = t.get("freesurfer"), t["larmorx"]
        cells = [(f"{v / 1000:.2f}" if v < 1000 else f"{v / 1000:.1f}") if v else "one thread only" for v in (a and a[0], b[0], a and a[1], b[1])]  # fmt: skip
        out.append(f"| {threads} | " + " | ".join(cells) + " |")
    return out


def times_of_calls(results: str) -> list[str]:
    """The lines of a record on the time of a program's calls (``convert_time.py``'s results)."""
    path = TIMES.with_name(results)
    if not path.exists():
        return []
    found = json.loads(path.read_text(encoding="utf-8"))
    out = ["", f"**Time** of its calls on a recorded head, in seconds, the program's start, reading and writing included (a first estimate: the machine's load was "
           f"{found['load']:.0f}); FreeSurfer's program works on one thread:", "",
           "| Call | FreeSurfer | larmorx, 1 thread | 4 threads | 8 threads |", "|---|---|---|---|---|"]  # fmt: skip
    for what, row in found["calls"].items():
        cells = [row["freesurfer"][0], *(row["larmorx"][n][0] for n in ("1", "4", "8"))]
        out.append(f"| {what} | " + " | ".join(f"{v / 1000:.2f}" for v in cells) + " |")
    return out
