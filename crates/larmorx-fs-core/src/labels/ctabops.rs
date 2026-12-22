// SPDX-License-Identifier: Apache-2.0
//! Colour tables' random colours (§69), counts, tests and lookups (§70) and merges (§73). FS-11 (a
//! lookup name of 1,024 bytes or more), FS-417 (empty places in the random colours' functions),
//! FS-418 (a merge of more places), FS-420 (sizes beyond the memory).

use std::collections::HashMap;

use larmorx_core::defects::{FS_11, FS_417, FS_418, FS_420};

use super::ctabtext::float_colours;
use crate::io::errno::ENOMEM;
use crate::mri::{ColorTable, ColorTableEntry};
use crate::process::{Process, Stop, codes};
use crate::strings::c_str;

/// The largest table of random colours (§69, FS-420).
const MAX_RANDOM: i32 = 1 << 20;
/// `CTABalloc`'s tries of `CTABunique`.
const TRIES: i32 = 100;
/// FreeSurfer's name buffers (FS-11).
const NAME_BUFFER: usize = 1024;

/// `CTABrgb2Annotation(r, g, b)` (§65): `(b << 16) + (g << 8) + r` in 32 bits.
pub fn rgb_to_annotation(r: i32, g: i32, b: i32) -> i32 {
    (b.wrapping_shl(16))
        .wrapping_add(g.wrapping_shl(8))
        .wrapping_add(r)
}

fn annotation(e: &ColorTableEntry) -> i32 {
    let [r, g, b, _] = e.rgbai;
    rgb_to_annotation(r, g, b)
}

/// `CTABgetNumberOfValidEntries(table)` (§70): the places that hold an entry.
pub fn valid_entries(ct: &ColorTable) -> i32 {
    ct.entries.iter().flatten().count() as i32
}

/// `CTABgetNumberOfTotalEntries(table)` (§70): the places.
pub fn total_entries(ct: &ColorTable) -> i32 {
    ct.entries.len() as i32
}

/// `CTABhasEntry(table, i)` (§70), without a message.
pub fn has_entry(ct: &ColorTable, i: i32) -> bool {
    entry(ct, i).is_some_and(Option::is_some)
}

/// A place of the table: `None` outside it.
fn entry(ct: &ColorTable, i: i32) -> Option<&Option<ColorTableEntry>> {
    usize::try_from(i).ok().and_then(|i| ct.entries.get(i))
}

fn first_colour(ct: &ColorTable, rgb: [i32; 3]) -> i32 {
    ct.entries
        .iter()
        .position(|e| e.as_ref().is_some_and(|e| e.rgbai[..3] == rgb))
        .map_or(-1, |i| i as i32)
}

/// `CTABfindAnnotation(table, a)` and `CTABfindIndexFromAnnotation(table, a)` (§70): the first entry
/// of the annotation's colour (its low three bytes), or -1.
pub fn find_annotation(ct: &ColorTable, a: i32) -> i32 {
    first_colour(ct, [a & 0xff, (a >> 8) & 0xff, (a >> 16) & 0xff])
}

/// Entries of the same key: how many a table has of each.
fn counts<K: std::hash::Hash + Eq>(keys: impl Iterator<Item = K>) -> HashMap<K, u64> {
    let mut m = HashMap::new();
    for k in keys {
        *m.entry(k).or_insert(0) += 1;
    }
    m
}

/// `CTABcountRepeats(table, stop)` (§69) of the entries there are: the pairs of equal float colours,
/// or with `stop` the entries that have such a one after them.
fn repeats(ct: &ColorTable, stop: bool) -> i32 {
    // C's == on floats: a NaN equals nothing, the two zeros each other
    let colour = |e: &ColorTableEntry| {
        let c = [e.rgbaf[0], e.rgbaf[1], e.rgbaf[2]];
        (!c.iter().any(|v| v.is_nan())).then(|| c.map(|v| (v + 0.0).to_bits()))
    };
    counts(ct.entries.iter().flatten().filter_map(colour))
        .into_values()
        .map(|n| if stop { n - 1 } else { n * (n - 1) / 2 })
        .fold(0u64, u64::wrapping_add) as i32
}

impl Process {
    // ---- §69 -----------------------------------------------------------------------------------

    /// FS-417: the empty places of a table in a function that needs them full.
    fn note_empty(&mut self, ct: &ColorTable) {
        if ct.entries.iter().any(Option::is_none) {
            self.note(
                &FS_417,
                "a colour table's empty places skipped (FreeSurfer crashes)",
            );
        }
    }

