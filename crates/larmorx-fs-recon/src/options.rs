// SPDX-License-Identifier: Apache-2.0
//! recon-all's arguments (`specs/recon-all.md` §2): read in order, a later one wins.

use larmorx_core::defects::{FS_1809, FS_1817, FS_1818, FS_1820, FS_2451, FS_2452};
use larmorx_fs_core::files::{last_separator, path_of};
use larmorx_fs_core::{Process, Stop};

use crate::steps::{DASHED, GROUPS, NO_ASEG, NO_SUBCORTICAL, ON, ONE_SIDE, SINGLE, Step, Steps};
use crate::system::{file, last_part, physical, whole};
use crate::words::{Line, text};

/// What a call asks for.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub subject: Option<Vec<u8>>,
    pub subjects: Option<Vec<u8>>,
    pub steps: Steps,
    pub inputs: Line,
    pub t2: Option<Vec<u8>>,
    pub flair: Option<Vec<u8>>,
    pub xmask: Option<Vec<u8>>,
    pub t2pial: bool,
    pub flairpial: bool,
    pub sides: Vec<&'static str>,
    /// The hemispheres that were asked for alone, the later one the one that counts.
    pub only: Vec<&'static str>,
    /// `-autorecon-hemi`: the texts have the hemisphere's name.
    pub own_texts: Option<&'static str>,
    pub threads: Option<Vec<u8>>,
    pub itk_threads: Option<Vec<u8>>,
    pub parallel: bool,
    pub dry: bool,
    pub force: bool,
    /// What is moved to the trash first.
    pub clean: Vec<Clean>,
    pub super_clean: bool,
    pub surface_volume: bool,
    pub show_edits: bool,
    // the texts
    pub log: Option<Vec<u8>>,
    pub status: Option<Vec<u8>>,
    pub done: Option<Vec<u8>>,
    pub notify: Option<Vec<u8>>,
    pub append: bool,
    pub is_running: bool,
    pub versions_only: bool,
    pub term: Line,
    pub restart: Option<Vec<u8>>,
    // the queue of a cluster
    pub sbatch: Option<Vec<u8>>,
    pub sbatch_account: Option<Vec<u8>>,
    pub sbatch_name: Option<Vec<u8>>,
    pub wait_for: Line,
    // the expert options
    pub expert: Option<Vec<u8>>,
    pub experts: Kept,
    // the parameters of recon-config.yaml that have no step of their own
    pub given: Parameters,
    // the image
    pub least: bool,
    pub hires: bool,
    pub conf2hires: bool,
    pub cubic: bool,
    pub cw256: bool,
    pub conform_dc: bool,
    // the Talairach transform
    pub tal_atlas: Option<Vec<u8>>,
    pub young: bool,
    pub three_tesla: bool,
    pub mritotal: bool,
    pub tal_nu: bool,
    pub samseg_reg: bool,
    pub emreg_mask: Option<Vec<u8>>,
    pub emreg_strip: bool,
    pub emreg_aseg: bool,
    // the intensities
    pub nu_iterations: Vec<u8>,
    pub to_bytes: bool,
    pub mprage: bool,
    pub washu: bool,
    pub gradient: Vec<u8>,
    /// `-n` of both, before those of each.
    pub norm3d: Option<Vec<u8>>,
    pub norm1: [Option<Vec<u8>>; 2],
    pub seed_value: Vec<u8>,
    pub averages: Option<Vec<u8>>,
    pub window: Vec<u8>,
    pub folds: Option<Vec<u8>>,
    pub folds_folder: Option<Vec<u8>>,
    pub aseg_base: bool,
    pub no_negative: bool,
    pub dkt2020: bool,
    pub no_cerebellum: bool,
    pub vertex_area: Option<bool>,
    pub norm2: [Option<Vec<u8>>; 2],
    pub seed: bool,
    pub ca_points: bool,
    /// `-flirt-motioncor`: several runs are averaged by FSL's FLIRT.
    pub flirt: bool,
    /// `-usecontrolpoints`: the control points are used, there or not.
    pub points: bool,
    /// `-gcatrain-iter`: the atlas of the registration, and the name in its results.
    pub trained: Option<(Vec<u8>, Vec<u8>)>,
    /// `-sb`: a subject of `xhemireg`, one side in the place of the other.
    pub other_side: bool,
    // the skull
    pub watershed: Watershed,
    pub gcut: bool,
    pub multistrip: bool,
    // the atlases
    pub atlas_folder: Option<Vec<u8>>,
    pub cortex_atlas: Option<Vec<u8>>,
    pub cortex_folder: Option<Vec<u8>>,
    // the registration to the atlas and its labels
    pub ventricles: bool,
    pub renorm: bool,
    pub uncompressed: bool,
    pub align_after: bool,
    pub align: bool,
    pub twm: Option<Vec<u8>>,
    pub tol: Option<Vec<u8>>,
    pub iterations: Option<Vec<u8>>,
    pub hypos: bool,
    // the segmentation
    pub use_aseg: bool,
    /// The volume that the atlas normalizes is there for the steps after it.
    pub normed: bool,
    pub inorm2_aseg: bool,
    pub wm_from_aseg: bool,
    pub wlo: Option<Vec<u8>>,
    pub ghi: Option<Vec<u8>>,
    pub thicken: bool,
    pub seeds: [Option<[Vec<u8>; 3]>; 4],
    pub filled_edit: bool,
    pub genetic: bool,
    pub diagonal_only: bool,
    pub new_fixer: bool,
    // the surfaces and tables
    pub high_myelin: Option<Vec<u8>>,
    pub th3: bool,
    pub cache: Cache,
    // the longitudinal stream
    pub base: Option<Vec<u8>>,
    pub base_points: Line,

    pub base_affine: bool,
    pub base_volume: Option<Vec<u8>>,
    pub long: Option<(Vec<u8>, Vec<u8>)>,
    pub long_samseg: Option<Vec<u8>>,
    pub add_point: bool,
    pub base_control: bool,
    pub base_edits: bool,
    pub fuse: bool,
    pub v8: bool,
    pub check_version: bool,
}

