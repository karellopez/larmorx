# SPDX-License-Identifier: Apache-2.0
"""Parity of ``mris_preproc`` (the clean room of crate larmorx-fs-cortex, written from ``specs/mris_preproc.md``) with FreeSurfer 8.2.0's
script, which is run, never opened."""

from __future__ import annotations

import contextlib
import re
import shutil
from collections import Counter
from collections.abc import Callable, Iterator
from pathlib import Path

import nibabel as nib
import numpy as np

from larmorx_validation.oracle_cache.store import workspace
from larmorx_validation.parity import freesurfer_surf2surf as surf2surf
from larmorx_validation.parity.freesurfer_bbregister import DATE
from larmorx_validation.parity.freesurfer_file_names import available, freesurfer_env
from larmorx_validation.parity.freesurfer_lines import Files, Folder, Lines, compare_lines, folder
from larmorx_validation.parity.freesurfer_segreg import ball, run_lines
from larmorx_validation.parity.freesurfer_vol2surf import person, surface, turned, volumes
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-preproc"
PROGRAM = "mris_preproc"

STATS = """# Title Segmentation Statistics
# Measure BrainSeg, BrainSegVol, Brain Segmentation Volume, 1100000.000000, mm^3
# Measure EstimatedTotalIntraCranialVol, eTIV, Estimated Total Intracranial Volume, {}, mm^3
"""


def fill(folder: Path) -> None:
    """The subjects ``s1`` and ``s3`` (642 vertices a hemisphere), ``s2`` (162), a common one, mirrored ones, and what a group's script reads
    of them: measures, volumes with their registrations, lists of subjects, values made before, FS-FAST's sessions."""
    surf2surf.fill(folder)
    r = np.random.default_rng(47)
    person(folder / "fsaverage", r, 3, (4, 4, -7))
    surf2surf.more(folder / "fsaverage", 3, r)
    unit, faces = ball(3)
    for s, tilt in (("s1", (1, 2, 3)), ("s3", (-4, 0, 6))):
        at = folder / s
        for h in ("lh", "rh"):
            surface(at / f"surf/{h}.s2.sphere.reg", 100 * unit @ turned(tilt), faces)
            measure = (1 + r.random(642)).astype(np.float32)
            nib.freesurfer.write_morph_data(at / f"surf/{h}.volume", measure)
            (at / "other").mkdir(exist_ok=True)
            nib.freesurfer.write_morph_data(at / f"other/{h}.gain", 2 * measure)
            codes = r.integers(0, 5, 642).astype(np.float32)
            nib.save(nib.MGHImage(codes[:, None, None], np.eye(4)), at / f"label/{h}.codes.mgz")
            nib.freesurfer.write_morph_data(at / f"label/{h}.codes", codes)
            for name, end in (("made", "mgh"), ("done", "mgz")):
                values = r.normal(2, 1, 642).astype(np.float32)
                values[r.random(642) < 0.1] = 0
                nib.save(
                    nib.MGHImage(values[:, None, None], np.eye(4)), at / f"surf/{h}.{name}.{end}"
                )
        (at / "stats").mkdir()
        (at / "stats/aseg.stats").write_text(STATS.format(f"{r.uniform(1.2e6, 1.8e6):.6f}"))
        # the mirrored self: the same files, its registered spheres turned otherwise
        for d in ("surf", "label"):
            shutil.copytree(at / d, at / "xhemi" / d)
        for h in ("lh", "rh"):
            surface(at / f"xhemi/surf/{h}.sphere.reg", 100 * unit @ turned(tilt), faces)
    shutil.copytree(folder / "s1", folder / "s1.long.b")
    volumes(folder, r, (18, 16, 14), "-all")
    volumes(folder, r, (8, 7, 5), "")
    rows = "0.99501 0.09980 0.001 0.5\n0.002 0.003 1.0 -0.7\n0.0998 -0.99501 0.004 0.3\n0 0 0 1\n"
    for s in ("s1", "s2", "s3"):
        (folder / f"{s}.dat").write_text(f"{s}\n5.0\n6.0\n0.15\n{rows}round\n")
    text = (folder / "to-orig.lta").read_text()
    (folder / "s3.lta").write_text(text.replace("subject s1", "subject s3"))
    (folder / "list.txt").write_text("s1 s3\n\n  s1\n")
    (folder / "pairs.txt").write_text("s1\ns3\ns3\ns1")
    (folder / "group.fsgd").write_text(
        "GroupDescriptorFile 1\nTitle made\nClass Main\nVariables Age\nInput s1 Main 30\nInput s3 Main 40\n"
    )
    (folder / "table.dat").write_text("fsid age\n# s2 3\ns1 30\n\ns3 40\n")
    (folder / "table-cr.dat").write_text("fsid age\rs1 30\rs3 40\r")
    (folder / "long.dat").write_text("fsid fsid-base age\ns1 b 30\n")
    odd(folder)
    sessions(folder)
    # FreeSurfer's folder by a short name (surf2surf's fill makes it only where FreeSurfer is)
    for name in ("keep", "work"):
        (folder / name).mkdir()
        (folder / name / "mine.txt").write_text("mine\n")
    for name in ("old.log", "kept.mris_preproc.log", "kept.mris_preproc.log.bak"):
        (folder / name).write_text(f"{name} of an earlier run\n")


