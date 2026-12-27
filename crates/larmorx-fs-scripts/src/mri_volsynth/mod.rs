// SPDX-License-Identifier: Apache-2.0
//! `mri_volsynth` (`specs/mri_volsynth.md`): a volume made from nothing: random numbers of a distribution, a constant, a shape, a voxel's own
//! numbers, on a grid of its options or of another volume.
//!
//! [`options`] reads the command line, [`draws`] makes the values, [`fourier`] smooths through the Fourier transform, [`residuals`] is the option
//! that is a program of its own.

mod draws;
mod fourier;
mod options;
mod residuals;

use std::time::{SystemTime, UNIX_EPOCH};

use larmorx_core::defects::{
    FS_2001, FS_2002, FS_2005, FS_2006, FS_2007, FS_2009, FS_2010, FS_2012,
};
use larmorx_fs_core::io::cstream::CFile;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::read::mris_read;
use larmorx_fs_surf::{Surface, values};
use larmorx_fs_volumes::input::Reader;
use larmorx_fs_volumes::text::doubles;
use larmorx_fs_volumes::voxels::Reading;

use crate::{ABORTED, CRASHED};
use draws::{Made, synthesize, with_header};
use options::{Asked, Options, lacking, parse, usage};

/// The usage, and after its last line the help.
const HELP: &str = include_str!("help.txt");
/// The usage's last line.
const USAGE_ENDS: &str = "   --ctab colortable : embed ctab\n\n";
/// A spike's height.
const SPIKE: f32 = 1e9;
/// FreeSurfer's buffer for the names that `--curv` makes.
const BUFFER: usize = 1000;

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let args = argv.get(1..).unwrap_or_default();
    if args.is_empty() {
        return Ok(usage(p));
    }
    match parse(p, args)? {
        Asked::Volume(o) => run(p, *o),
        Asked::Residuals(names) => residuals::noise(p, &names),
    }
}

/// An error on standard output, status 1.
fn ended(p: &mut Process, text: &str) -> Stop {
    p.put_out(format!("{text}\n").as_bytes());
    Stop::Exit(1)
}

/// An error that FreeSurfer does not tell, status 1.
fn refused(p: &mut Process, text: &str) -> Stop {
    p.put_err(format!("ERROR: mri_volsynth: {text}\n").as_bytes());
    Stop::Exit(1)
}

/// Where the volume goes.
enum Out {
    /// Nowhere.
    None,
    File(Vec<u8>, i32),
    /// A file of one value a vertex, beside this surface.
    Values(Vec<u8>, Box<Surface>),
}

