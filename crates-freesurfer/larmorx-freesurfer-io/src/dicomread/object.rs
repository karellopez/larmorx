// SPDX-License-Identifier: LicenseRef-FreeSurfer
// Part of larmorx-freesurfer (FreeSurfer's licence; see crates-freesurfer/LICENSE). Copyright
// 2026 Karel Lopez Vilaret.
//! A DICOM file's elements as the loaders ask for them: `GetElementFromFile`, `GetString`,
//! `GetUSFromString`, `GetDoubleFromString`, `dcmGetSeriesNo`, `dcmGetNRows`, `dcmGetNCols`,
//! `dcmGetVolRes`, `dcmImageDirCos`, `dcmImagePosition` (`utils/DICOMRead.cpp`).
//!
//! FreeSurfer opens and parses the file again for every element; the port keeps the last file's
//! object ([`Reader`]) and asks it: the same answers and conditions.

use std::io::Write;
use std::path::Path;

use larmorx_freesurfer_core::cscan::{Bytes, Scanf};
use larmorx_freesurfer_core::cstd::{atof, atoi};
use larmorx_freesurfer_core::globals::Globals;
use larmorx_freesurfer_core::log::Fatal;
use larmorx_freesurfer_core::run::Environment;
use larmorx_freesurfer_core::sse;
use larmorx_io::dicom::element::{get_element, get_element_value};
use larmorx_io::dicom::{DcmObject, Vr, cond, make_tag};

use crate::dicom_probe::{self, FsDialect, Room, Std, room_of};

/// An element's value: the bytes CTN leaves at the start of the buffer (a text's are followed by
/// zeros), its representation.
#[derive(Clone, Debug)]
pub struct Value {
    pub vr: Option<Vr>,
    pub bytes: Vec<u8>,
    pub multiplicity: u64,
}

impl Value {
    /// `d.string` as a C string.
    pub fn text(&self) -> &[u8] {
        c_text(&self.bytes)
    }

    /// `*(d.us)`: the first two bytes.
    pub fn us(&self) -> u16 {
        let at = |i: usize| self.bytes.get(i).copied().unwrap_or(0);
        u16::from_le_bytes([at(0), at(1)])
    }

    /// `d.fd[k]`, whatever the element holds: the room behind its value is zeroed.
    pub fn fd(&self, k: usize) -> f64 {
        let mut b = [0; 8];
        for (to, from) in b.iter_mut().zip(self.bytes.iter().skip(8 * k)) {
            *to = *from;
        }
        f64::from_le_bytes(b)
    }
}

/// The bytes before the first zero.
pub fn c_text(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())]
}

/// `sscanf(s, "%f", ...)` or more of them separated by blanks: each number read replaces its
/// setting, up to the first that does not scan; how many.
pub fn scan_floats(g: &mut Globals, s: &[u8], to: &mut [f32]) -> usize {
    let mut b = Bytes::new(s);
    let mut sc = Scanf::new(&mut b);
    for (k, x) in to.iter_mut().enumerate() {
        if k > 0 {
            sc.text(&mut g.errno, b" ");
        }
        let Some(v) = sc.f(&mut g.errno, true) else {
            return k;
        };
        *x = v;
    }
    to.len()
}

/// The loaders' view of the run: its streams, environment and folder, and the last file's object.
pub struct Reader<'a, 'b> {
    pub g: &'a mut Globals,
    pub out: &'a mut dyn Write,
    pub err: &'a mut dyn Write,
    pub env: &'b Environment,
    pub dir: Option<&'b Path>,
    /// The object of the last file asked, under its name.
    object: Option<(String, Option<DcmObject>)>,
    /// `IsSiemensDICOM`'s last answer and what it printed, under the file's name.
    siemens: Option<(String, bool, Vec<u8>, Vec<u8>)>,
    pub(super) protocol: super::ascii::Protocol,
}