/// What `-clean` and its single flags move away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Clean {
    Seeds,
    Cw256,
    Talairach,
    Lta,
    PreFlood,
    BrainMask,
    Aseg,
    ControlPoints,
    WhiteMatter,
    FinalSurfs,
    T2,
    Flair,
    Experts,
    Filled,
    Inferior,
}

/// What becomes of the expert options of an earlier call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub used: bool,
    pub cleaned: bool,
    pub overwritten: bool,
}

/// The parameters that `rca-config` takes from the command line.
#[derive(Clone, Debug, Default)]
pub(crate) struct Parameters {
    pub gca: Option<Vec<u8>>,
    pub gca_skull: Option<Vec<u8>>,
    pub n3: bool,
    pub skip_nu: bool,
    pub no_n4: bool,
    pub no_denoise: bool,
    pub no_remesh: bool,
    pub decimate: bool,
    pub face_area: Option<Vec<u8>>,
    pub rip_wmsa: bool,
    pub rip_lesion: bool,
    pub first_peak: bool,
    pub no_defects_cortex: bool,
    pub samseg: bool,
    pub synthseg: bool,
    pub cblum: bool,
    pub synthseg_surf: bool,
    pub synthsr: bool,
    pub synthmorph: bool,
    pub topofit: Option<Vec<u8>>,
    pub josa: bool,
    pub gpu: bool,
    pub synthstrip: bool,
    pub base_bfs: bool,
    pub stop_mask: bool,
    pub fix_ento: bool,
    pub fix_ga: bool,
    pub fix_acj: bool,
    pub fix_mca: bool,
    pub fix_vsinus: bool,
    pub skip_done: bool,
    pub gii: bool,
}

/// How `mri_watershed` is asked.
#[derive(Clone, Debug, Default)]
pub(crate) struct Watershed {
    /// The flag of `-watershed`'s value.
    pub mode: Option<&'static str>,
    pub copy: bool,
    pub less: bool,
    pub more: bool,
    pub threshold: Option<Vec<u8>>,
    pub seeds: Vec<[Vec<u8>; 3]>,
    pub atlas: bool,
    pub no_gca: bool,
    pub from_talairach: bool,
}

/// `-qcache`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cache {
    pub measures: Line,
    pub folder: Option<Vec<u8>>,
    pub widths: Line,
    pub target: Option<Vec<u8>>,
    pub everywhere: bool,
}

impl Options {
    fn new() -> Options {
        Options {
            subject: None,
            subjects: None,
            steps: Steps::default(),
            inputs: Vec::new(),
            t2: None,
            flair: None,
            xmask: None,
            t2pial: false,
            flairpial: false,
            sides: vec!["lh", "rh"],
            only: Vec::new(),
            own_texts: None,
            threads: None,
            itk_threads: None,
            parallel: false,
            dry: false,
            force: false,
            clean: Vec::new(),
            super_clean: false,
            surface_volume: false,
            show_edits: false,
            log: None,
            status: None,
            done: None,
            notify: None,
            append: true,
            is_running: true,
            versions_only: false,
            term: Vec::new(),
            restart: None,
            sbatch: None,
            sbatch_account: None,
            sbatch_name: None,
            wait_for: Vec::new(),
            expert: None,
            experts: Kept::default(),
            given: Parameters::default(),
            least: false,
            hires: false,
            conf2hires: false,
            cubic: false,
            cw256: false,
            conform_dc: false,
            tal_atlas: None,
            young: false,
            three_tesla: false,
            mritotal: false,
            tal_nu: false,
            samseg_reg: false,
            emreg_mask: None,
            emreg_strip: true,
            emreg_aseg: true,
            nu_iterations: b"2".to_vec(),
            to_bytes: true,
            mprage: true,
            washu: false,
            gradient: b"1".to_vec(),
            norm3d: None,
            norm1: [None, None],
            seed_value: b"1234".to_vec(),
            averages: None,
            window: b"13".to_vec(),
            folds: None,
            folds_folder: None,
            aseg_base: false,
            no_negative: false,
            dkt2020: false,
            no_cerebellum: false,
            vertex_area: None,
            norm2: [None, None],
            seed: true,
            ca_points: false,
            flirt: false,
            points: false,
            trained: None,
            other_side: false,
            watershed: Watershed::default(),
            gcut: false,
            multistrip: false,
            atlas_folder: None,
            cortex_atlas: None,
            cortex_folder: None,
            ventricles: false,
            renorm: false,
            uncompressed: false,
            align_after: true,
            align: true,
            twm: None,
            tol: None,
            iterations: None,
            hypos: true,
            use_aseg: true,
            normed: true,
            inorm2_aseg: true,
            wm_from_aseg: false,
            wlo: None,
            ghi: None,
            thicken: true,
            seeds: [None, None, None, None],
            filled_edit: true,
            genetic: true,
            diagonal_only: false,
            new_fixer: false,
            high_myelin: None,
            th3: false,
            cache: Cache::default(),
            base: None,
            base_points: Vec::new(),

            base_affine: false,
            base_volume: None,
            long: None,
            long_samseg: None,
            add_point: false,
            base_control: false,
            base_edits: false,
            fuse: true,
            v8: false,
            check_version: true,
        }
    }

