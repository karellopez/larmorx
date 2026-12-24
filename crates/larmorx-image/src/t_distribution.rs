// SPDX-License-Identifier: Apache-2.0
//! Student's t distribution, `itk::Statistics::TDistribution` (ITK v5.4.5), with the SLATEC
//! functions it calls (`dbetai`, the incomplete beta function, and under it `dlbeta`,
//! `dgamma`, `dlngam`, `d9lgmc`, `dlnrel`, `dcsevl`, `initds`): the same expressions in the
//! same order, with larmorx's correctly rounded `exp` and `log`. SLATEC's error routine, which
//! in ITK prints a line and goes on, prints nothing here; [`cdf`] says where it would.
//!
//! SLATEC is a work of the United States Government (public domain), as its copy in ITK's
//! `Modules/ThirdParty/Netlib` is.

use larmorx_core::math::{exp, log, sin};

/// `d1mach(1)`: the smallest positive normal double.
const TINY: f64 = f64::MIN_POSITIVE;
/// `d1mach(3)`: the smallest relative spacing (`DBL_EPSILON / 2`).
const EPS_HALF: f64 = f64::EPSILON / 2.0;
/// `ln √(2π)`.
const SQ2PIL: f64 = 0.918_938_533_204_672_7;

/// `d9lgmc`'s Chebyshev series of the log-gamma correction.
#[rustfmt::skip]
const ALGMCS: [f64; 15] = [
    0.16663894804518634,
    -1.384948176067564e-05,
    9.81082564692473e-09,
    -1.809129475572494e-11,
    6.221098041892606e-14,
    -3.399615005417722e-16,
    2.683181998482699e-18,
    -2.868042435334643e-20,
    3.9628370610464347e-22,
    -6.831888753985767e-24,
    1.4292273559424982e-25,
    -3.5475981581010704e-27,
    1.025680058010471e-28,
    -3.401102254316749e-30,
    1.276642195630063e-31,
];
/// `dgamma`'s Chebyshev series of `Γ(1 + y) − 0.9375`.
#[rustfmt::skip]
const GAMCS: [f64; 42] = [
    0.00857119559098933,
    0.004415381324841007,
    0.05685043681599363,
    -0.00421983539641856,
    0.0013268081812124603,
    -0.00018930245297988805,
    3.606925327441245e-05,
    -6.056761904460864e-06,
    1.0558295463022833e-06,
    -1.811967365542384e-07,
    3.117724964715322e-08,
    -5.354219639019687e-09,
    9.193275519859589e-10,
    -1.5779412802883398e-10,
    2.7079806229349544e-11,
    -4.64681865382573e-12,
    7.97335019200742e-13,
    -1.368078209830916e-13,
    2.3473194865638007e-14,
    -4.027432614949067e-15,
    6.910051747372101e-16,
    -1.185584500221993e-16,
    2.034148542496374e-17,
    -3.490054341717406e-18,
    5.987993856485306e-19,
    -1.027378057872228e-19,
    1.7627028160605298e-20,
    -3.024320653735306e-21,
    5.188914660218398e-22,
    -8.902770842456576e-23,
    1.5274740684933426e-23,
    -2.620731256187363e-24,
    4.496464047830539e-25,
    -7.714712731336878e-26,
    1.323635453126044e-26,
    -2.2709994129429287e-27,
    3.8964189980039913e-28,
    -6.685198115125953e-29,
    1.1469986631400244e-29,
    -1.9679385863451348e-30,
    3.376448816585338e-31,
    -5.793070335782136e-32,
];
/// `dlnrel`'s Chebyshev series of `ln(1 + x)`.
#[rustfmt::skip]
const ALNRCS: [f64; 43] = [
    1.037869356274377,
    -0.13364301504908918,
    0.019408249135520562,
    -0.0030107551127535777,
    0.0004869461479715485,
    -8.105488189317536e-05,
    1.3778847799559525e-05,
    -2.380221089435897e-06,
    4.1640416213865184e-07,
    -7.359582837807599e-08,
    1.3117611876241675e-08,
    -2.3546709317742423e-09,
    4.2522773276035e-10,
    -7.71908941348408e-11,
    1.407574648135907e-11,
    -2.5769072058024682e-12,
    4.734240666629442e-13,
    -8.724901267474264e-14,
    1.612461490274055e-14,
    -2.9875652015665774e-15,
    5.548070120908289e-16,
    -1.0324619158271569e-16,
    1.9250239203049852e-17,
    -3.595507346526515e-18,
    6.726454253787686e-19,
    -1.260262416873522e-19,
    2.364488440860621e-20,
    -4.4419377050807936e-21,
    8.354659446403425e-22,
    -1.5731559416479563e-22,
    2.9653128740247425e-23,
    -5.594958348181595e-24,
    1.056635426883568e-24,
    -1.9972483680670205e-25,
    3.778297781883936e-26,
    -7.153158688908174e-27,
    1.3552488463674214e-27,
    -2.5694673048487566e-28,
    4.8747756066216946e-29,
    -9.254211253084972e-30,
    1.757859784176024e-30,
    -3.341002667773101e-31,
    6.353393618023618e-32,
];

