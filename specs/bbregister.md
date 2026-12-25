# `bbregister` (FreeSurfer 8.2.0): behaviour spec

Status: complete (queue item 3.5-34; track G relay 5, 2026-12-23). Written by the replica's author as the
spec writer: behaviour, conventions and messages, for the clean room (`larmorx-fs-cortex`), which works from
this file, the specs of the programs it runs (`specs/mri_segreg.md`, `fslregister.md`, `mri_coreg.md`, `mri_convert.md`,
`mri_surf2surf.md`, `lta_convert.md`, `mri_concat.md`, `mri_robust_register.md`) and black-box runs of the official
script only.

A script (tcsh) that registers a volume of a subject (a BOLD reference, a T2w image) to the subject's anatomy: one
frame taken, a first registration, then `mri_segreg` twice. fMRIPrep calls it for every BOLD series and sMRIPrep for the
T2w image (§6).

Conventions: a line "to the log" goes to standard output and to the log; a step is printed (its command line, to the log) and run, its two
streams to the log; a step that fails ends the script with status 1 and leaves the temporary folder. tcsh reads names again as
words: blanks and patterns in names are not supported by FreeSurfer (FS-1277).

## 1. The command line

Without arguments: `Usage: bbregister --s <subj> --mov <volid> --reg <regfile> --<contrast>`, `Help:  bbregister --help`, status 1. `-version` anywhere in the
arguments: `bbregister 8.2.0`, status 0 (FS-1274). `-h`, `-u`, `-help`, `--help`, `-usage`, `--usage`: the help (run it), status 1. `FREESURFER_HOME` must be set and hold `sources.csh` (by default larmorx asks for neither: FS-2023, `specs/mergeseg.md` §2).

| option | effect (default) |
|---|---|
| `--s <s>`, `--subject <s>` | the subject (after `--init-reg`, which sets it) |
| `--s-from-reg <r>` | the subject a registration names |
| `--mov <v>` | the volume |
| `--reg <r>`; `--lta <r>`; `--fslmat <m>` | the results: `register.dat`; LTA; FSL's matrix. `--reg` of a name in `.lta` is `--lta`; `--lta` alone also writes `<name without extension>.dat` |
| `--T1`, `--t1`; `--T2`, `--t2`, `--bold`, `--dti` | the contrast: white matter brighter; cortex brighter. Needed |
| `--abs` | cortex brighter, and pass 2 with `--penalty-abs` |
| `--init-coreg`, `--init-header` (`--regheader`, `--reg-header`), `--init-rr`, `--init-fsl`, `--init-spm` | the first registration: `mri_coreg` (the default); the scanner's coordinates; `mri_robust_register`; `fslregister`; `spmregister` |
| `--init-reg <r>` | the one given; its subject too |
| `--init-best`, `--no-init-best`, `--init-best-fsl`, `--init-best-spm`, `--init-best-header`, `--init-best-rr`, `--init-best-coreg` | §4 |
| `--init-reg-out <r>` | a copy of the first registration |
| `--int <v>` | an intermediate volume (§2) |
| `--coreg-dof <n>`, `--no-coreg-ref-mask`, `--coreg-ref-mask` | `mri_coreg`'s parameters (6, or those of `--9`, `--12`) and mask (used when the subject has `mri/aparc+aseg.mgz`) |
| `--fsl-dof <n>`, `--fsl-bet-mov`, `--no-fsl-bet-mov`, `--fsl-swap-trans`, `--spm-nii`, `--fsvol <name>` | for FSL's, SPM's and `mri_robust_register`'s (`brainmask`) |
| `--6`, `--9`, `--12` | the parameters |
| `--frame <n>`, `--mid-frame`, `--template-out <v>`, `--fwhm <mm>` | the frame taken, where it is kept, smoothed |
| `--gm-proj-frac <x>` (0.5), `--gm-proj-abs <mm>`, `--wm-proj-abs <mm>` (2), `--proj-abs <mm>` (both) | where the volume is read |
| `--surf <name>`, `--lh-only`, `--rh-only`, `--label <l>`, `--mask <lh> <rh>`, `--epi-mask`, `--no-epi-mask`, `--no-cortex-label` | the vertices |
| `--vsm <v>` (turns `--epi-mask` on), `--vsm-pedir <±1-3>` (2), `--vsm-reg <lta>`, `--vsm-mul <x>` | a voxel-shift map |
| `--include-zero-voxels`, `--no-include-zero-voxels` (FS-2054), `--target-volume <v>`, `--nearest`, `--trilin`, `--trilinear` | as `mri_segreg`'s |
| `--slope1`, `--slope2` (0.5), `--offset2` (0), `--brute1max` (4), `--brute1delta` (4), `--subsamp1` (100), `--no-brute2`, `--no-pass1`, `--nsub`, `--subsamp` (1), `--nmax` (36), `--tol`, `--tolf` (1e-8), `--tol1d` (1e-3), `--rand-init <x>`, `--no-save-cur-reg` | the two passes (§3) |
| `--initcost <f>`, `--rms <f>`, `--rms0 <f>`, `--init-surf-cost <b>`, `--init-surf-cost-only`, `--surf-cost <b>`, `--surf-con <b>`, `--o <v>` | reports |
| `--cost-fail <x>` | §5 |
| `--feat <dir>` | an FSL folder (§2) |
| `--sd <dir>`, `--threads <n>`, `--nthreads <n>` | the environment |
| `--tmp <dir>`, `--tmpdir <dir>` (kept), `--nocleanup`, `--no-cleanup`, `--cleanup`, `--clean-up`, `--nolog`, `--debug` | the run |

