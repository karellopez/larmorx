<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_vol2vol.toml: edit that. -->
# mri_vol2vol (a volume on the grid of another)

`lx.freesurfer.mri_vol2vol` (command line `larmorx freesurfer mri_vol2vol`) is FreeSurfer 8.2.0's `mri_vol2vol`. Resamples a volume onto the grid of another one through a registration, an affine transform or a warp of recon-all's.

It takes a registration in FreeSurfer's, FSL's or MNI's formats, or the two volumes' scanner coordinates (`regheader`). With `inv` the
target is resampled onto the moving volume's grid instead. It can also leave the voxels as they are and rewrite the header alone
(`no_resample`), fill larger voxels with the average of smaller ones (`fill_average`), or carry a volume through recon-all's warp to its atlas
(`morph`) and back (`inv_morph`).

`bbregister` and FreeSurfer 8's scripts run it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-vol2vol.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_vol2vol.md`](../../specs/mri_vol2vol.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-vol2vol.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's byte for byte with `reproduce`, on every case compared: fMRIPrep's call that puts `aseg.mgz` on the T1-weighted image,
recon-all's, and every option of `specs/mri_vol2vol.md`. By default it differs only where a defect below is corrected. The files are the same for any number
of threads.

**Speed.** First estimates on a busy machine, whole program, for a head (FreeSurfer works on one thread): fMRIPrep's labels on the T1-weighted image 0.14 s
on one thread and 0.09 on four (FreeSurfer 2.4), a volume on another grid between its voxels 0.59 and 0.28 s (2.5), on a finer grid 1.1 and 0.39 s (2.7),
through a morph 1.2 and 0.76 s (6.0), a fill 3.4 and 2.8 s (15). The cubic B-spline gains least: 5.3 s instead of 6.0.

Not in the clean room yet: `--soap` with a count of iterations below 0 (FreeSurfer still does the first step; here the volume stays as it is).

## Python

