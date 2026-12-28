<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_fuse_segmentations.toml: edit that. -->
# mri_fuse_segmentations (one segmentation from those of all time points)

`lx.freesurfer.mri_fuse_segmentations` (command line `larmorx freesurfer mri_fuse_segmentations`) is FreeSurfer 8.2.0's `mri_fuse_segmentations`. Fuses the segmentations of a subject's time points into the first estimate of a longitudinal one.

At each voxel every time point votes for its label, the more the nearer its intensity is to the input's (Sabuncu et al., MICCAI 2009). `recon-all -long` starts the segmentation of
a time point from it (`aseg.fused.mgz`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-longitudinal.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-longitudinal.md`](../../specs/freesurfer-longitudinal.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-volumes.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its volumes are FreeSurfer's, byte for byte, on any number of threads; by default it differs only where a defect below is corrected (cortical labels in a volume of bytes).

## Python

`lx.freesurfer.mri_fuse_segmentations(aseg, nocc, norm, input, output=None, *, trx=(), sigma=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_fuse_segmentations(
    aseg=["tp1/mri/aseg.mgz", "tp2/mri/aseg.mgz"], nocc=["tp1/mri/aseg.auto_noCCseg.mgz", "tp2/mri/aseg.auto_noCCseg.mgz"],
    norm=["tp1/mri/norm.mgz", "tp2/mri/norm.mgz"], trx=["tp1_to_base.lta", "tp2_to_base.lta"],
    input="tp1.long.base/mri/norm.mgz", output="aseg.fused.mgz")
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriFuseSegmentationsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The segmentation. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_fuse_segmentations [options] <input> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_fuse_segmentations` | Python | Meaning |
|---|---|---|
| `--aseg`, `-a` | `aseg` | Each time point's segmentation. As many as wanted. |
| `--nocc`, `-c` | `nocc` | Each time point's segmentation without the corpus callosum. As many as wanted. |
| `--norm`, `-n` | `norm` | Each time point's intensities. As many as wanted. |
| `--trx`, `-t` | `trx` | Each time point's transform to the input (`identity.nofile`: none); left out where all are in one space. As many as wanted. |
| `--sigma`, `-s` | `sigma` | How far an intensity may be from the input's: the width of a normal curve (3). |
| `<input>` | `input` | The intensities of the time point the result is for, or the base's. |
| `<output>` | `output` | The segmentation. Without a name it comes back in memory. |
| `--debug`, `-d` | | A voxel to report on, with which FreeSurfer's program does nothing. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_fuse_segmentations`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2088**: mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2093**: mri_fuse_segmentations of time points whose volumes have another size than the input (no transform given) takes other voxels, or memory outside the volume; larmorx ends with a clear error, status 1 (reproduce: FreeSurfer's voxels where they are inside the volume), noted.
- **FS-2094**: mri_fuse_segmentations of labels below 0 or above 5307 (the cortical labels of aparc.a2009s+aseg among them) writes past its table (memory corruption); larmorx ends with a clear error in both modes, noted.
- **FS-2095**: mri_fuse_segmentations writes its labels in the input volume's type: with bytes (recon-all's norm.mgz) a label above 255 becomes 255, a part of the corpus callosum, and then white matter; larmorx writes integers there by default (reproduce: bytes), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
