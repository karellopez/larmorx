# SPDX-License-Identifier: Apache-2.0
"""recon-all's call by several builds of the candidate, in turns: seconds, processor seconds, peak memory, steps, the machine's load.

    python -P in_turns.py --threads 4 --rounds 2 [--mode reproduce] [--parts] [--head ds000005-sub-01] <candidate> ...

``--parts``: the time of the program's parts too (``LARMORX_CAREG_PROFILE``). Each run gets a folder of its own in ``WORK``. A time beside
other work is a first estimate: say the load. (Inside ``scripts/orchestration/boxed.sh``; ``LARMORX_WORKSPACE`` and
``LD_LIBRARY_PATH`` as the README says, the repository's ``validation/src`` on ``PYTHONPATH``.)
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path

from larmorx_validation.parity import freesurfer_mri_ca_register as suite


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)  # fmt: skip
    ap.add_argument("candidates", nargs="+")
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=1)
    ap.add_argument("--mode", default="fix", choices=("fix", "reproduce"))
    ap.add_argument("--head", default=suite.SMOKE_HEAD)
    ap.add_argument("--parts", action="store_true")
    args = ap.parse_args()
    tool, root = suite._compare(), Path(os.environ["WORK"])
    for _ in range(args.rounds):
        for candidate in args.candidates:
            folder = suite._head(root / f"turn-{os.getpid()}", args.head)
            env = tool.official_env(args.threads, folder) | {"PATH": "/usr/bin:/bin"}
            env |= {"LARMORX_CAREG_PROFILE": "1"} if args.parts else {}
            timed = ["/usr/bin/time", "-f", "TIMED %e s, processor %U s, peak %M kB"]
            done = subprocess.run([*timed, candidate, "--upstream-defects", args.mode, *tool.fill(tool.ARGS)], cwd=folder, env=env, capture_output=True, text=True)  # fmt: skip
            steps = re.findall(r"gcamComputeGradient\s+(\d+)", done.stdout)
            said = re.search("TIMED.*", done.stderr)
            load = Path("/proc/loadavg").read_text().split()[0]
            print(Path(candidate).name, args.mode, f"{args.threads} threads:", said[0] if said else done.stderr[-300:], "directions", *steps, "load", load, flush=True)  # fmt: skip
            if args.parts:
                print(*(s for s in done.stderr.splitlines() if s.startswith("profile")), sep="\n", flush=True)  # fmt: skip
            shutil.rmtree(folder)


if __name__ == "__main__":
    main()
