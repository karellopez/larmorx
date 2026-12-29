# SPDX-License-Identifier: Apache-2.0
"""Parity of ``rca-surfreg`` (the clean room of crate larmorx-fs-scripts, written from ``specs/rca-surfreg.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

import contextlib
import os
import re
import shutil
import time
from collections.abc import Callable
from pathlib import Path

import numpy as np

from larmorx_validation.parity import freesurfer_register as register
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env, larmorx
from larmorx_validation.parity.freesurfer_inflate import sphere
from larmorx_validation.parity.freesurfer_lines import (
    NO_CHANGE,
    Lines,
    first_difference,
    folder,
    ids,
    run,
)
from larmorx_validation.parity.freesurfer_make_uchar import mgh
from larmorx_validation.parity.freesurfer_mri_info import recorded
from larmorx_validation.parity.freesurfer_scripts import (
    HERE,
    Kept,
    mask,
    recorded_log,
    run_lines,
    subject,
    without_freesurfer,
)
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-rca-surfreg-clean-room"
PROGRAM = "rca-surfreg"


def fill(where: Path) -> None:
    """Small subjects: ``s1`` with nothing done, ``done`` registered, ``half`` and ``late`` with a source that is not there or newer, ``bare``
    without surfaces, ``bad`` whose right sphere is missing; atlases of small maps, files of expert options."""
    rng = np.random.default_rng(7)
    s = where / "s1"
    (s / "scripts").mkdir(parents=True)
    for side in ("lh", "rh"):
        register.subject(rng, s / "surf", 1, 1.5, side)
        p, f = sphere(1)
        (s / "surf" / f"{side}.curv").write_bytes(register.values(p[:, 0], len(f)))
        (s / "surf" / f"{side}.white").unlink()
    for name in ("done", "half", "late", "bad", "long"):
        shutil.copytree(s, where / name)
    for name in ("done", "half", "late", "long"):
        for side in ("lh", "rh"):
            shutil.copyfile(
                s / "surf" / f"{side}.sphere", where / name / "surf" / f"{side}.sphere.reg"
            )
    (where / "half/surf/lh.curv").unlink()
    (where / "bad/surf/rh.sphere").unlink()
    (where / "bare/scripts").mkdir(parents=True)
    (where / "nolog/surf").mkdir(parents=True)
    (where / "file").write_text("no folder\n")
    (where / "old.log").write_text("an earlier log\n")
    (where / "at").mkdir()
    for side in ("lh", "rh"):
        mgh.write(where / "at" / f"{side}.m.mgh", register.atlas(rng, 32))
    for name, text in EXPERTS.items():
        (where / name).write_text(text)
    for name, text in (("v8", "mris_register -n 3\n"), ("none", "")):
        (where / name / "etc").mkdir(parents=True)
        if text:
            (where / name / "etc/global-expert-options.v8.txt").write_text(text)
    (where / "more/s1").mkdir(parents=True)
    shutil.copytree(s, where / "more/s1", dirs_exist_ok=True)
    (where / "more/global-expert-options.txt").write_text("mris_register -a 4\nmris_sphere -a 1\n")


EXPERTS = {
    "x.one": "# a comment\nmris_register  -a 4\t-n 2\nrca-josareg --x 1",
    "x.twice": "mris_register -a 4\n mris_register -n 2\n",
    "x.blank": "mris_register -a 4 # not this\nmris_registers -a 2\n\n",
    "x.blanks": "a\n\nb\n\n",
    "x.n": "mris_register -n\n",
    "x.marks": "mris_register -a \\t4 \\c -n 2\n",
}
NEWER = ("late/surf/rh.sulc", "late/surf/lh.smoothwm")


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=UTC {t}" for t in texts]


S, DRY = "--s s1", "--s s1 --lh --dontrun"
#: A variable by which `mris_register` works everything out as FreeSurfer does, by default too.
EXACT = "FREESURFER_fastApproxAtan2f_use_atanf2=1"
AT = "--tif-path at --tif-name m.mgh"
GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, the version, unknown options, missing values, the checks and their order", [
        "FREESURFER_HOME=fs", "FREESURFER_HOME=fs --version", "FREESURFER_HOME=fs --s s1", "FREESURFER_HOME=fs --lh", "FREESURFER_HOME=fs --s s1 --sd .", f"FREESURFER_HOME=fs SUBJECTS_DIR=. TZ=UTC {DRY}",
        *lines("", "--help", "-help", "x --version", "--version --help", "-s a-help", "-s a-version", "--bogus x", "-n", "-n x", r"a\tb\cd e", r"--s s1\t", "x", "--s", "--lh", "--s nobody", "--s nobody --sd nowhere", "--sd nowhere --s s1", f"{DRY} --long nobody", "--s file --lh", "--s bare --lh --dontrun", "--s nolog --lh --dontrun", f"{DRY} -expert",
               *(f"{DRY} {o}" for o in ("-force", "-no-force", "-log x", "-nolog", "-sdir .", "-o x", "-i x", "-tmp x", "-cleanup", "--expert x.one", "--subject s1", "--sd", "--log", "--tmp", "--o", "--threads")), "--s ''")]),
    "dry": ("every option without the registration", lines(
        "--s s1 --dontrun", DRY, *(f"{DRY} {o}" for o in ("-threads 3 -tif-path p -tif-name n", "--threads 0", "--threads x", "--o x --i y --tmp t --tmpdir u --cleanup --nocleanup", "--usenoneg --long done", "-usenoneg -long s1", "--rh", "--force", "--force --no-force", "--sd .", "--sdir more", "-sd @D/more", "--josa", "--nolog", "--no-log")), "-s s1 -rh -dontrun", "--s s1/ --dontrun -lh",
        "--s ./s1 --dontrun -lh", "-josa --s s1 --dontrun --usenoneg --force --threads 2", "--josa --s s1 --dontrun --rh -expert x.one", "--s s1 --rh --josa --long done --dontrun")),
    "ages": ("what is made already", lines(*(f"--s {x} --dontrun" for x in ("done", "half", "late", "done --force", "s1 --long done", "done --long s1", "long --long done", "done --long half", "done --force --no-force --long late")), "--s done")),
    "experts": ("files of options", [*lines(*(f"{DRY} -expert {x}" for x in (*EXPERTS, "none.txt", "s1", "x.one -expert x.blank")), "-expert none.txt --bogus", "--sd more --s s1 --lh --dontrun -expert x.one", f"-expert x.twice {DRY}", "--sd more --s s1 --rh --dontrun"),
        *(f"SUBJECTS_DIR=@D FREESURFER_HOME=fs {v} TZ=UTC {DRY}" for v in ("FREESURFER=v8", "FREESURFER=none", "FREESURFER=nowhere", "FREESURFER=v8 FS_V8_XOPTS=0", "FS_V8_XOPTS=0", "FS_V8_XOPTS=", "FS_V8_XOPTS=00", "FREESURFER=v8 FS_V8_XOPTS=-2", "FS_V8_XOPTS=2", "FS_V8_XOPTS=x", "FS_V8_XOPTS=0x", "FREESURFER=v8 FS_V8_XOPTS=2")),
        f"SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=none TZ=UTC {DRY} --josa", "SUBJECTS_DIR=@D FREESURFER_HOME=fs FS_V8_XOPTS=x TZ=UTC --s nobody", f"SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=v8 {EXACT} TZ=UTC {S} --lh --dontrun {AT}"]),
    "log": ("where the log goes and what it holds", [*lines(*(f"{DRY} --log {x}" for x in ("my.log", "@D/my.log", "none/my.log", "at", "old.log --nolog", "old.log")), "--s s1 --dontrun --nolog --log my.log"), f"PBS_JOBID=7 SLURM_JOB_ID=8.a {lines(DRY)[0]}", f"PBS_JOBID= {lines(DRY)[0]}",
        f"SUBJECTS_DIR=@D FREESURFER_HOME=fs FREESURFER=fs TZ=America/New_York {DRY}"]),
    "runs": ("small registrations worked out as FreeSurfer does, and their links", [f"{EXACT} {x}" for x in (*lines(f"{S} {AT}", f"{S} --rh {AT} --usenoneg --nolog", f"--s s1 --long done {AT} --lh", f"--s late {AT}", f"--s half {AT} --lh", f"--s bad {AT}", f"--s bare {AT}",
        f"{S} --rh {AT} --log my.log", f"{S} --rh {AT} --log at/my.log", f"{S} --rh {AT} --log @D/at/my.log", f"{S} --sd . {AT}", f"{S} --josa --lh", f"{S} --lh {AT} --threads x", f"{S} --lh {AT} --threads 0"), *(f"{v} {lines(f'{S} --lh {AT}')[0]}" for v in ("FS_GII=.gii", "FS_TIME_ALLOW=0", "FSTIME_LOAD=0", "HOME=/tmp", "HOME=@D", "HOME=@D/s1 OMP_NUM_THREADS=1")))] + lines(f"{S} --lh --tif-path at --tif-name none.tif")),
}  # fmt: skip
#: Lines whose registration is recon-all's own (by default larmorx's sphere is another, as near as FreeSurfer's are to each other), or that end
#: inside `mris_register`: the script's own lines, the status and the names of the files are compared, `reproduce`'s spheres too.
LOOSE = lines(f"{S} {AT}", f"{S} --lh {AT} --threads 2", f"--s s1 --long done {AT} --threads 3", f"--sd more {S} --lh {AT}", f"{S} --lh {AT} -expert x.one", f"{S} --lh --tif-path s1/surf --tif-name curv", f"{S} --lh --tif-path at --tif-name none", f"--s done --force {AT} --rh")  # fmt: skip


#: What `mris_register` says, from its first line to its last (or to how it failed).
SAID = re.compile(r"(?ms)^using smoothwm curvature.*?(?=^FSRUNTIME@|^Command |^larmorx: )")


def steady(text: str) -> str:
    return register.mask(mask(text)).replace("\0", "")


def hide(text: str) -> str:
    """The script's lines, and `mris_register`'s without its times, sorted: where its two streams meet in one pipe is not compared."""
    return SAID.sub(lambda m: "".join(sorted(m[0].splitlines(True))), steady(text))


def hide_all(text: str) -> str:
    """The script's lines alone."""
    return SAID.sub("[mris_register]\n", steady(text))


