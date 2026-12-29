# SPDX-License-Identifier: Apache-2.0
"""Parity of ``fs_temp_file`` and ``getfullpath`` (the clean rooms of crate larmorx-fs-volumes,
written from ``specs/fs_temp_file.md`` and ``specs/getfullpath.md``) with FreeSurfer 8.2.0's
programs, which are run, never opened.

Every case runs FreeSurfer's program and larmorx twice, in a folder of files made for it: with
``reproduce``, larmorx must give the same exit status, standard output, standard error and files;
by default the same too, unless the case meets a defect: then the answer the spec defines, and the
defect named. ``getfullpath``'s default is checked against Python's own ``realpath``, not against
larmorx's code.

``fs_temp_file``'s six unpredictable characters, and the date, user and machine of ``--all-info``,
are masked. No run is stored in the oracle-output cache: a run depends on the folder around it,
which the cache's key does not hold, and takes some 15 ms.
"""

from __future__ import annotations

import contextlib
import itertools
import json
import os
import re
import shutil
import tempfile
from collections.abc import Callable, Iterable, Iterator, Mapping
from pathlib import Path

import numpy as np

from larmorx_validation import oracle_cache
from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-file-names"
TIMES = (Path(__file__).resolve().parents[3]
         / "investigations" / "freesurfer-cleanroom-volumes" / "results" / "time.json")  # fmt: skip
Answer = tuple[int, str, str]


def available() -> str:
    """Why the suite cannot run here, or an empty text."""
    try:
        from larmorx import _core
    except ImportError:
        return "larmorx is not built"
    if not hasattr(_core, "freesurfer_run"):
        return "larmorx._core.freesurfer_run is not built"
    if not freesurfer_env().get("FREESURFER_HOME"):
        return "FreeSurfer 8.2.0's package is not on this machine"
    return ""


#: The options that show a program's work or watch a voxel or a vertex. With one of them, or a variable whose
#: name begins with ``DIAG``, FreeSurfer's programs may print the licence file: a person's name, e-mail and key.
WATCHING = re.compile(r"-{1,2}(deb|dbg|diag|gdiag|verb|watch|vno).*|-{1,2}v", re.IGNORECASE)


#: The programs whose ``-v`` is something else, by their specifications: a volume to write
#: (specs/mri_make_uchar.md) and the version (mris_calc's help).
OTHER_V = ("mri_make_uchar", "mris_calc")
#: The options that sound so and are something else, by their program's specification, in any case: mri_diff's list of what differs; how much
#: a search says (specs/mris_fix_topology.md §1: the program's judged runs all have it). No line of theirs holds the licence.
NO_WATCHING = {
    "mri_diff": ("--verbose",),
    "mris_fix_topology": ("-verbose", "-verbose_low"),
}
#: The programs that take names of files and nothing else.
NAMES_ALONE = ("getfullpath",)


def watching(program: str, args: Iterable[str], env: Mapping[str, str]) -> str:
    """The first word or variable of a call for which FreeSurfer's program is never started (none: empty).
    larmorx's own answer to it is written from the specification and compared with nothing."""
    words = [] if program in NAMES_ALONE else [w for w in args if WATCHING.fullmatch(w)]
    if program in OTHER_V:
        words = [w for w in words if w.lower() != "-v"]
    words = [w for w in words if w.lower() not in NO_WATCHING.get(program, ())]
    return next(iter([*words, *(k for k in env if k.upper().startswith("DIAG"))]), "")


class NeverAskedError(RuntimeError):
    """A call that FreeSurfer's program must not get (:func:`watching`)."""


def official(
    program: str, args: list[str], where: Path, env: dict[str, str], seconds: float = 60
) -> Answer:
    """FreeSurfer's answer; no status when the program did not end in ``seconds``. A call that
    :func:`watching` names is refused before the program starts."""
    if word := watching(program, args, env):
        raise NeverAskedError(f"{program}: FreeSurfer's program is never run with {word}")
    home = freesurfer_env()
    env = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C",
           "FS_DISABLE_LANG": "1", **home, **env}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer",
                                 never="the key does not hold the folder's files")  # fmt: skip
    done = oracle_cache.run([program, *args], env=env, cwd=where, outputs=[], policy=policy,
                            timeout=seconds, runner=SUITE, inputs=[])  # fmt: skip
    # (as the bytes are: a carriage return stays one)
    out, err = (b.decode("utf-8", "replace") for b in (done.stdout_bytes, done.stderr_bytes))
    return done.returncode, out, err


