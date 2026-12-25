// SPDX-License-Identifier: Apache-2.0
//! Files and streams as the probe prints them: what is compressed decompressed, the user's name and the working folder left out.

use std::io::Read;

fn find(b: &[u8], what: &[u8], from: usize) -> Option<usize> {
    let rest = b.get(from..)?;
    Some(from + rest.windows(what.len()).position(|w| w == what)?)
}

/// The bytes of a base-64 text, whatever else stands between.
fn base64(t: &[u8]) -> Vec<u8> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut bits, mut have, mut out) = (0u32, 0, Vec::new());
    for v in t.iter().filter_map(|c| LETTERS.iter().position(|l| l == c)) {
        bits = bits << 6 | v as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    out
}

/// A GIFTI file's text with each compressed `<Data>` as its values' bytes, and the user's name as `u`.
fn gifti(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::new();
    let mut at = 0;
    while let Some(d) = find(b, b"<Data>", at) {
        let Some(e) = find(b, b"</Data>", d) else {
            break;
        };
        let d = d + 6;
        o.extend(&b[at..d]);
        let raw = base64(&b[d..e]);
        let mut v = Vec::new();
        match flate2::read::ZlibDecoder::new(&raw[..]).read_to_end(&mut v) {
            Ok(_) if !raw.is_empty() => o.extend(super::hexbytes(&v).as_bytes()),
            _ => o.extend(&b[d..e]),
        }
        at = e;
    }
    o.extend(&b[at..]);
    const USER: &[u8] = b"<Name><![CDATA[UserName]]></Name>";
    if let Some(v) = find(&o, USER, 0).and_then(|u| find(&o, b"<![CDATA[", u + USER.len()))
        && let Some(e) = find(&o, b"]]>", v)
    {
        o.splice(v + 9..e, *b"u");
    }
    o
}

/// A file's bytes as they are printed.
pub fn contents(name: &str, b: Vec<u8>) -> Vec<u8> {
    if name.ends_with(".gii") {
        return gifti(&b);
    }
    // (a surface under such a name is not packed)
    let packed = b.starts_with(&[0x1f, 0x8b]);
    if packed && (name.ends_with(".mgz") || name.ends_with(".gz")) {
        let mut v = Vec::new();
        let _ = flate2::read::MultiGzDecoder::new(&b[..]).read_to_end(&mut v);
        return v;
    }
    b
}

/// A stream with the working folder's own path as `<work>`.
pub fn without_folder(b: &[u8]) -> Vec<u8> {
    let here = std::env::current_dir()
        .map_or_else(|_| String::new(), |d| d.to_string_lossy().into_owned());
    let mut o = Vec::with_capacity(b.len());
    let mut at = 0;
    while let Some(i) = find(b, here.as_bytes(), at).filter(|_| !here.is_empty()) {
        o.extend(&b[at..i]);
        o.extend(b"<work>");
        at = i + here.len();
    }
    o.extend(&b[at..]);
    o
}
