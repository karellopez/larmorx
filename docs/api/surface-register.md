# Surface registration (`lx.surface.register`)

`lx.surface.register` (command line `larmorx surface register`; Rust crate
`larmorx-surface-registration`) lays a person's cortex, drawn on a sphere, over a standard one until
the folds of both agree. It is LARMORX's own method, made to be used where fMRIPrep runs MSM; it
ports no program and has no replica. Why it exists: [MSM's patents](../msm-patents.md). Where each of
its ideas was published: [its provenance](../../crates/larmorx-surface-registration/PROVENANCE.md).
What was measured, beside FreeSurfer's registration and MSM: [its record](../validation/surface-register.md).

Its status is *experimental*. `larmorprepx` does not run it yet.

## What it does

FreeSurfer draws each half of a person's cortex on a sphere. To compare people, that sphere is moved
over a standard one (fsLR's, which CIFTI files use) until the person's folds lie on the standard's.
Two things are weighed against each other:

- **the difference of the maps** (the sulcal depth, and any further map), after the gain and the offset
  that fit the person's to the standard's best;
- **a price on every triangle's change of area and of shape**. It is the same for a stretch and its
  reverse, and grows without limit as a triangle is pressed flat, so the movement cannot fold.

A search comes first, so the sphere may arrive in any position. Every rotation there is is tried, on a grid
fine enough that none lies more than 7 degrees from a tried one (18,000, in about a tenth of a second: the mesh lies on itself
in sixty ways, so one reading of the standard serves sixty rotations). The best ones, up to 24, are each
judged by a movement on a mesh of 162 points, which tells the right one from the others clearly. From that one
and 24 around it the movement is found by derivatives, on meshes from 642 to 40,962 points; after each
of the first meshes the lowest sums go on, and one from the third on. The person's own vertices then move with the finest mesh, and a last pass lays every
place out anew where one of the person's own triangles lies turned over or is pressed flat. Spheres
arrive with such places (thin spikes of the cortex, pressed into a point); in the result no triangle is
turned over, unless the surface has handles, which is said in a warning.

The result does not depend on the number of threads. Its bits are the same on Linux and on Windows (x64); the
cross-platform checks compare the six platforms.

## Python

`lx.surface.register(sphere, maps, reference_sphere=None, reference_maps=None, *, reference=None, hemisphere=None, distortion="moderate", prices=None, invert=False, weight=None, importance=(), rotation=True, finest=6, strict=False, n_threads=1)`

Returns a `SurfaceRegistration`:

| Attribute | What it is |
|---|---|
| `sphere` | the person's sphere on the standard's, a `Surface` (`points`, `faces`, `structure`) with radius 100 mm; `sphere.save_sphere(path)` writes it as GIFTI |
| `agreement` | each map's correlation with the standard's at the end |
| `agreement_rotated` | the first map's after the rotation alone |
| `rotation` | the rotation, `(3, 3)` |
| `ambiguity` | how little the place found stands out: the misfit there over the lowest one elsewhere on the sphere (more than 40 degrees away), on the search's mesh. 0: nothing else comes close; 1: another place fits as well. `nan` without a search |
| `area_mean`, `area_95` | how much area changed: the logarithm to base 2 of each triangle's area ratio, without its sign (1: doubled or halved), its mean and the value 95 % of the surface stays below |
| `shape_mean`, `shape_95` | the same for the shape: the larger of a triangle's two stretches over the smaller (1: twice) |
| `turned_over_found`, `laid_out_anew`, `turned_over_left` | the last pass: the triangles it found turned over or pressed flat, the vertices it moved, the triangles still turned over |

A person's left half on fsLR, from FreeSurfer's own files:

```python
import larmorx as lx

done = lx.surface.register(
    "sub-01/surf/lh.sphere",
    "sub-01/surf/lh.sulc",
    reference="fsLR",                     # the standard sphere and its sulcal depth, fetched once
    n_threads=4,
)
print(done.agreement, done.ambiguity, done.area_mean)
done.sphere.save_sphere("sub-01_hemi-L_space-fsLR_desc-reg_sphere.surf.gii")
```

The files may also be GIFTI (`sub-01_hemi-L_sphere.surf.gii`, `sub-01_hemi-L_sulc.shape.gii`). FreeSurfer's sulcal depth has
the other sign than fsLR's: its own file (`lh.sulc`) is turned without being asked when the standard is given by its
name; a GIFTI file does not say whose sign it has, so `invert=True` turns it.

`reference="fsLR"` stands for the two files a side that fMRIPrep gives MSM (the HCP pipelines', version 5.0.0:
`fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii` and `L.refsulc.164k_fs_LR.shape.gii`). They are fetched into
LARMORX's data cache at the first use (9 MB; `LARMORX_DATA_DIR` names another folder) and checked against their SHA-256
each time they are read; they are under the HCP pipelines' own licence, of the BSD kind. Which half of the brain is meant
is read from the sphere's file or its name (`lh.`, `hemi-L`), or given by `hemisphere="L"`. Any other standard goes in as
`reference_sphere` and `reference_maps`.

A person with a lesion (a stroke, a tumour, a resection), and its mask drawn on the T1-weighted image:

```python
known = lx.surface.lesion_weight(
    "sub-01_label-lesion_roi.nii.gz", "sub-01/surf/lh.white", "sub-01/surf/lh.pial"
)
done = lx.surface.register("sub-01/surf/lh.sphere", "sub-01/surf/lh.sulc", reference="fsLR", weight=known)
```

`lx.surface.lesion_weight(mask, white, pial, *, margin=0.0)` returns one number a vertex: 0 where the cortex, from the white to
the pial surface, meets a voxel of the mask that is not 0, and 1 elsewhere. The mask is a path, an image or `(array, affine)`.
FreeSurfer's own surface files say where in the scanner they lie; GIFTI files and arrays must hold the image's own
coordinates (mm, RAS), as fMRIPrep's do.

`lx.surface.read_surface(path)` and `lx.surface.read_map(path)` read GIFTI files and FreeSurfer's own (triangle and
quadrangle surfaces, one value a vertex). A surface may also be given as `(points, faces)` and a map as an array.

## Command line

```bash
larmorx --n-threads 4 surface register \
    --sphere sub-01/surf/lh.sphere --map sub-01/surf/lh.sulc \
    --reference fsLR --out sub-01_hemi-L_space-fsLR_desc-reg_sphere.surf.gii
```

It prints the agreement and the distortion. Exit status: 0; 1 when a file cannot be read or written or
its content does not fit (with `--strict` also where a warning would be given: then no file is written); 2 for a
wrong command line. The standalone program fetches nothing: without the standard's files it says where they
belong.

| Option | Python | Notes |
|---|---|---|
| `--sphere FILE` | `sphere` | the person's sphere before any registration; its radius does not matter |
| `--map FILE` | `maps` | a map on it, the sulcal depth first; given once for each map |
| `--reference NAME` | `reference` | the standard by its name: `fsLR`, with the sulcal depth as its one map |
| `--hemisphere L\|R` | `hemisphere` | the half `--reference` is for, when the sphere's file does not say it |
| `--reference-sphere FILE` | `reference_sphere` | another standard's sphere |
| `--reference-map FILE` | `reference_maps` | the same maps of the standard, in the same order |
| `--out FILE` | `result.sphere` | the moved sphere, GIFTI |
| `--distortion NAME` | `distortion` | `moderate` (default) or `gentle` |
| `--prices SHAPE,AREA,STEEP` | `prices` | the prices themselves: moderate is `0.5,0.5,2`, gentle `0.45,0.8,50` |
| `--invert` | `invert` | turns the sign of the person's maps (FreeSurfer's own file is turned by itself with `--reference`) |
| `--lesion FILE`, `--white FILE`, `--pial FILE` | `weight=lx.surface.lesion_weight(mask, white, pial)` | a mask of a lesion on the person's image and the two surfaces of this half: where the cortex lies in it, the maps count nothing |
| `--lesion-margin MM` | `lesion_weight(..., margin=MM)` | how far around it nothing counts either, along the cortex (default 0) |
| `--weight FILE` | `weight` | how much each of the person's vertices counts, 0 to 1; with `--lesion` the two are multiplied |
| `--importance A[,B...]` | `importance` | how much each map counts (default 1 each) |
| `--no-rotation` | `rotation=False` | the spheres lie on each other already |
| `--finest N` | `finest` | the finest mesh, 3 to 7; 6 (40,962 points) is the default |
| `--strict` | `strict` | an error where a warning would be given |
| `--n-threads N` (before `surface`), `OMP_NUM_THREADS` | `n_threads` | the result does not depend on it |

