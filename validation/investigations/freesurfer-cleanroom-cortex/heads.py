# SPDX-License-Identifier: Apache-2.0
"""`mris_ca_label` on real heads with FreeSurfer's own atlases (README.md).

    python -P heads.py recorded --candidate '<command line>' [--only <head,...>]
        recon-all's six calls on the recorded heads, against the annotations and the lines recon-all recorded; FreeSurfer
        does not run
    python -P heads.py changed --candidate '<command line>' [--only <names>] [--jobs 2]
        FreeSurfer's program beside the candidate on heads changed by the case's own seed (every vertex of the surface
        moved, the sulcal depth with noise), so that nothing can be fitted to them beforehand; in both of larmorx's modes

A candidate's ``{mode}`` becomes ``reproduce`` (which must give FreeSurfer's results) and ``fix``.
"""

from __future__ import annotations

import argparse
import shlex
import shutil
import subprocess
import sys
import time
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import nibabel as nb
import numpy as np
from larmorx_validation import oracle_cache
from larmorx_validation.parity import freesurfer_words
from larmorx_validation.parity.freesurfer_lines import said_in_log

sys.path.insert(0, str(Path(__file__).resolve().parent))
import probe as own

probe = own.load()

HEADS = ("ds000005", "ds000228", "ds002422", "ds004173", "ds005003", "ds005454")
#: recon-all's atlases by the annotation they give.
ATLASES = {
    "aparc": "DKaparc.atlas.acfb40.noaparc.i12.2016-08-02",
    "aparc.a2009s": "CDaparc.atlas.acfb40.noaparc.i12.2016-08-02",
    "aparc.DKTatlas": "DKTaparc.atlas.acfb40.noaparc.i12.2016-08-02",
}
CALL = "-l ../label/{h}.cortex.label -aseg ../mri/aseg.presurf.mgz -seed 1234 sub {h} ../surf/{h}.sphere.reg {atlas} ../label/{h}.out.annot"
END = "sub {h} ../surf/{h}.sphere.reg {atlas} ../label/{h}.out.annot"
#: Each case: the head, the hemisphere, the atlas, the arguments.
CASES = {
    "recon-aparc": ("ds000005", "lh", ATLASES["aparc"], CALL),
    "recon-a2009s": ("ds005003", "rh", ATLASES["aparc.a2009s"], CALL),
    "recon-dkt": ("ds000228", "lh", ATLASES["aparc.DKTatlas"], CALL),
    "two-inputs": ("ds004173", "rh", "destrieux.simple.2009-07-29", CALL),
    "two-inputs-2005": ("ds002422", "lh", "atlas2005_simple", f"-seed 7 -minarea 0.3 -p p.mgz {END}"),
    "normalized": ("ds005454", "lh", "_trans_toSulc", f"-seed 99 -p p.mgz {END}"),
    "dkt40": ("ds005454", "rh", "DKTatlas40", f"-seed 21 -nbrs 1 -p p.mgz {END}"),
    "dkt2020": ("ds000005", "rh", "DKTaparc.atlas.acfb40.noaparc.i12.2020-05-13", f"-seed 5 -nbrs 3 -f 3 -aseg ../mri/aseg.presurf.mgz {END}"),
    "novar": ("ds002422", "rh", ATLASES["aparc"], f"-seed 3 -novar -f 0 -l ../label/{{h}}.cortex.label {END}"),
    "refine": ("ds000228", "rh", ATLASES["aparc"], f"-seed 12 -r aparc.a2009s.annot -long -aseg ../mri/aseg.presurf.mgz {END}"),
    "read": ("ds004173", "lh", ATLASES["aparc.a2009s"], f"-seed 12 -r ../label/{{h}}.aparc.annot -l ../label/{{h}}.cortex.label {END}"),
    "white": ("ds005003", "lh", "curvature.buckner40.filled.desikan_killiany.2010-03-25", f"-seed 8 -orig white -minarea 0 {END}"),
}  # fmt: skip


def runs() -> Path:
    return probe.workspace() / "oracles" / "freesurfer-8.2.0" / "runs"


