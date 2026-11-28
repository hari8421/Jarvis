use std::fmt;

use chrono::{DateTime, Duration, Months, Utc};
use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecurrenceUnit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

impl RecurrenceUnit {
    fn from_word(word: &str) -> Option<Self> {
        match word {
            "second" | "seconds" | "sec" | "secs" | "s" => Some(Self::Second),
            "minute" | "minutes" | "min" | "mins" | "m" => Some(Self::Minute),
            "hour" | "hours" | "hr" | "hrs" | "h" => Some(Self::Hour),
            "day" | "days" | "d" => Some(Self::Day),
            "week" | "weeks" | "w" => Some(Self::Week),
            "month" | "months" | "mo" => Some(Self::Month),
            "year" | "years" | "yr" | "yrs" | "y" => Some(Self::Year),
            _ => None,
        }
    }

    fn fixed_seconds(self) -> Option<i64> {
        Some(match self {
            Self::Second => 1,
            Self::Minute => 60,
            Self::Hour => 60 * 60,
            Self::Day => 24 * 60 * 60,
            Self::Week => 7 * 24 * 60 * 60,
            Self::Month | Self::Year => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recurrence {
    pub every: u32,
    pub unit: RecurrenceUnit,
}

impl Recurrence {
    /// Parse a natural-language repeat phrase. Empty phrases mean "does not repeat".
    pub fn parse(value: &str) -> Result<Option<Self>, String> {
        let mut text = value.trim().to_lowercase();
        // Be forgiving about casual typing: "every 15mins.", "Repeat every 5m", etc.
        text = text
            .trim_end_matches(|c: char| matches!(c, '.' | '!' | ',' | ';'))
            .trim()
            .to_string();
        text = text.replace("everyday", "every day");
        if let Some(rest) = text.strip_prefix("repeats ").or_else(|| text.strip_prefix("repeat ")) {
            text = rest.trim().to_string();
        }
        let whitespace = Regex::new(r"\s+").expect("valid whitespace regex");
        let text = whitespace.replace_all(&text, " ").to_string();
        if text.is_empty()
            || matches!(
                text.as_str(),
                "none" | "no" | "off" | "never" | "once" | "one time" | "one-off" | "one off"
            )
        {
            return Ok(None);
        }

        let alias = match text.as_str() {
            "minutely" => Some((1, RecurrenceUnit::Minute)),
            "hourly" => Some((1, RecurrenceUnit::Hour)),
            "daily" | "every day" | "each day" => Some((1, RecurrenceUnit::Day)),
            "weekly" => Some((1, RecurrenceUnit::Week)),
            "biweekly" | "bi-weekly" | "fortnightly" => Some((2, RecurrenceUnit::Week)),
            "monthly" => Some((1, RecurrenceUnit::Month)),
            "bimonthly" | "bi-monthly" => Some((2, RecurrenceUnit::Month)),
            "quarterly" => Some((3, RecurrenceUnit::Month)),
            "semiannually" | "semi-annually" => Some((6, RecurrenceUnit::Month)),
            "yearly" | "annually" | "every year" => Some((1, RecurrenceUnit::Year)),
            _ => None,
        };
        if let Some((every, unit)) = alias {
            return Ok(Some(Self { every, unit }));
        }

        if text == "every half hour" || text == "half hourly" {
            return Ok(Some(Self { every: 30, unit: RecurrenceUnit::Minute }));
        }
        if text == "every quarter hour" {
            return Ok(Some(Self { every: 15, unit: RecurrenceUnit::Minute }));
        }

        let count_pattern = r"(\d+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|other|a|an)";
        let unit_pattern = r"(seconds?|secs?|s|minutes?|mins?|m|hours?|hrs?|h|days?|d|weeks?|w|months?|mo|years?|yrs?|y)";
        let numbered = Regex::new(&format!(
            r"\b(?:every|each)\s*{count_pattern}\s*{unit_pattern}\b"
        ))
        .expect("valid recurrence regex");
        if let Some(captures) = numbered.captures(&text) {
            let every = parse_count(&captures[1])?;
            let unit = RecurrenceUnit::from_word(&captures[2])
                .ok_or_else(|| unsupported(&text))?;
            return Ok(Some(Self { every, unit }));
        }

        // Also accept a bare interval in the repeat field, e.g. "15mins" or "5m".
        let bare = Regex::new(&format!(r"^{count_pattern}\s*{unit_pattern}$"))
            .expect("valid recurrence regex");
        if let Some(captures) = bare.captures(&text) {
            let every = parse_count(&captures[1])?;
            let unit = RecurrenceUnit::from_word(&captures[2])
                .ok_or_else(|| unsupported(&text))?;
            return Ok(Some(Self { every, unit }));
        }

        let simple = Regex::new(&format!(r"\b(?:every|each)\s+{unit_pattern}\b"))
            .expect("valid recurrence regex");
        if let Some(captures) = simple.captures(&text) {
            let unit = RecurrenceUnit::from_word(&captures[1])
                .ok_or_else(|| unsupported(&text))?;
            return Ok(Some(Self { every: 1, unit }));
        }

        Err(unsupported(&text))
    }

    /// Validate a phrase and return its normalized form for storage and display.
    pub fn normalize(value: Option<&str>) -> Result<Option<String>, String> {
        match value {
            None => Ok(None),
            Some(raw) => Ok(Self::parse(raw)?.map(|rule| rule.to_string())),
        }
    }

    /// Parse one-off relative timing such as "in 5 minutes", "after 10m", or
    /// "1 hour 30 minutes from now". Returns `None` for recurring phrases or
    /// text that is not a relative delay.
    pub fn parse_delay_seconds(value: &str) -> Result<Option<i64>, String> {
        let text = value.trim().to_lowercase();
        let prefixed = text
            .strip_prefix("in ")
            .or_else(|| text.strip_prefix("after "));
        let base = prefixed.unwrap_or(&text);
        let body = base.strip_suffix(" from now").unwrap_or(base);
        if prefixed.is_none() && body == text {
            return Ok(None);
        }
        let body = body.trim();
        if body.is_empty() {
            return Ok(None);
        }
        if matches!(body, "half an hour" | "half hour") {
            return Ok(Some(1800));
        }

        let count_pattern = r"(\d+|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|other|a|an)";
        let unit_pattern = r"(hours?|hrs?|h|minutes?|mins?|m|seconds?|secs?|s)";
        let delay = Regex::new(&format!(r"{count_pattern}\s*{unit_pattern}\b"))
            .expect("valid delay regex");
        let mut total = 0_i64;
        let mut matched = false;
        for captures in delay.captures_iter(body) {
            matched = true;
            let amount = i64::from(parse_count(&captures[1])?);
            let seconds = match &captures[2] {
                value if value.starts_with('h') => 3600,
                value if value.starts_with('m') => 60,
                _ => 1,
            };
            total += amount * seconds;
        }
        if !matched {
            return Ok(None);
        }
        if total <= 0 {
            return Err("Delay must be at least one second.".to_string());
        }
        Ok(Some(total))
    }

    /// Next occurrence strictly after `from`, using calendar arithmetic for months/years.
    pub fn next_after(&self, from: i64) -> i64 {
        let base = DateTime::<Utc>::from_timestamp(from, 0).unwrap_or_else(Utc::now);
        match self.unit {
            RecurrenceUnit::Second => (base + Duration::seconds(i64::from(self.every))).timestamp(),
            RecurrenceUnit::Minute => (base + Duration::minutes(i64::from(self.every))).timestamp(),
            RecurrenceUnit::Hour => (base + Duration::hours(i64::from(self.every))).timestamp(),
            RecurrenceUnit::Day => (base + Duration::days(i64::from(self.every))).timestamp(),
            RecurrenceUnit::Week => (base + Duration::weeks(i64::from(self.every))).timestamp(),
            RecurrenceUnit::Month => base
                .checked_add_months(Months::new(self.every))
                .map(|next| next.timestamp())
                .unwrap_or_else(|| {
                    (base + Duration::days(30 * i64::from(self.every))).timestamp()
                }),
            RecurrenceUnit::Year => base
                .checked_add_months(Months::new(12 * self.every))
                .map(|next| next.timestamp())
                .unwrap_or_else(|| {
                    (base + Duration::days(365 * i64::from(self.every))).timestamp()
                }),
        }
    }

    /// Advance a stored due time to the first occurrence after `now` without looping
    /// over every missed interval when the app was closed for a long time.
    pub fn advance_past(&self, from: i64, now: i64) -> i64 {
        if from > now {
            return from;
        }
        if let Some(step) = self.unit.fixed_seconds().map(|step| step * i64::from(self.every)) {
            if step > 0 {
                let missed = now - from;
                return from + step * (missed / step + 1);
            }
        }
        let mut due = from;
        let mut guard = 0;
        while due <= now && guard < 10_000 {
            due = self.next_after(due);
            guard += 1;
        }
        if due <= now {
            self.next_after(now)
        } else {
            due
        }
    }
}

impl fmt::Display for Recurrence {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = match self.unit {
            RecurrenceUnit::Second => if self.every == 1 { "second" } else { "seconds" },
            RecurrenceUnit::Minute => if self.every == 1 { "minute" } else { "minutes" },
            RecurrenceUnit::Hour => if self.every == 1 { "hour" } else { "hours" },
            RecurrenceUnit::Day => if self.every == 1 { "day" } else { "days" },
            RecurrenceUnit::Week => if self.every == 1 { "week" } else { "weeks" },
            RecurrenceUnit::Month => if self.every == 1 { "month" } else { "months" },
            RecurrenceUnit::Year => if self.every == 1 { "year" } else { "years" },
        };
        if self.every == 1 {
            write!(formatter, "every {unit}")
        } else {
            write!(formatter, "every {} {unit}", self.every)
        }
    }
}

fn parse_count(word: &str) -> Result<u32, String> {
    let parsed = match word {
        "a" | "an" | "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        "eleven" => 11,
        "twelve" => 12,
        "other" => 2,
        digits => digits.parse::<u32>().map_err(|_| {
            format!("\"{digits}\" is not an interval I understand. Use a number from 1 to 1000, like \"every 15 minutes\".")
        })?,
    };
    if parsed == 0 {
        return Err("The repeat interval must be at least 1. Try \"every minute\".".to_string());
    }
    if parsed > 1000 {
        return Err("The repeat interval must be 1000 or less. Try \"every 500 days\".".to_string());
    }
    Ok(parsed)
}

fn unsupported(value: &str) -> String {
    format!(
        "I couldn't understand the repeat schedule \"{value}\". Try \"every 15 minutes\", \"every 15mins\", \"every 5m\", \"hourly\", \"daily\", \"weekly\", \"monthly\", or \"yearly\"."
    )
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn ts(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
        Utc.with_ymd_and_hms(year, month, day, hour, minute, 0)
            .unwrap()
            .timestamp()
    }

    #[test]
    fn parses_natural_repeat_phrases() {
        let cases = [
            ("every one hour", 1, RecurrenceUnit::Hour),
            ("every 15 mins", 15, RecurrenceUnit::Minute),
            ("every 15mins", 15, RecurrenceUnit::Minute),
            ("Every 15MINS.", 15, RecurrenceUnit::Minute),
            ("every15mins", 15, RecurrenceUnit::Minute),
            ("every 5m", 5, RecurrenceUnit::Minute),
            ("every 2hrs", 2, RecurrenceUnit::Hour),
            ("every 30s", 30, RecurrenceUnit::Second),
            ("every 3mo", 3, RecurrenceUnit::Month),
            ("15mins", 15, RecurrenceUnit::Minute),
            ("5m", 5, RecurrenceUnit::Minute),
            ("repeat every 10 minutes", 10, RecurrenceUnit::Minute),
            ("everyday", 1, RecurrenceUnit::Day),
            ("hourly", 1, RecurrenceUnit::Hour),
            ("daily", 1, RecurrenceUnit::Day),
            ("weekly", 1, RecurrenceUnit::Week),
            ("monthly", 1, RecurrenceUnit::Month),
            ("yearly", 1, RecurrenceUnit::Year),
            ("annually", 1, RecurrenceUnit::Year),
            ("quarterly", 3, RecurrenceUnit::Month),
            ("every other day", 2, RecurrenceUnit::Day),
            ("every 2 weeks", 2, RecurrenceUnit::Week),
            ("every half hour", 30, RecurrenceUnit::Minute),
        ];
        for (phrase, every, unit) in cases {
            let rule = Recurrence::parse(phrase)
                .unwrap_or_else(|error| panic!("{phrase}: {error}"))
                .expect(phrase);
            assert_eq!(rule.every, every, "{phrase}");
            assert_eq!(rule.unit, unit, "{phrase}");
        }
        assert!(Recurrence::parse("").unwrap().is_none());
        assert!(Recurrence::parse("once").unwrap().is_none());
        let error = Recurrence::parse("whenever").expect_err("invalid phrase");
        assert!(error.contains("whenever"));
        assert!(error.contains("every 15mins"));
        assert!(error.contains("hourly"));
    }

    #[test]
    fn parses_relative_delays() {
        let cases = [
            ("in 5 minutes", 300),
            ("in 10m", 600),
            ("after 2 hours", 7200),
            ("1 hour 30 minutes from now", 5400),
            ("in half an hour", 1800),
            ("in a minute", 60),
            ("in 90s", 90),
        ];
        for (phrase, seconds) in cases {
            assert_eq!(
                Recurrence::parse_delay_seconds(phrase).unwrap(),
                Some(seconds),
                "{phrase}"
            );
        }
        assert_eq!(Recurrence::parse_delay_seconds("every 5 minutes").unwrap(), None);
        assert_eq!(Recurrence::parse_delay_seconds("tomorrow").unwrap(), None);
    }

    #[test]
    fn normalizes_to_parseable_text() {
        let normalized = Recurrence::normalize(Some("  Every 2 Months "))
            .unwrap()
            .expect("recurrence");
        assert_eq!(normalized, "every 2 months");
        assert_eq!(Recurrence::parse(&normalized).unwrap().unwrap().every, 2);
        assert_eq!(
            Recurrence::normalize(Some("every 15mins")).unwrap(),
            Some("every 15 minutes".to_string())
        );
    }

    #[test]
    fn advances_by_fixed_and_calendar_intervals() {
        let hourly = Recurrence::parse("hourly").unwrap().unwrap();
        assert_eq!(
            hourly.next_after(ts(2024, 1, 1, 10, 0)),
            ts(2024, 1, 1, 11, 0)
        );
        assert_eq!(
            hourly.advance_past(ts(2024, 1, 1, 10, 0), ts(2024, 1, 3, 10, 30)),
            ts(2024, 1, 3, 11, 0)
        );

        let monthly = Recurrence::parse("monthly").unwrap().unwrap();
        assert_eq!(
            monthly.next_after(ts(2024, 1, 31, 9, 0)),
            ts(2024, 2, 29, 9, 0)
        );
        let yearly = Recurrence::parse("yearly").unwrap().unwrap();
        assert_eq!(
            yearly.next_after(ts(2024, 3, 1, 8, 0)),
            ts(2025, 3, 1, 8, 0)
        );
    }
}
