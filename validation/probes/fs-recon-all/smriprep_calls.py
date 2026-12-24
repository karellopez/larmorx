# SPDX-License-Identifier: Apache-2.0
"""sMRIPrep's calls of recon-all one after the other on one subject, larmorx's against FreeSurfer's.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica's example).

sMRIPrep does not run ``recon-all -all``: it runs ``-autorecon1``, puts its own brain mask into the
subject, then ``-gcareg``, ``-autorecon2-volonly``, ``-autorecon-hemi`` for each hemisphere, ``-cortribbon``,
the hemispheres again and ``-autorecon3``, and before each call its ``ReconAll`` looks at the subject's files
and their times and adds ``-no<step>`` for every step whose files are there. This probe takes these calls
from sMRIPrep itself (its interface, its workflow's settings), once on a subject FreeSurfer's script works on
and once on larmorx's (``reproduce`` and the default), the programs of the steps replaced by the same stand-ins on both
sides (``tests/fs_recon/stand_in.rs``), and compares after every call: the command sMRIPrep asks for, the status,
the streams, every file of the subject and its mode. A program fails in some scenarios, and the calls start
again from the first, as when a user runs fMRIPrep again.

    scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-recon-all/smriprep_calls.py \\
        [--only 0,3] [--jobs 4] [--json out.json]
"""

from __future__ import annotations

import argparse
import difflib
import json
import os
import shlex
import shutil
import subprocess
import sys
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from check import EXAMPLE, NEVER, example, modes, stand_ins, status_of  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

HEMI_FLAGS = ["-noparcstats", "-noparcstats2", "-noparcstats3", "-nohyporelabel", "-nobalabels"]
SUBJECT = "sub-01"


def calls(d: Path, given: dict) -> list[tuple[str, dict]]:
    """sMRIPrep's nodes in the order of its workflow (init_surface_recon_wf, init_autorecon_resume_wf)."""
    first = {"directive": "autorecon1", "openmp": 4, "T1_files": [str(d / f) for f in given["T1"]]}
    use = {}
    if given.get("T2"):
        first["T2_file"] = str(d / given["T2"])
        use = {"use_T2": True}
    if given.get("FLAIR"):
        first["FLAIR_file"] = str(d / given["FLAIR"])
        use = {"use_FLAIR": True}
    if given.get("hires"):
        first |= {"hires": True, "mris_inflate": "-n 50"}
    if given.get("flags"):
        first["flags"] = given["flags"]
    hemi = {"directive": "autorecon-hemi", "openmp": 4}
    return [
        ("autorecon1", first),
        ("inject", {}),
        ("gcareg", {"steps": ["gcareg"], "openmp": 4}),
        ("autorecon2_vol", {"directive": "autorecon2-volonly", "openmp": 4}),
        ("autorecon_surfs0", hemi | {"flags": HEMI_FLAGS, "hemi": "lh"}),
        ("autorecon_surfs1", hemi | {"flags": HEMI_FLAGS, "hemi": "rh"}),
        ("cortribbon", {"steps": ["cortribbon"], "parallel": True} | use),
        ("parcstats0", hemi | {"flags": ["-nohyporelabel"], "hemi": "lh"}),
        ("parcstats1", hemi | {"flags": ["-nohyporelabel"], "hemi": "rh"}),
        ("autorecon3", {"directive": "autorecon3", "openmp": 4}),
    ]


SCENARIOS: list[dict] = [
    {"T1": ["v/one.mgz"]},
    {"T1": ["v/one.mgz"], "v8": True},
    {"T1": ["v/one.mgz", "v/two.mgz"]},
    {"T1": ["v/one.mgz"], "T2": "v/two.mgz"},
    {"T1": ["v/one.mgz"], "T2": "v/two.mgz", "v8": True},
    {"T1": ["v/one.mgz"], "FLAIR": "v/two.mgz"},
    {"T1": ["v/one.mgz"], "hires": True},
    {"T1": ["v/one.mgz"], "hires": True, "v8": True},
    {"T1": ["v/one.mgz"], "flags": ["-cw256"]},
    # the whole again on the finished subject
    {"T1": ["v/one.mgz"], "rounds": 2},
    {"T1": ["v/one.mgz"], "T2": "v/two.mgz", "rounds": 2, "v8": True},
]
# a program fails in the first round; the second goes on
SCENARIOS += [
    {"T1": ["v/one.mgz"], "fail": f, "rounds": 2, "v8": k % 3 == 2}
    for k, f in enumerate(
        [
            "mri_nu_correct.mni 1 1",
            "mri_normalize 1 1",
            "mri_em_register 1 1",
            "mri_ca_normalize 1 1",
            "mri_ca_register 1 1",
            "mri_ca_label 1 1",
            "mri_segment 1 1",
            "mri_fill 1 1",
            "mri_tessellate 2 1",
            "mris_fix_topology 1 1",
            "mris_sphere 3 1",
            "rca-surfreg 1 1",
            "mris_register 2 1",
            "mris_place_surface 3 1",
            "mris_ca_label 2 1",
            "mris_volmask 1 1",
            "mris_anatomical_stats 3 1",
            "mri_surf2volseg 2 1",
            "mri_segstats 1 1",
            "mri_label2label 9 1",
        ]
    )
]