def subject(head: str) -> Path:
    folder = next(iter(sorted(runs().glob(f"{head}*-classic")))) / "subjects"
    return next(p for p in folder.glob("sub-*") if (p / "label/lh.aparc.annot").is_file())


def root() -> Path:
    return probe.workspace() / "oracles" / "inputs" / "fs-ca-label-clean-room" / "heads"


def environment() -> dict[str, str]:
    fs = probe.workspace() / probe.FS_HOME
    env = {"PATH": f"{fs / 'bin'}:/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "SUBJECTS_DIR": "../..",
           "OMP_NUM_THREADS": "1", "USER": "probe", "FS_DISABLE_LANG": "1"}  # fmt: skip
    env.update(probe.freesurfer_env())
    return env


def inputs(d: Path, head: str, hemi: str, seed: str | None) -> Path:
    """A subject with the files a call reads, changed by ``seed`` (None: as recorded); its folder ``scripts``."""
    shutil.rmtree(d, ignore_errors=True)
    src, to = subject(head), d / "sub"
    for name in (f"surf/{hemi}.smoothwm", f"surf/{hemi}.white", f"surf/{hemi}.sphere.reg", f"surf/{hemi}.sulc",
                 f"label/{hemi}.cortex.label", f"label/{hemi}.aparc.annot", f"label/{hemi}.aparc.a2009s.annot",
                 "mri/aseg.presurf.mgz", "mri/transforms/talairach.xfm"):  # fmt: skip
        (to / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src / name, to / name)
    (to / "scripts").mkdir()
    if seed is not None:
        rng = np.random.default_rng(zlib.crc32(seed.encode()))
        for name, far in (("smoothwm", 0.05), ("white", 0.05), ("sphere.reg", 0.02)):
            path = to / "surf" / f"{hemi}.{name}"
            data = bytearray(path.read_bytes())
            # (the positions alone: after the mark, two lines and the counts)
            at = data.index(b"\n\n") + 2
            n = int.from_bytes(data[at : at + 4])
            v = np.frombuffer(bytes(data[at + 8 : at + 8 + 12 * n]), ">f4").astype(np.float32)
            v = v + rng.normal(0, far, v.shape).astype(np.float32)
            data[at + 8 : at + 8 + 12 * n] = v.astype(">f4").tobytes()
            path.write_bytes(bytes(data))
        path = to / "surf" / f"{hemi}.sulc"
        s = nb.freesurfer.read_morph_data(path)
        s = s + rng.normal(0, 0.05, s.shape)
        nb.freesurfer.write_morph_data(path, s.astype(np.float32))
    return to / "scripts"


def words(text: str, hemi: str, atlas: str) -> list[str]:
    side = "" if atlas.startswith("_") else "."
    name = probe.workspace() / probe.FS_HOME / "average" / f"{hemi}{side}{atlas}.gcs"
    return text.format(h=hemi, atlas=name).split()


def candidate(command: str, mode: str, argv: list[str], cwd: Path) -> subprocess.CompletedProcess:
    return subprocess.run([*shlex.split(command.replace("{mode}", mode)), *argv], env=environment(), cwd=cwd,
                          capture_output=True, text=True, errors="replace")  # fmt: skip


def difference(a: Path, b: Path) -> str:
    """What two files of one name differ in; an empty text for none."""
    same, why = probe.same_result(a, b)
    return "" if same else probe.vertices(a, b) if a.suffix == ".annot" else why


