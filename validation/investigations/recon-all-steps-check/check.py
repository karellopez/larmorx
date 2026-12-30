# SPDX-License-Identifier: Apache-2.0
"""specs/recon-all-steps.md against FreeSurfer 8.2.0's own `recon-all -dontrun`: every command the script shows must be one that the
text's §5 and §6 write (the text's own command lines, read as patterns), in the order of the text's steps; and every step's head.

    WORK=<a scratch folder> python -P check.py [a word of the calls' names]

The official script runs with `-dontrun` on made subjects (folders and empty files): seconds a call, no program of a step starts."""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve()
SPEC = HERE.parents[3] / "specs/recon-all-steps.md"
FS = Path(os.environ["OFFICIAL_FREESURFER"])
WORK = Path(os.environ["WORK"]) / "recon-all-steps-check"
PLACES = {
    "<x>": r"(?: \S.*?)??", "<seed>": r"(?: --?seed \d+)?", "<hemi>": r"(?: -(?:lh|rh))?", "<cblum>": r"(?: -nocerebellum)?",
    "<flags>": r"(?: \S.*?)??", "<runs>": r"(?: \S+)+", "<h>": r"(?:lh|rh)", "<d>": r"\S+?", "<b>": r"\S+?", "<l>": r"\S+?", "<F>": r"\S+?", "<S>": r"\S+?", "<s>": r"\S+?", "<n>": r"\d+",
}  # fmt: skip


def pattern(text: str, options: bool = True) -> re.Pattern:
    """A command line of the text as a pattern: `[words]` may stand or not, `[a | b]` and `<a | b>` are one of them, `<name>` a word."""
    text = " ".join(text.split())
    at = 0

    def many(end: str) -> list[str]:
        """The alternatives up to `end`, each a pattern whose words begin with their blank."""
        nonlocal at
        out = [""]
        while at < len(text) and text[at] != end:
            if text.startswith(" | ", at):
                out.append("")
                at += 3
                continue
            blank = text[at] == " "
            at += blank
            space = " " if blank or (not out[-1] and end) else ""
            if text.startswith("...", at):
                at += 3
                out[-1] += "(?: .*)?"
            elif text[at] == "[" and not text.startswith("[0-9]", at):
                at += 1
                inner = many("]")
                at += 1
                out[-1] += f"(?:{'|'.join(inner)})?"
            elif text[at] == "<":
                close = text.index(">", at)
                name = text[at : close + 1]
                if " | " in name or name.startswith("<-"):
                    at += 1
                    inner = many(">")
                    at += 1
                    out[-1] += f"(?:{'|'.join(inner)})"
                else:
                    at = close + 1
                    if name.startswith("<x"):
                        name = "<x>"
                    own = PLACES.get(name, r"\S+")
                    if name == "<x>" and not options:  # (a call without expert options)
                        continue
                    out[-1] += own if own.startswith("(?: ") else space + own
            else:
                out[-1] += space + re.escape(text[at])
                at += 1
        return out

    return re.compile(many("")[0].strip(" "))


def readable(text: str, options: bool) -> re.Pattern | None:
    try:
        return pattern(text, options)
    except (ValueError, re.error):  # (a message, not a command)
        return None


def templates(options: bool) -> list[tuple[int, str, re.Pattern]]:
    spec = SPEC.read_text(encoding="utf-8")
    body = spec[spec.index("## 5. The steps") : spec.index("## 7. The error exit")]
    body = re.sub(r"<([^<>|]*);[^<>]*>", r"<\1>", body)  # (a place with its explanation)
    out, step = [], 0
    for piece in re.split(r"(?m)^(?=\*\*\d+[a.]|\*\*The end)", body):
        if m := re.match(r"\*\*(\d+)", piece):
            step = int(m[1])
        elif piece.startswith(
            "**The end"
        ):  # (§6 behind it: several steps in one point, so their order is not asked)
            step = 0
        out += [(step, t, readable(t, options)) for t in re.findall(r"`([^`]+)`", piece) if re.match(r"[A-Za-z][\w.-]*\s", t)]  # fmt: skip
    return out


