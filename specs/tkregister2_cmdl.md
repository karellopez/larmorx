# `tkregister2_cmdl` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue items 3.5-26 and 3.5-27, track C relay 80, 2026-12-23): every option, message, exit
status, output and defect. Written by the replica's author as the spec writer: behaviour, conventions
and messages, for the clean room (`larmorx-fs-cortex`), which works from this file, the library modules'
specs it names (`specs/freesurfer-core.md`, `-io.md`, `-volume.md`) and black-box runs of the official program only.
The replica is under CorTechs' non-commercial terms (`crates-nc/larmorx-nc-tkregister2`), so commercial
users have the clean room only.

The program reads or computes the registration between a **target** volume (the anatomical one) and a
**movable** volume (the functional one), and writes it in several forms. The official build has no window:
it always computes, writes and ends (the option `--noedit` changes nothing), and it reads the volumes'
**headers only**. It runs on one thread. FreeSurfer installs it as `tkregister2_cmdl` and `tkregister2`.

Conventions: "standard output" unless said otherwise. An **error** is the library's error (`error: ` and
the text, a NUL byte and a new line on standard error; first `error: <strerror(errno)>` when `errno` is not 0).
A **matrix printed** is `specs/freesurfer-core.md`'s (each number `% 2.5f`, three spaces apart, `;` and
a new line after each row), after which standard output is flushed. `(null)` is what C prints for a
missing text. `%f` and `%lf` print six decimals.

## 1. The command line

1. The version options first (`specs/freesurfer-core.md`, "the version options"; FS-07), under the
   name `tkregister2`: `tkregister2 freesurfer 8.2.0`; `--all-info`'s line. Only such options: status 0. The words around them are read as they stand (`--version --mov v --s s2`: status 0, `s2` is not read again: **observed**).
2. No argument: the usage, status 1 (the text of the official program's `tkregister2_cmdl` without
   arguments, a black-box run; `USAGE: <the program's name> `).
3. `SUBJECTS_DIR` must be set: `ERROR: SUBJECTS_DIR undefined. Use setenv or -sd`, status 1; then
   `FREESURFER_HOME`: `ERROR: FREESURFER_HOME undefined. ` (with a blank at its end), status 1. Both come
   before any option is read (also before `--help`). FS-1770: by default `--sd` may take
   `SUBJECTS_DIR`'s place.
4. The options, one after another. The names of the first table count in any case, those of the second as
   written. An option without enough words after it: `ERROR: <option> flag needs <n> argument` (`arguments` for
   more than one) on standard error, status 255. An unknown word: `ERROR: Option <word> unknown` on
   standard error, and for a word of two characters or more with one dash first `       Did you really mean -<word> ?`;
   status 255. A number is read as `sscanf` reads it: a word that is none leaves the setting as it was.
   With `--debug`, each later option prints first the count of words left (its own included) and itself.

In any case:

