// SPDX-License-Identifier: Apache-2.0
//! JPEG 2000 and JPEG-LS images: codestreams of a picture this test computes itself, 12 x 10 pixels with an
//! even part. The libraries dcm2niix decodes with made them (OpenJPEG 2.3.0, its own CharLS):
//! `python -P validation/investigations/dcm2niix/made_codecs.py x --fixtures`. No image of anybody.

#[path = "shared/made.rs"]
#[allow(dead_code)]
mod made;

use std::path::Path;

use larmorx_core::defects::UpstreamDefects::{self, Fix, Reproduce};
use larmorx_dcm2niix::series::{Memory, Options, convert};
use larmorx_dcm2niix::{Prefs, Stream};
use made::{Writer, tag};

const PLAIN: Writer = Writer {
    big: false,
    explicit: true,
};
const COLUMNS: usize = 12;
const ROWS: usize = 10;
const JPEG_LS: &str = "1.2.840.10008.1.2.4.80";
const JPEG_2000: &str = "1.2.840.10008.1.2.4.90";

/// The picture's samples, pixel by pixel.
fn picture(colours: usize, bits: usize) -> Vec<i32> {
    let mut out = Vec::new();
    for y in 0..ROWS {
        for x in 0..COLUMNS {
            for c in 0..colours {
                let v = if y < 4 {
                    40 + 9 * c
                } else {
                    (x * x * 37 + y * 211 * (c + 1) + x * y * 5) * (1 << bits >> 8)
                };
                out.push((v % (1 << bits)) as i32);
            }
        }
    }
    out
}

fn bytes(hex: &str) -> Vec<u8> {
    let digit = |b: u8| (b as char).to_digit(16).unwrap() as u8;
    let pairs = hex.as_bytes().as_chunks::<2>().0;
    pairs
        .iter()
        .map(|&[a, b]| digit(a) << 4 | digit(b))
        .collect()
}

/// A DICOM file whose image lies in `pieces`.
fn write(
    path: &Path,
    syntax: &str,
    (colours, bits): (usize, usize),
    signed: bool,
    pieces: &[&[u8]],
) {
    let mut meta = PLAIN.element(tag(2, 3), b"UI", b"1.2.3.4");
    meta.extend(PLAIN.element(tag(2, 0x10), b"UI", syntax.as_bytes()));
    let mut out = vec![0; 128];
    out.extend(b"DICM");
    out.extend(PLAIN.element(tag(2, 0), b"UL", &(meta.len() as u32).to_le_bytes()));
    out.extend(meta);
    let short = |v: usize| (v as u16).to_le_bytes().to_vec();
    let kind: &[u8] = if colours == 3 { b"RGB" } else { b"MONOCHROME2" };
    let frames = if signed && pieces.len() == 4 {
        "2"
    } else {
        "1"
    };
    for (element, vr, value) in [
        (tag(8, 0x60), b"CS", b"MR".to_vec()),
        (tag(8, 0x70), b"LO", b"SIEMENS".to_vec()),
        (tag(0x20, 0xe), b"UI", b"1.2.3.7".to_vec()),
        (tag(0x20, 0x11), b"IS", b"7".to_vec()),
        (tag(0x20, 0x32), b"DS", b"0\\0\\0".to_vec()),
        (tag(0x20, 0x37), b"DS", b"1\\0\\0\\0\\1\\0".to_vec()),
        (tag(0x28, 2), b"US", short(colours)),
        (tag(0x28, 4), b"CS", kind.to_vec()),
        (tag(0x28, 8), b"IS", frames.into()),
        (tag(0x28, 0x10), b"US", short(ROWS)),
        (tag(0x28, 0x11), b"US", short(COLUMNS)),
        (
            tag(0x28, 0x100),
            b"US",
            short(if bits > 8 { 16 } else { 8 }),
        ),
        (tag(0x28, 0x101), b"US", short(bits)),
        (tag(0x28, 0x103), b"US", short(usize::from(signed))),
    ] {
        out.extend(PLAIN.element(element, vr, &value));
    }
    let item = |n: usize| [&[0xfe, 0xff, 0, 0xe0][..], &(n as u32).to_le_bytes()].concat();
    out.extend([
        0xe0, 0x7f, 0x10, 0, b'O', b'B', 0, 0, 0xff, 0xff, 0xff, 0xff,
    ]);
    out.extend(item(0));
    for piece in pieces {
        out.extend(item(piece.len().next_multiple_of(2)));
        out.extend(*piece);
        out.resize(out.len().next_multiple_of(2), 0);
    }
    out.extend([0xfe, 0xff, 0xdd, 0xe0, 0, 0, 0, 0]);
    std::fs::write(path, out).unwrap();
}