A value missing: `ERROR: flag <flag> requires one argument`, status 1 (`--mask`: `two arguments`; `--target-volume`: tcsh's `argv: Subscript out of range.`). A file that is not there (`--mov`, `--int`,
`--vsm`, `--vsm-reg`, `--init-reg`, `--s-from-reg`, `--label`, `--mask`, `--feat`): `ERROR: cannot find <name>`, status 1, at once. Unknown: `ERROR: Flag <flag> unrecognized.` and the arguments, status 1.

Checks after all options, status 1: `ERROR: must spec a subject id`; `ERROR: cannot find <s> in <SUBJECTS_DIR>` (not with `--target-volume`); `ERROR: must spec an movput vol`; `ERROR: you must specify a contrast.` and two lines;
`ERROR: must supply --init-surf-cost with --init-surf-cost-only`; `ERROR: must spec an output reg file (using either --reg or --lta)`; `ERROR: cannot --frame AND --mid-frame`; `ERROR: must spec an init method`; `ERROR: cannot spec an init method with
--init-best`; `ERROR: must use more than one init method with --init-best`. The environment's `BBR_TEST_TOLERANCE` sets both tolerances of pass 2 (an empty line, `WARNING: using BBR_TEST_TOLERANCE <x>`, an empty line, two
seconds; before `tmp <folder>`).

**The ways to begin, given several times**: each of `--init-coreg`, `--init-header`, `--init-fsl`, `--init-spm`, `--init-rr` and `--init-reg` takes the others' place, so the last one counts, but `--init-header` and `--init-reg` leave an `--init-rr` before them on: both run then. `--init-reg` of an `.lta` that names no subject empties the subject (`ERROR: must spec a subject id`, unless `--s` follows).
With `--init-reg` an `--int` is not looked at. `--init-fsl` and `--init-spm` where FSL or SPM is missing: `fslregister` and `spmregister` end with status 0 and leave the headers' registration, so the script goes on without a word (their defect).

`OMP_NUM_THREADS` becomes `FS_OMP_NUM_THREADS`'s value, or 1: without that variable or `--threads` everything runs on one thread, whatever `OMP_NUM_THREADS` said before.

## 2. Before the passes

The temporary folder `<the result's folder>/tmp.bbregister.<process>` is made (its parents too), `tmp <folder>` printed. The log is `<the result's folder>/<its name without .dat or .lta>.log` (`./out.log` for a bare name); one that is there is first renamed `.old`. `Log file is <log>`, then in the log only
`Logfile for bbregister`, then to the log the date, an empty line, `setenv SUBJECTS_DIR <dir>`, `cd <folder>`, the script and its arguments, an empty line, the version, `uname -a`, `FREESURFER_HOME <dir>`.

