// SPDX-License-Identifier: Apache-2.0
//! A picture file with its pixels (`specs/freesurfer-io.md` §122, §146, §148): TIFF with every page, JPEG, SGI's `.rgb`, MATLAB's matrix, and
//! what FreeSurfer says of the kinds that it knows by name alone. The maps on a sphere are such files. A `#<n>` at a name's end asks for
//! the pages from `n` on.

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{
    FS_718, FS_719, FS_721, FS_864, FS_868, FS_869, FS_870, FS_872, Notices,
};
use larmorx_core::libtiff::TiffMessages;
use larmorx_fs_core::clib::scan_d;
use larmorx_fs_core::files::path_of;
use larmorx_fs_core::process::{Process, Stop, codes};
use larmorx_io::jpeg;
use larmorx_io::tiff::{self, Tiff, Value, tag};

/// What a pixel holds: the `f32`s of a map, the bytes and colours of a photograph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixel {
    Byte,
    Short,
    Float,
    Double,
    Rgb,
    Complex,
}

impl Pixel {
    fn bytes(self) -> usize {
        match self {
            Pixel::Byte => 1,
            Pixel::Short => 2,
            Pixel::Rgb => 3,
            Pixel::Float => 4,
            Pixel::Double | Pixel::Complex => 8,
        }
    }
}

/// A picture: its frames one after the other, each row after row from the lowest.
#[derive(Clone, Debug)]
pub struct Picture {
    pub cols: usize,
    pub rows: usize,
    pub frames: usize,
    pub pixel: Pixel,
    pub bytes: Vec<u8>,
}

impl Picture {
    fn new(cols: usize, rows: usize, frames: usize, pixel: Pixel) -> Picture {
        Picture {
            cols,
            rows,
            frames,
            pixel,
            bytes: vec![0; cols * rows * frames * pixel.bytes()],
        }
    }

    /// The bytes as numbers of single precision, whatever they are.
    pub fn floats(&self) -> Vec<f32> {
        let whole = self.bytes.as_chunks::<4>().0;
        whole.iter().map(|&b| f32::from_le_bytes(b)).collect()
    }
}

/// A process's two streams as the libraries of pictures write on them.
struct Out<'a>(&'a mut Process);

impl Streams for Out<'_> {
    fn out(&mut self, text: &str) {
        self.0.put_out(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.0.put_err(text.as_bytes());
    }
}

/// A picture's name as FreeSurfer takes it apart: the file, the page a `#` asks for (-1: none), the ending in capitals, which says what the
/// file is (after the name's last point, wherever it is).
fn parts(name: &[u8]) -> (&[u8], i32, Vec<u8>) {
    let after = |c: u8| name.iter().rposition(|&b| b == c);
    let hash = after(b'#');
    let file = &name[..hash.unwrap_or(name.len())];
    let page = hash.and_then(|i| scan_d(&name[i + 1..]).1).unwrap_or(-1);
    let kind = after(b'.').map_or(&[][..], |dot| {
        file.get(dot + 1..).unwrap_or(&name[dot + 1..])
    });
    (file, page, kind.to_ascii_uppercase())
}

/// The picture of a file by the name's ending, every frame of it or those from the page that a `#` asks for on; none after the reader's
/// messages. What only HIPS's reader could read, which FreeSurfer no longer has, is a picture without pixels.
pub fn read(p: &mut Process, name: &[u8]) -> Result<Option<Picture>, Stop> {
    let (name, page, kind) = parts(name);
    match &kind[..] {
        b"TIF" | b"TIFF" | b"SVS" => pages(p, name, page.max(0) as u32),
        b"JPG" | b"JPEG" => photograph(p, name),
        b"RGB" => sgi(p, name),
        b"MAT" => matrix(p, name),
        b"PGM" | b"PPM" | b"PBM" => {
            let t = [&kind.to_ascii_lowercase()[..], b" not supported"].concat();
            p.error_printf(codes::UNSUPPORTED, &t);
            Ok(None)
        }
        _ => {
            if let Err(e) = std::fs::File::open(path_of(name)) {
                p.errno = e.raw_os_error().unwrap_or(2);
                let t = [
                    b"ImageRead(",
                    name,
                    format!(", {page}) failed\n").as_bytes(),
                ]
                .concat();
                p.error_printf(codes::NO_FILE, &t);
                return Ok(None);
            }
            p.put_err(b"error: hips is not supported\nerror: hips is not supported\n");
            if page >= 0 {
                let what = format!(", {page}) - frame out of bounds");
                p.error_printf(
                    codes::BAD_FILE,
                    &[b"ImageFRead(", name, what.as_bytes()].concat(),
                );
                return Ok(None);
            }
            Ok(Some(Picture::new(0, 0, 0, Pixel::Byte)))
        }
    }
}

