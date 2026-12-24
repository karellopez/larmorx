// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Private groups an archive has moved: a creator element (gggg,0010 to 00ff) names the block its
//! maker's elements stand in, which is not always the block the maker uses.

use larmorx_core::defects::{self, Notices};

use super::value::Value;
use crate::message::{Messages, text};
use crate::tags::tag;

/// Blocks one file may move.
const MOST: usize = 16;

#[derive(Default)]
pub(crate) struct Remap(Vec<(u32, u32)>);

/// The blocks the makers use: the creator's name holds the texts of the first column.
const BLOCKS: [(&[&str], u32); 22] = [
    (&["SIEMENS MR HEADER"], tag(0x0019, 0x1000)),
    (&["SIEMENS MR SDS 01"], tag(0x0021, 0x1000)),
    (&["SIEMENS MR SDI 02"], tag(0x0021, 0x1100)),
    (&["SIEMENS CSA HEADER"], tag(0x0029, 0x1000)),
    (&["SIEMENS MR HEADER"], tag(0x0051, 0x1000)),
    (&["GEMS_ACQU_01"], tag(0x0019, 0x1000)),
    (&["GEMS_RELA_01"], tag(0x0021, 0x1000)),
    (&["GEMS_SERS_01"], tag(0x0025, 0x1000)),
    (&["GEMS_PARM_01"], tag(0x0043, 0x1000)),
    (&["ELSCINT1"], tag(0x07a1, 0x1000)),
    (&["ELSCINT1"], tag(0x07a3, 0x1000)),
    (&["PHILIPS IMAGING", "DD 001"], tag(0x2001, 0x1000)),
    (&["PHILIPS IMAGING", "DD 002"], tag(0x2001, 0x1100)),
    (&["PHILIPS IMAGING", "DD 003"], tag(0x2001, 0x1200)),
    (&["PHILIPS IMAGING", "DD 004"], tag(0x2001, 0x1300)),
    (&["PHILIPS IMAGING", "DD 005"], tag(0x2001, 0x1400)),
    (&["PHILIPS MR IMAGING", "DD 001"], tag(0x2005, 0x1000)),
    (&["PHILIPS MR IMAGING", "DD 002"], tag(0x2005, 0x1100)),
    (&["PHILIPS MR IMAGING", "DD 003"], tag(0x2005, 0x1200)),
    (&["PHILIPS MR IMAGING", "DD 004"], tag(0x2005, 0x1300)),
    (&["PHILIPS MR IMAGING", "DD 005"], tag(0x2005, 0x1400)),
    (&["IMAGE PRIVATE HEADER"], tag(0x0065, 0x1000)),
];

impl Remap {
    /// The element `element` stands for; a creator element moves its block.
    pub fn apply(
        &mut self,
        element: u32,
        value: &mut Value,
        verbose: i32,
        log: &mut Messages,
        notices: &mut Notices,
    ) -> u32 {
        let number = element >> 16;
        if (0x10..=0xff).contains(&number) {
            self.creator(element, value, verbose, log, notices);
            return element;
        }
        let block = element & 0xff00_ffff;
        let mut to = 0;
        for (from, home) in &self.0 {
            if block == from & 0xff00_ffff {
                to = home + (element & 0x00ff_0000);
            }
        }
        if to == 0 {
            return element;
        }
        if verbose > 1 {
            log.out(text![format!(
                "remapping {:04x},{:04x} -> {:04x},{:04x}\n",
                element & 0xffff,
                number,
                to & 0xffff,
                to >> 16
            )]);
        }
        to
    }

    fn creator(
        &mut self,
        element: u32,
        value: &mut Value,
        verbose: i32,
        log: &mut Messages,
        notices: &mut Notices,
    ) {
        let group = element & 0xffff;
        let block = group | ((element & 0xffff_0000) << 8);
        self.0.retain(|(from, _)| *from != block);
        let name = value.text().to_upper();
        let home = BLOCKS.iter().rfind(|(parts, home)| {
            home & 0xffff == group && parts.iter().all(|part| name.contains(part))
        });
        let Some((_, home)) = home else {
            return;
        };
        if *home == block || self.0.len() + 1 >= MOST {
            return;
        }
        // Two blocks the original names but never moves.
        let missed = match group {
            0x0019 if name.contains("SIEMENS MR HEADER") => Some(&defects::DCM_07),
            0x0065 => Some(&defects::DCM_06),
            _ => None,
        };
        if let Some(defect) = missed {
            notices.add(
                defect,
                format!("the private elements ({group:04x},{:02x}xx)", block >> 24),
            );
            if notices.reproduce() {
                return;
            }
        }
        if verbose > 1 {
            log.out(text![format!(
                "new remapping ({}) {:04x},{:02x}xy -> {:04x},{:02x}xy\n",
                self.0.len(),
                group,
                block >> 24,
                home & 0xffff,
                home >> 24
            )]);
        }
        self.0.push((block, *home));
    }
}
