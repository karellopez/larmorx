// SPDX-License-Identifier: Apache-2.0
// One placement of recon-all's (mris_place_surface), written from specs/mris_place_surface.md, specs/freesurfer-mris-place-surface.md
// §8 to §13 and the library texts they name by those texts' own writer: CLOSED to the clean room (README.md). Plain loops, one thread, every
// operation in the type the text names. Built with ../freesurfer-volume-probe/build.sh: the fits' inverse is ITK 4.13.2's vnl_qr<float>.
//
//   place <folder>
//
// The folder (place.py makes it): param.txt (name and value a line), geometry.txt (eighteen numbers for the volume, then for the surface: extent, sizes, cosines, centre), targets.u8, moves.u8,
// seg.i32 (x fastest), surf (the input surface), white.f32, other.f32 (positions the vertices are pinned to, and repelled from), still.u8 (1:
// frozen at the start), pin.u8 (1: inside the label). For `mm` 1 (T2) or 2 (FLAIR), §9 of the text: second.mgz (the second volume), first.u8 (the
// input volume as `--outvol` writes it), and the distance volumes and histograms are FreeSurfer's own functions, called by name (library.hpp; their texts are elsewhere). For `tps`: points.txt; `stop`: stop.u8, the mask; `alt_low`: special.u8 (1: the label's vertices). It writes out.f32, and prints what FreeSurfer prints, with a few words of its own after "##".
#include "library.hpp"

#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <initializer_list>
#include <map>
#include <string>
#include <vector>

