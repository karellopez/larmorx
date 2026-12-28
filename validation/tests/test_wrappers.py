# SPDX-License-Identifier: Apache-2.0
"""The Python functions of FreeSurfer's programs (``larmorx_validation.wrappers``): the generated
files are their descriptions', a description names the options of its program's specification, and
every program of ``larmorx-freesurfer`` is one ``larmorx freesurfer`` runs."""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

import pytest
from larmorx_validation import wrappers

REPO = Path(__file__).resolve().parents[2]
DESCRIPTIONS = {d.program: d for d in wrappers.descriptions(REPO)}


def test_the_files_are_written_from_the_descriptions() -> None:
    stale = wrappers.stale(REPO)
    assert not stale, f"run {wrappers.COMMAND}: {', '.join(stale)}"


def _bare(option: str) -> str:
    # (`-f...`: any option that begins with this letter)
    return option.lstrip("-").rstrip(".").lower()


def _table_options(spec: str) -> set[str]:
    """The options named in the first column of a specification's tables of options (the tables whose
    head's first cell is ``option``), without their dashes and values. In a cell that names one with its
    dash, a word without one is something else (a default); ``-f...`` is every option with that letter."""
    out, inside = set(), False
    for line in spec.splitlines():
        if not line.startswith("|"):
            inside = False
            continue
        first = line.split("|")[1].strip()
        if first.lower() == "option":
            inside = True
        elif inside and not set(first) <= {"-", ":", " "}:
            words = [code.split()[0].rstrip(".") for code in re.findall(r"`([^`]+)`", first)]
            dashed = [w for w in words if w.startswith("-")]
            for word in dashed or words:
                if re.fullmatch(r"-*[A-Za-z0-9?][\w+.?-]*", word):
                    # (`--tril...`: every option that begins so)
                    out.add(_bare(word).rstrip("."))
    return out


@pytest.mark.parametrize("program", sorted(DESCRIPTIONS))
def test_a_description_names_its_specification_s_options(program: str) -> None:
    """Every option of the specification's table is an argument or left out with its reason, and
    every option described is in the specification."""
    d = DESCRIPTIONS[program]
    spec = (REPO / d.spec).read_text(encoding="utf-8")
    named = {_bare(s) for s in wrappers.desc_spellings(d)}
    missing = sorted(_table_options(spec) - named)
    assert not missing, f"{d.path.name} says nothing of {missing} (an argument, or left_out)"
    codes = [c for p in re.split(r"\n(?=\n|\|)", spec) for c in re.findall(r"`([^`]+)`", p)]
    # (`-h...` is a spelling of its own: every option that begins so)
    words = {_bare(v) for c in codes for w in c.lower().split() for v in (w, w.strip(",.;()"))}

    def shortened(name: str) -> bool:
        # (a row of options that begin alike, written `--notallow-res`, `-acq`)
        stem, _, last = name.rpartition("-")
        return bool(stem) and last in words and any(w.startswith(f"{stem}-") for w in words)

    unknown = sorted(n for n in named if n not in words and not shortened(n))
    # (a letter that stands before its values, `T <file>`, is a word of its own)
    assert not unknown, f"{d.path.name} names {unknown}, which {d.spec} does not"


def test_the_replicas_records_are_theirs() -> None:
    """The record named for a replica of FreeSurfer's, in a description or in
    ``validation/programs.toml``, is the replica's: on 2026-12-22 four clean rooms' records took the
    names, and so the places, of the replicas' (restored as ``<record>-replica``)."""
    entries = tomllib.loads((REPO / "validation/programs.toml").read_text("utf-8"))["program"]
    named = {r for d in DESCRIPTIONS.values() for r in d.records}
    named |= {r for e in entries if e["group"] == "freesurfer" for r in e["records"].get("replica", [])}  # fmt: skip
    assert len(named) > 20
    for r in sorted(named):
        title = (REPO / f"docs/validation/{r}.md").read_text("utf-8").splitlines()[0]
        assert title.endswith(("(replica)", "replicas)")), f"{r}: {title}"


