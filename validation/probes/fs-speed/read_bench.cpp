// SPDX-License-Identifier: Apache-2.0
// The surface read's stage bench (relay 65 of track D): where MRISread's time goes in FreeSurfer
// 8.2.0's official code, stage by stage, as the port's example fs_read_timing prints it (the same
// stages, the same FNV-1a digests). CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS: it names
// FreeSurfer's functions.
//
//     read_bench <surface> [rounds] [stages]          (threads: OMP_NUM_THREADS)
//
// prints the median seconds (a steady clock) over the rounds (default 5) of: the triangle file's
// read (mrisReadTriangleFile, through fs-surfio's io_statics.o), MRISreadOverAlloc(name, 1.0) whole,
// MRISread(name) whole; then on the read surface MRIScomputeMetricProperties,
// MRIScomputeNormals and mrisComputeVertexDistances once more each; the digest of the read
// surface and the digest after. Surfaces are freed (MRISfree) except the one kept, as the port's
// example drops them. stages: a comma-separated list of the stages to time after the read (mp,
// normals, dist, load: the metric properties' copy loaded; nbhd: MRISsetNeighborhoodSizeAndDist(3)
// and MRISresetNeighborhoodSize(1) on a surface read by MRISreadOverAlloc outside the clock, relay
// 66; sff: mris_smooth's calls on the read surface, relay 66: MRIScomputeSecondFundamentalForm at 2
// hops, MRISaverageCurvatures(10), MRISaverageVertexPositions(10); all by default; mem, only when
// named, relay 67: mris_smooth's sequence with the resident memory after each step; inflate, only
// when named, relay 69: mris_inflate's default call stage by stage; avg, only when named, relay
// 73: MRISaverageGradients with 16 and 1,024 passes), the first
// three then timed once (for a sampling profile of one stage), as fs_read_timing's. build_read_bench.sh builds it with the unit oracle's compiler, flags and
// libraries.
#include "mrisurf.h"
#include "mrisurf_MRIS_MP.h"

#include <algorithm>
#include <chrono>
#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

MRIS *fssurfio_read_triangle_file(const char *fname, double nVFMultiplier);
// relay 69 of track D: the inflation's calls (utils' own headers, not include/)
int mrisTearStressedRegions(MRIS *mris, INTEGRATION_PARMS *parms);
int mrisComputeDistanceTerm(MRIS *mris, INTEGRATION_PARMS *parms);
void mrisComputeNormalSpringTerm(MRIS *mris, double l_spring);
void mrisComputeTangentialSpringTerm(MRIS *mris, double l_spring);
int mrisComputeSpringTerm(MRIS *mris, double l_spring);
int mrisComputeNormalizedSpringTerm(MRIS *mris, double const l_spring);
double MRISmomentumTimeStep(MRIS *mris, float momentum, float dt, float tol, float n_averages);
int mrisTrackTotalDistanceNew(MRIS *mris);
int mrisComputeOriginalVertexDistances(MRIS *mris);
double MRIScomputeSSE(MRIS *mris, INTEGRATION_PARMS *parms);

static double now()
{
  return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();
}

static void fnv(uint64_t *h, const void *p, size_t n)
{
  const unsigned char *b = (const unsigned char *)p;
  for (size_t i = 0; i < n; i++) {
    *h ^= b[i];
    *h *= 0x100000001b3ull;
  }
}

// relay 69 of track D: the gradient, the step and the curvature too (the inflation's trace)
static uint64_t digest_grad(MRIS *m)
{
  uint64_t h = 0xcbf29ce484222325ull;
  for (int vno = 0; vno < m->nvertices; vno++) {
    VERTEX *v = &m->vertices[vno];
    float xs[10] = {v->x, v->y, v->z, v->dx, v->dy, v->dz, v->odx, v->ody, v->odz, v->curv};
    for (int k = 0; k < 10; k++) fnv(&h, &xs[k], 4);
  }
  return h;
}

