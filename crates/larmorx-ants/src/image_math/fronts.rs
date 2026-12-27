// SPDX-License-Identifier: Apache-2.0
//! ImageMath's operations that move fronts through an image: `PropagateLabelsThroughMask`,
//! `oldPropagateLabelsThroughMask` and `FastMarchingExtension` (ANTs v2.6.5,
//! `Examples/ImageMath_Templates.hxx`), on [`larmorx_image::fast_marching`].

use larmorx_core::defects::UpstreamDefects;
use larmorx_image::fast_marching::{Front, Marching, TopologyCheck};
use larmorx_image::itk_math::almost_equal_f64;
use larmorx_image::{FilterError, VolumeRef};

use super::grids::offsets_at;
use crate::image::x86_to_i64;

/// The label of a voxel the topology check refused.
const REFUSED: u8 = 4;

/// Which of ANTs' two operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    /// `PropagateLabelsThroughMask`: ITK's filter, a mask above 1e-9.
    Itk,
    /// `oldPropagateLabelsThroughMask`: ANTs' own filter, a mask from 0.5.
    Ants,
}

/// The result of [`propagate_labels`].
#[derive(Clone, Debug, PartialEq)]
pub struct Propagated {
    pub labels: Vec<f32>,
    /// The time the first label arrives at each unlabelled voxel of the mask, 1e9 elsewhere.
    pub time: Vec<f32>,
    /// The label image of the last label's front (0 far, 1 alive, 2 trial, 3 initial trial, 4
    /// refused); `None` when the mask holds no label.
    pub front: Option<Vec<u8>>,
    /// Where ITK-160, ITK-161 and ANTS-215 changed (or would have changed) the fronts.
    pub border: bool,
    pub components: bool,
    pub refused: usize,
}

/// Each label grows through the voxels where `speed` is at least the operation's threshold,
/// starting from its contour, until its front's time reaches `stop`; an unlabelled voxel of the
/// mask gets the label that arrives first (the smaller one of two at the same time), a labelled one
/// keeps its own, and the voxels outside the mask become 0.
///
/// ANTs runs ITK's filters over the whole image for each label; here each front costs what it
/// covers, with the same result.
///
/// **ANTS-215** (`oldPropagateLabelsThroughMask`): a voxel that the topology check refuses has a
/// negative time, so it gets the label all the same; corrected, it stays unlabelled.
pub fn propagate_labels(
    speed: VolumeRef<'_, f32>,
    labels: &[f32],
    operation: Propagation,
    check: TopologyCheck,
    stop: f32,
    mode: UpstreamDefects,
) -> Result<Propagated, FilterError> {
    propagate(speed, labels, operation, check, stop, mode, true)
}

fn propagate(
    speed: VolumeRef<'_, f32>,
    labels: &[f32],
    operation: Propagation,
    check: TopologyCheck,
    stop: f32,
    mode: UpstreamDefects,
    other_mode: bool,
) -> Result<Propagated, FilterError> {
    let threshold = match operation {
        Propagation::Itk => 1.0e-9f32,
        Propagation::Ants => 0.5,
    };
    let inside = |v: usize| {
        let outside = f64::from(speed.data[v]) < f64::from(threshold);
        !outside
    };
    let mut largest = 0.0f64;
    for (v, &l) in labels.iter().enumerate() {
        if f64::from(l) > largest && inside(v) {
            largest = f64::from(l);
        }
    }
    let whole = |v: f64| x86_to_i64(v) as u32;
    let largest = whole(largest);
    let mut out = Propagated {
        labels: labels.to_vec(),
        time: vec![1.0e9; labels.len()],
        front: None,
        border: false,
        components: false,
        refused: 0,
    };
    if largest == 0 {
        return Ok(out);
    }
    // The voxels of each label, in memory's order.
    let mut labelled: Vec<(u32, u32)> = labels
        .iter()
        .enumerate()
        .map(|(v, &l)| (whole(f64::from(l)), v as u32))
        .filter(|(l, _)| (1..=largest).contains(l))
        .collect();
    labelled.sort_by_key(|(l, _)| *l);
    let rules = match operation {
        Propagation::Itk => Marching::Itk { fix: mode.fix() },
        Propagation::Ants => Marching::Ants,
    };
    let mut front = Front::new(speed.size, speed.spacing, speed.data, rules, check)?;
    let (mut trial, mut alive) = (Vec::new(), Vec::new());
    for group in labelled.chunk_by(|a, b| a.0 == b.0) {
        let label = group[0].0 as f32;
        trial.clear();
        alive.clear();
        for &(_, v) in group {
            if on_contour(labels, speed.size, v as usize, label) {
                trial.push(v);
            } else {
                alive.push(v);
            }
        }
        front.run(&alive, &trial, stop)?;
        for &v in &front.touched {
            let v = v as usize;
            if !inside(v) || !almost_equal_f64(f64::from(labels[v]), 0.0) {
                continue;
            }
            if operation == Propagation::Ants && front.label[v] == REFUSED {
                out.refused += 1;
                if mode.fix() {
                    continue;
                }
            }
            if front.time[v] < out.time[v] {
                out.time[v] = front.time[v];
                out.labels[v] = label;
            }
        }
    }
    for (v, l) in out.labels.iter_mut().enumerate() {
        if !inside(v) {
            *l = 0.0;
        }
    }
    (out.border, out.components) = (front.border, front.components);
    out.front = Some(front.label);
    if other_mode && (out.border || out.components) {
        // Whether the defect the fronts met changes the labels: the other way, too.
        let mode = if mode.fix() {
            UpstreamDefects::Reproduce
        } else {
            UpstreamDefects::Fix
        };
        let other = propagate(speed, labels, operation, check, stop, mode, false)?;
        let changed = other.labels != out.labels;
        out.border = changed && (out.border || other.border);
        out.components = changed && (out.components || other.components);
    }
    Ok(out)
}

