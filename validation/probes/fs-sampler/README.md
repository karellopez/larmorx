# fs-sampler: the trilinear sampler against FreeSurfer's (relay 60 of track C)

**Closed to FreeSurfer clean-room implementers** (it names FreeSurfer's functions and runs the replica).

What it shows: FreeSurfer 8.2.0's `MRIsampleVolumeFrame` (`fssample.cpp`, built against the unit oracle
by `build.sh`), the port's general sampler (`sample_volume_frame`) and its `VolumeSampler` (fs.volume's
`sample.rs`, relay 60: the buffer twin of `ByteSampler` for bytes, shorts, unsigned shorts, ints and
floats, which mri_ca_register's float volumes need) on the same seeded 256^3 volume and the same 2^24
points: the FNV-1a hash of every value's bits (they must be equal) and the seconds. Two orders: `random`
(points anywhere in the volume: every sample a cache miss) and `grid` (every voxel moved by a small
rotation and a shift: a resampling's order). One thread (FreeSurfer's function has none).

    validation/probes/fs-sampler/build.sh <workspace>
    cargo build --release -p larmorx-freesurfer-volume --example sampler_bench   (in crates-freesurfer)
    scripts/orchestration/boxed.sh 8 validation/probes/fs-sampler/run_bench.sh <sampler_bench binary>

Measured 2026-12-13 (relay 60, `bench-r60.log`; medians of 3 alternating rounds, seconds for 2^24 samples;
track A's and the clean room's relays ran beside it; the hashes of the three sides equal in every row):

| order | type | FreeSurfer | port, general | port, VolumeSampler |
|---|---|---|---|---|
| grid | float | 0.217 | 0.508 | 0.208 |
| grid | int | 0.216 | 0.525 | 0.198 |
| grid | short | 0.221 | 0.504 | 0.214 (5 rounds, after the two-byte read's one range check) |
| grid | uchar | 0.196 | 0.472 | 0.176 |
| random | float | 1.480 | 2.531 | 1.358 |
| random | int | 1.487 | 2.588 | 1.257 |
| random | short | 1.438 | 2.376 | 1.244 (5 rounds) |
| random | uchar | 0.437 | 1.258 | 0.416 |

`mri_mask-times-r60.json`: the recorded `mri_mask -T 5 brain.mgz brainmask.mgz brain.finalsurfs.mgz`
step (MRImask's loop straight on the buffers, relay 60) on three heads, one thread, 5 alternating rounds
(`validation/probes/fs-speed/time_steps.py --base`): FreeSurfer 0.47-0.48 s, the port 0.48-0.49 s
(before: 0.74-0.75 s); the rest of the port's time is reading and writing the compressed volumes. After zlib's
`longest_match` counted eight bytes at a time (relay 60, `oracles/logs/fs-found-c-r60-tio.log`, 3 rounds): the
port 0.52-0.53 s against FreeSurfer's 0.53-0.57 (the base 0.79-0.81) on the same three heads.
