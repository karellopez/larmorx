# SPDX-License-Identifier: Apache-2.0
"""``compare.py`` of the open probe folder, with more runs for a line that would be unexplained.

``compare.py`` calls a line a *memory* line when its four runs on the probe do not agree. They run without
address-space randomization, so a value FreeSurfer takes from memory it never wrote can be the same four times when it is
an address (seed 505's ``inir``: a header cut inside its fields). Here such a line is run again alone, ``RUNS`` times with
the addresses drawn anew each time, then under the guard allocator with other fillings of the memory around each
allocation (0 among them: ``compare.py``'s two are 90 and 165, and a count of voxels that are 0 is the same with both):
when the answers vary it is a memory line, otherwise it stays unexplained (memory whose contents depend on neither is not
seen so: README.md names the one line known). The arguments are ``compare.py``'s own, after ``--module <m>`` for another
module's loop (``maths``, ``mri``, ``volume``; ``io`` without it).

    python -P again.py compare --probe <probe> --candidate <candidate> --scratch <folder> --mode fix --seed 505
    python -P again.py --module volume compare ... --groups vnbhd --seed 1223
"""

from __future__ import annotations

import importlib.util
import subprocess
import sys
from pathlib import Path

RUNS = 12
#: The guard allocator's fillings (``compare.py`` has 90 past the end and 165 before the start).
FILLS = [(where, fill) for fill in ("0", "1", "254") for where in ("over", "under")]
INVESTIGATIONS = Path(__file__).resolve().parents[1]


def load(name: str = "io"):
    path = INVESTIGATIONS / f"freesurfer-{name}-probe" / "compare.py"
    spec = importlib.util.spec_from_file_location(f"fs_{name}_compare", path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def arm(compare, runs: int = RUNS) -> None:
    """``compare``'s Runner made to run a line again before it is called unexplained."""
    base = compare.Runner
    probe_runs, candidate_run = base.probe_runs, base.candidate_run

    def kept(self, b, path):
        plain, memory = probe_runs(self, b, path)
        self.kept = (plain, memory)
        return plain, memory

    def vary(self, b, i: int) -> bool:
        """Whether the line alone gives more than one answer in ``runs`` runs and under the guard's fillings."""
        line = b.lines[i]
        one = self.work.parent / "batch" / "again.txt"
        one.write_text(f"@10 {line}\n" if line[:1] != "@" else line + "\n", encoding="latin-1")
        env = dict(compare.BASE_ENV, **b.env)
        name = self.batch_arg(one) if hasattr(self, "batch_arg") else str(one)
        argv = [str(self.probe), "batch", name]
        envs = [env] * runs
        if b.guards:
            guard = dict(env, LD_PRELOAD=str(self.guard))
            envs += [dict(guard, MALLOC_GUARD_=w, MALLOC_PERTURB_=f) for w, f in FILLS]
        seen = {self.kept[0][i]}
        for e in envs:
            p = subprocess.run(
                argv, env=e, cwd=self.work, capture_output=True, timeout=600, check=False
            )
            seen.update(compare.parse(p.stdout))
            if len(seen) > 1:
                return True
        return False

    def checked(self, cand, b, path, mode):
        lines = candidate_run(self, cand, b, path, mode)
        plain, memory = self.kept
        if len(lines) != len(plain):
            return lines
        for i, (p, q) in enumerate(zip(plain, lines, strict=True)):
            if p == q or memory[i]:
                continue
            res, out, err = compare.decode(q)
            notes = compare.NOTICE.findall(err)
            want = compare.decode(p)
            if (res, out, compare.NOTICE.sub(b"", err)) == want:
                continue
            # a correction explains the line, or FreeSurfer gave no answer
            if (mode == "fix" and notes) or want[0].split(b" ", 1)[0] in (b"TIMEOUT", b"CRASH"):
                continue
            if vary(self, b, i):
                memory[i] = True
                print(f"MEMORY (seen by running it again): {b.group}: {b.lines[i][:120]}")
        return lines

    base.probe_runs, base.candidate_run = kept, checked


if __name__ == "__main__":
    name = "io"
    if sys.argv[1:2] == ["--module"]:
        name = sys.argv[2]
        del sys.argv[1:3]
    module = load(name)
    arm(module)
    sys.exit(module.main())
