// SPDX-License-Identifier: Apache-2.0
// A black-box probe of FreeSurfer 8.2.0's file helpers (specs/freesurfer-io.md, part 1: the binary
// readers and writers of one number on C streams and znz files, the file-name helpers and file
// tests, the tab-separated tables, the byte swaps of a buffer, the zeroed allocation that ends the
// program), linked against the unit oracle's libutils.a (GCC 8.4.0, FreeSurfer's flags). It holds
// only calls of FreeSurfer's functions (and of the C library's and zlib's) by name and the reading
// and printing of their arguments and results: no FreeSurfer code. The commands and encodings are in
// README.md beside this file; a candidate program takes the same ones.
//
//   fs_io_probe batch <file>   one call per line of <file>, each in a child process of its own with
//                              an alarm, in the fixture folder fx (made afresh beside the batch's
//                              working folder); one result line per call on standard output
#include <dirent.h>
#include <fcntl.h>
#include <ftw.h>
#include <signal.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#include <cerrno>
#include <cinttypes>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <cwchar>
#include <string>
#include <vector>

#include <zlib.h>

#include "MRIio_old.h"
#include "bfileio.h"
#include "diag.h"
#include "error.h"
#include "fio.h"

const char *Progname = "fs_io_probe";

// the guard allocator's switch (guard_malloc.c of the fs.maths probe), when it is preloaded
extern "C" void guard_malloc_enable(void) __attribute__((weak));

typedef std::vector<std::string> Toks;

static Toks T;
static size_t P;
static std::string R;  // the result line

[[noreturn]] static void bad(const char *what)
{
  fprintf(stderr, "probe: %s\n", what);
  _exit(3);
}

// ---- encodings (README.md, "Encodings") ------------------------------------------------------

static const std::string &tok()
{
  if (P >= T.size()) bad("missing argument");
  return T[P++];
}
static bool more() { return P < T.size(); }
static bool take(const char *s)
{
  if (P >= T.size() || T[P] != s) return false;
  P++;
  return true;
}
static long long geti() { return strtoll(tok().c_str(), NULL, 10); }
static unsigned long long getu() { return strtoull(tok().c_str(), NULL, 10); }
static std::string unhex(const char *p)
{
  std::string s;
  for (size_t i = 0; p[i] && p[i + 1]; i += 2) {
    char b[3] = {p[i], p[i + 1], 0};
    s.push_back((char)strtol(b, NULL, 16));
  }
  return s;
}
static std::string getx()
{
  const std::string &t = tok();
  if (t.empty() || t[0] != 'x') bad("a string must start with x");
  return unhex(t.c_str() + 1);
}
// a string or null
static bool getxn(std::string *s)
{
  if (take("null")) return false;
  *s = getx();
  return true;
}
static double getd()
{
  uint64_t u = (uint64_t)strtoull(tok().c_str(), NULL, 16);
  double d;
  memcpy(&d, &u, 8);
  return d;
}