    /// `CTABalloc(n)` (§69): `n` entries of random colours named `cluster<i>`, made unique, entry 0
    /// `unknown`; none after its error for a negative `n` or one above 2^20 (FS-420).
    pub fn ctab_alloc(&mut self, n: i32) -> Result<Option<ColorTable>, Stop> {
        if n < 0 {
            self.error_printf(
                codes::BAD_PARM,
                format!("CTABalloc: nentries was {n}").as_bytes(),
            );
            return Ok(None);
        }
        if n > MAX_RANDOM {
            self.note(
                &FS_420,
                "a table of more than 2^20 random colours refused as a failed allocation (FreeSurfer's outcome depends on the machine's memory)",
            );
            self.errno = ENOMEM;
            self.error_printf(
                codes::NO_MEMORY,
                format!("CTABalloc: could not allocate {n} entries").as_bytes(),
            );
            return Ok(None);
        }
        let mut ct = ColorTable {
            entries: Vec::with_capacity(n as usize),
            fname: b"none".to_vec(),
            version: 2,
            ..ColorTable::default()
        };
        for i in 0..n {
            let mut e = ColorTableEntry {
                name: format!("cluster{i}").into_bytes(),
                ..ColorTableEntry::default()
            };
            self.ctab_draw(&mut e)?;
            ct.entries.push(Some(e));
        }
        self.ctab_unique(&mut ct, TRIES)?;
        Ok(Some(ct))
    }

    /// One entry's random colour: red, green, blue each `nint(randomNumber(0, 255))`, alpha 255.
    fn ctab_draw(&mut self, e: &mut ColorTableEntry) -> Result<(), Stop> {
        for k in 0..3 {
            let x = self.random_number(0.0, 255.0)?;
            e.rgbai[k] = self.nint(x);
        }
        e.rgbai[3] = 255;
        e.rgbaf = float_colours(e.rgbai);
        Ok(())
    }

    /// `CTABrandom(table)` (§69): every entry's colour drawn again; 0.
    pub fn ctab_random(&mut self, ct: &mut ColorTable) -> Result<i32, Stop> {
        self.note_empty(ct);
        for e in ct.entries.iter_mut().flatten() {
            self.ctab_draw(e)?;
        }
        Ok(0)
    }

    /// `CTABcountRepeats(table, stop)` (§69).
    pub fn ctab_count_repeats(&mut self, ct: &ColorTable, stop: bool) -> i32 {
        self.note_empty(ct);
        repeats(ct, stop)
    }

    /// `CTABunique(table, nmax)` (§69): up to `nmax` draws of every colour until no two entries share
    /// one; entry 0 `unknown`; -1 (with its line) when the tries made equal `nmax`, else 0.
    pub fn ctab_unique(&mut self, ct: &mut ColorTable, nmax: i32) -> Result<i32, Stop> {
        let mut tries = 0;
        while tries < nmax {
            tries += 1;
            self.ctab_random(ct)?;
            if repeats(ct, true) == 0 {
                break;
            }
        }
        match ct.entries.first_mut() {
            Some(Some(e)) => {
                e.name = b"unknown".to_vec();
                e.rgbai = [0; 4];
                e.rgbaf = [0.0; 4];
            }
            _ => self.note(
                &FS_417,
                "a colour table without place 0: no unknown entry made (FreeSurfer crashes)",
            ),
        }
        if tries == nmax {
            self.put_out(
                format!("INFO: CTABunique() could not find a unique set in {nmax} tries\n")
                    .as_bytes(),
            );
            return Ok(-1);
        }
        Ok(0)
    }

    // ---- §70 -----------------------------------------------------------------------------------

