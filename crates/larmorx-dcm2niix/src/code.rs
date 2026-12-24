// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The numbers dcm2niix gives the values it recognises.

/// The scanner's maker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Manufacturer {
    #[default]
    Unknown = 0,
    Siemens = 1,
    Ge = 2,
    Philips = 3,
    Toshiba = 4,
    Uih = 5,
    Bruker = 6,
    Hitachi = 7,
    Canon = 8,
    Mediso = 9,
    MrSolutions = 10,
    Hyperfine = 11,
}

impl Manufacturer {
    /// The maker by the first two letters of its name (a later line wins, as in the original).
    pub(crate) fn from_name(name: &[u8]) -> Manufacturer {
        let [a, b, ..] = *name else {
            return Manufacturer::Unknown;
        };
        match (a.to_ascii_uppercase(), b.to_ascii_uppercase()) {
            (b'S', b'I') | (b'C', b'P') => Manufacturer::Siemens, // CPS is a Siemens venture
            (b'G', b'E') => Manufacturer::Ge,
            (b'H', b'I') => Manufacturer::Hitachi,
            (b'M', b'E') => Manufacturer::Mediso,
            (b'P', b'H') => Manufacturer::Philips,
            (b'T', b'O') => Manufacturer::Toshiba,
            (b'C', b'A') => Manufacturer::Canon,
            (b'U', b'I') => Manufacturer::Uih,
            (b'B', b'R') => Manufacturer::Bruker,
            (b'M', b'R') => Manufacturer::MrSolutions,
            (b'H', b'Y') => Manufacturer::Hyperfine,
            _ => Manufacturer::Unknown,
        }
    }
}

/// The kind of scanner (0008,0060).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Modality {
    #[default]
    Unknown = 0,
    Cr = 1,
    Ct = 2,
    Mr = 3,
    Pt = 4,
    Us = 5,
}

/// How the voxels are compressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i32)]
pub enum Compression {
    #[default]
    None = 0,
    /// JPEG 2000.
    Jpeg2000 = 1,
    /// JPEG, lossless (process 14, start of frame 0xC3).
    JpegLossless = 2,
    /// JPEG, lossy.
    JpegLossy = 3,
    /// DICOM's run lengths.
    Rle = 4,
    /// Philips' and Elscint's own run lengths (07a1,1011).
    PmsctRle1 = 5,
    JpegLs = 6,
}

pub const PARTIAL_FOURIER_UNKNOWN: i32 = 0;
pub const PARTIAL_FOURIER_PHASE: i32 = 1;
pub const PARTIAL_FOURIER_FREQUENCY: i32 = 2;
pub const PARTIAL_FOURIER_SLICE_SELECT: i32 = 3;
pub const PARTIAL_FOURIER_COMBINATION: i32 = 4;

pub const GE_EPI_EPI: i32 = 0;
pub const GE_EPI_EPIRT: i32 = 1;
pub const GE_EPI_EPI2: i32 = 2;
pub const GE_EPI_PEPOLAR_FWD: i32 = 3;
pub const GE_EPI_PEPOLAR_REV: i32 = 4;
pub const GE_EPI_PEPOLAR_REV_FWD: i32 = 5;
pub const GE_EPI_PEPOLAR_FWD_REV: i32 = 6;
pub const GE_EPI_PEPOLAR_REV_FWD_FLIP: i32 = 7;
pub const GE_EPI_PEPOLAR_FWD_REV_FLIP: i32 = 8;

pub const GE_CYCLING_UNKNOWN: i32 = -1;
pub const GE_CYCLING_OFF: i32 = 0;
pub const GE_CYCLING_ALLTR: i32 = 1;
pub const GE_CYCLING_2TR: i32 = 2;
pub const GE_CYCLING_3TR: i32 = 3;
pub const GE_CYCLING_SPOFF: i32 = 100;

pub const GE_POLARITY_UNKNOWN: i32 = -1;
pub const GE_POLARITY_UNFLIPPED: i32 = 0;
pub const GE_POLARITY_FLIPPED: i32 = 4;
pub const GE_SLICE_ORDER_BOTTOM_UP: i32 = 2;

pub const ASL_GE_3DPCASL: i32 = 1;
pub const ASL_GE_3DCASL: i32 = 2;
pub const ASL_GE_PSEUDOCONTINUOUS: i32 = 4;
pub const ASL_GE_CONTINUOUS: i32 = 8;
pub const ASL_PHILIPS_CONTROL: i32 = 16;
pub const ASL_PHILIPS_LABEL: i32 = 32;
pub const ASL_GE_PULSED: i32 = 64;

pub const SPOILING_UNKNOWN: i32 = -1;
pub const SPOILING_NONE: i32 = 0;
pub const SPOILING_RF: i32 = 1;
pub const SPOILING_GRADIENT: i32 = 2;
pub const SPOILING_RF_AND_GRADIENT: i32 = 3;

pub const ORIENT_UNKNOWN: i32 = 0;
pub const ORIENT_TRANSVERSE: i32 = 1;
pub const ORIENT_SAGITTAL: i32 = 2;
pub const ORIENT_CORONAL: i32 = 3;

/// NIfTI's slice order codes.
pub const SLICE_ORDER_UNKNOWN: i32 = 0;
pub const SLICE_ORDER_SEQ_INC: i32 = 1;
pub const SLICE_ORDER_SEQ_DEC: i32 = 2;
pub const SLICE_ORDER_ALT_INC: i32 = 3;
pub const SLICE_ORDER_ALT_DEC: i32 = 4;
pub const SLICE_ORDER_ALT_INC2: i32 = 5;
pub const SLICE_ORDER_ALT_DEC2: i32 = 6;
