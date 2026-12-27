# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_anatomical_stats`` (the clean room of crate larmorx-fs-surfaces, written from ``specs/mris_anatomical_stats.md`` and
``specs/mri_brainvol_stats.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs in a folder with small made subjects: balls whose surfaces, thickness, regions, labels and volumes a few numbers decide;
recon-all's own calls run on copies of the recorded heads' files and are compared with the tables it kept. Never ``-v``: FreeSurfer's
programs may print their licence file with their diagnostic options.
"""

from __future__ import annotations

import os
import re
import shlex
import shutil
import struct
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere, surface
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_register import values
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-anatomical-stats"
PROGRAM = "mris_anatomical_stats"
#: An annotation without colours, and a log that is written to after it was closed: FreeSurfer's memory decides what happens.
MEMORY = ("FS-1641", "FS-1637")


def mask(text: str) -> str:
    """The times hidden."""
    text = re.sub(r"(?m)^Time [\d.e-]+$", "Time *", text)
    return re.sub(r"exec_time_sec [\d.e-]+", "exec_time_sec *", text)


# ---------------------------------------------------------------- the made subjects

#: The regions: four that are no cortex to the program, one nobody has, one with a folder in its name.
REGIONS = {"unknown": (25, 5, 25), "one": (10, 200, 30), "corpuscallosum": (120, 70, 50), "a/two": (200, 20, 60), "nobody": (1, 1, 1), "Medial_wall": (1, 2, 3), "three": (7, 90, 200)}  # fmt: skip
#: What the segmentation's labels are drawn from, and the ribbon's.
LABELS = (0, 2, 3, 41, 42, 77, 78, 79, 4, 5, 43, 44, 10, 49, 11, 12, 13, 50, 17, 18, 26, 28, 60, 14, 15, 24, 72, 30, 62, 85, 16, 7, 8, 46, 47, 251, 253, 255, 31, 63, 9999)  # fmt: skip


def annotation(of: np.ndarray, names: list[str], table: bool = True) -> bytes:
    """An annotation file: a region's colour a vertex, and the colours' names."""
    number = {k: r | g << 8 | b << 16 for k, (r, g, b) in enumerate(REGIONS.values())}
    colours = np.array([number.get(int(k), 12345 if k > 0 else 0) for k in of])
    out = struct.pack(">i", len(of)) + np.stack([np.arange(len(of)), colours], 1).astype(">i4").tobytes()  # fmt: skip
    if not table:
        return out
    word = lambda t: struct.pack(">i", len(t) + 1) + t.encode() + b"\0"  # noqa: E731
    out += struct.pack(">3i", 1, -2, len(names)) + word("made.ctab") + struct.pack(">i", len(names))
    for i, name in enumerate(names):
        out += struct.pack(">i", i) + word(name) + struct.pack(">4i", *REGIONS[name], 0)
    return out


def label(vertices: np.ndarray, first: int = 0) -> str:
    head = f"#!ascii label  , from subject x vox2ras=TkReg\n{len(vertices)}\n"
    return head + "".join(f"{v + first}  0.000  0.000  0.000 0.0000000000\n" for v in vertices)


#: The measures of a subject's `stats/brainvol.stats`.
CACHED = ("BrainSeg, BrainSegVol", "BrainSegNotVent, BrainSegVolNotVent", "SupraTentorial, SupraTentorialVol", "SupraTentorialNotVent, SupraTentorialVolNotVent", "SubCortGray, SubCortGrayVol", "lhCortex, lhCortexVol", "rhCortex, rhCortexVol", "Cortex, CortexVol",
    "TotalGray, TotalGrayVol", "lhCerebralWhiteMatter, lhCerebralWhiteMatterVol", "rhCerebralWhiteMatter, rhCerebralWhiteMatterVol", "CerebralWhiteMatter, CerebralWhiteMatterVol", "Mask, MaskVol", "SupraTentorialNotVentVox, SupraTentorialVolNotVentVox", "BrainSegNotVentSurf, BrainSegVolNotVentSurf",
    "VentricleChoroidVol, VentricleChoroidVol")  # fmt: skip
XFM = """MNI Transform File
% made

