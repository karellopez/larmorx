<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_robust_template.toml: edit that. -->
# mri_robust_template (the average of several volumes of a head)

`lx.freesurfer.mri_robust_template` (command line `larmorx freesurfer mri_robust_template`) is FreeSurfer 8.2.0's `mri_robust_template`. Registers several volumes of a head to each other and averages them, and gives no weight to what differs between them.

Each volume is registered to the average of all, the average is made again, until neither moves: no volume is favoured. The registrations are
`mri_robust_register`'s; `satit` or `sat` is needed.

recon-all averages several T1-weighted images of a session with it, its longitudinal stream makes a subject's own template,
fMRIPrep its anatomical reference.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-robust-template.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_robust_template.md`](../../specs/mri_robust_template.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-robust-template.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its template, transforms and every line of its report are FreeSurfer's, bit for bit, with `reproduce` and by default: sMRIPrep's calls (two and three
scans, `--longitudinal` too), recon-all's (`-base` too) and every option of `specs/mri_robust_template.md`. By default it differs only where a defect
below is corrected. FreeSurfer's program is taken with the correctly rounded complex square root that larmorx uses. The affine mean space
(`affine` without `fixtp`) is the published method's: FreeSurfer's holds numbers of memory it does not own (FS-1311). The result is the same for
any number of threads.

**Speed.** First estimates on a very busy machine (a load of 65), whole program, each program on the same number of threads: two T1-weighted scans as sMRIPrep asks
14 s on one thread and 7 on four (FreeSurfer 41 and 47); three scans 22 and 15 s (75 and 45), unbiased (`--longitudinal`) 68 and 45 s (236 and 155);
recon-all's `-base` of two time points 17 and 16 s (52 and 57). Two thirds of FreeSurfer's memory.

It needs nothing of a FreeSurfer installation.

## Python

`lx.freesurfer.mri_robust_template(volumes, output=None, *, satit=False, sat=None, average=None, transforms=None, mapmov=None, mapmovhdr=None, weights=None, oneminusw=False, masks=None, ixforms=None, affine=False, transonly=False, iscale=False, iscaleonly=False, iscalein=None, iscaleout=None, inittp=None, fixtp=False, noit=False, seed=None, cras=False, maxit=None, epsit=None, pairmaxit=None, pairepsit=None, highit=None, nomulti=False, subsample=None, leastsquares=False, finalnearest=False, conform=None, allow_diff_vox_size=False, res_thresh=None, frobnorm_thresh=None, floattype=False, doubleprec=False, vox2vox=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_robust_template(["run-1_T1w.nii.gz", "run-2_T1w.nii.gz"], satit=True, average=1)
r.output.data                                                          # the median of the two, registered
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriRobustTemplateResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The average. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_robust_template [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_robust_template` | Python | Meaning |
|---|---|---|
| `--mov` | `volumes` | The volumes. |
| `--template` | `output` | The average. Without a name it comes back in memory. |
| `--satit` | `satit=True` | Finds how large a difference may be before it counts little. |
| `--sat` | `sat` | That size instead: smaller leaves more out. |
| `--average` | `average` | How they are averaged: 0 the mean, 1 the median (it is), 2 and 3 Tukey's biweight. |
| `--lta` | `transforms` | The transforms, a file for each volume. |
| `--mapmov`, `--warp` | `mapmov` | The volumes on the average's grid, a file for each. |
| `--mapmovhdr` | `mapmovhdr` | The volumes with their voxels as they were and the transform in the header, a file for each. |
| `--weights` | `weights` | How little each voxel counted, a file for each volume. |
| `--oneminusw` | `oneminusw=True` | How much instead. |
| `--masks` | `masks` | Only voxels where these are not 0, a mask for each volume. |
| `--ixforms` | `ixforms` | The transforms it starts from, a file for each volume. |
| `--affine`, `-a` | `affine=True` | Twelve parameters instead of a rigid transform's six. |
| `--transonly` | `transonly=True` | Translations alone. |
| `--iscale`, `-i` | `iscale=True` | The intensities may differ by a factor, which is found too. |
| `--iscaleonly` | `iscaleonly=True` | Those factors alone, and no transforms. |
| `--iscalein` | `iscalein` | The factors it starts from, a file for each volume. |
| `--iscaleout` | `iscaleout` | The factors that were found, a file for each volume. |
| `--inittp` | `inittp` | The volume the first average is made on, from 1; 0: from all as they are; one is drawn without it. |
| `--fixtp` | `fixtp=True` | Registers the others to that volume, and does not average again. |
| `--noit` | `noit=True` | The first average alone. |
| `--seed` | `seed` | The seed of that draw. |
| `--cras` | `cras=True` | The average's centre is the mean of the volumes'. |
| `--maxit` | `maxit` | The rounds over all volumes at most (5). |
| `--epsit` | `epsit` | Ends when no transform changes by more than this (0.03). |
| `--pairmaxit` | `pairmaxit` | The rounds of each registration on each resolution at most (5). |
| `--pairepsit` | `pairepsit` | The end of each registration (0.01). |
| `--highit` | `highit` | The rounds on the highest resolution at most. |
| `--nomulti` | `nomulti=True` | The highest resolution alone. |
| `--subsample` | `subsample` | Reads a part of the voxels where every side has more than this. |
| `--leastsquares`, `-l` | `leastsquares=True` | Large differences count as they are. |
| `--finalnearest` | `finalnearest=True` | The nearest voxels' values for the last average. |
| `--conform` | `conform` | The average on recon-all's grid too, in this file. |
| `--allow-diff-vox-size` | `allow_diff_vox_size=True` | The volumes' voxels may be of different sizes. |
| `--res-thresh` | `res_thresh` | How far the voxels' sizes may differ and count as the same. |
| `--frobnorm-thresh` | `frobnorm_thresh` | How far the volumes' axes may. |
| `--floattype` | `floattype=True` | Works in 32-bit numbers whatever the volumes' types. |
| `--doubleprec` | `doubleprec=True` | Works in 64-bit numbers. |
| `--vox2vox` | `vox2vox=True` | The files' matrices are between voxels; the same transforms. |
| `--threads` | `n_threads` | |
| `--test` | | The library's own tests. |
| `--debug` | | What the program says and writes while it runs. |
| `--help`, `--usage`, `-h`, `-u` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_robust_template`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1062**: mri_robust_register and mri_robust_template with --subsample estimate a step's rotation, scale and shear as if every voxel's place were halved; by default each voxel's own place in the image (on nine pairs of heads nearer to the registration without subsampling every time: 0.0003 to 0.26 degrees from it instead of 0.0019 to 0.42).
- **FS-1065**: the robust location estimate of a set of values (Tukey's biweight, `mri_robust_template --average 2`) crashes unless the values are all almost equal; larmorx computes it in both modes.
- **FS-1080**: mri_robust_template with an option that takes an argument or a list given last dies of a segmentation fault (--template aborts instead); by default an error naming the option.
- **FS-1081**: mri_robust_template runs the inputs' registrations on several threads when it may: its printed lines and the sums of the inputs' centres then depend on the run; larmorx always gives the one-thread order.
- **FS-1082**: mri_robust_template's seed from the images' centres (no --seed and no --inittp) is converted to an unsigned integer without a range check: a sum of 2^32 or more gives an arbitrary seed; by default the largest unsigned integer.
- **FS-1083**: mri_robust_template takes the clock as the random target's seed when the images' centres are all 0 (no --seed and no --inittp), so the target and the printed seed change from run to run; by default the seed stays 0.
- **FS-1084**: mri_robust_template with fewer --masks than inputs reads the missing masks' names from memory past the list; larmorx ends with an error at the first input without a mask in both modes.
- **FS-1085**: mri_robust_template with one 4-D input and a mask that does not read checks the input instead of the mask and dies of a segmentation fault; by default the error of an input that does not read, naming the mask.
- **FS-1086**: mri_robust_template with one 4-D input and more than one mask reads none of them and dies of a segmentation fault on the first frame; by default an error.
- **FS-1087**: mri_robust_template with an --ixforms file that does not read dies of a segmentation fault; by default the error 'could not read transform file'.
- **FS-1088**: mri_robust_template with a morph (.m3z) as --ixforms reads the morph as a linear transform (memory contents); larmorx ends with an error in both modes.
- **FS-1089**: mri_robust_template with one 4-D input and fewer --ixforms than frames applies the missing transforms through no transform and dies of a segmentation fault; by default an error.
- **FS-1090**: mri_robust_template --mapmov with one name writes the mapped inputs as one 4-D image whose header is a default one (1 mm voxels, a default orientation and centre), not the template's; by default the template's header.
- **FS-1091**: mri_robust_template --conform does not write a conformed template (256^3, 1 mm): it prints 'not implemented, yet' for each input and writes the template resampled trilinearly in its own space; kept, noted.
- **FS-1092**: mri_robust_template --inittp with a number larger than the number of inputs reads past its list of images (memory contents); larmorx ends with an error in both modes.
- **FS-1093**: mri_robust_template --inittp 0 without --ixforms, with --noit or with two inputs, maps the inputs with no transform and dies of a segmentation fault; by default an error.
- **FS-1094**: mri_robust_template --weights with --leastsquares and the global iterations stores each input's weights past the end of a list it never sized (heap memory); larmorx keeps no weights in both modes.
- **FS-1095**: mri_robust_template --average 3 builds a matrix of (inputs x voxels) rows and voxels columns, which no image of a useful size fits in memory; larmorx ends with an error above 2,048 voxels in both modes.
- **FS-1096**: mri_robust_template ends with status 0 when the template or one of its outputs (transforms, intensity factors, mapped inputs, weights) could not be written; by default status 1 after the program's messages.
- **FS-1097**: mri_robust_template with one 4-D input and no --inittp draws its random initial target among one name, so it always starts from frame 1; kept, noted.
- **FS-1098**: mri_robust_template --debug writes its debug files into the template's folder name cut two bytes short (out/t.mgz: into the working folder with the prefix 'ou'); by default into the template's folder.
- **FS-1099**: the matrix logarithm of mri_robust_template's affine mean space (--affine without --fixtp), of a transform with an eigenvalue on the nonpositive real axis (a reflection, or a zero eigenvalue): FreeSurfer prints that the principal logarithm is not defined and goes on to a logarithm that is not the principal one, which nearly always ends in its 'Result too imaginary to ignore!' error; refused with the message and status 1 by default.
- **FS-1100**: the matrix logarithm of mri_robust_template's affine mean space, of a transform whose eigenvalues fall into separate groups (more than 0.1 apart) one of which holds two or more eigenvalues: a term is left out of the equations that connect the groups, so the logarithm is wrong (and FreeSurfer then usually ends with 'Result too imaginary to ignore!'), and so is the mean space; computed correctly by default.
- **FS-1311**: the matrix exponential of mri_robust_template's affine mean space (--affine without --fixtp) computes with numbers it reads from memory it does not own (uninitialized memory in the official build): its result is NaN or arbitrary, and so is the mean space (memory contents); the numbers the method defines in both modes, noted.
- **FS-1312**: the matrix logarithm of mri_robust_template's affine mean space ends the program ('Result too imaginary to ignore!') when the imaginary part of its complex intermediate result passes 10 n 2^-52 times the result's one-norm, a bound below the rounding of its own complex arithmetic: about one ordinary near-identity transform in twenty is refused; by default refused only above sqrt(2^-52) times the norm.
- **FS-1840**: mri_robust_template --inittp 0 without --ixforms puts its first template where the first input's voxel-to-scanner matrix leads the mean of the inputs' centroids, which are places in the scanner already: the template and its transforms lie some 200 mm away from the heads; larmorx puts it at the mean of the centroids.
- **FS-1841**: mri_robust_template --average 3 (one robust regression of all voxels): without --sat, or with --satit, its saturation is -1 and the template is 0 at every voxel, after VNL's line that the matrix is rank-deficient; with a --sat one voxel brighter than it in every image is enough to spoil the solution; larmorx computes the robust mean that the option names, for images of any size.
- **FS-1844**: mri_robust_template --masks takes a mask on another grid than its image by its voxels' numbers in the file (and, past the mask's end, whatever the memory holds) instead of laying it where its voxels are.
- **FS-1845**: mri_robust_template --leastsquares says that it uses least squares and registers robustly all the same; by default the registrations are least squares.
- **FS-1846**: mri_robust_register and mri_robust_template --iscaleonly on images whose grids differ compare them voxel by voxel, not where they lie, and lose the transform between them; by default they are compared where they lie, and the transform stays.
- **FS-1848**: mri_robust_register and mri_robust_template with an intensity scale on images of 32-bit integers do not scale them (MRIvalScale: unsupported type 1): the factor that is found is wrong, and with --iscaleonly the images compared are zeros; by default they are scaled.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