static uint64_t digest(MRIS *m)
{
  uint64_t h = 0xcbf29ce484222325ull;
  for (int vno = 0; vno < m->nvertices; vno++) {
    VERTEX *v = &m->vertices[vno];
    float xs[8] = {v->x, v->y, v->z, v->nx, v->ny, v->nz, v->area, v->origarea};
    for (int k = 0; k < 8; k++) fnv(&h, &xs[k], 4);
    VERTEX_TOPOLOGY *t = &m->vertices_topology[vno];
    short ns[4] = {t->vnum, t->v2num, t->v3num, t->vtotal};
    for (int k = 0; k < 4; k++) fnv(&h, &ns[k], 2);
    // the port's digest walks the list it holds (vtotal entries after a read)
    if (t->v)
      for (int k = 0; k < t->vtotal; k++) fnv(&h, &t->v[k], 4);
    if (v->dist)
      for (int k = 0; k < t->vtotal; k++) fnv(&h, &v->dist[k], 4);
  }
  fnv(&h, &m->total_area, 4);
  return h;
}

// where the vertices' lists lie in memory: for the face list, the corner list, the neighbour list
// and the distances, the share of vertices whose list starts within 256 bytes after the previous
// vertex's (the lists laid out in vertex order), as fs_read_timing prints it
static void locality(MRIS *m)
{
  double r[4];
  for (int w = 0; w < 4; w++) {
    long c = 0;
    for (int k = 1; k < m->nvertices; k++) {
      uintptr_t a, b;
      VERTEX_TOPOLOGY *p = &m->vertices_topology[k - 1], *q = &m->vertices_topology[k];
      if (w == 0) { a = (uintptr_t)p->f; b = (uintptr_t)q->f; }
      else if (w == 1) { a = (uintptr_t)p->n; b = (uintptr_t)q->n; }
      else if (w == 2) { a = (uintptr_t)p->v; b = (uintptr_t)q->v; }
      else { a = (uintptr_t)m->vertices[k - 1].dist; b = (uintptr_t)m->vertices[k].dist; }
      if (a && b && b > a && b - a <= 256) c++;
    }
    r[w] = (double)c / (m->nvertices > 0 ? m->nvertices : 1);
  }
  long vtotal = 0;
  for (int k = 0; k < m->nvertices; k++) vtotal += m->vertices_topology[k].vtotal;
  printf("locality: f %.3f n %.3f v %.3f dist %.3f vtotal %ld nsize %d\n", r[0], r[1], r[2], r[3], vtotal,
         (int)m->nsize);
}

// relay 67 of track D: the process's resident memory now and at its peak, and its anonymous part
// (the heap and other memory not backed by a file: the program's data), in kB, from /proc
static void vm(const char *tag)
{
  long rss = 0, hwm = 0;
  if (FILE *f = fopen("/proc/self/status", "r")) {
    char line[256];
    while (fgets(line, sizeof line, f)) {
      if (!strncmp(line, "VmRSS:", 6)) rss = atol(line + 6);
      if (!strncmp(line, "VmHWM:", 6)) hwm = atol(line + 6);
    }
    fclose(f);
  }
  long anon = 0;
  if (FILE *f = fopen("/proc/self/smaps_rollup", "r")) {
    char line[256];
    while (fgets(line, sizeof line, f))
      if (!strncmp(line, "Anonymous:", 10)) anon = atol(line + 10);
    fclose(f);
  }
  printf("mem %-26s rss %8ld hwm %8ld anon %8ld kB\n", tag, rss, hwm, anon);
}

static double median(std::vector<double> t)
{
  std::sort(t.begin(), t.end());
  return t[t.size() / 2];
}

