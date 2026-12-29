# Provenance: larmorx-core

## Correctly rounded math (`src/math/`)

**Ported** from CORE-MATH (<https://core-math.gitlabpages.inria.fr/>, MIT licence), commit
`040ee482a8caefe2afe71a3a59d43923d2f0c7e6` (`UPSTREAM.md`); the binary64 cosine (`math/cos.rs`)
from commit `6a07bac94dfc15a8cb5b8864d7478703dfa6e686` (2026-12-15, a planned version step: its
newer algorithm, twice as fast or more, the same bits). The algorithms, tables and
operation order are kept and re-expressed in Rust for round-to-nearest only. Each file
reproduces the original copyright and MIT notice.

| larmorx | CORE-MATH file (sha256) | Verification |
|---|---|---|
| `math/exp.rs` | `src/binary64/exp/exp.c` (`8585fca6a7af…`) | 0 mismatches against mpmath on 2.68 M inputs (all 1.13 M of `exp.wc`); bit-identical to the C built with and without FMA contraction. `exp_in_place` (added 2026-11-03, larmorx's own: the fast path's operations four values at a time for vectorisation, `exp` for the rest) gives `exp`'s bits on 1.8 M tested inputs, both builds |
| `math/sin.rs` | `src/binary64/sin/sin.c` (`cd772a06d75d…`) | 0 mismatches against mpmath (precision ≥ 1184 bits) on about 10.5 M inputs (all of `sin.wc` and `cos.wc` at ±x, random, tiny, huge, multiples of π/2); bit-identical to the C |
| `math/cos.rs` (since 2026-12-15) | `src/binary64/cos/cos.c` at commit `6a07bac94dfc` (`6cb552fba3da…`, blob `6ec8a9044baa…`; last changed by `e47f6991`): the newer cosine, `cr_cos_moderate` adapted from sin.c's on sin.c's tables, which it shares with `math/sin.rs` (`U1`, `U2`, `_T`, `S1u`, `S2u`, `C2u` identical in the two C files; the reductions, `muldd`, `fastsum`, `mhUU` and `u128_tod` the same for the positive arguments the cosine passes them); its own `PS`, `PC`, accurate path and four exceptions. Non-finite arguments keep the older port's results (`cos(±inf)` `0x7ff8...`, the newer C's `-inf` gives `0xfff8...`; `cos(NaN)` the NaN made quiet, as the C) | `validation/probes/coremath-cos/` (gcc 11.4, `-O2 -ffp-contract=off`, as shared libraries; log `<workspace>/oracles/logs/fs-found-c-r63-coremath-cos.log`): bit-identical to the newer C and to the older C (040ee482's, which the older port matched) on 30 special values, on every case of the newer `cos.wc` (1,107,734), the older `cos.wc` (1,090,151) and `sin.wc` (1,974,323) at ±x, and on 8,589,934,592 seeded arguments in eight families (2^30 each: random bit patterns, uniform on (-π, π) and (-1000, 1000), log-uniform from 2^-30 to 2^31, ±32 ulp around k·π/2 for k < 2^23, huge from 2^31 to 2^1024, integers and dyadic fractions, 2^-27 and 2^31 ±2^16 ulp), NaN results aside (the one `-inf`); unit tests against the older port (`cos_dint.rs`'s, kept for them) on the exceptions' neighbours and 40,000 (debug) or 400,000 (release) seeded arguments. Time per call (this machine, one thread, medians of 5): 6.6 ns against the older C's 38.9 ns and glibc's 13.0 ns on (-π, π); 12.6 ns against 44.6 ns and 45.4 ns for huge arguments |
| `math/cos_dint.rs` (the former `math/cos.rs`) | `src/binary64/cos/cos.c` at `040ee482a8ca` (`04bffbc8b483…`): its 128-bit `dint64_t` arithmetic, tables and fast-path helpers, which `math/tan.rs` builds on; the older cosine itself (`cos_040ee482`) compiled for the tests only | as for `sin` (until 2026-12-15 the cosine of every caller) |
| `math/tan.rs` | `src/binary64/tan/tan.c` (`dd662b7af88a…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`, as a shared library) on all 1,077,353 cases of `tan.wc` at ±x and 1,073,741,824 random inputs (random bit patterns, uniform on (-10, 10) and (-2^30, 2^30), log-uniform magnitudes from 2^-30 to 2^1023), FMA and portable copies alike (2026-11-03, for fslmaths' `-tan`; `validation/probes/glibc-double-maths`, `coremath`). tan.c shares cos.c's (040ee482's) tables and 128-bit arithmetic, so `tan.rs` uses `cos_dint.rs`'s (`pub(super)`); its own parts: `inv_dint`, `div_dint`, `Tinv` (transcribed mechanically), its `reduce_fast`, `fast_div`, `tan_fast`, `tan_accurate`. Round to nearest only, errno dropped. The same probe checks `atan2(x, 1)` against CORE-MATH's `cr_atan` (55,760 cases of `atan.wc` at ±x and the random families: identical), the replica's `-atan` |
| `math/powf.rs` | `src/binary32/pow/powf.c` | bit-identical to the C (built with gcc 11, `-ffp-contract=off`) on 1.5 M random inputs and on all 460,475 cases of `powf.wc` |
| `math/log.rs`, `math/dint.rs` | `src/binary64/log/log.c` (`922af9ae4b4b…`), `src/binary64/log/dint.h` (`0da80a15d311…`) | 0 mismatches against mpmath on 1.36 M inputs (all of `log.wc`, plus every input forced through the accurate path); bit-identical to the C on every non-NaN result. larmorx's addition (2026-12-17, for the speed of FreeSurfer's `mri_ca_register` in its default mode): an `x` within 1/16 of 1 is answered by `log1p(x - 1)` (exact subtraction; the same correctly rounded value without the 128-bit accurate path, about 195 ns against 3 ns a call within 2^-14 of 1); bit-identical to the C's `cr_log` on 1,610,629,122 arguments next to 1, in the band, around it and at random, and on all 134,937 cases of `log.wc` (`validation/probes/coremath-log-near1`) |
| `math/expf.rs` | `src/binary32/exp/expf.c` (`598f2e509a12…`) | bit-identical to the C (gcc 11, `-ffp-contract=off`) on all 2^32 inputs; a unit test checks a checksum of every 4099th input, an ignored one of all inputs |
| `math/logf.rs` | `src/binary32/log/logf.c` (`92c878fb172d…`) | as for `expf` |
| `math/asin.rs` | `src/binary64/asin/asin.c` (`08c4d31ad429…`) | bit-identical to the C (gcc 11.4, `-O2`) on all 249,150 cases of `asin.wc` and about 300,000 random inputs (uniform, near ±1, tiny, random bits, rotation-matrix entries), 2026-10-17 |
| `math/acos.rs` | `src/binary64/acos/acos.c` (`ecd617383721…`) | as for `asin`, with `acos.wc` (264,123 cases) |
| `math/atan2.rs` | `src/binary64/atan2/atan2.c` (`404b0db90e53…`), `src/binary64/atan2/tint.h` (`41264d54812a…`) | bit-identical to the C on all of `atan2.wc` (signalling NaNs aside, which C's `strtod` cannot read) and 300,000 random pairs (random bits, comparable magnitudes, exponent differences of 40 to 70, rotation angles) |
| `math/cbrt.rs` | `src/binary64/cbrt/cbrt.c` (`0a86b7a8f433…`) | bit-identical to the C on all of `cbrt.wc` and 300,000 random inputs; round to nearest only (the directed-rounding branches dropped) |
| `math/hypot.rs` | `src/binary64/hypot/hypot.c` (`71d47330651a…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`, as a shared library) on every pair of 16 special values and 536,870,912 random pairs (2^26 in each of eight families: random bit patterns, uniform on (-1, 1), unit-quaternion components, exponent differences 20 to 34, subnormal, near overflow, scaled Pythagorean triples moved by up to 3 ulp, small integers), the FMA copy (the portable one equals it: `fma_copies_are_bit_identical`); log `oracles/logs/confounds-r2diiib-hypot.log`, 2026-11-11 (the confounds' part, for SciPy's `Rotation.as_euler`; `validation/probes/coremath-hypot`); round to nearest only (the directed-rounding branches, the flags and `errno` dropped); the C's wrapping unsigned arithmetic written with wrapping operations |
| `math/pow.rs`, `math/pow/{dint,qint,tables}.rs` | `src/binary64/pow/pow.c` (`b14c65a1d136…`), `pow.h` (`8e28930b514f…`), `dint.h` (`c62a9788d872…`), `qint.h` (`32de9c103880…`) | bit-identical to the C (gcc 11.4, `-O2`) on 5,656,161 inputs: all of `pow.wc` (1,003,179 pairs, and again with -x for its 882,438 integer exponents), random bit patterns, moderate and huge exponents, x near 1, integer and dyadic exponents (exact and midpoint cases), powers of two, results near underflow, the subnormal range and overflow, subnormal x, the JHCT metric's probabilities and exponents, every pair of 38 special values and signalling NaNs; 950,312 of them need the second phase and 78,436 the third (2026-10-18). Also bit-identical in a debug build (no shift overflows). The tables are transcribed mechanically from the C initializers |
| `math/sinf.rs` (`sinf`, `cosf`) | `src/binary32/sin/sinf.c` (`f27c4baa849b…`), `src/binary32/cos/cosf.c` (`3ea4c6d03d32…`) | bit-identical to the C (gcc 11.4, `-O2`) on all 2^32 inputs of each; unit tests check checksums of every 4099th input, an ignored one of all inputs |
| `math/tanhf.rs` | `src/binary32/tanh/tanhf.c` (`a60f385ebc85…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`) on all 2^32 inputs; checksums as for `expf` (2026-10-23, for 3dUnifize's squash) |
| `math/cbrtf.rs` | `src/binary32/cbrt/cbrtf.c` (`36b3c1127013…`) | as for `tanhf` (for 3dUnifize's `-EPI` radius); round to nearest only, the inexact-flag handling dropped |
| `math/acosf.rs` (`acosf`; `Libm::acosf` chooses it or `acosf_glibc` by the mode) | `src/binary32/acos/acosf.c` (`3972539baab1…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`) on all 2^32 inputs (2026-11-13, `validation/investigations/coremath-acosf/`); checksums as for `expf`; the C's `0.0f/0.0f` for \|x\| > 1 is the positive quiet NaN (the processor's sign otherwise), errno and the flags dropped. The `double` `acos` rounded to `float` differs from it on exactly two floats of [-1, 1] (double rounding; same folder) |
| `math/log10f.rs` (`log10f`; 2026-11-16, for FreeSurfer's GCA morph) | `src/binary32/log10/log10f.c` (`1a6c83703332…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`) on all 2^32 inputs (2026-11-16, `validation/investigations/coremath-log10f/`); checksums as for `expf`; a zero gives -inf, `x < 0` the positive quiet NaN `0x7fc00000` glibc's `log10f` gives (the C returns `0xffc00000`; `Libm::log10f`'s two choices then differ only by rounding), a NaN itself quieted; errno and the flags dropped. CORE-MATH's double `log10` rounded to `float` differs from it on one positive float (`0x0efeee7a`, double rounding), glibc 2.35's `log10f` on 29,787,060 of the 2,139,095,039 positive finite floats (same folder) |
| `math/log2.rs` (`log2`; 2026-11-23, for FreeSurfer's joint-histogram costs, `mri_robust_register --cost MI\|NMI\|ECC`) | `src/binary64/log2/log2.c` (`cr_log2`, `as_log2_refine`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`, as a shared library) on every power of two, 22 special values, all 33,238 cases of `log2.wc` at ±x and 2,147,483,648 seeded arguments in eight families (`validation/probes/coremath-log2/`, log `oracles/logs/fs-found-c-r47-coremath-log2-28.log`); the tables transcribed mechanically; round to nearest only, `errno` dropped; `x < 0` gives `f64::NAN` (`0x7ff8...`) as `math/log.rs` does (the C's `0.0 / 0.0` is the target's default NaN) |
| `math/tanh.rs` | `src/binary64/tanh/tanh.c` (`e89441340424…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`, as a shared library) on all 31,440 cases of `tanh.wc` at ±x and 805 million random inputs (log-uniform bit patterns from 2^-80 to 2^6, uniform on (-25, 25) and (-1, 1)), FMA and portable copies alike (2026-10-30, for BET's smoothness weight; `validation/investigations/cleanroom-bet/tanh-verify/`, `coremath`); the tables transcribed mechanically (`coremath_tables.py`); round to nearest only, errno dropped |
| `math/log1p.rs` (`log1p`; 2026-11-24, queue item 3.2-15) | `src/binary64/log1p/log1p.c` (`068da268a928…`, Alexei Sibidanov's) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`) on 6,000,000 arguments (uniform on (-1.25, 1.25) and random bit patterns; `validation/probes/fs-robust/clogrt.c`'s comparison, 2026-11-24); the fast path's tables `rf`, `lf` and the accurate path's `rt`, `ln` transcribed mechanically as bit patterns; `__builtin_fma` is `f64::mul_add`, `__builtin_roundeven` `f64::round_ties_even`; round to nearest only, errno and the flags dropped; `x < -1` the positive quiet NaN (the C's `0.0 / 0.0` is the processor's default NaN) |
| `math/log10.rs` (`log10`; `Libm::log10` chooses it or `log10_glibc` by the mode; 2026-11-14) | `src/binary64/log10/log10.c` (`a83f2e651a55…`), `src/binary64/log10/dint.h` (`3bdfe6175e6d…`) | bit-identical to the C (gcc 11.4, `-O2 -ffp-contract=off`, as a shared library) on 2,147,614,729 arguments: every hard-to-round case of `log10.wc` (65,518) at ±x, 45 special values and powers of ten, and 2^28 in each of eight families (random bit patterns, uniform on (0, 1000), next to 1 where the accurate path runs, log-uniform normal numbers, subnormal numbers, the powers of ten from 1e-323 to 1e308 moved by ±3 ulp, p-values, integers and dyadic fractions), the FMA copy (the portable one equals it: `fma_copies_are_bit_identical`); the C's results equal mpmath's log10 at 400 bits rounded to nearest on all of `log10.wc` and 299,850 seeded arguments (2026-11-14, `validation/probes/coremath-log10/`, logs `oracles/logs/fs-found-c-r22-coremath-log10-*.log`). The accurate path's dint arithmetic, its logarithm, its tables `_INVERSE_2`, `_LOG_INV_2`, `P_2` and the polynomial `P` are log.c's (`coremath_tables.py --check-shared`), so `log10.rs` uses `log.rs`'s (`pub(super)`); its own parts: the fast-path tables `_INVERSE`, `_LOG_INV` (log.c's but for `i = 511, 512`; transcribed mechanically), the normalisation, `d_mul`, `ONE_OVER_LOG10`, the powers-of-ten shortcut, `dint_tod` (its own sticky bit). Round to nearest only, errno and the flags dropped; a NaN argument gives itself quieted and `x < 0` the positive quiet NaN (the C's `0.0 / 0.0` is the processor's default NaN), as glibc's `log10` gives them; glibc 2.35's `log10` is not correctly rounded on 0.02 to 28 % of those families' arguments (the probe's counts) |

**Not ported from CORE-MATH: `math/tanh_glibc.rs`** (2026-10-30), the hyperbolic tangent with glibc
2.35's bits for `reproduce` (BET's smoothness weight, `specs/bet.md` §8.1; GLIBC-06), is a port
of fdlibm 5.3's `s_tanh.c` and `s_expm1.c` as netlib distributes them
(<https://www.netlib.org/fdlibm/>, Sun Microsystems' notice: "Permission to use, copy, modify,
and distribute this software is freely granted, provided that this notice is preserved",
reproduced in the file), with `expm1`'s polynomial in Estrin's order (the pipelined revision
`specs/bet.md` §8.1 names, found by black-box testing), written by BET's clean-room implementer
from those files only (glibc's source never opened); proved equal to the system's `tanh` (glibc
2.35, x86-64) on 12,918,456,348 inputs (`validation/investigations/cleanroom-bet/tanh-verify/`);
unit tests check recorded values and a hash of 2^20 inputs.

**Not ported: `math/cbrtf_glibc.rs`** (2026-10-30), the cube root with glibc 2.35's bits for
`reproduce` (3dUnifize `-EPI`'s radius, GLIBC-05), is a **clean-room implementation**
(Apache-2.0) written only from [`specs/cbrtf.md`](../../specs/cbrtf.md) (the method as
mathematics, its constants as bits) and black-box runs of the system's `cbrtf`, by an implementer
who never opened glibc's source or its translations (`crates-gpl/tools/`); proved equal to glibc
2.35's `cbrtf` on all 2^32 inputs, NaN bits included
([`validation/investigations/cleanroom-cbrtf/`](../../validation/investigations/cleanroom-cbrtf/README.md));
unit tests check the hash of every 4099th input and, ignored, of all inputs.

**Not ported: `math/sincos_glibc.rs`** (2026-11-04: `sin_glibc`, `cos_glibc`, `sincos_glibc`, and
`sin_glibc_sse2`, `cos_glibc_sse2`, glibc's build for CPUs without FMA), the double sine and cosine
with glibc 2.35's x86-64 bits for `reproduce` (GLIBC-07), is a **clean-room implementation**
(Apache-2.0) written only from [`specs/glibc-dbl.md`](../../specs/glibc-dbl.md) (the method as
mathematics, its constants as bits) and black-box runs of the system's functions, by an
implementer who never opened glibc's source (IBM's Accurate Mathematical Library,
LGPL-2.1-or-later), the spec writer's model (`crates-gpl/tools/glibc-dbl-model`) or the spec
writer's `tables.py`. Its tables, `math/sincos_glibc_tables.rs` (the digits of 2/π and table `R`
of sines and cosines of N/128), are generated from their mathematical definitions by
`validation/investigations/cleanroom-glibc-dbl/cleanroom_tables.py` (mpmath; no number from
glibc: the spec's §5.3 documents the 18 low parts of table `R` that are not glibc's, a gap that
changed no result tested). Proved equal to glibc 2.35 on the black-box record's 3.2 × 10^9
arguments (768 of 768 blocks) and 184 special arguments per function, and on 1.18 × 10^10 fresh
arguments per function against the system's `sin`, `cos` and `sincos` (the builds without FMA:
512 of 512 blocks, 5.9 × 10^9 fresh arguments each), NaN bits included
([`validation/investigations/cleanroom-glibc-dbl/`](../../validation/investigations/cleanroom-glibc-dbl/README.md));
unit tests check glibc's hashes on 65,536 seeded arguments of each on every platform.

Differences from the C code, all without effect on the result in round-to-nearest:
- `__builtin_fma` is `f64::mul_add`, which is correctly rounded on every target;
- exception flags and `errno` are not modelled;
- the NaN returned for negative `log` arguments is the canonical quiet NaN on every platform.
- inline hints are `#[inline(always)]` so that the kernels compile into the FMA-enabled copy that `math` selects at run time on x86-64. That changes code generation only; the results are bit-identical, which a unit test checks.

**Ported from Arm's Optimized Routines and fdlibm: glibc 2.35's own functions from permissive
code** (2026-11-04, the user's decision of that day: copied from the FSL replica core, so that the
clean-room originals' `reproduce` gives the originals' bits, and shared by every crate). glibc
2.35 took these functions from Arm's Optimized Routines v19.11 (MIT, "Copyright (c) 1999-2019,
Arm Limited", `LICENSES/MIT-arm-optimized-routines.txt`) and from fdlibm (Sun's notice,
`LICENSES/LicenseRef-fdlibm.txt`) and kept their arithmetic; the translations are made from those
originals, not from glibc's LGPL files (compared line by line when they were first written in
the replica crates, 2026-10-10 to 2026-11-03). They give glibc 2.35's x86-64 bits (the FMA build,
which glibc runs on CPUs with FMA and AVX2, the oracles' build) on every platform: each fused
multiply-add GCC makes in that build (read from `objdump -d` of Ubuntu 22.04's libm.so.6) is a
`mul_add`, and every NaN result is SSE's (`math/x86_nan.rs`, larmorx's own: the default NaN
`0xffc00000`/`0xfff8000000000000` for a NaN made from numbers, the first operand's NaN quieted).
They are for `reproduce` and the replicas only; the defaults stay the correctly rounded functions.

| larmorx | Translated from | Until 2026-11-04 in | Verification |
|---|---|---|---|
| `math/sincosf_glibc.rs` (`sinf_glibc`, `cosf_glibc`, `sincosf_glibc`; the SSE2 build `*_glibc_sse2`) | Arm `math/sincosf.h`, `sincosf.c`, `sinf.c`, `cosf.c`, `sincosf_data.c` | `larmorx-nc-core` `glibc_float.rs`, `larmorx-afni-replica` `sincosf.rs` (the SSE2 build there) | all 2^32 inputs of each against glibc 2.35 (FMA build; the SSE2 build against glibc's forced by `GLIBC_TUNABLES=glibc.cpu.hwcaps=-AVX2,-FMA`) and against both earlier translations: 0 differ, NaN bits included |
| `math/logf_glibc.rs` | Arm `math/logf.c`, `logf_data.c` | `glibc_float.rs` | all 2^32 inputs against glibc and the earlier translation: 0 differ |
| `math/expf_glibc.rs` (and `__exp2f_data`) | Arm `math/expf.c`, `exp2f_data.c` | `glibc_float.rs` | as `logf_glibc` |
| `math/powf_glibc.rs` | Arm `math/powf.c`, `powf_log2_data.c` | `glibc_float.rs` | 1,610,612,736 sampled pairs in six families (TFCE's, negative bases, subnormals, the overflow and underflow limits, random bits) and every pair of 174 special values, against glibc and the earlier translation: 0 differ |
| `math/exp_glibc.rs` (and `__exp_data`) | Arm `math/exp.c`, `exp_data.c`, `math_config.h` | `glibc_double.rs` | 1,610,612,736 sampled arguments in six families and 174 special values: 0 differ |
| `math/log_glibc.rs` | Arm `math/log.c`, `log_data.c` | `glibc_double.rs` | as `exp_glibc` |
| `math/pow_glibc.rs` | Arm `math/pow.c`, `pow_log_data.c` | `glibc_double.rs` | 1,073,741,824 sampled pairs in eight families (BET's exponents, x near 1 with large y, negative bases, the limits, subnormal x, tiny and huge y, random bits) and every pair of 174 special values: 0 differ |
| `math/log2_glibc.rs` (2026-11-23, for FreeSurfer's joint-histogram costs) | Arm `math/log2.c`, `log2_data.c`, without `HAVE_FAST_FMA` (glibc 2.35's x86-64 `log2` has one build, without fused operations: Arm's v19.11 built that way equals the system's `log2` on 402,653,199 arguments, NaN bits included, the `HAVE_FAST_FMA` form with FMA code differs on 175,963; measured, glibc's code not read) | – (new) | `validation/probes/coremath-log2/`: equal to the system's `log2` (glibc 2.35-0ubuntu3, x86-64) on every argument of the CORE-MATH comparison (2,147,552,192), NaN bits included; the seeded hash of its unit test recorded from the system's `log2` |
| `math/atanf_glibc.rs` (`atanf_glibc`, `atan2f_glibc`) | glibc 2.35's fdlibm copies `sysdeps/ieee754/flt-32/s_atanf.c`, `e_atan2f.c` (Sun's notice only) | `larmorx-nc-core` `fdlibm.rs` | `atanf` all 2^32 inputs, `atan2f` 1,342,177,280 sampled pairs in five families (rotation-like, exponent differences beyond 60, `x = ±1`, ...) and every pair of special values: 0 differ |
| `math/tanhf_glibc.rs` (`tanhf_glibc`, `expm1f_glibc`; 2026-11-13) | glibc 2.35's fdlibm copies `sysdeps/ieee754/flt-32/s_tanhf.c`, `s_expm1f.c` (Sun's notice only; SHA-256 `dacb3c557d21…`, `b3b864ad6abe…`) | `larmorx-afni-replica` `fdlibm.rs` (still its own) | all 2^32 inputs of each against glibc 2.35 and against the AFNI replica's translation: 0 differ, NaN bits included (16,777,214 NaN results each) |
| `math/acosf_glibc.rs` (`acosf_glibc`; 2026-11-13) | glibc 2.35's fdlibm copy `sysdeps/ieee754/flt-32/e_acosf.c` (Sun's notice only; `60a8c9b2d144…`); for `\|x\| > 1` the result of glibc's SVID wrapper (`acosf@@GLIBC_2.2.5`), measured as a black box, not translated | – (new) | all 2^32 inputs against glibc 2.35's `acosf`: 0 differ, NaN bits included (2,164,260,862 NaN results) |
| `math/log10_glibc.rs` (`log10_glibc`; 2026-11-14) | glibc 2.35's fdlibm copy `sysdeps/ieee754/dbl-64/e_log10.c` (Sun's notice only; `55570c500ba6…`) over `log_glibc` (the FMA build's `__ieee754_log`); for `x <= 0` the results of glibc's SVID wrapper (`log10@@GLIBC_2.2.5`), measured as a black box, not translated | – (new) | `verify double`: 1,610,612,910 inputs (the six `log` families and 174 special values) against glibc 2.35's `log10`: 0 differ, NaN bits included; the unit test's seeded hash equals glibc's own (ctypes); `coremath-log10` (2026-11-14): 2,147,614,729 more arguments, 0 differ. Since then `reproduce` only: `log10` (CORE-MATH's) is the default |
| `math/log10f_glibc.rs` (`log10f_glibc`; 2026-11-16, track A relay 38 of FreeSurfer's foundations) | glibc 2.35's fdlibm copy `sysdeps/ieee754/flt-32/e_log10f.c` (Sun's notice only; `659d90e01161…`) over `logf_glibc` (the FMA build's `__ieee754_logf`); for `x <= 0` the results of glibc's SVID wrapper (`log10f@@GLIBC_2.2.5`), measured as a black box, not translated | – (new) | `verify float`: all 2^32 inputs against glibc 2.35's `log10f`: 0 differ, NaN bits included (2,155,872,254 NaN results; `validation/investigations/glibc-maths/result-float-2026-11-16.json`); the unit test's sampled hash recorded after it. For the replicas (FreeSurfer's `GCAMwriteMRI`); no correctly rounded default yet |

The tool, its sample families and its results: `validation/investigations/glibc-maths/`; the
check against the replica core's translations: `crates-nc/larmorx-nc-core/tools/glibc-float-verify
copy`. Unit tests check glibc's hash of every 4099th input of each one-argument float function and
of 65,536 seeded arguments of the others (recorded from glibc 2.35 on Linux x86-64), on every
platform. On x86-64 each function with fused multiply-adds has an FMA-compiled copy chosen at run
time (the same bits; a unit test checks it).

## vnl's SVD (`src/vnl_svd.rs`)

**Ported** from VXL as bundled with ITK v5.4.5 (BSD; LINPACK and reference BLAS from
netlib):
- `core/vnl/algo/vnl_svd.hxx`;
- `vnl_matrix_inverse.h`;
- `v3p/netlib/linpack/dsvdc.c`;
- `v3p/netlib/blas/{dnrm2,ddot,daxpy,dscal,dswap,drot,drotg}.c`.

It is bit-exact with `itk::Matrix::GetInverse` on 2,000 random matrices
(`docs/findings/itk-transforms.md`). `vnl_inverse` is the same inverse for any `n × n` matrix
(2D and 4D image geometries); it equals `vnl_inverse3` bit for bit in 3D.

## ITK's computation types (`src/itk_real.rs`)

**Ported** from ITK v5.4.5 (Apache-2.0): `itk::Math::Floor` and `RoundHalfIntegerUp` as
built on x86-64 (`Modules/Core/Common/include/itkMathDetail.h`, the SSE2 branch:
`round_half_to_even(2x ∓ 0.5) >> 1`, computed in the argument's type), and
`itk::Matrix<T, 3, 3>::GetInverse` (`itkMatrix.h`: vnl's determinant compared with 0, then
`vnl_matrix_inverse<T>`). The trait itself is larmorx's own, and so is the way the rounding
to an integer is computed below 2^51 in magnitude (one addition of 1.5·2^52 and the result's
bits, the same integer as `cvtsd2si`'s round to nearest, ties to even; tested against the
general method).

## vnl's float SVD (`src/vnl_svd_f32.rs`)

**Ported** from the same VXL files in single precision, as `vnl_svd<float>` runs them:
`core/vnl/algo/vnl_svd.hxx` (`vnl_svd`, `solve`), `vnl_linpack` (`ssvdc`),
`v3p/netlib/linpack/ssvdc.c`, `v3p/netlib/blas/{snrm2,sdot,saxpy,sscal,srot,srotg}.c`. As in
the f2c code, `snrm2` and `srotg` take the square root in double (`sqrt` of a `doublereal`)
and round to float. ITK's B-spline filters solve one small system with it, for the
coefficients that refine a control-point lattice (`larmorx_image::bspline::kernel`); the
coefficients are bit-identical to ITK's for orders 1 to 5 (probed against the ITK 5.4.5 build
of the ANTs oracle). `vnl_inverse3_f32` is `vnl_matrix_inverse<float>` of a 3×3 matrix
(`vnl_svd.hxx`: `zero_out_absolute`, `pinverse`; `vnl_matrix<float>::operator*`), as
`itk::Matrix<float, 3, 3>::GetInverse` uses it, and `vnl_determinant3_f32` is
`vnl_determinant(row0, row1, row2)` (`core/vnl/algo/vnl_determinant.hxx`).

## Integer powers (`src/math/powi.rs`)

**Original larmorx code**, not a port. `powi(x, n)` raises the mantissa of `x` to the power
`n` as a big integer and rounds once (to nearest, ties to even, subnormals included), so the
result is the correctly rounded `x^n`. It replaces the C library's `pow(z, n)` in SciPy's
B-spline prefilter (`larmorx_interp::ndimage`). Verified against exact rational arithmetic
(Python `fractions`) on 26,000 cases: the six SciPy pole values and four other bases, each
with `n` = 0 to 2,599, through underflow and overflow: 0 mismatches. glibc 2.35's `pow`
differs from the exact value in 6 of them, all below 1e-100
(`docs/findings/scipy-ndimage.md`).

## vnl's eigensystems (`src/vnl_eigen.rs`)

**Ported** from VXL as bundled with ITK v5.4.5 (BSD; EISPACK from netlib), for ITK's
`ImageMomentsCalculator` and ANTs' `antsAI` (A4 part 3):
- `core/vnl/algo/vnl_symmetric_eigensystem.hxx` (`vnl_symmetric_eigensystem_compute`: the
  row-major data handed to Fortran as it is, so EISPACK reads the transpose);
- `core/vnl/algo/vnl_real_eigensystem.cxx` (the eigenvalues; a complex pair copied as
  `(wr[c], ±wi[c])`);
- `v3p/netlib/eispack/{rs,tred2,tql2,pythag}.c` and `{rg,balanc,elmhes,hqr2}.c` (the
  eigenvalue part of `hqr2`, with every update of the Hessenberg matrix it makes; `eltran`,
  the eigenvector accumulation and back-substitution and `balbak` do not change the
  eigenvalues and are not ported).

Bit-identical to the oracle's VNL (ITK 5.4.5 as built for `oracles/ants-2.6.5`, GCC 14.3) on
21,000 cases (2×2 to 4×4): symmetric matrices exact and symmetric only up to rounding (as
`ImageMomentsCalculator` forms them), diagonal ones with repeated eigenvalues, the orthogonal
matrices of their eigenvectors, general matrices and signed permutations, with the product of
the eigenvalues as `std::complex<double>` (a scratch harness linking the oracle's libraries).

## vnl's closed-form determinants and inverses (`src/vnl_fixed.rs`)

**Ported** from the same VXL: `core/vnl/vnl_det.hxx`, `core/vnl/algo/vnl_determinant.hxx`
(1 to 4 rows), `core/vnl/vnl_inverse.h` (2×2 to 4×4). Bit-identical to the oracle's VNL in the
same comparison (`vnl_svd` of a sum of outer products, `V·Uᵀ`, its inverse and determinant).

**NaNs included** (2026-11-13): `src/vnl_fixed/sse.rs` writes each expression with the operands of
every `+` and `*` in the order GCC 8.4.0 gives ITK 4.13.2's instances at `-O3 -msse2
-mfpmath=sse` (x86-64 passes on the first operand's NaN where two meet), each operation through
`ItkReal::sse_add`/`sse_sub`/`sse_mul`/`sse_div` (`src/itk_real.rs`, on `math::x86_nan`), so NaN
results carry x86-64's signs and payloads on every platform. The file is generated by
`validation/probes/fs-vnl/order/orders.py --rust`, which reads the order from the object code
(`symexec.py`, a symbolic executor of SSE instructions) and checks that every tree is the source's
value with only `+` and `*` operands swapped; the `float` and `double` instances differ in the 2×2
and 4×4 inverses (`ItkReal::vnl_inverse2`, `vnl_inverse4`). `src/vnl_fixed/cases.rs` draws the
matrices with non-finite and extreme entries the checks use. Checked bit for bit against ITK
4.13.2's own instances (`validation/probes/fs-vnl`, family `order`, scale 1: 1,949,491 values,
1,343,719 of them NaNs, 0 differences, the same with the port computing as on AArch64; scale 50,
log `oracles/logs/fs-found-c-r9-order-50.log`: 97,476,037 values, 67,194,186 NaNs, 0
differences); the unit
tests `vnl_fixed::tests::nan_bits_are_x86_64s` (a digest of the exact bits) and
`the_float_and_double_inverses_take_their_own_operand_order` pass under `nan_trap.c`'s
`NAN_TRAP_ARM=1`, debug and release (`docs/findings/vnl-netlib.md`, F-VNLN-5). `vnl_qr`'s NaNs
(the QR above 4 rows): the next section.

## vnl's QR decomposition (`src/vnl_qr.rs`)

**Ported** from VXL as bundled with ITK v5.4.5 (BSD-3-Clause; LINPACK and reference BLAS from
netlib; the file's SPDX header is `Apache-2.0 AND BSD-3-Clause`), as ITK's
`LandmarkBasedTransformInitializer` solves its affine normal equations
(`vnl_qr<double>(Q).solve(C)`, `antsAI -b` with `Affine`):
- `core/vnl/algo/vnl_qr.hxx` (the constructor's transpose into column-major storage, `solve`
  of a vector and its rank-deficiency message on `std::cerr`, `solve` of a matrix column by
  column);
- `v3p/netlib/linpack/dqrdc.c` (Householder QR without pivoting, `job = 0`) and `dqrsl.c`
  (job 100: `Qᵀb` and the back substitution);
- `v3p/netlib/blas/{dnrm2,ddot,daxpy,dscal}.c` (shared with `vnl_svd.rs`).

Bit-identical to the oracle's VNL (ITK 5.4.5 as built for `oracles/ants-2.6.5`, GCC 14.3) on
the affine landmark fits of random landmark sets, 2D and 3D (part of the 50,000 fits of
`larmorx_registration::landmark`); a scratch harness linking the oracle's libraries.

## Eigen's self-adjoint eigensolver (`src/eigen_sym.rs`)

**Ported** from Eigen 3.4.90 as bundled with ITK v5.4.5
(`Modules/ThirdParty/Eigen3/src/itkeigen/Eigen/src/`), **MPL-2.0**: the file is a Modification
of Eigen's files and carries `Apache-2.0 AND MPL-2.0` and Eigen's notice (NOTICE lists it).
For `SymmetricEigenAnalysisFixedDimension<4, Matrix<double, 4, 4>, ...>` (ITK v5.4.5,
`Modules/Core/Common/include/itkSymmetricEigenAnalysis.h`), as `LandmarkBasedTransformInitializer`
computes Horn's versor (`VersorRigid3DTransform`, `antsAI -b` in 3D):
- `Eigenvalues/SelfAdjointEigenSolver.h` (`compute`, `computeFromTridiagonal_impl`,
  `tridiagonal_qr_step`, the final selection sort);
- `Eigenvalues/Tridiagonalization.h` (`tridiagonalization_inplace`,
  `tridiagonalization_inplace_selector`'s generic path);
- `Householder/Householder.h` (`makeHouseholderInPlace`, `applyHouseholderOnTheLeft`),
  `Householder/HouseholderSequence.h` (`evalTo`);
- `Jacobi/Jacobi.h` (`makeGivens`, `applyOnTheRight`);
- `Core/products/SelfadjointMatrixVector.h` (the column-major lower-triangle kernel: the
  solver's `EigenvectorsType` is column-major whatever the input's storage order) and
  `Core/products/SelfadjointRank2Update.h` (`Lower`).

Bit-identical to the solver compiled with the oracle's flags (GCC 14.3, `-O3 -march=corei7`,
SSE4.2: for a 4 × 4 matrix every vectorised kernel keeps the scalar order of operations) on
650,003 matrices: random of every scale, Horn matrices of random landmark sets, repeated
eigenvalues, tiny subdiagonals, singular ones; a scratch harness.

`self_adjoint_eigen_3` (2026-12-23): the same solver for 3 × 3 matrices in float and double, with
`Tridiagonalization.h`'s closed form for that size (`tridiagonalization_inplace_selector<MatrixType, 3,
false>`), as `itk::DiffusionTensor3D::ComputeEigenAnalysis` runs it for antsApplyTransforms'
tensors (bit-identical in that program's parity cases `kinds/tensors/*`).


## numpy's float32 logarithm (`src/math/logf_numpy.rs`)

**Ported** from numpy 2.5.4 (BSD-3-Clause, `tags/numpy-2.5.4`, identical in 2.3.5):
`numpy/_core/src/umath/loops_exponent_log.dispatch.c.src` (`simd_log_FLOAT`, one lane of it, and
its helpers `fma_get_exponent`, `fma_get_mantissa`, `avx512_get_exponent`, `avx512_get_mantissa`),
the constants `NPY_COEFF_{P,Q}{0..5}_LOGf` of `numpy/_core/src/umath/npy_simd_data.h` and
`NPY_LOGE2f`, `NPY_SQRT1_2f` of `numpy/_core/include/numpy/npy_math.h`. The file carries
numpy's notice. Each `fmadd` is `mul_add`; an FMA-compiled copy is chosen at run time on x86-64
(the same bits). Equal to `numpy.log` on `float32` arrays (numpy 2.3.5 and 2.5.4, Linux x86-64,
the AVX-512 and the AVX2/FMA3 dispatch paths) on all 2^32 inputs
(`validation/investigations/t2smap/numerics/`); unit tests check recorded values.

## numpy's float32 exponential (`src/math/expf_numpy.rs`, the field maps' part B)

**Ported** from numpy 2.5.4 (BSD-3-Clause, `tags/numpy-2.5.4`, identical in 2.3.5):
`numpy/_core/src/umath/loops_exponent_log.dispatch.c.src` (`simd_exp_FLOAT`, one lane of it, and
its helpers `simd_range_reduction`, `fma_scalef_ps`, `avx512_scalef_ps`), the constants
`NPY_COEFF_*_EXPf`, `NPY_CODY_WAITE_LOGE_2_*f`, `NPY_RINT_CVT_MAGICf` of
`numpy/_core/src/umath/npy_simd_data.h` and `NPY_LOG2Ef` of `numpy/_core/include/numpy/
npy_math.h`. The file carries numpy's notice. Each `fmadd` is `mul_add`. Equal to `numpy.exp` on
`float32` arrays (numpy 2.3.5 and 2.5.4, Linux x86-64) on all 2^32 inputs, on the AVX-512 and the
AVX2/FMA3 paths (`validation/investigations/sdcflows-fieldmap-b/check_numpy.py --expf`); it
serves `reproduce` (scikit-image's random walker), `expf` stays larmorx's default.

## numpy's reductions and percentiles (`src/numpy/`)

**Ported** from numpy 2.5.4 (BSD-3-Clause; the same code paths in 2.3.5) and SciPy 1.18.1
(BSD-3-Clause; the same in 1.15.3), for the replicas of Python programs (tedana's `t2smap`):
- `numpy/reduce.rs`: the pairwise sum `@TYPE@_pairwise_sum` (`numpy/_core/src/umath/loops_utils.h.src`)
  and its use by the float `add` loop's reduce branch (`loops_arithm_fp.dispatch.c.src`); the
  identity as initial value (`umath/reduction.c`, `legacy_array_method.c`'s
  `get_initial_from_ufunc`); `_mean`, `_var`, `_std` (`numpy/_core/_methods.py`); `nansum`,
  `nanvar`, `nanstd`, `_replace_nan`, `_divide_by_count` (`numpy/lib/_nanfunctions_impl.py`);
  `average` (`numpy/lib/_function_base_impl.py`). The order of a sum over an outer axis
  (accumulation in index order) is numpy's iterator's, established by measurement.
- `numpy/quantile.rs`: `percentile`, `_quantile`, `_get_indexes`, `_get_gamma`, `_lerp`,
  `_QuantileMethods`' `linear` and `higher` (`numpy/lib/_function_base_impl.py`),
  `nanpercentile`, `_nanquantile_ureduce_func`, `_nanquantile_1d`, `_remove_nan_1d`
  (`_nanfunctions_impl.py`), `apply_along_axis`'s output type (`numpy/lib/_shape_base_impl.py`);
  SciPy's `scoreatpercentile` and `_compute_qth_percentile` (`scipy/stats/_stats_py.py`).
- `numpy/umath.rs`: which C library function numpy's x86-64 Linux wheels call for `float64`
  `exp` and `log` without AVX-512 (`loops_exponent_log.dispatch.c.src`'s `DOUBLE_exp`,
  `DOUBLE_log`; the symbols `exp@GLIBC_2.2.5`, `log@GLIBC_2.2.5` they bind, whose negative
  logarithm is C's positive `NAN`: measured, glibc's source not read).

- `numpy/reduce.rs`'s `SumOrder`, `add_reduce_ordered`, `std_ordered` (field maps part B): numpy
  2.2 and older add a whole contiguous array in chunks of `NPY_BUFSIZE` (8192) elements (the
  buffered reduction's inner loop), numpy 2.3 onwards pairwise over the whole array (the
  iterator's buffering rewrite); established by measurement against numpy 2.2.6 (fMRIPrep
  25.2.6's image) and 2.3.5 (`validation/investigations/sdcflows-fieldmap-b/`).
- `numpy/dot.rs` (field maps part B; moved from `larmorx-sdcflows`' `blas.rs`): numpy's
  `FLOAT_dot`/`DOUBLE_dot` and `cblas_matrixproduct`'s one-element case
  (`numpy/_core/src/multiarray/arraytypes.c.src`, `common/cblasfuncs.c`) over OpenBLAS 0.3.34's
  Haswell `sdot`/`ddot` (`kernel/x86_64/sdot.c`, `sdot_microk_haswell-2.c`, `ddot.c`,
  `ddot_microk_haswell-2.c`; BSD-3-Clause, the OpenBLAS notice in the file): the kernels' lane
  order, the tails (the `ddot` tail measured unfused). `matvec_f64` (field maps part B, relay 20):
  `cblas_matrixproduct`'s matrix-vector shapes (`common/cblasfuncs.c`, numpy 2.5.4 and 2.3.5)
  over OpenBLAS 0.3.34's `cblas_dgemv` (`interface/gemv.c`: row-major to the transposed
  column-major product, one thread below 460,800 elements) and the Haswell `dgemv_t`
  (`kernel/x86_64/dgemv_t_4.c`, `dgemv_t_microk_haswell-4.c`; the same files in 0.3.30): the
  blocks of 2048 rows, the 4 x 4 assembly kernel's lanes, the SSE2 4 x 2 and 4 x 1 kernels,
  `add_y`, the C tails' contractions (measured against numpy 2.3.5 and 2.5.4).
- `numpy/histograms.rs` (field maps part B): `linspace` (`numpy/_core/function_base.py`) and
  `histogram`'s equal-bin path with `_get_outer_edges`, `_get_bin_edges`, `_unsigned_subtract`
  (`numpy/lib/_histograms_impl.py`), numpy 2.5.4 (the same values in 2.3.5).

Each file carries numpy's (and SciPy's) notice. Bit-identical to numpy 2.3.5 / SciPy 1.15.3 and
numpy 2.5.4 / SciPy 1.18.1 on the seeded cases of
`validation/investigations/t2smap/numerics/check_numerics.py` (every shape and axis tedana
reaches, lengths around the pairwise blocks, axes of length 1, NaN, signed zeros, infinities).

- The confounds' part, relay 2d-iii-c (2026-11-11), numpy 2.5.4, 2.3.5 and 2.2.6 (BSD-3-Clause):
  `numpy/reduce.rs`'s `add_reduce_axis_in`, `mean_axis_in`, `var_axis_in`, `std_axis_in` (numpy
  2.2's buffered reduction cuts a row longer than 8192 along the innermost axis into chunks of
  8192; established by measurement, `validation/investigations/confounds/probe_reduction_orders.py`),
  `mean_ordered`, `var_ordered`, `cumsum` (`add.accumulate`), `extreme` (`minimum.reduce`,
  `maximum.reduce`: `umath/loops_minmax.dispatch.c.src`'s NaN propagation; the sign of a zero tie
  is IEEE 754-2019's, not the CPU-dependent one numpy's SIMD lanes give:
  `probe_minmax_zero_sign.py`); `numpy/quantile.rs`'s `percentile_rank_axis` (`_QuantileMethods`'
  `lower` and `higher`, `percentile`'s `q / a.dtype.type(100)` of numpy 2.2 and 2.3 and `q / 100` of
  2.5, `_quantile`'s `supports_integers` path with `slices_having_nans`) and `searchsorted`
  (`npysort/binsearch.cpp`: numpy 2.2 and 2.3's `[min, max)` bisection, numpy 2.5's halving from
  base 0; `numpy_tag.h`'s NaN-aware `less`); `numpy/umath.rs`'s `nan_to_num`
  (`numpy/lib/_type_check_impl.py`) and `diff_axis` (`numpy/lib/_function_base_impl.py`'s
  `diff`); `numpy/polynomial.rs`: `Legendre.basis(deg)(x)` (`numpy/polynomial/_polybase.py`'s
  `basis` and `__call__`, `polyutils.py`'s `mapdomain`/`mapparms`, `legendre.py`'s `legval`, whose
  Clenshaw steps numpy 2.3 rewrote: both forms). Bit-identical to numpy 2.5.4, 2.3.5 and 2.2.6
  (fMRIPrep 25.2.6's image) on every case of `validation/investigations/confounds/
  check_numpy_reductions.py` (the operands of nipype's, niworkflows' and fMRIPrep's call sites
  built as they build them, and the general rules), the zero-sign ties of `min`/`max` excepted.

## OpenBLAS's Haswell `dgemm` micro-kernel (`src/numpy/gemm.rs`; the confounds' part, 2026-11-11)

**Ported** from `kernel/x86_64/dgemm_kernel_4x8_haswell.S` of OpenBLAS 0.3.30, of the 0.3.34
release and of v0.3.34-106-g446c436e (numpy 2.5.4's wheels; the same file in the three),
BSD-3-Clause, notice in the file and in NOTICE: the arithmetic of one tile of the kernel (32
fused multiply-add chains from +0; the 4-row, 1-column path's four accumulators by `k mod 4`
and their sum `(a0 + a1) + (a2 + a3)`), with the audited AVX2/FMA dispatch (the same bits on
every path). The driver around it is `larmorx_transform::openblas::level3`. The logic is
re-expressed in Rust; no code was copied.

## numpy's printing of floats (`src/numpy/format.rs`)

**Ported** from numpy 2.5.4 (BSD-3-Clause, unchanged from 2.3.5 on this path):
`numpy/_core/arrayprint.py` (`array2string` with the default print options, `FloatingFormat` in
`'maxprec'` mode at precision 8, `_formatArray`, `_extendLine` at line width 75) and the scalar
`str()` of `float32`/`float64` (`numpy/_core/src/multiarray/scalartypes.c.src`, `floattype_str`:
positional between 1e-4 and 1e16, else scientific with a two-digit exponent); the digits are
Dragon4's shortest of the element's own type (`numpy/_core/src/multiarray/dragon4.c`), which Rust's
float formatting gives, cut at 8 decimals with ties to even. Arrays of more than 1000 elements
(numpy's summary) are not ported. Used by tedana's replica (`crates-gpl/larmorx-gpl-tedana`) for
the adaptive mask's threshold message and nilearn's affine messages. Verified in that crate's
`validation/investigations/t2smap/replica/check_stages.py` (the messages, line by line) and the
unit tests here.

## Python's command-line parsing and number formats (`src/python/`)

**Ported** from CPython 3.12.16 (PSF License Version 2, "Copyright (c) 2001-2024 Python Software
Foundation; All Rights Reserved"): `Lib/argparse.py` (`ArgumentParser` for options: `parse_args`,
`_parse_known_args`, `_parse_optional`, `_get_option_tuples`, `_match_argument`, `_get_values`,
`_get_value`, `_check_value`, `error`; `HelpFormatter` and `ArgumentDefaultsHelpFormatter`:
`_format_usage` and its wrapping, `_format_actions_usage`, `_format_action`,
`_format_action_invocation`, `_format_args`, `_expand_help`, `_split_lines`, `_fill_text`; the
`store`, `store_true`, `help` and `version` actions), `Lib/textwrap.py` (`TextWrapper.wrap` with
its default options: `wordsep_re`, `_wrap_chunks`, `_handle_long_word`), `Lib/shutil.py`
(`get_terminal_size`'s `COLUMNS`), `Objects/floatobject.c` and `Python/pystrtod.c` (`float(str)`,
`repr(float)`, `'%.Nf'`), `Objects/longobject.c` (`int(str)` in base 10, its underscores and its
4,300-digit limit). Positional arguments, subparsers, mutually exclusive groups and `fromfile`
prefixes are not ported (no ported program uses them). `Parser::parse_given` (2026-11-11) is
larmorx's own addition: `parse_args` with the destinations of the actions seen (argparse's
`seen_actions`), so that a replica tells an option given apart from its default (t2smap's
`--n-threads`). Unicode digits and Unicode's
non-printable categories beyond the control characters are approximations (documented in the
module). `json` (2026-11-08): `Lib/json/encoder.py` (`json.dump` with an indent: `_make_iterencode`,
`py_encode_basestring_ascii`, `float.__repr__` and the special values), for tedana's JSON files.
`repr(float)` and numpy's float printing choose, between two shortest forms equally close to the
value, the one with an even last digit, as `_Py_dg_dtoa` mode 0 and numpy's Dragon4 do
(`numpy::format::shortest_ties_even`; Rust's own shortest form can pick the other: 920.45343017578125
prints as `920.4534301757812`, found in tedana's confounds table). Verified against tedana 26.0.3's parser in-process: 109 cases, all identical
(`validation/investigations/t2smap/replica/check_parser.py`), and the unit tests here.

## The version in PEP 440's form (`larmorx-core/build.rs`, `src/pep440.rs`; 2026-11-10)

larmorx's own code, ported from nothing. `VERSION` is the package's Cargo version in the form PEP
440 normalises it to (`0.1.0-rc.1` is `0.1.0rc1`; `-alpha.N`, `-beta.N`, `-rc.N` become `aN`, `bN`,
`rcN`), as maturin writes the wheels' version and as `scripts/release/set_version.py` converts it;
any other form is refused at build time. The build script includes `src/pep440.rs` and sets the
constant; the crate's tests check the conversion. The command line's version tests
(`crates/larmorx-cli/tests/binaries.rs`, `crates/larmorx-cli/tests/afni_replica_cli.rs`) compare
`larmorx --version` with it.

## larmorx's own command-line options (`src/cli.rs`, `src/parallel.rs`'s `pool_sizes`; 2026-11-11)

larmorx's own code, ported from nothing. `cli::Overrides` carries what `larmorx --n-threads N
--upstream-defects MODE <family> ...` gives one run of a tool's command line (the user's decision
of 2026-11-11: the Python API's names, before the family, each option winning over the
environment variable it replaces); `crates/larmorx-cli` parses the options. `parallel::pool_sizes`
lists the sizes of the thread pools started in the process, for the test that checks that
`--n-threads` reaches each family's tools (`crates/larmorx-cli/tests/options.rs`, which also runs
the standalone program with each option and with the variable it replaces and compares the
bytes). `cli::parse` (2026-11-11, relay 1b) reads the options once for every program that takes
them: `larmorx` (`larmorx_cli::parse_globals`) and the replica programs of the other licence
families (`larmorx-nc`, `larmorx-gpl`, which depend on this crate and never on `larmorx_cli`);
each says what its `--implementation` takes (`cli::ImplementationOption`; `cli::ReplicaOnly`:
`replica`, a no-op, the others refused). `cli::omp_num_threads` is the replica programs' reading
of `OMP_NUM_THREADS`.

`defects::fsl11_notice` (2026-11-11, relay 2c): FSL-11's notice, the words the clean-room
originals print (`larmorx_mri::hmc::image::fsl11_notice`, written by the clean role; a test in
`crates/larmorx-cli` checks the two give the same notice), here so that the `larmorx-nc` replicas,
which never depend on a clean-room crate, print the same line (`larmorx-nc: upstream defect FSL-11
(FSL) corrected: ...`). Since relay 3 (clean role, 2026-11-11) the one text: `larmorx_mri`
re-exports it, and `defects::fsl11_what_fsl_does` says what FSL's program does with the variable
unset, per tool (its first image stops it, exit 1; `standard_space_roi`'s script goes on after its
steps stop there and exits 0 without an image: FSL 6.0.7.23 run black box).

## The x87's 80-bit extended arithmetic (`src/x87/`; FreeSurfer's foundations, item 3.1-03, 2026-11-12)

**Not ported:** written for LARMORX (Apache-2.0) from Intel's description of the x87 (*Intel 64 and
IA-32 Architectures Software Developer's Manual*, volume 1, chapters 4 and 8: the extended format,
its special and unsupported encodings, the NaN rules, the masked responses to invalid operations,
division by zero, overflow and underflow) and IEEE 754's definition of correctly rounded
operations; no upstream code. `F80` is `long double` on x86-64 Linux as GCC computes it, under the
control word Linux gives every process (`0x037f`: 64-bit precision, round to nearest even, every
exception masked): the four operations and the square root correctly rounded with the 15-bit
exponent range (denormal results rounded once, overflow to infinity), the real indefinite for
invalid operations and for every unsupported encoding (pseudo-NaN, pseudo-infinity, unnormal), the
x87's NaN propagation (a quiet NaN before a signalling one, then the larger significand, then the
positive sign), canonical results (pseudo-denormals read as exponent 1, never written); the
conversions GCC emits (`fld`, `fild`, `fst`, `fistp` under truncation with the integer indefinite,
GCC 8.4.0's sequences for `unsigned long` and `unsigned int`), `llrintl`'s rounding, and IEEE 754's
comparisons.

**Bit-identical to the machine's x87** (AMD Ryzen 9 7945HX, Zen 4; glibc 2.35;
`validation/probes/x87-extended`, log `oracles/logs/fs-found-c-x87-probe-24.log`, 2026-11-12):
4,748,983,348 comparisons, 0 differences: 2^24 seeded cases of each of 14 operations (add, subtract,
multiply, divide, square root (`fsqrt`, glibc's `sqrtl` and GCC's `__builtin_sqrtl`, all three),
the six comparisons, the conversions to `double`, `float`, `long`, `int`, `short`, `unsigned long`,
`unsigned int`, `llrintl`) in each of 17 operand families (random bit patterns, normals of every
exponent, nearby exponents, sparse significands with exact results and exact ties, cancellations,
products and quotients in the denormal range and near overflow, denormals and pseudo-denormals,
exact `double`s, `float`s and integers, special values, the boundaries of `double`, `float` and the
integer types), every pair of 42 special values (unsupported encodings and NaN payloads included),
2^24 inputs of each conversion from `double`, `float`, `long`, `int`, `unsigned long`, `unsigned
int` (every bit pattern), and 2^20 cases of six arithmetic patterns of `long double` code (sums of
`double` products, a mean, variance and standard deviation, cross products of `float` vectors and
their length, a unit vector and its gradient, `float` weights over their sum, squared length
differences) written as plain C++ loops and compiled by GCC 8.4.0 at `-O3`; computed in `double`
instead, 1.8 % to 71 % of each pattern's outputs
differ (55 % of the dot products, 71 % of the statistics, 5.3 % of the cross products, 60 % of the
unit vectors and gradients, 3.0 % of the normalised weights, 1.8 % of the edge costs: the control
that the patterns depend on the extended precision). Among the results: 7.8 million denormal
products and 8.0 million denormal quotients, 6.4 million overflows, 250,342 exact ties among
16.8 million sparse products. The unit tests (`src/x87/tests.rs`) check the hardware's
recorded hashes (`src/x87/hardware.rs`) on the first 1,024 cases of every operation and family,
every pair of special values, 1,024 inputs of each conversion and 256 cases of each pattern, on
every platform.

## vnl's random numbers (`src/vnl_random.rs`; FreeSurfer's foundations, item 3.1-04, 2026-11-12)

**Ported** from VXL as bundled with ITK 4.13.2, the version FreeSurfer 8.2.0's official binaries
link (BSD-3-Clause; the file's SPDX header is `Apache-2.0 AND BSD-3-Clause`):
`core/vnl/vnl_random.h` (SHA-256 `373697ca2304…`) and `vnl_random.cxx` (`75550ff547df…`), identical in
ITK 5.4.5 apart from the default constructor's initialisers:
the linear congruential seeding (`x · 1664525 + 1 mod 2^32`, 1,000 warm-up draws), Marsaglia and
Zaman's subtract-with-borrow on 37 words, `lrand32` and its two ranged forms, `drand32`, `drand64`
(the first of its two draws divided by `0xffffffff`, as GCC 8.4.0 compiles it), `normal` and `normal64` (Marsaglia's polar method;
the caller passes the logarithm: `math::log_glibc` for the original's bits), `restart` and both
reseeds. Left out: the time-seeded constructor and `reseed()`. Two VXL defects not reproduced: a
copy keeps the
cached normal number (the C++ copy constructor and assignment leave it uninitialised), and
`lrand32(lower, upper)` computes its range in 64 bits (the C++'s `int` overflows beyond `2^31 - 1`:
a division by zero at `2^32`, no return from `2^31` to `2^32 - 1`); `lower > upper` panics.

**Bit-identical to ITK 4.13.2's own `vnl_random.cxx`** compiled by GCC 8.4.0 at `-O3` with glibc
2.35's logarithm (`validation/probes/fs-random`, log `oracles/logs/fs-found-c-random-probe.log`,
2026-11-12): 4,000,005 calls, 0 differences (2,000 seeds, 2,000 randomly chosen calls each,
`drand64` rounded to `float` included). With the correctly rounded `math::log`, 125 of about 667,000
normal numbers change. The unit tests check the original's hashes of a fixed sequence for five
seeds on every platform.

`fill_drand32_unit` (2026-12-24, larmorx's own arrangement of the same draws) makes many `drand64(0, 1)` as `float`s at
once: the numbers and the state after them are those of as many calls (a unit test, every length around its steps).

## POSIX's 48-bit random numbers (`src/drand48.rs`; FreeSurfer's foundations, item 3.1-04, 2026-11-12)

**Not ported:** written from POSIX's definition (IEEE Std 1003.1, *drand48*), which fixes every
bit (the generator, its defaults, `srand48`'s `0x330E`, the 16-bit words' order, which bits each
function returns); glibc's code is never used (LGPL-2.1, CLAUDE.md rule 2). What POSIX leaves open
was measured on glibc 2.35 as a black box: the state before any seeding is `X = 0`.

**Identical to the machine's C library** (glibc 2.35; `validation/probes/fs-random`, 2026-11-12):
12,002,016 calls, 0 differences (16 calls before any seeding; 2,000 seeds of `srand48`, each
followed by 1,000 randomly chosen calls of the nine
functions, then `seed48` (its returned previous state compared) and `lcong48` with random
parameters, each followed by 1,000 more). The unit tests check the C library's hashes of a fixed
sequence for five seeds on every platform.

## vnl's and netlib's routines (FreeSurfer's foundations, item 3.1-07, 2026-11-12)

**Ported** from VXL as bundled with ITK 4.13.2, the version FreeSurfer 8.2.0's official binaries
link (`<workspace>/tags/ITK-v4.13.2`; BSD-3-Clause; LINPACK, EISPACK, the reference BLAS and
Nocedal's L-BFGS from netlib as VXL distributes them, f2c-translated; every file's SPDX header is
`Apache-2.0 AND BSD-3-Clause`), the same code as 5.4.5's but for `nullptr` and export macros. SHA-256 prefixes of the files read, under
`Modules/ThirdParty/VNL/src/vxl/`:
- `src/vnl_minimize.rs`: `core/vnl/algo/vnl_bracket_minimum.cxx` (`4edba4c5d1f1…`),
  `vnl_fit_parabola.h` (`9519af2d7eb2…`), `vnl_brent_minimizer.cxx` (`1f36978fdea3…`),
  `vnl_brent.cxx` (`e37c4a57cfc9…`), `vnl_powell.cxx` (`63ce301c12e8…`) and `.h`,
  `core/vnl/vnl_nonlinear_minimizer.cxx` (`77ce15efc129…`) and `.h`;
- `src/vnl_lbfgs.rs`: `v3p/netlib/opt/lbfgs.c` (`63fe947289a1…`; `lbfgs_`, `lb1_`, `write50`,
  `mcsrch_`, `mcstep_`, `v3p_netlib_lbfgs_init`) and `lbfgs.h`, with `lbfgs.f` (Nocedal's Fortran)
  the reference for ITK-103 and ITK-104;
- `src/vnl_cholesky.rs`: `core/vnl/algo/vnl_cholesky.cxx` (`8ac4541af962…`) and `.h`,
  `v3p/netlib/linpack/{dpofa (9327f080d6a4…), dposl (a8bf870376c4…), dpodi (23988b1a90ec…),
  dpoco (b53b3853e6ef…)}.c`, `v3p/netlib/blas/dasum.c` (`139d999917e4…`);
- `src/vnl_qr.rs` (`Qr<T>`): `core/vnl/algo/vnl_qr.hxx` (`cfae1afd8e51…`),
  `v3p/netlib/linpack/{sqrdc (7dbbd9cae762…), sqrsl (dc6289dc71df…)}.c` and their double versions,
  the single-precision BLAS (`snrm2`, `sdot`, `saxpy`, `sscal`); since 2026-11-13 every `+`, `*`
  and `/` of `Qr<T>` and its kernels in the operand order of the unit oracle's build (GCC 8.4.0,
  `-O3`), read from its object code by running the kernels on NaNs with distinct payloads, with
  x86-64's NaNs (`ItkReal::sse_*`): `fs-vnl`'s family `qrnan`, 0 differences in 13,685,621 values
  at scale 1 and 260,340,238 at scale 20 (kernel NaN orders for every length to 300, QRs of 1 to 12 rows and columns with
  special entries, `vnl_determinant` of 5 to 12 rows), also with the port computing as on AArch64;
  `vnl_qr::tests::nan_bits_are_x86_64s` under `NAN_TRAP_ARM=1`, debug and release (F-VNLN-5);
  since 2026-12-08 (relay 56 of track C, speed only) `sdot`/`ddot` add their products in index order
  with plain operations and take the operand-order tables only for a NaN result (a NaN absorbs every
  later sum, so a result that is not NaN met none, and each operation then has the same bits in either
  order); `saxpy`/`daxpy` and `sscal`/`dscal` of an `a` that is not NaN as selects of SSE's NaN rules
  (`ItkReal::axpy_not_nan`, `scal_not_nan`; both product orders give the same bits then), which the
  compiler vectorizes; `sqrsl`/`dqrsl` read `qraux(j)` as the first entry of column `j` instead of
  swapping it into a copy of the factorization. `fs-vnl` `qrnan` at scale 20 after the change: 260,340,238
  values, 0 differ; `linalg` at scale 20 and `svdnan` at scale 2: `VERIFY-PASS`;: `core/vnl/vnl_det.hxx`
  (`833ae550ccfb…`), `core/vnl/vnl_inverse.h` (`bd0d7dc0ab2f…`), `core/vnl/algo/vnl_determinant.hxx`
  (`1140fe95da6f…`), `core/vnl/vnl_c_vector.hxx` (`rms_norm`);
- `src/vnl_eigen.rs` (`real_eigensystem`, `symmetric_eigensystem_f32`):
  `core/vnl/algo/vnl_real_eigensystem.cxx` (`4551bad87f2e…`),
  `vnl_symmetric_eigensystem.hxx` (`58cb2655d44f…`), `v3p/netlib/eispack/{rg (aae4796dc48e…),
  balanc (b5d53c13c3aa…), elmhes (460159c440a2…), eltran (4174a06adc21…), hqr2 (70b52aceece7…),
  balbak (6ebb4b0be540…), cdiv (86a0bd5ce479…)}.c`;
- `src/cfmt.rs` (not ported: written from the C standard's description of `printf`'s conversions);
- `src/vnl_digests.rs` (tests only).

No FreeSurfer code is in these files (which routines, types and modes FreeSurfer calls:
`docs/findings/freesurfer-permissive.md`, closed to FreeSurfer's clean-room implementers).
Eleven VNL defects (ITK-103 to ITK-113, `docs/findings/vnl-netlib.md`) have their switch or their
deterministic fill.

**Bit-identical to ITK 4.13.2's VNL** as the FreeSurfer unit oracle built it (Ubuntu's `gcc-8`
8.4.0-3ubuntu2, ITK's Release flags; `validation/probes/fs-vnl`, whose `build.sh` checks the
oracle's VNL tree against the pinned tag and records the libraries' SHA-256), 2026-11-12, at scale
200 from af0c5620 (log `oracles/logs/fs-found-c-vnl-probe-200.log`): 7,655,619,214 values, 0
differences. C's `printf` 155,485,224 conversions; the minimizers 1,420,803,455 values (1,200,000
cases); L-BFGS 4,482,647,023 values (600,000 problems, 28,923,878 calls in lock step); the linear
algebra 1,563,979,512 values (4,000,000 cases); the FFT 32,704,000 values. At scale 1: C's `printf` 777,393
conversions; the minimizers 4,481,262 values (6,000 cases: brackets, the four Brent entry points,
`vnl_brent`'s step from `(0, step, 0)`, `vnl_brent::minimize`, `vnl_powell` in 1 to 6 dimensions with its
verbose lines; every evaluated point in order); L-BFGS 22,998,582 values (3,000 problems, 148,167
calls in lock step: `x`, `diag`, `w`, `iflag`, the whole state and the printed text, `reproduce`);
the linear algebra 7,764,649 values (20,000 cases: fixed determinants and inverses in float and
double, `vnl_determinant` to 10 × 10 plain and balanced, `vnl_qr<float/double>`, `vnl_svd<float>`,
`vnl_matrix_inverse<double>`, the symmetric eigensystems, `vnl_real_eigensystem`, `vnl_cholesky`
in its three modes; messages included; a NaN compared as a NaN); `vnl_fft_1d<double>` 163,520
values (2 to 512 points); 0 differences. Not compared: memory VNL never writes (ITK-107, ITK-110,
ITK-113, counted). The existing ports `vnl_svd_f32`, `vnl_svd::vnl_inverse`,
`vnl_eigen::symmetric_eigensystem` and `vnl_qr::VnlQr` were re-checked in the same run. `vnl_digests.rs` checks digests of the ports' outputs on seeded inputs, recorded on
Linux x86-64, on every platform (debug and release alike; a NaN hashed as one value).

**Costs that fall without end** (2026-11-13): `vnl_minimize` computes every stored value with
SSE's NaN rules (`math::x86_nan`), so the NaNs the minimizers make from infinities are x86-64's on
every platform, and stops a Brent loop that comes back to an earlier state (VNL never returns
there: ITK-114) with a notice. `validation/probes/fs-vnl`'s `unbounded` family at scale 1 (2,000
cases; costs that fall linearly, quadratically, cubically or exponentially, or jump to infinities
or NaNs of their own; starting points at infinities, NaNs of both signs and with payloads, near
overflow; NaNs compared bit for bit): 74,668 values, 0 differences (17,000 minimizations, 662
stopped by ITK-114, VNL not called for them; 2,554 NaN results, 5,068,524 points with a NaN
coordinate); with the port computing as on AArch64 (`nan_trap.c`, `NAN_TRAP_ARM=exe`) against VNL
on x86 and each cost capped at 10^6 calls, 74,492 values, 0 differences (the port's former plain
arithmetic: 104). `vnl_digests.rs`'s `UNBOUNDED` digest hashes the NaN bits exactly.

**Infinities and NaNs in the eigensystems and the float SVD** (2026-11-13): `vnl_eigen::pythag`
follows f2c's `abs`, `max` and `min` macros (it had used Rust's NaN-dropping `max` and `min`) and
returns `None` where VXL's loop never ends; `symmetric_eigensystem` stops there (ITK-115, and the
path that runs past the arrays) with a notice; `vnl_svd_f32` follows LINPACK's two tests on the
sign and the order of a singular value as written (a NaN takes the other branch), stops the
deflation steps' endless loops (ITK-116) and, through `vnl_svd_f32_full`, returns `info` with
`U`, `W`, `V`. `validation/probes/fs-vnl`'s `nonfinite` family (VNL in a child process with a time
limit): 93,205 values, 0 differences; every call the port says never returns (222 sampled
`pythag` pairs, 2,001 eigensystems, 129 SVDs) still computing in VNL at the limit. The `linalg`
family's numbers are unchanged (20,000 cases, 7,764,649 values, 0 differences).

**The NaNs' bits of the float SVD and the real eigensystem** (2026-11-13, track C relay 14):
`vnl_svd_f32` and `vnl_eigen::real_eigensystem` compute every operation that can meet a NaN through
`ItkReal::sse_*` (x86-64's NaN rules on every platform; the real eigensystem's debug and release
builds had given different NaN signs), in the operand order of ITK 4.13.2's netlib as GCC 8.4.0
compiled it, read from its object code (LINPACK's `ssvdc`, built with `-ffloat-store`; `srotg`;
EISPACK's `elmhes`, `hqr2`, `cdiv`) and, for the vectorized `srot`, by running it on NaNs with
distinct payloads (`validation/probes/fs-vnl/order/svd/`). The BLAS kernels are `vnl_qr`'s. In the
real eigensystem GCC's per-statement choices are a table of numbered sites (`ORDER`). ITK-117 is
new. The check (`validation/probes/fs-vnl`): family `svdnan`, 68,500 cases, 2,962,513 values, 0
differences; family `eignan`, 17,302 eigensystems, 16,790 identical, the others differing in NaNs'
bits only (docs/findings/vnl-netlib.md, F-VNLN-5). Digest tests
`vnl_svd_f32::tests::nan_bits_are_x86_64s`, `vnl_eigen::tests::real_eigensystem_nan_bits_are_x86_64s`
(under `NAN_TRAP_ARM=1`, debug and release).

## RANLUX389 and FreeSurfer's random distributions (`src/ranlux/`; FreeSurfer's foundations, item 3.1-05, 2026-11-13)

**Clean-room implementation from [`specs/ranlux.md`](../../specs/ranlux.md)** (Apache-2.0; the spec
at commit `6b052bda`, SHA-256 `f623cdac8bd3…`), by an implementer who never opened GSL's source (any
release or copy), FreeSurfer's source, the GSL replica, the documents written from FreeSurfer's
source (`docs/freesurfer/`, `docs/findings/freesurfer-*.md`), the spec writer's check, the probes'
sources and build script, or `docs/parts/`. Its inputs: the spec; the papers it cites as background
(Lüscher 1994, James 1994, L'Ecuyer 1988, Schrage 1979, Knuth's vol. 2 §3.4.1, Marsaglia and Bray
1964, Marsaglia 1980); `larmorx_core::math` (glibc 2.35's `log` and `exp` as `log_glibc` and
`exp_glibc`, the correctly rounded `tan`, `x86_nan`'s SSE rules) and `larmorx_core::defects`;
black-box runs of FreeSurfer's compiled functions through the prebuilt probe `fs_rng_probe`, of
FreeSurfer 8.2.0's official `mri_volsynth`, and of the system's `tan` (through Rust's `f64::tan`);
the probe folder's README, `refs.sh`, `run_zero.sh` and `volsynth_compare.py` (calls only).

The generator keeps the 24 values before each group of 389 and the group in one buffer, computes the
group in one loop (the borrow from the sign of each difference) and delivers its first 24 values;
seeding is Schrage's evaluation of the spec's congruential generator. The distributions are methods of
the generator, operation by operation as the spec writes them; the large-shape gamma's tangent is
`math::tan` (replaceable only for validation, `set_tan`, hidden). FS-100 and FS-101 follow the
generator's `UpstreamDefects` mode; draws that give no number are `DrawError`s; the notices are
collected per generator (`notices`, `take_notices`). `src/ranlux/sha256.rs` is SHA-256 (FIPS 180-4),
for the tests' golden checksums only.

**Bit-identical to FreeSurfer's functions** on everything but the tangent's 41,708 arguments
(`docs/findings/ranlux-clean-room.md`, `validation/investigations/freesurfer-cleanroom-random-spline/`,
2026-11-13 from `84a2044d`): 2,022 seeds × 100,000 values; 8,381,462 of 8,382,003 draws (421 cases),
the 541 others large-shape gamma draws that met a differing tangent, and all 8,382,003 with the
system's `tan` in its place; FS-100 and FS-101 under `reproduce`; the official `mri_volsynth`'s
10,080 voxels. The unit tests check the spec's streams and hashes (§2.5, §10.2), FS-100's and
FS-101's values and messages, and 28 golden checksums of the clean room's own outputs (one per path)
on every platform.

## The cubic spline of FreeSurfer's intensity normalisation (`src/cubic_spline/`; FreeSurfer's foundations, item 3.1-06, 2026-11-13)

**Clean-room implementation from [`specs/burkardt-spline.md`](../../specs/burkardt-spline.md)**
(Apache-2.0; the spec at commit `ca340f58`, SHA-256 `8cccc1e10680…`; the back substitution's operand
order from its correction at commit `c9adabb9`, SHA-256 `44ffc6d9cc21…`), by the same implementer, who
never opened John Burkardt's spline routines (any release or copy), FreeSurfer's source, the replica,
the documents written from FreeSurfer's source, the spec writer's check, the probe's source or
`docs/parts/`. Its inputs: the spec; textbook material on cubic splines with first-derivative ends and
tridiagonal elimination (de Boor, *A Practical Guide to Splines*, ch. IV; Burden and Faires,
*Numerical Analysis*, §3.5); `larmorx_core::cfmt::g` (C's `%g`), `x86_nan`'s SSE rules and
`larmorx_core::defects`; black-box runs of FreeSurfer's compiled functions through the prebuilt probe
`fs_spline_probe` (its input forms read from its outputs).

**Bit-identical to FreeSurfer's functions** (`docs/findings/cubic-spline-clean-room.md`, 2026-11-13
from `541e7aed`): 20,000 cases (296,786 evaluation points, every output line), 1,000 tridiagonal
systems and 1,000 more with NaNs of six payloads in every band and the right-hand side, the five messages byte for byte with their exit status, FS-103's 500 NaN-knot cases under
`reproduce`. The unit tests check the probe's values and messages and 12 golden checksums (each
pair of end conditions, two knots with conditions 0 and 0, 80 knots; every evaluation branch).

## C's `sscanf` conversions and `strtod` (`src/cscan.rs`; item 3.1-14, 2026-11-12)

**Original implementation**, written from the C standard's description (ISO C 7.21.6.2, 7.22.1.3,
7.22.1.4); where the standard leaves room, glibc 2.35's choices measured as a black box (no glibc
code read or translated): the run `%lf` reads, `0x` alone failing, `nan(...)` read as `nan`, `%d`'s
low 32 bits of `strtol`. Decimal strings through Rust's correctly rounded parser; hexadecimal ones
rounded here, ties to even, subnormals included. `validation/probes/fs-minc-nifti` (family `scan`)
compares it with glibc's `sscanf("%lf")`, `sscanf("%d")` and `strtod`: 400,000 generated strings of
each, 0 differences (scale 1, 2026-11-13; `docs/findings/minc-xfm.md`).

## The C library's `rand`, `srand`, `random` and `srandom` (`src/glibc_random/`; FreeSurfer's foundations, item 3.1-04's glibc part, 2026-11-13)

**Clean-room implementation from [`specs/glibc-random.md`](../../specs/glibc-random.md)** (Apache-2.0;
the spec at commit `ee1188d1`, SHA-256 `9cb0ad1371ca…`), by the implementer of `src/ranlux/` and
`src/cubic_spline/`, who never opened the GNU C Library's source (any release or copy, its
disassembly), the spec writer's model (`validation/investigations/glibc-random-spec-check/`),
`crates-gpl/`, `crates-nc/`, FreeSurfer's source, the documents written from it or `docs/parts/`.
Its inputs: the spec alone (the publications it cites in §11 were not needed); black-box runs of the
C library's functions through `glibc_random_probe` (its source in
`validation/investigations/glibc-random-probe/`, calls of `srand`, `rand`, `srandom` and `random`
only, built with `cc -O2`, read and run as the spec allows) and of FreeSurfer 8.2.0's official
`mri_robust_template` and `mri_volsynth`; the probe folder's README and `robust_template_tp.sh`.

The state is 31 words of the additive recurrence in a ring and two indices, a value the caller owns
(no global state, no lock, no allocation). Seeding computes Park and Miller's words as products with
a table of the powers of 16807 modulo 2³¹ − 1 (the same residues as the spec's step-by-step
congruence) and the 310 discarded terms in a flat buffer; a draw is one addition and a shift. Integer
arithmetic only.

**Identical to the C library** (`docs/findings/glibc-random-clean-room.md`,
`validation/investigations/freesurfer-cleanroom-random-spline/compare_glibc_random.py`, 2026-11-13
from `1071fcd1`, glibc 2.35-0ubuntu3.15): the unseeded stream; 33 edge and `long` seeds and 180
random seeds, 10,000 values each through `rand` and `random`; the shared state on 20 seeds; §6's
hashes; **every one of the 2³² seeds**, the first 4 values of each; the official
`mri_robust_template`'s random first time point in 28 of 28 cases. 4.6 times faster than glibc's
`rand` per value, 11 times per seeding. The unit tests check the spec's numbers and hashes, the
fast seeding against the spec's steps taken literally (20,011 seeds) and 6 golden checksums recorded
from the C library's output, on every platform.

## The C library's `qsort` and `qsort_r` (`src/glibc_qsort/`; FreeSurfer's foundations, the GNU family, 2026-11-13)

**Clean-room implementation from [`specs/glibc-qsort.md`](../../specs/glibc-qsort.md)** (Apache-2.0;
the spec at commit `4c0febc6`, SHA-256 `d8e5b0940932…`), by the implementer of `src/ranlux/`,
`src/cubic_spline/` and `src/glibc_random/`, who never opened the GNU C Library's source (any release
or copy, among others its `stdlib/`), its disassembly, the spec writer's model
(`validation/investigations/glibc-qsort-spec-check/`), `crates-gpl/`, `crates-nc/`, FreeSurfer's
source, the documents written from it or `docs/parts/`. Its inputs: the spec alone (the textbook
methods it cites, Knuth's merge sort and Sedgewick's quicksort, were not needed beyond the spec's
text); black-box runs of the C library's functions through `glibc_qsort_probe` (its source in
`validation/investigations/glibc-qsort-probe/`, calls of `qsort` and `qsort_r` by name and an allocator
that forwards to the C library's, read, built with `cc -O2` and run as the spec allows) and through
`qsort_bench.c` (`validation/investigations/freesurfer-cleanroom-random-spline/`: a plain program
that calls `qsort`, for the speed).

The merge order (§4) is a top-down merge sort whose array and copy take turns as source and
destination; elements above 32 bytes are ordered through references and moved once, cycle by cycle;
the byte functions sort the common sizes as arrays. The quicksort order (§5) works in place with
signed positions and stops before a call that would leave the array. §3's choice is a function of the
caller's `Machine`. Index arithmetic only: no threads, no global state, no unsafe code.

**Identical to the C library** (`docs/findings/glibc-qsort-clean-room.md`,
`validation/investigations/freesurfer-cleanroom-random-spline/compare_glibc_qsort.py`, 2026-11-13
from `5c9faa6e`, glibc 2.35-0ubuntu3.15): the spec's 15 reference lines and 72,996 cases of its five
groups (small arrays of every comparator kind and size, the stack limit, arrays up to 10⁶ elements,
the fallback, elements of 33 to 160 bytes with `qsort` and `qsort_r`), through the typed and the byte
functions: every call sequence, arrangement and allocation request; in the 1,473 cases where glibc's
fallback leaves the array, the same calls before the same stopping point. As fast as glibc's `qsort`
(glibc's time over the clean room's: 0.83 to 1.38 on 10⁵ to 10⁷ elements). The unit tests check the reference
lines, the spec's examples and 18 golden checksums on every platform.

## `cfmt::f80_f`: C's `%Lf` of an x86-64 `long double`

Written from the C standard's description of `%f` (ISO C 7.21.6.1) and glibc's spellings of the
special values, for gifticlib's writer of `NIFTI_TYPE_FLOAT128` and `COMPLEX256` data: the exact
value of the 80-bit number, correctly rounded with ties to even (glibc's default rounding).
Original code (Apache-2.0).

## JSON: nlohmann/json 3.2.0 (`src/json/`; FreeSurfer's foundations, items 3.1-19 and 3.1-20, 2026-11-13)

| larmorx file | Upstream | Licence |
|---|---|---|
| `src/json/lex.rs` | nlohmann/json 3.2.0 (`single_include/nlohmann/json.hpp`: `detail::lexer` (`scan`, `scan_string`, `next_byte_in_range`, `get_codepoint`, `scan_number`, `scan_literal`, `skip_bom`, `get`, `unget`, `reset`, `get_token_string`, `token_type_name`), `detail::parser` (`parse`, `sax_parse_internal`, `exception_message`) over `json_sax_dom_parser`) | MIT (Copyright (c) 2013-2018 Niels Lohmann) |
| `src/json/mod.rs` | nlohmann/json 3.2.0 (`basic_json`'s value types, `type_name`, `size`, iteration, the non-const `operator[]`, `get` through `from_json` and `get_arithmetic_value`, `dump`, `operator<<`; `detail::exception`, `parse_error::create`; `detail::serializer` (`dump`, `dump_escaped`, `decode`)) | MIT; the decoder Bjoern Hoehrmann's (MIT) |
| `src/json/dtoa.rs` | nlohmann/json 3.2.0 (`detail::dtoa_impl`: `diyfp`, `compute_boundaries`, `get_cached_power_for_binary_exponent`, `find_largest_pow10`, `grisu2_round`, `grisu2_digit_gen`, `grisu2`, `append_exponent`, `format_buffer`; `to_chars`) | MIT |
| `src/json/tables.rs` | nlohmann/json 3.2.0 (`kCachedPowers`, `utf8d`, generated from the header) | MIT |

- nlohmann/json 3.2.0 is the release tag `v3.2.0` (GitHub's archive, SHA-256
  2de558ff3b3b32eebfb51cf2ceb835a0fa5170e6b8712b02be9c2c07fcfe52a1), pinned in
  `<workspace>/tags/nlohmann-json-3.2.0`; its single header is the behaviour, read with the
  default `basic_json` types (`std::map` objects, `int64_t`, `uint64_t`, `double`) in the C
  locale.
- Kept from the C++: the lexer's count of characters read (the positions in its messages), its
  token string (everything read since the last string or number, controls as `<U+00XX>`), a zero
  byte ending the input, numbers by `strtoull`/`strtoll` with an overflow falling back to
  `strtod` (correctly rounded, as Rust's), `operator>>` taking one character past a number, the
  serializer's 512-byte escape buffer (what an exception leaves in a stream), the indent string's
  growth (FS-99), C's casts in the accessors (x86-64's indefinite integer for a `double` out of
  range).
- Not recursive where nlohmann is: the parser keeps its states in a vector (as nlohmann's), the
  writer runs on a stack of tasks in the recursive writer's order, values are dropped without
  recursion (FS-99's crash on deep nesting is never reproduced).
- `Dialect`: the texts a program's copy changes (`operator[]`'s `type_error.305`).
- Checks: `src/json/tests.rs` (messages, values, writers, accessors, FS-99; a digest of 200,000
  doubles printed, recorded on Linux x86-64, also under the AArch64 NaN trap, debug and release);
  the differential probe `validation/probes/fs-json` against nlohmann/json 3.2.0 and the copy the
  unit oracle's GCC 8.4.0 compiles (README there).

## miniz's inflater, the FNV hash, libtiff's messages, NrrdIO's constants (FreeSurfer's foundations, item 3.1-18, 2026-11-13)

| larmorx file | Upstream | Licence |
|---|---|---|
| `src/miniz.rs` | miniz 1.15 r4 (`miniz.c`: `tinfl_decompress` with its macros `TINFL_GET_BYTE`, `TINFL_NEED_BITS`, `TINFL_GET_BITS`, `TINFL_SKIP_BITS`, `TINFL_HUFF_BITBUF_FILL`, `TINFL_HUFF_DECODE`; `inflate_state`, `mz_inflateInit2`, `mz_inflateInit`, `mz_inflate`, `mz_inflateEnd`, `mz_uncompress`, `mz_error`) | public domain (the Unlicense; Rich Geldreich) |
| `src/miniz/deflate.rs` (2026-12-24) | miniz 1.15 as dcm2niix v1.0.20241211 carries it (`console/miniz.c`: `tdefl_compress`, `tdefl_compress_normal`, `tdefl_compress_fast`, `tdefl_find_match`, `tdefl_flush_block`, `tdefl_compress_lz_codes`, `tdefl_start_dynamic_block`, `tdefl_start_static_block`, `tdefl_optimize_huffman_table` and what it calls, `tdefl_create_comp_flags_from_zip_params`; the `mz_deflate` around them), the same bytes at levels 1 to 10; checked against it by `validation/investigations/dcm2niix/compare_deflate.py` | public domain (the Unlicense; Rich Geldreich; the code lengths' method by Alistair Moffat and Jyrki Katajainen, 1996) |
| `src/miniz/streams.rs`, `src/miniz/tests.rs` | larmorx's own deflate writer for the checks (RFC 1950, RFC 1951) | Apache-2.0 |
| `src/fnv.rs` | the FNV-1a algorithm (Fowler, Noll, Vo; Noll's FNV page and `draft-eastlake-fnv`: written from the description) | public domain |
| `src/libtiff.rs` | libtiff 3.6.1 (`tif_error.c`, `tif_warning.c`, `tif_unix.c`'s `unixErrorHandler` and `unixWarningHandler`) | libtiff's notice (Sam Leffler, Silicon Graphics; `LICENSES/libtiff.txt`) |
| `src/nrrdio.rs` | NrrdIO 1.9.0 (Teem's `754.c`: `airFloatQNaN`, `airFloatSNaN`, `airFloatPosInf`, `airFloatNegInf` with `TEEM_QNANHIBIT=1`) | Zlib (Gordon Kindlmann, the University of Utah) |

- miniz 1.15 r4 is GitHub richgel999/miniz commit 28f5066e332590c8a68fa4870e89233e72ce7a44
  (2013-10-14; the repository has no v1.15 tag), pinned in `<workspace>/tags/miniz-1.15r4`
  (GitHub's archive of the commit, SHA-256
  fd4502d4dd563a2de8df3b6ba6ec101ff55992e3b779586dd28d987b1238e45a). libtiff 3.6.1 is
  `tiff-v3.6.1.tar.gz` (download.osgeo.org/libtiff/old, SHA-256
  538c6302bb2426a69d25e45dcb5e5b11d7235cf497368651b2d6c92612dbf83f), pinned in
  `<workspace>/tags/libtiff-3.6.1`. NrrdIO 1.9.0's constants are bit patterns, checked against a
  build of it (the probe).
- Kept from the C: the decoder's resumption points and read-ahead (the bytes taken from each
  piece of input, `total_in`), the 64-bit bit buffer, the dictionary's copy-out, every return
  code, the adler-32 of the output in blocks of 5,552 bytes. Changed only where the C cannot
  define a result, with D13 switches: FS-281 to FS-284 (`docs/findings/miniz-inflate.md`).
- Checks: `src/miniz/tests.rs`, `src/fnv.rs`'s and `src/libtiff.rs`'s tests (digests recorded on
  Linux x86-64), and the differential probe `validation/probes/fs-misc` against miniz 1.15 r4
  and the copies the unit oracle's GCC 8.4.0 compiles (README there).

## zlib 1.2.11's compressor (FreeSurfer's foundations, track C relay 30, 2026-11-15)

| larmorx file | Upstream | Licence |
|---|---|---|
| `src/zlib.rs` | zlib 1.2.11 (`zlib.h`'s constants, `zutil.c`'s `z_errmsg`; `adler32.c`: `adler32_z`; `crc32.c`: `crc32_z` with its table of 0xedb88320; `compress.c`: `compress2`, `compressBound`) | Zlib (Jean-loup Gailly and Mark Adler) |
| `src/zlib/deflate.rs` | zlib 1.2.11 `deflate.c` and `deflate.h` with Ubuntu 22.04's patches (`deflateInit2_`, `deflateReset`, `deflateResetKeep`, `deflateEnd`, `deflateSetHeader`, `deflatePending`, `deflatePrime`, `deflateTune`, `deflateBound`, `deflateGetDictionary`, `deflateSetDictionary`, `deflateParams`, `deflate`, `deflateCopy` as `Clone`; `fill_window`, `read_buf`, `flush_pending`, `lm_init`, `longest_match`, `slide_hash`, `deflate_stored`, `deflate_fast`, `deflate_slow`, `deflate_rle`, `deflate_huff`, the `_tr_tally` macros) | Zlib |
| `src/zlib/trees.rs` | zlib 1.2.11 `trees.c` with Ubuntu's `sym_buf` (`tr_static_init`, `_tr_init`, `init_block`, `pqdownheap`, `gen_bitlen`, `gen_codes`, `build_tree`, `scan_tree`, `send_tree`, `build_bl_tree`, `send_all_trees`, `_tr_stored_block`, `_tr_flush_bits`, `_tr_align`, `_tr_flush_block`, `compress_block`, `detect_data_type`, `bi_reverse`, `bi_flush`, `bi_windup`) | Zlib |
| `src/zlib/inflate.rs` (relay 32) | zlib 1.2.11 `inflate.c` and `inflate.h` with Ubuntu 22.04's patches (empty hooks on x86-64): `inflateInit2_` (the zlib and raw formats; gzip refused), `inflateResetKeep`, `inflateReset`, `inflateReset2`, `inflatePrime`, `inflate`, `updatewindow`, `inflateEnd`, `inflateSync` with `syncsearch`; `inftrees.c` (`inflate_table`, the fixed tables of `inffixed.h` made with it); `inffast.c` (`inflate_fast`) | Zlib |
| `src/zlib/cases.rs`, `src/zlib/tests.rs` | larmorx's own recipes and checks | Apache-2.0 (`tests.rs`: Apache-2.0 AND Zlib) |

- The source: `zlib-1.2.11.tar.gz` (SHA-256
  c3e5e9fdd5004dcb542feda5ee4f0ff0744628baf8ed2dd5d66f8ca1197cb1a1, `<workspace>/tags/zlib-1.2.11`;
  Ubuntu's `zlib_1.2.11.dfsg.orig.tar.gz` has the same `deflate.c`, `trees.c`, `compress.c`,
  `adler32.c`, `crc32.c`, `zutil.*`, `zlib.h`) with the twelve patches of Ubuntu's
  `zlib_1.2.11.dfsg-2ubuntu9.2.debian.tar.xz` (SHA-256
  5678d0b3d1e609297e5a3dedfcb3474bab1cafe82c0c29aec2cef01e49a88d39,
  `<workspace>/tags/zlib-1.2.11-ubuntu9.2-debian`) applied in its `series` order: those that reach
  the compressor are `Permit-a-deflateParams-parameter-change-asap.patch` (`last_flush` -2,
  `deflateParams`' flush), `410.patch` (IBM Z's hooks: empty on x86-64; `deflate` keeps writing
  a raw stream's end), `CVE-2018-25032-1.patch` and `-2.patch` (`sym_buf` in place of `d_buf` and
  `l_buf`, `deflatePrime`'s checks). Built as Ubuntu builds it for x86-64: `GZIP`, not `FASTEST`,
  `ASMV`, `UNALIGNED_OK` or `ZLIB_DEBUG` (the `_tr_tally` macros, which do not count `matches`);
  `OS_CODE` 3 on every platform.
- Relay 60 of track C (speed, the same output): `longest_match`'s match length is counted eight bytes at a time
  (`common_prefix`: the lowest differing byte of the two words' exclusive or), then byte by byte: the count of
  the C loop's byte comparisons (test `the_word_compare_is_the_byte_loops_count`; the zlib-deflate probe: 20,000
  deflate cases, 400 gzip files, the 96 recipes and 5 recorded volumes as Ubuntu's libz).
- Relay 61 of track C (speed, the same output): `longest_match`'s candidate test compares two bytes at once, the
  last two of the best match's length and the first two (zlib's four byte tests: the same candidates pass; the
  zlib-deflate probe again as Ubuntu's libz, its digests unchanged). Its `speed` mode: level 6 on five recorded
  volumes, the port 1.33 s against Ubuntu's libz 1.42 s.
- Relay 62 of track C (speed, the same output): `crc32` takes eight bytes at a time through eight tables (the
  standard method for the reflected polynomial; table `k` advances a byte's CRC by `k` zero bytes; zlib 1.2.11's
  `crc32.c` takes four at a time with four such tables), the last up to seven one at a time: the CRC is the
  polynomial's remainder whatever the method (test `crc32_by_eight_bytes_is_the_byte_loops_crc`: every length
  from 0 to 80 at eight offsets and four running values, a 100,003-byte buffer whole and in 997-byte parts,
  `123456789`'s `cbf43926`). An MGZ of 23.6 MB: the byte loop took about 50 ms of the write.
- Kept from the C: every state, the window and its high-water zeroing, the hash chains (16-bit
  positions), the pending buffer with the symbol buffer inside it at `lit_bufsize`, `ct_data`'s
  two unions as two fields, unsigned wrapping where zlib's `ulg`/`uInt` wrap (`opt_len`,
  `static_len`), every return code and `msg`. Changed: slices in place of `next_in`/`next_out`
  (no null pointers; `avail_*` at most 2^32 - 1 per call); the window and hash arrays start as
  zeros (zlib's are `malloc`'s; zlib never lets their unset bytes reach the output); the match
  loops compare slices (the same lengths: the first differing offset from 3 to 257, else 258).
- Checks: `src/zlib/tests.rs` (a round trip through zlib-rs at every level and strategy; the
  digest of `cases.rs`'s 96 recipes, recorded from Ubuntu's `libz.so.1`) and the probe
  `validation/probes/zlib-deflate` (README there; `docs/findings/zlib-deflate.md`).


## vnl's matrix arithmetic (`src/vnl_matrix.rs`; FreeSurfer's robust registration, queue item 3.2-02, 2026-11-18)

**Ported** from VXL as bundled with ITK 4.13.2 (BSD-3-Clause; the file's SPDX header is
`Apache-2.0 AND BSD-3-Clause`), SHA-256 prefixes under `Modules/ThirdParty/VNL/src/vxl/`:
`core/vnl/vnl_matrix.hxx` (`79493f2b6315`: the product `vnl_tag_mul`, `operator_one_norm`),
`core/vnl/vnl_c_vector.hxx` (`d11672bb86f0`: `two_norm_squared`, `two_norm`), `core/vnl/vnl_diag_matrix.h`
(`4953ad568fb5`: a matrix times a diagonal matrix): `VnlMatrix` (row-major `double`), its product, difference,
transpose, column scaling, Frobenius and one norms, every operation with x86-64's SSE NaN rules. Checked
through FreeSurfer's robust-registration helpers against the official code (`validation/probes/fs-robust`:
16,100 cases, 0 different).

**`vnl_svd`'s double SVD stops where VNL never returns** (the same item): `vnl_svd_full` keeps LINPACK's
`dsvdc` state (`s`, `e`, `m`, `iter`) and compares it at powers of two (Brent's cycle detection, as
`vnl_svd_f32`'s `ssvdc`): a state seen again means VNL loops for ever (ITK-116; observed on matrices with
an infinite entry, where the official code hangs); it returns the decomposition reached, `info` and the
notice. `vnl_svd_info` is unchanged on every matrix where VNL returns (`algo/vnl_svd.hxx`,
`378746d23eb0`).

## Reference LAPACK 3.10.0's complex Schur factorization (`src/lapack_zgees.rs`; queue item 3.2-02, 2026-11-20)

**Ported** from Reference-LAPACK v3.10.0 (GitHub's tag archive, SHA-256
`328c1bea493a32cac5257d84157dc686cc3ab0b004e2bea22044e0a59f6f8a19`, `<workspace>/tags/lapack-3.10.0`;
modified BSD licence, the copyright of the University of Tennessee, the University of California
Berkeley, the University of Colorado Denver and NAG Ltd.; the file's SPDX header is `Apache-2.0 AND
BSD-3-Clause`, NOTICE lists it), the source of Ubuntu 22.04's `liblapack-dev` and `libblas-dev`
3.10.0-2ubuntu1, whose gfortran 11 build is the reference. SHA-256 prefixes: `SRC/zgees.f`
(`6a94b06c0390`), `zgebal.f` (`6dade3069e31`), `zgehrd.f` (`e72637192d40`), `zgehd2.f` (`7d1603106bbd`),
`zlarfg.f` (`073d5c85d4a7`), `zlarf.f` (`88814047cfb7`), `ilazlc.f` (`2fbc1906b8ed`), `ilazlr.f`
(`57d4c2d469c8`), `zlacpy.f` (`19ddb77491cb`), `zunghr.f` (`4bccc54c23ca`), `zungqr.f` (`89812e9dffa0`),
`zung2r.f` (`885fdc53c1e7`), `zhseqr.f` (`7c75cd167e3b`), `zlahqr.f` (`472ba5fe3bc1`), `zgebak.f`
(`ba0178a5bd9b`), `zlange.f` (`0a1c698c66be`), `zlascl.f` (`774cf267aee4`), `zladiv.f` (`7c979e413d4f`),
`dladiv.f` (`009773890074`), `dlapy3.f` (`b3917026a7ac`), `INSTALL/dlamch.f` (`05994d41a426`);
`BLAS/SRC/zgemv.f` (`6a92c8ee4e3c`), `zgerc.f` (`b26061a1567d`), `zscal.f` (`0c51b7fc797a`), `zdscal.f`
(`d4b8a6bb3f41`), `zcopy.f` (`7f67038a50ce`), `zswap.f` (`bf9268d99afb`), `dznrm2.f90` (`4df80b30496e`).
`ILAENV`'s and `IPARMQ`'s integers are constants here (`ZGEHRD`'s and `ZUNGQR`'s block size 32 and
crossover 128, `ZHSEQR`'s `NMIN` 75): the unblocked paths are ported (`ZGEHRD` up to 128 rows, `ZUNGQR` up
to 128 reflectors, `ZHSEQR` with `ZLAHQR` up to 75 rows); `ZLAQR0` (above 75 rows, and `ZHSEQR`'s second
attempt where `ZLAHQR` does not converge: a matrix with a NaN or an infinite element) and the blocked
paths return `Zgees::NotPorted`. `XERBLA`'s line is the Fortran one (` ** On entry to ...`, then `STOP`).
gfortran's complex arithmetic is `crate::cplx`'s (below); `ABS` and `SQRT` of a complex number are the
decided `cabs` and `csqrt`.

## Reference LAPACK 3.10.0's reordering of a complex Schur form (`src/lapack_ztrsen.rs`; queue item 3.2-15, 2026-11-24)

**Ported** from Reference-LAPACK v3.10.0 (the archive above; modified BSD licence, NOTICE lists it):
`SRC/ztrsen.f` (`323241a43787`) with `JOB = 'N'` and `COMPQ = 'V'` (its condition numbers, `ZLACPY`,
`ZTRSYL`, `ZLACN2` and `ZLANGE`, are not reached and not ported; an argument check fails only for an
invalid call, which no caller makes), `ztrexc.f` (`cf47edec8f4e`, `COMPQ = 'V'`), `zlartg.f90`
(`9476434adcfc`, the 3.10 version with Anderson's safe scaling and `la_constants.f90`'s `dsafmin`,
`dsafmax`, `drtmin`, `drtmax`, `143e0dd5e885`) and `zrot.f` (`177df020e813`), as Ubuntu 22.04's
`liblapack.a` (3.10.0-2ubuntu1, gfortran 11) computes them: gfortran's complex arithmetic
(`crate::cplx`: the plain product, Smith's division, a real promoted to `(x, +0)`), `MAX` and `MIN` as
`MAXSD` and `MINSD`. Checked through the replica that calls it (`validation/probes/fs-robust/`, family
`logm`: identical results on every reordered Schur form of 9,600 cases).

## vnl's complex singular value decomposition (`src/vnl_svd_complex.rs`; queue item 3.2-15, 2026-11-24)

**Ported** from VXL as ITK v4.13.2 bundles it (BSD-3-Clause; LINPACK, BLAS and libf2c from netlib):
`core/vnl/algo/vnl_svd.hxx` (`378746d23eb0`: the constructor with `job = 21`, the absolute values of the
singular values, `zero_out_absolute(0)`, `solve` of a matrix and of a vector), `core/vnl/vnl_sse.h`
(`e15f0f79a015`: the generic matrix-vector product), `v3p/netlib/linpack/zsvdc.c` (`370f5bf018bf`),
`v3p/netlib/blas/zscal.c` (`46fb260bfdad`), `zaxpy.c` (`79afb95d53a4`), `zdotc.c` (`c5ae0c4b3361`),
`zdrot.c` (`2c4818526f9e`), `zswap.c` (`dd5ec4cf97fc`), `dznrm2.c` (`9083d173fad9`), `drotg.c`
(`a61681baf455`), `dcabs1.c` (`79d73ac8b194`), `v3p/netlib/libf2c/z_abs.c` (`38c414d9bfa6`), `cabs.c`
(`7c2756a62159`, `f__cabs`), `z_div.c` (`0ea30d710e3b`, without `IEEE_COMPLEX_DIVIDE`: a zero divisor
is `DivisionByZero`, the C code's `sig_die("complex division by zero", 1)`, `sig_die.c` `5a221dd26c21`),
`d_cnjg.c` (`5184800c65de`). The f2c statements in their order and 1-based indices; libf2c's `abs` as
`x >= 0 ? x : -x` and `max` as `a >= b ? a : b`; `zsvdc`'s test of a zero element (`dabs(dreal(z)) +
dabs(dimag(z)) == 0`, `dimag` as a product by `(0, -1)`) is exactly "both parts zero". Changes: its
iteration's deflation steps do not count towards `maxit` and can repeat for ever on an infinite or NaN
entry (ITK-116, as `vnl_svd.rs`'s): a state seen before ends it (`never_returns`). `vnl_svd`'s own
arithmetic is C++'s (`crate::cplx`). Checked through the replica that calls it, as above.

## The C, C++ and Fortran runtimes' complex arithmetic (`src/cplx.rs`; queue item 3.2-02, 2026-11-20)

**Written** from published algorithms and black-box measurements (Apache-2.0; no runtime's code read):
the plain product and GCC's wide division under Fortran's rules (`-fcx-fortran-rules`: Smith, "Algorithm
116: Complex division", CACM 5(8), 1962), a real promoted to complex as `(x, +0)` (GCC honours signed
zeros); C99's and C++'s product (the plain product, C11 Annex G.5.1's `_Cmultd` where both parts are NaN)
and quotient (Smith's with Annex G's recovery); `cabs` as the correctly rounded `hypot` (`math::hypot`,
CORE-MATH's) and `csqrt` as Kahan's square root ("Branch Cuts for Complex Elementary Functions", 1987)
with that `hypot`, in the form glibc 2.35's `csqrt` was measured to take
(`validation/investigations/complex-runtime/`, "csqrt's form"): the project's decision D4 (`hypot`
correctly rounded in both modes), applied to the C library's complex functions (GLIBC-07). Measured
divergences from the system's functions: `csqrt` near overflow with a much smaller other part (47 of 4.2
million random bit patterns), and wherever glibc's `hypot` misses the last bit; libgcc's (GCC 12)
`__divdc3` where a divisor's part is zero, subnormal or huge (1,825 of 50,625 special combinations beyond
the NaNs' bits) and both functions' NaN bits (the investigation's "libgcc's division"): an open item.
2026-11-24 (queue item 3.2-15): `clog`, the project's decided complex logarithm (glibc 2.35's `clog` is
not correctly rounded and matched no simple formula on 0.1 to 15 % of 2 x 10^6 arguments per family,
measured as a black box: `validation/probes/fs-robust/clogrt.c`'s header): the imaginary part the
correctly rounded `atan2`; the real part half the correctly rounded `log1p` of `|z|^2 - 1` (the squares
split exactly by fused multiply-adds, two error-free sums, rounded once) where that lies in (-1/2, 1/2),
otherwise the correctly rounded `log` of the correctly rounded `hypot`; glibc's special values (C11
Annex G with its NaN `0x7ff8...`, measured). Bit-identical to the same function in C on CORE-MATH's
functions (`clogrt.c`) on 6,000,000 arguments (near the unit circle, very near it, log-uniform, random
bit patterns, near the real axis).

**`vnl_matrix`'s complex matrices** (the same item): `VnlCMatrix` (`vnl_matrix<std::complex<double>>`:
`vnl_complexify.h`, `vnl_real.h`, `vnl_imag.h`, `vnl_matrix.hxx`'s `conjugate_transpose`, product and
`operator_one_norm`, `vnl_diag_matrix.h`'s product), and `vnl_matlab_print`'s long format of `double`
and `std::complex<double>` matrices (`vnl_matlab_print.hxx`, `vnl_matlab_print_scalar.cxx`), ITK 4.13.2's
VXL (BSD-3-Clause). 2026-11-22: `vnl_matlab_print` of a `vnl_diag_matrix<double>` in the long format
(`matlab_print_long_diag`: `<name> = diag([ `, the elements, ` ])`; `vnl_matlab_print.hxx`). 2026-11-23:
`vnl_matlab_print` of a `vnl_vector<double>` in the long format (`matlab_print_long_vector`: `<name> = [ `,
the elements, ` ]`; `vnl_matlab_print.hxx`).

## libstdc++'s `std::sort` and `std::nth_element` (`src/stdsort.rs`; moved here 2026-11-23)

**Written** from the algorithms' published description (Apache-2.0, under the SGI STL's permission
notice, in full in `../../NOTICE`): the SGI STL's introsort and introselect (Copyright (c) 1994
Hewlett-Packard Company, Copyright (c) 1996 Silicon Graphics Computer Systems, Inc.), which GCC's
libstdc++ keeps; no libstdc++ text used. It differs from the SGI STL where libstdc++ does: the pivot
step moves the median of the second, middle and last elements to the first place and partitions the
rest (the SGI STL partitions around a copy of the median of the first, middle and last). `sort_by`
(any comparator), `sort_checked` (`operator<` on values that may be NaN: every index checked against
the slice's ends, `Outside` where C++ would leave the vector), `nth_element_f64` (introselect on
doubles, stopped at the ends). Written 2026-10-26 in the FSL family's crate
(`crates-nc/larmorx-nc-core/src/stdsort.rs`, which now re-exports it) and moved here unchanged, so
every family's replicas share one emulation (the user's decision, 2026-11-23). Its results equal
libstdc++'s `std::sort` on 768 seeded vectors with and without NaN values (GCC 11.4's and 14.3's
libstdc++: `validation/probes/libstdcxx-sort/sort_probe.cc`, the unit test
`checked_sort_gives_libstdcxx_order_with_nan`, hash `63bfd9ba2c340dd2` again on 2026-11-23).

## A list owned through one pointer (`src/thinlist.rs`; 2026-12-17)

**Written** for larmorx (Apache-2.0), from no upstream: `ThinList<T>`, a list of plain (`Copy`) values whose
length (a `u32`) is stored in a 4-byte header at the start of its one allocation, the values after it; the
record holding the list keeps only the pointer (8 bytes, and `Option<ThinList<T>>` 8 too, the pointer never
being null), where `Vec<T>` keeps 24 and `Box<[T]>` 16. Allocations are exact (growing or shrinking
reallocates to the new length, as C's `realloc` of an array does; `try_resize` and `try_from_elem` report a
refused allocation and leave the list as it was); an empty list allocates nothing (it points at one shared
header of length 0 that is never written). Made for records holding many short lists, one record per
element (a surface's per-vertex neighbour, face and distance lists: FreeSurfer's replica keeps its vertex
records at the C structures' sizes with it). One of the crate's audited `unsafe` modules (CLAUDE.md rule 5):
the invariant is written on the type and at each block; its unit tests cover the empty list, growing and
shrinking to and from zero, failures, clones, two alignments and sharing between threads.

## A loop run in the processor's widest vectors (`src/wide.rs`; 2026-12-22)

**Not ported:** written for LARMORX (Apache-2.0). `wide::run` runs a piece of work (a `Kernel`) in one of three
copies the compiler makes of it: the ordinary one, one for AVX2 with FMA, one for AVX-512 (F, VL, DQ and BW), chosen
by what the processor reports. The copies give the same bits, because Rust neither fuses nor reorders floating-point
operations; the tests run every copy the machine has on seeded values with zeros of both signs, infinities, NaN and
subnormals, at every length around the vectors' sizes. One of the crate's audited `unsafe` modules (CLAUDE.md rule 5;
the user, 2026-12-22): its two `unsafe` calls are of functions compiled with processor features, each made only at a
width found on the processor just before.

`math::exp_in_place` runs through it since then (CORE-MATH's fast path eight values at a time with AVX-512, four as
before otherwise), and `math::log1p_in_place` is new: CORE-MATH's fast path of `log1p` for values below 2^-12 in
magnitude, four or eight at a time, `log1p` itself for the rest. Both have the scalar functions' bits for every value
(`in_place_copies_are_the_scalar_functions`; the exponential's 2^32 random values again, 2026-12-22).

## The files fetched from outside (`src/assets/`; 2026-12-28)

larmorx's own code, ported from nothing: the table of the files that programs need and larmorx never ships
(`table.rs`, `freesurfer.rs`: names, sizes, SHA-256, addresses, owners and licences, facts about files), the
service that finds or fetches them (`mod.rs`), the downloads by the platform's `curl`, `wget` or Python as a child
process (`download.rs`), and the reader of compressed tar archives (`archive.rs`; its header reading was
`crates/larmorx-fsl/src/data.rs`'s, 2026-11-05).
