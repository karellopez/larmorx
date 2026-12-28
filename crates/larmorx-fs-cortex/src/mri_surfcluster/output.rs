// SPDX-License-Identifier: Apache-2.0
//! What `mri_surfcluster` writes beside its table (spec §6): maps, labels, an annotation, the places.

use larmorx_core::defects::{FS_906, FS_2378, FS_2388};
use larmorx_core::math::{log10f, log10f_glibc};
use larmorx_fs_core::clib::printf::sprintf_f64;
use larmorx_fs_core::files::{has_folder, path_of};
use larmorx_fs_core::labels::ctabops::rgb_to_annotation;
use larmorx_fs_core::labels::label::LabelPoint;
use larmorx_fs_core::mri::{Mri, types};
use larmorx_fs_core::sse::widen;
use larmorx_fs_core::{Process, Stop};
use larmorx_fs_volumes::formats::AnyFormat;

use super::options::{Name, Options};
use super::{Found, Run};
use crate::annotation::{self, Annotation};
use crate::clusters::Cluster;
use crate::paint;
use crate::speech::{CRASHED, number, refuse, say, told};

/// How often colours are drawn until no two are the same.
const TRIES: i32 = 100;

/// The maps at the end.
pub(super) struct Maps {
    /// The values looked at: 0 elsewhere, and in the clusters taken out by their probability.
    pub values: Vec<f32>,
    /// Each vertex's cluster, 0: none.
    pub number: Vec<i32>,
    pub header: Option<Mri>,
}

/// The -log10 of a cluster's probability with its sign; 50 for a probability of 0.
fn significance(p: &mut Process, c: &Cluster) -> f32 {
    let chance = c.p as f32;
    let v = if chance == 0.0 {
        50.0
    } else {
        -p.libmf("log10f", chance, log10f, log10f_glibc)
    };
    if c.most > 0.0 { v } else { -v }
}

