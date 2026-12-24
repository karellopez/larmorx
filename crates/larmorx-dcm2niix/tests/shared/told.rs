// SPDX-License-Identifier: Apache-2.0
//! What scanners tell beside an image, for the sidecars: elements every maker knows, a Siemens protocol
//! with the keys a sidecar takes from it, texts no program should trip over.
//! `validation/investigations/dcm2niix/made_told.py` does the same with every element the reader knows.

use super::made::Rng;

/// An element: group, element, representation, some values (between `|`).
pub type Element = (u32, u32, &'static [u8; 2], &'static str);

const EVERY: &[Element] = &[
    (0x08, 0x50, b"SH", "A123|A \"b\""),
    (0x08, 0x80, b"LO", "Uni of Café|Lab\\2|tab\there"),
    (0x08, 0x81, b"ST", "Street 1, Town"),
    (0x08, 0x90, b"PN", "Doe^Jane"),
    (0x08, 0x1010, b"SH", "MR1"),
    (0x08, 0x1030, b"LO", "study^one_two|bell\u{7}|plain"),
    (0x08, 0x1040, b"LO", "Radiology"),
    (0x08, 0x1090, b"LO", "Prisma_fit|MAGNETOM \"X\""),
    (0x10, 0x20, b"LO", "P-0-1|1234"),
    (0x10, 0x30, b"DA", "19700102|1970"),
    (0x10, 0x40, b"CS", "M|F|O"),
    (0x10, 0x1010, b"AS", "035Y|011M"),
    (0x10, 0x1020, b"DS", "1.75"),
    (0x10, 0x1030, b"DS", "70.5"),
    (0x12, 0x63, b"LO", "one\\two \"three\"|plain\\|a\\\\b"),
    (0x18, 0x15, b"CS", "BRAIN"),
    (0x18, 0x83, b"DS", "2|1"),
    (0x18, 0x84, b"DS", "123.249321|63.8"),
    (0x18, 0x87, b"DS", "3|1.4939999580383"),
    (0x18, 0x89, b"IS", "64"),
    (0x18, 0x91, b"IS", "1|48"),
    (0x18, 0x93, b"DS", "100"),
    (0x18, 0x94, b"DS", "87.5"),
    (0x18, 0x95, b"DS", "2170"),
    (0x18, 0x1000, b"LO", "45193"),
    (0x18, 0x1151, b"IS", "200"),
    (
        0x18,
        0x1310,
        b"US",
        "\u{40}\u{0}\u{0}\u{0}\u{0}\u{0}\u{40}\u{0}",
    ),
    (0x18, 0x1316, b"DS", "0.0251"),
    (0x18, 0x1210, b"SH", "sharp"),
    (0x18, 0x9078, b"CS", "SENSE|CSENSE|GRAPPA"),
    (0x20, 0x10, b"SH", "7|study"),
    (0x20, 0x4000, b"LT", "a comment|line\r\nline"),
    (0x40, 0x254, b"LO", "Brain without"),
    (0x54, 0x1102, b"CS", "START"),
    (0x54, 0x1101, b"LO", "measured"),
    (
        0x54,
        0x1103,
        b"LO",
        "PSF+TOF3i21s|OP-OSEM4i34s|OSEM3D-OP-PSFi10s16|VPFXS|VPHD-S|BLOB-OS-TF|3D-RAMLA",
    ),
    (0x54, 0x1321, b"DS", "1.25"),
    (0x54, 0x1322, b"DS", "3.141592653"),
    (0x54, 0x1323, b"DS", "0.34"),
];

const SIEMENS: &[Element] = &[
    (0x19, 0x1028, b"DS", "17.361|0"),
    (0x19, 0x1018, b"IS", "3300"),
    (0x51, 0x1011, b"LO", "p2|p2s4"),
    (0x51, 0x100e, b"LO", "Tra>Cor(-12.3)"),
    (0x51, 0x100f, b"LO", "HC1-7"),
    (0x21, 0x1175, b"CS", "M\\DIS2D\\DRB|M\\ND"),
];

const GE: &[Element] = &[
    (0x43, 0x102c, b"SS", "\u{10}\u{2}"),
    (0x43, 0x1083, b"DS", "0.5\\1|1\\1|0.5\\0.333"),
    (0x43, 0x1095, b"LO", "RN/s7"),
    (0x43, 0x10b2, b"DS", "1\\2\\-35.5\\4\\5"),
    (0x43, 0x10b6, b"LO", "2\\1\\1"),
    (0x43, 0x10a3, b"CS", "PSEUDOCONTINUOUS|PULSED"),
    (0x43, 0x10a5, b"IS", "1450"),
    (0x43, 0x1002, b"SS", "\u{5}\u{0}"),
    (0x43, 0x1003, b"SS", "\u{7}\u{0}"),
    (0x43, 0x1004, b"SS", "\u{3}\u{0}"),
    (0x19, 0x10df, b"DS", "1"),
];

const PHILIPS: &[Element] = &[
    (0x2001, 0x1022, b"FL", "\u{0}\u{0}\u{40}\u{41}"),
    (0x2005, 0x140f, b"LO", "x"),
];

fn latin(text: &str) -> Vec<u8> {
    // (Bytes of the table are characters below 256.)
    text.chars().map(|c| c as u8).collect()
}

