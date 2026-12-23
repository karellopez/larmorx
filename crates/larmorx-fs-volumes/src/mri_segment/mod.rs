// SPDX-License-Identifier: Apache-2.0
//! `mri_segment` (`specs/mri_segment.md`): the white matter of a normalised T1-weighted volume.
//!
//! [`program`] reads the command line ([`options`], §1) and follows FreeSurfer's steps (§3);
//! [`levels`] holds the thresholds and the first labels (§2; [`local`] the histogram around a voxel), [`steps`] what is then done to the
//! segmentation voxel by voxel, [`filled`] the basal ganglia and the ventricles.

mod filled;
mod levels;
mod local;
mod options;
mod steps;

use std::time::Instant;

use larmorx_core::defects::{FS_17, FS_1226, FS_1230};
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::input::{Reader, to_int};
use crate::text::{doubles, floats};
use options::Options;

const PROGRAM: &str = "mri_segment";
/// The least value of the segmentation's white matter.
const WHITE: u8 = 5;

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    // (what the output keeps of the call: each argument and a space)
    let command = argv.iter().flat_map(|w| [&w[..], b" "]);
    let command: Vec<u8> = command.flatten().copied().collect();
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = argv.get(1..).unwrap_or_default();
    if versions > 0 && args.is_empty() {
        return Ok(0);
    }
    p.diag_init();
    let (o, names) = options::parse(p, args)?;
    let few = b"Must provide input and output files. Use --help for more info.";
    let many = b"Too many arguments provided. Flagged options must be used before positional arguments. Use --help for more info.";
    let message = if names.len() < 2 { &few[..] } else { many };
    let [input, output] = names else {
        p.fatal(1, message)?;
        return Ok(1);
    };
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    run(p, o, input, output, command, threads)
}

/// `error_exit` with the program's name before the message.
fn failed(p: &mut Process, code: i32, what: &[u8]) -> Stop {
    let text = [PROGRAM.as_bytes(), b": ", what].concat();
    match p.error_exit(code, &text) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(code & 0xff),
    }
}

fn extents(m: &Mri) -> [i32; 3] {
    [m.geom.width, m.geom.height, m.geom.depth]
}

/// The volume a function made.
fn made(p: &mut Process, out: VolOut) -> Result<Mri, Stop> {
    match out {
        VolOut::New(m) => Ok(m),
        _ => Err(failed(p, codes::BAD_PARM, b"a step gave no volume")),
    }
}

/// The voxels of a volume of bytes, its first frame.
fn bytes(m: &Mri) -> &[u8] {
    let n = extents(m).iter().map(|&n| n.max(0) as usize).product();
    &m.voxels.as_deref().unwrap_or_default()[..n]
}

fn bytes_mut(m: &mut Mri) -> &mut [u8] {
    let n = extents(m).iter().map(|&n| n.max(0) as usize).product();
    &mut m.voxels.as_deref_mut().unwrap_or_default()[..n]
}

