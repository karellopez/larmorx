# mri_normalize (a head whose white matter lies around 110 everywhere)

`lx.freesurfer.mri_normalize` (command line `larmorx freesurfer mri_normalize`) is FreeSurfer 8.2.0's `mri_normalize`. A
scanner sees one tissue brighter in some places than in others. The program looks for voxels that are surely white
matter, spreads the intensities they have over the head, smooths them, and divides the head by them, so that white
matter is 110 everywhere. recon-all runs it twice: on `nu.mgz`, which gives `T1.mgz`, and on `norm.mgz` with the
subcortical labels, which gives `brain.mgz`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a clean room** (`crates/larmorx-fs-volumes`, Apache-2.0) in `pip install larmorx`, written from
[`specs/mri_normalize.md`](../../specs/mri_normalize.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-volumes/PROVENANCE.md)). `implementation="clean-room"` runs it. `"replica"` runs
FreeSurfer's exact replica, the program of a package of its own, `larmorx-freesurfer` (built from `crates-freesurfer/`
until its first release), and `"auto"` (the default) takes the replica where that program is found. Without it
`"replica"` raises `larmorx.ReplicaNotFoundError` in Python and ends the command with exit status 127.

With `upstream_defects="reproduce"` it gives FreeSurfer's exit status, output, messages and files on every case compared
([the record](../validation/freesurfer-normalize.md)). By default it differs only where a defect below is corrected.

**A second image** (`-surface`): recon-all's `-T2pial` and `-FLAIRpial`, and fMRIPrep where a subject has a T2-weighted image,
call it a third time: the control points of a T2-weighted or FLAIR image are the voxels inside the white-matter surfaces. The
recorded call on a child's T2-weighted image gives FreeSurfer's voxels, every one, in 2.4 seconds instead of 40 of the
processor's time, with half of the memory (a first estimate on a busy machine).

**Speed.** recon-all's two calls take some 3 seconds each on one thread, FreeSurfer's a minute or more. The field of the
control points is made only where the head is not 0, its layers go through the head together, a few at a time, so that
they stay in the processor's cache, and the searches look at 64 voxels at once. It uses several threads
(`n_threads`, `OMP_NUM_THREADS`), with one answer for any number of them. **Formats.** `.mgz`, `.mgh` and NIfTI files,
ANALYZE pairs, COR folders, bshort and bfloat slices.

## Python

`lx.freesurfer.mri_normalize(image, output=None, *, scan=None, segmentation=None, mask=None, control_points=None, only_control_points=False, one_dimensional=True, max_gradient=None, passes=2, above=None, below=None, sigma=None, gentle=False, prune=False, implementation="auto", rounding="auto", upstream_defects="fix", n_threads=1)`

```python
import larmorx as lx

# recon-all's two calls
t1 = lx.freesurfer.mri_normalize("mri/nu.mgz", "T1.mgz", scan="mprage", max_gradient=1)
brain = lx.freesurfer.mri_normalize(
    "mri/norm.mgz", "brain.mgz", scan="mprage", segmentation="mri/aseg.presurf.mgz", mask="mri/brainmask.mgz"
)
```

Volumes are files or images in memory. It returns the head as an `Image` of bytes.

## Options

`mri_normalize [options] <input volume> <output volume>`

