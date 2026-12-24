// SPDX-License-Identifier: Apache-2.0
// A model of mris_inflate's method (recon-all's two calls) written by the spec writer from specs/mris_inflate.md, specs/freesurfer-surfio.md
// and specs/freesurfer-mris-inflate.md alone, to check those texts. CLOSED to the clean room (README.md). Plain loops, one thread;
// every operation in the type the text names. Build: g++ -O2 -ffp-contract=off -o model model.cpp
//   model <input surface> <output positions> <sulcal depth or -> [variant]
// The outputs are raw little-endian floats (x y z per vertex; one per vertex). Variants change one thing the text calls FREE.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
typedef float f32;
typedef double f64;
struct V3 { f32 x, y, z; };
static V3 operator-(V3 a, V3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static std::vector<V3> p, n, o, d;            // positions, normals, previous steps, gradients
static std::vector<int> face;                 // three a face
static std::vector<std::vector<int>> at, corner, nb;  // faces round a vertex, its place in each; neighbours, by hops
static std::vector<int> n1, n2;               // neighbours at one hop, at one or two
static std::vector<std::vector<f32>> dist, dist0;
static std::vector<f32> curv, farea;
static f32 total, orig_area, avg_nbrs;
static std::string variant;
static int nv, nf;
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
static void distances(std::vector<std::vector<f32>> &D, int hops)  // §20
{
  for (int v = 0; v < nv; v++) {
    int m = hops == 1 ? n1[v] : n2[v];
    D[v].resize(m);
    for (int j = 0; j < m; j++) { V3 q = p[v] - p[nb[v][j]]; D[v][j] = sqrtf(q.z * q.z + (q.y * q.y + q.x * q.x)); }
  }
}
static void metric(int hops)  // §38 to §41 for a surface of kind 0
{
  normals();
  distances(dist, hops);
  for (int f = 0; f < nf; f++) {
    V3 a = p[face[3 * f + 1]] - p[face[3 * f]], b = p[face[3 * f + 2]] - p[face[3 * f]];
    V3 c = {(b.z * a.y) - (a.z * b.y), (a.z * b.x) - (a.x * b.z), (a.x * b.y) - (a.y * b.x)};
    farea[f] = sqrtf((c.z * c.z) + ((c.x * c.x) + (c.y * c.y))) * 0.5f;
  }
  f64 sum = 0;
  int m = nf < 128 ? nf : 128;
  for (int k = 0, i = 0, left = nf; k < m; k++) {
    int c = left / (m - k);
    f64 s = 0;
    for (int j = 0; j < c; j++) s += farea[i + j];
    i += c; left -= c; sum += s;
  }
  total = (f32)sum;
}
static void box(V3 &lo, V3 &hi)
{
  lo = {10000, 10000, 10000}; hi = {-10000, -10000, -10000};
  for (V3 q : p) {
    if (q.x > hi.x) hi.x = q.x;
    if (q.x < lo.x) lo.x = q.x;
    if (q.y > hi.y) hi.y = q.y;
    if (q.y < lo.y) lo.y = q.y;
    if (q.z > hi.z) hi.z = q.z;
    if (q.z < lo.z) lo.z = q.z;
  }
}
static V3 middle() { V3 lo, hi; box(lo, hi); return {0.5f * (lo.x + hi.x), 0.5f * (lo.y + hi.y), 0.5f * (lo.z + hi.z)}; }
static void rescale(int hops)  // §45's scaling to the original area, §16's anisotropic scale
{
  f32 k = (f32)sqrt((f64)(orig_area / (total + 0.0f)));
  V3 c = middle();
  if (k != 1)
    for (V3 &q : p) q = {((q.x - c.x) * k) + c.x, ((q.y - c.y) * k) + c.y, ((q.z - c.z) * k) + c.z};
  metric(hops);
}
static f64 rms()  // the height H
{
  f64 S = 0;
  int64_t c = 0;
  for (int v = 0; v < nv; v++)
    for (size_t j = 0; j < dist[v].size(); j++) {
      V3 y = p[nb[v][j]] - p[v];
      f64 x = y.x, w = y.y, z = y.z, D = (x * x + w * w) + z * z;
      if (fabs(D) < 1.1920928955078125e-07) continue;
      f64 t = x * n[v].x + w * n[v].y + z * n[v].z;
      S = t * t / D + S;
      c++;
    }
  return sqrt(S / (f64)c);
}
int main(int argc, char **argv)
{
  if (argc < 4) return 2;
  if (argc > 4) variant = argv[4];
  FILE *fp = fopen(argv[1], "rb");
  if (!fp) return 1;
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
  at.resize(nv); corner.resize(nv); nb.resize(nv); n1.resize(nv); n2.resize(nv);
  n.assign(nv, {0, 0, 0}); o = d = n; dist.resize(nv); dist0.resize(nv); curv.assign(nv, 0); farea.assign(nf, 0);
  for (int i = 0; i < 3 * nf; i++) { at[face[i]].push_back(i / 3); corner[face[i]].push_back(i % 3); }
  for (int v = 0; v < nv; v++) {  // §87: the vertex before, then the one after, face by face
    for (size_t j = 0; j < at[v].size(); j++)
      for (int s : {2, 1}) {
        int w = face[3 * at[v][j] + (corner[v][j] + s) % 3];
        bool there = false;
        for (int u : nb[v]) there |= u == w;
        if (!there) nb[v].push_back(w);
      }
    n1[v] = (int)nb[v].size();
  }
  std::vector<int> mark(nv, -1);
  int64_t all = 0;
  for (int v = 0; v < nv; v++) {  // §88
    mark[v] = v;
    for (int w : nb[v]) mark[w] = v;
    std::vector<int> more;
    for (int j = 0; j < n1[v]; j++)
      for (int i = 0; i < n1[nb[v][j]]; i++) { int w = nb[nb[v][j]][i]; if (mark[w] != v) mark[w] = v, more.push_back(w); }
    n2[v] = n1[v] + (int)more.size();
    nb[v].insert(nb[v].end(), more.begin(), more.end());
    all += n2[v];
  }
  normals(); metric(1);             // the read's two computations
  avg_nbrs = (f32)all / (f32)nv;    // §88: two rings in use
  distances(dist, 2);
  normals();                        // §2
  orig_area = total;                // stored
  rescale(2);                       // a scale of 1
  distances(dist0, 2);              // §3 item 2
  f64 H = rms();
  std::vector<V3> g(nv);
  int t = 0;
  bool end = false;
  for (int a = 16;; a /= 2) {
    f32 w = (f32)(0.1f * sqrt((f64)a));
    for (int step = 0; step < 10 && !end; step++, t++) {
      f32 s = sqrtf(orig_area / (total - 0.0f));
      f32 r = 1 / avg_nbrs;
      for (int v = 0; v < nv; v++) {  // the distance term
        d[v] = {0, 0, 0};
        if (w == 0) continue;
        V3 e = {0, 0, 0}, m = n[v];
        for (size_t j = 0; j < dist[v].size(); j++) {
          f32 q = dist[v][j] - dist0[v][j] / s;
          V3 y = p[nb[v][j]] - p[v];
          f32 l2 = (y.x * y.x + y.y * y.y) + y.z * y.z;
          if (l2 == 0) continue;
          f32 l = sqrtf(l2);
          l = fabsf(l) < 1.1920928955078125e-07f ? 1 : 1 / l;
          y = {y.x * l, y.y * l, y.z * l};
          y = {y.x * q, y.y * q, y.z * q};
          e = {y.x + e.x, y.y + e.y, y.z + e.z};
        }
        e = {e.x * r, e.y * r, e.z * r};
        f32 c = (m.x * e.x + m.y * e.y) + m.z * e.z;
        e = {e.x + m.x * -c, e.y + m.y * -c, e.z + m.z * -c};
        d[v] = {d[v].x + w * e.x, d[v].y + w * e.y, d[v].z + w * e.z};
      }
      for (int i = 0; i < a; i++) {  // §104.1
        for (int v = 0; v < nv; v++) {
          V3 q = d[v];
          for (int j = 0; j < n1[v]; j++) { V3 y = d[nb[v][j]]; q = {q.x + y.x, q.y + y.y, q.z + y.z}; }
          f32 c = 1.0f / (f32)(n1[v] + 1);
          g[v] = {q.x * c, q.y * c, q.z * c};
        }
        d.swap(g);
      }
      f32 ks = sqrtf(orig_area / total);
      f64 dot = 0;
      for (int v = 0; v < nv; v++) {  // the normalized spring term, weight 1
        if (!n1[v]) continue;
        V3 q = {0, 0, 0};
        for (int j = 0; j < n1[v]; j++) { V3 y = p[nb[v][j]] - p[v]; q = {q.x + y.x, q.y + y.y, q.z + y.z}; }
        f32 c = ks / (f32)n1[v];
        q = {q.x * c, q.y * c, q.z * c};
        dot += 1.0 * (f64)((n[v].x * q.x + n[v].y * q.y) + n[v].z * q.z);
        d[v] = {(f32)((f64)d[v].x + 1.0 * q.x), (f32)((f64)d[v].y + 1.0 * q.y), (f32)((f64)d[v].z + 1.0 * q.z)};
      }
      f32 m = (f32)(dot / (f64)nv);
      for (int v = 0; v < nv; v++) d[v] = {d[v].x - m * n[v].x, d[v].y - m * n[v].y, d[v].z - m * n[v].z};
      for (int v = 0; v < nv; v++) {  // the momentum step
        const f64 D = variant == "double" ? 0.9 : (f64)0.9f;  // the time step is a float
        const f32 mom = 0.9f;
        V3 q = {(f32)(D * d[v].x + (f64)(mom * o[v].x)), (f32)(D * d[v].y + (f64)(mom * o[v].y)), (f32)(D * d[v].z + (f64)(mom * o[v].z))};
        f64 l = sqrtf((q.x * q.x + q.y * q.y) + q.z * q.z);
        if (l > 1.0) { l = 1.0 / l; q = {(f32)(q.x * l), (f32)(q.y * l), (f32)(q.z * l)}; }
        o[v] = q;
        p[v] = {p[v].x + q.x, p[v].y + q.y, p[v].z + q.z};
        curv[v] = curv[v] + ((q.x * n[v].x + q.y * n[v].y) + q.z * n[v].z);
      }
      metric(2);
      H = rms();
      if ((t + 1) % 5 == 0) printf("step %03d: RMS=%2.3f (target=%2.3f)\n", t + 1, H, 0.015);
      end = H < 0.015f;
    }
    if (end || a == 0) break;
  }
  V3 c = middle();  // §6
  for (V3 &q : p) q = {q.x + (0 - c.x), q.y + (0 - c.y), q.z + (0 - c.z)};
  rescale(2);
  fp = fopen(argv[2], "wb");
  fwrite(p.data(), 12, nv, fp);
  fclose(fp);
  if (strcmp(argv[3], "-")) {
    f64 mean = 0;  // §22
    for (int v = 0; v < nv; v++) mean += curv[v];
    mean /= (f64)nv;
    for (f32 &x : curv) x = (f32)(x - mean);
    fp = fopen(argv[3], "wb");
    fwrite(curv.data(), 4, nv, fp);
    fclose(fp);
  }
}
