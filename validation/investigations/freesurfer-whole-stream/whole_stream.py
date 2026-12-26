# SPDX-License-Identifier: Apache-2.0
"""A whole recon-all with larmorx's programs in FreeSurfer's places, compared step by step with
FreeSurfer's own recorded run of the same head (README.md beside this file).

    python -P whole_stream.py tree <folder> --larmorx <larmorx-freesurfer> --defects reproduce
    python -P whole_stream.py run <recording> <out> --tree <folder> [--threads 4]
    python -P whole_stream.py compare <recording> <out> [--json F] [--table F] [--watch SECONDS]
    python -P whole_stream.py finished <recording> <finished subject>
    python -P whole_stream.py messages <recording> <out> [--json F]

``tree`` makes ``<folder>/home``, a FREESURFER_HOME of links to the official one, whose ``bin/``
holds a small script for every program: larmorx's where it has the program, FreeSurfer's own
elsewhere; each script writes who ran what to ``$LARMORX_WHOLE_STREAM_CALLS`` and starts it.
``run`` starts the official ``recon-all`` in it, with the recording's options, T1w and
environment, every step recorded as the reference runs were. ``compare`` may run while the head
does: it reads the steps that are there.
"""

from __future__ import annotations

import argparse
import collections
import datetime
import hashlib
import json
import os
import platform
import re
import shlex
import shutil
import socket
import stat
import subprocess
import sys
import time
from pathlib import Path

from larmorx_validation.freesurfer import files as fsfiles
from larmorx_validation.freesurfer.cli import _recording
from larmorx_validation.freesurfer.package import base
from larmorx_validation.freesurfer.recording import ENV_FILE, Recording, Step, skipped
from larmorx_validation.freesurfer.replay import VARIES, _keep, _names, _remap, rebuild

#: The name of FreeSurfer's home inside a tree.
HOME = "home"
#: Programs of ``bin/`` that stay links: recon-all itself is started directly, ``fs_time`` is the
#: recorder (it runs every step), ``fspython`` starts Python for FreeSurfer's Python programs.
LINKED = frozenset({"recon-all", "fs_time", "fs_time.orig", "fspython"})
#: What recon-all sets itself: a run must not get it from the recording's dump of the environment.
SET_BY_RECON_ALL = frozenset(
    {
        "FS_RECON_VERSION", "FS_V8_XOPTS", "FS_LOAD_DWI", "FS_GII", "FS_ALLOW_FILLED_EDIT",
        "FS_RCA_T2_MASK_71", "OMP_NUM_THREADS", "FS_OMP_NUM_THREADS",
        "ITK_GLOBAL_DEFAULT_NUMBER_OF_THREADS", "FREESURFER_HOME_FSPYTHON", "SUBJECTS_DIR",
    }
)  # fmt: skip
#: Where each script of a tree writes a line per call.
CALLS = "LARMORX_WHOLE_STREAM_CALLS"

WRAPPER = """#!/bin/bash
[ -n "${{{calls}:-}}" ] && echo "$(date +%s.%N) {owner} {name}" >> "${calls}"
exec {command} "$@"
"""
#: A program larmorx has in part: larmorx's when the first argument is one of these.
WRAPPER_IN_PART = """#!/bin/bash
case "$1" in
{options}) owner=larmorx ;;
*) owner=freesurfer ;;
esac
[ -n "${{{calls}:-}}" ] && echo "$(date +%s.%N) $owner {name}" >> "${calls}"
[ $owner = larmorx ] && exec {command} "$@"
exec {official} "$@"
"""


def wrapper(src: Path, build: str | None, mode: str, options: list[str]) -> tuple[str, str]:
    """The script that stands for ``bin/<name>``, and whose program it starts."""
    # by its bare name, as recon-all starts it: some programs print the name they were started by
    name, official = src.name, f"-a {src.name} {quoted(str(src))}"
    if build is None:
        text = WRAPPER.format(calls=CALLS, owner="freesurfer", name=name, command=official)
        return text, "freesurfer"
    command = f"{quoted(build)} {mode} freesurfer {name}"
    if options:
        text = WRAPPER_IN_PART.format(
            calls=CALLS, name=name, command=command, official=official, options=" | ".join(options)
        )
        return text, "larmorx in part"
    return WRAPPER.format(calls=CALLS, owner="larmorx", name=name, command=command), "larmorx"


