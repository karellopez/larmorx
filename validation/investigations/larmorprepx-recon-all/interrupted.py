# SPDX-License-Identifier: Apache-2.0
"""A reconstruction that is killed again and again must end as one that was left alone.

    interrupted.py FINISHED WORK --keep N --stops S [--seed K] -- COMMAND ...

FINISHED: the stage's folder of a finished reconstruction (``<work>/reconall-<key>``). WORK: a new working folder, where it is
put with its first N steps alone on record: the others' files are there, as an unfinished step leaves them, and must go. COMMAND
(``reconstruct.py ... WORK``) is then started, and killed (SIGKILL, larmorprepx first and what it started right after) after a
random while, S times, half of the times in the first seconds of a step; then it is left to finish. Compare with ``same_folder.py``.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path


def main() -> int:
    split = sys.argv.index("--")
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("finished", type=Path)
    p.add_argument("work", type=Path)
    p.add_argument("--keep", type=int, default=4)
    p.add_argument("--stops", type=int, default=8)
    p.add_argument("--seed", type=int, default=1)
    a, command = p.parse_args(sys.argv[1:split]), sys.argv[split + 1 :]
    stage = a.work / a.finished.name
    if not stage.exists():
        shutil.copytree(a.finished, stage, symlinks=True)
        (stage / "result.json").unlink(missing_ok=True)
        steps = json.loads((stage / "steps.json").read_text("utf-8"))
        steps["steps"] = steps["steps"][: a.keep]
        (stage / "steps.json").write_text(json.dumps(steps), "utf-8")
    pick = random.Random(a.seed)

    def finished() -> int:
        try:
            return len(json.loads((stage / "steps.json").read_text("utf-8"))["steps"])
        except (OSError, ValueError):
            return -1

    for stop in range(a.stops):
        before = finished()
        process = subprocess.Popen(command, start_new_session=True)
        if stop % 2:  # at the beginning of a step
            while process.poll() is None and finished() == before:
                time.sleep(0.05)
            time.sleep(pick.uniform(0, 3))
        else:
            time.sleep(pick.uniform(5, 150))
        if process.poll() is not None:
            break
        os.killpg(process.pid, signal.SIGKILL)
        process.wait()
        print(f"KILLED {stop + 1} of {a.stops}, {finished()} steps finished", flush=True)
        time.sleep(1)
    return subprocess.run(command).returncode


if __name__ == "__main__":
    sys.exit(main())
