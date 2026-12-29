# SPDX-License-Identifier: Apache-2.0
"""The calls of FreeSurfer 8.2.0's small scripts that ``compare.py`` makes (open probe: calls and made files only).

One table per program: a call's name, its words, the files it finds, the variables that differ. ``SCRIPTS`` run with
the installation's own programs; ``STAND_INS`` are the calls of the scripts that start large programs, run with
stand-ins in front of the installation's on the ``PATH`` (:func:`stand_ins`): each writes its call into
``calls.txt``, makes its output files (a line that names them) and ends with the status the call asks for in ``FAIL``
(``<program>`` or ``<program>:<its nth call>``). ``REAL`` are calls of the same scripts on small made heads.
"""

from __future__ import annotations

import dataclasses
import hashlib
import json
import os
from collections.abc import Callable, Sequence
from pathlib import Path

#: The time of a file made for a call; a file named in ``older`` is a minute older for each step.
NOW = 1_760_000_000


def this_system() -> str:
    """This system's name as ``fs-check-os --get`` gives it (``specs/freesurfer-small-scripts.md``)."""
    for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
        if line.startswith("PRETTY_NAME="):
            name = line.removeprefix("PRETTY_NAME=")
            return name.translate({ord('"'): None, ord("("): None, ord(")"): None, ord(" "): "-"})
    return ""


@dataclasses.dataclass(frozen=True)
class Call:
    """One call. ``files``: text by name (a name that ends in ``/``: an empty folder). ``older``: the
    files' ages in minutes (0 for the others). ``env``: variables (``None``: taken away; ``@DIR@``, ``@FS@`` as in
    the words). ``more``: makes the rest of the folder. ``memory``: the answer depends on memory the program does not own."""

    name: str
    words: Sequence[str]
    files: dict[str, str] = dataclasses.field(default_factory=dict)
    older: dict[str, int] = dataclasses.field(default_factory=dict)
    env: dict[str, str | None] = dataclasses.field(default_factory=dict)
    more: Callable[[Path], None] | None = None
    memory: bool = False

    def key(self) -> str:
        """What tells this call from every other: its files, their ages, its variables. The oracle cache's key holds the
        files a command line names, by their contents: neither the others nor any file's time."""
        what = [
            self.name,
            list(self.words),
            self.files,
            self.older,
            self.env,
            getattr(self.more, "__name__", ""),
        ]
        return hashlib.sha256(json.dumps(what, sort_keys=True).encode()).hexdigest()[:24]

    def lay(self, d: Path) -> None:
        """The files of the call in the folder ``d``."""
        for name, text in self.files.items():
            at = d / name
            if name.endswith("/"):
                at.mkdir(parents=True, exist_ok=True)
                continue
            at.parent.mkdir(parents=True, exist_ok=True)
            text = text.replace("@DIR@", str(d)).replace("@OS@", this_system())
            at.write_text(text, encoding="utf-8")
        if self.more is not None:
            self.more(d)
        for p in sorted(d.rglob("*"), reverse=True):
            if not p.is_symlink():
                t = NOW - 60 * self.older.get(str(p.relative_to(d)), 0)
                os.utime(p, (t, t))


C = Call
STAMP = "freesurfer-linux-ubuntu22_x86_64-8.2.0-20260314-d932c45"
OTHER = "freesurfer-linux-centos7_x86_64-7.2.0-20210720-aa8f76b"

UPDATE = [
    C("none", []),
    C("one", ["t"]),
    C("no-target", ["t", "a"], {"a": "a"}),
    C("no-target-no-source", ["t", "a"]),
    C("newer-target", ["t", "a", "b"], {"t": "t", "a": "a", "b": "b"}, {"a": 1, "b": 2}),
    C("same-time", ["t", "a"], {"t": "t", "a": "a"}),
    C("older-target", ["t", "a", "b"], {"t": "t", "a": "a", "b": "b"}, {"t": 1, "a": 2}),
    C("missing-source", ["t", "a", "b"], {"t": "t", "a": "a"}, {"a": 1}),
    C("newer-before-missing", ["t", "a", "b"], {"t": "t", "a": "a"}, {"t": 1}),
    C("missing-before-newer", ["t", "b", "a"], {"t": "t", "a": "a"}, {"t": 1}),
    C("folder-same-time", ["t", "d"], {"t": "t", "d/x": "x"}),
    C("folder-newer", ["t", "d"], {"t": "t", "d/x": "x"}, {"t": 1, "d/x": 2}),
]

XOPTS = [
    C("none", []),
    C("missing", ["x"]),
    C("empty", ["x"], {"x": ""}),
    C("good", ["x"], {"x": "mri_fill -a\n mri_segment -wlo 3\n# mri_fill -b\nmris_smooth\n"}),
    C("twice", ["x"], {"x": "mri_fill -a\nmris_smooth -n 3\nmri_fill -b\n"}),
    C("twice-with-comment", ["x"], {"x": "mri_fill -a\nmri_fill -b # the second\n"}),
    C("one-blank-line", ["x"], {"x": "mri_fill -a\n\nmris_smooth -n 3\n"}),
    C("two-blank-lines", ["x"], {"x": "mri_fill -a\n\nmris_smooth -n 3\n\n"}),
    C("line-of-blanks", ["x"], {"x": "mri_fill -a\n  \nmris_smooth -n 3\n\n"}),
    C("capitals", ["x"], {"x": "mri_fill -a\nMRI_FILL -b\n"}),
    C("tabs", ["x"], {"x": "\tmri_fill -a\nmri_fill\t-b\n"}),
    C("no-new-line", ["x"], {"x": "mri_fill -a\nmri_fill"}),
    C("second-name", ["x", "y"], {"x": "mri_fill -a\n", "y": "a\na\n"}),
    C("folder", ["d"], {"d/x": "x"}),
]

#: An expert file with most of what a line can be.
EXPERT = (
    "mri_fill -a 1\n  mri_segment  -wlo\t3 -whi 4\n# mri_fill -b\nmri_fill -c # said\n"
    "mris_smooth\nmri_fill -d '2 3'\nMRI_FILL -e\nmri_fill2 -f\n01 -g\n"
)
GETXOPTS = [
    C("none", []),
    C("key-only", ["mri_fill"]),
    C("missing", ["mri_fill", "x"]),
    C("missing-second", ["mri_fill", "x", "y"], {"x": EXPERT}),
    C("empty", ["mri_fill", "x"], {"x": ""}),
    C("twice", ["mri_fill", "x"], {"x": EXPERT}),
    C("blanks-and-tabs", ["mri_segment", "x"], {"x": EXPERT}),
    C("no-options", ["mris_smooth", "x"], {"x": EXPERT}),
    C("not-there", ["mri_nothing", "x"], {"x": EXPERT}),
    C("part-of-a-name", ["mri_fil", "x"], {"x": EXPERT}),
    C("number", ["1", "x"], {"x": EXPERT}),
    C("number-with-a-point", ["1.0", "x"], {"x": EXPERT}),
    C("two-files", ["mri_fill", "x", "y"], {"x": EXPERT, "y": "mri_fill -z\nother -y\n"}),
    C("two-files-second-only", ["other", "x", "y"], {"x": EXPERT, "y": "mri_fill -z\nother -y"}),
    C("no-new-line", ["a", "x"], {"x": "a -b"}),
    C("carriage-returns", ["a", "x"], {"x": "a -b\r\na -c\r\n"}),
    C("folder", ["a", "d", "x"], {"d/x": "a -b\n", "x": "a -c\n"}),
    C("only-n", ["a", "x"], {"x": "a -n\n"}),
    C("n-and-a-value", ["a", "x"], {"x": "a -n 3\n"}),
    C("backslashes", ["a", "x"], {"x": "a -b \\t \\\\ c\\101\n"}),
    C("pattern", ["a", "x"], {"x": "a -b *\n", "one.txt": "", "two.txt": ""}),
    C("braces", ["a", "x"], {"x": "a -b p{1,2}q\n"}),
    C("quotes", ["a", "x"], {"x": "a -b \"c d\" 'e  f'\n"}),
]  # fmt: skip

