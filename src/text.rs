//! Parameters read from text, safely: whatever a host (or Semla's own field, [`crate::typing`]) sends,
//! a text is a value or `None`, never a panic, a NaN or a guess.
//!
//! nih-plug hands a host's text straight to the parameter's conversion, on the host's thread, and a
//! panic there takes the host down. Its own conversions aren't made for any text (rev `de42101`):
//!
//! - `formatters::s2v_i32_note_formatter`, and `s2v_f32_hz_then_khz` which tries it first, cut the text
//!   at bytes 1 and 2 (`&string[..1]`, `&string[1..2]`) and panic where that isn't between two
//!   characters: "å", "å4", "aå". An octave over 178 956 968 ("C2147483647") overflows an `i32`.
//! - `s2v_f32_hz_then_khz` stops at a comma: "1,2 kHz" and "1,abc" are 1 Hz; "1.2k" is 1.2 Hz.
//! - A `FloatParam` without a conversion of its own reads "nan", and stays NaN through the clamping.
//! - A `BoolParam` without one reads any text it doesn't know as off.
//!
//! So every float, whole-number and switch parameter has a conversion from here (an `EnumParam`'s own
//! only compares names). To report to nih-plug: `vendor/README.md`.

use std::sync::Arc;

/// A parameter's conversion from text, as nih-plug takes it.
pub type Read<T> = Arc<dyn Fn(&str) -> Option<T> + Send + Sync>;

/// No value is written longer than this (bytes), nor a name (LP, Notch, C#3) than that.
const LONGEST: usize = 64;
const LONGEST_NAME: usize = 8;

/// `text` in the one way the conversions expect: a number with a dot and, after a space, a unit they
/// know, or a short ASCII name. `None` for anything else.
fn canonical(text: &str) -> Option<String> {
    let text = in_ascii(text)?;
    let text = text.trim();
    if let Some((number, unit)) = split_number(text) {
        let unit = match unit.to_ascii_lowercase().as_str() {
            "" => "",
            "hz" => " Hz",
            "k" | "khz" => " kHz",
            "%" => " %",
            "db" => " dB",
            "oct" => " oct",
            "ms" => " ms",
            "s" => " s",
            _ => return None,
        };
        return Some(number + unit);
    }
    // A name begins with a letter (so no broken number), and isn't one of Rust's for numbers.
    let name = text.to_ascii_lowercase();
    let is_name = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && !name.starts_with("inf")
        && !name.starts_with("nan");
    (is_name && text.len() <= LONGEST_NAME).then(|| text.to_owned())
}

/// `text` with a plain minus sign and plain spaces, unless it is too long or has anything but ASCII left.
fn in_ascii(text: &str) -> Option<String> {
    if text.len() > LONGEST {
        return None;
    }
    let text = text.replace('−', "-").replace(['\u{a0}', '\u{202f}'], " ");
    text.trim().is_ascii().then_some(text)
}

/// The number that `text` begins with, with a dot as its decimal sign, and what comes after it.
fn split_number(text: &str) -> Option<(String, &str)> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let end = digits
        .find(|c: char| !c.is_ascii_digit() && !matches!(c, '.' | ','))
        .unwrap_or(digits.len());
    let end = text.len() - digits.len() + end;
    let number = text[..end].replace(',', ".");
    // (Refuses two decimal signs, and a sign alone.)
    number.parse::<f64>().ok()?;
    Some((number, text[end..].trim()))
}

/// `read`, given only texts it can take.
pub fn guarded(read: impl Fn(&str) -> Option<f32> + Send + Sync + 'static) -> Read<f32> {
    // (Infinity is a number too long for an f32: the parameter clamps it to its range.)
    Arc::new(move |text| read(&canonical(text)?).filter(|value| !value.is_nan()))
}

/// A number, with `unit` (as the parameter shows it, " dB") or without.
pub fn number(unit: &'static str) -> Read<f32> {
    guarded(move |text| text.strip_suffix(unit).unwrap_or(text).parse().ok())
}

/// Cents, with their unit (cent, cents, ct or c) or without. (Not [`canonical`]'s unit: "25 c" is no
/// value for any other parameter.)
pub fn cents() -> Read<f32> {
    Arc::new(|text| {
        let text = in_ascii(text)?;
        let (number, unit) = split_number(text.trim())?;
        let is_cents = ["", "c", "ct", "cent", "cents"]
            .iter()
            .any(|known| unit.eq_ignore_ascii_case(known));
        is_cents.then(|| number.parse().ok()).flatten()
    })
}

/// A whole number: the nearest, if there are decimals.
pub fn whole_number() -> Read<i32> {
    Arc::new(|text| {
        let number: f64 = canonical(text)?.parse().ok()?;
        // (Far past any range here, and far from an i32's ends, which nih-plug subtracts from.)
        Some(number.round().clamp(-1e6, 1e6) as i32)
    })
}

/// A switch: On or Off, as it is shown.
pub fn switch() -> Read<bool> {
    Arc::new(|text| {
        let text = text.trim();
        let is = |words: [&str; 3]| words.iter().any(|word| text.eq_ignore_ascii_case(word));
        if is(["on", "true", "1"]) {
            Some(true)
        } else if is(["off", "false", "0"]) {
            Some(false)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests;