def official_home() -> Path:
    return base().parents[1] / "freesurfer-8.2.0/root/usr/local/freesurfer/8.2.0"


def quoted(text: str) -> str:
    return "'" + text.replace("'", "'\\''") + "'"


def programs_of(larmorx: Path) -> list[str]:
    """The programs ``larmorx-freesurfer`` holds, as its help lists them."""
    out = subprocess.run([str(larmorx), "--help"], capture_output=True, text=True, check=True)
    for line in out.stdout.splitlines():
        if line.startswith("  freesurfer  "):
            return [n.strip() for n in line[14:].split(",")]
    raise ValueError(f"{larmorx} --help lists no programs")


def is_program(path: Path) -> bool:
    if not path.is_file() or not path.stat().st_mode & stat.S_IXUSR:
        return False
    with open(path, "rb") as fh:
        head = fh.read(4)
    return head == b"\x7fELF" or head[:2] == b"#!"


def make_tree(args: argparse.Namespace) -> int:
    dest, fs = Path(args.folder).resolve(), official_home().resolve()
    home = dest / HOME
    if home.exists():
        print(f"{home} exists already: give a new folder")
        return 1
    for link in fs.iterdir():
        if link.name.lower() in ("license.txt", ".license"):
            print("the official tree holds a licence file: it is not linked")
            continue
        if link.name != "bin":
            (home / link.name).parent.mkdir(parents=True, exist_ok=True)
            (home / link.name).symlink_to(link)
    (home / "bin").mkdir(parents=True)
    own: dict[str, str] = {}
    for text in args.larmorx:
        larmorx = Path(text).resolve()
        for name in programs_of(larmorx):
            own[name] = str(larmorx)
    for text in args.program:
        name, _, path = text.partition("=")
        own[name] = str(Path(path).resolve())
    for name in args.freesurfer:
        own.pop(name, None)
    in_part = {}
    for text in args.in_part:
        name, _, options = text.partition("=")
        in_part[name] = options.split(",")
    counts = {"larmorx": 0, "larmorx in part": 0, "freesurfer": 0, "links": 0}
    mode = f"--upstream-defects {args.defects} --rounding {args.rounding}"
    for src in sorted(fs.joinpath("bin").iterdir()):
        dst = home / "bin" / src.name
        if src.name in LINKED or not is_program(src):
            dst.symlink_to(src)
            counts["links"] += 1
            continue
        own_mode = (
            f"--upstream-defects fix --rounding {args.rounding}" if src.name in args.fix else mode
        )
        text, owner = wrapper(src, own.get(src.name), own_mode, in_part.get(src.name, []))
        dst.write_text(text)
        dst.chmod(0o755)
        counts[owner] += 1
    unknown = sorted(n for n in own if not (home / "bin" / n).exists())
    builds = {
        p: hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in sorted(set(own.values()))
    }
    (dest / "TREE.json").write_text(
        json.dumps(
            {
                "official": str(fs),
                "defects": args.defects,
                "rounding": args.rounding,
                "with the default whatever defects says": args.fix,
                "builds": builds,
                "note": args.note,
                "larmorx": sorted(n for n in own if n not in unknown),
                "larmorx's only with": in_part,
                "not in FreeSurfer's bin": unknown,
                "counts": counts,
            },
            indent=1,
        )
    )
    print(f"{home}: {counts}; larmorx's own names not in bin/: {', '.join(unknown) or 'none'}")
    return 0


def run_environment(rec: Recording, home: Path, subjects: Path) -> dict[str, str]:
    """The recording's environment (FreeSurfer's variables, the paths, the locale), its home and
    subjects directory replaced; no diagnostic variable may be there."""
    old = rec.environment["FREESURFER_HOME"]
    env = {}
    for k, v in rec.environment.items():
        if not _keep(k) or k in SET_BY_RECON_ALL:
            continue
        env[k] = _remap(_remap(v, rec.subjects_dir, str(subjects)), old, str(home))
    env["FREESURFER_HOME"] = str(home)
    env["SUBJECTS_DIR"] = str(subjects)
    diag = [k for k in env if k.startswith("DIAG")]
    if diag:
        raise ValueError(f"diagnostic variables are set: {diag}")
    return env


