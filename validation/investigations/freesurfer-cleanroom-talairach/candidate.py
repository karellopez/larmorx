#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""The Talairach clean room judged by the decided rule (``specs/freesurfer-talairach.md`` §6.3).

The clean room's program (``candidate/``, built with ``cargo build --release``) runs on the same
inputs as FreeSurfer's runs of ``probe.py heads`` (the recorded ``orig_nu.mgz``, the input band
``p1..p6``, the header band ``m1..m6``) and ``probe.py cases`` (the RAS voxel order), and each
result is compared with FreeSurfer's run on the same input.

    python -P candidate.py reference   # FreeSurfer's blurred images, last t4 and voxel maps (item 5)
    python -P candidate.py trial       # items 1 to 9 -> results/candidate.json, the verdict
    python -P candidate.py cases       # the command-line and synthetic cases -> candidate-cases.json
    python -P candidate.py time        # both programs in turns -> results/candidate-time.json

``--program`` names the built program (default: this checkout's ``target/release``); a program named
``larmorx`` is run as ``larmorx freesurfer talairach_avi``.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import probe  # noqa: E402

PROGRAM = HERE.parents[2] / "target" / "release" / "fs-talairach-candidate"
#: The seven runs per head (§6.3 item 1).
RUNS = ("recorded", "p1", "p2", "p3", "p4", "p5", "p6")
MOVES = ("m1", "m2", "m3", "m4", "m5", "m6")
#: The limits (§6.3 items 3 to 6).
MEAN_MM, P95_MM, ETIV_MEAN = 0.2, 0.5, 0.005
RUN_P95_MM, RUN_ETIV = 1.0, 0.01
BLUR_REL, MAP_ABS, FOLLOW_MM = 1e-4, 1e-4, 0.01
LTA = "talairach.auto.xfm.lta"


def candidate(program: Path, mri: Path, out: Path, *extra: str, threads: int = 1) -> dict:
    """The clean room on ``mri/orig_nu.mgz`` (or the volume ``mri``), its files in ``out``, as
    recon-all calls the step."""
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    source = mri / "orig_nu.mgz" if mri.is_dir() else mri
    os.symlink(source, out / source.name)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": str(out)}
    if program.stem == "larmorx":  # the command, with FreeSurfer's own atlas folder
        env["FREESURFER_HOME"] = str(probe.fs_home())
        head = [str(program), "--n-threads", str(threads), "freesurfer", "talairach_avi"]
    else:
        head = [str(program), "--n-threads", str(threads), "--atlases", str(probe.fs_home() / "average")]  # fmt: skip
    argv = [*head, *extra, "--i", source.name, "--xfm", "transforms/talairach.auto.xfm"]
    t0, r0 = time.monotonic(), resource.getrusage(resource.RUSAGE_CHILDREN)
    done = subprocess.run(argv, cwd=out, env=env, capture_output=True, text=True, timeout=600)
    r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
    return {"status": done.returncode, "stdout": done.stdout, "stderr": done.stderr,
            "seconds": round(time.monotonic() - t0, 3),
            "cpu_seconds": round(r1.ru_utime + r1.ru_stime - r0.ru_utime - r0.ru_stime, 3),
            "transforms": out / "transforms"}  # fmt: skip


def xfm(folder: Path) -> np.ndarray:
    return probe.read_xfm(folder / "talairach.auto.xfm")


# ---------------------------------------------------------------- the forms (items 4 and 9)


def masked(text: str) -> str:
    """``text`` with its numbers replaced by their form (decimals, exponent), its dates and file
    names by a mark."""
    text = re.sub(r"(Started|Ended  ) at .*", r"\1 at <date>", text)
    text = re.sub(r"(filename = |mv -f ).*", r"\1<path>", text)
    return re.sub(
        r"-?\d+\.(\d+)(e[+-]\d\d)?", lambda m: f"<{len(m[1])}{'e' if m[2] else ''}>", text
    )


def forms(mine: Path, official: Path, stdout: str, official_stdout: str) -> dict:
    """Whether each output has FreeSurfer's form: the same text but for the numbers' values, the
    dates and the paths; the log's MUST lines (§5 items 1, 3 and 4)."""
    out = {}
    for name in ("talairach.auto.xfm", LTA, probe.VOX2VOX):
        a, b = (masked(re.sub(r" +", " ", (d / name).read_text())) for d in (mine, official))
        out[name] = a == b
    out["columns"] = all(
        re.fullmatch(r"( *-?\d+\.\d{6}){3} *-?\d+\.\d{4}", row) and len(row) == 40
        for row in (mine / probe.VOX2VOX).read_text().splitlines()[3:]
    )
    out["stdout"] = masked(stdout) == masked(official_stdout)
    log = (mine / "talairach_avi.log").read_text().splitlines()
    ref = (official / "talairach_avi.log").read_text().splitlines()
    out["log_first_lines"] = (
        log[2].split() == ref[2].split() and log[3] == ref[3] and len(log) > 1000
    )
    out["log_last_lines"] = [masked(s) for s in log[-5:]] == [masked(s) for s in ref[-5:]]
    out["log_report"] = report_form(log) == report_form(ref)
    out["log_eta_lines"] = bool(re.fullmatch(r"eta,q \d\.\d{5} *\d+\.\d{5}", last_eta(log)))
    return out


def last_eta(log: list[str]) -> str:
    return next(s for s in reversed(log) if s.startswith("eta,q"))


def report_form(log: list[str]) -> list[str]:
    i = max(k for k, s in enumerate(log) if s.startswith("registration optimization eta report"))
    return [re.sub(r"-?\d+(?=\.)", "#", re.sub(r" +", " ", s)) for s in log[i : i + 7]]


def quality(log: Path) -> dict:
    """recon-all's QA of a log (black boxes): the twelve curvatures, ``eta`` and the score."""
    text = log.read_text()
    folder = probe.work() / "candidate" / "qa" / probe.sha256(log)[:16]
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "talairach_avi.log").write_text(text)
    awk = str(probe.fs_home() / "bin" / "extract_talairach_avi_QA.awk")
    a = probe.run(["awk", "-f", awk, "talairach_avi.log"], folder, "fs-talairach-cleanroom-qa",
                  inputs=[Path(awk)])  # fmt: skip
    q = probe.run(
        ["tal_QC_AZS", "talairach_avi.log"], folder, "fs-talairach-cleanroom-qa", inputs=[]
    )
    score = re.search(r"atlas_transform_error = (\S+)", q.text("stdout") + q.text("stderr"))
    first = a.text("stdout").splitlines()[0].split()
    return {"curvatures": [float(x) for x in first[:12]], "eta": float(first[12]),
            "atlas_transform_error": float(score[1]) if score else None}  # fmt: skip


