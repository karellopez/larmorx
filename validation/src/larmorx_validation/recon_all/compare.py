# SPDX-License-Identifier: Apache-2.0
"""larmorx's ``recon-all`` beside FreeSurfer's on lines that ``ask.py`` has FreeSurfer's answers to:

    python -m larmorx_validation.recon_all.compare <stand-in> <candidate> <answers.json> [--mode reproduce] [--only <words>] [--show 6]

Compared: the exit status, the calls of the programs (folder, threads, words), standard output, standard error, and every file. Kept out: what only
one of the two can have (FreeSurfer's copy of its own script, the versions of its programs, the search path in the environment's record)."""

import argparse
import difflib
import json
import re
import shlex
import shutil
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from larmorx_validation.recon_all import ask, recon

#: Never compared: FreeSurfer's script copies itself, and leaves the lists of commands of its jobs behind.
LEFT_OUT = re.compile(
    r"(^|/)r\.tar$|(^|/)scripts/recon-all\.local-copy$|/scripts/log$|^e\.txt$|/(?!recon-all)[\w.-]+\.cmd$"
)
#: When a call was given to ``sbatch``, in its job's name.
MINUTE = r"(/sbatch/sbatch\.\S*?)\d{4}\.\d\d\.\d\d\.\d\d(?!\S)"

#: What follows ``-restart``'s own line on standard output, to the next step's head or the end.
RESTART = r"(?ms)^((?:Create Restart File|Restart using) [^\n]*<\n).*?(?=^#--|^Started at |\Z)"


def masked(name: str, text: str) -> str:
    text = re.sub(r"(?m)^.* (the stand-in|-all-info).*\n", "", text)
    text = re.sub(r"(?m)^ProgramName: .*\n", "", text)
    # (in their place larmorx's log says what ran)
    text = re.sub(r"(?m)^larmorx( \S+: recon-all and the programs|'s own: ).*\n", "", text)
    if name == "err":
        # (`-restart`: the system's tar, and larmorx's own words)
        text = re.sub(r"(?m)^(tar|larmorx: recon-all -restart [^:]*): .*\n", "", text)
        text = text.replace("mri_info: said on standard error\n", "").replace(
            "(standard_in) 1: syntax error\n", ""
        )
    text = re.sub(r"(?m)^larmorx: upstream defect .*\n", "", text)
    text = re.sub(r"(?m)^mri_motion_correct.fsl .*\n", "", text)
    text = re.sub(r"(?m)^(Mem:|Swap:) .*$", r"\1 *", text)
    text = re.sub(r"/tmp/larmorx\.[\w.-]+", "<TMP>", text)
    text = re.sub(MINUTE, r"\1*", text)
    # (`-restart`: the names in the folder's own order, then every variable of FreeSurfer's shell)
    text = re.sub(RESTART, r"\1", text)
    text = re.sub(r"PIDs? ?\(?\d[\d ]*\)?|of \([\d ]+\)", "PID *", text)
    text = re.sub(r"(PROCESSID) \d+", r"\1 *", text)
    text = re.sub(r"(?m)^(#@#%# recon-all-run-time-hours|RUNTIME_HOURS) .*$", r"\1 *", text)
    text = re.sub(r"(?m)^-rw.* (<SD>/\S+/recon-all\S*\.log)$", r"-rw \1", text)
    text = re.sub(r"(talairach\.xfm\.)\d{10}", r"\1*", text)
    text = re.sub(r"(maxproc|maxsignal|vmemoryuse) +(unlimited|\d+)( kbytes)?", r"\1 *", text)
    if name.endswith("recon-all.env") or name.endswith("recon-all.env.bak"):
        text = re.sub(r"(?ms)^maxrttime.*", "", text)
    return text


def whole(call: list[str]) -> list[str]:
    """A call of a longitudinal script's step (larmorx's stay where recon-all is and give every name whole) or of ``sbatch``."""
    folder, *rest = call
    if rest[1] == "sbatch":
        # (larmorx is a program and no text for a shell: its job is a line for one)
        words = [re.sub(r"^--wrap=(?:.* )?recon-all ", "<FS>/bin/recon-all ", w) for w in rest]
        return [folder, *(re.sub(MINUTE, r"\1*", w) for w in words)]
    if rest[1] not in (
        "mri_concatenate_lta",
        "mri_convert",
        "mri_diff",
        "mri_robust_template",
        "make_upright",
        "mri_map_cpdat",
        "longmc",
    ):
        return call
    return ["", *(f"{folder}/{w}" if re.fullmatch(r"[\w.]+\.(lta|mgz)", w) else w for w in rest)]


