# SPDX-License-Identifier: Apache-2.0
"""Parity of ``make_upright``, ``longmc``, ``rca-base-init`` and ``rca-long-tp-init`` (clean rooms of crate larmorx-fs-scripts, written from
``specs/freesurfer-small-scripts.md``), the scripts that begin the longitudinal stream, with FreeSurfer 8.2.0's, which are run, never opened.

The lines run FreeSurfer's own programs on small made heads (three time points and a base, voxels of 4 mm). The commands that the scripts give for
every option are compared with stand-ins in the programs' place by ``validation/investigations/freesurfer-cleanroom-scripts/``.
"""

from __future__ import annotations

import contextlib
import os
import re
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_mgh as mgh
from larmorx_validation.parity import freesurfer_vol2vol as vol2vol
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_lines import compare_lines, folder, undated
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_robust_register import decided
from larmorx_validation.parity.freesurfer_scripts import HERE, Kept, mask, recorded_log, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-longitudinal-clean-room"
SHAPE = (44, 48, 46)
#: Files made later than the others.
NEWER = ("made.long.b/mri/orig.mgz", "made.long.b/mri/rawavg.mgz", "made.long.b/surf/lh.orig", "made.long.b/surf/lh.sphere")  # fmt: skip


def head(shift: tuple[float, float, float], turn: float) -> tuple[np.ndarray, np.ndarray]:
    """A small head with folds and a nose, moved and turned, and where its brain is."""
    grid = np.stack(np.meshgrid(*(np.arange(n, dtype=float) for n in SHAPE), indexing="ij"), -1)
    c, s = np.cos(turn), np.sin(turn)
    q = grid - np.array(SHAPE) / 2 - np.array(shift)
    x, y, z = c * q[..., 0] - s * q[..., 1], s * q[..., 0] + c * q[..., 1], q[..., 2]
    r = np.sqrt((x / 15) ** 2 + (y / 18) ** 2 + (z / 16) ** 2)
    folds = 12 * np.sin(x / 2.1) * np.cos(y / 2.7 + 0.4) * np.sin(z / 2.4 + 1) * (r < 1)
    nose = 60 * np.exp(-(((x - 3) / 3) ** 2 + ((y + 19) / 3) ** 2 + ((z - 4) / 3) ** 2))
    image = 110 * np.exp(-((r / 0.7) ** 4)) + 70 * np.exp(-(((r - 0.85) / 0.12) ** 2)) + folds + nose  # fmt: skip
    return np.clip(image, 0, 255), r < 1


def transform(at: Path, source: Path, target: Path, shift: tuple[float, float, float]) -> None:
    """A transform's file between two of the heads' volumes, from voxel to voxel: a small shift."""
    volume = f"volume = {SHAPE[0]} {SHAPE[1]} {SHAPE[2]}\nvoxelsize = 4.0 4.0 4.0\nxras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\ncras   = 0.0 0.0 0.0\n"  # fmt: skip
    geometry = "".join(f"{which} volume info\nvalid = 1  # volume info valid\nfilename = {name}\n{volume}" for which, name in (("src", source), ("dst", target)))  # fmt: skip
    rows = "".join(f"{' '.join(str(float(i == j)) for j in range(3))} {shift[i]}\n" for i in range(3))  # fmt: skip
    at.parent.mkdir(parents=True, exist_ok=True)
    at.write_text(f"type      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n{rows}0.0 0.0 0.0 1.0\n{geometry}subject \nfscale 0.000000\n")  # fmt: skip