int main(int argc, char **argv)
{
  if (argc < 2 || argc > 4) {
    fprintf(stderr, "usage: read_bench <surface> [rounds] [stages]\n");
    return 2;
  }
  const char *name = argv[1];
  int rounds = argc > 2 ? atoi(argv[2]) : 5;
  const char *only = argc > 3 ? argv[3] : NULL;
  auto want = [&](const char *w) {
    if (!only) return true;
    std::string o = std::string(",") + only + ",";
    return o.find(std::string(",") + w + ",") != std::string::npos;
  };
  int read_rounds = only ? 1 : rounds;
  if (only && want("mem")) vm("start");
  printf("sizes: VERTEX %zu B, VERTEX_TOPOLOGY %zu B, FACE %zu B\n", sizeof(VERTEX),
         sizeof(VERTEX_TOPOLOGY), sizeof(FACE));
  std::vector<double> t;
  // the memory stage reads the surface once, alone (relay 67 of track D)
  int first_rounds = only && want("mem") ? 0 : read_rounds;
  for (int r = 0; r < first_rounds; r++) {
    double s = now();
    MRIS *m = fssurfio_read_triangle_file(name, 1.0);
    t.push_back(now() - s);
    MRISfree(&m);
  }
  if (first_rounds) printf("triangle file %.6f s\n", median(t));
  t.clear();
  for (int r = 0; r < first_rounds; r++) {
    double s = now();
    MRIS *m = MRISreadOverAlloc(name, 1.0);
    t.push_back(now() - s);
    MRISfree(&m);
  }
  if (first_rounds) printf("MRISreadOverAlloc %.6f s\n", median(t));
  t.clear();
  MRIS *keep = NULL;
  for (int r = 0; r < read_rounds; r++) {
    if (keep) MRISfree(&keep);
    double s = now();
    keep = MRISread(name);
    t.push_back(now() - s);
  }
  printf("MRISread %.6f s\n", median(t));
  printf("digest %016" PRIx64 "\n", digest(keep));
  locality(keep);
  if (want("mp")) {
    t.clear();
    for (int r = 0; r < rounds; r++) {
      double s = now();
      MRIScomputeMetricProperties(keep);
      t.push_back(now() - s);
    }
    printf("MRIScomputeMetricProperties %.6f s\n", median(t));
  }
  if (want("normals")) {
    t.clear();
    for (int r = 0; r < rounds; r++) {
      double s = now();
      MRIScomputeNormals(keep);
      t.push_back(now() - s);
    }
    printf("MRIScomputeNormals %.6f s\n", median(t));
  }
  if (want("dist")) {
    t.clear();
    for (int r = 0; r < rounds; r++) {
      double s = now();
      mrisComputeVertexDistances(keep);
      t.push_back(now() - s);
    }
    printf("mrisComputeVertexDistances %.6f s\n", median(t));
  }
  if (want("load")) {
    // relay 66 of track D: the metric properties' copy loaded and freed (MRISMP_load, MRISMP_dtr)
    t.clear();
    for (int r = 0; r < rounds; r++) {
      MRIS_MP mp;
      MRISMP_ctr(&mp);
      double s = now();
      MRISMP_load(&mp, keep);
      t.push_back(now() - s);
      MRISMP_dtr(&mp);
    }
    printf("MRISMP_load %.6f s\n", median(t));
  }
  printf("digest after %016" PRIx64 "\n", digest(keep));
  if (want("sff")) {
    // relay 66 of track D: mris_smooth's calls on the read surface: the second fundamental form at
    // 2 hops (MRISsetNeighborhoodSizeAndDist(2) outside the clock), the mean curvature averaged 10
    // times, the positions averaged 10 times
    MRISsetNeighborhoodSizeAndDist(keep, 2);
    t.clear();
    for (int r = 0; r < rounds; r++) {
      double s = now();
      MRIScomputeSecondFundamentalForm(keep);
      t.push_back(now() - s);
    }
    printf("MRIScomputeSecondFundamentalForm %.6f s\n", median(t));
    t.clear();
    for (int r = 0; r < rounds; r++) {
      MRISuseMeanCurvature(keep);
      double s = now();
      MRISaverageCurvatures(keep, 10);
      t.push_back(now() - s);
    }
    printf("MRISaverageCurvatures(10) %.6f s\n", median(t));
    t.clear();
    for (int r = 0; r < rounds; r++) {
      double s = now();
      MRISaverageVertexPositions(keep, 10);
      t.push_back(now() - s);
    }
    printf("MRISaverageVertexPositions(10) %.6f s\n", median(t));
    printf("digest sff %016" PRIx64 "\n", digest(keep));
  }
  if (only && want("mem")) {
    // relay 67 of track D: mris_smooth's sequence on the read surface (recon-all's first call:
    // 2 hops, 10 position averages, 10 curvature averages), the resident memory after each step
    vm("read");
    MRISremoveTriangleLinks(keep);
    MRIScomputeMetricProperties(keep);
    vm("metric properties");
    MRISstoreMetricProperties(keep);
    vm("stored");
    MRISsetNeighborhoodSizeAndDist(keep, 2);
    vm("2 hops and distances");
    MRIScomputeSecondFundamentalForm(keep);
    vm("second fundamental form");
    MRISaverageVertexPositions(keep, 10);
    vm("positions averaged");
    MRIScomputeMetricProperties(keep);
    vm("metric properties");
    MRIScomputeSecondFundamentalForm(keep);
    vm("second fundamental form");
    MRISuseMeanCurvature(keep);
    MRISaverageCurvatures(keep, 10);
    vm("curvature averaged");
    printf("digest mem %016" PRIx64 "\n", digest(keep));
  }
  if (want("nbhd")) {
    // relay 66 of track D: MRISread's last two calls on a surface read by MRISreadOverAlloc (the
    // read outside the clock)
    t.clear();
    for (int r = 0; r < rounds; r++) {
      MRIS *m = MRISreadOverAlloc(name, 1.0);
      double s = now();
      MRISsetNeighborhoodSizeAndDist(m, 3);
      MRISresetNeighborhoodSize(m, 1);
      t.push_back(now() - s);
      if (r == rounds - 1) printf("digest nbhd %016" PRIx64 "\n", digest(m));
      MRISfree(&m);
    }
    printf("MRISsetNeighborhoodSizeAndDist(3) %.6f s\n", median(t));
  }
  if (only && want("avg")) {
    // relay 73 of track D: MRISaverageGradients alone on the read surface, the gradients set from
    // the positions (dx = x / 64, dy = y / 64, dz = z / 64: exact), 16 and 1,024 passes (FreeSurfer
    // reorders its lists above 150); the port's example fs_read_timing times the same calls
    int counts[2] = {16, 1024};
    for (int c = 0; c < 2; c++) {
      t.clear();
      for (int r = 0; r < rounds; r++) {
        for (int vno = 0; vno < keep->nvertices; vno++) {
          VERTEX *v = &keep->vertices[vno];
          v->dx = v->x / 64.0f; v->dy = v->y / 64.0f; v->dz = v->z / 64.0f;
        }
        double s = now();
        MRISaverageGradients(keep, counts[c]);
        t.push_back(now() - s);
      }
      printf("MRISaverageGradients(%d) %.6f s\n", counts[c], median(t));
      printf("digest avg%d %016" PRIx64 "\n", counts[c], digest_grad(keep));
    }
  }
  if (only && want("inflate")) {
    // relay 69 of track D: mris_inflate's default call on the read surface (mris_inflate.cpp's main
    // and MRISinflateBrain's momentum loop, the calls in their order), each call's seconds summed
    // per stage; the digest after (the port's example fs_inflate_timing times the same stages)
    static INTEGRATION_PARMS parms;
    parms.projection = NO_PROJECTION; parms.desired_rms_height = 0.015; parms.tol = 1e-4;
    parms.epsilon = EPSILON; parms.dt = 0.9; parms.base_dt = 0.9; parms.n_averages = 16;
    parms.l_dist = 0.1f; parms.l_spring_norm = 1.0; parms.niterations = 10;
    parms.integration_type = INTEGRATE_MOMENTUM; parms.momentum = 0.9; parms.dt_increase = 1.0;
    parms.dt_decrease = 1.0; parms.error_ratio = 50.0;
    if (keep->vg.xsize < .8 && keep->vg.xsize > 0)
      parms.niterations = nint((float)parms.niterations / keep->vg.xsize);
    const char *names[] = {"prep", "tear", "clear", "dist", "avg", "springs", "normspring", "step",
                           "track", "mp", "sse", "rms", "start"};
    double acc[13] = {0};
    double s = now();
    MRISsetNeighborhoodSizeAndDist(keep, 2);
    MRISsaveVertexPositions(keep, WHITE_VERTICES);
    MRIScomputeNormals(keep);
    MRISsaveNormals(keep, WHITE_VERTICES);
    MRISstoreMetricProperties(keep);
    MRISaverageVertexPositions(keep, 0);
    MRISscaleBrainArea(keep);
    acc[0] += now() - s;
    s = now();
    MRIScomputeMetricProperties(keep);
    MRISsetOriginalXYZfromXYZ(keep);
    mrisComputeOriginalVertexDistances(keep);
    MRIScomputeSSE(keep, &parms);
    double rms = MRISrmsTPHeight(keep);
    MRISclearCurvature(keep);
    acc[12] += now() - s;
    double l_dist0 = parms.l_dist;
    int steps = 0;
    // INFLATE_TRACE=k: the digests after every call of the first k steps
    int trace = getenv("INFLATE_TRACE") ? atoi(getenv("INFLATE_TRACE")) : 0;
    auto tr = [&](const char *what) {
      if (steps < trace) printf("trace %d %s %016" PRIx64 " %016" PRIx64 "\n", steps, what, digest(keep), digest_grad(keep));
    };
    tr("start");
    for (int na = parms.n_averages; na >= 0; na /= 2) {
      parms.l_dist = l_dist0 * sqrt(na);
      int n;
      for (n = parms.start_t; n < parms.start_t + parms.niterations; n++) {
        s = now(); mrisTearStressedRegions(keep, &parms); acc[1] += now() - s; tr("tear");
        s = now(); MRISclearGradient(keep); acc[2] += now() - s; tr("clear");
        s = now(); mrisComputeDistanceTerm(keep, &parms); acc[3] += now() - s; tr("dist");
        s = now(); MRISaverageGradients(keep, na); acc[4] += now() - s; tr("avg");
        s = now();
        mrisComputeNormalSpringTerm(keep, parms.l_nspring);
        mrisComputeTangentialSpringTerm(keep, parms.l_tspring);
        mrisComputeSpringTerm(keep, parms.l_spring);
        acc[5] += now() - s; tr("springs");
        s = now(); mrisComputeNormalizedSpringTerm(keep, parms.l_spring_norm); acc[6] += now() - s; tr("normspring");
        s = now(); MRISmomentumTimeStep(keep, parms.momentum, parms.dt, parms.tol, 0); acc[7] += now() - s; tr("step");
        s = now(); mrisTrackTotalDistanceNew(keep); acc[8] += now() - s; tr("track");
        s = now(); MRIScomputeMetricProperties(keep); acc[9] += now() - s; tr("mp");
        s = now(); MRIScomputeSSE(keep, &parms); acc[10] += now() - s; tr("sse");
        s = now(); rms = MRISrmsTPHeight(keep); acc[11] += now() - s; tr("rms");
        steps++;
        if (rms < parms.desired_rms_height) break;
      }
      parms.start_t = n;
      if (!na || rms < parms.desired_rms_height) break;
    }
    double total = 0;
    for (int k = 0; k < 13; k++) { printf("stage %-10s %.6f s\n", names[k], acc[k]); total += acc[k]; }
    printf("inflate steps %d rms %.6f total %.6f s\n", steps, rms, total);
    printf("digest inflate %016" PRIx64 "\n", digest(keep));
  }
  return 0;
}
