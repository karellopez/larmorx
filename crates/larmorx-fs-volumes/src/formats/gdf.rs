// SPDX-License-Identifier: Apache-2.0
//! GDF volumes (`specs/freesurfer-io.md` §107): a text header that names one image file a slice, of big-endian numbers.

use std::io::{Seek, SeekFrom, Write};

use larmorx_core::cscan::{sscanf_f32, sscanf_i32, strtod, strtol10};
use larmorx_core::defects::{FS_676, FS_677, FS_678, FS_679};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::io::errno_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

use super::{bytes_of, field_of_view, refuse, volume_or_header};
use crate::input::contents;
use crate::text::doubles;

/// `fgets`' buffer.
const LINE: usize = 1023;
const EINVAL: i32 = 22;

/// The lines of a text as `fgets` reads them, without the newline that ends one.
pub(super) fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.iter().take(LINE).position(|&c| c == b'\n');
        let n = end.map_or(rest.len().min(LINE), |n| n + 1);
        let (line, after) = rest.split_at(n);
        rest = after;
        // (a zero byte ends a C string)
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let end = line.iter().position(|&c| c == 0).unwrap_or(line.len());
        Some(&line[..end])
    })
}

/// What follows a line's first word.
fn after_word(line: &[u8]) -> &[u8] {
    let start = line.iter().position(|&c| !is_c_space(c));
    let start = start.unwrap_or(line.len());
    let end = line[start..].iter().position(|&c| is_c_space(c));
    &line[end.map_or(line.len(), |n| start + n)..]
}

/// The first word of a text.
fn word(text: &[u8]) -> Option<Vec<u8>> {
    let mut words = text.split(|&c| is_c_space(c)).filter(|w| !w.is_empty());
    words.next().map(<[u8]>::to_vec)
}

/// The numbers of a line after its first word, those that are there.
fn numbers<const N: usize>(p: &mut Process, line: &[u8], to: &mut Option<[f32; N]>) {
    let mut rest = after_word(line);
    let to = to.get_or_insert([0.0; N]);
    for (k, v) in to.iter_mut().enumerate() {
        let Some(read) = sscanf_f32(rest) else {
            if k == 0 {
                p.note(&FS_676, "0 where a field has no value");
            }
            return;
        };
        *v = read;
        rest = &rest[strtod(rest).1..];
    }
}

fn whole<const N: usize>(p: &mut Process, line: &[u8], to: &mut Option<[i32; N]>) {
    let mut rest = after_word(line);
    let to = to.get_or_insert([0; N]);
    for (k, v) in to.iter_mut().enumerate() {
        let Some(read) = sscanf_i32(rest) else {
            if k == 0 {
                p.note(&FS_676, "0 where a field has no value");
            }
            return;
        };
        *v = read;
        rest = &rest[strtol10(rest).1..];
    }
}

/// The header's fields.
#[derive(Default)]
struct Header {
    path: Option<Vec<u8>>,
    resolution: Option<[f32; 2]>,
    thickness: Option<[f32; 1]>,
    units: Option<Vec<u8>>,
    size: Option<[i32; 2]>,
    axes: [Option<[f32; 3]>; 3],
    centre: Option<[f32; 3]>,
    data: Option<Vec<u8>>,
    orientation: Option<Vec<u8>>,
    offset: Option<[i32; 1]>,
    crop: [Option<[f32; 3]>; 2],
}

fn header(p: &mut Process, text: &[u8]) -> Header {
    let mut h = Header::default();
    let mut longest: Vec<u8> = Vec::new();
    for line in lines(text) {
        let starts = |name: &str| line.starts_with(name.as_bytes());
        let mut one = |to: &mut Option<Vec<u8>>| match word(after_word(line)) {
            Some(word) => *to = Some(word),
            None => {
                p.note(&FS_676, "an empty text where a field has no value");
                to.get_or_insert_default();
            }
        };
        if starts("IMAGE_FILE_PATH") {
            one(&mut h.path);
        } else if starts("IP_RES") {
            numbers(p, line, &mut h.resolution);
        } else if starts("SL_THICK") {
            numbers(p, line, &mut h.thickness);
        } else if starts("UNITS") {
            one(&mut h.units);
        } else if starts("SIZE") {
            whole(p, line, &mut h.size);
        } else if starts("FS_X_RAS") {
            numbers(p, line, &mut h.axes[0]);
        } else if starts("FS_Y_RAS") {
            numbers(p, line, &mut h.axes[1]);
        } else if starts("FS_Z_RAS") {
            numbers(p, line, &mut h.axes[2]);
        } else if starts("FS_C_RAS") {
            numbers(p, line, &mut h.centre);
        } else if starts("DATA_TYPE") {
            let mut text = line.get(10..).unwrap_or_default().to_vec();
            if line.len() < 10 {
                // (past the line's end: what an earlier, longer line left there)
                p.note(&FS_677, "a short DATA_TYPE line");
                if p.mode().reproduce() {
                    text = longest.get(10..).unwrap_or_default().to_vec();
                }
            }
            h.data = Some(text);
        } else if starts("ORIENTATION") {
            one(&mut h.orientation);
        } else if starts("FILE_OFFSET") {
            whole(p, line, &mut h.offset);
        } else if starts("MIN_CROP") {
            numbers(p, line, &mut h.crop[0]);
        } else if starts("MAX_CROP") {
            numbers(p, line, &mut h.crop[1]);
        }
        // (the buffer keeps the bytes past a shorter line's end and its zero)
        let mut now = line.to_vec();
        now.push(0);
        if longest.len() > now.len() {
            now.extend_from_slice(&longest[now.len()..]);
        }
        longest = now;
    }
    h
}

