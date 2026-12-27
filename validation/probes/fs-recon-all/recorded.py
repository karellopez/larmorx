# SPDX-License-Identifier: Apache-2.0
"""recon-all's port against the recorded runs of FreeSurfer 8.2.0's: the calls of its programs and the
subject's folder before each.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example).

``steps`` (the six heads, three recordings each: classic with 4 threads and with 1, FreeSurfer 8's stream; a subject's two time
points, their base and one of them longitudinally; a run with a T2-weighted image): the
port runs recon-all for real, from the T1-weighted image, and each program it calls is played from the
recording (``oracles/freesurfer-8.2.0/runs/<run>/record``): its arguments, its folder and its environment must be
those of the recorded step, and every file of the subject's folder (recon-all's own included: the copies, the
links, ``touch/``, ``stats/``, ``scripts/``) must be what it was before that step; then the step's recorded outputs are
put in place. Large files are stood for by a line with their SHA-256 (three volumes that recon-all measures
are real). At the end the list of commands and the state are compared with the recording's.

``dontrun``: ``recon-all -dontrun``, the official script and the port, on a skeleton of each finished recorded subject
(every name, link and time; the small files real), for several calls: the two outputs and folders.

The subject has the recording's own absolute path: an empty work folder is mounted over the recording's
``subjects`` in a private mount namespace (``bwrap``), so nothing can be written into the recording.

    scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-recon-all/recorded.py steps [--only ds000005] [--json out.json]
"""

from __future__ import annotations

import argparse
import difflib
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from itertools import pairwise
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from check import EXAMPLE, FS_HOME, NEVER, freesurfer_env, oracle_cache, workspace  # noqa: E402

RUNS = workspace() / "oracles" / "freesurfer-8.2.0" / "runs"
# the volumes whose size recon-all asks for
REAL = ("mri/orig/001.mgz", "mri/rawavg.mgz", "mri/orig.mgz")
SMALL = 256 * 1024
# the programs recon-all runs without fs_time, which the recorder saw only by their files
UNSEEN = {
    "mri_mcadura_seg": ("mri/mca-dura.mgz",),
    "mri_vsinus_seg": ("mri/vsinus.mgz", "mri/vsinus.log", "stats/vsinus.stats"),
    "mri_entowm_seg": ("mri/entowm.mgz", "stats/entowm.stats"),
    "lta_convert": ("mri/transforms/talairach.xfm.lta",),
    "mri_mask": ("mri/brainmask.mgz",),
}
# recon-all's own records of the machine and the session, and the run's date
# (the registration's quality: the recorded session's language made awk read and write it with a comma,
# 0,00000: FS-1679), the logs that hold a run's times: the longitudinal scripts' own, and the correction's of -long (FS-2085)
OWN = {"scripts/recon-all.env", "touch/nu.touch", "mri/transforms/talairach_avi_QA.log",
       "scripts/rca-base-init.log", "scripts/rca-long-tp-init.log", "mri/orig_nu.log"}  # fmt: skip
# the recorder's own exclusions (its README), and what a run without the version files leaves
RECORDS = ("scripts/recon-all", "scripts/IsRunning", "scripts/lastcall", "scripts/build-stamp",
           "scripts/csurfdir", "tmp/", "trash/")  # fmt: skip
VOLUME_FLAGS = ["-autorecon1", "-autorecon2-volonly"]


def sha(p: Path) -> str:
    """The SHA-256 of a file, or the one its line stands for."""
    b = p.read_bytes()
    if b.startswith(b"sha256 "):
        return b.split()[1].decode()
    return hashlib.sha256(b).hexdigest()


def state_of(subject: Path) -> dict[str, str]:
    """Every file of the subject's folder with its SHA-256, links followed as the recorder does."""
    found = {}
    for top, _, files in os.walk(subject):
        for f in files:
            p = Path(top) / f
            name = str(p.relative_to(subject))
            if not name.startswith(RECORDS) and p.exists():
                found[name] = sha(p)
    return found


