// SPDX-License-Identifier: Apache-2.0
//! AFNI datasets (`specs/freesurfer-io.md` §118): a text header beside its voxels.

use larmorx_core::cscan::{strtod, strtol10};
use larmorx_core::defects::{
    FS_694, FS_695, FS_696, FS_697, FS_699, FS_700, FS_701, FS_702, FS_704, FS_705, FS_706, FS_707,
    FS_708, FS_709, FS_711, FS_712, FS_713, FS_717,
};
use larmorx_fs_core::clib::is_c_space;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::sse::{add64, mul32, mul64, narrow};
use larmorx_fs_core::{Process, Stop};

use super::{field_of_view, refuse, volume_or_header};
use crate::text::doubles;

/// `fgets`' buffer.
const LINE: usize = 1023;
const ERANGE: i32 = 34;
const STRING: &str = "string-attribute";
const FLOATS: &str = "float-attribute";
const INTEGERS: &str = "integer-attribute";

/// The header's text, read as C reads it.
struct Text<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Text<'_> {
    /// The next line (of at most 1,023 bytes), its new line too; none at the end.
    fn line(&mut self) -> Option<Vec<u8>> {
        let rest = &self.bytes[self.at..];
        if rest.is_empty() {
            return None;
        }
        let end = rest.iter().take(LINE).position(|&c| c == b'\n');
        let n = end.map_or(rest.len().min(LINE), |n| n + 1);
        self.at += n;
        Some(rest[..n].to_vec())
    }

    /// Whether the line just read was the last one, without a new line.
    fn unended(&self, line: &[u8]) -> bool {
        self.at == self.bytes.len() && !line.ends_with(b"\n")
    }
}

/// What an attribute holds.
enum Values {
    Text(Vec<u8>),
    Floats(Vec<f32>),
    Integers(Vec<i32>),
}

#[derive(Default)]
struct Header {
    rank: Vec<i32>,
    size: Option<[i32; 3]>,
    kind_text: Vec<u8>,
    scene: Vec<i32>,
    orient: Option<[i32; 3]>,
    origin: Option<[f32; 3]>,
    delta: Option<[f32; 3]>,
    id: Option<Vec<u8>>,
    order: Option<Vec<u8>>,
    stats: Option<Vec<f32>>,
    types: Option<Vec<i32>>,
    scales: Option<Vec<f32>>,
}

