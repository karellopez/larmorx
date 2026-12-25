// SPDX-License-Identifier: Apache-2.0
// What mris_sphere prints and leaves with -v, -w and -debug, and with -expand once its expansion is left out, made with
// FreeSurfer 8.2.0's library (CLOSED to clean rooms: README.md).
//
// The official program is never run with a diagnostic level: its licence check would print the licence file. This program
// is not FreeSurfer's: it makes the calls that specs/mris_sphere.md describes, by name, and turns the switches on only
// AFTER the surfaces are read, once FreeSurfer's own switch (SURFER_SIDEDOOR, set below) has let the check pass. So
// nothing of the licence file can be printed: it is not even opened.
#include <math.h>
#include <omp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <string>

#include "diag.h"
#include "error.h"
#include "mri.h"
#include "mrisurf.h"
#include "mrisurf_base.h"
#include "mrisurf_vals.h"
#include "mrisurf_project.h"
#include "timer.h"
#include "utils.h"
#include "version.h"

extern const char *Progname;
static INTEGRATION_PARMS parms;

int main(int argc, char *argv[]) {
  setenv("SURFER_SIDEDOOR", "1", 1);
  unsetenv("DIAG");
  unsetenv("DIAG_NO");
  std::string line = getAllInfo(argc, argv, "mris_sphere");
  Progname = "mris_sphere";
  ErrorInit(NULL, NULL, NULL);
  DiagInit(NULL, NULL, NULL);
  Gdiag_no = -1;

  int level = -1, write = 0, show = 0, rings = 2, smooth = 0, inflate = 0, quick = 0, passes = 1, remove = 1, isteps = 1000, iavgs = 0;
  float turn[3] = {0, 0, 0}, expand = 0, convex = 1, ispring_norm = 1, isphere = 0.025f, iarea = 0, inlarea = 0, ispring = 0, itspring = 0, idt = 0.9f, itol = 1;
  double radius = 100;
  const char *orig = "smoothwm";
  parms.dt = .05;
  parms.projection = PROJECT_ELLIPSOID;
  parms.tol = .5;
  parms.n_averages = 1024;
  parms.min_averages = 0;
  parms.l_dist = parms.l_area = 1.0;
  parms.niterations = 25;
  parms.write_iterations = 1000;
  parms.a = parms.b = parms.c = 0.0f;
  parms.dt_increase = 1.01;
  parms.dt_decrease = 0.99;
  parms.error_ratio = 1.03;
  parms.integration_type = INTEGRATE_LINE_MINIMIZE;
  parms.momentum = 0.9;
  parms.desired_rms_height = -1.0;
  parms.nbhd_size = 7;
  parms.max_nbrs = 8;
  parms.scale = 1;

  struct { const char *option, *says; float *weight; } weights[] = {
      {"dist", "l_dist = %2.3f\n", &parms.l_dist},        {"curv", "using l_curv = %2.3f\n", &parms.l_curv},
      {"area", "using l_area = %2.3f\n", &parms.l_area},  {"spring", "using l_spring = %2.3f\n", &parms.l_spring},
      {"tspring", "using l_tspring = %2.3f\n", &parms.l_tspring}, {"angle", "using l_angle = %2.3f\n", &parms.l_angle},
      {"NLAREA", "nlarea = %2.3f\n", &parms.l_nlarea},    {"PAREA", "parea = %2.3f\n", &parms.l_parea},
      {"NLDIST", "nldist = %2.3f\n", &parms.l_nldist},    {"expand", "using l_expand = %2.3f\n", &expand},
      {"convex", "using l_convex = %2.3f\n", &convex},    {"spring_norm", "using l_spring_norm = %2.3f\n", &ispring_norm},
      {"sphere", "using l_sphere = %2.3f\n", &isphere},   {"itspring", "using inflation l_tspring = %2.3f\n", &itspring},
      {"iarea", "inflation l_area = %2.3f\n", &iarea},    {"inlarea", "inflation l_nlarea = %2.3f\n", &inlarea},
      {"ispring", "inflation l_spring = %2.3f\n", &ispring}, {"idt", "inflation dt = %f\n", &idt}, {"itol", "inflation tol = %2.3f\n", &itol}};
  int i = 1;
  for (; i < argc && argv[i][0] == '-'; i++) {
    std::string o = argv[i] + 1;
    const char *v = i + 1 < argc ? argv[i + 1] : "";
    bool weight = false;
    for (auto &w : weights)
      if (o == w.option) {
        *w.weight = atof(v);
        fprintf(stderr, w.says, *w.weight);
        weight = true;
      }
    if (weight) {
    } else if (o == "q") {
      remove = 0; quick = inflate = 1; isteps = 300; passes = 3; rings = 1;
      parms.l_spring = parms.l_dist = parms.l_parea = parms.l_area = 0.0;
      parms.l_nlarea = 1.0; parms.tol = 1e-1; parms.n_averages = 32;
      fprintf(stderr, "doing quick spherical unfolding.\n");
      continue;
    } else if (o == "i") { inflate = 1; fprintf(stderr, "inflating brain...\n"); continue; }
    else if (o == "lm") { parms.integration_type = INTEGRATE_LM_SEARCH; fprintf(stderr, "integrating using binary search line minimization\n"); continue; }
    else if (o == "adaptive") { parms.integration_type = INTEGRATE_ADAPTIVE; fprintf(stderr, "using adaptive time step integration\n"); continue; }
    else if (o == "debug") { show = 1; fprintf(stderr, "enabling DIAG_SHOW for debug\n"); continue; }
    else if (o == "rotate" && i + 3 < argc) {
      for (int k = 0; k < 3; k++) turn[k] = atof(argv[i + 1 + k]);
      fprintf(stderr, "rotating brain by (%2.1f, %2.1f, %2.1f)\n", turn[0], turn[1], turn[2]);
      i += 3;
      continue;
    } else if (o == "vnum" && i + 2 < argc) {
      parms.nbhd_size = atof(v); parms.max_nbrs = atof(argv[i + 2]);
      fprintf(stderr, "nbr size = %d, max neighbors = %d\n", parms.nbhd_size, parms.max_nbrs);
      i += 2;
      continue;
    } else if (o == "seed") { setRandomSeed(atol(v)); fprintf(stderr, "setting seed for random number genererator to %d\n", atoi(v)); }
    else if (o == "in") { isteps = atoi(v); fprintf(stderr, "inflation iterations = %d\n", isteps); }
    else if (o == "iavgs") { iavgs = atoi(v); fprintf(stderr, "inflation averages = %d\n", iavgs); }
    else if (o == "avgs") { smooth = atoi(v); fprintf(stderr, "smoothing original positions %d times before computing metrics\n", smooth); }
    else if (o == "remove_negative") { remove = atoi(v); fprintf(stderr, "%sremoving negative triangles with iterative smoothing\n", remove ? "" : "not "); }
    else if (o == "nbrs") { rings = atoi(v); fprintf(stderr, "using neighborhood size=%d\n", rings); }
    else if (o == "dt") { parms.dt = atof(v); fprintf(stderr, "momentum with dt = %2.2f\n", parms.dt); }
    else if (o == "tol") { float f = 0; sscanf(v, "%e", &f); parms.tol = f; fprintf(stderr, "using tol = %2.2e\n", (float)parms.tol); }
    else if (o == "name") { strcpy(parms.base_name, v); fprintf(stderr, "using base name = %s\n", v); }
    else if (o == "m") { parms.integration_type = INTEGRATE_MOMENTUM; parms.momentum = atof(v); fprintf(stderr, "momentum = %2.2f\n", (float)parms.momentum); }
    else if (o == "o") { orig = v; fprintf(stderr, "using %s as original surface...\n", v); }
    else if (o == "p") { passes = atoi(v); fprintf(stderr, "limitting unfolding to %d passes\n", passes); }
    else if (o == "a") { parms.n_averages = atoi(v); fprintf(stderr, "using n_averages = %d\n", parms.n_averages); }
    else if (o == "n") { parms.niterations = atoi(v); fprintf(stderr, "using niterations = %d\n", parms.niterations); }
    else if (o == "v") level = atoi(v);
    else if (o == "w") { write = 1; parms.write_iterations = atoi(v); fprintf(stderr, "using write iterations = %d\n", parms.write_iterations); }
    else { fprintf(stderr, "this program has no option -%s\n", o.c_str()); return 2; }
    i++;
  }
  if (argc - i != 2) return 2;
  const char *in = argv[i], *out = argv[i + 1];
  parms.base_dt = parms.dt;
  if (!parms.base_name[0]) {
    const char *name = strrchr(out, '/') ? strrchr(out, '/') + 1 : out, *dot = strchr(name, '.');
    strcpy(parms.base_name, dot ? dot + 1 : "sphere");
  }
  printf("version: %s\navailable threads: %d\n", getVersion().c_str(), omp_get_max_threads());
  fflush(stdout);
  MRIS *mris = MRISread(in);
  if (!mris) return 1;
  MRISaddCommandLine(mris, line);
  if (!quick) {
    fprintf(stderr, "reading original vertex positions...\n");
    if (MRISreadOriginalProperties(mris, orig)) return 1;
  }
  Gdiag_no = level;  // only now: the licence check has passed, and never asks again
  if (show) Gdiag = DIAG_SHOW;
  if (write) Gdiag |= DIAG_WRITE;
  if (smooth > 0) {
    fprintf(stderr, "smoothing...\n");
    MRISsaveVertexPositions(mris, TMP_VERTICES);
    MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
    MRISaverageVertexPositions(mris, smooth);
    MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
    MRISrestoreVertexPositions(mris, TMP_VERTICES);
  }
  if (!FZERO(turn[0]) || !FZERO(turn[1]) || !FZERO(turn[2])) {
    fprintf(stderr, "rotating...\n");
    MRISrotate(mris, mris, RADIANS(turn[0]), RADIANS(turn[1]), RADIANS(turn[2]));
    MRISwrite(mris, "rot");
  }
  float extent = MAX(abs(mris->xhi - mris->xlo), abs(mris->yhi - mris->ylo));
  extent = MAX(extent, abs(mris->zhi - mris->zlo));
  if (extent > .75 * DEFAULT_RADIUS) {
    float ratio = .75 * DEFAULT_RADIUS / extent;
    printf("scaling brain by %2.3f...\n", ratio);
    MRISscaleBrain(mris, mris, ratio);
  }
  if (inflate) {
    fprintf(stderr, "inflating...\n");
    INTEGRATION_PARMS p;
    MRIScenter(mris, mris);
    strcpy(p.base_name, parms.base_name);
    p.write_iterations = parms.write_iterations;
    p.niterations = isteps;
    p.l_spring_norm = ispring_norm;
    p.l_spring = ispring;
    p.l_nlarea = inlarea;
    p.l_area = iarea;
    p.n_averages = iavgs;
    p.l_expand = expand;
    p.l_tspring = itspring;
    p.l_sphere = isphere;
    p.l_convex = convex;
    p.a = 2 * DEFAULT_RADIUS;
    p.tol = itol;
    p.integration_type = INTEGRATE_MOMENTUM;
    p.momentum = 0.9;
    p.dt = idt;
    MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
    if (expand > 0) {
      // the expansion as the default has it (FS-1536): its lines and what it leaves, no step (FreeSurfer's own crashes or never ends)
      printf("MRISexpandSurface, use_thick 0, mri_dtrans 0\n");
      MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
      mrisClearMomentum(mris);
      double const d = radius / 2;
      if (write && p.write_iterations > 0) mrisWriteSnapshot(mris, &p, 0);
      printf("nrounds = %d\n", iavgs > 0 ? (int)(log2(iavgs) + 2) : (int)-2147483648LL);
      if (level >= 0) {
        VERTEX const *v = &mris->vertices[level];
        printf("v %d: moving outwards %2.2fmm\n", level, d);
        printf("v%d, target - %2.1f %2.1f %2.1f\n", level, (float)(v->origx + v->nx * (float)d), (float)(v->origy + v->ny * (float)d), (float)(v->origz + v->nz * (float)d));
      }
      if (write) {
        for (int k = 0; k < mris->nvertices; k++) {
          VERTEX *v = &mris->vertices[k];
          v->targx = v->origx + v->nx * (float)d;
          v->targy = v->origy + v->ny * (float)d;
          v->targz = v->origz + v->nz * (float)d;
          v->d = sqrt(SQR(v->x - v->targx) + SQR(v->y - v->targy) + SQR(v->z - v->targz));
        }
        std::string const a = std::string(p.base_name) + ".target_dist.0.mgz", b = std::string(p.base_name) + ".targets.0";
        printf("writing target surface distances to %s\n", a.c_str());
        MRISwriteD(mris, a.c_str());
        printf("writing target surface to %s\n", b.c_str());
        MRISsaveVertexPositions(mris, TMP_VERTICES);
        MRISrestoreVertexPositions(mris, TARGET_VERTICES);
        MRISwrite(mris, b.c_str());
        MRISrestoreVertexPositions(mris, TMP_VERTICES);
      }
      for (int a = iavgs;; a /= 2) {
        p.l_spring = iavgs > 0 ? 0 : ispring;
        printf("***************** integrating with averages = %d, niter = 0, l_spring = %2.3f ***********************\n", a, p.l_spring);
        if (a == 0) break;
      }
      printf("\n");
    }
    MRIScenter(mris, mris);
    mris->x0 = mris->xctr;
    mris->y0 = mris->yctr;
    mris->z0 = mris->zctr;
    MRISinflateToSphere(mris, &p);
    if (p.l_expand > 0) {
      p.l_expand = 0;
      p.niterations += (isteps * .1);
      MRISinflateToSphere(mris, &p);
    }
    MRISscaleBrain(mris, mris, radius / (2 * DEFAULT_RADIUS));
    parms.start_t = p.start_t;
    MRISresetNeighborhoodSize(mris, rings);
  }
  fprintf(stderr, "projecting onto sphere...\n");
  MRISprojectOntoSphere(mris, mris, radius);
  fprintf(stderr, "surface projected - minimizing metric distortion...\n");
  MRISsetNeighborhoodSize(mris, rings);
  int const negative = MRIScountNegativeFaces(mris), allowed = nint(.8 * mris->nfaces);
  if (negative > allowed) {
    printf("!!!!!!!!!  everted surface detected (countNegativeFaces:%d > allowedNegativeFaces:%d) - correcting !!!!!!!!!!!!!!\n", negative, allowed);
    MRISevertSurface(mris);
  }
  if (quick) {
    MRISprintTessellationStats(mris, stderr);
    MRISquickSphere(mris, &parms, passes);
  } else
    MRISunfold(mris, &parms, passes);
  if (remove) {
    parms.niterations = 1000;
    MRISremoveOverlapWithSmoothing(mris, &parms);
  }
  fprintf(stderr, "writing spherical brain to %s\n", out);
  MRISwrite(mris, out);
  return 0;
}
