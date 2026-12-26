// SPDX-License-Identifier: Apache-2.0
//! Volumes of the formats that the library's [`larmorx_fs_core::io`] does not read: AFNI datasets, GDF volumes, NRRD and
//! MINC 1 files, GIFTI files as volumes (`specs/freesurfer-io.md` §107, §118, §126, §128; `specs/freesurfer-surfio.md`
//! §107 to §110). The programs read and write through [`AnyFormat`], which gives every other format to the library.

mod afni;
mod gdf;
pub mod ge_roi;
mod gifti;
mod minc;
mod nrrd;

pub(crate) use gifti::write_surface;
use larmorx_fs_core::io::ftype;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::process::codes;
use larmorx_fs_core::{Process, Stop};

/// The library's functions that read a volume, for every format there is.
pub trait AnyFormat {
    /// `mri_read(name, type, volume)`; `crop`: the voxels of a GDF volume outside its header's box made 0.
    fn read_cropped(
        &mut self,
        name: &[u8],
        kind: i32,
        volume: bool,
        crop: bool,
    ) -> Result<Option<Mri>, Stop>;
    /// `MRIwriteType(volume, name, type)`: the status.
    fn write_volume(&mut self, m: &mut Mri, name: &[u8], kind: i32) -> Result<i32, Stop>;
    /// `MRIwrite(volume, name)`: the status.
    fn write_named(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop>;
    /// `MRIreadHeader(name, type)`.
    fn read_header(&mut self, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop>;
    /// `mri_read(name, type, volume)`.
    fn read_volume(&mut self, name: &[u8], kind: i32, volume: bool) -> Result<Option<Mri>, Stop> {
        self.read_cropped(name, kind, volume, false)
    }
    /// `MRIreadInfo(name)`.
    fn read_info(&mut self, name: &[u8]) -> Result<Option<Mri>, Stop> {
        self.read_volume(name, ftype::UNKNOWN, false)
    }
}

/// What a name asks for: its file, the text after `@` and the text after `#` (§41).
struct Name<'a> {
    file: &'a [u8],
    format: Option<&'a [u8]>,
    frames: Option<&'a [u8]>,
}

fn parts(name: &[u8]) -> Name<'_> {
    let find = |c: u8| name.iter().rposition(|&b| b == c);
    let (at, pound) = (find(b'@'), find(b'#'));
    let end = at.into_iter().chain(pound).min().unwrap_or(name.len());
    let after = |mark: Option<usize>, other: Option<usize>| {
        mark.map(|i| &name[i + 1..other.filter(|&o| o > i).unwrap_or(name.len())])
    };
    Name {
        file: &name[..end],
        format: after(at, pound),
        frames: after(pound, at),
    }
}

impl AnyFormat for Process {
    fn read_cropped(
        &mut self,
        name: &[u8],
        kind: i32,
        volume: bool,
        crop: bool,
    ) -> Result<Option<Mri>, Stop> {
        let asked = parts(name);
        let ours = |kind: i32| {
            matches!(
                kind,
                ftype::BRIK | ftype::GDF | ftype::NRRD | ftype::GIFTI | ftype::MINC
            )
        };
        let mut kind_of = kind;
        if let Some(format) = asked.format {
            kind_of = self.string_to_type(format);
        } else if kind == ftype::UNKNOWN && !name.is_empty() {
            // (the library looks at the file itself when the format is none of these)
            kind_of = match looks_like(asked.file) {
                true => self.mri_identify(asked.file),
                false => ftype::UNKNOWN,
            };
        }
        if !ours(kind_of) {
            return self.mri_read(name, kind, volume);
        }
        let frames = match asked.frames {
            Some(text) => match frame_list(self, text) {
                Some(frames) => Some(frames),
                None => return Ok(None),
            },
            None => None,
        };
        let file = whole_name(asked.file);
        let read = match kind_of {
            ftype::BRIK => afni::read(self, &file, volume)?,
            ftype::GDF => gdf::read(self, &file, volume, crop)?,
            ftype::GIFTI => gifti::read(self, &file, volume)?,
            ftype::MINC => minc::read(self, &file, volume)?,
            _ => nrrd::read(self, &file)?,
        };
        let Some(mut m) = read else {
            return Ok(None);
        };
        m.geom.fname = name.to_vec();
        self.reinit_cache(&mut m.geom)?;
        match frames {
            None => Ok(Some(m)),
            Some(frames) => some_frames(self, m, frames, volume),
        }
    }

