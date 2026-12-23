# `mris_fix_topology` as a black box: FreeSurfer's own spread, and a candidate beside it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-fix-topology.md`](../../../specs/freesurfer-mris-fix-topology.md): `topology.py` holds no FreeSurfer code and no description of its source; it runs the official program through the oracle-output cache, or any command with the same arguments, and measures finished surfaces.
The program it measures patches with is prebuilt (`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_topology_fitness`); its source lies in `../freesurfer-mris-fix-topology-spec-check/`, **closed** to the clean room.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mris-fix-topology-compare/topology.py"
$B queue --variants s1,s2 --who mine                                              # the runs still to make, one a line
$B job --head ds005454-sub-16 --hemi lh --variant s1 --who mine --command '<command line>'   # recon-all's call with the seed 1 (100 s to 30 minutes by FreeSurfer's program)
$B same --variants r --who mine [--against recorded|fs]                          # files byte for byte (the provenance aside)
$B fitness --variants s1 --who mine --show                                        # the program's own measure of each patch from the finished surface, beside the run's lines
$B band --variants s1,s2 --who mine --write                                       # per defect: both, and how far each patch lies from the recorded one (band.json)
```

- `--who fs`: FreeSurfer's program; any other name: the runs of `--command` (kept apart by that name). Folders: `<workspace>/oracles/inputs/fs-topology-compare/<head>/`. The recorded heads are read only, copied first.
- Every run adds `-verbose_low`. No call sets a diagnostic level: the official program's licence check would print the licence file.
- **A patch's place**: points a tenth of a millimetre apart over both patches; from each the nearest point of the other; the mean over both areas, the distance 95 % stay within, the largest. Two different triangulations of one surface lie about 0.03 mm apart by it.

## Results

- 2026-12-23 (relay 47 of the spec writer), runs by larmorx's replica under `reproduce`: `same --variants r`: every run of recon-all's own seed gives the recorded files (with `-verbose_low` too); `same --who fs --against replica --variants s1,r`: FreeSurfer's program gives the replica's files with the seed 1 on three hemispheres and with 1234 on one.
- `fitness` on 21 runs (630 defects): 582 in all five terms as the run said; the largest difference of a fitness 0.06.
- `band.json`, `tables`: the spread (`specs/freesurfer-mris-fix-topology.md` §5): eight hemispheres with two runs so far; five more variants under way (`oracles/logs/fs-topology-band-2026-12-23.log`).
