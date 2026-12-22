// SPDX-License-Identifier: Apache-2.0
// topo_unit <surface>: FreeSurfer 8.2.0's mris_topo_fixer classes (built from the pinned tag's
// mris_topo_fixer/*.cpp by build_unit.sh) run through a fixed sequence on a surface, one digest
// line per step; the port's example fs_topo_unit runs the same sequence and prints the same lines.
// Only calls of FreeSurfer's functions by name and the digests (FNV-1a of the values defined at
// that step). With --identify, the defects' identification of the library (see identify()); with
// --cut, the class's loop cuts (see cut()); with --patch, a defect's patch cut and put back (see
// patch()); with --fit, the fitness of a defect's patches (see fit()).
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

#include "fastloop.h"
#include "loop.h"
#include "histo.h"
#include "mri.h"
#include "mrisurf.h"
#include "mrisurf_defect.h"
#include "mris_topology.h"
#include "patchdisk.h"
#include "surface.h"
#include "topo_parms.h"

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
static void hf(float x) { fnv(&x, 4); }

// a surface's connectivity alone (no positions: a disk's vertices have none)
static unsigned long long topo_digest(Surface *s) {
  h = 0xcbf29ce484222325ULL;
  hi(s->nvertices);
  hi(s->nfaces);
  hi(s->type_of_surface);
  for (int n = 0; n < s->nvertices; n++) {
    Vertex *v = &s->vertices[n];
    hi(v->marked);
    hi(v->fnum);
    for (int k = 0; k < v->fnum; k++) {
      hi(v->f[k]);
      hi(v->n[k]);
    }
    hi(v->vnum);
    for (int k = 0; k < v->vnum; k++) hi(v->v[k]);
  }
  for (int n = 0; n < s->nfaces; n++) {
    Face *f = &s->faces[n];
    for (int k = 0; k < 3; k++) {
      hi(f->v[k]);
      hi(f->f[k]);
    }
    hi(f->marked);
  }
  return (unsigned long long)h;
}

// a loop: its count and its faces in order
static unsigned long long loop_digest(Loop &l) {
  h = 0xcbf29ce484222325ULL;
  hi(l.npoints);
  for (int k = 0; k < l.npoints; k++) hi(l.points[k]);
  return (unsigned long long)h;
}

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

static unsigned bits(float x) {
  unsigned u;
  memcpy(&u, &x, 4);
  return u;
}

static unsigned long long list_digest(const int *p, int n) {
  h = 0xcbf29ce484222325ULL;
  hi(n);
  for (int k = 0; k < n; k++) hi(p[k]);
  return (unsigned long long)h;
}

// topo_unit --identify <surface> <sphere>: the surface read with 10 % room, the sphere's positions
// read, centred and saved as the canonical ones, then MRISidentifyDefects: every defect (its
// number, vertices, border, edges in order, centroid, area, normal) and the vertices' state after
static int identify(const char *surf, const char *sphere) {
  MRIS *mris = MRISreadOverAlloc(surf, 1.1);
  if (!mris) return 1;
  MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
  if (MRISreadVertexPositions(mris, sphere) != NO_ERROR) return 1;
  MRIScenterSphere(mris);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  TOPOFIX_PARMS parms;
  memset(&parms, 0, sizeof(parms));
  fflush(stdout);
  MRISidentifyDefects(mris, &parms);
  fflush(stderr);
  DEFECT_LIST *dl = (DEFECT_LIST *)parms.defect_list;
  printf("defects %d\n", dl->ndefects);
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *d = &dl->defects[i];
    unsigned long long dv = list_digest(d->vertices, d->nvertices);
    unsigned long long db = list_digest(d->border, d->nborder);
    h = 0xcbf29ce484222325ULL;
    hi(d->nedges);
    for (int k = 0; k < d->nedges; k++) {
      hi(d->edges[k].vno1);
      hi(d->edges[k].vno2);
    }
    unsigned long long de = (unsigned long long)h;
    h = 0xcbf29ce484222325ULL;
    for (int k = 0; k < d->nvertices; k++) hi(d->status[k]);
    unsigned long long ds = (unsigned long long)h;
    printf("defect %d number %d v %d %016llx b %d %016llx e %d %016llx s %016llx c %08x %08x %08x a %08x n %08x %08x %08x\n",
           i, d->defect_number, d->nvertices, dv, d->nborder, db, d->nedges, de, ds, bits(d->cx),
           bits(d->cy), bits(d->cz), bits(d->area), bits(d->nx), bits(d->ny), bits(d->nz));
  }
  h = 0xcbf29ce484222325ULL;
  for (int n = 0; n < mris->nvertices; n++) {
    VERTEX *v = &mris->vertices[n];
    hd(v->x);
    hd(v->y);
    hd(v->z);
    hi(v->marked);
    hi(v->ripflag);
    hi(v->fixedval);
    hi(v->undefval);
    hi(v->old_undefval);
    hd(v->val);
    hd(v->curv);
  }
  printf("vertices %016llx\n", (unsigned long long)h);
  return 0;
}

