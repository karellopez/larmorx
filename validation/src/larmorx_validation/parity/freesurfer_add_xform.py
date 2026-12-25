# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mri_add_xform_to_header`` (the clean room of crate larmorx-fs-volumes, written from
``specs/mri_add_xform_to_header.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder of small volumes and transform files made for it
(:mod:`~larmorx_validation.parity.freesurfer_lines`). No run is stored in the oracle-output cache:
the key does not hold the folder's files, and a run takes some 15 ms.
"""

from __future__ import annotations

import shutil
import struct
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import (
    compare,
    compare_lines,
    folder,
    folder_then,
    logged_calls,
    times,
    undated,
)
from larmorx_validation.parity.freesurfer_mri_info import draw_axes, header_tags, recorded
from larmorx_validation.parity.harness import (
    SKIPPED,
    Case,
    CaseResult,
    CheckList,
    Outcome,
    Suite,
    in_tier,
)

SUITE = "freesurfer-add-xform"
PROGRAM = "mri_add_xform_to_header"
#: The defects by which FreeSurfer answers from memory that is not the file's, or crashes where the
#: library's clean room ends with an error in both modes.
MEMORY = ("FS-441", "FS-58", "FS-167", "FS-221")

LONG = "n" * 100 + "/"
ROWS = "0.98 0.17 -0.1 4.5\n-0.18 0.97 0.12 -7.25\n0.11 -0.1 0.99 12"


def transforms() -> dict[str, str]:
    head = "MNI Transform File\n% a comment\n\n"
    linear = f"Transform_Type = Linear;\nLinear_Transform =\n{ROWS};\n"
    inverse = linear.replace("Linear;\n", "Linear;\nInvert_Flag = True;\n", 1)
    return {
        "good.xfm": head + linear, "inv.xfm": head + inverse, "two.xfm": head + linear + inverse,
        "oneandbad.xfm": head + linear + "Transform_Type = Thin_Plate_Spline_Transform;\n", "wrong.xfm": "hello\n" + linear,
        "word.xfm": head + linear.replace("0.97", "abc"), "sing.xfm": head + inverse.replace("-0.18 0.97 0.12", "0.98 0.17 -0.1"),
        "header.xfm": head, "empty.xfm": "", "short.xfm": head + linear.split("\n-0.18")[0] + ";\n", "a b.xfm": head + linear,
        "sub/in.xfm": head + linear,
    }  # fmt: skip


def fill(where: Path) -> None:
    rng = np.random.default_rng(3)
    for d in ("sub", "empty", "dir.mgz", "a.b", "infodir", "readonly"):
        (where / d).mkdir()
    for name, text in transforms().items():
        (where / name).write_text(text, newline="")

    def small(shape=(4, 5, 6), kind=mgh.UCHAR, **more) -> bytes:
        return mgh.mgh(rng.integers(0, 200, shape), kind=kind, **more)

    def named(name: str) -> bytes:
        return mgh.tag(31, name.encode() + b"\0")

    axial = ((1, 0, 0), (0, 1, 0), (0, 0, 1))
    v = small(
        voxel=(1, 1.5, 2),
        axes=axial,
        centre=(3, -4, 5.5),
        scan=(2300, 0.5, 2.9, 900, 256),
        tags=[named("good.xfm")],
    )
    holes = (rng.normal(size=(3, 4, 5, 2)) * 10).astype(np.float32)
    holes[1, 2, 3, 0] = np.nan
    files = {
        "v.mgz": v, "v.mgh": small(kind=mgh.SHORT, tags=[named("missing.xfm")]), "plain.mgz": small((3, 4, 5, 2), kind=mgh.FLOAT),
        "all.mgz": mgh.mgh(holes, voxel=(1.5, 1.25, 2), axes=mgh.CORONAL, dof=7, scan=(2300, 0.15, 2.98, 900, 256), tags=header_tags()),
        "bad.mgz": small(tags=[named("wrong.xfm")]), "part.mgz": small(tags=[named("oneandbad.xfm")]), "sag.mgz": small(axes=((0, 1, 0), (0, 0, -1), (-1, 0, 0)), voxel=(1, 1, 3)),
        "norot.mgz": small(good=0), "notags.mgz": small(scan=None), "U.MGZ": v, "noext": v, "trail.": v, "a.b/c": v, "v.nii.gz": v, "cut.mgh": small()[:330],
        "cut.mgz": v[:120], "text.mgz": b"hello\n", "int.mgh": small(kind=mgh.INT),
    }  # fmt: skip
    for name, b in files.items():
        mgh.write(where / name, b)
    (where / "infodir" / "COR-.info").mkdir()
    (where / "link").symlink_to("empty")
    (where / (LONG * 11)).mkdir(parents=True)


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: versions, helps, unknown options, names missing", [
        "", "--version", "--version --help", "--version good.xfm v.mgz out.mgz", "--help", "--usage", "--HELP", "-h", "-H", "-?", "-u", "-U", "-help", "-usage",
        "-x", "--x", "-", "-x good.xfm v.mgz", "good.xfm", "-c good.xfm", "-n", "-n good.xfm", "-c -n good.xfm v.mgz", "-v", "''", "'' v.mgz", "'' '' out.mgz", "good.xfm ''",
        "good.xfm v.mgz ''", "-- good.xfm v.mgz", "good.xfm v.mgz out.mgz more", "-c good.xfm v.mgz out.mgz -v"]),
    "options": ("the options", [
        "good.xfm v.mgz out.mgz", "-c good.xfm v.mgz out.mgz", "-C good.xfm v.mgz out.mgz", "-copy good.xfm v.mgz out.mgz", "-v good.xfm v.mgz out.mgz",
        "-v -v good.xfm v.mgz out.mgz", "-verbose -c good.xfm v.mgz out.mgz", "-n 3 good.xfm v.mgz out.mgz", "-n -c good.xfm v.mgz out.mgz", "good.xfm v.mgz",
        "-c good.xfm v.mgz", "-c '' v.mgz out.mgz", "'' v.mgz out.mgz", "-c '' v.mgz", "-c anything all.mgz out.mgz"]),
    "inputs": ("the inputs", [
        *(f"{c}good.xfm {n} out.mgz" for c in ("", "-c ") for n in ("v.mgh", "plain.mgz", "all.mgz", "bad.mgz", "part.mgz", "sag.mgz", "norot.mgz", "notags.mgz", "int.mgh")),
        *(f"good.xfm {n} out.mgz" for n in ("U.MGZ", "noext", "trail.", "a.b/c", "v.nii.gz", "cut.mgh", "cut.mgz", "text.mgz", "missing.mgz", "missing", "missing/x.mgz", "good.xfm")),
        "good.xfm v*.mgz out.mgz", "FS_SKIP_TAGS=1 good.xfm all.mgz out.mgz", "FS_LEAVE_NANS=1 good.xfm all.mgz out.mgz"]),
    "transforms": ("the transforms' files", [
        *(f"{n} {v} {o}" for n in ("inv.xfm", "two.xfm", "oneandbad.xfm", "wrong.xfm", "word.xfm", "sing.xfm", "header.xfm", "empty.xfm", "short.xfm", "good", "missing", "missing.xfm",
          "sub", "sub/in.xfm", "sub/in", "'a b.xfm'") for v, o in (("v.mgz", "out.mgz"), ("plain.mgz", "empty"), ("v.mgz", "empty")))]),
    "outputs": ("the outputs: files of every format, folders, those that cannot be written", [
        *(f"{c}good.xfm {v} {o}" for c in ("", "-c ") for v in ("v.mgz", "all.mgz") for o in ("out.mgh", "out.nii", "out.nii.gz", "out.mgh.gz", "out.foo", "out", "no/out.mgz", "dir.mgz", "empty",
          "empty/", "infodir", "link", "sub", "v.mgh")),
        *(f"-c good.xfm {v} empty" for v in ("v.mgh", "plain.mgz", "sag.mgz", "norot.mgz", "bad.mgz", "part.mgz", "notags.mgz")), "-c '' v.mgz empty", "'' v.mgz empty", "good.xfm v.mgz missing/",
        "-v good.xfm v.mgz no/out.mgz", "-v good.xfm v.mgz infodir", "-v good.xfm v.mgz empty",
            "header.xfm part.mgz empty",
            "missing.xfm part.mgz empty",
            "-c missing.xfm part.mgz empty",
            "wrong.xfm bad.mgz empty"]),
    "long": ("names longer than FreeSurfer's room", [
        f"-c {LONG * 11}x.xfm v.mgz out.mgz", f"-c {LONG * 11}x.xfm v.mgh out.mgh", f"{LONG * 11}x.xfm v.mgz out.mgz", f"-c {LONG * 9}x.xfm v.mgz out.mgz", f"-c good.xfm v.mgz {LONG * 11}x.mgz", f"-c good.xfm v.mgz {LONG * 11}",
        f"-c good.xfm v.mgz {LONG * 11}none/x.mgz", f"-c good.xfm v.mgz {LONG * 11}x.nii"]),
}  # fmt: skip

#: Seeded lines of each tier: their count and seed.
RANDOM = {"smoke": (60, 1), "standard": (1200, 2)}


def draw_volume(rng: np.random.Generator) -> bytes:
    kind = int(rng.choice([mgh.UCHAR, mgh.INT, mgh.FLOAT, mgh.SHORT]))
    data = rng.normal(size=(*rng.integers(1, 6, 3), rng.integers(1, 4))) * 90
    tags = [t for t in header_tags() if rng.random() < 0.3 and t[:4] != struct.pack(">i", 42)]
    if rng.random() < 0.5:
        tags.insert(
            0, mgh.tag(31, str(rng.choice([*transforms(), "missing.xfm"])).encode() + b"\0")
        )
    return mgh.mgh(abs(data) % 250 if kind == mgh.UCHAR else data, kind=kind, axes=draw_axes(rng), good=int(rng.random() < 0.85), dof=int(rng.integers(3)),
                   voxel=rng.choice([1, 0.8, 2.5, 0.3333], 3), centre=rng.normal(size=3) * 40, scan=rng.normal(size=5) * (2000, 1, 5, 900, 200), tags=tags)  # fmt: skip


def draw(rng: np.random.Generator) -> str:
    names = [n for n in transforms() if " " not in n]
    options = " ".join(str(o) for o in rng.choice(["-c", "-v", "-n 1", "-C"], rng.integers(0, 4)))
    out = rng.choice(["", "out.mgz", "out.mgh", "out.nii", "empty"], p=[0.2, 0.35, 0.15, 0.1, 0.2])
    return f"{options} {rng.choice([*names, 'missing.xfm'])} r{rng.integers(6)}.mgz {out}".strip()


def fill_random(rng: np.random.Generator):
    def files(where: Path) -> None:
        fill(where)
        for k in range(6):
            mgh.write(where / f"r{k}.mgz", draw_volume(rng))

    return files


def run_recorded(head: Path, checks: CheckList) -> None:
    calls = logged_calls(head, PROGRAM)
    raw = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    # (the file names the transform where it lay when it was recorded: a head that was moved since is compared
    # up to its scan parameters, its 256 x 256 x 256 bytes included)
    end = None if f"{head}/" in raw else 284 + 256**3 + 20

    def copy(where: Path) -> None:
        for words in calls:
            shutil.copy(words[-2], where / Path(words[-2]).name)

    with folder(copy) as at:
        for words in calls:
            name = Path(words[-2]).name
            # (the transform's name goes into the file: as it was then)
            options = [w.replace(f"{head}/", f"{folder_then(head)}/") for w in words[:-2]]
            line = " ".join([*options, name, name])
            problem, how = compare(PROGRAM, line, at)
            checks(f"recon-all's call for {name}", not problem and how == "the same", detail=f"{problem or how}"[:900])  # fmt: skip
            # the recording's own file, which later steps read and did not change
            whole = undated(Path(words[-1]).read_bytes())
            from larmorx_validation.parity.freesurfer_file_names import larmorx

            code = larmorx(PROGRAM, line.split(), at.where, {}, "fix")[0][0]
            mine = at.written().get(name, b"")
            checks(
                f"{name}: the recording's file",
                code == 0 and mine[:end] == whole[:end],
                detail=f"{len(mine)} / {len(whole)}",
            )


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "recorded":
        run_recorded(Path(what), checks)
        return
    how: Counter[str] = Counter()
    wrong, n = [], 0
    if kind == "lines":
        n = len(LINES[what][1])
        with folder(fill) as at:
            wrong = compare_lines(PROGRAM, LINES[what][1], at, how, memory=MEMORY)
    else:
        count, seed = what
        rng = np.random.default_rng(seed)
        for _ in range(count // 20):
            with folder(fill_random(rng)) as at:
                wrong += compare_lines(
                    PROGRAM, [draw(rng) for _ in range(20)], at, how, memory=MEMORY
                )
            n += 20
    checks(
        f"{n} lines",
        not wrong,
        metric="count",
        value=len(wrong),
        threshold=0,
        detail="; ".join(wrong[:5])[:2000],
    )
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(
        "how they compare",
        True,
        metric="lines",
        value=how["the same"],
        threshold="reported",
        detail=counts,
    )


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", what, ("lines", k)) for k, (what, _) in LINES.items()]
    for t, (count, seed) in RANDOM.items():
        if in_tier(t, tier):
            out.append(
                Case(
                    f"random-{t}",
                    "random",
                    f"{count} seeded lines on seeded volumes",
                    ("random", (count, seed)),
                )
            )
    heads = recorded()
    if tier == "smoke":
        heads = [h for h in heads if "classic" in str(h) and "1thread" not in str(h)][:3]
    for head in heads:
        out.append(
            Case(
                f"calls-{head.parent.parent.name}",
                "recorded",
                "recon-all's two calls on a recorded head",
                ("recorded", str(head)),
            )
        )
    return out


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    lines = sum(len(v) for _, v in LINES.values())
    return [
        f"**Compared:** {lines} chosen lines (every option, kind of input, transform and output, and the failures), seeded lines on seeded "
        "volumes, and recon-all's two calls on the recorded heads: exit status, both streams and every file written.",
        *times(PROGRAM),
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mri_add_xform_to_header: the clean room",
        tool="larmorx freesurfer mri_add_xform_to_header (the clean room, crates/larmorx-fs-volumes)",
        reference="FreeSurfer 8.2.0's mri_add_xform_to_header, run beside larmorx in a folder made for the case",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            (
                "the default",
                "identical but for FS-01's byte 0, or the spec's answer with the defect named",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mri_add_xform_to_header.md` and runs of FreeSurfer's program. A COR folder as the "
        "input, and the other formats: the record `freesurfer-formats`.",
        highlights=highlights,
    )
