# Findings: FreeSurfer 8.2.0's `mris_ca_label` (replica, track G)

**Closed to FreeSurfer clean-room implementers** (written from FreeSurfer's source:
`mris_ca_label/mris_ca_label.cpp`, `utils/gcsa.cpp`, `utils/mrisurf_defect.cpp`, `utils/label.cpp`). The
behaviour is in `specs/mris_ca_label.md`; the defects' texts in `larmorx_core::defects` (FS-1681 to
FS-1697).

## 1. What costs FreeSurfer its time, and why none of it is needed

`gcsaVertexGibbsLogLikelihood` runs for the vertex and each of its neighbours, for every label tried, at every pass.
Each call searches the prior sphere's hash table for the vertex's node and the classifier sphere's for the
prior node's, copies the means, inverts the covariance, takes its determinant and logarithm. The sphere, the
atlas and the edges never change during the run, so the port does each once (`gcsa::Nodes`, `Edges`) and
keeps the sums in FreeSurfer's order: the same bits. With the neighbours' terms taken once per centre vertex
(below), the whole relabelling takes 0.7 s of FreeSurfer's several. What is left of the port's time is the
reading: the order 7 icosahedron as text, the two hash tables, the surface, its second fundamental form.

## 2. The neighbours' likelihoods use the centre's inputs

`gcsaNbhdGibbsLogLikelihood` passes `v_inputs`, the centre vertex's curvature, to the neighbours' calls too. A
neighbour's label is the same for every label tried at the centre, so its Mahalanobis term is one constant
added to every candidate: it decides nothing but the last bit of a tie, and the size of the sum FS-1685 cuts.
Kept (no switch).

## 3. The defects

- **FS-1681.** `GCSAsourceToPriorVertexNo` calls `MHTfindClosestVertexNo2(mht, mris_priors, mris_priors, v, ...)` with a `v` of
  another surface: `v - mris_for_v->vertices` is out of range, `cheapAssert` at mrishash.cpp:2501.
- **FS-1682.** No read of `GCSAread` is checked. Cut in its classes: `MatrixAsciiReadFrom` returns NULL, `MatrixDeterminant`
  crashes. Cut in its priors: the last numbers' bytes come from the stack, the loops over them do not end in
  any time tried (200 s). Cut in its header: 0 inputs, an order 0 sphere, every vertex labelled -1, status 0.
- **FS-1683.** `inputs[GCSA_MAX_INPUTS]` (10), `fname[STRLEN]`; `VECTOR_ELT(v_x, i + 1)` for `i < ninputs` whatever the file's
  matrix sizes.
- **FS-1684.** `gcsaFixSingularCovarianceMatrices`' second loop calls `MatrixInverse(m_cov, NULL)`: `m_cov` is the pointer the first
  loop left, the last class with enough training, not `gcs->m_cov`. With no such class it is NULL: `ErrorExit`. For
  the distribution's atlases every determinant is positive and that last class has an inverse: no difference.
- **FS-1685.** `int max_ll, ll` in `GCSAreclassifyLabel`. Effect on the recorded steps: section 4.
- **FS-1686.** `mris->ct` NULL: `CTABentryNameToAnnotation` dereferences it (`-l`); `CTABfindAnnotation` and `CTABfindName` print
  `ct was NULL` and leave `old_index` and `index` unset (`-aseg`): no annotation changes, and the count printed is what the
  stack held (0 and 2,251 in two runs of the same call).
- **FS-1687.** `return(err)` with `err` 0 after the message.
- **FS-1688.** `MHTfindClosestVertexNoXYZ` gives -1: `&vertices[-1]`.
- **FS-1696.** The missing file is looked for as `<name>.gii`; `mrisReadGIFTIfile` returns NULL, `MRISreadVertexPositions` 1, but
  `MRISreadCanonicalCoordinates` returns `Gerror`, still 0. The canonical positions stay 0, the projection onto the
  sphere gives NaN, FS-1688 follows.
- **FS-1697.** `MatrixPrint(stdout, gcs->v_means)` without a test of `gcs`.
- `errno` is left at ERANGE when `exp` gives 0 in `GCSANclassify` (a vertex far from a narrow class), and the next
  `ErrorPrintf` prints `Numerical result out of range`: a property of the arithmetic, not of the language settings
  (`FS_DISABLE_LANG=1` on both sides); modelled.

## 4. What decides a label besides the data

The relabelling's result depends on the order of its vertices, which the seed gives. Measured on the 36
annotations of the classic stream (`validation/probes/fs-ca-label/spread.py`): the official program with
another seed than recon-all's 1234 labels 0.41 to 2.35 % of the vertices differently (381 to 3,839 of 119,164 to
166,573). FS-1685's correction changes 0 to 45 of them, none on 24 of the 36 (the recorded steps of both streams:
48 of 72 the same bytes by default). The default's other
difference from FreeSurfer, the correctly rounded `exp` and `log`, was not measured apart; on those 48 steps it
changes nothing.

## 5. Speed

The port takes 0.34 to 0.36 of FreeSurfer's time at 1, 4 and 8 threads (a first estimate under load; the
validation record). FreeSurfer's own threads help it little: the relabelling runs on one. In the port the
searches of section 1 and the library's loops use the run's threads; the rest is one thread's.