def run_head(args: argparse.Namespace) -> int:
    rec = _recording(args.recording)
    out, tree = Path(args.out).resolve(), Path(args.tree).resolve()
    home, subject = tree / HOME, rec.subject
    subjects = out / "subjects"
    if out.exists():
        print(f"{out} exists already: give a new folder")
        return 1
    if args.from_step:
        rebuild(rec, rec.step(args.from_step), out)
    subjects.mkdir(parents=True, exist_ok=True)
    env = run_environment(rec, home, subjects)
    env["LARMORX_FS_RECORD"] = str(out / "record")
    env["LARMORX_FS_SUBJDIR"] = str(subjects / subject)
    env[CALLS] = str(out / "calls.log")
    command = rec.info["command"].split()
    threads = str(args.threads or int(command[command.index("-openmp") + 1]))
    for option in ("-openmp", "-itkthreads"):
        command[command.index(option) + 1] = threads
    t1, sha = "none (-base, -long)", "none"
    if "-i" in command:
        t1 = Path(args.t1w).resolve() if args.t1w else Path(rec.info["T1w"])
        sha = hashlib.sha256(t1.read_bytes()).hexdigest()
        if not args.t1w and sha != rec.info["T1w sha256"]:
            print(f"{t1} is not the recording's T1w")
            return 1
        at = command.index("-i")
        if args.from_step:
            # the subject is there already, as the recording held it before the step
            command[at : at + 2] = []
            command[command.index("-all")] = args.flags
            command = shlex.split(" ".join(command))
        else:
            command[at + 1] = str(t1)
    for other in rec.info.get("reads", "").split():
        # (the longitudinal stream's other subjects: copies, the recorded ones are only read)
        name = Path(other).name  # (by the recording's own link: the run may have been moved)
        shutil.copytree(rec.root / "subjects" / name, subjects / name, symlinks=True)
    treeinfo = json.loads((tree / "TREE.json").read_text())
    now = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    info = [
        "what: FreeSurfer's recon-all with larmorx's programs, every step recorded",
        f"command: {' '.join(command)}",
        f"subject: {subject}",
        f"T1w: {t1}",
        f"T1w sha256: {sha}",
        f"freesurfer: {(official_home() / 'build-stamp.txt').read_text().strip()}",
        f"tree: {tree} (defects: {treeinfo['defects']}; rounding: {treeinfo.get('rounding', 'auto')}; "
        f"{treeinfo['note']})",
        *(f"larmorx build: {p} sha256 {h}" for p, h in treeinfo["builds"].items()),
        f"compared with: {rec.name}",
        f"threads: {threads} (-openmp, -itkthreads)",
        f"cpu: {_cpu()}, {os.cpu_count()} logical",
        f"os: {platform.freedesktop_os_release().get('PRETTY_NAME', '')}",
        f"start: {now}",
    ]
    (out / "RUN_INFO.txt").write_text("\n".join(info) + "\n")
    command[:1] = shlex.split(args.recon_all) or [str(home / "bin" / "recon-all")]
    # where the recording's recon-all was started (its commands name it)
    cwd = args.cwd or str(base().parents[2])
    with open(out / "recon-all.out", "wb") as fh:
        status = subprocess.run(
            command, env=env, cwd=cwd, stdin=subprocess.DEVNULL, stdout=fh, stderr=fh, check=False
        ).returncode
    subprocess.run([str(home / "bin/fs_time"), "--larmorx-final"], env=env, cwd=cwd, check=False)
    end = datetime.datetime.now().astimezone().isoformat(timespec="seconds")
    steps = len(list((out / "record/steps").glob("*.json")))
    with open(out / "RUN_INFO.txt", "a") as fh:
        fh.write(f"end: {end}\nsteps recorded: {steps}\nEXIT {status}\n")
    print(f"STREAM-DONE {out.name} exit {status}, {steps} steps")
    return status


