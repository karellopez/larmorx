// SPDX-License-Identifier: Apache-2.0
// A check of specs/mri_ca_label.md's sections 4.2 to 4.11, written by the spec writer from that text alone (README.md
// beside this file: closed to the program's clean room). recon-all's call on one head, with the renormalised atlas taken
// from FreeSurfer's own run (`-write_renorm`), since the renormalisation is specs/freesurfer-mri-ca-register.md's.
//
//   model <folder> <seed> <first atlas> <output folder> [steps]
//
// The seed: -1 the program's own (section 4.12), any other number other orders of the visits.
// The folder holds, raw and little-endian, x fastest: norm.u8 (the image), prior.i16 (three numbers a voxel: its prior
// point), dims.txt (width height depth), and renorm.gca (`-write_renorm`'s). The first atlas is the program's own: section 4.2
// and the first labelling are done from it. Written to the output folder: m_post.i32, the labels; with `steps` also
// m_<step>.i32 after each step (64 MB each for a head).
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <map>
#include <string>
#include <vector>

struct Class {
  int label, train;
  double mean, var;
  std::vector<std::pair<int, float>> side[6];
};
struct Node {
  int total;
  std::vector<Class> c;
};
struct Point {
  int total;
  std::vector<std::pair<int, float>> l;
};
struct Atlas {
  int nx, ny, nz, px, py, pz;
  std::vector<Node> n;
  std::vector<Point> p;
  const Node &node(int x, int y, int z) const { return n[((size_t)x * ny + y) * nz + z]; }
  Node &node(int x, int y, int z) { return n[((size_t)x * ny + y) * nz + z]; }
  const Point &point(int x, int y, int z) const { return p[((size_t)x * py + y) * pz + z]; }
};

static std::vector<unsigned char> slurp(const std::string &f)
{
  std::vector<unsigned char> b;
  FILE *fp = fopen(f.c_str(), "rb");
  if (!fp) { fprintf(stderr, "no %s\n", f.c_str()); exit(1); }
  fseek(fp, 0, SEEK_END);
  b.resize((size_t)ftell(fp));
  rewind(fp);
  if (fread(b.data(), 1, b.size(), fp) != b.size()) exit(1);
  fclose(fp);
  return b;
}
static Atlas read_atlas(const std::string &f)
{
  std::vector<unsigned char> b = slurp(f);
  size_t at = 0;
  auto i4 = [&] { uint32_t v = (uint32_t)b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3]; at += 4; return (int)v; };
  auto f4 = [&] { int v = i4(); float x; memcpy(&x, &v, 4); return x; };
  Atlas a;
  float version = f4(), sp = f4(), sn = f4();
  a.px = i4(), a.py = i4(), a.pz = i4(), a.nx = i4(), a.ny = i4(), a.nz = i4();
  int inputs = i4(), flags = i4();
  printf("atlas %g: spacings %g %g, points %d %d %d, nodes %d %d %d, inputs %d, flags %d\n", version, sp, sn, a.px, a.py, a.pz, a.nx, a.ny, a.nz, inputs, flags);
  a.n.resize((size_t)a.nx * a.ny * a.nz);
  for (Node &n : a.n) {
    int k = i4();
    n.total = i4();
    n.c.resize((size_t)k);
    for (Class &c : n.c) {
      c.label = i4();
      c.mean = f4();
      c.var = f4();
      for (auto &s : c.side) {
        int m = i4();
        for (int j = 0; j < m; j++) { int l = i4(); s.push_back({l, f4()}); }
      }
    }
  }
  a.p.resize((size_t)a.px * a.py * a.pz);
  for (Point &p : a.p) {
    int k = i4();
    p.total = i4();
    for (int j = 0; j < k; j++) { int l = i4(); p.l.push_back({l, f4()}); }
  }
  for (int x = 0; x < a.nx; x++) for (int y = 0; y < a.ny; y++) for (int z = 0; z < a.nz; z++) {
    Node &n = a.node(x, y, z);
    const Point &p = a.point(2 * x, 2 * y, 2 * z);
    for (Class &c : n.c) {
      float pr = p.total > 0 ? 0.1f / p.total : 1e-10f;
      for (auto &q : p.l) if (q.first == c.label) pr = std::fabs((double)q.second) < 1e-15 ? 1e-10f : q.second;
      c.train = (int)((float)n.total * pr);
    }
  }
  return a;
}

