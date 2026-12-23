// SPDX-License-Identifier: Apache-2.0
// A black-box probe of FreeSurfer 8.2.0's volume filters (specs/freesurfer-filter.md: what mri_segment,
// mri_normalize and mri_fill use): the Gaussian kernel and the convolutions, the white-matter border
// classification, the non-parametric classification, the connected segments, the planes of least variance and
// the thin strands; the distance maps, the Gaussian smoothing, the Sobel derivatives, the Voronoi diagram, the
// soap bubble, the intensity normalisation; the connected components; the volume clusters, islands and holes. Linked against the unit oracle's
// libutils.a (GCC 8.4.0, FreeSurfer's flags). It holds only calls of FreeSurfer's functions by name and the
// reading and printing of their arguments, results and the structures' fields: no FreeSurfer code.
//
// The volumes, destinations, results, the batch and the child processes are the fs.volume probe's: its source
// is included whole (its own commands work here too), so both probes read and print alike. The commands and the
// encodings added are in README.md beside this file; a candidate program takes the same ones.
//
//   fs_filter_probe batch <file>   one call per line of <file>, as fs_volume_probe
#define FS_PROBE_MORE
#include "../freesurfer-volume-probe/fs_volume_probe.cpp"

#include "connectcomp.h"
#include "fastmarching.h"
#include "label.h"
#include "mrinorm.h"
#include "mrisegment.h"
#include "volcluster.h"

// ---- encodings (README.md, "Encodings") ------------------------------------------------------

// B, a volume: a W; or `b S W`, the W whose buffer's bytes are then the string S from the start (the rest of a
// longer buffer as the W's fill left it)
static MRI *getb()
{
  if (!take("b")) return getw();
  std::string s = getx();
  MRI *m = getw();
  if (!has_voxels(m) || s.size() > (size_t)m->bytes_total) bad("b: the string and the volume's voxels");
  memcpy(m->chunk, s.data(), s.size());
  return m;
}
static MRI *getbn() { return take("null") ? NULL : getb(); }
// D as the volume probe's, its volumes B
static MRI *getbd(MRI *a, MRI *b = NULL)
{
  if (take("new")) return NULL;
  if (take("self")) return a;
  if (take("other")) return b;
  return getb();
}
// K, weights: n, then n floats
static std::vector<float> getk()
{
  int n = geti();
  if (n < 0 || n > 100000) bad("0 to 100000 weights");
  std::vector<float> k;
  for (int i = 0; i < n; i++) k.push_back(getf());
  return k;
}
// KV, a kernel volume: `g sigma max_len` (MRIgaussian1d) or a B
static MRI *getkv()
{
  if (!take("g")) return getb();
  float s = getf();
  int n = geti();
  return MRIgaussian1d(s, n);
}
// a segmentation: its count, its table's length, then each slot of the table's first max(count, `n`) (within the
// table): area, voxels, label, found, centroid, bounds, ignore flag, then the voxels' coordinates (each segment's
// as one string of 16-bit little-endian numbers x y z)
static void putseg(const MRI_SEGMENTATION *g, int n = 0)
{
  if (!g) {
    out("null");
    return;
  }
  puti(g->nsegments);
  puti(g->max_segments);
  for (int s = 0; s < std::max(g->nsegments, n) && s < g->max_segments; s++) {
    const MRI_SEGMENT *q = &g->segments[s];
    putf(q->area);
    puti(q->nvoxels);
    puti(q->label);
    puti(q->found);
    putf(q->cx);
    putf(q->cy);
    putf(q->cz);
    for (int v : {(int)q->x0, (int)q->x1, (int)q->y0, (int)q->y1, (int)q->z0, (int)q->z1, (int)q->ignore}) puti(v);
    out(hexbytes((const char *)q->voxels, q->nvoxels > 0 ? sizeof(MSV) * (size_t)q->nvoxels : 0));
  }
}

// ---- mri_segment's: kernels, borders, classes, segments, planes ------------------------------------

