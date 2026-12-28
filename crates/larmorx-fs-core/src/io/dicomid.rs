// SPDX-License-Identifier: Apache-2.0
//! The DICOM format probe (§32): `IsDICOM` with its kept answer, `IsSiemensDICOM`, and the DICOM
//! reader's process-wide condition stack, on the main package's port of CTN 3.0.6
//! (`larmorx_io::dicom`) with FreeSurfer's two changes ([`FreeSurferCtn`]). FS-227 and FS-228:
//! both modes read a numeric Manufacturer that holds more than one number as text, and answer 0
//! where FreeSurfer crashes.

use larmorx_core::cfmt::Streams;
use larmorx_core::defects::{FS_221, FS_227, FS_228, Notices};
use larmorx_io::dicom::cond::{
    DCM_ELEMENTLENGTHERROR, DCM_ELEMENTOUTOFORDER, DCM_FILEACCESSERROR, DCM_FILEOPENFAILED,
    DCM_ILLEGALOPTION, DCM_NORMAL, DCM_OBJECTCREATEFAILED,
};
use larmorx_io::dicom::{
    self, CondStack, Condition, DcmObject, Dialect, Element, Vr, make_tag, opt,
};

use super::cstream::CFile;
use crate::files::path_of;
use crate::process::Process;

/// The Manufacturer element (0008,0070).
const MANUFACTURER: dicom::Tag = make_tag(0x0008, 0x0070);

/// CTN as FreeSurfer's copy changes it (§32): the 4-byte integers of big-endian data swapped in
/// 2-byte pairs (FS-94, corrected by default inside the port).
#[derive(Clone, Copy, Debug, Default)]
pub struct FreeSurferCtn;

impl Dialect for FreeSurferCtn {
    fn message(&self, c: Condition) -> Option<&'static [u8]> {
        if c == DCM_ELEMENTLENGTHERROR {
            // FreeSurfer's longer text: 36 blanks after "of" (observed through the open probe)
            return Some(ELEMENT_LENGTH_TEXT);
        }
        dicom::cond::ctn_message(c)
    }
    fn swap_4byte_in_pairs(&self) -> bool {
        true
    }
}

/// FreeSurfer's text of CTN's "Data Element ... longer" condition (§32).
const ELEMENT_LENGTH_TEXT: &[u8] = b"DCM Data Element (%04x %04x) longer (%ld) than remaining length (%ld) of                                    data in stream or file in %s";

/// fs.io's process-wide state.
#[derive(Debug)]
pub struct IoState {
    /// The frame the readers of values were told to read (`MRISsetReadFrame`).
    pub(crate) values_frame: Option<i32>,
    /// A header read stops before the data: neither scan parameters nor tags
    /// ([`Process::mri_read_header_alone`](crate::Process::mri_read_header_alone)).
    pub(super) header_alone: bool,
    /// The threads a compressed volume is written on ([`Process::set_io_threads`](crate::Process::set_io_threads)).
    pub(crate) threads: usize,
    /// §134: a voxel that is not finite was named, once in the process.
    pub(super) nan_said: bool,
    /// §142: a morph's grid too narrow for threads was named, once in the process.
    pub(super) morph_said: bool,
    /// `N_Zero_Pad_Input` and `N_Zero_Pad_Output` (§101, §102): -1 at the start.
    pub(super) zero_pad_input: i32,
    pub(super) zero_pad_output: i32,
    /// `MRIIO_Strip_Pound` (§26): on at the start.
    pub(crate) strip_pound: bool,
    /// §32: the last name `IsDICOM` was asked and its answer.
    pub(crate) dicom_kept: Option<(Vec<u8>, i32)>,
    /// The DICOM reader's condition stack (process-wide in CTN).
    pub(crate) ctn: CondStack,
}

impl Default for IoState {
    fn default() -> Self {
        IoState {
            header_alone: false,
            values_frame: None,
            threads: 1,
            nan_said: false,
            morph_said: false,
            zero_pad_input: -1,
            zero_pad_output: -1,
            strip_pound: true,
            dicom_kept: None,
            ctn: CondStack::new(),
        }
    }
}