static void out(const std::string &s)
{
  R += s;
  R += ' ';
}
static void puti(long long v) { out(std::to_string(v)); }
static std::string hexbytes(const char *p, size_t n)
{
  std::string o = "x";
  char b[3];
  for (size_t i = 0; i < n; i++) {
    snprintf(b, sizeof b, "%02x", (unsigned char)p[i]);
    o += b;
  }
  return o;
}
// the bits of a value of n bytes, most significant first (x86-64 memory is little-endian)
static void putbits(const void *v, size_t n)
{
  const unsigned char *b = (const unsigned char *)v;
  std::string o;
  char t[3];
  for (size_t i = n; i-- > 0;) {
    snprintf(t, sizeof t, "%02x", b[i]);
    o += t;
  }
  out(o);
}
static void putd(double d) { putbits(&d, 8); }
static void puts_(const char *s) { out(s ? hexbytes(s, strlen(s)) : "null"); }
static std::string slurp(const char *path, bool *found = NULL)
{
  std::string s;
  FILE *fp = fopen(path, "rb");
  if (found) *found = fp != NULL;
  if (!fp) return s;
  int c;
  while ((c = fgetc(fp)) != EOF) s.push_back((char)c);
  fclose(fp);
  return s;
}
static void spit(const char *path, const std::string &s)
{
  unlink(path);
  FILE *fp = fopen(path, "wb");
  if (!fp) bad("cannot write a data file");
  if (!s.empty() && fwrite(s.data(), 1, s.size(), fp) != s.size()) bad("cannot write a data file");
  fclose(fp);
}
// a file's bytes as zlib's gzread gives them (a plain file as it is)
static std::string gzslurp(const char *path, bool *found)
{
  std::string s;
  gzFile z = gzopen(path, "rb");
  *found = z != NULL;
  if (!z) return s;
  char buf[4096];
  int k;
  while ((k = gzread(z, buf, sizeof buf)) > 0) s.append(buf, (size_t)k);
  gzclose(z);
  return s;
}

// an operation token: <name> or <name>:<value>
static void split_op(const std::string &t, std::string *name, std::string *val)
{
  size_t c = t.find(':');
  *name = t.substr(0, c);
  *val = c == std::string::npos ? "" : t.substr(c + 1);
}
static uint64_t hexval(const std::string &v) { return (uint64_t)strtoull(v.c_str(), NULL, 16); }

// ---- the commands (README.md, "Commands") -------------------------------------------------------

