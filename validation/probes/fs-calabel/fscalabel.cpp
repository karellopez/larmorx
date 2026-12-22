// SPDX-License-Identifier: Apache-2.0
// mri_ca_label's probe (track A relay 79): FreeSurfer 8.2.0's mri_ca_label.cpp compiled into the
// probe unchanged, from the source tree (build.sh: its main renamed), linked with the unit oracle's
// libutils as the official programs are, so that its own file-local functions and the atlas
// functions it calls run one at a time on the program's own inputs.
// CLOSED TO FREESURFER CLEAN-ROOM IMPLEMENTERS: it names FreeSurfer's functions and follows
// mri_ca_label's main() step by step (running it is a black-box run of FreeSurfer's code).
//
//     fscalabel <input> <gca> <transform|none> <op> ...
//
// The set-up is main()'s: setRandomSeed(-1), the atlas read, the input read into a one-frame volume of
// its type, the transform read and inverted (none: the identity voxel transform). Then each op:
//
//   mean <n>           GCAmeanFilterConditionalDensities(gca, n)            (main does it before the input)
//   regcov <r>         GCAregularizeCovariance(gca, r)                      (main: before the transform)
//   fixsing            GCAfixSingularCovarianceMatrices
//   label              GCAlabel into the labels volume (made by the first call; the independent
//                      posterior is a copy of the first)
//   loadseg <file>     the labels volume read from a file (MRIread; its type kept)
//   int                the labels volume made an int volume (as GCAlabel's own)
//   renorm <base>      GCAcomputeRenormalizationWithAlignment then GCAseqRenormalizeWithAlignment
//                      (writes <base>.label_intensities.txt)
//   regmean <r>        GCAregularizeConditionalDensities(gca, r)
//   relabel <t> <w>    GCArelabelUnlikely with the prior threshold t and half window w
//   mark <mrf>         prints how many voxels GCAisPossible(use_mrf) refuses and the hash of
//                      GCAmarkImpossible's volume (mrf 1 only)
//   cortex | hippo | amyg   GCArelabel_cortical_gray_and_white, edit_hippocampus, edit_amygdala
//   prior <p>          mri_ca_label's PRIOR_FACTOR
//   post               GCAgibbsImageLogPosterior(PRIOR_FACTOR)'s bits
//   probs              the hash of GCAlabelProbabilities' volume (NULL destination)
//   gibbs <max_iter>   GCAreclassifyUsingGibbsPriors(PRIOR_FACTOR, PRIOR_FACTOR), nothing fixed
//   anneal <max_iter>  GCAanneal
//   topo <d> <v1> <v2> GCAconstrainLabelTopology
//   lik | topn <k>     the hash of GCAcomputeLikelihoodImage, GCAcomputeTopNProbabilities (every frame)
//   wmsaprob | wmsa    GCAsampleToVolWMSAprob's hash, GCAlabelWMandWMSAs
//   nowmsa             GCAremoveWMSA
//   expandvent <l> | expandcortex | expandinto <l>   GCAexpandVentricle, GCAexpandCortex, GCAexpandLabelIntoWM
//   bigvent            MRIexpandVentricles(10)
//   fcd                gcaCheckForFCDs
//   putctx <topo>      insert_wm_bet_putctx (no point set)
//   ventfix <n> <nmax> <topo>   VentFix::fixasegps("4,43", 0.5)
//   insert <seg> <zero|-1> <index,...>   MRIinsertFromSeg
//   wmseg <wm> <fixed> insert_wm_segmentation; the fixed volume's hash
//   tl <gca>           insert_thin_temporal_white_matter
//   normpd             GCAnormalizePD
//   hash               `labels <hash>` (FNV-1a 64 of the int labels, x fastest, y, z) and their type
//   gcahash            `gca <hash>`: every class's means and covariances, every prior
//   inhash             the inputs' hash (every frame)
//   write <file>       MRIwrite of the labels
//
// `t <op> <seconds>` lines (standard error) give each op's time. Doubles printed as bits in hex.
#define main fs_program_main
#include "mri_ca_label.cpp"
#undef main

