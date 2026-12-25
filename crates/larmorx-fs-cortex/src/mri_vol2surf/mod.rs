// SPDX-License-Identifier: Apache-2.0
//! `mri_vol2surf` (`specs/mri_vol2surf.md`): a volume's values at the vertices of a surface.
//!
//! [`program`] follows FreeSurfer's steps (§2). [`options`] reads the command line; [`sample`] finds where the vertices' points fall and
//! reads every frame there; [`slow`] reads by sinc and by B-splines; [`optimal`] is `--projopt`; [`alone`] holds the programs of
//! their own (§5). The way to another subject's vertices ([`crate::mapping`]) and the smoothing on a surface ([`crate::blur`]) are the
//! crate's.

mod alone;
mod optimal;
mod options;
mod sample;
mod slow;

use larmorx_core::defects::{
    Defect, FS_1978, FS_1979, FS_1980, FS_1982, FS_1983, FS_1984, FS_1987, FS_1993,
};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::labels::label::Label;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{ColorTable, Lta, Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::sse::{mul64, narrow, widen};
use larmorx_fs_core::volume::Dst;
use larmorx_fs_core::volume::ltachain::LtaInto;
use larmorx_fs_core::volume::ltaread::FileSystem;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_surf::shape::{Four, fours};
use larmorx_fs_surf::{Columns, Shape, Surface, read};
use larmorx_fs_volumes::formats::AnyFormat;
use larmorx_fs_volumes::transform::apart;

use crate::files;
use crate::mapping::{Mapping, counted};
use crate::mri_segreg::product;
use crate::nearest::{Cells, Search};
use crate::streams::spoken;
use crate::{blur, paint};

use options::{Interpolation, Name, Options, format_of, parse, points};
use sample::{Gather, Place, Rounding, Rows, Voxels, Wanted};

const PROGRAM: &str = "mri_vol2surf";
/// The end of FreeSurfer's program by a crash.
const CRASHED: Stop = Stop::Exit(139);
/// A format of a file that is no volume: the values of vertices alone.
const PAINT: i32 = i32::MIN;
/// `EINVAL`.
const INVALID: i32 = 22;

fn say(p: &mut Process, parts: &[&[u8]]) {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_out(&line);
}

/// A line on standard output and the end of the program, status 1.
fn refuse(p: &mut Process, parts: &[&[u8]]) -> Stop {
    say(p, parts);
    Stop::Exit(1)
}

/// The same on standard error.
fn fail(p: &mut Process, parts: &[&[u8]]) -> Stop {
    let mut line = parts.concat();
    line.push(b'\n');
    p.put_err(&line);
    Stop::Exit(1)
}

fn told(p: &mut Process, defect: &'static Defect, reproduced: &str, corrected: &str) -> bool {
    let reproduce = p.mode().reproduce();
    p.note(defect, if reproduce { reproduced } else { corrected });
    reproduce
}

fn number(v: f64) -> Vec<u8> {
    sprintf_f64(b"%g", v)
}

/// The program.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let o = parse(p, argv)?;
    let formats = checked(p, &o)?;
    let seed = seed(p, &o)?;
    settings(p, &o);
    let Some(subjects) = p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec) else {
        return Err(fail(
            p,
            &[b"ERROR: SUBJECTS_DIR not defined in environment"],
        ));
    };
    let threads = thread_count(p.env.get("OMP_NUM_THREADS"));
    let mut run = Run {
        p,
        o: &o,
        formats,
        seed,
        subjects,
        threads,
        colours: None,
    };
    run.go()
}

/// The formats of the files, by FreeSurfer's numbers.
struct Formats {
    volume: i32,
    out: i32,
}

/// §1's checks after all options.
fn checked(p: &mut Process, o: &Options) -> Result<Formats, Stop> {
    let Some(volume) = o.volume.clone() else {
        return Err(fail(p, &[b"A source volume path must be supplied"]));
    };
    if o.register.is_none() && o.from_header.is_none() {
        let text = b"ERROR: must specify a source registration file or --regheader";
        return Err(refuse(p, &[text]));
    }
    // (what `--default_type` gives is not among the settings shown)
    let or_default = |f: &Name| f.clone().or_else(|| o.default_format.clone());
    let source = format_of(p, &or_default(&o.volume_format), &volume);
    if source == ftype::UNKNOWN {
        return Err(fail(p, &[b"ERROR: could not determine type of ", &volume]));
    }
    if let Some(hits) = &o.hits {
        if format_of(p, &or_default(&o.hits_format), hits) == ftype::UNKNOWN {
            // (FreeSurfer names the other volume)
            return Err(refuse(
                p,
                &[b"ERROR: could not determine type of ", &volume],
            ));
        }
    }
    let Some(out) = &o.out else {
        return Err(refuse(p, &[b"ERROR: no output file specified"]));
    };
    let kind = match &or_default(&o.out_format) {
        Some(f) if matches!(&f[..], b"w" | b"paint") => {
            p.put_out(b"INFO: output format is paint\n");
            PAINT
        }
        f => match format_of(p, f, out) {
            ftype::UNKNOWN => {
                return Err(fail(p, &[b"ERROR: could not determine type of ", out]));
            }
            k => k,
        },
    };
    if o.hemisphere.is_none() {
        return Err(fail(p, &[b"ERROR: no hemifield specified"]));
    }
    let ico = o.target.as_deref() == Some(b"ico");
    if ico && o.order < 0 {
        let text = b"ERROR: need to specify --icoorder with --trgsubject ico";
        return Err(fail(p, &[text]));
    }
    if !ico && o.target.is_some() && o.order > -1 {
        let text = b"ERROR: --icoorder can only be used with --trgsubject ico";
        return Err(fail(p, &[text]));
    }
    // (looking for what a name says leaves nothing behind in FreeSurfer's `errno`)
    p.errno = 0;
    Ok(Formats {
        volume: source,
        out: kind,
    })
}

