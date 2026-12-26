# `mris_place_surface`: FreeSurfer against the port

**Closed to FreeSurfer clean-room implementers** (it runs the replica; the mechanisms are in
`docs/findings/freesurfer-mris-place-surface.md`).

FreeSurfer 8.2.0's `mris_place_surface` (queue items 3.5-07 to 3.5-11) against the replica (`larmorx-freesurfer
freesurfer mris_place_surface`, `crates-freesurfer/larmorx-freesurfer-cortex/src/mris_place_surface/`). No case sets a
diagnostic level or a diagnostic vertex (`--debug-vertex`) on a FreeSurfer program: its licence check would print the
licence file.

- `build_unit.sh` (both harnesses), `place_unit.cpp`: FreeSurfer's program (the pinned tag's source, against the unit oracle's library)
  with each call of `MRISpositionSurface` replaced by digests of the surface it would receive (24 vertex fields), so
  everything before the positioning is compared in seconds and field by field; the port's twin is the example
  `fs_place_unit` of `larmorx-freesurfer-cortex`.
- `cmp_place.sh`: both on one recorded call, as the command of `freesurfer-replay run` (which rebuilds the step's
  folder): one line per call, `SAME` or the fields that differ, with both times.
- `prog.py --golden`: 76 small synthetic runs of the official program (through the oracle-output cache) that end before
  the positioning, against the port, and the value `tests/mris_place_surface_golden.rs` records (`GOLDEN-PASS`).
- `prog.py --unit`: 36 small synthetic cases of the state before each positioning, the same way, FreeSurfer's side run 20
  times each (`--repeat`): a case whose answer changes is `VARIES` and fails, as it can match by chance (FS-1552's
  third case did; it is hashed with the port's default only). `UNIT-PASS`.
- `prog.py --placed`: 79 small synthetic placements run whole by the official program (every weight, second output and format
  the options give), the same way, each also run 20 times directly (`PLACED-PASS`).
- `step_unit.cpp`, `prog.py --step`: FreeSurfer's time step alone (`mrisAsynchronousTimeStep`) with random gradients, some vertices
  put within 0.008 mm of a neighbour, four tries on one table of faces, against the port's step that evaluates every vertex at
  once (1 and 4 threads) and the one that takes them in turn; on 17 synthetic cases and the real surfaces named after it
  (`STEP-PASS`).
- `prog.py --defects <larmorx-freesurfer>`: 35 calls that crash the official program or make it use memory never written
  (`DEFECTS-PASS`).
- `ends.py --ends --tracks <larmorx-freesurfer> --work <folder>`: two corrected defaults on made heads: the segmentation read past the volume's end
  (`--mmvol`, FS-2254: the specification's 24 heads) and `--tps-vector`'s file (FS-2196: FreeSurfer's bytes in `reproduce`, the default's read by nibabel).
- `defaults.py <larmorx-freesurfer> --work <folder> [--clean-room <larmorx>]`: the corrections the clean rooms of this program and of
  `mris_curvature` brought to the register (FS-2250 to FS-2261), each beside FreeSurfer's program and the clean room's default.
- `heads.py`: every recorded call of recon-all (six heads in both streams, and one with a T2w image: 80 placements, 130 maps) replayed with the port through
  `freesurfer-replay`, the files and a placement's standard output (`HEADS-PASS`).
- `real_head.py`: one recorded placement with other options, FreeSurfer's program and the port in turn.
- `again.py`: calls compared before on a real head, made again with another build of the port, against FreeSurfer's digests from those logs.
- `fs_place_surface_golden sees-all <mode> <threads> <arguments...>` (an example of the crate): the port with FS-1879 corrected.
- `record.py`: the validation record from these runs' logs.

```
scripts/orchestration/boxed.sh 8 validation/probes/fs-place-surface/build_unit.sh
(cd crates-freesurfer && cargo build --release -p larmorx-freesurfer-cortex --examples)
P=$PWD/crates-freesurfer/target/release/examples/fs_place_unit
scripts/orchestration/boxed.sh 12 python -m larmorx_validation freesurfer-replay run <run> <step> \
  --work <folder> --command "env PORT=$P CMP_LOG=<log> $PWD/validation/probes/fs-place-surface/cmp_place.sh"
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/prog.py --golden --unit --placed
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/prog.py --step '<surface> 7 50 4 .5'
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/prog.py --defects <larmorx-freesurfer>
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/real_head.py <larmorx-freesurfer> \
  ds000005-sub-01-classic 71 4 <folder> --second T2 -- --mmvol T2syn.mgz T2
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/real_head.py <larmorx-freesurfer> \
  ds000005-sub-01-classic 71 4 <folder> --second T2 --finished aparc+aseg.mgz -- \
  --mm-refine 2 t2 T2syn.mgz t1 brain.finalsurfs.mgz --seg aparc+aseg.mgz
scripts/orchestration/boxed.sh 12 python -P validation/probes/fs-place-surface/heads.py <larmorx-freesurfer> --mode fix \
  --threads 4 --jobs 1 --work <folder>
scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-place-surface/flair_hang.py 20   # FS-1876
```

The steps of a run: `python -m larmorx_validation freesurfer-replay steps <run>` (the `mris_place_surface` steps with
`--curv-map`, `--area-map` or `--thickness` are the map modes, the others the placements).
