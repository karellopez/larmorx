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
//   fsfixtopo search <dump> <sdir> <subject> <hemi>  (relay 75: the same head, then every defect
//                                                     retessellated in turn by FreeSurfer's own
//                                                     mrisTessellateDefect, as MRIScorrectTopology's
//                                                     loop does (8433-8755); FIXTOPO_VERBOSE sets
//                                                     parms.verbose)

#include "mrisurf_defect.cpp"
#include "mrisurf_project.h"

#include <vector>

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


// part 3a: mrisTessellateDefect_wkr's edge table (mrisurf_defect.cpp 11218-11545, unchanged but for
// the diagnostic branches), returned instead of searched
static EDGE *probe_edge_table(MRIS *mris, MRIS *mris_corrected, DEFECT *defect, int *vertex_trans, MRI *mri,
                              int *pnedges, int *pnpairs, int *pndiscarded, ES **pes, int *pnes)
{
  static int vlist[MAX_DEFECT_VERTICES];
  int i, j, n, nvertices, nedges, ndiscarded, nes;
  VERTEX *v, *v2;
  EDGE *et;
  double x, y, z, xv, yv, zv, val, total, dx, dy, dz, d, wval, gval, Ix, Iy, Iz;
  float norm1[3], norm2[3], nx, ny, nz;
  ES *es;
  for (nes = nvertices = i = 0; i < defect->nvertices; i++)
    if (defect->status[i] == KEEP_VERTEX) vlist[nvertices++] = defect->vertices[i];
  for (i = 0; i < defect->nborder; i++) vlist[nvertices++] = defect->border[i];
  *pnedges = *pnpairs = *pndiscarded = *pnes = 0;
  *pes = NULL;
  if (nvertices == 0) return NULL;
  nedges = (nvertices * (nvertices - 1)) / 2;
  et = (EDGE *)calloc(nedges, sizeof(EDGE));
  n = 0;
  for (i = 0; i < nvertices; i++) {
    v = &mris->vertices[vlist[i]];
    for (j = i + 1; j < nvertices; j++, n++) {
      mrisComputeOrigNormal(mris, vlist[i], norm1);
      mrisComputeOrigNormal(mris, vlist[j], norm2);
      nx = (norm1[0] + norm2[0]) / 2;
      ny = (norm1[1] + norm2[1]) / 2;
      nz = (norm1[2] + norm2[2]) / 2;
      total = sqrt(nx * nx + ny * ny + nz * nz);
      if (FZERO(total)) total = 1;
      nx /= total;
      ny /= total;
      nz /= total;
      v2 = &mris->vertices[vlist[j]];
      x = (v->origx + v2->origx) / 2;
      y = (v->origy + v2->origy) / 2;
      z = (v->origz + v2->origz) / 2;
      mriSurfaceRASToVoxel(x, y, z, &xv, &yv, &zv);
      MRIsampleVolumeGradient(mri, xv, yv, zv, &Ix, &Iy, &Iz);
      et[n].vno1 = vertex_trans[vlist[i]];
      et[n].vno2 = vertex_trans[vlist[j]];
      wval = (v->val2 + v2->val2) / 2;
      gval = (v->val2bak + v2->val2bak) / 2;
      x = v->origx;
      y = v->origy;
      z = v->origz;
      mriSurfaceRASToVoxel(x + .5 * nx, y + .5 * ny, z + .5 * nz, &xv, &yv, &zv);
      MRIsampleVolume(mri, xv, yv, zv, &val);
      total = fabs(val - gval);
      mriSurfaceRASToVoxel(x - .5 * nx, y - .5 * ny, z - .5 * nz, &xv, &yv, &zv);
      MRIsampleVolume(mri, xv, yv, zv, &val);
      total += fabs(val - wval);
      x = v2->origx;
      y = v2->origy;
      z = v2->origz;
      mriSurfaceRASToVoxel(x + .5 * nx, y + .5 * ny, z + .5 * nz, &xv, &yv, &zv);
      MRIsampleVolume(mri, xv, yv, zv, &val);
      total += fabs(val - gval);
      mriSurfaceRASToVoxel(x - .5 * nx, y - .5 * ny, z - .5 * nz, &xv, &yv, &zv);
      MRIsampleVolume(mri, xv, yv, zv, &val);
      total += fabs(val - wval);
      dx = v2->origx - v->origx;
      dy = v2->origy - v->origy;
      dz = v2->origz - v->origz;
      for (d = .1; d <= .9; d += .1) {
        x = v->origx + d * dx;
        y = v->origy + d * dy;
        z = v->origz + d * dz;
        mriSurfaceRASToVoxel(x + .5 * nx, y + .5 * ny, z + .5 * nz, &xv, &yv, &zv);
        MRIsampleVolume(mri, xv, yv, zv, &val);
        total += fabs(val - gval);
        mriSurfaceRASToVoxel(x - .5 * nx, y - .5 * ny, z - .5 * nz, &xv, &yv, &zv);
        MRIsampleVolume(mri, xv, yv, zv, &val);
        total += fabs(val - wval);
      }
      et[n].len = total / (4.0 + 18.0);
      if (edgeExists(mris_corrected, et[n].vno1, et[n].vno2)) et[n].used = USED_IN_TESSELLATION;
      if (!edgeExists(mris, vlist[i], vlist[j]))
        et[n].len += 100;
      else {
        if (et[n].used == USED_IN_TESSELLATION) continue;
        et[n].used = USED_IN_ORIGINAL_TESSELLATION;
        nes++;
      }
    }
  }
  for (ndiscarded = i = 0; i < nedges; i++) {
    if (et[i].used != USED_IN_TESSELLATION) continue;
    for (j = i + 1; j < nedges; j++) {
      if (et[j].used == USED_IN_TESSELLATION) continue;
      if (edgesIntersect(mris_corrected, &et[i], &et[j])) {
        ndiscarded++;
        if (j < nedges - 1) memmove(&et[j], &et[j + 1], (nedges - j - 1) * sizeof(EDGE));
        nedges--;
        j--;
      }
    }
  }
  qsort(et, nedges, sizeof(EDGE), compare_edge_length);
  es = (ES *)malloc((nes + 1) * sizeof(ES));
  for (nes = i = 0; i < nedges; i++)
    if (et[i].used == USED_IN_ORIGINAL_TESSELLATION) {
      es[nes].vno1 = et[i].vno1;
      es[nes].vno2 = et[i].vno2;
      es[nes].segment = -1;
      es[nes++].n = i;
    }
  *pnedges = nedges;
  *pnpairs = n;
  *pndiscarded = ndiscarded;
  *pes = es;
  *pnes = nes;
  return et;
}