/// The seed of the noise, from the clock when none was given, in `--seedfile`'s file.
fn seed(p: &mut Process, o: &Options) -> Result<i64, Stop> {
    let mut seed = o.seed;
    if seed < 0 && (o.noise || o.seed_file.is_some()) {
        seed = p.pdf_tod_seed() as i64;
    }
    if let Some(file) = &o.seed_file {
        if std::fs::write(path_of(file), format!("{seed}\n")).is_err() {
            return Err(refuse(p, &[b"ERROR: cannot open seed file ", file]));
        }
    }
    Ok(seed)
}

/// What the program says of its settings.
fn settings(p: &mut Process, o: &Options) {
    let mut line = |what: &str, v: &[u8]| {
        p.put_out(&[what.as_bytes(), b" = ", v, b"\n"].concat());
    };
    let whole = |v: i32| v.to_string().into_bytes();
    line("srcvol", o.volume.as_deref().unwrap_or_default());
    if let Some(f) = &o.volume_format {
        line("srctype", f);
    }
    match &o.register {
        Some(r) => line("srcreg", r),
        None => p.put_out(b"srcreg unspecified\n"),
    }
    let mut line = |what: &str, v: &[u8]| {
        p.put_out(&[what.as_bytes(), b" = ", v, b"\n"].concat());
    };
    line("srcregold", &whole(i32::from(o.old_register)));
    match &o.warp {
        Some(w) => line("srcwarp", w),
        None => p.put_out(b"srcwarp unspecified\n"),
    }
    let mut line = |what: &str, v: &[u8]| {
        p.put_out(&[what.as_bytes(), b" = ", v, b"\n"].concat());
    };
    if let Some(h) = &o.hits {
        line("srchitvol", h);
        if let Some(f) = &o.hits_format {
            line("srchittype", f);
        }
    }
    line("surf", &o.surface);
    line("hemi", o.hemisphere.as_deref().unwrap_or_default());
    if let Some(t) = &o.target {
        line("trgsubject", t);
        line("surfreg", &o.sphere);
    }
    if o.shown != 0.0 {
        if o.along.distance {
            line("ProjDist", &number(f64::from(o.shown)));
        } else {
            line("ProjFrac", &number(f64::from(o.shown)));
            line("thickness", &o.thickness);
        }
    }
    line("reshape", &whole(i32::from(o.reshape)));
    line("interp", &o.interpolation);
    line("float2int", o.float2int.as_deref().unwrap_or(b"round"));
    line("GetProjMax", &whole(i32::from(o.along.largest)));
}

struct Run<'a> {
    p: &'a mut Process,
    o: &'a Options,
    formats: Formats,
    seed: i64,
    subjects: Vec<u8>,
    threads: usize,
    /// The volume's colour table, which the output gets.
    colours: Option<ColorTable>,
}

/// A surface with what the sampling needs of it.
struct Ground {
    surface: Surface,
    normal: Vec<Four>,
    thickness: Option<Vec<f32>>,
}