def loose(line: str, at: Kept) -> str:
    """What differs in a line of :data:`LOOSE` (nothing: empty)."""
    r = run(PROGRAM, line, at, hide_all)
    wrong = []
    for who, mine, said in (("reproduce", r.reproduce, r.said), ("default", r.default, r.named)):
        corrected = who == "default" and [d for d in ids(said) if d not in NO_CHANGE]
        if mine[0] != r.theirs[0] and not corrected:
            wrong.append(f"{who}: {first_difference(mine, r.theirs)}")
        names = [
            k for k in sorted({*mine[1], *r.theirs[1]}) if (k in mine[1]) != (k in r.theirs[1])
        ]
        if names and not corrected:
            wrong.append(f"{who}: files {names}")
        spheres = [
            k for k in r.theirs[1] if k.endswith(".sphere.reg") and mine[1].get(k) != r.theirs[1][k]
        ]
        if spheres and who == "reproduce":
            wrong.append(f"{who}: {spheres} differ")
    return "; ".join(wrong)


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    # (options from files end inside the program with `reproduce`, FS-2138: such lines are run dry)
    more = ["--lh", "--rh", "--threads 1", f"--long {one('done', 's1', 'nobody', 'late')}", "--usenoneg", "--force", "--no-force", "--dontrun", f"-expert {one(*EXPERTS)} --dontrun", f"--log {one('my.log', '@D/my.log', 'at/x.log')}", "--nolog", "--tmp x", "--josa --dontrun", f"--sd {one('.', '@D', 'more --dontrun')}", one("--cleanup", "-bogus", "--o y")]  # fmt: skip
    chosen = rng.choice(len(more), rng.integers(0, 5), replace=False)
    words = [
        f"--s {one('s1', 's1', 'done', 'late', 'half', 'bad', 'bare')}",
        AT,
        *(more[k] for k in chosen),
    ]
    return f"{EXACT} {lines(' '.join(str(w) for w in rng.permutation(words)))[0]}"


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (10, 1), "standard": (120, 2)},
    draw,
    {"mask": hide, "memory": ("FS-2510",)},
)


