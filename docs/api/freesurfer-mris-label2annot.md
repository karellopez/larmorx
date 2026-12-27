<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_label2annot.toml: edit that. -->
# mris_label2annot (labels put together into one annotation)

`lx.freesurfer.mris_label2annot` (command line `larmorx freesurfer mris_label2annot`) is FreeSurfer 8.2.0's `mris_label2annot`. Puts labels of a hemisphere together into one annotation, with the names and colours of a table.

Each label is a region of the annotation, found in the table by its name. Where labels overlap, the later one wins, or with `maxstatwinner` the one
with the larger value at the vertex.

recon-all runs it three times a hemisphere, for the Brodmann areas and the visual cortex (`?h.BA_exvivo.annot`).

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-label2annot.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_label2annot.md`](../../specs/mris_label2annot.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-label2annot.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its annotations are FreeSurfer's: those of recon-all's calls on the recorded heads, and of every option; by default it differs only where a defect below is
corrected. FreeSurfer keeps a number for every label and every vertex; here a vertex keeps what it needs, and the labels that share it are listed at the end.

## Python

`lx.freesurfer.mris_label2annot(subject, hemisphere, output=None, *, ctab=None, labels=(), ldir=None, ldir_default=False, maxstatwinner=False, thresh=None, do_unknown_stat=False, no_unknown=False, dilate_into_unknown=None, surf=None, nhits=False, table=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_label2annot("sub-01", "lh", labels=["label/lh.V1_exvivo.label", "label/lh.V2_exvivo.label"],
                                   ctab="average/colortable_BA.txt", maxstatwinner=True, subjects_dir="derivatives/freesurfer")
r.output.names
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisLabel2annotResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Annotation` or `Path` | The annotation. |
| `nhits` | `np.ndarray` or `Path` or `None` | How many labels each vertex is in. |
| `table` | `str` or `Path` or `None` | The table that was used. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_label2annot [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_label2annot` | Python | Meaning |
|---|---|---|
| `--s`, `--subject` | `subject` | The subject's name in the folder of the subjects. |
| `--h`, `--hemi` | `hemisphere` | The hemisphere. |
| `--annot-path` | `output` | The annotation. Without a name it comes back in memory. |
| `--ctab` | `ctab` | The table of names and colours; needed. |
| `--l` | `labels` | The labels, each named as its region in the table (`lh.V1_exvivo.label`); without any, every region of the table with a file in `ldir`. As many as wanted. |
| `--ldir` | `ldir` | The folder where the labels of the table are looked for (this one). |
| `--ldir-default` | `ldir_default=True` | Looks for them in the subject's `label` folder. |
| `--maxstatwinner` | `maxstatwinner=True` | Where labels overlap, the larger value wins. |
| `--thresh` | `thresh` | Leaves a label's vertices with a value below this out. |
| `--do-unknown-stat` | `do_unknown_stat=True` | No region where all the labels' values together leave more to none of them. |
| `--no-unknown` | `no_unknown=True` | Vertices without a label get no region at all, instead of the table's first. |
| `--dilate-into-unknown` | `dilate_into_unknown` | This region grows over all vertices beside it that have none. |
| `--surf` | `surf` | The surface whose vertices are counted, by its name in the subject's folder (`orig`). |
| `--nhits` | `nhits` | How many labels each vertex is in. `True`: in memory. |
| `--prn-ctab` | `table` | The table that was used. `True`: in memory. |
| `--sd` | `subjects_dir` | |
| `--a`, `--annot` | | The annotation by a name in the subject's folder: `output` names the file. |
| `--offset` | | Read, and without an effect on anything. |
| `--noverbose`, `--debug`, `--checkopts`, `--nocheckopts` | | What the program says or checks while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_label2annot`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1648**: mris_label2annot takes a label's vertex number equal to the surface's number of vertices (one past the last) for a vertex and writes outside its memory (an abort, or what it holds of the first vertex changed, as its memory falls); larmorx ends with the program's own message for a vertex out of range and status 1 by default (reproduce: the point left out).
- **FS-1649**: mris_label2annot with more than 1,000 label files writes over its own settings (the 1,001st label is read as the subjects folder, the next two as the hemisphere and the subject) and fails; larmorx reads every label by default (reproduce: FreeSurfer's failure).
- **FS-1940**: mris_label2annot aborts (checked buffers) for a file's name of 1,000 bytes or more, a hemisphere's name of 15 or more and a line of its report of 1,024 or more (a vertex of some 200 labels), skips a label file found through the colour table whose name is that long, and prints no working folder of 2,000 bytes or more; larmorx keeps the whole text by default (reproduce: the aborts).
- **FS-1941**: mris_label2annot without --l, when every entry of the colour table has its label file (the first, unknown, too), crashes (signal 11): its table of the labels has no place for the last; larmorx makes room by default (reproduce: status 139).
- **FS-1942**: mris_label2annot --dilate-into-unknown without its value, or with a name the colour table does not hold, goes on and dilates nothing (after 1,001 passes for the unknown name), status 0; larmorx ends with a message and status 255 or 1 by default (reproduce: FreeSurfer's run).
- **FS-1943**: mris_label2annot --offset, whose number is used by nothing, turns the threshold of the labels' values on at 0: vertices of negative values lose their label, and --do-unknown-stat's step is skipped; larmorx leaves the threshold as --thresh sets it by default (reproduce: turned on).
- **FS-1944**: mris_label2annot --dilate-into-unknown dilates nothing when the colour table's entry 0 (unknown) has a colour, as every parcellation table of FreeSurfer has, because it looks for vertices without any annotation; larmorx dilates into the vertices of that entry too by default (reproduce: nothing).
- **FS-1945**: mris_label2annot ends with status 0 when its annotation, its count of labels (--nhits) or its colour table (--prn-ctab) cannot be written, after the writer's messages; larmorx finishes and ends with status 1 by default (reproduce: status 0).
- **FS-1946**: mris_label2annot without --l writes a colour table with random entries, named cluster<n> and of colours drawn from the clock, for the entries of the table without a label file: another annotation file in every run; larmorx writes the table of the labels alone by default (reproduce: the random entries, fixed by FREESURFER_SEED as in FreeSurfer).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
