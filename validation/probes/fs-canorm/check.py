# SPDX-License-Identifier: Apache-2.0
"""mri_ca_normalize against FreeSurfer 8.2.0's official program, case by case (track D's relay 62).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example; its SKIP list names
the replica's defect handling).

Generates the cases of larmorx-freesurfer-atlas' example ``fs_canorm_probe`` (command lines with
the files they read: the command line's own paths and failures, then every option on a 32^3 head
with the fs-emreg probe's small atlas written as ``GCAwrite`` writes one, then seeded combinations
of options), runs the official ``mri_ca_normalize``
(``$FREESURFER_HOME/bin``, by name) on each case through the oracle-output cache at one thread
(``OMP_NUM_THREADS=1``), in a folder of its own, runs the port on the same cases with
``--upstream-defects`` ``reproduce`` and ``fix``, and compares the lines (exit status, standard
output, standard error, every file written; the times and the machine's names masked):
``reproduce`` must give FreeSurfer's on every case but those where FreeSurfer's result is
undefined (``SKIP``) and those the port does not run yet (``is not ported yet``), which are
counted, not compared; ``fix`` may differ only where a defect it corrects changed the result (its
notices).

Each case's environment names ``FREESURFER_HOME`` a folder of the case with a small colour table
(``FSENVgetenv`` reads it; the licence file is ``FS_LICENSE``'s, read in place); ``@DIR@`` in an
assignment or an argument is the case's folder. The official side runs with ``FS_DISABLE_LANG=1``
(``docs/findings/freesurfer-info.md``) and its standard input from ``/dev/null``; no case sets a
diagnostic level (``DIAG_NO``, ``DIAG``, ``-diag``, ``-v``: ``-v`` sets ``Gdiag_no``):
FreeSurfer's licence check prints the licence file's lines above 0.

    python -P validation/probes/fs-canorm/check.py --seed 1 --n 40 [--json out.json]
    python -P validation/probes/fs-canorm/check.py --golden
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
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

# FreeSurfer's result is undefined (memory contents, a crash the port ends with an error): FS-1462
# (a histogram written past its bins), FS-1463 (a histogram bin read outside it), FS-1467 and
# FS-1472 (tables and means written past their ends), FS-1474 (values read from the environment
# past the arguments), FS-1477 (-renorm's first line: numbers never set), FS-615 (-t2mask without an aparc+aseg: FreeSurfer crashes, the port's
# reproduce ends with an error), FS-22 (a histogram read outside its bins)
SKIP = ("FS-1462", "FS-1463", "FS-1467", "FS-1472", "FS-1474", "FS-1477", "FS-615", "FS-22")
NOT_PORTED = "is not ported yet"
#: the prelude's command-line cases (the debug build's share)
DEBUG_CASES = 17
#: the volatile lines (both sides): the times, the memory line, the run time
TIMES = (
    (re.compile(r" took \d+ minutes and \d+ seconds\."), " took <T>"),
    (re.compile(r"#VMPC#[^\\]*"), "#VMPC# <M>"),
    (re.compile(r"FSRUNTIME@[^\\]*"), "FSRUNTIME@ <T>"),
)
MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_canorm_probe"
#: a timeout for one official run (a few seconds on these volumes)
TIMEOUT = 600


#: the port's notices of a case where the official program never ends: none known
NEVER_ENDS: tuple[str, ...] = ()


def never_ends(line: str, ids: list[str]) -> bool:
    return any(x in NEVER_ENDS for x in ids)


def skipped(line: str, ids: list[str]) -> bool:
    """FreeSurfer's result is undefined."""
    return any(x in SKIP for x in ids)


def escape(b: bytes) -> str:
    return "".join(chr(c) if 0x20 <= c <= 0x7E and c != 0x5C else f"\\x{c:02x}" for c in b)


