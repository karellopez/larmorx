# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's programs: what is complete and what is missing (``docs/completeness/freesurfer.md``, a line a program,
and ``docs/completeness/freesurfer/<program>.md``, a row for every option, value and file format).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it reads FreeSurfer's source for the names; the pages it writes are open:
they hold names, lines and results only).

- **The rows** come from each program's own parser (``freesurfer_options.py``): every option and alias, every word an
  option's value is compared with; for the programs that convert files, every format their name table knows; and the call
  without any option.
- **The evidence** is always a call FreeSurfer ACCEPTED (exit status 0), given to larmorx on the same inputs, both
  results compared (status, files, text: ``freesurfer_runs.py``). First the calls that are in the oracle-output cache
  (every call a probe, a suite or random testing made); then, for an alias, such a call with the other name; then the calls
  written by hand in ``freesurfer_calls.py``. A value FreeSurfer refuses proves nothing: *not shown*.
- **The helps** are read too (``freesurfer_helps.py``): an option a help names that no row holds becomes one.
- **On a whole head** (``--heads``): a call of the row that read a head's files, or its small call again with a recorded head's
  files in the small ones' place (``freesurfer_head.py``), both programs run and compared.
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
from collections.abc import Callable, Iterator
from pathlib import Path

import freesurfer_calls as calls
import freesurfer_head as heads
import freesurfer_helps as helps
import freesurfer_options as options
import freesurfer_runs as runs
import freesurfer_table as page
from larmorx_validation.freesurfer import blackbox
from larmorx_validation.freesurfer.diagnostic import found, is_diagnostic
from larmorx_validation.oracle_cache.store import workspace

SOURCE = "tags/freesurfer-8.2.0"
OUT = Path("docs/completeness")
#: Names that only print something and stop: asked alone, their text is the result (FreeSurfer ends with 1 after its help).
PRINTS = {"help", "usage", "?", "h", "u", "version", "all-info", "v"}
TRIES = 10
#: How many more a clean room is asked that took none of those.
WIDER = 60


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
    takes: tuple[str, ...] = ()
    diagnostic: bool = False
    helped: bool = False  # the help names it, no parser read here does
    trace: bool = False  # a script's echo of its own lines on standard error

    def proves(self, words: list[str]) -> bool:
        if not self.names:
            return True
        low = (lambda w: w.lower()) if self.fold else (lambda w: w)
        ws, ns = [low(w) for w in words], {low(n) for n in self.names}
        if self.value:
            ws = [w.lower() for w in words]
            ns = {n.lower() for n in self.names}
        reach = max(1, len(self.takes))
        for i, w in enumerate(ws):
            if w in ns and (not self.value or self.value.lower() in ws[i + 1 : i + 1 + reach]):
                return True
        return False


@dataclasses.dataclass
class Try:
    """A call that may show a row: its text, how to ask it of a program, whether it only prints; and what it is made of."""

    text: str
    ask: Callable[[str], list]
    prints: bool = False
    call: runs.Call | None = None
    edit: runs.Edit | None = None
    hand: calls.Hand | None = None


class Killed(Exception):
    """A run the memory box ended."""


