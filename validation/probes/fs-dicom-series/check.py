# SPDX-License-Identifier: Apache-2.0
"""What FreeSurfer 8.2.0's programs make of a DICOM file, against larmorx's, on real and made-up series.

    python -P validation/probes/fs-dicom-series/check.py [--set plain ...] [--data FOLDER ...] [--json out.json]

CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS.

A program that is given one DICOM file reads its whole series. For each file chosen from the data (the
49 public validation sets of dcm2niix's authors, ``validation/investigations/dcm2niix/fetch_dcm_qa.py``;
some files of every folder) the official program and larmorx's run with the same arguments, each in a
folder of its own; compared: the exit status, every line on both streams, the files' names and every
byte of them but the command line that the volumes keep. ``--set`` names the calls (``SETS``).

Where the two differ, the official program runs again with its memory filled with a pattern: what then
differs from its first run was never set by it, and is counted apart; so is a run that crashes. A
folder is read in the order the disk lists it, so no run is ever served from the oracle-output cache.
``--fix`` compares larmorx's corrected answer and counts the defects that changed it: a difference
without a notice is an error.
"""

from __future__ import annotations

import argparse
import collections
import concurrent.futures
import gzip
import json
import re
import shlex
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "validation" / "src"))

from larmorx_validation import oracle_cache  # noqa: E402
from larmorx_validation.freesurfer_unit import FS_HOME, freesurfer_env  # noqa: E402
from larmorx_validation.oracle_cache.store import workspace  # noqa: E402

PORT = REPO / "crates-freesurfer" / "target" / "release" / "larmorx-freesurfer"

#: The calls: ``@`` is the DICOM file, ``@/`` its folder, ``@@`` the file and an ``@``; ``NAME=value`` before the program sets a variable.
SETS: dict[str, list[str]] = {
    "plain": ["mri_convert @ o.mgz"],
    "info": ["mri_info @"],
    "options": [
        "mri_convert --dcm2niix-no-ForceStackSameSeries @ o.mgz",
        "mri_convert --dcm2niix-opts v=1 @ o.nii.gz",
        "mri_convert --dcm2niix-opts m=2,v=2,i=y,p=n @ o.mgz",
        "mri_convert --dcm2niix-singlefile @ o.mgz",
        "mri_convert --dcm2niix-info-dump i.txt -siemens-ascii-dump -siemens-ascii-alt-dump @ o.mgz",
        "mri_convert -dcm2niix-createBIDS --dcm2niix-outdir . @ o.mgz",
        "mri_convert --dcm2niix-opts b=y,ba=n,f=%f_%p_%t,t=y,o=. @ o.mgz",
        "mri_convert --dcm2niix-opts x=y @ o.mgz",
        "mri_convert -nth 0 @ o.mgz",
        "mri_convert -it dicom @ o.mgz",
        "mri_convert -it siemens_dicom @ o.mgz",
        "NII_RESCALE_OFF=1 mri_convert @ o.mgz",
        "mri_convert --no-rescale-dicom --bvec-scanner @ o.mgz",
        "mri_convert -vs 4 4 4 @ o.mgz",
        "mri_convert --out_orientation RAS -odt float @ o.nii",
        "mri_convert --first-dicom f.txt @ o.mgz",
        "mri_convert --split @ o.mgz",
        "mri_convert -ro @ --in_info",
    ],
    # other names for it, and what mri_convert does after it read a volume
    "more": [
        "mri_convert @/ o.mgz",
        "mri_info @/",
        "mri_convert @#0 o.mgz",
        "mri_convert @#0:1 o.mgz",
        "mri_convert @@dicom o.mgz",
        "mri_convert -it cor @ o.mgz",
        "mri_convert --in_info @ o.mgz",
        "mri_convert --in_stats @ o.mgz",
        "mri_convert --dcm2niix-dicom-flist @/ @ o.mgz",
        "mri_convert -zgez @ o.mgz",
        "mri_convert -oi -oc 1 2 3 @ o.mgz",
        "mri_convert --dcm2niix-opts f=a/%d,b=y,o=. @ o.mgz",
        "mri_convert -dicomread0 @ o.img",
        "mri_convert @ o.mnc",
        "mri_convert -f 0 @ o.mgz",
        "mri_convert --mid-frame @ o.mgz",
        "mri_convert -vs 2 2 2 @ o.mgz",
        # (256 voxels a side for every frame: too large for a series of many)
        "mri_convert -c @ o.mgz",
    ],
    # other programs that read volumes, each through MRIread and its kin
    "programs": [
        "mri_binarize --i @ --min 10 --o o.mgz",
        "mri_concat @ --mean --o o.mgz",
        "mri_convert --no-dcm2niix @ o.mgz",
        "mri_diff @ @",
        "mri_vol2vol --mov @ --targ @ --regheader --o o.mgz",
        "mri_vol2vol --mov @ --targ $FREESURFER_HOME/average/mni305.cor.mgz --regheader --o o.mgz",
        "mri_mask @ @ o.mgz",
        "mris_calc -o o.mgz @ mul 2",
        "mri_segstats --i @ --seg @ --sum s.txt",
        "mri_normalize -n 1 @ o.mgz",
        "lta_convert --inlta identity.nofile --src @ --trg $FREESURFER_HOME/average/mni305.cor.mgz --outlta o.lta",
        "mri_info --vox2ras --tr --te --ti --flip_angle --dim --res --orientation @",
        "mri_robust_register --mov @ --dst $FREESURFER_HOME/average/mni305.cor.mgz --lta o.lta --satit --maxit 1",
        "mri_coreg --mov @ --ref $FREESURFER_HOME/average/mni305.cor.mgz --reg o.lta --dof 3 --ftol .1 --linmintol .1 --nitersmax 1 --sep 8",
        "AntsDenoiseImageFs -i @ -o o.mgz",
        "mri_add_xform_to_header none.xfm @ o.mgz",
        "mri_fill @ o.mgz",
        "mri_pretess @ 255 @ o.mgz",
        "mri_edit_wm_with_aseg @ @ @ o.mgz",
    ],
}

