# SPDX-License-Identifier: Apache-2.0
"""Parity of ``wb_command``'s commands with Connectome Workbench 2.2.1, a suite for each command
(``workbench-metric-mask``, ...).

Open to clean-room implementers: it holds command lines and the files they run on, nothing of
Workbench's source. Each line runs in a folder of small files made for it: by the official release's
program (GCC 9.4; through the oracle-output cache, one thread), then by larmorx with ``reproduce`` and by
default. Compared: the exit status, both streams and every file made or changed. Set apart: larmorx's
notices; masked: the program's own path and the outputs' ``ProgramProvenance`` (larmorx's names larmorx)
and ``WorkingDirectory``, and in volumes the date (a compressed one is compared decompressed).

A **clean room** is judged by value (:mod:`~larmorx_validation.parity.workbench_values`, ``specs/wb-command.md`` §10):
``suite_of("workbench-metric-mask", clean_room=True)`` is its suite, the same lines, drawn lines and heads.

``LARMORX_WORKBENCH_BIN`` runs another candidate (a command line: ``larmorx-gpl workbench wb_command``);
``LARMORX_WORKBENCH_ORACLE=gcc14`` compares with the build of ``scripts/build_workbench_oracle.sh``,
whose newer zlib compresses otherwise: arrays then count by their values.
"""

from __future__ import annotations

import base64
import gzip
import os
import re
import shlex
import shutil
import struct
import subprocess
import tempfile
import zlib
from collections import Counter
from collections.abc import Callable, Iterable
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import workbench_real
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite, in_tier

HOME = "oracles/workbench-2.2.1"
Answer = tuple[int, str, str, dict[str, bytes]]
#: The signals a program's own fault raises.
CRASHES = (4, 6, 7, 8, 11)
#: Defects that make Workbench's answer depend on memory it never wrote: larmorx names them in both modes,
#: and the answers may differ or not.
UNDEFINED = {"WB-15", "WB-21", "WB-22", "WB-24"}


@dataclass(frozen=True)
class Command:
    """The lines of one command. ``groups``: chosen lines by what they show; ``draw``: a line drawn with
    files made for it (``base64`` in a file's name: it holds arrays in base64 without compression,
    WB-09); ``seeded``: each tier's count of drawn lines and their seed; ``memory``: lines
    whose official run writes past its memory (it may abort), by the defect's ID; ``unlike``: lines
    larmorx answers otherwise on purpose, by the reason; ``real``: lines on the recorded heads
    (``workbench_real.py``), with ``@`` for the hemisphere; ``rounded``: the command uses ``exp`` or
    ``pow``, whose last bit larmorx rounds correctly by default and as glibc with ``reproduce``; ``series``:
    the volumes of each functional series that ``real``'s lines run on (0: on the heads)."""

    name: str
    fill: Callable[[Path], None]
    groups: dict[str, tuple[str, list[str]]]
    draw: Callable[[np.random.Generator, Path], str]
    seeded: dict[str, tuple[int, int]]
    memory: dict[str, str] = field(default_factory=dict)
    unlike: dict[str, str] = field(default_factory=dict)
    real: tuple[str, ...] = ()
    rounded: bool = False
    series: int = 0


def official() -> tuple[Path, dict[str, str]] | None:
    """The original program and the environment it needs."""
    ws = workspace()
    if ws is None:
        return None
    if os.environ.get("LARMORX_WORKBENCH_ORACLE") == "gcc14":
        program, libraries = ws / HOME / "bin/wb_command", ""
    else:
        root = ws / HOME / "official/workbench"
        program = root / "exe_linux64/wb_command"
        libraries = f"{root}/libs_linux64:{root}/libs_linux64/osmesa"
    env = {"PATH": "/usr/bin:/bin", "HOME": "/nonexistent", "LC_ALL": "C.UTF-8", "LD_LIBRARY_PATH": libraries, "OMP_NUM_THREADS": "1"}  # fmt: skip
    return (program, env) if program.exists() else None


def candidate(*, clean_room: bool = False) -> list[str] | None:
    """larmorx's command line."""
    if given := os.environ.get("LARMORX_WORKBENCH_BIN"):
        return shlex.split(given)
    root = Path(__file__).resolve().parents[4]
    if clean_room:
        here = root / "target/release/larmorx"
        found = os.environ.get("LARMORX_BIN") or (str(here) if here.exists() else shutil.which("larmorx"))  # fmt: skip
        return [found, "--implementation", "clean-room", "workbench", "wb_command"] if found else None  # fmt: skip
    here = root / "crates-gpl/target/release/larmorx-gpl"
    found = os.environ.get("LARMORX_GPL_BIN") or (str(here) if here.exists() else shutil.which("larmorx-gpl"))  # fmt: skip
    return [found, "workbench", "wb_command"] if found else None


