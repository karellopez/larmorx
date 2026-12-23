# larmorx's own surface registration beside FreeSurfer's and MSM

What it shows: how well three programs lay a person's cortex on the standard one (fsLR), on the six recorded heads (12
hemispheres), measured in the same way on the same mesh. The method is `crates/larmorx-surface-registration`; why it
exists: [docs/msm-patents.md](../../../docs/msm-patents.md). Every number below is written by `tables.py` from the
measurements in `results/`; nothing is typed.

## The registrations compared

| Name | What it is | How it gets to fsLR |
|---|---|---|
| only turned | the sphere before any registration, turned by the best rotation | larmorx's search |
| FreeSurfer 8.2.0 | `mris_register`'s `?h.sphere.reg` of the recorded recon-all | it aligns to fsaverage; Workbench's `-surface-sphere-project-unproject` carries it to fsLR, as sMRIPrep does |
| MSM (fMRIPrep's) | `msm` of fMRIPrep 25.2.6's image with sMRIPrep's `MSMSulcStrainFinalconf` | it aligns to fsLR's average sulcal depth; it starts from the rotation of FreeSurfer's registration, as sMRIPrep does |
| larmorx | the crate's default prices | it aligns to the same average sulcal depth; it starts from the sphere before any registration, with its own search for the rotation |
| larmorx, gentle | prices chosen for about MSM's distortion | the same |

FreeSurfer's uses three maps (the inflated surface's curvature, the sulcal depth, the curvature), the others the sulcal
depth alone.

## Reading the numbers

- *Folds* are what every method raises: a higher number alone is no proof of a better alignment, because enough
  distortion lays any fold on any other.
- *Not seen* are maps no method was shown. The thickness and the grey-white contrast are compared after what each
  head's own folding explains of them is taken away: the cortex is thicker on every gyrus, so without that they reward
  wrong folds laid on each other too (measured here: with a very low price on distortion the raw agreement keeps
  rising, the cleaned one falls). *The same point in the head* asks where in the head a point of the standard lies, after
  the best affine transform: no method saw a position.
- *Parcels* (`aparc`) were drawn by FreeSurfer with its own registration, so they favour it: they say how near a result is
  to FreeSurfer's, not how right it is.
- *Area* and *shape* are the distortion of each triangle, from the sphere before to the sphere after: the logarithm to
  base 2 of the area ratio and of the longer over the shorter stretch.
- ds005454's surfaces lack much of the cortex (its white surfaces have 65,000 and 55,000 mm2, the others 81,000 to
  120,000): its folds fit several places nearly as well, so the tables are also given without it.
- A few triangles are squeezed below what single-precision files hold; turning the sphere alone "turns over" some of them.

## Results

<!-- tables: made by tables.py -->
<!-- end of the tables -->

## Running it

Everything runs from the workspace of the oracles (`oracles/`), one thread a program unless said; the recorded heads are
only read. `PYTHONPATH` needs `python/`, `validation/src` and this folder.

```
cargo build --release -p larmorx-surface-registration --example surface_register
python -P prepare.py                      # inputs from the recordings, sMRIPrep's data from the image
python -P originals.py fs                 # FreeSurfer's registration carried to fsLR
python -P originals.py msm --jobs 3       # MSM: about half an hour a hemisphere (oracle cache)
python -P originals.py spread --jobs 3    # MSM again on inputs changed by nothing real
python -P ours.py rotation -- --levels 3 --steps 0
python -P ours.py ours
python -P ours.py gentle -- --shape 0.4 --area 0.8 --steep 50
python -P ours.py ours-bit --changed bit; python -P ours.py ours-turn --changed turn
for p in 0.1 0.2 0.3 0.5 0.8 1.5 3; do python -P ours.py price-$p -- --shape $p --area $p; done
python -P measure.py rotation freesurfer msm gentle ours price-* --distance msm msm-bit ...
python -P timing.py                       # seconds at 1, 4 and 8 threads
python -P tables.py                       # results/ and this page's tables; --check compares them
python -P picture.py                      # a picture a hemisphere, outside git
```