KILLED = "the memory box ended it beside others"
#: The seed both programs get when a call on a head differs (without one FreeSurfer draws from the clock).
SEED = "1234"
#: Debugging options without a value: a call can do without them.
ALONE = {"--debug", "-debug", "--tps-debug"}
#: Options a help names on one line with a debugging one, which are none.
SHARED = {"--test"}
#: What an option's lines do when it is a diagnostic one: the level or its flags set, a voxel, node or vertex to watch.
WATCHES = re.compile(r"\bGdiag(?:_no)?\s*[|]?=(?!=)|\bG(?:x|y|z|vx|vy|vz)\s*=(?!=)")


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
        self.kept = time.monotonic()
        self.shas = {}
        for n in ("larmorx", "larmorx_main"):
            p = getattr(a, n)
            self.shas[n] = hashlib.sha256(p.read_bytes()).hexdigest()[:16] if p else ""
        self.saved = self.work / f"memo-{self.shas['larmorx']}-{self.shas['larmorx_main']}.json"
        if a.state and self.saved.is_file():
            self.memo = json.loads(self.saved.read_text(encoding="utf-8"))
        self.good: dict[str, list[runs.Call]] = {}
        self.suspects: list[str] = []
        self.probed = probed(a.probed) if a.probed else {}
        self.clean = clean_programs(a.larmorx_main) if a.larmorx_main else set()
        self.head = heads.Head(ws, self.work / "head") if a.heads else None
        self.large: dict[str, bool] = {}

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
            due = self.a.state and time.monotonic() - self.kept > 60
            if due:  # (a run that is stopped goes on where it was)
                self.kept = time.monotonic()
                self.saved.write_text(json.dumps(self.memo), encoding="utf-8")
        return got

    def candidate(self, which: str) -> list[str]:
        if which == "replica":
            return [str(self.a.larmorx), "--upstream-defects", "reproduce", "freesurfer"]
        return [
            str(self.a.larmorx_main),
            "--implementation",
            "clean-room",
            "--upstream-defects",
            "reproduce",
            "freesurfer",
        ]

    def cached(
        self, call: runs.Call, program: str, edit: runs.Edit | None, which: str = "replica"
    ) -> list:
        """``[FreeSurfer's status, what differs, what of the text, larmorx's last line, how near]``."""

        # (a call on a whole head: what FreeSurfer took is the measure, other work shares the machine)
        limit = max(self.a.timeout, 4 * call.seconds)

        def ask() -> list:
            r = runs.Replays(self.store, self.work, calls.TEXTS)
            exe = self.ws / blackbox.FS_HOME / "bin" / program
            try:
                fs, lx, _ = r.run(
                    call,
                    program,
                    self.candidate(which),
                    limit,
                    edit,
                    exe,
                    which == "replica",
                )
            except subprocess.TimeoutExpired:
                return [0, [f"more than {limit:.0f} s"], [], "", ""]
            except Exception as e:  # an input the cache does not hold: another call is asked
                return [-1, [f"{type(e).__name__}: {str(e)[:120]}"], [], "", ""]
            bad, said = r.last
            if held := memory_of(lx.notices):
                bad, said = [x for x in bad if x.startswith(("exit", "files"))], []
            if r.varies.startswith("FreeSurfer"):
                return [-2, bad, said, r.varies, ""]
            return [fs.code, bad, said, held or r.varies or last_line(lx), r.near]

        return self.once(f"{which}:{call.key}:{edit or ''}", ask)

    def by_hand(
        self, program: str, call: calls.Hand, which: str = "replica", folder: Path | None = None
    ) -> list:
        limit = call.seconds or self.a.timeout

        def ask() -> list:
            probe = blackbox.Probe(program=program, cases=lambda *_: [], inputs={}, refused=calls.REFUSED,
                                   command=calls.COMMANDS.get(program, ()))  # fmt: skip
            top = Path(runs.tempfile.mkdtemp(dir=self.work, prefix="h_"))
            places = {"@DIR@": str(top / "case"), "@FS@": str(self.ws / blackbox.FS_HOME)}
            env = dict(call.env)
            for mark, place in places.items():
                env = {k: v.replace(mark, place) for k, v in env.items()}
            case = blackbox.Case("row", call.words, env=env, memory=call.memory)
            here = folder or self.inputs(call.inputs)
            try:
                fs = blackbox.run_side(probe, case, None, here, top, self.ws, timeout=limit)
                lx = blackbox.run_side(probe, case, [*self.candidate(which), program], here, top, self.ws,
                                       timeout=limit)  # fmt: skip
                a = runs.Side(fs[0], fs[1], fs[2], runs.named(fs[4]))
                b = runs.Side(lx[0], lx[1], lx[2], runs.named(lx[4]), lx[3])
                bad, said = runs.compared(a, b, (), program)
                if call.memory:
                    bad, said = ([] if a.code == b.code else bad[:1]), []
                if held := memory_of(b.notices):
                    return [
                        fs[0],
                        [x for x in bad if x.startswith(("exit", "files"))],
                        [],
                        held,
                        "",
                    ]
                return [
                    fs[0],
                    bad,
                    said,
                    last_line(b if which != "replica" or fs[0] == 0 else a),
                    runs.how_near(a, b),
                ]
            except subprocess.TimeoutExpired:
                return [0, [f"more than {limit:.0f} s"], [], "", ""]
            finally:
                shutil.rmtree(top, ignore_errors=True)

        kind = call.inputs if folder is None else folder.name
        return self.once(f"{which}:hand:{program}:{kind}:{call.words}:{call.env}", ask)

    def inputs(self, kind: str) -> Path:
        with self.lock:
            d = self.work / f"in-{kind.replace(':', '-')}"
            if not d.is_dir():
                tmp = self.work / "making"
                shutil.rmtree(tmp, ignore_errors=True)
                tmp.mkdir()
                calls.make(kind, self.ws, tmp)
                tmp.rename(d)
            return d

    def judge(self, i: Item, last: bool = False) -> page.Row | None:
        """One row; ``None`` while a program's other rows may still find it a call to be added to (not ``last``)."""

        def row(state: str, detail: str, clean: tuple[str, str] = ("", "")) -> page.Row:
            return page.Row(i.program, i.section, i.item, i.where, state, detail, *clean)

        has_clean = i.program in self.clean
        nobody = ("not asked", "") if has_clean else ("", "")
        if i.diagnostic:
            return row("diagnostic", "")
        name = i.names[0] if i.names else ""
        refusals, worst, agreed = [], [], ""
        best, agreed_calls, varies = None, 0, ""
        for t in self.pool(i, last):
            text, ask, prints = t.text, t.ask, t.prints
            code, bad, said, line, _ = ask("replica")
            if i.trace:
                said = [x for x in said if not x.startswith("standard error")]
            if code != 0 and not prints:
                if code == -2:
                    varies = varies or f"{line} ({shown(text)})"
                elif code != -1:
                    refusals.append(f"exit {code}: {line} ({shown(text)})")
                    if not (bad or said) or "FreeSurfer crashes" in " ".join(said):
                        agreed = agreed or shown(text)
                continue
            if not bad and not said:
                more = (
                    " (prints and stops)" if prints else f" {line}" if line.startswith("[") else ""
                )
                more = f" ({calls.TRACED})" if i.trace else more
                clean = clean_state(ask("clean")) if has_clean else ("", "")
                if best is None or (
                    not page.CLEAN[best.clean][0] and clean[0] and page.CLEAN[clean[0]][0]
                ):
                    best = row("same", shown(text) + more, clean)
                agreed_calls += 1
                # a clean room that does not take this call is asked others that prove the row
                if not has_clean or page.CLEAN[best.clean][0] or agreed_calls == 9:
                    break
                continue
            worst.append((text, bad or said, line))
        # a call FreeSurfer does and larmorx says it does not do: the row is open, whatever its other calls show
        lacks = r"[^:]*(?:not ported yet|is not supported)[^:]*"
        for text, _, line in worst:
            if (m := re.search(lacks, line)) and not any(x in line for x in calls.ITS_OWN):
                return row("refused", f"{m[0].strip(chr(0) + ' ')} ({shown(text)})", nobody)
        if best is not None and has_clean and not page.CLEAN[best.clean][0] and not last:
            return None  # (the clean room is asked a plain call with this option alone too)
        if best is not None and has_clean and not page.CLEAN[best.clean][0]:
            best = self.wider(i, best)
        if best is not None:
            if worst:
                self.suspects.append(f"{i.program} {name}: {worst[0]}")
            return best
        note = calls.SAME_ANYWAY.get(i.program, {}).get(name)
        if agreed and note:
            return row("same", f"{agreed} ({note})")
        dead = calls.DEAD.get(i.program, {}).get(name if not i.value else f"{name} {i.value}")
        none = r"[^:`]*(?:not supported|[Uu]nsupported|recognized but not caught)[^`(]*"
        if (
            not dead
            and agreed
            and i.section.startswith("formats")
            and (m := re.search(none, refusals[-1]))
        ):
            dead = f"FreeSurfer has none ({m[0].strip().rstrip(')')})"
        if dead and (last or agreed):
            if agreed:
                return row("dead", f"{dead}; both end alike: {agreed}")
            return row("not shown", f"{dead}, but no call shows that larmorx ends alike", nobody)
        if not last:
            return None
        if worst:
            # (the smallest difference: a text before a file before a status)
            text, bad, line = min(
                worst,
                key=lambda w: (
                    w[1][0].startswith(("exit", "files")),
                    not w[1][0].startswith("standard"),
                ),
            )
            return row("differs", f"{'; '.join(bad)[:260]} ({shown(text)})", nobody)
        if i.helped and agreed:
            unknown = [
                x for x in refusals if helps.UNKNOWN.search(x) or f"cannot find {name} (" in x
            ]
            if unknown:
                return row("help only", unknown[0][:200])
        why = calls.OPEN.get(i.program, {}).get(name if not i.value else f"{name} {i.value}", "")
        # (the last calls tried are those made for the row)
        said = refusals[-1][:300] if refusals else varies or "no call tried"
        return row("not shown", f"{why} ({said})" if why else said, nobody)

    def wider(self, i: Item, best: page.Row) -> page.Row:
        """For a clean room that took none of the plain calls: any other accepted call that shows the row, if it takes it and
        the replica agrees with FreeSurfer there."""
        mine = [
            c
            for c in self.index.get(i.program, [])
            if c.code == 0 and c.seconds < 5 and i.proves(c.words)
        ]
        for c in sorted(mine, key=plain)[TRIES : TRIES + WIDER]:
            state, detail = clean_state(self.cached(c, i.program, None, "clean"))
            if page.CLEAN[state][0] and self.cached(c, i.program, None)[:3] == [0, [], []]:
                return dataclasses.replace(
                    best, detail=shown(c.command), clean=state, clean_detail=detail
                )
        return best

    def pool(self, i: Item, last: bool) -> Iterator[Try]:
        """The calls to ask, the plainest first; none with a diagnostic setting, whatever row it would show."""
        for t in self.every(i, last):
            words = t.call.words if t.call and not t.edit else t.text.split()
            if not found(i.program, words):
                yield t

    def every(self, i: Item, last: bool) -> Iterator[Try]:
        name = i.names[0] if i.names else ""
        mine = [
            c for c in self.index.get(i.program, []) if c.code == 0 and c.seconds < self.a.seconds
        ]
        hand = [
            h
            for h in (
                *calls.CALLS.get(i.program, ()),
                *calls.of_item(i.section, i.value),
            )
            if i.proves(list(h.words))
        ]
        if not hand and name.lstrip("-").lower() in PRINTS and i.section == "options":
            hand = [calls.Hand("nothing", (name,), prints=True)]
        elif not hand and i.helped and last:
            hand = [calls.Hand("nothing", (name,)), calls.Hand("nothing", (name, "1"))]
        given = [
            Try(
                f"{i.program} {' '.join(h.words)}" + (f" [{h.note}]" if h.note else ""),
                (lambda which, h=h: self.by_hand(i.program, h, which)),
                h.prints,
                hand=h,
            )
            for h in hand
        ]
        # (a format: its whole file first, the stored calls may hold a damaged one)
        whole = i.program == "mri_convert" and i.item.startswith("`-it ") and i.value in calls.READ
        if whole:
            yield from given
        for words, code, same in [r for r in self.probed.get(i.program, ()) if i.proves(r[0])][:3]:
            yield Try(
                f"{i.program} {' '.join(words)}",
                (
                    lambda which, code=code, same=same: [
                        code,
                        [] if same else ["its probe: not the same"],
                        [],
                        "",
                        "",
                    ]
                ),
            )
        for c in sorted((c for c in mine if i.proves(c.words)), key=plain)[:TRIES]:
            yield Try(
                c.command, (lambda which, c=c: self.cached(c, i.program, None, which)), call=c
            )
        # a call whose debugging word can be left out, without it
        for c in [c for c in mine if i.proves(c.words) and found(i.program, c.words)][:4]:
            debugs = set(found(i.program, c.words))
            if len(debugs) == 1 and debugs <= ALONE and name not in debugs:
                e = runs.Edit(debugs.pop())
                yield Try(
                    edited(c, e),
                    (lambda which, c=c, e=e: self.cached(c, i.program, e, which)),
                    call=c,
                    edit=e,
                )
        for other in i.aliases:
            it = dataclasses.replace(i, names=(other,))
            for c in sorted((c for c in mine if it.proves(c.words)), key=plain)[:2]:
                old = next(w for w in c.words if w.lower() == other.lower())
                e = runs.Edit(old, name)
                yield Try(
                    edited(c, e),
                    (lambda which, c=c, e=e: self.cached(c, i.program, e, which)),
                    call=c,
                    edit=e,
                )
        yield from () if whole else given
        if last and i.section in ("options", "values", "formats read"):
            base = calls.BASES.get(i.program, "")
            good = [
                c
                for c in self.good.get(i.program, [])
                if not base or any(base in w for w in c.command.split())
            ]
            for value in calls.values(i.program, name, i.takes, i.value):
                # (`base=<text>`: a call whose words hold the text)
                held = [v[5:] for v in value if v.startswith("base=")]
                value = tuple(v for v in value if not v.startswith("base="))
                # (`old=>new`: a word of the call replaced, nothing added)
                put = [v.split("=>") for v in value if "=>" in v]
                need = [re.compile(runs.KINDS[v]) for v in value if v in runs.KINDS]
                fit = [
                    c
                    for c in (mine if held else good)
                    if all(any(n.search(w) for w in c.command.split()) for n in need)
                    and all(h in c.command for h in held)
                ]
                for c in sorted(fit, key=quick)[:4]:
                    e = (
                        runs.Edit(*put[0])
                        if put
                        else runs.Edit(more=(name, *value), end=i.program in calls.OPTIONS_LAST)
                    )
                    yield Try(
                        edited(c, e),
                        (lambda which, c=c, e=e: self.cached(c, i.program, e, which)),
                        call=c,
                        edit=e,
                    )

    # -- on a whole head ------------------------------------------------------------------------

    def on_a_head(self, i: Item, row: page.Row) -> page.Row:
        """The row with what a whole head showed: a call of the cache that read one, else its small calls again with a head's
        files."""
        if self.head is None or row.state != "same" or "(prints and stops)" in row.detail:
            return dataclasses.replace(row, head="-" if self.head else "")

        def said(head: str, detail: str = "") -> page.Row:
            return dataclasses.replace(row, head=head, head_detail=detail)

        apart, late, refused, slow, none = "", "", "", "", True
        mine = [
            c
            for c in self.index.get(i.program, [])
            if c.code == 0
            and c.seconds < self.a.head_seconds
            and c.largest > 50_000
            and i.proves(c.words)
            and not found(i.program, c.words)
        ]
        for c in [c for c in sorted(mine, key=lambda c: c.seconds) if self.whole(c)][:3]:
            code, bad, text, _, _ = self.cached(c, i.program, None)
            if code == 0 and not bad and not text:
                return said("yes", shown(c.command))
            if code == 0 and bad and bad[0].startswith("more than "):
                late = (
                    late or f"{bad[0]} ({shown(c.command)})"
                )  # (slow beside other work: no difference)
            elif code == 0:
                apart = apart or f"{'; '.join(bad or text)[:200]} ({shown(c.command)})"
        if apart:
            return said("differs", apart)
        if late:
            return said("long", late)
        if i.program in calls.LONG:
            return said("long")
        seen = 0
        for t in self.pool(i, last=True):
            if t.prints or (t.call is None and t.hand is None):
                continue
            if t.ask("replica")[:3] != [0, [], []]:
                continue
            seen += 1
            if seen > 3:
                break
            code, bad, text, line, seeded = self.twin(i.program, t)
            if code == 0 and not bad and not text:
                how = "" if t.text in row.detail else shown(t.text)
                return said("yes", f"{how} [{line}]".strip() if seeded == "seed" else how)
            if code == 0:
                return said("differs", f"{'; '.join(bad or text)[:200]} ({shown(t.text)})")
            if code == -5:
                return said("differs", KILLED)
            none = none and code == -3
            slow = slow or (line if code == -4 else "")
            if code > 0:
                refused = refused or f"exit {code}: {line[:120]}"
        if slow:
            return said("long", slow)
        return said("-") if none or not refused else said("refused", refused)

    def whole(self, c: runs.Call) -> bool:
        """Whether a cached call read a whole head's file."""
        with self.lock:
            if c.key in self.large:
                return self.large[c.key]
        entry = self.store.read(c.key)
        got = entry is not None and any(
            runs.of_a_head(self.store.blob_path(k["sha256"]), k["suffix"]) for k in entry["inputs"]
        )
        with self.lock:
            self.large[c.key] = got
        return got

    def twin(self, program: str, t: Try) -> list:
        """A small call again on a head's files: ``[FreeSurfer's status, what differs, of the text, a line, ""]``; -3: it reads
        no file a head has; -4: longer than the time given."""

        def ask() -> list:
            limit = self.a.head_seconds_now
            r = runs.Replays(self.store, self.work, calls.TEXTS)
            exe = self.ws / blackbox.FS_HOME / "bin" / program
            try:
                if t.hand is not None:
                    return self.twin_by_hand(program, t.hand, limit)
                for seed in ("", SEED):
                    fs, lx, _ = r.run(
                        t.call,
                        program,
                        self.candidate("replica"),
                        limit,
                        t.edit,
                        exe,
                        head=self.head,
                        seed=seed,
                    )
                    # (a difference may be the clock's: random numbers no seed was given for)
                    if fs.code != 0 or 137 in (fs.code, lx.code) or not any(r.last):
                        break
            except LookupError as e:
                return [-3, [str(e)[:120]], [], "", ""]
            except (subprocess.TimeoutExpired, TimeoutError):
                return [-4, [], [], f"more than {limit:.0f} s", ""]
            except Exception as e:
                return [-1, [f"{type(e).__name__}: {str(e)[:120]}"], [], "", ""]
            bad, said = r.last
            if 137 in (fs.code, lx.code):
                raise Killed
            if memory_of(lx.notices):
                bad, said = [x for x in bad if x.startswith(("exit", "files"))], []
            if (bad or said) and calls.OUTSIDE & set(lx.notices):
                # (the head's file does not fit the call's small ones: FreeSurfer reads past them, another value every run)
                return [-3, ["the head's files do not fit the call's others"], [], "", ""]
            seeded = f"with FREESURFER_SEED={seed}: the clock seeds it otherwise" if seed else ""
            return [
                fs.code,
                bad,
                said,
                seeded or last_line(lx if fs.code == 0 else fs),
                "seed" if seeded else "",
            ]

        name = f"{t.call.key}:{t.edit or ''}" if t.call else f"hand:{t.hand.inputs}:{t.hand.words}"
        try:
            return self.once(f"head:{program}:{name}", ask)
        except (
            Killed
        ):  # several large runs at once in one memory box: asked again alone, never kept
            return [-5, [], [], "", ""]

    def twin_by_hand(self, program: str, h: calls.Hand, limit: float) -> list:
        kind = f"{h.inputs}-head"
        with self.lock:
            d = self.work / f"in-{kind.replace(':', '-')}"
        if not d.is_dir():
            small = self.inputs(h.inputs)
            with self.lock:
                if not d.is_dir():
                    tmp = self.work / "making-head"
                    shutil.rmtree(tmp, ignore_errors=True)
                    shutil.copytree(small, tmp, symlinks=True)
                    n = 0
                    for q in sorted(tmp.rglob("*")):
                        if (
                            q.is_file()
                            and not q.is_symlink()
                            and (big := self.head.of(q)) is not None
                        ):
                            q.unlink()
                            shutil.copyfile(big, q)
                            n += 1
                    (tmp / ".replaced").write_text(str(n))
                    tmp.rename(d)
        if (d / ".replaced").read_text() == "0":
            return [-3, ["no file a head has"], [], "", ""]
        return self.by_hand(program, dataclasses.replace(h, seconds=limit), folder=d)


