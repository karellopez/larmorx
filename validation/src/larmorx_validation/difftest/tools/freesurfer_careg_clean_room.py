# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_register``: the clean room (``crates/larmorx-fs-atlas``, ``src/careg``, written from
``specs/freesurfer-mri-ca-register.md``) against FreeSurfer 8.2.0's program, by the clean-room implementers
(FreeSurfer's programs are run, never opened).

A case is a head of 64 voxels a side on the small atlas of the program's own trial
(``validation/investigations/freesurfer-cleanroom-careg/small.py``), drawn: its noise, brightness, how it falls from
side to side, the spots in its white matter, where it lies, its type; now and then two images on an atlas of two, or a
head with large ventricles; and a command line of up to seven options with their values. Most take steps of a fixed
size, one in eight searched ones. FreeSurfer's morph is asked for byte for byte (since 2026-12-29); but with
`-bigventricles`, `-align` and `-LIKELIHOOD`, where a last place of single precision is still another in some node and
later steps multiply it, a case is judged on its lines' forms and on a distance.

Judged as the suite judges a small case (``small.differences``): with ``reproduce`` FreeSurfer's exit status, both
streams and every file; by default the same, or a defect named. FreeSurfer takes 2 to 20 seconds a run. Inputs are
written under ``TMPDIR``; no run is stored in the oracle-output cache.
"""

from __future__ import annotations

import shutil
import subprocess
import tempfile
from collections.abc import Iterator
from pathlib import Path

import numpy as np

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, deep, group, required

NAME = "freesurfer-mri-ca-register"
#: MGH's types.
KINDS = {"uint8": 0, "int32": 1, "float32": 3, "int16": 4}
#: How far the nodes may lie from FreeSurfer's on average (voxels) in the cases that hang on a last place (larmorx's own
#: runs lie as far apart when a last digit of the start changes).
FAR = 0.3
#: The options with which larmorx goes its quick way by default: recon-all's, and those that change no term.
RECON_ALL = {"-nobigventricles", "-bigventricles", "-smoothness", "-smooth", "-align-after", "-mask", "-levels", "-min_avgs",
             "-fixed", "-threads", "-t", "-a", "-l", "-x", "-n"}  # fmt: skip


def draw(d: gen.Draw) -> dict:
    kind = d.choice("head", ("one", "two", "ventricles"), (0.8, 0.12, 0.08))
    spec = {
        "kind": kind,
        "seed": d.seed(),
        "noise": d.choice("noise", (0, 1, 2, 4), (0.15, 0.45, 0.25, 0.15)),
        "gain": d.integer("gain", 80, 118),
        "fall": d.integer("fall", -15, 15),
        "spots": d.choice("spots", (0, 30, 80)),
        "larger": d.choice("larger ventricles", (0, 3, 5, 7)),
        "dtype": d.choice("dtype", tuple(KINDS), (0.6, 0.05, 0.25, 0.1)),
    }
    searched = d.chance("searched steps", 0.125)
    steps = d.integer("steps", 1, 6)
    schedule = [
        # (kept while a case is made smaller: without them the whole registration runs)
        required("-levels", "-levels", str(d.choice("levels", (1, 2, 3), (0.6, 0.3, 0.1)))),
        required("-N", "-N", str(steps)),
    ]
    if not searched:
        schedule.append(required("-FIXED", "-FIXED"))
    number = lambda name, *values: str(d.choice(name, values))  # noqa: E731
    pool = [
        group("-A", "-A", number("averages", 4, 16, 64, 256)),
        group("-S", "-S", number("sigma", 0, 1, 3)),
        group("-K", "-K", number("exp_k", 5, 10, 40)),
        group("-J", "-J", number("jacobian", 0, 0.5, 3)),
        group("-LL", "-LL", number("likelihood", 0, 0.1, 1)),
        group("-SMOOTHNESS", "-smoothness", number("smoothness", 0, 0.1, 1, 5)),
        group("-L_LABEL", "-LABEL", number("label", 0, 0.5, 2)),
        group("-DT", "-DT", number("dt", 0.01, 0.1, 0.3)),
        group("-M", "-M", number("momentum", 0, 0.5, 0.95)),
        group("-MAX_GRAD", "-MAX_GRAD", number("longest", 0.1, 0.6, 2)),
        group("-NEG", "-NEG", number("folds", 0, 1)),
        group("-B", "-B", number("blur", 0.5, 1)),
        group("-mask", "-mask", "m.mgh"),
        group("-GSMOOTH", "-GSMOOTH", number("atlas sigma", 2, 4)),
        group("-side", d.choice("side", ("-LH", "-RH"))),
        group("-NOCEREBELLUM", "-NOCEREBELLUM"),
        group("-USEVAR", "-USEVAR"),
        group("-REGULARIZE", "-REGULARIZE", number("regular variances", 0.1, 0.5)),
        group("-REGULARIZE_MEAN", "-REGULARIZE_MEAN", number("regular means", 0.2, 0.5)),
        group("-RENORM", "-RENORM", "r.txt"),
        group("-ri", "-ri", d.choice("intensities", ("i.txt", "j.txt"))),
        group("-WM", "-WM"),
        group("-TWM", "-TWM", "points.dat"),
        group("-MAP", "-MAP", number("map", 0.2, 0.5)),
        group("-DIST", "-DIST", number("distance", 0.5, 1)),
        group("-area", "-area", number("area", 0.5, 1)),
        group("-LIKELIHOOD", "-LIKELIHOOD", number("own likelihood", 0.2, 0.5)),
        group("-RELABEL", "-RELABEL", "1"),
        group("-RESET", "-RESET", "-RESET_AVGS", "64"),
        group("-scale_smoothness", "-scale_smoothness", number("scaled", 0, 1)),
        group("-uncompress", "-uncompress", *(["-rthresh", "0.7"] if d.chance("ratio", 0.5) else [])),
        group("way", d.choice("way", ("-align", "-align-after", "-align-after", "-cross-sequence", "-cross-sequence-new", "-RENORM_MAP"))),
        group("-no-re-init", "-no-re-init"),
        group("-secondpassrenorm", "-secondpassrenorm"),
        group("-write_gca", "-write_gca", "q.gca"),
        group("-MIN_AVGS", "-MIN_AVGS", number("last level", 1, 16, 64, 100)),
        group("-TOL", "-TOL", number("tolerance", 0.01, 0.2, 1)),
        group("-NSMALL", "-NSMALL", number("small steps", 2, 3)),
        group("-LABEL_DIST", "-LABEL_DIST", number("label distance", 3, 20)),
        group("-T2MASK", "-T2MASK", "h2.mgh", number("bright", 60, 100)),
        group("-EXAMPLE", "-EXAMPLE", "h.mgh", "seg.mgh"),
        group("-INSERT", "-INSERT", "17", "100", "20", "30", "30", "2"),
        group("-FLASH_PARMS", "-FLASH_PARMS", "fp.txt", "-TR", "20", "-TE", "3", "-ALPHA", "30"),
        group("-histo-norm", "-histo-norm"),
        group("-TL", "-TL", "a.gca"),
    ]  # fmt: skip
    share = 0.08
    options = [g for g in pool if d.chance(f"option {g['name']}", share)]
    if any(g["name"] == "-TL" for g in options):
        # (after `-TL`'s steps FreeSurfer moves the labels that `-histo-norm`'s list lacks by what memory held: FS-1354)
        options = [g for g in options if g["name"] != "-histo-norm"]
    start = d.choice("start", ("-T", "-X", "-L", "none"), (0.75, 0.1, 0.1, 0.05))
    start = {"-T": ["-T", "h.lta"], "-X": ["-X", "h.m3z"], "-L": ["-L", "h.m3z", "h.lta"], "none": []}[start]  # fmt: skip
    files = ["h.mgh", "a.gca", "o.m3z"]
    if kind == "two":
        options = [g for g in options if g["name"] not in ("-EXAMPLE", "-TL", "-FLASH_PARMS")]
        start, files = ["-T", "h.lta"], ["h.mgh", "h2.mgh", "two.gca", "o.m3z"]
    if kind == "ventricles":
        start, files = [], ["h.mgh", "w.gca", "o.m3z"]
        options = [g for g in options if g["name"] not in ("-RENORM", "-ri", "-mask", "-TWM", "way", "-uncompress", "-side", "-MIN_AVGS", "-T2MASK", "-EXAMPLE", "-FLASH_PARMS", "-histo-norm", "-TL")]  # fmt: skip
        options.append(group("-bigventricles", "-bigventricles", "-MIN_AVGS", number("last averages", 1024, 4096, 16384)))  # fmt: skip
    groups = [
        *schedule,
        group("-VF", "-VF", "v.txt"),
        *options,
        *([required("start", *start)] if start else []),
        required("files", *files),
    ]
    return {
        "groups": groups,
        "options": sorted(g["name"] for g in groups if g["name"] != "files"),
        "extra": {"head": spec},
    }


def _suite():
    from larmorx_validation.parity import freesurfer_mri_ca_register

    return freesurfer_mri_ca_register


def write_head(small, spec: dict, folder: Path) -> None:
    """The case's image or images over the made ones."""
    made = small.label_small
    rng = np.random.default_rng(spec["seed"])
    if spec["kind"] == "ventricles":
        labels = small.made.anatomy(64, float(spec["larger"]))
        v = np.vectorize(small.made.MEAN.get)(labels).astype(float)
        v = v * spec["gain"] / 100
    else:
        # (its own noise is the made head's)
        v, labels = made.head(spec["seed"], spec["gain"] / 100, spec["spots"])
    x = (np.arange(64) - 32)[:, None, None] / 32
    v = v * (1 + spec["fall"] / 100 * x) + rng.integers(-3, 4, size=(2, *v.shape)).sum(0) * spec["noise"] / 3  # fmt: skip
    v = np.where(labels == 0, 0, np.maximum(v, 0))
    kind = KINDS[spec["dtype"]]
    v = v if kind == 3 else np.clip(np.floor(v + 0.5), 0, 255)
    (folder / "h.mgh").write_bytes(made.volume_bytes(v, kind))
    if spec["kind"] == "two":
        w = np.where(labels == 0, 0, np.clip(np.floor(230 - 1.5 * v + rng.integers(-3, 4, size=v.shape)), 0, 255))  # fmt: skip
        (folder / "h2.mgh").write_bytes(made.volume_bytes(w, 0))


def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {"recipe": recipe, **kw}
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip


def forms(text: str) -> list[str]:
    """The lines' forms without what a searched step decides: its numbers, the lines of folds, undone steps and reliefs
    (FreeSurfer itself makes one to three reliefs more or fewer when `-K` changes in its seventh digit)."""
    import re

    keep = [s for s in text.splitlines() if s.strip() and not re.match(r"iter \d|after \d+ iter|rms increased|-+ unfolding| ?starting |ending |switching |  iter ", s)]  # fmt: skip
    return [re.sub(r"-?\d+(\.\d+)?(e[+-]?\d+)?", "#", s) for s in keep]


def apart(small, official: dict, got: dict, loose: bool) -> dict[str, str]:
    """What differs from FreeSurfer's run."""
    # (where both crash, only the lines that had left FreeSurfer's buffer are compared)
    if not loose or official["status"] == got["status"] == "139":
        return small.differences(official, got)
    off = {k: small.difference(k, official[k], got[k]) for k in ("status", "errors")}
    if forms(official["output"]) != forms(got["output"]):
        off["output"] = small.difference("output", official["output"], got["output"])
    for name in sorted({*official, *got} - {"status", "errors", "output", "v.txt", "q.gca"}):
        if name not in official or name not in got:
            off[name] = small.difference(name, official.get(name), got.get(name))
        elif name.endswith(".m3z") and (x := small.morph(official[name])) and (y := small.morph(got[name])):  # fmt: skip
            far = np.linalg.norm(x["pos"] - y["pos"], axis=-1).mean()
            if not far <= FAR:
                off[name] = f"nodes {far:.3g} voxel away on average"
    return {k: v for k, v in off.items() if v}


def _run(case, checks) -> None:
    from larmorx_validation.difftest import runner
    from larmorx_validation.parity import freesurfer_words
    from larmorx_validation.parity.harness import BOTH_ERROR, EXPECTED, Outcome

    suite = _suite()
    small = suite._options()
    recipe = case.payload["recipe"]
    words = arguments(recipe)
    # (what is not FreeSurfer's to the last bit yet: small.py's LAST; searched steps multiply such a place)
    given = {g["name"] for g in recipe["groups"]}
    loose = bool(given & {"-bigventricles", "-LIKELIHOOD"}) or "-align" in words
    quick = {w.lower() for w in words if w[0] == "-" and not w[1:2].isdigit()} <= RECON_ALL
    with tempfile.TemporaryDirectory(prefix="careg-") as tmp:
        folder = Path(tmp) / "s"

        def fresh() -> None:
            shutil.rmtree(folder, ignore_errors=True)
            small.inputs(folder, words)
            write_head(small, recipe["extra"]["head"], folder)

        # (one folder for the three runs: a morph names its input whole)
        fresh()
        env = small.compare.official_env(1, folder)
        freesurfer_words.refuse(words, env)
        done = subprocess.run([suite.TOOL, *words], env=env, cwd=folder, capture_output=True, text=True,
                              errors="surrogateescape", timeout=900, stdin=subprocess.DEVNULL)  # fmt: skip
        official = small.read(folder, words, done)
        corrected: list[str] = []
        for mode in ("reproduce", "fix"):
            fresh()
            code, out, err = suite.larmorx(words, folder, mode=mode)
            got = small.read(folder, words, subprocess.CompletedProcess([], code, out, err))
            # (by default recon-all's own options go the quick way, whose roundings are larmorx's)
            off = apart(small, official, got, loose or (mode == "fix" and quick))
            text = "; ".join(f"{k}: {v.strip()}" for k, v in off.items())[:600]
            notices = freesurfer_words.told(err)
            if mode == "reproduce":
                runner.note_defects(*notices)
                checks("reproduce: FreeSurfer's", not off, detail=text)
            elif off and notices:
                corrected = notices
            elif off:
                checks("fix, without a notice", False, detail=text)
    if any(not c.passed for c in checks.checks):
        return
    if corrected:
        raise Outcome(EXPECTED, f"corrected: {', '.join(corrected)}")
    if official["status"] != "0":
        last = (str(official["errors"]).splitlines() or ["no message"])[-1]
        raise Outcome(BOTH_ERROR, f"exit {official['status']}: {last[:200]}")


def shrink(recipe: dict) -> Iterator[dict]:
    """Without one option, then a simpler head."""
    for i, g in enumerate(recipe["groups"]):
        if g["optional"]:
            r = deep(recipe)
            del r["groups"][i]
            yield r
    head = recipe["extra"]["head"]
    for key, plain in (("noise", 0), ("fall", 0), ("spots", 0), ("gain", 100), ("dtype", "uint8")):
        if head[key] != plain:
            r = deep(recipe)
            r["extra"]["head"][key] = plain
            yield r


def _unavailable() -> str:
    suite = _suite()
    ask = getattr(suite, "available", None) or getattr(suite, "unavailable", None)
    return ask() if ask else ""


TOOL = Tool(
    name=NAME,
    title="mri_ca_register (clean room)",
    suite="freesurfer-mri-ca-register-clean-room",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: False,
    exact_checks=(),
    shrink=shrink,
    payload_fields=("tier", "expect", "reason", "silent_ok"),
    timeout=1800,
    weight=2.0,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0",
)
