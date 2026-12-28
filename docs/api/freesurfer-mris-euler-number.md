<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_euler_number.toml: edit that. -->
# mris_euler_number (the holes of a surface counted)

`lx.freesurfer.mris_euler_number` (command line `larmorx freesurfer mris_euler_number`) is FreeSurfer 8.2.0's `mris_euler_number`. Counts the vertices, edges and triangles of a surface, and from them its holes.

A sphere has two more vertices and triangles than edges; each hole or handle takes two away. recon-all runs it on the corrected surface, for its log.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-euler-number.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_euler_number.md`](../../specs/mris_euler_number.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-first-surface.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's files and every printed line. By default the same but for what cannot be opened or written
(FS-1517, FS-1518) and an option without its value (FS-1516), which are errors told clearly, and long names (FS-1519).

**Speed**, first estimates on a busy machine, one thread: a surface of 80,036 vertices 0.02 s (FreeSurfer 0.7 s).

## Python

`lx.freesurfer.mris_euler_number(surface, *, holes_file=False, patch=False, threshold=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_euler_number("surf/lh.orig.nofix", holes_file=True)
r.log                                     # euler # = v-e+f = 2g-2: 137006 - 411178 + 274096 = -76 --> 39 holes ...
int(r.holes_file)                         # 39
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisEulerNumberResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `holes_file` | `str` or `Path` or `None` | The number of holes. |
| `edited` | `Path` or `None` | With `patch`: the surface without these links, a patch beside the surface's file. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_euler_number [options] <surface>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_euler_number` | Python | Meaning |
|---|---|---|
| `-O` | `holes_file` | The number of holes. `True`: in memory. |
| `-P` | `patch=True` | Cuts the links between vertices that are too steep first, and counts the borders of what is left. |
| `-T` | `threshold` | How steep: the height of a link over the surface, by the square of its length along it (2). |
| `<surface>` | `surface` | The surface. |
| `--help`, `--usage`, `--version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_euler_number`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1516**: mris_euler_number -t without its threshold (the last argument) crashes (status 139); larmorx gives a clear error by default (status 1; reproduce: the crash).
- **FS-1517**: mris_euler_number -o with a file that cannot be opened for writing crashes (status 139) after its counts, which a pipe then loses; larmorx gives a clear error by default (status 1, the counts kept; reproduce: the crash).
- **FS-1518**: mris_euler_number -p ends with status 0 when the patch cannot be written: larmorx ends with status 1 after the same messages by default (reproduce: 0).
- **FS-1519**: mris_euler_number -p with a surface name of 1,019 bytes or more aborts (status 134) before the patch, its name too long for a 1,024-byte buffer; larmorx takes the name whole by default (reproduce: the abort).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
