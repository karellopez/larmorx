# SPDX-License-Identifier: Apache-2.0
"""``talairach_avi``: the clean room (``crates/larmorx-fs-classic``, written from
``specs/freesurfer-talairach.md``) against FreeSurfer 8.2.0's program, by the clean-room
implementers (FreeSurfer's programs are run, never opened).

A case is one of the six recorded heads (``orig_nu.mgz``) changed as other scans differ from it: its
field of view cut by up to 24 voxels at each face, every second voxel along some axes (2 mm), its
voxels stored in another order, the head turned and shifted in the scanner's space (the header), a
noise of whole units, another intensity scale and voxel type, one or two frames, ``.mgz`` or
``.mgh``; and a command line: both atlases, ``--log``, the transform's place, the options' order; now
and then a call that fails (a missing or unreadable input, zeros, an option without its value, an
unknown option or atlas).

Judged as the suite judges a run (:mod:`larmorx_validation.parity.freesurfer_talairach`, the spec's
§6.3): with ``reproduce``, the exit status, the output's text but for its numbers, the files left,
the transform (95th percentile of the brain's displacement at most 1 mm, eTIV within 1 %, no mirror);
by default the same transform, or, for a head FreeSurfer cannot take as it is (another voxel order,
FS-1730; 32-bit or unsigned 16-bit integers, FS-1737; a folder's name with a blank, FS-1739),
FreeSurfer's on the same head stored as it can. FreeSurfer takes about 18 s a run (six of them
waiting), so a trial of half an hour is some hundreds of cases. Inputs are written under ``TMPDIR``;
no run is stored in the oracle-output cache.
"""

from __future__ import annotations

import os
import shutil
import struct
import tempfile
from collections.abc import Iterator
from pathlib import Path

from larmorx_validation.difftest import gen
from larmorx_validation.difftest.core import Tool, arguments, deep, group, required

NAME = "freesurfer-talairach"
HEADS = ("ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16")  # fmt: skip
#: Voxel orders: which conformed axis (left, inferior, anterior) each stored axis follows, and
#: whether it runs the other way.
ORDERS = {
    "LIA": ((0, 1), (1, 1), (2, 1)),
    "RAS": ((0, -1), (2, 1), (1, -1)),
    "LAS": ((0, 1), (2, 1), (1, -1)),
    "LPS": ((0, 1), (2, -1), (1, -1)),
    "PSR": ((2, -1), (1, -1), (0, -1)),
    "AIR": ((2, 1), (1, 1), (0, -1)),
    "RSA": ((0, -1), (1, -1), (2, 1)),
}
#: Calls that fail, and what both programs should say.
FAILURES = ("absent", "text", "zeros", "no --i", "no --xfm", "no value", "unknown option",
            "unknown atlas")  # fmt: skip
_MGH = {"uint8": (0, ">u1"), "int32": (1, ">i4"), "float32": (3, ">f4"), "int16": (4, ">i2"),
        "uint16": (10, ">u2")}  # fmt: skip


def _turn(d: gen.Draw) -> dict:
    """A turn of less than 45 degrees (a larger one is another voxel order) and a shift."""
    move = gen.draw_rigid(d, degrees="small", shift=20.0)
    if d.chance("large turn", 0.2):
        move["quaternion"][0] = d.integer("large turn scale", 9, 11)
    return move