#include <vnl/algo/vnl_determinant.h>
#include <vnl/algo/vnl_qr.h>
#include <vnl/vnl_inverse.h>
#include <vnl/vnl_matrix.h>
#include <vnl/vnl_matrix_fixed.h>
namespace model {
typedef float f32;
typedef double f64;
struct V3 { f32 x, y, z; };
static V3 operator-(V3 a, V3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static V3 operator+(V3 a, V3 b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
static f32 dot(V3 a, V3 b) { return (a.x * b.x + a.y * b.y) + a.z * b.z; }
static std::map<std::string, f64> par;
static std::string dir;
static std::vector<char> slurp(const std::string &f) {
  std::vector<char> b; FILE *p = fopen((dir + "/" + f).c_str(), "rb"); if (!p) { fprintf(stderr, "no %s\n", f.c_str()); exit(3); }
  fseek(p, 0, SEEK_END); b.resize(ftell(p)); rewind(p); if (fread(b.data(), 1, b.size(), p) != b.size()) exit(3); fclose(p); return b;
}
// ------------------------------------------------------------------ the surface
static int nv, nf;
static std::vector<V3> p, n, d, o, other, white, targ;
static std::vector<int> face, n1, n2, crop, mark;
static std::vector<std::vector<int>> at, corner, nb;
static std::vector<char> still;
static std::vector<f32> val, val2, dep, farea;
static f32 total;
static V3 unit(V3 v) { f32 l = sqrtf((v.x * v.x + v.y * v.y) + v.z * v.z); return l > 0 ? V3{v.x / l, v.y / l, v.z / l} : v; }
static V3 cross40(V3 a, V3 b) { return {(a.y * b.z) - (b.y * a.z), (b.x * a.z) - (a.x * b.z), (a.x * b.y) - (b.x * a.y)}; }
static void normals() {
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    V3 s = {0, 0, 0};
    for (size_t k = 0; k < at[v].size(); k++) {
      const int *q = &face[3 * at[v][k]]; int c = corner[v][k];
      V3 r = p[q[c]]; s = s + unit(cross40(unit(r - p[q[(c + 2) % 3]]), unit(p[q[(c + 1) % 3]] - r)));
    }
    f32 l = sqrtf((s.x * s.x + s.y * s.y) + s.z * s.z);
    if (!(l > 0)) { printf("## a vertex without a normal: %d (not modelled)\n", v); exit(4); }
    n[v] = {s.x / l, s.y / l, s.z / l};
  }
}
static void metric() {
  normals();
  f64 sum = 0; int m = std::min(nf, 128);
  for (int f = 0; f < nf; f++) {
    V3 a = p[face[3 * f + 1]] - p[face[3 * f]], b = p[face[3 * f + 2]] - p[face[3 * f]];
    V3 c = {(b.z * a.y) - (a.z * b.y), (a.z * b.x) - (a.x * b.z), (a.x * b.y) - (a.y * b.x)};
    farea[f] = sqrtf((c.z * c.z) + ((c.x * c.x) + (c.y * c.y))) * 0.5f;
  }
  for (int k = 0, i = 0, left = nf; k < m; k++) { int c = left / (m - k); f64 s = 0; for (int j = 0; j < c; j++) s += farea[i + j]; i += c; left -= c; sum += s; }
  total = (f32)sum;
}
// ------------------------------------------------------------------ the volumes
static int W, H, D;
static std::array<std::array<f32, 4>, 4> M;
static f64 vsize;  // the smallest voxel size
static f32 xsize;
typedef std::vector<uint8_t> Bytes;
static Bytes targets, targets0, moves;
static std::vector<int> seg;
static void voxel(f64 x, f64 y, f64 z, f64 *q) {
  f32 v[4] = {(f32)x, (f32)y, (f32)z, 1};
  for (int i = 0; i < 3; i++) { f32 s = 0; for (int k = 0; k < 4; k++) { f32 t = M[i][k] * v[k]; s = s + t; } q[i] = s; }
}
typedef std::array<std::array<f32, 4>, 4> M4;
static M4 times(const M4 &a, const M4 &b) { M4 r; for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) { f32 s = 0; for (int k = 0; k < 4; k++) { f32 t = a[i][k] * b[k][j]; s = s + t; } r[i][j] = s; } return r; }
static M4 inverse(const M4 &a) { vnl_matrix_fixed<f32, 4, 4> v(&a[0][0]); M4 r; vnl_inverse(v).copy_out(&r[0][0]); return r; }
static M4 scanner(const f32 *g, bool own) {  // extent, sizes, the three axes' cosines, the centre (fs.mri §3, §9)
  static const f32 other[12] = {-1, 0, 0, 0, 0, -1, 0, 1, 0, 0, 0, 0}; const f32 *c = own ? g + 6 : other; M4 m;
  for (int i = 0; i < 3; i++) { for (int j = 0; j < 3; j++) m[i][j] = (f64)c[3 * j + i] * (f64)g[3 + j]; m[i][3] = 0; m[3][i] = 0; }
  m[3][3] = 1;
  for (int i = 0; i < 3; i++) { f64 s = 0; for (int j = 0; j < 3; j++) s += (f64)m[i][j] * (f64)(f32)(g[j] / 2.0); m[i][3] = (f64)c[9 + i] - (f64)(f32)s; }
  return m;
}
static bool inside(const f64 *q) { return q[0] >= 0 && q[0] <= W - 1 && q[1] >= 0 && q[1] <= H - 1 && q[2] >= 0 && q[2] <= D - 1; }
template <class T> static f64 sample(const std::vector<T> &v, const f64 *q, f64 beyond = 0) {
  int e[3] = {W, H, D}; f64 c[3];
  auto whole = [](f64 a) { return fabs((f64)(int)a - a) < 1.1920928955078125e-07; };
  if (!inside(q)) for (int i = 0; i < 3; i++) { f64 r = std::rint(q[i]); if (!(r >= 0 && r < e[i])) return beyond; }
  if (whole(q[0]) && whole(q[1]) && whole(q[2])) {
    int a[3]; for (int i = 0; i < 3; i++) { a[i] = (int)(q[i] < 0 ? q[i] - 0.5 : q[i] + 0.5); a[i] = std::min(std::max(a[i], 0), e[i] - 1); }
    return v[((size_t)a[2] * H + a[1]) * W + a[0]];
  }
  for (int i = 0; i < 3; i++) { c[i] = q[i]; if (c[i] >= e[i]) c[i] = e[i] - 1.0; if (c[i] < 0) c[i] = 0; }
  int a = (int)c[0], b = (int)c[1], k = (int)c[2], A = std::min(W - 1, a + 1), B = std::min(H - 1, b + 1), K = std::min(D - 1, k + 1);
  f64 x = c[0] - (f32)a, y = c[1] - (f32)b, z = c[2] - (f32)k, X = 1.0f - x, Y = 1.0f - y, Z = 1.0f - z;
  auto at = [&](int i, int j, int l) { return (f64)v[((size_t)l * H + j) * W + i]; };
  return X * Y * Z * at(a, b, k) + X * Y * z * at(a, b, K) + X * y * Z * at(a, B, k) + X * y * z * at(a, B, K) + x * Y * Z * at(A, b, k) + x * Y * z * at(A, b, K) + x * y * Z * at(A, B, k) + x * y * z * at(A, B, K);
}
template <class T> static f64 slope(const std::vector<T> &v, const f64 *q, f64 dx, f64 dy, f64 dz, f64 sigma) {
  f64 c[3], step = std::max(0.25, sigma / 5), sum = 0, len = 0, plus = 0, minus = 0; int e[3] = {W, H, D};
  for (int i = 0; i < 3; i++) { c[i] = q[i]; if (c[i] >= e[i]) c[i] = e[i] - 1.0; if (c[i] < 0) c[i] = 0; }
  for (f64 t = step; t <= std::max(2 * sigma, step); t += step) {
    f64 k = exp(-(t * t) / (2 * sigma * sigma)), a[3] = {c[0] + t * dx, c[1] + t * dy, c[2] + t * dz}, b[3] = {c[0] - t * dx, c[1] - t * dy, c[2] - t * dz};
    sum += k; len += t; plus += k * sample(v, a); minus += k * sample(v, b);
  }
  minus /= sum; plus /= sum; len /= sum;
  return (plus - minus) / (2 * len);
}
static std::vector<f32> cover;  // --cover-seg: the distances that stand in for the targets' volume (the text's §15.3), 20 beyond the volume but 0 for the slope
static f64 target_at(const f64 *q) { return cover.empty() ? sample(targets, q) : sample(cover, q, 20); }
static f64 slope_at(const f64 *q, f64 dx, f64 dy, f64 dz, f64 sigma) { f64 s = cover.empty() ? slope(targets0, q, dx, dy, dz, sigma) : slope(cover, q, dx, dy, dz, sigma); return par["neg"] ? s * -1.0 : s; }
// ------------------------------------------------------------------ the targets (options spec §5)
static bool across(int l) {
  static const int L[] = {3, 2, 17, 18, 12, 13, 11, 4, 5, 8, 7, 10, 30, 31, 28, 26}, R[] = {42, 41, 53, 54, 51, 52, 50, 43, 44, 47, 46, 49, 62, 63, 60, 58};
  for (int i = 0; i < 16; i++) if (l == (par["left"] ? R[i] : L[i])) return true;
  return false;
}
static Bytes stop; static std::vector<char> special;  // --stopmask; --alt-border-low's vertices
// --first-peak-d1 (1), -d2 (2), both (3): the first steep fall of the samples in place of the steepest
static void first_peaks(const std::vector<f32> &t, const std::vector<f32> &s, int kind, f64 inside_hi, f64 border_hi, f64 border_low, f64 outside_low, f64 outside_hi, f64 &best, f64 &most, f64 &where, bool &peak) {
  const int m = s.size(), half = 7; std::vector<f32> a(m + 1, 0), b(m + 1, 0); f32 top = 0;
  for (int i = 0; i < m; i++) { top = std::max(top, s[i]); if (i > 0 && i < m - 1) a[i] = s[i + 1] - s[i - 1]; }
  for (int i = 1; i < m - 1; i++) b[i] = a[i + 1] - a[i - 1];
  if (!(best > 0 && top / 1.15 > best)) return;
  int i, k; f32 deep = 0, mean = 1;
  auto around = [&](const std::vector<f32> &z) { mean = 0; int c = 0; const int hi = std::min(i + half + 1, m); for (k = std::max(0, i - half); k < hi; k++) { mean += z[k]; c++; if (z[k] < z[i]) break; } mean /= c; };
  for (i = 0; i < m; i++) { if (a[i] > 0) continue; deep = a[i]; around(a); if (deep < 0 && k > i + half) break; }
  if (i < m - half && deep / mean > 1.5) { best = s[i]; most = fabs(a[i]); where = t[i]; peak = true; return; }
  if (!(kind & 2)) return;
  for (i = 0; i < m; i++) {
    if (b[i] >= 0) continue;
    deep = b[i]; around(b); if (i == 0 || i + 1 >= m) { printf("## a second difference at an end (not modelled)\n"); exit(4); }
    f64 now = s[i], next = s[i + 1], before = s[i - 1]; if (before > inside_hi || before < border_low || next > outside_hi || next < outside_low || now > border_hi || now < border_low) continue;
    if (deep < 0 && k > i + half && (k >= m || s[k])) break;
  }
  if (i < m - half && deep / mean > 1.5) { most = a[i]; int j; for (j = i + 1; j < m; j++) if (most > a[j]) break; if (j < m) i = j - 1; best = s[i]; most = fabs(a[i]); where = t[i]; peak = true; }
}
static void find_targets(f64 sigma) {
  const f64 inside_hi = par["inside_hi"], border_hi = par["border_hi"], everywhere = par["border_low"], outside_low = par["outside_low"], outside_hi = par["outside_hi"];
  const bool pial = par["pial"]; const f32 step = xsize / 2, far = par.count("cbv") ? 2 * par["cbv"] : 10; const int first_peak = par["first_peak"];
  auto stopped = [](const f64 *q) { return !stop.empty() && sample(stop, q) > 0.5; };
  int wider = 0, frozen = 0, missing = 0, always = 0, out = 0, in = 0, peaks = 0, slopes = 0, least = 0, changed = 0, count = 0; f64 mean = 0, mean_in = 0, mean_out = 0, border = 0;
  std::fill(mark.begin(), mark.end(), 0);
  for (int v = 0; v < nv; v++) {
    if (still[v]) { targ[v] = p[v]; frozen++; continue; }
    const f64 border_low = !special.empty() && special[v] ? par["alt_low"] : everywhere;
    f64 q[3], r[3]; voxel(p[v].x, p[v].y, p[v].z, q); voxel(p[v].x + n[v].x, p[v].y + n[v].y, p[v].z + n[v].z, r);
    f32 nx = r[0] - q[0], ny = r[1] - q[1], nz = r[2] - q[2], l = sqrtf((nx * nx + ny * ny) + nz * nz);
    if (fabsf(l) < 1.1920928955078125e-07f) continue;
    nx /= l; ny /= l; nz /= l;
    f64 inner = 1, outer = -1, s;
    f64 ox = p[v].x - other[v].x, oy = p[v].y - other[v].y, oz = p[v].z - other[v].z, gone = fabs((ox * n[v].x + oy * n[v].y) + oz * n[v].z);
    for (s = sigma; s <= 10 * sigma; s *= 2) {
      f32 t;
      auto place = [&](f32 t) { voxel(p[v].x + n[v].x * t, p[v].y + n[v].y * t, p[v].z + n[v].z * t, q); };
      for (t = 0; t > -far; t -= step) { if (fabsf(t) + gone > far) break; place(t); if (slope_at(q, nx, ny, nz, s) >= 0) break; if (target_at(q) > border_hi || stopped(q)) break; }
      inner = t + step / 2;
      for (t = 0; t < far; t += step) { if (fabsf(t) + gone > far) break; place(t); if (slope_at(q, nx, ny, nz, s) >= 0) break; if (target_at(q) < border_low || stopped(q)) break; }
      outer = t - step / 2;
      if (inner <= 0 || outer >= 0) break;
    }
    if (inner > 0 && outer < 0) s = sigma;
    val2[v] = s; if (s > sigma) wider++;
    f64 best = -10, most = 0, where = 0, low = 10000, low_at = 0, next = 0; bool peak = false;
    std::vector<f32> at_, seen_;  // the search's places and intensities
    for (f32 t = inner; t <= outer; t += 0.1) {
      auto place = [&](f64 a) { voxel(p[v].x + n[v].x * a, p[v].y + n[v].y * a, p[v].z + n[v].z * a, q); };
      auto near = [&](f32 a) { voxel(p[v].x + n[v].x * a, p[v].y + n[v].y * a, p[v].z + n[v].z * a, q); };
      if (first_peak) near(t), at_.push_back(t), seen_.push_back(target_at(q));
      place(t - 0.1); f64 before = target_at(q);
      if (!(before < inside_hi && before >= border_low)) continue;
      near(t); f64 now = target_at(q); if (now < low) low = now, low_at = t;
      place(t + 0.1); f64 after_slope = slope_at(q, nx, ny, nz, sigma);
      place(t - 0.1); f64 before_slope = slope_at(q, nx, ny, nz, sigma);
      near(t); f64 here = slope_at(q, nx, ny, nz, sigma);
      if (!pial && first_peak && now > before && next > now) break;
      if (inside(q)) { auto k = [](f64 a) { return (int)(a < 0 ? a - 0.5 : a + 0.5); }; if (across(seg[((size_t)k(q[2]) * H + k(q[1])) * W + k(q[0])])) break; }
      if (pial) { place(t + 0.1); next = target_at(q); if (next < border_low) after_slope = 0; }
      if (fabs(here) > fabs(before_slope) && fabs(here) > fabs(after_slope) && now <= border_hi && now >= border_low) {
        near(t + 1); next = target_at(q);
        if (next >= outside_low && next <= border_hi && next <= outside_hi && (!peak || most < fabs(here))) peak = true, where = t, most = fabs(here), best = now;
      } else if (!peak && fabs(here) > most && now <= border_hi && now >= border_low) {
        near(t + 1); next = target_at(q);
        if (next >= outside_low && next <= border_hi && next < outside_hi) where = t, most = fabs(here), best = now;
      }
    }
    if (first_peak) first_peaks(at_, seen_, first_peak, inside_hi, border_hi, border_low, outside_low, outside_hi, best, most, where, peak);
    if (pial && !peak && where > 0) {
      bool gray = true;
      for (f32 t = where; t < where + 2; t += 0.1) { voxel(p[v].x + n[v].x * t, p[v].y + n[v].y * t, p[v].z + n[v].z * t, q); f64 a = target_at(q); if (a < outside_hi || a > border_hi) { gray = false; break; } }
      if (gray) best = -10, where = 0, changed++;
    }
    if (best > 0) {
      (peak ? peaks : slopes)++;
      if (where > 0) out++, mean_out += where; else in++, mean_in += -where;
      if (best < border_low) best = border_low;
      mean += where; border += best; count++; val[v] = best; dep[v] = where; mark[v] = 1;
    } else if (low < 1000) { least++; dep[v] = low_at; if (low < border_low) low = border_low; val[v] = low; mark[v] = 1; border += low; count++; }
    else { dep[v] = 0; if (val[v] < 0) always++; else mark[v] = 1; missing++; }
    targ[v] = {p[v].x + n[v].x * dep[v], p[v].y + n[v].y * dep[v], p[v].z + n[v].z * dep[v]};
  }
  printf("#SI# sigma=%g had to be increased for %d vertices, nripped=%d\n", sigma, wider, frozen);
  int found = out + in;
  if (in) mean_in /= (f32)in; if (out) mean_out /= (f32)out;
  printf("mean border=%2.1f, %d (%d) missing vertices, mean dist %2.1f [%2.1f (%%%2.1f)->%2.1f (%%%2.1f))]\n", border / (f32)count, missing, always, mean / (f32)(count - missing), mean_in, 100.0f * in / (f32)found, mean_out, 100.0f * out / (f32)found);
  printf("## %d local maxima, %d large gradients, %d smallest values, %d ignored\n", peaks, slopes, least, changed);
  for (int k = 0; k < (int)par["vavgs"]; k++) {
    std::vector<f32> a = val;
    for (int v = 0; v < nv; v++) { if (still[v] || !mark[v]) continue; f32 s = val[v], c = 0; for (int j = 0; j < n1[v]; j++) { int w = nb[v][j]; if (still[w] || !mark[w]) continue; c++; s += val[w]; } c++; a[v] = s / c; }
    val = a;
  }
}
// ------------------------------------------------------------------ the tables (surfio §136)
static void second_targets();
struct Table {
  f64 res; int lo[3], e[3]; std::vector<std::vector<int>> b;
  Table(f64 r, const std::vector<V3> &q) : res(r) {
    f64 a[3] = {1e9, 1e9, 1e9}, z[3] = {-1e9, -1e9, -1e9};
    for (V3 v : q) { f64 c[3] = {v.x, v.y, v.z}; for (int i = 0; i < 3; i++) a[i] = std::min(a[i], c[i]), z[i] = std::max(z[i], c[i]); }
    for (int i = 0; i < 3; i++) lo[i] = (int)(a[i] / res + 1000) - 14, e[i] = (int)(z[i] / res + 1000) + 15 - lo[i];
    b.resize((size_t)e[0] * e[1] * e[2]);
  }
  std::vector<int> *at(int x, int y, int z) { x -= lo[0]; y -= lo[1]; z -= lo[2]; if (x < 0 || y < 0 || z < 0 || x >= e[0] || y >= e[1] || z >= e[2]) { printf("## outside the table\n"); exit(4); } return &b[((size_t)x * e[1] + y) * e[2] + z]; }
  int k(f64 c) const { return (int)(c / res + 1000); }
  std::vector<int> *of(V3 q) { f32 r = res; return at((int)(q.x / r + 1000.0f), (int)(q.y / r + 1000.0f), (int)(q.z / r + 1000.0f)); }  // a vertex's: in float
};
static void vertices_into(Table &t, const std::vector<V3> &q) { for (int v = 0; v < nv; v++) if (!still[v]) t.of(q[v])->push_back(v); }
typedef std::array<int, 3> I3;
struct D3 { f64 x, y, z; };
static void touched(const Table &t, V3 a_, V3 b_, V3 c_, std::vector<I3> &list) {  // §136.2
  list.clear();
  D3 a = {a_.x, a_.y, a_.z}, b = {b_.x, b_.y, b_.z}, c = {c_.x, c_.y, c_.z};
  auto add = [&](I3 i) { if (std::find(list.begin(), list.end(), i) == list.end()) list.push_back(i); };
  auto cell = [&](D3 q) { return I3{t.k(q.x), t.k(q.y), t.k(q.z)}; };
  auto square = [](D3 u, D3 v) { f64 x = u.x - v.x, y = u.y - v.y, z = u.z - v.z; return x * x + y * y + z * z; };
  auto box = [&](I3 from, I3 to) {
    int s[3]; for (int i = 0; i < 3; i++) s[i] = to[i] >= from[i] ? 1 : -1;
    for (int x = from[0]; x != to[0] + s[0]; x += s[0]) for (int y = from[1]; y != to[1] + s[1]; y += s[1]) for (int z = from[2]; z != to[2] + s[2]; z += s[2]) if (x != from[0] || y != from[1] || z != from[2]) add({x, y, z});
  };
  f64 recip = 1 / t.res, sb = square(a, b), sc = square(a, c), L = sqrt(sb >= sc ? sb : sc); int m = (int)ceil(2 * L * recip); if (m <= 0) m = 1;
  D3 u = b, v = c, du = {(a.x - b.x) / m, (a.y - b.y) / m, (a.z - b.z) / m}, dv = {(a.x - c.x) / m, (a.y - c.y) / m, (a.z - c.z) / m};
  I3 ru, rv;
  for (int k = 0; k <= m; k++) {
    if (k) { u.x += du.x; u.y += du.y; u.z += du.z; v.x += dv.x; v.y += dv.y; v.z += dv.z; }
    I3 cu = cell(u), cv = cell(v);
    if (!k) { add(cu); add(cv); ru = cu; rv = cv; }
    else { bool x = cu != ru, y = cv != rv; if (x) box(ru, cu); if (y) box(rv, cv); if (x || y) ru = cu, rv = cv; }
    if (cu != cv) {
      f64 l = sqrt(square(u, v)); int r = (int)ceil(2 * l * recip); if (r < 1) r = 1;
      D3 q = u, dq = {(v.x - u.x) * (0.9995 / r), (v.y - u.y) * (0.9995 / r), (v.z - u.z) * (0.9995 / r)}; I3 last = cu;
      for (int j = 0; j < r; j++) { q.x += dq.x; q.y += dq.y; q.z += dq.z; I3 now = cell(q); if (now != last) box(last, now), last = now; }
    }
  }
}
static void put(Table &t, int f, bool in) {
  static std::vector<I3> list; const int *q = &face[3 * f]; touched(t, p[q[0]], p[q[1]], p[q[2]], list);
  for (I3 i : list) { auto *b = t.at(i[0], i[1], i[2]); auto k = std::find(b->begin(), b->end(), f); if (in && k == b->end()) b->push_back(f); if (!in && k != b->end()) b->erase(k); }
}
static int flat_pairs = 0;
static bool in_one_plane(const f64 *N, const f64 V[3][3], const f64 U[3][3]) {
  f64 a[3] = {fabs(N[0]), fabs(N[1]), fabs(N[2])}; int i, j; flat_pairs++;
  if (a[0] > a[1]) { if (a[0] > a[2]) i = 1, j = 2; else i = 0, j = 1; } else { if (a[2] > a[1]) i = 0, j = 1; else i = 0, j = 2; }
  auto edges = [&](const f64 *v0, const f64 *v1, const f64 *u0, const f64 *u1) {
    f64 Ax = v1[i] - v0[i], Ay = v1[j] - v0[j], Bx = u0[i] - u1[i], By = u0[j] - u1[j], Cx = v0[i] - u0[i], Cy = v0[j] - u0[j], f = Ay * Bx - Ax * By, d = By * Cx - Bx * Cy;
    if ((f > 0 && d >= 0 && d <= f) || (f < 0 && d <= 0 && d >= f)) { f64 e = Ax * Cy - Ay * Cx; return f > 0 ? e >= 0 && e <= f : e <= 0 && e >= f; }
    return false; };
  for (int x = 0; x < 3; x++) for (int y = 0; y < 3; y++) if (edges(V[x], V[(x + 1) % 3], U[y], U[(y + 1) % 3])) return true;
  auto within = [&](const f64 *q, const f64 A[3][3]) {
    f64 e[3]; for (int x = 0; x < 3; x++) { const f64 *u = A[x], *w = A[(x + 1) % 3]; f64 a2 = w[j] - u[j], b2 = -(w[i] - u[i]), c2 = -a2 * u[i] - b2 * u[j]; e[x] = a2 * q[i] + b2 * q[j] + c2; }
    return e[0] * e[1] > 0 && e[0] * e[2] > 0; };
  return within(V[0], U) || within(U[0], V);
}
static bool triangles(const V3 *v_, const V3 *u_) {  // §136.6
  f64 V[3][3], U[3][3]; for (int i = 0; i < 3; i++) { V[i][0] = v_[i].x; V[i][1] = v_[i].y; V[i][2] = v_[i].z; U[i][0] = u_[i].x; U[i][1] = u_[i].y; U[i][2] = u_[i].z; }
  auto cross = [](const f64 *a, const f64 *b, f64 *c) { c[0] = a[1] * b[2] - a[2] * b[1]; c[1] = a[2] * b[0] - a[0] * b[2]; c[2] = a[0] * b[1] - a[1] * b[0]; };
  auto dt = [](const f64 *a, const f64 *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; };
  auto plane = [&](f64 A[3][3], f64 B[3][3], f64 *N, f64 *e, bool &apart) {
    f64 x[3], y[3]; for (int i = 0; i < 3; i++) x[i] = A[1][i] - A[0][i], y[i] = A[2][i] - A[0][i];
    cross(x, y, N); f64 k = -dt(N, A[0]), g[3]; for (int i = 0; i < 3; i++) e[i] = dt(N, B[i]) + k, g[i] = fabs(e[i]);
    apart = (g[0] > 1e-6 || g[1] > 1e-6 || g[2] > 1e-6) && e[0] * e[1] > 0 && e[0] * e[2] > 0;
    for (int i = 0; i < 3; i++) if (g[i] < 1e-6) e[i] = 0;
    if (g[0] < 1e-5 && g[1] < 1e-5 && g[2] < 1e-6) e[0] = e[1] = e[2] = 0;
  };
  f64 N1[3], N2[3], du[3], dv[3], L[3]; bool apart;
  plane(V, U, N1, du, apart); if (apart) return false;
  plane(U, V, N2, dv, apart); if (apart) return false;
  cross(N1, N2, L); int k = 0; f64 g = fabs(L[0]); if (fabs(L[1]) > g) g = fabs(L[1]), k = 1; if (fabs(L[2]) > g) k = 2;
  bool flat = false;
  auto span = [&](const f64 A[3][3], const f64 *e, f64 *s) {
    f64 q[3] = {A[0][k], A[1][k], A[2][k]}, a = e[0] * e[1], b = e[0] * e[2]; int c;
    if (a > 0) c = 2; else if (b > 0) c = 1; else if (e[1] * e[2] > 0 || e[0] != 0) c = 0; else if (e[1] != 0) c = 1; else if (e[2] != 0) c = 2; else { flat = true; return; }
    int x = c == 0 ? 1 : 0, y = c == 2 ? 1 : 2;
    s[0] = q[c] + (q[x] - q[c]) * e[c] / (e[c] - e[x]); s[1] = q[c] + (q[y] - q[c]) * e[c] / (e[c] - e[y]); if (s[0] > s[1]) std::swap(s[0], s[1]);
  };
  f64 a[2], b[2]; span(V, dv, a); if (!flat) span(U, du, b);
  if (flat) return in_one_plane(N1, V, U);
  return !(a[1] < b[0] || b[1] < a[0]);
}
static std::vector<int> seen; static int stamp = 0;
static bool cuts(Table &t, int f, const V3 *q) {  // does the triangle of face f cut another face of the table?
  static std::vector<I3> list; touched(t, q[0], q[1], q[2], list); stamp++;
  seen[f] = stamp; for (int c = 0; c < 3; c++) for (int g : at[face[3 * f + c]]) seen[g] = stamp;
  for (I3 i : list) for (int g : *t.at(i[0], i[1], i[2])) if (seen[g] != stamp) { seen[g] = stamp; const int *w = &face[3 * g]; V3 u[3] = {p[w[0]], p[w[1]], p[w[2]]}; if (triangles(q, u)) return true; }
  return false;
}
static int crossings(std::vector<char> &on) {  // how many faces cut others; their corners
  Table t(1, p); for (int f = 0; f < nf; f++) put(t, f, true);
  for (int v = 0; v < nv; v++) if (!still[v]) on[v] = 0;
  int c = 0; for (int f = 0; f < nf; f++) { const int *q = &face[3 * f]; V3 u[3] = {p[q[0]], p[q[1]], p[q[2]]}; if (cuts(t, f, u)) { c++; for (int k = 0; k < 3; k++) on[q[k]] = 1; } }
  return c;
}
static void remove_crossings() {  // surfio §154.6 without holes, §146.1's bubble
  std::vector<char> on(nv, 0); int num = crossings(on); if (!num) return;
  printf("removing intersecting faces\n");
  int old = nv, least = nv, stuck = 0; std::vector<V3> kept = p, q(nv);
  for (int k = 0; num > 0; k++) {
    if (num >= old) { stuck++; printf("step %d with no progress (num=%d, old_num=%d)\n", stuck, num, old); if (stuck > 15) break; }
    else { stuck = 0; if (num < least) least = num, kept = p; }
    old = num; printf("%03d: %d intersecting\n", k, num);
    for (int turn = 0; turn < 100; turn++) {
      for (int v = 0; v < nv; v++) { if (still[v] || !on[v]) continue; V3 s = p[v]; f32 c = 1; for (int j = 0; j < n1[v]; j++) { int w = nb[v][j]; if (still[w]) continue; c++; s = s + p[w]; } q[v] = {s.x / c, s.y / c, s.z / c}; }
      for (int v = 0; v < nv; v++) if (!still[v] && on[v]) p[v] = q[v];
    }
    if (k > 100) break;
    num = crossings(on);
  }
  if (num > least) { p = kept; num = crossings(on); }
  printf("terminating search with %d intersecting\n", num);
}
// ------------------------------------------------------------------ the vertices that must not move (options spec §4), the first placement's
static int nearest(const f64 *q) { int e[3] = {W, H, D}, a[3]; for (int i = 0; i < 3; i++) { a[i] = (int)(q[i] < 0 ? q[i] - 0.5 : q[i] + 0.5); a[i] = std::min(std::max(a[i], 0), e[i] - 1); } return seg[((size_t)a[2] * H + a[1]) * W + a[0]]; }
static int facing(const f64 *q, int label) {  // the axis across which the label's border mostly lies: 0, 1, 2, or -1 when two are alike
  int c[3] = {(int)q[0], (int)q[1], (int)q[2]}, e[3] = {W, H, D}; f64 s[3] = {0, 0, 0};
  auto at = [&](int x, int y, int z) { int a[3] = {x, y, z}; for (int i = 0; i < 3; i++) a[i] = std::min(std::max(a[i], 0), e[i] - 1); return seg[((size_t)a[2] * H + a[1]) * W + a[0]]; };
  for (int x = -3; x <= 3; x++) for (int y = -3; y <= 3; y++) for (int z = -3; z <= 3; z++) {
    int a[3] = {c[0] + x, c[1] + y, c[2] + z}; for (int i = 0; i < 3; i++) a[i] = std::min(std::max(a[i], 0), e[i] - 1);
    if (at(a[0], a[1], a[2]) != label) continue;
    for (int i = 0; i < 3; i++) for (int g = -1; g <= 1; g += 2) { int b[3] = {a[0], a[1], a[2]}; b[i] += g; if (at(b[0], b[1], b[2]) != label) s[i]++; }
  }
  for (int i = 0; i < 3; i++) if (s[i] > s[(i + 1) % 3] && s[i] > s[(i + 2) % 3]) return i;
  return -1;
}
static bool one_of(int l, std::initializer_list<int> a) { for (int x : a) if (l == x) return true; return false; }
static void freeze() {
  const bool left = par["left"]; const int own_white = left ? 2 : 41, own_gray = left ? 3 : 42, their_white = left ? 41 : 2; int before = 0, groups = 0;
  auto beside = [&](int l) { return l == their_white || one_of(l, {4, 43, 30, 62, 85, 31, 63, 14, 26, 58, 11, 50, 13, 52, 49, 10, 16, 28, 60}) || (l >= 251 && l <= 255); };
  auto sick = [](int l) { return one_of(l, {25, 57, 77, 78, 79, 87, 88, 89}); };
  auto putamen = [](int l) { return l == 12 || l == 51; };
  std::vector<char> m(nv, 0); std::vector<f32> area(nv, 0); static std::vector<char> ill(nv, 0);  // the vertices beside a lesion (counted only)
  for (int v = 0; v < nv; v++) if (!still[v]) ill[v] = 0;
  for (int v = 0; v < nv; v++) before += still[v];
  printf("#FML0# MRISripMidline(): nripped=%d\n", before);
  for (int v = 0; v < nv; v++) {
    if (still[v]) { m[v] = 1; continue; }
    f64 q[3]; auto place = [&](f64 a, f64 up) { voxel(p[v].x + a * n[v].x, p[v].y + a * n[v].y, p[v].z + a * n[v].z + up, q); return nearest(q); };
    auto take = [&](bool value) { m[v] = 1; dep[v] = 0; if (value) { f64 r[3]; voxel(p[v].x, p[v].y, p[v].z, r); val[v] = sample(targets, r); } };
    for (f64 a = 0; a <= 2; a += 0.5) { int l = place(a, 0); if (a > 0 && l == own_gray) break; if (beside(l) || one_of(l, {25, 57, 77, 78, 79, 81, 82})) { take(true); if (sick(l)) ill[v] = 1; } }
    for (f64 a = 0; a <= 2; a += 0.5) { int l = place(-a, 0); if (a < 1 && sick(l)) m[v] = ill[v] = 1; if ((putamen(l) || one_of(l, {26, 58, 138, 139})) && facing(q, l) == 0) { take(l != 26 && l != 58); break; } }
    for (f64 a = 0; a <= 2; a += 0.5) { int l = place(-a, 0); if (a < 1.1 && (l == own_white || l == own_gray)) break; if (beside(l) || (a < 1.1 && putamen(l))) { if ((l == 4 || l == 43) && a > 1) break; take(true); } }
    int c = 0; bool close = false; for (f64 a = 0; a <= 10; a += 0.5) if (putamen(place(0, a))) { c++; if (a < 1.5) close = true; }
    if (close && (f64)c / 21.0 > 0.5) { int l = place(0, 0); if (facing(q, l) == 1) take(true); }
  }
  for (int turn = 0; turn < 6; turn++) {  // three times wider, three times narrower
    std::vector<char> a = m; for (int v = 0; v < nv; v++) if (!still[v]) for (int j = 0; j < n1[v]; j++) a[v] = turn < 3 ? std::max(a[v], m[nb[v][j]]) : std::min(a[v], m[nb[v][j]]); m = a; }
  for (int f = 0; f < nf; f++) for (int c = 0; c < 3; c++) area[face[3 * f + c]] += farea[f];
  std::vector<char> done(nv, 0);
  for (int v = 0; v < nv; v++) {
    if (still[v] || !m[v] || done[v]) continue;
    std::vector<int> g = {v}; done[v] = 1; for (size_t i = 0; i < g.size(); i++) for (int j = 0; j < n1[g[i]]; j++) { int w = nb[g[i]][j]; if (!still[w] && m[w] && !done[w]) done[w] = 1, g.push_back(w); }
    f64 s = 0; for (int w : g) s += (f32)(area[w] / 3.0); if (s < 1) continue; groups++;
    if (g.size() < 5) { printf("removing %d vertices from ripped group in thread:0\n", (int)g.size()); for (int w : g) m[w] = 0; }
  }
  int marked = 0, all = 0, sicks = 0; for (int v = 0; v < nv; v++) { marked += m[v]; sicks += ill[v]; if (m[v]) still[v] = 1; all += still[v]; }
  printf("#FML# MRISripMidline(): nmarked=%d, nmarked2=%d, nripped=%d\n", marked, sicks, all);
  int c = 0;
  if (par["bg"]) for (int v = 0; v < nv; v++) { if (still[v]) continue; for (f64 a = -2; a <= 2; a += 0.5) { f64 q[3]; voxel(p[v].x + a * n[v].x, p[v].y + a * n[v].y, p[v].z + a * n[v].z, q); if (one_of(nearest(q), {12, 51, 11, 50, 138, 139, 26, 58})) { still[v] = 1; c++; break; } } }
  if (par["bg"]) printf("MRISripBasalGanglia(): 0 -2 2 0.5 ripped %d\n", c);
  auto held = [&](int l) { return l == 247 || (par["wmsa"] && l >= 77 && l <= 79) || (par["lesion"] && (l == 25 || l == 57)); };
  c = 0; for (int v = 0; v < nv; v++) { if (still[v]) continue; for (f64 a = -2; a <= 2; a += 0.5) { f64 q[3]; voxel(p[v].x + a * n[v].x, p[v].y + a * n[v].y, p[v].z + a * n[v].z, q); if (held(nearest(q))) { still[v] = 1; c++; break; } } }
  printf("MRISripSegs(): -2 2 0.5 ripped %d\n", c);
}
// ------------------------------------------------------------------ the gradient (options spec §9.2)
static void intensity_term(f64 w, f64 sigma0) {
  if (!w) return;
  for (int v = 0; v < nv; v++) {
    if (still[v] || val[v] < 0) continue;
    f64 q[3]; voxel(p[v].x, p[v].y, p[v].z, q); f64 here = sample(moves, q), s = val2[v]; if (fabs(s) < 1.1920928955078125e-07) s = sigma0;
    f64 step = std::min(s / 2, vsize * 0.5), ka = 0, kb = 0, a = 0, b = 0, X = p[v].x, Y = p[v].y, Z = p[v].z;
    for (f64 t = step; t <= 2 * s; t += step) {
      f64 k = exp(-t * t / (2 * s * s)); ka += k; voxel(X + t * n[v].x, Y + t * n[v].y, Z + t * n[v].z, q); a += k * sample(moves, q);
      voxel(X - t * n[v].x, Y - t * n[v].y, Z - t * n[v].z, q); b += k * sample(moves, q); kb += k;
    }
    if (kb > 0) b /= kb; if (ka > 0) a /= ka;
    f64 far = val[v] - here; far = far > 5 ? 5 : far < -5 ? -5 : far;
    f64 sign = (a - b) / 2.0; sign = fabs(sign) < 1.1920928955078125e-07 ? -1 : sign / fabs(sign);
    f64 k = w * far * sign; V3 g = {(f32)(n[v].x * k), (f32)(n[v].y * k), (f32)(n[v].z * k)}; d[v] = d[v] + g;
  }
}
static void location_term(f64 w) {  // towards the target place, at most a quarter of a millimetre
  if (!w) return;
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    f64 x = targ[v].x - p[v].x, y = targ[v].y - p[v].y, z = targ[v].z - p[v].z, l = sqrt(x * x + y * y + z * z);
    if (l > 0.25) { x /= l; y /= l; z /= l; x *= 0.25; y *= 0.25; z *= 0.25; }
    d[v] = {(f32)(d[v].x + w * x), (f32)(d[v].y + w * y), (f32)(d[v].z + w * z)};
  }
}
static void other_term(f64 w, Table &t) {
  if (!w) return;
  static std::vector<V3> on(nv); static std::vector<char> have(nv, 0);
  for (int v = 0; v < nv; v++) {
    if (still[v] || crop[v]) continue;
    V3 s = {0, 0, 0};
    for (int u : *t.of(p[v])) {
      if (still[u]) continue;
      if (!have[u]) {
        V3 m = {0, 0, 0}; for (size_t k = 0; k < at[u].size(); k++) { const int *q = &face[3 * at[u][k]]; int c = corner[u][k]; V3 a = unit(other[q[c]] - other[q[(c + 2) % 3]]), b = unit(other[q[(c + 1) % 3]] - other[q[c]]); m = m + V3{a.y * b.z - b.y * a.z, a.z * b.x - b.z * a.x, a.x * b.y - b.x * a.y}; }
        f32 l = sqrtf(m.z * m.z + (m.x * m.x + m.y * m.y)); if (l > 0) m = {m.x / l, m.y / l, m.z / l}; on[u] = m; have[u] = 1;
      }
      f32 h = dot(p[v] - other[u], on[u]); if (h > 1) continue; if (h < -40) h = -40;
      f64 k = w * pow(1.0 - (f64)h, 4.0); s = {(f32)(s.x + k * n[v].x), (f32)(s.y + k * n[v].y), (f32)(s.z + k * n[v].z)};
    }
    d[v] = d[v] + s;
  }
}
static void average(int times) {
  std::vector<V3> a(nv);
  for (; times > 0; times--) {
    for (int v = 0; v < nv; v++) {
      if (still[v]) continue;
      f64 x = d[v].x, y = d[v].y, z = d[v].z; int c = 1;
      for (int j = 0; j < n1[v]; j++) { int w = nb[v][j]; if (still[w]) continue; f32 e = dot(d[w], d[v]); if (e < 0) continue; c++; x += d[w].x; y += d[w].y; z += d[w].z; }
      a[v] = {(f32)(x / (f32)c), (f32)(y / (f32)c), (f32)(z / (f32)c)};
    }
    for (int v = 0; v < nv; v++) if (!still[v]) d[v] = a[v];
  }
}
static bool near(int v, int u) { for (int j = 0; j < n2[v]; j++) if (nb[v][j] == u) return true; return false; }
static void repulsion_term(f64 w, Table &t) {
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    V3 s = {0, 0, 0}; int c = 0;
    for (int u : *t.of(p[v])) {
      if (u == v || near(v, u) || still[u]) continue;
      V3 e = p[v] - p[u]; f32 l = sqrtf(dot(e, e)), q = l + 0.25; f64 k = 4 * 1.0 / (q * q * q * q * q * q * q);
      if (fabsf(l) < 1.1920928955078125e-07f) l = 1; e = {e.x / l, e.y / l, e.z / l}; s = {(f32)(s.x + k * e.x), (f32)(s.y + k * e.y), (f32)(s.z + k * e.z)}; c++;
    }
    if (c) { f64 k = w / (f64)c; s = {(f32)(s.x * k), (f32)(s.y * k), (f32)(s.z * k)}; }
    d[v] = d[v] + s;
  }
}
static V3 middle(int v, f32 &c) {
  V3 s = {0, 0, 0}; int k = 0; for (int j = 0; j < n1[v]; j++) { int w = nb[v][j]; if (still[w]) continue; s = s + (p[w] - p[v]); k++; }
  if (k) s = {s.x / k, s.y / k, s.z / k}; c = dot(s, n[v]); return s;
}
static f32 area_start = 0;  // the area the positioning began with
static void whole_spring(f64 w) {  // --spring: towards the neighbours' middle, scaled by how much the surface has shrunk since the positioning began
  if (!w) return;
  const f32 k = sqrtf(area_start / total);
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    V3 s = {0, 0, 0}; int c = 0; for (int j = 0; j < n1[v]; j++) { int u = nb[v][j]; if (still[u]) continue; s = s + (p[u] - p[v]); c++; }
    if (c) s = {k * s.x / c, k * s.y / c, k * s.z / c};
    d[v] = d[v] + V3{(f32)(s.x * w), (f32)(s.y * w), (f32)(s.z * w)};
  }
}
static void normal_spring(f64 w) { if (w) for (int v = 0; v < nv; v++) if (!still[v]) { f32 c; middle(v, c); f64 k = w * c; d[v] = d[v] + V3{(f32)(k * n[v].x), (f32)(k * n[v].y), (f32)(k * n[v].z)}; } }
static void tangential_spring(f64 w) { if (w) for (int v = 0; v < nv; v++) if (!still[v]) { f32 c; V3 s = middle(v, c); d[v] = d[v] + V3{(f32)(w * (s.x - c * n[v].x)), (f32)(w * (s.y - c * n[v].y)), (f32)(w * (s.z - c * n[v].z))}; } }
static void curvature_term(f64 w) {
  if (!w) return;
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    auto make = [&](V3 b) { V3 a = n[v]; return V3{(b.z * a.y) - (a.z * b.y), a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x}; };
    auto one = [](V3 a) { f32 l = sqrtf((a.y * a.y + a.x * a.x) + a.z * a.z), s = fabsf(l) < 1.1920928955078125e-07f ? 1 : 1 / l; return V3{a.x * s, a.y * s, s * a.z}; };
    V3 a = make({n[v].y, n[v].z, n[v].x}); if (sqrtf((a.x * a.x + a.y * a.y) + a.z * a.z) < 0.001) a = make({n[v].y, -n[v].z, n[v].x});
    V3 b = {(a.z * n[v].y) - (a.y * n[v].z), n[v].z * a.x - n[v].x * a.z, n[v].x * a.y - n[v].y * a.x}; a = one(a); b = one(b);
    int m = n2[v]; if (m < 5) { printf("## %d neighbours (not modelled)\n", m); exit(4); }
    std::vector<f32> X(5 * m), h(m);
    for (int j = 0; j < m; j++) { V3 e = p[nb[v][j]] - p[v]; h[j] = dot(e, n[v]); f32 x = dot(a, e), y = dot(b, e); f32 r[5] = {x * x, y * y, x, y, 1}; memcpy(&X[5 * j], r, sizeof r); }
    vnl_matrix<f32> A(5, 5); for (int i = 0; i < 5; i++) for (int k = 0; k < 5; k++) { f32 s = 0; for (int j = 0; j < m; j++) { f32 t = X[5 * j + i] * X[5 * j + k]; s = s + t; } A(i, k) = s; }
    if (vnl_determinant(A) == 0.0f) { printf("## a fit without an inverse (not modelled)\n"); exit(4); }
    vnl_matrix<f32> I = vnl_qr<f32>(A).inverse(); f32 e = 0;
    for (int j = 0; j < m; j++) { f32 s = 0; for (int k = 0; k < 5; k++) { f32 t = I(4, k) * X[5 * j + k]; s = s + t; } f32 t = s * h[j]; e = e + t; }
    e = (f32)(e * w); d[v] = d[v] + V3{e * n[v].x, e * n[v].y, e * n[v].z};
  }
}
// ------------------------------------------------------------------ the points to pass through (specs/freesurfer-mris-place-surface.md §11)
struct Aim { int v, count; f64 t[3], d[3], far_; };
static std::vector<f64> points_given; static std::vector<Aim> aims;
static std::vector<std::vector<std::vector<int>>> rings_kept;  // the rings around each vertex a point ever went to, in the order they came
static void aim() {
  library::place(&p[0].x, still.data()); const std::vector<int> to = library::nearest(points_given); aims.clear(); const int hops = par["tps_hops"];
  auto find = [&](int v, size_t end) { size_t i = 0; while (i < end && aims[i].v != v) i++; return i; };
  for (size_t i = 0; i < to.size(); i++) {
    size_t m = find(to[i], aims.size()); if (m < aims.size()) { for (int c = 0; c < 3; c++) aims[m].t[c] += points_given[3 * i + c]; aims[m].count++; continue; }
    aims.push_back({to[i], 1, {points_given[3 * i], points_given[3 * i + 1], points_given[3 * i + 2]}, {0, 0, 0}, 0});
    bool had = false; for (auto &k : rings_kept) had = had || k[0][0] == to[i];
    if (!had) {
      std::vector<std::vector<int>> k(std::max(hops, 1)); std::vector<char> hit(nv, 0); k[0] = {to[i]}; hit[to[i]] = 1;
      for (int h = 1; h < hops; h++) for (int a : k[h - 1]) for (int j = 0; j < n1[a]; j++) { int b = nb[a][j]; if (!hit[b]) hit[b] = 1, k[h].push_back(b); }
      rings_kept.push_back(k);
    }
  }
  const size_t first = aims.size(); auto means = [&](size_t a, size_t b) { for (; a < b; a++) if (aims[a].count > 1) for (f64 &x : aims[a].t) x /= aims[a].count; };
  means(0, first);
  for (size_t k = 0; k < first; k++) for (int h = 0; h < hops; h++) for (int v : rings_kept[k][h]) {
    if (find(v, first) < first) continue;
    size_t m = find(v, aims.size()); if (m < aims.size()) { for (int c = 0; c < 3; c++) aims[m].t[c] += aims[k].t[c]; aims[m].count++; continue; }
    Aim a = aims[k]; a.v = v; a.count = 1; aims.push_back(a);
  }
  means(first, aims.size());
  if (par["tps_fill"]) {
    std::vector<f32> val(nv, 1); for (auto &a : aims) val[a.v] = 0; int n_ = 0; auto g = library::groups(val, n_);
    if (n_ > 1) for (int v = 0; v < nv; v++) if (g[v] > 1) {
      f64 best = 10e10; size_t w = 0; const f32 x[3] = {p[v].x, p[v].y, p[v].z};
      for (size_t i = 0; i < aims.size(); i++) { f64 s = 0; for (int c = 0; c < 3; c++) { f32 e = x[c] - aims[i].t[c]; f32 q = powf(e, 2); if (c == 0) s = q; else if (c == 1) s = (f32)s + q; else s = (f32)s + q; } if (s < best) best = s, w = i; }
      Aim a = aims[w]; a.v = v; a.count = 1; aims.push_back(a);
    }
  }
  std::vector<Aim> kept;
  for (Aim a : aims) {
    const f32 x[3] = {p[a.v].x, p[a.v].y, p[a.v].z}, m[3] = {n[a.v].x, n[a.v].y, n[a.v].z}; f64 s = 0, c = 0; for (int i = 0; i < 3; i++) { a.d[i] = a.t[i] - x[i]; s += a.d[i] * a.d[i]; c += a.d[i] * m[i]; }
    a.far_ = sqrt(s); c /= a.far_; if (c > 1) c = 1; if (c < -1) c = -1; f64 g = acos(c) * 180 / M_PI;
    if (par["tps_by_angle"] && ((g < 90 && g > par["tps_angle"]) || (g > 90 && 180 - g > par["tps_angle"]))) continue;
    if (par["tps_by_distance"] && a.far_ < par["tps_distance"]) continue;
    kept.push_back(a);
  }
  aims = kept;
}
static void aim_term(f64 w) { if (!w) return; aim(); for (auto &a : aims) d[a.v] = {(f32)(d[a.v].x + w * a.d[0] / a.far_), (f32)(d[a.v].y + w * a.d[1] / a.far_), (f32)(d[a.v].z + w * a.d[2] / a.far_)}; }
static f64 aim_error() { aim(); f64 s = 0; for (auto &a : aims) s += a.far_ * a.far_; return s; }
// ------------------------------------------------------------------ the edges' forces (specs/freesurfer-mris-place-surface.md §10)
typedef long double f80;
struct Edge { int v[4], f[2], c[4][2]; };  // its ends, the third corners of its two faces; the faces; where each of the four stands in each face (9: not in it)
static std::vector<Edge> edges;
static f64 rest = 0;  // the springs' resting length
static void make_edges() {
  for (int a = 0; a < nv; a++) for (int j = 0; j < n1[a]; j++) {
    int b = nb[a][j]; if (b < a) continue;
    Edge e; e.v[0] = a; e.v[1] = b; int k = 0;
    for (int f : at[a]) for (int g : at[b]) if (f == g && k < 2) e.f[k++] = f;
    if (k != 2) { printf("## an edge without two faces\n"); exit(4); }
    for (k = 0; k < 2; k++) for (int c = 0; c < 3; c++) { int w = face[3 * e.f[k] + c]; if (w != a && w != b) { e.v[k + 2] = w; break; } }
    for (int m = 0; m < 4; m++) for (k = 0; k < 2; k++) { e.c[m][k] = 9; for (int c = 0; c < 3; c++) if (face[3 * e.f[k] + c] == e.v[m]) { e.c[m][k] = c; break; } }
    edges.push_back(e);
  }
}
static f64 edge_length(const Edge &e) { f80 l = 0; f64 a[3] = {p[e.v[0]].x, p[e.v[0]].y, p[e.v[0]].z}, b[3] = {p[e.v[1]].x, p[e.v[1]].y, p[e.v[1]].z}; for (int i = 0; i < 3; i++) { f80 w = (f80)b[i] - a[i]; l += w * w; } return sqrtl(l); }
static f64 mean_length() { f80 s = 0; int c = 0; for (const Edge &e : edges) if (!still[e.v[0]] && !still[e.v[1]] && !still[e.v[2]] && !still[e.v[3]]) s += edge_length(e), c++; return (f32)(f64)(s / c); }  // kept in single precision
struct Face3 { f64 n[3], g[3][3][3]; };  // the unit normal; its derivative by the place of each corner: g[corner][component][axis]
static Face3 derivative(int f) {
  Face3 r; f80 a[3], b[3], c[3]; const V3 *q[3] = {&p[face[3 * f]], &p[face[3 * f + 1]], &p[face[3 * f + 2]]};
  auto less = [](const V3 *x, const V3 *y, f80 *o) { o[0] = (f80)x->x - y->x; o[1] = (f80)x->y - y->y; o[2] = (f80)x->z - y->z; };
  less(q[1], q[0], a); less(q[2], q[1], b);
  c[0] = a[1] * b[2] - a[2] * b[1]; c[1] = a[2] * b[0] - a[0] * b[2]; c[2] = a[0] * b[1] - a[1] * b[0];
  f80 L = sqrtl(c[0] * c[0] + c[1] * c[1] + c[2] * c[2]); f64 C[3], l = L; for (int i = 0; i < 3; i++) C[i] = c[i], r.n[i] = c[i] / L;
  for (int w = 0; w < 3; w++) {
    less(q[(w + 1) % 3], q[(w + 2) % 3], b); f64 G[3][3] = {{0, (f64)b[2], (f64)-b[1]}, {(f64)-b[2], 0, (f64)b[0]}, {(f64)b[1], (f64)-b[0], 0}}, t[3];
    for (int k = 0; k < 3; k++) { f80 s = 0; for (int i = 0; i < 3; i++) s += C[i] * G[i][k]; t[k] = (f64)s * (1.0 / l); }
    for (int m = 0; m < 3; m++) for (int k = 0; k < 3; k++) { f64 u = C[m] * t[k]; r.g[w][m][k] = G[m][k] * (1.0 / l) - u * (1.0 / (l * l)); }
  }
  return r;
}
static void edge_terms(f64 spring, f64 hinge, int number) {
  std::vector<std::array<f64, 3>> t; auto pull = [&](f64 w, f64 hits) { f64 a = w / hits; for (int v = 0; v < nv; v++) if (!still[v]) d[v] = {(f32)(d[v].x + -a * t[v][0]), (f32)(d[v].y + -a * t[v][1]), (f32)(d[v].z + -a * t[v][2])}; };
  if (spring > 0) {
    t.assign(nv, {0, 0, 0}); f80 cost = 0; int hits = 0;
    for (const Edge &e : edges) {
      if (still[e.v[0]] && still[e.v[1]]) continue;
      hits++; f64 len = edge_length(e); f80 l = len - rest, a = 2.0 * l / len; cost += l * l; const V3 x = p[e.v[0]] - p[e.v[1]], y = p[e.v[1]] - p[e.v[0]];
      t[e.v[0]][0] += (f64)(a * x.x); t[e.v[0]][1] += (f64)(a * x.y); t[e.v[0]][2] += (f64)(a * x.z); t[e.v[1]][0] += (f64)(a * y.x); t[e.v[1]][1] += (f64)(a * y.y); t[e.v[1]][2] += (f64)(a * y.z);
    }
    cost /= hits; cost *= spring; pull(spring, hits); printf("#@%% %2d spring_nzr cost L0=%g, weight=%g, cost = %14.12lf\n", number, rest, spring, (f64)cost);
  }
  if (hinge > 0) {
    t.assign(nv, {0, 0, 0}); f80 cost = 0; int hits = 0; std::vector<Face3> F3(nf); for (int f = 0; f < nf; f++) F3[f] = derivative(f);
    for (const Edge &e : edges) {
      if (still[e.v[0]] || still[e.v[1]] || still[e.v[2]] || still[e.v[3]]) continue;
      hits++; const Face3 &A = F3[e.f[0]], &B = F3[e.f[1]]; f80 s = 0; for (int i = 0; i < 3; i++) s += (f80)A.n[i] * B.n[i]; f64 dot3 = s; if (dot3 > 1) dot3 = 1; if (dot3 < -1) dot3 = -1; cost += (1 - dot3) * (1 - dot3);
      for (int m = 0; m < 4; m++) for (int k = 0; k < 3; k++) {
        f64 g = 0; bool one = false; if (e.c[m][0] < 3) { f80 u = 0; for (int i = 0; i < 3; i++) u += A.g[e.c[m][0]][i][k] * B.n[i]; g = u; one = true; }
        if (e.c[m][1] < 3) { f80 u = 0; for (int i = 0; i < 3; i++) u += A.n[i] * B.g[e.c[m][1]][i][k]; g = one ? g + (f64)u : (f64)u; }
        t[e.v[m]][k] += g * (-2 * (1.0 - dot3));
      }
    }
    cost /= hits; cost *= hinge; pull(hinge, hits); printf("#@%% %2d hinge cost weight=%g, cost = %14.12lf\n", number, hinge, (f64)cost);
  }
}
// ------------------------------------------------------------------ the errors (options spec §9.4)
static f64 rms_error() { f64 s = 0; int c = 0; for (int v = 0; v < nv; v++) if (!still[v] && !(val[v] < 0)) { f64 q[3]; voxel(p[v].x, p[v].y, p[v].z, q); f64 e = sample(moves, q) - val[v]; s += e * e; c++; } return sqrt(s / (f64)c); }
static f64 distances() { f64 s = 0; for (int v = 0; v < nv; v++) if (!still[v]) { f64 x = p[v].x - targ[v].x, y = p[v].y - targ[v].y, z = p[v].z - targ[v].z; s += x * x + y * y + z * z; } return s; }
static f64 location_error() { int c = 0; for (int v = 0; v < nv; v++) c += !still[v]; return sqrt(distances() / c); }
static f64 sse(f32 area0) {
  f64 rep = 0, spring = 0, value = 0, w = par["repulse"], scale = area0 / total;
  if (w) {
    f64 s = 0, c = 0; for (int v = 0; v < nv; v++) if (!still[v]) for (int j = 0; j < n2[v]; j++) { V3 e = p[nb[v][j]] - p[v]; f32 l = sqrtf(e.z * e.z + (e.x * e.x + e.y * e.y)); s += l; c++; }
    Table t((f32)(s / c), p); vertices_into(t, p);
    for (int v = 0; v < nv; v++) { if (still[v]) continue; f64 a = 0; for (int u : *t.of(p[v])) { if (u == v || near(v, u) || still[u]) continue; V3 e = p[u] - p[v]; f32 l = sqrtf(dot(e, e)) + 0.25; l = l * l * l; l *= l; a += 1.0 / l; } rep += a; }
    rep = w * rep;
  }
  for (int v = 0; v < nv; v++) { if (still[v]) continue; f64 a = 0; for (int j = 0; j < n1[v]; j++) { V3 e = p[nb[v][j]] - p[v]; f32 c = dot(e, n[v]); e = {e.x - c * n[v].x, e.y - c * n[v].y, e.z - c * n[v].z}; f32 l = dot(e, e); a += l; } spring += scale * a; }
  if (par["intensity"]) for (int v = 0; v < nv; v++) if (!still[v] && !(val[v] < 0)) { f64 q[3]; voxel(p[v].x, p[v].y, p[v].z, q); f64 e = val[v] - sample(moves, q); value += e * e; }
  f64 whole = 0;
  if (par["spring"]) for (int v = 0; v < nv; v++) { if (still[v]) continue; f64 a = 0; for (int j = 0; j < n1[v]; j++) { V3 e = p[nb[v][j]] - p[v]; f32 l = sqrtf(dot(e, e)); a += l * l; } whole += scale * a; }
  f64 s = ((rep + par["spring"] * whole) + par["tspring"] * spring) + par["intensity"] * value;
  if (par["location"]) s = s + par["location"] * distances();
  return par["tps"] ? s + par["tps"] * aim_error() : s;
}
// ------------------------------------------------------------------ the step (options spec §9.3)
struct Grid { f32 lo[3], len[3], verge[3]; };
static int cell(const Grid &g, f32 x, f32 y, f32 z) {
  f32 c[3] = {x, y, z}; int k[3];
  for (int i = 0; i < 3; i++) { int a = std::min(3, (int)((c[i] - g.verge[i] - g.lo[i]) / g.len[i])), b = std::min(3, (int)((c[i] + g.verge[i] - g.lo[i]) / g.len[i])); if (a != b) return 64; k[i] = a; }
  return k[0] * 16 + k[1] * 4 + k[2];
}
static int refused, turned;
static void step(f32 dt, f32 most, Table &t) {
  std::vector<V3> lo(nv), hi(nv); Grid g; f32 a[3] = {1e8, 1e8, 1e8}, b[3] = {-1e8, -1e8, -1e8}; refused = turned = 0;
  for (int v = 0; v < nv; v++) {
    o[v] = {dt * d[v].x + 0.0f * o[v].x, dt * d[v].y + 0.0f * o[v].y, dt * d[v].z + 0.0f * o[v].z};
    f64 l = sqrtf(dot(o[v], o[v])); if (l > most) { l = most / l; o[v] = {(f32)(o[v].x * l), (f32)(o[v].y * l), (f32)(o[v].z * l)}; }
    V3 q = p[v] + o[v]; lo[v] = {std::min(p[v].x, q.x), std::min(p[v].y, q.y), std::min(p[v].z, q.z)}; hi[v] = {std::max(p[v].x, q.x), std::max(p[v].y, q.y), std::max(p[v].z, q.z)};
    a[0] = std::min(a[0], lo[v].x); a[1] = std::min(a[1], lo[v].y); a[2] = std::min(a[2], lo[v].z); b[0] = std::max(b[0], hi[v].x); b[1] = std::max(b[1], hi[v].y); b[2] = std::max(b[2], hi[v].z);
  }
  const f32 close = par["close"];
  for (int i = 0; i < 3; i++) { g.lo[i] = a[i]; g.len[i] = (b[i] - a[i]) / 4; g.verge[i] = g.len[i] * 0.02; g.verge[i] += close; }
  std::vector<int> fc(nf); std::vector<std::vector<int>> group(65); std::vector<int> mine(nv, -1);
  for (int f = 0; f < nf; f++) {
    V3 l = lo[face[3 * f]], h = hi[face[3 * f]]; for (int c = 1; c < 3; c++) { V3 q = lo[face[3 * f + c]], r = hi[face[3 * f + c]]; l = {std::min(l.x, q.x), std::min(l.y, q.y), std::min(l.z, q.z)}; h = {std::max(h.x, r.x), std::max(h.y, r.y), std::max(h.z, r.z)}; }
    int x = cell(g, l.x, l.y, l.z), y = cell(g, h.x, h.y, h.z); fc[f] = x == y ? x : 64;
  }
  for (int v = 0; v < nv; v++) { if (still[v] || at[v].empty()) continue; int c = fc[at[v][0]]; for (int f : at[v]) if (fc[f] != c) { c = 64; break; } group[c].push_back(v); mine[v] = c; }
  for (int k = 0; k < 65; k++)
    for (int v : group[k]) {
      for (int f : at[v]) put(t, f, false);
      for (int j = 0; j < n1[v]; j++) {
        V3 e = p[nb[v][j]] - p[v]; f32 l = sqrtf(dot(e, e)); if (l > close) continue;
        e = {e.x / l, e.y / l, e.z / l}; f32 c = dot(e, o[v]); if (!(c > 0)) continue;
        V3 q = {o[v].x - c * e.x, o[v].y - c * e.y, o[v].z - c * e.z}; turned++;
        if (k != 64) { V3 r = p[v] + q; if (cell(g, r.x, r.y, r.z) != k) { printf("## a step turned out of its box (not modelled: FS-1861)\n"); exit(4); } }
        o[v] = q;
      }
      bool cut = false; V3 to = p[v] + o[v];
      for (size_t j = 0; j < at[v].size() && !cut; j++) { const int *q = &face[3 * at[v][j]]; V3 u[3] = {p[q[0]], p[q[1]], p[q[2]]}; u[corner[v][j]] = to; cut = cuts(t, at[v][j], u); }
      if (cut) { o[v] = {0, 0, 0}; crop[v]++; refused++; } else crop[v] = 0;
      p[v] = p[v] + o[v]; d[v] = o[v];
      for (int f : at[v]) put(t, f, true);
    }
}
static int number = 0;  // the steps of all scales
static void positioning(int averages, f64 sigma) {
  f64 dt = 0.5; int halvings = 0, limit = par.count("steps") ? (int)par["steps"] : 100;
  std::fill(o.begin(), o.end(), V3{0, 0, 0}); metric(); f32 area0 = total; area_start = area0;
  Table fixed(1, other); { static std::vector<V3> both; both = other; both.insert(both.end(), p.begin(), p.end()); fixed = Table(1, both); vertices_into(fixed, other); }
  const bool place = par["location"] != 0; f64 r0 = place ? location_error() : rms_error(), e0 = sse(area0); printf("000: dt: 0.0000, sse=%2.1f, rms=%2.3f\n", (f32)e0, (f32)r0);
  for (int k = 0; k < limit; k++) {
    Table t(1, p); vertices_into(t, p); Table faces(1, p); for (int f = 0; f < nf; f++) put(faces, f, true);
    for (int v = 0; v < nv; v++) if (!still[v]) d[v] = {0, 0, 0};  // a vertex that has become still keeps its last step (its box: the text's §8.6)
    location_term(par["location"]); intensity_term(par["intensity"], sigma); other_term(par["surf_repulse"], fixed); aim_term(par["tps"]); average(averages); whole_spring(par["spring"]);
    if (par["nzr"] > 0 || par["hinge"] > 0) edge_terms(par["nzr"], par["hinge"], number);
    if (par["repulse"]) repulsion_term(par["repulse"], t);
    normal_spring(par["nspring"]); curvature_term(par["curv"]); tangential_spring(par["tspring"]);
    f64 r, e, used; bool done;
    do {
      std::vector<V3> before = p; used = dt; step(dt, 0.3f, faces); metric(); r = place ? location_error() : rms_error(); if (place) printf("#@%% %2d loc cost weight=%g, cost = %14.12lf\n", number, par["location"], r); e = sse(area0); done = true;
      if (place) { if (!par["fit"] && (r0 - r) / r0 < 1e-4) { halvings++; dt *= 0.5; printf("rms = %5.4f/%5.4f, sse=%2.1f/%2.1f, time step reduction %d of 3 to %2.3f  1 0 0\n", r, r0, e, e0, halvings, dt); } break; }
      bool x = 100 * (e0 - e) / e0 < 1e-4, y = r > r0 - 0.05;
      if (x || y) {
        halvings++; dt *= 0.5; printf("rms = %5.4f/%5.4f, sse=%2.1f/%2.1f, time step reduction %d of 3 to %2.3f  0 %d %d\n", r, r0, e, e0, halvings, dt, x, y);
        if (r > r0) { printf("   RMS increased, rejecting step\n"); p = before; metric(); done = halvings > 2; }
      }
    } while (!done);
    printf("%3.3d: dt: %2.4f, sse=%2.1f, rms=%2.3f (%2.3f%%)\n", ++number, used, (f32)e, (f32)r, 100 * (r0 - r) / r0); fflush(stdout);
    fprintf(stderr, "## step %d: %d refused, %d turned\n", k + 1, refused, turned);
    if (halvings > 2) { printf("  maximum number of reductions reached, breaking from loop\n"); break; }
    e0 = e; r0 = r;
  }
}
// ------------------------------------------------------------------ the targets on a second contrast (specs/freesurfer-mris-place-surface.md §9)
static std::vector<f32> second, first;
static void through(const f32 *m, f64 x, f64 y, f64 z, f64 *q) { f32 v[4] = {(f32)x, (f32)y, (f32)z, 1}; for (int i = 0; i < 3; i++) { f32 s = 0; for (int k = 0; k < 4; k++) { f32 t = m[4 * i + k] * v[k]; s = s + t; } q[i] = s; } }
static f64 linear(const f32 *v, int w, int h, int e, const f64 *q, f64 beyond = 0) {  // specs/freesurfer-volume.md §15
  f64 a[3] = {q[0], q[1], q[2]}; int n_[3] = {w, h, e}, lo[3], hi[3]; f64 u[3];
  bool whole = true; for (int i = 0; i < 3; i++) if (!(fabs((int)a[i] - a[i]) < 1.1920928955078125e-07)) whole = false;
  for (int i = 0; i < 3; i++) { int k = (int)(a[i] < 0 ? a[i] - 0.5 : a[i] + 0.5); if (k < 0 || k >= n_[i]) return beyond; if (whole) lo[i] = k; }
  if (whole) return v[((size_t)lo[2] * h + lo[1]) * w + lo[0]];
  for (int i = 0; i < 3; i++) { if (a[i] >= n_[i]) a[i] = n_[i] - 1.0; if (a[i] < 0) a[i] = 0; lo[i] = (int)a[i]; hi[i] = std::min(n_[i] - 1, lo[i] + 1); u[i] = a[i] - lo[i]; }
  f64 X = 1 - u[0], Y = 1 - u[1], Z = 1 - u[2]; auto g = [&](int x, int y, int z) { return (f64)v[((size_t)z * h + y) * w + x]; };
  return X * Y * Z * g(lo[0], lo[1], lo[2]) + X * Y * u[2] * g(lo[0], lo[1], hi[2]) + X * u[1] * Z * g(lo[0], hi[1], lo[2]) + X * u[1] * u[2] * g(lo[0], hi[1], hi[2]) + u[0] * Y * Z * g(hi[0], lo[1], lo[2]) + u[0] * Y * u[2] * g(hi[0], lo[1], hi[2]) + u[0] * u[1] * Z * g(hi[0], hi[1], lo[2]) + u[0] * u[1] * u[2] * g(hi[0], hi[1], hi[2]);
}
static void second_targets() {
  const bool t2 = par["mm"] == 1, left = par["left"]; static std::vector<char> found_once(nv, 0); static const std::vector<V3> begin = p; const std::vector<V3> now = p;
  const f64 in_lo = par["mm_min_inside"], in_hi = par["mm_max_inside"], out_lo = par["mm_min_outside"], out_hi = par["mm_max_outside"], step = std::min(0.1, (f64)(xsize / 2)), most = 3;
  std::vector<int> lab = seg; int zeroed = 0;
  if (t2) { for (size_t i = 0; i < lab.size(); i++) if ((lab[i] == 3 || lab[i] == 42) && 1.1 * (f64)first[i] > (f64)second[i]) lab[i] = 0, zeroed++; printf("Changed %d aseg cortex voxels to 0\n", zeroed); }
  MRI *seg_ = library::labels(lab); const library::Volume near_l = library::distances(seg_, 3), near_r = library::distances(seg_, 42), W_ = library::interior(&white[0].x);
  for (int k = 0; k < 2; k++) { std::vector<V3> q = p; for (int v = 0; v < nv; v++) { if (still[v]) continue; V3 s = p[v]; f32 c = 0; for (int j = 0; j < n1[v]; j++) { int u = nb[v][j]; if (still[u]) continue; c++; s = s + p[u]; } c++; q[v] = {s.x / c, s.y / c, s.z / c}; } p = q; }
  metric(); const library::Volume P_ = library::interior(&p[0].x); p = now;  // the normals stay those of the surface averaged twice
  f64 lo_in = in_lo, hi_in = in_hi, lo_out = out_lo, hi_out = out_hi; int inwards = 0, outwards = 0; const int half = 7;  // voxels of 1 mm
  targ = p;
  for (int v = 0; v < nv; v++) {
    if (still[v]) continue;
    f64 q[3]; voxel(p[v].x, p[v].y, p[v].z, q); int c[3]; for (int i = 0; i < 3; i++) c[i] = (int)(q[i] < 0 ? q[i] - 0.5 : q[i] + 0.5);
    const library::Cortex g = library::cortex(seg_, c, half); const int nb_ = g.count.size(); lo_out = out_lo;
    int top = -1; { f32 m = 0; for (int b = 0; b < nb_; b++) if (g.count[b] > m) m = g.count[b], top = b; }
    auto down = [&](f64 share) { f64 t = (top < 0 ? 0.0f : g.count[top]) * share; int b = top - 1; for (; b >= 0; b--) if (g.count[b] < t) break; return b; };
    auto up = [&](f64 share) { f64 t = (top < 0 ? 0.0f : g.count[top]) * share; int b = top + 1; for (; b < nb_; b++) if (g.count[b] < t) break; return b; };
    if (t2) {
      int b = up(0.01); if (b < nb_) { hi_in = g.bin[b]; if (hi_in < g.mean + 2 * g.sigma) hi_in = g.mean + 2 * g.sigma; hi_in = std::min(hi_in, in_hi); }
      b = down(0.1); lo_in = b >= 0 ? g.bin[b] : 0; if (lo_in > g.mean - g.sigma) lo_in = g.mean - g.sigma; lo_in = std::max(lo_in, in_lo);
      b = up(0.5); if (b < nb_) hi_out = std::min((f64)g.bin[b], out_hi);
      b = down(0.5); lo_out = std::min(b >= 0 ? (f64)g.bin[b] : 0.0, out_lo);
    } else {
      int cc[3] = {(int)q[0], (int)q[1], (int)q[2]}; bool cer = false; for (int z = -3; z <= 3; z++) for (int y = -3; y <= 3; y++) for (int x = -3; x <= 3; x++) { int a[3] = {cc[0] + x, cc[1] + y, cc[2] + z}, e[3] = {W, H, D}; for (int i = 0; i < 3; i++) a[i] = std::min(std::max(a[i], 0), e[i] - 1); int l = lab[((size_t)a[2] * H + a[1]) * W + a[0]]; if (l == 8 || l == 47) cer = true; }
      int b = down(0.01); lo_in = in_lo + 20 * cer; if (b >= 0) lo_in = std::max((f64)g.bin[b], lo_in);
      b = down(0.5); lo_out = out_lo + 20 * cer; if (b >= 0) lo_out = std::max((f64)g.bin[b], lo_out);
    }
    f64 nx = p[v].x - white[v].x, ny = p[v].y - white[v].y, nz = p[v].z - white[v].z, thick = sqrt((nx * nx + ny * ny) + nz * nz); nx /= thick; ny /= thick; nz /= thick;
    if (fabs(thick) < 1.1920928955078125e-07) continue;
    auto at_second = [&](f64 x, f64 y, f64 z) { f64 k[3]; voxel(x, y, z, k); return linear(second.data(), W, H, D, k); };
    auto in_map = [&](const library::Volume &m, f64 x, f64 y, f64 z, f64 *k) { through(m.m, x, y, z, k); return linear(m.v.data(), m.w, m.h, m.d, k, 100); };
    auto label_at = [&](f64 x, f64 y, f64 z, f64 *k) { voxel(x, y, z, k); int a[3]; for (int i = 0; i < 3; i++) { a[i] = (int)(k[i] < 0 ? k[i] - 0.5 : k[i] + 0.5); if (a[i] < 0) return 0; } const size_t at = ((size_t)a[2] * H + a[1]) * W + a[0]; if (at >= lab.size()) printf("## a label past the last voxel (memory)\n"); return at < lab.size() ? lab[at] : 0; };
    auto theirs = [&](int l) { return left ? one_of(l, {42, 41, 53, 54, 51, 52, 50, 43, 44, 47, 46, 49, 62, 63, 60, 58}) : one_of(l, {3, 2, 17, 18, 12, 13, 11, 4, 5, 8, 7, 10, 30, 31, 28, 26}); };
    f64 t = std::min(0.5, thick / 2), x = white[v].x + t * nx, y = white[v].y + t * ny, z = white[v].z + t * nz, k[3], last = 0; bool out = false, bad = false;
    for (; t <= thick; t += step) {
      x = white[v].x + t * nx; y = white[v].y + t * ny; z = white[v].z + t * nz;
      f64 i = at_second(x, y, z); if (i <= 0) continue;
      f64 far_ = in_map(W_, x, y, z, k); if (far_ <= 0) break; if (far_ <= 1) continue;
      if (i < lo_in && i > (int)(lo_out * .75 + 0.5) && !out) continue;
      if (i >= lo_in && !out) last = i, out = true;
      if (theirs(label_at(x, y, z, k))) { bad = true; break; }
      if (t2 && far_ > xsize && i < last && i < g.mean - 2 * g.sigma) { bad = true; break; }
      if (t2 && far_ > xsize && i > last && i > g.mean + 2 * g.sigma) { f64 u = t + 1; if (at_second(white[v].x + u * nx, white[v].y + u * ny, white[v].z + u * nz) < lo_in) { bad = true; break; } }
      last = i; if (i < lo_in || i > hi_in) { bad = true; break; }
    }
    auto value_there = [&]() { val[v] = at_second(targ[v].x, targ[v].y, targ[v].z); val2[v] = 2; };  // what --intensity pulls at
    if (bad) { inwards++; targ[v] = {(f32)(x - nx * step / 2), (f32)(y - ny * step / 2), (f32)(z - nz * step / 2)}; found_once[v] = 1; value_there(); continue; }
    out = false; bool beyond = false, found = true; f64 grazed = 0, before = in_map(P_, p[v].x, p[v].y, p[v].z, k);
    for (t = 0; t <= most; t += step) {
      x = p[v].x + t * n[v].x; y = p[v].y + t * n[v].y; z = p[v].z + t * n[v].z;
      f64 a = in_map(W_, x, y, z, k); bool gone = false; int e[3] = {W_.w, W_.h, W_.d}; for (int i = 0; i < 3; i++) { int m = (int)(k[i] < 0 ? k[i] - 0.5 : k[i] + 0.5); if (m < 0 || m >= e[i]) gone = true; }
      if (gone || a > 0) out = true; else if (!out) { grazed = t; continue; }
      f64 i = at_second(x, y, z), b = in_map(P_, x, y, z, k);
      if (b - before < -step) { if (i > lo_out && i < hi_out) found = false, t = 0; break; }
      if (b > P_.size) beyond = true; else if (beyond && (b < P_.size || b < before)) { t = 0; found = false; break; }
      before = b;
      if (out && a <= 0) { if (t - grazed > .5) { t = 0; found = false; break; } grazed = t; }
      if (i < 0) continue;
      int l = label_at(x, y, z, k); if (theirs(l)) break;
      if (l == 0 || l == 255 || l == 190 || l == 191) { f64 dl = linear(near_l.v.data(), W, H, D, k, 100), dr = linear(near_r.v.data(), W, H, D, k, 100); if ((left ? dr : dl) <= (left ? dl : dr) + 0.1) break; }
      if (l == 8 || l == 47) { found = false; break; }
      if ((i < lo_in && a > 1.2) || i > hi_in) break;
    }
    if (!found || t > most) {
      found = true; x = p[v].x + 0.5 * n[v].x; y = p[v].y + 0.5 * n[v].y; z = p[v].z + 0.5 * n[v].z; int l = label_at(x, y, z, k); if (l == 8 || l == 47 || theirs(l)) found = false;
      f64 i = at_second(x, y, z); if (i < lo_out || i > hi_out) found = false; t = found ? 0.5 + step : 0;
    }
    if (found) { t -= step; outwards++; targ[v] = {(f32)(p[v].x + t * n[v].x), (f32)(p[v].y + t * n[v].y), (f32)(p[v].z + t * n[v].z)}; found_once[v] = 1; }
    else targ[v] = found_once[v] ? p[v] : begin[v];
    value_there();
  }
  printf("%d surface locations found to contain inconsistent values (%d in, %d out)\n", inwards + outwards, inwards, outwards); fflush(stdout);
}
// ------------------------------------------------------------------ the targets on several volumes (--mm-refine: the text's §16)
static std::vector<f32> plain;  // the T1 given beside the T2
static void refine_targets() {
  const int N = 12; const f32 wide = 0.4f, narrow = 0.3f, g = par.count("min_p") ? par["min_p"] : 20; const f64 P = 1.0 / pow(10, g), Q = 1.0 / pow(10, g / 3.0);
  const std::vector<f32> *image[2] = {&plain, &second}; const int images = 2;
  std::vector<uint8_t> wm(plain.size()), vessel(plain.size());
  for (size_t i = 0; i < plain.size(); i++) { f32 a = plain[i], b = second[i]; wm[i] = 1.3 * a > b && a + b >= 180 && a > 80 && b > 80; vessel[i] = (1.4f * a > b && a + b < 180) || (a < 80 && b < 80) || (a > 110 && b > 110); }
  // each vertex's cortex: the means and deviations over the vertices up to nine links away
  std::vector<f32> middle_[2], spread[2];
  for (int k = 0; k < images; k++) {
    std::vector<std::vector<f64>> own(nv);
    for (int v = 0; v < nv; v++) {
      f32 x = p[v].x - white[v].x, y = p[v].y - white[v].y, z = p[v].z - white[v].z;
      for (int i = 2; i < 7; i += 2) { f64 q[3]; voxel(p[v].x - x / i, p[v].y - y / i, p[v].z - z / i, q); f64 a = sample(*image[k], q), b = sample(wm, q); if (a > 30 && a < 300 && b < .3) own[v].push_back(a); }
    }
    std::vector<int> met(nv, -1), ring, all;
    for (int v = 0; v < nv; v++) {
      all.assign(1, v); met[v] = v; size_t from = 0;
      for (int hop = 1; hop < 10; hop++) { size_t to = all.size(); for (size_t i = from; i < to; i++) for (int j = 0; j < n1[all[i]]; j++) { int u = nb[all[i]][j]; if (met[u] != v) met[u] = v, all.push_back(u); } from = to; }
      f64 m = 0, s = 0; size_t c = 0; for (int u : all) for (f64 a : own[u]) m += a, c++;
      m /= c; for (int u : all) for (f64 a : own[u]) s += ((f64)(f32)a - m) * ((f64)(f32)a - m); s /= c; s = sqrt(s); middle_[k].push_back(m); spread[k].push_back(s);
    }
  }
  library::around_begin(&p[0].x, still.data());
  std::vector<f32> ps(61), mag(61), vs(61), ws(61), ls(61); const bool faithful = !par["corrected"];
  for (int v = 0; v < nv; v++) {
    targ[v] = p[v]; still[v] = 1; library::hold(v, true); std::fill(ps.begin(), ps.end(), 0); std::fill(mag.begin(), mag.end(), 0); if (!faithful) for (auto *l : {&vs, &ws, &ls}) std::fill(l->begin(), l->end(), 0);
    f64 a[3], b[3]; voxel(p[v].x, p[v].y, p[v].z, a); voxel((f32)(p[v].x + n[v].x), (f32)(p[v].y + n[v].y), (f32)(p[v].z + n[v].z), b);
    f64 d_[3] = {b[0] - a[0], b[1] - a[1], b[2] - a[2]}; f32 l = sqrt(d_[0] * d_[0] + d_[1] * d_[1] + d_[2] * d_[2]); for (f64 &x : d_) x /= l;
    auto sq = [](f32 x) { return (f32)((f64)x * (f64)x); }; const f32 away = sq(p[v].x - white[v].x) + sq(p[v].y - white[v].y) + sq(p[v].z - white[v].z);
    int others = 0; const f64 len = sqrt((f64)n[v].x * n[v].x + (f64)n[v].y * n[v].y + (f64)n[v].z * n[v].z);
    for (int t = 1; t < 5; t++) {
      int u = library::close_to(p[v].x + (t * .5) * n[v].x / len, p[v].y + (t * .5) * n[v].y / len, p[v].z + (t * .5) * n[v].z / len); if (u <= 0) continue;
      bool own = u == v; for (int j = 0; j < n1[v]; j++) own |= nb[v][j] == u; others += !own;
    }
    auto at_ = [&](int i, f64 *q) { q[0] = (f32)(a[0] + d_[0] * (i - N) * wide); q[1] = (f32)(a[1] + d_[1] * (i - N) * wide); q[2] = (f32)(a[2] + d_[2] * (i - N) * wide); };
    bool high = false; int none = 0;
    for (int i = 0; i <= 2 * N || (i < 61 && ps[i - 1] > P); i++) {
      f64 q[3]; at_(i, q); f64 w = sample(wm, q); vs[i] = sample(vessel, q); ws[i] = w; ls[i] = nearest(q);
      for (int k = 0; k < images; k++) { f64 x = sample(*image[k], q), e = x - middle_[k][v]; f32 like = exp(-(e * e) / (2 * spread[k][v])); mag[i] += fabs(slope(*image[k], q, d_[0], d_[1], d_[2], narrow)) / images; ps[i] += (1 - w) * like; }
      if (ps[i] > .5) high = true; if (high && ps[i] == 0) none++; else none = 0; if (none == 2) break;
    }
    if (!(away > 1 && others <= 3)) continue;
    still[v] = 0; library::hold(v, false); f32 best = 0; int last = 0, empty = 0;
    for (int i = 1; i < N + 1 || (ps[i - 1] > P && i < 60); i++) {
      const int l = ls[i]; const f32 next = ls[i + 1]; bool met = false, crossed = false;
      if (l == 53 || l == 17 || l == 16 || l == 47 || l == 8 || (l != 2 && l != 41 && ws[i] < .1 && vs[i + 1] > .1 && ws[i + 1] < .01)) met = true;
      else if ((next > 1000 && last > 1000 && fabs(next - last) > 900) || (next == 42 && last == 3) || (next == 3 && last == 42)) crossed = true;
      if (l == 0) empty++;
      if ((mag[i] > best && ps[i] > P) || met || (crossed && mag[i] * 1.5 > best) || (crossed && empty < 3 && best < 5)) {
        int w = i; bool good = true; for (; w > 0 && good && (ps[w - 1] < Q || w == i); w--) good = ps[w - 1] >= ps[w] && vs[w] < .1;
        if (((w > 0 && ps[w - 1] > Q) || good || (met && ps[i - 1] > 0.0001)) && l != 41 && l != 2) { best = mag[i]; f64 q[3], r[3]; at_(i, q); library::place_of(q[0], q[1], q[2], r); targ[v] = {(f32)r[0], (f32)r[1], (f32)r[2]}; }
      }
      if (met || crossed) break;
      if (l) last = l, empty = 0;
    }
  }
  library::around_end();
}
// ------------------------------------------------------------------ the rarer options (the text's §15)
static void cover_volume() {  // --cover-seg
  const bool pial = par["pial"], left = par["left"]; std::vector<int> l = seg;
  for (int &x : l) x = one_of(x, {16, 14, 77}) || (left ? one_of(x, {2, 10, 11, 13, 12, 28, 4, 25, 26, 78, 81, 30}) || (pial && x == 3) : one_of(x, {41, 49, 50, 52, 51, 60, 43, 57, 58, 79, 82, 62}) || (pial && x == 42));
  MRI *m = library::labels(l); cover = library::distances(m, 1, 20).v; MRIfree(&m); const f32 k = (pial ? 5.0 : 100.0) / xsize; for (f32 &x : cover) x = x * k;
  for (int v = 0; v < nv; v++) if (!still[v]) val[v] = 0;
}
static void zero_targets() {  // --cbv-zero
  const f64 half = xsize / 2.0; printf("CBVplaceConst(): dmin -2 dmax 5 dstep %g\n", half);
  std::fill(still.begin(), still.end(), 0); std::fill(val.begin(), val.end(), 0.0f);
  for (int v = 0; v < nv; v++) {
    f64 least = 10e10, at = 0; int k = 0; for (f64 t = -2; t <= 5; t += half, k++) { f64 q[3]; voxel(p[v].x + t * n[v].x, p[v].y + t * n[v].y, p[v].z + t * n[v].z, q); f64 e = fabs(0.0 - (f64)(f32)sample(targets, q)); if (e < least) least = e, at = -2 + k * half; }
    targ[v] = {(f32)(p[v].x + at * n[v].x), (f32)(p[v].y + at * n[v].y), (f32)(p[v].z + at * n[v].z)};
  }
}
static f32 area_of(int f) {
  V3 a = p[face[3 * f]] - p[face[3 * f + 2]], b = p[face[3 * f + 1]] - p[face[3 * f]]; f32 x = -b.y * a.z + a.y * b.z, y = b.x * a.z - a.x * b.z, z = -b.x * a.y + a.x * b.y; f32 l = sqrtf(x * x + y * y + z * z); return fabs(l) / 2.0;
}
static void shrink_faces(f64 z) {  // --shrink
  auto said = [&](const char *name, f64 *s) {
    long double a = 0, b = 0; int c = 0; f64 lo = 0, hi = 0; for (int f = 0; f < nf; f++) { if (still[face[3 * f]] || still[face[3 * f + 1]] || still[face[3 * f + 2]]) continue; f64 x = farea[f]; if (!c || x < lo) lo = x; if (!c || x > hi) hi = x; a += x; b += x * x; c++; }
    s[0] = a / c; s[1] = sqrtl(b / c - s[0] * s[0]); s[2] = lo; s[3] = hi; printf("Shrink %s %d %g %g %g %g\n", name, c, s[0], s[1], lo, hi);
  };
  f64 s[4]; metric(); said("Pre: ", s); const f64 mean = s[0], limit = mean + z * s[1]; f64 top = s[3]; printf("MRISshrinkFaces(): %g %g %g %g %g\n", mean, s[1], z, limit, top); if (top < limit) return;
  int rounds = 0;
  while (top > limit) {
    rounds++; int f = 0; top = 0; for (int g = 0; g < nf; g++) if (farea[g] > top) f = g, top = farea[g];
    const f64 k = 1 - sqrt(mean / farea[f]); V3 to[3];
    for (int c = 0; c < 3; c++) {
      V3 a = p[face[3 * f + c]], b = p[face[3 * f + (c + 1) % 3]], d_ = p[face[3 * f + (c + 2) % 3]]; f64 w[3] = {(a.x + b.x + d_.x) / 3.0 - a.x, (a.y + b.y + d_.y) / 3.0 - a.y, (a.z + b.z + d_.z) / 3.0 - a.z}, l = sqrt(w[0] * w[0] + w[1] * w[1] + w[2] * w[2]);
      to[c] = {(f32)(a.x + k * l * (w[0] / l)), (f32)(a.y + k * l * (w[1] / l)), (f32)(a.z + k * l * (w[2] / l))};
    }
    for (int c = 0; c < 3; c++) p[face[3 * f + c]] = to[c];
    f64 most = 0; for (int c = 0; c < 3; c++) for (int g : at[face[3 * f + c]]) { farea[g] = area_of(g); most = std::max(most, (f64)farea[g]); }
    if (most > top) top = most;
  }
  printf("iter = %d\n", rounds); metric(); said("Post:", s);
}
static M4 own;  // from the scanner's coordinates to the surface's own
static int run(int argc, char **argv) {
  if (argc != 2) return 2;
  dir = argv[1];
  { auto t = slurp("param.txt"); t.push_back(0); char *s = t.data(), name[64]; f64 v; int k; while (sscanf(s, "%63s %lf%n", name, &v, &k) == 2) par[name] = v, s += k; }
  { auto t = slurp("geometry.txt"); t.push_back(0); char *s = t.data(); f32 g[2][18]; for (int i = 0; i < 36; i++) g[i / 18][i % 18] = strtof(s, &s); M = times(inverse(scanner(g[0], true)), times(scanner(g[1], true), inverse(scanner(g[1], false)))); own = times(scanner(g[1], false), inverse(scanner(g[1], true))); }
  W = par["width"]; H = par["height"]; D = par["depth"]; xsize = par["xsize"]; vsize = par["vsize"];
  auto bytes = [](const char *f) { auto b = slurp(f); return Bytes(b.begin(), b.end()); };
  targets = bytes("targets.u8"); moves = bytes("moves.u8"); targets0 = targets; for (auto &v : targets0) if (v == 255) v = 0;
  if (par["stop"]) stop = bytes("stop.u8");
  if (par.count("alt_low")) special = slurp("special.u8");
  if (par["mm"]) { library::read(dir + "/surf", dir + "/second.mgz"); second = library::values(library::second); auto b = slurp("first.u8"); for (char c : b) first.push_back((unsigned char)c); b = slurp("raw.u8"); for (char c : b) plain.push_back((unsigned char)c); }
  if (par["cover"]) library::read(dir + "/surf", dir + "/first.mgz");
  if (par["tps"]) { if (!par["mm"]) library::read(dir + "/surf", ""); auto t = slurp("points.txt"); t.push_back(0); char *s = t.data(), *e; for (;;) { f32 v = strtof(s, &e); if (e == s) break; points_given.push_back(v); s = e; }
    if (par["tps_scanner"]) for (size_t i = 0; i < points_given.size(); i += 3) { f32 q[3]; for (int k = 0; k < 3; k++) { q[k] = 0; for (int j = 0; j < 4; j++) { f32 x = own[k][j] * (j < 3 ? (f32)points_given[i + j] : 1.0f); q[k] = q[k] + x; } } for (int k = 0; k < 3; k++) points_given[i + k] = q[k]; } }
  { auto b = slurp("seg.i32"); seg.resize(b.size() / 4); memcpy(seg.data(), b.data(), b.size()); }
  {
    auto b = slurp("surf"); size_t k = 3; while (!(b[k] == '\n' && b[k + 1] == '\n')) k++; k += 2;
    auto be = [&](size_t i) { const unsigned char *u = (unsigned char *)&b[i]; return (int32_t)((uint32_t)u[0] << 24 | u[1] << 16 | u[2] << 8 | u[3]); };
    nv = be(k); nf = be(k + 4); k += 8; p.resize(nv); face.resize(3 * nf); for (int v = 0; v < nv; v++) for (int c = 0; c < 3; c++, k += 4) { int32_t i = be(k); memcpy((f32 *)&p[v] + c, &i, 4); }
    for (int i = 0; i < 3 * nf; i++, k += 4) face[i] = be(k);
  }
  at.resize(nv); corner.resize(nv); nb.resize(nv); n1.resize(nv); n2.resize(nv); n.assign(nv, {0, 0, 0}); d = o = targ = n; farea.assign(nf, 0); crop.assign(nv, 0); mark = crop; seen.assign(nf, 0);
  val.assign(nv, -1); val2.assign(nv, 0); dep = val2; still.assign(nv, 0);
  for (int i = 0; i < 3 * nf; i++) at[face[i]].push_back(i / 3), corner[face[i]].push_back(i % 3);
  for (int v = 0; v < nv; v++) { for (size_t j = 0; j < at[v].size(); j++) for (int s : {2, 1}) { int w = face[3 * at[v][j] + (corner[v][j] + s) % 3]; if (std::find(nb[v].begin(), nb[v].end(), w) == nb[v].end()) nb[v].push_back(w); } n1[v] = nb[v].size(); }
  std::vector<int> seen2(nv, -1);
  for (int v = 0; v < nv; v++) { seen2[v] = v; for (int w : nb[v]) seen2[w] = v; std::vector<int> more; for (int j = 0; j < n1[v]; j++) for (int i = 0; i < n1[nb[v][j]]; i++) { int w = nb[nb[v][j]][i]; if (seen2[w] != v) seen2[w] = v, more.push_back(w); } n2[v] = n1[v] + more.size(); nb[v].insert(nb[v].end(), more.begin(), more.end()); }
  if (par["fit"]) {  // --fit: the text's §12
    std::fill(val.begin(), val.end(), 0.0f); n2 = n1; for (int v = 0; v < nv; v++) nb[v].resize(n1[v]); par["steps"] = 10; metric(); targ = white = other = p; make_edges(); rest = mean_length(); printf("edge len %g\n", mean_length());
    for (int k = 1; k <= (int)par["fit"]; k++) printf("#@# nthiter %d ====================================\n", k), positioning(0, 0), metric();
    FILE *f = fopen((dir + "/out.f32").c_str(), "wb"); fwrite(p.data(), 12, nv, f); fclose(f); return 0;
  }
  auto points = [&](const char *f) { auto b = slurp(f); std::vector<V3> q(nv); memcpy(q.data(), b.data(), b.size()); return q; };
  metric();
  for (int k = 0; k < (int)par["smooth"]; k++) { std::vector<V3> q = p; for (int v = 0; v < nv; v++) { V3 s = p[v]; for (int j = 0; j < n1[v]; j++) s = s + p[nb[v][j]]; f32 c = n1[v] + 1; q[v] = {s.x / c, s.y / c, s.z / c}; } p = q; }
  metric(); remove_crossings(); metric();  // the quality lines make the normals anew
  if (par["pin"]) white = points("white.f32"), other = points("other.f32"); else white = other = p;
  { auto b = slurp("still.u8"); still.assign(b.begin(), b.end()); }
  if (par["midline"]) freeze();
  if (par["nzr"] > 0 || par["hinge"] > 0) { make_edges(); rest = mean_length(); }
  f64 sigma = 2; int averages = par["averages"], last = par["last_averages"], scale = 0;
  for (; averages >= last; averages /= 2, sigma /= 2, scale++) {
    if (par.count("scales") && scale >= par["scales"]) break;
    printf("Iteration %d =========================================\nn_averages=%d, current_sigma=%g\n", scale, averages, sigma);
    if (par.count("shrink") && scale == 1) shrink_faces(par["shrink"]);
    if (par["midline"]) freeze();
    if (par["cover"] && !scale) cover_volume();
    if (par["refine"]) { refine_targets(); FILE *f = fopen((dir + "/targ.f32").c_str(), "wb"); fwrite(targ.data(), 12, nv, f); fclose(f); } else if (par["mm"]) second_targets(); else if (par["cbv_zero"]) zero_targets(); else find_targets(sigma);
    positioning(averages, sigma); if (!averages) break;
  }
  if (par["pin"]) { auto b = slurp("pin.u8"); for (int v = 0; v < nv; v++) if (!b[v]) p[v] = white[v]; }
  remove_crossings(); printf("## %d pairs of faces in one plane\n", flat_pairs);
  FILE *f = fopen((dir + "/out.f32").c_str(), "wb"); fwrite(p.data(), 12, nv, f); fclose(f); f = fopen((dir + "/still.out").c_str(), "wb"); fwrite(still.data(), 1, nv, f); fclose(f); return 0;
}
}  // namespace model
int main(int argc, char **argv) { return model::run(argc, argv); }