| `mri_normalize` | Python | Meaning |
|---|---|---|
| `-mprage`, `-mgh_mprage`; `-washu_mprage` | `scan="mprage"`, `"washu-mprage"` | control points up to 15, or 22, below 110 (without them 10) |
| `-aseg <v>`, `-segmentation <v>` | `segmentation` | the first division from the middle of the labels' white matter (2 and 41) |
| `-mask <v>` | `mask` | the voxels where it is 0 become 0 first |
| `-atlas <atlas> <transform> <n>` | | control points only where an atlas (`.gca`) has brain, or within `n` voxels of it |
| `-f <file>`; `-fonly <file>`, `-file_only`, `-fileonly` | `control_points`; `only_control_points=True` | control points that a person set, with those found or alone |
| `-label <file>`; `-lonly <file>`, `-label_only`, `-labelonly` | | the same from a label |
| `-no-gentle-cp`, `-gentle-cp` | | whether a first division uses a person's points alone |
| `-no1d` | `one_dimensional=False` | without the first step on slabs from top to bottom |
| `-g <n>` | `max_gradient` | the largest change of the white matter's peak from slab to slab (1) |
| `-snr`, `-nosnr` | | the first division from voxels of high signal and little noise, with `-no1d` |
| `-n <n>` | `passes` | the passes after it (2) |
| `-a <n>`, `-b <n>` | `above`, `below` | how far control points may lie above (25) and below (10) 110 |
| `-sigma <n>` | `sigma` | the field's Gaussian in voxels (8) |
| `-gentle` | `gentle=True` | passes that look for fewer, surer points |
| `-p <n>` (`-prune`) | `prune=True` | points like grey matter near the fluid are taken out |
| `-monkey` | | `-no1d -n 1` |
| `-grad <n>` | | no control points where the intensities change by `n` or more; writes `m.mgz` and `nc.mgz` |
| `-w <points> <field>`, `-c <points>` | | write the control points and the field |
| `-r <points> <field>`; `-l <points> <field>` | | apply an earlier run's; those of a longitudinal stream |
| `-renorm <v>`, with `-erode <n>` | | the field of the voxels that are 110 in another volume |
| `-conform`, `-noconform` | | conform the input first |
| `-surface <surface> <transform>` | | control points inside a surface of the white matter; once for each hemisphere |
| `-T1`, `-T2`, `-PD`; `-min_dist <mm>`, `-nonmax_suppress <n>` | | with `-surface`: the image's kind; how deep below the surface a control point lies; how an edge's middle is kept |
| `-mask_sigma <n>`, `-mask_orig <v>` | | with `-surface`: the width of the mask's smoothing; the head the mask is made from |
| `-interior <surface> <surface>` | | the voxels inside two surfaces are control points, with everything else as without them |
| `-seed <n>`, `-noskull`, `-checknorm`, `-v` | | read; they change nothing |
| `-d <c> <r> <s>` | | tells of a voxel in every pass |
| `--help`, `--usage`, `-u`, `-?`; `--version`, `--all-info` | | FreeSurfer's texts |
| `LARMORX_UPSTREAM_DEFECTS`, `--upstream-defects` | `upstream_defects` | `fix` (default) or `reproduce` |
| `LARMORX_IMPLEMENTATION`, `--implementation` | `implementation` | `auto`, `replica` or `clean-room` |
| `LARMORX_ROUNDING`, `--rounding` | `rounding` | the replica's alone: `auto` (default), `exact` or `original` ([architecture](../architecture.md)) |

`FS_THRESH_CTRL` (control points in dark voxels), `RAN` (noise), `NO_AVERAGE305` and `WRITE_CONTROL_POINTS` work as in
FreeSurfer.

## Defects of FreeSurfer's `mri_normalize`

- **FS-1016**: an option without its last number crashes it. An error, exit status 1, in both modes.
- **FS-1017**: a step that gives no volume crashes it. An error, exit status 1, in both modes.
- **FS-1746**: with `-surface`, the files that `-r` names to be read are written over with the run's own control points and
  field. They stay as they are.
- **FS-1014**: a segmentation without white matter: the threshold is memory contents (0 in practice). 0 in both modes.
- **FS-597, FS-600**: some of the intensities it prints come from memory outside its histogram. 0.
- **FS-598, FS-599**: a head in which hardly any voxel can be white matter: a search that never ends, or one that gives
  up on the pass that found enough. An error, and that pass.
- **FS-590, FS-592**: the starting peak past the peaks found, a gentle search's limits beyond a byte: see the
  [list](upstream-defects.md).