// topo_unit --cut <surface>: the surface as the fixer's own (MRIStoSurface) with the program's four
// disks; after setRandomSeed(1234), CutPatch four times (seeds drawn, 10 attempts, the small disks
// every other time) and once in the minimal-loop mode, each result with the Euler number and the
// surface's digest; then the same on the surface's first half of faces (an open surface)
static int cut(const char *surf) {
  MRIS *mris = MRISread(surf);
  if (!mris) return 1;
  PatchDisk *disk = new PatchDisk[4];
  for (int n = 0; n < 4; n++) disk[n].Create(n);
  setRandomSeed(1234);
  for (int half = 0; half < 2; half++) {
    Surface *s = MRIStoSurface(mris);
    if (half) {
      s->nfaces = s->nfaces / 2;
      s->InitSurface();
    }
    s->disk = disk;
    s->GetEuler();
    printf("%s euler %d %016llx\n", half ? "half" : "whole", s->euler, digest(s, false, false));
    for (int k = 0; k < 5; k++) {
      fflush(stdout);
      int r = k < 4 ? s->CutPatch(-1, -1, 10, k % 2) : s->CutPatch(-2, s->nfaces, 3, 1);
      std::cout.flush();
      printf("cut %d %d euler %d %d %d %016llx\n", k, r, s->euler, s->nvertices, s->nfaces,
             digest(s, false, false));
    }
    delete s;
  }
  return 0;
}

// a FreeSurfer surface: its counts, the vertices' positions, original positions, normals, areas,
// marks, flags and lists, the faces' corners, areas, angles, marks and flags
static unsigned long long mris_digest(MRIS *m) {
  h = 0xcbf29ce484222325ULL;
  hi(m->nvertices);
  hi(m->nfaces);
  hi(m->max_vertices);
  hi(m->max_faces);
  hi(m->type);
  hd(m->total_area);
  for (int n = 0; n < m->nvertices; n++) {
    VERTEX *v = &m->vertices[n];
    VERTEX_TOPOLOGY *t = &m->vertices_topology[n];
    hd(v->x);
    hd(v->y);
    hd(v->z);
    hd(v->origx);
    hd(v->origy);
    hd(v->origz);
    hd(v->nx);
    hd(v->ny);
    hd(v->nz);
    hd(v->area);
    hd(v->infx);
    hi(v->marked);
    hi(v->marked2);
    hi(v->ripflag);
    hi(t->vnum);
    hi(t->v2num);
    hi(t->v3num);
    hi(t->vtotal);
    hi(t->num);
    for (int k = 0; k < t->vtotal; k++) hi(t->v[k]);
    for (int k = 0; k < t->num; k++) {
      hi(t->f[k]);
      hi(t->n[k]);
    }
  }
  for (int n = 0; n < m->nfaces; n++) {
    FACE *f = &m->faces[n];
    for (int k = 0; k < 3; k++) {
      hi(f->v[k]);
      hd(f->angle[k]);
    }
    hd(f->area);
    hi(f->marked);
    hi(f->ripflag);
  }
  return (unsigned long long)h;
}

