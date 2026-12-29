# The classic stream's small programs (FreeSurfer 8.2.0): behaviour spec

`talairach_afd` (queue item 3.6-11), `mri_matrix_multiply` (3.6-12), `fs_temp_dir` (3.6-13),
`avi2talxfm` (3.6-20), `extract_talairach_avi_QA.awk` (3.6-21). Status: complete (track G relay 2,
2026-12-22). Written by the replicas' author as the spec writer: behaviour, conventions and messages,
for the clean room, which works from this file, `specs/freesurfer-core.md` (version options, matrices,
histograms, the help's rendering, temporary folders), `specs/freesurfer-volume.md` (reading transforms)
and black-box runs. `%s`, `%d`, `%.4f`, `%f`, `%e` are C's formats; standard output unless said
otherwise. Which text holds which of recon-all's small programs: `specs/freesurfer-small-scripts.md` §0.

## 1. `talairach_afd`

`talairach_afd (-xfm <file> | -subj <subject>) [-T <threshold>] [-afd <folder>] [-V]`: whether a
Talairach transform is an outlier of a training set.

1. The version options first (status 0 when alone). The options are read while the next argument starts
   with `-`, their names without case: `-subj`, `-xfm`, `-afd` (a text), `-T` or `-threshold` (a number as
   `atof` reads it, a `float`; 0.01 without it); `--help`, `--usage`: the help, status 1; `-version`: the
   library's version, status 1; any other name beginning with `T`, `?`, `H` or `U`: the help, status 0;
   with `V`: the listing of step 6; else `unknown option <arg>` on standard error, status 1. A text
   missing at the end of the line: the help, status 1. FS-1673: a missing `-T` number.
2. Neither a subject nor a file: `ERROR: a subject name or .xfm filename must be provided!`, the help,
   status 1. The transform is `-xfm`'s file, else `<subject>/mri/transforms/talairach.xfm`; the name
   printed later is the subject's last path part (without a last `/`) when a subject is given, else the file's as it was given, its folder too.
3. The training files are in `-afd`'s folder or `$FREESURFER_HOME/fsafd` (unset: `ERROR:
   FREESURFER_HOME not defined!` and `INFO: optionally use the -afd <afd directory> flag`, status 1).
   FS-1674: long names. Each is words between white space; a word `#` starts a header: the rest of its
   line is left out.
   - `TalairachingMean.adf`: nine numbers m (`ERROR: talairach_afd::ReadMeanVect(): could not open
     <file>`, `... 9 components could not be loaded`, status 1).
   - `TalairachingCovariance.adf`: 81 numbers, the rows of S (`ReadCovMAt()`, `9x9 components`).
   - `TalairachingProbas.adf`: the first header line that sorts after ` nrows` (byte order, the text after
     the `#`) gives the count as its second word; that many numbers (`LoadProbas()`, `<count> components
     could not be loaded`).
   FS-1680: more numbers than expected (of the probabilities a few more, up to what the C library's block holds, 24 bytes and then by 16, give the message of a wrong count; beyond, the abort).
4. The probabilities' histogram: 21 bins over 0 to 1 (`specs/freesurfer-core.md`), each count divided by
   the number of probabilities (`float`). A value's bin, here and in 5, is the one whose middle is nearest.
5. The transform is read as a linear transform array of any format; its matrix's first three rows and
   columns, row by row, are t. A file that cannot be opened: `ERROR: talairach_afd::Load_xfm(): could
   not open <file>`, status 1, after `$SUBJECTS_DIR/<file>` was tried (found there, later messages name that; the file is read first and looked for afterwards, so `identity.nofile` without such a file ends here too) (without that variable and with a
   subject, also `SUBJECTS_DIR is not defined!`); one that is not a transform: `... could not parse
   <file>`, status 1. FS-1672.
   p = (2 pi)^(-9/2) exp(-d/2) / sqrt(det S), d = (t - m) S⁻¹ (t - m)ᵀ: the products, the determinant,
   its root, the exponential in `float`, the constant in `double`, the product rounded to `float`.
   pval: with b the histogram's bin of p, the sum over i = 1..b of (h_i + h_(i-1)) / 2 (`float`).
6. pval below the threshold: `ERROR: talairach_afd: Talairach Transform: <name> ***FAILED*** (p=<%.4f>,
   pval=<%.4f> < threshold=<%.4f>)`, status 1; else `talairach_afd: Talairach Transform: <name> OK
   (p=.., pval=.. >= threshold=..)`, status 0. `-V` then lists: `\nFREESURFER_HOME = <..>\n` (when it was
   used), `\nfsafdDir = <..>\n`, `\nmu:\n`, m, `\n\n`, `sigma:\n`, S by rows, `\n`, `xfm:\n`, t, `\n\n`, `proba =
   <%.4f>\n\n`; each number `%.4f` and two spaces, with a space before it when it is not negative.

## 2. `mri_matrix_multiply`

`mri_matrix_multiply [-v] [-fsl] [-bin] [-s <subject>] (-im <file> | -iim <file>)... -om <file>...`:
the product of the input matrices in the order given (`-iim`: inverted), written to each output.

1. No argument: the usage on standard error, status 1. An unknown word: `mri_matrix_multiply: unknown
   option <word>` on standard error, and the program goes on. No input, no output: `...: no input files
   specified`, `...: no output files specified`, the usage, status 1 (`-im` as the last word and no output named: the second). FS-1677: a file missing at the end.
2. An input's format, by its name's last four characters unless `-fsl`: `.dat` or `.reg`: a subject word,
   three numbers (in-plane and slice resolution, brightness), sixteen numbers, kept for a written `.dat`;
   `.xfm`: the twelve numbers after the line that starts with `Linear_Transform` (`...: premature EOF in
   file <file>`, status 1 without one; FS-1675: the fourth row, what the matrix before left there; after an `-iim` that is the fourth row of that one's inverse); with `-fsl` sixteen numbers; any other
   name a MATLAB file (`...: unknown input matrix file type for file <file>`, status 1). A number a file
   lacks: FS-1678, and so is a MATLAB matrix that is not 4 x 4: a smaller one is laid over the matrix before, one larger in any direction is passed over and the matrix before counts again. A file that cannot be opened: `...: error opening file <file>`. After any of these
   messages `...: exiting...`. FS-1676: an inverse that does not exist.
   `-v`, all on standard output: `reading transform from .dat file <file>` (for a `.reg` too; `.xfm`; `reading matrix from fsl file <file>`), `inverting
   matrix`, for a MATLAB file `---------- <file> ------------` and the matrix (`MatrixPrint`); when writing `writing transform to .dat file <file>` (`.xfm`, `fsl`).
3. The product in `float` (`MatrixMultiply`), starting from the identity. `-bin`: each element of the first
   three rows and columns becomes 1 above 0.5, -1 below -0.5, else 0.
4. Outputs: `.dat`: the subject (`-s`, else the last registration's), the three numbers (`%f`), four rows
   of four `%f`, `round`; without a registration among the inputs `...: extra parameters for .dat file
   <file> undefined` and `...: (not writing this file)` (an empty file stays). `.xfm`: `MNI Transform
   File`, `% Generated by mri_matrix_multiply`, an empty line, `Transform_Type = Linear;`,
   `Linear_Transform =`, three rows of `   %e %e %e %e`, `;` after the last. `-fsl`: four rows of `%f`. Any
   other name: `...: unknown output matrix file type for file <file>`. The status is 0 whatever could be
   written.

## 3. `fs_temp_dir`

`fs_temp_dir [-b|--base <dir>] [--scratch]`: a new empty folder `<base>/tmp.` and six random letters or
digits, its name printed. The base: `--base`'s; else `$FS_TMPDIR`; else with `--scratch` `/scratch`; else
the library's choice (`specs/freesurfer-core.md` §18, whose order holds for the first two too: the
variables in turn, the first that names a folder that can be written). Not made: the library's message, status 1.
**FS-2203**: a `--base` that does not exist, cannot be written or is a file is passed over and nothing says so: the
folder is made in the next variable's place, else in `/tmp`, status 0. larmorx, as for `fs_temp_file` (FS-1171, `specs/fs_temp_file.md` §3):
`Can not write to temporary directory <base>`, status 1. `--help`, wrong options:
`specs/freesurfer-core.md`'s argument parser.

## 4. `avi2talxfm`

`avi2talxfm <input volume> <target volume> <vox2vox file> <output>`; another number of arguments:
`av2talxfm InVol Targ Vox2Vox XFMOut`, status 1. In a temporary folder (§3 without options): the two
volumes' voxel-to-RAS matrices (`mri_info --vox2ras`), the vox2vox file without its lines holding a `#`;
output = target x inverse(vox2vox) x inverse(input) (`mri_matrix_multiply -fsl`, §2: numbers written with
six decimals between the steps; its failure: status 1, the folder left). The target's matrix is asked for before the input's. The names are read again as shell words (FS-1277: a blank before a name with a dot: `set: Variable name must contain alphanumeric characters.`, status 0). An output that cannot be made: `<name>: No such file or directory.`, status 1; a folder: `rm: cannot remove '<name>': Is a directory`, `<name>: Is a directory.`
With `reproduce`, a vox2vox matrix without an inverse: `mri_matrix_multiply: couldn't invert matrix from file (null)`, `head: cannot open '<temporary folder>/X.fsl' for reading: No such file or directory`, the head of the file alone, `avi2talxfm done`, status 0 (FS-1676). The output (removed first):
`MNI Transform File`, `% avi2talxfm`, an empty line, `Transform_Type = Linear;`, `Linear_Transform = ` (a
blank at its end), the product's first three rows as `mri_matrix_multiply` writes them, `;` after the third.
The folder removed; `avi2talxfm done`.

## 5. `extract_talairach_avi_QA.awk`

`awk -f extract_talairach_avi_QA.awk <log>...`: over the lines of the files (words between blanks), with a
counter g and a position k, both 0: a line of six words while g > 0: its words to the numbers p at k, k+1,
...; g one more, 0 when it is **exactly** 3 (a title inside an answer takes it past 3, and every line of six words counts from there on); then a line holding `eta,q`: its second word to p at k; then a line
holding `second partial in parameter space`: g one more, k = 0. At the end p_0 to p_11 as `%5.0f`, p_12 as
`%10.5f`, a new line, `TalAviQA: ` and p_12 as `%10.5f` (what was never set: 0). A word is read as C's `strtod` reads it (`0x10`, `inf`, `nan`: the system's awk). A file that cannot be opened: `awk: cannot open <file> (<reason>)` on standard error, status 2, nothing printed. FS-1679.

## 6. The defects (`larmorx_core::defects`)

FS-1672 to FS-1674 and FS-1680 (`talairach_afd`), FS-1675 to FS-1678 (`mri_matrix_multiply`, and
`avi2talxfm` through it), FS-1679 (the awk script), FS-2203 (`fs_temp_dir`). Each with its `reproduce` switch as `defects.rs` says.

## 7. Validation plan (for the clean room)

Black-box runs of the official programs on: the six recorded heads' `talairach.xfm` with recon-all's
threshold 0.005 (observed: all pass), a transform far from the
set, the training files changed by a number; matrix files of each format with known products; the recorded
vox2vox files with `orig_nu.mgz` and `mni305.cor.mgz` (observed: the recorded `talairach.auto.xfm`);
the recorded `talairach_avi.log` files in the C locale.
