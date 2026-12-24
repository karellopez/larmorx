// SPDX-License-Identifier: Apache-2.0
// A model of mris_ca_label's three calls in recon-all, written by the spec writer from specs/mris_ca_label.md and specs/freesurfer-surfio.md (§22, §40, §87,
// §88, §94, §103, §116) alone, to check those texts. CLOSED to the clean room (README.md). Plain loops, one thread. The random numbers and the small matrices
// are fs.core's and fs.maths' (compared there), the colour table's reader fs.io's: FreeSurfer's own functions are called for them, by name.
//   model <?h.smoothwm> <?h.sphere.reg> <atlas.gcs> <folder of ic<n>.tri> <aseg, 256 x 256 x 256 little-endian int32, x fastest> <?h.cortex.label>
//         <output: a little-endian int32 a vertex> <the surface folder and hemisphere, for the atlas's other inputs, e.g. surf/lh> [<seed, 1234>]
#define NO_CURVATURE_MAIN
#include "../freesurfer-mris-curvature-spec-check/model.cpp"

#include <map>
#include <set>
#include <unordered_map>

#include "colortab.h"

struct Class { int label, trained; std::vector<f32> m, S, I; f64 det; };
struct Prior { int label; f32 prior; std::vector<std::pair<int, f32>> beside[4]; };
struct Input { int type, averages, flags; std::string name; };
static std::vector<Input> inputs;
static std::vector<std::vector<Class>> classes;
static std::vector<std::vector<Prior>> priors;
static int N;
static FILE *gcs;
static int i32() { unsigned char b[4] = {0, 0, 0, 0}; if (fread(b, 1, 4, gcs) != 4) exit(3); return be(b); }
static f32 f32_() { int i = i32(); f32 f; memcpy(&f, &i, 4); return f; }
static std::vector<f32> matrix(int rows, int cols)
{
  int t, r, c;
  if (fscanf(gcs, "%d %d %d", &t, &r, &c) != 3 || t != 1 || r != rows || c != cols) exit(4);
  std::vector<f32> v(rows * cols);
  for (f32 &x : v) if (fscanf(gcs, "%f", &x) != 1) exit(5);
  for (int k; (k = fgetc(gcs)) != EOF && k != '\n';) {}
  return v;
}
static f64 decided(Class &c)  // the determinant and the inverse
{
  MATRIX *M = MatrixAlloc(N, N, MATRIX_REAL);
  for (int i = 0; i < N; i++) for (int j = 0; j < N; j++) M->rptr[i + 1][j + 1] = c.S[N * i + j];
  c.det = MatrixDeterminant(M);
  MATRIX *I = MatrixInverse(M, NULL);
  c.I.clear();
  if (I) { for (int i = 0; i < N; i++) for (int j = 0; j < N; j++) c.I.push_back(I->rptr[i + 1][j + 1]); MatrixFree(&I); }
  MatrixFree(&M);
  return c.det;
}
static void onto(std::vector<V3> &q, bool centred)  // surfio §152.2: the middle of the surface's box to 0 (not for a sphere), then onto the sphere of radius 100
{
  V3 lo = {10000, 10000, 10000}, hi = {-10000, -10000, -10000}, d = {0, 0, 0};
  for (V3 a : q) { hi = {std::max(hi.x, a.x), std::max(hi.y, a.y), std::max(hi.z, a.z)}; lo = {std::min(lo.x, a.x), std::min(lo.y, a.y), std::min(lo.z, a.z)}; }
  if (centred) d = {0.0f - 0.5f * (lo.x + hi.x), 0.0f - 0.5f * (lo.y + hi.y), 0.0f - 0.5f * (lo.z + hi.z)};
  for (V3 &a : q) {
    a = {a.x + d.x, a.y + d.y, a.z + d.z};
    f64 x_ = a.x, y = a.y, z = a.z, l = sqrt(x_ * x_ + y * y + z * z), k = fabs(l) < 1.1920928955078125e-07 ? 0 : 1 - 100.0 / l;
    a = {(f32)(x_ - k * x_), (f32)(y - k * y), (f32)(z - k * z)};
  }
}
struct Ball { std::vector<V3> q; f64 longest = 0; };
static Ball icosahedron(const std::string &folder, int order)
{
  Ball b;
  FILE *fp = fopen((folder + "/ic" + std::to_string(order) + ".tri").c_str(), "r");
  int n = 0, k;
  if (!fp || fscanf(fp, "%d", &n) != 1) exit(6);
  for (int i = 0; i < n; i++) {
    V3 q;
    if (fscanf(fp, "%d %f %f %f", &k, &q.x, &q.y, &q.z) != 4) exit(6);
    b.q.push_back(q);
  }
  onto(b.q, true);
  if (fscanf(fp, "%d", &n) != 1) exit(6);
  for (int i = 0; i < n; i++) {
    int c[3];
    if (fscanf(fp, "%d %d %d %d", &k, &c[0], &c[1], &c[2]) != 4) exit(6);
    for (int j = 0; j < 3; j++) {
      V3 u = b.q[c[j] - 1], v = b.q[c[(j + 1) % 3] - 1];
      f64 x = u.x - v.x, y = u.y - v.y, z = u.z - v.z;
      b.longest = std::max(b.longest, sqrt(x * x + y * y + z * z));
    }
  }
  fclose(fp);
  return b;
}
struct Near {  // surfio §148.1 with one shell: the nearest vertex, the first found of equally near ones
  const std::vector<V3> &q;
  f32 res;
  std::unordered_map<uint64_t, std::vector<int>> box;
  static uint64_t key(int x, int y, int z) { return (uint64_t)(uint32_t)x << 42 | (uint64_t)(uint32_t)y << 21 | (uint32_t)z; }
  Near(const Ball &b) : q(b.q), res((f32)(2 * b.longest))
  {
    auto in = [&](f32 x) { return (int)(x / res + 1000); };
    for (size_t i = 0; i < q.size(); i++) box[key(in(q[i].x), in(q[i].y), in(q[i].z))].push_back((int)i);
  }
  int of(V3 a) const
  {
    int best = -1, at_[3], off[3];
    f64 d = 1e6, v[3] = {a.x / (f64)res + 1000, a.y / (f64)res + 1000, a.z / (f64)res + 1000};
    for (int i = 0; i < 3; i++) at_[i] = (int)v[i], off[i] = v[i] - at_[i] <= 0.5 ? -1 : 0;
    auto scan = [&](int i, int j, int k) {
      auto it = box.find(key(at_[0] + i, at_[1] + j, at_[2] + k));
      if (it == box.end()) return;
      for (int u : it->second) { f64 x_ = (f64)q[u].x - a.x, y_ = (f64)q[u].y - a.y, z_ = (f64)q[u].z - a.z, s = (x_ * x_ + y_ * y_) + z_ * z_; if (s < d) d = s, best = u; }
    };
    for (int i = 0; i < 2; i++) for (int j = 0; j < 2; j++) for (int k = 0; k < 2; k++) scan(off[0] + i, off[1] + j, off[2] + k);
    if (sqrt(d) <= res / 2) return best;
    for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) for (int k = -1; k <= 1; k++) {
      if (i >= off[0] && i <= off[0] + 1 && j >= off[1] && j <= off[1] + 1 && k >= off[2] && k <= off[2] + 1) continue;
      scan(i, j, k);
    }
    if (best < 0) exit(7);
    return best;
  }
};
static std::vector<f32> values(const std::string &name)  // a curvature file
{
  FILE *fp = fopen(name.c_str(), "rb");
  if (!fp) exit(8);
  std::vector<unsigned char> b;
  for (int c; (c = fgetc(fp)) != EOF;) b.push_back((unsigned char)c);
  fclose(fp);
  std::vector<f32> v(nv);
  for (int i = 0; i < nv; i++) v[i] = bef(&b[15 + 4 * (size_t)i]);
  return v;
}
static std::vector<std::vector<f32>> x;  // per vertex its inputs
static std::vector<int> prior_node, class_node, label;
static const Class *class_of(int node, int l) { for (const Class &c : classes[node]) if (c.label == l) return &c; return nullptr; }
static f32 distance(const Class &c, const std::vector<f32> &v)
{
  std::vector<f32> d(N), t(N);
  for (int i = 0; i < N; i++) d[i] = c.m[i] - v[i];
  for (int i = 0; i < N; i++) { f32 s = 0; for (int j = 0; j < N; j++) s += c.I[N * i + j] * d[j]; t[i] = s; }
  f32 s = 0;
  for (int i = 0; i < N; i++) s += d[i] * t[i];
  return s;
}
static int alone(int v, const std::set<int> &but = {})  // §4
{
  f64 best = 0;
  int l = -1;
  for (const Prior &p_ : priors[prior_node[v]]) {
    if (but.count(p_.label)) continue;
    const Class *c = class_of(class_node[v], p_.label);
    if (!c) continue;
    f64 q = p_.prior * (exp(-0.5 * distance(*c, x[v])) / sqrt(c->det));
    if (l == -1 || q > best) best = q, l = p_.label;
  }
  return l;
}
static std::vector<V3> there;  // the original positions
static f64 likelihood(int v, int l)  // §5.2
{
  int keep = label[v];
  label[v] = l;
  f64 total = 0;
  for (int k = -1; k < n1[v]; k++) {
    int u = k < 0 ? v : nb[v][k];
    const Prior *q = nullptr;
    for (const Prior &r : priors[prior_node[u]]) if (r.label == label[u]) { q = &r; break; }
    const Class *c = class_of(class_node[u], label[u]);
    if (!q || !c) { total += -10000000; continue; }
    f64 s = -0.5 * distance(*c, x[v]) - 0.5 * log(c->det), beside_ = 0;
    for (int j = 0; j < n1[u]; j++) {
      int w = nb[u][j];
      V3 d = there[w] - there[u];
      f32 a = fabsf((d.x * e1[u].x + d.y * e1[u].y) + d.z * e1[u].z), b = fabsf((d.x * e2[u].x + d.y * e2[u].y) + d.z * e2[u].z);
      f32 r = 0;
      for (const auto &m : q->beside[a > b ? 0 : 2]) if (m.first == label[w]) { r = m.second; break; }
      beside_ += r < EPS ? -10000000 : log(r);
    }
    total += s + (beside_ + log(q->prior));
  }
  label[v] = keep;
  return total;
}
int main(int argc, char **argv)
{
  if (argc < 9) return 2;
  // §2: the atlas
  gcs = fopen(argv[3], "rb");
  if (!gcs || i32() != (int)0xababcdcd) return 2;
  N = i32();
  int C = i32(), P = i32();
  for (int i = 0; i < N; i++) {
    Input q;
    q.type = i32();
    int n_ = i32();
    std::string s(n_, 0);
    if (fread(&s[0], 1, n_, gcs) != (size_t)n_) return 3;
    q.name = s.c_str();
    q.averages = i32();
    q.flags = i32();
    inputs.push_back(q);
  }
  const Ball Cs = icosahedron(argv[4], C), Ps = icosahedron(argv[4], P);
  fprintf(stderr, "%d inputs, classes on order %d, priors on order %d\n", N, C, P);
  classes.resize(Cs.q.size());
  priors.resize(Ps.q.size());
  for (auto &node : classes) {
    node.resize(i32());
    i32();
    for (Class &c : node) { c.label = i32(); c.trained = i32(); c.m = matrix(N, 1); c.S = matrix(N, N); }
  }
  for (auto &node : priors) {
    node.resize(i32());
    i32();
    for (Prior &q : node) {
      q.label = i32();
      q.prior = f32_();
      for (auto &b : q.beside) { i32(); b.resize(i32()); for (auto &m : b) m.first = i32(), m.second = f32_(); }
    }
  }
  COLOR_TABLE *ct = nullptr;
  if (i32() == 1) ct = CTABreadFromBinary(gcs);
  if (!ct) return 4;
  fclose(gcs);
  auto named = [&](const char *s) { int i, a = -1; CTABfindName(ct, s, &i); if (i >= 0) CTABannotationAtIndex(ct, i, &a); return a; };
  // the covariances
  {
    f64 K = N * (N + 1) / 2 + N;
    std::vector<f64> s(N, 0);
    int n_ = 0, bad = 0, ill = 0;
    for (auto &node : classes) for (Class &c : node) { decided(c); if (c.trained * N > 2.5 * K || (c.trained == 0 && c.det > 1)) { n_++; for (int i = 0; i < N; i++) s[i] += c.S[N * i + i]; } }
    f64 B = 1;
    printf("average std = ");
    for (f64 &v : s) v /= n_, B *= v, printf("%2.1f ", sqrt(v));
    B /= pow(100, N);
    printf("  using min determinant for regularization = %2.3f\n", B);
    for (auto &node : classes) for (Class &c : node) {
      bool singular = c.det <= 0 || c.I.empty(), poor = (c.trained * N < 2 * K && c.det < 0.1) || (c.det < B && c.trained < 4 * K);
      if (!singular && !poor) continue;
      (singular ? bad : ill)++;
      for (int i = 0; i < N; i++) c.S[N * i + i] += s[i];
      decided(c);
    }
    printf("%d singular and %d ill-conditioned covariance matrices regularized\n", bad, ill);
  }
  // §3: the surface
  if (!read_surface(argv[1])) return 5;
  use = n2;
  fundamental(-1);
  there = p;
  x.assign(nv, std::vector<f32>(N));
  for (int i = 0; i < N; i++) {
    if (i == 0) { curv = H; average(inputs[0].averages); }
    else curv = values(std::string(argv[8]) + "." + inputs[i].name);
    if (inputs[i].flags & 1) normalise();
    for (int v = 0; v < nv; v++) x[v][i] = curv[v];
  }
  std::vector<int> nb1 = n1, nb2 = n2;
  std::vector<std::vector<int>> rings = nb;
  std::vector<V3> d1 = e1, d2 = e2;
  const std::vector<f32> share = area;  // each vertex's area on the surface as read
  at.clear(); corner.clear(); nb.clear();
  if (!read_surface(argv[2])) return 5;
  nb = rings; e1 = d1; e2 = d2;
  std::vector<V3> ball = p;
  onto(ball, true);
  {
    Near np(Ps), nc(Cs);
    prior_node.resize(nv); class_node.resize(nv);
    for (int v = 0; v < nv; v++) prior_node[v] = np.of(ball[v]), class_node[v] = nc.of(Ps.q[prior_node[v]]);
  }
  // §4
  label.resize(nv);
  for (int v = 0; v < nv; v++) label[v] = alone(v);
  // §5.3
  std::vector<int> aseg(256 * 256 * 256);
  FILE *fp = fopen(argv[5], "rb");
  if (!fp || fread(aseg.data(), 4, aseg.size(), fp) != aseg.size()) return 6;
  fclose(fp);
  const int cc = named("corpuscallosum"), wall = named("Medial_wall"), unknown = named("unknown");
  auto midline = [&] {
    int changed = 0;
    for (int v = 0; v < nv; v++) {
      V3 q = there[v];
      int i = nint(128 - (f64)q.x), j = nint(128 - (f64)q.z), k = nint((f64)q.y + 128), l = label[v];
      int a = i < 0 || j < 0 || k < 0 || i > 255 || j > 255 || k > 255 ? 0 : aseg[i + 256 * (j + 256 * (size_t)k)];
      if (a >= 251 && a <= 255) l = cc >= 0 ? cc : wall;
      else if (a == 4 || a == 5 || a == 43 || a == 44 || a == 10 || a == 49 || a == 11 || a == 50) l = wall >= 0 ? wall : unknown;
      else if (l == cc) l = alone(v, {cc});
      changed += l != label[v];
      label[v] = l;
    }
    printf("%d labels changed using aseg\n", changed);
  };
  midline();
  // §5.2
  printf("relabeling using gibbs priors...\n");
  setRandomSeed(argc > 9 ? atol(argv[9]) : 1234);
  std::vector<int> order(nv);
  std::vector<char> look(nv, 1);
  for (int pass = 0;; pass++) {
    for (int v = 0; v < nv; v++) order[v] = v;
    for (int i = 0; i < nv; i++) { int j = (int)randomNumber(0.0, (f64)nv - 0.0001); std::swap(order[i], order[j]); }
    int changed = 0, seen = 0;
    std::vector<char> next(nv, 0);
    for (int v : order) {
      if (!look[v]) continue;
      seen++;
      if (priors[prior_node[v]].size() <= 1) continue;
      f64 best = likelihood(v, label[v]);
      int l = label[v];
      for (const Prior &q : priors[prior_node[v]]) { if (q.label == l) continue; f64 t = likelihood(v, q.label); if (t > best) best = t, l = q.label; }
      if (l == label[v]) continue;
      changed++;
      label[v] = l;
      next[v] = 1;
      for (int k = 0; k < n1[v]; k++) next[nb[v][k]] = 1;
    }
    look = next;
    printf("%03d: %6d changed, %d examined...\n", pass, changed, seen);
    if (!changed) break;
  }
  midline();
  // §6: the islands, by the areas of the surface as read
  {
    for (int round = 0; round < 6; round++) {
      std::vector<int> piece(nv, -1);
      std::vector<std::vector<int>> all;
      std::vector<f64> size;
      for (int v = 0; v < nv; v++) {
        if (piece[v] >= 0 || !label[v]) continue;
        std::vector<int> l(1, v);
        piece[v] = (int)all.size();
        for (size_t i = 0; i < l.size(); i++) for (int k = 0; k < n1[l[i]]; k++) { int w = nb[l[i]][k]; if (piece[w] < 0 && label[w] == label[v]) piece[w] = piece[v], l.push_back(w); }
        f64 a = 0;
        for (int w : l) a += share[w];
        all.push_back(l); size.push_back(a);
      }
      int small = 0, moved = 0;
      std::vector<char> done(nv, 0), given(all.size(), 0);
      for (size_t i = 0; i < all.size(); i++) {  // annotation by annotation, in the order of their first pieces, as the annotations are now
        if (given[i]) continue;
        const int l = label[all[i][0]];
        f64 most = 0;
        for (size_t s = i; s < all.size(); s++) if (!given[s] && label[all[s][0]] == l) most = std::max(most, size[s]);
        for (size_t s = i; s < all.size(); s++) {
          if (given[s] || label[all[s][0]] != l) continue;
          given[s] = 1;
          if (!(size[s] < (f32)0.1 * most)) continue;
          small++;
          for (bool again = true; again;) {
            again = false;
            for (int v : all[s]) {
              if (done[v]) continue;
              int to = 0, best = 0;
              bool found = false;
              for (int k = 0; k < n1[v]; k++) {
                int w = label[nb[v][k]];
                if (w == l) continue;
                int q = (int)likelihood(v, w);
                if (!found || q > best) best = q, to = w, found = true;
              }
              if (!found) continue;
              label[v] = to;
              done[v] = 1;
              moved++;
              again = true;
            }
          }
        }
      }
      printf("%03d: %zu total segments, %d labels (%d vertices) changed\n", round, all.size(), small, moved);
      if (!moved) break;
    }
  }
  // §7.2: the mode filter, two rings
  {
    int changed = 0, f = 0;
    auto index = [&](int a) { int i; CTABfindAnnotation(ct, a, &i); return i; };
    for (; f < 10; f++) {
      std::vector<int> to = label;
      changed = 0;
      for (int v = 0; v < nv; v++) {
        std::map<int, int> count;
        auto add = [&](int a) { int i = index(a); if (i >= 0) count[i]++; };
        add(label[v]);
        for (int k = 0; k < n2[v]; k++) add(label[nb[v][k]]);
        int own = index(label[v]), most = own >= 0 ? count[own] : 0;
        to[v] = own >= 0 ? label[v] : 0;
        for (auto &q : count) if (q.first >= 1 && q.second > most) { most = q.second; CTABannotationAtIndex(ct, q.first, &to[v]); }  // never the first entry
        changed += to[v] != label[v];
      }
      label = to;
      if (!changed) break;
    }
    printf("%d filter iterations complete (10 requested, %d changed)\n", f, changed);
  }
  // §7.3
  {
    std::vector<char> inside(nv, 0);
    FILE *lf = fopen(argv[6], "r");
    char line[1000];
    int n_ = 0, k;
    if (!lf || !fgets(line, 1000, lf) || fscanf(lf, "%d", &n_) != 1) return 7;
    for (int i = 0; i < n_; i++) { f32 a, b, c, d; if (fscanf(lf, "%d %f %f %f %f", &k, &a, &b, &c, &d) != 5) return 7; inside[k] = 1; }
    fclose(lf);
    std::set<int> three;
    for (int a : {wall, unknown, cc}) if (a >= 0) three.insert(a);
    int marked = 0, changed = 0;
    std::vector<int> open;
    for (int v = 0; v < nv; v++) {
      if (!inside[v]) { label[v] = 0; continue; }
      if (label[v] > 0 && !three.count(label[v])) continue;
      marked++;
      int l = alone(v, three);
      if (l < 0) { open.push_back(v); label[v] = -1; continue; }
      label[v] = l;
      changed++;
    }
    for (bool again = true; again && !open.empty();) {
      again = false;
      for (int &v : open) {
        if (v < 0) continue;
        for (int k_ = 0; k_ < n1[v]; k_++) { int t = label[nb[v][k_]]; if (t > 0 && !three.count(t)) { label[v] = t; changed++; v = -1; again = true; break; } }
      }
    }
    printf("%d vertices marked for relabeling...\n%d labels changed in reclassification.\n", marked, changed);
  }
  write(argv[7], label.data(), 4 * (size_t)nv);
  return 0;
}
