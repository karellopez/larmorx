# ITK's moving histogram on thin images

Why ImageMath's `GD`, `GE`, `GO`, `GC` and `NeighborhoodStats` give wrong values, or die, on an image that is one voxel wide, or
two voxels in an axis between the first and the last (ITK-95), and what NaN does to them (ITK-170):
[docs/findings/ants-morphology.md](../../../docs/findings/ants-morphology.md#the-moving-histogram-and-its-place).

`random_images.py` draws images of 1 to 6 voxels an axis and compares ANTs' values with those larmorx gives with `reproduce`
(`crates/larmorx-image/src/moving_histogram.rs`). In a memory box:

```bash
source scripts/orchestration/env.sh
export PYTHONPATH=$PWD/python:$PWD/validation/src
scripts/orchestration/boxed.sh 12 python -P \
    validation/investigations/itk-moving-histogram/random_images.py --larmorx target/release/larmorx --images 8000 --seed 2
```

2026-12-25: 8,000 images of seed 2 (and 4,000 of others), none different; ANTs died of 699, each foretold by larmorx.
