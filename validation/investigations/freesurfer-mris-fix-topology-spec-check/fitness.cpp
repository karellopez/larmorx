// SPDX-License-Identifier: Apache-2.0
// The fitness mris_fix_topology gives each defect's kept patch, computed again from the finished surface, after statistics.cpp: written by the spec
// writer from specs/mris_fix_topology.md §3.7, §4, §4b.5, §4c.6 and §4c.7 alone, to check those texts and to measure a candidate's patches by FreeSurfer's own measure
// (specs/freesurfer-mris-fix-topology.md §6). CLOSED to the clean room (README.md): it runs the prebuilt program, never reads this.
// Build: ../freesurfer-volume-probe/build.sh <workspace> <output> <this file>
//   fitness <?h.qsphere.nofix> <?h.orig.nofix> <brain, raw bytes> <?h.orig.premesh>
// Prints per defect: its number (from 0), the patch's inner vertices, edges and faces, then the terms of its faces, vertices, normals, curvatures and of the volume.
#define NO_STATISTICS_MAIN
#include "statistics.cpp"

static V3 flat(int f, V3 *middle)  // a face's normal, not turned
{
  V3 a = p[face[3 * f]], b = p[face[3 * f + 1]], c = p[face[3 * f + 2]], m = cross94(b - a, c - a);
  *middle = {((a.x + b.x) + c.x) / 3.0f, ((a.y + b.y) + c.y) / 3.0f, ((a.z + b.z) + c.z) / 3.0f};
  f32 L = sqrtf(((m.y * m.y) + (m.x * m.x)) + (m.z * m.z)), s = L < 1.1920929e-07f ? 1.0f : 1.0f / L;
  return {m.x * s, m.y * s, m.z * s};
}
// the volume term (§3.7's kept vertices, §4.5, §4.6, §4b.5, §4c.7)
static f64 dot3(V3 a, V3 b) { return (a.x * b.x + a.y * b.y) + a.z * b.z; }
static f32 dotf(V3 a, V3 b) { return (a.x * b.x + a.y * b.y) + a.z * b.z; }
static f32 mean_of(const HISTOGRAM *g)  // over the bins with at least a hundredth of the largest count
{
  f32 most = 0, s = 0, c = 0;
  for (int b = 0; b < 256; b++) most = std::max(most, g->counts[b]);
  for (int b = 0; b < 256; b++) if (g->counts[b] >= 0.01 * most) s += g->counts[b] * b, c += g->counts[b];
  return s / c;
}
static int near_int(f64 x) { return (int)(x < 0 ? x - 0.5 : x + 0.5); }
static void intensities(const Defect &d, HISTOGRAM *&W, HISTOGRAM *&G)  // §4.5: white and gray around the defect
{
  // two steps of two rings from the hull
  std::vector<char> seen(before.size(), 0);
  std::vector<int> around;
  for (int v : d.hull) for (int u : nb2[v]) for (int w : nb2[u]) if (!seen[w] && !in[w]) seen[w] = 1, around.push_back(w);
  W = HISTOalloc(256); G = HISTOalloc(256);
  int count = 0;
  for (int v : around) if (!in[v]) { W->counts[std::min(255, std::max(0, near_int(white[v])))]++; G->counts[std::min(255, std::max(0, near_int(gray[v])))]++; count++; }
  for (HISTOGRAM *g : {W, G}) {
    g->bin_size = 1;
    for (int b = 0; b < 256; b++) { g->bins[b] = b; if (g->counts[b] == 0) g->counts[b] = 0.1; g->counts[b] /= (f32)count; }
    HISTOGRAM *raw = HISTOcopy(g, NULL);
    raw->bin_size = 1;
    HISTOsmooth(raw, g, 2.0);
    HISTOfree(&raw);
  }
}
static f64 volume_term(size_t i, int last_face)
{
  const Defect &d = D[i];
  std::vector<V3> kept_normal(nf);
  for (int f = 0; f < nf; f++) { V3 q; kept_normal[f] = flat(f, &q); }
  // the vertices kept at the start
  std::vector<char> keep(d.in.size(), 1);
  auto drop = [&](const std::vector<V3> &x, f32 limit) {
    auto close = [&](int a, int b) { V3 e = x[a] - x[b]; return dotf(e, e) < limit; };
    for (size_t a = 0; a < d.in.size(); a++) if (keep[a]) for (size_t b = a + 1; b < d.in.size(); b++) if (keep[b] && close(d.in[a], d.in[b])) keep[b] = 0;
  };
  drop(spherical, 0.01f);
  drop(original, 0.75f);
  for (size_t a = 0; a < d.in.size(); a++) if (inverted[d.in[a]]) keep[a] = 0;
  HISTOGRAM *W, *G;
  intensities(d, W, G);
  f32 wm = mean_of(W), gm = mean_of(G);
  auto at_bin = [](const HISTOGRAM *g, f64 x) { return logf(g->counts[std::min(255, std::max(0, near_int(x)))]); };
  // the defect's box at half a millimetre
  V3 lo = {1e30f, 1e30f, 1e30f}, hi = {-1e30f, -1e30f, -1e30f};
  auto grow = [&](V3 q) { lo = {std::min(lo.x, q.x), std::min(lo.y, q.y), std::min(lo.z, q.z)}; hi = {std::max(hi.x, q.x), std::max(hi.y, q.y), std::max(hi.z, q.z)}; };
  for (size_t a = 0; a < d.in.size(); a++) if (keep[a]) grow(smoothed[d.in[a]]);
  for (int v : d.border) grow(smoothed[v]);
  lo = {lo.x - 1, lo.y - 1, lo.z - 1}; hi = {hi.x + 1, hi.y + 1, hi.z + 1};
  const f32 s = 2;
  int X = (int)ceilf(s * (hi.x - lo.x)), Y = (int)ceilf(s * (hi.y - lo.y)), Z = (int)ceilf(s * (hi.z - lo.z));
  if (X <= 5 || Y <= 5 || Z <= 5) return 0;
  std::vector<f32> dist((size_t)X * Y * Z, 1000);
  auto cell = [&](f32 x, f32 l) { return (int)(s * (x - l) + 0.5); };
  for (int f = 0; f < last_face; f++) {
    V3 x[3] = {p[face[3 * f]], p[face[3 * f + 1]], p[face[3 * f + 2]]};
    int a[3] = {1 << 30, 1 << 30, 1 << 30}, b[3] = {-(1 << 30), -(1 << 30), -(1 << 30)}, size[3] = {X, Y, Z};
    for (V3 c : x) { int k[3] = {cell(c.x, lo.x), cell(c.y, lo.y), cell(c.z, lo.z)}; for (int j = 0; j < 3; j++) a[j] = std::min(a[j], k[j]), b[j] = std::max(b[j], k[j]); }
    bool out = false;
    for (int j = 0; j < 3; j++) { a[j] = std::max(0, a[j] - 4); b[j] = std::min(size[j] - 1, b[j] + 4); out |= a[j] > b[j]; }
    if (out) continue;
    V3 N = kept_normal[f], e[3], m[3], corner_normal[3], edge_normal[3];
    for (int k = 0; k < 3; k++) {
      int v = face[3 * f + k], w = face[3 * f + (k + 1) % 3];
      e[k] = x[(k + 1) % 3] - x[k];
      m[k] = {N.y * e[k].z - N.z * e[k].y, N.z * e[k].x - N.x * e[k].z, N.x * e[k].y - N.y * e[k].x};
      V3 t = {0, 0, 0}, o = N;
      for (size_t j = 0; j < at[v].size(); j++) {  // the corner's faces weighed by their angles there
        int g = at[v][j], c = corner[v][j];
        if (g >= last_face) continue;
        V3 h1 = p[face[3 * g + (c + 1) % 3]] - p[v], h2 = p[face[3 * g + (c + 2) % 3]] - p[v], M = kept_normal[g];
        f32 r = dotf(h1, h2) / sqrtf(dotf(h1, h1)) / sqrtf(dotf(h2, h2));
        f32 angle = acosf(r > 1 ? 1 : r <= 0 ? 0 : r);
        t = {t.x + angle * M.x, t.y + angle * M.y, t.z + angle * M.z};
        if (g != f) for (int u = 0; u < 3; u++) if (face[3 * g + u] == w) o = M;
      }
      corner_normal[k] = t;
      edge_normal[k] = {N.x + o.x, N.y + o.y, N.z + o.z};
    }
    for (int ix = a[0]; ix <= b[0]; ix++)
      for (int iy = a[1]; iy <= b[1]; iy++)
        for (int iz = a[2]; iz <= b[2]; iz++) {
          V3 P = {lo.x + (f32)ix / s, lo.y + (f32)iy / s, lo.z + (f32)iz / s}, v[3] = {P - x[0], P - x[1], P - x[2]};
          f32 best = 0, sign = 0;
          bool set = false, inside = true;
          for (int k = 0; k < 3; k++) inside &= dotf(v[k], m[k]) >= 0;
          if (inside) { f32 r = dotf(N, {(v[0].x + v[1].x + v[2].x) * 0.3333333f, (v[0].y + v[1].y + v[2].y) * 0.3333333f, (v[0].z + v[1].z + v[2].z) * 0.3333333f}); best = fabsf(r); sign = r; }
          else
            for (int k = 0; k < 3; k++) {
              if (dotf(v[k], m[k]) > 0) continue;
              f32 t = dotf(v[k], e[k]), l = dotf(e[k], e[k]), r, g;
              if (t < 0) r = dotf(v[k], v[k]), g = dotf(corner_normal[k], v[k]);
              else if (t < l) r = std::max(0.0f, dotf(v[k], v[k]) - t * t / l), g = dotf(edge_normal[k], v[k]);
              else r = dotf(v[(k + 1) % 3], v[(k + 1) % 3]), g = dotf(corner_normal[(k + 1) % 3], v[(k + 1) % 3]);
              if (!set || r < best) set = true, best = r, sign = g;
            }
          f32 &have = dist[ix + X * (iy + (size_t)Y * iz)], r = inside ? best : sqrtf(best);
          if (r <= fabsf(have)) { f32 now = sign > 0 ? r : -r; if (r < fabsf(have) || now > 0) have = now; }
        }
  }
  f64 ws = at_bin(W, wm), gs = at_bin(G, gm);
  int wc = 1, gc = 1;
  for (int iz = 3; iz < Z - 3; iz++)
    for (int iy = 3; iy < Y - 3; iy++)
      for (int ix = 3; ix < X - 3; ix++) {
        f32 r = dist[ix + X * (iy + (size_t)Y * iz)];
        f64 value = sampled(lo.x + (f32)ix / s, lo.y + (f32)iy / s, lo.z + (f32)iz / s);
        if (!(int)value || r == 1000) continue;
        if (r > 0.5) gs += at_bin(G, std::max(value, (f64)gm)), gc++;
        else if (r < -0.5) ws += at_bin(W, std::min(value, (f64)wm)), wc++;
      }
  HISTOfree(&W); HISTOfree(&G);
  return ws / wc + gs / gc;
}
#ifndef NO_FITNESS_MAIN
int main(int argc, char **argv)
{
  if (argc != 5 || !statistics(argv[1], argv[2], argv[3], false)) return 1;
  int outside = 0, old_faces = 0;
  std::vector<int> place(nv, -1);
  for (int v = 0; v < nv; v++) if (!in[v]) place[v] = outside++;
  for (int f = 0; f < nf; f++) old_faces += !in[face[3 * f]] && !in[face[3 * f + 1]] && !in[face[3 * f + 2]];
  at.clear(); corner.clear(); nb.clear();
  if (!read_surface(argv[4])) return 1;
  // whose patch a face is: by the borders its connected inner vertices touch
  std::vector<int> owner(nv, -1), group(nv);
  for (size_t i = 0; i < D.size(); i++) for (int v : D[i].border) owner[place[v]] = (int)i;
  for (int v = 0; v < nv; v++) group[v] = v;
  auto root = [&](int v) { while (group[v] != v) v = group[v] = group[group[v]]; return v; };
  for (int f = old_faces; f < nf; f++) for (int k = 0; k < 3; k++) { int a = face[3 * f + k], b = face[3 * f + (k + 1) % 3]; if (a >= outside && b >= outside) group[root(a)] = root(b); }
  std::vector<std::vector<int>> votes(nv);
  for (int f = old_faces; f < nf; f++) for (int k = 0; k < 3; k++) for (int j = 1; j < 3; j++) { int a = face[3 * f + k], b = face[3 * f + (k + j) % 3]; if (a >= outside && b < outside && owner[b] >= 0) votes[root(a)].push_back(owner[b]); }
  auto most = [](std::vector<int> v) { std::sort(v.begin(), v.end()); int best = -1, count = 0; for (size_t i = 0; i < v.size();) { size_t j = i; while (j < v.size() && v[j] == v[i]) j++; if ((int)(j - i) > count) count = (int)(j - i), best = v[i]; i = j; } return best; };
  std::vector<int> of(nv, -1);
  for (int v = outside; v < nv; v++) of[v] = most(votes[root(v)]);
  std::vector<std::vector<int>> faces(D.size()), verts(D.size());
  for (int f = old_faces; f < nf; f++) {
    std::vector<int> v;
    for (int k = 0; k < 3; k++) { int a = face[3 * f + k]; if (a >= outside) v.assign(3, of[a]); else if (owner[a] >= 0 && v.size() < 3) v.push_back(owner[a]); }
    int i = most(v);
    if (i >= 0) faces[i].push_back(f);
  }
  for (int v = outside; v < nv; v++) if (of[v] >= 0) verts[of[v]].push_back(v);
  // the normals: a vertex's the mean of its faces'
  for (int v = 0; v < nv; v++) {
    V3 s = {0, 0, 0}, q;
    for (int f : at[v]) { V3 m = flat(f, &q); s = {s.x + m.x, s.y + m.y, s.z + m.z}; }
    f32 L = sqrtf((s.x * s.x + s.y * s.y) + s.z * s.z);
    if (L < 1.1920929e-07f) L = 1;
    n[v] = {s.x / L, s.y / L, s.z / L};
  }
  std::vector<std::vector<int>> near(nv);
  for (size_t i = 0; i < D.size(); i++) { for (int v : verts[i]) near[v] = nb[v]; for (int v : D[i].border) near[place[v]] = nb[place[v]]; }
  K1.assign(nv, 0); K2 = K1;
  fundamental(near, true);
  for (size_t i = 0; i < D.size(); i++) {
    size_t inner = verts[i].size();
    for (int v : D[i].border) verts[i].push_back(place[v]);
    f64 fl = 0, vl = 0, cl = 0, ql = 0;
    for (int f : faces[i]) { V3 q, m = flat(f, &q); fl += likely(q, m); }
    for (int v : verts[i]) { vl += likely(p[v], n[v]); cl += dots_at(v); ql += logf(map[cell2(v)]); }
    f64 a = (f64)faces[i].size(), b = (f64)verts[i].size();
    printf("%zu %zu %zu %.4f %.4f %.4f %.4f %.4f\n", i, inner, faces[i].size(), fl / a, vl / b, cl / b, ql / b, volume_term(i, faces[i].empty() ? nf : faces[i].back() + 1));
  }
  return 0;
}
#endif
