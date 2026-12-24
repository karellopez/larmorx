// SPDX-License-Identifier: Apache-2.0
// specs/freesurfer-mris-register.md section 4 as a model: recon-all's call, in double precision and plain loops,
// written from the spec's text (README.md: CLOSED to the clean room). Not a port and not a candidate: it shows
// whether the text is enough, and what the free choices move. One thread.
//
//     model <in.bin> <out.bin> [given a b g]
//
// MODEL_CHANGE (a word) changes one rule, to see whether it matters: ring (the distances' pull over the first ring's count), scale (the
// two surfaces' area ratio), square (the correlation's direction over the variance), plain (no rule for ill-conditioned fits), short (after the
// first epoch the sulcal depth's other epochs left out), first (only the first epoch: no second feature).
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
using std::vector;
using V3 = std::array<double, 3>;
static const double R = 100.0, PI = M_PI;
static V3 operator-(const V3 &a, const V3 &b) { return {a[0] - b[0], a[1] - b[1], a[2] - b[2]}; }
static V3 operator+(const V3 &a, const V3 &b) { return {a[0] + b[0], a[1] + b[1], a[2] + b[2]}; }
static V3 operator*(double t, const V3 &a) { return {t * a[0], t * a[1], t * a[2]}; }
static double dot(const V3 &a, const V3 &b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
static V3 cross(const V3 &a, const V3 &b) {
  return {a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]};
}
static double norm(const V3 &a) { return std::sqrt(dot(a, a)); }
static V3 onto(const V3 &p) { return (R / norm(p)) * p; }

static int n, m;                                    // vertices, faces
static vector<V3> p, y;                             // the sphere, the original surface
static vector<std::array<int, 3>> f;                // faces
static vector<int> at1, nb1, at3, nb3;              // the first ring and the first three (offsets, vertices)
static vector<double> d0, a0;                       // the original distances (first ring) and face areas
static double nbrs3;                                // the mean count of vertices within three rings
static double scale2;                               // the area scale
static const int U = 256, W = 512;                  // the maps' columns (from the pole) and rows (around z)
struct Map {
  vector<double> v = vector<double>(U * W, 0.0);
  double &operator()(int u, int w) { return v[u * W + w]; }
  double operator()(int u, int w) const { return v[u * W + w]; }
};
static Map atlas[9];
static vector<double> sulc;

// ---------------------------------------------------------------- the mesh

static void rings() {
  vector<vector<int>> near(n);
  for (auto &t : f)
    for (int k = 0; k < 3; k++) near[t[k]].push_back(t[(k + 1) % 3]), near[t[(k + 1) % 3]].push_back(t[k]);
  for (auto &l : near) std::sort(l.begin(), l.end()), l.erase(std::unique(l.begin(), l.end()), l.end());
  at1.assign(n + 1, 0), at3.assign(n + 1, 0);
  vector<int> mark(n, -1);
  for (int v = 0; v < n; v++) {
    nb1.insert(nb1.end(), near[v].begin(), near[v].end());
    at1[v + 1] = (int)nb1.size();
    vector<int> all;
    mark[v] = v;
    size_t from = 0;
    for (int w : near[v]) mark[w] = v, all.push_back(w);
    for (int ring = 2; ring <= 3; ring++) {
      size_t to = all.size();
      for (size_t i = from; i < to; i++)
        for (int w : near[all[i]])
          if (mark[w] != v) mark[w] = v, all.push_back(w);
      from = to;
    }
    nb3.insert(nb3.end(), all.begin(), all.end());
    at3[v + 1] = (int)nb3.size();
  }
  nbrs3 = (double)nb3.size() / n;
}

