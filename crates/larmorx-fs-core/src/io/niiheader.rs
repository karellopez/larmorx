// SPDX-License-Identifier: Apache-2.0
//! A NIfTI-1 header (the format's own 348 bytes): its fields in the machine's order, the reversal
//! of a file of the other byte order (§97: every number but four), and the printout of a debugging
//! level above 0.

use larmorx_core::cfmt;
use larmorx_core::defects::FS_642;

use crate::process::Process;

/// The bytes of a header.
pub const HEADER_BYTES: usize = 348;

/// The fields' places.
pub mod at {
    pub const SIZEOF_HDR: usize = 0;
    pub const DATA_TYPE: usize = 4;
    pub const DB_NAME: usize = 14;
    pub const EXTENTS: usize = 32;
    pub const SESSION_ERROR: usize = 36;
    pub const REGULAR: usize = 38;
    pub const DIM_INFO: usize = 39;
    pub const DIM: usize = 40;
    pub const INTENT_P1: usize = 56;
    pub const INTENT_CODE: usize = 68;
    pub const DATATYPE: usize = 70;
    pub const BITPIX: usize = 72;
    pub const SLICE_START: usize = 74;
    pub const PIXDIM: usize = 76;
    pub const VOX_OFFSET: usize = 108;
    pub const SCL_SLOPE: usize = 112;
    pub const SCL_INTER: usize = 116;
    pub const SLICE_END: usize = 120;
    pub const SLICE_CODE: usize = 122;
    pub const XYZT_UNITS: usize = 123;
    pub const CAL_MAX: usize = 124;
    pub const CAL_MIN: usize = 128;
    pub const SLICE_DURATION: usize = 132;
    pub const TOFFSET: usize = 136;
    pub const GLMAX: usize = 140;
    pub const GLMIN: usize = 144;
    pub const DESCRIP: usize = 148;
    pub const AUX_FILE: usize = 228;
    pub const QFORM_CODE: usize = 252;
    pub const SFORM_CODE: usize = 254;
    pub const QUATERN_B: usize = 256;
    pub const QOFFSET_X: usize = 268;
    pub const SROW_X: usize = 280;
    pub const INTENT_NAME: usize = 328;
    pub const MAGIC: usize = 344;
}

/// The runs of numbers a reversal turns round: the place, the size and the count.
const NUMBERS: [(usize, usize, usize); 12] = [
    (at::SIZEOF_HDR, 4, 1),
    (at::DIM, 2, 8),
    (at::INTENT_P1, 4, 3),
    (at::INTENT_CODE, 2, 4),
    (at::PIXDIM, 4, 8),
    (at::VOX_OFFSET, 4, 3),
    (at::SLICE_END, 2, 1),
    (at::CAL_MAX, 4, 4),
    (at::QFORM_CODE, 2, 2),
    (at::QUATERN_B, 4, 3),
    (at::QOFFSET_X, 4, 3),
    (at::SROW_X, 4, 12),
];

/// A header's 348 bytes, its numbers little-endian.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NiftiHeader(pub [u8; HEADER_BYTES]);

impl Default for NiftiHeader {
    fn default() -> NiftiHeader {
        NiftiHeader([0; HEADER_BYTES])
    }
}

impl NiftiHeader {
    fn bytes<const N: usize>(&self, at: usize) -> [u8; N] {
        let mut b = [0; N];
        b.copy_from_slice(&self.0[at..at + N]);
        b
    }

    pub fn short(&self, at: usize) -> i16 {
        i16::from_le_bytes(self.bytes(at))
    }

    pub fn int(&self, at: usize) -> i32 {
        i32::from_le_bytes(self.bytes(at))
    }

    pub fn float(&self, at: usize) -> f32 {
        f32::from_bits(u32::from_le_bytes(self.bytes(at)))
    }

    /// `dim[i]`.
    pub fn dim(&self, i: usize) -> i32 {
        i32::from(self.short(at::DIM + 2 * i))
    }

    /// `pixdim[i]`.
    pub fn pixdim(&self, i: usize) -> f32 {
        self.float(at::PIXDIM + 4 * i)
    }

    pub fn set(&mut self, at: usize, b: &[u8]) {
        self.0[at..at + b.len()].copy_from_slice(b);
    }

    pub fn set_short(&mut self, at: usize, v: i16) {
        self.set(at, &v.to_le_bytes());
    }

    pub fn set_int(&mut self, at: usize, v: i32) {
        self.set(at, &v.to_le_bytes());
    }

    pub fn set_float(&mut self, at: usize, v: f32) {
        self.set(at, &v.to_bits().to_le_bytes());
    }

