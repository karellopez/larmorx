# SPDX-License-Identifier: Apache-2.0
"""The runs behind FreeSurfer's completeness table: calls FreeSurfer accepted, taken from the oracle-output cache (every
call a probe, a suite or random testing ever made of an official program is there, with its inputs and what it wrote)
and given to larmorx on the same inputs; and calls made here by hand, run by both.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (like everything the table is made from, it names the options of the
source; the pages it feeds are open).
"""

from __future__ import annotations

import contextlib
import dataclasses
import json
import os
import re
import shlex
import shutil
import subprocess
import tempfile
from collections import defaultdict
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer.blackbox import split_notices, status
from larmorx_validation.freesurfer.files import Context, compare, kind_of, mask_text
from larmorx_validation.oracle_cache import core, rerun
from larmorx_validation.oracle_cache.store import Store

#: The lines of `getrusage` many programs end with.
USAGE = r"\b(?:ru_\w+|[us]timesec|elapsedtime\w*)\s+\S+"
#: What changes from run to run in a program's messages beyond ``files.LOG_MASKS``: a process number, the peak
#: memory, the kernel, a clock seed, the processor time.
MASKS = (
    r"(?<=PlatformVersion: )\S+", r"(?<=TimeStamp: )\S+", r"(?i)(?<=seed )\d{9,}", r"(?i)(?<=seed: )\d{9,}",
    r"(?<=ppid )\d+", r"(?<=SynthSeed  )\d+", r"(?<=mri_dtrans )\S+", r"(?<=distance volumes t=)\S+", r"(?m)(?<=\bt = )[\d.e+-]+$", r"(?<=vno = 0, t = )[\d.e+-]+", r"(?m)(?<=^valid   : )-?\d+", USAGE, r"(?i)(?<=heap usage = )\d+", r"(?i)\d+\.\d+ (?=sec|min|ms|msec|hours)", r"(?m)^(?:real|user|sys)\s.*$", r"(?<=\()\d+ (?=ms)",
)  # fmt: skip


@dataclasses.dataclass
class Call:
    """A call of the cache: its entry's key, the words, how long FreeSurfer took, how much it wrote and read."""

    key: str
    words: list[str]
    seconds: float
    outputs: int
    code: int
    command: str


#: The files of a call an added option may name.
KINDS = {
    "@vol@": r"\.(mgz|mgh|nii|nii\.gz)$",
    "@gca@": r"\.gca$",
    "@lta@": r"\.(lta|xfm|m3z)$",
    "@surf@": r"(^|/)[lr]h\.[a-z]+$",
}


@dataclasses.dataclass(frozen=True)
class Edit:
    """A call changed: a word replaced by another (an alias), and words put before the first (one more option) or, with
    ``end``, after the last."""

    old: str = ""
    new: str = ""
    more: tuple[str, ...] = ()
    end: bool = False

    def of(
        self, words: list[str], folder: Path | None = None, texts: dict[str, str] | None = None
    ) -> list[str]:
        """The changed words. ``@vol@``, ``@gca@``, ``@lta@``, ``@surf@`` stand for the first file of that kind among
        the call's own; ``+name`` for a small text file written into ``folder``."""
        words = [self.new if self.old and w == self.old else w for w in words]
        more = []
        for m in self.more:
            if m in KINDS and folder is not None:
                pattern = re.compile(KINDS[m])
                hit = [w for w in words if pattern.search(w) and (folder / w).is_file()]
                if not hit:
                    raise LookupError(f"the call has no {m}")
                m = hit[0]
            elif m.startswith("+") and folder is not None:
                (folder / m[1:]).write_text((texts or {})[m[1:]], encoding="utf-8")
                m = "./" + m[1:]
            more.append(m)
        return [*words, *more] if self.end else [*more, *words]


