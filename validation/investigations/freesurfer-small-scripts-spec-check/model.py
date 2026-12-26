# SPDX-License-Identifier: Apache-2.0
"""``specs/freesurfer-small-scripts.md`` as a model, beside FreeSurfer's answers: every call of the open probe
(``freesurfer-small-scripts-probe/cases.py``) answered from the text alone, status, both streams and files.

Closed to FreeSurfer clean-room implementers (the spec writer's). Each function follows one section of the text and
nothing else; the answers of the official programs are the probe's tables (``calls/<program>.txt``), made there.

    python -P validation/investigations/freesurfer-small-scripts-spec-check/model.py [--show]
    python -P validation/investigations/freesurfer-small-scripts-spec-check/model.py --random 200 [--seed 1]

``--random``: calls of ``csvprint``, ``rca-config`` and ``fsr-checkxopts`` drawn at random, the official program beside
the model (run it boxed).
"""

from __future__ import annotations

import argparse
import csv
import io
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
import yaml

HERE = Path(__file__).resolve().parent
PROBE = HERE.parent / "freesurfer-small-scripts-probe"
sys.path[:0] = [str(HERE), str(PROBE), str(HERE.parents[2] / "validation" / "src")]

import cases  # noqa: E402
import compare  # noqa: E402
import longitudinal  # noqa: E402

VERSION = cases.STAMP
D, FS = "@DIR@", "@FS@"
TIMED = ["<fs_time: TIME>", "<fs_time: LOADPOST>"]


class End(Exception):
    """The end of a script: its status."""


class Run:
    """A call's answer: the streams, the files it leaves."""

    D, FS, End = D, FS, End

    def __init__(self, call: cases.Call):
        self.call = call
        self.words = list(call.words)
        self.out: list[str] = []
        self.err: list[str] = []
        self.files: dict[str, list[str]] = {}
        self.given = {k: v for k, v in call.files.items() if not k.endswith("/")}
        self.folders = {k.rstrip("/") for k in call.files if k.endswith("/")}
        self.counts: dict[str, int] = {}

    def version_first(self, program: str) -> list[str]:
        """The version options of ``specs/freesurfer-core.md`` §13: said and taken out."""
        rest = [w for w in self.words if not re.match("--?version", w)]
        if len(rest) < len(self.words):
            self.say(*[f"{program} freesurfer 8.2.0"] * (len(self.words) - len(rest)))
            if not rest:
                raise End(0)
        return rest

    def there(self, name: str) -> bool:
        name = re.sub("/+", "/", name).removeprefix(D + "/").rstrip("/")
        every = [*self.files, *self.given, *self.folders]
        return any(f == name or f.startswith(name + "/") for f in every)

    def age(self, name: str) -> float:
        name = name.removeprefix(D + "/")
        return -1 if name in self.files else self.call.older.get(name, 0)

    def say(self, *lines: str) -> None:
        self.out += lines

    def end(self, status: int, *lines: str) -> None:
        self.say(*lines)
        raise End(status)

    def put(self, name: str, *lines: str, add: bool = False) -> None:
        name = name.removeprefix(D + "/")
        old = self.files.get(name, self.given.get(name, "").splitlines()) if add else []
        self.files[name] = [*old, *lines]


# --- sections 7 to 9 -------------------------------------------------------------------------------------------


def fname2stem(r: Run) -> None:
    if len(r.words) != 1:
        r.end(
            1,
            "fname2stem filename",
            "  Converts the name of a file to a stem",
            "  Eg, f.mgh f.nii f.nii.gz would return f",
            "  The file does not need to exist. See also stem2fname",
        )
    name = r.words[0].rstrip("/")
    folder, slash, last = name.rpartition("/")
    folder = folder.rstrip("/")
    for e in ("mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii"):
        if last.endswith("." + e) and last != "." + e:
            stem = last[: -len(e) - 1]
            if slash and not folder:
                r.err.append("Division by 0.")  # FS-2084
                raise End(1)
            r.end(0, stem if folder in ("", ".") else f"{folder}/{stem}")
    r.end(1, "ERROR: cannot determine stem")


def needed(r: Run, target: str, *sources: str) -> tuple[bool, int]:
    if not r.there(target):
        return True, 0
    for s in sources:
        if not r.there(s):
            return True, 1
        if r.age(s) < r.age(target):
            return True, 0
    return False, 0


def update_needed(r: Run) -> None:
    if len(r.words) < 2:
        r.end(1, "UpdateNeeded TargetFile SourceFile <SourceFile2 ...> ")
    yes, status = needed(r, *r.words)
    r.end(status, "1" if yes else "0")


def twice(text: str) -> bool:
    words = [(ln.split() or [""])[0] for ln in text.splitlines() if "#" not in ln]
    return len(set(words)) != len(words)


def checkxopts(r: Run) -> None:
    if not r.words:
        raise End(0)
    f = r.words[0]
    if not r.there(f):
        r.end(1, f"ERROR: cannot find {f}")
    if f not in r.given:
        r.err += [f"grep: {f}: Is a directory"] * 2
        raise End(0)
    if twice(r.given[f]):
        r.end(1, f"ERROR: multiple occurrences of a command in expert options file {f}")
    raise End(0)


# --- sections 10 and 11 -----------------------------------------------------------------------------------------


def python_error(r: Run, line: str) -> None:
    r.err.append(line)
    raise End(1)


def read_parameters(r: Run, name: str) -> dict:
    if name.startswith(FS):
        home = str(compare.blackbox.workspace() / compare.FS_HOME)
        text = Path(name.replace(FS, home)).read_text(encoding="utf-8")
    elif name in r.given:
        text = r.given[name]
    else:
        python_error(r, f"FileNotFoundError: [Errno 2] No such file or directory: '{name}'")
    return yaml.load(text, Loader=yaml.FullLoader)


def shown(v) -> str:
    return "[" + ", ".join(map(str, v)) + "]" if isinstance(v, list) else str(v)


def usage(config: dict, columns: int) -> list[str]:
    parts = []
    for name, p in config.items():
        n = name.upper()
        for f in p["flags"] if isinstance(p["flags"], list) else [p["flags"]]:
            take = p.get("nargs")
            words = "" if p.get("action") else f" {n}" if take is None else f" {n} [{n} ...]" if take == "+" else f" {n}" * take  # fmt: skip
            parts.append(f"[{f}{words}]")
    lines = ["usage: rca-config"]
    for k, p in enumerate(parts):
        if k and len(lines[-1]) + 1 + len(p) > columns - 2:
            lines.append(" " * 18 + p)
        else:
            lines[-1] += " " + p
    return lines