/// A MATLAB file's first matrix.
fn matrix(p: &mut Process, name: &[u8]) -> Result<Option<Picture>, Stop> {
    let Some(m) = p.matlab_read(name)? else {
        let t = [b"ImageRead(", name, b") failed\n"].concat();
        p.error_printf(codes::NO_FILE, &t);
        return Ok(None);
    };
    let (rows, cols) = (m.rows.max(0) as usize, m.cols.max(0) as usize);
    let complex = m.kind == 2;
    let pixel = if complex {
        p.note(&FS_719, "the matrix's own numbers");
        Pixel::Complex
    } else {
        Pixel::Float
    };
    let mut out = Picture::new(cols, rows, 1, pixel);
    let numbers = out.bytes.as_chunks_mut::<4>().0;
    let parts = if complex { 2 } else { 1 };
    for (k, to) in numbers.iter_mut().enumerate() {
        let (at, part) = (k / parts, k % parts);
        let (r, c) = ((at / cols + 1) as i32, (at % cols + 1) as i32);
        let v = if complex {
            let place = m.complex_place(r, c).unwrap_or(0) as usize + part;
            m.data.get(place).copied().unwrap_or(0.0)
        } else {
            m.at(r, c)
        };
        *to = v.to_le_bytes();
    }
    // (the picture was to be turned over by HIPS's functions)
    for _ in 0..parts {
        p.put_err(b"error: hips is not supported\n");
    }
    Ok(Some(out))
}

fn whole_file(p: &mut Process, name: &[u8]) -> Option<Vec<u8>> {
    match std::fs::File::open(path_of(name)) {
        Ok(mut f) => {
            let mut all = Vec::new();
            // (a folder opens and has nothing to read)
            let _ = std::io::Read::read_to_end(&mut f, &mut all);
            Some(all)
        }
        Err(e) => {
            p.errno = e.raw_os_error().unwrap_or(2);
            None
        }
    }
}

/// A JPEG picture in colours.
fn photograph(p: &mut Process, name: &[u8]) -> Result<Option<Picture>, Stop> {
    let Some(data) = whole_file(p, name) else {
        p.error_exit(
            codes::NO_FILE,
            b"JPEGReadImage:  Input file does not exist\n",
        )?;
        return Ok(None);
    };
    let options = jpeg::Options {
        upstream_defects: p.mode(),
        max_alloc: None,
    };
    let mut notices = Notices::new(p.mode());
    let mut bytes = Vec::new();
    let done = jpeg::decode_rgb(&data, &mut Out(p), options, &mut notices, &mut |row| {
        bytes.extend_from_slice(row);
    });
    for n in notices.into_vec() {
        p.note(n.defect, n.detail);
    }
    let Ok(header) = done else {
        return Err(Stop::Exit(1));
    };
    let (w, h) = (header.image_width as usize, header.image_height as usize);
    let mut out = Picture::new(w, h, 1, Pixel::Rgb);
    let from = bytes.chunks_exact(3 * w.max(1));
    for (to, row) in out.bytes.chunks_exact_mut(3 * w.max(1)).rev().zip(from) {
        to.copy_from_slice(row);
    }
    Ok(Some(out))
}