// topo_unit --patch <surface> <sphere>: the program's way to its defects (as --identify, then the
// original positions back and saved as canonical, each defect's vertices and border marked2 with
// its place plus 1, MRISduplicateOver, the metric properties), then for every defect in turn:
// MRISgetEuler, MRIPextractFromMRIS, the surface's marks cleared and its triangle properties,
// then each loop of the patch cut (CutPatch: the minimal-loop mode first, 10 attempts, the small
// disks), SurfaceToMRIS, MRIScopyHeader, the positions saved as inflated, MRISduplicateOver(1) as
// the patch; MRISaddMRIP; digests and Euler numbers at every step
static int patch(const char *surf, const char *sphere) {
  MRIS *mris = MRISreadOverAlloc(surf, 1.1);
  if (!mris) return 1;
  MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
  if (MRISreadVertexPositions(mris, sphere) != NO_ERROR) return 1;
  MRIScenterSphere(mris);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  TOPOFIX_PARMS parms;
  memset(&parms, 0, sizeof(parms));
  MRISidentifyDefects(mris, &parms);
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  DEFECT_LIST *dl = (DEFECT_LIST *)parms.defect_list;
  for (int n = 0; n < mris->nvertices; n++) mris->vertices[n].marked2 = 0;
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *d = &dl->defects[i];
    for (int n = 0; n < d->nvertices; n++) mris->vertices[d->vertices[n]].marked2 = i + 1;
    for (int n = 0; n < d->nborder; n++) mris->vertices[d->border[n]].marked2 = i + 1;
  }
  MRIS *mc = MRISduplicateOver(mris);
  mc->type = MRIS_TRIANGULAR_SURFACE;
  MRISfree(&mris);
  MRISsaveVertexPositions(mc, ORIGINAL_VERTICES);
  MRIScomputeMetricProperties(mc);
  PatchDisk *disk = new PatchDisk[4];
  for (int n = 0; n < 4; n++) disk[n].Create(n);
  setRandomSeed(1234);
  printf("corrected %d %016llx\n", dl->ndefects, mris_digest(mc));
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *d = &dl->defects[i];
    for (int n = 0; n < mc->nvertices; n++) mc->vertices[n].marked2 = 0;
    for (int n = 0; n < d->nvertices; n++) mc->vertices[d->vertices[n]].marked2 = i + 1;
    for (int n = 0; n < d->nborder; n++) mc->vertices[d->border[n]].marked2 = i + 1;
    int euler = MRISgetEuler(mc, i + 1);
    fflush(stdout);
    MRIP *mrip = MRIPextractFromMRIS(mc, i + 1);
    fflush(stderr);
    if (!mrip) {
      printf("defect %d euler %d none\n", i + 1, euler);
      continue;
    }
    printf("defect %d euler %d patch %d %d %016llx\n", i + 1, euler, mrip->n_vertices, mrip->n_faces,
           mris_digest(mrip->mris));
    MRISclearFaceMarks(mc);
    MRISclearMarks(mc);
    MRIScomputeTriangleProperties(mc);
    int nloops = (1 - MRISgetEuler(mrip->mris)) / 2;
    for (int l = 0; l < nloops; l++) {
      MRIS *pm = mrip->mris;
      Surface *s = MRIStoSurface(pm);
      s->disk = disk;
      s->GetEuler();
      fflush(stdout);
      int r = s->CutPatch(l == 0 ? -2 : -1, pm->nfaces, 10, 1);
      std::cout.flush();
      printf("  cut %d %d euler %d\n", l, r, s->euler);
      if (r < 0) {
        delete s;
        break;
      }
      MRIS *w = SurfaceToMRIS(s);
      delete s;
      MRIScopyHeader(pm, w);
      MRISsaveVertexPositions(w, INFLATED_VERTICES);
      printf("  work euler %d %016llx\n", MRISgetEuler(w), mris_digest(w));
      MRIS *best = MRISduplicateOver(w, 1);
      MRISfree(&w);
      MRISfree(&mrip->mris);
      mrip->mris = best;
    }
    MRISaddMRIP(mc, mrip);
    printf("added %d euler %d %016llx\n", i + 1, MRISgetEuler(mc), mris_digest(mc));
    MRIPfree(&mrip);
  }
  return 0;
}

// a histogram's bins and counts
static unsigned long long histo_digest(HISTOGRAM *g) {
  h = 0xcbf29ce484222325ULL;
  hi(g->nbins);
  for (int k = 0; k < g->nbins; k++) {
    hf(g->bins[k]);
    hf(g->counts[k]);
  }
  return (unsigned long long)h;
}

