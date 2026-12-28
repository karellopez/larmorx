<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_volsynth.toml: edit that. -->
# mri_volsynth (a volume of noise or of a known shape)

`lx.freesurfer.mri_volsynth` (command line `larmorx freesurfer mri_volsynth`) is FreeSurfer 8.2.0's `mri_volsynth`. Makes a volume of random numbers of a chosen distribution, or of a known shape: a sphere, a cube, a grid, a single voxel.

The grid is that of a `template`, or is said by `dim` and `res`. `pdf` names what fills it. The random numbers come from `seed`; without one
every run gives others. recon-all's `mri_volsynth` calls make volumes of ones, for masks.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-volsynth.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_volsynth.md`](../../specs/mri_volsynth.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-volsynth-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The same seed gives FreeSurfer's numbers, bit for bit, in every distribution and shape, smoothed and rescaled too. The smoothing through the Fourier
transform (`fft`) is larmorx's own, in double precision: with FreeSurfer's behaviour asked for (`upstream_defects="reproduce"`) its values are FreeSurfer's
to a few millionths of the largest; by default the kernel is normalised and its width is in mm (FS-2006).

By default the ratios `tr` and `Fr` are ratios in every frame, where FreeSurfer divides the first alone (FS-2517).

## Python

`lx.freesurfer.mri_volsynth(template=None, output=None, *, dim=None, dim_surf=None, nframes=None, res=None, vox_size=None, tr=None, cdircos=None, rdircos=None, sdircos=None, c_ras=None, p0=None, pdf=None, seed=None, seedfile=None, gmean=None, gstd=None, dof=None, dof_num=None, val_a=None, val_b=None, vox_radius=None, mm_radius=None, sphere_center=None, delta_crsf=None, delta_val=None, delta_val_off=None, bb=None, checker=False, grid=None, cube=None, fwhm=None, fft=False, rescale=None, nogmnnorm=False, hsc=None, offset=False, offset_mid=False, spike=None, abs=False, precision=None, ctab=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_volsynth(template="boldref.nii.gz", pdf="gaussian", seed=1234, fwhm=5)
r = lx.freesurfer.mri_volsynth(dim=(64, 64, 32, 1), res=(3, 3, 3, 2), pdf="sphere", vox_radius=10)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriVolsynthResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The volume. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_volsynth [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_volsynth` | Python | Meaning |
|---|---|---|
| `--template`, `--temp` | `template` | The volume whose grid it gets. |
| `--o`, `--vol` | `output` | The volume. Without a name it comes back in memory. |
| `--dim` | `dim` | The voxels along the three axes, and the frames. |
| `--dim-surf` | `dim_surf` | As many voxels as this surface has vertices, in one row. |
| `--nframes` | `nframes` | The frames. |
| `--res` | `res` | The voxels' sides in mm, and the repetition time (1, 1, 1, 2). |
| `--vox-size` | `vox_size` | The voxels' sides, with the template's extent in mm kept. |
| `--tr`, `--TR` | `tr` | The repetition time, in ms. |
| `--cdircos` | `cdircos` | The direction of the first axis (1, 0, 0). |
| `--rdircos` | `rdircos` | Of the second (0, 1, 0). |
| `--sdircos` | `sdircos` | Of the third (0, 0, 1). |
| `--c_ras` | `c_ras` | The centre (0, 0, 0). |
| `--p0` | `p0` | The first voxel's place instead. |
| `--pdf` | `pdf` | What fills it (`gaussian`): random numbers `uniform`, `chi2`, `z`, `t` or `F`; `const` (the value `val_a`), `sphere`, `delta` (one voxel), `voxcrs` (each voxel's own indices), ...; the specification lists all. |
| `--seed` | `seed` | The seed of the random numbers; the clock's without it. |
| `--seedfile` | `seedfile` | The seed is written to this file. |
| `--gmean` | `gmean` | The normal numbers' mean (0). |
| `--gstd` | `gstd` | Their standard deviation (1). |
| `--dof`, `--dof-den` | `dof` | The degrees of freedom of `t`, and of `F`'s denominator (20). |
| `--dof-num` | `dof_num` | Of `F`'s numerator (2). |
| `--val-a` | `val_a` | The value of a shape (1). |
| `--val-b` | `val_b` | The value around it (0). |
| `--vox-radius`, `--radius` | `vox_radius` | The sphere's radius, in voxels. |
| `--mm-radius` | `mm_radius` | The same in mm. |
| `--sphere-center` | `sphere_center` | The sphere's centre, as a voxel. |
| `--delta-crsf` | `delta_crsf` | The single voxel, and its frame. |
| `--delta-val` | `delta_val` | Its value (1). |
| `--delta-val-off` | `delta_val_off` | The other voxels' (0). |
| `--bb` | `bb` | A box: its first voxel, and its sides. |
| `--checker` | `checker=True` | A checkerboard. |
| `--grid` | `grid` | Lines every so many voxels along each axis (8, 8, 2). |
| `--cube` | `cube` | The middle and the eight corners of a cube of so many mm. |
| `--fwhm` | `fwhm` | Smooths it, by so many mm. |
| `--fft` | `fft=True` | Smooths by Fourier transforms. |
| `--rescale`; `--norescale` | `rescale=True`; `False` | Brings the values back to their mean and standard deviation after that (it does). |
| `--nogmnnorm` | `nogmnnorm=True` | The smoothing's weights as they are, not with a sum of 1. |
| `--hsc` | `hsc` | Multiplies each frame by a number drawn between these two. |
| `--offset` | `offset=True` | Adds the template's first frame to every frame. |
| `--offset-mid` | `offset_mid=True` | Adds its middle frame. |
| `--spike` | `spike` | Sets this frame to 1e9. |
| `--abs` | `abs=True` | The absolute values. |
| `--precision` | `precision` | The type (`float`). |
| `--ctab` | `ctab` | The output gets this table of names and colours. |
| `--curv` | | Writes one value a vertex into a subject's folder: use the command line. |
| `--cp`, `--sum2`, `--hsynth` | | Programs of their own: use the command line. |
| `--no-output` | | Writes nothing. |
| `--debug` | | What the program says while it runs. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_volsynth`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1997**: mri_volsynth --tr (--TR) never changes the volume: FreeSurfer reads it before the option is known, and with a template sets it on the template after its header was copied; corrected: the volume's repetition time.
- **FS-1998**: mri_volsynth --vox-size takes three sizes and drops the argument after them (the next option, which is lost); corrected: three, and a fourth only when it is a number.
- **FS-1999**: mri_volsynth without something an option needs (--no-output without --o, --checker, --offset or --cp without a template, --hsynth without its output or with an input that does not read): FreeSurfer reads through a NULL and crashes (status 139); by default an error, status 1.
- **FS-2000**: mri_volsynth --nframes with a template and a distribution that makes its own number of frames (voxcrs and crs 3, boundingbox, sliceno and indexno 1): FreeSurfer gives the volume the larger number and reads outside its memory; by default an error, status 1, and in reproduce FreeSurfer's crash (status 139).
- **FS-2001**: mri_volsynth --spike 0 does nothing (only time points above 0 are looked at); corrected: every value at time point 0 set to 1e9.
- **FS-2002**: mri_volsynth --spike with a time point past the last frame is refused only with a template: without one FreeSurfer writes outside the volume (status 139); by default the same error as with a template, status 1.
- **FS-2003**: mri_volsynth --pdf delta with --delta-crsf outside the volume: FreeSurfer writes the value at another voxel, or outside the volume's memory; by default an error, status 1.
- **FS-2004**: mri_volsynth --grid with a spacing of 0 never ends, with a negative one writes before the volume (status 139); larmorx ends with an error, status 1 (a spacing of 0 in both modes).
- **FS-2005**: a random field drawn from an F distribution, or as a ratio (mri_volsynth --pdf F, tr, Fr), rescaled after smoothing (--rescale) to the mean and standard deviation of another distribution (for F those of a t distribution, infinite at 2 numerator degrees of freedom; for a ratio those of its denominator); corrected: its own distribution's.
- **FS-2006**: Gaussian smoothing with the Fourier transform (mri_volsynth --fft): the kernel is not normalised (a standard deviation of 1.3 multiplies the image by about 19) and its width is taken in voxels, not in mm; corrected: normalised, in mm, as the smoothing without --fft.
- **FS-2007**: a Fourier transform of a volume whose sizes are different powers of 2 (mri_volsynth --fft on 16 x 32 x 32 voxels): FreeSurfer does not put it into a cube, as it does any other volume, and reads outside it (status 139, or a wrong image); larmorx puts it into a cube in both modes, noted.
- **FS-2008**: mri_volsynth --hsynth ends with status 0 when its mask does not read (it goes on without one) and when its output cannot be written; by default status 1.
- **FS-2009**: mri_volsynth without a template and without --dim (or with a size of 0) writes a volume without voxels, status 0; by default an error, status 1.
- **FS-2010**: mri_volsynth goes on after a step that failed (smoothing with --nogmnnorm, --offset with a volume of another size, --curv with a thickness file of another surface): the output lacks the step and the status is 0; by default an error, status 1.
- **FS-2011**: mri_volsynth --cp with a control point file that does not read writes a volume of zeros, status 0; by default an error, status 1.
- **FS-2012**: mri_volsynth --curv with a subjects folder, subject and hemisphere too long for its 1000-byte names: FreeSurfer writes past them and aborts (status 134); by default the whole names.
- **FS-2135**: a random field rescaled in place (mri_volsynth --rescale) on a template that records command lines: FreeSurfer copies the volume's header onto itself and reads the lines after freeing them (they come out empty, or as other memory); larmorx keeps them in both modes, noted.
- **FS-2517**: mri_volsynth --pdf tr and Fr with several frames: only the first frame is a ratio, the others are its numerator (the normal draws times the root of the degrees of freedom, or the first chi2 draws times the ratio of the degrees of freedom); corrected: every frame.
- **FS-2518**: mri_volsynth --hsynth with a norm and a mask that holds values between 0 and 0.5: such a voxel counts, but its standard deviation is taken for 0, so every frame's variance and the whole volume are no numbers; corrected: it lies outside the mask.
- **FS-2519**: mri_volsynth --cp with a control point outside the volume: FreeSurfer counts it in memory that is not the volume's (status 139, or a count at another voxel); corrected: it is left out.
- **FS-2520**: mri_volsynth --pdf sphere with a --sphere-center more than 46340 voxels away: FreeSurfer's squared distance is more than its 32 bits hold, and voxels far outside are in the sphere; corrected: the distance as it is.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
