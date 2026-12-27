// SPDX-License-Identifier: Apache-2.0
//! The program's random numbers (`specs/freesurfer-core.md` §9), from a state that can be kept and taken back.

use larmorx_core::vnl_random::VnlRandom;
use larmorx_fs_core::{Process, Stop};

/// One stream of draws.
#[derive(Clone, Debug)]
pub(crate) struct Draws(VnlRandom);

impl Draws {
    /// The stream of the process, from where it stands: seeded as FreeSurfer seeds it where no seed was given.
    pub fn new(p: &mut Process) -> Result<Draws, Stop> {
        let seeded = p.random_seed() != 0;
        let mut done = p.random_calls();
        if !seeded {
            p.random_number(0.0, 1.0)?;
            done = p.random_calls() - 1;
        }
        let mut g = VnlRandom::new(0);
        g.reseed(p.random_seed() as u64);
        for _ in 0..done {
            g.drand64(0.0, 1.0);
        }
        Ok(Draws(g))
    }

    /// The stream of the seed 0.
    pub fn none() -> Draws {
        Draws(VnlRandom::new(0))
    }

    /// A number from `low` up to `high`, drawn in single precision.
    #[inline(always)]
    pub fn next(&mut self, low: f64, high: f64) -> f64 {
        f64::from(self.0.drand64(0.0, 1.0) as f32) * (high - low) + low
    }
}
