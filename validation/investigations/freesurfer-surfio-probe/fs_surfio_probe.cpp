// SPDX-License-Identifier: Apache-2.0
// A black-box probe of FreeSurfer 8.2.0's surfaces (specs/freesurfer-surfio.md: a surface read, written, its positions
// alone, the type a name gives; what a read computes and the steps the surface programs repeat; curvatures, sampled
// neighbours, the table of faces or vertices and its searches). Linked against the unit oracle's libutils.a (GCC 8.4.0, FreeSurfer's flags).
// It holds only calls of FreeSurfer's functions by name and the reading and printing of their arguments, results and
// the structures' fields: no FreeSurfer code.
//
// The batch, the child processes and the encodings of numbers, strings, matrices and geometries are the fs.volume
// probe's: its source is included whole (its own commands work here too). The commands and the encodings added are in
// README.md beside this file; a candidate program takes the same ones.
//
//   fs_surfio_probe batch <file>   one call per line of <file>, as fs_volume_probe
#define FS_PROBE_MORE
#define FS_PROBE_MASK
#include "../freesurfer-volume-probe/fs_volume_probe.cpp"

#include <sys/resource.h>
#include <zlib.h>

#include "mrishash_internals.h"
#include "mrisurf.h"
#include "mrisurf_metricProperties.h"
#include "mrisurf_project.h"
#include "tritri.h"

// ---- encodings (README.md, "Encodings") ------------------------------------------------------

static const char *TOP = "s";  // the call's folder, made empty before each call

