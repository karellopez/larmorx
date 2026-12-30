// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! `mri_surf2volseg`'s program (`mri_aparc2aseg/mri_surf2volseg.cpp`): the entry point [`run`]
//! (registered as `mri_surf2volseg` in the crate's `PROGRAMS`) and [`main`].
//!
//! `mri_surf2volseg --o <output> --i <segmentation> (--fix-presurf-with-ribbon <ribbon> |
//! --label-cortex | --label-wm) --lh-white <surface> --lh-pial <surface> --lh-cortex-mask <label>
//! [--lh-annot <annotation> <offset>] ...`, the same for `rh`: the options (`options`), the volume
//! and the surfaces loaded, their vertices outside the cortex's label left out (but with the
//! ribbon), the annotations read, every voxel's label (`relabel`), the volume written.
//!
//! FreeSurfer labels the columns of the volume side by side on OpenMP's threads (`--threads`, 1 by
//! default), printing each column's number as it starts; the port labels slices on as many threads,
//! with one answer for any count, and prints the columns in their order. The closest vertices are
//! found by small cells (fs.surf's `nearest`), the same ones and the same distances.

use std::io::Write;

use larmorx_core::defects::{FS_1947, FS_1948, FS_1949, FS_1950};
use larmorx_freesurfer_core::cstd::double_to_int_x86;
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::{Fatal, NO_ERROR};
use larmorx_freesurfer_core::matrix::rows4x4;
use larmorx_freesurfer_core::run::Settings;
use larmorx_freesurfer_core::{team, utils::get_vm_peak};
use larmorx_freesurfer_io::annotation::{AnnotationTables, annotation_to_index};
use larmorx_freesurfer_io::colortab::{ctab_find_annotation, ctab_read_default};
use larmorx_freesurfer_io::label::label_read;
use larmorx_freesurfer_io::mriio::{mri_read_volume, mri_write};
use larmorx_freesurfer_mri::mri::{MRI_INT, MRI_UCHAR, Mri, mri_alloc, mri_copy_header};
use larmorx_freesurfer_mri::tkreg::xfm_crs2xyz_tkreg;
use larmorx_freesurfer_mri::voxel::{FrameReader, mri_set_vox_val};
use larmorx_freesurfer_surf::aaa::SurfGlobals;
use larmorx_freesurfer_surf::annot::read_annotation;
use larmorx_freesurfer_surf::labelsurf::label_mark2;
use larmorx_freesurfer_surf::look::read_to_look;
use larmorx_freesurfer_surf::mht::Mht;
use larmorx_freesurfer_surf::mris::Mris;
use larmorx_freesurfer_surf::nearest::VertexGrid;
use larmorx_freesurfer_surf::views::CURRENT_VERTICES;

use super::options::{Options, Side, check, fail, help, parse};
use super::relabel::{Scene, Surface, Worker, places};
use crate::program::{self, Run};

/// The program's name as `argv[0]` gives it (recon-all runs it by name).
pub const NAME: &str = "mri_surf2volseg";
/// The slices labelled before they are stored, for each thread.
const BATCH: usize = 4;

/// `mri_surf2volseg`'s entry point: its original arguments (without the program's name), the
/// settings, the two streams; the exit status.
pub fn run(args: &[String], settings: &Settings, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    program::run(NAME, main, args, settings, out, err)
}

/// `mri_surf2volseg`'s `main`.
pub fn main(g: &mut Globals, r: &mut Run, args: &[String]) -> Result<(), Fatal> {
    let args = program::start(g, r, NAME, args)?;
    if args.is_empty() {
        return Err(help(g, r));
    }
    let Some(sdir) = r.env.get("SUBJECTS_DIR") else {
        return Err(fail(r, "ERROR: SUBJECTS_DIR not defined in environment"));
    };
    let sdir = sdir.to_string_lossy().into_owned();
    let mut env = r.env.clone();
    let o = parse(g, r, &mut env, &args, sdir)?;
    let mut own = Run {
        out: &mut *r.out,
        err: &mut *r.err,
        env: &env,
        dir: r.dir,
        lost: false,
    };
    let done = whole(g, &mut own, o);
    let lost = own.lost;
    r.lost |= lost;
    done
}