/// `initds`: how many terms of `series` give the accuracy `eta` (summed in float from the end).
fn initds(series: &[f64], eta: f32) -> usize {
    let mut err = 0.0f32;
    let mut i = 0;
    for k in (1..=series.len()).rev() {
        i = k;
        err += (series[k - 1] as f32).abs();
        if err > eta {
            break;
        }
    }
    i
}

/// `dcsevl`: the Chebyshev series `cs` at `x`.
fn dcsevl(x: f64, cs: &[f64]) -> f64 {
    let (mut b0, mut b1, mut b2) = (0.0, 0.0, 0.0);
    let twox = x * 2.0;
    for &c in cs.iter().rev() {
        b2 = b1;
        b1 = b0;
        b0 = twox * b1 - b2 + c;
    }
    (b0 - b2) * 0.5
}

/// `d9lgmc`: the log-gamma correction factor for `x ≥ 10`.
fn d9lgmc(x: f64) -> f64 {
    let n = initds(&ALGMCS, EPS_HALF as f32);
    let xbig = 1.0 / EPS_HALF.sqrt();
    let xmax = exp(log(f64::MAX / 12.0).min(-log(TINY * 12.0)));
    if x >= xmax {
        return 0.0;
    }
    if x < xbig {
        let r = 10.0 / x;
        dcsevl(r * r * 2.0 - 1.0, &ALGMCS[..n]) / x
    } else {
        1.0 / (x * 12.0)
    }
}

/// `dgamma` for a positive argument below its overflow (171.6), the only ones `dlbeta` gives.
fn dgamma(x: f64) -> f64 {
    let terms = initds(&GAMCS, EPS_HALF as f32 * 0.1);
    let y = x.abs();
    if y <= 10.0 {
        let mut n = x as i64;
        if x < 0.0 {
            n -= 1;
        }
        let y = x - n as f64;
        n -= 1;
        let mut r = dcsevl(y * 2.0 - 1.0, &GAMCS[..terms]) + 0.9375;
        if n > 0 {
            for i in 1..=n {
                r *= y + i as f64;
            }
        } else {
            for i in 1..=-n {
                r /= x + i as f64 - 1.0;
            }
        }
        return r;
    }
    let r = exp((y - 0.5) * log(y) - y + SQ2PIL + d9lgmc(y));
    if x > 0.0 {
        return r;
    }
    let pi = std::f64::consts::PI;
    -pi / (y * sin(pi * y) * r)
}

/// `dlngam`: `ln |Γ(x)|` for a positive argument.
fn dlngam(x: f64) -> f64 {
    if x.abs() <= 10.0 {
        log(dgamma(x).abs())
    } else {
        SQ2PIL + (x - 0.5) * log(x) - x + d9lgmc(x.abs())
    }
}

/// `dlnrel`: `ln(1 + x)`.
fn dlnrel(x: f64) -> f64 {
    if x.abs() <= 0.375 {
        let n = initds(&ALNRCS, EPS_HALF as f32 * 0.1);
        x * (1.0 - x * dcsevl(x / 0.375, &ALNRCS[..n]))
    } else {
        log(x + 1.0)
    }
}

/// `dlbeta`: the logarithm of the complete beta function.
fn dlbeta(a: f64, b: f64) -> f64 {
    let p = if a <= b { a } else { b };
    let q = if a >= b { a } else { b };
    if p >= 10.0 {
        let corr = d9lgmc(p) + d9lgmc(q) - d9lgmc(p + q);
        return log(q) * -0.5
            + SQ2PIL
            + corr
            + (p - 0.5) * log(p / (p + q))
            + q * dlnrel(-p / (p + q));
    }
    if q >= 10.0 {
        let corr = d9lgmc(q) - d9lgmc(p + q);
        return dlngam(p) + corr + p - p * log(p + q) + (q - 0.5) * dlnrel(-p / (p + q));
    }
    log(dgamma(p) * (dgamma(q) / dgamma(p + q)))
}

