# `recon-all`, its helpers and `mri_seg_diff`: behaviour (FreeSurfer 8.2.0)

Status: the calls, the checks, the records and the first steps (sections 1 to 7); **the steps after `orig.mgz` are not specified
yet** (each program of a step has its own spec). Behaviour only, from the public command line, the documentation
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
  comparison of section 8 gives every flag's effect as the set of steps the official program then prints.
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

## 8. How to check a clean room

Black box, without the replica's probes: run the official `recon-all -dontrun` and the clean room's on an empty subject folder,
for every flag of the help, and compare the commands printed (dates, process numbers and the system's lines apart); the
records of section 4 file by file; each refusal of section 3. sMRIPrep's calls: `-autorecon1 -noskullstrip -noT2pial
-noFLAIRpial -i <T1w> -openmp <n>`, `-gcareg`, `-autorecon2-volonly`, `-autorecon-hemi <h> -noparcstats -noparcstats2
-noparcstats3 -nohyporelabel -nobalabels`, `-cortribbon -parallel`, `-autorecon-hemi <h> -nohyporelabel`, `-autorecon3`.

## 9. Corrected by default

FS-1805 to FS-1821 (`larmorx.upstream_defects()`): each with a notice; `reproduce` gives the original's result.
