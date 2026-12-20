# Validation: FreeSurfer's `defect2seg` (replica)

Status `experimental`. Generated 2026-12-20 on Linux x86_64 from commit `9c01c1bf5f16` with `validation/probes/fs-defect2seg/record.py` (queue item 3.4-31; the whole script).

- **Replica:** crates-freesurfer/larmorx-freesurfer-topology (src/defect2seg/) on the volumes crate's shell model (src/script.rs), running mri_label2label, mri_label2vol and mris_defects_pointset in its process, the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer defect2seg ...`).
- **Reference:** FreeSurfer 8.2.0's official tcsh script ($FREESURFER_HOME/bin/defect2seg) and the files its recon-all runs recorded (oracles/freesurfer-8.2.0/runs/).

## recon-all's recorded steps

`defect2seg --s <subject> --cortex`, once per stream on each of the six heads, replayed with the replay tool (`larmorx_validation freesurfer-replay`, the subject rebuilt as it was before the step, the port at one thread):

- reproduce: 12 steps on 12 runs: 12 reproduced where the original is deterministic; files: 48 identical, 12 log, 12 varies; the segmentation's voxels the same in 12.
- the default: 12 steps on 12 runs: 12 reproduced where the original is deterministic; files: 48 identical, 12 log, 12 varies; the segmentation's voxels the same in 12.

The labels and point sets are identical. `mri/surface.defects.mgz` holds a colour table of random colours (FreeSurfer's FS-04: recon-all sets no `FREESURFER_SEED`, so two official runs differ there too); its voxels are the same. The log differs only where the replay tool expects (dates, times, the process number) and in `uname -a`'s kernel release, updated on the machine since the recording.

## Every option, message and failure

`crates-freesurfer/larmorx-freesurfer-topology/tests/defect2seg_golden.rs` (the example `fs_defect2seg_golden` writes the same inputs for the official script): 37 cases on two surfaces tessellated from 32^3 volumes with defect numbers by vertex, an integer segmentation for the cortex labels, a stand-in `FREESURFER_HOME` and a subject without a label folder: `--s` with and without `--cortex`, `--lh-only`, `--rh-only` and both, the explicit form with both hemispheres and one, `--cortex` without `--s` (FS-1503), `--log` and `--nolog` with `--s` (FS-1508), the temporary folder kept, given and removed, a log in a missing folder, `--sd` (FS-1506), every check, no output, short `--lh` (FS-1507), a missing value, an unknown flag, the usage, `--help`, `--version`, `-version` inside a name (FS-1274), `SUBJECTS_DIR` unset with and without `--s` (FS-1505), `FREESURFER_HOME` unset, `FS_GII`, `PBS_JOBID`, a step that fails, a point set in a missing folder (FS-1400), a label folder missing, an output folder under a file; `FREESURFER_SEED=1234`. Each case's canonical text (status, both streams, every file written, what varies masked), hashed:

- The official script (`prog.py --compare`): **37 of 37 identical** with `reproduce`; the value `cef9651369083ce12265361692b6f46615bbf3652c166d334d3bda63574dd9d1`, the port's `reproduce` on every platform at 1 and 4 threads.
- The default: 28 identical, 9 different each with its notice (FS-01, FS-1274, FS-1400, FS-1503, FS-1505, FS-1506, FS-1507, FS-1508), 0 without one; `ba90ff093f162891cc15f5e5766c3883d1ac43efb104fc29f5616a9e3b176a1a`.

## Real heads, seeded

`prog.py --real`: recon-all's call on the recorded heads' files with `FREESURFER_SEED=1234` (the colour table then fixed), the official script against the port in both modes, every output byte for byte, both streams and the log:

- ds000005-sub-01-classic at 1 thread: reproduce the same, the default the same.
- ds000228-sub-pixar008-v8 at 1 thread: reproduce the same, the default the same.
- ds005454-sub-16-classic at 1 thread: reproduce the same, the default the same.
- ds000005-sub-01-classic at 4 threads: reproduce the same, the default the same.
- ds005454-sub-16-classic at 4 threads: reproduce the same, the default the same.

## Memory

`tests/parity/test_memory_peak.py::test_defect2seg_replica_needs_no_more_memory_than_freesurfer` (recon-all's call on ds000005 sub-01's classic files, one thread; FreeSurfer's peak is its largest program's, the port runs the three programs in one process; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- ds000005-sub-01-classic (reproduce): 326.6 MiB, FreeSurfer 317.8 MiB.
- ds000005-sub-01-classic (fix): 327.6 MiB, FreeSurfer 317.8 MiB.

## Speed

`prog.py --time`: recon-all's call on four runs, FreeSurfer's script and the port alternating in the same rounds at the same thread count (`OMP_NUM_THREADS` for FreeSurfer, whose surface reads have OpenMP loops; `--n-threads` for the port), each call's median over the rounds, summed. Beside the timings: track C's other runs none; beside: track D's relay 72 (mris_sphere builds and runs) and the spec writer's relay 37 (FreeSurfer's mri_ca_register runs); machine load 11 to 20; build b72da8fd (the program's code unchanged in b40459d6), 11:46-11:57.

- 1 thread: 4 calls, 3 rounds; FreeSurfer 71.24 s, port **20.18 s** (the port faster in every call: yes; exit statuses 0: yes).
- 4 threads: 4 calls, 3 rounds; FreeSurfer 69.18 s, port **18.57 s** (the port faster in every call: yes; exit statuses 0: yes).
- 8 threads: 4 calls, 3 rounds; FreeSurfer 66.88 s, port **17.68 s** (the port faster in every call: yes; exit statuses 0: yes).

## Defects

FS-1503 (`--cortex` without `--s` cannot work), FS-1504 (the minutes are the seconds divided by 50), FS-1505 (no `SUBJECTS_DIR` stops the explicit form), FS-1506 (`--sd` ends the script with status 0, nothing done), FS-1507 (`--lh`, `--rh` say three arguments for four), FS-1508 (`--s` ignores `--log` and `--nolog`); the shell's FS-1274, FS-1277, FS-1278. Each corrected by default, FreeSurfer's behaviour with `reproduce` (`docs/findings/freesurfer-defect2seg.md`, closed to clean-room implementers; the behaviour in `specs/defect2seg.md` §5).
