// SPDX-License-Identifier: Apache-2.0
//! Mosaics (§35): a volume's slices as the tiles of one image, `VolSS2MosSS`, `MosSS2VolSS` and
//! `CheckMosaic`. All arithmetic on 32-bit signed integers, division truncating toward zero,
//! products and sums wrapping. FS-229: a division FreeSurfer's processor traps on (by 0, or of
//! -2147483648 by -1) is a message and 1 in both modes.

use larmorx_core::defects::FS_229;

use crate::process::Process;

/// Whether `a / b` (and `a % b`) traps on x86-64.
fn traps(a: i32, b: i32) -> bool {
    b == 0 || (a == i32::MIN && b == -1)
}

/// A mosaic call's outcome: its return, the outputs it wrote and the out-of-bounds flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MosaicPlace {
    /// The return: 0, or 1 when nothing was written.
    pub ret: i32,
    /// The outputs (`cmos`, `rmos` for `VolSS2MosSS`; `cvol`, `rvol`, `svol` for `MosSS2VolSS`),
    /// `None` when untouched.
    pub out: Option<[i32; 3]>,
    /// The out-of-bounds flag (when there are outputs).
    pub oob: i32,
}

impl MosaicPlace {
    fn none() -> MosaicPlace {
        MosaicPlace {
            ret: 1,
            out: None,
            oob: 0,
        }
    }
}

impl Process {
    /// FS-229's end of a mosaic call: the message, nothing written, 1.
    fn mosaic_trap(
        &mut self,
        func: &str,
        ncvol: i32,
        nrvol: i32,
        ncmos: i32,
        nrmos: i32,
    ) -> MosaicPlace {
        self.note(
            &FS_229,
            format!(
                "{func}: a division by 0 or of -2147483648 by -1 (the image {ncvol} x {nrvol}, the mosaic {ncmos} x {nrmos}): 1 (FreeSurfer crashes)"
            ),
        );
        self.put_err(
            format!(
                "ERROR: {func}: the image ({ncvol} x {nrvol}) cannot tile the mosaic ({ncmos} x {nrmos})\n"
            )
            .as_bytes(),
        );
        MosaicPlace::none()
    }

    /// The two checks of a mosaic's size (§35): `None` when they pass.
    fn mosaic_checks(
        &mut self,
        func: &str,
        word: &str,
        ncvol: i32,
        nrvol: i32,
        ncmos: i32,
        nrmos: i32,
    ) -> Option<MosaicPlace> {
        if traps(ncmos, ncvol) {
            return Some(self.mosaic_trap(func, ncvol, nrvol, ncmos, nrmos));
        }
        if ncmos % ncvol != 0 {
            self.put_err(
                format!(
                    "ERROR: {word}: number of columns in the mosaic ({ncmos}) \nis not an integer multiple of the number of columns in \nthe image ({ncvol})\n"
                )
                .as_bytes(),
            );
            return Some(MosaicPlace::none());
        }
        if traps(nrmos, nrvol) {
            return Some(self.mosaic_trap(func, ncvol, nrvol, ncmos, nrmos));
        }
        if nrmos % nrvol != 0 {
            self.put_err(
                format!(
                    "ERROR: {word}: number of row in the mosaic ({nrmos}) \nis not an integer multiple of the number of rows in \nthe image ({nrvol})\n"
                )
                .as_bytes(),
            );
            return Some(MosaicPlace::none());
        }
        None
    }

    /// `VolSS2MosSS(cvol, rvol, svol, ncvol, nrvol, ncmos, nrmos, &cmos, &rmos, oob)` (§35).
    #[allow(clippy::too_many_arguments)]
    pub fn vol_ss2_mos_ss(
        &mut self,
        cvol: i32,
        rvol: i32,
        svol: i32,
        ncvol: i32,
        nrvol: i32,
        ncmos: i32,
        nrmos: i32,
    ) -> MosaicPlace {
        const F: &str = "VolSS2MosSS";
        if let Some(r) = self.mosaic_checks(F, F, ncvol, nrvol, ncmos, nrmos) {
            return r;
        }
        let t = ncmos / ncvol;
        if traps(svol, t) {
            return self.mosaic_trap(F, ncvol, nrvol, ncmos, nrmos);
        }
        let cmos = (svol % t).wrapping_mul(ncvol).wrapping_add(cvol);
        let rmos = (svol / t).wrapping_mul(nrvol).wrapping_add(rvol);
        let oob = cmos < 0 || cmos >= ncmos || rmos < 0 || rmos >= nrmos;
        MosaicPlace {
            ret: 0,
            out: Some([cmos, rmos, 0]),
            oob: i32::from(oob),
        }
    }

