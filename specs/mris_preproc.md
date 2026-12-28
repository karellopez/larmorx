# `mris_preproc` (FreeSurfer 8.2.0): behaviour spec

Status: complete (relay 56 of the spec writer, 2026-12-27; there is no replica yet). A `tcsh` script; behaviour, messages and the calls it makes, for the clean room (`larmorx-fs-cortex`), which works from this file, the
called programs' specifications (`specs/mri_surf2surf.md`, `mri_vol2surf.md`, `mri_concat.md`), `freesurfer-small-scripts.md` (`fname2stem`) and black-box runs of the official script only.

It gets a group analysis ready: one map of each subject (a surface measure such as the thickness, or a volume) taken to a common surface (`fsaverage`), smoothed, and put one behind the other in one file, one frame a subject (or their mean, or the differences of pairs), for `mri_glmfit`. Not in recon-all's default run nor fMRIPrep's. Only `recon-all -qcache` calls it itself, once for each hemisphere and measure (`--s <s> --hemi <h> --meas <m> --target <t> --out <h>.<m>.<t>.mgh [--surfdir <dir>]`; the widths by `mri_surf2surf` afterwards).

Lines are on standard output unless said otherwise; every `ERROR: ` line ends the script with status 1.

## 1. The command line

No argument: the usage (an empty line, `USAGE: mris_prepoc`, so spelled, ...), status 1. An argument with `--help` anywhere in it: the usage, `Version: mris_preproc <version>` and the help, status 1; with `--version`: `mris_preproc <version>`, status 0. (Run the official script for the texts.) Options in order, case as shown; a later one wins but where lists grow:

