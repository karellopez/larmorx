# antsApplyTransforms' other kinds of images and dimensions: every call against ANTs (2026-12-23 and 24)

1,002 command lines (`calls/c1.txt` to `c6.txt`) run by ANTs 2.6.5 and by larmorx on small images: every
`-e`, 2D, 3D and 4D, every interpolator and output type, every class of transform ITK reads, forward, inverted, in
chains, collapsed, with `--float 1`; compared byte for byte (header, voxels, exit status, printed text;
HDF5 files are not compared here). With ANTs' maths correctly rounded (`CR=1`) 876 are identical, 125 are refused by both, and one differs,
`-n Gaussian[0]` (ANTs divides by 0). The parity cases `kinds/*`, `dimension-*/*` and `classes/*` are drawn from
them; this is the wide net they came from.

In an empty folder, with a larmorx program built from the commit to check:

```
python -P <this folder>/inputs.py; python -P <this folder>/transforms.py
export LARMORX=<checkout>/target/release/larmorx
for c in 1 2 3 4 5 6; do CR=1 python -P <this folder>/compare.py < <this folder>/calls/c$c.txt; done
```

`V=1` prints every call; `MODE=fix` runs larmorx's default (the differences are then the corrections).

- `label_interfaces.py`: ImageMath's `EnumerateLabelInterfaces` with names in the working folder, the only place
  ANTs can write its second image (ANTS-211): six calls, all identical.
- `trial_classes.py`: a random-testing trial's findings by operation, with those of another size (ANTS-07) and
  of short axes (ITK-95, ITK-98) apart.
