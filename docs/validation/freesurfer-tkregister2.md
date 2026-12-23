# Validation: FreeSurfer's `tkregister2_cmdl` (replica)

Status `experimental`. Generated 2026-12-23 on Linux x86_64 from commit `1b5def1ab090` with `validation/probes/fs-tkregister2/record.py` (queue items 3.5-26 and 3.5-27).

- **Replica:** `crates-nc/larmorx-nc-tkregister2`, a program of its own under the FreeSurfer/CorTechs Software License Agreement (non-commercial internal research and education by not-for-profit entities), complete (`larmorx-nc-tkregister2 [--upstream-defects reproduce|fix] freesurfer tkregister2_cmdl ...`).
- **Reference:** FreeSurfer 8.2.0's official program (`$FREESURFER_HOME/bin/tkregister2_cmdl`), one thread.

## Options, messages, failures

`check.py`: every option, message and failure, then thirteen ways to give a registration with every output on twelve pairs of volumes (header-only files). Exit status, both streams and every file written, byte for byte: **582 of 582 the same with `reproduce`**; 5 more are names so long that FreeSurfer's library reads or writes memory it does not own.

The golden cases, which every platform runs: 34 of 34 the same; the official program's SHA-256 `ec0d5b8767e49c9fbddc3b13863f957103c25baa2e9e764f5781a6c7da04537f` is the test's; the default `52cc7cd07c4d690c8f8314169e9f7b697187e5e52642b430bbcfbb7030c38c35`.

## Real heads

`real.py`: 6 recorded heads (ds000005-sub-01, ds000228-sub-pixar008, ds002422-sub-02, ds004173-sub-603309, ds005003-sub-RS001, ds005454-sub-16), the movable volume fMRIPrep's BOLD reference of the same subject (the anatomical volume where there is no BOLD): **66 of 66 calls the same with `reproduce`** (status, messages, files).

| Call | Same with `reproduce` | Default |
|---|---|---|
| `bbregister --init-header`: the registration of the headers | 6 of 6 | the same bytes |
| `bbregister --init-rr`: from a linear transform array | 6 of 6 | the same bytes |
| `bbregister` with an intermediate volume | 6 of 6 | the same bytes |
| `bbregister --fslmat`: to FSL's matrix | 6 of 6 | the same bytes |
| `bbregister --lta` (fMRIPrep): to a linear transform array | 6 of 6 | the same bytes |
| `conf2hires`: `orig.mgz` to `rawavg.mgz`, with the array | 6 of 6 | the same bytes |
| `conf2hires`: the way back | 6 of 6 | the same bytes |
| `reg-mni305.2mm`: the talairach.xfm as a registration file | 6 of 6 | differs in 6: FS-1776 |
| `--fstal`: the talairach.xfm read and written back | 6 of 6 | the same bytes |
| `--gca`: the atlas registration | 6 of 6 | the same bytes |
| `--gca-skull`: the one with the skull | 6 of 6 | differs in 6: FS-1777 |

## The default's corrections

The registrations of the default composed again in double precision from the volumes' geometry and the matrix given (`verify_fix.py`, 673 outputs): the largest movement of a corner of a 160 mm cube, and FreeSurfer's own distance from the same registration (large where a defect is corrected: FS-1773 `--int`, FS-1774 `--vox2vox`, FS-1775 `--targ-orientation`, FS-1776 `--fstal`, FS-1789 an `--ltaout` named `.dat`):

| Output | Default | FreeSurfer |
|---|---|---|
| fstal: --freeview (largest movement, mm) | 3.0e-05 | 248 |
| fstal: --ltaout (largest movement, mm) | 4.9e-05 | 260 |
| fstal: --reg (largest movement, mm) | 3.0e-05 | 260 |
| fstal: --xfmout (largest movement, mm) | 3.4e-05 | 274 |
| fstal: the target's geometry in the array (largest number, mm) | 4.8e-08 | 12.2 |
| int: --freeview (largest movement, mm) | 5.1e-05 | 226 |
| int: --ltaout (largest movement, mm) | 6.2e-05 | 226 |
| int: --reg (largest movement, mm) | 3.8e-05 | 226 |
| int: --xfmout (largest movement, mm) | 5.8e-05 | 226 |
| int: the target's geometry in the array (largest number, mm) | 9.5e-08 | 0 |
| lta: --freeview (largest movement, mm) | 4.4e-05 | 4.36e-05 |
| lta: --ltaout (largest movement, mm) | 5.6e-05 | 5.57e-05 |
| lta: --reg (largest movement, mm) | 3.1e-05 | 3.07e-05 |
| lta: --xfmout (largest movement, mm) | 4.3e-05 | 4.32e-05 |
| lta: the target's geometry in the array (largest number, mm) | 9.5e-08 | 0 |
| regheader, --targ-orientation: --freeview (largest movement, mm) | 1.7e-05 | 226 |
| regheader, --targ-orientation: --ltaout (largest movement, mm) | 2.6e-05 | 3.19e-05 |
| regheader, --targ-orientation: --reg (largest movement, mm) | 1.1e-05 | 1.08e-05 |
| regheader, --targ-orientation: --xfmout (largest movement, mm) | 1.9e-05 | 226 |
| regheader, --targ-orientation: the target's geometry in the array (largest number, mm) | 9.5e-08 | 2 |
| regheader: --freeview (largest movement, mm) | 3.8e-05 | 3.8e-05 |
| regheader: --ltaout (largest movement, mm) | 4.4e-05 | 749 |
| regheader: --reg (largest movement, mm) | 3.9e-05 | 3.94e-05 |
| regheader: --xfmout (largest movement, mm) | 4.3e-05 | 4.28e-05 |
| regheader: the target's geometry in the array (largest number, mm) | 9.5e-08 | 0 |
| vox2vox: --freeview (largest movement, mm) | 2.1e-04 | 1.07e+03 |
| vox2vox: --ltaout (largest movement, mm) | 2.6e-04 | 1.07e+03 |
| vox2vox: --reg (largest movement, mm) | 9.0e-05 | 1.07e+03 |
| vox2vox: --xfmout (largest movement, mm) | 1.5e-04 | 1.07e+03 |
| vox2vox: the target's geometry in the array (largest number, mm) | 9.5e-08 | 0 |

## Memory and speed

- `header`, reproduce: larmorx 5.0 MiB, FreeSurfer 9.0 MiB
- `header`, fix: larmorx 5.0 MiB, FreeSurfer 9.0 MiB
- `ltaout`, reproduce: larmorx 5.5 MiB, FreeSurfer 8.8 MiB
- `ltaout`, fix: larmorx 5.5 MiB, FreeSurfer 8.8 MiB

Both programs in turns in one box, one thread each (all FreeSurfer's program has), load 25 of 32 threads, beside the other tracks' relays: a first estimate.

| Call | FreeSurfer, median ms | larmorx, median ms | Runs |
|---|---|---|---|
| `header` | 120.38 | 38.81 | 25 |
| `ltaout` | 121.42 | 39.13 | 25 |