/// The run after its options.
fn whole(g: &mut Globals, r: &mut Run, mut o: Options) -> Result<(), Fatal> {
    check(r, &o)?;
    let output = o.output.clone().unwrap_or_default();
    let _ = writeln!(r.out, "SUBJECTS_DIR {}\noutvol {output}", o.sdir);
    let procs = std::thread::available_parallelism().map_or(1, |n| n.get());
    let _ = writeln!(r.out, "{procs} avail.processors, using {}", g.threads);
    let src = o.src.take();
    let ctab = o.ctab.take();
    let mut loaded = load(g, r, &o, src, ctab)?;
    let scene = Scene {
        o: &o,
        hemis: std::mem::take(&mut loaded.hemis),
        vox2ras: loaded.vox2ras,
    };
    if let Some(at) = o.test {
        return test(g, r, &scene, &mut loaded, at);
    }
    relabel_volume(g, r, &scene, &mut loaded)?;
    let status = mri_write(
        g,
        r.out,
        r.err,
        r.env,
        r.dir,
        &mut loaded.output,
        &output,
        None,
        0,
    )?;
    let _ = writeln!(r.out, "Starting Surf2VolSeg free\nfree done");
    let _ = r.out.flush();
    // (the memory goes with the process)
    larmorx_freesurfer_core::leave::leave((scene, loaded));
    let _ = writeln!(r.out, "#VMPC# {NAME} VmPeak  {}", get_vm_peak(g));
    let _ = writeln!(r.out, "{NAME} done");
    if status == NO_ERROR {
        return Ok(());
    }
    // FS-1948: FreeSurfer ends with status 0
    g.notices
        .add(&FS_1948, format!("{NAME}: {output} was not written"));
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(Fatal::Exit(1))
}

/// What `LoadData` loads.
struct Loaded {
    input: Mri,
    ribbon: Option<Mri>,
    output: Mri,
    /// `SrcSpecified`.
    given: bool,
    vox2ras: [[f32; 4]; 4],
    hemis: [Option<[Surface; 2]>; 2],
    /// [`Simple::said`].
    said: (Vec<u8>, Vec<u8>),
}

impl Loaded {
    /// What reading FreeSurfer's own table of annotations says, once.
    fn tell(&mut self, r: &mut Run) {
        let (out, err) = std::mem::take(&mut self.said);
        let _ = r.out.write_all(&out);
        let _ = r.err.write_all(&err);
    }
}

