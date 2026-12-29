# SPDX-License-Identifier: Apache-2.0
"""pin.py <templates folder> [<file.rs>]: the template files of the set ``templateflow-larmorprepx``, each pinned to one version of
TemplateFlow's server, a line for each with its versions' dates; and the table's rows of them, written into ``file.rs``
(crates/larmorx-core/src/assets/templateflow.rs).

A file that the folder holds (the copies that this workspace's runs of fMRIPrep and the comparisons used) is pinned to the version with
the same bytes; any other to the one that the server gave on :data:`DAY`. Each is fetched whole, for its SHA-256 (nothing is kept)."""

from __future__ import annotations

import hashlib
import re
import sys
import urllib.request
from collections.abc import Iterator
from pathlib import Path

SERVER = "https://templateflow.s3.amazonaws.com/"
#: The versions of the files that the folder lacks: those of this day, when it got its surfaces.
DAY = "2026-12-25"

#: Each template with its licence (its folder's ``LICENSE`` or ``template_description.json``) and its files: what larmorprepx's default
#: run, its CIFTI files and every surface of ``--output-spaces`` read (``templates.py``).
FILES: dict[str, tuple[str, tuple[str, ...]]] = {
    "OASIS30ANTs": (
        "CC BY 4.0",
        (
            "res-01_T1w.nii.gz",
            "res-01_label-brain_probseg.nii.gz",
            "res-01_desc-BrainCerebellumExtraction_mask.nii.gz",
            "res-01_label-WM_probseg.nii.gz",
            "res-01_label-BS_probseg.nii.gz",
        ),
    ),
    "MNI152NLin2009cAsym": (
        "the MNI's notice",
        (
            "res-01_T1w.nii.gz",
            "res-01_desc-brain_mask.nii.gz",
            "res-01_label-brain_probseg.nii.gz",
            "res-02_T1w.nii.gz",
            "res-02_desc-brain_mask.nii.gz",
            "res-02_desc-fMRIPrep_boldref.nii.gz",
        ),
    ),
    "MNI152NLin6Asym": (
        "FSL Licence, non-commercial use only",
        (
            "res-01_T1w.nii.gz",
            "res-01_desc-brain_mask.nii.gz",
            "res-02_T1w.nii.gz",
            "res-02_desc-brain_mask.nii.gz",
            "res-02_atlas-HCP_dseg.nii.gz",
            "res-06_atlas-HCP_dseg.nii.gz",
        ),
    ),
    "fsaverage": (
        "FreeSurfer Software License",
        (
            "seg-aparc_dseg.tsv",
            *(f"hemi-{h}_den-164k_desc-std_sphere.surf.gii" for h in "LR"),
            *(
                f"hemi-{h}_den-{den}_{what}.gii"
                for den in ("164k", "41k", "10k", "3k")
                for what in ("sphere.surf", "atlas-Destrieux2009_dseg.label")
                for h in "LR"
            ),
        ),
    ),
    "fsLR": (
        "the HCP pipelines' licence (of the BSD kind)",
        tuple(
            f"hemi-{h}_den-{den}_{what}.gii"
            for den, what in (
                ("32k", "sphere.surf"),
                ("32k", "desc-nomedialwall_dparc.label"),
                ("59k", "sphere.surf"),
                ("59k", "desc-nomedialwall_dparc.label"),
                ("164k", "sphere.surf"),
            )
            for h in "LR"
        ),
    ),
    "onavg": (
        "CC0",
        tuple(f"space-fsLR_hemi-{h}_den-{den}_sphere.surf.gii" for den in ("10k", "41k") for h in "LR"),
    ),
}  # fmt: skip


def get(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "larmorx"})
    with urllib.request.urlopen(request, timeout=120) as answer:
        return answer.read()


def versions(name: str) -> list[tuple[str, str, int]]:
    """The versions the server holds of a file, the newest first: day, number, bytes."""
    text = get(f"{SERVER}?versions&prefix={name}").decode()
    out = []
    for v in re.findall("<Version>(.*?)</Version>", text, re.DOTALL):
        said = dict(re.findall("<(Key|VersionId|Size|LastModified)>(.*?)</", v))
        if said["Key"] == name:
            out.append((said["LastModified"][:10], said["VersionId"], int(said["Size"])))
    return sorted(out, reverse=True)


def rows(root: Path) -> Iterator[tuple[str, str, int, str, str, str, list[str]]]:
    """Path, licence, bytes, SHA-256, version, its day, every version's day; an empty version: the server has none."""
    for template, (licence, names) in FILES.items():
        for end in names:
            path = f"tpl-{template}/tpl-{template}_{end}"
            there = versions(path)
            days = [d for d, _, _ in there]
            copy = root / path
            if copy.is_file() and (size := copy.stat().st_size):
                sha = hashlib.sha256(copy.read_bytes()).hexdigest()
                wanted = [v for v in there if v[2] == size]
            else:
                sha = ""
                wanted = [v for v in there if v[0] <= DAY][:1]
            for day, number, _ in wanted:
                data = get(f"{SERVER}{path}?versionId={number}")
                got = hashlib.sha256(data).hexdigest()
                if sha in ("", got):
                    yield path, licence, len(data), got, number, day, days
                    break
            else:
                yield path, licence, 0, "", "", "", days


def rust(found: list[tuple[str, str, int, str, str, str, list[str]]]) -> str:
    """The table's rows (``rustfmt`` puts them in form)."""
    text = [
        "// SPDX-License-Identifier: Apache-2.0",
        "//! The rows of TemplateFlow's files: names, sizes, SHA-256, versions and licences, facts about files that larmorx",
        "//! neither holds nor copies. Written by `validation/investigations/templateflow-versions/pin.py`.",
        "",
        "use super::table::{File, Source, file};",
        "",
        "/// What larmorprepx reads: its default run's templates, its CIFTI files' and every surface of `--output-spaces`.",
        "pub(super) const LARMORPREPX: &[File] = &[",
    ]
    for path, licence, size, sha, number, _, _ in found:
        said = f'"{path.split("/")[0].removeprefix("tpl-")}: {licence}"'
        text += [f'file("{path}", {size:_}, "{sha}", Source::TemplateFlow("{number}"), Some({said})),']  # fmt: skip
    return "\n".join([*text, "];", ""])


def main() -> int:
    found = list(rows(Path(sys.argv[1])))
    for path, _, size, sha, _, day, days in found:
        print(path, size, sha[:12] or "NONE", day, "of", " ".join(days), sep="\t")
    print(f"{len(found)} files, {sum(r[2] for r in found)} bytes")
    lacking = any(not r[3] for r in found)
    if len(sys.argv) > 2 and not lacking:
        Path(sys.argv[2]).write_text(rust(found), encoding="utf-8")
    return int(lacking)


if __name__ == "__main__":
    sys.exit(main())