/// [`propagate_labels`] as ANTs does it with labels of another size than the mask's (ANTS-07): the
/// fronts run through the mask's grid, from the labels' voxels whose indices are in it; mask and
/// times are read, and the times written, at the labels' indices, a value beyond the mask's memory
/// counting as outside the mask.
pub fn propagate_apart(
    speed: VolumeRef<'_, f32>,
    labels: VolumeRef<'_, f32>,
    operation: Propagation,
    check: TopologyCheck,
    stop: f32,
) -> Result<Propagated, FilterError> {
    let (threshold, rules) = match operation {
        Propagation::Itk => (1.0e-9f32, Marching::Itk { fix: false }),
        Propagation::Ants => (0.5, Marching::Ants),
    };
    let places: Vec<usize> = offsets_at(speed.size, labels.size).collect();
    // The voxel's own place in the mask, when its index is one of the mask's.
    let place = |v: usize| {
        let mut rest = v;
        let within = labels.size.iter().zip(speed.size).all(|(&n, &s)| {
            let i = rest % n;
            rest /= n;
            i < s
        });
        within.then(|| places[v] as u32)
    };
    let inside = |v: usize| match speed.data.get(places[v]) {
        Some(&s) => s.is_nan() || s >= threshold,
        None => false,
    };
    let whole = |v: f32| x86_to_i64(f64::from(v)) as u32;
    let reached = labels.data.iter().enumerate().filter(|&(v, _)| inside(v));
    let largest = whole(reached.fold(0.0f32, |m, (_, &l)| if l > m { l } else { m }));
    let mut out = Propagated {
        labels: labels.data.to_vec(),
        time: vec![1.0e9; speed.data.len()],
        front: None,
        border: false,
        components: false,
        refused: 0,
    };
    let mut front = Front::new(speed.size, speed.spacing, speed.data, rules, check)?;
    for lab in 1..=largest {
        let (mut trial, mut alive) = (Vec::new(), Vec::new());
        for (v, &l) in labels.data.iter().enumerate() {
            if whole(l) == lab && l > 0.0 {
                let contour = on_contour(labels.data, labels.size, v, lab as f32);
                let list = if contour { &mut trial } else { &mut alive };
                list.extend(place(v));
            }
        }
        front.run(&alive, &trial, stop)?;
        for (v, &l) in labels.data.iter().enumerate() {
            if !inside(v) {
                out.labels[v] = 0.0;
            } else if almost_equal_f64(f64::from(l), 0.0)
                && front.time[places[v]] < out.time[places[v]]
            {
                out.time[places[v]] = front.time[places[v]];
                out.labels[v] = lab as f32;
            }
        }
    }
    out.front = (largest > 0).then_some(front.label);
    Ok(out)
}

/// Whether the voxel holds exactly `label` and a neighbour through a face does not (the contour,
/// `LabelContourImageFilter`, of the image thresholded at the label).
fn on_contour(labels: &[f32], size: &[usize], voxel: usize, label: f32) -> bool {
    if labels[voxel] != label {
        return false;
    }
    let (mut rest, mut stride) = (voxel, 1);
    for &extent in size {
        let at = rest % extent;
        rest /= extent;
        if at > 0 && labels[voxel - stride] != label
            || at + 1 < extent && labels[voxel + stride] != label
        {
            return true;
        }
        stride *= extent;
    }
    false
}