/// `LoadData()`.
fn load(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    src: Option<Mri>,
    ctab: Option<larmorx_freesurfer_mri::ctab::ColorTable>,
) -> Result<Loaded, Fatal> {
    let dir = r.dir;
    let _ = writeln!(r.out, "Loading {}", o.input);
    let input = mri_read_volume(g, r.out, r.err, r.env, dir, &o.input)?;
    let given = src.is_some();
    let Some(input) = input else {
        if !given {
            // FS-1947: the size of the volume that was not read
            g.notices.add(
                &FS_1947,
                format!("{NAME}: the segmentation {} cannot be read", o.input),
            );
            if g.notices.reproduce() {
                // (the reader's message, through `std::cerr`, wrote the standard output out)
                let _ = r.out.flush();
                return Err(r.crash());
            }
        }
        return Err(Fatal::Exit(1));
    };
    let mut output = match src {
        Some(m) => m,
        None => {
            let (w, h, d) = (input.vg.width, input.vg.height, input.vg.depth);
            let mut m = mri_alloc(g, r.out, r.err, w, h, d, MRI_INT)?;
            mri_copy_header(g, r.out, r.err, &input, Some(&mut m))?;
            m.ct = ctab_read_default(g, r.env, r.out, r.err, dir);
            m
        }
    };
    if ctab.is_some() {
        output.ct = ctab;
    }
    let vox2ras = xfm_crs2xyz_tkreg(g, r.out, r.err, &input.vg)?;
    let vox2ras = rows4x4(&vox2ras).unwrap_or_default();
    let mut ribbon = None;
    if !o.ribbon.is_empty() {
        let _ = writeln!(r.out, "Loading {}", o.ribbon);
        ribbon =
            Some(mri_read_volume(g, r.out, r.err, r.env, dir, &o.ribbon)?.ok_or(Fatal::Exit(1))?);
    }
    for (what, name, m) in [
        ("the ribbon", o.ribbon.as_str(), ribbon.as_ref()),
        ("--src's volume", "", given.then_some(&output)),
    ] {
        if let Some(m) = m
            && (m.vg.width < input.vg.width
                || m.vg.height < input.vg.height
                || m.vg.depth < input.vg.depth)
        {
            let of = |m: &Mri| format!("{}x{}x{}", m.vg.width, m.vg.height, m.vg.depth);
            let text = format!(
                "{what} {name} ({}) is smaller than the segmentation ({})",
                of(m),
                of(&input)
            );
            unfit(g, r, &text)?;
        }
    }
    let mut hemis = [None, None];
    let mut simple = Simple::default();
    for (h, side) in o.sides.iter().enumerate() {
        if side.wanted {
            hemis[h] = Some(load_side(g, r, o, side, ["lh", "rh"][h], &mut simple)?);
        }
    }
    let _ = writeln!(r.out, "Done loading");
    let _ = r.out.flush();
    Ok(Loaded {
        input,
        ribbon,
        output,
        given,
        vox2ras,
        hemis,
        said: simple.said,
    })
}

/// FS-1949: files that do not go together, which FreeSurfer reads outside their memory: refused by
/// default (`ERROR: <text>`, status 1); `reproduce` takes what lies outside as 0, or leaves it.
fn unfit(g: &mut Globals, r: &mut Run, text: &str) -> Result<(), Fatal> {
    g.notices.add(&FS_1949, format!("{NAME}: {text}"));
    if g.notices.reproduce() {
        return Ok(());
    }
    Err(fail(r, &format!("ERROR: {text}")))
}

/// FreeSurfer's own table of annotations (`annotation_to_index`), for an annotation file without a
/// colour table, and what reading it says: FreeSurfer reads it at the first voxel that needs it.
#[derive(Default)]
struct Simple {
    table: AnnotationTables,
    said: (Vec<u8>, Vec<u8>),
}

