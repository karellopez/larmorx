# `mris_place_surface` as a black box: FreeSurfer's own spread, and a candidate beside it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-place-surface.md`](../../../specs/freesurfer-mris-place-surface.md): `placement.py` holds no FreeSurfer code and no description of its source; it runs the official program through the oracle-output cache, or any command with the same arguments, and measures finished surfaces.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mris-place-surface-compare/placement.py"
$B queue --variants r,e1,v1 --who mine                                                        # the runs still to make, one a line
$B job --head ds005454-sub-16 --hemi lh --variant r --who mine --command '<command line>'     # three placements and the thickness (7 minutes by FreeSurfer's program on this head)
$B band --who mine [--write]                                                                  # every finished run beside the recorded surfaces, vertex by vertex (band.json)
$B tables                                                                                     # band.json as the spec prints it
```

- `--who fs`: FreeSurfer's program; any other name: the runs of `--command`. Folders: `<workspace>/oracles/inputs/fs-place-surface-compare/<head>/`. The recorded heads are read only, copied first.
- No call sets a diagnostic level: the official program's licence check would print the licence file.

## Results

@@PLACERESULTS@@
