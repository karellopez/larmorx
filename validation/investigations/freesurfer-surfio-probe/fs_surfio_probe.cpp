// SPDX-License-Identifier: Apache-2.0
// A black-box probe of FreeSurfer 8.2.0's surface files (specs/freesurfer-surfio.md: a surface read, written, its
// positions alone, the type a name gives). Linked against the unit oracle's libutils.a (GCC 8.4.0, FreeSurfer's flags).
// It holds only calls of FreeSurfer's functions by name and the reading and printing of their arguments, results and
// the structures' fields: no FreeSurfer code.
//
// The batch, the child processes and the encodings of numbers, strings, matrices and geometries are the fs.volume
// probe's: its source is included whole (its own commands work here too). The commands and the encodings added are in
// README.md beside this file; a candidate program takes the same ones.
//
//   fs_surfio_probe batch <file>   one call per line of <file>, as fs_volume_probe
#define FS_PROBE_MORE
#include "../freesurfer-volume-probe/fs_volume_probe.cpp"

#include <sys/resource.h>

#include "mrisurf.h"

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
  else
    return false;
  return true;
}