static void rw(std::vector<int> &rec, float f)
{
  int w;
  memcpy(&w, &f, 4);
  rec.push_back(w);
}

// part 5 (relay 74): mrisDefectPatchFitness (mrisurf_defect.cpp 7414-7512), its calls unchanged, with
// records: as part 4's, after the faces are oriented, the patch (Euler number, counts, the surface's
// face count, edges, vertices with undefval, faces); before the state is put back, the fitness (two
// words), the terms (face_ll, vertex_ll, curv_ll, qcurv_ll, unmri_ll, fll, vll, cll, qcll), each patch
// vertex's original position, normal and principal curvatures, each defect vertex's curvbak and
// fx/fy/fz, and the RANDOM_PATCH's use counts and vertex fitnesses
static double probe_fitness(ComputeDefectContext *computeDefectContext, MRIS *mris, MRIS *mris_corrected, MRI *mri,
                            DEFECT_PATCH *dp, int *vertex_trans, DEFECT_VERTEX_STATE *dvs, RP *rp,
                            HISTOGRAM *h_k1, HISTOGRAM *h_k2, MRI *mri_k1_k2, HISTOGRAM *h_white,
                            HISTOGRAM *h_gray, HISTOGRAM *h_border, HISTOGRAM *h_grad, MRI *mri_gray_white,
                            HISTOGRAM *h_dot, TOPOLOGY_PARMS *parms, std::vector<int> &rec)
{
  int i, n, euler;
  VERTEX *v;
  DEFECT *defect = dp->defect;
  defect->vertex_trans = vertex_trans;
  dp->verbose_mode = parms->verbose;
  TPinit(&dp->tp);
  retessellateDefect(mris, mris_corrected, dvs, dp);
  detectDefectFaces(mris_corrected, dp);
  euler = computePatchEulerNumber(mris_corrected, dp);
  orientDefectFaces(mris_corrected, dp);
  rec.push_back(euler);
  rec.push_back(dp->tp.nedges);
  rec.push_back(dp->tp.nvertices);
  rec.push_back(dp->tp.ninside);
  rec.push_back(dp->tp.ndiscarded);
  rec.push_back(dp->tp.nfaces);
  rec.push_back(mris_corrected->nfaces);
  for (n = 0; n < dp->tp.nedges; n++) rec.push_back(dp->tp.edges[n]);
  for (n = 0; n < dp->tp.nvertices; n++) {
    rec.push_back(dp->tp.vertices[n]);
    rec.push_back(mris_corrected->vertices[dp->tp.vertices[n]].undefval);
  }
  for (n = 0; n < dp->tp.nfaces; n++)
    for (int c = 0; c < 3; c++) rec.push_back(mris_corrected->faces[dp->tp.faces[n]].v[c]);
  for (i = 0; i < defect->nvertices; i++) {
    if (defect->status[i] == DISCARD_VERTEX) continue;
    v = &mris_corrected->vertices[vertex_trans[defect->vertices[i]]];
    v->fx = v->origx;
    v->fy = v->origy;
    v->fz = v->origz;
  }
  defectMatch(mri, mris_corrected, dp, parms->smooth, parms->match);
  computeDisplacement(mris_corrected, dp);
  computeDefectFaceNormals(mris_corrected, dp, NULL);
  dp->fitness = mrisComputeDefectLogLikelihood(computeDefectContext, mris_corrected, mri, dp, h_k1, h_k2, mri_k1_k2,
                                               h_white, h_gray, h_border, h_grad, mri_gray_white, h_dot, parms);
  updateVertexStatistics(mris, mris_corrected, dvs, rp, dp, vertex_trans, dp->fitness);
  int w[2];
  memcpy(w, &dp->fitness, 8);
  rec.push_back(w[0]);
  rec.push_back(w[1]);
  TP *tp = &dp->tp;
  float terms[] = {tp->face_ll, tp->vertex_ll, tp->curv_ll, tp->qcurv_ll, tp->unmri_ll, tp->fll, tp->vll, tp->cll,
                   tp->qcll};
  for (unsigned k = 0; k < 9; k++) rw(rec, terms[k]);
  for (n = 0; n < tp->nvertices; n++) {
    v = &mris_corrected->vertices[tp->vertices[n]];
    float f[] = {v->origx, v->origy, v->origz, v->nx, v->ny, v->nz, v->k1, v->k2};
    for (unsigned k = 0; k < 8; k++) rw(rec, f[k]);
  }
  rec.push_back(defect->nvertices);
  for (i = 0; i < defect->nvertices; i++) {
    if (defect->status[i] == DISCARD_VERTEX) {
      for (int k = 0; k < 4; k++) rec.push_back(0);
      continue;
    }
    v = &mris_corrected->vertices[vertex_trans[defect->vertices[i]]];
    float f[] = {v->curvbak, v->fx, v->fy, v->fz};
    for (unsigned k = 0; k < 4; k++) rw(rec, f[k]);
  }
  for (i = 0; i < defect->nvertices; i++) rec.push_back(rp->nused[i]);
  for (i = 0; i < defect->nvertices; i++) rw(rec, rp->vertex_fitness[i]);
  mrisRestoreVertexState(mris_corrected, dvs);
  for (i = 0; i < dp->nedges; i++) {
    if (dp->etable->edges[i].used == USED_IN_NEW_TESSELLATION) dp->etable->edges[i].used = NOT_USED;
    if (dp->etable->edges[i].used == USED_IN_BOTH_TESSELLATION) dp->etable->edges[i].used = USED_IN_ORIGINAL_TESSELLATION;
  }
  TPfree(&dp->tp);
  return dp->fitness;
}

