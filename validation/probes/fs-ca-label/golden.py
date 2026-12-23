# SPDX-License-Identifier: Apache-2.0
"""mris_ca_label's golden value: FreeSurfer 8.2.0's program on the port's golden inputs.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

The golden cases (``crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_ca_label_golden/``) are written by
the port's example ``fs_ca_label_golden``; the official program runs each with the case's own
``FREESURFER_HOME`` (its icosahedra; the licence through ``FS_LICENSE``), and the example makes the
text the test hashes from its status, streams and files.

    python -P validation/probes/fs-ca-label/golden.py <fs_ca_label_golden>

Run it boxed. ``GOLDEN-PASS`` when the port's ``reproduce`` text is FreeSurfer's; the two values to record.
"""

from __future__ import annotations

import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402


def main() -> int:
    ex = Path(sys.argv[1]).resolve()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    env = {"PATH": f"{ws / FS_HOME / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "OMP_NUM_THREADS": "1",
           "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    if any(k.startswith("DIAG") for k in env):
        raise SystemExit("a diagnostic setting in the environment")

    def tool(*a: object) -> str:
        return subprocess.run([ex, *map(str, a)], check=True, capture_output=True, text=True).stdout

    text = ""
    with tempfile.TemporaryDirectory() as t:
        d = Path(t) / "in"
        d.mkdir()
        tool("inputs", d)
        env |= {"FREESURFER_HOME": str(d / "home"), "SUBJECTS_DIR": "."}
        for k, line in enumerate(tool("cases").splitlines()):
            args = line.split("\t")
            low = [a.lower() for a in args]
            if "-v" in low and int(args[low.index("-v") + 1]) > 0:
                raise SystemExit("-v above 0 prints the licence file")
            p = subprocess.run(["mris_ca_label", *args], env=env, cwd=d, capture_output=True)
            (Path(t) / "o").write_bytes(p.stdout)
            (Path(t) / "e").write_bytes(p.stderr)
            code = 128 - p.returncode if p.returncode < 0 else p.returncode
            text += f"case {k}\n{tool('text', d, code, Path(t) / 'o', Path(t) / 'e')}\n"
        port = {m: tool("run", d, m) for m in ("reproduce", "fix")}
    a, b = text.splitlines(), port["reproduce"].splitlines()
    for n, (x, y) in enumerate(zip(a, b, strict=False)):
        if x != y:
            print(f"DIFFERS at line {n}: {x!r} vs {y!r}")
    c = port["fix"].splitlines()
    print(
        f"the default differs in {sum(x != y for x, y in zip(a, c, strict=False)) + abs(len(a) - len(c))} lines"
    )
    print(f"OFFICIAL_SHA256 {hashlib.sha256(text.encode()).hexdigest()}")
    print(f"FIX_SHA256 {hashlib.sha256(port['fix'].encode()).hexdigest()}")
    print("GOLDEN-PASS" if text == port["reproduce"] else "GOLDEN-FAIL")
    return 0 if text == port["reproduce"] else 1


if __name__ == "__main__":
    sys.exit(main())
