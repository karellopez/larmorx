// SPDX-License-Identifier: Apache-2.0
//! The input volume and the steps on its voxels (`specs/mri_convert.md` §4.1, §4.3).

use larmorx_core::defects::FS_1043;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::morphs::GcaMorph;
use larmorx_fs_core::io::{ZnzFile, ftype};
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::maths::matrix::{MATRIX_REAL, Matrix};
use larmorx_fs_core::mri::Mri;
use larmorx_fs_core::mri::ctab::ColorTable;
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add64, div32, div64, mul32, mul64, narrow, widen};
use larmorx_fs_core::temp::{TEMP_VARIABLES, directory_is_writable};
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};

use super::options::Options;
use super::outlines;
use super::{Formats, PROGRAM, SQRT_LOG_256, failed, no_volume, say, say_all, tables};
use crate::formats::AnyFormat;
use crate::text::{doubles, floats};
use crate::transform::apart;
use crate::voxels::{self, Reading};

pub(super) struct Read {
    pub volume: Mri,
    /// `--in_like`'s header.
    pub like: Option<Mri>,
    /// A volume of labels: sampled at the nearest voxel, its values never scaled.
    pub labels: bool,
    /// Read from outlines.
    pub outlines: bool,
}

/// What the output takes from the input as it was read.
pub(super) struct Kept {
    pub colours: Option<ColorTable>,
    /// Its RAS-to-voxel matrix, for `--store_orig_ras2vox`.
    pub original: Option<Matrix>,
}

/// The input; none for a morph, which is written at once.
pub(super) fn read(p: &mut Process, o: &Options, f: &Formats) -> Result<Option<Read>, Stop> {
    let mut like = None;
    if let Some(name) = &o.in_like {
        say_all(p, &[b"reading info from ", name, b"..."]);
        like = Some(p.read_info(name)?.ok_or(Stop::Exit(1))?);
    }
    let name = &f.input_name;
    let mut kind = f.input.unwrap_or(ftype::UNKNOWN);
    if !o.in_table && f.input.is_none() {
        kind = p.mri_identify(name);
        if kind == ftype::UNKNOWN {
            let readable = std::fs::File::open(larmorx_fs_core::files::path_of(name)).is_ok();
            if readable {
                say_all(p, &[b"ERROR: cannot determine file type for ", name, b" "]);
            } else {
                say_all(p, &[b"ERROR: file ", name, b" does not exist"]);
            }
            return Err(Stop::Exit(1));
        }
    }
    if o.roi && kind != ftype::GENESIS {
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, b"rois must be in GE format");
        return Err(Stop::Exit(1));
    }
    if o.zero_ge && !matches!(kind, ftype::DICOM | ftype::SIEMENS_DICOM) {
        let what = b"Not a GE dicom volume: -zgez = --zero_ge_z_offset option ignored.\n";
        p.put_err(what);
    }
    say_all(p, &[b"reading from ", name, b"..."]);
    if !o.in_table && kind == ftype::MORPH {
        return morph(p, o).map(|()| None);
    }
    let volume = if o.in_table {
        say_all(p, &[b"Loading in stat table ", &o.input]);
        match tables::read(p, &o.input)? {
            Some(m) => Some(m),
            None => {
                let end = b" as a stat table";
                say_all(p, &[b"ERROR: loading y ", &o.input, end]);
                return Err(Stop::Exit(1));
            }
        }
    } else if kind == ftype::OTL {
        return outlines(p, o, like).map(Some);
    } else if o.roi {
        let slices = match (&like, o.from.counts[2]) {
            (Some(like), _) => like.geom.depth,
            (None, Some(n)) => n,
            (None, None) => {
                let what =
                    b"roi read: must specify a volumedepth with either in_like or in_k_count";
                p.errno = 0;
                p.error_printf(codes::BAD_PARM, what);
                return Err(Stop::Exit(1));
            }
        };
        let volume = crate::formats::ge_roi::read(p, &o.input, slices)?;
        return Ok(Some(Read {
            volume: volume.ok_or(Stop::Exit(1))?,
            like,
            labels: true,
            outlines: false,
        }));
    } else {
        whole(p, o, f)?
    };
    let volume = volume.ok_or(Stop::Exit(1))?;
    Ok(Some(Read {
        volume,
        like,
        labels: false,
        outlines: false,
    }))
}