def _constant(crate: Path, path: str) -> str:
    """The text of the constant ``a::b::NAME`` of a crate."""
    *modules, name = path.removeprefix("crate::").split("::")
    places = [crate / "src" / Path(*modules[:k]) for k in range(len(modules), 0, -1)]
    files = [f for p in places for f in (p.with_name(p.name + ".rs"), p / "mod.rs")]
    for f in [*files, crate / "src/lib.rs"]:
        if f.is_file():
            m = re.search(rf'\bconst {name}: &(?:\'static )?str = "([^"]+)"', f.read_text("utf-8"))
            if m:
                return m[1]
    raise AssertionError(f"{path} of {crate.name}: not found")


def _replica_programs() -> list[str]:
    """The programs of ``larmorx-freesurfer``: the ``PROGRAMS`` tables of its crates."""
    names = []
    for lib in sorted((REPO / "crates-freesurfer").glob("*/src/lib.rs")):
        m = re.search(r"pub const PROGRAMS: &\[Program\] = &\[(.*?)\n\];", lib.read_text("utf-8"), re.S)  # fmt: skip
        for said in re.findall(r'\bname:\s*("[^"]+"|[\w:]+)', m[1]) if m else []:
            names.append(said.strip('"') if said[0] == '"' else _constant(lib.parents[1], said))
    return names


def test_larmorx_runs_every_replica() -> None:
    """``larmorx freesurfer <program>`` finds each program of ``larmorx-freesurfer``: a program that
    joins a crate's table gets its line in ``larmorx_cli::replica::REPLICAS``."""
    source = (REPO / "crates/larmorx-cli/src/replica.rs").read_text(encoding="utf-8")
    registered = re.findall(r'^    freesurfer\("([^"]+)"\),$', source, re.M)
    programs = _replica_programs()
    assert len(programs) > 80 and len(set(registered)) == len(registered)
    missing, unknown = sorted(set(programs) - set(registered)), sorted(set(registered) - set(programs))  # fmt: skip
    assert not missing, f"add to REPLICAS: {', '.join(f'freesurfer({p!r})' for p in missing)}"
    assert not unknown, f"REPLICAS names {unknown}, which no crate has"


def test_the_names_rule() -> None:
    for option, name in (("-T1", "t1"), ("--ref-mask", "ref_mask"), ("--lambda", "lambda_"),
                         ("--xytrans+zrot", "xytrans_zrot"), ("-nonmax_suppress", "nonmax_suppress")):  # fmt: skip
        assert wrappers.argument_name(option) == name
    for program, name in (("mri_nu_correct.mni", "mri_nu_correct_mni"), ("rca-surfreg", "rca_surfreg"),
                          ("AntsDenoiseImageFs", "ants_denoise_image_fs"), ("UpdateNeeded", "update_needed"),
                          ("extract_talairach_avi_QA.awk", "extract_talairach_avi_qa_awk")):  # fmt: skip
        assert wrappers.function_name(program) == name


GOOD = """
program = "p"
title = "a p"
does = "Does."
returns = "Nothing."
spec = "specs/p.md"
records = []
example = "x"
[options]
"""


@pytest.mark.parametrize(
    ("options", "message"),
    [
        ('"-g" = "int: One letter."', "give a `name`"),
        ('"-6" = "flag: A digit."', "give a `name`"),
        ('"-foo" = "number: No kind."', "is no kind"),
        ('"-foo" = "int: No full stop"', "full stop"),
        ('"-foo" = "int: A."\n"-FOO-" = "int: B."', "twice"),
        ('"-foo, -bar" = "int: A."\n"-bar" = { is = "int: B.", name = "other" }', "-bar twice"),
        ('"-foo" = { is = "int: A.", what = 1 }', "unknown ['what']"),
        ('"-foo" = { is = "int: A.", out = true }', "writes no int"),
        ('"-foo" = "stats: A."', "no input is a stats"),
        ('"-foo" = { is = "int: A.", off = "-nofoo" }', "only a flag"),
        ('"-implementation" = "str: A."', "twice"),
        ('"foo" = "int: A."', "is no option"),
    ],
)
def test_a_wrong_description_is_refused(tmp_path: Path, options: str, message: str) -> None:
    (tmp_path / "p.toml").write_text(GOOD + options + "\n", encoding="utf-8")
    with pytest.raises(wrappers.DescriptionError) as e:
        wrappers.read(tmp_path / "p.toml")
    assert message in str(e.value)
