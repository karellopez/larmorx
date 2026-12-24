# SPDX-License-Identifier: Apache-2.0
"""The completeness table of FreeSurfer's programs (``validation/investigations/completeness/freesurfer.py``): every program
has its line, and the option readers read what they say (made-up parsers: FreeSurfer's source is not here)."""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "validation/investigations/completeness"))
sys.path.insert(0, str(Path(__file__).resolve().parent))

import freesurfer_calls as calls  # noqa: E402
import freesurfer_options as options  # noqa: E402
import freesurfer_runs as runs  # noqa: E402
from test_oracle_cache import larmorx_freesurfer_programs  # noqa: E402

DASHES = """
int parse(int argc, char **argv) {
  while (nargc > 0) {
    option = pargv[0];
    if (!strcasecmp(option, "--help")) print_help();
    /* else if (!strcasecmp(option, "--gone")) gone = 1; */
#if 0
    else if (!strcasecmp(option, "--off")) off = 1;
#endif
    else if (!strcasecmp(option, "--fwhm") || !strcasecmp(option, "--w")) {
      if (nargc < 1) CMDargNErr(option,1);
      sscanf(pargv[0], "%lf", &fwhm);
      nargsused = 1;
    }
    else if (!strcasecmp(option, "--sign")) {
      sign = pargv[0];
      nargsused = 1;
      if (strcmp(sign, "abs") && strcmp(sign, "pos")) exit(1);
    }
    else if (istringnmatch(option, "--interp", 8)) { how = pargv[0]; nargsused = 1; }
  }
}
"""

LETTERS = """
static int get_option(int argc, char *argv[]) {
  char *option = argv[1] + 1;
  if (!stricmp(option, "debug_voxel")) {
    Gx = atoi(argv[2]); Gy = atoi(argv[3]); Gz = atoi(argv[4]);
    nargs = 3;
  }
  else switch (toupper(*option)) {
    case 'N':
      niter = atoi(argv[2]);
      nargs = 1;
      break;
    case '?':
    case 'U':
      usage();
      break;
  }
}
"""

SHELL = """
    case "--s":
    case "--subject":
      if($#argv < 1) goto arg1err;
      set subject = $argv[1]; shift;
      breaksw
    case "--lh-only":
      set hemi = lh
      breaksw
"""


def read(tmp_path: Path, name: str, text: str) -> dict[tuple[str, ...], tuple[str, ...]]:
    p = tmp_path / name
    p.write_text(text, encoding="utf-8")
    return {o.names: o.takes for o in options.options_of(p)}


def test_every_program_has_a_line():
    """A program larmorx-freesurfer registers is in the table (``freesurfer_calls.ORDER``: add it there and run the script)."""
    missing = sorted(set(larmorx_freesurfer_programs()) - set(calls.ORDER))
    assert not missing, (
        f"add to ORDER in validation/investigations/completeness/freesurfer_calls.py: {missing}"
    )
    page = (ROOT / "docs/completeness/freesurfer.md").read_text(encoding="utf-8")
    assert not [p for p in calls.ORDER if f"| [{p}](" not in page]


def test_options_with_two_dashes(tmp_path):
    got = read(tmp_path, "a.cpp", DASHES)
    assert got == {
        ("--help",): (),
        ("--fwhm", "--w"): ("float",),
        ("--sign",): ("word",),
        ("--interp",): ("word",),
    }
    found = options.words_of(tmp_path / "a.cpp", options.options_of(tmp_path / "a.cpp"))
    assert [(o.names[0], w) for o, w, _ in found] == [("--sign", "abs"), ("--sign", "pos")]


def test_options_after_one_dash_and_letters(tmp_path):
    got = read(tmp_path, "b.cpp", LETTERS)
    assert got == {("-debug_voxel",): ("int", "int", "int"), ("-n",): ("int",), ("-?", "-u"): ()}


def test_options_of_a_shell_script(tmp_path):
    assert read(tmp_path, "c", SHELL) == {("--s", "--subject"): ("word",), ("--lh-only",): ()}


def test_a_call_with_one_more_option(tmp_path):
    (tmp_path / "v.mgz").write_bytes(b"")
    e = runs.Edit(more=("-mask", "@vol@", "+t.txt"))
    assert e.of(["v.mgz", "o.mgz"], tmp_path, {"t.txt": "1\n"}) == [
        "-mask",
        "v.mgz",
        "./t.txt",
        "v.mgz",
        "o.mgz",
    ]
    assert (tmp_path / "t.txt").read_text(encoding="utf-8") == "1\n"
    assert runs.Edit("--w", "--fwhm").of(["--w", "3"]) == ["--fwhm", "3"]


def test_a_difference_is_seen(tmp_path):
    a, b = tmp_path / "a.txt", tmp_path / "b.txt"
    a.write_text("mean 1.5\n", encoding="utf-8")
    b.write_text("mean 1.6\n", encoding="utf-8")
    fs = runs.Side(0, "done in 3.2 seconds\n", "", {"o.txt": a})
    assert runs.compared(fs, runs.Side(0, "done in 9.1 seconds\n", "", {"o.txt": a})) == ([], [])
    assert runs.compared(fs, runs.Side(0, "done in 9.1 seconds\n", "", {"o.txt": b}))[0]
    assert runs.compared(fs, runs.Side(0, "finished\n", "", {"o.txt": a}))[1]
    assert (
        runs.compared(fs, runs.Side(1, "done in 9.1 seconds\n", "", {}))[0][0]
        == "exit 0, larmorx 1"
    )
