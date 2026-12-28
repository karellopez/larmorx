# SPDX-License-Identifier: Apache-2.0
"""Parity of ``fname2stem``, ``fsr-getxopts``, ``csvprint``, ``rca-config`` and ``rca-config2csh`` (clean rooms of crate larmorx-fs-scripts, written from
``specs/freesurfer-small-scripts.md`` and ``specs/fsr-getxopts.md``) with FreeSurfer 8.2.0's scripts, which are run, never opened.

Three of them are Python scripts. Where Python itself ends one, its traceback quotes the script: only its last lines, the error's own words, are
kept, and they are what larmorx prints.
"""

from __future__ import annotations

import contextlib
import re
import shlex
from collections import Counter
from pathlib import Path

import numpy as np

from larmorx_validation.parity.freesurfer_file_names import available
from larmorx_validation.parity.freesurfer_lines import compare_lines, first_difference, run
from larmorx_validation.parity.freesurfer_scripts import HERE, Kept, mask, subject
from larmorx_validation.parity.harness import SKIPPED, Case, CaseResult, CheckList, Outcome, Suite

SUITE = "freesurfer-small-scripts-clean-room"
#: A line that Python prints before an error's own words.
TRACEBACK = re.compile(r"(?m)^Traceback \(most recent call last\):\n((  File .*\n(    .*\n)*)|(\n|During .*\n|The above .*\n))*")  # fmt: skip
Text = str | bytes
Files = dict[str, Text]