def _cpu() -> str:
    for line in Path("/proc/cpuinfo").read_text().splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.processor()


# ------------------------------------------------------------------------------------------------
# The comparison


_DATED = re.compile(r"\.Y\d{4}\.M\d\d\.D\d\d\.H\d\d\.M\d\d")


def contexts(rec: Recording, new: Recording) -> fsfiles.Context:
    """What names the same thing on both sides: the subjects directories; FreeSurfer's homes (the
    tree's and the official one stand for the recording's: a script started from the tree says
    the official one's name), the user's and the machine's names."""
    places = [(rec.subjects_dir, new.subjects_dir)]
    homes = {rec.environment.get("FREESURFER_HOME", ""), str(official_home())}
    homes |= {s.env.get("FREESURFER_HOME", "") for s in new.steps[:1]}
    user_home = rec.environment.get("HOME", "")
    names = set(_names(rec.environment)) | {socket.gethostname()}
    for text in homes - {""}:
        names.add(text)
        if user_home and text.startswith(user_home + "/"):
            names.add("~" + text[len(user_home) :])
    a, b = places[0]
    if user_home and a.startswith(user_home + "/") and b.startswith(user_home + "/"):
        places.append(("~" + a[len(user_home) :], "~" + b[len(user_home) :]))
    return fsfiles.Context(pairs=tuple(places), names=tuple(sorted(names)))


def undated(state: dict[str, str]) -> dict[str, str]:
    """The state's files by their names without the time a log carries in its name."""
    return {_DATED.sub(".Y…", rel): sha for rel, sha in state.items()}


#: Where recon-all keeps the options it did not know itself (its ``touch/`` files hold commands).
ARGUMENTS = "scripts/unknown-args.txt"


#: A log of a script that puts a program's two streams into one pipe.
SHUFFLED = "the same lines, those of one stream at another place among the other's"


class Comparer:
    def __init__(self, rec: Recording, new: Recording):
        self.rec, self.new, self.ctx = rec, new, contexts(rec, new)
        self.memo: dict[tuple, fsfiles.Comparison] = {}

    def file(self, rel: str, a: str | None, b: str | None, program: str) -> fsfiles.Comparison:
        key = (os.path.basename(rel), a, b)
        if key not in self.memo:
            self.memo[key] = fsfiles.compare(
                self.rec.blob(a) if a else None,
                self.new.blob(b) if b else None,
                self.ctx,
                name=os.path.basename(rel),
            )
        c = self.memo[key]
        if rel == ENV_FILE and c.verdict == fsfiles.DIFFERS:
            return fsfiles.Comparison(fsfiles.LOG, c.kind, "the run's environment")
        if c.verdict == fsfiles.DIFFERS and (rel.startswith("touch/") or rel == ARGUMENTS):
            return fsfiles.Comparison(fsfiles.LOG, c.kind, f"a command line kept: {c.detail}")
        if c.verdict == fsfiles.LOG and a and b and self.same_lines(a, b):
            return fsfiles.Comparison(fsfiles.PROVENANCE, c.kind, SHUFFLED)
        varies = VARIES.get(program)
        if c.verdict == fsfiles.DIFFERS and varies and re.search(varies[0], rel):
            return fsfiles.Comparison(fsfiles.VARIES, c.kind, f"{varies[1]}; {c.detail}")
        return c

    def same_lines(self, a: str, b: str) -> bool:
        """Whether two logs hold the same lines, each stream's text where the pipe put it."""
        texts = (self.rec.blob(a), self.new.blob(b))
        return len({_lines(p, self.ctx, k) for k, p in enumerate(texts)}) == 1


def _lines(path: Path, ctx: fsfiles.Context, side: int) -> tuple[str, ...]:
    text = path.read_bytes().decode("utf-8", "replace")
    return tuple(sorted(fsfiles.mask_text(text, ctx, side, log=True).splitlines()))


