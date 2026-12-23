# SPDX-License-Identifier: Apache-2.0
"""The longitudinal stream's last programs against FreeSurfer 8.2.0's own, case by case.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example; its SKIP list names
the replica's defect handling).

``mri_concatenate_lta``, ``mri_map_cpdat``, ``mri_fuse_segmentations``, ``mri_compile_edits`` and
``mri_diff``: seeded cases of larmorx-freesurfer-volumes' example ``fs_longitudinal_probe`` (every
option, message and way to end of each program, then random command lines, with the small volumes,
transforms, morphs and control points they read); the official program (``$FREESURFER_HOME/bin``,
by name) on each through the oracle-output cache at one thread, always in the same folder; the port
on the same cases with ``--upstream-defects`` ``reproduce`` and ``fix``; compared: exit status,
standard output, standard error, every file and folder after the run. ``reproduce`` must give
FreeSurfer's on every case but those where FreeSurfer crashes or reads memory contents (``SKIP``),
which are counted, not compared; ``fix`` may differ only with a notice. The user, the machine, the
moment, the time taken and the memory used are masked. Prints the counts per program and the hash
the port's recorded test checks (``tests/fs_longitudinal_official.rs``).

The official side runs with ``FS_DISABLE_LANG=1``; no case sets ``DIAG_NO`` or ``DIAG``, nor gives
``mri_diff`` its ``--diag-debug``.

    python -P validation/probes/fs-longitudinal/check.py --seed 1 --n 700 [--json out.json]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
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

# FreeSurfer's result is undefined: CRASH (the port's status is one FreeSurfer's build reaches by a
# signal), FS-859 and FS-504 (a transform file without a transform: memory past its array), FS-2094 (a label
# past the program's table: memory it does not own), FS-1168 (a subject past the transform's room), FS-53
# (a voxel outside a volume)
SKIP = ("CRASH", "FS-859", "FS-504", "FS-2094", "FS-1168", "FS-53")
PROGRAMS = (
    "mri_concatenate_lta",
    "mri_map_cpdat",
    "mri_fuse_segmentations",
    "mri_compile_edits",
    "mri_diff",
)

MANIFEST = REPO / "crates-freesurfer" / "Cargo.toml"
EXAMPLE = REPO / "crates-freesurfer" / "target" / "release" / "examples" / "fs_longitudinal_probe"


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


TEXT = (".lta", ".xfm", ".dat", ".txt", ".log", ".avg", "_LUT")
MASKS = (
    (b"timestamp ", b"timestamp <T>"),
    (b"sysname   ", b"sysname   <S>"),
    (b"hostname  ", b"hostname  <H>"),
    (b"machine   ", b"machine   <M>"),
    (b"user      ", b"user      <U>"),
    (b"Fusing took ", b"Fusing took <T>"),
    (b"#VMPC# ", b"#VMPC# <M>"),
    (b"FREESURFER_HOME ", b"FREESURFER_HOME <F>"),
)


#: What the programs print that changes from run to run (the cache's comparison of two runs).
VOLATILE = (r"Fusing took .*", r"#VMPC# .*", r"timestamp .*")


MEMORY = "voxels outside the smaller volume: memory contents (FS-2102)"


def mask_line(b: bytes) -> bytes:
    for start, shown in MASKS:
        if b.startswith(start):
            return shown
    if b.startswith(b"written by ") and b" on " in b:
        return b"written by <U> on " + b.rsplit(b" on ", 1)[1]
    return b


def mask_text(b: bytes, d: Path) -> str:
    b = b.replace(str(d).encode(), b"<DIR>")
    return escape(b"\n".join(mask_line(x) for x in b.split(b"\n")))


def written(d: Path) -> str:
    out = []
    for n, b in collect(d):
        if b is None:
            out.append(f"D {n}")
        elif n.endswith(TEXT):
            out.append(f"F {n} {mask_text(b, d)}")
        else:
            out.append(f"F {n} {fnv(b):016x} {len(b)}")
    return " ".join(out)


#: The probe's folder layout, keyed as an input of every official run (its runs before the layout
#: had one folder per case, and their stored files name those folders).
LAYOUT = "fs-longitudinal: every case runs in <inputs>/case\n"


def layout(root: Path) -> Path:
    p = root / "layout.txt"
    if not p.is_file() or p.read_text(encoding="utf-8") != LAYOUT:
        p.write_text(LAYOUT, encoding="utf-8")
    return p


def official_line(bin_dir: Path, line: str, root: Path, k: int) -> str:
    # one folder for every case: the files the programs write hold the folder's absolute path (the
    # volumes' names), and the oracle-output cache stores output files as they are, so a case served
    # from an entry of another folder would hold that folder's name (LAYOUT)
    d = (root / "case").resolve()

    def text(h: str) -> str:
        return "" if h == "@" else bytes.fromhex(h).decode().replace("@DIR@", str(d))

    words = iter(line.split())
    program, settings = next(words), next(words)
    assert program in PROGRAMS
    env = {"PATH": f"{bin_dir}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    if settings != "-":
        env.update(a.split("=", 1) for a in text(settings).split(";"))
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    inputs = []
    for _ in range(int(next(words))):
        p = d / next(words)
        p.parent.mkdir(parents=True, exist_ok=True)
        h = next(words)
        p.write_bytes(b"" if h == "@" else bytes.fromhex(h))
        inputs.append(p)
    for _ in range(int(next(words))):
        (d / text(next(words))).mkdir(parents=True, exist_ok=True)
    args = [text(next(words)) for _ in range(int(next(words)))]
    # never a run whose licence check prints the licence file
    if any("diag" in x.lower() for x in [*env, *args]):
        raise SystemExit(f"case {k}: a diagnostic setting could print the licence file")
    done = oracle_cache.run(
        [program, *args],
        env=env,
        cwd=d,
        outputs=[d],
        policy=oracle_cache.Policy(
            threads=1,
            family="freesurfer",
            formats="freesurfer",
            volatile=VOLATILE,
            never=MEMORY if "--merge-edits" in args and "ddim.mgz" in args else "",
        ),
        timeout=30,
        runner="fs-longitudinal-probe",
        inputs=[*inputs, layout(root)],
    )
    rc = done.returncode
    status = "TIMEOUT" if rc is None else f"EXIT {rc & 0xFF}" if rc >= 0 else f"CRASH {-rc}"

    def mask(s: str | bytes) -> str:
        return mask_text(s.encode("utf-8", "surrogateescape") if isinstance(s, str) else s, d)

    return f"{status} | {mask(done.stdout)} | {mask(done.stderr)} | {written(d)}"


def official_lines(cases: list[str], root: Path) -> list[str]:
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    bin_dir = ws / FS_HOME / "bin"
    lines = [official_line(bin_dir, c, root, k) for k, c in enumerate(cases)]
    shutil.rmtree(root / "case", ignore_errors=True)
    return lines


def port_lines(cases: Path, mode: str) -> list[tuple[str, list[str]]]:
    done = subprocess.run([EXAMPLE, "run", cases, mode], check=True, capture_output=True, text=True)
    rows = (x.partition("\t") for x in done.stdout.split("\n")[:-1])
    return [(body, [i for i in ids.split(",") if i]) for body, _, ids in rows]


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--n", type=int, default=700)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--json", type=Path)
    ap.add_argument("--dump", type=Path, help="a folder for the official, reproduce, fix lines")
    ap.add_argument("--show", type=int, default=5, help="differing cases to print")
    ap.add_argument("--explain", action="store_true", help="show what fix changes, too")
    ap.add_argument(
        "--golden", action="store_true", help="the golden cases: their official SHA-256 only"
    )
    ap.add_argument("--extra", action="store_true", help="the cases with long names instead")
    a = ap.parse_args(argv)
    env = {k: v for k, v in os.environ.items() if k != "FSLDIR"}
    subprocess.run(
        ["cargo", "build", "--release", "--offline", "-p", "larmorx-freesurfer-volumes", "--example",
         "fs_longitudinal_probe", "-j", str(a.jobs), "--manifest-path", str(MANIFEST)],
        check=True,
        env=env,
    )  # fmt: skip
    root = workspace() / "oracles" / "inputs" / "fs-longitudinal"
    root.mkdir(parents=True, exist_ok=True)
    kind = "golden" if a.golden else "extra" if a.extra else ""
    cases_path = root / f"cases-{kind or f'{a.seed}-{a.n}'}.txt"
    gen = [f"{kind}-cases"] if kind else ["cases", str(a.seed), str(a.n)]
    text = subprocess.run([EXAMPLE, *gen], check=True, capture_output=True, text=True).stdout
    cases_path.write_text(text, encoding="utf-8")
    cases = text.splitlines()
    official = official_lines(cases, root)
    rep, fix = port_lines(cases_path, "reproduce"), port_lines(cases_path, "fix")
    if a.dump:
        a.dump.mkdir(parents=True, exist_ok=True)
        for name, rows in (
            ("official", official),
            ("reproduce", [f"{b}\t{','.join(i)}" for b, i in rep]),
            ("fix", [f"{b}\t{','.join(i)}" for b, i in fix]),
        ):
            (a.dump / f"{name}.txt").write_text("\n".join(rows) + "\n", encoding="utf-8")
    if a.golden:
        for name, rows in (
            ("OFFICIAL_SHA256", official),
            ("reproduce", [x for x, _ in rep]),
            ("FIX_SHA256", [x for x, _ in fix]),
        ):
            h = hashlib.sha256("".join(f"{x}\n" for x in rows).encode()).hexdigest()
            print(f"golden {name} {h} ({len(rows)} cases)")
        return 0 if official == [x for x, _ in rep] else 1
    counts: dict[str, Counter] = {p: Counter() for p in PROGRAMS}
    fix_ids, rep_ids = Counter(), Counter()
    hashed = hashlib.sha256()
    shown = 0
    for k, (case, c, (r, ids), (f, fids)) in enumerate(zip(cases, official, rep, fix, strict=True)):
        program, *words = case.split()
        count = counts[program]
        count["cases"] += 1
        rep_ids.update(ids)
        if any(x in ids for x in SKIP):
            # (a crash of the port's stands for one of FreeSurfer's)
            if "CRASH" in ids and not c.startswith("CRASH"):
                count["crash_only_here"] += 1
                print(f"--- case {k}: {program}: a crash only in the port: {c[:200]!r}")
            count["skipped"] += 1
            count["skipped_same"] += c == r
            hashed.update(b"SKIP\n")
            continue
        hashed.update(c.encode() + b"\n")
        count["reproduce_same" if c == r else "reproduce_differ"] += 1
        show = [] if c == r else [("reproduce", r)]
        if f != c:
            count["fix_noted" if fids else "fix_differ"] += 1
            fix_ids.update(fids)
            if not fids or a.explain:
                show.append(("fix", f))
        if show and shown < a.show:
            shown += 1
            n = int(words[2 + 2 * int(words[1])])
            given = words[4 + 2 * int(words[1]) + n :]
            args = [bytes.fromhex(h).decode() if h != "@" else "''" for h in given]
            print(f"--- case {k}: {program} {' '.join(args)[:300]}")
            for name, x in show:
                parts = zip(
                    ["status", "stdout", "stderr", "files"],
                    c.split(" | "),
                    x.split(" | "),
                    strict=False,
                )
                for what, p, q in parts:
                    if p != q:
                        n = next(
                            (i for i, (u, v) in enumerate(zip(p, q, strict=False)) if u != v),
                            min(len(p), len(q)),
                        )
                        at = max(0, n - 60)
                        print(
                            f"  {what}: official ...{p[at : n + 160]!r}\n  {what}: {name} ...{q[at : n + 160]!r}"
                        )
    summary = {
        "seed": a.seed,
        "cases": len(cases),
        "programs": {p: dict(c) for p, c in counts.items()},
        "reproduce_notices": dict(sorted(rep_ids.items())),
        "fix_notices": dict(sorted(fix_ids.items())),
        "skipped": sum(c["skipped"] for c in counts.values()),
        "official_sha256_skip": hashed.hexdigest(),
    }
    print(json.dumps(summary, indent=1))
    if a.json:
        a.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    return (
        1
        if any(
            c["reproduce_differ"] or c["fix_differ"] or c["crash_only_here"]
            for c in counts.values()
        )
        else 0
    )


if __name__ == "__main__":
    raise SystemExit(main())
