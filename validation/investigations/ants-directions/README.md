# Which way a chain of transforms turns vectors and tensors (ANTS-187, ITK-120)

`chain_truth.py` proves, with ANTs alone, that antsApplyTransforms turns the vectors (`-e 1`) and tensors
(`-e 2`) of a chain of rotations in the wrong order, and how far off that is. It is the orchestrator's
check of 2026-12-24 (two scripts), made one and without a path of this machine.

1. **The mapping is measured.** Images that hold each voxel's own x, y and z are sent through the chain
   as scalar images; linear interpolation of a linear function is exact, so a fit gives the matrix.
   `-t A -t B` sends a point `x` to `B A x`, to 4e-16; the chain and its one collapsed transform agree to
   2e-16.
2. **The truth follows.** The output holds at `x` what the input holds at `M x`: a direction of the
   input is seen turned by `M⁻¹`. ANTs' chain is 21.62° (vectors) and 17.02° (tensors) beside it for
   rotations of 35° and 40°; its own collapsed transform 0.0000°; larmorx 0.0000° both ways.
3. **No convention at all.** A rod drawn along the vectors' direction and moved as a picture lies 21.3°
   beside ANTs' vector and 1.2° beside larmorx's (`--picture rod.png`: the figure for the site).
4. **How large it is in practice** (`--table`): 0.4° for two rotations of 5°, 1.5° for 10°, 6° for 20°,
   19° for 35°: it grows with the product of the two angles.

```bash
source scripts/orchestration/env.sh
python -P validation/investigations/ants-directions/chain_truth.py --larmorx target/release/larmorx \
    --picture rod.png --table table.md
```

Half a minute; `LARMORX_ANTS_BIN` names ANTs 2.6.5's programs where the workspace's oracle is not found.
