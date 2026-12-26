// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Siemens' image header (0029,1010), the CSA2 format ("SV10"): named tags with text items, in
//! little endian whatever the file's byte order.

use larmorx_core::cscan::{strtod, strtol10};
use larmorx_core::defects::{self, Notices};

use crate::code;
use crate::header::{CsaHeader, MAX_EPI_3D};
use crate::message::{F, G, Messages, text};
use crate::text::only_digits;

/// A tag's fixed part: a name of 64 bytes, its multiplicity, its representation, its syngo type,
/// its number of items and a mark.
const TAG_LEN: usize = 84;
/// An item's fixed part: four whole numbers, the second its text's length.
const ITEM_LEN: usize = 16;

/// Stands for a slice time the header leaves empty.
const UNTOLD: f32 = f32::INFINITY;

/// `(int)` of a floating-point value as x86-64 converts it: a value that does not fit is the
/// smallest whole number.
pub(crate) fn whole(v: f64) -> i32 {
    if v > -2147483649.0 && v < 2147483648.0 {
        v as i32
    } else {
        i32::MIN
    }
}

fn int_at(b: &[u8], at: usize) -> Option<i32> {
    let v = b.get(at..at + 4)?;
    Some(i32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

/// The items of a tag: each text's bytes (empty for an empty item). The list ends early where the
/// header does.
struct Items<'a> {
    bytes: &'a [u8],
    at: usize,
    left: i32,
}

impl<'a> Iterator for Items<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<&'a [u8]> {
        if self.left < 1 {
            return None;
        }
        self.left -= 1;
        let len = int_at(self.bytes, self.at + 4)?;
        self.at += ITEM_LEN;
        let Ok(len) = usize::try_from(len) else {
            return Some(&[]);
        };
        let item = self.bytes.get(self.at..self.at.checked_add(len)?)?;
        self.at += len.div_ceil(4) * 4;
        Some(item)
    }
}

/// The numbers of the first `n` items into `out[1..]`: an empty item leaves its place as it was.
/// The first number, and how many items there are up to the last one that is not empty.
fn numbers(items: Items, n: i32, out: &mut [f32]) -> (f32, usize) {
    let mut last = 0;
    if n < 1 {
        return (0.0, last);
    }
    out[1] = 0.0;
    for (i, item) in items.take(n as usize).enumerate() {
        if !item.is_empty() {
            out[i + 1] = strtod(item).0 as f32;
            last = i + 1;
        }
    }
    (out[1], last)
}

/// The coil's number: an uncombined image's ICE dimensions begin with it, a combined image's with a
/// letter.
fn coil_number(mut items: Items) -> i32 {
    match items.next() {
        Some(item) if item.first().is_some_and(u8::is_ascii_digit) => {
            let mut digits = item.to_vec();
            only_digits(&mut digits);
            strtol10(&digits).0 as i32
        }
        _ => -1,
    }
}

