// SPDX-License-Identifier: Apache-2.0 AND BSD-3-Clause
//! Letters with marks in an image's name: a plain letter for each (`cleanISO8859`,
//! `nii_dicom_batch.cpp`, which knows ISO 8859-1 alone; UTF-8 is larmorx's own).

use larmorx_core::defects::{self, Notices};

use crate::text::{ROOM, ROOM_LARGE};

/// The original's letter for each marked one of ISO 8859-1. (It makes an `O` of `Ü`.)
pub(super) fn plain(b: u8) -> u8 {
    match b {
        192..=198 => b'A',
        199 => b'C',
        200..=203 => b'E',
        204..=207 => b'I',
        208 => b'D',
        209 => b'N',
        210..=214 | 216..=220 => b'O',
        215 => b'x',
        221 => b'Y',
        224..=230 => b'a',
        231 => b'c',
        232..=235 => b'e',
        236..=239 => b'i',
        240 | 242..=246 | 248 => b'o',
        241 => b'n',
        249..=252 => b'u',
        253 | 255 => b'y',
        _ => b,
    }
}

/// The plain letters of U+00C0 to U+024F; `_` where there is none.
const LATIN: &[u8; 400] = b"AAAAAAACEEEEIIIIDNOOOOOxOUUUUYTsaaaaaaaceeeeiiiidnooooo_ouuuuyty\
AaAaAaCcCcCcCcDdDdEeEeEeEeEeGgGgGgGgHhHhIiIiIiIiIiIiJjKkkLlLlLlL\
lLlNnNnNnnNnOoOoOoOoRrRrRrSsSsSsSsTtTtTtUuUuUuUuUuUuWwYyYZzZzZzs\
bBBb___CcDDDd__E_FfG___IKkl__NnOOo__Pp_____tTtTUu_VYyZz_________\
____DDdLLlNNnAaIiOoUuUuUuUuUu_AaAaAaGgGgKkOoOo__jDDdGg__NnAaAaOo\
AaAaEeEeIiIiOoOoRrRrUuUuSsTt__HhNd__ZzAaEeOoOoOoOoYylntj__ACcLTs\
z__BU_EeJjQqRrYy";

/// The plain letters of U+1E00 to U+1EFF.
const LATIN_MORE: &[u8; 256] = b"AaBbBbBbCcDdDdDdDdDdEeEeEeEeEeFfGgHhHhHhHhHhIiIiKkKkKkLlLlLlLlMm\
MmMmNnNnNnNnOoOoOoOoPpPpRrRrRrRrSsSsSsSsSsTtTtTtTtUuUuUuUuUuVvVv\
WwWwWwWwWwXxXxYyZzZzZzhtwyasssSdAaAaAaAaAaAaAaAaAaAaAaAaEeEeEeEe\
EeEeEeEeIiIiOoOoOoOoOoOoOoOoOoOoOoOoUuUuUuUuUuUuUuYyYyYyYyLlVvYy";

/// What stands for a character that is not ASCII.
enum Stands {
    For(u8),
    Two([u8; 2]),
    /// No letter of the Latin alphabet.
    Other,
    /// A mark of the letter before it, or nothing one sees.
    Mark,
}

fn stands(c: char) -> Stands {
    let letter = |table: &[u8], from: u32| match table[(u32::from(c) - from) as usize] {
        b'_' => Stands::Other,
        letter => Stands::For(letter),
    };
    match u32::from(c) {
        0xdf => Stands::Two(*b"ss"),
        0x1e9e => Stands::Two(*b"SS"),
        0xde => Stands::Two(*b"Th"),
        0xfe => Stands::Two(*b"th"),
        0xc0..=0x24f => letter(LATIN, 0xc0),
        0x1e00..=0x1eff => letter(LATIN_MORE, 0x1e00),
        0x259 => Stands::For(b'e'),
        // (Japanese scanners: letters and digits as wide as the others.)
        n @ (0xff10..=0xff19 | 0xff21..=0xff3a | 0xff41..=0xff5a) => {
            Stands::For((n - 0xfee0) as u8)
        }
        0xad | 0x300..=0x36f | 0x200b..=0x200d | 0xfe00..=0xfe0f | 0xfeff => Stands::Mark,
        _ => Stands::Other,
    }
}

/// Whether bytes are UTF-8, perhaps cut within its last character. (One accent at the end alone is ISO
/// 8859-1's, but where the text fills its field.)
pub(super) fn is_utf8(bytes: &[u8]) -> bool {
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        // (`error_len` is `None` where the end comes too early.)
        Err(e) => {
            let full = [ROOM - 1, ROOM_LARGE - 1].contains(&bytes.len());
            e.error_len().is_none() && (full || !bytes[..e.valid_up_to()].is_ascii())
        }
    }
}

