<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_extract_main_component.toml: edit that. -->
# mris_extract_main_component (the largest connected part of a surface)

`lx.freesurfer.mris_extract_main_component` (command line `larmorx freesurfer mris_extract_main_component`) is FreeSurfer 8.2.0's `mris_extract_main_component`. Keeps the largest connected part of a surface and drops the others.

recon-all runs it on the first surface of each hemisphere (`?h.orig.nofix`), in place.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-extract-main-component.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_extract_main_component.md`](../../specs/mris_extract_main_component.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-first-surface.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's files and every printed line. By default the same but for a surface of more than 32,767
parts (FS-1397: FreeSurfer's marks are 16-bit numbers, so that it may keep a part that is not the largest) and a file that cannot be written, which
is an error (FS-1396).

**Speed**, first estimates on a busy machine, one thread: a surface of 80,036 vertices 0.08 s (FreeSurfer 1.6 s).

## Python

`lx.freesurfer.mris_extract_main_component(surface, output=None, *, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_extract_main_component("surf/lh.orig.nofix", "surf/lh.orig.nofix")      # recon-all's call, in place
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisExtractMainComponentResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | Its largest part. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_extract_main_component [options] <surface> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_extract_main_component` | Python | Meaning |
|---|---|---|
| `<surface>` | `surface` | The surface. |
| `<output>` | `output` | Its largest part. Without a name it comes back in memory. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_extract_main_component`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1396**: mris_extract_main_component ends with status 0 (after its last message, done) when its output surface cannot be written: larmorx ends with status 1 after the writer's messages by default (reproduce: 0).
- **FS-1397**: mris_extract_main_component numbers a surface's connected components in 16-bit vertex marks: from the 32,768th component on the numbers do not fit, so no further vertex joins a component (each later vertex is printed as a component of its own with nothing counted, X=0 at (-nan, -nan, -nan)), and from the 65,537th the numbers wrap onto earlier ones, whose vertices may then be kept with the main component; larmorx numbers them in full by default (reproduce: FreeSurfer's), noted when a surface has more than 32,767 components.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