#: Defects of dcm2niix that end it, or read memory it does not own (docs/findings/dcm2niix-*.md).
MEMORY = {"DCM-13", "DCM-17", "DCM-19", "DCM-22", "DCM-26", "DCM-31"}
#: Memory contents in FreeSurfer's own part: the scale factors past the last one told; a voxel outside
#: a volume (what mri_fill and mri_normalize do with several frames, whatever the file's format).
CONTENTS = {"FS-2123", "FS-53"}
NOT_DICOM = (".json", ".md", ".sh", ".py", ".txt", ".bval", ".bvec", ".pdf", ".zip", ".nii", ".gz")


def chosen(top: Path, per_folder: int) -> list[Path]:
    """Some files of every folder, evenly spread over their names."""
    out = []
    for at in [top, *sorted(p for p in top.rglob("*") if p.is_dir())]:
        its = sorted(p for p in at.iterdir() if p.is_file() and p.name[0] != ".")
        its = [p for p in its if p.suffix not in NOT_DICOM and p.stat().st_size > 300]
        n = per_folder
        if len(its) > n:
            its = [its[round(i * (len(its) - 1) / max(n - 1, 1))] for i in range(n)]
        out += its
    return out


def volume(data: bytes) -> tuple:
    """An MGH volume: its bytes without the command lines it keeps."""
    if data[:2] == b"\x1f\x8b":
        data = gzip.decompress(data)
    if len(data) < 284:
        return data, []
    _, w, h, d, n, kind = struct.unpack(">6i", data[:24])
    voxels = w * h * d * n * {0: 1, 1: 4, 3: 4, 4: 2, 10: 2}.get(kind, 0)
    at = 284 + voxels + 20
    tags = []
    while at + 12 <= len(data):
        tag, size = struct.unpack(">iq", data[at : at + 12])
        if size < 0 or at + 12 + size > len(data):
            tags.append(data[at:])
            break
        if tag != 3:  # TAG_CMDLINE
            tags.append((tag, data[at + 12 : at + 12 + size]))
        at += 12 + size
    return data[: 284 + voxels + 20], tags


def content(path: Path) -> object:
    data = path.read_bytes()
    if path.suffix in (".mgz", ".mgh"):
        return volume(data)
    if path.name.endswith(".nii.gz"):
        data = gzip.decompress(data)
    if path.name.endswith((".nii", ".nii.gz")):  # the time in FreeSurfer's own extension
        data = (
            re.sub(rb"TimeStamp: \d{4}/\d\d/\d\d-\d\d:\d\d:\d\d", b"TimeStamp: <T>", data[:20000])
            + data[20000:]
        )
    return data


def where(a: object, b: object) -> str:
    if isinstance(a, tuple) and isinstance(b, tuple):
        if a[0] == b[0]:
            return f"tags {a[1]!r:.150} | {b[1]!r:.150}"
        a, b = a[0], b[0]
    if a is None or b is None:
        return "only " + ("larmorx's" if a is None else "FreeSurfer's")
    n = sum(x != y for x, y in zip(a, b, strict=False))
    at = next(
        (i for i, (x, y) in enumerate(zip(a, b, strict=False)) if x != y), min(len(a), len(b))
    )
    more = ""
    if len(a) < 100_000:
        more = f": {a[max(0, at - 40) : at + 60]!r} | {b[max(0, at - 40) : at + 60]!r}"
    return f"byte {at} of {len(a)} ({len(b)}), {n} bytes differ{more}"