def rca_config(r: Run) -> None:
    w = r.words
    if len(w) < 2:
        r.end(1, "USAGE: recon-config source-config updated-config unknown-args-file args...")
    if len(w) == 2:
        python_error(r, "IndexError: list index out of range")
    config = read_parameters(r, w[0])
    flags: dict[str, str] = {}
    for name, p in config.items():
        wrong = f'error: config parameter "{name}": '
        if not p.get("flags"):
            r.end(1, wrong + "must specify valid flags")
        if p.get("action") is not None and p["action"] not in ("enable", "disable"):
            r.end(1, wrong + f'unknown action "{p["action"]}"')
        if p.get("action") is None and p.get("nargs") == 0:
            r.end(1, wrong + "if nargs is 0, use action specifier instead")
        if "value" not in p:
            r.end(1, wrong + "missing default value")
        for f in p["flags"] if isinstance(p["flags"], list) else [p["flags"]]:
            if f in flags:
                python_error(
                    r, f"argparse.ArgumentError: argument {f}: conflicting option string: {f}"
                )
            flags[f] = name
    args = w[3:]
    kinds: list[tuple] = []
    after = False
    for a in args:
        head = a.split("=", 1)[0]
        if after or a == "--":
            after = True
            kinds.append(("word",))
        elif a in flags:
            kinds.append(("flag", a, None))
        elif "=" in a and head in flags:
            kinds.append(("flag", head, a.split("=", 1)[1]))
        elif not a.startswith("-") or a == "-" or re.fullmatch(r"-\d+|-\d*\.\d+", a) or " " in a:
            kinds.append(("word",))
        else:
            kinds.append(("unknown",))
    unknown, k = [], 0

    def wrong_flag(flag: str, what: str) -> None:
        r.err += [
            *usage(config, int(r.call.env.get("COLUMNS") or 80)),
            f"rca-config: error: argument {flag}: {what}",
        ]
        raise End(2)

    while k < len(args):
        kind = kinds[k]
        k += 1
        if kind[0] != "flag":
            unknown.append(args[k - 1])
            continue
        _, flag, given = kind
        p = config[flags[flag]]
        action, take = p.get("action"), p.get("nargs")
        if action:
            if given is not None:
                wrong_flag(flag, f"ignored explicit argument {given!r}")
            p["value"] = action == "enable"
            continue
        if given is not None:
            values = [given]
        else:
            most = 1 if take is None else 10**9 if take == "+" else take
            values = []
            while (
                len(values) < most and k < len(args) and kinds[k][0] == "word" and args[k] != "--"
            ):
                values.append(args[k])
                k += 1
        if take is None and not values:
            wrong_flag(flag, "expected one argument")
        if take == "+" and not values:
            wrong_flag(flag, "expected at least one argument")
        if isinstance(take, int) and len(values) != take:
            wrong_flag(flag, f"expected {take} argument{'s' if take != 1 else ''}")
        p["value"] = values[0] if take is None else values
    lines = ["# auto-generated config file"]
    if v := r.call.env.get("FS_RECON_VERSION"):
        lines.append(f"# recon-all version: {v}")
    r.put(w[1], *lines)
    for name, p in config.items():
        r.put(
            w[1],
            "",
            f"{name}:",
            f"    value: {shown(p['value'])}",
            f"    flags: {shown(p['flags'])}",
            add=True,
        )
        for key in ("action", "nargs"):
            if key in p:
                r.put(w[1], f"    {key}: {p[key]}", add=True)
                break
        if "descr" not in p:
            python_error(r, "KeyError: 'descr'")
        r.put(w[1], f"    descr: {p['descr']}", add=True)
    r.put(w[2], *unknown)
    raise End(0)


def rca_config2csh(r: Run) -> None:
    if not r.words:
        python_error(r, "IndexError: list index out of range")
    for name, p in read_parameters(r, r.words[0]).items():
        if "value" not in p:
            r.end(1, f'error: config parameter "{name}" is missing value')
        v = p["value"]
        if isinstance(v, str):
            v = f"'{v}'" if '"' in v else f'"{v}"'
        elif v is None:
            v = "()"
        elif isinstance(v, bool):
            v = int(v)
        elif isinstance(v, list):
            v = f"( {' '.join(map(str, v))} )"
        r.say(f"set {name} = {v}")
    raise End(0)


# --- sections 12 to 14 ------------------------------------------------------------------------------------------


def head(r: Run, program: str, version: str, also: list[str]) -> None:
    folder = r.call.env.get("SUBJECTS_DIR", D)
    for i, w in enumerate(r.words):
        folder = r.words[i + 1] if w == "--sd" else folder
    lines = ["<date>", "", f"setenv SUBJECTS_DIR {folder}", f"cd {D}"]
    lines += [
        " ".join([f"{FS}/bin/{program}", *r.words]),
        "",
        VERSION,
        version,
        "<uname -a>",
        "pid <n>",
    ]
    r.say(*lines)
    for name in also:
        r.put(
            name,
            f"Log file for {program}"
            if program != "rca-long-tp-init"
            else "Log file for rca-base-init",
            *lines,
        )


def check_version(r: Run) -> None:
    w, env = r.words, dict(r.call.env)
    if not w or any("-help" in x for x in w) or w == ["--test"]:
        raise NotImplementedError
    if any("-version" in x for x in w):
        r.end(0, "$Id$")
    answer = subject = log = None
    folder, k = D, 0
    req = env.get("REQUIRE_FS_MATCH")
    while k < len(w):
        f = w[k]
        k += 1
        if f in ("--o", "--s", "--sd", "--log"):
            if k == len(w):
                r.end(1, f"ERROR: flag {f} requires one argument")
            v = w[k]
            k += 1
            answer = v if f == "--o" else answer
            subject = v if f == "--s" else subject
            folder = v if f == "--sd" else folder
            log = v if f == "--log" else log
        elif f in ("--require-match", "--no-require-match"):
            req = "1" if f == "--require-match" else "0"
        else:
            r.end(1, f"ERROR: Flag {f} unrecognized.", " ".join(w))
    if answer is None:
        r.end(1, "ERROR: must spec out file")
    if subject and not r.there(f"{folder}/{subject}"):
        r.end(1, f"ERROR: cannot find {subject}")
    head(r, "fs-check-version", "$Id$", [log] if log else [])

    def both(*lines: str) -> None:
        r.say(*lines)
        if log:
            r.put(log, *lines, add=True)

    both(f"Current FS Version {VERSION}")
    theirs = None
    if subject:
        at = f"{folder}/{subject}/scripts/build-stamp.txt"
        name = at.removeprefix(D + "/")
        if name in r.given:
            r.say(f"bstampfile exists {at}")
            theirs = r.given[name].strip()
        else:
            r.say(f"Subject does not have a bstampfile, copying {FS}/build-stamp.txt")
            r.put(name, VERSION)
            theirs = VERSION
        r.say(f"Subject FS Version: {theirs}")
    listed = "fs-allowed-versions.txt"
    file = r.given[listed].split() if listed in r.given else None

    def allowed(versions: list[str], variable: bool) -> int:
        for v in versions:
            if v == VERSION:
                both("found a match with current FS version in REQUIRE_FS_MATCH")
            if v == theirs:
                both("found a match with subject version in REQUIRE_FS_MATCH")
        if VERSION in versions and (theirs is None or theirs in versions):
            both("found a match with both current and subject")
            return 1
        if VERSION not in versions:
            both(
                f"ERROR: could not find a match for current version in {'REQUIRE_FS_MATCH' if variable else 'fsav'}"
            )
        if theirs is not None and theirs not in versions:
            if variable:
                r.say(f"ss 1 {subject} 1 {theirs}")
                both(
                    f"ERROR: ---could not find a match for {subject} subject version {theirs} in REQUIRE_FS_MATCH"
                )
            else:
                both("ERROR: could not find a match for subject version in fsav")
        both("  Options are:", *(f"   {v} {VERSION}" for v in versions))
        return 0

    if req is None and file is None:
        both("No constraints on version because REQ=UnSet and FsVerFile=NotThere")
        match = 1
    elif req == "0":
        both("No constraints on version because REQ=0")
        match = 1
    elif req == "1" or (req == "2" and file is None):
        if theirs is None:
            both("No constraints on version because " + ("REQ=1 but Subject=UnSpec" if req == "1" else "REQ=2 and fsav=NotThere and Subject=UnSpec"))  # fmt: skip
            match = 1
        else:
            match = int(theirs == VERSION)
            both("Current FreeSurfer build stamp matches that in subject" if match else "ERROR: subject and FreeSurfer build stamps do not match and a match is required")  # fmt: skip
    elif req in (None, "2", "NotSet"):
        if file is None:
            r.say(
                "<date>",
                "ERROR: fs-check-version should never get here",
                f"FREESURFER_HOME {FS}",
                f"SUBJECTS_DIR {D}",
            )
            r.end(1, "  fs-check-verion " + " ".join(w), f"  subject {subject}", "  REQ = NotSet", f"  fsav {D}/{listed}", "  fsav does not exist")  # fmt: skip
        both("FSAV " + " ".join(file) if file else "FSAV")
        match = allowed(file, False)
    else:
        match = allowed(req.replace(":", " ").split(), True)
    r.put(answer, str(match))
    both(f"#@#% fs-check-version match = {match}", "fs-check-version Done")
    raise End(0)


