# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_nu_correct.mni`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_nu_correct.mni.md``) with FreeSurfer 8.2.0's script, which is run, never opened.

Each line runs in a folder of small volumes made for it (:mod:`~larmorx_validation.parity.freesurfer_lines`): exit
status, both streams, the script's log and every other file. What says when and where a run was made is masked in
all of them: the date, the machine, the process number in the temporary folder's name. No run is stored in the
oracle-output cache: the key does not hold the folder's files. recon-all's own two calls on the recorded heads are
compared with the volumes the recordings kept, every byte of header and voxels.
"""

from __future__ import annotations

import gzip
import os
import re
import shutil
import tempfile
from collections import Counter
from collections.abc import Callable, Iterable
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer_unit import freesurfer_env
from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import freesurfer_words
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import (
    PENDING,
    Files,
    Folder,
    compare,
    logged_calls,
    run,
    times_on_threads,
    words_of,
)
from larmorx_validation.parity.freesurfer_make_uchar import transforms
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-mri-nu-correct-clean-room"
PROGRAM = "mri_nu_correct.mni"
#: What a run says of itself, in the streams and in the files.
OF_THE_RUN = (
    (r"tmp\.mri_nu_correct\.mni\.\d+", "tmp.mri_nu_correct.mni.*"),
    (r"(?m)^\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d \S+ \d{4}$", "<date>"),
    (r"(?m)^Linux \S+ .*GNU/Linux$", "<uname>"),
    (r"(?m)^(Iteration \d+) .*$", r"\1 <date>"),
    (r"VmPeak +\d+", "VmPeak *"),
    (r"\d{4}/\d\d/\d\d \d\d:\d\d:\d\d", "<time>"),
    # (a number FreeSurfer's program never wrote: mri_convert's report of a grid without directions)
    (r"(?m)^valid   : .*$", "valid   : *"),
    (r"took \d+ minutes and \d+ seconds", "took * minutes and * seconds"),
    (r"(?m)^(# (?:CreationTime|hostname|user|SUBJECTS_DIR|cmdline|BuildStamp|sysname|machine)) .*$", r"\1 *"),
    (r"(?m)^(sysname|hostname|machine|user) .*$", r"\1 *"),
)  # fmt: skip
#: The defects by which FreeSurfer answers from memory that is not the file's, or crashes where the
#: library's clean room ends with an error in both modes.
MEMORY = ("FS-308", "FS-309", "FS-504", "FS-307", "FS-310", "FS-167")


def mask(text: str) -> str:
    for a, b in OF_THE_RUN:
        text = re.sub(a, b, text)
    # (the scripts' full name: larmorx has none by default)
    return re.sub(r"(?m)^/\S*/bin/mri_nu_correct\.mni$", PROGRAM, text)


def streams(text: str) -> str:
    """:func:`mask`, and without the byte 0 behind an error's text (FS-01), which goes through the pipe into the log."""
    return mask(text).replace("\0", "")


def masked(name: str, b: bytes) -> bytes:
    """A file's content. In a volume the length of a command line that holds the process number is hidden too."""
    if name.endswith((".log", ".txt", ".bak")):
        return streams(b.decode("latin-1")).encode("latin-1")
    b = re.sub(rb"(?s)(\0\0\0\x03)\0{6}..(?=[^\0]*tmp\.mri_nu_correct)", rb"\1<length>", b)
    return mask(b.decode("latin-1")).encode("latin-1")


class Work(Folder):
    """The folder, what a run says of itself taken out of its files and their names."""

    def written(self) -> Files:
        return {mask(k): masked(k, v) for k, v in super().written().items()}


def bias(shape: tuple[int, ...]) -> np.ndarray:
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape[:3]], indexing="ij"))
    return 1 + 0.35 * grid[0] - 0.2 * grid[1] * grid[2] + 0.15 * grid[2]


