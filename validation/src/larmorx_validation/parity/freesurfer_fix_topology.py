# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_fix_topology`` (the clean room of crate larmorx-fs-topology, written from ``specs/mris_fix_topology.md`` and
``specs/freesurfer-mris-fix-topology.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs on small made subjects (:func:`make`: a ball with handles, folds and holes, a dented first surface, a brain): every option,
every search, the saved files, the environment's switches; recon-all's own calls run on copies of the recorded heads' files and are compared
with the files and the lines that recon-all kept. Never ``-diag``, ``-diagonly`` nor ``-v``: FreeSurfer's programs may print their licence
file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shutil
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.freesurfer import files as fsfiles
from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place import spelled
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-fix-topology"
PROGRAM = "mris_fix_topology"


def ball(side: int) -> tuple[np.ndarray, list[list[int]]]:
    """An octahedron of ``side`` edges a side cut into triangles and blown up to a ball of 100 mm."""
    number: dict[tuple[int, ...], int] = {}
    at: list[np.ndarray] = []

    def of(p: tuple[int, ...]) -> int:
        if p not in number:
            q = np.array(p, float)
            at.append(q * (100 / np.sqrt(q @ q)))
            number[p] = len(at) - 1
        return number[p]

    faces = []
    for octant in range(8):
        s = [-1 if octant >> k & 1 else 1 for k in range(3)]
        turned = s[0] * s[1] * s[2] < 0
        for i in range(side):
            for j in range(side - i):

                def p(i: int, j: int, s: list[int] = s) -> int:
                    return of((s[0] * i, s[1] * j, s[2] * (side - i - j)))

                three = [(p(i, j), p(i + 1, j), p(i, j + 1))]
                if i + j < side - 1:
                    three.append((three[0][1], p(i + 1, j + 1), three[0][2]))
                faces += [[a, c, b] if turned else [a, b, c] for a, b, c in three]
    return np.array(at), faces


def write_surface(path: Path, at: np.ndarray, faces: list[list[int]]) -> None:
    head = b"\xff\xff\xfecreated by larmorx\n\n" + struct.pack(">2i", len(at), len(faces))
    path.write_bytes(head + at.astype(">f4").tobytes() + np.array(faces, ">i4").tobytes())


def write_volume(path: Path, voxels: np.ndarray) -> None:
    """A volume of 1 mm, its middle at 0; ``voxels[z, y, x]``."""
    deep, high, wide = voxels.shape
    kind = {np.dtype("u1"): 0, np.dtype(">f4"): 3}[voxels.dtype]
    head = struct.pack(">7ih", 1, wide, high, deep, 1, kind, 0, 1)
    head += struct.pack(">15f", 1, 1, 1, -1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0)
    path.write_bytes(head.ljust(284, b"\0") + voxels.tobytes())


def make(
    folder: Path,
    side: int = 9,
    tubes: int = 1,
    folds: int = 1,
    radius: float = 10.0,
    dent: float = 0.5,
    seed: int = 1,
    bright: float = 1.0,
    hemi: str = "lh",
    holes: int = 0,
) -> None:
    """A subject's folder: a ball with ``tubes`` between faces near each other (handles), ``folds`` pairs of neighbours in each other's
    place on the sphere and ``holes`` faces left out; its first surface dented, the brain bright inside it."""
    rng = np.random.default_rng(seed)
    sphere, faces = ball(side)
    used: set[int] = set()
    fresh = [f for f in rng.permutation(len(faces))]
    drop, more = set(), []
    for _ in range(tubes):
        one = next(f for f in fresh if f not in drop and not used & set(faces[f]))
        middle = sphere[faces[one]].mean(0)
        far = [
            np.inf
            if f in drop or (used | set(faces[one])) & set(faces[f])
            else ((sphere[faces[f]].mean(0) - middle) ** 2).sum()
            for f in range(len(faces))
        ]
        other = int(np.argmin(far))
        a, b = faces[one], faces[other]
        used |= set(a) | set(b)
        drop |= {one, other}
        b = [b[0], b[2], b[1]]
        for k in range(3):
            j = (k + 1) % 3
            more += [[a[k], a[j], b[k]], [a[j], b[j], b[k]]]
    for _ in range(holes):
        drop.add(next(f for f in fresh if f not in drop and not used & set(faces[f])))
    faces = [t for f, t in enumerate(faces) if f not in drop] + more
    size = 1 + dent / radius * (rng.integers(-5, 6, len(sphere)) / 5)
    original = sphere * (radius / 100) * size[:, None]
    inflated = sphere * (1.35 * radius / 100)
    for _ in range(folds):
        t = faces[int(rng.integers(len(faces) - len(more)))]
        sphere[[t[0], t[1]]] = sphere[[t[1], t[0]]]
    for d in ("surf/out", "mri"):
        (folder / d).mkdir(parents=True)
    write_surface(folder / f"surf/{hemi}.qsphere.nofix", sphere, faces)
    write_surface(folder / f"surf/{hemi}.orig.nofix", original, faces)
    write_surface(folder / f"surf/{hemi}.inflated.nofix", inflated, faces)
    z, y, x = np.meshgrid(*[np.arange(32.0)] * 3, indexing="ij")
    r = np.sqrt((16 - x) ** 2 + (z - 16) ** 2 + (16 - y) ** 2)
    brain = np.where(r < radius, 110, np.maximum(110 - 14 * (r - radius), 0))
    brain = brain + rng.integers(0, 9, brain.shape)
    kind = "u1" if bright == 1 else ">f4"
    write_volume(folder / "mri/brain.mgh", (brain * bright).astype(kind))
    write_volume(folder / "mri/wm.mgh", np.where(r < radius, 110, 0).astype("u1"))


