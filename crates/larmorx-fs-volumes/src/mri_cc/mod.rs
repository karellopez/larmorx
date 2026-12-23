// SPDX-License-Identifier: Apache-2.0
//! `mri_cc` (`specs/mri_cc.md`): the corpus callosum in a segmentation, in five parts along its length.
//!
//! [`program`] reads the command line ([`options`], §1). With a segmentation (§2) the plane between
//! the hemispheres is found ([`plane`]), the callosum in the volume made upright ([`upright`]), its
//! fornix taken off ([`fornix`]); without one (§3) it is found in the white matter ([`white`]). Then
//! it is divided and labelled ([`divide`], §4).

mod cut;
mod divide;
mod fornix;
mod options;
mod plane;
mod upright;
mod white;

use std::io::Write;
use std::time::Instant;

use larmorx_core::defects::{FS_1204, FS_1214};
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::maths::histo::DIAG_WRITE;
use larmorx_fs_core::maths::matrix::Matrix;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::{DIAG_VERBOSE, codes};
use larmorx_fs_core::romp::thread_count;
use larmorx_fs_core::{Process, Stop};

use crate::bits::Bits;
use crate::input::Reader;
use crate::text::doubles;
use crate::voxels::{Reading, in_pieces};
use options::{Options, degrees};
use plane::{Halves, Plane};
use upright::{LEFT, RIGHT, Sides};

const PROGRAM: &str = "mri_cc";
const HELP: &[u8] = include_bytes!("help.txt");
/// The end of FreeSurfer's program by a crash, and by the C library's.
const CRASHED: Stop = Stop::Exit(139);
const ABORTED: Stop = Stop::Exit(134);
/// The exit status for a segmentation that holds a callosum already.
const HAS_ONE: i32 = 77;
/// The callosum's first label, and its middle one.
const FIRST_LABEL: i32 = 251;
const MIDDLE: i32 = 253;
/// The smallest intensity of white matter.
const DARKEST: f32 = 40.0;
/// The longest name FreeSurfer builds.
const LONGEST: usize = 1023;

/// `error_exit` with the program's name before the message.
fn failed(p: &mut Process, code: i32, what: &[u8]) -> Stop {
    let text = [PROGRAM.as_bytes(), b": ", what].concat();
    match p.error_exit(code, &text) {
        Err(stop) => stop,
        Ok(()) => Stop::Exit(code & 0xff),
    }
}

/// The callosum on a grid: each voxel's code, 0 for none, and what the codes stand for.
struct Callosum {
    size: [i32; 3],
    codes: Vec<u8>,
    values: Vec<i32>,
    centre: [f64; 3],
}

impl Callosum {
    /// None yet; its voxels are to hold `value`.
    fn new(size: [i32; 3], value: i32) -> Callosum {
        let count = size.map(|n| n.max(0) as usize).iter().product();
        Callosum {
            size,
            codes: vec![0; count],
            values: vec![0, value],
            centre: [0.0; 3],
        }
    }

    fn put(&mut self, voxels: &Bits) {
        for k in voxels.places() {
            self.codes[k] = 1;
        }
    }

    fn place(&self, [x, y, z]: [i32; 3]) -> usize {
        ((z * self.size[1] + y) * self.size[0] + x) as usize
    }

    fn at(&self, v: [i32; 3]) -> i32 {
        self.values[usize::from(self.codes[self.place(v)])]
    }

    fn set(&mut self, v: [i32; 3], code: u8) {
        let k = self.place(v);
        self.codes[k] = code;
    }
}

/// A segmentation with the labels that the program asks for as codes.
struct Labels<'a> {
    seg: &'a mut Mri,
    size: [i32; 3],
    codes: Vec<u8>,
}

/// Labels 2 and 3 (left), 41 and 42 (right); 3 and 42 of a value that is not exactly theirs; the
/// callosum's first label's.
const WHITE: [u8; 2] = [1, 3];
const CORTEX: [u8; 2] = [2, 4];
const ABOUT: [u8; 2] = [5, 6];
const PART: u8 = 11;

/// A label's code; a label is C's `int` of the voxel.
fn code_of(v: f32) -> u8 {
    match v {
        2.0..3.0 => WHITE[0],
        41.0..42.0 => WHITE[1],
        3.0 => CORTEX[0],
        42.0 => CORTEX[1],
        3.0..4.0 => ABOUT[0],
        42.0..43.0 => ABOUT[1],
        251.0..256.0 => PART + (v as i32 - FIRST_LABEL) as u8,
        _ => 0,
    }
}