#: What a run says of itself: its program's place, its folder, the moment, the time and memory it took, a
#: field that no constructor of FreeSurfer's sets.
OWN = [
    (rb"^\S*/(mri_\w+|mris_\w+|lta_convert|Ants\w+) ", rb"\1 "),
    (rb"^(#VMPC# \S+ VmPeak|valid   :) .*", rb"\1 <M>"),
    (rb"\d+ minutes and \d+ seconds", b"<T>"),
    (rb"(created by|CreationTime|TimeStamp:?|timestamp|cmdline) .*", rb"\1 <T>"),
]


def plain(text: bytes, folder: Path) -> bytes:
    text = text.replace(str(folder).encode(), b"<DIR>")
    for pattern, by in OWN:
        text = re.sub(pattern, by, text, flags=re.M)
    return text


class Side:
    """One program's run: its status, its lines, its files."""

    def __init__(self, status: int | None, out: bytes, err: bytes, folder: Path) -> None:
        # (the oracle's runner gives text: bytes that are none are replaced)
        out, err = (b.decode("utf-8", "replace").encode() for b in (out, err))
        errors, sep, notes = err.partition(b"larmorx: upstream defect ")
        self.status = status
        self.noted = re.findall(rb"(?:FS|DCM)-\d+(?= \()", sep + notes)
        self.noted = [x.decode() for x in self.noted]
        out, errors = (plain(b, folder) for b in (out, errors))
        self.out = out.splitlines()
        self.err = errors.splitlines()
        its = sorted(p for p in folder.rglob("*") if p.is_file())
        self.files = {str(p.relative_to(folder)): content(p) for p in its}
        for name, data in self.files.items():
            if name.endswith((".lta", ".dat", ".txt", ".log")):
                self.files[name] = plain(data, folder)

    def differs(self, other: Side) -> list[str]:
        out = []
        if self.status != other.status:
            out.append(f"status {self.status} | {other.status}")
        for what in ("out", "err"):
            a, b = getattr(self, what), getattr(other, what)
            if a != b:
                pairs = ((x, y) for x, y in zip(a, b, strict=False) if x != y)
                x, y = next(pairs, (f"{len(a)} lines", f"{len(b)} lines"))
                out.append(f"{what} {x!r:.260} | {y!r:.260}")
        for name in sorted({*self.files, *other.files}):
            a, b = self.files.get(name), other.files.get(name)
            if a != b:
                out.append(f"{name} {where(a, b)}")
        return out


def variables(call: list[str]) -> tuple[dict[str, str], list[str]]:
    env = {}
    while "=" in call[0]:
        name, _, value = call[0].partition("=")
        env[name] = value
        call = call[1:]
    return env, call


def refuse(env: dict[str, str], call: list[str]) -> None:
    """An official program with a debug or diagnostic setting prints the licence file: never started."""
    words = [w for w in call[1:] if re.match(r"(?i)--?g?(debug|diag)", w) or w == "-v"]
    names = [k for k in env if "DEBUG" in k.upper() or k.upper().startswith("DIAG")]
    if words or names:
        raise SystemExit(f"never given to an official program: {', '.join(words + names)}")


def official(call: list[str], folder: Path, perturb: int = 0) -> Side:
    more, call = variables(call)
    refuse(more, call)
    home = workspace() / FS_HOME / "bin"
    env = {
        "PATH": f"{home}:/usr/bin:/bin",
        "LC_ALL": "C",
        "LANG": "C",
        "OMP_NUM_THREADS": "1",
        "FS_DISABLE_LANG": "1",
        "USER": "probe",
        **freesurfer_env(),
        **more,
    }
    if perturb:
        env |= {"MALLOC_PERTURB_": str(perturb), "GLIBC_TUNABLES": "glibc.malloc.tcache_count=0"}
    folder.mkdir()
    done = oracle_cache.run(
        call,
        env=env,
        cwd=folder,
        outputs=[folder],
        policy=oracle_cache.Policy(
            threads=1,
            family="freesurfer",
            formats="freesurfer",
            never="a folder of DICOM files is read in the order the disk lists it",
        ),
        timeout=900,
        runner="fs-dicom-series-probe",
        inputs=[],
    )

    def data(s: str | bytes) -> bytes:
        return s.encode("utf-8", "surrogateescape") if isinstance(s, str) else s

    return Side(done.returncode, data(done.stdout), data(done.stderr), folder)


def larmorx(call: list[str], folder: Path, mode: str, args: argparse.Namespace) -> Side:
    more, call = variables(call)
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "USER": "probe", **freesurfer_env()}
    folder.mkdir()
    command = [str(args.port), "--n-threads", str(args.threads)]
    command += ["--upstream-defects", mode, "freesurfer"]
    done = subprocess.run(
        [*command, *call], env=env | more, cwd=folder, capture_output=True, timeout=900
    )
    return Side(done.returncode, done.stdout, done.stderr, folder)