# ---------------------------------------------------------------- item 5's reference


def first_steps(head: str) -> Path:
    return probe.work() / "candidate" / "first-steps" / head


def cmd_reference(args: argparse.Namespace) -> int:
    """FreeSurfer's chain on each head's recorded input, program by program: the blurred image, the
    last t4 and its voxel map are kept."""
    never = "a step-by-step probe: 4dfp images found by their roots, a t4 file updated in place"
    for head in args.heads or probe.HEADS:
        folder = first_steps(head)
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        shutil.copyfile(probe.subject_mri(head) / "orig_nu.mgz", folder / "orig_nu.mgz")
        for _label, argv in probe.chain():
            done = probe.run(argv, folder, "fs-talairach-cleanroom-steps", never=never)
            if done.returncode != 0:
                raise SystemExit(f"{head}: {argv[0]} exit {done.returncode}")
        keep = {"orig_nu.mgz", "talsrcimg_g11.4dfp.img", probe.T4, probe.VOX2VOX}
        same = probe.read_xfm(folder / "talairach.auto.xfm")
        official = probe.read_xfm(probe.xfm_of(head, "recorded"))
        for p in folder.iterdir():
            if p.name not in keep:
                p.unlink()
        print(f"{head}: chain = talairach_avi's transform {np.array_equal(same, official)}")
    return 0


def item5(program: Path, head: str) -> dict:
    folder = first_steps(head)
    out = folder / "mine.f32"
    subprocess.run([str(program), "--blurred", str(out), str(folder / "orig_nu.mgz")], check=True)
    mine = np.fromfile(out, dtype="<f4").reshape(256, 256, 256)
    out.unlink()
    official = np.fromfile(folder / "talsrcimg_g11.4dfp.img", dtype="<f4").reshape(256, 256, 256)
    # the rule asks for the voxels at least 16 from the faces; all of them are compared
    diff = float(np.abs(mine - official).max() / official.max())
    t4 = probe.read_t4(folder / probe.T4)
    text = subprocess.run([str(program), "--voxel-map", str(folder / "orig_nu.mgz"),
                           *(repr(float(v)) for v in t4[:3].ravel())],
                          check=True, capture_output=True, text=True).stdout  # fmt: skip
    v = np.array([[float(x) for x in r.split()] for r in text.splitlines()])
    vmax = float(np.abs(v - probe.read_vox2vox(folder / probe.VOX2VOX)).max())
    return {"blur_max_rel": diff, "voxel_map_max_abs": vmax,
            "ok": diff <= BLUR_REL and vmax <= MAP_ABS}  # fmt: skip


