# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_place_surface`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/freesurfer-mris-place-surface.md`` and ``specs/mris_place_surface.md``) with FreeSurfer 8.2.0's program,
which is run, never opened.

Each line runs in a folder of small heads made for it (:mod:`~larmorx_validation.parity.freesurfer_place_heads`,
:mod:`~larmorx_validation.parity.freesurfer_lines`); recon-all's own calls run on copies of the recorded heads' files
and are compared with what recon-all kept: every coordinate and tag of a surface, every value of a map, every line of
the log. No option that sets a diagnostic level: FreeSurfer's licence check would then print the licence file.
"""

from __future__ import annotations

import itertools
import os
import re
import shutil
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx, official
from larmorx_validation.parity.freesurfer_lines import Lines, folder, undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place_heads import converted, make
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-place"
PROGRAM = "mris_place_surface"
#: The defects by which FreeSurfer answers from memory that is not the case's: numbers a file ends before, a histogram read
#: outside its bins, what an earlier vertex left behind a search's last place, the
#: number before a list (on one head it hangs on the length of an output's name), what
#: lies past a volume's end, a volume that was let go of (mostly a crash, once an error's message), vertex -1.
MEMORY = ("FS-167", "FS-22", "FS-1552", "FS-1865", "FS-1873", "FS-1874", "FS-2254")
#: Those that larmorx names and keeps in both modes.
KEPT = ("FS-1862", "FS-1867", "FS-1869", "FS-1874", "FS-2195")
#: What a line holds that is the run's own, not the answer's.
OWN = (
    (r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *"),
    (r"finished in \S+ min", "finished in * min"),
    (r"(VMPeak = |VmPeak +)\d+", r"\1*"),
    (r"vno start=\d+, stop=\d+", "vno start=*, stop=*"),
    (r"thread:\d+", "thread:*"),
    (r"positioning took \S+ minutes", "positioning took * minutes"),
    (r"(#ET# mris_place_surface) +\S+ minutes", r"\1 * minutes"),
    (r"(?m)^( ah )\S+( 0)$", r"\1*\2"),  # (FS-1880)
    (r"(?m)( t=|^t = |, t = |^CPTL: t = )[-+.e\d]+( minutes)?$", r"\1*"),
)


def mask(text: str) -> str:
    """The minutes, the memory and the threads' numbers hidden."""
    for pattern, name in OWN:
        text = re.sub(pattern, name, text)
    return text


# ---------------------------------------------------------------- lines on made heads

OBLIQUE = np.array([[0.0, 0.8, -0.6], [0, 0.6, 0.8], [1, 0, 0]])
SMALL = {"size": 32, "steps": 3}
#: The heads in the folder: how each is made.
HEADS: dict[str, dict] = {
    "a": SMALL,
    "b": {"size": 40, "steps": 4, "folds": 0.18, "noise": 0.4},
    "crushed": {**SMALL, "crush": True, "noise": 0.4},
    "wide": {**SMALL, "voxel": 1.5, "crush": True, "noise": 0.5},
    "fine": {**SMALL, "voxel": 0.8},
    "coarse": {**SMALL, "voxel": 1.5},
    "oblique": {**SMALL, "axes": OBLIQUE, "voxel": 0.9},
    "float": {**SMALL, "kind": np.float32},
    "short": {**SMALL, "kind": np.int16},
    "few": {"size": 24, "steps": 1},
    "two": {"size": 40, "steps": 4, "second": True},
    "small": {"size": 48, "steps": 3, "voxel": 0.8, "second": True, "noise": 0.4, "folds": 0.18},
    "named": {"size": 40, "steps": 4, "noise": 0.3, "regions": True},
    # (found by random testing: the removal of the crossings draws all the vertices together; it ends with crossings left; a search
    # passes the volume's last slices; the order of the moves with voxels above 1 mm;
    # lines along the planes between the voxels; vertices that become still between two scales, close together; a pial surface's
    # midline in bright voxels; a vertex turned away from its part of the box by one that touches it)
    "point": {"size": 32, "steps": 1, "crush": True, "seed": 1033702541},
    "knot": {
        "size": 28,
        "steps": 1,
        "crush": True,
        "noise": 0.4,
        "folds": 0.03,
        "voxel": 1.3,
        "kind": np.int16,
        "seed": 1977267116,
    },
    "verge": {"size": 28, "steps": 4, "noise": 0.05, "voxel": 1.3, "seed": 1218275420},
    "ball": {"size": 28, "steps": 3, "noise": 0.05, "folds": 0.0, "seed": 68863808},
    "dense": {"size": 28, "steps": 5, "folds": 0.09, "voxel": 0.7, "seed": 143926176},
    "close": {"size": 28, "steps": 4, "folds": 0.2, "voxel": 2.0, "close": True, "seed": 68988257},
    "grey": {"size": 32, "steps": 4, "seed": 1302017618},
    "edge": {"size": 28, "steps": 4, "noise": 0.9, "folds": 0.22, "voxel": 0.7, "seed": 243342031},
    # (the points' pull adds up on vertices that stay; a surface that comes to the volume's end, where there are no labels)
    "still": {
        "size": 28,
        "steps": 5,
        "noise": 0.8,
        "folds": 0.0718997288561216,
        "axes": OBLIQUE,
        "seed": 233492953,
    },
    # (the search on a second volume passes the volumes' ends)
    "end": {"size": 18, "steps": 3, "second": True},
    "ends": {"size": 17, "steps": 3, "second": True, "folds": 0.2, "axes": OBLIQUE, "voxel": 1.2},
    "beyond": {
        "size": 32,
        "steps": 4,
        "noise": 0.05,
        "folds": 0.15328946545238634,
        "crush": True,
        "regions": True,
        "seed": 326002716,
    },
}
BASE = "--adgws-in {h}/surf/autodet.gw.stats.lh.dat --threads 1 --invol {h}/mri/brain.finalsurfs.mgz --lh"
FULL = f"{BASE} --seg {{h}}/mri/aseg.presurf.mgz --wm {{h}}/mri/wm.mgz"
FIRST = f"{FULL} --i {{h}}/surf/lh.orig --o lh.out --white --nsmooth 5"
SECOND = f"{FULL} --i {{h}}/surf/lh.orig --o lh.out --white --nsmooth 0 --rip-label {{h}}/label/lh.cortex.label --rip-bg --rip-surf {{h}}/surf/lh.white0 --aparc {{h}}/label/lh.aparc.annot"  # fmt: skip
PIAL = f"{FULL} --i {{h}}/surf/lh.white0 --o lh.out --pial --nsmooth 0 --rip-label {{h}}/label/lh.cortex.label --pin-medial-wall {{h}}/label/lh.cortex.label --aparc {{h}}/label/lh.aparc.annot --repulse-surf {{h}}/surf/lh.white0 --white-surf {{h}}/surf/lh.white0"  # fmt: skip
OUTS = "--ripflag-out rip.mgz"
#: The same by a subject's name, the intensities' statistics made from its files.
SUBJECT = "--threads 1 --s {h} lh orig out --white --nsmooth 5"
SUBJECT_PIAL = "--threads 1 --s {h} lh white0 out --pial --repulse-surf {h}/surf/lh.white0 --white-surf {h}/surf/lh.white0 --rip-label {h}/label/lh.cortex.label"
WAYS = {
    "first": FIRST,
    "second": SECOND,
    "pial": PIAL,
    "subject": SUBJECT,
    "subject-pial": SUBJECT_PIAL,
}
#: How often a drawn line is each.
CHANCES = (0.3, 0.25, 0.3, 0.08, 0.07)
#: What a pial surface's line on a second volume adds, and how often.
SEVERAL = (
    ("--mmvol r/mri/T2.mgz T2", 0.5),
    ("--mm-refine 2 T1 r/mri/brain.finalsurfs.mgz T2 r/mri/T2.mgz", 0.2),
    ("--mm-refine 1 FLAIR r/mri/FLAIR.mgz --mm-min-p-grey 8", 0.1),
    ("--mm-refine 1 T2 r/mri/T2.mgz", 0.05),
    # (a surface that begins 2 mm from the white one: only there do vertices move)
    (
        "--blend-surf -3 r/surf/lh.orig --mm-refine 2 T1 r/mri/brain.finalsurfs.mgz T2 r/mri/T2.mgz",
        0.05,
    ),
    ("--mm-refine 3 T1 r/mri/brain.finalsurfs.mgz T2 r/mri/T2.mgz FLAIR r/mri/FLAIR.mgz", 0.1),
)


