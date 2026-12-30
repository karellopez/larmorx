<!-- Written by `python -m larmorx_validation wrappers` from validation/wrappers/freesurfer/mris_fix_topology.toml: edit that. -->
# mris_fix_topology (a surface of the cortex without holes and handles)

`lx.freesurfer.mris_fix_topology` (command line `larmorx freesurfer mris_fix_topology`) is FreeSurfer 8.2.0's `mris_fix_topology`. Removes the holes and handles of a hemisphere's first surface, so that it has the topology of a sphere.

A surface made from voxels has bridges between folds and holes through them, which the cortex has not. On the sphere (`?h.qsphere.nofix`)
they show as places covered more than once; each of these defects is cut out and closed again, by a search among many patches
(`genetic`) for the one that fits the brain's intensities and its neighbourhood best.

recon-all runs it once a hemisphere on the subject's folder; `?h.orig.premesh` is its result, the surface from which the white and
the outer surface are placed. A hemisphere takes half a minute to several minutes, by its defects.

It is in `main` and comes with the next release: 0.1.0rc1 does not have it.

## Ports

It has **a replica**, FreeSurfer's program translated to Rust, in the package `larmorx-freesurfer` (FreeSurfer's licence: research
use only; [licensing](../licensing.md)), which larmorx runs as a program of its own.
How it was compared with FreeSurfer's program: [the record](../validation/freesurfer-mris-fix-topology.md).

It has **a clean room** too (`crates/larmorx-fs-topology`, Apache-2.0), in `pip install larmorx`, written from
[`specs/mris_fix_topology.md`](../../specs/mris_fix_topology.md) and runs of FreeSurfer's program only
([PROVENANCE](../../crates/larmorx-fs-topology/PROVENANCE.md); [the record](../validation/freesurfer-fix-topology.md)).
`implementation="auto"` (the default) takes the replica where its package is installed, and the clean room everywhere else.

