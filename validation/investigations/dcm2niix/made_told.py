# SPDX-License-Identifier: Apache-2.0
"""What scanners tell beside an image, for the sidecars: used by ``made_series.py --told``.

``tell`` gives the files of a series many more elements, of those the reader knows (``src/tags.rs``), with
numbers, the words the reader looks for, and texts no program should trip over (accents in ISO 8859-1 and
in UTF-8, quotes, tabulators, control characters). ``protocol_lines`` is a Siemens protocol with every key
the sidecar takes from it, each there or not, for every sequence it knows by name.
"""

from __future__ import annotations

import random

from made_up import CREATORS, FITTING, tags

# Elements the series itself decides, or that say where its pixels are.
KEPT = {
    0x00080008, 0x00080016, 0x00080018, 0x00080060, 0x00080070, 0x00200032, 0x00200037, 0x0020000D,
    0x0020000E, 0x00200011, 0x00200013, 0x00280002, 0x00280004, 0x00280006, 0x00280008, 0x00280010,
    0x00280011, 0x00280030, 0x00280100, 0x00280101, 0x00280102, 0x00280103, 0x00280120, 0x00290010,
    0x00291010, 0x00291020, 0x0025101B, 0x00211019, 0x00201002, 0x0021104F, 0x00020010, 0x00209157,
    0x00080020, 0x00080030, 0x0019100A, 0x00181312, 0x07A1100A, 0x07A11011, 0x00651050, 0x0051100B,
    0x00211158, 0x00280122,
}  # fmt: skip
TEXTS = {
    0x00080050: b"SH", 0x00080080: b"LO", 0x00080081: b"ST", 0x00080090: b"PN", 0x00081010: b"SH",
    0x00081030: b"LO", 0x0008103E: b"LO", 0x00081040: b"LO", 0x00081090: b"LO", 0x00100010: b"PN",
    0x00100020: b"LO", 0x00100030: b"DA", 0x00100040: b"CS", 0x00101010: b"AS", 0x00120063: b"LO",
    0x00180015: b"CS", 0x00180031: b"LO", 0x00181000: b"LO", 0x00181030: b"LO", 0x00181210: b"SH",
    0x00181250: b"SH", 0x00200010: b"SH", 0x00204000: b"LT", 0x00400254: b"LO", 0x00541103: b"LO",
    0x00541101: b"LO", 0x0018_9078: b"CS", 0x00211175: b"CS", 0x00431083: b"DS", 0x004310B2: b"DS", 0x00180022: b"CS", 0x00180021: b"CS",
}  # fmt: skip
WORDS = [
    b"plain", b"two words", b"Caf\xe9 M\xfcller", "Café Müller".encode(), b'the "best" one', b"a\\b\\c",
    b"tab\there", b"bell\x07 and \x0b\x0c\r\n", b"\x1b$B", "日本語".encode(), b"x" * 63 + b"\xc3\xa9",
    b"slash/and_under__score_", b"\\", b"", b"o'clock",
]  # fmt: skip
OWN = {
    0x00100030: [b"19700102", b"1970", b"abcdefgh", b"19701301"],
    0x00100040: [b"M", b"F", b"O", b""],
    0x00101010: [b"035Y", b"011M", b"Y", b"007D"],
    0x00541103: [
        b"PSF+TOF3i21s", b"OP-OSEM4i34s", b"OSEM3D-OP-PSFi10s16", b"VPFXS", b"VPFX", b"VPHD-S", b"LOR-RAMLA",
        b"3D Kinahan-Rogers", b"BLOB-OS-TF", b"FilteredBackProjection", b"Q.Clear", b"OSEM 33i8s", b"i3s40",
    ],
    0x0018_9078: [b"CSENSE", b"SENSE", b"GRAPPA"],
    0x00431083: [b"0.5\\1", b"1\\1", b"0.5\\0.333"],
    0x004310B2: [b"1\\2\\-35.5\\4\\5", b"0\\0\\12\\0\\0"],
    0x00211175: [b"ORIGINAL\\PRIMARY\\M\\ND\\DRB", b"M\\DIS2D", b"NONE"],
    0x00180021: [b"SK\\SP\\OSP", b"SP", b"NONE"],
    0x00120063: [b"DCM:113100\\one \"two\"\\three", b"one", b"a\\\\b\\", b"caf\xe9\\x\ty"],
}  # fmt: skip


