// SPDX-License-Identifier: Apache-2.0
//! The volume clusters (`specs/freesurfer-filter.md` §19): `clustGetClusters` and what works on its list,
//! `MRIremoveVolumeIslands` and `MRIremoveVolumeHoles`.
//!
//! The islands and holes need only which clusters are the largest: they are found as runs of voxels
//! ([`super::runs`]; the order of the clusters is that of the fourth clean-room chain's `clusters.rs`, which this module
//! takes over). A list of clusters holds each member in the order FreeSurfer adds it, so there the clusters grow
//! voxel by voxel.

use larmorx_core::defects::{FS_570, FS_571};

use super::runs::{Regions, Touch};
use super::{Elem, F32, extents, frame_mut, plain, row_values};
use crate::clib::printf::sprintf_f64;
use crate::maths::matrix::Matrix;
use crate::mri::{Mri, types};
use crate::process::{Process, Stop};
use crate::sse;
use crate::volume::{Dst, VolOut, Vols};

/// `VOLCLUSTER`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// Column, row and slice of each member, in the order added.
    pub members: Vec<[i32; 3]>,
    /// The members' coordinates, when a transform was given.
    pub xyz: Option<Vec<[f32; 3]>>,
    /// The member of the largest value, and that value.
    pub max_member: i32,
    pub max_value: f32,
    pub voxel_size: f32,
    /// The clusterwise p-value and its confidence interval.
    pub p_values: [f64; 3],
}

/// What makes a voxel a cluster's.
#[derive(Clone, Copy, Debug)]
pub struct Threshold {
    pub min: f32,
    /// No upper limit at or below 0.
    pub max: f32,
    /// 0 the magnitude, 1 the value, -1 the value with its sign changed.
    pub sign: i32,
}

impl Threshold {
    /// `clustValueInRange(v, thmin, thmax, thsign)`.
    #[inline]
    pub fn takes(&self, v: f32) -> bool {
        let v = match self.sign {
            0 => v.abs(),
            -1 => -v,
            _ => v,
        };
        v >= self.min && !(self.max > 0.0 && v > self.max)
    }
}

/// A cluster's number as a voxel of a type holds it.
fn stored(kind: i32, n: usize) -> i64 {
    (n as i64).min(match kind {
        types::UCHAR => 255,
        types::SHORT => 32_767,
        types::USHRT => 65_535,
        _ => i64::MAX,
    })
}

