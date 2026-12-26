<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_autodet_gwstats.toml: edit that. -->
# mris_autodet_gwstats (the intensities of white and gray matter around a surface)

`lx.freesurfer.mris_autodet_gwstats` (command line `larmorx freesurfer mris_autodet_gwstats`) is FreeSurfer 8.2.0's `mris_autodet_gwstats`. Finds the intensities that separate white matter, gray matter and what lies outside, from an image and a first surface.

From the most frequent intensities on both sides of the surface it makes the limits between which `mris_place_surface` looks for the borders. recon-all runs it once a
hemisphere, on `?h.orig.premesh`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-autodet-gwstats.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_autodet_gwstats.md`](../../specs/mris_autodet_gwstats.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-gwstats.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's file byte for byte and every line it prints: recon-all's calls on the recorded heads, and seeded
heads with seeded limits. By default it differs only where a defect below is corrected.

**Speed**, first estimates on a busy machine, one thread on both sides, recon-all's call on one adult head: 1.1 s (FreeSurfer 3.1 s). Memory: 171 MiB
(FreeSurfer 176 MiB).

## Python

`lx.freesurfer.mris_autodet_gwstats(image=None, output=None, *, wm=None, surf=None, surfs=None, lh_surf=None, rh_surf=None, min_border_white=None, max_border_white=None, min_gray_at_white_border=None, max_gray=None, max_gray_at_csf_border=None, min_gray_at_csf_border=None, max_csf=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_autodet_gwstats("mri/brain.finalsurfs.mgz", "surf/autodet.gw.stats.lh.dat", wm="mri/wm.mgz",
                                       surf="surf/lh.orig.premesh")                         # recon-all's call
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisAutodetGwstatsResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `str` or `Path` | The limits. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_autodet_gwstats [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_autodet_gwstats` | Python | Meaning |
|---|---|---|
| `--i` | `image` | The image (`brain.finalsurfs.mgz`). |
| `--o` | `output` | The limits. Without a name it comes back in memory. |
| `--wm` | `wm` | The segmentation of the white matter (`wm.mgz`). |
| `--surf` | `surf` | The surface; its name says the hemisphere. |
| `--surfs` | `surfs` | Both hemispheres' surfaces, for one set of limits. |
| `--lh-surf` | `lh_surf` | The left one alone. |
| `--rh-surf` | `rh_surf` | The right one alone. |
| `--min_border_white`, `-wlo` | `min_border_white` | Sets this limit: the darkest border of the white surface. |
| `--max_border_white` | `max_border_white` | Its brightest border. |
| `--min_gray_at_white_border` | `min_gray_at_white_border` | The darkest gray matter beside it. |
| `--max_gray`, `-ghi` | `max_gray` | The brightest gray matter. |
| `--max_gray_at_csf_border` | `max_gray_at_csf_border` | The brightest gray matter at the outer border. |
| `--min_gray_at_csf_border` | `min_gray_at_csf_border` | The darkest there. |
| `--max_csf` | `max_csf` | The brightest voxel outside the cortex. |
| `--s`, `--sd` | | The files by their names in a subject's folder: name them. |
| `--threads`, `--nthreads` | `n_threads` | |
| `--debug`, `--checkopts`, `--nocheckopts` | | What the program says or checks while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_autodet_gwstats`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1600**: the class modes of mris_autodet_gwstats (the intensities 1 mm inside and outside a surface counted in histograms of the volume's range, whose minimum is at most 10000) count a sample below that range (a volume whose voxels are all above 10000: its white matter, clipped to 110, samples far below the minimum) or a NaN sample in memory outside the histograms, and the result depends on that memory; larmorx leaves the sample out, in both modes, noted.
- **FS-1601**: mris_autodet_gwstats in a working folder of 2,000 bytes or more prints 'cd' followed by memory contents (a few bytes unrelated to the folder) instead of the folder's name; larmorx prints the whole name by default and nothing after 'cd' in reproduce, noted.
- **FS-1602**: mris_autodet_gwstats --s with a subject path of 2,000 bytes or more aborts (a checked buffer of 2,000 bytes); larmorx keeps the whole path by default (reproduce: the abort).
- **FS-1603**: mris_autodet_gwstats ends with status 0 and 'done' when its output file cannot be opened, having written nothing; larmorx ends with an error message and status 1 by default (reproduce: status 0).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