def heads() -> set[str]:
    spec = SPEC.read_text(encoding="utf-8")
    body = re.sub(r"`[^`]*`", "", spec[spec.index("## 5. The steps") : spec.index("**The end.**")])
    return {re.sub(r"<[^>]*>", "*", " ".join(t.split())) for t in re.findall(r"(?<!\*)\*([^*\n][^*]*)\*(?!\*)", body)}  # fmt: skip


def run(name: str, args: list[str], make) -> tuple[int, str, list[str]]:
    d = WORK / name
    shutil.rmtree(d, ignore_errors=True)
    d.mkdir(parents=True)
    make(d)
    env = {
        "HOME": str(d), "PATH": f"{FS}/bin:{FS}/mni/bin:/usr/bin:/bin", "FREESURFER_HOME": str(FS), "FREESURFER": str(FS), "USER": "me", "FS_ALLOW_DEEP": "1",
        "FS_LICENSE": "/usr/local/freesurfer/license.txt", "SUBJECTS_DIR": str(d), "LC_ALL": "C", "LD_LIBRARY_PATH": ":/usr/local/cuda-5.0/lib64",
        "PERL5LIB": f"{FS}/mni/share/perl5",
    }  # fmt: skip
    r = subprocess.run(["recon-all", *args, "-dontrun"], cwd=d, env=env, capture_output=True, text=True, errors="replace", timeout=600)  # fmt: skip
    subject = next((d / args[i + 1] for i, a in enumerate(args) if a in ("-s", "-base")), None)
    if "-long" in args:
        i = args.index("-long")
        subject = d / f"{args[i + 1]}.long.{args[i + 2]}"
    logs = sorted((subject / "scripts").glob("recon-all*.log")) if subject else []
    logs = [f for f in logs if "status" not in f.name]
    lines = logs[0].read_text(errors="replace").splitlines() if logs else []
    begun = next(
        (i for i, line in enumerate(lines) if line.startswith("may not have accurate")), -1
    )
    return r.returncode, r.stdout + r.stderr, lines[begun + 1 :]


def touch(*names: str):
    def make(d: Path) -> None:
        for n in names:
            (d / n).parent.mkdir(parents=True, exist_ok=True)
            if n.endswith(".mgz"):
                nib.save(nib.MGHImage(np.ones((8, 8, 8), "u1"), np.eye(4)), d / n)
            else:
                (d / n).write_text("info\nnumpoints 1\n" if n.endswith(".dat") else "x\n")

    return make


MRI = [f"s/mri/{n}" for n in ("rawavg.mgz", "orig.mgz", "brainmask.mgz", "brainmask.auto.mgz", "aseg.presurf.mgz", "aseg.auto.mgz", "wm.mgz", "filled.mgz", "filled.auto.mgz", "transforms/talairach.lta", "transforms/talairach.xfm", "ribbon.mgz")]  # fmt: skip
GROUPS = ["BA1", "BA2", "BA3a", "BA3b", "BA4a", "BA4p", "BA6", "BA44", "BA45", "V1", "V2", "MT", "entorhinal", "perirhinal"]  # fmt: skip
VPNL = ["FG1", "FG2", "FG3", "FG4", "hOc1", "hOc2", "hOc3v", "hOc4v"]
AVERAGE = [f"fsaverage/label/{h}.{n}.label" for h in ("lh", "rh") for n in [*(f"{g}_exvivo" for g in GROUPS), *(f"{g}_exvivo.thresh" for g in GROUPS), *(f"{g}.mpm.vpnl" for g in VPNL)]]  # fmt: skip
SURF = [f"s/surf/{h}.{n}" for h in ("lh", "rh") for n in ("white", "pial", "orig.nofix")]
DONE = touch(*MRI, *SURF, *AVERAGE)
NEW = touch("s/mri/orig/001.mgz", "s/mri/orig.mgz", *AVERAGE)


