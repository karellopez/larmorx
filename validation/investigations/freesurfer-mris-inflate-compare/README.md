# `mris_inflate` as a black box: a candidate against FreeSurfer's program

**Open to the clean-room implementer** of [`specs/freesurfer-mris-inflate.md`](../../../specs/freesurfer-mris-inflate.md): `inflate.py` holds no FreeSurfer code and no description of its source; it runs the official program
through the oracle-output cache and compares files. The model that checked the spec's text lies in `../freesurfer-mris-inflate-spec-check/`, **closed** to the clean room.

```sh
T=validation/investigations/freesurfer-mris-inflate-compare/inflate.py
B="scripts/orchestration/boxed.sh 4 python -P $T"       # PYTHONPATH=validation/src, OPENBLAS_NUM_THREADS=1
$B cases                                                  # FreeSurfer's 58 short calls: status and files (half a minute, then from the cache)
$B cases --candidate '<command line>' [--only sphere,lm]  # the candidate's files, streams and exit status against them
$B recorded --candidate '<command line>' [--heads <head>] # recon-all's 24 calls, every value (FreeSurfer's runs: 3 minutes the first time)
$B speed --candidate '<command line>' --head <head> --hemi lh --threads 1,4,8
```

- A candidate is given the call's arguments after its own, in the call's folder; a clean room for its `reproduce` mode adds the option that chooses it.
- **Compared**: the counts, coordinates, faces and tags of the surface file, its command lines up to their time stamps, the sulcal depth's file whole, the exit status, both streams line by line. **Hidden**: the creator's line, time stamps with the user and
  machine after them, the resource usage's values, the minutes, a candidate's notices of defects (`upstream defect FS-...`). Where FreeSurfer crashes any ending is accepted.
- `recorded` runs FreeSurfer's program again (from the cache after the first time) and says so when its files are not recon-all's own.
- Folders: `<workspace>/oracles/inputs/fs-inflate-compare/`. The recorded heads are read only, copied first. No call sets a diagnostic level (`-v`, `-w`, `DIAG`): the official program's licence check would print the licence file.

## Results

- 2026-12-23 (relay 46 of the spec writer): larmorx's replica as the candidate: `cases` 58 of 58 equal under `reproduce`; `recorded` 24 of 24 equal in its default mode, and FreeSurfer's own runs give recon-all's files.