def fnv(b: bytes) -> int:
    h = 0xCBF29CE484222325
    for c in b:
        h = ((h ^ c) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return h


def collect(d: Path, prefix: str = "") -> list[tuple[str, bytes | None]]:
    out: list[tuple[str, bytes | None]] = []
    for e in sorted(d.iterdir(), key=lambda p: p.name.encode()):
        n = prefix + e.name
        if e.is_dir():
            out.append((n, None))
            out.extend(collect(e, n + "/"))
        else:
            out.append((n, e.read_bytes()))
    return out


#: a case folder of an earlier run of this probe: the oracle cache serves an entry's output files
#: as that run wrote them (an LTA names its volumes by the folder's absolute path)
OTHER_CASE = re.compile(rb"/[^ \n]*/oracles/inputs/fs-canorm/cases-[^/ \n]*\.d/case-\d+")


def written(d: Path, inputs: list[str]) -> str:
    out = []
    for n, b in collect(d):
        if any(n == i or i.startswith(n + "/") for i in inputs):
            continue
        if b is None:
            out.append(f"D {n}")
            continue
        if n.endswith(".mgz"):
            b = mgz_without_command_lines(b)
        b = OTHER_CASE.sub(b"<DIR>", b.replace(str(d).encode(), b"<DIR>"))
        if n.endswith((".lta", ".xfm", ".dat", ".txt", ".log")):
            out.append(f"F {n} {mask(escape(b))}")
        else:
            out.append(f"F {n} {fnv(b):016x} {len(b)}")
    return " ".join(out)


def mgz_without_command_lines(b: bytes) -> bytes:
    """A written volume decompressed, each command line it records (the 8-byte length before
    ``ProgramName: `` to the NUL after it: the time, the user, the machine) as ``<CMD>``."""
    import gzip

    if b[:2] == b"\x1f\x8b":
        b = gzip.decompress(b)
    out, i = bytearray(), 0
    while i < len(b):
        if b.startswith(b"ProgramName: ", i) and len(out) >= 8:
            del out[-8:]
            out += b"<CMD>"
            k = b.find(b"\0", i)
            i = len(b) if k < 0 else k
            continue
        out.append(b[i])
        i += 1
    return bytes(out)


def mask_machine(s: str) -> str:
    keys = ("sysname  ", "hostname ", "machine  ", "user     ")
    parts = s.split("\\x0a")
    for k, p in enumerate(parts):
        for key in keys:
            if p.startswith(key):
                parts[k] = key + "<M>"
    return "\\x0a".join(parts)


def mask(s: str) -> str:
    for t, rep in TIMES:
        s = t.sub(rep, s)
    return s


def official_line(exe: Path, line: str, root: Path, k: int) -> str:
    t = line.split()
    assert t[0] == "canorm"
    d = (root / f"case-{k}").resolve()
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    env = {"PATH": f"{exe.parent}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", "USER": "larmorx", "TZ": "UTC0",
           "FREESURFER_REPLACEMENT_FOR_CREATION_TIME_STRING": "Thu Jan  1 00:00:00 1970",
           **freesurfer_env()}  # fmt: skip
    if t[1] != "-":
        for a in bytes.fromhex(t[1]).decode().split(";"):
            if a:
                key, _, val = a.partition("=")
                env[key] = val.replace("@DIR@", str(d))
    # never a run whose licence check prints the licence file
    if any(x.startswith("DIAG") or x.lower() == "diag" for x in env):
        raise SystemExit(f"case {k}: a diagnostic setting would print the licence file")
    n = int(t[2])
    i = 3
    inputs = []
    names = []
    for _ in range(n):
        name, h = t[i], t[i + 1]
        p = d / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(bytes.fromhex(h))
        inputs.append(p)
        names.append(name)
        i += 2
    ndirs = int(t[i])
    for h in t[i + 1 : i + 1 + ndirs]:
        (d / bytes.fromhex(h).decode()).mkdir(parents=True, exist_ok=True)
        names.append(bytes.fromhex(h).decode())
    i += 1 + ndirs
    nargs = int(t[i])
    args = [bytes.fromhex(h).decode().replace("@DIR@", str(d)) for h in t[i + 1 : i + 1 + nargs]]
    if any("diag" in a.lower() or a[:2] in ("-v", "-V") for a in args):
        raise SystemExit(f"case {k}: a diagnostic option would print the licence file")
    done = oracle_cache.run(
        [exe.name, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1,
            family="freesurfer",
            formats="freesurfer",
            volatile=tuple(t.pattern for t, _ in TIMES),
        ),
        timeout=TIMEOUT,
        runner="fs-canorm-probe",
        inputs=inputs,
    )
    rc = done.returncode
    status = "TIMEOUT" if rc is None else f"EXIT {rc & 0xFF}" if rc >= 0 else f"CRASH {-rc}"
    dd = escape(str(d).encode())

    def m(s: str | bytes) -> str:
        b = s.encode("utf-8", "surrogateescape") if isinstance(s, str) else s
        return mask(escape(b).replace(dd, "<DIR>"))

    files = written(d, names)
    return f"{status} | {m(done.stdout)} | {m(done.stderr)} | {files}"


def words(line: str) -> list[str]:
    """A case's arguments, without the folder it runs in."""
    t = line.split()
    i = 3 + 2 * int(t[2])
    i += 1 + int(t[i])
    return [bytes.fromhex(h).decode().replace("@DIR@/", "") for h in t[i + 1 : i + 1 + int(t[i])]]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--n", type=int, default=40)
    ap.add_argument("--jobs", type=int, default=6)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--show", type=int, default=5, help="differing cases to print")
    ap.add_argument(
        "--golden", action="store_true", help="the golden cases: their official SHA-256"
    )
    ap.add_argument("--only", type=str, default="", help="comma-separated case numbers")
    ap.add_argument("--dump", type=Path, help="every case's official, reproduce and fix lines")
    ap.add_argument(
        "--debug-cases",
        type=int,
        default=DEBUG_CASES,
        help="the first K cases (the command line) hashed alone: official_sha256_skip_debug",
    )
    a = ap.parse_args(argv)
    devnull = os.open(os.devnull, os.O_RDONLY)
    os.dup2(devnull, 0)
    os.close(devnull)
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    exe = ws / FS_HOME / "bin" / "mri_ca_normalize"
    if not exe.is_file():
        raise SystemExit(f"no {exe}")
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "-p", "larmorx-freesurfer-atlas", "--example",
         "fs_canorm_probe", "-j", str(a.jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip
    inputs = ws / "oracles" / "inputs" / "fs-canorm"
    inputs.mkdir(parents=True, exist_ok=True)
    tag = "golden" if a.golden else f"{a.seed}-{a.n}"
    gen = ["golden-cases"] if a.golden else ["cases", str(a.seed), str(a.n)]
    text = subprocess.run([EXAMPLE, *gen], check=True, capture_output=True, text=True).stdout
    cases = text.splitlines()
    if a.only:
        keep = [int(x) for x in a.only.split(",")]
        cases = [cases[k] for k in keep]
        tag += "-only"
    cases_path = inputs / f"cases-{tag}.txt"
    cases_path.write_text("\n".join(cases) + "\n", encoding="utf-8")

    def port_lines(mode: str) -> list[tuple[str, list[str]]]:
        penv = dict(env, PROBE_JOBS=str(a.jobs))
        out = subprocess.run(
            [EXAMPLE, "run", cases_path, mode], check=True, capture_output=True, text=True,
            env=penv,
        ).stdout  # fmt: skip
        rows = []
        for line in out.splitlines():
            body, _, ids = line.partition("\t")
            rows.append((body, [x for x in ids.split(",") if x]))
        return rows

    rep, fix = port_lines("reproduce"), port_lines("fix")
    root = inputs / f"cases-{tag}.d"
    official = [
        "NOT RUN (the official program never ends)"
        if never_ends(*rep[k])
        else official_line(exe, c, root, k)
        for k, c in enumerate(cases)
    ]
    shutil.rmtree(root, ignore_errors=True)
    if a.golden:
        h = hashlib.sha256()
        for c in official:
            h.update(c.encode() + b"\n")
        print(f"golden OFFICIAL_SHA256 {h.hexdigest()} ({len(official)} cases)")
    if not len(official) == len(rep) == len(fix) == len(cases):
        raise SystemExit(
            f"line counts differ: official {len(official)}, reproduce {len(rep)}, fix {len(fix)}"
        )
    if a.dump:
        with a.dump.open("w", encoding="utf-8") as fh:
            for k, (c, (r, ids), (f, fids)) in enumerate(zip(official, rep, fix, strict=True)):
                fh.write(json.dumps({"k": k, "official": c, "reproduce": r, "ids": ids,
                                     "fix": f, "fix_ids": fids}) + "\n")  # fmt: skip
    counts: Counter[str] = Counter()
    differ = []
    fix_bad = []
    for k, (c, (r, ids), (f, fids)) in enumerate(zip(official, rep, fix, strict=True)):
        if NOT_PORTED in r:
            counts["not_ported"] += 1
            continue
        if skipped(r, ids):
            counts["skipped"] += 1
            counts["skipped_but_identical"] += c == r
            continue
        if c == r:
            counts["reproduce_equal"] += 1
        else:
            counts["reproduce_differ"] += 1
            differ.append(k)
        if f != r:
            counts["fix_differ"] += 1
            if not fids:
                counts["fix_differ_without_notice"] += 1
                fix_bad.append(k)
    h = hashlib.sha256()
    for c, (r, ids) in zip(official, rep, strict=True):
        h.update(("SKIP" if skipped(r, ids) or NOT_PORTED in r else c).encode())
        h.update(b"\n")
    hd = hashlib.sha256()
    for k, (c, (r, ids)) in enumerate(zip(official, rep, strict=True)):
        if k >= a.debug_cases:
            hd.update(b"SLOW\n")
            continue
        hd.update(("SKIP" if skipped(r, ids) or NOT_PORTED in r else c).encode())
        hd.update(b"\n")
    summary = {
        "seed": a.seed,
        "family": "golden" if a.golden else "seeded",
        "cases": len(cases),
        **{
            k: counts.get(k, 0)
            for k in (
                "reproduce_equal",
                "reproduce_differ",
                "skipped",
                "skipped_but_identical",
                "not_ported",
                "fix_differ",
                "fix_differ_without_notice",
            )
        },
        "official_sha256_skip": h.hexdigest(),
        "official_sha256_skip_debug": hd.hexdigest(),
        "first_differ": differ[:20],
        "fix_differ_without_notice_cases": fix_bad[:20],
    }
    print(json.dumps(summary, indent=1))
    for k in differ[: a.show]:
        print(f"--- case {k}: {cases[k][:200]}")
        c, r = official[k], rep[k][0]
        j = next(
            (i for i, (x, y) in enumerate(zip(c, r, strict=False)) if x != y), min(len(c), len(r))
        )
        print(f"    official:  ...{c[max(0, j - 200) : j + 300]}")
        print(f"    reproduce: ...{r[max(0, j - 200) : j + 300]}")
    if a.json:
        # each case for the record's list: its arguments, FreeSurfer's exit status, what came of it
        summary["rows"] = [
            {"case": k, "args": words(cases[k]), "official": c.split(" ", 2)[:2], "undefined": skipped(r, ids), "same": c == r,
             "fix_same": f == r, "ids": ids, "fix_ids": fids}
            for k, (c, (r, ids), (f, fids)) in enumerate(zip(official, rep, fix, strict=True))
        ]  # fmt: skip
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
