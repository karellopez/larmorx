// SPDX-License-Identifier: Apache-2.0
//! `-w`: the registration's snapshots (`specs/mri_em_register.md` §5a): the input under the present
//! transform as a volume and as three views, and the samples where it puts them.

use larmorx_core::cfmt::{Captured, Stream};
use larmorx_core::defects::FS_874;
use larmorx_fs_core::io::image::Image;
use larmorx_fs_core::maths::Returned;
use larmorx_fs_core::mri::geom::VolGeom;
use larmorx_fs_core::mri::lta::lta_type;
use larmorx_fs_core::mri::volume::Mri;
use larmorx_fs_core::volume::image::ImageOut;
use larmorx_fs_core::volume::{Dst, VolOut};
use larmorx_fs_core::{Process, Stop};
use larmorx_io::tiff::{Options, SetValue, Tiff, tag};

use super::cli::Rows;
use super::criteria::Gaussians;
use super::files::{self, Placed, Voxels};
use super::program::{file_name, matrix, named};
use super::samples::Samples;
use super::{intensity, model};
use crate::gca::Atlas;
use crate::mgh::Place;

/// A run's snapshots.
pub struct Snapshots<'a> {
    /// `-w`'s number: every how many steps of an alignment (not in alignments when negative).
    pub every: i32,
    /// The names' beginning.
    pub base: Vec<u8>,
    pub place: &'a Place,
    /// The atlas's geometry.
    pub geometry: VolGeom,
}

/// Which of the samples' volumes a snapshot writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Volumes {
    LabelsAndMeans,
    All,
}

fn made(v: VolOut) -> Option<Mri> {
    match v {
        VolOut::New(m) => Some(m),
        _ => None,
    }
}