| Option | Effect |
|---|---|
| `--help` | the usage, an empty line, `8.2.0`, the help (black-box); status 1 |
| `--version` in another case than lower | `8.2.0`, status 1 (the lower case one is point 1's) |
| `--debug` | point 4 |
| `--fstarg`, `--nofstarg` | the target's name is, or is not, one of the subject's (§3) |
| `--regheader` | the registration comes from the headers (§4.1) |
| `--regheader-center` | the same, with the translation set to 0 |
| `--identity` | the identity is the registration |
| `--nofix` | a `tkregister` file is not converted (§4.5) |
| `--fstal` | the talairach mode (§5); also sets the brightness to 1 and `--zero-cras` |
| `--fstal-targ <name>` | `--fstal` with `$FREESURFER_HOME/average/<name>` as the movable (default `mni305.cor.mgz`) |
| `--fstal-avi` | the same with `711-2C_as_mni_average_305.4dfp.img` |
| `--zero-cras`, `--no-zero-cras` | in the talairach mode, whether the target's centre is taken as 0 |
| `--fixxfm`, `--nofixxfm` | in the talairach mode, which matrices §4 prints (scanner, or tkregister) |
| `--check-reg`, `--check`, `--junk` | the registration file is a new temporary file (`tmp.XXXXXX.dat` in the temporary folder, `specs/freesurfer-core.md`), left there |
| `--conf-targ` | meant to conform the target: FS-1779 |
| `--rot <x> <y> <z>` | a rotation (degrees about the first, second and third axis; `R = Rz Ry Rx`, `specs/freesurfer-volume.md`) applied on the left of the registration (FS-1771) |
| `--trans <x> <y> <z>` | a translation (mm), after the rotation |
| `--size <v>` | nothing (the window's size); without a value: FS-1781 |
| `--noedit`, `--fixonly`, `--inorm`, `--no-inorm`, `--fmov-targ`, `--tag`, `--notag`, `--mgz`, `--lh-only`, `--rh-only`, `--2` | nothing |

As written:

| Option | Effect |
|---|---|
| `--targ <volume> [<format>]` | the target; a second word that does not start with `--` is its format's name (`ERROR: format string <f> unrecognized`, status 1) |
| `--mov <volume> [<format>]` | the movable, likewise |
| `--reg <file>` | the registration file: read when nothing else gives the registration, and always written (§6.1) |
| `--s <name>`, `--subject <name>` | the subject's name in the outputs; it wins over a registration file's |
| `--sd <folder>` | meant to replace `SUBJECTS_DIR`: FS-1770 |
| `--xfm <file>` | `INFO: reading xfm file <f>, trying as MINC xfm `, then the reader's `Not reading in xfm fileinfo` (in place of the file's second line, which only the talairach mode's reading prints); an MNI transform (movable to target, scanner coordinates) read (`specs/freesurfer-io.md`; its failure: status 1); the registration then comes from the headers with it |
| `--ixfm <file>` | the same, `inverting registration`, its inverse (FS-1780) |
| `--lta <file>` | a linear transform array read (`specs/freesurfer-io.md`; its failure: status 1); of another type than RAS to RAS: `INFO: LTA input is not RAS to RAS...converting...` and converted by its own geometries; `lta->subject <its subject>`; a subject that is not empty becomes the outputs'; its first matrix is used as `--xfm`'s. Its geometries are not used otherwise. A morph, or an array without a transform: FS-1787 |
| `--lta-inv <file>` | the same, then `Inverting LTA` and the inverse (FS-1780) |
| `--fsl <file>`, `--fslreg <file>` | FSL's 4 x 4 matrix (movable to target): `ERROR: cannot open <f>`, `ERROR: reading <f>, row <i>, col <j>` (from 0), status 1; `---- FSL registration matrix --------`, the matrix, a line of 39 dashes |
| `--vox2vox <file>` | a 4 x 4 matrix from the target's voxels to the movable's; lines starting with `#` and line ends passed over: `ERROR: cannot open <f> for reading`, `ERROR: reading <f>: EOF at r=<r> c=<c> `, `ERROR: reading <f>: item r=<r> c=<c> ` (from 1), status 1; `Vox2Vox Matrix `, the matrix; the registration then comes from it |
| `--int <volume> <registration>` | through an intermediate volume (§4.3) |
| `--gca <subject>` | the subject (its name set) registered to its atlas: `<sd>/<s>/mri/transforms/talairach.lta` read as `--lta` reads it (no `lta->subject` line, the subject kept), its inverse used; the target `mri/T1.mgz`; the movable the transform's destination file |
| `--gca-skull <subject>` | the same with `talairach_with_skull.lta` and `mri/nu.mgz`; a destination file that is not there: `$FREESURFER_HOME/average/RB_all_withskull_2008-03-26.gca` (FS-1778); without a `--reg` before it, a temporary registration file; and the transform's own file becomes `--ltaout`'s (FS-1777) |
| `--fsl-targ`, `--fsl-targ-lr` | FSL's `avg152T1` (`_LR-marked`) as the target: `Trying <stem>` for `$FSLDIR/etc/standard/...`, then `$FSLDIR/data/standard/...` when the first has no image (the endings `.nii`, `.nii.gz`, `.mgh`, `.mgz`, `.img`, ... in this order); none: FS-1784 |
| `--feat <folder>` | FSL's FEAT: the target FSL's `avg152T1` (no `Trying` line), the movable the first image with the stem `<folder>/example_func`, the registration `<folder>/reg/example_func2standard.mat` read as `--fsl` reads it and written back (`--fslregout`), a temporary registration file (`tmp.XXXXXX`, without an ending; `--gca-skull`'s too) |
| `--fsfeat <folder>` | the registration file `<folder>/reg/freesurfer/register.dat` (`ERROR: cannot find <f>`, status 1), the movable the first image with the stem `<folder>/example_func` |
| `--targ-orientation <s>`, `--mov-orientation <s>` | the volume's orientation replaced by three letters (`specs/freesurfer-volume.md`), checked at once: `ERROR: with target orientation string <s>` (`mov`), the reason, status 1 |
| `--fmov <v>`, `--movbright <v>` | the brightness in the outputs |
| `--talxfmname <name>` | the talairach mode with this file in place of `talairach.xfm` (the centre is not set to 0 unless `--zero-cras`) |
| `--seg <volume>`, `--aseg`, `--aparc+aseg`, `--wmparc` | §2 point 4 |
| `--fslregout <f>`, `--freeview <f>`, `--ltaout <f>`, `--xfmout <f>` | outputs (§6); `--ltaout-inv`: the inverse in `--ltaout`'s |
| `--det <f>` | the determinant (`%lf` and a new line; FS-1781) |
| `--gdiagno <n>` | the diagnostic level |
| `--surf [<name>]`, `--surfs [<name>]` | nothing; with a name (a word that does not start with `--`): `surfname set to <name>` |
| `--plane <p>` | nothing; other than `cor`, `sag`, `ax`, `hor`: `ERROR: orientation <p> unrecognized`, status 1 |
| `--volview <v>` | nothing; other than `mov`, `targ`: `ERROR: volview <v> unrecognized`, status 1 |
| `--float2int <m>` | nothing; other than a method's name (`round`, `rint`, `floor`, `tkregister` and their like, `specs/freesurfer-io.md`): `ERROR: float2int method <m> unrecognized`, status 1 |
| `--surf-rgb <r> <g> <b>`, `--slice`, `--fov`, `--movscale`, `--movframe`, `--contrast`, `--midpoint`, `--title`, `--tcl` (one value each) | nothing |

5. The checks, in this order: no target: `INFO: no target volume specified, assuming FreeSurfer orig volume.`, the
   target is the subject's `orig`. Then, each ending with status 1: `ERROR: no movable volume specified` (not in the
   talairach mode), `ERROR: no registration file specified` (likewise), `ERROR: must spec subjectid with --fstal` (an
   empty name, `--s ''`, only: until an option or a registration names one the subject is `subject-unknown`), `ERROR: cannot spec both --regheader and --fstal` (any option that takes the registration from the
   headers), `ERROR: cannot make reg from xfm AND fslreg `, `ERROR: cannot make reg from header and fslreg `,
   `ERROR: cannot make reg from header and use an intermediate volume`. Nothing is said of `--fsl` with `--int` (FSL's
   matrix is used) or of `--identity` with another source (the other is used).

## 2. The start

1. The settings: `target  volume <name>`, `movable volume <name>`, `reg file       <name>`, `LoadVol        0`,
   `ZeroCRAS       <0 or 1>`, `8.2.0`, `Diagnostic Level <n>` (-1 unless set). In the talairach mode the movable shown is `--mov`'s name, or `(null)`; the one read is the atlas's (§5).
2. When the registration comes from the file (no other source): the file read (`specs/freesurfer-io.md`; a name ending
   in `.lta` is an array; failure: its messages, `ERROR: reading <f>`, status 1). It gives the movable's in-plane and
   between-plane sizes, the brightness (used when the options left it 0), the subject (unless `--s`), the matrix and the
   method. `---- Input registration matrix --------`, the matrix, `float2int = <0 round, 1 floor, 2 tkregister>`, a line
   of 39 dashes.
3. `--rot`: `Applying rotation matrix (R=M*R)`, `Current Reg Matrix is:`, the registration, `  Angles (deg): %lf %lf %lf`,
   `  Angles (rad): ...`, `  Rotation matrix:`, the matrix. `--trans`: `Applying translation matrix (R=M*R)`, `Current Reg
   Matrix is:`, the registration, `  Trans (mm): ...`, `  Translation matrix:`, the matrix. FS-1771.
4. A segmentation (the subject's `mri/aseg.mgz`, `aparc+aseg.mgz`, `wmparc.mgz`, the last one asked for; or `--seg`'s): the
   colour table `$FREESURFER_HOME/FreeSurferColorLUT.txt` read (its messages), the volume read whole (failure: status 1),
   three lines of one blank, `Computing seg boundary  ...  done`, three lines of one blank; the brightness becomes 1.
   Nothing else uses it.

## 3. The volumes

- The target: with `--fstarg` (or no `--targ`) `<SUBJECTS_DIR>/<subject>/mri/<name>.mgz`, else the same without `.mgz`;
  neither: `ERROR: could not find <name> as either mgz or COR`, the last path, status 1. Otherwise the name as given:
  `ERROR: could not find <name>`, status 1.
- Both volumes' formats identified unless given (`ERROR: cannot determine type of <name>`, status 1), both headers read once to
  see that they read (`ERROR: could not read <name> as <format's number>`, status 1), the target first. Then
  `INFO: loading target <path>` and the header read again; the movable's again later. So a reader's own message appears twice.
- A volume's **scanner matrix** `T` and **tkregister matrix** `K` (voxel indices from 0 to millimetres) are
  `specs/freesurfer-volume.md`'s: `K` is the one a volume of the same size and voxels would have with its columns to
  the left, its rows down, its slices forward and its centre at 0.
- A target is **conformed** when its three voxel sizes, its nine direction cosines (columns (-1, 0, 0), rows (0, 0, -1),
  slices (0, 1, 0)) are each within 0.001 and it has 256 x 256 x 256 voxels. Another target: `INFO: target does not conform
  to COR format, so I'm going to`, `reslice to COR. This will not affect the final registration.`; the matrices printed
  below are those of the conformed grid at the same centre. (Nothing is resliced; the result is one for the target itself. The target's header is then read a third time, its reader's messages with it, and this reading's own centre and orientation serve the outputs: FS-1775, FS-1776.)

## 4. The registration

The registration `R` maps the target's tkregister coordinates to the movable's. Printed on the way, `R'` below is `R` brought to
the conformed grid: `R' = R inv(C)`, `C = Kc inv(Tc) Tt inv(Kt)` (t the target, c the grid; `C` is the identity for a
conformed target and, but for rounding, for every volume in the coronal orientation). Matrices are single precision.

Order: `Ttarg: --------------------`, `K` of the (conformed) target (in the talairach mode `T`, unless `--nofixxfm`); `INFO: loading
movable <name>`; with `--targ-orientation` before both `Setting targ orientation to <s>`, with `--mov-orientation` here `Setting mov
orientation to <s>`; `Tmov: --------------------`, the movable's; `mkheaderreg = <0 or 1>, float2int = <n>`. Then:

1. From the headers: `Computing reg from header (and possibly input matrix)`; `R = Km inv(Tm) inv(D) Tt inv(Kt)` (m the movable,
   `D` the matrix the options gave, movable to target in scanner coordinates, else the identity). With `--vox2vox V`:
   `R = Km V inv(Kt)` (FS-1774). `--regheader-center`: `R'`'s translation set to 0.
2. From FSL's matrix `F`: `R = Km inv(Vm) inv(F) Vt inv(Kt)`, `V` a volume's voxel sizes on the diagonal; with an FSL output
   type of NIfTI (`FSLOUTPUTTYPE` = `NIFTI`, `NIFTI_PAIR`, `NIFTI_GZ`) and a volume whose scanner matrix has a positive
   determinant, its first axis is turned over (`specs/freesurfer-volume.md`, with the lines it prints and the error for a
   missing `FSLOUTPUTTYPE`, status 1: FS-2354).
3. Through an intermediate volume: `Creating reg from intermediate`; its header read (`ERROR: reading intermediate volume
   <f>`, status 1), its registration `Ri` to the target read (`ERROR: reading intermediate registration <f>`, status 1; its
   method is not looked at); `R = Km inv(Tm) Ti inv(Ki) Ri` (FS-1773); its brightness is used when the options left it 0.
4. The identity: as a file's matrix.
5. From the file: its matrix. When its method is `tkregister` (a file whose last line is missing or says so) and `--nofix` is not
   given: `INFO: making tkreg matrix compatible with round`, the correction (`specs/freesurfer-volume.md`; it draws 3,000
   numbers from `drand48`'s starting state), `---- New registration matrix --------`, the matrix, 39 dashes. With `--nofix`:
   four lines (`INFO: this registration matrix was created using`, `      the old float2int truncation method and you`,
   `      have chosen not to fix it (--nofix), so`, `      the registration may be shifted.`).

**The last digits (observed)**: from the headers and from `--vox2vox`, `R'` is made on the conformed grid at once (`Km inv(Tm) inv(D) Tc inv(Kc)`, `Km V inv(Kc)`); every other registration is multiplied by `inv(C)`, `C` a product from the left; `RegMat` (§6) is `R' C`. In the talairach mode the matrix is `X` times the bracket (`T` times the inverse of `T` with the centre at 0)
made first, then times `inv(C)`; the unzeroing of §6 multiplies by the inverse of that bracket. `--ltaout`: an array of type 14 from the movable to the target with `R`, inverted first with `--ltaout-inv`, then changed to type 0.

Then, for the headers, `--lta` and its like, FSL's matrix or `--identity` (not for an `.lta` that `--reg` reads: its sizes are the file's): `---- Input registration matrix (computed) --------`, `R'`, 39 dashes; the
outputs' sizes are the movable's first and third voxel sizes; a brightness of 0 becomes 0.15. Always: `---- Input
registration matrix --------`, `R'`, `Determinant %g`; `--det`'s file; `subject = <name>`.

## 5. The talairach mode

The movable is always the atlas's volume (`mni305.cor.mgz`, or `--fstal-targ`'s), whatever `--mov` names. The subject's `mri/transforms/talairach.xfm` maps the subject's scanner coordinates to the atlas's. A folder that cannot be written: two
empty lines, `WARNING: cannot write to <folder>.`, `You will not be able to save any edits.`, `Hit Enter to continue: `, a character of
standard input (FS-1785), ` ... continuing`, an empty line. The file read (failure: status 1; its second line's text and an empty
line are printed by the reader), `<its name> ---------------------`, the matrix. After the target's header: with the
centre set to 0, `Zeroing CRAS of target`, `new xfm -----------------`, the matrix times (`T` of the target) times (the inverse of
`T` with the centre at 0), 21 dashes. The outputs' sizes are 1, the brightness 1. The registration printed is that matrix; with
other outputs: FS-1776.

## 6. The outputs, in this order

`RegMat ---------------------------`, `R` (= `R' C`). Then each file asked for:

1. `--reg`: a brightness of 0 becomes 0.1. An existing file is copied to `<name>~` first (a name the shell reads otherwise: FS-1783; a
   copy that cannot be made: `cp`'s message on standard error; the program goes on). The file, by its ending: `.lta` an array of
   type 14 (tkregister), `.xfm`: FS-1789, any other a `register.dat` (`specs/freesurfer-io.md`: the subject, the movable's
   first and third voxel sizes, the brightness, the matrix, `round`).
2. `--fslregout`: FSL's matrix, the inverse of §4.2 (`specs/freesurfer-volume.md`, with its lines), four rows of `%13.8f ` (FS-1786).
3. `--freeview`: `Kt inv(Tt) Tm inv(Km) R` printed after `FreeView Matrix ---------------------------` and written as a
   `register.dat` with `%f` sizes and brightness, `%e ` numbers and `round`; `register: file <f> written` (FS-1788).
4. `--ltaout`: an array from the movable (source) to the target (destination) with the headers' geometries, the subject and the
   brightness, type voxel to voxel (0); with `--ltaout-inv` from the target to the movable. The date's line:
   `specs/freesurfer-volume.md`. By another ending as `LTAwrite` decides (FS-1789).
5. `--xfmout`: `D = inv(Tm inv(Km) R Kt inv(Tt))` as `MNI Transform File`, `% tkregister2`, an empty line, `Transform_Type = Linear;`,
   `Linear_Transform =`, three rows of `%13.8f ` (`;` after the last). Without it, in the talairach mode: `UnZeroing CRAS for fstal
   output xfm` (with the centre at 0), the `.xfm` read is kept as `<name>~` and written back (`specs/freesurfer-io.md`), the folder
   `<SUBJECTS_DIR>/<subject>/touch` made and in it `talairach.tkregister2.touch` (`talairach registration <file> edited by tkregister2`).

A file that cannot be created: `register: ### can't create file <f>` (1, 3, 4; for 1 and 4 after the writer's error) or `ERROR: cannot
open <f> for writing` (2, 5); the program goes on (FS-1772). Status 0.

## 7. The defects

By default larmorx corrects each, with a notice when the result changes; `reproduce` gives FreeSurfer's.

| ID | FreeSurfer | Default |
|---|---|---|
| FS-1770 | `--sd` has no effect; without `SUBJECTS_DIR` the program stops even with `--sd` | the folder used from the option on |
| FS-1771 | `--rot`, `--trans` with a registration that is not a file's or the identity: applied to nothing, errors, status 252 (with `--identity` beside another source: the identity turned, then replaced) | applied to `R'` when it is computed, the lines of §2.3 there |
| FS-1772 | an output that cannot be created: status 0 | the same messages, the other files, status 1 |
| FS-1773 | `--int`: `R'` is taken as the intermediate chain without `inv(C)`: wrong for a target that is not coronal | right |
| FS-1774 | `--vox2vox`: `R' = Km V inv(Kc)`: wrong for every target that is not conformed | right |
| FS-1775 | `--targ-orientation` with a target that is not conformed: the outputs' geometry and the matrices of `--xfmout` and `--freeview` use the file's orientation | the one given |
| FS-1776 | the talairach mode with other outputs: the `.xfm`'s matrix written as a tkregister one (right only for a conformed target and a coronal atlas centred at 0, with the centre set to 0), the target's centre 0 in the geometry | `R = Km inv(Tm) X Tt inv(Kt)`, the target's own geometry |
| FS-1777 | `--gca-skull` writes over the subject's `talairach_with_skull.lta`, reversed | the file keeps its direction |
| FS-1778 | `--gca-skull`'s fallback atlas is not in 8.2.0 | `RB_all_withskull_2020_01_02.gca` when it is missing |
| FS-2354 | `--fsl`, `--fslreg` and the outputs in FSL's form (`--fslregout`; `bbregister --fslmat`, after all its work) end with an error, status 1, where `FSLOUTPUTTYPE` is not set, so wherever FSL is not installed | `NIFTI_GZ`, FSL's own default |
| FS-1779 | `--conf-targ` has no effect | the target's geometry is the conformed one (`Conforming target` printed) |
| FS-1780 | a matrix without an inverse where an option inverts it: the headers' registration alone | `ERROR: the matrix of <f> has no inverse`, status 1 |
| FS-1781 | `--size` without a value, `--det`'s or the touch file that cannot be created: a crash, status 139 | an error, status 255 (`--size`), 1 |
| FS-1782 | names beyond 999 or 1,999 bytes: status 134 (`--s`, `--targ` beyond 1,000 when they are read; `--reg`, `--ltaout` beyond 1,023 when they are written; `--mov`: the library's own, FS-221, FS-249), or cut (`Register: Truncation on line <n>`) | whole |
| FS-1783 | the backup of a name with blanks or the shell's signs is not made (a blank: `cp: target '<last word>~' is not a directory`) | made |
| FS-1784 | FSL's template not found: status 1 without a word (`--fsl-targ`), or the subject's `orig` as the target (`--feat`) | an error, status 1 |
| FS-1785 | waits for a character of standard input | does not wait |
| FS-1786 | `--fslregout` of a registration without an inverse: a crash, status 139 | an error, status 1 |
| FS-1787 | `--lta` and its like given a morph or an empty array: memory | an error, status 1, in both modes |
| FS-1788 | `--freeview` with `--int`: sizes 0 | the movable's |
| FS-1789 | `--reg x.xfm`: an MNI file without a matrix; `--ltaout x.dat` or `x.reg`: the voxel matrix in a `register.dat` | the registration in the file's form |

## 8. Validation plan

- Black box: the official program (`$FREESURFER_HOME/bin/tkregister2_cmdl`; `FS_DISABLE_LANG=1`, `USER`, `TZ`, the replacement of
  the creation time set; never a diagnostic level above 0) on header-only MGH and NIfTI files: a conformed target, a coronal
  one of another size, an oblique axial one, one with a positive determinant; movables of the last three kinds; every source of §4 with
  every output of §6 on each pair; every option, message and failure of §1; the environment's four variables unset or odd.
- The registrations of the default checked against the formulas of §4 to §6 computed in double precision (the replica: within 1e-4).
- fMRIPrep's calls: `bbregister`'s (`--s S --mov V --regheader --reg R --noedit`; `--mov V --reg R --noedit --ltaout L`) on real heads.
- A clean room may differ from FreeSurfer in the last digits of a product of matrices: judged by the largest movement of a point of
  the head (0.001 mm), and every text and status the same.