#: Files of parameters, right and wrong, for `rca-config2csh`.
TEXTS: list[str | bytes] = [
    "",
    "# only\n",
    "a\n",
    "- a\n- b\n",
    "A: 3\n",
    "A:\n",
    "A: [1, 2]\n",
    "A: text\n",
    "A:\n  value: {a: 1, b: [c, 'd']}\n",
    "A:\n  value:\n  - 1\n  - x y\n  - [a, 'b', \"c\", ~, 1.5]\n",
    "A:\n  value:\n    x: 1\n    y: 'z'\n",
    "1:\n  value: x\nyes:\n  value: y\n1.5:\n  value: z\n",
    "A:\n  value: |\n    two\n    lines\n",
    "A:\n  value: >-\n    two\n    lines\n",
    "A:\n  value: one\n    more\n",
    "A:\n  value: a\nA:\n  value: b\nB:\n  value: c\n",
    "A:\n  value: 2001-12-14t21:59:43.10-05:00\nB:\n  value: 2001-12-14 21:59:43\nC:\n  value: 2002-1-1\nD:\n  value: 2001-12-15 2:59:43.1Z\n",
    "A:\n  value: 2001-13-14\n",
    "A:\n  value: 2001-02-30\n",
    "A:\n  value: 017\nB:\n  value: 08\nC:\n  value: 1:30.5\nD:\n  value: -0x1f\nE:\n  value: 1_0.5_0\nF:\n  value: -.inf\nG:\n  value: +1.5\n",
    "A:\n  value: a: b\n",
    "A:\n  value: 'x\n",
    "A:\n  value: \"x\n",
    "A:\n  value: [a, b\n",
    "A:\n\tvalue: 1\n",
    "A:\n  value: 1\n b: 2\n",
    "A:\n  value: @x\n",
    "A:\n  value: `x\n",
    "A:\n  value: %x\n",
    "A:\n  value: !!str 1\n",
    "A:\n  value: !x 1\n",
    "A: &x\n  value: 1\nB: *x\n",
    "A:\n  value: *y\n",
    "A:\n  value: [?-fast]\n",
    "A:\n  value: [?a, b]\n",
    "A:\n  value: [? a, b]\n",
    "A:\n  value: [? a : c, b]\n",
    "A:\n  value: {?a: 1}\n",
    "A:\n  value: {? a: 1}\n",
    "A:\n  value: [a ?b]\n",
    "A:\n  value: [:a, b]\n",
    "A:\n  value: [a:b, c]\n",
    "A:\n  value: [a :b, c]\n",
    "A:\n  value: [?, b]\n",
    "A:\n  value: {?}\n",
    "A:\n  value: [-, b]\n",
    "A:\n  value: [-b, c]\n",
    "A:\n  value: ?b\n",
    "A:\n  value: :b\n",
    "A:\n  value: [&x a, *x]\n",
    "A:\n  value: [!!str 1, !!int '2']\n",
    "A:\n  value: [a: ]\n",
    "A:\n  value: {a, b: , c}\n",
    "A:\n  value: [a,,b]\n",
    "A:\n  value: [,a]\n",
    "A:\n  value: [\"a\":b, 'c':d]\n",
    "A:\n  value: ? a\n",
    "? A\n",
    "A:\n  ?value: 1\n",
    "A:\n  value: [a\n  b, c]\n",
    "A:\n  value: [a, b]c\n",
    "A:\n  value: 'x'y\n",
    "! A:\n  value: 1\n",
    "A:\n  ! value: 1\n",
    "A:\n  !!str value: ! 1\n",
    "A:\n  value: ! 1\n",
    "A:\n  value: ! [1, a]\n",
    "A:\n  value: [! 1, ! a]\n",
    "A:\n  value: !\n",
    "A:\n  !!int 1: x\n  value: 2\n",
    "!!str 1:\n  value: 2\n",
    "A:\n  !x value: 2\n",
    "A:\n  value: !<tag:yaml.org,2002:str> 1\n",
    ":\n  value: 1\n",
    "A:\n  : 1\n  value: 2\n",
    "A:\n  value: !!float 1\n",
    "A:\n  value: !!int a\n",
    "A:\n  value: !!bool a\n",
    "A:\n  value: !!null x\n",
    "A:\n  value: ![-5]\n",
    "A:\n  value: [! 1]\n",
    "A:\n  value: !!str, b\n",
    "A:\n  value: !{a: 1}\n",
    "A:\n  value: !! 1\n",
    "A:\n  value: !!str{a}\n",
    "A:\n  value: 1\n  &x: 2\n&y B:\n  value: 3\nC: *y\n",
    "A:\n  value: =\n",
    "A:\n  value: ''''\n",
    "A:\n  value: \"it's \\\"x\\\"\"\n",
    "A:\n  value: ['it''s', 'say \"x\"', a\"b, \"it's \\\"x\\\"\"]\n",
    "A:\n  value: 1e400\nB:\n  value: 1.0e+400\nC:\n  value: 123456789.123456789\nD:\n  value: 1.0e+16\nE:\n  value: 0.0001\nF:\n  value: 0.00001\n",
    "---\nA:\n  value: 1\n",
    "---\nA:\n  value: 1\n---\nB:\n  value: 1\n",
    b'A:\n  value: \xe9\n',
    "A:\n  value: é\n",
    "A:\n  value: a é \"x\"\nBé:\n  value: [é]\n",
    "A:\n  value: x\\\\y\n",
    "A b:\n  value: x\n",
    "\"A\\\"b\":\n  value: x\n",
    "? A\n: value: 1\n",
    "A:\n  value: x   # c\nB:\n  value: x#c\nC:\n  value: \"x\"#c\n",
    "A:\n  value: \"a\\x41\\u00e9\\n\"\n",
    "A:\n  value: 1\nB\n",
    "A:\n  value: a, b\nB:\n  value: [a b, c: d, e]\n",
]  # fmt: skip

