# `recon-all`, its helpers and `mri_seg_diff`: behaviour (FreeSurfer 8.2.0)

Status: the calls, the checks, the records, every step (sections 1 to 9) and the longitudinal stream's start (section 9a); each program of a step has
its own spec. **`specs/recon-all-steps.md` says all of it in full** (relay 60, 2026-12-29: every flag, every refusal's words, each step's lines, folder, sources, command line and touch file, what a base and a longitudinal
subject do otherwise, the end): write from that one, and take it where the two differ. Behaviour only, from the public command line, the documentation
and black-box runs. Program level: a clean room makes its own design and is judged on what a caller sees.

## 1. What it is

`recon-all` makes a subject's whole anatomical analysis: from one or more T1-weighted images (`-i`) to
`<SUBJECTS_DIR>/<subject>/` with the folders `mri`, `surf`, `label`, `stats`, `touch`, `scripts`, `tmp`, `trash`,
`mri/transforms`, `mri/transforms/bak`, `mri/orig`. Exit status 0 (done, or nothing left to do with `-skip-done`) or 1.

Two streams: FreeSurfer 8's own (the default; `-v8`, or the environment's `FS_V8_XOPTS` 1), which adds to the front
of the command line the options on the `recon-all` line of `$FREESURFER_HOME/etc/global-expert-options.v8.txt`, and
the classic one (`-no-v8`, `FS_V8_XOPTS` 0). The `recon-all` line of `$SUBJECTS_DIR/global-expert-options.txt`, when
there is one, is added after them. A call that got options this way says so first: `Adding options <v8's> <the
folder's>`.

## 2. The arguments

- Read in order; a later one wins. An argument that is no flag: `ERROR: Flag <x> unrecognized.`, then all the
  arguments, then the error exit (section 6). A flag without its value: `ERROR: flag <x> requires one argument` (`two
  argument`, `three arguments`), status 1.
- The parameters of `$FREESURFER_HOME/etc/recon-config.yaml` (37 in 8.2.0) are taken out first, by their own flags,
  wherever they stand (section 5, `rca-config`), so their order against the other flags does not count.
- The public help (`recon-all -help`) lists the flags. A flag of a step (`-fill`, `-nofill`) turns that step on or off;
  a flag of a group (`-all`, `-autorecon1`, `-autorecon2`, `-autorecon2-cp`, `-autorecon2-wm`, `-autorecon3`,
  `-autorecon-hemi <h>`, `-autorecon-pial`, ...) turns a set of steps on, some of them off. Which steps: the open
  comparison of section 10 gives every flag's effect as the set of steps the official program then prints.