impl Process {
    /// `clustGetClusters(vol, frame, thmin, thmax, thsign, minsize, mask, XFM, AllowDiag)`, largest first.
    #[allow(clippy::too_many_arguments)]
    pub fn clusters(
        &mut self,
        m: &Mri,
        frame: i32,
        t: Threshold,
        min_size: f32,
        mask: Option<&Mri>,
        xfm: Option<&Matrix>,
        diagonal: bool,
    ) -> Result<Vec<Cluster>, Stop> {
        let e = [m.geom.width, m.geom.height, m.geom.depth];
        let [w, h, d] = extents(m);
        if self.gdiag_no > 0 {
            let f =
                |v: f32| String::from_utf8_lossy(&sprintf_f64(b"%f", f64::from(v))).into_owned();
            self.put_out(
                format!("clustInitHitMap: \n   thmin  = {}\n   thmax  = {}\n   thsign = {}\n   maskframe = 0\n", f(t.min), f(t.max), t.sign)
                    .as_bytes(),
            );
        }
        // the voxels still to be taken, columns outermost
        let mut open = vec![false; w * h * d];
        let place = |c: [i32; 3]| (c[0] as usize * h + c[1] as usize) * d + c[2] as usize;
        let mut hits = 0;
        for x in 0..e[0] {
            for y in 0..e[1] {
                for z in 0..e[2] {
                    if let Some(mask) = mask {
                        let v = self.mri_get_vox_val(mask, x, y, z, 0, 0)?;
                        if v > -1.0 && v < 1.0 {
                            continue;
                        }
                    }
                    if t.takes(self.mri_get_vox_val(m, x, y, z, frame, 0)?) {
                        open[place([x, y, z])] = true;
                        hits += 1;
                    }
                }
            }
        }
        if hits == 0 && self.gdiag_no > 0 {
            self.put_out(b"no hits in hit map\n");
        } else if self.gdiag_no > 1 {
            self.put_out(format!("INFO: clustInitHitMap: found {hits} hits\n").as_bytes());
        }
        let g = &m.geom;
        let voxel_size = sse::mul32(sse::mul32(g.xsize, g.ysize), g.zsize);
        let mut found = Vec::new();
        for i in 0..open.len() {
            if !open[i] {
                continue;
            }
            open[i] = false;
            let mut members = vec![[(i / d / h) as i32, (i / d % h) as i32, (i % d) as i32]];
            let mut next = 0;
            while next < members.len() {
                let c = members[next];
                next += 1;
                for dc in -1..=1i32 {
                    for dr in -1..=1i32 {
                        for ds in -1..=1i32 {
                            let q = [c[0] + dc, c[1] + dr, c[2] + ds];
                            if (!diagonal && dc.abs() + dr.abs() + ds.abs() != 1)
                                || (0..3).any(|k| q[k] < 0 || q[k] >= e[k])
                            {
                                continue;
                            }
                            if std::mem::take(&mut open[place(q)]) {
                                members.push(q);
                            }
                        }
                    }
                }
            }
            let mut c = Cluster {
                members,
                xyz: None,
                max_member: 0,
                max_value: 0.0,
                voxel_size,
                p_values: [0.0; 3],
            };
            self.cluster_max_member(&mut c, m, frame, t.sign)?;
            if let Some(x) = xfm {
                c.xyz = Some(self.cluster_xyz(&c.members, x)?);
            }
            found.push(c);
        }
        if self.gdiag_no > 0 {
            self.put_out(format!("INFO: Found {hits} voxels in threhold range\nINFO: Found {} clusters that meet threshold criteria\n", found.len()).as_bytes());
        }
        found.retain(|c| c.members.len() as f32 * c.voxel_size >= min_size);
        if self.gdiag_no > 0 {
            self.put_out(
                format!(
                    "INFO: Found {} clusters that meet size criteria\n",
                    found.len()
                )
                .as_bytes(),
            );
        }
        // (glibc's merge sort: clusters that compare equal keep their order)
        found.sort_by(|a, b| {
            a.p_values[0]
                .total_cmp(&b.p_values[0])
                .then(b.members.len().cmp(&a.members.len()))
                .then(b.max_value.abs().total_cmp(&a.max_value.abs()))
        });
        if self.gdiag_no > 0 {
            self.put_out(format!("INFO: Found {} final clusters\n", found.len()).as_bytes());
        }
        Ok(found)
    }

    /// `clustMaxMember(vc, vol, frame, thsign)`.
    pub fn cluster_max_member(
        &mut self,
        c: &mut Cluster,
        m: &Mri,
        frame: i32,
        sign: i32,
    ) -> Result<(), Stop> {
        c.max_value = 0.0;
        for (i, &[x, y, z]) in c.members.iter().enumerate() {
            let v = self.mri_get_vox_val(m, x, y, z, frame, 0)?;
            let by = match sign {
                1 => v,
                0 => v.abs(),
                -1 => -v,
                _ => break,
            };
            if c.max_value.abs() < by {
                c.max_value = v;
                c.max_member = i as i32;
            }
        }
        Ok(())
    }

    /// Each member's `XFM * [c, r, s, 1]'` (FS-571 for a transform that is not 4 x 4).
    fn cluster_xyz(&mut self, members: &[[i32; 3]], x: &Matrix) -> Result<Vec<[f32; 3]>, Stop> {
        if x.rows != 4 || x.cols != 4 {
            self.note(&FS_571, "cluster coordinates with a transform that is not 4 x 4: refused (FreeSurfer crashes)");
            self.error_exit(
                crate::process::codes::BAD_PARM,
                b"clustComputeXYZ: the transform is not 4 x 4",
            )?;
            return Ok(members.iter().map(|_| [0.0; 3]).collect());
        }
        let Some(mut crs) = self.matrix_zero(4, 1, None)?.new_object() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(members.len());
        for m in members {
            for (k, &v) in m.iter().enumerate() {
                crs.set(k as i32 + 1, 1, v as f32);
            }
            crs.set(4, 1, 1.0);
            let p = self
                .matrix_multiply(Some(x), Some(&crs), None)?
                .new_object();
            out.push(p.map_or([0.0; 3], |p| [p.at(1, 1), p.at(2, 1), p.at(3, 1)]));
        }
        Ok(out)
    }

