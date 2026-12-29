# FreeSurfer's small scripts: `fscalc`, `mergeseg`, `seg2cc`, recon-all's checks and parameters, the longitudinal stream's start

Clean rooms of scripts that FreeSurfer 8.2.0's recon-all runs, each one program here: no shell and no other program is started (`crates/larmorx-fs-scripts`; written
from their specifications in [`specs/`](../../specs/) and runs of FreeSurfer's scripts). They are commands; what they do to images is in Python in the functions named
below. The scripts with a Python function have pages of their own: [`rca-surfreg`](freesurfer-rca-surfreg.md), [`label-cortex`](freesurfer-label-cortex.md),
[`mri_mergelabels`](freesurfer-mri-mergelabels.md).

```bash
larmorx freesurfer fscalc a.mgz sub b.mgz div a.mgz mul 100 -o percent.nii.gz
larmorx freesurfer fscalc 3 mul mask.mgz -o three.mgz
larmorx freesurfer mergeseg --src aseg.mgz --merge lesion.mgz --segid 25 --o aseg+lesion.mgz
larmorx --n-threads 4 freesurfer seg2cc --s sub-01
larmorx freesurfer UpdateNeeded brain.mgz norm.mgz
larmorx freesurfer fs-check-version --s sub-01 --o answer.txt
larmorx freesurfer csvprint --csv participants.tsv --f participant_id age
larmorx freesurfer make_upright head.mgz upright.mgz upright.lta
larmorx --n-threads 4 freesurfer longmc -long sub-01_ses-1 sub-01_base
larmorx --n-threads 4 freesurfer fslregister --s sub-01 --mov bold.nii.gz --reg bold.dat --lta bold.lta
```

In this order: how much `a.mgz` lies above `b.mgz`, in percent; a mask of 3; a lesion put into a segmentation; recon-all's own call of `seg2cc`, which makes
`aseg.auto.mgz` from `aseg.auto_noCCseg.mgz`; 1 where `brain.mgz` must be made again, else 0; whether this version may work on the subject; two columns of a table; a head turned upright; a time point's
`orig.mgz` and `rawavg.mgz` in the space of its base; a BOLD volume registered to the subject's anatomy.

| Command | What it does | In Python |
|---|---|---|
| `fscalc` | operations of [`mris_calc`](freesurfer-mris-calc.md) on a volume, one after another; a number may stand first | NumPy; `lx.freesurfer.mri_volsynth` for a constant volume |
| `mergeseg` | puts one segmentation into another where it is not 0: as it is, as one value (`--segid`), one label of it (`--segid-only`), eroded first (`--segid-erode`); a colour table put in (`--ctab`) | |
| `seg2cc` | the corpus callosum's five labels put into a subject's segmentation, by [`mri_cc`](freesurfer-mri-cc.md) | `lx.freesurfer.mri_cc` |
| `UpdateNeeded` | whether a file is missing or older than one of those it is made from | |
| `fsr-checkxopts` | whether a file of expert options names a program twice | |
| `fs-check-os` | whether this system is one of `$SUBJECTS_DIR/fs-allowed-os.txt`; `--get`: its name | |
| `fs-check-version` | whether this version may work on a subject, by `REQUIRE_FS_MATCH`, `$SUBJECTS_DIR/fs-allowed-versions.txt` and the subject's own version | |
| `fname2stem` | a file's name without its extension (`mgh`, `mgz`, `nii`, `nii.gz`, `img`, `bhdr`, `annot`, `m3z`, `gii`) | |
| `fsr-getxopts` | the options that files of expert options hold for a program, on one line | |
| `csvprint` | columns of a table (`.csv`, `.tsv`) whose first row names them, of the rows wanted (`--rid`, `--s`, `--viscode`, `--label`) | |
| `rca-config` | recon-all's parameters: read from a file (YAML 1.1), changed by the arguments that name them, written again; the other arguments, a line each | |
| `rca-config2csh` | the same parameters as lines of the shell, `set <name> = <value>` | |
| `make_upright` | a head registered to its own left-right mirror and moved half of the way | |
| `longmc` | a time point's `orig.mgz` and `rawavg.mgz` in the space of its base; `-conf2hires` keeps its own voxels in `rawavg.mgz` | |
| `rca-base-init` | a base, the average head of one person's time points: the registrations (`-base-affine`: affine ones too), the averages, the transforms both ways, the brain's mask | |
| `fs_temp_dir` | a new empty folder `tmp.XXXXXX`, its name printed: in `--base`, `$FS_TMPDIR`, `/scratch` (`--scratch`) or the next folder for temporary files | `tempfile.mkdtemp` |
| `extract_talairach_avi_QA.awk` | the twelve numbers of the registration to Talairach space and the quality of the match, from its log (`talairach_avi.log`) | |
| `fslregister` | a volume registered to a subject's anatomy by FSL's FLIRT, as a `register.dat` and an LTA; its matrix, the volume on the anatomy's grid; `--bbr`: refined by the surfaces | `lx.fsl.flirt`; `lx.freesurfer.bbregister` |
| `mni152reg` | FSL's standard brain (`$FSLDIR/data/standard`) registered to a subject's anatomy, by `fslregister` | |
| `rca-long-tp-init` | a time point's new subject, begun from its base: `longmc`, the base's masks, transform and surfaces | |

