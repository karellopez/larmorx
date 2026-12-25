// SPDX-License-Identifier: Apache-2.0
//! `mri_convert`'s command line (`specs/mri_convert.md` §2.2, §2.3).

use larmorx_core::cscan::{sscanf_i32, strtod, strtol10};
use larmorx_core::defects::{FS_1038, FS_1039, FS_1040, FS_1041};
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::geom::DIAG_INFO;
use larmorx_fs_core::mri::types;
use larmorx_fs_core::sse::{add32, div32, div64, mul32, narrow, widen};
use larmorx_fs_core::{Process, Stop};

use super::{HELP, PROGRAM, SQRT_LOG_256, hint, say};
use crate::text::floats;

/// FreeSurfer's room for a name, and for the frames of `-f`.
const NAME: usize = 1024;
const TRANSFORM_NAME: usize = 2000;
const FRAMES: usize = 2000;

/// What is said of a grid on the command line: the input's (`-i..`) or the output's (`-o..`).
#[derive(Clone, Debug, Default)]
pub struct Axes {
    pub sizes: [Option<f32>; 3],
    pub directions: [Option<[f32; 3]>; 3],
    pub counts: [Option<i32>; 3],
    pub centre: Option<[f32; 3]>,
    pub orientation: Option<Vec<u8>>,
}

/// The conformed grid that is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conform {
    pub on: bool,
    pub keep_directions: bool,
    pub width_256: bool,
    pub smallest: bool,
}

/// How the voxels of another grid are read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Resample {
    #[default]
    Trilinear,
    Nearest,
    Vote,
    Weighted,
    Cubic,
}

/// Voxels written as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ascii {
    Values,
    Places,
    Frames,
}

/// A transform's file, and whether it is inverted.
#[derive(Clone, Debug)]
pub struct Transform {
    pub name: Vec<u8>,
    pub inverted: bool,
}

/// What is told of the input, the template and the output.
#[derive(Clone, Copy, Debug, Default)]
pub struct Reports {
    pub in_info: bool,
    pub out_info: bool,
    pub template_info: bool,
    pub in_stats: bool,
    pub out_stats: bool,
    pub in_matrix: bool,
    pub out_matrix: bool,
}

/// The settings of the DICOM reader that the last check asks about.
#[derive(Clone, Debug, Default)]
pub struct Dicom {
    pub off: bool,
    pub folder: Option<Vec<u8>>,
    pub bids: bool,
    pub no_stack: bool,
    pub dump: Option<Vec<u8>>,
}