fn run(p: &mut Process, mut o: Options) -> Result<i32, Stop> {
    if o.curvature.is_some() && o.template.is_some() {
        return Err(ended(p, "ERROR: cannot use --temp and --curv"));
    }
    if o.written && o.out.is_none() {
        return Err(ended(
            p,
            "A volume path must be supplied unless --no-output",
        ));
    }
    if o.seed < 0 {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default();
        o.seed = now.as_secs() as i64 + i64::from(now.subsec_micros());
    }
    if let Some(name) = o.seed_file.clone() {
        let Ok(mut file) = CFile::open(&name, b"w") else {
            p.put_out(&[b"ERROR: cannot open seed file ", &name[..], b"\n"].concat());
            return Err(Stop::Exit(1));
        };
        file.write_bytes(format!("{}\n", o.seed).as_bytes());
        let _ = file.close();
    }
    let curvature = o.curvature.clone();
    let mut surface = None;
    if let Some((subject, hemi)) = &curvature {
        if o.frames > 1 {
            return Err(ended(
                p,
                "ERROR: cannot have more than 1 frame with curv output",
            ));
        }
        surface = Some(beside(p, &mut o, subject, hemi)?);
    }
    let precision = precision(p, &o)?;
    let out = destination(p, &o, surface)?;
    told(p, &o);

    let template = match o.template.clone() {
        Some((name, format)) => Some(header(p, &name, format)?),
        None => None,
    };
    let (size, voxel) = grid(p, &o, template.as_ref());
    if template.is_some() && (o.sized || o.resized) {
        // (FreeSurfer makes a header of that size, with a message for a size of 0)
        p.mri_alloc_header(size[0], size[1], size[2], types::FLOAT, size[3].max(1))?;
    }
    if template.is_some() && o.spike > 0 && o.spike >= size[3] {
        return Err(no_such_frame(p, o.spike, size[3]));
    }
    let points = converted(p, &o, template.as_ref())?;
    p.put_out(b"Synthesizing\n");
    p.srand48(o.seed);
    if size.iter().any(|&n| n <= 0) {
        if p.mode().fix() {
            p.note(&FS_2009, "an error, status 1");
            return Err(refused(
                p,
                "a volume needs --template, or --dim with sizes above 0",
            ));
        }
        p.note(&FS_2009, "a volume without voxels");
    }
    let sizes = [voxel[0], voxel[1], voxel[2]];
    let Made { mut volume, field } = synthesize(p, &o, size, sizes, template.is_some(), &points)?;
    let mut frames = volume.nframes;
    if template.is_some() && (1..frames).contains(&o.frames) {
        // (a volume of a voxel's own numbers with fewer of them)
        frames = o.frames;
        let count = volume.vox_per_vol as usize * frames as usize * 4;
        volume.voxels.iter_mut().for_each(|v| v.truncate(count));
        volume
            .frames
            .iter_mut()
            .for_each(|f| f.truncate(frames as usize));
        volume.vox_total = volume.vox_per_vol * frames as u64;
        volume.bytes_total = volume.vox_total * 4;
    }
    match &template {
        Some(t) => {
            with_header(p, t, &mut volume)?;
            (volume.kind, volume.nframes) = (types::FLOAT, frames);
            let g = &mut volume.geom;
            (g.width, g.height, g.depth) = (size[0], size[1], size[2]);
            if o.voxel_given {
                (g.xsize, g.ysize, g.zsize) = (voxel[0], voxel[1], voxel[2]);
                volume.tr = voxel[3];
            }
            if let Some(tr) = o.repetition {
                volume.tr = tr;
            }
        }
        None => placed(p, &o, &mut volume)?,
    }
    let mut status = after(p, &o, &mut volume, field, template.as_ref())?;
    if let Some(kind) = precision {
        let name = o
            .precision
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        p.put_out(&[b"Changing precision to ", &name[..], b" (no rescale)\n"].concat());
        if kind != types::FLOAT
            && let Some(m) = p.mri_seq_change_type(&mut volume, kind, 0.0, 0.0, 1)?
        {
            volume = m;
        }
    }
    if let Some(name) = &o.table {
        p.put_out(&[b"Embedding ctab from ", &name[..], b"\n"].concat());
        volume.ct = p.ctab_read_ascii(name);
        if volume.ct.is_none() {
            return Ok(1);
        }
    }
    match out {
        Out::None => {}
        Out::File(name, kind) => {
            p.put_out(b"Saving\n");
            if p.mri_write_type(&mut volume, &name, kind, -1)? != 0 {
                let text = [b"ERROR: MRIwriteAnyFormat: could not write to ", &name[..]];
                p.put_out(&[&text.concat()[..], b"\n"].concat());
                return Ok(1);
            }
        }
        Out::Values(name, s) => {
            p.put_out(b"Saving\nSaving in curv format\n");
            let mut v = vec![0f32; volume.vox_per_vol as usize];
            Reading::of(p, &volume, 0)?.read(0, &mut v);
            if v.len() == s.mesh.vertices() {
                values::write_values(p, &s, &v, &name)?;
            } else {
                p.put_out(b"ERROR: MRIScopyMRI: Surf/Src dimension mismatch.\n");
                status = failed(p, "the thickness file is another surface's");
                if status == 0 {
                    // (FreeSurfer writes what the surface has: nothing)
                    v = vec![0.0; s.mesh.vertices()];
                    values::write_values(p, &s, &v, &name)?;
                }
            }
        }
    }
    if let Some(name) = &o.squares {
        squares(p, &volume, name)?;
    }
    Ok(status)
}