def differences(ours: dict[str, str], theirs: dict[str, str]) -> list[str]:
    rows = []
    for name in sorted(set(ours) | set(theirs)):
        if name in OWN or name.startswith(RECORDS):
            continue
        if name not in ours:
            rows.append(f"{name}: missing")
        elif name not in theirs:
            rows.append(f"{name}: not in the recording")
        elif ours[name] != theirs[name]:
            rows.append(f"{name}: another content")
    return rows


def put(record: Path, subject: Path, outputs: dict[str, str]) -> None:
    for name, digest in outputs.items():
        to = subject / name
        to.parent.mkdir(parents=True, exist_ok=True)
        blob = record / "blobs" / digest[:2] / digest
        if name in REAL or blob.stat().st_size <= SMALL:
            to.write_bytes(blob.read_bytes())
        else:
            to.write_text(f"sha256 {digest}\n")


def play(run: str, work: Path, prog: str, args: list[str]) -> int:
    """One call of a program: compared with the recording's next step, its outputs put in place."""
    record = RUNS / run / "record"
    steps = sorted((record / "steps").glob("*.json"))
    at = work / "at"
    k = int(at.read_text())
    step = json.loads(steps[k].read_text())
    while step["argv"][:1] == ["cp"]:
        # (recon-all's own copies, made for real here: the next step finds them)
        k += 1
        step = json.loads(steps[k].read_text())
    subject = place(run) / told(run, "subject")
    with (work / "calls").open("a") as out:
        if [prog, *args] != step["argv"]:
            line = " ".join([prog, *args])
            log = (work / "recon-all.log").read_text(errors="replace").splitlines()
            if prog == "mris_euler_number" and line in (x.strip() for x in log):
                # (recon-all looks at its output only; the recorded heads went on)
                print("total defect index = 0")
                print(f"unseen {prog}", file=out)
                return 0
            if prog not in UNSEEN:
                print(f"step {k + 1}: called {line!r}, recorded {step['argv']}", file=out)
                return 1
            between = {n: d for n, d in step["between"].items() if n in UNSEEN[prog]}
            if not between or line not in (x.strip() for x in log):
                print(f"step {k + 1}: {line!r} is not in the recorded log", file=out)
                return 1
            put(record, subject, between)
            print(f"unseen {prog}", file=out)
            return 0
        rows = []
        if os.getcwd() != step["cwd"]:
            rows.append(f"its folder is {os.getcwd()}, recorded {step['cwd']}")
        for name, value in step["env"].items():
            if os.environ.get(name) != value:
                rows.append(f"{name} is {os.environ.get(name)!r}, recorded {value!r}")
        rows += differences(state_of(subject), step["before"])
        print("\n".join([f"step {k + 1} {prog}: {len(rows)} differences", *rows]), file=out)
        put(record, subject, step["outputs"])
        for name in step["deleted"]:
            (subject / name).unlink(missing_ok=True)
    at.write_text(str(k + 1))
    return int(step["exit"])


def told(run: str, key: str) -> str:
    text = (RUNS / run / "RUN_INFO.txt").read_text()
    return next(x.split(": ", 1)[1] for x in text.splitlines() if x.startswith(f"{key}: "))


def place(run: str) -> Path:
    """The recording's ``subjects`` where it was made: some runs were recorded in another folder
    (``recording/<run>``) and moved to ``runs/`` afterwards, and their steps name the first."""
    step = json.loads(next((RUNS / run / "record" / "steps").glob("0001-*.json")).read_text())
    return Path(step["env"]["SUBJECTS_DIR"])


