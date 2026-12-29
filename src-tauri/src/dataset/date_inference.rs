//! Decides from every value of a text column whether it holds dates and in
//! which order (RV18). A column only counts as dates when all its values parse
//! with the same order, so typing it never loses a value; when both day/month
//! and month/day fit every value, the order is ambiguous and the person picks.

use chrono::{Datelike, NaiveDate, NaiveDateTime, NaiveTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DateOrder {
    /// Year first: 2024-02-01, 2024/02/01, ISO 8601.
    Iso,
    /// Day first: 01/02/2024, 1-2-2024.
    Dmy,
    /// Month first: 02/01/2024, 12/1/2010 8:26.
    Mdy,
}

impl DateOrder {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Iso => "iso",
            Self::Dmy => "dmy",
            Self::Mdy => "mdy",
        }
    }

    pub(super) fn from_label(label: &str) -> Option<Self> {
        match label {
            "iso" => Some(Self::Iso),
            "dmy" => Some(Self::Dmy),
            "mdy" => Some(Self::Mdy),
            _ => None,
        }
    }
}

const ORDERS: [DateOrder; 3] = [DateOrder::Iso, DateOrder::Dmy, DateOrder::Mdy];

fn parse_time(text: &str) -> Option<NaiveTime> {
    let text = text.trim_end_matches('Z');
    NaiveTime::parse_from_str(text, "%H:%M:%S%.f")
        .or_else(|_| NaiveTime::parse_from_str(text, "%H:%M"))
        .ok()
}

/// The year of four digits, or of two following Excel's rule.
fn full_year(text: &str, two_digit_years: bool) -> Option<i32> {
    let year = text.parse::<i32>().ok()?;
    match text.len() {
        4 => Some(year),
        2 if two_digit_years && year < 30 => Some(2000 + year),
        2 if two_digit_years => Some(1900 + year),
        _ => None,
    }
}

/// Separators a date may use between its three parts.
pub(super) const DATE_SEPARATORS: &[char] = &['/', '-', '.'];