/// §3.
fn run(
    p: &mut Process,
    mut o: Options,
    input: &[u8],
    output: &[u8],
    command: Vec<u8>,
    threads: usize,
) -> Result<i32, Stop> {
    let start = Instant::now();
    let read = Reader::default().read_named(p, input)?;
    let what = [b"could not read source volume from ", input].concat();
    let mut m = read.ok_or_else(|| failed(p, codes::NO_FILE, &what))?;
    m.cmdlines.push(command);
    if m.kind != types::UCHAR {
        let kind = m.kind;
        p.put_out(format!("changing input type from {kind} to UCHAR\n").as_bytes());
        let changed = p.mri_change_type(&m, types::UCHAR, 0.0, 1000.0, 1)?;
        m = changed.ok_or(Stop::Exit(1))?;
    }
    if o.window_mm > 0.0 {
        let g = &m.geom;
        let size = (f64::from(g.xsize) + f64::from(g.ysize) + f64::from(g.zsize)) / 3.0;
        let window = (o.window_mm / size).round();
        // (FreeSurfer's window is then the smallest `int`: none)
        if window.abs() > f64::from(i32::MAX) && p.mode().fix() {
            p.note(&FS_17, "an error");
            let what = format!("-wsizemm {}: the window is too wide", o.window_mm);
            return Err(failed(p, codes::BAD_PARM, what.as_bytes()));
        }
        o.window = to_int(p, window);
        let line = format!("wsizemm = %g, voxres = %g, wsize = {}\n", o.window);
        p.put_out(&doubles(&line, &[o.window_mm, size]));
    }
    if o.thicken > 1 {
        p.note(&FS_1230, "the strands' removal alone, as FreeSurfer's");
        let copied = p.mri_copy(&m, None)?.new_object();
        let mut out = copied.ok_or(Stop::Exit(1))?;
        if o.remove_strands {
            p.put_out(b"removing 1-dimensional structures...\n");
            steps::remove_strands(p, &mut out);
        }
        return written(p, &mut out, output);
    }
    let (mut labels, levels) = levels::first(p, &o, &mut m, threads)?;
    p.put_out(b"using local geometry to label remaining ambiguous voxels...\n");
    let line = format!(
        "polvwsize = {}, polvlen = %g, gray_hi = %g, wm_low = %g\n",
        o.plane
    );
    let [low, high, gray] = [levels.wm_low, o.wm_hi, levels.gray_hi];
    p.put_out(&floats(&line, &[o.length, gray, low]));
    levels::check_plane(p, &o)?;
    let by_planes =
        p.mri_plane_curve_segment(&m, &mut labels, o.plane, o.length, gray, low, threads)?;
    let mut labels = made(p, by_planes)?;
    let n = o.passes;
    let what = "Reclassifying voxels using Gaussian border classifier";
    p.put_out(format!("\n{what} niter={n}\n").as_bytes());
    for _ in 0..n {
        p.mri_reclassify(
            &m,
            &mut labels,
            Dst::Other,
            low - 5.0,
            gray,
            o.window,
            threads,
        )?;
    }
    let masked = p.mri_mask_labels(&mut m, &mut labels, Dst::New)?;
    let mut s = made(p, masked)?;
    drop(labels);
    p.put_out(b"Recovering bright white\n");
    steps::recover_bright(p, &m, &mut s, [low, high], levels.slack);
    p.put_out(b"\nremoving voxels with positive offset direction...\n");
    steps::remove_wrong_direction(p, &mut s, [low - 5.0, gray], o.blur, threads)?;
    p.put_out(format!("thicken = {}\n", o.thicken).as_bytes());
    if o.thicken != 0 {
        if o.remove_strands {
            p.put_out(b"removing 1-dimensional structures...\n");
            steps::remove_strands(p, &mut s);
        }
        p.put_out(b"thickening thin strands....\n");
        let line = format!(
            "thickness {}\nnsegments {}\nwm_hi %g\n",
            o.thickness, o.strands
        );
        p.put_out(&floats(&line, &[high]));
        p.mri_thicken_thin_wm_strands(&m, &mut s, o.thickness, o.strands, high, threads)?;
    }
    steps::remove_bright(p, &m, &mut s, threads);
    steps::join_diagonals(p, &mut s);
    if o.ganglia {
        filled::ganglia(p, &mut m, &mut s)?;
    }
    if o.ventricles {
        filled::ventricles(p, &mut m, &mut s)?;
    }
    let minutes = (start.elapsed().as_secs_f64() / 60.0) as f32;
    let line = "white matter segmentation took %2.1f minutes\n";
    p.put_out(&floats(line, &[minutes]));
    if o.keep {
        let Some(mut before) = Reader::default().read_named(p, output)? else {
            let text = [b"could not read file ", output, b" to preserve edits"].concat();
            return Err(match failed(p, codes::NO_FILE, &text) {
                Stop::Exit(_) => Stop::Exit(1),
                other => other,
            });
        };
        for label in [255, 1] {
            p.mri_copy_label(&mut before, Dst::Given(&mut s), label)?;
        }
    }
    p.put_out(&[b"writing output to ", output, b"...\n"].concat());
    written(p, &mut s, output)
}

/// The output written; the program's status.
fn written(p: &mut Process, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
    if p.mri_write(m, name, -1)? == 0 {
        return Ok(0);
    }
    if p.mode().fix() {
        p.note(&FS_1226, "exit status 1");
        return Ok(1);
    }
    p.note(&FS_1226, "exit status 0");
    Ok(0)
}
