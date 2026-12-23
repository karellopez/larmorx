// SPDX-License-Identifier: Apache-2.0
//! The actions on values (`specs/mris_calc.md` §4.1): many values at a time. FreeSurfer's processor
//! has its own rules for what is no number; they are followed where some of the values are not
//! finite, and where finite values can give no number.

use std::sync::atomic::{AtomicBool, Ordering};

use larmorx_core::math::Libm;
use larmorx_fs_core::sse::{
    add32, div32, div64, mul32, mul64, narrow, sqrt32, sub32, sub64, widen,
};

/// An action that gives a value for each value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Mul,
    Div,
    Mod,
    Add,
    Pow,
    Sub,
    Sub0,
    Sratio,
    PctDiff,
    PctDiff0,
    Sqd,
    Set,
    Atan2,
    Bcor,
    Mag,
    Eq,
    Lt,
    Lte,
    Gt,
    Gte,
    Masked,
    And,
    Or,
    AndBits,
    OrBits,
    UpperLimit,
    LowerLimit,
    Sqr,
    Sqrt,
    Not,
    Sig2p,
    Log10,
    Abs,
    Inv,
    Sign,
    Log,
    /// The least value and the range.
    Norm(f32, f32),
}

/// The actions by their names, those of two values first.
pub const ACTIONS: [(&[u8], Action); 37] = [
    (b"mul", Action::Mul),
    (b"div", Action::Div),
    (b"mod", Action::Mod),
    (b"add", Action::Add),
    (b"pow", Action::Pow),
    (b"sub", Action::Sub),
    (b"sub0", Action::Sub0),
    (b"sratio", Action::Sratio),
    (b"pctdiff", Action::PctDiff),
    (b"pctdiff0", Action::PctDiff0),
    (b"sqd", Action::Sqd),
    (b"set", Action::Set),
    (b"atan2", Action::Atan2),
    (b"bcor", Action::Bcor),
    (b"mag", Action::Mag),
    (b"eq", Action::Eq),
    (b"lt", Action::Lt),
    (b"lte", Action::Lte),
    (b"gt", Action::Gt),
    (b"gte", Action::Gte),
    (b"masked", Action::Masked),
    (b"and", Action::And),
    (b"or", Action::Or),
    (b"andbw", Action::AndBits),
    (b"orbw", Action::OrBits),
    (b"upperlimit", Action::UpperLimit),
    (b"lowerlimit", Action::LowerLimit),
    (b"sqr", Action::Sqr),
    (b"sqrt", Action::Sqrt),
    (b"not", Action::Not),
    (b"sig2p", Action::Sig2p),
    (b"log10", Action::Log10),
    (b"abs", Action::Abs),
    (b"inv", Action::Inv),
    (b"sign", Action::Sign),
    (b"log", Action::Log),
    (b"norm", Action::Norm(0.0, 0.0)),
];

impl Action {
    /// Whether it takes a second value.
    pub fn takes_two(self) -> bool {
        let at = ACTIONS.iter().position(|(_, a)| *a == self);
        at.is_some_and(|k| k < 27)
    }
}

/// What the actions need beside the values, and what they met.
pub struct Work {
    pub libm: Libm,
    reproduce: bool,
    /// A value no 32-bit integer holds met by a bitwise action (FS-17).
    pub too_large: AtomicBool,
}

impl Work {
    pub fn new(libm: Libm, reproduce: bool) -> Work {
        Work {
            libm,
            reproduce,
            too_large: AtomicBool::new(false),
        }
    }

    fn integer(&self, v: f32) -> i32 {
        if v > -2_147_483_904.0 && v < 2_147_483_648.0 {
            return v as i32;
        }
        self.too_large.store(true, Ordering::Relaxed);
        if self.reproduce { i32::MIN } else { v as i32 }
    }

    /// The action on each pair of values; `b` is empty for an action of one value.
    pub fn apply(&self, action: Action, a: &[f32], b: &[f32], to: &mut [f32]) {
        let finite = |v: &[f32]| v.iter().fold(true, |all, v| all & v.is_finite());
        if finite(a) && finite(b) {
            self.each::<Plain>(action, a, b, to);
        } else {
            self.each::<Exact>(action, a, b, to);
            // (each result went through a `double`: what is no number is a quiet one)
            for v in to.iter_mut().filter(|v| v.is_nan()) {
                *v = narrow(widen(*v));
            }
        }
    }

