// SPDX-License-Identifier: Apache-2.0
// fs-fix-topology's probe (relay 72 of track C): FreeSurfer 8.2.0's utils/mrisurf_defect.cpp
// compiled into the probe from the unit oracle's source tree, unchanged (build.sh: its own compile
// command from the unit oracle's build, the same compiler, flags, definitions and prefix map), so
// that the probe calls its file-local functions in the order mris_fix_topology's main and
// MRIScorrectTopology call them (mris_fix_topology.cpp 90-270, mrisurf_defect.cpp 7848-8150),
// then dumps the state at the point where the three defect files are written.
// CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).
//
//   fsfixtopo state <dump> <sdir> <subject> <hemi>   (the recorded call's names: qsphere.nofix,
//                                                     inflated.nofix, orig.nofix, brain, wm, .mgz)

#include "mrisurf_defect.cpp"
#include "mrisurf_project.h"

const char *Progname = "mris_fix_topology";

static void wi(FILE *fp, int v) { fwrite(&v, 4, 1, fp); }
static void wf(FILE *fp, float v) { fwrite(&v, 4, 1, fp); }

static void histo(FILE *fp, HISTOGRAM *h)
{
  wi(fp, h->nbins);
  wf(fp, h->bin_size);
  wf(fp, h->min);
  wf(fp, h->max);
  for (int i = 0; i < h->nbins; i++) wf(fp, h->bins[i]);
  for (int i = 0; i < h->nbins; i++) wf(fp, h->counts[i]);
}

