# Validation: FreeSurfer's `mri_watershed` (replica)

Status `experimental`. Generated 2026-12-22 on Linux x86_64 from commit `8f229317e821` with `validation/probes/fs-watershed/record.py` (queue items 3.6-02 to 3.6-06: the whole program).

- **Replica:** crates-freesurfer/larmorx-freesurfer-classic (src/mri_watershed/), with the spherical parameterizations of larmorx-freesurfer-surf (`mrisp`, `mrisp_val`); the larmorx-freesurfer program (`larmorx-freesurfer [--upstream-defects reproduce|fix] freesurfer mri_watershed ...`).
- **Reference:** FreeSurfer 8.2.0's official program ($FREESURFER_HOME/bin/mri_watershed), one thread, and recon-all's recorded calls on the six FreeSurfer reference heads (classic stream).

## recon-all's recorded steps

The skull strip of the classic stream (`-T1 -brain_atlas RB_all_withskull_2020_01_02.gca transforms/talairach_with_skull.lta T1.mgz brainmask.auto.mgz`), replayed (`larmorx_validation freesurfer-replay`); the output volume and the exit status compared:

- `reproduce`: 6 of 6 byte for byte (the provenance aside).
- `fix` (the default): 0 of 6: the correctly rounded `tanh` in place of the C library's moves the surface by fractions of a millimetre, and FS-1661 and FS-1663 are corrected; the brain's overlap with FreeSurfer's (Dice): ds000005-sub-01 0.9963, ds000228-sub-pixar008 1.0000, ds002422-sub-02 0.9970, ds004173-sub-603309 0.9934, ds005003-sub-RS001 0.9965, ds005454-sub-16 0.9495. FreeSurfer's strip of ds005454-sub-16 fails (its atlas registration is wrong there): `docs/findings/freesurfer-mri-watershed.md` section 5.

## Step by step

`validation/probes/fs-watershed/cmp_unit.sh`: FreeSurfer's own source with its state printed at 15 points (volumes, basins, surfaces, histograms, fields, by hash) against the port's: 6 of 6 heads the same at every point, with every printed line and the output volume.

## The whole program against the official one

The open probe `validation/investigations/freesurfer-mri-watershed-probe/compare.py --heads` (its README): the exit status, both streams and every file, case by case: `reproduce` 85 the same, 0 different; `fix` 33 the same, 35 different with a notice, 17 within Dice 0.99 without one, 0 other (COMPARE-PASS).

The brains of the default mode that differ from FreeSurfer's, and the same with the C library's `tanh`, `tanhf` and `atan2f` kept (a build made for this comparison: `tanh_spread.sh`'s header): where that gives FreeSurfer's brain (1), as in 31 of the 38, the last bit of these functions is the only cause; elsewhere what is left is the defects' corrections. The least Dice from the last bit alone: 0.9902.

| case | Dice, the default | Dice, the C library's three functions kept |
|---|---|---|
| `head-ds005454-sub-16` | 0.9495 | 0.9493 |
| `label` | 0.9502 | 0.9503 |
| `ras` | 0.9873 | 0.9872 |
| `native-atlas` | 0.9901 | 0.9901 |
| `float` | 0.9902 | 1 |
| `no-wta` | 0.9909 | 0.9906 |
| `atlas-alone` | 0.9929 | 1 |
| `no-ta` | 0.9931 | 0.9934 |
| `atlas` | 0.9933 | 1 |
| `head-ds004173-sub-603309` | 0.9934 | 0.9936 |
| `more` | 0.9948 | 1 |
| `noT1` | 0.9956 | 1 |
| `h-t` | 0.9956 | 1 |
| `less` | 0.9957 | 1 |
| `plain` | 0.9958 | 1 |
| `n` | 0.9958 | 1 |
| `seeds` | 0.9958 | 1 |
| `center` | 0.9958 | 1 |
| `debug-voxel` | 0.9958 | 1 |
| `brainsurf` | 0.9958 | 1 |
| `shk` | 0.9958 | 1 |
| `native` | 0.9959 | 1 |
| `seed-edge` | 0.9961 | 1 |
| `recon` | 0.9963 | 1 |
| `seeds12` | 0.9963 | 1 |
| `no-seedpt` | 0.9963 | 1 |
| `surf` | 0.9963 | 1 |
| `head-ds000005-sub-01` | 0.9963 | 1 |
| `head-ds005003-sub-RS001` | 0.9965 | 1 |
| `dark` | 0.9970 | 1 |
| `dark0` | 0.9970 | 1 |
| `head-ds002422-sub-02` | 0.9970 | 1 |
| `surf-sras` | 0.9981 | 1 |
| `nu` | 0.9989 | 1 |
| `nu-atlas` | 0.9991 | 1 |
| `priors` | 0.9993 | 1 |
| `first-temp` | 0.9994 | 1 |
| `man` | 0.9998 | 1 |

## How far FreeSurfer's own brain moves

`validation/probes/fs-watershed/input_spread.py`: recon-all's call in the official program, one thread, on `T1.mgz` with some voxels inside the head one unit higher (or lower), three draws each: the Dice of FreeSurfer's brain with its own on the unchanged volume, beside the default's on the unchanged volume (probe at commit `f19bf7271fa6`, the program of the rest of this record).

| head | the default | FreeSurfer, 1 voxel | FreeSurfer, 1 voxel at the brain's edge | FreeSurfer, 100 voxels | FreeSurfer, 1 in 1,000 | FreeSurfer, 1 in 100 |
|---|---|---|---|---|---|---|
| ds000005-sub-01 | 0.9963 | 1.0000 | 1.0000 | 0.9950 to 0.9962 | 0.9918 to 0.9925 | 0.9923 to 0.9929 |
| ds000228-sub-pixar008 | 1.0000 | 1.0000 | 1.0000 | 0.9984 to 1.0000 | 0.9966 to 0.9979 | 0.9948 to 0.9966 |
| ds002422-sub-02 | 0.9970 | 1.0000 | 1.0000 | 0.9883 to 1.0000 | 0.9925 to 0.9928 | 0.9846 to 0.9933 |
| ds004173-sub-603309 | 0.9934 | 1.0000 | 1.0000 | 0.9940 to 1.0000 | 0.9922 to 0.9925 | 0.9916 to 0.9922 |
| ds005003-sub-RS001 | 0.9965 | 1.0000 | 1.0000 | 0.9951 to 1.0000 | 0.9926 to 0.9930 | 0.9878 to 0.9935 |
| ds005454-sub-16 | 0.9495 | 1.0000 | 1.0000 | 0.9538 to 1.0000 | 0.9505 to 0.9612 | 0.9464 to 0.9620 |

One voxel never moves it: a changed byte counts only where it crosses a threshold the surface looks at, while the last bit of `tanh` reaches every vertex at every pass. A hundred voxels (of about 2 to 5 million inside a head) move it on most draws; one voxel in a thousand moves it further than the default does on the five heads whose strip works. On ds005454-sub-16, whose strip fails and where FS-1661 is corrected, the default is as far from FreeSurfer's brain as one voxel in a hundred takes it. The port with `reproduce` gives FreeSurfer's brain on 90 of the 90 changed volumes.

## Each correction alone

`validation/probes/fs-watershed/corrections.py`: the port's `reproduce` with one of FS-1661, FS-1663 and FS-1664 corrected, against FreeSurfer's brain and against the `brainmask.mgz` of the same head's v8 run (SynthStrip's method: another one, on the same grid); the heads a correction reaches:

| head | brain | Dice with FreeSurfer's | Dice with the v8 stream's |
|---|---|---|---|
| ds004173-sub-603309 | FreeSurfer | 1.0000 | 0.9556 |
| ds004173-sub-603309 | FS-1661 alone | 1.0000 | 0.9556 |
| ds004173-sub-603309 | FS-1663 alone | 0.9936 | 0.9560 |
| ds004173-sub-603309 | FS-1664 alone | 1.0000 | 0.9556 |
| ds004173-sub-603309 | the three | 0.9936 | 0.9560 |
| ds004173-sub-603309 | the default | 0.9934 | 0.9559 |
| ds005454-sub-16 | FreeSurfer | 1.0000 | 0.5282 |
| ds005454-sub-16 | FS-1661 alone | 0.9493 | 0.5154 |
| ds005454-sub-16 | FS-1663 alone | 1.0000 | 0.5282 |
| ds005454-sub-16 | FS-1664 alone | 0.9593 | 0.5215 |
| ds005454-sub-16 | the three | 0.9265 | 0.4997 |
| ds005454-sub-16 | the default | 0.9495 | 0.5165 |

On the other heads none of the three changes a voxel.

## Golden cases

`crates-freesurfer/larmorx-freesurfer-classic/tests/mri_watershed_golden.rs`: nine cases on a head of 88^3 voxels made with integer arithmetic, with its own atlas, sphere and shape template, on every platform: `reproduce` `f37f6ff7dc7697f4e602acac1a20a3e99bdab8f362107380385a564f72c9f121` (FreeSurfer's code on the same inputs: `golden.py`), `fix` `b91583a707a05d06e87e7835e698ced8b02f706967a436e1860b6b74e0e500ce`.

## Memory

`tests/parity/test_memory_peak.py` (`MRI_WATERSHED_CASES`, ds000005, one thread; the rule: at most 10 % above FreeSurfer's peak plus 8 MiB):

- `recon-all` (reproduce): larmorx 631.1 MiB, FreeSurfer 806.8 MiB.
- `recon-all` (fix): larmorx 630.3 MiB, FreeSurfer 806.8 MiB.
- `wat` (reproduce): larmorx 294.7 MiB, FreeSurfer 355.0 MiB.
- `wat` (fix): larmorx 294.0 MiB, FreeSurfer 355.0 MiB.

## Speed

`validation/probes/fs-speed/time_steps.py`: the recorded call on each head, both programs alternating in one memory box at the same thread count (FreeSurfer's `OMP_NUM_THREADS`), medians in seconds (measured with the build of commit 0116b1e93b8a, load average 28 to 43 from other work on the machine; the exchange of the shared sphere map's code since then did not slow it: 12.2 s against 13.7 s, alternating):

| head | 1 thread: FreeSurfer / larmorx | 4 threads | 8 threads |
|---|---|---|---|
| ds000005-sub-01-classic | 13.91 / 7.53 | 13.79 / 6.2 | 13.55 / 7.18 |
| ds000228-sub-pixar008-classic | 10.9 / 5.55 | 15.92 / 6.18 | 12.66 / 6.03 |
| ds002422-sub-02-classic | 13.86 / 6.39 | 16.32 / 6.84 | 12.8 / 5.7 |
| ds004173-sub-603309-classic | 12.45 / 6.45 | 16.08 / 5.52 | 11.04 / 4.56 |
| ds005003-sub-RS001-classic | 12.1 / 5.95 | 14.26 / 6.3 | 16.92 / 12.7 |
| ds005454-sub-16-classic | 21.22 / 9.37 | 19.37 / 7.11 | 15.57 / 6.58 |

## Defects

FS-1650 to FS-1671 (`docs/findings/upstream-defects.md`; the mechanisms in `docs/findings/freesurfer-mri-watershed.md`).