STEM = [
    C("none", []),
    C("two", ["a.mgz", "b.mgz"]),
    *(C(f"ext-{e}", [f"f.{e}"]) for e in ("mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii")),
    *(C(f"no-{e}", [f"f.{e}"]) for e in ("hdr", "MGZ", "gz", "lta", "label")),
    C("no-extension", ["lh.white"]),
    C("folder", ["here/there/f.mgz"]),
    C("dot-folder", ["./f.mgz"]),
    C("up-folder", ["../f.mgz"]),
    C("dot-dot", ["./here/f.mgz"]),
    C("double-slash", ["here//f.mgz"]),
    C("last-slash", ["here/f.mgz/"]),
    C("only-extension", [".mgz"]),
    C("two-extensions", ["f.mgz.nii.gz"]),
    C("dots", ["lh.thickness.fwhm10.mgh"]),
    C("root", ["/f.mgz"]),
    C("root-no-extension", ["/f"]),
]  # fmt: skip

TABLE = (
    "subject,total intracranial,RID,VISCODE,Label\nbert,1500000.5,41,bl,a\nernie,1400000,7,m06,b\n"
)
CSV = [
    C("none", []),
    C("field", ["--csv", "t.csv", "--f", "total intracranial"], {"t.csv": TABLE}),
    C("fields", ["--f", "RID", "subject", "RID", "--csv", "t.csv"], {"t.csv": TABLE}),
    C("fields-twice", ["--f", "RID", "--field", "subject", "--csv", "t.csv"], {"t.csv": TABLE}),
    C("rid", ["--csv", "t.csv", "--f", "subject", "--rid", "7", "8"], {"t.csv": TABLE}),
    C("RID", ["--csv", "t.csv", "--f", "subject", "--RID", "0041"], {"t.csv": TABLE}),
    C("s", ["--csv", "t.csv", "--f", "subject", "--s", "0041", "+7"], {"t.csv": TABLE}),
    C("s-text", ["--csv", "t.csv", "--f", "subject", "--s", "sub"], {"t.csv": TABLE}),
    C("v", ["--csv", "t.csv", "--f", "subject", "--v", "bl"], {"t.csv": TABLE}),
    C("viscode-rid", ["--csv", "t.csv", "--f", "subject", "--viscode", "bl", "m06", "--rid", "7"], {"t.csv": TABLE}),
    C("l", ["--csv", "t.csv", "--f", "subject", "--l", "b"], {"t.csv": TABLE}),
    C("label", ["--csv", "t.csv", "--f", "subject", "--label", "b", "a"], {"t.csv": TABLE}),
    C("none-found", ["--csv", "t.csv", "--f", "subject", "--rid", "99"], {"t.csv": TABLE}),
    C("no-field", ["--csv", "t.csv", "--f", "age"], {"t.csv": TABLE}),
    C("no-field-second", ["--csv", "t.csv", "--f", "subject", "it's"], {"t.csv": TABLE}),
    C("no-RID", ["--csv", "t.csv", "--f", "a", "--rid", "7"], {"t.csv": "a,b\n1,2\n"}),
    C("no-VISCODE", ["--csv", "t.csv", "--f", "a", "--v", "7"], {"t.csv": "a,b\n1,2\n"}),
    C("no-Label", ["--csv", "t.csv", "--f", "a", "--l", "7"], {"t.csv": "a,b\n1,2\n"}),
    C("tsv", ["--csv", "t.tsv", "--f", "b"], {"t.tsv": "a\tb\n1\t2,3\n"}),
    C("tsv-flag", ["--csv", "t.txt", "--tsv", "--f", "b"], {"t.txt": "a\tb\n1\t2,3\n"}),
    C("tsv-flag-csv", ["--csv", "t.csv", "--tsv", "--f", "b"], {"t.csv": "a,b\n1,2\n"}),
    C("txt", ["--csv", "t.txt", "--f", "b"], {"t.txt": "a,b\n1,2\n"}),
    C("CSV-capitals", ["--csv", "t.TSV", "--f", "b"], {"t.TSV": "a,b\n1,2\n"}),
    C("quotes", ["--csv", "t.csv", "--f", "b"], {"t.csv": 'a,"b"\n1,"2,3"\n1,"say ""no"""\n1,2"3"\n1,"two\nlines"\n1,"x"y\n'}),
    C("blanks", ["--csv", "t.csv", "--f", "b"], {"t.csv": "a,b\n1, 2 \n"}),
    C("empty-value", ["--csv", "t.csv", "--f", "b"], {"t.csv": "a,b,c\n1,,3\n1,2,3\n"}),
    C("short-by-two", ["--csv", "t.csv", "--f", "c"], {"t.csv": "a,b,c\n1\n1,2,3\n"}),
    C("short-by-one", ["--csv", "t.csv", "--f", "c"], {"t.csv": "a,b,c\n1,2,3\n1,2\n4,5,6\n"}),
    C("empty-line", ["--csv", "t.csv", "--f", "b"], {"t.csv": "a,b\n\n1,2\n"}),
    C("empty-line-first-field", ["--csv", "t.csv", "--f", "a"], {"t.csv": "a,b\n1,2\n\n3,4\n"}),
    C("short-filter", ["--csv", "t.csv", "--f", "a", "--rid", "7"], {"t.csv": "a,RID\n1,7\n1\n3,7\n"}),
    C("twice-named", ["--csv", "t.csv", "--f", "a"], {"t.csv": "a,a\n1,2\n"}),
    C("windows-lines", ["--csv", "t.csv", "--f", "b"], {"t.csv": "a,b\r\n1,2\r\n"}),
    C("empty-file", ["--csv", "t.csv", "--f", "b"], {"t.csv": ""}),
    C("missing-file", ["--csv", "t.csv", "--f", "b"]),
    C("folder", ["--csv", "d", "--f", "b"], {"d/x": "x"}),
    C("no-csv", ["--f", "b"]),
    C("no-f", ["--csv", "t.csv"], {"t.csv": "a,b\n1,2\n"}),
    C("f-then-flag", ["--f", "--csv", "t.csv"], {"t.csv": "a,b\n1,2\n"}),
    C("csv-last", ["--f", "b", "--csv"]),
    C("f-last", ["--csv", "t.csv", "--f"]),
    C("s-last", ["--csv", "t.csv", "--s"]),
    C("short-flag", ["--csv", "t.csv", "--f", "-b", "--"], {"t.csv": "-b,--\n1,2\n"}),
    C("unknown", ["--csvs"]),
    C("unknown-word", ["t.csv"]),
    C("bom", ["--csv", "t.csv", "--f", "b"], {"t.csv": "\ufeffa,b\n1,2\n"}),
    C("bom-first", ["--csv", "t.csv", "--f", "a"], {"t.csv": "\ufeffa,b\n1,2\n"}),
]  # fmt: skip