def odd(folder: Path) -> None:
    """Lists of subjects and registrations written in other ways."""
    (folder / "list-cr.txt").write_bytes(b"s1\r\ns3\r\n")
    (folder / "list-none.txt").write_text("")
    (folder / "list-hash.txt").write_text("# s2\ns1\n")
    (folder / "group-cr.fsgd").write_bytes(
        b"GroupDescriptorFile 1\r\nInput s1 Main 30\r\nInput s3\r\n"
    )
    (folder / "group2.fsgd").write_text(
        "input s1\nINPUT s2\n  Input   s3 Main\nInputs s1\nInput\n#Input s2\nInput s1"
    )
    (folder / "table2.dat").write_text("fsid\n  s1  2\n #s2\ns3")
    (folder / "table3.dat").write_text("fsidx 3\ns1\n")
    (folder / "long2.dat").write_text("fsid fsid-base\n# s9 b\n\ns1 b\n s1 b x\n")
    (folder / "long3.dat").write_text("s3\n")
    (folder / "long-cr.dat").write_bytes(b"s1\tb\r\n")
    text = (folder / "s3.lta").read_text()
    row = (folder / "s1.dat").read_text()
    for name, own in {
        "s3x.dat": text, "s3.reg": text, "s3.LTA": text, "s1x.lta": row, "nob.lta": text.replace("subject s3\n", ""),
        "s3two.lta": f"{text}subject s1\n", "s3up.lta": text.replace("subject s3", "SUBJECT s3"), "s3y.lta": text.replace("subject s3", "subject  s3 s1"),
        "only.lta": "subject s1\n", "note.lta": "# c\nsubject s1\n", "blank.lta": "\nsubject s1\n", "lead.dat": row.replace("s1\n", "  s1  \n", 1),
        "second.dat": f"\n{row}", "two.dat": row.replace("s1\n", "s1 s3\n", 1), "empty.dat": "",
    }.items():  # fmt: skip
        (folder / name).write_text(own)


