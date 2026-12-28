# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_autodet_gwstats`` (the clean room of crate larmorx-fs-surfaces, written from
``specs/mris_autodet_gwstats.md``) with FreeSurfer 8.2.0's program, which is run, never opened.

Each line runs on the small heads of ``mris_place_surface``'s suite (:mod:`~larmorx_validation.parity.freesurfer_place_heads`);
recon-all's own calls run on copies of the recorded heads' files and are compared with the file and the lines it kept. Never
``--debug``: FreeSurfer's programs may print their licence file with their debug options.
"""

from __future__ import annotations

import itertools
import os
import re
import shutil
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available, larmorx
from larmorx_validation.parity.freesurfer_lines import Lines, folder
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_place import OBLIQUE, spelled
from larmorx_validation.parity.freesurfer_place_heads import converted, make
from larmorx_validation.parity.harness import SKIPPED, Case, CheckList, Outcome, Suite

SUITE = "freesurfer-gwstats"
PROGRAM = "mris_autodet_gwstats"
OWN = (
    (r"VmPeak +\d+", "VmPeak *"),
    (r"TimeStamp: [\d/:-]+-GMT", "TimeStamp: *"),
)
#: Samples beyond a histogram, and the value before its first bin.
MEMORY = ("FS-1600", "FS-22")


def mask(text: str) -> str:
    for pattern, name in OWN:
        text = re.sub(pattern, name, text)
    return text


SMALL = {"size": 32, "steps": 3}
HEADS: dict[str, dict] = {
    "a": SMALL,
    "crushed": {**SMALL, "crush": True, "noise": 0.4},
    "coarse": {**SMALL, "voxel": 1.5},
    "oblique": {**SMALL, "axes": OBLIQUE, "voxel": 0.9},
    "float": {**SMALL, "kind": np.float32},
    "short": {**SMALL, "kind": np.int16},
}


#: The formats a volume comes in beside FreeSurfer's own.
FORMATS = ("mnc", "img", "nrrd", "nii.gz")


def fill(where: Path) -> None:
    for name, how in HEADS.items():
        make(where / name, seed=sum(name.encode()), **how)
    # another surface for the right side, volumes without a peak, with numbers that are none, without white matter
    shutil.copyfile(where / "a/surf/lh.white0", where / "a/surf/rh.orig")
    shutil.copyfile(where / "a/surf/lh.orig", where / "a/surf/orig")
    brain = nib.load(where / "float/mri/brain.finalsurfs.mgz")
    t1 = np.asarray(brain.dataobj).astype(np.float32)
    (where / "bad").mkdir()
    holes = t1.copy()
    holes[10:12, 10:12, 10:12] = np.nan
    for name, data in (
        ("zero", t1 * 0),
        ("nan", holes),
        ("dark", t1 / 3),
        ("low", t1 - 40),
        ("bright", t1 * 7),
    ):
        nib.save(nib.MGHImage(data, brain.affine), where / "bad" / f"{name}.mgz")
    (where / "bad" / "text").write_text("hello\n")
    converted(where / "a" / "mri", ("brain.finalsurfs", "wm"), FORMATS)


CALL = "--o out.dat --i {h}/mri/brain.finalsurfs.mgz --wm {h}/mri/wm.mgz --surf {h}/surf/lh.orig"


def on(head: str, more: str = "") -> str:
    return f"{CALL} {more}".replace("{h}", head).strip()


VOLUMES = "--o out.dat --i a/mri/brain.finalsurfs.mgz --wm a/mri/wm.mgz"
#: The limits an option sets.
BOUNDS = (
    "max_gray", "max_csf", "max_gray_at_csf_border", "min_gray_at_csf_border", "max_border_white", "min_border_white", "min_gray_at_white_border",
)  # fmt: skip

LINES: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the help, versions, unknown options, missing values, the checks in their order", [
        "", "--help", "--HELP", "--version", "--Version", "--all-info", "--version --o x", "-o x", "--zzz", "zzz", "-seg-wlo 3", "--o", "--surfs a", "--min_border_white", "--threads", "--sd", "--sd /nowhere", "--checkopts", "--o x --checkopts",
        "--o x --i a", "--o x --i a --wm b", "--o x --i a --wm b --lh-surf c --surf d", "--o x --i a --wm b --rh-surf c --surf d", "--o x --s a --surf d", "--o x --i a --wm b --surf c --checkopts", "--o x --i a --wm b --surf c --checkopts --nocheckopts --zzz"]),
    "calls": ("recon-all's call on every kind of head, one surface or two", [
        *(on(h) for h in HEADS), f"{VOLUMES} --surf a/surf/orig", f"{VOLUMES} --surf a/surf/rh.orig", f"{VOLUMES} --surfs a/surf/lh.orig a/surf/rh.orig", f"{VOLUMES} --lh-surf a/surf/lh.orig", f"{VOLUMES} --rh-surf a/surf/rh.orig", on("a", "--threads 3"), on("a", "--NTHREADS abc"),
        "--o out.dat --sd . --s a", "SUBJECTS_DIR=. --o out.dat --s a --i float/mri/brain.finalsurfs.mgz --rh-surf crushed/surf/lh.orig", "--o out.dat --s a", "SUBJECTS_DIR=. --o out.dat --s nobody"]),
    "formats": ("volumes in other formats", [*(on("a").replace("brain.finalsurfs.mgz", f"brain.finalsurfs.{e}") for e in FORMATS), *(on("a").replace("wm.mgz", f"wm.{e}") for e in FORMATS)]),
    "limits": ("limits given, sensible or not", [
        on("a", m) for m in ("-wlo 75 --max_csf 50 -ghi 88.5", "--min_border_white 80.5 --max_border_white 1e1", "--min_gray_at_white_border 90x --max_gray abc", "--max_gray_at_csf_border -3 --min_gray_at_csf_border 30", "-wlo -3 -ghi 2 --max_csf 1", "--max_gray inf", "--max_gray 90 --max_gray 80")]),
    "endless": ("limits without end, or that are no numbers", [
        *(on("a", f"--{a} {x}") for a in BOUNDS for x in ("inf", "-inf", "nan", "-nan")), *(on("a", f"--{a} {x} --{b} {y}") for a, b in itertools.combinations(BOUNDS[:5], 2) for x, y in (("inf", "-inf"), ("nan", "-nan"), ("-nan", "nan"), ("inf", "nan")))]),
    "volumes": ("volumes and files that are not what they should be", [
        *(on("float").replace("float/mri/brain.finalsurfs.mgz", f"bad/{f}.mgz") for f in ("zero", "nan", "dark", "low", "bright")), on("a").replace("a/mri/wm.mgz", "a/mri/aseg.presurf.mgz"),
        *(on("a").replace(f, "none.mgz") for f in ("a/mri/brain.finalsurfs.mgz", "a/mri/wm.mgz")), on("a").replace("a/surf/lh.orig", "none"), on("a").replace("a/surf/lh.orig", "bad/text"), f"{VOLUMES} --surfs a/surf/lh.orig none", on("a").replace("out.dat", "no/out.dat")]),
}  # fmt: skip

#: Seeded heads of each tier, each with one line: their count and seed.
RANDOM = {"smoke": (8, 1), "standard": (150, 2)}
#: The calls, and what may stand beside them, each with its chance.
WAYS = {
    "one": "--o out.dat --i r/mri/brain.finalsurfs.mgz --wm r/mri/wm.mgz --surf r/surf/lh.orig",
    "two": "--o out.dat --i r/mri/brain.finalsurfs.mgz --wm r/mri/wm.mgz --surfs r/surf/lh.orig r/surf/lh.white0",
    "right": "--o out.dat --i r/mri/brain.finalsurfs.mgz --wm r/mri/wm.mgz --rh-surf r/surf/lh.white0",
    "subject": "SUBJECTS_DIR=. --o out.dat --s r --rh-surf r/surf/lh.white0",
}
CHOICES: tuple[tuple[str, float], ...] = (
    *((f"{name} {{{low}:{high}}}", 0.12) for name, low, high in (("-wlo", 10.0, 110.0), ("--max_border_white", 15.0, 130.0), ("--min_gray_at_white_border", 5.0, 90.0), ("-ghi", 10.0, 110.0), ("--max_gray_at_csf_border", 5.0, 90.0), ("--min_gray_at_csf_border", 2.0, 60.0), ("--max_csf", 2.0, 60.0))),
    ("--threads {1:3}", 0.1),
)  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    """A head in the folder, and a line that looks at one of its surfaces or at two."""
    shutil.rmtree(where / "r", ignore_errors=True)
    how = {"size": int(rng.choice([28, 32, 40])), "steps": int(rng.choice([1, 2, 3, 4])), "noise": float(rng.choice([0.0, 0.15, 0.8])), "folds": float(rng.uniform(0, 0.22)),
           "voxel": float(rng.choice([0.7, 1.0, 1.6])), "kind": [np.uint8, np.int16, np.float32][rng.choice(3)], "crush": bool(rng.random() < 0.25)}  # fmt: skip
    if rng.random() < 0.25:
        how["axes"] = OBLIQUE
    make(where / "r", seed=int(rng.integers(1 << 30)), **how)

    def number(low: float, high: float, whole: bool) -> float:
        return rng.integers(low, high + 1) if whole else rng.uniform(low, high)

    more = [spelled(c, number) for c, chance in CHOICES if rng.random() < chance]
    return " ".join([WAYS[str(rng.choice(list(WAYS)))], *more])


LINES_OF = Lines(PROGRAM, fill, LINES, RANDOM, draw, {"mask": mask, "memory": MEMORY})


def run_head(head: Path, checks: CheckList) -> None:
    """recon-all's own calls on a head: the file it kept, the lines of its log."""
    log = (head / "scripts" / "recon-all.log").read_text(encoding="utf-8", errors="replace")
    for side in ("lh", "rh"):
        argv = [
            "--o",
            f"../surf/autodet.gw.stats.{side}.dat",
            "--i",
            "brain.finalsurfs.mgz",
            "--wm",
            "wm.mgz",
            "--surf",
            f"../surf/{side}.orig.premesh",
        ]
        said = re.search(rf"\n{PROGRAM} {re.escape(' '.join(argv))} ?\n(8\.2\.0\n.*?done\n)", log, re.S)  # fmt: skip
        name = f"autodet.gw.stats.{side}.dat"
        for mode in ("reproduce", "fix"):
            with folder(lambda where: None) as at:
                sub = at.where / head.name
                for d in ("mri", "surf"):
                    (sub / d).mkdir(parents=True)
                for w in argv[3::2]:
                    shutil.copyfile(head / "mri" / w, sub / "mri" / w)
                env = {"SUBJECTS_DIR": os.fspath(at.where)}
                (code, out, err), _ = larmorx(PROGRAM, argv, sub / "mri", env, mode)
                wrong = [] if code == 0 else [f"status {code}: {err[-300:]}"]
                mine, kept = sub / "surf" / name, head / "surf" / name
                if not mine.is_file() or mine.read_bytes() != kept.read_bytes():
                    wrong.append(f"{name} differs")
                if not said:
                    wrong.append("the log holds no such call")
                else:
                    x, y = (
                        [
                            k.rstrip()
                            for k in mask(t).splitlines()
                            if not k.startswith(("cd ", "setenv "))
                        ]
                        for t in (said.group(1), out + err)
                    )
                    if sorted(x) != sorted(y):
                        wrong.append(f"lines: {sorted(set(x) ^ set(y))[:4]}")
            checks(f"{name}, {mode}", not wrong, detail="; ".join(wrong)[:900])


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] == "recorded":
        run_head(Path(case.payload[1]), checks)
    else:
        LINES_OF.run(case, checks)