def head(rng: np.random.Generator, shape: tuple[int, ...] = (30, 28, 26)) -> np.ndarray:
    """Three tissues in a ball, brighter to one side, with noise."""
    grid = np.stack(np.meshgrid(*[np.linspace(-1, 1, n) for n in shape[:3]], indexing="ij"))
    r = np.sqrt((grid**2).sum(0))
    v = np.where(r < 0.9, 40.0, 0) + np.where(r < 0.7, 30, 0) + np.where(r < 0.45, 35, 0)
    v = v * bias(shape) + np.where(r < 0.9, rng.normal(size=shape[:3]) * 3, 0)
    return np.clip(v, 0, 250)


def fill(where: Path) -> None:
    rng = np.random.default_rng(11)
    v = head(rng)
    big = {"voxel": (6, 6.5, 7)}
    holes = v.copy()
    holes[3, 4, 5], holes[20, 7, 5] = np.nan, np.inf
    volumes = {
        "in.mgz": mgh.mgh(v, kind=mgh.UCHAR, **big),
        "float.mgz": mgh.mgh(v * 3 + 0.3 * (v > 0), **big),
        "short.mgz": mgh.mgh(v * 9, kind=mgh.SHORT, **big),
        "int.mgz": mgh.mgh(v * 20, kind=mgh.INT, **big),
        "one.mgz": mgh.mgh(v[4:26, 4:24, 4:22], kind=mgh.UCHAR),
        "frames.mgz": mgh.mgh(np.stack([v, v * 0.7], axis=-1), kind=mgh.UCHAR, **big),
        "zeros.mgz": mgh.mgh(np.zeros((12, 12, 12)), kind=mgh.UCHAR, **big),
        "neg.mgz": mgh.mgh(v - 120, **big),
        "holes.mgz": mgh.mgh(holes, **big),
        "flat.mgz": mgh.mgh(np.full((12, 13, 14), 7.0), **big),
        "mask.mgz": mgh.mgh(v > 45, kind=mgh.UCHAR, **big),
        "small--version.mgz": mgh.mgh(v, kind=mgh.UCHAR, **big),
    }
    for name, b in volumes.items():
        mgh.write(where / name, b)
    (where / "t.xfm").write_text(transforms()["tal.xfm"], newline="")
    (where / "text").write_text("words\n")
    (where / "old.log").write_text("an old log\n")
    (where / "dir").mkdir()
    (where / "kept").mkdir()
    (where / "kept" / "mri_nu_correct.mni.log").write_text("before\n")


