//! Numbers as text and back, exact for every size a chart meets. The standard float formatter
//! and parser do the same for any float at all, with tables and big integers that take a tenth of
//! the WebAssembly module.

/// Powers of ten the integer price path scales by.
const POW10: [f64; 10] = [1.0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9];
/// Largest scaled price the integer path takes; an f64 below it is exact to about 1e-4.
const FAST_LIMIT: f64 = 1.0e12;
/// How near a half the scaled fraction may come before exact arithmetic decides the rounding.
const TIE_GUARD: f64 = 1.0e-3;
/// Most decimals worked out exactly: a float's 53 bits times ten to this power fit 128 bits, and
/// so does a quotient by it with enough bits left to round.
const MOST_DECIMALS: u32 = 21;
/// Significant digits kept when reading, which is past what a float tells apart.
const MOST_DIGITS: u32 = 19;

/// A number with a fixed number of decimals, half to even as the standard formatter rounds.
pub fn price(value: f64, decimals: usize) -> String {
    let mut out = String::with_capacity(16);
    push_price(&mut out, value, decimals);
    out
}

/// Appends a number with a fixed number of decimals; `-` for one that is not finite. One that rounds
/// to zero carries no minus.
pub fn push_price(out: &mut String, value: f64, decimals: usize) {
    if !value.is_finite() {
        out.push('-');
        return;
    }
    let scaled = value.abs() * POW10.get(decimals).copied().unwrap_or(f64::INFINITY);
    // Rounding a scaled f64 matches the exact decimal rounding unless the product sits next to a
    // half, where its own error could tip it
    let near_half = (scaled.fract() - 0.5).abs() < TIE_GUARD;
    let n = if scaled < FAST_LIMIT && !near_half {
        Some(scaled.round() as u128)
    } else {
        scaled_exactly(value.abs(), decimals)
    };
    let Some(n) = n else {
        out.push('-');
        return;
    };
    if n != 0 && value.is_sign_negative() {
        out.push('-');
    }
    push_scaled(out, n, decimals);
}

/// The fewest decimals that read back as the same number, as JSON and labels of plain numbers
/// want them; `None` when it is not finite or has more than 38 whole digits.
pub fn shortest(value: f64) -> Option<String> {
    let magnitude = value.is_finite().then_some(value.abs())?;
    (0..=MOST_DECIMALS as usize).find_map(|decimals| {
        let mut out = String::with_capacity(24);
        if value.is_sign_negative() {
            out.push('-');
        }
        push_scaled(&mut out, scaled_exactly(magnitude, decimals)?, decimals);
        let last = decimals == MOST_DECIMALS as usize;
        (last || parse(&out) == Some(value)).then_some(out)
    })
}

/// Reads a decimal number with an optional sign, fraction and exponent, to the nearest float.
pub fn parse(text: &str) -> Option<f64> {
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mut digits, mut kept, mut seen) = (0_u64, 0, false);
    let (mut exponent, mut fraction) = (0_i32, false);
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        match b {
            b'0'..=b'9' => {
                seen = true;
                if kept < MOST_DIGITS {
                    digits = digits * 10 + u64::from(b - b'0');
                    kept += u32::from(digits > 0);
                    exponent -= i32::from(fraction);
                } else {
                    exponent += i32::from(!fraction);
                }
            }
            b'.' if !fraction => fraction = true,
            b'e' | b'E' => {
                let rest = text.get(text.len() - bytes.len()..)?;
                exponent = exponent.saturating_add(rest.parse().ok()?);
                break;
            }
            _ => return None,
        }
    }
    let magnitude = seen.then(|| scale(digits, exponent))?;
    Some(if negative { -magnitude } else { magnitude })
}

/// `value` held between `least` and `most`. The standard `clamp` checks its bounds and prints
/// them when they are wrong, which brings the whole float formatter into the module.
pub fn within(value: f64, least: f64, most: f64) -> f64 {
    if value < least {
        least
    } else if value > most {
        most
    } else {
        value
    }
}