/// The elements of a series, those of its maker with them.
pub fn elements(r: &mut Rng, maker: &str) -> Vec<(u32, u32, [u8; 2], Vec<u8>)> {
    let own = match maker {
        "SIEMENS" => SIEMENS,
        _ if maker.starts_with("GE") => GE,
        _ if maker.starts_with("Philips") => PHILIPS,
        _ => &[],
    };
    let mut out = Vec::new();
    for (group, element, vr, values) in EVERY.iter().chain(own) {
        let values: Vec<&str> = values.split('|').collect();
        let (value, some) = (r.pick(&values), r.chance(45));
        if some {
            let mut value = latin(value);
            if value.contains(&0xe9) && r.chance(50) {
                value = "Uni of Café".into(); // UTF-8
            }
            out.push((*group, *element, **vr, value));
        }
    }
    let creators: &[(u32, &str)] = match maker {
        "SIEMENS" => &[
            (0x19, "SIEMENS MR HEADER"),
            (0x21, "SIEMENS MR SDI 02"),
            (0x51, "SIEMENS MR HEADER"),
        ],
        _ if maker.starts_with("GE") => &[(0x43, "GEMS_PARM_01")],
        _ => &[],
    };
    for (group, name) in creators {
        out.push((*group, 0x10, *b"LO", name.as_bytes().to_vec()));
    }
    out
}

/// Keys of a Siemens protocol with some values.
const KEYS: &str = "sKSpace.lPhaseEncodingLines 64|96
sSliceArray.ucMode 1|2|4
sKSpace.lBaseResolution 64|320
sKSpace.uc2DInterpolation 0|1
sKSpace.ucPhasePartialFourier 1|2|4|8|16
sFastImaging.lEchoSpacing 560
lContrasts 1|2
sDiffusion.dsScheme 0|1|2
ucReadOutMode 1|2
sPat.lAccelFactPE 1|2
sPat.lAccelFact3D 1|2
sPat.dTotalAccelFact 4.5
sPat.lRefLinesPE 24
sPat.ucPATMode 1|2|256
ucCoilCombineMode 1|2
sPrepPulses.ucMTC 0|1
alTE[0] 4920
alTE[1] 7380
sAsl.sPostLabelingDelay[0] 1800000
sAsl.ulLabelingDuration 1500000
dAveragesDouble 1.4
lDelayTimeInTR 0|500000
sKSpace.dPhaseOversamplingForDialog 0.2
sKSpace.dPhaseResolution 0.85
sTXSPEC.asNucleusInfo[0].flReferenceAmplitude 245.3
sGRADSPEC.asGPAData[0].lOffsetX -1200
sGRADSPEC.asGPAData[0].lOffsetY 33
sGRADSPEC.lOffsetX 77
sGRADSPEC.lOffsetZ -79
sGRADSPEC.alShimCurrent[0] 512
sGRADSPEC.alShimCurrent[3] -9
sRSatArray.asElm[1].ulShape 1
sRSatArray.asElm[1].sPosition.dTra -60.5
sProtConsistencyInfo.ulConvFromVersion 63010001
alTI[0] 900000
alTI[2] 1990000
sWipMemBlock.adFree[1] 90
sWipMemBlock.adFree[2] 1500000
sWipMemBlock.adFree[3] 82
sWipMemBlock.adFree[4] 0.5
sWipMemBlock.adFree[10] 6
sWipMemBlock.alFree[4] 20
sWipMemBlock.alFree[5] 600
sWipMemBlock.alFree[11] 250
sWipMemBlock.alFree[12] 500
sWipMemBlock.alFree[30] 750
sDiffusion.sFreeDiffusionData.lDiffDirections 2
sDiffusion.sFreeDiffusionData.asDiffDirVector[0].dSag 0.5
sDiffusion.sFreeDiffusionData.asDiffDirVector[1].dTra -0.25";

/// The protocol's lines.
pub fn protocol(r: &mut Rng) -> String {
    let sequence = r.pick(&[
        "ep2d_bold",
        "ep2d_diff",
        "ep2d_asl",
        "ep2d_pcasl",
        "tgse_pcasl",
        "ep2d_pasl",
        "tgse_pasl",
        "ep2d_fairest",
        "to_ep2d_VEPCASL",
        "jw_tgse_VEPCASL",
        "ep2d_diff_fwf",
        "gre_field_mapping",
    ]);
    let mut out = format!("tSequenceFileName = \"\"%CustomerSeq%\\{sequence}\"\"\n");
    // (Without it the original prints memory of the labelling plane.)
    out += "sRSatArray.asElm[1].dThickness = 80\n";
    for line in KEYS.lines() {
        let (key, values) = line.split_once(' ').unwrap();
        let values: Vec<&str> = values.split('|').collect();
        let (value, some) = (r.pick(&values), r.chance(75));
        if some {
            out += &format!("{key} = {value}\n");
        }
    }
    for (key, value) in [
        ("sCoilElementID.tCoilID", "HeadNeck_64"),
        ("sProtConsistencyInfo.tBaselineString", "N4_VB17A"),
        ("sCoilSelectMeas.sCoilStringForConversion", "HC1-7"),
        ("sWipMemBlock.tFree", "v1.2 build"),
        ("tProtocolName", "from the protocol"),
    ] {
        if r.chance(70) {
            out += &format!("{key} = \"\"{value}\"\"\n");
        }
    }
    out
}