fn show(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn bad<T>(p: &mut Process, text: &str) -> Option<T> {
    refuse(p, codes::BAD_PARM, text.as_bytes())
}

/// The numbers of an attribute.
fn numbers<T: Copy>(
    p: &mut Process,
    text: &mut Text<'_>,
    [who, what]: [&str; 2],
    (count, name): (i32, &str),
    read: impl Fn(&mut Process, &[u8]) -> (T, usize),
) -> Result<Option<Vec<T>>, Stop> {
    let while_reading = format!("while reading {count} {what} for {name}");
    let mut out: Vec<T> = Vec::new();
    if count < 0 {
        p.note(&FS_699, "a negative count is an error");
        if !p.mode().reproduce() {
            bad::<()>(p, &format!("{who}(): bad count {count} for {name}"));
        } else {
            p.errno = 12;
        }
        return Ok(None);
    }
    while out.len() < count as usize {
        let Some(line) = text.line() else {
            return Ok(bad(p, &format!("{who}(): hit EOF {while_reading}")));
        };
        if text.unended(&line) {
            p.note(&FS_694, "the last line's numbers");
            if p.mode().reproduce() {
                return Ok(bad(p, &format!("{who}(): hit EOF {while_reading}")));
            }
        }
        if line.iter().all(|&c| is_c_space(c)) {
            return Ok(bad(
                p,
                &format!("{who}(): hit a blank line {while_reading}"),
            ));
        }
        if line.starts_with(b"type") {
            return Ok(bad(p, &format!("{who}(): hit a type line {while_reading}")));
        }
        let mut rest = &line[..];
        while let Some(start) = rest.iter().position(|&c| !is_c_space(c)) {
            rest = &rest[start..];
            let (v, used) = read(p, rest);
            let end = rest
                .iter()
                .position(|&c| is_c_space(c))
                .unwrap_or(rest.len());
            if used == 0 || used < end && !is_c_space(rest[used]) && used != end {
                p.note(&FS_697, "an error");
                let token = show(&rest[..end]);
                return Ok(bad(
                    p,
                    &format!(
                        "{who}(): '{token}' is not a number (reading {count} {what} for {name})"
                    ),
                ));
            }
            // (those past the count are dropped)
            if out.len() < count as usize {
                out.push(v);
            }
            rest = &rest[used..];
        }
    }
    Ok(Some(out))
}

/// The text of an attribute: `'` and so many bytes, a `~` for the end.
fn string(p: &mut Process, text: &mut Text<'_>, count: i32, name: &str) -> Option<Vec<u8>> {
    let next = |t: &mut Text<'_>| {
        let c = t.bytes.get(t.at).copied();
        t.at += usize::from(c.is_some());
        c
    };
    if next(text) != Some(b'\'') {
        return bad(
            p,
            &format!("get_afni_string(): afni header string {name} does not start with \"'\""),
        );
    }
    if count < 0 {
        p.note(&FS_699, "an error");
        return bad(
            p,
            &format!("get_afni_string(): bad count {count} for string {name}"),
        );
    }
    let mut out = Vec::new();
    let mut ended = false;
    for i in 1..=count {
        // (the end of the file is seen one byte late: that byte is 0xff)
        let c = match next(text) {
            Some(c) => c,
            None if !ended => {
                ended = true;
                0xff
            }
            None => {
                let what = format!(
                    "get_afni_string(): end of file reached at {i} of {count} bytes of string {name}"
                );
                return bad(p, &what);
            }
        };
        out.push(c);
    }
    if out.last().is_some_and(|&c| c != b'~') {
        let text = format!("warning: string {name} does not end with \"~\"");
        p.errno = 0;
        p.error_printf(codes::BAD_PARM, text.as_bytes());
    }
    text.line();
    // (the first `~` ends the text)
    let end = out
        .iter()
        .position(|&c| c == b'~' || c == 0)
        .unwrap_or(out.len());
    out.truncate(end);
    Some(out)
}

/// The number after `count=`.
fn count_of(p: &mut Process, line: &[u8], before: &[u8]) -> i32 {
    if line.len() < 6 {
        p.note(&FS_696, "a count line without a number is 0");
        if p.mode().reproduce() {
            // (an earlier, longer line's characters)
            return strtol10(before.get(6..).unwrap_or_default()).0 as i32;
        }
        return 0;
    }
    strtol10(&line[6..]).0 as i32
}