def inside(run: str, work: Path) -> list[str]:
    """The start of a command that runs with the work folder over the recording's ``subjects``. The
    recordings themselves can only be read there (a longitudinal run has links to other runs' subjects)."""
    subjects = place(run)
    (work / "tmp").mkdir(exist_ok=True)
    moved = [] if subjects.is_relative_to(RUNS) else ["--tmpfs", str(subjects.parents[1])]
    return ["bwrap", "--dev-bind", "/", "/", "--bind", str(work / "tmp"), "/tmp", "--ro-bind", str(RUNS), str(RUNS),
            *moved, "--bind", str(work / "subjects"), str(subjects), "--chdir", str(subjects), "--"]  # fmt: skip


def others(run: str, to: Path) -> None:
    """The links a longitudinal run has beside its own subject: its time points and its base."""
    for p in (RUNS / run / "subjects").iterdir():
        if p.is_symlink() and p.name != "fsaverage":
            (to / p.name).symlink_to(p.resolve())


def environment(run: str) -> dict[str, str]:
    """The recorded run's: FreeSurfer's variables, the thread counts of the session."""
    step = json.loads(next((RUNS / run / "record" / "steps").glob("0001-*.json")).read_text())
    e = step["env"]
    env = {k: e[k] for k in ("SUBJECTS_DIR", "FS_LICENSE", "FREESURFER_HOME") if k in e}
    env |= {"FREESURFER": env["FREESURFER_HOME"], "HOME": "/tmp", "USER": "probe", "LC_ALL": "C",
            "LANG": "C", "TZ": "UTC", "FS_DISABLE_LANG": "1", "PATH": "/usr/bin:/bin",
            "LARMORX_WORKSPACE": str(workspace())}  # fmt: skip
    if "FS_OMP_NUM_THREADS" in e:
        env["FS_OMP_NUM_THREADS"] = e["FS_OMP_NUM_THREADS"]
    return env


def commands(text: str) -> list[str]:
    """The list of commands, the titles without their dates."""
    lines = text.splitlines()
    # (the session's language decides the date's form)
    day = r"\s+(\w{3} \d+ \w{3} \d{4} [\d:]{8} \S+|\w{3} \w{3} +\d+ [\d:]{8} \S+ \d{4})\s*$"
    rows = [re.sub(day, "", x) if x.startswith("#") else x for x in lines]
    while rows and (not rows[-1] or rows[-1].startswith("#---")):
        rows.pop()
    return rows


def steps(run: str, root: Path) -> dict:
    """One recorded run, played."""
    work = root / run
    shutil.rmtree(work, ignore_errors=True)
    (work / "subjects").mkdir(parents=True)
    others(run, work / "subjects")
    name = told(run, "subject")
    recorded = RUNS / run / "subjects" / name / "scripts"
    shutil.copy(recorded / "recon-all.log", work / "recon-all.log")
    (work / "at").write_text("0")
    call = told(run, "command").split()[1:]
    player = [sys.executable, "-P", str(Path(__file__).resolve()), "play", run, str(work)]
    r = subprocess.run(
        [*inside(run, work), str(EXAMPLE), "played", str(len(player)), *player, *call],
        env=environment(run), capture_output=True, text=True, timeout=1800, check=False,
    )  # fmt: skip
    calls = (work / "calls").read_text().splitlines() if (work / "calls").exists() else []
    done = int((work / "at").read_text())
    list_ = work / "subjects" / name / "scripts" / "recon-all.cmd"
    ours = commands(list_.read_text() if list_.exists() else "")
    theirs = commands((recorded / "recon-all.cmd").read_text())
    bad = [x for x in calls if not re.match(r"step \d+ \S+: 0 differences$|unseen ", x)]
    # the state after the last step (the recording ends with one more, `final`, for it)
    after = sorted((RUNS / run / "record" / "steps").glob("*.json"))[done]
    after = json.loads(after.read_text())
    last = differences(state_of(work / "subjects" / name), after["before"])
    diff = list(difflib.unified_diff(theirs, ours, "recorded", "port", "", "", 0, ""))
    rows = bad + [f"at the end: {x}" for x in last] + diff
    if r.returncode != 0:
        end = [*r.stdout.splitlines()[-12:], *r.stderr.splitlines()[-5:]]
        rows = [f"status {r.returncode}", *end, *rows]
    out = {"run": run, "status": r.returncode, "steps": done, "next": after["argv"][0] if after["argv"] else "the end", "rows": rows,
           "unseen": sum(x.startswith("unseen") for x in calls), "commands": len(theirs)}  # fmt: skip
    shutil.rmtree(work)
    return out