fn lower(text: Vec<u8>) -> Vec<u8> {
    text.to_ascii_lowercase()
}

/// `gdfRead`.
pub(super) fn read(
    p: &mut Process,
    name: &[u8],
    volume: bool,
    crop: bool,
) -> Result<Option<Mri>, Stop> {
    let bad = codes::BAD_PARM;
    let shown = |parts: &[&[u8]]| parts.concat();
    let Ok(text) = contents(name) else {
        let text = shown(&[b"gdfRead(): error opening file ", name]);
        return Ok(refuse(p, codes::BAD_FILE, &text));
    };
    let h = header(p, &text);
    let needed = [
        ("IMAGE_FILE_PATH", h.path.is_some()),
        ("IP_RES", h.resolution.is_some()),
        ("SL_THICK", h.thickness.is_some()),
        ("SIZE", h.size.is_some()),
    ];
    let (Some(path), Some(resolution), Some([thick]), Some(size)) =
        (h.path, h.resolution, h.thickness, h.size)
    else {
        refuse::<()>(
            p,
            bad,
            &shown(&[b"gdfRead(): missing field(s) from ", name, b":"]),
        );
        for (field, _) in needed.iter().filter(|(_, there)| !there) {
            refuse::<()>(p, bad, format!("  {field}").as_bytes());
        }
        return Ok(None);
    };
    let axes = match h.axes {
        [Some(x), Some(y), Some(z)] => Some([x, y, z]),
        _ => None,
    };
    let orientation = h.orientation.unwrap_or_else(|| {
        let (before, after): (&[u8], &[u8]) = match axes {
            Some(_) => (b"", b", but you've got {xyz}_{ras}, so never mind\n"),
            None => (b"", b"; assuming 'coronal'\n"),
        };
        p.put_out(&shown(&[
            before,
            b"missing field ORIENTATION in file ",
            name,
            after,
        ]));
        b"coronal".to_vec()
    });
    let data = h.data.unwrap_or_else(|| {
        let after = b"; assuming 'short'\n";
        p.put_out(&shown(&[b"missing field DATA_TYPE in file ", name, after]));
        b"short".to_vec()
    });
    let units = h.units.unwrap_or_else(|| {
        p.put_out(&shown(&[
            b"missing field UNITS in file ",
            name,
            b"; assuming 'mm'\n",
        ]));
        b"mm".to_vec()
    });
    let given = orientation.clone();
    let [data, orientation, units] = [data, orientation, units].map(lower);
    let kind = match &data[..] {
        b"short" => types::SHORT,
        b"float" => types::FLOAT,
        b"unsigned char" => types::UCHAR,
        _ => {
            let text = shown(&[b"gdfRead(): unknown data type '", &data, b"'"]);
            return Ok(refuse(p, bad, &text));
        }
    };
    let last = orientation
        .rsplit(|&c| c == b' ')
        .next()
        .unwrap_or_default();
    let known: Option<[[f32; 3]; 3]> = if last.starts_with(b"cor") {
        Some([[-1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]])
    } else if last.starts_with(b"sag") {
        Some([[0.0, 1.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]])
    } else if last.starts_with(b"ax") || last.starts_with(b"hor") {
        Some([[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]])
    } else {
        None
    };
    if known.is_none() && axes.is_none() {
        let text = [
            b"gdfRead(): can't determine orientation from string '",
            &given[..],
            b"'",
        ];
        return Ok(refuse(p, bad, &text.concat()));
    }
    let fix = !p.mode().reproduce();
    let scale = |p: &mut Process, right: f32, freesurfers: f32| {
        p.note(
            &FS_678,
            if fix {
                "millimetres"
            } else {
                "divided, as FreeSurfer does"
            },
        );
        if fix { right } else { 1.0 / freesurfers }
    };
    let by = match &units[..] {
        b"mm" => None,
        b"cm" => Some(scale(p, 10.0, 1.0)),
        b"m" => Some(scale(p, 1000.0, 100.0)),
        _ => {
            let text = shown(&[b"gdfRead(): unknown units '", &units, b"'"]);
            return Ok(refuse(p, bad, &text));
        }
    };
    let sizes = [resolution[0], resolution[1], thick].map(|v| match by {
        None => v,
        Some(by) if fix => v * by,
        Some(_) => v / if units == b"m" { 100.0 } else { 1.0 },
    });
    if crop && h.crop.contains(&None) {
        let text = b"gdfRead(): cropping desired but missing MIN_CROP or MAX_CROP\n";
        return Ok(refuse(p, bad, text));
    }
    let Some(star) = path.iter().position(|&c| c == b'*') else {
        let text = shown(&[b"gdfRead(): file path ", &path, b" does not contain '*'\n"]);
        return Ok(refuse(p, bad, &text));
    };
    let (before, after) = (&path[..star], &path[star + 1..]);
    let slice = |n: i32, wide: usize| shown(&[before, format!("{n:0wide$}").as_bytes(), after]);
    let there = |n: i32, wide: usize| std::fs::File::open(path_of(&slice(n, wide))).is_ok();
    let count = |wide: usize| (1..).take_while(|&n| there(n, wide)).count() as i32;
    let (mut wide, mut depth) = (1, count(1));
    if depth == 0 {
        (wide, depth) = (3, count(3));
    }
    if depth == 0 {
        let text = [
            b"gdfRead(): can't find file ",
            before,
            b"1",
            after,
            b" or ",
            before,
            b"001",
            after,
            b"\n",
        ];
        return Ok(refuse(p, codes::BAD_FILE, &text.concat()));
    }
    let extent = [size[0], size[1], depth];
    let mut m = volume_or_header(p, extent, 1, kind, volume)?;
    let g = &mut m.geom;
    [g.xsize, g.ysize, g.zsize] = sizes;
    (m.ps, m.thick) = (sizes[0], sizes[2]);
    // (the field of view stays the allocation's)
    let fov = m.fov;
    field_of_view(&mut m, |n, size| n as f32 * size / 2.0);
    m.fov = fov;
    let g = &mut m.geom;
    if let Some(axes) = axes.or(known) {
        [g.x, g.y, g.z] = axes;
    }
    // (else the allocation's: 1 with voxels, 0 for a header alone)
    if axes.is_some() {
        g.ras_good_flag = 1;
    }
    if axes.is_none() {
        p.put_out(b"warning: gdf volume may be incorrectly oriented\n");
    }
    g.c = h.centre.unwrap_or_default();
    if h.centre.is_none() {
        p.put_out(b"warning: gdf volume may be incorrectly centered\n");
    }
    if !volume {
        return Ok(Some(m));
    }
    let bytes = bytes_of(kind);
    let row = size[0].max(0) as usize * bytes;
    let slice_bytes = row * size[1].max(0) as usize;
    let mut voxels = m.voxels.take().unwrap_or_default();
    for n in 0..depth {
        let file = slice(n + 1, wide);
        let Ok(mut f) = std::fs::File::open(path_of(&file)) else {
            let text = shown(&[b"gdfRead(): error opening file ", &file]);
            return Ok(refuse(p, codes::BAD_FILE, &text));
        };
        let [offset] = h.offset.unwrap_or_default();
        match u64::try_from(offset) {
            Ok(offset) => {
                let _ = f.seek(SeekFrom::Start(offset));
            }
            Err(_) => p.errno = EINVAL,
        }
        let to = &mut voxels[n as usize * slice_bytes..][..slice_bytes];
        if std::io::Read::read_exact(&mut f, to).is_err() {
            let text = shown(&[b"gdfRead(): error reading from file ", &file]);
            return Ok(refuse(p, codes::BAD_FILE, &text));
        }
        to.chunks_exact_mut(bytes).for_each(<[u8]>::reverse);
    }
    m.voxels = Some(voxels);
    let told: &[u8] = match (crop, h.crop) {
        (true, [Some(low), Some(high)]) => {
            cut(p, &mut m, low, high);
            b"NOTICE: cropping GDF data\n"
        }
        _ => b"NOTICE: not cropping GDF data\n",
    };
    p.put_out(told);
    Ok(Some(m))
}

