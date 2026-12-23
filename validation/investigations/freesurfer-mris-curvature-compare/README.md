# `mris_curvature` as a black box: a candidate against FreeSurfer's program

The open tool of [`specs/freesurfer-mris-curvature.md`](../../../specs/freesurfer-mris-curvature.md) §4. It runs the official program (never reads it) through the oracle-output cache, one thread, and a candidate on copies of the same files. Its file and stream
comparison is [`../freesurfer-mris-inflate-compare/`](../freesurfer-mris-inflate-compare/README.md)'s.

```sh
export PYTHONPATH=validation/src
B="scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mris-curvature-compare/curvature.py"
$B cases                                                    # FreeSurfer alone: each case's status and files (seconds)
$B cases --candidate '<command line>' [--only w,patch]      # the candidate's files, streams and exit status against them
$B recorded --candidate '<command line>' [--heads <head>]   # recon-all's 24 calls, every value (FreeSurfer's runs: about ten minutes the first time)
$B speed --candidate '<command line>' --head <head> --hemi lh --threads 1,4,8    # {threads} in the command becomes the count
```

- A candidate is given the call's arguments after its own, in the folder of the files; a clean room for its `reproduce` mode adds the option that chooses it.
- Compared: every value of a curvature file, a volume's bytes once decompressed, both streams line by line (a candidate's notices of defects, `upstream defect FS-...`, left out), the exit status. Where FreeSurfer crashes any ending is accepted.
- `cases` runs on fsaverage5's left white surface with its `smoothwm`, `sphere`, `orig` and a patch (made by the tool) beside it. Two cases of the options spec are not here: a name without a dot (FS-1605: the message holds memory) and draws without a seed (FS-04: the clock).
- No call sets a diagnostic level (`-v`, `DIAG`): FreeSurfer's licence check would print the licence file.

## Results

- 2026-12-23 (relay 47 of the spec writer): larmorx's replica as the candidate: `cases` 44 of 44 equal under `reproduce`; `recorded` 24 of 24 equal in its default mode, and FreeSurfer's own runs give recon-all's files (`oracles/logs/fs-curvature-compare-r47-2026-12-23.log`). In its default mode 7 of the 44 cases differ, each a corrected defect or the exactly rounded arccosine of `-curvs`.