def inverted(name: str, text: str) -> str:
    """What the stand-in of ``mri_concatenate_lta`` wrote, whose names are whole in one program and not in the other."""
    if not text.startswith("mri_concatenate_lta -invert1"):
        return text
    folder = "<SD>/" + name.rpartition("/")[0]
    return " ".join(whole([folder, "1", *text.split()])[1:])


def difference(theirs: dict, ours: dict, show: int) -> list[str]:
    out = []
    if theirs["status"] != ours["status"]:
        out.append(
            f"status {theirs['status']} / ours {ours['status']}; our error: {ours['err'][:200]!r}"
        )
    a, b = (
        [" | ".join([*c[:3], " ".join(c[3:])]) for c in map(whole, x["calls"])]
        for x in (theirs, ours)
    )
    # (what runs side by side is listed in any order; recon-all asks `mri_info` twice for orig.mgz, larmorx reads its first answer)
    a, b = ([k for k in x if " | mri_info | <" not in k] for x in (a, b))
    if sorted(a) != sorted(b):
        out += [f"calls {x[:300]}" for x in changed(a, b, show)]
    texts = [("out", theirs["out"], ours["out"]), ("err", theirs["err"], ours["err"])]
    # (a file that is kept has the minute in its name)
    f, g = (
        {
            re.sub(r"\.\d{10}$", ".*", k): inverted(k, v)
            for k, v in x["files"].items()
            if not LEFT_OUT.search(k)
        }
        for x in (theirs, ours)
    )
    if missing := sorted(set(f) - set(g)):
        out.append(f"files missing: {missing[:12]}")
    if more := sorted(set(g) - set(f)):
        out.append(f"files more: {more[:12]}")
    texts += [(k, f[k], g[k]) for k in f if k in g]
    for name, x, y in texts:
        x, y = masked(name, x), masked(name, y)
        if x != y:
            out += [
                f"{name} {line[:300]}" for line in changed(x.splitlines(), y.splitlines(), show)
            ]
    return out


def changed(a: list[str], b: list[str], show: int) -> list[str]:
    lines = [
        x
        for x in difflib.unified_diff(a, b, lineterm="", n=0)
        if not x.startswith(("---", "+++", "@@"))
    ]
    return [*lines[:show], f"... {len(lines)}"] if len(lines) > show else lines


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("stand", type=Path)
    p.add_argument("candidate")
    p.add_argument("answers", type=Path)
    p.add_argument("--mode", default="reproduce")
    p.add_argument("--only", default="")
    p.add_argument("--show", type=int, default=6)
    p.add_argument("--most", type=int, default=14)
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--keep", type=Path, help="a folder for both sides' texts of the last line")
    a = p.parse_args()
    known = json.loads(a.answers.read_text())
    lines = [k for k in known if a.only in k]
    r = recon.Recon(a.stand, shlex.split(a.candidate))
    with ThreadPoolExecutor(a.jobs) as pool:
        ours = list(pool.map(lambda line: ask.ask(r, "larmorx", a.mode, line), lines))
    seen: Counter[str] = Counter()
    same = 0
    for line, mine in zip(lines, ours, strict=True):
        found = [
            f"call {k + 1}: {d}" if len(mine) > 1 else d
            for k, (t, o) in enumerate(zip(known[line], mine, strict=True))
            for d in difference(t, o, a.show)
        ]
        if not found:
            same += 1
            continue
        if a.keep:
            for who, side in (("theirs", known[line]), ("ours", mine)):
                place = a.keep / who
                shutil.rmtree(place, ignore_errors=True)
                place.mkdir(parents=True)
                for k, x in enumerate(side):
                    for name, text in [
                        ("out", x["out"]),
                        ("err", x["err"]),
                        *((n, v) for n, v in x["files"].items() if "/scripts/" in n),
                    ]:
                        (place / f"{k}.{name.rsplit('/', 1)[-1]}").write_text(
                            masked(name, text)
                        ) if not name.endswith("/") else None
        key = "\n".join(re.sub(r"^\w+ ", "", x) for x in found[:3])
        seen[key] += 1
        if seen[key] == 1:
            print("##", line)
            for x in found[: a.most]:
                print("   ", x)
    print(f"{same} of {len(lines)} the same; {len(seen)} kinds of differences")


if __name__ == "__main__":
    main()