/// The result of [`extend_values`].
#[derive(Clone, Debug, PartialEq)]
pub struct Extended {
    pub values: Vec<f32>,
    /// Voxels behind the front whose value ITK never writes (ITK-162).
    pub unwritten: usize,
    /// ITK-160.
    pub border: bool,
}

/// `FastMarchingExtension`: the values at the contour of the label 1 (values from 0.5 to 1.001),
/// carried out through the image by a front with the speed `speed`, each along the front's path.
///
/// **ITK-162.** `FastMarchingExtensionImageFilterBase` walks the alive points from their beginning
/// to their beginning, so the voxels behind the front (the labels' inside) never get their values
/// and hold memory: 0 when reproducing; corrected, their own values. A voxel no front reaches is
/// memory in ITK, too, and 0 here.
pub fn extend_values(
    speed: VolumeRef<'_, f32>,
    labels: &[f32],
    values: &[f32],
    mode: UpstreamDefects,
) -> Result<Extended, FilterError> {
    let threshold = 1.001f64 as f32;
    let one: Vec<f32> = labels
        .iter()
        .map(|&l| f32::from(u8::from((0.5..=threshold).contains(&l))))
        .collect();
    let (mut trial, mut alive) = (Vec::new(), Vec::new());
    let mut start = vec![0.0f32; values.len()];
    let mut unwritten = 0;
    for (v, &l) in labels.iter().enumerate() {
        if on_contour(&one, speed.size, v, 1.0) {
            trial.push(v as u32);
            start[v] = values[v];
        } else if l > 0.0 {
            alive.push(v as u32);
            unwritten += usize::from(values[v] != 0.0);
            if mode.fix() {
                start[v] = values[v];
            }
        }
    }
    let rules = Marching::Itk { fix: mode.fix() };
    let run = |rules, start| -> Result<_, FilterError> {
        let mut front = Front::new(
            speed.size,
            speed.spacing,
            speed.data,
            rules,
            TopologyCheck::Nothing,
        )?
        .extending(start);
        front.run(&alive, &trial, 1.0e9)?;
        Ok((front.extension.take().expect("the extension"), front.border))
    };
    let (values, mut border) = run(rules, start.clone())?;
    if border {
        // Whether the border changes a value.
        let (other, _) = run(Marching::Itk { fix: !mode.fix() }, start)?;
        border = values != other;
    }
    Ok(Extended {
        values,
        unwritten,
        border,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIX: UpstreamDefects = UpstreamDefects::Fix;
    const REPRODUCE: UpstreamDefects = UpstreamDefects::Reproduce;

    #[test]
    fn labels_meet_half_way() {
        let size = [9, 3];
        let mut speed = vec![0.0f32; 27];
        speed[9 + 1..9 + 8].fill(1.0);
        let mut labels = vec![0.0f32; 27];
        labels[10] = 1.0;
        labels[16] = 2.0;
        labels[0] = 3.0; // outside the mask
        let v = VolumeRef::new(&speed, &size, &[1.0, 1.0]);
        for operation in [Propagation::Itk, Propagation::Ants] {
            let p = propagate_labels(v, &labels, operation, TopologyCheck::Nothing, 100.0, FIX)
                .unwrap();
            // The middle voxel is as far from both: the smaller label.
            assert_eq!(
                &p.labels[9..18],
                [0.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 0.0]
            );
            assert_eq!(p.labels[0], 0.0);
        }
    }

    #[test]
    fn values_are_carried_outwards() {
        let size = [7, 7];
        let speed = vec![1.0f32; 49];
        let v = VolumeRef::new(&speed, &size, &[1.0, 1.0]);
        let mut labels = vec![0.0f32; 49];
        let mut values = vec![0.0f32; 49];
        for y in 2..5 {
            for x in 2..5 {
                labels[y * 7 + x] = 1.0;
                values[y * 7 + x] = 5.0;
            }
        }
        let e = extend_values(v, &labels, &values, FIX).unwrap();
        assert!(e.values.iter().all(|&x| (x - 5.0).abs() < 1e-5));
        let e = extend_values(v, &labels, &values, REPRODUCE).unwrap();
        assert_eq!((e.values[24], e.unwritten), (0.0, 1));
    }
}
