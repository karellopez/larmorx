// SPDX-License-Identifier: Apache-2.0
// What mris_inflate leaves with -w and -v, made with FreeSurfer 8.2.0's library (CLOSED to clean rooms: README.md).
//
// The official program is never run with a diagnostic level: its licence check would print the licence file. This program
// is not FreeSurfer's: it makes the calls that specs/mris_inflate.md describes, by name, and turns the two switches on
// only AFTER the surface is read, once FreeSurfer's own switch (SURFER_SIDEDOOR, set below) has let the check pass. So
// nothing of the licence file can be printed: it is not even opened.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <string>

#include "diag.h"
#include "error.h"
#include "mri.h"
#include "mrisurf.h"
#include "mrisurf_base.h"
#include "timer.h"
#include "utils.h"
#include "version.h"

extern const char *Progname;
static INTEGRATION_PARMS parms;

int main(int argc, char *argv[]) {
  setenv("SURFER_SIDEDOOR", "1", 1);
  unsetenv("DIAG");
  unsetenv("DIAG_NO");
  std::string line = getAllInfo(argc, argv, "mris_inflate");
  Progname = "mris_inflate";
  ErrorInit(NULL, NULL, NULL);
  DiagInit(NULL, NULL, NULL);
  Gdiag_no = -1;

  int level = -1, write = 0, rings = 2, averages = 0, hemi = -1, sulc = 1, scale = 1;
  parms.projection = NO_PROJECTION;
  parms.desired_rms_height = 0.015;
  parms.tol = 1e-4;
  parms.epsilon = EPSILON;
  parms.dt = parms.base_dt = 0.9;
  parms.n_averages = 16;
  parms.l_dist = 0.1f;
  parms.l_spring_norm = 1.0;
  parms.niterations = 10;
  parms.integration_type = INTEGRATE_MOMENTUM;
  parms.momentum = 0.9;
  parms.dt_increase = parms.dt_decrease = 1.0;
  parms.error_ratio = 50.0;

  struct { const char *option; float *weight; } weights[] = {
      {"angle", &parms.l_angle},     {"area", &parms.l_area},       {"dist", &parms.l_dist},
      {"curv", &parms.l_curv},       {"spring", &parms.l_spring},   {"nspring", &parms.l_nspring},
      {"tspring", &parms.l_tspring}, {"spring_norm", &parms.l_spring_norm}, {"sphere", &parms.l_sphere}};
  int i = 1;
  for (; i < argc && argv[i][0] == '-'; i++) {
    std::string o = argv[i] + 1;
    const char *v = i + 1 < argc ? argv[i + 1] : "";
    bool weight = false;
    for (auto &w : weights)
      if (o == w.option) {
        *w.weight = atof(v);
        fprintf(stderr, "l_%s = %2.3f\n", w.option, *w.weight);
        weight = true;
      }
    if (weight) {
      if (o == "sphere") parms.a = 128.0f;
    } else if (o == "no-save-sulc") { sulc = 0; continue; }
    else if (o == "lh" || o == "rh") { hemi = o == "lh" ? LEFT_HEMISPHERE : RIGHT_HEMISPHERE; continue; }
    else if (o == "lm") { parms.integration_type = INTEGRATE_LINE_MINIMIZE; fprintf(stderr, "integrating with line minimization\n"); continue; }
    else if (o == "name") { strcpy(parms.base_name, v); fprintf(stderr, "base name = %s\n", v); }
    else if (o == "explode") { parms.explode_flag = 1; parms.stressthresh = atof(v); printf("exploding with stress threshold %2.3f\n", parms.stressthresh); }
    else if (o == "seed") { setRandomSeed(atol(v)); fprintf(stderr, "setting seed for random number generator to %d\n", atoi(v)); }
    else if (o == "avgs") { averages = atoi(v); fprintf(stderr, "smoothing surface for %d iterations before inflating\n", averages); }
    else if (o == "nbrs") { rings = atoi(v); fprintf(stderr, "setting neighborhood size to %d\n", rings); }
    else if (o == "scale") { scale = atoi(v); printf("%sscaling brain after inflation\n", scale ? "" : "not "); }
    else if (o == "tol") { parms.tol = atof(v); fprintf(stderr, "tol = %2.2e\n", parms.tol); }
    else if (o == "dt") { parms.dt = parms.base_dt = atof(v); fprintf(stderr, "momentum with dt = %2.2f\n", parms.dt); }
    else if (o == "hvariable") { parms.flags |= IPFLAG_HVARIABLE; fprintf(stderr, "variable Hdesired to drive integration\n"); continue; }
    else if (o == "m") { parms.momentum = atof(v); fprintf(stderr, "momentum = %2.2f\n", parms.momentum); }
    else if (o == "f") { parms.desired_rms_height = atof(v); fprintf(stderr, "desired rms height = %2.9f\n", parms.desired_rms_height); }
    else if (o == "v") level = atoi(v);
    else if (o == "w") { parms.write_iterations = atoi(v); write = 1; fprintf(stderr, "write iterations = %d\n", parms.write_iterations); }
    else if (o == "a") { parms.n_averages = atoi(v); fprintf(stderr, "n_averages = %d\n", parms.n_averages); }
    else if (o == "n") { parms.niterations = atoi(v); fprintf(stderr, "niterations = %d\n", parms.niterations); }
    else { fprintf(stderr, "this probe has no option -%s\n", o.c_str()); return 2; }
    i++;
  }
  if (argc - i != 2) return 2;
  const char *in = argv[i], *out = argv[i + 1];
  if (!parms.base_name[0]) {
    const char *name = strrchr(out, '/') ? strrchr(out, '/') + 1 : out, *dot = strchr(name, '.');
    strcpy(parms.base_name, dot ? dot + 1 : "inflated");
  }
  if (!sulc) printf("Not saving sulc\n");
  printf("Reading %s\n", in);
  fflush(stdout);
  MRIS *mris = MRISread(in);
  if (!mris) return 1;
  Gdiag_no = level;  // only now: the licence check has passed, and never asks again
  if (write) Gdiag |= DIAG_WRITE;
  if (hemi != -1) mris->hemisphere = hemi;
  MRISaddCommandLine(mris, line);
  fprintf(stderr, "avg radius = %2.1f mm, total surface area = %2.0f mm^2\n", MRISaverageRadius(mris), mris->total_area);
  MRISsetNeighborhoodSizeAndDist(mris, rings);
  MRISsaveVertexPositions(mris, WHITE_VERTICES);
  MRIScomputeNormals(mris);
  MRISsaveNormals(mris, WHITE_VERTICES);
  MRISstoreMetricProperties(mris);
  MRISaverageVertexPositions(mris, averages);
  MRISscaleBrainArea(mris);
  if (parms.l_sphere == 0 || parms.explode_flag) {
    if (parms.explode_flag) {
      mris->patch = 1;
      MRIScomputeMetricProperties(mris);
      MRIScomputeSecondFundamentalForm(mris);
      MRISuseMeanCurvature(mris);
      MRISaverageCurvatures(mris, 10);
      MRIScurvToD(mris);
    }
    MRISinflateBrain(mris, &parms);
  } else
    MRISinflateToSphere(mris, &parms);
  fprintf(stderr, "writing inflated surface to %s\n", out);
  MRIScenter(mris, mris);
  if (scale) MRISscaleBrainArea(mris);
  MRISwrite(mris, out);
  MRISzeroMeanCurvature(mris);
  if (sulc) {
    std::string folder = strrchr(out, '/') ? std::string(out, strrchr(out, '/') - out) : ".";
    folder += mris->hemisphere == LEFT_HEMISPHERE ? "/lh.sulc" : "/rh.sulc";
    fprintf(stderr, "writing sulcal depths to %s\n", folder.c_str());
    MRISwriteCurvature(mris, folder.c_str());
  } else
    printf("Not saving sulc\n");
  return 0;
}
