# SPDX-License-Identifier: Apache-2.0
"""tkregister2_cmdl against FreeSurfer 8.2.0's official program, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example; its SKIP list names
the replica's defect handling).

The cases are ``crates-nc/larmorx-nc-tkregister2/tests/cases.rs``' (command lines with small header
files: every option, message and failure, then every way a registration is given with every output on
every pair of volumes). The official program runs on each through the oracle-output cache at one
thread, by name, in a folder of its own; the port runs on the same cases with ``reproduce`` and
``fix``; the lines (exit status, both streams, every file written or changed) are compared:
``reproduce`` must give FreeSurfer's on every case but those of ``SKIP`` (FreeSurfer's result is
undefined); ``fix`` may differ only where a defect is noted.

As in every probe no case sets a diagnostic level above 0 (the volumes' readers call FreeSurfer's
licence check, which then prints the licence file's lines). The standard input is ``/dev/null``.

    python -P validation/probes/fs-tkregister2/check.py [--jobs 4] [--dump out.jsonl] [--only 3,5]
    python -P validation/probes/fs-tkregister2/check.py --golden
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

#: FS-1787: a morph, or an array without a transform, read as a linear transform; FS-221, FS-306: the
#: library's fixed buffers for a long name of a volume or a transform (undefined, or a crash)
SKIP = ("FS-1787", "FS-221", "FS-306")
#: FS-1783: the shell's and cp's messages about a name the shell reads otherwise (standard error is
#: not compared)
SHELL = "FS-1783"
#: ``--all-info``'s time, user and machine
INFO = (
    (re.compile(r"TimeStamp: \S+"), "TimeStamp: <T>"),
    (re.compile(r"(User|Machine|PlatformVersion): \S+"), r"\1: <M>"),
)
CRATE = "larmorx-nc-tkregister2"
MANIFEST = REPO / "crates-nc" / "Cargo.toml"
EXAMPLE = REPO / "crates-nc" / "target" / "release" / "examples" / "tkregister2_probe"
TIMEOUT = 60
#: ``mkstemp``'s names
TEMPORARY = re.compile(r"/tmp\.[A-Za-z0-9]{6}")
#: the case's folder of an earlier run (an entry's output files hold that run's)
OTHER = re.compile(rb"/[^ \n]*/oracles/inputs/fs-tkregister2/[a-z]+\.d/case-\d+")


def escape(b: bytes) -> str:
    return "".join(chr(c) if 0x20 <= c <= 0x7E and c != 0x5C else f"\\x{c:02x}" for c in b)


def info(s: str) -> str:
    for pattern, new in INFO:
        s = pattern.sub(new, s)
    return s


def without_stderr(s: str) -> str:
    """The line without its third field."""
    end, out, _, files = (s.split(" | ", 2) + [""])[:2] + ["", s.split(" | ")[-1]]
    return f"{end} | {out} | | {files}"


def official_line(exe: Path, line: str, root: Path, k: int) -> str:
    t = line.split()
    d = (root / f"case-{k}").resolve()
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)

    def text(h: str) -> str:
        return bytes.fromhex(h).decode().replace("@DIR@", str(d))

    given = dict(a.split("=", 1) for a in text(t[1]).split(";"))
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", "USER": "larmorx", "TZ": "UTC0",
           "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
           **{k: v for k, v in freesurfer_env().items()
              if k not in ("FREESURFER_HOME", "SUBJECTS_DIR")}, **given}  # fmt: skip
    if any(x.upper().startswith("DIAG") for x in env):
        raise SystemExit(f"case {k}: a diagnostic setting")
    inputs: dict[str, bytes] = {}
    i = 3
    for _ in range(int(t[2])):
        name = text(t[i])
        p = d / name
        p.parent.mkdir(parents=True, exist_ok=True)
        inputs[name] = bytes.fromhex(t[i + 1])
        p.write_bytes(inputs[name])
        i += 2
    n = int(t[i])
    for h in t[i + 1 : i + 1 + n]:
        (d / text(h)).mkdir(parents=True, exist_ok=True)
    i += 1 + n
    args = [text(h) for h in t[i + 1 :]]
    if any("diag" in a.lower() and args[j + 1 : j + 2] not in ([], ["0"])
           for j, a in enumerate(args)):  # fmt: skip
        raise SystemExit(f"case {k}: a diagnostic level")
    # the cache's key names an input by its content and shortens `./`: names the shell reads, and long
    # ones, are run each time
    odd = [a for a in args if len(a) > 900 or any(c in a for c in " ;$'&()~=")]
    done = oracle_cache.run(
        [exe.name, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer",
                                   volatile=(TEMPORARY.pattern, r"TimeStamp: \S+"),
                                   never="the key does not hold the name as given" if odd else ""),
        timeout=TIMEOUT,
        runner="fs-tkregister2-probe",
        inputs=[d / x for x in inputs],
    )  # fmt: skip
    rc = done.returncode
    status = "TIMEOUT" if rc is None else f"EXIT {rc & 0xFF}" if rc >= 0 else f"CRASH {-rc}"

    def m(s: str | bytes) -> str:
        b = s.encode("utf-8", "surrogateescape") if isinstance(s, str) else s
        b = OTHER.sub(b"<DIR>", b.replace(str(d).encode(), b"<DIR>"))
        return TEMPORARY.sub("/tmp.<T>", escape(b))

    files = []
    names = sorted(p.relative_to(d) for p in d.rglob("*") if p.is_file())
    for p in sorted(names, key=lambda q: [x.encode() for x in q.parts]):
        b = (d / p).read_bytes()
        if inputs.get(str(p)) != b:
            files.append(f"F {TEMPORARY.sub('/tmp.<T>', '/' + str(p))} {m(b)}")
    return f"{status} | {m(done.stdout)} | {m(done.stderr)} | {' '.join(files)}"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--jobs", type=int, default=4)
    ap.add_argument("--golden", action="store_true", help="the golden cases: the official SHA-256")
    ap.add_argument("--only", default="", help="comma-separated case numbers")
    ap.add_argument("--dump", type=Path, help="every case's three lines")
    ap.add_argument("--json", type=Path)
    ap.add_argument("--show", type=int, default=5, help="differing cases to print")
    a = ap.parse_args(argv)
    devnull = os.open(os.devnull, os.O_RDONLY)
    os.dup2(devnull, 0)
    os.close(devnull)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "tkregister2_cmdl"
    subprocess.run(
        ["cargo", "build", "--release", "-p", CRATE, "--example", "tkregister2_probe",
         "-j", str(a.jobs), "--manifest-path", str(MANIFEST)],
        check=True,
    )  # fmt: skip
    tag = "golden" if a.golden else "all"
    text = subprocess.run([EXAMPLE, f"{'golden-' if a.golden else ''}cases"], check=True,
                          capture_output=True, text=True).stdout  # fmt: skip
    cases = text.splitlines()
    if a.only:
        cases = [cases[int(x)] for x in a.only.split(",")]
    folder = ws / "oracles" / "inputs" / "fs-tkregister2"
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / f"cases-{tag}.txt"
    path.write_text("\n".join(cases) + "\n", encoding="utf-8")

    root = folder / f"{tag}.d"
    root.mkdir(exist_ok=True)

    def port(mode: str) -> list[tuple[str, list[str]]]:
        out = subprocess.run([EXAMPLE, "run", path, mode, root], check=True, capture_output=True,
                             text=True).stdout  # fmt: skip
        rows = [x.partition("\t") for x in out.splitlines()]
        return [(body, [x for x in ids.split(",") if x]) for body, _, ids in rows]

    rep, fix = port("reproduce"), port("fix")
    with ThreadPoolExecutor(a.jobs) as pool:
        official = list(pool.map(lambda kc: official_line(exe, kc[1], root, kc[0]),
                                 enumerate(cases)))  # fmt: skip
    shutil.rmtree(root, ignore_errors=True)
    official = [info(c) for c in official]
    rep, fix = ([(info(x), ids) for x, ids in rows] for rows in (rep, fix))
    if not len(official) == len(rep) == len(fix) == len(cases):
        raise SystemExit("line counts differ")
    counts: Counter[str] = Counter(cases=len(cases))
    differ, silent = [], []
    noted: Counter[str] = Counter()
    for k, (c, (r, ids), (f, fids)) in enumerate(zip(official, rep, fix, strict=True)):
        noted.update(fids)
        if any(x in SKIP for x in ids):
            counts["skipped"] += 1
        elif c == r or (SHELL in ids and without_stderr(c) == without_stderr(r)):
            counts["reproduce_equal"] += 1
        else:
            differ.append(k)
        if f != r:
            counts["fix_differ"] += 1
            if not fids:
                silent.append(k)
    h = hashlib.sha256("".join(c + "\n" for c in official).encode())
    if a.dump:
        with a.dump.open("w", encoding="utf-8") as fh:
            for k, (c, (r, ids), (f, fids)) in enumerate(zip(official, rep, fix, strict=True)):
                fh.write(json.dumps({"k": k, "args": [bytes.fromhex(x).decode() for x in
                         cases[k].split()[-int(_nargs(cases[k])):]] if _nargs(cases[k]) else [],
                         "official": c, "reproduce": r, "ids": ids, "fix": f,
                         "fix_ids": fids}) + "\n")  # fmt: skip
    summary = {
        **counts,
        "reproduce_differ": len(differ),
        "first_differ": differ[:40],
        "fix_differ_without_notice": silent[:40],
        "official_sha256": h.hexdigest(),
        "fix_notices": dict(sorted(noted.items())),
    }
    print(json.dumps(summary, indent=1))
    for k in differ[: a.show]:
        c, r = official[k], rep[k][0]
        j = next((i for i, (x, y) in enumerate(zip(c, r, strict=False)) if x != y),
                 min(len(c), len(r)))  # fmt: skip
        n = _nargs(cases[k])
        args = " ".join(bytes.fromhex(x).decode()[:80] for x in cases[k].split()[-n:]) if n else ""
        print(f"--- case {k}: {args}")
        print(f"    official:  ...{c[max(0, j - 160) : j + 240]}")
        print(f"    reproduce: ...{r[max(0, j - 160) : j + 240]}")
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return 1 if differ or silent else 0


def _nargs(line: str) -> int:
    """The number of arguments of a case line."""
    t = line.split()
    i = 3 + 2 * int(t[2])
    i += 1 + int(t[i])
    return int(t[i])


if __name__ == "__main__":
    raise SystemExit(main())
