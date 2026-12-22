# freesurfer-mri-watershed-probe

**Open to FreeSurfer clean-room implementers.** FreeSurfer 8.2.0's `mri_watershed` as a black box
against a candidate (the clean room of `specs/mri_watershed.md`, or the replica): no FreeSurfer code,
the official program run, never read. Written by the spec writer of queue items 3.6-02 to 3.6-06
(track G relay 2, 2026-12-22).

- `compare.py --candidate '<command line>'`: the cases of the spec's §1, §2, §4 and §5 (recon-all's
  call; the program without the atlas; a native, a float and an intensity-corrected input; the
  modes `-wat`, `-wat+temp`, `-first_temp`, `-less`, `-more`, `-atlas`; the watershed's numbers; the
  atlas's options; `-man`, `-dark`; the surfaces and labels; the output's thresholds, masks and
  edits; the atlas's transform in scanner coordinates and as a morph; what cannot be read, stripped
  or written; the command line's failures), each on one recorded head and volumes made from it;
  `--heads`: recon-all's call on the six recorded heads. The first run of the official program takes
  about 25 minutes (then the oracle-output cache answers).

```bash
export LD_LIBRARY_PATH=:/usr/local/cuda-5.0/lib64
export PYTHONPATH=<worktree>/python:<worktree>/validation/src LARMORX_WORKSPACE=<workspace>
scripts/orchestration/boxed.sh 12 python -P \
    validation/investigations/freesurfer-mri-watershed-probe/compare.py --heads \
    --candidate '<program> --n-threads 1 --upstream-defects {mode} freesurfer mri_watershed'
```

How close is close: the fits compare bytes with thresholds at every pass, so one function's last bit
moves the surface by a fraction of a millimetre. FreeSurfer's own program with a correctly rounded
`tanh` in place of the C library's differs from itself in 21 to 14,675 voxels of 1.3 to 2.1 million
(Dice 0.9963 to 1.0000) on five of the six heads (spec §9).
