# SPDX-License-Identifier: Apache-2.0
"""Download the public dcm2niix validation sets (github.com/neurolabusc/dcm_qa*) at fixed commits.

    python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <folder> [name ...]
    python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <folder> --unpack <other folder>
    python -P validation/investigations/dcm2niix/fetch_dcm_qa.py <folder> --pin

Chris Rorden and colleagues publish small DICOM series of every maker for checking dcm2niix, each
repository under its own licence (BSD-2-Clause, BSD-3-Clause or CC0-1.0: the third column of
``dcm_qa.tsv``; the four repositories without a licence, dcm_validate, dcm_qa_elekta, dcm_qa_idc and
dcm_qa_varian, are left out). ``dcm_qa.tsv`` holds, per repository, the commit, the licence, the
number of files kept and one SHA-256 over their names and contents. A repository is fetched once
(GitHub's archive of the commit), checked against its line and left alone afterwards. The converted
images the repositories carry for their own checks (NIfTI, NRRD) are not kept: larmorx compares with
the program itself. Nothing of the data is ever committed.

Some sets keep their DICOM files compressed one by one or as an archive, which dcm2niix does not read (their
scripts unpack them first): ``--unpack`` writes them as they are read, a folder for each such set.

``--pin`` asks GitHub for the newest commit of every repository in REPOSITORIES and writes the table.
"""

from __future__ import annotations

import gzip
import hashlib
import shutil
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

TABLE = Path(__file__).with_name("dcm_qa.tsv")
OWNER = "https://github.com/neurolabusc"
DROPPED = (".nii", ".nii.gz", ".nrrd", ".raw.gz", ".png", ".jpg", ".gif", ".md5")
REPOSITORIES = {
    "BSD-2-Clause": (
        "dcm_qa dcm_qa_nih dcm_qa_uih dcm_qa_enh dcm_qa_ge dcm_qa_philips dcm_qa_philips_asl"
        " dcm_qa_philips_asl_enh dcm_qa_philips_dwi dcm_qa_philips_enh dcm_qa_xa30 dcm_qa_xa30i"
        " dcm_qa_xa60 dcm_qa_asl dcm_qa_cs_dl dcm_qa_ct dcm_qa_decubitus dcm_qa_decubitus_ge"
        " dcm_qa_deident dcm_qa_mosaic dcm_qa_stc dcm_qa_trt dcm_qa_fmap dcm_qa_canon"
        " dcm_qa_canon_enh dcm_qa_canon_61 dcm_qa_toshiba dcm_qa_pdt2 dcm_qa_agfa dcm_qa_polar"
        " dcm_qa_sag dcm_qa_me dcm_qa_mprage dcm_qa_seg dcm_qa_rgb dcm_qa_dti dcm_qa_dixon"
        " dcm_qa_parametermap dcm_qa_ts dcm_qa_table dcm_qa_frag dcm_qa_enh_compressed dcm_qa_12bit"
        " dcm_qa_ep3d"
    ),
    "BSD-3-Clause": "dcm_qa_mrs",
    "CC0-1.0": "dcm_qa_spec dcm_qa_jpg dcm_qa_physio dcm_qa_noRF",
}


def digest(folder: Path) -> tuple[int, str]:
    """The number of files under ``folder`` and one SHA-256 of their relative names and contents."""
    whole, count = hashlib.sha256(), 0
    for path in sorted(p for p in folder.rglob("*") if p.is_file()):
        name = path.relative_to(folder).as_posix()
        whole.update(name.encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
        count += 1
    return count, whole.hexdigest()


def download(name: str, commit: str, root: Path) -> Path:
    """The repository's files at ``commit``, without its converted images."""
    folder, part = root / name, root / f"{name}.part"
    shutil.rmtree(part, ignore_errors=True)
    part.mkdir(parents=True)
    url = f"https://codeload.github.com/neurolabusc/{name}/tar.gz/{commit}"
    with (
        urllib.request.urlopen(url, timeout=600) as stream,
        tarfile.open(fileobj=stream, mode="r|gz") as archive,
    ):
        for member in archive:
            inner = member.name.split("/", 1)[-1]
            if member.isfile() and not inner.lower().endswith(DROPPED):
                member.name = inner
                archive.extract(member, part, filter="data")
    part.rename(folder)
    return folder


def rows() -> list[list[str]]:
    lines = TABLE.read_text("utf-8").splitlines()
    return [line.split("\t") for line in lines if line and not line.startswith("#")]


def pin(root: Path) -> None:
    out = ["# name\tcommit\tlicence\tfiles\tsha256 of the names and contents"]
    for licence, names in REPOSITORIES.items():
        for name in names.split():
            asked = ["git", "ls-remote", f"{OWNER}/{name}.git", "HEAD"]
            commit = subprocess.run(
                asked, capture_output=True, text=True, check=True
            ).stdout.split()[0]
            folder = root / name
            if not folder.is_dir():
                folder = download(name, commit, root)
            count, whole = digest(folder)
            out.append(f"{name}\t{commit}\t{licence}\t{count}\t{whole}")
            print(out[-1], flush=True)
    TABLE.write_text("\n".join(out) + "\n", "utf-8")


def unpack(root: Path, out: Path) -> None:
    """The compressed DICOM files of every set, unpacked below ``out``; a set that is there stays."""
    for folder in sorted(p for p in root.iterdir() if p.is_dir()):
        its = sorted(
            p for p in folder.rglob("*.gz") if not p.name.endswith((".json.gz", ".tsv.gz"))
        )
        done, part = out / folder.name, out / f"{folder.name}.part"
        if not its or done.is_dir():
            continue
        shutil.rmtree(part, ignore_errors=True)
        for path in its:
            at = part / path.relative_to(folder).with_suffix("")
            if at.suffix == ".tar":
                at.mkdir(parents=True)
                with tarfile.open(path) as archive:
                    archive.extractall(at, filter="data")
                continue
            at.parent.mkdir(parents=True, exist_ok=True)
            with gzip.open(path) as packed, open(at, "wb") as plain:
                shutil.copyfileobj(packed, plain)
        part.rename(done)
        print(f"{folder.name}: {len(its)} unpacked", flush=True)


def main() -> int:
    root, wanted = Path(sys.argv[1]).resolve(), sys.argv[2:]
    root.mkdir(parents=True, exist_ok=True)
    if wanted == ["--pin"]:
        pin(root)
        return 0
    if wanted[:1] == ["--unpack"]:
        unpack(root, Path(wanted[1]).resolve())
        return 0
    bad = 0
    for name, commit, _licence, count, whole in rows():
        if wanted and name not in wanted:
            continue
        folder = root / name
        if not folder.is_dir():
            download(name, commit, root)
        same = digest(folder) == (int(count), whole)
        bad += not same
        print(f"{name}: {'ok' if same else 'DIFFERS from dcm_qa.tsv'}", flush=True)
    return min(bad, 1)


if __name__ == "__main__":
    sys.exit(main())