- `-i`, `-T2`, `-FLAIR`, `-xmask` name files: `ERROR: cannot find <x>` and the error exit when missing; made full names
  (the folder's physical name). `-i` refuses a folder.
- `-s`, `-subjid`, `-base`, `-tp`, `-long`: a subject's name, without its folder and its last `/`.
- `-long <tp> <base>` names the subject `<tp>.long.<base>`; `-long-samseg <base> <subject>` keeps the subject's name.
- `-openmp <n>` (`-threads`, `-nthreads`) sets the threads, `-parallel` 4 unless `-openmp` came before it, and the two
  hemispheres side by side; `-itkthreads <n>`; `FS_OMP_NUM_THREADS` before any of them; else 1.

## 3. The checks before anything runs, in this order

Each prints its text and ends with status 1. T2 and FLAIR both for the pial surface; no subject (`ERROR: must specify a
subject id`); no or a missing subjects folder; `-conf2hires` with `-hires`, `-cm` or `-base`, or left out after a run
with it; `mri/rawavg.synthsr.mgz` there without `-synthsr`; `-topofit` or `-josareg` without `FS_ALLOW_DEEP`; `-samseg` with
`-synthseg`; T2 or FLAIR with `-base`; the longitudinal stream's rules (a name with `.long.`, a time point or base that
does not exist, a base's list `base-tps` without the time point unless `-addtp`, or with the base itself); a base used as
a subject and a subject as a base; a base without time points; the subject's folder missing without `-i`, there with
`-i`, not writable; the version and the system (section 5); the atlases of the call; the expert-options rules (section
4); `-no-allow-filled-edit` after a run with the edits; `-fix-ga` without `-fix-ento-wm`; nothing to do; `-wsless` with
`-wsmore`, either with `-wsthresh`; `-parallel` with one hemisphere; `-synthseg` with `-cblum-from-synthseg` or
`-synthseg-for-surf`.

Some flags change others here: labelling (`-calabel`) also runs the callosum and the merge; `-synthseg` and `-samseg` take
the atlas labelling's place and `-synthmorph` the atlas registration's (then no Talairach step either); `-topofit 1` turns
the fill, the tessellation and the first surfaces off, `-topofit 2` the sphere too.

## 4. The records in `scripts/`

| File | What | A second run |
|---|---|---|
| `recon-all.log` (`-log`) | everything the run prints after its checks, with the call, the system, the limits and each program's version first | added to, after `#New# invocation of recon-all` (`-noappendlog`: the old one becomes `.old`) |
| `recon-all-status.log` (`-status`) | one dated line a step | the same |
| `recon-all.cmd` | every command, over all runs | added to |
| `recon-all.env` | the environment | the old one becomes `.bak` |
| `recon-all.done` (`-done`) | on success: the subject, the times, the hours, the machine, the call; after an error `1` | removed at the start |
| `recon-all.error` | after an error: the subject, the date, the machine, the last command | removed at the start |
| `IsRunning.lh+rh`, `.lh`, `.rh` | while it runs; a run that finds the one it needs, or one that overlaps it, stops and says how to go on | `-no-isrunning` leaves it out |
| `build-stamp.txt`, `lastcall.build-stamp.txt` | the version that made the subject, the last one used | |
| `recon-config.yaml`, `unknown-args.txt` | the parameters, and the other arguments one a line | written again |
| `expert-options` | the file of `-expert`, kept for later runs; a new one needs `-xopts-overwrite`, `-xopts-clean` removes it | |
| `seed-<pons, cc, lh, rh, ws>.crs.man.dat` | the points of `-pons-crs` and the others, kept for later runs | |
| `proc.status`, `cpuinfo` | with the environment's `SET_FS_CMD_TIMING` (any value), at the end of a run without an error: copies of Linux's `/proc/self/status` and `/proc/cpuinfo`, mode 664 | written again |

With `-autorecon-hemi <h>` the log, the status and the commands go to `recon-all-<h>.log`, `recon-all-status-<h>.log` and
`recon-all-<h>.cmd`. `-hemi` keeps the usual names.

`-show-edits` writes into the log, between a line of dashes with `Subject <s> has the following edits...` and `<n> edits were found for subject <s>`, one line for each thing a person gave or changed: the control
points (`<numpoints> control points declared in file <f>`), the seed points of the pons, the callosum, both hemispheres and the watershed (`Manually specified seed CRS for <what> in file <f>`), the expert
options and the global ones, `talairach.xfm` when it differs from `talairach.auto.xfm`, and `tmp/cw256`. Then `mri_compile_edits <s> <s>/mri/edits.mgz` runs (not with `-dontrun`), its output also in
`tmp/compile_edits`; the number it finds is added to `<n>`. The run goes on with the steps asked for.

`-clean` moves what a person edited to `trash`, each file with its line `mv -f <file> <trash>`; `-clean-<what>` one kind of
it. `-superclean` removes everything but `mri/orig`. `-dontrun` prints every command without running it (the folders and
records are made).

## 5. The helpers

Each has its own section in `specs/freesurfer-small-scripts.md`, every message included; here only what recon-all needs of them.

- `UpdateNeeded <target> <source> ...`: `1` when the target is missing or older than a source, else `0`; a missing source met before a newer one: `1`, status 1.
- `fsr-checkxopts <file>`: status 1 for a missing file, or when two lines start with the same word; a line with `#` counts for nothing. `fsr-getxopts`: `specs/fsr-getxopts.md`.
- `fs-check-version --o <answer> [--s <subject>]`: `1` or `0` into the answer file. The subject's build stamp is made when it is missing. `REQUIRE_FS_MATCH`: not set or 0, every version; 1, the subject's must be this one; 2, the same unless `$SUBJECTS_DIR/fs-allowed-versions.txt` exists; a list with `:`, or that file, must hold both.
- `fs-check-os --check`: status 1 when `$SUBJECTS_DIR/fs-allowed-os.txt` exists and does not hold this system's name (`--get`).
- `rca-config <file> <updated> <unknown> <arguments>` and `rca-config2csh <updated>`: the parameters. A flag counts by its full name (or `-flag=value`); a value may not start with a dash unless it is a negative number or holds a blank.
- `csvprint`: the intracranial volume from `mri_synthseg`'s table.
- `mri_seg_diff --seg1 <a> --seg2 <b> --diff <d>`: `b`'s label where the two differ, 256 elsewhere; no file when they are equal. `--seg <a> --diff-in <d> --merged <m>`: `a`, with `d` where it is not 256.

## 6. The error exit

The system's line, `recon-all -s <subject> exited with ERRORS at <date>` between empty lines (log and status), where the
log is, `recon-all.error`, `1` in the done file, `IsRunning` removed; status 1.

## 7. The first steps

A step starts with a rule and `#@# <name> <date>` (log, status, commands), prints its folder and its command, and ends the run through
the error exit when its command fails. It is left out when its result is newer than its sources, unless `-force-update`.

1. Each `-i`: `mri_convert <image> mri/orig/001.mgz`, `002.mgz`, ... in the order given. Different numbers of voxels: `ERROR: inputs have
   mismatched dimensions!` and both sizes, the error exit.
2. `-T2`, `-FLAIR`: `mri_convert --no_scale 1 <image> mri/orig/T2raw.mgz` (`FLAIRraw.mgz`); `-xmask`: `mri/orig/rawmask.mgz`.
3. `-motioncor`: the runs `mri/orig/[0-9][0-9][0-9].mgz` (else those in `mri/`), of one volume each. One run is copied to `mri/rawavg.mgz`; several
   are averaged by `mri_robust_template --mov <runs> --average 1 --template <rawavg> --satit --inittp 1 --fixtp --noit --iscale
   --iscaleout <run>-iscale.txt ... --subsample 200 --lta <run>.lta ...`. Then `mri_convert <rawavg> mri/orig.mgz --conform` (`--cw256` with `-cw256`,
   kept for later runs; `--conform_min` with `-cm`, `-hires`; `-rt cubic` with `-cubic`; `--conform-dc`), and `mri_add_xform_to_header -c
   mri/transforms/talairach.xfm`. A field of view above 256 mm: the error exit, with the advice to use `-cw256`.
4. Whenever there is an average: `lta_convert --inlta identity.nofile --src <rawavg> --trg <orig> --outlta mri/rawavg2orig.lta --subject <s>`.

## 8. The steps on the volumes

In this order, each when its flag asks for it. Files are in `mri/` (the programs' folder there) unless said. `<x>`: the program's expert
options (its name's line in the options files of section 1, FreeSurfer 8's, the subjects folder's, the call's), before the files. `(new)`: only when the
result is missing or older than its sources, or with `-force-update`; every other step runs whenever it is asked for. After a step its command is written into `touch/<name>.touch`.

1. `-synthstrip` (new, from `orig.mgz`): `mri_synthstrip --threads <n> -i <orig> -o <synthstrip.mgz>` (`--gpu`) `<x>`. `-synthseg`, `-cblum-from-synthseg`,
   `-synthseg-for-surf`, `-fix-vsinus` (new): `mri_synthseg --i <orig> --o <synthseg.rca.mgz> --threads <n> --vol stats/synthseg.vol.csv --keepgeom --addctab <x> --cpu`
   (no `--cpu` with `-use-gpu`); unless the second or third flag, `aseg.auto_noCCseg.mgz` becomes a link to it. Whenever the table is there its column `total
   intracranial` goes to `stats/synthseg.tiv.dat` (`csvprint --csv <table> --f "total intracranial"`: the values of the columns asked for, each with a blank after it, a line a row; rows
   without a value left out). `-samseg`: `samseg` (new) into `samseg.rca/`, then `samseg2recon` always.
2. `-emregmask <mask>`: the mask on `orig.mgz`'s grid, nearest neighbour (`mri_vol2vol --regheader`): `extern.emreg.mask.mgz`, which takes `brainmask.mgz`'s place in step 9.
   `-deface`: `mri_deface orig.mgz <two atlases> orig_defaced.mgz`.
3. `-talairach`: `mri_nu_correct.mni --no-rescale --i orig.mgz --o orig_nu.mgz --ants-n4 --n 1 --proto-iters 1000 --distance 50 <x>` (`--ants-n3`, or neither with `-no-ants-n4`; not at all
   with `-talairach-nu`, which takes `nu.mgz`), then `talairach_avi --i orig_nu.mgz --xfm transforms/talairach.auto.xfm <x>` (`--atlas <name>` with `-custom-tal-atlas`, `--atlas
   3T18yoSchwartzReactN32_as_orig` with `-3T` or `-schwartzya3t-atlas`; `-use-mritotal`: `talairach`; `-samseg-reg`: `run_samseg`, then `lta_convert`). An existing
   `transforms/talairach.xfm` stays (a person may have edited it: four lines say so) unless `-clean-tal`, which keeps the old one in `transforms/bak/talairach.xfm.<yymmddHHMM>`; else the new one
   is copied there. Then, when older than it, `talairach.xfm.lta` (to `average/mni305.cor.mgz`, voxel to voxel).
4. `-no-emreg`, `-no-emreg-strip`, `-no-emreg-aseg`: links to `talairach.xfm.lta` in the place of `talairach_with_skull.lta` and `talairach.lta`.
5. `-tal-check`: `talairach_afd -T 0.005 -xfm transforms/talairach.xfm <x>`; then, when `talairach_avi` left its log (and not with `-use-mritotal`), the `TalAviQA` value of
   `extract_talairach_avi_QA.awk` and its z-score, `(value - 0.9781) / 0.0044` cut towards zero, both in the log; below -9 the check has failed. A failed check prints its advice and, when `-talairach` is on, step 3 is
   done again with the atlas of young adults (and `-clean-tal`), then with `talairach`; after that, or without `-talairach`, the error exit.
6. `-synthmorph`: `rca-talairach --s <s> --threads <n>` (`--force`), `fs-synthmorph-reg --s <s> --threads <n> --i <orig> --test <x>`.
7. `-nuintensitycor` (new, from `orig.mgz`): `mri_nu_correct.mni --i orig.mgz --o nu.mgz --uchar transforms/talairach.xfm` (left out with `-no-numakeuchar`, or, with a line, when the transform is missing) `--cm` (`-cm`)
   `--proto-iters 1000 --distance 50` (`-3T`, one iteration) `--n 2 --ants-n4 <x>`, then the transform's name into its header. `touch/nu.touch` holds the date. `-skip-nu-intensity-cor`: `nu.mgz` is a link to `orig.mgz`.
   `-normalization`: `mri_normalize -g 1 -seed 1234` (none with `-randomness`) `-f <control points>` (when there are some) `-n`, `-b`, `-n` (the flags' values) `-mprage` (`-washu_mprage`)
   `-noconform` (`-cm`) `<x> nu.mgz T1.mgz`. `-fix-mca-dura` and `-fix-vsinus` (new, from `nu.mgz`): `mri_mcadura_seg`, `mri_vsinus_seg`.
8. `-skullstrip`: with `-synthstrip` (new) `mri_mask T1.mgz synthstrip.mgz brainmask.mgz`. Else `mri_em_register <hemisphere, cerebellum> -skull <x> nu.mgz <atlas with skull>
   transforms/talairach_with_skull.lta` when that is missing or with `-clean-lta` (not with `-wstalxfm`, `-no-emreg-strip`, or `-nowsgcaatlas` alone), and `mri_watershed` with, in this order: `-keep brainmask.auto.mgz brainmask.mgz
   brainmask.mgz` when both are there and not `-clean-bm`; `-T1`; `-brain_atlas <atlas> <transform>`; the watershed flags; `<x>`; `T1.mgz brainmask.auto.mgz`. `optimal_preflood_height` and
   `optimal_skullstrip_invol`, left by `-multistrip`, choose the height and the image. `-multistrip`: twelve masks side by side (`orig`, `orig_nu`, `T1`; heights 5, 10, 20, 30, or
   `WATERSHED_PREFLOOD_HEIGHTS`), those of `orig` masked from `T1.mgz`, and the one `mri_log_likelihood` likes best. `-gcut`: `mri_gcut <x> -110 -mult`, its cuts marked 999. `-xmask`'s mask in
   place of all of it. `brainmask.mgz` is a copy of the result; an existing one stays (four lines) unless `-clean-bm`.
9. `-gcareg`: `mri_em_register <hemisphere, cerebellum> -uns 3 -mask brainmask.mgz <x> nu.mgz <atlas> transforms/talairach.lta` (`-no-emreg-aseg`: a link). `-canorm`: `mri_ca_normalize -c ctrl_pts.mgz -mask brainmask.mgz <x>
   nu.mgz <atlas> <lta> norm.mgz` (`-canorm-usecps`: `-f <control points>` first). `-careg` (not with `-synthseg` unless `-synthmorph`): `mri_ca_register -nobigventricles -T <lta> -align-after -mask brainmask.mgz <x> norm.mgz <atlas>
   transforms/talairach.m3z`, with `-n`, `-tol`, `-uncompress`, `-bigventricles -smoothness 0.5`, `-secondpassrenorm`, `-twm <points>` from their flags. `-gca-output-name <x>` puts `.x` before each ending of these three steps.
   `-rmneck`, `-skull-lta`: `mri_remove_neck -radius 25`, and `mri_em_register -skull -t <lta>` on its result.
10. `-fix-ento-wm` (new, from `nu.mgz`): `mri_entowm_seg --s <s> --conform --threads <n> <x>`. Its table is printed; under 200 voxels of white matter or 50 of the gyrus ambiens in a hemisphere of the call, `-fix-ga` is off
   from there on.
11. `-calabel` (not with `-synthseg`), when `aseg.auto.mgz` and `aseg.presurf.mgz` are there: `mri_seg_diff` keeps a person's edits in `aseg.manedit.mgz` (a second run's are merged into it); `-clean-aseg` removes them first. Then `mri_ca_label
   -relabel_unlikely 9 .3 -prior 0.5 -align <hemisphere, cerebellum> <x> norm.mgz transforms/talairach.m3z <atlas> aseg.auto_noCCseg.mgz` (`-nowmsa`; `-cblum-from-seg <file>`). `-ccseg`, always after it: `seg2cc --s <s>`.
   `-asegmerge`, always after that: `aseg.presurf.mgz` is `aseg.auto.mgz` with the edits (`mri_seg_diff --merged`), or its copy (new).
12. `-normalization2` (new, from `aseg.presurf.mgz`, `brainmask.mgz`, the control points, `norm.mgz`): `mri_normalize -seed 1234 -mprage -aseg aseg.presurf.mgz -mask brainmask.mgz <x> norm.mgz brain.mgz` (without a segmentation: `brainmask.mgz` alone).
   `-maskbfs`: `mri_mask -T 5 <x> brain.mgz brainmask.mgz brain.finalsurfs.mgz`, the arteries, the dura and the sinuses set to 1 (their flags). An edited `brain.finalsurfs.manedit.mgz` is merged in; else the entorhinal white matter and the
   junction of accumbens and caudate are filled with 255 (`-fix-ento-wm`, `-fix-acj`; `mri_edit_wm_with_aseg`) and the result is copied to that name.
13. `-segmentation`: an existing `wm.mgz` (not with `-clean-wm`) is searched for edits, voxels of 255 or 1 (`mri_binarize --count`); with some it becomes `wm.seg.mgz`. `AntsDenoiseImageFs` (new; `-no-ants-denoise`) and `mri_segment -wsizemm 13` (`-keep` with
   edits; new) make `wm.seg.mgz`, or `-wmseg-from-aseg` the labels 2 and 41; `mri_edit_wm_with_aseg -keep-in <fixes> <x> wm.seg.mgz brain.mgz aseg.presurf.mgz wm.asegedit.mgz` (not with `-no-use-aseg`); `mri_pretess -keep <x> wm.asegedit.mgz wm norm.mgz wm.mgz`
   (`-keep` when `wm.mgz` was there); the two fixes once more on `wm.mgz`.
14. `-fill`: `mri_fill -a ../scripts/ponscc.cut.log <seeds> -xform transforms/talairach.lta` (when it is there) `-segmentation aseg.presurf.mgz`, `-ctab $FREESURFER_HOME/SubCorticalMassLUT.txt` and, when both are there, `-auto-man filled.auto.mgz filled.mgz
   ../tmp/filled.edits.txt` (neither with `-no-allow-filled-edit`) `<x> wm.mgz filled.mgz`; `filled.auto.mgz` is a copy of the first result.

Programs of a step run on the call's threads; each command's output and its `fs_time` lines go into the log as they come. The files a run makes can be written by the owner's group (the mask 002, or `-umask`'s).

## 9. The steps on the surfaces, and the tables

Each for the hemispheres of the call (`-hemi <h>`, `-lh`, `-rh`), the left one first; the programs' folder is `scripts/` unless said, files are in `surf/` (`<h>.<name>`). `(new)` as in section 8; those
steps print `cd <mri>` and their command, or `   Update not needed`. With `-parallel` the steps marked `(||)` run both hemispheres side by side when the commands of all have been printed; each one's output reaches the log when all have
ended, and one that fails stops recon-all then.

1. `-tessellate`: `mri_pretess <x> filled.mgz <255 or 127> norm.mgz <temporary>`, `mri_tessellate <x>`, the temporary file removed, `mris_extract_main_component <x>`: `orig.nofix` (`-decimate`: first `orig.nofix.predec`, then `mris_remesh
   --desired-face-area 0.5`). `-smooth1` (||): `mris_smooth -nw -seed 1234 <x>`: `smoothwm.nofix`. `-inflate1` (||): `mris_inflate -no-save-sulc <x>`: `inflated.nofix`. `-qsphere` (||): `mris_sphere -q -p 6 -a 128 -seed 1234 <x>`: `qsphere.nofix`.
2. `-fix` (||): `mris_fix_topology -threads 1 -mgz -sphere qsphere.nofix -inflated inflated.nofix -orig orig.nofix -out orig.premesh -ga -seed 1234 <x> <s> <h>` (`-out orig` with `-no-remesh`). `mris_euler_number` on the result: a `total defect index` that is not 0 gives the
   hemisphere, from `orig.nofix`, to `mris_topo_fixer` (`-use-new-fixer`: both at once, without the first program). Then `defect2seg --s <s> --cortex`, `mris_remesh --remesh --iters 3` (`orig.premesh` to `orig`), `mris_remove_intersection <x>` on `orig`, and
   `inflated` is removed.
3. `-autodetgwstats` (new; in `mri/`): `mris_autodet_gwstats --o autodet.gw.stats.<h>.dat --i brain.finalsurfs.mgz --wm wm.mgz --surf orig.premesh <x>`. `-stopmask-scm` (new): `mri_stopmask`. `-white-preaparc` (new): `mris_place_surface --adgws-in <limits> --wm wm.mgz
   --threads <n> --invol brain.finalsurfs.mgz --<h> --i orig --o white.preaparc --white --seg aseg.presurf.mgz` (`--restore-255` with `-fix-ento-wm` or `-fix-acj`) `--nsmooth 5 <x>`. `-cortex-label`: `label-cortex --s <s> --<h>` (`--fix-ga`) always; `mri_label2label
   --label-cortex white.preaparc aseg.presurf.mgz 1 label/<h>.cortex+hipamyg.label` (new).
4. `-smooth2` (||): `mris_smooth -n 3 -nw -seed 1234`: `smoothwm`. `-inflate2` (||): `inflated`. `-curvHK` (||; in `surf/`): `mris_curvature -w` on `white.preaparc`, `white.H` and `white.K` as links to its files, `mris_curvature -thresh .999 -n -a 5 -w -distances 10 10` on
   `inflated`; a missing `white.H` or `inflated.H` is an error.
5. `-sphere` (||): `mris_sphere -threads <n> -seed 1234 <x>`: `sphere`. `-surfreg`: `rca-surfreg --s <s> --threads <n> --tif-path <folder> --tif-name <atlas>` (one hemisphere: `--<h>`; `--expert <file>`): `sphere.reg`. `-jacobian_white`, `-jacobian_dist0`, `-avgcurv` (||).
   `-cortparc` (||): `mris_ca_label -l <cortex label> -aseg aseg.presurf.mgz -seed 1234 <x> <s> <h> sphere.reg <atlas> aparc.annot`.
6. `-whitesurfs` (new; in `mri/`): `mris_place_surface` from `white.preaparc` with the cortex label and `aparc.annot`: `white`. `-pialsurfs` (new): from `white`: `pial.T1`, and `pial` a link to it. `surf/repos.<h>.<surface>.json`, a person's points, moves the surface once it is made
   (`mris_reposition_surface`). `-T2pial`, `-FLAIRpial`: unless `T2.mgz` is there, `bbregister` of `orig/T2raw.mgz` to the subject (an edited `T2raw.lta` stays), the image on `orig.mgz`'s grid, normalized near the white surface; masked by `brain.finalsurfs.mgz`; then the pial surface from
   `pial.T1` with it, `pial` a link to that one. `-conf2hires` in the place of all three. `-high-myelin <f>`: the average subject's label on the subject first.
7. In every call, for the surfaces that are there (new): the curvature and the area of `white` and `pial` (`curv`, `area`, `curv.pial`, `area.pial`), `thickness`, and `vertexvol --s <s> --<h> --th3` (`area.mid`, `volume`).
8. `-curvstats` (in `surf/`), `-cortribbon` (`mris_volmask ... --save_ribbon --parallel <x> <s>`: `ribbon.mgz`), `-cortparc2`, `-cortparc3` (||, the atlases `a2009s`, `DKTatlas`), `-pctsurfcon` (||), `-hyporelabel` (`mri_relabel_hypointensities`: `aseg.presurf.hypos.mgz`; its copy with `-nowmsa`).
9. `mri_surf2volseg` (new) for `-apas2aseg` (`aseg.mgz`, from the last one and `ribbon.mgz`), `-aparc2aseg` (`aparc+aseg.mgz`, `aparc.a2009s+aseg.mgz`, `aparc.DKTatlas+aseg.mgz`; first labels 1000 and 2000, 11100 and 12100, 1000 and 2000) and `-wmparc` (`wmparc.mgz`; 3000 and 4000), each with both hemispheres' cortex
   label, white and pial surface; between the first and the others `mri_brainvol_stats --subject <s>`, when a table is asked for and both hemispheres are; `-wmparc`'s table by `mri_segstats`.
10. Tables: `-parcstats` (||: `aparc.stats` on `white`, `aparc.pial.stats` on `pial`), `-parcstats2`, `-parcstats3` (||) by `mris_anatomical_stats -th3 -mgz -cortex <label> -f <table> -b -a <annot> -c <colours> <x> <s> <h> <surface>`; `-segstats` by `mri_segstats` (`aseg.stats`; `--etiv` with a
   `talairach.xfm`, `--supratent` with a ribbon, `--surf-wm-vol` and `--surf-ctx-vol --totalgray` with the surfaces, `--euler` with `orig.nofix`; a line for each that is missing); `-aparc+aseg-stats`. One hemisphere: no global numbers.
11. `-balabels` (in `label/`): `fsaverage` in the subjects folder is made a link to the installation's when missing, or when it has no `lh.entorhinal_exvivo.thresh.label` (the old one is removed). For each hemisphere 22 labels of it on the subject (`mri_label2label --regmethod surface`; || in groups of 5, 4, 5 and 8), an
   annotation of the last 8, the first 14 once more with their `.thresh` form, two annotations and two tables of them. A label the average subject does not have is an error.
12. `-label-v1`, `-label-exvivo-ec-avg`, `-lgi` (||), `-qcache` (||: `mris_preproc`, then `mri_surf2surf --prune` for each measure and width), `-vno-check` (||), `-subfields`, `-termscript <program>` (each run in the subjects folder with the subject as its argument).

## 9a. The longitudinal stream

A **base** is an unbiased average of a person's time points; a time point is then run again from it, as the subject `<tp>.long.<base>`. Both start with a script of their own, whose lines and commands go
to standard output, the log and the list of commands, and into `scripts/rca-base-init.log` (this name for both). The scripts whole, every option,
message and file: `specs/freesurfer-small-scripts.md`, sections 2 to 7.

**`-base <base> -tp <tp1> -tp <tp2> ...`**, before `-motioncor` (which does nothing then; `-nobase-init` leaves this out): title `Longitudinal Base Subject Creation`, `rca-base-init -base <base> -tp ... -log -cf -sf <x>`. In the base's folder:

1. `base-tps`: the time points' names, a line each. Each later one's `mri/rawavg.mgz` is compared with the first one's (`mri_diff --notallow-pix --notallow-geo`); when a grid differs, a warning and a pause of ten seconds.
2. One time point: `make_upright <tp>/mri/norm.mgz mri/norm_template.mgz mri/transforms/<tp>_to_<base>.lta`, then `mri_convert -rt cubic -at <that lta> <tp>/mri/orig.mgz mri/orig.mgz`. Several: `mri_robust_template --mov <each norm.mgz> --lta
   <each <tp>_to_<base>.lta> --template mri/norm_template.mgz --average 1 --sat 4.685`, then the same program on each `orig.mgz` (`-base-invol <name>`: another volume) with `--average 1 --ixforms <the ltas> --noit --template mri/orig.mgz`. `-base-affine`: the first
   writes `<tp>_to_<base>_norm.lta` and `norm1_template.mgz`; an affine one on each `T1.mgz` starts from them (`--ixforms ... --affine`, `<tp>_to_<base>_affine.lta`, `head_template.mgz`); a third on `norm.mgz` starts from those and gives the usual names.
3. The transforms back: `mri_concatenate_lta -invert1 <tp>_to_<base>.lta identity.nofile <base>_to_<tp>.lta` for each. `touch/base.touch`.
4. `mri/brainmask_template.mgz` (`-noskullstrip` leaves it out): the union of the time points' `brainmask.mgz` (`mri_robust_template --average 0 --ixforms <the ltas> --noit --finalnearest`; one time point: `mri_convert -at <lta> -rt nearest`).

A base then runs every step as any subject, but its brain mask is `T1.mgz` masked by `brainmask_template.mgz` (deletions kept, then the 255s carried over), `-gcareg` and `-canorm` use that mask, `-normalization` keeps `ctrl_vol.mgz` and
`bias_vol.mgz`, and `-pctsurfcon` is left out. `make_upright <in> <out> <lta>`: the image and its left-right mirror (`mri_convert --left-right-reverse-pix`) registered to each other (`mri_robust_register --satit`), half of the way applied to the image.

**`-long <tp> <base>`**, first of all steps. `-addtp` first adds the time point to a finished base: `mri_add_new_tp <base> <tp>` registers its `norm.mgz` to the base's (`mri_robust_register --sat 4.685`; a base made with `-base-affine`: the brains, the heads affinely, the
brains again), writes the median of all of them with the new one (`mri/norm.with_<tp>.mgz`) and its summed squared difference to the base's (`.ssd.txt`), adds the name to `base-tps` and makes the transform back. Refused when the time point is in the list already.
Then `rca-long-tp-init -long <tp> <base> -s <subject> -log -cf -sf <x>` (`-uselongbasectrlvol`, `-hemi <h>`, `-dontrun`), in the subject's folder, each file `(new)`:

