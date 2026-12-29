# SPDX-License-Identifier: Apache-2.0
"""Both streams of a surface program in one pipe, as a script's log has them: FreeSurfer's order of lines beside larmorx's.

The C library holds back what a program writes on standard output into a pipe until the program flushes it or 4,096 bytes are full; standard
error is written at once. The candidate program holds it back in the same way when ``HELD`` is set, so the lines come in the same order only
when larmorx flushes where FreeSurfer does.

    (cd candidate && cargo build --release)
    PYTHONPATH=validation/src python -P one_log.py <candidate program> [a line of the suite ...]

The lines are ``mris_register``'s (the suite ``freesurfer-register`` makes their folder), with ``reproduce``: every kind of field, template and
failure below. The status is 1 when a line's order differs.
"""

from __future__ import annotations

import difflib
import re
import subprocess
import sys

from larmorx_validation.freesurfer import diagnostic
from larmorx_validation.parity import freesurfer_register as suite
from larmorx_validation.parity.freesurfer_file_names import freesurfer_env
from larmorx_validation.parity.freesurfer_lines import folder

A, F = suite.A, suite.F
ONE = "-n 1 -a 1"
FIELDS = "-n 1 -a 1 -dist 0 -norot -sigma 2"
LINES = [
    f"-curv -threads 1 {A}", f"-curv -threads 1 {F}", f"{ONE} -norot {F}", f"{ONE} -keep-label a/lh.keep.label {A}", f"{ONE} -nosulc {A}",
    f"-n 1 -a 256 -inflated {A}", f"{ONE} -multi_scale 1 {F}", f"{ONE} -1 a/lh.sphere b/lh.sphere lh.o", f"{ONE} -annot a/wall.annot {A}",
    f"{ONE} -reg ras.lta {A}", f"{ONE} -remove_negative 0 {F}", f"{ONE} -jacobian jac {A}", f"{ONE} -rotate 1 2 3 {A}", f"{ONE} -c none {A}",
    f"{FIELDS} -addframe 1 1 1 0 -addframe 3 2 0.5 0 -addframe 4 0 1 0 -addframe 8 3 1 0 a/lh.sphere m4.mgh lh.o",
    f"{FIELDS} -1 -s 0.25 -overlay ov 0 -distance di 0 a/lh.sphere a/lh.sphere lh.o",
    *(f"{FIELDS} -overlay {name} 0 a/lh.sphere m1.mgh lh.o" for name in ("ov", "ov.gii", "ov.mgh", "big.mgh", "bad.gii", "lost", "lost.gii")),
    *(f"{ONE} -nocurv -curv1 {name} {A}" for name in ("none", "x.dcm", "x.nii", "x.mnc", "x.asc")),
    "a/lh.sphere none.tif lh.o", "a/lh.sphere none lh.o", "a/none m.mgh lh.o", f"-o none {A}", f"-sreg none {A}",
]  # fmt: skip


def lines(program: str, words: list[str], where: str, env: dict[str, str]) -> tuple[int, list[str]]:
    done = subprocess.run([program, *words], cwd=where, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300, check=False)  # fmt: skip
    diagnostic.no_licence(env, done.stdout)
    text = re.sub(r"(?m)^larmorx: .*\n", "", done.stdout.decode("latin1"))
    return done.returncode, suite.mask(text).splitlines()


def main(candidate: str, given: list[str]) -> int:
    home = freesurfer_env()
    theirs = {"PATH": f"{home['FREESURFER_HOME']}/bin:/usr/bin:/bin", "LC_ALL": "C", "FS_DISABLE_LANG": "1", "OMP_NUM_THREADS": "1", **home}  # fmt: skip
    mine = {
        "PATH": "/usr/bin",
        "HELD": "1",
        "OMP_NUM_THREADS": "1",
        "LARMORX_UPSTREAM_DEFECTS": "reproduce",
    }
    wrong = 0
    with folder(suite.fill) as at:
        for line in given or LINES:
            words = line.split()
            diagnostic.refuse(suite.PROGRAM, words, theirs)
            a = lines(suite.PROGRAM, words, str(at.where), theirs)
            b = lines(candidate, [suite.PROGRAM, *words], str(at.where), mine)
            parts = list(difflib.unified_diff(a[1], b[1], "FreeSurfer", "larmorx", lineterm="", n=1))  # fmt: skip
            same = a == b
            wrong += not same
            print("the same" if same else f"DIFFERS (status {a[0]}, {b[0]})", "|", line)
            for part in parts[:40]:
                print("   ", part[:160])
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2:]))
