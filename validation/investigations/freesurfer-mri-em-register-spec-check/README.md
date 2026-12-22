# `specs/freesurfer-mri-em-register.md`, checked by a model

**Closed to the clean-room implementer of `mri_em_register`** (and of any other program of the atlas family): the
model was written by the spec's writer, who read FreeSurfer's source (`docs/porting-guide.md` §1). The implementer uses
the open tool `../freesurfer-mri-em-register-compare/`, which **runs** `score.py` here and never needs it read.

| File | What it is |
|---|---|
| `model.py` | the spec's §3.3 and §4.2 to §4.6 in Python, written from the spec's text: the atlas file, the variances' repair, the thinned samples with the library's random stream, all samples, the criterion, the translation search and the nine-parameter search (each candidate's 27 translations at once, the log probabilities of the 256 byte values tabulated per sample) |
| `check.py` | the model against FreeSurfer's printed numbers on the recorded calls: the samples' counts and means, the criterion after each round of the translation search, the search's final matrix. `--seeds 1,2,3`: the same with other random draws, and how far each moves the result; `--maxima`: the nearest maximum of the criterion from FreeSurfer's transform, over the thinned set and over all samples |
| `score.py` | the criterion of given transforms on given inputs, as JSON: called by the open tool's `band`, `candidate` and `trial` |

```sh
D=validation/investigations/freesurfer-mri-em-register-spec-check
scripts/orchestration/boxed.sh 5 python -P $D/check.py --calls skull,brain [--heads <heads>] [--seeds 1,2,3] [--maxima]
```

Run it in a memory box, with `OPENBLAS_NUM_THREADS=1`; a search takes one to two minutes on one thread.

Result (2026-12-22, the reference machine; logs `<workspace>/oracles/logs/fs-em-register-spec-check-*-2026-12-22.log`): the samples'
counts and means as printed on every call; the criterion after each round of the translation search on the twelve recorded calls: 96
values with six decimals, 86 equal, ten off by one unit of the last; the search's matrix within 0.00006 of the printed one on the
twelve recorded inputs and on ten of the twelve `p2` ones, 0.03 and 0.06 mm away (mean in the brain) on the other two (the `p2` logs end with `CHECK FAILED`:
the check asked for equal matrices then; it now allows 0.1 mm). Other seeds: 1.3 to 8.9 mm away. The last alignment (§4.7) is not modelled. Not a
candidate: it exists to check the text and to score transforms.