1. `mri_convert <mov> <tmp>/template.mgh [--frame <n>] [--mid-frame]` (or `--template-out`'s name). With `--fwhm`: `Smoothing template by <mm>`, `mri_fwhm --so --fwhm <mm> --i <template> --o <template>` (`specs/mri_fwhm.md`).
2. The first registration, `<tmp>/reg.init.dat` (with `--int`, of the intermediate volume, `<tmp>/reg.intermediate.dat`):
   - `fslregister --s <s> --mov <v> --reg <r> --niters 1 --maxangle 90 --tmp <tmp>/fslregister --dof <n> --fsvol <name>.mgz --nobetmov|--betmov [--allow-swap --trans] [--nolog]`;
   - `spmregister --s <s> --mov <v> --reg <r> --tmp <tmp>/spmregister [--nolog] [--nii]`;
   - `mri_coreg --s <s> --mov <v> --regdat <r> --reg <tmp>/mri_coreg.lta --nthreads <n> --dof <n> --sep 4 --ftol .0001 --linmintol .01 [--no-ref-mask]`;
   - `mri_robust_register --mov <v> --dst <subject>/mri/<name>.mgz --lta <tmp>/rr.lta --cost NMI --nosym`, then `tkregister2_cmdl --mov <v> --s <s> --lta <tmp>/rr.lta --reg <r>`;
   - `tkregister2_cmdl --s <s> --mov <v> --regheader --reg <r> --noedit`.
   With `--int`: `tkregister2_cmdl --s <s> --mov <template> --int <int> <r> --noedit --reg <tmp>/reg.init.dat`.
   With `--init-reg`: `1` or `0` to the log and into `<tmp>/islta.<process>`, whether `lta_convert` can read the file and write it as an array (`1` for an `.xfm` too, whose conversion below then ends the script); if so `Changing from LTA to register.dat` and `lta_convert --inlta <r> --outreg <tmp>/init.reg.<process>.dat` (of this step, and of all
   `tkregister2_cmdl` steps of §5, only standard output goes to the log).
3. `--vsm-mul`: `mri_concat --mul <x> <vsm> --o <tmp>/vsm.mul.nii.gz`, when it is missing or older than the map.

`--feat <dir>`: the volume is `<dir>/example_func` with the first extension there of `mgh mgz nii nii.gz bhdr img w` (`ERROR: could not determine file for <stem>`), the result `<dir>/reg/freesurfer/anat2exf.register.dat`, the contrast T2, FSL's first
registration asked for, but `mri_coreg`'s stays on: `fslregister` runs, then `mri_coreg` over its result (FS-2352); at the end the result is copied to `register.dat` beside it and `mni152reg --s <s> --o <dir>/reg/freesurfer/anat2std.register.dat` run (without `FSLDIR`: `FSLDIR: Undefined variable.` on standard error; without FSL's template `ERROR: cannot find $FSLDIR/data/standard/MNI152_T1_2mm_brain.nii.gz` in the log).

## 3. The passes

Pass 1 (`--no-pass1`: the first registration copied instead) makes `<tmp>/bbr.pass1.dat`: `mri_segreg --mov <template> --init-reg <first> --out-reg <tmp>/bbr.pass1.dat --subsamp-brute 100 --subsamp 100 --tol 1e-4 --tol1d 1e-3 --brute -4 4 4 --surf white --s <s>`, then as given
`--gm-proj-frac`/`--gm-proj-abs`, `--wm-gt-gm`/`--gm-gt-wm <slope1>`, `--label`, `--lh-mask`, `--rh-mask`, `--lh-only`, `--rh-only`, `--init-surf-cost`, `--init-surf-cost-only`, `--mask`, `--no-cortex-label`, `--vsm <v> <axis>`, `--vsm-reg`, `--include-zero-voxels`,
`--target-volume`, `--trans-rand <x> --rot-rand <x>`. (`--wm-proj-abs` is not passed on: pass 1 reads 2 mm inside.)

Pass 2 makes the result: `mri_segreg --mov <template> --init-reg <tmp>/bbr.pass1.dat --out-reg <r> --interp trilinear --wm-proj-abs 2 --tol 1e-8 --tol1d 1e-3 --c0 0 --mincost <r>.mincost --dof 6 --nmax 36 --param <r>.param --surf white --brute -0.1 0.1 0.1 --cur-reg
<tmp>/reg.curopt.dat`, then `--gm-proj-...`, `--nsub 1`, the masks, the hemisphere, `--mask`, `--no-cortex-label`, the map, `--o`, `--label`, the contrast with slope 2, `--init-surf-cost` (without pass 1), `--init-surf-cost-only`, `--surf-cost`, `--surf-con`, `--penalty-abs`, `--initcost`,
`--rms <rms0>`, `--include-zero-voxels`, `--target-volume`.

