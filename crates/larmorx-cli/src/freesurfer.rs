// SPDX-License-Identifier: Apache-2.0
//! The `freesurfer` family: FreeSurfer 8.2.0's programs, with FreeSurfer's command lines.
//!
//! Its clean rooms are in this program, each in its own crate and written from its spec in
//! `specs/`; the replicas are in a package of their own, `larmorx-freesurfer`
//! ([`crate::replica::REPLICAS`]). A clean room joins the family with an entry in
//! [`CLEAN_ROOMS`], a program with its name in [`TOOLS`].

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};

use larmorx_core::assets::ToFetch;
use larmorx_core::cli::Overrides;
use larmorx_core::defects::{self, UpstreamDefects};
use larmorx_fs_classic::talairach;
use larmorx_fs_core::env::os_bytes;
use larmorx_fs_core::{Environment, Process};
use larmorx_fs_volumes::mri_info;

/// A run: the tool's arguments, the environment it reads (never the process's own) and the folder
/// relative names start in (`None`: the process's current one).
pub struct Run<'a> {
    pub args: &'a [String],
    pub env: Environment,
    pub dir: Option<PathBuf>,
    /// The folder of the tool's atlases instead of the places it looks in.
    pub atlases: Option<PathBuf>,
}

/// A program's two output streams.
type Streams = (Box<dyn Write + Send>, Box<dyn Write + Send>);

