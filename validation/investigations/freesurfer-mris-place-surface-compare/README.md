# `mris_place_surface` as a black box: FreeSurfer's own spread, and a candidate beside it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-place-surface.md`](../../../specs/freesurfer-mris-place-surface.md): `placement.py` holds no FreeSurfer code and no description of its source; it runs the official program through the oracle-output cache, or any command with the same arguments, and measures finished surfaces.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mris-place-surface-compare/placement.py"
$B recorded --candidate '<command line>' [--heads ds005454-sub-16] [--hemis rh] [--calls area] [--show]   # THE JUDGING RULE (spec §5): 36 placements and 60 maps beside the recordings
$B queue --variants r,e1,v1 --who mine                                                        # the runs still to make, one a line
$B job --head ds005454-sub-16 --hemi lh --variant r --who mine --command '<command line>'     # three placements and the thickness (7 minutes by FreeSurfer's program on this head)
$B band --who mine [--write]                                                                  # every finished run beside the recorded surfaces, vertex by vertex (band.json)
$B tables                                                                                     # band.json as the spec prints it
```

- `--who fs`: FreeSurfer's program; any other name: the runs of `--command`. Folders: `<workspace>/oracles/inputs/fs-place-surface-compare/<head>/`. The recorded heads are read only, copied first.
- No call sets a diagnostic level: the official program's licence check would print the licence file.

- **`recorded` is the rule a candidate is judged by**: recon-all's own command lines (from the recorded logs, four threads), each on the recorded inputs; every coordinate, face and tag, every value of the maps and every line of output must be the recording's (the run's own things aside: the host, times, memory, the threads' shares and numbers, paths). FreeSurfer is not run. Two minutes a hemisphere with the replica.

## Results

- 2026-12-24 (relay 49), `recorded` with larmorx's replica under `reproduce`, ds005454-sub-16's right hemisphere: 8 of 8 equal; one byte of a map changed on purpose: found.

- 2026-12-24 (relay 48 of the spec writer), runs by larmorx's replica under `reproduce` (`r` on four hemispheres: the recorded surfaces bit for bit): `band.json`, `tables`: one last bit of the first surface moves the pial one by 0.140 mm on average, a vertex's thickness by 0.063 (36 runs); a quarter of the volume's voxels by 1: 0.181 and 0.085 (24 runs).
- FreeSurfer's program on the same changed input (`e1`, one hemisphere): every coordinate of the three surfaces and every thickness as the replica's.