/// Fortran's `AINT`: truncation towards zero.
fn aint(x: f64) -> f64 {
    if x > 0.0 { x.floor() } else { -(-x).floor() }
}

/// `dbetai`: the incomplete beta function ratio `I_x(pin, qin)`.
pub fn dbetai(x: f64, pin: f64, qin: f64) -> f64 {
    let eps = EPS_HALF;
    let alneps = log(eps);
    let sml = TINY;
    let alnsml = log(sml);
    let (mut y, mut p, mut q) = (x, pin, qin);
    if !((q <= p && x < 0.8) || x < 0.2) {
        y = 1.0 - y;
        p = qin;
        q = pin;
    }
    let turned = |r: f64| if y != x || p != pin { 1.0 - r } else { r };
    if (p + q) * y / (p + 1.0) < eps {
        let xb = p * log(if y >= sml { y } else { sml }) - log(p) - dlbeta(p, q);
        let r = if xb > alnsml && y != 0.0 {
            exp(xb)
        } else {
            0.0
        };
        return turned(r);
    }
    let mut ps = q - aint(q);
    if ps == 0.0 {
        ps = 1.0;
    }
    let xb = p * log(y) - dlbeta(ps, p) - log(p);
    let mut r = 0.0;
    if xb >= alnsml {
        r = exp(xb);
        let mut term = r * p;
        if ps != 1.0 {
            let d = alneps / log(y);
            let n = (if d >= 4.0 { d } else { 4.0 }) as i64;
            for i in 1..=n {
                let xi = i as f64;
                term = term * (xi - ps) * y / xi;
                r += term / (p + xi);
            }
        }
    }
    if q > 1.0 {
        let xb = p * log(y) + q * log(1.0 - y) - dlbeta(p, q) - log(q);
        let d = xb / alnsml;
        let mut ib = (if d >= 0.0 { d } else { 0.0 }) as i64;
        let mut term = exp(xb - ib as f64 * alnsml);
        let c = 1.0 / (1.0 - y);
        let p1 = q * c / (p + q - 1.0);
        let mut finsum = 0.0;
        let mut n = q as i64;
        if q == n as f64 {
            n -= 1;
        }
        for i in 1..=n {
            if p1 <= 1.0 && term / eps <= finsum {
                break;
            }
            let xi = i as f64;
            term = (q - xi + 1.0) * c * term / (p + q - xi);
            if term > 1.0 {
                ib -= 1;
                term *= sml;
            }
            if ib == 0 {
                finsum += term;
            }
        }
        r += finsum;
    }
    turned(r).clamp(0.0, 1.0)
}

/// `TDistribution::CDF(x, dof)`: the cumulative distribution function of Student's t with
/// `dof` degrees of freedom. With `dof = 0` ITK's SLATEC prints `P AND/OR Q IS LE ZERO`, goes
/// on with infinities and ends with 0 for the incomplete beta function: a step from 0 to 1.
pub fn cdf(x: f64, dof: u64) -> f64 {
    let half = if dof == 0 {
        0.0
    } else {
        let dof = dof as f64;
        let bx = dof / (dof + (x * x));
        0.5 * dbetai(bx, dof / 2.0, 0.5)
    };
    if x >= 0.0 { 1.0 - half } else { half }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        // One degree of freedom is Cauchy's distribution: CDF(1) = 3/4.
        assert!((cdf(1.0, 1) - 0.75).abs() < 1e-15);
        assert!((cdf(-1.0, 1) - 0.25).abs() < 1e-15);
        assert_eq!(cdf(0.0, 7), 0.5);
        // Two degrees of freedom: 1/2 + x / (2 √(2 + x²)).
        for x in [0.3, 1.7, 4.0, 25.0] {
            let exact = 0.5 + x / (2.0 * (2.0f64 + x * x).sqrt());
            assert!(
                (cdf(x, 2) - exact).abs() < 1e-14,
                "{x}: {} {exact}",
                cdf(x, 2)
            );
        }
        // Many degrees of freedom: the normal distribution.
        assert!((cdf(1.959_963_984_540_054, 100_000_000) - 0.975).abs() < 1e-7);
        // The branches of dlbeta (p and q at least 10) and of the finite sum.
        assert!((dbetai(0.5, 12.0, 12.0) - 0.5).abs() < 1e-14);
        assert!((dbetai(0.3, 2.0, 5.5) + dbetai(0.7, 5.5, 2.0) - 1.0).abs() < 1e-14);
    }
}
