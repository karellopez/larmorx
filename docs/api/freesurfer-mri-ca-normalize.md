<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_ca_normalize.toml: edit that. -->
# mri_ca_normalize (a head's brightness evened with an atlas)

`lx.freesurfer.mri_ca_normalize` (command line `larmorx freesurfer mri_ca_normalize`) is FreeSurfer 8.2.0's `mri_ca_normalize`. Evens the brightness of a head, so that its white matter is equally bright everywhere, by an atlas of the brain.

An atlas laid on the head by its transform says where white matter is almost certain. Where the head is even there, the
program takes control points: points whose brightness is known. A smooth field through them says how much too dark or too
bright each place is, and the head is divided by it; this is done three times, with more regions each time. recon-all runs it on
`nu.mgz` between `mri_em_register` and `mri_ca_register`, which gives `norm.mgz`.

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

**Speed.** recon-all's step, whole program, first estimates on a busy machine: 5.2 s on one thread, 3.1 on four, 2.6 on eight.
FreeSurfer's takes 36 s in recon-all's log, whatever the number of threads. It holds about 520 MiB (FreeSurfer: 690).

By default larmorx's logarithms, exponentials and powers are rounded correctly; the C library's are not always, so the last digit of
a printed number can differ from FreeSurfer's (GLIBC-07; `--upstream-defects reproduce` gives FreeSurfer's). No run tells of it.

## Python

`lx.freesurfer.mri_ca_normalize(image, atlas, transform, output=None, *, mask=None, keep_edited=None, dilate=None, t2mask=None, amask=None, passes=None, prior=None, extra_norm=None, control_points=False, read_control_points=None, points_file=None, points_file_only=None, sigma=None, aseg=None, seg=None, long=None, lh=False, rh=False, nocerebellum=False, novar=False, renorm=None, example=None, flash=None, tr=None, te=None, alpha=None, samples=False, used_samples=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_ca_normalize("mri/nu.mgz", "RB_all_2020-01-02.gca", "mri/transforms/talairach.lta", "norm.mgz",
                                   mask="mri/brainmask.mgz", control_points="ctrl_pts.mgz")   # recon-all's call
even = lx.freesurfer.mri_ca_normalize("mri/nu.mgz", "RB_all_2020-01-02.gca", "mri/transforms/talairach.lta").output   # in memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriCaNormalizeResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The evened head. |
| `control_points` | `Image` or `Path` or `None` | The control points of every pass: their labels, then the brightness they should have. |
| `samples` | `Image` or `Path` or `None` | Every point the atlas is sure of, by its label; beside it, two volumes for each structure say why a point was taken or left. |
| `used_samples` | `Image` or `Path` or `None` | The last pass's control points, by their labels. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_ca_normalize [options] <image> <atlas> <transform> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_ca_normalize` | Python | Meaning |
|---|---|---|
| `-mask` | `mask` | The brain: the head is 0 outside it. Its voxels of 1 are ones a person has taken out. |
| `-noedit` | `keep_edited` | 1: the mask's voxels of 1 stay part of it (0). |
| `-dilate`, `-dilate_mask` | `dilate` | Makes the mask wider by so many voxels (0). |
| `-t2mask` | `t2mask` | A T2-weighted image on the head's grid, and how bright fluid is in it: what it shows to lie outside the brain is left out. FreeSurfer crashes without a segmentation (`-amask`). |
| `-amask` | `amask` | The same with a segmentation of the brain (`aparc+aseg.mgz`), first. |
| `-n` | `passes` | How many times the head is evened; the k-th time each structure is cut in k regions on each axis (3). |
| `-prior` | `prior` | How sure the atlas must be of a structure where a control point lies (0.6). |
| `-extra_norm` | `extra_norm` | Widens the range of brightness a control point may have, 88 to 132, by this share (0). |
| `-c` | `control_points` | The control points of every pass: their labels, then the brightness they should have. `True`: in memory. |
| `-r` | `read_control_points` | Control points such a volume holds, in place of those the atlas finds. |
| `-f` | `points_file` | Control points a person has set (`control.dat`), besides the atlas's. |
| `-fonly` | `points_file_only` | Such points alone. |
| `-sigma` | `sigma` | How smooth the field is with points of a file, in voxels (4). |
| `-aseg` | `aseg` | A segmentation of the head: its white matter evens the head once before the atlas does; the number is only printed. |
| `-seg` | `seg` | The segmentation's white matter alone evens the head; the atlas and the transform are not read. |
| `-long` | `long` | The segmentation of the subject's template: the inner voxels of its white matter are the control points. |
| `-lh` | `lh=True` | The right hemisphere's structures are left out of the atlas. |
| `-rh` | `rh=True` | The left hemisphere's structures are left out. |
| `-nocerebellum` | `nocerebellum=True` | The cerebellum and the brain stem are left out. |
| `-novar` | `novar=True` | Every structure's brightness varies by the same amount (a variance of 25), whatever the atlas says. |
| `-renorm`, `-renormalize` | `renorm` | How bright some structures are in this kind of image: a list of labels and intensities. |
| `-example` | `example` | Another head of this kind of image and its segmentation, whose brightness the atlas takes. |
| `-flash` | `flash` | T1 and proton density of some structures: the atlas takes the brightness the head's sequence gives them. |
| `-tr` | `tr` | The head's repetition time in ms, instead of its file's. |
| `-te` | `te` | Its echo time in ms. |
| `-alpha` | `alpha` | Its flip angle in degrees. |
| `-fsamples` | `samples` | Every point the atlas is sure of, by its label; beside it, two volumes for each structure say why a point was taken or left. `True`: in memory. |
| `-nsamples` | `used_samples` | The last pass's control points, by their labels. `True`: in memory. |
| `<image>` | `image` | The head. |
| `<atlas>` | `atlas` | The atlas (`.gca`), for example recon-all's `RB_all_2020-01-02.gca`. |
| `<transform>` | `transform` | From the head's voxels to the atlas's: a linear transform (`.lta`) or a morph (`.m3z`). |
| `<output>` | `output` | The evened head. Without a name it comes back in memory. |
| `-w` | | The volumes of every pass, `norm1.mgz` to `norm3.mgz`, in the folder the program runs in. |
| `-debug_voxel`, `-debug_node`, `-diag`, `-v` | | For debugging. |
| `-p` | | Printed, and without an effect on anything. |
| `--help`, `--usage`, `-h`, `-u`, `-?`, `--version`, `--all-info` | | FreeSurfer's texts. |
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
