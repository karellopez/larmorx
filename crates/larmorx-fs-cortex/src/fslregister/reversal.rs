// SPDX-License-Identifier: Apache-2.0
//! Whether a registration may have left and right changed places (`specs/fslregister.md` §2, step 9; FS-2234).

use larmorx_core::cscan::sscanf_f64;

/// By the registration's first number: below 0 for a volume stored the usual way, above 0 for one whose columns run to the right.
pub(super) fn by_matrix(register: &[u8], to_the_right: bool) -> bool {
    // (a name, two sizes, an intensity, then the matrix)
    let row = register.split(|&c| c == b'\n').nth(4).unwrap_or_default();
    let first = sscanf_f64(row).unwrap_or_default();
    if to_the_right {
        first > 0.0
    } else {
        first < 0.0
    }
}

/// By the subject's name read as arithmetic and compared with 0, as FreeSurfer's script has it: letters are variables without a value, capital letters
/// digits. The error's text for a name that is no expression.
pub(super) fn by_name(name: &[u8]) -> Result<bool, String> {
    let mut reader = Reader {
        rest: name,
        said: String::new(),
    };
    match reader.sum().filter(|_| reader.rest.is_empty()) {
        Some(v) => Ok(v < 0.0),
        None => Err(reader.said + "(standard_in) 1: syntax error\n"),
    }
}

struct Reader<'a> {
    rest: &'a [u8],
    said: String,
}

impl Reader<'_> {
    /// The next letter, those that the language does not have told and left out.
    fn next(&mut self) -> Option<u8> {
        loop {
            let c = *self.rest.first()?;
            if c.is_ascii_alphanumeric() || b".+-*/%^()".contains(&c) {
                return Some(c);
            }
            self.rest = &self.rest[1..];
            let shown = char::from(c);
            self.said += &format!("(standard_in) 1: illegal character: {shown}\n");
        }
    }

    fn take(&mut self, of: &[u8]) -> Option<u8> {
        let c = self.next().filter(|c| of.contains(c))?;
        self.rest = &self.rest[1..];
        Some(c)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        while let Some(c) = self.take(b"+-") {
            let by = self.product()?;
            v += if c == b'+' { by } else { -by };
        }
        Some(v)
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.signed()?;
        while let Some(c) = self.take(b"*/%") {
            let by = self.signed()?;
            v = match c {
                b'*' => v * by,
                b'/' => v / by,
                _ => v % by,
            };
        }
        Some(v)
    }

    fn signed(&mut self) -> Option<f64> {
        if self.take(b"-").is_some() {
            return self.signed().map(|v| -v);
        }
        if self.take(b"(").is_some() {
            let v = self.sum()?;
            return self.take(b")").map(|_| v);
        }
        let first = self.next()?;
        let more =
            |letters: fn(&u8) -> bool, rest: &[u8]| rest.iter().take_while(|c| letters(c)).count();
        if first.is_ascii_lowercase() {
            let n = more(
                |c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_',
                self.rest,
            );
            self.rest = &self.rest[n..];
            return Some(0.0);
        }
        let n = more(
            |c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'.',
            self.rest,
        );
        let (number, rest) = self.rest.split_at(n);
        self.rest = rest;
        if n == 1 && first.is_ascii_uppercase() {
            return Some(f64::from(first - b'A' + 10));
        }
        // (a capital letter among other digits is a 9)
        let digits = number
            .iter()
            .map(|&c| if c.is_ascii_uppercase() { b'9' } else { c });
        let digits: Vec<u8> = digits.collect();
        std::str::from_utf8(&digits).ok()?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::{by_matrix, by_name};

    #[test]
    fn names_as_arithmetic() {
        let syntax = "(standard_in) 1: syntax error\n";
        for (name, warns) in [
            ("a", false),
            ("sub-01", true),
            ("bert2", false),
            ("sub-pixar008", false),
            ("x-Y", true),
            ("5", false),
            ("-5", true),
            ("s_1", false),
            ("sub-CTS203", true),
            ("a+b", false),
            ("F", false),
            ("a-F", true),
            ("sub-a01", false),
        ] {
            assert_eq!(by_name(name.as_bytes()), Ok(warns), "{name}");
        }
        for name in ["Bert", "a.b", "Abc-"] {
            assert_eq!(by_name(name.as_bytes()), Err(syntax.to_owned()), "{name}");
        }
        let illegal = "(standard_in) 1: illegal character: _\n(standard_in) 1: syntax error\n";
        assert_eq!(by_name(b"sub-01_ses-test"), Err(illegal.to_owned()));
    }

    #[test]
    fn registrations() {
        let register = |first: &str| format!("s\n1\n1\n0.15\n{first} 0 0 0\n").into_bytes();
        assert!(by_matrix(&register("-9.99e-01"), false) && !by_matrix(&register("0.99"), false));
        assert!(by_matrix(&register("0.99"), true) && !by_matrix(&register("-1"), true));
    }
}