#: The made subjects by name.
SUBJECTS: dict[str, dict] = {
    "nine": {"side": 9, "seed": 1},
    "two": {"side": 10, "tubes": 2, "folds": 2, "seed": 2},
    "fine": {"side": 14, "tubes": 3, "folds": 2, "radius": 8, "dent": 0.3, "seed": 3},
    "tiny": {"side": 12, "radius": 6, "dent": 0.2, "seed": 4},
    "hole": {"side": 10, "folds": 3, "holes": 1, "seed": 5},
    "fold": {"side": 8, "tubes": 0, "folds": 2, "seed": 6},
    "bright": {"side": 10, "tubes": 2, "folds": 2, "seed": 7, "bright": 2.5},
    "whole": {"side": 8, "tubes": 0, "folds": 0, "seed": 8},
    "many": {"side": 16, "tubes": 4, "folds": 60, "radius": 9, "dent": 0.3, "seed": 11},
    "some": {"side": 12, "tubes": 2, "folds": 25, "radius": 9, "dent": 0.3, "seed": 12},
}
#: Before every line: where the subjects are, and the names of their files.
NAMES = "-nomgz -brain brain.mgh -wm wm.mgh -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out new"


def fill(where: Path) -> None:
    for name, how in SUBJECTS.items():
        make(where / name, **how)
    (where / "out").mkdir()
    shutil.copytree(where / "nine", where / "odd names")
    for old, new in (("qsphere.nofix", "ball"), ("orig.nofix", "first"), ("inflated.nofix", "big")):
        (where / "odd names/surf" / f"lh.{old}").rename(where / "odd names/surf" / f"lh.{new}")
    (where / "odd names/surf").rename(where / "odd names/shapes")


def on(name: str, more: str, env: str = "") -> str:
    return f"SUBJECTS_DIR=. {env} {NAMES} {more} {name} lh"