def plain(c: runs.Call) -> tuple:
    """The plainest call first: one that writes something, with few options, quick."""
    return (c.outputs == 0, c.seconds > 5, sum(w.startswith("-") for w in c.words), c.seconds)


def quick(c: runs.Call) -> tuple:
    """For a call that gets one more option, a small one first: FreeSurfer runs it again."""
    return (c.outputs == 0, c.seconds > 2, sum(w.startswith("-") for w in c.words), c.seconds)


def edited(c: runs.Call, e: runs.Edit) -> str:
    program, *words = c.command.split(" ")
    return " ".join([program, *e.of(words)]).replace(" +", " ./")


def memory_of(notices: list[str]) -> str:
    """What larmorx says FreeSurfer's result holds of its own memory, where it says so."""
    ids = [n for n in notices if n in calls.MEMORY_DEFECTS]
    return f"[but for {calls.MEMORY_DEFECTS[ids[0]]}: {ids[0]}]" if ids else ""


def clean_state(got: list) -> tuple[str, str]:
    _, bad, said, line, near = got
    if not bad and not said:
        return "same", ""
    if any(b.startswith(("exit", "files missing", "more than")) for b in bad):
        no = re.search(
            r"(?:not|no longer) (?:supported|ported|implemented|available)|does not|has no|yet",
            line,
        )
        return ("refused" if no else "fails"), line[:140]
    if not bad:
        return "near", "the same files, other messages"
    return "near", near or bad[0][:140]