impl Run<'_> {
    /// Every output after the clusters were found: the exit status.
    pub(super) fn written(
        mut self,
        clusters: &[Cluster],
        found: &Found,
        maps: Maps,
    ) -> Result<i32, Stop> {
        let o = self.o;
        self.places_file(clusters)?;
        if let Some(name) = &o.table {
            let text = self.table(clusters, found);
            if std::fs::write(path_of(name), text).is_err() {
                let text: [&[u8]; 3] = [b"ERROR: could not open ", name, b" for writing"];
                return Err(refuse(self.p, &text));
            }
        }
        if let Some(name) = &o.largest_area {
            let area = self.largest(clusters);
            let text = [&sprintf_f64(b"%10.4f", widen(area))[..], b"\n"].concat();
            self.small(name, &text)?;
        }
        let Maps {
            values,
            number,
            header,
        } = maps;
        let inside = |(&v, &n): (&f32, &i32)| if n == 0 { 0.0 } else { v };
        let kept: Vec<f32> = values.iter().zip(&number).map(inside).collect();
        if let Some(name) = &o.out {
            say(self.p, &[b"Saving thresholded output to  ", name]);
            self.map(&kept, header.as_ref(), name, &o.out_format, None)?;
        }
        let of_cluster: Vec<f32> = number.iter().map(|&n| n as f32).collect();
        // (what a label's vertices tell of themselves: FreeSurfer's last map)
        let mut last: Option<Vec<f32>> = None;
        if let Some(name) = &o.numbers {
            say(self.p, &[b"Saving cluster numbers to ", name]);
            let n = clusters.len();
            self.map(
                &of_cluster,
                header.as_ref(),
                name,
                &o.numbers_format,
                Some(n),
            )?;
            last = Some(of_cluster.clone());
        }
        if let Some(name) = &o.significance {
            say(self.p, &[b"Saving cluster pval ", name]);
            let each: Vec<f32> = clusters.iter().map(|c| significance(self.p, c)).collect();
            let of = |&n: &i32| usize::try_from(n - 1).map_or(0.0, |k| each[k]);
            let first: Vec<f32> = number.iter().map(of).collect();
            let frames = [&first, &values, &kept, &of_cluster];
            let n = values.len() as i32;
            let mut m = self.p.mri_alloc_sequence(n, 1, 1, types::FLOAT, 4)?;
            let all = frames.iter().flat_map(|f| f.iter());
            m.voxels = Some(all.flat_map(|v| v.to_le_bytes()).collect());
            let status = self.p.write_named(&mut m, name)?;
            self.wrote(status);
            last = Some(first);
        }
        self.labels(clusters, &number, &kept, last)?;
        self.annotation(clusters.len(), &number)?;
        Ok(i32::from(self.failed))
    }

    /// `--pointset`: where the largest values are.
    fn places_file(&mut self, clusters: &[Cluster]) -> Result<(), Stop> {
        let Some(name) = &self.o.points else {
            return Ok(());
        };
        let mut text = Vec::new();
        for c in clusters {
            let [x, y, z] = self.surface.position.at(c.at).map(|x| number(widen(x)));
            text.extend([&x[..], b" ", &y, b" ", &z, b"\n"].concat());
        }
        let end = format!("info\nnumpoints {}\nuseRealRAS 0\n", clusters.len());
        text.extend(end.bytes());
        if std::fs::write(path_of(name), text).is_ok() {
            return Ok(());
        }
        if told(self.p, &FS_906, "FreeSurfer's crash", "an error") {
            return Err(CRASHED);
        }
        let text = b"ERROR: sclustSaveAsPointSet(): could not open ";
        say(self.p, &[text, name]);
        self.failed = true;
        Ok(())
    }

    /// A map as a `.w` file or a volume; `clusters`: with a colour table for so many.
    fn map(
        &mut self,
        v: &[f32],
        header: Option<&Mri>,
        name: &[u8],
        format: &Name,
        clusters: Option<usize>,
    ) -> Result<(), Stop> {
        let status = if Options::paint(format) {
            paint::write(self.p, v, name)?
        } else {
            let mut m = self.row(v, header)?;
            if let Some(n) = clusters {
                let mut table = self.p.ctab_alloc(n as i32 + 1)?;
                if let Some(t) = &mut table {
                    // (FreeSurfer's program draws the colours once more)
                    self.p.ctab_unique(t, TRIES)?;
                }
                m.ct = table;
            }
            self.p.write_named(&mut m, name)?
        };
        self.wrote(status);
        Ok(())
    }

    /// `--olab`: a label a cluster.
    fn labels(
        &mut self,
        clusters: &[Cluster],
        number: &[i32],
        kept: &[f32],
        last: Option<Vec<f32>>,
    ) -> Result<(), Stop> {
        let Some(base) = &self.o.labels else {
            return Ok(());
        };
        let mut told_of = kept;
        if let Some(last) = &last
            && !clusters.is_empty()
            && told(
                self.p,
                &FS_2388,
                "the statistic is the last map's",
                "the statistic is the value",
            )
        {
            told_of = last;
        }
        let mut of: Vec<Vec<LabelPoint>> = clusters
            .iter()
            .map(|c| Vec::with_capacity(c.vertices as usize))
            .collect();
        for (v, &n) in number.iter().enumerate() {
            let Some(to) = usize::try_from(n - 1).ok().and_then(|n| of.get_mut(n)) else {
                continue;
            };
            let [x, y, z] = self.surface.position.at(v);
            to.push(LabelPoint {
                vno: v as i32,
                x,
                y,
                z,
                stat: told_of[v],
                ..LabelPoint::default()
            });
        }
        for (k, mut places) in of.into_iter().enumerate() {
            // (as many as the table's cluster of this number has, whose vertices the maps may give another: FS-2377)
            let room = clusters[k].vertices as usize;
            if places.len() > room {
                self.p.note(&FS_2378, "FreeSurfer's crash");
                let mut name = [base, format!("-{:04}.label", k + 1).as_bytes()].concat();
                // (the file it dies in is where the library writes a label of the subject)
                if let (Some(s), Some(d)) = (&self.o.subject, self.p.env.get("SUBJECTS_DIR"))
                    && !has_folder(&name)
                {
                    name = [d, b"/", s, b"/label/", &name].concat();
                }
                let _ = std::fs::write(path_of(&name), b"");
                self.p.put_err(b"malloc(): invalid size (unsorted)\n");
                return Err(Stop::Exit(crate::ABORTED));
            }
            let nowhere = LabelPoint {
                vno: -1,
                ..LabelPoint::default()
            };
            places.resize(room, nowhere);
            let n = places.len() as i32;
            let subject = self.o.subject.as_deref();
            let name = [base, format!("-{:04}.label", k + 1).as_bytes()].concat();
            let mut label = self.p.label_alloc(n, subject, Some(&name))?;
            (label.places, label.n_points) = (places, n);
            let status = self.p.label_write(&label, &name)?;
            self.wrote(status);
        }
        Ok(())
    }

    /// `--oannot`: the clusters as an annotation of random colours.
    fn annotation(&mut self, clusters: usize, number: &[i32]) -> Result<(), Stop> {
        let Some(name) = &self.o.annotation_out else {
            return Ok(());
        };
        self.p.put_out(b"Constructing output annotation\n");
        let mut table = self.p.ctab_alloc(clusters as i32 + 1)?;
        let mut colour = vec![0; clusters + 1];
        if let Some(t) = &mut table {
            for (k, e) in t.entries.iter_mut().enumerate().skip(1) {
                if let Some(e) = e {
                    e.name = format!("cluster-{k:03}").into_bytes();
                    colour[k] = rgb_to_annotation(e.rgbai[0], e.rgbai[1], e.rgbai[2]);
                }
            }
        }
        let of = number.iter().map(|&n| colour[n.max(0) as usize]).collect();
        say(self.p, &[b"Writing annotation ", name]);
        let a = Annotation { of, table };
        let status = annotation::write(self.p, &self.surface, &a, name)?;
        self.wrote(status);
        Ok(())
    }
}