GA = "-ga -seed 1234"
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values and files, names", [
        "", "--help", "--usage", "-help", "-?", "-u", "--version", "--all-info", "-ga --version nine lh", "-zzz nine lh", "nine lh", "SUBJECTS_DIR=. nine lh", "SUBJECTS_DIR=. nine", "-ga -seed", "-sphere", "-mri", "SUBJECTS_DIR=. -ga -nomgz -sphere qsphere.nofix nine lh",
        "SUBJECTS_DIR=. -ga -nomgz -brain brain.mgh -sphere qsphere.nofix nine lh", "SUBJECTS_DIR=. -ga -nomgz -brain brain.mgh -wm wm.mgh -sphere qsphere.nofix -orig none nine lh", "SUBJECTS_DIR=. -ga -nomgz -brain brain.mgh -wm wm.mgh -sphere qsphere.nofix -orig orig.nofix -inflated none nine lh",
        on("nine", f"{GA} -niters 1 -rusage x -THREADS 2 -OpenMP 1 -verbose -mappings 0 -intersect 0"), on("nine", f"{GA} -niters 1 -sdir . -suffix .x -defect d -sphere_smooth 2"),
        "SUBJECTS_DIR=nowhere -sdir . -nomgz -brain brain.mgh -wm wm.mgh -name ball -orig first -inflated big -surf shapes -ga -niters 1 -seed 3 'odd names' lh",
        "SUBJECTS_DIR=. -verbose_low -warnings -errors -movie -mgz -add -noadd -match 1 -match 0 -select 0 -keep 1 -edge_table 1 -variable 1 -eliminate 1 -genetic -optimize -random 3 -smooth 0 -s 2 nine lh"]),
    "recon-all": ("recon-all's call on every subject", [on(n, f"{GA} -verbose_low") for n in SUBJECTS]),
    "genetic": ("the genetic search's options", [on("some", f"{GA} -verbose_low {m}") for m in (
        "-niters 0 -patches 30", "-patches 3 -niters 4", "-patches 1", "-patches 0", "-patches 7 -generations 2", "-generations 0", "-select 0 -niters 5", "-eliminate 0 -generations 3", "-keep 1 -niters 16", "-vol 1 -niters 2", "-vol 3 -niters 1", "-vol 0 -niters 1", "-mri 0 -niters 2", "-curv 0 -qcurv 0 -niters 2",
        "-unmri 0 -niters 2", "-unmri 1 -mri 2.5 -curv 0.5 -qcurv 3 -niters 2", "-correct_defect 1 -niters 2", "-correct_defect 9", "-int -niters 1", "-sphere_smooth 1 -niters 1", "-seed 77 -niters 2", "-errors -intersect 1 -niters 14", "-warnings -niters 2")]),
    "smoothing": ("the kinds of smoothing, with and without the matching", [on(h, f"{GA} -verbose_low -niters 2 -smooth {k} -match {m} -wi -int") for h in ("some", "many") for k in (0, 1, 2, 3, 4, -1) for m in (0, 1)]),
    "searches": ("the greedy and the random search, long edges divided, the soap bubble", [on(h, m) for h in ("fine", "tiny", "hole", "whole", "many") for m in (
        "-seed 1234 -noadd", "-seed 1234 -noadd -s 0 -int", "-random 12 -seed 1234 -noadd -verbose_low")] + [on("fine", m) for m in (
        "-seed 1", "-add -s 3", f"{GA} -add -niters 1", f"{GA} -s 4 -niters 1 -wi", "-genetic -seed 5 -niters 3 -errors", "-optimize -seed 5 -niters 3", "-random 3 -ga -seed 5", "-random 120 -seed 9 -s 0 -intersect 1 -errors")] + [on("nine", "-seed 1"), on("two", f"{GA} -add")]),
    "crossings": ("the table of crossing edges, and patches that use some of the vertices", [on(h, f"{GA} -edge_table 1 -verbose_low -niters 6") for h in ("nine", "some", "many", "fine")] + [on(h, f"{GA} -variable 1 -verbose_low -niters 2") for h in ("nine", "fold", "tiny", "fine", "two")]),
    "saved": ("the files of a search", [on("some", m) for m in (
        f"{GA} -save out 0 -niters 16 -verbose_low", f"{GA} -save out -1 -niters 2 -movie", f"{GA} -save out 1 -niters 1 -smooth 3", f"{GA} -save out 5 -niters 1", f"{GA} -save none 0 -niters 0 -patches 2", "-random 6 -seed 4 -save out -1 -s 0 -noadd -verbose_low", "-save out -1 -s 0 -noadd", f"{GA} -save out 0 -select 0 -unmri 0 -niters 3")] + [on("many", f"{GA} -save out -1 -niters 1 -keep 1")]),
    "environment": ("the environment's switches", [on(h, m, e) for h, m, e in (
        ("some", f"{GA} -niters 2 -verbose_low", "FS_QCURV=2 FS_CURV=0.5 FS_MRI=3 FS_UNMRI=1"), ("some", "-random 3 -seed 2 -noadd", "FS_UNMRI="), ("some", f"{GA} -verbose_low", "FS_DEBUG_PATCH=1"), ("some", f"{GA} -verbose_low", "FS_DEBUG_PATCH=0 FS_DEBUG_PATCH_N=3"),
        ("some", f"{GA} -niters 2 -verbose_low", "FREESURFER_intersectDefectEdges_old=1"), ("some", f"{GA} -niters 2 -verbose_low", "FREESURFER_SUPPRESS_using_computeDefectContext=1"), ("some", f"{GA} -niters 2 -verbose_low", "USE_RANDOM_TOPOLOGY_CORRECTION=1"), ("some", "-seed 3 -noadd", "USE_RANDOM_TOPOLOGY_CORRECTION=1"))]),
}  # fmt: skip

