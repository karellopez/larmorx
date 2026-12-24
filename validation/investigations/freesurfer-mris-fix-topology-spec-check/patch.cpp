// SPDX-License-Identifier: Apache-2.0
// The first patch of each defect: the edge table, its edges taken in the table's own order, the faces, the smoothing and the matching, and the
// fitness, after fitness.cpp: written by the spec writer from specs/mris_fix_topology.md §4 step 7, §4b.9, §4b.10, §4c.2 to §4c.7 alone, to check
// those texts against the first `X=` and `fll=` lines of each defect in a run with -verbose_low. CLOSED to the clean room (README.md).
// Build: ../freesurfer-volume-probe/build.sh <workspace> <output> <this file>
//   patch <?h.qsphere.nofix> <?h.orig.nofix> <brain, raw bytes> <?h.orig.premesh of a run> [<most vertices of a defect>]
// The patches of the earlier defects are those of the finished surface; a defect whose hull touches one is left out ("beside"): the order in which
// that patch's edges were added is not in the file.
// Prints per defect: its number (from 0), the patch's inner vertices, edges, faces and dropped vertices, then the five terms.
#define NO_FITNESS_MAIN
#include "fitness.cpp"

struct Edge { int a, b; f32 cost; signed char used; };  // used: 0 free, 1 in the tessellation, 2 original, 3 added
static std::vector<V3> round_;  // the sphere's positions of the working surface
static bool crosses(int a, int b, int c, int d) { p.swap(round_); bool r = crossing(a, b, c, d); p.swap(round_); return r; }
static bool cheaper(const Edge &x, const Edge &y) { return x.cost != y.cost ? x.cost < y.cost : x.a <= y.a; }
static void sorted(std::vector<Edge> &e)  // glibc's merge sort with a comparator that never answers equal
{
  std::vector<Edge> tmp(e.size());
  std::vector<int> idx(e.size()), t(e.size());
  for (size_t i = 0; i < e.size(); i++) idx[i] = (int)i;
  struct S {
    static void go(std::vector<int> &x, std::vector<int> &t, const std::vector<Edge> &e, size_t lo, size_t n)
    {
      if (n < 2) return;
      size_t a = n / 2, b = n - a, i = lo, j = lo + a, k = 0, ei = lo + a, ej = lo + n;
      go(x, t, e, lo, a);
      go(x, t, e, lo + a, b);
      while (i < ei && j < ej) t[k++] = cheaper(e[x[i]], e[x[j]]) && !(e[x[i]].cost == e[x[j]].cost && e[x[i]].a > e[x[j]].a) ? x[i++] : x[j++];
      while (i < ei) t[k++] = x[i++];
      for (size_t m = 0; m < k; m++) x[lo + m] = t[m];
    }
  };
  S::go(idx, t, e, 0, e.size());
  for (size_t i = 0; i < e.size(); i++) tmp[i] = e[idx[i]];
  e.swap(tmp);
}
// §4b.9: the grid of the crossing test
struct Grid {
  struct Arc { int a, b; f32 w0, h0, w1, h1; };
  std::vector<Arc> arcs;
  std::vector<std::vector<int>> cells;
  std::vector<int> last;
  size_t spread = 0;
  int query = 0;
  bool fixed = false;
  V3 A, B, C;
  f32 wlo, hlo, ws, hs;  // the h cells span w, the w cells h
  void add(int a, int b) { arcs.push_back({a, b, 0, 0, 0, 0}); last.push_back(0); }
  static V3 norm(V3 v) { f32 l = sqrtf((v.x * v.x + v.y * v.y) + v.z * v.z); if (l == 0) l = 1; return {v.x / l, v.y / l, v.z / l}; }
  void place(int v, f32 &w, f32 &h) const { V3 q = round_[v]; f32 c = (C.x * q.x + C.y * q.y) + C.z * q.z; w = ((B.x * q.x + B.y * q.y) + B.z * q.z) / c; h = ((A.x * q.x + A.y * q.y) + A.z * q.z) / c; }
  bool cell_of(f32 w, f32 h, int &i, int &j) const { i = (int)((w - wlo) * ws); j = (int)((h - hlo) * hs); return i >= 0 && i < 16 && j >= 0 && j < 16; }
  void disperse()
  {
    if (!fixed) {
      fixed = true;
      cells.assign(257, {});
      V3 s = {0, 0, 0};
      for (const Arc &e : arcs) for (int v : {e.a, e.b}) s = {s.x + round_[v].x, s.y + round_[v].y, s.z + round_[v].z};
      C = norm(s);
      f32 x = fabsf(C.x), y = fabsf(C.y), z = fabsf(C.z);
      A = x >= z ? V3{C.y, -C.x, 0} : (x >= y && z >= y) ? V3{C.z, 0, -C.x} : V3{0, C.z, -C.y};
      A = norm(A);
      B = norm({A.y * C.z - A.z * C.y, A.z * C.x - A.x * C.z, A.x * C.y - A.y * C.x});
      f32 w0 = 1e30f, w1 = -1e30f, h0 = 1e30f, h1 = -1e30f;
      for (const Arc &e : arcs) for (int v : {e.a, e.b}) { f32 w, h; place(v, w, h); w0 = std::min(w0, w); w1 = std::max(w1, w); h0 = std::min(h0, h); h1 = std::max(h1, h); }
      f32 dw = (w1 - w0) * 0.25f, dh = (h1 - h0) * 0.25f;
      w0 -= dw; w1 += dw; h0 -= dh; h1 += dh;
      if (w1 == w0) w1 = w0 + 1;
      if (h1 == h0) h1 = h0 + 1;
      wlo = w0; hlo = h0; ws = 16 / (w1 - w0); hs = 16 / (h1 - h0);
    }
    for (; spread < arcs.size(); spread++) {
      Arc &e = arcs[spread];
      place(e.a, e.w0, e.h0);
      place(e.b, e.w1, e.h1);
      int i0, j0, i1, j1;
      bool a = cell_of(e.w0, e.h0, i0, j0), b = cell_of(e.w1, e.h1, i1, j1);
      if (!a || !b) { cells[256].push_back((int)spread); continue; }
      for (int i = std::min(i0, i1); i <= std::max(i0, i1); i++) for (int j = std::min(j0, j1); j <= std::max(j0, j1); j++) cells[16 * i + j].push_back((int)spread);
    }
  }
  static bool may(f32 w0, f32 h0, f32 w1, f32 h1, const Arc &q)
  {
    f32 a = w1 - w0, b = q.w0 - q.w1, c = h1 - h0, d = q.h0 - q.h1, e = q.w0 - w0, f = q.h0 - h0, D = a * d - b * c;
    if ((f64)fabsf(D) > 1e-8) { f32 H = D / 2, m = fabsf(H); return m >= fabsf((d * e - b * f) - H) && m >= fabsf((a * f - c * e) - H); }
    return true;  // nearly parallel: left to the exact test
  }
  bool hit(int a, int b)
  {
    disperse();
    query++;
    f32 w0, h0, w1, h1;
    int i0, j0, i1, j1;
    place(a, w0, h0);
    place(b, w1, h1);
    bool in_ = cell_of(w0, h0, i0, j0) & cell_of(w1, h1, i1, j1);
    if (!in_) i0 = j0 = 0, i1 = j1 = 15;
    auto test = [&](int k, bool filter) {
      const Arc &e = arcs[k];
      if (last[k] == query) return false;
      last[k] = query;
      if (e.a == a || e.a == b || e.b == a || e.b == b) return false;
      if (filter && !may(w0, h0, w1, h1, e)) return false;
      return crosses(a, b, e.a, e.b);
    };
    for (int i = std::min(i0, i1); i <= std::max(i0, i1); i++) for (int j = std::min(j0, j1); j <= std::max(j0, j1); j++) for (int k : cells[16 * i + j]) if (test(k, in_)) return true;
    for (int k : cells[256]) if (test(k, false)) return true;
    return false;
  }
};
static bool holds_another(int a, int b, int c)  // surfio §97: a vertex inside the triangle on the sphere
{
  int t[3] = {a, b, c};
  D3 mid[3], out[3];
  f64 sign[3];
  auto wide = [](V3 v) { return D3{v.x, v.y, v.z}; };
  for (int r = 0; r < 3; r++) {
    V3 v0 = round_[t[r]], v1 = round_[t[(r + 1) % 3]], v2 = round_[t[(r + 2) % 3]];
    mid[r] = {(f64)(v1.x + v2.x) / 2, (f64)(v1.y + v2.y) / 2, (f64)(v1.z + v2.z) / 2};
    out[r] = cross(mid[r], wide(v2 - v1));
    sign[r] = dot({v0.x - mid[r].x, v0.y - mid[r].y, v0.z - mid[r].z}, out[r]);
  }
  for (int k = 0; k < 3; k++)
    for (int v : nb[t[k]]) {
      if (v == a || v == b || v == c) continue;
      bool inside = true;
      for (int r = 0; r < 3 && inside; r++) inside = sign[r] * dot({round_[v].x - mid[r].x, round_[v].y - mid[r].y, round_[v].z - mid[r].z}, out[r]) >= 0;
      if (inside) return true;
    }
  return false;
}
static bool beside(int a, int b) { return std::find(nb[a].begin(), nb[a].end(), b) != nb[a].end(); }
static void face_of(int a, int b, int c) { for (int v : {a, b, c}) { at[v].push_back(nf); } corner[a].push_back(0); corner[b].push_back(1); corner[c].push_back(2); for (int v : {a, b, c}) face.push_back(v); nf++; }
static void turn(int f, int i, int j)  // two corners of a face exchanged
{
  int a = face[3 * f + i], b = face[3 * f + j];
  for (size_t k = 0; k < at[a].size(); k++) if (at[a][k] == f) corner[a][k] = j;
  for (size_t k = 0; k < at[b].size(); k++) if (at[b][k] == f) corner[b][k] = i;
  face[3 * f + i] = b; face[3 * f + j] = a;
}
static V3 unturned(int f)  // §4c.2: a patch face's normal; a face without one tried again from its second corner, a hundred times larger
{
  V3 a = p[face[3 * f]], b = p[face[3 * f + 1]], c = p[face[3 * f + 2]], m = cross40(b - a, c - a);
  f32 L = sqrtf((m.x * m.x + m.y * m.y) + m.z * m.z);
  if (L < 1.1920929e-07f) {
    V3 u = {(f32)(100.0 * (c.x - b.x)), (f32)(100.0 * (c.y - b.y)), (f32)(100.0 * (c.z - b.z))}, w = {(f32)(100.0 * (a.x - b.x)), (f32)(100.0 * (a.y - b.y)), (f32)(100.0 * (a.z - b.z))};
    m = cross40(u, w);
    L = sqrtf((m.x * m.x + m.y * m.y) + m.z * m.z);
    if (L < 1.1920929e-07f) L = 1;
  }
  return {m.x / L, m.y / L, m.z / L};
}
static void vertex_normal(int v)
{
  V3 s = {0, 0, 0};
  for (int f : at[v]) { V3 m = unturned(f); s = {s.x + m.x, s.y + m.y, s.z + m.z}; }
  f32 L = sqrtf((s.x * s.x + s.y * s.y) + s.z * s.z);
  if (L < 1.1920929e-07f) L = 1;
  n[v] = {s.x / L, s.y / L, s.z / L};
}
static f32 mean_k1, mean_k2, mean_white, mean_gray;
static f32 curvature_mean(const std::vector<f32> &k, f32 low, f32 size)  // §4 step 6: a 100-bin histogram's mean, half a bin below its bins' values
{
  std::vector<f32> bins(100), counts(100, 0);
  f32 x = low;
  for (int b = 0; b < 100; b++, x += size) bins[b] = x;
  for (f32 v : k) counts[bin((v - low) / size, 99)]++;
  for (f32 &c : counts) { if (c == 0) c = 0.01; c /= (f32)k.size(); }
  f32 most = 0, s = 0, t = 0;
  for (f32 c : counts) most = std::max(most, c);
  for (int b = 0; b < 100; b++) { f32 v = bins[b] - size / 2.0; if (counts[b] < most / 100.0) continue; s += v * counts[b]; t += counts[b]; }
  return s / t;
}
static void prepare(size_t i)
{
  HISTOGRAM *W, *G;
  intensities(D[i], W, G);
  mean_white = mean_of(W); mean_gray = mean_of(G);
  HISTOfree(&W); HISTOfree(&G);
}
int main(int argc, char **argv)
{
  if (argc < 5 || !statistics(argv[1], argv[2], argv[3], false)) return 1;
  const size_t most_vertices = argc > 5 ? atoi(argv[5]) : 2500;
  mean_k1 = curvature_mean(first1, lo1, s1); mean_k2 = curvature_mean(first2, lo2, s2);
  // the input surface, kept
  const int NV = nv, NF = nf;
  const std::vector<V3> soft = smoothed, ball = spherical;
  const std::vector<std::vector<int>> given = before, at0 = at, corner0 = corner;
  const std::vector<int> face0 = face;
  // a vertex's normal on the smoothed original surface (§4 step 7)
  std::vector<V3> n0(NV);
  p = soft;
  for (int v = 0; v < NV; v++) {
    V3 s = {0, 0, 0};
    for (size_t k = 0; k < at0[v].size(); k++) {
      const int *q = &face0[3 * at0[v][k]];
      int c = corner0[v][k];
      V3 q0 = p[q[(c + 2) % 3]], q1 = p[q[(c + 1) % 3]], r = p[q[c]];
      V3 u = cross40(unit(r - q0), unit(q1 - r));
      s = {s.x + u.x, s.y + u.y, s.z + u.z};
    }
    n0[v] = unit(s);
  }
  int outside = 0, old_faces = 0;
  std::vector<int> place(NV, -1), back;
  for (int v = 0; v < NV; v++) if (!in[v]) place[v] = outside++, back.push_back(v);
  for (int f = 0; f < NF; f++) old_faces += !in[face0[3 * f]] && !in[face0[3 * f + 1]] && !in[face0[3 * f + 2]];
  at.clear(); corner.clear(); nb.clear();
  if (!read_surface(argv[4])) return 1;
  const int FV = nv, FF = nf;
  const std::vector<V3> P = p;
  const std::vector<int> F = face;
  // where each defect's patch ends in the finished file: its faces follow each other
  std::vector<int> owner(FV, -1), group(FV), ends(D.size(), old_faces);
  for (size_t i = 0; i < D.size(); i++) for (int v : D[i].border) owner[place[v]] = (int)i;
  for (int v = 0; v < FV; v++) group[v] = v;
  auto root = [&](int v) { while (group[v] != v) v = group[v] = group[group[v]]; return v; };
  for (int f = old_faces; f < FF; f++) for (int k = 0; k < 3; k++) { int a = F[3 * f + k], b = F[3 * f + (k + 1) % 3]; if (a >= outside && b >= outside) group[root(a)] = root(b); }
  std::vector<std::vector<int>> votes(FV);
  for (int f = old_faces; f < FF; f++) for (int k = 0; k < 3; k++) for (int j = 1; j < 3; j++) { int a = F[3 * f + k], b = F[3 * f + (k + j) % 3]; if (a >= outside && b < outside && owner[b] >= 0) votes[root(a)].push_back(owner[b]); }
  auto most = [](std::vector<int> v) { std::sort(v.begin(), v.end()); int best = -1, count = 0; for (size_t i = 0; i < v.size();) { size_t j = i; while (j < v.size() && v[j] == v[i]) j++; if ((int)(j - i) > count) count = (int)(j - i), best = v[i]; i = j; } return best; };
  for (int f = old_faces; f < FF; f++) {
    std::vector<int> v;
    for (int k = 0; k < 3; k++) { int a = F[3 * f + k]; if (a >= outside) v.assign(3, most(votes[root(a)])); else if (owner[a] >= 0 && v.size() < 3) v.push_back(owner[a]); }
    int i = most(v);
    if (i >= 0) ends[i] = std::max(ends[i], f + 1);
  }
  std::vector<char> patched(outside, 0);  // the borders of the earlier defects
  int begin = old_faces;
  for (size_t i = 0; i < D.size(); i++) {
    const Defect &d = D[i];
    const int first_new = begin;
    begin = std::max(begin, ends[i]);
    bool near = false;
    for (int v : d.hull) near |= in[v] || patched[place[v]];
    for (int v : d.border) patched[place[v]] = 1;
    if (near || d.in.size() > most_vertices) { printf("%zu %s\n", i, near ? "beside" : "large"); continue; }
    // the kept vertices (§3 step 7)
    std::vector<char> keep(d.in.size(), 1);
    auto drop = [&](const std::vector<V3> &x, f32 limit) {
      for (size_t a = 0; a < d.in.size(); a++) if (keep[a]) for (size_t b = a + 1; b < d.in.size(); b++) if (keep[b]) { V3 e = x[d.in[a]] - x[d.in[b]]; if (dotf(e, e) < limit) keep[b] = 0; }
    };
    drop(ball, 0.01f);
    drop(original, 0.75f);
    for (size_t a = 0; a < d.in.size(); a++) if (inverted[d.in[a]]) keep[a] = 0;
    // the working surface: the finished one so far, then this defect's kept vertices
    p = P; face.assign(F.begin(), F.begin() + 3 * first_new); nf = first_new; nv = FV;
    round_.assign(FV, {0, 0, 0});
    for (int v = 0; v < outside; v++) round_[v] = ball[back[v]];
    std::vector<int> list, mine;  // input vertices; their places
    std::vector<int> now(NV, -1);
    for (size_t a = 0; a < d.in.size(); a++) if (keep[a]) { now[d.in[a]] = nv++; list.push_back(d.in[a]); p.push_back(soft[d.in[a]]); round_.push_back(ball[d.in[a]]); }
    const int inside = (int)list.size();
    for (int v : d.border) list.push_back(v), now[v] = place[v];
    for (int v : list) mine.push_back(now[v]);
    at.assign(nv, {}); corner = at; nb = at; n.assign(nv, {0, 0, 0});
    for (int k = 0; k < 3 * nf; k++) at[face[k]].push_back(k / 3), corner[face[k]].push_back(k % 3);
    for (int v = 0; v < outside; v++) for (int w : given[back[v]]) if (!in[w]) nb[v].push_back(place[w]);
    // §4 step 7: the edge table
    std::vector<Edge> E;
    for (size_t a = 0; a < list.size(); a++)
      for (size_t b = a + 1; b < list.size(); b++) {
        V3 u = n0[list[a]], w = n0[list[b]], x = soft[list[a]], y = soft[list[b]], e = y - x;
        V3 m = {(u.x + w.x) / 2, (u.y + w.y) / 2, (u.z + w.z) / 2};
        f64 L = sqrtf((m.x * m.x + m.y * m.y) + m.z * m.z);
        if (L < 1.1920928955078125e-07) L = 1;
        m = {(f32)(m.x / L), (f32)(m.y / L), (f32)(m.z / L)};
        f64 wv = (white[list[a]] + white[list[b]]) / 2, gv = (gray[list[a]] + gray[list[b]]) / 2, s = 0;
        auto two = [&](f64 X, f64 Y, f64 Z) {
          s += fabs(sampled(X + .5 * m.x, Y + .5 * m.y, Z + .5 * m.z) - gv);
          s += fabs(sampled(X - .5 * m.x, Y - .5 * m.y, Z - .5 * m.z) - wv);
        };
        two(x.x, x.y, x.z);
        two(y.x, y.y, y.z);
        for (f64 t = .1; t <= .9; t += .1) two(x.x + t * e.x, x.y + t * e.y, x.z + t * e.z);
        Edge g = {mine[a], mine[b], (f32)(s / 22), 0};
        if (beside(mine[a], mine[b])) g.used = 1;
        const auto &old = given[list[a]];
        if (std::find(old.begin(), old.end(), list[b]) == old.end()) g.cost += 100;
        else if (!g.used) g.used = 2;
        E.push_back(g);
      }
    for (size_t a = 0; a < E.size(); a++) {
      if (E[a].used != 1) continue;
      size_t k = a + 1;
      for (size_t b = a + 1; b < E.size(); b++) if (E[b].used == 1 || !crosses(E[a].a, E[a].b, E[b].a, E[b].b)) E[k++] = E[b];
      E.resize(k);
    }
    sorted(E);
    // §4b.9: the edges in the table's order
    {
      Grid grid;
      std::vector<char> hull_or_in(nv, 0);
      auto put = [&](int v) { for (int w : nb[v]) if (!(hull_or_in[w] == 1)) grid.add(v, w); hull_or_in[v] = 1; };
      for (int v = 0; v < inside; v++) put(mine[v]);
      for (int v : d.hull) put(place[v]);
      for (Edge &e : E) {
        if (e.used == 1 || e.used == 3) continue;
        if (grid.hit(e.a, e.b)) continue;
        nb[e.a].push_back(e.b);
        nb[e.b].push_back(e.a);
        grid.add(e.a, e.b);
        e.used = 3;
      }
    }
    int edges = 0;
    std::vector<char> used(nv, 0);
    for (Edge &e : E) if (e.used == 3) edges++, used[e.a] = used[e.b] = 1;
    std::vector<int> patch;
    for (int v = 0; v < inside; v++) if (used[mine[v]]) patch.push_back(mine[v]);
    const int inner = (int)patch.size();
    for (size_t v = inside; v < mine.size(); v++) patch.push_back(mine[v]);
    // §4b.10: the faces
    for (int v : patch)
      for (size_t a = 0; a < nb[v].size(); a++)
        for (size_t b = 0; b < nb[v].size(); b++) {
          int x = nb[v][a], y = nb[v][b];
          if (x == y || !beside(x, y)) continue;
          auto with = [&](int s, int t, int u) { int c = 0; for (int f : at[s]) { bool j = false, k = u < 0; for (int q = 0; q < 3; q++) j |= face[3 * f + q] == t, k |= face[3 * f + q] == u; c += j && k; } return c; };
          if (with(v, x, y) || holds_another(v, x, y)) continue;
          if (with(v, x, -1) >= 2 || with(v, y, -1) >= 2 || with(x, y, -1) >= 2) continue;
          face_of(v, x, y);
          for (int c = 0; c < 3; c++) {
            int f = nf - 1;
            V3 r = round_[face[3 * f + c]], q0 = round_[face[3 * f + (c + 2) % 3]], q1 = round_[face[3 * f + (c + 1) % 3]];
            V3 u = unit(cross40(unit(r - q0), unit(q1 - r))), s = r;
            s = {(r.x + q0.x) + q1.x, (r.y + q0.y) + q1.y, (r.z + q0.z) + q1.z};
            if ((u.x * s.x + u.y * s.y) + u.z * s.z < 0) turn(f, (c + 2) % 3, (c + 1) % 3);
          }
        }
    for (int f = first_new; f < nf; f++) {
      V3 a = round_[face[3 * f]], b = round_[face[3 * f + 1]], c = round_[face[3 * f + 2]], m = cross94(b - a, c - a), s = {(a.x + b.x) + c.x, (a.y + b.y) + c.y, (a.z + b.z) + c.z};
      if ((m.x * s.x + m.y * s.y) + m.z * s.z < 0) turn(f, 1, 2);
    }
    // §4c.2: the smoothing. The defect's mean curvatures, white and gray come with the volume term's preparation
    prepare(i);
    auto normals_ = [&] { for (int v : patch) vertex_normal(v); };
    std::vector<V3> to(inner);
    f32 rmin = -1 / mean_k1, rmax = -1 / mean_k2, Em = (1 / rmin + 1 / rmax) / 2, Fm = 6 / (1 / rmin - 1 / rmax);
    for (int t = 0; t < 25; t++) {
      normals_();
      for (int v = 0; v < inner; v++) {
        V3 q = p[patch[v]], m = n[patch[v]], s = {0, 0, 0};
        f32 sd = 0;
        const auto &l = nb[patch[v]];
        for (size_t k = 0; k < l.size(); k += 2) { V3 e = p[l[k]] - q; s = {s.x + e.x, s.y + e.y, s.z + e.z}; sd += sqrtf((e.x * e.x + e.y * e.y) + e.z * e.z); }
        f32 c = (f32)((l.size() + 1) / 2 * 2);
        s = {s.x / c, s.y / c, s.z / c}; sd /= c;
        f32 nc = (s.x * m.x + s.y * m.y) + s.z * m.z;
        V3 sn = {nc * m.x, nc * m.y, nc * m.z}, st = s - sn;
        f32 r = (sd * sd) / (2 * fabsf(nc)), f = (1 + tanhf(Fm * (1 / r - Em))) / 2;
        to[v] = {(f32)(q.x + 0.1 * (st.x + f * sn.x)), (f32)(q.y + 0.1 * (st.y + f * sn.y)), (f32)(q.z + 0.1 * (st.z + f * sn.z))};
      }
      for (int v = 0; v < inner; v++) p[patch[v]] = to[v];
    }
    normals_();
    // §4c.3: the matching
    f32 mean = (mean_white + mean_gray) * 0.5f;
    for (int t = 0; t < 40; t++) {
      for (int v = 0; v < inner; v++) {
        V3 q = p[patch[v]];
        f64 x = 0, y = 0, z = 0, a = n[patch[v]].x, b = n[patch[v]].y, c = n[patch[v]].z;
        const auto &l = nb[patch[v]];
        for (int w : l) x += p[w].x, y += p[w].y, z += p[w].z;
        if (!l.empty()) { f64 k = 1 / (f64)l.size(); x *= k; y *= k; z *= k; }
        f64 lo = sampled(q.x - .5 * a, q.y - .5 * b, q.z - .5 * c), mid = sampled(q.x, q.y, q.z), hi = sampled(q.x + .5 * a, q.y + .5 * b, q.z + .5 * c), g = (lo - hi) * (mid - mean);
        if (fabs(g) > 0.2) g = g < 0 ? -0.2 : 0.2;
        to[v] = {(f32)(q.x + 0.5 * (0.5 * (x - q.x) + g * a)), (f32)(q.y + 0.5 * (0.5 * (y - q.y) + g * b)), (f32)(q.z + 0.5 * (0.5 * (z - q.z) + g * c))};
      }
      for (int v = 0; v < inner; v++) p[patch[v]] = to[v];
      normals_();
    }
    // §4c.6: the fitness
    f64 fl = 0, vl = 0, cl = 0, ql = 0;
    for (int f = first_new; f < nf; f++) { V3 q; flat(f, &q); fl += likely(q, unturned(f)); }
    std::vector<std::vector<int>> around(nv);
    for (int v : patch) around[v] = nb[v];
    K1.assign(nv, 0); K2 = K1;
    fundamental(around, true);
    for (int v : patch) { vl += likely(p[v], n[v]); cl += dots_at(v); ql += logf(map[cell2(v)]); }
    f64 a = nf - first_new, b = (f64)patch.size();
    printf("%zu %d %d %d %d %.4f %.4f %.4f %.4f %.4f\n", i, inner, edges, nf - first_new, inside - inner, fl / a, vl / b, cl / b, ql / b, volume_term(i, nf));
    fflush(stdout);
  }
  return 0;
}