def tell(r: random.Random, files: list, maker: str) -> None:
    """Many more elements, the same in all files of the series but for a few."""
    if not files:
        return
    known = [(g, e) for g, e in tags() if g << 16 | e not in KEPT]
    private = {"S": (0x19, 0x21, 0x29, 0x51), "G": (0x09, 0x19, 0x21, 0x25, 0x27, 0x43)}
    private |= {"P": (0x2001, 0x2005), "U": (0x65,)}
    ours = private.get(maker[0], ())
    known = [(g, e) for g, e in known if g % 2 == 0 or g in ours]
    known = [(g, e) for g, e in known if g not in (0x5200, 0x0054) or r.random() < 0.3]
    for g, e in r.sample(known, min(len(known), r.choice([5, 20, 60]))):
        tag = g << 16 | e
        if tag in TEXTS:
            odd = r.random() < 0.2 and TEXTS[tag] != b"DS"
            vr, value = TEXTS[tag], r.choice(WORDS if odd else OWN.get(tag, WORDS))
        elif (g, e) in FITTING and r.random() < 0.7:
            vr, value = b"LO", r.choice(FITTING[g, e]).encode("latin-1", "replace")
        else:
            vr, value = files[0].w.random_value()
            value = value or b"1 "  # (an empty number is read from other memory: DCM-03)
        some = files if r.random() < 0.95 else r.sample(files, max(1, len(files) // 2))
        for f in some:
            if g % 2 and g << 16 | 0x10 not in f.its:
                names = CREATORS.get(g, ["GEMS_IMPS_01" if g == 0x27 else "GEMS_PETD_01"])
                its = [c for c in names if c.startswith("GEMS") == (maker[0] == "G")]
                f.set(g << 16 | 0x10, b"LO", (its or names)[0])
            f.set(tag, vr, value)
    if r.random() < 0.2:
        w = files[0].w
        items = []
        for _ in range(r.choice([1, 2, 3, 11])):
            item = b""
            for e, text in ((0x100, b"113100"), (0x102, b"DCM"), (0x103, b"01"), (0x104, b"Basic")):
                if r.random() < 0.85:
                    item += w.element(0x0008, e, b"SH" if e < 0x104 else b"LO", text)
            items.append(item)
        for f in files:
            f.set(0x00120064, b"SQ", items)


SEQUENCES = [
    "ep2d_bold", "ep2d_diff", "ep2d_asl", "ep2d_pcasl", "ep2d_pcasl_UI_PHC", "tgse_pcasl_ve11c", "ep2d_pasl",
    "tgse_pasl", "ep2d_fairest", "to_ep2d_VEPCASL", "jw_tgse_VEPCASL", "ep2d_diff_fwf", "gre", "tfl",
    "ep2d_diff_sms_fwf_simple", "gre_field_mapping",
]  # fmt: skip


def protocol_lines(r: random.Random) -> list[str]:
    """The lines of a Siemens protocol."""
    out = [f'tSequenceFileName = ""%SiemensSeq%\\{r.choice(SEQUENCES)}""']

    def often(line: str, share: float = 0.7) -> None:
        if r.random() < share:
            out.append(line)

    whole = {
        "sKSpace.lPhaseEncodingLines": [64, 96, 0], "sSliceArray.ucImageNumb": [0, 1], "sSliceArray.ucMode": [1, 2, 4],
        "sKSpace.lBaseResolution": [64, 320, 0], "sKSpace.uc2DInterpolation": [0, 1],
        "sKSpace.ucPhasePartialFourier": [1, 2, 4, 8, 16, 0], "sFastImaging.lEchoSpacing": [560, 0],
        "lContrasts": [1, 2, 3], "sDiffusion.dsScheme": [0, 1, 2], "ucReadOutMode": [0, 1, 2, 3],
        "sPat.lAccelFactPE": [1, 2, 3, 0], "sPat.lAccelFact3D": [1, 2, 0], "sPat.lRefLinesPE": [24, 0],
        "ucCoilCombineMode": [1, 2, 4], "sPat.ucPATMode": [1, 2, 256], "sPrepPulses.ucMTC": [0, 1],
        "sProtConsistencyInfo.ulConvFromVersion": [63010001, 0],
    }  # fmt: skip
    for key, values in whole.items():
        often(f"{key} = {r.choice(values)}")
    real = {
        "sPat.dTotalAccelFact": [1.0, 4.5, 8], "alTE[0]": [4920, 2460], "alTE[1]": [7380, 0],
        "sAsl.sPostLabelingDelay[0]": [1800000], "sAsl.ulLabelingDuration": [1500000], "dAveragesDouble": [1.0, 1.4],
        "lDelayTimeInTR": [0, 500000], "sKSpace.dPhaseOversamplingForDialog": [0, 0.2], "sKSpace.dPhaseResolution": [1, 0.85],
        "sTXSPEC.asNucleusInfo[0].flReferenceAmplitude": [245.3], "sGRADSPEC.asGPAData[0].lOffsetX": [-1200, 0],
        "sGRADSPEC.asGPAData[0].lOffsetY": [33], "sGRADSPEC.asGPAData[0].lOffsetZ": [0, 4], "sGRADSPEC.lOffsetX": [77],
        "sGRADSPEC.lOffsetY": [78], "sGRADSPEC.lOffsetZ": [-79], "sRSatArray.asElm[1].dThickness": [80, 0],
        "sRSatArray.asElm[1].ulShape": [1], "sRSatArray.asElm[1].sPosition.dTra": [-60.5], "sRSatArray.asElm[1].sNormal.dTra": [1],
    }  # fmt: skip
    for key, values in real.items():
        often(f"{key} = {r.choice(values)}")
    for i in range(5):
        often(f"sGRADSPEC.alShimCurrent[{i}] = {r.randint(-900, 900)}")
    for name, some in (
        ("alTI", 9),
        ("sWipMemBlock.alFree", 40),
        (r.choice(["sWipMemBlock.adFree", "sWiPMemBlock.adFree"]), 14),
    ):
        if r.random() < 0.8:
            for i in range(some):
                often(
                    f"{name}[{i}] = {r.choice([r.randint(1, 3000), 1500000, round(r.uniform(-1, 9), 4), 0])}",
                    0.85,
                )
    texts = {
        "sCoilElementID.tCoilID": "HeadNeck_64", "sProtConsistencyInfo.tMeasuredBaselineString": "N4_VE11C_LATEST_20160120",
        "sProtConsistencyInfo.tBaselineString": "N4_VB17A", "sCoilSelectMeas.sCoilStringForConversion": "HC1-7;NC1",
        "sWipMemBlock.tFree": r.choice(["v1.2", "x" * r.choice([300, 300, 2000])]), "tProtocolName": "from_protocol",
    }  # fmt: skip
    for key, value in texts.items():
        often(f'{key} = ""{value}""')
    if r.random() < 0.7:
        n = r.choice([0, 1, 6, 30])
        out.append(f"sDiffusion.sFreeDiffusionData.lDiffDirections = {n}")
        for i in range(n):
            for axis in ("dSag", "dCor", "dTra"):
                often(
                    f"sDiffusion.sFreeDiffusionData.asDiffDirVector[{i}].{axis} = {r.uniform(-1, 1):.6f}",
                    0.95,
                )
    r.shuffle(out)
    return out
