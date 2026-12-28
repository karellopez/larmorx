# `recon-all` in full: what it does, line by line (FreeSurfer 8.2.0)

Status: whole (relay 60 of the specifications' author, 2026-12-29), for the one who writes `recon-all` from it; read `specs/recon-all.md` first (what it is, the records, the helpers, how to check, what is
corrected by default). Behaviour only: what a caller sees on standard output, in the log and in the subject's folder. Where the two texts differ, this one counts. Each program has its own text.

**Signs.** `<S>` the subjects folder, `<s>` the subject, `<d>` = `<S>/<s>`, `<F>` `FREESURFER_HOME`, `<h>` a hemisphere, `<n>` the threads (`OMP_NUM_THREADS`), `<date>` what `date` prints. **[L]** goes to standard output and the log, **[LC]** to the list of
commands too, **[SLC]** to the status file too, **[SL]** to the status file and the log; `(log)` to the log alone. `<x:name>`: the expert options under `name` (§4). A word in `[ ]` stands only when its condition holds.

## 1. How a step looks

- **Its head** [SLC]: a rule `#--------------------------------------------` [LC] (`#` and 44 dashes; 37, 38 or 41 where §5 says so; `no rule`: none), then `#@# <title> <date>` [SLC]. Steps marked ° leave the title out of the status file.
- **Its folder**: the script goes there and most steps print it (the folder's name alone, [L]).
- Where the shell goes into a folder and comes back it prints its list of folders on standard output (the home folder as `~`, a blank at the end): before step 11 of §5 every call prints `<d>/mri/transforms <d> ` and `<d> `. (Another folder than `<d>` may stand there after an earlier step.)
- **A command** is shown [LC] as an empty line, a blank, the command, a blank, an empty line: `\n <command> \n`. Shown as **a plain line** instead (`cd <folder>` and the command, both [LC]) where the table says `plain`; `plain L`: [L] alone; `silent`: not shown at all, nor in the list of commands.
- With `-dontrun` it is shown and not run. Else it runs with both its streams into standard output and the log. Commands run through `fs_time` (its two lines, `@#@FSTIME ...` and `@#@FSLOADPOST ...`, follow the program's) unless the table says `bare`; `-notime` takes `fs_time` from all.
- A status other than 0 leads to the error exit (§7).
- **`new from A, B`**: the step runs when its result is missing, when one of A, B is missing, or when one of them has a later time of change than the result; `-force-update` runs it always. Not run: `   Update not needed` [LC] where the table says `plain`, else the words given, or nothing.
- **The touch file** `<d>/touch/<name>.touch` gets the last command as one line, after the step, whether it ran or not (`-dontrun` too); for 17, 50, 52 and the first of 53 only when the step was due (`-dontrun` too); for the `plain` steps, 28, `label-cortex`, `motion_correct` and `conform` only when the command ran (nothing with `-dontrun`).
- **`(||)`** with `-parallel`: each hemisphere's command is shown and written into a file of the step's folder (`<program>_<h>.cmd`); when all hemispheres are shown they start side by side; for each, `Waiting for PID <p> of (<all>) to complete...`, at the end `PIDs (<all>) completed and logs appended.`; then each program's output is added to the
  log in the hemispheres' order, before it an empty line, a blank and the command, an empty line. The files are removed. One that failed: the error exit, after all have ended. These lines come without `fs_time`'s.

## 2. From the call to the first step

1. The file mask is 002. **No argument**: the usage, status 1. **`-help`** anywhere in the call (the letters `-help`, also inside a name: `-s sub-helpful` is a call for help; FS-1274: by default the word itself): the usage, an empty line, the version line, an empty line, the help; status **1**. Likewise **`-version`**: `<F>/build-stamp.txt`, status 0.
2. `-v8`, `-no-v8` (two dashes too) are looked for in all arguments first. FreeSurfer 8's options (`recon-all.md` §1), then the folder's `global-expert-options.txt`'s `recon-all` line, are put before the call's arguments: `Adding options <8's> <the folder's>` when there is any.
3. The parameters (`rca-config`; a failure: `ERROR: could not configure recon-all parameters`, status 1), then the flags (§3), in order.
4. `-sbatch <partition>`: the call goes to SLURM (`sbatch --partition=<p> --nodes=1 --time=2-0 --ntasks-per-node=1 --cpus-per-task=<n> --account=<a> --job-name=<name or subject> --output=<S>/sbatch/sbatch.<name>.<yyyy.mm.HH.MM> <the call> -no-sbatch`, shown), its status is the end; without an account (`FS_SBATCH_ACCOUNT`,
   `-sbatch-account`): `ERROR: no sbatch account name. set environment variable FS_SBATCH_ACCOUNT to accountname` and `       or specify with -sbatch-account accountname`, status 1.
5. `-skip-done`, a done file and no error file: `Skipping <s> because --skip-done specified and done file exists and error file does not exist`, status 0.
6. The checks (§4a). The clock of `RUNTIME_HOURS` starts after them.
7. `<F>/build-stamp.txt` is copied to `scripts/lastcall.build-stamp.txt`; `scripts/patchdir.txt` is written anew: a line with `-patch`'s folder, an empty line without it.
8. `INFO: SUBJECTS_DIR is <S>`, `Actual FREESURFER_HOME <its physical name>`. `-superclean`: `super-cleaning...`, then `rm -Rfv` of `label scripts stats surf tmp touch trash mri/transforms` and `rm -v` of the files of `mri` and its `.xdebug*`, each shown as one line and (without `-dontrun`) run.
9. The folders are made: `mri scripts surf tmp label touch stats trash`, `mri/transforms`, `mri/transforms/bak`, `mri/orig`. `scripts/recon-config.yaml` (the parameters) and `scripts/unknown-args.txt` (the other arguments, one a line) are written anew.
10. The list of commands: two empty lines, `#---------------------------------` (33 dashes), `# New invocation of recon-all <date> `. `recon-all.env` (the old one `.bak`): the date, `FREESURFER_HOME <F>`, `Actual FREESURFER_HOME <...>`, the folder, `setenv SUBJECTS_DIR <S>`, the call's arguments, `uname -a`, an empty line, `/etc/os-release`, an
    empty line, the shell's limits, an empty line, the environment.
11. The log. One that is there: `ls -l`'s line of it (standard output), then `-noappendlog`: it becomes `.old`; else (also with `-log`): two empty lines and a third, `#New# invocation of recon-all `, three empty lines. Then, all `(log)`: an empty line, the date, `cd <d>`, `setenv SUBJECTS_DIR <S>`, the program's name and the arguments, an empty line, `subjid <s>`,
    `setenv SUBJECTS_DIR <S>`, `FREESURFER_HOME <F>`, `Actual FREESURFER_HOME <...>`, `build-stamp.txt: <its line>`; [L]: `uname -a`, `/etc/os-release`; `(log)`: the limits, an empty line, `free --human`'s three lines, an empty line (macOS: `top`'s memory line), `pbsjob <id>` (`PBS_JOBID`), `SLURM_JOB_ID <id>`. No `bc`: `ERROR: OS is missing bc (binary
    calculator) utility` [L], status 1.
12. `(log)`: 40 `#`, `program versions used`, the version line, then each program's `-all-info` line (69 programs, `mris_topo_fixer` twice; one that fails: `ERROR: Executable '<p> -all-info failed! Is it missing from the distribution?'`, status 1), `mri_motion_correct.fsl -version`, `nu_correct -version` (with `-no-ants-n4` alone), 39 `#`, `GCADIR`, `GCA`,
    `GCASkull`, `AvgCurvTif`, `GCSDIR`, `GCS` each with its value, 39 `#`. `-onlyversions` ends here, status 0 (all of it on standard output).
13. The done file and the error file are removed. **`IsRunning`** (not with `-no-isrunning`): the file of this call (`IsRunning.lh+rh`, or `.lh`, `.rh` with one hemisphere); it, or one that overlaps it (`.lh+rh` for one hemisphere, `.lh` or `.rh` for both), is there: the refusal of §4a, status 1. Else it is written: 30 dashes, `SUBJECT <s>`, `HEMI    <lh rh>`,
    `DATE <date>`, `USER <u>`, `HOST <host>`, `PROCESSID <pid> `, `PROCESSOR <machine>`, `OS <system>`, `uname -a`, the version line, `pbsjob <id>`.
14. `scripts/csurfdir` (made by nobody now; `-clean` removes it) naming another installation: `INFO: current FREESURFER_HOME does not match that of previous processing.` and two lines, a second's pause.
15. The status file: like the log (`-noappendstatus`; the three lines of a new call), then `status file for recon-all` and the date. The program's own file is copied to `scripts/recon-all.local-copy` (Linux).
16. `-waitfor <f>`: `Waiting for <f>`, `  WaitSleep 1m`, `  nWaitsMax 1000` [SL]; the file is looked for once a minute; after 999 minutes `ERROR: timed out waiting for <f>`, the error exit; else `Finished Waiting <date>` [SL].
17. `-dontrun`: `INFO: -dontrun flag is in effect, so subsequent commands`, `may not have accurate arguments!` [L].
18. **What `-clean-...` moves**, each a command `mv -f <file> <d>/trash` (`bare`; its failure is not looked at, so a file that is not there gives `mv`'s line and nothing else), in this order: `seed`: `scripts/seed-*.crs.man.dat`; `cw256`: `tmp/cw256`; `tal`: `mri/transforms/talairach.xfm`, `mri/orig_nu.mgz`; `lta`: `mri/transforms/*.lta`; `pfh`:
    `mri/optimal_preflood_height`, `mri/optimal_skullstrip_invol`; `bm`: `mri/brainmask.mgz`; `aseg`: `mri/aseg.mgz`, `aseg.presurf.mgz`, `aseg.manedit.mgz`; `wm`: `mri/wm.mgz`, `wm.seg.mgz`; `filled`: `mri/filled.mgz`; `cp`: `tmp/control.dat`; `twm`: `tmp/twm.dat`; `bfse`: `mri/brain.finalsurfs.manedit.mgz`; `xopts`: `scripts/expert-options`; `T2`: those of
    `mri/T2.mgz`, `mri/transforms/T2raw.lta`, `T2raw.auto.lta` that are there; `FLAIR`: likewise. (Two of them, `seed` and `lta`, are one word with a `*`: the shell opens it.) A person's `brainmask.auto.mgz` and the results of earlier steps stay.
19. The seeds: `-pons-crs`, `-cc-crs`, `-lh-crs`, `-rh-crs`, `-wsseed` write `scripts/seed-<pons, cc, lh, rh, ws>.crs.man.dat`: `# Manually specified seed CRS for <Pons, CC, LH, RH, watershed>` and the three numbers on a line. A file that is there counts for this call and every later one (its lines without `#`).
20. `tmp/control.dat` there: the control points count from here on, in every call. `-twm <f>`: `mkdir -p <d>/tmp`, `cp -vf <f> <d>/tmp/twm.dat`; a `tmp/twm.dat` of an earlier call counts as **control points** (`control.dat`'s name is used, whether it is there or not) and is not given to `mri_ca_register` (FS-2467).
21. `-cw256`: `-cw256 option is now persistent (remove with -clean-cw256)` [L], `tmp/cw256`. Then `-show-edits` (`recon-all.md` §4).

Then the longitudinal start (`recon-all.md` §9a), the inputs and the steps of §5.

## 3. The flags

One dash as written; names in small and capital letters are different names. `n` after a flag: how many arguments it takes. Unknown: `ERROR: Flag <f> unrecognized.`, the whole call on a line, the error exit. Missing arguments: `ERROR: flag <f> requires one argument` (`requires two argument`, `requires three arguments`), status 1.

**Steps on or off** (`-<step>`, `-no<step>`; other spellings in brackets). `motioncor` (`mc`), `talairach` (`-notalairach`, `-no-talairach` turn `tal-check` off too), `tal-check` (`talairach-check`, `talcheck`; `-notal-check`, `-no-tal-check`, `-notalcheck`, ...), `deface`, `nuintensitycor` (`nu_correct`), `normalization`, `normalization2`, `maskbfs`,
`skullstrip`, `gcareg`, `canorm`, `careg`, `rmneck` (off: `-normneck`), `skull-lta` (off: `-noskull-lta`), `calabel`, `ccseg` (off: `-no-ccseg`), `asegmerge` (off: `-no-asegmerge`), `segmentation` (`segment`), `fill`, `tessellate` (`tess`), `smooth1`, `inflate1`, `qsphere`, `fix`, `autodetgwstats` (off: `-no-` too), `white-preaparc` (`white.preaparc`; off: `-no-` too), `cortex-label` (off:
`-no-cortex-label`), `smooth2`, `inflate2`, `curvHK`, `sphere`, `surfreg`, `jacobian_white`, `jacobian_dist0`, `avgcurv`, `cortparc`, `whitesurfs` (`white`), `pialsurfs` (`pial`), `curvstats`, `cortribbon`, `cortparc2`, `cortparc3`, `parcstats`, `parcstats2`, `parcstats3`, `pctsurfcon` (off: `-no-` too), `hyporelabel`, `apas2aseg`, `aparc2aseg`, `aparc+aseg-stats` (off: `-no-aparc+aseg-stats`),
`segstats`, `wmparc`, `balabels` (`ba_labels`, `ba-labels`, `label_ba`, `label_BA`; off with `no` or `no_`, `no-`), `label_v1` (`label_V1`, `label-v1`, `label-V1`; no off), `label_exvivo_ec_avg` (`-` for `_`, `EC` for `ec`; off with `no`, `no_`, `no-`), `lgi` (`lGI`, `localGI`; no off), `qcache` (no off), `vno_check` (`vno_match_check`, `vno-check`; no off), `subfields` (no off), `T2pial`, `FLAIRpial` (small letters too; off `no`, `no-`, `no_`).

**Groups** (each turns on what is named and leaves the rest as it stands; `off:` is turned off; a later flag counts):

| Flag | Turns on |
|---|---|
| `-autorecon1` | base-init, motioncor, talairach, tal-check, nuintensitycor, normalization, skullstrip |
| `-autorecon2` | gcareg, canorm, careg, calabel, normalization2, maskbfs, segmentation, fill, tessellate, smooth1, inflate1, qsphere, fix, autodetgwstats, white-preaparc, cortex-label, smooth2, inflate2, curvHK; off: rmneck, skull-lta, segstats |
| `-autorecon3` | sphere, surfreg, jacobian_white, avgcurv, cortparc, whitesurfs, pialsurfs, curvstats, cortribbon, cortparc2, cortparc3, pctsurfcon, hyporelabel, apas2aseg, aparc2aseg, wmparc, parcstats, parcstats2, parcstats3, segstats, balabels |
| `-all`, `-autorecon-all` | the three together, segstats on; off: rmneck, skull-lta |
| `-autorecon2-volonly` | gcareg, canorm, careg, calabel, normalization2, maskbfs, segmentation, fill; off: rmneck, skull-lta, segstats |
| `-autorecon2-perhemi` (`-surfonly`, `-surfsonly`, `-surf`, `-surfs`) | tessellate, smooth1, inflate1, qsphere, fix, autodetgwstats, white-preaparc, cortex-label, smooth2, inflate2, curvHK; off: segstats |
| `-autorecon2-synthseg`, `-autorecon2-samseg` | asegmerge, normalization2, maskbfs, segmentation, fill and all of `-perhemi`; off: segstats |
| `-autorecon2-inflate1` | gcareg, canorm, careg, calabel, normalization2, maskbfs, segmentation, fill, tessellate, smooth1, inflate1; off: rmneck, skull-lta, segstats |
| `-autorecon2-cp`, `-autorecon2-noaseg` | normalization2, segmentation, no more (the usage says stages 12 to 23) |
| `-autorecon2-wm` (`-fill`, `-filled`) | fill, maskbfs and all of `-perhemi`; off: segstats |
| `-autorecon-pial`, `-autorecon-bfs` | maskbfs, autodetgwstats, white-preaparc, cortex-label, smooth2, inflate2, curvHK and all of `-autorecon3` |
| `-autorecon3-T2pial`, `-T2pial-only` | T2pial, curvstats, cortribbon, cortparc2, cortparc3, pctsurfcon, hyporelabel, apas2aseg, aparc2aseg, wmparc, parcstats, parcstats2, parcstats3, segstats, balabels |
| `-autorecon-hemi <h>` | that hemisphere alone, its own log, status and command files (`recon-all.md` §4); all of `-perhemi`, sphere, surfreg, jacobian_white, avgcurv, cortparc, whitesurfs, pialsurfs, curvstats, cortparc2, cortparc3, pctsurfcon, hyporelabel, parcstats, parcstats2, parcstats3, balabels; off: cortribbon, aparc2aseg, apas2aseg, wmparc, segstats |
| `-subcortseg` | gcareg, canorm, careg, calabel; off: rmneck, skull-lta, segstats. `-nosubcortseg`: these four off, too, and `norm.mgz` counts as not there |
| `-noaseg` | gcareg, rmneck, skull-lta, canorm, careg, calabel, segstats, aparc2aseg, apas2aseg, wmparc, cortribbon **off**; no segmentation for the later steps, `norm.mgz` as not there |
| `-finalsurfs` | whitesurfs on, pialsurfs **off**. `-nofinalsurfs`: both off |
| `-gcatrain-iter <gca> <name>` (2) | gcareg, canorm, careg with that atlas, the results named with `.<name>` (§5); off: rmneck, skull-lta, calabel, segstats |

`-autorecon-hemi <h>`, `-hemi <h>`: another word than `lh`, `rh`: `ERROR: hemi = <x>, must be either lh or rh`, the error exit. `-hemi`, `-lh`, `-lh-only`, `-rh`, `-rh-only`: that hemisphere alone, the usual files.

**A flag that turns its step on with it**: `-robust-motioncor`, `-motioncor-robust` (the usual average), `-flirt-motioncor`, `-motioncor-flirt` (`mri_motion_correct.fsl`); `-talairach-nu`; `-multistrip` (skullstrip, and `-clean-pfh`); `-nuintensitycor-3T` (`-3t`), `-nuintensitycor-mask`, `-nomask`, `-mask-dilate n`, `-mask-nodilate` (nuintensitycor; the mask itself is never used);
`-canorm-usecps`; `-wmseg-from-aseg` (segmentation); `-fix-with-ga-errflag`, `-fix-diag-only` (fix); `-pial-noaparc`, `-pial_noaparc` (pialsurfs, nothing else); `-T2 <f>`, `-FLAIR <f>` (`-t2`, `-flair`; the second image's step).

**Values** (one argument): `-openmp`, `-threads`, `--threads`, `-nthreads`; `-itkthreads`; `-nuiterations` (2), `-norm3diters`, `-normmaxgrad` (1), `-norm1-b`, `-norm1-n`, `-norm2-b`, `-norm2-n`; `-seg-wlo`, `-seg-ghi`; `-wsizemm` (13); `-gcareg-iters`, `-gcareg-tol`; `-gca`, `-gca-skull`, `-gca-dir`, `-gcs`, `-gcs-dir`, `-avgcurvtifpath`,
`-avgcurvtif`; `-custom-tal-atlas`; `-mps_n_averages`; `-rng-seed` (1234; turns the seeds on); `-high-myelin`; `-wsthresh`; `-pons-crs`, `-cc-crs`, `-lh-crs`, `-rh-crs`, `-wsseed` (3 each); `-measure` (again: more of them; the first replaces the list `thickness area area.pial volume curv sulc white.K white.H jacobian_white w-g.pct.mgh`), `-measuredir`,
`-fwhm` (one; the list is `0 5 10 15 20 25`), `-target` (`fsaverage`); `-log`, `-status`, `-done` (that file is removed at once), `-notify`, `-waitfor`, `-mail`, `-umask`, `-grp`; `-expert`; `-termscript` (again: more; not found: `ERROR: termination script <t> does not exist in your path`, status 1); `-emregmask` (missing: `ERROR: cannot find <f>`, status 1); `-license` (the
same words); `-patch` (`ERROR: cannot find patch <f>`); `-csurfdir`; `-restart`.
`-watershed <word>`: `atlas`, `nowatershed`, `normal`, `watershedonly`, `watershedtemplate` (the word is echoed; another: `ERROR: -watershed argument <w> unrecognized.` and `Valid arguments are: atlas, nowatershed, normal, watershedonly,`, `and watershedtemplate.`, the error exit). `-nolog`: the log is `/dev/null`.

**Switches** (off: with `no-` unless said): `-3T` (`-3t`: `-schwartzya3t-atlas` and `-nuintensitycor-3T`'s settings without the step); `-numakeuchar`; `-wsless`, `-wsmore`, `-wscopy` (no off), `-wsatlas`, `-wsgcaatlas`, `-wstalxfm`; `-gcut`; `-ca-align`, `-ca-align-after`; `-emreg`, `-emreg-strip`, `-emreg-aseg`; `-noaseg-inorm2`; `-use-aseg`; `-nowmsa`; `-uncompress`; `-bigventricles` (off
`-nobigventricles`); `-secondpassrenorm`; `-nothicken`; `-mprage`, `-washu_mprage`; `-cm`; `-hires`, `-highres` (`-cm` and `-decimate`); `-conform-dc`; `-cw256`; `-cubic`; `-noneg`; `-th3`; `-fix-with-ga`; `-use-old-fixer`, `-use-new-fixer`; `-noremesh`; `-randomness`, `-norandomness`; `-smooth-cortex-only`; `-dkt2020` (that atlas for `cortparc3`); `-usecontrolpoints`; `-no-cerebellum`
(`-nocerebellum`, capitals too); `-conf2hires` (turns pialsurfs, `-hires`, `-cm` and `-cubic` off where it stands; its program not found: `ERROR: cannot find conf2hires`, status 1); `-bbr-init-<coreg, fsl, spm, rr, header, best>`; `-parallel` (threads 4 unless `-openmp` came before; ITK's 4); `-time`; `-chunk` (`FS_USE_MRI_CHUNK`); `-allow-filled-edit`; `-allowcoredump`; `-fixvertexarea`
(`FIX_VERTEX_AREA`, off `-nofixvertexarea`); `-uselongbasectrlvol`, `-uselongbasewmedits`, `-asegfusion` (on; off `-noasegfusion`), `-asegbase`, `-addtp`; `-base-init` (off `-nobase-init`); `-xopts-use`, `-xopts-overwrite`, `-xopts-clean`.
`-cm`, `-hires`, `-conform-dc` say so at once: `INFO: all volumes are conformed to the min voxel size`, `INFO: hi-res volumes are conformed to the min voxel size`, `INFO: keeping DC when conforming`.

**Clean**: `-clean` = `cw256 tal lta cp twm seed pfh bm aseg wm filled bfse xopts T2 FLAIR` and `csurfdir`; `-clean-<one of these>`; `-clean-cpwm`, `-clean-wmcp`. `-superclean`, `-super-clean`.

**Taken and without any effect**: `-T2_max_inside`, `-T2_min_inside`, `-T2_min_outside`, `-T2_max_outside`, `-nsigma_below`, `-nsigma_above` (1 each), `-svinitinflated`, `-nosvinitinflated`, `-surfvolume` (but it counts as something to do), `-use-concat-lta-tal`, `-fix_mtl` (and its forms), `-base-affine`, `-base-invol` (FS-1838), `-verbose`. `-echo`, `-debug` make the shell print its own lines (not
reproduced). `-sb <s>`: `-s` for a subject of `xhemireg`: the merge of the segmentation and every option of version 8's front are off.
**Refused**: `-make`: `ERROR: -make is no longer supported`, status 1. `-hippo-subfields`, `-hippocampal-subfields-T1`, `-T1T2`, `-T2`: 17 lines from ` ` and `ERROR: the hippocampal subfield module is now in separate scripts:` that name `segmentHA_T1.sh`, `segmentHA_T2.sh`, `segmentHA_T1_long.sh`, their `--help` and the page, status 1. `-brainstem-structures`: the same kind of text for
`segmentBS.sh` (`ERROR: the brainstem module is now a separate script: segmentBS.sh`), and the run **goes on**.

**The parameters**: the keys of `$FREESURFER_HOME/etc/recon-config.yaml` (its form: `specs/freesurfer-small-scripts.md` §10), read at each call, so a site's own file counts; as installed:

| Key | Its flag | Value | The flag | For (the steps of §5) |
|---|---|---|---|---|
| `GCA` | `-gca` | RB_all_2020-01-02.gca | takes a value | the atlas of the segmentation (steps 10 to 12, 15) |
| `GCASkull` | `-gca-skull` | RB_all_withskull_2020_01_02.gca | takes a value | the atlas with the skull (9, 13) |
| `DoAntsN3` | `-ants-n3` | False | turns it on | N3 in the place of N4 (4, 7) |
| `SkipNuIntensityCor` | `-skip-nu-intensity-cor` | False | turns it on | `nu.mgz` a link to `orig.mgz` (7) |
| `DoAntsN4` | `-no-ants-n4` | True | turns it off | N4 (4, 7) |
| `DoAntsDenoising` | `-no-ants-denoise` | True | turns it off | the denoised volume for the white matter (19) |
| `DoRemesh` | `-no-remesh` | True | turns it off | `<h>.orig.premesh` remeshed to `<h>.orig` (26) |
| `DoDecimation` | `-decimate` | False | turns it on | fewer faces before the topology (22) |
| `DecimationFaceArea` | `-decimation-area` | 0.5 | takes a value | a face's area then, mm² (22) |
| `RipWMSA` | `-rip-wmsa` | False | turns it on | 41 |
| `RipLesion` | `-rip-lesion` | False | turns it on | 41 |
| `CBVfindFirstPeakD1` | `-first-peak-d1` | False | turns it on | 40 to 42 |
| `DefectsCortex` | `-no-defects-cortex` | True | turns it off | `defect2seg --cortex` (26) |
| `UseSamseg` | `-samseg` | False | turns it on | 2, §4a 5 |
| `UseSynthSeg` | `-synthseg` | False | turns it on | 2, §4a 5 |
| `CblumFromSynthSeg` | `-cblum-from-synthseg` | False | turns it on | 2, 15 |
| `SynthSegForSurf` | `-synthseg-for-surf` | False | turns it on | 2, 19 and on |
| `DoSynthSR` | `-synthsr` | False | turns it on | 1 |
| `UseSynthMorph` | `-synthmorph` | False | turns it on | 6 |
| `TopoFitLevel` | `-topofit` | 0 | takes a value | 1 or 2 (21) |
| `JosaReg` | `-josareg` | 0 | turns it on | 35 |
| `UseGPU` | `-gpu` | 0 | turns it on | 2, 21 |
| `SynthStrip` | `-synthstrip` | False | turns it on | 2, 9 |
| `LongTransferBaseBFS` | `-transfer-base-bfs` | False | turns it on | §6, 18 |
| `UseStopMaskSCM` | `-stopmask-scm` | False | turns it on | 28, 29, 40, 41 |
| `FixEntoWM` | `-fix-ento-wm` | False | turns it on | 14, 18, 19, 29, 41, 42 |
| `NoFixEntoWM` | `-no-fix-ento-wm` | False | turns it on | the one above and `-fix-ga` off |
| `FixGA` | `-fix-ga` | False | turns it on | 30 |
| `NoFixGA` | `-no-fix-ga` | False | turns it on | off |
| `FixACJ` | `-fix-acj` | False | turns it on | 18, 19, 29, 41, 42 |
| `NoFixACJ` | `-no-fix-acj` | False | turns it on | off |
| `FixMCADura` | `-fix-mca-dura` | False | turns it on | 8a, 18 |
| `NoFixMCADura` | `-no-fix-mca-dura` | False | turns it on | off |
| `FixVSinus` | `-fix-vsinus` | False | turns it on | 2, 8a, 18 |
| `NoFixVSinus` | `-no-fix-vsinus` | False | turns it on | off |
| `SkipDone` | `-skip-done` | False | turns it on | §2, 5 |
| `UseGifti` | `-gii` | False | turns it on | the surfaces' files as GIFTI, below |

The `-no-fix-...` flags win over the others wherever they stand. **`-gii`** (or `FS_GII=.gii` in the environment): `.gii` is added to the names the script itself writes into a command or looks for: in 26 the three names after `-sphere`, `-inflated`, `-orig`, the surface of `mris_euler_number` and the two of its `cp`; in 33 the links and the two files looked for; in 42 and 43 the link `<h>.pial` and its target; in 44 every surface and map, and what they are new from; in 56 the surfaces looked for and the names in the two lines; `label-cortex` gets `--gii`. Every other name stays as it is, the programs add the ending themselves
(`FS_GII` is in their environment).
With `-no-emreg-strip` the atlas with skull becomes `RB_all_withskull_2019_10_22.talxfm.mni305.gca`, with `-no-emreg-aseg` the other `RB_all_2019_10_25.talxfm.mni305.gca`, whatever the flags or the file said.

## 4. The expert options

A program's options stand in up to three files: FreeSurfer 8's (with `-v8`), the subjects folder's `global-expert-options.txt`, the call's (`-expert`, or `scripts/expert-options` of an earlier call). `<x:name>` is what `fsr-getxopts name <these files>` gives (`specs/fsr-getxopts.md`). The names are the programs' for the older steps; these are not the program's name: `synthstrip`, `synthseg`, `samseg`,
`bfsfixentowm`, `bfsfixacj`, `rca-topofit`, `mris_remesh-quality`, `StopMaskSCM`, `WhitePreAparc`, `CortexLabel`, `CortexLabelHA`, `PlaceWhiteSurf`, `PlaceT1PialSurf`, `PlaceMMPialSurf`, `ReposWhiteSurf`, `ReposPialSurf`, `whitecurv`, `whitearea`, `pialcurv`, `pialarea`, `mri_surf2volseg-aseg`, `mri_surf2volseg-<parcellation>+aseg`, `mri_surf2volseg-wmparc`.
(`T1PialSurf` of FreeSurfer 8's own file is asked for by nobody: the step's name is `PlaceT1PialSurf`.)
`-expert <f>`: `fsr-checkxopts` first (a failure: the error exit), the file's full name; copied to `scripts/expert-options`. The rules when one is there already: §4a.

## 4a. The checks, in this order, with their words (the long ones whole in §9)

Status 1 unless "error exit" stands there (§7; before the log exists its lines still go to standard output).

1. T2 and FLAIR both for the pial surface: `Cannot specify both T2 and FLAIR for pial correction.`, error exit.
2. `ERROR: must specify a subject id`. No `SUBJECTS_DIR`: `ERROR: environment variable SUBJECTS_DIR not set`, `  this can be done by setting it in the shell before`, `  executing recon-all or by using the -sd flag` (FS-1812: the shell stops earlier). `ERROR: SUBJECTS_DIR <S> does not exist.` Then `<S>` is its physical name.
3. `-conf2hires`: `ERROR: cannot use -hires with -conf2hires`, `ERROR: cannot use -cm with -conf2hires`, `ERROR: do not use -conf2hires with -base (it is unneeded)`. `scripts/DoConf2Hires` there, not asked for, and a pial surface is (`pialsurfs`, `T2pial`, `FLAIRpial`): `ERROR: previous calls to recon-all included -conf2hires but this one does not.`, `If you want to run without conf2hires, delete file <it>`.
4. `ERROR: <d>/mri/rawavg.synthsr.mgz exists but -synthsr not specified`. `-topofit` 1 or more or `-josareg` without `FS_ALLOW_DEEP` 1: `ERROR: cannot use ML routines`. `ERROR: topofit not testd with conf2hires`. `ERROR: cannot specify -samseg AND -synthseg`.
5. What flags change (no words): `-topofit` 1: fill, tessellate, smooth1, inflate1, qsphere, fix, white-preaparc, whitesurfs, smooth2, pialsurfs and `-stopmask-scm` off, 2: sphere too; the fixed voxels of `brain.finalsurfs.mgz` are 110, not 255. `-josareg`: surfreg on. `calabel` on: ccseg and asegmerge on. `-samseg`, `-synthseg`: calabel off, `-synthmorph` on. `-synthmorph`:
   talairach, tal-check, careg off. The atlases of `-no-emreg-...` (§3).
6. `ERROR: do not use T2 or FLAIR when creating the longitudinal base image.`
7. `-long`: a time point named with `.long.` (18 lines from `ERROR: Detected \'.long.\' in a subject id!`), one that is not there (`ERROR: Cross sectional tpNid: <S>/<tp>`, `       does not exist!`), a base's name with `.long.` (8 lines from `ERROR: The <templateid> may not contain .long. (reserved for`), `ERROR: cannot find base/template dir: <b>`, `ERROR: file <b>/base-tps does not exist!`,
   `ERROR: <tp> is not in <b>/base-tps` (not with `-addtp`), `ERROR: Template/base ID cannot be the same as a time point ID` (6 lines). Without `-long`: a subject named with `.long.` and not `xhemi` (12 lines from `ERROR: Are you trying to run or re-run a longitudinal time point?`). (Whole: §9.)
8. A subject with a `base-tps`, without `-base`: `ERROR: It appears that this subject ID is an existing` and 11 lines; a `-base` that is a finished subject: `ERROR: It appears that the -base templateID that you passed:` and 9 lines; `ERROR: must specify subjects for base subject using -base-tp`.
9. Without `-i` (and not `-base`; with `-long` the folder is made): `ERROR: cannot find <d>`, `ERROR: you do not have write permission to <d>`. With `-i` and a folder that is there: `ERROR: You are trying to re-run an existing subject with (possibly)` and 4 lines; else `<d>` is made.
10. The version (not for a new base): the line `fs-check-version --s <s> --o <temporary file>`, that program's own lines; not allowed: `recon-all: version check failed`, the line again, an empty line. `fs-check-os --check`: a failure: `fs-check-os --v --check`'s lines.
11. `ERROR: environment variable FREESURFER_HOME not set.`, `ERROR: FREESURFER_HOME <F> does not exist.`, `ERROR: cannot find <atlas>`; the atlas with skull (for skullstrip or skull-lta); for each hemisphere `ERROR: cannot find <the folding atlas>.`, `ERROR: cannot find <the parcellation atlas>.` (`cortparc2`'s and `cortparc3`'s are not looked for).
12. `ERROR: cannot specify both -xopts-clean and -xopts-use` (FS-1811), `ERROR: cannot specify both -mprage and -washu_mprage` (FS-1810). An options file of an earlier call and `-expert`, without `-xopts-overwrite`: 5 lines from `ERROR: there is a pre-existing expert options file and` (the "existing file" they name is the one given now); else the old one is used, or replaced. The folder's file: `fsr-checkxopts` (error exit), copied to `scripts/global-expert-options.copy`.
13. `-conf2hires`: `scripts/DoConf2Hires` made. `-notify`'s file removed, its folder made; `-waitfor`'s folder made; both names full.
14. `fill` with `-no-allow-filled-edit` and a `filled.auto.mgz`: `ERROR: <it> exists but option is not turned on for this run`, 7 lines and an empty one.
15. `-no-fix-...`: that fix off (`-no-fix-ento-wm`: `-fix-ga` too). `ERROR: --fix-ento-wm is necessary with --fix-ga`. `-skip-nu-intensity-cor`: nuintensitycor off. `-ants-n3`: N4 off.
16. Nothing asked for: `ERROR: nothing to do. You must specify an operation to perform by adding`, `flags. Eg, -all, -autorecon1, -autorecon2, -autorecon3, etc.` What counts: every step of §5 (not base-init, ccseg's and the parameters' own steps alone), `-i`, `-T2`, `-FLAIR`, `-clean-<cw256, tal, cp, seed, pfh, bm, aseg, wm, filled, xopts>`, `-superclean`, `-show-edits`, `-surfvolume`, `-high-myelin`, `-conf2hires`, `-base`, `-parallel`.
17. `ERROR: cannot specify both -wsmore and -wsless`, `ERROR: cannot specify -wsmore or -wsless and -wsthresh`, `ERROR: cannot use -parallel with a single hemi`, `ERROR: cannot -synthseg and -cblum-from-synthseg`, `ERROR: cannot -synthseg and -synthseg-for-surf`.

## 5. The steps, in order

Read each block so: **the flag** — *the title* (the rule's dashes when not 44; `no status`: the title is not in the status file) · the folder (`-`: none printed) · `new from` · touch file. Then the commands. `{...}` as given, `<seed>`: `-seed 1234` (`-rng-seed`; nothing with `-randomness`). `<hemi>`: `-lh` or `-rh` with one hemisphere, `<cblum>`: `-nocerebellum`.
Names without a folder lie in the folder of the step. What a base or a longitudinal subject does otherwise stands in §6.

**0. The inputs.** `-i` (no head; the folder's line): `mri_convert <f> <d>/mri/orig/001.mgz`, ...; after each its rows, columns and slices are held against the first's (`mri_info --nrows`, ...): `ERROR: inputs have mismatched dimensions!`, `<first> is`, `<r> x <c> x <s> while`, `<f> is`, `<r> x <c> x <s>`, the error exit.
`-T2`, `-FLAIR` — *T2/FLAIR Input*: `mri_convert --no_scale 1 <f> <d>/mri/orig/T2raw.mgz`, `FLAIRraw.mgz`. `-base` — *Longitudinal Base Subject Creation* · `<d>`: its script (`recon-all.md` §9a; its line on standard output alone; not run and not shown with `-dontrun`). `-xmask` — *Brain Mask Input*: `mri_convert --no_scale 1 <f> <d>/mri/orig/rawmask.mgz`.

**1. `motioncor`** — *MotionCor* · -.
- The runs: `mri/orig/[0-9][0-9][0-9].mgz` in the names' order; none: those of `mri/`; none: `ERROR: no run data found in <d>/mri. Make sure to`, `have a volume called 001.mgz in  <d>/mri/orig.`, `If you have a second run of data call it 002.mgz, etc.`, `See also: http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Conversion`, the error exit. `Found <n> runs`, each
  one's name [L]. For each `Checking for (invalid) multi-frame inputs...`; more than one frame: `ERROR: input(s) cannot have multiple frames!`, `<run> has <n> frames` (4: `If this is a multi-frame MEMPRAGE image,`, `use mri_concat --rms to combine echo frames.`), the error exit.
- One run, `rawavg.mgz` new from it: `Only one run found so motion`, `correction will not be performed. I'll`, `copy the run to rawavg and continue.`, two seconds, `cp <run> <d>/mri/rawavg.mgz` (`bare`). Several, new from them: the average (`recon-all.md` §7 item 3; `-flirt-motioncor`: `mri_motion_correct.fsl -o <rawavg> -wild <runs>`), after a rule of 47 dashes and the folder; touch `motion_correct`. Not new: `INFO: <rawavg> does not need updating` [L].
- `rawavg.mgz ========================================` [L] (40 `=`) and `mri_info <rawavg>`'s output (`silent`). `-synthsr` (new from it): `mri_synthsr --threads <n> --i <rawavg> --o <d>/mri/rawavg.synthsr.mgz`; that file there: `Found synthsr, so using that` [L], and it takes the average's place below.
- `orig.mgz` new from the average: `mri_convert <rawavg> <orig> [-rt cubic] [--conform-dc] [--conform_min | --conform [--cw256]]` (`--cw256` also with `tmp/cw256`), touch `conform`; `mri_add_xform_to_header -c <d>/mri/transforms/talairach.xfm <orig> <orig>`. Not new: `INFO: <orig> does not need updating` [L]. `orig.mgz ========================================` and `mri_info <orig>`'s output.
- The field of view (`mri_info`'s `fov:`) above 256: an empty line, 40 `*`, `ERROR! FOV=<v> > 256`, `Include the flag -cw256 with recon-all!`, `Inspect orig.mgz to ensure the head is fully visible.`, 40 `*`, an empty line [L], the error exit.

**1a. In every call** with an average (`rawavg.mgz`, or synthsr's): `mri/rawavg2orig.lta` new from `orig.mgz` and it: `lta_convert --inlta identity.nofile --src <it> --trg <orig> --outlta <d>/mri/rawavg2orig.lta --subject <s>` (`plain L`).

**2. Version 8's networks** (no head). `-synthstrip`: `mri/synthstrip.mgz` new from `orig.mgz`: `mri_synthstrip --threads <n> -i <d>/mri/orig.mgz -o <d>/mri/synthstrip.mgz [--gpu] <x:synthstrip>`. `-synthseg`, `-cblum-from-synthseg`, `-synthseg-for-surf`, `-fix-vsinus`: `mri/synthseg.rca.mgz` new from `orig.mgz`: `mri_synthseg --i <d>/mri/orig.mgz --o <d>/mri/synthseg.rca.mgz
--threads <n> --vol <d>/stats/synthseg.vol.csv --keepgeom --addctab <x:synthseg> [--cpu]` (`--cpu` without `-gpu`); when it ran, and neither of the second and third flags was given, `mri/aseg.auto_noCCseg.mgz` is made a link to it. `-samseg`: `mri/samseg.rca/seg.mgz` new from `orig.mgz`: `samseg --t1w <d>/mri/orig.mgz --refmode t1w --o <d>/mri/samseg.rca --threads <n> --hires <x:samseg>`; then always
`samseg2recon --s <s> --samseg <d>/mri/samseg.rca --from-recon-all [force-update] [--m <d>/mri/synthstrip.mgz] <x:samseg2recon>` (FS-1822). The table of `mri_synthseg` there: `stats/synthseg.tiv.dat` is written in every call (`silent`).

**3. `-emregmask`** `mri_vol2vol --mov <f> --targ <d>/mri/orig.mgz --regheader --interp nearest --o <d>/mri/extern.emreg.mask.mgz`. **`deface`** — *Deface* · `mri`, not printed · touch `deface` (empty): `mri_deface orig.mgz <F>/average/talairach_mixed_with_skull.gca <F>/average/face.gca orig_defaced.mgz`.

**4. `talairach`** — *Talairach* · `mri` · always · touch `talairach`.
- `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz [--ants-n3] [--ants-n4] --n 1 --proto-iters 1000 --distance 50 <x:mri_nu_correct.mni>` (not with `-talairach-nu`, whose input is `nu.mgz`).
- `talairach_avi --i orig_nu.mgz --xfm transforms/talairach.auto.xfm [--atlas <a>] <x:talairach_avi>`; `-use-mritotal`: `talairach --i ... --xfm ... <x:talairach>`; `-samseg-reg`: `run_samseg -i orig.mgz -o samseg --reg-only`, `lta_convert --inlta samseg/samseg.talairach.lta --outmni transforms/talairach.auto.xfm`. After the command of `talairach_avi` is shown: `talairach_avi log file is transforms/talairach_avi.log...` [LC].
- `transforms/talairach.xfm` there and no `-clean-tal`: [LC] an empty line, `INFO: transforms/talairach.xfm already exists!`, `The new transforms/talairach.auto.xfm will not be copied to transforms/talairach.xfm`, `This is done to retain any edits made to transforms/talairach.xfm`, `Add the -clean-tal flag to recon-all to overwrite transforms/talairach.xfm`, an empty line. Else (an old one first copied to `transforms/bak/talairach.xfm.<yymmddHHMM>`,
  silent) `cp transforms/talairach.auto.xfm transforms/talairach.xfm` (`bare`) after two seconds.
- Then `transforms/talairach.xfm.lta` new from the `.xfm` (`-force-update` does not count): `lta_convert --src orig.mgz --trg <F>/average/mni305.cor.mgz --inxfm transforms/talairach.xfm --outlta transforms/talairach.xfm.lta --subject fsaverage --ltavox2vox` (`plain`, `bare`).

**4a. In every call**, in `mri/transforms`: `-no-emreg-strip`: `ln -sf talairach.xfm.lta talairach_with_skull.lta`; `-no-emreg-aseg`: `ln -sf talairach.xfm.lta talairach.lta` (`plain`, `bare`). The two lines of §1's list of folders stand here.

**5. `tal-check`** — *Talairach Failure Detection* · `mri` · always.
- `talairach_afd -T 0.005 -xfm transforms/talairach.xfm <x:talairach_afd>`. A status other than 0 is a failed check.
- `transforms/talairach_avi.log` there and no `-use-mritotal`: shown: `awk -f <F>/bin/extract_talairach_avi_QA.awk <d>/mri/transforms/talairach_avi.log` and `tal_QC_AZS <the same log>` (shown, never run); the first one's output in `transforms/talairach_avi_QA.log`; `TalAviQA: <v>` and `z-score: <z>` [L]: `z = (v - 0.9781) / 0.0044` cut to a whole number (towards 0). `z` below -9: `WARNING: Talairach QA check failed!`, `z-score of <z> is <= threshold of -9`, an empty line: a failed check.
- **A failed check** [L]: an empty line, `Manual Talairach alignment may be necessary, or`, `include the -notal-check flag to skip this test,`, `making sure the -notal-check flag follows -all`, `or -autorecon1 in the command string.`, `See:`, an empty line, `http://surfer.nmr.mgh.harvard.edu/fswiki/FsTutorial/Talairach`, an empty line. With `talairach` on and the usual atlas: `INFO: Retrying Talairach align using 3T-based atlas...`, an empty
  line, step 4 again from its head with that atlas and `-clean-tal`; it fails again: `INFO: Trying MINC mritotal to perform Talairach align...`, an empty line, step 4 with `talairach`; else an empty line, `ERROR: Talairach failed!`, an empty line, the error exit. (A longitudinal subject: at once.)

**6. `-synthmorph`**: `rca-talairach --s <s> --threads <n> [--force]`, `fs-synthmorph-reg --s <s> --threads <n> --i <d>/mri/orig.mgz --test` (no head; FS-1824).

**7. `nuintensitycor`** — *Nu Intensity Correction* · `mri`, not printed · `nu.mgz` new from `orig.mgz` · touch `nu` (the date, in every case). `mri_nu_correct.mni --i orig.mgz --o nu.mgz [--uchar transforms/talairach.xfm] [--cm] [--proto-iters 1000 --distance 50] --n <2> [--ants-n3] [--ants-n4] <x:mri_nu_correct.mni>` (`-3T`: the middle bracket, and `--n 1` whatever `-nuiterations` said; no transform: `WARNING:
transforms/talairach.xfm does not exist!`, `It will not be used by mri_nu_correct.mni.` [L], not with `-dontrun`), `mri_add_xform_to_header -c <d>/mri/transforms/talairach.xfm nu.mgz nu.mgz`. `-skip-nu-intensity-cor`: `nu.mgz` removed and made a link to `orig.mgz`, silent.

**8. `normalization`** — *Intensity Normalization* · `mri` · always · touch `inorm1`. `mri_normalize -g <1> <seed> [-f <d>/tmp/control.dat] [-n <norm3diters>] [-b <norm1-b>] [-n <norm1-n>] [-mprage] [-washu_mprage] [-noconform] <x:mri_normalize> nu.mgz T1.mgz`.

**8a. `-fix-mca-dura`** — *MCADura Segmentation* (38, an empty line before the title) · - · `mca-dura.mgz` new from `nu.mgz` (else `MCADura Segmentation does not need to be updated` [SLC]): `mri_mcadura_seg --i <nu> --o <it> --threads <n> [--synthmorphdir <d>/mri/transforms/synthmorph.1.0mm.1.0mm] <x>` (`plain L`, `bare`). **`-fix-vsinus`** — *VSinus Segmentation*, the same way: `mri_vsinus_seg --s <s> --rca-synthseg
--threads <n> [--synthmorphdir ...] <x>` (FS-1825).

**9. `skullstrip`**. With `-synthstrip` (no head): `brainmask.mgz` new from `T1.mgz` and `synthstrip.mgz`: `mri_mask <T1> <synthstrip> <brainmask>` (`bare`). Else — *Skull Stripping* · `mri` · always · touch `skull_strip`:
- `mri/orig/rawmask.mgz` there: straight to the last point.
- The watershed's flags, in this order: `-n` | nothing | `-wat` | `-wat+temp` | `-atlas` (`-watershed`), `-less`, `-more`, `-atlas` (`-wsatlas`), `-copy`, `-s <c> <r> <s>`, `-h <height>` (`-wsthresh`; else the number in `optimal_preflood_height`, `Using optimal preflood height of <h>` [L]); either height ends `-multistrip`.
- With the atlas (`-wsgcaatlas`, on) or `-multistrip`, not with `-wstalxfm`: `transforms/talairach_with_skull.lta` missing or `-clean-lta`, and no `-no-emreg-strip`: `mri_em_register <cblum> <hemi> -skull <x:mri_em_register> nu.mgz <gca-dir>/<atlas with skull> transforms/talairach_with_skull.lta`, touch `skull.lta`.
- `mri_watershed [-keep brainmask.auto.mgz brainmask.mgz brainmask.mgz] [-T1] [-brain_atlas <gca-dir>/<atlas with skull> transforms/talairach_with_skull.lta] <flags> <x:mri_watershed> T1.mgz brainmask.auto.mgz` (`-keep` when both are there and no `-clean-bm`; `-wstalxfm`: `transforms/talairach.xfm`; `optimal_skullstrip_invol`'s word in the place of `T1`, `-T1` for `T1` alone; `orig`: then `mri_mask T1.mgz brainmask.auto.mgz
  brainmask.auto.mgz`).
- `-multistrip`: for `orig`, `orig_nu`, `T1` and each height (`5 10 20 30`, or `WATERSHED_PREFLOOD_HEIGHTS`) `mri_watershed [-keep brainmask.auto.mgz brainmask.mgz <out>] [-brain_atlas <atlas with skull> transforms/talairach_with_skull.lta] <flags> -h <height> <x> <volume>.mgz <out>`, `<out>` = `brainmask_<volume>_PFH<height>.auto.mgz`, all side by side, `-parallel` or not; one that fails: `WARNING: Some multi-skullstrip operations may have failed!`, `         Continuing multi-skullstrip with the
  others...` [LC]. Then `mri_mask T1.mgz <out> <out>` for `orig`'s, side by side. Then for each that is there `mri_log_likelihood -orig T1.mgz <out> <x:mri_log_likelihood> <atlas> transforms/talairach_with_skull.lta`: the last line it prints is its likelihood, `<out> log_likelihood= <v>` [L]; the largest (`nan` left out; above -9999999999) is copied to `brainmask.auto.mgz`; `Optimal input vol: <v>, pre-flood height= <h>, results in log_likelihood= <l>` [L], the two words
  into `optimal_skullstrip_invol`, `optimal_preflood_height`; touch `log_likelihood`. None: `ERROR: failure in calculating best preflood height param.`, the error exit.
- `-gcut`: `rm -f brainmask.gcuts.mgz`, six lines of advice [L], `mri_gcut <x:mri_gcut> -110 -mult brainmask.auto.mgz T1.mgz brainmask.auto.mgz brainmask.gcuts.mgz`; that file there: `mri_binarize --i brainmask.gcuts.mgz --o brainmask.gcuts.mgz --binval 999 --min 1`.
- **`brainmask.mgz`** there and no `-clean-bm`: [LC] an empty line, `INFO: brainmask.mgz already exists!`, `It will not be overwritten.`, `This is done to retain any edits made to brainmask.mgz.`, `Add the -clean-bm flag to recon-all to overwrite brainmask.mgz.`, an empty line. Else `cp brainmask.auto.mgz brainmask.mgz` (`bare`, after a second); with `orig/rawmask.mgz`: `Masking T1 with external brain mask` [L], `mri_vol2vol --mov orig/rawmask.mgz --targ orig.mgz --regheader --o
  mask.mgz --nearest`, `mri_mask T1.mgz mask.mgz brainmask.mgz` (`bare`).

**10. `gcareg`** — *EM Registration* (37) · `mri` · always · touch `em_register`. `mri_em_register <cblum> [-lh -spacing 4 -s 7 | -rh -spacing 4 -s 7] -uns 3 -mask <brainmask.mgz | extern.emreg.mask.mgz> <x:mri_em_register> nu.mgz <atlas> transforms/talairach.lta`. `-no-emreg-aseg`: the link of 4a again, silent.

**11. `canorm`** — *CA Normalize* (38) · `mri` · always · touch `ca_normalize`. `mri_ca_normalize [-f <d>/tmp/control.dat] <cblum> <hemi> -c ctrl_pts.mgz -mask brainmask.mgz <x> nu.mgz <atlas> transforms/talairach.lta norm.mgz`.

**12. `careg`** — *CA Reg* (38) · `mri` · always (its sources are compared and nothing follows from it) · touch `ca_register`. `mri_ca_register <cblum> <hemi> [-n <n>] [-tol <t>] [-uncompress] [-bigventricles -smoothness 0.5 | -nobigventricles] [-secondpassrenorm] -T transforms/talairach.lta [-twm <d>/tmp/twm.dat] -align-after -mask brainmask.mgz <x> norm.mgz <atlas> transforms/talairach.m3z`. A failure: `ERROR:
mri_ca_register with non-zero status <s>` [L], the error exit. With `-gcatrain-iter`'s name `.<name>` stands before each ending of steps 10 to 12: `talairach.<name>.lta`, `norm.<name>.mgz`, `ctrl_pts.<name>.mgz`, `talairach.<name>.m3z`.

**13. `rmneck`** — *Remove Neck* (38) · `mri`, not printed · touch `mri_remove_neck`: `mri_remove_neck -radius 25 <x> nu.mgz <transforms/talairach.m3z; not there: talairach.lta, with INFO: transforms/talairach.m3z not found, using talairach.lta instead [LC]> <atlas> nu_noneck.mgz`. **`skull-lta`** — *SkullLTA* (38), the same, touch `skull_2.lta`: `mri_em_register <cblum> <hemi> -skull -t transforms/talairach.lta <x> nu_noneck.mgz <atlas with skull>
transforms/talairach_with_skull_2.lta`.

**14. `-fix-ento-wm`** — *EntoWM Segmentation* (38, an empty line before) · - · `entowm.mgz` new from `nu.mgz` (else `EntoWM Segmentation does not need to be updated` [SLC]): `mri_entowm_seg --s <s> --conform --threads <n> <x>` (`plain L`, `bare`). In every case the lines of `stats/entowm.stats` without `#` [L]; for a hemisphere of the call its rows `wm-<h>`: the first volume (third word) below 200 or the second below 50: `WARNING: entowm has very low volumes so not
using it to edit GA of cortex label` [L], `-fix-ga` off (FS-1826).

**15. `calabel`** (not with `-synthseg`) — *SubCort Seg* (38) · `mri`, not printed · always · no touch file.
- `-clean-aseg`: `rm -f aseg.presurf.mgz aseg.manedit.mgz` (`bare`).
- `aseg.presurf.mgz` and `aseg.auto.mgz` there: `mri_seg_diff --seg1 aseg.auto.mgz --seg2 aseg.presurf.mgz --diff aseg.manedit.mgz`; with an `aseg.manedit.mgz`: `mri_seg_diff --seg1 aseg.auto.mgz --seg2 aseg.presurf.mgz --diff aseg.manedit.tmp.mgz`, and, when that was made, `mri_seg_diff --seg aseg.manedit.mgz --diff-in aseg.manedit.tmp.mgz --merged aseg.manedit.mgz` and the temporary one removed (`bare`). With `-dontrun` three lines after each: `INFO: mri_seg_diff was not actually executed,`, `so subsequent commands (shown with
  -dontrun)`, `may not have accurate arguments!`.
- `mri_ca_label -relabel_unlikely 9 .3 -prior 0.5 -align <cblum> <hemi> [-nowmsa] [-cblum-from-seg <d>/mri/synthseg.rca.mgz] <x> norm.mgz transforms/talairach.m3z <atlas> aseg.auto_noCCseg.mgz` (a failure: FS-1827). `scripts/CblumFromSynthSeg.txt` made or removed.

**16. `ccseg`** — *CC Seg* (38) · -: `seg2cc --s <s> <hemi>`. **`asegmerge`** (always after it) — *Merge ASeg* (38) · `mri`, not printed · touch `asegmerge`: with an `aseg.manedit.mgz` always `mri_seg_diff --seg aseg.auto.mgz --diff-in aseg.manedit.mgz --merged aseg.presurf.mgz` (the three lines with `-dontrun`), else, new from `aseg.auto.mgz`, `cp aseg.auto.mgz aseg.presurf.mgz` (`bare`).

**17. `normalization2`** — *Intensity Normalization2* · `mri` (printed only when it runs) · `brain.mgz` new from `aseg.presurf.mgz`, `brainmask.mgz`, the control points when they count, `norm.mgz` · touch `inorm2` (when it runs). `mri_normalize <seed> [-f <control.dat>] [-n <norm3diters>] [-b <norm2-b>] [-n <norm2-n>] [-mprage] [-washu_mprage] [-noconform] [-aseg aseg.presurf.mgz] -mask brainmask.mgz <x> norm.mgz brain.mgz` (`norm.mgz` as not there: `mri_normalize <seed> ... <x> brainmask.mgz brain.mgz`; `-noaseg-inorm2`: no `-aseg`). Not new: nothing is said.

**18. `maskbfs`** — *Mask BFS* · `mri` · always · no touch file.
- `mri_mask -T 5 <x:mri_mask> brain.mgz brainmask.mgz brain.finalsurfs.mgz`; `-fix-mca-dura`, `-fix-vsinus`: `mri_mask -oval 1 -invert brain.finalsurfs.mgz <d>/mri/mca-dura.mgz brain.finalsurfs.mgz`, `vsinus.mgz` the same (neither shown with `-dontrun`).
- `brain.finalsurfs.manedit.mgz` there: `mri_mask -transfer 255 -keep_mask_deletion_edits brain.finalsurfs.mgz brain.finalsurfs.manedit.mgz brain.finalsurfs.mgz`. Else: `-fix-ento-wm`: `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 2 <255> <255> <x:bfsfixentowm> brain.finalsurfs.mgz brain.finalsurfs.mgz`; `-fix-acj`: `mri_edit_wm_with_aseg -sa-fix-acj aseg.presurf.mgz <255> <255> <x:bfsfixacj> brain.finalsurfs.mgz brain.finalsurfs.mgz` (110 for 255 with `-topofit`); `cp
  brain.finalsurfs.mgz brain.finalsurfs.manedit.mgz` (`plain L`, `bare`).

**19. `segmentation`** — *WM Segmentation* · `mri`, not printed · touch `wmsegment`.
- `wm.mgz` there and no `-clean-wm`: `mri_binarize --i wm.mgz --min 255 --max 255 --o wm255.mgz --count wm255.txt`, `mri_binarize --i wm.mgz --min 1 --max 1 --o wm1.mgz --count wm1.txt`, `rm wm1.mgz wm255.mgz` (`bare`). The first words of the two counts: not both `0` (with `-dontrun` and no such files, too): `Found wm edits: <n> deletes, <n> fills` [L] (the numbers empty where the files are not there), `cp wm.mgz wm.seg.mgz`.
- `antsdn.brain.mgz` new from `brain.mgz` (not with `-no-ants-denoise`): `AntsDenoiseImageFs -i brain.mgz -o antsdn.brain.mgz`. `wm.seg.mgz` new from it (or `brain.mgz`): `mri_segment -wsizemm <13> [-thicken 0] [-keep] [-mprage] [-washu_mprage] [-wlo <v>] [-ghi <v>] <x> <antsdn.brain.mgz> wm.seg.mgz` (`-keep`: `wm.mgz` and `wm.seg.mgz` there, no `-clean-wm`), `scripts/wmseg-from-aseg` removed. (So after the `cp` above it is not made again.)
- `-wmseg-from-aseg` in its place, always: `mri_binarize --i aseg.presurf.mgz --match 2 41 --o wm.mask-from-aseg.presurf.mgz`, `mri_mask brain.mgz wm.mask-from-aseg.presurf.mgz wm.seg.mgz`, `mri_convert wm.seg.mgz -odt uchar --no_scale 1 wm.seg.mgz`, `scripts/wmseg-from-aseg` made.
- With a segmentation: `mri_edit_wm_with_aseg [-keep-in] [-fix-ento-wm entowm.mgz 3 255 255] [-fix-acj <aseg> 255 255] [-wmsa aseg.presurf.mgz] [-fill-seg-wm] <x> wm.seg.mgz brain.mgz <aseg> wm.asegedit.mgz` (`-keep-in` without `-clean-wm`; `<aseg>`: `aseg.presurf.mgz`, with `-synthseg-for-surf` `synthseg.rca.mgz`, here and in every later step; `-wmsa` with that flag, `-fill-seg-wm` with `-synthseg`).
- `mri_pretess [-keep] <x> <wm.asegedit.mgz> wm <norm.mgz> wm.mgz` (`-keep`: a `wm.mgz` there and no `-clean-wm`; no segmentation: `wm.seg.mgz`; no `norm.mgz`: `brain.mgz`). `-fix-ento-wm`: `Fixing entowm in wm.mgz` [LC], `mri_edit_wm_with_aseg -sa-fix-ento-wm entowm.mgz 3 255 255 wm.mgz wm.mgz`; `-fix-acj`: `Fixing ACJ in wm.mgz` [LC], `mri_edit_wm_with_aseg -sa-fix-acj <aseg> 255 255 wm.mgz wm.mgz`.

**20. `fill`** — *Fill* · `mri` · always · touch `fill`. `mri_fill -a ../scripts/ponscc.cut.log [-Pv <c> <r> <s>] [-Cv <c> <r> <s>] [-lhv <c> <r> <s>] [-rhv <c> <r> <s>] [-xform transforms/talairach.lta] [-lhonly | -rhonly] [-segmentation <aseg>] [-topofix norm.mgz] [-ctab <F>/SubCorticalMassLUT.txt [-auto-man filled.auto.mgz filled.mgz ../tmp/filled.edits.txt]] <x> wm.mgz filled.mgz` (`-xform` when it is there; `-topofix` with `-use-new-fixer` alone; `-auto-man` when both are there). No
`filled.auto.mgz` yet: ` cp filled.mgz filled.auto.mgz` (`plain`, a blank before it; `bare`).

**21. `-topofit`**: `topofit --s <s> --threads <n> --ico7 [--<h>] [--sphere] [--gpu] [--force] <x:rca-topofit>`.

*Steps 22 to 26 are left out for a longitudinal subject.*

**22. `tessellate`** — *Tessellate <h>* · `scripts` · always · touch `<h>.tessellate`. `<v>` 255 left, 127 right: `mri_pretess <x> ../mri/filled.mgz <v> ../mri/<norm.mgz> ../mri/filled-pretess<v>.mgz` (`brain.mgz` where `norm.mgz` counts as not there), `mri_tessellate <x> ../mri/filled-pretess<v>.mgz <v> ../surf/<h>.orig.nofix`, `rm -f ../mri/filled-pretess<v>.mgz` (`bare`), `mris_extract_main_component <x> ../surf/<h>.orig.nofix ../surf/<h>.orig.nofix`. `-decimate`: `mri_tessellate <x> ../mri/filled-pretess<v>.mgz <v> ../surf/<h>.orig.nofix.predec`, `mris_extract_main_component <x> ../surf/<h>.orig.nofix.predec ../surf/<h>.orig.nofix.predec`, then `mris_remesh
--desired-face-area <0.5> --input ../surf/<h>.orig.nofix.predec --output ../surf/<h>.orig.nofix`.

**23. `smooth1`** — *Smooth1 <h>* · `scripts` · (||) · touch `<h>.smoothwm1`: `mris_smooth -nw <seed> <x> ../surf/<h>.orig.nofix ../surf/<h>.smoothwm.nofix`.
**24. `inflate1`** — *Inflation1 <h>* · `scripts` · (||) · `<h>.inflate1`: `mris_inflate -no-save-sulc <x> ../surf/<h>.smoothwm.nofix ../surf/<h>.inflated.nofix`.
**25. `qsphere`** — *QSphere <h>* · `scripts` · (||) · `<h>.qsphere`: `mris_sphere -q -p 6 -a 128 <seed> <x> ../surf/<h>.inflated.nofix ../surf/<h>.qsphere.nofix`.

**26. `fix`** · `scripts` · always · `<h>.topofix` (the last command: `rm -f ../surf/<h>.inflated`). `<out>`: `orig.premesh`, with `-no-remesh` `orig`.
- *Fix Topology <h>* (no rule), (||): `mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out <out> [-ga] [-diagonly] <seed> <x> <s> <h>`.
- For each: `mris_euler_number ../surf/<h>.<out>` (not shown with `-dontrun`), its output in the log afterwards (a failure: run again to show it, the error exit). A `total defect index` other than 0: `mris_fix_topology failed on <h>! (euler number != 2)`, `Trying new mris_topo_fixer on <h>...` [L], `cp ../surf/<h>.orig.nofix ../surf/<h>.<out>`.
- `defect2seg --s <s> [--<h>-only] [--cortex]` (`silent`).
- The hemispheres that failed, or all with `-use-new-fixer` (then without the points above): `cp ../surf/<h>.qsphere.nofix ../surf/<h>.qsphere`, `cp ../surf/<h>.smoothwm.nofix ../surf/<h>.smoothwm`, (||) `mris_topo_fixer -orig_name orig.nofix -out_name <out> -mgz -warnings <seed> <x> <s> <h>`.
- Not with `-no-remesh`: `mris_remesh --remesh --iters 3 --input <d>/surf/<h>.orig.premesh --output <d>/surf/<h>.orig <x:mris_remesh-quality>`. Then for each hemisphere the folder, `mris_remove_intersection <x> ../surf/<h>.orig ../surf/<h>.orig`, `rm -f ../surf/<h>.inflated` (`bare`).

**27. `autodetgwstats`** — *AutoDetGWStats <h>* (no status) · `mri` · `plain` · `../surf/autodet.gw.stats.<h>.dat` new from `brain.finalsurfs.mgz`, `wm.mgz`, the surface · `<h>.autodet.gw.stats` (when it runs): `mris_autodet_gwstats --o ../surf/autodet.gw.stats.<h>.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf ../surf/<h>.orig.premesh [-wlo <v>] [-ghi <v>] <x>` (`-no-remesh`: `mris_autodet_gwstats ... --surf ../surf/<h>.orig [-wlo <v>] [-ghi <v>] <x>`). Not new: `  Update not needed` (two blanks).

**28. `-stopmask-scm`** (with white-preaparc or whitesurfs) — *StopMaskSCM* (no status) · - · `mri/stopmask.scm.mgz` new from `filled.auto.mgz`, `filled.mgz`, `wm.mgz`, `brain.finalsurfs.mgz`, `<aseg>` · `stopmask.scm.txt` (its name): `mri_stopmask --o <it> --aseg <aseg> --filled <filled.auto> <filled> --wm <wm> --bfs <brain.finalsurfs> --lv --wmsa 1 <x:StopMaskSCM>` (`silent`). In every case then `  StopMaskSCM update not needed` (FS-1832).

**29. `white-preaparc`** — *WhitePreAparc <h>* (no status) · `mri` · `plain` · `<h>.white.preaparc` new from the limits, `brain.finalsurfs.mgz`, `wm.mgz`, `<h>.orig`, `<aseg>`, the stop mask · `<h>.white.preaparc`: `mris_place_surface --adgws-in ../surf/autodet.gw.stats.<h>.dat --wm wm.mgz --threads <n> --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.orig --o ../surf/<h>.white.preaparc --white [--seg <aseg>] [--restore-255] --nsmooth 5 [--n_averages <n>] [--stopmask <it>]
<x:WhitePreAparc>` (`--restore-255` with `-fix-ento-wm` or `-fix-acj`).

**30. `cortex-label`** · `mri`. For each hemisphere — *CortexLabel <h>* (no status) · `<h>.cortex`: `label-cortex --s <s> --<h> [--fix-ga] [--force-update] <x:CortexLabel>` (`silent`; with `-dontrun` `   Update not needed` [LC]). — *CortexLabel+HipAmyg <h>* (no status) · `plain` · `../label/<h>.cortex+hipamyg.label` new from `<h>.white.preaparc`, `<aseg>` · `<h>.cortex+hipamyg`: `mri_label2label --label-cortex ../surf/<h>.white.preaparc <aseg> 1 ../label/<h>.cortex+hipamyg.label
<x:CortexLabelHA>`.

**31. `smooth2`** — *Smooth2 <h>* · `scripts` · (||) · `<h>.smoothwm2`: `mris_smooth -n 3 -nw <seed> <x> ../surf/<h>.white.preaparc ../surf/<h>.smoothwm`.
**32. `inflate2`** — *Inflation2 <h>* · `scripts` · (||) · `<h>.inflate2`: `mris_inflate <x> ../surf/<h>.smoothwm ../surf/<h>.inflated`.
**33. `curvHK`** — *Curv .H and .K <h>* · `surf` · (||) · `<h>.white.H.K`, `<h>.inflate.H.K`: `mris_curvature -w <seed> <x> <h>.white.preaparc`; `rm -f <h>.white.H`, `ln -s <h>.white.preaparc.H <h>.white.H`, `rm -f <h>.white.K`, `ln -s <h>.white.preaparc.K <h>.white.K` (`plain L`, `bare`; the two of a letter are shown together, then run); `mris_curvature <seed> -thresh .999 -n -a 5 -w -distances 10 10 <x> <h>.inflated`. With `-parallel` all of them side by side, after `cd <surf>` and `reconbatchjobs <log> <files>` [L] (FS-1833). Then a missing `<h>.white.H` or `<h>.inflated.H`:
the folder and `Cannot find <it>` [L], the error exit.
**34. `sphere`** — *Sphere <h>* · `scripts` · (||) · `<h>.sphmorph`: `mris_sphere -threads <n> <seed> [-remove_negative 1] <x> ../surf/<h>.inflated ../surf/<h>.sphere`; without `-parallel` the command once more, `plain L`.
**35. `surfreg`** — *Surf Reg * (two blanks before the date; no rule) · -: `rca-surfreg --s <s> --threads <n> --tif-path <avgcurvtifpath> --tif-name <avgcurvtif> [--<h>] [--usenoneg] [--josa] [--force] [--expert <scripts/expert-options>]` (`plain L`; with `-dontrun` it is not shown; FS-1834).
**36. `jacobian_white`** — *Jacobian white <h>* · `scripts` · (||) · `<h>.jacobian_white`: `mris_jacobian ../surf/<h>.white.preaparc ../surf/<h>.sphere.reg ../surf/<h>.jacobian_white`. **`jacobian_dist0`** — *Jacobian dist0 <h>*, the same: `mris_register -curv -norot -jacobian ../surf/<h>.jacobian_dist0 -dist 0 <x:mris_register> ../surf/<h>.sphere.reg <avgcurvtifpath>/<h>.<avgcurvtif> ../surf/<h>.sphere.dist0.jacobian.reg`.
**37. `avgcurv`** — *AvgCurv <h>* · `scripts` · (||) · `<h>.avgcurv`: `mrisp_paint -a 5 <x> <avgcurvtifpath>/<h>.<avgcurvtif>#6 ../surf/<h>.sphere.reg ../surf/<h>.avg_curv`.
**38. `cortparc`** — *Cortical Parc <h>* (41) · `scripts` · (||) · `<h>.aparc`: `mris_ca_label [-l ../label/<h>.cortex.label -aseg ../mri/<aseg>] <seed> <x> <s> <h> ../surf/<h>.sphere.reg <gcs-dir>/<h>.<gcs> ../label/<h>.aparc.annot`.

**39. `-high-myelin <f>`** — *HighMyelinLabel <h>* (no rule, no status) · - · `label/<h>.high-myelin.label` new from `<F>/subjects/fsaverage/surf/<h>.sphere.reg`, `.../label/<h>.high-myelin.label`, `surf/<h>.sphere.reg` (else `   <h>.high-myelin.label update not needed` [LC]): `mris_apply_reg --src-label <the label> --streg <fsaverage's sphere.reg> <the subject's> --trg <it>` (`silent`).

**40. `-conf2hires`** in the place of 41 to 43: `conf2hires --threads <n> [--T2] [--FLAIR] [--first-peak-d1] [--high-myelin <f>] [--stopmask <it>] --s <s> <--cubic | --trilin> [--force-update] <x>` (`plain L`, then once more as usual), touch `conf2hires` (no ending).

**41. `whitesurfs`** — *WhiteSurfs <h>* (no status) · `mri` · `plain` · `<h>.white` new from `<h>.white.preaparc`, the limits, `brain.finalsurfs.mgz`, `wm.mgz`, `<h>.cortex.label`, the high-myelin label, `surf/repos.<h>.white.json` when it is there, `<aseg>`, the stop mask · `<h>.white`: `mris_place_surface --adgws-in ../surf/autodet.gw.stats.<h>.dat --seg <aseg> --threads <n> --wm wm.mgz --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.white.preaparc --o ../surf/<h>.white --white --nsmooth 0
--rip-label ../label/<h>.cortex.label --rip-bg --rip-surf ../surf/<h>.white.preaparc --aparc ../label/<h>.aparc.annot [--rip-wmsa] [--rip-lesion] [--first-peak-d1] [--n_averages <n>] [--stopmask <it>] [--restore-255] [--alt-border-low <label> <f>] <x:PlaceWhiteSurf>`. When it ran and that file is there: `mris_reposition_surface -s ../surf/<h>.white -v brain.finalsurfs.mgz -p <the file> -o ../surf/<h>.white <x:ReposWhiteSurf>` (`plain`), touch `repos.<h>.white`.

**42. `pialsurfs`** — *T1PialSurf <h>* (no status) · `mri` · `plain` · `<h>.pial.T1` new from `<h>.white`, the limits, `brain.finalsurfs.mgz`, `wm.mgz`, `<h>.cortex.label`, `<h>.cortex+hipamyg.label`, `surf/repos.<h>.pial.json` (not with a second image), `<aseg>` · `<h>.pial`: `mris_place_surface --adgws-in ... --seg <aseg> --threads <n> --wm wm.mgz --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.white --o ../surf/<h>.pial.T1 --pial --nsmooth 0 --rip-label ../label/<h>.cortex+hipamyg.label
--pin-medial-wall ../label/<h>.cortex.label --aparc ../label/<h>.aparc.annot --repulse-surf ../surf/<h>.white --white-surf ../surf/<h>.white [--first-peak-d1] [--restore-255] [--n_averages <n>] <x:PlaceT1PialSurf>`. When it ran and no second image is asked for: `<h>.pial` is made a link to `<h>.pial.T1`, and `mris_reposition_surface` as in 41 (`<x:ReposPialSurf>`, touch `repos.<h>.pial`).

**43. `T2pial`, `FLAIRpial`** — *Refine Pial Surfs w/ T2/FLAIR* · `scripts`, not printed. `<M>`: `T2` or `FLAIR`. `mri/<M>.mgz` not there:
- `bbregister --s <s> --mov <d>/mri/orig/<M>raw.mgz --lta <d>/mri/transforms/<M>raw.auto.lta --init-<coreg> --T2 --gm-proj-abs 2 --wm-proj-abs 1 <x:bbregister> [--lh-only | --rh-only] --no-coreg-ref-mask` (`--T2` for FLAIR too). `transforms/<M>raw.lta` is its copy (`cp <d>/mri/transforms/<M>raw.auto.lta <d>/mri/transforms/<M>raw.lta`), unless both were there **before** and differed in a line without `#` and without `filename` (a person's edit stays).
- `mri_convert -odt float -at <d>/mri/transforms/<M>raw.lta [-rt cubic -ns 1] -rl <d>/mri/orig.mgz <d>/mri/orig/<M>raw.mgz <d>/mri/<M>.prenorm.mgz` (`silent`).
- `mri_normalize <seed> -sigma 0.5 -nonmax_suppress 0 -min_dist 1 -aseg <d>/mri/aseg.presurf.mgz -surface <d>/surf/<h>.white identity.nofile ... <d>/mri/<M>.prenorm.mgz <d>/mri/<M>.norm.mgz`.
Then always `mri_mask -transfer 255 -keep_mask_deletion_edits <d>/mri/<M>.norm.mgz <d>/mri/brain.finalsurfs.mgz <d>/mri/<M>.mgz` (`FS_RCA_T2_MASK_71` 0: `-T 1` for the two options). Then for each hemisphere — *MMPialSurf <h>* (no status) · `mri` · `plain` · `<h>.pial.<M>` new from `<h>.pial.T1`, `brain.finalsurfs.mgz`, the two labels, `<h>.white`, the limits, `wm.mgz`, `surf/repos.<h>.pial.json`, `<M>.mgz` · no touch file: `mris_place_surface --adgws-in ... --seg <aseg> --wm wm.mgz --threads <n>
--invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.pial.T1 --o ../surf/<h>.pial.<M> --pial --nsmooth 0 --rip-label ../label/<h>.cortex+hipamyg.label --pin-medial-wall ../label/<h>.cortex.label --white-surf ../surf/<h>.white --aparc ../label/<h>.aparc.annot --repulse-surf ../surf/<h>.white --mmvol <M>.mgz <M> [--n_averages <n>] <x:PlaceMMPialSurf>`; `<h>.pial` a link to it; the points as in 42.

**44. In every call**, for each hemisphere, in `mri`, `plain`, no rule, no touch file, for what is there:
- `<h>.white`: *white curv <h>*: `mris_place_surface --curv-map ../surf/<h>.white 2 10 ../surf/<h>.curv <x:whitecurv>`; *white area <h>*: `mris_place_surface --area-map ../surf/<h>.white ../surf/<h>.area <x:whitearea>`. `<h>.pial`: *pial curv <h>*: `mris_place_surface --curv-map ../surf/<h>.pial 2 10 ../surf/<h>.curv.pial <x:pialcurv>`; *pial area <h>*: `mris_place_surface --area-map ../surf/<h>.pial ../surf/<h>.area.pial <x:pialarea>`. Each new from its surface.
- Both: *thickness <h>*: `mris_place_surface --thickness ../surf/<h>.white ../surf/<h>.pial 20 5 ../surf/<h>.thickness`, new from both. *area and vertex vol <h>*: `cd <mri>` alone, `vertexvol --s <s> --<h> --th3 <x:vertexvol>` (`silent`), when `<h>.area.mid` is older than `<h>.area` or `<h>.area.pial`, or `<h>.volume` than the two surfaces.

**45. `curvstats`** — *Curvature Stats <h>* (an empty line, then 41) · `surf` · `<h>.curvstats`: `mris_curvature_stats -m --writeCurvatureFiles -G -o ../stats/<h>.curv.stats -F smoothwm <x> <s> <h> curv sulc`.
**46. `cortribbon`** — *Cortical ribbon mask* · `mri` · `cortical_ribbon`: `mris_volmask --aseg_name aseg.presurf --label_left_white 2 --label_left_ribbon 3 --label_right_white 41 --label_right_ribbon 42 --save_ribbon --parallel [--lh-only | --rh-only] <x> <s>`.
**47. `cortparc2`** — *Cortical Parc 2 <h>* (41) · `scripts` · (||) · `<h>.aparc2`: `mris_ca_label [-l ../label/<h>.cortex.label -aseg ../mri/<aseg>] <seed> <x> <s> <h> ../surf/<h>.sphere.reg <gcs-dir>/<h>.CDaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs ../label/<h>.aparc.a2009s.annot`. **`cortparc3`** — *Cortical Parc 3 <h>* (41), the same touch file: `mris_ca_label [-l ../label/<h>.cortex.label -aseg ../mri/<aseg>] <seed> <x> <s> <h> ../surf/<h>.sphere.reg <gcs-dir>/<h>.DKTaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs
../label/<h>.aparc.DKTatlas.annot`.
**48. `pctsurfcon`** — *WM/GM Contrast <h>* (41) · `scripts` · (||) · `<h>.pctsurfcon`: `pctsurfcon --s <s> --<h>-only` (its expert options are read and not given).
**49. `hyporelabel`** — *Relabel Hypointensities* (41) · `mri` · `relabelhypos`: `mri_relabel_hypointensities <x> <hemi> aseg.presurf.mgz ../surf aseg.presurf.hypos.mgz`; `-nowmsa`: `cp aseg.presurf.mgz aseg.presurf.hypos.mgz`.
**50. `apas2aseg`** — *APas-to-ASeg* (41) · `mri` · `aseg.mgz` new from `aseg.presurf.hypos.mgz` and each hemisphere's cortex label, white and pial surface (not the ribbon) · `apas2aseg`: `mri_surf2volseg --o aseg.mgz --i aseg.presurf.hypos.mgz --fix-presurf-with-ribbon <d>/mri/ribbon.mgz --threads <n> [--lh-cortex-mask <d>/label/lh.cortex.label --lh-white <d>/surf/lh.white --lh-pial <d>/surf/lh.pial] [--rh-cortex-mask <d>/label/rh.cortex.label --rh-white <d>/surf/rh.white --rh-pial <d>/surf/rh.pial] [--lh | --rh] <x:mri_surf2volseg-aseg>`. Not new: `Updated not needed forf
aseg.mgz` [L].
**51.** Any of segstats, parcstats, 2, 3, wmparc, both hemispheres: `mri_brainvol_stats --subject <s>` (no head).
**52. `aparc2aseg`** — *AParc-to-ASeg <parcellation>* (41), three times: `aparc`, `aparc.a2009s`, `aparc.DKTatlas` · `mri` · `<p>+aseg.mgz` new from `aseg.mgz`, and each hemisphere's `<p>.annot`, cortex label and two surfaces · `apas2aseg` (that name again): `mri_surf2volseg --o <p>+aseg.mgz --label-cortex --i aseg.mgz --threads <n> [--lh-annot <d>/label/lh.<p>.annot <1000> --lh-cortex-mask <d>/label/lh.cortex.label --lh-white <d>/surf/lh.white --lh-pial <d>/surf/lh.pial] [--rh-annot
<d>/label/rh.<p>.annot <2000> --rh-cortex-mask <d>/label/rh.cortex.label --rh-white <d>/surf/rh.white --rh-pial <d>/surf/rh.pial] [--lh | --rh] <x>` (the options under `mri_surf2volseg-<p>+aseg`; `a2009s`: 11100, 12100; one hemisphere: the other's words are left out, in 50 and 53 too).
**53. `wmparc`** — *WMParc* (41) · `mri` · `wmparc.mgz` new from `aparc+aseg.mgz` and the same (`Updated not needed for wmparc.mgz`) · `apas2aseg`, `wmaparc.stats`: `mri_surf2volseg --o wmparc.mgz --label-wm --i aparc+aseg.mgz --threads <n> [--lh-annot <d>/label/lh.aparc.annot 3000 --lh-cortex-mask <d>/label/lh.cortex.label --lh-white <d>/surf/lh.white --lh-pial <d>/surf/lh.pial] [--rh-annot <d>/label/rh.aparc.annot 4000 --rh-cortex-mask <d>/label/rh.cortex.label --rh-white <d>/surf/rh.white --rh-pial <d>/surf/rh.pial] [--lh | --rh] <x:mri_surf2volseg-wmparc>`; then always, in `<d>`: `mri_segstats [--seed 1234] --seg mri/wmparc.mgz --sum stats/wmparc.stats --pv mri/norm.mgz --excludeid 0 --brainmask mri/brainmask.mgz --in mri/norm.mgz
--in-intensity-name norm --in-intensity-units MR --subject <s> --surf-wm-vol --ctab <F>/WMParcStatsLUT.txt [--etiv] [--stiv <d>/stats/synthseg.tiv.dat] [--no-global-stats]` (FS-1836; `--etiv` with a `talairach.xfm`, else `INFO: mri_segstats will not calculate eTIV`, `      due to missing talairach.xfm file` [L]).
**54. `parcstats`** — *Parcellation Stats <h>* (41) · `scripts` · (||; both surfaces of both hemispheres) · `<h>.aparcstats`: `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] [-cortex ../label/<h>.cortex.label] -f ../stats/<h>.aparc.stats -b -a ../label/<h>.aparc.annot -c ../label/aparc.annot.ctab <x> <s> <h> white`, then `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] [-cortex ../label/<h>.cortex.label] -f ../stats/<h>.aparc.pial.stats -b -a ../label/<h>.aparc.annot -c ../label/aparc.annot.ctab <x> <s> <h> pial` (`-no-th3` is the default here and in 55, 58, 60; `-noglobal` with one hemisphere).
**55. `parcstats2`** — *Parcellation Stats 2 <h>* (41), `<h>.aparcstats2`: `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] [-cortex ../label/<h>.cortex.label] -f ../stats/<h>.aparc.a2009s.stats -b -a ../label/<h>.aparc.a2009s.annot -c ../label/aparc.annot.a2009s.ctab <x> <s> <h> white`. **`parcstats3`** — *Parcellation Stats 3 <h>* (41), `<h>.aparcstats3`: `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] [-cortex
../label/<h>.cortex.label] -f ../stats/<h>.aparc.DKTatlas.stats -b -a ../label/<h>.aparc.DKTatlas.annot -c ../label/aparc.annot.DKTatlas.ctab <x> <s> <h> white`.
**56. `segstats`** — *ASeg Stats* · `<d>` · `segstats`: `mri_segstats [--seed 1234] --seg mri/aseg.mgz --sum stats/aseg.stats --pv mri/norm.mgz --empty --brainmask mri/brainmask.mgz --brain-vol-from-seg --excludeid 0 --excl-ctxgmwm [--supratent] --subcortgray --in mri/norm.mgz --in-intensity-name norm --in-intensity-units MR [--etiv] [--stiv <it>] [--surf-wm-vol [--surf-ctx-vol --totalgray]] [--euler] --ctab <F>/ASegStatsLUT.txt --subject <s> <x> [--no-global-stats]`. What is missing is said, each after an
empty line: `INFO: mri_segstats will not calculate Supratentorial`, `      due to missing ribbon.mgz file`; the two of 53; `INFO: ?h.pial surfaces not available to mri_segstats.`, `INFO: ?h.white surfaces not available to mri_segstats.` (each with an empty line after it, [SLC]).
**57. `aparc+aseg-stats`** — *AParcASeg Stats* · `<d>` · `aparc+aseg.stats`: `mri_segstats [--seed 1234] --seg mri/aparc+aseg.mgz --sum stats/aparc+aseg.stats --pv mri/norm.mgz --excludeid 0 --ctab-default --empty --brain-vol-from-seg --brainmask mri/brainmask.mgz --in mri/norm.mgz --in-intensity-name norm --in-intensity-units MR --subject <s> [--etiv] [--stiv <it>] <x> [--no-global-stats]`.

**58. `balabels`** · `label` · no touch file.
- `<S>/fsaverage` missing: `INFO: fsaverage subject does not exist in SUBJECTS_DIR` [LC]; without `label/lh.entorhinal_exvivo.thresh.label`: `INFO: fsaverage subject does not have uptodate *rhinal labels!`, [LC] an empty line, ` cd <S>; rm -Rf fsaverage; cd - `, an empty line, and it is removed. In both: `INFO: Creating symlink to fsaverage subject...`, the same three lines with `ln -s <F>/subjects/fsaverage`, and that is done.
- — *BA_exvivo Labels <h>*. The labels in four groups: `BA1_exvivo BA2_exvivo BA3a_exvivo BA3b_exvivo BA4a_exvivo`; `BA4p_exvivo BA6_exvivo BA44_exvivo BA45_exvivo`; `V1_exvivo V2_exvivo MT_exvivo entorhinal_exvivo perirhinal_exvivo`; `FG1.mpm.vpnl` to `FG4`, `hOc1.mpm.vpnl`, `hOc2`, `hOc3v`, `hOc4v`. For each, (||) by group: `mri_label2label --srcsubject fsaverage --srclabel <S>/fsaverage/label/<h>.<l>.label --trgsubject <s> --trglabel ./<h>.<l>.label --hemi <h> --regmethod surface`. One the average subject
  lacks: [LC] 73 dashes, `ERROR: Label <l> does not exist in SUBJECTS_DIR fsaverage!`, `       The fsaverage link probably points to an older freesurfer version`, ` <its name>`, 73 dashes, the error exit.
- `<h>.mpm.vpnl.annot` removed; `mris_label2annot --s <s> --ctab <F>/average/colortable_vpnl.txt --hemi <h> --a mpm.vpnl --maxstatwinner --noverbose --l <h>.FG1.mpm.vpnl.label ... --l <h>.hOc4v.mpm.vpnl.label`.
- The first three groups again with `.thresh.label` for `.label` on both sides.
- `mris_label2annot --s <s> --hemi <h> --ctab <F>/average/colortable_BA.txt --l <h>.BA1_exvivo.label ... --l <h>.MT_exvivo.label --l <h>.perirhinal_exvivo.label --l <h>.entorhinal_exvivo.label --a BA_exvivo --maxstatwinner --noverbose` (the labels in the groups' order but these two), `mris_label2annot --s <s> --hemi <h> --ctab <F>/average/colortable_BA_thresh.txt --l <h>.BA1_exvivo.thresh.label ... --l <h>.MT_exvivo.thresh.label --l <h>.perirhinal_exvivo.thresh.label --l <h>.entorhinal_exvivo.thresh.label --a BA_exvivo.thresh --maxstatwinner --noverbose`; an annotation that is there is removed first (`rm -fv`'s line on standard output, silent).
- `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] -f ../stats/<h>.BA_exvivo.stats -b -a ./<h>.BA_exvivo.annot -c ./BA_exvivo.ctab <x> <s> <h> white`; then `mris_anatomical_stats <-no-th3 | -th3> -mgz -f ../stats/<h>.BA_exvivo.thresh.stats [-noglobal] -b -a ./<h>.BA_exvivo.thresh.annot -c ./BA_exvivo.thresh.ctab <x> <s> <h> white`.

**59. `label_v1`** — *Label V1 <h>* (41) · `label` · (||) · `<h>.label_v1`: `predict_v1.sh [-p] -h <h> <s>` (`-p` with `-dontrun`); no `<S>/V1_average`: `ERROR: V1_average subject does not exist in SUBJECTS_DIR!` (standard output), the error exit.
**60. `label_exvivo_ec_avg`** · `label` — *Ex-vivo Entorhinal Cortex Label <h>*: `<S>/<h>.EC_average` missing: a link as in 58 (`INFO: <h>.EC_average subject does not exist in SUBJECTS_DIR`, `INFO: Creating symlink to <h>.EC_average subject...`); `mris_spherical_average -erode 1 -orig white -t 0.4 -o <s> label <h>.entorhinal <h> sphere.reg <h>.EC_average <h>.EC_exvivo_average.label`; `mris_anatomical_stats <-no-th3 | -th3> -mgz [-noglobal] -f ../stats/<h>.EC_exvivo_average.stats -b -l ./<h>.EC_exvivo_average.label <x> <s>
<h> white`.
**61. `lgi`** · `surf` — *Local Gyrification Index <h>* · (||): `mris_compute_lgi --i <h>.pial`.
**62. `qcache`**: `fsaverage` missing (and the target): the link of 58. For each hemisphere and measure — *Qdec Cache preproc <h> <measure> <target>* · `surf` (`-measuredir`) · (||): `mris_preproc --s <s> --hemi <h> --meas <m> --target <t> --out <h>.<m>.<t>.mgh [--surfdir <measuredir>]` (`.mgz` at a measure's end is left out of the names). Then for each hemisphere, measure and width — *Qdec Cache surf2surf <h> <measure> fwhm<w> <target>* · (||: all of them) · `<h>.<m>.<w>.qcache`: `mri_surf2surf --prune --s <t> --hemi <h>
--fwhm <w> --sval <h>.<m>.<t>.mgh --tval <h>.<m>.fwhm<w>.<t>.mgh <--cortex | --no-cortex>`. `-measuredir`: `mv -f -v` of each into `surf` (`silent`). `tmp.mris_preproc.*` removed.
**63. `vno_check`** — *Vno Match Check <h>* (41) · `scripts` · (||) · `<h>.vnomatchcheck`: `vno_match_check <s> <h>`.
**64. `subfields`**: `Running subfield segmentation scripts ---------------` [L]; for `segmentHA_T1.sh`, `segmentThalamicNuclei.sh`, `segmentBS.sh`: `#@# <it> <date> --------------`, the date, `cd <folder>`, `<it> <s>` [L] and the command as usual; 33 dashes, `Done with subfield scripts `. **`-termscript`**, in `<S>`: `Running termination scripts ---------------`, `Termination script <it> --------------`, the same; `Done with termination scripts `.

**The end.** `SET_FS_CMD_TIMING` set: the two copies of `recon-all.md` §4. An empty line, `Started at <date> `, `Ended   at <date>`, `#@#%# recon-all-run-time-hours <%6.3f>` [L]. `-notify`: `INFO: touching notification file <f>` [L], the file made. `IsRunning` removed. The done file: 30 dashes, `SUBJECT`, `START_TIME`, `END_TIME`, `RUNTIME_HOURS`, `USER`, `HOST`, `PROCESSOR`, `OS`, `UNAME`, `VERSION`, `CMDPATH`, `CMDARGS`, each with a blank and its value (`-dontrun` too). `recon-all -s <s> finished without error at
<date>`, standard output, log, status. `-mail <u>`: that line by `mail -s "<s> DONE <date>"`. `done` (standard output alone). `RECONALL_USAGE_FILE` naming a file that can be written: the date and the version's line added to it (not with `-dontrun`). Status 0.

## 6. A base and a longitudinal subject: what the steps do otherwise

Both always have the seeds on. **A base** (`-base`):

- 1: the runs, the average and `orig.mgz` are the base's own start's (`recon-all.md` §9a); only the field of view is looked at.
- 8: `mri_normalize -g <1> <seed> [-f <d>/tmp/control.dat] [-n <n>] [-b <v>] [-n <n>] [-mprage] [-washu_mprage] [-noconform] -W ctrl_vol.mgz bias_vol.mgz <x> nu.mgz T1.mgz`. 9: `mri_mask -keep_mask_deletion_edits T1.mgz brainmask_template.mgz brainmask.auto.mgz`, `mri_mask -transfer 255 -keep_mask_deletion_edits brainmask.auto.mgz brainmask_template.mgz brainmask.auto.mgz`, then the last point.
- 10: `mri_em_register <cblum> [-lh ...] -mask brainmask.mgz <x> norm_template.mgz <atlas> transforms/talairach.lta`. 11: `mri_ca_normalize ... -mask brainmask.mgz <x> norm_template.mgz <atlas> transforms/talairach.lta norm.mgz`. 48 is left out.

**A longitudinal subject** (`-long <tp> <base>`; `<b>` the base's folder, `<l>` = `<b>/mri/transforms/<tp>_to_<base>.lta`):

- 1: as a base. 4: in the place of its first two points `cp <b>/mri/transforms/talairach.xfm <d>/mri/transforms/talairach.auto.xfm` (the base's `.auto.xfm` when it has no other).
- 8: first `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --n 1 --proto-iters 1000 --distance <200> [--ants-n3] [--ants-n4] <x>` (`-3T`: 50), its output into `mri/orig_nu.log` (FS-2085), then the usual command (FS-1828). The time point's `control.dat`, moved into the base's space, counts. `-uselongbasectrlvol` in the place of both: a base without `ctrl_vol.mgz` or `bias_vol.mgz`: `Recompute intensity norm to create <base> ctrl_vol.mgz` [L], `mri_normalize <seed> [-n] [-b] [-n] [-mprage] [-washu_mprage] -mask
  <b>/mri/brain.mgz -W <b>/mri/ctrl_vol.mgz <b>/mri/bias_vol.mgz <b>/mri/nu.mgz <b>/mri/T1_tmp.mgz` (that last file removed; no control volume: `ERROR: unable to generate cntl-point volume for longbase`, the error exit); then `mri_normalize <seed> -w <d>/mri/ctrl_vol.mgz <d>/mri/bias_vol.mgz -l <b>/mri/ctrl_vol.mgz <b>/mri/bias_vol.mgz <d>/mri/nu.mgz <d>/mri/T1.mgz`.
- 9: `mri_mask -keep_mask_deletion_edits T1.mgz brainmask_<base>.mgz brainmask.auto.mgz`, `mri_mask -transfer 255 -keep_mask_deletion_edits brainmask.auto.mgz brainmask_<base>.mgz brainmask.auto.mgz`, then the last point. 10: its head alone (no command, no touch file).
- 11: `mri_ca_normalize [-f <d>/tmp/control.dat] <cblum> <hemi> -long aseg_<base>.mgz -mask brainmask.mgz <x> nu.mgz <atlas> transforms/talairach.lta norm.mgz`. 12: `mri_ca_register <cblum> <hemi> [-n <n>] [-tol <t>] [-uncompress] [-bigventricles -smoothness 0.5 | -nobigventricles] [-secondpassrenorm] [-twm <d>/tmp/twm.dat] -levels 2 -A 1 -l <b>/mri/transforms/talairach.m3z identity.nofile -align-after -mask brainmask.mgz <x> norm.mgz <atlas> transforms/talairach.m3z`.
- 15: with the fusion (on): `mri_fuse_segmentations -a <aseg.presurf.mgz> ... -c <aseg.auto_noCCseg.mgz> ... -n <norm.mgz> ... -t <l> ... norm.mgz aseg.fused.mgz` (each time point's, in `base-tps`'s order; one without `aseg.presurf.mgz`: `aseg.mgz` for all); `mri_ca_label ... [-r <d>/mri/aseg.fused.mgz] [-r <b>/mri/aseg.auto_noCCseg.mgz] -ri <b>/mri/aseg.auto_noCCseg.label_intensities.txt <x> norm.mgz ...` (the second with `-asegbase`).
- 18: without a `brain.finalsurfs.manedit.mgz` of its own, the time point's counts (`-transfer-base-bfs`: the base's): `mri_mask -transfer 255 -keep_mask_deletion_edits [-xform <l>] brain.finalsurfs.mgz <the other's> brain.finalsurfs.mgz` (`-xform` for the time point's), before the two fixes. 19, at the end, when no edits were found in a `wm.mgz` of its own: `mri_mask -transfer 255 -keep_mask_deletion_edits [-xform <l>] wm.mgz <the time point's wm.mgz> wm.mgz` when that is there (`-uselongbasewmedits`: the base's, always, without `-xform`).
- 20 is left out; no `mri/filled.mgz`: `cp -p <b>/mri/filled.mgz <d>/mri/filled.mgz` (`plain L`, `bare`), in every call. 22 to 26 are left out. 27: `../surf/<h>.orig`. 28: the base's `filled.auto.mgz`. 29: `mris_place_surface --adgws-in ../surf/autodet.gw.stats.<h>.dat --wm wm.mgz --threads <n> --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.orig --o ../surf/<h>.white.preaparc --white [--seg <aseg>] [--restore-255] --max-cbv-dist 3.5 [--n_averages <n>] [--stopmask <it>] <x>`.
- 34: its head alone. 35: `--long <base>`. 38, 47: `mris_ca_label [-l ../label/<h>.cortex.label -aseg ../mri/<aseg>] <seed> <x> -long -R <b>/label/<h>.<parcellation>.annot <s> <h> ../surf/<h>.sphere.reg <the atlas> ../label/<h>.<parcellation>.annot`. 40: `--longitudinal <tp> <base>` for `--s <s>`.
- 41, new from `../surf/<h>.orig_white` and the rest: `mris_place_surface --adgws-in ../surf/autodet.gw.stats.<h>.dat --seg <aseg> --threads <n> --wm wm.mgz --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.orig_white --o ../surf/<h>.white --white --nsmooth 0 --rip-label ../label/<h>.cortex.label --rip-bg --rip-surf ../surf/<h>.orig_white --aparc ../label/<h>.aparc.annot [--rip-wmsa] [--rip-lesion] [--first-peak-d1]
  --max-cbv-dist 3.5 [--n_averages <n>] [--stopmask <it>] [--restore-255] [--alt-border-low <label> <f>] <x>`.
- 42, new from `../surf/<h>.orig_pial` and the rest: `mris_place_surface --adgws-in ../surf/autodet.gw.stats.<h>.dat --seg <aseg> --threads <n> --wm wm.mgz --invol brain.finalsurfs.mgz --<h> --i ../surf/<h>.orig_pial --o ../surf/<h>.pial.T1 --pial --nsmooth 0 --rip-label ../label/<h>.cortex+hipamyg.label --pin-medial-wall ../label/<h>.cortex.label --aparc ../label/<h>.aparc.annot --repulse-surf ../surf/<h>.white --white-surf
  ../surf/<h>.white [--first-peak-d1] [--restore-255] --max-cbv-dist 3.5 --blend-surf .25 ../surf/<h>.white [--n_averages <n>] <x>`.
- 43: the image is its own `orig/<M>raw.mgz`, else the time point's (neither: `ERROR: mri/orig/<M>raw.mgz missing in long and cross.`, the error exit). The time point has a `transforms/<M>raw.lta`: `mri_concatenate_lta <it> <l> <d>/mri/transforms/<M>raw.lta`; else `bbregister` writes `<M>raw.lta` itself.
- `-long-samseg <base> <s>`: such a subject, but 18's and 19's edits of others and 40 are left out.

## 7. The error exit

`uname -a`, an empty line, `recon-all -s <s> exited with ERRORS at <date>`, an empty line: standard output, log, status. `For more details, see the log file <log>` (standard output), `To report a problem, see http://surfer.nmr.mgh.harvard.edu/fswiki/BugReporting` [L], an empty line (standard output). `IsRunning` removed. `-mail`: `mail -s "<s> ERROR <date>"`. The error file: 30 dashes, `SUBJECT <s>`, `DATE <date>`, `USER`, `HOST`, `PROCESSOR`, `OS`, `uname -a`, the version line, the program's name, `PWD <folder>`, `CMD <the
last command made>` (FS-1829). The done file: `1`. Status 1.

A command whose output goes to the log through a second program has failed when either has.

## 8. What was looked at, and how

Every step's command lines, heads, folders, sources and touch files were read off the script by the specifications' author; the start, the records and the end were held against a run of the official script (`-no-v8 -s x -normalization -careg -dontrun`). `validation/investigations/recon-all-steps-check/` runs the official script with `-dontrun` on made subjects and holds every command and head it shows against §5 and §6, in their order (its README): 34 calls (all of it, each part, one hemisphere, both side by side, second images, the rarer steps, edited subjects, GIFTI, FreeSurfer 8's stream, a base, three longitudinal ones), 3,375 commands and 1,525 heads, all of them in the text. A dry run does not show the commands marked `silent`, `rca-surfreg`, `mri_log_likelihood`, `mris_reposition_surface`, `mris_euler_number` and `mri_mask -oval 1`: these
stand here from the script alone (`defect2seg`, `rca-surfreg` and `mris_euler_number` seen in the recorded heads' logs too). The recorded heads' `scripts/recon-all.cmd` hold the classic stream's lines with every
file there.

## 9. The long refusals, word for word

Each on standard output, with its status (`refusals.py` of the check's folder writes this section from the official script's own runs; `<S>` the subjects folder).

**A time point's name with `.long.`** (`-long s.long.b b -all`): status 1

```

ERROR: Detected \'.long.\' in a subject id!

       If you are trying to run or re-run a longitudinal time point
       please specify the following parameters:

       \' -long <tpNid> <templateid> \'

       where <tpNid> is the time point id (SAME as cross sectional
       ID) and <templateid> is the ID created in the -base run.
       The directory <tpNid>.long.<templateid> will be created
       automatically or used for output, if it already exists.

       If you are running a \'-base\' please specify a different name.
       Usage of \'.long.\' is reserved for the automatically created
       longitudinal output.
```

**A time point that is not there** (`-long nobody b -all`): status 1

```

ERROR: Cross sectional tpNid: <S>/nobody
       does not exist!
```

**A base's name with `.long.`** (`-long s b.long.c -all`): status 1

```

ERROR: The <templateid> may not contain .long. (reserved for
       automatic output of a longitudinal time point).
       Specify the <templateid> for this subject template 
       (created during the -base run):

       \' -long  <tpNid> <templateid> \'
```

**A base that is not there** (`-long s nobase -all`): status 1

```
ERROR: cannot find base/template dir: <S>/nobase
```

**A base without its list** (`-long s other -all`): status 1

```
ERROR: file <S>/other/base-tps does not exist!
```

**A time point the list does not have** (`-long other b -all`): status 1

```
ERROR: other is not in <S>/b/base-tps
```

**A base that is one of its time points** (`-long s own -all`): status 1

```
ERROR: Template/base ID cannot be the same as a time point ID
       (in <S>/own/base-tps)

       Find more info at:
       http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing
```

**A subject's name with `.long.`** (`-s s.long.b -all`): status 1

```

ERROR: Are you trying to run or re-run a longitudinal time point?
       If so, please specify the following parameters:

       \' -long <tpNid> <templateid> \'

       where <tpNid> is the time point id (SAME as cross sectional
       ID) and <templateid> is the ID created in the -base run.
       The directory <tpNid>.long.<templateid> will be created
       automatically or used for output, if it already exists.
```

**A base taken as a subject** (`-s b -all`): status 1

```

ERROR: It appears that this subject ID is an existing
       base/template from longitudinal processing (-base):
       b
       If you are trying to re-run a -base template you
       need to pass the -base and all -tp flags: 

       \' -base <templateid> -tp <tpNid> ... -all \'

       (Instead of -all you can pass other flags, such
       as -autorecon2 -autorecon3 to run only parts.)
```

**A finished subject taken as a base** (`-base s -tp other -all`): status 1

```

ERROR: It appears that the -base templateID that you passed:
       -base s
       is an existing regular (cross sectional) run!
       Please make sure you pass a new name (not one of
       the time points) for the template with -base.
       For example, if you are trying to create a -base:

       \' -base BertTemplate -tp Bert1 -tp Bert2 ... \'
```

**A base without time points** (`-base new -all`): status 1

```
ERROR: must specify subjects for base subject using -base-tp
```

**A base that is its own time point** (`-base new -tp new -all`): status 1

```
ERROR: you need to specify a new ID for the base/template. 
It cannot be one of the time points.
Find more info at:
http://surfer.nmr.mgh.harvard.edu/fswiki/LongitudinalProcessing
```

**`-i` with a subject that is there** (`-s s -i image.mgz -all`): status 1

```
ERROR: You are trying to re-run an existing subject with (possibly)
 new input data (-i). If this is truly new input data, you should delete
 the subject folder and re-run, or specify a different subject name.
 If you are just continuing an analysis of an existing subject, then 
 omit all -i flags.
```

**No such subject** (`-s nobody -all`): status 1

```
ERROR: cannot find <S>/nobody
```

**`-conf2hires` once and not now** (`-s high -all`): status 1

```
ERROR: previous calls to recon-all included -conf2hires but this one does not.
If you want to run without conf2hires, delete file <S>/high/scripts/DoConf2Hires
```

**An options file there and another given** (`-s expert -expert more.txt -all`): status 1

```
ERROR: there is a pre-existing expert options file and
you have specified an expert options file on the command-line.
If you want to use the file specified on the command-line,
you must run with -xopts-overwrite, or you may edit the 
existing file <S>/more.txt (and not use the -expert option).
```

**The filled volume's edits, once and not now** (`-s filled -no-allow-filled-edit -fill`): status 1

```
ERROR: <S>/filled/mri/filled.auto.mgz exists but option is not turned on for this run
This probably means that you ran with the option turned on at some point
If you do not want to use this option, then delete the auto file with
  rm -f <S>/filled/mri/filled.auto.mgz
  Note that if you have made edits to filled.mgz, they will be lost when you re-run
If you want to run with this option, then add -allow-filled-edit or run
  setenv FS_ALLOW_FILLED_EDIT 1
```

**Nothing to do** (`-s s`): status 1

```
ERROR: nothing to do. You must specify an operation to perform by adding
flags. Eg, -all, -autorecon1, -autorecon2, -autorecon3, etc.
```

**A run that goes on** (`-s running -all`): status 1

```

ERROR: it appears that recon-all is already running
for running based on the presence of <S>/running/scripts/IsRunning.lh+rh. It could
also be that recon-all was running at one point but
died in an unexpected way. If it is the case that there
is a process running, you can kill it and start over or
just let it run. If the process has died, you should type:

 rm <S>/running/scripts/IsRunning.lh+rh

and re-run. Or you can add -no-isrunning to the recon-all
command-line. The contents of this file are:
----------------------------------------------------------
SUBJECT running
----------------------------------------------------------
```

**`-hippocampal-subfields-T1`** (`-s s -hippocampal-subfields-T1`): status 1

```
 
ERROR: the hippocampal subfield module is now in separate scripts:
  segmentHA_T1.sh
  segmentHA_T2.sh
  segmentHA_T1_long.sh
 
For help, please execute the corresponding script  with the flag --help: 
 
     segmentHA_T1.sh --help
     segmentHA_T2.sh --help
     segmentHA_T1_long.sh --help
 
or visit the following page: 
 
https://surfer.nmr.mgh.harvard.edu/fswiki/HippocampalSubfieldsAndNucleiOfAmygdala
 
```

**`-make`** (`-s s -make all`): status 1

```
ERROR: -make is no longer supported
```