def larmorx(
    program: str, args: list[str], where: Path, env: dict[str, str], mode: str
) -> tuple[Answer, list[str]]:
    """The clean room's answer, and its notices apart."""
    from larmorx import _core

    # (nothing is fetched from outside: a file that is not in the installation is not there)
    pairs = [*env.items(), ("LARMORX_UPSTREAM_DEFECTS", mode), ("LARMORX_OFFLINE", "1")]
    with contextlib.chdir(where):
        code, out, err = _core.freesurfer_run(program, args, pairs)
    lines = err.splitlines(True)
    notices = [s for s in lines if s.startswith("larmorx: ")]
    return (code, out, "".join(s for s in lines if s not in notices)), notices


# ---------------------------------------------------------------- getfullpath

FOLDERS = ("d1", "a b", "a  b", "real", "sp ace", "+1", "+0", "+", "=1", "sub/mri", "q*dir",
           "nomatch[x]", "t\tb", "%", "<", "-", "~x", "a:b", r"back\tslash", "closed")  # fmt: skip
FILES = ("d1/x.mgz", "d1/y.mgz", "d1/q r", "d1/*star", "a b/f", "+1/f", "sub/mri/aseg.mgz",
         "afile", "a", "B", "_c", ".h", "q r", "*s")  # fmt: skip


@contextlib.contextmanager
def names_folder() -> Iterator[Path]:
    """The folder of the names (``specs/getfullpath.md`` §7)."""
    folder = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-names-")))
    try:
        for d in FOLDERS:
            (folder / d).mkdir(parents=True)
        for f in FILES:
            (folder / f).write_text("")
        (folder / "lnk").symlink_to("real")
        (folder / "closed").chmod(0)
        yield folder
    finally:
        (folder / "closed").chmod(0o700)
        shutil.rmtree(folder)