| Option | Effect (default) |
|---|---|
| `--s`, `--subject <s>` | one more subject |
| `--f <file>`; `--fsgd <file>`; `--qdec <file>`; `--qdec-long <file>` | more subjects: every word of the file; the second word of each line whose first is `Input`; the first word of each line but empty ones, `fsid`'s and those that begin with `#` (carriage returns count as line ends); likewise `<first>.long.<second>`. The words are taken exactly (`Input`, `fsid`). Not there: `ERROR: cannot find <file>`. Carriage returns in the files of `--f` and `--fsgd` stay in the names (FS-2373) |
| `--meas <name>` | the measure `<subject>/<measdir>/<srchemi>.<name>`, read as a curvature file (`--sfmt curv`) |
| `--measdir <dir>`; `--surfdir <dir>` (`surf`) | its folder (`--surfdir`'s); the surfaces' and the cache's folder |
| `--label <name>` | the same from the folder `label`, no format given, the method `nnf`, no `--jac` so far. (Each of these options sets these things as it is read: a later `--srcfmt`, `--measdir` or `--jac` counts) |
| `--area <surface>`, `--tal-xyz <surface>` | a surface's areas (`--jac` turned on as it is read), its MNI305 places (FS-2394); one of the two, the last named; no `--sfmt` is passed on with them |
| `--is`, `--isp <file>` | one more file of values, in the subjects' order (must be there); `--srcfmt <f>` its format |
| `--iv`, `--ivp <volume> <registration>` | one more volume with its registration (both must be there: `ERROR: cannot find <file>`), **and the registration's subject as one more subject** |
| `--sf <file>`, `--df`, `--sd <file>`, `--analysis`, `--a <name>`, `--contrast`, `--c <name>`, `--map <name>` (`ces`), `--offset`, `--cvar` | volumes of FS-FAST's sessions (§2). `--cvar` makes the map `cesvar`; `--offset` the map `h-offset`, with no contrast (the path then holds an empty one: `<analysis>//h-offset`); a `--map` after either replaces it |
| `--cache-in <name>` | values made before: `<subject>/<surfdir>/<srchemi>.<name>.<mgh or mgz>` on the target already |
| `--hemi <h>`; `--srchemi <h>`; `--trghemi <h>` | both hemispheres; one of them |
| `--target <s>` (`fsaverage`) | the common subject; when its name does not begin with `fsaverage`, **the source's registration becomes `<s>.sphere.reg`** |
| `--surfreg <r>`; `--srcsurfreg <r>`; `--trgsurfreg <r>` | the registrations (`sphere.reg`) |
| `--jac`; `--no-jac`; `--dual-hemi`; `--no-hash` | passed on; `--no-jac` also keeps the automatic one away (§3) |
| `--fwhm`, `--fwhm-targ <mm>`; `--niters`, `--niters-targ <n>`; `--fwhm-src <mm>`; `--niters-src <n>` | smoothing on the target, at the end; on the source |
| `--cortex-only`, `--smooth-cortex-only`; `--no-cortex-only`, `--no-smooth-cortex-only` | only the cortex's label (on) |
| `--projfrac <x>`; `--projfrac-max <a> <b> <step>`; `--projfrac-avg <a> <b> <step>`; `--no-mask-non-cortex` | for volumes: where between the surfaces (FS-2395); without the cortex's label |
| `--etiv` | each value over the subject's intracranial volume |
| `--mean`; `--std`; `--paired-diff`; `--paired-diff-norm`, `--paired-diff-norm1`, `--paired-diff-norm2`; `--no-prune` | what is made of the subjects (§4) |
| `--xhemi`; `--xhemi-only` | each subject and its mirrored self `<s>/xhemi` (for `rh` the mirrored one first); the mirrored one alone |
| `--o`, `--out <file>` | the output: `mgh`, `mgz`, `nii`, `nii.gz`, `img` (`fname2stem`'s list): `ERROR: format for <file> not recognized` (`/x.mgh`, a name in the root folder: `Division by 0.` first, FS-2084) |
| `--cache-out <name>`; `--cache-out-only <dir>`; `--cache-out-update <dir>` | each subject's map kept; only that, in this temporary folder; only the missing ones, in `<dir>/tmp.mris_preproc.<process>` (each of the two prints `tmpdir <dir>`) |
| `--mgz`, `--mgh` | the format of the files between (`mgh`) |
| `--tmpdir <dir>`; `--cleanup`; `--nocleanup` | the temporary folder (`<output's folder>/tmp.mris_preproc.<process>`); removed at the end (yes) |
| `--log <file>`; `--nolog` | the log (`<output without its ending>.mris_preproc.log`; without an output `mris_preproc.<surface or volume>.<trghemi>.log`) |
| `--reshape`; `--synth`; `--dontrun` | passed on; noise in place of the values; the calls printed only |
| `--SUBJECTS_DIR <dir>` | |

A value missing: `ERROR: flag <option> requires one argument` (`two arguments`, `three arguments`); unknown: `ERROR: flag <option> not recognized`. `--debug` shows the shell's lines.

**The checks**, in this order: FS-FAST's (§2); `ERROR: do not use both --f and --iv ` (also `--f and --fsgd `, `--iv and --fsgd `; the group files of `qdec` count as `--fsgd`); `ERROR: no subjects specified`; `ERROR: no source hemi specified`; `ERROR: no  hemi specified`; `ERROR: no output specified` (not with `--cache-out-only` or `-update`); `ERROR: cannot find <SUBJECTS_DIR>`; `ERROR: cannot find <target> in <SUBJECTS_DIR>`; `ERROR: no input specified`; `ERROR: cannot use both surface and volume sources`; `ERROR: can only use projfrac with volume-based sources`;
`ERROR: cannot specify both --mean and --std`; `... --meas and --is` (also said of `--cache-in` with `--is`); `... --meas and --cache-in`; `ERROR: number of input volumes (<n>) does not equal number of subjects (<m>)`; `ERROR: number of input surfaces (<n>) does not equal number of subjects`; `ERROR: need an even number of subjects with --paired-diff` (of `--paired-diff` alone, not of its `-norm` forms, and not with `--xhemi`); then `nsubjects = <n>` (the mirrored ones counted), and for each subject `ERROR: cannot find <its folder>`, `ERROR: cannot find <its measure>` (with a cache the name with its ending), `ERROR: subject mismatch for input <n> (<registration's> vs <s>)`; then
`ERROR: cannot specify both --fwhm-src and --niters-src`; `... --fwhm-targ and --niters-targ`; `ERROR: cannot specify --projfrac and --projfrac-max`, `--projfrac and --projfrac-avg`, `--projfrac-max and --projfrac-avg`. A measure `area`, `area.mid`, `area.pial` or `volume` without `--no-jac`: `INFO: turning on jacobican correction` (so spelled).

## 2. FS-FAST's sessions (`--sf`)

`ERROR: cannot find SessDirFile <file>` when `--df` is read. `ERROR: need to specify --analysis with --sf`; `ERROR: cannot specify both --offset and --contrast`; `ERROR: need to specify --contrast or --offset with --sf`. The analysis' `<analysis>/analysis.info` (`ERROR: cannot find <file>`): the word after `fsd`. The sessions: `getsesspath -sf <file> [-df <file>]`; none or an error: the call and its answer, status 1. For each: the map `<session>/<fsd>/<analysis>/<contrast>/<map>` with the first ending that exists of `mgh mgz nii nii.gz bhdr img w` (`ERROR: could not determine file for <stem>`; with `FSF_OUTPUT_FORMAT=nii.gz` that one before `nii`), the registration `<session>/<fsd>/register.dat`
(`ERROR: cannot find <file>`), its subject. Subjects given too must be the same, in order: `ERROR: number of subjects does not equal the number`, `  of input fsfast sessions`; `ERROR: <n> mismatch: <s> vs <registration's>`.

`getsesspath`, as seen from outside: the sessions are the words of the `--sf` file, the folders to look in those of `--df` (without it the current folder), each with its links followed. `ERROR: <file> does not exist`; `ERROR: path <folder> does not exist`; `ERROR: no sessions specified`; for each session `ERROR: cound not find session <s>` (so spelled), or `ERROR: found multiple sessions  for <s>` and the places; `ERROR: <place> is specified multiple times`; else all the places found, which the script prints with single blanks. A map with several endings: `WARNING: multiple formats found for <stem>`,
`  USING: <file>` on standard error, and the first is taken. Two lines `fsd` in `analysis.info`: the shell's own `set: Variable name must contain alphanumeric characters.`, status 1.

A registration's subject (`reg2subject`): a file whose name ends in `.lta` (any case): the second word of every line whose first word is `subject`; any other: every word of the first line. FS-2374: some `.lta` files crash the program that is asked first whether it is one.

## 3. The run

1. The output's ending `.img`: `INFO: output detected as analyze, turning on reshaping`; `.nii`, `.nii.gz`: `INFO: output detected as nifti, turning on reshaping` (`--reshape`; the line only where that was not given). With `--cache-out-only` or `-update` neither the line nor the folder is made, and the log's name is the one without an output, whatever `--o` says. Its folder is made (`ERROR: creating <dir>`). `tmpdir is <dir>`, the current folder, the folder made. A log that is there (not one named by `--log`, which is added to) is moved to `<log>.bak`. `Log file is <log>`.
2. From here everything goes to the log too: the date; `setenv SUBJECTS_DIR <dir>`; `cd <current folder>`; the script and its arguments; an empty line; `uname -a`; the version; the build's stamp; `tmpdir is <dir>`; `Src <srchemi> <registration>`; `Trg <trghemi> <registration>`; an empty line.
3. **Each subject** `n` of `N`: two empty lines (every pair of them in this section is one `echo` with three line ends), 51 `-`, `#@# <n>/<N> <subject> <date> --------------`.
   a. `--etiv`: the ninth word (commas taken away) of the line with `EstimatedTotalIntraCranialVol` in `stats/aseg.stats` (`ERROR: cannot find <file>, needed for --etiv`), `<subject> ETIV = <n>`. (That error goes to standard output only; FS-2394's to the log too. The line `ETIV` stands also before a subject that b. passes over.)
   b. `--cache-out-update`: a subject whose cached file is there is passed over (FS-2397), without a word.
   c. `--cache-in`: the cached file is the map (`ERROR: cannot find cached file <file>`), without anything done to it: no `--etiv`, no registration, no source smoothing.
   d. A volume: `mri_vol2surf --src <volume> --srcreg <registration> --hemi <srchemi> --out <tmp>/subjsurfvals.<format> [--projfrac <x>] [--projfrac-max <a> <b> <step>] [--cortex] [--srcsynth -1] <--reshape or --noreshape>`; its output is the source.
      A measure: `ls -l` of its file. A file of `--is`.
   e. `mri_surf2surf [--mapmethod nnf] --srcsubject <s> --srchemi <h> --srcsurfreg <r> --trgsubject <target> --trghemi <h> --trgsurfreg <r> [--dual-hemi] [--div <ETIV>] --tval <tmp>/<s, each / a point>.<n>.<format> --sval <source> (or --sval-area <surface>, --sval-tal-xyz <surface>) [--jac] [--sfmt <format>] [--synth] [--fwhm-src <mm>] [--nsmooth-in <n>] <--reshape or --noreshape> [--nohash] <--cortex or --no-cortex>`. No empty lines after it.
   f. `--cache-out <name>`: the map smoothed on the target, `mri_surf2surf --hemi <trghemi> --s <target> --sval <map> --tval <cache> [--fwhm-trg <mm>] [--nsmooth-out <n>] <--reshape or --noreshape> <--cortex or --no-cortex>`, or without smoothing `cp <map> <cache>`; the cache `<subject>/<surfdir>/<trghemi>.<name>.<format>`, between two hemispheres `<trghemi>.<srchemi>.<name>.<format>`. Two empty lines (only here).
   Every call is told first: 23 `-` and the call. A call that fails ends the script, status 1 (the temporary folder stays). What a call writes on either stream goes to standard output and to the log, `Segmentation fault` too. **A log that cannot be written** (`--log nowhere/x`): `tee: <log>: <why>` on standard error once for each `echo` (a pair of empty lines is one), and the script ends with status 1 behind the first call (with no call at all behind `rm -r`).
4. Two empty lines. Unless only the cache is asked for: `mri_concat <the maps> --o <output> [--paired-diff --prune] [--paired-diff-norm --prune] [--paired-diff-norm1 --prune] [--paired-diff-norm2 --prune] [--mean --prune] [--std --prune] [--no-prune]` (each asked for, in this order; so `--mean` with `--no-prune` gives `--mean --prune --no-prune`), two empty lines; then **the smoothing of the result**, the call of f. with the output as source and target, two empty lines.
5. The cleaning: `Cleaning up`, the 23 `-`, `rm -r <tmp>` (with `--dontrun` too). The date, `mris_preproc done`, status 0.

## 4. What it computes

Everything is the called programs'. The order matters: resampling (`mri_surf2surf`'s `nnfr`, the cortex's label as mask on both surfaces), the subjects put together (a vertex that is 0 in one of them 0 in all, only where `--prune` is given), then the smoothing on the target inside its cortex's label. `--fwhm` with `--cache-out` smooths the cached files and the result, each once. A mean or a standard deviation is smoothed after it is made.

A clean room needs no temporary files: it hands the maps over in memory; the calls' own lines stay (they are part of the output and the log).

## 5. The defects

- FS-2394: `--area` and `--tal-xyz` always end with `ERROR: cannot find <subject>/surf/<srchemi>.` (a measure without a name is looked for). Default: they work as the usage says.
- FS-2395: `--projfrac-avg` has no effect (the volume is sampled on the white surface, status 0), and `--projfrac-max` always ends with `ERROR: --projfrac-avg flag needs 3 arguments`. Default: each is passed on.
- FS-2396: **the folder of `--tmpdir` and of `--cache-out-only` is removed at the end with everything it held before** (the usage says of the first: "Implies --nocleanup"). Default: only what the run made is removed, noted. **(observed**: a file of the user's in either folder is gone after the run**)**
- FS-2397: `--cache-out-update` looks for the cached file without its ending and so makes every one again. Default: with it.
- FS-2373: a carriage return at the end of a line of `--f`'s or `--fsgd`'s file is a part of the subject's name (`ERROR: cannot find <SUBJECTS_DIR>/<s>` with an unseen character at its end). Default: taken away, as `--qdec` does.
- FS-2374: an `.lta` whose first line that is no comment names the subject crashes the program that looks whether it is one: `Segmentation fault` on standard error, and the first line's words are taken for the subject. Default: the subject the file names.
- FS-2375: `--xhemi` with `--iv` or `--sf`: `ERROR: subject mismatch ...` or `irplist: Subscript out of range.`; with `--is`: files are taken for the wrong subjects, then `isplist: Subscript out of range.` (the lists of files are not doubled with the subjects). Default: an error, status 1, before anything is computed.
- FS-2398: `--label <name>` does not find `<srchemi>.<name>.mgz`, which the usage promises (an earlier check wants the name as it is). Default: found.

## 6. Validation plan

`validation/investigations/freesurfer-mris-preproc-probe/compare.py` (open; its README): 101 calls, every option, message and refusal, on made subjects of 642 and 2,562 vertices (FS-FAST's sessions only their refusals); calls drawn at random (`--random <n>`). Each statement above was read beside these calls' output **(observed)**. Speed: the script spends its time starting programs; a subject's map takes `mri_surf2surf`'s.