/// The change from one price to another in percent of the first one's size, so a rise is above
/// zero from a price below it too; `None` from zero.
pub fn percent_change(from: f64, to: f64) -> Option<f64> {
    (from != 0.0).then(|| (to - from) / from.abs() * 100.0)
}

// `digits` times ten to `exponent`, rounded once down to `MOST_DECIMALS` places and for whole
// numbers of 128 bits; the few past either are rounded twice, an error far below any tick
fn scale(digits: u64, exponent: i32) -> f64 {
    if digits == 0 {
        return 0.0;
    }
    let places = exponent.unsigned_abs();
    if exponent >= 0 {
        let whole = 10_u128
            .checked_pow(places)
            .and_then(|p| p.checked_mul(u128::from(digits)));
        return whole.map_or_else(|| digits as f64 * 10_f64.powi(exponent), |w| w as f64);
    }
    let exact = places.min(MOST_DECIMALS);
    let shift = digits.leading_zeros() + 63;
    let (n, d) = (u128::from(digits) << shift, 10_u128.pow(exact));
    // A remainder marks the last bit, so a quotient that looks like a tie rounds the right way
    let quotient = (n / d) | u128::from(n % d != 0);
    let value = quotient as f64 * 2_f64.powi(-(shift as i32));
    if places == exact {
        value
    } else {
        value / 10_f64.powi((places - exact) as i32)
    }
}

// `value` times ten to `decimals` as a whole number, half to even; `None` past 128 bits
fn scaled_exactly(value: f64, decimals: usize) -> Option<u128> {
    let power = 10_u128.pow(u32::try_from(decimals).ok()?.min(MOST_DECIMALS));
    let bits = value.to_bits();
    let (field, fraction) = ((bits >> 52) as i32 & 0x7ff, bits & ((1 << 52) - 1));
    // Subnormals have no hidden bit and share the lowest exponent
    let mantissa = u128::from(fraction | (u64::from(field > 0) << 52));
    let exponent = field.max(1) - 1075;
    if exponent >= 0 {
        let whole = (exponent < 75).then(|| mantissa << exponent)?;
        return whole.checked_mul(power);
    }
    let product = mantissa * power;
    let shift = exponent.unsigned_abs();
    if shift >= 128 {
        return Some(0);
    }
    let (whole, rest, half) = (
        product >> shift,
        product & ((1 << shift) - 1),
        1_u128 << (shift - 1),
    );
    Some(whole + u128::from(rest > half || (rest == half && whole & 1 == 1)))
}

// A whole number of `decimals` places with its point put in
fn push_scaled(out: &mut String, n: u128, decimals: usize) {
    // Digits from the last to the first; 128 bits hold 39 and the point is one more
    let mut buf = [b'0'; 64];
    let mut len = 0;
    let exact = decimals.min(MOST_DECIMALS as usize);
    let mut wide = n;
    let mut push = |digit: u8| {
        if let Some(slot) = buf.get_mut(len) {
            *slot = digit;
            len += 1;
        }
    };
    let mut placed = 0;
    while wide > 0 || placed <= exact {
        // Nearly every number is short, and a 64-bit division is many times faster
        let digit = match u64::try_from(wide) {
            Ok(short) => {
                wide = u128::from(short / 10);
                (short % 10) as u8
            }
            Err(_) => {
                let digit = (wide % 10) as u8;
                wide /= 10;
                digit
            }
        };
        push(b'0' + digit);
        placed += 1;
        if placed == exact {
            push(b'.');
        }
    }
    for &d in buf.get(..len).unwrap_or_default().iter().rev() {
        out.push(char::from(d));
    }
    for _ in exact..decimals {
        out.push('0');
    }
}

#[cfg(test)]
#[path = "number_tests.rs"]
mod tests;
