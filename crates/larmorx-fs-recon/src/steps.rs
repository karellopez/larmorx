// SPDX-License-Identifier: Apache-2.0
//! The steps that a flag turns on or off, and the groups of them (`specs/recon-all.md` §2, §8, §9; which flag turns on what was seen in
//! FreeSurfer's own runs with `-dontrun`).

/// A step of the analysis, in the order in which they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Step {
    MotionCor,
    Deface,
    Talairach,
    TalCheck,
    NuCorrect,
    Normalization,
    SkullStrip,
    GcaReg,
    CaNorm,
    CaReg,
    RmNeck,
    SkullLta,
    CaLabel,
    CcSeg,
    AsegMerge,
    Normalization2,
    MaskBfs,
    Segmentation,
    Fill,
    Tessellate,
    Smooth1,
    Inflate1,
    QSphere,
    Fix,
    AutoDetect,
    StopMask,
    WhitePreaparc,
    CortexLabel,
    Smooth2,
    Inflate2,
    CurvHK,
    Sphere,
    SurfReg,
    JacobianWhite,
    JacobianDist0,
    AvgCurv,
    CortParc,
    White,
    Pial,
    CurvStats,
    CortRibbon,
    CortParc2,
    CortParc3,
    PctSurfCon,
    HypoRelabel,
    Apas2Aseg,
    Aparc2Aseg,
    WmParc,
    ParcStats,
    ParcStats2,
    ParcStats3,
    SegStats,
    AparcAsegStats,
    BaLabels,
    LabelV1,
    ExvivoEcAvg,
    Lgi,
    Qcache,
    VnoCheck,
    Subfields,
}

use Step::{
    Aparc2Aseg, AparcAsegStats, Apas2Aseg, AsegMerge, AutoDetect, AvgCurv, BaLabels, CaLabel,
    CaNorm, CaReg, CcSeg, CortParc, CortParc2, CortParc3, CortRibbon, CortexLabel, CurvHK,
    CurvStats, Deface, ExvivoEcAvg, Fill, Fix, GcaReg, HypoRelabel, Inflate1, Inflate2,
    JacobianDist0, JacobianWhite, LabelV1, Lgi, MaskBfs, MotionCor, Normalization, Normalization2,
    NuCorrect, ParcStats, ParcStats2, ParcStats3, PctSurfCon, Pial, QSphere, Qcache, RmNeck,
    SegStats, Segmentation, SkullLta, SkullStrip, Smooth1, Smooth2, Sphere, Subfields, SurfReg,
    TalCheck, Talairach, Tessellate, VnoCheck, White, WhitePreaparc, WmParc,
};

/// A set of steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Steps(u64);

impl Steps {
    pub fn of(steps: &[Step]) -> Steps {
        let mut set = Steps::default();
        steps.iter().for_each(|&s| set.put(s, true));
        set
    }

    pub fn has(self, step: Step) -> bool {
        self.0 >> step as u32 & 1 == 1
    }

    pub fn put(&mut self, step: Step, on: bool) {
        let bit = 1 << step as u32;
        self.0 = if on { self.0 | bit } else { self.0 & !bit };
    }

    pub fn with(&mut self, others: Steps) {
        self.0 |= others.0;
    }