#: Names by what they show; ``<DIR>`` is the folder's own name.
NAMES: dict[str, tuple[str, list[str]]] = {
    "plain": ("names without a shell's marks: both modes give FreeSurfer's answer, unnoted", [
        "d1", "d1/", "d1//", "d1/x.mgz", "d1//x.mgz", "nosuch", "d1/nosuch", "lnk/x", "lnk", "lnk/",
        "sub/mri/aseg.mgz", "sub/../d1/x", "d1/..", "d1/.", ".", "..", "/", "//", "///", "/.", "/tmp",
        "/etc/passwd", "<DIR>/d1/x.mgz", "<DIR>/lnk/x", "<DIR>", "nosuch/x", "afile/x", "a/.", "closed/x",
        "closed", ".h", "+x", "a,b", "a}", "a~", "'a'", '"a"', "a;b", "`ls`", "$HOME", "#a", "a#b", "a:b/x",
        "=x", "=1x", "x=1/y", "./~x/y", "[a", "a]", "!", "|/x", "&&/x", "1/x", "!!/x", "}", "-"]),
    "blanks": ("blanks: words, assignments, lists (FS-1173)", [
        "", " ", "  \t", " d1", "d1 ", "a b/f", "q r", "d1/x.mgz y", "d1/x 9x", "d1/x _z", "d1/x y=3", "d1/x y =3",
        "d1/x y= 3", "d1/x y = 3", "d1/x y = 3 z", "d1/x fname=real/q", "d1/x fname = real/q", "d1/x = 3",
        "d1/x fname", "d1/x fname=", "d1/x fname =", "= a", "(", "( a b )", "( a )", "( )", "(a b)", "d1/x (",
        "d1/x y=(a b)", "d1/x y=(", "d1/x y = ( a b", "d1/x y = ( a )", "d1/x fname=( d1/q lnk/z )", "( a ) b",
        "d1/x y+=3", "d1/x y=3=4", '"a b"', "d1/x y=~nouser", "d1/x y={a", "d1/x y=z*", "d1/x y=*"]),
    "subscripts": ("subscripted assignments (FS-1173)", [
        "d1 v[1]=3", "d1 v[1]", "d1 v[a]=3", "d1 v[]=3", "d1 v[1", "d1 v[1-2]=3", "d1 v[*]", "d1 v[1]x", "d1 v]",
        "d1 fname[1]=lnk/q", "d1 fname[2]=lnk/q", "d1 fname[0]=x", "d1 fname[01]=lnk/x", "d1 fname[1]",
        "d1 fname[1] = real/x", "d1 fname[1]= real/x", "d1 fname[1]=(", "d1 fname[1]=z*", "d1 fname[1]=d*",
        "d1 fname[1]={d1/x,}", "d1 fname[1]={,}", "d1 fname[1]=~nouser", "d1 argv[1]=3", "d1 argv[2]=x",
        "d1 argv[1]=(", "d1 dirname[1]=x", "{d1/x,a} fname[2]=d1/y", "( a b ) fname[2]= fname[1]=d1/x"]),
    "patterns": ("patterns, matched against the files (FS-1173)", [
        "d1/x*", "d?/x*", "*/x.mgz", "x*", "d1/*", "[a]", "[!a]", "[^a]", "[]a]", "[]", "[^]", "[^]a]", "[a]]", "[[a]", "d1//x*",
        "d*/", "d1/x*/", ".h*", ".*", ".*/x", r"\*s", r"d1/\*star", "back*", "t*/x", "a?b", "a?b/f", "**/x.mgz",
        "z* d1", "nomatch*", "nomatch*/x", "nomatch[x]/x", "q*/x", "^*", "^d1/*", "^s*/mri", "^s*/m*", "^d1/x*",
        "^nosuch/*", "/etc/pass?d", "~/x*", "=-*", "=1*"]),
    "braces": ("braces, a home folder, the folder stack (FS-1173)", [
        "{a,B}", "{a,{b,B}}/x", "d1/x{}", "a{}b", "{}", "{", "a{", "a{b,c", "{,d1}/x", "{[a,b],c}", "{~,a}",
        "~", "~/x", "~/ y", "~root:q", "~:q", "~nouser/x", "~nouser:x", "~*", "~x/../d1", "~{root,a}/x", "~'", "=0", "=0/x",
        "=00", "=1", "=1/x", "=-", "=-/x", "=9", "+1/f", "+0/f", "+/f", "./+1/f", "+9/f"]),
    "dashes": ("names that start with a dash: dirname's options (FS-1175)", [
        "-n", "-n/x", "-x/y", "--", "--/x", "--help", "--he", "--version", "--v", "--zero", "--z", "--zero=3",
        "--=3", "--foo/x", "-z", "-zz", "-zx", "-az", "--suffix=x", "( -- x )", "( -- -n/x )", "( -- -/x )",
        "( -z x )", "( -z x a/b )", "( x --help )", "{--zero,d1/x}"]),
    "tests": ("what the script's test reads as an operator (FS-1173)", [
        "%/x", "</x", "</../nosuch/x", ">/x", "==/x", "!/x", "(/x", ")/x", "^/x", "<=/x", "{a,)/y}", "( a / )",
        "( a % )", "( a %/b )", "( a //y %/b )", "( lnk/x 1/2 )", "( x +/b )", "( nosuch/x +/b )", "( x +/b +/b )",
        "( x &&/y )", "( nosuch/x ||/y )", "( nosuch/x >/y )", "( x !=/y )", "( x ==/y )", "( x </y )", "( x !/y )",
        "( x (/y )", "( x +/b a/y )"]),
    "backslashes": ("backslashes, read by the script's echo (FS-1174)", [
        "\\x", "\\", "\\\\", "d1/\\", r"\t", r"\n", r"\a", r"\b", r"\e", r"\f", r"\r", r"\v", r"\0", r"\08",
        r"\0101", r"\0777", r"\1", r"\c", r"x\cy", r"nosuch\t/x", r"back\tslash/x", r"back\tslash"]),
}  # fmt: skip

PIECES = ["d1", "a b", "a", "b", "real", "lnk", "sub", "mri", "x.mgz", "nosuch", "f", "B", "+1", "+0", "+", "=1",
          "=0", "=-", "=2", "~", "~root", "~nouser", "*", "?", "d*", "q*", "x*", "nomatch*", "[ab]", "[^a]", "[d]1",
          "{a,B}", "{d1,sub}", "{}", "{", "}", "a{", "{,1}", "\\t", "\\", "\\c", "\\0101", "\\n", "-", "-n", "-z", "--",
          "--zero", "--help", "-x", "--foo", "=", "x=1", "y", "_c", "9x", "v[1]=2", "v[a]=2", "v[1-2]", "v[*]", "%", "*s",
          "back\\tslash", "t\tb", "nomatch[x]", "closed", ".", "..", ".h", ".*", "afile", "!", "$", "'", '"', ";",
          "(", ")", "&", "|", "<", ">", "#", ":", ",", "@", "^", "`"]  # fmt: skip
