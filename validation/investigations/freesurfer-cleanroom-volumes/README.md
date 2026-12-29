# FreeSurfer's volume programs: the clean rooms' questions to the official programs

Tools of the clean-room implementers of `crates/larmorx-fs-volumes`. They run FreeSurfer 8.2.0's programs
(`<workspace>/oracles/freesurfer-8.2.0`) and never open them. The checks that decide a program are the parity
suites (`python -m larmorx_validation parity freesurfer-file-names`); what is here asks a question outside them.

| Script | What it shows | How to run it |
|---|---|---|
| `names.py` | what FreeSurfer's `getfullpath` answers to any name, in a folder whose files have blanks, patterns and backslashes in their names, and larmorx's two answers beside it; `random` compares seeded names made of such pieces | `scripts/orchestration/boxed.sh 2 python -P validation/investigations/freesurfer-cleanroom-volumes/names.py show 'a b' '~/x'` |
| `labels.py` | the names of FreeSurfer's structure labels, as the official `mri_info` prints them for volumes whose frames hold every label from -200 to 20,000: 328 names, `crates/larmorx-fs-volumes/src/label_names.txt` | `scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-volumes/labels.py` |
| `info_time.py` | the time of `mri_info` beside FreeSurfer's (`results/info-time.json`) | `scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-cleanroom-volumes/info_time.py <head>/mri target/release/larmorx` |
| `ants_time.py` | the time of `AntsN4BiasFieldCorrectionFs` and `AntsDenoiseImageFs` on recon-all's calls, on 1, 4 and 8 threads, beside FreeSurfer's (`results/ants-time.json`) | `scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-volumes/ants_time.py <head>/mri target/release/larmorx` |
| `segstats_time.py` | the time of `mri_segstats` on recon-all's `aseg.stats` and `wmparc.stats` of a recorded head, on 1, 4 and 8 threads, beside FreeSurfer's (`results/segstats-time.json`); every table must be the recorded one | `scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-volumes/segstats_time.py <recorded head> target/release/larmorx [--only-larmorx]` |
| `writers_time.py` | the time of the programs that write (`lta_convert`, `mri_add_xform_to_header`, `mri_make_uchar`, `mri_mask`, `mri_edit_wm_with_aseg`, `mris_calc`, `mri_pretess`, `mri_binarize`) on recon-all's calls, beside FreeSurfer's (`results/writers-time.json`, which the records show) | `scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-volumes/writers_time.py <recorded v8 head>/mri target/release/larmorx` |

**What the suites added to the specs** (observed 2026-12-22, relay 6; `parity/freesurfer_*.py` holds a line of each):

- `lta_convert`: the size to conform to is 1 mm until an option gives one (so `--srcconform` alone conforms to it);
  comments of ITK's text are skipped only at the start of the file or after another comment; the numbers a reader did not
  read keep their column's value of the row before; `errno` is "Invalid argument" after the first `perror` of a program
  that had written nothing on standard error, and "Numerical result out of range" after a number beyond a `float`'s range.
- `mri_binarize` (relay 7): `--match` may have no value; `--frame-and` sets the minimum at once; with `--replaceonly` a
  later pair meets the number an earlier one gave, not what the voxel's type makes of it; the nearest value of
  `--replace-nn` goes through an `int`; the erosions by neighbours change the first frame only.
- `mri_pretess` (relay 7): any number of version options alone ends with exit status 0.
- `mri_edit_wm_with_aseg` (relay 8; `seeded.py`): the search for paths trims the cortex of either side by its own
  amygdala; it never ends on some labels that are not bytes (FS-1740); the line `changing label ...` comes with all four
  fills beside an inferior lateral ventricle; of numbers between the labels, a voxel's own label is the number cut, while
  the searches along a line, the windows and the diagonal neighbours ask for the label exactly; `-keep` after `-keep-in`
  changes nothing.
- `mris_calc` (relay 8): `size` writes no file; the least and the largest value's index is -1 where the first value is
  no number; after `Reading label...` comes `ok` even when the label cannot be read.