/// `--curv`: the surface whose values are made, its thickness file as the template.
fn beside(p: &mut Process, o: &mut Options, subject: &[u8], hemi: &[u8]) -> Result<Surface, Stop> {
    let folder = p.env.get("SUBJECTS_DIR").unwrap_or(b"(null)").to_vec();
    let within = |name: &[u8]| [&folder[..], b"/", subject, b"/surf/", hemi, b".", name].concat();
    let (thickness, original) = (within(b"thickness"), within(b"orig"));
    if thickness.len() >= BUFFER {
        let reproduce = p.mode().reproduce();
        let told = ["the whole names", "FreeSurfer's abort"];
        p.note(&FS_2012, told[usize::from(reproduce)]);
        if reproduce {
            return Err(Stop::Exit(ABORTED));
        }
    }
    p.put_out(&[b"Loading ", &original[..], b"\n"].concat());
    let surface = mris_read(p, &original, true)?.ok_or(Stop::Exit(1))?;
    o.template = Some((thickness, Some(b"curv".to_vec())));
    Ok(surface)
}

fn destination(p: &mut Process, o: &Options, surface: Option<Surface>) -> Result<Out, Stop> {
    let Some((name, format)) = o.out.clone() else {
        // (its name is looked at, written or not)
        return Err(lacking(p, "--no-output needs --o"));
    };
    if let Some(s) = surface {
        return Ok(if o.written {
            Out::Values(name, Box::new(s))
        } else {
            Out::None
        });
    }
    let kind = match &format {
        Some(word) => p.string_to_type(word),
        None => p.mri_identify(&name),
    };
    if kind == ftype::UNKNOWN {
        p.put_out(&[b"ERROR: cannot determine format of ", &name[..], b"\n"].concat());
        return Err(Stop::Exit(1));
    }
    Ok(if o.written {
        Out::File(name, kind)
    } else {
        Out::None
    })
}

fn precision(p: &mut Process, o: &Options) -> Result<Option<i32>, Stop> {
    let Some(word) = &o.precision else {
        return Ok(None);
    };
    let kinds = [
        (&b"uchar"[..], types::UCHAR),
        (b"short", types::SHORT),
        (b"int", types::INT),
        (b"float", types::FLOAT),
    ];
    match kinds
        .iter()
        .find(|(name, _)| word.eq_ignore_ascii_case(name))
    {
        Some((_, kind)) => Ok(Some(*kind)),
        None => {
            p.put_out(&[b"ERROR: precision ", &word[..], b" not supported\n"].concat());
            Err(Stop::Exit(1))
        }
    }
}

/// The settings, as the program prints them.
fn told(p: &mut Process, o: &Options) {
    let null = b"(null)".to_vec();
    let out = o.out.as_ref();
    let name = out.map_or(&null, |(name, _)| name);
    let format = out.and_then(|(_, f)| f.as_ref()).unwrap_or(&null);
    p.put_out(&[b"volid    ", &name[..], b"\nvolfmt   ", format, b"\n"].concat());
    match &o.template {
        None => {
            let [c, r, s, f] = o.size;
            p.put_out(format!("dim    {c:3} {r:3} {s:3} {f:3}\n").as_bytes());
            let line = |p: &mut Process, title: &str, v: &[f32]| {
                let text = format!("{title}{}\n", vec!["%6.4f"; v.len()].join(" "));
                let v: Vec<f64> = v.iter().map(|&v| v.into()).collect();
                p.put_out(&doubles(&text, &v));
            };
            line(p, "res      ", &o.voxel);
            line(p, "c_ras    ", &o.centre);
            line(p, "col   dircos  ", &o.cosines[0]);
            line(p, "row   dircos  ", &o.cosines[1]);
            line(p, "slice dircos  ", &o.cosines[2]);
        }
        Some((name, _)) => {
            p.put_out(&[b"Using ", &name[..], b" as template\n"].concat());
            if o.frames > 0 {
                p.put_out(format!("nframes = {}\n", o.frames).as_bytes());
            }
        }
    }
    let deviation = deviation(o);
    p.put_out(&doubles(
        "fwhm = %g, gstd  = %g\n",
        &[o.width, deviation.into()],
    ));
    p.put_out(format!("seed {}\n", o.seed).as_bytes());
    p.put_out(&[b"pdf   ", &o.distribution[..], b"\n"].concat());
    let (curvature, absolute) = (i32::from(o.curvature.is_some()), i32::from(o.absolute));
    let (spike, level) = (o.spike, p.gdiag_no);
    p.put_out(
        format!(
            "SpikeTP {spike}\nDoCurv {curvature}\nDoAbs  {absolute}\nDiagnostic Level {level}\n"
        )
        .as_bytes(),
    );
}