/// CTN's output gathered, then passed to the program's streams in order.
#[derive(Default)]
struct Captured {
    out: Vec<u8>,
    err: Vec<u8>,
}

impl Streams for Captured {
    fn out(&mut self, text: &str) {
        self.out.extend_from_slice(text.as_bytes());
    }
    fn err(&mut self, text: &str) {
        self.err.extend_from_slice(text.as_bytes());
    }
    fn out_bytes(&mut self, bytes: &[u8]) {
        self.out.extend_from_slice(bytes);
    }
    fn err_bytes(&mut self, bytes: &[u8]) {
        self.err.extend_from_slice(bytes);
    }
}

/// The name `IsDICOM` prints for a condition with debugging.
fn cond_name(c: Condition) -> String {
    match c {
        DCM_NORMAL => "DCM_NORMAL".into(),
        DCM_ILLEGALOPTION => "DCM_ILLEGALOPTION".into(),
        DCM_OBJECTCREATEFAILED => "DCM_OBJECTCREATEFAILED".into(),
        DCM_FILEOPENFAILED => "DCM_FILEOPENFAILED".into(),
        DCM_FILEACCESSERROR => "DCM_FILEACCESSERROR".into(),
        DCM_ELEMENTOUTOFORDER => "DCM_ELEMENTOUTOFORDER".into(),
        c => format!("DCMPrintCond: {} unrecognized", c as u32 as i32),
    }
}

/// The open attempts after a failed part-10 open (§32): options and debugging word.
const BARE: [(u64, &str); 3] = [
    (opt::ORDERLITTLEENDIAN, "littleendian"),
    (opt::ORDERBIGENDIAN, "bigendian"),
    (opt::FORMATCONVERSION, "format conversion"),
];

impl Process {
    /// The DICOM reader's condition stack (process-wide, as CTN keeps it).
    pub fn ctn_stack(&mut self) -> &mut CondStack {
        &mut self.io.ctn
    }

    /// `COND_DumpConditions()`: the stack on standard error, bottom first, then emptied.
    pub fn cond_dump_conditions(&mut self) {
        self.with_ctn(|st, c, _| st.dump(c));
    }

    /// Runs a call of the DICOM reader with the process's stack, streams, notices and `errno`.
    fn with_ctn<R>(
        &mut self,
        f: impl FnOnce(&mut CondStack, &mut Captured, &mut Notices) -> R,
    ) -> R {
        let mut cap = Captured::default();
        let mut stack = std::mem::take(&mut self.io.ctn);
        stack.errno = self.errno;
        let r = f(&mut stack, &mut cap, &mut self.notices);
        self.errno = stack.errno;
        self.io.ctn = stack;
        if !cap.out.is_empty() {
            self.put_out(&cap.out);
        }
        if !cap.err.is_empty() {
            self.put_err(&cap.err);
        }
        r
    }

    /// `DCM_OpenFile(name, options, &object)` on the process's stack.
    fn ctn_open(&mut self, name: &[u8], options: u64, object: &mut Option<DcmObject>) -> Condition {
        let path = path_of(name);
        self.with_ctn(|st, c, n| {
            dicom::open_file_named(&path, name, options, object, &FreeSurferCtn, st, c, n)
                .unwrap_or(DCM_FILEOPENFAILED)
        })
    }

    /// `DCM_CloseObject(&object)` on the process's stack.
    fn ctn_close(&mut self, object: &mut Option<DcmObject>) {
        self.with_ctn(|st, c, n| dicom::close_object(object, &FreeSurferCtn, st, c, n));
    }

    /// The stack emptied (`COND_PopCondition(TRUE)`).
    fn ctn_clear(&mut self) {
        self.io.ctn.pop(true);
    }

    fn debug_line(&mut self, debug: bool, line: &[u8]) {
        if debug {
            let mut l = line.to_vec();
            l.push(b'\n');
            self.put_out(&l);
        }
    }

