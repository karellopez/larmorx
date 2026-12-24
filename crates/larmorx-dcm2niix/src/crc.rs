// SPDX-License-Identifier: Apache-2.0
//! The CRC-32 dcm2niix keys its series with (Karl Malbrain's compact form, public domain, as miniz
//! carries it): the ordinary CRC-32, four bits at a time.

const TABLE: [u32; 16] = [
    0, 0x1db71064, 0x3b6e20c8, 0x26d930ac, 0x76dc4190, 0x6b6b51f4, 0x4db26158, 0x5005713c,
    0xedb88320, 0xf00f9344, 0xd6d6a3e8, 0xcb61b38c, 0x9b64c2b0, 0x86d3d2d4, 0xa00ae278, 0xbdbdf21c,
];

/// The CRC-32 of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc = (crc >> 4) ^ TABLE[((crc & 0xf) ^ u32::from(b & 0xf)) as usize];
        crc = (crc >> 4) ^ TABLE[((crc & 0xf) ^ u32::from(b >> 4)) as usize];
    }
    !crc
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_check_value() {
        assert_eq!(super::crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(super::crc32(b""), 0);
    }
}
