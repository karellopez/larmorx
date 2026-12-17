# fs-tessellate

**Closed to FreeSurfer clean-room implementers** (it runs the replica). FreeSurfer 8.2.0's
`mri_tessellate` (queue item 3.4-13) against the port, track C relay 63 (2026-12-15).

- `prog.py --golden`: the official program (run by name through the oracle-output cache, one
  thread) on the inputs of the golden cases (`crates-freesurfer/larmorx-freesurfer-topology/tests/
  mri_tessellate_golden.rs`, written by the example `fs_tessellate_golden`: 32^3 volumes), hashed
  as the test hashes the port's run (exit status, both streams with the input's folder masked in the
  reader's message, each surface's bytes up to its command-line tag plus the tag's arguments);
  prints the value the test records with `reproduce`.
- `prog.py --extra <larmorx-freesurfer>`: four cases the golden test cannot hold, the official
  program and the port (`reproduce`) side by side: an output name of 1,100 bytes (FS-1395, an
  abort), a slice of 2,048 x 2,048 voxels (FS-1340, `Cannot calloc()`), `FS_GII=.gii` on recon-all's
  call (the library's tessellation written as GIFTI) and `-no-new` with it.

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-tessellate/prog.py --golden
scripts/orchestration/boxed.sh 16 python -P validation/probes/fs-tessellate/prog.py --extra \
    crates-freesurfer/target/release/larmorx-freesurfer
```

Results (2026-12-15): the 22 golden cases' official value `3de8f49c...` equals the port's with
`reproduce`; the four extra cases the same on both sides (`EXTRA-PASS`). The recorded steps are
replayed with the replay tool (`python -m larmorx_validation freesurfer-replay run <run>
mri_tessellate mri_tessellate:2`): 24 of 24 in both modes; their speed with
`validation/probes/fs-speed/time_steps.py` (`docs/findings/freesurfer-mri-tessellate.md` §3, §4).
The validation record `docs/validation/freesurfer-mri-tessellate.{json,md}` (relay 64, from a
clean commit): `record.py` reads the replays' text (one file per mode), `prog.py --golden`'s and
`--extra`'s output, the memory test's printed lines and `time_steps.py`'s JSON (its docstring has
the command). Relay 64: the digest leaves out a GIFTI file's `UserName` and `Date` values (the
official run comes from the oracle-output cache with the day it was stored; relay 63's `fsgii`
case passed only because both sides ran within the same second).
Never a diagnostic level above 0 on the official program (its licence check prints the licence
file): `prog.py` refuses a `-diag` argument.