def check_os(r: Run) -> None:
    w = r.words
    if not w or "--help" in w:
        raise NotImplementedError
    if "--version" in w:
        r.end(0, "$Id$")
    use, folder, verbose, k = r.call.env.get("FS_CHECK_OS"), D, False, 0
    this = "<this system>"
    while k < len(w):
        f = w[k]
        k += 1
        if f == "--get":
            r.end(0, this)
        elif f == "--v":
            verbose = True
        elif f in ("--check", "--no-check"):
            use = "1" if f == "--check" else "0"
        elif f == "--sd":
            if k == len(w):
                r.end(1, "ERROR: flag --sd requires one argument")
            folder = w[k]
            k += 1
        else:
            r.end(1, f"ERROR: Flag {f} unrecognized.", " ".join(w))
    if "SUBJECTS_DIR" in r.call.env:
        r.end(1, "ERROR: SUBJETS_DIR not defined")
    if use is None:
        r.err.append("setenv: Too many arguments.")
        raise End(1)
    say = r.say if verbose else lambda *a: None
    if use == "0":
        say("Exiting with 0 because FS_CHECK_OS is 0")
        raise End(0)
    file = f"{folder}/fs-allowed-os.txt"
    if not r.there(file):
        say(f"Exiting with 0 because {file} does not exist")
        raise End(0)
    text = r.given[file.removeprefix(D + "/")].replace("@OS@", this)
    say(f"Current OS is {this}", "Allowable OSs are:", *text.splitlines())
    if this in text:
        say(f"Exiting with 0 because found a match to {this}")
        raise End(0)
    say(f"Exiting with 1 because could not find a match to {this}")
    raise End(1)


def csvprint(r: Run) -> None:
    w = r.words
    if not w:
        r.end(
            0,
            "USAGE: csvprint",
            "  --csv csvfile (can be a tsv file)",
            "  --f field1 <field2...>",
            "  --rid rid1 <rid2...> : match RID for ADNI",
            "  --s subjid1 <subjid2...> : create RID from FS subject name (leading 0s)",
            "  --v viscode <viscode> : match VISCODE for ADNI",
            "  --l Label : match Label for GSP",
        )
    lists: dict[str, list[str]] = {"field": [], "RID": [], "VISCODE": [], "Label": []}
    names = {"--f": "field", "--field": "field", "--rid": "RID", "--RID": "RID", "--s": "RID", "--v": "VISCODE", "--viscode": "VISCODE", "--l": "Label", "--label": "Label"}  # fmt: skip
    file, tabs, k = None, False, 0
    while k < len(w):
        f = w[k]
        k += 1
        if f == "--csv" or f in names:
            if k == len(w):
                r.end(1, f"ERROR: flag {f} requires 1 arguments")
            if f == "--csv":
                file = w[k]
                k += 1
                continue
            while k < len(w) and not (len(w[k]) >= 3 and w[k].startswith("--")):
                x = w[k]
                if f == "--s":
                    if not re.fullmatch(r"\s*[+-]?\d+(_\d+)*\s*", x):
                        python_error(
                            r, f"ValueError: invalid literal for int() with base 10: {x!r}"
                        )
                    x = str(int(x))
                lists[names[f]].append(x)
                k += 1
        elif f == "--tsv":
            tabs = True
        else:
            r.end(1, f"ERROR: flag {f} not recognized")
    if not file:
        r.end(1, "ERROR: csv file needed")
    if not lists["field"]:
        r.end(1, "ERROR: field needed")
    if not r.there(file):
        python_error(r, f"FileNotFoundError: [Errno 2] No such file or directory: {file!r}")
    if file not in r.given:
        python_error(r, f"IsADirectoryError: [Errno 21] Is a directory: {file!r}")
    by = "\t" if file.endswith(".tsv") or (tabs and not file.endswith(".csv")) else ","
    text = r.given[file].replace("\r\n", "\n")
    rows = list(csv.reader(io.StringIO(text), delimiter=by, quotechar='"'))
    if not rows:
        raise End(0)
    first, rows = rows[0], rows[1:]
    wanted = {}
    for name in ("RID", "VISCODE", "Label"):
        if lists[name]:
            if name not in first:
                r.end(1, f"ERROR: cannot find field {name} in {first}")
            wanted[first.index(name)] = lists[name]
    for name in lists["field"]:
        if name not in first:
            r.end(1, "", f"ERROR: cannot find field {name} in {first}", "")
    columns = [first.index(name) for name in lists["field"]]
    for row in rows:
        good = True
        for c, values in wanted.items():
            if c >= len(row):
                python_error(r, "IndexError: list index out of range")
            if row[c] not in values:
                good = False
                break
        if not good:
            continue
        for c in columns:
            if len(row) == c:
                python_error(r, "IndexError: list index out of range")
            if len(row) < c or not row[c]:
                good = False
                break
        if good:
            r.say(*"".join(row[c] + " " for c in columns).split("\n"))
    raise End(0)


# --- section 15 -------------------------------------------------------------------------------------------------


