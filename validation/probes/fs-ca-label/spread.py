# SPDX-License-Identifier: Apache-2.0
"""How far mris_ca_label's own annotation moves with the seed, beside what the default corrects.

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it runs the replica).

recon-all gives the seed 1234, which orders the vertices of the relabelling. For each recorded classic head,
hemisphere and atlas: the official program (through the oracle-output cache, one thread) with the seeds
asked for, and the port's default with 1234, each compared with FreeSurfer's recorded annotation: the
vertices labelled differently, all and inside the cortex label.

    python -P validation/probes/fs-ca-label/spread.py <larmorx-freesurfer> [--seeds 1,2,3] [--heads <head,...>]
        [--json <file>]

Run it boxed. One line per annotation; ``SPREAD-END``.
"""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

import nibabel as nb
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

POLICY = oracle_cache.Policy(threads=1, family="freesurfer", formats="freesurfer",
                             volatile=(r"classification took \d+ minutes and \d+ seconds",))  # fmt: skip
HEADS = ["ds000005-sub-01", "ds000228-sub-pixar008", "ds002422-sub-02", "ds004173-sub-603309",
         "ds005003-sub-RS001", "ds005454-sub-16"]  # fmt: skip
ATLASES = {"aparc": "DKaparc", "aparc.a2009s": "CDaparc", "aparc.DKTatlas": "DKTaparc"}


@dataclass(frozen=True)
class Work:
    """One annotation's folder, call and FreeSurfer's recorded labels."""

    program: Path
    env: dict[str, str]
    d: Path
    hemi: str
    gcs: str
    given: list[Path]
    recorded: np.ndarray
    cortex: np.ndarray

    def differs(self, seed: str, mode: str | None) -> list[int]:
        """The vertices labelled differently with ``seed``, all and inside the cortex label: the official
        program (``mode`` ``None``) or the port in ``mode``."""
        args = ["-l", f"s/label/{self.hemi}.cortex.label", "-aseg", "s/mri/aseg.presurf.mgz", "-seed", seed,
                "s", self.hemi, f"{self.hemi}.sphere.reg", self.gcs, "./out.annot"]  # fmt: skip
        if mode is None:
            r = oracle_cache.run(["mris_ca_label", *args], env=dict(self.env), cwd=self.d, outputs=[self.d],
                                 policy=POLICY, timeout=1800, runner="mris-ca-label-spread",
                                 inputs=self.given)  # fmt: skip
            if r.returncode != 0:
                raise SystemExit(f"{self.d.name}: the official program ended with {r.returncode}")
        else:
            subprocess.run([self.program, "--n-threads", "1", "--upstream-defects", mode, "freesurfer", "mris_ca_label",
                            *args], env=dict(self.env), cwd=self.d, check=True, capture_output=True)  # fmt: skip
        out = self.d / "out.annot"
        other = nb.freesurfer.read_annot(out, orig_ids=True)[0] != self.recorded
        out.unlink()
        return [int(other.sum()), int(other[self.cortex].sum())]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("program", type=Path)
    ap.add_argument("--seeds", default="1,2,3")
    ap.add_argument("--heads", default=",".join(HEADS))
    ap.add_argument("--json", type=Path)
    a = ap.parse_args()
    ws = workspace()
    if ws is None:
        raise SystemExit("no workspace with oracles/")
    fs = ws / FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": ".",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(freesurfer_env())
    root = ws / "oracles/inputs/fs-ca-label/spread"
    rows = []
    for head in a.heads.split(","):
        sub = next((ws / f"oracles/freesurfer-8.2.0/runs/{head}-classic/subjects").glob("sub*"))
        for hemi in ("lh", "rh"):
            for name, atlas in ATLASES.items():
                recorded = nb.freesurfer.read_annot(
                    sub / f"label/{hemi}.{name}.annot", orig_ids=True
                )[0]
                cortex = nb.freesurfer.read_label(sub / f"label/{hemi}.cortex.label")
                d = root / f"{head}-{hemi}-{name}"
                if d.exists():
                    shutil.rmtree(d)
                for f in (f"surf/{hemi}.smoothwm", f"surf/{hemi}.sphere.reg", "mri/aseg.presurf.mgz",
                          f"label/{hemi}.cortex.label"):  # fmt: skip
                    (d / "s" / f).parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(sub / f, d / "s" / f)
                given = sorted(p for p in d.rglob("*") if p.is_file())
                gcs = str(fs / f"average/{hemi}.{atlas}.atlas.acfb40.noaparc.i12.2016-08-02.gcs")
                row = {
                    "head": head,
                    "hemi": hemi,
                    "atlas": name,
                    "vertices": len(recorded),
                    "seeds": {},
                }

                work = Work(a.program.resolve(), env, d, hemi, gcs, given, recorded, cortex)
                if work.differs("1234", "reproduce") != [0, 0]:
                    raise SystemExit(
                        f"{d.name}: the port's reproduce is not FreeSurfer's recorded annotation"
                    )
                row["default"] = work.differs("1234", "fix")
                for s in a.seeds.split(","):
                    row["seeds"][s] = work.differs(s, None)
                rows.append(row)
                shutil.rmtree(d)
                print(f"{head} {hemi} {name}: {row['vertices']} vertices; the default {row['default'][0]}; other seeds "
                      f"{[v[0] for v in row['seeds'].values()]}", flush=True)  # fmt: skip
    if a.json:
        a.json.write_text(json.dumps(rows, indent=1) + "\n", encoding="utf-8")
    print("SPREAD-END")
    return 0


if __name__ == "__main__":
    sys.exit(main())