def command(where: Path, subjects: Path, inputs: dict) -> str:
    """The command sMRIPrep's interface asks for, in the node's folder."""
    from smriprep.interfaces.freesurfer import ReconAll

    where.mkdir(parents=True, exist_ok=True)
    os.chdir(where)
    if "steps" in inputs:
        from nipype.interfaces.base import Undefined

        inputs = {"directive": Undefined} | inputs
    node = ReconAll(**inputs)
    node.inputs.subjects_dir = str(subjects)
    node.inputs.subject_id = SUBJECT
    if "T1_files" in inputs:
        node._can_resume = False
    return node.cmdline


def environment(d: Path, side: str, top: Path, v8: bool) -> dict[str, str]:
    env = {
        "FREESURFER_HOME": str(d / "fsh"),
        "FREESURFER": str(d / "fsh"),
        "SUBJECTS_DIR": str(d / "subjects"),
        "HOME": str(d),
        "LC_ALL": "C",
        "LANG": "C",
        "TZ": "UTC",
        "USER": "probe",
        "FS_DISABLE_LANG": "1",
        "OMP_NUM_THREADS": "1",
        "PATH": "/usr/bin:/bin",
        "FS_V8_XOPTS": "1" if v8 else "0",
    }
    if side == "official":
        home = workspace() / FS_HOME
        for part in ("bin", "python"):
            (d / "fsh" / part).symlink_to(home / part)
        env["PATH"] = f"{stand_ins(top, home / 'bin')}:{home / 'bin'}:{env['PATH']}"
        env["FS_LICENSE"] = freesurfer_env()["FS_LICENSE"]
    return env


def run(side: str, top: Path, d: Path, where: Path, env: dict[str, str], cmd: list[str]) -> tuple:
    (top / "tmp").mkdir(exist_ok=True)
    box = ["bwrap", "--dev-bind", "/", "/", "--bind", str(top / "tmp"), "/tmp"]
    box += ["--chdir", str(where), "--"]
    env = env | {"PWD": str(where)}
    if side == "official":
        r = oracle_cache.run(
            [*box, *cmd],
            env=env, cwd=where, timeout=1200, runner="fs-recon-probe",
            policy=oracle_cache.Policy(threads=1, family="freesurfer", never=NEVER),
        )  # fmt: skip
        return r.returncode, r.stdout_bytes, r.stderr_bytes
    r = subprocess.run(
        [*box, str(EXAMPLE), "call", str(d), side, *cmd[1:]],
        env=env, cwd=where, capture_output=True, timeout=1200, check=False,
    )  # fmt: skip
    return r.returncode, r.stdout, r.stderr


def inject(d: Path) -> None:
    """sMRIPrep's own brain mask, once (niworkflows' inject_skullstripped: two names of one file)."""
    mri = d / "subjects" / SUBJECT / "mri"
    if not mri.exists():
        return
    auto, mask = mri / "brainmask.auto.mgz", mri / "brainmask.mgz"
    if not auto.exists():
        auto.write_text("sMRIPrep's brain\n")
    if not mask.exists():
        os.link(auto, mask)


