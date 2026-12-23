// SPDX-License-Identifier: Apache-2.0
// place_unit <mris_place_surface's arguments>: FreeSurfer 8.2.0's mris_place_surface (the pinned
// tag's source, built by build_unit.sh against the unit oracle's library) with each call of
// MRISpositionSurface replaced by a digest of the surface it would receive: the state after the
// reading, the preprocessing, the ripping and the target intensities of every scale, without the
// minutes the positioning takes. One line per iteration and field (FNV-1a of the field over the
// vertices), on the file PLACE_OUT names; with PLACE_RAW the fields' values too
// (<PLACE_RAW>.<iteration>, 24 floats a vertex). The port's example fs_place_unit prints the same.
#include <cstdint>
#include <cstdio>
#include <cstdlib>

#define MRISpositionSurface place_unit_position
#include "mris_place_surface.cpp"
#undef MRISpositionSurface

static uint64_t h;
static void fnv(const void *p, size_t n) {
  const unsigned char *b = (const unsigned char *)p;
  for (size_t i = 0; i < n; i++) {
    h ^= b[i];
    h *= 0x100000001b3ULL;
  }
}

int place_unit_position(MRI_SURFACE *mris, MRI *brain, MRI *smooth, INTEGRATION_PARMS *parms) {
  static int iter = 0;
  static const char *names[] = {"x",    "y",     "z",     "nx",    "ny",    "nz",    "val",   "val2",
                                "d",    "mean",  "curv",  "targx", "targy", "targz", "origx", "origy",
                                "origz", "whitex", "whitey", "whitez", "marked", "marked2", "ripflag",
                                "annotation"};
  const int nf = 24;
  FILE *fp = fopen(getenv("PLACE_OUT"), iter ? "a" : "w");
  float *all = (float *)calloc((size_t)nf * mris->nvertices, sizeof(float));
  for (int n = 0; n < mris->nvertices; n++) {
    VERTEX *v = &mris->vertices[n];
    float f[nf] = {v->x,     v->y,      v->z,      v->nx,     v->ny,           v->nz,           v->val,
                   v->val2,  v->d,      v->mean,   v->curv,   v->targx,        v->targy,        v->targz,
                   v->origx, v->origy,  v->origz,  v->whitex, v->whitey,       v->whitez,       (float)v->marked,
                   (float)v->marked2, (float)v->ripflag, (float)v->annotation};
    for (int k = 0; k < nf; k++) all[(size_t)k * mris->nvertices + n] = f[k];
  }
  for (int k = 0; k < nf; k++) {
    h = 0xcbf29ce484222325ULL;
    fnv(all + (size_t)k * mris->nvertices, sizeof(float) * mris->nvertices);
    fprintf(fp, "%d %s %016llx\n", iter, names[k], (unsigned long long)h);
  }
  fclose(fp);
  if (getenv("PLACE_RAW")) {
    char name[4000];
    snprintf(name, sizeof(name), "%s.%d", getenv("PLACE_RAW"), iter);
    fp = fopen(name, "wb");
    fwrite(all, sizeof(float), (size_t)nf * mris->nvertices, fp);
    fclose(fp);
  }
  free(all);
  iter++;
  return 0;
}
