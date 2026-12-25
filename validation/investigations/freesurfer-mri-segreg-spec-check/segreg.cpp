// SPDX-License-Identifier: Apache-2.0
// specs/mri_segreg.md §2 to §7 for bbregister's two calls, in plain loops, one thread: the points, the volume at a point, the cost, the
// relative cost, the search on a grid, the minimiser's calls, the result. FreeSurfer's library is called by name only to read files, for
// the matrices' inverse and product and for its Powell minimiser (their texts are elsewhere and have their own checks).
// CLOSED to the clean room (README.md).
//   segreg <subject folder> <volume.mgh> <reg.dat> <every n-th: brute> <every n-th> <tol> <tol1d> <nmax> <dof> <cortex: f<part> or a<mm>> <white mm> <brute min> <max> <step> <slope> <t2 or t1>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

#include "mri.h"
#include "mrisurf.h"
#include "label.h"
#include "numerics.h"
#include "matrix.h"
const char *Progname = "segreg";
#undef X
typedef double f64;
typedef float f32;
struct Side { int n; std::vector<f32> wm, gm; std::vector<char> in; };
static Side side[2];
static int W, H, D, dof, every;
static std::vector<f32> vol;
static MATRIX *T_inv, *R_0;
static f64 slope; static bool t2;

static int away(f64 a) { return (int)(a < 0 ? a - 0.5 : a + 0.5); }
// the volume at a point of a surface (§4): 0 where the nearest voxel is outside
static f32 at(const f32 m[3][4], const f32 *p) {
  f32 q[3]; for (int i = 0; i < 3; i++) { f32 s = m[i][0] * p[0]; s = s + m[i][1] * p[1]; s = s + m[i][2] * p[2]; q[i] = s + m[i][3]; }
  const int e[3] = {W, H, D}; for (int i = 0; i < 3; i++) { int k = away(q[i]); if (k < 0 || k >= e[i]) return 0; }
  for (int i = 0; i < 3; i++) { f64 r = std::rint((f64)q[i]); if (r < 0 || r >= e[i]) return 0; }
  f64 c[3], u[3]; int lo[3], hi[3];
  for (int i = 0; i < 3; i++) { c[i] = q[i]; if (c[i] >= e[i]) c[i] = e[i] - 1.0; if (c[i] < 0) c[i] = 0; lo[i] = (int)c[i]; hi[i] = lo[i] + 1 < e[i] ? lo[i] + 1 : e[i] - 1; u[i] = c[i] - lo[i]; }
  auto v = [&](int x, int y, int z) { return (f64)vol[((size_t)z * H + y) * W + x]; };
  const f64 x = u[0], y = u[1], z = u[2], x1 = 1.0 - x, y1 = 1.0 - y, z1 = 1.0 - z;
  return (f32)(x1 * y1 * z1 * v(lo[0], lo[1], lo[2]) + x1 * y1 * z * v(lo[0], lo[1], hi[2]) + x1 * y * z1 * v(lo[0], hi[1], lo[2]) + x1 * y * z * v(lo[0], hi[1], hi[2]) +
               x * y1 * z1 * v(hi[0], lo[1], lo[2]) + x * y1 * z * v(hi[0], lo[1], hi[2]) + x * y * z1 * v(hi[0], hi[1], lo[2]) + x * y * z * v(hi[0], hi[1], hi[2]));
}
struct Costs { int n; f64 wm, wm_sd, gm, gm_sd, d, d_sd, cost; };
static f64 spread(f64 s, f64 s2, int n) { const f64 m = s / n; return sqrt((s2 - 2 * m * s + n * m * m) / (n - 1)); }
static MATRIX *moved(MATRIX *base, const f64 *p, int groups) {  // R = H S T Rot R0
  MATRIX *I[4]; for (int k = 0; k < 4; k++) I[k] = MatrixIdentity(4, NULL);
  if (groups > 0) for (int i = 0; i < 3; i++) *MATRIX_RELT(I[1], i + 1, 4) = p[i];
  if (groups > 3) { f64 a[3] = {p[3] * (M_PI / 180), p[4] * (M_PI / 180), p[5] * (M_PI / 180)}; I[0] = MRIangles2RotMat(a); }
  if (groups > 6) for (int i = 0; i < 3; i++) *MATRIX_RELT(I[2], i + 1, i + 1) = p[6 + i];
  if (groups > 9) { *MATRIX_RELT(I[3], 1, 2) = p[9]; *MATRIX_RELT(I[3], 1, 3) = p[10]; *MATRIX_RELT(I[3], 2, 3) = p[11]; }
  MATRIX *r = MatrixCopy(base, NULL); for (int k = 0; k < 4; k++) r = MatrixMultiply(I[k], r, NULL); return r;
}
static Costs costs(MATRIX *base, const f64 *p, int groups, MATRIX **out = nullptr) {
  MATRIX *r = moved(base, p, groups), *v = MatrixMultiply(T_inv, r, NULL); if (out) *out = r;
  f32 m[3][4]; for (int i = 0; i < 3; i++) for (int j = 0; j < 4; j++) m[i][j] = *MATRIX_RELT(v, i + 1, j + 1);
  f64 w = 0, w2 = 0, g = 0, g2 = 0, s = 0, s2 = 0, c = 0; int n = 0;
  for (Side &h : side) for (int k = 0; k < h.n; k += every) {
    if (!h.in[k]) continue;
    const f64 a = at(m, &h.wm[3 * k]); if (a == 0) continue; const f64 b = at(m, &h.gm[3 * k]); if (b == 0) continue;
    n++; w += a; w2 += a * a; g += b; g2 += b * b; const f64 d = 100 * (b - a) / ((b + a) / 2.0 + 0.0), x = slope * (d - 0.0); s += d; s2 += d * d; c += 1 + tanh(t2 ? -x : x);
  }
  return {n, w / n, spread(w, w2, n), g / n, spread(g, g2, n), s / n, spread(s, s2, n), n ? c / n : 10.0};
}
static f64 relative(MATRIX *base) {
  f64 p[6] = {0}; printf("Computing relative cost\n"); const f64 c0 = costs(base, p, 6).cost; f64 sum = 0; int n = 0;
  for (f64 x = -25; x <= 25; x += 50) for (f64 y = -25; y <= 25; y += 50) for (f64 z = -25; z <= 25; z += 50) { p[3] = x; p[4] = y; p[5] = z; const f64 c = costs(base, p, 6).cost; sum += c; printf("%2d  %5.1f %5.1f %5.1f   %8.6f\n", n++, x, y, z, c); }
  printf("REL: %2d  %8.6f %11.6f  %8.6f rel = %g \n", n, c0, sum, sum / n, c0 / (sum / n)); return c0 / (sum / n);
}
static void told(const char *when, const Costs &c, f64 rel) {
  printf("%s costs ----------------\nNumber of surface hits %d\nWM  Intensity %10.4lf +/- %8.4lf\nCtx Intensity %10.4lf +/- %8.4lf\nPct Contrast  %10.4lf +/- %8.4lf\nCost %8.4lf\nRelCost %8.4lf\n", when, c.n, c.wm, c.wm_sd, c.gm, c.gm_sd, c.d, c.d_sd, c.cost, rel);
}
static int calls = 0; static f64 best = -1;
static float one(float *q) {
  f64 p[12]; for (int i = 0; i < dof; i++) p[i] = q[i + 1]; const f64 c = costs(R_0, p, dof).cost; if (best == -1) best = c;
  if (best > c) { best = c; printf("%4d %6.3lf %6.3lf %6.3lf %6.3lf %6.3lf %6.3lf ", calls, p[0], p[1], p[2], p[3], p[4], p[5]); if (dof > 6) printf("sc: %4.3lf %4.3lf %4.3lf ", p[6], p[7], p[8]); if (dof > 9) printf("sh: %6.3lf %6.3lf %6.3lf ", p[9], p[10], p[11]); printf("  %12.10lf\n", c); }
  calls++; return (float)c;
}
int main(int argc, char **argv) {
  if (argc != 17) return 2;
  const std::string s = argv[1]; MRI *v = MRIread(argv[2]); W = v->width; H = v->height; D = v->depth;
  for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) vol.push_back(MRIgetVoxVal(v, x, y, z, 0));
  { MATRIX *t = MRIxfmCRS2XYZtkreg(v); T_inv = MatrixInverse(t, NULL); }
  { FILE *f = fopen(argv[3], "r"); char line[4096]; R_0 = MatrixAlloc(4, 4, MATRIX_REAL); for (int i = 0; i < 4; i++) if (!fgets(line, sizeof line, f)) return 3; for (int i = 1; i <= 4; i++) for (int j = 1; j <= 4; j++) { f32 x; if (fscanf(f, "%f", &x) != 1) return 3; *MATRIX_RELT(R_0, i, j) = x; } }
  const int brute = atoi(argv[4]), full = atoi(argv[5]); const f64 tol = atof(argv[6]), tol1 = atof(argv[7]); const int nmax = atoi(argv[8]); dof = atoi(argv[9]);
  const bool part = argv[10][0] == 'f'; const f64 out = atof(argv[10] + 1), in = atof(argv[11]), lo = atof(argv[12]), hi = atof(argv[13]), step = atof(argv[14]); slope = atof(argv[15]); t2 = std::string(argv[16]) == "t2";
  for (int k = 0; k < 2; k++) {
    const std::string h = k ? "rh" : "lh"; MRIS *m = MRISread((s + "/surf/" + h + ".white").c_str()); Side &o = side[k]; o.n = m->nvertices; std::vector<f32> thick(o.n, 0);
    if (part) { if (MRISreadCurvatureFile(m, (s + "/surf/" + h + ".thickness").c_str())) return 3; for (int i = 0; i < o.n; i++) thick[i] = m->vertices[i].curv; }
    for (int i = 0; i < o.n; i++) {
      const VERTEX &a = m->vertices[i]; const f32 n[3] = {a.nx, a.ny, a.nz}, p[3] = {a.x, a.y, a.z}, dw = (f32)-in, dg = part ? (f32)((f32)out * thick[i]) : (f32)out;
      for (int j = 0; j < 3; j++) o.wm.push_back(p[j] + dw * n[j]); for (int j = 0; j < 3; j++) o.gm.push_back(p[j] + dg * n[j]);
    }
    o.in.assign(o.n, 0); FILE *f = fopen((s + "/label/" + h + ".cortex.label").c_str(), "r"); char line[4096]; int many = 0; if (!f || !fgets(line, sizeof line, f) || !fgets(line, sizeof line, f)) return 3; many = atoi(line);
    for (int i = 0; i < many; i++) { if (!fgets(line, sizeof line, f)) return 3; o.in[atoi(line)] = 1; }
  }
  every = full; f64 p[12] = {0, 0, 0, 0, 0, 0, 1, 1, 1, 0, 0, 0}; const f64 rel = relative(R_0); told("Initial", costs(R_0, p, dof), rel);
  every = brute; f64 low = 10e10, least[6] = {0}; int nth = 0; printf("Brute force preopt %g %g %g, n = %d\n", lo, hi, step, (int)pow((hi - lo) / step + 1.0, 6.0));
  for (f64 a = lo; a <= hi; a += step) for (f64 b = lo; b <= hi; b += step) for (f64 c = lo; c <= hi; c += step) for (f64 d = lo; d <= hi; d += step) for (f64 e = lo; e <= hi; e += step) for (f64 f = lo; f <= hi; f += step) {
    const f64 q[6] = {a, b, c, d, e, f}; for (int i = 0; i < 6; i++) p[i] = q[i]; const f64 x = costs(R_0, p, dof).cost; const bool lower = x < low;
    if (lower) { low = x; for (int i = 0; i < 6; i++) least[i] = q[i]; }
    if (lower || nth % 1000 == 0) printf("%6d %8.4lf %8.4lf %8.4lf %8.4lf %8.4lf %8.4lf    %8.4lf %8.4lf\n", nth, a, b, c, d, e, f, x, low);
    nth++;
  }
  for (int i = 0; i < 6; i++) p[i] = least[i]; printf("Min cost was %lf\nNumber of iterations %5d\nParameters at best (transmm, rotdeg)\n%7.3lf %7.3lf %7.3lf %6.3lf %6.3lf %6.3lf \n", low, nth, p[0], p[1], p[2], p[3], p[4], p[5]);
  every = full; printf("Init Powel Params dof = %d\n", dof); std::vector<float> q(dof + 1); std::vector<std::vector<float>> xi(dof + 1, std::vector<float>(dof + 1, 0)); std::vector<float *> rows(dof + 1);
  for (int i = 1; i <= dof; i++) { q[i] = p[i - 1]; xi[i][i] = 1; rows[i] = xi[i].data(); printf("%d %g\n", i - 1, p[i - 1]); }
  int niters; float fret; OpenPowell2(q.data(), rows.data(), dof, tol, tol1, nmax, &niters, &fret, one); printf("Powell done niters = %d\n", niters);
  for (int i = 0; i < dof; i++) p[i] = q[i + 1]; MATRIX *R; costs(R_0, p, dof, &R); relative(R); const Costs e = costs(R_0, p, dof, &R);
  printf("Number of iterations %5d\nMin cost was %lf\nNumber of FunctionCalls %5d\nParameters at optimum (transmm) %8.5lf %8.5lf %8.5lf\nParameters at optimum (rotdeg) %8.5lf %8.5lf %8.5lf \n", niters, e.cost, calls, p[0], p[1], p[2], p[3], p[4], p[5]);
  if (dof > 6) printf("Parameters at optimum (scale) %8.5lf %8.5lf %8.5lf\n", p[6], p[7], p[8]);
  if (dof > 9) printf("Parameters at optimum (shear) %8.5lf %8.5lf %8.5lf\n", p[9], p[10], p[11]);
  told("Final", e, rel); printf("Reg at min cost was \n"); MatrixPrint(stdout, R); return 0;
}