CONFIG = """# a comment
Atlas:
    value: RB_all.gca
    flags: -gca
    descr: The atlas

Fast:
    value: False
    flags: [-fast, --fast]
    action: enable
    descr: Be fast

Slow:
    value: True
    flags: -no-slow
    action: disable
    descr: Don't be slow

Area:
    value: 0.5
    flags: -area
    descr: An area

Seed:
    value: [ 1, 2, 3 ]
    flags: -seed
    nargs: 3
    descr: Three numbers

Names:
    value:
    flags: -names
    nargs: +
    descr: "Names: one or more"
"""


def config(words: Sequence[str]) -> list[str]:
    return ["in.yaml", "out.yaml", "rest.txt", *words]


def parameter(name: str, **keys: str) -> str:
    return f"{name}:\n" + "".join(f"    {k}: {v}\n" for k, v in keys.items())


VALUES = "".join(
    parameter(f"V{k}", value=v, flags=f"-v{k}", descr=f"value {k}")
    for k, v in enumerate(
        [
            "1", "-3", "007", "0x1F", "1_000", "1.50", "1e3", "1.0e+3", ".5", "2.", "1:30", ".inf", ".nan", "yes", "No",
            "on", "OFF", "True", "~", "null", "", "''", "'it is'", '"a\\tb"', "a b # comment", "a#b", "[a, 1, 2.0, yes]",
            "[]", "2026-12-25", "1.0e-7", "12345678901234567890", "1e16", "0b101", "+5", "a: b",
        ]
    )
    if v != "a: b"
)  # fmt: skip

RCA = [
    C("none", []),
    C("one", ["in.yaml"]),
    C("two", ["in.yaml", "out.yaml"], {"in.yaml": CONFIG}),
    C("three", config([]), {"in.yaml": CONFIG}),
    C("version", config([]), {"in.yaml": CONFIG}, env={"FS_RECON_VERSION": "8.2.0 (stamp)"}),
    C("one-flag", config(["-gca", "x.gca"]), {"in.yaml": CONFIG}),
    C("mixed", config(["-s", "bert", "-gca", "x.gca", "-all", "-fast", "-i", "a b.nii"]), {"in.yaml": CONFIG}),
    C("disable", config(["-no-slow"]), {"in.yaml": CONFIG}),
    C("second-name", config(["--fast"]), {"in.yaml": CONFIG}),
    C("twice", config(["-gca", "a", "-gca", "b"]), {"in.yaml": CONFIG}),
    C("equals", config(["-gca=a=b"]), {"in.yaml": CONFIG}),
    C("equals-empty", config(["-gca="]), {"in.yaml": CONFIG}),
    C("equals-switch", config(["-fast=1"]), {"in.yaml": CONFIG}),
    C("equals-switch-two-dashes", config(["--fast=it's"]), {"in.yaml": CONFIG}),
    C("equals-three", config(["-seed=1"]), {"in.yaml": CONFIG}),
    C("equals-names", config(["-names=1", "b"]), {"in.yaml": CONFIG}),
    C("no-value", config(["-gca"]), {"in.yaml": CONFIG}),
    C("flag-as-value", config(["-gca", "-all"]), {"in.yaml": CONFIG}),
    C("negative", config(["-area", "-1.5"]), {"in.yaml": CONFIG}),
    C("negative-point", config(["-area", "-.5"]), {"in.yaml": CONFIG}),
    C("negative-exponent", config(["-area", "-1e3"]), {"in.yaml": CONFIG}),
    C("dash-and-blank", config(["-gca", "-a b"]), {"in.yaml": CONFIG}),
    C("dash-alone", config(["-gca", "-"]), {"in.yaml": CONFIG}),
    C("empty-value", config(["-gca", ""]), {"in.yaml": CONFIG}),
    C("three-values", config(["-seed", "-4", "5", "6", "7"]), {"in.yaml": CONFIG}),
    C("three-too-few", config(["-seed", "4", "5", "-all"]), {"in.yaml": CONFIG}),
    C("names-many", config(["-names", "a", "b", "-1", "-all", "c"]), {"in.yaml": CONFIG}),
    C("names-none", config(["-names", "-all"]), {"in.yaml": CONFIG}),
    C("dashes", config(["-s", "--", "-gca", "x"]), {"in.yaml": CONFIG}),
    C("dashes-as-value", config(["-gca", "--", "x"]), {"in.yaml": CONFIG}),
    C("dashes-in-names", config(["-names", "a", "--", "x"]), {"in.yaml": CONFIG}),
    C("abbreviation", config(["-gc", "x", "-fas"]), {"in.yaml": CONFIG}),
    C("capitals", config(["-GCA", "x"]), {"in.yaml": CONFIG}),
    C("negative-number-alone", config(["-5", "-gca", "x"]), {"in.yaml": CONFIG}),
    C("no-flags", config([]), {"in.yaml": parameter("A", value="1", descr="d")}),
    C("no-value-key", config([]), {"in.yaml": parameter("A", flags="-a", descr="d")}),
    C("bad-action", config([]), {"in.yaml": parameter("A", value="1", flags="-a", action="toggle", descr="d")}),
    C("nargs-0", config([]), {"in.yaml": parameter("A", value="1", flags="-a", nargs="0", descr="d")}),
    C("nargs-1", config(["-a", "x"]), {"in.yaml": parameter("A", value="1", flags="-a", nargs="1", descr="d")}),
    C("action-and-nargs", config(["-a", "x"]), {"in.yaml": parameter("A", value="1", flags="-a", action="enable", nargs="2", descr="d")}),
    C("no-descr", config(["-a", "x"]), {"in.yaml": parameter("A", value="1", flags="-a")}),
    C("same-flag", config([]), {"in.yaml": parameter("A", value="1", flags="-a", descr="d") + parameter("B", value="1", flags="-a", descr="d")}),
    C("values", config([]), {"in.yaml": VALUES}),
    C("missing", config([])),
    C("recon-all", ["@FS@/etc/recon-config.yaml", "out.yaml", "rest.txt", "-s", "bert", "-i", "a.nii", "-all", "-gca", "my.gca", "-decimate"]),
    C("recon-all-usage", ["@FS@/etc/recon-config.yaml", "out.yaml", "rest.txt", "-gca"]),
    C("recon-all-usage-120", ["@FS@/etc/recon-config.yaml", "out.yaml", "rest.txt", "-gca"], env={"COLUMNS": "120"}),
]  # fmt: skip