// specs/freesurfer-core.md section 9: the program's generator (VXL's vnl_random, larmorx_core::vnl_random's open form:
// Marsaglia and Zaman's subtract with borrow) started from a seed, its first draw dropped, and a permutation
struct Generator {
  uint64_t a[37], borrow = 0;
  int at = 0;
  explicit Generator(int64_t seed)
  {
    uint64_t q = (uint64_t)seed;
    for (uint64_t &x : a) x = q = (q * 1664525u + 1) & 0xffffffffu;
    for (int i = 0; i < 1000; i++) next();
    draw();
  }
  uint32_t next()
  {
    uint64_t p = a[(37 + at - 24) % 37], q = (p - a[at] - borrow) & 0xffffffffu;
    if (q < p) borrow = 0;
    if (q > p) borrow = 1;
    a[at] = q;
    at = (at + 1) % 37;
    return (uint32_t)q;
  }
  double draw()
  {
    double hi = next() / 4294967295.0, lo = next() / (4294967295.0 * 4294967295.0);
    return (float)(hi + lo);
  }
  void permute(std::vector<uint32_t> &o)
  {
    for (size_t i = 0; i < o.size(); i++) o[i] = (uint32_t)i;
    for (size_t i = 0; i < o.size(); i++) std::swap(o[i], o[(size_t)(draw() * ((double)o.size() - 0.0001))]);
  }
};

static int W, H, D;
static std::vector<uint8_t> I;
static std::vector<int16_t> Q;  // the prior point, three a voxel
static size_t vox(int x, int y, int z) { return ((size_t)z * H + y) * W + x; }
static bool hypo(int l) { return l == 77 || l == 78 || l == 79; }

struct Model {
  const Atlas &a;
  std::vector<int> L, ind;
  std::map<std::pair<size_t, int>, const Class *> near;
  explicit Model(const Atlas &at) : a(at), L(I.size(), 0) {}