    /// One hemisphere alone.
    fn alone(&mut self, side: &'static str) {
        self.sides = vec![side];
        self.only.push(side);
    }

    /// The hemisphere of a call for one.
    pub fn one_side(&self) -> Option<&'static str> {
        (self.sides.len() == 1).then(|| self.sides[0])
    }
}

/// The values after a flag.
struct Values<'a> {
    all: &'a [Vec<u8>],
    rest: std::slice::Iter<'a, Vec<u8>>,
}

impl Values<'_> {
    /// A subject's name.
    fn name(&mut self, p: &mut Process, flag: &[u8]) -> Result<Vec<u8>, Stop> {
        let word = self.one(p, flag)?;
        named(p, &word)
    }

    fn one(&mut self, p: &mut Process, flag: &[u8]) -> Result<Vec<u8>, Stop> {
        match self.rest.next() {
            Some(v) => Ok(v.clone()),
            None => Err(short(p, flag, "one argument")),
        }
    }

    /// A file's whole name.
    fn file(&mut self, p: &mut Process, o: &Options, flag: &[u8]) -> Result<Vec<u8>, Stop> {
        let name = self.one(p, flag)?;
        there(p, o, &name)
    }

    /// A folder's name, whole by default: the script reads it from the folder of each step (FS-1818).
    fn folder(&mut self, p: &mut Process, flag: &[u8]) -> Result<Vec<u8>, Stop> {
        let name = self.one(p, flag)?;
        Ok(from_here(p, name))
    }

    fn two(&mut self, p: &mut Process, flag: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Stop> {
        match (self.rest.next(), self.rest.next()) {
            (Some(a), Some(b)) => Ok((a.clone(), b.clone())),
            _ => Err(short(p, flag, "one argument")),
        }
    }

    fn three(&mut self, p: &mut Process, flag: &[u8]) -> Result<[Vec<u8>; 3], Stop> {
        match (self.rest.next(), self.rest.next(), self.rest.next()) {
            (Some(a), Some(b), Some(c)) => Ok([a.clone(), b.clone(), c.clone()]),
            _ => Err(short(p, flag, "three arguments")),
        }
    }
}

/// The end at a flag without its value.
fn short(p: &mut Process, flag: &[u8], what: &str) -> Stop {
    p.put_out(&text![b"ERROR: flag ", flag, b" requires ", what, b"\n"]);
    Stop::Exit(1)
}

/// How an argument that is no flag ends the call.
pub(crate) enum Unread {
    /// It and all the arguments are told, then the error exit of the subject known by then.
    Flag(Vec<u8>, Option<Vec<u8>>),
    Stop(Stop),
}

impl From<Stop> for Unread {
    fn from(stop: Stop) -> Unread {
        Unread::Stop(stop)
    }
}

/// Reads the arguments.
pub(crate) fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Unread> {
    let mut o = Options::new();
    let mut v = Values {
        all: args,
        rest: args.iter(),
    };
    while let Some(flag) = v.rest.next() {
        if flag == b"-nosubcortseg" {
            o.normed = false;
        }
        match &flag[..] {
            b"-canorm-usecps" => o.ca_points = true,
            b"-flirt-motioncor" | b"-motioncor-flirt" => o.flirt = true,
            b"-robust-motioncor" | b"-motioncor-robust" => o.flirt = false,
            b"-nuintensitycor-3T" | b"-nuintensitycor-3t" => o.three_tesla = true,
            b"-fix-diag-only" => o.diagonal_only = true,
            b"-T2pial-only" | b"-autorecon3-T2pial" => o.t2pial = true,
            b"-cm" => {
                p.put_out(b"INFO: all volumes are conformed to the min voxel size\n");
            }
            b"-hires" | b"-highres" => {
                p.put_out(b"INFO: hi-res volumes are conformed to the min voxel size\n")
            }
            b"-conform-dc" => p.put_out(b"INFO: keeping DC when conforming\n"),
            _ => {}
        }
        if steps(&mut o.steps, flag)
            || switch(&mut o, flag)
            || parameter(p, &mut o.given, flag, &mut v)?
            || valued(p, &mut o, flag, &mut v)?
        {
            continue;
        }
        return Err(Unread::Flag(flag.clone(), o.subject));
    }
    if let Some((atlas, _)) = &o.trained {
        o.given.gca = Some(atlas.clone());
    }
    if o.other_side {
        o.steps.put(Step::AsegMerge, false);
    }
    Ok(o)
}

/// The flags that turn steps on and off.
fn steps(steps: &mut Steps, flag: &[u8]) -> bool {
    let Some(name) = flag.strip_prefix(b"-") else {
        return false;
    };
    if let Some((_, on, off)) = GROUPS.iter().find(|(n, ..)| n.as_bytes() == name) {
        on.iter().for_each(|s| steps.with(Steps::of(s)));
        steps.without(Steps::of(off));
        if name == b"autorecon1" || name == b"all" {
            steps.put(Step::BaseInit, true);
        }
        return true;
    }
    let (single, found) = (|n: &[u8]| find(SINGLE, n), |n: &[u8]| find(DASHED, n));
    if let Some(set) = single(name)
        .or_else(|| found(name))
        .or_else(|| find(ON, name))
    {
        steps.with(Steps::of(set));
        return true;
    }
    if name == b"talairach" {
        steps.put(Step::Talairach, true);
        return true;
    }
    let off = name.strip_prefix(b"no-").and_then(found);
    if let Some(set) = off.or_else(|| name.strip_prefix(b"no").and_then(single)) {
        steps.without(Steps::of(set));
        return true;
    }
    if name == b"noautodetgwstats" || name == b"nowhite-preaparc" {
        let step = if name.starts_with(b"noauto") {
            Step::AutoDetect
        } else {
            Step::WhitePreaparc
        };
        steps.put(step, false);
        return true;
    }
    false
}