static bool conv_call(const std::string &c)
{
  if (c == "g1d") {
    float s = getf();
    putv(MRIgaussian1d(s, geti()));
  }
  else if (c == "cv1" || c == "cvb" || c == "cvs" || c == "cvi") {
    MRI *a = getb(), *d = getbd(a);
    std::vector<float> k = getk();
    int axis = geti(), sf = geti(), df = geti(), n = (int)k.size();
    if (k.empty()) k.push_back(0);
    MRI *r = c == "cv1"   ? MRIconvolve1d(a, d, k.data(), n, axis, sf, df)
             : c == "cvb" ? MRIconvolve1dByte(a, d, k.data(), n, axis, sf, df)
             : c == "cvs" ? MRIconvolve1dShort(a, d, k.data(), n, axis, sf, df)
                          : MRIconvolve1dInt(a, d, k.data(), n, axis, sf, df);
    putres(r, a, NULL, d);
  }
  else if (c == "cvg") {
    MRI *a = getb(), *d = getbd(a), *k = getkv();
    putres(MRIconvolveGaussian(a, d, k), a, NULL, d);
  }
  else
    return false;
  return true;
}

static bool border_call(const std::string &c)
{
  if (c == "mbv") {
    MRI *a = getb(), *d = getbd(a);
    putres(MRImarkBorderVoxels(a, d), a, NULL, d);
  }
  else if (c == "bcv") {
    MRI *a = getb(), *l = getb();
    int w = geti(), x = geti(), y = geti(), z = geti();
    float pw = UNSET, pg = UNSET;
    puti(MRIborderClassifyVoxel(a, l, w, x, y, z, &pw, &pg));
    putf(pw);
    putf(pg);
  }
  else if (c == "rcl") {
    MRI *a = getb(), *l = getb(), *d = getbd(a, l);
    float lo = getf(), hi = getf();
    int w = geti();
    puti(MRIreclassify(a, l, d, lo, hi, w));
    putv(d);
    if (d != l) putv(l);
  }
  else if (c == "ccs") {
    MRI *a = getb(), *l = getb();
    float lo = getf(), hi = getf(), v[4] = {UNSET, UNSET, UNSET, UNSET};
    puti(MRIcomputeClassStatistics(a, l, lo, hi, &v[0], &v[1], &v[2], &v[3]));
    for (float x : v) putf(x);
  }
  else if (c == "css") {
    MRI *a = getb(), *l = getb();
    float v[4] = {UNSET, UNSET, UNSET, UNSET};
    puti(MRIcomputeClassStatisticsSeg(a, l, &v[0], &v[1], &v[2], &v[3]));
    for (float x : v) putf(x);
  }
  else if (c == "rwc") {
    MRI *a = getb(), *s = getb();
    int n = geti();
    MRI *d = getbd(s, a);
    putres(MRIreclassifyWMCtxNonPar(a, s, n, d), s, a, d);
  }
  else if (c == "amb") {
    MRI *a = getb(), *s = getb(), *t = take("same") ? s : getb();
    double qw = getd(), qc = getd();
    int nw = geti(), nc = geti();
    remove("wm.pdf.dat");
    remove("ctx.pdf.dat");
    putv(MRIclassifyAmbiguousNonPar(a, s, t, qw, qc, nw, nc));
    for (const char *f : {"wm.pdf.dat", "ctx.pdf.dat"}) {
      std::string b = slurp(f);
      out(hexbytes(b.data(), b.size()));
      remove(f);
    }
  }
  else
    return false;
  return true;
}

