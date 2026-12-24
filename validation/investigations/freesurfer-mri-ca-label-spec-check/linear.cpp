// SPDX-License-Identifier: Apache-2.0
// The renormalisation with a linear transform (mri_ca_label -align <image> <affine>), written from the text of
// specs/freesurfer-mri-ca-register.md §4.9 and §4.9a by that text's own writer (README.md: closed to the clean room).
//
//   linear <folder> <atlas.gca> [<scale>]
//
// The folder holds norm.u8 (raw, x fastest), dims.txt (width height depth), affine.txt (sixteen numbers, image voxel to
// atlas voxel, row by row) and grid.txt (sixteen numbers: the image's voxel-to-RAS matrix). Prints what FreeSurfer prints from
// "renormalizing input #0" to the last structure. Built with the unit oracle's compiler (../freesurfer-volume-probe/build.sh):
// the 13 x 13 inverse is ITK 4.13.2's vnl_qr<float>. With a third argument the lateral ventricles first take the start of
// specs/mri_ca_label.md §5.18 (-bigventricles); the distance transform and Powell's method are then FreeSurfer's own functions,
// called by name (their texts: specs/freesurfer-filter.md §6, specs/freesurfer-maths.md §13); the argument is
// the factor of the first distances: 1, or 0 for the official program's (FS-1804).
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <string>
#include <vector>

#include <vnl/algo/vnl_determinant.h>
#include <vnl/algo/vnl_qr.h>
#include <vnl/vnl_det.h>
#include <vnl/vnl_inverse.h>
#include <vnl/vnl_matrix.h>
#include <vnl/vnl_matrix_fixed.h>

#include "mri.h"
#include "numerics.h"
#undef far
#undef near
const char *Progname = "linear";