/// The attributes: none after an error.
fn header(p: &mut Process, bytes: &[u8]) -> Result<Option<Header>, Stop> {
    let mut text = Text { bytes, at: 0 };
    let mut h = Header::default();
    let (mut kind, mut name): (Option<Vec<u8>>, Option<Vec<u8>>) = (None, None);
    let mut buffer: Vec<u8> = Vec::new();
    while let Some(whole) = text.line() {
        if text.unended(&whole) {
            p.note(&FS_694, "the last line");
            if p.mode().reproduce() {
                break;
            }
        }
        let line: Vec<u8> = whole.into_iter().filter(|&c| !is_c_space(c)).collect();
        let before = buffer.clone();
        let mut now = line.clone();
        now.push(0);
        if buffer.len() > now.len() {
            now.extend_from_slice(&buffer[now.len()..]);
        }
        buffer = now;
        if let Some(rest) = line.strip_prefix(b"type=") {
            kind = Some(rest.to_vec());
            continue;
        }
        if let Some(rest) = line.strip_prefix(b"name=") {
            name = Some(rest.to_vec());
            continue;
        }
        if !line.starts_with(b"count") {
            continue;
        }
        let count = count_of(p, &line, &before);
        if kind.is_none() || name.is_none() {
            p.note(&FS_695, "no type or no name");
        }
        let kind = show(kind.as_deref().unwrap_or_default());
        let called = show(name.as_deref().unwrap_or_default());
        let values = if kind.starts_with(STRING) {
            string(p, &mut text, count, &called).map(Values::Text)
        } else if kind.starts_with(FLOATS) {
            let number = |p: &mut Process, s: &[u8]| {
                let (v, used) = strtod(s);
                if v.is_infinite() && !s[0].is_ascii_alphabetic() {
                    p.errno = ERANGE;
                }
                (v as f32, used)
            };
            let who = ["get_afni_float", "floats"];
            numbers(p, &mut text, who, (count, &called), number)?.map(Values::Floats)
        } else if kind.starts_with(INTEGERS) {
            let number = |_: &mut Process, s: &[u8]| {
                let (v, used) = strtol10(s);
                (v as i32, used)
            };
            let who = ["get_afni_int", "ints"];
            numbers(p, &mut text, who, (count, &called), number)?.map(Values::Integers)
        } else {
            return Ok(bad(p, &format!("read_afni_header(): unknown type {kind}")));
        };
        let Some(values) = values else {
            return Ok(None);
        };
        if keep(p, &mut h, &called, &kind, count, values)?.is_none() {
            return Ok(None);
        }
    }
    let missing: Vec<&str> = [
        ("ORIENT_SPECIFIC", h.orient.is_none()),
        ("BRICK_TYPES", h.types.is_none()),
        ("DATASET_DIMENSIONS", h.size.is_none()),
        ("DELTA", h.delta.is_none()),
        ("ORIGIN", h.origin.is_none()),
        ("BYTEORDER_STRING", h.order.is_none()),
    ]
    .iter()
    .filter_map(|&(name, out)| out.then_some(name))
    .collect();
    if !missing.is_empty() {
        bad::<()>(p, "missing fields in afni header file");
        for name in missing {
            bad::<()>(p, &format!("  {name} missing"));
        }
        return Ok(None);
    }
    Ok(Some(h))
}

