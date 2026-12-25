// SPDX-License-Identifier: Apache-2.0
// The library calls behind place.cpp's targets on a second contrast: FreeSurfer 8.2.0's own functions, called by name. Their texts are
// specs/freesurfer-filter.md (the bounding volume, the interior, the distance transform), specs/freesurfer-volume.md (the padding, the
// histogram of a label) and specs/freesurfer-maths.md §5 (histograms). CLOSED to the clean room with the folder (README.md).
#include <cmath>
#include <string>
#include <vector>

#include "mri.h"
#include "mrisurf.h"
#include "histo.h"
#include "error.h"
#include "mrishash.h"
#include "surfcluster.h"
const char *Progname = "place";
namespace library {
struct Volume { int w, h, d; float size, m[12]; std::vector<float> v; };  // a map of distances, and the matrix from the surface's places to its voxels
struct Cortex { double mean, sigma; std::vector<float> count, bin; };
static MRIS *surface = nullptr;
static MRI *second = nullptr;
static void read(const std::string &surf, const std::string &volume) { surface = MRISread(surf.c_str()); if (!volume.empty()) second = MRIread(volume.c_str()); if (!surface || (!second && !volume.empty())) exit(3); }
static std::vector<float> values(MRI *m) { std::vector<float> v; v.reserve((size_t)m->width * m->height * m->depth); for (int z = 0; z < m->depth; z++) for (int y = 0; y < m->height; y++) for (int x = 0; x < m->width; x++) v.push_back(MRIgetVoxVal(m, x, y, z, 0)); return v; }
static Volume distances(MRI *mask, int label, float limit = 100) {
  MRI *map = MRIcloneDifferentType(mask, MRI_FLOAT); MRIdistanceTransform(mask, map, label, limit, DTRANS_MODE_SIGNED, NULL);
  Volume r{map->width, map->height, map->depth, (float)map->xsize, {}, values(map)};
  MRIS_SurfRAS2VoxelMap *to = MRIS_makeRAS2VoxelMap(map, surface); for (int i = 0; i < 12; i++) r.m[i] = *MATRIX_RELT(to->sras2vox, i / 4 + 1, i % 4 + 1);
  MRIS_freeRAS2VoxelMap(&to); MRIfree(&map); return r;
}
static Volume interior(const float *xyz) {  // the signed distances to the surface at these places, on a grid of half a voxel, 30 mm of margin
  std::vector<float> c[3]; for (int v = 0; v < 3 * surface->nvertices; v++) c[v % 3].push_back(xyz[v]);
  MRISimportXYZ(surface, c[0].data(), c[1].data(), c[2].data());  // the surface's box with it
  MRI *box = MRISmakeBoundingVolume(surface, second->xsize / 2); MRISfillInterior(surface, second->xsize / 2, box);
  MRI *mask = MRIextractRegionAndPad(box, NULL, NULL, nint(30 / second->xsize)); MRIfree(&box);
  Volume r = distances(mask, 1); MRIfree(&mask); return r;
}
static MRI *labels(const std::vector<int> &l) { MRI *m = MRIcloneDifferentType(second, MRI_INT); size_t i = 0; for (int z = 0; z < m->depth; z++) for (int y = 0; y < m->height; y++) for (int x = 0; x < m->width; x++) MRIsetVoxVal(m, x, y, z, 0, l[i++]); return m; }
static Cortex cortex(MRI *seg, const int *centre, int half) {
  MRI_REGION r; r.x = centre[0] - half; r.y = centre[1] - half; r.z = centre[2] - half; r.dx = r.dy = r.dz = 2 * half + 1;
  HISTOGRAM *a = MRIhistogramLabelRegion(second, seg, &r, 3, 0), *b = MRIhistogramLabelRegion(second, seg, &r, 42, 0); HISTOadd(a, b, a);
  HISTOGRAM *s = HISTOsmooth(a, NULL, 4); Cortex c{0, 0, {}, {}}; HISTOrobustGaussianFit(s, .2, &c.mean, &c.sigma);
  c.count.assign(s->counts, s->counts + s->nbins); c.bin.assign(s->bins, s->bins + s->nbins); HISTOfree(&a); HISTOfree(&b); HISTOfree(&s); return c;
}
static void place(const float *xyz, const char *still) {
  std::vector<float> c[3]; for (int v = 0; v < 3 * surface->nvertices; v++) c[v % 3].push_back(xyz[v]);
  MRISimportXYZ(surface, c[0].data(), c[1].data(), c[2].data()); for (int v = 0; v < surface->nvertices; v++) surface->vertices[v].ripflag = still[v];
}
static std::vector<int> nearest(const std::vector<double> &q) {  // the vertex not still nearest to each point
  double most; int where; MRIScomputeVertexSpacingStats(surface, NULL, NULL, &most, NULL, &where, CURRENT_VERTICES); MHT *t = MHTcreateVertexTable_Resolution(surface, CURRENT_VERTICES, most); std::vector<int> r;
  for (size_t i = 0; i < q.size(); i += 3) { float d; int v = MHTfindClosestVertexNoXYZ(t, surface, q[i], q[i + 1], q[i + 2], &d); if (v < 0) v = MRISfindClosestVertex(surface, q[i], q[i + 1], q[i + 2], &d, CURRENT_VERTICES); r.push_back(v); }
  MHTfree(&t); return r;
}
static MHT *around = nullptr;  // --mm-refine: the vertices not still, in cubes of 10 mm
static void around_begin(const float *xyz, const char *still) { place(xyz, still); around = MHTcreateVertexTable_Resolution(surface, CURRENT_VERTICES, 10); }
static void hold(int v, bool still) { surface->vertices[v].ripflag = still; }
static int close_to(float x, float y, float z) { float d; return MHTfindClosestVertexNoXYZ(around, surface, x, y, z, &d); }
static void around_end() { MHTfree(&around); }
static void place_of(double x, double y, double z, double *r) { MRIvoxelToSurfaceRAS(second, x, y, z, &r[0], &r[1], &r[2]); }
static std::vector<int> groups(const std::vector<float> &val, int &n) {  // the connected groups above a half, 1 the largest
  std::vector<int> r; for (int v = 0; v < surface->nvertices; v++) surface->vertices[v].val = val[v]; MRIScomputeMetricProperties(surface); free(sclustMapSurfClusters(surface, 0.5, -1, 0, 0, &n, NULL, NULL)); for (int v = 0; v < surface->nvertices; v++) r.push_back(surface->vertices[v].undefval); return r;
}
}  // namespace library
#undef far
#undef near
#undef nint
#undef SQR
#undef MIN
#undef MAX
#undef X
#undef Y
#undef Z
#undef FLOAT
