// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2vol` (`specs/mri_vol2vol.md`): a volume resampled onto another's grid by a registration, a
//! morph or both.
//!
//! [`options`] reads the command line; [`registration`] makes the matrix between the two volumes;
//! [`crate::regrid`] resamples; [`morph`] and [`cost`] do what follows a morph and the cost of a
//! boundary; [`alone`] holds the options that are programs of their own.

mod alone;
mod cost;
mod fill;
mod morph;
mod options;
mod registration;

use larmorx_core::defects::{
    FS_07, FS_1177, FS_1178, FS_1179, FS_1180, FS_1181, FS_1182, FS_1183, FS_1747, FS_2194,
};
use larmorx_fs_core::files::{last_separator, path_of};
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::names::{interp_code, precision_string};
use larmorx_fs_core::mri::{Mri, Region, VolGeom, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{div64, mul32, mul64, narrow, widen};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use crate::formats::AnyFormat;
use crate::input::Reader;
use crate::regrid;
use crate::text::doubles;
use crate::voxels::Reading;
use options::Options;
use registration::{subject_folder, times};

const PROGRAM: &str = "mri_vol2vol";
const USAGE: &[u8] = include_bytes!("usage.txt");
/// What `--help` says after the usage.
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let (versions, mut words) = p.handle_version_option(argv, PROGRAM.as_bytes());
    if versions > 0 {
        if words.len() <= 1 {
            return Ok(0);
        }
        // (FreeSurfer goes on with as many arguments as before: the last places keep the last one)
        let what = "the last argument again for each version option";
        if tell(
            p,
            &FS_07,
            what,
            "the arguments left after the version options",
        ) {
            let last = argv.last().cloned().unwrap_or_default();
            words.extend(std::iter::repeat_n(last, versions));
        }
    }
    p.diag_init();
    if p.mode().reproduce() {
        // (by default only where a file of it is read: FS-2023)
        registration::package_folder(p)?;
    }
    let args = words.get(1..).unwrap_or_default();
    if args.is_empty() {
        p.put_out(USAGE);
        return Ok(1);
    }
    let mut o = options::parse(p, args)?;
    if o.downsample.is_some_and(|by| by[0] == 0) && p.mode().reproduce() {
        // (FreeSurfer knows by the first factor whether the option was given)
        p.note(&FS_1179, "a first factor of 0: no --downsample");
        o.downsample = None;
    }
    let method = check(p, &mut o)?;
    if o.soap.is_none() {
        // (FreeSurfer's first look at its licence, at the first volume, clears `errno`)
        o.clear_errno = true;
    }
    p.gdiag_no = o.diagnostic;
    settings(p, &mut o, method);
    run(p, o, method)
}

fn say(p: &mut Process, what: &str) {
    p.put_out(format!("{what}\n").as_bytes());
}

/// A line of several parts on standard output.
fn say_all(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// A line on standard output, exit status 1.
fn error(p: &mut Process, parts: &[&[u8]]) -> Stop {
    say_all(p, parts);
    Stop::Exit(1)
}

fn print(p: &mut Process, m: Option<&Matrix>) {
    p.matrix_print(Some(false), m, 5);
}

/// What `reproduce` and the default do of a defect, told.
fn tell(
    p: &mut Process,
    defect: &'static larmorx_core::defects::Defect,
    reproduced: &str,
    corrected: &str,
) -> bool {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { reproduced } else { corrected });
    reproduce
}

const OVERFLOW: &[u8] = b"*** buffer overflow detected ***: terminated\n";
const ABORTED: Stop = Stop::Exit(134);

/// A name put together (FS-1178: FreeSurfer has room for 2,000 bytes).
fn checked_path(p: &mut Process, parts: &[&[u8]]) -> Result<Vec<u8>, Stop> {
    let name = parts.concat();
    if name.len() >= 2_000 && tell(p, &FS_1178, "FreeSurfer's end", "the whole name") {
        p.put_err(OVERFLOW);
        return Err(ABORTED);
    }
    Ok(name)
}

fn peak(p: &mut Process) {
    let peak = p.vm_peak();
    say(p, &format!("#VMPC# {PROGRAM} VmPeak {peak}"));
}

fn done(p: &mut Process) {
    say(p, "");
    say(p, &format!("{PROGRAM} done"));
}

/// A header, or the end of the program.
fn header(p: &mut Process, name: Option<&Vec<u8>>) -> Result<Mri, Stop> {
    let name = name.ok_or(Stop::Exit(1))?;
    p.read_header(name, ftype::UNKNOWN)?.ok_or(Stop::Exit(1))
}