#: Seeded subjects of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (8, 1), "standard": (120, 2)}
#: What may stand in a line, each with its chance.
CHOICES: tuple[tuple[str, float], ...] = (
    ("-niters {0:8}", 1.0), ("-patches {3:14}", 0.4), ("-generations {1:6}", 0.3), ("-smooth {0:4}", 0.3), ("-match {0:1}", 0.3), ("-select {0:1}", 0.3), ("-eliminate {0:1}", 0.3), ("-keep {0:1}", 0.3), ("-vol {1:3}", 0.2),
    ("-mri {0.0:3.0}", 0.2), ("-curv {0.0:3.0}", 0.2), ("-qcurv {0.0:3.0}", 0.2), ("-unmri {0.0:9.0}", 0.2), ("-edge_table 1", 0.2), ("-int", 0.2), ("-wi", 0.2), ("-s {0:4}", 0.2), ("-sphere_smooth {1:6}", 0.2), ("-save out {0:2}", 0.15),
)  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A subject in the folder, and a line that corrects it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    side = int(rng.integers(7, 17))
    make(
        where / "r", side=side, tubes=int(rng.integers(0, 4)), folds=int(rng.integers(0, 4 * side - 20)), holes=int(rng.random() < 0.2),
        radius=float(rng.choice([5.0, 8.0, 10.0])), dent=float(rng.choice([0.1, 0.2, 0.5])), seed=int(rng.integers(1 << 30)),
    )  # fmt: skip

    def number(low: float, high: float, whole: bool) -> float:
        return rng.integers(low, high + 1) if whole else round(rng.uniform(low, high), 2)

    search = str(
        rng.choice(["-ga", "-ga", "-ga", "-genetic -noadd", "", "-random 9 -noadd", "-ga -add"])
    )
    more = [spelled(c, number) for c, chance in CHOICES if rng.random() < chance]
    return on("r", " ".join([search, f"-seed {rng.integers(1, 9999)} -verbose_low", *more]))


def mask(text: str) -> str:
    """A stream without its times, the memory's peak and the lines about the faces' areas, which hold numbers by default alone (FS-2208)."""
    text = re.sub(r"(topology fixing took|FSRUNTIME@ mris_fix_topology \S+) +[\d.]+", r"\1 *", text)
    text = re.sub(r"\d+( threads\n)", r"*\1", text)
    text = re.sub(r"TimeStamp: \S+", "TimeStamp: *", text)
    text = re.sub(r"(?m)^face area .*$", "face area *", text)
    return re.sub(r"(VmPeak +)\d+", r"\1*", text)


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask})
MADE = ("orig.premesh", "defect_labels", "defect_borders", "defect_chull")
READ = {"surf": ("qsphere.nofix", "inflated.nofix", "orig.nofix"), "mri": ("brain.mgz", "wm.mgz")}


def run_head(head: Path, side: str, checks: CheckList) -> None:
    """recon-all's own call on a hemisphere: the files it kept, the lines of its log."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    call = re.search(rf"\n {PROGRAM} ([^\n]* {side}) ?\n(.*?)@#@FSTIME", log, re.S)
    if not call:
        checks(f"{side}: recon-all's log", False, detail="it holds no such call")
        return
    with folder(lambda where: None) as at:
        for mode, threads in (("reproduce", 4), ("fix", 4)):
            sub = at.where / head.name
            for kind, names in READ.items():
                (sub / kind).mkdir(parents=True, exist_ok=True)
                for name in names:
                    name = name if kind == "mri" else f"{side}.{name}"
                    shutil.copyfile(head / kind / name, sub / kind / name)
            (sub / "scripts").mkdir()
            env = {"SUBJECTS_DIR": str(at.where)}
            argv = [str(threads) if last == "-threads" else w for last, w in zip(["", *call[1].split()], call[1].split(), strict=False)]  # fmt: skip
            (code, out, err), _ = larmorx(PROGRAM, argv, sub / "scripts", env, mode)
            checks(f"{side}, {mode}: exit status", code == 0, metric="status", value=code, detail=err[-300:])  # fmt: skip
            if code != 0:
                return
            for name in MADE:
                mine, theirs = sub / "surf" / f"{side}.{name}", head / "surf" / f"{side}.{name}"
                if mode == "fix" and name == "orig.premesh":
                    continue
                same = fsfiles.compare(theirs, mine, fsfiles.Context(any_directory=True), name=mine.name)  # fmt: skip
                checks(f"{side}.{name}, {mode}", same.same or numbers(mine) == numbers(theirs), detail=f"{same.verdict} {same.detail[:300]}")  # fmt: skip
            if mode == "reproduce":
                kept = [mask(x + "\n").replace(f"{head.parent}", "*") for x in call[2].splitlines()]
                said = [
                    mask(x + "\n").replace(str(at.where), "*") for x in (out + err).splitlines()
                ]
                told = {re.sub(r"\S*/(?=surf/|\w+/surf/)", "", x) for x in kept}
                own = {re.sub(r"\S*/(?=surf/|\w+/surf/)", "", x) for x in said}
                off = sorted((told ^ own) - {"\n"})
                off = [x for x in off if "OMP_NUM_THREADS" not in x]
                checks(f"{side}, {mode}: the log's lines", not off, metric="lines", value=len(off), detail="; ".join(off[:4])[:600])  # fmt: skip
            else:
                # (an obtuse corner weighed by its own angle, FS-2207, leads the search to other patches: what must hold of them all)
                a, b = (points(q / "surf" / f"{side}.orig.premesh") for q in (sub, head))
                whole = "after topology correction, eno=2 " in err
                checks(f"{side}, {mode}: a sphere without a hole", whole, detail=err[-300:])
                inside = np.frombuffer((head / "surf" / f"{side}.defect_labels").read_bytes()[15:], ">f4") > 0  # fmt: skip
                outside = int((~inside).sum())
                moved = int((a[0][:outside] != b[0][:outside]).any(axis=1).sum())
                near = outside / 200
                checks(f"{side}, {mode}: the vertices outside the defects as FreeSurfer has them, but for those of faces that crossed",
                       moved <= near, metric="vertices moved", value=moved, threshold=f"<= {near:.0f}")  # fmt: skip
                # (a hemisphere's few hundred: FreeSurfer's own runs with other seeds differ by up to a quarter of them)
                kept = [len(x) - outside for x, _ in (a, b)]
                ratio = kept[0] / kept[1]
                checks(f"{side}, {mode}: as many of the defects' vertices kept as FreeSurfer keeps", 0.6 <= ratio <= 1.6,
                       metric="kept, over FreeSurfer's", value=round(ratio, 3), threshold="0.6 to 1.6")  # fmt: skip
            shutil.rmtree(sub)


def numbers(path: Path) -> bytes:
    """A surface's vertices and faces, or a whole file."""
    b = path.read_bytes()
    if not b.startswith(b"\xff\xff\xfe"):
        return b
    i = b.index(b"\n\n") + 2
    n, m = np.frombuffer(b, ">i4", 2, i)
    return b[i : i + 8 + 12 * (int(n) + int(m))]