Transform_Type = Linear;
Linear_Transform =
  1.10 0.02 -0.03 1.0
 -0.01 1.15 0.04 -2.0
  0.03 -0.02 1.20 3.0;
"""


def head(where: Path, seed: int, times: int = 2, size: float = 1.0, voxels: int = 12, cached: bool = True) -> None:  # fmt: skip
    """A subject: balls with folds for its surfaces, everything else drawn."""
    rng = np.random.default_rng(seed)
    for d in ("surf", "label", "stats", "mri/transforms", "scripts"):
        (where / d).mkdir(parents=True)
    p, faces = sphere(times)
    for side in ("lh", "rh"):
        folds = np.sin(p @ rng.normal(size=(3, 3)) * 3).sum(1) / 3
        white = p * (20 * (1 + 0.3 * folds))[:, None] + rng.normal(size=p.shape) * 0.05
        thick = np.clip(rng.normal(2.5, 0.8, len(p)), 0, 5)
        surfaces = {"white": white, "pial": white * 1.2, "mid": white * 1.1}
        for name, at in surfaces.items():
            (where / f"surf/{side}.{name}").write_bytes(surface(at, faces, size))
        (where / f"surf/{side}.thickness").write_bytes(values(thick, len(faces)))
        of = (np.digitize(p @ rng.normal(size=3), [-0.8, -0.5, -0.2, 0.1, 0.4]) * 3) % 7
        of[of == 4] = 6
        (where / f"label/{side}.regions.annot").write_bytes(annotation(of, list(REGIONS)))
        # (a colour nobody has, and no number at all)
        few = np.where(rng.random(len(p)) < 0.1, 99, of)
        few = np.where(rng.random(len(p)) < 0.1, -1, few)
        (where / f"label/{side}.few.annot").write_bytes(annotation(few, list(REGIONS)))
        (where / f"label/{side}.bare.annot").write_bytes(annotation(of, [], table=False))
        kept = np.flatnonzero(p[:, 0] > -0.6)
        (where / f"label/{side}.cortex.label").write_text(label(kept))
        (where / f"label/{side}.spot.label").write_text(label(np.flatnonzero(p[:, 1] > 0.6)))
        (where / f"label/{side}.none.label").write_text(label(np.array([], int)))
        (where / f"label/{side}.far.label").write_text(label(np.arange(3), len(p) - 1))
    shape = (voxels, voxels + 1, voxels + 2)
    labels = rng.choice(LABELS, size=shape)
    ribbon = rng.choice([0, 0, 2, 3, 41, 42], size=shape)
    for name, v, kind in (("aseg.presurf", labels, mgh.INT), ("aseg", labels, mgh.INT), ("ribbon", ribbon, mgh.UCHAR), ("brainmask", rng.integers(0, 4, shape), mgh.UCHAR), ("T1", rng.integers(0, 200, shape), mgh.UCHAR)):  # fmt: skip
        mgh.write(where / f"mri/{name}.mgz", mgh.mgh(v, kind=kind, voxel=(size, size, size)))
    (where / "mri/transforms/talairach.xfm").write_text(XFM)
    if cached:
        lines = [f"# Measure {n}, something, {v:.6f}, mm^3\n" for n, v in zip(CACHED, rng.uniform(1e3, 1e6, 16), strict=True)]  # fmt: skip
        (where / "stats/brainvol.stats").write_text("".join(lines))


def fill(where: Path) -> None:
    head(where / "s", 1)
    head(where / "fine", 2, times=3)
    head(where / "wide", 3, size=1.5)
    head(where / "new", 4, cached=False)
    head(where / "newer", 5, cached=False, size=1.25)
    head(where / "bare", 6, cached=False)
    # (two heads whose -th3 totals show in the sixth digit where a third is taken and a float made; random testing found the first)
    head(where / "third", 1258955852, size=1.3, voxels=17)
    head(where / "float", 1355, voxels=6)
    (where / "bare/mri/ribbon.mgz").unlink()
    (where / "bare/mri/aseg.presurf.mgz").unlink()
    for name, lost in (("nopial", "surf/lh.pial"), ("nothick", "surf/lh.thickness"), ("nocortex", "label/lh.cortex.label"), ("noxfm", "mri/transforms/talairach.xfm"), ("nomask", "mri/brainmask.mgz"), ("norh", "surf/rh.white"), ("noaseg", "mri/aseg.presurf.mgz")):  # fmt: skip
        shutil.copytree(where / ("new" if name in ("nomask", "norh", "noaseg") else "s"), where / name)  # fmt: skip
        (where / name / lost).unlink()
    (where / "noaseg/mri/aseg.mgz").unlink()
    shutil.copytree(where / "s", where / "group")
    area = np.ones((len(sphere(2)[0]), 1, 1), np.float32)
    mgh.write(where / "group/surf/lh.white.avg.area.mgh", mgh.mgh(area, kind=mgh.FLOAT))
    (where / "bad").mkdir()


HERE = "SUBJECTS_DIR=."
S = "s lh white"
LONG = "n" * 1030
LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing names and values", [
        "", "--help", "--usage", "--version", "--all-info", "-b --version", f"{HERE} -zzz {S}", f"{HERE} -help", f"{HERE} -help x.txt {S}", f"{HERE} -u {S}", f"{HERE} -? {S}", "s", "s lh", f"{HERE} s lh white more", f"{HERE} s lh none", f"{HERE} nobody lh", f"{HERE} -suffix x {S}",
        *(f"{HERE} {o}" for o in ("-log", "-white", "-pial", "-t", "-l", "-m", "-h", "-a", "-c", "-f", "-suffix", "-nsmooth", "-i", "-i 1", "-sdir", "-cortex")), f"-sdir . {S}", f"-sdir none {S}", f"{HERE} -B -NOGLOBAL -No-TH3 {S}", f"{HERE} - {S}"]),
    "whole": ("the hemisphere as a whole", [f"{HERE} {o}" for o in (
        S, f"-b {S}", "s rh pial", "s lh mid", "fine lh white", f"-no-th3 {S}", "-no-th3 -b fine rh pial", f"-f t.txt {S}", "-b -f t.txt -noglobal s lh pial", "-f t.txt s rh mid", "-no-th3 -f t.txt wide lh white", "-log l.txt s lh", f"-log l.txt -noheader {S}", f"-log none/l.txt {S}", f"-f none/t.txt {S}",
        f"-cortex s/label/lh.cortex.label -f t.txt {S}", f"-cortex s/label/lh.none.label -f t.txt -noglobal {S}", f"-cortex none.label {S}", f"-crosscheck {S}", f"-crosscheck -f t.txt {S}", f"-th3 -mgz {S}", "third lh", "float lh")]),
    "regions": ("an annotation's regions", [f"{HERE} {o}" for o in (
        f"-a s/label/lh.regions.annot {S}", f"-b -a s/label/lh.regions.annot -c c.txt -f t.txt -cortex s/label/lh.cortex.label -no-th3 {S}", "-b -a regions -f t.txt fine lh pial", "-b -a rh.regions.annot s rh", f"-b -a s/label/lh.few.annot -f t.txt {S}", f"-b -a s/label/lh.few.annot -cortex s/label/lh.cortex.label -f t.txt {S}", f"-b -a s/label/lh.regions.annot -log l.txt -noheader {S}", f"-a s/label/lh.regions.annot -log l.txt -f t.txt {S}",
        f"-a none {S}", f"-a s/label/lh.bare.annot {S}", f"-a s/label/lh.bare.annot -c c.txt {S}", f"-b -a s/label/lh.regions.annot -c none/c.txt {S}", f"-b -a s/label/lh.regions.annot -cortex s/label/lh.cortex.label -crosscheck -f t.txt {S}", "-b -a s/label/lh.regions.annot -f t.txt fine lh white", f"-b -a s/label/lh.regions.annot -i 1 3 -nsmooth 1 {S}")]),
    "label": ("a label alone", [f"{HERE} {o}" for o in (
        f"-l lh.spot.label {S}", f"-b -l s/label/lh.spot.label -f t.txt {S}", f"-l lh.spot.label -f t.txt -cortex s/label/lh.cortex.label -crosscheck {S}", f"-l lh.none.label -b {S}", f"-l lh.far.label -b {S}", f"-l none {S}", f"-l lh.spot.label -a s/label/lh.regions.annot -b -f t.txt {S}", f"-l lh.spot.label -log l.txt -f t.txt {S}", f"-b -cortex s/label/lh.spot.label -l lh.spot.label -crosscheck -f t.txt {S}")]),
    "thickness": ("the thickness: another file, smoothed, a range; other surfaces between which the volume lies", [f"{HERE} -b {o}" for o in (
        *(f"-nsmooth {n} {m} {S}" for n in ("0", "1", "7", "-2", "x") for m in ("", "-no-th3")), f"-t pial {S}", f"-t none {S}", f"-t none -no-th3 {S}", f"-t s/surf/lh.thickness {S}", f"-i 2 3 {S}", f"-i 9 10 -no-th3 {S}", f"-no-th3 -white mid {S}", f"-no-th3 -pial mid -white mid {S}", f"-white mid {S}", f"-pial none {S}")]),
    "volumes": ("the brain's volumes without the subject's cache, and the histogram nobody fills", [f"{HERE} -b {o}" for o in (
        "-f t.txt new lh white", "-f t.txt -no-th3 new rh pial", "-f t.txt newer lh white", "-f t.txt bare lh white", "-f t.txt nomask lh white", "-f t.txt norh lh white", "-f t.txt noaseg lh white", "-f t.txt noxfm lh white", f"-h h.txt {S}", f"-h h.txt -m brainmask {S}", f"-h h.txt -COR {S}", f"-h h.txt -m none {S}", f"-h h.txt -COR -m T1.mgz {S}")]),
    "failures": ("files that are not there, a group's surface", [f"{HERE} {o}" for o in (
        "nopial lh", "-no-th3 nopial lh", "nothick lh", "-no-th3 -b nothick lh", "nocortex lh", "-no-th3 nocortex lh", "group lh", "group rh", "bad lh")]),
    "names": ("long names", [f"SUBJECTS_DIR={LONG} {S}", f"-sdir {LONG} {S}", f"{HERE} {LONG} lh", f"{HERE} -l {LONG} {S}", f"{HERE} -b -h h.txt -m {LONG} {S}"]),
}  # fmt: skip
#: Seeded subjects of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (8, 1), "standard": (120, 2)}


def draw(rng: np.random.Generator, where: Path) -> str:
    """A subject in the folder, and a line that measures it."""
    shutil.rmtree(where / "r", ignore_errors=True)
    cached = bool(rng.random() < 0.6)
    head(where / "r", int(rng.integers(1 << 30)), times=int(rng.choice([1, 2, 3])), size=float(rng.choice([0.8, 1, 1, 1.3])), voxels=int(rng.choice([6, 17, 140])) if not cached else 6, cached=cached)  # fmt: skip
    side = str(rng.choice(["lh", "rh"]))
    several = rng.random() < 0.6
    words = [f"-a r/label/{side}.{rng.choice(['regions', 'few'])}.annot"] if several else []
    words += [f"-l {side}.spot.label"] if rng.random() < 0.2 else []
    for option, chance in (("-b", 0.6), ("-no-th3", 0.5), ("-f t.txt", 0.8), ("-noglobal", 0.2), (f"-cortex r/label/{side}.cortex.label", 0.5), ("-c c.txt", 0.3), (f"-nsmooth {rng.integers(1, 6)}", 0.3), ("-crosscheck", 0.1), ("-i 1.5 3", 0.1), ("-white mid", 0.1), ("-log l.txt", 0.1)):  # fmt: skip
        words += [option] if rng.random() < chance else []
    return " ".join([HERE, *words, "r", side, str(rng.choice(["white", "pial", "mid"]))])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})

# ---------------------------------------------------------------- recon-all's calls

#: The lines of a table that name the machine, the time and the folder.
OWN = ("# CreationTime", "# hostname", "# user", "# SUBJECTS_DIR", "# AnnotationFileTimeStamp", "# sysname", "# machine")  # fmt: skip


def steady(text: str) -> list[str]:
    return [line for line in text.splitlines() if not line.startswith(OWN)]


def run_head(sub: Path, side: str, checks: CheckList) -> None:
    """recon-all's own calls of a hemisphere: the tables and the colours it kept."""
    for kept in sorted((sub / "stats").glob(f"{side}.*.stats")):
        call = next((x for x in kept.read_text().splitlines() if x.startswith(f"# cmdline {PROGRAM} ")), None)  # fmt: skip
        if call is None:
            continue
        words = shlex.split(call)[3:]
        # (the calls of the exvivo labels run beside them)
        place = "label" if any(w.startswith("./") for w in words) else "scripts"
        inside = lambda w, place=place: os.path.normpath(f"{place}/{w}")  # noqa: E731
        named = [inside(w) for w in words if w.startswith(("./", "../"))]
        colours = next((inside(words[k + 1]) for k, w in enumerate(words) if w == "-c"), None)
        given = [f"surf/{side}.{n}" for n in ("white", "pial", "thickness")]
        given += ["stats/brainvol.stats", "mri/transforms/talairach.xfm"]
        given += [n for n in named if n.startswith("label/") and n != colours]
        for mode, threads in (("reproduce", "1"), ("fix", "4")):
            with folder(lambda where: None) as at:
                mine = at.where / sub.name
                for d in ("scripts", "stats", "label", "surf", "mri/transforms"):
                    (mine / d).mkdir(parents=True)
                for name in given:
                    shutil.copyfile(sub / name, mine / name)
                env = {"SUBJECTS_DIR": str(at.where), "OMP_NUM_THREADS": threads}
                (code, _, err), _ = larmorx(PROGRAM, words, mine / place, env, mode)
                wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                table = mine / "stats" / kept.name
                if not table.is_file() or steady(table.read_text()) != steady(kept.read_text()):
                    wrong.append("another table")
                if colours and (not (mine / colours).is_file() or (mine / colours).read_bytes() != (sub / colours).read_bytes()):  # fmt: skip
                    wrong.append("other colours")
            checks(f"{kept.name}, {mode}", not wrong, detail="; ".join(wrong)[:900])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), case.payload[2], checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [h for h in recorded() if (h / "stats" / "lh.aparc.stats").is_file()]
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(
            f"calls-{h.parent.parent.name}-{side}",
            "recorded",
            what,
            ("recorded", os.fspath(h), side),
        )
        for h in (heads[:1] if tier == "smoke" else heads)
        for side in ("lh", "rh")
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_anatomical_stats: the clean room",
        tool="larmorx freesurfer mris_anatomical_stats (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_anatomical_stats, run beside larmorx in a folder made for the case; recon-all's own tables",
        thresholds=[
            ("exit status, standard output, standard error, every file", "identical with `reproduce`, but for the times"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("recon-all's calls", "every line of the tables but those of the time, the machine and the folder; every byte of the colour tables"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_anatomical_stats.md`, `specs/mri_brainvol_stats.md` and runs of FreeSurfer's program. Never run here: `-v`, with which "
        "FreeSurfer's licence check may print the licence file.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on made subjects, seeded subjects with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )  # fmt: skip
