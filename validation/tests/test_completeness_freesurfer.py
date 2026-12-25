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
import freesurfer_head as heads  # noqa: E402
import freesurfer_helps as helps  # noqa: E402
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
    case "--threads"
    case "--nthreads"
      if($#argv < 1) goto arg1err;
      set threads = $argv[1]; shift;
      breaksw
"""

MADE = """
  std::string sw = "white";
  std::string ssurf = "surf_";
  nargs = handleVersionOption(argc, argv, "made");
  interface.AddOptionString
  ( (ssurf+sw).c_str(), &root, "the white");
  interface.AddOptionString( (ssurf+"pial").c_str(), &pial, "the pial");
  interface.AddOptionBool( "parallel", &parallel, "at once");
"""

HELP = """
USAGE: made [options]
  --mov <vol> : the volume
  --fwhm f, -w f   smoothing
      a longer line that names --nothing
  --no-log
--reg register.dat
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
    assert read(tmp_path, "c", SHELL) == {("--s", "--subject"): ("word",), ("--lh-only",): (),
                                                ("--threads", "--nthreads"): ("word",)}  # fmt: skip


def test_names_put_together_and_the_shared_ones(tmp_path):
    """A name made of strings, and the options every C program reads before its own."""
    assert read(tmp_path, "d.cpp", MADE) == {
        ("--version", "-version"): (),
        ("--all-info", "-all-info"): (),
        ("--surf_white",): ("word",),
        ("--surf_pial",): ("word",),
        ("--parallel",): (),
    }


def test_the_options_of_a_help():
    got = {x.name: x.after for x in helps.named([HELP])}
    assert got == {
        "--mov": ("<vol>",),
        "--fwhm": ("f",),
        "--no-log": (),
        "--reg": ("register.dat",),
    }
    assert helps.UNKNOWN.search("ERROR: Option --repluse unknown")


def test_what_is_a_whole_heads(tmp_path):
    """A volume of millions of voxels, by its header: whatever it weighs compressed."""
    import nibabel as nb
    import numpy as np

    for n, whole in ((256, True), (48, False)):
        for suffix in (".mgz", ".nii.gz"):
            p = tmp_path / f"v{n}{suffix}"
            x = np.zeros((n, n, n), np.uint8)
            kind = nb.MGHImage if suffix == ".mgz" else nb.Nifti1Image
            nb.save(kind(x, np.eye(4)), p)
            assert runs.of_a_head(p, suffix) is whole
    (tmp_path / "t.txt").write_bytes(b"x" * 10_000_000)
    assert not runs.of_a_head(tmp_path / "t.txt", ".txt")


def test_a_heads_file_for_a_small_one(tmp_path):
    """By its name where the head has it, else by its kind; a table stays."""
    head = tmp_path / heads.HEAD
    for f in ("surf/lh.white", "surf/lh.pial", "surf/rh.thickness", "label/lh.cortex.label", "mri/aseg.mgz"):  # fmt: skip
        (head / f).parent.mkdir(parents=True, exist_ok=True)
        (head / f).write_bytes(b"")
    h = heads.Head(tmp_path, tmp_path / "made")

    def of(name: str, data: bytes) -> str | None:
        small = tmp_path / name
        small.write_bytes(data)
        got = h.of(small)
        return got and got.relative_to(head).as_posix()

    assert of("aseg.mgz", b"") == "mri/aseg.mgz"
    assert of("lh.my.pial", b"\xff\xff\xfe.") == "surf/lh.pial"
    assert of("lh.cube", b"\xff\xff\xfe.") == "surf/lh.white"
    assert of("rh.curvature", b"\xff\xff\xff.") == "surf/rh.thickness"
    assert of("part.label", b"#!ascii") == "label/lh.cortex.label"
    assert of("table.txt", b"1 2") is None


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


def test_a_debugging_word_is_left_out_of_a_call():
    e = runs.Edit("--debug")
    assert e.of(["--mov", "a.mgh", "--debug", "--o", "o.mgh"]) == ["--mov", "a.mgh", "--o", "o.mgh"]


def test_texts_are_compared_as_far_as_decided():
    def same(program: str, a: str, b: str) -> bool:
        return runs._masked(a, (), program) == runs._masked(b, (), program)

    # mri_robust_register: the last two of 13 decimals (hypot, a decision); every other program: all of them
    a, b = "0.5 210.6943714626283", "0.5 210.6943714626285"
    assert same("mri_robust_register", a, b)
    assert not same("mri_robust_register", a, "0.5 210.6943714636283")
    assert not same("mri_coreg", a, b)
    # label-cortex: two programs write one pipe
    a, b = "Packing\nSaving result to 'o.mgh'\n", "Saving result to 'o.mgh'\nPacking\n"
    assert same("label-cortex", a, b)
    assert not same("mris_calc", a, b)
