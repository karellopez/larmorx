// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! The order of a series' files in the image: by their numbers (`fillTDCMsort`,
//! `compareTDCMsort`, `removeDuplicates`), then, where those do not follow the slices' places, by
//! place and volume (`ensureSequentialSlicePositions`, `swapDim3Dim4`; `nii_dicom_batch.cpp`).

use std::cmp::Ordering;

use larmorx_core::defects::{self, Notices};
use larmorx_core::glibc_qsort::qsort;

use super::place::{TOLERANCE, signed_distance};
use crate::DicomHeader;
use crate::code::ASL_PHILIPS_LABEL;
use crate::header::{MAX_DIMENSIONS, MAX_FRAMES};
use crate::matrix::nearly;
use crate::message::{G, Messages, text};

/// What a series' files are sorted by: series and image number, then the dimension index, whose
/// last entry stands for the time of acquisition where the file leaves it empty.
type Key = (u64, [u32; MAX_DIMENSIONS]);

fn key(d: &DicomHeader) -> Key {
    let mut index = d.dimension_index_values;
    if index[MAX_DIMENSIONS - 1] == 0 {
        // HHMMSS in milliseconds, as the original's conversions to 32 bits leave it.
        let whole = |v: f64| v as i64 as u32;
        let hours = whole((d.acquisition_time / 10000.0).trunc());
        let rest = d.acquisition_time - f64::from(hours) * 10000.0;
        let minutes = whole((rest / 100.0).trunc());
        let rest = rest - f64::from(minutes) * 100.0;
        index[MAX_DIMENSIONS - 1] = whole((rest * 1000.0).round())
            .wrapping_add(hours.wrapping_mul(3_600_000))
            .wrapping_add(minutes.wrapping_mul(60_000));
    }
    let number = ((d.series_num as u64) << 32).wrapping_add(i64::from(d.image_num) as u64);
    (number, index)
}

/// Sorts the files of a series and leaves of those with the same numbers and time the first; also
/// the others, each with the file before it.
pub(super) fn by_number(
    files: &[usize],
    headers: &[DicomHeader],
    names: &dyn Fn(usize) -> Vec<u8>,
    verbose: bool,
    log: &mut Messages,
) -> (Vec<usize>, Vec<[usize; 2]>) {
    let mut sorted: Vec<(Key, usize)> = files.iter().map(|&i| (key(&headers[i]), i)).collect();
    sorted.sort_by_key(|f| f.0); // equal ones stay as they were found
    let mut kept: Vec<usize> = Vec::with_capacity(sorted.len());
    let mut doubled = Vec::new();
    for (n, &(key, i)) in sorted.iter().enumerate() {
        if n > 0 && sorted[n - 1].0 == key {
            if verbose {
                log.out(text![
                    "\t",
                    &names(sorted[n - 1].1),
                    "\t=\t",
                    &names(i),
                    "\n"
                ]);
            }
            doubled.push([sorted[n - 1].1, i]);
            continue;
        }
        kept.push(i);
    }
    if !doubled.is_empty() {
        log.out(text![
            doubled.len(),
            " images have identical time, series, acquisition and instance values. ",
            if verbose {
                "Duplicates removed.\n"
            } else {
                "DUPLICATES REMOVED.\n"
            }
        ]);
    }
    (kept, doubled)
}

/// Files of all slices of the first moment, then of the second, ... for files of all moments of the
/// first slice, then of the second.
pub(super) fn slices_first(files: &mut [usize], slices: usize, volumes: usize) {
    let before = files.to_vec();
    for (i, &file) in before.iter().take(slices * volumes).enumerate() {
        files[i % volumes * slices + i / volumes] = file;
    }
}

/// Whether the files' scales differ.
pub(super) fn scales_vary(files: &[usize], headers: &[DicomHeader]) -> bool {
    let first = &headers[files[0]];
    let differ = |a: f32, b: f32| (a - b).abs() > f32::EPSILON;
    files[1..].iter().map(|&i| &headers[i]).any(|d| {
        d.bits_allocated != first.bits_allocated
            || differ(d.inten_scale, first.inten_scale)
            || differ(d.inten_intercept, first.inten_intercept)
    })
}

/// A file to be sorted by place.
#[derive(Clone, Copy)]
struct Placed {
    volume: i32,
    position: f32,
    index: usize,
}

/// By volume, then place; equal ones, and places that are no numbers, by their old order.
fn compare(a: &Placed, b: &Placed) -> Ordering {
    let place = a.position.partial_cmp(&b.position);
    a.volume
        .cmp(&b.volume)
        .then(place.unwrap_or(Ordering::Equal))
        .then(a.index.cmp(&b.index))
}

/// What the original knows of the volumes of a series whose image numbers do not follow the slices'
/// places.
struct Numbers {
    volumes: (i32, i32),
    /// The largest number that is no derived image's.
    most_acquired: i32,
    images: (i32, i32),
    phases: i32,
}

impl Numbers {
    fn of(files: &[usize], headers: &[DicomHeader]) -> Numbers {
        let first = &headers[files[0]];
        let mut n = Numbers {
            volumes: (first.raw_data_run_number, first.raw_data_run_number),
            most_acquired: -1,
            images: (first.image_num, first.image_num),
            phases: 1,
        };
        for d in files.iter().map(|&i| &headers[i]) {
            let volume = d.raw_data_run_number;
            n.volumes = (n.volumes.0.min(volume), n.volumes.1.max(volume));
            if volume < MAX_FRAMES as i32 {
                n.most_acquired = n.most_acquired.max(volume);
            }
            n.images = (n.images.0.min(d.image_num), n.images.1.max(d.image_num));
            n.phases = n.phases.max(d.phase_number);
        }
        n
    }
}