/// An attribute's values put where they belong; none after an error.
fn keep(
    p: &mut Process,
    h: &mut Header,
    name: &str,
    kind: &str,
    count: i32,
    values: Values,
) -> Result<Option<()>, Stop> {
    let wrong = |p: &mut Process, wanted: &str| {
        bad::<()>(
            p,
            &format!("read_afni_header(): variable {name} listed as {kind} (expecting {wanted})"),
        )
    };
    let few = |p: &mut Process| {
        bad::<()>(
            p,
            &format!("read_afni_header(): not enough variables in {name} (need 3, have {count}"),
        )
    };
    // (FreeSurfer's program crashes on these of another type)
    let crash = |p: &mut Process, wanted: &str| {
        if p.mode().reproduce() {
            p.note(&FS_700, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_700, "an error");
        Ok(wrong(p, wanted))
    };
    match name {
        "DATASET_RANK" => match values {
            Values::Integers(v) => h.rank = v,
            _ => return crash(p, INTEGERS),
        },
        "DATASET_DIMENSIONS" | "ORIENT_SPECIFIC" => {
            let Values::Integers(v) = values else {
                return Ok(wrong(p, INTEGERS));
            };
            let &[a, b, c, ..] = &v[..] else {
                return Ok(few(p));
            };
            if name == "DATASET_DIMENSIONS" {
                h.size = Some([a, b, c]);
                return Ok(Some(()));
            }
            if [a, b, c].iter().any(|v| !(0..=5).contains(v)) {
                return Ok(bad(
                    p,
                    &format!(
                        "read_afni_header(): ORIENT_SPECIFIC variables should be 0 to 5, inclusive (are {a}, {b}, {c} here)"
                    ),
                ));
            }
            h.orient = Some([a, b, c]);
        }
        "ORIGIN" | "DELTA" => {
            // (the origin's count is looked at before its type)
            if name == "ORIGIN" && count < 3 {
                return Ok(few(p));
            }
            let Values::Floats(v) = values else {
                return Ok(wrong(p, FLOATS));
            };
            let &[a, b, c, ..] = &v[..] else {
                return Ok(few(p));
            };
            let to = if name == "ORIGIN" {
                &mut h.origin
            } else {
                &mut h.delta
            };
            *to = Some([a, b, c]);
        }
        "TYPESTRING" | "BYTEORDER_STRING" => {
            let order = name == "BYTEORDER_STRING";
            let text = match values {
                Values::Text(text) => text,
                _ if order => return Ok(wrong(p, STRING)),
                _ => return crash(p, STRING),
            };
            if text.len() >= if order { 10 } else { 16 } {
                if p.mode().reproduce() {
                    p.note(&FS_702, "FreeSurfer's end");
                    p.put_err(b"*** buffer overflow detected ***: terminated\n");
                    return Err(Stop::Exit(134));
                }
                p.note(&FS_702, "kept whole");
            }
            if order {
                h.order = Some(text);
            } else {
                h.kind_text = text;
            }
        }
        "SCENE_DATA" => match values {
            Values::Integers(v) => h.scene = v,
            _ => return crash(p, INTEGERS),
        },
        "IDCODE_STRING" => match values {
            Values::Text(v) => h.id = Some(v),
            _ => return crash(p, STRING),
        },
        "BRICK_STATS" | "BRICK_FLOAT_FACS" => {
            let v = match values {
                Values::Floats(v) => v,
                _ if count > 0 => return crash(p, FLOATS),
                _ => Vec::new(),
            };
            let to = if name == "BRICK_STATS" {
                &mut h.stats
            } else {
                &mut h.scales
            };
            *to = Some(v);
        }
        "BRICK_TYPES" => {
            let v = match values {
                Values::Integers(v) => v,
                _ if count > 0 => return crash(p, INTEGERS),
                _ => Vec::new(),
            };
            if v.iter().any(|t| *t != v[0]) {
                p.error_printf(codes::BAD_PARM, b"multiple data types are not supported");
                return Ok(None);
            }
            h.types = Some(v);
        }
        _ => {}
    }
    Ok(Some(()))
}

/// The value at a place, 0 where the attribute has fewer (FS-701).
fn at<T: Copy + Default>(p: &mut Process, v: &[T], k: usize) -> T {
    v.get(k).copied().unwrap_or_else(|| {
        p.note(&FS_701, "0 for a value that is not there");
        T::default()
    })
}

/// The name of a brick's type.
fn type_name(p: &mut Process, t: i32) -> String {
    let own = [
        "byte", "short", "int", "float", "double", "complex", "rgb", "rgba",
    ];
    let known = usize::try_from(t).ok().and_then(|t| own.get(t).copied());
    let reproduce = p.mode().reproduce();
    match t {
        0 | 1 => {}
        2 | 3 => {
            p.note(&FS_704, "a type's name");
            if reproduce {
                return ["float", "complex"][t as usize - 2].to_owned();
            }
        }
        _ => {
            p.note(&FS_711, "a type's name");
            if reproduce {
                return String::new();
            }
        }
    }
    known.map_or_else(|| format!("unknown ({t})"), str::to_owned)
}

fn tell(p: &mut Process, h: &Header) {
    let bar = "=".repeat(44);
    let [w, hh, d] = h.size.unwrap_or_default();
    let ranks = [0, 1].map(|k| at(p, &h.rank, k));
    let scene = [0, 1, 2].map(|k| at(p, &h.scene, k));
    let mut text = format!(
        "AFNI Header Information {bar}\nDATASET_RANK      : spatial dims {}, sub-bricks {}\n\
         DATASET_DIMENSIONS: ({w}, {hh}, {d})\nTYPESTRING        : ",
        ranks[0], ranks[1]
    )
    .into_bytes();
    text.extend_from_slice(&h.kind_text);
    let line = format!(
        "\nSCENE_DATA        : view type {}, func type {}, verify {}\n",
        scene[0], scene[1], scene[2]
    );
    text.extend_from_slice(line.as_bytes());
    let three = |what: &str, v: [f32; 3]| {
        doubles(&format!("{what:<18}: (%f, %f, %f)\n"), &v.map(f64::from))
    };
    text.extend(three("ORIGIN", h.origin.unwrap_or_default()));
    text.extend(three("DELTA", h.delta.unwrap_or_default()));
    let id = h.id.as_deref().unwrap_or(b"(null)");
    text.extend([b"IDCODE_STRING     : ", id, b"\nBYTEORDER_STRING  : "].concat());
    text.extend_from_slice(h.order.as_deref().unwrap_or_default());
    text.push(b'\n');
    let stats = h.stats.clone().unwrap_or_default();
    for k in 0..stats.len().div_ceil(2) {
        let pair = [2 * k, 2 * k + 1].map(|k| f64::from(at(p, &stats, k)));
        text.extend(doubles("BRICK_STATS       : min %f\t max %f\n", &pair));
    }
    for &t in h.types.as_deref().unwrap_or_default() {
        let name = type_name(p, t);
        text.extend_from_slice(format!("BRICK_TYPES       : {name}\n").as_bytes());
    }
    for &f in h.scales.as_deref().unwrap_or_default() {
        text.extend(doubles("BRICK_FLOAT_FACS  : %f\n", &[f64::from(f)]));
    }
    text.extend_from_slice(format!("{}\n", "=".repeat(68)).as_bytes());
    p.put_out(&text);
    let count = h.types.as_ref().map_or(0, Vec::len);
    if count != 1 {
        let text = format!(
            "INFO: number of frames dataset_rank[1] = {} : numtypes = {count} \n",
            ranks[1]
        );
        p.put_out(text.as_bytes());
    }
}

/// `afniRead`.
pub(super) fn read(p: &mut Process, name: &[u8], volume: bool) -> Result<Option<Mri>, Stop> {
    let Some(stem) = name.strip_suffix(b".BRIK") else {
        let text = [b"afniRead(): bad file name ", name].concat();
        return Ok(refuse(p, codes::BAD_PARM, &text));
    };
    let head = [stem, b".HEAD"].concat();
    let cannot = |p: &mut Process, file: &[u8]| {
        let text = [b"afniRead(): error opening file ", file].concat();
        Ok(refuse(p, codes::BAD_FILE, &text))
    };
    let Ok(text) = crate::input::contents(&head) else {
        return cannot(p, &head);
    };
    let Some(h) = header(p, &text)? else {
        return Ok(None);
    };
    tell(p, &h);
    let reproduce = p.mode().reproduce();
    let order = h.order.clone().unwrap_or_default();
    let big = match &order[..] {
        b"MSB_FIRST" => true,
        b"LSB_FIRST" => false,
        _ => {
            let text = [
                b"read_afni_header(): unrecognized byte order string ",
                &order[..],
            ];
            return Ok(refuse(p, codes::BAD_PARM, &text.concat()));
        }
    };
    let brick = at(p, h.types.as_deref().unwrap_or_default(), 0);
    if brick == 2 || brick > 3 {
        let text = format!(
            "afniRead(): unsupported data type {brick}, Must be 0 (byte), 1(short), or 3(float)"
        );
        return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
    }
    let size = h.size.unwrap_or_default();
    let frames = at(p, &h.rank, 1);
    let codes_of = h.orient.unwrap_or_default();
    let axes = codes_of.map(|code| {
        let mut v = [0f32; 3];
        v[code as usize / 2] = [-1.0, 1.0, 1.0, -1.0, 1.0, -1.0][code as usize];
        v
    });
    let mut across = codes_of.map(|c| c / 2);
    across.sort_unstable();
    if across != [0, 1, 2] {
        let [a, b, c] = codes_of;
        let text = format!(
            "read_afni_header(): error in orientations {a}, {b}, {c} (direction cosine matrix has determinant zero)"
        );
        return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
    }
    let [origin, delta] = [h.origin, h.delta].map(Option::unwrap_or_default);
    // the voxels' file, before a volume is made
    let count = size
        .iter()
        .fold(i64::from(frames), |n, &e| n.wrapping_mul(i64::from(e)));
    let file = std::fs::metadata(path_of(name)).ok().filter(|m| {
        if m.is_dir() {
            p.note(&FS_709, "an error");
        }
        !m.is_dir()
    });
    let Some(file) = file else {
        p.note(
            &FS_708,
            if reproduce {
                "the header's name"
            } else {
                "the file's own name"
            },
        );
        return cannot(p, if reproduce { &head } else { name });
    };
    let length = file.len() as i64;
    if count as i32 == 0 {
        if reproduce {
            p.note(&FS_707, "FreeSurfer's crash");
            return Err(Stop::Exit(136));
        }
        p.note(&FS_707, "an error");
        let [w, hh, d] = size;
        let text =
            format!("afniRead(): the volume has no voxels ({w} x {hh} x {d}, {frames} frames)");
        return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
    }
    let divided = i64::from(count as i32);
    if length % divided != 0 {
        let text = format!(
            "afniRead(): BRIK file length ({length}) is not divisible by the number of voxels ({divided})"
        );
        return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
    }
    let bytes = length / divided;
    if i64::from(brick) + 1 != bytes {
        p.note(
            &FS_713,
            if reproduce {
                "0 for the memory's number"
            } else {
                "the numbers it is made of"
            },
        );
        let of = if reproduce {
            format!("{bytes}/0")
        } else {
            format!("{length}/{divided}")
        };
        let text = format!(
            "afniRead(): type info stored in header does not agree with the file size: {} != {of}",
            brick + 1
        );
        return Ok(refuse(p, codes::UNSUPPORTED, text.as_bytes()));
    }
    let scales = h.scales.clone().unwrap_or_default();
    let scaled = |v: f32| v != 0.0;
    let any = match reproduce {
        true => scales.first().is_some_and(|&v| scaled(v)),
        false => scales
            .iter()
            .take(frames.max(0) as usize)
            .any(|&v| scaled(v)),
    };
    if any != scales.first().is_some_and(|&v| scaled(v)) {
        p.note(&FS_706, "a volume of floats");
    }
    let kind = match bytes {
        _ if any => types::FLOAT,
        1 => types::UCHAR,
        2 => types::SHORT,
        4 => types::FLOAT,
        n => {
            let text = format!("afniRead(): don't know what to do with {n} bytes per voxel");
            return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
        }
    };
    let mut m = volume_or_header(p, size, frames, kind, volume)?;
    let g = &mut m.geom;
    [g.x, g.y, g.z] = axes;
    // (from the signed sizes)
    let middle = [0, 1, 2]
        .map(|k| f64::from(delta[k]) * f64::from(size[k] - 1) / 2.0 + f64::from(origin[k]));
    g.c = [0, 1, 2].map(|r| {
        let part = |k: usize| mul64(f64::from(axes[k][r]), middle[k]);
        narrow(add64(add64(part(0), part(1)), part(2)))
    });
    [g.xsize, g.ysize, g.zsize] = delta.map(f32::abs);
    g.ras_good_flag = 1;
    (m.imnr0, m.imnr1) = (1, size[2]);
    (m.ps, m.thick) = (m.geom.xsize, m.geom.zsize);
    field_of_view(&mut m, |n, size| {
        (f64::from(n) / 2.0 * f64::from(size)) as f32
    });
    if !volume {
        if frames > 1 {
            p.note(&FS_717, "nothing read past the frames' table");
        }
        return Ok(Some(m));
    }
    let file = std::fs::File::open(path_of(name)).ok();
    let sized = file.and_then(|file| {
        let about = file.metadata().ok().filter(|about| !about.is_dir())?;
        Some((file, usize::try_from(about.len()).ok()?))
    });
    let Some(data) = sized else {
        return cannot(p, name);
    };
    let own = Bricks {
        h: &h,
        scales: &scales,
        big,
        bytes: bytes as usize,
    };
    Ok(own.fill(p, &mut m, data, name)?.then_some(m))
}

/// The voxels' file.
struct Bricks<'a> {
    h: &'a Header,
    scales: &'a [f32],
    big: bool,
    bytes: usize,
}

