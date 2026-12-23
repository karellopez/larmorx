// SPDX-License-Identifier: Apache-2.0
//! The registration of a volume (spec §4) and the program around it: its files (§3), messages
//! (§2.2) and log (§5).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use larmorx_core::defects::{
    FS_1730, FS_1731, FS_1736, FS_1737, FS_1738, FS_1739, UpstreamDefects,
};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::lta::{init_vol_geom, lta_type};
use larmorx_fs_core::mri::{LinearTransform, Lta, VolGeom};
use larmorx_fs_core::{Environment, Process, system};

use super::atlas::{self, Atlas};
use super::blur::{F_HALF_PER_CM, blur};
use super::cli::{self, Arguments, Parsed};
use super::help::HELP;
use super::mat::{self, Affine};
use super::search::{NotInRegister, Registration};
use super::similarity::Image;
use crate::mgh::{self, Volume};

/// A run's options outside FreeSurfer's command line (larmorx's own).
#[derive(Clone, Debug)]
pub struct RunOptions {
    pub mode: UpstreamDefects,
    /// The thread count (`None`: `OMP_NUM_THREADS`, else the machine's); the result is the same
    /// for any.
    pub threads: Option<usize>,
    /// The folder of the atlases (`None`: [`atlas::find_folder`]'s places).
    pub atlases: Option<PathBuf>,
    /// The folder relative names start in (`None`: the process's current folder, which is never
    /// changed).
    pub dir: Option<PathBuf>,
}

/// A head registered.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// Head scanner mm to MNI305 mm (the `.xfm`).
    pub xfm: Affine,
    /// Atlas voxels to the volume's voxels as stored (`compute_vox2vox`'s matrix).
    pub voxel_map: Affine,
    /// Whether the volume's axes were taken in another order than stored (FS-1730).
    pub reordered: bool,
    /// Whether the atlas is on another grid than MNI305's (FS-1736).
    pub other_grid: bool,
    /// The log's lines of the stages, one text each.
    pub stages: Vec<String>,
}

/// The conformed axes' directions: left, inferior, anterior.
const CONFORMED: [[f32; 3]; 3] = [[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]];

