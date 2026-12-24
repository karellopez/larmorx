// SPDX-License-Identifier: Apache-2.0
// A model of mris_curvature's two calls and mris_smooth's two calls in recon-all, written by the spec writer from specs/mris_curvature.md,
// specs/mris_smooth.md and specs/freesurfer-surfio.md (§16 to §22, §38 to §41, §87, §88, §94, §97, §103, §116, §140) alone, to check those texts.
// CLOSED to the clean room (README.md). Plain loops, one thread. The random numbers, the small matrices' decompositions, the angle of two vectors
// and the histogram's peak are fs.core's and fs.maths' (compared there): FreeSurfer's own functions are called for them, by name.
//   model smooth <n> <input surface> <output positions>
//   model curvature <white|inflated> <input surface> <output K> <output H> [seed]
//   model lists <hops> <n> <k> <input surface>          the sampled lists' hashes, as fs_surfio_probe's `lists` prints them
// The outputs are raw little-endian floats.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <algorithm>
#include <string>
#include <vector>

#include "histo.h"
#include "matrix.h"
#include "utils.h"

const char *Progname = "model";
typedef float f32;
typedef double f64;
struct V3 { f32 x, y, z; };
static V3 operator-(V3 a, V3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static const f32 EPS = 1.1920928955078125e-07f;
static std::vector<V3> p, n, e1, e2;
static std::vector<int> face;
static std::vector<std::vector<int>> at, corner, nb;
static std::vector<int> n1, n2, n3, use;
static std::vector<std::vector<f32>> dist, dist0;
static std::vector<f32> curv, K, H, k1, k2, area;
static int nv, nf;
static long draws, tests;  // the sampling's random numbers and angles
static int32_t be(const unsigned char *b) { return (int32_t)((uint32_t)b[0] << 24 | b[1] << 16 | b[2] << 8 | b[3]); }
static f32 bef(const unsigned char *b) { int32_t i = be(b); f32 f; memcpy(&f, &i, 4); return f; }
static V3 unit(V3 v) { f32 l = sqrtf((v.x * v.x + v.y * v.y) + v.z * v.z); return l > 0 ? V3{v.x / l, v.y / l, v.z / l} : v; }
static V3 cross40(V3 a, V3 b) { return {(a.y * b.z) - (b.y * a.z), (b.x * a.z) - (a.x * b.z), (a.x * b.y) - (b.x * a.y)}; }
static f32 h40(uint32_t i, uint32_t k, uint32_t c)
{
  uint32_t w[3] = {i, k, c};
  uint64_t h = 0x811c9dc5;
  for (int j = 0; j < 12; j++) h = (h ^ ((unsigned char *)w)[j]) * 16777619ull;
  f64 f = (f64)(h & 0xffffffffu) / 4294967295.0;
  return (f32)(0.002 * f - 0.001);
}
static void normals()  // §40
{
  std::vector<int> todo(nv), keep;
  for (int v = 0; v < nv; v++) todo[v] = v;
  for (int t = 0; t < 5 && !todo.empty(); t++) {
    keep.clear();
    for (int v : todo) {
      V3 s = {0, 0, 0};
      for (size_t k = 0; k < at[v].size(); k++) {
        const int *q = &face[3 * at[v][k]];
        int c = corner[v][k];
        V3 q0 = p[q[(c + 2) % 3]], q1 = p[q[(c + 1) % 3]], r = p[q[c]];
        V3 u = unit(cross40(unit(r - q0), unit(q1 - r)));
        s = {s.x + u.x, s.y + u.y, s.z + u.z};
      }
      f32 l = sqrtf((s.x * s.x + s.y * s.y) + s.z * s.z);
      if (at[v].empty() || l > 0) n[v] = l > 0 ? V3{s.x / l, s.y / l, s.z / l} : s;
      else keep.push_back(v);
    }
    for (int v : keep) {
      uint32_t c = 0;
      p[v].x += h40(t, v, c++); p[v].y += h40(t, v, c++); p[v].z += h40(t, v, c++);
      for (int j = 0; j < n1[v]; j++) { V3 &w = p[nb[v][j]]; w.x += h40(t, v, c++); w.y += h40(t, v, c++); w.z += h40(t, v, c++); }
    }
    todo = keep;
  }
}
static f32 straight(V3 q) { return sqrtf(q.z * q.z + (q.y * q.y + q.x * q.x)); }
static bool read_surface(const char *name)
{
  FILE *fp = fopen(name, "rb");
  if (!fp) return false;
  std::vector<unsigned char> b;
  for (int c; (c = fgetc(fp)) != EOF;) b.push_back((unsigned char)c);
  fclose(fp);
  size_t k = 3;
  while (!(b[k] == '\n' && b[k + 1] == '\n')) k++;
  k += 2;
  nv = be(&b[k]); nf = be(&b[k + 4]); k += 8;
  p.resize(nv); face.resize(3 * nf);
  for (int v = 0; v < nv; v++, k += 12) p[v] = {bef(&b[k]), bef(&b[k + 4]), bef(&b[k + 8])};
  for (int i = 0; i < 3 * nf; i++, k += 4) face[i] = be(&b[k]);
  at.resize(nv); corner.resize(nv); nb.resize(nv); n1.resize(nv); n2.resize(nv); n3.resize(nv); use.resize(nv);
  n.assign(nv, {0, 0, 0}); e1 = e2 = n; dist.resize(nv); dist0.resize(nv);
  curv.assign(nv, 0); K = H = k1 = k2 = curv;
  for (int i = 0; i < 3 * nf; i++) { at[face[i]].push_back(i / 3); corner[face[i]].push_back(i % 3); }
  for (int v = 0; v < nv; v++) {  // §87
    for (size_t j = 0; j < at[v].size(); j++)
      for (int s : {2, 1}) {
        int w = face[3 * at[v][j] + (corner[v][j] + s) % 3];
        if (std::find(nb[v].begin(), nb[v].end(), w) == nb[v].end()) nb[v].push_back(w);
      }
    n1[v] = (int)nb[v].size();
  }
  std::vector<int> mark(nv, -1);
  for (int v = 0; v < nv; v++) {  // §88, three rings
    mark[v] = v;
    for (int w : nb[v]) mark[w] = v;
    int from = 0, to = n1[v];
    for (int ring = 2; ring <= 3; ring++) {
      for (int j = from; j < to; j++) {
        int u = nb[v][j];
        for (int i = 0; i < n1[u]; i++) { int w = nb[u][i]; if (mark[w] != v) mark[w] = v, nb[v].push_back(w); }
      }
      from = to; to = (int)nb[v].size();
      (ring == 2 ? n2 : n3)[v] = to;
    }
  }
  normals(); normals();  // the read's two computations
  return true;
}
// §140: m rings, count[1..m] vertices of each
static void sample(int m, const std::vector<int> &count, int known)
{
  std::vector<int> mark(nv, 0);
  std::vector<f32> d(nv, 0);
  (void)known;
  for (int v = 0; v < nv; v++) {
    int first = n3[v];
    nb[v].resize(first);
    dist0[v].assign(first, 0);
    std::vector<int> all(1, v);
    mark[v] = 1;
    size_t from = 0, to = 1;
    for (int r = 1; r <= m; r++) {
      f32 by = 1.09f;
      for (size_t j = from; j < to; j++) {
        int u = all[j];
        for (int i = 0; i < n1[u]; i++) { int w = nb[u][i]; if (!mark[w]) mark[w] = r, all.push_back(w); }
      }
      from = to; to = all.size();
      for (size_t j = from; j < to; j++) {
        int w = all[j];
        f32 best = 1000000.0f;
        for (int i = 0; i < n1[w]; i++) {
          int u = nb[w][i];
          if (!mark[u] || mark[u] == r) continue;
          f32 q = straight(p[u] - p[w]);
          if (r > 1) q = q / by;
          if (q + d[u] < best) best = q + d[u];
        }
        d[w] = best;
        if (r <= 2) d[w] = straight(p[w] - p[v]);
      }
      for (size_t j = from; j < to; j++) {
        int w = all[j];
        for (int i = 0; i < n1[w]; i++) {
          int u = nb[w][i];
          if (mark[u] != r) continue;
          f32 q = straight(p[u] - p[w]);
          if (r > 1) q = q / by;
          if (d[u] + q < d[w]) d[w] = d[u] + q;
        }
      }
      int want = count[r], found = (int)(to - from);
      if (want <= 0) continue;
      if (found <= want) {
        for (size_t j = from; j < to; j++) nb[v].push_back(all[j]), dist0[v].push_back(d[all[j]]);
        continue;
      }
      std::vector<int> taken;
      f32 least = (f32)(0.9 * 2 * M_PI / want);
      std::vector<char> gone(found, 0);
      for (int k = 0; k < want; k++) {
        int tries = 0, i;
        for (;;) {
          do i = nint(randomNumber(0.0, (f64)found - 1)), draws++; while (gone[i]);
          int w = all[from + i];
          V3 a = p[w] - p[v];
          bool near = false;
          for (int u : taken) {
            V3 b = p[u] - p[v];
            static VECTOR *va = VectorAlloc(3, MATRIX_REAL), *vb = VectorAlloc(3, MATRIX_REAL);
            VECTOR_LOAD(va, a.x, a.y, a.z);
            VECTOR_LOAD(vb, b.x, b.y, b.z);
            f32 g = (f32)Vector3Angle(va, vb);
            tests++;
            if (g < least) { near = true; break; }
          }
          if (++tries > found) { least = least * 0.75f; tries = 0; }
          if (!near || least < EPS) break;
        }
        gone[i] = 1;
        int w = all[from + i];
        taken.push_back(w);
        nb[v].push_back(w);
        dist0[v].push_back(d[w]);
      }
    }
    for (int w : all) mark[w] = 0, d[w] = 0;
    use[v] = (int)nb[v].size();
  }
  // 140.2
  for (int v = 0; v < nv; v++)
    for (int j = 0; j < n3[v]; j++) dist0[v][j] = straight(p[nb[v][j]] - p[v]);
  for (int v = 0; v < nv; v++)
    for (int j = 0; j < use[v]; j++) {
      int w = nb[v][j];
      for (int i = 0; i < use[w]; i++)
        if (nb[w][i] == v) { f32 x = (dist0[w][i] + dist0[v][j]) * 0.5f; dist0[w][i] = dist0[v][j] = x; break; }
    }
}
static V3 cross94(V3 a, V3 b) { return {(b.z * a.y) - (a.z * b.y), (a.z * b.x) - (a.x * b.z), (a.x * b.y) - (a.y * b.x)}; }
static V3 unit94(V3 v) { f32 l = sqrtf((v.y * v.y + v.x * v.x) + v.z * v.z), s = l < EPS ? 1.0f : 1.0f / l; return {v.x * s, v.y * s, s * v.z}; }
static void planes()  // §94
{
  for (int v = 0; v < nv; v++) {
    V3 m = n[v], a = cross94(m, {m.y, m.z, m.x});
    if (sqrtf(((0 + a.x * a.x) + a.y * a.y) + a.z * a.z) < 0.001f) a = cross94(m, {m.y, -m.z, m.x});
    V3 b = {(a.z * m.y) - (a.y * m.z), (m.z * a.x) - (m.x * a.z), (m.x * a.y) - (m.y * a.x)};
    e1[v] = unit94(a);
    e2[v] = unit94(b);
  }
}
static f64 Ktotal;
static void fundamental(f64 pct)  // §103
{
  f64 first = 0;
  if (pct >= 0) {
    normals();  // the metric properties first
    f64 sum = 0, c = 0;
    for (int v = 0; v < nv; v++)
      for (int j = 0; j < use[v]; j++) sum += (f64)straight(p[nb[v][j]] - p[v]), c += 1;
    f64 m = sum / c * 0.25;
    m = m < 1 ? m : 1;
    first = m * m;
  }
  planes();
  Ktotal = 0;
  area.assign(nv, 0);
  for (int f = 0; f < nf; f++) {
    V3 a = p[face[3 * f + 1]] - p[face[3 * f]], b = p[face[3 * f + 2]] - p[face[3 * f]];
    V3 c = {(b.z * a.y) - (a.z * b.y), (a.z * b.x) - (a.x * b.z), (a.x * b.y) - (a.y * b.x)};
    f32 A = sqrtf((c.z * c.z) + ((c.x * c.x) + (c.y * c.y))) * 0.5f;
    for (int j = 0; j < 3; j++) area[face[3 * f + j]] += A;
  }
  for (int v = 0; v < nv; v++) area[v] = (f32)(area[v] / 3.0);
  for (int v = 0; v < nv; v++) {
    if (!use[v]) continue;
    MATRIX *U = MatrixAlloc(use[v], 3, MATRIX_REAL);
    VECTOR *z = VectorAlloc(use[v], MATRIX_REAL);
    f64 thresh = first;
    f32 kmin = 10000, kmax = -10000;
    int r = 0;
    for (int pass = 0; pass < 102; pass++) {
      kmin = 10000; kmax = -10000; r = 0;
      for (int j = 0; j < use[v]; j++) {
        V3 y = p[nb[v][j]] - p[v];
        f64 u = (f64)((e1[v].x * y.x + e1[v].y * y.y) + e1[v].z * y.z), w = (f64)((y.y * e2[v].y + y.x * e2[v].x) + y.z * e2[v].z);
        U->rptr[r + 1][1] = (f32)(u * u);
        U->rptr[r + 1][2] = (f32)((u + u) * w);
        U->rptr[r + 1][3] = (f32)(w * w);
        f32 t = (n[v].x * y.x + n[v].y * y.y) + n[v].z * y.z;
        z->rptr[r + 1][1] = t;
        f32 q = (f32)(w * w + u * u);
        if (!(q < EPS) && (f64)q > thresh) {
          f32 k = t / q;
          if (k > kmax) kmax = k;
          if (k < kmin) kmin = k;
          r++;
        }
      }
      thresh = 0.25 * thresh;
      if (r >= 4) break;
    }
    MATRIX *Ut = MatrixTranspose(U, NULL), *A = MatrixMultiply(Ut, U, NULL);
    f32 cond = MatrixConditionNumber(A);
    MATRIX *I = MatrixSVDInverse(A, NULL);
    f32 a11 = 1, a12 = 0, a21 = 0, a22 = 1, l[2] = {0, 0};
    bool done = false;
    if (I) {
      VECTOR *b = MatrixMultiply(Ut, z, NULL), *c = MatrixMultiply(I, b, NULL);
      f32 c1 = c->rptr[1][1], c2 = c->rptr[2][1], c3 = c->rptr[3][1];
      MATRIX *Q = MatrixAlloc(2, 2, MATRIX_REAL), *E = MatrixAlloc(2, 2, MATRIX_REAL);
      Q->rptr[1][1] = c1 + c1; Q->rptr[1][2] = Q->rptr[2][1] = c2 + c2; Q->rptr[2][2] = c3 + c3;
      if (cond >= 500000) { k1[v] = kmax; k2[v] = kmin; K[v] = k1[v] * k2[v]; H[v] = (k1[v] + k2[v]) * 0.5; done = true; }
      else if (!MatrixEigenSystem(Q, l, E)) { MatrixSVDEigenValues(Q, l); k1[v] = l[0]; k2[v] = l[1]; K[v] = k1[v] * k2[v]; H[v] = (k1[v] + k2[v]) * 0.5; done = true; }
      else { a11 = E->rptr[1][1]; a12 = E->rptr[1][2]; a21 = E->rptr[2][1]; a22 = E->rptr[2][2]; }
      MatrixFree(&b); MatrixFree(&c); MatrixFree(&Q); MatrixFree(&E); MatrixFree(&I);
    }
    if (!done) {
      k1[v] = l[0]; k2[v] = l[1];
      K[v] = k1[v] * k2[v];
      H[v] = (k1[v] + k2[v]) * 0.5;
      Ktotal = ((f64)k1[v] * k2[v]) * area[v] + Ktotal;
      V3 a = e1[v], b = e2[v];
      e1[v] = {b.x * a21 + a.x * a11, a.y * a11 + b.y * a21, a21 * b.z + a11 * a.z};
      e2[v] = {a.x * a12 + b.x * a22, a.y * a12 + b.y * a22, a12 * a.z + a22 * b.z};
    }
    MatrixFree(&U); MatrixFree(&Ut); MatrixFree(&A); VectorFree(&z);
  }
  if (pct < 0) return;
  // 103.6
  f64 lo1 = 1000, hi1 = -1000, lo2 = 1000, hi2 = -1000;
  for (int v = 0; v < nv; v++) {
    if (k1[v] < lo1) lo1 = k1[v];
    if (k1[v] > hi1) hi1 = k1[v];
    if (k2[v] < lo2) lo2 = k2[v];
    if (k2[v] > hi2) hi2 = k2[v];
  }
  f64 s1 = 999 / (hi1 - lo1), s2 = 999 / (hi2 - lo2), top[2], low[2];
  HISTOGRAM *h[2] = {HISTOalloc(1000), HISTOalloc(1000)};
  for (int v = 0; v < nv; v++) h[0]->counts[nint((k1[v] - lo1) * s1)]++, h[1]->counts[nint((k2[v] - lo2) * s2)]++;
  for (int i = 0; i < 2; i++) {
    f64 s = i ? s2 : s1, lo = i ? lo2 : lo1;
    h[i]->bin_size = (f32)(1 / s);
    for (int b = 0; b < 1000; b++) h[i]->bins[b] = (f32)(b / s + lo);
    HISTOmakePDF(h[i], h[i]);
    int z = HISTOfindHighestPeakInRegion(h[i], 0, 1000), b;
    f64 T = 0, c = 0;
    for (b = z; b < 1000; b++) T += h[i]->counts[b];
    for (b = z; b < 999; b++) { c += h[i]->counts[b]; if (c > T * pct) break; }
    top[i] = h[i]->bins[b < 999 ? b : 998];
    T = c = 0;
    for (b = z; b > 0; b--) T += h[i]->counts[b];
    for (b = z; b > 0; b--) { c += h[i]->counts[b]; if (c > T * pct) break; }
    low[i] = h[i]->bins[b];
  }
  int clipped = 0;
  for (int v = 0; v < nv; v++) {
    if (k1[v] > top[0]) k1[v] = top[0], clipped++;
    if (k2[v] > top[1]) k2[v] = top[1], clipped++;
    if (k1[v] < low[0]) k1[v] = low[0], clipped++;
    if (k2[v] < low[1]) k2[v] = low[1], clipped++;
    K[v] = k1[v] * k2[v];
    H[v] = (k1[v] + k2[v]) * 0.5;
  }
  fprintf(stderr, "%d vertices thresholded to be in k1 ~ [%2.2f %2.2f], k2 ~ [%2.2f %2.2f]\n", clipped, low[0], top[0], low[1], top[1]);
}
static void clip(f32 share)  // §94, MRIShistoThresholdCurvature
{
  f64 lo = 1000, hi = -1000, pct = share;
  for (f32 c : curv) { if (c < lo) lo = c; if (c > hi) hi = c; }
  f64 s = 999 / (hi - lo), T = 0, c = 0, top, low;
  HISTOGRAM *h = HISTOalloc(1000);
  h->bin_size = (f32)(1 / s);
  for (int b = 0; b < 1000; b++) h->bins[b] = (f32)(b / s + lo);
  for (f32 x : curv) h->counts[nint(s * (x - lo))]++;
  HISTOmakePDF(h, h);
  int z = HISTOfindHighestPeakInRegion(h, 0, 1000), b;
  for (b = z; b < 1000; b++) T += h->counts[b];
  for (b = z; b < 999; b++) { c += h->counts[b]; if (c > pct * T) break; }
  top = h->bins[b < 999 ? b : 998];
  T = c = 0;
  for (b = z; b > 0; b--) T += h->counts[b];
  for (b = z; b > 0; b--) { c += h->counts[b]; if (c > pct * T) break; }
  low = h->bins[b];
  int clipped = 0;
  for (f32 &x : curv) { if (x > top) x = top, clipped++; if (x < low) x = low, clipped++; }
  fprintf(stderr, "%d vertices thresholded to be in [%2.2f %2.2f]\n", clipped, low, top);
}
static void average(int times)  // §116
{
  std::vector<f32> to(nv);
  while (times-- > 0) {
    for (int v = 0; v < nv; v++) {
      f32 s = curv[v], c = 0;
      for (int j = 0; j < n1[v]; j++) s = s + curv[nb[v][j]], c = c + 1;
      to[v] = s / (c + 1);
    }
    curv = to;
  }
}
static void normalise()  // §22, the mean's
{
  f64 m = 0, s = 0;
  for (f32 c : curv) m += c;
  m /= nv;
  for (f32 c : curv) s += (c - m) * (c - m);
  s = sqrt(s / nv);
  fprintf(stderr, "curvature mean = %2.3f, std = %2.3f\n", m, s);
  for (f32 &c : curv) c = (f32)((c - m) / s);
}
static void write(const char *name, const void *data, size_t bytes)
{
  FILE *fp = fopen(name, "wb");
  fwrite(data, 1, bytes, fp);
  fclose(fp);
}
#ifndef NO_CURVATURE_MAIN
static uint64_t fnv(const std::string &s)
{
  uint64_t h = 14695981039346656037ull;
  for (unsigned char c : s) h = (h ^ c) * 1099511628211ull;
  return h;
}
int main(int argc, char **argv)
{
  std::string what = argc > 1 ? argv[1] : "";
  if (what == "smooth" && argc == 5) {  // §18 between the read and the write
    int times = atoi(argv[2]);
    if (!read_surface(argv[3])) return 1;
    std::vector<V3> to(nv);
    normals();  // the program's own metric properties
    while (times-- > 0) {
      for (int v = 0; v < nv; v++) {
        V3 s = p[v];
        for (int j = 0; j < n1[v]; j++) { V3 q = p[nb[v][j]]; s = {s.x + q.x, s.y + q.y, s.z + q.z}; }
        f32 c = (f32)(n1[v] + 1);
        to[v] = {s.x / c, s.y / c, s.z / c};
      }
      p = to;
    }
    normals();
    write(argv[4], p.data(), 12 * (size_t)nv);
    return 0;
  }
  if (what == "curvature" && argc >= 6) {
    bool inflated = std::string(argv[2]) == "inflated";
    if (!read_surface(argv[3])) return 1;
    setRandomSeed(argc > 6 ? atol(argv[6]) : 1234);
    use = n2;
    if (inflated) sample(10, std::vector<int>(11, 10), 3);
    if (inflated) fprintf(stderr, "%ld draws, %ld angles\n", draws, tests);
    fundamental(inflated ? 0.999 : -1);
    fprintf(stderr, "total integrated curvature = %2.3f*4pi (%2.3f) --> %d handles\n", (f32)(Ktotal / (4 * M_PI)), (f32)Ktotal, nint(1 - Ktotal / (4 * M_PI)));
    f64 ici = 0, fi = 0, var = 0;  // §102.4, §97's total variation
    for (int v = 0; v < nv; v++) {
      if (K[v] > 0) ici = (f64)(K[v] * area[v]) + ici;
      f32 a = fabsf(k1[v]), b = fabsf(k2[v]), d = k1[v] * k1[v] + k2[v] * k2[v];
      fi = (f64)((area[v] * a) * (a - b)) + fi;
      var += d * area[v];
    }
    fprintf(stderr, "ICI = %2.1f, FI = %2.1f, variation=%2.3f\n", ici / (4 * M_PI), fi / (4 * M_PI), var);
    for (int i = 0; i < 2; i++) {
      curv = i ? H : K;
      if (inflated) { clip((f32)0.999); average(5); normalise(); }
      write(argv[4 + i], curv.data(), 4 * (size_t)nv);
    }
    return 0;
  }
  if (what == "lists" && argc == 6) {
    int m = atoi(argv[3]);
    if (!read_surface(argv[5])) return 1;
    setRandomSeed(1234);
    sample(m, std::vector<int>(m + 1, atoi(argv[4])), atoi(argv[2]));
    std::string c, l, o;
    for (int v = 0; v < nv; v++) {
      c.append((const char *)&use[v], 4);
      l.append((const char *)nb[v].data(), 4 * nb[v].size());
      o.append((const char *)dist0[v].data(), 4 * dist0[v].size());
    }
    for (const std::string &s : {c, l, o}) printf("h%zu:%016lx\n", s.size(), (unsigned long)fnv(s));
    return 0;
  }
  return 2;
}
#endif
