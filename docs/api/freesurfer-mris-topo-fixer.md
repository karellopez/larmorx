<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_topo_fixer.toml: edit that. -->
# mris_topo_fixer (a surface of the cortex without holes and handles, another way)

`lx.freesurfer.mris_topo_fixer` (command line `larmorx freesurfer mris_topo_fixer`) is FreeSurfer 8.2.0's `mris_topo_fixer`. Removes the holes and handles of a surface of the cortex by cutting along short loops.

Another way than `mris_fix_topology`'s, which recon-all takes when it is asked for (`-use-new-fixer`). For each hole or handle many loops are tried, and the cut that fits the image best is kept.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-topo-fixer.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_topo_fixer.md`](../../specs/mris_topo_fixer.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-topo-fixer.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it finds FreeSurfer's loops, cuts and corrected surface, every file and every printed line the same: on small made subjects,
on whole hemispheres of recorded heads with recon-all's options and with others, on heads made uneven, and for one loop at every hole of every defect of
twenty hemispheres (12 seeds each). By default the same but for options without a value (FS-1541), a folder's name of 1,024 bytes or more (FS-1543), a face of the
sphere in more than 10,000 voxels (FS-911), a defect inside another one (FS-1545) and two cases of the search no head reached (FS-1547, FS-1548). FS-1546
cannot come up: only closed surfaces get so far.

The search draws its loops at random, so another `seed` gives another surface: on two heads FreeSurfer's own surfaces of two seeds differ at 4,000 to 10,500 vertices, by
up to 1.7 mm.

**Speed.** A hemisphere of 93,364 vertices with 19 defects takes 14.5, 6.9 and 5.5 s on one, four and eight threads, where FreeSurfer takes 91, 90 and 90 s (a
machine with nothing else running). First estimates beside other work: two others 15 and 24 s on four threads (FreeSurfer 224 and 366 s). With `minimal=True` nearly all
of the time goes into the shortest loop, which is looked for on every thread: a hemisphere with 107 defects 53 and 19 s on one and four threads (FreeSurfer 150 s). A cut
is held against the image only near its faces, the surface around it is measured once, and the tries of a batch are judged side by side.

## Python