JOINTS = ("", "/", "/", "/", " ", " ", "\t", "//", "  ")
#: Where the seeded names of each tier are run: the count of names and the folder.
RANDOM = {"smoke": ((300, "."),), "standard": ((2000, "d1"), (2000, "sp ace"), (2000, "."))}


def draw(rng: np.random.Generator) -> str:
    """A name made of pieces."""
    n = int(rng.integers(1, 5))
    s = str(rng.choice(["", "", "", "", "/", " ", "~/"]))
    for k in range(n):
        s += PIECES[int(rng.integers(len(PIECES)))]
        if k < n - 1 or rng.random() < 0.1:
            s += JOINTS[int(rng.integers(len(JOINTS)))]
    return s


def as_given(name: str, where: Path) -> Answer:
    """The answer of ``specs/getfullpath.md`` §2, by Python's own functions."""
    if not name:
        return 1, "getfullpath filename\n", ""
    bare = name.rstrip("/")
    head, _, last = bare.rpartition("/")
    folder = "/" if not bare or (not head.strip("/") and "/" in bare) else head.rstrip("/") or "."
    last = last or "/"
    try:
        kind = os.stat(where / folder)
    except OSError:
        return 1, f"ERROR: cannot find {folder}\n", ""
    if not os.path.isdir(where / folder):
        return 1, "", f"{folder}: Not a directory.\n"
    if not kind.st_mode & 0o100:
        return 1, "", f"{folder}: Permission denied.\n"
    return 0, f"{os.path.realpath(where / folder)}/{last}\n", ""


NOT_REPRODUCED = "does not reproduce"


def compare_name(name: str, where: Path, env: dict[str, str]) -> tuple[str, str]:
    """What is wrong with larmorx's two answers to ``name`` (empty: nothing), and the defect."""
    theirs = official("getfullpath", [name], where, env)
    mine, notices = larmorx("getfullpath", [name], where, env, "reproduce")
    default, named = larmorx("getfullpath", [name], where, env, "fix")
    want = as_given(name, where)
    wrong = []
    if mine != theirs and not any(NOT_REPRODUCED in n for n in notices):
        wrong.append(f"reproduce {mine} / {theirs}")
    if default != want:
        wrong.append(f"default {default} / {want}")
    if bool(named) != (want != theirs) or len(named) > 1:
        wrong.append(f"notices {named}, FreeSurfer {theirs}")
    apart = any(NOT_REPRODUCED in n for n in notices)
    defect = NOT_REPRODUCED if apart else named[0].split()[3] if named else ""
    return "; ".join(wrong), defect


def run_names(case: Case, checks: CheckList) -> None:
    kind, what = case.payload
    counts: dict[str, int] = {}
    wrong = []
    with names_folder() as folder:
        env = {"HOME": str(folder / "real")}
        where = folder
        if kind == "names":
            names = [n.replace("<DIR>", str(folder)) for n in NAMES[what][1]]
        elif kind == "recorded":
            names = recorded_names()
        else:
            count, inside, seed = what
            rng, where = np.random.default_rng(seed), folder / inside
            names = [draw(rng) for _ in range(count)]
        for name in names:
            problem, defect = compare_name(name, where, env)
            counts[defect] = counts.get(defect, 0) + 1
            if problem:
                wrong.append(f"{name!r}: {problem}".replace(str(folder), "<DIR>"))
    checks(f"{len(names)} names", not wrong, metric="count", value=len(wrong), threshold=0,
           detail="; ".join(wrong[:5])[:1500])  # fmt: skip
    if kind == "recorded" or what == "plain":
        checks("no defect met", set(counts) == {""}, detail=str(counts))
    met = ", ".join(f"{k} {v}" for k, v in sorted(counts.items()) if k)
    checks("the defects met", True, metric="names", value=len(names) - counts.get("", 0),
           threshold="reported", detail=met or "none")  # fmt: skip


def recorded_names() -> list[str]:
    """The names seg2cc gives it in FreeSurfer's recorded runs of recon-all."""
    root = workspace()
    runs = (
        sorted((root / "oracles" / "freesurfer-8.2.0" / "runs").glob("*/subjects/*/mri"))
        if root
        else []
    )
    # (a longitudinal run links the subjects it read beside its own)
    runs = [mri for mri in runs if not mri.parent.is_symlink()]
    return [str(mri / f) for mri in runs for f in ("aseg.auto_noCCseg.mgz", "norm.mgz")]


# ---------------------------------------------------------------- fs_temp_file