    /// `clustPruneByDistance(list, d)`: the clusters whose largest member has none of a larger value within `d`; `None`
    /// when no cluster stays.
    pub fn clusters_prune_by_distance(
        &mut self,
        list: &[Cluster],
        least: f32,
    ) -> Option<Vec<Cluster>> {
        if list.iter().any(|c| c.xyz.is_none()) && list.len() > 1 {
            self.note(&FS_570, "clusters found without a transform have no coordinates: 0 (FreeSurfer reads memory never written)");
        }
        let at = |c: &Cluster| {
            c.xyz
                .as_ref()
                .and_then(|x| x.get(c.max_member.max(0) as usize))
                .copied()
                .unwrap_or([0.0; 3])
        };
        let far = |a: [f32; 3], b: [f32; 3]| {
            let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        };
        let kept: Vec<Cluster> =
            list.iter()
                .enumerate()
                .filter(|(i, c)| {
                    !list.iter().enumerate().any(|(j, o)| {
                        *i != j && far(at(o), at(c)) < least && o.max_value > c.max_value
                    })
                })
                .map(|(_, c)| c.clone())
                .collect();
        (!kept.is_empty()).then_some(kept)
    }

    /// `clustPruneBySize(list, voxsize, threshold)`: a list, also when no cluster stays.
    pub fn clusters_prune_by_size(
        &mut self,
        list: &[Cluster],
        voxel_size: f32,
        least: f32,
    ) -> Vec<Cluster> {
        list.iter()
            .filter(|c| c.members.len() as f32 * voxel_size >= least)
            .cloned()
            .collect()
    }

    /// `clustClusterList2Vol(list, tvol, frame, ValOption)`: the members' values of every frame (`values`), or each
    /// cluster's number from 1 in one frame.
    pub fn clusters_to_volume(
        &mut self,
        list: &[Cluster],
        t: &Mri,
        frame: i32,
        values: i32,
    ) -> Result<Mri, Stop> {
        let mut out = self.new_with_header(t, t.kind, if values != 0 { t.nframes } else { 1 })?;
        for (n, c) in list.iter().enumerate() {
            for &[x, y, z] in &c.members {
                if values == 1 {
                    for f in 0..t.nframes {
                        let v = self.mri_get_vox_val(t, x, y, z, f, 0)?;
                        self.mri_set_vox_val(&mut out, x, y, z, f, v, 0)?;
                    }
                } else {
                    self.mri_set_vox_val(&mut out, x, y, z, 0, n as f32 + 1.0, 0)?;
                }
            }
        }
        let _ = frame;
        Ok(out)
    }