/// A text of a name in letters of ASCII, one for each of its own, given to `put` as they come: a plain
/// letter for a marked one, `None` for what has none (`_` in the name, one for each). The text is
/// UTF-8, or ISO 8859-1 where it cannot be; the original takes every byte for ISO 8859-1, with an `O`
/// for `Ü` and nothing for `ß`: with `reproduce` the bytes as they are.
pub(super) fn letters(bytes: &[u8], notices: &mut Notices, put: &mut dyn FnMut(Option<u8>)) {
    let mut raw = |bytes: &[u8]| bytes.iter().for_each(|&b| put(Some(b)));
    if bytes.is_ascii() {
        return raw(bytes);
    }
    let utf8 = is_utf8(bytes);
    if utf8 {
        notices.add(&defects::DCM_100, "a text in UTF-8 in an image's name");
    } else if bytes
        .iter()
        .any(|&b| matches!(b, 217..=220 | 222 | 223 | 240 | 254))
    {
        notices.add(&defects::DCM_101, "a letter in an image's name");
    }
    if notices.reproduce() {
        return raw(bytes);
    }
    if !utf8 {
        for &b in bytes {
            match b {
                217..=220 => raw(b"U"),
                222 => raw(b"Th"),
                223 => raw(b"ss"),
                240 => raw(b"d"),
                254 => raw(b"th"),
                _ => raw(&[plain(b)]),
            }
        }
        return;
    }
    let whole = String::from_utf8_lossy(bytes);
    for c in whole.strip_suffix('\u{fffd}').unwrap_or(&whole).chars() {
        match stands(c) {
            _ if c.is_ascii() => put(Some(c as u8)),
            Stands::For(letter) => put(Some(letter)),
            Stands::Two(letters) => letters.iter().for_each(|&b| put(Some(b))),
            Stands::Other => put(None),
            Stands::Mark => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use larmorx_core::defects::UpstreamDefects::{Fix, Reproduce};

    use super::*;

    fn told(bytes: &[u8]) -> (String, Vec<&'static str>) {
        let mut notices = Notices::new(Fix);
        let mut out = String::new();
        letters(bytes, &mut notices, &mut |b| {
            out.push(b.map_or('#', char::from));
        });
        (
            out,
            notices.as_slice().iter().map(|n| n.defect.id).collect(),
        )
    }

    #[test]
    fn one_letter_for_one() {
        for (text, want) in [
            ("äö é", "ao e"),
            ("Übersicht Fuß", "Ubersicht Fuss"),
            ("Señal ÇA", "Senal CA"),
            ("Łódź đo mạch máu", "Lodz do mach mau"),
            ("Žluťoučký kůň", "Zlutoucky kun"),
            ("a\u{308}e\u{301}", "ae"),
            ("Ｔ１強調", "T1##"),
            ("мозг T2", "#### T2"),
            ("10 µm", "10 #m"),
            ("Þór", "Thor"),
        ] {
            assert_eq!(told(text.as_bytes()), (want.into(), vec!["DCM-100"]));
        }
        assert_eq!(told(b"plain"), ("plain".into(), vec![]));
        // Cut within a character.
        assert_eq!(told("äö".as_bytes()[..3].as_ref()).0, "a");
    }

    #[test]
    fn iso_8859_1() {
        assert_eq!(told(b"Sch\xe4del"), ("Schadel".into(), vec![]));
        assert_eq!(told(b"Caf\xe9"), ("Cafe".into(), vec![]));
        assert_eq!(told(b"30\xb0"), ("30\u{b0}".into(), vec![]));
        assert_eq!(
            told(b"\xdcbersicht Fu\xdf"),
            ("Ubersicht Fuss".into(), vec!["DCM-101"])
        );
        // Where it says nothing, both give the same letters.
        for b in (128..=255).filter(|b| !matches!(b, 217..=220 | 222 | 223 | 240 | 254)) {
            assert_eq!(told(&[b]).0, char::from(plain(b)).to_string());
        }
    }

    #[test]
    fn as_the_original() {
        let mut notices = Notices::new(Reproduce);
        let mut out = Vec::new();
        letters("ä".as_bytes(), &mut notices, &mut |b| out.extend(b));
        assert_eq!(out, "ä".as_bytes());
        assert_eq!(notices.as_slice().len(), 1);
    }
}