/// The volume, or its header alone where nothing asks for voxels.
fn whole(p: &mut Process, o: &Options, f: &Formats) -> Result<Option<Mri>, Stop> {
    let kind = f.input.unwrap_or(ftype::UNKNOWN);
    let r = &o.reports;
    p.errno = 0;
    if o.read_only && (r.in_info || r.in_matrix) && !r.in_stats {
        return p.read_volume(&o.input, kind, false);
    }
    let mut reader = crate::input::Reader::default();
    reader.crop_gdf = o.crop_gdf;
    // (the frames that the name gives go before)
    let named = !o.keep_pound && o.input.contains(&b'#');
    let Some(frame) = o.nth_frame.filter(|f| *f >= 0 && !named) else {
        return reader.read(p, &o.input, kind);
    };
    // (the library takes a frame from the name)
    let asked = [&o.input[..], b"#", frame.to_string().as_bytes()].concat();
    let mut m = reader.read(p, &asked, kind)?;
    if let Some(m) = &mut m {
        m.geom.fname.clone_from(&o.input);
    }
    Ok(m)
}

/// A series of outlines (§4.1, step 6).
fn outlines(p: &mut Process, o: &Options, like: Option<Mri>) -> Result<Read, Stop> {
    let wrong = |p: &mut Process, what: &[u8]| {
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, what);
        Err(Stop::Exit(1))
    };
    let slices = match (&like, o.from.counts[2]) {
        (Some(like), _) => like.geom.depth,
        (None, Some(n)) => n,
        (None, None) => {
            let what =
                b"parcellation read: must specifya volume depth with either in_like or in_k_count";
            return wrong(p, what);
        }
    };
    let Some(colours) = &o.colour_file else {
        return wrong(p, b"parcellation read: must specify acolor file name");
    };
    if !o.fill_outlines {
        say(p, "notice: unfilled parcellations currently unimplemented");
        say(p, "notice: filling outlines");
    }
    let r = &o.reports;
    let of_like = |n: fn(&Mri) -> i32| like.as_ref().map_or(0, n);
    let asked = outlines::Asked {
        name: &o.input,
        width: of_like(|m| m.geom.width),
        height: of_like(|m| m.geom.height),
        slices,
        colours,
        voxels: !(o.read_only && (r.in_info || r.in_matrix) && !r.in_stats),
        translate: !o.no_translation,
        zero: o.zero_outlines,
    };
    let mut volume = outlines::read(p, &asked)?.ok_or(Stop::Exit(1))?;
    if let Some(n) = o.smooth_outlines {
        say(p, "smoothing parcellation...");
        volume = p
            .mri_smooth_parcellation(&volume, n)?
            .ok_or(Stop::Exit(1))?;
    }
    Ok(Read {
        volume,
        like,
        labels: true,
        outlines: true,
    })
}

/// A morph: read, halved with `--downsample2`, written.
fn morph(p: &mut Process, o: &Options) -> Result<(), Stop> {
    let Some(mut g) = p.gcam_read(&o.input)? else {
        let text = [
            PROGRAM.as_bytes(),
            b": could not read input morph from ",
            &o.input,
        ]
        .concat();
        p.error_exit(codes::NO_FILE, &text)?;
        return Err(Stop::Exit(1));
    };
    if o.halve_morph {
        g = halved(p, &o.input)?;
    }
    p.gcam_write(&mut g, &o.output, 0)?;
    Ok(())
}