GOOD = (fsfiles.IDENTICAL, fsfiles.PROVENANCE, fsfiles.LOG, fsfiles.VARIES)


def calls_of(new: Path) -> list[tuple[float, str, str]]:
    p = new / "calls.log"
    if not p.is_file():
        return []
    out = []
    for line in p.read_text().splitlines():
        t, owner, name = line.split(" ", 2)
        out.append((float(t), owner, name))
    return out


def compare_runs(rec: Recording, new: Recording, comparer: Comparer | None = None) -> dict:
    """Every step both runs have: the files either wrote (the step, and recon-all itself just
    before it), whose programs ran, the times; and the finished directories."""
    comparer, calls = comparer or Comparer(rec, new), calls_of(new.root)
    reference = {s.index: s for s in rec.steps}
    rows, bad_before = [], {}
    for s in new.steps:
        r: Step | None = reference.get(s.index)
        if r is None or r.program != s.program:
            rows.append(
                {
                    "step": s.index,
                    "program": s.program,
                    "verdict": f"not the recording's step ({r.program if r else 'none'})",
                }
            )
            break
        ra, sa = undated(r.after()), undated(s.after())
        rb, sb = undated(r.before), undated(s.before)
        written = set(undated({**r.between, **r.outputs})) | set(
            undated({**s.between, **s.outputs})
        )
        written |= {
            _DATED.sub(".Y…", x)
            for x in (*r.deleted, *s.deleted, *r.between_deleted, *s.between_deleted)
        }
        files, state = [], {}
        for rel in sorted(written):
            a, b = ra.get(rel), sa.get(rel)
            if a is None and b is None:
                continue
            c = comparer.file(rel, a, b, r.program)
            state[rel] = c
            files.append({"path": rel, "verdict": c.verdict, "kind": c.kind, "detail": c.detail})
        bad = {f["path"]: f for f in files if f["verdict"] not in GOOD}
        # the files that differ before the step: what an earlier step left
        inherited = sorted(k for k in bad_before if k in rb or k in sb)
        for rel in state:
            bad_before.pop(rel, None)
        bad_before.update(bad)
        inside = [(o, n) for t, o, n in calls if s.start <= t <= s.start + s.seconds]
        rows.append(
            {
                "step": s.index,
                "program": s.program,
                "ran": sorted({f"{o}:{n}" for o, n in inside}),
                "exit": [r.exit, s.exit],
                "seconds": [r.seconds, s.seconds],
                "files": files,
                "inherited": inherited,
                "verdict": (
                    "differs"
                    if bad or r.exit != s.exit
                    else "same"
                    + ("; a log differs" if any(f["verdict"] == "log" for f in files) else "")
                ),
            }
        )
    first = next((x for x in rows if not x["verdict"].startswith("same")), None)
    causes = [x["step"] for x in rows if x["verdict"] == "differs" and not x.get("inherited")]
    finished = new.info.get("exit")
    return {
        "recording": rec.name,
        "run": new.name,
        "defects": _defects(new),
        "exit": [rec.info.get("exit"), finished],
        "steps": len(rows),
        "first": first and first["step"],
        # steps that differ although every file before them is the recording's
        "causes": causes,
        "files that differ at the end": sorted(bad_before),
        "rows": rows,
    }


def _defects(new: Recording) -> str:
    m = re.search(r"defects: (\w+)", new.info.get("tree", ""))
    return m.group(1) if m else ""


