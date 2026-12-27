<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_label2vol.toml: edit that. -->
# mri_label2vol (labels, an annotation or a segmentation on a volume's grid)

`lx.freesurfer.mri_label2vol` (command line `larmorx freesurfer mri_label2vol`) is FreeSurfer 8.2.0's `mri_label2vol`. Puts labels, the regions of an annotation, or a segmentation onto the grid of a volume, such as a functional one.

A label's points go through the registration into the volume, and a voxel gets the label's number where enough of it is filled
(`fillthresh`). With `proj` they are taken along the surface's normals, so that a region of the surface fills the cortex. One of `labels`,
`annotation`, `seg` and `aparc_aseg` is needed, and one of `reg`, `regheader` and `identity`.

recon-all runs it where a segmentation goes onto another grid.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-label2vol.md).

It has **a clean room** too (`crates/larmorx-fs-cortex`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_label2vol.md`](../../specs/mri_label2vol.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-cortex/PROVENANCE.md); [the record](../validation/freesurfer-label2vol.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files and lines are FreeSurfer's: on three real heads the parcellated segmentation on a functional image's grid and on the anatomical one, by the most voxels, by kinds of tissue and by
the parts of each voxel, a parcellation along the normals, the cortex' label, the ribbon filled, and recon-all's own calls (the defects of both surfaces as a volume): every one is the same;
by default it differs only where a defect below is corrected. The files are the same for any number of threads.

**Speed.** First estimates on a busy machine, both programs on one thread, on four and on eight (FreeSurfer's works on one): `aparc+aseg` onto a functional image's grid 2.5 s for
FreeSurfer's program, 0.30, 0.15 and 0.13 s here; the parts of 110 labels in a functional image of two millimetres 10 to 12 s against 1.2, 0.25 and 0.18; a parcellation along the normals onto the
anatomical grid 5.4 to 5.8 s against 0.14, 0.10 and 0.08; the ribbon filled 11 s against 0.51, 0.21 and 0.18. It holds a tenth to a half of FreeSurfer's memory (839 and 77 MiB for the
first call), but for the smallest call, a label by its places, which needs a few MiB more.

What FreeSurfer writes for a surface's defects (`--defects`) is a program of its own, on the command line.

## Python

`lx.freesurfer.mri_label2vol(template=None, output=None, *, labels=(), annotation=None, seg=None, aparc_aseg=False, reg=None, regheader=None, identity=False, invertmtx=False, native_vox2ras=False, tkr_template=None, subject=None, hemisphere=None, surf=None, proj=None, fillthresh=None, labvoxvol=None, offset=None, stat_thresh=None, label_stat=False, hits=False, pvf=False, upsample=None, resmm=None, new_aseg2vol=None, lta=None, ttype=False, ttype_head=False, fill_ribbon=False, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_label2vol("boldref.nii.gz", labels=["lh.V1_exvivo.label"], reg="boldref2fsnative.lta",
                                proj=("frac", 0, 1, 0.1), fillthresh=0.3, subject="sub-01", hemisphere="lh",
                                subjects_dir="derivatives/freesurfer")
r.output.data                                                          # 1 in V1's cortex
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriLabel2volResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The labels as a volume. |
| `label_stat` | `Image` or `Path` or `None` | The labels' values at the voxels they fill. |
| `hits` | `Image` or `Path` or `None` | How many points fell into each voxel, a frame for each label. |
| `pvf` | `Image` or `Path` or `None` | How much of each voxel each label fills. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_label2vol [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_label2vol` | Python | Meaning |
|---|---|---|
| `--temp` | `template` | The volume whose grid the output gets. |
| `--o` | `output` | The labels as a volume. Without a name it comes back in memory. |
| `--label` | `labels` | The labels, each a number from 1 on. As many as wanted. |
| `--annot` | `annotation` | An annotation: its regions; needs `subject` and `hemisphere`. |
| `--seg` | `seg` | A segmentation. |
| `--aparc+aseg` | `aparc_aseg=True` | The subject's segmentation of cortex and white matter by region. |
| `--reg` | `reg` | The registration from the volume to the subject's anatomy. |
| `--regheader` | `regheader` | The scanner coordinates of the volume and of this one are the same; an empty list for `seg`. |
| `--identity` | `identity=True` | No registration: the labels' coordinates are the volume's. |
| `--invertmtx` | `invertmtx=True` | The registration's inverse. |
| `--native-vox2ras` | `native_vox2ras=True` | The labels' points are in the volume's scanner coordinates. |
| `--tkr-template` | `tkr_template` | The labels' points are in this volume's surface coordinates. |
| `--subject` | `subject` | The subject, for a surface. |
| `--hemi` | `hemisphere` | The hemisphere. |
| `--surf` | `surf` | The surface the points are taken along the normals of (`white`). |
| `--proj` | `proj` | Points along the normals: `frac` (parts of the thickness) or `abs` (mm), the first, the last and the step. |
| `--fillthresh` | `fillthresh` | How much of a voxel must be filled, from 0 to 1 (0: a single point is enough). |
| `--labvoxvol` | `labvoxvol` | The volume of a label's point, in cubic mm (1). |
| `--offset` | `offset` | Adds this to every region's number (0). |
| `--stat-thresh` | `stat_thresh` | Only a label's points with a value above this. |
| `--label-stat` | `label_stat` | The labels' values at the voxels they fill. `True`: in memory. |
| `--hits` | `hits` | How many points fell into each voxel, a frame for each label. `True`: in memory. |
| `--pvf` | `pvf` | How much of each voxel each label fills. `True`: in memory. |
| `--upsample` | `upsample` | Divides a segmentation's voxels into so many along each axis first. |
| `--resmm` | `resmm` | Divides them into voxels of so many mm. |
| `--new-aseg2vol`; `--no-new-aseg2vol` | `new_aseg2vol=True`; `False` | The newer way to resample a segmentation. |
| `--lta` | `lta` | The registration of that way. |
| `--ttype` | `ttype=True` | The parts a voxel is filled by are counted by kinds of tissue. |
| `--ttype+head` | `ttype_head=True` | The same with the head's tissues. |
| `--fill-ribbon` | `fill_ribbon=True` | Fills the cortex's ribbon with the regions of its nearest vertices, on the subject's own grid. |
| `--sd` | `subjects_dir` | |
| `--defects` | | A program of its own: use the command line. |
| `--debug` | | What the program says while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_label2vol`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1249**: mri_label2vol --defects with a negative offset names colour-table entries before the table's first (a write through memory contents, a crash); corrected: ERROR: the offset is negative, status 1.
- **FS-1250**: mri_label2vol --defects with defect numbers and an offset whose sum passes 2147483647: the colour table's size wraps below 0 and the program crashes; corrected: ERROR: the defect numbers plus the offset pass 2147483647, status 1.
- **FS-1251**: mri_label2vol --defects takes its seventh word as the label whenever the surface's name is not an option, even when that word is the next option (which then fails to read as a label), and drops the label when the surface's name starts with --; corrected: the seventh word is the label when it is not an option.
- **FS-1252**: mri_label2vol --defects with an offset or merge flag that is not a number uses a value from memory contents; corrected: ERROR: --defects: the offset (or merge flag) is not a number, status 1.
- **FS-1253**: mri_label2vol --defects with a label whose points name vertices the surface does not have: the label's mask is refused and the program then crashes; corrected: ERROR: the label does not fit the surface, status 1.
- **FS-1254**: mri_label2vol --pvf with labels or an annotation writes the partial-volume file, then ends with exit status 1 without writing the output volume; corrected: the output written too, status 0.
- **FS-1255**: mri_label2vol counts a label's hits in a voxel in a 16-bit integer: from the 32,768th label point in one voxel the count wraps to -32,768 and the voxel loses the label; corrected: the count stops at 32,767.
- **FS-1256**: mri_label2vol --proj none never sets the projected points: every point lands at a position taken from memory contents; corrected: ERROR: --proj none projects nothing, status 1.
- **FS-1257**: mri_label2vol --proj whose stop is infinite, or whose step is too small for the depth ever to pass the stop, never ends; both modes: ERROR: --proj never reaches its end, status 1.
- **FS-1258**: mri_label2vol --proj with a label point at a vertex the surface does not have (other than -1) reads the point's position from outside the surface's vertices (memory contents; measured: the point lands nowhere); corrected: ERROR: the label point is not one of the surface's vertices, status 1.
- **FS-1259**: mri_label2vol with more than 100 --label options writes the extra labels past its table, into memory the program uses for something else (measured: no visible effect); both modes take every label.
- **FS-1260**: mri_label2vol with a segmentation (--seg or --aparc+aseg) and --fill-ribbon but no --temp maps the segmentation onto a template it never read and crashes; corrected: ERROR: a segmentation needs a template volume, status 1.
- **FS-1262**: mri_label2vol --offset large enough that a label's code (its number plus the offset) passes the int range writes a wrapped code; corrected: ERROR: the label codes pass the range of an int, status 1.
- **FS-1261**: mri_label2vol --fill-ribbon with a label that is not in tkregister coordinates (and --tkr-template given) crashes after 'Converting to TkRegister RAS'; corrected: the label is converted and mapped (only its vertices and stats are used).
- **FS-1263**: mri_label2vol --new-aseg2vol with a segmentation holding labels below 0 keeps their frames in memory it does not own (memory contents: a wrong frame, damaged memory or a crash); corrected: each such label has its own frame, as every other label.
- **FS-1264**: mri_label2vol --new-aseg2vol --ttype (or --ttype+head) with a segmentation label that the colour table of $FREESURFER_HOME does not hold crashes at the first output voxel whose label no fraction of 0.5 or more decides; corrected: ERROR: MRIseg2SegPVF(): the segmentation's label <n> is not in the colour table, status 1.
- **FS-1265**: mri_label2vol --new-aseg2vol --ttype with a segmentation label that has no tissue type in the schema adds its fraction outside the tissue types' votes (memory contents) at output voxels no fraction of 0.5 or more decides; corrected: such a label does not vote.
- **FS-1266**: mri_label2vol --new-aseg2vol with an upsampling factor that rounds to 0 (a --resmm between -0.5 and 0, or by default a segmentation whose column size is below 0.5 mm) samples no point of an output voxel: the fractions are 0 (with --ttype every voxel takes the first label); corrected: one sample per voxel.
- **FS-1267**: mri_label2vol --new-aseg2vol with a --resmm whose samples per voxel side, upsampling factor or samples per voxel (the three sides' counts multiplied) pass 2,147,483,647 (--resmm -inf, 1e-300, ...) counts no sample (an int's lowest value) or divides by a wrapped number; corrected: ERROR: MRIseg2SegPVF(): resmm <r> asks for <the count>, status 1.
- **FS-1268**: mri_label2vol --fill-ribbon --annot with an annotation index (below the largest) that no vertex has crashes after 'Mapping'; corrected: the index maps nothing.
- **FS-1269**: mri_label2vol --fill-ribbon with a label point at a vertex the surface does not have (-1 for a volume label, or past its vertices) writes outside the surface's values (memory the program does not own); corrected: ERROR: label point <n> is at vertex <v>, not one of the surface's <n> vertices, status 1.
- **FS-1270**: mri_label2vol --fill-ribbon --lta with a transform whose source and destination are both other than the ribbon prints 'ERROR: MRIsurf2VolOpt(): ribbon is neither source nor target' and crashes; corrected: status 1 after the message.
- **FS-1271**: mri_label2vol --fill-ribbon with a ribbon voxel (3 or 42) farther from the surface than its quick search reaches (a search of the neighbouring cells of a 16 mm grid) prints 'ERROR: MRIsurf2VolOpt(): No Match', the search's details and crashes; corrected: the voxel takes the value of the surface's closest vertex (a full search), as every other ribbon voxel.
- **FS-1272**: mri_label2vol --fill-ribbon without FREESURFER_HOME (or without its FreeSurferColorLUT.txt) prints the environment's message and crashes; corrected: status 1 after the message.
- **FS-1273**: mri_label2vol --fill-ribbon reads the ribbon from the environment's SUBJECTS_DIR even when --sd names another subjects folder (the surface comes from --sd's): the ribbon of another folder, or none ('(null)' in its name when SUBJECTS_DIR is not set); corrected: the ribbon from the subjects folder the program uses (--sd's, else the environment's).
- **FS-1280**: seg2cc with a relative SUBJECTS_DIR runs mri_cc (and for a segmentation not conformed to its smallest voxel also mri_label2vol's merge steps) inside the subject's mri folder, where the relative name does not lead to the subject: they fail; corrected: the programs get the subjects folder's absolute name.
- **FS-2023**: FreeSurfer's scripts (bbregister, mri_nu_correct.mni, vertexvol, pctsurfcon, seg2cc and others) and mri_vol2vol, mri_surf2surf and mri_label2label end at once where FREESURFER_HOME is not set (mri_vol2vol and mri_label2vol also without SUBJECTS_DIR), or the folder holds no sources.csh, although most calls read nothing there; larmorx asks for a folder only where it reads one of its files by default, without a notice (reproduce: FreeSurfer's messages and status 1).

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
