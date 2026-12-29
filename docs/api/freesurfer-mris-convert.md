<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_convert.toml: edit that. -->
# mris_convert (a surface, its values or its annotation in another format or space)

`lx.freesurfer.mris_convert` (command line `larmorx freesurfer mris_convert`) is FreeSurfer 8.2.0's `mris_convert`. Writes a surface in another format or coordinate space, or its overlays, its annotation, a label, its normals as files of their own.

The output's name says its format: `.gii` is GIFTI, `.asc` text, a volume's name the vertices' positions as a volume; another name is
FreeSurfer's own. What is written is the surface, unless an option asks for something that belongs to it.

sMRIPrep writes every surface, thickness and curvature of recon-all as GIFTI with it.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-convert.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_convert.md`](../../specs/mris_convert.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-surface-convert.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its files are FreeSurfer's, every number and every word of them (a GIFTI file's packed data apart, whose packing is free): those of sMRIPrep's and recon-all's calls on the recorded heads, and of every option;
by default they differ only where a defect below is corrected, and `--angle` in some last bits (correctly rounded; `upstream_defects="reproduce"`: FreeSurfer's).

## Python

`lx.freesurfer.mris_convert(surface, output=None, *, overlays=None, mergegifti=False, annot=None, ctab=None, da_num=None, no_writect=False, parcstats=None, label=None, labelstats=None, functional=None, patch=False, patch_positions=None, normals=False, neighbors=False, positions=False, combine=False, splitgifti=False, giftioutdir=None, to_scanner=False, to_tkr=False, cras_add=False, cras_subtract=False, to_surf=None, vol_geom=None, remove_vol_geom=False, center=False, left_right_rev=False, upsample=None, scale=None, rescale=False, talairach_subject=None, delete_cmds=False, second=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

lx.freesurfer.mris_convert("surf/lh.white", "sub-01_hemi-L_white.surf.gii", to_scanner=True)
lx.freesurfer.mris_convert("surf/lh.white", "sub-01_hemi-L_thickness.shape.gii", overlays=["surf/lh.thickness"])
r = lx.freesurfer.mris_convert("sub-01_hemi-L_white.surf.gii")        # a GIFTI surface into memory
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisConvertResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | What is written. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_convert [options] <surface> <second> <output>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_convert` | Python | Meaning |
|---|---|---|
| `-c` | `overlays` | Overlays, one value a vertex: the output is these, in its own format. |
| `--mergegifti` | `mergegifti=True` | All the overlays into one GIFTI file. |
| `--annot` | `annot` | An annotation: the output is this one, in its own format. |
| `--ctab` | `ctab` | That annotation's table of names and colours (GIFTI). |
| `--da_num` | `da_num` | Which of a GIFTI file's data arrays is the annotation. |
| `--no-writect` | `no_writect=True` | The annotation without its table. |
| `--parcstats` | `parcstats` | A text of a region's name and a number a line: the output is each vertex's region's number. |
| `--label` | `label` | A label and its name: the output is an annotation of that one region. |
| `--labelstats` | `labelstats` | The label's values, as GIFTI. |
| `-f` | `functional` | A volume of one value a vertex: the output is this one, in its own format. |
| `-p` | `patch=True` | The input is a patch. |
| `-o` | `patch_positions` | The surface the patch's positions are taken from (`orig`). |
| `-n` | `normals=True` | The output is each vertex's normal, as text. |
| `-v` | `neighbors=True` | The output is each vertex's neighbours, as text. |
| `-a` | `positions=True` | The output is the positions alone, as text. |
| `--combinesurfs` | `combine=True` | The output is the two surfaces as one. |
| `--splitgifti` | `splitgifti=True` | Each overlay of a GIFTI file into a file of its own; statistics of one kind that follow one another into one, `<file>.<kind>.gii`. |
| `--giftioutdir` | `giftioutdir` | The folder for those files. |
| `--to-scanner`, `--userealras` | `to_scanner=True` | The positions in scanner coordinates. |
| `--to-tkr`, `--usesurfras` | `to_tkr=True` | The positions in FreeSurfer's surface coordinates. |
| `--cras_add`, `--cras_correction` | `cras_add=True` | Adds the volume's centre to the positions. |
| `--cras_subtract`, `--cras_remove` | `cras_subtract=True` | Subtracts it. |
| `--to-surf` | `to_surf` | The positions of this surface instead, which has the same vertices. |
| `--vol-geom` | `vol_geom` | The surface gets this volume's geometry. |
| `--remove-vol-geom` | `remove_vol_geom=True` | The surface without a volume's geometry. |
| `--center` | `center=True` | Moves the middle of the surface to 0. |
| `--left-right-rev` | `left_right_rev=True` | Exchanges left and right. |
| `--upsample` | `upsample` | Divides edges so many times, in this order: 0 as they are found, 1 the longest first, 2 the shortest, 3 those of the largest triangles, 4 of the smallest. |
| `-s` | `scale` | Every position times this number. |
| `-r` | `rescale=True` | A group's average surface at the average area of its members. |
| `-t` | `talairach_subject` | Applies this subject's Talairach transform. |
| `--delete-cmds` | `delete_cmds=True` | Leaves the commands that made the surface out of the file. |
| `<surface>` | `surface` | The surface, in any format FreeSurfer reads. |
| `<second>` | `second` | The other surface, with `combine`. |
| `<output>` | `output` | What is written. Without a name it comes back in memory. |
| `--label2mask`, `--area`, `--max-edge-stat`, `--angle`, `--volume`, `--volume2`, `--to-curv` | | Programs of their own, which read other files: use the command line. |
| `--help`, `-?`, `-u`, `-h`, `--version` | | FreeSurfer's texts. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_convert`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-1006**: reading a patch from a GIFTI file name (MRISreadPatch, MRISreadPatchNoRemove: mris_convert, mri_surf2surf, mris_curvature and other programs given a patch) reads the file as a new surface that it never returns: the program's surface is left whole (not a patch) and the read reports success; a GIFTI file that cannot be read crashes the program.
- **FS-2464**: vertexvol --th3 with an absolute name in --o asks for that name inside the subject's surf folder (<surf folder>/<absolute name>), which mris_convert cannot write: status 1; corrected: the volume is written where the name says, and looked for there.
- **FS-1962**: mris_convert crashes (signal 11) for an option whose value is missing at the end of the arguments (--da_num, --upsample, --to-surf, --vol-geom, -s and the options that end the program: --volume, --volume2, --area, --angle, --label2mask, --max-edge-stat, --to-curv); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1963**: mris_convert -c with an overlay that cannot be read writes zeros in its place and ends with status 0, after the reader's message; larmorx ends with a message and status 1 by default (reproduce: the zeros).
- **FS-1964**: mris_convert ends with status 0 when its output cannot be written, after the writer's messages (a crash, signal 11, for the coordinates alone, -a); larmorx ends with status 1 by default (reproduce: FreeSurfer's end).
- **FS-1965**: mris_convert --label crashes (signal 11) when the label cannot be read, and writes outside its memory for a vertex outside the surface; larmorx ends with a message and status 1 by default (reproduce: status 139; the vertex left out).
- **FS-1966**: mris_convert --parcstats takes a line without a name and a number (an empty one too) with what the line before gave, or memory contents for the first; larmorx passes over it by default (reproduce: the line before).
- **FS-1967**: mris_convert --splitgifti crashes (signal 11) for a GIFTI file without a surface that can be read; larmorx ends with the message of a surface that cannot be read and status 255 by default (reproduce: status 139).
- **FS-1968**: mris_convert -p with a patch's name of 100 bytes or more writes outside a buffer, and with no two letters before the name's first dot reads memory before the name for the hemisphere; larmorx keeps the name and takes the letters there are (both modes).
- **FS-1969**: mris_convert of a text into a paint file (.w) crashes (signal 11) for a text of fewer than two lines, and writes the vertex of the line before (memory contents for the first) for a line without one; larmorx ends with a message for the first by default (reproduce: status 139), the second noted in both modes (0 for the first).
- **FS-1970**: mris_convert --angle of a surface whose volume geometry cannot be inverted reads a matrix that was not made and crashes (signal 11); larmorx ends with a message and status 1 by default (reproduce: status 139).
- **FS-1971**: mris_convert --upsample gives the finer surface the name of a temporary file, another in every run, and no hemisphere: a GIFTI or text output names it so; larmorx keeps the input's name and hemisphere by default (reproduce: the temporary name).
- **FS-1976**: vertexvol with a relative SUBJECTS_DIR runs mris_convert inside the subject's surf folder, where the relative name does not lead to the subject: it fails (status 1); corrected: the subjects folder's absolute name.
- **FS-2145**: mris_convert --splitgifti writes each statistics overlay of a GIFTI file to <folder>/<the whole name of that file>.gii, one over the other, and without its values (the kind of statistics is not passed on); corrected: <folder>/<the file's name>.<kind>.gii (.<kind>-2.gii and on where a kind comes again), with every value and its kind.
- **FS-2437**: mris_convert --upsample and --max-edge-stat on a surface with a border: FreeSurfer's table of edges ends at the first edge that has one face only, so the few edges before it are cut or looked at and the others taken for edges of no length (status 0, after 'ERROR: MRISedges(): not enough faces'); corrected: every edge, one of the border with its one face.
- **FS-2438**: mris_convert --annot --ctab with a colour table that cannot be read goes on with the annotation's own after the reader's message, status 0; corrected: status 1 and nothing written.
- **FS-2439**: an annotation read from a GIFTI file that holds a surface too (mris_convert --annot and every program that reads an annotation by its name): the labels go to the file's own surface, so every vertex gets region 0 and no table, with status 0 (a crash when they are written to a GIFTI file); corrected: the file's labels.
- **FS-2440**: mris_convert -p --upsample: the finer surface of a patch is made of the faces that were taken out as well, and FreeSurfer stops at a face that no vertex has (status 252, with numbers from memory in its message) or crashes; corrected: an error before anything is made, status 1.
- **FS-2441**: mris_convert --volume2 with two surfaces of different numbers of vertices: a second one with more gives numbers of its first vertices, status 0, one with fewer crashes; corrected: an error, status 1.
- **FS-2442**: mris_convert --upsample gives a surface that no longer says that its coordinates are scanner coordinates, nor its group's area and the command lines that made it; corrected: they are kept.
- **FS-2443**: mris_convert --parcstats with an annotation without a colour table crashes (signal 11); corrected: an error, status 1.
- **FS-2444**: mris_convert --max-edge-stat with a measure's number other than 0, 1 and 2 crashes (signal 11) after its message; corrected: the message and status 1.
- **FS-2445**: mris_convert -p to a GIFTI or STL file writes every face that is not of the patch as a triangle of vertex 0 three times; corrected: the patch's faces alone (every vertex of the surface stays in the file, as in FreeSurfer).
- **FS-2446**: a patch that is read (mris_convert -p) and holds vertex 0 has it marked as a vertex on the cut, whatever its file says; corrected: as the file says.
- **FS-2447**: mris_convert never measures the surface of --splitgifti's file, nor two surfaces as one (--combinesurfs): the normals it writes (-n, an STL file) are zeros, and with the first a change that needs its measures (--to-scanner, --to-tkr, -s, --upsample) crashes; corrected: as for any surface.
- **FS-2448**: mris_convert writes the normals (-n, an STL file) of the place where the surface was before -t, --left-right-rev, --to-surf or, for a patch, -o: not those of the surface it writes; corrected: the surface's own.
- **FS-2462**: mris_convert --combinesurfs to a FreeSurfer surface file writes the old quadrangle format, which loses faces when it is read again (7,669 of 10,240 of two surfaces come back); corrected: the triangle file, as every other output of this program.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