def case(call: str, file: Path, args: argparse.Namespace) -> tuple[str, list[str], list[str]]:
    home = str(workspace() / FS_HOME)
    words = [
        w.replace("@/", f"{file.parent}/").replace("@@", f"{file}\0") for w in shlex.split(call)
    ]
    words = [w.replace("@", str(file)).replace("\0", "@") for w in words]
    words = [w.replace("$FREESURFER_HOME", home) for w in words]
    with tempfile.TemporaryDirectory(dir=args.scratch) as scratch:
        at = Path(scratch)
        theirs = official(words, at / "a")
        ours = larmorx(words, at / "b", "fix" if args.fix else "reproduce", args)
        crash = theirs.status is None or theirs.status < 0
        if crash and ours.status in (134, 139) and not args.fix:
            return "crash", [], ours.noted
        if args.fix:
            # (larmorx takes a folder's files by name, FreeSurfer as the disk lists them: what is said of
            # each file comes in another order)
            for side in (theirs, ours):
                side.out, side.err = sorted(side.out), sorted(side.err)
        other = theirs.differs(ours)
        if not other:
            return "same", [], ours.noted
        if args.fix:
            return ("noted" if ours.noted else "different"), other, ours.noted
        if crash:
            known = (MEMORY | CONTENTS).intersection(ours.noted)
            return ("crash_known" if known else "crash_not_here"), other, ours.noted
        freed = ours.status == 139 and "FS-2103" in ours.noted
        if CONTENTS.intersection(ours.noted) or freed:
            # (mri_convert writes an image it has freed: by luck another volume that lies there now)
            return "never_set", other, ours.noted
        again = official(words, at / "c", 165)
        steady = theirs.differs(again)
        if steady:
            kept = [
                x for x in other if x.split(" ", 1)[0] not in {y.split(" ", 1)[0] for y in steady}
            ]
            if not kept:
                return "never_set", other, ours.noted
        return "different", other, ours.noted


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--set", action="append", choices=sorted(SETS))
    ap.add_argument("--call", action="append", help="a call of your own (@: the file)")
    ap.add_argument("--data", nargs="+", type=Path)
    ap.add_argument("--per-folder", type=int, default=2)
    ap.add_argument("--every", type=int, default=1, help="every n-th file chosen")
    ap.add_argument("--fix", action="store_true")
    ap.add_argument("--port", type=Path, default=PORT, help="larmorx-freesurfer's program")
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--threads", type=int, default=1)
    ap.add_argument("--scratch", type=Path, default=Path(tempfile.gettempdir()))
    ap.add_argument("--show", type=int, default=30)
    ap.add_argument("--json", type=Path, help="the counts, written after every call")
    ap.add_argument("--go-on", action="store_true", help="leave out the calls --json has already")
    args = ap.parse_args()
    qa = workspace() / "oracles" / "inputs" / "dcm2niix" / "qa"
    tops = args.data or sorted(p for p in qa.iterdir() if p.is_dir())
    files = [f for top in tops for f in chosen(top, args.per_folder)][:: args.every]
    calls = [c for s in args.set or [] for c in SETS[s]] + (args.call or [])
    calls = calls or SETS["plain"]
    args.port = args.port.resolve()
    counts: dict[str, collections.Counter] = {}
    noted: collections.Counter = collections.Counter()
    if args.go_on and args.json and args.json.is_file():
        before = json.loads(args.json.read_text(encoding="utf-8"))
        counts = {c: collections.Counter(n) for c, n in before["calls"].items() if c in calls}
        noted.update(before["defects_noted"])
    shown = 0
    summary: dict = {}
    total: collections.Counter = collections.Counter()
    for call in [c for c in calls if c not in counts]:
        ended: collections.Counter = collections.Counter()
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
            results = pool.map(lambda f, c=call: case(c, f, args), files)
            for file, (end, other, notes) in zip(files, results, strict=True):
                ended[end] += 1
                noted.update(set(notes))
                tell = end in ("different", "crash_not_here", "crash_known", "never_set")
                if tell and shown < args.show:
                    shown += 1
                    print(f"{end}: {call.replace('@', str(file))}", flush=True)
                    for line in other[:4]:
                        print("    ", line.encode("ascii", "backslashreplace").decode())
        counts[call] = ended
        total = sum(counts.values(), collections.Counter())
        summary = {
            "mode": "fix" if args.fix else "reproduce",
            "files": len(files),
            "calls": {c: dict(sorted(n.items())) for c, n in counts.items()},
            "all": dict(sorted(total.items())),
            "defects_noted": dict(sorted(noted.items())),
        }
        if args.json:
            args.json.write_text(json.dumps(summary, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(summary, indent=1))
    return int(bool(total["different"] or total["crash_not_here"]))


if __name__ == "__main__":
    sys.exit(main())