#: The kinds of file a parcellation comes in beside its own.
ANNOTATIONS = ("mgz", "gii", "nii.gz")


def fill(where: Path) -> None:
    for name, how in HEADS.items():
        make(where / name, **{"seed": sum(name.encode()), **how})
    (where / "bad").mkdir()
    (where / "bad" / "short.dat").write_text(
        "".join((where / "a/surf/autodet.gw.stats.lh.dat").read_text().splitlines(True)[:13])
    )
    (where / "bad" / "words.dat").write_text(
        "hemicode one\nwhite_border_hi 100\nwhite_border_low 5"
    )
    whole = (where / "a/surf/autodet.gw.stats.lh.dat").read_text()
    for name, text in (
        ("empty", ""),
        ("shifted", whole.split("\n", 1)[1]),
        ("more", whole + "extra 5\n"),
    ):
        (where / "bad" / f"{name}.dat").write_text(text)
    for name, text in (
        ("none", '{"points": [], "vox2ras": "tkreg"}'),
        ("number", '{"points": 3}'),
        ("text", "hello"),
        ("list", "[1]"),
        ("half", '{"points": [{"coordinates": {"x": 1, "y": 2}}], "vox2ras": "tkreg"}'),
    ):
        (where / "bad" / f"{name}.json").write_text(text)
    # a subject's finished surfaces
    for name in ("white", "white.preaparc", "pial.T1"):
        shutil.copyfile(where / "a/surf/lh.white0", where / "a/surf" / f"lh.{name}")
    (where / "bad" / "lh.cut").write_bytes((where / "a/surf/lh.orig").read_bytes()[:900])
    (where / "bad" / "text").write_text("hello\n")
    converted(where / "a" / "mri", ("brain.finalsurfs", "wm"), ("mnc", "img", "gii", "nrrd"))
    converted(where / "a" / "mri", ("aseg.presurf",), ("img", "gii"))
    # a parcellation in the other kinds of file, by FreeSurfer's own converter
    for ending in ANNOTATIONS:
        words = ["--annot", "named/label/lh.aparc.annot", "named/surf/lh.orig", f"named/label/lh.new.{ending}"]  # fmt: skip
        official("mris_convert", words, where, {})


def on(head: str, way: str, more: str = "") -> str:
    """A placement of a head's surface, with ``more`` after it."""
    return f"SUBJECTS_DIR=. {WAYS[way]} {more}".replace("{h}", head).strip()


def bare(line: str) -> str:
    """A line without the variable that some of FreeSurfer's steps ask for."""
    return line.replace("SUBJECTS_DIR=. ", "")


def less(line: str, *words: str) -> str:
    """A line without some options and their values."""
    for w in words:
        line = re.sub(rf" {w}( [^- ]\S*)?(?= |$)", "", line)
    return line


LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, the checks in their order", [
        "", "--help", "--HELP", "--version", "--all-info", "-zzz", "--zzz", "zzz", "--white", "--white --i a/surf/lh.orig", "--white --o lh.out", "--pial --i a/surf/lh.orig --o lh.out", "--i", "--nsmooth", "--curv", "--adgws-in", "--adgws-in none.dat",
        "--pin-medial-wall", "--pin-medial-wall none.label", *(f"{e} --pin-medial-wall {f}".strip() for e in ("", "SUBJECTS_DIR=.") for f in ("./none.label", "a/label/lh.cortex", "bad/text")), f"{on('a', 'first')} --checkopts", f"{on('a', 'first')} --CheckOpts --nocheckopts --nothing", f"{on('a', 'pial')} --checkopts", less(on("a", "pial", "--checkopts"), "--white-surf"), less(on("a", "pial", "--checkopts"), "--repulse-surf"),
        "--rip-projection 1 2", "--fill-lat-vents 1 2", "--blend-surf 1", "--sd /nowhere", "--supiters 2", "--max_reductions 1", "--stop x", "--no-rip-bg-no-annot", "--no-rip-bg-lof --no-rip-wmsa --no-rip-lesion --rip-freeze --no-pin-medial-wall", "--white_border_hi 5 --pial_inside_hi x", "--white-border-low 5", "--intensity x --curv x --tspring x",
        "--intensity 0.3 --CURV 2 --tspring x --nspring 1e-3 --repulse 2 --surf-repulse 3 --white --checkopts --i a --o b", "--outvol-only"]),
    "first": ("the first placement on every kind of head", [on(h, "first", OUTS if h in "ab" else "") for h in HEADS if h not in ("named", "two", "small", "edge", "verge", "ball", "dense", "grey", "close", "still", "beyond", "end", "ends")]),
    "second": ("the second placement, with labels, the basal ganglia and a surface to look from", [on(h, "second", OUTS if h in "ab" else "") for h in ("a", "b", "crushed", "oblique")]),
    "pial": ("the pial placement", [on(h, "pial", OUTS if h in "ab" else "") for h in ("a", "b", "crushed", "fine", "coarse", "float")]),
    "host": ("the computer's name as the variable HOST gives it, five letters of it", [f"HOST={name} {on('a', way)}" for way in ("first", "pial") for name in ("''", "ab", "abcde", "workstation")]),
    "weights": ("other weights, averages, distances and smoothing", [
        on("a", "first", m) for m in ("--intensity 0.35 --tspring 0.5 --nspring 0.1 --curv 0.6", "--repulse 0", "--n_averages 9", "--n_averages 0", "--n_averages -1", "--n_averages x", "--max-cbv-dist 1.5", "--nsmooth 0", "--nsmooth 2")] + [
        on("a", "pial", m) for m in ("--surf-repulse 0", "--repulse 3", "--surf-repulse 2 --intensity 0.3", "--n_averages 5", "--n_averages 1", "--n_averages 0", "--max-cbv-dist 2", "--tspring 1.5 --nspring 1.7")] + [
        on("a", "first", "--tspring 1.5 --nspring 1.7"), on("point", "second"), on("knot", "second", f"--rip-midline {OUTS}"), on("knot", "second", OUTS), on("edge", "pial", "--target lh.target"), on("verge", "first", "--max-cbv-dist 6.2375"), on("dense", "first"), on("close", "first", "--nsmooth 0"), on("close", "second"), on("grey", "pial", "--rip-midline"), on("ball", "first"), on("ball", "pial", "--intensity 0.571 --nsmooth 6")]),
    "statistics": ("the intensities' statistics: files that are not whole, the limits given one by one", [
        *(on("a", "first", "--adgws-out out.dat").replace("a/surf/autodet.gw.stats.lh.dat", f"bad/{f}.dat") for f in ("short", "words", "empty", "shifted", "more")), on("a", "first", "--adgws-out out.dat"), on("a", "first", "--adgws-out no/out.dat"),
        on("a", "first", "--white_border_hi 101 --white_outside_low 51 --white_inside_hi 111 --white_outside_hi 104 --adgws-out out.dat"), on("a", "first", "--white_border_low 71"), on("a", "first", "--white_border_low_factor 0.5"), on("a", "first", "--white_border_low 71 --white_border_low_factor 0.9"),
        on("a", "pial", "--pial_border_hi 55 --pial_border_low 25 --pial_outside_low 11 --pial_inside_hi 94 --pial_outside_hi 45"), on("a", "first").replace("SUBJECTS_DIR=. ", "SUBJECTS_DIR=. --white_border_hi 101 --white_border_low 71 ")]),
    "volume": ("the volume made ready otherwise", [
        on("b", "first", m) for m in ("--no-intensity-proc", "--restore-255 --outvol out.mgz", "--fill-lat-vents 2 1 3 --outvol out.mgz", "--fill-lat-vents 1.4 3 2 --restore-255", "--fill-lat-vents 0 1 1", "--fill-lat-vents 2 5 1", "--no-intensity-proc --fill-lat-vents 1 1 1 --outvol out.mgz")] + [
        on("b", "pial", m) for m in ("--restore-255 --outvol out.mgz", "--fill-lat-vents 3 1 1 --outvol out.mgz", "--no-intensity-proc")] + [on("float", "first", "--restore-255 --fill-lat-vents 2 2 4"), on("fine", "first", "--fill-lat-vents 2 2 4"), less(on("a", "first", "--no-rip --fill-lat-vents 1 1 1"), "--seg")]),
    "start": ("the surface to begin with", [
        on("a", "first", m) for m in ("--smooth-after-rip", "--smooth-after-rip --nsmooth 0", "--blend-surf 0.3 a/surf/lh.white0", "--blend-surf 1.2 a/surf/lh.white0 --nsmooth 0", "--blend-surf x a/surf/lh.white0", "--blend-surf 0.3 none", "--blend-surf 0.3 few/surf/lh.orig")] + [
        on("b", "pial", "--smooth-after-rip --nsmooth 3"), on("b", "second", "--blend-surf 0.7 b/surf/lh.white0")]),
    "times": ("more than one positioning a scale", [on("a", "first", m) for m in ("--subiters 2", "--subiters 3 --n_averages 1", "--subiters 0", "--subiters x")] + [on("a", "pial", "--subiters 2")]),
    "named": ("which vertices stay, by regions", [
        *(on("named", w, m) for w in ("first", "second") for m in (f"--rip-midline {OUTS}", f"--aparc named/label/lh.aparc.annot --rip-midline --rip-bg --rip-bg-lof {OUTS}", "--rip-bg --rip-bg-no-annot", "--rip-wmsa --rip-lesion", "--rip-projection -1 3 0.25", "--rip-overlay named/surf/lh.overlay.mgz", "--rip-overlay named/surf/lh.overlay.mgz --rip-midline --rip-label named/label/lh.cortex.label")),
        on("named", "pial", f"--rip-midline {OUTS}"), on("named", "pial", "--rip-bg --rip-bg-lof --rip-lesion --rip-projection -3 0 0.7"), less(on("named", "pial", OUTS), "--rip-label"), less(on("named", "pial", OUTS), "--rip-label", "--aparc"), on("named", "first", "--rip-bg"), on("a", "first", "--rip-overlay a/label/lh.cortex.label"),
        on("a", "second", "--no-rip-midline --no-rip-freeze --no-rip-bg"), on("a", "second", "--no-rip"), on("a", "second", "--no-rip --rip-wmsa"), less(on("a", "second"), "--seg"), less(on("a", "second", "--no-rip"), "--seg"), less(on("a", "first", "--no-rip-midline --no-rip-freeze --rip-wmsa"), "--seg")]),
    "annotation": ("the regions in a volume or a GIFTI file, found by a short name, not there, of another surface, none at all", [
        *(on("named", w, f"--aparc named/label/lh.new.{e} --rip-midline --rip-bg {OUTS}") for w in ("first", "second") for e in ANNOTATIONS),
        *(on(h, "first", f"--aparc {f} --rip-midline") for h, f in (("a", "named/label/lh.new.mgz"), ("a", "named/label/lh.new.gii"), *(("named", x) for x in ("named/mri/wm.mgz", "named/surf/lh.overlay.mgz", "none.mgz", "none.gii", "new.mgz", "new.gii", "lh.new.gii", "new", "named/label/lh.new", "named/surf/lh.orig"))))]),
    "still": ("which vertices stay", [
        on("a", "first", m) for m in ("--no-rip", "--no-rip-midline", "--no-rip-freeze", "--no-rip-freeze --no-rip-midline", "--rip-bg --aparc a/label/lh.aparc.annot", "--rip-label a/label/lh.cortex.label --rip-midline")] + [
        less(on("a", "first"), "--seg"), less(on("a", "first", "--no-rip"), "--seg"), on("a", "second", "--no-rip-bg")]),
    "outputs": ("the volume, the flags, the local maxima, the targets", [
        on("a", "first", "--outvol out.mgz --local-max max.mgz --target lh.target"), on("a", "pial", "--outvol out.mgh --local-max max.mgh --target lh.target"), on("a", "first", "--outvol-only out.mgz"), on("a", "pial", "--outvol-only out.mgz"),
        less(on("a", "first", "--outvol out.mgz"), "--wm"), less(on("a", "first", "--outvol-only out.mgz"), "--wm"), less(on("float", "first"), "--wm")]),
    "formats": ("volumes in other formats, read and written, and one that cannot be written", [
        *(on("a", w).replace(f"{n}.mgz", f"{n}.{e}") for w in ("first", "pial") for n, some in (("brain.finalsurfs", ("mnc", "img", "gii")), ("wm", ("mnc", "img", "nrrd")), ("aseg.presurf", ("img", "gii"))) for e in some),
        *(on("a", w, f"--outvol out.{e} --ripflag-out rip.{e} --local-max max.{e}") for w in ("first", "pial") for e in ("mnc", "nii.gz", "img", "gii")),
        *(on("a", w, f"--{o} {f}") for w in ("first", "pial") for o in ("outvol", "outvol-only") for f in ("no/out.mgz", "out.nrrd", "out.gdf", "out.BRIK", "out.cor")), on("a", "first", "--ripflag-out rip.nrrd --local-max no/max.mgz")]),
    "folder": ("the subjects' folder, which some steps ask for", [bare(on("a", w, m)) for w, m in (("first", ""), ("first", "--no-rip-midline"), ("first", "--aparc a/label/lh.aparc.annot"), ("second", ""), ("pial", ""))]
        + [less(bare(on("a", "pial")), "--pin-medial-wall"), less(bare(on("a", "pial")), "--pin-medial-wall", "--rip-label")]),
    "targets": ("the targets looked for otherwise", [
        *(on(h, "first", m) for h in ("a", "small") for m in ("--first-peak-d1", "--first-peak-d2", "--first-peak-d1 --first-peak-d2 --local-max max.mgz --target lh.target")), on("b", "first", "--first-peak-d1 --first-peak-d2"),
        *(on(h, "pial", m) for h in ("a", "small", "b") for m in ("--first-peak-d1", "--first-peak-d2")), on("b", "second", "--first-peak-d2 --stopmask b/mri/wm.mgz"),
        *(on("b", w, f"--stopmask b/mri/{m}.mgz") for w in ("first", "pial") for m in ("wm", "stop")), on("a", "first", "--stopmask none.mgz"), on("b", "first", "--neg-sign"), on("b", "pial", "--neg-sign"),
        *(on("b", w, "--alt-border-low b/label/lh.cortex.label 0.4") for w in ("first", "pial")), on("a", "first", "--alt-border-low none.label 0.5"), on("a", "first", "--alt-border-low a/label/lh.cortex.label x"), on("a", "first", "--alt-border-low a/label/lh.cortex.label 1.3 --first-peak-d1")]),
    "forces": ("springs of other kinds, and hinges between faces", [
        on("a", "first", "--spring 0.4"), on("b", "first", "--spring 1.7"), on("b", "pial", "--spring 0.3 --tspring 0.2"), on("a", "second", "--spring 0.6 --hinge 50"),
        *(on("a", "first", m) for m in ("--spring_nzr 200", "--hinge 100", "--spring_nzr 200 --hinge 100 --n_averages 1")), on("crushed", "first", "--spring_nzr 100 --hinge 100 --n_averages 1"), on("b", "second", "--hinge 1000 --spring_nzr 500"), on("b", "second", "--smooth-after-rip --nsmooth 2 --spring_nzr 100 --n_averages 1"), on("a", "pial", "--hinge 50 --n_averages 2"), on("a", "pial", "--spring 0 --spring_nzr -1 --hinge -2")]),
    "fit": ("a surface moved by its edges' forces alone", [
        *(f"--fit {h}/surf/lh.orig {h}/mri/brain.finalsurfs.mgz {h}/surf/lh.white0 {w} lh.out" for h, w in (("a", "0.5 100 200 5 2"), ("a", "0 100 0 5 1"), ("a", "0 0 0 0 0"), ("a", "0.3 0 0 0 1"), ("b", "0.2 1000 500 2 1"), ("a", "0 0 300 0 1"), ("a", "x y z 5 1"), ("a", "0.5 0 0 0 x"))),
        "--threads 2 --fit a b c d e f g h", "--fit none a/mri/wm.mgz x 0 0 0 0 1 lh.out", "--fit a/surf/lh.orig none.mgz x 0 0 0 0 0 lh.out", "--fit a/surf/lh.orig none.mgz x 0 1 0 0 1 lh.out", "--fit a/surf/lh.orig a/mri/wm.mgz x 0.1 1 0 0 1 no/lh.out"]),
    "contrast": ("the pial surface on a T2 or a FLAIR volume", [
        on("small", "pial", "--mmvol small/mri/T2.mgz T2 --intensity 0.2"), on("two", "pial", "--mmvol two/mri/T2.mgz T2 --intensity 0.3 --location 0"), *(on("small", "pial", f"--mmvol small/mri/T2.mgz T2 --{w} x") for w in ("location", "repulse", "surf-repulse")),
        *(on(h, "pial", f"--mmvol {h}/mri/{v}.mgz {v} --target lh.target") for h in ("small", "two") for v in ("T2",)), on("small", "pial", "--mmvol small/mri/T2.mgz t2 --mm_min_inside 90 --mm_max_inside 250 --mm_min_outside 140 --mm_max_outside 290 --outvol out.mgz"),
        on("small", "pial", "--nspring 0.7 --mmvol small/mri/T2.mgz T2 --curv 0.9 --n_averages 3 --repulse 0.5 --surf-repulse 2 --location 0.3"), less(on("small", "pial", "--mmvol small/mri/T2.mgz T2"), "--rip-label"), on("small", "pial", "--location 0.3"), on("small", "first", "--location 0.2 --intensity 0"),
        on("small", "first", "--mmvol small/mri/T2.mgz T2"), on("small", "pial", "--mmvol none.mgz T2"), "--mmvol x T3", "--mmvol x", less(on("small", "pial", "--mmvol small/mri/T2.mgz T2"), "--wm")]),
    "ends": ("the search on a second volume past the volumes' ends", [
        on(h, "pial", f"--mmvol {h}/mri/{k}.mgz {k} {m} --target lh.target".replace("  ", " ")) for h in ("end", "ends") for k in ("T2", "FLAIR") for m in ("", "--mm_min_inside 60 --mm_max_inside 280 --mm_min_outside 0 --mm_max_outside 290", "--n_averages 2 --location 0.9", "--intensity 0.2")
        # (these two ask past the last voxel of all: FreeSurfer's memory)
        if (h, k, m[:14]) not in (("ends", "T2", "--mm_min_insid"), ("ends", "T2", "--intensity 0."))]),
    "subject": ("a subject's files by their names (--s), and the statistics made from them", [
        *(f"SUBJECTS_DIR=. --s a lh {names} out {m}" for names, m in (
            ("orig", "--white"), ("orig", "--white --adgws-out x.dat"), ("orig", "--white --white_border_hi 90 --white_border_low 70 --adgws-out x.dat"), ("orig", "--white --white_border_low_factor 0.8"), ("orig", "--white --nsmooth 3"), ("orig", "--white --nsmooth 3 --smooth-after-rip"),
            ("white0", "--white --nsmooth 3 --use-aparc"), ("white.preaparc", "--white"), ("white", "--pial --repulse-surf a/surf/lh.white0"), ("pial.T1", "--white --aparc a/label/lh.aparc.annot --rip-label a/label/lh.cortex.label"), ("orig", "--white --wm a/mri/aseg.presurf.mgz --invol a/mri/wm.mgz --seg none"),
            ("orig", "--white --no-seg --no-intensity-proc"), ("orig", "--white --rh"), ("orig", "--white --adgws-in a/surf/autodet.gw.stats.lh.dat"), ("orig", "--white --segvolname none"), ("orig", "--white --involname none"), ("orig", "--white --involname wm.mgz --segvolname aseg.presurf"),
            *(("white0", f"--white --rip-surf a/surf/lh.white0 --rip-bg{m}") for m in ("", " --use-aparc", " --aparc nothere", " --aparc a/label/lh.aparc.annot")), ("white", "--white --rip-surf a/surf/lh.white0 --rip-bg"), ("orig", "--white --checkopts"), ("orig", ""), ("white0", "--pial"), ("orig", "--white --i x"), ("orig", "--white --o x"), ("none", "--white"))),
        "SUBJECTS_DIR=. --s a lh orig none/out --white", "SUBJECTS_DIR=. --s a rh orig out --white", "SUBJECTS_DIR=. --s a xh orig out --white", "SUBJECTS_DIR=. --s nobody lh orig out --white", "--s a lh orig out --white", "SUBJECTS_DIR=. --s a lh orig", "SUBJECTS_DIR=. --s oblique lh orig out --white", "SUBJECTS_DIR=. --s float lh orig out --white", "SUBJECTS_DIR=. --s coarse lh orig out --white",
        less(on("a", "first"), "--adgws-in"), less(on("a", "first", "--no-rip"), "--adgws-in", "--lh")]),
    "points": ("points the surface shall pass through (--tps)", [
        *(on(h, "first", f"--tps 0.5 {h}/{f}.json {w} {' '.join(f'--tps-{k} x.{e}' for k, e in (('targetpointset', 'json'), ('vertexpointset', 'v.json'), ('mask', 'mgz'), ('patch', 'patch'), *((('vector', 'trk'),) if f == 'scanner_ras' else ())))}")
            for h, f, w in (("a", "tkreg", "1 0 0 0 0 0"), ("a", "scanner_ras", "2 1 1 30 1 0.2"), ("coarse", "scanner_ras", "2 0 0 0 0 0"), ("oblique", "scanner_ras", "3 1 0 0 0 0"), ("a", "tkreg", "3 1 1 60 0 0"))),
        on("a", "pial", "--tps 0.3 a/tkreg.json 2 1 0 0 1 0.5 --tps-targetpointset x.json"), on("named", "second", "--tps 2 named/tkreg.json 2 1 0 0 0 0"), on("a", "first", "--tps x a/tkreg.json y z q r s t --tps-targetpointset x.json"), on("a", "first", "--tps 0 a/tkreg.json 2 0 0 0 0 0 --tps-targetpointset x.json --tps-mask x.mgz"),
        on("a", "first", "--tps 0.5 a/tkreg.json 2 0 0 0 0 0 --tps-vector x.trk"), on("a", "first", "--tps -1 a/tkreg.json 2 0 0 0 0 0"), on("a", "first", "--tps 0.5 a/tkreg.json 0 0 0 0 0 0"), *(on("a", "first", f"--tps 0.5 {f} 2 0 0 0 0 0") for f in ("bad/none.json", "bad/number.json", "bad/text.json", "bad/list.json", "bad/half.json", "none.json")),
        "SUBJECTS_DIR=. --threads 1 --s still lh orig out --white --nsmooth 5 --tspring 1.262 --blend-surf 0.670 still/surf/lh.white0 --rip-midline --no-intensity-proc --alt-border-low still/label/lh.cortex.label 0.944 --mm-weights --tps 0.276 still/tkreg.json 4 0 0 45.291 1 0.360 --tps-targetpointset x.json",
        on("a", "first", "--tps-targetpointset x.json"), "--tps 1 2 3", on("a", "first", "--tps 0.4 a/tkreg.json 2 0 0 0 0 0 --tps-mask no/x.mgz --location 0.2")]),
    "refine": ("the pial surface on several volumes (--mm-refine), and a second volume's weights without one", [
        *(on(h, "pial", f"--mm-refine {m} --target lh.target") for h in ("two", "small") for m in (f"2 T1 {h}/mri/brain.finalsurfs.mgz T2 {h}/mri/T2.mgz", f"1 FLAIR {h}/mri/FLAIR.mgz", f"1 t2 {h}/mri/T2.mgz --mm-min-p-grey 5", f"1 t1 {h}/mri/brain.finalsurfs.mgz", f"3 T1 {h}/mri/brain.finalsurfs.mgz T2 {h}/mri/T2.mgz FLAIR {h}/mri/FLAIR.mgz --mm-min-p-grey 40")),
        *(on(h, "pial", f"--blend-surf -3 {h}/surf/lh.orig --mm-refine {m} --target lh.target") for h, m in (("edge", "1 T1 edge/mri/brain.finalsurfs.mgz"), *((h, f"2 T1 {h}/mri/brain.finalsurfs.mgz T2 {h}/mri/T2.mgz") for h in ("two", "small")))),
        on("two", "pial", "--mm-refine 1 T2 none.mgz"), on("two", "pial", "--mm-refine 1 T3 two/mri/T2.mgz"), on("two", "pial", "--mm-refine 2 T2 two/mri/T2.mgz"), on("two", "pial", "--mm-refine x T2 two/mri/T2.mgz"), on("two", "pial", "--mm-refine 0"), less(on("two", "pial", "--mm-refine 1 T2 two/mri/T2.mgz"), "--rip-label"),
        on("two", "pial", "--mm-refine 1 T2 two/mri/T2.mgz --mmvol two/mri/T2.mgz T2"), on("two", "first", "--mm-refine 1 T2 two/mri/T2.mgz"), on("two", "pial", "--mm-weights"), on("a", "first", "--mm-weights"), on("a", "second", "--mm-weights --n_averages 3 --nspring 0.6")]),
    "elsewhere": ("targets from elsewhere, large triangles, the longest way to a place", [
        *(on(h, w, "--cbv-zero") for h, w in (("a", "pial"), ("a", "first"), ("b", "second"), ("coarse", "first"))), on("a", "first", "--cbv-zero --no-cbv-zero"), on("a", "first", "--cbv-zero --outvol out.mgz"), *(on("beyond", "first", f"--curv 0.930 --cbv-zero{m}") for m in ("", " --rip-projection 2 2 1")), on("two", "pial", "--shrink 0.5 --mm-refine 1 T2 two/mri/T2.mgz"), *(on(h, "pial", f"--cover-seg {h}/mri/aseg.presurf.mgz") for h in ("a", "b", "coarse")), on("a", "first", "--cover-seg a/mri/aseg.presurf.mgz"),
        on("b", "pial", "--cover_seg b/mri/aseg.presurf.mgz --rip-midline --pial_border_hi 20 --pial_border_low -20 --pial_inside_hi 30 --pial_outside_low -10 --pial_outside_hi 40"), on("a", "first", "--cover-seg none.mgz"),
        *(on(h, w, f"--shrink {z}") for h, w, z in (("a", "first", 0.5), ("a", "pial", 0.4), ("b", "first", 1.2), ("crushed", "first", 0.3), ("b", "second", 9), ("a", "first", "x"), ("a", "first", -2))), on("a", "first", "--shrink 0.2 --n_averages 1"),
        *(on("a", "first", f"--location-mov-len {v} --location 0.3") for v in (0.1, 0.25, "x")), *(on("a", "first", f"--{o}") for o in ("location-mov-len", "shrink", "mm-min-p-grey", "n_averages", "subiters", "mm-refine"))]),
    "maps": ("the curvature, areas and thickness of finished surfaces", [
        "--curv-map a/surf/lh.orig 2 3 lh.map", "--curv-map b/surf/lh.orig 1 0 lh.map", "--curv-map b/surf/lh.orig 3 1 lh.map", "--area-map b/surf/lh.orig lh.map", "--thickness b/surf/lh.orig b/surf/lh.white0 20 5 lh.map", "--thickness b/surf/lh.orig b/surf/lh.white0 2 0.6 lh.map",
        "--curv-map a/surf/lh.orig 2 3", "--area-map a/surf/lh.orig", "--thickness a/surf/lh.orig a/surf/lh.white0 20 5", "--curv-map none 2 3 lh.map", "--area-map none lh.map", "--thickness a/surf/lh.orig none 20 5 lh.map", "--area-map a/surf/lh.orig no/lh.map", "--threads 2 --curv-map a/surf/lh.orig 2 10 lh.map --zzz"]),
    "files": ("names, and what cannot be read or written", [
        on("a", "first").replace("a/surf/lh.orig", f) for f in ("none", "bad/text", "bad")] + [
        on("a", "first").replace("a/mri/brain.finalsurfs.mgz", "none.mgz"), on("a", "first").replace("a/mri/wm.mgz", "none.mgz"), on("a", "first").replace("a/mri/aseg.presurf.mgz", "none.mgz"), on("a", "second").replace("a/label/lh.cortex.label", "none.label"),
        *(on("a", "second").replace("a/label/lh.aparc.annot", f) for f in ("none.annot", "./none.annot", "aparc", "aparc.annot", "lh.aparc.annot", "a/label/lh.aparc", "none.gii", "few/label/lh.aparc.annot", "bad/text")), on("a", "second").replace("--rip-surf a/surf/lh.white0", "--rip-surf none"), on("a", "pial").replace("--repulse-surf a/surf/lh.white0", "--repulse-surf none"), on("a", "first").replace("lh.out", "no/lh.out"), on("a", "first").replace("lh.out", "bad"),
        on("a", "first").replace("a/surf/autodet.gw.stats.lh.dat", "bad/short.dat"), on("a", "first").replace("a/surf/autodet.gw.stats.lh.dat", "bad/words.dat")]),
}  # fmt: skip
#: Seeded heads of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (12, 1), "standard": (150, 2)}