impl<'a, 'b> Reader<'a, 'b> {
    pub fn new(
        g: &'a mut Globals,
        out: &'a mut dyn Write,
        err: &'a mut dyn Write,
        env: &'b Environment,
        dir: Option<&'b Path>,
    ) -> Self {
        Reader {
            g,
            out,
            err,
            env,
            dir,
            object: None,
            siemens: None,
            protocol: super::ascii::Protocol::default(),
        }
    }

    /// `getenv(name)` as text.
    pub fn var(&self, name: &str) -> Option<String> {
        self.env.get(name).map(|v| v.to_string_lossy().into_owned())
    }

    /// A line on standard output.
    pub fn say(&mut self, line: &str) {
        let _ = writeln!(self.out, "{line}");
    }

    /// A line on standard error.
    pub fn report(&mut self, line: &str) {
        let _ = writeln!(self.err, "{line}");
    }

    /// `IsSiemensDICOM(file)`; asked again for the same file, its messages again.
    pub fn is_siemens(&mut self, file: &str) -> Result<bool, Fatal> {
        if let Some((name, yes, out, err)) = &self.siemens
            && name == file
        {
            let _ = self.out.write_all(out);
            let _ = self.err.write_all(err);
            return Ok(*yes);
        }
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let yes =
            dicom_probe::is_siemens_dicom(self.g, self.dir, self.env, &mut out, &mut err, file)?
                != 0;
        let _ = self.out.write_all(&out);
        let _ = self.err.write_all(&err);
        self.siemens = Some((file.to_owned(), yes, out, err));
        Ok(yes)
    }

    /// `GetObjectFromFile(file, 0)`, kept until another file is asked for; whether it opened.
    pub fn open(&mut self, file: &str) -> Result<bool, Fatal> {
        if self.object.as_ref().is_some_and(|(n, _)| n == file) {
            return Ok(self.object.as_ref().is_some_and(|(_, o)| o.is_some()));
        }
        self.close();
        let mut s = Std {
            out: &mut *self.out,
            err: &mut *self.err,
        };
        let o = dicom_probe::object_from_file(self.g, self.dir, self.env, &mut s, file)?;
        let opened = o.is_some();
        self.object = Some((file.to_owned(), o));
        Ok(opened)
    }

    /// The object kept closed (`DCM_CloseObject`), CTN's condition stack emptied.
    pub fn close(&mut self) {
        if let Some((_, mut o)) = self.object.take() {
            let mut s = Std {
                out: &mut *self.out,
                err: &mut *self.err,
            };
            dicom_probe::close(self.g, &mut s, &mut o);
            self.g.dicom.stack.pop(true);
        }
    }

    /// `DCM_GetElement`, `AllocElementData` and `DCM_GetElementValue` on the open file: the
    /// element's value, `None` when it is missing or does not read.
    pub fn value(&mut self, group: u16, element: u16) -> Option<Value> {
        let object = self.object.as_ref().and_then(|(_, o)| o.as_ref());
        let mut s = Std {
            out: &mut *self.out,
            err: &mut *self.err,
        };
        let stack = &mut self.g.dicom.stack;
        let notices = &mut self.g.notices;
        let e = get_element(
            object,
            make_tag(group, element),
            &FsDialect,
            stack,
            &mut s,
            notices,
        )
        .ok()?;
        let vr = e.vr();
        match vr.map(|v| room_of(v, e.multiplicity)) {
            Some(Room::Sequence) => {
                let _ = s
                    .err
                    .write_all(b"Element is of type dcm_sq, not supported\n");
            }
            Some(Room::Unhandled) | None => {
                let _ = writeln!(s.err, "AllocElementData: {} unrecognized", e.representation);
            }
            _ => {}
        }
        let v = get_element_value(object, &e, &mut 0, &FsDialect, stack, &mut s, notices);
        (v.cond == cond::DCM_NORMAL).then_some(Value {
            vr,
            bytes: v.data,
            multiplicity: e.multiplicity,
        })
    }