def table(result: dict) -> str:
    """The steps as a table; steps of one program one after the other, with the same outcome, in one
    line."""
    lines = [
        "| Steps | Program | Whose programs ran | FreeSurfer (s) | This run (s) | Files | The result |",
        "|---|---|---|---|---|---|---|",
    ]
    groups: list[dict] = []
    for x in result["rows"]:
        if "seconds" not in x:
            groups.append({"steps": [x["step"]], "program": x["program"], "what": x["verdict"]})
            continue
        if x["program"] == "final":
            continue
        own, fs = (
            sorted({n.split(":", 1)[1] for n in x["ran"] if n.startswith(f"{o}:")})
            for o in ("larmorx", "freesurfer")
        )
        parts = (("larmorx", own), ("FreeSurfer", fs))
        who = "; ".join(f"{w}: {', '.join(n)}" for w, n in parts if n)
        bad = [f for f in x["files"] if f["verdict"] not in GOOD]
        what = x["verdict"]
        if bad:
            what += ": " + "; ".join(f"{f['path']} ({f['verdict']})" for f in bad[:3])
            what += f" and {len(bad) - 3} more" if len(bad) > 3 else ""
        if x["exit"][0] != x["exit"][1]:
            what += f"; exit {x['exit'][1]} for {x['exit'][0]}"
        g = {"steps": [x["step"]], "program": x["program"], "who": who, "what": what}
        g |= {"seconds": list(x["seconds"]), "files": len(x["files"])}
        last = groups[-1] if groups else {}
        if all(last.get(k) == g[k] for k in ("program", "who", "what")):
            last["steps"].append(x["step"])
            last["seconds"] = [a + b for a, b in zip(last["seconds"], g["seconds"], strict=True)]
            last["files"] += g["files"]
        else:
            groups.append(g)
    for g in groups:
        steps = g["steps"]
        n = f"{steps[0]} to {steps[-1]}" if len(steps) > 1 else str(steps[0])
        if "seconds" not in g:
            lines.append(f"| {n} | {g['program']} | | | | | {g['what']} |")
            continue
        lines.append(
            f"| {n} | {g['program']} | {g['who']} | {g['seconds'][0]:.0f} | {g['seconds'][1]:.0f} | "
            f"{g['files']} | {g['what']} |"
        )
    return "\n".join(lines) + "\n"


def finished(args: argparse.Namespace) -> int:
    """A finished subject, however it was made, against the recording's: every file."""
    rec, subject = _recording(args.recording), Path(args.subject).resolve()
    places = [(rec.subject_dir, str(subject)), (rec.subjects_dir, str(subject.parent))]
    homes = {rec.environment.get("FREESURFER_HOME", ""), str(official_home()), *args.home}
    names = set(_names(rec.environment)) | {socket.gethostname()} | (homes - {""})
    user_home = rec.environment.get("HOME", "")
    for a, b in list(places):
        if user_home and a.startswith(user_home + "/") and b.startswith(user_home + "/"):
            places.append(("~" + a[len(user_home) :], "~" + b[len(user_home) :]))
    ctx = fsfiles.Context(pairs=tuple(places), names=tuple(sorted(names)))
    want = undated(rec.steps[-1].after())
    have = {}
    for f in subject.rglob("*"):
        rel = f.relative_to(subject).as_posix()
        if f.is_file() and not skipped(rel):
            have[_DATED.sub(".Y…", rel)] = f
    counts: collections.Counter[str] = collections.Counter()
    for rel in sorted(set(want) | set(have)):
        a = rec.blob(want[rel]) if rel in want else None
        c = fsfiles.compare(a, have.get(rel), ctx, name=os.path.basename(rel))
        varies = next((v for v in VARIES.values() if re.search(v[0], rel)), None)
        if c.verdict == fsfiles.DIFFERS and varies:
            c = fsfiles.Comparison(fsfiles.VARIES, c.kind, varies[1])
        if c.verdict == fsfiles.DIFFERS and (rel == ENV_FILE or rel.startswith("touch/")):
            c = fsfiles.Comparison(fsfiles.LOG, c.kind, "the run's environment or a command line")
        counts[c.verdict] += 1
        if c.verdict not in GOOD:
            print(f"{rel}: {c.verdict}: {c.detail[:300]}")
    print(f"{subject.name} against {rec.name}: {dict(counts)}")
    return 0 if set(counts) <= set(GOOD) else 1


