// SPDX-License-Identifier: Apache-2.0
// `mri_fill -topofix`, written from the text of specs/mri_fill.md §6 and specs/mri_pretess.md §3 (closed to the clean room: README.md).
//   topofix <width> <height> <depth> <fill, raw bytes> <intensities, raw floats> <left value> <right value> <output, raw bytes>
// The lines of standard error go to standard error; the default mode's corrections are not made (FreeSurfer's answer).
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>
using std::vector;
struct P { int x, y, z; };
static P operator+(P a, P b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
static int W, H, D;
static vector<float> norm;
static vector<uint8_t> read(const char *f, size_t n) { vector<uint8_t> v(n); FILE *p = fopen(f, "rb"); if (!p || fread(v.data(), 1, n, p) != n) exit(3); fclose(p); return v; }

struct Volume {
  vector<uint8_t> v;
  int value = 0, other = 0, flag = 0;
  static size_t at(P p) { return ((size_t)p.z * H + p.y) * W + p.x; }
  bool is(P p) const { return v[at(p)] == value; }
  float t(P p) const { return norm[at(p)]; }
  void set(P p) { v[at(p)] = value; }
  template <class Try> int walk(P d, const char *tag, int &total, Try one) {  // one direction: passes until one finds nothing
    int found = 1, mine = 0, pass = 0, pbm = 0;
    while (found) {
      found = 0; pass++;
      for (int z = d.z < 0; z < D - (d.z > 0); z++) for (int y = d.y < 0; y < H - (d.y > 0); y++) for (int x = d.x < 0; x < W - (d.x > 0); x++) found += one(P{x, y, z}, pbm);
      mine += found; total += found; flag |= pbm;
      fprintf(stderr, "\npass %3d (%s): %3d found - %3d modified     |    TOTAL: %3d  (PBM=%d)", pass, tag, found, mine, total, pbm);
    }
    return mine;
  }
  int edges() {
    static int calls = 0; fprintf(stderr, "\nIteration Number : %d", ++calls);
    struct { const char *tag; P d, a, b; } w[6] = {{"xy+", {1, 1, 0}, {0, 1, 0}, {1, 0, 0}}, {"xy-", {-1, 1, 0}, {0, 1, 0}, {-1, 0, 0}}, {"yz+", {0, 1, 1}, {0, 1, 0}, {0, 0, 1}},
                                                   {"yz-", {0, 1, -1}, {0, 1, 0}, {0, 0, -1}}, {"xz+", {1, 0, 1}, {1, 0, 0}, {0, 0, 1}}, {"xz-", {-1, 0, 1}, {-1, 0, 0}, {0, 0, 1}}};
    int total = 0;
    for (auto &e : w) walk(e.d, e.tag, total, [&](P p, int &) { P a = p + e.a, b = p + e.b; if (!is(p) || !is(p + e.d) || is(a) || is(b)) return 0; set(t(a) > t(b) ? a : b); return 1; });
    return total;
  }
  int corners() {
    static int calls = 0; fprintf(stderr, "\nIteration Number : %d", ++calls);
    int total = 0;
    for (auto s : {P{1, 1, 1}, P{1, 1, -1}, P{1, -1, -1}, P{1, -1, 1}})
      walk(s, "+++", total, [&](P p, int &pbm) {
        P X = p + P{1, 0, 0}, Y = p + P{0, s.y, 0}, Z = p + P{0, 0, s.z}, XY = X + P{0, s.y, 0}, XZ = X + P{0, 0, s.z}, YZ = Y + P{0, 0, s.z};
        if (!is(p) || !is(XY + P{0, 0, s.z}) || (is(X) && (is(XY) || is(XZ))) || (is(Y) && (is(YZ) || is(XY))) || (is(Z) && (is(XZ) || is(YZ)))) return 0;
        P way[6][2] = {{X, XY}, {X, XZ}, {Y, YZ}, {Y, XY}, {Z, XZ}, {Z, YZ}};
        bool off[6]; int left = 0;
        for (int k = 0; k < 6; k++) { off[k] = v[at(way[k][0])] == other || v[at(way[k][1])] == other; left += !off[k]; }
        pbm = !left;
        int best = -1; float most = 0;
        for (int k = 0; k < 6; k++) { if (left && off[k]) continue; float sum = t(way[k][0]) + t(way[k][1]); if (best < 0 || sum > most) best = k, most = sum; }
        int n = 0; for (P q : way[best]) if (!is(q)) set(q), n++;
        return n; });
    return total;
  }
  int background() {
    static int calls = 0; fprintf(stderr, "\nIteration Number : %d", ++calls);
    int total = 0;
    struct { const char *tag; P s; } w[4] = {{"++", {1, 1, 1}}, {"+-", {1, 1, -1}}, {"--", {1, -1, -1}}, {"-+", {1, -1, 1}}};
    for (auto &e : w) walk(e.s, e.tag, total, [&](P p, int &) {
        P s = e.s, X = p + P{1, 0, 0}, Y = p + P{0, s.y, 0}, XY = X + P{0, s.y, 0}, XZ = X + P{0, 0, s.z}, YZ = Y + P{0, 0, s.z}, C = XY + P{0, 0, s.z};
        if (is(p) || is(C) || !is(X) || !is(XY) || !is(Y) || !is(YZ) || !is(XZ)) return 0;
        set(t(p) > t(C) ? p : C); return 1; });
    return total;
  }
  int side(const char *lower, const char *upper, const char *blanks, int &total) {
    int pbm[3] = {0, 0, 0};
    fprintf(stderr, "correcting the topological correctness of the %s hemisphere\n", lower);
    for (int n = 0; n < 100; n++) {
      int set = 0;
      flag = 0; set += edges(); pbm[0] += flag;
      flag = 0; set += corners(); pbm[1] += flag;
      flag = 0; set += background(); pbm[2] += flag;
      if (!set) break;
      total += set;
    }
    volatile int count = 0; for (uint8_t b : v) count = count + (b == value);
    fprintf(stderr, "\n%s hemisphere: total Number of Modified Voxels = %d (out of %d: %f)\n", upper, total, count, 100.0 * total / count);
    fprintf(stderr, "%spbm: edges = %d - corner = %d - background = %d\n", blanks, pbm[0], pbm[1], pbm[2]);
    return pbm[0] + pbm[1] + pbm[2];
  }
  void correct(int left, int right) {
    int total = 0;
    value = right; other = left; int r = side("right", "Right", "                  ", total);
    fprintf(stderr, "\n");
    value = left; other = right; int l = side("left", "Left", "                 ", total);
    fprintf(stderr, "removing connected components...\n");
    // the pieces of 0, joined at faces, numbered by their first voxel (slices outermost, then rows, then columns)
    vector<int> piece(v.size(), -1); vector<vector<P>> all;
    for (int z = 0; z < D; z++) for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
      if (v[at({x, y, z})] || piece[at({x, y, z})] >= 0) continue;
      int k = all.size(); all.push_back({{x, y, z}}); piece[at({x, y, z})] = k;
      for (size_t i = 0; i < all[k].size(); i++) for (P d : {P{1, 0, 0}, P{-1, 0, 0}, P{0, 1, 0}, P{0, -1, 0}, P{0, 0, 1}, P{0, 0, -1}}) {
        P q = all[k][i] + d;
        if (q.x < 0 || q.y < 0 || q.z < 0 || q.x >= W || q.y >= H || q.z >= D || v[at(q)] || piece[at(q)] >= 0) continue;
        piece[at(q)] = k; all[k].push_back(q);
      }
    }
    size_t largest = 0; for (size_t k = 0; k < all.size(); k++) if (all[k].size() > all[largest].size()) largest = k;
    int told = 0;
    for (size_t k = 0; k < all.size(); k++) {
      if (k == largest) continue;
      bool l1 = false, r1 = false; double c[3] = {0, 0, 0};
      for (P p : all[k]) {
        c[0] += p.x; c[1] += p.y; c[2] += p.z;
        for (P d : {P{1, 0, 0}, P{-1, 0, 0}, P{0, 1, 0}, P{0, -1, 0}, P{0, 0, 1}, P{0, 0, -1}}) {
          P q = p + d; if (q.x < 0 || q.y < 0 || q.z < 0 || q.x >= W || q.y >= H || q.z >= D) continue;
          l1 |= v[at(q)] == left; r1 |= v[at(q)] == right;
        }
      }
      size_t n = all[k].size(); told++;
      fprintf(stderr, "   %s component %zu, located in (%3.1f,%3.1f,%3.1f) with %zu voxels\n", l1 && r1 && left != right ? "keeping" : "removing", k, c[0] / n, c[1] / n, c[2] / n, n);
    }
    fprintf(stderr, "%d connected components were removed\n\nTopological correction completed with %d problems (r = %d  l = %d)\n\n", told, l + r, r, l);
  }
};

int main(int argc, char **argv) {
  if (argc != 9) return 2;
  W = atoi(argv[1]); H = atoi(argv[2]); D = atoi(argv[3]);
  size_t n = (size_t)W * H * D;
  auto fill = read(argv[4], n), f = read(argv[5], 4 * n);
  norm.assign((float *)f.data(), (float *)f.data() + n);
  int left = atoi(argv[6]), right = atoi(argv[7]);
  Volume R, L; R.v.assign(n, 0); L.v.assign(n, 0);
  for (size_t i = 0; i < n; i++) { if (fill[i] == right) R.v[i] = right; if (fill[i] == left) L.v[i] = left; }
  R.correct(left, right); L.correct(left, right);
  for (size_t i = 0; i < n; i++) if (R.v[i] == right) L.v[i] = right;
  FILE *o = fopen(argv[8], "wb"); fwrite(L.v.data(), 1, n, o); fclose(o);
}