# ---------------------------------------------------------------- the trial


def cmd_trial(args: argparse.Namespace) -> int:
    program = args.program
    root = probe.work() / "candidate" / "runs"
    res: dict = {"heads": {}, "limits": {"mean_mm": MEAN_MM, "p95_mm": P95_MM, "etiv": ETIV_MEAN,
                 "run_p95_mm": RUN_P95_MM, "run_etiv": RUN_ETIV}}  # fmt: skip
    all_ok = True
    for head in args.heads or probe.HEADS:
        pts = probe.brain_points(head)
        rows: dict = {}
        for name in RUNS:
            theirs = probe.work() / "heads" / head / name / "mri"
            done = candidate(program, theirs, root / head / name)
            if done["status"] != 0:
                raise SystemExit(f"{head} {name}: exit {done['status']}: {done['stdout']}")
            t = done["transforms"]
            official_out = (theirs.parent / "run0.log").read_text()
            official_out = official_out.split("--- standard output\n")[1].split(
                "--- standard error"
            )[0]
            m = probe.measures(xfm(theirs / "transforms"), xfm(t), pts)
            f = forms(t, theirs / "transforms", done["stdout"], official_out)
            a, b = probe.afd(t / "talairach.auto.xfm"), probe.afd(probe.xfm_of(head, name))
            ok = (m["disp_p95_mm"] <= RUN_P95_MM and abs(m["etiv_rel"]) <= RUN_ETIV
                  and np.linalg.det(xfm(t)[:3, :3]) > 0 and a["ok"] == b["ok"] and all(f.values())
                  and done["stderr"] == "")  # fmt: skip
            rows[name] = {**m, "forms": f, "afd": a, "afd_freesurfer": b, "ok": bool(ok),
                          "quality": quality(t / "talairach_avi.log"),
                          "quality_freesurfer": quality(theirs / "transforms" / "talairach_avi.log")}  # fmt: skip
        mean = {k: float(np.mean([abs(r[k]) for r in rows.values()]))
                for k in ("disp_mean_mm", "disp_p95_mm", "etiv_rel")}  # fmt: skip
        own = xfm(root / head / "recorded" / "transforms")
        follow = {}
        for name in MOVES:
            theirs = probe.work() / "heads" / head / name / "mri"
            move = np.array(json.loads((theirs.parent / "MOVED.json").read_text())["move"])
            done = candidate(program, theirs, root / head / name)
            d = probe.measures(own @ np.linalg.inv(move), xfm(done["transforms"]), move @ pts)
            follow[name] = d["disp_max_mm"]
        steps = item5(program, head)
        verdict = {
            "item3": mean["disp_mean_mm"] <= MEAN_MM and mean["disp_p95_mm"] <= P95_MM
            and mean["etiv_rel"] <= ETIV_MEAN,
            "item4": all(r["ok"] for r in rows.values()),
            "item5": steps["ok"],
            "item6_header": max(follow.values()) <= FOLLOW_MM,
        }  # fmt: skip
        all_ok &= all(verdict.values())
        res["heads"][head] = {"runs": rows, "mean": mean, "header_band_max_mm": follow,
                              "first_steps": steps, "verdict": verdict}  # fmt: skip
        q, o = rows["recorded"]["quality"], rows["recorded"]["quality_freesurfer"]
        print(f"{head:22s} mean {mean['disp_mean_mm']:.4f} p95 {mean['disp_p95_mm']:.4f} mm, eTIV "
              f"{100 * mean['etiv_rel']:.4f} %; largest {max(r['disp_max_mm'] for r in rows.values()):.4f} mm; "
              f"header {max(follow.values()):.5f} mm; blur {steps['blur_max_rel']:.1e}, map "
              f"{steps['voxel_map_max_abs']:.1e}; {verdict}")  # fmt: skip
        print(f"    QA: eta {q['eta']} / {o['eta']}, error {q['atlas_transform_error']} / "
              f"{o['atlas_transform_error']}; {q['curvatures']} / {o['curvatures']}")  # fmt: skip
        bad = {
            n: [k for k, v in r["forms"].items() if not v] for n, r in rows.items() if not r["ok"]
        }
        if bad:
            print("    not ok:", bad)
    # the voxel order (item 6) and the threads (item 7), on one head
    head = "ds000005-sub-01"
    pts = probe.brain_points(head)
    own = xfm(root / head / "recorded" / "transforms") if (root / head).exists() else None
    if own is not None:
        case = probe.work() / "cases" / "ras_order"
        fixed = candidate(program, case / "in.mgz", root / head / "ras_fix")
        same = candidate(program, case / "in.mgz", root / head / "ras_reproduce",
                         "--upstream-defects", "reproduce")  # fmt: skip
        a = probe.measures(own, xfm(fixed["transforms"]), pts)
        b = probe.measures(xfm(case / "transforms"), xfm(same["transforms"]), pts)
        texts = {}
        for n in (1, 2, 3, 8):
            t = candidate(program, probe.work() / "heads" / head / "recorded" / "mri",
                          root / head / "threads", threads=n)["transforms"]  # fmt: skip
            log = re.sub(r"(?m)^(.* at |start time|end\t\ttime|[A-Z][a-z]{2} [A-Z][a-z]{2} ).*$", "",
                         (t / "talairach_avi.log").read_text())  # fmt: skip
            texts[n] = [
                (t / f).read_bytes() for f in ("talairach.auto.xfm", LTA, probe.VOX2VOX)
            ] + [log]
        res["ras_order"] = {
            "corrected_vs_conformed_max_mm": a["disp_max_mm"],
            "reproduced_vs_freesurfer": {k: b[k] for k in ("disp_mean_mm", "disp_p95_mm", "etiv_rel")},
            "notice": fixed["stderr"].splitlines()[:1],
            "ok": a["disp_max_mm"] <= FOLLOW_MM and b["disp_mean_mm"] <= MEAN_MM
            and b["disp_p95_mm"] <= P95_MM and abs(b["etiv_rel"]) <= ETIV_MEAN,
        }  # fmt: skip
        res["threads_identical"] = all(v == texts[1] for v in texts.values())
        all_ok &= res["ras_order"]["ok"] and res["threads_identical"]
        print("RAS order:", res["ras_order"])
        print("identical at 1, 2, 3 and 8 threads:", res["threads_identical"])
    res["verdict"] = "PASS" if all_ok else "FAIL"
    print("VERDICT", res["verdict"], "" if not args.heads else "(only the heads named)")
    if not args.heads:
        path = probe.RESULTS / "candidate.json"
        path.write_text(probe.scrub(json.dumps(res, indent=1, default=float)) + "\n")
    return 0 if all_ok else 1