def compare(args: argparse.Namespace) -> int:
    rec = _recording(args.recording)
    shown, comparer = 0, None
    while True:
        new = Recording(args.out)
        ended = new.info.get("exit") is not None  # before the steps are read: all of them then
        # the files compared before stay compared (the watch reads the run's steps again)
        comparer = comparer or Comparer(rec, new)
        result = compare_runs(rec, new, comparer)
        if args.watch:
            for x in result["rows"][shown:]:
                bad = [f for f in x.get("files", []) if f["verdict"] not in GOOD]
                t = x.get("seconds", [0, 0])
                print(
                    f"{x['step']:4d} {x['program']:28s} {t[0]:7.0f} {t[1]:7.0f} s  {x['verdict']}"
                    + "".join(f"\n       {f['path']}: {f['detail'][:300]}" for f in bad[:4]),
                    flush=True,
                )
            shown = len(result["rows"])
        if ended or not args.watch:
            break
        time.sleep(args.watch)
    if args.json:
        Path(args.json).write_text(json.dumps(result, indent=1))
    if args.table:
        Path(args.table).write_text(table(result))
    files = [f for x in result["rows"] for f in x.get("files", [])]
    counts: dict[str, int] = {}
    for f in files:
        counts[f["verdict"]] = counts.get(f["verdict"], 0) + 1
    seconds = [sum(x["seconds"][k] for x in result["rows"] if "seconds" in x) for k in (0, 1)]
    print(
        f"{result['run']} against {result['recording']}: {result['steps']} steps, files {counts}; "
        f"the first step that differs: {result['first']}; steps that differ with every input the "
        f"recording's: {result['causes']}; "
        f"files that differ at the end: {len(result['files that differ at the end'])}; "
        f"seconds {seconds[0]:.0f} (recorded), {seconds[1]:.0f}; exit {result['exit']}"
    )
    return 0 if result["first"] is None else 1


#: The line recon-all's ``fs_time`` prints when a program ends (nested programs too).
_FSTIME = re.compile(r"(?m)^@#@FSTIME +\S+ (\S+) N \d+ e ([0-9.]+) .*$")


#: larmorx's own lines: a notice names each defect it reproduced or corrected.
NOTICE = "larmorx: "


#: What the system counts for a program (getrusage), and a level's seconds in mri_ca_register.
_USAGE = re.compile(r"( ru_\w+| tsec| tmin =) +[0-9.]+")


def parts_of(text: str, ctx: fsfiles.Context, side: int) -> list[tuple[str, float, list[str]]]:
    """recon-all's terminal output cut where a program ends: the program, its seconds, the
    lines (masked) since the one before."""
    out, pos = [], 0
    for m in _FSTIME.finditer(text):
        body = _USAGE.sub(r"\1 …", fsfiles.mask_text(text[pos : m.start()], ctx, side, log=True))
        lines = [x for x in body.splitlines() if not x.startswith(NOTICE)]
        out.append((os.path.basename(m.group(1)), float(m.group(2)), lines))
        pos = m.end()
    return out


