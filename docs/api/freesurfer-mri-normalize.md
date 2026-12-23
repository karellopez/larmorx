<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_normalize.toml: edit that. -->
# mri_normalize (brings a head's white matter to an intensity of 110 everywhere)

`lx.freesurfer.mri_normalize` (command line `larmorx freesurfer mri_normalize`) is FreeSurfer 8.2.0's `mri_normalize`. Brings a head's white matter to an intensity of 110 everywhere.

Voxels of white matter are found (control points), the bias between them and 110 is spread over the volume and
smoothed, and the volume is multiplied by it. recon-all runs it twice in its classic stream: on `nu.mgz`, which gives
`T1.mgz`, and with the subcortical labels and the brain mask on `norm.mgz`, which gives `brain.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own. Without that package the function raises
`larmorx.ReplicaNotFoundError` and the command ends with status 127; both say how to install it. A clean room is to be written from
[`specs/mri_normalize.md`](../../specs/mri_normalize.md). How the replica was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-normalize.md).

## Python

`lx.freesurfer.mri_normalize(image, output=None, *, mprage=False, washu_mprage=False, t1=False, t2=False, aseg=None, mask=None, noskull=False, max_gradient=None, passes=None, above=None, below=None, prune=None, no1d=False, sigma=None, gentle=False, gentle_cp=None, snr=None, conform=None, nonmax_suppress=None, min_dist=None, erode=None, surfaces=(), interior=None, atlas=None, renorm=None, checknorm=None, mask_orig=None, mask_sigma=None, grad=None, control_file=None, fonly=None, label=None, lonly=None, read=None, longitudinal=None, write=None, control_points=False, monkey=False, seed=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

t1 = lx.freesurfer.mri_normalize("mri/nu.mgz", "T1.mgz", max_gradient=1, seed=1234, mprage=True)       # recon-all's first call
brain = lx.freesurfer.mri_normalize("mri/norm.mgz", seed=1234, mprage=True, aseg="mri/aseg.presurf.mgz",
                                    mask="mri/brainmask.mgz").output                                   # its second, in memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. To follow FreeSurfer's own chain of files to
the last bit, give files: an image in memory does not hold everything that a file's header does.

It returns a `MriNormalizeResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The volume of 110, of bytes. |
| `control_points` | `Image` or `Path` or `None` | The control points, as a volume. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_normalize [options] <image> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_normalize` | Python | Meaning |
|---|---|---|
| `-mprage`, `-mgh_mprage` | `mprage=True` | The scan is an MP-RAGE like MGH's: gray matter is dark, so points up to 15 below 110 are taken. |
| `-washu_mprage` | `washu_mprage=True` | The scan is an MP-RAGE like Washington University's: points up to 22 below 110 are taken. |
| `-T1` | `t1=True` | The scan has T1 contrast. |
| `-T2`, `-PD` | `t2=True` | The scan has T2 or proton-density contrast. |
| `-aseg`, `-segmentation` | `aseg` | The subcortical labels, which say where white matter is; no slice-wise step is run then. |
| `-mask` | `mask` | Voxels where this volume is 0 are left out. |
| `-noskull` | `noskull=True` | The head has no skull any more. |
| `-g` | `max_gradient` | The slice-wise step's largest change of intensity from slice to slice (1). |
| `-n` | `passes` | The passes over the volume (2). |
| `-a` | `above` | How far above 110 a control point's intensity may be (25). |
| `-b` | `below` | How far below 110 a control point's intensity may be (10). |
| `-p` | `prune` | Points far from the others in intensity are taken away again (1), or not (0). |
| `-no1d` | `no1d=True` | No slice-wise step first. |
| `-sigma` | `sigma` | The width of the smoothing of the bias, in voxels (8). |
| `-gentle` | `gentle=True` | Gentler passes over the volume. |
| `-gentle-cp`; `-no-gentle-cp` | `gentle_cp=True`; `False` | The gentle pass takes the control points of a file into account (it does). |
| `-snr`; `-nosnr` | `snr=True`; `False` | Each control point weighs by the signal to noise around it (it does not). |
| `-conform`; `-noconform` | `conform=True`; `False` | The volume first put on recon-all's grid, 256³ voxels of 1 mm (it is not). |
| `-nonmax_suppress` | `nonmax_suppress` | Of neighbouring control points only the one farthest from the boundary stays (1), or all (0). |
| `-min_dist` | `min_dist` | With surfaces: how far from the boundary a control point must be, in mm (2.5). |
| `-erode` | `erode` | With surfaces: how many voxels their inside is shrunk by (0). |
| `-surface` | `surfaces` | A surface of the white matter and the transform from it to the volume (`"identity.nofile"`: none is needed); the control points are the voxels inside it. At most ten. As many as wanted. |
| `-interior` | `interior` | The white surfaces of the two hemispheres: what is inside them becomes a control point. |
| `-atlas` | `atlas` | A labelled atlas (`.gca`), the transform to it, and how far from its brain a point may be, in voxels. |
| `-renorm` | `renorm` | The control points are the voxels that are 110 in this volume. |
| `-checknorm` | `checknorm` | A volume and a range: points out of the range in it are no control points. |
| `-mask_orig` | `mask_orig` | A volume and a threshold: points below it in that volume are no control points. |
| `-mask_sigma` | `mask_sigma` | Points where the volume, smoothed by the first number (mm), is below the second are no control points. |
| `-grad` | `grad` | Points where the gradient is above this are no control points. |
| `-f` | `control_file` | Control points a person placed (`control.dat`), beside those found. |
| `-fonly`, `-file_only`, `-fileonly` | `fonly` | A person's control points alone; no slice-wise step. |
| `-label` | `label` | The vertices of this label as control points, beside those found. |
| `-lonly`, `-label_only`, `-labelonly` | `lonly` | The vertices of this label alone; no slice-wise step. |
| `-r` | `read` | The control points and the bias of an earlier run, read instead of found. |
| `-l` | `longitudinal` | The same for the longitudinal stream; no slice-wise step. |
| `-w` | `write` | Two volumes to write, the control points and the bias. |
| `-C` | `control_points` | The control points, as a volume. `True`: in memory. |
| `-monkey` | `monkey=True` | No slice-wise step, one pass: give the control points with `control_file`. |
| `-seed` | `seed` | The seed of the random numbers (recon-all's is 1234); without it the clock's, as FreeSurfer's. |
| `<image>` | `image` | The head; the volume of `orig.mgz` without its slow variation of intensity in recon-all. |
| `<output>` | `output` | The volume of 110, of bytes. Without a name it comes back in memory. |
| `-d`, `-v` | | A voxel to report on while the program runs. |
| `--help`, `--usage`, `-u`, `-h`, `-?` | | FreeSurfer's help. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto` or `replica`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_normalize`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-584**: the float soap bubble (MRIsoapBubble of a float volume, mri_normalize's bias field) runs its passes on several threads that update the largest change without synchronisation, so the pass after which it stops can change from run to run.
- **FS-590**: the one-dimensional normalisation's peak check (MRInormCheckPeaks) chooses its starting peak among the windows above the Talairach origin even when fewer peaks were found: it then reads entries that are not peaks (in mri_normalize, memory never written) and can drop good peaks.
- **FS-592**: the gentle control-point search (MRInormGentlyFindControlPoints, mri_normalize -gentle, mri_ca_normalize) wraps its intensity thresholds below 0 or above 255 around modulo 256 (a high threshold of 260 becomes 4), so the search finds other control points or none.
- **FS-597**: the tissue intensities of the three-dimensional normalisation (MRInormFindControlPoints, MRI3dNormalize: mri_normalize's white matter, grey matter and CSF levels) are read from a smoothed histogram bin outside the histogram when a peak or valley is not found (a white matter peak without voxels near the labelled one, a grey matter valley or peak searched below the first bin): the levels, the thresholds made from them and the printed values are memory contents; a search started below the 32-bit integer range crashes.
- **FS-600**: the one-dimensional normalisation (MRInormalize, mri_normalize without an aseg) checks its peaks against entries of its peak arrays past the peaks found, which it never wrote (memory contents): it can keep or drop peaks, or find none, by what the memory holds.
- **FS-601**: the high-signal control-point search of mri_normalize's -snr normalisation (MRInormFindHighSignalLowStdControlPoints, MRInormalizeHighSignalLowStd) prints, when fewer than two regions pass its signal-to-noise threshold, the missing region's voxel count and centroid from memory outside its table in the message 'using segments ...' (memory contents); with no region at all FreeSurfer also writes into that memory and restores it.
- **FS-1014**: mri_normalize's removal of white-matter outliers (with -aseg, and with -L's longitudinal control points) reads the white-matter intensity peak from memory outside its histogram when the control volume holds no control point: the threshold is memory contents (0 with the C library's usual heap).
- **FS-1015**: mri_normalize -T2 with -surface walks from each control point along the distance map's gradient in steps of half a voxel's size: an input volume whose voxel size is 0 or not a number never ends that walk when it meets no edge.
- **FS-1016**: mri_normalize given an option with fewer arguments than it takes (the option last on the command line) crashes when the missing argument is a number or a file it opens (-sigma, -seed, -atlas, -label, ...), and for an option of two or three arguments given none takes the missing ones after the first from the process's environment (printed, or read as numbers).
- **FS-1017**: mri_normalize crashes when a step it relies on gives no volume: -conform's conforming or a resampling of -aseg's or -renorm's volume that fails, -mask_orig's volume that cannot be read, -no1d with -surface_interior after a one-dimensional normalisation that failed, or -r and -l without their volume names.
- **FS-939**: moving a surface through a GCA morph (mri_normalize -surface with a morph): a vertex outside the morph's grid, or next to a node of invalid position, silently gets the position of the last vertex the morph moved.
- **FS-1825**: recon-all -fix-vsinus gives mri_vsinus_seg the expert options of the program recon-all ran before it (mri_mcadura_seg's or mri_normalize's), besides its own; corrected: its own only.
- **FS-1828**: recon-all -long -normalization gives mri_normalize the expert options meant for mri_nu_correct.mni, and not its own; corrected: its own.
- **FS-1829**: recon-all's error file names another command than the one that failed: mri_watershed for the mri_em_register before it (-skullstrip), the command before for bbregister, mri_convert, mri_normalize and mri_mask on a second image (-T2pial, -FLAIRpial); corrected: the command that failed.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