impl CsaHeader {
    /// Reads the header `b`; what it does not hold stays as it was.
    pub(crate) fn read(
        &mut self,
        b: &[u8],
        verbose: i32,
        is_3d: bool,
        log: &mut Messages,
        notices: &mut Notices,
    ) {
        if b.len() < 36 || &b[..4] != b"SV10" {
            return;
        }
        let tags = int_at(b, 8).unwrap_or(0);
        if !(1..=128).contains(&tags) {
            log.error(text![
                tags,
                " n_tags CSA Image Header corrupted (0029,1010) see issue 633.\n"
            ]);
            return;
        }
        if b[12] != 77 {
            return;
        }
        let mut at = 16;
        // The numbers of the last tag that held any: an empty item leaves the earlier one there.
        let mut v = [0f32; 7];
        for _ in 0..tags {
            let Some(tag) = b.get(at..at + TAG_LEN) else {
                notices.add(
                    &defects::DCM_19,
                    "the Siemens image header (0029,1010) ends within its tags",
                );
                break;
            };
            at += TAG_LEN;
            let name = &tag[..tag[..64].iter().position(|&c| c == 0).unwrap_or(64)];
            let count = int_at(tag, 76).unwrap_or(0);
            if verbose > 1 {
                log.out(text!["   ", at, " CSA of ", name, " ", count, "\n"]);
            }
            if count < 1 {
                continue;
            }
            let items = || Items {
                bytes: b,
                at,
                left: count,
            };
            // The original reads the numbers it wants whatever the tag holds: past its items lies the
            // next tag (DCM-19).
            let fix = notices.fix();
            let mut first = |n: i32| {
                let held = |left| Items { bytes: b, at, left };
                if (held(n.min(count)).count() as i32) < n.min(count) {
                    notices.add(
                        &defects::DCM_19,
                        "the Siemens image header (0029,1010) ends within a tag's numbers",
                    );
                }
                numbers(held(if fix { n.min(count) } else { n }), n, &mut v).0
            };
            match name {
                b"ImageHistory" => self.is_phase_map = phase_map(items(), notices),
                b"ICE_Dims" => self.coil_number = coil_number(items()),
                b"NumberOfImagesInMosaic" => {
                    self.mosaic_slices = whole(f64::from(first(1)).round());
                }
                b"B_value" => {
                    self.dti_v[0] = first(1);
                    if self.dti_v[0] < 0.0 {
                        log.warning(text![
                            "(Corrupt) CSA reports negative b-value! ",
                            G(f64::from(self.dti_v[0])),
                            "\n"
                        ]);
                        self.dti_v[0] = 0.0;
                    }
                    // By the b-value: images at b = 0 have no direction.
                    self.num_dti = 1;
                }
                b"DiffusionGradientDirection" if count > 2 => {
                    first(3);
                    self.dti_v[1..4].copy_from_slice(&v[1..4]);
                    if verbose != 0 {
                        log.out(text![
                            "DiffusionGradientDirection ",
                            F(f64::from(v[1])),
                            " ",
                            F(f64::from(v[2])),
                            " ",
                            F(f64::from(v[3])),
                            "\n"
                        ]);
                    }
                }
                b"SliceNormalVector" if count > 2 => {
                    first(3);
                    self.slice_norm_v[1..4].copy_from_slice(&v[1..4]);
                    if verbose > 1 {
                        log.out(text![
                            "   SliceNormalVector ",
                            F(f64::from(v[1])),
                            " ",
                            F(f64::from(v[2])),
                            " ",
                            F(f64::from(v[3])),
                            "\n"
                        ]);
                    }
                }
                b"SliceMeasurementDuration" => self.slice_measurement_duration = first(3),
                b"BandwidthPerPixelPhaseEncode" => {
                    self.bandwidth_per_pixel_phase_encode = first(3);
                }
                b"ImaRelTablePosition" => {
                    first(3);
                    self.table_pos = [1.0, v[1], v[2], -v[3]];
                }
                b"MosaicRefAcqTimes" if count > 3 => {
                    self.slice_times(items(), count, verbose, is_3d, log, notices);
                }
                b"ProtocolSliceNumber" => {
                    self.protocol_slice_number_1 = whole(f64::from(first(1)).round());
                }
                b"PhaseEncodingDirectionPositive" => {
                    self.phase_encoding_direction_positive = whole(f64::from(first(1)).round());
                }
                _ => {}
            }
            let mut rest = items();
            for _ in 0..count {
                // (After a length below 0 the original goes back, and past the end on through its memory.)
                let back = int_at(b, rest.at + 4).is_some_and(|len| len < -3);
                let ends = rest.next().is_none();
                if back || ends {
                    notices.add(
                        &defects::DCM_19,
                        "a damaged length in the Siemens image header (0029,1010)",
                    );
                }
                if ends {
                    break;
                }
            }
            at = rest.at;
        }
        if self.protocol_slice_number_1 > 1 {
            self.slice_order = code::SLICE_ORDER_UNKNOWN;
        }
    }

    fn slice_times(
        &mut self,
        items: Items,
        count: i32,
        verbose: i32,
        is_3d: bool,
        log: &mut Messages,
        notices: &mut Notices,
    ) {
        if count as usize > MAX_EPI_3D {
            notices.add(
                &defects::DCM_14,
                format!("{count} slice times in the Siemens image header: the slices' times are not used"),
            );
            return;
        }
        let mut times = vec![UNTOLD; count as usize + 1];
        let (_, last) = numbers(items, count, &mut times);
        self.slice_timing = [-1.0; MAX_EPI_3D];
        self.slice_timing[..last].copy_from_slice(&times[1..=last]);
        if last == 1 || times[1..=last].contains(&UNTOLD) {
            notices.add(&defects::DCM_21, "slice times left empty (0029,1010)");
        }
        for t in &mut times {
            if *t == UNTOLD {
                *t = 0.0;
            }
        }
        self.check_slice_times(last, verbose, is_3d, log);
    }