`lx.freesurfer.mri_vol2vol(moving, target=None, output=None, *, reg=None, lta=None, lta_inv=None, fsl=None, xfm=None, regheader=False, mni152reg=False, subject=None, subject_name=None, inv=False, tal=False, talres=None, talxfm=None, fstarg=None, rot=None, trans=None, shear=None, reg_final=None, save_reg=None, interp=None, precision=None, keep_precision=False, no_resample=False, no_resample_scale=None, fill_average=False, fill_conserve=False, fill_upsample=None, downsample=None, crop=None, slice_crop=None, slice_reverse=False, slice_bias=None, mul=None, voxel_shift_map=None, vsm_pedir=None, vsm_reg=None, new=False, morph=False, m3z=None, inv_morph=False, m3z_is_a_file=False, filter=False, displacement=False, cost=None, soap=None, synth=False, seed=None, delta=False, kernel=False, mr=None, ctab=None, copy_ctab=False, vg_thresh=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_vol2vol("boldref.nii.gz", "T1w.nii.gz", lta="boldref2T1w.lta")   # on the T1w's grid
r = lx.freesurfer.mri_vol2vol("aseg.mgz", "orig/001.mgz", regheader=True, interp="nearest")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriVol2volResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The resampled volume. |
| `displacement` | `Image` or `Path` or `None` | How far the transform moves each voxel, in mm. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_vol2vol [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_vol2vol` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The volume that is resampled. |
| `--targ` | `target` | The volume whose grid it gets. |
| `--o`, `--out` | `output` | The resampled volume. Without a name it comes back in memory. |
| `--reg` | `reg` | The registration from the moving volume to the target: a `register.dat` or an LTA. |
| `--lta` | `lta` | The same, an LTA file (`.lta`). |
| `--lta-inv` | `lta_inv` | An LTA file of the other direction. |
| `--fsl`, `--fslreg` | `fsl` | FSL's matrix; with a second one, the first without the second's part. |
| `--xfm` | `xfm` | MNI's `.xfm`, between scanner coordinates. |
| `--regheader` | `regheader=True` | The two volumes' scanner coordinates are the same. |
| `--mni152reg` | `mni152reg=True` | The registration of MNI152's 2 mm template to `fsaverage`; the template of `FSLDIR` is the target. |
| `--s` | `subject` | The subject; the moving volume is on its grid. |
| `--subject` | `subject_name` | The subject's name alone. |
| `--inv` | `inv=True` | The target is resampled onto the moving volume's grid. |
| `--tal` | `tal=True` | Resamples to Talairach space, through the subject's transform. |
| `--talres` | `talres` | Its voxels: 1 or 2 mm. |
| `--talxfm` | `talxfm` | That transform's name (`talairach.xfm`). |
| `--fstarg` | `fstarg` | The target is the subject's volume: its name, or an empty list for `orig.mgz`. |
| `--rot` | `rot` | Rotations applied after the registration, in degrees. |
| `--trans` | `trans` | Translations applied after it, in mm. |
| `--shear` | `shear` | Shears applied after it. |
| `--reg-final` | `reg_final` | The registration with those, written to this file. |
| `--save-reg`; `--no-save-reg` | `save_reg=True`; `False` | Writes the output's registration beside it. |
| `--interp` | `interp` | How a value between voxels is made (`trilinear`). |
| `--precision` | `precision` | The output's type (`float`). |
| `--keep-precision` | `keep_precision=True` | The moving volume's type. |
| `--no-resample` | `no_resample=True` | The voxels stay as they are and the header alone is changed. |
| `--no-resample-scale` | `no_resample_scale` | The same, and whether the voxels' sizes may change in the header (1) or not (0). |
| `--fill-average` | `fill_average=True` | Each output voxel is the average of the moving voxels in it. |
| `--fill-conserve` | `fill_conserve=True` | Each output voxel is their sum. |
| `--fill-upsample` | `fill_upsample` | Each moving voxel is cut into so many along each side for that (2). |
| `--downsample` | `downsample` | Joins so many voxels along each axis into one, by their average. |
| `--crop` | `crop` | Without a target: the box around the moving volume's voxels above 0, with voxels smaller by this factor. |
| `--slice-crop` | `slice_crop` | The slices from the first to the second alone. |
| `--slice-reverse` | `slice_reverse=True` | The slices in the reverse order. |
| `--slice-bias` | `slice_bias` | A brightness that changes along the slices (1). |
| `--mul` | `mul` | Every value times this number. |
| `--vsm` | `voxel_shift_map` | A voxel-shift map: the volume's distortion is corrected while it is read. |
| `--vsm-pedir` | `vsm_pedir` | The axis of that map: 1, 2 (it is) or 3, negative for the other direction. |
| `--vsm-reg` | `vsm_reg` | The registration of that map to the volume. |
| `--new` | `new=True` | The second way to resample, which knows voxel-shift maps. |
| `--morph` | `morph=True` | Through the subject's warp onto its atlas. |
| `--m3z` | `m3z` | That warp's name (`talairach.m3z`). |
| `--inv-morph` | `inv_morph=True` | Through the warp the other way: from the atlas to the subject. |
| `--noDefM3zPath` | `m3z_is_a_file=True` | The warp's name is a file's, not one of the subject's folder. |
| `--filter` | `filter=True` | Each voxel of a warped segmentation gets the commonest label around it. |
| `--disp` | `displacement` | How far the transform moves each voxel, in mm. `True`: in memory. |
| `--cost` | `cost` | A number for how well gray and white matter differ in the result is added to this text file. |
| `--soap` | `soap` | Fills the volume from the voxels where this one is not 0, by averaging neighbours so many times. |
| `--synth` | `synth=True` | Noise instead of the moving volume's values. |
| `--seed` | `seed` | The seed of that noise. |
| `--delta` | `delta=True` | Writes how far each voxel moves instead of the volume. |
| `--kernel` | `kernel=True` | Writes each voxel's eight trilinear weights instead of the volume. |
| `--mr`; `--nomr` | `mr=True`; `False` | The output keeps the target's echo and repetition times. |
| `--ctab` | `ctab` | The output gets this table of names and colours. |
| `--copy-ctab` | `copy_ctab=True` | The output gets the moving volume's table. |
| `--vg-thresh` | `vg_thresh` | How far two volumes' geometries may differ and count as the same (0.001). |
| `--sd` | `subjects_dir` | |
| `--trilin`, `--nearest`, `--cubic` | `interp` | |
| `--cost-only` | | Ends without a volume: use the command line. |
| `--spm-warp`, `--gcam`, `--gcam0`, `--map-point`, `--map-point-inv-lta` | | Programs of their own: use the command line. |
| `--debug`, `--gdiagno` | | What the program says while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_vol2vol`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1177**: mri_vol2vol --crop without a target volume, an LTA or --downsample stops with ERROR: No target volume supplied. (status 1), although --crop makes its own target; corrected: the crop is made.
- **FS-1178**: mri_vol2vol: a target or registration name built from SUBJECTS_DIR, FSLDIR or FREESURFER_HOME (--fstarg, --tal, --mni152reg) of 2,000 bytes or more, or a --save-reg output name of 996 bytes or more: the official build aborts (*** buffer overflow detected ***: terminated, status 134); corrected: the whole name is used.
- **FS-1179**: mri_vol2vol --downsample with a factor of 0 for the second or third axis ends with a floating-point exception (status 136); a factor below 0 makes a grid of negative size, refused by the allocation's messages (status 1); corrected: ERROR: --downsample's factors must be 1 or more, status 1.
- **FS-1180**: mri_vol2vol --inv with an LTA and no --mov crashes (status 139) where it reads the moving volume's header (with --keep-precision, or with --targ); corrected: an error naming the missing --mov, status 1.
- **FS-1181**: mri_vol2vol --crop cuts the moving volume to one voxel more than the box of its voxels above 0 on each axis (the output one voxel per axis larger, times the scale), and crashes (status 139) when the box reaches the volume's last voxel on any axis; corrected: the box itself.
- **FS-1183**: mri_vol2vol --reg with a tkregister register.dat (not an .lta) and a target (--targ or --fstarg) always stops with LTAchangeType: src geometry must be valid (status 252): the register.dat's matrix is never applied; corrected: the register.dat's matrix maps the target to the moving volume.
- **FS-1182**: mri_vol2vol --crop with a scale that leaves no voxel (0, or so small that a size rounds to 0) writes an empty volume with status 0, and a negative scale stops with the allocation's messages (status 1); corrected: ERROR: --crop's scale <s> leaves no voxel, status 1.
- **FS-1184**: mri_vol2vol --map-point with a coordinate or a coordinate kind that is not a number maps memory contents (the number is never read); corrected: ERROR: --map-point: <argument> is not a number, status 1.
- **FS-1185**: mri_vol2vol --cost with a regseg segmentation smaller than the resampled volume reads past the segmentation (memory contents); corrected: ERROR: SegRegCost(): regseg and f differ in size, and the cost line is not written.
- **FS-1186**: mri_vol2vol --cost with a cost file that cannot be opened for appending (a folder that does not exist or cannot be written) crashes (status 139) after the resampling; corrected: ERROR: could not open <file>, status 1.
- **FS-1187**: mri_vol2vol --cost when the cost is refused (ERROR: SegRegCost(): regseg type must be int, uchar, or float, or f type must be float, as with --precision other than float) still appends a line of eight numbers that were never computed (memory contents); corrected: no line is written and the program ends with status 1.
- **FS-1188**: mri_vol2vol --gcam with a source LTA and no morph (gcam 0) stops with ERROR: MRIvol2volGCAM(): neither src nor dst of Dest LTA matches the src vol geom of the Source LTA when the destination LTA's destination (not its source) is the source LTA's source, the case the check is meant to accept; corrected: the destination LTA is used as it is.
- **FS-1189**: mri_vol2vol --gcam with a voxel shift map and a phase-encoding direction (--vsm-pedir before --gcam) other than 1, 2 or 3: a negative direction squares the shift and writes outside the point's coordinates (a crash or memory corruption), 0 crashes, 4 changes the point's homogeneous coordinate (no effect), others write past it; corrected: -1, -2, -3 shift along that axis in the negative direction, others end with ERROR: MRIvol2volGCAM: pedir=<p>, must be +/-1, +/-2, +/-3, status 1.
- **FS-1190**: mri_vol2vol --gcam0 (and --gcam with MY_MORPHS_DO_NOT_CONFORM_DEAL_WITH_IT set) without a destination LTA (0, or a file that does not read) crashes (status 139); corrected: ERROR: MRIvol2volGCAM0(): a destination LTA is needed, status 1.
- **FS-1191**: mri_vol2vol --morph and --inv-morph with a morph name of 1,000 bytes or more (SUBJECTS_DIR/<subject>/mri/transforms/<m3z>, or the --m3z name with --noDefM3zPath): the official build aborts (*** buffer overflow detected ***: terminated, status 134); corrected: the whole name is used.
- **FS-1192**: mri_vol2vol --morph --filter (the mode filter of the morphed volume) on values below -0.5, or not a number, counts them outside its histogram (memory contents or a crash); corrected: they are counted as values of their own.
- **FS-1193**: mri_vol2vol --cost without a segmentation SUBJECTS_DIR/<subject>/mri/regseg (.nii, .nii.gz, .mgh, .mgz, .img and the like) crashes (status 139) after the resampling; corrected: ERROR: --cost: cannot find the segmentation <name>, status 1.
- **FS-2194**: mri_vol2vol --soap with --inv smooths the moving volume, of which it has read the header alone, and crashes (status 139); larmorx ends with an error.
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1747**: mri_vol2vol --crop, or --soap, with --disp and no --o writes to no name and crashes (status 139) after its work; corrected: ERROR: No output volume supplied., status 1, before it.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