    fn each<A: Arithmetic>(&self, action: Action, a: &[f32], b: &[f32], to: &mut [f32]) {
        /// The smallest normal number, and twice it.
        const TINY: f32 = f32::MIN_POSITIVE;
        const SMALL: f32 = 2.0 * f32::MIN_POSITIVE;
        let two = |to: &mut [f32], f: &dyn Fn(f32, f32) -> f32| {
            for ((to, &a), &b) in to.iter_mut().zip(a).zip(b) {
                *to = f(a, b);
            }
        };
        // (written out where many values are taken at a time)
        macro_rules! two {
            ($f:expr) => {{
                let f = $f;
                for ((to, &a), &b) in to.iter_mut().zip(a).zip(b) {
                    *to = f(a, b);
                }
            }};
        }
        macro_rules! one {
            ($f:expr) => {{
                let f = $f;
                for (to, &a) in to.iter_mut().zip(a) {
                    *to = f(a);
                }
            }};
        }
        let small = |v: f32| v.abs() < SMALL;
        let pctdiff = |a: f32, b: f32| {
            let mean = mul32(add32(add32(a, b), TINY), 0.5);
            div32(mul32(sub32(a, b), 100.0), mean)
        };
        let keep = |keep: bool, v: f32| if keep { v } else { 0.0 };
        let libm = &self.libm;
        match action {
            Action::Mul => two!(A::mul),
            Action::Div => two!(|a, b: f32| if b == 0.0 { 0.0 } else { A::div(a, b) }),
            Action::Mod => two(to, &remainder),
            Action::Add => two!(A::add),
            Action::Pow => two(to, &|a, b| libm.powf(a, b)),
            Action::Sub => two!(A::sub),
            Action::Sub0 => two!(|a, b| keep(!small(a) && !small(b), A::sub(a, b))),
            Action::Sratio => two(to, &|a, b| match () {
                () if small(a) || small(b) => 0.0,
                () if a > b => div32(a, add32(b, TINY)),
                () => div32(-b, add32(a, TINY)),
            }),
            Action::PctDiff => two(to, &pctdiff),
            Action::PctDiff0 => two(to, &|a, b| {
                if small(a) || small(b) {
                    0.0
                } else {
                    pctdiff(a, b)
                }
            }),
            Action::Sqd => two!(|a, b| {
                let d = A::sub(a, b);
                A::mul(d, d)
            }),
            Action::Set => to.copy_from_slice(b),
            Action::Atan2 => two(to, &|a, b| libm.atan2f(a, b)),
            Action::Bcor => two(to, &|a, b| {
                let p = libm.pow(10.0, widen(-a.abs()));
                let p = sub64(1.0, libm.pow(sub64(1.0, p), widen(b)));
                narrow(mul64(sign(a), -libm.log10(p)))
            }),
            Action::Mag => two!(|a, b| sqrt32(A::add(A::mul(a, a), A::mul(b, b)))),
            Action::Eq => two!(|a, b| keep(a == b, a)),
            Action::Lt => two!(|a, b| keep(a < b, a)),
            Action::Lte => two!(|a, b| keep(a <= b, a)),
            Action::Gt => two!(|a, b| keep(a > b, a)),
            Action::Gte => two!(|a, b| keep(a >= b, a)),
            Action::Masked => two!(|a, b| if b == 0.0 { b } else { a }),
            Action::And => two!(|a, b| f32::from(u8::from(a != 0.0 && b != 0.0))),
            Action::Or => two!(|a, b| f32::from(u8::from(a != 0.0 || b != 0.0))),
            Action::AndBits => two(to, &|a, b| (self.integer(a) & self.integer(b)) as f32),
            Action::OrBits => two(to, &|a, b| (self.integer(a) | self.integer(b)) as f32),
            Action::UpperLimit => two!(|a, b| if b <= a { b } else { a }),
            Action::LowerLimit => two!(|a, b| if a <= b { b } else { a }),
            Action::Sqr => one!(|a| A::mul(a, a)),
            Action::Sqrt => one!(sqrt32),
            Action::Not => one!(|a| if a > 0.5 { 0.0 } else { 1.0 }),
            Action::Sig2p => one!(|a: f32| narrow(libm.pow(10.0, widen(-a.abs())))),
            Action::Log10 => one!(|a| if a <= 0.0 { 0.0 } else { libm.log10f(a) }),
            Action::Log => one!(|a| if a <= 0.0 { 0.0 } else { libm.logf(a) }),
            Action::Abs => one!(f32::abs),
            Action::Inv => one!(|a| narrow(div64(1.0, widen(a)))),
            Action::Sign => one!(|a| sign(a) as f32),
            Action::Norm(least, range) => one!(|a| {
                let v = sub32(a, least);
                if range == 0.0 { 0.0 } else { div32(v, range) }
            }),
        }
    }
}

fn sign(a: f32) -> f64 {
    match () {
        () if a < 0.0 => -1.0,
        () if a > 0.0 => 1.0,
        () => 0.0,
    }
}

/// The C library's `fmodf`.
fn remainder(a: f32, b: f32) -> f32 {
    match () {
        () if a.is_nan() => a,
        () if b.is_nan() => b,
        () if a.is_infinite() || b == 0.0 => f32::from_bits(0xffc0_0000),
        () => a % b,
    }
}

/// The four operations: of finite values, and of any with the processor's rules.
trait Arithmetic {
    fn add(a: f32, b: f32) -> f32;
    fn sub(a: f32, b: f32) -> f32;
    fn mul(a: f32, b: f32) -> f32;
    fn div(a: f32, b: f32) -> f32;
}

struct Plain;
struct Exact;

impl Arithmetic for Plain {
    #[inline(always)]
    fn add(a: f32, b: f32) -> f32 {
        a + b
    }
    #[inline(always)]
    fn sub(a: f32, b: f32) -> f32 {
        a - b
    }
    #[inline(always)]
    fn mul(a: f32, b: f32) -> f32 {
        a * b
    }
    #[inline(always)]
    fn div(a: f32, b: f32) -> f32 {
        a / b
    }
}

impl Arithmetic for Exact {
    fn add(a: f32, b: f32) -> f32 {
        add32(a, b)
    }
    fn sub(a: f32, b: f32) -> f32 {
        sub32(a, b)
    }
    fn mul(a: f32, b: f32) -> f32 {
        mul32(a, b)
    }
    fn div(a: f32, b: f32) -> f32 {
        div32(a, b)
    }
}
