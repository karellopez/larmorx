# Provenance: larmorx-nc-tkregister2

**A modified version of one FreeSurfer program, translated from its source.** This crate is a
step-by-step Rust translation of FreeSurfer 8.2.0's `tkregister2_cmdl` (`tkregister2/tkregister2.cpp`,
tag v8.2.0, pinned in `upstream.tsv`), written to give the official program's output bit for bit
(`--upstream-defects reproduce`), with its defects corrected by default. Queue items 3.5-26 and
3.5-27 (track C, relay 80, 2026-12-23).

## Licence

`tkregister2.cpp` says: "Copyright (C) 2002-2011, CorTechs Labs, Inc. (La Jolla, CA) and The General
Hospital Corporation (Boston, MA). Terms and conditions for use, reproduction, distribution and
contribution are found in the 'FreeSurfer/CorTechs Software License Agreement' contained in the file
'license.cortechs.txt' found in the FreeSurfer distribution". That text is `LICENSE` here, byte for
byte (`tests/notices.rs`); every file carries `SPDX-License-Identifier:
LicenseRef-FreeSurfer-CorTechs`. Its paragraphs 2(b) to 2(f) and what this crate does about them:

| Paragraph | Here |
|---|---|
| 2(b) the notices, the acknowledgment and the six paragraphs on every copy, source and executable, and in the user documentation | `LICENSE`, `NOTICE`; the program prints the notice and the acknowledgment in `--help` and the whole agreement with `--license`; `crates-nc/README.md` |
| 2(c) modified versions marked | "a modified version" in every file, in `NOTICE` and in `--help` |
| 2(d), 2(e) non-commercial internal research and education by not-for-profit entities; no research sponsored by a commercial entity | said in `NOTICE`, `--help`, `crates-nc/README.md`; the reason the program is not in `larmorx-freesurfer` |
| 2(f) the source of modifications available | this repository; in the `larmorx-nc` package with the other crates' sources |

**A program of its own** (the user, 2026-11-12; `docs/freesurfer/third-party.md`, P-11): it links the
FreeSurfer library crates of `crates-freesurfer/` (the FreeSurfer Software License, which allows added
terms on modifications; its texts and notices are in `LICENSES/`), as the official program links
`libutils`, and larmorx-core and its Apache-2.0 companions. It links **no FSL code** and no other crate
of this workspace, and the program `larmorx-nc` links none of it (`tests/notices.rs` reads both graphs
from `Cargo.lock`). Nothing of `tkregister2.cpp` is anywhere else in the repository.

## What is translated

| `tkregister2.cpp` lines | Functions | Rust |
|---|---|---|
| 253-453 | the file's variables the program reaches | `src/options.rs` (`Options`), `src/register.rs` (`State`) |
| 1116-1701, 2206-2333 | `parse_commandline` (FS-1770, FS-1778, FS-1780, FS-1781, FS-1782, FS-1784, FS-1787), `usage_exit`, `print_version`, `argnerr`, `check_options`, `dump_options`, `singledash`, `isflag`, `stringmatch`, `nth_is_arg`, `checkfmt` | `src/options.rs` |
| 1630-1701, 1705-2203 | `print_usage`'s and `print_help`'s texts (their `printf` literals, unescaped; the `NO_GUI` build's) | `src/usage.txt`, `src/help.txt` |
| 456-909, 4978-4993 | `Register` up to `write_reg` and `exit(0)`, `main` (FS-1771, FS-1773, FS-1774, FS-1775, FS-1779, FS-1782, FS-1785) | `src/register.rs` |
| 3654-3721, 5286-5368, 5388-5392 | `read_reg`, `read_fslreg`, `MRIisConformant`, `Load4x4`, `istringnmatch` | `src/register.rs`, `src/options.rs` |
| 3725-3961 | `write_reg`, `write_fslreg`, `write_freeviewreg`, `write_xfmreg`, `write_lta`, `make_backup` (FS-1772, FS-1776, FS-1777, FS-1783, FS-1786, FS-1788, FS-1789) | `src/write.rs` |

**Not translated:** the window (everything under `HAVE_TCL_TK_GL`, which the official build leaves out)
and what only it uses: the lines after `exit(0)` in `Register`, the drawing, the editing of the
matrix, the image readers (`read_images`, `read_float_images`), `optimize`, `AllocBuffs` (the
window's buffers, allocated and never used).

Called in `crates-freesurfer/` (FreeSurfer's `libutils`, each file's origin in its crate's
`PROVENANCE.md`): the volumes' headers (`MRIreadHeader`, `mri_identify`), `registerio.cpp`,
`transform.cpp` (`TransformRead`, `LTAchangeType`, `LTAwrite`), `mri2.cpp`'s tkregister matrices
(`MRItkRegMtx`, `MRItkRegMtxFromVox2Vox`, `MRIfsl2TkReg`, `MRItkreg2FSL`, `MRItkReg2Native`,
`MRIfixTkReg`), `fio.cpp`, `colortab.cpp`, `mri_conform.cpp`'s template, `matrix.cpp`.

## Changes from the original

- The defects FS-1770 to FS-1789 (and the library's own) are corrected by default, each noted when it
  changes the result; `reproduce` gives FreeSurfer's (`docs/findings/freesurfer-tkregister2.md`).
- The existing registration file is copied by the program itself, never through a shell (FS-1783);
  `cp`'s messages for a copy that cannot be made are printed alike.
- The segmentation of `--seg`, `--aseg`, `--aparc+aseg`, `--wmparc` is read (its failures end the
  program) and its boundary, which nothing uses here, not computed; the 256^3 grid's voxels are not
  allocated.
- Each volume's header is read once; where FreeSurfer reads the file again, what its reader printed is printed again.
- With `reproduce` nothing is read from the shell's side: a name the shell would read otherwise is not
  kept, and no other command runs.