    /// The numbers' bytes reversed (but `extents`, `session_error`, `glmax` and `glmin`: FS-643).
    pub fn swap(&mut self) {
        for (from, size, count) in NUMBERS {
            for w in self.0[from..from + size * count].chunks_exact_mut(size) {
                w.reverse();
            }
        }
    }

    /// The bytes from a field to the next NUL, and whether one came before the header's end.
    fn text(&self, at: usize) -> (&[u8], bool) {
        let b = &self.0[at..];
        match b.iter().position(|&x| x == 0) {
            Some(n) => (&b[..n], true),
            None => (b, false),
        }
    }
}

impl Process {
    /// The header printed on standard output (§97, `Gdiag_no` above 0).
    pub(super) fn nifti_print(&mut self, h: &NiftiHeader) {
        fn line(b: &mut Vec<u8>, label: &str, value: &[u8], tail: &str) {
            b.extend_from_slice(label.as_bytes());
            b.extend_from_slice(value);
            b.extend_from_slice(tail.as_bytes());
            b.push(b'\n');
        }
        let mut b = b"nifti header ---------------------------------\n".to_vec();
        let mut whole = true;
        let short = |at| h.short(at).to_string().into_bytes();
        let int = |at| h.int(at).to_string().into_bytes();
        let float = |at| cfmt::f(f64::from(h.float(at)), 6).into_bytes();
        let mut text = |at| {
            let (t, ended) = h.text(at);
            whole &= ended;
            t.to_vec()
        };
        line(&mut b, "sizeof_hdr ", &int(at::SIZEOF_HDR), " ");
        line(&mut b, "data_type  ", &text(at::DATA_TYPE), " ");
        line(&mut b, "db_name    ", &text(at::DB_NAME), " ");
        line(&mut b, "extents    ", &int(at::EXTENTS), " ");
        line(&mut b, "session_error ", &short(at::SESSION_ERROR), " ");
        line(&mut b, "regular    ", &[h.0[at::REGULAR]], " ");
        line(&mut b, "dim_info   ", &[h.0[at::DIM_INFO]], " ");
        for i in 0..8 {
            line(&mut b, &format!("dim[{i}] "), &short(at::DIM + 2 * i), "");
        }
        for i in 0..3 {
            let label = format!("intent_p{}  ", i + 1);
            line(&mut b, &label, &float(at::INTENT_P1 + 4 * i), " ");
        }
        line(&mut b, "intent_code  ", &short(at::INTENT_CODE), " ");
        line(&mut b, "datatype      ", &short(at::DATATYPE), " ");
        line(&mut b, "bitpix        ", &short(at::BITPIX), " ");
        line(&mut b, "slice_start   ", &short(at::SLICE_START), " ");
        for i in 0..8 {
            line(
                &mut b,
                &format!("pixdim[{i}] "),
                &float(at::PIXDIM + 4 * i),
                "",
            );
        }
        line(&mut b, "vox_offset    ", &float(at::VOX_OFFSET), "");
        line(&mut b, "scl_slope     ", &float(at::SCL_SLOPE), "");
        line(&mut b, "scl_inter     ", &float(at::SCL_INTER), "");
        line(&mut b, "slice_end     ", &short(at::SLICE_END), "");
        line(&mut b, "slice_code    ", &[h.0[at::SLICE_CODE]], "");
        line(&mut b, "xyzt_units    ", &[h.0[at::XYZT_UNITS]], "");
        line(&mut b, "cal_max       ", &float(at::CAL_MAX), "");
        line(&mut b, "cal_min       ", &float(at::CAL_MIN), "");
        line(&mut b, "slice_duration ", &float(at::SLICE_DURATION), "");
        line(&mut b, "toffset        ", &float(at::TOFFSET), " ");
        line(&mut b, "glmax          ", &int(at::GLMAX), " ");
        line(&mut b, "glmin          ", &int(at::GLMIN), " ");
        line(&mut b, "descrip        ", &text(at::DESCRIP), " ");
        line(&mut b, "aux_file       ", &text(at::AUX_FILE), " ");
        line(&mut b, "qform_code     ", &short(at::QFORM_CODE), " ");
        line(&mut b, "sform_code     ", &short(at::SFORM_CODE), " ");
        b.extend_from_slice("-".repeat(41).as_bytes());
        b.push(b'\n');
        if !whole {
            self.note(
                &FS_642,
                "a header's text printed to the header's end (FreeSurfer prints the memory past it)",
            );
        }
        self.put_out(&b);
    }
}
