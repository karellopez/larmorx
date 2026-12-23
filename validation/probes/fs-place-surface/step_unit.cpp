// SPDX-License-Identifier: Apache-2.0
// step_unit <surface> <seed> <pinch> <tries> <step>: FreeSurfer 8.2.0's mrisAsynchronousTimeStep (the
// unit oracle's library) on a surface with random gradients. One in <pinch> vertices (0: none) is
// first put within 0.008 mm of its first neighbour, so that steps are turned aside; every vertex
// gets a gradient of whole 1/1024ths. The table of faces is made once; then <tries> steps, each
// from the positions before the first with half the step of the one before, as the placement tries
// a step again when its error rose. One line per try: FNV-1a of the positions, the steps, the
// gradients and the crops, and the count of refused vertices. The port's twin is the example
// fs_step_unit of larmorx-freesurfer-deform.
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "mri.h"
#include "mrishash.h"
#include "mrisurf.h"

const char *Progname = "step_unit";
double mrisAsynchronousTimeStep(MRI_SURFACE *mris, float momentum, float dt, MHT *mht, float max_mag);

static uint64_t state;
static uint64_t next() {
  state ^= state << 13;
  state ^= state >> 7;
  state ^= state << 17;
  return state;
}
// a whole number of 1/1024ths in [-1, 1)
static float fraction() { return (float)((int)(next() >> 53) - 1024) / 1024.0f; }

static uint64_t h;
static void fnv(const void *p, size_t n) {
  const unsigned char *b = (const unsigned char *)p;
  for (size_t i = 0; i < n; i++) {
    h ^= b[i];
    h *= 0x100000001b3ULL;
  }
}

int main(int argc, char **argv) {
  if (argc != 6) return 2;
  MRIS *mris = MRISread(argv[1]);
  if (!mris) return 1;
  state = 0x9e3779b97f4a7c15ULL ^ (uint64_t)atoll(argv[2]);
  const int pinch = atoi(argv[3]), tries = atoi(argv[4]);
  float step = atof(argv[5]);
  const int n = mris->nvertices;
  if (pinch > 0)
    for (int v = 0; v < n; v++) {
      if (next() % pinch) continue;
      VERTEX *a = &mris->vertices[v];
      const VERTEX *b = &mris->vertices[mris->vertices_topology[v].v[0]];
      const float d[3] = {fraction() / 256.0f, fraction() / 256.0f, fraction() / 256.0f};
      MRISsetXYZ(mris, v, b->x + d[0], b->y + d[1], b->z + d[2]);
      (void)a;
    }
  for (int v = 0; v < n; v++) {
    VERTEX *a = &mris->vertices[v];
    a->dx = fraction();
    a->dy = fraction();
    a->dz = fraction();
    a->odx = a->ody = a->odz = 0;
    a->cropped = 0;
  }
  std::vector<float> back(3 * (size_t)n);
  for (int v = 0; v < n; v++) {
    back[3 * v] = mris->vertices[v].x;
    back[3 * v + 1] = mris->vertices[v].y;
    back[3 * v + 2] = mris->vertices[v].z;
  }
  MHT *mht = MHTcreateFaceTable(mris);
  for (int t = 0; t < tries; t++) {
    if (t) {
      MRISfreeDistsButNotOrig(mris);
      for (int v = 0; v < n; v++) MRISsetXYZ(mris, v, back[3 * v], back[3 * v + 1], back[3 * v + 2]);
    }
    mrisAsynchronousTimeStep(mris, 0.0f, step, mht, 0.3f);
    step *= 0.5f;
    h = 0xcbf29ce484222325ULL;
    int refused = 0;
    for (int v = 0; v < n; v++) {
      const VERTEX *a = &mris->vertices[v];
      const float f[9] = {a->x, a->y, a->z, a->odx, a->ody, a->odz, a->dx, a->dy, a->dz};
      const int c = a->cropped;
      fnv(f, sizeof(f));
      fnv(&c, sizeof(c));
      refused += c > 0;
    }
    printf("try %d %016llx refused %d\n", t, (unsigned long long)h, refused);
  }
  return 0;
}