    /// `MosSS2VolSS(cmos, rmos, ncmos, nrmos, ncvol, nrvol, nsvol, &cvol, &rvol, &svol, oob)`
    /// (§35).
    #[allow(clippy::too_many_arguments)]
    pub fn mos_ss2_vol_ss(
        &mut self,
        cmos: i32,
        rmos: i32,
        ncmos: i32,
        nrmos: i32,
        ncvol: i32,
        nrvol: i32,
        nsvol: i32,
    ) -> MosaicPlace {
        const F: &str = "MosSS2VolSS";
        if let Some(r) = self.mosaic_checks(F, "MosSS2Vol", ncvol, nrvol, ncmos, nrmos) {
            return r;
        }
        if traps(cmos, ncvol) || traps(rmos, nrvol) {
            return self.mosaic_trap(F, ncvol, nrvol, ncmos, nrmos);
        }
        let cvol = cmos % ncvol;
        let rvol = rmos % nrvol;
        let svol = (cmos / ncvol).wrapping_add((rmos / nrvol).wrapping_mul(ncmos / ncvol));
        // "outside 0 .. n - 1" as `v < 0 || v >= n` (an n of -2147483648 holds no value: observed)
        let outside = |v: i32, n: i32| v < 0 || v >= n;
        let oob = outside(cvol, ncvol) || outside(rvol, nrvol) || outside(svol, nsvol);
        MosaicPlace {
            ret: 0,
            out: Some([cvol, rvol, svol]),
            oob: i32::from(oob),
        }
    }

    /// `CheckMosaic()` (§35): a volume of 8 x 3 x 11 in a mosaic of 32 x 9, every voxel to the
    /// mosaic and back (one line each), then slice 11 to the mosaic and back. Returns 0.
    pub fn check_mosaic(&mut self) -> i32 {
        let (ncvol, nrvol, nsvol, ncmos, nrmos) = (8, 3, 11, 32, 9);
        let mut text = String::new();
        let line = |text: &mut String, v: [i32; 11]| {
            text.push_str(&format!(
                "{:5}  {:2} {:2} {:2}   {:3} {:3}    {:2} {:2} {:2}  {}  {}\n",
                v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10]
            ));
        };
        let (mut n, mut c2, mut r2, mut s2, mut ok) = (0, 0, 0, 0, 0);
        let mut oob;
        let (mut c, mut r, mut s) = (0, 0, 0);
        while s < nsvol {
            r = 0;
            while r < nrvol {
                c = 0;
                while c < ncvol {
                    let m = self.vol_ss2_mos_ss(c, r, s, ncvol, nrvol, ncmos, nrmos);
                    let [cm, rm, _] = m.out.unwrap_or([0; 3]);
                    let v = self.mos_ss2_vol_ss(cm, rm, ncmos, nrmos, ncvol, nrvol, nsvol);
                    [c2, r2, s2] = v.out.unwrap_or([0; 3]);
                    oob = v.oob;
                    ok = i32::from(c2 == c && r2 == r && s2 == s);
                    line(&mut text, [n, c, r, s, cm, rm, c2, r2, s2, oob, ok]);
                    n += 1;
                    c += 1;
                }
                r += 1;
            }
            s += 1;
        }
        text.push_str("-----------------------------------\n");
        let m = self.vol_ss2_mos_ss(0, 0, 11, ncvol, nrvol, ncmos, nrmos);
        let [cm, rm, _] = m.out.unwrap_or([0; 3]);
        oob = m.oob;
        line(&mut text, [n, c, r, s, cm, rm, c2, r2, s2, oob, ok]);
        let v = self.mos_ss2_vol_ss(cm, rm, ncmos, nrmos, ncvol, nrvol, nsvol);
        [c2, r2, s2] = v.out.unwrap_or([0; 3]);
        oob = v.oob;
        line(&mut text, [n, c, r, s, cm, rm, c2, r2, s2, oob, ok]);
        self.put_out(text.as_bytes());
        0
    }

    /// `Matlab_Install_printf(f)` (§38): the function kept, never called; 0.
    pub fn matlab_install_printf(&mut self) -> i32 {
        0
    }
}