- `mri_concat` (relay 9): `--gmean <g>`'s matrix has a row for each frame of a group and refuses a count that `g` does not
  divide (`ERROR: --gmean, Ng must be integer divisor of Ntotal`, exit status 1); `--mean-div-n` divides without a message and apart
  from `--mul`; `--max-index-prune` takes a voxel of NaNs for one without a value; `--paired-*` crashes where a step before it left
  an odd number of frames (FS-1742); `--mul`, `--div` and `--max-index-add` with a sign alone take 0, `--tar1` with a word 1.
- `mri_segstats` (relay 9): label 0's corrected volume also takes from border voxels whose neighbour label it is though none
  of their six neighbours is 0 (the places of FreeSurfer's list of neighbours left empty hold 0); `--reg` and
  `--regheader` put the input into a volume of the segmentation's type (FS-1741); `--sfavg` alone is no output; the old
  table's headers name `StructName` without a colour table too, and `SNR` only with an input; a voxel of `--vox` outside
  the volume leaves the segmentation 0; without a subject the names begin with `(null)` though `SUBJECTS_DIR` is set.
- `mri_normalize -surface` (relay 13): inwards from a T2-weighted image's edge the walk takes the strongest change of the
  points it passes along the first of the two directions only, and goes on while it is at most 10 mm deep; `-min_dist` is a
  `float`; `-r` with `-surface` writes over the files it names (FS-1746); `-interior` without a segmentation divides the input by
  the field so far.
- `mri_vol2vol` (relay 13): `--downsample` counts as given only when its first factor is not 0; the crop's voxel sizes are divided
  in double precision and its volume has a new volume's scan parameters; `--crop` and `--soap` with `--disp` and no `--o` crash
  (FS-1747); `--soap` with a count below 0 still does the first step.
- `mri_mask`: `-lh` and `-rh` together take both hemispheres' labels; `-BBEQ`'s pad is stored in the first of the six
  pads; `-crop-crs c r s` prints `c c r`; `-VERSION` prints the version alone; with FS-1135 `MRIfree`'s message comes once.

**What `names.py` added to `specs/getfullpath.md`** (observed 2026-12-22, about 15,000 names; the suite holds one
name of each rule):

- A value of `set` is matched against the files by itself and may become several words, all kept in the variable
  (`d1/*`: every match); only the words split at blanks become other assignments. `(` alone starts a list that ends at
  `)` alone (`set: Missing ')'.` without one).
- `name[n]=value` takes a number only: a range or `*` is a `Subscript error`, no digits are 0 (out of range), `(` as
  its value a `Syntax Error`; the variable's existence is asked before the value is read, several matches become one
  word with blanks.
- A leading `^` makes each piece that is a pattern name the files it does not match.
- `~user` ends at `/` or `:`; `~:x` is the home folder followed by `:x`.
- The test `if(! -e $dirname)` finds an existing folder whatever its name; when it does not exist and its name is an
  operator (`%`, `<...`, `>...`, `==`, `!`, `(`, `^`, `+`, `-`, ...), `if: Missing file name.`. A second word that is
  an operator is one: after it nothing is 0 or the value itself (`&&`, `==`, `=~`, `<`, `<=`, `&`, `*`: false; `!=`,
  `!~`: true; the others keep the test's value).
- `dirname --` + `=x`: the ambiguity message; with `-z` only the first name is read.

**`white_time.py`**: the time of recon-all's calls of `mri_normalize` and `mri_segment` on a recorded head, on 1, 4 and 8
threads, by FreeSurfer's programs and larmorx's (`results/white-time.json`):

    scripts/orchestration/boxed.sh 8 python -P validation/investigations/freesurfer-cleanroom-volumes/white_time.py \
        <a recorded head's mri folder> target/release/larmorx

**`fill_time.py`**, **`watershed_time.py`** and **`cc_time.py`**: the same for recon-all's calls of `mri_fill`, `mri_watershed` and `mri_cc`
(`results/fill-time.json`, `results/watershed-time.json`,
`results/cc-time.json`), with the same arguments.

**`watershed_heads.py <count> <seed>`**: `mri_watershed` on recorded heads changed by chance (a shading, noise, a lesion, no neck, another
place, another brightness or kind), each with a line drawn for it, FreeSurfer's program beside larmorx's in both modes; `--without-fluid`: a
brain in something brighter than any fluid (5 GB for FreeSurfer's program).

**`watershed_order.py <larmorx>`**: FS-1853, the brains of the recorded heads' scanner files with the transform that belongs to them, beside the conformed
volume's (Dice): FreeSurfer's product of the two matrices 0.77 to 0.96, larmorx's default 0.994 to 0.999.

**`convert_time.py`**: the same for `mri_convert`, and with `mri_vol2vol` after the arguments for that program: recon-all's
and fMRIPrep's calls and the slowest options (`results/convert-time.json`, `results/vol2vol-time.json`).

**`planes.py`**: what `mri_fill` does without a segmentation, by volumes made so that FreeSurfer's answers tell its steps
(2026-12-24): the row at which it looks for the pons (`pons`), the voxels it fills where a half touches itself by an edge or a
corner (`touching`), whose turn it is where both halves claim a voxel (`turns`):

    scripts/orchestration/boxed.sh 10 python -P validation/investigations/freesurfer-cleanroom-volumes/planes.py \
        pons 400 1000 target/release/larmorx

**`cc_slices.py`**: what `mri_cc -a 0` does with each sagittal slice of white matter, by volumes of slices of chosen shapes
(`boxes`) or of heads (`heads`): it showed which slices FreeSurfer leaves whole and where its cut of the fornix starts, where
`specs/mri_cc.md` could be read in two ways:

    scripts/orchestration/boxed.sh 10 python -P validation/investigations/freesurfer-cleanroom-volumes/cc_slices.py \
        heads 1 6 target/release/larmorx

**`seeded.py`**: more seeded lines of a suite through larmorx's command, with a time limit for each run and the lines
that differ kept with their volumes; `paths` makes the volumes for the search of `mri_edit_wm_with_aseg` alone, `whole`
takes the segmentation from `mri_fill`'s, and a name is another of the suite's functions (`draw_inside`):

    scripts/orchestration/boxed.sh 10 python -P validation/investigations/freesurfer-cleanroom-volumes/seeded.py \
        freesurfer_edit_wm target/release/larmorx 80 7000 <scratch>/kept paths

**`coreg_time.py`** (relay 14): the time of `mri_coreg` in fMRIPrep's and recon-all's calls on recorded heads, both programs on 1,
4 and 8 threads (`results/coreg-time.json`); the two registrations are compared.

**`robust_time.py`** (relay 15): the time of `mri_robust_template` and `mri_robust_register` in sMRIPrep's, recon-all's and fMRIPrep's
calls on whole heads, both programs on 1, 4 and 8 threads, into `results/robust-time.json` (the records read it).

**`decided-libm/`** (relay 15): a small library with `cabs`, `csqrt`, `clog` and `acos` as larmorx has decided them (correctly rounded),
which the suites of `mri_robust_register` and `mri_robust_template` preload under FreeSurfer's programs: the square root and the logarithm
of a matrix go through them, and glibc's own last bits of these four are defined by no text (`docs/findings/`, GLIBC-07). `build.sh
<workspace>` makes it in `<workspace>/oracles/larmorx-decided-libm`; without it the suites run FreeSurfer's programs as they are, and some
lines differ in a last digit.

**`endless_outcomes.py`** (relay 14): how FreeSurfer's `mri_binarize --fix-vol-topo` ends on a volume that is one sphere already
(FS-1021). 400 runs of one line on one volume: 199 crashes, 149 of status 0, 30 of status 252, and 22 that did not end in 20 s; so
the suites count a run without an end there as one of that defect's answers.
