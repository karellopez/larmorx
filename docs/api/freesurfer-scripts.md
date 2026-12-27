# FreeSurfer's small scripts: `fscalc`, `mergeseg`, `seg2cc`, `UpdateNeeded`, `fsr-checkxopts`, `fs-check-os`, `fs-check-version`

Clean rooms of scripts that FreeSurfer 8.2.0's recon-all runs, each one program here: no shell and no other program is started (`crates/larmorx-fs-scripts`; written
from their specifications in [`specs/`](../../specs/) and runs of FreeSurfer's scripts). They are commands; what they do to images is in Python in the functions named
below. The scripts with a Python function have pages of their own: [`rca-surfreg`](freesurfer-rca-surfreg.md), [`label-cortex`](freesurfer-label-cortex.md),
[`mri_mergelabels`](freesurfer-mri-mergelabels.md).

```bash
larmorx freesurfer fscalc a.mgz sub b.mgz div a.mgz mul 100 -o percent.nii.gz        # one operation after another; numbers and volumes
larmorx freesurfer fscalc 3 mul mask.mgz -o three.mgz
larmorx freesurfer mergeseg --src aseg.mgz --merge lesion.mgz --segid 25 --o aseg+lesion.mgz
larmorx --n-threads 4 freesurfer seg2cc --s sub-01                                    # recon-all's call: aseg.auto_noCCseg.mgz to aseg.auto.mgz
larmorx freesurfer UpdateNeeded brain.mgz norm.mgz                                    # 1 where the first must be made again, else 0
larmorx freesurfer fs-check-version --s sub-01 --o answer.txt                         # may this version work on this subject?
```

| Command | What it does | In Python |
|---|---|---|
| `fscalc` | operations of [`mris_calc`](freesurfer-mris-calc.md) on a volume, one after another; a number may stand first | NumPy; `lx.freesurfer.mri_volsynth` for a constant volume |
| `mergeseg` | puts one segmentation into another where it is not 0: as it is, as one value (`--segid`), one label of it (`--segid-only`), eroded first (`--segid-erode`); a colour table put in (`--ctab`) | |
| `seg2cc` | the corpus callosum's five labels put into a subject's segmentation, by [`mri_cc`](freesurfer-mri-cc.md) | `lx.freesurfer.mri_cc` |
| `UpdateNeeded` | whether a file is missing or older than one of those it is made from | |
| `fsr-checkxopts` | whether a file of expert options names a program twice | |
| `fs-check-os` | whether this system is one of `$SUBJECTS_DIR/fs-allowed-os.txt`; `--get`: its name | |
| `fs-check-version` | whether this version may work on a subject, by `REQUIRE_FS_MATCH`, `$SUBJECTS_DIR/fs-allowed-versions.txt` and the subject's own version | |

Every option and message is FreeSurfer's (`--help` gives its text), but `--debug`, whose trace of the shell's lines is not given.

**What they need of FreeSurfer:** nothing. Without `FREESURFER_HOME` the logs name the script alone and the version larmorx follows.

**Not done yet:** `seg2cc` on a segmentation that is not a cube of voxels as small as its smallest size (recon-all's always is one) needs `mri_label2vol`, whose clean room is not
written: it says so and ends with status 1.

## Speed

First estimates on a busy machine, on a recorded head: `seg2cc` 1.6 s on one thread and 1 s on four (FreeSurfer: 18 s); `fscalc` with two operations on volumes of 256³ voxels
0.5 s of the processor's time (FreeSurfer: 4 s); `mergeseg --segid` 0.5 s (FreeSurfer: 7 s).

## What FreeSurfer does wrong

By default larmorx does what the script means to do and says so; with `--upstream-defects reproduce` it does what FreeSurfer does.

- **FS-1274**: a word that holds `-help` or `-version` anywhere (a subject called `a-help`) is taken for the option.
- **FS-1275**: `seg2cc --expert` always ends the script. Here its file is checked, and used by nothing.
- **FS-1279**, **FS-1280**: `seg2cc` with a relative `SUBJECTS_DIR`, `--log` or `--tmp` looks for them again from the subject's folder.
- **FS-1341**: `mergeseg` ends where `SUBJECTS_DIR` is not set, though it reads nothing there.
- **FS-1805**: two blank lines in a file of expert options are taken for a program named twice (`fsr-checkxopts`, `rca-surfreg -expert`, `seg2cc --expert`).
- **FS-1806**: `fs-check-os` without `--check` ends with a message of the shell's.
- **FS-2013**, **FS-2014**: `fscalc` takes a negative first number for a file's name, and a misspelled name for the number 1.
- **FS-2203**: where no temporary folder can be made beside the output, it is made elsewhere without a word.