1. `scripts/long.base`, `long.cross`, `long.base-tps`. The time point's `tmp/control.dat` mapped into the base's space (`mri_map_cpdat -in -lta -out`; not with `-uselongbasectrlvol`), when it has one.
2. `longmc -long <tp> <base> -s <subject>`: `orig.mgz` and `rawavg.mgz` in the base's space, always made. One run: `mri_convert -at <lta> -odt uchar -rt cubic <tp>/mri/orig/001.mgz orig.mgz`, and without `-odt` for `rawavg.mgz`. Several: each run's own `.lta` followed by the time point's
   (`mri_concatenate_lta`, `<run>-to-base.lta` beside the run), `mri_robust_template --ixforms --average 1 --noit --iscalein`, `mri_convert -odt uchar`. `-conf2hires` keeps the time point's voxels in `rawavg.mgz`, its header moved. `RCA_LONGMC_FORCE_UPDATE` 0 or `-no-force-update`: only what is older. Its log: `scripts/longmc.log`.
3. Copies of the base's files: `mri/brainmask.mgz` (as `brainmask_<base>.mgz`), `mri/transforms/talairach.lta`, `mri/aseg.mgz` (`aseg_<base>.mgz`), `surf/<h>.white` (as `<h>.orig` and `<h>.orig_white`), `<h>.pial` (`<h>.orig_pial`), `<h>.sphere`. `FS_RCA_LONG_TP_INIT_CP_FORCE` 1: always.