// sgm B lo hi op...: MRIsegment(B, lo, hi), then the operations in turn; mxs the same with MRImaxsegment
static bool segment_call(const std::string &c)
{
  if (c != "sgm" && c != "mxs") return false;
  MRI *a = getb();
  float lo = getf(), hi = getf();
  MRI_SEGMENTATION *g = c == "sgm" ? MRIsegment(a, lo, hi) : MRImaxsegment(a, lo, hi);
  while (P < T.size()) {
    std::string op = tok();
    if (op == "dil")
      puti(MRIsegmentDilate(g, take("self") ? a : getb()));
    else if (op == "dth") {
      MRI *b = take("self") ? a : getb(), *t = take("self") ? a : getb();
      int l = geti(), h = geti();
      puti(MRIsegmentDilateThreshold(g, b, t, l, h));
    }
    else if (op == "rms")
      puti(MRIremoveSmallSegments(g, geti()));
    else if (op == "ers") {
      MRI *b = take("self") ? a : getb();
      puti(MRIeraseSmallSegments(g, b, geti()));
      putv(b);
    }
    else if (op == "img") {
      int s = geti();
      MRI *d = getbd(a);
      putres(MRIsegmentToImage(a, d, g, s), a, NULL, d);
    }
    else if (op == "fil") {
      int s = geti();
      MRI *d = getbd(a);
      putres(MRIsegmentFill(g, s, d, getf()), a, NULL, d);
    }
    else if (op == "val") {
      int s = geti();
      float v = getf();
      puti(MRIsetSegmentValue(a, g, s, v));
      putv(a);
    }
    else if (op == "max")
      puti(MRIsegmentMax(g));
    else if (op == "mxn")
      puti(MRIfindMaxSegmentNumber(g));
    else if (op == "ign") {
      int s = geti();
      if (s < 0 || s >= g->max_segments)
        out("noslot");  // the table is shorter: nothing is set
      else
        g->segments[s].ignore = 1;
    }
    else if (op == "clr")
      puti(MRIsegmentClearIgnoreFlags(g));
    else if (op == "cmp")
      puti(MRIcompactSegments(g));
    else if (op == "put")
      putseg(g);
    else
      bad("an unknown operation on segments");
  }
  putseg(g);
  return true;
}

static bool polv_call(const std::string &c)
{
  if (c == "plv") {
    MRI *a = getb();
    int w = geti(), n = geti();
    for (int i = 0; i < n; i++) {
      int x = geti(), y = geti(), z = geti();
      puti(MRIcentralPlaneOfLeastVarianceNormalVoxel(a, w, x, y, z));
    }
  }
  else if (c == "pmd") {
    MRI *a = getb();
    int w = geti(), n = geti();
    for (int i = 0; i < n; i++) {
      int k = geti();
      float x = getf(), y = getf(), z = getf();
      putf(MRIcpolvMedianAtVoxel(a, k, x, y, z, w));
    }
  }
  else if (c == "pcv") {
    MRI *a = getb(), *l = getb();
    int w = geti();
    float len = getf(), hi = getf(), lo = getf();
    for (int n = geti(); n > 0; n--) {
      int x = geti(), y = geti(), z = geti();
      puti(MRIcpolvMedianCurveVoxel(a, l, x, y, z, w, len, hi, lo));
    }
  }
  else if (c == "pcs") {
    MRI *a = getb(), *l = getb();
    int w = geti();
    float len = getf(), hi = getf(), lo = getf();
    putres(MRIcpolvMedianCurveSegment(a, l, NULL, w, len, hi, lo), a, l, NULL);
  }
  else if (c == "isg") {
    MRI *a = getb(), *l = getbn();
    float lo = getf(), wh = getf(), gh = getf();
    putres(MRIintensitySegmentation(a, NULL, l, lo, wh, gh), a, NULL, l);
  }
  else if (c == "msk") {
    MRI *a = getb(), *m = getb(), *d = getbd(a, m);
    putres(MRImaskLabels(a, m, d), a, m, d);
  }
  else if (c == "ris") {
    MRI *a = getb();
    int w = geti(), t = geti();
    putres(MRIremoveIslands(a, NULL, w, t), a, NULL, NULL);
  }
  else if (c == "pmw") {
    MRI *a = getb();
    int w = geti();
    for (int n = geti(); n > 0; n--) {
      int x = geti(), y = geti(), z = geti();
      puti(MRIcpolvMaxWhiteAtVoxel(a, x, y, z, w));
    }
  }
  else if (c == "paq") {
    MRI *a = getb();
    int w = geti();
    for (int n = geti(); n > 0; n--) {
      int x = geti(), y = geti(), z = geti(), k = geti();
      puti(MRIcpolvAllQuadrantsFilled(a, x, y, z, k, w));
    }
  }
  else if (c == "thk") {
    MRI *t = getb(), *a = getb();
    int th = geti(), ns = geti();
    float wh = getf();
    putres(MRIthickenThinWMStrands(t, a, a, th, ns, wh), a, t, NULL);
  }
  else
    return false;
  return true;
}