impl Run<'_> {
    /// `<subjects>/<subject>/<rest>`.
    fn path(&mut self, subject: &[u8], rest: &[&[u8]]) -> Result<Vec<u8>, Stop> {
        let mut b = [&self.subjects[..], b"/", subject].concat();
        for r in rest {
            b.push(b'/');
            b.extend_from_slice(r);
        }
        if b.len() >= 2000 {
            let what = format!("a file's name of {} bytes", b.len());
            self.p.note(&FS_1987, what);
            if self.p.mode().reproduce() {
                self.p
                    .put_err(b"*** buffer overflow detected ***: terminated\n");
                return Err(Stop::Exit(134));
            }
        }
        Ok(b)
    }

    /// `<hemisphere>.<name>`.
    fn sided(&self, name: &[u8]) -> Vec<u8> {
        let h = self.o.hemisphere.as_deref().unwrap_or_default();
        [h, b".", name].concat()
    }

    fn go(&mut self) -> Result<i32, Stop> {
        let o = self.o;
        let rounding = match o.float2int.as_deref() {
            Some(b"floor") => Rounding::Floor,
            Some(b"tkreg") => Rounding::Tkregister,
            _ => Rounding::Round,
        };
        let mut code = rounding as i32;
        if code != 0 {
            let text = format!(
                "INFO: float2int on the command line ({code}) overrides that \n      in the registration file (0).\n"
            );
            self.p.put_out(text.as_bytes());
        }
        self.p
            .put_out(format!("INFO: float2int code = {code}\n").as_bytes());
        let mut volume = self.volume()?;
        self.colours.clone_from(&volume.ct);
        let (subject, mut registration) = self.registration(&volume)?;
        for (turn, given) in [(true, o.turn), (false, o.shift)] {
            if let Some(v) = given {
                registration = self.changed(registration, turn, v)?;
            }
        }
        volume = self.frame(volume)?;
        let mut rounding = rounding;
        if o.fix && rounding == Rounding::Tkregister {
            registration = self.fixed(&volume, registration)?;
            rounding = Rounding::Round;
            code = 0;
        }
        let _ = code;
        self.shown("original matrix", &registration);
        self.p.put_out(b"-------- original matrix -----------\n");
        let map = match &o.shift_map {
            None => None,
            Some(name) => {
                say(self.p, &[b"Reading vsm ", name]);
                let m = self.p.read_volume(name, ftype::UNKNOWN, true)?;
                let Some(m) = m else {
                    return Err(refuse(self.p, &[b"ERROR: could not read ", name]));
                };
                let differs = |k: &usize| m.geom.extent(*k) != volume.geom.extent(*k);
                if let Some(k) = (0..3).find(differs) {
                    let text = format!("ERROR: vsm dimension mismatch {}", k + 1);
                    return Err(refuse(self.p, &[text.as_bytes()]));
                }
                Some(m)
            }
        };
        if o.fwhm > 0.0 {
            volume = self.smoothed(volume)?;
        }
        let slow = matches!(
            Interpolation::of(&o.interpolation),
            Some(Interpolation::Sinc | Interpolation::Cubic)
        );
        if slow || o.fractions.is_some() {
            volume = self.floats(volume)?;
        }
        let label = self.label(&subject)?;
        let ground = self.ground(&subject)?;
        self.p
            .put_out(b"Mapping Source Volume onto Source Subject Surface\n");
        let mut values = if let Some(stem) = &o.fractions {
            let g = &ground;
            let thickness = g.thickness.as_deref().unwrap_or_default();
            let (surface, normal) = (&g.surface, &g.normal);
            let m = self.rows(&volume, &registration)?;
            optimal::values(self.p, stem, &volume, surface, normal, thickness, &m)?
        } else {
            self.sampled(&volume, map, &registration, rounding, &ground)?
        };
        drop(volume);
        let mut on = Some(ground.surface);
        if let Some(target) = &o.target {
            if *target != subject {
                values = self.mapped(&subject, target, &values)?;
                on = None;
            }
        }
        if o.surface_fwhm > 0.0 {
            self.blurred(&mut values, on.as_ref())?;
        }
        if let Some(s) = o.scale {
            say(self.p, &[b"Rescaling output by ", &number(s)]);
            let v = values.voxels.as_deref_mut().unwrap_or_default();
            for x in v.as_chunks_mut::<4>().0 {
                *x = narrow(mul64(widen(f32::from_le_bytes(*x)), s)).to_le_bytes();
            }
        }
        if let Some((label, name)) = label {
            self.masked(&mut values, &label, &name)?;
        }
        self.written(values)
    }

    /// The volume, or noise in its shape.
    fn volume(&mut self) -> Result<Mri, Stop> {
        let o = self.o;
        let name = o.volume.as_deref().unwrap_or_default();
        let (kind, seed) = (self.formats.volume, self.seed);
        if o.noise || o.numbers {
            return self.made(name, kind, seed);
        }
        let read = self.p.read_volume(name, kind, true)?;
        let mut m = self.there(read, name, kind)?;
        if m.kind != types::FLOAT {
            self.p.put_out(b"INFO: changing type to float\n");
            if !Voxels::plain(m.kind) {
                m = self.floats(m)?;
            }
        }
        self.p.put_out(b"Done loading volume\n");
        Ok(m)
    }

    fn there(&mut self, read: Option<Mri>, name: &[u8], kind: i32) -> Result<Mri, Stop> {
        read.ok_or_else(|| {
            let how = format!(" as type {kind}");
            refuse(self.p, &[b"ERROR: could not read ", name, how.as_bytes()])
        })
    }

    /// `--srcsynth`, `--srcsynth-index`: noise, or the voxels' own numbers (which come last), in the volume's shape.
    fn made(&mut self, name: &[u8], kind: i32, seed: i64) -> Result<Mri, Stop> {
        let mut made = None;
        if self.o.noise {
            self.p
                .put_out(format!("Synthesizing, seed = {seed}\n").as_bytes());
            let read = self.p.read_header(name, kind)?;
            let m = self.there(read, name, kind)?;
            let mut to = self.like(&m, m.nframes)?;
            self.p.srand48(seed);
            for x in to
                .voxels
                .as_deref_mut()
                .unwrap_or_default()
                .as_chunks_mut::<4>()
                .0
            {
                *x = (self.p.pdf_gaussian() as f32).to_le_bytes();
            }
            made = Some(to);
        }
        if self.o.numbers {
            self.p.put_out(b"Synthesizing with index\n");
            let read = self.p.read_header(name, kind)?;
            let m = self.there(read, name, kind)?;
            let mut to = self.like(&m, 1)?;
            let v = to.voxels.as_deref_mut().unwrap_or_default();
            for (k, x) in v.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *x = (k as f32).to_le_bytes();
            }
            made = Some(to);
        }
        made.ok_or(Stop::Exit(1))
    }

    /// The volume as `float`s. (The sampling reads whole numbers as they are: only what needs a volume of `float`s asks for it.)
    fn floats(&mut self, m: Mri) -> Result<Mri, Stop> {
        if m.kind == types::FLOAT {
            return Ok(m);
        }
        let to = self.p.mri_change_type(&m, types::FLOAT, 0.0, 0.999, 1)?;
        to.ok_or(Stop::Exit(1))
    }

    /// `--frame`: that frame alone (FreeSurfer reads all and keeps one).
    fn frame(&mut self, mut m: Mri) -> Result<Mri, Stop> {
        let o = self.o;
        if o.frame >= m.nframes {
            let text = format!(
                "ERROR: frame = {}, input volume limits to < {}\n",
                o.frame, m.nframes
            );
            self.p.put_out(text.as_bytes());
            return Err(Stop::Exit(1));
        }
        if m.nframes < 2 || o.frame < 0 || !o.frame_given {
            return Ok(m);
        }
        if o.frame == 0 && told(self.p, &FS_1980, "every frame", "the first frame alone") {
            return Ok(m);
        }
        let mut f = o.frame as usize;
        let sinc = Interpolation::of(&o.interpolation) == Some(Interpolation::Sinc);
        if sinc
            && f > 0
            && told(
                self.p,
                &FS_1978,
                "the first frame's values",
                "the frame's own",
            )
        {
            f = 0;
        }
        let size = m.vox_per_vol as usize * m.bytes_per_vox as usize;
        if let Some(v) = &mut m.voxels {
            let from = f * size;
            v.copy_within(from..from + size, 0);
            v.truncate(size);
            v.shrink_to_fit();
        }
        m.nframes = 1;
        m.vox_total = m.vox_per_vol;
        m.bytes_total = m.vox_per_vol * m.bytes_per_vox;
        if let Some(f) = &mut m.frames {
            f.swap(0, o.frame as usize);
            f.truncate(1);
        }
        Ok(m)
    }

    /// A volume of `float`s in another's shape, with its header.
    fn like(&mut self, m: &Mri, frames: i32) -> Result<Mri, Stop> {
        let g = &m.geom;
        let (w, h, d) = (g.width, g.height, g.depth);
        let mut to = self.p.mri_alloc_sequence(w, h, d, types::FLOAT, frames)?;
        self.p.mri_copy_header(m, Some(&mut to))?;
        Ok(to)
    }

    /// The subject and the registration: from the surface's coordinates to the volume's (step 3).
    fn registration(&mut self, volume: &Mri) -> Result<(Vec<u8>, Matrix), Stop> {
        let o = self.o;
        if let Some(subject) = &o.from_header {
            self.p.put_out(b"Computing registration from header.\n");
            let file = self.path(subject, &[b"mri", &o.reference])?;
            say(self.p, &[b"  Using ", &file, b" as target reference."]);
            let anatomy = self.p.mri_read_header(&file, ftype::UNKNOWN)?;
            let anatomy = anatomy.ok_or(Stop::Exit(1))?;
            let r = self
                .p
                .tkreg_from_native(&anatomy.geom, &volume.geom, None)?;
            return Ok((subject.clone(), r.ok_or(Stop::Exit(1))?));
        }
        let name = o.register.clone().unwrap_or_default();
        let read = self.transform(&name)?;
        let mut lta = read.ok_or(Stop::Exit(1))?;
        let mut subject = larmorx_fs_core::strings::c_str(&lta.subject).to_vec();
        if let Some(s) = &o.subject {
            let text: [&[u8]; 4] = [b"INFO: overriding regsubject ", &subject, b" with ", s];
            say(self.p, &text);
            subject.clone_from(s);
        }
        let valid = lta
            .xforms
            .first()
            .is_some_and(|t| t.src.valid == 1 && t.dst.valid == 1);
        if valid {
            self.p.put_out(b"Input reg is LTA\n");
            let is = self.known(volume, &lta);
            if is == [false, true] {
                self.p.put_out(b"Inverting LTA\n");
                self.p.lta_invert(&mut lta, LtaInto::Itself)?;
            } else if is == [false; 2] {
                self.p.put_out(b"\n\n");
                self.p.lta_print(&lta)?;
                let text =
                    b"\n\nERROR: source volume is neither source nor target of the registration";
                return Err(refuse(self.p, &[text]));
            }
            self.p.lta_change_type(&mut lta, lta_type::REGISTER_DAT)?;
        } else {
            self.p.put_out(b"Input reg is register.dat\n");
            let g = &volume.geom;
            if let Some(t) = lta.xforms.first() {
                let apart = |a: f32, b: f32| f64::from((a - b).abs()) > 0.001;
                if apart(t.src.xsize, g.xsize) || apart(t.src.zsize, g.zsize) {
                    let [a, b, c, d, e] = [g.xsize, g.ysize, g.zsize, t.src.xsize, t.src.zsize]
                        .map(|v| number(f64::from(v)));
                    let text: [&[u8]; 11] = [
                        b"WARNING: the voxel resolution in the source volume (",
                        &a,
                        b",",
                        &b,
                        b",",
                        &c,
                        b") differs \n         from that listed in the registration file (",
                        &d,
                        b",",
                        &[&d[..], b",", &e].concat(),
                        b")",
                    ];
                    say(self.p, &text);
                }
            }
        }
        let m = lta.xforms.first().and_then(|t| t.m_l.clone());
        Ok((subject, m.ok_or(Stop::Exit(1))?))
    }

    /// `LTAread(name)`. The last line of a `register.dat`'s failure tells the `errno` that the C library's `perror` leaves when it
    /// is the first to write on standard error.
    fn transform(&mut self, name: &[u8]) -> Result<Option<Lta>, Stop> {
        let quiet = !spoken();
        let (read, out, err) = apart(self.p, |q| q.lta_read_ex(name, &mut FileSystem));
        self.p.put_out(&out);
        let last = b"error: ltaReadRegisterDat: ";
        let begins = err.windows(last.len()).position(|w| w == last);
        match begins {
            Some(_) if quiet && err.starts_with(b"regio_read_register(): ") => {
                // (its text, then two lines: the `errno`'s, FreeSurfer's)
                let own: Vec<&[u8]> = err.split_inclusive(|&c| c == b'\n').take(2).collect();
                self.p.put_err(&own.concat());
                self.p.errno = INVALID;
                let text = [b"ltaReadRegisterDat: could not read ", name].concat();
                self.p.error_printf(codes::BAD_PARM, &text);
            }
            _ => self.p.put_err(&err),
        }
        read
    }

    /// Whether the volume is a transform's source, and its target.
    fn known(&mut self, volume: &Mri, lta: &Lta) -> [bool; 2] {
        let ends = [
            lta.xforms.first().map(|t| &t.src),
            lta.xforms.last().map(|t| &t.dst),
        ];
        ends.map(|g| {
            g.is_some_and(|g| {
                let mut own = larmorx_fs_core::mri::VolGeom::default();
                self.p.get_vol_geom(&volume.geom, &mut own);
                self.p.vg_is_equal(&own, g, self.o.threshold) != 0
            })
        })
    }

    fn shown(&mut self, title: &str, m: &Matrix) {
        self.p
            .put_out(format!("-------- {title} -----------\n").as_bytes());
        self.p.matrix_print(Some(false), Some(m), 5);
    }

    /// `--rot`, `--trans`: a matrix before the registration.
    fn changed(&mut self, r: Matrix, turn: bool, v: [f64; 3]) -> Result<Matrix, Stop> {
        let what = ["translation", "rotation"][usize::from(turn)];
        self.p.put_out(
            format!("Applying {what} matrix (R=M*R)\nCurrent Reg Matrix is:\n").as_bytes(),
        );
        self.p.matrix_print(Some(false), Some(&r), 5);
        let line = |name: &str, v: [f64; 3]| {
            let [a, b, c] = v.map(|v| sprintf_f64(b"%lf", v));
            [name.as_bytes(), &a, b" ", &b, b" ", &c].concat()
        };
        let m = if turn {
            let radians = v.map(|d| d * (std::f64::consts::PI / 180.0));
            say(self.p, &[&line("  Angles (deg): ", v)]);
            say(self.p, &[&line("  Angles (rad): ", radians)]);
            self.p.put_out(b"  Rotation matrix:\n");
            self.p.mri_angles2_rot_mat(radians)?
        } else {
            say(self.p, &[&line("  Trans (mm): ", v)]);
            self.p.put_out(b"  Translation matrix:\n");
            crate::mri_segreg::shift_matrix(v)
        };
        self.p.matrix_print(Some(false), Some(&m), 5);
        Ok(product(&m, &r))
    }

    /// `--fixtkreg`: a registration made for tkregister's way of finding voxels as one for the nearest.
    fn fixed(&mut self, volume: &Mri, r: Matrix) -> Result<Matrix, Stop> {
        self.p.put_out(b"INFO: fixing tkregister matrix\n");
        self.shown("original matrix", &r);
        let m = self.p.fix_tkreg(&volume.geom, Some(&r))?;
        let m = m.ok_or(Stop::Exit(1))?;
        self.shown("fixed matrix", &m);
        Ok(m)
    }

    /// `--fwhm`.
    fn smoothed(&mut self, volume: Mri) -> Result<Mri, Stop> {
        let mut volume = self.floats(volume)?;
        let fwhm = f64::from(self.o.fwhm);
        let std = (fwhm / larmorx_core::math::log(256.0).sqrt()) as f32;
        let (a, b) = (number(fwhm), number(f64::from(std)));
        let text: [&[u8]; 5] = [
            b"INFO: smoothing volume at fwhm = ",
            &a,
            b" mm (std = ",
            &b,
            b")",
        ];
        say(self.p, &text);
        self.p
            .mri_gaussian_smooth(&mut volume, f64::from(std), 1, Dst::Src, self.threads)?;
        Ok(volume)
    }

    /// `--cortex`, `--mask`: the label and its name.
    fn label(&mut self, subject: &[u8]) -> Result<Option<(Label, Vec<u8>)>, Stop> {
        let o = self.o;
        let name = if o.cortex {
            let whose = o.target.clone().unwrap_or_else(|| subject.to_vec());
            let file = self.sided(b"cortex.label");
            self.path(&whose, &[b"label", &file])?
        } else if let Some(m) = &o.mask {
            m.clone()
        } else {
            return Ok(None);
        };
        say(self.p, &[b"Loading label ", &name]);
        let read = files::label(self.p, None, &name)?;
        if let Some(l) = read {
            return Ok(Some((l, name)));
        }
        let program = self.p.progname.clone();
        let text = [&program[..], b": could not load label file ", &name].concat();
        self.p.error_exit(codes::NO_FILE, &text)?;
        Err(Stop::Exit(255))
    }

    /// The subject's surface with its vertices' normals and, where it is needed, the thickness.
    fn ground(&mut self, subject: &[u8]) -> Result<Ground, Stop> {
        let o = self.o;
        let file = self.sided(&o.surface);
        let file = self.path(subject, &[b"surf", &file])?;
        say(self.p, &[b"Reading surface ", &file]);
        let Some(surface) = read::mris_read(self.p, &file, true)? else {
            let program = self.p.progname.clone();
            let text = [&program[..], b": could not read surface ", &file].concat();
            self.p.error_exit(codes::NO_FILE, &text)?;
            return Err(Stop::Exit(255));
        };
        self.p.put_out(b"Done reading source surface\n");
        let mut thickness = None;
        if o.shown != 0.0 && !o.along.distance || o.fractions.is_some() {
            let name = self.sided(&o.thickness);
            let name = self.path(subject, &[b"surf", &name])?;
            say(self.p, &[b"Reading thickness ", &name]);
            let read = files::values(self.p, &name, surface.position.len())?;
            thickness = Some(read.ok_or(Stop::Exit(1))?);
            self.p.put_out(b"Done\n");
        }
        let mut shape = Shape::bare(surface.mesh.clone(), fours(&surface.position));
        shape.threads = self.threads;
        shape.measure_normals_alone(self.p);
        Ok(Ground {
            normal: shape.normal,
            surface,
            thickness,
        })
    }

    /// From the surface's coordinates to voxels: `inverse(T) R`.
    fn rows(&mut self, volume: &Mri, r: &Matrix) -> Result<Rows, Stop> {
        let t = self.p.vox2ras_tkreg(&volume.geom)?;
        let to_voxels = match self.p.matrix_inverse(Some(&t), None)? {
            Returned::New(m) => m,
            _ => return Err(Stop::Exit(1)),
        };
        let m = product(&to_voxels, r);
        Ok(std::array::from_fn(|r| {
            std::array::from_fn(|c| m.at(r as i32 + 1, c as i32 + 1))
        }))
    }

    /// The values of the vertices' points (step 6), one row of vertices a frame.
    fn sampled(
        &mut self,
        volume: &Mri,
        map: Option<Mri>,
        registration: &Matrix,
        rounding: Rounding,
        g: &Ground,
    ) -> Result<Mri, Stop> {
        let o = self.o;
        let text = [o.along.from, o.along.to, o.along.step].map(|v| number(f64::from(v)));
        say(
            self.p,
            &[b"Projecting ", &text[0], b" ", &text[1], b" ", &text[2]],
        );
        let steps = points(self.p, &o.along)?;
        let interpolation = Interpolation::of(&o.interpolation).unwrap_or(Interpolation::Nearest);
        let taken_for_other = options::mistaken(self.p, o) && self.p.mode().reproduce();
        let distance = o.along.distance != taken_for_other;
        let n = g.surface.position.len();
        for (k, at) in steps.iter().enumerate() {
            let line = format!("{:2} ", k + 1).into_bytes();
            let at = number(f64::from(*at));
            say(self.p, &[&line, &at, b" ", &text[0], b" ", &text[1]]);
            let way: &[u8] = if o.new_way {
                b"using new"
            } else {
                b"using old"
            };
            say(self.p, &[way]);
            if o.new_way {
                if o.shift_reg.is_some() {
                    self.p.put_out(b"using vsmreg\n");
                }
                if k == 0 {
                    // (what ends the first reading)
                    self.map_checked()?;
                }
                if interpolation == Interpolation::Cubic {
                    self.p.put_out(b"MRItoBSpline degree 3\n");
                }
            }
        }
        let rounding = if o.new_way { Rounding::Round } else { rounding };
        let m = self.rows(volume, registration)?;
        let extent = [0, 1, 2].map(|k| volume.geom.extent(k).max(0) as usize);
        let shift = match map {
            None => None,
            Some(map) => {
                let then = match &o.shift_reg {
                    None => None,
                    Some(lta) => {
                        let mut lta = lta.clone();
                        self.p
                            .lta_change_type(&mut lta, lta_type::LINEAR_VOX_TO_VOX)?;
                        lta.xforms.first().and_then(|t| t.m_l.clone())
                    }
                };
                Some(crate::mri_segreg::Shift::new(&map, o.shift_axis, then))
            }
        };
        let image = shift.as_ref().map(|_| extent);
        let (at, normal) = (&g.surface.position, &g.normal[..]);
        let thickness = g.thickness.as_deref();
        let position = |s: usize, v: usize| {
            let d = match (distance, thickness) {
                (true, _) => steps[s],
                (false, Some(t)) => steps[s] * t[v],
                (false, None) => 0.0,
            };
            sample::moved(&m, sample::along(at, normal, v, d))
        };
        let places = sample::places(n, steps.len(), self.threads, |s, v| {
            let mut c = position(s, v);
            if let (Some(shift), Some(extent)) = (&shift, image) {
                match shift.moved(extent, c) {
                    Some(to) => c = to,
                    None => return Place::OUTSIDE,
                }
            }
            sample::place(extent, rounding, c)
        });
        let mut to = self.row_like(volume, n as i32, volume.nframes)?;
        let gather = if o.along.largest {
            Gather::Largest
        } else {
            Gather::Mean
        };
        let voxels = Voxels {
            extent,
            frames: volume.nframes.max(0) as usize,
            kind: volume.kind,
            bytes: volume.voxels.as_deref().unwrap_or_default(),
        };
        let wanted = Wanted {
            places: &places,
            vertices: n,
            steps: steps.len(),
            trilinear: interpolation == Interpolation::Trilinear,
            gather,
        };
        let bytes = to.voxels.as_deref_mut().unwrap_or_default();
        match interpolation {
            Interpolation::Nearest | Interpolation::Trilinear => {
                wanted.values(&voxels, bytes, self.threads);
            }
            Interpolation::Cubic
                if !o.new_way
                    && told(
                        self.p,
                        &FS_1979,
                        "0 at every vertex",
                        "cubic B-splines, as with --use-new",
                    ) => {}
            how => {
                let first_only = how == Interpolation::Sinc
                    && volume.nframes > 1
                    && told(
                        self.p,
                        &FS_1978,
                        "every frame with the first one's values",
                        "each frame sampled",
                    );
                let at = |s: usize, v: usize| position(s, v);
                let shifted = |c: [f32; 3]| match (&shift, image) {
                    (Some(s), Some(e)) => s.moved(e, c),
                    _ => Some(c),
                };
                slow::values(
                    self.p,
                    volume,
                    how,
                    &wanted,
                    &|s, v| shifted(at(s, v)),
                    first_only,
                    bytes,
                    self.threads,
                )?;
            }
        }
        self.p.put_out(b"Done mapping volume to surface\n");
        self.hits(volume, &places, n, steps.len())?;
        Ok(to)
    }

    /// What ends the first reading by a shift map: an axis there is not.
    fn map_checked(&mut self) -> Result<(), Stop> {
        let axis = self.o.shift_axis;
        if self.o.shift_map.is_none() || (1..=3).contains(&axis.unsigned_abs()) {
            return Ok(());
        }
        let text = format!("ERROR: MRIvol2surfVSM: pedir={axis}, must be +/-1, +/-2, +/-3");
        Err(refuse(self.p, &[text.as_bytes()]))
    }

    /// The voxels that vertices fell in (step 7): their count, `--srchit`, `--nvox`.
    fn hits(&mut self, volume: &Mri, places: &[Place], n: usize, steps: usize) -> Result<(), Stop> {
        let o = self.o;
        let mut last: Vec<usize> = places[(steps - 1) * n..]
            .iter()
            .filter(|p| p.inside())
            .map(|p| p.voxel)
            .collect();
        last.sort_unstable();
        last.dedup();
        let count = last.len();
        let text = format!("Number of source voxels hit = {count}\n");
        self.p.put_out(text.as_bytes());
        if o.count.is_none() && o.hits.is_none() {
            return Ok(());
        }
        let mut from = (steps - 1) * n;
        if steps > 1
            && o.fractions.is_none()
            && !told(
                self.p,
                &FS_1982,
                "the last point's voxels",
                "the voxels of every point",
            )
        {
            from = 0;
        }
        let mut of = self.row_like_volume(volume)?;
        let bytes = of.voxels.as_deref_mut().unwrap_or_default();
        let list = bytes.as_chunks_mut::<4>().0;
        let mut count = 0;
        for p in places[from..].iter().filter(|p| p.inside()) {
            let had = f32::from_le_bytes(list[p.voxel]);
            count += usize::from(had == 0.0);
            list[p.voxel] = (had + 1.0).to_le_bytes();
        }
        if let Some(name) = &o.count {
            if std::fs::write(path_of(name), format!("{count}\n")).is_err() {
                say(self.p, &[b"ERROR: could not open nvox file ", name]);
            }
        }
        if let Some(name) = &o.hits {
            self.p.put_out(b"Saving src hit volume.\n");
            let format = o.hits_format.clone().or_else(|| o.default_format.clone());
            let kind = format_of(self.p, &format, name);
            self.p.write_volume(&mut of, name, kind)?;
        }
        Ok(())
    }

    /// One frame in the source's shape, zeros.
    fn row_like_volume(&mut self, volume: &Mri) -> Result<Mri, Stop> {
        self.like(volume, 1)
    }

    /// `n` columns of `float`s with the source's header, voxels of 1 mm.
    fn row_like(&mut self, volume: &Mri, n: i32, frames: i32) -> Result<Mri, Stop> {
        let mut to = self.p.mri_alloc_sequence(n, 1, 1, types::FLOAT, frames)?;
        self.p.mri_copy_header(volume, Some(&mut to))?;
        (to.geom.xsize, to.geom.ysize, to.geom.zsize) = (1.0, 1.0, 1.0);
        Ok(to)
    }

    /// The registered sphere of a subject.
    fn sphere(&mut self, subject: &[u8], source: bool) -> Result<Columns, Stop> {
        let ico = !source && subject == b"ico";
        if ico {
            let order = self.o.order;
            let text = format!("Reading icosahedron, order = {order}, radius = 100\n");
            self.p.put_out(text.as_bytes());
            let home = self
                .p
                .env
                .get("FREESURFER_HOME")
                .unwrap_or(b"(null)")
                .to_vec();
            let name = [&home[..], format!("/lib/bem/ic{order}.tri").as_bytes()].concat();
            say(self.p, &[b"   Reading icosahedron ", &name]);
            let s = read::mris_read(self.p, &name, true)?;
            let Some(s) = s else {
                return Err(refuse(self.p, &[b"ERROR reading icosahedron"]));
            };
            let far = s.position.triples().map(|t| t.map(|c| c * 100.0));
            return Ok(Columns::from_triples(far.collect::<Vec<_>>().into_iter()));
        }
        let name = self.sided(&self.o.sphere);
        let name = self.path(subject, &[b"surf", &name])?;
        let title: &[u8] = if source {
            b"Reading source surface registration \n  "
        } else {
            b"Reading target registration \n   "
        };
        say(self.p, &[title, &name]);
        let Some(s) = read::mris_read(self.p, &name, true)? else {
            let text: &[u8] = if source {
                b"ERROR: reading "
            } else {
                b"ERROR: could not read "
            };
            return Err(refuse(self.p, &[text, &name]));
        };
        Ok(s.position)
    }

    /// The values on the target's vertices (step 8).
    fn mapped(&mut self, subject: &[u8], target: &[u8], values: &Mri) -> Result<Mri, Stop> {
        let o = self.o;
        let source_at = self.sphere(subject, true)?;
        self.p
            .put_out(b"Done loading source registration surface\n");
        let target_at = self.sphere(target, false)?;
        self.p
            .put_out(b"Done loading target registration surface\n");
        say(
            self.p,
            &[b"Mapping Surfaces (", subject, b" -> ", target, b")"],
        );
        let cells = Cells::new(&source_at).zip(Cells::new(&target_at));
        let Some((source, goal)) = cells else {
            return Err(self.lost(0));
        };
        let how = if o.table { Search::Table } else { Search::All };
        let (n, m) = (source_at.len(), target_at.len());
        if o.table {
            self.p
                .put_out(b"surf2surf_nnfr: building source hash (res=16).\n");
        }
        self.p
            .put_out(format!("Surf2Surf: Forward Loop ({m})\n").as_bytes());
        let mut map = match Mapping::forward(&source, &goal, how, self.threads) {
            Ok(m) => m,
            Err(v) => return Err(self.lost(v)),
        };
        if !o.table {
            self.p.put_out(&progress(m));
        }
        self.p.put_out(b"\n");
        if o.both_ways {
            if o.table {
                self.p
                    .put_out(b"surf2surf_nnfr: building target hash (res=16).\n");
            }
            self.p
                .put_out(format!("Surf2Surf: Reverse Loop ({n})\n").as_bytes());
            if let Err(v) = map.back(&source, &goal, how, self.threads) {
                return Err(self.lost(v));
            }
            let text = format!("Reverse Loop had {} hits\n", map.given.len());
            self.p.put_out(text.as_bytes());
        }
        self.p
            .put_out(format!("Surf2Surf: Dividing by number of hits ({m})\n").as_bytes());
        let mut to = self.row_like(values, m as i32, values.nframes)?;
        map.apply(
            values.voxels.as_deref().unwrap_or_default(),
            to.voxels.as_deref_mut().unwrap_or_default(),
            self.threads,
        );
        let (once, never, others, mean) = counted(&map.source_hits);
        self.p
            .put_out(format!("INFO: nSrcLost = {never}\nDone mapping surfaces\n").as_bytes());
        let line = format!(
            "nSrc121 = {once:5}, nSrcLost = {never:5}, nSrcMulti = {others:5}, MnSrcMultiHits = "
        );
        say(self.p, &[line.as_bytes(), &number(mean)]);
        let (once, _, others, mean) = counted(&map.target_hits);
        let line = format!("nTrg121 = {once:5}, nTrgMulti = {others:5}, MnTrgMultiHits = ");
        say(self.p, &[line.as_bytes(), &number(mean)]);
        if let Some(name) = &o.source_hits {
            let v: Vec<f32> = map.source_hits.iter().map(|&h| h as f32).collect();
            paint::write(self.p, &v, name)?;
        }
        if let Some(name) = &o.target_hits {
            if told(self.p, &FS_1983, "FreeSurfer's crash", "the counts written") {
                return Err(CRASHED);
            }
            let v: Vec<f32> = map.target_hits.iter().map(|&h| h as f32).collect();
            paint::write(self.p, &v, name)?;
        }
        Ok(to)
    }

    /// A vertex that no vertex of the other sphere is near.
    fn lost(&mut self, v: usize) -> Stop {
        self.p.note(
            &larmorx_core::defects::FS_1914,
            format!("vertex {v}: an error"),
        );
        let text = format!(
            "ERROR: vertex {v} of a registration surface has no vertex of the other near it\n"
        );
        self.p.put_err(text.as_bytes());
        Stop::Exit(1)
    }

    /// `--surf-fwhm`: the values averaged with their neighbours' on the output's surface.
    fn blurred(&mut self, values: &mut Mri, on: Option<&Surface>) -> Result<(), Stop> {
        let o = self.o;
        let read = match on {
            Some(_) => None,
            None => {
                let file = self.sided(&o.surface);
                let subject = o.target.clone().unwrap_or_default();
                let file = self.path(&subject, &[b"surf", &file])?;
                match read::mris_read(self.p, &file, true)? {
                    Some(s) => Some(s),
                    None => return Err(refuse(self.p, &[b"ERROR: could not read ", &file])),
                }
            }
        };
        let Some(s) = on.or(read.as_ref()) else {
            return Err(Stop::Exit(1));
        };
        let times = blur::times(self.p, s, o.surface_fwhm);
        let (fwhm, n) = (number(o.surface_fwhm), format!(" (n={times})"));
        say(
            self.p,
            &[b"Surface smoothing by fwhm = ", &fwhm, n.as_bytes()],
        );
        let v = values.voxels.as_deref_mut().unwrap_or_default();
        blur::average(&s.mesh, v, times, self.threads);
        Ok(())
    }

    /// `--mask`, `--cortex`: 0 outside the label.
    fn masked(&mut self, values: &mut Mri, label: &Label, name: &[u8]) -> Result<(), Stop> {
        say(self.p, &[b"Masking with ", name]);
        let n = values.geom.width.max(0) as usize;
        let mut kept = vec![false; n];
        for point in label.points() {
            let v = usize::try_from(point.vno).ok();
            if let Some(k) = v.and_then(|v| kept.get_mut(v)) {
                *k = true;
                continue;
            }
            let what = format!("vertex {} of {n}", point.vno);
            self.p.note(&FS_1993, what);
            let text = format!(
                "ERROR: LabelMarkSurface: label point {} exceeds nvertices {n}\n",
                point.vno
            );
            self.p.put_out(text.as_bytes());
            if self.p.mode().reproduce() {
                break;
            }
            return Err(Stop::Exit(1));
        }
        let v = values.voxels.as_deref_mut().unwrap_or_default();
        for frame in v.as_chunks_mut::<4>().0.chunks_mut(n.max(1)) {
            for (x, k) in frame.iter_mut().zip(&kept) {
                if !k {
                    *x = [0; 4];
                }
            }
        }
        Ok(())
    }

    /// The output (steps 9 to 13).
    fn written(&mut self, mut values: Mri) -> Result<i32, Stop> {
        let o = self.o;
        let out = o.out.clone().unwrap_or_default();
        if self.formats.out == PAINT {
            let n = values.geom.width.max(0) as usize;
            let v = values
                .voxels
                .as_deref()
                .unwrap_or_default()
                .as_chunks::<4>()
                .0;
            let frame: Vec<f32> = v[..n].iter().map(|&b| f32::from_le_bytes(b)).collect();
            paint::write(self.p, &frame, &out)?;
            self.p.put_out(b"mri_vol2surf done\n");
            return Ok(0);
        }
        values = self.reshaped(values)?;
        say(self.p, &[b"Writing to ", &out]);
        let g = &values.geom;
        let text = format!("Dim: {} {} {}\n", g.width, g.height, g.depth);
        self.p.put_out(text.as_bytes());
        if let Some(ct) = self.colours.take() {
            self.p.put_out(b"Copying color table to the output\n");
            values.ct = Some(ct);
        }
        let kind = self.formats.out;
        if self.p.write_volume(&mut values, &out, kind)? != 0 {
            return Err(refuse(self.p, &[b"ERROR: saving ", &out]));
        }
        self.p.put_out(b"mri_vol2surf done\n");
        Ok(0)
    }

    /// `--reshape`, `--rf`, `--reshape3d` (step 12).
    fn reshaped(&mut self, mut values: Mri) -> Result<Mri, Stop> {
        let o = self.o;
        let n = values.geom.width;
        let mapped = o.target.is_some();
        if o.reshape {
            let mut f = o.slices;
            if f == 0 {
                f = if o.target.as_deref() == Some(b"ico") {
                    6
                } else if matches!(
                    self.formats.out,
                    ftype::ANALYZE | ftype::ANALYZE4D | ftype::NIFTI1 | ftype::NII
                ) {
                    self.p.get_closest_prime_factor(n, 32768, true).unwrap_or(1)
                } else {
                    let near = o.slices_near;
                    self.p.get_closest_prime_factor(n, near, false).unwrap_or(1)
                };
            }
            if f == n {
                self.p
                    .put_out(b"INFO: nvertices is prime, cannot reshape\n");
            } else {
                self.p
                    .put_out(format!("Reshaping {f} (nvertices = {n})\n").as_bytes());
                let frames = values.nframes;
                let to = self.p.mri_reshape(&mut values, n / f, 1, f, frames)?;
                let Some(to) = to else {
                    return Err(refuse(self.p, &[b"ERROR: mri_reshape could not alloc"]));
                };
                values = to;
            }
        }
        if o.blocks {
            if !mapped
                && told(
                    self.p,
                    &FS_1984,
                    "FreeSurfer's crash",
                    "the vertices reshaped",
                )
            {
                return Err(CRASHED);
            }
            if n != 163_842 {
                let text = b"ERROR: subject must have 163842 vertices to 3d reshape";
                return Err(refuse(self.p, &[text]));
            }
            let frames = values.nframes;
            let to = self.p.mri_reshape(&mut values, 42, 47, 83, frames)?;
            values = to.ok_or(Stop::Exit(1))?;
        }
        Ok(values)
    }
}

/// The lines FreeSurfer writes while it compares every vertex: each hundredth's number, ten a line.
fn progress(n: usize) -> Vec<u8> {
    let mut to = Vec::new();
    for v in (0..n).step_by(100) {
        to.extend_from_slice(format!("{v:5} ").as_bytes());
        if v % 1000 == 900 {
            to.push(b'\n');
        }
    }
    to
}

/// A name, or FreeSurfer's word for none.
#[allow(dead_code)]
fn or_null(n: &Name) -> &[u8] {
    n.as_deref().unwrap_or(b"(null)")
}