def fill(where: Path, rng: np.random.Generator | None = None) -> None:
    """Three time points of a head, a base ``b`` of the first two with small surfaces, time points begun from it before; ``rng``: other movements."""
    rng = rng or np.random.default_rng(4)
    write = lambda name, values, kind: mgh.write(where / name, mgh.mgh(values, kind=kind, voxel=(4.0, 4.0, 4.0)))  # noqa: E731  # fmt: skip
    for name in ("one", "two", "three", "b"):
        shift, turn = tuple(rng.uniform(-0.8, 0.8, 3)), float(rng.uniform(-0.04, 0.04))
        image, brain = head(shift, turn)
        (where / name / "mri/orig").mkdir(parents=True)
        for file in ("rawavg", "orig/001"):
            write(f"{name}/mri/{file}.mgz", image, mgh.FLOAT)
        for file in ("orig", "T1"):
            write(f"{name}/mri/{file}.mgz", np.rint(image), mgh.UCHAR)
        for file in ("norm", "brainmask"):
            write(f"{name}/mri/{file}.mgz", np.rint(np.where(brain, image, 0)), mgh.UCHAR)
        write(f"{name}/mri/aseg.mgz", np.where(brain, 2, 0), mgh.UCHAR)
        if name == "two":
            write("two/mri/orig/002.mgz", np.roll(image, 1, axis=2) * 1.1, mgh.FLOAT)
    for run, z, scale in (("001", 0.0, "1.0"), ("002", -1.0, "0.909090909")):
        stem = where / f"two/mri/orig/{run}"
        transform(
            stem.with_suffix(".lta"),
            stem.with_suffix(".mgz"),
            where / "two/mri/rawavg.mgz",
            (0, 0, z),
        )
        Path(f"{stem}-iscale.txt").write_text(f"{scale}\n")
    for name in ("one", "two"):
        shift = tuple(round(float(v), 2) for v in rng.uniform(-0.5, 0.5, 3))
        transform(where / f"b/mri/transforms/{name}_to_b.lta", where / f"{name}/mri/norm.mgz", where / "b/mri/norm.mgz", shift)  # fmt: skip
    (where / "b/base-tps").write_text("one\ntwo\n")
    transform(where / "b/mri/transforms/talairach.lta", where / "b/mri/norm.mgz", where / "b/mri/T1.mgz", (1.0, 2.0, 3.0))  # fmt: skip
    # (one time point has control points)
    (where / "two/tmp").mkdir()
    (where / "two/tmp/control.dat").write_text(
        "20.5 -12 8\n-31.25 4 16\ninfo\nnumpoints 2\nuseRealRAS 0\n"
    )
    (where / "b/surf").mkdir()
    for side in ("lh", "rh"):
        for name in ("white", "pial", "sphere"):
            # (they are copied, not read)
            (where / f"b/surf/{side}.{name}").write_text(f"{side} {name}\n")
    for name in ("made.long.b/mri", "made.long.b/surf", "empty/mri/orig", "d"):
        (where / name).mkdir(parents=True)
    for name in NEWER:
        (where / name).write_text("made before\n")
    (where / "x.opts").write_text("longmc --no-force-update\nmri_fill -a\n")
    (where / "two.opts").write_text("longmc -a\nlongmc -b\n")