/// The smoothing's standard deviation, mm.
fn deviation(o: &Options) -> f32 {
    (o.width / larmorx_core::math::log(256.0).sqrt()) as f32
}

/// The template's header.
fn header(p: &mut Process, name: &[u8], format: Option<Vec<u8>>) -> Result<Mri, Stop> {
    p.put_out(b"INFO: reading template header\n");
    let kind = match &format {
        Some(word) => p.string_to_type(word),
        None => ftype::UNKNOWN,
    };
    let Some(m) = p.mri_read_header(name, kind)? else {
        p.put_out(&[b"ERROR: reading ", name, b" header\n"].concat());
        return Err(Stop::Exit(1));
    };
    Ok(m)
}

/// The size, the voxels and the repetition time (§2).
fn grid(p: &mut Process, o: &Options, template: Option<&Mri>) -> ([i32; 4], [f32; 4]) {
    let (mut size, mut voxel) = (o.size, o.voxel);
    let Some(t) = template else {
        if let Some(tr) = o.repetition {
            voxel[3] = tr;
        }
        return (size, voxel);
    };
    let g = &t.geom;
    let (own, sizes) = ([g.width, g.height, g.depth], [g.xsize, g.ysize, g.zsize]);
    if o.resized {
        for k in 0..3 {
            size[k] = p.nint(f64::from(own[k] as f32 * sizes[k] / voxel[k]));
        }
        (size[3], voxel[3]) = (t.nframes, t.tr);
    } else if !o.sized {
        size = [own[0], own[1], own[2], t.nframes];
    }
    if !o.voxel_given {
        voxel = [sizes[0], sizes[1], sizes[2], t.tr];
    }
    if o.frames > 0 {
        size[3] = o.frames;
    }
    (size, voxel)
}

/// The control points in the template's voxels.
fn converted(p: &mut Process, o: &Options, template: Option<&Mri>) -> Result<Vec<[f32; 3]>, Stop> {
    let (Some(points), Some(t)) = (&o.points, template) else {
        return Ok(Vec::new());
    };
    p.put_out(b"Converting control points to voxel space\n");
    let to_voxel = if points.use_real_ras != 0 {
        p.extract_r_to_i(&t.geom)?
    } else {
        let k = p.vox2ras_tkreg(&t.geom)?;
        p.inverse_of(&k)?
    };
    let Some(m) = to_voxel else {
        return Err(Stop::Exit(1));
    };
    let place = |q: &[f64; 3]| {
        let [x, y, z] = q.map(|v| v as f32);
        [1, 2, 3].map(|r| m.at(r, 1) * x + m.at(r, 2) * y + m.at(r, 3) * z + m.at(r, 4))
    };
    Ok(points.points.iter().map(place).collect())
}

/// A volume of the options' own geometry.
fn placed(p: &mut Process, o: &Options, m: &mut Mri) -> Result<(), Stop> {
    let g = &mut m.geom;
    (g.xsize, g.ysize, g.zsize) = (o.voxel[0], o.voxel[1], o.voxel[2]);
    [g.x, g.y, g.z] = o.cosines;
    g.ras_good_flag = 1;
    m.tr = o.repetition.unwrap_or(o.voxel[3]);
    match o.first {
        Some(first) => {
            let [r, a, s] = first.map(f64::from);
            p.p0_to_cras(&mut m.geom, r, a, s)?;
        }
        None => m.geom.c = o.centre,
    }
    Ok(())
}

/// The end at a time point that is not there.
fn no_such_frame(p: &mut Process, n: i32, frames: i32) -> Stop {
    let text = format!("ERROR: SpikeTP = {n} >= mritemp->nframes = {frames}");
    ended(p, &text)
}

/// A step that failed: FreeSurfer goes on, status 0 (FS-2010).
fn failed(p: &mut Process, what: &str) -> i32 {
    let reproduce = p.mode().reproduce();
    let told = ["status 1", "status 0"];
    p.note(&FS_2010, told[usize::from(reproduce)]);
    if !reproduce {
        p.put_err(format!("ERROR: mri_volsynth: {what}\n").as_bytes());
    }
    i32::from(!reproduce)
}