#[derive(Clone, Debug)]
pub struct Options {
    pub input: Vec<u8>,
    pub output: Vec<u8>,
    pub in_type: Vec<u8>,
    pub out_type: Vec<u8>,
    pub template_type: Vec<u8>,
    pub from: Axes,
    pub to: Axes,
    pub delta_centre: Option<[f32; 3]>,
    pub reorder: Option<[i32; 3]>,
    pub reorder4: Option<[i32; 4]>,
    pub shift: Option<[i32; 3]>,
    pub upper_threshold: Option<f32>,
    pub outside: i32,
    pub reverse: bool,
    pub reverse_voxels: bool,
    pub swap_labels: bool,
    pub swap_table: Option<[Option<Matrix>; 2]>,
    /// The hemisphere of `--left-right-mirror` and `--left-right-keep`, the last one given, and
    /// whether the first was.
    pub half: Option<u8>,
    pub mirror: bool,
    pub flip_columns: bool,
    pub reverse_slices: bool,
    pub ascii: Option<Ascii>,
    pub in_table: bool,
    pub out_table: bool,
    pub invert_contrast: f32,
    pub conform: Conform,
    pub conform_size: f32,
    pub delete_commands: bool,
    pub transform_name: Option<Vec<u8>>,
    pub sphinx: bool,
    /// The auto-alignment matrix: the inner `None` for a file that gave none.
    pub autoalign: Option<Option<Matrix>>,
    pub keep_type: bool,
    pub store_original: bool,
    pub parse_only: bool,
    pub reports: Reports,
    pub read_only: bool,
    pub no_write: bool,
    pub force_ras_good: bool,
    pub split: bool,
    pub transform: Option<Transform>,
    pub like: Option<Vec<u8>>,
    pub crop: Option<[i32; 3]>,
    pub crop_size: [i32; 3],
    pub crop_slices: Option<[i32; 2]>,
    pub devolve: Option<Vec<u8>>,
    pub upsample: Option<i32>,
    pub colours: Option<Vec<u8>>,
    pub voxel_size: Option<[f32; 3]>,
    pub downsample: Option<[f32; 3]>,
    pub downsample_old: Option<[f32; 3]>,
    pub halve_morph: bool,
    pub antialias: bool,
    pub fwhm: f32,
    pub deviation: f32,
    pub reductions: i32,
    pub repetition: Option<f32>,
    pub inversion: Option<f32>,
    pub echo: Option<f32>,
    pub flip_angle: Option<f32>,
    pub kind: Option<i32>,
    pub rescale: f32,
    pub scale: f32,
    pub out_scale: f32,
    pub rescale_voxel: Option<[i32; 3]>,
    pub resample: Resample,
    pub subject: Option<Vec<u8>>,
    pub image_stem: Option<Vec<u8>>,
    /// `-cg`: a GDF volume cut to its header's box.
    pub crop_gdf: bool,
    pub reslice_like: Option<Vec<u8>>,
    pub frames: Vec<i32>,
    pub middle_frame: bool,
    pub erode: Option<i32>,
    pub dilate: Option<i32>,
    pub dilate_mask: Option<Vec<u8>>,
    pub cut_ends: Option<i32>,
    pub slice_bias: Option<f32>,
    pub subsample: Option<[i32; 3]>,
    pub in_like: Option<Vec<u8>>,
    pub first_dicom: Option<Vec<u8>>,
    pub roi: bool,
    pub fill_outlines: bool,
    pub zero_outlines: bool,
    pub smooth_outlines: Option<i32>,
    pub colour_file: Option<Vec<u8>>,
    pub no_translation: bool,
    pub no_scale: i32,
    pub nth_frame: Option<i32>,
    pub spm_zeros: Option<i32>,
    pub keep_pound: bool,
    pub zero_ge: bool,
    pub skip: i32,
    pub drop: i32,
    pub dicom: Dicom,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            input: Vec::new(),
            output: Vec::new(),
            in_type: Vec::new(),
            out_type: Vec::new(),
            template_type: Vec::new(),
            from: Axes::default(),
            to: Axes::default(),
            delta_centre: None,
            reorder: None,
            reorder4: None,
            shift: None,
            upper_threshold: None,
            outside: 0,
            reverse: false,
            reverse_voxels: false,
            swap_labels: false,
            swap_table: None,
            half: None,
            mirror: false,
            flip_columns: false,
            reverse_slices: false,
            ascii: None,
            in_table: false,
            out_table: false,
            invert_contrast: -1.0,
            conform: Conform::default(),
            conform_size: 1.0,
            delete_commands: false,
            transform_name: None,
            sphinx: false,
            autoalign: None,
            keep_type: false,
            store_original: false,
            parse_only: false,
            reports: Reports::default(),
            read_only: false,
            no_write: false,
            force_ras_good: false,
            split: false,
            transform: None,
            like: None,
            crop: None,
            crop_size: [256; 3],
            crop_slices: None,
            devolve: None,
            upsample: None,
            colours: None,
            voxel_size: None,
            downsample: None,
            downsample_old: None,
            halve_morph: false,
            antialias: false,
            fwhm: -1.0,
            deviation: -1.0,
            reductions: 0,
            repetition: None,
            inversion: None,
            echo: None,
            flip_angle: None,
            kind: None,
            rescale: 1.0,
            scale: 1.0,
            out_scale: 1.0,
            rescale_voxel: None,
            resample: Resample::default(),
            subject: None,
            image_stem: None,
            crop_gdf: false,
            reslice_like: None,
            frames: Vec::new(),
            middle_frame: false,
            erode: None,
            dilate: None,
            dilate_mask: None,
            cut_ends: None,
            slice_bias: None,
            subsample: None,
            in_like: None,
            first_dicom: None,
            roi: false,
            fill_outlines: false,
            zero_outlines: false,
            smooth_outlines: None,
            colour_file: None,
            no_translation: false,
            no_scale: 0,
            nth_frame: None,
            spm_zeros: None,
            keep_pound: false,
            zero_ge: false,
            skip: 0,
            drop: 0,
            dicom: Dicom::default(),
        }
    }
}

/// An option and the arguments after it.
struct Taking<'a> {
    option: &'a [u8],
    rest: &'a [Vec<u8>],
}

/// `<program>: <what>` after an empty line on standard error, the hint to the help, exit status 1.
pub fn wrong(p: &mut Process, what: &[u8]) -> Stop {
    p.put_err(&[b"\n", PROGRAM.as_bytes(), b": ", what, b"\n"].concat());
    hint(p);
    Stop::Exit(1)
}

/// Exit status 1 after a line on standard output, or on standard error.
fn stop_out(p: &mut Process, what: &str) -> Stop {
    say(p, what);
    Stop::Exit(1)
}

pub fn stop_err(p: &mut Process, what: &[u8]) -> Stop {
    p.put_err(&[what, b"\n"].concat());
    Stop::Exit(1)
}