def seg_diff(r: Run) -> None:
    w = r.version_first("mri_seg_diff")
    if not w or w == ["--help"]:
        raise NotImplementedError
    names = {"--seg1": "Seg1", "--seg": "Seg1", "--seg2": "Seg2", "--diff": "Diff", "--diff-in": "InDiff", "--merged": "Merged"}  # fmt: skip
    got: dict[str, str] = {}
    force, only, k = 0, False, 0

    def stop(*lines: str) -> None:
        r.err += lines
        raise End(255)

    while k < len(w):
        f = w[k]
        k += 1
        if f.lower() in names:
            if k == len(w):
                stop(f"ERROR: {f} flag needs 1 argument")
            got[names[f.lower()]] = w[k]
            k += 1
        elif f.lower() == "--diff-force":
            force = 1
        elif f.lower() in ("--checkopts", "--nocheckopts"):
            only = f.lower() == "--checkopts"
        elif f.lower() == "--version":
            r.end(1, "8.2.0")
        else:
            more = [f"       Did you really mean -{f} ?"] if re.match("-[^-]", f) else []
            stop(f"ERROR: Option {f} unknown", *more)
    a, b, diff, given, merged = (got.get(n) for n in ("Seg1", "Seg2", "Diff", "InDiff", "Merged"))
    for bad, line in (
        (not a, "need an input segmentation"),
        (not diff and not given, "no diff file specified"),
        (diff and given, "cannot specify --diff and --diff-in"),
        (diff and not b, "--seg2 with --diff"),
        (diff and merged, "cannot spec --merged with --diff"),
        (given and not merged, "must spec --merged with --diff-in"),
        (given and b, "cannot spec --seg2 with --diff-in"),
    ):
        if bad:
            r.end(1, f"ERROR: {line}")
    if only:
        raise End(0)
    r.say("", "8.2.0", f"cwd {D}", "cmdline mri_seg_diff " + " ".join(w) + " ")
    r.say("sysname  <sysname>", "hostname <hostname>", "machine  <machine>", "user     <user>")
    r.say(*(f"{n:8} {got.get(n, '(null)')}" for n in ("Seg1", "Seg2", "Diff", "InDiff", "Merged")), f"ForceDiff {force}")  # fmt: skip
    if "SUBJECTS_DIR" in r.call.env:
        r.end(1, "ERROR: SUBJECTS_DIR not defined in environment")
    volumes = segmentations()

    def read(name: str):
        if name not in volumes:
            r.err.append(f"error: mghRead({D}/{name}, -1): could not open file")
            raise End(1)
        v = np.trunc(volumes[name]).astype(np.int64)
        return v[..., 0] if v.ndim == 4 else v

    def write(name: str, v) -> None:
        if name.startswith("none/"):
            r.err.append(f"error: mghWrite({name}, -1): could not open file")
        elif name.endswith(".xyz"):
            r.err.append(f"error: unknown file type for file ({name})")
        else:
            kind = "int32" if name.endswith(".nii.gz") else ">i4"
            r.files[name] = [compare.volume_line(name, kind, v).split(": ", 1)[1]]
        raise End(0)

    x = read(a)
    if diff:
        r.say("Computing difference between segmentations")
        y = read(b)
        x = x[: y.shape[0], : y.shape[1], : y.shape[2]]  # (FS-1807, where the first is the larger)
        same = (x == y).all()
        if same:
            r.say("No difference found.")
            if not force:
                raise End(0)
            r.say(" ... but saving diff file anyway.")
        else:
            r.say("A difference found, saving.")
        write(diff, np.where(x == y, 256, y))
    r.say("Merging difference segmentation")
    y = read(given)
    write(merged, np.where(y == 256, x, y))


def segmentations() -> dict[str, np.ndarray]:
    import nibabel as nib

    with tempfile.TemporaryDirectory(dir=HERE) as t:
        cases.volumes(Path(t))
        return {p.name: np.asarray(nib.load(p).dataobj) for p in Path(t).glob("*.mgz")}


# --- sections 2 to 6: the scripts that start programs -----------------------------------------------------------


class Script(Run):
    """The longitudinal scripts: a line goes to the named files too; a program is a stand-in."""

    def tell(self, line: str, *files: str | None) -> None:
        for ln in line.split("\n"):
            self.say(ln)
            for f in files:
                if f:
                    self.put(f, ln, add=True)

    def program(
        self, words: str, *logs: str | None, timed: bool = False, apart: bool = False
    ) -> int:
        """A stand-in's run: what it prints and makes, its status."""
        name = words.split()[0]
        self.counts[name] = n = self.counts.get(name, 0) + 1
        fail = self.call.env.get("FAIL") in (name, f"{name}:{n}")
        lines = [] if name == "cp" else ["stand-in " + words]
        if name == "cp":
            *_, a, b = words.split()
            a = a if a.startswith("/") or a.startswith(D) else f"{self.at}/{a}"
            b = b if b.startswith("/") or b.startswith(D) else f"{self.at}/{b}"
            if self.there(a):
                self.copy(a, b)
            else:
                fail = True
                lines = [f"cp: cannot stat '{a}': No such file or directory"]
        elif fail:
            if apart:
                self.err.append(f"stand-in {name} fails")
            else:
                lines.append(f"stand-in {name} fails")
        else:
            self.made(name, words.split())
            lines += ["12.5 sum of squared differences"] if name == "mri_diff" else []
        if timed:
            status = 1 if name == "cp" else 3
            lines += [f"Command exited with non-zero status {status}"] if fail else []
            lines += TIMED
        for ln in lines:
            self.tell(ln, *logs)
        return 3 if fail else 0

    def copy(self, a: str, b: str) -> None:
        a = re.sub("/+", "/", a).removeprefix(D + "/")
        self.put(
            re.sub(r"/\./", "/", b), *self.given.get(a, "").splitlines() or self.files.get(a, [])
        )

    def made(self, name: str, words: list[str]) -> None:
        makes = cases.MAKES[name]
        out: list[str] = []
        if makes == "last":
            out = [words[-1]]
        elif makes.startswith("@"):
            out = [words[int(m[1:])] for m in makes.split()]
        else:
            take = False
            for w in words[1:]:
                if w.startswith("--") or w == "-out":
                    take = w in makes.split()
                elif take:
                    out.append(w)
        for f in out:
            f = f if f.startswith(D) or f.startswith("/tmp") else f"{self.at}/{f}"
            if not f.startswith("/tmp"):
                self.put(re.sub("/+", "/", f), name)

    at = D