struct Read {
    /// Sample by sample as the picture has them.
    values: Vec<i32>,
    printed: String,
    defects: Vec<&'static str>,
}

fn read(folder: &Path, (colours, bits): (usize, usize), defects: UpstreamDefects) -> Read {
    let options = Options {
        prefs: Prefs {
            defects,
            ..Prefs::default()
        },
        turn_rows: false,
        ..Options::default()
    };
    let mut memory = Memory::default();
    let done = convert(folder, &options, &mut memory);
    let printed = [Stream::Out, Stream::Err]
        .map(|s| done.messages.bytes(s))
        .concat();
    let mut values = Vec::new();
    if let Some(saved) = memory.images.first() {
        let v = &saved.image.voxels;
        let wide = |b: &[u8; 2]| {
            if saved.image.header.datatype == 4 {
                i16::from_le_bytes(*b).into()
            } else {
                u16::from_le_bytes(*b).into()
            }
        };
        let all: Vec<i32> = if bits > 8 {
            v.as_chunks::<2>().0.iter().map(wide).collect()
        } else {
            v.iter().map(|&b| b.into()).collect()
        };
        values = all;
        assert!(colours == 1 || saved.image.header.datatype == 128);
    }
    Read {
        values,
        printed: String::from_utf8_lossy(&printed).into_owned(),
        defects: done.notices.iter().map(|n| n.defect.id).collect(),
    }
}

/// The picture of one file.
fn one(code: &str, syntax: &str, kind: (usize, usize), mode: UpstreamDefects) -> Read {
    let folder = tempfile::tempdir().unwrap();
    write(
        &folder.path().join("1.dcm"),
        syntax,
        kind,
        false,
        &[&bytes(code)],
    );
    read(folder.path(), kind, mode)
}

#[test]
fn every_way_of_coding() {
    for (name, code, syntax, kind, error) in [
        ("GREY_8", GREY_8, JPEG_LS, (1, 8), 0),
        ("GREY_10", GREY_10, JPEG_LS, (1, 10), 0),
        ("GREY_12", GREY_12, JPEG_LS, (1, 12), 0),
        ("GREY_16", GREY_16, JPEG_LS, (1, 16), 0),
        ("NEAR_12", NEAR_12, JPEG_LS, (1, 12), 3),
        ("PRESET_12", PRESET_12, JPEG_LS, (1, 12), 0),
        ("PLANES", PLANES, JPEG_LS, (3, 8), 0),
        ("LINES", LINES, JPEG_LS, (3, 8), 0),
        ("SAMPLES", SAMPLES, JPEG_LS, (3, 8), 0),
        ("HP1", HP1, JPEG_LS, (3, 8), 0),
        ("HP2", HP2, JPEG_LS, (3, 8), 0),
        ("HP3", HP3, JPEG_LS, (3, 8), 0),
        ("NEAR_SAMPLES", NEAR_SAMPLES, JPEG_LS, (3, 8), 2),
        ("J2K_12", J2K_12, JPEG_2000, (1, 12), 0),
        ("J2K_COLOUR", J2K_COLOUR, JPEG_2000, (3, 8), 0),
        ("JP2_16", JP2_16, JPEG_2000, (1, 16), 0),
    ] {
        let wanted = picture(kind.0, kind.1);
        let found = one(code, syntax, kind, Fix);
        assert_eq!(
            found.values.len(),
            wanted.len(),
            "{name}: {}",
            found.printed
        );
        let off = found.values.iter().zip(&wanted).map(|(a, b)| (a - b).abs());
        assert!(off.max().unwrap() <= error, "{name}");
        assert_eq!(found.defects.contains(&"DCM-29"), name == "PLANES");
        let told = "Image Decompression is new: please validate conversions\n";
        assert!(found.printed.contains(told));
        // The program takes the colours of the one for triplets.
        let theirs = one(code, syntax, kind, Reproduce);
        assert_eq!(theirs.values == found.values, name != "PLANES");
    }
}