CALL = "--i in.mgz --o out.mgz --ants-n4"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: no argument, the help, the version, wrong and missing words", [
        "", "--help", "-help", "-h", "-u", "-usage", "--usage", "--version", "--i --version", "--foo", "in.mgz", "--foo --help", "--i in.mgz --help", "--i", "--o", "--mask", "--n", "--log", "--tmp", "--uchar",
        "--lambda", "--uchar missing.xfm", "--o out.mgz", "--i in.mgz", "--i missing.mgz --o out.mgz", "--i in.mgz --o out.mgz --ants-n3 --ants-n4", "--i in.mgz --o out.mgz --ants-n3", "--i small--version.mgz --o out.mgz --ants-n4",
         "'' ''"]),
    "calls": ("recon-all's two calls and the options with ANTs' N4", [
        "--no-rescale --i one.mgz --o out.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50", "--i one.mgz --o out.mgz --uchar t.xfm --n 2 --ants-n4", CALL, f"{CALL} --uchar t.xfm", f"{CALL} --uchar t.xfm --no-uchar --no-float",
        f"{CALL} --cm", f"{CALL} --no-float", f"{CALL} --no-float --uchar t.xfm", f"{CALL} --no-float --float --cm --uchar t.xfm --nouchar", f"{CALL} --cm --no-rescale --ants-no-char", f"{CALL} --cm --no-rescale --rescale",
        f"{CALL} --no-float --ants-n4-replace-zeros", f"FS_ANTS_N4_REPLACE_ZEROS=1 {CALL} --no-float", f"FS_ANTS_N4_REPLACE_ZEROS=1 {CALL} --no-float --no-ants-n4-replace-zeros", f"FS_ANTS_N4_REPLACE_ZEROS=x {CALL}", f"FS_ANTS_N4_REPLACE_ZEROS=1x {CALL}",
        f"FS_ANTS_N4_REPLACE_ZEROS='1 0' {CALL}", f"FS_ANTS_N4_REPLACE_ZEROS='' {CALL} --cm", f"FS_ANTS_N4_REPLACE_ZEROS=-3 {CALL} --cm", f"{CALL} --no-ants-n4 --ants-n4 --cm --stop 0.1 --fwhm 0.2 --shrink 2 --lambda 1e-3", f"{CALL} --cm --ants4-threads-nondetermistic 1"]),
    "folders": ("the log, the temporary folder, outputs in other folders and formats", [
        f"{CALL} --cm --no-cleanup", f"{CALL} --cm --tmp work", f"{CALL} --cm --tmpdir work/a/b --cleanup", f"{CALL} --cm --tmp text", f"{CALL} --cm --log other.log", f"{CALL} --cm --log old.log", f"{CALL} --cm --log no/x.log",
        f"{CALL} --cm --log /dev/null", "--i in.mgz --o kept/out.mgz --ants-n4 --cm", "--i in.mgz --o new/a/out.nii.gz --ants-n4 --cm", "--i in.mgz --o out.mgh --ants-n4 --cm", "--i in.mgz --o out.foo --ants-n4 --cm", "--i in.mgz --o text/out.mgz --ants-n4 --cm",
        "--i in.mgz --o in.mgz --ants-n4 --cm", "--i in.mgz --o in.mgz --ants-n4 --uchar t.xfm"]),
    "volumes": ("the kinds of volume", [
        *(f"--i {v}.mgz --o out.mgz --ants-n4 --cm{more}" for v in ("float", "short", "int", "one", "frames", "zeros", "holes", "flat") for more in ("", " --no-rescale --ants-no-char")),
        # (with the rescale the sign of its zeros differs: mri_convert --like's clean room writes 0 for -0)
        "--i neg.mgz --o out.mgz --ants-n4 --cm --no-rescale --ants-no-char", "--i neg.mgz --o out.mgz --ants-n4 --cm --no-rescale", "FS_ANTS_N4_REPLACE_ZEROS='1 b' --i in.mgz --o out.mgz --ants-n4 --cm",
        "--i text --o out.mgz --ants-n4", "BC_LINE_LENGTH=12 --i float.mgz --o out.mgz --ants-n4 --cm", "BC_LINE_LENGTH=0 --i float.mgz --o out.mgz --ants-n4 --cm"]),
    "masks": ("a mask", [f"{CALL} --cm --mask mask.mgz", f"{CALL} --cm --mask mask.mgz --mask-dilate 2", f"{CALL} --cm --mask missing.mgz", f"{CALL} --cm --mask in.mgz --no-rescale"]),
    "mni": ("without ANTs, where MNI's nu_correct is not installed", [
        "--i in.mgz --o out.mgz", "--i in.mgz --o out.mgz --n 3 --cm --proto-iters 5 --distance 30", "--i in.mgz --o out.mgz --n x", "--i in.mgz --o out.mgz --n 2x", "--i in.mgz --o out.mgz --mask mask.mgz", "--i text --o out.mgz", "--i in.mgz --o out.mgz --no-float"]),
}  # fmt: skip
#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (4, 1), "standard": (60, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A volume ``r.mgz`` in the folder, and a line with it."""
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT]))
    shape = tuple(int(n) for n in rng.integers(9, 34, 3))
    v = head(rng, shape) * (1 if kind == mgh.UCHAR else float(rng.choice([1, 5, 40])))
    mgh.write(where / "r.mgz", mgh.mgh(v, kind=kind, voxel=tuple(rng.uniform(4, 9, 3))))
    line = ["--i r.mgz --ants-n4", f"--o out.{rng.choice(['mgz', 'mgz', 'nii', 'mgh'])}"]
    options = ["--no-rescale", "--ants-no-char", "--no-float", "--uchar t.xfm", "--no-cleanup",
               "--ants-n4-replace-zeros", "--tmp work", "--log l.txt"]  # fmt: skip
    line += [str(o) for o in rng.choice(options, rng.integers(0, 4), replace=False)]
    # (without --cm the output is conformed: 256³ voxels)
    return " ".join(line + (["--cm"] if rng.random() < 0.8 else []))