struct Faces {
  vector<double> area;  // signed
  vector<V3> normal, ea, eb;
  int folded = 0;
};
static void metric(const vector<V3> &q, Faces &s) {
  s.area.resize(m), s.normal.resize(m), s.ea.resize(m), s.eb.resize(m), s.folded = 0;
  for (int i = 0; i < m; i++) {
    const V3 &a = q[f[i][0]], &b = q[f[i][1]], &c = q[f[i][2]];
    s.ea[i] = b - a, s.eb[i] = c - a;
    V3 x = cross(s.ea[i], s.eb[i]);
    double l = norm(x), side = dot(x, a + b + c) < 0 ? -1.0 : 1.0;
    s.area[i] = side * l / 2, s.normal[i] = (side / (l == 0 ? 1 : l)) * x, s.folded += side < 0;
  }
}

static void normals(const vector<V3> &q, vector<V3> &out) {  // the mean of the faces' unit normals
  out.assign(n, V3{0, 0, 0});
  for (auto &t : f) {
    V3 x = cross(q[t[1]] - q[t[0]], q[t[2]] - q[t[0]]);
    double l = norm(x);
    if (l == 0) continue;
    for (int k : t) out[k] = out[k] + (1 / l) * x;
  }
  for (auto &v : out) {
    double l = norm(v);
    if (l > 0) v = (1 / l) * v;
  }
}
static void plane(const V3 &v, V3 &e1, V3 &e2) {
  V3 t = std::fabs(v[0]) < 0.9 ? V3{1, 0, 0} : V3{0, 1, 0};
  e1 = cross(v, t), e1 = (1 / norm(e1)) * e1, e2 = cross(v, e1);
}

// ---------------------------------------------------------------- the features and their maps

static void normalize(vector<double> &c) {
  double s = 0, q = 0;
  for (double v : c) s += v, q += v * v;
  double mean = s / n, sd = std::sqrt(q / n - mean * mean);
  printf("  curvature mean = %.3f, std = %.3f\n", mean, sd);
  for (double &v : c) v = (v - mean) / sd;
}

static bool change(const char *what);
static bool ill(const double A[3][4]) {  // the normal matrix's smallest eigenvalue 0 in single precision, or 500,000 times below the largest
  if (change("plain")) return false;
  double p1 = A[0][1] * A[0][1] + A[0][2] * A[0][2] + A[1][2] * A[1][2], q = (A[0][0] + A[1][1] + A[2][2]) / 3, B[3][3], p2 = 2 * p1;
  for (int i = 0; i < 3; i++) p2 += (A[i][i] - q) * (A[i][i] - q);
  double s = std::sqrt(p2 / 6);
  for (int i = 0; i < 3; i++)
    for (int j = 0; j < 3; j++) B[i][j] = (A[i][j] - (i == j) * q) / s;
  double r = (B[0][0] * (B[1][1] * B[2][2] - B[1][2] * B[2][1]) - B[0][1] * (B[1][0] * B[2][2] - B[1][2] * B[2][0]) +
              B[0][2] * (B[1][0] * B[2][1] - B[1][1] * B[2][0])) / 2;
  double t = std::acos(std::min(1.0, std::max(-1.0, r))) / 3, top = q + 2 * s * std::cos(t), low = q + 2 * s * std::cos(t + 2 * PI / 3);
  return std::fabs(low) < 1.2e-7 || top / std::fabs(low) >= 500000;
}
static vector<double> mean_curvature() {  // of the original surface, a paraboloid over three rings
  vector<V3> nor;
  normals(y, nor);
  vector<double> h(n);
  int odd = 0;
  for (int v = 0; v < n; v++) {
    V3 e1, e2;
    plane(nor[v], e1, e2);
    double A[3][4] = {}, most = -1e4, least = 1e4;
    for (int i = at3[v]; i < at3[v + 1]; i++) {
      V3 o = y[nb3[i]] - y[v];
      double a = dot(o, e1), b = dot(o, e2), z = dot(o, nor[v]), r[3] = {a * a, 2 * a * b, b * b};
      for (int j = 0; j < 3; j++) {
        for (int k = 0; k < 3; k++) A[j][k] += r[j] * r[k];
        A[j][3] += r[j] * z;
      }
      double q = a * a + b * b;
      if (q > 1.2e-7) most = std::max(most, z / q), least = std::min(least, z / q);
    }
    if (ill(A)) {
      h[v] = (most + least) / 2, odd++;
      continue;
    }
    for (int j = 0; j < 3; j++) {
      int best = j;
      for (int k = j + 1; k < 3; k++)
        if (std::fabs(A[k][j]) > std::fabs(A[best][j])) best = k;
      std::swap(A[j], A[best]);
      for (int k = 0; k < 3; k++)
        if (k != j) {
          double t = A[k][j] / A[j][j];
          for (int l = j; l < 4; l++) A[k][l] -= t * A[j][l];
        }
    }
    h[v] = A[0][3] / A[0][0] + A[2][3] / A[2][2];
  }
  printf("  %d ill-conditioned fits\n", odd);
  return h;
}