    pub fn without(&mut self, others: Steps) {
        self.0 &= !others.0;
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

/// The flags of single steps, without their dash (`-<flag>`, `-no<flag>`), and what they turn on or off.
pub(crate) const SINGLE: &[(&str, &[Step])] = &[
    ("motioncor", &[MotionCor]),
    ("mc", &[MotionCor]),
    ("deface", &[Deface]),
    ("nuintensitycor", &[NuCorrect]),
    ("normalization", &[Normalization]),
    ("skullstrip", &[SkullStrip]),
    ("gcareg", &[GcaReg]),
    ("canorm", &[CaNorm]),
    ("careg", &[CaReg]),
    ("rmneck", &[RmNeck]),
    ("skull-lta", &[SkullLta]),
    ("calabel", &[CaLabel]),
    ("normalization2", &[Normalization2]),
    ("maskbfs", &[MaskBfs]),
    ("segmentation", &[Segmentation]),
    ("fill", &[Fill]),
    ("tessellate", &[Tessellate]),
    ("smooth1", &[Smooth1]),
    ("inflate1", &[Inflate1]),
    ("qsphere", &[QSphere]),
    ("fix", &[Fix]),
    ("smooth2", &[Smooth2]),
    ("inflate2", &[Inflate2]),
    ("curvHK", &[CurvHK]),
    ("curvstats", &[CurvStats]),
    ("sphere", &[Sphere]),
    ("surfreg", &[SurfReg]),
    ("jacobian_white", &[JacobianWhite]),
    ("jacobian_dist0", &[JacobianDist0]),
    ("avgcurv", &[AvgCurv]),
    ("cortparc", &[CortParc]),
    ("cortparc2", &[CortParc2]),
    ("cortparc3", &[CortParc3]),
    ("parcstats", &[ParcStats]),
    ("parcstats2", &[ParcStats2]),
    ("parcstats3", &[ParcStats3]),
    ("cortribbon", &[CortRibbon]),
    ("pctsurfcon", &[PctSurfCon]),
    ("hyporelabel", &[HypoRelabel]),
    ("aparc2aseg", &[Aparc2Aseg]),
    ("apas2aseg", &[Apas2Aseg]),
    ("segstats", &[SegStats]),
    ("wmparc", &[WmParc]),
    ("balabels", &[BaLabels]),
    ("ba-labels", &[BaLabels]),
    ("ba_labels", &[BaLabels]),
    ("label-exvivo-ec-avg", &[ExvivoEcAvg]),
    ("label_exvivo_ec_avg", &[ExvivoEcAvg]),
    ("label-exvivo-EC-avg", &[ExvivoEcAvg]),
    ("label_exvivo_EC_avg", &[ExvivoEcAvg]),
    ("label_ba", &[BaLabels]),
    ("label_BA", &[BaLabels]),
    ("nu_correct", &[NuCorrect]),
    ("segment", &[Segmentation]),
    ("tess", &[Tessellate]),
];

/// The flags of single steps that are turned off with `-no-<flag>`.
pub(crate) const DASHED: &[(&str, &[Step])] = &[
    ("autodetgwstats", &[AutoDetect]),
    ("white-preaparc", &[WhitePreaparc]),
    ("cortex-label", &[CortexLabel]),
    ("ccseg", &[CcSeg]),
    ("asegmerge", &[AsegMerge]),
    ("aparc+aseg-stats", &[AparcAsegStats]),
    ("label-exvivo-ec-avg", &[ExvivoEcAvg]),
    ("tal-check", &[TalCheck]),
    ("talairach-check", &[TalCheck]),
    ("talcheck", &[TalCheck]),
    ("white.preaparc", &[WhitePreaparc]),
    ("ba-labels", &[BaLabels]),
    ("pctsurfcon", &[PctSurfCon]),
];

/// The flags that only turn on.
pub(crate) const ON: &[(&str, &[Step])] = &[
    ("label-v1", &[LabelV1]),
    ("label_v1", &[LabelV1]),
    ("label_V1", &[LabelV1]),
    ("label-V1", &[LabelV1]),
    ("lgi", &[Lgi]),
    ("lGI", &[Lgi]),
    ("localGI", &[Lgi]),
    ("qcache", &[Qcache]),
    ("vno-check", &[VnoCheck]),
    ("vno_check", &[VnoCheck]),
    ("vno_match_check", &[VnoCheck]),
    ("canorm-usecps", &[CaNorm]),
    ("nuintensitycor-3T", &[NuCorrect]),
    ("nuintensitycor-3t", &[NuCorrect]),
    ("nuintensitycor-mask", &[NuCorrect]),
    ("nuintensitycor-nomask", &[NuCorrect]),
    ("fix-diag-only", &[Fix]),
    ("fix-with-ga-errflag", &[Fix]),
    ("pial-noaparc", &[Pial]),
    ("pial_noaparc", &[Pial]),
    ("robust-motioncor", &[MotionCor]),
    ("motioncor-robust", &[MotionCor]),
    ("subfields", &[Subfields]),
];

/// The segmentation that comes from the atlas (the callosum and the merge follow the labelling).
const SUBCORTICAL: &[Step] = &[GcaReg, CaNorm, CaReg, CaLabel];
/// What goes with it when it is turned off, and what its groups leave out.
pub(crate) const NO_SUBCORTICAL: &[Step] =
    &[GcaReg, CaNorm, CaReg, CaLabel, RmNeck, SkullLta, SegStats];
const LESS: &[Step] = &[RmNeck, SkullLta, SegStats];
/// `-noaseg` turns these off as well.
pub(crate) const NO_ASEG: &[Step] = &[CortRibbon, Apas2Aseg, Aparc2Aseg, WmParc];

const FIRST: &[Step] = &[
    MotionCor,
    Talairach,
    TalCheck,
    NuCorrect,
    Normalization,
    SkullStrip,
];
const VOLUMES: &[Step] = &[Normalization2, MaskBfs, Segmentation, Fill];
const TO_INFLATE1: &[Step] = &[Tessellate, Smooth1, Inflate1];
const TO_WHITE: &[Step] = &[QSphere, Fix];
const FROM_WHITE: &[Step] = &[
    AutoDetect,
    WhitePreaparc,
    CortexLabel,
    Smooth2,
    Inflate2,
    CurvHK,
];
const THIRD: &[Step] = &[
    Sphere,
    SurfReg,
    JacobianWhite,
    AvgCurv,
    CortParc,
    White,
    Pial,
    CurvStats,
    CortRibbon,
    CortParc2,
    CortParc3,
    PctSurfCon,
    HypoRelabel,
    Apas2Aseg,
    Aparc2Aseg,
    WmParc,
    ParcStats,
    ParcStats2,
    ParcStats3,
    SegStats,
    BaLabels,
];

/// What follows the outer surface.
const TO_TABLES: &[Step] = &[
    CurvStats,
    CortRibbon,
    CortParc2,
    CortParc3,
    PctSurfCon,
    HypoRelabel,
    Apas2Aseg,
    Aparc2Aseg,
    WmParc,
    ParcStats,
    ParcStats2,
    ParcStats3,
    SegStats,
    BaLabels,
];

/// The groups: what each turns on, and what it turns off.
pub(crate) type Group = (&'static str, &'static [&'static [Step]], &'static [Step]);
pub(crate) const GROUPS: &[Group] = &[
    (
        "all",
        &[
            FIRST,
            SUBCORTICAL,
            VOLUMES,
            TO_INFLATE1,
            TO_WHITE,
            FROM_WHITE,
            THIRD,
        ],
        &[RmNeck, SkullLta],
    ),
    (
        "autorecon-all",
        &[
            FIRST,
            SUBCORTICAL,
            VOLUMES,
            TO_INFLATE1,
            TO_WHITE,
            FROM_WHITE,
            THIRD,
        ],
        &[RmNeck, SkullLta],
    ),
    ("autorecon1", &[FIRST], &[]),
    (
        "autorecon2",
        &[SUBCORTICAL, VOLUMES, TO_INFLATE1, TO_WHITE, FROM_WHITE],
        LESS,
    ),
    ("autorecon2-volonly", &[SUBCORTICAL, VOLUMES], LESS),
    (
        "autorecon2-perhemi",
        &[TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    (
        "surfonly",
        &[TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    (
        "surfsonly",
        &[TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    ("surf", &[TO_INFLATE1, TO_WHITE, FROM_WHITE], &[SegStats]),
    ("surfs", &[TO_INFLATE1, TO_WHITE, FROM_WHITE], &[SegStats]),
    (
        "autorecon2-synthseg",
        &[&[AsegMerge], VOLUMES, TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    (
        "autorecon2-samseg",
        &[&[AsegMerge], VOLUMES, TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    ("autorecon-bfs", &[&[MaskBfs], FROM_WHITE, THIRD], &[]),
    (
        "autorecon2-noaseg",
        &[VOLUMES, TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    (
        "autorecon2-inflate1",
        &[SUBCORTICAL, VOLUMES, TO_INFLATE1],
        LESS,
    ),
    (
        "autorecon2-cp",
        &[VOLUMES, TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    (
        "autorecon2-wm",
        &[&[MaskBfs, Fill], TO_INFLATE1, TO_WHITE, FROM_WHITE],
        &[SegStats],
    ),
    ("autorecon3", &[THIRD], &[]),
    ("autorecon-pial", &[&[MaskBfs], FROM_WHITE, THIRD], &[]),
    ("autorecon3-T2pial", &[TO_TABLES], &[]),
    ("T2pial-only", &[TO_TABLES], &[]),
    ("subcortseg", &[SUBCORTICAL], LESS),
    ("whitesurfs", &[&[White]], &[]),
    ("white", &[&[White]], &[]),
    ("pialsurfs", &[&[Pial]], &[]),
    ("pial", &[&[Pial]], &[]),
    ("finalsurfs", &[&[White]], &[Pial]),
    ("nosubcortseg", &[], NO_SUBCORTICAL),
    ("nowhite", &[], &[White]),
    ("nowhitesurfs", &[], &[White]),
    ("nopial", &[], &[Pial]),
    ("nopialsurfs", &[], &[Pial]),
    ("nofinalsurfs", &[], &[White, Pial]),
    ("notalairach", &[], &[Talairach, TalCheck]),
    ("no-talairach", &[], &[Talairach, TalCheck]),
    ("notal-check", &[], &[TalCheck]),
    ("notalcheck", &[], &[TalCheck]),
];

/// `-autorecon-hemi <h>`: what it turns on and off.
pub(crate) const ONE_SIDE: (&[&[Step]], &[Step]) = (
    &[
        TO_INFLATE1,
        TO_WHITE,
        FROM_WHITE,
        &[
            Sphere,
            SurfReg,
            JacobianWhite,
            AvgCurv,
            CortParc,
            White,
            Pial,
            CurvStats,
            CortParc2,
            CortParc3,
            PctSurfCon,
            HypoRelabel,
            ParcStats,
            ParcStats2,
            ParcStats3,
            BaLabels,
        ],
    ],
    &[SegStats, CortRibbon, Apas2Aseg, Aparc2Aseg, WmParc],
);
