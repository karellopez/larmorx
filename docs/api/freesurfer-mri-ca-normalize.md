<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_ca_normalize.toml: edit that. -->
# mri_ca_normalize (a head's intensities brought to an atlas's)

`lx.freesurfer.mri_ca_normalize` (command line `larmorx freesurfer mri_ca_normalize`) is FreeSurfer 8.2.0's `mri_ca_normalize`. Brings the intensities of a head to those of a labelled atlas, structure by structure.

Points that surely lie in one of the brain's larger structures are chosen through the atlas and its registration (`mri_em_register`), and the
slow variation of intensity between what they show and what the atlas expects is taken out, in three passes from the whole brain to small
regions.

recon-all runs it once a head: `norm.mgz`, its result, is what the structures are labelled on (`mri_ca_register`, `mri_ca_label`) and
what the white surface's program reads.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-ca-normalize.md).

It has **a clean room** too (`crates/larmorx-fs-atlas`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_ca_normalize.md`](../../specs/mri_ca_normalize.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-atlas/PROVENANCE.md); [the record](../validation/freesurfer-mri-ca-normalize-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its volumes are FreeSurfer's voxel for voxel: recon-all's step on the six recorded heads, and every option on small heads and on
real ones; by default it differs only where a defect below is corrected. The volumes are the same for any number of threads.
By default the logarithms, exponentials and powers are rounded correctly; the C library's are not always, so the last digit of a printed number can differ
from FreeSurfer's (GLIBC-07; `reproduce` gives FreeSurfer's). No run tells of it.

**Speed.** recon-all's step, whole program, first estimates on a busy machine: 5.2 s on one thread, 3.1 on four, 2.6 on eight.
FreeSurfer's takes 36 s in recon-all's log, whatever the number of threads. It holds about 520 MiB (FreeSurfer: 690).

## Python

`lx.freesurfer.mri_ca_normalize(image, atlas, transform, output=None, *, mask=None, dilate=None, keep_edits=None, t2mask=None, t2mask_regions=None, regions=None, prior=None, extra_norm=None, aseg=None, seg=None, longitudinal=None, manual_points=None, manual_points_only=None, sigma=None, read_control_points=None, control_points=False, samples=False, samples_transformed=False, lh=False, rh=False, nocerebellum=False, novar=False, renormalize=None, example=None, flash=None, tr=None, te=None, flip_angle=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

atlas = "average/RB_all_2020-01-02.gca"                                                            # in FreeSurfer's folder
r = lx.freesurfer.mri_ca_normalize("mri/nu.mgz", atlas, "mri/transforms/talairach.lta", "mri/norm.mgz",
                                   mask="mri/brainmask.mgz", control_points="mri/ctrl_pts.mgz")    # recon-all's call
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriCaNormalizeResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The normalized volume. |
| `control_points` | `Image` or `Path` or `None` | The points that were used. |
| `samples` | `Image` or `Path` or `None` | The points of the last pass, with their structures. |
| `samples_transformed` | `Image` or `Path` or `None` | The points of every pass, moved to the head. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_ca_normalize [options] <image> <atlas> <transform> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_ca_normalize` | Python | Meaning |
|---|---|---|
| `-mask` | `mask` | The brain: voxels where it is 0 become 0. |
| `-dilate`, `-dilate_mask` | `dilate` | Widens this mask by so many voxels first. |
| `-noedit` | `keep_edits` | What was taken out of the mask by hand (its voxels of 1) stays in the head (1), or not (0). |
| `-t2mask` | `t2mask` | A T2-weighted volume and a value: only voxels above it are used. |
| `-amask` | `t2mask_regions` | The same with the regions of the brain (`aparc+aseg.mgz`) first. |
| `-N` | `regions` | How many passes, and into how many parts along each axis a structure is cut in the last one (3). |
| `-prior` | `prior` | How sure the atlas must be of a point's structure (0.6). |
| `-extra_norm` | `extra_norm` | Lets the points' intensities lie further from the atlas's, by this part. |
| `-aseg` | `aseg` | Begins with the white matter of this segmentation; the number is printed alone. |
| `-seg` | `seg` | Uses the white matter of this segmentation instead of the atlas. |
| `-long` | `longitudinal` | Takes the points in the structures of this segmentation, of another time point. |
| `-F` | `manual_points` | Points of the white matter set by hand (`control.dat`), used beside the atlas's. |
| `-fonly` | `manual_points_only` | The same, alone. |
| `-sigma` | `sigma` | How smooth the variation of intensity is with such points (4). |
| `-R` | `read_control_points` | Reads the points from this volume. |
| `-C` | `control_points` | The points that were used. `True`: in memory. |
| `-fsamples` | `samples` | The points of the last pass, with their structures. `True`: in memory. |
| `-nsamples` | `samples_transformed` | The points of every pass, moved to the head. `True`: in memory. |
| `-lh` | `lh=True` | The left hemisphere alone. |
| `-rh` | `rh=True` | The right hemisphere alone. |
| `-nocerebellum` | `nocerebellum=True` | Leaves the cerebellum and the brain stem out. |
| `-novar` | `novar=True` | Every structure of the atlas gets the same spread of intensities. |
| `-renorm`, `-renormalize` | `renormalize` | Another file of the atlas's intensities. |
| `-example` | `example` | The atlas's intensities from an example: a head and its segmentation. |
| `-flash` | `flash` | The atlas's intensities from the tissues' physical properties, for the FLASH sequence. |
| `-tr` | `tr` | The image's repetition time (ms), in place of its header's. |
| `-te` | `te` | Its echo time (ms). |
| `-alpha` | `flip_angle` | Its flip angle (degrees). |
| `<image>` | `image` | The head (`nu.mgz`). |
| `<atlas>` | `atlas` | The atlas, a `.gca` of FreeSurfer's. |
| `<transform>` | `transform` | The registration of the head to it, `.lta` or `.m3z`. |
| `<output>` | `output` | The normalized volume. Without a name it comes back in memory. |
| `-P` | | Printed, and without an effect on anything. |
| `-W`, `-diag`, `-debug_voxel`, `-debug_node`, `-V` | | Files and lines for looking at its work while it runs. |
| `--help`, `--usage`, `--version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_ca_normalize`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-334**: the T2 mask (mri_em_register's, mri_ca_register's and mri_ca_normalize's -t2mask and -amask) with a T2 volume that is not of bytes reads its working mask's neighbours as bytes, one per voxel: in a volume of 32-bit reals half of each voxel's bytes are 0 whatever it holds, so nearly every bright voxel far from the brain counts as beside an erased one and is erased in the first of the five passes; larmorx tests the neighbours themselves by default (reproduce: the bytes), noted.
- **FS-338**: an opening in place (MRIopen, MRIopenN: the white matter mask of mri_ca_normalize -seg and -aseg, the T2 mask's dark voxels) dilates into the mask it began with, and a dilation writes only the box of its source: what the mask held outside the eroded voxels' box stays (a mask that the erosions empty is not opened at all, but dilated); corrected: the opening.
- **FS-592**: the gentle control-point search (MRInormGentlyFindControlPoints, mri_normalize -gentle, mri_ca_normalize) wraps its intensity thresholds below 0 or above 255 around modulo 256 (a high threshold of 260 becomes 4), so the search finds other control points or none.
- **FS-615**: the T2 mask of mri_em_register, mri_ca_register and mri_ca_normalize (MRImask_with_T2_and_aparc_aseg) given a T2 volume without an aparc+aseg (their option -T2MASK) crashes the program in its step that erases T2-bright voxels next to the dark exterior, the step that uses the aparc+aseg to stay out of the brain (as soon as one voxel lies outside the largest dark region).
- **FS-1411**: mri_ca_register's -TR, -TE and -alpha change the inputs' parameters after the program has kept the files' values for the FLASH model of a parameter or FLASH atlas, so the model uses the files' values; corrected: the given values (as mri_ca_normalize uses them).
- **FS-1461**: mri_ca_normalize moves a control point whose neighbourhood is not uniform to the first uniform neighbour it finds, but gives the point the neighbour's row offset as its slice offset, so the point lands on another voxel than the one found uniform (and the region's intensity peak is taken there); larmorx moves it to the neighbour found by default (reproduce: FreeSurfer's voxel), noted when they differ.
- **FS-1462**: mri_ca_normalize counts the control points' intensities in histograms sized by the volume's range of values, not by its largest value: an intensity at or above that size (a volume whose smallest value is above 0, or a point outside the volume) is counted past the histogram (memory the program does not own); larmorx's region histograms grow to hold it by default (reproduce: the count dropped), noted.
- **FS-1463**: mri_ca_normalize reads a histogram bin outside the histogram when a histogram of the control points' intensities has no peak (the bin before the first: memory the program does not own), and with several inputs leaves the region means of the later inputs as an earlier region set them (never set at first); larmorx uses 0 for both, in both modes, noted.
- **FS-1465**: mri_ca_normalize with an option missing its value at the end of the arguments reads the end of its arguments: a name prints as (null) before the usage message, a number crashes (status 139); larmorx gives a clear error by default.
- **FS-1466**: mri_ca_normalize's atlas normalization of a volume of odd extent pads its smoothed bias field (a voxel short in that direction) with 0 before the last smoothing, so the last plane is made 0 and its neighbours darkened; larmorx repeats the field's last plane by default (reproduce: 0), noted.
- **FS-1467**: mri_ca_normalize -long with an atlas that holds a label of 1000 or more writes past its tables of label means (memory the program does not own); larmorx's tables hold every label, in both modes, noted.
- **FS-1468**: mri_ca_normalize -long with -seg regularizes an atlas it has not read and crashes; larmorx skips the regularization (the segmentation's normalization uses no atlas) by default (reproduce: status 139).
- **FS-1469**: mri_ca_normalize -fsamples marks a control point rejected as an outlier at the voxel of another point of its region (the point of the same rank in the region's order rather than in the likelihood order); larmorx marks the outlier's own voxel by default (reproduce: FreeSurfer's), noted.
- **FS-1470**: mri_ca_normalize's message for a -t2mask or -amask T2 volume that cannot be read names -mask's volume ((null) without one); larmorx names the T2 volume by default (reproduce: FreeSurfer's message).
- **FS-1471**: mri_ca_normalize -renorm with a line after the first that does not hold a label and an intensity keeps the numbers of the line before; larmorx gives a clear error by default (reproduce: the previous numbers).
- **FS-1472**: mri_ca_normalize with an atlas of several inputs copies as many class means into each control point as the class has covariances, past the point's and the class's means (memory the program does not own); larmorx copies the means, in both modes, noted.
- **FS-1473**: mri_ca_normalize given an odd number of arguments after its options reads one input more than it has outputs for: it runs, writes the first outputs and crashes writing the last (a name past its arguments); larmorx stops at once with a clear error by default (reproduce: the run and the crash, status 139).
- **FS-1474**: mri_ca_normalize with an option missing two or more values at the end of the arguments reads the environment's strings past its arguments' end as the later values (what it prints and uses then depends on the environment); larmorx gives a clear error by default (reproduce: empty strings).
- **FS-1475**: mri_ca_normalize -seg or -aseg on a volume of odd extent reads its bias field (a voxel short in that direction after it is down- and upsampled) past its end; larmorx uses the field's nearest voxel by default (reproduce: the value read in the field's memory, 1000 past it), noted.
- **FS-1477**: mri_ca_normalize -renorm with a first line that does not hold a label and an intensity uses numbers never set (memory contents); larmorx gives a clear error by default (reproduce: 0 and 0).
- **FS-1476**: mri_ca_normalize -seg or -aseg on a volume of another type than bytes, shorts, unsigned shorts or floats prints 'unsupported input type' and crashes; larmorx stops with a clear error by default (reproduce: status 139).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