/// The end of a program over an SGI picture that is none.
fn no_sgi(p: &mut Process, what: &str) -> Stop {
    p.put_err(format!("{what}\n").as_bytes());
    Stop::Exit(1)
}

/// An SGI picture in colours; none when its file does not open.
fn sgi(p: &mut Process, name: &[u8]) -> Result<Option<Picture>, Stop> {
    const HEADER: usize = 176;
    const MAGIC: u16 = 474;
    const TABLES: usize = 512;
    let Some(b) = whole_file(p, name) else {
        if p.mode().reproduce() {
            p.note(&FS_718, "FreeSurfer's crash");
            return Err(Stop::Exit(139));
        }
        p.note(&FS_718, "no picture");
        return Ok(None);
    };
    if b.len() < HEADER {
        return Err(no_sgi(p, "iopen: error on read of image header"));
    }
    let word = |k: usize, big: bool| {
        let two = [b[2 * k], b[2 * k + 1]];
        if big {
            u16::from_be_bytes(two)
        } else {
            u16::from_le_bytes(two)
        }
    };
    let big = word(0, true) == MAGIC;
    let [magic, kind, dims, w, h, planes] = [0, 1, 2, 3, 4, 5].map(|k| word(k, big));
    if magic != MAGIC {
        return Err(no_sgi(
            p,
            &format!("iopen: bad magic in image file {magic:x}"),
        ));
    }
    if planes > 3 {
        let t = [b"Too many color planes in RGBReadImage (", name, b")\n"].concat();
        p.error_printf(codes::BAD_PARM, &t);
        return Ok(None);
    }
    let (w, h) = (usize::from(w), usize::from(h));
    let (packed, size) = (kind >> 8, usize::from(kind & 0xff));
    let tables = h * usize::from(planes);
    let four = |at: usize| -> Option<usize> {
        let c = [
            *b.get(at)?,
            *b.get(at + 1)?,
            *b.get(at + 2)?,
            *b.get(at + 3)?,
        ];
        Some(if big {
            u32::from_be_bytes(c)
        } else {
            u32::from_le_bytes(c)
        } as usize)
    };
    if packed == 1 {
        for (k, what) in ["rowstart", "rowsize"].into_iter().enumerate() {
            if b.len() < TABLES + 4 * tables * (k + 1) {
                return Err(no_sgi(p, &format!("iopen: error on read of {what}")));
            }
        }
        if p.mode().reproduce() {
            p.note(&FS_721, "the tables as the format has them");
        }
    }
    let mut out = Picture::new(w, h, 1, Pixel::Rgb);
    let mut values = vec![0u8; w];
    for y in 0..h {
        for colour in 0..3usize {
            // (a picture of fewer dimensions has one plane, or one row)
            let (row, plane) = match dims {
                1 => (0, 0),
                2 => (y, 0),
                3 => (y, colour),
                _ => return Err(no_sgi(p, "img_seek: weird dim")),
            };
            if row >= h || (dims == 3 && plane >= usize::from(planes)) {
                return Err(no_sgi(p, "img_seek: row number out of range"));
            }
            if packed > 1 {
                return Err(no_sgi(p, "img_seek: weird image type"));
            }
            if !(1..=2).contains(&size) {
                return Err(no_sgi(p, "getrow: weird bpp"));
            }
            let low = |c: &[u8]| c[if big { size - 1 } else { 0 }];
            let cut = "getrow: error on read of row";
            if packed == 0 {
                let at = TABLES + (row * w + plane * w * h) * size;
                let Some(from) = b.get(at..at + w * size) else {
                    return Err(no_sgi(p, cut));
                };
                for (to, c) in values.iter_mut().zip(from.chunks_exact(size)) {
                    *to = low(c);
                }
            } else {
                let k = row + plane * h;
                let at = four(TABLES + 4 * k).unwrap_or(0);
                let n = four(TABLES + 4 * (tables + k)).unwrap_or(0);
                if n != u32::MAX as usize {
                    let Some(from) = at.checked_add(n).and_then(|end| b.get(at..end)) else {
                        return Err(no_sgi(p, cut));
                    };
                    unpack(from, size, &low, &mut values);
                }
            }
            let pixels = out.bytes[3 * w * y..].as_chunks_mut::<3>().0;
            for (to, &v) in pixels.iter_mut().zip(&values) {
                to[colour] = v;
            }
        }
    }
    Ok(Some(out))
}