# ---------------------------------------------------------------- the cases

#: Where the clean room differs from FreeSurfer on purpose (§8, §3.3): what differs.
EXPECTED = {
    "not_an_image": {"stdout": "FS-1731: the reason on standard output too"},
    "zeros": {"files": "FS-1732: no intermediate files in the current folder"},
    "atlas_missing": {"stdout": "which file is missing, before FreeSurfer's line",
                      "files": "FS-1732: no intermediate files in the current folder"},
    "ras_order": {"transform": "FS-1730: the conformed order, not a mirrored transform"},
    "small_32": {k: "FS-1733, FS-1730: random bytes in RAS order; every transform is meaningless"
                 for k in ("transform", "status", "stdout", "files")},
}  # fmt: skip


def cmd_cases(args: argparse.Namespace) -> int:
    """Every case of ``probe.py cases`` through the clean room: exit status, standard output (the
    dates and folders masked), the files left, the transform against FreeSurfer's of the case."""
    recorded = json.loads((probe.RESULTS / "cases.json").read_text())
    pts = probe.brain_points("ds000005-sub-01")
    root = probe.work() / "candidate" / "cases"
    out, bad = {}, 0
    for name in args.names or probe.CASES:
        theirs, folder = probe.work() / "cases" / name, root / name
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        for f in ("in.mgz", "absent.mgz"):
            if (theirs / f).exists():
                os.symlink(theirs / f, folder / f)
        argv = recorded[name]["argv"]
        env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "HOME": str(folder)}
        done = subprocess.run([str(args.program), "--n-threads", "1", "--atlases",
                               str(probe.fs_home() / "average"), *argv],
                              cwd=folder, env=env, capture_output=True, text=True, timeout=600)  # fmt: skip
        text = (probe.RESULTS / "cases" / f"{name}.txt").read_text()
        official = text.split("--- standard output\n")[1].split("--- standard error")[0]
        left = sorted(str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file())
        want_left = [f for f in recorded[name]["files"]]
        rec = {"status": done.returncode, "status_same": done.returncode == recorded[name]["status"],
               "stdout_same": masked(done.stdout) == masked(official),
               "files_same": left == want_left, "stderr": done.stderr.splitlines()[:2]}  # fmt: skip
        mine = next((folder / f for f in left if f.endswith(".xfm")), None)
        official_xfm = next((theirs / f for f in want_left if f.endswith(".xfm")), None)
        if mine and official_xfm:
            m = probe.measures(probe.read_xfm(official_xfm), probe.read_xfm(mine), pts)
            rec["vs_freesurfer"] = {k: m[k] for k in ("disp_mean_mm", "disp_p95_mm", "etiv_rel")}
            rec["transform_same"] = m["disp_mean_mm"] <= MEAN_MM and m["disp_p95_mm"] <= P95_MM
        why = EXPECTED.get(name, {})
        differs = [
            k for k in ("status", "stdout", "files", "transform") if not rec.get(f"{k}_same", True)
        ]
        unexpected = [k for k in differs if k not in why]
        rec["expected_differences"] = {k: why[k] for k in differs if k in why}
        bad += bool(unexpected)
        out[name] = rec
        shown = rec.get("vs_freesurfer", {}).get("disp_mean_mm")
        print(f"{name:22s} exit {done.returncode}  "
              f"{'' if shown is None else f'{shown:.4f} mm  '}"
              f"{'as FreeSurfer' if not differs else ('expected: ' if not unexpected else 'NOT: ') + ', '.join(differs)}")  # fmt: skip
        if unexpected:
            print(
                "   mine:",
                done.stdout[:300].strip(),
                left,
                "\n   official:",
                official[:300].strip(),
                want_left,
            )
    if not args.names:
        path = probe.RESULTS / "candidate-cases.json"
        path.write_text(probe.scrub(json.dumps(out, indent=1)) + "\n")
    print(f"{len(out)} cases, {bad} with an unexpected difference")
    return bad