impl<'a> Labels<'a> {
    fn of(p: &mut Process, seg: &'a mut Mri, threads: usize) -> Result<Labels<'a>, Stop> {
        let mut codes = vec![0; seg.vox_per_vol as usize];
        let values = Reading::of(p, seg, 0)?;
        in_pieces(threads, &mut codes, |start, codes| {
            let mut v = [0f32; crate::voxels::PIECE];
            let v = &mut v[..codes.len()];
            values.read(start, v);
            for (code, v) in codes.iter_mut().zip(v) {
                *code = code_of(*v);
            }
        });
        let g = &seg.geom;
        let size = [g.width, g.height, g.depth];
        Ok(Labels { seg, size, codes })
    }

    /// The voxel's label where it is white matter's or a callosum's, else 0.
    fn at(&self, k: usize) -> i32 {
        match self.codes[k] {
            1 => 2,
            3 => 41,
            c if c >= PART => FIRST_LABEL + i32::from(c - PART),
            _ => 0,
        }
    }

    fn callosum_at(&self, k: usize) -> Option<i32> {
        Some(self.at(k)).filter(|&l| l >= FIRST_LABEL)
    }

    fn set(&mut self, p: &mut Process, k: usize, label: i32) -> Result<(), Stop> {
        let [w, h, _] = self.size.map(|n| n.max(1) as usize);
        let [x, y, z] = [k % w, k / w % h, k / w / h].map(|v| v as i32);
        self.codes[k] = code_of(label as f32);
        p.mri_set_vox_val(self.seg, x, y, z, 0, label as f32, 0)?;
        Ok(())
    }

    /// The voxels of some codes.
    fn set_of(&self, codes: &[u8]) -> Bits {
        Bits::of(self.size, &self.codes, |c| codes.contains(&c))
    }
}

/// The command line.
pub(crate) fn program(p: &mut Process, argv: &[Vec<u8>]) -> Result<i32, Stop> {
    let command: Vec<&[u8]> = argv.iter().map(Vec::as_slice).collect();
    let _ = p.all_info(&command, PROGRAM.as_bytes());
    let (versions, argv) = p.handle_version_option(argv, PROGRAM.as_bytes());
    let args = argv.get(1..).unwrap_or_default();
    if versions > 0 && args.is_empty() {
        return Ok(0);
    }
    p.diag_init();
    let start = Instant::now();
    let (o, names) = options::parse(p, args)?;
    let [subject] = names else {
        p.put_out(HELP);
        p.error_exit(codes::BAD_PARM, b"")?;
        return Ok(252);
    };
    let folder = match (&o.folder, p.env.get("SUBJECTS_DIR").map(<[u8]>::to_vec)) {
        (Some(folder), _) => folder.clone(),
        (None, Some(folder)) => options::copied(p, &folder)?,
        (None, None) => {
            let text = b"SUBJECTS_DIR not defined in environment.\n";
            return Err(failed(p, codes::BAD_PARM, text));
        }
    };
    let mut job = Job {
        threads: thread_count(p.env.get("OMP_NUM_THREADS")),
        reader: Reader::default(),
        folder: [&folder[..], b"/", subject, b"/mri/"].concat(),
        subject: subject.clone(),
        measures: None,
        o,
    };
    job.run(p, start)
}

struct Job {
    o: Options,
    reader: Reader,
    threads: usize,
    /// The folder of the subject's volumes.
    folder: Vec<u8>,
    subject: Vec<u8>,
    /// The file of the parts' volumes, where the diagnostics ask for it.
    measures: Option<std::fs::File>,
}

impl Job {
    /// A file's name in the subject's folder, as long as FreeSurfer's buffers; `line` is where its
    /// program says that it is cut.
    fn name(&self, p: &mut Process, file: &[u8], line: i32) -> Vec<u8> {
        let mut name = [&self.folder[..], file].concat();
        if name.len() > LONGEST {
            p.put_err(format!("main: Truncation on line {line}\n").as_bytes());
            name.truncate(LONGEST);
        }
        name
    }

