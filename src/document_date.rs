//! Source document-date form values, kept separate from encrypted record IO.
use anyhow::{Result, bail, ensure};
use chrono::{Datelike, NaiveDate, TimeDelta};
use zeroize::{Zeroize, ZeroizeOnDrop};

pub const MONTHS: [&str; 13] = [
    "-- Select --",
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

#[derive(Clone, Default, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct DateParts {
    pub month: String,
    pub day: String,
    pub year: String,
}

fn parse_int(value: &str) -> Option<f64> {
    let text = value.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    let end = text
        .char_indices()
        .take_while(|(index, c)| c.is_ascii_digit() || (*index == 0 && matches!(c, '+' | '-')))
        .map(|(index, c)| index + c.len_utf8())
        .last()
        .unwrap_or_default();
    text[..end].parse().ok()
}

fn component(value: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    match parse_int(value) {
        None => "NaN".into(),
        Some(0.) => "0".into(),
        Some(n) if n.is_infinite() => if n.is_sign_positive() {
            "Infinity"
        } else {
            "-Infinity"
        }
        .into(),
        Some(n) if n.abs() >= 1e21 => {
            let formatted = format!("{n:e}");
            let (mantissa, exponent) = formatted.split_once('e').expect("Scientific format");
            format!(
                "{mantissa}e{}{exponent}",
                if exponent.starts_with('-') { "" } else { "+" }
            )
        }
        Some(n) => n.to_string(),
    }
}

fn calendar_year(year: i64) -> i64 {
    if (0..=99).contains(&year) {
        year + 1900
    } else {
        year
    }
}

impl DateParts {
    pub fn parse(value: &str) -> Self {
        let mut fields = value.split('-');
        let year = fields.next().unwrap_or_default().into();
        let month = component(fields.next().unwrap_or_default());
        let day = component(fields.next().unwrap_or_default());
        Self { month, day, year }
    }
    pub fn combined(&self) -> String {
        if self.month.is_empty() || self.day.is_empty() || self.year.is_empty() {
            String::new()
        } else {
            format!("{}-{:0>2}-{:0>2}", self.year, self.month, self.day)
        }
    }
    pub fn validate(&self, changed: bool) -> Result<()> {
        let fields = [self.month.trim(), self.day.trim(), self.year.trim()];
        if fields.iter().all(|s| s.is_empty()) {
            return Ok(());
        }
        ensure!(
            fields.iter().all(|s| !s.is_empty()),
            "Enter month, day and year."
        );
        // writeValue does not run source range validation until a date control changes.
        if !changed {
            return Ok(());
        }
        let year = parse_int(&self.year).filter(|n| n.is_finite());
        ensure!(
            self.year.encode_utf16().count() == 4 && year.is_some(),
            "Enter a valid four-digit year."
        );
        let year = calendar_year(year.expect("Validated year") as i64);
        let month = parse_int(&self.month).filter(|n| n.is_finite() && n.abs() <= 3_310_000.);
        ensure!(
            month.is_some(),
            "Enter a valid day for the selected month and year."
        );
        let month = month.expect("Validated month") as i64;
        let day = parse_int(&self.day).filter(|n| n.is_finite());
        let normalized_year = year.checked_add((month - 1).div_euclid(12));
        let days = normalized_year.and_then(|y| {
            if !(-271_821..=275_760).contains(&y) {
                return None;
            }
            Some(match (month - 1).rem_euclid(12) + 1 {
                4 | 6 | 9 | 11 => 30,
                2 => {
                    if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
                        29
                    } else {
                        28
                    }
                }
                _ => 31,
            })
        });
        ensure!(
            day.zip(days)
                .is_some_and(|(day, days)| day >= 1. && day <= f64::from(days)),
            "Enter a valid day for the selected month and year."
        );
        Ok(())
    }
}

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct DateDraft {
    original: String,
    initial: DateParts,
    pub parts: DateParts,
    edited: bool,
}
impl DateDraft {
    pub fn new(original: &str) -> Self {
        let initial = DateParts::parse(original);
        Self {
            original: original.into(),
            parts: initial.clone(),
            initial,
            edited: false,
        }
    }
    pub fn changed(&self) -> bool {
        self.edited || self.parts != self.initial
    }
    pub fn mark_edited(&mut self) {
        self.edited = true;
    }
    pub fn value(&self) -> String {
        if self.changed() {
            self.parts.combined()
        } else {
            self.original.clone()
        }
    }
    pub fn validate(&self) -> Result<()> {
        self.parts.validate(self.changed())
    }
}

pub fn numeric_edit(value: &str, max_length: usize) -> String {
    value
        .chars()
        .filter(char::is_ascii_digit)
        .take(max_length)
        .collect()
}

pub fn labels(key: &str) -> Option<[&'static str; 3]> {
    match key {
        "dateOfBirth" => Some(["Birth month", "Birth day", "Birth year"]),
        "issueDate" => Some(["Issue month", "Issue day", "Issue year"]),
        "expirationDate" => Some(["Expiration month", "Expiration day", "Expiration year"]),
        _ => None,
    }
}

/// Uses the English source DatePipe layout; raw record values are never rewritten.
pub fn display(value: &str, passport: bool) -> Result<String> {
    if value.is_empty() {
        return Ok(String::new());
    }
    let fields: Vec<_> = value.split('-').collect();
    let year = fields.first().copied().unwrap_or_default();
    let month = fields.get(1).copied().unwrap_or_default();
    let day = fields.get(2).copied().unwrap_or_default();
    if year.is_empty() || month.is_empty() || (day.is_empty() && !passport) {
        return Ok(if passport { year.into() } else { value.into() });
    }
    let number = |text: &str| -> Result<f64> {
        let text = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        let n = if text.is_empty() {
            0.
        } else if let Some(digits) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
            i64::from_str_radix(digits, 16)? as f64
        } else if let Some(digits) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
            i64::from_str_radix(digits, 8)? as f64
        } else if let Some(digits) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
            i64::from_str_radix(digits, 2)? as f64
        } else {
            text.parse::<f64>()?
        };
        ensure!(
            n.is_finite() && n.abs() < 10_000_000.,
            "Unsupported calendar value"
        );
        Ok(n)
    };
    let y = calendar_year(number(year)?.trunc() as i64);
    let m = (number(month)? - 1.).trunc() as i64;
    let normalized_year = y
        .checked_add(m.div_euclid(12))
        .ok_or_else(|| anyhow::anyhow!("Calendar year overflow"))?;
    let Some(base) = i32::try_from(normalized_year)
        .ok()
        .and_then(|y| NaiveDate::from_ymd_opt(y, (m.rem_euclid(12) + 1) as u32, 1))
    else {
        bail!("Unsupported calendar date");
    };
    let d = if day.is_empty() {
        1
    } else {
        number(day)?.trunc() as i64
    };
    let date = base
        .checked_add_signed(TimeDelta::days(d - 1))
        .ok_or_else(|| anyhow::anyhow!("Calendar date overflow"))?;
    let month = MONTHS[date.month() as usize];
    Ok(if day.is_empty() {
        format!("{month} {}", date.year())
    } else {
        format!("{month} {}, {}", date.day(), date.year())
    })
}