static void make_parents(const std::string &path)
{
  for (size_t i = path.find('/'); i != std::string::npos; i = path.find('/', i + 1))
    if (i > 0) mkdir(path.substr(0, i).c_str(), 0700);
}
static uint64_t fnv(const std::string &s)
{
  uint64_t h = 14695981039346656037ull;
  for (unsigned char c : s) h = (h ^ c) * 1099511628211ull;
  return h;
}
// FILES: the working folder, `<n> (<path> <bytes>)*n`: the folder s emptied and entered, each file written at its
// path (folders made; a path that ends in `/`: a folder alone); `@<path>`: the bytes are those of a file of the machine
typedef std::vector<std::pair<std::string, std::string> > Files;
static Files getfiles()
{
  rmtree(TOP);
  mkdir(TOP, 0700);
  Files fs;
  int n = geti();
  if (n < 0 || n > 100) bad("0 to 100 files");
  std::vector<std::string> bytes;
  for (int i = 0; i < n; i++) {
    std::string name = getx();
    std::string b = tok();
    if (!b.empty() && b[0] == '@') {
      b = slurp(b.c_str() + 1);
      if (b.empty()) bad("a file of the machine is not there");
    }
    else {
      P--;
      b = getx();
    }
    fs.push_back(std::make_pair(name, b));
  }
  if (chdir(TOP) != 0) bad("chdir");
  for (const auto &f : fs) {
    make_parents(f.first);
    if (!f.first.empty() && f.first.back() != '/') write_file(f.first, f.second);
  }
  errno = 0;
  return fs;
}
static void walk(const std::string &dir, const std::string &prefix, std::vector<std::string> *names)
{
  std::vector<std::string> here;
  if (DIR *d = opendir(dir.c_str())) {
    while (struct dirent *e = readdir(d)) {
      std::string n = e->d_name;
      if (n != "." && n != "..") here.push_back(n);
    }
    closedir(d);
  }
  for (const std::string &n : here) {
    struct stat st;
    if (lstat((dir + "/" + n).c_str(), &st) == 0 && S_ISDIR(st.st_mode))
      walk(dir + "/" + n, prefix + n + "/", names);
    else
      names->push_back(prefix + n);
  }
}
// an array's bytes: whole, or with `hash` their number and FNV-1a 64
static bool HASH = false;
static void putbytes(const std::string &b)
{
  if (!HASH) {
    out(hexbytes(b.data(), b.size()));
    return;
  }
  char t[64];
  snprintf(t, sizeof t, "h%zu:%016" PRIx64, b.size(), fnv(b));
  out(t);
}
static bool ends(const std::string &s, const char *e)
{
  size_t n = strlen(e);
  return s.size() >= n && s.compare(s.size() - n, n, e) == 0;
}
// a compressed file's bytes, decompressed (as they are when they are not compressed)
static std::string gunzipped(const std::string &name)
{
  std::string b;
  if (gzFile z = gzopen(name.c_str(), "rb")) {
    char t[65536];
    int n;
    while ((n = gzread(z, t, sizeof t)) > 0) b.append(t, n);
    gzclose(z);
  }
  return b;
}
// a GIFTI file's text with each compressed <Data> replaced by its values' bytes, and the user's name by `u`
static std::string plain_gifti(const std::string &b)
{
  std::string o;
  size_t at = 0;
  for (;;) {
    size_t d = b.find("<Data>", at), e = d == std::string::npos ? d : b.find("</Data>", d);
    if (e == std::string::npos) break;
    d += 6;
    o += b.substr(at, d - at);
    std::string raw;
    int bits = 0, have = 0;
    for (size_t i = d; i < e; i++) {
      const char *k = b[i] ? strchr("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/", b[i]) : NULL;
      if (!k) continue;
      bits = bits << 6 | (int)(k - "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/");
      have += 6;
      if (have >= 8) {
        have -= 8;
        raw.push_back((char)(bits >> have & 255));
        bits &= (1 << have) - 1;
      }
    }
    std::string v(1 << 24, '\0');
    uLongf n = v.size();
    if (uncompress((Bytef *)&v[0], &n, (const Bytef *)raw.data(), raw.size()) == Z_OK) o += hexbytes(v.data(), n);
    else o += b.substr(d, e - d);
    at = e;
  }
  o += b.substr(at);
  size_t u = o.find("<Name><![CDATA[UserName]]></Name>"), v = u == std::string::npos ? u : o.find("<![CDATA[", u + 33);
  if (v != std::string::npos) o.replace(v + 9, o.find("]]>", v) - v - 9, "u");
  return o;
}
// the files of the folder that the call made or changed, sorted by name: `|`, then name and bytes
static void putfiles(const Files &given)
{
  std::vector<std::string> names;
  walk(".", "", &names);
  std::sort(names.begin(), names.end());
  out("|");
  for (const std::string &n : names) {
    std::string b = slurp(n.c_str());
    bool same = false;
    for (const auto &f : given) same |= f.first == n && f.second == b;
    if (same) continue;
    if (ends(n, ".gii")) b = plain_gifti(b);
    if (ends(n, ".mgz") || ends(n, ".gz")) b = gunzipped(n);
    puts_(n.c_str());
    putbytes(b);
  }
}
// a surface's geometry, as getg reads it: the fields alone
static void putgeo(const VOL_GEOM *v)
{
  for (int i : {v->valid, v->width, v->height, v->depth}) puti(i);
  for (float f : {v->xsize, v->ysize, v->zsize}) putf(f);
  for (float f : {v->x_r, v->x_a, v->x_s, v->y_r, v->y_a, v->y_s, v->z_r, v->z_a, v->z_s, v->c_r, v->c_a, v->c_s}) putf(f);
  puts_(v->fname);
}
// a surface: null, or its type, counts, hemisphere, name, real-RAS flag, that flag as the file gave it, geometry,
// group-average area, command lines; its vertices' coordinates and its faces' vertices, one string of little-endian
// numbers each
static void putsurf(MRIS *s)
{
  if (!s) {
    out("null");
    return;
  }
  puti(s->type);
  puti(s->nvertices);
  puti(s->nfaces);
  puti(s->hemisphere);
  puts_(s->fname);
  puti(s->useRealRAS);
  puti(s->orig_xyzspace);
  putgeo(&s->vg);
  putf(s->group_avg_surface_area);
  puti(s->ncmds);
  for (int i = 0; i < s->ncmds && i < MAX_CMDS; i++) puts_(s->cmdlines[i]);
  std::string x, f;
  for (int v = 0; v < s->nvertices; v++) {
    float p[3] = {s->vertices[v].x, s->vertices[v].y, s->vertices[v].z};
    x.append((const char *)p, sizeof p);
  }
  for (int k = 0; k < s->nfaces; k++) {
    int q[3] = {s->faces[k].v[0], s->faces[k].v[1], s->faces[k].v[2]};
    f.append((const char *)q, sizeof q);
  }
  putbytes(x);
  putbytes(f);
}
// SURF, a surface to write: the kind (0 or 3), vertices, faces, the coordinates' and the faces' strings, the real-RAS
// flag, a geometry, the group-average area, the command lines (count, strings), the Talairach matrix (null, or a matrix),
// the hemisphere, the name
static MRIS *getsurf()
{
  int type = geti(), nv = geti(), nf = geti();
  if (nv < 0 || nf < 0 || nv > 100000 || nf > 200000) bad("a surface's counts");
  std::string x = getx(), f = getx();
  if (x.size() != (size_t)nv * 12 || f.size() != (size_t)nf * 12) bad("a surface's strings");
  MRIS *s = MRISalloc(nv, nf);
  s->type = type;
  for (int v = 0; v < nv; v++) {
    float p[3];
    memcpy(p, x.data() + 12 * (size_t)v, sizeof p);
    s->vertices[v].x = p[0];
    s->vertices[v].y = p[1];
    s->vertices[v].z = p[2];
  }
  for (int k = 0; k < nf; k++) {
    int q[3];
    memcpy(q, f.data() + 12 * (size_t)k, sizeof q);
    for (int j = 0; j < 3; j++) s->faces[k].v[j] = q[j];
  }
  s->useRealRAS = geti();
  getg(&s->vg);
  s->group_avg_surface_area = getf();
  int n = geti();
  if (n < 0 || n > MAX_CMDS) bad("0 to 1000 command lines");
  for (int i = 0; i < n; i++) s->cmdlines[i] = strcpyalloc(getx().c_str());
  s->ncmds = n;
  s->SRASToTalSRAS_ = getm();
  s->hemisphere = geti();
  setname(s->fname, sizeof s->fname, getx());
  return s;
}

