// SPDX-License-Identifier: Apache-2.0
//! The `freesurfer` family: FreeSurfer 8.2.0's programs, with FreeSurfer's command lines.
//!
//! Its clean rooms are in this program, each in its own crate and written from its spec in
//! `specs/`; the replicas get their own package, `larmorx-freesurfer`, later. A tool joins the
//! family with a line in [`CLEAN_ROOMS`].

use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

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
    /// The data the run needs and does not find, which larmorx's Python package fetches first.
    data: fn(&Run) -> Option<Data>,
}

/// A program of `crates/larmorx-fs-volumes`, which needs no data.
const fn volumes(tool: &'static str) -> CleanRoom {
    CleanRoom {
        tool,
        no_replica: Some("larmorx-freesurfer, the package of its replica, is not released yet"),
        run: volume_program,
        data: |_| None,
    }
}

const CLEAN_ROOMS: &[CleanRoom] = &[
    volumes("AntsDenoiseImageFs"),
    volumes("AntsN4BiasFieldCorrectionFs"),
    volumes("fs_temp_file"),
    volumes("getfullpath"),
    volumes("lta_convert"),
    volumes("mri_add_xform_to_header"),
    volumes("mri_binarize"),
    volumes("mri_edit_wm_with_aseg"),
    volumes("mri_info"),
    volumes("mri_make_uchar"),
    volumes("mri_mask"),
    volumes("mri_pretess"),
    volumes("mris_calc"),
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
];

/// The family's tools.
pub const TOOLS: &[&str] = &[
    "AntsDenoiseImageFs",
    "AntsN4BiasFieldCorrectionFs",
    "fs_temp_file",
    "getfullpath",
    "lta_convert",
    "mri_add_xform_to_header",
    "mri_binarize",
    "mri_edit_wm_with_aseg",
    "mri_info",
    "mri_make_uchar",
    "mri_mask",
    "mri_pretess",
    "mris_calc",
    "talairach_avi",
];

/// Files to fetch before a run, each checked by its size and SHA-256.
#[derive(Clone, Debug)]
pub struct Data {
    pub what: &'static str,
    /// Where they go, in larmorx's data cache.
    pub folder: PathBuf,
    pub files: Vec<talairach::atlas::ToFetch>,
}

fn clean_room(tool: &str) -> Option<&'static CleanRoom> {
    CLEAN_ROOMS.iter().find(|c| c.tool == tool)
}

fn bytes(args: &[String]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

/// Why `tool` has no replica to run (`--implementation replica` says it); `None` when it has one.
pub fn no_replica(tool: &str) -> Option<&'static str> {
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
    // the program owns its streams; what it writes is passed on when it ends (it prints its last
    // lines only then, and its progress goes to its log file)
    let (o, e) = (Buffer::default(), Buffer::default());
    let status = (program.run)(
        program.tool,
        run,
        mode,
        (Box::new(o.clone()), Box::new(e.clone())),
    );
    let written = out
        .write_all(&o.take())
        .and_then(|()| err.write_all(&e.take()));
    Some(match written {
        Ok(()) => u8::try_from(status).unwrap_or(1),
        Err(_) => 1,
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
    let env = environment(given);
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

    fn capture(args: &[&str], env: &[(&str, &str)]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let r = Run {
            args: &args,
            env: Environment::from_pairs(env.iter().copied()),
            dir: None,
            atlases: None,
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run("talairach_avi", &r, &mut out, &mut err).unwrap();
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (code, text(out), text(err))
    }

    #[test]
    fn the_tools_are_the_clean_rooms() {
        assert!(TOOLS.iter().eq(CLEAN_ROOMS.iter().map(|c| &c.tool)));
        assert!(no_replica("talairach_avi").is_some_and(|w| w.contains("4dfp")));
        assert!(no_replica("getfullpath").is_some_and(|w| w.contains("larmorx-freesurfer")));
        assert!(no_replica("nosuch").is_none());
        // every program of the volumes' crate is a tool
        for (name, _) in larmorx_fs_volumes::PROGRAMS {
            assert!(clean_room(name).is_some(), "{name}");
        }
    }

    #[test]
    fn talairach_avi_answers() {
        let (code, out, err) = capture(&["--version"], &[]);
        assert_eq!((code, err.as_str()), (0, ""));
        assert!(out.starts_with("talairach_avi 8.2.0\n"), "{out}");
        let (code, out, _) = capture(&["--i", "absent.mgz", "--xfm", "t.xfm"], &[]);
        assert_eq!(code, 1);
        assert_eq!(out, "ERROR: input volume absent.mgz does not exist\n");
        let (code, _, err) = capture(&["--version"], &[("LARMORX_UPSTREAM_DEFECTS", "maybe")]);
        assert_eq!(code, defects::EXIT_BAD_MODE);
        assert!(err.starts_with("larmorx: "), "{err}");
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