def longitudinal(d: Path) -> None:
    touch("b/base-tps", "b/mri/transforms/talairach.xfm", "b/mri/filled.mgz", "s/mri/wm.mgz", "s/mri/brain.finalsurfs.manedit.mgz", "s/mri/aseg.presurf.mgz", *SURF, *AVERAGE)(d)  # fmt: skip
    (d / "b/base-tps").write_text("s\n")


def entowm(d: Path) -> None:
    """The volumes that `-fix-ento-wm` reads (a dry run makes none)."""
    rows = [(h, n) for h in ("lh", "rh") for n in ("a", "b")]
    text = "".join(f"{i} {i} 900 wm-{h}-{n}\n" for i, (h, n) in enumerate(rows))
    (d / "s/stats").mkdir(parents=True, exist_ok=True)
    (d / "s/stats/entowm.stats").write_text(text)


EDITED = touch(
    *MRI,
    *SURF,
    *AVERAGE,
    "s/mri/transforms/talairach_avi.log",
    "s/mri/aseg.manedit.mgz",
    "s/mri/brain.finalsurfs.manedit.mgz",
    "s/mri/brainmask.gcuts.mgz",
    "s/mri/entowm.mgz",
    "s/surf/repos.lh.white.json",
    "s/surf/repos.rh.pial.json",
    "V1_average/x",
)
CLASSIC = ["-no-v8", "-s", "s"]
CALLS = {
    "all": ([*CLASSIC, "-all"], NEW),
    "all-again": ([*CLASSIC, "-all"], DONE),
    "autorecon1": ([*CLASSIC, "-autorecon1", "-3T", "-cw256", "-cubic"], NEW),
    "autorecon1-noskullstrip": ([*CLASSIC, "-autorecon1", "-noskullstrip", "-hires"], NEW),
    "autorecon2-options": (
        [
            *CLASSIC,
            "-autorecon2",
            "-bigventricles",
            "-uncompress",
            "-secondpassrenorm",
            "-gcareg-iters",
            "5",
            "-gcareg-tol",
            "0.1",
            "-nowmsa",
            "-nothicken",
            "-seg-wlo",
            "80",
            "-seg-ghi",
            "120",
            "-pons-crs",
            "1",
            "2",
            "3",
            "-cc-crs",
            "4",
            "5",
            "6",
            "-no-remesh",
            "-norm2-b",
            "20",
            "-norm2-n",
            "3",
            "-canorm-usecps",
        ],
        DONE,
    ),
    "autorecon3": ([*CLASSIC, "-autorecon3", "-th3", "-randomness"], DONE),
    "hemi": ([*CLASSIC, "-autorecon-hemi", "lh"], DONE),
    "hemi-two": ([*CLASSIC, "-hemi", "rh", "-all", "-wsthresh", "12"], DONE),
    "new-fixer": (
        [*CLASSIC, "-autorecon2-perhemi", "-use-new-fixer", "-decimate", "-mps_n_averages", "3"],
        DONE,
    ),
    "t2": ([*CLASSIC, "-T2pial", "-pial"], touch(*MRI, *SURF, "s/mri/orig/T2raw.mgz")),
    "extras": (
        [
            *CLASSIC,
            "-deface",
            "-rmneck",
            "-skull-lta",
            "-jacobian_dist0",
            "-aparc+aseg-stats",
            "-label_exvivo_ec_avg",
            "-lgi",
            "-qcache",
            "-vno_check",
            "-subfields",
            "-gcut",
            "-skullstrip",
            "-wmseg-from-aseg",
            "-high-myelin",
            "0.9",
        ],
        DONE,
    ),
    "multistrip": ([*CLASSIC, "-multistrip"], NEW),
    "watershed": (
        [
            *CLASSIC,
            "-skullstrip",
            "-watershed",
            "atlas",
            "-wsless",
            "-wscopy",
            "-wsseed",
            "1",
            "2",
            "3",
            "-clean-bm",
            "-clean-lta",
        ],
        DONE,
    ),
    "noaseg": ([*CLASSIC, "-all", "-noaseg"], DONE),
    "tal": ([*CLASSIC, "-talairach", "-use-mritotal", "-tal-check", "-no-emreg"], NEW),
    "clean": ([*CLASSIC, "-clean", "-all"], DONE),
    "parallel": ([*CLASSIC, "-all", "-parallel"], DONE),
    "inputs": (
        [
            "-no-v8",
            "-s",
            "n",
            "-i",
            "in.mgz",
            "-T2",
            "in.mgz",
            "-xmask",
            "in.mgz",
            "-autorecon1",
            "-emregmask",
            "in.mgz",
            "-gcareg",
        ],
        touch("in.mgz"),
    ),
    "two-runs": (
        [*CLASSIC, "-motioncor"],
        touch("s/mri/orig/001.mgz", "s/mri/orig/002.mgz", "s/mri/orig.mgz"),
    ),
    "two-runs-flirt": (
        [*CLASSIC, "-motioncor-flirt", "-synthsr"],
        touch("s/mri/orig/001.mgz", "s/mri/orig/002.mgz", "s/mri/orig.mgz"),
    ),
    "samseg": (
        [*CLASSIC, "-samseg", "-autorecon1", "-autorecon2-samseg", "-synthstrip", "-gpu"],
        NEW,
    ),
    "samseg-reg": ([*CLASSIC, "-talairach", "-samseg-reg", "-tal-check"], NEW),
    "topofit": (
        [
            *CLASSIC,
            "-topofit",
            "2",
            "-gpu",
            "-force-update",
            "-autorecon2-perhemi",
            "-fix-acj",
            "-maskbfs",
        ],
        DONE,
    ),
    "conf2hires": (
        [
            *CLASSIC,
            "-autorecon3",
            "-T2pial",
            "-conf2hires",
            "-high-myelin",
            "0.8",
            "-first-peak-d1",
            "-stopmask-scm",
        ],
        DONE,
    ),
    "edited": (
        [
            *CLASSIC,
            "-all",
            "-nowmsa",
            "-fix-mca-dura",
            "-fix-vsinus",
            "-fix-ento-wm",
            "-fix-ga",
            "-fix-acj",
            "-stopmask-scm",
            "-gcut",
            "-clean-bm",
            "-label_v1",
            "-josareg",
            "-noneg",
        ],
        lambda d: (EDITED(d), entowm(d)),
    ),
    "gifti": ([*CLASSIC, "-autorecon2-perhemi", "-autorecon3", "-gii", "-parallel"], DONE),
    "optimal": (
        [*CLASSIC, "-skullstrip", "-clean-bm"],
        lambda d: (
            DONE(d),
            (d / "s/mri/optimal_preflood_height").write_text("20\n"),
            (d / "s/mri/optimal_skullstrip_invol").write_text("orig\n"),
        ),
    ),
    "rawmask": ([*CLASSIC, "-skullstrip", "-clean-bm"], touch(*MRI, "s/mri/orig/rawmask.mgz")),
    "twice": (
        [
            *CLASSIC,
            "-all",
            "-no-ants-n4",
            "-ants-n3",
            "-no-ants-denoise",
            "-washu_mprage",
            "-no-mprage",
            "-norm3diters",
            "4",
            "-norm1-b",
            "9",
            "-norm1-n",
            "3",
            "-normmaxgrad",
            "2",
            "-nuiterations",
            "3",
            "-no-numakeuchar",
        ],
        DONE,
    ),
    "base": (
        ["-no-v8", "-base", "b", "-tp", "s", "-all"],
        touch("s/mri/norm.mgz", "b/mri/orig.mgz", "b/base-tps", *AVERAGE),
    ),
    "long": (["-no-v8", "-long", "s", "b", "-all"], longitudinal),
    "long-choices": (
        [
            "-no-v8",
            "-long",
            "s",
            "b",
            "-all",
            "-uselongbasewmedits",
            "-asegbase",
            "-transfer-base-bfs",
        ],
        longitudinal,
    ),
    "long-ctrl": (
        [
            "-no-v8",
            "-long",
            "s",
            "b",
            "-normalization",
            "-skullstrip",
            "-uselongbasectrlvol",
            "-T2pial",
            "-white",
            "-pial",
        ],
        lambda d: (
            longitudinal(d),
            touch(
                "b/mri/ctrl_vol.mgz",
                "b/mri/bias_vol.mgz",
                "s/mri/orig/T2raw.mgz",
                "s/mri/transforms/T2raw.lta",
            )(d),
        ),
    ),
    "v8": (["-s", "s", "-all"], lambda d: (NEW(d), entowm(d))),
}