VARIABLES = ("FS_TMPDIR", "TMPDIR", "TMP", "TEMP", "TEMPDIR")
#: What a variable or ``--base`` may name.
PLACES = ("<DIR>/there", "<DIR>/there/", "<DIR>/a b", "<DIR>/link", "there", "./there", "<DIR>/nosuch",
          "<DIR>/file", "<DIR>/readonly", "")  # fmt: skip


def temp_cases() -> dict[str, tuple[list[str], dict[str, str]]]:
    """name -> (arguments, variables)."""
    out: dict[str, tuple[list[str], dict[str, str]]] = {"recon-all": ([], {})}
    for v in VARIABLES:
        out[f"{v}"] = ([], {v: "<DIR>/there"})
        out[f"{v}-unusable"] = ([], {v: "<DIR>/nosuch"})
    for a, b in itertools.pairwise(VARIABLES):
        out[f"{a}-before-{b}"] = ([], {b: "<DIR>/other", a: "<DIR>/there"})
        out[f"{a}-unusable-then-{b}"] = ([], {a: "<DIR>/readonly", b: "<DIR>/other"})
    out["all-unusable"] = ([], dict.fromkeys(VARIABLES, "<DIR>/nosuch"))
    out["TEMPDIR-empty"] = ([], {"TEMPDIR": ""})
    for k, place in enumerate(PLACES):
        out[f"FS_TMPDIR-place-{k}"] = ([], {"FS_TMPDIR": place})
        out[f"base-place-{k}"] = (["--base", place], {})
        out[f"base-place-{k}-others"] = (["-b", place], {"FS_TMPDIR": "<DIR>/there", "TMPDIR": "<DIR>/other"})  # fmt: skip
        out[f"base-place-{k}-TEMPDIR-unusable"] = (["-b", place], {"TEMPDIR": "<DIR>/nosuch"})
    base = ["--base", "<DIR>/there"]
    for k, s in enumerate(
        (".mgz", "", " x", "-x", "a/b", "/", "XXXXXX", "é", "x" * 246, "x" * 245, ".", "\n")
    ):
        out[f"suffix-{k}"] = ([*base, "--suffix", s], {})
    for k, args in enumerate((
        ["--scratch"], ["--scratch", *base], [*base, "--scratch"], ["-s", ".mgz", "--scratch"],
    )):  # fmt: skip
        for tag, env in (("", {}), ("-set", {"FS_TMPDIR": "<DIR>/other"}), ("-empty", {"FS_TMPDIR": ""}),
                         ("-TMPDIR", {"TMPDIR": "<DIR>/other"})):  # fmt: skip
            out[f"scratch-{k}{tag}"] = (args, env)
    for k, line in enumerate((
        "-s", "-b", "--suffix", "-s -b", "-s -b x", "-b <DIR>/there -s", "--foo", "-s=.mgz", "-sb", "-version",
        "-s .mgz x", "x", "--scratch x", "-h", "--help", "-h -h", "--help --version", "--help x", "x --help",
        "-s -h", "-h -s", "--version", "--all-info", "--version --all-info", "--all-info --version",
        "--version --version", "--version -s .mgz", "--all-info --all-info", "--version --help", "--versionx",
        "--scratch --version", "-s .mgz -s .lta", "-b <DIR>/there -b <DIR>/other", "-b <DIR>/nosuch -b <DIR>/other",
        "-s .a --suffix .b", "--base --help", "-s --all-info",
    )):  # fmt: skip
        out[f"line-{k}"] = (line.split(" "), {"TMPDIR": "<DIR>/there"})
    out["line-empty-word"] = ([""], {})
    return out


def listing(folder: Path) -> list[str]:
    return sorted(f"{p.relative_to(folder)} {p.lstat().st_mode:o} {p.lstat().st_size if p.is_file() else ''}"
                  for p in folder.rglob("*"))  # fmt: skip


