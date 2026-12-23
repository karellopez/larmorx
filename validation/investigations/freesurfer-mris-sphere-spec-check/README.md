# `specs/freesurfer-mris-sphere.md`, checked by a model

**Closed to the clean-room implementer of `mris_sphere`** (and of any other program of the surface family): the model
was written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses the open
tool `../freesurfer-mris-sphere-compare/`.

`model.py` is the spec's §4 in Python, written from its text: whole arrays at a time, double precision, its own random
numbers, the averaging as a sparse matrix, the last folds removed locally. It answers whether the text is enough and
what the free choices move. Not a candidate: it is slow, and it prints nothing of §5.

```sh
M=validation/investigations/freesurfer-mris-sphere-spec-check/model.py
scripts/orchestration/boxed.sh 3 python -P $M --head ds005454-sub-16 --hemi rh --call full --out <file.npy>
scripts/orchestration/boxed.sh 3 python -P $M --head ds005454-sub-16 --hemi rh --call quick --out <file.npy>
#   --draws apart (the spec's rule), sector (one vertex per 45 degrees), random; --seed <k>
```

@@RESULTS@@