// part 6 (relay 75): MRIScorrectTopology's loop over the defects (8433-8755, the genetic search's
// path: no optimal mapping, every defect), each retessellated by FreeSurfer's own
// mrisTessellateDefect (its head, the genetic search, the patch kept), the Euler line printed as
// the loop prints it; after each defect a record (its fitness, intersections, vertex states, the
// Euler numbers, the corrected surface's new faces, its defect vertices' flags and positions, the
// run's counts of crossovers, mutations and eliminated vertices); at the end the whole corrected
// surface. The format of fs_fixtopo_state.rs's FIXTOPO_SEARCH mode.
static int probe_search(const char *dump, MRIS *mris, MRIS *mris_corrected, DEFECT_LIST *dl, int *vertex_trans,
                        MRI *mri, HISTOGRAM *h_k1, HISTOGRAM *h_k2, MRI *mri_k1_k2, HISTOGRAM *h_white,
                        HISTOGRAM *h_gray, HISTOGRAM *h_border, HISTOGRAM *h_grad, MRI *mri_gray_white,
                        HISTOGRAM *h_dot, TOPOLOGY_PARMS *parms)
{
  if (getenv("FIXTOPO_VERBOSE")) parms->verbose = atoi(getenv("FIXTOPO_VERBOSE"));
  FILE *fp = fopen(dump, "wb");
  if (!fp) return 4;
  fwrite("FIXTOPO7", 1, 8, fp);
  wi(fp, dl->ndefects);
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *defect = &dl->defects[i];
    mrisMarkAllDefects(mris, dl, 1);
    mrisComputeGrayWhiteBorderDistributions(mris, mri, defect, h_white, h_gray, h_border, h_grad);
    mrisMarkAllDefects(mris, dl, 0);
    int nf0 = mris_corrected->nfaces;
    mrisTessellateDefect(mris, mris_corrected, defect, vertex_trans, mri, h_k1, h_k2, mri_k1_k2, h_white, h_gray,
                         h_border, h_grad, mri_gray_white, h_dot, parms);
    int ne = 0, nv = 0, nf = mris_corrected->nfaces;
    for (int tt = 0; tt < mris_corrected->nvertices; tt++) {
      if (mris_corrected->vertices[tt].ripflag) continue;
      if (mris_corrected->vertices_topology[tt].vnum == 0) continue;
      ne += mris_corrected->vertices_topology[tt].vnum;
      nv++;
    }
    ne /= 2;
    int euler_nb = nv + nf - ne, theoric_euler = 3 + defect->defect_number - dl->ndefects;
    fprintf(stderr,
            "After retessellation of defect %d (v0=%d), euler #=%d (%d,%d,%d) : difference with theory (%d) = %d \n",
            i, defect->vertices[0], euler_nb, nv, ne, nf, theoric_euler, theoric_euler - euler_nb);
    wi(fp, 0x7A7A0000 | i);
    wi(fp, defect->defect_number);
    wf(fp, defect->fitness);
    wi(fp, defect->intersect);
    wi(fp, defect->nvertices);
    for (int n = 0; n < defect->nvertices; n++) wi(fp, defect->status[n]);
    wi(fp, euler_nb);
    wi(fp, nv);
    wi(fp, ne);
    wi(fp, nf);
    wi(fp, mris_corrected->nvertices);
    wi(fp, nf0);
    for (int f = nf0; f < nf; f++)
      for (int k = 0; k < 3; k++) wi(fp, mris_corrected->faces[f].v[k]);
    for (int n = 0; n < defect->nvertices; n++) {
      int vno = vertex_trans[defect->vertices[n]];
      wi(fp, vno);
      if (vno < 0) continue;
      VERTEX *v = &mris_corrected->vertices[vno];
      wi(fp, v->ripflag);
      wi(fp, v->marked);
      wi(fp, mris_corrected->vertices_topology[vno].vnum);
      wf(fp, v->origx);
      wf(fp, v->origy);
      wf(fp, v->origz);
      wf(fp, v->x);
      wf(fp, v->y);
      wf(fp, v->z);
    }
    wi(fp, (int)ncross);
    wi(fp, (int)nmut);
    wi(fp, (int)nkilled);
  }
  wi(fp, 0x7B7B7B7B);
  wi(fp, mris_corrected->nvertices);
  wi(fp, mris_corrected->nfaces);
  for (int vno = 0; vno < mris_corrected->nvertices; vno++) {
    VERTEX *v = &mris_corrected->vertices[vno];
    VERTEX_TOPOLOGY *vt = &mris_corrected->vertices_topology[vno];
    wi(fp, v->ripflag);
    wi(fp, v->marked);
    wi(fp, vt->vnum);
    for (int n = 0; n < vt->vnum; n++) wi(fp, vt->v[n]);
    wi(fp, vt->num);
    for (int n = 0; n < vt->num; n++) wi(fp, vt->f[n]);
    wf(fp, v->x);
    wf(fp, v->y);
    wf(fp, v->z);
    wf(fp, v->origx);
    wf(fp, v->origy);
    wf(fp, v->origz);
  }
  for (int f = 0; f < mris_corrected->nfaces; f++)
    for (int k = 0; k < 3; k++) wi(fp, mris_corrected->faces[f].v[k]);
  fclose(fp);
  return 0;
}