#: What may stand in a drawn line, each with its chance: `{low:high}` is a number drawn between the two, a whole one when both are.
CHOICES: tuple[tuple[str, float], ...] = (
    *((f"--{name} {{{low}:{high}}}", 0.1) for name, low, high in (("intensity", 0.02, 0.6), ("tspring", 0.0, 1.4), ("nspring", 0.0, 1.4), ("curv", 0.0, 2.0), ("max-cbv-dist", 0.5, 9.0), ("repulse", 0.0, 8.0), ("surf-repulse", 0.0, 8.0))),
    ("--n_averages {0:14}", 0.12), ("--nsmooth {0:6}", 0.1), ("--subiters 2", 0.04), ("--smooth-after-rip", 0.06), ("--blend-surf {0.0:1.2} r/surf/lh.white0", 0.05),
    ("--no-rip", 0.03), ("--no-rip-midline", 0.05), ("--no-rip-freeze", 0.05), ("--no-rip-bg", 0.05), ("--rip-midline", 0.12), ("--rip-bg --aparc r/label/lh.aparc.annot", 0.06), ("--rip-bg --rip-bg-no-annot", 0.05), ("--rip-bg-lof", 0.05),
    ("--rip-wmsa", 0.05), ("--rip-lesion", 0.05), ("--rip-projection -{0.0:3.0} {0.0:3.0} 0.5", 0.05), ("--rip-label r/label/lh.cortex.label", 0.05), ("--rip-surf r/surf/lh.white0", 0.05), ("--rip-overlay r/surf/lh.overlay.mgz", 0.15),
    ("--no-intensity-proc", 0.04), ("--restore-255", 0.06), ("--fill-lat-vents {1:4} {1:3} {1:4}", 0.05), ("--stopmask r/mri/stop.mgz", 0.06), ("--alt-border-low r/label/lh.cortex.label {0.3:1.3}", 0.05), ("--neg-sign", 0.03),
    ("--first-peak-d1", 0.06), ("--first-peak-d2", 0.06), ("--hinge {0.0:200.0}", 0.05), ("--spring_nzr {0.0:200.0}", 0.05), ("--location {0.0:0.5}", 0.04), ("--spring {0.0:1.3}", 0.05), ("--location-mov-len {0.02:0.6}", 0.02),
    ("--cbv-zero", 0.02), ("--cover-seg r/mri/aseg.presurf.mgz", 0.02), ("--shrink {0.1:2.0}", 0.04), ("--mm-weights", 0.03), ("--tps {0.05:1.5} r/tkreg.json {1:4} {0:1} {0:1} {15.0:80.0} {0:1} {0.05:1.0} --tps-targetpointset x.json --tps-vertexpointset v.json --tps-mask x.mgz --tps-patch x.patch", 0.04), ("--tps 0.5 r/scanner_ras.json {1:3} 1 0 0 0 0 --tps-vector x.trk", 0.03),
    *((f"--{name} {{{low}:{high}}}", 0.02) for name, low, high in (("white_border_hi", 95.0, 125.0), ("white_border_low", 50.0, 80.0), ("white_outside_low", 40.0, 60.0), ("white_inside_hi", 105.0, 125.0), ("white_outside_hi", 90.0, 120.0), ("pial_border_hi", 45.0, 65.0), ("pial_border_low", 15.0, 40.0), ("pial_outside_low", 5.0, 20.0), ("pial_inside_hi", 80.0, 110.0), ("pial_outside_hi", 35.0, 60.0), ("white_border_low_factor", 0.5, 1.3))),
    ("--ripflag-out rip.mgz", 0.3), ("--local-max max.mgz", 0.3), ("--target lh.target", 0.3), ("--outvol out.mgz", 0.15), ("--adgws-out out.dat", 0.05),
)  # fmt: skip