int main(int argc, char *argv[])
{
  if (argc != 6 || strcmp(argv[1], "state")) {
    fprintf(stderr, "usage: fsfixtopo state <dump> <sdir> <subject> <hemi>\n");
    return 2;
  }
  const char *sdir = argv[3], *sname = argv[4], *hemi = argv[5];
  char fname[STRLEN];
  ErrorInit(NULL, NULL, NULL);
  DiagInit(NULL, NULL, NULL);
  // mris_fix_topology's main (lines 172-270)
  snprintf(fname, STRLEN, "%s/%s/surf/%s.qsphere.nofix", sdir, sname, hemi);
  MRIS *mris = MRISreadOverAlloc(fname, 1.1);
  if (!mris) return 3;
  strcpy(mris->subject_name, sname);
  MRISprojectOntoSphere(mris, mris, 100.0f);
  MRISsmoothOnSphere(mris, 5);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  snprintf(fname, STRLEN, "%s/%s/mri/brain.mgz", sdir, sname);
  MRI *mri = MRIread(fname);
  if (!mri) return 3;
  {
    float fmin, fmax;
    MRIvalRange(mri, &fmin, &fmax);
    if (fmax > 255) MRIscalarMul(mri, mri, 255 / fmax);
  }
  snprintf(fname, STRLEN, "%s/%s/mri/wm.mgz", sdir, sname);
  MRI *mri_wm = MRIread(fname);
  if (!mri_wm) return 3;
  if (MRISreadOriginalProperties(mris, "orig.nofix") != NO_ERROR) return 3;
  if (MRISreadVertexPositions(mris, "inflated.nofix") != NO_ERROR) return 3;
  MRISsaveVertexPositions(mris, TMP_VERTICES);
  MRISrestoreVertexPositions(mris, CANONICAL_VERTICES);
  MRIScomputeMetricProperties(mris);

  // MRIScorrectTopology (mrisurf_defect.cpp 7848-8150; the diagnostic branches left out: Gdiag 0)
  FACE_DEFECT_LIST *fdl;
  DEFECT_LIST *dl;
  DEFECT *defect;
  int i, n, vno, counter = 0, ninitialfaces;
  MHT *mht;
  HISTOGRAM *h_k1, *h_k2, *h_dot;
  MRI *mri_k1_k2;
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  MRISrestoreVertexPositions(mris, TMP_VERTICES);
  VoxelFromSRASmatrix = GetSurfaceRASToVoxelMatrix(mri);
  MRISrestoreVertexPositions(mris, CANONICAL_VERTICES);
  MRIScenterSphere(mris);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  fdl = MRISmarkAmbiguousVertices(mris, MARK_AMBIGUOUS);
  ninitialfaces = mris->nfaces;
  dl = MRISsegmentDefects(mris, MARK_AMBIGUOUS, MARK_SEGMENTED);
  MRISsetVals(mris, 0.0f);
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    defect->defect_number = i;
    for (n = 0; n < defect->nvertices; n++) mris->vertices[defect->vertices[n]].val = defect->area;
  }
  MRIScomputeMetricProperties(mris);
  MRISclearMarks(mris);
  MRISclearCurvature(mris);
  dl = mrisMergeNeighboringDefects(mris, dl);
  MRISclearMarks(mris);
  mht = MHTcreateFaceTable(mris);
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    defect->defect_number = i;
    mrisMarkRetainedPartOfDefect(mris, defect, fdl, AREA_THRESHOLD, MARK_RETAIN, MARK_DISCARD, mht, 0);
    mrisFindDefectConvexHull(mris, defect);
  }
  for (i = 0; i < dl->ndefects; i++) {
    int vno2, n2;
    defect = &dl->defects[i];
    for (n = 0; n < defect->nvertices + defect->nborder; n++) {
      if (n < defect->nvertices) {
        if (defect->status[n] == DISCARD_VERTEX) continue;
        vno = defect->vertices[n];
      } else
        vno = defect->border[n - defect->nvertices];
      VERTEX const *const v = &mris->vertices[vno];
      for (n2 = n + 1; n2 < defect->nvertices + defect->nborder; n2++) {
        if (n2 < defect->nvertices) {
          if (defect->status[n2] == DISCARD_VERTEX) continue;
          vno2 = defect->vertices[n2];
        } else
          vno2 = defect->border[n2 - defect->nvertices];
        if (vno == vno2) continue;
        VERTEX const *const vn = &mris->vertices[vno2];
        if (FEQUAL(vn->x, v->x) && FEQUAL(vn->y, v->y) && FEQUAL(vn->z, v->z)) counter++;
      }
    }
  }
  fprintf(stderr, "%d vertices coincident\n", counter);
  MHTfree(&mht);
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  mrisRipAllDefects(mris, dl, 1);
  mrisFindGrayWhiteBorderMean(mris, mri);
  mrisRipAllDefects(mris, dl, 0);
  MRISsaveVertexPositions(mris, TMP_VERTICES);
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  MRISaverageVertexPositions(mris, 2);
  MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
  MRISrestoreVertexPositions(mris, TMP_VERTICES);
  MRISsetNeighborhoodSizeAndDist(mris, 2);
  h_k1 = HISTOalloc(100);
  h_k2 = HISTOalloc(100);
  mri_k1_k2 = MRIalloc(100, 100, 1, MRI_FLOAT);
  h_dot = HISTOalloc(100);
  mrisComputePrincipalCurvatureDistributions(mris, h_k1, h_k2, mri_k1_k2);
  mrisComputeNormalDotDistribution(mris, h_dot);
  MRISrestoreVertexPositions(mris, TMP_VERTICES);
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    for (n = 0; n < defect->nvertices; n++)
      mris->vertices[defect->vertices[n]].curv = defect->status[n] == DISCARD_VERTEX ? -1 : 1;
  }
  MRIScomputeMetricProperties(mris);
  MRISclearCurvature(mris);
  MRISclearCurvature(mris);
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    for (n = 0; n < defect->nvertices; n++) mris->vertices[defect->vertices[n]].curv = i + 1;
  }
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    for (n = 0; n < defect->nborder; n++) mris->vertices[defect->border[n]].curv = i + 1;
  }
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    for (n = 0; n < defect->nchull; n++) mris->vertices[defect->chull[n]].curv = 2;
    for (n = 0; n < defect->nborder; n++) mris->vertices[defect->border[n]].curv = -1;
    for (n = 0; n < defect->nvertices; n++) mris->vertices[defect->vertices[n]].curv = i + 1;
  }

  // the dump (the format of fs_fixtopo_state.rs)
  FILE *fp = fopen(argv[2], "wb");
  if (!fp) return 4;
  fwrite("FIXTOPO1", 1, 8, fp);
  wi(fp, mris->nvertices);
  wi(fp, mris->nfaces);
  wi(fp, dl->ndefects);
  for (vno = 0; vno < mris->nvertices; vno++) {
    VERTEX const *v = &mris->vertices[vno];
    float f[] = {v->x, v->y, v->z, v->origx, v->origy, v->origz, v->cx, v->cy, v->cz, v->tx, v->ty,
                 v->tz, v->nx, v->ny, v->nz, v->val, v->val2, v->val2bak, v->curv, v->area, v->origarea};
    for (unsigned k = 0; k < sizeof(f) / sizeof(f[0]); k++) wf(fp, f[k]);
    wi(fp, v->marked);
    wi(fp, v->ripflag);
  }
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    wi(fp, defect->defect_number);
    wi(fp, defect->nvertices);
    for (n = 0; n < defect->nvertices; n++) wi(fp, defect->vertices[n]);
    for (n = 0; n < defect->nvertices; n++) wi(fp, defect->status[n]);
    wi(fp, defect->nborder);
    for (n = 0; n < defect->nborder; n++) wi(fp, defect->border[n]);
    wi(fp, defect->nchull);
    for (n = 0; n < defect->nchull; n++) wi(fp, defect->chull[n]);
    float f[] = {defect->area, defect->cx, defect->cy, defect->cz, defect->nx, defect->ny, defect->nz};
    for (unsigned k = 0; k < 7; k++) wf(fp, f[k]);
  }
  wi(fp, ninitialfaces);
  for (i = 0; i < ninitialfaces; i++) {
    wi(fp, fdl->nfaces[i]);
    for (n = 0; n < fdl->nfaces[i]; n++) wi(fp, fdl->faces[i][n]);
  }
  histo(fp, h_k1);
  histo(fp, h_k2);
  histo(fp, h_dot);
  for (int y = 0; y < 100; y++)
    for (int x = 0; x < 100; x++) wf(fp, MRIgetVoxVal(mri_k1_k2, x, y, 0, 0));
  fclose(fp);
  (void)mri_wm;
  return 0;
}
