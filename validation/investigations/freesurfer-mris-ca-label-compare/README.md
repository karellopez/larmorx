# `mris_ca_label` as a black box: recon-all's calls, a candidate beside FreeSurfer's program

**Open to the clean-room implementer** of [`specs/freesurfer-mris-ca-label.md`](../../../specs/freesurfer-mris-ca-label.md): `parcellation.py` holds no FreeSurfer code and no description of its source; it runs the official program through the oracle-output cache. The options, messages and failures have their own
tool, [`../freesurfer-mris-ca-label-probe/`](../freesurfer-mris-ca-label-probe/README.md).

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-mris-ca-label-compare/parcellation.py"
$B recorded --candidate '<command line of the candidate>' [--heads ds005454-sub-16] [--atlases aparc]   # 36 calls: files and both streams
$B seeds [--candidate '<command line>'] [--seeds 3]                                                    # other random orders
$B speed --candidate '<command line, {threads} the thread count>' [--threads 1,4,8]                    # in turns; the load is printed: a quiet machine for a final figure
```

Folders: `<workspace>/oracles/inputs/fs-mris-ca-label-compare/`. The recorded heads are read only, copied first. No call sets a diagnostic level: the official program's licence check would print the licence file.

## Results

- 2026-12-23 (relay 48 of the spec writer): larmorx's replica under `reproduce` as the candidate, ds005454-sub-16: 6 of 6 equal, files and streams.