/// `mni305.cor.mgz`'s voxel-to-scanner matrix (spec §3.2, §4.6): 256³ voxels of 1 mm, conformed,
/// centred at the origin.
pub(super) const MNI305: Affine = [
    [-1.0, 0.0, 0.0, 128.0],
    [0.0, 0.0, 1.0, -128.0],
    [0.0, -1.0, 0.0, 128.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The volume's voxel-to-scanner matrix.
pub(super) fn vox2ras(v: &Volume) -> Affine {
    let mut m = mat::IDENTITY;
    for i in 0..3 {
        let mut c = f64::from(v.centre[i]);
        for a in 0..3 {
            m[i][a] = f64::from(v.cosines[a][i]) * f64::from(v.sizes[a]);
            c -= m[i][a] * v.dims[a] as f64 / 2.0;
        }
        m[i][3] = c;
    }
    m
}

/// For each conformed axis the stored axis nearest to it and whether it runs the other way: the
/// signed permutation that follows the header's directions best.
fn conformed_axes(v: &Volume) -> [(usize, bool); 3] {
    let along = |a: usize, c: usize| -> f64 {
        (0..3)
            .map(|i| f64::from(v.cosines[a][i]) * f64::from(CONFORMED[c][i]))
            .sum()
    };
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut best = (f64::NEG_INFINITY, orders[0]);
    for o in orders {
        let s: f64 = (0..3).map(|c| along(o[c], c).abs()).sum();
        if s > best.0 {
            best = (s, o);
        }
    }
    [0, 1, 2].map(|c| (best.1[c], along(best.1[c], c) < 0.0))
}

/// The voxels taken in the order `axes`, the new grid's size and voxel sizes, and the map from its
/// indices to the stored ones.
fn reorder(v: Volume, axes: [(usize, bool); 3]) -> (Vec<f32>, [usize; 3], [f64; 3], Affine) {
    let dims = axes.map(|(a, _)| v.dims[a]);
    // FreeSurfer's registration reads the voxel sizes from a header with six decimals
    let mm = axes.map(|(a, _)| (f64::from(v.sizes[a]) * 1e6).round() / 1e6);
    let mut map = [[0.0; 4]; 4];
    map[3][3] = 1.0;
    let stride = [1, v.dims[0], v.dims[0] * v.dims[1]];
    let (mut start, mut step) = (0isize, [0isize; 3]);
    for (c, &(a, back)) in axes.iter().enumerate() {
        step[c] = stride[a] as isize;
        map[a][c] = 1.0;
        if back {
            step[c] = -step[c];
            start += (stride[a] * (v.dims[a] - 1)) as isize;
            map[a][c] = -1.0;
            map[a][3] = (v.dims[a] - 1) as f64;
        }
    }
    if map == mat::IDENTITY {
        return (v.data, dims, mm, map);
    }
    let mut out = Vec::with_capacity(v.data.len());
    for z in 0..dims[2] as isize {
        for y in 0..dims[1] as isize {
            let row = start + z * step[2] + y * step[1];
            out.extend((0..dims[0] as isize).map(|x| v.data[(row + x * step[0]) as usize]));
        }
    }
    (out, dims, mm, map)
}

/// The registration's image of a volume: its first frame in the conformed order, blurred (spec
/// §4.2, §4.3), and what the voxel map needs of it.
struct Prepared {
    image: Image,
    mm: [f64; 3],
    /// The image's indices to the stored ones.
    map: Affine,
    reordered: bool,
}

fn prepare(volume: Volume, mode: UpstreamDefects) -> Prepared {
    let axes = conformed_axes(&volume);
    let stored = [(0, false), (1, false), (2, false)];
    let taken = if mode == UpstreamDefects::Reproduce {
        stored
    } else {
        axes
    };
    let (data, dims, mm, map) = reorder(volume, taken);
    Prepared {
        image: Image {
            dims,
            data: blur(data, dims, mm, F_HALF_PER_CM),
        },
        mm,
        map,
        reordered: axes != stored,
    }
}

/// The blurred image the registration compares with the atlas (a diagnostic).
pub fn blurred(input: &Path) -> Result<Image, String> {
    let v = mgh::read_first_frame(input)?;
    Ok(prepare(v, UpstreamDefects::Fix).image)
}

/// The voxel map (atlas voxels to the volume's as stored) of a given transform `t4` between the
/// frames (a diagnostic: `compute_vox2vox`'s matrix).
pub fn voxel_map(input: &Path, t4: &Affine) -> Result<Affine, String> {
    let v = mgh::read_first_frame(input)?;
    let (_, dims, mm, map) = {
        let axes = conformed_axes(&v);
        reorder(v, axes)
    };
    let back = mat::inverse(&mat::frame(dims, mm)).ok_or("a singular frame")?;
    let v = mat::mul(&back, &mat::mul(t4, &atlas::atlas_frame()));
    Ok(mat::mul(&map, &v))
}

/// Registers a volume to the atlas (spec §4). `Err`: the log's stages so far, when the volume
/// cannot be compared with the atlas (all zeros, for one).
pub fn register(
    volume: Volume,
    atlas: &Atlas,
    mode: UpstreamDefects,
) -> Result<Outcome, Vec<String>> {
    let scanner = vox2ras(&volume);
    let head = prepare(volume, mode);
    let r = Registration::new(atlas, &head.image, head.mm);
    let mut stages = Vec::with_capacity(6);
    let mut t = mat::IDENTITY;
    for stage in 1..=6 {
        let mut log = String::with_capacity(1 << 15);
        let found: Result<Affine, NotInRegister> = match stage {
            1 => Ok(r.translations(&mut log, &t, false)),
            2 => Ok(r.translations(&mut log, &t, true)),
            3 => r.rigid_stage(&mut log, &t),
            4 => r.affine_stage(&mut log, &t, false),
            _ => r.affine_stage(&mut log, &t, true),
        };
        stages.push(log);
        match found {
            Ok(m) => t = m,
            Err(NotInRegister) => return Err(stages),
        }
    }
    let voxel_map = mat::mul(&head.map, &r.voxel_map(&t));
    let Some(back) = mat::inverse(&mat::mul(&scanner, &voxel_map)) else {
        return Err(stages);
    };
    // the atlas's voxels in MNI305's scanner coordinates: FreeSurfer takes any atlas's as
    // `mni305.cor.mgz`'s (FS-1736)
    let to_mni305 = atlas.at.scanner();
    let other_grid = to_mni305 != MNI305;
    let to_mni305 = if mode == UpstreamDefects::Reproduce {
        MNI305
    } else {
        to_mni305
    };
    Ok(Outcome {
        xfm: mat::mul(&to_mni305, &back),
        voxel_map,
        reordered: head.reordered,
        other_grid,
        stages,
    })
}

/// The `.xfm`'s text (spec §3.4 item 1).
pub(super) fn xfm_text(m: &Affine) -> String {
    let mut s = String::from(
        "MNI Transform File\n% avi2talxfm\n\nTransform_Type = Linear;\nLinear_Transform = \n",
    );
    for (i, r) in m[..3].iter().enumerate() {
        let end = if i == 2 { ";" } else { "" };
        s.push_str(&format!(
            "{:.6} {:.6} {:.6} {:.6}{end}\n",
            r[0], r[1], r[2], r[3]
        ));
    }
    s
}

/// The voxel map's text (spec §3.4 item 2); `t4` its root name, `target` the atlas's root.
fn voxel_map_text(m: &Affine, t4: &str, target: &str) -> String {
    let mut s = format!(
        "# AZS\n# compute_vox2vox talsrcimg {t4} {target}\n# freesurfer compute_vox2vox.c\n"
    );
    for r in m {
        s.push_str(&format!(
            "{:10.6}{:10.6}{:10.6}{:10.4}\n",
            r[0], r[1], r[2], r[3]
        ));
    }
    s
}

/// Memory a [`Process`] writes into.
#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Buffer {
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

/// The LTA beside the transform (spec §3.4 item 3): the `.xfm`'s printed numbers in single
/// precision between the volume's and MNI305's geometries.
fn lta_text(xfm: &str, src: VolGeom, target: Vec<u8>) -> Vec<u8> {
    let numbers = xfm.rsplit("Linear_Transform = \n").next().unwrap_or("");
    let mut m = Matrix::zeros(4, 4, MATRIX_REAL);
    for (r, row) in numbers.lines().take(3).enumerate() {
        for (c, v) in row.trim_end_matches(';').split(' ').enumerate().take(4) {
            m.set(r as i32 + 1, c as i32 + 1, v.parse::<f32>().unwrap_or(0.0));
        }
    }
    m.set(4, 4, 1.0);
    let dst = VolGeom {
        valid: 1,
        ras_good_flag: 1,
        fname: target,
        ..init_vol_geom()
    };
    let lta = Lta {
        xforms: vec![LinearTransform {
            x0: 0.0,
            y0: 0.0,
            z0: 0.0,
            sigma: 1.0,
            m_l: Some(m),
            m_dl: None,
            m_last_dl: None,
            kind: lta_type::LINEAR_RAS_TO_RAS,
            src,
            dst,
            label: 0,
        }],
        inv_xforms: Vec::new(),
        kind: lta_type::LINEAR_RAS_TO_RAS,
        fscale: 0.1,
        subject: b"fsaverage".to_vec(),
    };
    let text = Buffer::default();
    let mut p = Process::new(
        Environment::new(),
        UpstreamDefects::Fix,
        Box::new(text.clone()),
        Box::new(std::io::sink()),
    );
    let _ = p.lta_print(&lta);
    p.flush();
    drop(p);
    text.0.lock().map(|v| v.clone()).unwrap_or_default()
}

/// The volume's geometry as the LTA holds it.
fn geometry(v: &Volume, name: Vec<u8>) -> VolGeom {
    VolGeom {
        valid: 1,
        ras_good_flag: 1,
        width: v.dims[0] as i32,
        height: v.dims[1] as i32,
        depth: v.dims[2] as i32,
        xsize: v.sizes[0],
        ysize: v.sizes[1],
        zsize: v.sizes[2],
        x: v.cosines[0],
        y: v.cosines[1],
        z: v.cosines[2],
        c: v.centre,
        fname: name,
        ..init_vol_geom()
    }
}

/// `date`'s line in the C locale: `Tue Dec 22 09:39:25 CET 2026`.
fn date(p: &mut Process) -> String {
    let now = p.now();
    let Some(t) = p.localtime(now) else {
        return String::new();
    };
    let day = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"][t.wday.rem_euclid(7) as usize];
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ][t.mon.rem_euclid(12) as usize];
    format!(
        "{day} {month} {:2} {:02}:{:02}:{:02} {} {}",
        t.mday,
        t.hour,
        t.min,
        t.sec,
        String::from_utf8_lossy(&t.zone),
        i64::from(t.year) + 1900
    )
}

/// The system's description (`uname -a`'s fields the system gives).
fn uname() -> String {
    let text = |v: Option<Vec<u8>>| String::from_utf8_lossy(&v.unwrap_or_default()).into_owned();
    let version = std::fs::read_to_string("/proc/sys/kernel/version").unwrap_or_default();
    let machine = text(Some(system::machine_type()));
    let mut fields = vec![
        text(Some(system::system_name())),
        text(system::host_name()),
        text(system::kernel_release()),
        version.trim().to_string(),
        machine,
    ];
    fields.retain(|f| !f.is_empty());
    fields.join(" ")
}

/// The program's log: lines written as the run goes.
struct Log {
    file: std::fs::File,
}

impl Log {
    fn line(&mut self, text: impl AsRef<[u8]>) {
        let mut b = text.as_ref().to_vec();
        b.push(b'\n');
        let _ = self.file.write_all(&b);
    }

    /// A program of FreeSurfer's chain (spec §4.1) announced: its command line between rules.
    fn step(&mut self, command: &str) {
        let rule = "-".repeat(69);
        self.line(format!("\n{rule}\n{command}\n{rule}\n"));
    }
}

/// An absolute path: from the folder `here`, without its `.` parts.
fn absolute(here: &Path, p: &Path) -> PathBuf {
    let mut out = here.to_path_buf();
    for c in p.components() {
        match c {
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

fn bytes_of(p: &Path) -> Vec<u8> {
    larmorx_fs_core::env::os_bytes(p.as_os_str())
}

/// Runs the program on `argv` (`argv[0]` the program's name) and returns its exit status.
pub fn run(
    argv: &[Vec<u8>],
    env: Environment,
    opts: &RunOptions,
    out: Box<dyn std::io::Write + Send>,
    err: Box<dyn std::io::Write + Send>,
) -> i32 {
    let threads = opts.threads.unwrap_or_else(|| {
        env.get("OMP_NUM_THREADS")
            .and_then(|v| std::str::from_utf8(v).ok())
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(0)
    });
    let threads = larmorx_core::parallel::resolve_threads(threads);
    let mut p = Process::new(env, opts.mode, out, err);
    p.progname = b"talairach_avi".to_vec();
    let args = argv.get(1..).unwrap_or(&[]);
    let status = match cli::parse(args) {
        Parsed::Help => {
            p.put_out(HELP.as_bytes());
            1
        }
        Parsed::Version => {
            p.put_out(
                b"talairach_avi 8.2.0\nmri_convert --version \nmri_convert freesurfer 8.2.0\n",
            );
            0
        }
        Parsed::Error(m) => {
            say(&mut p, m);
            1
        }
        Parsed::Run(a) => {
            if let Some(status) = shell_words(&mut p, &a) {
                finish(p);
                return status;
            }
            match larmorx_core::parallel::with_threads(threads, || {
                registration(&mut p, &a, args, opts)
            }) {
                Ok(Ok(())) => 0,
                Ok(Err(message)) => {
                    if !message.is_empty() {
                        say(&mut p, message);
                    }
                    1
                }
                Err(e) => {
                    say(&mut p, format!("ERROR: {e}"));
                    1
                }
            }
        }
    };
    finish(p);
    status
}

/// Writes the defects' notices after everything else.
fn finish(mut p: Process) {
    let notices = p.take_notices();
    p.flush();
    notices.print(p.err());
    p.flush();
}

/// FS-1739: FreeSurfer's script reads its names again as shell words. `reproduce`: a name with a
/// blank and more than a plain word after it ends the run with status 0; the other forms are not
/// reproduced (the names as given, noted).
fn shell_words(p: &mut Process, a: &Arguments) -> Option<i32> {
    let blank = |b: &u8| matches!(b, b' ' | b'\t');
    let marks = |b: &u8| blank(b) || b"*?[{".contains(b);
    let names = [Some(&a.input), Some(&a.xfm), a.log.as_ref()];
    let names: Vec<&Vec<u8>> = names.into_iter().flatten().collect();
    let read = |n: &&&Vec<u8>| n.starts_with(b"~") || n.iter().any(marks);
    let name = String::from_utf8_lossy(names.iter().find(read)?).into_owned();
    let mut later = names.iter().flat_map(|n| n.split(blank).skip(1));
    let plain = |w: &[u8]| w.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_');
    if p.mode() == UpstreamDefects::Reproduce && later.any(|w| !plain(w)) {
        p.note(
            &FS_1739,
            format!("{name}: nothing registered, exit status 0"),
        );
        p.put_err(b"set: Variable name must contain alphanumeric characters.\n");
        return Some(0);
    }
    p.note(&FS_1739, format!("{name}: the name as given"));
    None
}

fn say(p: &mut Process, text: impl AsRef<[u8]>) {
    p.put_out(text.as_ref());
    p.put_out(b"\n");
}

/// What a call lacks before it can run with FreeSurfer's own atlas ([`atlas::to_fetch`]): `None` too
/// when the command line runs nothing or its input does not exist, which the run then says.
pub fn to_fetch(
    args: &[Vec<u8>],
    env: &Environment,
    dir: Option<&Path>,
) -> Option<(PathBuf, Vec<atlas::ToFetch>)> {
    let Parsed::Run(a) = cli::parse(args) else {
        return None;
    };
    let input = dir.unwrap_or(Path::new("")).join(path_of(&a.input));
    if !input.exists() {
        return None;
    }
    atlas::to_fetch(env, None, &String::from_utf8_lossy(&a.atlas))
}

/// The program after its command line: `Err` holds what it prints at its end (nothing when empty).
fn registration(
    p: &mut Process,
    a: &Arguments,
    args: &[Vec<u8>],
    opts: &RunOptions,
) -> Result<(), String> {
    let show = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let here = match &opts.dir {
        Some(d) => absolute(&std::env::current_dir().unwrap_or_default(), d),
        None => std::env::current_dir().unwrap_or_default(),
    };
    // (a relative name stays one in the process's own folder, so a run there needs no path to it)
    let at = |p: PathBuf| match &opts.dir {
        Some(_) => here.join(p),
        None => p,
    };
    let (input, xfm) = (at(path_of(&a.input)), at(path_of(&a.xfm)));
    if !input.exists() {
        return Err(format!(
            "ERROR: input volume {} does not exist",
            show(&a.input)
        ));
    }
    let folder = match xfm.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let cannot = |what: &Path, e: std::io::Error| format!("ERROR: {}: {e}", what.display());
    std::fs::create_dir_all(&folder).map_err(|e| cannot(&folder, e))?;
    let log_path = match &a.log {
        Some(l) => at(path_of(l)),
        None => folder.join("talairach_avi.log"),
    };
    let file = std::fs::File::create(&log_path).map_err(|e| cannot(&log_path, e))?;
    let mut log = Log { file };

    // the log's first lines (spec §5 item 1)
    let started = date(p);
    log.line(bytes_of(&here));
    log.line(bytes_of(&std::env::current_exe().unwrap_or_default()));
    log.line(args.join(&b' '));
    log.line("talairach_avi 8.2.0");
    log.line(uname());
    log.line(&started);
    log.line([b"mri_convert ".as_slice(), &a.input, b" talsrcimg.img "].concat());
    let volume = match mgh::read_first_frame(&input) {
        Ok(v) => v,
        Err(e) => {
            log.line(format!("{}: {e}", show(&a.input)));
            log.line("ERROR: converting to Analyze");
            p.note(&FS_1731, format!("{}: {e}", show(&a.input)));
            if opts.mode == UpstreamDefects::Reproduce {
                return Err(String::new());
            }
            return Err("ERROR: converting to Analyze".to_string());
        }
    };
    let source = geometry(&volume, bytes_of(&absolute(&here, &input)));

    // the registration, with its programs' landmarks (spec §5 item 2)
    let name = show(&a.atlas);
    // (the log as the command line names it)
    let log_name = match (&a.log, path_of(&a.xfm).parent()) {
        (Some(l), _) => path_of(l),
        (None, Some(d)) if !d.as_os_str().is_empty() => d.join("talairach_avi.log"),
        _ => PathBuf::from("./talairach_avi.log"),
    };
    let failed = format!("ERROR: mpr2mni305 failed, see {}", log_name.display());
    let begun = date(p);
    log.line("mpr2mni305 talsrcimg");
    log.line(&begun);
    log.line("mpr2mni305 talsrcimg");
    log.line("mpr2mni305 8.2.0");
    log.line(format!("target={name}"));
    if matches!(volume.kind, mgh::INT32 | mgh::UINT16) {
        let what = if volume.kind == mgh::INT32 {
            "32-bit"
        } else {
            "unsigned 16-bit"
        };
        p.note(&FS_1737, format!("{}: {what} integers", show(&a.input)));
        if opts.mode == UpstreamDefects::Reproduce {
            log.line("analyzeto4dfp: unrecognized data type talsrcimg.hdr");
            log.line("ERROR: 'analyzeto4dfp talsrcimg -O0 -y' failed! status=255");
            log.line("ERROR: mpr2mni305 execution aborted");
            return Err(failed);
        }
    }
    let (atlases, atlas) = match atlas::find_folder(&p.env, opts.atlases.as_deref(), &name)
        .and_then(|d| atlas::load(&d, &name).map(|a| (d, a)))
    {
        Ok(found) => found,
        // (two images on different grids: imgreg_4dfp's words, in the log only)
        Err(e) if e.ends_with(" mismatch") => {
            log.line(e);
            log.line("ERROR: mpr2mni305 execution aborted");
            return Err(failed);
        }
        Err(e) => {
            log.line(format!("ERROR: {e}"));
            return Err(format!("ERROR: {e}\n{failed}"));
        }
    };
    let target = atlases.join(&name).display().to_string();
    let mask = atlases.join(atlas::MASK).display().to_string();
    let t4 = format!("talsrcimg_to_{name}_t4");
    log.step("gauss_4dfp talsrcimg 1.1");
    let result = register(volume, &atlas, opts.mode);
    let (stages, outcome) = match result {
        Ok(mut o) => (std::mem::take(&mut o.stages), Some(o)),
        Err(stages) => (stages, None),
    };
    for (i, text) in stages.iter().enumerate() {
        let mask = if i == 0 { "none" } else { mask.as_str() };
        let mode = [4355, 4355, 1283, 3335, 2311, 2311][i.min(5)];
        log.step(&format!(
            "imgreg_4dfp {target} {mask} talsrcimg_g11 none {t4} {mode}"
        ));
        log.line(text.trim_end_matches('\n'));
    }
    let Some(outcome) = outcome else {
        log.line("ERROR: mpr2mni305 execution aborted");
        return Err(failed);
    };
    if outcome.reordered {
        p.note(
            &FS_1730,
            format!(
                "{}: its axes are not in the conformed order",
                show(&a.input)
            ),
        );
    }
    if outcome.other_grid {
        let [x, y, z] = atlas.at.dims;
        p.note(
            &FS_1736,
            format!("{name}: {x} x {y} x {z} voxels, not MNI305's 256 x 256 x 256"),
        );
    }

    // the outputs (spec §3.4)
    let map_name = format!("{t4}_vox2vox.txt");
    log.step(&format!("compute_vox2vox talsrcimg {t4} {target}"));
    let ended = date(p);
    log.line(format!(
        "\nstart time {begun}\nend\t\ttime {ended}\n\nmpr2mni305 success\n"
    ));
    let map_path = folder.join(&map_name);
    let put = |path: &Path, text: &[u8]| std::fs::write(path, text).map_err(|e| cannot(path, e));
    // FreeSurfer makes the voxel map in the current folder, moves it to the transform's, then
    // deletes its files in the current one: the same folder loses it (FS-1738)
    let real = |d: &Path| std::fs::canonicalize(here.join(d)).ok();
    let in_place = real(&folder) == real(&here);
    if in_place {
        p.note(&FS_1738, format!("{map_name}, in the current folder"));
    }
    if !in_place || opts.mode == UpstreamDefects::Fix {
        let text = voxel_map_text(&outcome.voxel_map, &t4, &target);
        put(&map_path, text.as_bytes())?;
    }
    let mni305 = atlases.join("mni305.cor.mgz").display().to_string();
    let xfm_name = show(&a.xfm);
    log.line(format!(
        "avi2talxfm {} {mni305} {map_name} {xfm_name}",
        show(&a.input)
    ));
    let text = xfm_text(&outcome.xfm);
    put(&xfm, text.as_bytes())?;
    log.line("avi2talxfm done");
    let moved = format!(
        "mv -f {} {}",
        here.join(&map_name).display(),
        absolute(&here, &map_path).display()
    );
    if !in_place {
        log.line(&moved);
    }
    log.line(format!(
        "lta_convert --src {} --trg {mni305} --inxfm {xfm_name} --outlta {xfm_name}.lta --subject \
         fsaverage",
        show(&a.input)
    ));
    let lta_path = at(path_of(&[a.xfm.as_slice(), b".lta"].concat()));
    put(&lta_path, &lta_text(&text, source, mni305.into_bytes()))?;
    log.line("lta_convert successful.");
    let ended = date(p);
    let last = format!("Started at {started}\nEnded   at {ended}\ntalairach_avi done");
    log.line(format!(" \n \n{last}"));
    if !in_place {
        say(p, moved);
    }
    say(p, last);
    Ok(())
}
