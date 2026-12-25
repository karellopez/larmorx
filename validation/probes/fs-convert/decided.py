# SPDX-License-Identifier: Apache-2.0
"""Calls whose defects were found by the spec writer after the programs' own probes (track A, relay 87): `mri_convert --like` of
several frames (FS-1743) and after the command line changed the input's place (FS-1745), the swap tables that cannot be read
(FS-2193), `lta_convert --initk` of several transforms (FS-1490), `mri_vol2vol --soap` and `--crop` without `--o` (FS-1747), `--soap`
with `--inv` (FS-2194).

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (written beside the replicas).

Small volumes made here; FreeSurfer 8.2.0's program through the oracle cache, then larmorx in both modes. `reproduce` gives
FreeSurfer's status (and its text and files where it does not crash); the default differs only with a notice. Where a right answer is
known it is checked: each frame of `--like` alone gives the frame of the whole (FS-1743), and a volume told on the command line where
it lies gives what the same volume with that place in its file gives (FS-1745).

    scripts/orchestration/boxed.sh 4 python -P validation/probes/fs-convert/decided.py --port <larmorx-freesurfer> --scratch <folder>
"""

from __future__ import annotations

import argparse
import re
import shutil
import sys
import tempfile
from pathlib import Path

import nibabel as nib
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "src"))

from larmorx_validation.freesurfer import blackbox  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

ITK = """#Insight Transform File V1.0
#Transform 0
Transform: MatrixOffsetTransformBase_double_3_3
Parameters: 1 0 0 0 1 0 0 0 1 {} {} {}
FixedParameters: 0 0 0
"""


def make(d: Path) -> None:
    r = np.random.default_rng(87)
    aff = np.array([[-1.2, 0, 0, 9], [0, 0.1, 1.1, -7], [0, -1.0, 0.1, 8], [0, 0, 0, 1]])
    ras = np.array([[-1.0, 0, 0, 7], [0, 0, 1.0, -6], [0, -1.0, 0, 6], [0, 0, 0, 1]])
    four = r.integers(0, 200, (13, 12, 11, 3)).astype(np.float32)
    nib.save(nib.MGHImage(four, aff), d / "four.mgz")
    for f in range(3):
        nib.save(nib.MGHImage(four[..., f], aff), d / f"one{f}.mgz")
    nib.save(nib.MGHImage(np.zeros((14, 13, 12), np.float32), ras), d / "like.mgz")
    centre = aff[:3, :3] @ (np.array(four.shape[:3]) / 2) + aff[:3, 3]
    moved = aff.copy()  # (its centre at 1 2 3)
    moved[:3, 3] += np.array([1.0, 2.0, 3.0]) - centre
    nib.save(nib.MGHImage(four[..., 0], moved), d / "moved.mgz")
    seg = r.choice([0, 2, 3, 41, 42, 17, 53], (13, 12, 11)).astype(np.int32)
    nib.save(nib.MGHImage(seg, aff), d / "seg.mgz")
    ctrl = (r.random((13, 12, 11)) < 0.2).astype(np.uint8)
    nib.save(nib.MGHImage(ctrl, aff), d / "ctrl.mgz")
    (d / "lh.txt").write_text("2 \n3 \n17 \n")
    (d / "rh.txt").write_text("41 \n42 \n53 \n")
    (d / "one.txt").write_text(ITK.format(1, 2, 3))
    (d / "two.txt").write_text(
        ITK.format(1, 2, 3) + "".join(ITK.format(10, 20, 30).splitlines(True)[2:])
    )
    (d / "x.lta").write_text(
        "type      = 1 # LINEAR_RAS_TO_RAS\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
        "1 0 0 1\n0 1 0 0.5\n0 0 1 -1\n0 0 0 1\n"
    )


