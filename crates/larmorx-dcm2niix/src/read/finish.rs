// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! What follows once every element is read: the counts of slices and volumes, the makers' special
//! cases, the keys the images of a series are sorted by.

use larmorx_core::defects;

use super::Reader;
use super::value::{atof, numbers};
use crate::code::{self, Compression, Manufacturer, Modality};
use crate::crc::crc32;
use crate::csa::whole;
use crate::header::{MAX_DIMENSIONS, MAX_FRAMES};
use crate::matrix::nearly;
use crate::message::{G, Gs, text};
use crate::tags;
use crate::text::{ROOM, Text};

/// Characters of a year, month and day.
const DATE: usize = 8;

/// Equal within a `float`'s epsilon.
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() <= f32::EPSILON
}

/// `atof` of a text.
fn number(t: &Text) -> f64 {
    atof(t.as_bytes())
}

/// Whether both numbers are above 0 and the first is a multiple of the second.
fn divides(whole: i32, part: i32) -> bool {
    part > 0 && whole % part == 0
}

impl Reader<'_> {
    /// `end`: where the last element ends; `last`: its length.
    pub(super) fn finish(&mut self, end: u64, last: u32) {
        self.voxels(end, last);
        self.times();
        self.slices();
        self.check_voxel_size();
        if self.sampling_alone && self.d.percent_sampling != 0.0 {
            self.notices.add(
                &defects::DCM_04,
                "a percent sampling (0018,0093) without a percent phase field of view",
            );
        }
        self.reject_colours();
        self.mosaics();
        self.names();
        self.volumes_of_frames();
        self.report();
        if self.d.echo_train_length == 0 && self.echo_train_length_philips != 0 {
            self.d.echo_train_length = self.echo_train_length_philips;
        }
        self.order_frames();
        self.series();
        self.canon_gradient();
        self.ge_cycling();
        self.keys();
    }

    /// Whether the pieces are those of JPEG images, which the original does not put together.
    fn in_pieces(&mut self) -> bool {
        let scheme = self.d.compression_scheme;
        let jpeg = !matches!(
            scheme,
            Compression::None | Compression::Rle | Compression::PmsctRle1
        );
        if self.fragments < self.number_of_frames || !jpeg {
            return false;
        }
        self.notices.add(
            &defects::DCM_125,
            "a compressed image that lies in several pieces",
        );
        self.notices.fix()
    }

    /// Where the voxels are.
    fn voxels(&mut self, end: u64, last: u32) {
        let fragments = self.fragments;
        if self.first_fragment > 0 {
            if fragments > 1
                && fragments == self.number_of_frames
                && (fragments as usize) < MAX_FRAMES
            {
                self.log.warning(text![
                    "Compressed image stored as ",
                    fragments,
                    " fragments: if conversion fails decompress with gdcmconv, Osirix, dcmdjpeg or dcmjp2k ",
                    self.name,
                    "\n"
                ]);
                self.d.image_start = self.first_fragment;
            } else if fragments > 1 && self.in_pieces() {
                self.d.image_start = self.first_fragment;
            } else if fragments > 1 {
                self.log.error(text![
                    "Compressed image stored as ",
                    fragments,
                    " fragments: decompress with gdcmconv, Osirix, dcmdjpeg or dcmjp2k ",
                    self.name,
                    "\n"
                ]);
            } else {
                self.d.image_start = self.first_fragment;
            }
        } else if self.encapsulated && self.d.image_start < 128 {
            self.log.warning(text![
                "DICOM violation (contact vendor): compressed image without image fragments, assuming image offset defined by 0x7FE0,x0010: ",
                self.name,
                "\n"
            ]);
            self.d.image_start = self.encapsulated_at;
        } else if !self.encapsulated && self.d.image_start < 128 {
            // The last element may hold the voxels under another number.
            let [_, x, y, ..] = self.d.xyz_dim;
            let expected = (self.d.bits_allocated >> 3)
                .wrapping_mul(self.d.samples_per_pixel)
                .wrapping_mul(x)
                .wrapping_mul(y);
            if last as i32 >= expected && x > 1 && y > 1 {
                self.log.out(text![
                    "Assuming final tag is Pixel Data (7fe0,0010) (issue 639)\n"
                ]);
                let mut start = end.wrapping_sub(u64::from(last));
                if self.segment.0 > 0 {
                    self.notices.add(
                        &defects::DCM_08,
                        "the voxels lie past the first 1,000,000 bytes, under another element",
                    );
                    if !self.fix() {
                        start = start.wrapping_sub(self.segment.0);
                    }
                }
                self.d.image_start = start as i32;
            }
        }
        if self.maker() == Manufacturer::Ge && self.d.group_delay > 0.0 {
            self.d.tr += self.d.group_delay;
        }
        if self.d.modality == Modality::Pt && self.pet_image_index > 0 {
            self.d.image_num = self.pet_image_index;
        }
        if self.d.has_overlay {
            let differs = |overlay: i32, image: i32| overlay > 0 && image != overlay;
            self.overlay_ok &= !differs(self.overlay_cols, self.d.xyz_dim[1]);
            self.overlay_ok &= !differs(self.overlay_rows, self.d.xyz_dim[2]);
            self.d.has_overlay = self.overlay_ok;
        }
    }

    fn times(&mut self) {
        // Recent Philips files give one date and time (0008,002a).
        let both = self.acquisition_date_time.as_bytes();
        if both.len() > DATE + 5
            && same(self.d.acquisition_time as f32, 0.0)
            && same(self.d.acquisition_date as f32, 0.0)
        {
            self.d.acquisition_date = atof(&both[..DATE]);
            self.d.acquisition_time = atof(&both[DATE..]);
        }
        self.d.date_time = number(&self.d.study_date) * 1_000_000.0 + number(&self.d.study_time);
    }

    /// How many slices the acquisition has.
    fn slices(&mut self) {
        let ge = self.maker() == Manufacturer::Ge;
        let philips = self.maker() == Manufacturer::Philips;
        if philips && self.d.locations_in_acquisition == 0 {
            self.d.locations_in_acquisition = self.locations_philips;
        }
        if ge && self.images_in_acquisition > 0 {
            self.d.locations_in_acquisition = self.images_in_acquisition; // more, if interpolated
        }
        let locations = self.d.locations_in_acquisition;
        if ge && locations > 0 && self.locations_ge > 0 && locations != self.locations_ge {
            if self.prefs.verbose != 0 {
                self.log.out(text![
                    "Check number of slices, discrepancy between tags (0020,1002; 0021,104F; 0054,0081) (",
                    self.locations_ge,
                    " vs ",
                    locations,
                    ") ",
                    self.name,
                    "\n"
                ]);
            }
            let zip = whole(f64::from((self.d.xyz_mm[3] / self.d.z_spacing).round()));
            if zip > 1 {
                self.d.interp_3d = zip;
                self.locations_ge = self.locations_ge.wrapping_mul(zip);
            }
            if self.ge_field_map {
                // A field map in Hz, then its magnitude image.
                let map = self.d.image_num <= self.locations_ge;
                self.d.is_real_phase_map_hz = map;
                self.d.has_real = map;
            }
            if self.locations_ge < locations {
                self.d.locations_in_acquisition_conflict = locations;
                self.d.locations_in_acquisition = self.locations_ge;
            } else {
                self.d.locations_in_acquisition_conflict = self.locations_ge;
            }
        }
        if ge && self.d.locations_in_acquisition == 0 {
            self.d.locations_in_acquisition = self.locations_ge;
        }
        if self.d.z_spacing > 0.0 {
            self.d.xyz_mm[3] = self.d.z_spacing; // the thickness may leave out a gap
        }
        if philips && self.positions > self.d.xyz_dim[3] {
            self.d.csa.num_dti = self.d.xyz_dim[3];
            self.log.out(text![
                "Please check slice thicknesses: Philips R3.2.2 bug can disrupt estimation (",
                self.positions,
                " positions reported for ",
                self.d.xyz_dim[3],
                " slices)\n"
            ]);
        }
        let [_, x, y, ..] = self.d.xyz_dim;
        self.d.is_valid |= self.d.image_start > 144 && x > 1 && y > 1;
    }

    fn check_voxel_size(&mut self) {
        const LEAST: f32 = f32::EPSILON;
        let [_, x, y, z] = &mut self.d.xyz_mm;
        if *x > LEAST && *y < LEAST {
            self.log.out(text!["Please check voxel size\n"]);
            *y = *x;
        }
        if *y > LEAST && *x < LEAST {
            self.log.out(text!["Please check voxel size\n"]);
            *x = *y;
        }
        if *z < LEAST {
            self.log.out(text![
                "Unable to determine slice thickness: please check voxel size\n"
            ]);
            *z = 1.0;
        }
    }

    fn reject_colours(&mut self) {
        if self.palette {
            self.d.is_valid = false;
            self.d.is_derived = true;
            self.log.warning(text![
                "Photometric Interpretation 'PALETTE COLOR' not supported\n"
            ]);
        }
        if self.has_bmatrix && !self.has_bvec {
            self.log.warning(text![
                "Underspecified BMatrix without BVector (issue 265)\n"
            ]);
        }
        if self.d.compression_scheme == Compression::JpegLossy && self.d.bits_allocated > 8 {
            self.log.error(text![
                "Unable to decode ",
                self.d.bits_allocated,
                "-bit images with Transfer Syntax 1.2.840.10008.1.2.4.51, decompress with dcmdjpg or gdcmconv\n"
            ]);
            self.d.is_valid = false;
        }
    }

    /// The slices of a mosaic whose header does not tell them.
    fn mosaics(&mut self) {
        let [_, x, y, ..] = self.d.xyz_dim;
        let (rows, lines) = (self.frequency_rows, self.d.phase_encoding_lines);
        if self.mosaic
            && self.d.csa.mosaic_slices < 1
            && self.images_in_mosaic < 1
            && !self.interpolated
            && divides(x, rows)
            && divides(y, lines)
            && x / rows > 2
            && y / lines > 2
        {
            self.images_in_mosaic = (x / rows) * (y / lines);
            self.log.warning(text![
                "Guessing this is a mosaic up to ",
                self.images_in_mosaic,
                " slices (issue 337).\n"
            ]);
        }
        if self.images_in_mosaic > 1 && self.d.csa.mosaic_slices < 1 {
            self.d.csa.mosaic_slices = self.images_in_mosaic;
        }
        if self.d.is_xa10a {
            self.d.manufacturer = Manufacturer::Siemens; // its mosaics leave the maker out
        }
        let siemens = self.maker() == Manufacturer::Siemens;
        let steps = self.d.phase_encoding_steps;
        if siemens
            && self.mosaic
            && self.d.csa.mosaic_slices < 1
            && divides(x, steps)
            && divides(y, steps)
        {
            self.d.csa.mosaic_slices = (x / steps) * (y / steps);
            self.log.warning(text![
                "Mosaic inferred without CSA header (check number of slices and spatial orientation)\n"
            ]);
        }
        if self.mosaic && self.d.csa.mosaic_slices < 1 {
            if self.d.is_xa10a {
                self.d.csa.mosaic_slices = -1;
            } else {
                self.log.warning(text![
                    "0008,0008=MOSAIC but number of slices not specified: ",
                    self.name,
                    "\n"
                ]);
            }
        }
        if siemens && self.d.csa.dti_v[1..].iter().all(|&g| g < -1.0) {
            self.d.csa.dti_v[0] = 0.0; // impossible directions at b = 0
        }
    }

    /// Texts that stand in for missing ones.
    fn names(&mut self) {
        let d = &mut self.d;
        if d.scanning_sequence.is_empty() && self.scanning_sequence_siemens.len() > 1 {
            d.scanning_sequence = self.scanning_sequence_siemens.clone();
        }
        if d.scan_options.is_empty() && self.scan_options_siemens.len() > 1 {
            d.scan_options = self.scan_options_siemens.clone();
        }
        if d.protocol_name.is_empty() && d.series_description.len() > 1 {
            d.protocol_name = d.series_description.clone();
        }
        if d.protocol_name.len() > 1 && self.moco {
            d.protocol_name.push(b"_MoCo");
            // A long name runs over into the text that follows it in memory (DCM-15).
            if d.protocol_name.len() >= ROOM {
                self.notices.add(
                    &defects::DCM_15,
                    "a protocol name of more than 60 characters",
                );
                if self.notices.reproduce() {
                    d.sequence_variant = Text::from_c(&d.protocol_name.as_bytes()[ROOM..]);
                }
            }
        }
        if d.protocol_name.is_empty()
            && d.sequence_name.len() > 1
            && d.manufacturer != Manufacturer::Siemens
        {
            d.protocol_name = d.sequence_name.clone();
        }
    }

    /// The frames of the file as slices and volumes.
    fn volumes_of_frames(&mut self) {
        let dim = &mut self.d.xyz_dim;
        if self.number_of_frames == 0 {
            self.number_of_frames = dim[3];
        }
        if self.dynamic_scans < 1 && self.max_temporal_index > self.min_temporal_index {
            self.dynamic_scans = self.max_temporal_index - self.min_temporal_index + 1;
        }
        let split = |dim: &mut [i32; 5], volumes: i32| {
            if volumes > 1 && dim[4] < 2 && dim[3] > 1 && dim[3] % volumes == 0 {
                dim[3] /= volumes;
                dim[4] = volumes;
            }
        };
        let locations = self.locations_philips;
        if divides(dim[3], locations) {
            dim[4] = dim[3] / locations;
            dim[3] = locations;
        } else {
            split(dim, self.dynamic_scans);
        }
        split(
            dim,
            self.max_segment
                .wrapping_sub(self.min_segment)
                .wrapping_add(1),
        );
        let stack = self.frames.max_in_stack;
        if stack > 1 && dim[4] < 2 && dim[3] > 1 && dim[3] % stack == 0 {
            dim[4] = dim[3] / stack;
            dim[3] = stack;
        }
        let (first, last) = (self.frames.first, self.frames.last);
        if first.known() && last.known() {
            self.d.patient_position_last = last.0;
        }
        if first.known() {
            self.d.patient_position = first.0;
        }
        let dim = &mut self.d.xyz_dim;
        if self.number_of_frames > 1 && locations > 0 && self.number_of_frames % locations != 0 {
            self.log.warning(text![
                "Number of frames (",
                self.number_of_frames,
                ") not divisible by locations in acquisition (2001,1018) ",
                locations,
                " (issue 515)\n"
            ]);
            dim[4] = dim[3] / locations;
            dim[3] = locations;
            dim[0] = self.number_of_frames;
        }
        if self.b0_philips >= 0.0 && self.d.csa.num_dti == 0 {
            self.d.csa.dti_v[0] = self.b0_philips; // Siemens XA saved as classic files
            self.d.csa.num_dti = 1;
        }
    }

    /// What was found, with `--verbose 1`.
    fn report(&mut self) {
        if self.prefs.verbose == 0 {
            return;
        }
        let d = &self.d;
        let log = &mut self.log;
        log.out(text!["DICOM file: ", self.name, "\n"]);
        log.out(text![
            " patient position (0020,0032)\t",
            Gs(&d.patient_position[1..], "\t"),
            "\n"
        ]);
        if self.frames.last.known() {
            log.out(text![
                " patient position end (0020,0032)\t",
                Gs(&self.frames.last.0[1..], "\t"),
                "\n"
            ]);
        }
        log.out(text![
            " orient (0020,0037)\t",
            Gs(&d.orient[1..], "\t"),
            "\n"
        ]);
        let [_, x, y, z, t] = d.xyz_dim;
        log.out(text![
            " acq ",
            d.acquisition_num,
            " img ",
            d.image_num,
            " ser ",
            d.series_num,
            " dim ",
            format!("{x}x{y}x{z}x{t}"),
            " mm ",
            Gs(&d.xyz_mm[1..], "x"),
            " offset ",
            d.image_start,
            " loc ",
            d.locations_in_acquisition,
            " valid ",
            d.is_valid,
            " ph ",
            d.has_phase,
            " mag ",
            d.has_magnitude,
            " nDTI ",
            d.csa.num_dti,
            " 3d ",
            d.is_3d_acq,
            " bits ",
            d.bits_allocated,
            " littleEndian ",
            d.is_little_endian,
            " echo ",
            d.echo_num,
            " coilCRC ",
            d.coil_crc as i32,
            " TE ",
            G(f64::from(d.te)),
            " TR ",
            G(f64::from(d.tr)),
            "\n"
        ]);
        if d.csa.dti_v[0] > 0.0 {
            log.out(text![" DWI bxyz ", Gs(&d.csa.dti_v, " "), "\n"]);
        }
    }

    /// The series' and the image's numbers.
    fn series(&mut self) {
        let frames = self.frames.list.len();
        if self.d.csa.num_dti >= MAX_FRAMES as i32 {
            self.log.error(text![
                "Unable to convert DTI [recompile with increased kMaxDTI4D] detected=",
                self.d.csa.num_dti,
                ", max = ",
                MAX_FRAMES,
                "\n"
            ]);
            self.d.csa.num_dti = 0;
        }
        if self.has_directionality && self.d.csa.num_dti < 1 {
            self.d.csa.num_dti = 1;
        }
        if self.d.is_valid && !self.has_instance_number {
            self.log.warning(text![
                "Instance number (0020,0013) not found: ",
                self.name,
                "\n"
            ]);
            let crc = (self.d.instance_uid_crc as i32).wrapping_abs() % i32::MAX;
            self.d.image_num = if crc == 0 { 1 } else { crc };
        }
        let philips = self.maker() == Manufacturer::Philips;
        if frames < 1 && philips && self.d.series_num > 99999 && self.philips_b_value_number > 0 {
            // Classic Philips diffusion files: only this number tells the volumes apart.
            self.d.series_num += i64::from(self.philips_b_value_number.wrapping_mul(1000));
        }
        // Siemens XA: fewer slices than the ICE dimensions tell, a partial volume.
        let slices = self.d.xyz_dim[3];
        let told = if self.frames_ice_dims < 2 {
            0
        } else {
            self.frames_ice_dims
        };
        if told > 0 && slices > 1 && slices != told {
            self.log.warning(text![
                "Series ",
                self.d.series_num,
                " includes partial volume (issue 742): ",
                slices,
                " slices acquired but ICE dims (0021,118e) specifies ",
                told,
                " \n"
            ]);
            self.d.series_num += 1000;
            self.d.is_derived = true;
        }
        let siemens = self.maker() == Manufacturer::Siemens;
        let further = |image: i32, by: i64| (i64::from(image).wrapping_add(by * 1000)) as i32;
        if siemens && self.d.sequence_name.contains("fldyn3d1") {
            // Dynamic contrast series are one image.
            if self.d.is_xa10a {
                self.d.image_num = self
                    .d
                    .image_num
                    .wrapping_add(self.d.acquisition_num.wrapping_mul(1000));
            } else {
                self.d.is_stackable_series = true;
                self.d.image_num = further(self.d.image_num, self.d.series_num);
                self.d.series_instance_uid = self.d.study_instance_uid.clone();
                self.d.series_uid_crc = crc32(self.d.protocol_name.as_bytes());
            }
        }
        if self.frame_number_in_series >= 0 {
            self.d.image_num = self.frame_number_in_series;
        }
        if self.dynamic_scan_trigger() || self.d.phase_number > 0 {
            self.d.trigger_delay_time = 0.0;
        }
        if siemens
            && self.series_time.len() > 1
            && self.siemens_xa
            && self.d.xyz_dim[3] == 1
            && self.d.xyz_dim[4] < 2
        {
            // XA images saved as classic files.
            self.d.is_stackable_series = true;
            self.d.image_num = further(self.d.image_num, self.d.series_num);
            self.d.series_instance_uid = self.series_time.clone();
            self.d.series_uid_crc = crc32(self.series_time.as_bytes());
        }
    }

    /// Canon writes the gradient in the image's own axes into its comment: `b=1000(0.5,-0.5,0.7)`.
    fn canon_gradient(&mut self) {
        let canon = matches!(self.maker(), Manufacturer::Toshiba | Manufacturer::Canon);
        if canon && self.b0_philips > 0.0 {
            let begin = format!("b={}(", whole(f64::from(self.b0_philips).round()));
            let comment = self.d.image_comments.as_bytes();
            if self.d.image_comments.contains(&begin) {
                let mut direction: Vec<u8> = comment.get(begin.len()..).unwrap_or(&[]).to_vec();
                for c in &mut direction {
                    if !(c.is_ascii_digit() || matches!(c, b'.' | b'-')) {
                        *c = b' ';
                    }
                }
                direction.push(b' ');
                let mut v = [0f32; 4];
                numbers(&direction, &mut v, true); // no separator but blanks is left
                self.d.csa.dti_v = [self.b0_philips, v[2], v[1], v[3]];
                self.d.manufacturer = Manufacturer::Canon;
                self.d.csa.num_dti = 1;
            }
        }
        if self.dicomanon && self.matlab {
            // Its series UIDs are scrambled: the study's date and time stand in.
            let mut uid = self.d.study_date.clone();
            uid.push(self.d.study_time.as_bytes());
            self.d.series_instance_uid = uid;
            self.d.series_uid_crc = crc32(self.d.series_instance_uid.as_bytes());
        }
        if self.maker() == Manufacturer::Siemens
            && (self.d.series_description.contains("AAHScout")
                || self.d.protocol_name.contains("AAHScout")
                || self.d.sequence_name.contains("fl2d1"))
        {
            self.d.is_localizer = true;
        }
    }

    /// GE's gradient cycling, polarity pairs and other cases.
    fn ge_cycling(&mut self) {
        let ge = self.maker() == Manufacturer::Ge;
        let (file, mode, derating) = (self.user_data_11, self.user_data_12, self.user_data_15);
        if self.d.epi_version_ge == code::GE_EPI_EPI2 || self.d.internal_epi_version_ge == 2 {
            self.d.tensor_file_ge = file;
            let model = &self.d.manufacturers_model_name;
            let premier = model.contains("Premier");
            let others = model.contains("UHP") || model.contains("7.0T");
            let off = (premier && nearly(derating, 0.72))
                || (others && (0.5..=1.0).contains(&f64::from(derating)));
            self.d.diff_cycling_mode_ge = if !premier && !others {
                code::GE_CYCLING_OFF
            } else if off {
                code::GE_CYCLING_SPOFF
            } else if mode == 2 || mode == 3 {
                if file == 0 {
                    self.d.tensor_file_ge = mode;
                }
                mode // every second or third repetition
            } else {
                code::GE_CYCLING_ALLTR
            };
        }
        if self.d.accel_factor_pe < self.accel_in_plane && self.accel_in_plane > 1.0 {
            self.d.accel_factor_pe = self.accel_in_plane;
        }
        let d = &mut self.d;
        if d.is_diffusion && ge {
            // Other GE scans can tell a b-value of 0.
            d.is_diffusion = d.internal_epi_version_ge == code::GE_EPI_EPI2
                || d.epi_version_ge == code::GE_EPI_EPI2;
        }
        let odd = self.volume_number > 0 && self.volume_number % 2 == 1;
        let even = self.volume_number > 0 && self.volume_number % 2 == 0;
        if d.epi_version_ge == code::GE_EPI_PEPOLAR_FWD {
            d.epi_version_ge = match mode {
                1 => code::GE_EPI_PEPOLAR_REV,
                2 if odd => code::GE_EPI_PEPOLAR_REV_FWD_FLIP,
                2 => code::GE_EPI_PEPOLAR_REV_FWD,
                3 if even => code::GE_EPI_PEPOLAR_FWD_REV_FLIP,
                3 => code::GE_EPI_PEPOLAR_FWD_REV,
                _ => code::GE_EPI_PEPOLAR_FWD,
            };
        }
        let flipped = [
            code::GE_EPI_PEPOLAR_REV,
            code::GE_EPI_PEPOLAR_FWD_REV_FLIP,
            code::GE_EPI_PEPOLAR_REV_FWD_FLIP,
        ];
        if flipped.contains(&d.epi_version_ge) {
            if d.epi_version_ge != code::GE_EPI_PEPOLAR_REV {
                d.series_num += 1000;
            }
            d.phase_encoding_ge = match d.phase_encoding_ge {
                code::GE_POLARITY_UNFLIPPED => code::GE_POLARITY_FLIPPED,
                code::GE_POLARITY_FLIPPED => code::GE_POLARITY_UNFLIPPED,
                other => other,
            };
        }
        if d.manufacturer == Manufacturer::Uih && d.sequence_name.contains("gre_fsp") {
            d.echo_train_length = 0; // a 3D T1 image, not an EPI
        }
    }

    /// The keys the images are sorted by, and the last corrections.
    fn keys(&mut self) {
        if !self.d.is_localizer && self.interpolated && self.d.image_num <= 1 {
            self.log.warning(text![
                "interpolated protocol '",
                self.prefs
                    .told(tags::PROTOCOL_NAME, self.d.protocol_name.as_bytes()),
                "' may be unsuitable for dwidenoise/mrdegibbs. ",
                self.name,
                "\n"
            ]);
        }
        let frames = self.frames.list.len();
        let d = &mut self.d;
        let index = &mut d.dimension_index_values;
        let series_crc = crc32(d.series_instance_uid.as_bytes());
        if frames + 3 < MAX_DIMENSIONS && d.raw_data_run_number > 0 {
            index[MAX_DIMENSIONS - 4] = d.raw_data_run_number as u32;
        }
        if frames + 2 < MAX_DIMENSIONS {
            index[MAX_DIMENSIONS - 3] = d.instance_uid_crc;
        }
        if frames + 1 < MAX_DIMENSIONS {
            index[MAX_DIMENSIONS - 2] = d.echo_num as u32;
        }
        if frames < MAX_DIMENSIONS {
            index[MAX_DIMENSIONS - 1] = series_crc;
        }
        if d.is_valid && d.series_uid_crc == 0 {
            // No series UID: the series number instead, if there is one.
            d.series_uid_crc = if d.series_num < 1 {
                1
            } else {
                d.series_num as u32
            };
        }
        if d.series_num < 1 {
            d.series_num = i64::from(series_crc);
        }
        self.base_name();
        let d = &mut self.d;
        d.csa.multi_band_factor = d.csa.multi_band_factor.max(self.multi_band_factor);
        let ge = d.manufacturer == Manufacturer::Ge;
        let (image, series) = (self.diffusion_type_ge, self.series_diffusion_type_ge);
        if ge && ((image > 0 && image != 16 && image != 14) || (series > 0 && series != 16)) {
            d.number_of_diffusion_direction_ge = 0; // not a tensor
        }
        let weighted = !same(d.csa.dti_v[0], 0.0) && d.csa.dti_v[1..].iter().all(|&g| same(g, 0.0));
        if ge && self.neologica && weighted {
            self.log.warning(text![
                "GE DWI vectors may have been removed by Neologica DICOM Anonymizer Pro (Issue 542)\n"
            ]);
        }
        if weighted {
            // Philips' trace images among the diffusion images.
            self.gradient_orientation_number = MAX_FRAMES as i32 + 1;
        }
        d.phase_number = d.phase_number.max(self.philips_b_value_number);
        d.raw_data_run_number = d
            .raw_data_run_number
            .max(self.volume_number)
            .max(self.gradient_orientation_number);
        let last = self
            .frames
            .indices
            .filter(|&n| n > 1)
            .map(|n| d.dimension_index_values[n - 1]);
        if let Some(last) = last.filter(|&last| last > 0)
            && d.raw_data_run_number < 0
            && d.manufacturer == Manufacturer::Philips
        {
            d.raw_data_run_number = last as i32; // enhanced files split into classic ones
        }
        if self.philips_volume_number > 0 {
            d.raw_data_run_number = self.philips_volume_number;
            d.phase_number = 0;
        }
        match d.phase_encoding_ge {
            code::GE_POLARITY_UNFLIPPED => d.csa.phase_encoding_direction_positive = 1,
            code::GE_POLARITY_FLIPPED => d.csa.phase_encoding_direction_positive = 0,
            _ => {}
        }
        // Several levels for several parts of the body: the highest.
        d.sar = self.max_sar.max(f64::from(d.sar)) as f32;
        if self.orient_varies {
            d.is_valid = false;
        }
        if self.has_directionality {
            d.is_vector_from_bmatrix = false;
        }
        if d.bits_stored == 1 && self.high_bit != 0 {
            self.log.warning(text![
                "1-bit binary with high bit = ",
                self.high_bit,
                " not supported (issue 572)\n"
            ]);
            d.is_valid = false;
        }
        if d.is_localizer && d.series_description.contains("b1map") {
            d.is_localizer = false;
        }
        if self.table_delta_alone {
            self.notices.add(
                &defects::DCM_11,
                "a table's shift without its position (0043,10b2)",
            );
        }
    }

    /// The file's name without its folder, 65 characters at most.
    fn base_name(&mut self) {
        let from = self
            .name
            .iter()
            .rposition(|&b| b == b'/' || b == b'\\')
            .map_or(0, |i| i + 1);
        let base = &self.name[from..];
        if base.len() >= ROOM - 1 {
            // The original leaves the text without its end (DCM-12).
            self.notices
                .add(&defects::DCM_12, "a file name of 65 characters or more");
        }
        self.d.image_base_name = Text::from_c(&base[..base.len().min(ROOM - 1)]);
        let joined = &mut self.d.phase_encoding_direction_displayed_uih;
        if self.notices.reproduce() && joined.len() >= ROOM {
            // Past its own array the joined name is the file's name, written there last.
            joined.truncate(ROOM);
            joined.push(self.d.image_base_name.as_bytes());
        }
    }
}
