# mris_sphere, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_sphere.cpp | same | `mris_sphere -q lh.i lh.o` | yes: `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` |

## Options (68 of 68, 3 never compared)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `-version` | mris_sphere.cpp:111 | same | `mris_sphere -version` | long |
| `--all-info` | mris_sphere.cpp:111 | same | `mris_sphere --all-info` | long |
| `-all-info` | mris_sphere.cpp:111 | same | `mris_sphere -all-info` | long |
| `--help` | mris_sphere.cpp:466 | same | `mris_sphere --help` (prints and stops) | - |
| `--usage` | mris_sphere.cpp:466 | same | `mris_sphere --usage` (prints and stops) | - |
| `--version` | mris_sphere.cpp:470 | same | `mris_sphere --version -seed 3 -q -a 8 lh.in lh.out` | long |
| `-dist` (float) | mris_sphere.cpp:474 | same | `mris_sphere -q -dist abc -a 8 lh.in lh.out` | long |
| `-lm` | mris_sphere.cpp:480 | same | `mris_sphere -q -lm -a 8 lh.in lh.out` | long |
| `-avgs` (int) | mris_sphere.cpp:485 | same | `mris_sphere -seed 5 -avgs 3 -a 64 lh.in lh.out` | long |
| `-rotate` (float, float, float) | mris_sphere.cpp:494 | same | `mris_sphere -q -rotate 10 20 30 -a 8 lh.in lh.out` | long |
| `-openmp` (int) | mris_sphere.cpp:503 | same | `mris_sphere -openmp 2 -q -a 8 lh.in lh.out` | long |
| `-threads` (int) | mris_sphere.cpp:503 | same | `mris_sphere -threads 2 -seed 1234 rh.in rh.sphere` | long |
| `-rusage` (word) | mris_sphere.cpp:516 | same | `mris_sphere -q -rusage ru.txt -a 8 lh.in lh.out` | long |
| `-talairach` | mris_sphere.cpp:522 | same | `mris_sphere -q -talairach -a 8 lh.in lh.out` | long |
| `-remove_negative` (int) | mris_sphere.cpp:527 | same | `mris_sphere -q -remove_negative 1 -a 8 lh.in lh.out` | long |
| `-notal` | mris_sphere.cpp:536 | same | `mris_sphere -q -talairach -notal -a 8 lh.in lh.out` | long |
| `-dt` (float) | mris_sphere.cpp:541 | same | `mris_sphere -seed 5 -M 0.5 -dt 0.2 -a 64 lh.in lh.out` | long |
| `-curv` (float) | mris_sphere.cpp:548 | same | `mris_sphere -seed 1 -curv 0.3 -n 2 -a 1 lh.i lh.o` | long |
| `-area` (float) | mris_sphere.cpp:554 | same | `mris_sphere -seed 1 -a 16 -area 0 lh.i lh.o` | long |
| `-iarea` (float) | mris_sphere.cpp:560 | same | `mris_sphere -seed 1 -I -iarea 0.5 -inlarea 0.5 -ispring 0.2 -itspring 0.1 -spring_norm 0.3 -sphere 0.1 -convex 0.4 -itol 50 -in 40 -n 1 -a 0 lh.i lh.o` | long |
| `-itol` (float) | mris_sphere.cpp:566 | same | `mris_sphere -seed 1 -q -in 5 -itol 50 lh.i lh.o` | long |
| `-in` (int) | mris_sphere.cpp:572 | same | `mris_sphere -T a.lta v.mgh -q -a 8 -in 30 lh.cube lh.t10` | long |
| `-idt` (float) | mris_sphere.cpp:578 | same | `mris_sphere -q -a 0 -in 1 -n 0 -idt 0.5 -seed 1 lh.i lh.o` | long |
| `-iavgs` (int) | mris_sphere.cpp:584 | same | `mris_sphere -seed 1 -q -in 5 -iavgs 3 lh.i lh.o` | long |
| `-inlarea` (float) | mris_sphere.cpp:590 | same | `mris_sphere -seed 1 -I -iarea 0.5 -inlarea 0.5 -ispring 0.2 -itspring 0.1 -spring_norm 0.3 -sphere 0.1 -convex 0.4 -itol 50 -in 40 -n 1 -a 0 lh.i lh.o` | long |
| `-ispring` (float) | mris_sphere.cpp:596 | same | `mris_sphere -seed 1 -q -in 5 -ispring 0.2 lh.i lh.o` | long |
| `-adaptive` | mris_sphere.cpp:602 | same | `mris_sphere -q -adaptive -a 1 lh.i lh.o` | long |
| `-nbrs` (int) | mris_sphere.cpp:607 | same | `mris_sphere -seed 1 -a 16 -nbrs 3 lh.i lh.o` | long |
| `-spring` (float) | mris_sphere.cpp:613 | same | `mris_sphere -seed 1 -spring 0.3 -n 2 -a 1 lh.i lh.o` | long |
| `-tspring` (float) | mris_sphere.cpp:619 | same | `mris_sphere -seed 1 -a 4 -tspring 0.2 lh.i lh.o` | long |
| `-itspring` (float) | mris_sphere.cpp:625 | same | `mris_sphere -seed 1 -q -in 5 -itspring 0.1 lh.i lh.o` | long |
| `-convex` (float) | mris_sphere.cpp:631 | same | `mris_sphere -seed 1 -q -in 5 -convex 0.4 lh.i lh.o` | long |
| `-expand` (float) | mris_sphere.cpp:637 | same | `mris_sphere -expand 0.5 -seed 1 lh.i lh.o` | long |
| `-spring_norm` (float) | mris_sphere.cpp:643 | same | `mris_sphere -seed 1 -q -in 5 -spring_norm 0.3 lh.i lh.o` | long |
| `-sphere` (float) | mris_sphere.cpp:649 | same | `mris_sphere -seed 1 -q -in 5 -sphere 0.1 lh.i lh.o` | long |
| `-name` (word) | mris_sphere.cpp:655 | same | `mris_sphere -q -name foo -a 8 lh.in lh.out` | long |
| `-angle` (float) | mris_sphere.cpp:661 | same | `mris_sphere -seed 1 -a 16 -angle 0.6 lh.i lh.o` | long |
| `-tol` (word) | mris_sphere.cpp:673 | same | `mris_sphere -seed 5 -tol 2 -a 64 lh.in lh.out` | long |
| `-error_ratio` (float) | mris_sphere.cpp:682 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` | long |
| `-dt_inc` (float) | mris_sphere.cpp:688 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` | long |
| `-NLAREA` (float) | mris_sphere.cpp:694 | same | `mris_sphere -seed 1 -a 64 -nlarea 0.2 lh.i lh.o` | long |
| `-PAREA` (float) | mris_sphere.cpp:700 | same | `mris_sphere -seed 1 -a 16 -parea 0.2 lh.i lh.o` | long |
| `-RADIUS` (float) | mris_sphere.cpp:706 | same | `mris_sphere -q -RADIUS 50 -a 8 lh.in lh.out` | long |
| `-RA` | mris_sphere.cpp:712 | same | `mris_sphere -q -RA -a 8 lh.in lh.out` | long |
| `-debug` | mris_sphere.cpp:717 | diagnostic |  | - |
| `-NLDIST` (float) | mris_sphere.cpp:722 | same | `mris_sphere -seed 5 -NLDIST 0.3 -a 16 lh.in lh.out` | long |
| `-vnum` (float, float) | mris_sphere.cpp:728 | same | `mris_sphere -q -vnum 250 4 -a 8 lh.in lh.out` | long |
| `-distances` (float, float) | mris_sphere.cpp:728 | same | `mris_sphere -q -distances 250 4 -a 8 lh.in lh.out` | long |
| `-dt_dec` (float) | mris_sphere.cpp:736 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` | long |
| `-seed` (int) | mris_sphere.cpp:742 | same | `mris_sphere -seed 1 lh.i lh.o` | yes: `mris_sphere -q -p 6 -a 128 -seed 1234 ../surf/lh.inflated.nofix ../surf/lh.qsphere.nofix` |
| `-left-right-reverse` | mris_sphere.cpp:749 | same | `mris_sphere -q -left-right-reverse -a 8 lh.in lh.out` | long |
| `-remove-vol-geom` | mris_sphere.cpp:750 | same | `mris_sphere -q -remove-vol-geom -a 8 lh.in lh.out` | long |
| `-no-vol-geom` | mris_sphere.cpp:751 | same | `mris_sphere -q -no-vol-geom surf/lh.inflated surf/out` | long |
| `-t` (word, word) | mris_sphere.cpp:755 | same | `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` | yes: `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` |
| `-o` (word) | mris_sphere.cpp:760 | same | `mris_sphere -seed 5 -O white -a 64 lh.in lh.out` | long |
| `-p` (int) | mris_sphere.cpp:765 | same | `mris_sphere -seed 1 -a 4 -p 2 lh.i lh.o` | yes: `mris_sphere -q -p 6 -a 128 -seed 1234 ../surf/lh.inflated.nofix ../surf/lh.qsphere.nofix` |
| `-q` | mris_sphere.cpp:770 | same | `mris_sphere -q lh.i lh.o` | yes: `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` |
| `-l` | mris_sphere.cpp:784 | same | `mris_sphere -q -L lh.in lh.out` | long |
| `-b` (float) | mris_sphere.cpp:787 | same | `mris_sphere -q -dt 0.1 -B 2 -M 0.5 -error_ratio 1.1 -dt_inc 1.1 -dt_dec 0.9 -a 8 lh.in lh.out` | long |
| `-s` (float) | mris_sphere.cpp:792 | same | `mris_sphere -q -S 0.5 -a 8 lh.in lh.out` | long |
| `-v` (int) | mris_sphere.cpp:797 | diagnostic |  | - |
| `-d` (float) | mris_sphere.cpp:801 | same | `mris_sphere -seed 1 -D 0.5 -n 1 -a 0 lh.i lh.o` | long |
| `-r` | mris_sphere.cpp:807 | same | `mris_sphere -q -R -a 8 lh.in lh.out` | long |
| `-m` (float) | mris_sphere.cpp:811 | same | `mris_sphere -seed 1 -a 16 -m 0.7 lh.i lh.o` | long |
| `-w` (int) | mris_sphere.cpp:817 | diagnostic |  | - |
| `-i` | mris_sphere.cpp:824 | same | `mris_sphere -seed 1 -I -in 10 -a 16 -angle 0.6 lh.i lh.o` | long |
| `-a` (int) | mris_sphere.cpp:828 | same | `mris_sphere -a 64 lh.in lh.out` | yes: `mris_sphere -T t.lta v.mgz -q -a 8 lh.in lh.out` |
| `-?` | mris_sphere.cpp:833 | same | `mris_sphere -?` (prints and stops) | - |
| `-h` | mris_sphere.cpp:833 | same | `mris_sphere -h` (prints and stops) | - |
| `-u` | mris_sphere.cpp:833 | same | `mris_sphere -u` (prints and stops) | - |
| `-n` (int) | mris_sphere.cpp:839 | same | `mris_sphere -seed 1234 -a 4 -N 3 lh.cube lh.s1` | long |
