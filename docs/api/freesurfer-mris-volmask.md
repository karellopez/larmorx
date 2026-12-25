<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_volmask.toml: edit that. -->
# mris_volmask (the cortical ribbon as a volume)

`lx.freesurfer.mris_volmask` (command line `larmorx freesurfer mris_volmask`) is FreeSurfer 8.2.0's `mris_volmask`. Labels every voxel of a head by where its centre lies between the surfaces: in the white matter, in the cortex, or outside.

A voxel inside a hemisphere's white surface is white matter, one between the white and the pial surface cortex. recon-all writes
`mri/ribbon.mgz` with it, and each hemisphere's ribbon alone; what measures the cortex in volumes starts there.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-volmask.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_volmask.md`](../../specs/mris_volmask.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-volmask.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's: every voxel of recon-all's calls on the recorded heads, of the distances to the last bit, and of every option; by default it
differs only where a defect below is corrected. The files are the same for any number of threads.

**Speed.** FreeSurfer measures every voxel's distance to the surfaces and asks a tree of boxes for every crossing along a line, for some 45,000 voxels a
surface. Here each face marks the voxels beside it, the others fall into groups with one answer each, and all lines go through one point, so the faces are
sorted once by the direction they are seen in and a line meets some ten of them. A head of 688,000 faces in 16.7 million voxels, a first estimate on a busy
machine, whole program: 1.0 s on one thread, 0.45 on four, 0.4 on eight (FreeSurfer: 126 s, 192 and 261 there). It holds 0.2 GB (FreeSurfer: 1.9).

## Python