def allowed(line: str) -> str:
    """The line, refused where it asks an official program for a trace (``--debug`` is of the text alone)."""
    freesurfer_words.refuse(*words_of(line))
    return line


def pending(line: str, at: Work) -> str:
    """What larmorx says that it cannot do yet, where the script's way to MNI's program meets it: the MINC files that
    ``mri_convert``'s clean room does not write."""
    r = run(PROGRAM, line, at, streams)
    m = PENDING.search(r.reproduce[0][1])
    return m.group() if m and r.reproduce[0][0] == r.theirs[0][0] else ""


def around() -> dict[str, str]:
    """What the script reads of its environment, for both programs: FreeSurfer's folder (FS-2023) and a path with ``bc``
    (FS-1343)."""
    home = freesurfer_env()["FREESURFER_HOME"]
    return {"FREESURFER_HOME": home, "PATH": f"{home}/bin:/usr/bin:/bin"}


def last_bits(line: str, at: Work) -> bool:
    """Whether the default's answer differs from FreeSurfer's in numbers alone: its logarithms and exponentials are
    rounded correctly, and N4, which repeats itself 200 times, can show the last bit on a volume of few voxels (the filter
    works on every fourth one). The same status, messages, files and words; ``reproduce`` is FreeSurfer's to the byte."""
    r = run(PROGRAM, line, at, streams)
    (code, out, err), files = r.default
    (their_code, their_out, their_err), theirs = r.theirs
    plain = [re.sub(r"-?\d*\.\d+(e[-+]\d+)?", "#", text) for text in (out, their_out)]
    return r.reproduce == r.theirs and code == their_code and err == their_err and plain[0] == plain[1] and sorted(files) == sorted(theirs)  # fmt: skip


def compared(lines: Iterable[str], at: Work, how: Counter[str]) -> list[str]:
    """What is wrong with the lines."""
    before = " ".join(f"{k}={v}" for k, v in around().items())
    wrong = []
    for line in lines:
        asked = f"{before} {allowed(line)}"
        if "--ants-n" not in line and (m := pending(asked, at)):
            how[m] += 1
            continue
        problem, answer = compare(PROGRAM, asked, at, mask=streams, memory=MEMORY)
        if problem.startswith("default: ") and last_bits(asked, at):
            problem, answer = (
                "",
                "FreeSurfer's with `reproduce`; by default the C library's last bits, seen by N4",
            )
        how[answer] += 1
        if problem:
            wrong.append(f"{asked!r}: {problem}".replace(str(at.where), "<DIR>"))
    home = around()["FREESURFER_HOME"]
    return [w.replace(before + " ", "").replace(home, "$FREESURFER_HOME") for w in wrong]