CSH = [
    C("none", []),
    C("config", ["in.yaml"], {"in.yaml": CONFIG}),
    C("values", ["in.yaml"], {"in.yaml": VALUES}),
    C("no-value-key", ["in.yaml"], {"in.yaml": parameter("A", value="1") + parameter("B", flags="-a", descr="d")}),
    C("quotes", ["in.yaml"], {"in.yaml": parameter("A", value="say \"no\"") + parameter("B", value="it's") + parameter("C", value="'\"it''s\"'") + parameter("D", value="$HOME `x`")}),
    C("missing", ["in.yaml"]),
    C("recon-all", ["@FS@/etc/recon-config.yaml"]),
]  # fmt: skip

SUBJECT = {"bert/scripts/": ""}
MATCHING = {"bert/scripts/build-stamp.txt": STAMP + "\n"}
DIFFERENT = {"bert/scripts/build-stamp.txt": OTHER + "\n"}
VERSION = [
    C("none", []),
    C("no-answer", ["--s", "bert"], SUBJECT),
    C("answer-last", ["--o"]),
    C("unknown", ["--o", "a", "--x", "y"]),
    C("no-subject-folder", ["--o", "a", "--s", "bert"]),
    C("help", ["--help"]),
    C("version", ["--version"]),
    C("version-in-a-name", ["--o", "a", "--s", "sub-version2"], {"sub-version2/": ""}),
    C("log", ["--o", "a", "--log", "x.log"]),
    C("old-answer", ["--o", "a"], {"a": "old\n"}),
    C("sd", ["--o", "a", "--sd", "other", "--s", "bert"], {"other/bert/": ""}),
    C("require-match", ["--o", "a", "--require-match", "--s", "bert"], DIFFERENT),
    C("no-require-match", ["--o", "a", "--no-require-match", "--s", "bert"], DIFFERENT, env={"REQUIRE_FS_MATCH": "1"}),
    C("test", ["--test"]),
    C("rule-word-notset", ["--o", "a", "--s", "bert"], SUBJECT, env={"REQUIRE_FS_MATCH": "NotSet"}),
    C("rule-word-notset-list", ["--o", "a"], {"fs-allowed-versions.txt": STAMP + "\n"}, env={"REQUIRE_FS_MATCH": "NotSet"}),
    C("rule-empty", ["--o", "a", "--s", "bert"], SUBJECT, env={"REQUIRE_FS_MATCH": ""}),
    C("rule-empty-list", ["--o", "a"], {"fs-allowed-versions.txt": ""}),
    *(
        C(
            f"rule-{r}-{f}-{s}",
            ["--o", "a", *(["--s", "bert"] if s != "none" else [])],
            {**subject, **({} if lst is None else {"fs-allowed-versions.txt": lst})},
            env={"REQUIRE_FS_MATCH": req},
        )
        for r, req in (("unset", None), ("0", "0"), ("1", "1"), ("2", "2"), ("this", STAMP), ("other", OTHER), ("both", f"{OTHER}:{STAMP}"))
        for f, lst in (("nolist", None), ("listthis", STAMP + "\n"), ("listother", OTHER + "\n"), ("listboth", f"{STAMP} {OTHER}\n"))
        for s, subject in (("none", {}), ("new", SUBJECT), ("same", MATCHING), ("different", DIFFERENT))
    ),
]  # fmt: skip

OS = [
    C("none", []),
    C("help", ["--help"]),
    C("version", ["--version"]),
    C("get", ["--get"]),
    C("get-then-unknown", ["--get", "--x"]),
    C("unknown", ["--x", "y"]),
    C("sd-last", ["--sd"]),
    C("no-subjects-folder", ["--check"], env={"SUBJECTS_DIR": None}),
    C("no-list", ["--check"]),
    C("no-list-verbose", ["--check", "--v"]),
    C("empty-list", ["--check", "--v"], {"fs-allowed-os.txt": ""}),
    C("other", ["--check"], {"fs-allowed-os.txt": "Rocky-Linux-9.6-Blue-Onyx\n"}),
    C("other-verbose", ["--v", "--check"], {"fs-allowed-os.txt": "Rocky-Linux-9.6-Blue-Onyx\n"}),
    C("this", ["--check"], {"fs-allowed-os.txt": "Rocky-Linux-9.6-Blue-Onyx @OS@\n"}),
    C("this-verbose", ["--check", "--v"], {"fs-allowed-os.txt": "Rocky-Linux-9.6-Blue-Onyx\n@OS@\n"}),
    C("sd", ["--check", "--sd", "@DIR@/other"], {"other/fs-allowed-os.txt": "x\n"}),
    C("no-check", ["--no-check", "--v"], {"fs-allowed-os.txt": "x\n"}),
    C("variable-0", ["--v"], {"fs-allowed-os.txt": "x\n"}, env={"FS_CHECK_OS": "0"}),
    C("variable-1", ["--v"], {"fs-allowed-os.txt": "x\n"}, env={"FS_CHECK_OS": "1"}),
    C("variable-0-check", ["--check", "--v"], {"fs-allowed-os.txt": "x\n"}, env={"FS_CHECK_OS": "0"}),
    C("variable-unset", ["--v"], {"fs-allowed-os.txt": "x\n"}),
]  # fmt: skip


#: The files each stand-in makes: the words before their names; ``last``: the last word is one.
MAKES = {
    "mri_convert": "last",
    "mri_concatenate_lta": "last",
    "mri_robust_register": "--lta --halfmov --halfmovlta",
    "mri_robust_template": "--lta --template",
    "mri_map_cpdat": "-out",
    "mri_vol2vol": "--o",
    "tkregister2_cmdl": "--reg --ltaout",
    "make_upright": "@2 @3",
    "mri_diff": "",
}

STAND_IN = """#!/bin/bash
# a stand-in of a FreeSurfer program: writes down its call, makes its outputs, ends as asked for
name=${0##*/}
echo "stand-in $name $*"
echo "$name $*" >> "$STAND_IN_FOLDER/calls.txt"
count=$(grep -c "^$name " "$STAND_IN_FOLDER/calls.txt")
if [ "$FAIL" = "$name" ] || [ "$FAIL" = "$name:$count" ]; then
    echo "stand-in $name fails" >&2
    exit 3
fi
makes="@MAKES@"
if [ "$makes" = last ]; then
    echo "$name" > "${!#}" || exit 1
    exit 0
fi
take=
n=0
for w in "$@"; do
    n=$((n + 1))
    case "$w" in
        --*|-out) take=; case " $makes " in *" $w "*) take=1 ;; esac ;;
        *)
            case " $makes " in *" @$n "*) echo "$name" > "$w" || exit 1 ;; esac
            if [ -n "$take" ]; then echo "$name" > "$w" || exit 1; fi
            ;;
    esac
done
[ "$name" = mri_diff ] && echo "12.5 sum of squared differences"
exit 0
"""