/// The voxels outside the header's box made 0.
fn cut(p: &mut Process, m: &mut Mri, low: [f32; 3], high: [f32; 3]) {
    let fix = !p.mode().reproduce();
    let mut whole = |v: f32| {
        let fits = v > -2_147_483_904.0 && v < 2_147_483_648.0;
        if !fits {
            p.note(&FS_679, if fix { "clamped" } else { "the lowest int" });
        }
        if fits || fix { v as i32 } else { i32::MIN }
    };
    let [low, high] = [low, high].map(|v| v.map(&mut whole));
    // (columns, slices from 1, rows)
    let g = &m.geom;
    let (w, h) = (g.width.max(1), g.height.max(1));
    let bytes = bytes_of(m.kind);
    let voxels = m.voxels.as_deref_mut().unwrap_or_default();
    for (k, v) in voxels.chunks_exact_mut(bytes).enumerate() {
        let k = k as i32;
        let at = [k % w, k / w / h, k / w % h];
        let inside = (0..3).all(|a| {
            let one = i32::from(a == 1);
            at[a] >= low[a].saturating_sub(one) && at[a] <= high[a].saturating_sub(one)
        });
        if !inside {
            v.fill(0);
        }
    }
}

/// `gdfWrite`: a slice's file each, and the header; the status.
pub(super) fn write(p: &mut Process, m: &Mri, name: &[u8]) -> i32 {
    let failed = |p: &mut Process, code: i32, text: &[u8]| {
        refuse::<()>(p, code, text);
        code
    };
    let bad = codes::BAD_PARM;
    let stem = &m.gdf_image_stem;
    if stem.is_empty() {
        return failed(p, bad, b"GDF write attempted without GDF image stem");
    }
    if m.nframes != 1 {
        let text = format!(
            "GDF write attempted with {} frames (supported only for 1 frame)",
            m.nframes
        );
        return failed(p, bad, text.as_bytes());
    }
    let kind = match m.kind {
        types::UCHAR => "unsigned char",
        types::FLOAT => "float",
        types::SHORT => "short",
        kind => {
            let text = format!(
                "gdfWrite(): bad data type ({kind}) for GDF write (only uchar, float, short supported)"
            );
            return failed(p, bad, text.as_bytes());
        }
    };
    p.put_out(b"writing GDF image files...\n");
    let g = &m.geom;
    let bytes = bytes_of(m.kind);
    let slice = g.width.max(0) as usize * g.height.max(0) as usize * bytes;
    let voxels = m.voxels.as_deref().unwrap_or_default();
    let open = |p: &mut Process, file: &[u8], content: &[u8]| {
        let made = std::fs::File::create(path_of(file));
        match made.and_then(|mut f| f.write_all(content)) {
            Ok(()) => 0,
            Err(e) => {
                let _ = errno_of(&e);
                failed(
                    p,
                    codes::BAD_FILE,
                    &[b"gdfWrite(): error opening file ", file].concat(),
                )
            }
        }
    };
    for (n, from) in voxels.chunks_exact(slice.max(1)).enumerate() {
        let mut out = from.to_vec();
        out.chunks_exact_mut(bytes).for_each(<[u8]>::reverse);
        let file = [&stem[..], format!("_{}.img", n + 1).as_bytes()].concat();
        let status = open(p, &file, &out);
        if status != 0 {
            return status;
        }
    }
    p.put_out(b"writing GDF info file...\n");
    let mut text = b"GDF FILE VERSION3\nSTART MAIN HEADER\nIMAGE_FILE_PATH ".to_vec();
    text.extend_from_slice(stem);
    let size = format!("_*.img\nSIZE {} {}\n", g.width, g.height);
    text.extend_from_slice(size.as_bytes());
    let sizes = [g.xsize, g.ysize, g.zsize].map(f64::from);
    text.extend(doubles("IP_RES %g %g\nSL_THICK %g\n", &sizes));
    if g.ras_good_flag != 0 {
        for (axis, v) in [("X", g.x), ("Y", g.y), ("Z", g.z), ("C", g.c)] {
            text.extend(doubles(
                &format!("FS_{axis}_RAS %f %f %f\n"),
                &v.map(f64::from),
            ));
        }
    }
    let end = format!("FILE_OFFSET 0\nDATA_TYPE {kind}\nEND MAIN HEADER\n");
    text.extend_from_slice(end.as_bytes());
    open(p, name, &text)
}
