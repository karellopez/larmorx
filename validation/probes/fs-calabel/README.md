# fs-calabel: mri_ca_label's steps and whole program

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and follows `mri_ca_label`'s `main()`).

- `fscalabel.cpp` -> `<workspace>/oracles/freesurfer-8.2.0-probes/fs-calabel/fscalabel` (`build.sh`, inside
  `scripts/orchestration/boxed.sh`; the unit oracle must be built first): FreeSurfer's own `mri_ca_label.cpp` compiled
  into the probe unchanged (its `main` renamed) with the official build's compiler and flags, so that its file-local
  functions and the atlas functions they call run one at a time on the program's inputs. The file's header comment lists
  the ops; `t <op> <seconds>` lines on standard error give each one's time.
- `check.py [--set aseg|start] [--runs ds000005,...] [--port <calabel_probe>] [--threads N] [--times]`: recon-all's call
  step by step on the recorded heads (`norm.mgz` and `transforms/talairach.m3z` from the recordings), FreeSurfer's side
  through the oracle-output cache, the port's through the atlas crate's example `calabel_probe`; every printed line
  compared (the labels', atlas's and probabilities' FNV-1a 64 hashes after every step, the posterior's bits, the
  messages). FreeSurfer's side takes 35 to 60 minutes a head.
- `program.py [--only ...] [--threads N] [--json out]`: the official program against the port's, 109 command lines on
  small synthetic inputs (fs-careg's cases, and the same with neighbour statistics in the atlas and noise in the image:
  `calabel_probe statistics | noise`), in both modes: status, both streams, every file. `--pins` prints the official
  SHA-256 values that `tests/mri_ca_label_official.rs` pins. No case sets a diagnostic level or flag.

## Results

- 2026-12-22 (relay 79): `check.py`'s set `aseg` up to the topology rule (the likelihood and the ordered probabilities
  are not ported yet) on ds000005 (312 lines), ds000228 (316) and ds005003 (320): every line identical in `reproduce`; by
  default all but the summed posterior's last bits (correctly rounded logarithms), every label the same. `program.py`
  at 2 threads: `reproduce` 108 of 109 identical, 1 not ported (`-debug_voxel`); `fix` 75 identical, 33 different with a
  notice, 1 not ported. The recorded step through the replay tool: `docs/findings/freesurfer-mri-ca-label.md`.