def last_line(s: runs.Side) -> str:
    lines = [ln for ln in (s.out + "\n" + s.err).splitlines() if ln.strip() and " ru_" not in ln]
    if s.code and (named := [ln for ln in lines if helps.UNKNOWN.search(ln)]):
        lines = named  # (the usage may follow the line that says what was wrong)
    return (
        re.sub(r"(?<![\w.])/(?:[A-Za-z0-9._+~-]+/)+", "", lines[-1].strip())[:200] if lines else ""
    )


def shown(text: str) -> str:
    """A call as the page shows it: the folders left out."""
    text = re.sub(r"(?:~|(?<![\w.]))/(?:[A-Za-z0-9._+~-]+/)+", "", text)
    return f"`{text[:150]}{'...' if len(text) > 150 else ''}`"


def probed(folder: Path) -> dict[str, list[tuple[list[str], int, bool]]]:
    """The calls of the scripts' own probes (recon-all's and its helpers', whose outputs hold the clock and process
    numbers and are never cached): the words, FreeSurfer's status, whether both programs gave the same."""
    out: dict[str, list[tuple[list[str], int, bool]]] = {}
    for f in sorted(folder.glob("*.json")):
        got = json.loads(f.read_text(encoding="utf-8"))
        for r in got.get("rows") or got.get("cases") or []:
            if status := re.search(r"-?\d+", str(r.get("status", ""))):
                verdict = r.get("verdict", r.get("reproduce"))
                traced = verdict.lower() == "unmodelled" and calls.TRACE & set(r["args"])
                same = verdict == "identical" or bool(traced)
                out.setdefault(r.get("prog", f.stem), []).append(
                    (list(r["args"]), int(status[0]), same)
                )
    return {p: sorted(v, key=lambda r: (r[1] != 0, not r[2], len(r[0]))) for p, v in out.items()}