struct Class { int label; float mean; };
struct Node { std::vector<Class> c; };
struct Point { int total; std::vector<std::pair<int, float>> l; };
static int clamp(int v, int lo, int hi) { return v < lo ? lo : v > hi ? hi : v; }
static int NX, NY, NZ, PX, PY, PZ, W, H, D;
static std::vector<Node> nodes;
static std::vector<Point> points;
static std::vector<unsigned char> slurp(const std::string &f) {
  std::vector<unsigned char> b; FILE *p = fopen(f.c_str(), "rb"); if (!p) exit(3);
  fseek(p, 0, SEEK_END); b.resize(ftell(p)); rewind(p); if (fread(b.data(), 1, b.size(), p) != b.size()) exit(3); fclose(p); return b;
}
static void read_atlas(const char *f) {
  std::vector<unsigned char> b = slurp(f); size_t at = 0;
  auto i4 = [&] { uint32_t v = (uint32_t)b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3]; at += 4; return (int)v; };
  auto f4 = [&] { int v = i4(); float x; memcpy(&x, &v, 4); return x; };
  f4(); f4(); f4(); PX = i4(); PY = i4(); PZ = i4(); NX = i4(); NY = i4(); NZ = i4(); i4(); i4();
  nodes.resize((size_t)NX * NY * NZ); points.resize((size_t)PX * PY * PZ);
  for (Node &n : nodes) { int k = i4(); i4(); n.c.resize(k); for (Class &c : n.c) { c.label = i4(); c.mean = f4(); f4(); for (int s = 0; s < 6; s++) { int m = i4(); at += 8 * (size_t)m; } } }
  for (Point &p : points) { int k = i4(); p.total = i4(); for (int j = 0; j < k; j++) { int l = i4(); p.l.push_back({l, f4()}); } }
}
static float prior_at(int x, int y, int z, int l) {  // a label's prior at a node's own prior point
  const Point &pt = points[((size_t)2 * x * PY + 2 * y) * PZ + 2 * z]; float pr = pt.total > 0 ? 0.1f / pt.total : 1e-10f;
  for (auto &q : pt.l) if (q.first == l) pr = std::fabs((double)q.second) < 1e-15 ? 1e-10f : q.second;
  return pr;
}
static void smooth_means() {  // specs/mri_ca_label.md §4.2 item 2, once
  std::vector<Node> out = nodes;
  for (int x = 0; x < NX; x++) for (int y = 0; y < NY; y++) for (int z = 0; z < NZ; z++) for (Class &c : out[((size_t)x * NY + y) * NZ + z].c) {
    if (!c.label) continue;
    double w = 0, m = 0;
    for (int a = std::max(0, x - 1); a <= std::min(NX - 1, x + 1); a++) for (int b = std::max(0, y - 1); b <= std::min(NY - 1, y + 1); b++) for (int d = std::max(0, z - 1); d <= std::min(NZ - 1, z + 1); d++)
      for (const Class &k : nodes[((size_t)a * NY + b) * NZ + d].c) if (k.label == c.label) { float p = prior_at(a, b, d, c.label), q = p * k.mean; w += p; m += q; }
    if (std::fabs(w) >= 1e-15) c.mean = m / w;
  }
  nodes = out;
}
typedef std::vector<uint8_t> Bytes;
static size_t vox(int x, int y, int z) { return ((size_t)z * H + y) * W + x; }
static uint8_t byte(double v) { v = std::min(255.0, std::max(0.0, v)); return (uint8_t)(int)(v + 0.5); }
struct M4 { float m[4][4]; };
static M4 times(const M4 &a, const M4 &b) {
  M4 r; for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) { float s = 0; for (int k = 0; k < 4; k++) { float p = a.m[i][k] * b.m[k][j]; s = s + p; } r.m[i][j] = s; } return r;
}
static M4 inverse(const M4 &a) { vnl_matrix_fixed<float, 4, 4> v(&a.m[0][0]); M4 r; vnl_inverse(v).copy_out(&r.m[0][0]); return r; }
static void through(const M4 &m, float x, float y, float z, double *out) {
  float v[4] = {x, y, z, 1}; for (int i = 0; i < 3; i++) { float s = 0; for (int k = 0; k < 4; k++) { float p = m.m[i][k] * v[k]; s = s + p; } out[i] = s; }
}
static double line(const Bytes &v, double x, double y, double z) {  // straight lines between voxels
  auto clip = [](double c, int n) { if (c >= n) c = n - 1.0; if (c < 0) c = 0; return c; };
  double r[3] = {std::rint(x), std::rint(y), std::rint(z)}; int n[3] = {W, H, D}; double c[3] = {x, y, z};
  for (int i = 0; i < 3; i++) if (!(c[i] >= 0 && c[i] <= n[i] - 1) && !(r[i] >= 0 && r[i] < n[i])) return 0;
  x = clip(x, W); y = clip(y, H); z = clip(z, D);
  int a = (int)x, b = (int)y, k = (int)z, A = std::min(W - 1, a + 1), B = std::min(H - 1, b + 1), K = std::min(D - 1, k + 1);
  double p = x - a, q = y - b, s = z - k, P = 1 - p, Q = 1 - q, S = 1 - s;
  return P * Q * S * v[vox(a, b, k)] + P * Q * s * v[vox(a, b, K)] + P * q * S * v[vox(a, B, k)] + P * q * s * v[vox(a, B, K)] + p * Q * S * v[vox(A, b, k)] + p * Q * s * v[vox(A, b, K)] + p * q * S * v[vox(A, B, k)] + p * q * s * v[vox(A, B, K)];
}
static Bytes erode(const Bytes &v) {  // the smallest of the 27, axis by axis
  Bytes a = v, b(v.size());
  for (int axis = 0; axis < 3; axis++) {
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      uint8_t m = 255; for (int d = -1; d <= 1; d++) m = std::min(m, a[vox(axis == 0 ? clamp(x + d, 0, W - 1) : x, axis == 1 ? clamp(y + d, 0, H - 1) : y, axis == 2 ? clamp(z + d, 0, D - 1) : z)]);
      b[vox(x, y, z)] = m; }
    std::swap(a, b); }
  return a;
}
// where each voxel falls: its prior point's most probable label and its prior, and that label's class at its node
struct Place { bool in; int label; double prior; bool has; float mean; };
static std::vector<Place> place;
static std::vector<int> any;  // the number of labels of the prior point
static void locate(const M4 &L) {
  place.resize((size_t)W * H * D); any.assign(place.size(), 0);
  for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
    double t[3]; for (int i = 0; i < 3; i++) { float a = L.m[i][0] * (float)x, b = L.m[i][1] * (float)y, c = L.m[i][2] * (float)z; a = a + b; a = a + c; t[i] = a + L.m[i][3]; }
    int e[3] = {PX, PY, PZ}, p[3]; Place &q = place[vox(x, y, z)]; q = {true, 0, 0, false, 0};
    for (int i = 0; i < 3; i++) { double v = t[i] / 2; p[i] = (int)(v < 0 ? v - 0.5 : v + 0.5); if (p[i] < 0 || p[i] >= e[i]) q.in = false; p[i] = clamp(p[i], 0, e[i] - 1); }
    const Point &pt = points[((size_t)p[0] * PY + p[1]) * PZ + p[2]]; any[vox(x, y, z)] = pt.l.size(); if (pt.l.empty()) continue;
    q.label = pt.l[0].first; q.prior = pt.l[0].second;
    for (auto &l : pt.l) if (l.second >= q.prior) q.prior = l.second, q.label = l.first;
    for (const Class &c : nodes[((size_t)(p[0] / 2) * NY + p[1] / 2) * NZ + p[2] / 2].c) if (c.label == q.label) q.has = true, q.mean = c.mean;
  }
}
static void structure(Bytes &v, Bytes *labels, int l, int border) {
  for (size_t i = 0; i < v.size(); i++) {
    const Place &p = place[i];
    if (!p.in) { v[i] = 0; continue; }
    if (!any[i]) continue;
    if (p.label != l) { if (labels) (*labels)[i] = 0; v[i] = 0; continue; }
    if (!p.has) continue;
    if (labels) (*labels)[i] = l;
    v[i] = byte(p.mean);
  }
  if (border <= 0) return;
  Bytes near = v;  // the largest within the border's window
  for (int axis = 0; axis < 3; axis++) { Bytes b(v.size());
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      uint8_t m = 0; for (int d = -border; d <= border; d++) m = std::max(m, near[vox(axis == 0 ? clamp(x + d, 0, W - 1) : x, axis == 1 ? clamp(y + d, 0, H - 1) : y, axis == 2 ? clamp(z + d, 0, D - 1) : z)]);
      b[vox(x, y, z)] = m; }
    near = b; }
  Bytes out = v;
  for (size_t i = 0; i < v.size(); i++) if (!v[i] && near[i] && place[i].in && any[i] && place[i].has && place[i].prior >= 0.25) { if (labels) (*labels)[i] = place[i].label; out[i] = byte(place[i].mean); }
  v = out;
}
static void linear_search(const Bytes &s, const Bytes &image, M4 &m) {
  int top = *std::max_element(image.begin(), image.end());
  struct V { int x, y, z; }; std::vector<V> list; int lo[3] = {W, H, D}, hi[3] = {0, 0, 0}, e[3] = {W, H, D};
  for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) { int v = s[vox(x, y, z)]; if (v < 1 || v > top + 1) continue; list.push_back({x, y, z}); int c[3] = {x, y, z}; for (int i = 0; i < 3; i++) lo[i] = std::min(lo[i], c[i]), hi[i] = std::max(hi[i], c[i]); }
  for (int i = 0; i < 3; i++) { if (lo[i] > 0) lo[i]--; if (hi[i] < e[i] - 1) hi[i]++; }
  Bytes moved = image; float n = list.size();
  for (int round = 1; round <= 30; round++) {
    for (int z = lo[2]; z <= hi[2]; z++) for (int y = lo[1]; y <= hi[1]; y++) for (int x = lo[0]; x <= hi[0]; x++) {
      double p[3]; through(m, x, y, z, p);
      bool out = p[0] < 0 || p[0] >= W - 1 || p[1] < 0 || p[1] >= H - 1 || p[2] < 0 || p[2] >= D - 1;
      moved[vox(x, y, z)] = byte((float)(out ? 0 : line(image, p[0], p[1], p[2]))); }
    static float A[13][13], b[13]; memset(A, 0, sizeof A); memset(b, 0, sizeof b);
    for (V v : list) {
      auto at = [&](int x, int y, int z) { return (double)s[vox(x, y, z)]; };
      double d1 = at(v.x, v.y, v.z), d2 = moved[vox(v.x, v.y, v.z)], X = v.x, Y = v.y, Z = v.z;
      double fx = (at(v.x + 1, v.y, v.z) - at(v.x - 1, v.y, v.z)) * 0.5, fy = (at(v.x, v.y + 1, v.z) - at(v.x, v.y - 1, v.z)) * 0.5, fz = (at(v.x, v.y, v.z + 1) - at(v.x, v.y, v.z - 1)) * 0.5;
      double c[13] = {X * fx, Y * fx, Z * fx, X * fy, Y * fy, Z * fy, X * fz, Y * fz, Z * fz, fx, fy, fz, -d1};
      double k = (d1 - d2) - d1 + X * fx + Y * fy + Z * fz;
      for (int i = 0; i < 13; i++) { b[i] = (float)(b[i] + c[i] * k); for (int j = 0; j < 13; j++) A[i][j] = (float)(A[i][j] + c[i] * c[j]); }
    }
    for (int i = 0; i < 13; i++) { b[i] /= n; for (int j = 0; j < 13; j++) A[i][j] /= n; }
    vnl_matrix<float> a(&A[0][0], 13, 13); float u[13] = {0}; bool good = true;
    vnl_qr<float> qr(a);
    if (vnl_determinant(a) == 0.0f) good = false;
    else { vnl_matrix<float> inv = qr.inverse(); for (int i = 0; i < 13; i++) for (int j = 0; j < 13; j++) { if (!std::isfinite(inv(i, j))) good = false; float p = inv(i, j) * b[j]; u[i] = u[i] + p; } }
    if (!good) for (int i = 0; i < 13; i++) u[i] = i == 0 || i == 4 || i == 8 || i == 12;
    M4 step = {{{u[0], u[1], u[2], u[9]}, {u[3], u[4], u[5], u[10]}, {u[6], u[7], u[8], u[11]}, {0, 0, 0, 1}}};
    m = times(m, step);
    float far = 0; for (int i = 0; i < 3; i++) { float q = u[3 * i] * 128 + u[3 * i + 1] * 128; q = q + u[3 * i + 2] * 128; q = q + u[9 + i]; q = q - 128; far = far + q * q; }
    if (far < 0.01) { printf("final contrast scaling = %2.2f\n", u[12]); break; }
  }
}