`lx.freesurfer.mris_topo_fixer(subject, hemisphere, *, orig_name=None, out_name=None, seed=None, fast=False, minimal=False, pct=None, nmin=None, loop_pct=None, smooth=None, match=None, weight_mri=None, weight_volume=None, weight_curv=None, weight_qcurv=None, usual_contrast=False, inverted_contrast=False, detect_contrast=False, keep_intersections=False, ascii=False, defect=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_topo_fixer("sub-01", "lh", seed=1234, orig_name="orig.nofix", out_name="orig.fixed",
                                  subjects_dir="derivatives/freesurfer")
lx.freesurfer.read_surface(r.output)
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisTopoFixerResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` or `None` | The corrected surface. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_topo_fixer [options] <subject> <hemisphere> <defect>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_topo_fixer` | Python | Meaning |
|---|---|---|
| `-orig_name` | `orig_name` | The surface that is corrected, by its name (`orig`). |
| `-out_name` | `out_name` | The corrected surface's name (`orig_corrected`). |
| `-seed` | `seed` | The seed of the random choices. |
| `-fast` | `fast=True` | Fewer tries. |
| `-minimal` | `minimal=True` | One try a defect, the shortest loop. |
| `-pct` | `pct` | How many loops are tried, as a part of the defect's triangles (0.15). |
| `-nmin` | `nmin` | So many more are always tried (10). |
| `-loop_pct` | `loop_pct` | At least this part of the triangles is tried, and `nmin` (0.4). |
| `-smooth` | `smooth` | How a patch is smoothed: a way from 1 on, or not at all (0). |
| `-match` | `match` | Moves a patch to the border seen in the image (1), or not (0). |
| `-mri` | `weight_mri` | The weight of the intensities beside the surface (0). |
| `-unmri` | `weight_volume` | The weight of the intensities in a volume around it (1). |
| `-curv` | `weight_curv` | The weight of the angle to the neighbours (4). |
| `-qcurv` | `weight_qcurv` | The weight of the curvature (0). |
| `-usual_contrast` | `usual_contrast=True` | White matter is brighter than gray matter (else it is found out). |
| `-inverted_contrast` | `inverted_contrast=True` | White matter is darker. |
| `-detect_contrast` | `detect_contrast=True` | Which it is, is found out (it is). |
| `-int` | `keep_intersections=True` | Lets faces cross each other. |
| `-asc` | `ascii=True` | Writes the surface as text (its name with `.asc`). |
| `<subject>` | `subject` | The subject's name in the folder of the subjects. |
| `<hemisphere>` | `hemisphere` | The hemisphere. |
| `<defect>` | `defect` | Corrects this defect alone. |
| `-mgz` | | Read, and without an effect on anything. |
| `-no_intersection` | | What it does without `keep_intersections`. |
| `-verbose`, `-verbose_low`, `-warnings`, `-errors`, `-write`, `-V` | | For looking at its work. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_topo_fixer`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-991**: the surface check of mris_topo_fixer (MRISisSurfaceValid) starts each vertex's corner check from its first neighbour, also for a vertex without neighbours: it marks a vertex named by memory never written, or crashes for a vertex without a neighbour list.
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-1013**: finding the faces that overlap a face (mris_fix_topology, mris_topo_fixer) walks the face's bounding box in half-millimetre steps: a face kilometres across, or with a coordinate that is infinite, runs for hours or never ends.
- **FS-1541**: mris_topo_fixer with an option that takes a value given last, without it: the numeric options (-mri, -curv, -qcurv, -unmri, -pct, -nmin, -loop_pct, -smooth, -match, -seed, -V) crash (signal 11), and -orig_name or -out_name take no name and the program goes on with the environment's first variables as its subject and hemisphere; larmorx gives a clear error by default (mris_topo_fixer: option <opt> needs a value, status 1); reproduce: the crash, and for the two names the same clear error with a notice (the environment's order is not known).
- **FS-1542**: mris_topo_fixer with no subject and no hemisphere after its options takes the environment's first variable as the hemisphere (and (null) as the subject), so its error names a surface such as <SUBJECTS_DIR>/(null)/surf/<variable>.orig; larmorx names (null) for both by default and in reproduce (the environment's order is not known), noted.
- **FS-1543**: mris_topo_fixer copies SUBJECTS_DIR into a 1,024-byte buffer that the official build checks: a value of 1,024 bytes or more aborts it (*** buffer overflow detected ***, exit status 134); larmorx takes the value whole by default (reproduce: FreeSurfer's abort), noted.
- **FS-1544**: mris_topo_fixer writes a defect found after its first 25,000 past the end of its defect list (memory it does not own); larmorx keeps every defect, in both modes, noted.
- **FS-1545**: mris_topo_fixer, when a defect lies inside a later one (the later defect's region, made simply connected, holds the earlier defect's vertices), prints -removing defect <j> (overlapping defect <i>) and should drop only defect j; unless j is the first defect, it drops every defect, so no defect is corrected and the surface keeps its topology (an empty <hemi>.defects); larmorx keeps the other defects by default (rule A), noted; reproduce: every defect dropped.
- **FS-1546**: mris_topo_fixer, when it finds no face across an edge of the corrected patch where it expects one (fn1=-1 in defect- should not happen, or ... in source-), takes the normal of the other surface's face that has the same number as the face itself (an unrelated face, or one past that surface's faces); larmorx takes the face's own normal by default (rule A), noted; reproduce: the other surface's face when it has one.
- **FS-1547**: mris_topo_fixer's search for a loop to cut grows a front over the patch's faces and, when the front closes round a region, takes that region's faces in at once; a face taken in that way gets no way back to the front's start, so a loop traced back through it follows whatever its record held: an earlier search's number, or, in the first search of a cut, unset memory (the result can then differ from build to build, and the search can go round for ever); larmorx gives such a face its way back through the region by default (rule A), noted when a loop runs through one; reproduce: the earlier search's number, 0 for unset memory, and no loop where the search would never end.
- **FS-1548**: mris_topo_fixer orders a loop's faces one after the other; when the loop is not one ring it prints e and leaves the end of the ordered list unset (memory never written), so the cut that follows uses arbitrary face numbers (and usually fails); larmorx tries another loop by default (rule A), noted; reproduce: face 0 in the unset places.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