def clean_programs(main: Path) -> set[str]:
    """The FreeSurfer programs the main package has a clean room of: larmorx's own table of the replicas
    says which (the command's list also names programs that have a page and a replica only)."""
    from larmorx import _core

    listed = {
        r["tool"] for r in _core.replica_registry() if r["family"] == "freesurfer" and r["original"]
    }
    r = subprocess.run(
        [str(main), "freesurfer"], capture_output=True, text=True, timeout=60, env={}, check=False
    )
    assert "mri_info" in r.stderr + r.stdout, f"{main} is not larmorx's command"
    return listed


def items_of(program: str, source: Path) -> list[Item]:
    """The rows of a program."""
    out = [Item(program, "the call itself", "the call without the options below", f"{source.name}")]
    fold = source.suffix in (".cpp", ".c")
    raw = source.read_text(encoding="utf-8", errors="replace").split("\n")
    opts = options.options_of(source)
    for o in opts:
        takes = f" ({', '.join(o.takes)})" if o.takes else ""
        # (the option's own lines: up to the next one's)
        end = min([o.line + 9, *(x.line - 1 for x in opts if x.line > o.line)])
        body = "\n".join(raw[o.line - 1 : end])
        diag = bool(WATCHES.search(body)) and not re.search(r"no.?diag", body[:80])
        for n in o.names:
            rest = tuple(x for x in o.names if x != n)
            out.append(Item(program, "options", f"`{n}`{takes}", f"{source.name}:{o.line}", (n,), "", rest, fold, o.takes,
                            (diag and n.lstrip("-") not in ("version", "all-info")) or is_diagnostic(program, n), trace=not fold and n in calls.TRACE))  # fmt: skip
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
                o.takes,
            )
        )
    out += [Item(program, *x) for x in calls.more_items(program, source)]
    return out