def play(k: int, side: str, root: Path, uname: str) -> list[dict]:
    """A scenario on one side: what each call was and left."""
    given = SCENARIOS[k]
    # (sMRIPrep takes a step's flag for given when its text is anywhere in the command, in a folder's
    # name too: no "-fix" here)
    top = root / f"{k}{side[0]}"
    shutil.rmtree(top, ignore_errors=True)
    d = top / "case"
    d.mkdir(parents=True)
    # (the fixture with the average subject and its labels)
    example("inputs", "last-runs", "3", str(d))
    (d / "fail.txt").write_text(given.get("fail", "") + "\n")
    env = environment(d, side, top, given.get("v8", False))
    rows = []
    for again in range(given.get("rounds", 1)):
        for node, inputs in calls(d, given):
            if node == "inject":
                inject(d)
                continue
            where = d / "work" / node
            line = command(where, d / "subjects", inputs)
            rows.append({"node": f"{node} ({again + 1})", "line": line.replace(str(d), "<D>")})
            if line.startswith("echo "):
                continue
            rc, out, err = run(side, top, d, where, env, shlex.split(line))
            (top / "out").write_bytes(out)
            (top / "err").write_bytes(err)
            hidden = [(d / "fsh" / part) for part in ("bin", "python")]
            links = [(p, p.readlink()) for p in hidden if p.is_symlink()]
            for p, _ in links:
                p.unlink()
            files = [str(d), str(status_of(rc)), str(top / "out"), str(top / "err")]
            rows[-1]["text"] = example("outcome", *files, uname)
            rows[-1]["modes"] = modes(d)
            rows[-1]["status"] = status_of(rc)
            rows[-1]["notices"] = example("notices", str(top / "err")).split()
            for p, to in links:
                p.symlink_to(to)
            if status_of(rc) != 0:
                # (nipype stops the workflow; the next round is the user's next run)
                break
        # what went wrong is repaired
        (d / "fail.txt").write_text("\n")
    os.chdir(root)
    shutil.rmtree(top)
    return rows


def one(k: int, root: str, uname: str) -> dict:
    import logging

    logging.disable(logging.CRITICAL)
    rows = {side: play(k, side, Path(root), uname) for side in ("official", "reproduce", "fix")}
    found = []
    notices: Counter[str] = Counter()
    for side in ("reproduce", "fix"):
        same = len(rows[side]) == len(rows["official"])
        # (the default goes on where a defect stops FreeSurfer: FS-1834)
        known = side == "fix" and any(r.get("notices") for r in rows[side])
        if not same and known:
            notices["more calls than FreeSurfer's"] += 1
        elif not same:
            found.append(f"{side}: {len(rows[side])} calls, FreeSurfer {len(rows['official'])}")
        for a, b in zip(rows["official"], rows[side], strict=False):
            for what in ("line", "status", "modes", "text"):
                if a.get(what) == b.get(what):
                    continue
                if known and b.get("notices"):
                    notices.update(b["notices"])
                    if what == "status":
                        break
                    continue
                lines = [str(x.get(what)).splitlines() for x in (a, b)]
                diff = list(difflib.unified_diff(*lines, "official", side, "", "", 1, ""))
                found.append(f"{side}: {a['node']}: {what}\n" + "\n".join(diff[:24]))
                break
    return {
        "k": k,
        "scenario": SCENARIOS[k],
        "calls": len(rows["official"]),
        "stopped": sum(r.get("status", 0) != 0 for r in rows["official"]),
        "nothing to do": sum(r["line"].startswith("echo ") for r in rows["official"]),
        "lines": [r["line"] for r in rows["official"]],
        "different": found,
        "notices": dict(notices),
    }


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("--only", help="scenario numbers, separated by commas")
    p.add_argument("--jobs", type=int, default=4)
    p.add_argument("--json", type=Path)
    a = p.parse_args(argv)
    wanted = [int(k) for k in a.only.split(",")] if a.only else range(len(SCENARIOS))
    # (nipype reads FreeSurfer's version when it is imported)
    os.environ["FREESURFER_HOME"] = str(workspace() / FS_HOME)
    root = workspace() / "oracles" / "inputs" / "fs-recon-all" / f"smriprep-{os.getpid()}"
    root.mkdir(parents=True)
    uname = subprocess.run(["uname", "-a"], capture_output=True, text=True).stdout.strip()
    os.umask(0o077)
    with ProcessPoolExecutor(a.jobs) as pool:
        rows = list(pool.map(one, wanted, *zip(*[(str(root), uname)] * len(wanted), strict=True)))
    shutil.rmtree(root, ignore_errors=True)
    for r in rows:
        what = {k: v for k, v in r["scenario"].items() if v}
        print(
            f"{r['k']} {what}: {r['calls']} calls, {r['stopped']} stopped, {r['nothing to do']} with nothing to do"
        )
        for f in r["different"]:
            print(f"DIFFERENT {f}")
    total = Counter()
    for r in rows:
        total.update({k: r[k] for k in ("calls", "stopped", "nothing to do")})
    bad = sum(bool(r["different"]) for r in rows)
    print(f"scenarios {len(rows)}, {dict(total)}, different {bad}")
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1))
    return int(bad > 0)


if __name__ == "__main__":
    raise SystemExit(main())