/// An integer that takes a whole argument: the low 32 bits of C's `long`.
fn whole_number(s: &[u8]) -> Option<i32> {
    let (v, used) = strtol10(s);
    (used == s.len()).then_some(v as i32)
}

impl<'a> Taking<'a> {
    fn too_few(&self, p: &mut Process, count: usize, what: &str) -> Stop {
        let have = self.rest.len();
        let text = format!(" expects {count} {what}; only {have} arguments after flag");
        wrong(p, &[b"argument ", self.option, text.as_bytes()].concat())
    }

    /// `count` arguments, none of them empty, each what `read` makes of it.
    fn numbers<T>(
        &mut self,
        p: &mut Process,
        count: usize,
        what: &str,
        read: impl Fn(&mut Process, &[u8], &[u8]) -> Result<T, Stop>,
    ) -> Result<Vec<T>, Stop> {
        if self.rest.len() < count {
            return Err(self.too_few(p, count, what));
        }
        let (mine, rest) = self.rest.split_at(count);
        self.rest = rest;
        let mut out = Vec::with_capacity(count);
        for s in mine {
            if s.is_empty() {
                let text = [b"argument to ", self.option, b" flag is null"].concat();
                return Err(wrong(p, &text));
            }
            out.push(read(p, self.option, s)?);
        }
        Ok(out)
    }

    fn integers(&mut self, p: &mut Process, count: usize) -> Result<Vec<i32>, Stop> {
        self.numbers(p, count, "integers", |p, option, s| {
            let Some(v) = whole_number(s) else {
                let end = format!(" flag, incorrect # of args (need {count})?");
                let text = [
                    b"error converting \"",
                    s,
                    b"\" to an integer for ",
                    option,
                    end.as_bytes(),
                ];
                return Err(wrong(p, &text.concat()));
            };
            Ok(v)
        })
    }

    fn floats(&mut self, p: &mut Process, count: usize) -> Result<Vec<f32>, Stop> {
        self.numbers(p, count, "floats", |p, option, s| {
            let (v, used) = strtod(s);
            if used != s.len() {
                let end = format!(" flag: incorrect # of args? Need {count}");
                let text = [
                    b"error converting \"",
                    s,
                    b"\" to a float for ",
                    option,
                    end.as_bytes(),
                ];
                return Err(wrong(p, &text.concat()));
            }
            Ok(narrow(v))
        })
    }

    fn integer(&mut self, p: &mut Process) -> Result<i32, Stop> {
        Ok(self.integers(p, 1)?[0])
    }

    /// Integers that FreeSurfer reads one by one, each with the argument before it as its option's name.
    fn one_by_one<const N: usize>(&mut self, p: &mut Process) -> Result<[i32; N], Stop> {
        let mut out = [0; N];
        for v in &mut out {
            let next = self.rest.first();
            *v = self.integer(p)?;
            self.option = next.map_or(self.option, |s| s);
        }
        Ok(out)
    }

    fn float(&mut self, p: &mut Process) -> Result<f32, Stop> {
        Ok(self.floats(p, 1)?[0])
    }

    fn three(&mut self, p: &mut Process) -> Result<[i32; 3], Stop> {
        let v = self.integers(p, 3)?;
        Ok([v[0], v[1], v[2]])
    }

    fn vector(&mut self, p: &mut Process) -> Result<[f32; 3], Stop> {
        let v = self.floats(p, 3)?;
        Ok([v[0], v[1], v[2]])
    }

    fn next(&mut self) -> Option<Vec<u8>> {
        let (first, rest) = self.rest.split_first()?;
        self.rest = rest;
        Some(first.clone())
    }

    fn name_within(&mut self, p: &mut Process, room: usize) -> Result<Vec<u8>, Stop> {
        let Some(name) = self.next() else {
            return Err(self.no_name(p));
        };
        long_name(p, &name, room);
        Ok(name)
    }

    fn name(&mut self, p: &mut Process) -> Result<Vec<u8>, Stop> {
        self.name_within(p, NAME)
    }

    fn no_name(&self, p: &mut Process) -> Stop {
        let text = [
            b"argument ",
            self.option,
            b" expects an extra argument; none found",
        ];
        wrong(p, &text.concat())
    }

    /// C's `atof` of the next argument (FS-1038: none).
    fn loose(&mut self, p: &mut Process) -> Result<f32, Stop> {
        match self.next() {
            Some(s) => Ok(narrow(strtod(&s).0)),
            None => {
                p.note(&FS_1038, "an error");
                Err(self.too_few(p, 1, "floats"))
            }
        }
    }

