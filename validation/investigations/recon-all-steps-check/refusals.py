# SPDX-License-Identifier: Apache-2.0
"""The long refusals of FreeSurfer 8.2.0's `recon-all`, word for word, as specs/recon-all-steps.md §9 holds them: each call is made on
small made subjects, and what it prints (and its status) is written as the text's section.

    OFFICIAL_FREESURFER=<the official installation> WORK=<a scratch folder> python -P refusals.py          prints the section
    ... python -P refusals.py check                                                                      compares it with the text"""

import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
SPEC = HERE.parents[3] / "specs/recon-all-steps.md"
FS = Path(os.environ["OFFICIAL_FREESURFER"])
WORK = Path(os.environ["WORK"]) / "recon-all-refusals"
CALLS = [
    ("a time point's name with `.long.`", "-long s.long.b b -all"),
    ("a time point that is not there", "-long nobody b -all"),
    ("a base's name with `.long.`", "-long s b.long.c -all"),
    ("a base that is not there", "-long s nobase -all"),
    ("a base without its list", "-long s other -all"),
    ("a time point the list does not have", "-long other b -all"),
    ("a base that is one of its time points", "-long s own -all"),
    ("a subject's name with `.long.`", "-s s.long.b -all"),
    ("a base taken as a subject", "-s b -all"),
    ("a finished subject taken as a base", "-base s -tp other -all"),
    ("a base without time points", "-base new -all"),
    ("a base that is its own time point", "-base new -tp new -all"),
    ("`-i` with a subject that is there", "-s s -i image.mgz -all"),
    ("no such subject", "-s nobody -all"),
    ("`-conf2hires` once and not now", "-s high -all"),
    ("an options file there and another given", "-s expert -expert more.txt -all"),
    ("the filled volume's edits, once and not now", "-s filled -no-allow-filled-edit -fill"),
    ("nothing to do", "-s s"),
    ("a run that goes on", "-s running -all"),
    ("`-hippocampal-subfields-T1`", "-s s -hippocampal-subfields-T1"),
    ("`-make`", "-s s -make all"),
]


def made() -> None:
    shutil.rmtree(WORK, ignore_errors=True)
    for name in ("s", "other", "b", "own", "b.long.c", "high", "expert", "filled", "running"):
        (WORK / name / "scripts").mkdir(parents=True)
    files = {
        "b/base-tps": "s\n", "own/base-tps": "s\nown\n", "high/scripts/DoConf2Hires": "", "expert/scripts/expert-options": "mri_fill -x\n",
        "more.txt": "mri_fill -y\n", "filled/mri/filled.auto.mgz": "", "image.mgz": "", "running/scripts/IsRunning.lh+rh": "SUBJECT running\n",
    }  # fmt: skip
    for name, text in files.items():
        (WORK / name).parent.mkdir(exist_ok=True)
        (WORK / name).write_text(text)


def said(words: str) -> tuple[int, str]:
    made()
    env = {
        "HOME": str(WORK), "PATH": f"{FS}/bin:/usr/bin:/bin", "FREESURFER_HOME": str(FS), "FREESURFER": str(FS), "USER": "me",
        "FS_LICENSE": "/usr/local/freesurfer/license.txt", "SUBJECTS_DIR": str(WORK), "LC_ALL": "C", "LD_LIBRARY_PATH": ":/usr/local/cuda-5.0/lib64",
    }  # fmt: skip
    r = subprocess.run(["recon-all", "-no-v8", *words.split(), "-dontrun"], cwd=WORK, env=env, capture_output=True, text=True, errors="replace", timeout=600)  # fmt: skip
    text = r.stdout + r.stderr
    # (what comes before the refusal: the version's check, the system's lines)
    text = re.sub(r"(?s)\Afs-check-version.*?fs-check-version Done\n", "", text)
    text = re.sub(r"(?s)\AINFO: SUBJECTS_DIR.*?\nUBUNTU_CODENAME=\w+\n", "", text)
    return r.returncode, text.replace(str(WORK), "<S>").replace(str(FS), "<F>").rstrip("\n")


def section() -> str:
    out = ["## 9. The long refusals, word for word", "", "Each on standard output, with its status (`refusals.py` of the check's folder writes this section from the official script's own runs; `<S>` the subjects folder).", ""]  # fmt: skip
    for name, words in CALLS:
        status, text = said(words)
        out += [f"**{name[0].upper() + name[1:]}** (`{words}`): status {status}", "", "```", *text.split("\n"), "```", ""]  # fmt: skip
    return "\n".join(out)


if __name__ == "__main__":
    text = section()
    if "check" in sys.argv:
        spec = SPEC.read_text(encoding="utf-8")
        print("the text's section is the official script's" if text.strip() in spec else "OTHER")
    else:
        print(text)