// ---------------------------------------------------------------- the ventricles' own start (specs/mri_ca_label.md §5.18)
typedef std::vector<float> Floats;
static MRI *to_mri(const Bytes &v) { MRI *m = MRIalloc(W, H, D, MRI_UCHAR); for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) MRIvox(m, x, y, z) = v[vox(x, y, z)]; return m; }
static Floats signed_distance(const Bytes &v) {
  MRI *m = to_mri(v), *d = MRIdistanceTransform(m, NULL, 1, W, DTRANS_MODE_SIGNED, NULL); Floats f(v.size());
  for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) f[vox(x, y, z)] = MRIgetVoxVal(d, x, y, z, 0);
  MRIfree(&m); MRIfree(&d); return f;
}
template <class T> static double between(const std::vector<T> &v, double x, double y, double z) {  // trilinear, inside the volume
  int a = (int)x, b = (int)y, k = (int)z, A = std::min(W - 1, a + 1), B = std::min(H - 1, b + 1), K = std::min(D - 1, k + 1);
  double p = x - a, q = y - b, s = z - k, P = 1 - p, Q = 1 - q, S = 1 - s;
  return P * Q * S * v[vox(a, b, k)] + P * Q * s * v[vox(a, b, K)] + P * q * S * v[vox(a, B, k)] + P * q * s * v[vox(a, B, K)] + p * Q * S * v[vox(A, b, k)] + p * Q * s * v[vox(A, b, K)] + p * q * S * v[vox(A, B, k)] + p * q * s * v[vox(A, B, K)];
}
struct Voxel { int x, y, z; };
static std::vector<Voxel> inside(const Bytes &v, int top) { std::vector<Voxel> l; for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) { int k = v[vox(x, y, z)]; if (k >= 1 && k <= top) l.push_back({x, y, z}); } return l; }
template <class A, class B> static double apart(const std::vector<Voxel> &ls, const std::vector<A> &s, const std::vector<Voxel> &lt, const std::vector<B> &t, const M4 &m, float scale, bool both) {
  double sum = 0; auto cut = [](double v, int n) { return v < 0 ? 0 : v >= n - 1 ? n - 1 : v; };
  auto add = [&](const std::vector<Voxel> &l, const M4 &way, bool forth) { for (const Voxel &v : l) { double q[3]; through(way, v.x, v.y, v.z, q); double x = cut(q[0], W), y = cut(q[1], H), z = cut(q[2], D);
    double e = forth ? scale * (double)s[vox(v.x, v.y, v.z)] - between(t, x, y, z) : (double)t[vox(v.x, v.y, v.z)] - between(s, x, y, z); sum += e * e; } };
  add(ls, m, true); if (both) add(lt, inverse(m), false);
  return std::sqrt(sum / (double)(ls.size() + lt.size()));
}
static M4 turn(int axis, float a) { float c = std::cos(a), s = std::sin(a); M4 r = {{{1, 0, 0, 0}, {0, 1, 0, 0}, {0, 0, 1, 0}, {0, 0, 0, 1}}};
  if (axis == 0) r.m[1][1] = c, r.m[1][2] = s, r.m[2][1] = -s, r.m[2][2] = c; if (axis == 1) r.m[0][0] = c, r.m[0][2] = -s, r.m[2][0] = s, r.m[2][2] = c; if (axis == 2) r.m[0][0] = c, r.m[0][1] = s, r.m[1][0] = -s, r.m[1][1] = c; return r; }