    /// A direction, of length 1.
    fn direction(&mut self, p: &mut Process, name: &str) -> Result<[f32; 3], Stop> {
        let v = self.vector(p)?;
        let square = |a| mul32(a, a);
        let sum = add32(add32(square(v[0]), square(v[1])), square(v[2]));
        let length = narrow(widen(sum).sqrt());
        if length == 0.0 {
            let what = b"directions must have non-zero magnitude; ";
            let given = floats(&format!("{name} = (%g, %g, %g)"), &v);
            return Err(wrong(p, &[&what[..], &given].concat()));
        }
        if length == 1.0 {
            return Ok(v);
        }
        p.put_out(&floats(
            &format!("normalizing {name}: (%g, %g, %g) -> "),
            &v,
        ));
        let v = v.map(|a| div32(a, length));
        p.put_out(&floats("(%g, %g, %g)\n", &v));
        Ok(v)
    }

    /// The hemisphere of `--left-right-mirror` and `--left-right-keep`.
    fn hemisphere(&mut self, p: &mut Process) -> Result<Option<u8>, Stop> {
        let name = self.name(p)?;
        if name != b"lh" && name != b"rh" {
            let end = [
                b"ERROR: pass either 'lh' or 'rh' with ",
                self.option,
                b"!\n",
            ]
            .concat();
            p.put_out(&end);
            return Err(Stop::Exit(1));
        }
        Ok(Some(name[0]))
    }

    /// `-f`: the next argument and every following one that is a number.
    fn frames(&mut self, p: &mut Process) -> Result<Vec<i32>, Stop> {
        let more = |s: &&Vec<u8>| s.first() != Some(&b'-') && whole_number(s).is_some();
        let count = 1 + self.rest.iter().skip(1).take_while(more).count();
        if count > FRAMES {
            p.note(&FS_1041, "every frame kept");
        }
        self.integers(p, count)
    }

    /// `--rescale-voxel`: three numbers as `sscanf` reads them.
    fn voxel(&mut self, p: &mut Process) -> Result<[i32; 3], Stop> {
        if self.rest.len() < 3 {
            p.note(&FS_1038, "an error");
            return Err(self.too_few(p, 3, "integers"));
        }
        let mut v = [0; 3];
        for v in &mut v {
            let s = self.next().unwrap_or_default();
            *v = sscanf_i32(&s).unwrap_or_else(|| {
                p.note(&FS_1040, "0");
                0
            });
        }
        say(p, &format!("rescale voxel {} {} {}", v[0], v[1], v[2]));
        Ok(v)
    }
}

/// FS-1039: a name longer than FreeSurfer's room.
fn long_name(p: &mut Process, name: &[u8], room: usize) {
    if name.len() >= room {
        p.note(&FS_1039, "the whole name");
    }
}

fn set(p: &mut Process, name: &str, value: &str) {
    p.env.set(name.as_bytes(), value.as_bytes());
}

/// The options, or the end of the program that one of them is.
pub fn parse(p: &mut Process, args: &[Vec<u8>]) -> Result<Options, Stop> {
    let mut o = Options::default();
    let mut rest = args;
    while let Some((option, after)) = rest.split_first() {
        let mut t = Taking {
            option,
            rest: after,
        };
        if !take(p, &mut o, &mut t)? {
            if option.starts_with(b"-") {
                return Err(wrong(p, &[b"unknown flag \"", &option[..], b"\""].concat()));
            }
            long_name(p, option, NAME);
            if o.input.is_empty() {
                o.input.clone_from(option);
            } else if o.output.is_empty() {
                o.output.clone_from(option);
            } else {
                let last = after.is_empty();
                let (head, end): (&[u8], &[u8]) = if last {
                    (b"extra argument (\"", b"\")")
                } else {
                    (b"extra arguments (\"", b"\" and following)")
                };
                return Err(wrong(p, &[head, option, end].concat()));
            }
        }
        rest = t.rest;
    }
    together(p, &o)?;
    Ok(o)
}