// ---- a surface's measures (README.md, "MEASURES") ------------------------------------------------

// the two streams with the working folder's absolute path as `<work>` (some volume readers' messages name it)
static std::string more_mask(const std::string &s)
{
  char cwd[8192];
  if (!getcwd(cwd, sizeof cwd)) return s;
  std::string t = s, w = cwd;
  for (size_t at; (at = t.find(w)) != std::string::npos;) t.replace(at, w.size(), "<work>");
  return t;
}
template <class T> static void add(std::string *s, T v) { s->append((const char *)&v, sizeof v); }

static void putmeasures(MRIS *s)
{
  puti(s->status);
  puti(s->nvertices);
  puti(s->nfaces);
  puti(s->nsize);
  puti(s->max_nsize);
  puti(s->dist_nsize);
  puti(s->dist_alloced_flags);
  putf(s->avg_nbrs);
  putd(s->radius);
  for (float f : {s->total_area, s->orig_area, s->neg_area, s->neg_orig_area}) putf(f);
  putd(s->avg_vertex_area);
  putd(s->avg_vertex_dist);
  putd(s->std_vertex_dist);
  for (float f : {s->xlo, s->xhi, s->ylo, s->yhi, s->zlo, s->zhi, s->xctr, s->yctr, s->zctr}) putf(f);
  std::string flags, counts, nbrs, dist, odist, faces, xyz, nxyz, area, oarea, curv;
  for (int v = 0; v < s->nvertices; v++) {
    const VERTEX *x = &s->vertices[v];
    const VERTEX_TOPOLOGY *t = &s->vertices_topology[v];
    for (int i : {(int)x->ripflag, (int)x->border, (int)x->neg, (int)t->nsizeCur, (int)t->nsizeMax}) add(&flags, (char)i);
    for (int i : {(int)t->num, (int)t->vnum, (int)t->v2num, (int)t->v3num, (int)t->vtotal}) add(&counts, i);
    int known = t->nsizeMax == 1 ? t->vnum : t->nsizeMax == 2 ? t->v2num : t->nsizeMax == 3 ? t->v3num : 0;
    for (int i = 0; i < known; i++) add(&nbrs, t->v[i]);
    for (int i = 0; i < t->vtotal; i++) {
      if (x->dist) add(&dist, x->dist[i]);
      if (x->dist_orig) add(&odist, x->dist_orig[i]);
    }
    for (int i = 0; i < t->num; i++) {
      add(&faces, t->f[i]);
      add(&faces, (int)t->n[i]);
    }
    for (float f : {x->x, x->y, x->z}) add(&xyz, f);
    for (float f : {x->nx, x->ny, x->nz}) add(&nxyz, f);
    add(&area, x->area);
    add(&oarea, x->origarea);
    add(&curv, x->curv);
  }
  for (const std::string &b : {flags, counts, nbrs, dist, odist, faces, xyz, nxyz, area, oarea, curv}) putbytes(b);
  std::string frip, farea, angles, oangles, fnorm, forig;
  for (int k = 0; k < s->nfaces; k++) {
    const FACE *f = &s->faces[k];
    add(&frip, (char)f->ripflag);
    add(&farea, f->area);
    for (int j = 0; j < 3; j++) add(&angles, f->angle[j]);
    for (int j = 0; j < 3; j++) add(&oangles, f->orig_angle[j]);
    const FaceNormCacheEntry *n = getFaceNorm(s, k);
    for (float x : {n->nx, n->ny, n->nz}) add(&fnorm, x);
    add(&forig, n->orig_area);
  }
  for (const std::string &b : {frip, farea, angles, oangles, fnorm, forig}) putbytes(b);
}
// a list of positions: one string of little-endian floats x y z per vertex
static std::vector<float> gettriples(int nv)
{
  std::string b = getx();
  if (b.size() != (size_t)nv * 12) bad("three floats per vertex");
  std::vector<float> p(3 * (size_t)nv);
  if (nv) memcpy(p.data(), b.data(), b.size());
  return p;
}
static int getvno(int n)
{
  int v = geti();
  if (v < 0 || v >= n) bad("a number inside the surface");
  return v;
}
// one float per vertex: one string of little-endian floats
static std::vector<float> getfloats(int nv)
{
  std::string b = getx();
  if (b.size() != 4 * (size_t)nv) bad("a float per vertex");
  std::vector<float> p(nv);
  if (nv) memcpy(p.data(), b.data(), b.size());
  return p;
}
// the curvatures (README.md, "CURVATURES"): the surface's extremes and total, then per vertex
static void putcurvatures(MRIS *s)
{
  for (float f : {s->Kmin, s->Kmax, s->Hmin, s->Hmax}) putf(f);
  putd(s->Ktotal);
  putf(s->min_curv);
  putf(s->max_curv);
  std::string k, c, e, n;
  for (int v = 0; v < s->nvertices; v++) {
    const VERTEX *x = &s->vertices[v];
    for (float f : {x->K, x->H, x->k1, x->k2}) add(&k, f);
    add(&c, x->curv);
    for (float f : {x->e1x, x->e1y, x->e1z, x->e2x, x->e2y, x->e2z}) add(&e, f);
    for (float f : {x->nx, x->ny, x->nz}) add(&n, f);
  }
  for (const std::string &b : {k, c, e, n}) putbytes(b);
}
// the neighbours in use (README.md, "LISTS"): their counts, the lists, the original distances
static void putlists(MRIS *s)
{
  puti(s->vtotalsMightBeTooBig);
  putf(s->avg_nbrs);
  std::string c, n, o;
  for (int v = 0; v < s->nvertices; v++) {
    const VERTEX_TOPOLOGY *t = &s->vertices_topology[v];
    add(&c, (int)t->vtotal);
    for (int i = 0; i < t->vtotal; i++) {
      add(&n, t->v[i]);
      if (s->vertices[v].dist_orig) add(&o, s->vertices[v].dist_orig[i]);
    }
  }
  for (const std::string &b : {c, n, o}) putbytes(b);
}
// curvatures and sampled neighbours (README.md, "OPS: curvatures")
static bool curvature_op(MRIS *s, const std::string &c)
{
  if (c == "curvs") putcurvatures(s);
  else if (c == "lists") putlists(s);
  else if (c == "seed") setRandomSeed(geti());
  else if (c == "sampled") {
    int n = geti(), k = geti();
    puti(MRISsampleAtEachDistance(s, n, k));
  }
  else if (c == "samplec") {
    int n = geti();
    if (n < 0 || n > 120) bad("samplec: 0 to 120 rings");
    std::vector<int> k(n + 1);
    for (int i = 0; i <= n; i++) k[i] = geti();
    puti(MRISsampleDistances(s, k.data(), n));
  }
  else if (c == "planes") puti(mrisComputeTangentPlanes(s));
  else if (c == "fund") puti(MRIScomputeSecondFundamentalForm(s));
  else if (c == "fundt") puti(MRIScomputeSecondFundamentalFormThresholded(s, getd()));
  else if (c == "fundv") {
    int v = getvno(s->nvertices), n = geti();
    VERTEX_TOPOLOGY *t = &s->vertices_topology[v];
    if (n > t->vtotal) n = t->vtotal;
    puti(MRIScomputeSecondFundamentalFormAtVertex(s, v, t->v, n));
  }
  else if (c == "discrete") puti(MRIScomputeSecondFundamentalFormDiscrete(s, (short)geti()));
  else if (c == "hmean") puti(MRIScomputeMeanCurvature(s));
  else if (c == "snorm") puti(MRISsmoothSurfaceNormals(s, geti()));
  else if (c == "use") {
    std::string w = tok();
    int r;
    if (w == "gauss") r = MRISuseGaussianCurvature(s);
    else if (w == "mean") r = MRISuseMeanCurvature(s);
    else if (w == "principal") r = MRISusePrincipalCurvature(s);
    else if (w == "k1") r = MRISuseK1Curvature(s);
    else if (w == "k2") r = MRISuseK2Curvature(s);
    else if (w == "difference") r = MRISuseCurvatureDifference(s);
    else if (w == "max") r = MRISuseCurvatureMax(s);
    else if (w == "min") r = MRISuseCurvatureMin(s);
    else if (w == "stretch") r = MRISuseCurvatureStretch(s);
    else if (w == "negative") r = MRISuseNegCurvature(s);
    else if (w == "ratio") r = MRISuseCurvatureRatio(s);
    else if (w == "contrast") r = MRISuseCurvatureContrast(s);
    else if (w == "areas") r = MRISuseAreaErrors(s);
    else bad("use: an unknown curvature");
    puti(r);
  }
  else if (c == "indices") {
    double a = -1, b = -1;
    puti(MRIScomputeCurvatureIndices(s, &a, &b));
    putd(a);
    putd(b);
  }
  else if (c == "variation") {
    putd(MRIStotalVariation(s));
    putd(MRIStotalVariationDifference(s));
  }
  else if (c == "cstat") {
    double sigma = -1, m = MRIScomputeAverageCurvature(s, &sigma);
    putd(m);
    putd(sigma);
  }
  else if (c == "maxr") putd(MRISmaxRadius(s));
  else if (c == "curv") {
    std::vector<float> p = getfloats(s->nvertices);
    for (int v = 0; v < s->nvertices; v++) s->vertices[v].curv = p[v];
  }
  else if (c == "curvavg") puti(MRISaverageCurvatures(s, geti()));
  else if (c == "curvmed") puti(MRISmedianFilterCurvature(s, geti()));
  else if (c == "curvlow") puti(MRISminFilterCurvatures(s, geti()));
  else if (c == "curvhigh") puti(MRISmaxFilterCurvatures(s, geti()));
  else if (c == "curvnorm") puti(MRISnormalizeCurvature(s, geti()));
  else if (c == "curvzero") puti(MRISzeroMeanCurvature(s));
  else if (c == "curvhist") puti(MRIShistoThresholdCurvature(s, getf()));
  else if (c == "curvscale") puti(MRISscaleCurvature(s, getf()));
  else if (c == "marks") {
    std::string b;
    for (int v = 0; v < s->nvertices; v++) add(&b, (int)s->vertices[v].marked);
    putbytes(b);
  }
  else if (c == "markneg") puti(MRISmarkNegativeVertices(s, geti()));
  else if (c == "ripneg") puti(MRISripNegativeVertices(s));
  else return false;
  return true;
}
// the table of a surface's faces or vertices (README.md, "OPS: the table"); one table at a time
static MRIS_HASH_TABLE *THE_TABLE = NULL;
static MRIS_HASH_TABLE *table()
{
  if (!THE_TABLE) bad("no table: `table` first");
  return THE_TABLE;
}
static bool table_op(MRIS *s, const std::string &c)
{
  if (c == "table") {
    int vertices = geti(), which = geti();
    float res = getf();
    if (THE_TABLE) MHTfree(&THE_TABLE);
    THE_TABLE = vertices ? MHTcreateVertexTable_Resolution(s, which, res) : MHTcreateFaceTable_Resolution(s, which, res);
    out(THE_TABLE ? "1" : "null");
  }
  else if (c == "bucket") {
    float x = getf(), y = getf(), z = getf();
    MHBT *b = MHTacqBucket(table(), x, y, z);
    if (!b) out("null");
    else {
      std::string l;
      for (int i = 0; i < b->nused; i++) add(&l, b->bins[i].fno);
      puti(b->nused);
      putbytes(l);
      MHTrelBucket(&b);
    }
  }
  else if (c == "unlist") puti(MHTremoveAllFaces(table(), s, getvno(s->nvertices)));
  else if (c == "list") puti(MHTaddAllFaces(table(), s, getvno(s->nvertices)));
  else if (c == "nearv") {
    double x = getd(), y = getd(), z = getd(), most = getd(), d = -7;
    int shells = geti(), v = -7;
    puti(MHTfindClosestVertexGeneric(table(), x, y, z, most, shells, &v, &d));
    puti(v);
    putd(d);
  }
  else if (c == "nearf") {
    double x = getd(), y = getd(), z = getd(), most = getd(), d = -7;
    int shells = geti(), project = geti(), f = -7;
    MHTfindClosestFaceNoGeneric(table(), s, x, y, z, most, shells, project, &f, &d);
    puti(f);
    putd(d);
  }
  else if (c == "near1") {
    float x = getf(), y = getf(), z = getf(), d = -7;
    puti(MHTfindClosestVertexNoXYZ(table(), s, x, y, z, &d));
    putf(d);
  }
  else if (c == "nearset") {
    float x = getf(), y = getf(), z = getf();
    puti(MHTfindClosestSetVertexNo(table(), s, x, y, z));
  }
  else if (c == "nearany") {
    float x = getf(), y = getf(), z = getf();
    puti(MHTfindVnoOfClosestVertexInTable(table(), s, x, y, z, geti()));
  }
  else if (c == "brute") {
    float x = getf(), y = getf(), z = getf(), d = -7;
    puti(MHTBruteForceClosestFace(s, x, y, z, geti(), &d));
    putf(d);
  }
  else if (c == "hits") puti(MHTdoesFaceIntersect(table(), s, getvno(s->nfaces)));
  else if (c == "hitall") {
    std::string b;
    for (int f = 0; f < s->nfaces; f++) add(&b, (char)MHTdoesFaceIntersect(table(), s, f));
    putbytes(b);
  }
  else if (c == "step") {
    int v = getvno(s->nvertices);
    float x = getf(), y = getf(), z = getf();
    puti(MHTisVectorFilled(table(), v, x, y, z));
  }
  else if (c == "selfhit") puti(MHTtestIsMRISselfIntersecting(s, getf()));
  else if (c == "markhits") puti(mrisMarkIntersections(s, geti()));
  else if (c == "over") {
    int f = getvno(s->nfaces);
    std::vector<int> l(100001);
    int n = mrisFindAllOverlappingFaces(s, table(), f, l.data());
    puti(n);
    std::string b;
    for (int i = 0; i < n; i++) add(&b, l[i]);
    putbytes(b);
  }
  else if (c == "tri") {
    double p[6][3];
    for (auto &q : p)
      for (double &x : q) x = getd();
    puti(tri_tri_intersect(p[0], p[1], p[2], p[3], p[4], p[5]));
  }
  else return false;
  return true;
}
// one step on a surface (README.md, "OPS"); what it returns or writes elsewhere is printed at once
static void surface_op(MRIS *s, const std::string &c)
{
  if (c == "show") putmeasures(s);
  else if (c == "kind") s->status = (MRIS_Status)geti();
  else if (c == "patch") s->patch = geti();
  else if (c == "radius") s->radius = getd();
  else if (c == "rip") s->vertices[getvno(s->nvertices)].ripflag = 1;
  else if (c == "ripf") s->faces[getvno(s->nfaces)].ripflag = 1;
  else if (c == "pos") {
    std::vector<float> p = gettriples(s->nvertices);
    MRISfreeDistsButNotOrig(s);
    for (int v = 0; v < s->nvertices; v++) MRISsetXYZ(s, v, p[3 * v], p[3 * v + 1], p[3 * v + 2]);
  }
  else if (c == "nsize") MRISsetNeighborhoodSizeAndDist(s, geti());
  else if (c == "reset") puti(MRISresetNeighborhoodSize(s, geti()));
  else if (c == "near") {
    int v = getvno(s->nvertices), h = geti(), room = geti();
    if (room < 1 || room > 100000) bad("near: the room");
    // the lists come unfilled (malloc), so that an entry read before it is written shows between the guard runs
    int *list = (int *)malloc(room * sizeof(int)), *hops = (int *)malloc(room * sizeof(int));
    int n = MRISfindNeighborsAtVertex(s, v, h, room, list, hops);
    puti(n);
    std::string a, b;
    for (int i = 0; i < n && i < room; i++) add(&a, list[i]), add(&b, hops[i]);
    putbytes(a);
    putbytes(b);
  }
  else if (c == "metric") puti(MRIScomputeMetricProperties(s));
  else if (c == "normals") puti(MRIScomputeNormals(s));
  else if (c == "faces") puti(MRIScomputeTriangleProperties(s));
  else if (c == "store") puti(MRISstoreMetricProperties(s));
  else if (c == "restore") puti(MRISrestoreMetricProperties(s));
  else if (c == "save") puti(MRISsaveVertexPositions(s, geti()));
  else if (c == "back") puti(MRISrestoreVertexPositions(s, geti()));
  else if (c == "setorig") MRISsetOriginalXYZfromXYZ(s);
  else if (c == "odist") puti(mrisComputeOriginalVertexDistances(s));
  else if (c == "dscale") puti(MRISscaleDistances(s, getf()));
  else if (c == "perr") putd(MRISpercentDistanceError(s));
  else if (c == "avgpos") puti(MRISaverageVertexPositions(s, geti()));
  else if (c == "avgrad") {
    // the vertices' steps set, averaged n times, printed
    std::vector<float> p = gettriples(s->nvertices);
    for (int v = 0; v < s->nvertices; v++) s->vertices[v].dx = p[3 * v], s->vertices[v].dy = p[3 * v + 1], s->vertices[v].dz = p[3 * v + 2];
    puti(MRISaverageGradients(s, geti()));
    std::string b;
    for (int v = 0; v < s->nvertices; v++)
      for (float f : {s->vertices[v].dx, s->vertices[v].dy, s->vertices[v].dz}) add(&b, f);
    putbytes(b);
  }
  else if (c == "origin") {
    float x = getf(), y = getf(), z = getf();
    MRISmoveOrigin(s, x, y, z);
  }
  else if (c == "centre") MRIScenter(s, s);
  else if (c == "centres") MRIScenterSphere(s);
  else if (c == "scale") MRISscaleBrain(s, s, getf());
  else if (c == "rescale") puti(MRISscaleBrainArea(s));
  else if (c == "rotate") {
    float a = getf(), b = getf(), g = getf();
    MRISrotate(s, s, a, b, g);
  }
  else if (c == "sphere") MRISprojectOntoSphere(s, getd());
  else if (c == "meanr") putd(MRISaverageRadius(s));
  else if (c == "negf") puti(MRIScountNegativeTriangles(s));
  else if (c == "zeroneg") puti(MRISzeroNegativeAreas(s));
  else if (!curvature_op(s, c) && !table_op(s, c)) bad("an unknown step");
}

