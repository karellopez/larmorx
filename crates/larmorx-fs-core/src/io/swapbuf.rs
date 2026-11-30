// SPDX-License-Identifier: Apache-2.0
//! The byte swaps of a buffer and the zeroed allocation that ends the program (§8). FS-175: a
//! group that reaches past the buffer is left as it is in both modes; FS-174: `lcalloc` that
//! cannot have its bytes ends the program with status 1 by default, 0 (FreeSurfer's) with
//! `reproduce`.

use larmorx_core::defects::{FS_174, FS_175};

use crate::process::{Process, Stop};

impl Process {
    /// The swap of every `k`-byte group at the offsets 0, k, 2k, ... below `n` in `buf` (the
    /// whole buffer the caller owns): a group that reaches past `buf` is left (FS-175); 0.
    fn byteswap_groups(&mut self, buf: &mut [u8], n: i64, k: usize, name: &str) -> i32 {
        let mut off = 0usize;
        while (off as i64) < n {
            if off + k > buf.len() {
                self.note(
                    &FS_175,
                    format!(
                        "{name}: the group at byte {off} reaches past the buffer of {} bytes: left as it is (FreeSurfer reverses memory it does not own)",
                        buf.len()
                    ),
                );
                break;
            }
            buf[off..off + k].reverse();
            off += k;
        }
        0
    }

    /// `byteswapbufshort(buf, n)`: each 2-byte group below `n` reversed; 0.
    pub fn byteswapbufshort(&mut self, buf: &mut [u8], n: i64) -> i32 {
        self.byteswap_groups(buf, n, 2, "byteswapbufshort")
    }

    /// `byteswapbuffloat(buf, n)`: each 4-byte group below `n` reversed; 0.
    pub fn byteswapbuffloat(&mut self, buf: &mut [u8], n: i64) -> i32 {
        self.byteswap_groups(buf, n, 4, "byteswapbuffloat")
    }

    /// `byteswapbufdouble(buf, n)`: each 8-byte group below `n` reversed; 0.
    pub fn byteswapbufdouble(&mut self, buf: &mut [u8], n: i64) -> i32 {
        self.byteswap_groups(buf, n, 8, "byteswapbufdouble")
    }

    /// `lcalloc(nmemb, size)`: `nmemb x size` zeroed bytes. When they cannot be had (the product
    /// overflows, exceeds the largest object, or the system refuses): `Cannot calloc()` on
    /// standard output and the end of the program (FS-174: status 1, 0 with `reproduce`).
    pub fn lcalloc(&mut self, nmemb: u64, size: u64) -> Result<Vec<u8>, Stop> {
        let n = nmemb
            .checked_mul(size)
            .and_then(|n| usize::try_from(n).ok())
            .filter(|&n| n <= isize::MAX as usize);
        if let Some(n) = n {
            let mut probe: Vec<u8> = Vec::new();
            if probe.try_reserve_exact(n).is_ok() {
                drop(probe);
                return Ok(vec![0u8; n]);
            }
        }
        self.put_out(b"Cannot calloc()\n");
        self.flush();
        let status = if self.mode().reproduce() {
            self.note(
                &FS_174,
                "lcalloc's allocation that cannot be had ended the program with status 0 (FreeSurfer's)",
            );
            0
        } else {
            self.note(
                &FS_174,
                "lcalloc's allocation that cannot be had ended the program with status 1 (FreeSurfer's is 0)",
            );
            1
        };
        Err(Stop::Exit(status))
    }
}