`--init-surf-cost-only` ends the script after the pass that wrote it: the folder removed, `InitSurfCostOnly requested, so exiting now`, `bbregister Done`, status 0; it also turns the log off, and needs no result's name.

`MinCost: <the four numbers of <r>.mincost> `. With `--rms`: for each hemisphere used `mri_surf2surf --reg <first> --reg-diff <r> --sval-xyz white --rms <tmp>/rh.rms --s <s> --hemi <h>`; the two answers in one line into the file, and `Final RMS <...>`.

## 4. `--init-best`

`Finding best from init methods <list>` (without `--init-best-<x>`: `fsl spm coreg rr header`; else those given, in their order, one given twice run twice; `--no-init-best` keeps the list and turns this off). For each: `#I# <x> <date>`, then the script itself with all its arguments and `--no-init-best --init-<x> --reg <tmp>/init.<x>/<result's name> --nolog --tmpdir <tmp>/init.<x>/tmp.bbregister` (its command line printed, its standard output to
the log). The costs, `<x> <the first number of its .mincost>` a line, sorted by the cost, then by the name; `MM mincost <x> -------------------------`, the list, `MM mincost -------------------------`; the winner's files copied beside the result (`cp` and every file's name, then the folder); on to §5.

## 5. The end

`tkregister2_cmdl --mov <mov> --reg <r> --noedit --fslregout <m>`; `tkregister2_cmdl --mov <mov> --reg <r> --noedit --ltaout <lta> [--targ <target volume>]`. `Cleaning up` (the temporary folder removed); a line of one blank; `Started at <date> `; `Ended   at <date>`; `BBR-Run-Time-Sec <n>`; a line of one blank; `bbregister Done`; `To check
results, run:` and `tkregisterfv --mov <mov, or --template-out's> --reg <the LTA if there is one, else the result> --surfs <--lh-only, --rh-only or nothing> --sd <SUBJECTS_DIR>`; a line of one blank on standard output. With `--cost-fail`, when the final cost is above the threshold: six lines (`ERROR: bbregister ran to completion without error, but the ` ...) and one of a blank
(standard output alone), status 1 (FS-2055: status 0 and `(standard_in) 1: syntax error`; FS-2056).

**A step that crashes**: tcsh's `Segmentation fault ` on standard error, status 1. **Both streams into one pipe (observed)**: a program's standard output waits for 4,096 bytes, a flush or its end; the library's errors (`error: ...`) flush it first, `mri_convert` flushes after its command line, `tkregister2_cmdl` after every matrix, `mri_segreg` as `specs/mri_segreg.md` says. Else status 0.

## 6. The calls that matter

fMRIPrep, per BOLD series: `bbregister --s <s> --mov <boldref> --t2 --6 --reg <x>.dat --lta <x>.lta --initcost bbregister.initcost --init-reg <mri_coreg's LTA>` (or `--init-header`; `--9`, `--12`). sMRIPrep, for a T2w image: `bbregister --s <s> --mov <t2w> --t2 --init-coreg --6 --reg <x>.dat --lta <x>.lta
--gm-proj-abs 2 --wm-proj-abs 1`.

## 7. The defects

FS-2054 to FS-2056, FS-2352 (`--feat` runs `fslregister` for nothing: its result is written over; larmorx may leave the run and its lines out, in both modes, the registration is the same), FS-2353 (`--target-volume` with `--fslmat`: FSL's matrix written for the subject's `orig.mgz`; corrected by default: for the target volume) (`larmorx_core::defects`), and those of `mri_segreg` that the script's own lists run into: FS-1926 (what follows `--init-surf-cost-only` and `--penalty-abs`), FS-1931 (`--nearest`).

## 8. Validation plan

`validation/investigations/freesurfer-bbregister-probe/compare.py` (open; its README): every option on a made subject, fMRIPrep's calls on a recorded head. `tkregister2_cmdl` has another licence: a clean room finds it as a program or replaces it.