    /// `IsDICOM(name)` (§32): 1 when the file opens as a part-10 file or a bare data set; the
    /// answer for the last name asked is kept (unless `FS_DICOM_DEBUG` is set).
    pub fn is_dicom(&mut self, name: &[u8]) -> i32 {
        let name = super::format::cstr(name);
        let debug = self.env.get("FS_DICOM_DEBUG").is_some();
        if !debug
            && let Some((n, a)) = &self.io.dicom_kept
            && n.as_slice() == name
        {
            return *a;
        }
        self.io.dicom_kept = Some((name.to_vec(), 0));
        if name.len() >= 1024 {
            self.note(
                &FS_221,
                format!(
                    "IsDICOM of a name of {} bytes used whole (FreeSurfer's buffer of 1,024 overflows)",
                    name.len()
                ),
            );
        }
        let mut entering = b"Entering IsDICOM (".to_vec();
        entering.extend_from_slice(name);
        entering.push(b')');
        self.debug_line(debug, &entering);
        match CFile::open(name, b"r") {
            Err(e) => {
                self.errno = e;
                return 0;
            }
            Ok(fp) if fp.is_dir() => return 0,
            Ok(_) => {}
        }
        let mut l = b"Opening ".to_vec();
        l.extend_from_slice(name);
        l.extend_from_slice(b" as part10");
        self.debug_line(debug, &l);
        // (what the reader corrects on its way through a file that is no DICOM file changes nothing: no notice)
        let mode = self.mode();
        let before = std::mem::replace(&mut self.notices, Notices::new(mode));
        let ok = self.dicom_attempts(name, debug, true).is_some();
        let found = std::mem::replace(&mut self.notices, before);
        if ok {
            self.notices.extend(found.into_vec());
        }
        let mut leaving = b"Leaving IsDICOM (".to_vec();
        leaving.extend_from_slice(name);
        leaving.push(b')');
        self.debug_line(debug, &leaving);
        self.ctn_clear();
        let a = i32::from(ok);
        self.io.dicom_kept = Some((name.to_vec(), a));
        a
    }

    /// The four open attempts (§32): part 10 with VR mismatches accepted, then bare data sets in
    /// implicit little and big endian and with format conversion alone. `probe`: `IsDICOM`'s own
    /// (the stack emptied first, the debugging lines, the object closed at the end); otherwise
    /// the object left open for the caller.
    fn dicom_attempts(&mut self, name: &[u8], debug: bool, probe: bool) -> Option<DcmObject> {
        if probe {
            self.ctn_clear();
        }
        let mut object = None;
        let mut cond = self.ctn_open(name, opt::PART10FILE | opt::ACCEPTVRMISMATCH, &mut object);
        if cond != DCM_NORMAL && probe && debug {
            let n = cond_name(cond);
            self.debug_line(true, n.as_bytes());
            self.cond_dump_conditions();
        }
        for (options, word) in BARE {
            if cond == DCM_NORMAL {
                break;
            }
            self.ctn_close(&mut object);
            if probe {
                self.debug_line(debug, format!("Opening as {word}").as_bytes());
            }
            cond = self.ctn_open(name, options, &mut object);
            if cond != DCM_NORMAL && probe {
                let n = cond_name(cond);
                self.debug_line(debug, n.as_bytes());
            }
        }
        if probe {
            self.ctn_close(&mut object);
            return (cond == DCM_NORMAL).then(|| DcmObject::new(0));
        }
        if cond == DCM_NORMAL { object } else { None }
    }

