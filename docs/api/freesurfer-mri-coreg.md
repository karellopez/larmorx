<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_coreg.toml: edit that. -->
# mri_coreg (two volumes of a head registered by their joint histogram)

`lx.freesurfer.mri_coreg` (command line `larmorx freesurfer mri_coreg`) is FreeSurfer 8.2.0's `mri_coreg`. Registers two volumes of a head by their joint histogram, as SPM's coregistration does: a rigid transform, or up to 12 parameters.

The transform that makes the two volumes' intensities say most about each other (the normalized mutual information) is
searched for with Powell's method, first on a coarse grid of voxels, then on a finer one. fMRIPrep runs it to start
`bbregister` with a functional volume and the anatomy.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-coreg.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_coreg.md`](../../specs/mri_coreg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-coreg.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its registration, every line of its report and every file are FreeSurfer's, bit for bit, with `reproduce` on every case compared, and by default on
fMRIPrep's and recon-all's calls on four recorded heads. By default it differs only where a defect below is corrected, and where its correctly
rounded logarithm gives another last digit. The registration is the same for any number of threads.

**Speed.** First estimates on a busy machine, whole program, each program on the same number of threads: fMRIPrep's call 2.7 s on one thread and 1.1 on
four and on eight (FreeSurfer 63, 32 and 36); a T2-weighted image to its T1 4.2, 1.4 and 0.96 s (82, 41 and 28); FreeSurfer's own settings 6.6, 2.5
and 2.0 s (210, 89 and 65). It takes 160 MB for a head where FreeSurfer takes 424.

It needs nothing of a FreeSurfer installation. Slower than FreeSurfer for now: `ref_fwhm` on a reference of whole numbers.

## Python

`lx.freesurfer.mri_coreg(moving, reference=None, output=None, *, register_dat=None, subject=None, ref_mask=None, no_ref_mask=False, mov_mask=None, dof=None, zscale=False, xz_plane=False, xy_plane=False, xy_plane_affine=False, separations=(), ftol=None, linmintol=None, nitersmax=None, bf=None, bf_lim=None, bf_nsamp=None, sat=None, seed=None, no_coord_dither=False, no_intensity_dither=False, no_dither=False, mov_idither=None, no_smooth=False, ref_fwhm=None, mov_oob=None, cras0=None, centroid=False, trans=None, rot=None, scale=None, shear=None, init_reg=None, init_reg_save=False, ras2ras=False, conf_ref=False, params=False, final_cost=False, log_cost=False, movout=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_coreg("boldref.nii.gz", "T1w.nii.gz", dof=6)
r.output.matrix                                                        # 4 x 4, from boldref to T1w
r = lx.freesurfer.mri_coreg("boldref.nii.gz", subject="sub-01", subjects_dir="derivatives/freesurfer",
                            output="init.lta")                         # against the subject's brainmask.mgz
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriCoregResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The transform. |
| `init_reg_save` | `LinearTransform` or `Path` or `None` | The transform it starts from. |
| `params` | `str` or `Path` or `None` | The parameters found, as text. |
| `final_cost` | `str` or `Path` or `None` | The last value of the cost, as text. |
| `log_cost` | `str` or `Path` or `None` | Every value of the cost, as text. |
| `movout` | `Image` or `Path` or `None` | The moving volume after its mask. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_coreg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_coreg` | Python | Meaning |
|---|---|---|
| `--mov` | `moving` | The volume that moves. |
| `--ref`, `--targ` | `reference` | The volume it is registered to; with `subject`, that subject's `brainmask.mgz` without it. |
| `--reg`, `--lta` | `output` | The transform. Without a name it comes back in memory. |
| `--regdat` | `register_dat` | The transform as `register.dat` too. |
| `--s` | `subject` | A subject: its `brainmask.mgz` is the reference and its `aparc+aseg.mgz` the reference's mask. |
| `--ref-mask` | `ref_mask` | Only voxels of the reference where this volume is not 0 count. |
| `--no-ref-mask` | `no_ref_mask=True` | No mask of the reference with `subject`. |
| `--mov-mask` | `mov_mask` | Only voxels of the moving volume where this volume is not 0 count. |
| `--dof` | `dof` | The parameters: 6 (rigid, the default), 7 (one scale), 9 (three scales) or 12 (affine). |
| `--zscale` | `zscale=True` | Rigid, and a scale along the third axis. |
| `--xztrans+yrot`, `--2dz` | `xz_plane=True` | Two translations and the rotation in the plane of the first and third axes. |
| `--xytrans+zrot` | `xy_plane=True` | Two translations and the rotation in the plane of the first two axes. |
| `--xytrans+zrot+xyscale+xyshear` | `xy_plane_affine=True` | The same with two scales and a shear. |
| `--sep` | `separations` | The distances between the voxels that are read, one search for each (4, then 2). As many as wanted. |
| `--ftol` | `ftol` | The search ends when the cost changes by less than this part of it (1e-7). |
| `--linmintol` | `linmintol` | The same for the search along one line (0.001). |
| `--nitersmax` | `nitersmax` | The search's rounds at most (4). |
| `--bf`; `--no-bf` | `bf=True`; `False` | First tries translations and rotations over a range (it does). |
| `--bf-lim` | `bf_lim` | That range, in mm and degrees either way (30). |
| `--bf-nsamp` | `bf_nsamp` | The tries in that range (30). |
| `--sat` | `sat` | Intensities above this percentile count as its value (99.99). |
| `--seed` | `seed` | The seed of the small random shifts of positions and intensities (53). |
| `--no-coord-dither` | `no_coord_dither=True` | No random shifts of the positions. |
| `--no-intensity-dither` | `no_intensity_dither=True` | No random shifts of the intensities. |
| `--no-dither` | `no_dither=True` | Neither. |
| `--mov-idither` | `mov_idither` | The moving volume's shifts of intensity, instead of random ones. |
| `--no-smooth` | `no_smooth=True` | The volumes are not smoothed first. |
| `--ref-fwhm` | `ref_fwhm` | The reference alone is smoothed, by so many mm. |
| `--mov-oob`; `--no-mov-oob` | `mov_oob=True`; `False` | Voxels that fall out of the moving volume count as 0 (they are left out). |
| `--cras0`; `--no-cras0` | `cras0=True`; `False` | The search starts with the volumes' centres on each other (it does); `False`: with their scanner coordinates. |
| `--centroid` | `centroid=True` | It starts with the centres of the intensities on each other. |
| `--trans` | `trans` | Translations to start from, in mm; from the scanner coordinates then. |
| `--rot` | `rot` | Rotations to start from, in degrees. |
| `--scale` | `scale` | Scales to start from. |
| `--shear` | `shear` | Shears to start from. |
| `--init-reg` | `init_reg` | A transform to start from. |
| `--init-reg-save` | `init_reg_save` | The transform it starts from. `True`: in memory. |
| `--ras2ras` | `ras2ras=True` | The file's matrix is between scanner coordinates, not between voxels; the same transform. |
| `--conf-ref` | `conf_ref=True` | The reference is first put on recon-all's grid. |
| `--params` | `params` | The parameters found, as text. `True`: in memory. |
| `--final-cost` | `final_cost` | The last value of the cost, as text. `True`: in memory. |
| `--log-cost` | `log_cost` | Every value of the cost, as text. `True`: in memory. |
| `--movout` | `movout` | The moving volume after its mask. `True`: in memory. |
| `--sd`, `-SDIR` | `subjects_dir` | |
| `--threads`, `--nthreads` | `n_threads` | |
| `--6`, `--9`, `--12` | | `dof`, which also names the parameters in the outputs. |
| `--regheader` | `cras0=False` | |
| `--init-reg-save-only`, `--init-cost-only`, `--checkopts`, `--nocheckopts` | | End the program before the registration. |
| `--mat2par`, `--mat2par-vox`, `--mat2rot`, `--par2mat`, `--lrrev`, `--rms`, `--landmarks`, `--landmarks-2d` | | Programs of their own, which convert transforms: use the command line. |
| `--rusage` | | Read, and without an effect. |
| `--debug`, `--diag`, `--diag-show`, `--diag-verbose` | | What the program says while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_coreg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1313**: mri_coreg with more than 10 --sep options writes past the 10 spatial scales it keeps (memory corruption); a clear error in both modes.
- **FS-1314**: mri_coreg --threads (or --nthreads) with an argument that is no number sets the thread count from a value never written (memory contents); the count is left as it was, noted.
- **FS-1315**: mri_coreg --s crashes when it cannot form the subject's file names: no FreeSurfer environment (FREESURFER_HOME or its colour table missing), or a name of 3,000 bytes or more; a clear error by default.
- **FS-1316**: mri_coreg's --par2mat parameters and --rms radius that are no number: the program goes on with values never written (memory contents); taken as 0, noted.
- **FS-1317**: mri_coreg --rms with two or three arguments reads the missing registration names past the command line and crashes, as it does when its output file does not open or a registration holds no matrix; a clear error by default.
- **FS-1318**: mri_coreg --lrrev of a transform whose source volume has no left-right axis (an orientation without L or R) writes outside its vector (memory corruption); a clear error in both modes.
- **FS-1319**: mri_coreg's brute-force search never ends when its step does not advance the parameter (--bf-lim 0, a negative --bf-nsamp, a step below the parameter's precision); a clear error in both modes.
- **FS-1320**: mri_coreg's saturation percentile reads past its sorted values when the percentile's place rounds to the last value or beyond (--sat 100, or the default 99.99 on a volume of fewer than 5,000 voxels: memory contents); the last value by default, 0 with reproduce, noted.
- **FS-1321**: mri_coreg samples outside a volume's voxels where a mapped coordinate is not a number (parameters or matrices that are NaN); a clear error in both modes.
- **FS-1322**: mri_coreg --dof above 12 (with the default parameter schema) reads and writes past its 12 parameters (memory corruption: a result that depends on memory); a clear error in both modes.
- **FS-1323**: mri_coreg --sep 0 divides by zero (a crash) and a negative --sep never ends; a clear error in both modes.
- **FS-1324**: mri_coreg's --init-cost-only, --params and --final-cost files that do not open: the program writes through no file and crashes; a clear error by default.
- **FS-1325**: mri_coreg with a singular final voxel-to-voxel matrix writes a registration without a matrix, and --conf-ref goes on with no volume when the reference does not conform; a clear error in both modes.
- **FS-1326**: mri_coreg --landmarks with a pair file whose first line does not hold every number uses values never written (memory contents); taken as 0, noted.
- **FS-1327**: mri_coreg --landmarks with points whose least-squares system is singular (fewer than four points in general position, three for --landmarks-2d) goes on with no matrix: it crashes with RAS coordinates (the output LTA left empty) and ends with an error with VOX and TKR ones; a clear error by default.
- **FS-1749**: mri_coreg --ras2ras writes the matrix between the two volumes' voxels into a file that says it is one between scanner coordinates (and makes --regdat's from it): a wrong registration; larmorx writes the matrix between scanner coordinates.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
