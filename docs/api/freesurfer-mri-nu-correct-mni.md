<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_nu_correct.mni.toml: edit that. -->
# mri_nu_correct.mni (a head without its slow variation of intensity)

`lx.freesurfer.mri_nu_correct_mni` (command line `larmorx freesurfer mri_nu_correct.mni`) is FreeSurfer 8.2.0's `mri_nu_correct.mni`. Takes the slow variation of intensity out of a head, with ANTs' N4, and keeps its mean.

A script of FreeSurfer's around `AntsN4BiasFieldCorrectionFs`, `mri_binarize`, `mri_concat`, `fscalc` and
`mri_make_uchar`, which run here in one process. recon-all runs it on `orig.mgz`, which gives `orig_nu.mgz` for the
Talairach step, and with that step's transform (`uchar`), which gives `nu.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-nu-correct.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_nu_correct.mni.md`](../../specs/mri_nu_correct.mni.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-mri-nu-correct-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files, its log and both its streams are FreeSurfer's byte for byte with `reproduce`: recon-all's two calls on the recorded heads, and every option on small
volumes. By default the logarithms and exponentials of ANTs' N4 are rounded correctly: about 100 of a head's 16.8 million voxels differ by 1 (a few by 2 before
the volume is made one of bytes). The volume is the same for any number of threads. Without `--ants-n4` it runs MNI's own `nu_correct`, which FreeSurfer
8.2.0 does not bring.

**Speed.** recon-all's call that gives `nu.mgz`, whole program, first estimates on a busy machine: 4.2 s on one thread, 2.4 on four, 2.0 on eight; FreeSurfer
takes 159 s on one thread beside the same load. It holds about 320 MiB (FreeSurfer: 600).

## Python

`lx.freesurfer.mri_nu_correct_mni(image, output=None, *, ants_n4=None, mask=None, mask_dilate=None, uchar=None, ants_no_char=False, ants_n4_replace_zeros=None, rescale=None, float=None, cm=False, repetitions=None, proto_iters=None, stop=None, distance=None, fwhm=None, shrink=None, lambda_=None, log=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

nu = lx.freesurfer.mri_nu_correct_mni("mri/orig.mgz", "nu.mgz", uchar="mri/transforms/talairach.xfm", repetitions=2, ants_n4=True)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriNuCorrectMniResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The corrected head. The script's log is written beside it. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_nu_correct.mni [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_nu_correct.mni` | Python | Meaning |
|---|---|---|
| `--i` | `image` | The head. |
| `--o` | `output` | The corrected head. The script's log is written beside it. Without a name it comes back in memory. |
| `--ants-n4`; `--no-ants-n4` | `ants_n4=True`; `False` | ANTs' N4, as recon-all calls it. Without it the script asks for MNI's `nu_correct`, a program of its own that FreeSurfer does not bring any more. |
| `--mask` | `mask` | A mask: the variation is measured where it is not 0. |
| `--mask-dilate` | `mask_dilate` | Grows the mask by so many voxels first. |
| `--uchar` | `uchar` | The transform to Talairach space (`talairach.xfm`): the result as bytes, white matter near 110, from the voxels near the brain's centre. |
| `--ants-no-char` | `ants_no_char=True` | N4's result is not made of bytes. |
| `--ants-n4-replace-zeros`; `--no-ants-n4-replace-zeros` | `ants_n4_replace_zeros=True`; `False` | Zeros of the head become small random numbers for N4 (they do not). |
| `--rescale`; `--no-rescale` | `rescale=True`; `False` | Gives the result the head's mean intensity (it does). |
| `--float`; `--no-float` | `float=True`; `False` | Computes with 32-bit numbers (it does). |
| `--cm` | `cm=True` | Keeps the head's smallest voxel size where the steps put it on recon-all's grid. |
| `--n` | `repetitions` | The repetitions of MNI's program (1). |
| `--proto-iters` | `proto_iters` | The iterations of MNI's program. |
| `--stop` | `stop` | The threshold at which MNI's program stops. |
| `--distance` | `distance` | The distance between the points of its spline, in mm. |
| `--fwhm` | `fwhm` | The width of its deconvolution. |
| `--shrink` | `shrink` | How much smaller it makes the head. |
| `--lambda` | `lambda_` | The smoothness of its spline. |
| `--log` | `log` | The log's name (`mri_nu_correct.mni.log` beside the output). |
| `--ants-n3`, `--no-ants-n3` | | Asks for a program of ANTs' that FreeSurfer does not bring. |
| `--ants4-threads-nondetermistic` | `n_threads` | |
| `--no-uchar`, `--nouchar` | `uchar=None` | |
| `--tmp`, `--tmpdir`, `--cleanup`, `--no-cleanup` | | The temporary folder, which is the call's own. |
| `--debug` | | The shell's trace, which larmorx's script does not have. |
| `-h`, `-u`, `-usage`, `--usage`, `-help`, `--help`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_nu_correct.mni`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1343**: mri_nu_correct.mni stops ('ERROR: OS is missing bc (binary calculator) utility', status 1) when the system has no bc on its PATH, a calculator larmorx does not need (it computes the rescale's ratio itself, as bc prints it); corrected: the script goes on.
- **FS-1344**: mri_nu_correct.mni prints its version and stops (status 1, nothing done) when any argument holds the text --version, such as a file name sub-01--version.mgz; corrected: only the argument --version does.
- **FS-1828**: recon-all -long -normalization gives mri_normalize the expert options meant for mri_nu_correct.mni, and not its own; corrected: its own.
- **FS-2085**: recon-all -long -normalization writes the output of mri_nu_correct.mni into mri/orig_nu.log and then the run's times over it: the log of the correction is lost; -dontrun empties the file; corrected: the program's lines, then the times, and nothing written with -dontrun.
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-2233**: mri_nu_correct.mni --mask with N4 (--ants-n4, recon-all's way) always ends with status 1: its script names the mask in a way AntsN4BiasFieldCorrectionFs does not know; larmorx gives it the mask by default (reproduce: FreeSurfer's end), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