/// One option: whether it is one.
fn take(p: &mut Process, o: &mut Options, t: &mut Taking) -> Result<bool, Stop> {
    if grid(p, o, t)? || dicom(p, o, t)? {
        return Ok(true);
    }
    match t.option {
        b"-r" | b"--reorder" => o.reorder = Some(t.three(p)?),
        b"-r4" | b"--reorder4" => {
            let v = t.integers(p, 4)?;
            o.reorder4 = Some([v[0], v[1], v[2], v[3]]);
        }
        b"--shift" => o.shift = Some(t.three(p)?),
        b"-ut" | b"--upper_thresh" => o.upper_threshold = Some(t.float(p)?),
        b"-oval" | b"--outside_val" => {
            o.outside = t.integer(p)?;
            say(p, &format!("setting outside val to {}", o.outside));
        }
        // (read before the other arguments)
        b"--debug" => {}
        b"--left-right-reverse" => o.reverse = true,
        b"--left-right-reverse-pix" => o.reverse_voxels = true,
        b"--left-right-swap-label" => o.swap_labels = true,
        b"--left-right-swap-label-table" => {
            let mut table = [None, None];
            for m in &mut table {
                let name = t.name(p)?;
                *m = p.matrix_read_txt(&name)?;
            }
            o.swap_table = Some(table);
            o.swap_labels = true;
        }
        b"--left-right-mirror" => {
            o.half = t.hemisphere(p)?;
            o.mirror = true;
        }
        b"--left-right-keep" => o.half = t.hemisphere(p)?,
        b"--flip-cols" => o.flip_columns = true,
        b"--slice-reverse" => o.reverse_slices = true,
        b"--ascii" => o.ascii = Some(Ascii::Values),
        b"--ascii+crsf" => o.ascii = Some(Ascii::Places),
        b"--ascii-fcol" => o.ascii = Some(Ascii::Frames),
        b"--in_stats_table" => o.in_table = true,
        b"--out_stats_table" => o.out_table = true,
        b"--invert_contrast" => o.invert_contrast = t.float(p)?,
        b"-i" | b"--input_volume" => o.input = t.name(p)?,
        b"-o" | b"--output_volume" => o.output = t.name(p)?,
        b"-c" | b"--conform" => o.conform.on = true,
        b"--conform-dc" => {
            o.conform.on = true;
            o.conform.keep_directions = true;
        }
        b"--cw256" => {
            o.conform.on = true;
            o.conform.width_256 = true;
        }
        b"-cm" | b"--conform_min" => {
            o.conform.on = true;
            o.conform.smallest = true;
        }
        b"-cs" | b"--conform_size" => {
            o.conform_size = t.float(p)?;
            o.conform.on = true;
        }
        b"--delete-cmds" => o.delete_commands = true,
        b"--new-transform-fname" => o.transform_name = Some(t.name_within(p, TRANSFORM_NAME)?),
        b"--sphinx" => o.sphinx = true,
        b"--autoalign" => {
            let name = t.name(p)?;
            let m = p.matrix_read_txt(&name)?;
            say(p, "Auto Align Matrix");
            p.matrix_print(Some(false), m.as_ref(), 5);
            o.autoalign = Some(m);
        }
        b"-nc" | b"--nochange" => o.keep_type = true,
        b"-so" | b"--store_orig_ras2vox" => o.store_original = true,
        b"-po" | b"--parse_only" => o.parse_only = true,
        b"-ii" | b"--in_info" => o.reports.in_info = true,
        b"-oi" | b"--out_info" => o.reports.out_info = true,
        b"-ti" | b"--template_info" => o.reports.template_info = true,
        b"-is" | b"--in_stats" => o.reports.in_stats = true,
        b"-os" | b"--out_stats" => o.reports.out_stats = true,
        b"-im" | b"--in_matrix" => o.reports.in_matrix = true,
        b"-om" | b"--out_matrix" => o.reports.out_matrix = true,
        b"-ro" | b"--read_only" => o.read_only = true,
        b"-nw" | b"--no_write" => o.no_write = true,
        b"--force_ras_good" => o.force_ras_good = true,
        b"--split" => o.split = true,
        b"-at" | b"--apply_transform" | b"-T" => {
            o.transform = Some(Transform {
                name: t.name(p)?,
                inverted: false,
            });
        }
        b"-ait" | b"--apply_inverse_transform" => {
            let name = t.name(p)?;
            if std::fs::File::open(larmorx_fs_core::files::path_of(&name)).is_err() {
                let text = [b"ERROR: cannot find transform file ", &name[..]].concat();
                return Err(stop_err(p, &text));
            }
            o.transform = Some(Transform {
                name,
                inverted: true,
            });
        }
        b"--like" => o.like = Some(t.name(p)?),
        b"--crop" => o.crop = Some(t.three(p)?),
        b"--cropsize" => {
            o.crop_size = t.three(p)?;
            o.crop.get_or_insert([128; 3]);
        }
        b"--slice-crop" => {
            let v: [i32; 2] = t.one_by_one(p)?;
            if v[0] > v[1] {
                return Err(stop_err(p, b"ERROR: s_start > s_end"));
            }
            o.crop_slices = Some(v);
        }
        b"--devolvexfm" => o.devolve = Some(t.name(p)?),
        b"--upsample" => o.upsample = Some(t.integer(p)?),
        b"--ctab" => o.colours = Some(t.name(p)?),
        b"--no-ctab" | b"--remove-ctab" => o.colours = Some(b"remove".to_vec()),
        b"-vs" | b"--voxsize" | b"-voxsize" => o.voxel_size = Some(t.vector(p)?),
        b"-ds" | b"--downsample" | b"-downsample" => o.downsample = Some(t.vector(p)?),
        b"-dsold" | b"--downsampleold" | b"-downsampleold" => {
            o.downsample_old = Some(t.vector(p)?);
        }
        b"-ds2" | b"--downsample2" => o.halve_morph = true,
        b"--antialias" => o.antialias = true,
        b"--nthreads" | b"--threads" => {
            let n = t.integer(p)?;
            say(p, &format!("\nSet OPEN MP NUM threads to {n}"));
            set(p, "OMP_NUM_THREADS", &n.to_string());
        }
        b"--fwhm" => {
            o.fwhm = t.float(p)?;
            o.deviation = narrow(div64(widen(o.fwhm), SQRT_LOG_256));
            p.put_out(&floats("fwhm = %g, gstd = %g\n", &[o.fwhm, o.deviation]));
        }
        b"--reduce" => {
            o.reductions = t.integer(p)?;
            say(p, &format!("reducing input image {} times", o.reductions));
        }
        b"-tr" => o.repetition = Some(t.float(p)?),
        b"-TI" => o.inversion = Some(t.float(p)?),
        b"-te" => o.echo = Some(t.float(p)?),
        b"-flip_angle" => o.flip_angle = Some(t.float(p)?),
        b"-odt" | b"--out_data_type" => {
            let name = t.name(p)?;
            o.kind = Some(match &name.to_ascii_lowercase()[..] {
                b"uchar" => types::UCHAR,
                b"short" => types::SHORT,
                b"int" => types::INT,
                b"float" => types::FLOAT,
                b"rgb" => types::RGB,
                _ => return Err(unknown(p, "data", &name)),
            });
        }
        b"-rt" | b"--resample_type" => {
            let name = t.name(p)?;
            o.resample = match &name.to_ascii_lowercase()[..] {
                b"interpolate" => Resample::Trilinear,
                b"nearest" => Resample::Nearest,
                b"vote" => Resample::Vote,
                b"weighted" => Resample::Weighted,
                b"cubic" => Resample::Cubic,
                _ => return Err(unknown(p, "resample", &name)),
            };
        }
        b"--rescale" => o.rescale = t.loose(p)?,
        b"-sc" | b"--scale" => o.scale = t.loose(p)?,
        b"-osc" | b"--out-scale" => o.out_scale = t.loose(p)?,
        b"--rescale-voxel" => o.rescale_voxel = Some(t.voxel(p)?),
        b"-it" | b"--in_type" => o.in_type = t.name(p)?,
        b"-ot" | b"--out_type" => o.out_type = t.name(p)?,
        b"-tt" | b"--template_type" => o.template_type = t.name(p)?,
        b"-sn" | b"--subject_name" => o.subject = Some(t.name(p)?),
        b"-gis" | b"--gdf_image_stem" => {
            let name = t.name(p)?;
            if name.is_empty() {
                return Err(wrong(p, b"zero length GDF image stem given"));
            }
            o.image_stem = Some(name);
        }
        b"-rl" | b"--reslice_like" => o.reslice_like = Some(t.name(p)?),
        b"-f" | b"--frame" => o.frames = t.frames(p)?,
        b"--mid-frame" => o.middle_frame = true,
        b"--erode-seg" => o.erode = Some(t.integer(p)?),
        b"--dil-seg" => o.dilate = Some(t.integer(p)?),
        b"--dil-seg-mask" => o.dilate_mask = Some(t.name(p)?),
        b"--cutends" => o.cut_ends = Some(t.integer(p)?),
        b"--slice-bias" => o.slice_bias = Some(t.float(p)?),
        b"--fsubsample" => {
            let v: [i32; 3] = t.one_by_one(p)?;
            if v[1] == 0 {
                return Err(stop_out(p, "ERROR: don't use subsample delta = 0"));
            }
            o.subsample = Some(v);
        }
        b"-il" | b"--in_like" => o.in_like = Some(t.name(p)?),
        b"-roi" | b"--roi" => o.roi = true,
        b"-fp" | b"--fill_parcellation" => o.fill_outlines = true,
        b"-zo" | b"--zero_outlines" => o.zero_outlines = true,
        b"-sp" | b"--smooth_parcellation" => {
            let n = t.integer(p)?;
            if !(14..=26).contains(&n) {
                let what = b"clean parcellation count must be between 14 and 26, inclusive";
                return Err(wrong(p, what));
            }
            o.smooth_outlines = Some(n);
        }
        b"-cf" | b"--color_file" => o.colour_file = Some(t.name(p)?),
        b"-nt" | b"--no_translate" => o.no_translation = true,
        b"-ns" | b"--no_scale" => o.no_scale = t.integer(p)?,
        b"-nth" | b"--nth_frame" => o.nth_frame = Some(t.integer(p)?),
        b"-cg" | b"--crop_gdf" => o.crop_gdf = true,
        b"-u" | b"--usage" | b"--help" | b"-h" => {
            p.put_out(HELP);
            return Err(Stop::Exit(0));
        }
        b"--no-strip-pound" => o.keep_pound = true,
        b"--nskip" | b"--ndrop" => {
            let n = t.integer(p)?;
            let (name, to) = if t.option == b"--nskip" {
                ("nskip", &mut o.skip)
            } else {
                ("ndrop", &mut o.drop)
            };
            *to = n;
            say(p, &format!("{name} = {n}"));
            if n < 0 {
                return Err(stop_out(p, &format!("ERROR: {name} cannot be negative")));
            }
        }
        b"--diag" => p.gdiag_no = t.integer(p)?,
        b"--diag-debug" => p.gdiag |= DIAG_INFO,
        _ => return Ok(false),
    }
    Ok(true)
}