/// What is done to the values (§4, steps 1 to 5): the status so far.
fn after(
    p: &mut Process,
    o: &Options,
    m: &mut Mri,
    field: Option<draws::Field>,
    template: Option<&Mri>,
) -> Result<i32, Stop> {
    let threads = p.io_threads();
    let mut status = 0;
    if o.width > 0.0 {
        let deviation = deviation(o);
        if o.fourier {
            p.put_out(b"Smoothing with FFT \n");
            transformed(p, m, deviation, threads)?;
        } else {
            p.put_out(b"Smoothing\n");
            let norm = i32::from(o.normalised);
            // (each of its threads holds eight rows of every slice, 2 MB here: two threads keep the memory near FreeSurfer's, and the
            // values take longer than the smoothing. A diagnostic level names the threads.)
            let few = if p.gdiag_no > 0 {
                threads
            } else {
                threads.min(2)
            };
            let made = p.mri_gaussian_smooth(m, deviation.into(), norm, Dst::Src, few)?;
            if matches!(made, larmorx_fs_core::volume::VolOut::Nothing) {
                status = failed(p, "--nogmnnorm: nothing is smoothed");
                if status != 0 {
                    return Err(Stop::Exit(1));
                }
            }
        }
        if o.rescaled {
            p.put_out(b"Rescaling\n");
            if let Some(f) = field {
                rescale(p, o, m, f);
            }
        }
    }
    let count = m.vox_per_vol as usize;
    let change = |m: &mut Mri, of: &mut dyn FnMut(usize, f32) -> f32| {
        let voxels = m.voxels.as_deref_mut().unwrap_or_default();
        for (k, to) in voxels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *to = of(k, f32::from_le_bytes(*to)).to_le_bytes();
        }
    };
    if let Some([low, high]) = o.heteroscedastic {
        p.put_out(&doubles("Applying HSC %f %f\n", &[low, high]));
        let draws: Vec<f64> = (0..m.nframes)
            .map(|_| (high - low) * p.drand48_state().drand48() + low)
            .collect();
        change(m, &mut |k, v| (f64::from(v) * draws[k / count]) as f32);
    }
    if o.offset {
        p.put_out(b"Adding offset\n");
        let Some((name, _)) = o.template.as_ref().filter(|_| template.is_some()) else {
            return Err(lacking(p, "--offset needs --template"));
        };
        let Some(whole) = Reader::default().read_named(p, name)? else {
            return Err(Stop::Exit(1));
        };
        let f = if o.middle_offset {
            whole.nframes / 2
        } else {
            0
        };
        p.put_out(format!("Offset frame {f}\n").as_bytes());
        let (a, b) = (&whole.geom, &m.geom);
        if (a.width, a.height, a.depth) == (b.width, b.height, b.depth) {
            let mut add = vec![0f32; count];
            Reading::of(p, &whole, f)?.read(0, &mut add);
            change(m, &mut |k, v| v + add[k % count]);
        } else {
            p.put_out(b"ERROR: fMRIaddOffset: input/offset dim mismatch\n");
            status = failed(p, "--offset: the template has another size");
            if status != 0 {
                return Err(Stop::Exit(1));
            }
        }
    }
    if o.spike_given && o.spike == 0 {
        let reproduce = p.mode().reproduce();
        let told = ["time point 0 set", "nothing"];
        p.note(&FS_2001, told[usize::from(reproduce)]);
    }
    if o.spike > 0 && o.spike >= m.nframes {
        let reproduce = p.mode().reproduce();
        let what = ["the error", "FreeSurfer's crash"];
        p.note(&FS_2002, what[usize::from(reproduce)]);
        if reproduce {
            return Err(Stop::Exit(CRASHED));
        }
        return Err(no_such_frame(p, o.spike, m.nframes));
    }
    if o.spike > 0 || (o.spike_given && o.spike == 0 && p.mode().fix()) {
        p.put_out(format!("Spiking time point {}\n", o.spike).as_bytes());
        let at = o.spike as usize;
        change(m, &mut |k, v| if k / count == at { SPIKE } else { v });
    }
    if o.absolute {
        p.put_out(b"Computing absolute value\n");
        change(m, &mut |_, v| v.abs());
    }
    Ok(status)
}

