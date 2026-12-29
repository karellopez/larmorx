<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_relabel_hypointensities.toml: edit that. -->
# mri_relabel_hypointensities (dark spots of the white matter that were taken for cortex)

`lx.freesurfer.mri_relabel_hypointensities` (command line `larmorx freesurfer mri_relabel_hypointensities`) is FreeSurfer 8.2.0's `mri_relabel_hypointensities`. Gives voxels labelled as cortex that lie inside the white surface the label of dark white matter.

Lesions and dark white matter look like cortex in a T1-weighted image, but the white surface goes around them. Dark voxels that touch the cortex become cortex. recon-all runs it once a head, before the
segmentation is completed by the surfaces.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-relabel-hypointensities.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_relabel_hypointensities.md`](../../specs/mri_relabel_hypointensities.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-relabel-hypointensities-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The voxels of each hemisphere's cortex are tested on all threads. With FreeSurfer's behaviour asked for (`upstream_defects="reproduce"`) the segmentation is
FreeSurfer's on every recorded head, voxel for voxel. By default it is the same but for a cortex voxel more than 8 mm from every vertex of the
surface: FreeSurfer never changes one; larmorx asks whether it lies inside, and makes it dark white matter then (FS-1647: none or a few voxels on most
of the recorded heads, 240 on the one with a glioma).

**Speed**, a first estimate on a busy machine: a recorded head in 1.1 s on one thread and 0.6 s on four (FreeSurfer: 11 s).

## Python

`lx.freesurfer.mri_relabel_hypointensities(segmentation, surfaces, output=None, *, lh_only=False, rh_only=False, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_relabel_hypointensities("mri/aseg.presurf.mgz", "surf", "mri/aseg.presurf.hypos.mgz")      # recon-all's call
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriRelabelHypointensitiesResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The segmentation with these voxels as 77. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_relabel_hypointensities [options] <segmentation> <surfaces> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_relabel_hypointensities` | Python | Meaning |
|---|---|---|
| `-lh`, `-lh-only` | `lh_only=True` | The left hemisphere alone. |
| `-rh`, `-rh-only` | `rh_only=True` | The right hemisphere alone. |
| `<segmentation>` | `segmentation` | The segmentation. |
| `<surfaces>` | `surfaces` | The folder of the subject's surfaces, with `lh.white` and `rh.white`. |
| `<output>` | `output` | The segmentation with these voxels as 77. Without a name it comes back in memory. |
| `-debug_voxel` | | Printed, and without an effect on anything. |
| `--help`, `--version`, `-?`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_relabel_hypointensities`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1643**: mri_relabel_hypointensities without its output argument relabels the segmentation and then crashes (signal 11); larmorx ends with the usage and status 1 by default (reproduce: FreeSurfer's run, status 139).
- **FS-1644**: mri_relabel_hypointensities ends with status 0 when its output cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0).
- **FS-1645**: mri_relabel_hypointensities -debug_voxel without its three numbers at the end of the arguments reads a NULL argument and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1646**: mri_relabel_hypointensities with a surface's name of 1,024 bytes or more aborts (a checked buffer of 1,024 bytes); larmorx keeps the whole name by default (reproduce: the abort).
- **FS-1647**: mri_relabel_hypointensities means to make a hypointensity of a cortex voxel deep inside the white surface, without a vertex near it, and never does (its distance, negative inside, is asked to be above 1); larmorx does by default when the voxel is more than 1 mm inside (reproduce: left as cortex).
- **FS-2453**: recon-all with one hemisphere and then the other in a call (-hemi lh -autorecon-hemi rh): the surface steps run the last one, mri_ca_label, mri_em_register, seg2cc and mri_relabel_hypointensities get both flags (-lh -rh); corrected: the last one's alone.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
