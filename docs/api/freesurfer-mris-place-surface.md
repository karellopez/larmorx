<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_place_surface.toml: edit that. -->
# mris_place_surface (the surfaces of the cortex placed: white and pial)

`lx.freesurfer.mris_place_surface` (command line `larmorx freesurfer mris_place_surface`) is FreeSurfer 8.2.0's `mris_place_surface`. Moves a surface to where the gray matter begins (`white`) or ends (`pial`) in the image.

For each vertex the place along its normal is looked for where the image changes most from white to gray matter, or from gray matter
to what lies outside; then all vertices are moved towards these places together, held by their neighbours, without passing through each
other. Four times over, from a coarse look to a fine one. Vertices where there is no cortex (the midline, the basal ganglia) can be told to
stay.

recon-all places with it the white surface twice (`?h.white.preaparc`, `?h.white`) and the outer one (`?h.pial.T1`), and measures them:
`thickness`, `curv_map` and `area_map` are its small modes, which do that alone and need none of the other arguments. A placement needs
`white` or `pial`, `lh` or `rh`, `surface`, `invol`, `seg`, `wm` and `adgws_in`.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-place-surface.md).

It has **a clean room** too (`crates/larmorx-fs-surfaces`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_place_surface.md`](../../specs/mris_place_surface.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-surfaces/PROVENANCE.md); [the record](../validation/freesurfer-place.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

It places the white surfaces (`white.preaparc`, `white`) and the outer one (`pial.T1`, and `pial.T2` or `pial.FLAIR` with a second image), and measures
finished surfaces (`curv_map`, `area_map`, `thickness`), also with the options of version 8's stream, of a longitudinal time point, of lesions and of
strongly myelinated cortex.

**The same bits**: every coordinate, value and line of recon-all's calls on the recorded heads, the classic stream's and version 8's, for any
number of threads. FreeSurfer's own surfaces move by 0.14 mm when one last digit of the image changes, so nothing less would show a mistake.

**Speed**, a quiet machine, the whole program for one hemisphere of ds000005's head, FreeSurfer on the same number of threads: `white.preaparc` 5.8 s on one
thread and 1.2 s on eight (FreeSurfer: 146 and 95), `white` 3.9 and 0.8 s (115 and 66), `pial.T1` 6.3 and 1.2 s (131 and 76). Which triangles could
meet in a step is known from their boxes before anything moves; what becomes of a vertex is worked out from who comes before it, on any thread; the image
along a vertex's normal is read once, and a comparison that a bound decides is not made.

It has every option. Three things are other than FreeSurfer's, each only in what is printed: `--debug-vertex` is taken and nothing is told about the vertex;
with `reproduce`, a segmentation of 64-bit numbers (a MINC file of whole numbers) does not bring FreeSurfer's error message for every place looked at, and
a NRRD volume to place the surface in ends the program with FreeSurfer's error and status, but earlier.

## Python

`lx.freesurfer.mris_place_surface(surface=None, output=None, *, white=False, pial=False, lh=False, rh=False, invol=None, wm=None, seg=None, adgws_in=None, aparc=None, nsmooth=None, smooth_after_rip=False, repulse_surf=None, white_surf=None, pin_medial_wall=None, blend_surf=None, mmvol=None, mm_min_inside=None, mm_max_inside=None, mm_min_outside=None, mm_max_outside=None, restore_255=False, no_intensity_proc=False, fill_lat_vents=None, stopmask=None, cover_seg=None, max_cbv_dist=None, first_peak_d1=None, first_peak_d2=None, neg_sign=False, cbv_zero=None, alt_border_low=None, white_border_hi=None, white_border_low=None, white_border_low_factor=None, white_inside_hi=None, white_outside_hi=None, white_outside_low=None, pial_border_hi=None, pial_border_low=None, pial_inside_hi=None, pial_outside_hi=None, pial_outside_low=None, rip_label=None, rip_overlay=None, rip_surf=None, rip_midline=None, rip_bg=None, rip_bg_lof=None, rip_bg_no_annot=False, rip_freeze=None, rip_lesion=None, rip_wmsa=None, no_rip=False, rip_projection=None, intensity=None, curv=None, spring=None, tspring=None, nspring=None, repulse=None, surf_repulse=None, hinge=None, spring_nzr=None, location=None, location_mov_len=None, n_averages=None, subiters=None, shrink=None, target_points=None, target_points_used=False, target_vertices=False, target_mask=False, target_vectors=False, target_patch=False, prepared=False, prepared_only=False, adgws_out=False, ripflag=False, local_max=False, target=False, thickness=None, curv_map=None, area_map=None, fit=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_place_surface(
    "surf/lh.orig", "surf/lh.white.preaparc", white=True, lh=True, adgws_in="surf/autodet.gw.stats.lh.dat",
    invol="mri/brain.finalsurfs.mgz", wm="mri/wm.mgz", seg="mri/aseg.presurf.mgz", nsmooth=5, n_threads=4, subjects_dir="derivatives/freesurfer")
r = lx.freesurfer.mris_place_surface(thickness=("surf/lh.white", "surf/lh.pial", 20, 5))
r.thickness                                                          # mm, one value a vertex
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisPlaceSurfaceResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` | The placed surface. |
| `target_points_used` | `Path` or `None` | The points used in the end. |
| `target_vertices` | `Path` or `None` | The vertices they pull. |
| `target_mask` | `np.ndarray` or `Path` or `None` | These vertices as a mask. |
| `target_vectors` | `Path` or `None` | Lines from the vertices to the points, a file of tracts. |
| `target_patch` | `Path` or `None` | The part of the surface around these vertices. |
| `prepared` | `Image` or `Path` or `None` | The image after its preparation. |
| `prepared_only` | `Image` or `Path` or `None` | The same, and nothing else. |
| `adgws_out` | `Path` or `None` | The intensities of the tissues that were used. |
| `ripflag` | `np.ndarray` or `Path` or `None` | The vertices that stayed (1). |
| `local_max` | `np.ndarray` or `Path` or `None` | The vertices whose place is a strongest change of the image (1). |
| `target` | `Surface` or `Path` or `None` | The places found, as a surface. |
| `thickness` | `np.ndarray` or `Path` or `None` | Measures the cortex's thickness, and nothing else: the white surface, the outer one, how many rings of neighbours the nearest vertex is looked for in (recon-all: 20), and the largest thickness (5 mm). |
| `curv_map` | `np.ndarray` or `Path` or `None` | Measures a surface's mean curvature, and nothing else: the surface, over how many rings of neighbours (2), averaged how many times (10). |
| `area_map` | `np.ndarray` or `Path` or `None` | Measures the area at each vertex, and nothing else: the surface. |
| `fit` | `Surface` or `Path` or `None` | Moves a surface by four weights alone (location, hinge, spring_nzr, repulse), so many times: the surface, a volume whose voxel size counts, a surface that is not read, the weights, the times. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_place_surface [options]`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_place_surface` | Python | Meaning |
|---|---|---|
| `--i` | `surface` | The surface to start from. |
| `--o` | `output` | The placed surface. Without a name it comes back in memory. |
| `--white` | `white=True` | Places the border between white and gray matter. |
| `--pial` | `pial=True` | Places the outer border of the gray matter. |
| `--lh` | `lh=True` | The left hemisphere. |
| `--rh` | `rh=True` | The right hemisphere. |
| `--invol` | `invol` | The image, with white matter at 110 (`brain.finalsurfs.mgz`). |
| `--wm` | `wm` | The segmentation of the white matter (`wm.mgz`). |
| `--seg` | `seg` | The segmentation of the brain (`aseg.presurf.mgz`). |
| `--adgws-in`, `--adgws` | `adgws_in` | What the intensities of the tissues are, a file of `mris_autodet_gwstats`. |
| `--aparc` | `aparc` | The regions of the cortex, which help to find where there is none. |
| `--nsmooth` | `nsmooth` | Smooths the surface so many times first (0). |
| `--smooth-after-rip` | `smooth_after_rip=True` | Does so after the vertices that stay are chosen. |
| `--repulse-surf` | `repulse_surf` | A surface to keep away from: the white one, for the outer one. |
| `--white-surf` | `white_surf` | The white surface, for `pin_medial_wall` and `mmvol`. |
| `--pin-medial-wall` | `pin_medial_wall` | The label of the cortex: every vertex outside it gets the white surface's place at the end. |
| `--blend-surf` | `blend_surf` | Starts from a mixture: this part of that surface, the rest of `surface`. |
| `--mmvol` | `mmvol` | A second image in register with the first, and its kind (`t2` or `flair`), for the outer surface. |
| `--mm_min_inside` | `mm_min_inside` | The second image: the smallest intensity inside the outer surface. |
| `--mm_max_inside` | `mm_max_inside` | The largest inside. |
| `--mm_min_outside` | `mm_min_outside` | The smallest outside. |
| `--mm_max_outside` | `mm_max_outside` | The largest outside. |
| `--restore-255` | `restore_255=True` | The image's voxels of 255 become 110, for the white surface. |
| `--no-intensity-proc` | `no_intensity_proc=True` | The image is taken as it is; else the bright voxels outside the white matter are taken out. |
| `--fill-lat-vents` | `fill_lat_vents` | Fills the lateral ventricles, and the white matter so many mm around them, with 110. |
| `--stopmask` | `stopmask` | The search does not go into this mask. |
| `--cover-seg`, `--cover_seg` | `cover_seg` | Covers this segmentation instead of looking at the image. |
| `--max-cbv-dist` | `max_cbv_dist` | How far from the surface a vertex's place is looked for (5 mm). |
| `--first-peak-d1`; `--no-first-peak-d1` | `first_peak_d1=True`; `False` | Takes the first strong change of the image instead of the strongest. |
| `--first-peak-d2`; `--no-first-peak-d2` | `first_peak_d2=True`; `False` | The same with the change of the change. |
| `--neg-sign` | `neg_sign=True` | The image is dark in the white matter and bright outside. |
| `--cbv-zero`; `--no-cbv-zero` | `cbv_zero=True`; `False` | Looks for where the image is 0. |
| `--alt-border-low` | `alt_border_low` | Another lower limit of the border's intensity in this label, between white (0) and gray matter (1). |
| `--white_border_hi` | `white_border_hi` | The highest intensity of the white surface's border; this limit and the next ones in place of `adgws_in`'s. |
| `--white_border_low` | `white_border_low` | Its lowest. |
| `--white_border_low_factor` | `white_border_low_factor` | Its lowest, as a part of the way from white (0) to gray matter (1). |
| `--white_inside_hi` | `white_inside_hi` | The highest intensity inside it. |
| `--white_outside_hi` | `white_outside_hi` | The highest outside it. |
| `--white_outside_low` | `white_outside_low` | The lowest outside it. |
| `--pial_border_hi` | `pial_border_hi` | The highest intensity of the outer surface's border. |
| `--pial_border_low` | `pial_border_low` | Its lowest. |
| `--pial_inside_hi` | `pial_inside_hi` | The highest inside it. |
| `--pial_outside_hi` | `pial_outside_hi` | The highest outside it. |
| `--pial_outside_low` | `pial_outside_low` | The lowest outside it. |
| `--rip-label` | `rip_label` | Only the vertices of this label move. |
| `--rip-overlay` | `rip_overlay` | The vertices with 0.5 or more here stay. |
| `--rip-surf` | `rip_surf` | The surface on which the vertices that stay are looked for (`surface`). |
| `--rip-midline`; `--no-rip-midline` | `rip_midline=True`; `False` | The vertices beside the midline stay (they do, but with `rip_label`). |
| `--rip-bg`; `--no-rip-bg` | `rip_bg=True`; `False` | The vertices beside the basal ganglia stay. |
| `--rip-bg-lof`; `--no-rip-bg-lof` | `rip_bg_lof=True`; `False` | Those of the lateral orbitofrontal region too. |
| `--rip-bg-no-annot` | `rip_bg_no_annot=True` | Wherever they lie, without `aparc`. |
| `--rip-freeze`; `--no-rip-freeze` | `rip_freeze=True`; `False` | The vertices beside voxels of 247 in the segmentation stay (they do). |
| `--rip-lesion`; `--no-rip-lesion` | `rip_lesion=True`; `False` | Those beside lesions (25 and 57) stay. |
| `--rip-wmsa`; `--no-rip-wmsa` | `rip_wmsa=True`; `False` | Those beside abnormal white matter (77, 78 and 79) stay. |
| `--no-rip` | `no_rip=True` | Every vertex moves. |
| `--rip-projection` | `rip_projection` | Where along the normal the segmentation is looked at: from, to and step (-2, 2 and 0.5 mm). |
| `--intensity` | `intensity` | The weight of the pull towards the place found (0.2). |
| `--curv` | `curv` | The weight of a smooth curvature (1). |
| `--spring` | `spring` | The weight of springs between neighbours (0). |
| `--tspring` | `tspring` | The weight of the springs' part along the surface (0.3). |
| `--nspring` | `nspring` | The weight of their part along the normal (0.3). |
| `--repulse` | `repulse` | The weight of the push between vertices that come close (5, white). |
| `--surf-repulse` | `surf_repulse` | The weight of the push away from `repulse_surf` (5, outer). |
| `--hinge` | `hinge` | The weight of flat angles between triangles (0). |
| `--spring_nzr` | `spring_nzr` | The weight of edges of one length (0). |
| `--location` | `location` | The weight of a pull towards the place itself, not its intensity (0). |
| `--location-mov-len` | `location_mov_len` | How far one step of that pull goes. |
| `--n_averages` | `n_averages` | Over how many neighbours the movement is averaged at first (4, white; 16, outer). |
| `--subiters` | `subiters` | How often the surface is moved for the places found once (1). |
| `--shrink` | `shrink` | Shrinks the triangles larger than the mean by so many standard deviations first. |
| `--tps` | `target_points` | Points to pass through: a weight, a file of points, over how many neighbours, holes filled or not (1 or 0), left out by the angle or not, the angle, by the distance or not, the distance. |
| `--tps-targetpointset` | `target_points_used` | The points used in the end. |
| `--tps-vertexpointset` | `target_vertices` | The vertices they pull. |
| `--tps-mask` | `target_mask` | These vertices as a mask. `True`: in memory. |
| `--tps-vector` | `target_vectors` | Lines from the vertices to the points, a file of tracts. |
| `--tps-patch` | `target_patch` | The part of the surface around these vertices. |
| `--outvol` | `prepared` | The image after its preparation. `True`: in memory. |
| `--outvol-only` | `prepared_only` | The same, and nothing else. `True`: in memory. |
| `--adgws-out` | `adgws_out` | The intensities of the tissues that were used. |
| `--ripflag-out` | `ripflag` | The vertices that stayed (1). `True`: in memory. |
| `--local-max` | `local_max` | The vertices whose place is a strongest change of the image (1). `True`: in memory. |
| `--target` | `target` | The places found, as a surface. `True`: in memory. |
| `--thickness` | `thickness` | Measures the cortex's thickness, and nothing else: the white surface, the outer one, how many rings of neighbours the nearest vertex is looked for in (recon-all: 20), and the largest thickness (5 mm). With a file's name as one value more it is written there, else it comes back in memory. |
| `--curv-map` | `curv_map` | Measures a surface's mean curvature, and nothing else: the surface, over how many rings of neighbours (2), averaged how many times (10). With a file's name as one value more it is written there, else it comes back in memory. |
| `--area-map` | `area_map` | Measures the area at each vertex, and nothing else: the surface. With a file's name as one value more it is written there, else it comes back in memory. |
| `--fit` | `fit` | Moves a surface by four weights alone (location, hinge, spring_nzr, repulse), so many times: the surface, a volume whose voxel size counts, a surface that is not read, the weights, the times. With a file's name as one value more it is written there, else it comes back in memory. |
| `--threads`, `--nthreads`, `--max-threads`, `--max-threads-1`, `--max-threads-minus-1` | `n_threads` | |
| `--sd` | `subjects_dir` | |
| `--s` | | The files by their names in a subject's folder: name them. |
| `--segvolname`, `--involname`, `--use-aparc` | | Names for `--s`. |
| `--no-seg`, `--no-pin-medial-wall` | | Take back an option given before. |
| `--mm-refine`, `--mm-weights`, `--mm-min-p-grey` | | A trial of FreeSurfer's with several images, each with its kind: use the command line. |
| `--debug`, `--debug-vertex`, `--tps-debug`, `--checkopts`, `--nocheckopts` | | What the program says or checks while it runs. |
| `--help`, `--version` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_place_surface`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-604**: the surface library's cached conversion from a surface's tkregister RAS to a volume's voxels (MRISsurfaceRASToVoxelCached and the maps MRISfillInterior uses; the ribbon and shell volumes, mris_volmask, mris_place_surface, mri_surf2volseg) keeps the matrix it made for an earlier call while the new volume's header compares equal: a second surface whose volume geometry differs, a volume of another extent whose header was copied from the first (its centre voxel elsewhere) or one differing by less than 1.2e-7 in a header value gets the earlier matrix, so its points land in other voxels.
- **FS-606**: the surface shell and interior volumes (MRISshell, MRISfillInterior; mris_volmask's ribbon, mris_place_surface, mri_surf2volseg) draw nothing for a face whose first two corners are at one point (the face is a segment, or a point when all three coincide); its edges are drawn by the neighbouring faces of a closed surface.
- **FS-607**: the bounding volume (MRISmakeBoundingVolume; mris_place_surface's T2 and FLAIR steps) of a surface whose bounding box spans more than 2^31 voxels of the surface's volume geometry gets a garbage extent (an integer overflow).
- **FS-608**: the interior of a surface (MRISfillInterior; mris_place_surface, mri_surf2volseg, mris_volmask's callers) in a given volume that the surface does not cross (no voxel of its shell inside the volume) ends the program with the misleading messages 'volume size must be greater than 0 in every dimension' and 'could not allocate memory for -999996 slices'.
- **FS-909**: the surface hash table of faces (mrisMarkIntersections, the intersection removal of mris_fix_topology, mris_place_surface, mris_remesh and mris_remove_intersection, the self-intersection tests) given a resolution that is not above 0, or a surface coordinate that is not finite or so far from the origin that its voxel number passes the int range, stores the faces in the table's first bucket and looks them up nowhere: intersections are missed without a word; a closest-vertex or closest-face search from a point that is not finite or that far finds nothing.
- **FS-917**: ripping a surface's vertices by a label (MRISripLabel, MRISripNotLabel: mris_place_surface's label option) writes outside the surface's vertices for a label point that names no vertex (-1, a volume label's points) or a vertex beyond the surface's.
- **FS-997**: the closest-vertex search of the surface hash table within one voxel (MHTfindClosestVertexNoXYZ: mri_surf2volseg, mri_vol2surf, mri_label2label, mris_ca_label, mris_place_surface, mris_register) returns no vertex (-1, at 1000 mm) for a point with no vertex within one voxel of the table, although its description promises a full search then; the programs take that answer as far from the surface, so it is kept.
- **FS-1011**: sampling a surface's coordinates at a point through its canonical (spherical) positions (MRISsampleFaceCoordsCanonical and the sampled energies of the surface deformation: mris_expand, mris_inflate, mris_place_surface, mris_register, mris_sphere) crashes the program when the point has no face within 1,000 mm (a point that is not finite, a face table without faces).
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-1233**: finding bright voxels outside the white matter (MRIfindBrightNonWM) with a T1 or white-matter volume that is not of bytes (mris_make_surfaces' T1, mris_place_surface's --invol and --wm) reads both, and writes and dilates its labels, as the bytes of the volumes' rows: the labels land on other voxels or are lost (a float T1 never shows a bright voxel); larmorx takes the T1's values as bytes (FS-802) and the white matter's values, and writes the labels (100, 130) in the T1's type.
- **FS-1140**: mris_place_surface prints its working folder from a buffer of 2,000 bytes: a longer name does not fit, and memory contents follow cd; larmorx prints the whole name by default, noted (reproduce: nothing after cd).
- **FS-1235**: mris_place_surface --rip-projection with a step of 0 or less never ends (the search along a normal does not advance); larmorx ends with an error, in both modes (rule B).
- **FS-1464**: mris_place_surface --fill-lat-vents takes a neighbourhood (1 faces, 2 edges, 3 corners) for its growth and never uses it: the growth is always over the faces; larmorx uses the one given by default (rule A), noted when it is not 1 (reproduce: the faces).
- **FS-1478**: mris_place_surface --adgws-in reads the 40 statistics by their order without checking them: a file cut short, or of another kind, leaves the rest at 0 (the surfaces' intensity limits among them) and the placement goes on; larmorx ends with an error naming the count by default (rule B).
- **FS-1479**: a label given to mris_place_surface --alt-border-low with a vertex number the surface does not have is written outside its map (memory); larmorx leaves such points out, in both modes, noted.
- **FS-1480**: mris_place_surface adds its segmentation numbers to a list of 100 again at every scale: with more scales (--n_averages) and --rip-wmsa or --rip-lesion it writes past the list (memory); larmorx keeps them all, in both modes, noted (a number met twice changes nothing).
- **FS-1549**: mris_place_surface's midline freeze never freezes a vertex of the entorhinal cortex; with an annotation whose colour table has no entorhinal (another parcellation than Desikan-Killiany's), it takes every vertex whose colour the table does not hold for entorhinal and never freezes those; larmorx freezes them by default (rule A), noted (reproduce: FreeSurfer's).
- **FS-1550**: mris_place_surface's midline freeze keeps the frozen clusters that are at least 60 % unknown; with an annotation whose colour table has no unknown it compares the vertices with a colour never written (memory); larmorx counts only the vertices without a colour as unknown, in both modes, noted.
- **FS-1551**: mris_place_surface's search for the target intensity keeps its samples along a vertex's normal, one every 0.1 mm, in arrays of 1,000: a search over more than 100 mm (a very large --max-cbv-dist) writes past them (memory); larmorx keeps them all, in both modes, noted.
- **FS-1552**: mris_place_surface --first-peak-d2 keeps a peak of the second difference only when the sample after the peak's window is not 0, and that sample can be one past the last: it is then what an earlier vertex left in the array, or memory never written, so FreeSurfer's targets can change with the number of threads and from run to run (one vertex of a small surface in either case, and some 80 of its 866 vertices once the targets are averaged); larmorx takes such a peak by default (rule A), noted (reproduce: the sample the array holds in a run on one thread, 0 where none was written).
- **FS-1553**: some options of mris_place_surface (--mm-min-p-grey, --mm-refine, --location-mov-len, --n_averages, --subiters, --shrink) are not checked for their values: given last, FreeSurfer reads a missing argument and crashes (status 139); larmorx ends with an error naming the option by default (status 1).
- **FS-1554**: a number of mris_place_surface's --curv-map (the averages), --thickness (the neighbourhood, the maximum), --fit (the iterations) or --location-mov-len that does not read as a number is used unset (memory contents); larmorx ends with an error by default (rule B); reproduce: 0.
- **FS-1555**: mris_place_surface takes the white surface's lowest border intensity from its factor between the gray and white means (1 by default: the gray mean): the value --white_border_low gives is never used, and without a statistics file (--adgws-in) the limit is 0 instead of the one it has just computed, a given --white_border_low_factor being replaced too; larmorx uses the given value, the given factor and the computed limit by default (rule A), noted when they differ (reproduce: FreeSurfer's).
- **FS-1556**: mris_place_surface passes over --outvol, --outvol-only and --fill-lat-vents when the intensity volume is not preprocessed (no --wm, or --no-intensity-proc after it): no volume is written and --outvol-only places the surface; larmorx ends with an error by default (rule B).
- **FS-1557**: mris_place_surface --fill-lat-vents writes two working volumes, bin0.mgz and bin.mgz, into the current folder (a leftover of its development), over any file of that name; larmorx does not write them by default (reproduce: written).
- **FS-1558**: mris_place_surface ends with status 0 when a second output (--ripflag-out, --local-max, --target, the --tps files), or --fit's surface, cannot be written; larmorx ends with status 1 after the writer's messages by default (reproduce: 0).
- **FS-1559**: mris_place_surface does not check that it was given an input volume (--invol) and a hemisphere (--lh or --rh): without the first, or without the second where the midline is frozen, it crashes (status 139); larmorx ends with an error by default (status 1).
- **FS-1560**: a path of 2,000 bytes or more that mris_place_surface makes from --s does not fit its buffer: the official build aborts (*** buffer overflow detected ***, status 134); larmorx keeps the whole path by default, noted.
- **FS-1860**: mris_place_surface --shrink reads as many faces of a vertex as it has neighbours: at a surface's open edge a vertex has one more neighbour than faces, and FreeSurfer reads past its list (memory); larmorx takes the vertex's own faces, in both modes, noted.
- **FS-1863**: mris_place_surface --location-mov-len has no effect in FreeSurfer: the force towards the target locations keeps its own longest step, 0.25 mm; larmorx uses the length given by default (reproduce: 0.25), noted.
- **FS-1865**: mris_place_surface --cover-seg frees the volume the surface is then positioned on, except for a pial surface with --wm: FreeSurfer crashes or ends with an error of memory contents; larmorx keeps the volume by default (reproduce: status 139 at the first positioning), noted.
- **FS-1866**: mris_place_surface prints the weights --repulse and --surf-repulse give and then places the white surface with 5 and 0 all the same, and the pial one with 5 for --surf-repulse 0; larmorx uses the weights given by default (reproduce: FreeSurfer's), noted.
- **FS-1867**: mris_place_surface with --hinge or --spring_nzr (and --fit): an edge without length or a face without area gives its vertices no number for a gradient (the cost printed is -nan), and they stay where they are while the others move; kept in both modes, noted.
- **FS-1868**: mris_place_surface --fit goes on without the input surface or the volume when one does not read, and crashes (status 139); larmorx ends with status 1 after the reader's messages by default (reproduce: status 139).
- **FS-1869**: mris_place_surface --fit never reads the target surface it is given: the location's force pulls each vertex back to where it started; kept in both modes (an unfinished option of FreeSurfer's), noted.
- **FS-1870**: mris_place_surface --tps with a file that is not JSON, or whose points, coordinates or vox2ras are not what they must be, ends with an uncaught exception (an abort, status 134), for the coordinates only at the first positioning; larmorx ends with an error naming what is wrong and status 1 by default (reproduce: status 134).
- **FS-1871**: mris_place_surface --tps pulls the neighbours of the vertex nearest to each point; when another vertex becomes the nearest one while the surface moves, FreeSurfer goes on pulling the neighbours of the first one; larmorx those of the vertex nearest now by default (reproduce: as FreeSurfer), noted.
- **FS-1872**: mris_place_surface --tps crashes (status 139) with a weight below 0, and when it writes --tps-vector for points in the surface's own coordinates (tkreg) or --tps-mask, --tps-vector or --tps-patch with a weight of 0; larmorx writes these files by default and refuses a weight below 0 (reproduce: status 139).
- **FS-1873**: mris_place_surface --tps with a point farther than 10 m from every vertex (or a surface with every vertex frozen) pulls the vertex -1, in memory it does not own, and aborts in the end (status 134); larmorx ends with an error by default (status 1; reproduce: status 134 at the first positioning).
- **FS-1874**: mris_place_surface --mmvol: where a limit of the cortex's intensities lies below the darkest one within 7 mm of a vertex (or no cortex is that near), FreeSurfer reads the number before its histogram's list, which holds the list's size: 0, or a number next to it; larmorx takes the same number, in both modes, noted.
- **FS-1875**: mris_place_surface --mmvol does not check that it was given a segmentation (--seg), that the volumes are of the same size and that the T2 or FLAIR volume is of bytes, shorts or floats: it crashes (status 139) or reads outside them; larmorx ends with an error by default (status 1).
- **FS-1876**: mris_place_surface --mmvol with a FLAIR volume fits a Gaussian to the intensities around each vertex that nothing reads; where the histogram ends before the fit's search does, it reads memory past the lists and, by what that memory holds, may crash or never end (seen on a small synthetic head: 13 of 20 identical runs); larmorx does not make that fit, in both modes.
- **FS-1877**: mris_place_surface --mm-refine does not check that it was given a segmentation (--seg), that every volume was read and that they are of the input volume's size: it crashes (status 139) or reads outside them; larmorx ends with an error by default (status 1).
- **FS-1878**: mris_place_surface --mm-refine keeps the labels, the white matter and the vessels along each vertex's normal in lists it does not clear: a vertex's search that looks past what was read for it finds there what the vertices before it left; larmorx finds nothing there by default (reproduce: FreeSurfer's), noted.
- **FS-1879**: mris_place_surface --mm-refine freezes a vertex when another fold lies just ahead of it, looking only at the vertices not frozen so far: of two folds that touch, the one whose vertices come first in the surface is frozen and the other moves; kept in both modes, noted.
- **FS-1880**: mris_place_surface --mm-refine prints, for each volume, the two numbers before a list (the line ` ah <x> 0`): what the memory there holds, a number next to 0 that changes with what the program did before; larmorx prints the one the list's size gives, in both modes.
- **FS-1881**: mris_place_surface --mm-refine compares an intensity with the cortex around a vertex by exp(-d^2 / (2 s)), s the standard deviation where the variance belongs, so the likeness falls off much faster than the intensities' spread says; kept in both modes (its threshold, --mm-min-p-grey, was chosen with it).
- **FS-2195**: mris_place_surface --mmvol with --intensity above 0 takes the vertices' target values from the second volume and pulls the first volume's intensities towards them: one image against the other's values; kept in both modes, noted (recon-all gives the weight 0 with a second volume).
- **FS-2250**: mris_place_surface --area-map ends with status 0 when its map cannot be written (--curv-map and --thickness end with 1); larmorx ends with status 1 by default (reproduce: 0).
- **FS-2251**: mris_place_surface --rip-overlay does not check that the overlay holds a value for every vertex: a smaller one is read past its end (memory); larmorx ends with an error, in both modes, noted.
- **FS-2252**: mris_place_surface --spring_nzr crashes (status 139) before the first scale when no edge has all four corners free (every vertex frozen, on a small surface); larmorx takes the mean length of all edges for the resting one by default (reproduce: status 139).
- **FS-2253**: mris_place_surface --rip-label takes the vertices of faces that still cross for vertices of the label when the input surface's crossings could not all be removed: outside the label they stay free (for the first scale with --rip-midline of a white surface, for all of them otherwise); larmorx freezes them by default.
- **FS-2254**: mris_place_surface --mmvol: where the search from a vertex passes the end of the volume, FreeSurfer reads the label of another voxel (past a row's end the next row's first), and past the last voxel of all what lies in memory; larmorx finds no label there by default (reproduce: FreeSurfer's voxel, 0 past the last), noted.
- **FS-2196**: mris_place_surface --tps-vector writes scanner millimetres where a TrackVis file holds voxels, and a header without a matrix, version and size: other readers refuse the file, and with voxels other than 1 mm the lines stand beside the surface; larmorx writes a file of version 2 that every reader places alike by default (reproduce: FreeSurfer's bytes), noted.
- **FS-2255**: mris_place_surface without --adgws-in detects the intensities' statistics after its options are read, so the limits given one by one (--white_border_hi and the nine others) are lost without a word; larmorx keeps the given ones by default (reproduce: lost), noted.
- **FS-2256**: mris_place_surface --tps crashes (status 139) with 0 rings or fewer around the vertices nearest to a point; larmorx pulls those vertices alone by default (reproduce: status 139), noted.
- **FS-2257**: mris_place_surface --shrink with a limit so near the faces' mean area that they cannot all lie below it (0 deviations) shrinks one face after another and never ends; larmorx stops after 1,000 times as many as the surface has faces, in both modes, noted.
- **FS-2258**: mris_place_surface --s takes the subject's own intensity volume, white matter, segmentation and parcellation in place of those --invol, --wm, --seg and --aparc name, without a word, but for the surface of --rip-surf, which gets the parcellation --aparc names or none; larmorx uses the files given by default, the subject's own where none is, for both surfaces (reproduce: FreeSurfer's), noted.
- **FS-2259**: mris_place_surface --shrink with every face beside a frozen vertex (--mm-refine freezes them all where the surface lies on the white one) takes the mean area of no face, 0, for its limit, draws the whole surface to points and crashes (status 139); larmorx shrinks nothing by default (reproduce: status 139), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