def draw(d: gen.Draw) -> dict:
    failure = d.choice("failure", ("", *FAILURES), (0.86, *(0.0175,) * len(FAILURES)))
    dtype = d.choice("dtype", tuple(_MGH), (0.4, 0.1, 0.2, 0.2, 0.1))
    spec = {
        "head": d.choice("head", HEADS),
        "low": [d.integer(f"cut low {a}", 0, 24) if d.chance(f"cut {a}", 0.6) else 0 for a in "xyz"],
        "high": [d.integer(f"cut high {a}", 0, 24) if d.chance(f"cut' {a}", 0.6) else 0 for a in "xyz"],
        "step": [d.choice(f"step {a}", (1, 2), (0.85, 0.15)) for a in "xyz"],
        "order": d.choice("order", tuple(ORDERS), (0.76, *(0.04,) * 6)),
        "move": _turn(d) if d.chance("moved", 0.6) else None,
        "noise": d.choice("noise", (0, 1, 2, 4), (0.4, 0.2, 0.2, 0.2)),
        "seed": d.seed(),
        "scale": 1.0 if dtype == "uint8" else d.choice("scale", (1.0, 0.25, 7.5, 100.0)),
        "dtype": dtype,
        "frames": d.choice("frames", (1, 2), (0.93, 0.07)),
        "failure": failure,
        "threads": d.choice("threads", (1, 2, 3)),
    }  # fmt: skip
    name = d.choice("file", ("in.mgz", "in.mgh"), (0.8, 0.2))
    spec["file"] = name
    place = d.choice("xfm", ("transforms/talairach.auto.xfm", "t.xfm", "a/b c/out.xfm", "transforms/x.y.xfm"),
                     (0.5, 0.2, 0.1, 0.2))  # fmt: skip
    groups = []
    if failure != "no --i":
        groups.append(required("--i", "--i", name))
    if failure != "no --xfm":
        groups.append(required("--xfm", "--xfm", place))
    options = [f"head {spec['head']}", f"order {spec['order']}", f"dtype {dtype}"]
    if d.chance("--atlas", 0.25) or failure == "unknown atlas":
        atlas = d.choice("atlas", ("711-2B_as_mni_average_305", "711-2C_as_mni_average_305"), (0.8, 0.2))  # fmt: skip
        groups.append(
            group("--atlas", "--atlas", "nosuch" if failure == "unknown atlas" else atlas)
        )
        options.append("--atlas")
    if d.chance("--log", 0.2):
        groups.append(
            group(
                "--log",
                "--log",
                d.choice(
                    "log",
                    ("my.log", os.path.dirname(place) + "/other.log" if "/" in place else "o.log"),
                ),
            )
        )
        options.append("--log")
    if d.chance("shuffled", 0.4):
        groups = [groups[k] for k in d.rng.permutation(len(groups))]
    if failure == "no value":
        groups[-1]["args"] = groups[-1]["args"][:1]
    if failure == "unknown option":
        at = d.integer("unknown at", 0, len(groups))
        groups.insert(at, required("--frobnicate", "--frobnicate"))
    if failure:
        options.append(f"failure: {failure}")
    return {"groups": groups, "inputs": {}, "options": options, "extra": {"scan": spec}}


def shrink(recipe: dict) -> Iterator[dict]:
    """The recipe with one change of the head less."""
    plain = {"low": [0, 0, 0], "high": [0, 0, 0], "step": [1, 1, 1], "order": "LIA", "move": None,
             "noise": 0, "scale": 1.0, "dtype": "uint8", "frames": 1, "threads": 1,
             "head": HEADS[0]}  # fmt: skip
    for key, value in plain.items():
        if recipe["extra"]["scan"][key] != value:
            r = deep(recipe)
            r["extra"]["scan"][key] = value
            yield r


def _probe():
    from larmorx_validation.parity import freesurfer_talairach as suite

    return suite._tool("candidate").probe