/// Puts the files of `slices` by `volumes` images in an order where every volume's slices follow
/// their places. `true`: they did already (or there are fewer than three slices).
pub(super) fn follow_places(
    files: &mut [usize],
    [slices, volumes]: [usize; 2],
    headers: &[DicomHeader],
    verbose: i32,
    log: &mut Messages,
    notices: &mut Notices,
) -> bool {
    if slices < 3 {
        return true;
    }
    if slices * volumes > files.len() {
        notices.add(
            &defects::DCM_43,
            format!("{} files for {slices} x {volumes} slices", files.len()),
        );
        return true;
    }
    let between = |a: usize, b: usize| signed_distance(&headers[a], &headers[b]);
    let regular = files.chunks(slices).take(volumes).all(|volume| {
        let step = between(volume[0], volume[1]);
        let mut pairs = volume.windows(2).map(|w| between(w[0], w[1]));
        pairs.all(|d| (step - d).abs() <= TOLERANCE)
    });
    if regular {
        return true;
    }
    log.warning(text!["Instance Number (0020,0013) order is not spatial.\n"]);
    let all = &files[..slices * volumes];
    let n = Numbers::of(all, headers);
    first_frames(all, headers, log);
    let first = &headers[all[0]];
    let by_time = first.frame_reference_time >= 0.0;
    let by_image = !by_time
        && volumes > 1
        && n.phases == 1
        && n.volumes.0 == n.most_acquired
        && n.images.0 < n.images.1;
    if by_image {
        log.warning(text![
            "Volume number does not vary (0019,10A2; 0020,0100; 2005,1063; 2005,1413), assuming meaningful instance number (0020,0013).\n"
        ]);
    }
    let tell = verbose > 1;
    if tell {
        log.out(text![
            "Ranges volume ",
            n.volumes.0,
            "..",
            n.most_acquired,
            " instance ",
            n.images.0,
            "..",
            n.images.1,
            "\n"
        ]);
        log.out(text![
            "InstanceNumber\tPosition\tVolume\tRepeat\tASLlabel\tPhase\tTriggerTime\n"
        ]);
    }
    let labelled = first.asl_flags != 0;
    let by_phase = !labelled && n.volumes.0 == n.volumes.1 && n.phases > 1;
    // A diffusion series counts gradients and b-values apart.
    let by_both = !labelled && n.volumes.0 < n.volumes.1 && n.phases > 1;
    let mut placed = Vec::with_capacity(all.len());
    let mut range = (MAX_FRAMES as i32 + 1, -1);
    for (index, d) in all.iter().map(|&i| &headers[i]).enumerate() {
        let told = d.raw_data_run_number;
        let phase = d.phase_number.max(1);
        let label = i32::from(d.asl_flags == ASL_PHILIPS_LABEL);
        let position = signed_distance(first, d);
        let mut volume = told;
        if by_phase {
            volume = phase;
        }
        if by_both {
            volume = volume.wrapping_add(phase.wrapping_mul(n.volumes.1));
        }
        if labelled {
            // Slices, then phases, then control and label, then repeats.
            let repeats = told.wrapping_sub(1).wrapping_mul(n.phases.wrapping_mul(2));
            let of_phase = phase.wrapping_add(label * n.phases);
            volume = of_phase.wrapping_add(repeats);
        }
        if by_image {
            volume = d.image_num;
        }
        if tell {
            log.out(text![
                d.image_num,
                "\t",
                G(f64::from(position)),
                "\t",
                volume,
                "\t",
                told,
                "\t",
                label,
                "\t",
                phase,
                "\t",
                G(d.trigger_delay_time),
                "\n"
            ]);
        }
        if volume > MAX_FRAMES as i32 {
            volume = n.volumes.1.wrapping_add(1); // Philips' derived images among the measured ones
        }
        if by_time {
            volume = crate::csa::whole(f64::from(d.frame_reference_time)); // ms
        }
        range = (range.0.min(volume), range.1.max(volume));
        placed.push(Placed {
            volume,
            position,
            index,
        });
    }
    if by_time {
        log.warning(text![
            "Reordering volumes based on FrameReferenceTime (0054,1300; issue 577)\n"
        ]);
    } else if !by_both && i64::from(range.1) - i64::from(range.0) + 1 != volumes as i64 {
        log.error(text![
            "Check sorted order: 4D dataset has ",
            volumes,
            " volumes, but volume index ranges from ",
            range.0,
            "..",
            range.1,
            "\n"
        ]);
    }
    qsort(&mut placed, compare);
    let before = files.to_vec();
    for (to, from) in files.iter_mut().zip(&placed) {
        *to = before[from.index];
    }
    false
}

/// All files that call themselves the first frame (0008,1160) should lie in one place.
fn first_frames(files: &[usize], headers: &[DicomHeader], log: &mut Messages) {
    let firsts: Vec<&DicomHeader> = files
        .iter()
        .map(|&i| &headers[i])
        .filter(|d| d.frame_num == 1)
        .collect();
    let Some((last, others)) = firsts.split_last().filter(|(_, o)| !o.is_empty()) else {
        return;
    };
    let mut most = 0.0f32;
    for d in others {
        let away = signed_distance(d, last).abs();
        if away > most {
            most = away;
        }
    }
    if !nearly(0.0, most) {
        log.error(text![
            firsts.len(),
            " images report ReferencedFrameNumber (0008,1160) of 1, but ImagePositionPatient varies by ",
            G(f64::from(most)),
            "mm (issue 888).\n"
        ]);
    }
}