HELP = ["", "-help", "--help", "-version", "--version", "x-version"]
LONG = "-long one b"
#: Each script's lines.
LINES: dict[str, list[str]] = {
    "make_upright": ["", "a.mgz b.mgz", "two/mri/norm.mgz up/norm.mgz up/norm.lta", "one/mri/norm.mgz up.mgz up.lta more", "one/mri/orig.mgz d/deep/up.mgz d/up.lta", "none.mgz up.mgz up.lta", "one/mri/norm.mgz up.mgz none/up.lta"],
    "longmc": [*HELP, *(f"{x}" for x in ("-long one", "-long", "-s", "-x", f"{LONG} -x y", f"{LONG} --log", f"{LONG} --tmp", "-sd", "-long none b", "-long one none", "-s x", "-long empty b", "-long empty b --log @D/x.log", "-long empty b --log none/x.log", "-long three b", f"{LONG} --log none/x.log", f"{LONG} --log d")),
        LONG, f"{LONG} -s other --log @D/my.log", "-longitudinal one/ x/b/ --nolog --tmp t --cleanup --nocleanup --conf2hires --no-conf2hires", f"{LONG} -s made.long.b -no-force-update", f"{LONG} -s made.long.b", f"RCA_LONGMC_FORCE_UPDATE=0 {LONG} -s made.long.b", f"RCA_LONGMC_FORCE_UPDATE=x {LONG}", f"PBS_JOBID=7 {LONG}", f"SUBJECTS_DIR=. {LONG}", f"-sd @D {LONG}", "-long two b", "-long two b -s made.long.b -no-force-update", f"{LONG} -conf2hires"],
    "rca-base-init": [*HELP, *("-base", "-tp one", "-base b", "-base b -tp", "-base one -tp one", "-base one/ -tp x/one", "-noskullstrip", "-base new -tp one -x y", "-tp one -base one", "-base-invol", "-base '' -tp one", "-base new -tp ''", "-sd", "-sd @D -base new"),
        "-base new -tp one -nobase-init -noskullstrip", "-base new -tp one -nobase-init -noskullstrip -log @D/r.log -cf @D/r.cmd -sf @D/r.st", "-base new -tp one -nobase-init -noskullstrip -log none/r.log", "-base-affine new -tp one -tp two -nobase-init -skullstrip", "-base new -tp two", "-s x/new -base-tp two -base-invol T1.mgz -log @D/r.log", "-base new -tp one -tp two", "-base-affine new -tp one -tp two -tp three"],
    "rca-long-tp-init": [*HELP, *("-long one", "-hemi lh", f"{LONG} -hemi both", f"{LONG} -hemi", f"{LONG} -expert none", f"{LONG} -expert two.opts", f"{LONG} -x", "-sd", "-s x"),
        *(f"{LONG} -dontrun {x}" for x in ("", "-hemi rh -log @D/r.log", "-expert x.opts", "-conf2hires -cf @D/r.cmd", "-uselongbasectrlvol -cp-fp", "-s made.long.b -cp-force", "-s made.long.b", "-log none/r.log", "-cf none/r.cmd", "-sb x/y --force-update")), "-long-samseg b x/y -dontrun", "FS_RCA_LONG_TP_INIT_CP_FP=x -long one b", "FS_RCA_LONG_TP_INIT_CP_FP=1 FS_RCA_LONG_TP_INIT_CP_FORCE=1 -long one b -dontrun",
        LONG, f"{LONG} -s made.long.b -expert x.opts -log @D/r.log", "-long-samseg b/ x/y", f"{LONG} -cp-fp -hemi rh -nolog", "-long two b", "-long two b -s made.long.b -dontrun", "-long two b -uselongbasectrlvol -nolog"],
}  # fmt: skip


def hide(text: str) -> str:
    """Beside what every script's suite hides: who made a transform and when, and the numbers in temporary names."""
    text = re.sub(r"(?m)^# created by .*$", "# created by *", mask(text))
    text = re.sub(r"(?m)^(sysname|hostname|machine|user)( +)\S+$", r"\1\2*", text)
    text = re.sub(r"\btook \d+ minutes? and \d+ seconds?", "took *", text)
    # (the byte 0 after an error's line, FS-01, which the default leaves out, stands in the logs too)
    text = text.replace("\0", "")
    # (the six random characters of the registration file that `longmc -conf2hires` makes)
    text = re.sub(r"(/tmp/tmp\.)[A-Za-z0-9]{6}(?=\.dat\b)", r"\1******", text)
    # (`mri_vol2vol`'s seed, taken from the clock, and its largest memory)
    text = vol2vol.mask(text)
    return re.sub(r"tmp\.make_upright\.\d+(\.\d+)?", "tmp.make_upright.*", text)


class Volumes(Kept):
    """Volumes whose tags hold a command with the number of a process: that alone is hidden in them."""

    def written(self):
        found = super().written()
        number = re.compile(rb"tmp\.make_upright\.\d+(\.\d+)?")
        return {k: number.sub(lambda m: b"tmp.make_upright." + b"*" * (len(m[0]) - 17), b) for k, b in found.items()}  # fmt: skip


@contextlib.contextmanager
def opened(rng: np.random.Generator | None = None):
    with subject(lambda where: fill(where, rng), NEWER, hide, (".log", ".lta", ".cmd", ".st", ".touch")) as at:  # fmt: skip
        at.__class__ = Volumes
        yield at


