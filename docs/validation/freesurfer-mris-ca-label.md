# Validation: FreeSurfer's `mris_ca_label` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `bcd043479c33` with `validation/probes/fs-ca-label/record.py` (queue item 3.5-17: the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-cortex (`src/mris_ca_label/`) on larmorx-freesurfer-surf's `gcsa`; the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mris_ca_label ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mris_ca_label), one thread, and recon-all's recorded calls on the six FreeSurfer reference heads (classic and v8 streams).

## recon-all's recorded steps

The cortical parcellation with the three atlases (`aparc`, `aparc.a2009s`, `aparc.DKTatlas`), both hemispheres, replayed (`larmorx_validation freesurfer-replay`); the annotation and the exit status compared:

- `reproduce`: 72 of 72 byte for byte.
- `fix` (the default): 48 of 72; elsewhere FS-1685 gives a few vertices of small islands the more likely of two labels: at most 45 of 166,573 vertices on the 36 annotations of the classic stream (below).

## The default beside FreeSurfer's own spread

recon-all gives the seed 1234, which orders the vertices of the relabelling. `validation/probes/fs-ca-label/spread.py`: the vertices labelled differently from recon-all's annotation by the default, and by the official program itself with three other seeds:

| annotation | the default, vertices (largest of 12) | FreeSurfer with another seed (36 runs) |
|---|---|---|
| `aparc` | 0 to 2 | 480 to 1456 (0.57 to 0.89 %) |
| `aparc.a2009s` | 0 to 45 | 1513 to 3839 (1.58 to 2.35 %) |
| `aparc.DKTatlas` | 0 to 4 | 381 to 839 (0.41 to 0.64 %) |

The default's change is under 0.028 % of the vertices; another seed changes 0.41 to 2.35 %.

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mris-ca-label-probe/compare.py --random 300` (its README): every option, message and failure, and 300 small atlases drawn at random; the exit status, both streams (but of three cases that print what FreeSurfer's memory held, with `reproduce`) and every file: `reproduce` 400 the same, 0 different; `fix` 73 the same, 327 different with a notice, 0 without one (COMPARE-PASS).

## Golden cases

`crates-freesurfer/larmorx-freesurfer-cortex/tests/mris_ca_label_golden.rs`: eight cases on a subject of 578 vertices with its own atlases and icosahedra, made with whole numbers, on every platform: `reproduce` `c986ca5b7199e0383a887895747dbe36cf8060276b766c1854aacafa60c4f756` (FreeSurfer's program on the same inputs: `golden.py`), `fix` `11f90ffb553e4a41eb68243234e47e19cf5d2992ea1fa4d2ee2ddc0fd03f7ad1`.

## Memory

`tests/parity/test_memory_peak.py` (`MRIS_CA_LABEL_CASES`, ds000005, left hemisphere, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `DKaparc` (reproduce): larmorx 397.9 MiB, FreeSurfer 1093.5 MiB.
- `DKaparc` (fix): larmorx 398.0 MiB, FreeSurfer 1093.5 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: recon-all's calls, both programs alternating in one memory box at the same thread count (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds; a first estimate, load average 40 to 50 from other work on the machine:

| step | 1 thread: FreeSurfer / larmorx | 4 threads | 8 threads |
|---|---|---|---|
| ds000005-sub-01-classic 0067-mris_ca_label | 11.93 / 6.18 | 12.81 / 4.88 | 12.53 / 4.77 |
| ds000005-sub-01-classic 0089-mris_ca_label | 17.66 / 5.38 | 17.44 / 5.63 | 16.56 / 5.59 |
| ds000005-sub-01-classic 0091-mris_ca_label | 13.69 / 5.38 | 14.37 / 4.9 | 12.31 / 4.59 |
| ds005003-sub-RS001-classic 0067-mris_ca_label | 19.02 / 6.45 | 17.12 / 5.81 | 15.4 / 5.32 |
| ds005003-sub-RS001-classic 0089-mris_ca_label | 21.67 / 6.79 | 23.98 / 6.77 | 21.09 / 5.99 |
| ds005003-sub-RS001-classic 0091-mris_ca_label | 16.28 / 6.23 | 17.46 / 7.22 | 15.13 / 5.03 |

Together: 1 thread 0.36 of FreeSurfer's time; 4 threads 0.34 of FreeSurfer's time; 8 threads 0.34 of FreeSurfer's time.

## Defects

FS-1681 to FS-1697 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mris-ca-label.md`).
