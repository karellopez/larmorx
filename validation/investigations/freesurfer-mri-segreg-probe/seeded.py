# SPDX-License-Identifier: Apache-2.0
"""mri_segreg's random numbers (open probe): ``--rot-rand``, ``--trans-rand`` and ``--noise``.

FreeSurfer 8.2.0's program takes them from a seed of the clock's, which it prints (``SynthSeed``). Each call runs once
(never from the cache), its seed is read from its output and given to the candidate with ``--seed`` (its default, not
``reproduce``, uses it); the registrations and the summaries must be the same.

    python -P validation/investigations/freesurfer-mri-segreg-probe/seeded.py \\
        --candidate '<program> --n-threads 1 freesurfer mri_segreg'
"""

from __future__ import annotations

import argparse
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import compare  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer.blackbox import split_notices  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

CALLS = {
    "rotation": ["--rot-rand", "3"],
    "translation": ["--trans-rand", "2"],
    "noise": ["--noise", "2.5"],
    "all": ["--noise", "1", "--trans-rand", "1", "--rot-rand", "1"],
    "noise-integers": ["--noise", "30", "--mov", "int.mgz"],
}
#: What names the seed itself, the times, and the command line's own ``--seed``.
ASIDE = ((r"(SynthSeed|Seed =) \d+", r"\1 S"), (r" --seed \d+", ""), *compare.TIMES)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--candidate", required=True)
    a = ap.parse_args()
    ws = workspace()
    fs = ws / FS_HOME
    root = ws / "oracles/inputs/fs-blackbox-mri_segreg-seeded"
    shutil.rmtree(root, ignore_errors=True)
    root.mkdir(parents=True)
    compare.make_small(ws, root)
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".", "USER": "probe",
           "OMP_NUM_THREADS": "1", "FS_DISABLE_LANG": "1", **freesurfer_env()}  # fmt: skip
    policy = oracle_cache.Policy(threads=1, family="freesurfer").but_never("a seed from the clock")

    def clean(text: str) -> str:
        for x, y in ASIDE:
            text = re.sub(x, y, text)
        return text

    bad = 0
    for name, extra in CALLS.items():
        words = [*compare.at("--nsub", "4"), *extra]
        p = oracle_cache.run(
            ["mri_segreg", *words], env=env, cwd=root, outputs=[root], policy=policy, timeout=600
        )
        first = [
            clean(p.stdout),
            *(clean((root / n).read_text()) for n in ("out.dat", "out.dat.sum")),
        ]
        seed = re.search(r"SynthSeed (\d+)", p.stdout).group(1)
        q = subprocess.run([*shlex.split(a.candidate), *words, "--seed", seed], env=env, cwd=root, capture_output=True,
                           text=True, timeout=600)  # fmt: skip
        second = [
            clean(q.stdout),
            *(clean((root / n).read_text()) for n in ("out.dat", "out.dat.sum")),
        ]
        same = p.returncode == q.returncode == 0 and first == second
        bad += not same
        print(
            f"{name}: {'SAME' if same else 'DIFFERS'} (seed {seed}; {split_notices(q.stderr)[1]})"
        )
        if not same:
            for x, y in zip(first, second, strict=True):
                pairs = zip(x.splitlines(), y.splitlines(), strict=False)
                print("  ", next(((i, j) for i, j in pairs if i != j), "the same lines"))
    shutil.rmtree(root)
    print("COMPARE-PASS" if bad == 0 else f"COMPARE-FAIL {bad}")
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