    /// The slices' order, the first and last slice and the multiband factor from the slices' times;
    /// negative times are shifted so that the first is 0.
    pub(crate) fn check_slice_times(
        &mut self,
        slices: usize,
        verbose: i32,
        is_3d: bool,
        log: &mut Messages,
    ) {
        if is_3d || slices < 1 {
            return; // the slices of a 3D sequence are acquired together
        }
        let earliest = self.slice_timing[..slices].iter().copied();
        let earliest = earliest.fold(self.slice_timing[0], |a, b| if b < a { b } else { a });
        if earliest < 0.0 {
            self.slice_timing[MAX_EPI_3D - 1] = -2.0; // told once per series, later
            for t in &mut self.slice_timing[..slices] {
                *t -= earliest;
            }
        }
        let t = &self.slice_timing;
        self.multi_band_factor = 1;
        let mut zeros = usize::from(t[0] == 0.0);
        let (mut min_at, mut max_at) = (0, 0);
        if verbose > 1 {
            log.out(text!["   sliceTimes ", G(f64::from(t[0])), "\t"]);
        }
        for z in 1..slices {
            if verbose > 1 {
                log.out(text![G(f64::from(t[z])), "\t"]);
            }
            zeros += usize::from(t[z] == 0.0);
            if t[z] < t[min_at] {
                min_at = z;
            }
            if t[z] > t[max_at] {
                max_at = z;
            }
            if t[z] == t[0] {
                self.multi_band_factor += 1;
            }
        }
        if verbose > 1 {
            log.out(text!["\n"]);
        }
        self.slice_start = min_at as i32;
        self.slice_end = max_at as i32;
        if min_at == max_at && verbose != 0 {
            log.out(text!["No variability in slice times (3D EPI?)\n"]);
        }
        if zeros < 2 {
            // Neither multiband nor 3D. The places before the first slice are never asked for:
            // with one or two slices only the first comparisons can hold.
            let back = |k: usize| slices.checked_sub(k).map_or(f32::NAN, |i| t[i]);
            let order = if min_at == 1 {
                code::SLICE_ORDER_ALT_INC2 // 3,1,4,2
            } else if min_at + 2 == slices {
                code::SLICE_ORDER_ALT_DEC2 // 2,4,1,3
            } else if min_at == 0 && t[1] < t[2] {
                code::SLICE_ORDER_SEQ_INC // 1,2,3,4
            } else if min_at == 0 && t[1] > t[2] {
                code::SLICE_ORDER_ALT_INC // 1,3,2,4
            } else if min_at + 1 == slices && back(3) > back(2) {
                code::SLICE_ORDER_SEQ_DEC // 4,3,2,1
            } else if min_at + 1 == slices && back(3) < back(2) {
                code::SLICE_ORDER_ALT_DEC // 4,2,3,1
            } else {
                log.warning(text![
                    "Unable to determine slice order from CSA tag MosaicRefAcqTimes\n"
                ]);
                self.slice_order
            };
            self.slice_order = order;
        }
        if self.slice_order != code::SLICE_ORDER_UNKNOWN && zeros > 1 && zeros < slices {
            if verbose != 0 {
                log.out(text![
                    " Multiband x",
                    zeros,
                    " sequence: setting slice order as UNKNOWN (instead of ",
                    self.slice_order,
                    ")\n"
                ]);
            }
            self.slice_order = code::SLICE_ORDER_UNKNOWN;
        }
    }
}

/// Whether the image history holds the step that makes a phase map. The original compares the
/// first four bytes of each step's name only, so it never finds it (DCM-09).
fn phase_map(items: Items, notices: &mut Notices) -> bool {
    let steps = items.map(|item| item.split(|&b| b == 0).next().unwrap_or_default());
    let found = steps.into_iter().any(|step| step == b"CC:ComplexAdd");
    if found {
        notices.add(
            &defects::DCM_09,
            "the image history tells a phase map (CC:ComplexAdd)",
        );
    }
    found && notices.fix()
}