int main(int argc, char *argv[])
{
  if (argc != 6 || (strcmp(argv[1], "state") && strcmp(argv[1], "search"))) {
    fprintf(stderr, "usage: fsfixtopo state|search <dump> <sdir> <subject> <hemi>\n");
    return 2;
  }
  const int search = !strcmp(argv[1], "search");
  const char *sdir = argv[3], *sname = argv[4], *hemi = argv[5];
  char fname[STRLEN];
  ErrorInit(NULL, NULL, NULL);
  DiagInit(NULL, NULL, NULL);
  setRandomSeed(1234L);  // the recorded call's -seed 1234 (its option parsing)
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

  // part 2 (mrisurf_defect.cpp 8155-8446, the genetic search's path; GREEDY's branches kept)
  TOPOLOGY_PARMS parms;
  memset(&parms, 0, sizeof(parms));
  parms.search_mode = GENETIC_SEARCH;
  // the rest of -ga's settings (mris_fix_topology.cpp 108-148, 538-553)
  parms.max_patches = 10;
  parms.max_unchanged = 10;
  parms.l_mri = parms.l_curv = parms.l_qcurv = 1;
  parms.l_unmri = 10;
  parms.volume_resolution = 2;
  parms.vertex_eliminate = 1;
  parms.initial_selection = 1;
  parms.niters = -1;
  parms.defect_number = -1;
  parms.correct_defect = -1;
  parms.smooth = 2;  // part 5 (relay 74): -ga's smoothing and matching of a patch
  parms.match = 1;
  int fno, kept_vertices, *face_trans, *vertex_trans;
  FACE *f, *fdst;
  MRISclearMarks(mris);
  kept_vertices = mris->nvertices;
  for (i = 0; i < dl->ndefects; i++) mrisMarkDefect(mris, &dl->defects[i], 1);
  face_trans = (int *)calloc(mris->nfaces, sizeof(int));
  vertex_trans = (int *)calloc(mris->nvertices, sizeof(int));
  memset(vertex_trans, -1, mris->nvertices * sizeof(int));
  memset(face_trans, -1, mris->nfaces * sizeof(int));
  MRIS *mris_corrected = MRISoverAlloc(mris->nvertices + 10, 2 * mris->nfaces, kept_vertices, 2 * mris->nfaces);
  mris_corrected->useRealRAS = mris->useRealRAS;
  mris_corrected->hemisphere = mris->hemisphere;
  mris_corrected->vg = mris->vg;
  mris_corrected->type = MRIS_TRIANGULAR_SURFACE;
  mris_corrected->status = mris->status;
  mris_corrected->origxyz_status = mris->origxyz_status;
  MRISrestoreVertexPositions(mris, TMP_VERTICES);
  MRIScomputeMetricProperties(mris);
  int newNVertices = 0;
  for (vno = 0; vno < mris->nvertices; vno++) {
    VERTEX_TOPOLOGY const *const vt = &mris->vertices_topology[vno];
    VERTEX const *const v = &mris->vertices[vno];
    if (v->marked) continue;
    VERTEX_TOPOLOGY *const vdstt = &mris_corrected->vertices_topology[newNVertices];
    VERTEX *const vdst = &mris_corrected->vertices[newNVertices];
    vdst->x = v->x; vdst->y = v->y; vdst->z = v->z;
    MRISsetOriginalXYZ(mris_corrected, newNVertices, v->origx, v->origy, v->origz);
    vdst->tx = v->tx; vdst->ty = v->ty; vdst->tz = v->tz;
    vdst->nx = v->nx; vdst->ny = v->ny; vdst->nz = v->nz;
    vdst->cx = v->cx; vdst->cy = v->cy; vdst->cz = v->cz;
    vdstt->num = vt->num;
    vdst->val = v->val; vdst->val2 = v->val2; vdst->valbak = v->valbak; vdst->val2bak = v->val2bak;
    vdst->imag_val = v->imag_val; vdst->curv = v->curv; vdst->curvbak = v->curvbak; vdst->stat = v->stat;
    vdst->mean = v->mean; vdst->mean_imag = v->mean_imag; vdst->std_error = v->std_error;
    vdst->H = v->H; vdst->K = v->K; vdst->k1 = v->k1; vdst->k2 = v->k2;
    vdst->border = 0;
    vertex_trans[vno] = newNVertices++;
  }
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    for (n = 0; n < defect->nvertices; n++) {
      if (parms.search_mode != GREEDY_SEARCH || defect->status[n] == KEEP_VERTEX) {
        vno = defect->vertices[n];
        VERTEX const *const v = &mris->vertices[vno];
        int const vno_dst = newNVertices++;
        MRISgrowNVertices(mris_corrected, newNVertices);
        VERTEX_TOPOLOGY *const vdstt = &mris_corrected->vertices_topology[vno_dst];
        VERTEX *const vdst = &mris_corrected->vertices[vno_dst];
        vdst->x = v->x; vdst->y = v->y; vdst->z = v->z;
        MRISsetOriginalXYZ(mris_corrected, vno_dst, v->origx, v->origy, v->origz);
        vdst->tx = v->tx; vdst->ty = v->ty; vdst->tz = v->tz;
        vdst->cx = v->cx; vdst->cy = v->cy; vdst->cz = v->cz;
        vdst->nx = v->nx; vdst->ny = v->ny; vdst->nz = v->nz;
        vdst->val = v->val; vdst->val2 = v->val2; vdst->valbak = v->valbak; vdst->val2bak = v->val2bak;
        vdst->imag_val = v->imag_val; vdst->curv = v->curv; vdst->curvbak = v->curvbak; vdst->stat = v->stat;
        vdst->mean = v->mean; vdst->mean_imag = v->mean_imag; vdst->std_error = v->std_error;
        vdst->H = v->H; vdst->K = v->K; vdst->k1 = v->k1; vdst->k2 = v->k2;
        vdstt->num = 0;
        clearVnum(mris_corrected, vno_dst);
        if (parms.search_mode != GREEDY_SEARCH && defect->status[n] == DISCARD_VERTEX) vdst->ripflag = 1;
        vertex_trans[vno] = vno_dst;
      }
    }
  }
  int newNfaces;
  for (newNfaces = fno = 0; fno < mris->nfaces; fno++) {
    f = &mris->faces[fno];
    if (triangleMarked(mris, fno)) continue;
    fdst = &mris_corrected->faces[newNfaces];
    for (n = 0; n < VERTICES_PER_FACE; n++) fdst->v[n] = vertex_trans[f->v[n]];
    face_trans[fno] = newNfaces++;
  }
  MRISgrowNFaces(mris_corrected, newNfaces);
  for (vno = 0; vno < mris->nvertices; vno++) {
    VERTEX_TOPOLOGY const *const vt = &mris->vertices_topology[vno];
    VERTEX const *const v = &mris->vertices[vno];
    if (v->marked) continue;
    if (vertex_trans[vno] < 0 || vertex_trans[vno] >= mris_corrected->nvertices) continue;
    int const vno_dst = vertex_trans[vno];
    VERTEX_TOPOLOGY *const vdstt = &mris_corrected->vertices_topology[vno_dst];
    for (vdstt->num = n = 0; n < vt->num; n++)
      if (triangleMarked(mris, vt->f[n]) == 0) vdstt->num++;
    vdstt->f = (int *)calloc(vdstt->num, sizeof(int));
    vdstt->n = (uchar *)calloc(vdstt->num, sizeof(uchar));
    for (i = n = 0; n < vt->num; n++) {
      if (triangleMarked(mris, vt->f[n])) continue;
      vdstt->n[i] = vt->n[n];
      vdstt->f[i] = face_trans[vt->f[n]];
      i++;
    }
    clearVnum(mris_corrected, vno_dst);
    for (n = 0; n < vt->vnum; n++)
      if (mris->vertices[vt->v[n]].marked == 0) addVnum(mris_corrected, vno_dst, 1);
    vdstt->v = (int *)calloc(vdstt->vnum, sizeof(int));
    for (i = n = 0; n < vt->vnum; n++)
      if (mris->vertices[vt->v[n]].marked == 0) vdstt->v[i++] = vertex_trans[vt->v[n]];
    vdstt->nsizeMax = 1;
    MRIS_setNsizeCur(mris_corrected, vno_dst, 1);
  }
  MRISclearMarks(mris);
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  MRIScomputeMetricProperties(mris);
  MRISsmoothSurfaceNormals(mris, 10);
  HISTOGRAM *h_gray = HISTOalloc(256), *h_white = HISTOalloc(256), *h_border = HISTOalloc(256),
            *h_grad = HISTOalloc(256);
  MRI *mri_gray_white = MRIalloc(256, 256, 1, MRI_FLOAT);
  mrisMarkAllDefects(mris, dl, 1);
  mrisComputeJointGrayWhiteBorderDistributions(mris, mri, mri_gray_white, mri_wm);
  // mrisComputeSurfaceStatistics (15370-15426), its patch kept for the dump
  TP tp;
  TPinit(&tp);
  {
    int nvertices, nfaces;
    MRISsaveVertexPositions(mris, TMP_VERTICES);
    MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
    MRIScomputeMetricProperties(mris);
    MRIScomputeSecondFundamentalForm(mris);
    tp.vertices = (int *)malloc(mris->nvertices * sizeof(int));
    for (nvertices = n = 0; n < mris->nvertices; n++) {
      if (mris->vertices[n].marked) continue;
      tp.vertices[nvertices++] = n;
    }
    tp.nvertices = nvertices;
    tp.faces = (int *)malloc(mris->nfaces * sizeof(int));
    for (nfaces = n = 0; n < mris->nfaces; n++) {
      if (triangleMarked(mris, n)) continue;
      tp.faces[nfaces++] = n;
    }
    tp.nfaces = nfaces;
    mrisComputeDefectCurvatureLogLikelihood(mris, &tp, h_k1, h_k2, mri_k1_k2);
    mrisComputeDefectNormalDotLogLikelihood(mris, &tp, h_dot);
    mrisDefectFaceMRILogLikelihood(mris, mri, &tp, NULL, NULL, NULL, mri_gray_white);
    mrisDefectVertexMRILogLikelihood(mris, mri, &tp, NULL, NULL, NULL, mri_gray_white);
    MRISrestoreVertexPositions(mris, CANONICAL_VERTICES);
    MRISrestoreVertexPositions(mris, TMP_VERTICES);
    MRIScomputeMetricProperties(mris);
  }
  mrisMarkAllDefects(mris, dl, 0);
  if (search) return probe_search(argv[2], mris, mris_corrected, dl, vertex_trans, mri, h_k1, h_k2, mri_k1_k2,
                                  h_white, h_gray, h_border, h_grad, mri_gray_white, h_dot, &parms);
  // the per-defect distributions, every defect in turn (no retessellation between them here)
  HISTOGRAM **hd = (HISTOGRAM **)calloc(4 * (dl->ndefects + 1), sizeof(HISTOGRAM *));
  struct Tab {
    EDGE *et;
    ES *es;
    int nedges, npairs, ndiscarded, nes;
    // part 3b/3c: the genetic search's limits, volumes, recorded state, clusters and first orders
    int max_patches, max_unchanged, max_edges;
    MRI *md, *mw, *mg;
    DVS *dvs;
    ES *es2;
    SEGMENTATION *seg;
    int **orders;
    int **patches;  // part 4: each first patch's retessellation, as a record
    int nfaces_after;
    MRI *ms;  // part 5: the signed distance volume after the last first patch's fitness
  } *tabs = (struct Tab *)calloc(dl->ndefects + 1, sizeof(struct Tab));
  for (i = 0; i < dl->ndefects; i++) {
    mrisMarkAllDefects(mris, dl, 1);
    mrisComputeGrayWhiteBorderDistributions(mris, mri, &dl->defects[i], h_white, h_gray, h_border, h_grad);
    mrisMarkAllDefects(mris, dl, 0);
    hd[4 * i] = HISTOcopy(h_white, NULL);
    hd[4 * i + 1] = HISTOcopy(h_gray, NULL);
    hd[4 * i + 2] = HISTOcopy(h_border, NULL);
    hd[4 * i + 3] = HISTOcopy(h_grad, NULL);
    // part 3a: the head of mrisTessellateDefect (its message, the statistics, the edge table)
    defect = &dl->defects[i];
    fprintf(stderr, "CORRECTING DEFECT %d (vertices=%d, convex hull=%d, v0=%d)\n", defect->defect_number,
            defect->nvertices, defect->nchull, defect->vertices[0]);
    computeDefectStatistics(mri, mris, defect, h_white, h_gray, mri_gray_white, h_k1, h_k2, mri_k1_k2, 0);
    tabs[i].et = probe_edge_table(mris, mris_corrected, defect, vertex_trans, mri, &tabs[i].nedges,
                                  &tabs[i].npairs, &tabs[i].ndiscarded, &tabs[i].es, &tabs[i].nes);
    // parts 3b and 3c: mrisComputeOptimalRetessellation_wkr's head (12180-12384, no environment
    // switches set) and the first patches' orders (12387-12450, without their fitness)
    {
      struct Tab *t = &tabs[i];
      int nedges = t->nedges;
      t->max_patches = parms.max_patches;
      t->max_unchanged = parms.max_unchanged;
      t->max_edges = MAX_EDGES;
      if (nedges > 200000) {
        t->max_unchanged = MIN(t->max_unchanged, 1);
        t->max_patches = MAX(MIN(t->max_patches, 3), 1);
        t->max_edges = MIN(t->max_edges, 25);
      }
      else if (nedges > 100000) {
        t->max_unchanged = MIN(t->max_unchanged, 1);
        t->max_patches = MAX(MIN(t->max_patches, 10), 1);
        t->max_edges = MIN(t->max_edges, 100);
      }
      else if (nedges > 50000) {
        t->max_patches = MAX(t->max_patches / 2, 1);
        t->max_edges = t->max_edges / 5;
        t->max_unchanged = t->max_unchanged / 5;
      }
      EDGE_TABLE *etable = (EDGE_TABLE *)calloc(1, sizeof(EDGE_TABLE));
      etable->use_overlap = parms.edge_table;
      etable->nedges = nedges;
      etable->edges = (EDGE *)calloc(nedges + 1, sizeof(EDGE));
      memmove(etable->edges, t->et, nedges * sizeof(EDGE));
      t->md = mriDefectVolume(mris_corrected, etable, &parms);
      t->mw = MRIalloc(t->md->width, t->md->height, t->md->depth, MRI_FLOAT);
      t->mg = MRIalloc(t->md->width, t->md->height, t->md->depth, MRI_FLOAT);
      defectVolumeLikelihood(mri, t->md, t->mw, t->mg, h_white, h_gray, defect->white_mean, defect->gray_mean, 0,
                             0);
      t->dvs = mrisRecordVertexState(mris_corrected, defect, vertex_trans);
      t->es2 = (ES *)calloc(t->nes + 1, sizeof(ES));
      memmove(t->es2, t->es, t->nes * sizeof(ES));
      int nes2 = t->nes;
      t->seg = segmentIntersectingEdges(mris_corrected, defect, vertex_trans, t->es2, &nes2);
      t->orders = (int **)calloc(t->max_patches + 1, sizeof(int *));
      for (int p = 0; p < t->max_patches; p++) {
        DP dp;
        memset(&dp, 0, sizeof(dp));
        dp.nedges = nedges;
        dp.defect = defect;
        dp.etable = etable;
        dp.ordering = (int *)calloc(nedges + 1, sizeof(int));
        for (int j = 0; j < nedges; j++) dp.ordering[j] = j;
        generateOrdering(&dp, t->seg, p);
        t->orders[p] = dp.ordering;
      }
      // parts 4 and 5: each first patch's fitness as the genetic search computes it (12421-12468:
      // a patch of the first orders, mrisDefectPatchFitness), with the retessellation recorded as
      // the fitness begins and its terms recorded before the state is put back (probe_fitness),
      // one ComputeDefectContext per defect (12379-12383, 13500) and the search's RANDOM_PATCH
      // (12366-12371)
      ComputeDefectContext cdc;
      constructComputeDefectContext(&cdc);
      MRI *ms = t->md ? MRIalloc(t->md->width, t->md->height, t->md->depth, MRI_FLOAT) : NULL;
      t->ms = ms;
      RP rp;
      rp.best_ordering = (int *)malloc((nedges + 1) * sizeof(int));
      rp.status = (char *)malloc(defect->nvertices + 1);
      memmove(rp.status, defect->status, defect->nvertices * sizeof(char));
      rp.nused = (int *)calloc(defect->nvertices + 1, sizeof(int));
      rp.vertex_fitness = (float *)calloc(defect->nvertices + 1, sizeof(float));
      t->patches = (int **)calloc(t->max_patches + 1, sizeof(int *));
      for (int p = 0; p < t->max_patches; p++) {
        DP dp;
        memset(&dp, 0, sizeof(dp));
        dp.nedges = nedges;
        dp.defect = defect;
        dp.etable = etable;
        dp.ordering = t->orders[p];
        dp.retessellation_mode = USE_ALL_VERTICES;
        dp.mri_defect = t->md;
        dp.mri_defect_white = t->mw;
        dp.mri_defect_gray = t->mg;
        dp.mri_defect_sign = ms;
        dp.mri = mri;
        std::vector<int> rec;
        probe_fitness(&cdc, mris, mris_corrected, mri, &dp, vertex_trans, t->dvs, &rp, h_k1, h_k2, mri_k1_k2,
                      h_white, h_gray, h_border, h_grad, mri_gray_white, h_dot, &parms, rec);
        int *r = (int *)calloc(rec.size() + 1, sizeof(int));
        r[0] = (int)rec.size();
        memmove(r + 1, rec.data(), rec.size() * sizeof(int));
        t->patches[p] = r;
      }
      destructComputeDefectContext(&cdc);
      t->nfaces_after = mris_corrected->nfaces;
    }
  }

  // the dump (the format of fs_fixtopo_state.rs)
  FILE *fp = fopen(argv[2], "wb");
  if (!fp) return 4;
  fwrite("FIXTOPO6", 1, 8, fp);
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
  // part 2's dump
  wi(fp, mris_corrected->nvertices);
  wi(fp, mris_corrected->nfaces);
  for (vno = 0; vno < mris_corrected->nvertices; vno++) {
    VERTEX const *v = &mris_corrected->vertices[vno];
    VERTEX_TOPOLOGY const *vt = &mris_corrected->vertices_topology[vno];
    float fl[] = {v->x, v->y, v->z, v->origx, v->origy, v->origz, v->cx, v->cy, v->cz, v->tx, v->ty,
                  v->tz, v->nx, v->ny, v->nz, v->val, v->val2, v->val2bak, v->curv, v->k1, v->k2};
    for (unsigned k = 0; k < sizeof(fl) / sizeof(fl[0]); k++) wf(fp, fl[k]);
    wi(fp, v->ripflag);
    wi(fp, vt->num);
    wi(fp, vt->vnum);
    wi(fp, vt->vtotal);
    wi(fp, vt->nsizeMax);
    wi(fp, vt->nsizeCur);
    for (n = 0; n < vt->num; n++) wi(fp, vt->f[n]);
    for (n = 0; n < vt->num; n++) wi(fp, vt->n[n]);
    for (n = 0; n < vt->vnum; n++) wi(fp, vt->v[n]);
  }
  for (fno = 0; fno < mris_corrected->nfaces; fno++)
    for (n = 0; n < 3; n++) wi(fp, mris_corrected->faces[fno].v[n]);
  for (vno = 0; vno < mris->nvertices; vno++) wi(fp, vertex_trans[vno]);
  for (fno = 0; fno < mris->nfaces; fno++) wi(fp, face_trans[fno]);
  for (int y = 0; y < 256; y++)
    for (int x = 0; x < 256; x++) wf(fp, MRIgetVoxVal(mri_gray_white, x, y, 0, 0));
  wi(fp, tp.nvertices);
  wi(fp, tp.nfaces);
  {
    float fl[] = {tp.face_ll, tp.vertex_ll, tp.curv_ll, tp.qcurv_ll, tp.fll, tp.vll, tp.cll, tp.qcll};
    for (unsigned k = 0; k < 8; k++) wf(fp, fl[k]);
  }
  for (i = 0; i < 4 * dl->ndefects; i++) histo(fp, hd[i]);
  // part 3a's dump: per defect its statistics and edge table
  for (i = 0; i < dl->ndefects; i++) {
    defect = &dl->defects[i];
    float fl[] = {defect->white_mean, defect->gray_mean, defect->white_mean_ll, defect->gray_mean_ll,
                  defect->k1_mean, defect->k2_mean};
    for (unsigned k = 0; k < 6; k++) wf(fp, fl[k]);
    wi(fp, tabs[i].nedges);
    wi(fp, tabs[i].npairs);
    wi(fp, tabs[i].ndiscarded);
    for (n = 0; n < tabs[i].nedges; n++) {
      wi(fp, tabs[i].et[n].vno1);
      wi(fp, tabs[i].et[n].vno2);
      wf(fp, tabs[i].et[n].len);
      wi(fp, tabs[i].et[n].used);
    }
    wi(fp, tabs[i].nes);
    for (n = 0; n < tabs[i].nes; n++) {
      wi(fp, tabs[i].es[n].n);
      wi(fp, tabs[i].es[n].vno1);
      wi(fp, tabs[i].es[n].vno2);
      wi(fp, tabs[i].es[n].segment);
    }
  }
  for (vno = 0; vno < mris->nvertices; vno++) {
    VERTEX const *v = &mris->vertices[vno];
    float fl[] = {v->x, v->y, v->z, v->nx, v->ny, v->nz, v->k1, v->k2, v->area, v->val, v->val2, v->val2bak};
    for (unsigned k = 0; k < sizeof(fl) / sizeof(fl[0]); k++) wf(fp, fl[k]);
    wi(fp, v->marked);
  }
  // parts 3b and 3c's dump: per defect the search's limits, its volumes, the recorded vertex
  // states, the reordered original edges with their clusters, the clusters and the first orders
  for (i = 0; i < dl->ndefects; i++) {
    struct Tab *t = &tabs[i];
    wi(fp, t->max_patches);
    wi(fp, t->max_unchanged);
    wi(fp, t->max_edges);
    MRI *md = t->md;
    wi(fp, md->width);
    wi(fp, md->height);
    wi(fp, md->depth);
    float g[] = {md->xstart, md->ystart, md->zstart, md->xsize, md->ysize, md->zsize};
    for (unsigned k = 0; k < 6; k++) wf(fp, g[k]);
    for (int z = 0; z < md->depth; z++)
      for (int y = 0; y < md->height; y++)
        for (int x = 0; x < md->width; x++) wi(fp, MRIvox(md, x, y, z));
    for (int z = 0; z < md->depth; z++)
      for (int y = 0; y < md->height; y++)
        for (int x = 0; x < md->width; x++) wf(fp, MRIFvox(t->mw, x, y, z));
    for (int z = 0; z < md->depth; z++)
      for (int y = 0; y < md->height; y++)
        for (int x = 0; x < md->width; x++) wf(fp, MRIFvox(t->mg, x, y, z));
    DVS *dvs = t->dvs;
    wi(fp, dvs->nvertices);
    wi(fp, dvs->nfaces);
    for (n = 0; n < dvs->nvertices; n++) {
      VS const *vs = &dvs->vs[n];
      wi(fp, vs->vno);
      wi(fp, vs->vtotal);
      if (vs->vno < 0 || vs->vtotal < 0) continue;
      wi(fp, vs->nsizeMax);
      wi(fp, vs->nsizeCur);
      wi(fp, vs->vnum);
      wi(fp, vs->v2num);
      wi(fp, vs->v3num);
      wi(fp, vs->num);
      for (int k = 0; k < vs->num; k++) wi(fp, vs->f[k]);
      for (int k = 0; k < vs->num; k++) wi(fp, vs->n[k]);
      int vsize = vs->nsizeMax == 1 ? vs->vnum : vs->nsizeMax == 2 ? vs->v2num : vs->nsizeMax == 3 ? vs->v3num : 0;
      if (vs->vtotal > vsize) vsize = vs->vtotal;
      wi(fp, vs->v ? vsize : 0);
      for (int k = 0; vs->v && k < vsize; k++) wi(fp, vs->v[k]);
      float fl[] = {vs->origx, vs->origy, vs->origz, vs->nx, vs->ny, vs->nz};
      for (unsigned k = 0; k < 6; k++) wf(fp, fl[k]);
    }
    wi(fp, t->nes);
    for (n = 0; n < t->nes; n++) {
      wi(fp, t->es2[n].n);
      wi(fp, t->es2[n].vno1);
      wi(fp, t->es2[n].vno2);
      wi(fp, t->es2[n].segment);
    }
    if (t->seg) {
      wi(fp, t->seg->nsegments);
      wi(fp, t->seg->max_segments);
      for (n = 0; n < t->seg->max_segments; n++) {
        wi(fp, t->seg->segments[n].nedges);
        for (int k = 0; k < t->seg->segments[n].nedges; k++) wi(fp, t->seg->segments[n].edges[k]);
      }
    }
    else {
      wi(fp, -1);
      wi(fp, 0);
    }
    for (int p = 0; p < t->max_patches; p++)
      for (n = 0; n < t->nedges; n++) wi(fp, t->orders[p][n]);
    for (int p = 0; p < t->max_patches; p++)
      for (n = 0; n <= t->patches[p][0]; n++) wi(fp, t->patches[p][n]);
    // part 5: the signed distance volume after the last first patch's fitness
    if (t->ms) {
      wi(fp, t->ms->width * t->ms->height * t->ms->depth);
      for (int z = 0; z < t->ms->depth; z++)
        for (int y = 0; y < t->ms->height; y++)
          for (int x = 0; x < t->ms->width; x++) wf(fp, MRIFvox(t->ms, x, y, z));
    }
    else
      wi(fp, 0);
    wi(fp, t->nfaces_after);
  }
  fclose(fp);
  (void)mri_wm;
  return 0;
}