/// The checks after the options (§3): the way of sampling.
fn check(p: &mut Process, o: &mut Options) -> Result<i32, Stop> {
    if p.mode().reproduce() {
        registration::subjects(p)?;
    }
    let refuse = |p: &mut Process, when: bool, what: &[u8]| -> Result<(), Stop> {
        if when { Err(error(p, &[what])) } else { Ok(()) }
    };
    let no_moving = o.moving.is_none() && !(o.inverted && o.array.is_some());
    refuse(p, no_moving, b"ERROR: No mov volume supplied.")?;
    let (of_subject, of_atlas) = (o.subject_target.is_some(), o.talairach);
    let given = o.target.is_some();
    refuse(
        p,
        of_subject && given,
        b"ERROR: Do not specify a targ volume with --fstarg.",
    )?;
    refuse(
        p,
        of_atlas && given,
        b"ERROR: Do not specify a targ volume with --tal.",
    )?;
    refuse(
        p,
        of_atlas && of_subject,
        b"ERROR: cannot specify a --tal and --fstarg.",
    )?;
    if let Some(name) = o.subject_target.clone() {
        let folder = subject_folder(p, o)?;
        let mut target = checked_path(p, &[&folder, b"/mri/", &name])?;
        if std::fs::File::open(path_of(&target)).is_err() {
            target = [&folder[..], b"/mri/orig"].concat();
        }
        say_all(p, &[b"Using ", &target, b" as targ volume"]);
        o.target = Some(target);
    }
    if o.talairach {
        let home = registration::package_folder(p)?;
        let end = format!("/average/mni305.cor.subfov{}.mgz", o.talairach_size);
        o.target = Some(checked_path(p, &[&home, end.as_bytes()])?);
    }
    refuse(
        p,
        o.target.is_some() && o.downsample.is_some(),
        b"ERROR: cannot spec target file and downsample.",
    )?;
    if o.target.is_none() {
        if o.array.is_some() && !o.inverted {
            say(p, "Getting target volume geom from lta destination");
        } else if o.downsample.is_none() {
            let alone = o.crop.is_some();
            if !alone || tell(p, &FS_1177, "refused", "the crop is made") {
                return Err(error(p, &[b"ERROR: No target volume supplied."]));
            }
        }
    }
    refuse(
        p,
        o.output.is_none() && o.displacement.is_none(),
        b"ERROR: No output volume supplied.",
    )?;
    if let Some(name) = o.output.clone() {
        folder(p, &name)?;
    } else if o.crop.is_some() || o.soap.is_some() {
        if tell(p, &FS_1747, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        return Err(error(p, &[b"ERROR: No output volume supplied."]));
    }
    refuse(
        p,
        o.talairach && o.by_headers,
        b"ERROR: cannot use --tal and --regheader",
    )?;
    if o.keep_precision {
        o.precision = moving_header(p, o)?.kind;
        o.precision_name = None;
    }
    if o.mni152 {
        registration::mni152(p, o)?;
    }
    if o.array.is_some() && o.target.is_some() && !o.talairach {
        between_volumes(p, o)?;
    }
    let made = o.talairach || o.crop.is_some() || o.downsample.is_some();
    refuse(
        p,
        o.target.is_none() && !made && (o.array.is_none() || o.inverted),
        b"ERROR: No targ volume supplied.",
    )?;
    let given = o.target.is_some();
    refuse(
        p,
        o.crop.is_some() && given,
        b"ERROR: Do not specify a targ volume with --crop.",
    )?;
    let file = o.register_file.is_some();
    refuse(
        p,
        o.xfm.is_some() && file,
        b"ERROR: cannot specify both --xfm and --reg.",
    )?;
    refuse(
        p,
        o.by_headers && file,
        b"ERROR: cannot specify both --regheader and --reg.",
    )?;
    let unknown = !file && o.subject.is_none();
    refuse(
        p,
        o.subject_target.is_some() && unknown,
        b"ERROR: Need --reg with --fstarg.",
    )?;
    let method = interp_code(&o.method);
    if method < 0 {
        let text = b"ERROR: interpolation method ";
        say_all(p, &[text, &o.method, b" unrecognized"]);
        say(p, "       legal values are nearest, trilin, and sinc");
        return Err(Stop::Exit(1));
    }
    Ok(method)
}

/// The output's folder made (§3.8).
fn folder(p: &mut Process, name: &[u8]) -> Result<(), Stop> {
    const EXISTS: i32 = 17;
    let folder = match last_separator(name) {
        Some(0) => &b"/"[..],
        Some(end) => &name[..end],
        None => b".",
    };
    let path = path_of(folder);
    if cfg!(windows) && path.is_dir() {
        // (Windows does not say of a drive that it is there already.)
        p.errno = EXISTS;
        return Ok(());
    }
    match std::fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) => {
            p.errno = larmorx_fs_core::io::errno_of(&e);
            if p.errno == EXISTS {
                return Ok(());
            }
            Err(error(p, &[b"ERROR: creating directory ", folder]))
        }
    }
}

