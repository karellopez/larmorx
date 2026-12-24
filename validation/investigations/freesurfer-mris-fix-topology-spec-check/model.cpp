// SPDX-License-Identifier: Apache-2.0
// A model of what mris_fix_topology does before its search (recon-all's call): the sphere smoothed, the ambiguous faces, the defects, their borders
// and hulls, written by the spec writer from specs/mris_fix_topology.md §2 and §3 and specs/freesurfer-surfio.md (§6, §16, §19, §36, §40, §87, §136,
// §152, §158.11) alone, to check those texts. CLOSED to the clean room (README.md). Plain loops, one thread.
// Build: g++ -O2 -ffp-contract=off -o model model.cpp
//   model <?h.qsphere.nofix> <output labels> <output borders> <output hulls>
// The outputs are raw little-endian floats, one a vertex; the lines with counts go to standard error as the program's.
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <algorithm>
#include <string>
#include <unordered_map>
#include <vector>
typedef float f32;
typedef double f64;
struct V3 { f32 x, y, z; };
static V3 operator-(V3 a, V3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
static std::vector<V3> p, n;
static std::vector<int> face;
static std::vector<std::vector<int>> at, corner, nb;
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
      for (int w : nb[v]) { p[w].x += h40(t, v, c++); p[w].y += h40(t, v, c++); p[w].z += h40(t, v, c++); }
    }
    todo = keep;
  }
}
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
  p.resize(nv); face.resize(3 * nf); n.assign(nv, {0, 0, 0});
  for (int v = 0; v < nv; v++, k += 12) p[v] = {bef(&b[k]), bef(&b[k + 4]), bef(&b[k + 8])};
  for (int i = 0; i < 3 * nf; i++, k += 4) face[i] = be(&b[k]);
  at.resize(nv); corner.resize(nv); nb.resize(nv);
  for (int i = 0; i < 3 * nf; i++) { at[face[i]].push_back(i / 3); corner[face[i]].push_back(i % 3); }
  for (int v = 0; v < nv; v++)
    for (size_t j = 0; j < at[v].size(); j++)
      for (int s : {2, 1}) {
        int w = face[3 * at[v][j] + (corner[v][j] + s) % 3];
        if (std::find(nb[v].begin(), nb[v].end(), w) == nb[v].end()) nb[v].push_back(w);
      }
  normals(); normals();
  return true;
}
static V3 onto(V3 a)  // §152.1
{
  for (int i = 0; i < 2; i++) {
    f32 s = (a.x * a.x + a.y * a.y) + a.z * a.z;
    f64 k = 100.0 / (f64)sqrtf(s);
    a = {(f32)(a.x * k), (f32)(a.y * k), (f32)(a.z * k)};
  }
  return a;
}
static void sphere()  // options spec §2.3
{
  V3 lo = {10000, 10000, 10000}, hi = {-10000, -10000, -10000};
  for (V3 q : p) { hi = {std::max(hi.x, q.x), std::max(hi.y, q.y), std::max(hi.z, q.z)}; lo = {std::min(lo.x, q.x), std::min(lo.y, q.y), std::min(lo.z, q.z)}; }
  V3 d = {0.0f - 0.5f * (lo.x + hi.x), 0.0f - 0.5f * (lo.y + hi.y), 0.0f - 0.5f * (lo.z + hi.z)};
  for (V3 &q : p) {
    q = {q.x + d.x, q.y + d.y, q.z + d.z};
    f64 x = q.x, y = q.y, z = q.z, l = sqrt(x * x + y * y + z * z), k = fabs(l) < 1.1920928955078125e-07 ? 0 : 1 - 100.0 / l;
    q = {(f32)(x - k * x), (f32)(y - k * y), (f32)(z - k * z)};
  }
  std::vector<V3> to(nv);
  for (int round = 0; round < 5; round++) {
    for (int v = 0; v < nv; v++) {
      V3 s = {0, 0, 0};
      for (int w : nb[v]) s = {s.x + p[w].x, s.y + p[w].y, s.z + p[w].z};
      f32 c = (f32)nb[v].size();
      to[v] = c > 0 ? V3{s.x / c, s.y / c, s.z / c} : p[v];
    }
    for (int v = 0; v < nv; v++) p[v] = onto(to[v]);
  }
}
struct D3 { f64 x, y, z; };
static f64 radius2(D3 c)
{
  f64 s = 0;
  for (V3 q : p) { f64 x = q.x - c.x, y = q.y - c.y, z = q.z - c.z; s += (x * x + y * y) + z * z; }
  return s / nv;
}
static f64 energy(D3 c, f64 r2)
{
  f64 s = 0;
  for (V3 q : p) { f64 x = q.x - c.x, y = q.y - c.y, z = q.z - c.z, e = (((y * y) + (x * x)) + (z * z)) - r2; s += e * e; }
  return s;
}
static void centre()  // §19
{
  D3 lo = {10000, 10000, 10000}, hi = {-10000, -10000, -10000};
  for (V3 q : p) { hi = {std::max(hi.x, (f64)q.x), std::max(hi.y, (f64)q.y), std::max(hi.z, (f64)q.z)}; lo = {std::min(lo.x, (f64)q.x), std::min(lo.y, (f64)q.y), std::min(lo.z, (f64)q.z)}; }
  D3 c = {(lo.x + hi.x) * 0.5, (lo.y + hi.y) * 0.5, (lo.z + hi.z) * 0.5}, o = {0, 0, 0};
  f64 r2 = radius2(c), E = energy(c, r2), e;
  if ((e = energy(o, 10000)) < E) c = o, r2 = 10000, E = e;
  if ((e = energy(o, radius2(o))) < E) c = o, r2 = radius2(o), E = e;
  f64 last = E + 1;
  int rounds = 0;
  while (E < last) {
    if (++rounds > 100) break;
    last = E;
    D3 g = {0, 0, 0};
    for (V3 q : p) { f64 x = q.x - c.x, y = q.y - c.y, z = q.z - c.z, d = ((x * x + y * y) + z * z) - r2; g = {g.x + x * d, g.y + y * d, g.z + d * z}; }
    g = {g.x / nv, g.y / nv, g.z / nv};
    f64 d = sqrt((g.x * g.x + g.y * g.y) + g.z * g.z), step = 2;
    if (d > 1) g = {g.x / d, g.y / d, g.z / d};
    D3 t = c;
    while (E >= last) {
      step *= 0.5;
      t = {g.x * step + c.x, g.y * step + c.y, g.z * step + c.z};
      E = energy(t, radius2(t));
      d = sqrt((g.x * g.x + g.y * g.y) + g.z * g.z);
      if (step * d < 1e-11) break;
    }
    if (E < last) c = t, r2 = radius2(c);
    else E = energy(c, r2);
  }
  f64 k = sqrt(10000 / r2);
  for (V3 &q : p) q = {(f32)((q.x - c.x) * k), (f32)((q.y - c.y) * k), (f32)((q.z - c.z) * k)};
  for (int i = 0; i < 2; i++)
    for (V3 &q : p) {
      f64 r = (q.y * q.y + q.x * q.x) + q.z * q.z, s = 100 / sqrt(r);
      q = {(f32)(q.x * s), (f32)(q.y * s), (f32)(q.z * s)};
    }
  fprintf(stderr, "Surface centered at (0,0,0) with radius 100.0 in %d iterations\n", rounds);
}
// §136: the table of faces at 1 mm
typedef std::unordered_map<uint64_t, std::vector<int>> Table;
static uint64_t key(int x, int y, int z) { return (uint64_t)x << 42 | (uint64_t)y << 21 | (uint64_t)z; }
static int cell(f64 x) { return (int)(x / 1.0 + 1000); }
struct Cell { int x, y, z; bool operator==(const Cell &o) const { return x == o.x && y == o.y && z == o.z; } };
static Cell where(D3 a) { return {cell(a.x), cell(a.y), cell(a.z)}; }
static void between(Cell a, Cell b, std::vector<Cell> &out)
{
  int sx = b.x >= a.x ? 1 : -1, sy = b.y >= a.y ? 1 : -1, sz = b.z >= a.z ? 1 : -1;
  for (int x = a.x;; x += sx) {
    for (int y = a.y;; y += sy) {
      for (int z = a.z;; z += sz) {
        Cell c = {x, y, z};
        if (!(c == a)) out.push_back(c);
        if (z == b.z) break;
      }
      if (y == b.y) break;
    }
    if (x == b.x) break;
  }
}
static void touched(int f, std::vector<Cell> &out)  // §136.2
{
  out.clear();
  V3 A = p[face[3 * f]], B = p[face[3 * f + 1]], C = p[face[3 * f + 2]];
  D3 a = {A.x, A.y, A.z}, b = {B.x, B.y, B.z}, c = {C.x, C.y, C.z};
  auto sq = [](D3 u, D3 v) { f64 x = u.x - v.x, y = u.y - v.y, z = u.z - v.z; return x * x + y * y + z * z; };
  f64 sb = sq(a, b), sc = sq(a, c), L = sqrt(sb >= sc ? sb : sc);
  int M = (int)ceil(2 * L * 1.0);
  if (M < 1) M = 1;
  D3 db = {(a.x - b.x) / M, (a.y - b.y) / M, (a.z - b.z) / M}, dc = {(a.x - c.x) / M, (a.y - c.y) / M, (a.z - c.z) / M};
  Cell lb = where(b), lc = where(c);
  for (int i = 0; i <= M; i++) {
    if (i) b = {b.x + db.x, b.y + db.y, b.z + db.z}, c = {c.x + dc.x, c.y + dc.y, c.z + dc.z};
    Cell nb_ = where(b), nc = where(c);
    if (i == 0) out.push_back(nb_), out.push_back(nc);
    else {
      if (!(nb_ == lb)) between(lb, nb_, out);
      if (!(nc == lc)) between(lc, nc, out);
      lb = nb_; lc = nc;
    }
    if (nb_ == nc) continue;
    f64 l = sqrt(sq(b, c));
    int R = (int)ceil(2 * l * 1.0);
    if (R < 1) R = 1;
    D3 q = b, d = {(c.x - b.x) * (0.9995 / R), (c.y - b.y) * (0.9995 / R), (c.z - b.z) * (0.9995 / R)};
    Cell last = nb_;
    for (int k = 0; k < R; k++) {
      q = {q.x + d.x, q.y + d.y, q.z + d.z};
      Cell now = where(q);
      if (!(now == last)) between(last, now, out), last = now;
    }
  }
  std::vector<Cell> once;
  for (Cell x : out) if (std::find(once.begin(), once.end(), x) == once.end()) once.push_back(x);
  out = once;
}
static D3 cross(D3 a, D3 b) { return {a.y * b.z - b.y * a.z, a.z * b.x - b.z * a.x, a.x * b.y - b.x * a.y}; }
static f64 dot(D3 a, D3 b) { return (a.x * b.x + a.y * b.y) + a.z * b.z; }
static bool crossing(int p1, int p2, int q1, int q2)  // §36
{
  if (p1 == q1 || p1 == q2 || p2 == q1 || p2 == q2) return false;
  auto wide = [](V3 v) { return D3{v.x, v.y, v.z}; };
  auto less = [](D3 a, D3 b) { return D3{a.x - b.x, a.y - b.y, a.z - b.z}; };
  D3 u0 = wide(p[p1]), u1 = wide(p[p2]), u2 = wide(p[q1]), u3 = wide(p[q2]), n0 = cross(u0, u1), n1 = cross(u2, u3);
  f64 a0 = dot(u0, n1), a1 = dot(u1, n1), a2 = dot(u2, n0), a3 = dot(u3, n0);
  if (fabs(a0) < 1e-7 || fabs(a1) < 1e-7 || fabs(a2) < 1e-7 || fabs(a3) < 1e-7) {
    auto half = [](V3 a, V3 b) { return D3{(f64)(a.x + b.x) / 2, (f64)(a.y + b.y) / 2, (f64)(a.z + b.z) / 2}; };
    D3 g0 = half(p[p1], p[p2]), g1 = half(p[q1], p[q2]);
    n0 = cross(g0, wide(p[p2] - p[p1])); n1 = cross(g1, wide(p[q2] - p[q1]));
    u0 = less(u0, g1); u1 = less(u1, g1); u2 = less(u2, g0); u3 = less(u3, g0);
    a0 = dot(u0, n1); a1 = dot(u1, n1); a2 = dot(u2, n0); a3 = dot(u3, n0);
  }
  f64 a = a0 * a1, b = a2 * a3;
  if (a > 0) return false;
  if (a < 0) return !(b > 0);
  if (b > 0) return false;
  if (b < 0) return true;
  D3 u = {((u0.x + u1.x) + u2.x) + u3.x, ((u0.y + u1.y) + u2.y) + u3.y, ((u0.z + u1.z) + u2.z) + u3.z}, n2 = cross(u, n0);
  f64 c0 = dot(u0, n2), c1 = dot(u1, n2), c2 = dot(u2, n2), c3 = dot(u3, n2);
  return std::max(c2, c3) >= std::min(c0, c1) && std::min(c2, c3) <= std::max(c0, c1);
}
struct Defect { std::vector<int> in, border, hull; };
static void write(const char *name, const std::vector<f32> &v)
{
  FILE *fp = fopen(name, "wb");
  fwrite(v.data(), 4, v.size(), fp);
  fclose(fp);
}
static std::vector<Defect> D;
static bool defects(const char *name, const char *labels, const char *borders, const char *hulls)
{
  if (!read_surface(name)) return false;
  sphere();
  centre();
  // §3.3: the ambiguous faces
  std::vector<int> mark(nv, 0);
  std::unordered_map<uint64_t, int> edge;
  for (int f = 0; f < nf; f++) for (int k = 0; k < 3; k++) { uint64_t a = face[3 * f + k], b = face[3 * f + (k + 1) % 3]; edge[std::min(a, b) << 32 | std::max(a, b)]++; }
  for (auto &e : edge) if (e.second != 2) mark[e.first >> 32] = mark[(uint32_t)e.first] = 1;
  Table T;
  std::vector<Cell> cells;
  for (int f = 0; f < nf; f++) { touched(f, cells); for (Cell c : cells) T[key(c.x, c.y, c.z)].push_back(f); }
  std::vector<int> seen(nf, -1);
  int ambiguous = 0;
  for (int f = 0; f < nf; f++) {
    f64 lo[3] = {100000, 100000, 100000}, hi[3] = {-100000, -100000, -100000};
    for (int k = 0; k < 3; k++) {
      V3 q = p[face[3 * f + k]];
      f64 c[3] = {q.x, q.y, q.z};
      for (int i = 0; i < 3; i++) lo[i] = c[i] < lo[i] ? c[i] : lo[i], hi[i] = c[i] > hi[i] ? c[i] : hi[i];
    }
    std::vector<int> near, crossed;
    for (f64 x = lo[0]; x <= hi[0]; x += 0.5)
      for (f64 y = lo[1]; y <= hi[1]; y += 0.5)
        for (f64 z = lo[2]; z <= hi[2]; z += 0.5) {
          auto it = T.find(key(cell((f32)x), cell((f32)y), cell((f32)z)));
          if (it == T.end()) continue;
          for (int g : it->second) if (seen[g] != f) seen[g] = f, near.push_back(g);
        }
    for (int g : near) {
      bool hit = false;
      for (int a = 0; a < 3 && !hit; a++)
        for (int b = 0; b < 3 && !hit; b++) hit = crossing(face[3 * f + a], face[3 * f + (a + 1) % 3], face[3 * g + b], face[3 * g + (b + 1) % 3]);
      if (hit) crossed.push_back(g);
    }
    if (crossed.empty()) continue;
    ambiguous++;
    crossed.push_back(f);
    for (int g : crossed) for (int k = 0; k < 3; k++) mark[face[3 * g + k]] = 1;
  }
  fprintf(stderr, "%d ambiguous faces found in tessellation\n", ambiguous);
  // §3.4: the defects
  for (int v = 0; v < nv; v++) {
    if (mark[v] != 1) continue;
    Defect d;
    d.in.push_back(v);
    mark[v] = 3;
    for (size_t i = 0; i < d.in.size(); i++)
      for (int w : nb[d.in[i]]) if (mark[w] == 1) mark[w] = 3, d.in.push_back(w);
    D.push_back(d);
  }
  auto around = [&](Defect &d) {
    d.border.clear();
    std::vector<int> got;
    for (int v : d.in) for (int w : nb[v]) if (!mark[w]) mark[w] = -1, d.border.push_back(w);
    for (int w : d.border) mark[w] = 0;
  };
  for (Defect &d : D) around(d);
  fprintf(stderr, "%zu defects found, arbitrating ambiguous regions...\n", D.size());
  // §3.6: neighbours joined
  for (size_t i = 0; i < D.size(); i++) for (int v : D[i].in) mark[v] = (int)i + 1;
  for (size_t i = 0; i < D.size(); i++)
    for (bool again = !D[i].in.empty(); again;) {
      again = false;
      std::vector<int> count(D.size(), 0);
      for (int v : D[i].border) for (int w : nb[v]) if (mark[w] && mark[w] != (int)i + 1) count[mark[w] - 1]++;
      for (size_t j = 0; j < D.size(); j++)
        if (count[j] >= 2) {
          fprintf(stderr, "      -merging segment %zu into %zu\n", j, i);
          D[i].in.insert(D[i].in.end(), D[j].in.begin(), D[j].in.end());
          D[j].in.clear();
          again = true;
        }
      if (again) { for (int v : D[i].in) mark[v] = (int)i + 1; around(D[i]); }
    }
  std::vector<Defect> kept;
  for (Defect &d : D) if (!d.in.empty()) kept.push_back(d);
  D = kept;
  fprintf(stderr, "%zu defects to be corrected \n", D.size());
  std::vector<f32> out(nv, 0);
  for (size_t i = 0; i < D.size(); i++) for (int v : D[i].in) out[v] = (f32)(i + 1);
  write(labels, out);
  for (size_t i = 0; i < D.size(); i++) for (int v : D[i].border) out[v] = (f32)(i + 1);
  write(borders, out);
  for (size_t i = 0; i < D.size(); i++) {  // §3.7: the hull
    Defect &d = D[i];
    std::fill(mark.begin(), mark.end(), 0);
    for (int v : d.in) mark[v] = 1;
    d.hull = d.border;
    for (int v : d.border) mark[v] = 1;
    for (int v : d.border) for (int w : nb[v]) if (!mark[w]) mark[w] = 1, d.hull.push_back(w);
    for (int v : d.hull) out[v] = 2;
    for (int v : d.border) out[v] = -1;
    for (int v : d.in) out[v] = (f32)(i + 1);
  }
  write(hulls, out);
  return true;
}
#ifndef NO_MAIN
int main(int argc, char **argv) { return argc == 5 && defects(argv[1], argv[2], argv[3], argv[4]) ? 0 : 1; }
#endif