// ---- mri_normalize's: distances, smoothing, derivatives, diagrams, normalisation -----------------------

static bool map_call(const std::string &c)
{
  if (c == "dtr" || c == "edm") {
    MRI *a = getb(), *d = getbd(a);
    int label = geti();
    float mx = getf();
    int mode = geti();
    MRI *m = getbn();
    putres(c == "dtr" ? MRIdistanceTransform(a, d, label, mx, mode, m) : MRIextractDistanceMap(a, d, label, mx, mode, m), a,
           NULL, d);
  }
  else if (c == "gsm") {
    MRI *a = getb(), *d = getbd(a);
    double sd = getd();
    int norm = geti();
    putres(MRIgaussianSmooth(a, sd, norm, d), a, NULL, d);
  }
  else if (c == "gsn") {
    MRI *a = getb(), *d = getbd(a);
    double x = getd(), y = getd(), z = getd();
    putres(MRIgaussianSmoothNI(a, x, y, z, d), a, NULL, d);
  }
  else if (c == "sob") {
    MRI *a = getb(), *g = getbn(), *m = getbn();
    MRI *r = MRIsobel(a, g, m);
    putres(r, g, m, NULL);
    if (g) putv(g);
    if (m) putv(m);
  }
  else if (c == "mea") {
    MRI *a = getb(), *d = getbd(a);
    putres(MRImean(a, d, geti()), a, NULL, d);
  }
  else if (c == "std") {
    MRI *a = getb(), *d = getbd(a), *m = getbn();
    putres(MRIstd(a, d, m, geti()), a, m, d);
  }
  else if (c == "vor") {
    MRI *a = getb(), *k = getb(), *d = getbd(a);
    putres(MRIbuildVoronoiDiagram(a, k, d), a, k, d);
    putv(k);
  }
  else if (c == "sbb") {
    MRI *a = getb(), *k = getb(), *d = getbd(a);
    int n = geti();
    float mn = getf();
    putres(MRIsoapBubble(a, k, d, n, mn), a, k, d);
    putv(k);
  }
  else
    return false;
  return true;
}

// CP, the process's control points: `none`; `f S` a file of the text S, MRI3dUseFileControlPoints(m, it); `l n (x y
// z)...` a label of n points in voxel coordinates (floats), MRI3dUseLabelControlPoints(m, it)
static void getcp(MRI *m)
{
  if (take("none")) return;
  if (take("f")) {
    write_file("ctrl.dat", getx());
    remove("control.edited.dat");
    puti(MRI3dUseFileControlPoints(m, "ctrl.dat"));
    std::string b = slurp("control.edited.dat");
    out(b.empty() ? "nofile" : hexbytes(b.data(), std::min(b.size(), b.find("written by"))));
    remove("ctrl.dat");
    remove("control.edited.dat");
    return;
  }
  if (!take("l")) bad("control points are none, f or l");
  int n = geti();
  LABEL *l = LabelAlloc(n > 0 ? n : 1, NULL, NULL);
  l->coords = LABEL_COORDS_VOXEL;
  l->n_points = n;
  for (int i = 0; i < n; i++) {
    l->lv[i].x = getf();
    l->lv[i].y = getf();
    l->lv[i].z = getf();
  }
  puti(MRI3dUseLabelControlPoints(m, l));
}
static void putmni(const MNI *m)
{
  puti(m->windows_above_t0);
  puti(m->windows_below_t0);
  puti(m->desired_wm_value);
  putf(m->smooth_sigma);
  putf(m->max_gradient);
  int n = m->windows_above_t0 + m->windows_below_t0;
  for (int i = 0; i < n && i < MAX_SPLINE_POINTS; i++)
    for (int v : {m->regions[i].x, m->regions[i].y, m->regions[i].z, m->regions[i].dx, m->regions[i].dy, m->regions[i].dz})
      puti(v);
}