/// The moving volume's header, where FreeSurfer needs one and may have none (FS-1180).
fn moving_header(p: &mut Process, o: &Options) -> Result<Mri, Stop> {
    if o.moving.is_none() {
        if tell(p, &FS_1180, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        let text = b"ERROR: --keep-precision and an LTA with --targ need the --mov volume (FreeSurfer crashes here)";
        return Err(error(p, &[text]));
    }
    header(p, o.moving.as_ref())
}

/// §3.12: an array between the two volumes that the command line names.
fn between_volumes(p: &mut Process, o: &mut Options) -> Result<(), Stop> {
    let null = &b"(null)"[..];
    let moving = o.moving.as_deref().unwrap_or(null);
    let target = o.target.as_deref().unwrap_or(null);
    say_all(p, &[moving, b" ", target]);
    let moving = moving_header(p, o)?;
    let target = header(p, o.target.as_ref())?;
    let Some(array) = &mut o.array else {
        return Ok(());
    };
    let without =
        array.kind == lta_type::REGISTER_DAT && array.xforms.iter().any(|t| t.src.valid == 0);
    if without && !tell(p, &FS_1183, "refused", "the register.dat's matrix") {
        return Ok(());
    }
    p.lta_change_type(array, lta_type::LINEAR_RAS_TO_RAS)?;
    p.lta_modify_src_dst_geom(array, Some(&moving), Some(&target), o.tolerance)?;
    o.registration = registration::of_scanners(p, array)?;
    Ok(())
}

/// What the program is about to do (§3's end).
fn settings(p: &mut Process, o: &mut Options, method: i32) {
    let null = &b"(null)"[..];
    let seed = match o.seed {
        Some(seed) if seed >= 0 => seed,
        // (told only where it changes voxels)
        _ if o.noise || p.mode().reproduce() => p.pdf_tod_seed() as i32,
        _ => 1,
    };
    p.srand48(i64::from(seed));
    let on = |b: bool| u8::from(b);
    say_all(p, &[b"movvol ", o.moving.as_deref().unwrap_or(null)]);
    if let Some(name) = &o.target {
        say_all(p, &[b"targvol ", name]);
    }
    say_all(p, &[b"outvol ", o.output.as_deref().unwrap_or(null)]);
    if let Some(name) = &o.register_file {
        say_all(p, &[b"regfile ", name]);
    }
    if let Some((name, _)) = &o.xfm {
        say_all(p, &[b"xfmfile ", name]);
    }
    say(p, &format!("invert {}", on(o.inverted)));
    say(p, &format!("tal    {}", on(o.talairach)));
    say(p, &format!("talres {}", o.talairach_size));
    say(p, &format!("regheader {}", on(o.by_headers)));
    say(p, &format!("noresample {}", on(o.keep_grid)));
    say_all(
        p,
        &[b"interp  ", &o.method, format!(" ({method})").as_bytes()],
    );
    if method == 2 {
        say(p, &format!("sinc hw  {}", o.sinc_width));
    }
    let name = o.precision_name.as_deref();
    let name = name.unwrap_or(precision_string(o.precision).unwrap_or("(null)").as_bytes());
    let end = format!(" ({})", o.precision);
    say_all(p, &[b"precision  ", name, end.as_bytes()]);
    say(p, &format!("Gdiag_no  {}", p.gdiag_no));
    if o.morph {
        say(p, "Morphing");
        say(p, &format!("InvertMorph {}", on(o.inverse_morph)));
    }
    say(p, &format!("Synth      {}", on(o.noise)));
    say(p, &format!("SynthSeed  {seed}"));
}

/// The volume that is resampled, and the header of the grid it is put on (§4.2).
fn volumes(p: &mut Process, o: &Options) -> Result<(Mri, Mri), Stop> {
    let mut reader = Reader::default();
    let mut whole = |p: &mut Process, name: Option<&Vec<u8>>| {
        let name = name.ok_or(Stop::Exit(1))?;
        reader.read_named(p, name)?.ok_or(Stop::Exit(1))
    };
    // (the volume that is read, on the grid of one of the array's ends)
    let of_array = |p: &mut Process, m: &Mri, inverted: bool| -> Result<Mri, Stop> {
        let t = o.array.as_ref().and_then(|a| a.xforms.first());
        let g: Option<&VolGeom> = t.map(|t| if inverted { &t.src } else { &t.dst });
        let g = VolGeom {
            fname: m.geom.fname.clone(),
            ..g.ok_or(Stop::Exit(1))?.clone()
        };
        let mut like = p.mri_alloc_header(g.width, g.height, g.depth, m.kind, m.nframes)?;
        p.mri_copy_header(m, Some(&mut like))?;
        p.use_vol_geom(&g, &mut like)?;
        Ok(like)
    };
    if o.inverted {
        say(p, "\nInvert!");
        let input = whole(p, o.target.as_ref())?;
        let template = if o.moving.is_some() {
            header(p, o.moving.as_ref())?
        } else {
            of_array(p, &input, true)?
        };
        return Ok((input, template));
    }
    let input = whole(p, o.moving.as_ref())?;
    if let Some(by) = o.downsample {
        let template = coarser(p, o, by)?;
        return Ok((input, template));
    }
    let template = if o.target.is_some() {
        header(p, o.target.as_ref())?
    } else {
        of_array(p, &input, false)?
    };
    Ok((input, template))
}

/// `--downsample`'s grid (§5).
fn coarser(p: &mut Process, o: &Options, by: [i32; 3]) -> Result<Mri, Stop> {
    let mut m = header(p, o.moving.as_ref())?;
    if by.iter().any(|&n| n < 1) && !tell(p, &FS_1179, "FreeSurfer's end", "an error") {
        let [a, b, c] = by;
        let text = format!("ERROR: --downsample's factors must be 1 or more (got {a} {b} {c})");
        return Err(error(p, &[text.as_bytes()]));
    }
    if by.contains(&0) {
        return Err(Stop::Exit(136));
    }
    let g = &mut m.geom;
    g.width = g.width.wrapping_div(by[0]);
    g.height = g.height.wrapping_div(by[1]);
    g.depth = g.depth.wrapping_div(by[2]);
    for (size, n) in [&mut g.xsize, &mut g.ysize, &mut g.zsize]
        .into_iter()
        .zip(by)
    {
        *size = mul32(*size, n as f32);
    }
    m.kind = types::FLOAT;
    m.geom.fname = o.moving.clone().unwrap_or_default();
    p.reinit_cache(&mut m.geom)?;
    Ok(m)
}

/// After the checks (§4 to §6).
fn run(p: &mut Process, mut o: Options, method: i32) -> Result<i32, Stop> {
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let field = if o.talairach {
        registration::talairach(p, &mut o)?
    } else {
        None
    };
    if o.clear_errno {
        p.errno = 0;
    }
    if let Some(scale) = o.crop {
        return crop(p, &o, scale, threads);
    }
    let (mut input, mut template) = volumes(p, &o)?;
    if let Some((control, n)) = o.soap.take() {
        return soap(p, &o, &mut input, control, n, threads);
    }
    if o.noise {
        say(p, "\nReplacing input data with synthetic white noise");
        let g = &input.geom;
        let [w, h, d, f] = [g.width, g.height, g.depth, input.nframes];
        p.mri_randn(w, h, d, f, 0.0, 1.0, Some(&mut input))?;
    }
    let r = registration::finish(p, &o, &input, &template)?;
    let ends = Ends::of(p, &input, &template, &r)?;
    if let Some(name) = &o.displacement {
        displacement(p, &input, &r, &ends, name, threads)?;
        if o.output.is_none() {
            say(p, "No other output specified, so exiting now");
            peak(p);
            return Ok(0);
        }
    }
    if o.keep_grid {
        return moved_header(p, &o, input, &ends);
    }
    let first = times(p, ends.input_back.as_ref(), Some(&r))?;
    let to_input = times(p, first.as_ref(), Some(&ends.template))?.ok_or(Stop::Exit(1))?;
    say(p, "\nVox2Vox Matrix is:");
    print(p, Some(&to_input));
    say(p, "");
    template.kind = o.precision;
    if !o.template_pulse {
        p.copy_pulse_parameters(&input, &mut template);
    }
    let mut out = if o.morph {
        morph::apply(p, &o, &mut input, method, threads)?
    } else {
        resampled(
            p,
            &o,
            &mut input,
            &template,
            (&r, &to_input),
            method,
            threads,
        )?
    };
    if let Some(file) = o.cost.clone() {
        cost::write(p, &o, &out, &file)?;
        if o.cost_only {
            return Ok(0);
        }
    }
    if let Some(slices) = o.slices {
        out = some_slices(p, &out, slices)?;
    }
    if let Some(by) = o.multiply {
        p.put_out(&doubles("Multiplying by %f\n", &[by]));
        for f in 0..out.nframes {
            crate::voxels::change(p, &mut out, f, threads, |_, values| {
                for v in values {
                    *v = narrow(mul64(widen(*v), by));
                }
            })?;
        }
    }
    if let Some(name) = &o.colours {
        let table = p.ctab_read_ascii(name);
        out.ct = Some(table.ok_or_else(|| error(p, &[b"ERROR: reading ", name]))?);
    } else if let Some(table) = input.ct.take() {
        out.ct = Some(table);
    }
    input.voxels = None;
    let name = o.output.clone().ok_or(Stop::Exit(1))?;
    if p.write_named(&mut out, &name)? != 0 {
        return Err(error(p, &[b"ERROR: writing ", &name]));
    }
    finish(p, &o, [&input, &template, &out], field, &name)
}

/// The matrices of the two volumes (§4.11).
struct Ends {
    /// From voxels to tkregister's coordinates.
    input: Matrix,
    template: Matrix,
    input_back: Option<Matrix>,
    template_back: Option<Matrix>,
    registration_back: Option<Matrix>,
    /// The template's, to the scanner's.
    scanner: Matrix,
}

impl Ends {
    fn of(p: &mut Process, input: &Mri, template: &Mri, r: &Matrix) -> Result<Ends, Stop> {
        use crate::transform::inverse;
        let tkregister = [&input.geom, &template.geom].map(|g| p.vox2ras_tkreg(g));
        let [input_to, template_to] = tkregister;
        let (input_to, template_to) = (input_to?, template_to?);
        let of_input = p.vox2ras_scanner(&input.geom, 0, false)?;
        let scanner = p.vox2ras_scanner(&template.geom, 0, false)?;
        let registration_back = inverse(p, Some(r))?;
        let input_back = inverse(p, Some(&input_to))?;
        let template_back = inverse(p, Some(&template_to))?;
        // (nothing but their messages)
        inverse(p, Some(&of_input))?;
        inverse(p, Some(&scanner))?;
        Ok(Ends {
            input: input_to,
            template: template_to,
            input_back,
            template_back,
            registration_back,
            scanner,
        })
    }
}

/// `--disp`: how far the registration moves each voxel (§10.1).
fn displacement(
    p: &mut Process,
    input: &Mri,
    r: &Matrix,
    ends: &Ends,
    name: &[u8],
    threads: usize,
) -> Result<(), Stop> {
    say(p, "Computing affine displacment");
    let mut out = crate::voxels::like(p, input, types::FLOAT, 1)?;
    let moved = times(p, Some(r), Some(&ends.input))?.ok_or(Stop::Exit(1))?;
    let rows = |m: &Matrix| [1, 2, 3].map(|r| [1, 2, 3, 4].map(|c| m.at(r, c)));
    let (here, there) = (rows(&ends.input), rows(&moved));
    let (w, h) = (input.geom.width as usize, input.geom.height as usize);
    crate::voxels::change(p, &mut out, 0, threads, |k, values| {
        for (i, v) in values.iter_mut().enumerate() {
            let k = k + i;
            let at = [k % w, k / w % h, k / w / h].map(|n| n as f32);
            let point = |[a, b, c, d]: [f32; 4]| ((0.0 + a * at[0]) + b * at[1]) + c * at[2] + d;
            let mut sum = 0.0;
            for (here, there) in here.iter().zip(&there) {
                let d = f64::from(point(*here) - point(*there));
                sum += d * d;
            }
            *v = sum.sqrt() as f32;
        }
    })?;
    p.write_named(&mut out, name)?;
    Ok(())
}

/// `--no-resample`: the voxels as they are, their place changed (§6).
fn moved_header(p: &mut Process, o: &Options, mut m: Mri, ends: &Ends) -> Result<i32, Stop> {
    say(p, "Not resampling, only changing vox2ras matrix");
    let a = times(p, Some(&ends.scanner), ends.template_back.as_ref())?;
    let a = times(p, a.as_ref(), ends.registration_back.as_ref())?;
    let place = times(p, a.as_ref(), Some(&ends.input))?;
    p.mri_set_voxel_to_ras_xform(&mut m, place.as_ref())?;
    if let Some(slices) = o.slices {
        m = some_slices(p, &m, slices)?;
    }
    if o.reverse_slices {
        say(p, "Reversing slices, updating vox2ras");
        if let VolOut::New(new) = p.mri_reverse_slices(&mut m, Dst::New)? {
            m = new;
        }
    }
    if let Some(alpha) = o.slice_bias {
        p.put_out(&doubles(
            "Applying Half-Cosine Slice Bias, Alpha = %g\n",
            &[alpha],
        ));
        p.mri_half_cos_bias(&mut m, alpha, Dst::Src)?;
    }
    let name = o.output.clone().ok_or(Stop::Exit(1))?;
    if p.write_named(&mut m, &name)? != 0 {
        return Err(error(p, &[b"ERROR: writing ", &name]));
    }
    check_with(p, o, &name, b" --regheader --reg /tmp/reg ");
    done(p);
    Ok(0)
}

/// How to look at the result.
fn check_with(p: &mut Process, o: &Options, name: &[u8], end: &[u8]) {
    let other = if o.inverted { &o.moving } else { &o.target };
    let target = other.as_deref().unwrap_or(b"(null)");
    say(p, "To check registration, run:\n");
    say_all(
        p,
        &[b"  tkregister2 --mov ", name, b" --targ ", target, end],
    );
}

/// `--slice-crop`.
fn some_slices(p: &mut Process, m: &Mri, [first, last]: [i32; 2]) -> Result<Mri, Stop> {
    say(p, &format!("Cropping slices from {first} to {last}"));
    let (w, h) = (m.geom.width, m.geom.height);
    let cut = p.mri_crop(m, 0, 0, first, w - 1, h - 1, last)?;
    cut.ok_or(Stop::Exit(1))
}

/// The input on the template's grid (§6).
fn resampled(
    p: &mut Process,
    o: &Options,
    input: &mut Mri,
    template: &Mri,
    (r, to_input): (&Matrix, &Matrix),
    method: i32,
    threads: usize,
) -> Result<Mri, Stop> {
    if o.kernel {
        let mut out = crate::voxels::like(p, template, types::FLOAT, 8)?;
        say(p, "Computing Trilinear Kernel");
        p.mri_vol2vol_tl_kernel(input, &mut out, Some(to_input))?;
        return Ok(out);
    }
    if o.delta {
        say(p, "Computing Delta");
        let made = p.mri_vol2vol_delta(input, template, Some(r))?;
        return made.ok_or(Stop::Exit(1));
    }
    if o.fill {
        let (conserve, by) = (i32::from(o.conserve), o.upsample);
        let text = format!("Running MRIvol2VolFill(), DoConserve={conserve}, US={by}");
        say(p, &text);
        return fill::fill(p, input, template, r, (by, o.conserve), threads);
    }
    let mut out = crate::voxels::like(p, template, template.kind, input.nframes)?;
    say(p, "Resampling");
    let width = o.sinc_width as f32;
    if !o.newer {
        regrid::into(p, input, &mut out, to_input, (method, width), threads)?;
        return Ok(out);
    }
    let mut map = None;
    if let Some(name) = &o.shift_map {
        say_all(p, &[b"Reading ", name]);
        let read = Reader::default().read_named(p, name)?;
        map = Some(read.ok_or(Stop::Exit(1))?);
    }
    if o.shift_array.is_some() {
        say(p, "Using vsmlta");
    }
    let array = o.shift_array.as_ref();
    let by = Some(to_input);
    p.mri_vol2vol_vsm(
        input,
        &mut out,
        by,
        method,
        width,
        map.as_ref(),
        array,
        o.direction,
    )?;
    Ok(out)
}

/// The registration that is written beside the output, and the end (§6). The volumes: the input's and the
/// template's headers, and the output.
fn finish(
    p: &mut Process,
    o: &Options,
    volumes: [&Mri; 3],
    field: Option<Matrix>,
    name: &[u8],
) -> Result<i32, Stop> {
    let (r, subject) = match field {
        Some(r) => (r, Some(&b"fsaverage"[..])),
        None => {
            say(p, "Output registration matrix is identity");
            let subject = o.subject.as_deref();
            (
                registration::identity(p)?,
                Some(subject.unwrap_or(b"subject-unknown")),
            )
        }
    };
    if o.save_registration {
        saved(p, volumes, &r, subject, name)?;
        if o.talairach {
            say(p, "To check registration, run:\n");
            let subject = o.subject.as_deref().unwrap_or(b"(null)");
            let words: [&[u8]; 7] = [
                b"  tkregister2 --s ",
                subject,
                b" --surf white --reg ",
                name,
                b".reg --mov ",
                name,
                b" ",
            ];
            say_all(p, &words);
        } else if o.target.is_some() || o.array.is_none() {
            let end = [b" --reg ", name, b".reg "].concat();
            check_with(p, o, name, &end);
        }
    }
    done(p);
    Ok(0)
}

/// `--crop`: the box of the voxels above 0, on a grid finer by a factor (§5).
fn crop(p: &mut Process, o: &Options, scale: f64, threads: usize) -> Result<i32, Stop> {
    p.put_out(&doubles("Crop %f\n", &[scale]));
    let name = o.moving.clone().ok_or(Stop::Exit(1))?;
    let input = Reader::default().read_named(p, &name)?;
    let input = input.ok_or(Stop::Exit(1))?;
    let mut b = Region::default();
    p.mri_bounding_box(&input, 0, &mut b)?;
    let more = i32::from(tell(p, &FS_1181, "one voxel more", "the box itself")) - 1;
    let end = [b.x + b.dx + more, b.y + b.dy + more, b.z + b.dz + more];
    let g = &input.geom;
    if end[0] >= g.width || end[1] >= g.height || end[2] >= g.depth {
        return Err(CRASHED); // (past the volume, with `reproduce`)
    }
    let cut = p.mri_crop(&input, b.x, b.y, b.z, end[0], end[1], end[2])?;
    let cut = cut.ok_or(Stop::Exit(1))?;
    drop(input);
    let g = &cut.geom;
    let size = [g.width, g.height, g.depth].map(|n| p.nint(mul64(f64::from(n), scale)));
    if size.iter().any(|&n| n < 1) && !tell(p, &FS_1182, "FreeSurfer's end", "an error") {
        let [w, h, d] = size;
        let mut text = doubles("ERROR: --crop's scale %g leaves no voxel", &[scale]);
        text.extend_from_slice(format!(" ({w} x {h} x {d})").as_bytes());
        return Err(error(p, &[&text]));
    }
    let mut out = p.mri_alloc_sequence(size[0], size[1], size[2], cut.kind, cut.nframes)?;
    let mut g = cut.geom.clone();
    [g.width, g.height, g.depth] = size;
    for v in [&mut g.xsize, &mut g.ysize, &mut g.zsize] {
        *v = narrow(div64(widen(*v), scale));
    }
    p.use_vol_geom(&g, &mut out)?;
    say(p, "vol2vol");
    let to = p.vox2ras_scanner(&out.geom, 0, false)?;
    let from = p.vox2ras_scanner(&cut.geom, 0, false)?;
    let back = crate::transform::inverse(p, Some(&from))?;
    let matrix = times(p, back.as_ref(), Some(&to))?.ok_or(Stop::Exit(1))?;
    regrid::into(p, &cut, &mut out, &matrix, (0, 0.0), threads)?;
    say(p, "Saving");
    let name = o.output.clone().ok_or(Stop::Exit(1))?;
    let status = p.write_named(&mut out, &name)?;
    peak(p);
    say(p, &format!("{PROGRAM} done"));
    Ok(larmorx_fs_core::messages::exit_status(status))
}

/// `--soap` (§4.3).
fn soap(
    p: &mut Process,
    o: &Options,
    input: &mut Mri,
    mut control: Mri,
    n: i32,
    threads: usize,
) -> Result<i32, Stop> {
    if o.inverted {
        // (the moving volume is then a header alone)
        if tell(p, &FS_2194, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        let what = b"ERROR: --soap smooths the moving volume and cannot go with --inv";
        return Err(error(p, &[what]));
    }
    p.mri_binarize(&mut control, Dst::Src, 1.0, 0.0, 1.0)?;
    let mut out = if n < 0 {
        first_means(p, input, &control)?
    } else {
        match p.mri_soap_bubble(input, &mut control, Dst::New, n, -1.0, threads)? {
            VolOut::New(out) => out,
            _ => return Err(Stop::Exit(1)),
        }
    };
    let name = o.output.clone().ok_or(Stop::Exit(1))?;
    p.write_named(&mut out, &name)?;
    peak(p);
    Ok(0)
}

/// The soap bubble of fewer than no passes: its first step alone. In a volume of floats the voxels within 2
/// of the control points' box, in one of 16 bits all of them, take the mean of the control points around
/// them (5 or 3 voxels wide); other volumes stay as they are.
fn first_means(p: &mut Process, input: &Mri, control: &Mri) -> Result<Mri, Stop> {
    let Returned::New(mut out) = p.mri_copy(input, None)? else {
        return Err(Stop::Exit(1));
    };
    let g = &input.geom;
    let size = [g.width, g.height, g.depth];
    let reach = match input.kind {
        types::FLOAT if control.kind != types::UCHAR => {
            p.error_exit(
                codes::UNSUPPORTED,
                b"mriSoapBubbleFloat: ctrl must be UCHAR",
            )?;
            return Err(Stop::Exit(1));
        }
        types::FLOAT => 2,
        types::SHORT => 1,
        _ => return Ok(out),
    };
    let marks = Reading::of(p, control, 0)?;
    let place = |[x, y, z]: [i32; 3]| ((z * size[1] + y) * size[0] + x) as usize;
    let every = |ranges: [std::ops::Range<i32>; 3]| {
        let [x, y, z] = ranges;
        z.flat_map(move |z| {
            let x = x.clone();
            y.clone()
                .flat_map(move |y| x.clone().map(move |x| [x, y, z]))
        })
    };
    let points: Vec<[i32; 3]> = every(size.map(|n| 0..n))
        .filter(|&at| marks.at(place(at)) > 0.0)
        .collect();
    let mut within = size.map(|n| 0..n);
    if input.kind == types::FLOAT {
        for k in 0..3 {
            let from = points.iter().map(|at| at[k]).min().unwrap_or(size[k]);
            let to = points.iter().map(|at| at[k]).max().unwrap_or(-3);
            within[k] = (from - reach).max(0)..(to + reach + 1).min(size[k]);
        }
    }
    for f in 0..input.nframes {
        let values = Reading::of(p, input, f)?;
        for at in every(within.clone()) {
            if marks.at(place(at)) == 1.0 {
                continue;
            }
            // (a voxel past the volume's end is the last one again, counted again)
            let around = std::array::from_fn(|_| -reach..reach + 1);
            let near = |by: [i32; 3]| {
                let q = [0, 1, 2].map(|k| (at[k] + by[k]).clamp(0, size[k] - 1));
                place(q)
            };
            let (mut sum, mut count) = (0f32, 0f32);
            for q in every(around).map(near).filter(|&q| marks.at(q) == 1.0) {
                sum += values.at(q);
                count += 1.0;
            }
            if count > 0.0 {
                let mean = sum / count;
                let mean = if input.kind == types::SHORT {
                    p.nint(mean.into()) as f32
                } else {
                    mean
                };
                p.mri_set_vox_val(&mut out, at[0], at[1], at[2], f, mean, 0)?;
            }
        }
    }
    Ok(out)
}

/// `--save-reg`: the output's registration as an array and as a `register.dat`.
fn saved(
    p: &mut Process,
    [input, template, out]: [&Mri; 3],
    r: &Matrix,
    subject: Option<&[u8]>,
    name: &[u8],
) -> Result<(), Stop> {
    const ROOM: usize = 1_000;
    let file = [name, b".lta"].concat();
    if file.len() >= ROOM && tell(p, &FS_1178, "FreeSurfer's end", "the whole name") {
        p.put_err(OVERFLOW);
        return Err(ABORTED);
    }
    say_all(p, &[b"INFO: writing registration to ", &file]);
    let mut lta = p.lta_alloc(1, None)?;
    lta.kind = lta_type::REGISTER_DAT;
    let t = &mut lta.xforms[0];
    t.kind = lta.kind;
    t.m_l = Some(r.clone());
    p.get_vol_geom(&input.geom, &mut t.src);
    p.get_vol_geom(&template.geom, &mut t.dst);
    lta.fscale = 1.0;
    lta.subject = subject.unwrap_or_default().to_vec();
    p.lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
    p.lta_write_ex(&lta, &file)?;
    let file = [name, b".reg"].concat();
    say_all(p, &[b"INFO: writing registration matrix to ", &file]);
    registration::write(p, &file, subject, out, r);
    Ok(())
}