def one(name: str, args: argparse.Namespace) -> tuple[bool, str]:
    head, hemi, atlas, text = CASES[name]
    argv = words(text, hemi, atlas)
    freesurfer_words.refuse(argv)
    since = time.monotonic()
    said, good = [], True
    try:
        cwd = inputs(root() / f"{name}-fs", head, hemi, name)
        given = {str(q.relative_to(cwd.parent)) for q in cwd.parent.rglob("*") if q.is_file()}
        done = oracle_cache.run(["mris_ca_label", *argv], env=environment(), cwd=cwd, outputs=[cwd.parent],
                                policy=probe.POLICY, timeout=1800, runner="mris-ca-label-heads",
                                inputs=sorted(q for q in cwd.parent.rglob("*") if q.is_file()))  # fmt: skip
        theirs = probe.files_of(cwd.parent, given)
        for mode in ("reproduce", "fix"):
            here = inputs(root() / f"{name}-{mode}", head, hemi, name)
            p = candidate(args.candidate, mode, argv, here)
            ours = probe.files_of(here.parent, given)
            err, notes = probe.split_notices(p.stderr)
            off = (
                []
                if done.returncode == p.returncode
                else [f"exit {done.returncode} / {p.returncode}"]
            )
            if probe.mask(done.stdout) != probe.mask(p.stdout):
                off.append("standard output")
            if done.stderr.replace("\0", "") != err.replace("\0", ""):
                off.append("standard error")
            if sorted(theirs) != sorted(ours):
                off.append(f"files {sorted(theirs)} / {sorted(ours)}")
            off += [
                f"{k}: {t}"
                for k in sorted(set(theirs) & set(ours))
                if (t := difference(theirs[k], ours[k]))
            ]
            good &= not off or (mode == "fix" and bool(notes))
            said.append(
                f"{mode}: {'same' if not off else '; '.join(off)} {notes if mode == 'fix' else ''}"
            )
    finally:
        for who in ("fs", "reproduce", "fix"):
            shutil.rmtree(root() / f"{name}-{who}", ignore_errors=True)
    return (
        good,
        f"{name}: status {done.returncode}, {len(theirs)} files; {'; '.join(said)} ({time.monotonic() - since:.0f} s)",
    )


def lines(src: Path, last: str, ours: subprocess.CompletedProcess) -> tuple[list[str], list[str]]:
    """recon-all's recorded lines of the call that wrote ``last``, and ours: standard output without the names of the
    folders and the time."""
    err, _ = probe.split_notices(ours.stderr)
    said = [s for s in said_in_log(src, "mris_ca_label", last) if s and s not in err.splitlines()]

    def kept(all_: list[str]) -> list[str]:
        return [probe.mask(s) for s in all_ if "surface from" not in s and "output to" not in s]

    return kept(said), kept(ours.stdout.splitlines())


def recorded(head: str, args: argparse.Namespace) -> tuple[bool, str]:
    """recon-all's six calls on a head."""
    off, src = [], subject(head)
    for hemi in ("lh", "rh"):
        for name, atlas in ATLASES.items():
            cwd = inputs(root() / f"recorded-{head}", head, hemi, None)
            p = candidate(args.candidate, "reproduce", words(CALL, hemi, atlas), cwd)
            made = cwd.parent / "label" / f"{hemi}.out.annot"
            what = difference(src / "label" / f"{hemi}.{name}.annot", made)
            if p.returncode or what:
                off.append(f"{hemi}.{name}: status {p.returncode}, {what}")
            theirs, ours = lines(src, f"{hemi}.{name}.annot", p)
            if theirs != ours:
                pairs = zip(theirs, ours, strict=False)
                first = next((f"{a!r} / {b!r}" for a, b in pairs if a != b), "one is longer")
                off.append(f"{hemi}.{name}: the lines ({first})")
            shutil.rmtree(cwd.parents[1])
    return (
        not off,
        f"{head}: {'six annotations and their lines the same' if not off else '; '.join(off)}",
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("what", choices=("recorded", "changed"))
    ap.add_argument("--candidate", required=True)
    ap.add_argument("--only")
    ap.add_argument("--jobs", type=int, default=1)
    args = ap.parse_args()
    names = HEADS if args.what == "recorded" else tuple(CASES)
    names = [n for n in names if not args.only or n in args.only.split(",")]
    run = recorded if args.what == "recorded" else one
    bad = 0
    with ThreadPoolExecutor(args.jobs) as pool:
        for good, text in pool.map(lambda n: run(n, args), names):
            bad += not good
            print(text, flush=True)
    print(f"HEADSDONE {bad} of {len(names)} differ")
    return 1 if bad else 0


if __name__ == "__main__":
    raise SystemExit(main())