impl Snapshots<'_> {
    fn name(&self, tail: &str) -> Vec<u8> {
        [self.base.as_slice(), tail.as_bytes()].concat()
    }

    fn write(&self, p: &mut Process, m: Mri, name: &[u8]) -> Result<(), Stop> {
        files::write(p, m, name, self.place)?;
        Ok(())
    }

    /// The input's first frame alone.
    fn first_frame(p: &mut Process, input: &Mri) -> Result<Mri, Stop> {
        let g = &input.geom;
        let n = (g.width * g.height * g.depth).max(0) as usize * input.bytes_per_vox as usize;
        let mut m = p.mri_alloc_header(g.width, g.height, g.depth, input.kind, 1)?;
        p.mri_copy_header(input, Some(&mut m))?;
        m.voxels = input.voxels.as_deref().map(|v| v[..n].to_vec());
        m.outside_val = input.outside_val;
        Ok(m)
    }

    /// The input under the transform `l`: on the atlas's axes where its voxels are smaller than the
    /// atlas's, else still with its own.
    fn aligned(&self, p: &mut Process, input: &Mri, l: &Rows) -> Result<Option<Mri>, Stop> {
        let mut m = Self::first_frame(p, input)?;
        let moved = p.mri_linear_transform(&mut m, Dst::New, Some(&matrix(l)))?;
        let Some(mut out) = made(moved) else {
            return Ok(None);
        };
        if self.smaller(&out.geom) {
            self.on_the_atlas(p, &mut out)?;
        }
        Ok(Some(out))
    }

    /// Whether a volume's voxels are smaller than the atlas's.
    fn smaller(&self, g: &VolGeom) -> bool {
        let a = &self.geometry;
        g.xsize < a.xsize || g.ysize < a.ysize || g.zsize < a.zsize
    }

    /// The atlas's axes and centre for a volume; where its voxels are smaller than the atlas's, the
    /// atlas's voxel sizes too, and its extent from the corner.
    fn on_the_atlas(&self, p: &mut Process, m: &mut Mri) -> Result<(), Stop> {
        let (own, atlas) = (m.geom.clone(), &self.geometry);
        let mut geometry = VolGeom {
            width: own.width,
            height: own.height,
            depth: own.depth,
            ..atlas.clone()
        };
        if !self.smaller(&own) {
            (geometry.xsize, geometry.ysize, geometry.zsize) = (own.xsize, own.ysize, own.zsize);
        }
        let extent = |g: &VolGeom| [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let (from, to) = (extent(&own), extent(atlas));
        if self.smaller(&own) && from != to {
            let size = m.bytes_per_vox as usize;
            let mut out = p.mri_alloc(atlas.width, atlas.height, atlas.depth, m.kind, 1, true)?;
            p.mri_copy_header(m, Some(&mut out))?;
            if let (Some(a), Some(b)) = (m.voxels.as_deref(), out.voxels.as_deref_mut()) {
                let n = from[0].min(to[0]) * size;
                for z in 0..from[2].min(to[2]) {
                    for y in 0..from[1].min(to[1]) {
                        let i = (z * from[1] + y) * from[0] * size;
                        let o = (z * to[1] + y) * to[0] * size;
                        b[o..o + n].copy_from_slice(&a[i..i + n]);
                    }
                }
            }
            *m = out;
            (geometry.width, geometry.height, geometry.depth) =
                (atlas.width, atlas.height, atlas.depth);
        }
        p.use_vol_geom(&geometry, m)
    }

    /// The three views of a volume: `cor_<name>.tif`, `sag_<name>.tif`, `hor_<name>.tif`.
    fn views(&self, p: &mut Process, m: &Mri, name: &[u8]) -> Result<(), Stop> {
        let size = p
            .env
            .get("IMAGE_SIZE")
            .map(larmorx_fs_core::clib::atoi)
            .unwrap_or(512);
        for (view, what) in ["cor", "sag", "hor"].into_iter().enumerate() {
            // (-1: the slice an image view takes by itself, whatever -debug_voxel, -lh and -rh name:
            // observed)
            let ImageOut::New(image) = p.mri_to_image_view(m, None, -1, view as i32, 0)? else {
                continue;
            };
            let mut one = p.image_alloc(image.rows, image.cols, image.pixel_format, 1, 0)?;
            (one.xsize, one.ysize) = (image.xsize, image.ysize);
            one.image = image.pixels;
            let scale = size as f32 / one.rows as f32;
            if (f64::from(scale) - 1.0).abs() > f64::from(f32::EPSILON) {
                one = p.image_rescale(&mut one, None, scale)?;
            }
            let mut file = format!("{what}_").into_bytes();
            file.extend_from_slice(name);
            file.extend_from_slice(b".tif");
            self.tiff(p, &one, &file);
        }
        Ok(())
    }

    /// An image of bytes as a TIFF file (`specs/freesurfer-io.md` §148 item 7).
    fn tiff(&self, p: &mut Process, image: &Image, name: &[u8]) {
        let path = file_name(name, self.place);
        let (path, name) = (
            String::from_utf8_lossy(&path).into_owned(),
            String::from_utf8_lossy(name).into_owned(),
        );
        let options = Options {
            upstream_defects: p.mode(),
            max_alloc: None,
            messages: Default::default(),
        };
        let mut said = Captured::default();
        let opened = Tiff::open_named(&path, &name, "w", options, &mut said);
        if let Ok(Some(mut t)) = opened {
            p.note(
                &FS_874,
                "a TIFF image's sample format (bytes are unsigned whole numbers)",
            );
            let format = if p.mode().reproduce() { 2 } else { 1 };
            let dots = |size: f32| {
                (f64::from(size.abs()) >= f64::from(f32::EPSILON))
                    .then(|| f64::from((25.4 / f64::from(size)).round() as i32))
            };
            let whole = [
                (tag::SAMPLEFORMAT, format),
                (tag::IMAGEWIDTH, i64::from(image.cols)),
                (tag::IMAGELENGTH, i64::from(image.rows)),
                (tag::ORIENTATION, 4),
                (tag::SAMPLESPERPIXEL, 1),
                (tag::SAMPLEFORMAT, format),
                (tag::BITSPERSAMPLE, 8),
                (tag::PLANARCONFIG, 1),
                (tag::PHOTOMETRIC, 1),
                (tag::RESOLUTIONUNIT, 2),
            ];
            for (tag, v) in whole {
                let _ = t.set_field(tag, SetValue::Int(v), &mut said);
            }
            for (tag, size) in [
                (tag::XRESOLUTION, image.xsize),
                (tag::YRESOLUTION, image.ysize),
            ] {
                if let Some(v) = dots(size) {
                    let _ = t.set_field(tag, SetValue::Double(v), &mut said);
                }
            }
            let _ = t.set_field(tag::COMPRESSION, SetValue::Int(32946), &mut said);
            let (stored, cols) = (image.ocols.max(0) as usize, image.cols.max(0) as usize);
            if let Some(pixels) = &image.image {
                for row in 0..image.rows.max(0) as usize {
                    let mut line = pixels[row * stored..row * stored + cols].to_vec();
                    let _ = t.write_scanline(&mut line, row as u32, 0, &mut said);
                }
            }
            t.close(&mut said);
        }
        p.put_out(said.text(Stream::Out).as_bytes());
        p.put_err(said.text(Stream::Err).as_bytes());
    }

    /// After `-insert`: the atlas's most likely means on the input's grid.
    pub fn target(
        &self,
        p: &mut Process,
        atlas: &Atlas,
        likely: &[u32],
        input: &Mri,
    ) -> Result<(), Stop> {
        let g = &input.geom;
        let extent = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let points = model::nearest_points(atlas, extent, [g.xsize, g.ysize, g.zsize]);
        let mut m = p.mri_alloc_sequence(g.width, g.height, g.depth, input.kind, input.nframes)?;
        p.mri_copy_header(input, Some(&mut m))?;
        let geometry = VolGeom {
            width: g.width,
            height: g.height,
            depth: g.depth,
            xsize: g.xsize,
            ysize: g.ysize,
            zsize: g.zsize,
            ..self.geometry.clone()
        };
        p.use_vol_geom(&geometry, &mut m)?;
        let mut bytes = Vec::new();
        for k in 0..atlas.ninputs {
            for z in 0..extent[2] {
                for y in 0..extent[1] {
                    for x in 0..extent[0] {
                        let at = [points[0][x], points[1][y], points[2][z]];
                        let i = likely[atlas.prior_index(at[0], at[1], at[2])];
                        let node = [0, 1, 2].map(|a| atlas.node_of_prior(at[a], a));
                        let class = (i != model::NONE).then(|| {
                            let n = atlas.node_index(node[0], node[1], node[2]);
                            let label = atlas.prior_label[i as usize];
                            // (the last of several classes of one label)
                            (atlas.class_start[n]..atlas.class_start[n + 1])
                                .rev()
                                .map(|c| c as usize)
                                .find(|&c| atlas.class_label[c] == label)
                        });
                        let v = class
                            .flatten()
                            .map_or(0.0, |c| atlas.class_mean[c * atlas.ninputs + k]);
                        intensity::store(&mut bytes, v, input.kind);
                    }
                }
            }
        }
        m.voxels = Some(bytes);
        let name = self.name("_target");
        self.views(p, &m, &name)?;
        let file = self.name("_target.mgz");
        named(p, "writing target volume to ", &file, "...");
        p.flush();
        self.write(p, m, &file)
    }

    /// The input before its intensities change.
    pub fn before(&self, p: &mut Process, input: &Mri, l: &Rows) -> Result<(), Stop> {
        let file = self.name("_before_intensity.mgz");
        named(p, "writing snapshot to ", &file, "...");
        p.flush();
        if let Some(mut m) = self.aligned(p, input, l)? {
            self.on_the_atlas(p, &mut m)?;
            self.write(p, m, &file)?;
        }
        Ok(())
    }

    /// The input under `l` with its views, `said` the words around its name.
    fn image(
        &self,
        p: &mut Process,
        input: &Mri,
        l: &Rows,
        step: i32,
        said: Option<(&str, &str)>,
        views_first: bool,
    ) -> Result<(), Stop> {
        let name = self.name(&format!("{step:03}"));
        let file = self.name(&format!("{step:03}.mgz"));
        let Some(mut m) = self.aligned(p, input, l)? else {
            return Ok(());
        };
        if views_first {
            self.views(p, &m, &name)?;
        }
        if let Some((before, after)) = said {
            named(p, before, &file, after);
            p.flush();
        }
        if !views_first {
            self.views(p, &m, &name)?;
        }
        self.on_the_atlas(p, &mut m)?;
        self.write(p, m, &file)
    }

    /// The samples' volumes under `l`.
    #[allow(clippy::too_many_arguments)]
    fn samples(
        &self,
        p: &mut Process,
        atlas: &Atlas,
        samples: &Samples,
        input: &Mri,
        l: &Rows,
        step: i32,
        which: Volumes,
    ) -> Result<(), Stop> {
        let g = &input.geom;
        let extent = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let n = extent.iter().product::<usize>();
        let placed = Placed::new(atlas, samples, l, extent);
        self.labels(p, &placed, input, step)?;
        if which == Volumes::All {
            let frames = intensity::frames(input);
            let gauss = Gaussians::new(samples, p.mode().reproduce());
            let v = Voxels::Reals(vec![placed.posteriors(&frames, &gauss)]);
            let m = files::volume(p, input, Some(&self.geometry), v)?;
            let file = self.name(&format!("{step:03}_pvals.mgz"));
            named(p, "writing sample pvals to ", &file, "");
            self.write(p, m, &file)?;
        }
        let m = files::volume(p, input, None, Voxels::Reals(placed.means(n)))?;
        let file = self.name(&format!("{step:03}_means.mgz"));
        named(p, "writing sample pvals to ", &file, "");
        self.write(p, m, &file)
    }

    fn labels(
        &self,
        p: &mut Process,
        placed: &Placed<'_>,
        input: &Mri,
        step: i32,
    ) -> Result<(), Stop> {
        let g = &input.geom;
        let n = (g.width * g.height * g.depth).max(0) as usize;
        let m = files::volume(p, input, None, Voxels::Bytes(placed.own_labels(n)))?;
        let file = self.name(&format!("{step:03}_fsamples.mgz"));
        named(p, "writing samples to ", &file, "");
        self.write(p, m, &file)
    }

    /// The input after its intensities changed.
    pub fn after(
        &self,
        p: &mut Process,
        (atlas, samples): (&Atlas, &Samples),
        input: &Mri,
        l: &Rows,
    ) -> Result<(), Stop> {
        self.image(p, input, l, 0, Some(("writing snapshot to ", "...")), false)?;
        self.samples(p, atlas, samples, input, l, 0, Volumes::All)
    }

    /// After the translation search.
    pub fn centred(
        &self,
        p: &mut Process,
        (atlas, samples): (&Atlas, &Samples),
        input: &Mri,
        l: &Rows,
        step: i32,
    ) -> Result<(), Stop> {
        let said = ("writing image after centering to ", "...");
        self.image(p, input, l, step, Some(said), true)?;
        self.samples(p, atlas, samples, input, l, step, Volumes::All)?;
        let mut m = input.clone();
        let moved = p.mri_inverse_linear_transform(&mut m, Dst::New, Some(&matrix(l)))?;
        if let Some(m) = made(moved) {
            let file = self.name(&format!("{step:03}.inv.mgz"));
            self.write(p, m, &file)?;
        }
        Ok(())
    }

    /// After a call of the nine-parameter search.
    pub fn searched(
        &self,
        p: &mut Process,
        (atlas, samples): (&Atlas, &Samples),
        input: &Mri,
        l: &Rows,
        step: i32,
    ) -> Result<(), Stop> {
        self.image(p, input, l, step, Some(("writing ", "")), true)?;
        let which = Volumes::LabelsAndMeans;
        self.samples(p, atlas, samples, input, l, step, which)
    }

    /// Within an alignment.
    pub fn aligning(
        &self,
        p: &mut Process,
        (atlas, samples): (&Atlas, &Samples),
        input: &Mri,
        l: &Rows,
        step: i32,
    ) -> Result<(), Stop> {
        // (resampled through a transform array without geometries, which takes the transform to the world's
        // coordinates and back)
        let mut lta = p.lta_alloc(1, None)?;
        lta.kind = lta_type::LINEAR_VOX_TO_VOX;
        let there = match p.mri_voxel_xform_to_ras_xform(input, None, Some(&matrix(l)), None)? {
            Returned::New(m) => Some(m),
            _ => None,
        };
        let back = p.mri_ras_xform_to_voxel_xform(input, None, there.as_ref())?;
        if let Some(x) = lta.xforms.first_mut() {
            x.m_l = back;
            x.kind = lta_type::LINEAR_VOX_TO_VOX;
        }
        let mut m = Self::first_frame(p, input)?;
        let moved = p.lta_transform(&mut m, None, &mut lta)?;
        if let Some(mut m) = made(moved) {
            if self.smaller(&m.geom) {
                self.on_the_atlas(p, &mut m)?;
            }
            let name = self.name(&format!("{step:03}"));
            self.views(p, &m, &name)?;
            let file = self.name(&format!("{step:03}.mgz"));
            self.write(p, m, &file)?;
        }
        let file = self.name(&format!("{step:03}_fsamples.mgz"));
        named(p, "writing transformed samples to ", &file, "....");
        p.flush();
        let g = &input.geom;
        let extent = [g.width, g.height, g.depth].map(|v| v.max(0) as usize);
        let placed = Placed::new(atlas, samples, l, extent);
        self.labels(p, &placed, input, step)?;
        p.flush();
        Ok(())
    }

    /// Once every sample is there.
    pub fn every_sample(
        &self,
        p: &mut Process,
        (atlas, samples): (&Atlas, &Samples),
        input: &Mri,
        l: &Rows,
        step: i32,
    ) -> Result<(), Stop> {
        self.image(p, input, l, step, None, true)?;
        self.samples(p, atlas, samples, input, l, step, Volumes::All)
    }

    /// After the last alignment.
    pub fn last(&self, p: &mut Process, input: &Mri, l: &Rows, step: i32) -> Result<(), Stop> {
        self.image(p, input, l, step, None, true)
    }
}
