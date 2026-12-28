# The longitudinal stream's last programs (FreeSurfer 8.2.0): behaviour spec

`mri_concatenate_lta` (queue item N-07), `mri_diff` (N-09), `mri_map_cpdat`, `mri_fuse_segmentations`
(both for `recon-all -long`) and `mri_compile_edits` (`recon-all -show-edits`). Status: complete (track A
relay 84, 2026-12-23). Written by the replicas' author as the spec writer: behaviour, conventions and
messages, for the clean room, which works from this file, the library modules' specs
(`specs/freesurfer-core.md`: version options, matrices, error messages, help pages;
`freesurfer-io.md`: volumes, control points, colour tables; `freesurfer-mri.md`: geometries, transform
arrays, voxels; `freesurfer-volume.md`: transform files and conversions; the morphs:
`freesurfer-mri-ca-register.md`) and black-box runs of the official programs. The scripts that call them: `specs/freesurfer-small-scripts.md`.

Conventions: `%d`, `%f`, `%g`, `%12.8f` are C's formats; standard output unless said otherwise; a number
"read with `sscanf`" keeps its value when the text holds none; `ErrorExit(c)` writes `error: <message>` on
standard error and ends with status `c mod 256` (after the text of `errno` when one is set). A voxel is
read as a `float`; a comparison and a sum are in `double`. By default a defect named FS-n is corrected as
its paragraph says, with a notice; with `reproduce` the original's behaviour is given.

## 1. `mri_concatenate_lta [options] <lta 1> <lta 2> <output>`

The transform that applies the first and then the second one.