static int fold(int u) { return u < 0 ? -u : u >= U ? U - (u - U + 1) : u; }
static int wrap(int w) { return ((w % W) + W) % W; }
static void place(const V3 &q, double &u, double &w) {  // the map's column and row of a direction
  double t = std::atan2(q[1], q[0]);
  if (t < 0) t += 2 * PI;
  u = U * std::atan2(std::hypot(q[0], q[1]), q[2]) / PI, w = W * t / (2 * PI);
}
static double sample(const Map &M, double u, double w, bool turn = true) {
  double fu = std::floor(u), fw = std::floor(w), du = u - fu, dw = w - fw, s = 0;
  for (int i = 0; i < 2; i++)
    for (int j = 0; j < 2; j++) {
      int c = (int)fu + i, r = (int)fw + j;
      if (c >= U || c < 0) {
        if (turn) r += W / 2;
        c = fold(c);
      }
      s += (i ? du : 1 - du) * (j ? dw : 1 - dw) * M(c, wrap(r));
    }
  return s;
}
static double sample(const Map &M, const V3 &q) {
  double u, w;
  place(q, u, w);
  return sample(M, u, w);
}

static Map to_map(const vector<double> &c) {
  Map M;
  vector<int> count(U * W, 0);
  for (int v = 0; v < n; v++) {
    double u, w;
    place(p[v], u, w);
    int i = fold((int)std::lround(u)) * W + wrap((int)std::lround(w));
    M.v[i] += c[v], count[i]++;
  }
  vector<char> have(U * W);
  for (int i = 0; i < U * W; i++) have[i] = count[i] > 0, M.v[i] = count[i] ? M.v[i] / count[i] : 0;
  for (bool open = true; open;) {
    open = false;
    Map N = M;
    vector<char> then = have;
    for (int u = 0; u < U; u++)
      for (int w = 0; w < W; w++)
        if (!have[u * W + w]) {
          double s = 0;
          int k = 0;
          for (int i = -1; i <= 1; i++)
            for (int j = -1; j <= 1; j++) {
              int at = fold(u + i) * W + wrap(w + j);
              if (have[at]) s += M.v[at], k++;
            }
          if (k) N.v[u * W + w] = s / k, then[u * W + w] = 1;
          else open = true;
        }
    M = N, have = then;
  }
  return M;
}

static Map blur(const Map &P, double s) {
  Map M;
  int L = (int)std::lround(6 * s) + 1;
  if (L % 2 == 0) L++;
  double k = 1 / (s * s);
  vector<double> line(W), g;
  for (int u = 0; u < U; u++) {
    double q = std::sin(u * PI / U);
    q *= q;
    int len = q < 1.2e-7 ? 4 * L : std::min(4 * L, (int)std::sqrt(L * (double)L + L * (double)L / q));
    int h = std::min({len, U - 1, W - 1}) / 2;
    std::fill(line.begin(), line.end(), 0.0);
    double total = 0, row = 0;
    for (int i = -h; i <= h; i++) {
      double e = std::exp(-i * (double)i * k);
      int c = u + i, turn = 0;
      if (c < 0 || c >= U) c = fold(c), turn = W / 2;
      for (int w = 0; w < W; w++) line[w] += e * P(c, (w + turn) % W);
      total += e;
    }
    g.assign(2 * h + 1, 0.0);
    for (int j = -h; j <= h; j++) row += g[j + h] = std::exp(-q * j * (double)j * k);
    for (int w = 0; w < W; w++) {
      double t = 0;
      for (int j = -h; j <= h; j++) t += g[j + h] * line[wrap(w + j)];
      M(u, w) = t / (total * row);
    }
  }
  return M;
}