def skeleton(run: str, to: Path) -> str:
    """The finished recorded subject with every name, link and time; its small files real."""
    name = told(run, "subject")
    home = RUNS / run / "subjects" / name
    for top, folders, files in os.walk(home):
        here = to / name / Path(top).relative_to(home)
        here.mkdir(parents=True, exist_ok=True)
        for f in files + [d for d in folders if (Path(top) / d).is_symlink()]:
            p, q = Path(top) / f, here / f
            if p.is_symlink():
                q.symlink_to(os.readlink(p))
                continue
            real = str(p.relative_to(home)) in REAL or p.stat().st_size <= SMALL
            q.write_bytes(p.read_bytes() if real else f"sha256 {f}\n".encode())
            s = p.stat()
            os.utime(q, ns=(s.st_atime_ns, s.st_mtime_ns))
    return name


# what sMRIPrep asks for step by step, whole streams, and everything made again
DONTRUN = [
    ["-all"],
    ["-all", "-force-update"],
    [
        "-autorecon-hemi",
        "lh",
        "-noparcstats",
        "-noparcstats2",
        "-noparcstats3",
        "-nohyporelabel",
        "-nobalabels",
    ],
    ["-cortribbon", "-parallel"],
    ["-autorecon-hemi", "rh", "-nohyporelabel"],
    ["-autorecon3"],
    [*VOLUME_FLAGS],
    [*VOLUME_FLAGS, "-force-update"],
    ["-autorecon1", "-noskullstrip", "-noT2pial", "-noFLAIRpial"],
    ["-autorecon2-volonly", "-openmp", "4"],
    ["-gcareg", "-canorm", "-careg", "-calabel", "-clean-aseg"],
    ["-autorecon1", "-clean-bm", "-clean-tal", "-3T"],
]


def changed(p: Path, run: str, name: Path) -> bool:
    """Whether a file is not the skeleton's any more (its time is the recording's)."""
    kept = RUNS / run / "subjects" / name
    return not kept.exists() or kept.stat().st_mtime_ns != p.stat().st_mtime_ns


def asked_for(run: str, name: str) -> list[str]:
    """The words that name the subject: as a base or a longitudinal time point where it is one."""
    words = told(run, "command").split()
    if "-base" in words:
        points = [w for a, b in pairwise(words) if a == "-tp" for w in (a, b)]
        return ["-base", name, *points]
    if "-long" in words:
        at = words.index("-long")
        return words[at : at + 3]
    return ["-s", name]