#[test]
fn images_in_pieces_and_numbers_below_0() {
    let folder = tempfile::tempdir().unwrap();
    let (path, code) = (folder.path().join("1.dcm"), bytes(GREY_10));
    let (first, second) = code.split_at(30);
    let kind = (1, 10);
    write(&path, JPEG_LS, kind, false, &[first, second]);
    let found = read(folder.path(), kind, Fix);
    assert_eq!(
        (found.values, &*found.defects),
        (picture(1, 10), &["DCM-125"][..])
    );
    let theirs = read(folder.path(), kind, Reproduce);
    assert!(theirs.values.is_empty() && theirs.printed.contains("stored as 2 fragments"));
    // Two frames of two pieces each, whose ten bits have a sign.
    write(&path, JPEG_LS, kind, true, &[first, second, first, second]);
    let found = read(folder.path(), kind, Fix);
    let signed = picture(1, 10)
        .into_iter()
        .map(|v| if v > 511 { v - 1024 } else { v });
    let signed: Vec<i32> = signed.collect();
    assert_eq!(found.values, [&signed[..], &signed[..]].concat());
    assert!(found.defects.contains(&"DCM-126"));
}

#[test]
fn damaged_codestreams() {
    for (code, syntax) in [(GREY_12, JPEG_LS), (J2K_12, JPEG_2000)] {
        let whole = bytes(code);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("1.dcm");
        for n in 0..whole.len() {
            let mut data = whole.clone();
            data[n] ^= 0x5a;
            write(&path, syntax, (1, 12), false, &[&data]);
            read(folder.path(), (1, 12), Fix); // (an image or a word, never a fault)
            write(&path, syntax, (1, 12), false, &[&whole[..n.max(26)]]);
            let found = read(folder.path(), (1, 12), Fix);
            assert!(
                !found.printed.contains("please report it"),
                "{}",
                found.printed
            );
        }
    }
}

// FreeSurfer's build has neither decoder.
#[test]
fn builds_without_them() {
    let folder = tempfile::tempdir().unwrap();
    write(
        &folder.path().join("1.dcm"),
        JPEG_LS,
        (1, 8),
        false,
        &[&bytes(GREY_8)],
    );
    for prefs in [
        Prefs {
            freesurfer: true,
            ..Prefs::default()
        },
        Prefs {
            refuse_newer: true,
            ..Prefs::default()
        },
    ] {
        let options = Options {
            prefs,
            ..Options::default()
        };
        let mut memory = Memory::default();
        let done = convert(folder.path(), &options, &mut memory);
        let printed = String::from_utf8_lossy(&done.messages.bytes(Stream::Out)).into_owned();
        assert!(printed.contains("Unsupported transfer syntax"), "{printed}");
        assert!(memory.images.is_empty());
    }
}