def index(store: Store, programs: set[str], saved: Path | None = None) -> dict[str, list[Call]]:
    """Every call of ``programs`` in the cache, by program; kept in ``saved`` (a cache of 60,000 calls takes a minute)."""
    if saved is not None and saved.is_file():
        raw = json.loads(saved.read_text(encoding="utf-8"))
        return {p: [Call(**c) for c in v] for p, v in raw.items()}
    out: dict[str, list[Call]] = defaultdict(list)
    for f in sorted((store.root / "entries").glob("*/*.json")):
        try:
            e = json.loads(f.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        p = e.get("parts", {}).get("oracle", {}).get("program")
        if (
            e.get("policy", {}).get("family") != "freesurfer"
            or p not in programs
            or e.get("disputed")
            or e.get("runner") == "completeness"  # (this table's own changed calls)
        ):
            continue
        r = e["result"]
        out[p].append(
            Call(
                e["key"],
                e["parts"]["args"],
                float(e.get("seconds") or 0),
                len(r["outputs"]),
                r["returncode"],
                e["command"],
            )
        )
    if saved is not None:
        saved.write_text(
            json.dumps({p: [vars(c) for c in v] for p, v in out.items()}), encoding="utf-8"
        )
    return out


@dataclasses.dataclass
class Side:
    """One program's run: its exit status, its two streams, the files it wrote or changed, larmorx's notices."""

    code: int
    out: str
    err: str
    files: dict[str, Path]
    notices: list[str] = dataclasses.field(default_factory=list)


#: What FreeSurfer prints from memory it never set, by program: the line's pattern, the defect's number. The rest of
#: the line is compared.
MEMORY_LINES: dict[str, tuple[tuple[str, str], ...]] = {
    "mri_watershed": ((r"(?s)(?<=main basin size=) *\d+( voxels.*?\n *= )*\d+ mmm3 = *[\d.]+ cm3", "FS-1656"),
                      (r"(?<=main basin size=) *\d+", "FS-1656")),
    "mri_surf2volseg": ((r"(?m)(?<=^RelabelSegVox\(\): ).*$", "FS-1954"),),
    "mri_normalize": ((r"(?<=valley at )[ \d.-]+\([ \d.-]+\)", "FS-597"),),
}  # fmt: skip


def _masked(text: str, volatile: tuple = (), program: str = "") -> list[str]:
    text = text.replace("\0", "")
    for p, _ in MEMORY_LINES.get(program, ()):
        text = re.sub(p, "(memory)", text)
    text = mask_text(text, Context(any_directory=True), 0, log=True)
    if program:
        text = text.replace(f"{{DIR}}/{program}", program)
    text = re.sub(r"\{DIR\}/(?:case|cwd)\b", "{CWD}", text)
    for p in MASKS:
        text = re.sub(p, "…", text)
    for v in volatile:
        pattern, repl = v if isinstance(v, tuple | list) else (v, "…")
        with contextlib.suppress(re.error):
            text = re.sub(pattern, repl, text)
    return [re.sub(r"\s+…", " …", ln).rstrip() for ln in text.splitlines() if ln.strip()]


def compared(
    fs: Side, lx: Side, volatile: tuple = (), program: str = ""
) -> tuple[list[str], list[str]]:
    """What differs between two runs: in the result (the exit status, the files), and in the messages."""
    bad = [] if fs.code == lx.code else [f"exit {fs.code}, larmorx {lx.code}"]
    if set(fs.files) != set(lx.files):
        gone, more = sorted(set(fs.files) - set(lx.files)), sorted(set(lx.files) - set(fs.files))
        bad.append(
            "files"
            + (f" missing {gone[:4]}" if gone else "")
            + (f" more {more[:4]}" if more else "")
        )
    for name in sorted(set(fs.files) & set(lx.files)):
        c = compare(
            fs.files[name], lx.files[name], Context(any_directory=True), name=Path(name).name
        )
        if not c.same and kind_of(name, b"") != "log":
            a, b = (x.files[name].read_bytes() for x in (fs, lx))
            if b"\0" in a or _masked(a.decode("utf-8", "replace"), volatile, program) != _masked(
                b.decode("utf-8", "replace"), volatile, program
            ):
                bad.append(f"{name}: {c.detail}"[:200])
    said = []
    for tag, x, y in (("standard output", fs.out, lx.out), ("standard error", fs.err, lx.err)):
        a, b = _masked(x, volatile, program), _masked(y, volatile, program)
        if a != b:
            k = next(
                (i for i, (p, q) in enumerate(zip(a, b, strict=False)) if p != q),
                min(len(a), len(b)),
            )
            said.append(f"{tag}, line {k + 1}: {a[k : k + 1]}, larmorx {b[k : k + 1]}"[:240])
    return bad, said


def named(files: dict[str, Path]) -> dict[str, Path]:
    """Files under names without the day or a process number in them."""
    return {_undated(n): p for n, p in files.items()}


def _undated(name: str) -> str:
    name = re.sub(r"Y\d{4}\.M\d\d\.D\d\d\.H\d\d\.M\d\d", "DATE", name)
    name = re.sub(r"(?<![\w.])tmp\.[A-Za-z0-9]{6}(?![A-Za-z0-9])", "tmp.X", name)
    return re.sub(r"(?<=\.)\d{3,}(?=[./]|$)", "N", name)


def _keep(changed: dict[str, Path], to: Path) -> dict[str, Path]:
    out = {}
    for name, p in changed.items():
        if not p.is_file():
            continue
        q = to / re.sub(r"[^\w.+-]", "_", name)
        shutil.copyfile(p, q)
        out[_undated(name)] = q
    return out


def official_run(
    argv: list[str],
    env: dict[str, str],
    cwd: Path,
    prep: rerun.Prepared,
    entry: dict,
    timeout: float,
):
    """An official program run (through the cache), never with a diagnostic setting."""
    if any("diag" in w.lower() for w in argv[1:]) or any(k.startswith("DIAG") for k in env):
        raise ValueError("a diagnostic setting is never given to an official program")
    folders = [p for n, p in prep.places if p.is_dir()]
    files = sorted({q for d in folders for q in d.rglob("*") if q.is_file()})
    policy = entry.get("policy", {})
    core.begin_case("completeness")
    return oracle_cache.run(
        argv, env=env, cwd=cwd, outputs=folders, inputs=files, timeout=timeout, runner="completeness",
        policy=oracle_cache.Policy(
            threads=1, family="freesurfer", formats="freesurfer",
            volatile=(USAGE, *(tuple(v) if isinstance(v, list) else v for v in policy.get("volatile", ()))),
        ),
    )  # fmt: skip


def _named(entry: dict, prep: rerun.Prepared, values: dict[str, str]) -> None:
    """The inputs that lay outside the run's folders under the names the call gave them (a report may print them):
    the cache keeps an input's content and suffix only, the call's text its name."""
    words = shlex.split(entry["command"])[1:]
    args = entry["parts"]["args"]
    if len(words) != len(args):
        return
    for a, w in zip(args, words, strict=True):
        m = re.fullmatch(r"\{in(\d+)\}", a)
        if m is None or not Path(values[f"in{m[1]}"]).is_absolute():
            continue
        item, at = entry["inputs"][int(m[1])], Path(values[f"in{m[1]}"])
        name = Path(w).name
        if (
            item.get("at")
            or item.get("companions")
            or not name
            or not at.is_file()
            or not name.endswith(item["suffix"])
        ):
            continue
        new = at.with_name(name)
        at.rename(new)
        values[f"in{m[1]}"] = str(new)
        prep.inputs[int(m[1])] = dataclasses.replace(prep.inputs[int(m[1])], path=new)


def _folders(entry: dict, prep: rerun.Prepared) -> None:
    """The folders the run wrote in, where the cache did not keep them (an empty folder is no input)."""
    for o in entry["result"]["outputs"]:
        with contextlib.suppress(KeyError):
            core._resolve_place(prep, o["place"], o["path"]).parent.mkdir(
                parents=True, exist_ok=True
            )


def _nested(entry: dict, values: dict[str, str], cwd: Path) -> None:
    """The folders of a call inside its working folder: the cache keeps each as a place of its own (``w/a.ae``: the place
    ``w``) and lays it out beside the working folder; a link of its name leads there."""

    def link(head: str, target: Path) -> None:
        path = cwd / head
        if (
            not head
            or head == "."
            or path.is_symlink()
            or path == target
            or ".." in Path(head).parts
        ):
            return
        if path.is_dir() and not any(path.iterdir()):
            path.rmdir()
        if not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.symlink_to(target, target_is_directory=True)
            return
        for q in target.rglob("*"):
            to = path / q.relative_to(target)
            if q.is_file() and not to.exists():
                to.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(q, to)

    for item in entry["inputs"]:
        name, at = item.get("relative"), item.get("at") or ""
        m = re.match(r"\{(\w+)\}/(.*)", at)
        if name and m and m[1] != "cwd" and name.endswith("/" + m[2]):
            link(name[: -len(m[2]) - 1], Path(values[m[1]]))
    for place in entry["places"]:
        b = place.get("basename", "")
        named = any(w == b or w.startswith(b + "/") for w in entry["template"]) if b else False
        if place["kind"] == "directory" and place["name"] != "cwd" and named:
            link(b, Path(values[place["name"]]))


class Replays:
    """Calls of the cache given to a candidate (a command that ends before the program's name)."""

    def __init__(self, store: Store, work: Path, texts: dict[str, str] | None = None) -> None:
        self.store, self.work, self.texts = store, work, texts

    def run(self, call: Call, program: str, candidate: list[str], timeout: float,
            edit: Edit | None = None, official: Path | None = None, again: bool = False) -> tuple[Side, Side, tuple]:  # fmt: skip
        """FreeSurfer's side, the candidate's, and what the entry says changes from run to run. ``edit``: other words
        for the call, on its inputs, which FreeSurfer (``official``) then runs too. ``again``: where larmorx's result is not the
        stored one, FreeSurfer runs once more (``self.varies`` says what that showed)."""
        entry = self.store.read(call.key)
        if entry is None:
            raise LookupError(call.key)
        with tempfile.TemporaryDirectory(dir=self.work, prefix="r_") as t:
            top = Path(t)

            def one(side: str) -> Side:
                root = top / "run"
                root.mkdir()
                prep, values = rerun._layout(self.store, entry, root)
                _named(entry, prep, values)
                _folders(entry, prep)
                args = [rerun._fill(a, values) for a in entry["template"]]
                env = {k: rerun._fill(v, values) for k, v in entry.get("rerun_env", {}).items()}
                env.setdefault("USER", "probe")
                env.setdefault("HOME", str(prep.home) if getattr(prep, "home", None) else str(root))
                cwd = Path(values["cwd"]) if entry["parts"].get("cwd") else root
                if entry["parts"].get("cwd"):
                    _nested(entry, values, cwd)
                if edit is not None:
                    args = edit.of(args, cwd, self.texts)
                before = core._snapshot(prep)
                keep = top / side
                keep.mkdir()
                if side == "freesurfer" and edit is None:
                    done = core._replay(self.store, entry, prep, args)
                elif side == "official":
                    if any("diag" in w.lower() for w in args):
                        raise ValueError(
                            "a diagnostic setting is never given to an official program"
                        )
                    done = core._execute([str(official), *args], env, cwd, timeout)
                elif side == "freesurfer":
                    done = official_run(
                        [
                            official.name
                            if shutil.which(official.name, path=env.get("PATH"))
                            else str(official),
                            *args,
                        ],
                        env,
                        cwd,
                        prep,
                        entry,
                        timeout,
                    )
                else:
                    p = subprocess.run(
                        [*candidate, program, *args],
                        env=env,
                        cwd=cwd,
                        capture_output=True,
                        timeout=timeout,
                    )
                    done = core.Completed([], p.returncode, p.stdout, p.stderr)
                if done.timed_out:
                    raise TimeoutError(f"{side}: more than {timeout:.0f} s")
                code, out, err = done.returncode, done.stdout, done.stderr
                written, _ = core._changes(prep, before)
                files = _keep({"/".join(core._place_of(prep, q)): q for q in written}, keep)
                text, notes = split_notices(err)
                done_side = Side(status(code), out, text, files, notes)
                for d in [root, *(q for q in root.rglob("*") if q.is_dir() and not q.is_symlink())]:
                    d.chmod(0o755)
                shutil.rmtree(root)
                return done_side

            volatile = tuple(entry.get("policy", {}).get("volatile", ()))
            name = Path(program).name
            fs, lx = one("freesurfer"), one("larmorx")
            self.last = compared(fs, lx, volatile, name)
            self.near = how_near(fs, lx)
            self.varies = ""
            if (
                official is not None
                and edit is None
                and again
                and any(self.last)
                and fs.code == lx.code == 0
            ):
                # does FreeSurfer itself still give what is stored? Some results change from run to run (a seed from the
                # clock, memory never set)
                now = one("official")
                if not any(compared(now, lx, volatile, name)):
                    self.last, self.varies = (
                        ([], []),
                        "[FreeSurfer's result now; its stored one was another]",
                    )
                elif any(compared(fs, now, volatile, name)):
                    self.varies = "FreeSurfer's own result changes from run to run"
            return fs, lx, volatile


def how_near(fs: Side, lx: Side) -> str:
    """For a clean room, judged by how near it comes: the files both wrote, the volumes' voxels that differ."""
    said = []
    for name in sorted(set(fs.files) & set(lx.files)):
        a, b = fs.files[name], lx.files[name]
        if not re.search(r"\.(mgz|mgh|nii|nii\.gz)$", name):
            continue
        try:
            x, y = (np.asanyarray(nb.load(p).dataobj, dtype=np.float64) for p in (a, b))
        except Exception:  # a file nibabel does not read
            continue
        if x.shape != y.shape:
            said.append(f"{name}: another grid")
            continue
        d = np.abs(x - y)
        n = int(np.count_nonzero(~(d == 0)))
        said.append(
            f"{name}: {100 * n / max(1, d.size):.3g} % of the voxels differ, by {np.nanmax(d, initial=0):.3g} at most"
        )
    return "; ".join(said)[:200]


def store() -> Store:
    where = oracle_cache.store.location()
    return Store(where)


def clean_environment() -> None:
    """No diagnostic setting reaches an official program: its licence check would print the licence file."""
    for k in list(os.environ):
        if k.startswith("DIAG"):
            del os.environ[k]