// ---- one number per vertex: curvatures, values, annotations (README.md) ----------------------------

static MRIS *given_surface()
{
  std::string n = getx();
  MRIS *s = MRISread(n.c_str());
  if (!s) bad("the surface cannot be read");
  return s;
}
static void putfloats(const float *p, int n) { putbytes(p ? std::string((const char *)p, 4 * (size_t)n) : std::string()); }
static void putcurv(MRIS *s)
{
  std::string b, c;
  for (int v = 0; v < s->nvertices; v++) add(&b, s->vertices[v].curv), add(&c, s->vertices[v].val);
  putf(s->min_curv);
  putf(s->max_curv);
  putbytes(b);
  putbytes(c);
}
static void putannot(MRIS *s)
{
  std::string b;
  for (int v = 0; v < s->nvertices; v++) add(&b, s->vertices[v].annotation);
  putbytes(b);
  // the colour table: its entries' names and colours (an entry's tissue type and count are not read from these files)
  if (!s->ct) {
    out("null");
    return;
  }
  puti(s->ct->nentries);
  puts_(s->ct->fname);
  puti(s->ct->version);
  for (int i = 0; i < s->ct->nentries; i++) {
    const CTE *e = s->ct->entries[i];
    if (!e) {
      out("0");
      continue;
    }
    out("1");
    puts_(e->name);
    for (int k : {e->ri, e->gi, e->bi, e->ai}) puti(k);
    for (float f : {e->rf, e->gf, e->bf, e->af}) putf(f);
  }
}