static void cread()
{
  // the data: x<hex> written to d.bin, or @<name> a name in the fixture as it is
  const std::string &src = tok();
  std::string name = "d.bin";
  if (!src.empty() && src[0] == '@')
    name = src.substr(1);
  else {
    P--;
    spit("d.bin", getx());
  }
  errno = 0;
  FILE *fp = fopen(name.c_str(), "rb");
  if (!fp) {
    // the operations are not made
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    if (op == "r1" || op == "r2" || op == "r3") {
      int x = 0x7e7e7e7e;
      int n = op == "r1" ? fread1(&x, fp) : op == "r2" ? fread2(&x, fp) : fread3(&x, fp);
      puti(n);
      puti(x);
    }
    else if (op == "r4") {
      float f = 7.0f;
      int n = fread4(&f, fp);
      puti(n);
      putbits(&f, 4);
    }
    else if (op == "ri")
      puti(freadInt(fp));
    else if (op == "rl")
      puti(freadLong(fp));
    else if (op == "rd")
      putd(freadDouble(fp));
    else if (op == "rf") {
      float f = freadFloat(fp);
      putbits(&f, 4);
    }
    else if (op == "rs")
      puti(freadShort(fp));
    else if (op == "gf") {
      float f = getf(fp);
      putbits(&f, 4);
    }
    else if (op == "xi") {
      int x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(freadIntEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "xf") {
      float x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(freadFloatEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "xd") {
      double x;
      uint64_t u = hexval(v);
      memcpy(&x, &u, 8);
      puti(freadDoubleEx(&x, fp));
      putbits(&x, 8);
    }
    else if (op == "xs") {
      short x;
      uint16_t u = (uint16_t)hexval(v);
      memcpy(&x, &u, 2);
      puti(freadShortEx(&x, fp));
      putbits(&x, 2);
    }
    else
      bad("unknown read operation");
    fflush(stdout);
  }
  out("|");
  puti(ftell(fp));
  puti(feof(fp) ? 1 : 0);
  puti(ferror(fp) ? 1 : 0);
  puti(errno);
  fclose(fp);
}

// the data file for a znz reader: mode 0 plain; 1 compressed by zlib's gzwrite (level 6), then cut by
// k bytes at its end (1c<k>) or with its k-th byte from the end inverted (1x<k>); 2 plain, opened as
// compressed
static znzFile znz_data(const std::string &mode, const std::string &data)
{
  int gz = 0;
  if (mode == "0")
    spit("d.bin", data);
  else if (mode == "2") {
    spit("d.bin", data);
    gz = 1;
  }
  else if (mode[0] == '1') {
    unlink("d.bin");
    gzFile w = gzopen("d.bin", "wb6");
    if (!w) bad("cannot compress the data file");
    if (!data.empty() && gzwrite(w, data.data(), (unsigned)data.size()) != (int)data.size()) bad("gzwrite");
    gzclose(w);
    if (mode.size() > 2) {
      long k = strtol(mode.c_str() + 2, NULL, 10);
      std::string c = slurp("d.bin");
      if (mode[1] == 'c')
        c.resize(c.size() > (size_t)k ? c.size() - (size_t)k : 0);
      else if (mode[1] == 'x' && k >= 1 && (size_t)k <= c.size())
        c[c.size() - (size_t)k] ^= (char)0xff;
      spit("d.bin", c);
    }
    gz = 1;
  }
  else
    bad("unknown znz mode");
  errno = 0;
  return znzopen("d.bin", "rb", gz);
}

static void zread()
{
  std::string mode = tok();
  std::string name = "d.bin";
  znzFile fp;
  const std::string &src = tok();
  if (!src.empty() && src[0] == '@') {
    errno = 0;
    fp = znzopen(src.c_str() + 1, "rb", mode != "0");
  }
  else {
    P--;
    fp = znz_data(mode, getx());
  }
  if (znz_isnull(fp)) {
    // the operations are not made
    out("nofile");
    puti(errno);
    P = T.size();
    return;
  }
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    if (op == "z1" || op == "z2" || op == "z3") {
      int x = 0x7e7e7e7e;
      int n = op == "z1" ? znzread1(&x, fp) : op == "z2" ? znzread2(&x, fp) : znzread3(&x, fp);
      puti(n);
      puti(x);
    }
    else if (op == "z4") {
      float f = 7.0f;
      int n = znzread4(&f, fp);
      puti(n);
      putbits(&f, 4);
    }
    else if (op == "zs")
      puti(znzreadShort(fp));
    else if (op == "zi")
      puti(znzreadInt(fp));
    else if (op == "zl")
      puti(znzreadLong(fp));
    else if (op == "zd")
      putd(znzreadDouble(fp));
    else if (op == "zf") {
      float f = znzreadFloat(fp);
      putbits(&f, 4);
    }
    else if (op == "zxi") {
      int x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(znzreadIntEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "zxf") {
      float x;
      uint32_t u = (uint32_t)hexval(v);
      memcpy(&x, &u, 4);
      puti(znzreadFloatEx(&x, fp));
      putbits(&x, 4);
    }
    else if (op == "zxd") {
      double x;
      uint64_t u = hexval(v);
      memcpy(&x, &u, 8);
      puti(znzreadDoubleEx(&x, fp));
      putbits(&x, 8);
    }
    else if (op == "zxs") {
      short x;
      uint16_t u = (uint16_t)hexval(v);
      memcpy(&x, &u, 2);
      puti(znzreadShortEx(&x, fp));
      putbits(&x, 2);
    }
    else
      bad("unknown znz read operation");
    fflush(stdout);
  }
  out("|");
  puti(znzeof(fp) ? 1 : 0);
  puti(errno);
  znzclose(fp);
}

static void cwrite()
{
  // 0: o.bin created for writing; 1: an empty o.bin opened for reading (every write fails)
  int mode = (int)geti();
  unlink("o.bin");
  FILE *fp;
  if (mode == 1) {
    spit("o.bin", "");
    fp = fopen("o.bin", "rb");
  }
  else
    fp = fopen("o.bin", "wb");
  if (!fp) bad("cannot open o.bin");
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    long long i = strtoll(v.c_str(), NULL, 10);
    int n;
    if (op == "w1")
      n = fwrite1((int)i, fp);
    else if (op == "w2")
      n = fwrite2((int)i, fp);
    else if (op == "w3")
      n = fwrite3((int)i, fp);
    else if (op == "w4")
      n = fwrite4((int)i, fp);
    else if (op == "wi")
      n = fwriteInt((int)i, fp);
    else if (op == "wl")
      n = fwriteLong(i, fp);
    else if (op == "ws")
      n = fwriteShort((short)i, fp);
    else if (op == "wf" || op == "pf") {
      uint32_t u = (uint32_t)hexval(v);
      float f;
      memcpy(&f, &u, 4);
      n = op == "wf" ? fwriteFloat(f, fp) : putf(f, fp);
    }
    else if (op == "wd") {
      uint64_t u = hexval(v);
      double d;
      memcpy(&d, &u, 8);
      n = fwriteDouble(d, fp);
    }
    else
      bad("unknown write operation");
    puti(n);
    fflush(stdout);
  }
  fclose(fp);
  out("|");
  std::string b = slurp("o.bin");
  out(hexbytes(b.data(), b.size()));
}

static void zwrite()
{
  int gz = (int)geti();
  unlink("o.bin");
  znzFile fp = znzopen("o.bin", "wb", gz);
  if (znz_isnull(fp)) bad("cannot open o.bin");
  while (more()) {
    std::string op, v;
    split_op(tok(), &op, &v);
    out(op);
    fflush(stdout);
    long long i = strtoll(v.c_str(), NULL, 10);
    int n;
    if (op == "zw1")
      n = znzwrite1((int)i, fp);
    else if (op == "zw2")
      n = znzwrite2((int)i, fp);
    else if (op == "zw3")
      n = znzwrite3((int)i, fp);
    else if (op == "zw4")
      n = znzwrite4((int)i, fp);
    else if (op == "zwi")
      n = znzwriteInt((int)i, fp);
    else if (op == "zwl")
      n = znzwriteLong(i, fp);
    else if (op == "zws")
      n = znzwriteShort((short)i, fp);
    else if (op == "zwu")
      n = znzwriteUShort((unsigned short)i, fp);
    else if (op == "zwf") {
      uint32_t u = (uint32_t)hexval(v);
      float f;
      memcpy(&f, &u, 4);
      n = znzwriteFloat(f, fp);
    }
    else if (op == "zwd") {
      uint64_t u = hexval(v);
      double d;
      memcpy(&d, &u, 8);
      n = znzwriteDouble(d, fp);
    }
    else
      bad("unknown znz write operation");
    puti(n);
    fflush(stdout);
  }
  znzclose(fp);
  out("|");
  bool found;
  std::string b = gzslurp("o.bin", &found);
  out(found ? hexbytes(b.data(), b.size()) : "nofile");
}

// a table: <n> names, <r> rows of n doubles (their bits)
static void gettable(TSV *t)
{
  long long n = geti();
  for (long long i = 0; i < n; i++) t->headers.push_back(getx());
  long long r = geti();
  for (long long i = 0; i < r; i++) {
    std::vector<double> row;
    for (long long j = 0; j < n; j++) row.push_back(getd());
    t->data.push_back(row);
  }
}
static void puttable(TSV *t)
{
  puti(t->ncols());
  for (const std::string &h : t->headers) out(hexbytes(h.data(), h.size()));
  puti(t->nrows());
  for (const std::vector<double> &row : t->data) {
    puti((long long)row.size());
    for (double d : row) putd(d);
  }
}

static void call(const std::string &c)
{
  if (c == "cread")
    cread();
  else if (c == "zread")
    zread();
  else if (c == "cwrite")
    cwrite();
  else if (c == "zwrite")
    zwrite();
  else if (c == "dirname" || c == "extension") {
    std::string s;
    bool given = getxn(&s);
    char *r = c == "dirname" ? fio_dirname(given ? s.c_str() : NULL) : fio_extension(given ? s.c_str() : NULL);
    puts_(r);
  }
  else if (c == "basename") {
    std::string s, e;
    bool gs = getxn(&s), ge = getxn(&e);
    puts_(fio_basename(gs ? s.c_str() : NULL, ge ? e.c_str() : NULL));
  }
  else if (c == "exists" || c == "isdir") {
    std::string s = getx();
    errno = 0;
    int r = c == "exists" ? fio_FileExistsReadable(s.c_str()) : fio_IsDirectory(s.c_str());
    puti(r);
    puti(errno);
  }
  else if (c == "dirwritable") {
    std::string s = getx();
    int f = (int)geti();
    // the name the call makes and removes, for the check after it
    std::string junk = s + (f ? "" : "/") + ".junk.54_-_sdfklj";
    errno = 0;
    int r = fio_DirIsWritable(s.c_str(), f);
    int e = errno;
    puti(r);
    puti(e);
    struct stat st;
    puti(lstat(junk.c_str(), &st) == 0 ? 1 : 0);
  }
  else if (c == "tsvread") {
    std::string name = getx();
    std::string content;
    if (getxn(&content)) spit(name.c_str(), content);
    int debug = (int)geti();
    TSV t;
    t.debug = debug;
    fflush(stdout);
    errno = 0;
    int r = t.read(name.c_str());
    int e = errno;
    fflush(stdout);
    puti(r);
    puti(e);
    puttable(&t);
  }
  else if (c == "tsvprint") {
    TSV t;
    gettable(&t);
    std::string fmt = getx();
    fflush(stdout);
    int r = t.print(stdout, fmt);
    fflush(stdout);
    puti(r);
  }
  else if (c == "tsvwrite") {
    std::string name = getx();
    TSV t;
    gettable(&t);
    std::string fmt = getx();
    struct stat st;
    if (lstat(name.c_str(), &st) == 0 && S_ISREG(st.st_mode)) unlink(name.c_str());
    fflush(stdout);
    errno = 0;
    int r = t.write(name, fmt);
    int e = errno;
    fflush(stdout);
    puti(r);
    puti(e);
    bool found;
    std::string b = slurp(name.c_str(), &found);
    out(found && lstat(name.c_str(), &st) == 0 && S_ISREG(st.st_mode) ? hexbytes(b.data(), b.size()) : "nofile");
  }
  else if (c == "bswap") {
    int k = (int)geti();
    long n = (long)geti();
    std::string b = getx();
    // the buffer of exactly its bytes (one byte for an empty one)
    char *buf = (char *)malloc(b.empty() ? 1 : b.size());
    if (!buf) bad("malloc");
    memcpy(buf, b.data(), b.size());
    int r = k == 2 ? byteswapbufshort(buf, n) : k == 4 ? byteswapbuffloat(buf, n) : k == 8 ? byteswapbufdouble(buf, n) : -99;
    if (r == -99) bad("unknown swap size");
    puti(r);
    out(hexbytes(buf, b.size()));
  }
  else if (c == "lcalloc") {
    unsigned long long a = getu(), b = getu();
    fflush(stdout);
    char *p = lcalloc((size_t)a, (size_t)b);
    fflush(stdout);
    if (!p) {
      out("null");
      return;
    }
    out("ok");
    // whether the first 64 MiB (at most) are zero
    size_t n = (size_t)a * (size_t)b, m = n < ((size_t)64 << 20) ? n : ((size_t)64 << 20);
    size_t i = 0;
    while (i < m && p[i] == 0) i++;
    puti(i == m ? 1 : 0);
  }
  else
    bad("unknown command");
  if (P != T.size()) bad("extra arguments");
}

// ---- the batch --------------------------------------------------------------------------------

__attribute__((noinline)) static void dirty_stack()
{
  const char *s = getenv("MALLOC_PERTURB_");
  if (!s || !*s) return;
  unsigned char f = (unsigned char)(strtol(s, NULL, 0) & 0xff);
  volatile unsigned char a[1 << 18];
  for (size_t i = 0; i < sizeof a; i++) a[i] = f;
}

static int rm_entry(const char *p, const struct stat *, int flag, struct FTW *)
{
  if (flag == FTW_DP || flag == FTW_D) {
    chmod(p, 0700);
    return rmdir(p) == 0 ? 0 : 0;
  }
  return unlink(p) == 0 ? 0 : 0;
}

// the fixture (README.md): f, d/i, nr (unreadable), ro (read-only, holding ro/x), ln -> f,
// dln -> d, bad -> nowhere
static void make_fixture()
{
  // a read-only folder left by an earlier batch: writable again first, so it can be removed
  chmod("fx/ro", 0700);
  nftw("fx", rm_entry, 16, FTW_DEPTH | FTW_PHYS);
  if (mkdir("fx", 0700) != 0) bad("cannot make fx");
  if (chdir("fx") != 0) bad("cannot enter fx");
  spit("f", "0123456789abcdef");
  if (mkdir("d", 0700) != 0) bad("mkdir d");
  spit("d/i", "i");
  spit("nr", "nr");
  chmod("nr", 0);
  if (mkdir("ro", 0700) != 0) bad("mkdir ro");
  spit("ro/x", "x");
  chmod("ro", 0500);
  if (symlink("f", "ln") != 0 || symlink("d", "dln") != 0 || symlink("nowhere", "bad") != 0) bad("symlink");
}

static std::string run_line(const Toks &line)
{
  unsigned seconds = 2;
  size_t first = 0;
  unsigned long gdiag = 0;
  long gdiag_no = -1;
  bool set_gdiag_no = false;
  std::vector<std::string> envs;
  for (; first < line.size(); first++) {
    if (line[first][0] == '@')
      seconds = (unsigned)strtoul(line[first].c_str() + 1, NULL, 10);
    else if (line[first].compare(0, 7, "+gdiag=") == 0)
      gdiag = strtoul(line[first].c_str() + 7, NULL, 16);
    else if (line[first].compare(0, 9, "+gdiagno=") == 0) {
      gdiag_no = strtol(line[first].c_str() + 9, NULL, 10);
      set_gdiag_no = true;
    }
    else if (line[first].compare(0, 5, "+env=") == 0)
      envs.push_back(line[first].substr(5));
    else
      break;
  }
  // outside the fixture: no call can see them
  const char *fo = "../.fs-io-probe.out", *fe = "../.fs-io-probe.err";
  int fd[2];
  if (pipe(fd) != 0) bad("pipe");
  fflush(stdout);
  fflush(stderr);
  pid_t pid = fork();
  if (pid < 0) bad("fork");
  if (pid == 0) {
    if (guard_malloc_enable) guard_malloc_enable();
    close(fd[0]);
    int o = open(fo, O_WRONLY | O_CREAT | O_TRUNC, 0600), e = open(fe, O_WRONLY | O_CREAT | O_TRUNC, 0600);
    dup2(o, 1);
    dup2(e, 2);
    close(o);
    close(e);
    // standard error byte-oriented, as in a program that has written to it
    fwide(stderr, -1);
    // 1 GiB of address space: a call that reads for ever ends when its memory runs out; files of
    // 64 MiB at most: a call that prints for ever ends at that size (signal 25, SIGXFSZ)
    struct rlimit rl = {(rlim_t)1 << 30, (rlim_t)1 << 30};
    setrlimit(RLIMIT_AS, &rl);
    struct rlimit rf = {(rlim_t)64 << 20, (rlim_t)64 << 20};
    setrlimit(RLIMIT_FSIZE, &rf);
    alarm(seconds);
    T.assign(line.begin() + (long)first, line.end());
    P = 0;
    R.clear();
    Gerror = NO_ERROR;
    Gdiag = gdiag;
    if (set_gdiag_no) {
      // as a program's diagnostic set-up leaves them: the level, and the diagnostic stream
      Gdiag_no = (int)gdiag_no;
      Gstdout = stdout;
    }
    // +env=NAME=VALUE sets a variable for this call (NAME= sets it empty)
    for (const std::string &e : envs) {
      size_t eq = e.find('=');
      if (eq == std::string::npos) bad("+env= needs NAME=VALUE");
      setenv(e.substr(0, eq).c_str(), e.substr(eq + 1).c_str(), 1);
    }
    errno = 0;
    dirty_stack();
    call(tok());
    fflush(stdout);
    fflush(stderr);
    size_t off = 0;
    while (off < R.size()) {
      ssize_t w = write(fd[1], R.data() + off, R.size() - off);
      if (w <= 0) break;
      off += (size_t)w;
    }
    close(fd[1]);
    _exit(0);
  }
  close(fd[1]);
  std::string got;
  char buf[65536];
  ssize_t k;
  while ((k = read(fd[0], buf, sizeof buf)) > 0) got.append(buf, (size_t)k);
  close(fd[0]);
  int status = 0;
  waitpid(pid, &status, 0);
  std::string res;
  if (WIFSIGNALED(status))
    res = WTERMSIG(status) == SIGALRM ? "TIMEOUT" : "CRASH " + std::to_string(WTERMSIG(status));
  else if (WEXITSTATUS(status) != 0 || got.empty())
    // a call that ended the program (with status 0 too: every finished call prints a result)
    res = "EXIT " + std::to_string(WEXITSTATUS(status));
  else {
    res = got;
    if (!res.empty() && res.back() == ' ') res.pop_back();
  }
  // a text of more than 1 MiB is shown by its size alone (bigtext<bytes>)
  std::string text[2];
  const char *fs[2] = {fo, fe};
  for (int i = 0; i < 2; i++) {
    struct stat st;
    if (stat(fs[i], &st) == 0 && st.st_size > (1 << 20))
      text[i] = "bigtext" + std::to_string((long long)st.st_size);
    else {
      std::string s = slurp(fs[i]);
      text[i] = hexbytes(s.data(), s.size());
    }
    remove(fs[i]);
  }
  return res + " | " + text[0] + " " + text[1];
}

int main(int argc, char **argv)
{
  if (argc != 3 || strcmp(argv[1], "batch") != 0) {
    fprintf(stderr, "usage: fs_io_probe batch <file> (README.md)\n");
    return 2;
  }
  // every line read before the first child runs: a child ended by exit() flushes the stdio streams
  // it inherited, which would move the shared file offset of an open input stream
  FILE *fp = strcmp(argv[2], "-") == 0 ? stdin : fopen(argv[2], "r");
  if (!fp) {
    fprintf(stderr, "probe: cannot open %s\n", argv[2]);
    return 2;
  }
  std::vector<Toks> lines;
  std::string cur;
  int ch;
  while ((ch = fgetc(fp)) != EOF) {
    if (ch == '\n') {
      Toks t;
      size_t i = 0;
      while (i < cur.size()) {
        while (i < cur.size() && (cur[i] == ' ' || cur[i] == '\t')) i++;
        size_t j = i;
        while (j < cur.size() && cur[j] != ' ' && cur[j] != '\t') j++;
        if (j > i) t.push_back(cur.substr(i, j - i));
        i = j;
      }
      lines.push_back(t);
      cur.clear();
    }
    else
      cur.push_back((char)ch);
  }
  if (fp != stdin) fclose(fp);
  make_fixture();
  for (const Toks &t : lines) {
    if (t.empty()) {
      printf("\n");
      continue;
    }
    printf("%s\n", run_line(t).c_str());
    fflush(stdout);
  }
  // the fixture removed after the last call (its unreadable file and read-only folder included): the
  // working folder is left as it was found
  if (chdir("..") != 0) bad("cannot leave fx");
  chmod("fx/ro", 0700);
  nftw("fx", rm_entry, 16, FTW_DEPTH | FTW_PHYS);
  return 0;
}
