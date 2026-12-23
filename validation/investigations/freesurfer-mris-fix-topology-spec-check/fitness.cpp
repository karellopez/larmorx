// SPDX-License-Identifier: Apache-2.0
// The fitness mris_fix_topology gives each defect's kept patch, computed again from the finished surface, after statistics.cpp: written by the spec
// writer from specs/mris_fix_topology.md §4 and §4c.6 alone, to check those texts and to measure a candidate's patches by FreeSurfer's own measure
// (specs/freesurfer-mris-fix-topology.md §6). CLOSED to the clean room (README.md): it runs the prebuilt program, never reads this.
// Build: ../freesurfer-volume-probe/build.sh <workspace> <output> <this file>
//   fitness <?h.qsphere.nofix> <?h.orig.nofix> <brain, raw bytes> <?h.orig.premesh>
// Prints per defect: its number (from 0), the patch's inner vertices, edges and faces, then the terms of its faces, vertices, normals and curvatures.
#define NO_STATISTICS_MAIN
#include "statistics.cpp"

static V3 flat(int f, V3 *middle)  // a face's normal, not turned
{
  V3 a = p[face[3 * f]], b = p[face[3 * f + 1]], c = p[face[3 * f + 2]], m = cross94(b - a, c - a);
  *middle = {((a.x + b.x) + c.x) / 3.0f, ((a.y + b.y) + c.y) / 3.0f, ((a.z + b.z) + c.z) / 3.0f};
  f32 L = sqrtf(((m.y * m.y) + (m.x * m.x)) + (m.z * m.z)), s = L < 1.1920929e-07f ? 1.0f : 1.0f / L;
  return {m.x * s, m.y * s, m.z * s};
}
int main(int argc, char **argv)
{
  if (argc != 5 || !statistics(argv[1], argv[2], argv[3], false)) return 1;
  int before = nv, outside = 0, old_faces = 0;
  std::vector<int> place(nv, -1);
  for (int v = 0; v < nv; v++) if (!in[v]) place[v] = outside++;
  for (int f = 0; f < nf; f++) old_faces += !in[face[3 * f]] && !in[face[3 * f + 1]] && !in[face[3 * f + 2]];
  at.clear(); corner.clear(); nb.clear();
  if (!read_surface(argv[4])) return 1;
  (void)before;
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
    printf("%zu %zu %zu %.4f %.4f %.4f %.4f\n", i, inner, faces[i].size(), fl / a, vl / b, cl / b, ql / b);
  }
  return 0;
}