#: What a line of the log begins with when it is a command (filled from the text).
PROGRAMS: set[str] = {"mris_remove_intersection"}


def main() -> None:
    everything, titles = {k: templates(k) for k in (False, True)}, heads()
    PROGRAMS.update(
        t.split()[0]
        for _, t, _ in everything[True]
        if len(t.split()) > 2 and not re.search(r"[A-Z]\w* [a-z]|=", t.split("<")[0][:40])
    )
    PROGRAMS.difference_update(
        {
            "no",
            "new",
            "or",
            "so",
            "include",
            "making",
            "correction",
            "copy",
            "have",
            "use",
            "may",
            "If",
            "See",
            "It",
            "This",
            "Add",
            "The",
            "Only",
            "INFO:",
            "Running",
            "Done",
            "Started",
            "Ended",
        }
    )
    title = [re.compile(r"\S+".join(re.escape(p) for p in t.split("*"))) for t in titles]
    print(f"{len(everything[True])} command lines and {len(titles)} heads in the text")
    bad, met = 0, set()
    for name, (args, make) in CALLS.items():
        if len(sys.argv) > 1 and sys.argv[1] != "never" and sys.argv[1] not in name:
            continue
        status, said, lines = run(name, args, make)
        known = everything[name == "v8"]
        commands = [
            line.strip() for line in lines if line.split(" ")[0] in ("", *PROGRAMS) and line.strip()
        ]
        commands = [
            c.replace(".gii", "") if "-gii" in args else c
            for c in commands
            if c.split()[0] in PROGRAMS
            and not c.startswith(("recon-all -s", "talairach_avi log", "Found "))
        ]
        strange, back, last = [], [], 0
        for c in commands:
            steps = [s for s, _, p in known if p and p.fullmatch(c)]
            met |= {t for _, t, p in known if p and p.fullmatch(c)}
            if (
                not steps
                and "-long" in args
                and not last
                and re.match(r"cp \S*/b/(?:mri|surf)/|cp \S+ \S+/surf/", c)
            ):
                continue  # (rca-long-tp-init's own copies: specs/freesurfer-small-scripts.md)
            if not steps and not c.startswith(("mv -f", "cd ", "rca-", "echo")):
                strange.append(c)
            elif any(steps):
                if max(steps) < last:
                    back.append((last, c))
                last = max(last, min((s for s in steps if s >= last), default=last))
        shown = [re.sub(r" (?:Mon|Tue|Wed|Thu|Fri|Sat|Sun) .*$", "", line[4:]).strip() for line in lines if line.startswith("#@# ")]  # fmt: skip
        other = [
            h for h in shown if not any(t.fullmatch(h) for t in title) and not h.endswith(".sh")
        ]
        bad += len(strange) + len(back) + len(other)
        print(f"{name}: status {status}, {len(commands)} commands, not in the text {len(strange)}, before their turn {len(back)}; {len(shown)} heads, unknown {len(other)}", flush=True)  # fmt: skip
        for c in strange[:8]:
            print("    ?", c[:400])
        for step, c in back[:4]:
            print("    after step", step, ":", c[:200])
        for h in other[:5]:
            print("    head?", h)
        if status:
            print("    it ends with:", " / ".join(said.strip().splitlines()[-4:])[:400])
    if "never" in sys.argv:
        for step, t, _ in everything[True]:
            if t not in met:
                print("never met:", step, " ".join(t.split())[:200])
    print("every command and head is in the text" if not bad else f"{bad} to look at")


if __name__ == "__main__":
    main()