// ---------------------------------------------------------------- the energy and its descent

static struct {
  double dist = 5, parea = 0.2, nlarea = 1, corr = 1, spring = 0, tol = 0.5;
} w;
static const double K = 10;
static bool change(const char *what) {
  static const char *now_is = getenv("MODEL_CHANGE");
  return now_is && !strcmp(now_is, what);
}
static Map T, S2;            // the target's mean and variance, blurred
static vector<double> c;     // the surface's feature, blurred
static Faces now;
static long energies = 0, steps_all = 0;
static double part[5];

static double energy(const vector<V3> &q) {
  energies++;
  metric(q, now);
  double nl = 0, pa = 0, di = 0, sp = 0, co = 0;
  for (int i = 0; i < m; i++) {
    double a = scale2 * now.area[i], r = std::min(std::max(-400 / K, a), 400 / K), e = a - a0[i];
    nl += std::log(1 + std::exp(K * r)) / K - r, pa += e * e;
  }
  double s = std::sqrt(scale2);
  for (int v = 0; v < n; v++) {
    for (int i = at1[v]; i < at1[v + 1]; i++) {
      double d = 2 * R * std::asin(std::min(1.0, norm(q[v] - q[nb1[i]]) / (2 * R))), e = s * d - d0[i];
      di += e * e, sp += scale2 * d * d;
    }
    double sd = std::sqrt(sample(S2, q[v]));
    if (sd < 1.2e-7) sd = 4;
    double e = (c[v] - sample(T, q[v])) / sd;
    co += e * e;
  }
  part[0] = w.parea * pa, part[1] = w.nlarea * nl, part[2] = w.dist * di, part[3] = w.spring * sp, part[4] = w.corr * co;
  return part[0] + part[1] + part[2] + part[3] + part[4];
}

static void average(vector<V3> &g, int times) {
  static vector<V3> o;
  o.resize(n);
  for (int t = 0; t < times; t++) {
    for (int v = 0; v < n; v++) {
      V3 s = g[v];
      for (int i = at1[v]; i < at1[v + 1]; i++) {
        const V3 &b = g[nb1[i]];
        s[0] += b[0], s[1] += b[1], s[2] += b[2];
      }
      double k = 1.0 / (at1[v + 1] - at1[v] + 1);
      o[v] = {s[0] * k, s[1] * k, s[2] * k};
    }
    g.swap(o);
  }
}