## Which distortion

- `moderate`: the folds agree better with the standard's than after FreeSurfer's registration, at about
  half its distortion.
- `gentle`: about the distortion of MSM with fMRIPrep's settings.

By the parcels drawn by hand *moderate* is ahead by a hair (0.5 % of the cortex), by the signals of people who saw one film
*gentle* is; both are ahead of MSM by both ([the record](../validation/surface-register.md)).
Less distortion keeps each person's cortex closer to its own size; more of it lays folds on each other
that need not be the same place in two people. [The bench](../../validation/investigations/surface-registration/README.md)
shows what prices from 0.1 to 3 do.

## What to look out for

- **The sign.** FreeSurfer's sulcal depth and curvature grow into the sulci; fsLR's average maps grow
  onto the gyri. Without `invert` the wrong folds are laid on each other. LARMORX warns when the
  person's map fits better with its sign turned.
- **The wrong map, the wrong half of the brain.** Something can be laid on anything: with the other half's standard the
  folds still end at an agreement of 0.6. What gives it away is that no place stands out: LARMORX warns when `ambiguity` is
  above 0.75. In every head measured it was 0.70 or less where the cortex was laid rightly, and 0.81 or more with the
  wrong half, the wrong sign or noise ([the record](../validation/surface-register.md)). Without the search
  (`rotation=False`) nothing is compared, and nothing is said.
- **A surface that is no sphere.** When FreeSurfer could not correct a surface's topology it has handles,
  and no drawing on a sphere shows them without folds. The registration still runs, and warns.
- **Lesions.** Without a weight the wrong folds of a lesion pull the cortex around it out of place. With `lesion_weight` (or `--lesion`) the maps
  say nothing there, and the price on distortion is a fifth of what it is elsewhere: the cortex around a hole can go back to its place. Where the
  map alone is wrong this takes a third to a half of the error away; what FreeSurfer's sphere
  does to the cortex around a lesion it undoes only in part ([the record](../validation/surface-register.md)). Give the mask as it was drawn: a
  wider one takes sound folds away too.
