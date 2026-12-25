# The test that failed once: what recon-all's texts depend on

**Closed to FreeSurfer clean-room implementers** (it runs the replica's cases).

On 2026-12-23 at 18:50 `random_longitudinal_streams` (`crates-freesurfer/larmorx-freesurfer-recon/tests/recon_official.rs`)
failed once in 23 runs, under the NaN trap library on a machine that nine agents' builds kept busy: the digest of the
default's texts was another one. Its texts were not kept. Relay 84 of track A repeated that day's own cases
(88214b642, `fs_recon_probe again <set> <mode> <rounds>`: the 200 cases again and again, 32 at a time in one process, each
text compared with the first round's) and changed one thing at a time:

| What was changed | Rounds | What changed |
|---|---|---|
| nothing: four processors for 32 threads, under the NaN trap library | 250 | nothing |
| the program stopped and continued: 4 % of the time running, 1.5 % | 3, 4 | nothing |
| the stand-ins' waits (6 ms) shortened to a microsecond, so that files share a clock tick | 14 | nothing in this set; in `random-runs` 2 of its cases, in 3 comparisons (`UpdateNeeded` compares two files of one tick) |
| the clock 30 times faster from the seventh second on (`fastclock.c`) | 6 | nothing |
| the clock 600 times faster from the seventh second on | 6 | 53 of the 200 texts; the lines shown (the first three that differ of each) are all `Longmc-Run-Time-Sec n`, now `nn` |
| the same, with the cases and masks since 2f30c7401 | 6 | nothing |

**What this shows.** `longmc` prints the seconds it took, and that day's mask turned each digit into an `n`: one that takes ten
seconds or more has an `n` more, and the digest changes. 2f30c7401 masks the whole number, and the fast clock then changes no text.

**What it does not show.** That the failing run had a `longmc` of ten seconds: nothing of that run was kept, and no run
here without the fast clock reproduced the failure. It is the only cause found, not a proven one. 2f30c7401 also took away the cases where one
of several programs side by side fails, which could be another. If a test of `recon_official.rs` fails again, it keeps the set's texts itself
(`crates-freesurfer/target/tmp/recon-texts/`), runs the set up to three times more, and its failure names the first case and line in which two runs
differ. (`random_last_streams` failed once more on 2026-12-24, on a busy machine, in a build without the clock's repair below: again without its text.)

Found on the way: the port's `touch` took the time from the clock, which can be later than the time the system gives a
file written just after it (Linux's clock for files moves in steps); it now asks the system for "now", as `touch` does.

```
gcc -O2 -shared -fPIC -o <scratch>/fastclock.so validation/investigations/recon-all-unstable-test/fastclock.c -ldl
scripts/orchestration/boxed.sh 10 env FASTCLOCK=600 LD_PRELOAD=<scratch>/fastclock.so \
    crates-freesurfer/target/release/examples/fs_recon_probe again random-long fix 6
```