def helped(program: str, ws: Path, items: list[Item]) -> list[Item]:
    """The options the program's own help names and no row holds; the rows of ``items`` it says are for debugging become so."""
    have = {n.lower().lstrip("-") for i in items if i.section == "options" for n in i.names}
    said = helps.texts(program, ws, calls.COMMANDS.get(program, ()), calls.REFUSED)
    debugs = helps.debugging(said)
    for i in items:
        if i.section == "options" and any(n.lower() in debugs for n in i.names):
            i.diagnostic = i.diagnostic or i.names[0].lower() not in SHARED
    return [
        Item(
            program,
            "options",
            f"`{x.name}`" + (f" ({' '.join(x.after)})" if x.after else ""),
            "its help",
            (x.name,),
            takes=("float",) * min(1, len(x.after)),
            diagnostic=is_diagnostic(program, x.name),
            helped=True,
        )
        for x in helps.named(said)
        if x.name.lower().lstrip("-") not in have
    ]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--larmorx", type=Path, required=True)
    ap.add_argument("--larmorx-main", type=Path)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--only", default="")
    ap.add_argument("--timeout", type=float, default=120)
    ap.add_argument(
        "--seconds", type=float, default=30, help="calls FreeSurfer took longer for are left aside"
    )
    ap.add_argument(
        "--heads",
        action="store_true",
        help='fill the column "on a whole head" (hours the first time)',
    )
    ap.add_argument(
        "--head-seconds",
        type=float,
        default=900,
        help="a cached call on a head FreeSurfer took longer for is left aside",
    )
    ap.add_argument(
        "--head-seconds-now",
        type=float,
        default=150,
        help="the most a new call on a head may take",
    )
    ap.add_argument("--state", type=Path)
    ap.add_argument("--probed", type=Path, help="the scripts' probes' reports (their --json)")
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
            items = items_of(p, source_of(ws / SOURCE, p))
            items += helped(p, ws, items)
            mine = list(pool.map(j.judge, items))
            # what is left: one more option put into a call both programs agreed on
            j.good[p] = [
                c
                for c in j.index.get(p, [])
                if c.code == 0 and j.memo.get(f"replica:{c.key}:", [1, 1])[:3] == [0, [], []]
            ]
            mine = list(
                pool.map(
                    lambda r, i=None: r[0] or j.judge(r[1], last=True),
                    zip(mine, items, strict=True),
                )
            )
            if a.heads:
                mine = list(pool.map(lambda x: j.on_a_head(*x), zip(items, mine, strict=True)))
                mine = [
                    j.on_a_head(i, r) if r.head_detail == KILLED else r
                    for i, r in zip(items, mine, strict=True)
                ]
            rows += mine
            n = {s: sum(r.state == s for r in mine) for s in page.STATES}
            n |= {f"head {s}": sum(r.head == s for r in mine) for s in page.HEAD if s != "-"}
            print(p, {k: v for k, v in n.items() if v}, f"{time.time() - t:.0f} s", flush=True)
            j.save()
            if a.list_open:
                for r in mine:
                    if r.head == "differs":
                        print(f"    on a whole head: {r.item} [{r.where}] {r.head_detail[:400]}")
                    if page.STATES[r.state][0] is False:
                        print(f"    {r.state}: {r.item} [{r.where}] {r.detail[:300]}")
                    elif r.clean and not page.CLEAN[r.clean][0]:
                        print(f"    clean room {r.clean}: {r.item} {r.clean_detail[:200]}")
    for s in j.suspects:
        print("another call differed:", s[:300])
    if a.write:
        OUT.mkdir(parents=True, exist_ok=True)
        (OUT / "freesurfer.md").write_text(
            page.front(rows, calls.ORDER, calls.INTRO, calls.untouched(ws)), encoding="utf-8"
        )
        folder = OUT / "freesurfer"
        folder.mkdir(exist_ok=True)
        for p in programs:
            intro = [
                *calls.INTRO_OPTIONS,
                *([] if p not in calls.PROGRAM_NOTES else ["", calls.PROGRAM_NOTES[p]]),
            ]
            text = page.details(p, [r for r in rows if r.program == p], intro)
            (folder / f"{p}.md").write_text(text, encoding="utf-8")
    if not a.state:
        shutil.rmtree(j.work, ignore_errors=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