/// A hemisphere's white and pial surfaces: read, their tables of vertices made, the vertices of
/// the cortex's label marked and the others left out (`RipUnknown`), the annotation read.
fn load_side(
    g: &mut Globals,
    r: &mut Run,
    o: &Options,
    side: &Side,
    hemi: &str,
    simple: &mut Simple,
) -> Result<[Surface; 2], Fatal> {
    let dir = r.dir;
    let mut sg = SurfGlobals::default();
    let mut read = |g: &mut Globals, r: &mut Run, name: &str| -> Result<Mris, Fatal> {
        let _ = writeln!(r.out, "Loading {name}");
        read_to_look(g, &mut sg, &mut r.io(), dir, name, true)?.ok_or(Fatal::Exit(1))
    };
    let white = read(g, r, &side.white)?;
    let pial = read(g, r, &side.pial)?;
    if white.nvertices != pial.nvertices {
        let text = format!(
            "the {hemi} white and pial surfaces have {} and {} vertices",
            white.nvertices, pial.nvertices
        );
        unfit(g, r, &text)?;
    }
    let mut surfaces = [white, pial];
    let mut tables = Vec::with_capacity(2);
    for m in &surfaces {
        tables.push(Mht::create_vertex_table_resolution(
            g,
            r.err,
            m,
            CURRENT_VERTICES,
            o.hashres,
        )?);
    }
    let _ = writeln!(r.out, "Loading {}", side.cortex);
    let label =
        label_read(g, r.env, r.out, r.err, dir, None, &side.cortex)?.ok_or(Fatal::Exit(1))?;
    for m in &mut surfaces {
        label_mark2(g, &label, m);
    }
    drop(label);
    if o.rip_unknown {
        let _ = writeln!(
            r.out,
            "Ripping {hemi} vertices labeled not in {hemi}.cortex.label"
        );
        let mut ripped = 0;
        for v in 0..usize::try_from(surfaces[0].nvertices).unwrap_or(0) {
            if surfaces[0].vertex(v).marked2 != 0 {
                continue;
            }
            for m in &mut surfaces {
                if (v as i64) < i64::from(m.nvertices) {
                    m.vertex_mut(v).ripflag = 1;
                }
            }
            ripped += 1;
        }
        let _ = writeln!(r.out, "  ripped {ripped} vertices from {hemi} hemi");
    }
    if !side.annot.is_empty() {
        let _ = writeln!(r.out, "Loading {}", side.annot);
        for (m, what) in surfaces.iter_mut().zip(["white", "pial"]) {
            if read_annotation(g, &mut sg, &mut r.io(), dir, m, &side.annot, -1, None)? != NO_ERROR
            {
                return Err(fail(
                    r,
                    &format!("ERROR: MRISreadAnnotation() {what} failed {}", side.annot),
                ));
            }
        }
    }
    let mut made = Vec::with_capacity(2);
    for (mris, table) in surfaces.into_iter().zip(tables) {
        let ids = if o.fix_presurf {
            Vec::new()
        } else {
            places(&mris, |annot| match &mris.ct {
                Some(ct) => ctab_find_annotation(ct, annot),
                None => annotation_to_index(
                    g,
                    r.env,
                    &mut simple.said.0,
                    &mut simple.said.1,
                    dir,
                    &mut simple.table,
                    annot,
                ),
            })
        };
        let at = table.vertex_positions(&mris).ok_or(Fatal::Exit(1))?;
        made.push(Surface {
            grid: VertexGrid::new(&mris),
            at,
            table,
            ids,
            mris,
        });
    }
    let pial = made.pop();
    Ok([made.pop(), pial].map(|s| s.expect("two surfaces")))
}

/// A voxel's label as FreeSurfer's `int`, 0 outside the volume (FS-1949).
fn label_at(m: Option<&FrameReader>, [c, r, s]: [i32; 3]) -> i32 {
    m.and_then(|m| m.get(c, r, s))
        .map_or(0, |x| double_to_int_x86(f64::from(x)))
}

/// `--crs-test`: one voxel's label found, its lines printed.
fn test(
    g: &mut Globals,
    r: &mut Run,
    scene: &Scene,
    loaded: &mut Loaded,
    at: [i32; 3],
) -> Result<(), Fatal> {
    let _ = writeln!(
        r.out,
        "Running crs test with {} {} {} {}",
        at[0],
        at[1],
        at[2],
        i32::from(scene.o.debug)
    );
    let mut w = Worker::new(g.clone());
    let vol = label_at(loaded.input.frame_reader(0).as_ref(), at);
    let ribbon = loaded.ribbon.as_ref().and_then(|m| m.frame_reader(0));
    let done = scene.relabel(&mut w, at, vol, label_at(ribbon.as_ref(), at));
    if w.untabled < i32::MAX {
        loaded.tell(r);
    }
    let _ = r.out.write_all(w.text.as_bytes());
    let _ = r.err.write_all(&w.err);
    *g = w.g;
    done?;
    let _ = writeln!(r.out, "Done test");
    Ok(())
}

/// A slice labelled: its new labels (row by row), the voxels whose label changed, the searches made
/// again for them.
struct Slice {
    s: i32,
    labels: Vec<i32>,
    changed: i64,
    ndotcheck: i32,
}

