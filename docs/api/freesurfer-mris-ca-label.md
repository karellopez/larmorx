<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_ca_label.toml: edit that. -->
# mris_ca_label (the cortex divided into named regions)

`lx.freesurfer.mris_ca_label` (command line `larmorx freesurfer mris_ca_label`) is FreeSurfer 8.2.0's `mris_ca_label`. Gives each vertex of the cortex the name of its region, by an atlas of labelled brains.

The atlas knows, for each place of the registered sphere, which regions lie there how often, how the cortex folds in each, and which regions lie
side by side. Each vertex takes the likeliest one, and then again with its neighbours' until nothing changes; islands of a region go
to what surrounds them.

recon-all runs it three times a hemisphere: `?h.aparc.annot` (34 regions), `?h.aparc.a2009s.annot` and `?h.aparc.DKTatlas.annot`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-ca-label.md).

It has **a clean room** too (`crates/larmorx-fs-atlas`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_ca_label.md`](../../specs/mris_ca_label.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-atlas/PROVENANCE.md); [the record](../validation/freesurfer-mris-ca-label-clean-room.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its annotations are FreeSurfer's vertex for vertex: recon-all's six calls on the six recorded heads, other atlases and the options on
heads changed by a seed; by default it differs only where a defect below is corrected (0 to 6 vertices of some 120,000 in recon-all's
calls). The annotations are the same for any number of threads.

**Speed.** One of recon-all's calls, whole program, first estimates on a busy machine: 1.3 s on one thread, 0.7 on four, 0.65 on
eight. FreeSurfer's takes 12 s in recon-all's log. It holds about 240 MB (FreeSurfer: 1,120).

## Python

`lx.freesurfer.mris_ca_label(subject, hemisphere, sphere, atlas, output=None, *, cortex=None, aseg=None, seed=None, surface=None, surf_folder=None, minarea=None, mode_filter=None, nbrs=None, start=None, refine=False, novar=False, color_table=None, probability=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

atlas = "average/lh.DKaparc.atlas.acfb40.noaparc.i12.2016-08-02.gcs"                          # in FreeSurfer's folder
r = lx.freesurfer.mris_ca_label("sub-01", "lh", "sub-01/surf/lh.sphere.reg", atlas, cortex="sub-01/label/lh.cortex.label",
                                aseg="sub-01/mri/aseg.presurf.mgz", seed=1234, subjects_dir="derivatives/freesurfer")
r.output.names
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisCaLabelResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Annotation` or `Path` | The regions. |
| `probability` | `np.ndarray` or `Path` or `None` | Of each vertex's region, three values: how likely it is, how well the folding fits it, and how often it lies there. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_ca_label [options] <subject> <hemisphere> <sphere> <atlas> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_ca_label` | Python | Meaning |
|---|---|---|
| `-l` | `cortex` | The cortex's label: vertices outside it get no region. |
| `-aseg` | `aseg` | The brain's segmentation, by which the midline is found. |
| `-seed` | `seed` | The seed of the random order of the vertices (recon-all: 1234). |
| `-orig` | `surface` | The surface whose folding is measured, by its name in the subject's folder (`smoothwm`). |
| `-surf_dir` | `surf_folder` | The folder of the surfaces in the subject's (`surf`). |
| `-minarea` | `minarea` | The islands smaller than this part of their region's area go (0.1). |
| `-f` | `mode_filter` | How many times each vertex takes the region most of its neighbours have (10). |
| `-nbrs` | `nbrs` | How many rings of neighbours the curvature is measured on (2). |
| `-r` | `start` | Starts from this annotation instead of the atlas's first answer. |
| `-long` | `refine=True` | With `start`: improves it with the atlas. |
| `-novar` | `novar=True` | Every region of the atlas gets the same spread. |
| `-t` | `color_table` | Another table of names and colours. |
| `-p` | `probability` | Of each vertex's region, three values: how likely it is, how well the folding fits it, and how often it lies there. `True`: in memory. |
| `<subject>` | `subject` | The subject's name in the folder of the subjects. |
| `<hemisphere>` | `hemisphere` | The hemisphere. |
| `<sphere>` | `sphere` | The subject's registered sphere, a file (`lh.sphere.reg`). |
| `<atlas>` | `atlas` | The atlas, a `.gcs` of FreeSurfer's. |
| `<output>` | `output` | The regions. Without a name it comes back in memory. |
| `-sdir` | `subjects_dir` | |
| `-ml-annot` | | The likeliest region at every place of the atlas, a program of its own: use the command line. |
| `-v`, `-w` | | A vertex to report on, and snapshots while the program runs. |
| `--help`, `--usage`, `--version`, `-h`, `-u` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_ca_label`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-340**: mris_ca_label -aseg with a surface that reaches outside the segmentation's volume: the vertices outside it take their structure from memory the volume does not own (two runs of one call label some of them differently); larmorx takes them as part of no structure, in both modes, noted.
- **FS-978**: the mode filter of a surface's annotations (MRISmodeFilterAnnotations, mris_ca_label) filters through the program's annotation table, which it sets from the surface's colour table only when the program has none and only after it has sized its counts: a surface whose annotations come from its own colour table is filtered through another table (the default table file's, or one the program used before), and when the program has no table and the default file cannot be read the filter changes nothing but the annotations it does not know (mris_ca_label sets the table from the same colour table first, so its results are not changed).
- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-1681**: mris_ca_label -ml-annot (an atlas's most likely labels on an icosahedron): FreeSurfer always ends with a failed assertion, before it writes anything; larmorx writes the annotation by default, noted; reproduce: the assertion's lines and the crash's status, 139.
- **FS-1685**: mris_ca_label's small islands: each vertex of an island takes the most likely of its neighbours' labels, but FreeSurfer compares the likelihoods' logarithms cut to whole numbers, so of two labels within one unit the first neighbour's wins; larmorx compares the numbers themselves by default (rule A), noted when a vertex's label differs; reproduce: FreeSurfer's labels.
- **FS-1686**: a surface atlas (.gcs) with a colour table that cannot be read, or without one where a name is looked up in it: FreeSurfer crashes (mris_ca_label -l), or prints an error for every vertex and leaves the midline as it was (-aseg); larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's ends.
- **FS-1688**: mris_ca_label with a spherical surface a vertex of which is far from the atlas's sphere: FreeSurfer reads before its tables and crashes; larmorx ends with an error that names the vertex by default (rule B), noted; reproduce: the crash's status, 139.
- **FS-1689**: mris_ca_label with an option as its last argument, its value missing: FreeSurfer reads past its arguments and crashes, or takes '(null)' for the value and prints the help; larmorx names the option and ends with status 1 by default, noted; reproduce: FreeSurfer's ends.
- **FS-1690**: mris_ca_label with a name of 1,024 bytes or more (the subjects' folder, the surface built from it, a snapshot's): FreeSurfer is stopped (buffer overflow detected, status 134), or cuts the surface's name and does not find it; larmorx uses the whole name by default, noted; reproduce: FreeSurfer's ends.
- **FS-1691**: mris_ca_label -V with a vertex the surface does not have: FreeSurfer reads outside the vertices; larmorx ends with an error by default (rule B), noted; reproduce: the crash's status, 139.
- **FS-1692**: mris_ca_label -R with an annotation that cannot be read: FreeSurfer goes on as if every vertex had none and writes an annotation with status 0; larmorx ends with an error by default (rule B), noted; reproduce: FreeSurfer's annotation.
- **FS-1693**: mris_ca_label -P (the labels' probabilities) with -R (an annotation that is read): none is computed, and FreeSurfer crashes after it wrote the annotation; larmorx refuses the two together by default (rule B), noted; reproduce: the annotation, then the crash's status, 139.
- **FS-1694**: mris_ca_label -P with a volume that cannot be written: FreeSurfer ends with status 0; larmorx ends with an error by default, noted; reproduce: status 0.
- **FS-1695**: mris_ca_label -ml-annot with an order that is not a number: FreeSurfer goes on with what its memory held; larmorx ends with an error by default (rule B), noted; reproduce: order 0.
- **FS-1696**: mris_ca_label with a spherical surface that is not there: FreeSurfer looks for it as GIFTI, takes that failure for a success, with every vertex at the origin, and crashes; larmorx ends with FreeSurfer's own message for a surface it cannot read by default, noted; reproduce: the crash's status, 139.
- **FS-1697**: mris_ca_label -V with a vertex one of whose labels has no likelihood in the atlas: FreeSurfer reads the means of a class that is not there and crashes; larmorx prints 'none' for them by default, noted; reproduce: the crash's status, 139.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
