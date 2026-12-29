<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_fwhm.toml: edit that. -->
# mri_fwhm (how smooth a series of volumes is, and a volume smoothed)

`lx.freesurfer.mri_fwhm` (command line `larmorx freesurfer mri_fwhm`) is FreeSurfer 8.2.0's `mri_fwhm`. Measures how smooth a series of volumes is, or smooths a volume by a Gaussian or to a wanted smoothness.

The smoothness is the width at half its height of the Gaussian that would give noise the likeness between neighbours that is found in the images over time, along each
axis. Give one of the reports (`dat`, `summary`, ...) for a measurement, or `output` with `fwhm` or `to_fwhm` for a smoothed volume.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-fwhm.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_fwhm.md`](../../specs/mri_fwhm.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-fwhm.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's: on small series of every type and on two functional series of fMRIPrep's runs, measured with every map and report, smoothed within their masks and smoothed to a
width, and on two heads' anatomical volumes smoothed and filtered, every one is the same, bit for bit; by default it differs only where a defect below is corrected. The files are the same for
any number of threads.

**How.** FreeSurfer makes a copy of the series for each step. Here the volume that was read stays as it is: the trend is found once as a few weights a voxel, and some frames at a time are taken out of
it, freed of the trend, smoothed inside the box around the mask and measured. A voxel's products with its six neighbours are three sums and not six, as each pair is one.

**Speed.** First estimates on a busy machine, both programs on one thread, larmorx on four too, for a functional series of 240 volumes of 64 x 64 x 34 voxels: smoothed to a width of 8 mm
(`to_fwhm`, eleven trials) 126 s for FreeSurfer's program, 2.4 and 1.2 s here; smoothed by 6 mm 11.3 s against 0.7 and 0.3; measured 1.6 s against 0.5 and 0.2; a median over 3 voxels 31 s against 1.4
and 0.8; a motion blur 26 s against 2.4 and 1.0. A series of 280 volumes of 160 x 160 x 96 voxels smoothed by 6 mm: 662 s against 31 and 17. An anatomical volume's median over 5 voxels: 65 s against 5.8
and 2.5. It holds one copy of the series
where FreeSurfer holds two to four (145 and 538 MiB for the first call, 2.7 and 8.0 GiB for the largest series measured), for the median too.

**Which mask.** Smoothing within a mask divides by the smoothed mask, and FreeSurfer smooths the mask by the voxel size that the mask's own file says. A mask that was saved with another voxel size than
the series, a common slip, then gives wrong values everywhere (FS-2492); here the series' own size is taken. An old result has it when `mri_info --res` shows another voxel size for the mask than for the series;
a volume of ones smoothed with the same mask and width then comes out as other numbers than 1 inside the mask (0.96 to 2.29 for a functional image's brain mask that says 1 mm).

## Python

`lx.freesurfer.mri_fwhm(image, *, output=False, smooth_only=False, fwhm=None, gstd=None, fwhmc=None, fwhmr=None, fwhms=None, fwhmf=None, to_fwhm=None, to_gstd=None, to_fwhm_tol=None, to_fwhm_nmax=None, to_fwhm_file=False, g2=None, g2c=None, g2r=None, g2s=None, median=None, mb_rad=None, mb_tan=None, mask=None, mask_thresh=None, auto_mask=None, mask_inv=False, nerode=None, out_mask=False, detrend=None, regressors=None, sqr=False, inorm=False, save_detrended=False, save_unmasked=False, summary=False, dat=False, fwhmdat=False, fwhmvolmn=False, fwhmvol=False, ar1=False, ar1red=False, ar_n=None, ar2=False, sum_of_squares=False, synth=None, synth_frames=None, seed=None, tr=None, nframesmin=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_fwhm("bold.nii.gz", mask="brain.nii.gz", detrend=2, dat=True)
float(r.dat)                                                                              # mm
r = lx.freesurfer.mri_fwhm("bold.nii.gz", smooth_only=True, fwhm=6, output=True)
r.output.data
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriFwhmResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` or `None` | The smoothed volumes. |
| `to_fwhm_file` | `str` or `Path` or `None` | What was tried. |
| `out_mask` | `Image` or `Path` or `None` | The mask that was used. |
| `summary` | `str` or `Path` or `None` | The whole report. |
| `dat` | `str` or `Path` or `None` | The width (mm). |
| `fwhmdat` | `str` or `Path` or `None` | The three axes' widths. |
| `fwhmvolmn` | `str` or `Path` or `None` | The means of the map of the widths. |
| `fwhmvol` | `Image` or `Path` or `None` | The width at each voxel, a frame for each axis. |
| `ar1` | `Image` or `Path` or `None` | The likeness of each voxel to its six neighbours. |
| `ar1red` | `Image` or `Path` or `None` | Its mean along each axis. |
| `ar_n` | `Image` or `Path` or `None` | The likeness at 0 to so many voxels' distance. |
| `sum_of_squares` | `str` or `Path` or `None` | The sum of the squares of all voxels, and nothing else. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_fwhm [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_fwhm` | Python | Meaning |
|---|---|---|
| `--i` | `image` | The volumes, a frame for each time. |
| `--o` | `output` | The smoothed volumes. `True`: in memory. |
| `--smooth-only`, `--so` | `smooth_only=True` | Smooths and measures nothing. |
| `--fwhm` | `fwhm` | Smooths by a Gaussian of this width (mm). |
| `--gstd` | `gstd` | The same by its standard deviation (mm). |
| `--fwhmc` | `fwhmc` | Smooths along the first axis alone, by this width. |
| `--fwhmr` | `fwhmr` | Along the second one. |
| `--fwhms` | `fwhms` | Along the third one. |
| `--fwhmf` | `fwhmf` | Smooths over the frames, by this width in units of the repetition time. |
| `--to-fwhm` | `to_fwhm` | Smooths until the volumes are this smooth (mm). |
| `--to-gstd` | `to_gstd` | The same by the standard deviation. |
| `--to-fwhm-tol` | `to_fwhm_tol` | How close to it (0.5 mm). |
| `--to-fwhm-nmax` | `to_fwhm_nmax` | After how many tries at most (20). |
| `--to-fwhm-file` | `to_fwhm_file` | What was tried. `True`: in memory. |
| `--g2` | `g2` | Smooths by two Gaussians: how much the first one counts, and the second one's width. |
| `--g2c` | `g2c` | The same along the first axis alone. |
| `--g2r` | `g2r` | Along the second one. |
| `--g2s` | `g2s` | Along the third one. |
| `--median` | `median` | The middle value of so many voxels along each axis, instead. |
| `--mb-rad` | `mb_rad` | Blurs along the radius, as a head's nodding does: how much, and how it grows with the distance. |
| `--mb-tan` | `mb_tan` | The same across the radius. |
| `--mask` | `mask` | Measures inside this mask. |
| `--mask-thresh` | `mask_thresh` | Its voxels above this count (0.5). |
| `--auto-mask` | `auto_mask` | Makes the mask: where the mean image lies above this part of its own mean. |
| `--mask-inv` | `mask_inv=True` | The mask's other side. |
| `--nerode` | `nerode` | Makes the mask smaller by so many voxels. |
| `--out-mask` | `out_mask` | The mask that was used. `True`: in memory. |
| `--detrend` | `detrend` | Takes the mean (0), a straight line (1) or a curve (2) out of each voxel's course. |
| `--X` | `regressors` | Takes these courses out instead, a matrix in MATLAB's old format. |
| `--sqr` | `sqr=True` | Squares the volumes first. |
| `--inorm` | `inorm=True` | Brings the mask's voxels to a mean of 0 and a deviation of 1, when smoothing. |
| `--save-detrended` | `save_detrended=True` | The volumes that are written lack the trend too. |
| `--save-unmasked` | `save_unmasked=True` | They are smoothed without the mask. |
| `--sum` | `summary` | The whole report. `True`: in memory. |
| `--dat` | `dat` | The width (mm). `True`: in memory. |
| `--fwhmdat` | `fwhmdat` | The three axes' widths. `True`: in memory. |
| `--fwhmvolmn` | `fwhmvolmn` | The means of the map of the widths. `True`: in memory. |
| `--fwhmvol` | `fwhmvol` | The width at each voxel, a frame for each axis. `True`: in memory. |
| `--ar1` | `ar1` | The likeness of each voxel to its six neighbours. `True`: in memory. |
| `--ar1red` | `ar1red` | Its mean along each axis. `True`: in memory. |
| `--arN` | `ar_n` | The likeness at 0 to so many voxels' distance. With a file's name as one value more it is written there, else it comes back in memory. |
| `--ar2` | `ar2=True` | Prints the likeness at two voxels' distance. |
| `--sum2` | `sum_of_squares` | The sum of the squares of all voxels, and nothing else. `True`: in memory. |
| `--synth`; `--nosynth` | `synth=True`; `False` | Noise on the volumes' grid instead of the volumes. |
| `--synth-frames` | `synth_frames` | So many frames of it. |
| `--seed` | `seed` | Its seed. |
| `--tr` | `tr` | The repetition time (ms), in place of the header's. |
| `--nframesmin` | `nframesmin` | Fewer frames than this are refused (10). |
| `--threads`, `--nthreads` | `n_threads` | |
| `--ispm`, `--in_nspmzeropad` | | The input as SPM's Analyze files: convert them first. |
| `--soap` | | A program of its own: use the command line. |
| `--debug`, `--checkopts`, `--nocheckopts` | | What the program says or checks while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_fwhm`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2074**: mri_fwhm --synth draws the same noise whatever --seed says: the seed is printed and never used; larmorx draws from the seed given by default (reproduce: FreeSurfer's one sequence, which larmorx also takes without --seed), noted.
- **FS-2075**: mri_fwhm --mb-rad and --mb-tan blur nothing unless --smooth-only is given: the blur's centre and step are set only there; larmorx blurs by default (reproduce: FreeSurfer's, the volume as it was, or with its voxels moved within a slice where they are not square; --mb-tan loses the first column of the first row), noted.
- **FS-2076**: a median filter of an even width (mri_fwhm --median) takes a window one voxel wider and writes past its list of values; larmorx asks for an odd width by default (reproduce: the median of the values its list holds), noted.
- **FS-2077**: mri_fwhm --smooth-only without --o smooths and then crashes; larmorx says that --o is missing by default, status 1 (reproduce: status 139), noted.
- **FS-2078**: mri_fwhm ends with status 0 when a volume it was asked for could not be written, and crashes when the file of --fwhmdat or --fwhmvolmn does not open; larmorx ends with status 1 by default (reproduce: FreeSurfer's end), noted.
- **FS-2079**: mri_fwhm --inorm does nothing unless --smooth-only is given with a smoothing, and --smooth-only without a smoothing measures the smoothness as if it were not given; kept in both modes, noted.
- **FS-2230**: mri_fwhm --soap with a volume it cannot read goes on without it and crashes; larmorx ends after the reader's message by default, status 1 (reproduce: status 139), noted.
- **FS-2231**: mri_fwhm --median of a series that is not of floats takes, for the last slices of a frame, the first slices of the next frame into its window (after the last frame, memory outside the volume); larmorx repeats the frame's last slice, as for every other face, by default (reproduce: FreeSurfer's window; after the last frame the last slice), noted.
- **FS-2232**: mri_fwhm --ar2 of a volume of one frame has no variance, goes on without it and crashes; larmorx ends after the message by default, status 1 (reproduce: status 139), noted.
- **FS-2379**: mri_fwhm's motion blurs (--mb-rad, --mb-tan) take a voxel's angle in voxels and its distance in millimetres, so that where a slice's voxels are not square the samples lie beside the voxel, and --mb-tan's lie half a step beside where their weights say; larmorx takes both in millimetres, around the voxel, by default (reproduce: FreeSurfer's samples), noted.
- **FS-2490**: mri_fwhm --mask with a mask of several frames counts the voxels of all of them as the search region and works with the first frame, so that the region and the count of resels are several times too large; larmorx counts the first frame's by default (reproduce: FreeSurfer's count), noted.
- **FS-2491**: mri_fwhm's motion blurs make a voxel 0 where the blur's width (--mb-rad's or --mb-tan's first number and its growth with the distance) falls below 0; larmorx leaves the voxel as it is by default, as for a width of 0 (reproduce: 0), noted.
- **FS-2492**: mri_fwhm smooths within a mask by dividing by the smoothed mask, and smooths the mask by the voxel size that the mask's own file says: where it is another than the input's, every smoothed value is wrong; larmorx takes the input's by default (reproduce: the mask's own), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