    /// `FreeElementData`: a line (without its end) on standard error for a representation it does not
    /// know, among them `UN`, which some archives give every element.
    pub fn release(&mut self, v: &Value) {
        if let Some(vr) = v.vr {
            let mut s = Std {
                out: &mut *self.out,
                err: &mut *self.err,
            };
            dicom_probe::free_element_data(&mut s, vr);
        }
    }

    /// The value of an element FreeSurfer does not ask for here: no message, no condition.
    pub fn quiet(&mut self, group: u16, element: u16) -> Option<Value> {
        let (_, o) = self.object.as_ref()?;
        let tag = make_tag(group, element);
        let item = o
            .as_ref()?
            .groups
            .iter()
            .find(|g| g.group == group)?
            .elements
            .iter()
            .find(|e| e.tag == tag)?;
        match &item.data {
            larmorx_io::dicom::Data::Bytes(b) => Some(Value {
                vr: Some(item.representation),
                bytes: b.clone(),
                multiplicity: item.multiplicity,
            }),
            _ => None,
        }
    }

    /// `f` with its standard output kept in `to`.
    pub fn captured<T>(&mut self, to: &mut Vec<u8>, f: impl FnOnce(&mut Reader) -> T) -> T {
        let mut inner = Reader {
            g: &mut *self.g,
            out: to,
            err: &mut *self.err,
            env: self.env,
            dir: self.dir,
            object: self.object.take(),
            siemens: self.siemens.take(),
            protocol: std::mem::take(&mut self.protocol),
        };
        let v = f(&mut inner);
        let (object, siemens, protocol) = (inner.object, inner.siemens, inner.protocol);
        self.object = object;
        self.siemens = siemens;
        self.protocol = protocol;
        v
    }

    /// `GetElementFromFile(file, group, element)`: the program ends (status 1) when the file does
    /// not open; the condition stack is emptied after an element that reads.
    pub fn element(
        &mut self,
        file: &str,
        group: u16,
        element: u16,
    ) -> Result<Option<Value>, Fatal> {
        if !self.open(file)? {
            return Err(Fatal::Exit(1));
        }
        let v = self.value(group, element);
        if v.is_some() {
            self.g.dicom.stack.pop(true);
        }
        Ok(v)
    }

    /// `GetString` on the open file: the text and whether the element read (`unknown` without it).
    pub fn string(&mut self, group: u16, element: u16) -> (Vec<u8>, bool) {
        match self.value(group, element) {
            Some(v) => (v.text().to_vec(), true),
            None => (b"unknown".to_vec(), false),
        }
    }

    /// `GetUSFromString`: `(unsigned short) atoi`; `None` without the element.
    pub fn us_from_string(&mut self, group: u16, element: u16) -> Option<u16> {
        self.value(group, element).map(|v| atoi(v.text()) as u16)
    }

    /// `GetDoubleFromString`: `atof`; `None` without the element.
    pub fn double_from_string(&mut self, group: u16, element: u16) -> Option<f64> {
        self.value(group, element).map(|v| atof(v.text()))
    }

    /// `dcmGetSeriesNo`: (0020,0011), or -1.
    pub fn series_no(&mut self, file: &str) -> Result<i32, Fatal> {
        let Some(v) = self.element(file, 0x20, 0x11)? else {
            return Ok(-1);
        };
        self.release(&v);
        // (`sscanf("%d")` of a value that is no number leaves the memory it had)
        Ok(larmorx_core::cscan::sscanf_i32(v.text()).unwrap_or(0))
    }

    /// `dcmGetNRows`, `dcmGetNCols`: (0028,0010), (0028,0011), or -1.
    pub fn rows_and_columns(&mut self, file: &str, rows: bool) -> Result<i32, Fatal> {
        let Some(v) = self.element(file, 0x28, if rows { 0x10 } else { 0x11 })? else {
            return Ok(-1);
        };
        if rows && v.vr != Some(Vr::Us) {
            self.say(&format!("bad element for {file}"));
        }
        self.release(&v);
        Ok(i32::from(v.us()))
    }