static const M4 ONE = {{{1, 0, 0, 0}, {0, 1, 0, 0}, {0, 0, 1, 0}, {0, 0, 0, 1}}};
static std::vector<double> values(float lo, float hi, float step) { std::vector<double> v; for (double x = lo; x <= hi; x += (double)step) v.push_back(x); return v; }
static void grid_search(const Bytes &s, const Bytes &image, M4 &L, float turn_by, float lo, float hi, float shift, int scales, int divisions) {
  std::vector<Voxel> ls = inside(s, *std::max_element(s.begin(), s.end()) + 1), lt = inside(image, *std::max_element(image.begin(), image.end()) + 1);
  double c[3] = {0, 0, 0}, w = 0; for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) { double v = s[vox(x, y, z)]; w += v; c[0] += v * x; c[1] += v * y; c[2] += v * z; }
  M4 O = ONE, I = ONE; for (int i = 0; i < 3; i++) O.m[i][3] = c[i] / w, I.m[i][3] = -O.m[i][3];
  auto about = [&](const M4 &a) { return times(O, times(a, I)); };
  double best = -apart(ls, s, lt, image, L, 1, false); float a0 = -turn_by, a1 = turn_by, t0 = -shift, t1 = shift; int cut = 0;
  do {
    bool found = false; float dt = (t1 - t0) / 2, ds = (hi - lo) / (scales - 1), da = (a1 - a0) / 2; if (std::fabs(ds) < 1.19e-7) ds = hi;
    double k[9] = {1, 1, 1, 0, 0, 0, 0, 0, 0};
    for (double sx : values(lo, hi, ds)) for (double sy : values(lo, hi, ds)) for (double sz : values(lo, hi, ds)) { M4 S = ONE; S.m[0][0] = sx; S.m[1][1] = sy; S.m[2][2] = sz; S = about(S);
      for (double ax : values(a0, a1, da)) for (double ay : values(a0, a1, da)) for (double az : values(a0, a1, da)) { M4 B = times(times(S, about(times(turn(2, az), times(turn(1, ay), turn(0, ax))))), L);
        for (double x : values(t0, t1, dt)) for (double y : values(t0, t1, dt)) for (double z : values(t0, t1, dt)) { M4 T = ONE; T.m[0][3] = x; T.m[1][3] = y; T.m[2][3] = z;
          double p = -apart(ls, s, lt, image, times(T, B), 1, false); if (p > best) { best = p; found = true; double n[9] = {sx, sy, sz, ax, ay, az, x, y, z}; std::copy(n, n + 9, k); } } } }
    M4 S = ONE, T = ONE; for (int i = 0; i < 3; i++) S.m[i][i] = k[i], T.m[i][3] = k[6 + i];
    L = times(T, times(times(about(S), about(times(turn(2, k[5]), times(turn(1, k[4]), turn(0, k[3]))))), L));
    if (!found) { cut++; if (cut <= divisions) printf("no new mimimum found, reduction %d of %d\n", cut, divisions); else printf("terminating search\n");
      double mean = (hi + lo) / 2, d = (hi - lo) / 4; if (mean - d < 1) lo = mean - d; if (mean + d > 1) hi = mean + d;
      double mt = (t1 + t0) / 2; float d4 = (t1 - t0) / 4; t0 = mt - d4; t1 = mt + d4; double ma = (a1 + a0) / 2; float e4 = (a1 - a0) / 4; a0 = ma - e4; a1 = ma + e4; }
  } while (cut <= divisions);
}
static std::vector<Voxel> P_source, P_target; static Floats P_s, P_t; static float P_scale;
static float powell_cost(float *p) { M4 m = {{{p[4], p[5], p[6], p[1]}, {p[7], p[8], p[9], p[2]}, {p[10], p[11], p[12], p[3]}, {0, 0, 0, 1}}}; return apart(P_source, P_s, P_target, P_t, m, P_scale, true); }
static void ventricle_start(const Bytes &s, const Bytes &image, M4 &L, int border, int label, float scale) {
  printf("Handling expanded ventricles... (gca::initialize_ventricle_alignment)\n");
  Bytes g(s.size()), v = erode(s); for (size_t i = 0; i < s.size(); i++) g[i] = s[i] >= 1; for (int k = 0; k < border; k++) g = erode(g);
  int top = 0; for (size_t i = 0; i < v.size(); i++) { v[i] = v[i] >= 1; if (v[i]) top = std::max(top, (int)image[i]); }
  for (int added = 0;;) {  // the filled ventricle grows where at most two of the 343 voxels around are brighter than it
    int before = added, lo[3] = {W - 1, H - 1, D - 1}, hi[3] = {0, 0, 0}; added = 0;
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) if (v[vox(x, y, z)]) { int c[3] = {x, y, z}; for (int i = 0; i < 3; i++) lo[i] = std::min(lo[i], c[i]), hi[i] = std::max(hi[i], c[i]); }
    if (label == 4) hi[0]++; else lo[0]--; for (int i = 1; i < 3; i++) lo[i]--, hi[i]++;
    Bytes n = v;
    for (int x = std::max(0, lo[0]); x <= std::min(W - 1, hi[0]); x++) for (int y = std::max(0, lo[1]); y <= std::min(H - 1, hi[1]); y++) for (int z = std::max(0, lo[2]); z <= std::min(D - 1, hi[2]); z++) {
      if (v[vox(x, y, z)]) continue; int on = 0, bright = 0;
      for (int c = -3; c <= 3; c++) for (int b = -3; b <= 3; b++) for (int a = -3; a <= 3; a++) { size_t i = vox(clamp(x + a, 0, W - 1), clamp(y + b, 0, H - 1), clamp(z + c, 0, D - 1)); on += v[i] > 0; bright += image[i] > top; }
      if (on >= 49 && 343 - bright >= 341) n[vox(x, y, z)] = 1, added++; }
    v = n; if (!(added > 0 && added >= before)) break; }
  P_s = signed_distance(g); P_t = signed_distance(v); P_source = inside(g, 2); P_target = inside(v, 2); P_scale = scale;
  if (getenv("LINEAR_DUMP")) { for (auto &q : {std::make_pair("gv", &g), std::make_pair("v", &v)}) { FILE *f = fopen((std::string(getenv("LINEAR_DUMP")) + "/" + q.first + ".u8").c_str(), "wb"); fwrite(q.second->data(), 1, g.size(), f); fclose(f); } }
  float p[14] = {0, L.m[0][3], L.m[1][3], L.m[2][3], L.m[0][0], L.m[0][1], L.m[0][2], L.m[1][0], L.m[1][1], L.m[1][2], L.m[2][0], L.m[2][1], L.m[2][2], 1}, end; int turns;
  std::vector<std::vector<float>> rows(14, std::vector<float>(14, 0)); std::vector<float *> xi(14); for (int i = 0; i < 14; i++) xi[i] = rows[i].data();
  auto axes = [&] { for (int i = 1; i <= 13; i++) for (int j = 1; j <= 13; j++) xi[i][j] = i == j; };
  axes(); OpenPowell(p, xi.data(), 12, 1e-5, &turns, &end, powell_cost);
  float start; do { axes(); start = end; OpenPowell(p, xi.data(), 12, 1e-5, &turns, &end, powell_cost); if ((start - end) / start < 1e-5) break; } while (end < start);
  L = {{{p[4], p[5], p[6], p[1]}, {p[7], p[8], p[9], p[2]}, {p[10], p[11], p[12], p[3]}, {0, 0, 0, 1}}};
  grid_search(s, image, L, 20 * M_PI / 180, .75, 1.5, 10, 4, 4); grid_search(s, image, L, 5 * M_PI / 180, .8, 1.2, 5, 3, 3);
}
static const std::map<int, const char *> names = {{4, "Left_Lateral_Ventricle"}, {43, "Right_Lateral_Ventricle"}, {52, "Right_Pallidum"}, {13, "Left_Pallidum"}, {53, "Right_Hippocampus"}, {17, "Left_Hippocampus"}, {41, "Right_Cerebral_White_Matter"}, {2, "Left_Cerebral_White_Matter"},
  {3, "Left_Cerebral_Cortex"}, {42, "Right_Cerebral_Cortex"}, {50, "Right_Caudate"}, {11, "Left_Caudate"}, {8, "Left_Cerebellum_Cortex"}, {47, "Right_Cerebellum_Cortex"}, {7, "Left_Cerebellum_White_Matter"}, {46, "Right_Cerebellum_White_Matter"}, {18, "Left_Amygdala"}, {54, "Right_Amygdala"},
  {10, "Left_Thalamus"}, {49, "Right_Thalamus"}, {12, "Left_Putamen"}, {51, "Right_Putamen"}, {16, "Brain_Stem"}, {60, "Right_VentralDC"}, {28, "Left_VentralDC"}, {14, "Third_Ventricle"}, {15, "Fourth_Ventricle"}};