def sessions(folder: Path) -> None:
    """FS-FAST's: four sessions in two folders, an analysis, maps of several endings."""
    volume = (folder / "g.mgz").read_bytes()
    maps = {
        "A/bold/an/con/ces.mgz": volume, "B/bold/an/con/ces.mgz": volume, "A/bold/an/con/cesvar.mgz": volume, "A/bold/an/vol/pct.mgz": volume,
        "A/bold/an/h-offset.mgz": volume, "B/bold/an/h-offset.mgz": volume, "C/bold/an/con/ces.mgz": volume,
    }  # fmt: skip
    for name in ("m1.mgz", "m2.nii", "m3.nii.gz", "m4.mgh", "m4.mgz", "m5.nii", "m5.nii.gz", "m6.bhdr", "m7.img", "m8.w", "m9.mgz.gz", "m10.img", "m10.w"):  # fmt: skip
        maps[f"A/bold/an/con/{name}"] = b""
    for name, own in maps.items():
        (folder / "sess" / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / "sess" / name).write_bytes(own)
    for s, who in (("A", "s1"), ("B", "s3")):
        shutil.copy(folder / f"{who}.dat", folder / f"sess/{s}/bold/register.dat")
    for name in ("B", "D"):
        (folder / "sess2" / name).mkdir(parents=True)
    (folder / "sess3").symlink_to("sess2")
    texts = {
        "an": "fsd bold\nTR 2\n", "an1": "TR 2\n  fsd   bold  x\n", "an2": "fsd bold\nfsd run1\n", "an3": "TR 2\n", "an4": "# fsd no\nxfsd no\nFSD no\nTR fsd no\n",
    }  # fmt: skip
    for name, own in texts.items():
        (folder / name).mkdir()
        (folder / name / "analysis.info").write_text(own)
    shutil.copytree(folder / "sess/A/bold/an", folder / "sess/A/bold/an1")
    lists = {
        "sf": "A\nB\n", "sfa": "A\n", "sfc": "A\nC\n", "sfz": "A Z Y\n", "sfe": "\n", "sfm": "B D\nA\n", "sft": "A\nA\n", "sfd": "A/bold\n", "sfs": "fsaverage\n",
        "df": "./sess\n", "df2": "sess\nsess2\n", "dfn": "sess\nnowhere\n", "dfl": "sess3 sess/../sess\n", "dfe": "\n",
    }  # fmt: skip
    for name, own in lists.items():
        (folder / name).write_text(own)


# ---------------------------------------------------------------- the lines


def mask(text: str) -> str:
    """What the machine and the moment say hidden: dates, the process's number, files' users and times, the script's own place; the
    byte 0 of an error's end (FS-01) too, as a step's errors go to standard output here."""
    text = DATE.sub("<date>", surf2surf.mask(text)).replace("\0", "")
    text = re.sub(r"tmp\.mris_preproc\.\d+", "tmp.mris_preproc.*", text)
    text = re.sub(
        r"(?m)^([-l][-rwxsStT]{9}) (\d+) \S+ \S+ (\d+) \w{3} [ \d]\d [ \d:]{5} ",
        r"\1 \2 * \3 <date> ",
        text,
    )
    return re.sub(r"\S*bin/mris_preproc", "mris_preproc", text)


class Masked(Folder):
    """A folder whose logs, and the names of whose files, are compared without the same; so are the names a map's tags hold."""

    def written(self) -> Files:
        # (a folder that was there and is not any more: made again first, so that its files can be put back)
        gone = sorted(d for d in self.folders if not d.is_dir())
        for d in gone:
            d.mkdir(parents=True, exist_ok=True)
        return {f"{d.relative_to(self.where)}/": b"gone" for d in gone} | {
            mask(k): mask(v.decode("latin-1")).encode("latin-1") if k.endswith((".log", ".bak")) else temporary(v)
            for k, v in super().written().items()
        }  # fmt: skip


def temporary(file: bytes) -> bytes:
    """A volume's tags with the temporary folder's number hidden, and the length of the tag that holds it (its 8 bytes stand before
    the program's name)."""
    if b"tmp.mris_preproc." not in file:
        return file
    file = re.sub(rb"(?s)(\x00\x00\x00\x03).{8}(?=(?:ProgramName: |mri))", rb"\1" + b"*" * 8, file)
    return re.sub(rb"(tmp\.mris_preproc\.)\d+", rb"\1*", file)


@contextlib.contextmanager
def subject(fill_it: Callable[[Path], None]) -> Iterator[Folder]:
    with folder(fill_it) as at:
        at.__class__ = Masked
        yield at


def lines(*texts: str) -> list[str]:
    return [f"SUBJECTS_DIR=. FREESURFER_HOME=home TZ=UTC {t}" for t in texts]


OUT = "--o out.mgh"
ONE = f"--s s1 --hemi lh {OUT}"
TWO = f"--s s1 --s s3 --hemi lh {OUT}"
THICK = "--meas thickness"
IV = f"--iv g.mgz s1.dat --iv one-all.mgz s3.lta --hemi lh {OUT}"

FAST = "PATH=home/fsfast/bin:home/bin:/usr/bin:/bin"