def opened(made: Callable[[Path], None], hide: Callable[[str], str] = hide) -> contextlib.AbstractContextManager[Kept]:  # fmt: skip
    return subject(made, NEWER, hide)


# ---------------------------------------------------------------- recon-all's step on the recorded heads

SURFACES = ("curv", "sulc", "smoothwm", "sphere", "inflated.H")
#: What of a log is the machine's: `ls`'s line, the system's, the build.
MACHINE = re.compile(r"(?m)^(-rwx|Linux |freesurfer-linux|cd |cwd ).*\n")


def copied(head: Path, to: Path) -> Path:
    """What the step reads of a head, in a folder of its own."""
    at = to / head.name
    for part in ("surf", "scripts"):
        (at / part).mkdir(parents=True)
    for side in ("lh", "rh"):
        for name in SURFACES:
            if (one := head / "surf" / f"{side}.{name}").is_file():
                shutil.copy2(one, at / "surf" / one.name)
    return at


def run_head(head: Path, mode: str, threads: int, checks: CheckList) -> None:
    """recon-all's step again: with ``reproduce`` the spheres it kept, bit for bit; by default spheres as near as `mris_register`'s record
    judges them; the links, every line of the log that is the script's."""
    words, log = recorded_log(head, PROGRAM)
    words[words.index("--threads") + 1] = str(threads)
    home = freesurfer_env()["FREESURFER_HOME"]
    words = [f"{home}/average" if w.endswith("/8.2.0/average") else w for w in words]
    with folder(lambda where: None) as at:
        mine = copied(head, at.where)
        if "--long" in words:
            base = head.parent / words[words.index("--long") + 1]
            # (the sphere it starts from is the base's, and `mris_register` reads the folds beside it)
            copied(base, at.where)
            for side in ("lh", "rh"):
                shutil.copy2(base / "surf" / f"{side}.sphere.reg", at.where / base.name / "surf")
        env = {"SUBJECTS_DIR": str(at.where), "FREESURFER_HOME": home, "FREESURFER": home, "TZ": "UTC"}  # fmt: skip
        begun = time.perf_counter()
        (code, out, err), named = larmorx(PROGRAM, words, mine / "scripts", env, mode)
        seconds = time.perf_counter() - begun
        checks(f"{mode}, {threads} threads", code == 0, metric="s", value=round(seconds, 1), threshold="reported", detail="" if code == 0 else (out + err)[-300:])  # fmt: skip
        if code:
            return
        kept = [f"scripts/{p.name}" for p in (mine / "scripts").glob("*.log")]
        said = (mine / kept[0]).read_text(encoding="utf-8").replace(str(at.where), str(head.parent))
        then, now = f"hreads {recorded_threads(log)} ", f"hreads {threads} "
        log = log.replace(then, now).replace(
            f"hours{then[6:-1]} threads", f"hours {threads} threads"
        )
        theirs, ours = (lines_of(t.replace(f"{home}/", "")) for t in (log, said))
        first = next((f"{a!r} / {b!r}" for a, b in zip(ours, theirs, strict=False) if a != b), "")
        checks(f"{mode}: the log's lines", ours == theirs, detail=first or f"{len(ours)} / {len(theirs)} lines")  # fmt: skip
        for side in ("lh", "rh"):
            link = mine / "surf" / f"{side}.fsaverage.sphere.reg"
            checks(f"{mode}: {link.name}", link.is_symlink() and os.readlink(link) == f"{side}.sphere.reg")  # fmt: skip
            made, was = (d / "surf" / f"{side}.sphere.reg" for d in (mine, head))
            if mode == "reproduce":
                same = register.told(made.read_bytes())[0] == register.told(was.read_bytes())[0]
                checks(f"{mode}: {side}.sphere.reg, bit for bit", same, detail=", ".join(sorted(set(ids(named)))))  # fmt: skip
            else:
                near(made, was, head, side, checks)