With `upstream_defects="reproduce"` it gives FreeSurfer's corrected surface bit for bit and its three defect files byte for byte: recon-all's call on
the twelve recorded hemispheres, every line of these runs too, and every option on small made subjects (a face of the sphere in more than 10,000
voxels too, which FreeSurfer's list has no room for: FS-911). By default it weighs an obtuse corner of a
face by its own angle where FreeSurfer takes it for a right one (FS-2207), which leads its search to other patches, as fit and as near to
FreeSurfer's as those of FreeSurfer's own runs with other seeds are to each other; and it draws the faces that still cut each other apart, which
FreeSurfer's file keeps (FS-1756): no two faces of the file cross. That moves few
vertices, all at the defects, but some of them far: with FreeSurfer's own patches 28 to 954 of a hemisphere, by about 1 mm on average and 15 mm at
most, and on eight of the twelve hemispheres not nearer to the edge the image shows. Its answer is the same for any number of threads.

**Speed**, first estimates on a busy machine: the twelve recorded hemispheres 4 to 25 s at 4 threads, where FreeSurfer takes 96 to 1,925 s at one,
the only number it uses in recon-all; one adult's hemisphere of 15 defects 11 to 14 s at 1 thread and 5 to 7 s at 4 (FreeSurfer 98 s); the slowest
recorded one, 78 defects of a head that moved, 25 s at 4 (FreeSurfer 1,925 s). Memory: 357 MiB on a recorded hemisphere (FreeSurfer 741).

Not there: the counts of FreeSurfer's own data structure that a variable of its environment prints (`FREESURFER_intersectDefectEdges_stats`).

## Python

`lx.freesurfer.mris_fix_topology(subject, hemisphere, *, genetic=False, seed=None, orig=None, sphere=None, inflated=None, out=None, defect_name=None, suffix=None, brain=None, wm=None, surf_folder=None, mgz=None, defects_only=False, correct_defect=None, smoothing=None, sphere_smooth=None, keep_intersections=False, intersect=None, write_inflated=False, add_vertices=None, genetic_search=False, optimize=False, random_patches=None, patches=None, generations=None, niters=None, weight_mri=None, weight_volume=None, weight_curv=None, weight_qcurv=None, volume_resolution=None, match=None, smooth_patch=None, select=None, eliminate=None, keep=None, ordering=None, edge_table=None, mappings=None, subjects_dir=None, n_threads=1, implementation="auto", rounding="auto", upstream_defects="fix")`

```python
import larmorx as lx

r = lx.freesurfer.mris_fix_topology("sub-01", "lh", genetic=True, seed=1234, sphere="qsphere.nofix",
                                    inflated="inflated.nofix", orig="orig.nofix", out="orig.premesh",
                                    subjects_dir="derivatives/freesurfer", n_threads=4)           # recon-all's call
lx.freesurfer.read_surface(r.output).vertices
```

Volumes are files (`.mgz`, `.mgh` and NIfTI are read as they are) or images in memory, surfaces files or `lx.freesurfer.Surface`, values
of vertices files or arrays, transforms files or 4 × 4 matrices between scanner coordinates. `lx.load` and `lx.save` read and write
`.mgz` and `.mgh` too. To follow FreeSurfer's own chain of files to the last bit, give files: an image in memory does not hold everything
that a file's header does.

It returns a `MrisFixTopologyResult`: an output that was given a name is its file's `Path`, one that was not is read into memory.

| Result | Type | What it is |
|---|---|---|
| `output` | `Surface` or `Path` or `None` | The corrected surface. |
| `defect_labels` | `np.ndarray` or `Path` or `None` | The number of the defect each vertex of the sphere belongs to, 0 for none. |
| `log`, `messages` | `str` | What the program printed on its two outputs. A corrected defect is a `larmorx.UpstreamDefectWarning`. |
| `implementation` | `larmorx.Implementation` | What ran, with its version and licence. |

## Options

`mris_fix_topology [options] <subject> <hemisphere>`

The command takes every option of FreeSurfer's program, spelled as its own. An argument has the option's name; one of a single letter has a word instead.

| `mris_fix_topology` | Python | Meaning |
|---|---|---|
| `-ga` | `genetic=True` | The search recon-all uses: patches that inherit from the best ones, generation after generation, with its settings. |
| `-seed` | `seed` | The seed of the random choices (recon-all: 1234); the clock without it. |
| `-orig` | `orig` | The surface that is corrected, by its name (`orig.nofix`). |
| `-sphere`, `-name` | `sphere` | Its sphere's name (`qsphere.nofix`). |
| `-inflated` | `inflated` | Its inflated surface's name (`inflated.nofix`). |
| `-out` | `out` | The corrected surface's name (`orig`). |
| `-defect` | `defect_name` | The first part of the defect files' names (`defect`). |
| `-suffix` | `suffix` | Added to the names of the outputs. |
| `-brain` | `brain` | The volume of the brain, by its name in the subject's `mri` (`brain`). |
| `-wm` | `wm` | The volume of the white matter, by its name (`wm`). |
| `-surf` | `surf_folder` | The folder of the surfaces in the subject's (`surf`). |
| `-mgz`; `-nomgz` | `mgz=True`; `False` | The volumes' names end in `.mgz` (they do). |
| `-diagonly` | `defects_only=True` | Finds the defects, writes their files and ends. |
| `-correct_defect` | `correct_defect` | Corrects this defect alone. |
| `-S` | `smoothing` | Smooths the corrected parts so many times (5; 0 with `genetic`). |
| `-sphere_smooth` | `sphere_smooth` | Smooths the sphere so many times first (5). |
| `-int` | `keep_intersections=True` | Leaves the faces that cross each other at the end. |
| `-intersect` | `intersect` | Says at the end whether faces cross (1), or not (0). |
| `-wi` | `write_inflated=True` | Also writes the corrected inflated surface, under the name of the one it read. |
| `-add`; `-noadd` | `add_vertices=True`; `False` | Adds vertices to large patches (it does; not with `genetic`). |
| `-genetic` | `genetic_search=True` | That search with the options below as they are. |
| `-optimize` | `optimize=True` | The settings of `genetic`, whatever the search. |
| `-random` | `random_patches` | Another search: so many patches at random. |
| `-patches` | `patches` | The patches of a generation (10). |
| `-generations` | `generations` | Generations without a better patch before a search ends (10). |
| `-niters` | `niters` | Ends a search after so many patches. |
| `-mri` | `weight_mri` | The weight of the intensities beside the surface (1). |
| `-unmri` | `weight_volume` | The weight of the intensities in a volume around it (1; 10 with `genetic`). |
| `-curv` | `weight_curv` | The weight of the angle to the neighbours (1). |
| `-qcurv` | `weight_qcurv` | The weight of the curvature (1). |
| `-vol` | `volume_resolution` | The voxels of that volume a millimetre (2 with `genetic`). |
| `-match` | `match` | Moves a patch to the border seen in the image (1), or not (0). |
| `-smooth` | `smooth_patch` | How a patch is smoothed: a way from 1 on, or not at all (0). |
| `-select` | `select` | Begins the search with patches the sphere suggests (1), or with any (0). |
| `-eliminate` | `eliminate` | Leaves out vertices that no good patch uses (1), or keeps them (0). |
| `-keep` | `keep` | Keeps every vertex of a defect before the search (1), or not (0). |
| `-variable` | `ordering` | How many vertices a patch keeps depends on the order they come in (1), or all are kept (0). |
| `-edge_table` | `edge_table` | Uses a table of the edges made in advance (1), or not (0). |
| `-mappings` | `mappings` | Tries several maps onto the sphere (not 0). |
| `<subject>` | `subject` | The subject's name in the folder of the subjects. |
| `<hemisphere>` | `hemisphere` | The hemisphere. |
| `-sdir` | `subjects_dir` | |
| `-openmp`, `-threads` | `n_threads` | |
| `-rusage` | | Read, and without an effect on anything. |
| `-verbose`, `-verbose_low`, `-warnings`, `-errors`, `-diag`, `-save`, `-movie`, `-V` | | What the program says, and files for looking at its work while it runs. |
| `-help`, `-usage`, `-version`, `-?`, `-H`, `-U` | | FreeSurfer's texts. |
| `SUBJECTS_DIR` | `subjects_dir` | The folder of the subjects. |
| `--n-threads`, `OMP_NUM_THREADS` | `n_threads` | The threads, 0 every processor; the result does not depend on it. |
| `--implementation`, `LARMORX_IMPLEMENTATION` | `implementation` | `auto`, `replica` or `clean-room`. |
| `--rounding`, `LARMORX_ROUNDING` | `rounding` | `auto`, `exact` or `original`: whose last bits the exponentials, sines and the like have ([architecture](../architecture.md)). |
| `--upstream-defects`, `LARMORX_UPSTREAM_DEFECTS` | `upstream_defects` | `fix` (default) or `reproduce`. |

## Defects of FreeSurfer's `mris_fix_topology`

What larmorx does about each, and FreeSurfer's behaviour with `upstream_defects="reproduce"`:

- **FS-626**: the normal-dot and principal-curvature distributions mris_fix_topology learns its retessellation from (mrisComputeNormalDotDistribution, mrisComputePrincipalCurvatureDistributions) accept histograms of too few bins: the normal-dot one divides its bin size by the bin count minus 2 (zero or negative below 3 bins; with one bin its largest dots are counted one past the last bin, outside its counts), a curvature histogram without bins counts every vertex one before its first bin (memory corrupted); every caller passes 100 bins.
- **FS-627**: the normal-dot distribution of mris_fix_topology (mrisComputeNormalDotDistribution) takes each edge's dot product with the vertex normal as dx nx + dy ny dz nz, a product where the sum dx nx + dy ny + dz nz is meant, so the histogram is not that of the edges' normal components; kept in both modes (measured on 345 defects of 16 recorded hemispheres: the sum finds other patches, not better ones), noted.
- **FS-628**: the principal-curvature distribution of mris_fix_topology (mrisComputePrincipalCurvatureDistributions) floors and normalises the first 100 x 100 voxels of its k1-k2 volume whatever the volume's size: a larger volume keeps its other voxels as raw counts outside the normalisation, and a smaller one, or one not of floats, is read and written outside its voxels (every caller passes 100 x 100 floats).
- **FS-909**: the surface hash table of faces (mrisMarkIntersections, the intersection removal of mris_fix_topology, mris_place_surface, mris_remesh and mris_remove_intersection, the self-intersection tests) given a resolution that is not above 0, or a surface coordinate that is not finite or so far from the origin that its voxel number passes the int range, stores the faces in the table's first bucket and looks them up nowhere: intersections are missed without a word; a closest-vertex or closest-face search from a point that is not finite or that far finds nothing.
- **FS-996**: the soap-bubble smoothing of a surface's positions (MRISsoapBubbleVertexPositions: mris_fix_topology, mris_make_surfaces, mris_smooth; the weighted one) reads the diagnostic vertex (Gdiag_no) before each pass without checking that the surface has it: a diagnostic vertex beyond the surface's vertices reads memory outside them (its report printed from there, or a crash).
- **FS-1012**: the sampled spring and parallel energies of the surface deformation (mris_expand, mris_register, mris_sphere, mris_place_surface) sample a face whose number is outside the surface's faces when no face is found within 1,000 mm, or when a vertex's assigned face is unset (-1) or beyond the faces; the walks through a face table's buckets (the ray along a vertex's normal: mris_expand, mris_sphere; the faces overlapping a face: mris_fix_topology, mris_topo_fixer) given a table of vertices read its vertex numbers as faces: they read memory outside the faces (memory contents or a crash).
- **FS-1013**: finding the faces that overlap a face (mris_fix_topology, mris_topo_fixer) walks the face's bounding box in half-millimetre steps: a face kilometres across, or with a coordinate that is infinite, runs for hours or never ends.
- **FS-1523**: mris_fix_topology -sphere_smooth with a negative count smooths the sphere for about four billion rounds (the count runs down past its smallest value), so the program never ends in practice; larmorx gives a clear error by default (reproduce: an error at the endless loop).
- **FS-1524**: mris_fix_topology writes a defect found after its first 25,000 past the end of its defect list (memory it does not own); larmorx keeps every defect, in both modes, noted.
- **FS-1525**: mris_fix_topology with an option's value missing at the end of its arguments (or the hemisphere missing after the subject) uses a missing name, printed and used as (null), or crashes converting a missing number (status 139); larmorx gives a clear error by default.
- **FS-1526**: mris_fix_topology with an -sdir folder, an -suffix or a SUBJECTS_DIR of 1,024 bytes or more aborts (status 134) on its 1,024-byte buffer; larmorx gives a clear error by default.
- **FS-1527**: mris_fix_topology aborts (status 134) when the brain or white-matter volume's name it builds is 1,020 bytes or more long before .mgz is added (its 1,024-byte buffer); larmorx uses the whole name by default.
- **FS-1528**: mris_fix_topology's per-defect white, gray, border and gradient histograms count a value whose bin is just past the last (a white or gray value of 255.5 or more, a gradient rounded past the range) one place past their counts (memory the program does not own); larmorx counts it in the last bin by default (reproduce: dropped), noted.
- **FS-1529**: mris_fix_topology's genetic search reads its white and gray intensity histograms outside their 256 bins when a defect's volume holds an intensity below -0.5 (or a mean past the last bin): memory the program does not own; larmorx reads the nearest bin, in both modes, noted.
- **FS-1530**: mris_fix_topology's genetic search stores each sampled intensity of a defect's volume as a byte without a range check: an intensity outside 0 to 255 after truncation (a float volume) is a conversion C leaves undefined, the low byte on x86-64; larmorx clamps it to 0 to 255 by default (reproduce: the low byte), noted.
- **FS-1561**: mris_fix_topology's messages for the weights set through FS_QCURV, FS_CURV, FS_MRI and FS_UNMRI (setting <name> = <value>) print the weight in force before the setting (1.000), not the value set; larmorx prints the value set by default (reproduce: 1.000), noted.
- **FS-1562**: mris_fix_topology's genetic search clusters the defect's crossing edges in fixed-size lists (room for 25 more edges at a vertex than its neighbours in the corrected surface, 40 clusters around an edge) and writes past them when a vertex or an edge has more (memory the program does not own); larmorx's lists grow, in both modes, noted.
- **FS-1563**: mris_fix_topology's genetic search smooths a candidate patch (smoothing types 2 and above, -ga's type 2) from the offsets of every other neighbour of a vertex, divided by the neighbour count rounded up to even (about half the mean offset): kept in both modes (rule C: on 749 defects of 24 recorded hemispheres the full mean found a better patch 345 times and a worse one 395).
- **FS-1564**: mris_fix_topology's genetic search draws the parents of the crossovers left after each selected patch's share from weights of the patches' fitnesses not taken relative to the best patch's (their exponentials nearly 0, or overflowing), so nearly every such draw picks the last selected patch: kept in both modes (rule C: on 749 defects of 24 recorded hemispheres weights relative to the best found a better patch 361 times and a worse one 352).
- **FS-1565**: mris_fix_topology's genetic search with 1 patch (-patches 1), or with patches whose fitnesses are equal within FLT_EPSILON only pairwise, reads a rank of the patches that was never given (memory never written); larmorx reads the first patch there, in both modes, noted.
- **FS-1566**: mris_fix_topology's genetic search loops forever when every parent chosen for the crossovers is the same patch (with 2 patches, -patches 2, at the first generation); larmorx ends with an error in both modes, named.
- **FS-1567**: mris_fix_topology's genetic search discards the defect's vertices no patch has used and then, with fewer than 10 vertices left, reports none discarded: the vertex elimination ends and they are left out of the count of eliminated vertices: kept in both modes (rule C: counting them changed no patch of 749 defects of 24 recorded hemispheres).
- **FS-1568**: mris_fix_topology's genetic search ends a vertex elimination early by comparing the worst vertex's place in the defect, not its fitness, with a threshold that halves at every elimination of the run: kept in both modes (rule C: on 749 defects of 24 recorded hemispheres the comparison by fitness found a better patch 194 times and a worse one 187).
- **FS-1569**: mris_fix_topology's genetic search with more than 1,000 patches (-patches) writes past its room for 1,000 (memory the program does not own); larmorx's room grows, in both modes, noted.
- **FS-1570**: mris_fix_topology's genetic search with a negative number of patches (-patches) makes no patch and then retessellates the defect with an order never made (memory never written); larmorx ends with an error, in both modes, named.
- **FS-1572**: mris_fix_topology's random search with a negative number of iterations (USE_RANDOM_TOPOLOGY_CORRECTION in the environment without -random) scores no patch and then retessellates the defect with an order never made (memory never written: the official build ended with a segmentation fault, status 139, on every measured run); larmorx ends with an error, in both modes, named.
- **FS-1573**: mris_fix_topology -retessellation_mode: when a new triangle drops more of a vertex's neighbours than its walk over them had passed, the walk steps back before the start of the neighbour list and reads the places there (memory the program does not own); larmorx skips those places, in both modes, noted.
- **FS-1574**: mris_fix_topology -variable 1: the crossing test's arc-set callback reads the neighbour of every arc it visits through the arc's vertex's neighbour list, which a vertex removed from the retessellation no longer has (a null pointer): FreeSurfer ends with a segmentation fault (status 139) when it visits such an arc; larmorx goes on by default (the value read decides nothing), reproduce: status 139, noted.
- **FS-1575**: mris_fix_topology -variable 1: a triangle closed by a new edge is added (mrisAddFace) without checking that its vertices can take it, so mrisAddFace's assertion (mrisCanAttachFaceToVertices) ends the program on real surfaces; larmorx keeps the assertion (its message; status 1 by default, 139 with reproduce, as FS-03), the mode's triangles not corrected (rule D: not measured; no pipeline uses -variable).
- **FS-1576**: mris_fix_topology -edge_table 1: when an edge whose list of crossing edges is incomplete (more than 1,000) is tested after another edge was added in the same pass, the crossing test revises its arc set before it was ever made (a null pointer): FreeSurfer ends with a segmentation fault (status 139); larmorx makes the set by default (the test then answers as on any other edge), reproduce: status 139, noted.
- **FS-1577**: mris_fix_topology with FREESURFER_intersectDefectEdges_old and _new both set checks its two crossing tests against each other and, when they disagree, prints a message and crashes on purpose (status 139; its further diagnostic lines, which print memory addresses, are not reproduced); larmorx keeps the one-by-one test's answer by default, reproduce: the message and status 139, noted.
- **FS-1756**: mris_fix_topology's last step takes the faces that cut each other out of other positions than those it writes: it reports none left and its file keeps them (14 to 754 pairs in recon-all's recorded files); corrected: taken out of the surface that is written (reproduce: FreeSurfer's file).
- **FS-2206**: mris_fix_topology -wi writes the original surface's positions (the patches' where they were moved to) under the inflated surface's name; corrected: the inflated surface's own positions of the vertices that are left.
- **FS-2207**: mris_fix_topology takes an obtuse corner of a face for a right one where it weighs the faces around a vertex by their angles there (the cosine is cut to 0..1): which side of the surface some voxels lie on; corrected: the corner's own angle.
- **FS-2208**: mris_fix_topology's two lines about the corrected surface's face areas hold no numbers (-nan +- -nan (1000.00-->-1.00)): it divides by an area that was never set; corrected: the areas' mean, spread, least and largest.
- **FS-2209**: mris_fix_topology -correct_defect ends with an error's status (252) though it did what it was asked; corrected: status 0.
- **FS-2400**: mris_fix_topology's greedy search (without -ga), where no defect keeps a vertex, writes a surface with as many vertices as the given one had: those of the defects lie at the coordinates' origin, without a face; corrected: they are left out.
- **FS-1578**: mris_fix_topology -save builds each file name (the folder, a slash and the file's own name) in a 500-byte buffer: a folder name long enough to make a name of 500 bytes or more overflows it (undefined behaviour); larmorx writes the whole name in both modes, noted.
- **FS-1579**: mris_fix_topology -mappings with a genetic or random search: after the first search of the first defect FreeSurfer always ends with a segmentation fault (status 139), and with that fault removed its mappings leave a hole in the surface; larmorx ends with a clear error before that search, reproduce: FreeSurfer's messages up to there and status 139, noted.
- **FS-1580**: mris_fix_topology -ga with the diagnostic bit 0x1000000 writes a snapshot of each defect's first patch and then leaves some of the original edges marked as in use, so the next patch does without them: asking for a diagnostic file can change the corrected surface; larmorx puts the edges back by default (reproduce: FreeSurfer's), noted.

Those of FreeSurfer's library that every program shares are in [the register](../findings/upstream-defects.md).