  const Point &pt(size_t v) const { return a.point(Q[3 * v], Q[3 * v + 1], Q[3 * v + 2]); }
  size_t nd(size_t v) const { return ((size_t)(Q[3 * v] / 2) * a.ny + Q[3 * v + 1] / 2) * a.nz + Q[3 * v + 2] / 2; }
  const Class *own(size_t n, int l) const
  {
    for (const Class &c : a.n[n].c) if (c.label == l) return &c;
    return NULL;
  }
  // section 4.3: the node's class of the label, else the nearest node's with a trained one
  const Class *cls(size_t n, int l)
  {
    if (const Class *c = own(n, l)) return c;
    auto k = std::make_pair(n, l);
    auto f = near.find(k);
    if (f != near.end()) return f->second;
    int x0 = (int)(n / a.nz / a.ny), y0 = (int)(n / a.nz % a.ny), z0 = (int)(n % a.nz);
    const Class *best = NULL;
    double d0 = 1e9;
    for (int w = 1; w <= std::max({a.nx, a.ny, a.nz}) && !best; w += 2)
      for (int x = std::max(0, x0 - w); x <= std::min(a.nx - 1, x0 + w); x++)
        for (int y = std::max(0, y0 - w); y <= std::min(a.ny - 1, y0 + w); y++)
          for (int z = std::max(0, z0 - w); z <= std::min(a.nz - 1, z0 + w); z++) {
            double d = (x - x0) * (x - x0) + (y - y0) * (y - y0) + (z - z0) * (z - z0);
            if (d >= d0) continue;
            for (const Class &c : a.node(x, y, z).c)
              if (c.label == l && c.train != 0) { best = &c; d0 = d; }
          }
    return near[k] = best;
  }
  static double logd(const Class &c, double v) { return -std::log(std::sqrt(c.var)) - 0.5 * (v - c.mean) * (v - c.mean) / c.var; }
  static double prior(const Point &p, int l)
  {
    for (auto &q : p.l) if (q.first == l) return std::fabs((double)q.second) < 1e-15 ? 1e-10 : q.second;
    return p.total > 0 ? 0.1f / p.total : 1e-10;
  }
  static int likely(const Point &p)
  {
    int l = 0;
    float m = -1;
    for (auto &q : p.l) if (q.second > m) m = q.second, l = q.first;
    return l;
  }
  int at(int x, int y, int z) const { return L[vox(std::clamp(x, 0, W - 1), std::clamp(y, 0, H - 1), std::clamp(z, 0, D - 1))]; }
  double gibbs(int x, int y, int z, int l, double w)
  {
    size_t v = vox(x, y, z);
    const Point &p = pt(v);
    if (p.l.empty()) return l == 0 ? 0 : -1e8;
    const Class *c = cls(nd(v), l);
    if (!c) return -1e8;
    static const int dx[6] = {1, -1, 0, 0, 0, 0}, dy[6] = {0, 0, 1, -1, 0, 0}, dz[6] = {0, 0, 0, 0, 1, -1};
    double s = 0;
    for (int i = 0; i < 6; i++) {
      int X = x + dx[i], Y = y + dy[i], Z = z + dz[i];
      bool in = X >= 0 && X < W && Y >= 0 && Y < H && Z >= 0 && Z < D;
      int nl = in ? L[vox(X, Y, Z)] : l;
      double q = 0;
      for (auto &e : c->side[i]) if (e.first == nl) { q = e.second; break; }
      if (std::fabs(q) < 1.1920929e-7) q = 0.1f / a.n[nd(v)].total;
      s += std::log(q);
    }
    return logd(*c, I[v]) + w * s + std::log(prior(p, l));
  }
  // section 4.4
  void label()
  {
    for (size_t v = 0; v < I.size(); v++) {
      const Point &p = pt(v);
      float best = -1e30f;
      int l = 0;
      for (auto &q : p.l) {
        const Class *c = cls(nd(v), q.first);
        if (!c) continue;
        float s = (float)(logd(*c, I[v]) + std::log(prior(p, q.first)));
        if (s > best) best = s, l = q.first;
      }
      L[v] = l;
    }
    ind = L;
  }
  // section 4.6
  void unlikely(int h, double p0, Generator &rng)
  {
    std::vector<uint8_t> settled(I.size(), 0), next;
    std::vector<uint32_t> order(I.size());
    for (int it = 0; it < 5; it++) {
      rng.permute(order);
      long changed = 0;
      std::vector<uint8_t> was = settled;
      for (uint32_t v : order) {
        if (was[v]) continue;
        settled[v] = 1;
        int l = L[v];
        if (hypo(l) || (l == likely(pt(v)) && l == ind[v])) continue;
        int x = (int)(v % W), y = (int)(v / W % H), z = (int)(v / W / H);
        std::vector<std::pair<size_t, int>> ch;
        long count = 0;
        for (int k = -h; k <= h; k++) for (int j = -h; j <= h; j++) for (int i = -h; i <= h; i++) {
          size_t u = vox(std::clamp(x + i, 0, W - 1), std::clamp(y + j, 0, H - 1), std::clamp(z + k, 0, D - 1));
          if (L[u] != l) continue;
          const Point &p = pt(u);
          int m = likely(p);
          if (m == l || prior(p, l) >= p0) continue;
          ch.push_back({u, m});
          count++;
        }
        if (ch.empty()) continue;
        auto mean = [&] {
          double s = 0;
          for (int k = -h; k <= h; k++) for (int j = -h; j <= h; j++) for (int i = -h; i <= h; i++) {
            int X = std::clamp(x + i, 0, W - 1), Y = std::clamp(y + j, 0, H - 1), Z = std::clamp(z + k, 0, D - 1);
            s += gibbs(X, Y, Z, L[vox(X, Y, Z)], 1.0);
          }
          return s;
        };
        double before = mean();
        for (auto &c : ch) L[c.first] = c.second;
        if (mean() > before) {
          changed += count;
          settled[v] = 0;
        }
        else
          for (auto &c : ch) L[c.first] = l;
      }
      printf("%ld voxels changed in iteration %d of unlikely voxel relabeling\n", changed, it);
      if (!changed) break;
      for (int e = 0; e < h; e++) {
        next = settled;
        for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
          if (settled[vox(x, y, z)]) continue;
          for (int k = -1; k <= 1; k++) for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++)
            next[vox(std::clamp(x + i, 0, W - 1), std::clamp(y + j, 0, H - 1), std::clamp(z + k, 0, D - 1))] = 0;
        }
        settled.swap(next);
      }
    }
  }
  // section 4.7
  void cortex_white()
  {
    long n = 0, g = 0;
    for (size_t v = 0; v < I.size(); v++) {
      int l = L[v];
      if (l != 2 && l != 3 && l != 41 && l != 42) continue;
      int wm = l <= 3 ? 2 : 41, gm = l <= 3 ? 3 : 42;
      const Class *cw = own(nd(v), wm), *cg = own(nd(v), gm);
      if (!cw || !cg) continue;
      double pw = 0, pg = 0;
      for (auto &q : pt(v).l) { if (q.first == wm) pw = q.second; if (q.first == gm) pg = q.second; }
      if (!(pw > 0 && pg > 0)) continue;
      double dw = std::fabs(I[v] - cw->mean), dg = std::fabs(I[v] - cg->mean);
      int to = dw <= dg ? wm : gm;
      if (to == l || (to == wm ? pg : pw) >= 0.9) continue;
      L[v] = to;
      n++;
      g += to == gm;
    }
    printf("%ld gm and wm labels changed (%%%2.0f to gray, %%%2.0f to white out of all changed labels)\n", n, 100.0 * g / n, 100.0 * (n - g) / n);
  }
  bool can(size_t v, int l) const
  {
    for (auto &q : pt(v).l) if (q.first == l) return true;
    return false;
  }
  // steps to the first voxel of a label along an axis, the largest plus one without one
  template <class T> int steps(const std::vector<int> &S, int x, int y, int z, int dx, int dy, int dz, int most, T is) const
  {
    for (int d = 1; d <= most; d++)
      if (is(S[vox(std::clamp(x + d * dx, 0, W - 1), std::clamp(y + d * dy, 0, H - 1), std::clamp(z + d * dz, 0, D - 1))])) return d;
    return most + 1;
  }
  // section 4.8
  void hippocampus()
  {
    long n = 0;
    auto each = [&](auto f) { for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) f(x, y, z, vox(x, y, z)); };
    auto is = [](int l) { return [l](int k) { return k == l; }; };
    std::vector<int> S = L;
    auto s = [&](int x, int y, int z) { return S[vox(std::clamp(x, 0, W - 1), std::clamp(y, 0, H - 1), std::clamp(z, 0, D - 1))]; };
    each([&](int x, int y, int z, size_t v) {  // 1
      if (!own(nd(v), 17) && !own(nd(v), 53)) return;
      int l = S[v];
      if (l == 4 || l == 5 || l == 43 || l == 44) {
        bool left = l <= 5;
        int X = std::clamp(left ? x - 1 : x + 1, 0, W - 1);
        size_t u = vox(X, y, z);
        if (S[u] == (left ? 3 : 42) && can(u, left ? 17 : 53)) { n += L[u] != (left ? 17 : 53); L[u] = left ? 17 : 53; }
      }
      else if (l == 17 || l == 53) {
        int wm = l == 17 ? 2 : 41;
        const Class *cw = own(nd(v), wm), *ch = own(nd(v), l);
        if (!cw || !ch || !can(v, wm)) return;
        double pw = std::exp(logd(*cw, I[v])), ph = std::exp(logd(*ch, I[v]));
        if (pw < 0.5 * ph) return;
        int b = steps(S, x, y, z, 0, 0, -1, 2, is(wm)), f = steps(S, x, y, z, 0, 0, 1, 2, is(wm));
        int q = steps(S, x, y, z, -1, 0, 0, 2, is(wm)), r = steps(S, x, y, z, 1, 0, 0, 2, is(wm));
        if ((b <= 2 && f <= 2) || (q <= 2 && r <= 2) || (s(x, y - 1, z) == wm && (s(x - 1, y, z) == wm || s(x + 1, y, z) == wm))) L[v] = wm, n++;
      }
    });
    save("h1");
    for (int t = 0; t < 2; t++) each([&](int x, int y, int z, size_t v) {  // 2
      int l = L[v];
      if (l != 17 && l != 53) return;
      int wm = l == 17 ? 2 : 41, gm = l == 17 ? 3 : 42;
      if (!can(v, gm)) return;
      int wa = steps(L, x, y, z, 0, -1, 0, 3, is(wm)), ha = steps(L, x, y, z, 0, -1, 0, 3, is(l));
      int gb = steps(L, x, y, z, 0, 1, 0, 3, is(gm)), wb = steps(L, x, y, z, 0, 1, 0, l == 17 ? 2 : 3, is(wm));
      int vb = steps(L, x, y, z, 0, 1, 0, 3, [l](int k) { return l == 17 ? k == 4 || k == 5 : k == 43 || k == 44; });
      if (wa < ha && gb < wb && !(vb < gb)) L[v] = gm, n++;
    });
    save("h2");
    for (int t = 0; t < 3; t++) {  // 3
      S = L;
      each([&](int x, int y, int z, size_t v) {
        int l = S[v];
        if (l != 3 && l != 42) return;
        int hp = l == 3 ? 17 : 53, wm = l == 3 ? 2 : 41;
        if (can(v, hp) && steps(S, x, y, z, 0, -1, 0, 2, is(hp)) <= 2 && steps(S, x, y, z, 0, 1, 0, 3, is(wm)) <= 3) L[v] = hp, n++;
      });
    }
    save("h3");
    S = L;
    each([&](int x, int y, int z, size_t v) {  // 4
      int l = L[v];
      if (l != 17 && l != 53) return;
      if (!can(v, 3) && !can(v, 42)) return;
      int run = 0;
      for (int d = 1; d <= 8 && run < 5; d++) {
        int k = at(x, y + d, z);
        if (k == 0) run++;
        else if (k == l) run = 0;
        else break;
      }
      if (run >= 5) L[v] = l == 17 ? 3 : 42, n++;
    });
    save("h4");
    each([&](int x, int y, int z, size_t v) {  // 5
      int l = L[v];
      if (l != 17 && l != 53) return;
      if ((can(v, 3) || can(v, 42)) && over(x, y, z, l, l == 17 ? 2 : 41)) L[v] = l == 17 ? 3 : 42, n++;
    });
    save("h5");
    for (;;) {  // 6
      long c = 0;
      std::vector<int> out = L;
      each([&](int x, int y, int z, size_t v) {
        int l = S[v];
        if (l != 3 && l != 42) return;
        int hp = l == 3 ? 17 : 53, k = 0;
        if (!can(v, hp)) return;
        for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) for (int m = -1; m <= 1; m++) k += s(x + i, y + j, z + m) == hp;
        if (k >= 20) out[v] = hp, c++;
      });
      L = out;
      S = L;
      n += c;
      if (!c) break;
    }
    save("h6");
    for (long c = 1; c;) {  // 7
      c = 0;
      each([&](int x, int y, int z, size_t v) {
        if (L[v] != 3 || !can(v, 17)) return;
        for (int d = 1; d <= 8; d++) if (at(x - d, y, z) != 17) return;
        L[v] = 17;
        c++;
      });
      n += c;
    }
    printf("%ld hippocampal voxels changed.\n", n);
  }
  // among the 10 voxels above, a run of 3 of the white matter and after it a run of 2 of the label
  bool over(int x, int y, int z, int l, int wm) const
  {
    int run = 0, d = 1;
    for (; d <= 10 && run < 3; d++) run = at(x, y - d, z) == wm ? run + 1 : 0;
    if (run < 3) return false;
    for (run = 0; d <= 10 && run < 2; d++) run = at(x, y - d, z) == l ? run + 1 : 0;
    return run >= 2;
  }
  // section 4.9
  void amygdala()
  {
    long n = 0;
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      size_t v = vox(x, y, z);
      int l = L[v];
      if (l != 18 && l != 54) continue;
      int gm = l == 18 ? 3 : 42;
      if (can(v, gm) && over(x, y, z, l, l == 18 ? 2 : 41)) L[v] = gm, n++;
    }
    printf("%ld amygdala voxels changed.\n", n);
  }
  // section 4.10
  void gibbs_passes(double w, Generator &rng)
  {
    std::vector<uint32_t> order;
    std::vector<uint8_t> moved(I.size(), 1), now;
    for (int pass = 0; pass < 200; pass++) {
      order.clear();
      if (pass == 0) {
        std::vector<std::vector<uint32_t>> bin(256);
        for (int x = 0; x < W; x++) for (int y = 0; y < H; y++) for (int z = 0; z < D; z++) {
          size_t v = vox(x, y, z);
          double most = 0, sum = 0;
          for (const Class &c : a.n[nd(v)].c) {
            double q = std::exp(logd(c, I[v])) * prior(pt(v), c.label);
            most = std::max(most, q), sum += q;
          }
          bin[std::clamp(sum > 0 ? (int)(255 * most / sum) : 0, 0, 255)].push_back((uint32_t)v);
        }
        for (auto &b : bin) order.insert(order.end(), b.begin(), b.end());
      }
      else {
        order.resize(I.size());
        rng.permute(order);
      }
      now.assign(I.size(), 0);
      long n = 0;
      for (uint32_t v : order) {
        int x = (int)(v % W), y = (int)(v / W % H), z = (int)(v / W / H);
        const Point &p = pt(v);
        if (p.l.size() == 1) { now[v] = 1; continue; }  // never visited: its mark stays, its neighbours are visited each time
        bool any = pass == 0;
        for (int k = -1; k <= 1 && !any; k++) for (int j = -1; j <= 1 && !any; j++) for (int i = -1; i <= 1 && !any; i++)
          any = moved[vox(std::clamp(x + i, 0, W - 1), std::clamp(y + j, 0, H - 1), std::clamp(z + k, 0, D - 1))];
        if (!any) continue;
        int best = L[v];
        double top = gibbs(x, y, z, best, w);
        for (auto &q : p.l) {
          if (q.first == L[v]) continue;
          double s = gibbs(x, y, z, q.first, w);
          if (s > top) top = s, best = q.first;
        }
        if (best != L[v]) L[v] = best, n++, now[v] = 1;
      }
      moved.swap(now);
      printf("pass %d: %ld changed.\n", pass + 1, n);
      save("pass" + std::to_string(pass + 1));
      if (n <= 5000) break;
    }
  }
  // the connected pieces (by faces) and their voxels in specs/freesurfer-filter.md section 22's order
  static std::vector<std::vector<size_t>> segments(const std::vector<uint8_t> &on)
  {
    std::vector<int> id(on.size(), -1);
    std::vector<std::vector<size_t>> slot, part;
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      size_t v = vox(x, y, z);
      if (!on[v]) continue;
      int mine = -1;
      auto see = [&](int A, int B, int C) {
        if (A < 0 || B < 0 || C < 0) return;
        int k = id[vox(A, B, C)];
        if (k < 0 || k == mine) return;
        if (mine < 0) { mine = k; return; }
        for (size_t u : slot[k]) id[u] = mine;
        slot[mine].insert(slot[mine].end(), slot[k].begin(), slot[k].end());
        slot[k].clear();
      };
      see(x, y, z - 1), see(x, y - 1, z), see(x - 1, y, z);
      if (mine < 0) {
        for (mine = 0; mine < (int)slot.size() && !slot[mine].empty(); mine++) {}
        if (mine == (int)slot.size()) slot.emplace_back();
      }
      slot[mine].push_back(v);
      id[v] = mine;
    }
    for (auto &q : slot) if (!q.empty()) part.push_back(q);
    return part;
  }
  // section 4.11
  void pieces()
  {
    int most = 0;
    for (int l : L) most = std::max(most, l);
    for (int l = 1; l <= most; l++) {
      if (hypo(l) || l == 31 || l == 63 || (l >= 251 && l <= 255)) continue;
      std::vector<uint8_t> on(I.size());
      long all = 0;
      for (size_t v = 0; v < on.size(); v++) all += on[v] = L[v] == l;
      std::vector<std::vector<size_t>> part = segments(on);
      if (part.size() < 2) continue;
      bool vent = l == 4 || l == 5 || l == 43 || l == 44;
      std::vector<uint8_t> main_piece(vent ? I.size() : 0, 0);
      if (vent) {  // the largest piece of the label dilated three times by the 27
        std::vector<uint8_t> wide(I.size(), 0);
        for (auto &q : part) for (size_t u : q)
          for (int k = -3; k <= 3; k++) for (int j = -3; j <= 3; j++) for (int i = -3; i <= 3; i++) {
            int x = (int)(u % W) + i, y = (int)(u / W % H) + j, z = (int)(u / W / H) + k;
            if (x >= 0 && x < W && y >= 0 && y < H && z >= 0 && z < D) wide[vox(x, y, z)] = 1;
          }
        std::vector<std::vector<size_t>> w = segments(wide);
        size_t largest = 0;
        for (size_t i = 0; i < w.size(); i++) if (w[i].size() > w[largest].size()) largest = i;
        for (size_t u : w[largest]) main_piece[u] = 1;
      }
      for (size_t i = 0; i < part.size(); i++) {
        if ((double)part[i].size() / all >= 0.15) continue;
        if (vent && part[i].size() > 100) continue;
        if (vent && part[i].size() > 50 && main_piece[part[i][0]]) continue;
        const std::vector<size_t> &q = part[i];
        for (size_t v : q) {
          int x = (int)(v % W), y = (int)(v / W % H), z = (int)(v / W / H), best = 0;
          double top = -1e30;
          std::vector<int> seen;
          for (int k = -1; k <= 1; k++) for (int j = -1; j <= 1; j++) for (int m = -1; m <= 1; m++) seen.push_back(at(x + m, y + j, z + k));
          std::sort(seen.begin(), seen.end());
          seen.erase(std::unique(seen.begin(), seen.end()), seen.end());
          for (int c : seen) {
            if (c == l || (vent && (c == 31 || c == 63))) continue;
            double s = gibbs(x, y, z, c, 0.1);
            if (s >= top) top = s, best = c;
          }
          L[v] = best;
        }
      }
    }
  }
  std::string dir;
  bool steps_too = false;
  void save(const std::string &name) const
  {
    if (!steps_too && name != "post") return;
    FILE *fp = fopen((dir + "/m_" + name + ".i32").c_str(), "wb");
    fwrite(L.data(), 4, L.size(), fp);
    fclose(fp);
  }
};