/// A row of runs: a count and one value, or, with the count's high bit, that many values.
fn unpack(from: &[u8], size: usize, low: &dyn Fn(&[u8]) -> u8, to: &mut [u8]) {
    let mut units = from.chunks_exact(size).map(low);
    let mut to = to.iter_mut();
    while let Some(c) = units.next() {
        let n = usize::from(c & 0x7f);
        if n == 0 {
            return;
        }
        if c & 0x80 != 0 {
            to.by_ref()
                .zip(units.by_ref().take(n))
                .for_each(|(t, v)| *t = v);
        } else if let Some(v) = units.next() {
            to.by_ref().take(n).for_each(|t| *t = v);
        }
    }
}

/// A page's shape: width, height, samples, bits, orientation.
type Page = [u32; 5];

fn page(t: &mut Tiff, s: &mut Out) -> Page {
    let mut of = |k| match t.get_field_defaulted(k, s) {
        Some(Value::U32(v)) => v,
        Some(Value::U16(v)) => v.into(),
        Some(Value::I32(v)) => v as u32,
        _ => 0,
    };
    [
        of(tag::IMAGEWIDTH),
        of(tag::IMAGELENGTH),
        of(tag::SAMPLESPERPIXEL),
        of(tag::BITSPERSAMPLE),
        of(tag::ORIENTATION),
    ]
}

/// Whether a page's colours lie in planes of their own.
fn planes_apart(t: &mut Tiff, s: &mut Out) -> bool {
    matches!(
        t.get_field_defaulted(tag::PLANARCONFIG, s),
        Some(Value::U16(2))
    )
}

/// FS-868: such a page.
fn unknown_planes(p: &mut Process) -> Option<Picture> {
    p.note(&FS_868, "an error (FreeSurfer: by what lies in its memory)");
    p.error_printf(
        codes::UNSUPPORTED,
        b"TiffReadDirectoryInfo():  PLANARCONFIG_SEPARATE unsupported",
    );
    None
}

/// Pages asked for that a TIFF file does not have (FS-864).
fn no_page(
    p: &mut Process,
    name: &[u8],
    [cols, rows]: [usize; 2],
    [first, count]: [u32; 2],
) -> Result<Option<Picture>, Stop> {
    const NO_MEMORY: i32 = 12;
    if !p.mode().reproduce() {
        p.note(&FS_864, "refused");
        let last = i64::from(count) - 1;
        let what = format!("): frames {first} to {last} asked of a file of {count} pages");
        p.error_printf(
            codes::BAD_PARM,
            &[b"TiffReadImage(", name, what.as_bytes()].concat(),
        );
        return Ok(None);
    }
    if first == count {
        p.note(&FS_864, "an image of no page");
        return Ok(Some(Picture::new(cols, rows, 0, Pixel::Float)));
    }
    p.note(
        &FS_864,
        "the program's end where it has no memory for fewer than no pages",
    );
    p.errno = NO_MEMORY;
    let t = format!("ImageAlloc: could not allocate {rows}x{cols} buffer\n");
    p.error_exit(codes::NONE, t.as_bytes())?;
    Err(Stop::Exit(0))
}

