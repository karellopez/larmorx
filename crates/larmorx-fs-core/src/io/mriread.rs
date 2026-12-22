// SPDX-License-Identifier: Apache-2.0
//! A volume read by its name (§41, §42): `mri_read` (the format after `@`, the frames after `#`,
//! the formats' readers), `MRIreadHeader`, `MRIreadInfo` and `MRIreadType`, and the check for
//! infinite and NaN voxels. FS-249 and FS-255. The readers built so far: MGH and MGZ
//! ([`super::mgh`]), NIfTI files and pairs ([`super::niiread`]), `.npy` ([`super::npy`]) and Bruker
//! studies ([`super::bruker`]); a name of another format is refused with a message of larmorx's own (a folder without `COR-.info` with FreeSurfer's).

use larmorx_core::cscan::strtol10;
use larmorx_core::defects::{FS_249, FS_255};

use super::format::{cstr, ftype, type_to_string};
use crate::maths::Returned;
use crate::mri::{Mri, sizeof, types};
use crate::process::{Process, Stop, codes};

/// FreeSurfer's name buffers (FS-249).
const NAME_BUFFER: usize = 1024;

/// What a name asks for: the file, its format (as FreeSurfer's number) and its frames.
struct Asked {
    file: Vec<u8>,
    kind: i32,
    frames: Option<(i32, i32)>,
}

impl Process {
    fn read_failed_with<T>(&mut self, code: i32, message: &str) -> Option<T> {
        self.error_printf(code, message.as_bytes());
        None
    }