def stand_ins(d: Path, without: Sequence[str] = ()) -> None:
    """The stand-ins, in ``d/bin``."""
    (d / "bin").mkdir(parents=True, exist_ok=True)
    for name, makes in MAKES.items():
        if name not in without:
            at = d / "bin" / name
            at.write_text(STAND_IN.replace("@MAKES@", makes), encoding="utf-8")
            at.chmod(0o755)


def scripts_only(d: Path) -> None:
    """The stand-ins of the compiled programs: ``make_upright`` runs itself."""
    stand_ins(d, ("make_upright",))


WITH = {"PATH": "@DIR@/bin:@FS@/bin:/usr/bin:/bin", "STAND_IN_FOLDER": "@DIR@"}


def S(name, words, files=None, older=None, env=None, more=stand_ins) -> Call:
    """A call whose programs are stand-ins."""
    return Call(name, words, files or {}, older or {}, {**WITH, **(env or {})}, more)


UPRIGHT = [
    C("none", []),
    C("two", ["a.mgz", "b.mgz"]),
    S("good", ["in.mgz", "out/up.mgz", "up.lta"], {"in.mgz": "x", "out/": ""}, more=scripts_only),
    S("new-folder", ["in.mgz", "out/new/up.mgz", "up.lta", "more"], {"in.mgz": "x"}, more=scripts_only),
    S("convert-fails", ["in.mgz", "up.mgz", "up.lta"], {"in.mgz": "x"}, env={"FAIL": "mri_convert"}, more=scripts_only),
    S("register-fails", ["in.mgz", "up.mgz", "up.lta"], {"in.mgz": "x"}, env={"FAIL": "mri_robust_register"}, more=scripts_only),
]  # fmt: skip


def point(name: str) -> dict[str, str]:
    """A finished time point's files."""
    volumes = ("rawavg", "orig", "norm", "T1", "brainmask", "aseg")
    return {f"{name}/mri/{v}.mgz": f"{name} {v}\n" for v in volumes} | {
        f"{name}/mri/orig/001.mgz": f"{name} 001\n"
    }


def base(name: str, *points: str) -> dict[str, str]:
    """A finished base's files."""
    files = {f"{name}/base-tps": "".join(f"{p}\n" for p in points)}
    files |= {
        f"{name}/mri/{v}.mgz": f"{name} {v}\n" for v in ("norm", "T1", "orig", "brainmask", "aseg")
    }
    files |= {f"{name}/mri/transforms/{p}_to_{name}.lta": f"{p} to {name}\n" for p in points}
    files[f"{name}/mri/transforms/talairach.lta"] = "talairach\n"
    files |= {f"{name}/surf/{h}.{s}": f"{h} {s}\n" for h in ("lh", "rh") for s in ("white", "pial", "sphere")}  # fmt: skip
    return files


TWO = point("one") | point("two")
BASE = [
    C("none", []),
    C("help", ["-help"]),
    C("version", ["--version"]),
    S("one-point", ["-base", "b", "-tp", "one"], TWO),
    S("two-points", ["-base", "b", "-tp", "one", "-tp", "two"], TWO),
    S("base-tp", ["-base", "b/", "-base-tp", "one/", "-base-tp", "x/two"], TWO),
    S("logs", ["-base", "b", "-tp", "one", "-tp", "two", "-log", "@DIR@/r.log", "-cf", "@DIR@/r.cmd", "-sf", "@DIR@/r.st"], TWO),
    S("affine", ["-base-affine", "b", "-tp", "one", "-tp", "two"], TWO),
    S("affine-one-point", ["-base-affine", "b", "-tp", "one"], TWO),
    S("base-invol", ["-base", "b", "-base-invol", "T1.mgz", "-tp", "one", "-tp", "two"], TWO),
    S("no-base-init", ["-base", "b", "-tp", "one", "-tp", "two", "-nobase-init"], TWO),
    S("no-skullstrip", ["-base", "b", "-tp", "one", "-tp", "two", "-noskullstrip"], TWO),
    S("nothing", ["-base", "b", "-tp", "one", "-noskullstrip", "-nobase-init"], TWO),
    S("s", ["-s", "b", "-tp", "one"], TWO),
    S("diff-fails", ["-base", "b", "-tp", "one", "-tp", "two"], TWO, env={"FAIL": "mri_diff"}),
    S("upright-fails", ["-base", "b", "-tp", "one"], TWO, env={"FAIL": "make_upright"}),
    S("convert-fails", ["-base", "b", "-tp", "one"], TWO, env={"FAIL": "mri_convert"}),
    S("template-fails", ["-base", "b", "-tp", "one", "-tp", "two"], TWO, env={"FAIL": "mri_robust_template"}),
    S("second-template-fails", ["-base", "b", "-tp", "one", "-tp", "two"], TWO, env={"FAIL": "mri_robust_template:2"}),
    S("third-template-fails", ["-base", "b", "-tp", "one", "-tp", "two"], TWO, env={"FAIL": "mri_robust_template:3"}),
    S("concatenate-fails", ["-base", "b", "-tp", "one", "-tp", "two"], TWO, env={"FAIL": "mri_concatenate_lta:2"}),
    S("again", ["-base", "b", "-tp", "one"], TWO | {"b/scripts/rca-base-init.log": "old\n", "b/scripts/recon-all.cmd": "old\n", "b/base-tps": "x\n"}),
    S("no-base", ["-tp", "one"], TWO),
    S("no-subject", ["-noskullstrip"], TWO),
    S("no-points", ["-base", "b"], TWO),
    S("same-name", ["-base", "one", "-tp", "one"], TWO),
    S("base-last", ["-base"], TWO),
    S("tp-last", ["-base", "b", "-tp"], TWO),
    S("unknown", ["-base", "b", "-x", "y"], TWO),
    S("sd", ["-sd", "@DIR@", "-base", "b", "-tp", "one"], TWO),
    S("no-sf-file", ["-base", "b", "-tp", "one", "-log", "none/r.log"], TWO),
]  # fmt: skip

