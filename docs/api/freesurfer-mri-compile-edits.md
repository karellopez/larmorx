<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_compile_edits.toml: edit that. -->
# mri_compile_edits (one volume of every edit made by hand)

`lx.freesurfer.mri_compile_edits` (command line `larmorx freesurfer mri_compile_edits`) is FreeSurfer 8.2.0's `mri_compile_edits`. Puts every edit made by hand to a subject's volumes into one volume, a number for each kind of edit.

It looks at `brain.mgz`, `wm.mgz` and `brain.finalsurfs.mgz` for voxels switched off (1) and on (255), and at `brainmask.mgz` and `aseg.mgz` for those that differ from
the automatic ones. The colour table it writes beside them says what each number means. `recon-all -show-edits` runs it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-longitudinal.md).

It has **a clean room** too (`crates/larmorx-fs-volumes`, Apache-2.0), in `pip install larmorx`, written from
[`specs/freesurfer-longitudinal.md`](../../specs/freesurfer-longitudinal.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md); [the record](../validation/freesurfer-small-volumes.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its volume and its table are FreeSurfer's, byte for byte.

## Python

`lx.freesurfer.mri_compile_edits(subject, output=None, *, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_compile_edits("sub-01", "edits.mgz", subjects_dir="derivatives/freesurfer")
print(r.log)                                                            # how many edits each volume has
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriCompileEditsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` or `None` | Each voxel's kind of edit: 1 and 2 in the white matter (off, on), 3 and 4 in the brain, 5 in its mask, 6 and 7 for the final surfaces, 8 in the segmentation. |
| `table` | `str` or `Path` or `None` | The colour table of the kinds. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_compile_edits [options] <subject> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_compile_edits` | Python | Meaning |
|---|---|---|
| `<subject>` | `subject` | The subject. |
| `<output>` | `output` | Each voxel's kind of edit: 1 and 2 in the white matter (off, on), 3 and 4 in the brain, 5 in its mask, 6 and 7 for the final surfaces, 8 in the segmentation. Without a name it comes back in memory. |
| `-sdir` | `subjects_dir` | |
| `-u` | | The usage. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_compile_edits`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2088**: mri_concatenate_lta (a .xfm output), mri_map_cpdat, mri_fuse_segmentations, mri_compile_edits and mri_diff end as if an output had been written that could not be (status 0, or a crash for some of their text files); larmorx ends with status 1 (reproduce: FreeSurfer's end), noted.
- **FS-2090**: an option of mri_concatenate_lta or mri_compile_edits without its value at the end of the arguments crashes the program (status 139); larmorx says what the option needs, status 1 (reproduce: status 139), noted.
- **FS-2091**: names longer than the room for them: mri_compile_edits cuts a file name at 1,023 bytes and goes on with it, mri_map_cpdat -slf writes past its 2,000 bytes (memory corruption); larmorx keeps the name whole (reproduce: the cut one in mri_compile_edits), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