`lx.freesurfer.mris_volmask(subject, *, surf_white=None, surf_pial=None, aseg_name=None, out_root=None, label_background=None, label_left_white=None, label_left_ribbon=None, label_right_white=None, label_right_ribbon=None, save_ribbon=False, save_distance=False, cap_distance=None, lh_only=False, rh_only=False, parallel=False, edit_aseg=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_volmask("sub-01", aseg_name="aseg.presurf", save_ribbon=True, label_left_white=2, label_left_ribbon=3,
                               label_right_white=41, label_right_ribbon=42, subjects_dir="derivatives/freesurfer")   # recon-all's call
lx.load(r.ribbon).data
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisVolmaskResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `ribbon` | `Path` or `None` | The mask, in the subject's folder; `None` with `edit_aseg`. |
| `left_ribbon` | `Path` or `None` | The left hemisphere's ribbon, with `save_ribbon`. |
| `right_ribbon` | `Path` or `None` | The right one's. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_volmask [options] <subject>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_volmask` | Python | Meaning |
|---|---|---|
| `--surf_white` | `surf_white` | The inner surfaces' name after `lh.` and `rh.` (`white`). |
| `--surf_pial` | `surf_pial` | The outer surfaces' (`pial`). |
| `--aseg_name` | `aseg_name` | The volume of the subject's `mri` folder that gives the grid of voxels, without `.mgz` (`aseg`). |
| `--out_root` | `out_root` | The outputs' name (`ribbon`). |
| `--label_background` | `label_background` | The label outside both hemispheres (0). |
| `--label_left_white` | `label_left_white` | The left white matter's (20). |
| `--label_left_ribbon` | `label_left_ribbon` | The left cortex's (10). |
| `--label_right_white` | `label_right_white` | The right white matter's (120). |
| `--label_right_ribbon` | `label_right_ribbon` | The right cortex's (110). |
| `--save_ribbon` | `save_ribbon=True` | Also writes each hemisphere's ribbon: 1 in it, 0 elsewhere. |
| `--save_distance` | `save_distance=True` | Also writes each voxel's distance to each surface, in voxels, above 0 inside: `lh.dwhite.ribbon.mgz` and so on. |
| `--cap_distance` | `cap_distance` | The largest distance measured (3): a voxel farther away gets it. |
| `--lh-only` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only` | `rh_only=True` | The right hemisphere alone. |
| `--parallel` | `parallel=True` | Says that the surfaces are measured at once; `n_threads` gives the threads, with or without it. |
| `--edit_aseg` | `edit_aseg=True` | Writes no mask, but the segmentation with its cortex set from the surfaces: `aseg.ribbon.mgz`. |
| `<subject>` | `subject` | The subject: the name of its folder. |
| `--sd` | `subjects_dir` | |
| `--verbose` | | What the program says of itself while it runs. |
| `--help`, `--usage`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_volmask`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-604**: the surface library's cached conversion from a surface's tkregister RAS to a volume's voxels (MRISsurfaceRASToVoxelCached and the maps MRISfillInterior uses; the ribbon and shell volumes, mris_volmask, mris_place_surface, mri_surf2volseg) keeps the matrix it made for an earlier call while the new volume's header compares equal: a second surface whose volume geometry differs, a volume of another extent whose header was copied from the first (its centre voxel elsewhere) or one differing by less than 1.2e-7 in a header value gets the earlier matrix, so its points land in other voxels.
- **FS-606**: the surface shell and interior volumes (MRISshell, MRISfillInterior; mris_volmask's ribbon, mris_place_surface, mri_surf2volseg) draw nothing for a face whose first two corners are at one point (the face is a segment, or a point when all three coincide); its edges are drawn by the neighbouring faces of a closed surface.
- **FS-608**: the interior of a surface (MRISfillInterior; mris_place_surface, mri_surf2volseg, mris_volmask's callers) in a given volume that the surface does not cross (no voxel of its shell inside the volume) ends the program with the misleading messages 'volume size must be greater than 0 in every dimension' and 'could not allocate memory for -999996 slices'.
- **FS-1698**: mris_volmask --rh-only: FreeSurfer makes no mask for the right hemisphere and crashes when it writes the result; larmorx makes and writes it by default, noted; reproduce: the crash's status, 139.
- **FS-1699**: mris_volmask with --lh-only and --rh-only: FreeSurfer goes on with the right hemisphere only, or with --edit_aseg writes the segmentation unchanged; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's choice.
- **FS-1900**: mris_volmask --label_background with a label above 0: FreeSurfer writes the mask, then takes the background at the first voxel for an error (status 1); larmorx ends with status 0 by default when the first voxel holds the background's label, noted; reproduce: the error.
- **FS-1901**: mris_volmask: an output that cannot be written: FreeSurfer goes on and ends with status 0; larmorx ends with an error by default, noted; reproduce: status 0.
- **FS-1902**: mris_volmask: a label that is not a whole number from 0 to 255: FreeSurfer writes the number modulo 256 (0 for a text); larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's label.
- **FS-1903**: mris_volmask --cap_distance with a number not above 0, or none: FreeSurfer writes a mask without the surfaces; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's mask.
- **FS-1904**: mris_volmask: an option without its value: FreeSurfer crashes (a number) or prints a library's message about a string made from nothing (a text); larmorx says which option needs a value by default, noted; reproduce: the crash's status, 139, or the message.
- **FS-1905**: mris_volmask: a surface or a volume that cannot be read: FreeSurfer's own message about it is lost and 'std::exception' printed; larmorx prints the message by default, noted; reproduce: 'std::exception'.
- **FS-1906**: mris_volmask: an output whose name has 256 bytes or more: FreeSurfer's buffer ends the run (status 134); larmorx writes the file by default, noted; reproduce: the abort's status.
- **FS-1907**: mris_volmask without a subject: FreeSurfer goes on and looks for files without a name; larmorx says that no subject is given by default, noted; reproduce: FreeSurfer's messages.
- **FS-1908**: mris_volmask: a voxel for which the surface's first face gives no crossing (a face almost without area): FreeSurfer leaves it at distance 0, outside; larmorx aims at the next face by default, noted; reproduce: distance 0.
- **FS-1909**: mris_volmask: whether the diagnostic output of --verbose is printed when the option is not given depends on what FreeSurfer's memory held; larmorx prints none in both modes.
- **FS-1910**: mris_volmask: the message about faces without area names one of the face's vertices twice; larmorx names the three by default, noted; reproduce: FreeSurfer's message.
- **FS-2430**: mris_volmask --cap_distance with a number of 2^31 or more (or inf): no voxel gets a distance and the masks are empty, with status 0; larmorx measures the distances by default, noted; reproduce: the empty masks.
- **FS-2431**: mris_volmask on a small surface (some thousand faces or fewer) with a face without area: FreeSurfer mostly ends with an error about a face (status 1), sometimes not, by how its boxes fall; larmorx labels the voxels, in both modes, noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
