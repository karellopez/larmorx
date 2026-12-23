// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Run lengths: DICOM's own (`nii_loadImgRLE`, PackBits by bytes of the same weight) and
//! Philips' and Elscint's (`nii_loadImgPMSCT_RLE1`).

/// The decoded bytes, and whether the decoder went past the compressed ones.
pub(crate) struct Runs {
    pub values: Vec<u8>,
    pub short: bool,
    /// Whether the compressed bytes hold exactly the image.
    pub exact: bool,
}

/// A 32-bit number of a run-length header.
fn number(data: &[u8], i: usize, little: bool) -> u32 {
    let b = [0, 1, 2, 3].map(|k| data.get(i * 4 + k).copied().unwrap_or(0));
    if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    }
}

/// Decodes DICOM's run lengths into `bytes` bytes of `weight` bytes a pixel. Colours (`colours`)
/// come out in triplets, other values least significant byte first. An error is the original's
/// message.
pub(crate) fn packed(
    data: &[u8],
    bytes: usize,
    weight: usize,
    colours: bool,
    little: bool,
) -> Result<Runs, String> {
    let segments = number(data, 0, little);
    if segments as usize != weight {
        return Err(format!(
            "RLE header corrupted {} != {weight}\n",
            segments as i32
        ));
    }
    let mut values = vec![0; bytes];
    let mut short = false;
    for i in 0..weight {
        let offset = number(data, i + 1, little) as usize;
        if offset > data.len() {
            return Err("RLE header error\n".to_owned());
        }
        let mut from = data[offset..].iter().copied();
        let first = if colours { i } else { weight - 1 - i };
        let mut places = values.iter_mut().skip(first).step_by(weight);
        // Runs go on until the image is full; what is left of the last one is lost.
        'segment: while places.len() > 0 {
            let Some(n) = from.next() else {
                short = true;
                break;
            };
            let run = match n as i8 {
                n @ 0.. => usize::from(n as u8) + 1,
                -128 => continue,
                n => {
                    let Some(v) = from.next() else {
                        short = true;
                        break;
                    };
                    for place in places.by_ref().take(1 + usize::from(n.unsigned_abs())) {
                        *place = v;
                    }
                    continue;
                }
            };
            for _ in 0..run {
                let Some(v) = from.next() else {
                    short = true;
                    break 'segment;
                };
                match places.next() {
                    Some(place) => *place = v,
                    None => break,
                }
            }
        }
    }
    let exact = !short;
    Ok(Runs {
        values,
        short,
        exact,
    })
}

/// Decodes Philips' and Elscint's run lengths into `bytes` bytes of 16-bit values: runs after an
/// 0xa5, then differences from the value before, whole values after an 0x5a.
pub(crate) fn philips(data: &[u8], bytes: usize) -> Runs {
    let mut short = false;
    let mut at = |list: &[u8], i: usize| {
        short |= i >= list.len();
        list.get(i).copied().unwrap_or(0)
    };
    let mut plain = Vec::with_capacity(bytes);
    let mut i = 0;
    while i < data.len() {
        if data[i] == 0xa5 {
            let run = usize::from(at(data, i + 1)) + 1;
            let v = at(data, i + 2);
            plain.resize(plain.len() + run, v);
            i += 3;
        } else {
            plain.push(data[i]);
            i += 1;
        }
    }
    let mut values = Vec::with_capacity(bytes);
    let mut before = 0i16;
    i = 0;
    while i < plain.len() && values.len() + 2 <= bytes {
        before = if plain[i] == 0x5a {
            i += 2;
            i16::from_le_bytes([at(&plain, i - 1), at(&plain, i)])
        } else {
            before.wrapping_add(i16::from(plain[i] as i8))
        };
        i += 1;
        values.extend(before.to_le_bytes());
    }
    let exact = !short && values.len() == bytes && i == plain.len();
    // More bytes than the image holds pass the original's own memory.
    short |= values.len() < bytes || plain.len() > bytes;
    values.resize(bytes, 0);
    Runs {
        values,
        short,
        exact,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(segments: &[&[u8]]) -> Vec<u8> {
        let mut out = vec![0; 64];
        out[0] = segments.len() as u8;
        for (i, s) in segments.iter().enumerate() {
            let at = out.len() as u32;
            out[4 * i + 4..4 * i + 8].copy_from_slice(&at.to_le_bytes());
            out.extend_from_slice(s);
        }
        out
    }

    #[test]
    fn dicom() {
        // High bytes: 1 three times and a 2; low bytes: 5 6 7 8.
        let data = stream(&[&[0xFE, 1, 0, 2], &[0x80, 3, 5, 6, 7, 8]]);
        let r = packed(&data, 8, 2, false, true).unwrap();
        assert_eq!((r.values, r.short), (vec![5, 1, 6, 1, 7, 1, 8, 2], false));
        let colours = stream(&[&[0xFF, 1], &[0xFF, 2], &[0xFF, 3]]);
        let r = packed(&colours, 6, 3, true, true).unwrap();
        assert_eq!(r.values, [1, 2, 3, 1, 2, 3]);
        assert!(packed(&colours, 9, 3, true, true).unwrap().short);
        assert!(packed(&colours, 6, 2, false, true).is_err());
    }

    #[test]
    fn philips_own() {
        let r = philips(&[0x5a, 0x10, 1, 2, 0xa5, 2, 0xFF], 10);
        let v: Vec<i16> = r
            .values
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!((v, r.short), (vec![272, 274, 273, 272, 271], false));
        assert!(philips(&[1, 2], 6).short);
    }
}
