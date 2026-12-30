# `antsRegistration`'s specification, checked by a model of its text

**Closed to the clean room of `antsRegistration`** (written by the specification's author, who has read ANTs' source; `docs/porting-guide.md` §1).

`model.py` holds the mathematics of `specs/antsRegistration.md`, sections 4.1 to 4.9, written from the text in numpy, and lays it beside ANTs 2.6.5 on
the template's and one participant's BOLD references (2 mm and 1.4 mm; double precision, one thread, every voxel in the metric).

    WORK=<a scratch folder> TIE=-1e-9 scripts/orchestration/boxed.sh 6 python -P validation/investigations/ants-registration-spec-check/model.py [case ...]

**Results (relay 1, 2026-12-30).** Eight SyN calls (CC of radius 2 and 4, one and two levels, winsorizing and histogram matching, smoothing, a total variance, Mattes
with weights per axis, two metrics with both masks, mean squares, Demons, the joint histogram): the forward and inverse fields lie within 1e-5 mm of ANTs' everywhere (displacements up to 9 mm), the values agree to
2e-8 and the stop rule's numbers to 1e-7. Linear: Mattes' value at the start to 2e-8; the stop rule over 30 iterations to 3e-9.

Two things the comparison found, both now in the text:

- **A tie decides how good the inverse is** (`TIE`). With a gradient step of 0.1 the first error of an iteration's inverse is 0.1 voxel at its longest, which is exactly the limit at which the
  search for the inverse ends. The last digit decides whether it makes one pass (of three quarters) or more: 0.08 mm at most after four iterations.
- **The far tails of the smoothing filter count** (`GAUSSIAN=1`: a true Gaussian). In double precision windows of the empty background with a variance of 1e-10 still have a correlation; ANTs' recursive filter
  reaches further into the background than a Gaussian: the value 0.013 apart, the field 0.005 mm on average and 0.17 at most after three iterations.
