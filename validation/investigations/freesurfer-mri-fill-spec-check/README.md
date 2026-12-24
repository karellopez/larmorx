# `specs/mri_fill.md` §4.5 and §6, checked by models

**Closed to the clean-room implementer of `mri_fill`** (and of any other volume program of FreeSurfer's): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open
probe `../freesurfer-mri-fill-probe/` (its `--more` cases).

- `atlas.py`: `-atlas`, the ventricles from an atlas, on a recorded head with an atlas made of its own ventricles and a bent morph: the program's own volumes (`left_ventricle_p_fill.mgz`, `right_ventricle_p_fill.mgz`, `right_ventricle.mgz`), its lines
  and the finished fill, from the fill without the option.
- `topofix.cpp`: `-topofix`, from the fill without it: the finished fill and every line of standard error.

```sh
D=validation/investigations/freesurfer-mri-fill-spec-check
scripts/orchestration/boxed.sh 10 python -P $D/atlas.py <folder> <atlas> <fill without> <fill with> <left limit> <right limit> <left seed> <right seed>
g++ -O2 -ffp-contract=off -o <scratch>/topofix $D/topofix.cpp   # <width> <height> <depth> <fill> <intensities> <left> <right> <output>, raw files
```

## Results (relay 49, 2026-12-24)

- `atlas.py`, ds000005-sub-01 (left limit 139, right limit 119): **0 voxels differ in the four volumes, the 106 lines equal**, at the first run of the model.
- `topofix.cpp`: a recorded head and nine calls on the open probe's volumes (equal fill values, one above 255, no segmentation, pockets of one side inside the other): **0 voxels and 0 lines differ**. One thing the text did not say: the share printed for the side a volume does not hold is `inf` once the other side
  had voxels to set, not always `-nan`.