static bool norm_call(const std::string &c)
{
  if (c == "nin" || c == "nrm") {
    // the arguments of MRInormInit; nrm then MRInormalize(B, D, it)
    MRI *a = getb(), *d = c == "nrm" ? getbd(a) : NULL;
    int up = geti(), dn = geti(), ws = geti(), wm = geti();
    float sg = getf();
    static MNI m;
    puti(MRInormInit(a, &m, up, dn, ws, wm, sg));
    putmni(&m);
    if (c == "nrm") putres(MRInormalize(a, d, &m), a, NULL, d);
  }
  else if (c == "fcp") {
    MRI *a = getb();
    getcp(a);
    float wm = getf(), hi = getf(), lo = getf();
    MRI *k = getbn();
    int which = geti(), scan = geti();
    MRI *nk = getbn();
    putres(MRInormFindControlPoints(a, wm, hi, lo, k, which, scan, nk), a, NULL, k);
  }
  else if (c == "gcp") {
    MRI *a = getb();
    getcp(a);
    float wm = getf(), hi = getf(), lo = getf();
    MRI *k = getbn(), *nk = getbn();
    putres(MRInormGentlyFindControlPoints(a, wm, hi, lo, k, nk), a, NULL, k);
  }
  else if (c == "afc") {
    MRI *k = getb(), *a = getbn();
    getcp(a ? a : k);
    int v = geti(), n = geti();
    for (int i = 0; i < n; i++) puti(MRInormAddFileControlPoints(k, v, a));
    putv(k);
  }
  else if (c == "bbi") {
    MRI *a = getb(), *k = getb();
    float sg = getf();
    putres(MRIbuildBiasImage(a, k, NULL, sg), a, k, NULL);
    putv(k);
  }
  else if (c == "n3d") {
    MRI *o = getb(), *a = take("orig") ? o : getb();
    getcp(a);
    float wm = getf();
    MRI *d = getbd(a, o);
    float hi = getf(), lo = getf();
    int only = geti(), prune = geti();
    float sg = getf();
    int scan = geti();
    MRI *nk = getbn();
    putres(MRI3dNormalize(o, a, wm, d, hi, lo, only, prune, sg, scan, nk), a, o, d);
  }
  else if (c == "n3g") {
    MRI *a = getb(), *b = getbn();
    getcp(a);
    float wm = getf();
    MRI *d = getbd(a);
    float hi = getf(), lo = getf();
    int only = geti();
    float sg = getf();
    MRI *nk = getbn();
    putres(MRI3dGentleNormalize(a, b, wm, d, hi, lo, only, sg, nk), a, NULL, d);
    if (d != a) putv(a);
  }
  else if (c == "abc") {
    MRI *a = getb(), *b = getb(), *d = getbd(a, b);
    putres(MRIapplyBiasCorrectionSameGeometry(a, b, d, getf()), a, b, d);
  }
  else if (c == "hsl") {
    MRI *a = getb(), *d = getbd(a);
    float sg = getf(), wm = getf();
    putres(MRInormalizeHighSignalLowStd(a, d, sg, wm), a, NULL, d);
  }
  else if (c == "hsc") {
    MRI *a = getb(), *k = getbn();
    putres(MRInormFindHighSignalLowStdControlPoints(a, k), a, NULL, k);
  }
  else
    return false;
  return true;
}

// ---- mri_fill's: the connected components -----------------------------------------------------------

