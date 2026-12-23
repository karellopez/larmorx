# fs-expand

**Closed to FreeSurfer clean-room implementers** (it runs the replica).

- `heads.py`: sMRIPrep's `mris_expand` call on seven hemispheres of the six recorded heads: the port's surface and standard output against
  FreeSurfer's, with `reproduce` and by default; `--omp <n>`: FreeSurfer's program on `n` threads against itself on one. FreeSurfer takes 15 to
  20 minutes a hemisphere the first time (then the oracle-output cache answers).
- `spread.py`: how far FreeSurfer's surface moves when a vertex in a thousand of the white and pial surfaces is moved by 0.001 mm (through the
  replica, which gives FreeSurfer's bytes).

Their tables are in `docs/validation/freesurfer-mris-expand.md` (`validation/probes/fs-blackbox-golden/record.py --heads --spread`).
The random shares' numbers: `crates-freesurfer/larmorx-freesurfer-cortex/examples/fs_expand_random.rs`, through the open probe's
`random_map.py --numbers`.