def fast(*texts: str) -> list[str]:
    """Calls on FS-FAST's sessions, whose own programs FreeSurfer's script looks for by the path."""
    return [f"{FAST} {t}" for t in lines(*(f"{x} --hemi lh {OUT}" for x in texts))]


GROUPS: dict[str, tuple[str, list[str]]] = {
    "messages": ("the command line: the usage, versions, unknown options, missing values, the checks", [
        "", "FREESURFER_HOME=home --bogus", f"FREESURFER_HOME=home {ONE} {THICK}", f"FREESURFER_HOME=home SUBJECTS_DIR= {ONE} {THICK}", f"FREESURFER_HOME=home TZ=UTC {ONE} {THICK} --SUBJECTS_DIR . --dontrun", "SUBJECTS_DIR=. --version",
        *lines("", "--help", "--version", "--version --help", "--s a--helpful", "--s a--versions", "-help", "s1", "--s", "--iv g.mgz", "--iv", "--projfrac-max 0 1", "--projfrac-avg 0", "--fwhm", "--iv missing.mgz missing.dat", "--iv g.mgz missing.dat", *(f"--{o} missing" for o in ("is", "isp", "f", "fsgd", "qdec", "qdec-long", "sf", "df", "sd")),
            "--o out.xyz --bogus", "--o out", "--o .mgh", "--o out.MGH", "--o out.hdr", "--o a.mgh/out", "--o out.mgh --bogus", "--o /out.mgh --bogus", "--cache-out-only w --bogus", "--cache-out-update w --bogus", "--SUBJECTS_DIR nowhere", f"--SUBJECTS_DIR nowhere {ONE} {THICK}",
            f"--f list.txt --iv g.mgz s1.dat --fsgd group.fsgd {OUT}", "--f list.txt --qdec table.dat", "--iv g.mgz s1.dat --fsgd group.fsgd", f"--hemi lh {THICK} {OUT}", f"--s s1 {THICK} {OUT}", f"--s s1 --srchemi lh {THICK} {OUT}", f"--s s1 --trghemi lh {THICK} {OUT}", f"--s s1 --hemi lh {THICK}", f"{ONE} {THICK} --target nobody", ONE, f"{ONE} {THICK} --iv g.mgz s1.dat",
            *(f"{ONE} {THICK} --projfrac{o}" for o in (" 0.5", "-avg 0 1 .1", "-max 0 1 .1")), f"{ONE} {THICK} --mean --std", f"{ONE} {THICK} --is v1.mgh --cache-in made", f"{ONE} {THICK} --cache-in made", f"{ONE} --is v1.mgh --cache-in made", f"{TWO} --is v1.mgh", f"{ONE} --iv g.mgz s1.dat", f"{TWO} --s s1 {THICK} --paired-diff",
            f"--s s1 --s nobody --hemi lh {OUT} {THICK}", f"--s s1 --s s2 --hemi lh {OUT} --meas volume", f"--s s1 --s s2 --hemi lh {OUT} --cache-in made", f"{ONE} --cache-in made --mgz", f"{ONE} {THICK} --fwhm-src 3 --niters-src 4 --fwhm 3 --niters 4", f"{ONE} {THICK} --fwhm-targ 3 --niters-targ 4",
            *(f"{IV} --projfrac{a} --projfrac{b}" for a, b in ((" .1", "-max 0 1 .1"), (" .1", "-avg 0 1 .1"), ("-max 0 1 .1", "-avg 0 1 .1"))), f"--iv g.mgz s1.dat --hemi lh {OUT} --xhemi-only", f"{IV} --xhemi", f"--iv g.mgz s1.dat --hemi lh {OUT} --xhemi")]),
    "lists": ("the subjects by every list, the registrations' subjects, mirrored subjects", lines(
        *(f"--hemi lh {OUT} {THICK} --dontrun {o}" for o in ("--f list.txt", "--f pairs.txt --s s1 --f list.txt", "--f list-cr.txt", "--f list-none.txt", "--f list-hash.txt", "--fsgd group.fsgd", "--fsgd group-cr.fsgd", "--fsgd group2.fsgd --s s3 --fsgd group.fsgd", "--qdec table.dat", "--qdec table-cr.dat", "--qdec table2.dat", "--qdec table3.dat", "--qdec-long long.dat", "--qdec-long long2.dat",
            "--qdec-long long3.dat", "--qdec-long long-cr.dat", "--qdec table.dat --fsgd group.fsgd", "--s s1/ --subject ./s3", "--s s1 --xhemi --paired-diff", "--s s1 --s s3 --xhemi-only", "--s s1 --hemi rh --xhemi", "--s s1 --srchemi rh --xhemi", "--s s1 --trghemi rh --xhemi")),
        *(f"--iv g.mgz {r} --hemi lh {OUT} --dontrun" for r in ("s3x.dat", "s3.reg", "s3.LTA", "s1x.lta", "nob.lta", "s3two.lta", "s3up.lta", "s3y.lta", "only.lta", "note.lta", "blank.lta", "lead.dat", "second.dat", "two.dat", "empty.dat", "to-orig.lta")))),
    "options": ("what each option passes on, which of two wins", lines(
        *(f"{ONE} --dontrun {o}" for o in ("--meas area", "--meas area --jac", "--meas volume --no-jac", "--jac --no-jac --meas area", "--no-jac --jac --meas area", "--label codes --jac", "--jac --label codes", "--label codes --meas area", "--srcfmt xx --label codes", "--label codes --srcfmt xx", f"--srcfmt xx {THICK}", f"{THICK} --srcfmt xx", "--measdir other --label codes", "--label codes --measdir other",
            f"{THICK} --measdir other", "--meas gain --measdir other --surfdir nowhere", "--meas gain --surfdir other --cache-out k", f"{THICK} --area white", f"--area white {THICK} --srcfmt mgh", f"{THICK} --tal-xyz pial --area white", f"{THICK} --area white --tal-xyz pial", "--label codes --area white", "--area white --label codes", f"{THICK} --surfreg a", f"{THICK} --surfreg a --srcsurfreg b --trgsurfreg c",
            f"{THICK} --surfreg a --target s2", f"{THICK} --target s2 --surfreg a", f"{THICK} --target s2 --target fsaverage", f"{THICK} --trghemi rh --dual-hemi --no-hash --synth", f"{THICK} --no-cortex-only --fwhm 0 --fwhm-src 0", f"{THICK} --no-smooth-cortex-only --smooth-cortex-only --niters 0 --niters-src 0 --reshape", f"{THICK} --mean --paired-diff --paired-diff-norm --paired-diff-norm1 --paired-diff-norm2 --no-prune --xhemi",
            f"{THICK} --std --no-prune", "--is v1.mgh --srcfmt mgh --synth --jac --etiv", "--is v1.mgh --xhemi-only", "--is v1.mgh --xhemi", f"{THICK} --etiv --s s2", "--cache-in made --etiv --fwhm-src 3 --fwhm 2 --cache-out k --jac", "--cache-in done --mgz --mgh", "--cache-in done --mgh --mgz")),
        f"{TWO} --is v1.mgh --is one.mgh --xhemi --dontrun", *(f"{IV} --dontrun {o}" for o in ("", "--projfrac .3 --etiv --reshape --synth", "--no-mask-non-cortex --no-cortex-only", "--jac --srcfmt foo --mgz", "--projfrac-max 0 1 .5", "--projfrac-avg 0 1 .5", "--cache-out k --cache-out-only w")), *(f"--s s1 --hemi lh {THICK} --dontrun --o {n}" for n in ("two.img", "x.nii.mgh", "two.gii", "two.nii", "two.nii.gz", "two.bhdr", "a//two.mgz", "deep/./two.mgh", "deep/er/two.mgh", "./two.mgh")))),
    "sessions": ("FS-FAST's sessions", [*fast(
        *(f"--sf sf --df df --analysis an {o} --dontrun" for o in ("--contrast con", "--c con --etiv", "--offset", "--map pct --offset", "--offset --map pct", "--c con --s s1 --s s3", "--c con --s s1", "--c con --s s3 --s s1", "--c con --s s1 --s s1", "--c con --fsgd group.fsgd", "--c con --meas thickness", "--c con --xhemi", "--c con --xhemi-only")), "--sf sf --df df --a an --c con",
        *(f"--sf sfa --df df --a {a} --c con --dontrun" for a in ("none", "an1", "an2", "an3", "an4")), *(f"--sf sfa --sd df --a an --c con --map m{k} --dontrun" for k in range(1, 12)), "--sf sfa --df df --a an --c vol --map pct --dontrun", "--sf sfa --df df --a an --c con --cvar --dontrun", "--sf sfa --df df --a an --c con --iv g.mgz s1.dat --dontrun", "--sf sfa --df df", "--sf sfa --df df --a an", "--sf sfa --df df --a an --c con --offset",
        *(f"--sf {s} --df {d} --a an --c con --dontrun" for s, d in (("sfc", "df"), ("sfz", "df"), ("sfe", "df"), ("sfm", "df2"), ("sft", "df"), ("sfd", "df"), ("sfz", "dfe"), ("sfz", "dfn"), ("sfa", "dfl"), ("missing", "df"))), "--sf sfa --a an --c con --dontrun", "--sf sfs --a an --c con --dontrun", "--sf sfa --sf sf --df df --a an --c con --dontrun"), *(f"FSF_OUTPUT_FORMAT={v} {fast('--sf sfa --df df --a an --c con --map m5 --dontrun')[0]}" for v in ("nii.gz", "mgz"))]),
    "maps": ("the maps of measures, labels, surfaces and files", lines(
        *(f"{TWO} {o}" for o in (THICK, "--meas area --etiv", "--meas volume --mgz", "--meas area --no-jac", f"{THICK} --target s2", f"{THICK} --surfreg s2.sphere.reg", f"{THICK} --fwhm-src 3", f"{THICK} --niters-src 2 --no-cortex-only", f"{THICK} --srchemi rh", f"{THICK} --trghemi rh --dual-hemi --surfreg rh.sphere.reg", f"{THICK} --no-hash", "--label codes", "--label codes.mgz", "--label regions.annot", "--label regions", "--label made", f"{THICK} --area white",
            "--area white", "--area pial --no-jac", "--tal-xyz white", "--tal-xyz white --mean", "--is v1.mgh --is odd.mgh", "--is s1/surf/lh.area --is s3/surf/lh.area --srcfmt curv --jac", "--is v1.w --is v1.w --srcfmt w", "--is tk.w --is v1.w --srcfmt w", "--is bad.mgh --is v1.mgh", f"{THICK} --surfreg none", f"{THICK} --srcfmt mgh", f"{THICK} --xhemi")), f"--hemi rh --s s1 {OUT} {THICK} --xhemi --paired-diff", f"--fsgd group.fsgd --hemi lh {OUT} {THICK} --reshape", f"--qdec-long long.dat --hemi lh {OUT} {THICK}")),
    "volumes": ("the maps of volumes with their registrations", lines(
        *(f"{IV} {o}" for o in ("", "--projfrac 0.5", "--projfrac-max 0 1 0.5", "--projfrac-avg 0 1 0.5", "--no-mask-non-cortex --no-cortex-only", "--mgz --etiv --mean", "--fwhm-src 4 --target s2", "--jac")), f"--iv missing.txt s1.dat --hemi lh {OUT}", f"--iv list.txt s1.dat --hemi lh {OUT}", f"--iv g.mgz s2.dat --hemi rh {OUT}")),
    "together": ("the maps in one file: means, spreads, pairs, smoothing, the outputs' formats", lines(
        *(f"{TWO} --cache-in made {o}" for o in ("", "--mean", "--std", "--paired-diff", "--paired-diff-norm", "--paired-diff-norm1 --fwhm 3", "--paired-diff-norm2 --niters 2", "--mean --no-prune", "--no-prune --fwhm 5 --no-cortex-only", "--mean --paired-diff", "--fwhm 4 --target s2", "--fwhm x")), f"{TWO} --cache-in done --mgz", f"{TWO} {THICK} --mean --fwhm 5",
        *(f"--s s1 --s s3 --hemi lh {THICK} --o {n}" for n in ("out.nii", "out.nii.gz", "out.mgz", "out.img", "out.annot", "out.bhdr", "deep/er/out.mgh")), f"--f pairs.txt --hemi lh {OUT} {THICK} --paired-diff --fwhm 3", f"--s s1 --hemi lh --cache-in made {OUT} --mean")),
    "caches": ("each subject's map kept, made only where it is missing", lines(
        *(f"--s s1 --s s3 --hemi lh {o}" for o in (f"{OUT} {THICK} --cache-out k", f"{OUT} {THICK} --cache-out k --fwhm 3 --mgz", f"{THICK} --cache-out-only w --cache-out k --niters 2", f"{THICK} --cache-out-only w --fwhm 3", f"{THICK} --cache-out-only work --cache-out k", f"{THICK} --cache-out-update work --cache-out k", f"{THICK} --cache-out-update w --cache-out made", f"{THICK} --cache-out-update w --cache-out done --mgz --etiv", f"{THICK} --cache-out-update w --cache-out thickness",
            f"{OUT} --cache-in made --cache-out k --fwhm 2", f"{OUT} --cache-in made --cache-out k", f"{OUT} --cache-in made --cache-out made", f"{OUT} {THICK} --measdir surf --surfdir nowhere --cache-out k", f"{OUT} {THICK} --cache-out k --surfreg none")), f"--s s1 --srchemi rh --trghemi lh {THICK} --cache-out-only w --cache-out k", "--s s1 --hemi lh --cache-in made --cache-out-only w", "--iv g.mgz s1.dat --hemi lh --cache-out-only w --cache-out k")),
    "folders": ("temporary folders, logs, outputs' folders, those that cannot be", lines(
        *(f"{ONE} {THICK} {o}" for o in ("--tmpdir keep", "--tmpdir keep --nocleanup", "--tmpdir a/b/c", "--nocleanup", "--nocleanup --cleanup", "--log my.log", "--log old.log", "--nolog", "--nolog --log my.log", "--log nowhere/x.log", "--log nowhere/x.log --dontrun", "--log keep", "--log v1.mgh/x.log", "--tmpdir v1.mgh", "--tmpdir v1.mgh/x")), f"{ONE} --cache-in made --log nowhere/x.log --s s3", f"--s s1 --hemi lh {THICK} --o kept.mgh", f"--s s1 --hemi lh {THICK} --o v1.mgh/out.mgh", "--s s1 --hemi lh --cache-in made --cache-out-only keep --log nowhere/x.log")),
}  # fmt: skip


