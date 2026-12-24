# mris_sphere, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| the call without the options below | mris_sphere.cpp | same | `mris_sphere -q lh.in lh.out` |

## Options (64 of 64, 4 never compared)

| Item | In the source | Replica | The call, or what is open |
|---|---|---|---|
| `--help` | mris_sphere.cpp:466 | same | `mris_sphere --help` (prints and stops) |
| `--usage` | mris_sphere.cpp:466 | same | `mris_sphere --usage` (prints and stops) |
| `--version` | mris_sphere.cpp:470 | same | `mris_sphere --version -seed 3 -q -a 8 lh.in lh.out` |
| `-dist` (float) | mris_sphere.cpp:474 | same | `mris_sphere -q -dist abc -a 8 lh.in lh.out` |
| `-lm` | mris_sphere.cpp:480 | same | `mris_sphere -q -lm -a 8 lh.in lh.out` |
| `-avgs` (int) | mris_sphere.cpp:485 | same | `mris_sphere -seed 5 -avgs 3 -a 64 lh.in lh.out` |
| `-rotate` (float, float, float) | mris_sphere.cpp:494 | same | `mris_sphere -q -rotate 10 20 30 -a 8 lh.in lh.out` |
| `-openmp` (int) | mris_sphere.cpp:503 | same | `mris_sphere -openmp 2 -q -a 8 lh.in lh.out` |
| `-threads` (int) | mris_sphere.cpp:503 | same | `mris_sphere -threads 2 -seed 1234 rh.in rh.sphere` |
| `-rusage` (word) | mris_sphere.cpp:516 | same | `mris_sphere -q -rusage ru.txt -a 8 lh.in lh.out` |
| `-talairach` | mris_sphere.cpp:522 | same | `mris_sphere -q -talairach -a 8 lh.in lh.out` |
| `-remove_negative` (int) | mris_sphere.cpp:527 | same | `mris_sphere -q -remove_negative 1 -a 8 lh.in lh.out` |
| `-notal` | mris_sphere.cpp:536 | same | `mris_sphere -q -talairach -notal -a 8 lh.in lh.out` |
| `-dt` (float) | mris_sphere.cpp:541 | same | `mris_sphere -seed 5 -M 0.5 -dt 0.2 -a 64 lh.in lh.out` |
| `-curv` (float) | mris_sphere.cpp:548 | same | `mris_sphere -curv 0.5 -q lh.in lh.out` |
| `-area` (float) | mris_sphere.cpp:554 | same | `mris_sphere -seed 5 -area 0.5 -dist 0.5 -a 64 lh.in lh.out` |
| `-iarea` (float) | mris_sphere.cpp:560 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-itol` (float) | mris_sphere.cpp:566 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-in` (int) | mris_sphere.cpp:572 | same | `mris_sphere -T a.lta v.mgh -q -a 8 -in 30 lh.cube lh.t10` |
| `-idt` (float) | mris_sphere.cpp:578 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-iavgs` (int) | mris_sphere.cpp:584 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-inlarea` (float) | mris_sphere.cpp:590 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-ispring` (float) | mris_sphere.cpp:596 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-adaptive` | mris_sphere.cpp:602 | same | `mris_sphere -q -adaptive -a 8 lh.in lh.out` |
| `-nbrs` (int) | mris_sphere.cpp:607 | same | `mris_sphere -q -nbrs 2 -a 8 lh.in lh.out` |
| `-spring` (float) | mris_sphere.cpp:613 | same | `mris_sphere -spring 0.5 -q lh.in lh.out` |
| `-tspring` (float) | mris_sphere.cpp:619 | same | `mris_sphere -tspring 0.5 -q lh.in lh.out` |
| `-itspring` (float) | mris_sphere.cpp:625 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-convex` (float) | mris_sphere.cpp:631 | same | `mris_sphere -q -a 8 -N 4 -in 30 -angle 0.2 -convex 0.5 -RA rh.cube rh.q2` |
| `-expand` (float) | mris_sphere.cpp:637 | same | `mris_sphere -expand 0.5 -a 64 lh.in lh.out` |
| `-spring_norm` (float) | mris_sphere.cpp:643 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-sphere` (float) | mris_sphere.cpp:649 | same | `mris_sphere -q -in 40 -idt 0.5 -itol 2 -iavgs 4 -iarea 0.2 -inlarea 0.3 -ispring 0.2 -itspring 0.1 -convex 0.5 -spring_norm 0.5 -sphere 0.05 -a 16 rh....` |
| `-name` (word) | mris_sphere.cpp:655 | same | `mris_sphere -q -name foo -a 8 lh.in lh.out` |
| `-angle` (float) | mris_sphere.cpp:661 | same | `mris_sphere -seed 1234 -angle 0.5 -a 64 lh.in lh.sphere` |
| `-tol` (word) | mris_sphere.cpp:673 | same | `mris_sphere -seed 5 -tol 2 -a 64 lh.in lh.out` |
| `-error_ratio` (float) | mris_sphere.cpp:682 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` |
| `-dt_inc` (float) | mris_sphere.cpp:688 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` |
| `-NLAREA` (float) | mris_sphere.cpp:694 | same | `mris_sphere -seed 5 -NLAREA 0.5 -a 64 rh.in rh.out` |
| `-PAREA` (float) | mris_sphere.cpp:700 | same | `mris_sphere -PAREA 0.5 -q lh.in lh.out` |
| `-RADIUS` (float) | mris_sphere.cpp:706 | same | `mris_sphere -q -RADIUS 50 -a 8 lh.in lh.out` |
| `-RA` | mris_sphere.cpp:712 | same | `mris_sphere -q -RA -a 8 lh.in lh.out` |
| `-debug` | mris_sphere.cpp:717 | diagnostic |  |
| `-NLDIST` (float) | mris_sphere.cpp:722 | same | `mris_sphere -seed 5 -NLDIST 0.3 -a 16 lh.in lh.out` |
| `-vnum` (float, float) | mris_sphere.cpp:728 | same | `mris_sphere -q -vnum 250 4 -a 8 lh.in lh.out` |
| `-distances` (float, float) | mris_sphere.cpp:728 | same | `mris_sphere -q -distances 250 4 -a 8 lh.in lh.out` |
| `-dt_dec` (float) | mris_sphere.cpp:736 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` |
| `-seed` (int) | mris_sphere.cpp:742 | same | `mris_sphere -seed 1234 lh.in lh.sphere` |
| `-left-right-reverse` | mris_sphere.cpp:749 | same | `mris_sphere -q -left-right-reverse -a 8 lh.in lh.out` |
| `-remove-vol-geom` | mris_sphere.cpp:750 | same | `mris_sphere -q -remove-vol-geom -a 8 lh.in lh.out` |
| `-no-vol-geom` | mris_sphere.cpp:751 | same | `mris_sphere -q -no-vol-geom surf/lh.inflated surf/out` |
| `-t` (word, word) | mris_sphere.cpp:755 | same | `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` |
| `-o` (word) | mris_sphere.cpp:760 | same | `mris_sphere -seed 5 -O white -a 64 lh.in lh.out` |
| `-p` (int) | mris_sphere.cpp:765 | same | `mris_sphere -q -p 6 -a 128 -seed 1234 lh.cube lh.q0` |
| `-q` | mris_sphere.cpp:770 | same | `mris_sphere -q lh.in lh.out` |
| `-l` | mris_sphere.cpp:784 | same | `mris_sphere -q -L lh.in lh.out` |
| `-b` (float) | mris_sphere.cpp:787 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` |
| `-s` (float) | mris_sphere.cpp:792 | diagnostic |  |
| `-v` (int) | mris_sphere.cpp:797 | diagnostic |  |
| `-d` (float) | mris_sphere.cpp:801 | same | `mris_sphere -q -D 0.2 -seed 7 -a 8 lh.in lh.out` |
| `-r` | mris_sphere.cpp:807 | same | `mris_sphere -q -R -a 8 lh.in lh.out` |
| `-m` (float) | mris_sphere.cpp:811 | same | `mris_sphere -seed 5 -M 0.5 -dt 0.2 -a 64 lh.in lh.out` |
| `-w` (int) | mris_sphere.cpp:817 | diagnostic |  |
| `-i` | mris_sphere.cpp:824 | same | `mris_sphere -seed 5 -I -in 30 -a 16 -P 1 lh.in lh.out` |
| `-a` (int) | mris_sphere.cpp:828 | same | `mris_sphere -a 64 lh.in lh.out` |
| `-?` | mris_sphere.cpp:833 | same | `mris_sphere -?` (prints and stops) |
| `-h` | mris_sphere.cpp:833 | same | `mris_sphere -h` (prints and stops) |
| `-u` | mris_sphere.cpp:833 | same | `mris_sphere -u` (prints and stops) |
| `-n` (int) | mris_sphere.cpp:839 | same | `mris_sphere -seed 1234 -a 4 -N 3 lh.cube lh.s1` |