def cases(tier: str) -> list[Case]:
    if available():
        return []
    heads = [
        h
        for h in recorded()
        if (h / "surf" / "lh.orig.premesh").is_file()
        and not h.parent.parent.name.endswith("-1thread")
    ]
    what = "recon-all's calls on a recorded head"
    return LINES_OF.cases(tier) + [
        Case(f"calls-{h.parent.parent.name}", "recorded", what, ("recorded", os.fspath(h)))
        for h in (heads[:1] if tier == "smoke" else heads)
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_autodet_gwstats: the clean room",
        tool="larmorx freesurfer mris_autodet_gwstats (the clean room, crates/larmorx-fs-surfaces)",
        reference="FreeSurfer 8.2.0's mris_autodet_gwstats, run beside larmorx in a folder made for the case; recon-all's own files and log",
        thresholds=[
            ("exit status, standard output, standard error, the file written", "identical with `reproduce`"),
            ("the default", "identical, or the spec's answer with the defect named"),
            ("recon-all's calls", "every byte of the file and every line of the log"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/mris_autodet_gwstats.md` and runs of FreeSurfer's program.",
        highlights=lambda results: [
            f"**Compared:** {sum(len(v) for _, v in LINES.values())} chosen lines on {len(HEADS)} made heads seeded heads with seeded limits, and recon-all's calls on the recorded heads: exit status, both streams and the file written.",
        ],
    )  # fmt: skip
