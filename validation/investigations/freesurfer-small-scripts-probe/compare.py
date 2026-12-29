# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer 8.2.0's small scripts and ``mri_seg_diff`` as black boxes (open probe): what the official programs
answer to the calls of ``cases.py``, as a table (``--table``), and against a candidate (``--candidate``).

Open to FreeSurfer clean-room implementers: it holds no FreeSurfer code and runs the official programs, never
reads them. The behaviour is ``specs/freesurfer-small-scripts.md``'s; the driver, its verdicts and its options
are ``larmorx_validation.freesurfer.blackbox``'s.

    python -P validation/investigations/freesurfer-small-scripts-probe/compare.py --program csvprint --table
    python -P validation/investigations/freesurfer-small-scripts-probe/compare.py --program csvprint \\
        --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer csvprint' [--modes reproduce,fix]

``--table`` writes ``calls/<program>.txt`` (every call, its status, both streams and the files it leaves; dates,
process numbers, times, this machine's names and its folders masked). Run it boxed.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import shutil
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[2] / "validation" / "src")]

import cases as calls  # noqa: E402
import cases_longitudinal  # noqa: E402
import cases_surfaces  # noqa: E402
from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.freesurfer.blackbox import Case, Probe  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME  # noqa: E402

#: What a stream may show of a call in the table, in lines.
MOST = 240
#: What no word of an official program may hold (its licence check would print the licence file).
REFUSED = re.compile(r"-.*(diag|debug|dbg|watch)", re.I)
CALLS = calls.CALLS | cases_longitudinal.CALLS | cases_surfaces.CALLS

DATE = (
    r"(Mon|Tue|Wed|Thu|Fri|Sat|Sun) (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec) "
    r"[ \d]\d \d\d:\d\d:\d\d \S+ \d{4}"
)
MASKS = [
    # (a Python program's error counts by its last line: the lines above it quote the program)
    (
        r"(?m)^Traceback \(most recent call last\):\n((  File .*\n(    .*\n)*)|(\n|During .*\n))*",
        "",
    ),
    (DATE, "<date>"),
    (r"(?m)^Linux .*GNU/Linux$", "<uname -a>"),
    (r"(?m)^pid \d+$", "pid <n>"),
    # (the script's own ``ls -l`` line: a candidate has no script to list)
    (r"(?m)^-r.x.*/fs-check-version\n", ""),
    (r"(?m)^@#@FS(TIME|LOADPOST) .*$", r"<fs_time: \1>"),
    (r"(?m)^((Longmc|Defect2seg)-Run-Time-\w+) .*$", r"\1 <n>"),
    (r"(?m)^(hostname|user|sysname|machine)( +)\S+$", r"\1\2<\1>"),
    (r"(?m)\btook \d+ minutes? and \d+ seconds?", "took <time>"),
    (r"(?m)^(SynthSeed +)\d+$", r"\1<n>"),
    (r"(?m)^# created by .*$", "# created by <user> on <date>"),
    (r"(?m)^written by .*$", "written by <user> on <date>"),
    (r"(?m)^(#VMPC# .*VmPeak +)\d+", r"\1<n>"),
    (r"(?m)^(timestamp ).*$", r"\1<timestamp>"),
    (r"(?m)^(user|hostname|machine|sysname)( +)(?!<)\S+$", r"\1\2<\1>"),
    # (the head of a table of statistics)
    (r"(?m)^(# (user|hostname|machine|sysname) +)\S+", r"\1<\2>"),
    (r"(?m)^(# \w+TimeStamp +)\d{4}/.*$", r"\1<date>"),
    (r"here/tmp\.\w{6}", "here/tmp.<6>"),
    (r"tmp\.(make_upright|pctsurfcon)\.\d+", r"tmp.\1.<n>"),
    (r"fs-check-version-test-\d+", "fs-check-version-test-<n>"),
    (r"/tmp/tmp\.\w{6}(\.dat)?", r"/tmp/tmp.<6>\1"),
    (r"fs_temp_file\.\w+", "fs_temp_file.<n>"),
    (r"/\S+(/utils/\w+\.cpp:\d+ width:)", r"<build root>\1"),
]


def masker(program: str):
    home = str(blackbox.workspace() / FS_HOME)
    folder = str(place(program))

    def mask(text: str) -> str:
        text = text.replace(folder, "@DIR@").replace(home, "@FS@")
        name = calls.this_system()
        if name:
            text = text.replace(name, "<this system>")
        for pattern, by in MASKS:
            text = re.sub(pattern, by, text)
        return text

    return mask


def place(program: str) -> Path:
    """The folder every call of ``program`` runs in."""
    return blackbox.workspace() / f"oracles/inputs/fs-blackbox-{program}/case"


def as_case(program: str, call: calls.Call) -> Case:
    folder, home = str(place(program)), str(blackbox.workspace() / FS_HOME)
    if any(REFUSED.match(w) for w in call.words):
        raise SystemExit(f"{call.name}: an official program is never given a debugging option")
    env: dict[str, str | None] = {"SUBJECTS_DIR": folder, "FS_PROBE_CALL": call.key()}
    for k, v in call.env.items():
        env[k] = None if v is None else v.replace("@DIR@", folder).replace("@FS@", home)
    return Case(call.name, list(call.words), "none", call.memory, env, call.lay)