def draw(rng: np.random.Generator, where: Path) -> str:
    del where
    one = lambda *v: str(rng.choice(v))  # noqa: E731
    some = lambda *v: " ".join(str(x) for x in v if rng.random() < 0.3)  # noqa: E731
    people = one(
        "--s s1 --s s3",
        "--f list.txt",
        "--s s3",
        "--f pairs.txt",
        "--fsgd group.fsgd",
        "--qdec table.dat",
    )
    side = one("--hemi lh", "--hemi rh", "--hemi lh", "--srchemi lh --trghemi rh")
    kind = rng.integers(0, 6)
    along = one(
        "",
        "--projfrac 0.5",
        f"--projfrac {rng.uniform(-0.2, 1.3):.2f}",
        "--projfrac-avg 0 1 0.5",
        "--projfrac-max 0 1 0.5",
        "--no-mask-non-cortex",
    )
    source = {
        0: f"{people} --meas {one('thickness', 'area', 'volume', 'depth')}", 1: f"{one('--iv g.mgz s1.dat', '--iv one-all.mgz s3.lta')} --iv g.mgz s3.dat {along}", 2: f"{people} --cache-in made",
        3: f"{people} --label {one('codes', 'codes.mgz', 'regions.annot')}", 4: f"{people} --meas thickness {one('--area white', '--tal-xyz pial')}", 5: "--s s1 --s s3 --is v1.mgh --is one.mgh",
    }[int(kind)]  # fmt: skip
    more = some(
        "--etiv",
        "--no-jac",
        "--jac",
        "--target s2",
        "--mgz",
        "--no-cortex-only",
        "--no-prune",
        "--reshape",
        "--no-hash",
        "--nolog",
        "--nocleanup",
        "--xhemi" if kind in (0, 3, 4) else "",
        "--dontrun",
    )
    made = one(
        "",
        "",
        "--mean",
        "--std",
        "--paired-diff",
        "--paired-diff-norm",
        "--paired-diff-norm1",
        "--paired-diff-norm2",
    )
    smooth = (
        one("", "", f"--fwhm {rng.uniform(1, 9):.1f}", f"--niters {rng.integers(0, 6)}")
        + " "
        + one("", "", f"--fwhm-src {rng.uniform(1, 9):.1f}", f"--niters-src {rng.integers(0, 6)}")
    )
    cache = one(
        "",
        "",
        "",
        "--cache-out k",
        "--cache-out k --cache-out-only w",
        "--cache-out made --cache-out-update w",
    )
    out = f"--o {one('out.mgh', 'out.mgh', 'out.mgz', 'out.nii.gz', 'deep/out.mgh', 'kept.mgh')}"
    return lines(" ".join(f"{source} {side} {out} {more} {made} {smooth} {cache}".split()))[0]