/// The pages of a TIFF file from page `first` on, one frame each.
fn pages(p: &mut Process, name: &[u8], first: u32) -> Result<Option<Picture>, Stop> {
    let file = String::from_utf8_lossy(name).into_owned();
    let options = tiff::Options {
        upstream_defects: p.mode(),
        max_alloc: None,
        messages: TiffMessages::default(),
    };
    let place = path_of(name).to_string_lossy().into_owned();
    let open = |s: &mut Out| {
        let t = Tiff::open_named(&place, &file, "r", options, s);
        t.ok().flatten()
    };
    // (the pages are followed twice and the file opened once more before a page is read: what the library says of a page it says each time)
    let mut s = Out(p);
    let Some(mut t) = open(&mut s) else {
        return Ok(None);
    };
    t.number_of_directories(&mut s);
    t.close(&mut s);
    let mut count: u16 = 0;
    if let Some(mut t) = open(&mut s) {
        loop {
            if planes_apart(&mut t, &mut s) {
                t.close(&mut s);
                return Ok(unknown_planes(p));
            }
            count = count.saturating_add(1);
            if count == u16::MAX || !matches!(t.read_directory(&mut s), Ok(true)) {
                break;
            }
        }
        t.close(&mut s);
    }
    if let Some(mut t) = open(&mut s) {
        let shape = (first >= count.into()).then(|| page(&mut t, &mut s));
        t.close(&mut s);
        if let Some([w, h, ..]) = shape {
            return no_page(p, name, [w as usize, h as usize], [first, count.into()]);
        }
    }
    let first = first as u16;
    let mut shapes: Vec<Page> = Vec::new();
    let mut out: Option<Picture> = None;
    let mut place = 0;
    for k in first..count {
        let mut s = Out(p);
        let Some(mut t) = open(&mut s) else {
            break;
        };
        if !matches!(t.set_directory(k, &mut s), Ok(true)) {
            break;
        }
        let own = page(&mut t, &mut s);
        let [w, h, samples, bits, _] = own;
        let other = |q: &Page| q[..2] != own[..2];
        if shapes.iter().any(other) {
            if s.0.mode().reproduce() {
                s.0.note(&FS_869, "its message (FreeSurfer's memory is damaged here)");
            }
            s.out("TiffReadImageDirectory():  pages have different image size. open them individually.");
            return Err(Stop::Exit(1));
        }
        shapes.push(own);
        let picture = match &mut out {
            Some(q) => {
                if own[..4] != shapes[0][..4] {
                    s.0.note(&FS_869, "the page as the first one's shape takes it");
                }
                q
            }
            None => {
                let pixel = match (samples, bits) {
                    (1, 16) => Pixel::Short,
                    (1, 32) => Pixel::Float,
                    (1, 64) => Pixel::Double,
                    (1, _) => Pixel::Byte,
                    (3 | 4, _) => Pixel::Rgb,
                    _ => {
                        t.close(&mut s);
                        let what = format!(
                            "IMAGE: nsamples={samples}, bits_per_sample={bits}.  only grey scale or RGB image is supported"
                        );
                        p.error_exit(codes::BAD_PARM, what.as_bytes())?;
                        return Ok(None);
                    }
                };
                let known = if samples == 1 {
                    matches!(bits, 1 | 8 | 16 | 32 | 64)
                } else {
                    bits == 8
                };
                if !known {
                    if s.0.mode().fix() {
                        t.close(&mut s);
                        p.note(&FS_872, "an error");
                        let what = format!(
                            "): pages of {samples} samples of {bits} bits are not supported"
                        );
                        let what = [b"TiffReadImage(", name, what.as_bytes()].concat();
                        p.error_printf(codes::UNSUPPORTED, &what);
                        return Ok(None);
                    }
                    s.0.note(&FS_872, "the rows as they come");
                }
                {
                    let frames = usize::from(count - first);
                    out.insert(Picture::new(w as usize, h as usize, frames, pixel))
                }
            }
        };
        let size = picture.cols * picture.rows * picture.pixel.bytes();
        let at = if s.0.mode().reproduce() {
            place
        } else {
            size * usize::from(k - first)
        };
        place += (w * h * samples * (bits / 8)) as usize;
        let shape = [w, h, samples, bits, shapes[0][4]];
        let to = picture.bytes.get_mut(at..).unwrap_or_default();
        let whole = if t.tiled() {
            tiles(&mut t, &mut s, shape, to, picture.pixel.bytes());
            Ok(())
        } else {
            strips(&mut t, &mut s, shape, to, picture.pixel.bytes())
        };
        t.close(&mut s);
        whole?;
        for n in tiff::take_closed_notices() {
            p.note(n.defect, n.detail);
        }
    }
    Ok(out)
}