    /// A name with the working directory and `/` before it when it holds no `/` (§41).
    fn with_folder(&mut self, name: &[u8]) -> Vec<u8> {
        if name.contains(&b'/') {
            return name.to_vec();
        }
        let mut full = std::env::current_dir()
            .map(|d| d.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        full.push(b'/');
        full.extend_from_slice(name);
        full
    }

    pub(super) fn note_long(&mut self, name: &[u8]) {
        if name.len() >= NAME_BUFFER {
            self.note(
                &FS_249,
                "a volume's name of 1,024 bytes or more used whole (FreeSurfer writes past its buffers)",
            );
        }
    }

    /// One frame number: the whole piece a number (`strtol`, base 10), its low 32 bits.
    fn frame_number(piece: &[u8]) -> Option<i32> {
        let (v, used) = strtol10(piece);
        (used == piece.len()).then_some(v as i32)
    }

    /// The frames after `#` (§41): `<a>`, `<a>:<b>`; an empty `<a>` is 0.
    fn frame_list(&mut self, text: &[u8]) -> Option<(i32, i32)> {
        let show = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let (a, b) = match text.iter().position(|&c| c == b':') {
            None => {
                let Some(a) = Self::frame_number(text) else {
                    return self.read_failed_with(
                        codes::BAD_PARM,
                        &format!("mri_read(): bad frame ('{}')\n", show(text)),
                    );
                };
                (a, a)
            }
            Some(i) => {
                let (first, last) = (&text[..i], &text[i + 1..]);
                if last.is_empty() {
                    return self.read_failed_with(
                        codes::BAD_PARM,
                        &format!("mri_read(): bad frame specification ('{}')\n", show(text)),
                    );
                }
                let Some(a) = Self::frame_number(first) else {
                    return self.read_failed_with(
                        codes::BAD_PARM,
                        &format!("mri_read(): bad start frame ('{}')\n", show(first)),
                    );
                };
                let Some(b) = Self::frame_number(last) else {
                    return self.read_failed_with(
                        codes::BAD_PARM,
                        &format!("mri_read(): bad end frame ('{}')\n", show(last)),
                    );
                };
                (a, b)
            }
        };
        for v in [a, b] {
            if v < 0 {
                return self.read_failed_with(
                    codes::BAD_PARM,
                    &format!("mri_read(): frame ({v}) is less than zero\n"),
                );
            }
        }
        if a > b {
            return self.read_failed_with(
                codes::BAD_PARM,
                &format!("mri_read(): the start frame ({a}) is greater than the end frame ({b})\n"),
            );
        }
        Some((a, b))
    }

    /// §41: the name's file, format and frames; `None` after its error.
    fn asked(&mut self, name: &[u8], kind: i32) -> Option<Asked> {
        if name.is_empty() {
            return self.read_failed_with(codes::BAD_PARM, "mri_read(): empty fname!\n");
        }
        let full = self.with_folder(name);
        self.note_long(&full);
        let at = full.iter().rposition(|&b| b == b'@');
        let pound = if self.io.strip_pound {
            full.iter().rposition(|&b| b == b'#')
        } else {
            None
        };
        let end = at.into_iter().chain(pound).min().unwrap_or(full.len());
        // the text after a mark, up to the other mark when that comes later
        let after = |mark: Option<usize>, other: Option<usize>| {
            mark.map(|i| {
                let to = other.filter(|&o| o > i).unwrap_or(full.len());
                full[i + 1..to].to_vec()
            })
        };
        let format = after(at, pound);
        let list = after(pound, at);
        let file = full[..end].to_vec();
        let mut kind = kind;
        if let Some(f) = &format {
            kind = self.string_to_type(f);
            if kind == ftype::UNKNOWN {
                return self.read_failed_with(
                    codes::BAD_PARM,
                    &format!(
                        "mri_read(): unknown type '{}'\n",
                        String::from_utf8_lossy(f)
                    ),
                );
            }
        } else if kind == ftype::UNKNOWN {
            kind = self.mri_identify(&file);
            if kind == ftype::UNKNOWN {
                let mut m = b"mri_read(): couldn't determine type of file ".to_vec();
                m.extend_from_slice(&file);
                self.errno = 0;
                self.error_printf(codes::BAD_PARM, &m);
                return None;
            }
        }
        let frames = match list {
            None => None,
            Some(l) => Some(self.frame_list(&l)?),
        };
        Some(Asked { file, kind, frames })
    }

    /// The format's own reader: the volume, or none after its message.
    fn read_format(&mut self, a: &Asked, volume: bool) -> Result<Option<Mri>, Stop> {
        match a.kind {
            ftype::MGH => self.mgh_read(&a.file, volume, -1),
            ftype::BRUKER => self.bruker_read(&a.file, volume),
            ftype::NII => self.nii_read(&a.file, volume),
            ftype::NIFTI1 => self.nifti1_read(&a.file, volume),
            ftype::ANALYZE | ftype::ANALYZE4D => self.analyze_read(&a.file, volume),
            ftype::COR if self.no_cor_info(&a.file) => Ok(None),
            k => {
                let mut m = b"mri_read(): larmorx does not read ".to_vec();
                m.extend_from_slice(type_to_string(k));
                m.extend_from_slice(b" files yet: ");
                m.extend_from_slice(&a.file);
                m.push(b'\n');
                self.error_printf(codes::UNSUPPORTED, &m);
                Ok(None)
            }
        }
    }

    /// A folder taken for a COR volume whose `COR-.info` does not open: the reader's error (§42),
    /// `errno` 0 (observed). The rest of the COR reader is not built yet.
    fn no_cor_info(&mut self, folder: &[u8]) -> bool {
        if !std::fs::metadata(crate::files::path_of(folder)).is_ok_and(|m| m.is_dir()) {
            return false;
        }
        let mut info = folder.to_vec();
        if !info.ends_with(b"/") {
            info.push(b'/');
        }
        info.extend_from_slice(b"COR-.info");
        if super::CFile::open(&info, b"r").is_ok() {
            return false;
        }
        self.errno = 0;
        let mut m = b"corRead(): can't open file ".to_vec();
        m.extend_from_slice(&info);
        self.error_printf(codes::BAD_FILE, &m);
        true
    }

    /// `nan_inf_check(mri)` (§42): whether a float volume holds no infinite and no NaN voxel (the
    /// first found, x outermost, then y, z and the frame, named in the error).
    pub fn nan_inf_check(&mut self, m: &Mri) -> bool {
        let Some(v) = m.voxels.as_deref().filter(|_| m.kind == types::FLOAT) else {
            return true;
        };
        let words = v.as_chunks::<4>().0;
        let finite = |w: &[u8; 4]| u32::from_le_bytes(*w) & 0x7f80_0000 != 0x7f80_0000;
        if words.iter().all(finite) {
            return true;
        }
        let e = |k: usize| m.geom.extent(k).max(0) as usize;
        let (w, h, d) = (e(0), e(1), e(2));
        let place = |x: usize, y: usize, z: usize, f: usize| ((f * d + z) * h + y) * w + x;
        // the first in FreeSurfer's order among the ones that are not finite
        let mut first: Option<(usize, usize, usize, usize)> = None;
        for (i, word) in words.iter().enumerate() {
            if !finite(word) {
                let (x, i) = (i % w, i / w);
                let (y, i) = (i % h, i / h);
                let at = (x, y, i % d, i / d);
                if first.is_none_or(|f| at < f) {
                    first = Some(at);
                }
            }
        }
        let Some((x, y, z, f)) = first else {
            return true;
        };
        let bits = u32::from_le_bytes(words[place(x, y, z, f)]);
        let what = if bits & 0x007f_ffff == 0 {
            "Inf"
        } else {
            "NaN"
        };
        self.errno = 0;
        self.error_printf(
            codes::BAD_PARM,
            format!("nan_inf_check(): {what} at voxel {x}, {y}, {z}, {f}").as_bytes(),
        );
        false
    }

    /// `mri_read(name, type, volume, start_frame, end_frame)` (§41, §42), the frames given by the
    /// name: the volume (its header only without `volume`), or none after its error.
    pub fn mri_read(&mut self, name: &[u8], kind: i32, volume: bool) -> Result<Option<Mri>, Stop> {
        self.read_frames(name, kind, volume, -1)
    }

    /// [`Process::mri_read`], or its frame `frame` when that is not -1 and the name gives none.
    pub(super) fn read_frames(
        &mut self,
        name: &[u8],
        kind: i32,
        volume: bool,
        frame: i32,
    ) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let Some(mut a) = self.asked(name, kind) else {
            return Ok(None);
        };
        if a.frames.is_none() {
            let Some(frames) = self.frame_asked(frame) else {
                return Ok(None);
            };
            a.frames = frames;
        }
        let Some(mut m) = self.read_format(&a, volume)? else {
            return Ok(None);
        };
        m.geom.fname = name.to_vec();
        self.reinit_cache(&mut m.geom)?;
        let Some((first, last)) = a.frames else {
            return Ok(Some(m));
        };
        for (word, f) in [("start", first), ("end", last)] {
            if f >= m.nframes {
                self.errno = 0;
                self.error_printf(
                    codes::BAD_PARM,
                    format!(
                        "mri_read(): {word} frame ({f}) is out of range ({} frames in volume)",
                        m.nframes
                    )
                    .as_bytes(),
                );
                return Ok(None);
            }
        }
        let count = last - first + 1;
        if !volume {
            if m.kind == types::FLOAT {
                self.note(
                    &FS_255,
                    "the check of the voxels skipped for a header read with a frame list (FreeSurfer crashes)",
                );
            }
            let mut out = self.mri_alloc_header(
                m.geom.width,
                m.geom.height,
                m.geom.depth,
                m.kind,
                m.nframes,
            )?;
            if let Returned::Nothing = self.mri_copy_header(&m, Some(&mut out))? {
                return Ok(None);
            }
            out.nframes = count;
            if let Some(f) = &mut out.frames {
                f.truncate(count as usize);
            }
            return Ok(Some(out));
        }
        if first == 0 && last == m.nframes - 1 {
            return Ok(self.nan_inf_check(&m).then_some(m));
        }
        let mut out =
            self.mri_alloc_sequence(m.geom.width, m.geom.height, m.geom.depth, m.kind, count)?;
        self.mri_copy_header(&m, Some(&mut out))?;
        out.nframes = count;
        out.imnr0 = count;
        if matches!(
            m.kind,
            types::UCHAR | types::SHORT | types::USHRT | types::INT | types::LONG | types::FLOAT
        ) && let (Some(from), Some(to)) = (m.voxels.as_deref(), out.voxels.as_deref_mut())
        {
            let frame = (m.vox_per_vol * sizeof(m.kind)) as usize;
            let at = first as usize * frame;
            to.copy_from_slice(&from[at..at + to.len()]);
        }
        Ok(self.nan_inf_check(&m).then_some(out))
    }