const GREY_8: &str = "\
ffd8fff7000b08000a000c01011100ffda000801010000000000000f2bfe7fff013800000b8000000fd815360f418743\
b000001ed3e6e0000052800029cfa5288529810d42ad6bff177fa0a1213f63fb2beef10b842022db6b800000c017f472\
3d46be6a0297fcc0ffd9";
const GREY_10: &str = "\
ffd8fff7000b0a000a000c01011100ffda000801010000000007e111249550ff7f00000bc0000002e03a80000017db88\
29ac969f71bada3d2000005cb80002e76a54e97102e5cc0207184e2374a14ba5992a54c5c7916ffb97d49977d1a34858\
b516206c787bc780000003031742851252abca31bb31b80b97ff7a0480ffd9";
const GREY_12: &str = "\
ffd8fff7000b0c000a000c01011100ffda000801010000000027c082084210888881ff7e00000000325c00000017c074\
4000000c1b7c41d3524b13ef8dc5b41e8400000be5f00005f3bd4ea7d2f8805f2f980100e6c2644dbb94ca774ecf2753\
a9e2f8ea8bdd2eed52a9ccbefe9b4da70bc5a22f10330f6293cde000000017cbe994ca693a58d48a3072b3023c05f2fa\
5d2e984e00ffd9";
const GREY_16: &str = "\
ffd8fff7000b10000a000c01011100fff8000d01ffff0012004301140040ffda000801010000000044f8010040100804\
020101010101003fff40000000001ebc0000002ff80e8099803700883fe6a02ac00fc0237002cff7a03000002ff97fc0\
0017fceff53fa9ff29fbb0129fb4fc9800100019f9098093eeefdd3ea9fd53e708029f34f8a7f8bfe3a0e2ff1a7bddf8\
a7b53f797fdffe9ed4f5a7f0bfc39fe2feb0321677d69e94fd21101a79e9e74f2a7e93fa39e54f1a2ff33e33002787de\
14efd3be9dd4fc27f0ffd9";
const NEAR_12: &str = "\
ffd8fff7000b0c000a000c01011100ffda00080101000300006e11255787ff78000000002a700004c2f0000d59c5eb11\
324849173b06001d5c0088a2badaee2ebac784f2d9723aab2ad155583c272d5543abb2ba2aaab1e672d4722153d90000\
32baaaacb1969a83cd84c26aaaaacb80ffd9";
const PRESET_12: &str = "\
ffd8fff7000b0c000a000c01011100fff8000d010fff00050009001e0020ffda000801010000000027c0820842108888\
81ff7e00000000325c000000002e3c00000002880b01e1021f0545b00f8405c073ce8c00000be5f00005f3bd4ea7d4dd\
894da64c000400cc84c49776e954ea9384149a453c5f1d7179a3dd8a353797dfe8d45a70bc39e2eb0336756894d2111a\
1e8742a68ba38541a2f32330207c1ff9ff7a982e00ffd9";
const PLANES: &str = "\
ffd8fff7001108000a000c03011100021100031100ffda000801010000000000000f2bfe7fff013800000b8000000fd8\
15360f418743b000001ed3e6e0000052800029cfa5288529810d42ad6bff177fa0a1213f63fb2beef10b842022db6b80\
0000c017f4723d46be6a0297fcc0ffda00080102000000000000016095ff1fff6005a000002e0000003f605800600098\
018acfe02a3f7a00000364531000001fc014800000bb9fd5d44c6d7d2b957488000002ee6297f28108ba355dff180000\
0c5ba98c557c61e5ea952a000002ec6aa96d0b649219a9bc550000017635528f80ffda00080103000000000000017295\
ff1fff600a8000005c0000007d80d1b07a0c3a1d80c800000cf0000007c07e7d6e80010a0000033e7f00127000000a1b\
c90ee579395a60000032a6277e099d6fb7dddfb3400000745d62e2ab43ed0a263939a60000030019226a60106bb9dcf2\
695c8a654cb8a0f8ffd9";
const LINES: &str = "\
ffd8fff7001108000a000c03011100021100031100ffda000c0301000200030000010000000f2bfc21ff70cfff67fdff\
3fff7fff023800000b8000000fd800682c000006f800f3003a000003da0e0c809a07c00078500030004c15567f0161eb\
d0350cc07228560fc17703b0192d3c0000029400014e7d2944294c080bf4cc6ff0094000005dcfd5d34c338ee3be5fce\
1f279d83000000a1e391be7f44bbfd0516dacae57e42000001773143e740dac6208f621aac34413bccf3a63f3fc42bee\
f10303f8ef67a9800000c5bfb1ee2a1e4511264d124505388d72b2a751e6758a452fe8e69a58aa994000005d8d53ae61\
052c440c8c591f86289882000445fcb11b80a5ff18bea2ee6a4b34800000bb1ba258c57164cfab904552ad8d1eb0ffd9";
const SAMPLES: &str = "\
ffd8fff7001108000a000c03011100021100031100ffda000c03010002000300000200000004110d257fff7fff4aff7f\
048138d6000002e0000002dc000002d8000003fc000003f80007c19014012460032306a00130660e81c036415be1abf8\
cc000007b4074038111bad336244000005062000003e05f1fb14c8fc59dbd9df9ea8d8bca000002ee1f087497f2eb9d0\
ca21810c000002879ea77f91bd7cfa5d9f46577dfec989212d4a000002ee1a6323ca04effd14742523bd1b0cfab41b6f\
be5b31b2f2ff6c469b24a00000316283baeddac75eef5e80802132a7bb3ed6eb8f2581222a54374a488bcc2450000017\
61f94c1bf28f4a3125a08ec0011359cc7d4c59e4ee6fc86ac464bfcd241014000005d855298bfb0f441a358e4cd8ffd9";
const HP1: &str = "\
ffd8fff7001108000a000c03011100021100031100ffe800076d72667801ffda000c03010002000300000100000001ec\
95fe61ff70d9ff73feff5fff7fff4109ff60cd00000170000001fb0000016500180026000008acfe000003d20f8f8216\
739ce739ce739800000ac4e739ddddccc800000d914c4000007f0052000002ee7f5751302f333333333320f4cccccccc\
cc9b5f4ae55d22000000bb98a5fca0f2666666666d3ab6db6db68845d1aaeff9800000c5ba98c557c716db6db6d36b6d\
b6db698797aa54a800000bb1aaa5b434b6db6db6995b6dff796c924335378aa000002ec6aa51f187ff7ff0ffd9";
const HP2: &str = "\
ffd8fff7001108000a000c03011100021100031100ffe800076d72667802ffda000c03010002000300000200000001ed\
6218e57fff7fff4aff7f042b39910000017048000007ee200038000007f660034e600130001ca801400018cd6ce5fc00\
05b60004806578a4065794de000002b000000364013bcb7da62000001feb400000e03bb7c415a0524ab4000005dc9969\
e57f95abbf56a241acd5b01c49959061565920525522d2b9c912064000005ddcf268325220e5739ff9ca2ec47c265cc6\
0003191900005abc1aebf5efe400052d0000018b0195ef7dfb2030c45c01767639e7d9af29fe73f218978000007e71da\
02ecd4807f9fa59800000bb00e33342cf8db9aa12b1bb8e30315a2ebc624b01766451f73355acdcc76cc590176600000\
2ed9e66899f69cd4a5e3271c60e2ffd9";
const HP3: &str = "\
ffd8fff7001108000a000c03011100021100031100ffe800076d72667803ffda000c0301000200030000020000000161\
0168dd2bff7fff7e57ff783390c850000017048000007ee20003a64006990009cc8000022eeb5dbfdd800000f4d6a0fd\
6a3b39800000d9000000ac02e59ccc539800001e77e2ec0a6ec000005deecf77f72af32a3326993683c78fb3257992ac\
cecc91264000005de64d325299f33e665132211d1c176d1aadbbb7dbe76800000c5daf6a9da315b576f5a613634f697a\
da9b54adb6800000bb5a6b6daa96dbb52d2d9918126d21da6ab5bed156e000002ede6fbea5f1ff3cffd9";
const NEAR_SAMPLES: &str = "\
ffd8fff7001108000a000c03011100021100031100ffda000c03010002000300020200004608bfff7fff7bff7f070209\
800000800000800002000000e4000000e4000001aa0c0ce1380380000c038030020675b04ae78901005185865af80184\
8000007c276921300600cbc0841a71c002000089bffccb27a2402bc98939cf37ead22d9f297613e288445bcf7a9e728f\
0696d2e9db25eb6af19f55280000016800bff6a5818c9038c8943b5f5bbb378d16552043a5590018bd17f5a8593953a5\
5cad33be644c192297e937cc0066f4eaf24616a914ffd9";
const J2K_12: &str = "\
ff4fff51002900000000000c0000000a00000000000000000000000c0000000a000000000000000000010b0101ff5200\
0c00000001000104040001ff5c00074060686870ff640025000143726561746564206279204f70656e4a504547207665\
7273696f6e20322e332e30ff90000a0000000000a30001ff93dfe0b80c77d3c0af6e475666c2de6685116cb2d6bacc08\
fc1ee72c20550aa3b2584ad8eb8dd8dcd1692d70e2d5525d0d4fcff04f3fc0f47f816000dd4292e430b57af47f59bdd1\
d2610d7095a614f72fc975ea891432b93ca9127aa9ecc081a27f075c209ec5a1040fcdeacf74313415b7f088ae0d4c35\
a0109b64787ea07f00d9ce2a3ef6e6a7c98ae74c7093a2ee820adcf24525ffd9";
const J2K_COLOUR: &str = "\
ff4fff51002f00000000000c0000000a00000000000000000000000c0000000a00000000000000000003070101070101\
070101ff52000c00000001010104040001ff5c00074040484850ff640025000143726561746564206279204f70656e4a\
5045472076657273696f6e20322e332e30ff90000a0000000001560001ff93cfb47810dc41ca25669bf3f15937212afd\
54994a4e47df523afeabe835c96c8f3fdf80f04b54a2eb2041e8040892b172989bc1636bdcf5353e64f8b3ea4672ae6d\
9fdf81002396cae4af486204b4463f54f312ec3ce5dc907b181ba384cc917caf36410067cfc06e3ed1a8fc05c01fc36b\
1c8d157f3274aa227b168ed65b5237a79bd544b294bf09070733db5345c77e6c2b9315d808bb83bb8639592d4862607b\
06bf09f16d5faf3cf8617588a41b9ec61247c2b2a8cbdfca67cfc04e7e03b7ec1e074f450166f29b15e20fc0de8471df\
e87f7b3f1dc9648766d70f429d429d79712d4a6f758ce192cbf3d0ef3d4e3342fb31876b2ea314c2921a504f63182a2f\
cfc0527e0393f30f1db3e5f741a9660f51329d934e0ff44ab25fff7f01afe60fc04114568b69c5893e4f7b36d5bd4920\
dcec82915e34733700d93c23e2c2437a5415bde0348f23ffd9";
const JP2_16: &str = "\
0000000c6a5020200d0a870a00000014667479706a703220000000006a7032200000002d6a7032680000001669686472\
0000000a0000000c00010f0700000000000f636f6c7201000000000011000001376a703263ff4fff5100290000000000\
0c0000000a00000000000000000000000c0000000a000000000000000000010f0101ff52000c00000001000104040001\
ff5c00074080888890ff640025000143726561746564206279204f70656e4a5045472076657273696f6e20322e332e30\
ff90000a0000000000c20001ff93dff891e80c77d3c0af6e475666c2de6685116cb2d6bacc08fc1f092c5a4bf4e0f5c8\
ab9a6c9af393be35683b78418fa69c51d371dae89cd4e3a6af5f703fa5287fcffc48a67fe244d1ff44860000dd4292e4\
30b57af47f59bdd1d2610d7095a614f72fc975ea891432b93ca9127aa9ecc081a297ff7f075c209ec5a1040fcdeacf74\
313415b7ed9bdc6260b97c9dddf751b893e6b1fe603d8a38b22700d9ce2a3ef6e6a7c98ae74c7093a2ee820adcf24525\
ff7fffd9";