// section 4.2, items 2 and 4: recon-all's call (two smoothings, covariances half pooled)
static void before(Atlas &a)
{
  for (int t = 0; t < 2; t++) {
    std::vector<std::vector<double>> m(a.n.size());
    for (int x = 0; x < a.nx; x++) for (int y = 0; y < a.ny; y++) for (int z = 0; z < a.nz; z++) {
      Node &n = a.node(x, y, z);
      auto &out = m[(size_t)(&n - a.n.data())];
      for (const Class &c : n.c) {
        double s = 0, w = 0;
        for (int i = -1; i <= 1; i++) for (int j = -1; j <= 1; j++) for (int k = -1; k <= 1; k++) {
          int X = x + i, Y = y + j, Z = z + k;
          if (X < 0 || Y < 0 || Z < 0 || X >= a.nx || Y >= a.ny || Z >= a.nz) continue;
          for (const Class &q : a.node(X, Y, Z).c)
            if (q.label == c.label) { double p = Model::prior(a.point(2 * X, 2 * Y, 2 * Z), q.label); s += p * q.mean; w += p; }
        }
        out.push_back(c.label == 0 || w < 1.1920929e-7 ? c.mean : (double)(float)(s / w));
      }
    }
    for (size_t i = 0; i < a.n.size(); i++) for (size_t k = 0; k < a.n[i].c.size(); k++) a.n[i].c[k].mean = m[i][k];
  }
  double pool = 0;  // one variance for every label: the plain mean over the classes trained enough
  long k = 0;
  for (const Node &n : a.n) for (const Class &c : n.c)
    if ((c.train == 0 && c.var > 1) || c.train > 5) pool += c.var, k++;
  pool /= (double)k;
  printf("average std[0] = %2.1f\n", std::sqrt(pool));
  for (Node &n : a.n) for (Class &c : n.c) c.var = (float)(0.5 * c.var + 0.5 * pool);
}