def write_input(spec: dict, path: Path, *, order: str | None = None):
    """The recipe's volume at ``path`` (stored in ``order`` instead of its own when given); how the
    head was moved in the scanner's space (4 x 4)."""
    import numpy as np

    probe = _probe()
    data, m, _raw = probe.read_mgz(probe.subject_mri(spec["head"]) / "orig_nu.mgz")
    low, high, step = (np.array(spec[k]) for k in ("low", "high", "step"))
    cut = tuple(slice(a, n - b, s) for a, b, s, n in zip(low, high, step, data.shape, strict=True))
    v = data[cut].astype(np.float64)
    m = m @ np.block(
        [[np.diag(step.astype(float)), low[:, None]], [np.zeros((1, 3)), np.ones((1, 1))]]
    )
    if spec["noise"]:
        rng = np.random.default_rng(spec["seed"])
        noise = rng.integers(-spec["noise"], spec["noise"] + 1, v.shape)
        v = np.where(v > 0, np.clip(v + noise, 1, 255), 0)
    if spec["failure"] == "zeros":
        v = np.zeros_like(v)
    # stored axis a follows axis p of the conformed order
    turn = np.eye(4)
    turn[:3, :3] = 0.0
    axes = ORDERS[order or spec["order"]]
    for a, (p, sign) in enumerate(axes):
        turn[p, a] = sign
        if sign < 0:
            turn[p, 3] = v.shape[p] - 1
            v = np.flip(v, p)
    v = v.transpose([p for p, _ in axes])
    m = m @ turn
    move = np.eye(4)
    if spec["move"]:
        move[:3, :3] = gen.rotation(spec["move"]["quaternion"])
        move[:3, 3] = spec["move"]["translation"]
    m = move @ m
    code, stored = _MGH[spec["dtype"]]
    v = v * spec["scale"]
    v = np.stack([np.rint(v) if spec["dtype"] != "float32" else v] * spec["frames"], axis=-1)
    v = v.astype(stored)
    sizes = np.linalg.norm(m[:3, :3], axis=0)
    centre = (m @ np.append(np.array(v.shape[:3]) / 2, 1.0))[:3]
    head = struct.pack(">7i", 1, *v.shape, code, 0) + struct.pack(">h", 1)
    head += struct.pack(">15f", *sizes, *(m[:3, :3] / sizes).T.flatten(), *centre)
    raw = head.ljust(284, b"\0") + v.tobytes(order="F")
    path.parent.mkdir(parents=True, exist_ok=True)
    if path.suffix == ".mgz":
        probe.write_mgz(path, raw)
    else:
        path.write_bytes(raw)
    return move


def case(
    recipe: dict,
    impl: str,
    *,
    case_prefix: str | None = None,
    cid: str | None = None,
    description: str | None = None,
    **kw,
):
    from larmorx_validation.difftest.tools import _ants
    from larmorx_validation.parity.harness import Case

    payload = {
        "recipe": recipe,
        **{k: v for k, v in kw.items() if k in ("expect", "reason", "tier")},
    }
    return Case(
        cid or _ants.case_id(recipe), "difftest", description or _ants.describe(recipe), payload
    )