    /// `IsSiemensDICOM(name)` (§32): 1 when the file is DICOM and its Manufacturer reads
    /// `SIEMENS` or `SIEMENS `; `Err` when the second open fails (status 1, the stack dumped).
    pub fn is_siemens_dicom_checked(&mut self, name: &[u8]) -> Result<i32, crate::Stop> {
        let name = super::format::cstr(name).to_vec();
        if self.is_dicom(&name) == 0 {
            return Ok(0);
        }
        if self.is_dicom(&name) == 0 {
            let mut l = b"ERROR: ".to_vec();
            l.extend_from_slice(&name);
            l.extend_from_slice(b" is not a dicom file\n");
            self.put_err(&l);
        }
        let Some(object) = self.dicom_attempts(&name, false, false) else {
            self.cond_dump_conditions();
            return Err(crate::Stop::Exit(1));
        };
        let mut object = Some(object);
        let found = self.with_ctn(|st, c, n| {
            dicom::get_element(object.as_ref(), MANUFACTURER, &FreeSurferCtn, st, c, n)
        });
        let warn = |p: &mut Process| {
            let mut l = b"WARNING: searching dicom file ".to_vec();
            l.extend_from_slice(&name);
            l.extend_from_slice(
                b" for Manufacturer tag 0x8, 0x70\nWARNING: the result could be a mess.\n",
            );
            p.put_out(&l);
        };
        let element = match found {
            Ok(e) => e,
            Err(_) => {
                self.ctn_close(&mut object);
                warn(self);
                return Ok(0);
            }
        };
        let vr = element.vr();
        if vr == Some(Vr::Sq) {
            self.put_err(b"Element is of type dcm_sq, not supported\n");
            let mut ctx = 0u32;
            let asked = Element {
                length: element.length,
                ..element.clone()
            };
            self.with_ctn(|st, c, n| {
                dicom::get_element_value(
                    object.as_ref(),
                    &asked,
                    &mut ctx,
                    &FreeSurferCtn,
                    st,
                    c,
                    n,
                )
            });
            self.ctn_close(&mut object);
            warn(self);
            return Ok(0);
        }
        let room = match vr {
            Some(Vr::Us | Vr::Ss) => Some(2u32),
            Some(Vr::Ul | Vr::Sl | Vr::At | Vr::Fl) => Some(4),
            Some(Vr::Fd) => Some(8),
            Some(
                Vr::Ae
                | Vr::As
                | Vr::Cs
                | Vr::Da
                | Vr::Ds
                | Vr::Dt
                | Vr::Is
                | Vr::Lo
                | Vr::Lt
                | Vr::Ob
                | Vr::Ow
                | Vr::Pn
                | Vr::Sh
                | Vr::Un
                | Vr::St
                | Vr::Tm
                | Vr::Ui,
            ) => None,
            other => {
                let number = other.map_or(element.representation, |v| v as u32);
                self.put_err(format!("AllocElementData: {number} unrecognized\n").as_bytes());
                self.note(
                    &FS_228,
                    format!(
                        "IsSiemensDICOM of a Manufacturer of representation {number}: 0 (FreeSurfer crashes)"
                    ),
                );
                self.ctn_close(&mut object);
                self.ctn_clear();
                return Ok(0);
            }
        };
        if element.length == dicom::UNSPECIFIED_LENGTH {
            self.note(
                &FS_228,
                "IsSiemensDICOM of a Manufacturer of undefined length: 0 (FreeSurfer crashes)",
            );
            self.ctn_close(&mut object);
            self.ctn_clear();
            return Ok(0);
        }
        if let Some(r) = room
            && element.length > r
        {
            self.note(
                &FS_227,
                format!(
                    "IsSiemensDICOM of a numeric Manufacturer of {} bytes (room {r}): read as text (FreeSurfer writes past its memory)",
                    element.length
                ),
            );
        }
        let mut ctx = 0u32;
        let read = self.with_ctn(|st, c, n| {
            dicom::get_element_value(
                object.as_ref(),
                &element,
                &mut ctx,
                &FreeSurferCtn,
                st,
                c,
                n,
            )
        });
        self.ctn_close(&mut object);
        self.ctn_clear();
        let text = super::format::cstr(&read.data);
        let ans = i32::from(text == b"SIEMENS" || text == b"SIEMENS ");
        if vr == Some(Vr::Un) {
            self.put_err(b"FreeElementData: 21 unrecognized");
        }
        Ok(ans)
    }

    /// `IsSiemensDICOM(name)` inside `mri_identify` (§27): the answer; a failed second open
    /// answers 0 here (FreeSurfer's program ends there: [`Process::is_siemens_dicom_checked`]).
    pub(crate) fn is_siemens_dicom(&mut self, name: &[u8]) -> i32 {
        self.is_siemens_dicom_checked(name).unwrap_or(0)
    }
}