/// A row's bits as a byte each: the high bit first.
fn bits_apart(row: &[u8]) -> Vec<u8> {
    row.iter()
        .flat_map(|b| (0..8).rev().map(move |k| b >> k & 1))
        .collect()
}

/// What a decoded row gives the picture.
fn pixels(line: &[u8], samples: u32, bits: u32) -> std::borrow::Cow<'_, [u8]> {
    match samples {
        1 if bits == 1 => bits_apart(line).into(),
        4 => line
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|q| [q[0], q[1], q[2]])
            .collect(),
        _ => line.into(),
    }
}

/// A page in strips: its first row is the picture's last one, or its first when the page says that it lies lowest.
fn strips(
    t: &mut Tiff,
    s: &mut Out,
    [w, h, samples, bits, orientation]: Page,
    to: &mut [u8],
    size: usize,
) -> Result<(), Stop> {
    s.out(&format!("TiffReadStrippedImage(): read strip image {w} x {h}, nsamples = {samples}, bits_per_sample = {bits}\n"));
    let (w, h) = (w as usize, h as usize);
    let mut line = vec![0u8; (t.scanline_size().max(0) as usize).max(4 * w)];
    let decoded = t.scanline_size().max(0) as usize;
    for r in 0..h {
        let y = match orientation {
            4 => r,
            1 => h - 1 - r,
            o => {
                let m = format!("IMAGE: orientation = {o}. we support only topleft or botleft\n");
                s.0.error_exit(codes::BAD_PARM, m.as_bytes())?;
                return Ok(());
            }
        };
        if !matches!(t.read_scanline(&mut line, r as u32, 0, s), Ok(n) if n > 0) {
            s.0.error_printf(
                codes::BAD_FILE,
                b"TiffReadStrippedImage():  TIFFReadScanline returned error",
            );
            break;
        }
        let row = pixels(&line[..decoded], samples, bits);
        let from = &row[..row.len().min(w * size)];
        if let Some(to) = to
            .get_mut(y * w * size..)
            .and_then(|t| t.get_mut(..from.len()))
        {
            to.copy_from_slice(from);
        }
    }
    Ok(())
}