static vector<V3> direction(int averages) {
  metric(p, now);
  vector<V3> g(n, V3{0, 0, 0}), nor;
  normals(p, nor);
  double s = std::sqrt(scale2), mean = 0;
  for (int v = 0; v < n; v++) {
    V3 d = {0, 0, 0};
    for (int i = at1[v]; i < at1[v + 1]; i++) {
      V3 o = p[nb1[i]] - p[v];
      double l = norm(o), way = 2 * R * std::asin(std::min(1.0, l / (2 * R)));
      mean += way;
      if (l > 0) d = d + ((way - d0[i] / s) / l) * o;
    }
    d = (1 / nbrs3) * d;
    g[v] = w.dist * (d - dot(d, nor[v]) * nor[v]);
  }
  mean /= nb1.size();
  for (int i = 0; i < m; i++) {
    double a = scale2 * now.area[i], r = std::min(std::max(-400 / K, a), 400 / K);
    double e = (w.nlarea / (1 + std::exp(K * r)) + w.parea) * (a - a0[i]);
    V3 ax = cross(now.ea[i], now.normal[i]), bx = cross(now.eb[i], now.normal[i]);
    g[f[i][0]] = g[f[i][0]] + e * (bx - ax), g[f[i][1]] = g[f[i][1]] - e * bx, g[f[i][2]] = g[f[i][2]] + e * ax;
  }
  double D = mean / 10;
  for (int v = 0; v < n; v++) {
    V3 e1, e2;
    plane(nor[v], e1, e2);
    double sd = std::sqrt(sample(S2, p[v]));
    if (sd < 1.2e-7) sd = 4;
    double a = (sample(T, p[v]) - c[v]) * w.corr / (change("square") ? sd * sd : sd);
    double du = (sample(T, p[v] + D * e1) - sample(T, p[v] - D * e1)) / (2 * D);
    double dv = (sample(T, p[v] + D * e2) - sample(T, p[v] - D * e2)) / (2 * D);
    g[v] = g[v] - a * (du * e1 + dv * e2);
  }
  average(g, averages);
  if (w.spring > 0)
    for (int v = 0; v < n; v++) {
      V3 o = {0, 0, 0};
      for (int i = at1[v]; i < at1[v + 1]; i++) o = o + (p[nb1[i]] - p[v]);
      g[v] = g[v] + (w.spring * std::sqrt(scale2) / (at1[v + 1] - at1[v])) * o;
    }
  return g;
}

static double line(double s0) {  // one step along the direction, the best of a few lengths
  extern vector<V3> grad;
  double longest = 0, mean = 0;
  for (auto &g : grad) longest = std::max(longest, norm(g)), mean += norm(g);
  if (longest < 1.2e-7) return 0;
  mean /= n;
  static vector<V3> q;
  q.resize(n);
  auto at = [&](double t) {
    for (int v = 0; v < n; v++) q[v] = onto(p[v] + t * grad[v]);
    return energy(q);
  };
  double low = 0.001 / mean, best = s0, t = 0;
  for (double x = low; x < 12.2 / mean; x *= 10) {
    double s = at(x);
    if (s <= best) best = s, t = x;
  }
  if (t == 0) t = low / 10, best = at(t);
  double x[5] = {t / 2, t, 1.5 * t, 0, 0}, s[5] = {at(t / 2), best, at(1.5 * t), s0, 0};
  int k = 4;
  double u1 = s[1] - s[0], u2 = s[2] - s[1], h = t / 2, a = (u2 - u1) / (2 * h * h), b = (s[2] - s[0]) / (4 * h) - a * t;
  if (std::isfinite(a) && a != 0) {
    double z = -b / a;  // the fit's rows are (t^2, 2 t, 1)
    if (z < 10 * t && z > t / 10) x[4] = z, s[4] = at(z), k = 5;
  }
  int i = (int)(std::min_element(s, s + k) - s);
  if (x[i] != 0)
    for (int v = 0; v < n; v++) p[v] = onto(p[v] + x[i] * grad[v]);
  return x[i];
}
vector<V3> grad;

static void integrate(int averages, int most) {
  double tau = w.tol * std::sqrt((averages + 1) / 1024.0), s = energy(p), first = s;
  int k = 0;
  if (getenv("MODEL_STEPS")) printf("    start: %.1f (parea %.1f nlarea %.1f dist %.1f spring %.1f corr %.1f)\n", s, part[0], part[1], part[2], part[3], part[4]);
  while (k < most) {
    grad = direction(averages);
    double t = line(s), then = energy(p), gain = 100 * (s - then) / then;
    s = then, k++;
    if (getenv("MODEL_STEPS")) printf("    step %d: %.1f (parea %.1f nlarea %.1f dist %.1f spring %.1f corr %.1f), t %g\n", k, s, part[0], part[1], part[2], part[3], part[4], t);
    if (gain < tau || t == 0) break;
  }
  steps_all += k;
  printf("  averages %5d: %2d steps, %.1f -> %.1f (parea %.1f nlarea %.1f dist %.1f spring %.1f corr %.1f), folded %d, energies %ld\n", averages, k, first,
         s, part[0], part[1], part[2], part[3], part[4], now.folded, energies);
  fflush(stdout);
}
static void epoch(int averages, int most = 25) {
  for (int a = averages;; a /= 4) {
    integrate(a, most);
    if (a == 0) break;
  }
}