def base_init(r: Script) -> None:
    w = r.words
    if not w or "-help" in w:
        raise NotImplementedError
    if "--version" in w:
        r.end(0, "rca-base-init 8.2.0")
    opt = {"invol": "orig.mgz", "log": None, "cf": None, "sf": None}
    base, points, affine, init, strip, k = None, [], False, True, True, 0
    while k < len(w):
        f = w[k]
        k += 1
        value = {"-base": 1, "-s": 1, "-base-affine": 1, "-tp": 1, "-base-tp": 1, "-base-invol": 1, "-log": 1, "-cf": 1, "-sf": 1, "-sd": 1}  # fmt: skip
        if f in value:
            if k == len(w):
                r.end(1, f"ERROR: flag {f} requires one argument")
            v = w[k]
            k += 1
        if f == "-sd":
            r.err.append("setenv: Too many arguments.")
            raise End(0)
        if f in ("-base", "-base-affine"):
            base, affine = v.rstrip("/").rpartition("/")[2], affine or f == "-base-affine"
        elif f == "-s":
            base = v
        elif f in ("-tp", "-base-tp"):
            if base is None:
                r.err.append("subjid: Undefined variable.")
                raise End(1)
            points.append(v.rstrip("/").rpartition("/")[2])
            if points[-1] == base:
                r.end(1, "ERROR: you need to specify a new ID for the base/template. ", "It cannot be one of the time points.", "Find more info at:", "http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing")  # fmt: skip
        elif f in ("-base-invol", "-log", "-cf", "-sf"):
            opt[f.removeprefix("-base-").removeprefix("-")] = v
        elif f in ("-nobase-init", "-base-init"):
            init = f == "-base-init"
        elif f in ("-noskullstrip", "-skullstrip"):
            strip = f == "-skullstrip"
        else:
            r.end(1, f"ERROR: Flag {f} unrecognized.", " ".join(w))
    if base is None:
        r.err.append("subjid: Undefined variable.")
        raise End(1)
    if not points:
        r.end(1, "ERROR: must specify subjects for base subject using -base-tp")
    b = f"{D}/{base}"
    log, own = opt["log"], f"{b}/scripts/rca-base-init.log"
    commands, state = (
        opt["cf"] or f"{b}/scripts/recon-all.cmd",
        opt["sf"] or f"{b}/scripts/recon-all-status.log",
    )
    r.given.pop(own.removeprefix(D + "/"), None)
    head(r, "rca-base-init", "rca-base-init 8.2.0", [own])
    if log == "none/r.log":
        raise NotImplementedError

    def command(words: str, may_fail: bool = False) -> int:
        r.tell(f"\n {words} \n", log, commands, own)
        s = r.program(words, log, own, timed=True)
        if s and not may_fail:
            r.end(1, "ERROR:")
        return s

    def of(name: str) -> str:
        return " ".join(f"{D}/{p}/mri/{name}" for p in points)

    def ltas(after: str = "") -> str:
        return " ".join(f"{b}/mri/transforms/{p}_to_{base}{after}.lta" for p in points)

    if init:
        r.tell("#" + "-" * 44, log, commands)
        r.tell("#@# Longitudinal Base Subject Creation <date>", state, log, commands, own)
        r.tell(b, log, own)
        r.at = b
        r.put(f"{b}/base-tps", *points)
        differ = False
        for p in points[1:]:
            differ |= command(f"mri_diff --notallow-pix --notallow-geo {D}/{p}/mri/rawavg.mgz {D}/{points[0]}/mri/rawavg.mgz", True) != 0  # fmt: skip
        if differ:
            r.tell("\n" + "*" * 79, log, own)
            r.tell(
                "WARNING: Image parameters differ across time, maybe due to aquisition changes?",
                log,
                own,
            )
            r.tell(
                "         Consistent changes in, e.g., resolution can potentially bias a ", log, own
            )
            r.tell(
                "         longitudinal study! You can check image parameters by running mri_info",
                log,
                own,
            )
            r.tell("         on each input image. Will continue in 10 seconds ...", log, own)
            r.tell("*" * 79 + "\n", log, own)
        t = "mri_robust_template --mov "
        if len(points) == 1:
            command(f"make_upright {of('norm.mgz')} {b}/mri/norm_template.mgz {ltas()}")
            command(f"mri_convert -rt cubic -at {ltas()} {of(opt['invol'])} {b}/mri/orig.mgz")
        else:
            if affine:
                command(
                    f"{t}{of('norm.mgz')} --lta {ltas('_norm')} --template {b}/mri/norm1_template.mgz --average 1 --sat 4.685"
                )
                command(
                    f"{t}{of('T1.mgz')} --lta {ltas('_affine')} --average 1 --template {b}/mri/head_template.mgz --sat 4.685 --ixforms {ltas('_norm')} --affine"
                )
                command(
                    f"{t}{of('norm.mgz')} --lta {ltas()} --average 1 --template {b}/mri/norm_template.mgz --sat 4.685 --ixforms {ltas('_affine')}"
                )
            else:
                command(
                    f"{t}{of('norm.mgz')} --lta {ltas()} --template {b}/mri/norm_template.mgz --average 1 --sat 4.685"
                )
            command(
                f"{t}{of(opt['invol'])} --average 1 --ixforms {ltas()} --noit --template {b}/mri/orig.mgz"
            )
        r.at = f"{b}/mri/transforms"
        r.tell(r.at, log)
        for p in points:
            command(
                f"mri_concatenate_lta -invert1 {p}_to_{base}.lta identity.nofile {base}_to_{p}.lta"
            )
        r.put(f"{b}/touch/base.touch")
    if strip:
        r.tell("Preparing for skull stripping", own)
        out = f"{b}/mri/brainmask_template.mgz"
        if len(points) == 1:
            command(f"mri_convert -at {ltas()} -rt nearest {of('brainmask.mgz')} {out}")
        else:
            command(
                f"mri_robust_template --mov {of('brainmask.mgz')} --average 0 --ixforms {ltas()} --noit --finalnearest --template {out}"
            )
    for ln in (" ", "Started at <date> ", "Ended   at <date>", "rca-base-init Done"):
        r.tell(ln, log)
    raise End(0)


def longmc(r: Script, words: list[str] | None = None, logs: tuple = ()) -> None:
    """``words``, ``logs``: as a step of ``rca-long-tp-init``, its output into that script's log too."""
    w = r.words if words is None else words
    if not w or "--help" in w:
        raise NotImplementedError
    if "-version" in w:
        r.end(0, "longmc 8.2.0")
    point = base = subject = log = None
    hires, k = False, 0
    force = r.call.env.get("RCA_LONGMC_FORCE_UPDATE", "1") == "1"
    while k < len(w):
        f = w[k]
        k += 1
        need = 2 if f in ("-long", "-longitudinal") else 1 if f in ("-s", "--s", "-sd", "--sd", "--log", "--tmp", "--tmpdir") else 0  # fmt: skip
        if len(w) - k < need:
            r.end(1, f"ERROR: flag {f} requires one argument")
        v = w[k : k + need]
        k += need
        if need == 2:
            point, base = (x.rstrip("/").rpartition("/")[2] for x in v)
            subject = f"{point}.long.{base}"
        elif f in ("-s", "--s"):
            subject = v[0]
        elif f in ("-sd", "--sd"):
            r.err.append("setenv: Too many arguments.")
            raise End(0)
        elif f == "--log":
            log = v[0]
        elif f in ("--nolog", "--no-log"):
            log = ""
        elif f.lstrip("-") in ("conf2hires", "no-conf2hires"):
            hires = "no-" not in f
        elif f.lstrip("-") in ("force-update", "no-force-update"):
            force = "no-" not in f
        elif f not in ("--tmp", "--tmpdir", "--cleanup", "--nocleanup"):
            r.end(1, f"ERROR: Flag {f} unrecognized.", " ".join(w))
    for x in (point, base):
        if x is not None and not r.there(f"{D}/{x}"):
            r.end(1, f"ERROR: cannot find {x}")
    folder = f"{D}/{point or ''}/mri/orig"
    runs = sorted(f for f in r.given if re.fullmatch(rf"{point}/mri/orig/\d\d\d\.mgz", f))
    if len(runs) > 1:
        runs = [
            f"{point}/mri/orig/{n}.mgz" for n in FOLDER_ORDER if f"{point}/mri/orig/{n}.mgz" in runs
        ]
    if not runs:
        r.err.append(f"find: '{folder}': No such file or directory")
        for ln in (f"ERROR: no CROSS run data found in {folder}. Make sure to", "have a volume called 001.mgz there.", "If you have a second run of data call it 002.mgz, etc.", "See also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion"):  # fmt: skip
            r.tell(ln, log)
        raise End(1)
    runs = [f"{D}/{f[:-4]}" for f in runs]
    if len(runs) > 1:
        for x in runs:
            for e in (".lta", "-iscale.txt"):
                if not r.there(x + e):
                    r.end(1, f"ERROR: cannot find {x}{e}")
    move = f"{D}/{base}/mri/transforms/{point}_to_{base}.lta"
    if not r.there(move):
        r.end(1, f"ERROR: cannot find {move}")
    s = f"{D}/{subject}"
    own = f"{s}/scripts/longmc.log" if log is None else log
    mine, r.words = r.words, w
    if own:
        r.given.pop(own.removeprefix(D + "/"), None)
    before = len(r.out)
    head(r, "longmc", "longmc 8.2.0", [own] if own else [])
    for f in logs:
        if f:
            r.put(f, *r.out[before:], add=True)
    r.words = mine
    files = (own, *logs)

    def command(words: str) -> None:
        r.tell(f"\n {words} \n", *files)
        if r.program(words, *files):
            r.tell("ERROR:", *logs)
            raise End(1)

    def when(target: str, *sources: str, logged: bool = True) -> bool:
        if force or needed(r, target, *sources)[0]:
            return True
        r.tell(f"Update not needed for {target}", *(files if logged else logs))
        return False

    orig, raw, t = f"{s}/mri/orig.mgz", f"{s}/mri/rawavg.mgz", f"{D}/{point}"
    if len(runs) == 1:
        run = runs[0] + ".mgz"
        if when(orig, move, run):
            command(f"mri_convert -at {move} -odt uchar -rt cubic {run} {orig}")
        if not hires:
            if when(raw, move, run):
                command(f"mri_convert -at {move} -rt cubic {run} {raw}")
        else:
            conf, to = (f"{s}/mri/transforms/rawavgcross2{x}.lta" for x in ("conf", "base"))
            if when(raw, conf, run):
                command(
                    f"tkregister2_cmdl --noedit --mov {t}/mri/rawavg.mgz --targ {t}/mri/orig.mgz --regheader --reg /tmp/tmp.<6>.dat --ltaout {conf}"
                )
                command(f"mri_concatenate_lta {conf} {move} {to}")
                command(
                    f"mri_vol2vol --mov {t}/mri/rawavg.mgz --targ {D}/{base}/mri/orig.mgz --reg {to} --no-resample --o {raw}"
                )
    else:
        for x in runs:
            words = f"cp {x}.lta {x}-iscale.txt {s}/mri"
            r.tell(f"\n {words} \n", *files)
            for e in (".lta", "-iscale.txt"):
                r.copy(x + e, f"{s}/mri/{x.rpartition('/')[2]}{e}")
            if when(f"{x}-to-base.lta", f"{x}.lta", move):
                command(f"mri_concatenate_lta {x}.lta {move} {x}-to-base.lta")
        to_base = [f"{x}-to-base.lta" for x in runs]
        volumes = [f"{x}.mgz" for x in runs]
        if when(orig, *volumes, *to_base, logged=False):
            scales = " ".join(f"{x}-iscale.txt" for x in runs)
            command(
                f"mri_robust_template --mov {' '.join(volumes)} --ixforms {' '.join(to_base)} --average 1 --noit --template {raw} --iscalein {scales}"
            )
            command(f"mri_convert -odt uchar {raw} {orig}")
    for ln in (" ", "Started at <date> ", "Ended   at <date>", *(f"Longmc-Run-Time-{x} <n>" for x in ("Sec", "Min", "Hours")), " ", "longmc Done"):  # fmt: skip
        r.tell(ln, *files)
    raise End(0)