LONG = point("one") | base("b", "one", "two")
MANY = LONG | {
    f"one/mri/orig/00{n}{e}": f"00{n}{e}\n"
    for n in (1, 2, 3)
    for e in (".mgz", ".lta", "-iscale.txt")
}
MADE = {"one.long.b/mri/orig.mgz": "old\n", "one.long.b/mri/rawavg.mgz": "old\n"}
AGED = {name: 5 for name in (*LONG, *MANY)}
LONGMC = [
    C("none", []),
    C("help", ["--help"]),
    C("version", ["-version"]),
    S("one-run", ["-long", "one", "b"], LONG),
    S("s", ["-long", "one/", "b/", "-s", "other"], LONG),
    S("longitudinal-ss", ["-longitudinal", "one", "b", "--s", "other"], LONG),
    S("many-runs", ["-long", "one", "b"], MANY),
    S("many-runs-newer", ["-long", "one", "b", "-no-force-update"], MANY | MADE | {f"one/mri/orig/00{n}-to-base.lta": "old\n" for n in (1, 2, 3)}, AGED | {f"one/mri/orig/00{n}-to-base.lta": 2 for n in (1, 2, 3)}),
    S("many-runs-conf2hires", ["-long", "one", "b", "-conf2hires"], MANY),
    S("many-runs-fail", ["-long", "one", "b"], MANY, env={"FAIL": "mri_robust_template"}),
    S("no-force-newer", ["-long", "one", "b", "-no-force-update"], LONG | MADE, AGED),
    S("no-force-older", ["-long", "one", "b", "--no-force-update"], LONG | MADE, {k: 9 for k in MADE}),
    S("variable-0", ["-long", "one", "b"], LONG | MADE, AGED, env={"RCA_LONGMC_FORCE_UPDATE": "0"}),
    S("variable-0-force", ["-long", "one", "b", "-force-update"], LONG | MADE, AGED, env={"RCA_LONGMC_FORCE_UPDATE": "0"}),
    S("conf2hires", ["-long", "one", "b", "-conf2hires"], LONG),
    S("conf2hires-off", ["-long", "one", "b", "--conf2hires", "--no-conf2hires"], LONG),
    S("conf2hires-newer", ["-long", "one", "b", "-conf2hires", "-no-force-update"], LONG | MADE | {"one.long.b/mri/transforms/rawavgcross2conf.lta": "old\n"}, AGED | {"one.long.b/mri/transforms/rawavgcross2conf.lta": 2}),
    S("conf2hires-new-base", ["-long", "one", "b", "-conf2hires", "-no-force-update"], LONG | MADE | {"one.long.b/mri/transforms/rawavgcross2conf.lta": "old\n"}, AGED | {k: 3 for k in MADE} | {"one.long.b/mri/transforms/rawavgcross2conf.lta": 4, "b/mri/transforms/one_to_b.lta": 1}),
    S("log", ["-long", "one", "b", "--log", "@DIR@/x.log"], LONG | {"x.log": "old\n"}),
    S("no-log", ["-long", "one", "b", "--nolog"], LONG),
    S("no-runs", ["-long", "one", "b"], {k: v for k, v in LONG.items() if "001" not in k}),
    S("no-runs-log", ["-long", "one", "b", "--log", "@DIR@/x.log"], {k: v for k, v in LONG.items() if "001" not in k}),
    S("no-lta", ["-long", "one", "b"], {k: v for k, v in MANY.items() if k != "one/mri/orig/001.lta" and "003" not in k and "002" not in k} | {"one/mri/orig/002.mgz": "002\n"}),
    S("no-transform", ["-long", "one", "b"], {k: v for k, v in LONG.items() if "one_to_b" not in k}),
    S("no-point", ["-long", "three", "b"], LONG),
    S("no-base", ["-long", "one", "c"], LONG),
    S("no-long", ["-s", "x"], LONG),
    S("long-one-word", ["-long", "one"], LONG),
    S("unknown", ["-long", "one", "b", "-x"], LONG),
    S("sd", ["-sd", "@DIR@", "-long", "one", "b"], LONG),
    S("convert-fails", ["-long", "one", "b"], LONG, env={"FAIL": "mri_convert:2"}),
    S("tkregister-fails", ["-long", "one", "b", "-conf2hires"], LONG, env={"FAIL": "tkregister2_cmdl"}),
    S("vol2vol-fails", ["-long", "one", "b", "-conf2hires"], LONG, env={"FAIL": "mri_vol2vol"}),
    S("tmp", ["-long", "one", "b", "--tmp", "t", "--tmpdir", "t", "--nocleanup", "--cleanup"], LONG),
]  # fmt: skip

CONTROL = {"one/tmp/control.dat": "1 2 3\ninfo\nnumpoints 1\nuseRealRAS 0\n"}
LONG_TP = [
    C("none", []),
    C("help", ["-help"]),
    C("version", ["--version"]),
    S("plain", ["-long", "one", "b"], LONG),
    S("logs", ["-long", "one", "b", "-s", "x", "-log", "@DIR@/r.log", "-cf", "@DIR@/r.cmd", "-sf", "@DIR@/r.st"], LONG),
    S("control-points", ["-longitudinal", "one/", "b/", "-log", "@DIR@/r.log"], LONG | CONTROL),
    S("control-points-newer", ["-long", "one", "b", "-log", "@DIR@/r.log"], LONG | CONTROL | {"one.long.b/tmp/control.dat": "mine\n"}, {k: 5 for k in LONG | CONTROL}),
    S("control-points-forced", ["-long", "one", "b", "--force-update"], LONG | CONTROL | {"one.long.b/tmp/control.dat": "mine\n"}, {k: 5 for k in LONG | CONTROL}),
    S("base-control-volume", ["-long", "one", "b", "-uselongbasectrlvol"], LONG | CONTROL),
    S("hemi", ["-long", "one", "b", "-hemi", "rh"], LONG),
    S("bad-hemi", ["-long", "one", "b", "-hemi", "both"], LONG),
    S("samseg", ["-long-samseg", "b", "sub/x"], LONG),
    S("conf2hires", ["-long", "one", "b", "-conf2hires"], LONG),
    S("expert", ["-long", "one", "b", "-expert", "x.opts"], LONG | {"x.opts": "longmc --no-force-update\nmri_fill -a\n"}),
    S("expert-missing", ["-long", "one", "b", "-expert", "x.opts"], LONG),
    S("dontrun", ["-long", "one", "b", "-dontrun"], LONG | CONTROL),
    S("again", ["-long", "one", "b"], LONG | {f"one.long.b/{k}": "old\n" for k in ("mri/brainmask_b.mgz", "mri/aseg_b.mgz", "mri/transforms/talairach.lta", *(f"surf/{h}.{s}" for h in ("lh", "rh") for s in ("orig", "orig_white", "orig_pial", "sphere")))}, {k: 5 for k in LONG}),
    S("cp-force", ["-long", "one", "b", "-cp-force"], LONG | {f"one.long.b/surf/{h}.sphere": "old\n" for h in ("lh", "rh")}, {k: 5 for k in LONG}),
    S("cp-force-variable", ["-long", "one", "b"], LONG | {f"one.long.b/surf/{h}.sphere": "old\n" for h in ("lh", "rh")}, {k: 5 for k in LONG}, env={"FS_RCA_LONG_TP_INIT_CP_FORCE": "1"}),
    S("cp-fp", ["-long", "one", "b", "-cp-fp", "-cp-force", "-no-cp-force"], LONG, {k: 5 for k in LONG}),
    S("nolog", ["-long", "one", "b", "-log", "@DIR@/r.log", "-nolog"], LONG),
    S("no-base-list", ["-long", "one", "b"], {k: v for k, v in LONG.items() if k != "b/base-tps"}),
    S("no-brainmask", ["-long", "one", "b"], {k: v for k, v in LONG.items() if k != "b/mri/brainmask.mgz"}),
    S("no-pial", ["-long", "one", "b"], {k: v for k, v in LONG.items() if k != "b/surf/lh.pial"}),
    S("longmc-fails", ["-long", "one", "b"], LONG, env={"FAIL": "mri_convert"}),
    S("map-fails", ["-long", "one", "b"], LONG | CONTROL, env={"FAIL": "mri_map_cpdat"}),
    S("no-long", ["-hemi", "lh"], LONG),
    S("only-subject", ["-s", "x"], LONG),
    S("long-one-word", ["-long", "one"], LONG),
    S("unknown", ["-long", "one", "b", "-x"], LONG),
    S("sd", ["-sd", "@DIR@", "-long", "one", "b"], LONG),
]  # fmt: skip