1. Version options first (status 0 when alone). Then the options, while the next argument starts with
   `-`, their names in any case; each says so on standard error:
   - `-invert1` (`invert the first LTA before applying it `), `-invert2` (`invert the second LTA before
     applying it `), `-invertout` (`invert the output LTA`);
   - `-out_type <n>` (as `atoi`; `set final LTA type to <n>`; 0 voxel to voxel, the default, 1 RAS to
     RAS, 14 `register.dat`'s; other numbers change nothing that the conversions know);
   - `-tal <src volume> <dst volume>` (`Talairach xfrm src file is <..>`, `Talairach xfrm dst file is <..>`;
     both headers read at once; one that does not read: `ErrorExit(-4)`, `Could not read file <..>`);
   - `-rmsdiff <radius> <file>` (`sscanf`; `Computing RMS diff Rad=<%f>`; at the end with a radius and no file: this line, then the usage);
   - `-subject <name>` (as the last word: the usage, status 1); `-help`: the usage on standard output, status 0;
   - anything else: `unknown option <arg>` and the usage on standard error, status 1.
   FS-2090: `-out_type`, `-tal` and `-rmsdiff` without their value at the end of the line.
2. Exactly three names must follow, or two with `-rmsdiff`; else the usage on standard error, status 1.
3. `Read individual LTAs`. The first transform: any linear transform file (by its name's extension), or
   `identity.nofile` (the identity, RAS to RAS, without volumes). FS-2086: a file that cannot be read.
   FS-2087: a name of a morph (`.m3z`, `.m3d`, `.mgz`, `.nii`, `.nii.gz`). FS-859: a file without a transform (an error
   in both modes). Only the first transform of an array is used.
4. `-invert1`: its matrix inverted, its two volumes exchanged; when either volume is not known, three
   lines on standard error between rows of asterisks: `WARNING:dst or src volume is invalid.  Inverse
   likely wrong.`
5. The second name `identity.nofile` (exactly): the first transform alone is written, step 9, with
   `Writing  LTA to file <..>...` (two blanks). FS-2089: with `-rmsdiff`.
6. The second transform: a name ending in `.xfm` (any case) is taken as RAS to RAS whatever it holds;
   with `-invert2`: `ErrorExit(-5)`, `<program>: LTA2 is talairach.xfm, and shouldn't be inverted `. Its
   volumes come from its own comment line where that names files that exist, then from `-tal` (a volume
   known and different is replaced, with the library's `INFO:` lines); without `-tal` and with a volume
   missing: `ErrorExit(-5)`, `<program>: pls use -tal option to give talairach src and template filenames`. Any
   other name as in step 3. Then `-invert2` as step 4.
7. `-rmsdiff`: both made `register.dat` transforms, the distance between them for a sphere of that radius
   (Jenkinson's formula, `specs/freesurfer-volume.md`), written to the file as `%20.10f` and a new line unless
   its name is `nofile`, then `rms <%20.10f>` printed; status 0. FS-2089: a file that cannot be written.
8. When the first one's destination and the second one's source are not the same volume (the library's
   comparison): `Warning: dst volume of lta1 doesn't match src volume of lta2`, `Volume geometry for lta1-dst: `,
   the volume, `Volume geometry for lta2-src:`, the volume; the program goes on. Then `Combining the two LTAs to get a
   RAS-to-RAS from src of LTA1 to dst of LTA2...`. Each transform's RAS-to-RAS matrix: its own, or for a voxel one
   (destination's voxel-to-RAS) x (matrix x (source's RAS-to-voxel)), `float` products; another type:
   `ErrorExit(-5)`, `<program>: unknown transform type for LTA1` (for either). The result: second x first, RAS
   to RAS, the first one's source, the second one's destination, centre 0, sigma 1, the first one's
   `fscale`; the subject: `-subject`'s whatever it is (an empty one: no subject's line; `subject-unknown`: that word), else the first one's unless empty or `subject-unknown`, else the
   second one's under the same rule. `-invertout`: `Inverting output LTA`, the whole transform inverted. FS-1168:
   a subject of 1,024 bytes or more is kept whole.
9. The output. A name ending in `.xfm`: MINC's form: `MNI Transform File`, `%Generated by <program> src <file> dst
   <file>`, an empty line, `Transform_Type = Linear;`, `Linear_Transform =`, three rows: six blanks, then four `%f`
   with seven blanks between, `;` after the third; for a voxel transform the RAS-to-RAS matrix as in step 8, for
   another type no rows. FS-2088: a file that cannot be made: `ltMNIwrite: could not open file <name>` (after the text of `errno`), then the last line, status 0. Any other name: the transform changed to
   `-out_type` (`LTAchangeType`, `specs/freesurfer-volume.md`: with a volume that is not known status 252), `Writing combined LTA to file <..>...`, then the array's text without the two lines of comment that
   other programs put first; a file that cannot be made: `ErrorExit(-5)`, `<program>: can't create file <..>`.
   `<program> successful.`, status 0.

## 2. `mri_map_cpdat -in <points> -out <points> -lta <transform>`

A control-point file mapped to another space.

1. Version options. The options are read while an argument starts with `-` **and another follows it**; one or two
   dashes, any case: `in` (`--in:  Using <..> as input file.`), `out` (`--out: Using <..> as output file.`), `lta`
   (`--lta: Using <..> as transform.`), `slf` (`--slf: Using <..> as subjectlist.`), `tomni305 <subject>`,
   `frommni305 <subject>`. Another name: two empty lines, `ERROR: Option: <the argument, its name in capitals> unknown !! `,
   an empty line, on standard error, status 1. What follows the options is not looked at.
2. Missing, in this order: `ERROR: need to specify an output control file`; without `-slf`: `... an input control
   file`; without `-lta` and a subject: `... an LTA file`; each followed by the usage, status 1.
3. `-slf <list>` (it goes before everything else): `  GetTalControlPointsSFile(): opening <list>` (`ERROR: cannot open
   <list>`, status 1); the words of the list are subjects: `   GetTalControlPointsSFile(): Found <n> subjects` (none: this line with 0, then `
   ERROR: no subjects found in <list>`, status 1). Every subject with a readable `$SUBJECTS_DIR/<s>/tmp/control.dat` has its points
   counted (`  GetTalControlPoints(): nsubjects = <n>, nctot = <points>`; `useRealRAS` of another number than 0 and 1 counts as 0, by default as 1), then read again and mapped by M = T_f N_f⁻¹ X
   N_s T_s⁻¹ (T: tkregister's voxel-to-RAS, N: the scanner's, of `mri/orig.mgz` of `fsaverage` and of the subject; X: the
   matrix of its `mri/transforms/talairach.xfm`; `float` products from the left; a subject without `mri/orig.mgz`: the reader's message, one without the transform: `ERROR: reading <file>`, both then `MatrixMultiply(): m1 is null ` and its next line, status 252); the three file names are printed
   as they are read. `Found <n> control points total`; the file written with `useRealRAS 0`. FS-2091: long names.
   FS-2092: a subject's points in scanner coordinates: M = T_f N_f⁻¹ X by default.
4. The points (`specs/freesurfer-io.md`; a file that does not read: status 1). `Reading LTA`; the transform: `-lta`'s file,
   or the subject's `talairach.xfm` (for `-frommni305` its inverse) with the volumes of the subject's and `fsaverage`'s
   `mri/orig.mgz` (source and destination, exchanged for `-frommni305`; the transform is read before the volumes; without `SUBJECTS_DIR` the names begin with `(null)/`); with a subject `-lta` is not read; any file
   missing: status 1. The transform's text; `Mapping control points...`. Both volumes must be known (`ErrorExit(-4)`,
   `MRImapControlPoints LTA src geometry not valid!`, then `dst`); `useRealRAS` must be 0 or 1 (`MRImapControlPoints has bad
   useRealRAS flag <n>`). Each point p (as `float`s) becomes A (V B) p: V the voxel-to-voxel matrix, B the
   inverse of the source's voxel-to-RAS and A the destination's (tkregister's for 0, the scanner's for 1).
   `Writing control points...`; the file with the same `useRealRAS`; status 0. FS-2088.

## 3. `mri_fuse_segmentations -a <asegs> -c <asegs> -n <norms> [-t <transforms>] [-s <sigma>] <input> <output>`

The first segmentation of a longitudinal run, voted by all time points (Sabuncu et al., MICCAI 2009).

1. Version options. No argument: the help page, status 1. The last two arguments are the input and the output;
   missing, or one starting with `-`: `ErrorExit(-4)`, `ERROR: positional arguments not specified`. `Input volume: <..>`, `Output aseg:
   <..>`. Then the options (exact names): `--aseg` `-a`, `--nocc` `-c`, `--norm` `-n`, `--trx` `-t` take every word up
   to the next one with a dash, and may be given again (the lists grow); `--sigma` `-s <x>` (`atof`; `ERROR: no cross-time
   sigma specified`), `--debug` `-d <x> <y> <z>` (`ERROR: no debug voxel specified`; nothing depends on it); another: `ERROR: unknown
   argument <..>`. Then `ERROR: no asegs specified`, `ERROR: number of asegs and norm volumes do not match`, `... and
   no-CC-label asegs do not match`, `... and transforms do not match` (each `ErrorExit(-4)`).
2. Without transforms: `No transforms: assuming images are in same space`. The input is read, then for each time point k:
   `Loading data for TP <k>` and its three volumes (one that does not read: status 1); with transforms: `identity.nofile`: `Passing on
   identity.nofile for TP <k>`; else `Resampling data for TP <k>`, the transform read (`ErrorExit(-1)`, `ERROR: could not read
   transform <..>`; a linear array is made one transform), and the two segmentations (nearest voxel) and the
   intensities (as `float`s, linearly) brought into the input's space: directly when the volume and the input are the
   transform's source and destination (to 0.001), inverted when they are the other way round (`Inverting transform to match MRI
   geometries`: the transform itself is inverted, then applied as the direct one, not the library's application the inverse way; a morph says `GCAMfillInverse: Must invert gcam explicitely! ` first), else `ErrorExit(-4)`, `ERROR: transform geometry does not match`. FS-2093: volumes of another size.
3. `Fusing...`, `Smoothing temporal bias field with sigma = <%2.1f>`. At each voxel with the input's value v, every time point votes
   for its label l with p = exp(-(n - v)² / (2 sigma²)), n its intensity; for |sigma| < 1e-7, p is 1 where |n - v| < 1e-7,
   else 0. A label of the corpus callosum (251 to 255) is first replaced by the label of the segmentation without
   it, when that is white matter (2 or 41): one relabelled. The label with the largest sum above 0 wins, the smallest
   among equals; with every sum 0 the voxel stays 0 (at sigma 3: every |n - v| above about 115; kept). FS-2094: labels
   below 0 or above 5307. The output has the input's type: FS-2095.
4. Every voxel still 251 to 255, in the order x, then y, then z, each change seen by the next: of its 26 neighbours
   (indices kept inside the volume) L are 2 and R are 41; L > R: 2; else R > 0: 41 (each one more relabelled); else `ERROR: could not determine a
   label for relabeling` and `CC label (<l>) at xyz <x> <y> <z>`, unchanged. `Relabeled <n> CC labels`.
5. `Writing fused segmentation to <..>` (FS-2088); `Fusing took <m> minutes and <s> seconds`, `#VMPC# mri_fuse_segmentations VmPeak  <kB>`,
   `mri_fuse_segmentations done`; status 0.

## 4. `mri_compile_edits [-sdir <folder>] <subject> [<output>]`

One volume of every edit made by hand.

1. Version options; `-sdir <folder>` (any case; `using <..> as SUBJECTS_DIR`; FS-2090 without it), an option whose name
   starts with `u`, `U` or `?`: the usage, status 0; another: `unknown option <..>` on standard error, status 1. No subject: the
   usage, status 1. The subjects' folder: `-sdir`'s, else `SUBJECTS_DIR` (unset: `ErrorExit(-4)`, `<program>: SUBJECTS_DIR must be defined in the
   env or on cmdline with -sdir`). `Compiling volume edits for subject <..>...`. FS-2091: names of 1,024 bytes or more.
2. In `<folder>/<subject>/mri`, in this order: `brain.mgz` (voxels of value 1: kind 3, 255: kind 4), `wm.mgz` (1, 2),
   `brainmask.mgz` where it differs from `brainmask.auto.mgz` (5), `brain.finalsurfs.mgz` (6, 7), `aseg.mgz` where it differs from
   `aseg.auto.mgz` (8). A volume (or its pair) that is not there gives its reader's message and is passed over. The
   first volume read gives the output its size, type and header (also when its pair is then not there: `brainmask.mgz` alone); every other must have its size (`ErrorExit(-4)`, `ERROR:
   <program>-MRIcheckVolDims: volume1 <height|width|depth>=<a> != volume2 <..>=<b>.`, the first of the three that differs, volume 1 the later one, and an empty line). A later kind replaces an earlier one.
   Each count above 0: `Found <n> OFF edits in <name>.mgz`, `... ON edits ...`, or `Found <n> edits in ...`.
3. When a volume was read (its pair there or not), the seed's line on standard error, `mri_compile_edi supposed to be reproducible but seed not set` (in both modes, by default with FS-04's notice; no number of chance is in the result). No volume, or no edit: `0 mri_compile_edits_found`, status 0. Else `<total> mri_compile_edits_found, saving results to <output>`
   (`edits.mgz` without a name), the volume with a colour table of nine entries (opaque; the table's own file name in the volume is `none`): 0 Unknown (0 0 0), 1 wm-OFF (0
   0 255), 2 wm-ON (255 0 0), 3 brain-OFF (0 255 255), 4 brain-ON (255 255 0), 5 brainmask-CHANGED (0 64 255), 6
   brain.finalsurf-OFF (0 128 255), 7 brain.finalsurfs-ON (255 128 0), 8 aseg-CHANGED (255 255 128); `Colortable saved to
   <mri>/mri_compile_edits_LUT :`, the table as text here and in that file; `Edits can be viewed with command:`, `tkmedit <subject>
   T1.mgz -segmentation <output> <table's file>`; status 0. FS-2088.

## 5. `mri_diff [options] <volume 1> <volume 2>`

Whether two volumes, or two morphs, differ.

1. Version options; no argument: the usage, status 1. The options in any case, anywhere; the first two other words are
   the volumes, one more: `ERROR: Option <..> unknown` (and for one dash `       Did you really mean -<..> ?`) on standard error,
   status 255; an option without its values: `ERROR: <..> flag needs <n> argument(s)`, status 255 (`--segdiff` says 1).
   - `--v1 <f>`, `--v2 <f>`; `--checkopts` (stop after the options, status 0), `--nocheckopts`; `--help` (the usage and the help,
     status 1), `--version` (`8.2.0`, status 1; reached only in other capitals, `--Version`: the version options before it take the small ones); `--debug` (from the next word on, `<words left> <word>`; more lines later),
     `--verbose`;
   - checks left out: `--notallow-res`, `--notallow-acq`, `--notallow-geo`, `--notallow-prec`, `--notallow-pix`, `--notallow-ori` (`--notallow-type`: nothing); `--qa`: no values, no
     geometry; `--pix-only`, `--pixonly`, `--po`: values only; `--count`: values;
   - thresholds (`sscanf`; every one 0 without its option): `--thresh` (values), `--count-thresh` (a whole number), `--res-thresh` and `--geo-thresh` (both also
     turn the voxel sizes' check on, the second one not the geometry's), `--rgb-thresh` (nothing);
   - values: `--no-absdiff`, `--absdiff`, `--diffabs`, `--diffpct`, `--rss`, `--ssd`, `--rms` (turns the values' check on), `--diff-imag`;
   - files: `--log`, `--diff-file <text>`; `--diff <volume>` (turns the values' check on); `--avg-diff <text>`; `--diff_label_suspicious <volume>`;
   - `--no-exit-on-diff`, `--no-exit-on-error`; `--diff-ctab`; `--segdiff <label> <volume>` (no values, no geometry; the other checks on);
   - `--merge-edits <new> <old> <edited> <out>`: at once, the edited volume where it differs from the old one, else the new
     one (`MRIapplyEdits(): copying <n> from man to new`), written; the writer's status (252 for a file that cannot be made). FS-2102.
2. `ERROR: need to spec volume 1` (then `2`), status 1. With `--debug` the report of step 9. The call as it was given (`mri_diff a.mgz b.mgz `, a blank at its end). The log file, if there, is
   deleted (`ERROR: could not delete <..>`, status 1).
3. Volume 1's name ends in `.m3z` or `.m3d`: step 8 (volume 2 of another kind: `Input files <..> and <..> are different types`, status 1).
   Else both volumes are read (status 1 when one does not).
4. The checks, in this order; each difference prints its lines, writes the log anew and ends the program with its status;
   with `--no-exit-on-diff` the rest is done and the last difference's status is given.
   - size (always, always the end): `Volumes differ in dimension`, `v1dim <w> <h> <d> <frames>`, `v2dim ..`; 101;
   - voxel sizes: any |difference| (`float`) above the threshold: `Volumes differ in resolution`, `v1res <%f x3>`, `v2res ..`,
     `diff ..`; 102;
   - flip angle, TR, TE, TI equal: `Volumes differ in acquisition parameters`, `v1acq fa=%f tr=%f te=%f ti=%f`, `v2acq ..`; 103;
   - the scanner voxel-to-RAS matrices, row by row: the first element (each one, without the end) more than the threshold apart: `Volumes differ
     in geometry row=<r> col=<c> diff=<%f> (<%g>)`; 104;
   - voxel type: `Volumes differ in precision <t1> <t2>`; 105;
   - values: step 5; 106;
   - `--segdiff`: step 6 (no status);
   - orientation (three letters): `Volumes differ in orientation <o1> <o2>`; 107;
   - `--diff-ctab`: step 7; 202 (never the end by itself).
5. Values, in the order column, row, slice, frame. d = v1 - v2. A value with |d| above the threshold counts (with `--verbose`: `diff
   <count %6d> <%12.8f d> at <c> <r> <s> <f>  <%g v1> <%g v2>`). The measure m: |d| (d with `--no-absdiff`), `--diffabs`: ||v1| - |v2||,
   `--diffpct`: 100 d / ((v1 + v2) / 2), the later one winning. `--diff`'s volume (`float`): m, or with `--rss` one frame of the
   root of the summed d². `--diff_label_suspicious`'s: v1 where m is 0, else 999. The largest m, the first one met (FS-2098: the search starts from the first voxel's `|v1 - v2|`, whatever the measure is, so with `--diffpct`, `--diffabs` or `--no-absdiff` a larger one may never be found; a percentage of two zeros, 0 / 0, is never the largest).
   With `--debug` `maxdiff <%f> at ..`; `--ssd`: `<%f> sum of squared differences`; `--rms`: `<%f> root mean squared differences`, the root of the
   sum of d² of all values over the number of values that are 0 in neither volume (kept); always `diffcount <n>`. The volumes
   written (FS-2088: the comparison goes on, and the status is 1 at the end). `--avg-diff`: the mean of m (of the roots
   with `--rss`) as `%f`, in its file (FS-2100, FS-2088: a file that cannot be made crashes, status 139, whether the volumes differ or not). A largest above the threshold: `Volumes differ in pixel data`, `maxdiff <%12.8f> at
   <c> <r> <s> <f>`; and with a count not above `--count-thresh`: `But diff count does not exceed diff count thresh <n>`, no difference.
   A complex volume: its real part, `--diff-imag` its imaginary part (`Compare imaginary units ...`).
6. `--segdiff <l>` (every frame counts, and the output has as many; one label is looked for among the values cut to whole numbers, label -1 compares them as they are): an empty line, `Computing difference for label <l> ...`, an integer volume (3 in both, 1 in the first, 2 in the second, 0), an
   empty line, `Diff on label <l>`, `<n>  identical`, `<n>  only in first`, `<n>  only in second`, `<b> - <a> = <b - a> difference (second-first)` (a, b: the
   label's voxels in each). Label -1: `... for all labels ...`, the first volume's value where the two differ; `Diff:`, `<n>  identical`,
   `<n>  different`.
7. An empty line, `Diff embedded colortables ...`; a table missing: `[INFO] No colortables to diff`; other counts: `[WARN] colortab number of entries
   (<a> and <b>) do not match. First <n> entries will be compared.`; an entry in one only, another name, or else another colour or opacity
   counts, with `--verbose` a line: `[INFO] differ at entry <%5d>, colortable #<1|2, the one without it> has no entry`; `..., label name (<n1>) vs (<n2>)`; `..., RGBi (<r>, <g>, <b>, <a>)` and,
   35 blanks in, `(<the second's>)` (a the opacity, 255 less the file's number). `****** Found <n> differences between color tables` or `****** No difference found!`.
8. Morphs: `Diff MGH_MORPH <1> and <2> using threshold = <%.10f>` (FS-2101: one that does not read, status 139 after the reader's message, or without one where the file is not there), then the reader's own lines for each (`specs/freesurfer-io.md` §142: `setting orig areas to linear transform determinant scaled <%2.2f>`, the spacing's cube over the affine's determinant). `--log` writes nothing for morphs, and the volumes' names in the geometries are not compared. (A morph as volume 2 of a volume is read as one: three frames, 101.) Said, without a status: `Dimensions differ: (<w> x <h> x <d>) vs (..)`,
   `Spacing differ: <a> vs <b>`, `exp_k differ: <%.2f> vs <%.2f>`. Over the grid they share (x, then y, then z), five things of each node are compared, with `--verbose` a line each (`x3` here: the three numbers with a blank between, no comma): its original place, `(origx, origy, origz) differ at (<%03d>,<%03d>,<%03d>): (<%.6f x3>) vs (<%.6f x3>)`;
   its place, any axis more than the threshold, `(x, y, z) differ at ...` the same way; its atlas node, `(xn, yn, zn) differ at ...: (<%d x3>) vs (..)`; its validity, `Invalid differ at ...: <%c> vs <%c>` (the flag as a character: a byte 0 or 1); its label, `Labels differ at ...: <a> vs <b>`. Then for each kind that was met
   `(origx, origy, origz) diff counts = <n>`; `(x, y, z)             diff counts = <n>` and, 22 blanks in, `max diffx = <%.6f>, max diffy = .., max diffz = ..`; `(xn, yn, zn)          diff counts = <n>`; `invalid flag          diff counts = <n>`; `label flag            diff counts = <n>`; without `--verbose`
   `use --verbose to print the details`. Then `Status differ:  <a> vs <b>` (two blanks; 1 or 0: whether the file has labels); `image VOL_GEOMs differ:`, `<file> geometry:` and the volume's lines for each file (`valid = 1  # volume info valid`, `filename = ..` and on: a transform file's form), the same with `atlas`; `Types differ: <a> vs <b>`;
   the affine matrices: each element more than `--geo-thresh` apart: `m_affine matrix differ in geometry row=<r> col=<c> diff=<%f> (<%g>)`, `v1 m_affine (det = <%.3f>) ----------`, the matrix, `v2 m_affine (det = <%.3f>) ---------`, the matrix (the first one ends the program), or a
   matrix in one only (`<file> doesn't contain m_affine matrix`); neither: nothing. Each of these but the first three: 201.
9. **The log** (`--log`), written anew at each difference of step 4 but `--segdiff` and the tables, so the last one's stands: an empty line; `8.2.0`; `mri_diff`; `FREESURFER_HOME <it>`; then names filled with blanks to ten characters, and their values: `cwd`, `cmdline` (the call, a blank at its end), `timestamp`, `sysname`, `hostname`, `machine`, `user`, `v1`,
   `v2`, `pixthresh`, `resthresh`, `geothresh` (`%f`), `checkres`, `checkacq`, `checkpix`, `checkgeo`, `checkori`, `checkprec`, `absdiff`, `diffabs`, `diffpct`, `rss`, `ssd`, `rms` (0 or 1), `logfile`. Then the difference's own lines as printed, `Volumes differ in ...` **last**, without the sizes' `diff` line; for the geometry `v1 vox2ras ----------`, the matrix, `v2
   vox2ras ---------`, the matrix, `Volumes differ in geometry vox2ras r=<r> c=<c> <%f>`; for the values `maxdiff ...`, `Volumes differ in pixel value`, `diffcount <n>` (also when the count does not exceed its threshold). A matrix is four rows, each number as `% .5f` (a blank where a plus sign would stand), two blanks between, `;` at each row's end. A log that cannot be made: `ERROR:
   could not open <..>`, status 1, after the difference was printed. `--debug` prints the same report before the call's line (never asked of an official program).

## 6. Validation plan

- `validation/investigations/freesurfer-small-scripts-probe/` (open): 158 calls of the five programs on made volumes, transforms, points and small morphs (24 of `mri_diff`, relay 58), with FreeSurfer's answers as tables, and the tool that asks a candidate the same. `validation/probes/fs-longitudinal/`'s cases are the replica's (closed).
  A clean room adds random command lines, against the official programs. (The morph's file that `cases_longitudinal.py` makes is `specs/freesurfer-mri-ca-register.md` §3.5's.)
- Real data: section 3 and 5 on a recorded head's `norm.mgz`, `nu.mgz`, `aseg.mgz`, its morphs; section 4 on a subject with edits.
- The volumes and texts are identical with `reproduce`; times and memory are the machine's.