// a volume's extent, with `geom` its start and voxel size (the float defect volumes keep
// MRIalloc's, which nothing reads), and its values (slice, row, column)
static unsigned long long vol_digest(MRI *m, bool geom = false) {
  h = 0xcbf29ce484222325ULL;
  if (!m) return (unsigned long long)h;
  hi(m->width);
  hi(m->height);
  hi(m->depth);
  if (geom) {
    hf(m->xstart);
    hf(m->ystart);
    hf(m->zstart);
    hf(m->xsize);
  }
  for (int z = 0; z < m->depth; z++)
    for (int y = 0; y < m->height; y++)
      for (int x = 0; x < m->width; x++) hf(MRIgetVoxVal(m, x, y, z, 0));
  return (unsigned long long)h;
}

// a patch's lists and terms
static unsigned long long tp_digest(TP *tp) {
  h = 0xcbf29ce484222325ULL;
  hi(tp->ninside);
  hi(tp->nvertices);
  for (int k = 0; k < tp->nvertices; k++) hi(tp->vertices[k]);
  hi(tp->nfaces);
  hf(tp->face_ll);
  hf(tp->vertex_ll);
  hf(tp->curv_ll);
  hf(tp->qcurv_ll);
  hf(tp->unmri_ll);
  hf(tp->fll);
  hf(tp->vll);
  hf(tp->cll);
  hf(tp->qcll);
  return (unsigned long long)h;
}

// the vertices' values the statistics set
static unsigned long long vals_digest(MRIS *m) {
  h = 0xcbf29ce484222325ULL;
  for (int n = 0; n < m->nvertices; n++) {
    VERTEX *v = &m->vertices[n];
    hf(v->val);
    hf(v->val2);
    hf(v->val2bak);
    hf(v->curv);
    hf(v->K);
    hf(v->H);
    hf(v->k1);
    hf(v->k2);
  }
  return (unsigned long long)h;
}

static unsigned long long bits64(double x) {
  unsigned long long u;
  memcpy(&u, &x, 8);
  return u;
}