fn unknown(p: &mut Process, what: &str, name: &[u8]) -> Stop {
    let head = format!("unknown {what} type \"");
    wrong(p, &[head.as_bytes(), name, b"\""].concat())
}

/// The options that say something of the input's grid or of the output's.
fn grid(p: &mut Process, o: &mut Options, t: &mut Taking) -> Result<bool, Stop> {
    const NAMES: [&str; 3] = ["i", "j", "k"];
    let sides = [(&mut o.from, "in", b'i'), (&mut o.to, "out", b'o')];
    for (axes, side, letter) in sides {
        for (k, axis) in NAMES.iter().enumerate() {
            let is = |short: &str, long: &str| {
                let short = [&[b'-', letter], axis.as_bytes(), short.as_bytes()].concat();
                t.option == short || t.option == format!("--{side}_{axis}_{long}").as_bytes()
            };
            if is("s", "size") {
                axes.sizes[k] = Some(t.float(p)?);
                return Ok(true);
            }
            if is("d", "direction") {
                let name = format!("{side}_{axis}_direction");
                axes.directions[k] = Some(t.direction(p, &name)?);
                return Ok(true);
            }
            if is("c", "count") || t.option == [&[b'-', letter, b'n'], axis.as_bytes()].concat() {
                axes.counts[k] = Some(t.integer(p)?);
                return Ok(true);
            }
        }
        if t.option == [b'-', letter, b'c'] || t.option == format!("--{side}_center").as_bytes() {
            axes.centre = Some(t.vector(p)?);
            return Ok(true);
        }
        if t.option == [b'-', letter, b'o']
            || t.option == format!("--{side}_orientation").as_bytes()
        {
            let name = t.name(p)?;
            if let Some(why) = p.mri_check_orientation_string(&name) {
                let head: &[u8] = if side == "in" {
                    b"ERROR: with in orientation string "
                } else {
                    b"ERROR: with out_orientation string "
                };
                p.put_out(&[head, &name, b"\n", &why, b"\n"].concat());
                return Err(Stop::Exit(1));
            }
            axes.orientation = Some(name);
            return Ok(true);
        }
    }
    if matches!(t.option, b"-dic" | b"--delta_in_center") {
        o.delta_centre = Some(t.vector(p)?);
        return Ok(true);
    }
    Ok(false)
}

