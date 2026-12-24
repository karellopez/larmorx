// SPDX-License-Identifier: Apache-2.0
// The five lines "Computing Initial Surface Statistics" of mris_fix_topology (recon-all's call), after model.cpp's defects: written by the spec writer
// from specs/mris_fix_topology.md §3 steps 9 and 10, §4 steps 2 to 4, and specs/freesurfer-surfio.md (§94, §102.1, §103, §126.3, §126.4, §139.2) alone, to
// check those texts. CLOSED to the clean room (README.md). The small matrices and the histogram's smoothing are fs.maths' (compared there): called by name.
// Build: ../freesurfer-volume-probe/build.sh <workspace> <output> <this file>
//   statistics <?h.qsphere.nofix> <?h.orig.nofix> <brain, 256 x 256 x 256 raw bytes, x fastest>
#define NO_MAIN
#include "model.cpp"

#include "histo.h"
#include "matrix.h"

const char *Progname = "statistics";
static std::vector<unsigned char> brain;
static f64 sampled(f64 x, f64 y, f64 z)  // a conformed volume, trilinear
{
  f32 X = x, Y = y, Z = z;
  f64 c[3] = {(f64)(f32)(-(f64)X + 128), (f64)(f32)(-(f64)Z + 128), (f64)(f32)((f64)Y + 128)};
  int i[3];
  f64 w[3];
  for (int k = 0; k < 3; k++) {
    if (c[k] < 0 || c[k] > 255) return 0;
    i[k] = (int)c[k];
    w[k] = c[k] - i[k];
  }
  f64 s = 0;
  for (int a = 0; a < 2; a++)
    for (int b = 0; b < 2; b++)
      for (int d = 0; d < 2; d++) {
        int u = std::min(i[0] + a, 255), v = std::min(i[1] + b, 255), t = std::min(i[2] + d, 255);
        s += (a ? w[0] : 1 - w[0]) * (b ? w[1] : 1 - w[1]) * (d ? w[2] : 1 - w[2]) * brain[u + 256 * (v + 256 * (size_t)t)];
      }
  return s;
}
static std::vector<int> rings;  // neighbours at one or two edges
static std::vector<std::vector<int>> nb2;
static std::vector<f32> K1, K2;
static V3 cross94(V3 a, V3 b) { return {(b.z * a.y) - (a.z * b.y), (a.z * b.x) - (a.x * b.z), (a.x * b.y) - (a.y * b.x)}; }
static V3 unit94(V3 v) { f32 l = sqrtf((v.y * v.y + v.x * v.x) + v.z * v.z), s = l < 1.1920929e-07f ? 1.0f : 1.0f / l; return {v.x * s, v.y * s, s * v.z}; }
static void fundamental(const std::vector<std::vector<int>> &near, bool axes = false)  // §103 without a threshold; with other tangents, options spec §4c.6
{
  for (int v = 0; v < nv; v++) {
    V3 m = n[v], a = cross94(m, {m.y, m.z, m.x});
    if (sqrtf(((0 + a.x * a.x) + a.y * a.y) + a.z * a.z) < 0.001f) a = cross94(m, {m.y, -m.z, m.x});
    V3 b = {(a.z * m.y) - (a.y * m.z), (m.z * a.x) - (m.x * a.z), (m.x * a.y) - (m.y * a.x)}, E1 = unit94(a), E2 = unit94(b);
    if (axes) {
      a = {0, m.z, -m.y};
      if ((a.x * a.x + a.y * a.y) + a.z * a.z < 1.1920929e-07f) a = {-m.z, 0, m.x};
      E1 = unit94(a);
      E2 = unit94({m.y * E1.z - m.z * E1.y, m.z * E1.x - m.x * E1.z, m.x * E1.y - m.y * E1.x});
    }
    int c = (int)near[v].size();
    if (!c) continue;
    MATRIX *U = MatrixAlloc(c, 3, MATRIX_REAL);
    VECTOR *z = VectorAlloc(c, MATRIX_REAL);
    f32 lo = 10000, hi = -10000;
    for (int pass = 0; pass < 102; pass++) {
      int r = 0;
      lo = 10000; hi = -10000;
      for (int w : near[v]) {
        V3 y = p[w] - p[v];
        f64 u = (f64)((E1.x * y.x + E1.y * y.y) + E1.z * y.z), t = (f64)((y.y * E2.y + y.x * E2.x) + y.z * E2.z);
        U->rptr[r + 1][1] = (f32)(u * u);
        U->rptr[r + 1][2] = (f32)((u + u) * t);
        U->rptr[r + 1][3] = (f32)(t * t);
        f32 g = (n[v].x * y.x + n[v].y * y.y) + n[v].z * y.z, q = (f32)(t * t + u * u);
        z->rptr[r + 1][1] = g;
        if (!(q < 1.1920929e-07f) && (f64)q > 0) { f32 k = g / q; if (k > hi) hi = k; if (k < lo) lo = k; r++; }
      }
      if (r >= 4) break;
    }
    MATRIX *Ut = MatrixTranspose(U, NULL), *A = MatrixMultiply(Ut, U, NULL);
    f32 cond = MatrixConditionNumber(A), l[2] = {0, 0};
    MATRIX *I = MatrixSVDInverse(A, NULL);
    if (I) {
      VECTOR *b2 = MatrixMultiply(Ut, z, NULL), *q = MatrixMultiply(I, b2, NULL);
      MATRIX *Q = MatrixAlloc(2, 2, MATRIX_REAL), *V = MatrixAlloc(2, 2, MATRIX_REAL);
      Q->rptr[1][1] = 2 * q->rptr[1][1]; Q->rptr[1][2] = Q->rptr[2][1] = 2 * q->rptr[2][1]; Q->rptr[2][2] = 2 * q->rptr[3][1];
      if (cond >= 500000) l[0] = hi, l[1] = lo;
      else if (!MatrixEigenSystem(Q, l, V)) MatrixSVDEigenValues(Q, l);
      MatrixFree(&b2); MatrixFree(&q); MatrixFree(&Q); MatrixFree(&V); MatrixFree(&I);
    }
    K1[v] = l[0]; K2[v] = l[1];
    MatrixFree(&U); MatrixFree(&Ut); MatrixFree(&A); VectorFree(&z);
  }
}
static void median(std::vector<f32> &x, const std::vector<char> &out)  // §139.2, one round
{
  std::vector<f32> to = x, l;
  for (int v = 0; v < nv; v++) {
    if (out[v]) continue;
    l.assign(1, x[v]);
    for (int w : nb[v]) if (!out[w]) l.push_back(x[w]);
    std::sort(l.begin(), l.end());
    size_t c = l.size();
    to[v] = c % 2 ? l[c / 2] : (l[c / 2 - 1] + l[c / 2]) * 0.5f;
  }
  x = to;
}
static int bin(f32 x, int most) { return std::min(most, std::max(0, (int)x)); }
static f64 joint_at(const std::vector<f32> &J, f64 x, f64 y)  // the 256 x 256 histogram, trilinear (one slice)
{
  int i = (int)x, j = (int)y, i2 = std::min(i + 1, 255), j2 = std::min(j + 1, 255);
  f64 a = x - i, b = y - j;
  return ((1 - a) * (1 - b) * J[i + 256 * j] + (1 - a) * b * J[i + 256 * j2]) + (a * (1 - b) * J[i2 + 256 * j] + a * b * J[i2 + 256 * j2]);
}
static V3 face_normal(int f, V3 *middle)
{
  V3 a = p[face[3 * f]], b = p[face[3 * f + 1]], c = p[face[3 * f + 2]], m = cross94(b - a, c - a);
  *middle = {((a.x + b.x) + c.x) / 3.0f, ((a.y + b.y) + c.y) / 3.0f, ((a.z + b.z) + c.z) / 3.0f};
  f32 L = sqrtf(((m.y * m.y) + (m.x * m.x)) + (m.z * m.z)), s = L < 1.1920929e-07f ? 1.0f : 1.0f / L;
  m = {m.x * s, m.y * s, m.z * s};
  // the surface still counts as a sphere: a normal that points to the origin is turned round (surfio §42)
  if ((((a.x + b.x) + c.x) * m.x + ((a.y + b.y) + c.y) * m.y) + ((a.z + b.z) + c.z) * m.z < 0) m = {-m.x, -m.y, -m.z};
  return m;
}
static std::vector<char> in;                  // the defects' vertices
static std::vector<V3> spherical, original;   // the sphere's positions; the original ones, not smoothed
static std::vector<V3> smoothed;              // smoothed
static std::vector<char> inverted;            // in a face turned inside out on the sphere
static std::vector<std::vector<int>> before;  // the neighbours before the correction
static std::vector<f32> white, gray, map, J;  // inside and outside intensities; the curvatures' map; the joint histogram
static f32 lo1, lo2, s1, s2;
static std::vector<f32> first1, first2;       // the curvatures those rest on
static HISTOGRAM *h;                          // the normals' dots
static int cell2(int v) { return bin((K1[v] - lo1) / s1, 99) * 100 + bin((K2[v] - lo2) / s2, 99); }
static f64 dots_at(int v)  // the mean log-likelihood of a vertex's normal against its neighbours' offsets
{
  f64 s = 0;
  for (int w : nb[v]) {
    V3 d = p[w] - p[v], m = n[v];
    f32 x = (d.x * m.x + d.y * m.y) + d.z * m.z;
    s += logf(h->counts[std::min(99, std::max(0, (int)floor((x - h->bins[0]) / h->bin_size + 0.5)))]);
  }
  return nb[v].empty() ? 0 : s / nb[v].size();
}
static f64 likely(V3 q, V3 m)  // the joint histogram half a millimetre in and out
{
  return log(joint_at(J, sampled(q.x - .5 * m.x, q.y - .5 * m.y, q.z - .5 * m.z), sampled(q.x + .5 * m.x, q.y + .5 * m.y, q.z + .5 * m.z)));
}
static bool statistics(const char *round, const char *orig, const char *volume, bool say)
{
  if (!defects(round, "/dev/null", "/dev/null", "/dev/null")) return false;
  in.assign(nv, 0);
  for (Defect &d : D) for (int v : d.in) in[v] = 1;
  brain.resize(256 * 256 * 256);
  FILE *fp = fopen(volume, "rb");
  if (!fp || fread(brain.data(), 1, brain.size(), fp) != brain.size()) return false;
  fclose(fp);
  normals();
  std::vector<V3> there = n;  // on the sphere
  spherical = p;
  inverted.assign(nv, 0);
  for (int f = 0; f < nf; f++) {
    V3 q, a = p[face[3 * f]], b = p[face[3 * f + 1]], c = p[face[3 * f + 2]], m = cross94(b - a, c - a);
    q = {(a.x + b.x) + c.x, (a.y + b.y) + c.y, (a.z + b.z) + c.z};
    if ((q.x * m.x + q.y * m.y) + q.z * m.z < 0) for (int k = 0; k < 3; k++) inverted[face[3 * f + k]] = 1;
  }
  // the original surface: the same triangles, its own positions (a read moves a vertex without a normal: none here)
  std::vector<std::vector<int>> one = nb;
  at.clear(); corner.clear(); nb.clear();
  if (!read_surface(orig)) return false;
  original = p;
  before = nb;
  // §3 step 9
  white.assign(nv, 0); gray = white;
  for (int v = 0; v < nv; v++) {
    if (in[v]) continue;
    V3 q = p[v], m = n[v];
    white[v] = (f32)sampled(q.x - .5 * m.x, q.y - .5 * m.y, q.z - .5 * m.z);
    gray[v] = (f32)sampled(q.x + .5 * m.x, q.y + .5 * m.y, q.z + .5 * m.z);
  }
  for (int i = 0; i < 2; i++) median(white, in), median(gray, in);
  // §3 step 10: two rings, the curvatures' map from the positions as read
  nb2 = nb;
  std::vector<int> mark(nv, -1);
  for (int v = 0; v < nv; v++) {
    mark[v] = v;
    for (int w : nb[v]) mark[w] = v;
    for (int u : nb[v]) for (int w : nb[u]) if (mark[w] != v) mark[w] = v, nb2[v].push_back(w);
  }
  K1.assign(nv, 0); K2 = K1;
  for (int v = 0; v < nv; v++) if (in[v]) n[v] = there[v];  // ripped when the normals were computed: they keep the sphere's
  fundamental(nb2);
  f32 hi1 = -100000, hi2 = -100000, sum = 0;
  lo1 = lo2 = 100000;
  for (int v = 0; v < nv; v++) lo1 = std::min(lo1, K1[v]), hi1 = std::max(hi1, K1[v]), lo2 = std::min(lo2, K2[v]), hi2 = std::max(hi2, K2[v]);
  lo1 = std::max(-3.0f, lo1); hi1 = std::min(3.0f, hi1); lo2 = std::max(-3.0f, lo2); hi2 = std::min(3.0f, hi2);
  s1 = (hi1 - lo1) / 100.0f; s2 = (hi2 - lo2) / 100.0f;
  first1 = K1; first2 = K2;
  map.assign(100 * 100, 0);
  for (int v = 0; v < nv; v++) map[cell2(v)] += 1.0f;
  for (f32 &x : map) if (fabsf(x) < 1.1920929e-07f) x = 0.1;
  for (f32 x : map) sum += x;
  for (f32 &x : map) x /= sum;
  // the original positions averaged twice, and the normals' angles
  for (int i = 0; i < 2; i++) {
    std::vector<V3> to(nv);
    for (int v = 0; v < nv; v++) {
      V3 s = p[v];
      for (int w : nb[v]) s = {s.x + p[w].x, s.y + p[w].y, s.z + p[w].z};
      f32 c = (f32)(nb[v].size() + 1);
      to[v] = {s.x / c, s.y / c, s.z / c};
    }
    p = to;
  }
  smoothed = p;
  normals();
  h = HISTOalloc(100);
  f32 lo = 100000, hi = -100000;
  auto odd = [&](int v, int w) { V3 d = p[w] - p[v], m = n[v]; return d.x * m.x + d.y * m.y * d.z * m.z; };  // FS-627, kept
  for (int v = 0; v < nv; v++) for (int w : nb[v]) { f32 x = odd(v, w); lo = std::min(lo, x); hi = std::max(hi, x); }
  f32 size = (hi - lo) / 98;
  h->bin_size = size;
  f32 at_ = lo - size;
  for (int b = 0; b < 100; b++, at_ += size) h->bins[b] = at_;
  int pairs = 0;
  for (int v = 0; v < nv; v++) for (int w : nb[v]) { pairs++; h->counts[bin((odd(v, w) - h->bins[0]) / size, 99)]++; }
  for (int b = 0; b < 100; b++) { if (h->counts[b] == 0) h->counts[b] = 0.01; h->counts[b] /= (f32)pairs; }
  HISTOGRAM *raw = HISTOcopy(h, NULL);
  raw->bin_size = h->bin_size;
  HISTOsmooth(raw, h, 2.0);
  // §4 step 3
  J.assign(256 * 256, 0);
  for (int v = 0; v < nv; v++) if (!in[v]) J[(int)(white[v] + 0.5f) + 256 * (int)(gray[v] + 0.5f)] += 1.0f;
  for (f32 &x : J) if (x < 1.1920929e-07f) x = 0.1;
  sum = 0;
  for (int x = 0; x < 256; x++) for (int y = 0; y < 256; y++) sum += J[x + 256 * y];
  for (f32 &x : J) x /= sum;
  // §4 step 4
  fundamental(nb2);
  f64 quad = 0, dots = 0, faces = 0, verts = 0;
  int count = 0, cf = 0;
  for (int v = 0; v < nv; v++) {
    if (in[v]) continue;
    count++;
    quad += logf(map[cell2(v)]);
    dots += dots_at(v);
    verts += likely(p[v], n[v]);
  }
  for (int f = 0; f < nf; f++) {
    if (in[face[3 * f]] || in[face[3 * f + 1]] || in[face[3 * f + 2]]) continue;
    cf++;
    V3 q, m = face_normal(f, &q);
    faces += likely(q, m);
  }
  quad /= count; dots /= count; verts /= count; faces /= cf;
  if (!say) return true;
  printf("      -face       loglikelihood: %2.4f  (%2.4f)\n", faces, faces / 2);
  printf("      -vertex     loglikelihood: %2.4f  (%2.4f)\n", verts, verts / 2);
  printf("      -normal dot loglikelihood: %2.4f  (%2.4f)\n", dots, dots);
  printf("      -quad curv  loglikelihood: %2.4f  (%2.4f)\n", quad, quad / 2);
  printf("      Total Loglikelihood : %2.4f\n", (f32)(faces + verts + dots + quad));
  return true;
}
#ifndef NO_STATISTICS_MAIN
int main(int argc, char **argv) { return argc == 4 && statistics(argv[1], argv[2], argv[3], true) ? 0 : 1; }
#endif