// topo_unit --fit <surface> <sphere> <brain> <wm>: the program's way to its defects (as --patch,
// with the program's parameters and its two volumes), MRISinitTopoFixParameters, then for every
// defect: MRISinitDefectParameters (the defect's statistics and volumes), the patch extracted and
// set up as MRIScorrectPatchTopology does, MRIScomputeInitialFitness; for each loop one cut
// (CutPatch as --patch), the cut patch's MRIScomputeFitness, its vertices matched to the
// intensities (MRISmarkPatchVertices, 3 MRISexpandMarked, MRISmarkBorderVertices,
// MRISdefectMatch) and MRIScomputeFitness again, MRISprintInfo; the matched patch kept; MRISaddMRIP
static int fit(const char *surf, const char *sphere, const char *brain, const char *wm) {
  MRIS *mris = MRISreadOverAlloc(surf, 1.1);
  if (!mris) return 1;
  MRISsaveVertexPositions(mris, ORIGINAL_VERTICES);
  if (MRISreadVertexPositions(mris, sphere) != NO_ERROR) return 1;
  MRIScenterSphere(mris);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  TOPOFIX_PARMS parms;
  memset(&parms, 0, sizeof(parms));
  MRISidentifyDefects(mris, &parms);
  MRISrestoreVertexPositions(mris, ORIGINAL_VERTICES);
  MRISsaveVertexPositions(mris, CANONICAL_VERTICES);
  parms.verbose = 1;
  parms.match = 1;
  parms.nminattempts = 10;
  parms.l_curv = 4.0;
  parms.l_unmri = 1.0;
  parms.volume_resolution = 3;
  parms.nattempts_percent = 0.15;
  parms.minimal_loop_percent = 0.4;
  parms.no_self_intersections = 1;
  parms.contrast = -2;
  parms.mri = MRIread(brain);
  parms.mri_wm = MRIread(wm);
  if (!parms.mri || !parms.mri_wm) return 1;
  DEFECT_LIST *dl = (DEFECT_LIST *)parms.defect_list;
  for (int n = 0; n < mris->nvertices; n++) mris->vertices[n].marked2 = 0;
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *d = &dl->defects[i];
    for (int n = 0; n < d->nvertices; n++) mris->vertices[d->vertices[n]].marked2 = i + 1;
    for (int n = 0; n < d->nborder; n++) mris->vertices[d->border[n]].marked2 = i + 1;
  }
  MRIS *mc = MRISduplicateOver(mris);
  mc->type = MRIS_TRIANGULAR_SURFACE;
  MRISfree(&mris);
  MRISsaveVertexPositions(mc, ORIGINAL_VERTICES);
  MRIScomputeMetricProperties(mc);
  fflush(stdout);
  MRISinitTopoFixParameters(mc, &parms);
  fflush(stderr);
  printf("init %d contrast %d gw %016llx k1 %016llx k2 %016llx dot %016llx k1k2 %016llx\n", dl->ndefects,
         parms.contrast, vol_digest(parms.mri_gray_white, true), histo_digest(parms.h_k1), histo_digest(parms.h_k2),
         histo_digest(parms.h_dot), vol_digest(parms.mri_k1_k2, true));
  printf("surface %016llx vals %016llx\n", mris_digest(mc), vals_digest(mc));
  PatchDisk *disk = new PatchDisk[4];
  for (int n = 0; n < 4; n++) disk[n].Create(n);
  setRandomSeed(1234);
  for (int i = 0; i < dl->ndefects; i++) {
    DEFECT *d = &dl->defects[i];
    for (int n = 0; n < mc->nvertices; n++) mc->vertices[n].marked2 = 0;
    for (int n = 0; n < d->nvertices; n++) mc->vertices[d->vertices[n]].marked2 = i + 1;
    for (int n = 0; n < d->nborder; n++) mc->vertices[d->border[n]].marked2 = i + 1;
    parms.defect_number = i + 1;
    int euler = MRISgetEuler(mc, i + 1);
    if (euler == 1) {
      printf("defect %d euler 1\n", i + 1);
      continue;
    }
    fflush(stdout);
    MRISinitDefectParameters(mc, &parms);
    fflush(stderr);
    DP *dp = (DP *)parms.dp;
    if (!dp) {
      printf("defect %d euler %d empty\n", i + 1, euler);
      continue;
    }
    DEFECT *df = dp->defect;
    printf("defect %d euler %d stats %08x %08x %08x %08x %08x %08x %08x %08x %08x %08x\n", i + 1, euler,
           bits(df->white_mean), bits(df->white_sigma), bits(df->white_mean_ll), bits(df->gray_mean),
           bits(df->gray_sigma), bits(df->gray_mean_ll), bits(df->k1_mean), bits(df->k1_var), bits(df->k2_mean),
           bits(df->k2_var));
    printf("  histo %016llx %016llx %016llx %016llx\n", histo_digest(parms.h_white), histo_digest(parms.h_gray),
           histo_digest(parms.h_border), histo_digest(parms.h_grad));
    printf("  volumes %016llx %016llx %016llx %016llx\n", vol_digest(dp->mri_defect, true),
           vol_digest(dp->mri_defect_white), vol_digest(dp->mri_defect_gray), vol_digest(dp->mri_defect_wm));
    fflush(stdout);
    MRIP *mrip = MRIPextractFromMRIS(mc, i + 1);
    fflush(stderr);
    parms.mrip = mrip;
    if (!mrip) {
      printf("  none\n");
      TOPOFIXfreeDP(&parms);
      continue;
    }
    MRISclearFaceMarks(mc);
    MRISclearMarks(mc);
    MRIScomputeTriangleProperties(mc);
    MRIS *pm = mrip->mris;
    parms.max_face = pm->nfaces;
    MRIScomputeNormals(pm);
    MRIScomputeTriangleProperties(pm);
    MRISsaveVertexPositions(pm, ORIGINAL_VERTICES);
    MRISinitDefectPatch(pm, &parms);
    fflush(stdout);
    MRIScomputeInitialFitness(pm, &parms);
    fflush(stderr);
    printf("  initial tp %016llx sign %016llx\n", tp_digest(&dp->tp), vol_digest(dp->mri_defect_initial_sign));
    int nloops = (1 - MRISgetEuler(pm)) / 2;
    for (int l = 0; l < nloops; l++) {
      pm = mrip->mris;
      Surface *s = MRIStoSurface(pm);
      s->disk = disk;
      s->GetEuler();
      fflush(stdout);
      int r = s->CutPatch(l == 0 ? -2 : -1, parms.max_face, 10, 1);
      std::cout.flush();
      printf("  cut %d %d euler %d\n", l, r, s->euler);
      if (r < 0) {
        delete s;
        break;
      }
      MRIS *w = SurfaceToMRIS(s);
      delete s;
      MRIScopyHeader(pm, w);
      MRISsaveVertexPositions(w, INFLATED_VERTICES);
      parms.mris_defect = w;
      MRISinitDefectPatch(w, &parms);
      fflush(stdout);
      double f1 = MRIScomputeFitness(w, &parms, 1);
      fflush(stderr);
      printf("  fit %016llx tp %016llx sign %016llx\n", bits64(f1), tp_digest(&dp->tp),
             vol_digest(dp->mri_defect_sign));
      MRISmarkPatchVertices(w, &parms, pm->nvertices);
      for (int n = 0; n < 3; n++) MRISexpandMarked(w);
      MRISmarkBorderVertices(w, &parms, 0);
      fflush(stdout);
      MRISdefectMatch(w, &parms);
      fflush(stderr);
      printf("  match %016llx\n", mris_digest(w));
      fflush(stdout);
      double f2 = MRIScomputeFitness(w, &parms, 1);
      fflush(stderr);
      printf("  fit2 %016llx tp %016llx sign %016llx\n", bits64(f2), tp_digest(&dp->tp),
             vol_digest(dp->mri_defect_sign));
      fflush(stdout);
      MRISprintInfo(&parms);
      fflush(stderr);
      MRIS *best = MRISduplicateOver(w, 1);
      MRISfree(&w);
      MRISfree(&mrip->mris);
      mrip->mris = best;
    }
    MRISaddMRIP(mc, mrip);
    printf("added %d euler %d %016llx\n", i + 1, MRISgetEuler(mc), mris_digest(mc));
    MRIPfree(&mrip);
    TOPOFIXfreeDP(&parms);
  }
  return 0;
}