/// The options of the readers of scanners' files, most of them variables that those read.
fn dicom(p: &mut Process, o: &mut Options, t: &mut Taking) -> Result<bool, Stop> {
    // (`--dcm2niix-...` is `-dcm2niix-...`)
    let option = t.option.strip_prefix(b"-").unwrap_or(t.option);
    let option = option.strip_prefix(b"-").unwrap_or(option);
    match t.option {
        b"--no-dwi" => set(p, "FS_LOAD_DWI", "0"),
        b"--no-rescale-dicom" => set(p, "FS_RESCALE_DICOM", "0"),
        b"--bvec-scanner" => set(p, "FS_DESIRED_BVEC_SPACE", "1"),
        b"--bvec-voxel" => set(p, "FS_DESIRED_BVEC_SPACE", "2"),
        b"--no-analyze-rescale" => set(p, "FS_ANALYZE_NO_RESCALE", "1"),
        b"--bfile-little-endian" => set(p, "BFILE_LITTLE_ENDIAN", "1"),
        b"--mosaic-fix-noascii" => set(p, "FS_MOSAIC_FIX_NOASCII", "1"),
        b"-siemensBVecsCross" => set(p, "FS_dcmGetDWIParamsSiemens_VoxelSpace", "1"),
        b"-no-siemensBVecsCross" => p.env.remove(b"FS_dcmGetDWIParamsSiemens_VoxelSpace"),
        b"--nslices-override" | b"--ncols-override" | b"--nrows-override" => {
            let n = t.integer(p)?;
            let (variable, name) = match t.option {
                b"--nslices-override" => ("NSLICES_OVERRIDE", "NSlicesOverride"),
                b"--ncols-override" => ("NCOLS_OVERRIDE", "NColsOverride"),
                _ => ("NROWS_OVERRIDE", "NRowsOverride"),
            };
            set(p, variable, &n.to_string());
            say(p, &format!("{name} {n}"));
        }
        b"--status" | b"--statusfile" => {
            let Some(name) = t.next() else {
                return Err(stop_err(
                    p,
                    b"ERROR: option --statusfile requires one argument",
                ));
            };
            if std::fs::write(larmorx_fs_core::files::path_of(&name), "0\n").is_err() {
                let text = [b"ERROR: could not open ", &name[..], b" for writing"].concat();
                return Err(stop_err(p, &text));
            }
        }
        b"--sdcmlist" => {
            let Some(name) = t.next() else {
                return Err(stop_err(
                    p,
                    b"ERROR: option --sdcmlist requires one argument",
                ));
            };
            if std::fs::File::open(larmorx_fs_core::files::path_of(&name)).is_err() {
                let text = [b"ERROR: could not open ", &name[..], b" for reading"].concat();
                return Err(stop_err(p, &text));
            }
        }
        b"--nspmzeropad" | b"--out_nspmzeropad" | b"--in_nspmzeropad" => {
            let of_input = t.option == b"--in_nspmzeropad";
            let Some(digits) = t.next() else {
                let name = if of_input { "in" } else { "out" };
                let text = format!("ERROR: option --{name}_nspmzeropad requires one argument");
                return Err(stop_err(p, text.as_bytes()));
            };
            if of_input {
                o.spm_zeros = sscanf_i32(&digits).or(o.spm_zeros);
            }
        }
        b"-zgez" | b"--zero_ge_z_offset" => o.zero_ge = true,
        b"-nozgez" | b"--no_zero_ge_z_offset" => o.zero_ge = false,
        b"--first-dicom" => o.first_dicom = Some(t.name(p)?),
        b"--mra" | b"--auto-slice-res" => {}
        b"-siemens-ascii-dump" | b"-siemens-ascii-alt-dump" | b"-dicomread2" | b"-dicomread0" => {}
        b"-dicomread3" => o.dicom.off = false,
        _ => match option {
            b"dcm2niix" => o.dicom.off = false,
            b"no-dcm2niix" => o.dicom.off = true,
            b"createBIDS" | b"dcm2niix-createBIDS" => o.dicom.bids = true,
            b"dcm2niix-no-ForceStackSameSeries" => o.dicom.no_stack = true,
            b"dcm2niix-singlefile" => {}
            b"dcm2niix-outdir" => o.dicom.folder = t.next(),
            b"dcm2niix-info-dump" => o.dicom.dump = t.next(),
            b"dcm2niix-dicom-flist" => drop(t.next()),
            b"dcm2niix-opts" => {
                if t.next().is_none() {
                    p.note(&FS_1038, "an error");
                    return Err(t.no_name(p));
                }
            }
            _ => return Ok(false),
        },
    }
    Ok(true)
}

