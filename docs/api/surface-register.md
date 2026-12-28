# Surface registration (`lx.surface.register`)

`lx.surface.register` (command line `larmorx surface register`; Rust crate
`larmorx-surface-registration`) lays a person's cortex, drawn on a sphere, over a standard one until
the folds of both agree. It is LARMORX's own method, made to be used where fMRIPrep runs MSM; it
ports no program and has no replica. Why it exists: [MSM's patents](../msm-patents.md). Where each of
its ideas was published: [its provenance](../../crates/larmorx-surface-registration/PROVENANCE.md).
What was measured, beside FreeSurfer's registration and MSM: [its record](../validation/surface-register.md).

Its status is *experimental*. `larmorprepx` runs it since 2026-12-28, at the *gentle* distortion, for everything it writes on fsLR
([what it changes there](../larmorprepx/comparison.md), "The way to fsLR"); `--no-msm` leaves it out.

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
| `ambiguity` | how little the place found stands out: the misfit there over the lowest one elsewhere on the sphere (more than 40 degrees away; where every start comes to the one place, over that of maps that do not agree at all), on the search's mesh. 0: nothing else comes close; 1: another place fits as well. `nan` without a search |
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
LARMORX's data cache at the first use (9 MB; `LARMORX_DATA_DIR` names another folder; [fetch.md](fetch.md)) and checked against their SHA-256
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

`lx.surface.lesion_weight(mask, white, pial, *, margin=0.0, n_threads=1)` returns one number a vertex: 0 where the cortex, from
the white to the pial surface, meets a voxel of the mask that holds a number other than 0, and 1 elsewhere (1 everywhere
when the lesion lies in the other half of the brain). The mask is a path, an image or `(array, affine)`.
FreeSurfer's own surface files say where in the scanner they lie; GIFTI files and arrays must hold the image's own
coordinates (mm, RAS), as fMRIPrep's do.

The moved sphere takes the person's maps to the standard's mesh. With [Workbench's command](workbench.md#metric-resample)
(`pip install "larmorx[all]"`), as fMRIPrep does after MSM:

```python
thickness = lx.workbench.metric_resample(
    "sub-01_hemi-L_thickness.shape.gii",
    "sub-01_hemi-L_space-fsLR_desc-reg_sphere.surf.gii",
    "tpl-fsLR_den-32k_hemi-L_sphere.surf.gii",
    "ADAP_BARY_AREA",
    area_surfs=("sub-01_hemi-L_midthickness.surf.gii", "sub-01_hemi-L_space-fsLR_den-32k_midthickness.surf.gii"),
)
```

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
wrong command line.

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

## Which distortion to take

| Your question | Take | Why |
|---|---|---|
| Function on the cortex (fMRI, CIFTI files), or you replace MSM in a pipeline that fMRIPrep's users know | `gentle` | it stretches as much as MSM with fMRIPrep's settings, and is ahead of it by the parcels drawn by hand, by people's signals during one film and by where a point lies in the head; the film asks for no more stretching than this |
| Anatomy: thickness, folds, parcels compared between people | `moderate` (the default) | the folds agree better with the standard's than after FreeSurfer's registration, at about half its distortion; the parcels drawn by hand agree on 0.5 % more of the cortex than after `gentle` |
| FreeSurfer's own parcels (`aparc`), or a study that lies on fsaverage | FreeSurfer's registration (`?h.sphere.reg`) | its atlases were made with it and are read through it; it is ahead of both here in the parcels drawn by hand and in thickness |
| Something else | `prices=(shape, area, steep)` | [the bench](../../validation/investigations/surface-registration/README.md) shows what prices from 0.1 to 3 do |

Less distortion keeps each person's cortex closer to its own size; more of it lays folds on each other
that need not be the same place in two people. Use one setting for a whole study: between `gentle` and `moderate` a map
moves by 1.3 mm on average. What was measured: [the record](../validation/surface-register.md).

## A lesion

1. Draw the mask on the T1-weighted image (a stroke's cavity, a tumour, a resection). fMRIPrep's
   `sub-<label>_label-lesion_roi.nii.gz` is such a mask; its voxels lie where that image's do.
2. Make the weight with `lesion_weight` from this mask and the white and pial surfaces of one half, or give
   `--lesion`, `--white` and `--pial` on the command line. It prints how many vertices are left out.
3. Give the mask as it was drawn. A mask 5 mm too wide gives most of the gain away, because the sound folds at the rim say
   where the cortex belongs; `margin` is for a mask that is surely too narrow.
4. Look at the result around the lesion all the same. The weight takes out what the folds in the lesion say wrongly (about a third of the
   error beside them); FreeSurfer's sphere is itself out of shape around a large hole, and the registration
   undoes that only in part ([the record](../validation/surface-register.md)).

Without a weight nothing fails: a lesion's wrong folds pull the cortex around them out of place, by 2 to 6 mm in the first 10 mm.

## Memory and time

A hemisphere takes 1 to 3 seconds on four threads (a first estimate on a busy machine) and 115 to 150 MB; with `finest=7` twice as long and 330 MB.
MSM takes half an hour and 700 MB for the same call as fMRIPrep makes it.

## What it is not

- **Not a port of MSM.** It reads none of MSM's configuration files and gives none of its numbers; a
  point of the cortex lies about 2.6 mm from where MSM lays it (`gentle`) ([the bench](../../validation/investigations/surface-registration/README.md)).
- **Not a replacement of FreeSurfer's registration inside `recon-all`.** FreeSurfer's atlases of parcels and of the cortex's
  label are read through its own `?h.sphere.reg`.
- **Not measured with other maps than the folds.** Several maps can be given (`maps`, `importance`), and curvature was
  tried; myelin, function or connectivity as in MSMAll were not.
- **Not measured on infants**, on animals, or on surfaces that FreeSurfer did not draw.
- **No average is made**, and no surface but the sphere is moved: what is resampled comes afterwards.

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
- **What is refused.** An error in words, and no file: a surface that is no sphere around the origin (`?h.white` or
  `?h.inflated` given for `?h.sphere`), one that is mirrored, open or of another mesh than its positions; a map of another
  length, with a value that is not a number, or the same everywhere (also where the weights leave only one value); weights
  outside of 0 to 1; prices or importances below 0 or beyond 10⁹.