// ---------------------------------------------------------------- the first rotation

static V3 turn(const V3 &q, double a, double b, double g) {
  double y1 = q[1] * std::cos(g) - q[2] * std::sin(g), z1 = q[1] * std::sin(g) + q[2] * std::cos(g);
  double x2 = q[0] * std::cos(b) - z1 * std::sin(b), z2 = q[0] * std::sin(b) + z1 * std::cos(b);
  return {x2 * std::cos(a) + y1 * std::sin(a), -x2 * std::sin(a) + y1 * std::cos(a), z2};
}
static double misfit(double a, double b, double g) {
  double s = 0;
  for (int v = 0; v < n; v++) {
    double u, r;
    place(turn(p[v], a, b, g), u, r);
    double sd = std::sqrt(sample(S2, u, r));
    s += std::fabs(c[v] - sample(T, u, r)) / (sd < 1.2e-7 ? 4 : sd);
  }
  return s;
}
static void search(double &a, double &b, double &g) {
  const int N = 8, G = 128;  // 64 degrees over the smallest power of two whose step is at most 0.5
  const double unit = 64 * PI / 180 / G;
  vector<double> known((size_t)(G + 1) * (G + 1) * (G + 1), -1.0);
  int best[3] = {G / 2, G / 2, G / 2}, stride = (G + N - 1) / N - 1, count = 0;
  double low = -1;
  auto value = [&](int i, int j, int k) -> double & { return known[((size_t)i * (G + 1) + j) * (G + 1) + k]; };
  while (true) {
    int from[3] = {best[0], best[1], best[2]};
    bool moved = false;
    for (int gi = 0; gi <= N; gi++)
      for (int bi = 0; bi <= N; bi++)
        for (int ai = 0; ai <= N; ai++) {
          int q[3] = {from[0] + stride * (ai - N / 2), from[1] + stride * (bi - N / 2), from[2] + stride * (gi - N / 2)};
          if (*std::min_element(q, q + 3) < 0 || *std::max_element(q, q + 3) > G) continue;
          double &e = value(q[0], q[1], q[2]);
          if (e >= 0) continue;
          e = misfit((q[0] - G / 2) * unit, (q[1] - G / 2) * unit, (q[2] - G / 2) * unit), count++;
          bool close = true;
          for (int k = 0; k < 3; k++) close &= std::abs(q[k] - best[k]) <= stride * N / 3;
          if (close ? (low < 0 || low >= e) : low > e) low = e, std::copy(q, q + 3, best), moved = true;
        }
    if (moved) continue;
    if (stride == 1) break;
    stride /= 2;
  }
  a = (best[0] - G / 2) * unit, b = (best[1] - G / 2) * unit, g = (best[2] - G / 2) * unit;
  printf("  first rotation (%.2f, %.2f, %.2f), misfit %.1f, %d tried\n", a * 180 / PI, b * 180 / PI, g * 180 / PI, low, count);
}

// ---------------------------------------------------------------- the last folds

static void smooth_folds() {
  double dt = 0.99;
  int best = m, best_at = 0;
  for (int t = 0; t < 1000; t++) {
    metric(p, now);
    if (now.folded == 0) {
      printf("  no fold after %d smoothings\n", t);
      return;
    }
    if (now.folded < best) best = now.folded, best_at = t;
    else if ((t - best_at) % 10 == 0) dt *= 0.95;
    vector<char> mark(n, 0);
    for (int i = 0; i < m; i++)
      if (now.area[i] < 0) for (int v : f[i]) mark[v] = 1;
    vector<V3> q = p;
    for (int v = 0; v < n; v++)
      if (mark[v]) {
        V3 o = {0, 0, 0};
        for (int i = at1[v]; i < at1[v + 1]; i++) o = o + p[nb1[i]];
        q[v] = onto(p[v] + dt * ((1.0 / (at1[v + 1] - at1[v])) * o - p[v]));
      }
    p = q;
  }
  printf("  %d folds left\n", now.folded);
}

