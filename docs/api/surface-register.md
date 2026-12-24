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

The movement is found by derivatives, on meshes from 162 to 40,962 points, after a search for the best
rotation; up to six rotations are followed through the coarse meshes, and the one with the lowest
sum goes on. The person's own vertices then move with the finest mesh, and a last pass lays every
place out anew where one of the person's own triangles lies turned over or is pressed flat. Spheres
arrive with such places (thin spikes of the cortex, pressed into a point); in the result no triangle is
turned over, unless the surface has handles, which is said in a warning.

The result does not depend on the number of threads. Its bits are the same on Linux and on Windows (x64); the
cross-platform checks compare the six platforms.

## Python

`lx.surface.register(sphere, maps, reference_sphere, reference_maps, *, distortion="moderate", prices=None, invert=False, weight=None, importance=(), rotation=True, finest=6, n_threads=1)`

Returns a `SurfaceRegistration`:

| Attribute | What it is |
|---|---|
| `sphere` | the person's sphere on the standard's, a `Surface` (`points`, `faces`, `structure`) with radius 100 mm; `sphere.save_sphere(path)` writes it as GIFTI |
| `agreement` | each map's correlation with the standard's at the end |
| `agreement_rotated` | the first map's after the rotation alone |
| `rotation` | the rotation, `(3, 3)` |
| `area_mean`, `area_95` | how much area changed: the logarithm to base 2 of each triangle's area ratio, without its sign (1: doubled or halved), its mean and the value 95 % of the surface stays below |
| `shape_mean`, `shape_95` | the same for the shape: the larger of a triangle's two stretches over the smaller (1: twice) |
| `turned_over_found`, `laid_out_anew`, `turned_over_left` | the last pass: the triangles it found turned over or pressed flat, the vertices it moved, the triangles still turned over |

A person's left half on fsLR, with sMRIPrep's reference files (`smriprep/data/atlases/`):

```python
import larmorx as lx

done = lx.surface.register(
    "lh.sphere.surf.gii",                 # FreeSurfer's ?h.sphere as GIFTI
    "lh.sulc.shape.gii",                  # its sulcal depth
    "fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii",
    "L.refsulc.164k_fs_LR.shape.gii",
    invert=True,                          # FreeSurfer's sulcal depth has the other sign
    n_threads=4,
)
print(done.agreement, done.area_mean)
done.sphere.save_sphere("lh.sphere.reg.fsLR.surf.gii")
```

`lx.surface.read_surface(path)` and `lx.surface.read_map(path)` read GIFTI files. A surface may also be
given as `(points, faces)` and a map as an array, so FreeSurfer's own files can come through nibabel.

## Command line

```bash
larmorx --n-threads 4 surface register \
    --sphere lh.sphere.surf.gii --map lh.sulc.shape.gii --invert \
    --reference-sphere fsaverage.L_LR.spherical_std.164k_fs_LR.surf.gii \
    --reference-map L.refsulc.164k_fs_LR.shape.gii \
    --out lh.sphere.reg.fsLR.surf.gii
```

It prints the agreement and the distortion. Exit status: 0; 1 when a file cannot be read or written or
its content does not fit; 2 for a wrong command line.

| Option | Python | Notes |
|---|---|---|
| `--sphere FILE` | `sphere` | the person's sphere before any registration; its radius does not matter |
| `--map FILE` | `maps` | a map on it, the sulcal depth first; given once for each map |
| `--reference-sphere FILE` | `reference_sphere` | the standard's sphere |
| `--reference-map FILE` | `reference_maps` | the same maps of the standard, in the same order |
| `--out FILE` | `result.sphere` | the moved sphere, GIFTI |
| `--distortion NAME` | `distortion` | `moderate` (default) or `gentle` |
| `--prices SHAPE,AREA,STEEP` | `prices` | the prices themselves: moderate is `0.5,0.5,2`, gentle `0.4,0.8,50` |
| `--invert` | `invert` | turns the sign of the person's maps |
| `--weight FILE` | `weight` | how much each of the person's vertices counts, 0 to 1 |
| `--importance A[,B...]` | `importance` | how much each map counts (default 1 each) |
| `--no-rotation` | `rotation=False` | the spheres lie on each other already |
| `--finest N` | `finest` | the finest mesh, 2 to 7; 6 (40,962 points) is the default |
| `--n-threads N` (before `surface`), `OMP_NUM_THREADS` | `n_threads` | the result does not depend on it |

## Which distortion

- `moderate`: the folds agree better with the standard's than after FreeSurfer's registration, at about
  half its distortion.
- `gentle`: about the distortion of MSM with fMRIPrep's settings.

Less distortion keeps each person's cortex closer to its own size; more of it lays folds on each other
that need not be the same place in two people. [The bench](../../validation/investigations/surface-registration/README.md)
shows what prices from 0.1 to 3 do.

## What to look out for

- **The sign.** FreeSurfer's sulcal depth and curvature grow into the sulci; fsLR's average maps grow
  onto the gyri. Without `invert` the wrong folds are laid on each other. LARMORX warns when the
  person's map fits better with its sign turned.
- **A surface that is no sphere.** When FreeSurfer could not correct a surface's topology it has handles,
  and no drawing on a sphere shows them without folds. The registration still runs, and warns.
- **Lesions.** `weight` 0 tells the method that the maps say nothing there; the price on distortion
  alone then moves that part. This was not measured yet.
