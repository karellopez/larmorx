# SPDX-License-Identifier: Apache-2.0
"""``mris_ca_label``: the clean room (``crates/larmorx-fs-atlas``, ``src/cortex``, written from
``specs/mris_ca_label.md``) against FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's programs are
run, never opened).

A case is the open probe's small subject (``validation/investigations/freesurfer-mris-ca-label-probe/compare.py``) with a
surface atlas drawn for it (one to three inputs, three to nine regions, regions without a class or a prior, singular
covariances, few examples), the surface's bumps and the sulcal depth changed by the case's seed, and a command line of
up to six options with their values.

Judged as the suite judges a run (:mod:`larmorx_validation.parity.freesurfer_mris_ca_label`): with ``reproduce``
FreeSurfer's exit status, both streams and every file; by default the same, or a defect named. FreeSurfer takes about a
second a run. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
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

NAME = "freesurfer-mris-ca-label-clean-room"


def draw(d: gen.Draw) -> dict:
    spec = {
        "seed": d.seed(),
        "move": d.choice("move", (0, 0.2, 1.0), (0.3, 0.5, 0.2)),
        "noise": d.choice("noise", (0, 0.1, 0.5), (0.3, 0.5, 0.2)),
    }
    pool = [
        group("-l", "-l", "subj/label/lh.cortex.label"),
        group("-aseg", "-aseg", "subj/mri/aseg.presurf.mgz"),
        group("-novar", "-novar"),
        group("-minarea", "-minarea", str(d.choice("islands", (0, 0.02, 0.1, 0.3, 0.7, 1)))),
        group("-nbrs", "-nbrs", str(d.integer("hops", 1, 3))),
        group("-f", "-f", str(d.integer("filter", 0, 12))),
        group("-p", "-p", d.choice("shares", ("p.mgz", "p.nii.gz"))),
        group("-r", "-r", "given.annot"),
        group("-long", "-long"),
        group("-t", "-t", "names.txt"),
        group("-orig", "-orig", "sphere.reg"),
    ]
    options = [g for g in pool if d.chance(f"option {g['name']}", 0.3 if g["name"] in ("-l", "-aseg", "-p") else 0.12)]  # fmt: skip
    names = {g["name"] for g in options}
    if "-r" in names:  # (the two together are refused: FS-1693)
        options = [g for g in options if g["name"] != "-p"]
    out = d.choice(
        "output", ("out.annot", "./out.annot", "./out.annot.gii", "./out.mgz"), (0.4, 0.4, 0.1, 0.1)
    )
    groups = [
        *options,
        required("-seed", "-seed", str(d.integer("order", 1, 99999))),
        required("files", "subj", "lh", "lh.sphere.reg", "random.gcs", out),
    ]
    return {
        "groups": groups,
        "options": sorted(g["name"] for g in options),
        "extra": {"subject": spec},
    }


def _suite():
    from larmorx_validation.parity import freesurfer_mris_ca_label

    return freesurfer_mris_ca_label


def write_subject(spec: dict, folder: Path) -> None:
    """The case's atlas; its surface with the vertices moved, its sulcal depth with noise."""
    import nibabel as nib

    probe = _suite().heads().probe
    probe.random_atlas(probe.workspace(), folder / "random.gcs", spec["seed"])
    rng = np.random.default_rng([spec["seed"], 2])
    path = folder / "subj/surf/lh.smoothwm"
    data = path.read_bytes()
    at = data.index(b"\n\n") + 2
    n = int.from_bytes(data[at : at + 4])
    v = np.frombuffer(data[at + 8 : at + 8 + 12 * n], ">f4")
    v = v + rng.normal(0, 1, v.shape) * spec["move"]
    path.write_bytes(data[: at + 8] + v.astype(">f4").tobytes() + data[at + 8 + 12 * n :])
    path = folder / "subj/surf/lh.sulc"
    s = nib.freesurfer.read_morph_data(path)
    nib.freesurfer.write_morph_data(
        path, (s + rng.normal(0, 1, s.shape) * spec["noise"]).astype(np.float32)
    )


def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {"recipe": recipe, **kw}
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.difftest import runner
    from larmorx_validation.parity import freesurfer_words
    from larmorx_validation.parity.harness import BOTH_ERROR, EXPECTED, Outcome

    suite = _suite()
    recipe = case.payload["recipe"]
    words = [w.replace("names.txt", "@DIR@/names.txt") for w in arguments(recipe)]
    env = suite.heads().environment() | {"SUBJECTS_DIR": "."}
    freesurfer_words.refuse(words, env)
    with tempfile.TemporaryDirectory(prefix="cortex-") as tmp:
        root = Path(tmp)

        def fresh(side: str) -> tuple[Path, set[str], list[str]]:
            folder = root / side
            suite.small(folder, "small")
            write_subject(recipe["extra"]["subject"], folder)
            given = {str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file()}
            return folder, given, [w.replace("@DIR@", str(folder)) for w in words]

        theirs, given, argv = fresh("official")
        done = subprocess.run([suite.TOOL, *argv], env=env, cwd=theirs, capture_output=True, text=True,
                              errors="surrogateescape", timeout=600, stdin=subprocess.DEVNULL)  # fmt: skip
        corrected: list[str] = []
        for mode in ("reproduce", "fix"):
            mine, _, argv = fresh(mode)
            off, notes = suite.apart(done, suite.larmorx(argv, env, mine, mode, 1), (theirs, mine), given)  # fmt: skip
            if mode == "reproduce":
                runner.note_defects(*notes)
                checks("reproduce: FreeSurfer's", not off, detail="; ".join(off)[:600])
            elif off and notes:
                corrected = notes
            elif off:
                checks("fix, without a notice", False, detail="; ".join(off)[:600])
            elif set(notes) - {"FS-01", *case.payload.get("silent_ok", ())}:
                # (an island judged otherwise can still end with FreeSurfer's label, and its memory can hold a 0)
                corrected = notes if set(notes) <= {"FS-01", "FS-1685", "FS-340"} else corrected
                if not corrected:
                    checks("D13 fix pass", False, detail=f"{', '.join(notes)}: no values changed")
            shutil.rmtree(mine, ignore_errors=True)
    if any(not c.passed for c in checks.checks):
        return
    if corrected:
        raise Outcome(EXPECTED, f"corrected: {', '.join(corrected)}")
    if done.returncode != 0:
        last = (done.stderr.splitlines() or ["no message"])[-1]
        raise Outcome(BOTH_ERROR, f"exit {done.returncode}: {last[:200]}")


def shrink(recipe: dict) -> Iterator[dict]:
    """Without one option, then a plainer subject."""
    for i, g in enumerate(recipe["groups"]):
        if g["name"] not in ("files", "-seed"):
            r = deep(recipe)
            del r["groups"][i]
            yield r
    for key in ("move", "noise"):
        if recipe["extra"]["subject"][key]:
            r = deep(recipe)
            r["extra"]["subject"][key] = 0
            yield r


def _unavailable() -> str:
    return _suite().available()


TOOL = Tool(
    name=NAME,
    title="mris_ca_label (clean room)",
    suite="freesurfer-mris-ca-label-clean-room",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: False,
    exact_checks=(),
    shrink=shrink,
    payload_fields=("tier", "expect", "reason", "silent_ok"),
    timeout=600,
    weight=1.0,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0",
)