// section 4.5's last step: the means half way to their label's mean over the atlas
static void regular_means(Atlas &a)
{
  std::map<int, std::pair<double, double>> pool;
  auto each = [&](auto f) {
    for (int x = 0; x < a.nx; x++) for (int y = 0; y < a.ny; y++) for (int z = 0; z < a.nz; z++)
      for (Class &c : a.node(x, y, z).c) f(c, Model::prior(a.point(2 * x, 2 * y, 2 * z), c.label));
  };
  each([&](Class &c, double p) { pool[c.label].first += p * c.mean, pool[c.label].second += p; });
  each([&](Class &c, double) { if (c.label > 0) c.mean = (float)(0.5 * pool[c.label].first / pool[c.label].second + 0.5 * c.mean); });
}

int main(int argc, char **argv)
{
  if (argc < 5) return 2;
  std::string dir = argv[1], out = argv[4];
  bool every = argc > 5;
  Generator rng(atoll(argv[2]));
  FILE *fp = fopen((dir + "/dims.txt").c_str(), "r");
  if (!fp || fscanf(fp, "%d %d %d", &W, &H, &D) != 3) return 2;
  fclose(fp);
  I = slurp(dir + "/norm.u8");
  std::vector<unsigned char> q = slurp(dir + "/prior.i16");
  Q.resize(q.size() / 2);
  memcpy(Q.data(), q.data(), q.size());
  std::vector<int> first_labels;
  {
    Atlas first = read_atlas(argv[3]);
    before(first);
    Model m(first);
    m.dir = out, m.steps_too = every;
    m.label();
    m.save("pre");
    first_labels = m.L;
  }
  Atlas a = read_atlas(dir + "/renorm.gca");
  regular_means(a);
  Model m(a);
  m.dir = out, m.steps_too = every;
  m.label();
  m.ind = first_labels;
  m.save("again");
  m.unlikely(4, 0.3, rng);
  m.save("unlikely");
  m.cortex_white();
  m.save("cortex");
  m.hippocampus();
  m.save("hippo");
  m.amygdala();
  m.save("000");
  m.gibbs_passes(0.5, rng);
  m.save("gibbs");
  for (int h = 4; h >= 1; h--) {
    printf("window %d\n", h);
    m.unlikely(h, 0.3, rng);
  }
  m.save("un");
  m.pieces();
  m.save("post");
  return 0;
}