    /// `MRIreadHeader(name, type)` (§42). By default an `.mgz`'s scan parameters and tags are taken from its
    /// compressed end where that gives them, so its voxels are neither decoded nor their checksum checked (with
    /// `reproduce` they are, as in FreeSurfer).
    pub fn mri_read_header(&mut self, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
        let name = cstr(name);
        let mut kind = kind;
        let full = self.with_folder(name);
        self.note_long(&full);
        if kind == ftype::UNKNOWN {
            kind = self.mri_identify(&full);
            if kind == ftype::UNKNOWN {
                let mut b = b"ERROR: could not ".to_vec();
                if self.fio_exists(name) {
                    b.extend_from_slice(b"determine type of ");
                    b.extend_from_slice(name);
                } else {
                    b.extend_from_slice(b"find volume ");
                    b.extend_from_slice(name);
                    b.extend_from_slice(b".  Does it exist?");
                }
                b.push(b'\n');
                self.put_out(&b);
                return Ok(None);
            }
        }
        self.mri_read(&full, kind, false)
    }

    /// [`Process::mri_read_header`] of what an MGH file holds before its data: the extent, the type, the
    /// geometry and the degrees of freedom. The scan parameters and the tags, which come after the data,
    /// keep the allocation's values, so nothing but the file's first bytes is read (an `.mgz` gives them
    /// in a tenth of a millisecond, where the parameters need all its data decoded). Every other format's
    /// header is read as [`Process::mri_read_header`] does. larmorx's own; FreeSurfer has no such call.
    pub fn mri_read_header_alone(&mut self, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
        self.io.header_alone = true;
        let m = self.mri_read_header(name, kind);
        self.io.header_alone = false;
        m
    }

    /// Whether a name exists (`stat`; `errno` set when it does not).
    fn fio_exists(&mut self, name: &[u8]) -> bool {
        match std::fs::metadata(crate::files::path_of(name)) {
            Ok(_) => true,
            Err(e) => {
                self.errno = super::errno_of(&e);
                false
            }
        }
    }

    /// `MRIreadInfo(name)` (§42): the header alone.
    pub fn mri_read_info(&mut self, name: &[u8]) -> Result<Option<Mri>, Stop> {
        self.mri_read(name, ftype::UNKNOWN, false)
    }

    /// `MRIreadType(name, type)` (§42) after FreeSurfer's licence check (the caller's): with the
    /// voxels.
    pub fn mri_read_type(&mut self, name: &[u8], kind: i32) -> Result<Option<Mri>, Stop> {
        self.mri_read(name, kind, true)
    }
}