#: The order in which this machine's file system listed the made folder (FS-2081).
FOLDER_ORDER = ["002", "003", "001"]


def long_init(r: Script) -> None:
    w = r.words
    if not w or "-help" in w:
        raise NotImplementedError
    if "--version" in w:
        r.end(0, "rca-long-tp-init 8.2.0")
    env = r.call.env
    force = env.get("FS_RCA_LONG_TP_INIT_CP_FORCE", "0") != "0"
    keep = env.get("FS_RCA_LONG_TP_INIT_CP_FP", "0") != "0"
    point = base = subject = log = commands = expert = None
    samseg = volume = hires = again = False
    run, hemis, k = True, ["lh", "rh"], 0
    while k < len(w):
        f = w[k]
        k += 1
        need = 2 if f in ("-long", "-longitudinal", "-long-samseg") else 1 if f in ("-s", "-subject", "-subjid", "-sid", "-sb", "-sd", "-hemi", "-expert", "-log", "-cf", "-sf") else 0  # fmt: skip
        if len(w) - k < need:
            r.end(1, f"ERROR: flag {f} requires one argument")
        v = w[k : k + need]
        k += need
        if f == "-long-samseg":
            samseg, base, subject = True, v[0].rstrip("/").rpartition("/")[2], v[1]
        elif need == 2:
            point, base = (x.rstrip("/").rpartition("/")[2] for x in v)
            subject = f"{point}.long.{base}"
        elif f in ("-s", "-subject", "-subjid", "-sid"):
            subject = v[0].rstrip("/").rpartition("/")[2]
        elif f == "-sb":
            subject = v[0]
        elif f == "-sd":
            r.err.append("setenv: Too many arguments.")
            raise End(0)
        elif f == "-hemi":
            hemis = v
            if v[0] not in ("lh", "rh"):
                r.end(1, f"ERROR: hemi = {v[0]}, must be either lh or rh", "ERROR:")
        elif f == "-expert":
            expert = v[0]
            if not r.there(expert):
                r.end(1, f"ERROR: cannot find {expert}", "ERROR:")
        elif f in ("-log", "-cf"):
            log, commands = (v[0], commands) if f == "-log" else (log, v[0])
        elif f in ("-nolog", "-no-log"):
            log = None
        elif f in ("-uselongbasectrlvol", "-conf2hires", "--force-update"):
            volume, hires, again = (
                volume or f == "-uselongbasectrlvol",
                hires or f == "-conf2hires",
                again or f == "--force-update",
            )
        elif f == "-dontrun":
            run = False
        elif f in ("-cp-force", "-no-cp-force"):
            force = f == "-cp-force"
        elif f in ("-cp-fp", "-no-cp-fp"):
            keep = f == "-cp-fp"
        elif f != "-sf":
            r.end(1, f"ERROR: Flag {f} unrecognized.", " ".join(w))
    if subject is None:
        r.err.append("subjid: Undefined variable.")
        raise End(1)
    if point is None and not samseg:
        raise NotImplementedError
    s, b = f"{D}/{subject}", f"{D}/{base}"
    commands = commands or f"{s}/scripts/recon-all.cmd"
    head(r, "rca-long-tp-init", "rca-long-tp-init 8.2.0", [f"{s}/scripts/rca-base-init.log"])

    def stop_if(status: int) -> None:
        if status:
            r.end(1, "ERROR:")

    def copy(a: str, to: str, touch: str = "", said: bool = True) -> None:
        full = to if to.startswith(D) else f"{r.at}/{to}".replace("/./", "/")
        if not force and not needed(r, full, a)[0]:
            return
        words = f"cp {'-f -p ' if keep else ''}{a} {to}"
        if said:
            r.tell(f"\n {words} \n", log, commands)
        if run:
            stop_if(r.program(words, log, timed=True))
        if touch:
            r.put(f"{s}/touch/{touch}", words)

    def folder(at: str) -> None:
        r.at = at
        r.tell(at, log)

    if not samseg:
        if r.there(f"{b}/base-tps"):
            r.copy(f"{b}/base-tps", f"{s}/scripts/long.base-tps")
        else:
            r.err.append(f"cp: cannot stat '{b}/base-tps': No such file or directory")
        r.put(f"{s}/scripts/long.base", base)
        r.put(f"{s}/scripts/long.cross", point)
        theirs, mine = f"{D}/{point}/tmp/control.dat", f"{s}/tmp/control.dat"
        move = f"{b}/mri/transforms/{point}_to_{base}.lta"
        if r.there(theirs) and not volume:
            if needed(r, mine, theirs, move)[0] or again:
                words = f"mri_map_cpdat -in {theirs} -lta {move} -out {mine}"
                r.tell(f" {words} \n", log, commands)
                if run:
                    stop_if(r.program(words, log))
            else:
                r.tell("Long control.dat update not needed", log)
        words = f"longmc -long {point} {base} -s {subject}" + (" -conf2hires" if hires else "")
        for ln in r.given[expert].splitlines() if expert else []:
            words += (
                " " + " ".join(ln.split()[1:])
                if ln.split()[:1] == ["longmc"] and "#" not in ln
                else ""
            )
        r.tell(words, log)
        if run:
            status = 0
            try:
                longmc(r, words.split()[1:], (log,))
            except End as e:
                status = e.args[0]
            for ln in [*(["Command exited with non-zero status 1"] if status else []), *TIMED]:
                r.tell(ln, log)
            stop_if(status)
            r.put(f"{s}/touch/longmc.touch", words)
        folder(f"{s}/mri")
        copy(f"{b}/mri/brainmask.mgz", f"./brainmask_{base}.mgz")
        folder(f"{s}/mri")
        copy(f"{b}/mri/transforms/talairach.lta", "transforms/talairach.lta", "em_register.touch")
        copy(f"{b}/mri/aseg.mgz", f"aseg_{base}.mgz")
    for h in hemis:
        folder(f"{s}/scripts")
        for a, to in (("white", "orig"), ("white", "orig_white"), ("pial", "orig_pial")):
            copy(f"{b}/surf/{h}.{a}", f"{s}/surf/{h}.{to}")
    for h in hemis:
        folder(f"{s}/scripts")
        copy(f"{b}/surf/{h}.sphere", f"{s}/surf/{h}.sphere", f"{h}.sphmorph.touch", said=False)
    for h in hemis if not hires else []:
        folder(f"{s}/scripts")
        if not r.there(f"{s}/surf/{h}.orig_pial"):
            copy(f"{b}/surf/{h}.pial", f"{s}/surf/{h}.orig_pial")
    for ln in (" ", "Started at <date> ", "Ended   at <date>", "rca-long-tp-init Done"):
        r.tell(ln, log)
    raise End(0)