/// A morph of every second node of a file's on each axis, twice as far apart: the file cut to those nodes and read again.
fn halved(p: &mut Process, name: &[u8]) -> Result<GcaMorph, Stop> {
    /// The version, the grid and the spacing; the elasticity.
    const HEAD: usize = 24;
    /// A node: its places in the atlas and in the image, and its own coordinates.
    const NODE: usize = 36;
    const LABELS: i32 = 12;
    const NAME: usize = 512;
    const UNKNOWN: &[u8] = b"unknown";
    const GEOMETRY: (i32, usize) = (10, 2 * (4 * 4 + 15 * 4 + NAME));
    const KIND: (i32, usize) = (11, 4);
    const AFFINE: i32 = 31;
    let refuse = |p: &mut Process| {
        let text = [b": could not halve the morph ", name].concat();
        failed(p, &[PROGRAM.as_bytes(), &text])
    };
    let mut content = Vec::new();
    let packed = name.windows(4).any(|w| w == b".m3z");
    let mut file = ZnzFile::open(name, b"rb", packed).map_err(|_| refuse(p))?;
    let mut piece = vec![0; 1 << 20];
    loop {
        let (n, _) = file.read(&mut piece, 1, 1 << 20);
        let n = usize::try_from(n).unwrap_or(0);
        content.extend_from_slice(&piece[..n]);
        if n < piece.len() {
            break;
        }
    }
    let number = |b: &[u8], at: usize| {
        let b = b.get(at..at + 4)?;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    let cut = || -> Option<Vec<u8>> {
        let mut size = [0usize; 3];
        for (k, n) in size.iter_mut().enumerate() {
            *n = usize::try_from(number(&content, 4 + 4 * k)?).ok()?;
        }
        let half = size.map(|n| n / 2);
        let mut out = content.get(..4)?.to_vec();
        half.iter()
            .for_each(|&n| out.extend((n as i32).to_be_bytes()));
        out.extend(number(&content, 16)?.wrapping_mul(2).to_be_bytes());
        // (the elasticity as a new morph has it)
        out.extend_from_slice(&[0; HEAD - 20]);
        // (x outermost)
        let places = || {
            let [w, h, d] = half;
            let all = (0..w * h * d).map(move |i| [i / (h * d), i / d % h, i % d]);
            all.map(|[x, y, z]| ((2 * x * size[1] + 2 * y) * size[2]) + 2 * z)
        };
        for i in places() {
            out.extend_from_slice(content.get(HEAD + i * NODE..HEAD + (i + 1) * NODE)?);
        }
        let nodes = size.iter().product::<usize>();
        let mut at = HEAD + nodes * NODE;
        while let Some(tag) = number(&content, at) {
            let from = at + 4;
            let bytes = match tag {
                LABELS => {
                    out.extend(tag.to_be_bytes());
                    for i in places() {
                        out.extend_from_slice(content.get(from + 4 * i..from + 4 * i + 4)?);
                    }
                    at = from + 4 * nodes;
                    continue;
                }
                t if t == GEOMETRY.0 => GEOMETRY.1,
                t if t == KIND.0 => KIND.1,
                AFFINE => 8 + number(&content, from + 4)? as usize,
                _ => break,
            };
            out.extend_from_slice(content.get(at..from + bytes)?);
            if tag == GEOMETRY.0 {
                // (a volume's name is written over a new geometry's, up to its end)
                let first = out.len() - bytes / 2 - NAME;
                for name in [first, first + bytes / 2] {
                    let name = &mut out[name..][..NAME];
                    let end = name.iter().position(|&c| c == 0)?;
                    let mut own = [0; NAME];
                    own[..UNKNOWN.len()].copy_from_slice(UNKNOWN);
                    own[..=end].copy_from_slice(&name[..=end]);
                    name.copy_from_slice(&own);
                }
            }
            at = from + bytes;
        }
        Some(out)
    };
    let cut = cut().ok_or_else(|| refuse(p))?;
    let stem = format!(
        "larmorx-{}-{:p}.m3d",
        std::process::id(),
        &raw const content
    );
    // (the run's own folder for such files, as its variables name it)
    let own = TEMP_VARIABLES.iter().find_map(|v| {
        let folder = p.env.non_empty(v)?;
        directory_is_writable(folder).then(|| path_of(folder))
    });
    let path = own.unwrap_or_else(std::env::temp_dir).join(stem);
    std::fs::write(&path, cut).map_err(|_| refuse(p))?;
    let asked = path.as_os_str().as_encoded_bytes().to_vec();
    // (its messages were those of the whole morph)
    let (read, ..) = apart(p, |p| p.gcam_read(&asked));
    let _ = std::fs::remove_file(&path);
    read?.ok_or_else(|| refuse(p))
}

/// A step's new volume in the place of the old one.
pub(super) fn made(p: &mut Process, m: &mut Mri, v: VolOut, step: &str) -> Result<(), Stop> {
    match v {
        VolOut::New(new) => *m = new,
        VolOut::Src | VolOut::Given => {}
        _ => return Err(no_volume(p, step)),
    }
    Ok(())
}

/// The axes of a volume that lie left to right, with their letters.
fn left_right(p: &mut Process, m: &Mri) -> (Vec<(usize, u8)>, [u8; 3]) {
    let mut o = [0u8; 4];
    p.dircos_to_orientation_string(&m.geom, &mut o);
    let letters = [o[0], o[1], o[2]];
    let of = letters.iter().copied().enumerate();
    (
        of.filter(|(_, c)| matches!(c, b'L' | b'R')).collect(),
        letters,
    )
}

const AXES: [&str; 3] = ["columns", "rows", "slices"];

/// The input's voxels taken from other places: into `out`, of the same extent.
fn from_places(
    p: &mut Process,
    m: &Mri,
    out: &mut Mri,
    threads: usize,
    place: impl Fn([usize; 3]) -> Place + Sync,
) -> Result<(), Stop> {
    let [w, h] = [m.geom.width, m.geom.height].map(|n| n.max(1) as usize);
    for f in 0..m.nframes {
        let from = Reading::of(p, m, f)?;
        voxels::change(p, out, f, threads, |k, values| {
            for (i, v) in values.iter_mut().enumerate() {
                let i = k + i;
                match place([i % w, i / w % h, i / w / h]) {
                    Place::Same => {}
                    Place::Zero => *v = 0.0,
                    Place::At([x, y, z]) => *v = from.at((z * h + y) * w + x),
                }
            }
        })?;
    }
    Ok(())
}

enum Place {
    Same,
    Zero,
    At([usize; 3]),
}

/// The steps of §4.3.
pub(super) fn change(
    p: &mut Process,
    o: &Options,
    outlines: bool,
    like: Option<Mri>,
    m: &mut Mri,
    threads: usize,
    command: &[u8],
) -> Result<Kept, Stop> {
    let mut kept = Kept {
        colours: m.ct.as_ref().and_then(|t| p.ctab_deep_copy(Some(t))),
        original: None,
    };
    if let Some(t) = o.upper_threshold {
        upper_threshold(p, m, t, threads)?;
    }
    if o.outside > 0 {
        m.outside_val = f64::from(o.outside);
    }
    if let Some(n) = o.upsample {
        say(p, &format!("UpsampleFactor = {n}"));
        upsample(p, m, n)?;
        super::grid::print(p, m);
    }
    if let Some([a, b]) = o.crop_slices {
        say(p, &format!("Cropping slices from {a} to {b}"));
        crop_slices(p, m, a, b)?;
    }
    sides(p, o, m, threads)?;
    if o.flip_columns {
        say(p, "WARNING: flipping cols without changing geometry");
        let kind = m.kind;
        say(p, &format!("type {kind} {kind}"));
        let mut out = copy(p, m)?;
        let last = m.geom.width.max(1) as usize - 1;
        from_places(p, m, &mut out, threads, |[x, y, z]| {
            Place::At([last - x, y, z])
        })?;
        say(p, &format!("type {kind} {kind}"));
        *m = out;
    }
    if o.reverse_slices {
        say(p, "Reversing slices, updating vox2ras");
        match p.mri_reverse_slices(m, Dst::New)? {
            VolOut::New(new) => *m = new,
            _ => return Err(Stop::Exit(1)),
        }
    }
    if let Some(alpha) = o.slice_bias {
        let line = "Applying Half-Cosine Slice Bias, Alpha = %g\n";
        p.put_out(&floats(line, &[alpha]));
        p.mri_half_cos_bias(m, widen(alpha), Dst::Src)?;
    }
    let flat = m.geom.depth == 1;
    for _ in 0..o.reductions {
        super::reduce::reduce(p, m, flat, threads)?;
    }
    smooth(p, o, m, threads)?;
    // (a number that is none is one to scale to)
    let as_it_is = (widen(o.rescale) - 1.0).abs() <= 1e-10;
    if !as_it_is {
        rescale(p, widen(o.rescale), m, threads)?;
    }
    if o.store_original {
        say(p, "copying original vox2ras");
        kept.original = p.extract_r_to_i(&m.geom)?;
    }
    p.mri_add_command_line(m, command);
    if o.scale != 1.0 {
        p.put_out(&floats("scaling input volume by %2.3f\n", &[o.scale]));
        times(p, m, o.scale, threads)?;
    }
    let angle = div64(mul64(m.flip_angle, 180.0), std::f64::consts::PI);
    let line = "TR=%2.2f, TE=%2.2f, TI=%2.2f, flip angle=%2.2f\n";
    let values = [widen(m.tr), widen(m.te), widen(m.ti), angle];
    p.put_out(&doubles(line, &values));
    if !outlines {
        let ignored = " flag ignored on a non-parcellation read";
        if o.fill_outlines {
            say(p, &format!("fill_parcellation{ignored}"));
        }
        if o.smooth_outlines.is_some() {
            say(p, &format!("smooth_parcellation{ignored}"));
        }
    }
    if let (Some(like), Some(name)) = (like, &o.in_like) {
        take_header(p, o, name, &like, m)?;
    }
    orientation(p, o, m);
    Ok(kept)
}

/// `MRIupsampleN`: each voxel `n` times along every axis.
fn upsample(p: &mut Process, m: &mut Mri, n: i32) -> Result<(), Stop> {
    let g = &m.geom;
    let known = (1..=64).contains(&n) && [g.width, g.height, g.depth].iter().all(|&e| e < 1 << 20);
    let bytes = m.voxels.as_deref().unwrap_or_default();
    if !known || bytes.len() as u64 != m.bytes_total || bytes.is_empty() {
        let v = p.mri_upsample_n(m, Dst::New, n)?;
        return made(p, m, v, "--upsample");
    }
    let extent = [g.width, g.height, g.depth].map(|e| e * n);
    let [w, h, d] = extent;
    let mut out = p.mri_alloc_sequence(w, h, d, m.kind, m.nframes)?;
    p.mri_copy_header(m, Some(&mut out))?;
    let by = n as f32;
    let to = &mut out.geom;
    (to.xsize, to.ysize, to.zsize) = (div32(g.xsize, by), div32(g.ysize, by), div32(g.zsize, by));
    out.imnr0 = m.imnr0;
    out.imnr1 = m.imnr0.wrapping_add(d).wrapping_sub(1);
    let first = narrow(add64(-0.5, div64(1.0, 2.0 * f64::from(n))));
    let mut place = Matrix::zeros(4, 1, MATRIX_REAL);
    (1..=4).for_each(|r| place.set(r, 1, if r == 4 { 1.0 } else { first }));
    let to_ras = p.extract_i_to_r(g)?;
    if let Returned::New(at) = p.matrix_multiply(Some(&to_ras), Some(&place), None)? {
        let [r, a, s] = [1, 2, 3].map(|k| widen(at.at(k, 1)));
        p.p0_to_cras(&mut out.geom, r, a, s)?;
    }
    p.reinit_cache(&mut out.geom)?;
    let size = m.bytes_per_vox as usize;
    let row = m.geom.width as usize * size;
    let n = n as usize;
    // a row of the source, then the same row, then the same slice
    let slice = row * m.geom.height as usize;
    let long = row * n;
    let voxels = out.voxels.as_deref_mut().unwrap_or_default();
    for (block, from) in voxels
        .chunks_mut(slice * n * n * n)
        .zip(bytes.chunks(slice))
    {
        let (first, others) = block.split_at_mut(slice * n * n);
        for (rows, from) in first.chunks_mut(long * n).zip(from.chunks(row)) {
            let (one, more) = rows.split_at_mut(long);
            for (to, v) in one.chunks_mut(size * n).zip(from.chunks(size)) {
                to.chunks_mut(size).for_each(|to| to.copy_from_slice(v));
            }
            more.chunks_mut(long).for_each(|to| to.copy_from_slice(one));
        }
        others
            .chunks_mut(slice * n * n)
            .for_each(|to| to.copy_from_slice(first));
    }
    *m = out;
    Ok(())
}

/// `MRIupperthresholdAllFrames`: a voxel above `t` in any frame 0 in all of them.
fn upper_threshold(p: &mut Process, m: &mut Mri, t: f32, threads: usize) -> Result<(), Stop> {
    let mut above = vec![false; m.vox_per_vol as usize];
    for f in 0..m.nframes {
        let from = Reading::of(p, m, f)?;
        voxels::in_pieces(threads, &mut above, |k, piece| {
            let mut values = [0f32; voxels::PIECE];
            let values = &mut values[..piece.len()];
            from.read(k, values);
            let of = piece.iter_mut().zip(values);
            of.for_each(|(above, v)| *above |= *v > t);
        });
    }
    for f in 0..m.nframes {
        voxels::change(p, m, f, threads, |k, values| {
            let of = values.iter_mut().zip(&above[k..]);
            of.filter(|(_, above)| **above).for_each(|(v, _)| *v = 0.0);
        })?;
    }
    Ok(())
}

/// `MRIcopy`.
pub(super) fn copy(p: &mut Process, m: &Mri) -> Result<Mri, Stop> {
    match p.mri_copy(m, None)? {
        Returned::New(new) => Ok(new),
        _ => Err(no_volume(p, "a copy")),
    }
}

/// The volume times a number, by `MRIscalarMul`.
pub(super) fn times(p: &mut Process, m: &mut Mri, by: f32, threads: usize) -> Result<(), Stop> {
    for f in 0..m.nframes {
        voxels::change(p, m, f, threads, |_, values| {
            values.iter_mut().for_each(|v| *v = mul32(*v, by));
        })?;
    }
    Ok(())
}

/// `--slice-crop`: the slices `a` to `b`.
fn crop_slices(p: &mut Process, m: &mut Mri, a: i32, b: i32) -> Result<(), Stop> {
    let (w, h) = (m.geom.width, m.geom.height);
    match p.mri_crop(m, 0, 0, a, w - 1, h - 1, b)? {
        Some(new) => *m = new,
        None => return Err(Stop::Exit(1)),
    }
    Ok(())
}

/// What is done with the left and the right.
fn sides(p: &mut Process, o: &Options, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let wrong_geometry = |p: &mut Process, first: &str, second: &str| {
        say(
            p,
            &format!("WARNING: applying left-right reversal to the input {first}"),
        );
        say(p, &format!("without {second}. This will likely make "));
        say(
            p,
            "the volume geometry WRONG, so make sure you know what you  ",
        );
        say(p, "are doing.");
    };
    if o.reverse {
        wrong_geometry(p, "geometry", "reversing the pixel data");
        reverse_geometry(p, m)?;
    }
    if o.swap_labels {
        say(p, "Performing left-right swap of labels");
        let swapped = match &o.swap_table {
            Some([Some(left), Some(right)]) => p.mri_lrswap_seg(m, left, right)?,
            Some(_) => None,
            None => Some(p.mri_lrswap_aseg(m)?),
        };
        *m = swapped.ok_or_else(|| no_volume(p, "--left-right-swap-label"))?;
    }
    if o.reverse_voxels {
        wrong_geometry(p, "pixels", "changing geometry");
        let mut out = copy(p, m)?;
        for (axis, _) in left_right(p, m).0 {
            say(p, &format!("  Reversing pixels for the {}", AXES[axis]));
            let last = m.geom.extent(axis).max(1) as usize - 1;
            from_places(p, m, &mut out, threads, |mut at| {
                at[axis] = last - at[axis];
                Place::At(at)
            })?;
        }
        *m = out;
    }
    if let Some(side) = o.half {
        let name = if side == b'l' { "lh" } else { "rh" };
        say(
            p,
            &format!("WARNING: Mirroring {name} half into the other half,"),
        );
        say(p, "or masking one half of the image is only meaningful if");
        say(p, "the image is upright and centerd, see make_upright.");
        let (axes, letters) = left_right(p, m);
        say_all(p, &[b"  Orientation string: ", &letters]);
        let mut out = copy(p, m)?;
        for (axis, letter) in axes {
            say(
                p,
                &format!("  Mirror or keep pixels for the {}", AXES[axis]),
            );
            let n = m.geom.extent(axis).max(1) as usize;
            // the half that is written: the last places of the axis, or its first ones
            let last = letter != side.to_ascii_uppercase();
            from_places(p, m, &mut out, threads, |mut at| {
                let from = n - 1 - at[axis];
                let i = if last { from } else { at[axis] };
                if i >= n / 2 {
                    return Place::Same;
                }
                at[axis] = from;
                if o.mirror { Place::At(at) } else { Place::Zero }
            })?;
        }
        *m = out;
    }
    Ok(())
}

/// `--left-right-reverse`: the direction of the axes that lie left to right turned.
fn reverse_geometry(p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
    p.put_out(&floats("  CRAS Before: %g %g %g\n", &m.geom.c));
    let mut centre = None;
    for (axis, _) in left_right(p, m).0 {
        say(p, &format!("  Reversing geometry for the {}", AXES[axis]));
        let to_ras = p.vox2ras_scanner(&m.geom, 0, false)?;
        let g = &m.geom;
        let mut middle = [g.width, g.height, g.depth].map(|n| f64::from(n) / 2.0);
        middle[axis] -= 1.0;
        let mut place = Matrix::zeros(4, 1, MATRIX_REAL);
        for (r, v) in (1..).zip(middle.map(narrow).into_iter().chain([1.0])) {
            place.set(r, 1, v);
        }
        if let Returned::New(at) = p.matrix_multiply(Some(&to_ras), Some(&place), None)? {
            centre = Some([1, 2, 3].map(|r| at.at(r, 1)));
        }
        let g = &mut m.geom;
        let cosines = [&mut g.x, &mut g.y, &mut g.z];
        cosines[axis].iter_mut().for_each(|v| *v = -*v);
    }
    let Some(centre) = centre else {
        p.note(&FS_1043, "an error");
        let text = format!(
            "{PROGRAM}: --left-right-reverse: no axis of the input points left or right (FreeSurfer crashes here)"
        );
        return Err(failed(p, &[text.as_bytes()]));
    };
    m.geom.c = centre;
    p.put_out(&floats("  CRAS After %g %g %g\n", &centre));
    Ok(())
}

/// `--antialias` for a coarser output, or `--fwhm`.
fn smooth(p: &mut Process, o: &Options, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let deviations = if let (true, Some(out)) = (o.antialias, o.voxel_size) {
        say(p, "Applying Gaussian Filter ...");
        let of = [m.geom.xsize, m.geom.ysize, m.geom.zsize];
        let mut deviations = [0f64; 3];
        for (k, (out, of)) in out.into_iter().zip(of).enumerate() {
            if out > of {
                let log5 = f32::from_bits(0x3fce_0210);
                let sigma = narrow(div64(widen(mul32(out, log5)), std::f64::consts::PI));
                let fwhm = narrow(mul64(SQRT_LOG_256, widen(sigma)));
                let std = narrow(div64(widen(fwhm), SQRT_LOG_256));
                deviations[k] = widen(std);
                let line = format!(
                    "dimension #{}: insize = %f, outsize = %f, sigma = %g, fwhm = %g, gstd = %g\n",
                    k + 1
                );
                p.put_out(&floats(&line, &[of, out, sigma, fwhm, std]));
            }
        }
        deviations
    } else if o.fwhm > 0.0 {
        let line = "Smoothing input at fwhm = %g, gstd = %g\n";
        p.put_out(&floats(line, &[o.fwhm, o.deviation]));
        [widen(o.deviation); 3]
    } else {
        return Ok(());
    };
    super::gauss::smooth(p, m, deviations, threads)
}

/// `--rescale`: the mean of every voxel made `mean`.
fn rescale(p: &mut Process, mean: f64, m: &mut Mri, threads: usize) -> Result<(), Stop> {
    let g = &m.geom;
    let (w, h, d) = (g.width as usize, g.height as usize, g.depth as usize);
    let mut frames = Vec::new();
    for f in 0..m.nframes {
        frames.push(voxels::frame(p, m, f, threads)?);
    }
    let mut sum = 0f64;
    for x in 0..w {
        for y in 0..h {
            for z in 0..d {
                for f in &frames {
                    sum = add64(sum, widen(f[(z * h + y) * w + x]));
                }
            }
        }
    }
    let g = &m.geom;
    let count = g.width.wrapping_mul(g.height);
    let count = count.wrapping_mul(g.depth).wrapping_mul(m.nframes);
    let was = div64(sum, f64::from(count));
    let line = "Global rescaling input mean from %g to %g\n";
    p.put_out(&doubles(line, &[was, mean]));
    times(p, m, narrow(div64(mean, was)), threads)
}

/// `--in_like`: the other volume's header, the input's type kept.
fn take_header(
    p: &mut Process,
    o: &Options,
    name: &[u8],
    like: &Mri,
    m: &mut Mri,
) -> Result<(), Stop> {
    let extent = |m: &Mri| [m.geom.width, m.geom.height, m.geom.depth];
    if extent(like) != extent(m) {
        let size = |m: &Mri| {
            let [w, h, d] = extent(m);
            format!(
                ": (width, height, depth, frames) = ({w}, {h}, {d}, {})\n",
                m.nframes
            )
        };
        let lines = [
            b"volume sizes do not match\n".to_vec(),
            [&o.input[..], size(m).as_bytes()].concat(),
            [name, size(like).as_bytes()].concat(),
        ];
        for line in lines {
            p.errno = 0;
            p.error_printf(codes::BAD_PARM, &line);
        }
        return Err(Stop::Exit(1));
    }
    if like.nframes != m.nframes {
        say(p, "INFO: frames are not the same");
    }
    let kind = m.kind;
    p.mri_copy_header(like, Some(m))?;
    m.kind = kind;
    Ok(())
}

/// An input that does not say how it lies.
fn orientation(p: &mut Process, o: &Options, m: &mut Mri) {
    if m.geom.ras_good_flag != 0 {
        return;
    }
    say(
        p,
        "WARNING: it does not appear that there was sufficient information",
    );
    say(p, "in the input to assign orientation to the volume... ");
    if o.force_ras_good {
        say(
            p,
            "However, you have specified that the default orientation should",
        );
        say(
            p,
            "be used with by adding --force_ras_good on the command-line.",
        );
        m.geom.ras_good_flag = 1;
    }
    if o.from.directions.iter().any(Option::is_some) {
        say(
            p,
            "However, you have specified one or more orientations on the ",
        );
        say(p, "command-line using -i?d or --in-?-direction (?=i,j,k).");
        m.geom.ras_good_flag = 1;
    }
}
