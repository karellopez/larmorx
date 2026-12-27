# `mris_fix_topology` as a black box: FreeSurfer's own spread, and a candidate beside it

**Open to the clean-room implementer** of [`specs/freesurfer-mris-fix-topology.md`](../../../specs/freesurfer-mris-fix-topology.md): `topology.py` (the runs, their files, the program's own measure) and `rule.py` (the judging rule) hold no FreeSurfer code and no description of its source; it runs the official program through the oracle-output cache, or any command with the same arguments, and measures finished surfaces.
The program it measures patches with is prebuilt (`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_topology_fitness`); its source lies in `../freesurfer-mris-fix-topology-spec-check/`, **closed** to the clean room.

```sh
export PYTHONPATH=validation/src OPENBLAS_NUM_THREADS=1
B="scripts/orchestration/boxed.sh 4 python -P validation/investigations/freesurfer-mris-fix-topology-compare/topology.py"
$B queue --variants s1,s2 --who mine                                              # the runs still to make, one a line
$B job --head ds005454-sub-16 --hemi lh --variant s1 --who mine --command '<command line>'   # recon-all's call with the seed 1 (100 s to 30 minutes by FreeSurfer's program)
$B same --variants r --who mine [--against recorded|fs]                          # files byte for byte (the provenance aside)
$B fitness --variants s1 --who mine --show                                        # the program's own measure of each patch from the finished surface, beside the run's lines
$B band --variants s1,s2 --who mine --write                                       # per defect what each run said, the vertices outside the defects (band.json); then: $B tables
# the judging rule (the spec's section 6): a candidate named "mine", its seeds 1 to 5 on the twelve hemispheres
$B queue --variants s1,s2,s3,s4,s5 --who mine | while read a; do $B job $a --command '<command line>'; $B white $a [--later '<a command that takes a program's name and its arguments>']; done
R="scripts/orchestration/boxed.sh 6 python -P validation/investigations/freesurfer-mris-fix-topology-compare/rule.py"
$R measure --who mine --file mine.json                                            # each run against FreeSurfer's seven (3 minutes a hemisphere); what must be FreeSurfer's own (the rule's (a))
$R trial --who mine --file mine.json                                              # the rule, item by item
$R limits; $R chance                                                              # FreeSurfer's own spread (spread.json), the limits; how often a program as good passes
```

- `--who fs`: FreeSurfer's program; any other name: the runs of `--command` (kept apart by that name). Folders: `<workspace>/oracles/inputs/fs-topology-compare/<head>/`. The recorded heads are read only, copied first.
- Every run adds `-verbose_low`. No call sets a diagnostic level: the official program's licence check would print the licence file.
- **A patch's place**: points a tenth of a millimetre apart over both patches; from each the nearest point of the other; the mean over both areas, the distance 95 % stay within, the largest. Two samplings of one surface lie 0.02 mm apart by it (observed).

## Results

- 2026-12-23 (relay 47 of the spec writer), runs by larmorx's replica under `reproduce`: `same --variants r`: every run of recon-all's own seed gives the recorded files (with `-verbose_low` too); `same --who fs --against replica --variants s1,r`: FreeSurfer's program gives the replica's files with the seed 1 on three hemispheres and with 1234 on one.
- `fitness` on 21 runs (630 defects): 582 in all five terms as the run said; the largest difference of a fitness 0.06.
- **The spread** (relay 48): seven runs on each of the twelve hemispheres (the seeds 1234 and 1 to 5, one last bit of the input), 410 defects: `band.json` (what the runs said), `spread.json` (each run's patches by the program's own measure, their sizes, the crossings of the file, the 21 pairs' distances of the patches and of the first white surfaces that grow from them).
  Every defect file and everything outside the defects is the same in every run. Every file is one closed sphere, and every file holds crossing faces (2 to 1,288 pairs; `-int` gives the same file by FreeSurfer's program too, variant `n0`).
- The next steps by larmorx's replicas under `reproduce` give the recorded `orig` and `white.preaparc` bit for bit (`white`, seed 1234).
- **The rule tried on FreeSurfer's own method** (its program's options; the crossings aside): three generations instead of twenty-eight (`w1` to `w3`, twelve hemispheres): fails, in the fitness (-1.58) and in the white surfaces (0.123 mm, limit 0.117); thirty patches a generation (`b1`, `b2`, six hemispheres): passes (fitness +0.69, white surfaces 0.104 mm where FreeSurfer's lie 0.103 apart).
  Three of FreeSurfer's own runs in the candidate's place: 94.5 % of the trials pass everything (since 2026-12-25 the last share counts six of FreeSurfer's runs on both sides: the spec's §6).

## The rule on whole runs of FreeSurfer (relay 56, 2026-12-27)

`whole_runs.py <folder> <draws>`: FreeSurfer's twelve runs of each hemisphere (recon-all's own, the seeds 1 to 10, one with a nudged input), measured among themselves by `rule.py measure --own r,s1,s2,s3,s4,s5,e1,s6,s7,s8,s9,s10 --file <folder>/<head>.json`; in each draw five whole runs of every hemisphere stand in the candidate's place beside the other seven, and the rule judges them. (`rule.py chance`, with seven runs, had to deal each defect by itself, three against four.) The result: `specs/freesurfer-mris-fix-topology.md` §6.
