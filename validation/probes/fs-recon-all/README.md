# fs-recon-all: `recon-all`, its helpers and `mri_seg_diff` against FreeSurfer 8.2.0's official programs

**Closed to FreeSurfer clean-room implementers**: the scripts read FreeSurfer's script and run the replica's example
(the behaviour is `specs/recon-all.md`, whose section 10 says how a clean room checks itself).

What it shows: the replica `crates-freesurfer/larmorx-freesurfer-recon` gives the official programs' results with
`--upstream-defects reproduce`, case by case, and by default differs only where it names a defect. Queue items 3.7-01 to 3.7-13
(track A, relays 81 to 84).

- `check.py <set>` (`helpers`, `records`, `steps`, `sbatch` with a stand-in for the queue's program; printed with `-dontrun`: `volumes`, `surfaces`, `last`; real runs: `runs`, `surface-runs`,
  `last-runs`, `long`, `long-runs`, `edits`, `random-runs`, `random-surfaces`, `random-last`, `random-long`, each of the last four also with `:<seed>`): whole runs. The cases, the folder each runs in and the canonical text of a run
  come from the crate's example `fs_recon_probe` (`tests/fs_recon/cases.rs`), the same for both sides. Every run has a
  `/tmp` of its own (`bwrap`), because the script leaves files there. In the real runs both sides run with the same stand-ins for the
  programs of the steps (`tests/fs_recon/stand_in.rs`; the official script finds them first on its `PATH`), so whole streams take seconds.
- `recorded.py steps`: the port's recon-all from the T1-weighted image, its programs played from the recorded runs; every call and the whole
  folder before it must be the recording's. `recorded.py dontrun`: `-dontrun` on the finished recorded subjects, both sides. The longitudinal
  recordings (two time points, their base, one of them longitudinally) and the ones moved to `runs/` after they were made are played at the
  place their steps name (relay 88: their dry runs had compared nothing before, as FreeSurfer's and the port refused the missing folder alike; a dry run without a command counts as a difference now). Nothing is written into the
  recordings (an empty folder is mounted over their `subjects`).
- `smriprep_calls.py`: sMRIPrep's nine calls one after the other on one subject, asked for by sMRIPrep's own interface, which looks at the files between them; 31 scenarios, both sides, compared after every call
  (needs `smriprep` and `nipype` in the environment).
- `variables.py <set>` (`calls`, `flags`, `random`): recon-all's reading of its arguments. A copy of the official script, made at each
  run, writes all its variables and its environment after its checks and ends; the port gives its own at the same place.
- `log_grows.py`: recon-all's log while the registration to the atlas runs, its size every five seconds.
- `flags.py [--check]`: the tables `src/recon_all/flags.rs` (361 rows, 478 names) and `defaults.rs` made from the script.
- `seg_diff_real.py`: `mri_seg_diff` on the six recorded heads.
- `record.py`: `docs/validation/freesurfer-recon-all.{md,json}`.

```bash
source scripts/orchestration/env.sh
(cd crates-freesurfer && cargo build --release -p larmorx-freesurfer-recon -p larmorx-freesurfer-cli --bins --examples)
for s in helpers records steps sbatch volumes surfaces last runs surface-runs last-runs random-runs random-surfaces random-last long long-runs edits random-long; do scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-recon-all/check.py $s --show --json <out>/$s.json; done
for s in steps dontrun; do scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-recon-all/recorded.py $s --json <out>/recorded-$s.json; done
for s in calls flags random; do scripts/orchestration/boxed.sh 8 python -P validation/probes/fs-recon-all/variables.py $s --json <out>/$s.json; done
scripts/orchestration/boxed.sh 10 python -P validation/probes/fs-recon-all/smriprep_calls.py --json <out>/smriprep.json
scripts/orchestration/boxed.sh 6 python -P validation/probes/fs-recon-all/seg_diff_real.py --json <out>/segdiff.json
python -P validation/probes/fs-recon-all/record.py <out> --memory <the memory test's output>
```

The digests the two scripts print go into `tests/recon_official.rs`.