/// `--fft` (FS-2006, FS-2007).
fn transformed(p: &mut Process, m: &mut Mri, deviation: f32, threads: usize) -> Result<(), Stop> {
    let g = &m.geom;
    let size = [g.width, g.height, g.depth].map(|n| n.max(1) as usize);
    let voxel = [g.xsize, g.ysize, g.zsize].map(f64::from);
    let edge = fourier::edge(size);
    if edge == 1 {
        p.put_out(b"FFT : 1D -\n");
        p.put_out(b"FFT Error: length < cMinLength\n");
        return Err(Stop::Exit(1));
    }
    if !fourier::powers(size) {
        let text =
            format!("The dimension is not a power of 2. Build a new image (size : {edge})\n");
        p.put_out(text.as_bytes());
    } else if size != [edge; 3] {
        p.note(&FS_2007, "the volume in a cube");
    }
    let s = f64::from(deviation);
    let reproduce = p.mode().reproduce();
    let told = [
        "the kernel normalised, its width in mm",
        "the kernel as it is, its width in voxels",
    ];
    p.note(&FS_2006, told[usize::from(reproduce)]);
    let (deviations, gain) = if reproduce {
        let height = larmorx_core::math::exp(1.0 / (s * s));
        let below = (2.0 * std::f64::consts::PI).sqrt() * s;
        ([s; 3], height / below)
    } else {
        (voxel.map(|v| s / v), 1.0)
    };
    let count = m.vox_per_vol as usize;
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    for frame in voxels.chunks_exact_mut(4 * count) {
        let words = frame.as_chunks_mut::<4>().0;
        let mut v: Vec<f32> = words.iter().map(|w| f32::from_le_bytes(*w)).collect();
        fourier::smooth(&mut v, size, deviations, gain, !reproduce, threads);
        for (w, v) in words.iter_mut().zip(v) {
            *w = v.to_le_bytes();
        }
    }
    p.put_out(b"FFT : 1D - 2D - 3D\nGaussian FFT : 1D - 2D - 3D\ninverse FFT : 1D - 2D - 3D\n");
    Ok(())
}

/// A field shifted and scaled to its distribution's mean and standard deviation (FS-2005).
fn rescale(p: &mut Process, o: &Options, m: &mut Mri, field: draws::Field) {
    use draws::Field;
    let theirs = match &o.distribution[..] {
        b"F" => Field::T(f64::from(o.numerator)),
        b"tr" => Field::Chi2(f64::from(o.freedom)),
        b"Fr" => Field::Chi2(f64::from(o.freedom)),
        _ => field,
    };
    let mut to = field.moments();
    if theirs != field {
        let reproduce = p.mode().reproduce();
        let told = [
            "the distribution's own mean and deviation",
            "another distribution's",
        ];
        p.note(&FS_2005, told[usize::from(reproduce)]);
        if reproduce {
            to = theirs.moments();
        }
    }
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    let words = voxels.as_chunks_mut::<4>().0;
    let values = || words.iter().map(|w| f64::from(f32::from_le_bytes(*w)));
    let n = words.len() as f64;
    let (sum, squares) = values().fold((0.0, 0.0), |(s, q), v| (s + v, q + v * v));
    let mean = sum / n;
    let deviation = (squares / n - mean * mean).sqrt();
    for w in words.iter_mut() {
        let v = f64::from(f32::from_le_bytes(*w));
        let v = (v - mean) * (to[1] / deviation) + to[0];
        *w = (v as f32).to_le_bytes();
    }
}

/// `--sum2`: the sum of every voxel's square, printed and in a file.
fn squares(p: &mut Process, m: &Mri, name: &[u8]) -> Result<(), Stop> {
    let mut sum = 0f64;
    for f in 0..m.nframes {
        let mut v = vec![0f32; m.vox_per_vol as usize];
        Reading::of(p, m, f)?.read(0, &mut v);
        sum = v.iter().fold(sum, |s, &v| s + f64::from(v) * f64::from(v));
    }
    let Ok(mut file) = CFile::open(name, b"w") else {
        p.put_out(&[b"ERROR: opening ", name, b"\n"].concat());
        return Err(Stop::Exit(1));
    };
    p.put_out(&doubles(
        "sum2all: %20.10f\nvrf: %20.10f\n",
        &[sum, 1.0 / sum],
    ));
    file.write_bytes(&doubles("%20.10f\n", &[sum]));
    let _ = file.close();
    Ok(())
}
