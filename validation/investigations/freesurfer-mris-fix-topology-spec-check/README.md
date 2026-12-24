# `specs/mris_fix_topology.md`, checked by a model; a finished patch's fitness measured

**Closed to the clean-room implementer of `mris_fix_topology`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool `../freesurfer-mris-fix-topology-compare/`, which runs the prebuilt
`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_topology_fitness` (built from `fitness.cpp`; `BUILD_INFO.txt` there): run, never read.

Three programs in plain loops, one thread, each including the one before:

| File | From | Gives |
|---|---|---|
| `model.cpp` | §2.3, §3 steps 2 to 7 and 12 (and surfio §19, §36, §40, §87, §136, §152, §158.11) | the sphere smoothed and centred, the ambiguous faces, the defects, their borders and hulls: the three defect files and the lines with counts |
| `statistics.cpp` | §3 steps 9 and 10, §4 steps 2 to 4 (surfio §103, §126.3, §126.4, §139.2) | the five lines of `Computing Initial Surface Statistics` |
| `fitness.cpp` | §3 step 7, §4 steps 5 and 6, §4b.5, §4c.6, §4c.7 | from a finished `?h.orig.premesh`: each defect's patch and the five terms of its fitness |

The last two call FreeSurfer's own functions, by name, for the small matrices' decompositions and the histogram's smoothing (compared elsewhere: fs.maths' open probe).

```sh
D=validation/investigations/freesurfer-mris-fix-topology-spec-check; W=<a scratch folder>
g++ -O2 -ffp-contract=off -o $W/model $D/model.cpp
for p in statistics fitness; do validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/$p $PWD/$D/$p.cpp; done
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/model --statistics $W/statistics --work $W [--heads ds005454-sub-16]
python -P validation/investigations/freesurfer-mris-fix-topology-compare/topology.py fitness --variants s1 --who replica --show   # fitness.cpp against the runs' own lines
```

## Results (relay 47, 2026-12-23)

- **The defects**: twelve recorded hemispheres (six heads; 15 to 96 defects each): the 36 files byte for byte, 73 lines, at the first run.
- **The statistics**: the 60 lines, to the last printed digit, after two facts the text did not say: the input surface still counts as a sphere while the original positions are its own (so half its faces' normals are turned round), and the defects' vertices keep the sphere's normals when the curvatures are fitted.
- **The fitness**: of 630 defects in 21 finished runs 582 have all five terms as the run said, to the fourth decimal; the largest differences: faces 0.0001, vertices 0.006, normals 0.012, curvatures 0.055, volume 0.002. What is left: a few voxels at equal distance from two faces (the order of a vertex's faces in the file is not the run's), and patches some of whose vertices the last step moved
  to part faces that cut each other. The text gained: the border discards nothing; the rings go over defect vertices; the histograms' bin size is 0; the likelihood takes the sampled value, not the byte; later defects are still holes.