def runs(lines: list[str] | Callable[[Work], list[str]], how: Counter[str]) -> list[str]:
    """What is wrong with some lines in a folder of their own."""
    where = Path(os.path.realpath(tempfile.mkdtemp(prefix="lx-nu-")))
    try:
        fill(where)
        at = Work(where)
        return lines(at) if callable(lines) else compared(lines, at, how)
    finally:
        shutil.rmtree(where)


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "recorded":
        run_recorded(Path(what), checks)
        return
    how: Counter[str] = Counter()
    if kind == "lines":
        n = len(LINES[what][1])
        wrong = runs(LINES[what][1], how)
    else:
        n, seed = what

        def drawn(at: Work) -> list[str]:
            rng, out = np.random.default_rng(seed), []
            for _ in range(n):
                line = draw(rng, at.where)
                at.freeze()
                out += compared([line], at, how)
            return out

        wrong = runs(drawn, how)
    checks(f"{n} lines", not wrong, metric="count", value=len(wrong), threshold=0,
           detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks("how they compare", True, metric="lines", value=how["the same"], threshold="reported",
           detail=counts)  # fmt: skip


def run_recorded(where: Path, checks: CheckList) -> None:
    """recon-all's own calls, against the volumes the recording kept (FreeSurfer ran N4 on one thread): every byte of
    header and voxels with ``reproduce``; by default, whose logarithms and exponentials are rounded correctly, a voxel
    in some hundred thousand by 1 in N4's result (``freesurfer-ants-n4``'s record says it of the filter), by 2 once scaled."""
    calls = logged_calls(where, PROGRAM)
    checks("recon-all's calls in the log", bool(calls), metric="calls", value=len(calls), threshold="reported")  # fmt: skip
    for words in calls:
        output = words.index("--o") + 1
        name = Path(words[output]).name
        kept = np.frombuffer(gzip.decompress((where / "mri" / name).read_bytes()), np.uint8)
        asked = [*words[:output], "out.mgz", *words[output + 1 :]]
        call = " ".join(w.replace(f"{where}/mri/", "") for w in words).replace(f"{where}/mri", ".")
        for mode, threads in (("reproduce", 1), ("reproduce", 4), ("fix", 4)):
            folder = Path(tempfile.mkdtemp(prefix="lx-nu-"))
            try:
                env = {"OMP_NUM_THREADS": str(threads), **around()}
                (code, _, _), _ = larmorx(PROGRAM, asked, folder, env, mode)
                mine = np.frombuffer(gzip.decompress((folder / "out.mgz").read_bytes()), np.uint8) if code == 0 else kept[:0]  # fmt: skip
            finally:
                shutil.rmtree(folder)
            n = 284 + 256**3
            told = f"{call} ({mode}, {threads} threads)"
            if len(mine) < n or not np.array_equal(mine[:284], kept[:284]):
                checks(f"{told}: a volume with the recorded header", False, detail=f"status {code}")
                continue
            apart = np.abs(mine[284:n].astype(np.int16) - kept[284:n])
            count, most = int(np.count_nonzero(apart)), int(apart.max())
            allowed = (0, 0) if mode == "reproduce" else (n // 100_000, 2)
            checks(f"{told}: the recorded volume", count <= allowed[0] and most <= allowed[1], metric="voxels that differ",
                   value=count, threshold=allowed[0], detail=f"by {most} at most")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in LINES.items()]
    for t, (count, seed) in RANDOM.items():
        if in_tier(t, tier):
            what = f"{count} seeded volumes and options"
            out.append(Case(f"random-{t}", "random", what, ("random", (count, seed))))
    heads = [h for h in recorded() if "1thread" not in str(h)]
    if tier == "smoke":
        heads = [h for h in heads if "classic" in str(h)][:1]
    for h in heads:
        name = f"calls-{h.parent.parent.name}"
        out.append(Case(name, "recorded", "recon-all's calls on a recorded head", ("recorded", str(h))))  # fmt: skip
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    lines = sum(len(v) for _, v in LINES.values())
    return [
        f"**Compared:** {lines} chosen lines (every option, kind of volume, folder and failure), seeded volumes and options, and recon-all's own "
        "calls on the recorded heads: exit status, both streams, the script's log and every file written.",
        *times_on_threads(PROGRAM, "nu-correct-time.json"),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_nu_correct.mni: the clean room",
        tool="larmorx freesurfer mri_nu_correct.mni (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_nu_correct.mni, run beside larmorx in a folder made for the case; recon-all's recorded volumes",
        thresholds=[
            ("exit status, standard output, standard error, the log, the files written", "identical with `reproduce`"),
            ("the default", "identical but for FS-01's byte 0, or the spec's answer with the defect named, or the C library's last bits as N4 shows them on a few voxels"),
            ("recon-all's calls", "the recorded volumes, every byte of header and voxels, with `reproduce`; by default 1 in 100,000 voxels by 2 at most"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_nu_correct.mni.md` and runs of FreeSurfer's script. What says when and where a run was made is "
        "masked: the date, the machine, the process number in the temporary folder's name. MNI's `nu_correct` is not installed here, as with FreeSurfer 8.2.0 itself.",
        highlights=highlights,
    )  # fmt: skip
