# SPDX-License-Identifier: Apache-2.0
"""FS-1462 on small heads: atlases whose prior points and nodes lie at other spacings, each head as it is and with one voxel of 0.

    scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-mri-ca-normalize-probe/spacings.py <folder> [seeds, default 8]

FreeSurfer's ``mri_ca_normalize`` (run, never read) ends by chance with status 134 (``double free or corruption``) on a head whose smallest value is
above 0, whatever the spacing, and with status 0 once one voxel of the head is 0. Never cached: what a run does depends on its memory.
"""

from __future__ import annotations

import inspect
import sys
from pathlib import Path

import nibabel as nib
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare as probe  # noqa: E402
from larmorx_validation import oracle_cache  # noqa: E402


def atlas(ps: int, ns: int) -> bytes:
    """The probe's atlas with prior points ``ps`` and nodes ``ns`` voxels apart."""
    t = inspect.getsource(probe.atlas)
    for a, b in (
        ("lab[2 * xp + 1, 2 * yp + 1, 2 * zp + 1]", "lab[PS * xp + PS // 2, PS * yp + PS // 2, PS * zp + PS // 2]"),
        ("lab[2 * xp, 2 * yp, 2 * zp]", "lab[PS * xp, PS * yp, PS * zp]"),
        ("f(2.0)\n    f(4.0)\n    for v in", "f(float(PS))\n    f(float(NS))\n    for v in"),
        ("np_, nn = N // 2, N // 4", "np_, nn = N // PS, N // NS"),
        ("prior_labels(2 * x + cx, 2 * y + cy, 2 * z + cz)", "prior_labels(*(min(NS * k // PS + c, np_ - 1) for k, c in ((x, cx), (y, cy), (z, cz))))"),
    ):  # fmt: skip
        assert t.count(a) == 1, a
        t = t.replace(a, b)
    names = dict(vars(probe)) | {"PS": ps, "NS": ns}
    exec(t, names)
    return names["atlas"]()


def main() -> int:
    home = Path(sys.argv[1])
    home.mkdir(parents=True, exist_ok=True)
    seeds = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    (home / "init.lta").write_text(probe.lta([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1], 0))
    policy = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer", never="FS-1462: a write past a histogram, by chance a crash")  # fmt: skip
    count = {}
    for ps, ns in ((2, 4), (4, 4), (4, 8)):
        (home / f"{ps}{ns}.gca").write_bytes(atlas(ps, ns))
    for seed in range(seeds):
        a = probe.head(np.random.default_rng(seed), (0, 0, 0), "uchar", 6, 15)
        probe.save(home / "above.mgz", a)
        a = np.asarray(nib.load(home / "above.mgz").dataobj).copy()
        a[0, 0, 0] = 0
        probe.save(home / "zero.mgz", a)
        for ps, ns in ((2, 4), (4, 4), (4, 8)):
            for name in ("above", "zero"):
                p = oracle_cache.run([str(probe.official()), "-n", "2", f"{name}.mgz", f"{ps}{ns}.gca", "init.lta", "out.mgz"], cwd=home, env=probe.base_env(home), policy=policy, timeout=120)  # fmt: skip
                key = (ps, ns, name, 128 - p.returncode if p.returncode < 0 else p.returncode)
                count[key] = count.get(key, 0) + 1
    for (ps, ns, name, status), n in sorted(count.items()):
        print(f"prior points {ps}, nodes {ns} apart, smallest value {'0' if name == 'zero' else 'above 0'}: status {status}: {n} of {seeds}")  # fmt: skip
    return 0


if __name__ == "__main__":
    sys.exit(main())