    /// The numbers of a text element with `n - 1` backslashes: how many read, 0 without it.
    fn backslashed<const N: usize>(
        &mut self,
        file: &str,
        group: u16,
        element: u16,
        to: &mut [f32; N],
    ) -> Result<usize, Fatal> {
        let Some(v) = self.element(file, group, element)? else {
            return Ok(0);
        };
        let mut s = v.text().to_vec();
        let mut n = 0;
        for b in &mut s {
            if *b == b'\\' {
                *b = b' ';
                n += 1;
            }
        }
        if n != N - 1 {
            return Ok(0);
        }
        let read = scan_floats(self.g, &s, to);
        self.release(&v);
        // (all of them put right, whatever read: not 0)
        Ok(read.max(1))
    }

    /// `dcmImageDirCos(file, ...)`: the unit directions of the columns and of the rows in RAS
    /// (0020,0037); how many of the 6 numbers read (the others are what they were).
    pub fn image_dir_cos(&mut self, file: &str, v: &mut [f32; 6]) -> Result<usize, Fatal> {
        let read = self.backslashed(file, 0x20, 0x37, v)?;
        if read == 0 {
            return Ok(0);
        }
        for d in v.as_chunks_mut::<3>().0 {
            let rms = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            d[0] = sse::div(d[0], -rms);
            d[1] = sse::div(d[1], -rms);
            d[2] = sse::div(d[2], rms);
        }
        Ok(read)
    }

    /// `dcmImagePosition(file, ...)`: the first voxel's place in RAS (0020,0032); how many of the 3 numbers
    /// read.
    pub fn image_position(&mut self, file: &str, p: &mut [f32; 3]) -> Result<usize, Fatal> {
        let read = self.backslashed(file, 0x20, 0x32, p)?;
        if read == 0 {
            return Ok(0);
        }
        // (a product, not a negation: the sign of a NaN stays)
        const TURNED: f64 = -1.0;
        p[0] = (f64::from(p[0]) * TURNED) as f32;
        p[1] = (f64::from(p[1]) * TURNED) as f32;
        Ok(read)
    }

    /// `dcmGetVolRes(file, ...)`: the columns', rows' and slices' distances: (0028,0030), then the
    /// first of the two slice elements that is there and not 0; whether they read.
    pub fn vol_res(&mut self, file: &str, res: &mut [f32; 3]) -> Result<bool, Fatal> {
        let Some(v) = self.element(file, 0x28, 0x30)? else {
            return Ok(false);
        };
        let mut s = v.text().to_vec();
        let Some(k) = s.iter().position(|&b| b == b'\\') else {
            return Ok(false);
        };
        s[k] = b' ';
        scan_floats(self.g, &s, &mut res[..2]);
        self.release(&v);
        if self.g.dicom.reader.auto_slice_tag {
            self.say("Automatically determining SliceResElTag");
            match self.element(file, 0x18, 0x23)? {
                Some(v) => {
                    self.g.dicom.reader.slice_tags[0] = if v.text() == b"3D" { 0x50 } else { 0x88 };
                }
                None => {
                    self.say("Tag 18,23 is null, cannot automatically determine SliceResElTag");
                }
            }
            let [a, b] = self.g.dicom.reader.slice_tags;
            self.say(&format!("SliceResElTag order is {a:x} then {b:x}"));
        }
        for (k, tag) in self.g.dicom.reader.slice_tags.into_iter().enumerate() {
            let Some(v) = self.element(file, 0x18, tag)? else {
                continue;
            };
            scan_floats(self.g, v.text(), &mut res[2..]);
            // (the first one's is kept when its value is)
            if k == 1 || res[2] == 0.0 {
                self.release(&v);
            }
            if res[2] != 0.0 {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