def spelled(choice: str, number: Callable[[float, float, bool], float]) -> str:
    """A choice with its numbers drawn: ``number(low, high, whole)``."""

    def one(m: re.Match) -> str:
        whole = "." not in m.group(0)
        n = number(float(m.group(1)), float(m.group(2)), whole)
        return str(int(n)) if whole else f"{n:.3f}"

    return re.sub(r"\{([\d.]+):([\d.]+)\}", one, choice)


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head in the folder, and a line that places one of its surfaces."""
    shutil.rmtree(where / "r", ignore_errors=True)
    how = {"size": int(rng.choice([28, 32, 40])), "steps": int(rng.choice([2, 3, 4, 5], p=[0.15, 0.5, 0.2, 0.15])), "noise": float(rng.choice([0.05, 0.15, 0.4, 0.8])), "folds": float(rng.uniform(0, 0.22)),
           "voxel": float(rng.choice([0.7, 0.8, 1.0, 1.3], p=[0.1, 0.1, 0.7, 0.1])), "kind": [np.uint8, np.int16, np.float32][rng.choice(3, p=[0.8, 0.1, 0.1])], "crush": bool(rng.random() < 0.25), "regions": bool(rng.random() < 0.3)}  # fmt: skip
    if rng.random() < 0.2:
        how["axes"] = OBLIQUE
    if how["steps"] == 5:
        # (FreeSurfer needs a minute for so dense a surface on a larger head)
        how["size"] = 28
    second = bool(rng.random() < 0.12)
    if second:
        how |= {"size": 32, "steps": 3, "second": True}
    make(where / "r", seed=int(rng.integers(1 << 30)), **how)
    way = "pial" if second else str(rng.choice(list(WAYS), p=CHANCES))
    more = [
        spelled(
            c,
            lambda low, high, whole: (
                rng.integers(low, high + 1) if whole else rng.uniform(low, high)
            ),
        )
        for c, chance in CHOICES
        if rng.random() < chance and (how["regions"] or "overlay" not in c)
    ]
    if second:
        lines, chances = zip(*SEVERAL, strict=True)
        more.append(str(rng.choice(lines, p=chances)))
    return on("r", way, " ".join(more))


# ---------------------------------------------------------------- recon-all's calls

#: The options that name a file the program writes.
WRITES = ("--o", "--outvol")


def logged(head: Path) -> list[tuple[list[str], str]]:
    """recon-all's calls of the program on a head, and what its log holds of each."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    found: dict[tuple[str, ...], str] = {}
    for m in re.finditer(rf"\n{PROGRAM} ([^\n]*)\n", log):
        # (the program says its own call again: the first of the two is recon-all's)
        if not m.group(1).startswith("--"):
            continue
        end = log.find("\n@#@FSTIME", m.end())
        found.setdefault(tuple(m.group(1).split()), log[m.end() : end + 1])
    return [(list(call), said) for call, said in found.items()]