def nothing(ws: Path, d: Path) -> None:
    """No inputs but a call's own."""


def probe_of(program: str) -> Probe:
    mask = masker(program)
    return Probe(
        program,
        lambda n, seed: [as_case(program, c) for c in CALLS[program]],
        {"none": nothing},
        mask=mask,
        mask_files=mask,
    )


def shown(text: str, indent: str) -> list[str]:
    lines = text.split("\n")
    end = [] if lines[-1] == "" else ["(no new line at the end)"]
    lines = lines[:-1] if lines[-1] == "" else lines
    if len(lines) > MOST:
        lines = [*lines[:12], f"... ({len(lines) - 16} lines)", *lines[-4:]]
    return [f"{indent}| {ln}".rstrip() if not ln.endswith(" ") else f"{indent}| {ln}<" for ln in lines] + [
        f"{indent}{e}" for e in end
    ]  # fmt: skip


def volume_line(name: str, kind: str, a: np.ndarray) -> str:
    """A volume in one line: its type, its size, the last of its values with their counts, a hash of them all."""
    values, counts = np.unique(a, return_counts=True)
    few = " ".join(f"{x:g}:{n}" for x, n in list(zip(values, counts, strict=True))[-6:])
    same = hashlib.sha256((np.asarray(a, np.complex128) + 0.0).tobytes()).hexdigest()[:12]
    return f"  {name}: {kind} {a.shape}, {same}, the last values:counts {few}"


def one_file(name: str, path: Path, mask) -> list[str]:
    data = path.read_bytes()
    if data[:3] == b"\xff\xff\xff":  # (numbers by vertex: the count and the values after 15 bytes)
        x = np.frombuffer(data[15:], ">f4")
        few = " ".join(f"{v:.7g}" for v in x[:6])
        same = hashlib.sha256(data).hexdigest()[:12]
        return [
            f"  {name}: {len(x)} numbers, {same}, the first {few}, their sum {x.sum(dtype=float):.9g}"
        ]
    if name.endswith(".mgh") and data[:4] == b"\0\0\0\1":
        import nibabel as nib

        v = nib.load(path)
        return [volume_line(name, str(v.get_data_dtype()), np.asarray(v.dataobj))]
    if name.endswith((".mgz", ".nii.gz")) and data[:2] == b"\x1f\x8b":
        import nibabel as nib

        v = nib.load(path)
        return [volume_line(name, str(v.get_data_dtype()), np.asarray(v.dataobj))]
    if name.endswith("calls.txt") or not data:
        return [f"  {name}: {'empty' if not data else 'the calls'}"]
    return [f"  {name}:", *shown(mask(data.decode("utf-8", "replace")), "  ")]


def table(program: str, only: list[str]) -> int:
    probe = probe_of(program)
    ws = blackbox.workspace()
    root = place(program).parent
    if root.exists():
        shutil.rmtree(root)
    (root / "none").mkdir(parents=True)
    out = [f"{program}: FreeSurfer 8.2.0's answers (compare.py --program {program} --table)", ""]
    for call in CALLS[program]:
        if only and call.name not in only:
            continue
        rc, o, e, _, files = blackbox.run_side(
            probe, as_case(program, call), None, root / "none", root, ws
        )
        env = [
            f"{k}={v}" if v is not None else f"(without {k})"
            for k, v in call.env.items()
            if k not in ("PATH", "STAND_IN_FOLDER")
        ]
        words = [w if re.fullmatch(r"[\w./:=@+-]+", w) else repr(w) for w in call.words]
        out += [f"## {call.name}", " ".join(["$", *env, program, *words]), f"status {rc}"]
        if call.memory:
            out += ["(what it writes depends on memory it does not own)", ""]
            continue
        real = call.name.startswith("real")
        if real:
            out.append("(the programs' own lines are left out)")
        else:
            out += shown(probe.mask(o), "") if o else []
            out += ["standard error:", *shown(probe.mask(e), "")] if e else []
        if files:
            out.append("files:")
            for name, path in sorted(files.items()):
                if real and name.endswith((".log", ".cmd")):
                    out.append(f"  {name}")
                    continue
                out += one_file(name, path, probe.mask)
        out.append("")
        for kept in root.glob("out-*"):
            shutil.rmtree(kept)
    shutil.rmtree(root)
    text = "\n".join(out)
    if only:
        print(text)
        return 0
    (HERE / "calls").mkdir(exist_ok=True)
    (HERE / "calls" / f"{program}.txt").write_text(text, encoding="utf-8")
    print(f"{program}: {len(CALLS[program])} calls")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0], add_help=False)
    ap.add_argument("--program", required=True, choices=list(CALLS))
    ap.add_argument("--table", action="store_true")
    ap.add_argument(
        "--call", action="append", default=[], help="with --table: these calls, printed"
    )
    a, rest = ap.parse_known_args()
    if a.table:
        return table(a.program, a.call)
    sys.argv = [sys.argv[0], *rest]
    return blackbox.main(probe_of(a.program), __doc__)


if __name__ == "__main__":
    raise SystemExit(main())