    fn run(&mut self, p: &mut Process, start: Instant) -> Result<i32, Stop> {
        if p.gdiag & DIAG_WRITE != 0 && p.gdiag & DIAG_VERBOSE != 0 {
            let file = format!("cc_volume_{}.txt", self.o.thickness);
            let name = self.name(p, file.as_bytes(), 221);
            let mut open = std::fs::OpenOptions::new();
            let Ok(file) = open.append(true).create(true).open(path_of(&name)) else {
                let text = [b"could not open cc volume measurement file ", &name[..]].concat();
                p.error_exit(codes::BAD_FILE, &text)?;
                return Ok(251);
            };
            p.put_out(&[b"writing results to ", &name[..], b"\n"].concat());
            self.measures = Some(file);
        }
        let mut wrong = false;
        if self.o.by_labels {
            let labels = self.o.labels.clone();
            let name = self.name(p, &labels, 240);
            p.put_out(&[b"reading aseg from ", &name[..], b"\n"].concat());
            let Some(mut seg) = self.reader.read_named(p, &name)? else {
                let text = [b"could not read aseg volume from ", &name[..]].concat();
                return Err(failed(p, codes::NO_FILE, &text));
            };
            if self.o.one_side {
                let output = self.name(p, &self.o.output.clone(), 252);
                let text = [b"copying aseg WITHOUT callosum to ", &output[..], b"...\n"];
                p.put_out(&text.concat());
                let status = p.mri_write(&mut seg, &output, -1)?;
                return Ok(i32::from(self.not_written(p, status)));
            }
            if self.by_labels(p, &name, &mut seg)? {
                wrong = true;
            }
        } else if white::run(p, self)? {
            wrong = true;
        }
        let minutes = f64::from(start.elapsed().as_millis() as f32) / 60000.0;
        let text = "corpus callosum segmentation took %2.1f minutes\n";
        p.put_out(&doubles(text, &[minutes]));
        let peak = p.vm_peak();
        p.put_out(format!("#VMPC# mri_cc VmPeak  {peak}\nmri_cc done\n").as_bytes());
        Ok(i32::from(wrong))
    }

    /// Whether a file that was not written ends the program with 1 (FS-1204).
    fn not_written(&self, p: &mut Process, status: i32) -> bool {
        if status == 0 {
            return false;
        }
        let fix = p.mode().fix();
        p.note(
            &FS_1204,
            if fix {
                "exit status 1"
            } else {
                "exit status 0"
            },
        );
        fix
    }

    /// §2: the callosum by the segmentation; whether something was not written.
    fn by_labels(&mut self, p: &mut Process, name: &[u8], seg: &mut Mri) -> Result<bool, Stop> {
        let kind = seg.kind;
        let mut labels = Labels::of(p, seg, self.threads)?;
        let middle = PART + (MIDDLE - FIRST_LABEL) as u8;
        if !self.o.force && labels.codes.contains(&middle) {
            p.flush();
            let text = [
                b"volume ",
                name,
                b" already has CC in it.\nRun with -force to reprocess (not recommended)\n",
            ];
            return Err(failed(p, HAS_ONE, &text.concat()));
        }
        let norm = self.name(p, &self.o.intensities.clone(), 275);
        p.put_out(&[b"reading norm from ", &norm[..], b"\n"].concat());
        let Some(norm) = self.reader.read_named(p, &norm)? else {
            let text = [b"could not read aseg volume from ", &norm[..]].concat();
            return Err(failed(p, codes::NO_FILE, &text));
        };
        let found = self.plane(p, &labels)?;
        // §2.3: the transform that makes the volume upright
        let mut own = shift(p, [found.x as f32, found.y0 as f32, found.z0 as f32])?;
        let centre = shift(p, [-128.0; 3])?;
        let turned = plane::about_z(p, found.about_z)?;
        let turned = plane::product(p, &turned, &centre)?;
        let y = plane::about_y(p, found.about_y)?;
        let turned = plane::product(p, &y, &turned)?;
        own = plane::product(p, &own, &turned)?;
        let Some(mut upright) = crate::transform::inverse(p, Some(&own))? else {
            return Err(CRASHED);
        };
        let angles = [found.x, degrees(found.about_y), degrees(found.about_z)];
        p.put_out(&doubles(
            "final transformation (x=%2.1f, yr=%2.3f, zr=%2.3f):\n",
            &angles,
        ));
        p.matrix_print(Some(false), Some(&upright), 5);
        let sides = self.white(p, &labels, &norm)?;
        let sides = sides.moved(p, &upright, self.threads)?;
        let at = [found.y0, found.z0];
        let with = (self.o.fornix, self.threads);
        let made = upright::callosum(p, &sides, at, self.o.thickness, with)?;
        drop(sides);
        let mut wrong = false;
        if let Some(name) = self.o.transform.clone() {
            wrong |= self.write_transform(p, &mut upright, &norm, made.column, &name)?;
        }
        drop(norm);
        let Some(back) = crate::transform::inverse(p, Some(&upright))? else {
            return Err(CRASHED);
        };
        let mut callosum = made.callosum;
        let slab = (self.o.divisions, self.o.thickness);
        let counts = callosum.divide(p, slab, kind)?;
        let fornix = made.fornix.map(|set| {
            let mut whole = Callosum::new(set.size, 1);
            whole.put(&set);
            whole.codes
        });
        let with = (&back, self.o.divisions, self.threads);
        let fornix = divide::label(p, &mut labels, callosum, fornix, with)?;
        drop(labels);
        let output = self.name(p, &self.o.output.clone(), 673);
        p.put_out(&[b"writing aseg with callosum to ", &output[..], b"...\n"].concat());
        let status = p.mri_write(seg, &output, -1)?;
        wrong |= self.not_written(p, status);
        self.measure(p, &counts)?;
        if let Some(fornix) = fornix {
            let name = self.name(p, b"fornix.mgz", 711);
            p.put_out(&[b"writing fornix to to ", &name[..], b"...\n"].concat());
            let mut volume = crate::voxels::like(p, seg, kind, 1)?;
            for (k, _) in fornix.bytes.iter().enumerate().filter(|(_, v)| **v != 0) {
                let [w, h, _] = fornix.size.map(|n| n.max(1) as usize);
                let [x, y, z] = [k % w, k / w % h, k / w / h].map(|v| v as i32);
                p.mri_set_vox_val(&mut volume, x, y, z, 0, 250.0, 0)?;
            }
            p.mri_write(&mut volume, &name, -1)?;
        }
        Ok(wrong)
    }