READY = point("one") | point("two") | point("three") | base("b", "one", "two")
AFFINE = {"b/mri/transforms/one_to_b_affine.lta": "affine\n"}
ADD = [
    C("none", []),
    C("one", ["b"]),
    S("good", ["b", "three"], READY),
    S("affine", ["b", "three"], READY | AFFINE),
    S("in-already", ["b", "two"], READY),
    S("in-already-last-slash", ["b", "two/"], READY),
    S("last-slash", ["b/", "three"], READY),
    S("last-slash-point", ["b", "three/"], READY),
    S("no-base", ["c", "three"], READY),
    S("no-point", ["b", "four"], READY),
    S("no-point-norm", ["b", "three"], {k: v for k, v in READY.items() if k != "three/mri/norm.mgz"}),
    S("no-base-norm", ["b", "three"], {k: v for k, v in READY.items() if k != "b/mri/norm.mgz"}),
    S("no-old-norm", ["b", "three"], {k: v for k, v in READY.items() if k != "two/mri/norm.mgz"}),
    S("no-list", ["b", "three"], {k: v for k, v in READY.items() if k != "b/base-tps"}),
    S("no-folder", ["b", "three"], READY, env={"SUBJECTS_DIR": "@DIR@/none"}),
    S("no-variable", ["b", "three"], READY, env={"SUBJECTS_DIR": None}),
    S("register-fails", ["b", "three"], READY, env={"FAIL": "mri_robust_register"}),
    S("affine-register-fails", ["b", "three"], READY | AFFINE, env={"FAIL": "mri_robust_register:2"}),
    S("third-register-fails", ["b", "three"], READY | AFFINE, env={"FAIL": "mri_robust_register:3"}),
    S("template-fails", ["b", "three"], READY, env={"FAIL": "mri_robust_template"}),
    S("diff-fails", ["b", "three"], READY, env={"FAIL": "mri_diff"}),
    S("concatenate-fails", ["b", "three"], READY, env={"FAIL": "mri_concatenate_lta"}),
]  # fmt: skip


def volumes(d: Path) -> None:
    """Small segmentations: ``a``; ``b``, two of its voxels changed; ``same``, ``a`` as floats with fractions;
    ``far``, ``a`` with another place in space; ``two``, two frames; ``big``, another size; ``diff``, a
    difference."""
    import nibabel as nib
    import numpy as np

    affine = np.array([[-1.0, 0, 0, 3], [0, 0, 1, -2], [0, -1, 0, 4], [0, 0, 0, 1]])
    a = (np.arange(5 * 6 * 7).reshape(5, 6, 7) * 7 % 60).astype(np.uint8)
    b = a.astype(np.int32)
    b[1, 2, 3], b[4, 0, 6] = 251, 1000
    diff = np.full(a.shape, 256, np.int32)
    diff[0, 0, 0], diff[4, 5, 6] = 7, 0
    moved = affine + np.array([[0, 0, 0, 10.0]] + [[0.0] * 4] * 3)
    for name, data, place in (
        ("a", a, affine),
        ("b", b, affine),
        ("same", a.astype(np.float32) + 0.75, affine),
        ("negative", -a.astype(np.float32) - 0.75, affine),
        ("far", b, moved),
        ("two", np.stack([a, b.astype(np.uint8)], axis=-1), affine),
        ("big", np.zeros((8, 8, 8), np.uint8), affine),
        ("diff", diff, affine),
        ("fraction", np.where(diff == 256, 256.5, diff).astype(np.float32), affine),
    ):
        nib.save(nib.MGHImage(data, place), d / f"{name}.mgz")


def V(name: str, *words: str, env=None, memory=False) -> Call:
    return Call(name, words, env=env or {}, more=volumes, memory=memory)


SEG_DIFF = [
    C("none", []),
    C("help", ["--help"]),
    C("version", ["--version"]),
    C("version-later", ["--seg1", "a", "--VERSION"]),
    C("version-between", ["--seg1", "a", "--version", "--seg2", "b"]),
    C("unknown", ["--seg3", "x"]),
    C("unknown-one-dash", ["-seg1", "x"]),
    C("word", ["x"]),
    *(C(f"{w}-last", [f"--{w}"]) for w in ("seg1", "seg", "seg2", "diff", "diff-in", "merged")),
    C("checkopts", ["--SEG1", "a", "--seg2", "b", "--Diff", "d", "--checkopts"]),
    V("nocheckopts", "--checkopts", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "d.mgz", "--nocheckopts"),
    C("no-seg", ["--diff", "d"]),
    C("no-diff", ["--seg1", "a", "--seg2", "b"]),
    C("both-diffs", ["--seg1", "a", "--diff", "d", "--diff-in", "e"]),
    C("no-seg2", ["--seg1", "a", "--diff", "d"]),
    C("merged-with-diff", ["--seg1", "a", "--seg2", "b", "--diff", "d", "--merged", "m"]),
    C("no-merged", ["--seg", "a", "--diff-in", "d"]),
    C("seg2-with-diff-in", ["--seg", "a", "--diff-in", "d", "--merged", "m", "--seg2", "b"]),
    V("no-subjects-folder", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "d.mgz", env={"SUBJECTS_DIR": None}),
    V("diff", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "d.mgz"),
    V("equal", "--seg1", "a.mgz", "--seg2", "same.mgz", "--diff", "d.mgz"),
    V("equal-force", "--seg1", "a.mgz", "--seg2", "same.mgz", "--diff", "d.mgz", "--diff-force"),
    V("negative", "--seg1", "a.mgz", "--seg2", "negative.mgz", "--diff", "d.mgz"),
    V("far", "--seg1", "a.mgz", "--seg2", "far.mgz", "--diff", "d.mgz"),
    V("two-frames", "--seg1", "a.mgz", "--seg2", "two.mgz", "--diff", "d.mgz"),
    V("nifti", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "d.nii.gz"),
    V("smaller-first", "--seg1", "a.mgz", "--seg2", "big.mgz", "--diff", "d.mgz", memory=True),
    V("larger-first", "--seg1", "big.mgz", "--seg2", "a.mgz", "--diff", "d.mgz"),
    V("no-first", "--seg1", "x.mgz", "--seg2", "b.mgz", "--diff", "d.mgz"),
    V("no-second", "--seg1", "a.mgz", "--seg2", "x.mgz", "--diff", "d.mgz"),
    V("merge", "--seg", "a.mgz", "--diff-in", "diff.mgz", "--merged", "m.mgz"),
    V("merge-fraction", "--seg", "same.mgz", "--diff-in", "fraction.mgz", "--merged", "m.mgz"),
    V("merge-no-diff", "--seg", "a.mgz", "--diff-in", "x.mgz", "--merged", "m.mgz"),
    V("cannot-write", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "none/d.mgz"),
    V("unknown-format", "--seg1", "a.mgz", "--seg2", "b.mgz", "--diff", "d.xyz"),
]  # fmt: skip