Every option and message is FreeSurfer's (`--help` gives its text), but `--debug`, whose trace of the shell's lines is not given. The forms of `fs-check-os --v` and
`csvprint --v` are compared with FreeSurfer's answers in the open probe's tables alone, as a word that begins with `-v` is never given to one of its programs here.
`fsr-getxopts`, `csvprint`, `rca-config` and `rca-config2csh` read text; where the originals end with an error of Python's, larmorx prints its words, not the lines before them.
`rca-base-init` goes on at once where FreeSurfer's waits ten seconds after its warning of grids that differ.

`fslregister` and `mni152reg` (`crates/larmorx-fs-cortex`) run larmorx's own [FLIRT and BET](fsl-flirt.md), whatever is installed: a BOLD series' reference on a recorded head ends 0.14 mm on average
(0.26 at most) from where FreeSurfer's copy of FLIRT puts it, 0.5 mm with `--dof 12`. With `--upstream-defects reproduce` they start the programs that FreeSurfer's scripts start
(`flirt.fsl`, `bet.fsl`, `fslswapdim.fsl`: found on the `PATH`), and everything is FreeSurfer's. A volume whose columns run to the right needs the user's FSL there, and nothing here. The
first run over translations alone needs a schedule of FSL's, FreeSurfer's copy or that of `$FSLDIR`; without either it is left out, with a line that says so. `--verbose` is compared in the open probe
alone.

**What they need of FreeSurfer:** nothing. Without `FREESURFER_HOME` the logs name the script alone and the version larmorx follows. `seg2cc` puts FreeSurfer's colour table
(`FreeSurferColorLUT.txt`) into a segmentation that is not a cube of voxels as small as its smallest size: without FreeSurfer it comes from larmorx's data cache, fetched at the first use
(`larmorx fetch`), or from `--ctab`. `mni152reg` needs FSL's brain.

## Speed

On a quiet machine, on a recorded head: `seg2cc` 0.7 s on one thread, 0.6 s on four or eight (FreeSurfer: 15 to 17 s). First estimates on a busy machine, on one thread: `fscalc` with three operations on volumes of 256³ voxels 0.8 s of the
processor's time (FreeSurfer: 7 s); `mergeseg --segid` 0.9 s (FreeSurfer: 11 s). On one, four and eight threads: `make_upright` 7.8, 3.9 and 3.4 s (FreeSurfer: 40, 31 and
30 s); a time point begun again from its base (`rca-long-tp-init`, with `longmc` in it) 2.5, 1.0 and 0.6 s (FreeSurfer: 12, 11 and 11 s). `fslregister` of a BOLD reference: 11.8 s on one
thread, 7 to 9 s on four (FreeSurfer: 12 to 16 s).

## What FreeSurfer does wrong

By default larmorx does what the script means to do and says so; with `--upstream-defects reproduce` it does what FreeSurfer does.

- **FS-1274**: a word that holds `-help` or `-version` anywhere (a subject called `a-help`) is taken for the option.
- **FS-1275**: `seg2cc --expert` always ends the script. Here its file is checked, and used by nothing.
- **FS-1276**: `seg2cc --ctab` has no effect. Here its table goes into the segmentation, where the script puts one in.
- **FS-1279**, **FS-1280**: `seg2cc` with a relative `SUBJECTS_DIR`, `--log` or `--tmp` looks for them again from the subject's folder.
- **FS-1341**: `mergeseg` ends where `SUBJECTS_DIR` is not set, though it reads nothing there.
- **FS-1679**: `extract_talairach_avi_QA.awk` prints `0,00000` for the quality where the machine's language writes a comma; here the numbers have a point.
- **FS-1504**: `longmc`'s log gives its minutes as seconds divided by 50.
- **FS-1805**: two blank lines in a file of expert options are taken for a program named twice (`fsr-checkxopts`, `rca-surfreg -expert`, `seg2cc --expert`).
- **FS-1806**: `fs-check-os` without `--check` ends with a message of the shell's.
- **FS-1830**: `csvprint` ends with an error of Python's at a row that is one value too short; here such a row is left out, as shorter ones are.
- **FS-1835**: `fsr-getxopts` prints nothing where the only option is `-n`.
- **FS-1837**: `rca-base-init`, `rca-long-tp-init` and `longmc` end at `-sd <folder>` with status 0, nothing done.
- **FS-2013**, **FS-2014**: `fscalc` takes a negative first number for a file's name, and a misspelled name for the number 1.
- **FS-2080**: `rca-base-init` takes `-base` only before `-tp`; without a subject it and `rca-long-tp-init` end with the shell's message, not their own.
- **FS-2081**: `longmc` takes several runs in the order in which the file system lists them; here by their names.
- **FS-2082**: `make_upright` says that it is done where a program failed.
- **FS-2084**: `fname2stem` stops at a file in the root folder, and at an extension in capitals; `longmc` at `001.MGZ` beside other runs.
- **FS-2234**: `fslregister` looks for a left-right reversal in the subject's name (`sub-01` always warns); here in the registration.
- **FS-2235**: `fslregister --bbr-no-mask` has no effect, and a `--bbr` that fails goes unnoticed.
- **FS-2236**: `fslregister --betmov` without the user's FSL goes on with the whole head.
- **FS-2200**: `longmc -conf2hires` with `-no-force-update` leaves `rawavg.mgz` in its old place when the base's transform is newer.
- **FS-2203**: where no temporary folder can be made in `fs_temp_dir --base <folder>`, or beside a script's output, it is made elsewhere without a word.