/// Parses a date without time in one order, the only date parser behind
/// Preparar, the import conventions and the recipes (FUN-02). The year has
/// four digits; with `two_digit_years`, day- or month-first dates also accept
/// two, following Excel's rule (00-29 is 20xx, 30-99 is 19xx). Years of one
/// or three digits are never a date, so `01/02/25` cannot become year 0025.
pub(super) fn parse_calendar_date(
    date_text: &str,
    order: DateOrder,
    separators: &[char],
    two_digit_years: bool,
) -> Option<NaiveDate> {
    let separator = date_text
        .chars()
        .find(|character| DATE_SEPARATORS.contains(character))?;
    if !separators.contains(&separator) {
        return None;
    }
    let parts = date_text.split(separator).collect::<Vec<_>>();
    if parts.len() != 3
        || parts
            .iter()
            .any(|part| part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    let (day_text, month_text, year_text) = match order {
        DateOrder::Iso => (parts[2], parts[1], parts[0]),
        DateOrder::Dmy => (parts[0], parts[1], parts[2]),
        DateOrder::Mdy => (parts[1], parts[0], parts[2]),
    };
    if day_text.len() > 2 || month_text.len() > 2 {
        return None;
    }
    let year = full_year(year_text, two_digit_years && order != DateOrder::Iso)?;
    NaiveDate::from_ymd_opt(year, month_text.parse().ok()?, day_text.parse().ok()?)
}

/// Longest date worth reading: «24 de septiembre de 2025 10:30:00.000».
const MAX_NAMED_DATE_BYTES: usize = 40;

/// The month a Spanish or English name or its usual abbreviation says.
fn named_month(text: &str) -> Option<u32> {
    let text = text.to_lowercase();
    Some(match text.as_str() {
        "ene" | "enero" | "jan" | "january" => 1,
        "feb" | "febrero" | "february" => 2,
        "mar" | "marzo" | "march" => 3,
        "abr" | "abril" | "apr" | "april" => 4,
        "may" | "mayo" => 5,
        "jun" | "junio" | "june" => 6,
        "jul" | "julio" | "july" => 7,
        "ago" | "agosto" | "aug" | "august" => 8,
        "sep" | "sept" | "set" | "septiembre" | "setiembre" | "september" => 9,
        "oct" | "octubre" | "october" => 10,
        "nov" | "noviembre" | "november" => 11,
        "dic" | "diciembre" | "dec" | "december" => 12,
        _ => return None,
    })
}

/// «9 jul 2025», «09-jul-25» and «9 de julio de 2025» day first; «Jul 9, 2025»
/// month first. The name leaves no doubt about the order.
fn parse_named_month_date(value: &str, order: DateOrder) -> Option<NaiveDateTime> {
    if order == DateOrder::Iso
        || value.len() > MAX_NAMED_DATE_BYTES
        || !value.bytes().any(|byte| byte.is_ascii_digit())
        || !value.bytes().any(|byte| byte.is_ascii_alphabetic())
    {
        return None;
    }
    let (date_text, time) = match value.rsplit_once(' ') {
        Some((date, time)) if time.contains(':') => (date, parse_time(time)?),
        _ => (value, NaiveTime::MIN),
    };
    let mut parts = date_text
        .split([' ', '-', '/', '.', ','])
        .filter(|part| !part.is_empty() && !matches!(*part, "de" | "del"));
    let (first, second, year_text) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    let (day_text, month_text) = match order {
        DateOrder::Dmy => (first, second),
        DateOrder::Mdy => (second, first),
        DateOrder::Iso => return None,
    };
    let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if day_text.len() > 2 || !is_number(day_text) || !is_number(year_text) {
        return None;
    }
    let year = full_year(year_text, true)?;
    if !super::PLAUSIBLE_DATE_YEARS.contains(&year) {
        return None;
    }
    let date = NaiveDate::from_ymd_opt(year, named_month(month_text)?, day_text.parse().ok()?)?;
    Some(date.and_time(time))
}

/// Parses one value with one order; `None` when it is not a date in it.
pub(super) fn parse_ordered_date(value: &str, order: DateOrder) -> Option<NaiveDateTime> {
    let value = value.trim();
    parse_numeric_date(value, order).or_else(|| parse_named_month_date(value, order))
}

fn parse_numeric_date(value: &str, order: DateOrder) -> Option<NaiveDateTime> {
    let (date_text, time_text) = match value.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time.trim())),
        None => (value, None),
    };
    // Two-digit years follow Excel's rule: it is how Excel wrote them, and
    // the proposal shows the result first.
    let date = parse_calendar_date(date_text, order, DATE_SEPARATORS, true)?;
    if !super::PLAUSIBLE_DATE_YEARS.contains(&date.year()) {
        return None;
    }
    let time = match time_text {
        Some(text) => parse_time(text)?,
        None => NaiveTime::MIN,
    };
    Some(date.and_time(time))
}

/// What a whole column says about its dates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DateInference {
    Single {
        order: DateOrder,
        has_time: bool,
    },
    /// Day/month and month/day both fit every value.
    Ambiguous {
        has_time: bool,
    },
}

impl DateInference {
    pub(super) fn order_label(self) -> &'static str {
        match self {
            Self::Single { order, .. } => order.label(),
            Self::Ambiguous { .. } => "ambiguous",
        }
    }

    pub(super) fn has_time(self) -> bool {
        match self {
            Self::Single { has_time, .. } | Self::Ambiguous { has_time } => has_time,
        }
    }
}

/// Accumulates values one at a time, so the profile can feed it from the loop
/// it already runs; it stops trying once no order fits.
#[derive(Debug)]
pub(super) struct DateTally {
    fits: [bool; 3],
    has_time: bool,
    values: usize,
    /// REN-01: the last text observed. The same text again changes nothing
    /// but the count, so it is not parsed again (sorted timestamps repeat).
    last: Option<String>,
}

impl Default for DateTally {
    fn default() -> Self {
        Self {
            fits: [true; 3],
            has_time: false,
            values: 0,
            last: None,
        }
    }
}