int main(int argc, char *argv[]) {
  if (argc == 6 && !strcmp(argv[1], "--fit")) return fit(argv[2], argv[3], argv[4], argv[5]);
  if (argc == 4 && !strcmp(argv[1], "--identify")) return identify(argv[2], argv[3]);
  if (argc == 4 && !strcmp(argv[1], "--patch")) return patch(argv[2], argv[3]);
  if (argc == 3 && !strcmp(argv[1], "--cut")) return cut(argv[2]);
  if (argc != 2) {
    fprintf(stderr, "usage: topo_unit <surface> | --identify <surface> <sphere>\n");
    return 1;
  }
  // the four disks
  for (int k = 0; k < 5; k++) {
    PatchDisk pd(k);
    pd.Init();
    printf("disk %d %016llx ring %d %016llx\n", k, topo_digest(&pd.disk), pd.ring.npoints,
           loop_digest(pd.ring));
  }
  MRIS *mris = MRISread(argv[1]);
  if (!mris) return 1;
  Surface *s = MRIStoSurface(mris);
  int nv, ne, nf;
  int e0 = s->GetEuler(nv, ne, nf, -1);
  printf("init %016llx euler %d %d %d %d\n", digest(s, false, false), e0, nv, ne, nf);
  fflush(stdout);
  bool valid = s->IsSurfaceValid(1);
  std::cout.flush();
  printf("valid %d %016llx\n", (int)valid, digest(s, false, false));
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
  fflush(stdout);
  bool hvalid = s->IsSurfaceValid(1);
  std::cout.flush();
  printf("halfvalid %d %016llx\n", (int)hvalid, digest(s, false, false));
  // the loop finder on a fresh surface, every face in the defect
  Surface *t = MRIStoSurface(mris);
  {
    FastLoop fl(*t);
    std::vector<int> all(t->nfaces);
    for (int n = 0; n < t->nfaces; n++) all[n] = n;
    fl.SetDefectList(t->nfaces, all.data());
    int seeds[3] = {0, t->nfaces / 3, t->nfaces / 2};
    for (int k = 0; k < 3; k++) {
      fflush(stdout);
      Loop *l = fl.FindLoop(seeds[k]);
      std::cout.flush();
      if (!l) {
        printf("loop %d none\n", seeds[k]);
        continue;
      }
      unsigned long long d0 = loop_digest(l[0]), d1 = loop_digest(l[1]);
      double len0 = t->GetLoopLength(l[0]);
      int ok0 = t->LoopValid(l[0]);
      printf("loop %d %d %016llx %d %016llx %a %d\n", seeds[k], l[0].npoints, d0, l[1].npoints, d1, len0, ok0);
      delete[] l;
    }
    setRandomSeed(1234);
    Loop m;
    fflush(stdout);
    fl.FindMinimalLoop(m, -1, 3);
    std::cout.flush();
    printf("minimal %d %016llx\n", m.npoints, loop_digest(m));
  }
  return 0;
}