def run_temp(case: Case, checks: CheckList) -> None:
    args, env = temp_cases()[case.payload]
    answers = {}
    for who in ("freesurfer", "reproduce", "fix"):
        folder = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-names-")))
        try:
            for d in ("there", "other", "a b", "readonly"):
                (folder / d).mkdir()
            (folder / "file").write_text("text")
            (folder / "link").symlink_to("there")
            (folder / "readonly").chmod(0o500)
            here = [a.replace("<DIR>", str(folder)) for a in args]
            variables = {k: v.replace("<DIR>", str(folder)) for k, v in env.items()}
            notices: list[str] = []
            if who == "freesurfer":
                answer = official("fs_temp_file", here, folder, variables)
            else:
                answer, notices = larmorx("fs_temp_file", here, folder, variables, who)
            made = _elsewhere(answer[1], folder)
            texts = (_masked(t, folder) for t in (*answer[1:], *listing(folder), made))
            answers[who] = (answer[0], *texts), notices
        finally:
            (folder / "readonly").chmod(0o700)
            shutil.rmtree(folder)
    theirs, _ = answers["freesurfer"]
    mine, _ = answers["reproduce"]
    checks("reproduce: FreeSurfer's answer and files", mine == theirs, detail=f"{mine} / {theirs}")
    default, notices = answers["fix"]
    if not notices:
        checks(
            "default: FreeSurfer's answer and files",
            default == theirs,
            detail=f"{default} / {theirs}",
        )
        return
    checks(
        "default: FS-1171 named", len(notices) == 1 and "FS-1171" in notices[0], detail=str(notices)
    )
    checks("default: refused, nothing made", default[0] == 1 and "tmp." not in "".join(default[1:])
           and default[2].startswith("error: Can not write to temporary directory "), detail=str(default))  # fmt: skip


def _masked(text: str, folder: Path) -> str:
    text = re.sub(r"tmp\.[A-Za-z0-9]{6}", "tmp.XXXXXX", text.replace(str(folder), "<DIR>"))
    text = re.sub(r"(TimeStamp|User|Machine|PlatformVersion): \S+", r"\1: *", text)
    return re.sub(r"(?m)^(there|other|a b) (\d+) .*$", r"\1 \2", text)


def _elsewhere(out: str, folder: Path) -> str:
    """The mode and size of a file made in ``/tmp`` itself, which is deleted."""
    name = out.splitlines()[-1] if out else ""
    path = Path(name)
    if not re.fullmatch(r"/tmp/tmp\.[A-Za-z0-9]{6}\S*", name) or not path.is_file():
        return ""
    state = path.stat()
    if state.st_size == 0:
        path.unlink()
    return f"{state.st_mode:o} {state.st_size}"


# ---------------------------------------------------------------- the suite

RUN: dict[str, Callable[[Case, CheckList], None]] = {
    "getfullpath": run_names,
    "fs_temp_file": run_temp,
}


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    RUN[case.category](case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [
        Case(f"getfullpath-{k}", "getfullpath", what, ("names", k))
        for k, (what, _) in NAMES.items()
    ]
    out.append(
        Case(
            "getfullpath-recon-all",
            "getfullpath",
            "seg2cc's calls in the recorded runs",
            ("recorded", ""),
        )
    )
    for t, sets in RANDOM.items():
        for k, (n, inside) in enumerate(sets):
            if in_tier(t, tier):
                what = f"{n} names made of pieces, in the folder {inside!r}"
                out.append(
                    Case(
                        f"getfullpath-random-{t}-{k}",
                        "getfullpath",
                        what,
                        ("random", (n, inside, 100 + k)),
                    )
                )
    for name in temp_cases():
        out.append(Case(f"fs_temp_file-{name}", "fs_temp_file", "specs/fs_temp_file.md §6", name))
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    """What was compared, and the time (``results/time.json``)."""
    del results
    names = sum(len(n) for _, n in NAMES.values())
    out = [f"**Compared:** {names} chosen names, seeded ones made of the same pieces (blanks, patterns, braces, "
           "backslashes, dashes), and every option, variable and message of `fs_temp_file`."]  # fmt: skip
    if TIMES.exists():
        rows = (f"`{tool}` {t['freesurfer']:.1f} ms (FreeSurfer) and {t['larmorx']:.1f} ms (larmorx)"
                for tool, t in json.loads(TIMES.read_text(encoding="utf-8")).items())  # fmt: skip
        out += ["", "**Time** of one call by the clock, the program's start included (medians of 60 calls in "
                f"turns, other jobs on the machine): {'; '.join(rows)}."]  # fmt: skip
    return out


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer fs_temp_file and getfullpath: the clean rooms",
        tool="larmorx freesurfer fs_temp_file, larmorx freesurfer getfullpath (the clean rooms, "
        "crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's programs, each run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files and their modes", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named (FS-1171, FS-1173 to FS-1176)"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/fs_temp_file.md`, `specs/getfullpath.md` and runs of "
        "FreeSurfer's programs. `getfullpath`'s default is checked against Python's `realpath`. Names that "
        "FreeSurfer's script reads in a way larmorx does not reproduce (`specs/getfullpath.md` §5: a range in a "
        "pattern, for one) are counted under the defects met.",
        highlights=highlights,
    )  # fmt: skip