#include <chrono>
#include <cinttypes>
#include <cstdint>

namespace {

[[noreturn]] void fail(const char *what)
{
  fprintf(stderr, "fscalabel: %s\n", what);
  exit(2);
}

struct Fnv {
  uint64_t h = 0xcbf29ce484222325ULL;
  void add(const void *p, size_t n)
  {
    const unsigned char *b = (const unsigned char *)p;
    for (size_t k = 0; k < n; k++) {
      h ^= b[k];
      h *= 0x100000001b3ULL;
    }
  }
};

uint64_t fnv_mri(const MRI *mri)
{
  Fnv f;
  for (int n = 0; n < mri->nframes; n++)
    for (int z = 0; z < mri->depth; z++)
      for (int y = 0; y < mri->height; y++)
        for (int x = 0; x < mri->width; x++) {
          float v = MRIgetVoxVal(mri, x, y, z, n);
          f.add(&v, 4);
        }
  return f.h;
}

uint64_t bits(double d)
{
  uint64_t u;
  memcpy(&u, &d, 8);
  return u;
}

uint64_t fnv_gca(const GCA *gca)
{
  Fnv f;
  int nc = (gca->ninputs * (gca->ninputs + 1)) / 2;
  for (int x = 0; x < gca->node_width; x++)
    for (int y = 0; y < gca->node_height; y++)
      for (int z = 0; z < gca->node_depth; z++) {
        const GCA_NODE *gcan = &gca->nodes[x][y][z];
        for (int n = 0; n < gcan->nlabels; n++) {
          f.add(gcan->gcs[n].means, 4 * gca->ninputs);
          f.add(gcan->gcs[n].covars, 4 * nc);
        }
      }
  for (int x = 0; x < gca->prior_width; x++)
    for (int y = 0; y < gca->prior_height; y++)
      for (int z = 0; z < gca->prior_depth; z++) {
        const GCA_PRIOR *gcap = &gca->priors[x][y][z];
        for (int n = 0; n < gcap->nlabels; n++) f.add(&gcap->priors[n], 4);
      }
  return f.h;
}

}  // namespace

