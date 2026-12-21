// SPDX-License-Identifier: Apache-2.0
// topo_unit <surface>: FreeSurfer 8.2.0's mris_topo_fixer classes (built from the pinned tag's
// mris_topo_fixer/*.cpp by build_unit.sh) run through a fixed sequence on a surface, one digest
// line per step; the port's example fs_topo_unit runs the same sequence and prints the same lines.
// Only calls of FreeSurfer's functions by name and the digests (FNV-1a of the values defined at
// that step).
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "mrisurf.h"
#include "mris_topology.h"
#include "surface.h"

const char *Progname = "topo_unit";

static uint64_t h;
static void fnv(const void *p, size_t n) {
  const unsigned char *b = (const unsigned char *)p;
  for (size_t i = 0; i < n; i++) {
    h ^= b[i];
    h *= 0x100000001b3ULL;
  }
}
static void hd(double x) { fnv(&x, 8); }
static void hi(int x) { fnv(&x, 4); }

// the positions, marks and lists of the vertices in use; the faces' corners, neighbours,
// centroids and marks; with `edges`, the edge states of the vertices marked 1; with `curv`, the
// curvatures
static unsigned long long digest(Surface *s, bool edges, bool curv) {
  h = 0xcbf29ce484222325ULL;
  hi(s->nvertices);
  hi(s->nfaces);
  hi(s->type_of_surface);
  for (int n = 0; n < s->nvertices; n++) {
    Vertex *v = &s->vertices[n];
    hd(v->x);
    hd(v->y);
    hd(v->z);
    hi(v->marked);
    hi(v->fnum);
    for (int k = 0; k < v->fnum; k++) {
      hi(v->f[k]);
      hi(v->n[k]);
    }
    hi(v->vnum);
    for (int k = 0; k < v->vnum; k++) hi(v->v[k]);
    if (edges && v->marked == 1)
      for (int k = 0; k < v->vnum; k++) hi(v->e[k]);
    if (curv) hd(v->curv);
  }
  for (int n = 0; n < s->nfaces; n++) {
    Face *f = &s->faces[n];
    for (int k = 0; k < 3; k++) {
      hi(f->v[k]);
      hi(f->f[k]);
    }
    hd(f->x);
    hd(f->y);
    hd(f->z);
    hi(f->marked);
  }
  return (unsigned long long)h;
}

int main(int argc, char *argv[]) {
  if (argc != 2) {
    fprintf(stderr, "usage: topo_unit <surface>\n");
    return 1;
  }
  MRIS *mris = MRISread(argv[1]);
  if (!mris) return 1;
  Surface *s = MRIStoSurface(mris);
  int nv, ne, nf;
  int e0 = s->GetEuler(nv, ne, nf, -1);
  printf("init %016llx euler %d %d %d %d\n", digest(s, false, false), e0, nv, ne, nf);
  for (int n = 0; n < s->nvertices; n++) s->vertices[n].marked = (n % 7 == 0);
  s->ExpandMarks(2, 1);
  int e1 = s->GetEuler(nv, ne, nf, 1);
  printf("marks %016llx euler %d %d %d %d\n", digest(s, true, true), e1, nv, ne, nf);
  int nfs = s->nfaces < 5000 ? s->nfaces : 5000;
  std::vector<int> list(nfs);
  for (int i = 0; i < nfs; i++) list[i] = (int)(((long long)i * 7919) % s->nfaces);
  int e2 = s->GetEuler(list.data(), nfs);
  printf("faces %016llx euler %d\n", digest(s, true, false), e2);
  s->SmoothMarked(3, 1);
  printf("smoothmarked %016llx\n", digest(s, false, false));
  std::vector<int> tab;
  for (int n = 0; n < s->nvertices && n < 3000; n += 3) tab.push_back(n);
  s->Smooth(2, tab.data(), (int)tab.size());
  printf("smoothlist %016llx\n", digest(s, false, false));
  s->Smooth(1);
  s->Center();
  s->scale(100.0);
  printf("smooth %016llx\n", digest(s, false, false));
  Surface *c = s->Clone();
  printf("clone %016llx %d %d\n", digest(c, false, false), c->maxvertices, c->maxfaces);
  c->Expand(10, 20);
  printf("expand %016llx %d %d\n", digest(c, false, false), c->maxvertices, c->maxfaces);
  for (int n = 0; n < s->nvertices; n++) s->vertices[n].marked = 1 + (n % 3);
  fflush(stdout);
  s->PrintDefectInfo();
  std::cout.flush();
  // half the faces: an open surface
  s->nfaces = s->nfaces / 2;
  s->InitSurface();
  int e3 = s->GetEuler(nv, ne, nf, -1);
  printf("half %016llx euler %d %d %d %d\n", digest(s, false, false), e3, nv, ne, nf);
  return 0;
}