def outputs(argv: list[str]) -> list[str]:
    """The files a call writes."""
    if argv[0] in ("--curv-map", "--area-map", "--thickness"):
        return argv[-1:]
    return [b for a, b in itertools.pairwise(argv) if a in WRITES]


def unsigned(b: bytes) -> bytes:
    """A file's content without a surface's line on who made it, and when."""
    return re.sub(rb"\A(\xff\xff\xfecreated by ).*", rb"\1*", undated(b))


def said(text: str, head: Path) -> tuple[list[str], list[str]]:
    """The lines of standard output and of standard error (a log holds both), without what is the run's own."""
    lines = mask(text.replace(os.fspath(head), "<head>")).split("\n")
    lines = [
        x.rstrip()
        for x in lines
        if not x.startswith(("larmorx: upstream defect", "setenv SUBJECTS_DIR", "cd "))
    ]
    late = [x for x in lines if x.endswith("more than 2 sigmas from mean.")]
    return [x for x in lines if x not in late], late


def run_head(head: Path, count: int, checks: CheckList) -> None:
    """recon-all's own calls on a head: the files it kept, the lines of its log."""
    calls = logged(head)
    placed = [c for c in calls if c[0][0] not in ("--curv-map", "--area-map", "--thickness")]
    maps = [c for c in calls if c not in placed]
    for k, (argv, text) in enumerate([*placed[:count], *maps[: 2 * count]]):
        mode = ("reproduce", "fix")[k % 2] if count < len(placed) else "reproduce"
        made = outputs(argv)
        with folder(lambda where: None) as at:
            sub = at.where / head.name
            for d in ("mri", "surf", "label"):
                (sub / d).mkdir(parents=True)
            for w in argv:
                kept = head / "mri" / w
                if w not in made and kept.is_file():
                    shutil.copyfile(kept, sub / "mri" / w)
            env = {"SUBJECTS_DIR": os.fspath(at.where)}
            if host := re.search(r", host=(\S+), ", text):
                # (recon-all's shell sets the variable: the letters that the log has of it)
                env["HOST"] = host.group(1)
            (code, out, err), _ = larmorx(PROGRAM, argv, sub / "mri", env, mode)
            wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
            for f in made:
                mine, kept = sub / "mri" / f, head / "mri" / f
                if not mine.is_file():
                    wrong.append(f"{f} not written")
                elif not kept.is_file():
                    # (recon-all removes it)
                    continue
                elif unsigned(mine.read_bytes()) != unsigned(kept.read_bytes()):
                    wrong.append(f"{f} differs")
            theirs, mine_out, mine_err = said(text, head), said(out, sub), said(err, sub)
            if theirs[0] != mine_out[0]:
                first = next((p for p in zip(theirs[0], mine_out[0], strict=False) if p[0] != p[1]), "a count")  # fmt: skip
                wrong.append(f"lines: {first}")
            if theirs[1] != mine_err[1]:
                wrong.append("the lines of standard error")
        checks(f"{' '.join(argv[-3:]) if len(argv) < 8 else made[0]}, {mode}", not wrong, detail="; ".join(wrong)[:900])  # fmt: skip


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY, "kept": KEPT})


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
    # (a run is recorded at one thread and at four, with the same answer: the heads recorded at one are left out)
    heads = [
        h
        for h in recorded()
        if (h / "surf" / "lh.orig").is_file() and not h.parent.parent.name.endswith("-1thread")
    ]
    smoke = tier == "smoke"
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h), 2 if smoke else 99))
        for h in (heads[:1] if smoke else heads)
    ]  # fmt: skip


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_place_surface: the clean room",
        tool="larmorx freesurfer mris_place_surface (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_place_surface, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            (
                "exit status, standard output, standard error, the files written",
                "identical with `reproduce`",
            ),
            ("the default", "identical, or the spec's answer with the defect named"),
            (
                "recon-all's calls",
                "every coordinate, face and tag of the surfaces, every value of the maps and every line of the log",
            ),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/freesurfer-mris-place-surface.md`, `specs/mris_place_surface.md` and runs of FreeSurfer's program. "
        "Equality is the rule: one last digit of the input moves FreeSurfer's own pial surface by 0.14 mm on average, so nothing looser would show a wrong term.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(HEADS)} made heads (voxels of {min(h.get('voxel', 1.0) for h in HEADS.values()):g} to {max(h.get('voxel', 1.0) for h in HEADS.values()):g} mm, oblique volumes, volumes of whole and of real numbers, surfaces that cross themselves), "
            "seeded heads with seeded options, and recon-all's calls on the recorded heads: exit status, both streams and every file written.",
        ],
    )