int main(int argc, char *argv[])
{
  if (argc < 4) fail("fscalabel <input> <gca> <transform|none> <op> ...");
  Progname = "mri_ca_label";
  setRandomSeed(-1L);
  ErrorInit(NULL, NULL, NULL);
  DiagInit(NULL, NULL, NULL);
  GCA *gca = GCAread(argv[2]);
  if (!gca) fail("no atlas");
  MRI *mri_tmp = MRIread(argv[1]);
  if (!mri_tmp) fail("no input");
  MRI *mri_inputs = MRIallocSequence(mri_tmp->width, mri_tmp->height, mri_tmp->depth, mri_tmp->type, mri_tmp->nframes);
  MRIcopyHeader(mri_tmp, mri_inputs);
  for (int f = 0; f < mri_tmp->nframes; f++) MRIcopyFrame(mri_tmp, mri_inputs, f, f);
  MRIfree(&mri_tmp);
  TRANSFORM *transform;
  if (strcmp(argv[3], "none")) {
    transform = TransformRead(argv[3]);
    if (!transform) fail("no transform");
    TransformInvert(transform, mri_inputs);
  }
  else
    transform = TransformAlloc(LINEAR_VOX_TO_VOX, NULL);
  MRI *lab = NULL, *ind = NULL;
  int i = 4;
  auto arg = [&]() -> const char * {
    if (i >= argc) fail("an op without its values");
    return argv[i++];
  };
  while (i < argc) {
    std::string op = argv[i++];
    auto t0 = std::chrono::steady_clock::now();
    if (op == "mean") GCAmeanFilterConditionalDensities(gca, atof(arg()));
    else if (op == "regcov") GCAregularizeCovariance(gca, atof(arg()));
    else if (op == "fixsing") GCAfixSingularCovarianceMatrices(gca);
    else if (op == "label") {
      if (!lab) {
        lab = GCAlabel(mri_inputs, gca, NULL, transform);
        ind = MRIcopy(lab, NULL);
      }
      else
        GCAlabel(mri_inputs, gca, lab, transform);
    }
    else if (op == "loadseg") {
      lab = MRIread(arg());
      if (!lab) fail("no segmentation");
    }
    else if (op == "int") {
      MRI *m = MRIalloc(lab->width, lab->height, lab->depth, MRI_INT);
      MRIcopyHeader(lab, m);
      for (int x = 0; x < lab->width; x++)
        for (int y = 0; y < lab->height; y++)
          for (int z = 0; z < lab->depth; z++) MRIsetVoxVal(m, x, y, z, 0, MRIgetVoxVal(lab, x, y, z, 0));
      MRIfree(&lab);
      lab = m;
    }
    else if (op == "renorm") {
      static float label_scales[MAX_CMA_LABELS], label_offsets[MAX_CMA_LABELS], label_peaks[MAX_CMA_LABELS];
      static int label_computed[MAX_CMA_LABELS];
      const char *base = arg();
      GCAcomputeRenormalizationWithAlignment(gca, mri_inputs, transform, NULL, base, NULL, 0, label_scales,
                                             label_offsets, label_peaks, label_computed);
      GCAseqRenormalizeWithAlignment(gca, mri_inputs, transform, NULL, base, NULL, 0, label_scales, label_offsets,
                                     label_peaks, label_computed);
    }
    else if (op == "regmean") GCAregularizeConditionalDensities(gca, atof(arg()));
    else if (op == "relabel") {
      double t = atof(arg());
      int w = atoi(arg());
      GCArelabelUnlikely(gca, mri_inputs, transform, lab, lab, ind, t, w);
    }
    else if (op == "mark") {
      int mrf = atoi(arg());
      long n = 0;
      for (int x = 0; x < lab->width; x++)
        for (int y = 0; y < lab->height; y++)
          for (int z = 0; z < lab->depth; z++)
            n += GCAisPossible(gca, lab, (int)MRIgetVoxVal(lab, x, y, z, 0), transform, x, y, z, mrf) == 0;
      printf("impossible %d %ld\n", mrf, n);
      if (mrf) {
        MRI *m = GCAmarkImpossible(gca, lab, NULL, transform);
        printf("mark %016" PRIx64 "\n", fnv_mri(m));
        MRIfree(&m);
      }
    }
    else if (op == "cortex") GCArelabel_cortical_gray_and_white(gca, mri_inputs, lab, lab, transform);
    else if (op == "hippo") edit_hippocampus(mri_inputs, lab, gca, transform, NULL);
    else if (op == "amyg") edit_amygdala(mri_inputs, lab, gca, transform, NULL);
    else if (op == "prior") PRIOR_FACTOR = atof(arg());
    else if (op == "post")
      printf("post %016" PRIx64 "\n", bits(GCAgibbsImageLogPosterior(gca, lab, mri_inputs, transform, PRIOR_FACTOR)));
    else if (op == "probs") {
      MRI *m = GCAlabelProbabilities(mri_inputs, gca, NULL, transform);
      printf("probs %016" PRIx64 "\n", fnv_mri(m));
      MRIfree(&m);
    }
    else if (op == "gibbs")
      GCAreclassifyUsingGibbsPriors(mri_inputs, gca, lab, transform, atoi(arg()), NULL, 0, NULL, PRIOR_FACTOR,
                                    PRIOR_FACTOR);
    else if (op == "anneal") GCAanneal(mri_inputs, gca, lab, transform, atoi(arg()), PRIOR_FACTOR);
    else if (op == "topo") {
      double d = atof(arg()), v1 = atof(arg()), v2 = atof(arg());
      GCAconstrainLabelTopology(gca, mri_inputs, lab, lab, transform, d, v1, v2);
    }
    else if (op == "lik") {
      MRI *m = GCAcomputeLikelihoodImage(gca, mri_inputs, lab, transform);
      printf("lik %016" PRIx64 "\n", fnv_mri(m));
      MRIfree(&m);
    }
    else if (op == "topn") {
      MRI *m = GCAcomputeTopNProbabilities(mri_inputs, gca, lab, NULL, transform, atoi(arg()));
      printf("topn %016" PRIx64 "\n", fnv_mri(m));
      MRIfree(&m);
    }
    else if (op == "wmsaprob") {
      MRI *m = GCAsampleToVolWMSAprob(mri_inputs, gca, transform, NULL);
      printf("wmsaprob %016" PRIx64 "\n", fnv_mri(m));
      MRIfree(&m);
    }
    else if (op == "wmsa") {
      MRI *m = GCAlabelWMandWMSAs(gca, mri_inputs, lab, NULL, transform);
      MRIfree(&lab);
      lab = m;
    }
    else if (op == "nowmsa") GCAremoveWMSA(gca);
    else if (op == "expandvent") GCAexpandVentricle(gca, mri_inputs, lab, lab, transform, atoi(arg()));
    else if (op == "expandcortex") GCAexpandCortex(gca, mri_inputs, lab, lab, transform);
    else if (op == "expandinto") GCAexpandLabelIntoWM(gca, mri_inputs, lab, lab, transform, NULL, atoi(arg()));
    else if (op == "bigvent") MRIexpandVentricles(lab, lab, gca, mri_inputs, 10);
    else if (op == "fcd") gcaCheckForFCDs(lab, lab, gca, transform, mri_inputs);
    else if (op == "putctx") insert_wm_bet_putctx(lab, atoi(arg()), "nofile", lab);
    else if (op == "ventfix") {
      int n = atoi(arg()), nmax = atoi(arg()), topo = atoi(arg());
      char segids[5] = "4,43";
      MRI *m = VentFix::fixasegps(lab, mri_inputs, segids, 0.5, n, nmax, topo);
      MRIfree(&lab);
      lab = m;
    }
    else if (op == "insert") {
      MRI *m = MRIread(arg());
      if (!m) fail("no segmentation to insert");
      int zero = atoi(arg());
      std::vector<int> idx;
      std::string s = arg();
      for (size_t p = 0; p < s.size();) {
        idx.push_back(atoi(s.c_str() + p));
        p = s.find(',', p);
        if (p == std::string::npos) break;
        p++;
      }
      MRIinsertFromSeg(lab, m, idx, zero);
      MRIfree(&m);
    }
    else if (op == "wmseg") {
      MRI *m = MRIread(arg());
      if (!m) fail("no wm");
      MRI *fx = insert_wm_segmentation(lab, m, CMA_PARCELLATION, atoi(arg()), gca, transform);
      printf("fixed %016" PRIx64 "\n", fnv_mri(fx));
      MRIfree(&m);
      MRIfree(&fx);
    }
    else if (op == "tl") {
      GCA *gca_tl = GCAread(arg());
      if (!gca_tl) fail("no temporal lobe atlas");
      insert_thin_temporal_white_matter(mri_inputs, lab, gca_tl, transform, gca);
      GCAfree(&gca_tl);
    }
    else if (op == "normpd") GCAnormalizePD(gca, mri_inputs, transform);
    else if (op == "hash") printf("labels %016" PRIx64 " type %d\n", fnv_mri(lab), lab->type);
    else if (op == "gcahash") printf("gca %016" PRIx64 "\n", fnv_gca(gca));
    else if (op == "inhash") printf("inputs %016" PRIx64 "\n", fnv_mri(mri_inputs));
    else if (op == "write") {
      if (MRIwrite(lab, arg()) != NO_ERROR) fail("cannot write");
    }
    else {
      fprintf(stderr, "fscalabel: unknown op %s\n", op.c_str());
      exit(2);
    }
    fflush(stdout);
    fprintf(stderr, "t %s %.3f\n", op.c_str(),
            std::chrono::duration<double>(std::chrono::steady_clock::now() - t0).count());
  }
  return 0;
}