fn find(table: &[(&str, &'static [Step])], name: &[u8]) -> Option<&'static [Step]> {
    table
        .iter()
        .find(|(n, _)| n.as_bytes() == name)
        .map(|(_, s)| *s)
}

/// The flags without a value.
fn switch(o: &mut Options, flag: &[u8]) -> bool {
    match flag {
        b"-noaseg" => {
            o.steps.without(Steps::of(NO_SUBCORTICAL));
            o.steps.without(Steps::of(NO_ASEG));
            o.use_aseg = false;
            o.inorm2_aseg = false;
            o.normed = false;
        }
        b"-no-use-aseg" => o.use_aseg = false,
        b"-use-aseg" => o.use_aseg = true,
        b"-noaseg-inorm2" => o.inorm2_aseg = false,
        b"-T2pial" | b"-t2pial" => o.t2pial = true,
        b"-noT2pial" | b"-no-T2pial" | b"-no-t2pial" => o.t2pial = false,
        b"-FLAIRpial" | b"-flairpial" => o.flairpial = true,
        b"-noFLAIRpial" | b"-no-FLAIRpial" | b"-no-flairpial" => o.flairpial = false,

        b"-lh" | b"-lh-only" => o.alone("lh"),
        b"-rh" | b"-rh-only" => o.alone("rh"),
        b"-parallel" => o.parallel = true,
        b"-dontrun" => o.dry = true,
        b"-force-update" => o.force = true,
        b"-clean" => o.clean = ALL.to_vec(),
        b"-clean-seed" => o.clean.push(Clean::Seeds),
        b"-clean-cw256" => o.clean.push(Clean::Cw256),
        b"-clean-tal" => o.clean.push(Clean::Talairach),
        b"-clean-lta" => o.clean.push(Clean::Lta),
        b"-clean-pfh" => o.clean.push(Clean::PreFlood),
        b"-clean-bm" => o.clean.push(Clean::BrainMask),
        b"-clean-aseg" => o.clean.push(Clean::Aseg),
        b"-clean-cp" => o.clean.push(Clean::ControlPoints),
        b"-clean-wm" => o.clean.push(Clean::WhiteMatter),
        b"-clean-bfse" => o.clean.push(Clean::FinalSurfs),
        b"-clean-T2" => o.clean.push(Clean::T2),
        b"-clean-FLAIR" => o.clean.push(Clean::Flair),
        b"-clean-xopts" => o.clean.push(Clean::Experts),
        b"-superclean" => o.super_clean = true,
        b"-show-edits" => o.show_edits = true,
        b"-noappend" => o.append = false,
        b"-noappendlog" | b"-noappendstatus" => o.append = false,
        b"-no-isrunning" | b"-noisrunning" => o.is_running = false,
        b"-nolog" => o.log = Some(b"/dev/null".to_vec()),
        b"-no-sbatch" => o.sbatch = None,
        b"-onlyversions" => o.versions_only = true,
        b"-xopts-use" => o.experts.used = true,
        b"-xopts-clean" => o.experts.cleaned = true,
        b"-xopts-overwrite" => o.experts.overwritten = true,
        b"-cm" => o.least = true,
        b"-hires" => (o.least, o.hires, o.given.decimate) = (true, true, true),
        b"-conf2hires" => {
            (o.conf2hires, o.hires, o.least, o.cubic) = (true, false, false, false);
            o.steps.put(Step::Pial, false);
        }
        b"-cubic" => o.cubic = true,
        b"-nocubic" | b"-no-cubic" => o.cubic = false,
        b"-cw256" => o.cw256 = true,
        b"-conform-dc" => o.conform_dc = true,
        b"-3T" => (o.three_tesla, o.young) = (true, true),
        b"-schwartzya3t-atlas" => o.young = true,
        b"-use-mritotal" => o.mritotal = true,
        b"-talairach-nu" => {
            o.steps.put(Step::Talairach, true);
            o.tal_nu = true;
        }
        b"-samseg-reg" => o.samseg_reg = true,
        b"-emreg" => (o.emreg_strip, o.emreg_aseg) = (true, true),
        b"-no-emreg" => (o.emreg_strip, o.emreg_aseg) = (false, false),
        b"-emreg-strip" => o.emreg_strip = true,
        b"-no-emreg-strip" => o.emreg_strip = false,
        b"-emreg-aseg" => o.emreg_aseg = true,
        b"-no-emreg-aseg" => o.emreg_aseg = false,
        b"-numakeuchar" => o.to_bytes = true,
        b"-no-numakeuchar" | b"-nonumakeuchar" => o.to_bytes = false,
        b"-mprage" => o.mprage = true,
        b"-no-mprage" => o.mprage = false,
        b"-washu_mprage" => o.washu = true,
        b"-randomness" => o.seed = false,
        b"-norandomness" => o.seed = true,
        b"-highres" => (o.least, o.hires, o.given.decimate) = (true, true, true),
        b"-3t" => (o.three_tesla, o.young) = (true, true),
        b"-asegbase" => o.aseg_base = true,
        b"-noasegbase" => o.aseg_base = false,
        b"-wscopy" => o.watershed.copy = true,
        b"-noneg" => o.no_negative = true,
        b"-use-old-fixer" => o.new_fixer = false,
        b"-dkt2020" => o.dkt2020 = true,
        b"-no-cerebellum" | b"-nocerebellum" => o.no_cerebellum = true,
        b"-usecontrolpoints" => o.points = true,
        b"-use-concat-lta-tal"
        | b"-svinitinflated"
        | b"-nosvinitinflated"
        | b"-verbose"
        | b"-chunk"
        | b"-fix_mtl"
        | b"-fix-mtl"
        | b"-nofix_mtl"
        | b"-nofix-mtl"
        | b"-no-fix-mtl" => {}
        b"-fixvertexarea" => o.vertex_area = Some(true),
        b"-nofixvertexarea" => o.vertex_area = Some(false),
        b"-clean-twm" => o.clean.push(Clean::Inferior),
        b"-clean-filled" => o.clean.push(Clean::Filled),
        b"-clean-cpwm" | b"-clean-wmcp" => {
            o.clean.extend([Clean::ControlPoints, Clean::WhiteMatter])
        }
        b"-super-clean" => o.super_clean = true,
        b"-wsless" => o.watershed.less = true,
        b"-wsmore" => o.watershed.more = true,
        b"-wsatlas" => o.watershed.atlas = true,
        b"-no-wsatlas" => o.watershed.atlas = false,
        b"-no-wsgcaatlas" | b"-nowsgcaatlas" => o.watershed.no_gca = true,
        b"-wsgcaatlas" => o.watershed.no_gca = false,
        b"-wstalxfm" => o.watershed.from_talairach = true,
        b"-no-wstalxfm" => o.watershed.from_talairach = false,
        b"-gcut" => o.gcut = true,
        b"-nogcut" | b"-no-gcut" => o.gcut = false,
        b"-multistrip" => {
            o.clean.push(Clean::PreFlood);
            o.steps.put(Step::SkullStrip, true);
            o.multistrip = true;
        }
        b"-nomultistrip" => o.multistrip = false,
        b"-bigventricles" => o.ventricles = true,
        b"-nobigventricles" => o.ventricles = false,
        b"-secondpassrenorm" => o.renorm = true,
        b"-uncompress" => o.uncompressed = true,
        b"-ca-align-after" => o.align_after = true,
        b"-no-ca-align-after" => o.align_after = false,
        b"-ca-align" => o.align = true,
        b"-no-ca-align" => o.align = false,
        b"-nowmsa" => o.hypos = false,
        b"-wmseg-from-aseg" => {
            o.steps.put(Step::Segmentation, true);
            o.wm_from_aseg = true;
        }
        b"-no-wmseg-from-aseg" => o.wm_from_aseg = false,
        b"-nothicken" => o.thicken = false,
        b"-allow-filled-edit" => o.filled_edit = true,
        b"-no-allow-filled-edit" => o.filled_edit = false,
        b"-fix-with-ga" => o.genetic = true,
        b"-no-fix-with-ga" => o.genetic = false,
        b"-fix-diag-only" => o.diagonal_only = true,
        b"-use-new-fixer" => o.new_fixer = true,
        b"-th3" => o.th3 = true,
        b"-no-th3" => o.th3 = false,
        b"-smooth-cortex-only" => o.cache.everywhere = false,
        b"-no-smooth-cortex-only" => o.cache.everywhere = true,
        b"-base-init" => o.steps.put(Step::BaseInit, true),
        b"-nobase-init" => o.steps.put(Step::BaseInit, false),
        b"-addtp" => o.add_point = true,
        b"-uselongbasectrlvol" => o.base_control = true,
        b"-uselongbasewmedits" => o.base_edits = true,
        b"-asegfusion" => o.fuse = true,
        b"-noasegfusion" => o.fuse = false,
        b"-v8" => o.v8 = true,
        b"-no-v8" => o.v8 = false,
        b"-fs-check-version" | b"-version-check" => o.check_version = true,
        b"-nofs-check-version" | b"-no-fs-check-version" | b"-no-version-check" => {
            o.check_version = false
        }
        // (they say nothing about the steps)
        b"-surfvolume" => o.surface_volume = true,
        b"-allowcoredump" | b"-time" | b"-notime" => {}
        _ => return false,
    }
    true
}

pub(crate) const ALL: [Clean; 13] = [
    Clean::Seeds,
    Clean::Cw256,
    Clean::Talairach,
    Clean::Lta,
    Clean::PreFlood,
    Clean::BrainMask,
    Clean::Aseg,
    Clean::WhiteMatter,
    Clean::Filled,
    Clean::ControlPoints,
    Clean::Inferior,
    Clean::FinalSurfs,
    Clean::Experts,
];

/// The parameters of `recon-config.yaml`.
fn parameter(
    p: &mut Process,
    g: &mut Parameters,
    flag: &[u8],
    v: &mut Values,
) -> Result<bool, Stop> {
    match flag {
        b"-gca" => g.gca = Some(v.one(p, flag)?),
        b"-gca-skull" => g.gca_skull = Some(v.one(p, flag)?),
        b"-ants-n3" => g.n3 = true,
        b"-skip-nu-intensity-cor" => g.skip_nu = true,
        b"-no-ants-n4" => g.no_n4 = true,
        b"-no-ants-denoise" => g.no_denoise = true,
        b"-no-remesh" | b"-noremesh" => g.no_remesh = true,
        b"-decimate" => g.decimate = true,
        b"-no-decimate" => g.decimate = false,
        b"-decimation-area" => g.face_area = Some(v.one(p, flag)?),
        b"-rip-wmsa" => g.rip_wmsa = true,
        b"-rip-lesion" => g.rip_lesion = true,
        b"-first-peak-d1" => g.first_peak = true,
        b"-no-defects-cortex" => g.no_defects_cortex = true,
        b"-samseg" => g.samseg = true,
        b"-synthseg" => g.synthseg = true,
        b"-cblum-from-synthseg" => g.cblum = true,
        b"-synthseg-for-surf" => g.synthseg_surf = true,
        b"-synthsr" => g.synthsr = true,
        b"-synthmorph" => g.synthmorph = true,
        b"-topofit" => g.topofit = Some(v.one(p, flag)?),
        b"-josareg" => g.josa = true,
        b"-gpu" => g.gpu = true,
        b"-synthstrip" => g.synthstrip = true,
        b"-transfer-base-bfs" => g.base_bfs = true,
        b"-stopmask-scm" => g.stop_mask = true,
        b"-fix-ento-wm" => g.fix_ento = true,
        b"-no-fix-ento-wm" => g.fix_ento = false,
        b"-fix-ga" => g.fix_ga = true,
        b"-no-fix-ga" => g.fix_ga = false,
        b"-fix-acj" => g.fix_acj = true,
        b"-no-fix-acj" => g.fix_acj = false,
        b"-fix-mca-dura" => g.fix_mca = true,
        b"-no-fix-mca-dura" => g.fix_mca = false,
        b"-fix-vsinus" => g.fix_vsinus = true,
        b"-no-fix-vsinus" => g.fix_vsinus = false,
        b"-skip-done" => g.skip_done = true,
        b"-gii" => g.gii = true,
        _ => return Ok(false),
    }
    Ok(true)
}

/// The flags with values.
fn valued(p: &mut Process, o: &mut Options, flag: &[u8], v: &mut Values) -> Result<bool, Stop> {
    match flag {
        b"-s" | b"-sid" | b"-subjid" | b"-subject" => o.subject = Some(v.name(p, flag)?),
        b"-sd" => o.subjects = Some(v.one(p, flag)?),
        b"-csurfdir" => {
            // (its installation is taken before the flags are read, `lib.rs`)
            v.one(p, flag)?;
        }
        b"-sb" => (o.subject, o.other_side) = (Some(v.one(p, flag)?), true),
        b"-i" => {
            let name = v.one(p, flag)?;
            if path_of(&name).is_dir() {
                p.put_out(crate::texts::FOLDER.as_bytes());
                return Err(ended(p, o));
            }
            o.inputs.push(there(p, o, &name)?);
        }
        b"-T2" | b"-t2" => (o.t2, o.t2pial) = (Some(v.file(p, o, flag)?), true),
        b"-FLAIR" | b"-flair" => (o.flair, o.flairpial) = (Some(v.file(p, o, flag)?), true),
        b"-xmask" => o.xmask = Some(v.file(p, o, flag)?),
        b"-hemi" => {
            let one = side(p, o, flag, v)?;
            o.alone(one);
        }
        b"-autorecon-hemi" => {
            let one = side(p, o, flag, v)?;
            o.alone(one);
            o.own_texts = o.sides.first().copied();
            ONE_SIDE.0.iter().for_each(|s| o.steps.with(Steps::of(s)));
            o.steps.without(Steps::of(ONE_SIDE.1));
        }
        b"-openmp" | b"-threads" | b"--threads" | b"-nthreads" => o.threads = Some(v.one(p, flag)?),
        b"-mps_n_averages" => o.averages = Some(v.one(p, flag)?),
        b"-rng-seed" => (o.seed, o.seed_value) = (true, v.one(p, flag)?),
        b"-wsizemm" => o.window = v.one(p, flag)?,
        b"-gcareg-iters" => o.iterations = Some(v.one(p, flag)?),
        b"-gcareg-tol" => o.tol = Some(v.one(p, flag)?),
        b"-avgcurvtifpath" => o.folds_folder = Some(v.folder(p, flag)?),
        b"-avgcurvtif" => o.folds = Some(v.one(p, flag)?),
        b"-T2_max_inside" | b"-T2_min_inside" | b"-T2_min_outside" | b"-T2_max_outside"
        | b"-nsigma_below" | b"-nsigma_above" => {
            v.one(p, flag)?;
        }
        b"-itkthreads" => o.itk_threads = Some(v.one(p, flag)?),
        b"-log" => o.log = Some(v.one(p, flag)?),
        b"-status" => o.status = Some(v.one(p, flag)?),
        b"-done" => o.done = Some(v.one(p, flag)?),
        b"-notify" => o.notify = Some(physical(&v.one(p, flag)?)),
        b"-umask" => {
            let mask = v.one(p, flag)?;
            masked(p, &mask)?;
        }
        b"-restart" => o.restart = Some(v.folder(p, flag)?),
        b"-sbatch" => o.sbatch = Some(v.one(p, flag)?),
        b"-sbatch-account" => o.sbatch_account = Some(v.one(p, flag)?),
        b"-sbatch-jobname" => o.sbatch_name = Some(v.one(p, flag)?),
        b"-grp" => {
            let group = v.one(p, flag)?;
            of_group(p, o, &group, v.all)?;
        }
        b"-mail" => {
            v.one(p, flag)?;
            p.put_err(b"larmorx: recon-all -mail: larmorx sends no mail\n");
        }
        b"-termscript" => {
            let script = v.one(p, flag)?;
            if !runs(p, &script) {
                p.put_out(&text![
                    b"ERROR: termination script ",
                    script,
                    b" does not exist in your path\n"
                ]);
                return Err(Stop::Exit(1));
            }
            o.term.push(script);
        }
        b"-expert" => o.expert = Some(v.file(p, o, flag)?),
        b"-custom-tal-atlas" => o.tal_atlas = Some(v.one(p, flag)?),
        b"-emregmask" => {
            let name = v.one(p, flag)?;
            o.emreg_mask = Some(must_be(p, &name)?);
        }
        b"-nuiterations" => o.nu_iterations = v.one(p, flag)?,
        b"-normmaxgrad" => o.gradient = v.one(p, flag)?,
        b"-norm3diters" => {
            let n = v.one(p, flag)?;
            o.norm3d = Some(n);
        }
        b"-norm1-n" => o.norm1[0] = Some(v.one(p, flag)?),
        b"-norm1-b" => o.norm1[1] = Some(v.one(p, flag)?),
        b"-norm2-n" => o.norm2[0] = Some(v.one(p, flag)?),
        b"-norm2-b" => o.norm2[1] = Some(v.one(p, flag)?),
        b"-wsthresh" => o.watershed.threshold = Some(v.one(p, flag)?),
        b"-wsseed" => {
            let seed = v.three(p, flag)?;
            o.watershed.seeds.push(seed);
        }
        b"-gca-dir" => o.atlas_folder = Some(v.folder(p, flag)?),
        b"-gcs" => o.cortex_atlas = Some(v.one(p, flag)?),
        b"-gcs-dir" => o.cortex_folder = Some(v.folder(p, flag)?),
        b"-twm" => {
            let name = v.one(p, flag)?;
            let full = there(p, o, &name)?;
            let reproduce = p.mode().reproduce();
            if !whole(&name) {
                let told = if reproduce {
                    "looked for from the subject's folder"
                } else {
                    "from the folder of the call"
                };
                p.note(&FS_2452, told);
            }
            o.twm = Some(if reproduce { name } else { full });
        }
        b"-gcatrain-iter" => {
            let (Some(atlas), Some(name)) = (v.rest.next(), v.rest.next()) else {
                return Err(short(p, flag, "two argument"));
            };
            let atlas = must_be(p, atlas)?;
            let at = last_separator(&atlas).unwrap_or(0);
            o.atlas_folder = Some(atlas[..at].to_vec());
            o.trained = Some((last_part(&atlas).to_vec(), name.clone()));
            for (step, on) in [
                (Step::GcaReg, true),
                (Step::CaNorm, true),
                (Step::CaReg, true),
                (Step::RmNeck, false),
                (Step::SkullLta, false),
                (Step::CaLabel, false),
                (Step::SegStats, false),
            ] {
                o.steps.put(step, on);
            }
        }
        b"-seg-wlo" => o.wlo = Some(v.one(p, flag)?),
        b"-seg-ghi" => o.ghi = Some(v.one(p, flag)?),
        b"-pons-crs" => o.seeds[0] = Some(v.three(p, flag)?),
        b"-cc-crs" => o.seeds[1] = Some(v.three(p, flag)?),
        b"-lh-crs" => o.seeds[2] = Some(v.three(p, flag)?),
        b"-rh-crs" => o.seeds[3] = Some(v.three(p, flag)?),
        b"-high-myelin" => o.high_myelin = Some(v.one(p, flag)?),
        b"-measure" => {
            let measure = v.one(p, flag)?;
            o.cache.measures.push(measure);
        }
        b"-measuredir" => o.cache.folder = Some(v.one(p, flag)?),
        b"-fwhm" => {
            let width = v.one(p, flag)?;
            o.cache.widths.push(width);
        }
        b"-target" => o.cache.target = Some(v.one(p, flag)?),
        b"-base" => {
            let name = v.name(p, flag)?;
            (o.subject, o.base) = (Some(name.clone()), Some(name));
        }
        b"-tp" | b"-base-tp" => {
            let name = v.name(p, flag)?;
            o.base_points.push(name);
        }
        b"-base-affine" => {
            let name = v.name(p, flag)?;
            (o.subject, o.base) = (Some(name.clone()), Some(name));
            o.base_affine = true;
        }
        b"-base-invol" => o.base_volume = Some(v.one(p, flag)?),
        b"-long" => {
            let (point, base) = v.two(p, flag)?;
            let (point, base) = (named(p, &point)?, named(p, &base)?);
            o.subject = Some(text![point, b".long.", base]);
            o.long = Some((point, base));
        }
        b"-long-samseg" => {
            let (base, name) = v.two(p, flag)?;
            o.subject = Some(named(p, &name)?);
            o.long_samseg = Some(named(p, &base)?);
        }
        b"-brainstem-structures" => p.put_out(crate::texts::BRAINSTEM.as_bytes()),
        b"-hippo-subfields"
        | b"-hippocampal-subfields-T1"
        | b"-hippocampal-subfields-T2"
        | b"-hippocampal-subfields-T1T2" => {
            p.put_out(crate::texts::HIPPOCAMPUS.as_bytes());
            return Err(Stop::Exit(1));
        }
        b"-watershed" => {
            if v.rest.len() == 0 {
                let reproduce = p.mode().reproduce();
                let told = if reproduce {
                    "the shell's end"
                } else {
                    "the flag's own message"
                };
                p.note(&FS_1817, told);
                if reproduce {
                    p.put_err(b"argv: Subscript out of range.\n");
                    return Err(Stop::Exit(1));
                }
            }
            let how = v.one(p, flag)?;
            p.put_out(&text![how, b"\n"]);
            o.watershed.mode = match &how[..] {
                b"normal" => None,
                b"atlas" => Some("-atlas"),
                b"nowatershed" => Some("-n"),
                b"watershedonly" => Some("-wat"),
                b"watershedtemplate" => Some("-wat+temp"),
                _ => {
                    p.put_out(&text![b"ERROR: -watershed argument ", how, b" unrecognized.\nValid arguments are: atlas, nowatershed, normal, watershedonly,\nand watershedtemplate.\n"]);
                    return Err(ended(p, o));
                }
            };
        }
        b"-make" => {
            p.put_out(b"ERROR: -make is no longer supported\n");
            return Err(Stop::Exit(1));
        }
        b"-echo" | b"-debug" => {
            p.put_err(b"larmorx: recon-all's trace of its commands is not given\n")
        }
        b"-patch" => {
            let patch = v.one(p, flag)?;
            if !path_of(&patch).exists() {
                p.put_out(&text![b"ERROR: cannot find patch ", patch, b"\n"]);
                return Err(Stop::Exit(1));
            }
        }
        b"-waitfor" => {
            let name = v.one(p, flag)?;
            o.wait_for.push(name);
        }
        b"-license" => {
            let license = v.one(p, flag)?;
            must_be(p, &license)?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// A subject's name, as `basename` gives it to the script: a word that begins with a dash is no name (FS-2451).
fn named(p: &mut Process, word: &[u8]) -> Result<Vec<u8>, Stop> {
    let name = last_part(word);
    let Some(letter) = word.strip_prefix(b"-").and_then(|w| w.first()) else {
        return Ok(name.to_vec());
    };
    let reproduce = p.mode().reproduce();
    let told = if reproduce { "no name" } else { "refused" };
    p.note(&FS_2451, told);
    if reproduce {
        let letter = [*letter];
        p.put_err(&text![
            b"basename: invalid option -- '",
            letter.to_vec(),
            b"'\nTry 'basename --help' for more information.\n"
        ]);
        return Ok(Vec::new());
    }
    p.put_out(&text![
        b"ERROR: ",
        word,
        b" is no subject's name: a name is missing before it\n"
    ]);
    Err(Stop::Exit(1))
}

/// Whether there is a program of this name, by itself or on the search path.
fn runs(p: &Process, name: &[u8]) -> bool {
    let place = path_of(name);
    if place.components().count() > 1 {
        return place.is_file();
    }
    let list = p.env.get("PATH").map(path_of).unwrap_or_default();
    std::env::split_paths(&list).any(|d| d.join(&place).is_file())
}

/// A name that the script reads from the folder of each step: by default from the folder of the call (FS-1818).
pub(crate) fn from_here(p: &mut Process, name: Vec<u8>) -> Vec<u8> {
    if whole(&name) {
        return name;
    }
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "a relative name from every folder"
    } else {
        "from the folder of the call"
    };
    p.note(&FS_1818, told);
    if reproduce { name } else { physical(&name) }
}

/// The whole name of a file that must be there.
fn there(p: &mut Process, o: &Options, name: &[u8]) -> Result<Vec<u8>, Stop> {
    if path_of(name).exists() {
        return Ok(physical(name));
    }
    p.put_out(&text![b"ERROR: cannot find ", name, b"\n"]);
    Err(ended(p, o))
}

/// The same, with no word more than what is missing.
fn must_be(p: &mut Process, name: &[u8]) -> Result<Vec<u8>, Stop> {
    if path_of(name).exists() {
        return Ok(physical(name));
    }
    p.put_out(&text![b"ERROR: cannot find ", name, b"\n"]);
    Err(Stop::Exit(1))
}

/// `-umask`: the mode of the files that are made.
fn masked(p: &mut Process, mask: &[u8]) -> Result<(), Stop> {
    let octal = |c: &u8| (b'0'..b'8').contains(c);
    if !mask.is_empty() && mask.len() <= 4 && mask.iter().all(octal) {
        return Ok(());
    }
    let reproduce = p.mode().reproduce();
    p.note(&FS_1820, if reproduce { "status 0" } else { "status 1" });
    p.put_err(b"umask: Improper mask.\n");
    Err(Stop::Exit(i32::from(!reproduce)))
}

/// `-grp`: the group that the person must be in.
fn of_group(p: &mut Process, o: &Options, group: &[u8], args: &[Vec<u8>]) -> Result<(), Stop> {
    let own = own_group();
    if own != group {
        p.put_out(&text![
            b"ERROR: current group (",
            own,
            b") does not equal specified group ",
            group,
            b"\n"
        ]);
        return Err(ended(p, o));
    }
    let reproduce = p.mode().reproduce();
    let told = if reproduce {
        "the group's name is a flag"
    } else {
        "the run goes on"
    };
    p.note(&FS_1809, told);
    if !reproduce {
        return Ok(());
    }
    p.put_out(&text![
        b"ERROR: Flag ",
        group,
        b" unrecognized.\n",
        args.join(&b' '),
        b"\n"
    ]);
    Err(ended(p, o))
}

/// The name of this process's group.
fn own_group() -> Vec<u8> {
    let status = file("/proc/self/status");
    let status = String::from_utf8_lossy(&status);
    let id = status
        .lines()
        .find_map(|l| l.strip_prefix("Gid:"))
        .and_then(|l| l.split_whitespace().nth(1).map(str::to_owned));
    let table = file("/etc/group");
    let table = String::from_utf8_lossy(&table);
    let named = table.lines().find_map(|l| {
        let mut parts = l.split(':');
        let name = parts.next()?;
        (parts.nth(1).map(str::to_owned) == id).then(|| name.as_bytes().to_vec())
    });
    named
        .or_else(|| id.map(String::into_bytes))
        .unwrap_or_default()
}

/// The error exit while the flags are read.
fn ended(p: &mut Process, o: &Options) -> Stop {
    crate::records::early_exit(p, o.subject.as_deref(), None)
}

fn side(p: &mut Process, o: &Options, flag: &[u8], v: &mut Values) -> Result<&'static str, Stop> {
    let side = v.one(p, flag)?;
    match &side[..] {
        b"lh" => Ok("lh"),
        b"rh" => Ok("rh"),
        _ => {
            p.put_out(&text![
                b"ERROR: hemi = ",
                side,
                b", must be either lh or rh\n"
            ]);
            Err(ended(p, o))
        }
    }
}
