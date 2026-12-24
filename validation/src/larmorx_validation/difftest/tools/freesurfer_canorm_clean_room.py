# SPDX-License-Identifier: Apache-2.0
"""``mri_ca_normalize``: the clean room (``crates/larmorx-fs-atlas``, ``src/canorm``, written from
``specs/mri_ca_normalize.md``) against FreeSurfer 8.2.0's program, by the clean-room implementers (FreeSurfer's
programs are run, never opened).

A case is a head of 32 voxels a side on the open probe's small atlas
(``validation/investigations/freesurfer-mri-ca-normalize-probe/compare.py``), drawn: its noise, its brightness and how
it falls from side to side, parts of the white matter darker than the rest, vessels, its type, its place, now and then
an axis of odd extent; and a command line of up to five options with their values.

Judged as the suite judges a run (:mod:`larmorx_validation.parity.freesurfer_mri_ca_normalize`): with ``reproduce``
FreeSurfer's exit status, both streams and every file; by default the same, or a defect named. FreeSurfer takes less
than a second a run. Inputs are written under ``TMPDIR``; no run is stored in the oracle-output cache.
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

NAME = "freesurfer-mri-ca-normalize"
TYPES = ("uint8", "float32", "int16", "uint16")


def draw(d: gen.Draw) -> dict:
    spec = {
        "seed": d.seed(),
        "noise": d.choice("noise", (0, 1, 2, 4, 7), (0.2, 0.3, 0.25, 0.15, 0.1)),
        "gain": d.integer("gain", 80, 120),
        "fall": d.integer("fall", -15, 15),
        "shift": [d.integer(f"shift {a}", -2, 2) for a in "xyz"],
        "darker": d.integer("darker", 8, 20) if d.chance("dark parts", 0.3) else 0,
        "size": d.integer("size of a part", 4, 8),
        "vessels": d.chance("vessels", 0.4),
        "dtype": d.choice("dtype", TYPES, (0.5, 0.3, 0.1, 0.1)),
        "odd": [d.chance(f"odd {a}", 0.06) for a in "xyz"],
    }
    pool = [
        group("-n", "-n", str(d.integer("passes", 1, 4))),
        group("-prior", "-prior", str(d.choice("prior", (0.3, 0.5, 0.75, 0.9)))),
        group("-extra_norm", "-extra_norm", str(d.choice("wider", (-0.1, 0.1, 0.3)))),
        group("-sigma", "-sigma", str(d.choice("sigma", (1, 2.5, 6)))),
        group("-f", d.choice("file", ("-f", "-fonly")), "control.dat"),
        group("-novar", "-novar"),
        group("-side", d.choice("side", ("-lh", "-rh"))),
        group("-nocerebellum", "-nocerebellum"),
        group("-renorm", "-renorm", "renorm.txt"),
        group("-dilate", "-dilate", str(d.integer("dilations", 1, 3))),
        group("-noedit", "-noedit", str(d.integer("edits", 0, 1))),
        group("-aseg", "-aseg", d.choice("aseg", ("aseg.mgz", "aseg_float.mgz", "asegshort.mgz")), "0.5"),
        group("-seg", "-seg", d.choice("seg", ("aseg.mgz", "aseg_float.mgz", "asegshort.mgz"))),
        group("-long", "-long", "aseg.mgz"),
        group("-r", "-r", "ctrl_in.mgz"),
        group("-fsamples", "-fsamples", "fs.mgz"),
        group("-nsamples", "-nsamples", "ns.mgz"),
        group("-W", "-W"),
        group("-example", "-example", "in.mgz", "aseg.mgz"),
        group("-flash", "-flash", "tissue.txt"),
    ]  # fmt: skip
    options = [g for g in pool if d.chance(f"option {g['name']}", 0.12)]
    groups = [
        *options,
        group("-c", "-c", "c.mgz"),
        *([group("-mask", "-mask", "mask.mgz")] if d.chance("mask", 0.85) else []),
        required("files", "head.mgz", "atlas.gca", d.choice("transform", ("init.lta", "ident.lta"), (0.7, 0.3)), "out.mgz"),
    ]  # fmt: skip
    return {
        "groups": groups,
        "options": sorted(g["name"] for g in groups if g["name"] != "files"),
        "extra": {"head": spec},
    }


def _suite():
    from larmorx_validation.parity import freesurfer_mri_ca_normalize

    return freesurfer_mri_ca_normalize


def write_head(spec: dict, folder: Path) -> None:
    """The case's head and, for odd extents, its mask and segmentations cut like it."""
    import nibabel as nib

    probe = _suite()._heads().probe
    rng = np.random.default_rng(spec["seed"])
    n = probe.N
    label, values, _ = probe.tissue(n, tuple(spec["shift"]))
    v = values.astype(float)
    x, y, z = np.meshgrid(*(np.arange(n),) * 3, indexing="ij")
    white = np.isin(label, (2, 41, 7, 46, 16))
    if spec["darker"]:
        k = spec["size"]
        v -= spec["darker"] * (white & ((x // k + y // k + z // k) % 3 == 0))
    if spec["vessels"]:
        v = np.where(white & ((x * 7 + y * 5 + z * 3) % 41 == 0), 175, v)
    v = v * spec["gain"] / 100 * (1 + spec["fall"] / 100 * (x - n / 2) / (n / 2))
    v = np.maximum(v + rng.normal(0, 1, v.shape) * spec["noise"], 0)
    dtype = np.dtype(spec["dtype"])
    v = v if dtype.kind == "f" else np.clip(np.rint(v), 0, 255)
    cut = tuple(slice(0, n - int(odd)) for odd in spec["odd"])
    probe.save(folder / "head.mgz", v.astype(dtype)[cut])
    if any(spec["odd"]):
        for name in ("mask", "aseg", "aseg_float", "asegshort"):
            data = np.asarray(nib.load(folder / f"{name}.mgz").dataobj)
            probe.save(folder / f"{name}.mgz", data[cut])


def case(recipe: dict, impl: str, *, cid=None, description=None, case_prefix=None, **kw):
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {"recipe": recipe, **kw}
    return Case(cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload)  # fmt: skip


def _run(case, checks) -> None:
    from larmorx_validation.difftest import runner
    from larmorx_validation.oracle_cache.store import workspace
    from larmorx_validation.parity import freesurfer_words
    from larmorx_validation.parity.harness import BOTH_ERROR, EXPECTED, Outcome

    suite = _suite()
    small, probe = suite._small(), suite._heads().probe
    recipe = case.payload["recipe"]
    words = arguments(recipe)
    source = workspace() / "oracles" / "inputs" / "fs-canorm-small"
    small.inputs(source)
    one = probe.Case(words, folder="s")
    with tempfile.TemporaryDirectory(prefix="canorm-") as tmp:
        root = Path(tmp)
        env = probe.base_env(root)

        def fresh(side: str) -> tuple[Path, dict]:
            folder = root / side
            probe.prepare(source, folder, one)
            write_head(recipe["extra"]["head"], folder)
            return folder, probe.listing(folder)

        theirs, before = fresh("official")
        freesurfer_words.refuse(words)
        done = subprocess.run([suite.TOOL, *words], env=env, cwd=theirs, capture_output=True, text=True,
                              errors="surrogateescape", timeout=600, stdin=subprocess.DEVNULL)  # fmt: skip
        official = (probe.status(done.returncode), done.stdout, done.stderr)
        corrected: list[str] = []
        for mode in ("reproduce", "fix"):
            mine, was = fresh(mode)
            got = suite.larmorx(words, env, mine, mode, 1)
            off = suite._apart(probe, official, got, (theirs, mine), (before, was))
            notices = probe.notices(got[2])
            if mode == "reproduce":
                runner.note_defects(*notices)
                checks("reproduce: FreeSurfer's", not off, detail="; ".join(off)[:600])
            elif off and notices:
                corrected = notices
            elif off:
                checks("fix, without a notice", False, detail="; ".join(off)[:600])
            elif set(notices) - set(case.payload.get("silent_ok", ())):
                checks("D13 fix pass", False, detail=f"{', '.join(notices)}: no values changed")
            shutil.rmtree(mine, ignore_errors=True)
    if any(not c.passed for c in checks.checks):
        return
    if corrected:
        raise Outcome(EXPECTED, f"corrected: {', '.join(corrected)}")
    if official[0] != 0:
        last = (official[2].splitlines() or ["no message"])[-1]
        raise Outcome(BOTH_ERROR, f"exit {official[0]}: {last[:200]}")


def shrink(recipe: dict) -> Iterator[dict]:
    """Without one option, then a simpler head."""
    for i, g in enumerate(recipe["groups"]):
        if g["name"] != "files":
            r = deep(recipe)
            del r["groups"][i]
            yield r
    head = recipe["extra"]["head"]
    for key, plain in (("noise", 0), ("fall", 0), ("darker", 0), ("vessels", False), ("shift", [0, 0, 0]),
                       ("odd", [False] * 3), ("gain", 100), ("dtype", "uint8")):  # fmt: skip
        if head[key] != plain:
            r = deep(recipe)
            r["extra"]["head"][key] = plain
            yield r


def _unavailable() -> str:
    return _suite().available()


TOOL = Tool(
    name=NAME,
    title="mri_ca_normalize (clean room)",
    suite="freesurfer-mri-ca-normalize-clean-room",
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