LINES = Lines(
    PROGRAM,
    fill,
    GROUPS,
    {"smoke": (12, 1), "standard": (240, 2)},
    draw,
    {"mask": mask, "before": True},
)

# ---------------------------------------------------------------- a group of real heads

#: The heads and the common subject (``validation/investigations/freesurfer-cleanroom-cortex/heads.py make``, ``samples.py make``).
HEADS = ("sub-01", "sub-02", "sub-16")
ROOT = workspace() / "oracles" / "inputs" / "fs-cortex"


def real_lines(tier: str) -> list[str]:
    """Three real heads on ``fsaverage``: their thickness as ``recon-all -qcache`` asks for it, one head's at a time, the group's with its
    mean smoothed, the areas in the other hemisphere, functional images by their registrations."""
    home = freesurfer_env().get("FREESURFER_HOME", "home")
    env = f"SUBJECTS_DIR={ROOT}/heads FREESURFER_HOME={home} TZ=UTC OMP_NUM_THREADS=2"
    group = " ".join(f"--s {h}" for h in HEADS)
    volumes = " ".join(f"--iv {ROOT}/heads/{h}/mov.nii.gz {ROOT}/bbr/{h}/bbr.lta" for h in HEADS)
    texts = [
        "--s sub-01 --hemi lh --meas thickness --target fsaverage --out lh.thickness.fsaverage.mgh", f"{group} --hemi lh --meas thickness --mean --fwhm 10 --o out.mgh",
        f"{group} --hemi rh --meas thickness --area white --target fsaverage5 --o out.mgz --paired-diff-norm --no-prune", f"{volumes} --hemi rh --projfrac 0.5 --o out.nii.gz --fwhm-src 5",
    ]  # fmt: skip
    return [f"{env} {t}" for t in (texts[:2] if tier == "smoke" else texts)]


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = LINES.cases(tier)
    if all((ROOT / "heads" / h / "surf/lh.sphere.reg").exists() for h in (*HEADS, "fsaverage")):
        out.append(Case("group", "recorded", "a group of real heads", ("real", tier)))
    return out


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    if case.payload[0] != "real":
        run_lines(case, checks, LINES, subject)
        return
    how: Counter[str] = Counter()
    chosen = real_lines(case.payload[1])
    with subject(lambda where: None) as at:
        wrong = compare_lines(PROGRAM, chosen, at, how, **LINES.more)
    checks(f"{len(chosen)} calls: every file and line", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong)[:2000])  # fmt: skip
    checks("how they compare", True, metric="calls", value=how["the same"], threshold="reported", detail=", ".join(f"{k} {v}" for k, v in how.items()))  # fmt: skip


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for _, v in GROUPS.values())
    return [
        f"**Compared:** {n} chosen lines (every option, message and failure of the specification, FS-FAST's sessions too) and drawn ones on small made subjects; "
        "three real heads on `fsaverage`: their thickness as `recon-all -qcache` asks for it, the group's mean smoothed, areas, functional images by their "
        "registrations: every file and every line, the log's too.",
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer mris_preproc: the clean room",
        tool="larmorx freesurfer mris_preproc (the clean room, crates/larmorx-fs-cortex)",
        reference="FreeSurfer 8.2.0's mris_preproc, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written, the log", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        highlights=highlights,
    )  # fmt: skip