    fn read_header(&mut self, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
        let kind_of = match kind {
            ftype::UNKNOWN if looks_like(name) => self.mri_identify(&whole_name(name)),
            _ => kind,
        };
        match kind_of {
            ftype::BRIK | ftype::GDF | ftype::NRRD | ftype::GIFTI | ftype::MINC => {
                self.read_volume(&whole_name(name), kind_of, false)
            }
            _ => self.mri_read_header(name, kind),
        }
    }

    fn write_volume(&mut self, m: &mut Mri, name: &[u8], kind: i32) -> Result<i32, Stop> {
        // (a folder of this name is refused before the format is looked at)
        let there = std::fs::metadata(larmorx_fs_core::files::path_of(name));
        let folder = there.as_ref().is_ok_and(std::fs::Metadata::is_dir);
        if let Err(e) = &there {
            self.errno = larmorx_fs_core::io::errno_of(e);
        }
        match kind {
            ftype::GDF if !folder => Ok(gdf::write(self, m, name)),
            ftype::GIFTI if !folder => gifti::write(self, m, name),
            ftype::MINC if !folder => minc::write(self, m, &whole_name(name)),
            ftype::BRIK if !folder => {
                refuse::<()>(self, codes::UNSUPPORTED, b"AFNI BRIK write unsupported");
                Ok(codes::UNSUPPORTED)
            }
            ftype::NRRD if !folder => {
                // (with the `errno` of a name that is new)
                self.error_printf(
                    codes::UNSUPPORTED,
                    b"mriNrrdWrite(): Nrrd output not supported!",
                );
                Ok(codes::UNSUPPORTED)
            }
            _ => self.mri_write_type(m, name, kind, -1),
        }
    }

    fn write_named(&mut self, m: &mut Mri, name: &[u8]) -> Result<i32, Stop> {
        if looks_like(name) {
            let kind = self.mri_identify(name);
            if matches!(
                kind,
                ftype::BRIK | ftype::GDF | ftype::NRRD | ftype::GIFTI | ftype::MINC
            ) {
                return self.write_volume(m, name, kind);
            }
        }
        self.mri_write(m, name, -1)
    }
}

/// Whether a file can be of one of these formats: by its extension, or its first bytes (a NRRD file of another name).
fn looks_like(name: &[u8]) -> bool {
    let end = name.rsplit(|&b| b == b'.').next().unwrap_or_default();
    let end = end.to_ascii_lowercase();
    let known: [&[u8]; 7] = [b"brik", b"head", b"gdf", b"nrrd", b"nhdr", b"mnc", b"gii"];
    if known.contains(&&end[..]) {
        return true;
    }
    let mut first = [0; 4];
    let read = std::fs::File::open(larmorx_fs_core::files::path_of(name));
    let read = read.and_then(|mut f| std::io::Read::read_exact(&mut f, &mut first));
    read.is_ok() && (&first == b"NRRD" || &first == b"GDF " || first.starts_with(b"CDF"))
}

/// A name with the working folder before it when it holds no `/` (§41).
fn whole_name(name: &[u8]) -> Vec<u8> {
    if larmorx_fs_core::files::has_folder(name) {
        return name.to_vec();
    }
    let folder = std::env::current_dir().unwrap_or_default();
    let folder = folder.to_string_lossy();
    [folder.as_bytes(), b"/", name].concat()
}

/// An error without `errno`'s line, and no volume.
fn refuse<T>(p: &mut Process, code: i32, text: &[u8]) -> Option<T> {
    p.errno = 0;
    p.error_printf(code, text);
    None
}

