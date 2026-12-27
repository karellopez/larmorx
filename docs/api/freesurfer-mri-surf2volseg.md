<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mri_surf2volseg.toml: edit that. -->
# mri_surf2volseg (a segmentation completed by the surfaces and the regions of the cortex)

`lx.freesurfer.mri_surf2volseg` (command line `larmorx freesurfer mri_surf2volseg`) is FreeSurfer 8.2.0's `mri_surf2volseg`. Gives the voxels of a segmentation the regions of the cortex, or of the white matter beneath it, from the surfaces.

Each voxel of the cortex takes the region of the surface's vertex that lies nearest (`label_cortex`), and each of the white matter that of the
region above it, up to 5 mm away (`label_wm`). `fix_presurf_with_ribbon` makes the segmentation agree with the surfaces first.

recon-all runs it five times a head: `aseg.mgz`, `aparc+aseg.mgz` and its two like, and `wmparc.mgz` are its results.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mri-surf2volseg.md).

It has **a clean room** too (`crates/larmorx-fs-measures`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mri_surf2volseg.md`](../../specs/mri_surf2volseg.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-measures/PROVENANCE.md); [the record](../validation/freesurfer-surf2volseg.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

Its volumes are FreeSurfer's: every voxel of recon-all's five calls on the recorded heads, and of every option; by default it differs only where a defect below
is corrected. The volume is the same for any number of threads.

**Speed.** FreeSurfer looks at every vertex within 16 mm of a voxel, and at every vertex of the surface when the nearest has the voxel on its wrong side. Here
the vertices are sorted into small cubes, a voxel sees those around it from the inside out, and begins with what its neighbour found. recon-all's calls on a
head, whole program, first estimates on a busy machine: the ribbon 0.6 s on one thread, 0.25 on four (FreeSurfer: 5); the cortex's regions 0.9 and 0.35
(FreeSurfer: 78); the white matter's 1.1 and 0.4 (FreeSurfer: 20). It holds 0.2 GB.

## Python

`lx.freesurfer.mri_surf2volseg(segmentation, output=None, *, label_cortex=False, label_wm=False, fix_presurf_with_ribbon=None, lh_white=None, lh_pial=None, lh_cortex_mask=None, lh_annot=None, rh_white=None, rh_pial=None, rh_cortex_mask=None, rh_annot=None, lh=False, rh=False, hypo_as_wm=None, rip_unknown=False, label_wm_unknown=None, wmparc_dmax=None, nhops=None, hashres=None, onto=None, ctab=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mri_surf2volseg(
    "mri/aseg.mgz", label_cortex=True, n_threads=4, subjects_dir="derivatives/freesurfer",
    lh_white="surf/lh.white", lh_pial="surf/lh.pial", lh_cortex_mask="label/lh.cortex.label", lh_annot=("label/lh.aparc.annot", 1000),
    rh_white="surf/rh.white", rh_pial="surf/rh.pial", rh_cortex_mask="label/rh.cortex.label", rh_annot=("label/rh.aparc.annot", 2000))
r.output.data                                                                                             # aparc+aseg.mgz's
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MriSurf2volsegResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Image` or `Path` | The completed segmentation. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mri_surf2volseg [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mri_surf2volseg` | Python | Meaning |
|---|---|---|
| `--i` | `segmentation` | The segmentation that is completed. |
| `--o` | `output` | The completed segmentation. Without a name it comes back in memory. |
| `--label-cortex` | `label_cortex=True` | Gives the cortex its regions. |
| `--label-wm` | `label_wm=True` | Gives the white matter the regions above it. |
| `--fix-presurf-with-ribbon` | `fix_presurf_with_ribbon` | Makes the segmentation agree with the surfaces, as `mris_volmask` drew them (`ribbon.mgz`). |
| `--lh-white` | `lh_white` | The left hemisphere's white surface. |
| `--lh-pial` | `lh_pial` | Its outer surface. |
| `--lh-cortex-mask` | `lh_cortex_mask` | Its cortex; the rest of the surface gives no region. |
| `--lh-annot` | `lh_annot` | Its regions, and the number added to theirs (1000 for the cortex, 3000 for the white matter). |
| `--rh-white` | `rh_white` | The right hemisphere's white surface. |
| `--rh-pial` | `rh_pial` | Its outer surface. |
| `--rh-cortex-mask` | `rh_cortex_mask` | Its cortex. |
| `--rh-annot` | `rh_annot` | Its regions, and the number added to theirs (2000, 4000). |
| `--lh` | `lh=True` | The left hemisphere alone. |
| `--rh` | `rh=True` | The right hemisphere alone. |
| `--hypo-as-wm`; `--no-hypo-as-wm` | `hypo_as_wm=True`; `False` | Dark spots of the white matter count as white matter (they do with `label_wm`). |
| `--rip-unknown` | `rip_unknown=True` | Leaves the vertices outside the cortex out of the search (they are, but with `fix_presurf_with_ribbon`). |
| `--label-wm-unknown` | `label_wm_unknown` | The numbers of white matter too far from the cortex, left and right (5001 and 5002). |
| `--wmparc-dmax` | `wmparc_dmax` | How far the regions reach into the white matter (5 mm). |
| `--nhops` | `nhops` | How many rings of neighbours vote for the region (5). |
| `--hashres` | `hashres` | The size of the cells the vertices are searched in (16 mm). |
| `--src` | `onto` | Writes the changed voxels into a copy of this volume. |
| `--ctab` | `ctab` | The table of names and colours put into the output (FreeSurfer's). |
| `--sd` | `subjects_dir` | |
| `--threads`, `--nthreads` | `n_threads` | |
| `--debug`, `--crs-test` | | Lines for looking at its work, and a single voxel. |
| `--help`, `--usage`, `--version`, `-h`, `-u` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mri_surf2volseg`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-604**: the surface library's cached conversion from a surface's tkregister RAS to a volume's voxels (MRISsurfaceRASToVoxelCached and the maps MRISfillInterior uses; the ribbon and shell volumes, mris_volmask, mris_place_surface, mri_surf2volseg) keeps the matrix it made for an earlier call while the new volume's header compares equal: a second surface whose volume geometry differs, a volume of another extent whose header was copied from the first (its centre voxel elsewhere) or one differing by less than 1.2e-7 in a header value gets the earlier matrix, so its points land in other voxels.
- **FS-606**: the surface shell and interior volumes (MRISshell, MRISfillInterior; mris_volmask's ribbon, mris_place_surface, mri_surf2volseg) draw nothing for a face whose first two corners are at one point (the face is a segment, or a point when all three coincide); its edges are drawn by the neighbouring faces of a closed surface.
- **FS-608**: the interior of a surface (MRISfillInterior; mris_place_surface, mri_surf2volseg, mris_volmask's callers) in a given volume that the surface does not cross (no voxel of its shell inside the volume) ends the program with the misleading messages 'volume size must be greater than 0 in every dimension' and 'could not allocate memory for -999996 slices'.
- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-1947**: mri_surf2volseg without --src crashes (signal 11) when its input segmentation cannot be read, after the reader's message; larmorx ends with status 1 by default (reproduce: status 139).
- **FS-1948**: mri_surf2volseg ends with status 0 when its output cannot be written, after the writer's messages; larmorx ends with status 1 by default (reproduce: status 0).
- **FS-1949**: mri_surf2volseg with a ribbon or a --src volume smaller than the segmentation, or a white and a pial surface of different numbers of vertices, reads and writes outside its memory; larmorx refuses them with a message and status 1 by default (reproduce: what lies outside taken as 0 or left out).
- **FS-1950**: mri_surf2volseg always prints 0 as its number of relabelled voxels (nrelabeled); larmorx prints the voxels whose label changed by default (reproduce: 0).
- **FS-1951**: mri_surf2volseg --lh or --rh with --label-cortex or --label-wm makes the other hemisphere's cortex unknown (0) and its white matter unlabelled (5001, 5002); larmorx leaves the hemisphere not asked for as it is by default (reproduce: made unknown).
- **FS-1952**: mri_surf2volseg's test of the side of the surface a voxel lies on divides by a length written wrongly (sqrt(dx^2 + dy^2 dz^2)): the side is right but for a voxel with the same x as its closest vertex and the same y or z, taken as on the right side always; larmorx uses the length by default (reproduce: as FreeSurfer).
- **FS-1953**: mri_surf2volseg --label-wm followed by --no-hypo-as-wm makes the white matter hypointensities unknown (0) instead of leaving them; larmorx leaves them by default (reproduce: made unknown).
- **FS-1954**: mri_surf2volseg --debug prints memory contents as the new angle of a voxel of the right hemisphere when no vertex has it on its right side, and as the hemisphere, surface and distance of a voxel that needs no search; larmorx prints nan and the last search's values (0 at first).
- **FS-2433**: mri_surf2volseg with a cortex mask (--lh-cortex-mask, --rh-cortex-mask) that has a point at a vertex the surface does not have writes outside its memory and crashes (signal 11); corrected: an error, status 1; reproduce: the crash.
- **FS-2434**: mri_surf2volseg with an annotation without a colour table, when FreeSurfer's own (Simple_surface_labels2009.txt) cannot be read, takes every region for unknown (0, 5001, 5002), with status 0 and a message for every colour looked up; corrected: an error, status 1; reproduce: as FreeSurfer.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