impl DateTally {
    /// REN-01: the tally of two consecutive parts of a column.
    pub(super) fn merge(&mut self, later: &DateTally) {
        for (fits, later_fits) in self.fits.iter_mut().zip(later.fits) {
            *fits = *fits && later_fits;
        }
        self.has_time |= later.has_time;
        self.values += later.values;
    }

    pub(super) fn observe(&mut self, value: &str) {
        if !self.fits.contains(&true) {
            return;
        }
        let value = value.trim();
        self.values += 1;
        match &mut self.last {
            Some(last) if last == value => return,
            Some(last) => {
                last.clear();
                last.push_str(value);
            }
            None => self.last = Some(value.to_owned()),
        }
        for (fits, order) in self.fits.iter_mut().zip(ORDERS) {
            if *fits && parse_ordered_date(value, order).is_none() {
                *fits = false;
            }
        }
        if value.contains(':') {
            self.has_time = true;
        }
    }

    pub(super) fn finish(&self) -> Option<DateInference> {
        if self.values == 0 {
            return None;
        }
        let has_time = self.has_time;
        match self.fits {
            [true, _, _] => Some(DateInference::Single {
                order: DateOrder::Iso,
                has_time,
            }),
            [false, true, true] => Some(DateInference::Ambiguous { has_time }),
            [false, true, false] => Some(DateInference::Single {
                order: DateOrder::Dmy,
                has_time,
            }),
            [false, false, true] => Some(DateInference::Single {
                order: DateOrder::Mdy,
                has_time,
            }),
            [false, false, false] => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn infer(values: &[&str]) -> Option<DateInference> {
        let mut tally = DateTally::default();
        for value in values {
            tally.observe(value);
        }
        tally.finish()
    }

    #[test]
    fn dates_with_the_month_in_letters_have_one_order() {
        let day_first = [
            "9 jul 2025",
            "28-ENE-25",
            "1 de septiembre de 2025",
            "3/Dic./2025 10:30",
        ];
        assert_eq!(
            infer(&day_first),
            Some(DateInference::Single {
                order: DateOrder::Dmy,
                has_time: true
            })
        );
        let read = |value, order| parse_ordered_date(value, order).map(|date| date.to_string());
        assert_eq!(
            day_first.map(|value| read(value, DateOrder::Dmy).unwrap()),
            [
                "2025-07-09 00:00:00",
                "2025-01-28 00:00:00",
                "2025-09-01 00:00:00",
                "2025-12-03 10:30:00"
            ]
        );
        assert_eq!(
            read("Jul 9, 2025", DateOrder::Mdy).as_deref(),
            Some("2025-07-09 00:00:00")
        );
        // A «T» or a «Z» beside the time is no month.
        assert_eq!(
            read("13/02/2024T10:30:00", DateOrder::Dmy).as_deref(),
            Some("2024-02-13 10:30:00")
        );
        assert_eq!(
            read("12/13/2010 8:26Z", DateOrder::Mdy).as_deref(),
            Some("2010-12-13 08:26:00")
        );
        // The name also settles the numeric dates beside it.
        assert_eq!(
            infer(&["05/06/2025", "9 jul 2025"]),
            Some(DateInference::Single {
                order: DateOrder::Dmy,
                has_time: false
            })
        );
        for value in [
            "31 feb 2025",
            "9 foo 2025",
            "jul 2025",
            "sala 3 mar 2025",
            "9 jul 0025",
        ] {
            assert_eq!(infer(&[value]), None, "{value}");
        }
    }

    #[test]
    fn a_repeated_text_counts_again_without_changing_the_order() {
        // REN-01: the same text in a row is not parsed again; the result and
        // the count are those of reading every value.
        let mut tally = DateTally::default();
        for value in [
            "01/02/2024",
            "01/02/2024",
            " 01/02/2024 ",
            "13/02/2024 10:00",
            "13/02/2024 10:00",
        ] {
            tally.observe(value);
        }
        assert_eq!(tally.values, 5);
        assert_eq!(
            tally.finish(),
            Some(DateInference::Single {
                order: DateOrder::Dmy,
                has_time: true
            })
        );
    }

    #[test]
    fn a_day_above_twelve_decides_the_order_for_the_whole_column() {
        // OnlineRetail: month first, with time.
        assert_eq!(
            infer(&["12/1/2010 8:26", "12/13/2010 9:01", "1/2/2011 10:00"]),
            Some(DateInference::Single {
                order: DateOrder::Mdy,
                has_time: true
            })
        );
        assert_eq!(
            infer(&["01/02/2024", "25/12/2024", "3-4-2024"]),
            Some(DateInference::Single {
                order: DateOrder::Dmy,
                has_time: false
            })
        );
        assert_eq!(
            infer(&["2024-02-01", "2024-12-25T10:30:00"]),
            Some(DateInference::Single {
                order: DateOrder::Iso,
                has_time: true
            })
        );
    }

    #[test]
    fn only_ambiguous_values_leave_the_order_to_the_person() {
        assert_eq!(
            infer(&["01/02/2024", "03/04/2024"]),
            Some(DateInference::Ambiguous { has_time: false })
        );
    }

    #[test]
    fn one_value_that_is_not_a_date_keeps_the_column_as_text() {
        assert_eq!(infer(&["01/02/2024", "pendiente"]), None);
        assert_eq!(infer(&["2024"]), None, "a year alone is not a date");
        assert_eq!(infer(&["12345"]), None);
        assert_eq!(infer(&["31/02/2024"]), None, "no February 31st");
        assert_eq!(infer(&[]), None);
    }

    #[test]
    fn edge_cases_cargo_mutants_left_untested() {
        // QA-55: one assertion per mutant that survived the suite.
        // `from_label` must read back every label it writes, `iso` included.
        for order in ORDERS {
            assert_eq!(DateOrder::from_label(order.label()), Some(order));
        }
        // Each part must be digits: `+1` parses as a number on its own.
        assert_eq!(
            parse_calendar_date("+1/02/2024", DateOrder::Dmy, DATE_SEPARATORS, true),
            None
        );
        // A day or a month of three digits is not a date, even with a valid other part.
        assert_eq!(
            parse_calendar_date("001/02/2024", DateOrder::Dmy, DATE_SEPARATORS, true),
            None
        );
        assert_eq!(
            parse_calendar_date("01/002/2024", DateOrder::Dmy, DATE_SEPARATORS, true),
            None
        );
        // Excel's pivot: 29 is 2029 and 30 is already 1930.
        assert_eq!(
            parse_calendar_date("01/02/29", DateOrder::Dmy, DATE_SEPARATORS, true)
                .map(|date| date.year()),
            Some(2029)
        );
        assert_eq!(
            parse_calendar_date("01/02/30", DateOrder::Dmy, DATE_SEPARATORS, true)
                .map(|date| date.year()),
            Some(1930)
        );
    }

    #[test]
    fn two_digit_years_follow_the_excel_rule() {
        // OnlineRetail, exported by Excel in English: m/d/yy h:mm.
        assert_eq!(
            infer(&["12/1/10 8:26", "12/13/10 9:01"]),
            Some(DateInference::Single {
                order: DateOrder::Mdy,
                has_time: true
            })
        );
        let parsed = parse_ordered_date("12/1/10 8:26", DateOrder::Mdy).unwrap();
        assert_eq!(parsed.to_string(), "2010-12-01 08:26:00");
        let parsed = parse_ordered_date("1/2/45", DateOrder::Dmy).unwrap();
        assert_eq!(parsed.to_string(), "1945-02-01 00:00:00");
        assert_eq!(
            parse_ordered_date("24-01-02", DateOrder::Iso),
            None,
            "year first needs four digits"
        );
    }

    #[test]
    fn parses_the_value_with_the_chosen_order() {
        let parsed = parse_ordered_date("12/1/2010 8:26", DateOrder::Mdy).unwrap();
        assert_eq!(parsed.to_string(), "2010-12-01 08:26:00");
        let parsed = parse_ordered_date("12/1/2010", DateOrder::Dmy).unwrap();
        assert_eq!(parsed.to_string(), "2010-01-12 00:00:00");
    }
}