    /// §4.3: the parts' volumes in their file.
    fn measure(&mut self, p: &mut Process, counts: &[f32]) -> Result<(), Stop> {
        let Some(file) = &mut self.measures else {
            return Ok(());
        };
        if counts.len() < 5 {
            p.note(&FS_1214, "0 for the parts there are none of");
        }
        let mut line = [&self.subject[..], b" "].concat();
        for k in (0..5).rev() {
            let n = p.nint(f64::from(counts.get(k).copied().unwrap_or(0.0)));
            line.extend(format!("{n} ").bytes());
        }
        line.push(b'\n');
        let _ = file.write_all(&line);
        p.put_out(&line);
        Ok(())
    }

    /// §2.2: the plane between the hemispheres.
    fn plane(&self, p: &mut Process, labels: &Labels<'_>) -> Result<Plane, Stop> {
        let size = labels.size;
        let sides = [0, 1].map(|s| labels.set_of(&[WHITE[s], CORTEX[s], ABOUT[s]]));
        let columns = |s: usize| upright::box_of(&sides[s]).map(|b| b[0]);
        let first = columns(0).map_or(size[0], |c| c[0]);
        let last = columns(1).map_or(0, |c| c[1]);
        let [first, last] = [first.min(last) - 1, first.max(last) + 1];
        let step = self.o.skip.wrapping_add(1);
        if self.o.skip < 0 {
            let region = larmorx_fs_core::mri::Region {
                x: first - 1,
                y: 0,
                z: 0,
                dx: last - first + 2,
                dy: size[1],
                dz: size[2],
            };
            let skip = self.o.skip;
            p.vlst_create_in_region(labels.seg, 2.0, 3.0, None, skip, 0, &region)?;
        }
        let mut halves = Halves::new([first, last]);
        let mut totals = [0i64; 2];
        let mut counts = [0, 1].map(|_| vec![0u16; halves.columns()]);
        let frames = labels.seg.nframes.max(1);
        for z in (0..size[2]).step_by(step as usize) {
            for y in (0..size[1]).step_by(step as usize) {
                let mut any = false;
                for k in (0..halves.columns()).step_by(step as usize) {
                    let x = first - 1 + k as i32;
                    for f in 0..frames {
                        let v = if f == 0 && (0..size[0]).contains(&x) {
                            let at = ((z * size[1] + y) * size[0] + x) as usize;
                            match labels.codes[at] {
                                1 | 2 => 2.0,
                                3 | 4 => 41.0,
                                _ => 0.0,
                            }
                        } else {
                            p.mri_get_vox_val(labels.seg, x, y, z, f, 0)?
                        };
                        let sides = [(2.0..=3.0).contains(&v), (41.0..=42.0).contains(&v)];
                        for (side, is) in sides.into_iter().enumerate() {
                            counts[side][k] += u16::from(is);
                            totals[side] += i64::from(is);
                            any |= is;
                        }
                    }
                }
                if any {
                    halves.push(y, z, &counts[0], &counts[1]);
                    counts.iter_mut().for_each(|c| c.fill(0));
                }
            }
        }
        let [left, right] = totals;
        let text =
            format!("{left} voxels in left wm, {right} in right wm, xrange [{first}, {last}]\n");
        p.put_out(text.as_bytes());
        let mut middle = labels.set_of(&[CORTEX[0], ABOUT[0]]).near(2);
        middle.meet(&labels.set_of(&[CORTEX[1], ABOUT[1]]).near(2));
        let mean = plane::midline(p, &middle)?;
        plane::search(p, &halves, mean, self.o.half_width)
    }