def lines_of(log: str) -> list[str]:
    """The script's own lines of a log, without the machine's."""
    return [line for line in MACHINE.sub("", hide_all(log)).splitlines() if line]


def recorded_threads(log: str) -> str:
    found = re.search(r"--threads (\d+)", log)
    return found[1] if found else "1"


def near(made: Path, was: Path, head: Path, side: str, checks: CheckList) -> None:
    """The judgement of `mris_register`'s own record (:func:`freesurfer_register.run_near`)."""
    import nibabel.freesurfer as nf

    (x, f), (y, g) = nf.read_geometry(made), nf.read_geometry(was)
    checks(f"{side}: the same faces", bool((f == g).all()))
    u, v = (a / np.linalg.norm(a, axis=1, keepdims=True) for a in (x, y))
    far = float(np.arccos(np.clip((u * v).sum(1), -1, 1)).mean() * 100)
    two = f"{head.parent.parent.name}/{side}" == register.TWO
    most = register.FAR_TWO if two else register.FAR
    checks(f"{side}: mean distance along the sphere", far <= most, metric="mm", value=far, threshold=most)  # fmt: skip


def run_loose(checks: CheckList) -> None:
    with opened(fill, hide_all) as at:
        wrong = [f"{line!r}: {w}".replace(str(at.where), "<DIR>") for line in LOOSE if (w := loose(line.replace(HERE, str(at.where)), at))]  # fmt: skip
    checks(f"{len(LOOSE)} lines: the script's lines, the files", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:2000])  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [*LINES.cases(tier), Case("without-freesurfer", "lines", "the atlases from larmorx's data cache", ("alone", "")), Case("calls", "lines", "recon-all's own call on small spheres, and ends inside the program", ("loose", ""))]  # fmt: skip
    heads = [h for h in recorded() if any((h / "scripts").glob("rca-surfreg*.log"))]
    # (the smallest first; with one thread and with four FreeSurfer has the same files)
    heads = [h for h in heads if not h.parent.parent.name.endswith("-1thread")]
    heads.sort(key=lambda h: (h / "surf" / "rh.sphere").stat().st_size)
    what = "recon-all's step on a recorded head"
    for k, head in enumerate(heads[: 1 if tier == "smoke" else None]):
        name = head.parent.parent.name
        out.append(Case(f"head-{name}", "recorded", what, ("head", (os.fspath(head), "fix"))))
        # (worked out operation by operation: minutes)
        if tier != "smoke" and k in (0, len(heads) // 2):
            out.append(Case(f"exact-{name}", "recorded", f"{what}, with reproduce", ("head", (os.fspath(head), "reproduce"))))  # fmt: skip
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "loose":
        run_loose(checks)
    elif kind == "head":
        run_head(Path(what[0]), what[1], 4, checks)
    elif kind == "alone":
        atlases = [f"average/{side}.folding.atlas.acfb40.noaparc.i12.2016-08-02.tif" for side in ("lh", "rh")]  # fmt: skip
        made = [f"s1/surf/{side}.sphere.reg" for side in ("lh", "rh")]
        without_freesurfer(checks, LINES, opened, "--s s1 --threads 2", atlases, made)
    else:
        run_lines(case, checks, LINES, opened)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values()) + len(LOOSE)
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification; the registration by a neural network, `--josa`, up to its command) and "
        "drawn ones on small made subjects, and recon-all's step on the recorded heads.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer rca-surfreg: the clean room",
        tool="larmorx freesurfer rca-surfreg (the clean room, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's rca-surfreg, run beside larmorx in a folder made for the case; recon-all's own files",
        thresholds=[
            ("exit status, standard output, standard error, the files and links, the log", "identical with `reproduce`; where `mris_register`'s two streams meet in one pipe, its lines as a set"),
            ("the default", "identical but for FS-01's byte 0, or the defect named"),
            ("recon-all's step with `reproduce`", "every coordinate and face of the spheres it kept, every line of the script's log"),
            ("recon-all's step by default", "the same lines of the log; spheres as near to FreeSurfer's as the record of `mris_register` asks (2.89 mm on average; 5 mm on the one hemisphere where FreeSurfer's own runs end in two places)"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean room was written from `specs/rca-surfreg.md` and runs of FreeSurfer's script, which was never opened.",
        highlights=highlights,
    )  # fmt: skip