/// The options that cannot stand together.
fn together(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let d = &o.dicom;
    let wrong: &[u8] = if d.off && (d.folder.is_some() || d.bids || d.no_stack || d.dump.is_some())
    {
        b"ERROR: option --dcm2niix-outdir <>, -dcm2niix-createBIDS, -dcm2niix-no-ForceStackSameSeries, --dcm2niix-info-dump <> are only valid with -dcm2niix"
    } else if d.bids && d.folder.is_none() {
        b"ERROR: use --dcm2niix-outdir <> to specify output directory for BIDS"
    } else if o.antialias && o.voxel_size.is_none() {
        b"ERROR: use --voxsize to specify voxel size for --antialias"
    } else if o.antialias && o.fwhm > 0.0 {
        b"ERROR: --antialias and --fwhm are mutually excluded!\n       use --antialias to automatically calculate FWHM, \n       or, --fwhm to specify desired FWHM"
    } else if o.force_ras_good && o.from.directions.iter().any(Option::is_some) {
        b"ERROR: cannot use --force_ras_good and --in_?_direction_flag"
    } else if o.downsample.is_some() && o.downsample_old.is_some() {
        b"ERROR: --downsample and --downsampleold are mutually exclusive"
    } else {
        return Ok(());
    };
    Err(stop_err(p, wrong))
}