#: Files of parameters and, for each, the arguments that `rca-config` gets after its three names (with `=` all of them; before a `|` its
#: environment).
CONFIGS: list[tuple[str | bytes, list[str]]] = [
    ("A:\n  value: 1\n  flags: -a\n  descr: d\n~:\n  value: 1\n  flags: [-b, --bb]\n  descr: d\n", ["-a 2 -b 3", "-b", "-q"]),
    ("", [""]),
    ("a\n", ["-x"]),
    ("A: 3\n", [""]),
    ("A:\n", [""]),
    ("A: text\n", [""]),
    ("A:\n  value: 1\n  flags:\n  descr: d\n", [""]),
    ("A:\n  value: 1\n  flags: a\n  descr: d\n", ["a"]),
    ("A:\n  value: 1\n  flags: [a, -b]\n  descr: d\n", [""]),
    ("A:\n  value: 1\n  flags: []\n  descr: d\n", [""]),
    ("A:\n  value: 1\n  flags: 3\n  descr: d\n", [""]),
    ("A:\n  value: 1\n  flags: [-a, 3]\n  descr: d\n", [""]),
    ("A:\n  value: 1\n  flags: -5\n  descr: d\n", ["-5 x"]),
    ("A:\n  value: 1\n  flags: '-5'\n  descr: d\n", ["-5 x -6"]),
    ("A:\n  value: 1\n  flags: '-5'\n  descr: d\nB:\n  value: 1\n  flags: -b\n  descr: d\n", ["-b -6", "-6 -b x"]),
    ("A:\n  value: 1\n  flags: -a b\n  descr: d\n", ["\"-a b\" x"]),
    ("A:\n  value: 1\n  flags: [-a, -a]\n  descr: d\n", ["-a x"]),
    ("A:\n  value: 1\n  flags: -h\n  descr: d\n", ["-h x"]),
    ("A:\n  value: 1\n  flags: -a\n  descr: d\n", ["-h", "--help -a", "=in.yaml none/o.yaml r.txt -a x", "=in.yaml o.yaml none/r.txt -a x", "=. o.yaml r.txt -a x", "-a é -b \"é ü\"", "\"-a=x y\" \"-c=x y\" \"-a x\"", "b -a x c -a y -d"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: x\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: -1\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: \"?\"\n  descr: d\n", ["-a b c", "-a"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: \"*\"\n  descr: d\n", ["-a", "-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: 1.5\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs:\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: ...\n  descr: d\n", ["-a b -c"]),
    ("A:\n  value: 1\n  flags: -a\n  action:\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  action: yes\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  action: enable\n  nargs: 0\n  descr: d\n", ["-a b c"]),
    ("A:\n  value: 1\n  flags: -a\n  descr:\n", [""]),
    ("A:\n  value: 1\n  flags: -a\n  descr: 5\n", [""]),
    ("A:\n  value: 1\n  flags: -a\n  descr: \"two\\nlines\"\n", [""]),
    ("A:\n  value: 1\n  flags: -a\n  descr: 100% of\n", ["-a"]),
    ("A:\n  value: [\"it's\", 'x', [1, y]]\n  flags: -a\n  descr: [a, 1]\n", [""]),
    ("A:\n  value: {a: 1}\n  flags: -a\n  descr: d\n", [""]),
    ("A b:\n  value: 1\n  flags: -a\n  descr: d\n", ["-a"]),
    ("3:\n  value: 1\n  flags: -a\n  descr: d\n", ["-a x", "-a"]),
    ("A:\n  value: 1\n  flags: -a\n  descr: d\n  other: 3\n", ["\"\" - -- -a"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: 2\n  descr: d\n", ["-a 1 -- 2"]),
    ("A:\n  value: 1\n  flags: -a\n  nargs: +\n  descr: d\n", ["-a -- 2"]),
    ("A:\n  value: 1\n  flags: -a=b\n  descr: d\n", ["-a=b x -a=b=c"]),
    ("A-b_c:\n  value: 1\n  flags: -a\n  descr: d\n", ["-a"]),
    ("A:\n  value: yes\n  flags: -a\n  descr: d\n", ["FS_RECON_VERSION= | "]),
    ("A:\n  flags: -a\n  action: x\n", [""]),
    ("A:\n  flags: -a\n  nargs: 0\n", [""]),
    ("A:\n  flags: a\n", [""]),
    ("A:\n  flags: a\n  nargs: x\n  value: 1\n  descr: d\n", [""]),
    ("A:\n  flags: -a\n  nargs: x\n", [""]),
    ("A:\n  flags: -a\n  action: ''\n  value: 1\n  descr: d\n", [""]),
    ("A:\n  flags: [-a]\n  action: enable\n  nargs: 3\n  value: 1\n  descr: d\n", [""]),
    ("A:\n  flags: -fast\n  action: enable\n  value: 1\n  descr: d\nB:\n  flags: -a\n  value: 1\n  descr: d\n", ["-fast=ax=y", "-fast=a z"]),
    ("A:\n  flags: -fast\n  action: enable\n  value: 1\n  descr: d\n", ["-fast="]),
    ("A:\n  flags: --fast\n  action: enable\n  value: 1\n  descr: d\n", ["--fast="]),
    ("A:\n  flags: -a\n  value: 1\n  nargs: '*'\n  descr: d\nB:\n  flags: -b\n  nargs: '?'\n  value: 1\n  descr: d\nC:\n  flags: -c\n  nargs: '...'\n  value: 1\n  descr: d\nD:\n  flags: -d\n  value: 1\n  descr: d\n", ["-d"]),
    ("A:\n  flags: -a\n  value: 1\n  nargs: '*'\n  descr: d\nB:\n  flags: -b\n  nargs: '?'\n  value: 1\n  descr: d\n", ["-a=1 -b=2"]),
    ("A:\n  flags: -a\n  value: 1\n  descr: d\nBBBBBBBBBBBBBBBBBBBBBB:\n  flags: -bbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  value: 1\n  descr: d\n", ["COLUMNS=20 | -a", "COLUMNS=x | -a"]),
    ("A:\n  flags: -a\n  value: 1\n  nargs: 1\n  descr: d\n", ["-a=x"]),
    ("A:\n  flags: -a\n  value: 1\n  descr: d\n", ["=in.yaml in.yaml in.yaml -a=x q"]),
    ("A:\n  value: -.5\n  flags: -a\n  descr: 01:30\nB:\n  value: [190:20:30, 2001-12-14 21:59:43 -5, 1.0e3, +.INF, -0, 1.0e-3, 1e-3]\n  flags: -b\n  descr: d\n", [""]),
    ("A:\n  value: [[2001-12-14 21:59:43 -5, 2001-12-14, 2001-12-14 1:02:03.5 Z, 2001-12-14t1:02:03+5:30, 2001-12-14 01:02:00]]\n  flags: -a\n  descr: d\n", [""]),
    ("A:\n  value: a\tb\n  flags: -a\n  descr: d\n", [""]),
    ("A:\n  value: [a?b, c]\n  flags: -a\n  descr: d\n", [""]),
    ("A:\n  value: \"a\\qb\"\n", [""]),
    ("A:\n  value: \"a\\xqb\"\n", [""]),
    ("A:\n  value: a\n  - b\n", [""]),
    ("A:\n  - b\n  x: 1\n", [""]),
    ("A:\n  value: - b\n", [""]),
    ("A:\n  value: \"x\" y\n", [""]),
    ("A:\n  value: [a \"b\"]\n", [""]),
    ("A:\n  value: one\n    two: 3\n", [""]),
    ("A:\n  value: ]\n", [""]),
    ("A:\n  value: \x07\n", [""]),
    ("A:\n  value: ,x\n", [""]),
    ("[a]: 1\n", [""]),
    ("A:\n  value: 1\n  x\n  y: 2\n", [""]),
    ("A:\r\n  value: 1\r\n  flags: -a\r\n  descr: two  words \r\n", [""]),
]  # fmt: skip

#: Tables, and the arguments that `csvprint` gets for each (`@`: the table's name).
TABLES: list[tuple[str | bytes, list[str]]] = [
    ("a,b\n1,2\n", ["--csv --f b", "--csv @ extra --f b", "--s sub", "--csv none --s sub", "--csv none", "--f b", "--tsv", "--f a --f b --csv @", "--f a b --csv @ --help", "--help", "--version", "--csv @ --csv none --f b", "--csv @ --f b --csv", "--csv \"\" --f a", "--csv @ --f b --tsv x", "--csv @ --f c --rid 1"]),
    ("RID,b\n1_0,x\n10,y\n-3,z\n 4,w\n", ["--csv @ --f b --s 1_0 \" 4 \" -3"]),
    ("RID,b\n1,x\n2,y\n", ["--csv @ --f b --s 1 --rid 2", "--csv @ --f b --rid 1 --s 2 --RID 7", "--csv @ --f b --s --rid 1", "--csv @ --f b --s \"\""]),
    ("RID,b,VISCODE,Label\n1,x,bl,p\n2,y,bl,q\n2,z,m,q\n", ["--csv @ --f b --rid 1 2 --viscode bl --label q"]),
    ("b,c\n1,x\n", ["--csv @ --f d --rid 1 --label x"]),
    ("b,RID,c\n1,2,3\n4\n5,2\n6,7\n", ["--csv @ --f c --rid 2"]),
    ("b,RID,c\n1,2,3\n6,7\n4\n5,2\n", ["--csv @ --f c --rid 2"]),
    ("a,b,c\n1,2\n1,2,3\n", ["--csv @ --f c b"]),
    ("a,b,c\n1\n1,2,3\n", ["--csv @ --f b c", "--csv @ --f c b"]),
    ("a,b,c\n1,,\n1,2,3\n", ["--csv @ --f c b"]),
    ("a,b,c\n1,\n1,2,3\n", ["--csv @ --f b c", "--csv @ --f a b c", "--csv @ --f a c b"]),
    ("a,b\n1,\"x\r\ny\"\r\n2,\"p\rq\"\r3,z", ["--csv @ --f b"]),
    ("a,b\n1,\"open\n2,z\n", ["--csv @ --f b"]),
    ("a,b\n1,\"x\"y\"z\n2,x\"y\n", ["--csv @ --f b"]),
    ("\n1,2\n", ["--csv @ --f a", "--csv @ --f \"\""]),
    ("a,,b\n1,2,3\n", ["--csv @ --f \"\""]),
    (b'a,b\n1,\xe9\n', ["--csv @ --f b"]),
    ("a,b\n1,é\n", ["--csv @ --f b"]),
    ("é,b\n1,é\n", ["--csv @ --f x"]),
    ("a,b\n1,\0\n", ["--csv @ --f b"]),
    ("a\tb\n1\t2,3\n", ["--csv @ --tsv --f b"]),
    ("a,--b\n1,2\n", ["--csv @ --f --b", "--csv @ --f a -- --b"]),
    ("RID,b\n1,x\n", ["--csv @ --f b --s 1.0", "--csv @ --f b --s 0x1", "--csv @ --f b --s 99999999999999999999999999"]),
    ("Label,b\nx,1\n", ["--csv @ --f b --l", "--csv @ --f b --l --f b"]),
    ("RID,b\n", ["--csv @ --f b"]),
    ("RID,b\n1,a b \n", ["--csv @ --f b RID"]),
    ("a;b\n1;2\n", ["--csv @ --f b"]),
    ("b,RID,c\n1,2,3\n6,7\n5,2,9\n", ["--csv @ --f c --rid 2"]),
    ("b,RID,Label,c\n1,2,3,4\n6,7\n5,2,3,9\n", ["--csv @ --f c --rid 2 --l 3"]),
    ("b,RID,Label,c\n1,2,3,4\n6\n5,2,3,9\n", ["--csv @ --f c --rid 2 --l 3"]),
    ("b,Label,RID,c\n1,3,2,4\n6,7\n5,3,2,9\n", ["--csv @ --f c --rid 2 --l 3"]),
    ("b,Label,VISCODE,c\n1,3,2,4\n6,7\n5,3,2,9\n", ["--csv @ --f c --v2 2 --l 3", "--csv @ --f c --viscode 2 --l 3"]),
    ("a,b,c\n,x\n1,2,3\n", ["--csv @ --f a c", "--csv @ --f c a"]),
    ("a,b,RID\n1,2,3\n", ["--csv @ --f c --rid 1", "--csv @ --f b z y"]),
    ("\ufeffa,b\n1,2\n", ["--csv @ --f z"]),
    ("a,b\n\"1\n\n2\",3\n\n", ["--csv @ --f a b"]),
]  # fmt: skip

#: Files of expert options.
OPTIONS: Files = {
    "a.opts": "# c\nmri_fill -a 1\n mri_fill -d 2 \nmris_smooth -n\n01 x\n1.0 y\n1e0 z\n+1 w\n0x1 h\n", "b.opts": 'mri_fill -b\nmri_fill\t-c "x y" # no\nmri_fill -c "x y"',
    "c.opts": "mris_smooth -n 3\r\nmris_smooth -m\r\n", "e.opts": "p a\\tb\nq \\x\n", "empty": "",
}  # fmt: skip
STEMS = ["", "a.mgz b.mgz", *(f"f.{e}" for e in ("mgh", "mgz", "nii", "nii.gz", "img", "bhdr", "annot", "m3z", "gii", "hdr", "MGZ", "gz", "lta", "label")), "lh.white", "here/there/f.mgz", "./f.mgz", "../f.mgz", "./here/f.mgz", "here//f.mgz", "here/f.mgz/", ".mgz", "f.mgz.nii.gz", "lh.thickness.fwhm10.mgh", "/f.mgz", "/f", ".nii.gz", "a/.mgz", "//f.mgz", "//", "/", "/a/f.mgz", ".//f.mgz", "././f.mgz", "a/./f.mgz", "f.mgz//", ".", "..", "..mgz", "/f.mgz/", "/f.mgh/x", r"'a\tb.mgz'", "/f.MGZ"]  # fmt: skip
GETXOPTS = ["", "mri_fill", "mri_fill a.opts", "mri_fill a.opts b.opts", "mri_fill a.opts none b.opts", "none a.opts", "mris_smooth a.opts", "mris_smooth a.opts c.opts", "mris_smooth c.opts", "1 a.opts", "01 a.opts", "mri_fill d a.opts", "p e.opts", "q e.opts", "'' a.opts", "--help", "--help x", "mri_fill empty", "MRI_FILL a.opts", "1x a.opts", "0x1 a.opts", "' 1' a.opts"]  # fmt: skip


def chosen() -> tuple[dict[str, list[str]], Files]:
    """Each script's lines, and the files they read."""
    files: Files = {**OPTIONS, "d/x": ""}
    lines: dict[str, list[str]] = {
        "fname2stem": list(STEMS),
        "fsr-getxopts": list(GETXOPTS),
        "csvprint": [""],
        "rca-config": ["", "ok.yaml", "ok.yaml o.yaml", "none o.yaml r.txt", "d o.yaml r.txt", "fs/etc/recon-config.yaml o.yaml r.txt -s bert -i a.nii -all -gca my.gca -decimate", "fs/etc/recon-config.yaml o.yaml r.txt -gca", "COLUMNS=120 fs/etc/recon-config.yaml o.yaml r.txt -gca"],
        "rca-config2csh": ["", "ok.yaml", "none", "d", "fs/etc/recon-config.yaml"],
    }  # fmt: skip
    files["ok.yaml"] = "A:\n  value: 1\n  flags: -a\n  descr: d\n"
    for k, text in enumerate(TEXTS):
        files[f"t{k}.yaml"] = text
        lines["rca-config2csh"].append(f"t{k}.yaml")
    for k, (text, asked) in enumerate(CONFIGS):
        files[f"c{k}.yaml"] = text
        lines["rca-config2csh"].append(f"c{k}.yaml")
        for args in asked:
            env, _, args = args.rpartition("| ")
            all_three = args.startswith("=")
            args = args.removeprefix("=").replace("in.yaml", f"c{k}.yaml")
            lines["rca-config"].append(f"{env} {args if all_three else f'c{k}.yaml o.yaml r.txt {args}'}")  # fmt: skip
    for k, (text, asked) in enumerate(TABLES):
        files[f"t{k}.csv"] = text
        lines["csvprint"] += [args.replace("@", f"t{k}.csv") for args in asked]
    files |= {"t.tsv": "a\tb\n1\t2,3\n", "t.txt": "a,b\n1,2\n", "t.TSV": "a,b\n1,2\n"}
    lines["csvprint"] += ["--csv t.tsv --f b", "--csv t.txt --tsv --f b", "--csv t.txt --f b", "--csv t.TSV --f b", "--csv d --f b"]  # fmt: skip
    return lines, files


LINES, FILES = chosen()

#: What a drawn file of parameters is made of.
WORDS = ("1", "-3", "007", "1.50", "1e3", "1.0e+3", ".5", "1:30", ".inf", "yes", "No", "~", "''", "'it is'", '"a\\tb"', "a b", "a#b", "[a, 1, 2.0, yes]", "[]", "2026-12-25", "0x1F", "say \"no\"", "it's", "{a: 1}", "x\n      y", "|\n      x\n       y", "", "-", "a: b", "[a, [b, 'c']]", ">\n      x\n      y\n\n      z")  # fmt: skip
BROKEN = tuple(":-#'\"[]{},&*!|>%@`? \n\t")
ARGUMENTS = ("x", "a b", "-5", "-1.5", "-1e3", "--", "-", "", "-q", "a.mgz", "-a=x", "-b=", "--fast=1", "-fast=a", "-c=2", "é")  # fmt: skip


def draw_config(rng: np.random.Generator) -> str:
    """A file of parameters; one in four has a character put in or taken away."""
    one = lambda *v: v[rng.integers(len(v))]  # noqa: E731
    flags = [str(f) for f in rng.permutation(["-a", "-b", "-c", "-fast", "--fast", "-no-x", "-5"])]
    text = one("", "# c\n", "---\n")
    for k in range(rng.integers(1, 5)):
        keys = [f"value: {one(*WORDS)}"]
        flag = flags.pop()
        keys.append(f"flags: {flag}" if rng.random() < 0.8 else f"flags: [{flag}]")
        if rng.random() < 0.6:
            keys.append(one("action: enable", "action: disable", "nargs: 1", "nargs: 2", "nargs: +", "nargs: '*'", "nargs: '?'", "nargs: 0", "action: x"))  # fmt: skip
        if rng.random() < 0.95:
            keys.append(f"descr: {one('d', 'a longer one', '3', WORDS[13])}")
        keys = [str(x) for x in rng.permutation(keys)]
        text += f"{one('A', 'B', 'Name', 'x y')}{k}:\n" + "".join(f"    {x}\n" for x in keys)
        text += one("", "\n", "# more\n")
    if rng.random() < 0.25:
        at = int(rng.integers(len(text)))
        text = text[:at] + one("", one(*BROKEN)) + text[at + int(rng.integers(2)) :]
    return text


def draw_table(rng: np.random.Generator) -> str:
    names = [str(n) for n in rng.permutation(["RID", "b", "VISCODE", "Label", "a c"])[: rng.integers(1, 6)]]  # fmt: skip
    value = lambda: str(rng.choice(["1", "2", "x", "", '"a,b"', '"q""r"', " 1", '"two\nlines"', "bl", '"', 'x"y']))  # noqa: E731  # fmt: skip
    rows = [[value() for _ in range(rng.integers(len(names) - 1, len(names) + 2))] for _ in range(rng.integers(0, 6))]  # fmt: skip
    end = str(rng.choice(["\n", "\r\n"]))
    return end.join(",".join(row) for row in [names, *rows]) + str(rng.choice(["", end]))


def draw_script(rng: np.random.Generator, name: str) -> tuple[str, str, Files]:
    """A script, a line for it and the file that it reads, whose name begins with ``name``."""
    one = lambda *v: str(v[rng.integers(len(v))])  # noqa: E731
    match one("fname2stem", "csvprint", "csvprint", "rca-config", "rca-config", "rca-config", "rca-config2csh"):  # fmt: skip
        case "fname2stem":
            stem = "".join(one("a", "/", ".", "..", ".mgz", ".nii.gz", ".nii", ".gz", "x/") for _ in range(rng.integers(1, 6)))  # fmt: skip
            return "fname2stem", stem, {}
        case "csvprint":
            words = [f"--csv {name}.csv", f"--f {' '.join(shlex.quote(one('b', 'RID', 'a c', 'Label', 'none')) for _ in range(rng.integers(1, 3)))}"]  # fmt: skip
            words += [one("--rid 1 2", "--s 01 2", "--viscode bl", "--l x 1", "--RID", "--label ''") for _ in range(rng.integers(0, 3))]  # fmt: skip
            return "csvprint", " ".join(str(w) for w in rng.permutation(words)), {f"{name}.csv": draw_table(rng)}  # fmt: skip
        case "rca-config":
            args = [one("-a", "-b", "-c", "-fast", "--fast", "-no-x", *ARGUMENTS) for _ in range(rng.integers(0, 6))]  # fmt: skip
            return "rca-config", f"{name}.yaml o.yaml r.txt {shlex.join(args)}", {f"{name}.yaml": draw_config(rng)}  # fmt: skip
        case script:
            return script, f"{name}.yaml", {f"{name}.yaml": draw_config(rng)}


def hide(text: str) -> str:
    return TRACEBACK.sub("", mask(text))


def hide_faults(text: str) -> str:
    """For drawn files, one in four of them broken: that Python's YAML reader finds a fault, not its words. (The words are compared on the chosen files;
    of a broken file with two faults or more larmorx's reader may name another one first, in about one of fifty.)"""
    return re.sub(r"(?s)^yaml\.\w+\.\w+Error: .*", "a fault of YAML\n", hide(text))


def filled(where: Path, files: Files) -> None:
    for name, text in files.items():
        at = where / name
        at.parent.mkdir(parents=True, exist_ok=True)
        at.write_bytes(text if isinstance(text, bytes) else text.encode())


def opened(files: Files) -> contextlib.AbstractContextManager[Kept]:
    return subject(lambda where: filled(where, files), hide=hide)


def compare_all(script: str, lines: list[str], files: Files, checks: CheckList) -> None:
    words = hide if files is FILES else hide_faults
    how: Counter[str] = Counter()
    with opened(files) as at:
        lines = [f"FREESURFER_HOME={at.where}/fs {x}".replace(HERE, str(at.where)) if "FREESURFER_HOME" not in x else x for x in lines]  # fmt: skip
        wrong = compare_lines(script, lines, at, how, mask=words)
    checks(f"{script}: {len(lines)} lines", not wrong, metric="count", value=len(wrong), threshold=0, detail="; ".join(wrong[:5])[:2000])  # fmt: skip
    counts = ", ".join(f"{k} {v}" for k, v in sorted(how.items()) if k)
    checks(f"{script}: how they compare", True, metric="lines", value=how["the same"], threshold="reported", detail=counts)  # fmt: skip


def without_folder(script: str, checks: CheckList) -> None:
    """FreeSurfer's own Python is started from its folder: where that is not there `reproduce` gives FreeSurfer's end, and larmorx, which needs neither,
    gives by default what it gives with it (FS-2023)."""
    line = "ok.yaml o.yaml r.txt -a x" if script == "rca-config" else "ok.yaml"
    with opened(FILES) as at:
        whole = run(script, f"FREESURFER_HOME=fs {line}", at, hide).default
        r = run(script, f"FREESURFER_HOME=nowhere {line}", at, hide)
    checks("no folder of FreeSurfer's: reproduce", r.reproduce == r.theirs, detail=first_difference(r.reproduce, r.theirs))  # fmt: skip
    checks("no folder of FreeSurfer's: the default", r.default == whole and whole[0][0] == 0, detail=first_difference(r.default, whole))  # fmt: skip


def cases(tier: str) -> list[Case]:
    if available():
        return []
    out = [Case(k, "lines", f"every option, message and rule of {k}", ("lines", k)) for k in LINES]
    n, seed = (40, 1) if tier == "smoke" else (600, 2)
    return [*out, Case(f"random-{tier}", "random", f"{n} lines drawn, each with a file made for it", ("random", (n, seed)))]  # fmt: skip


def run_case(case: Case, checks: CheckList) -> None:
    if why := available():
        raise Outcome(SKIPPED, why)
    kind, what = case.payload
    if kind == "lines":
        compare_all(what, LINES[what], FILES, checks)
        if what in ("rca-config", "rca-config2csh"):
            without_folder(what, checks)
        return
    n, seed = what
    rng = np.random.default_rng(seed)
    drawn = [draw_script(rng, f"r{k}") for k in range(n)]
    files = {k: v for _, _, made in drawn for k, v in made.items()}
    for script in LINES:
        if lines := [line for s, line, _ in drawn if s == script]:
            compare_all(script, lines, files, checks)


def highlights(results: list[CaseResult]) -> list[str]:
    del results
    n = sum(len(v) for v in LINES.values())
    return [
        f"**Compared:** {n} chosen lines (every option and message; {len(TEXTS) + len(CONFIGS)} files of parameters, right and wrong, {len(TABLES)} tables, recon-all's own parameters) and drawn ones, each with a "
        "file made for it: the exit status, both streams, every file; of an error of Python's own its words, not the lines before them, which quote the script. "
        "In drawn files of parameters that are broken only that both readers find a fault is compared, not which one they name."
    ]


def suite() -> Suite:
    return Suite(
        name=SUITE,
        title="FreeSurfer fname2stem, fsr-getxopts, csvprint, rca-config and rca-config2csh: the clean rooms",
        tool="larmorx freesurfer fname2stem, fsr-getxopts, csvprint, rca-config, rca-config2csh (the clean rooms, crates/larmorx-fs-scripts)",
        reference="FreeSurfer 8.2.0's scripts, run beside larmorx in a folder made for the case",
        thresholds=[
            ("exit status, standard output, standard error, the files written", "identical with `reproduce`"),
            ("the default", "identical, or the defect named"),
        ],
        cases=cases,
        run_case=run_case,
        notes="The clean rooms were written from `specs/freesurfer-small-scripts.md`, `specs/fsr-getxopts.md`, the open probe's calls and runs of FreeSurfer's scripts, which were never opened.",
        highlights=highlights,
    )  # fmt: skip
