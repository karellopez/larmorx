<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/recon-all.toml: edit that. -->
# recon-all (a head's whole anatomical analysis)

`lx.freesurfer.recon_all` (command line `larmorx freesurfer recon-all`) is FreeSurfer 8.2.0's `recon-all`. Makes a subject's whole anatomical analysis from T1-weighted images: the brain, its structures, the surfaces of the cortex and their regions, measured.

It runs FreeSurfer's steps one after the other, each larmorx's own program: `all_steps` is the whole analysis, `autorecon1`, `autorecon2` and
`autorecon3` its three parts, and every step has a flag of its own (`flags`). `v8=False` is the classic stream, whose programs larmorx has;
FreeSurfer 8's own (`v8`, what the command does by default) starts with neural networks that larmorx does not have yet and looks for in your own
FreeSurfer. FreeSurfer's atlases are read from its folder (`FREESURFER_HOME`).

A whole head takes one to two hours with four threads. **Threads**: as FreeSurfer's, from `openmp` alone; `n_threads` changes nothing here.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-recon-all.md).

It has **a clean room** too (`crates/larmorx-fs-recon`, Apache-2.0), in `pip install larmorx`, written from
[`specs/recon-all.md`](../../specs/recon-all.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-recon/PROVENANCE.md); [the record](../validation/freesurfer-recon-all-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The classic stream (`v8=False`) on larmorx's own clean rooms: no FreeSurfer program, no shell. The steps, their words, the files, the records in `scripts/`
and what is made again when a file is newer are FreeSurfer's; by default it differs only where a defect is corrected.

**Side by side.** recon-all's steps are a table here: what each reads and writes, how much work it is and how much memory it takes. A step waits for the steps
that make what it reads, and no longer: the two hemispheres, the tables and the labels run beside each other. They share the threads of the call (`openmp`; for the
command also `larmorx --n-threads`, where neither `-openmp` nor `-parallel` is given),
and what runs at once holds no more memory than FreeSurfer's largest program and a tenth. What is printed and written into the log stands in FreeSurfer's
order all the same, and every file is the one that the steps give one after the other. With one thread they run one after the other;
`LARMORX_RECON_ALL_AT_ONCE=1` asks for that with any number. A step that fails ends the run at its place in the order; what was begun beside it is let run to
its end, so a file of a later step may be there already.

Each program runs in a worker, a process of larmorx's own that is used again for the next step: a program that crashes is a failed step, and its memory goes
back to the system.

**Without a FreeSurfer.** Where `FREESURFER_HOME` is not set, larmorx takes the 110 files that the stream reads (atlases, colour tables, meshes, `fsaverage`'s
labels) from its own data cache, and fetches those that are not there once: 757 MB to download, 447 MB kept (`larmorx fetch freesurfer` brings them ahead).

**The log.** Under `program versions used` FreeSurfer writes a line about the build of each of its programs. None of them runs here: larmorx's log has its own
version there and the names of the programs that are its own.

**A whole head** (ds000005), from its image to the last table, on a machine with nothing else to do (a laptop, AMD Ryzen 9 7945HX, 2027-01-01): 197 s with one
thread, 81 s with four and 66 s with eight. All its processes together hold 0.8 to 1.4 GiB (FreeSurfer's largest program alone: 2.1 GB). FreeSurfer's own steps
take 9,304, 5,307 and 4,710 s there (`validation/investigations/freesurfer-recon-all-times`).
On four threads and a busy machine (first estimates) a head with a FLAIR image takes 4 min 16 s and 2.1 GiB, one whose voxels of 0.8 mm are kept (`-hires`) 5 min 17 s and 1.5 GiB.

**With `upstream_defects="reproduce"` a whole head is FreeSurfer's.** Nine heads from their images alone: every volume, surface, map of values, annotation and label holds FreeSurfer's
numbers, and so do the tables but for one value, the estimated intracranial volume, which comes from larmorx's own Talairach step (on ds000005 1,269,064 in place of 1,269,109 mm³). This
mode takes longer: 8 min 50 s on four threads beside other work.

**How near by default.** The default goes quicker ways in several programs and corrects defects, so it ends at other vertices. The same nine heads beside FreeSurfer's own runs:
`aseg.mgz` differs in 0.21 to 0.38 % of the voxels on seven of them, the white surface lies 0.06 to 0.16 mm from FreeSurfer's on average and the outer one 0.09 to 0.22 mm (from a point
to the nearest place on the other surface), the thickness of a region differs by 0.02 to 0.06 mm. FreeSurfer's own surfaces lie 0.09 and 0.11 mm apart, and its regions 0.03 mm, when 1 %
of the image's voxels are one gray level brighter or darker (measured on ds000005, where larmorx's lie 0.08 and 0.10 mm from FreeSurfer's and its regions 0.03 mm). Two heads that moved in
the scanner lie farther away (white surface 0.40 to 0.43 and 0.21 to 0.25 mm), and so does one region table of a head whose right side is hard to segment (0.14 mm on average): there
larmorx's own answer moves almost as much or more when the image is changed in the same way (0.33 to 0.36 and 0.20 to 0.21 mm; 0.17 mm). The table:
`validation/investigations/freesurfer-cleanroom-recon-all/README.md`.

**Refused**, before anything is written: FreeSurfer 8's own stream and its networks (`implementation="replica"` runs them with your own FreeSurfer), and the
flags whose programs have no clean room yet (`-flirt-motioncor` with several images, `-deface`, `-gcut`, `-multistrip`, `-rmneck`, `-use-mritotal`, `-high-myelin`, `-conf2hires`, `-lgi`, `-label-v1`,
`-label-exvivo-ec-avg`, `-stopmask-scm`, `-subfields`); each message names the program. A subject cannot be named `.` or `..` (FreeSurfer makes a subject's
folders in `SUBJECTS_DIR` itself or above it, FS-2450). `-mail` does nothing here but say so.

**A file of options for single programs** (`-expert`, which larmorprepx gives for voxels below 1 mm) reaches every program that it names, the registration of the
surfaces too: FreeSurfer's own recon-all ends before that step when there is such a file (FS-1834, FS-2458).

**On a cluster**: `-sbatch <partition>` gives the call to SLURM (`sbatch`, with the account of `-sbatch-account` or `FS_SBATCH_ACCOUNT` and as many processors as the call has
threads) and ends; the job is this larmorx's own command with its own options (`--n-threads`, `--upstream-defects`), as the printed line says. `sbatch` itself has to be there; what the job prints goes to `<subjects>/sbatch/`.

**`-restart <file>`** is not needed to go on after a run that stopped (a call with the steps that are left does that): it keeps the folder `mri` as it is after the atlas'
labels, and a second call with the same file begins from there, to try the later steps again and again (a `tar` file, the same as FreeSurfer's).

## Python

`lx.freesurfer.recon_all(subject, *, images=(), all_steps=False, autorecon1=False, autorecon2=False, autorecon3=False, v8=None, openmp=None, parallel=False, hemisphere=None, t2=None, t2pial=False, flair=None, flairpial=False, expert=None, dontrun=False, flags=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.recon_all("sub-01", images=["sub-01_T1w.nii.gz"], all_steps=True, v8=False, openmp=4,
                            subjects_dir="derivatives/freesurfer")
lx.freesurfer.read_stats(r.folder / "stats/aseg.stats").columns["Volume_mm3"]
r = lx.freesurfer.recon_all("sub-01", flags=["-autorecon2-wm", "-autorecon3"], v8=False,
                            subjects_dir="derivatives/freesurfer")     # after a change of wm.mgz by hand
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `ReconAllResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `folder` | `Path` or `None` | The subject's folder. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`recon-all [options] <flags>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `recon-all` | Python | Meaning |
|---|---|---|
| `-s`, `-subjid` | `subject` | The subject: the name of its folder. |
| `-i` | `images` | The T1-weighted images a new subject is made from; several are averaged. As many as wanted. |
| `-all` | `all_steps=True` | Every step. |
| `-autorecon1` | `autorecon1=True` | The first steps, to the brain without its skull. |
| `-autorecon2` | `autorecon2=True` | The structures and the surface between white and gray matter. |
| `-autorecon3` | `autorecon3=True` | The spheres, the regions, the outer surface and the tables. |
| `-v8`; `-no-v8` | `v8=True`; `False` | FreeSurfer 8's stream (it is); `False`: the classic one. |
| `-openmp` | `openmp` | The threads (1). |
| `-parallel` | `parallel=True` | The two hemispheres side by side. |
| `-hemi` | `hemisphere` | One hemisphere alone. |
| `-T2` | `t2` | A T2-weighted image, for `t2pial`. |
| `-T2pial` | `t2pial=True` | The outer surface with its help. |
| `-FLAIR` | `flair` | A FLAIR image, for `flairpial`. |
| `-FLAIRpial` | `flairpial=True` | The outer surface with its help. |
| `-expert` | `expert` | A file of options for single programs, a program a line. |
| `-dontrun` | `dontrun=True` | Prints the steps and runs none. |
| `<flags>` | `flags` | Every other flag of the command, with its values, in order (`-autorecon-pial`, `-noaseg`, ...). |
| `-long`, `-base`, `-tp` | | The longitudinal stream, whose subjects get names of their own: use the command line. |
| `-help` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `recon-all`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-269**: the bounding box of a mask (REGIONgetBoundingBox, REGIONgetBoundingBoxM) is one voxel smaller on each axis than the voxels it should bound: without a pad after the mask (or a negative one) it leaves out the mask's last voxels on that axis, corrected by default for REGIONgetBoundingBox (mri_binarize --bb, mri_mask -BBEQ); with a pad of 1 or more only the far side's last padding voxel, outside the mask, is missing, kept in both modes; REGIONgetBoundingBoxM (mri_mask -bb, -crop, -crop-crs, -BBM) keeps the original's box in both modes for every pad (pipelines rely on it: recon-all's SynthMorph crop and its venous-sinus network's crop, which the corrected box moves by a voxel).
- **FS-1205**: mri_cc -a 0 (the white-matter path) whose mri/wm does not read (it is not there, or it is a file whose format is not found without a suffix: recon-all writes wm.mgz) goes on and crashes (signal 11) once its Talairach transform is read: larmorx ends with 'could not read white matter volume from <file>', the status of a missing input.
- **FS-1234**: mri_edit_wm_with_aseg's search for paths from the hippocampus, amygdala and inferior lateral ventricle to cortex marks its working volumes, made like the segmentation, through their bytes, and reads them by their bytes on the right and by their values on the left (its region's lateral border is also taken anew for each column, so that trim removes nothing): with a segmentation that is not of bytes (recon-all's aseg.presurf.mgz: int in the classic stream, float in v8) the search finds no path and adds no voxel ('0 voxels added to wm to prevent paths from MTL structures to cortex' on every recorded head); kept: with the segmentation as bytes (the search then runs as written) it adds no voxel on two recorded heads either.
- **FS-1407**: mri_ca_register: when smoothing the deformation leaves folds, the descent that removes the rest starts each of its later steps' time-step search from 0 instead of its first step's 0.1 (searched from 1e-6 with the message 'orig dt = 0 in gcamFindOptimalTimeStep') in the registrations before negative nodes are allowed (the first two in recon-all's call); with recon-all's arguments those registrations leave no folds, so no recon-all call reaches it; kept.
- **FS-1335**: AntsN4BiasFieldCorrectionFs keeps the zero and negative voxels it uses in N4's log image as they are (ITK's ANTS-40: without a mask, the zero voxels of the conformed head take part in the bias field's histogram and fit as an intensity of 1); kept in both modes (rule C until its effect on recon-all's later steps is measured), noted; larmorx's own N4 corrects ANTS-40 by default, and the program's Rust interface can ask for that correction.
- **FS-1376**: mri_em_register's -skull option only widens the neighbourhood that admits unknown-label samples (to 5); the behaviour meant for an atlas with skull (brain labels left out of the samples, the neck removed before the translation search, a stronger intensity threshold) never runs; kept in both modes (rule C: recon-all's classic stream relies on it).
- **FS-2195**: mris_place_surface --mmvol with --intensity above 0 takes the vertices' target values from the second volume and pulls the first volume's intensities towards them: one image against the other's values; kept in both modes, noted (recon-all gives the weight 0 with a second volume).
- **FS-1756**: mris_fix_topology's last step takes the faces that cut each other out of other positions than those it writes: it reports none left and its file keeps them (14 to 754 pairs in recon-all's recorded files); corrected: taken out of the surface that is written (reproduce: FreeSurfer's file).
- **FS-1805**: fsr-checkxopts (recon-all's check of an expert-options file) takes two blank lines for a command given twice and stops (ERROR: multiple occurrences of a command in expert options file ..., status 1), so recon-all refuses the file; corrected: blank lines count for nothing.
- **FS-1809**: recon-all -grp <group>, the check of the process's group, always stops: when the group is right, its name is read again as a flag (ERROR: Flag <group> unrecognized.); corrected: recon-all goes on.
- **FS-1810**: recon-all -washu_mprage is always refused (ERROR: cannot specify both -mprage and -washu_mprage) unless -no-mprage is given too, because -mprage is on by itself; corrected: -washu_mprage takes its place.
- **FS-1811**: recon-all -xopts-clean, which removes the expert options kept from an earlier run, is always refused (ERROR: cannot specify both -xopts-clean and -xopts-use), because -xopts-use is on by itself and no flag turns it off; corrected: the kept options are removed.
- **FS-1812**: recon-all with -sd <folder> stops with 'SUBJECTS_DIR: Undefined variable.' (status 1) when the environment does not set SUBJECTS_DIR, although -sd gives it and its own message says so; corrected: -sd's folder is used.
- **FS-1813**: recon-all with -sd <folder> reads the recon-all line of global-expert-options.txt from the environment's SUBJECTS_DIR, and every other line of it from -sd's folder; corrected: all of it from -sd's folder.
- **FS-1814**: recon-all stops with 'FREESURFER: Undefined variable.' (status 1) when only FREESURFER_HOME is set, not FREESURFER (its set-up script sets both; the call without -no-v8); corrected: FREESURFER_HOME is used.
- **FS-1815**: recon-all -onlyversions stops without a subject (recon-all: version check failed) and with one makes a subject's folders and files in /tmp; corrected: it prints the versions and writes nothing.
- **FS-1816**: recon-all -csurfdir <installation> goes on in that installation's folder, so names given relative to the starting folder after it are not found, and keeps the atlases of the first installation; corrected: names from the starting folder, the atlases of the installation given.
- **FS-1817**: recon-all -watershed without its argument stops with 'argv: Subscript out of range.' instead of its message for it (both status 1); corrected: ERROR: flag -watershed requires one argument.
- **FS-1818**: recon-all reads names given relative to the starting folder (-log, -status, -done, -license, -twm, -gca-dir, -gcs-dir, -avgcurvtifpath, -patch, -measuredir, -restart) from the folder of each step: logs are split between folders, atlases and points not found; corrected: every name from the starting folder.
- **FS-1819**: recon-all -superclean stops with 'set: No match.' (status 1) when the subject's mri folder is empty or missing; corrected: there is nothing to remove and it goes on.
- **FS-1820**: recon-all -umask with a value that is no file mask stops before any work ('umask: Improper mask.') with status 0, as if it had finished; corrected: status 1.
- **FS-1821**: recon-all stops with 'if: Expression Syntax.', without its error exit (no error file, the running mark left behind, so the next run refuses to start), when an input it made in mri/orig cannot be read; with -dontrun and two or more inputs, always; corrected: the error exit, and with -dontrun the next command.
- **FS-1822**: recon-all -samseg with -force-update always fails: samseg2recon is given the word force-update without its dashes and refuses it; corrected: --force-update.
- **FS-1824**: recon-all -synthmorph reads the expert options of fs-synthmorph-reg and does not give them to it; corrected: it gets them.
- **FS-1825**: recon-all -fix-vsinus gives mri_vsinus_seg the expert options of the program recon-all ran before it (mri_mcadura_seg's or mri_normalize's), besides its own; corrected: its own only.
- **FS-1826**: recon-all -fix-ento-wm stops with 'vols: Subscript out of range.', without its error exit, when stats/entowm.stats is missing or has no volumes; with -dontrun on a new subject, always; corrected: the error exit, and with -dontrun the next command.
- **FS-1827**: recon-all -calabel does not notice when mri_ca_label fails: it goes on, and with an aseg.auto_noCCseg.mgz of an earlier run it finishes without an error on the old labels; corrected: the error exit.
- **FS-1828**: recon-all -long -normalization gives mri_normalize the expert options meant for mri_nu_correct.mni, and not its own; corrected: its own.
- **FS-1829**: recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed.
- **FS-1831**: recon-all -multistrip does not notice when mri_log_likelihood fails: it takes the last line it printed for the likelihood and mostly stops there with 'if: Expression Syntax.', without its error exit; corrected: the error exit.
- **FS-1832**: recon-all's log says 'StopMaskSCM update not needed' after the stop mask was made as well as when it was not; corrected: only when it was not.
- **FS-1833**: recon-all -curvHK -parallel (-all, -autorecon2) removes the links lh.white.H, lh.white.K (rh.) and makes them again at the same time: now and then one is lost, and the run ends with 'Cannot find lh.white.H' or without the link (a race); larmorx removes them first, in both modes, noted.
- **FS-1834**: recon-all -surfreg (-all, -autorecon3) with an expert-options file stops with 'if: Expression Syntax.', without its error exit, before the surface registration; corrected: rca-surfreg gets the file.
- **FS-1835**: recon-all loses the expert options of a program when they are -n alone (mri_tessellate -n, mri_watershed -n): the program runs without them; corrected: it gets -n.
- **FS-1836**: recon-all -wmparc gives mri_segstats (stats/wmparc.stats) the expert options meant for mri_surf2volseg-wmparc, not its own, and prints the command without them; corrected: its own, printed.
- **FS-1838**: recon-all accepts -base-affine and -base-invol with -base, and -conf2hires with -long, and gives none of them to the script that makes the base or starts the time point: the base is made with rigid registrations from orig.mgz, and the time point's rawavg.mgz is resampled where -conf2hires needs its own voxels; corrected: they are given on.
- **FS-1839**: recon-all -long gives rca-long-tp-init the expert options written for rca-base-init, and neither its own nor the expert-options file, so the options for longmc are lost; corrected: its own, and the file when it has options for longmc.
- **FS-2082**: make_upright does not notice when mri_convert or mri_robust_register fails: it prints 'make_upright done' and ends with status 0, so recon-all -base goes on without the transform; corrected: the failed program's status.
- **FS-2085**: recon-all -long -normalization writes the output of mri_nu_correct.mni into mri/orig_nu.log and then the run's times over it: the log of the correction is lost; -dontrun empties the file; corrected: the program's lines, then the times, and nothing written with -dontrun.
- **FS-1823**: recon-all -show-edits does not count the edits of the volumes when one of the volumes it looks at is not there: the message of the missing one makes grep take the log for a binary file; larmorx counts them by default (reproduce: grep's message and the smaller number), noted.
- **FS-2095**: mri_fuse_segmentations writes its labels in the input volume's type: with bytes (recon-all's norm.mgz) a label above 255 becomes 255, a part of the corpus callosum, and then white matter; larmorx writes integers there by default (reproduce: bytes), noted.
- **FS-2300**: recon-all -sbatch names the file for the job's output by the year, the month, the hour and the minute, without the day: a job of the same subject begun in the same minute of another day of the month writes over it; by default the day stands in the name.
- **FS-1352**: mri_ca_register -renorm_map and -cross-sequence (the atlas's means renormalized by each label's histogram peak) crash (signal 11) unless the atlas holds a label above 100 with enough data: every recon-all atlas does not; larmorx ends the label loop after the last label and renormalizes, with a notice (reproduce: the crash, after the lines of every label).
- **FS-1354**: mri_ca_register -histo-norm (the atlas renormalized by matching label histograms of a library of subjects): the labels without a histogram in the library get a scale and an offset FreeSurfer never computed (memory contents), which it writes into the label intensities file (those lines differ from run to run) and applies to the atlas's classes of those labels (recon-all's atlas has six such labels); larmorx gives them scale 1 and offset 0 (no renormalization), with a notice (reproduce: 0 and 0, what FreeSurfer's runs show for those labels).
- **FS-1730**: talairach_avi registers the voxel array as if its axes were the conformed ones (left, inferior, anterior) whatever the header says: the same head stored in another voxel order (RAS, for one) gives a mirrored or turned, wrong transform with exit status 0; corrected: the volume is taken in the conformed order its header gives (recon-all always passes a conformed volume).
- **FS-1679**: extract_talairach_avi_QA.awk (recon-all's Talairach quality number) on a machine whose language writes decimals with a comma: the system's awk reads every number up to its point and prints 0,00000; larmorx reads and prints the numbers with a point in both modes, noted.
- **FS-2233**: mri_nu_correct.mni --mask with N4 (--ants-n4, recon-all's way) always ends with status 1: its script names the mask in a way AntsN4BiasFieldCorrectionFs does not know; larmorx gives it the mask by default (reproduce: FreeSurfer's end), noted.
- **FS-1852**: mri_segstats --annot writes the regions' colours into a new file tmp.XXXXXX.ctab of the temporary folder and leaves it there, one for every call (recon-all's pctsurfcon makes two); larmorx removes it at its end by default (rule A), not noted, as no result changes; reproduce: it stays.
- **FS-2322**: mri_ca_register -TWM with points but without -T (with -L or -X too, so in recon-all's longitudinal call) crashes where it looks for the points in the atlas.
- **FS-2136**: rca-surfreg outside recon-all takes the v8 options (FS_V8_XOPTS not set counts as 1) and then ends with 'FREESURFER: Undefined variable.' (status 1), as only recon-all sets FREESURFER; corrected: FREESURFER_HOME taken for it.
- **FS-2449**: recon-all -dontrun in a subjects folder without fsaverage tells the link to FreeSurfer's fsaverage and does not make it, then misses the average subject's labels behind it and ends with an error ('ERROR: Label BA1_exvivo does not exist in SUBJECTS_DIR fsaverage!', status 1) before the last steps are listed; corrected: the list goes on to its end.
- **FS-2450**: recon-all takes '.' and '..' for subjects' names: it makes a subject's folders and files (mri, surf, scripts, ...) in SUBJECTS_DIR itself or in the folder above it, and works on what lies there; corrected: an error, status 1, before anything is written (rule B).
- **FS-2451**: recon-all parts every argument at its blanks and loses an empty one (-s 'a b' ends with 'ERROR: Flag b unrecognized.', -s '' takes the next flag for the subject), and a subject's name that begins with a dash gives an empty one after basename's own message; corrected: each argument as it was given, and an error for a name that is missing.
- **FS-2452**: recon-all -twm <file> looks for a name given relative to the starting folder from the subject's folder, where it is not: 'cp: cannot stat', the error exit; corrected: from the starting folder, as its other files.
- **FS-2453**: recon-all with one hemisphere and then the other in a call (-hemi lh -autorecon-hemi rh): the surface steps run the last one, mri_ca_label, mri_em_register, seg2cc and mri_relabel_hypointensities get both flags (-lh -rh); corrected: the last one's alone.
- **FS-2454**: recon-all -sbatch names the text of the job by the year, the month, the hour and the minute (sbatch.<name>.2026.12.10.44) and leaves the day out: a subject given to the queue again at the same minute of another day of the month writes over its first text; corrected: with the day.
- **FS-2455**: recon-all -restart <file> puts the folder of the last step before the corpus callosum into its file: with no step of the volumes in the call that is the whole subject, which the next call unpacks into the subject's mri; corrected: the folder mri.
- **FS-2456**: recon-all -restart <file> that goes on from its file ends at the first table of mri_segstats (-wmparc, -segstats, -aparc+aseg-stats, so -all) with the shell's 'synthsegtiv: Undefined variable.', status 1, and leaves IsRunning behind; corrected: the tables are made.
- **FS-2457**: recon-all -restart <file> with -dontrun writes or unpacks the file for real, and a file that is no archive is passed over: the run goes on with what lies in the folder and ends with status 0; corrected: nothing is written with -dontrun, and a file that cannot be read is an error.
- **FS-2458**: recon-all -surfreg gives rca-surfreg the expert-options file as --expert, which that script does not know (it takes -expert: 'ERROR: Flag --expert unrecognized.', status 1), so that a run which gets past FS-1834 ends there; corrected: -expert (reproduce: FS-1834's end comes first).
- **FS-2467**: recon-all takes the points of an earlier -twm (tmp/twm.dat) for control points in every later call: mri_normalize is asked for a tmp/control.dat that is not there and ends the run, and mri_ca_register is not given the points; corrected: they count for mri_ca_register alone, as in the call that gave them.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
