//! Turns a recipient into the digits-only international form gateways expect.
//!
//! libphonenumber's rules do the work when they recognise the number, because the rules differ by
//! country in ways plain string handling gets wrong: Italy keeps its leading 0, the United States
//! has no trunk prefix, and numbers arrive with spaces, dashes and brackets in them.
//!
//! It is never a gate. Its metadata can lag behind newly issued ranges, so a number it doesn't
//! recognise is still formatted the simple way and sent, and the provider decides.

use phonenumber::Mode;
use phonenumber::country::Id;
use phonenumber::metadata::DATABASE;

/// Formats `number` as digits only, country code first, using the place's `calling_code`
/// (with or without `+`) for a number written without one.
///
/// ```
/// assert_eq!(swissecho::normalise("0803 123 4567", "234"), "2348031234567");
/// assert_eq!(swissecho::normalise("+44 7911 123456", "234"), "447911123456");
/// ```
#[must_use]
pub fn normalise(number: &str, calling_code: &str) -> String {
    let number = number.trim();
    let calling_code = calling_code.trim().trim_start_matches('+');
    if number.is_empty() {
        return String::new();
    }

    via_library(number, calling_code).unwrap_or_else(|| by_simple_rules(number, calling_code))
}

/// `None` when the library can't parse the number or doesn't consider it valid.
fn via_library(number: &str, calling_code: &str) -> Option<String> {
    let region = calling_code
        .parse::<u16>()
        .ok()
        .and_then(|code| DATABASE.region(&code))
        .and_then(|regions| regions.first()?.parse::<Id>().ok());
    let parsed = phonenumber::parse(region, number).ok()?;
    if !parsed.is_valid() {
        return None;
    }

    let e164 = parsed.format().mode(Mode::E164).to_string();
    Some(e164.trim_start_matches('+').to_owned())
}

/// The original string rules, kept as the fallback. A leading `+` means the caller already gave
/// a country code, so the number keeps it.
fn by_simple_rules(number: &str, calling_code: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    if number.starts_with('+') {
        return digits;
    }

    let digits = digits.strip_prefix('0').unwrap_or(&digits);
    if !calling_code.is_empty() && digits.starts_with(calling_code) {
        return digits.to_owned();
    }

    format!("{calling_code}{digits}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_numbers_take_the_places_code() {
        assert_eq!(normalise("08031234567", "234"), "2348031234567");
        assert_eq!(normalise("(0803) 123-4567", "+234"), "2348031234567");
        assert_eq!(normalise("0412 345 678", "61"), "61412345678");
    }

    #[test]
    fn numbers_with_a_code_keep_it() {
        assert_eq!(normalise("+447911123456", "234"), "447911123456");
        assert_eq!(normalise("2348031234567", "234"), "2348031234567");
    }

    #[test]
    fn countries_with_unusual_rules_format_correctly() {
        // Italy keeps its leading 0, which the simple rules would drop.
        assert_eq!(normalise("06 6982 1234", "39"), "390669821234");
        // The United States has no trunk prefix.
        assert_eq!(normalise("(212) 555-0123", "1"), "12125550123");
    }

    #[test]
    fn unknown_ranges_still_format_the_simple_way() {
        assert_eq!(normalise("0999", "234"), "234999");
        assert_eq!(normalise("  ", "234"), "");
    }
}