SOAP = [
    "--seed",
    "1",
    "--mov",
    "one0.mgz",
    "--targ",
    "like.mgz",
    "--regheader",
    "--soap",
    "ctrl.mgz",
    "3",
]
CASES: dict[str, list[tuple[str, list[str]]]] = {
    "mri_convert": [
        ("like-frames", ["--like", "like.mgz", "four.mgz", "o.mgz"]),
        ("like-frames-lta", ["-at", "x.lta", "--like", "like.mgz", "four.mgz", "o.mgz"]),
        ("like-one", ["--like", "like.mgz", "one0.mgz", "o.mgz"]),
        *((f"like-frame-{f}", ["--like", "like.mgz", f"one{f}.mgz", "o.mgz"]) for f in range(3)),
        ("like-moved", ["--like", "like.mgz", "moved.mgz", "o.mgz"]),
        ("like-centre", ["--like", "like.mgz", "-ic", "1", "2", "3", "one0.mgz", "o.mgz"]),
        ("like-size", ["--like", "like.mgz", "-iis", "2", "one0.mgz", "o.mgz"]),
        (
            "like-directions",
            ["--like", "like.mgz", "-iid", "0", "1", "0", "-ijd", "1", "0", "0", "one0.mgz", "o.mgz"],
        ),
        ("like-reversed", ["--like", "like.mgz", "--left-right-reverse", "one0.mgz", "o.mgz"]),
        ("tables", ["--left-right-swap-label-table", "lh.txt", "rh.txt", "seg.mgz", "o.mgz"]),
        ("no-first-table", ["--left-right-swap-label-table", "no.txt", "rh.txt", "seg.mgz", "o.mgz"]),
        ("no-second-table", ["--left-right-swap-label-table", "lh.txt", "no.txt", "seg.mgz", "o.mgz"]),
    ],
    "lta_convert": [
        (f"itk-{n}", ["--initk", f"{n}.txt", "--src", "one0.mgz", "--trg", "like.mgz", "--outlta", "o.lta"])
        for n in ("one", "two")
    ],
    "mri_vol2vol": [
        ("soap", [*SOAP, "--o", "o.mgz"]),
        ("soap-inv", [*SOAP, "--inv", "--o", "o.mgz"]),
        ("soap-disp", [*SOAP, "--disp", "d.mgz"]),
        ("crop", ["--mov", "one0.mgz", "--reg", "x.lta", "--crop", "2", "--o", "o.mgz"]),
        ("crop-disp", ["--mov", "one0.mgz", "--reg", "x.lta", "--crop", "2", "--disp", "d.mgz"]),
    ],
}  # fmt: skip


def mask(text: str) -> str:
    text = re.sub(r"^(#VMPC# \S+ VmPeak|valid   :) .*", r"\1 <M>", text, flags=re.M)
    text = re.sub(
        r"^(sysname|hostname|machine|user|cwd|# created|# transform file).*",
        r"\1 <N>",
        text,
        flags=re.M,
    )
    return re.sub(r"(created by|by) \S+ on .*", r"\1 <T>", text)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--port", required=True)
    ap.add_argument("--scratch", type=Path, required=True)
    a = ap.parse_args()
    ws, bad = workspace(), 0
    a.scratch.mkdir(parents=True, exist_ok=True)
    top = Path(tempfile.mkdtemp(prefix="decided-", dir=a.scratch))
    src = top / "in"
    src.mkdir()
    make(src)
    held: dict[str, np.ndarray] = {}
    for program, cases in CASES.items():
        probe = blackbox.Probe(
            program=program, cases=lambda *_: [], inputs={}, mask=mask, mask_files=mask, cut=True
        )
        for name, words in cases:
            case, root = blackbox.Case(name, words), top / "run"
            root.mkdir()
            got = {}
            for mode in ("fs", "reproduce", "fix"):
                own = [
                    a.port,
                    "--n-threads",
                    "1",
                    "--upstream-defects",
                    mode,
                    "freesurfer",
                    program,
                ]
                got[mode] = blackbox.run_side(
                    probe, case, None if mode == "fs" else own, src, root, ws, 120
                )
            said = [f"{program} {name}: FreeSurfer {got['fs'][0]}"]
            for mode in ("reproduce", "fix"):
                found = blackbox.differences(case, mode, got["fs"], got[mode], probe)
                notes = [n for n in got[mode][3] if n != "FS-01"]
                wrong = bool(found) and (mode == "reproduce" or not got[mode][3])
                bad += wrong
                said.append(
                    f"{mode} {got[mode][0]} {'DIFFERS ' + str(found[0])[:160] if wrong else 'noted' if found else 'the same'} {','.join(notes)}"
                )
            print("; ".join(said))
            if "o.mgz" in got["fix"][4]:
                held[name] = np.asarray(nib.load(got["fix"][4]["o.mgz"]).dataobj)
            shutil.rmtree(root)
    whole = held["like-frames"]
    checks = {
        "every frame of --like is the frame alone": whole.shape[-1] == 3
        and all(np.array_equal(whole[..., f], held[f"like-frame-{f}"]) for f in range(3)),
        "a centre given is the centre the file could have told": np.array_equal(
            held["like-centre"], held["like-moved"]
        ),
    }
    for what, ok in checks.items():
        bad += not ok
        print(what, "yes" if ok else "NO")
    shutil.rmtree(top)
    print("DECIDED-PASS" if not bad else f"DECIDED-FAIL {bad}")
    return bad > 0


if __name__ == "__main__":
    sys.exit(main())