/// The frames after `#`: `<a>` or `<a>:<b>` (§41).
fn frame_list(p: &mut Process, text: &[u8]) -> Option<[i32; 2]> {
    let shown = String::from_utf8_lossy(text).into_owned();
    let mut bad = |what: &str, piece: &[u8]| {
        let piece = String::from_utf8_lossy(piece);
        p.error_printf(
            codes::BAD_PARM,
            format!("mri_read(): bad {what} ('{piece}')\n").as_bytes(),
        );
        None::<[i32; 2]>
    };
    let number = |piece: &[u8]| {
        let (v, used) = larmorx_core::cscan::strtol10(piece);
        (used == piece.len()).then_some(v as i32)
    };
    let (a, b) = match text.iter().position(|&c| c == b':') {
        None => match number(text) {
            Some(a) => (a, a),
            None => return bad("frame", text),
        },
        Some(i) => {
            let (first, last) = (&text[..i], &text[i + 1..]);
            if last.is_empty() {
                return bad("frame specification", shown.as_bytes());
            }
            let Some(a) = number(first) else {
                return bad("start frame", first);
            };
            let Some(b) = number(last) else {
                return bad("end frame", last);
            };
            (a, b)
        }
    };
    for v in [a, b] {
        if v < 0 {
            let text = format!("mri_read(): frame ({v}) is less than zero\n");
            p.error_printf(codes::BAD_PARM, text.as_bytes());
            return None;
        }
    }
    if a > b {
        let text =
            format!("mri_read(): the start frame ({a}) is greater than the end frame ({b})\n");
        p.error_printf(codes::BAD_PARM, text.as_bytes());
        return None;
    }
    Some([a, b])
}

/// Some frames of a volume (§42).
fn some_frames(
    p: &mut Process,
    m: Mri,
    [first, last]: [i32; 2],
    volume: bool,
) -> Result<Option<Mri>, Stop> {
    for (word, f) in [("start", first), ("end", last)] {
        if f >= m.nframes {
            let text = format!(
                "mri_read(): {word} frame ({f}) is out of range ({} frames in volume)",
                m.nframes
            );
            return Ok(refuse(p, codes::BAD_PARM, text.as_bytes()));
        }
    }
    let count = last - first + 1;
    let g = &m.geom;
    let (w, h, d) = (g.width, g.height, g.depth);
    if !volume {
        let mut out = p.mri_alloc_header(w, h, d, m.kind, m.nframes)?;
        p.mri_copy_header(&m, Some(&mut out))?;
        out.nframes = count;
        if let Some(f) = &mut out.frames {
            f.truncate(count as usize);
        }
        return Ok(Some(out));
    }
    if first == 0 && last == m.nframes - 1 {
        return Ok(p.nan_inf_check(&m).then_some(m));
    }
    let mut out = p.mri_alloc_sequence(w, h, d, m.kind, count)?;
    p.mri_copy_header(&m, Some(&mut out))?;
    (out.nframes, out.imnr0) = (count, count);
    if let (Some(from), Some(to)) = (m.voxels.as_deref(), out.voxels.as_deref_mut()) {
        let at = first as usize * (m.vox_per_vol * m.bytes_per_vox) as usize;
        to.copy_from_slice(&from[at..at + to.len()]);
    }
    Ok(p.nan_inf_check(&m).then_some(out))
}

/// The start and end of each axis and the field of view, from half of each side (double, stored as a float).
fn field_of_view(m: &mut Mri, half: impl Fn(i32, f32) -> f32) {
    let g = &m.geom;
    m.xend = half(g.width, g.xsize);
    m.yend = half(g.height, g.ysize);
    m.zend = half(g.depth, g.zsize);
    (m.xstart, m.ystart, m.zstart) = (-m.xend, -m.yend, -m.zend);
    let wide = [m.xend - m.xstart, m.yend - m.ystart, m.zend - m.zstart];
    m.fov = wide[0];
    for v in &wide[1..] {
        if *v > m.fov {
            m.fov = *v;
        }
    }
}

/// A volume with its voxels, or its header alone.
fn volume_or_header(
    p: &mut Process,
    [w, h, d]: [i32; 3],
    frames: i32,
    kind: i32,
    volume: bool,
) -> Result<Mri, Stop> {
    match volume {
        true => p.mri_alloc_sequence(w, h, d, kind, frames),
        false => p.mri_alloc_header(w, h, d, kind, frames),
    }
}

/// The name of a type of voxels as the messages of these readers count its bytes.
fn bytes_of(kind: i32) -> usize {
    match kind {
        types::UCHAR => 1,
        types::SHORT | types::USHRT => 2,
        types::LONG => 8,
        _ => 4,
    }
}
