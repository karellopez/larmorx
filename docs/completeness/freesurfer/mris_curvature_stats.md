# mris_curvature_stats, option by option

The rows behind this program's line in [freesurfer.md](../freesurfer.md), where the states are explained. The call shown is
the one both programs ran; folders are left out of it. Made by `validation/investigations/completeness/freesurfer.py`; not
edited by hand.

## The call itself (1 of 1)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| the call without the options below | mris_curvature_stats.cpp | same | `mris_curvature_stats --filterLabel hits2 -G subj lh` | yes |

## Options (42 of 42)

| Item | In the source | Replica | The call, or what is open | On a whole head |
|---|---|---|---|---|
| `--version` | mris_curvature_stats.cpp:513 | same | `mris_curvature_stats --version` | yes |
| `-version` | mris_curvature_stats.cpp:513 | same | `mris_curvature_stats -version` | yes |
| `--all-info` | mris_curvature_stats.cpp:513 | same | `mris_curvature_stats --all-info` | yes: `mris_curvature_stats --all-info --filterLabel hits2 -G subj lh` |
| `-all-info` | mris_curvature_stats.cpp:513 | same | `mris_curvature_stats -all-info` | yes: `mris_curvature_stats -all-info --filterLabel hits2 -G subj lh` |
| `--lowPassFilter` (float) | mris_curvature_stats.cpp:2417 | same | `mris_curvature_stats --lowPassFilter 1 --filterLabel hits.label --regionalPercentages -l part subj lh curv` | yes |
| `--regionalPercentages` | mris_curvature_stats.cpp:2423 | same | `mris_curvature_stats --lowPassFilter 1 --filterLabel hits.label --regionalPercentages -l part subj lh curv` | yes: `mris_curvature_stats -l ../label/rh.cortex.label -m --regionalPercentages -G sub-16 rh curv` |
| `--shapeIndex` | mris_curvature_stats.cpp:2426 | same | `mris_curvature_stats -G --shapeIndex --signedPrincipals -o log2 -h 5 subj lh` | yes |
| `--vertexAreaNormalize` | mris_curvature_stats.cpp:2429 | same | `mris_curvature_stats --vertexAreaNormalize -m subj lh curv` | yes |
| `--vertexAreaWeigh` | mris_curvature_stats.cpp:2432 | same | `mris_curvature_stats --vertexAreaWeigh -m -h 3 subj lh curv` | yes |
| `--vertexAreaNormalizeFrac` | mris_curvature_stats.cpp:2435 | same | `mris_curvature_stats --vertexAreaNormalizeFrac -m -G subj lh` | yes |
| `--vertexAreaWeighFrac` | mris_curvature_stats.cpp:2438 | same | `mris_curvature_stats --vertexAreaWeighFrac -m subj lh curv` | yes |
| `--lowPassFilterGaussian` (float) | mris_curvature_stats.cpp:2441 | same | `mris_curvature_stats --lowPassFilterGaussian 0.03 -m -G subj lh curv` | yes |
| `--highPassFilterGaussian` (float) | mris_curvature_stats.cpp:2448 | same | `mris_curvature_stats --highPassFilterGaussian -0.03 -G -m subj lh` | yes |
| `--highPassFilter` (float) | mris_curvature_stats.cpp:2455 | same | `mris_curvature_stats --highPassFilter 0.5 --filterLabel hits2 -G subj lh` | yes |
| `--postScale` (float) | mris_curvature_stats.cpp:2461 | same | `mris_curvature_stats --postScale 3 subj lh curv` | yes |
| `--filterLabel` (word) | mris_curvature_stats.cpp:2466 | same | `mris_curvature_stats --filterLabel hits2 -G subj lh` | yes |
| `--discrete` | mris_curvature_stats.cpp:2472 | same | `mris_curvature_stats -G --continuous -m --discrete --continuous subj lh curv` | yes |
| `--continuous` | mris_curvature_stats.cpp:2475 | same | `mris_curvature_stats --continuous --filterLabel hits2 -G subj lh` | yes |
| `--writeCurvatureFiles` | mris_curvature_stats.cpp:2478 | same | `mris_curvature_stats -g -M --SIGNEDprincipals --writecurvaturefiles subj lh` | yes |
| `--signedPrincipals` | mris_curvature_stats.cpp:2481 | same | `mris_curvature_stats -g -M --SIGNEDprincipals --writecurvaturefiles subj lh` | yes |
| `-o` (word) | mris_curvature_stats.cpp:2485 | same | `mris_curvature_stats -G -p 3 -o log3 subj lh curv` | yes |
| `-f` (word) | mris_curvature_stats.cpp:2493 | same | `mris_curvature_stats -m --writeCurvatureFiles -G -o log1 -F smoothwm subj lh curv sulc` | yes |
| `-l` (word) | mris_curvature_stats.cpp:2498 | same | `mris_curvature_stats --lowPassFilter 1 --filterLabel hits.label --regionalPercentages -l part subj lh curv` | yes: `mris_curvature_stats -l ../label/rh.cortex.label -m --regionalPercentages -G sub-16 rh curv` |
| `-a` (int) | mris_curvature_stats.cpp:2503 | same | `mris_curvature_stats -a 3 -c 2 -o log4 -h 3 subj lh curv` | yes |
| `-c` (float) | mris_curvature_stats.cpp:2508 | same | `mris_curvature_stats -a 3 -c 2 -o log4 -h 3 subj lh curv` | yes |
| `-d` (float) | mris_curvature_stats.cpp:2514 | same | `mris_curvature_stats -d -1 -e 1.5 -n -o log5 -h 4 subj lh curv` | yes |
| `-e` (float) | mris_curvature_stats.cpp:2520 | same | `mris_curvature_stats -d -1 -e 1.5 -n -o log5 -h 4 subj lh curv` | yes |
| `-g` | mris_curvature_stats.cpp:2526 | same | `mris_curvature_stats --filterLabel hits2 -G subj lh` | yes |
| `-s` (int) | mris_curvature_stats.cpp:2529 | same | `mris_curvature_stats -- -s 3 --bogus subj lh sulc` | yes |
| `-h` (int) | mris_curvature_stats.cpp:2535 | same | `mris_curvature_stats -a 3 -c 2 -o log4 -h 3 subj lh curv` | yes |
| `-p` (int) | mris_curvature_stats.cpp:2549 | same | `mris_curvature_stats -G -p 3 -o log3 subj lh curv` | yes |
| `-b` (float) | mris_curvature_stats.cpp:2557 | same | `mris_curvature_stats -h 5 -b 100 subj lh curv` | yes |
| `-i` (float) | mris_curvature_stats.cpp:2563 | same | `mris_curvature_stats -c 1234567 -i 0.3 -h 10 subj lh curv` | yes |
| `-j` (float) | mris_curvature_stats.cpp:2569 | same | `mris_curvature_stats -p 4 -i -0.5 -j 1 subj lh curv` | yes |
| `-z` (int) | mris_curvature_stats.cpp:2575 | same | `mris_curvature_stats -z 482 subj lh curv` | yes |
| `-q` (int) | mris_curvature_stats.cpp:2581 | same | `mris_curvature_stats -h 3 -q 4 subj lh curv` | yes |
| `-n` | mris_curvature_stats.cpp:2587 | same | `mris_curvature_stats -d -1 -e 1.5 -n -o log5 -h 4 subj lh curv` | yes |
| `-m` | mris_curvature_stats.cpp:2591 | same | `mris_curvature_stats -g -M --SIGNEDprincipals --writecurvaturefiles subj lh` | yes |
| `-v` | mris_curvature_stats.cpp:2594 | same | `mris_curvature_stats -v` (prints and stops) | - |
| `-?` | mris_curvature_stats.cpp:2598 | same | `mris_curvature_stats -?` (prints and stops) | - |
| `-u` | mris_curvature_stats.cpp:2598 | same | `mris_curvature_stats -u` (prints and stops) | - |
| `--` | mris_curvature_stats.cpp:2603 | same | `mris_curvature_stats -- -s 3 --bogus subj lh sulc` | yes |
