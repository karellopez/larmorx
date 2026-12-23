# `recon-all`, its helpers and `mri_seg_diff`: behaviour (FreeSurfer 8.2.0)

Status: the calls, the checks, the records and the steps on the volumes (sections 1 to 8, up to `-fill`); **the steps on the surfaces are
not specified yet** (each program of a step has its own spec). Behaviour only, from the public command line, the documentation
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
  comparison of section 9 gives every flag's effect as the set of steps the official program then prints.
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

With `-autorecon-hemi <h>` the log, the status and the commands go to `recon-all-<h>.log`, `recon-all-status-<h>.log` and
`recon-all-<h>.cmd`. `-hemi` keeps the usual names.

`-clean` moves what a person edited to `trash`, each file with its line `mv -f <file> <trash>`; `-clean-<what>` one kind of
it. `-superclean` removes everything but `mri/orig`. `-dontrun` prints every command without running it (the folders and
records are made).

## 5. The helpers

- `UpdateNeeded <target> <source> ...`: `1` when the target is missing or older than a source, else `0`; a missing source
  met before a newer one: `1`, status 1.
- `fsr-checkxopts <file>`: status 1 for a missing file, or when two lines start with the same word; a line with `#` counts for
  nothing.
- `fs-check-version --o <answer> [--s <subject>]`: `1` or `0` into the answer file. The subject's build stamp is made when it is
  missing. `REQUIRE_FS_MATCH`: not set or 0, every version; 1, the subject's must be this one; 2, the same unless
  `$SUBJECTS_DIR/fs-allowed-versions.txt` exists; a list with `:`, or that file, must hold both.
- `fs-check-os --check`: status 1 when `$SUBJECTS_DIR/fs-allowed-os.txt` exists and does not hold this system's name (`--get`).
- `rca-config <file> <updated> <unknown> <arguments>` and `rca-config2csh <updated>`: the parameters. A flag counts by its full
  name (or `-flag=value`); a value may not start with a dash unless it is a negative number or holds a blank.
- `mri_seg_diff --seg1 <a> --seg2 <b> --diff <d>`: `b`'s label where the two differ, 256 elsewhere (32-bit whole numbers, `b`'s
  grid); no file when they are equal, unless `--diff-force`. `--seg <a> --diff-in <d> --merged <m>`: `a`, with `d` where it is
  not 256. The first frame counts. Options without regard to case: `--debug`, `--checkopts` (checks and ends, status 0),
  `--nocheckopts`, `--help` and `--version` (status 1). An unknown option: status 255; a missing or contradictory one, an unreadable
  volume, `SUBJECTS_DIR` not set: status 1.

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

## 9. How to check a clean room

Black box, without the replica's probes: run the official `recon-all -dontrun` and the clean room's on an empty subject folder,
for every flag of the help, and compare the commands printed (dates, process numbers and the system's lines apart); the
records of section 4 file by file; each refusal of section 3. sMRIPrep's calls: `-autorecon1 -noskullstrip -noT2pial
-noFLAIRpial -i <T1w> -openmp <n>`, `-gcareg`, `-autorecon2-volonly`, `-autorecon-hemi <h> -noparcstats -noparcstats2
-noparcstats3 -nohyporelabel -nobalabels`, `-cortribbon -parallel`, `-autorecon-hemi <h> -nohyporelabel`, `-autorecon3`.

Real runs in seconds: a folder of stand-ins in front of the installation's programs on the `PATH`, each of which writes its call into a list, makes its output files and ends with a status the test chooses; the official script
and the clean room then run every step, the ones that fail among them, and the lists, the logs and the folders are compared. The recorded runs (`oracles/freesurfer-8.2.0/runs`) give each step's arguments, folder and files.

## 10. Corrected by default

FS-1805 to FS-1831 (`larmorx.upstream_defects()`): each with a notice; `reproduce` gives the original's result.