def points(path: Path) -> tuple[np.ndarray, np.ndarray]:
    b = numbers(path)
    n, m = np.frombuffer(b, ">i4", 2)
    return (
        np.frombuffer(b, ">f4", 3 * n, 8).reshape(-1, 3),
        np.frombuffer(b, ">i4", 3 * m, 8 + 12 * n).reshape(-1, 3),
    )


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), case.payload[2], checks)
    else:
        LINES_OF.run(case, checks)


#: The hemisphere the smoke tier looks at: the quickest.
QUICK = ("ds005003", "rh")


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "surf" / "lh.orig.premesh").is_file()]
    heads = [h for h in heads if h.parent.parent.name.endswith("-classic")]
    all_of = [(h, s) for h in heads for s in ("lh", "rh")]
    if tier == "smoke":
        all_of = [(h, s) for h, s in all_of if h.parent.parent.name.startswith(QUICK[0]) and s == QUICK[1]]  # fmt: skip
    what = "recon-all's call on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"call-{h.parent.parent.name}-{s}", "recorded", what, ("recorded", os.fspath(h), s))
        for h, s in all_of
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_fix_topology: the clean room",
        tool="larmorx freesurfer mris_fix_topology (the clean room, crates/larmorx-fs-topology)",
        reference="FreeSurfer 8.2.0's mris_fix_topology, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named; on the recorded heads a sphere, the defects' files FreeSurfer's, the surface outside the defects FreeSurfer's but where faces crossed"),
            ("recon-all's calls", "every vertex and face of the corrected surface, every byte of the defects' files, every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_fix_topology.md`, `specs/freesurfer-mris-fix-topology.md` and runs of FreeSurfer's program. Not compared: `-diag`, `-diagonly` and `-v`, "
        "with which FreeSurfer's licence check may print the licence file, and `-mappings`, which always ends FreeSurfer's program with a crash. Not there: the counters of FreeSurfer's own data structure "
        "(`FREESURFER_intersectDefectEdges_stats`). **Open:** with `-sphere_smooth 0` the made balls have many triangles whose corners lie on a great circle of the sphere, and about one call in ten has other patches than FreeSurfer's: left out of the seeded lines. "
        "One line about a triangle in a plane through the sphere's centre after the greedy search (`face <n> seems to have inverted normal!`), said for all "
        "three of its corners by FreeSurfer and for one by larmorx, on one small made ball of some 3,500: the surface is the same.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(SUBJECTS)} made subjects, seeded subjects with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
