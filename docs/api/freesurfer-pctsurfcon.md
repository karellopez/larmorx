<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/pctsurfcon.toml: edit that. -->
# pctsurfcon (the contrast between white and gray matter along the cortex)

`lx.freesurfer.pctsurfcon` (command line `larmorx freesurfer pctsurfcon`) is FreeSurfer 8.2.0's `pctsurfcon`. Measures at each vertex how much brighter the white matter is than the gray matter above it, in percent.

A script of FreeSurfer's, which recon-all runs once a hemisphere: the image is read 1 mm inside the white surface and at 30 % of the cortex's thickness outside it. A poor contrast points
at a poor image, or a surface in the wrong place.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-pctsurfcon.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/pctsurfcon.md`](../../specs/pctsurfcon.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-pctsurfcon-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The script is a function here: no shell and no other program is started. The map is FreeSurfer's in every value on the recorded heads of both streams, and so is every line of the
table but those that describe the run.

**Speed**: a hemisphere of a recorded head in 0.3 s on one thread and 0.2 s on four or eight (FreeSurfer: 1.3 to 1.6 s on the same quiet machine).

## Python

`lx.freesurfer.pctsurfcon(subject, *, lh_only=False, rh_only=False, volume_name=None, image=None, reg=None, name=None, gm_proj_frac=None, gm_proj_abs=None, wm_proj_abs=None, no_mask=False, pial=False, neg=None, nearest=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.pctsurfcon("sub-01", lh_only=True, subjects_dir="derivatives/freesurfer")          # recon-all's call
lx.freesurfer.read_stats(r.lh_table).columns["Mean"]
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `PctsurfconResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `lh_map` | `np.ndarray` or `Path` or `None` | The left hemisphere's map. |
| `rh_map` | `np.ndarray` or `Path` or `None` | The right hemisphere's. |
| `lh_table` | `StatsTable` or `Path` or `None` | The left hemisphere's regions. |
| `rh_table` | `StatsTable` or `Path` or `None` | The right hemisphere's. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`pctsurfcon [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `pctsurfcon` | Python | Meaning |
|---|---|---|
| `--s` | `subject` | The subject's name in the folder of the subjects. |
| `--lh-only`, `--no-rh` | `lh_only=True` | The left hemisphere alone. |
| `--rh-only`, `--no-lh` | `rh_only=True` | The right hemisphere alone. |
| `--fsvol` | `volume_name` | The image, by its name in the subject's `mri` (`rawavg`). |
| `--mov` | `image` | Another image instead. |
| `--reg` | `reg` | The registration from that image to the subject, a file; without it its scanner coordinates count. |
| `--b` | `name` | The files' name (`w-g.pct`). |
| `--gm-proj-frac` | `gm_proj_frac` | Where the gray matter is read: at this part of the cortex's thickness (0.3). |
| `--gm-proj-abs` | `gm_proj_abs` | Or so many mm outside the white surface. |
| `--wm-proj-abs` | `wm_proj_abs` | Where the white matter is read: so many mm inside it (1). |
| `--no-mask` | `no_mask=True` | Also where there is no cortex. |
| `--pial` | `pial=True` | Around the outer surface instead of the white one. |
| `--neg`; `--pos` | `neg=True`; `False` | Gray matter less white matter. |
| `--nearest` | `nearest=True` | Reads the nearest voxel, instead of between voxels. |
| `--mgh`, `--mgz`, `--nii.gz` | | The maps' format (`.mgh` here). |
| `--trilin`, `--trilinear` | | What it does without `nearest`. |
| `--tmp`, `--tmpdir`, `--nocleanup`, `--nolog`, `--debug` | | For looking at its work. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `pctsurfcon`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).
- **FS-1852**: mri_segstats --annot writes the regions' colours into a new file tmp.XXXXXX.ctab of the temporary folder and leaves it there, one for every call (recon-all's pctsurfcon makes two); larmorx removes it at its end by default (rule A), not noted, as no result changes; reproduce: it stays.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
