<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_cor2label.toml: edit that. -->
# mri_cor2label (a label from the voxels or vertices of a mask)

`lx.freesurfer.mri_cor2label` (command line `larmorx freesurfer mri_cor2label`) is FreeSurfer 8.2.0's `mri_cor2label`. Makes a label from the voxels of a volume, or the vertices of an overlay, that have a value.

Name the surface with `surface` when the values are one a vertex. recon-all runs it inside `label-cortex`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-cor2label.md).

It has **a clean room** too (`crates/larmorx-fs-scripts`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_cor2label.md`](../../specs/mri_cor2label.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-scripts/PROVENANCE.md); [the record](../validation/freesurfer-cor2label-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

The label, the overlay and every line are FreeSurfer's, byte for byte. A surface is measured only where its patches are asked for (`remove_holes_islands`).

**Speed**, a first estimate on a busy machine: the label of a recorded hemisphere's thickness in 0.02 s of the processor's time (FreeSurfer: 1.2 s in all).

`--surf-path` takes its one value wherever it stands (FS-1955), also after `--surf`, whose subject FreeSurfer then loses (FS-2515), and needs no SUBJECTS_DIR (FS-2516); an input that cannot be
read and a result that cannot be written are errors (FS-1958, FS-1960).

## Python

`lx.freesurfer.mri_cor2label(values, output=None, *, id=None, thresh=None, stat=False, surface=None, opt=None, remove_holes_islands=False, dilate=None, erode=None, ring=None, volume=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_cor2label("mri/aseg.mgz", id=17)                                    # the left hippocampus
r.output.positions
r = lx.freesurfer.mri_cor2label("lh.activation.mgz", thresh=3, surface="surf/lh.white", remove_holes_islands=True)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriCor2labelResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Label` or `Path` | The label. |
| `volume` | `str` or `Path` or `None` | The number of points and their volume (cubic mm). |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_cor2label [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_cor2label` | Python | Meaning |
|---|---|---|
| `--i`, `--c` | `values` | The values: a volume, or a file of one a vertex. |
| `--l` | `output` | The label. Without a name it comes back in memory. |
| `--id` | `id` | The value looked for. |
| `--thresh` | `thresh` | Every value from this one up instead. |
| `--stat` | `stat=True` | Every value but 0, which the label's points keep. |
| `--surf-path` | `surface` | The surface the values belong to. |
| `--opt` | `opt` | Looks for the threshold itself, in such steps, at which the voxels above it sum up in the volume to the first number. |
| `--remove-holes-islands` | `remove_holes_islands=True` | Keeps the largest patch alone and closes its holes, on a surface. |
| `--dilate` | `dilate` | Makes the label larger by so many rings of neighbours, on a surface. |
| `--erode` | `erode` | Makes it smaller. |
| `--ring` | `ring` | Keeps the ring of so many neighbours around it alone. |
| `--v` | `volume` | The number of points and their volume (cubic mm). `True`: in memory. |
| `--sd`, `--surf` | | The surface by its name in a subject's folder: `surface` names the file. |
| `--m` | | The label as an overlay: `mri_binarize` makes one. |
| `--verbose`, `--synthlabel` | | What the program says, and an option without an effect. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_cor2label`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-850**: removing a label's overlap with another (LabelRemoveOverlap, mri_label2label and mri_cor2label --ring): points without a surface vertex match each other, so every such point is removed when the other label has one (kept: the programs that call it pass surface labels, whose points all have vertices).
- **FS-1955**: mri_cor2label --surf-path goes on by as many arguments as the option before it took: right only after an option of one value; after --stat its surface is an unknown option, after --m or --surf the next argument is lost, as the first option it is read for ever; larmorx goes on after its value by default (reproduce: as FreeSurfer; the endless case ends with status 1).
- **FS-1956**: mri_cor2label --surf without its hemisphere at the end of the arguments looks for a surface without a name, and --surf-path without its value crashes (signal 11); larmorx ends with the option's message and status 255 by default (reproduce: FreeSurfer's end).
- **FS-1957**: mri_cor2label --ring and --m without a surface are ignored, where --dilate, --erode and --remove-holes-islands are refused; larmorx refuses them too, status 1, by default (reproduce: ignored).
- **FS-1958**: mri_cor2label crashes (signal 11) when its input cannot be read, after the reader's message; larmorx ends with status 1 by default (reproduce: status 139).
- **FS-1959**: mri_cor2label --opt with a step that is not above 0 never ends, and with a map smaller than the input reads outside its memory; larmorx ends with a message and status 1 (the step in both modes; reproduce: 0 outside the map).
- **FS-1960**: mri_cor2label ends with status 0 when its label or its binary overlay (--m) cannot be written, after the writer's messages; larmorx finishes and ends with status 1 by default (reproduce: status 0).
- **FS-1961**: mri_cor2label with a surface's name of 2,000 bytes or more aborts (a checked buffer); larmorx keeps the whole name by default (reproduce: the abort).
- **FS-2515**: mri_cor2label --surf-path after --surf: the subject's name is lost and the surface's file is not looked at: it reads <SUBJECTS_DIR>//surf/<hemi>.<surface> and ends with status 1; corrected: the file that --surf-path names.
- **FS-2516**: mri_cor2label --surf-path without SUBJECTS_DIR ends with 'no subject's directory specified in environment (SUBJECTS_DIR)', status 252, though the surface and the label are named by their files and nothing of a subject is read; corrected: the label is made.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