# ---------------------------------------------------------------- the time


def cmd_time(args: argparse.Namespace) -> int:
    """FreeSurfer (one thread at any setting, §4.7) and the clean room at 1, 4 and 8 threads, in
    turns on one head; medians, and the machine's load meanwhile."""
    mri = probe.work() / "heads" / args.head / "recorded" / "mri"
    root = probe.work() / "candidate" / "time"
    times: dict[str, list] = {"freesurfer": [], "1": [], "4": [], "8": []}
    loads = []
    for _ in range(args.rounds):
        loads.append(os.getloadavg()[0])
        folder = root / "freesurfer"
        if folder.exists():
            shutil.rmtree(folder)
        (folder / "transforms").mkdir(parents=True)
        shutil.copyfile(mri / "orig_nu.mgz", folder / "orig_nu.mgz")
        t0, r0 = time.monotonic(), resource.getrusage(resource.RUSAGE_CHILDREN)
        probe.run(["talairach_avi", "--i", "orig_nu.mgz", "--xfm", "transforms/talairach.auto.xfm"],
                  folder, "fs-talairach-cleanroom-time", never="a timing")  # fmt: skip
        r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
        cpu = r1.ru_utime + r1.ru_stime - r0.ru_utime - r0.ru_stime
        times["freesurfer"].append((time.monotonic() - t0, cpu))
        for n in (1, 4, 8):
            d = candidate(args.program, mri, root / "mine", threads=n)
            times[str(n)].append((d["seconds"], d["cpu_seconds"]))
    out = {"head": args.head, "rounds": args.rounds, "load_1min": [round(x, 1) for x in loads]}
    for k, v in times.items():
        out[k] = {"elapsed_median": round(statistics.median(x[0] for x in v), 3),
                  "cpu_median": round(statistics.median(x[1] for x in v), 3)}  # fmt: skip
        print(k, out[k])
    print("load", out["load_1min"])
    (probe.RESULTS / "candidate-time.json").write_text(json.dumps(out, indent=1) + "\n")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("--program", type=Path, default=PROGRAM)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, fn in (("reference", cmd_reference), ("trial", cmd_trial)):
        p = sub.add_parser(name)
        p.add_argument("heads", nargs="*")
        p.set_defaults(fn=fn)
    p = sub.add_parser("cases")
    p.add_argument("names", nargs="*")
    p.set_defaults(fn=cmd_cases)
    p = sub.add_parser("time")
    p.add_argument("--head", default="ds000005-sub-01")
    p.add_argument("--rounds", type=int, default=5)
    p.set_defaults(fn=cmd_time)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    raise SystemExit(main())
