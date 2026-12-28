# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer 8.2.0's official programs as black boxes against a candidate: the driver of the open probes
(``validation/investigations/freesurfer-<program>-probe/compare.py``).

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code; it runs the official program and
never reads it. A probe gives its cases (:class:`Case`: a name, the words of the command line, the folder of
inputs) and the functions that make the inputs; :func:`main` runs every case in a folder of its own, the
official program by name through the oracle-output cache (one thread, ``FS_DISABLE_LANG=1``, ``SUBJECTS_DIR``
the folder itself), the candidate once per mode (``{mode}`` in its command line: ``reproduce``, FreeSurfer's
results, then ``fix``, the default). Compared: the exit status, both streams (the candidate's ``larmorx:``
notice lines set apart; what the probe masks, masked) and every file the run leaves (volumes by their
content, the times and command lines in them aside: ``same_result``).

A probe that also says how to draw a call at random (:attr:`Probe.drawn`) is tested by random testing too: one line
in :mod:`larmorx_validation.difftest.tools.freesurfer_probes` (``docs/validation/difftest.md``, "FreeSurfer's
programs").

One line per case and mode: ``SAME``; ``FIXED`` (``fix`` only: different, with a notice); else ``DIFFERS``, each
with what differs. The last line is ``COMPARE-PASS`` or ``COMPARE-FAIL <n>``.

No run of an official program has a diagnostic setting: its licence check then prints the licence file. The
driver refuses an environment with one, and the words a probe names in ``refused``.
"""

from __future__ import annotations

import argparse
import dataclasses
import hashlib
import json
import re
import shlex
import shutil
import subprocess
import tempfile
from collections.abc import Callable, Sequence
from pathlib import Path

import numpy as np

from .. import oracle_cache
from ..freesurfer_unit import FS_HOME, freesurfer_env
from ..oracle_cache.store import workspace
from .diagnostic import found
from .files import same_result

#: The recorded runs' folder in the workspace.
RUNS = "oracles/freesurfer-8.2.0/runs"


@dataclasses.dataclass(frozen=True)
class Case:
    """One call: ``words`` (``@DIR@`` the case's folder, ``@FS@`` FreeSurfer's home), run in a copy of the
    inputs ``inputs``. ``memory``: the official program prints or writes what its memory held (its run is
    not cached and only the exit status is compared with ``reproduce``). ``env``: more variables (``None``: one
    taken away). ``prepare``: changes the copy before the run. ``decided``: why the default gives another result
    without naming a defect (a decision: FS-2023, a script without FreeSurfer's folder), printed as DECIDED."""

    name: str
    words: Sequence[str]
    inputs: str = "small"
    memory: bool = False
    env: dict[str, str | None] = dataclasses.field(default_factory=dict)
    prepare: Callable[[Path], None] | None = None
    decided: str = ""


def _unmasked(text: str) -> str:
    return text


def _nothing(name: str, a: Path, b: Path) -> str | None:
    return None


@dataclasses.dataclass(frozen=True)
class Probe:
    """A program's black-box comparison."""

    program: str
    cases: Callable[[int, int], list[Case]]
    inputs: dict[str, Callable[[Path, Path], None]]
    volatile: tuple[str, ...] = ()
    mask: Callable[[str], str] = _unmasked
    refused: tuple[str, ...] = ()
    #: What the probe masks in the text files a run leaves (times, a seed from the clock).
    mask_files: Callable[[str], str] | None = None
    what_differs: Callable[[str, Path, Path], str | None] = _nothing
    #: A call at random, from the generator alone (the same call from the same generator, on any machine and
    #: without FreeSurfer): its words, or a whole :class:`Case`.
    drawn: Callable[[np.random.Generator], Case | Sequence[str]] | None = None
    #: The official program's command when it is not the program's name (an ``awk`` script).
    command: tuple[str, ...] = ()
    #: Whether only the exit status counts (with ``reproduce``) where a signal ends the official program: what it
    #: had printed into a pipe and not yet sent is lost then, and a file it was writing is cut.
    cut: bool = False


def status(code: int) -> int:
    """An exit status as a shell reports it: a process ended by signal ``n`` as ``128 + n``."""
    return 128 - code if code < 0 else code


def split_notices(text: str) -> tuple[str, list[str]]:
    """The candidate's ``larmorx:`` lines (as defect IDs, or whole) apart from the program's own text. A defect's
    line begins in the middle of one where the program's message before it has no line end."""
    keep, notes = [], []
    for ln in text.splitlines(keepends=True):
        at = 0 if ln.startswith("larmorx: ") else ln.find("larmorx: upstream defect ")
        if at != 0:
            keep.append(ln if at < 0 else ln[:at])
        if at >= 0:
            notes.append(ln[at:])
    ids = [m.group(1) for n in notes if (m := re.search(r"defect ([A-Z]+-\d+)", n))]
    return "".join(keep), sorted(set(ids)) + [n.strip() for n in notes if "defect " not in n]


def contents(d: Path) -> dict[str, str]:
    """The SHA-256 of every file of a folder."""
    return {
        str(p.relative_to(d)): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(d.rglob("*"))
        if p.is_file()
    }


def masked(text: str, probe: Probe) -> str:
    """A stream without its byte 0 and its time stamp, and what the probe masks."""
    return probe.mask(re.sub(r"TimeStamp: \S+", "TimeStamp: T", text.replace("\0", "")))


def files_of(d: Path, given: dict[str, str]) -> list[str]:
    """The files a run left: new ones, and given ones it changed."""
    return [name for name, sha in contents(d).items() if given.get(name) != sha]


def _mask_text(path: Path, mask: Callable[[str], str]) -> None:
    """A text file rewritten without what the probe masks (a binary file stays as it is)."""
    data = path.read_bytes()
    if path.name.endswith(".log"):
        # (FreeSurfer's messages end in a byte 0)
        data = data.replace(b"\0", b"")
    if b"\0" not in data:
        path.write_bytes(mask(data.decode("utf-8", "replace")).encode())


def differences(case: Case, mode: str, a: tuple, b: tuple, probe: Probe) -> list[tuple[str, str]]:
    """What differs between two results of :func:`run_side`, FreeSurfer's first: the name of the thing
    (``exit status``, ``stdout``, ``stderr``, ``files left``, ``file <name>``) and how."""
    (rc0, o0, e0, _, f0), (rc1, o1, e1, _, f1) = a, b
    # (a name that is no UTF-8 text: larmorx's have U+FFFD for each such byte, on every system)
    f0, f1 = (
        {k.encode("utf-8", "surrogateescape").decode("utf-8", "replace"): v for k, v in f.items()}
        for f in (f0, f1)
    )
    diffs = [] if rc0 == rc1 else [("exit status", f"exit {rc0} vs {rc1}")]
    endless = isinstance(rc0, str)
    if (case.memory or (probe.cut and (endless or rc0 > 128))) and mode == "reproduce":
        return diffs
    for tag, x, y in (("stdout", o0, o1), ("stderr", e0, e1)):
        if x != y:
            xl, yl = x.splitlines(), y.splitlines()
            n = next(
                (i for i, (p, q) in enumerate(zip(xl, yl, strict=False)) if p != q),
                min(len(xl), len(yl)),
            )
            diffs.append((tag, f"{tag} line {n}: {xl[n : n + 1]} vs {yl[n : n + 1]}"[:320]))
    if set(f0) != set(f1):
        diffs.append(("files left", f"files {sorted(f0)} vs {sorted(f1)}"))
    for k in sorted(set(f0) & set(f1)):
        if probe.mask_files is not None:
            _mask_text(f0[k], probe.mask_files)
            _mask_text(f1[k], probe.mask_files)
        same, why = same_result(f0[k], f1[k])
        if not same:
            diffs.append((f"file {k}", f"{k}: {probe.what_differs(k, f0[k], f1[k]) or why}"))
    return diffs


def random_case(probe: Probe, seed: int, name: str = "") -> Case:
    """The call ``probe`` draws from ``seed``."""
    if probe.drawn is None:
        raise ValueError(f"the probe of {probe.program} draws no calls")
    c = probe.drawn(np.random.default_rng(seed))
    if not isinstance(c, Case):
        c = Case("", list(c))
    return dataclasses.replace(c, name=name or f"random-{seed}")


def environment(ws: Path) -> dict[str, str]:
    """The whole environment of a run, FreeSurfer's or the candidate's: one thread, no diagnostic setting."""
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    return env


def run_side(
    probe: Probe,
    case: Case,
    candidate: Sequence[str] | None,
    inputs: Path,
    root: Path,
    ws: Path,
    timeout: float = 1800,
) -> tuple:
    """One run of ``case`` on a copy of ``inputs`` in ``root``: FreeSurfer's official program (``candidate``
    ``None``, through the oracle-output cache) or the command ``candidate``. The exit status, the two streams
    masked, the notices (none of FreeSurfer's), and the files left (moved to ``root/out-<side>``), by name."""
    fs = ws / FS_HOME
    env = {k: v for k, v in {**environment(ws), **case.env}.items() if v is not None}
    if found(probe.program, (), env):
        raise SystemExit(f"{case.name}: a diagnostic setting in the environment")
    d = root / "case"
    shutil.copytree(inputs, d)
    if case.prepare is not None:
        case.prepare(d)
    given = contents(d)
    args = [w.replace("@FS@", str(fs)).replace("@DIR@", str(d)) for w in case.words]
    if candidate is None:
        if hit := [x for x in args if x.lower() in probe.refused] + found(probe.program, args):
            raise SystemExit(f"{case.name}: the official program is never given {hit}")
        policy = oracle_cache.Policy(
            threads=1, family="freesurfer", formats="freesurfer", volatile=probe.volatile
        )
        command = [w.replace("@FS@", str(fs)) for w in probe.command] or [probe.program]
        p = oracle_cache.run(
            [*command, *args], env=env, cwd=d, outputs=[d],
            policy=policy.but_never("prints memory contents" if case.memory else ""),
            timeout=timeout, runner=f"{probe.program}-blackbox",
            inputs=sorted(q for q in d.rglob("*") if q.is_file()),
        )  # fmt: skip
    else:
        p = subprocess.run(
            [*candidate, *args], env=env, cwd=d,
            capture_output=True, text=True, errors="replace", timeout=timeout,
        )  # fmt: skip
    out, err = (t.replace(str(d), "@DIR@") for t in (p.stdout, p.stderr))
    err, notes = split_notices(err)
    for folder in [d, *(q for q in d.rglob("*") if q.is_dir())]:
        folder.chmod(0o755)
    kept = Path(tempfile.mkdtemp(prefix="out-", dir=root))
    left = files_of(d, given)
    for name in left:
        (kept / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.move(d / name, kept / name)
    shutil.rmtree(d)
    return (
        # (``None``: FreeSurfer's program did not end in its time)
        f"without an end in {timeout:.0f} s" if p.returncode is None else status(p.returncode),
        masked(out, probe),
        masked(err, probe),
        notes,
        # (a process number in a file's name is masked as in the streams)
        {probe.mask(name): kept / name for name in left},
    )


def main(probe: Probe, doc: str) -> int:
    ap = argparse.ArgumentParser(description=doc.splitlines()[0])
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only", default="", help="names (with a trailing '*': all that start so)")
    ap.add_argument("--modes", default="reproduce,fix")
    ap.add_argument("--random", type=int, default=0)
    ap.add_argument("--seed", type=int, default=100)
    ap.add_argument("--no-big", action="store_true", help="only the made inputs")
    ap.add_argument("--show", action="store_true", help="print the official program's streams")
    ap.add_argument(
        "--json",
        type=Path,
        help="write every line's comparison here (for a record's list of cases)",
    )
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    root = ws / f"oracles/inputs/fs-blackbox-{probe.program}"
    if root.exists():
        shutil.rmtree(root)
    root.mkdir(parents=True)
    only, modes = list(filter(None, a.only.split(","))), a.modes.split(",")

    def wanted(n: str) -> bool:
        return not only or any(n == o or (o.endswith("*") and n.startswith(o[:-1])) for o in only)

    cases = [c for c in probe.cases(a.random, a.seed) if wanted(c.name)]
    if a.no_big:
        cases = [c for c in cases if c.inputs != "big"]
    # (an official program never gets a diagnostic or debugging option: the case is left out, and said)
    if never := [c.name for c in cases if found(probe.program, c.words, c.env)]:
        print(f"not run, a diagnostic setting: {' '.join(never)}")
        cases = [c for c in cases if c.name not in never]
    if len({c.name for c in cases}) != len(cases):
        raise SystemExit("two cases of one name")
    for kind in sorted({c.inputs for c in cases}):
        (root / kind).mkdir()
        probe.inputs[kind](ws, root / kind)
    bad, rows = 0, []
    for case in cases:
        got = {}
        for side in ("fs", *modes):
            candidate = shlex.split(a.candidate.replace("{mode}", side)) if side != "fs" else None
            got[side] = run_side(probe, case, candidate, root / case.inputs, root, ws)
        if a.show:
            print(
                f"--- {case.name}: {' '.join(case.words)}\n{got['fs'][1]}\n--- stderr\n{got['fs'][2]}"
            )
        row = {"case": case.name, "args": list(map(str, case.words)), "inputs": case.inputs, "exit": got["fs"][0], "files": len(got["fs"][4])}  # fmt: skip
        rows.append(row)
        for mode in modes:
            notes = got[mode][3]
            diffs = [d for _, d in differences(case, mode, got["fs"], got[mode], probe)]
            verdict = "SAME" if not diffs else "FIXED" if mode == "fix" and notes else "DIFFERS"
            if verdict == "DIFFERS" and mode == "fix" and case.decided:
                verdict = f"DECIDED ({case.decided})"
            bad += verdict == "DIFFERS"
            row[mode] = {"verdict": verdict, "notices": list(notes), "differ": diffs}
            tail = f"exit {got['fs'][0]}, {len(got['fs'][4])} files; notices {notes}"
            print(
                f"{case.name} [{mode}]: {verdict} ({tail})"
                + (f": {'; '.join(diffs)}" if diffs else ""),
                flush=True,
            )
        for kept in root.glob("out-*"):
            shutil.rmtree(kept)
    shutil.rmtree(root)
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 0 if bad == 0 else 1