/// A FreeSurfer program's clean room.
struct CleanRoom {
    tool: &'static str,
    /// Why this program has no replica to run.
    no_replica: Option<&'static str>,
    run: fn(&'static str, &Run, UpstreamDefects, Streams) -> i32,
    /// The data the run needs and does not find, which is fetched first.
    data: fn(&Run) -> Option<Data>,
}

/// A program of `crates/larmorx-fs-volumes`, which needs no data.
const fn volumes(tool: &'static str) -> CleanRoom {
    CleanRoom {
        tool,
        no_replica: None,
        run: volume_program,
        data: |_| None,
    }
}

/// A program of `crates/larmorx-fs-surfaces`, which needs no data.
const fn surfaces(tool: &'static str) -> CleanRoom {
    CleanRoom {
        run: surface_program,
        ..volumes(tool)
    }
}

/// A program of `crates/larmorx-fs-cortex`, which needs no data.
const fn cortex(tool: &'static str) -> CleanRoom {
    CleanRoom {
        run: cortex_program,
        ..volumes(tool)
    }
}

/// A program of `crates/larmorx-fs-measures`, which needs no data.
const fn measures(tool: &'static str) -> CleanRoom {
    CleanRoom {
        run: measure_program,
        ..volumes(tool)
    }
}

/// A script of `crates/larmorx-fs-scripts`, which needs no data.
const fn script(tool: &'static str) -> CleanRoom {
    CleanRoom {
        run: script_program,
        ..volumes(tool)
    }
}

/// A program of `crates/larmorx-fs-topology`, which needs no data.
const fn topology(tool: &'static str) -> CleanRoom {
    CleanRoom {
        run: topology_program,
        ..volumes(tool)
    }
}

const CLEAN_ROOMS: &[CleanRoom] = &[
    volumes("mri_watershed"),
    volumes("AntsDenoiseImageFs"),
    volumes("AntsN4BiasFieldCorrectionFs"),
    script("UpdateNeeded"),
    volumes("avi2talxfm"),
    cortex("bbregister"),
    script("csvprint"),
    script("defect2seg"),
    script("extract_talairach_avi_QA.awk"),
    script("fname2stem"),
    script("fs-check-os"),
    script("fs-check-version"),
    volumes("fs_temp_file"),
    script("fs_temp_dir"),
    script("fscalc"),
    cortex("fslregister"),
    script("fsr-checkxopts"),
    script("fsr-getxopts"),
    volumes("getfullpath"),
    script("label-cortex"),
    script("longmc"),
    volumes("lta_convert"),
    script("make_upright"),
    script("mergeseg"),
    cortex("mni152reg"),
    volumes("mri_add_new_tp"),
    volumes("mri_add_xform_to_header"),
    volumes("mri_binarize"),
    measures("mri_brainvol_stats"),
    CleanRoom {
        tool: "mri_ca_label",
        no_replica: None,
        run: mri_ca_label,
        // the atlas is an argument, a file the caller has
        data: |_| None,
    },
    CleanRoom {
        tool: "mri_ca_normalize",
        no_replica: None,
        run: mri_ca_normalize,
        // the atlas is an argument, a file the caller has
        data: |_| None,
    },
    CleanRoom {
        tool: "mri_ca_register",
        no_replica: None,
        run: mri_ca_register,
        // the atlas is an argument, a file the caller has
        data: |_| None,
    },
    volumes("mri_cc"),
    volumes("mri_compile_edits"),
    volumes("mri_concat"),
    volumes("mri_concatenate_lta"),
    volumes("mri_convert"),
    script("mri_cor2label"),
    volumes("mri_coreg"),
    volumes("mri_diff"),
    volumes("mri_edit_wm_with_aseg"),
    CleanRoom {
        tool: "mri_em_register",
        no_replica: None,
        run: mri_em_register,
        // the atlas is an argument, a file the caller has
        data: |_| None,
    },
    volumes("mri_fill"),
    volumes("mri_fuse_segmentations"),
    cortex("mri_fwhm"),
    volumes("mri_info"),
    cortex("mri_label2vol"),
    measures("mri_label2label"),
    volumes("mri_make_uchar"),
    volumes("mri_map_cpdat"),
    script("mri_mergelabels"),
    volumes("mri_mask"),
    volumes("mri_matrix_multiply"),
    volumes("mri_normalize"),
    volumes("mri_nu_correct.mni"),
    volumes("mri_pretess"),
    script("mri_relabel_hypointensities"),
    volumes("mri_robust_register"),
    volumes("mri_robust_template"),
    volumes("mri_seg_diff"),
    volumes("mri_segment"),
    cortex("mri_segreg"),
    volumes("mri_segstats"),
    cortex("mri_surf2surf"),
    measures("mri_surf2volseg"),
    CleanRoom {
        no_replica: Some("larmorx has none yet"),
        ..cortex("mri_surfcluster")
    },
    topology("mri_tessellate"),
    cortex("mri_vol2surf"),
    volumes("mri_vol2vol"),
    script("mri_volsynth"),
    CleanRoom {
        tool: "mris_ca_label",
        no_replica: None,
        run: mris_ca_label,
        // the atlas is an argument, a file the caller has
        data: |_| None,
    },
    volumes("mris_calc"),
    surfaces("mris_anatomical_stats"),
    surfaces("mris_autodet_gwstats"),
    measures("mris_convert"),
    surfaces("mris_curvature"),
    topology("mris_defects_pointset"),
    topology("mris_euler_number"),
    topology("mris_extract_main_component"),
    topology("mris_fix_topology"),
    measures("mris_curvature_stats"),
    surfaces("mris_expand"),
    surfaces("mris_inflate"),
    measures("mris_jacobian"),
    measures("mris_label2annot"),
    surfaces("mris_place_surface"),
    surfaces("mris_register"),
    surfaces("mris_remesh"),
    topology("mris_remove_intersection"),
    topology("mris_topo_fixer"),
    surfaces("mris_sphere"),
    script("pctsurfcon"),
    script("rca-base-init"),
    script("rca-config"),
    script("rca-config2csh"),
    script("rca-long-tp-init"),
    script("rca-surfreg"),
    CleanRoom {
        run: recon_all,
        ..volumes("recon-all")
    },
    script("seg2cc"),
    cortex("tkregister2_cmdl"),
    surfaces("mris_smooth"),
    CleanRoom {
        no_replica: Some("larmorx has none yet"),
        ..cortex("mris_preproc")
    },
    measures("mris_volmask"),
    measures("mrisp_paint"),
    volumes("talairach_afd"),
    CleanRoom {
        tool: "talairach_avi",
        no_replica: Some(
            "FreeSurfer's runs Washington University's 4dfp tools, whose terms forbid reproducing \
             their source",
        ),
        run: talairach_avi,
        data: |r| {
            if r.atlases.is_some() {
                return None;
            }
            let (folder, files) = talairach::to_fetch(&bytes(r.args), &r.env, r.dir.as_deref())?;
            Some(Data {
                what: "FreeSurfer's Talairach atlas",
                folder,
                files,
            })
        },
    },
    script("vertexvol"),
];

/// The family's tools: the clean rooms, and the programs with a replica only that have a page and a
/// Python function (`validation/wrappers/`); `larmorx freesurfer <program>` runs the replicas of the
/// others too.
pub const TOOLS: &[&str] = &[
    "AntsDenoiseImageFs",
    "AntsN4BiasFieldCorrectionFs",
    "UpdateNeeded",
    "avi2talxfm",
    "bbregister",
    "csvprint",
    "defect2seg",
    "extract_talairach_avi_QA.awk",
    "fname2stem",
    "fs-check-os",
    "fs-check-version",
    "fs_temp_file",
    "fs_temp_dir",
    "fscalc",
    "fslregister",
    "fsr-checkxopts",
    "fsr-getxopts",
    "getfullpath",
    "label-cortex",
    "longmc",
    "lta_convert",
    "make_upright",
    "mergeseg",
    "mni152reg",
    "mri_add_new_tp",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_brainvol_stats",
    "mri_ca_label",
    "mri_ca_normalize",
    "mri_ca_register",
    "mri_cc",
    "mri_compile_edits",
    "mri_concat",
    "mri_concatenate_lta",
    "mri_convert",
    "mri_cor2label",
    "mri_coreg",
    "mri_diff",
    "mri_edit_wm_with_aseg",
    "mri_em_register",
    "mri_fill",
    "mri_fuse_segmentations",
    "mri_fwhm",
    "mri_info",
    "mri_label2label",
    "mri_label2vol",
    "mri_make_uchar",
    "mri_map_cpdat",
    "mri_mask",
    "mri_matrix_multiply",
    "mri_mergelabels",
    "mri_normalize",
    "mri_nu_correct.mni",
    "mri_pretess",
    "mri_relabel_hypointensities",
    "mri_robust_register",
    "mri_robust_template",
    "mri_seg_diff",
    "mri_segment",
    "mri_segreg",
    "mri_segstats",
    "mri_surf2surf",
    "mri_surf2volseg",
    "mri_surfcluster",
    "mri_tessellate",
    "mri_vol2surf",
    "mri_vol2vol",
    "mri_volsynth",
    "mri_watershed",
    "mris_anatomical_stats",
    "mris_autodet_gwstats",
    "mris_ca_label",
    "mris_calc",
    "mris_convert",
    "mris_curvature",
    "mris_curvature_stats",
    "mris_defects_pointset",
    "mris_euler_number",
    "mris_expand",
    "mris_extract_main_component",
    "mris_fix_topology",
    "mris_inflate",
    "mris_jacobian",
    "mris_label2annot",
    "mris_place_surface",
    "mris_preproc",
    "mris_register",
    "mris_remesh",
    "mris_remove_intersection",
    "mris_smooth",
    "mris_sphere",
    "mris_topo_fixer",
    "mris_volmask",
    "mrisp_paint",
    "pctsurfcon",
    "rca-base-init",
    "rca-config",
    "rca-config2csh",
    "rca-long-tp-init",
    "rca-surfreg",
    "recon-all",
    "seg2cc",
    "talairach_afd",
    "talairach_avi",
    "vertexvol",
    "tkregister2_cmdl",
];

/// Files to fetch before a run, each checked by its size and SHA-256.
#[derive(Clone, Debug)]
pub struct Data {
    pub what: &'static str,
    /// Where they go, in larmorx's data cache.
    pub folder: PathBuf,
    pub files: Vec<ToFetch>,
}

/// Whether `tool` has a clean room here (the replica registry's `original`, made at compile time).
pub(crate) const fn has_clean_room(tool: &str) -> bool {
    let mut i = 0;
    while i < CLEAN_ROOMS.len() {
        let (a, b) = (CLEAN_ROOMS[i].tool.as_bytes(), tool.as_bytes());
        let mut k = 0;
        while k < a.len() && k < b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == a.len() && k == b.len() {
            return true;
        }
        i += 1;
    }
    false
}

fn clean_room(tool: &str) -> Option<&'static CleanRoom> {
    CLEAN_ROOMS.iter().find(|c| c.tool == tool)
}

