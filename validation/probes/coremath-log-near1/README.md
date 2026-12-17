# coremath-log-near1

The check of larmorx's one addition to the port of CORE-MATH's `log`
(`crates/larmorx-core/src/math/log.rs`, `larmorx_core::math::log`, the default of `Libm::log`): since
2026-12-17 an argument within 1/16 of 1 is answered by the correctly rounded `log1p(x - 1)`
(`larmorx_core::math::log1p`, the port of CORE-MATH's `cr_log1p`; `x - 1` is exact there by Sterbenz's
lemma) instead of CORE-MATH's 128-bit accurate path. Both are the binary64 value nearest to the exact
ln x, so no bit may move; this probe compares the new `log` with CORE-MATH's C `cr_log`, built from its
source and called as a black box. Made by track A's relay 72 of FreeSurfer's port (mri_ca_register's
default mode spent most of its extra time there: its Jacobian energy takes `log(1 + exp(-k))` at every
node, an argument within about 2^-28 of 1).

Why: the fast path's error bound is absolute (about 2^-68.2), so next to 1, where the logarithm is
small, its rounding test fails for nearly every argument and the accurate path runs. Measured on the
main machine (one thread, release build, `larmorx_core::math`, the FMA copy): `log` of arguments 2^-30
to 2^-14 away from 1 about 195 to 200 ns a call before, `log1p(x - 1)` about 3 to 4 ns; 2^-14 to 2^-10
away 54 ns against 11 ns; 2^-10 to 2^-4 away 15 to 19 ns against 6 to 8 ns. glibc 2.35's `log`
(`log_glibc`) takes about 3 to 4 ns there.

- `src/main.rs` (its own cargo workspace, never part of larmorx's build): `coremath-log-near1
  <libcrlog.so> [log2n] [--threads T] [--wc <log.wc>]` compares the bits of `larmorx_core::math::log`
  and of the C's `cr_log` on every argument within `2^log2n` units in the last place of 1 on each side,
  on every argument within 4,096 units in the last place of the band's edges (15/16 and 17/16), on
  `2^log2n` arguments of each of four seeded families (a distance from 1 log-uniform on 2^-60..2^-4 with
  a random significand, below or above 1; uniform on (15/16, 17/16); uniform on (1/2, 2); random
  positive normal numbers), and with `--wc` on every hard-to-round case of CORE-MATH's `log.wc`. Prints
  the counts and `VERIFY-PASS` or `VERIFY-FAIL` (exit status 1) with the first difference.
- `build.sh` compiles `log.c` (CORE-MATH commit `040ee482a8ca`, the port's) with `gcc -O2
  -ffp-contract=off -fPIC -shared` (the system's gcc 11.4: `PATH=/usr/bin:$PATH` when another compiler
  comes first) and the probe.

```bash
PATH=/usr/bin:$PATH bash validation/probes/coremath-log-near1/build.sh <scratch>/near1 <workspace>/tags/core-math
scripts/orchestration/boxed.sh 4 <scratch>/near1/coremath-log-near1 <scratch>/near1/libcrlog.so 28 \
    --threads 8 --wc <workspace>/tags/core-math/src/binary64/log/log.wc
```

## Results (2026-12-17, the main machine, x86-64 with FMA)

```
1 + k ulp, k = 1..2^28: 268435456 arguments, 0 different
1 - k ulp, k = 1..2^28: 268435456 arguments, 0 different
0.9375 +- 4,096 ulp: 8193 arguments, 0 different
1.0625 +- 4,096 ulp: 8193 arguments, 0 different
distance 2^-60..2^-4 from 1, both sides: 268435456 arguments, 0 different
uniform on (15/16, 17/16): 268435456 arguments, 0 different
uniform on (1/2, 2): 268435456 arguments, 0 different
random positive normal numbers: 268435456 arguments, 0 different
log.wc (134937 cases): 134937 arguments, 0 different
VERIFY-PASS
```

`larmorx-core`'s unit test `math::log::tests::near_one_same_as_the_accurate_path` checks the same on
20,000 seeded arguments and the band's edges against CORE-MATH's own two paths (on every platform).