    /// The regions of `on`, and each region's number in FreeSurfer's list (from 1, the largest first), by its first run;
    /// their count.
    fn numbered(
        &mut self,
        n: [usize; 3],
        threads: usize,
        on: impl Fn(usize, usize, &mut [bool]) + Sync + Send,
        magnitude: impl Fn(usize, usize, &mut [f32]),
    ) -> (Regions, Vec<usize>, usize) {
        let r = Regions::find(n, Touch::Faces, threads, on);
        // voxels, the largest magnitude, the first voxel with the columns outermost
        let mut size = vec![(0u64, 0f32, u64::MAX); r.runs.len()];
        let mut row = (usize::MAX, vec![0f32; n[0]]);
        for (at, region, run) in r.each_run() {
            let (y, z) = (at % n[1], at / n[1]);
            if row.0 != at {
                magnitude(y, z, &mut row.1);
                row.0 = at;
            }
            let s = &mut size[region];
            s.0 += u64::from(run.len);
            for &v in &row.1[run.x as usize..][..run.len as usize] {
                s.1 = s.1.max(v.abs());
            }
            s.2 = s.2.min(((run.x as usize * n[1] + y) * n[2] + z) as u64);
        }
        let mut order: Vec<usize> = (0..size.len()).filter(|&k| size[k].0 > 0).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&size[a], &size[b]);
            b.0.cmp(&a.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2))
        });
        let mut number = vec![0; size.len()];
        for (i, &k) in order.iter().enumerate() {
            number[k] = i + 1;
        }
        (r, number, order.len())
    }

    /// The destination of the islands and holes: false after the message of another extent.
    fn island_dst(&mut self, v: &mut Vols, name: &str) -> Result<bool, Stop> {
        if !v.has_dst() {
            let mut d = self.new_with_header(v.a(), v.a().kind, 1)?;
            self.copy_pulse_parameters(v.a(), &mut d);
            v.set_dst(d);
        } else if extents(v.a()) != extents(v.d()) {
            self.put_out(format!("ERROR: {name}(): dimension mismatch\n").as_bytes());
            return Ok(false);
        }
        Ok(true)
    }

    /// `MRIremoveVolumeIslands(mask, thresh, nKeep, out)`: the voxels of the `keep` largest clusters of
    /// magnitudes at or above `thresh`, and the voxels in none, keep their value; the others become 0.
    pub fn mri_remove_volume_islands(
        &mut self,
        m: &mut Mri,
        thresh: f64,
        keep: i32,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let name = "MRIremoveVolumeIslands";
        if keep == 0 {
            self.put_out(format!("ERROR: {name}(): nKeep==0\n").as_bytes());
            return Ok(VolOut::Nothing);
        }
        let mut v = Vols::new(m, None, dst);
        if !self.island_dst(&mut v, name)? {
            return Ok(VolOut::Nothing);
        }
        let slow = if plain(v.a(), 0) && row_values(v.a(), 0, 0, 0, &mut []) {
            None
        } else {
            Some(self.values_slowly(v.a(), 0)?)
        };
        let n = extents(v.a());
        let kind = v.a().kind;
        let least = thresh as f32;
        let mut gone = {
            let a = v.a();
            let row = |y: usize, z: usize, out: &mut [f32]| match &slow {
                Some(v) => out.copy_from_slice(&v[(z * n[1] + y) * n[0]..][..n[0]]),
                None => {
                    row_values(a, 0, y, z, out);
                }
            };
            self.islands(n, kind, thresh, keep, threads, row, |v| v.abs() >= least)
        };
        self.store_rows(&mut v, slow.as_deref(), |i, value| {
            if gone.holds(i) { 0.0 } else { value }
        })?;
        Ok(v.out())
    }

    /// The runs of the clusters that go, after the line that counts the clusters.
    #[allow(clippy::too_many_arguments)]
    fn islands(
        &mut self,
        n: [usize; 3],
        kind: i32,
        thresh: f64,
        keep: i32,
        threads: usize,
        row: impl Fn(usize, usize, &mut [f32]) + Sync + Send,
        takes: impl Fn(f32) -> bool + Sync + Send,
    ) -> Gone {
        let (r, number, count) = self.numbered(
            n,
            threads,
            |y, z, flags| {
                let mut v = vec![0f32; n[0]];
                row(y, z, &mut v);
                for (f, v) in flags.iter_mut().zip(v) {
                    *f = takes(v);
                }
            },
            &row,
        );
        let t = String::from_utf8_lossy(&sprintf_f64(b"%g", thresh)).into_owned();
        self.put_out(
            format!("MRIremoveVolumeIslands() thresh={t}, nKeep={keep}, nclusters = {count}\n")
                .as_bytes(),
        );
        let mut gone = Gone {
            runs: Vec::new(),
            all: keep < 0,
            at: 0,
        };
        for (at, region, run) in r.each_run() {
            if stored(kind, number[region]) > i64::from(keep) {
                let from = at * n[0] + run.x as usize;
                gone.runs.push((from, from + run.len as usize));
            }
        }
        gone
    }

    /// Every voxel of frame 0 of the destination from the source's: `value(i, v)`, `i` its place in the volume (asked
    /// in memory order).
    fn store_rows(
        &mut self,
        v: &mut Vols,
        slow: Option<&[f32]>,
        mut value: impl FnMut(usize, f32) -> f32,
    ) -> Result<(), Stop> {
        let [w, h, d] = extents(v.a());
        let mut row = vec![0f32; w];
        // a volume of bytes or floats is written a row at a time
        let kind = v.d().kind;
        let bytes = kind == types::UCHAR && v.a().kind == types::UCHAR;
        let by_rows = plain(v.d(), 0) && (kind == types::FLOAT || bytes);
        for z in 0..d {
            for y in 0..h {
                let from = (z * h + y) * w;
                match slow {
                    Some(v) => row.copy_from_slice(&v[from..][..w]),
                    None => {
                        row_values(v.a(), 0, y, z, &mut row);
                    }
                }
                for (x, v) in row.iter_mut().enumerate() {
                    *v = value(from + x, *v);
                }
                let whole = |v: &f32| (0.0..=255.0).contains(v) && v.fract() == 0.0;
                if by_rows && (kind == types::FLOAT || row.iter().all(whole)) {
                    let to = frame_mut(v.d_mut(), 0);
                    if bytes {
                        for (o, v) in to[from..][..w].iter_mut().zip(&row) {
                            *o = *v as u8;
                        }
                    } else {
                        for (o, v) in F32::all_mut(to)[from..][..w].iter_mut().zip(&row) {
                            *o = v.to_le_bytes();
                        }
                    }
                    continue;
                }
                for (x, &new) in row.iter().enumerate() {
                    self.mri_set_vox_val(v.d_mut(), x as i32, y as i32, z as i32, 0, new, 0)?;
                }
            }
        }
        Ok(())
    }

    /// `MRIremoveVolumeHoles(mask, thresh, nKeep, FillVal, out)`: the voxels at or below `thresh` outside the `keep`
    /// largest clusters of such voxels become `fill`, those inside them 0.
    #[allow(clippy::too_many_arguments)]
    pub fn mri_remove_volume_holes(
        &mut self,
        m: &mut Mri,
        thresh: f64,
        keep: i32,
        fill: f64,
        dst: Dst,
        threads: usize,
    ) -> Result<VolOut, Stop> {
        let name = "MRIremoveVolumeHoles";
        let t = String::from_utf8_lossy(&sprintf_f64(b"%g", thresh)).into_owned();
        self.put_out(format!("{name}() thresh={t}, nKeep={keep}\n").as_bytes());
        if keep == 0 {
            self.put_out(format!("ERROR: {name}(): nKeep==0\n").as_bytes());
            return Ok(VolOut::Nothing);
        }
        let mut v = Vols::new(m, None, dst);
        if !self.island_dst(&mut v, name)? {
            return Ok(VolOut::Nothing);
        }
        let slow = if plain(v.a(), 0) && row_values(v.a(), 0, 0, 0, &mut []) {
            None
        } else {
            Some(self.values_slowly(v.a(), 0)?)
        };
        let n = extents(v.a());
        let above = |v: f32| f64::from(v) > thresh;
        let mut gone = {
            let a = v.a();
            let row = |y: usize, z: usize, out: &mut [f32]| {
                match &slow {
                    Some(v) => out.copy_from_slice(&v[(z * n[1] + y) * n[0]..][..n[0]]),
                    None => {
                        row_values(a, 0, y, z, out);
                    }
                }
                for v in out {
                    *v = f32::from(u8::from(!above(*v)));
                }
            };
            self.islands(n, types::INT, 0.5, keep, threads, row, |v| v >= 0.5)
        };
        let fill = fill as f32;
        self.store_rows(&mut v, slow.as_deref(), |i, value| {
            if above(value) {
                value
            } else if gone.holds(i) {
                fill
            } else {
                0.0
            }
        })?;
        Ok(v.out())
    }
}

/// The voxels of clusters that are not kept: runs in memory order.
struct Gone {
    runs: Vec<(usize, usize)>,
    /// Every voxel (a negative number of clusters to keep).
    all: bool,
    at: usize,
}

impl Gone {
    /// Whether voxel `i` goes; asked with `i` rising.
    fn holds(&mut self, i: usize) -> bool {
        while self.runs.get(self.at).is_some_and(|r| r.1 <= i) {
            self.at += 1;
        }
        self.all || self.runs.get(self.at).is_some_and(|r| r.0 <= i)
    }
}