/// `RelabelSegVol()`: every voxel labelled, slice by slice on the run's threads (with `--debug` on
/// one, column by column as FreeSurfer, each voxel's lines after its column's number); the columns
/// counted on standard output. FS-1950: FreeSurfer's `nrelabeled` is always 0.
fn relabel_volume(
    g: &mut Globals,
    r: &mut Run,
    scene: &Scene,
    loaded: &mut Loaded,
) -> Result<(), Fatal> {
    let (w, h, d) = (
        loaded.input.vg.width,
        loaded.input.vg.height,
        loaded.input.vg.depth,
    );
    let (mut changed, mut checks) = (0i64, 0i32);
    let number = |r: &mut Run, c: i32| {
        let _ = write!(r.out, "{c:3} ");
        if c % 20 == 19 {
            let _ = writeln!(r.out);
        }
        let _ = r.out.flush();
    };
    if scene.o.debug {
        let mut worker = Worker::new(g.clone());
        for c in 0..w {
            number(r, c);
            for y in 0..h {
                for s in 0..d {
                    let at = [c, y, s];
                    let vol = label_at(loaded.input.frame_reader(0).as_ref(), at);
                    let rib = loaded.ribbon.as_ref().and_then(|m| m.frame_reader(0));
                    let new = scene.relabel(&mut worker, at, vol, label_at(rib.as_ref(), at));
                    if worker.untabled == c {
                        loaded.tell(r);
                    }
                    let _ = r.out.write_all(worker.text.as_bytes());
                    let _ = r.err.write_all(&worker.err);
                    worker.text.clear();
                    worker.err.clear();
                    let new = new.inspect_err(|_| g.clone_from(&worker.g))?;
                    if !loaded.given || new != vol {
                        store(g, r.err, &mut loaded.output, at, new)?;
                    }
                    if new != vol {
                        changed += 1;
                        checks = checks.wrapping_add(worker.ndotcheck);
                    }
                }
            }
        }
        *g = worker.g;
    } else {
        let input = &loaded.input;
        let ribbon = loaded.ribbon.as_ref();
        let threads = g.threads.max(1);
        let known = g.notices.as_slice().len();
        let slice = |w1: &mut Worker, s: i32| -> Result<Slice, Fatal> {
            let mut one = Slice {
                s,
                labels: slice_labels(Some(input), w, h, s),
                changed: 0,
                ndotcheck: 0,
            };
            let ribs = slice_labels(ribbon, w, h, s);
            for (k, label) in one.labels.iter_mut().enumerate() {
                let (vol, rib) = (*label, ribs[k]);
                if vol == 0 && rib == 0 {
                    // (background, in every mode: kept)
                    continue;
                }
                let at = [k as i32 % w, k as i32 / w, s];
                *label = scene.relabel(w1, at, vol, rib)?;
                if *label != vol {
                    one.changed += 1;
                    one.ndotcheck = one.ndotcheck.wrapping_add(w1.ndotcheck);
                }
            }
            Ok(one)
        };
        // each thread with its own state (a copy of the run's costs more than a slice); a batch's
        // slices dealt to the threads in turn, then stored
        let mut workers: Vec<Worker> = (0..threads).map(|_| Worker::new(g.clone())).collect();
        let mut end = Ok(());
        for from in (0..d).step_by(BATCH * threads) {
            let to = (from + (BATCH * threads) as i32).min(d);
            let items: Vec<(i32, Worker)> = (from..).zip(workers.drain(..)).collect();
            let made = team::map(threads, items, |(first, mut own)| {
                let slices: Vec<_> = (first..to)
                    .step_by(threads)
                    .map(|s| slice(&mut own, s))
                    .collect();
                (own, slices)
            });
            for (mut own, slices) in made {
                let _ = r.err.write_all(&own.err);
                own.err.clear();
                workers.push(own);
                for one in slices {
                    match one {
                        Ok(one) => {
                            changed += one.changed;
                            checks = checks.wrapping_add(one.ndotcheck);
                            store_slice(
                                g,
                                r.err,
                                input,
                                &mut loaded.output,
                                loaded.given,
                                one.s,
                                &one.labels,
                            )?;
                        }
                        Err(e) => end = Err(e),
                    }
                }
            }
            if end.is_err() {
                break;
            }
        }
        // (in the order of the defects' numbers, the same for any thread count)
        let mut told: Vec<_> = workers
            .iter()
            .flat_map(|w| w.g.notices.as_slice()[known..].iter().cloned())
            .collect();
        told.sort_by_key(|n| n.defect.id);
        g.notices.extend(told);
        let untabled = workers.iter().map(|w| w.untabled).min();
        for c in 0..w {
            number(r, c);
            if untabled == Some(c) {
                loaded.tell(r);
            }
        }
        end?;
    }
    let shown = if changed != 0 {
        g.notices.add(
            &FS_1950,
            format!("{NAME}: {changed} voxels were given another label (FreeSurfer prints nrelabeled = 0)"),
        );
        if g.notices.reproduce() { 0 } else { changed }
    } else {
        0
    };
    let _ = write!(r.out, "\nnrelabeled = {shown}\nndotcheck = {checks}\n");
    Ok(())
}