def messages(args: argparse.Namespace) -> int:
    """Every program's messages, as recon-all's output holds them: the lines only one side has
    (their order is not compared: a program's two streams share the pipe)."""
    rec, new = _recording(args.recording), Recording(args.out)
    ctx = contexts(rec, new)
    said = (new.root / "recon-all.out").read_text(errors="replace")
    notices = collections.Counter(re.findall(r"(?m)^larmorx: upstream defect (\S+)", said))
    print(f"larmorx's notices, by defect: {dict(sorted(notices.items()))}")
    a, b = (
        parts_of((r.root / "recon-all.out").read_text(errors="replace"), ctx, k)
        for k, r in enumerate((rec, new))
    )
    differ, mixed, result = 0, 0, []
    for k, (x, y) in enumerate(zip(a, b, strict=False), start=1):
        if x[0] != y[0]:
            print(f"part {k}: {x[0]} against {y[0]}: the programs' order differs")
            return 1
        ca, cb = collections.Counter(x[2]), collections.Counter(y[2])
        gone, added = list((ca - cb).elements()), list((cb - ca).elements())
        letters = [collections.Counter("".join("".join(z).split())) for z in (gone, added)]
        # a line of one stream inside another's: the pipe's order, not the text
        order = bool(gone or added) and letters[0] == letters[1]
        result.append(
            {
                "part": k,
                "program": x[0],
                "seconds": [x[1], y[1]],
                "lines": len(x[2]),
                "only FreeSurfer's": gone,
                "only this run's": added,
                "only the streams' order": order,
            }
        )
        if order:
            mixed += 1
        elif gone or added:
            differ += 1
            print(f"part {k} {x[0]}: {len(gone)} lines only FreeSurfer's, {len(added)} only ours")
            for sign, lines in (("-", gone), ("+", added)):
                for line in lines[: args.lines]:
                    print(f"   {sign} {line[:200]}")
    print(
        f"{len(result)} programs ended in both; the messages of {differ} differ, of {mixed} more only "
        "in where one stream's lines stand in the other's"
    )
    if args.json:
        Path(args.json).write_text(json.dumps(result, indent=1))
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    sub = p.add_subparsers(dest="what", required=True)
    t = sub.add_parser("tree", help="make a FREESURFER_HOME whose programs are larmorx's")
    t.add_argument("folder")
    t.add_argument(
        "--larmorx",
        action="append",
        required=True,
        metavar="PROGRAM",
        help="a larmorx-freesurfer build; a later one's programs win over an earlier's",
    )
    t.add_argument(
        "--program",
        action="append",
        default=[],
        metavar="NAME=PROGRAM",
        help="one program from another larmorx-freesurfer build",
    )
    t.add_argument(
        "--freesurfer",
        action="append",
        default=[],
        metavar="NAME",
        help="a program left to FreeSurfer although larmorx has it",
    )
    t.add_argument(
        "--in-part",
        action="append",
        default=[],
        metavar="NAME=OPTION,OPTION",
        help="larmorx's program only when the first argument is one of these",
    )
    t.add_argument("--defects", choices=("fix", "reproduce"), required=True)
    t.add_argument("--fix", action="append", default=[], metavar="NAME",
                   help="a program that takes larmorx's default although --defects is reproduce")  # fmt: skip
    t.add_argument("--rounding", choices=("auto", "exact", "original"), default="auto",
                   help="larmorx's --rounding of every program")  # fmt: skip
    t.add_argument("--note", default="", help="which commits the builds are")
    t.set_defaults(run=make_tree)  # fmt: skip
    r = sub.add_parser("run", help="one head's recon-all in a tree, recorded")
    r.add_argument("recording")
    r.add_argument("out")
    r.add_argument("--tree", required=True)
    r.add_argument("--threads", type=int, default=0, help="default: the recording's")
    r.add_argument(
        "--recon-all",
        default="",
        metavar="COMMAND",
        help="another recon-all than FreeSurfer's script (larmorx's own)",
    )
    r.add_argument("--t1w", default="", help="another image than the recording's (nudge.py's)")
    r.add_argument("--from-step", type=int, default=0, metavar="N",
                   help="start with the subject as the recording held it before its step N (with --flags)")  # fmt: skip
    r.add_argument("--flags", default="-autorecon2-wm -autorecon3", metavar="FLAGS",
                   help="recon-all's flags in the place of -all, with --from-step")  # fmt: skip
    r.add_argument("--cwd", default="", help="where recon-all starts (default: the workspace)")
    r.set_defaults(run=run_head)
    c = sub.add_parser("compare", help="step by step, against the recording")
    c.add_argument("recording")
    c.add_argument("out")
    c.add_argument("--json", default="")
    c.add_argument("--table", default="")
    c.add_argument("--watch", type=float, default=0.0, metavar="SECONDS",
                   help="print each step as it is recorded, until the run ends")  # fmt: skip
    c.set_defaults(run=compare)
    e = sub.add_parser("finished", help="a finished subject's files against the recording's")
    e.add_argument("recording")
    e.add_argument("subject")
    e.add_argument("--home", action="append", default=[], help="another FREESURFER_HOME it names")
    e.set_defaults(run=finished)
    m = sub.add_parser("messages", help="recon-all's output, program by program")
    m.add_argument("recording")
    m.add_argument("out")
    m.add_argument("--lines", type=int, default=3, help="lines shown of each side")
    m.add_argument("--json", default="")
    m.set_defaults(run=messages)
    args = p.parse_args()
    return args.run(args)


if __name__ == "__main__":
    sys.exit(main())