int main(int argc, char **argv) {
  FILE *h = fopen(argv[1], "rb");
  int32_t two[2];
  if (!h || fread(two, 4, 2, h) != 2) return 1;
  n = two[0], m = two[1];
  p.resize(n), y.resize(n), f.resize(m), sulc.resize(n);
  size_t ok = fread(p.data(), 24, n, h) + fread(y.data(), 24, n, h) + fread(f.data(), 12, m, h) + fread(sulc.data(), 8, n, h);
  for (auto &A : atlas) ok += fread(A.v.data(), 8, U * W, h);
  fclose(h);
  if (ok != (size_t)3 * n + m + 9 * U * W) return 1;
  for (V3 &q : p) q = onto(q);
  rings();
  a0.resize(m), d0.resize(nb1.size());
  for (int i = 0; i < m; i++) a0[i] = norm(cross(y[f[i][1]] - y[f[i][0]], y[f[i][2]] - y[f[i][0]])) / 2;
  for (int v = 0; v < n; v++)
    for (int i = at1[v]; i < at1[v + 1]; i++) d0[i] = norm(y[nb1[i]] - y[v]);
  metric(p, now);
  double sum = 0;
  for (double a : now.area) sum += std::fabs(a);
  scale2 = sum / (4 * PI * R * R);
  if (change("ring")) nbrs3 = (double)nb1.size() / n;
  if (change("scale")) {
    scale2 = 0;
    for (double a : a0) scale2 += a / (4 * PI * R * R);
  }
  printf("  %d vertices, %.2f within three rings, area scale %.8f\n", n, nbrs3, scale2);
  const double widths[4] = {4, 2, 1, 0.5};
  for (int k = 1; k <= 2; k++) {
    if (k == 2 && change("first")) break;
    vector<double> C = k == 1 ? sulc : mean_curvature();
    normalize(C);
    if (k == 2) w.tol *= 2, w.corr /= 20, w.spring = 0.5;
    for (int i = 0; i < 4; i++) {
      printf(" feature %d, width %.1f\n", k, widths[i]);
      Map S = blur(to_map(C), widths[i]);
      T = blur(atlas[3 * k], widths[i]), S2 = blur(atlas[3 * k + 1], widths[i]);
      c.resize(n);
      for (int v = 0; v < n; v++) c[v] = sample(T, p[v]);
      normalize(c);
      T = to_map(c);
      for (int v = 0; v < n; v++) c[v] = sample(S, p[v]);
      normalize(c);
      if (k == 1 && i == 0) {
        double a, b, g;
        if (argc > 6 && !strcmp(argv[3], "given")) a = atof(argv[4]) * PI / 180, b = atof(argv[5]) * PI / 180, g = atof(argv[6]) * PI / 180;
        else search(a, b, g);
        printf("  misfit at the rotation used %.1f\n", misfit(a, b, g));
        for (V3 &q : p) q = turn(q, a, b, g);
        epoch(16384);
      }
      if (k == 2 || !(change("short") || change("first"))) epoch(1024);
    }
  }
  metric(p, now);
  if (now.folded) {
    printf(" %d folds\n", now.folded);
    w.tol /= 10, w.nlarea *= 100, w.parea /= 100, w.spring /= 100, w.corr /= 100, w.dist /= 100;
    epoch(64);
  }
  smooth_folds();
  printf(" %ld steps, %ld energies\n", steps_all, energies);
  h = fopen(argv[2], "wb");
  fwrite(p.data(), 24, n, h);
  return fclose(h);
}
