// SPDX-License-Identifier: Apache-2.0
// fs-register's probe (relay 78 of track C): FreeSurfer 8.2.0's own library (the unit oracle's
// build) called piece by piece as mris_register uses it, each result written as bytes for the port's
// example (larmorx-freesurfer-deform/examples/fs_register_pieces.rs) to be compared with.
// CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS (it names FreeSurfer's functions).
//
//   fsregister <dump> <sphere> <curvature file> <template> <frame> <min degrees> <max degrees> <angles>
//
// The sphere is read, every vertex of the list in <sphere>.rip (if there is one) ripped, put on the
// sphere of 100 mm; the curvature read and normalized; then: the surface's map; its blurs with
// sigma 4, 2, 2.05, 1, 0.5 and 0; the template's frames <frame> and <frame>+1 blurred with sigma 2; the map
// back on the surface; the correlation error (squares, magnitudes); the gradient of its term; the
// best rotation and its error.

#include <math.h>
#include <stdio.h>
#include <stdlib.h>

#include <vector>

#include "error.h"
#include "diag.h"
#include "mri.h"
#include "mrisurf.h"
#include "mrisurf_project.h"
#include "mrisurf_compute_dxyz.h"
#include "mrisurf_sseTerms.h"
#include "mrisp.h"
#include "MRISrigidBodyAlignGlobal.h"

const char *Progname = "fsregister";

static FILE *fp;

static void bytes(const char *name, const void *p, size_t n)
{
  char tag[32] = {0};
  snprintf(tag, sizeof(tag), "%s", name);
  long len = (long)n;
  fwrite(tag, 32, 1, fp);
  fwrite(&len, 8, 1, fp);
  fwrite(p, 1, n, fp);
}

static void frame(const char *name, MRI_SP *m, int f)
{
  bytes(name, IMAGEFseq_pix(m->Ip, 0, 0, f), (size_t)m->Ip->rows * m->Ip->cols * sizeof(float));
}

int main(int argc, char **argv)
{
  if (argc != 9) {
    fprintf(stderr, "usage: fsregister <dump> <sphere> <curv> <template> <frame> <min> <max> <angles>\n");
    return 2;
  }
  fp = fopen(argv[1], "wb");
  MRIS *mris = MRISread(argv[2]);
  if (!fp || !mris) return 1;
  char rip[2000];
  snprintf(rip, sizeof(rip), "%s.rip", argv[2]);
  if (FILE *rp = fopen(rip, "r")) {
    int vno;
    while (fscanf(rp, "%d", &vno) == 1) mris->vertices[vno].ripflag = 1;
    fclose(rp);
  }
  int const fno = atoi(argv[5]);
  float const min_degrees = atof(argv[6]), max_degrees = atof(argv[7]);
  MRISresetNeighborhoodSize(mris, 1);
  MRISprojectOntoSphere(mris, mris, DEFAULT_RADIUS);
  mris->status = MRIS_PARAMETERIZED_SPHERE;
  MRIScomputeMetricProperties(mris);
  if (MRISreadCurvatureFile(mris, argv[3]) != NO_ERROR) return 1;
  MRISnormalizeCurvature(mris, NORM_MEAN);
  MRI_SP *atlas = MRISPread(argv[4]);
  if (!atlas) return 1;

  MRI_SP *map = MRIStoParameterization(mris, NULL, 1, 0);
  frame("map", map, 0);
  std::vector<float> a;
  for (int v = 0; v < mris->nvertices; v++) {
    a.push_back(mris->vertices[v].phi);
    a.push_back(mris->vertices[v].theta);
  }
  bytes("angles", a.data(), a.size() * 4);
  // (2.05 after 2: a kernel of the same length, blurred with the weights of 2, FS-1582)
  float const sigmas[] = {4, 2, 2.05, 1, 0.5, 0};
  for (int i = 0; i < 6; i++) {
    MRI_SP *b = MRISPblur(map, NULL, sigmas[i], 0);
    char name[32];
    snprintf(name, sizeof(name), "blur%g", sigmas[i]);
    frame(name, b, 0);
    MRISPfree(&b);
  }
  INTEGRATION_PARMS parms;
  parms.mrisp_template = MRISPblur(atlas, NULL, 2, fno);
  MRISPblur(atlas, parms.mrisp_template, 2, fno + 1);
  frame("mean", parms.mrisp_template, fno);
  frame("variance", parms.mrisp_template, fno + 1);
  std::vector<float> curv;
  for (int v = 0; v < mris->nvertices; v++) curv.push_back(mris->vertices[v].curv);
  MRISfromParameterization(parms.mrisp_template, mris, fno);
  a.clear();
  for (int v = 0; v < mris->nvertices; v++) a.push_back(mris->vertices[v].curv);
  bytes("back", a.data(), a.size() * 4);
  for (int v = 0; v < mris->nvertices; v++) mris->vertices[v].curv = curv[v];

  parms.l_corr = 1.0f;
  parms.frame_no = fno;
  double e = mrisComputeCorrelationError(mris, &parms, 1);
  bytes("squares", &e, 8);
  parms.abs_norm = 1;
  e = mrisComputeCorrelationError(mris, &parms, 1);
  bytes("magnitudes", &e, 8);
  parms.abs_norm = 0;
  parms.l_corr = 0.05f;
  MRISclearGradient(mris);
  mrisComputeCorrelationTerm(mris, &parms);
  a.clear();
  for (int v = 0; v < mris->nvertices; v++) {
    a.push_back(mris->vertices[v].dx);
    a.push_back(mris->vertices[v].dy);
    a.push_back(mris->vertices[v].dz);
  }
  bytes("gradient", a.data(), a.size() * 4);
  parms.l_corr = 1.0f;
  parms.abs_norm = 1;
  double best[4];
  MRISrigidBodyAlignGlobal_findMinSSE(&best[0], &best[1], &best[2], &best[3], mris, &parms,
                                      RADIANS(min_degrees), RADIANS(max_degrees), 0.0, atoi(argv[8]));
  bytes("rotation", best, sizeof(best));
  fclose(fp);
  return 0;
}