    /// A place's entry for `function`, or the code of its error: outside the table with a message,
    /// an empty place without one.
    fn entry_at<'a>(
        &mut self,
        ct: &'a ColorTable,
        i: i32,
        function: &str,
    ) -> Result<&'a Option<ColorTableEntry>, i32> {
        entry(ct, i).ok_or_else(|| {
            self.error_printf(
                codes::BAD_PARM,
                format!("{function}: index {i} was OOB").as_bytes(),
            );
            codes::BAD_PARM
        })
    }

    /// `CTABisEntryValid(table, i)` (§70), or the code of its error.
    pub fn ctab_is_entry_valid(&mut self, ct: &ColorTable, i: i32) -> Result<bool, i32> {
        Ok(self.entry_at(ct, i, "CTABisEntryValid")?.is_some())
    }

    /// `CTABrgbAtIndexi(table, i)` (§70): the integer colour, or the code of its error.
    pub fn ctab_rgb_at_index(&mut self, ct: &ColorTable, i: i32) -> Result<[i32; 3], i32> {
        let e = self.entry_at(ct, i, "CTABrgbAtIndexi")?;
        let e = e.as_ref().ok_or(codes::BAD_PARM)?;
        Ok([e.rgbai[0], e.rgbai[1], e.rgbai[2]])
    }

    /// `CTABcopyName(table, i, .., len)` (§70): the `len` bytes `strncpy` writes (the name cut, or
    /// followed by zero bytes), or the code of its error.
    pub fn ctab_copy_name(&mut self, ct: &ColorTable, i: i32, len: usize) -> Result<Vec<u8>, i32> {
        let e = self.entry_at(ct, i, "CTABcopyName")?;
        let e = e.as_ref().ok_or(codes::BAD_PARM)?;
        let mut name = c_str(&e.name).to_vec();
        name.resize(len, 0);
        Ok(name)
    }

    /// `CTABannotationAtIndex(table, i)` (§70), or the code of its error.
    pub fn ctab_annotation_at_index(&mut self, ct: &ColorTable, i: i32) -> Result<i32, i32> {
        let e = self.entry_at(ct, i, "CTABannotationAtIndex")?;
        Ok(annotation(e.as_ref().ok_or(codes::BAD_PARM)?))
    }

    /// `CTABentryNameToIndex(name, table)` and `CTABfindName(table, name)` (§70): the first entry of
    /// that name in any case, or -1. FS-11.
    pub fn ctab_name_to_index(&mut self, ct: &ColorTable, name: &[u8]) -> i32 {
        let name = c_str(name);
        if name.len() >= NAME_BUFFER && valid_entries(ct) > 0 {
            self.note(
                &FS_11,
                "a name of 1,024 bytes or more compared whole (FreeSurfer's buffer overflows)",
            );
        }
        ct.entries
            .iter()
            .position(|e| {
                e.as_ref()
                    .is_some_and(|e| c_str(&e.name).eq_ignore_ascii_case(name))
            })
            .map_or(-1, |i| i as i32)
    }

    /// `CTABentryNameToAnnotation(name, table)` (§70): that entry's annotation, or -1.
    pub fn ctab_name_to_annotation(&mut self, ct: &ColorTable, name: &[u8]) -> i32 {
        let i = self.ctab_name_to_index(ct, name);
        match entry(ct, i) {
            Some(Some(e)) => annotation(e),
            _ => -1,
        }
    }

    /// `CTABfindRGBi(table, r, g, b)` (§70): the first entry of that colour or -1; the code of its
    /// error for a component outside 0 to 255.
    pub fn ctab_find_rgb(&mut self, ct: &ColorTable, rgb: [i32; 3]) -> Result<i32, i32> {
        if rgb.iter().any(|v| !(0..256).contains(v)) {
            self.error_printf(codes::BAD_PARM, b"CTABfindRGBi: rgb was invalid");
            return Err(codes::BAD_PARM);
        }
        Ok(first_colour(ct, rgb))
    }

    /// `CTABfindDuplicateNames(table)` (§70): the pairs of entries of one name, a line for each entry
    /// of each, then the count.
    pub fn ctab_find_duplicate_names(&mut self, ct: &ColorTable) -> i32 {
        let names = || ct.entries.iter().flatten().map(|e| c_str(&e.name));
        let count = counts(names());
        let mut lines = Vec::new();
        let mut pairs = 0i32;
        for name in names() {
            for _ in 1..count[name] {
                pairs = pairs.wrapping_add(1);
                lines.extend_from_slice(b"ERROR: label name '");
                lines.extend_from_slice(name);
                lines.extend_from_slice(b"' is duplicated!\n");
            }
        }
        let found = pairs / 2;
        if pairs > 0 {
            lines.extend_from_slice(
                format!("CTABfindDuplicateNames: {found} duplicate names found in:\n  ").as_bytes(),
            );
            lines.extend_from_slice(c_str(&ct.fname));
            lines.push(b'\n');
            self.put_out(&lines);
        }
        found
    }

    // ---- §73 -----------------------------------------------------------------------------------

    /// `CTABmerge(table, merge)` (§73): every entry of `merge` copied into its place of `table`; 0.
    /// FS-418.
    pub fn ctab_merge(&mut self, ct: &mut ColorTable, merge: &ColorTable) -> i32 {
        let beyond = merge
            .entries
            .iter()
            .rposition(Option::is_some)
            .is_some_and(|last| last >= ct.entries.len());
        if beyond {
            let reproduce = self.mode().reproduce();
            self.note(
                &FS_418,
                if reproduce {
                    "the merged table's places beyond the table left out (FreeSurfer writes past the table)"
                } else {
                    "the table grown to hold the merged one's places (FreeSurfer writes past the table)"
                },
            );
            if !reproduce {
                ct.entries.resize(merge.entries.len(), None);
            }
        }
        for (to, from) in ct.entries.iter_mut().zip(&merge.entries) {
            if from.is_some() {
                to.clone_from(from);
            }
        }
        0
    }
}
