<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_concatenate_lta.toml: edit that. -->
# mri_concatenate_lta (two linear transforms put together)

`lx.freesurfer.mri_concatenate_lta` (command line `larmorx freesurfer mri_concatenate_lta`) is FreeSurfer 8.2.0's `mri_concatenate_lta`. Makes one linear transform of two, one applied after the other, or inverts one.

The first maps volume 1 to volume 2, the second volume 2 to volume 3, and the result volume 1 to volume 3. `identity.nofile` as the second gives the first alone, inverted
with `invert1`. `recon-all -long` and `-base` make their transforms with it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-longitudinal.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-longitudinal.md`](../../specs/freesurfer-longitudinal.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-transforms.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its transforms are FreeSurfer's, byte for byte, of every kind of file.

## Python

`lx.freesurfer.mri_concatenate_lta(first, second, output=None, *, invert1=False, invert2=False, invertout=False, out_type=None, tal=None, subject=None, rmsdiff=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_concatenate_lta("tp1_to_base.lta", "identity.nofile", "base_to_tp1.lta", invert1=True)
r = lx.freesurfer.mri_concatenate_lta("tp1_to_base.lta", "base_to_tp2.lta")
r.output.matrix                                                         # from tp1's scanner coordinates to tp2's
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriConcatenateLtaResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `LinearTransform` or `Path` | The two in one; a name ending in `.xfm` gives MINC's form. |
| `rmsdiff` | `str` or `Path` or `None` | No transform: how far the two are apart in a ball of this radius, in mm (Jenkinson's formula). |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_concatenate_lta [options] <first> <second> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_concatenate_lta` | Python | Meaning |
|---|---|---|
| `-invert1` | `invert1=True` | The first one is inverted before. |
| `-invert2` | `invert2=True` | The second one is. |
| `-invertout` | `invertout=True` | The result is. |
| `-out_type` | `out_type` | What the output's matrix goes between: 0 voxels (it does), 1 scanner coordinates, 14 tkregister's. |
| `-tal` | `tal` | The volumes that a `talairach.xfm`, the second transform, goes between. |
| `-subject` | `subject` | The subject's name in the output. |
| `-rmsdiff` | `rmsdiff` | No transform: how far the two are apart in a ball of this radius, in mm (Jenkinson's formula). With a file's name as one value more it is written there, else it comes back in memory. |
| `<first>` | `first` | The transform applied first. |
| `<second>` | `second` | The one applied after it (`identity.nofile`: none). |
| `<output>` | `output` | The two in one; a name ending in `.xfm` gives MINC's form. Without a name it comes back in memory. |
| `-help` | | The usage. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_concatenate_lta`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2086**: mri_concatenate_lta of a transform file that cannot be read crashes (status 139) after the reader's message; larmorx says that the file cannot be read, status 1 (reproduce: status 139), noted.
- **FS-2087**: mri_concatenate_lta takes a morph (.m3z, .mgz, .nii) for a linear transform: memory contents or a crash; larmorx says that it is not a linear transform (reproduce: status 139), noted.
- **FS-2088**: mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2089**: mri_concatenate_lta -rmsdiff crashes (status 139) with identity.nofile as the second transform or a file that cannot be written; larmorx ends with a clear error, status 1 (reproduce: status 139), noted.
- **FS-2090**: an option of mri_concatenate_lta or mri_compile_edits without its value at the end of the arguments crashes the program (status 139); larmorx says what the option needs, status 1 (reproduce: status 139), noted.
- **FS-2202**: mri_add_new_tp adds the time point's name to the base's list before its last step: when mri_concatenate_lta fails, the next try is refused (already contained in base); corrected: the name last.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