/// A page in tiles.
fn tiles(
    t: &mut Tiff,
    s: &mut Out,
    [w, h, samples, bits, orientation]: Page,
    to: &mut [u8],
    size: usize,
) {
    let mut of = |k| match t.get_field_defaulted(k, s) {
        Some(Value::U32(v)) => v as usize,
        _ => 0,
    };
    let (tw, tl) = (of(tag::TILEWIDTH), of(tag::TILELENGTH));
    s.out(&format!("TiffReadTiledImage(): read tile images {w} x {h}, tile size {tw} x {tl}, nsamples = {samples}, bits_per_sample = {bits}\n"));
    let room = t.tile_size().max(0) as usize;
    if tw == 0 || tl == 0 || room == 0 {
        let m = format!("TiffReadTiledImage(): tiles of {tw} x {tl} cannot be read");
        s.0.error_printf(codes::BAD_FILE, m.as_bytes());
        return;
    }
    let (w, h) = (w as usize, h as usize);
    let theirs = s.0.mode().reproduce();
    if theirs {
        s.0.note(&FS_870, "FreeSurfer's places");
    }
    let mut cells = vec![0u8; room];
    let row_bytes = room / tl;
    let (across, down) = (w.div_ceil(tw), h.div_ceil(tl));
    for k in 0..across * down {
        let (x0, y0) = (k % across * tw, k / across * tl);
        if !matches!(t.read_tile(&mut cells, x0 as u32, y0 as u32, 0, 0, s), Ok(n) if n >= 0) {
            s.0.error_printf(
                codes::BAD_FILE,
                b"TiffReadTiledImage():  TIFFReadTile returned error",
            );
            return;
        }
        let rows = cells.chunks_exact(row_bytes.max(1)).enumerate();
        if theirs {
            // (a row of tiles is taken for one longer where the tiles end with the picture, and every pixel for one of three bytes)
            let across = w / tw + 1;
            let (x0, y0) = (k % across * tw, k / across * tl);
            let n = tw.min(w - x0) * (samples * (bits / 8)) as usize;
            for (y, row) in rows.map(|(k, row)| (y0 + k, row)).take_while(|q| q.0 < h) {
                let at = ((h - 1 - y) * w + x0) * 3;
                for (to, &v) in to.iter_mut().skip(at).zip(row.iter().take(n)) {
                    *to = v;
                }
            }
            continue;
        }
        for (y, row) in rows.map(|(k, row)| (y0 + k, row)).take_while(|q| q.0 < h) {
            let line = if orientation == 4 { y } else { h - 1 - y };
            let row = pixels(row, samples, bits);
            let from = &row[..(tw.min(w - x0) * size).min(row.len())];
            let at = (line * w + x0) * size;
            if let Some(to) = to.get_mut(at..).and_then(|t| t.get_mut(..from.len())) {
                to.copy_from_slice(from);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects;
    use larmorx_fs_core::Environment;

    use super::*;

    /// An SGI picture of 6 x 4 pixels: whole, or in runs.
    fn picture(runs: bool) -> Vec<u8> {
        let (w, h) = (6u16, 4u16);
        let value = |plane: usize, y: usize, x: usize| (7 * y + 40 * plane + x.min(3)) as u8;
        let mut b = Vec::new();
        for v in [474, if runs { 0x101 } else { 1 }, 3, w, h, 3] {
            b.extend(v.to_be_bytes());
        }
        b.resize(512, 0);
        let rows = (0..3).flat_map(|plane| (0..4).map(move |y| (plane, y)));
        let lines: Vec<Vec<u8>> = rows
            .map(|(plane, y)| {
                let line = (0..6).map(|x| value(plane, y, x));
                if runs {
                    // (three values as they are, the rest one run)
                    let mut l = vec![0x83];
                    l.extend(line.take(3));
                    l.extend([3, value(plane, y, 5), 0]);
                    l
                } else {
                    line.collect()
                }
            })
            .collect();
        if runs {
            let mut at = 512 + 8 * lines.len() as u32;
            for l in &lines {
                b.extend(at.to_be_bytes());
                at += l.len() as u32;
            }
            for l in &lines {
                b.extend((l.len() as u32).to_be_bytes());
            }
        }
        b.extend(lines.concat());
        b
    }

    #[test]
    fn pictures_whole_in_runs_and_cut() {
        let folder = tempfile::tempdir().expect("a folder");
        let sink = || Box::new(std::io::sink());
        let mut p = Process::new(Environment::new(), UpstreamDefects::Fix, sink(), sink());
        let mut read = |bytes: &[u8], name: &str| {
            let file = folder.path().join(name);
            std::fs::write(&file, bytes).expect("a picture");
            let name = larmorx_fs_core::env::os_bytes(file.as_os_str());
            super::read(&mut p, &name)
        };
        let whole = read(&picture(false), "a.rgb")
            .expect("a picture")
            .expect("a picture");
        assert_eq!((whole.cols, whole.rows, whole.frames), (6, 4, 1));
        assert_eq!(whole.pixel, Pixel::Rgb);
        // (row 1, column 4: red, green and blue)
        assert_eq!(whole.bytes[3 * 10..][..3], [10, 50, 90]);
        let runs = read(&picture(true), "b.rgb")
            .expect("a picture")
            .expect("a picture");
        assert_eq!(runs.bytes, whole.bytes);
        let cut = &picture(false)[..530];
        assert!(matches!(read(cut, "c.rgb"), Err(Stop::Exit(1))));
        assert!(read(b"", "d.pgm").expect("no end").is_none());
    }
}