`-long-samseg <base> <subject>`: only the surfaces of 3. With `-dontrun` the commands are printed, but the folders, the three names and the touch files are made. What the later steps do otherwise for such a subject: no tessellation, topology or sphere; the surfaces start from `orig_white` and `orig_pial`; the base's atlas warp
(`talairach.m3z`), segmentations and annotations are where the registrations and labellings start; `filled.mgz` is the base's.

`-restart <file>`: a developer's flag. When the file is missing, everything runs, and after the segmentation's labels the folder the script stands in goes into it (`tar cvf`); when it is there, every step before that place is left out and the file is unpacked in `mri/`.

## 10. How to check a clean room

Black box, without the replica's probes: run the official `recon-all -dontrun` and the clean room's on an empty subject folder,
for every flag of the help, and compare the commands printed (dates, process numbers and the system's lines apart); the
records of section 4 file by file; each refusal of section 3. sMRIPrep's calls: `-autorecon1 -noskullstrip -noT2pial
-noFLAIRpial -i <T1w> -openmp <n>`, `-gcareg`, `-autorecon2-volonly`, `-autorecon-hemi <h> -noparcstats -noparcstats2
-noparcstats3 -nohyporelabel -nobalabels`, `-cortribbon -parallel`, `-autorecon-hemi <h> -nohyporelabel`, `-autorecon3`.

Real runs in seconds: a folder of stand-ins in front of the installation's programs on the `PATH`, each of which writes its call into a list, makes its output files and ends with a status the test chooses; the official script
and the clean room then run every step, the ones that fail among them, and the lists, the logs and the folders are compared. The recorded runs (`oracles/freesurfer-8.2.0/runs`) give each step's arguments, folder and files.

## 11. Corrected by default

FS-1805 to FS-1839 and FS-2080 to FS-2085 (`larmorx.upstream_defects()`): each with a notice; `reproduce` gives the original's result.