// ---- the commands (README.md, "Commands") ------------------------------------------------------

static bool more_call(const std::string &c)
{
  // 1 GiB of address space, as the fs.io probe: a length that asks for more ends the call on every machine alike
  struct rlimit rl = {(rlim_t)1 << 30, (rlim_t)1 << 30};
  setrlimit(RLIMIT_AS, &rl);
  HASH = take("hash");
  if (c == "snt") {
    // the type a name gives
    std::string n = getx();
    puti(MRISfileNameType(n.c_str()));
  }
  else if (c == "srd" || c == "srf") {
    getfiles();
    std::string n = getx();
    MRIS *s = c == "srf" ? MRISfastRead(n.c_str()) : MRISread(n.c_str(), geti() != 0);
    puti(Gerror);
    putsurf(s);
  }
  else if (c == "svo") {
    getfiles();
    std::string n = getx();
    SMALL_SURFACE *s = MRISreadVerticesOnly((char *)n.c_str());
    puti(Gerror);
    if (!s)
      out("null");
    else {
      std::string x;
      for (int v = 0; v < s->nvertices; v++) {
        float p[3] = {s->vertices[v].x, s->vertices[v].y, s->vertices[v].z};
        x.append((const char *)p, sizeof p);
      }
      puti(s->nvertices);
      putbytes(x);
    }
  }
  else if (c == "spo") {
    // another file's positions put into a surface read from a file
    getfiles();
    std::string n = getx(), m = getx();
    MRIS *s = MRISread(n.c_str());
    if (!s) bad("spo: the first surface cannot be read");
    puti(MRISreadVertexPositions(s, m.c_str()));
    puti(Gerror);
    putsurf(s);
  }
  else if (c == "swr") {
    Files g = getfiles();
    MRIS *s = getsurf();
    std::string n = getx();
    errno = 0;
    puti(MRISwrite(s, n.c_str()));
    puti(Gerror);
    fflush(NULL);
    putfiles(g);
  }
  else if (c == "srw") {
    // read, then written under another name
    Files g = getfiles();
    std::string n = getx();
    MRIS *s = MRISread(n.c_str(), geti() != 0);
    std::string m = getx();
    if (!s)
      out("null");
    else {
      puti(MRISwrite(s, m.c_str()));
      fflush(NULL);
      putfiles(g);
    }
  }
  else if (c == "smp") {
    // a surface read, some steps, its measures
    getfiles();
    std::string n = getx();
    MRIS *s = MRISread(n.c_str(), geti() != 0);
    if (!s) bad("smp: the surface cannot be read");
    int k = geti();
    if (k < 0 || k > 100) bad("0 to 100 steps");
    for (int i = 0; i < k; i++) {
      std::string op = tok();
      surface_op(s, op);
    }
    putmeasures(s);
  }
  else if (c == "srr") {
    // read, written under another name, that read again
    getfiles();
    std::string n = getx();
    int k = geti();
    MRIS *s = MRISread(n.c_str(), k != 0);
    std::string m = getx();
    if (!s)
      out("null");
    else {
      puti(MRISwrite(s, m.c_str()));
      errno = 0;
      MRIS *t = MRISread(m.c_str(), k != 0);
      puti(Gerror);
      putsurf(t);
      if (t) putcurv(t), putannot(t);
    }
  }
  else if (c == "crd") {
    // a curvature file by name into a surface read before it
    getfiles();
    MRIS *s = given_surface();
    std::string n = getx();
    MRISsetReadFrame(geti());
    for (int v = 0; v < s->nvertices; v++) s->vertices[v].curv = 0.25f * v;
    Gerror = 0;
    errno = 0;
    puti(MRISreadCurvatureFile(s, n.c_str()));
    puti(Gerror);
    putcurv(s);
  }
  else if (c == "cwr") {
    Files g = getfiles();
    MRIS *s = given_surface();
    std::string b = getx();
    if (b.size() != 4 * (size_t)s->nvertices) bad("a float per vertex");
    for (int v = 0; v < s->nvertices; v++) memcpy(&s->vertices[v].curv, b.data() + 4 * (size_t)v, 4);
    std::string n = getx(), m = take("null") ? std::string("\1") : getx();
    Gerror = 0;
    errno = 0;
    puti(MRISwriteCurvature(s, n.c_str(), m == "\1" ? NULL : m.c_str()));
    puti(Gerror);
    fflush(NULL);
    putfiles(g);
  }
  else if (c == "cvv" || c == "cvw") {
    // the curvatures of a file as an array: the old reader first, the new one first
    getfiles();
    MRIS *s = given_surface();
    std::string n = getx();
    Gerror = 0;
    errno = 0;
    float *p = c == "cvv" ? MRISreadCurvatureVector(s, n.c_str()) : MRISreadNewCurvatureVector(s, n.c_str());
    puti(Gerror);
    if (!p) out("null");
    else putfloats(p, s->nvertices);
  }
  else if (c == "vrd") {
    getfiles();
    MRIS *s = given_surface();
    std::string n = getx();
    MRISsetReadFrame(geti());
    Gerror = 0;
    errno = 0;
    puti(MRISreadValues(s, n.c_str()));
    puti(Gerror);
    putcurv(s);
  }
  else if (c == "ard") {
    getfiles();
    MRIS *s = given_surface();
    std::string n = getx();
    int d = geti();
    COLOR_TABLE *ct = getct();
    for (int v = 0; v < s->nvertices; v++) s->vertices[v].annotation = 7 * v;
    Gerror = 0;
    errno = 0;
    puti(MRISreadAnnotation(s, n.c_str(), d, ct));
    puti(Gerror);
    putannot(s);
  }
  else if (c == "awr") {
    Files g = getfiles();
    MRIS *s = given_surface();
    std::string b = getx();
    if (b.size() != 4 * (size_t)s->nvertices) bad("an integer per vertex");
    for (int v = 0; v < s->nvertices; v++) memcpy(&s->vertices[v].annotation, b.data() + 4 * (size_t)v, 4);
    s->ct = getct();
    std::string n = getx();
    bool with = geti() != 0;
    Gerror = 0;
    errno = 0;
    puti(MRISwriteAnnotation(s, n.c_str(), with));
    puti(Gerror);
    fflush(NULL);
    putfiles(g);
  }
  else
    return false;
  return true;
}