SHAPE = (44, 48, 46)


def transform_file(d: Path, name: str, source: str, target: str, shift: Sequence[float]) -> None:
    """A transform's file (``.lta``, voxel to voxel) between two of the heads' volumes: a small shift."""
    geometry = "".join(
        f"{which} volume info\nvalid = 1  # volume info valid\nfilename = {at}\n"
        f"volume = {SHAPE[0]} {SHAPE[1]} {SHAPE[2]}\nvoxelsize = 4.0 4.0 4.0\n"
        "xras   = -1.0 0.0 0.0\nyras   = 0.0 0.0 -1.0\nzras   = 0.0 1.0 0.0\ncras   = 0.0 0.0 0.0\n"
        for which, at in (("src", d / source), ("dst", d / target))
    )
    rows = "".join(
        " ".join(f"{1.0 if i == j else 0.0:.15e}" for j in range(3)) + f" {shift[i]:.15e}\n"
        for i in range(3)
    )
    (d / name).parent.mkdir(parents=True, exist_ok=True)
    (d / name).write_text(
        "type      = 0 # LINEAR_VOX_TO_VOX\nnxforms   = 1\nmean      = 0.0 0.0 0.0\nsigma     = 1.0\n1 4 4\n"
        + rows
        + "0.0 0.0 0.0 1.0\n"
        + geometry
        + "subject \nfscale 0.000000\n",
        encoding="utf-8",
    )


def heads(d: Path) -> None:
    """Three time points of a small made head (voxels of 4 mm, moved a little from one to the next) with the volumes the
    scripts read, a base ``b`` of the first two, and the second time point's two runs."""
    import nibabel as nib
    import numpy as np

    affine = np.array([[-4.0, 0, 0, 88], [0, 0, 4, -92], [0, -4, 0, 96], [0, 0, 0, 1]])
    grid = np.stack(
        np.meshgrid(*(np.arange(n, dtype=float) for n in SHAPE), indexing="ij"), axis=-1
    )

    def head(shift, turn: float):
        c, s = np.cos(turn), np.sin(turn)
        q = grid - np.array(SHAPE) / 2 - np.array(shift)
        q = np.stack(
            [c * q[..., 0] - s * q[..., 1], s * q[..., 0] + c * q[..., 1], q[..., 2]], axis=-1
        )
        r = np.sqrt((q[..., 0] / 15) ** 2 + (q[..., 1] / 18) ** 2 + (q[..., 2] / 16) ** 2)
        white = 110 * np.exp(-((r / 0.7) ** 4))
        gray = 70 * np.exp(-(((r - 0.85) / 0.12) ** 2))
        folds = (
            12
            * np.sin(q[..., 0] / 2.1)
            * np.cos(q[..., 1] / 2.7 + 0.4)
            * np.sin(q[..., 2] / 2.4 + 1)
            * (r < 1)
        )
        nose = 60 * np.exp(
            -(((q[..., 0] - 3) / 3) ** 2 + ((q[..., 1] + 19) / 3) ** 2 + ((q[..., 2] - 4) / 3) ** 2)
        )
        return np.clip(white + gray + folds + nose, 0, 255), r < 1

    moves = {"one": ((0.0, 0.0, 0.0), 0.0), "two": ((0.7, -0.5, 0.3), 0.03), "three": ((-0.6, 0.4, 0.8), -0.04), "b": ((0.3, -0.2, 0.1), 0.01)}  # fmt: skip
    for name, (shift, turn) in moves.items():
        image, brain = head(shift, turn)
        whole = np.rint(image).astype(np.uint8)
        inside = np.where(brain, whole, 0).astype(np.uint8)
        (d / name / "mri/orig").mkdir(parents=True)
        for file, data in (
            ("rawavg", image.astype(np.float32)),
            ("orig", whole),
            ("T1", whole),
            ("norm", inside),
            ("brainmask", inside),
            ("aseg", np.where(brain, 2, 0).astype(np.uint8)),
            ("orig/001", image.astype(np.float32)),
        ):
            nib.save(nib.MGHImage(data, affine), d / name / "mri" / f"{file}.mgz")
    second = np.roll(head(*moves["two"])[0], 1, axis=2) * 1.1
    nib.save(nib.MGHImage(second.astype(np.float32), affine), d / "two/mri/orig/002.mgz")
    for run, shift, scale in (("001", (0, 0, 0), "1.0"), ("002", (0, 0, -1), "0.909090909")):
        transform_file(
            d, f"two/mri/orig/{run}.lta", f"two/mri/orig/{run}.mgz", "two/mri/rawavg.mgz", shift
        )
        (d / f"two/mri/orig/{run}-iscale.txt").write_text(f"{scale}\n", encoding="utf-8")
    for name, shift in (("one", (0.3, -0.2, 0.1)), ("two", (-0.4, 0.3, -0.2))):
        transform_file(
            d, f"b/mri/transforms/{name}_to_b.lta", f"{name}/mri/norm.mgz", "b/mri/norm.mgz", shift
        )
    (d / "b/base-tps").write_text("one\ntwo\n", encoding="utf-8")


def H(name: str, *words: str) -> Call:
    """A call of FreeSurfer's own programs on the made heads."""
    return Call(name, words, more=heads)


UPRIGHT += [H("real", "two/mri/norm.mgz", "up/norm.mgz", "up/norm.lta")]
BASE += [
    H("real-one-point", "-base", "new", "-tp", "two"),
    H("real-two-points", "-base", "new", "-tp", "one", "-tp", "two"),
    H("real-affine", "-base-affine", "new", "-tp", "one", "-tp", "two", "-tp", "three"),
]
LONGMC += [
    H("real-one-run", "-long", "one", "b"),
    H("real-two-runs", "-long", "two", "b"),
    H("real-conf2hires", "-long", "one", "b", "-conf2hires"),
]
ADD += [H("real", "b", "three")]

#: Every program's calls.
CALLS: dict[str, list[Call]] = {
    "UpdateNeeded": UPDATE,
    "fsr-checkxopts": XOPTS,
    "fsr-getxopts": GETXOPTS,
    "fname2stem": STEM,
    "csvprint": CSV,
    "rca-config": RCA,
    "rca-config2csh": CSH,
    "fs-check-version": VERSION,
    "fs-check-os": OS,
    "make_upright": UPRIGHT,
    "rca-base-init": BASE,
    "longmc": LONGMC,
    "rca-long-tp-init": LONG_TP,
    "mri_add_new_tp": ADD,
    "mri_seg_diff": SEG_DIFF,
}