def available(*, clean_room: bool = False) -> str:
    """Why the suite cannot run (empty: it can)."""
    if official() is None:
        return (
            "no Workbench 2.2.1 under oracles/ (scripts/build_workbench_oracle.sh --fetch-official)"
        )
    if candidate(clean_room=clean_room):
        return ""
    return "no larmorx program" if clean_room else "no larmorx-gpl program (cargo build --release in crates-gpl)"  # fmt: skip


_PROVENANCE = re.compile(
    rb"(<Name><!\[CDATA\[(?:ProgramProvenance|WorkingDirectory)\]\]></Name>\s*<Value><!\[CDATA\[).*?(\]\]></Value>)",
    re.S,
)


def _volume(content: bytes, program: str) -> bytes | None:
    """A NIfTI volume Workbench wrote (compressed or not) without its extension's date, what names the
    program there, and the sizes that depend on them; ``None`` for another file."""
    if content[:2] == b"\x1f\x8b":
        try:
            content = gzip.decompress(content)
        except (OSError, EOFError, zlib.error):
            return None
    head = int.from_bytes(content[:4], "little")
    if head not in (348, 540) or content[head : head + 4] != b"\1\0\0\0":
        return None
    at = slice(108, 112) if head == 348 else slice(168, 176)
    start = int(struct.unpack("<f" if head == 348 else "<q", content[at])[0])
    size, code = struct.unpack("<2i", content[head + 4 : head + 12])
    text = content[head + 12 : start]
    if code != 30:
        return None
    short = text.rstrip(b"\0")
    # (one zero byte at least, then zeros up to a multiple of 16)
    sizes = b"sizes %d %d" % (start - head - 4 - size, len(text) - (-(-(8 + len(short) + 1) // 16) * 16 - 8))  # fmt: skip
    short = re.sub(
        rb"<Date><!\[CDATA\[\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\]\]></Date>", b"<Date/>", short
    )
    return content[: at.start] + content[at.stop : head] + sizes + masked(short, program, False) + content[start:]  # fmt: skip


def masked(content: bytes, program: str, by_value: bool) -> bytes:
    """A file without what names the program that wrote it; ``by_value``: compressed arrays opened."""
    if (volume := _volume(content, program)) is not None:
        return volume
    content = _PROVENANCE.sub(rb"\1*\2", content).replace(program.encode(), b"wb_command")
    if not by_value:
        return content

    def opened(m: re.Match[bytes]) -> bytes:
        try:
            return b"<Data>" + zlib.decompress(base64.b64decode(m[1])).hex().encode()
        except (ValueError, zlib.error):
            return m[0]

    return re.sub(rb"<Data>([^<]*)", opened, content)


class Content(bytes):
    """A written file without what names its program (:func:`masked`), which is what ``==`` compares; ``raw``: as it
    was written."""

    raw: bytes

    @classmethod
    def of(cls, content: bytes, program: str, by_value: bool = False) -> Content:
        """The file ``content`` that ``program`` wrote."""
        found = cls(masked(content, program, by_value))
        found.raw = content
        return found


def command_writes_text(words: list[str]) -> bool:
    """Whether a line's output is no output for Workbench, which then does not check its name first."""
    return "-surface-affine-regression" in words


class Folder:
    """A folder that is made anew from its files for every run."""

    def __init__(self, fill: Callable[[Path], None], *, clean_room: bool = False) -> None:
        self.clean_room = clean_room
        self.root = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-workbench_")))
        self.given = self.root / "given"
        self.given.mkdir()
        fill(self.given)

    def run(self, words: list[str], who: str) -> tuple[Answer, list[str]]:
        """One program's answer and larmorx's notices; ``who``: ``official`` or a mode."""
        at = self.root / "run"
        shutil.copytree(self.given, at, symlinks=True)
        for p in at.rglob("*"):
            if p.is_file() and not p.is_symlink():
                os.utime(p, ns=(10**18, 10**18))
                if p.name.startswith("readonly"):
                    p.chmod(0o444)
                if p.name.startswith("closed"):
                    p.chmod(0)
        words = [w.replace("<DIR>", str(at)) for w in words]
        found = official()
        assert found is not None
        try:
            if who == "official":
                program, env = found
                argv = [str(program), *words]
                name = str(program)
                never = ""
                if any(w.startswith("drawn") for w in words):
                    never = "a line drawn with its own files"
                elif any((at / w).is_dir() and not any((at / w).iterdir()) for w in words if w):
                    never = "it may put a file in the place of a folder (WB-16)"
                elif command_writes_text(words) and any("readonly" in w for w in words):
                    never = "it replaces a file that may not be written"
                policy = oracle_cache.Policy(family="workbench", threads=1, never=never)
                p = oracle_cache.run(argv, env=env, cwd=at, outputs=[at], policy=policy, timeout=300, runner="workbench",
                                     inputs=sorted(q for q in at.rglob("*") if q.is_file() and os.access(q, os.R_OK)))  # fmt: skip
            else:
                argv = [*(candidate(clean_room=self.clean_room) or []), *words]
                name = "wb_command"
                env = {**found[1], "LARMORX_UPSTREAM_DEFECTS": who, "LD_LIBRARY_PATH": ""}
                p = subprocess.run(argv, env=env, cwd=at, capture_output=True, text=True, errors="replace", timeout=300, check=False)  # fmt: skip
            by_value = os.environ.get("LARMORX_WORKBENCH_ORACLE") == "gcc14"
            files = {
                str(q.relative_to(at)): Content.of(q.read_bytes(), name, by_value)
                for q in sorted(at.rglob("*"))
                if q.is_file() and q.stat().st_mtime_ns != 10**18 and os.access(q, os.R_OK)
            }
            files |= {str(q.relative_to(self.given)): b"gone" for q in self.given.rglob("*")
                      if q.is_file() and not (at / q.relative_to(self.given)).exists()}  # fmt: skip
        finally:
            shutil.rmtree(at)
        out, err = (
            t.replace(name, "wb_command").replace(str(at), "<DIR>") for t in (p.stdout, p.stderr)
        )
        lines = err.splitlines(True)
        notices = [s for s in lines if s.startswith("larmorx: ")]
        err = "".join(s for s in lines if not s.startswith("larmorx: "))
        return (p.returncode, out, err, files), notices

    def close(self) -> None:
        """Removes the folder."""
        shutil.rmtree(self.root)


def difference(mine: Answer, theirs: Answer) -> str:
    """Where two answers part, in short."""
    if mine[0] != theirs[0]:
        return f"status {mine[0]} / {theirs[0]}; {mine[2][-200:]!r} / {theirs[2][-200:]!r}"
    pairs: list[tuple[str, str | bytes, str | bytes]] = [
        ("out", mine[1], theirs[1]),
        ("err", mine[2], theirs[2]),
    ]
    if sorted(mine[3]) != sorted(theirs[3]):
        return f"files {sorted(mine[3])} / {sorted(theirs[3])}"
    pairs += [(f"file {k}", mine[3][k], theirs[3][k]) for k in theirs[3]]
    for what, a, b in pairs:
        if a != b:
            n = next((i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b)))  # fmt: skip
            return f"{what} at {n}: {a[max(n - 40, 0) : n + 60]!r} / {b[max(n - 40, 0) : n + 60]!r}"
    return ""


def _numbers(content: bytes) -> tuple[bytes, list[np.ndarray]]:
    """A file's numbers and what is left of it: a GIFTI file's arrays, a volume's values (its bytes in
    fours from the end), a text's words."""
    if b"<GIFTI" in content:
        try:
            arrays = [np.frombuffer(zlib.decompress(base64.b64decode(m)), "<f4") for m in re.findall(rb"<Data>([^<]*)", content)]  # fmt: skip
        except (ValueError, zlib.error):
            return content, []
        return re.sub(rb"<Data>[^<]*", b"", content), arrays
    if b"\0" in content:
        return b"", [np.frombuffer(content[len(content) % 4 :], "<f4")]
    try:
        return b"", [np.array(content.replace(b",", b" ").split(), float)]
    except ValueError:
        return content, []


def nearly(mine: Answer, theirs: Answer) -> bool:
    """Whether two answers differ in the last bits of numbers alone (a few in the seventh digit)."""
    if mine[:3] != theirs[:3] or sorted(mine[3]) != sorted(theirs[3]):
        return False
    for name, a in mine[3].items():
        b = theirs[3][name]
        if a == b:
            continue
        (rest, x), (other, y) = _numbers(a), _numbers(b)
        if rest != other or len(x) != len(y) or not x:
            return False
        limit = 2e-5 if x[0].dtype == float else 1e-6
        for p, q in zip(x, y, strict=True):
            if p.shape != q.shape:
                return False
            with np.errstate(all="ignore"):
                largest = np.abs(np.where(np.isfinite(q), q, 0)).max(initial=0)
                same = (p == q) | (np.isnan(p) & np.isnan(q)) | (np.abs(p - q) <= limit * largest)
            if not same.all():
                return False
    return True


def ids(notices: Iterable[str]) -> list[str]:
    """The defects that notices name."""
    return [m.group() for n in notices if (m := re.search(r"\bWB-\d+", n))]


def compare(command: Command, line: str, at: Folder, *, by_value: bool = False) -> tuple[str, str]:
    """What is wrong with larmorx's answers to a line (empty: nothing), and how they compare. ``by_value``: a clean
    room's answers, judged by the thresholds of the specifications (:mod:`~.workbench_values`)."""
    words = [f"-{command.name}", *shlex.split(line)] if not line.startswith("!") else shlex.split(line[1:])  # fmt: skip
    theirs, _ = at.run(words, "official")
    ties = 0

    def apart(mine: Answer) -> str:
        nonlocal ties
        if not by_value:
            return "" if mine == theirs else difference(mine, theirs)
        from larmorx_validation.parity import workbench_values

        problem, proven = workbench_values.judge(words, at.given, mine, theirs)
        ties += proven
        return problem

    same, undefined = at.run(words, "reproduce")
    default, named = at.run(words, "fix")
    code = theirs[0]
    if code < 0:
        if -code not in CRASHES:
            return f"Workbench was stopped by signal {-code}: no answer to compare", ""
        past = command.memory.get(line) or ("WB-09" if "base64" in line else "")
        if past and default[0] >= 0 and default == same:
            return "", f"Workbench crashes ({past})"
        ids_named = ids(named)
        if not ids_named or default[0] < 0 or same[0] < 0:
            return (
                f"Workbench crashes ({-code}); larmorx: {default[0]} {named} {default[2][-200:]!r}",
                "",
            )
        return "", f"Workbench crashes ({ids_named[0]})"
    if problem := apart(same):
        if (known := UNDEFINED & set(ids(undefined))) and same[0] == theirs[0]:
            return "", f"Workbench reads memory it never wrote ({', '.join(sorted(known))})"
        if line in command.unlike and same[0] > 0 and default == same:
            return "", command.unlike[line]
        return "reproduce: " + problem, ""
    # (WB-01 names an argument larmorx reads otherwise, whatever comes of it; a volume stored in a narrower type or range
    # may not show a voxel that WB-11 or WB-40 changes, nor the vertex with the largest weight that weights changed, nor a
    # mean the voxel whose bell did)
    hidden = {"WB-01"} | UNDEFINED
    if "-nifti-output-" in line or "-largest" in line:
        hidden |= {"WB-11", "WB-18", "WB-40"}
    if "-gaussian" in line:
        hidden |= {"WB-40"}
    if by_value and default == same and set(ids(named)) - hidden:
        return f"a defect named where nothing changed: {named}", ""
    if not (problem := apart(default)):
        if not by_value and set(ids(named)) - hidden:
            return f"a defect named where nothing changed: {named}", ""
        return "", f"the same but for {ties} proven ties" if ties else "the same"
    if ids(named):
        return "", "corrected (" + ", ".join(sorted(set(ids(named)))) + ")"
    if command.rounded and nearly(default, theirs):
        return "", "the same but for last bits of exp or pow (GLIBC-07)"
    return "default: " + problem, ""


def compare_lines(command: Command, lines: Iterable[str], at: Folder, how: Counter[str], *, by_value: bool = False) -> list[str]:  # fmt: skip
    """:func:`compare` of several lines: what is wrong, and the count of each way in ``how``."""
    wrong = []
    for line in lines:
        problem, answer = compare(command, line, at, by_value=by_value)
        how[answer or "wrong"] += 1
        if problem:
            wrong.append(f"{line!r}: {problem}")
    return wrong


def cases(command: Command, tier: str) -> list[Case]:
    """The suite's cases: a group of lines each, and the drawn ones."""
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in command.groups.items()]
    for t, (count, seed) in command.seeded.items():
        if in_tier(t, tier):
            out.append(Case(f"random-{t}", "random", f"{count} lines drawn with files made for them", ("random", (count, seed))))  # fmt: skip
    heads = {k: run for k, (run, _) in workbench_real.SERIES.items()} if command.series else workbench_real.HEADS  # fmt: skip
    what = f"{command.series} volumes of a functional series on its head" if command.series else "a recorded head"  # fmt: skip
    for i, head in enumerate(heads if command.real else ()):
        if in_tier("standard" if i else "smoke", tier):
            out.append(Case(f"real-{head}", "real", f"{what} ({heads[head]}), both hemispheres", ("real", head)))  # fmt: skip
    return out


def run_case(command: Command, case: Case, checks: CheckList, *, clean_room: bool = False) -> None:
    """One group of lines, or the drawn ones."""
    if why := available(clean_room=clean_room):
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    how: Counter[str] = Counter()
    if kind in ("lines", "real"):
        if kind == "real":
            if why := (workbench_real.series_unavailable if command.series else workbench_real.unavailable)(what):  # fmt: skip
                raise Outcome(SKIPPED, why)
            lines = [x.replace("@", side) for x in command.real for side in "LR"]
            at = Folder(
                lambda where: (
                    shutil.copytree(
                        workbench_real.series(what, command.series), where, dirs_exist_ok=True
                    )
                    if command.series
                    else workbench_real.fill(what, where)
                ),
                clean_room=clean_room,
            )
        else:
            lines = command.groups[what][1]
            at = Folder(command.fill, clean_room=clean_room)
        n = len(lines)
        try:
            wrong = compare_lines(command, lines, at, how, by_value=clean_room)
        finally:
            at.close()
    else:
        n, seed = what
        rng = np.random.default_rng(seed)
        wrong = []
        for _ in range(n):
            drawn: list[str] = []
            at = Folder(lambda where, drawn=drawn: drawn.append(command.draw(rng, where)), clean_room=clean_room)  # fmt: skip
            try:
                wrong += compare_lines(command, drawn, at, how, by_value=clean_room)
            finally:
                at.close()
    checks(f"{n} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()))
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def commands() -> dict[str, Command]:
    """Every command's lines, by the suite's name."""
    from larmorx_validation.parity import (
        workbench_dilate_lines,
        workbench_lines,
        workbench_mapping_lines,
        workbench_region_lines,
        workbench_resample_lines,
        workbench_surface_lines,
        workbench_volume_lines,
    )

    modules = (
        workbench_lines,
        workbench_surface_lines,
        workbench_volume_lines,
        workbench_region_lines,
        workbench_resample_lines,
        workbench_dilate_lines,
        workbench_mapping_lines,
    )
    return {f"workbench-{c.name}": c for m in modules for c in m.COMMANDS}


def suite_of(name: str, *, clean_room: bool = False) -> Suite:
    """The suite of a command; ``clean_room``: that of its clean room, judged by value."""
    command = commands()[name]
    count = sum(len(v) for _, v in command.groups.values())
    last = ", or the last bits that `exp` and `pow` move (GLIBC-07)" if command.rounded else ""
    exact = [
        ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
        ("the default", "identical, or a defect of the original named" + last),
    ]  # fmt: skip
    by_value = [
        ("exit status, messages, the files written, everything in them but the numbers of arrays", "the same content"),
        ("regions, masks, lists of vertices or voxels without data", "the same numbers"),
        ("other numbers", f"the threshold of `specs/wb-{command.name}.md`, or a proven tie (at most 1 vertex in 1,000 of a real surface)"),
        ("the default", "the same, or a defect of the original named"),
    ]  # fmt: skip
    how = "exit status, messages and every file, by value (`specs/wb-command.md` §10)" if clean_room else "exit status, both streams and every file, byte for byte"  # fmt: skip
    return Suite(
        name=f"{name}-clean-room" if clean_room else name,
        title=f"Connectome Workbench's wb_command -{command.name}",
        tool=f"larmorx workbench wb_command -{command.name} (the clean room, crates/larmorx-workbench)" if clean_room else f"larmorx-gpl workbench wb_command -{command.name} (the replica, crates-gpl/larmorx-gpl-workbench)",
        reference="Connectome Workbench 2.2.1, the official Linux build (GCC 9.4), one thread, in a folder made for the case",
        thresholds=by_value if clean_room else exact,
        cases=lambda tier: cases(command, tier),
        run_case=lambda case, checks: run_case(command, case, checks, clean_room=clean_room),
        notes="Masked: the program's own path, and in the files `ProgramProvenance` (larmorx's names larmorx, in both modes) and `WorkingDirectory`.",
        highlights=lambda results: [
            f"**Compared:** {count} chosen lines and the drawn ones; each in both modes: {how}.",
        ],
    )  # fmt: skip