def _run(case, checks) -> None:
    from larmorx_validation.parity import freesurfer_talairach as suite
    from larmorx_validation.parity.harness import BOTH_ERROR, EXPECTED, Outcome

    if why := suite.available():
        raise Outcome("skipped", why)
    candidate = suite._tool("candidate")
    probe = candidate.probe
    recipe = case.payload["recipe"]
    spec = recipe["extra"]["scan"]
    args = arguments(recipe)
    failure = spec["failure"]
    place = dict(zip(args[::2], args[1::2], strict=False)).get("--xfm", "")
    work = Path(tempfile.mkdtemp(prefix="lx-talairach-random-", dir=os.environ.get("TMPDIR")))
    try:
        dirs = {k: work / k for k in ("freesurfer", "conformed", "reproduce", "fix")}
        move = write_input(spec, work / spec["file"])
        for d in dirs.values():
            d.mkdir()
            if failure == "text":
                (d / spec["file"]).write_text("not an image\n")
            elif failure != "absent":
                os.symlink(work / spec["file"], d / spec["file"])

        def official(folder: Path, args: list[str]):
            return probe.run(["talairach_avi", *args], folder, "fs-talairach-random",
                             never="a random case", timeout=600)  # fmt: skip

        done = official(dirs["freesurfer"], args)
        results = {m: suite.larmorx(args, dirs[m], mode=m, threads=spec["threads"])
                   for m in ("reproduce", "fix")}  # fmt: skip
        # what larmorx corrects: the default differs from FreeSurfer's, by the defects named
        integers = not failure and spec["dtype"] in ("int32", "uint16")
        blank = " " in place and failure not in ("no value", "unknown option")
        here = not failure and "/" not in place
        corrected = {"FS-1737": integers, "FS-1738": here, "FS-1739": blank}
        corrected = [k for k, v in corrected.items() if v]
        met = [f"{k} corrected" for k in corrected]
        known = {"text": "not_an_image", "zeros": "zeros", "unknown atlas": "atlas_missing"}
        why = dict(candidate.EXPECTED.get(known.get(failure, ""), {}))
        if integers:
            why["files"] = "FS-1732: no intermediate files in the current folder"
        left = {k: sorted(str(p.relative_to(d)) for p in d.rglob("*") if p.is_file())
                for k, d in dirs.items()}  # fmt: skip
        for mode, (code, out, err) in results.items():
            pairs = {
                "exit status": ("status", code, done.returncode),
                "standard output": ("stdout", candidate.masked(out), candidate.masked(done.text("stdout"))),
                "files left": ("files", left[mode], left["freesurfer"]),
            }  # fmt: skip
            named = [k for k in corrected if k in err]
            checks(
                f"{mode}: the defects named", bool(named) or not corrected, detail=f"{corrected}"
            )
            for name, (key, mine, theirs) in pairs.items():
                reason = why.get(key)
                if mine != theirs and reason:
                    met.append(reason)
                fine = mine == theirs or reason is not None or (mode == "fix" and bool(corrected))
                checks(
                    f"{mode}: {name}", fine, detail=f"{str(mine)[-300:]!r} / {str(theirs)[-300:]!r}"
                )
        done_well = results["fix"][0] == 0 and not failure
        checks(
            "fix: a head is registered", done_well or bool(failure), detail=results["fix"][1][-300:]
        )
        if done_well:
            points = move @ probe.brain_points(spec["head"])
            mine = probe.read_xfm(dirs["fix"] / place)
            if spec["order"] == "LIA" and not integers and not blank:
                theirs = probe.read_xfm(dirs["freesurfer"] / place)
                _transform(
                    checks,
                    suite,
                    "reproduce",
                    theirs,
                    probe.read_xfm(dirs["reproduce"] / place),
                    points,
                )
                same = (dirs["fix"] / place).read_bytes() == (
                    dirs["reproduce"] / place
                ).read_bytes()
                checks("fix: the same transform", same)
            else:
                # FreeSurfer's transform of the same head as it can read it
                (dirs["conformed"] / spec["file"]).unlink()
                plain = {**spec, "dtype": "float32" if integers else spec["dtype"]}
                write_input(plain, dirs["conformed"] / spec["file"], order="LIA")
                official(dirs["conformed"], [a.replace(" ", "_") for a in args])
                want = probe.read_xfm(dirs["conformed"] / place.replace(" ", "_"))
                _transform(
                    checks,
                    suite,
                    "fix, FreeSurfer's of the head as it reads it",
                    want,
                    mine,
                    points,
                )
                if spec["order"] != "LIA":
                    checks("fix: FS-1730 named", "FS-1730" in results["fix"][2])
                    met.append("FS-1730: the conformed order, not a mirrored or turned transform")
        if all(c.passed for c in checks.checks):
            if met:
                raise Outcome(EXPECTED, "; ".join(dict.fromkeys(met)))
            if results["fix"][0] != 0:
                raise Outcome(BOTH_ERROR, (results["fix"][1].splitlines() or ["no output"])[0])
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if case.payload.get("expect") == "divergence":
        raise Outcome(EXPECTED, case.payload.get("reason", ""))


def _transform(checks, suite, name: str, theirs, mine, points) -> None:
    import numpy as np

    candidate = suite._tool("candidate")
    m = candidate.probe.measures(theirs, mine, points)
    suite._limit(checks, f"{name}: 95th percentile (mm)", m["disp_p95_mm"], candidate.RUN_P95_MM)
    suite._limit(checks, f"{name}: eTIV (relative)", abs(m["etiv_rel"]), candidate.RUN_ETIV)
    a, b = (bool(np.linalg.det(t[:3, :3]) > 0) for t in (theirs, mine))
    checks(f"{name}: a mirror as FreeSurfer's, or none", a == b)


def _unavailable() -> str:
    from larmorx_validation.parity import freesurfer_talairach as suite

    return suite.available()


#: talairach_avi's clean room against FreeSurfer 8.2.0.
TOOL = Tool(
    name=NAME,
    title="talairach_avi (clean room)",
    suite="freesurfer-talairach",
    implementations=("clean-room",),
    draw=draw,
    case=case,
    run=lambda impl: _run,
    exact=lambda impl: False,
    exact_checks=(),
    shrink=shrink,
    group_differences="implementation",
    timeout=600,
    weight=1.0,
    unavailable=_unavailable,
    family="freesurfer",
    notes="needs FreeSurfer 8.2.0's recordings (the six heads)",
)