fn bytes(args: &[String]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

/// Why `tool` has no replica to run (`--implementation replica` says it); `None` when it has one
/// ([`crate::replica::REPLICAS`]).
pub fn no_replica(tool: &str) -> Option<&'static str> {
    if crate::replica::lookup("freesurfer", tool).is_some() {
        return None;
    }
    clean_room(tool)?.no_replica
}

/// The data `tool` needs for this run and does not find.
pub fn data(tool: &str, run: &Run) -> Option<Data> {
    (clean_room(tool)?.data)(run)
}

/// D13's mode in an environment, or the exit status after the message for a wrong one.
fn mode(env: &Environment, err: &mut dyn Write) -> Result<UpstreamDefects, u8> {
    let value = env.get(defects::ENV).map(String::from_utf8_lossy);
    UpstreamDefects::from_value(value.as_deref().map(std::ffi::OsStr::new)).map_err(|e| {
        let _ = writeln!(err, "larmorx: {e}");
        defects::EXIT_BAD_MODE
    })
}

/// `mri_info`'s facts about the volume `name` with its report on `out`: the facts (none for a
/// volume that cannot be read) and the exit status.
pub fn header(
    name: &str,
    env: &Environment,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> (Option<mri_info::Header>, u8) {
    let mode = match mode(env, err) {
        Ok(m) => m,
        Err(status) => return (None, status),
    };
    let (o, e) = (Buffer::default(), Buffer::default());
    let mut process = Process::new(env.clone(), mode, Box::new(o.clone()), Box::new(e.clone()));
    process.progname = b"mri_info".to_vec();
    let found = mri_info::header(&mut process, name.as_bytes());
    let notices = process.take_notices();
    notices.print(process.err());
    process.flush();
    let written = out
        .write_all(&o.take())
        .and_then(|()| err.write_all(&e.take()));
    match (found, written) {
        (Ok(Some(h)), Ok(())) => (Some(h), 0),
        (Err(stop), _) => (None, u8::try_from(stop.status()).unwrap_or(1)),
        _ => (None, 1),
    }
}

/// Runs the clean room of `tool`: its exit status, `None` for a tool the family does not have.
/// D13's mode and the thread count are the environment's (`LARMORX_UPSTREAM_DEFECTS`,
/// `OMP_NUM_THREADS`).
pub fn run(tool: &str, run: &Run, out: &mut dyn Write, err: &mut dyn Write) -> Option<u8> {
    let program = clean_room(tool)?;
    let mode = match mode(&run.env, err) {
        Ok(m) => m,
        Err(status) => return Some(status),
    };
    // the program owns its streams and runs beside this thread, which passes on what it writes as
    // it comes, in the order written (a registration prints its progress over minutes)
    let (send, receive) = mpsc::channel();
    let stream = |to| Passed {
        to,
        send: send.clone(),
    };
    let streams: Streams = (Box::new(stream(To::Out)), Box::new(stream(To::Err)));
    drop(send);
    let (status, written) = std::thread::scope(|scope| {
        let program = scope.spawn(|| (program.run)(program.tool, run, mode, streams));
        let mut written = Ok(());
        for (to, text) in receive {
            let w: &mut dyn Write = match to {
                To::Out => &mut *out,
                To::Err => &mut *err,
            };
            if written.is_ok() {
                written = w.write_all(&text).and_then(|()| w.flush());
            }
        }
        (program.join(), written)
    });
    Some(match (status, written) {
        (Ok(status), Ok(())) => u8::try_from(status).unwrap_or(1),
        (Ok(_), Err(_)) => 1,
        (Err(panic), _) => std::panic::resume_unwind(panic),
    })
}

/// `larmorx freesurfer <tool> <args>` in this process's environment and folder, with larmorx's own
/// options before the family (`given`, which win over the variables they replace).
pub fn run_given(
    tool: &str,
    args: &[String],
    given: &Overrides,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Option<u8> {
    let mut env = environment(given);
    if let Some(n) = given.n_threads.filter(|_| tool == larmorx_fs_recon::NAME) {
        // (recon-all does not ask OMP_NUM_THREADS; its own flags -openmp and -parallel still win)
        let n = larmorx_core::parallel::resolve_threads(n).to_string();
        env.set(b"FS_OMP_NUM_THREADS", n.as_bytes());
    }
    let (dir, atlases) = (None, None);
    let r = Run {
        args,
        env,
        dir,
        atlases,
    };
    run(tool, &r, out, err)
}

/// The process's environment with larmorx's own options in place of the variables they replace.
pub fn environment(given: &Overrides) -> Environment {
    let mut env = Environment::from_process();
    for (name, value) in given.environment() {
        match value {
            Some(v) => env.set(name.as_bytes(), v.as_bytes()),
            None => env.remove(name.as_bytes()),
        }
    }
    env
}

/// A program of `crates/larmorx-fs-volumes`: relative names start in this process's folder only.
fn volume_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_volumes::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// A program of `crates/larmorx-fs-surfaces`: relative names start in this process's folder only.
fn surface_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_surfaces::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// A program of `crates/larmorx-fs-cortex`: relative names start in this process's folder only.
fn cortex_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_cortex::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// A program of `crates/larmorx-fs-measures`: relative names start in this process's folder only.
fn measure_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_measures::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// A script of `crates/larmorx-fs-scripts`: relative names start in this process's folder only.
fn script_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_scripts::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// A program of `crates/larmorx-fs-topology`: relative names start in this process's folder only.
fn topology_program(tool: &str, run: &Run, mode: UpstreamDefects, (out, mut err): Streams) -> i32 {
    if run.dir.is_some() {
        let _ = writeln!(err, "larmorx: {tool} runs in the current folder only");
        return 1;
    }
    let args = bytes(run.args);
    larmorx_fs_topology::run(tool, &args, run.env.clone(), mode, out, err).unwrap_or(1)
}

/// `recon-all` (`crates/larmorx-fs-recon`), whose programs run in workers ([`crate::recon`]).
fn recon_all(_: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    crate::recon::run(run, mode, out, err)
}

fn talairach_avi(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = talairach::RunOptions {
        mode,
        threads: None,
        atlases: run.atlases.clone(),
        dir: run.dir.clone(),
    };
    talairach::run(&argv, run.env.clone(), &options, out, err)
}

fn mri_ca_register(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = larmorx_fs_atlas::RunOptions {
        mode,
        threads: None,
        stage: larmorx_fs_atlas::Stage::Full,
        place: larmorx_fs_atlas::mgh::Place(run.dir.clone()),
    };
    larmorx_fs_atlas::run(&argv, run.env.clone(), &options, out, err)
}

fn mri_ca_label(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = larmorx_fs_atlas::ca::Options {
        mode,
        threads: None,
        place: larmorx_fs_atlas::mgh::Place(run.dir.clone()),
    };
    larmorx_fs_atlas::ca::run(&argv, run.env.clone(), &options, out, err)
}

fn mri_ca_normalize(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = larmorx_fs_atlas::canorm::Options {
        mode,
        threads: None,
        place: larmorx_fs_atlas::mgh::Place(run.dir.clone()),
    };
    larmorx_fs_atlas::canorm::run(&argv, run.env.clone(), &options, out, err)
}

fn mris_ca_label(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = larmorx_fs_atlas::cortex::Options {
        mode,
        threads: None,
        place: larmorx_fs_atlas::mgh::Place(run.dir.clone()),
    };
    larmorx_fs_atlas::cortex::run(&argv, run.env.clone(), &options, out, err)
}

fn mri_em_register(tool: &str, run: &Run, mode: UpstreamDefects, (out, err): Streams) -> i32 {
    let mut argv = vec![os_bytes(tool.as_ref())];
    argv.extend(bytes(run.args));
    let options = larmorx_fs_atlas::em::Options {
        mode,
        threads: None,
        place: larmorx_fs_atlas::mgh::Place(run.dir.clone()),
    };
    larmorx_fs_atlas::em::run(&argv, run.env.clone(), &options, out, err)
}

/// Which stream a program wrote to.
#[derive(Clone, Copy)]
enum To {
    Out,
    Err,
}

/// A program's stream, whose text is passed on to the caller's thread.
struct Passed {
    to: To,
    send: mpsc::Sender<(To, Vec<u8>)>,
}

impl Write for Passed {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        // (the receiver outlives the program)
        let _ = self.send.send((self.to, b.to_vec()));
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Memory a program writes into.
#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Buffer {
    fn take(&self) -> Vec<u8> {
        self.0
            .lock()
            .map(|mut b| std::mem::take(&mut *b))
            .unwrap_or_default()
    }
}

impl Write for Buffer {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut v) = self.0.lock() {
            v.extend_from_slice(b);
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn capture(tool: &str, args: &[&str], env: &[(&str, &str)]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let r = Run {
            args: &args,
            env: Environment::from_pairs(env.iter().copied()),
            dir: None,
            atlases: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(tool, &r, &mut out, &mut err).unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (code, text(out), text(err))
    }

    #[test]
    fn the_tools_are_the_clean_rooms() {
        // the clean rooms, and the programs with a replica only that have a page
        for c in CLEAN_ROOMS {
            assert!(TOOLS.contains(&c.tool), "{}", c.tool);
        }
        for tool in TOOLS {
            let r = crate::replica::lookup("freesurfer", tool);
            let alone = matches!(*tool, "talairach_avi" | "mris_preproc" | "mri_surfcluster");
            assert_eq!(r.is_none(), alone, "{tool}");
            assert!(r.is_none_or(|r| r.original == clean_room(tool).is_some()));
        }
        assert!(no_replica("talairach_avi").is_some_and(|w| w.contains("4dfp")));
        assert!(no_replica("getfullpath").is_none());
        assert!(no_replica("nosuch").is_none());
        // every program of the volumes' and the surfaces' crates is a tool (`mris_expand` once all its options are there)
        let volumes = larmorx_fs_volumes::PROGRAMS.iter().map(|p| p.0);
        let surfaces = larmorx_fs_surfaces::PROGRAMS.iter().map(|p| p.0);
        let topology = larmorx_fs_topology::PROGRAMS.iter().map(|p| p.0);
        let surfaces = surfaces.chain(topology);
        for name in volumes.chain(surfaces.filter(|name| *name != "mris_expand")) {
            assert!(clean_room(name).is_some(), "{name}");
        }
    }

    #[test]
    fn talairach_avi_answers() {
        let (code, out, err) = capture("talairach_avi", &["--version"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("talairach_avi 8.2.0\n"), "{out}");
        let (code, out, _) = capture(
            "talairach_avi",
            &["--i", "absent.mgz", "--xfm", "t.xfm"],
            &[],
        );
        assert_eq!(code, 1);
        assert_eq!(out, "ERROR: input volume absent.mgz does not exist\n");
        let (code, _, err) = capture(
            "talairach_avi",
            &["--version"],
            &[("LARMORX_UPSTREAM_DEFECTS", "maybe")],
        );
        assert_eq!(code, defects::EXIT_BAD_MODE);
        assert!(err.starts_with("larmorx: "), "{err}");
    }

    #[test]
    fn mri_ca_register_answers() {
        let tool = "mri_ca_register";
        assert!(no_replica(tool).is_none());
        let (code, out, err) = capture(tool, &["--version"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("mri_ca_register"), "{out}");
        let (code, out, err) = capture(tool, &["-levels", "2"], &[]);
        assert_eq!((code, err.as_str()), (1, ""));
        assert!(out.contains("NAME\n\tmri_ca_register"), "{out}");
        // a relative name starts in the call's folder
        let dir = tempfile::tempdir().unwrap();
        let args = ["absent.mgz", "atlas.gca", "out.m3z"].map(String::from);
        let r = Run {
            args: &args,
            env: Environment::from_pairs([("OMP_NUM_THREADS", "2")]),
            dir: Some(dir.path().to_path_buf()),
            atlases: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(tool, &r, &mut out, &mut err).unwrap();
        let (out, err) = (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        );
        assert_ne!(code, 0);
        assert!(
            out.contains("Number of threads available to mri_ca_register for OpenMP = 2"),
            "{out}"
        );
        assert!(
            err.contains(dir.path().join("absent.mgz").to_str().unwrap()),
            "{err}"
        );
        assert!(data(tool, &r).is_none());
    }

    #[test]
    fn mris_ca_label_answers() {
        let tool = "mris_ca_label";
        let (code, out, _) = capture(tool, &["--version"], &[]);
        assert_eq!(code, 0);
        assert!(out.starts_with("mris_ca_label"), "{out}");
        let here = [("SUBJECTS_DIR", ".")];
        let (code, out, err) = capture(tool, &["subject", "lh"], &here);
        assert_eq!((code, err.as_str()), (1, ""));
        assert!(out.contains("NAME\n\tmris_ca_label\n"), "{out}");
        let (code, _, err) = capture(tool, &["-aseg"], &here);
        assert_eq!(code, 252);
        assert!(err.contains("the option -aseg needs its value"), "{err}");
        let call = ["subject", "lh", "lh.sphere.reg", "nothere.gcs", "o.annot"];
        let (code, _, err) = capture(tool, &call, &here);
        assert_eq!(code, 255);
        assert!(
            err.contains("mris_ca_label: could not read classifier from nothere.gcs"),
            "{err}"
        );
    }

    #[test]
    fn mri_ca_normalize_answers() {
        let tool = "mri_ca_normalize";
        let (code, out, _) = capture(tool, &["--version"], &[]);
        assert_eq!(code, 0);
        assert!(out.starts_with("mri_ca_normalize"), "{out}");
        let (code, out, err) = capture(tool, &["-u"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.contains("NAME\n\tmri_ca_normalize\n"), "{out}");
        let (code, _, err) = capture(tool, &[], &[]);
        assert_eq!(code, 252);
        assert!(err.contains("usage: mri_ca_normalize [<options>]"), "{err}");
        let (code, _, err) = capture(tool, &["-mask"], &[]);
        assert_eq!(code, 1);
        assert!(
            err.starts_with("mri_ca_normalize: option -MASK needs 1 value(s)\n"),
            "{err}"
        );
        let (code, _, err) = capture(tool, &["nothere.mgz", "a.gca", "x.lta", "o.mgz"], &[]);
        assert_eq!(code, 255);
        assert!(err.contains("could not open GCA a.gca."), "{err}");
    }

    #[test]
    fn mri_ca_label_answers() {
        let tool = "mri_ca_label";
        assert!(no_replica(tool).is_none());
        let (code, out, err) = capture(tool, &["--version"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("mri_ca_label"), "{out}");
        let (code, out, err) = capture(tool, &["-PRIOR", "0.5"], &[]);
        assert_eq!((code, err.as_str()), (1, ""));
        assert!(out.starts_with("sysname  "), "{out}");
        assert!(
            out.contains("\n\nusing Gibbs prior factor = 0.500\n\n== Number of threads"),
            "{out}"
        );
        assert!(out.contains("\t\t\t\tHelp\n"), "{out}");
        let (code, _, err) = capture(tool, &["-qqq"], &[]);
        assert_eq!((code, err.as_str()), (1, "unknown option -qqq\n"));
        let (code, _, err) = capture(tool, &["-prior"], &[]);
        assert_eq!(code, 1);
        assert!(err.contains("option -prior needs 1 value"), "{err}");
        let (code, _, err) = capture(tool, &["-normpd", "a", "b", "c", "d"], &[]);
        assert_eq!(code, 255);
        assert!(
            err.contains("could not read classifier array from c"),
            "{err}"
        );
    }

    #[test]
    fn mri_em_register_answers() {
        let tool = "mri_em_register";
        assert!(no_replica(tool).is_none());
        let (code, out, err) = capture(tool, &["--version"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("mri_em_register"), "{out}");
        let (code, out, err) = capture(tool, &["-UNS", "3"], &[]);
        assert_eq!((code, err.as_str()), (1, ""));
        assert!(
            out.starts_with("setting unknown_nbr_spacing = 3\n\t\t\t\tHelp"),
            "{out}"
        );
        let (code, out, _) = capture(tool, &["-qqq"], &[]);
        assert_eq!((code, out.as_str()), (1, "unknown option -QQQ\n"));
        let (code, _, err) = capture(tool, &["-clamp"], &[]);
        assert_eq!(code, 1);
        assert!(err.contains("option -clamp needs 1 value"), "{err}");
    }

    #[test]
    fn the_atlas_a_run_lacks() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("in.mgz"), b"").unwrap();
        let cache = dir.path().join("cache").display().to_string();
        let lacks = |args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
            let r = Run {
                args: &args,
                env: Environment::from_pairs([("LARMORX_DATA_DIR", cache.as_str())]),
                dir: Some(dir.path().to_path_buf()),
                atlases: None,
            };
            data("talairach_avi", &r)
        };
        let d = lacks(&["--i", "in.mgz", "--xfm", "t.xfm"]).unwrap();
        assert!(d.folder.starts_with(dir.path()) && d.files.len() == 2);
        // nothing to run, or another atlas: nothing to fetch
        assert!(lacks(&["--version"]).is_none());
        assert!(lacks(&["--i", "absent.mgz", "--xfm", "t.xfm"]).is_none());
        assert!(lacks(&["--i", "in.mgz", "--xfm", "t.xfm", "--atlas", "mine"]).is_none());
    }
}
