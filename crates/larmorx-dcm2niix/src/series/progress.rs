// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! `--progress`: how far a conversion is, for programs that show it (`reportProgress`,
//! `nii_dicom_batch.cpp`): 5 % for finding the files, 45 % for their headers, the rest for the images.

use std::time::Instant;

use larmorx_core::cfmt;

use crate::message::{F, Messages, text};

const FOUND: f32 = 0.05;
const READ: f32 = 0.45;
const CONVERTED: f32 = 0.5;

/// How far a conversion is.
#[derive(Debug)]
pub(super) struct Progress {
    level: u8,
    /// The percentage told last.
    told: Option<i32>,
    since: Instant,
}

impl Progress {
    pub fn begin(level: u8, log: &mut Messages) -> Progress {
        let mut out = Progress {
            level,
            told: None,
            since: Instant::now(),
        };
        out.tell(0.0, log);
        out
    }

    fn tell(&mut self, share: f32, log: &mut Messages) {
        let percent = (100.0 * f64::from(share)).round() as i32 / 5 * 5;
        if self.level == 0 || self.told == Some(percent) {
            return;
        }
        self.told = Some(percent);
        let share = cfmt::g(f64::from(percent as f32) / 100.0, 6);
        log.out(text!["Progress: ", share, "\n"]);
    }

    fn stage(&mut self, what: &str, log: &mut Messages) {
        if self.level > 1 {
            let seconds = self.since.elapsed().as_secs_f64();
            log.out(text![what, " required ", F(seconds), " seconds.\n"]);
        }
        self.since = Instant::now();
    }

    pub fn found(&mut self, log: &mut Messages) {
        self.stage("Stage 1 (Count number of DICOMs)", log);
        self.tell(FOUND, log);
    }

    /// `i` of `n` headers are read.
    pub fn read(&mut self, i: usize, n: usize, log: &mut Messages) {
        self.tell(FOUND + READ * i as f32 / n as f32, log);
    }

    pub fn all_read(&mut self, log: &mut Messages) {
        self.stage("Stage 2 (Read DICOM headers, Convert 4D)", log);
    }

    /// `i` of `n` files are images.
    pub fn converted(&mut self, i: usize, n: usize, log: &mut Messages) {
        self.tell(FOUND + READ + CONVERTED * i as f32 / n as f32, log);
    }

    pub fn end(&mut self, log: &mut Messages) {
        self.stage("Stage 3 (Convert 2D and 3D images)", log);
        self.tell(1.0, log);
    }
}
