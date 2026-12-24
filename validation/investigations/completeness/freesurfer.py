# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs: what is complete and what is missing (``docs/completeness/freesurfer.md``, a line a program,
and ``freesurfer-options.md``, a row for every option, value and file format).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source for the names; the pages it writes are open:
they hold names, lines and results only).

- **The rows** come from each program's own parser (``freesurfer_options.py``): every option and alias, every word an
  option's value is compared with; for the programs that convert files, every format their name table knows; and the call
  without any option.
- **The evidence** is always a call FreeSurfer ACCEPTED (exit status 0), given to larmorx on the same inputs, both
  results compared (status, files, text: ``freesurfer_runs.py``). First the calls that are in the oracle-output cache
  (every call a probe, a suite or random testing made); then, for an alias, such a call with the other name; then the calls
  written by hand in ``freesurfer_calls.py``. A value FreeSurfer refuses proves nothing: *not shown*.
- **The clean room** is asked the same call (``--larmorx-main``, the program of the main package).

    boxed.sh 12 python -P validation/investigations/completeness/freesurfer.py --larmorx <larmorx-freesurfer> \\
        [--larmorx-main <larmorx>] [--jobs 3] [--only mri_fill,...] [--write] [--list-open] [--state <folder>]

``--state`` keeps the results of a build between runs (by the program's SHA-256), so that a second run asks only what is
new; about twenty minutes without it.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import hashlib
import json
import re
import shutil
import subprocess
import threading
import time
from pathlib import Path

import freesurfer_calls as calls
import freesurfer_options as options
import freesurfer_runs as runs
import freesurfer_table as page
from larmorx_validation.freesurfer import blackbox
from larmorx_validation.oracle_cache.store import workspace

SOURCE = "tags/freesurfer-8.2.0"
OUT = Path("docs/completeness")
#: Names that only print something and stop: asked alone, their text is the result (FreeSurfer ends with 1 after its help).
PRINTS = {"help", "usage", "?", "h", "u", "version", "all-info", "v"}
TRIES = 6


def source_of(tree: Path, program: str) -> Path:
    """The file that holds a program's parser."""
    if program in calls.SOURCES:
        return tree / calls.SOURCES[program]
    for pattern in (
        f"{program}/{program}.c*",
        f"scripts/{program}",
        f"*/{program}.c*",
        f"*/{program}",
    ):
        for q in sorted(tree.glob(pattern)):
            if q.is_file():
                return q
    raise SystemExit(f"no source of {program}")


@dataclasses.dataclass
class Item:
    """A row to be: what it is, the test a call must pass to prove it, the names of its aliases."""

    program: str
    section: str
    item: str
    where: str
    names: tuple[str, ...] = ()  # one of these words in the call
    value: str = ""  # followed by this word
    aliases: tuple[str, ...] = ()
    fold: bool = False  # the parser ignores the case
    diagnostic: bool = False

    def proves(self, words: list[str]) -> bool:
        if not self.names:
            return True
        low = (lambda w: w.lower()) if self.fold else (lambda w: w)
        ws, ns = [low(w) for w in words], {low(n) for n in self.names}
        for i, w in enumerate(ws):
            if w in ns and (
                not self.value or (i + 1 < len(ws) and ws[i + 1].lower() == self.value.lower())
            ):
                return True
        return False


class Judge:
    """Calls and what became of them."""

    def __init__(self, a: argparse.Namespace, ws: Path) -> None:
        self.a, self.ws = a, ws
        self.work = Path(a.state) if a.state else ws / "oracles/inputs/completeness-freesurfer"
        self.work.mkdir(parents=True, exist_ok=True)
        self.store = runs.store()
        self.index: dict[str, list[runs.Call]] = {}
        self.lock = threading.Lock()
        self.memo: dict[str, list] = {}
        self.shas = {}
        for n in ("larmorx", "larmorx_main"):
            p = getattr(a, n)
            self.shas[n] = hashlib.sha256(p.read_bytes()).hexdigest()[:16] if p else ""
        self.saved = self.work / f"memo-{self.shas['larmorx']}-{self.shas['larmorx_main']}.json"
        if a.state and self.saved.is_file():
            self.memo = json.loads(self.saved.read_text(encoding="utf-8"))
        self.clean = clean_programs(a.larmorx_main) if a.larmorx_main else set()

    def save(self) -> None:
        if self.a.state:
            with self.lock:
                self.saved.write_text(json.dumps(self.memo), encoding="utf-8")

    def once(self, key: str, what) -> list:
        with self.lock:
            if key in self.memo:
                return self.memo[key]
        got = what()
        with self.lock:
            self.memo[key] = got
        return got

    def candidate(self, which: str) -> list[str]:
        if which == "replica":
            return [str(self.a.larmorx), "--upstream-defects", "reproduce", "freesurfer"]
        return [str(self.a.larmorx_main), "--implementation", "clean-room", "freesurfer"]

    def cached(
        self, call: runs.Call, program: str, swap: tuple[str, str] | None, which: str = "replica"
    ) -> list:
        """``[FreeSurfer's status, what differs, what of the text, larmorx's last line, how near]``."""

        def ask() -> list:
            r = runs.Replays(self.store, self.work)
            exe = self.ws / blackbox.FS_HOME / "bin" / program
            try:
                fs, lx, _ = r.run(call, program, self.candidate(which), self.a.timeout, swap, exe)
            except subprocess.TimeoutExpired:
                return [0, [f"more than {self.a.timeout:.0f} s"], [], "", ""]
            except Exception as e:  # an input the cache does not hold: another call is asked
                return [-1, [f"{type(e).__name__}: {str(e)[:120]}"], [], "", ""]
            return [fs.code, *r.last, last_line(lx), r.near]

        return self.once(f"{which}:{call.key}:{swap or ''}", ask)

    def by_hand(self, program: str, call: calls.Hand, which: str = "replica") -> list:
        def ask() -> list:
            probe = blackbox.Probe(program=program, cases=lambda *_: [], inputs={}, refused=calls.REFUSED,
                                   command=calls.COMMANDS.get(program, ()))  # fmt: skip
            case = blackbox.Case("row", call.words, env=dict(call.env), memory=call.memory)
            folder = self.inputs(call.inputs)
            top = Path(runs.tempfile.mkdtemp(dir=self.work, prefix="h_"))
            try:
                fs = blackbox.run_side(
                    probe, case, None, folder, top, self.ws, timeout=self.a.timeout
                )
                lx = blackbox.run_side(probe, case, [*self.candidate(which), program], folder, top, self.ws,
                                       timeout=self.a.timeout)  # fmt: skip
                a = runs.Side(fs[0], fs[1], fs[2], runs.named(fs[4]))
                b = runs.Side(lx[0], lx[1], lx[2], runs.named(lx[4]), lx[3])
                bad, said = runs.compared(a, b)
                if call.memory:
                    bad, said = ([] if a.code == b.code else bad[:1]), []
                return [
                    fs[0],
                    bad,
                    said,
                    last_line(b if which != "replica" or fs[0] == 0 else a),
                    runs.how_near(a, b),
                ]
            except subprocess.TimeoutExpired:
                return [0, [f"more than {self.a.timeout:.0f} s"], [], "", ""]
            finally:
                shutil.rmtree(top, ignore_errors=True)

        return self.once(f"{which}:hand:{program}:{call.inputs}:{call.words}:{call.env}", ask)

    def inputs(self, kind: str) -> Path:
        with self.lock:
            d = self.work / f"in-{kind}"
            if not d.is_dir():
                tmp = self.work / f"making-{kind}"
                shutil.rmtree(tmp, ignore_errors=True)
                tmp.mkdir()
                calls.INPUTS[kind](self.ws, tmp)
                tmp.rename(d)
            return d

    def judge(self, i: Item) -> page.Row:
        """One row."""

        def row(state: str, detail: str, clean: tuple[str, str] = ("", "")) -> page.Row:
            return page.Row(i.program, i.section, i.item, i.where, state, detail, *clean)

        has_clean = i.program in self.clean
        nobody = ("not asked", "") if has_clean else ("", "")
        if i.diagnostic:
            return row("diagnostic", "")
        name = i.names[0] if i.names else ""
        refusal, worst = "", None
        mine = [
            c for c in self.index.get(i.program, []) if c.code == 0 and c.seconds < self.a.seconds
        ]
        # the plainest call first: one that writes something, with few options, quick
        order = lambda c: (c.outputs == 0, sum(w.startswith("-") for w in c.words), c.seconds)  # noqa: E731
        pool = [
            (c, None) for c in sorted((c for c in mine if i.proves(c.words)), key=order)[:TRIES]
        ]
        for other in i.aliases:
            it = dataclasses.replace(i, names=(other,))
            found = sorted((c for c in mine if it.proves(c.words)), key=order)[:2]
            pool += [
                (c, (next(w for w in c.words if w.lower() == other.lower()), name)) for c in found
            ]
        for c, swap in pool:
            code, bad, said, line, near = self.cached(c, i.program, swap)
            text = (
                c.command if swap is None else c.command.replace(f" {swap[0]} ", f" {swap[1]} ", 1)
            )
            if code != 0:
                refusal = refusal or line
                continue
            if not bad and not said:
                return row(
                    "same",
                    shown(text),
                    self.ask_clean(i.program, c, swap) if has_clean else ("", ""),
                )
            worst = worst or (text, bad or said, line)
        hand = [h for h in calls.CALLS.get(i.program, ()) if i.proves(list(h.words))]
        if not hand and name.lstrip("-").lower() in PRINTS:
            hand = [calls.Hand("nothing", (name,), prints=True)]
        for h in hand:
            code, bad, said, line, near = self.by_hand(i.program, h)
            text = f"{i.program} {' '.join(h.words)}"
            if code != 0 and not h.prints:
                refusal = f"exit {code}: {line}"
                continue
            if not bad and not said:
                clean = ("", "")
                if has_clean:
                    clean = clean_state(self.by_hand(i.program, h, "clean"))
                return row("same", shown(text) + (" (prints and stops)" if h.prints else ""), clean)
            worst = worst or (text, bad or said, line)
        if worst is not None:
            text, bad, line = worst
            if m := re.search(r"[^:]*(?:not ported yet|is not supported)[^:]*", line):
                return row("refused", f"{m[0].strip()} ({shown(text)})", nobody)
            return row("differs", f"{'; '.join(bad)[:260]} ({shown(text)})", nobody)
        dead = calls.DEAD.get(i.program, {}).get(name if not i.value else f"{name} {i.value}")
        if dead:
            return row("dead", dead, nobody)
        if refusal:
            return row("not shown", refusal[:200], nobody)
        return row("not shown", "no call tried", nobody)

    def ask_clean(
        self, program: str, c: runs.Call, swap: tuple[str, str] | None
    ) -> tuple[str, str]:
        return clean_state(self.cached(c, program, swap, "clean"))


def clean_state(got: list) -> tuple[str, str]:
    code, bad, said, line, near = got
    if not bad and not said:
        return "same", ""
    if any(b.startswith(("exit", "files missing", "more than")) for b in bad):
        no = re.search(r"not (?:supported|ported|implemented|available)|does not|has no|yet", line)
        return ("refused" if no else "fails"), line[:140]
    if not bad:
        return "near", "the same files, other messages"
    return "near", near or bad[0][:140]


def last_line(s: runs.Side) -> str:
    lines = [ln for ln in (s.out + "\n" + s.err).splitlines() if ln.strip() and " ru_" not in ln]
    return (
        re.sub(r"(?<![\w.])/(?:[A-Za-z0-9._+~-]+/)+", "", lines[-1].strip())[:200] if lines else ""
    )


def shown(text: str) -> str:
    """A call as the page shows it: the folders left out."""
    text = re.sub(r"(?:~|(?<![\w.]))/(?:[A-Za-z0-9._+~-]+/)+", "", text)
    return f"`{text[:150]}{'...' if len(text) > 150 else ''}`"


def clean_programs(main: Path) -> set[str]:
    """The FreeSurfer programs the main package has a clean room of (its own help says which)."""
    got = set()
    for p in calls.ORDER:
        r = subprocess.run([str(main), "--implementation", "clean-room", "freesurfer", p], capture_output=True, text=True,
                           timeout=60, env={"PATH": "/usr/bin:/bin"}, check=False)  # fmt: skip
        if not re.search(
            r"clean.room.*(?:not|no )|no clean.room|unknown program|has only",
            r.stderr + r.stdout,
            re.I,
        ):
            got.add(p)
    return got


def items_of(program: str, source: Path) -> list[Item]:
    """The rows of a program."""
    out = [Item(program, "the call itself", "the call without the options below", f"{source.name}")]
    fold = source.suffix in (".cpp", ".c")
    raw = source.read_text(encoding="utf-8", errors="replace").split("\n")
    opts = options.options_of(source)
    for o in opts:
        takes = f" ({', '.join(o.takes)})" if o.takes else ""
        body = "\n".join(raw[o.line - 1 : o.line + 6])
        diag = bool(re.search(r"\bGdiag(?:_no)?\s*[|]?=(?!=)", body)) and not re.search(
            r"no.?diag", body[:80]
        )
        for n in o.names:
            rest = tuple(x for x in o.names if x != n)
            out.append(Item(program, "options", f"`{n}`{takes}", f"{source.name}:{o.line}", (n,), "", rest, fold,
                            diag or "diag" in n.lower()))  # fmt: skip
    for o, word, line in options.words_of(source, opts):
        out.append(
            Item(
                program,
                "values",
                f"`{o.names[0]} {word}`",
                f"{source.name}:{line}",
                o.names,
                word,
                (),
                fold,
            )
        )
    out += [Item(program, *x) for x in calls.more_items(program, source)]
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--larmorx", type=Path, required=True)
    ap.add_argument("--larmorx-main", type=Path)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--only", default="")
    ap.add_argument("--timeout", type=float, default=300)
    ap.add_argument(
        "--seconds", type=float, default=30, help="calls FreeSurfer took longer for are left aside"
    )
    ap.add_argument("--state", type=Path)
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--list-open", action="store_true")
    a = ap.parse_args()
    a.larmorx = a.larmorx.resolve()
    if a.larmorx_main:
        a.larmorx_main = a.larmorx_main.resolve()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    runs.clean_environment()
    j = Judge(a, ws)
    programs = [p for p in calls.ORDER if not a.only or p in a.only.split(",")]
    saved = j.work / "index.json" if a.state else None
    j.index = runs.index(j.store, set(calls.ORDER), saved)
    rows: list[page.Row] = []
    t = time.time()
    with concurrent.futures.ThreadPoolExecutor(a.jobs) as pool:
        for p in programs:
            mine = list(pool.map(j.judge, items_of(p, source_of(ws / SOURCE, p))))
            rows += mine
            n = {s: sum(r.state == s for r in mine) for s in page.STATES}
            print(p, {k: v for k, v in n.items() if v}, f"{time.time() - t:.0f} s", flush=True)
            j.save()
            if a.list_open:
                for r in mine:
                    if page.STATES[r.state][0] is False:
                        print(f"    {r.state}: {r.item} [{r.where}] {r.detail[:300]}")
                    elif r.clean and not page.CLEAN[r.clean][0]:
                        print(f"    clean room {r.clean}: {r.item} {r.clean_detail[:200]}")
    if a.write:
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "freesurfer.md").write_text(
            page.front(rows, calls.ORDER, calls.INTRO, calls.untouched(ws)), encoding="utf-8"
        )
        (OUT / "freesurfer-options.md").write_text(
            page.details(rows, calls.ORDER, calls.INTRO_OPTIONS), encoding="utf-8"
        )
    if not a.state:
        shutil.rmtree(j.work, ignore_errors=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
