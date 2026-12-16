# coremath-cos

The check of the port of CORE-MATH's newer binary64 cosine (`crates/larmorx-core/src/math/cos.rs`,
`larmorx_core::math::cos`, the default of `Libm::cos`; since 2026-12-15) against its C, newer (commit
`6a07bac94dfc`, the cosine's `cr_cos_moderate` adapted from sin.c, on sin.c's tables) and older (commit
`040ee482a8ca`, the pinned clone, which the port followed before: its own algorithm, 128-bit `dint64_t`
arithmetic); how often glibc 2.35's `cos` (a black box) is not correctly rounded; and the time per call of each.
Made for FreeSurfer's Hamming-windowed sinc (`mri_vol2vol --interp sinc`), whose cosine cost the port its speed
at one thread (track C relay 63, 2026-12-15).

- `build.sh <out> <newer clone> [<older clone>]` compiles `src/binary64/cos/cos.c` of each clone with
  `gcc -O2 -ffp-contract=off -fPIC -shared` (the system's gcc 11.4: `PATH=/usr/bin:$PATH` when another compiler
  comes first) into `libcrcos-new.so` and `libcrcos-old.so`, writes `BUILD_INFO` (each clone's commit and
  `cos.c`'s SHA-256, the compiler) and builds the probe (its own cargo workspace, never part of larmorx's build).
- `coremath-cos <libcrcos-new.so> <libcrcos-old.so> [log2n] [--threads T] [--wc <file.wc>]...` compares the bits
  of `larmorx_core::math::cos` (the FMA copy on this machine; the portable one is checked against it by
  `larmorx-core`'s `fma_copies_are_bit_identical`), of both C versions and of glibc's `cos` on 30 special values
  (zeros, subnormals, the tiny path's and the moderate path's limits, the accurate path's four exceptions,
  infinities, quiet and signalling NaNs), on every case of each `--wc` file at `x` and `-x`, and on `2^log2n`
  arguments of each of eight families (random bit patterns; uniform on (-π, π), the sinc window's arguments;
  uniform on (-1000, 1000); log-uniform magnitudes from 2^-30 to 2^31, either sign; ±32 units in the last place
  around k·π/2 for k < 2^23, the accurate path; huge, from 2^31 to 2^1024; integers and dyadic fractions; 2^-27
  and 2^31 moved by up to 2^16 units in the last place). NaN results equal any NaN against the C (the newer C's
  `cos(-inf)` sets the quiet bit of `-inf`, `0xfff8...`; larmorx keeps the older port's `0x7ff8...`, counted
  apart). Prints the counts and `VERIFY-PASS` (larmorx equals both C versions everywhere) or `VERIFY-FAIL` (exit
  status 1).
- `coremath-cos <new.so> <old.so> --time <log2n>`: nanoseconds per call of larmorx's `cos`, both C versions,
  glibc's `cos` and larmorx's `sin` on `2^log2n` arguments of three families, one thread, five rounds alternating
  the functions, medians.

```bash
git clone https://gitlab.inria.fr/core-math/core-math.git <scratch>/core-math-new   # 6a07bac94dfc
PATH=/usr/bin:$PATH bash validation/probes/coremath-cos/build.sh <scratch>/cos <scratch>/core-math-new \
    <workspace>/tags/core-math
cd <scratch>/cos
scripts/orchestration/boxed.sh 6 ./coremath-cos ./libcrcos-new.so ./libcrcos-old.so 30 --threads 8 \
    --wc <scratch>/core-math-new/src/binary64/cos/cos.wc --wc <workspace>/tags/core-math/src/binary64/cos/cos.wc \
    --wc <workspace>/tags/core-math/src/binary64/sin/sin.wc
scripts/orchestration/boxed.sh 4 ./coremath-cos ./libcrcos-new.so ./libcrcos-old.so --time 22
```

Meaningful on x86-64 Linux with glibc 2.35 (the oracle machine).

## Results (2026-12-15)

`coremath-cos ... 30 --threads 8 --wc` (the three files; log
`<workspace>/oracles/logs/fs-found-c-r63-coremath-cos.log`): larmorx equals the newer and the older C on every
argument (NaN aside for `-inf`, 1 special value); VERIFY-PASS. glibc's `cos` is not correctly rounded on:

| family (2^30 arguments each unless stated) | glibc's `cos` not correctly rounded |
|---|---|
| special values (30) | 0 |
| newer `cos.wc` at ±x (2,215,468) | 546,798 (24.68 %) |
| random bit patterns | 740,738 (0.0690 %) |
| uniform on (-π, π) | 1,474,186 (0.1373 %) |
| uniform on (-1000, 1000) | 1,479,716 (0.1378 %) |
| log-uniform 2^-30 to 2^31 | 813,029 (0.0757 %) |
| ±32 ulp around k·π/2 | 2 (0.0000 %) |
| huge (2^31 to 2^1024) | 1,478,564 (0.1377 %) |
| integers and dyadic fractions | 949,521 (0.0884 %) |
| 2^-27 and 2^31 ±2^16 ulp | 2,261,525 (0.2106 %) |

Time per call (`--time 22`, one thread, medians of 5, three other agents' relays running beside it):

| arguments | larmorx `cos` | newer C | older C | glibc `cos` | larmorx `sin` |
|---|---|---|---|---|---|
| uniform on (-π, π) | 6.60 ns | 9.89 ns | 38.86 ns | 13.00 ns | 6.55 ns |
| log-uniform 2^-30 to 2^31 | 6.91 ns | 9.94 ns | 40.26 ns | 16.95 ns | 18.24 ns |
| huge (2^31 to 2^1024) | 12.63 ns | 11.15 ns | 44.58 ns | 45.44 ns | 12.39 ns |

The older port (`cos_dint.rs`'s `cos_040ee482`, now compiled for the tests only) ran at about the older C's speed.