impl Bricks<'_> {
    /// Every frame's voxels, scaled, and what is told of them; false after an error.
    fn fill(
        &self,
        p: &mut Process,
        m: &mut Mri,
        (mut data, length): (std::fs::File, usize),
        name: &[u8],
    ) -> Result<bool, Stop> {
        /// The voxels read at once.
        const PIECE: usize = 1 << 18;
        let per_frame = m.vox_per_vol as usize;
        let reproduce = p.mode().reproduce();
        let mut out = m.voxels.take().unwrap_or_default();
        let to_bytes = m.bytes_per_vox as usize;
        if self.h.scales.is_none() {
            p.note(&FS_705, "a scale of 1");
            if reproduce {
                return Err(Stop::Exit(139));
            }
        }
        let mut piece = Vec::new();
        for f in 0..m.nframes.max(0) as usize {
            if length < (f + 1) * per_frame * self.bytes {
                let text = [b"afniRead(): error reading from file ", name].concat();
                refuse::<()>(p, codes::BAD_FILE, &text);
                return Ok(false);
            }
            let scale = match at_scale(p, self.scales, self.h.scales.is_some(), f) {
                0.0 => 1.0,
                v => v,
            };
            let value = |piece: &[u8], k: usize| {
                let mut b = [0u8; 4];
                let from = &piece[k * self.bytes..][..self.bytes];
                for (i, v) in from.iter().enumerate() {
                    b[if self.big { self.bytes - 1 - i } else { i }] = *v;
                }
                match self.bytes {
                    1 => f32::from(b[0]),
                    2 => f32::from(i16::from_le_bytes([b[0], b[1]])),
                    _ => f32::from_le_bytes(b),
                }
            };
            // (whole numbers of scale 1 are kept as they are, others are floats)
            let whole = self.bytes < 4 && scale == 1.0;
            let store = if whole { self.bytes } else { 4 };
            if store != to_bytes {
                p.note(&FS_706, "each frame by its own scale");
            }
            let other_rows = store != to_bytes && reproduce;
            if other_rows {
                // (into rows of the volume's own type)
                p.note(&FS_712, "the voxels past the volume's end left out");
            }
            let row = m.vox_per_row as usize;
            let place = f * per_frame * to_bytes;
            let (mut low, mut high) = (f32::NAN, f32::NAN);
            for start in (0..per_frame).step_by(PIECE) {
                let count = PIECE.min(per_frame - start);
                piece.resize(count * self.bytes, 0);
                if std::io::Read::read_exact(&mut data, &mut piece).is_err() {
                    let text = [b"afniRead(): error reading from file ", name].concat();
                    refuse::<()>(p, codes::BAD_FILE, &text);
                    return Ok(false);
                }
                if start == 0 && count > 0 {
                    low = value(&piece, 0);
                    high = low;
                }
                for k in 0..count {
                    let v = value(&piece, k);
                    if v < low {
                        low = v;
                    }
                    if v > high {
                        high = v;
                    }
                }
                if other_rows {
                    for k in 0..count {
                        let v = value(&piece, k);
                        let b = match store {
                            1 => [v as u8, 0, 0, 0],
                            2 => {
                                let [a, b] = (v as i16).to_le_bytes();
                                [a, b, 0, 0]
                            }
                            _ => mul32(v, scale).to_le_bytes(),
                        };
                        let k = start + k;
                        let from = place + k / row * row * to_bytes + k % row * store;
                        let to = out.iter_mut().skip(from).zip(&b[..store]);
                        to.for_each(|(to, b)| *to = *b);
                    }
                    continue;
                }
                let to = &mut out[place + start * to_bytes..][..count * to_bytes];
                if whole && to_bytes == self.bytes {
                    to.copy_from_slice(&piece);
                    if self.big {
                        to.chunks_exact_mut(self.bytes).for_each(<[u8]>::reverse);
                    }
                } else {
                    for (k, to) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        *to = mul32(value(&piece, k), scale).to_le_bytes();
                    }
                }
            }
            let Some(stats) = &self.h.stats else {
                p.note(&FS_705, "no lines about the frames");
                if reproduce {
                    return Err(Stop::Exit(139));
                }
                continue;
            };
            let pair = [2 * f, 2 * f + 1].map(|k| f64::from(at(p, stats, k)));
            let ends = [low, high].map(|v| f64::from(mul32(v, scale)));
            for (what, stat, v) in [("min", pair[0], ends[0]), ("max", pair[1], ends[1])] {
                let line = format!("BRICK_STATS {what} = %f <--> actual {what} = %f\n");
                p.put_out(&doubles(&line, &[stat, v]));
            }
        }
        m.voxels = Some(out);
        Ok(true)
    }
}

/// A frame's scale: 0 where the attribute has none for it.
fn at_scale(p: &mut Process, scales: &[f32], given: bool, f: usize) -> f32 {
    if given { at(p, scales, f) } else { 0.0 }
}