static bool cc_call(const std::string &c)
{
  if (c != "rmh" && c != "lc6" && c != "l18") return false;
  MRI *a = getb();
  if (c == "rmh")
    RemoveHoles(a);
  else if (c == "lc6")
    GetLargestCC6(a);
  else
    GetLargestCC18(a);
  putv(a);
  return true;
}

// ---- the volume clusters (the spec's section 19) ----------------------------------------------------

// a list of clusters: its count, then each one's members, largest member, that member's value, voxel size and
// members' columns, rows and slices (32-bit little-endian integers, one string each) and, with a transform given, their
// coordinates (floats, likewise)
static void putclusters(VOLCLUSTER **l, int n, bool xyz)
{
  if (!l) {
    out("null");
    return;
  }
  puti(n);
  for (int i = 0; i < n; i++) {
    const VOLCLUSTER *q = l[i];
    puti(q->nmembers);
    puti(q->maxmember);
    putf(q->maxval);
    putf(q->voxsize);
    for (const int *v : {q->col, q->row, q->slc}) out(hexbytes((const char *)v, sizeof(int) * (size_t)q->nmembers));
    if (xyz)
      for (const float *v : {q->x, q->y, q->z}) out(hexbytes((const char *)v, sizeof(float) * (size_t)q->nmembers));
  }
}

// clu B M frame thmin thmax thsign minsize diag X op...: clustGetClusters(B, frame, ..., M or null, the transform X: null, or `m` and
// the 16 floats of a 4 x 4 matrix row by row, diag), the list; then
// in turn: pds d (clustPruneByDistance), psz v t (clustPruneBySize with the voxel size v), each replacing the list when it is not null;
// vol B f o (clustClusterList2Vol)
static bool cluster_call(const std::string &c)
{
  if (c == "clu") {
    MRI *a = getb(), *m = getbn();
    int frame = geti();
    float lo = getf(), hi = getf();
    int sign = geti();
    float least = getf();
    int diag = geti(), n = -7;
    MATRIX *x = NULL;
    if (!take("null")) {
      if (!take("m")) bad("a transform: null or m and 16 numbers");
      x = MatrixAlloc(4, 4, MATRIX_REAL);
      for (int i = 0; i < 16; i++) x->rptr[i / 4 + 1][i % 4 + 1] = getf();
    }
    VOLCLUSTER **l = clustGetClusters(a, frame, lo, hi, sign, least, m, &n, x, diag);
    putclusters(l, n, x != NULL);
    while (P < T.size()) {
      std::string op = tok();
      if (op == "pds" || op == "psz") {
        float v = getf(), t = op == "psz" ? getf() : 0;
        int k = -7;
        VOLCLUSTER **r = op == "pds" ? clustPruneByDistance(l, n, v, &k) : clustPruneBySize(l, n, v, t, &k);
        puti(k);
        putclusters(r, k, x != NULL);
        if (r) {
          l = r;
          n = k;
        }
      }
      else if (op == "vol") {
        MRI *t = take("self") ? a : getb();
        int f = geti();
        putv(clustClusterList2Vol(l, n, t, f, geti()));
      }
      else
        bad("an unknown operation on clusters");
    }
  }
  else if (c == "isl" || c == "hol") {
    MRI *a = getb();
    double t = getd();
    int k = geti();
    double fill = c == "hol" ? getd() : 0;
    MRI *d = getbd(a);
    putres(c == "isl" ? MRIremoveVolumeIslands(a, t, k, d) : MRIremoveVolumeHoles(a, t, k, fill, d), a, NULL, d);
  }
  else if (c == "cvr") {
    float lo = getf(), hi = getf();
    int sign = geti();
    while (P < T.size()) puti(clustValueInRange(getf(), lo, hi, sign));
  }
  else
    return false;
  return true;
}

static bool more_call(const std::string &c)
{
  return cluster_call(c) || conv_call(c) || border_call(c) || segment_call(c) || polv_call(c) || map_call(c) || norm_call(c) || cc_call(c);
}