    /// The white matter that is bright enough.
    fn white(&self, p: &mut Process, labels: &Labels<'_>, norm: &Mri) -> Result<Sides, Stop> {
        let size = labels.size;
        let mut bytes = vec![0u8; labels.codes.len()];
        let side = |code: u8| match code {
            1 => LEFT,
            3 => RIGHT,
            _ => 0,
        };
        if [norm.geom.width, norm.geom.height, norm.geom.depth] == size {
            let values = Reading::of(p, norm, 0)?;
            in_pieces(self.threads, &mut bytes, |start, bytes| {
                let mut v = [0f32; crate::voxels::PIECE];
                let v = &mut v[..bytes.len()];
                values.read(start, v);
                let codes = &labels.codes[start..];
                for ((to, v), &code) in bytes.iter_mut().zip(v).zip(codes) {
                    *to = if *v < DARKEST { 0 } else { side(code) };
                }
            });
            return Ok(Sides { size, bytes });
        }
        let [w, h, _] = size.map(|n| n.max(1) as usize);
        for (k, to) in bytes.iter_mut().enumerate() {
            let is = side(labels.codes[k]);
            if is != 0 {
                let [x, y, z] = [k % w, k / w % h, k / w / h].map(|v| v as i32);
                if p.mri_get_vox_val(norm, x, y, z, 0, 0)? >= DARKEST {
                    *to = is;
                }
            }
        }
        Ok(Sides { size, bytes })
    }

    /// §2.7: the transform, its callosum's column moved to the middle.
    fn write_transform(
        &mut self,
        p: &mut Process,
        upright: &mut Matrix,
        norm: &Mri,
        column: i32,
        name: &[u8],
    ) -> Result<bool, Stop> {
        let mut lta = p.lta_alloc(1, Some(norm))?;
        lta.kind = lta_type::LINEAR_VOX_TO_VOX;
        let mut own = norm.geom.clone();
        own.valid = 1;
        let mut moved = upright.clone();
        moved.set(1, 4, moved.at(1, 4) + (128 - column) as f32);
        let x = &mut lta.xforms[0];
        x.m_l = Some(moved);
        x.src = own.clone();
        x.dst = own;
        let status = p.lta_write_ex(&lta, name)?;
        Ok(self.not_written(p, status))
    }
}

/// The identity with a translation.
fn shift(p: &mut Process, by: [f32; 3]) -> Result<Matrix, Stop> {
    let larmorx_fs_core::maths::Returned::New(mut m) = p.matrix_identity(4, None)? else {
        return Err(CRASHED);
    };
    for (r, v) in by.into_iter().enumerate() {
        m.set(r as i32 + 1, 4, v);
    }
    Ok(m)
}

/// The midline's voxels as a volume of bytes from the first voxel to their last.
fn as_volume(p: &mut Process, set: &Bits) -> Result<Mri, Stop> {
    let size = upright::box_of(set).map_or([1; 3], |b| b.map(|[_, last]| last + 1));
    let mut volume = p.mri_alloc(size[0], size[1], size[2], types::UCHAR, 1, true)?;
    let to = volume.voxels.as_deref_mut().unwrap_or_default();
    let [w, h, _] = size.map(|n| n as usize);
    let [sw, sh, _] = set.size.map(|n| n.max(1) as usize);
    for k in set.places() {
        let [x, y, z] = [k % sw, k / sw % sh, k / sw / sh];
        to[(z * h + y) * w + x] = 1;
    }
    Ok(volume)
}