def add_new_tp(r: Script) -> None:
    w = r.words
    if len(w) < 2:
        raise NotImplementedError
    env = r.call.env
    if "SUBJECTS_DIR" in env and env["SUBJECTS_DIR"] is None:
        r.end(1, "", "ERROR: environment variable SUBJECTS_DIR not set", "  this can be done by setting it in the shell before executing", "")  # fmt: skip
    folder = env.get("SUBJECTS_DIR", D)
    if folder != D:
        r.end(1, "", f"ERROR: SUBJECTS_DIR {folder} does not exist.", "")
    r.say(f"INFO: SUBJECTS_DIR is {D}")
    base, new = w[:2]
    b, t = f"{D}/{base}", f"{D}/{new}"
    if not r.there(b):
        r.end(1, "", f"ERROR: cannot find {b}", "")
    if not r.there(t):
        r.end(1, "", f"ERROR: cannot find {t}", "     Make sure, this time point is processed with recon-all", "     cross sectionally before adding it to the base/template.", "")  # fmt: skip
    if not r.there(f"{b}/base-tps"):
        r.err += [
            f"cat: {b}/base-tps: No such file or directory",
            "BaseSubjsList: Subscript out of range.",
        ]
        raise End(1)
    old = r.given[f"{base.rstrip('/')}/base-tps"].split()
    tr = f"{b}/mri/transforms"
    affine = r.there(f"{tr}/{old[0]}_to_{base}_affine.lta")
    if affine:
        r.say("INFO: Affine Base ")
    if not r.there(f"{t}/mri/norm.mgz"):
        r.end(1, "", f"ERROR: cannot find {t}/mri/norm.mgz", "")
    if new in old:
        r.end(1, "", f"ERROR: {new} already contained in base {base}", "")

    def command(words: str, what: str) -> None:
        r.say("", words, "")
        if words.count("/_to_") or "/.lta" in words:
            raise NotImplementedError
        if r.program(words, apart=True):
            r.end(1, "", f"ERROR: error running {what}", "")

    lta = f"{tr}/{new}_to_{base}"
    norms = f"mri_robust_register --mov {t}/mri/norm.mgz --dst {b}/mri/norm.mgz --sat 4.685"
    command(f"{norms} --lta {lta}{'_norm' if affine else ''}.lta", "mri_robust_register")
    if affine:
        command(
            f"mri_robust_register --mov {t}/mri/T1.mgz --dst {b}/mri/T1.mgz --sat 4.685 --lta {lta}_affine.lta --ixform {lta}_norm.lta --affine",
            "mri_robust_register --affine",
        )
        command(
            f"{norms} --lta {lta}.lta --ixform {lta}_affine.lta", "mri_robust_register fine tune"
        )
    for p in old:
        if not r.there(f"{D}/{p}/mri/norm.mgz"):
            r.end(1, "", f"ERROR: cannot find {D}/{p}/mri/norm.mgz", "")
    mean = f"{b}/mri/norm.with_{new}"
    movs = " ".join(f"{D}/{p}/mri/norm.mgz" for p in [*old, new])
    ltas = " ".join(f"{tr}/{p}_to_{base}.lta" for p in [*old, new])
    command(
        f"mri_robust_template --mov {movs} --template {mean}.mgz --ixforms {ltas} --noit",
        "mri_robust_template",
    )
    words = f"mri_diff --pix-only --ssd {b}/mri/norm.mgz {mean}.mgz"
    r.say("", words, "")
    shown_before = len(r.out)
    fails = r.program(words, apart=True)
    del r.out[shown_before:]
    x = "" if fails else "12.5"
    r.put(f"{mean}.ssd.txt", x)
    r.say(f"Sum of squared differences to previous norm.mgz: {x} ")
    r.put(f"{b}/base-tps", new, add=True)
    if r.program(
        f"mri_concatenate_lta -invert1 {lta}.lta identity.nofile {tr}/{base}_to_{new}.lta",
        apart=True,
    ):
        r.end(1, "", "ERROR: error running mri_concatenate_lta", "")
    r.end(0, f"Base patched to include new TP {new}", "You only need to rerun new TP long:", f"recon-all -long {new} {base} -all", "")  # fmt: skip


def upright(r: Script) -> None:
    if len(r.words) < 3:
        raise NotImplementedError
    a, out, lta = r.words[:3]
    tmp = f"{out.rpartition('/')[0] or '.'}/tmp.make_upright.<n>"
    r.program(f"mri_convert --left-right-reverse-pix {a} {tmp}/tmp_reverse.mgz", apart=True)
    line = f"mri_robust_register  --mov {a}  --dst {tmp}/tmp_reverse.mgz --satit  --lta {tmp}/tmp_reverse.lta  --halfmov {out}  --halfmovlta {lta}"  # fmt: skip
    r.say(line)
    r.program(line.replace("  ", " "), apart=True)
    r.files = {k: v for k, v in r.files.items() if "tmp.make_upright" not in k}
    r.end(0, "make_upright done", "")