def compare_all(script: str, lines: list[str], checks: CheckList, rng: np.random.Generator | None = None) -> None:  # fmt: skip
    how: Counter[str] = Counter()
    # (FreeSurfer's registrations take the C library's functions of a complex number as the project has decided them: the last digits)
    first = f"LD_PRELOAD={decided()} " if decided() else ""
    with opened(rng) as at:
        lines = [f"{first}{'' if 'SUBJECTS_DIR' in x else f'SUBJECTS_DIR={HERE} '}FREESURFER_HOME={HERE}/fs TZ=UTC {x}".replace(HERE, str(at.where)) for x in lines]  # fmt: skip
        wrong = compare_lines(script, lines, at, how, mask=hide)
    checks(f"{script}: {len(lines)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(f"{script}: how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def draw_line(rng: np.random.Generator) -> tuple[str, str]:
    """A script and a line that works on the made heads."""
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    some = lambda n, *v: " ".join(str(x) for x in rng.permutation(v)[: rng.integers(0, n + 1)])  # noqa: E731  # fmt: skip
    point = one("one", "one", "two", "three")
    match one("make_upright", "longmc", "longmc", "rca-long-tp-init", "rca-long-tp-init", "rca-base-init"):  # fmt: skip
        case "make_upright":
            return "make_upright", f"{point}/mri/{one('norm', 'orig', 'T1')}.mgz {one('up.mgz', 'd/up.mgz', 'new/up.mgz')} up.lta"  # fmt: skip
        case "longmc":
            return "longmc", f"-long {one('one', 'one', 'two', 'empty', 'none')} b {some(3, '-s made.long.b', '-no-force-update', '--nolog', '--log @D/l.log', '-conf2hires', '--force-update', '-x')}"  # fmt: skip
        case "rca-base-init":
            return "rca-base-init", f"{one('-base', '-base-affine', '-s')} new -tp {point} {some(3, '-tp two', '-nobase-init', '-noskullstrip', '-log @D/r.log', '-base-invol T1.mgz', '-tp new')}"  # fmt: skip
        case _:
            return "rca-long-tp-init", f"-long one b {some(4, '-s made.long.b', '-dontrun', '-dontrun', '-hemi lh', '-expert x.opts', '-cp-force', '-cp-fp', '-log @D/r.log', '-conf2hires', '-uselongbasectrlvol')}"  # fmt: skip


# ---------------------------------------------------------------- recon-all's step on a recorded head


def begun_from(kept: Path, where: Path) -> None:
    """What `rca-long-tp-init` reads for a recorded time point, by links: the script writes into its own subject alone."""
    point, base = kept.name.split(".long.")
    for own in (f"{point}/mri/orig", f"{base}/mri/transforms", f"{base}/surf"):
        (where / own).mkdir(parents=True)
    needed = [f"{point}/mri/orig/001.mgz", f"{base}/base-tps", *(f"{base}/mri/{n}.mgz" for n in ("brainmask", "aseg"))]  # fmt: skip
    needed += [f"{base}/mri/transforms/{n}.lta" for n in (f"{point}_to_{base}", "talairach")]
    needed += [f"{base}/surf/{h}.{n}" for h in ("lh", "rh") for n in ("white", "pial", "sphere")]  # fmt: skip
    for name in needed:
        os.symlink(kept.parent / name, where / name)


def run_head(kept: Path, mode: str, threads: int, checks: CheckList) -> None:
    """`rca-long-tp-init` as recon-all began this time point: every volume and surface it leaves, and the log of `longmc`."""
    point, base = kept.name.split(".long.")
    subjects, home = kept.parent, freesurfer_env()["FREESURFER_HOME"]
    with folder(lambda where: None) as at:
        begun_from(kept, at.where)
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "TZ": "UTC", "OMP_NUM_THREADS": str(threads)}  # fmt: skip
        (code, out, err), _ = larmorx("rca-long-tp-init", ["-long", point, base, "-s", kept.name], at.where, env, mode)  # fmt: skip
        checks(f"-long {point} {base} ({mode}, {threads} threads)", code == 0, detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        mine = at.where / kept.name
        for name in ("mri/orig.mgz", "mri/rawavg.mgz"):
            ours, theirs = (undated((d / name).read_bytes()) for d in (mine, kept))
            # (after the voxels and five numbers come the tags, which name the subjects' folder)
            shape = np.frombuffer(theirs, ">i4", 7)
            end = 284 + int(np.prod(shape[1:5])) * {0: 1, 1: 4, 3: 4, 4: 2}[int(shape[5])] + 20
            checks(f"{name}, the header and every voxel", ours[:end] == theirs[:end])
        for name in ("scripts/long.base", "scripts/long.cross", "scripts/long.base-tps"):
            checks(name, (mine / name).read_bytes() == (kept / name).read_bytes())
        for name in (f"mri/brainmask_{base}.mgz", f"mri/aseg_{base}.mgz", *(f"surf/{h}.{n}" for h in ("lh", "rh") for n in ("orig_white", "orig_pial", "sphere"))):  # fmt: skip
            theirs = kept / name
            checks(f"{name}, every byte", theirs.is_file() and (mine / name).read_bytes() == theirs.read_bytes())  # fmt: skip
        said = (mine / "scripts/longmc.log").read_text(encoding="utf-8")
        said = said.replace(str(at.where), str(subjects))
        _, text = recorded_log(kept, "longmc", kept / "scripts/longmc.log")
        machine = re.compile(r"(?m)^(Linux |freesurfer-linux|cd |setenv ).*\n")
        logs = [[x for x in machine.sub("", hide(t)).splitlines() if x] for t in (said, text)]
        first = next((f"{a!r} / {b!r}" for a, b in zip(*logs, strict=False) if a != b), "")
        checks("longmc's log, every line", logs[0] == logs[1], detail=first[:400] or f"{len(logs[0])} / {len(logs[1])} lines")  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", f"every option and message of {k}, and its work on small heads", ("lines", k)) for k in LINES]  # fmt: skip
    n, seed = (6, 1) if tier == "smoke" else (60, 2)
    out.append(Case(f"random-{tier}", "random", f"{n} lines drawn, on heads made for them", ("random", (n, seed))))  # fmt: skip
    heads = [h for h in recorded() if ".long." in h.name and (h / "scripts/longmc.log").is_file()]
    for h in heads[: 1 if tier == "smoke" else None]:
        for mode, threads in (("reproduce", 1), ("fix", 4))[1 if tier == "smoke" else 0 :]:
            what = "how recon-all began a recorded time point"
            out.append(Case(f"head-{h.parent.parent.name}-{mode}", "recorded", what, ("head", (os.fspath(h), mode, threads))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "head":
        run_head(Path(what[0]), *what[1:], checks)
    elif kind == "lines":
        compare_all(what, LINES[what], checks)
    else:
        n, seed = what
        rng = np.random.default_rng(seed)
        drawn = [draw_line(rng) for _ in range(n)]
        for script in LINES:
            if lines := [line for s, line in drawn if s == script]:
                compare_all(script, lines, checks, rng)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for v in LINES.values())
    return [
        f"**Compared:** {n} chosen lines and drawn ones on small made heads with FreeSurfer's own programs: the exit status, both streams, every volume, transform and log; and how recon-all began a recorded time point.",
        "Among them a base of one, two and three time points with its registrations, a time point of several runs, one with control points and `-conf2hires`; recon-all's recorded base (ds000114) was compared by hand (2026-12-27): "
        "the three volumes and four transforms, every byte.",
        "**The commands** that each option gives (some 300 calls: every option, message, failing program and file that cannot be written) are compared with stand-ins in the programs' place, by the open probe `validation/investigations/freesurfer-small-scripts-probe/` "
        "and by `validation/investigations/freesurfer-cleanroom-scripts/`.",
    ]  # fmt: skip


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer make_upright, longmc, rca-base-init and rca-long-tp-init: the clean rooms",
        tool="larmorx freesurfer make_upright, longmc, rca-base-init, rca-long-tp-init (the clean rooms, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case; recon-all's recording of a time point",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-small-scripts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened. FreeSurfer's programs take `cabs`, `csqrt`, `clog` and `acos` as the project has decided them "
        "(`validation/investigations/freesurfer-cleanroom-volumes/decided-libm`), as in the record of `mri_robust_register`.",
        highlights=highlights,
    )  # fmt: skip
