# SPDX-License-Identifier: Apache-2.0
"""FreeSurfer's library (the prebuilt surface probe, one thread): the processor time of each step on a head's surface.

    fssteps.py <probe> <folder for its files> <surface>

One line of the command ``smp`` with the step once and one with it several times: the difference over the steps between.
Run it in a memory box."""

import os
import struct
import subprocess
import sys
from pathlib import Path


def main() -> None:
    probe, folder, surface = sys.argv[1:4]
    data = Path(surface).read_bytes()
    at = data.index(b"\n\n") + 2
    n = struct.unpack(">i", data[at : at + 4])[0]
    name = "x" + os.path.basename(surface).encode().hex()
    vector = (
        "x"
        + b"".join(
            struct.pack("<3f", (v % 97) / 97 - 0.5, (v % 89) / 89 - 0.5, (v % 83) / 83 - 0.5)
            for v in range(n)
        ).hex()
    )
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "OMP_NUM_THREADS": "1"}
    env["LD_LIBRARY_PATH"] = os.environ.get("LD_LIBRARY_PATH", "")

    def run(steps: list[str]) -> float:
        batch = os.path.join(folder, "fssteps.txt")
        with open(batch, "w") as f:
            f.write(
                f"@600 +env=SURFER_SIDEDOOR=1 smp hash 1 {name} @{surface} {name} 1 "
                f"{len(steps)} {' '.join(steps)}\n"
            )
        p = subprocess.run(
            ["/usr/bin/time", "-f", "%U", probe, "batch", "fssteps.txt"],
            cwd=folder,
            capture_output=True,
            env=env,
            check=False,
        )
        if b"|" not in p.stdout:
            sys.exit(f"the probe gave no line: {p.stdout[:200]!r}")
        return float(p.stderr.split()[-1])

    print(f"{'the read and its printing':<26}{run([]) * 1e3:9.1f} ms (the whole call)")
    sphere = "sphere " + struct.pack(">d", 100.0).hex()
    for what, before, step, times in [
        ("metric", [], ["metric"], 11),
        ("normals", [], ["normals"], 11),
        ("metric, 3 hops, 1 hop", [], ["metric", "nsize 3", "reset 1"], 6),
        ("onto a sphere", [], [sphere], 11),
        ("metric of a sphere", [sphere], ["metric"], 11),
        ("positions, 10 passes", [], ["avgpos 10"], 6),
    ]:
        once = min(run(before + step) for _ in range(2))
        more = min(run(before + step * times) for _ in range(2))
        print(f"{what:<26}{(more - once) / (times - 1) * 1e3:9.2f} ms")
    once, more = run([f"avgrad {vector} 1"]), run([f"avgrad {vector} 1025"])
    print(f"{'a vector, a pass':<26}{(more - once) / 1024 * 1e3:9.3f} ms")


if __name__ == "__main__":
    main()
