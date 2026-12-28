# `specs/mris_fix_topology.md`, checked by a model; a finished patch's fitness measured

**Closed to the clean-room implementer of `mris_fix_topology`** (and of any other program of the surface family): written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open tool `../freesurfer-mris-fix-topology-compare/`, which runs the prebuilt
`<workspace>/oracles/freesurfer-8.2.0-unit/probes/fs_topology_fitness` (built from `fitness.cpp`; `BUILD_INFO.txt` there): run, never read.

Four programs in plain loops, one thread, each including the one before:

| File | From | Gives |
|---|---|---|
| `model.cpp` | §2.3, §3 steps 2 to 7 and 12 (and surfio §19, §36, §40, §87, §136, §152, §158.11) | the sphere smoothed and centred, the ambiguous faces, the defects, their borders and hulls: the three defect files and the lines with counts |
| `statistics.cpp` | §3 steps 9 and 10, §4 steps 2 to 4 (surfio §103, §126.3, §126.4, §139.2) | the five lines of `Computing Initial Surface Statistics` |
| `fitness.cpp` | §3 step 7, §4 steps 5 and 6, §4b.5, §4c.6, §4c.7 | from a finished `?h.orig.premesh`: each defect's patch and the five terms of its fitness |
| `patch.cpp` | §4 step 7, §4b.9, §4b.10, §4c.2 to §4c.7 (surfio §36, §97) | each defect's first patch, from the edges in the table's own order: its counts and terms, beside the first `X=` and `fll=` lines (`firstpatch.py`) |

The last three call FreeSurfer's own functions, by name, for the small matrices' decompositions and the histogram's smoothing (compared elsewhere: fs.maths' open probe).

```sh
D=validation/investigations/freesurfer-mris-fix-topology-spec-check; W=<a scratch folder>
g++ -O2 -ffp-contract=off -o $W/model $D/model.cpp
for p in statistics fitness patch; do validation/investigations/freesurfer-volume-probe/build.sh <workspace> $W/$p $PWD/$D/$p.cpp; done
scripts/orchestration/boxed.sh 4 python -P $D/check.py --model $W/model --statistics $W/statistics --work $W [--heads ds005454-sub-16]
python -P validation/investigations/freesurfer-mris-fix-topology-compare/topology.py fitness --variants s1 --who replica --show   # fitness.cpp against the runs' own lines
scripts/orchestration/boxed.sh 4 python -P $D/firstpatch.py --program $W/patch --most 1200 [--show]                                # patch.cpp against them
```

## Results (relay 47, 2026-12-23)

- **The defects**: twelve recorded hemispheres (six heads; 15 to 96 defects each): the 36 files byte for byte, 73 lines, at the first run.
- **The statistics**: the 60 lines, to the last printed digit, after two facts the text did not say: the input surface still counts as a sphere while the original positions are its own (so half its faces' normals are turned round), and the defects' vertices keep the sphere's normals when the curvatures are fitted.
- **The fitness**: of 630 defects in 21 finished runs 582 have all five terms as the run said, to the fourth decimal; the largest differences: faces 0.0001, vertices 0.006, normals 0.012, curvatures 0.055, volume 0.002. What is left: a few voxels at equal distance from two faces (the order of a vertex's faces in the file is not the run's), and patches some of whose vertices the last step moved
  to part faces that cut each other. The text gained: the border discards nothing; the rings go over defect vertices; the histograms' bin size is 0; the likelihood takes the sampled value, not the byte; later defects are still holes.

## A patch from a given order (relay 48, 2026-12-23)

- **301 first patches** (eleven hemispheres, the defects of up to 1,200 vertices whose surroundings touch no earlier patch): vertices, edges, faces and dropped vertices equal in all, the five terms to the fourth decimal in 289, the others within 0.001 (the volume term's equally near faces). On ds005454-sub-16 every edge, its order, every face
  and every coordinate after the smoothing and the matching, bit for bit, beside a copy of the program that prints them.
- What the text had wrong or left out: a vertex's normal in the edge table (its corners' products not made unit), the defect vertices' missing intensities there (FS-1755), a face without a normal tried again a hundred times larger, no vertex marked when the faces are looked for, the curvature histograms not smoothed.
- **The making of a patch blows up a last digit**: one rounding of the face normals changed, 26 of 175 patches have a vertex more than 0.01 mm elsewhere, 19 more than 0.1 mm; 23 another fitness by more than 0.01, one by 8.7.

## Which corner stands first (relay 56, 2026-12-27)

`turned.py` holds §4b.10's rule for a new face's corners in `float`, from the text alone. The faces come from a copy of FreeSurfer's program with one line more after the face is added in the retessellation (`utils/mrisurf_defect.cpp`): when the face's first corner is no longer the vertex it was made for, `TURNED <the three as given> -> <the three as stored>` and
for each of the three `P <its position> C <its place on the sphere>` (`%a`) on standard error; run with `-ga -niters 0 -patches 1000 -correct_defect 11 -seed 3` on ds005454-sub-16's left hemisphere and `15 -seed 6` on ds002422-sub-02's.

**Results**: 4 such faces in the two runs, all 4 as the rule gives them; two of them are the clean room's patches 938 and 266, whose fitness differed.

## A normal of nothing but rounding (relay 58, 2026-12-27)

`remainder.py <first statistics.txt> <surface>`: §40's vertex normals in single precision on the topology clean room's small ball x281, whose vertex 76 has six faces lying on each other in pairs: 0 of 198 normals differ from FreeSurfer's, that vertex's among them (its sum is 6e-8 long and becomes the normal (0, 1, 0)). The text file is what a printing copy of FreeSurfer's program wrote (in the clean room's folder `from-spec-writer/`, outside the repository).