MODELS = {
    "UpdateNeeded": update_needed,
    "fsr-checkxopts": checkxopts,
    "fname2stem": fname2stem,
    "csvprint": csvprint,
    "rca-config": rca_config,
    "rca-config2csh": rca_config2csh,
    "fs-check-version": check_version,
    "fs-check-os": check_os,
    "mri_seg_diff": seg_diff,
    "make_upright": upright,
    "rca-base-init": base_init,
    "longmc": longmc,
    "rca-long-tp-init": long_init,
    "mri_add_new_tp": add_new_tp,
    **longitudinal.MODELS,
}


def answer(program: str, call: cases.Call) -> str | None:
    """The model's answer in the table's form; ``None``: a call the text leaves to the program (its usage, help)."""
    r = Script(call)
    try:
        MODELS[program](r)
    except End as e:
        status = e.args[0]
    except NotImplementedError:
        return None
    out = [f"status {status}"]
    out += compare.shown("\n".join(r.out) + "\n", "") if r.out else []
    out += ["standard error:", *compare.shown("\n".join(r.err) + "\n", "")] if r.err else []
    left = {re.sub("/+", "/", k).replace("/./", "/"): v for k, v in r.files.items()}
    left = {
        k: v for k, v in left.items() if v != r.given.get(k, "\0").splitlines() or k not in r.given
    }
    if any(n != "cp" for n in r.counts):
        left["calls.txt"] = []
    if left:
        out.append("files:")
        for name, lines in sorted(left.items()):
            if name == "calls.txt":
                out.append(f"  {name}: the calls")
            elif not lines:
                out.append(f"  {name}: empty")
            elif name.endswith((".mgz", ".nii.gz")) and program in (
                "mri_seg_diff",
                *longitudinal.MODELS,
            ):
                out.append(f"  {name}: {lines[0]}")
            else:
                out += [f"  {name}:", *compare.shown("\n".join(lines) + "\n", "  ")]
    return "\n".join(out)


def tables(show: bool) -> int:
    bad = 0
    for program in MODELS:
        text = (PROBE / "calls" / f"{program}.txt").read_text(encoding="utf-8")
        theirs = {b.split("\n", 1)[0]: b for b in text.split("\n## ")[1:]}
        same, left = 0, []
        for call in compare.CALLS[program]:
            if call.name.startswith("real") or call.memory:
                left.append(call.name)
                continue
            mine = answer(program, call)
            if mine is None:
                left.append(call.name)
                continue
            official = theirs[call.name].split("\n", 2)[2].rstrip("\n")
            if mine == official:
                same += 1
                continue
            bad += 1
            print(f"{program} {call.name}: DIFFERS")
            if show:
                a, b = official.split("\n"), mine.split("\n")
                k = next(
                    (i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y),
                    min(len(a), len(b)),
                )
                print(
                    f"   line {k} of {len(a)}, {len(b)}: {a[k : k + 2]}\n   the text: {b[k : k + 2]}"[
                        :600
                    ]
                )
        print(f"{program}: {same} the same; left to the program: {' '.join(left) or 'none'}")
    print("CHECK: ALL THE SAME" if bad == 0 else f"CHECK: {bad} DIFFER")
    return int(bad > 0)


def drawn(program: str, rng: np.random.Generator) -> cases.Call:
    pick = lambda *a: str(rng.choice(a))  # noqa: E731
    if program == "fsr-checkxopts":
        lines = [pick("", " ", "\t") + pick("mri_fill", "mris_smooth", "a", "A", "", "b#", "mri_convert", "x") + pick("", " -n 3", " # c", "\t-a") for _ in range(rng.integers(0, 6))]  # fmt: skip
        return cases.Call("drawn", ["x"], {"x": "\n".join(lines) + pick("", "\n")})
    if program == "csvprint":
        names = ["subject", "RID", "VISCODE", "Label", "a b", "x"]
        by = pick(",", "\t")
        width = int(rng.integers(1, 7))
        order = [names[i] for i in rng.permutation(6)[:width]]
        values = ["7", "41", "bl", "", " 7", '"7"', f'"a{by}b"', 'q"q', '"d""d"', "m06", "0"]
        rows = [by.join(pick(*values) for _ in range(max(0, width - int(rng.choice([0, 0, 0, 0, 1, 2]))))) for _ in range(rng.integers(0, 6))]  # fmt: skip
        file = pick("t.csv", "t.tsv", "t.txt")
        words = ["--csv", file, pick("--f", "--field"), *(pick(*names) if rng.random() < 0.2 else pick(*order) for _ in range(rng.integers(1, 4)))]  # fmt: skip
        words += ["--tsv"] if rng.random() < 0.5 else []
        for _ in range(int(rng.choice([0, 0, 1, 2]))):
            words += [pick("--rid", "--RID", "--s", "--v", "--viscode", "--l", "--label"), *(pick("7", "0041", "41", "bl", "m06", "-1", "--", "+7") for _ in range(rng.integers(0, 3)))]  # fmt: skip
        end = pick("\n", "\r\n")
        return cases.Call("drawn", words, {file: end.join([by.join(order), *rows]) + pick("", end)})
    words = [pick("-gca", "-fast", "--fast", "-no-slow", "-area", "-seed", "-names", "-gca=x", "-area=-1", "-names=q", "-seed=4", "-fast=2", "-all", "-s", "bert", "-1", "-.5", "-1e3", "-", "--", "", "a b", "-a b", "-gca=a b", "x=y", "-x=y", "it's") for _ in range(rng.integers(0, 9))]  # fmt: skip
    return cases.Call("drawn", cases.config(words), {"in.yaml": cases.CONFIG})


def at_random(n: int, seed: int) -> int:
    """The official program beside the model on drawn calls (never cached: small and many)."""
    ws = compare.blackbox.workspace()
    env = compare.blackbox.environment(ws)
    bad = 0
    for program in ("fsr-checkxopts", "csvprint", "rca-config"):
        differ, kinds = 0, {}
        for k in range(n):
            call = drawn(program, np.random.default_rng([seed, k, len(program)]))
            with tempfile.TemporaryDirectory(dir=HERE) as t:
                d = Path(t)
                call.lay(d)
                p = subprocess.run(
                    [program, *call.words],
                    cwd=d,
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=60,
                )
                mask = compare.masker(program)
                out = [f"status {p.returncode}"]
                out += compare.shown(mask(p.stdout), "") if p.stdout else []
                out += ["standard error:", *compare.shown(mask(p.stderr), "")] if p.stderr else []
                new = sorted(q for q in d.iterdir() if q.name not in call.files)
                out += ["files:"] if new else []
                for q in new:
                    out += compare.one_file(q.name, q, mask)
            mine = answer(program, call)
            kinds[p.returncode] = kinds.get(p.returncode, 0) + 1
            if mine != "\n".join(out):
                differ += 1
                if differ <= 3:
                    print(
                        f"{program} {call.words} {call.files}\n  official {out}\n  the text {mine}"[
                            :1500
                        ]
                    )
        bad += differ
        print(f"{program}: {n} drawn calls, {differ} differ; by status {kinds}")
    print("CHECK: ALL THE SAME" if bad == 0 else f"CHECK: {bad} DIFFER")
    return int(bad > 0)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--show", action="store_true")
    ap.add_argument("--random", type=int, default=0)
    ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    return at_random(a.random, a.seed) if a.random else tables(a.show)


if __name__ == "__main__":
    raise SystemExit(main())