/// The labels of a slice of `w` columns and `h` rows, row by row, as [`label_at`] gives each (0
/// without a volume).
fn slice_labels(m: Option<&Mri>, w: i32, h: i32, s: i32) -> Vec<i32> {
    let n = (w * h).max(0) as usize;
    let Some(m) = m else {
        return vec![0; n];
    };
    // (the usual types of a segmentation, read in one piece)
    if (m.vg.width, m.vg.height) == (w, h)
        && (0..m.vg.depth).contains(&s)
        && let Some(b) = &m.chunk
    {
        let k = s as usize * n;
        match m.mtype {
            MRI_UCHAR => {
                if let Some(b) = b.get(k..k + n) {
                    return b.iter().map(|&x| i32::from(x)).collect();
                }
            }
            MRI_INT => {
                if let Some(b) = b.get(4 * k..4 * (k + n)) {
                    // (through the `float` MRIgetVoxVal gives)
                    return b
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|x| double_to_int_x86(f64::from(i32::from_le_bytes(*x) as f32)))
                        .collect();
                }
            }
            _ => {}
        }
    }
    let reader = m.frame_reader(0);
    (0..h)
        .flat_map(|r| (0..w).map(move |c| [c, r, s]))
        .map(|at| label_at(reader.as_ref(), at))
        .collect()
}

/// `MRIsetVoxVal(outvolseg, c, r, s, 0, newsegid)`, a voxel outside the volume left out (FS-1949).
fn store(
    g: &mut Globals,
    err: &mut dyn Write,
    m: &mut Mri,
    [c, r, s]: [i32; 3],
    new: i32,
) -> Result<(), Fatal> {
    if c < m.vg.width && r < m.vg.height && s < m.vg.depth {
        mri_set_vox_val(g, err, m, c, r, s, 0, new as f32, 0)?;
    }
    Ok(())
}

/// A slice's labels stored: into the new volume of `int` all of them, into `--src`'s (`given`) those
/// that changed.
fn store_slice(
    g: &mut Globals,
    err: &mut dyn Write,
    input: &Mri,
    output: &mut Mri,
    given: bool,
    s: i32,
    labels: &[i32],
) -> Result<(), Fatal> {
    let (w, h) = (input.vg.width, input.vg.height);
    let start = s as usize * labels.len() * 4;
    if !given
        && output.mtype == MRI_INT
        && let Some(voxels) = output
            .chunk
            .as_mut()
            .and_then(|c| c.get_mut(start..start + labels.len() * 4))
    {
        for (to, &l) in voxels.as_chunks_mut::<4>().0.iter_mut().zip(labels) {
            // (through the `float` MRIsetVoxVal takes)
            *to = ((l as f32) as i32).to_le_bytes();
        }
        return Ok(());
    }
    let reader = input.frame_reader(0);
    for (k, &new) in labels.iter().enumerate() {
        let at = [k as i32 % w, k as i32 / w, s];
        if !given || new != label_at(reader.as_ref(), at) {
            store(g, err, output, at, new)?;
        }
    }
    debug_assert_eq!(labels.len(), (w * h) as usize);
    Ok(())
}