def dontrun(run: str, root: Path) -> dict:
    """``-dontrun`` on a finished subject: the official script and the port."""
    classic = "-v8" not in run[-3:]
    rows: list[str] = []
    n: Counter[str] = Counter()
    for k, flags in enumerate(DONTRUN):
        texts = []
        for who in ("official", "reproduce"):
            work = root / f"{run}-{k}-{who}"
            shutil.rmtree(work, ignore_errors=True)
            (work / "subjects").mkdir(parents=True)
            others(run, work / "subjects")
            name = skeleton(run, work / "subjects")
            call = [*asked_for(run, name), *flags, *(["-no-v8"] if classic else []), "-dontrun"]
            env = environment(run)
            if who == "official":
                env["PATH"] = f"{workspace() / FS_HOME / 'bin'}:{env['PATH']}"
                env["FS_LICENSE"] = freesurfer_env()["FS_LICENSE"]
                r = oracle_cache.run(
                    [*inside(run, work), "recon-all", *call],
                    env=env, cwd=work, timeout=900, runner="fs-recon-probe",
                    policy=oracle_cache.Policy(threads=1, family="freesurfer", never=NEVER),
                )  # fmt: skip
                rc, out, err = r.returncode, r.stdout_bytes, r.stderr_bytes
            else:
                r = subprocess.run(
                    [*inside(run, work), str(EXAMPLE.parents[1] / "larmorx-freesurfer"),
                     "--upstream-defects", who, "freesurfer", "recon-all", *call],
                    env=env, capture_output=True, timeout=900, check=False,
                )  # fmt: skip
                rc, out, err = r.returncode, r.stdout, r.stderr
            files = []
            for p in sorted((work / "subjects").rglob("*")):
                name_ = p.relative_to(work / "subjects")
                # (a kept copy's name ends with the minute it was made in)
                files.append("== " + re.sub(r"\.\d{10}$", ".<minute>", str(name_)))
                # (what the run wrote; the logs are the output once more, the environment is the shell's)
                own = re.match(r"recon-all.*\.(log|env|local-copy)", p.name)
                if p.is_file() and not p.is_symlink() and not own and changed(p, run, name_):
                    files += masked(p.read_bytes())
            texts.append([f"status {rc}", *masked(out), "--err", *masked(err), *files])
            shutil.rmtree(work)
        n["commands"] += sum(bool(re.match(r" \w", x)) for x in texts[0])
        same = texts[0] == texts[1]
        n["identical" if same else "DIFFERENT"] += 1
        if not same:
            rows.append(f"DIFFERENT {run} {' '.join(flags)}")
            rows += difflib.unified_diff(*texts, "official", "port", "", "", 1, "")
    if not n["commands"]:
        rows.append(f"{run}: no command was printed, nothing was compared")
    return {"run": run, "rows": rows, "counts": dict(n)}


def masked(raw: bytes) -> list[str]:
    """A text without its dates, times and names of the machine."""
    rows = []
    for line in raw.decode(errors="replace").splitlines():
        if line.startswith(("larmorx: ", "Linux ", "-rw", "@#@FS", "PROCESSID", "HOST ", "OS ")):
            continue
        line = re.sub(r"\w{3} \w{3} [ \d]\d \d\d:\d\d:\d\d \S+ \d{4}", "<date>", line)
        line = re.sub(r"tmp\.\w{6,10}\b", "tmp.<x>", re.sub(r"^pid \d+$", "pid <n>", line))
        rows.append(re.sub(r"((?:run-time-hours|RUNTIME_HOURS) )[\d.]+", r"\1<n>", line))
    return rows


def main() -> int:
    if sys.argv[1] == "play":
        return play(sys.argv[2], Path(sys.argv[3]), sys.argv[4], sys.argv[5:])
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("what", choices=("steps", "dontrun"))
    p.add_argument("--only", default="", help="runs whose name holds this text")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--json", type=Path)
    a = p.parse_args()
    runs = [r.name for r in sorted(RUNS.iterdir()) if a.only in r.name and (r / "record").is_dir()]
    if a.what == "dontrun":
        runs = [r for r in runs if not r.endswith("-1thread")]
    root = workspace() / "oracles" / "inputs" / "fs-recon-all" / f"recorded-{os.getpid()}"
    with ThreadPoolExecutor(a.jobs) as pool:
        all_ = list(pool.map(lambda r: (steps if a.what == "steps" else dontrun)(r, root), runs))
    shutil.rmtree(root, ignore_errors=True)
    bad = 0
    for r in all_:
        bad += bool(r["rows"])
        print({k: v for k, v in r.items() if k != "rows"}, "rows", len(r["rows"]))
        print("\n".join(r["rows"][:60]))
    print(f"runs {len(all_)}, with differences {bad}")
    if a.json:
        a.json.write_text(json.dumps(all_, indent=1))
    return int(bad > 0)


if __name__ == "__main__":
    raise SystemExit(main())
