# recon-all-memory: what a `recon-all` in one process holds, step by step

The replica of `recon-all` runs its programs in its own process. Until 2026-12-30 each of them left its surfaces to the end of the process, as
FreeSurfer's programs do with `exit(0)`: right for a process that ends there, a leak of 0.1 to 0.6 GiB a step in one that goes on
(`larmorx_freesurfer_core::leave`, `docs/findings/freesurfer-recon-all.md`).

```bash
scripts/orchestration/boxed.sh 12 python validation/investigations/recon-all-memory/steps_memory.py \
    <SUBJECTS_DIR>/<subject>/scripts/recon-all.log out.csv -- larmorx-freesurfer freesurfer recon-all -s <subject> ...
```

`peak_mib` is the highest while the program ran, `held_after_mib` what the process still holds when it has ended.

| Run (ds000005 sub-01) | Highest | Largest single program of FreeSurfer's |
|---|---|---|
| the last 29 programs (`-hyporelabel` to `-segstats`), 4 threads, before: `last-steps-before.csv` | 5,544 MiB | 822 MiB |
| the same, after: `last-steps-after.csv` | 658 MiB | 822 MiB |
| the whole head (`-all`, 195 programs), 8 threads, after: `ds000005-sub-01-8-threads.csv` | 1,906 MiB (`mri_ca_label`) | 2,079 MiB (`mri_ca_label`) |

(Before, a whole head reached 6,699 MiB on the Windows laptop.) What stays between the steps, 0.4 to 0.9 GiB, is memory the C library keeps for
the next program: it does not grow over the last hundred steps. `tests/parity/test_memory_peak.py::test_recon_all_replica_gives_its_programs_memory_back`
keeps it so.