typedef float Histogram[256];
static void shares(float *h) { float t = 0; for (int i = 0; i < 256; i++) t = t + h[i]; if (t > 0) for (int i = 0; i < 256; i++) { h[i] /= t; if (std::fabs((double)h[i]) < 1e-15) h[i] = 1.0 / (10 * t); } }
static int peak(const float *h) { int b = -1; float m = 0; for (int i = 0; i < 256; i++) if (h[i] > m) m = h[i], b = i; return b; }
static double fit(const float *g, const float *m, double a) {
  auto r = [](double v) { return (int)(v < 0 ? v - 0.5 : v + 0.5); }; double c = 0;
  for (int i = 0; i < 256; i++) { int j = r(i * a + 0.0); c += (double)g[i] * (j < 0 || j > 255 ? 0.0 : (double)m[j]); }
  for (int j = 0; j < 256; j++) { int i = r((j - 0.0) / a); c += (i < 0 || i > 255 ? 0.0 : (double)g[i]) * (double)m[j]; }
  return c;
}
int main(int argc, char **argv) {
  std::string d = argv[1]; FILE *p = fopen((d + "/dims.txt").c_str(), "r"); if (!p || fscanf(p, "%d %d %d", &W, &H, &D) != 3) return 3; fclose(p);
  auto matrix = [&](const char *f) { M4 m; FILE *q = fopen((d + f).c_str(), "r"); for (int i = 0; i < 16; i++) if (!q || fscanf(q, "%f", &m.m[i / 4][i % 4]) != 1) exit(3); fclose(q); return m; };
  M4 L = matrix("/affine.txt"), grid = matrix("/grid.txt"), start = times(inverse(grid), grid);
  Bytes image = slurp(d + "/norm.u8"); read_atlas(argv[2]); smooth_means(); smooth_means(); locate(L);
  int least = *std::min_element(image.begin(), image.end()), most = *std::max_element(image.begin(), image.end());
  Bytes edge(image.size(), 0);
  for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) { int v = image[vox(x, y, z)]; auto far = [&](int a, int b, int c) { return std::abs(image[vox(clamp(a, 0, W - 1), clamp(b, 0, H - 1), clamp(c, 0, D - 1))] - v) >= 15; };
    edge[vox(x, y, z)] = far(x - 1, y, z) || far(x + 1, y, z) || far(x, y - 1, z) || far(x, y + 1, z) || far(x, y, z - 1) || far(x, y, z + 1); }
  printf("renormalizing input #0\n");
  std::map<int, float> scale; Bytes s(image.size(), 0), who(image.size(), 0);
  float size = std::max(1.0f, (float)((most - least) / 255.0));
  for (int l : {4, 43, 52, 13, 53, 17, 41, 2, 3, 42, 50, 11, 8, 47, 7, 46, 18, 54, 10, 49, 12, 51, 16, 60, 28, 14, 15}) {
    bool white = l == 2 || l == 41, cortex = l == 3 || l == 42, hippo = l == 17 || l == 53; const char *name = names.at(l);
    int border = hippo || l == 18 || l == 54 || l == 11 || l == 50 || l == 12 || l == 51 || l == 13 || l == 52 ? 3 : cortex ? 0 : white ? 5 : 2;
    structure(s, &who, l, border);
    for (size_t i = 0; i < s.size(); i++) if (scale.count(who[i])) s[i] = byte((float)((double)s[i] * scale[who[i]] + 0.0));
    auto ventricles = [&](int v) { for (size_t i = 0; i < s.size(); i++) if (who[i] == 4 || who[i] == 43 || who[i] == 5 || who[i] == 44) s[i] = v; };
    if (hippo) ventricles(0);
    if (white) { Bytes t(s.size(), 0), rim(s.size()); structure(t, nullptr, l, 2); for (size_t i = 0; i < s.size(); i++) rim[i] = (uint8_t)(s[i] - t[i]);
      for (int k = 0; k < 6; k++) t = erode(t);
      for (size_t i = 0; i < s.size(); i++) s[i] = (uint8_t)std::min(255, t[i] + rim[i]); }
    printf("aligning %s\n", name); M4 m = start; if (argc > 3 && (l == 4 || l == 43)) ventricle_start(s, image, m, border, l, atof(argv[3])); if (!cortex) linear_search(s, image, m);
    vnl_matrix_fixed<float, 4, 4> v(&m.m[0][0]); double det = vnl_det(v); if (det > 4 && det < 8 && (l == 4 || l == 43)) det = 1;
    printf("det = %2.3f, M=\n", det); for (auto &r : m.m) printf("% 2.5f  % 2.5f  % 2.5f  % 2.5f;\n", r[0], r[1], r[2], r[3]);
    if (det < 0.25 || det > 4) { printf("invalid transform detected (det=%2.4f) \n", det); m = start; }
    if (white) { structure(s, nullptr, l, 0); s = erode(erode(s)); }
    else { if (hippo) ventricles(128); for (int k = 0; k <= border; k++) s = erode(s); }
    M4 back = inverse(m); Histogram h = {0}, g = {0}; int count = 0;
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      size_t i = vox(x, y, z); double q[3]; through(back, x, y, z, q); if (byte((float)line(s, q[0], q[1], q[2])) < 1) continue;
      if (!image[i] || edge[i]) continue; count++; double b = (image[i] - (double)(float)least) / size; h[clamp((int)(b + 0.5), 0, 255)]++; }
    for (int z = 0; z < NZ; z++) for (int y = 0; y < NY; y++) for (int x = 0; x < NX; x++) for (const Class &c : nodes[((size_t)x * NY + y) * NZ + z].c) if (c.label == l) {
      float pr = prior_at(x, y, z, l); int b = clamp((int)(c.mean < 0 ? c.mean - 0.5 : c.mean + 0.5), 0, 255); g[b] = g[b] + pr; }
    int gp = peak(g); shares(g); if (gp < 0) continue; printf("gca peak = %2.5f (%2.0f)\n", g[gp], (double)gp);
    std::map<int, std::pair<int, int>> window = {{16, {80, 110}}, {28, {80, 110}}, {60, {80, 110}}, {11, {50, 100}}, {50, {50, 100}}, {3, {40, 95}}, {42, {40, 95}}, {13, {75, 135}}, {52, {75, 135}}, {10, {75, 120}}, {49, {75, 120}}, {17, {50, 90}}, {53, {50, 90}}, {18, {50, 90}}, {54, {50, 90}},
      {2, {90, 130}}, {41, {90, 130}}, {12, {60, 107}}, {51, {60, 107}}, {4, {0, 55}}, {43, {0, 55}}, {14, {0, 55}}, {15, {0, 55}}};
    auto w = window.count(l) ? window[l] : std::make_pair(0, 256);
    for (int b = 0; b < 256; b++) { float at = (b + 1) * size; if ((at >= 0 && at <= w.first - 1) || (at >= w.second + 1 && at <= 255)) h[b] = 0; }
    int mp = peak(h);
    { std::vector<char> full(256, 0); int lo = 256, hi = 0; for (int b = 1; b < 255; b++) if (h[b] > 0) full[b] = 1, lo = std::min(lo, b), hi = std::max(hi, b);
      double worst; int turns = 0; do { worst = 0; for (int b = lo; b <= hi; b++) if (!full[b]) { double v2 = (h[b - 1] + h[b + 1]) / 2, ch = h[b] == 0 ? 1 : std::fabs(v2 - h[b]) / std::fabs((double)h[b]); h[b] = v2; worst = std::max(worst, ch); } } while (worst > 0.01 && turns++ < 100);
      if (h[0] == 0) h[0] = h[1]; if (h[255] == 0) h[255] = h[254]; }
    shares(h); if (mp >= 0) printf("mri peak = %2.5f (%2.0f)\n", h[mp], (double)((mp + 1) * size));
    float where = (mp + 1) * size;
    if ((l == 4 || l == 43 || l == 14 || l == 15) && mp >= 0 && where > 55) { printf("CSF peak too bright - rejecting (label #%d), h_mri->bins[%d]=%.6f\n", l, mp, where); continue; }
    if (mp < 0 || h[mp] < 0.03f || count <= 50) { if (mp < 0 || h[mp] < 0.03f) printf("uniform distribution in MR -rejecting arbitrary fit (label #%d), peak_threshold=%.6f, h_mri->counts[%d]=%.6f\n", l, 0.03f, mp, mp < 0 ? 0 : h[mp]); continue; }
    float overlap = 0; for (int b = 0; b < 256; b++) if (h[b] > 0.025f) overlap = overlap + g[b];
    if (!(l == 4 || l == 43 || overlap > 0.001f)) { printf("overlap = %g, overlap_threshold = %g\n", overlap, 0.001f); printf("insufficient overlap %2.4f in histograms - rejecting\n", overlap); continue; }
    double best = fit(g, h, 1.0), a = 1.0; for (double t = 0.025; t <= 4; t += 0.01) { double c = fit(g, h, t); if (c > best) best = c, a = t; }
    float f = a; double val = (float)((float)gp * f) + 0.0f;
    if (val < w.first || val > w.second || where < w.first || where > w.second) { printf("%s: unreasonable value (%2.1f/%2.1f), not in range [%2.0f, %2.0f] - rejecting\n", name, val, where, (double)w.first, (double)w.second); continue; }
    printf("%s (%d): linear fit = %2.2f x + %2.1f (%d voxels, overlap=%2.3f)\n", name, l, f, 0.0, count, overlap);
    bool keep = true; if (l == 4 || l == 43) f = f < 0.4 ? 0.4 : f > 1.5 ? 1.5 : f; else if (f < 0.67 || f > 1.5) keep = false;
    if (keep) scale[l] = f;
    printf("%s (%d): linear fit = %2.2f x + %2.1f (%d voxels, peak = %2.0f), gca=%2.1f\n", name, l, f, 0.0, count, val, (float)gp * f);
  }
}
