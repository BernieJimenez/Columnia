//! Numbers written for people: «RD$ 5,374.50», «5.374,50», «26.9 %»,
//! «(1,250.00)». The profile, the plan in memory and the stage on disk read
//! them with this one module, so the proposal announces what «Aplicar» does.
//!
//! The column decides, not the cell: «1,234» is a thousand or one and a bit,
//! and only another value («1,234.50») settles it. With nothing to settle it,
//! two currencies or percentages mixed with plain figures, it stays text.

use super::profile_engine::SHORT_VALUE_BYTES;
use super::*;

/// Text values listed as an example of what would become null.
const MAX_INVALID_EXAMPLES: usize = 5;
/// From these many values a column says enough to propose something, as in
/// `suggest_text_type`.
const MIN_PROPOSED_VALUES: usize = 3;

/// Currency marks, the longest first when one starts another, and the
/// currency each one names.
const CURRENCIES: &[(&str, &str)] = &[
    ("DOP$", "DOP"),
    ("USD$", "USD"),
    ("COP$", "COP"),
    ("RD$", "DOP"),
    ("US$", "USD"),
    ("U$S", "USD"),
    ("MX$", "MXN"),
    ("R$", "BRL"),
    ("S/.", "PEN"),
    ("S/", "PEN"),
    ("€", "EUR"),
    ("£", "GBP"),
    ("₡", "CRC"),
    ("₲", "PYG"),
    ("DOP", "DOP"),
    ("USD", "USD"),
    ("EUR", "EUR"),
    ("GBP", "GBP"),
    ("MXN", "MXN"),
    ("COP", "COP"),
    ("ARS", "ARS"),
    ("CLP", "CLP"),
    ("PEN", "PEN"),
    ("BRL", "BRL"),
    ("CAD", "CAD"),
    ("CHF", "CHF"),
    ("CRC", "CRC"),
    ("GTQ", "GTQ"),
    ("HNL", "HNL"),
    ("UYU", "UYU"),
    ("BOB", "BOB"),
    ("PYG", "PYG"),
    ("$", "$"),
];

/// Money in these is never written with three decimals after a comma, so
/// «RD$ 1,234» alone is one thousand and something. «1,459 €» can be a price.
const COMMA_GROUPS: &[&str] = &["$", "DOP", "USD", "MXN", "GBP", "CAD", "GTQ", "HNL"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DecimalMark {
    Point,
    Comma,
}

/// How every number of a column is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WrittenFormat {
    mark: DecimalMark,
    percent: bool,
    /// No value has decimals: the column becomes whole numbers.
    pub(super) whole: bool,
}

/// What a column written for people offers to become.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WrittenNumber {
    /// Cells that are no number and would become null.
    pub(super) invalid_count: usize,
    pub(super) invalid_examples: Vec<WrittenNumberText>,
    /// A real value and the number it becomes; absent when all are plain.
    pub(super) sample: Option<WrittenNumberSample>,
    pub(super) percent: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WrittenNumberText {
    pub(super) value: String,
    pub(super) cell_count: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WrittenNumberSample {
    pub(super) before: String,
    pub(super) after: String,
}

/// A value without its sign, currency and percent sign.
struct Undressed<'a> {
    core: &'a str,
    negative: bool,
    percent: bool,
    currency: Option<&'static str>,
}

fn strip_currency_prefix(text: &str) -> Option<(&str, &'static str)> {
    if text.starts_with(|first: char| first.is_ascii_digit()) {
        return None;
    }
    CURRENCIES.iter().find_map(|(mark, currency)| {
        text.get(..mark.len())
            .filter(|start| start.eq_ignore_ascii_case(mark))
            .map(|_| (text[mark.len()..].trim_start(), *currency))
    })
}

fn strip_currency_suffix(text: &str) -> Option<(&str, &'static str)> {
    if text.ends_with(|last: char| last.is_ascii_digit()) {
        return None;
    }
    CURRENCIES.iter().find_map(|(mark, currency)| {
        let start = text.len().checked_sub(mark.len())?;
        text.get(start..)
            .filter(|end| end.eq_ignore_ascii_case(mark))
            .map(|_| (text[..start].trim_end(), *currency))
    })
}

fn undress(value: &str) -> Option<Undressed<'_>> {
    let mut text = value.trim();
    let mut signs = 0;
    let mut negative = false;
    let parentheses = |text: &mut &str, negative: &mut bool, signs: &mut u8| {
        if let Some(inner) = text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'))
        {
            *text = inner.trim();
            *negative = true;
            *signs += 1;
        }
    };
    parentheses(&mut text, &mut negative, &mut signs);
    let mut currency = None;
    // «-RD$ 5» and «RD$ -5».
    for _ in 0..2 {
        if let Some(rest) = text.strip_prefix(['-', '\u{2212}']) {
            text = rest.trim_start();
            negative = true;
            signs += 1;
        } else if let Some(rest) = text.strip_prefix('+') {
            text = rest.trim_start();
            signs += 1;
        }
        if currency.is_none() {
            if let Some((rest, found)) = strip_currency_prefix(text) {
                text = rest;
                currency = Some(found);
            }
        }
    }
    // Accounting exports leave the sign at the end: «1,250.00-».
    if let Some(rest) = text.strip_suffix('-') {
        text = rest.trim_end();
        negative = true;
        signs += 1;
    }
    let mut percent = false;
    if let Some(rest) = text.strip_suffix('%') {
        text = rest.trim_end();
        percent = true;
    } else if let Some((rest, found)) = strip_currency_suffix(text) {
        // «$5 USD» names its currency at the end.
        if currency.is_some_and(|known| known != "$" && known != found) {
            return None;
        }
        text = rest;
        currency = Some(found);
    }
    // «$(1,250.00)» and «(1.250,00) €»: the currency outside the parentheses.
    parentheses(&mut text, &mut negative, &mut signs);
    (signs <= 1 && !(percent && currency.is_some())).then_some(Undressed {
        core: text,
        negative,
        percent,
        currency,
    })
}

/// The whole part and the decimals of `core` read with `mark`.
fn split_core(core: &str, mark: DecimalMark) -> Option<(&str, &str)> {
    let decimal = match mark {
        DecimalMark::Point => '.',
        DecimalMark::Comma => ',',
    };
    let (whole, fraction) = match core.split_once(decimal) {
        Some((whole, fraction)) => {
            if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            (whole, fraction)
        }
        None => (core, ""),
    };
    if whole.is_empty() {
        return (!fraction.is_empty()).then_some((whole, fraction));
    }
    let Some(separator) = whole.chars().find(|character| !character.is_ascii_digit()) else {
        return Some((whole, fraction));
    };
    let groups_thousands = match separator {
        '.' | ',' => separator != decimal,
        ' ' | '\u{a0}' | '\u{202f}' | '\'' | '\u{2019}' => true,
        _ => false,
    };
    if !groups_thousands {
        return None;
    }
    let mut groups = whole.split(separator);
    let first = groups.next().unwrap_or_default();
    ((1..=3).contains(&first.len())
        && !first.starts_with('0')
        && first.bytes().all(|byte| byte.is_ascii_digit())
        && groups.all(|group| group.len() == 3 && group.bytes().all(|byte| byte.is_ascii_digit())))
    .then_some((whole, fraction))
}

/// `value` as Rust writes numbers: «(1,250.50)» is `-1250.50`.
fn plain_text(value: &str, mark: DecimalMark) -> Option<String> {
    let undressed = undress(value)?;
    let (whole, fraction) = split_core(undressed.core, mark)?;
    let mut text = String::with_capacity(value.len() + 1);
    if undressed.negative {
        text.push('-');
    }
    if whole.is_empty() {
        text.push('0');
    }
    text.extend(whole.chars().filter(char::is_ascii_digit));
    if !fraction.is_empty() {
        text.push('.');
        text.push_str(fraction);
    }
    Some(text)
}

/// «1e+05» and «5.», which the plain check reads and `split_core` does not.
fn loose_number(value: &str) -> Option<f64> {
    let value = value.trim();
    value
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite() && !leading_zero_code(value))
}

/// The number `value` is in `format`. «26.9 %» is 0.269.
fn read_number(value: &str, format: WrittenFormat) -> Option<f64> {
    let Some(text) = plain_text(value, format.mark) else {
        return loose_number(value);
    };
    if format.percent {
        format!("{text}e-2").parse().ok()
    } else {
        text.parse().ok()
    }
}

/// What the values of a text column say about the numbers they hold.
#[derive(Clone, Default)]
pub(super) struct WrittenNumberTally {
    values: usize,
    numbers: usize,
    /// Numbers only one of the two decimal marks reads.
    point_only: usize,
    comma_only: usize,
    /// «1,234» and «1.234»: both marks read them, as different numbers.
    either_with_comma: usize,
    either_with_point: usize,
    point_fractions: usize,
    comma_fractions: usize,
    percents: usize,
    currency: Option<&'static str>,
    mixed_currencies: bool,
    /// «612 345 678» alone may be a phone: spaces need another sign of a number.
    bare_spaced: usize,
    anchored: usize,
    /// «612.345.678» and «30.123.456»: several groups and nothing else.
    bare_groups: usize,
    /// The digits those have, when all have the same.
    group_digits: Option<usize>,
    mixed_group_digits: bool,
    /// A code («007») or more digits than a number keeps exactly.
    blocked: bool,
    invalid_examples: Vec<WrittenNumberText>,
    first_written: Option<String>,
}

impl WrittenNumberTally {
    /// Adds `count` cells holding `value`.
    pub(super) fn observe(&mut self, value: &str, count: usize) {
        if self.blocked {
            return;
        }
        let value = value.trim();
        self.values += count;
        if self.observe_plain(value.as_bytes(), count) {
            return;
        }
        if value.ends_with('.') || value.contains(['e', 'E']) {
            if let Some(number) = loose_number(value) {
                self.numbers += count;
                self.point_only += count * usize::from(value.contains('.'));
                self.anchored += count;
                let fraction = count * usize::from(number.fract() != 0.0);
                self.point_fractions += fraction;
                self.comma_fractions += fraction;
                return;
            }
        }
        let short = value.len() <= SHORT_VALUE_BYTES;
        if !short || value.contains(':') || !value.bytes().any(|byte| byte.is_ascii_digit()) {
            self.add_example(value, count);
            return;
        }
        let Some(Undressed {
            core,
            percent,
            currency,
            ..
        }) = undress(value)
        else {
            self.add_example(value, count);
            return;
        };
        let point = split_core(core, DecimalMark::Point);
        let comma = split_core(core, DecimalMark::Comma);
        if point.is_none() && comma.is_none() {
            self.add_example(value, count);
            return;
        }
        let digits = core.bytes().filter(u8::is_ascii_digit).count();
        if leading_zero_code(core)
            || (digits > 15
                && [(point, DecimalMark::Point), (comma, DecimalMark::Comma)]
                    .into_iter()
                    .filter(|(read, _)| read.is_some())
                    .filter_map(|(_, mark)| plain_text(value, mark))
                    .any(|text| !decimal_fits_in_f64(&text)))
        {
            self.blocked = true;
            return;
        }
        self.numbers += count;
        let has_mark = core.contains(['.', ',']);
        match (point, comma) {
            (Some(_), None) => self.point_only += count,
            (None, Some(_)) => self.comma_only += count,
            _ if core.contains(',') => self.either_with_comma += count,
            _ if core.contains('.') => self.either_with_point += count,
            _ => {}
        }
        let has_decimals = |read: Option<(&str, &str)>| {
            read.is_some_and(|(_, fraction)| fraction.bytes().any(|byte| byte != b'0'))
        };
        self.point_fractions += count * usize::from(has_decimals(point));
        self.comma_fractions += count * usize::from(has_decimals(comma));
        self.percents += count * usize::from(percent);
        if let Some(found) = currency {
            self.add_currency(found);
        }
        if core.len() == value.len()
            && core.bytes().filter(|byte| *byte == b'.').count() > 1
            && !core.contains(',')
        {
            self.bare_groups += count;
            self.add_group_digits(digits);
        }
        if percent || currency.is_some() || has_mark {
            self.anchored += count;
        } else if core.contains([' ', '\u{a0}', '\u{202f}']) {
            self.bare_spaced += count;
        }
        if self.first_written.is_none() && value.parse::<f64>().is_err() {
            self.first_written = Some(value.to_owned());
        }
    }

    /// «-12» and «12345.67», nearly every number of a large file, without the
    /// general reading; the same counts it would give. False for the rest.
    fn observe_plain(&mut self, value: &[u8], count: usize) -> bool {
        let digits = match value {
            [b'-' | b'+', digits @ ..] => digits,
            digits => digits,
        };
        let mut point = None;
        for (index, byte) in digits.iter().enumerate() {
            match byte {
                b'0'..=b'9' => {}
                b'.' if point.is_none() => point = Some(index),
                _ => return false,
            }
        }
        let whole = point.unwrap_or(digits.len());
        let fraction = point.map_or(&[][..], |index| &digits[index + 1..]);
        // Codes and long numbers have rules of their own.
        if whole == 0
            || (point.is_some() && fraction.is_empty())
            || digits.len() > 15
            || (whole > 1 && digits[0] == b'0')
        {
            return false;
        }
        self.numbers += count;
        if point.is_some() {
            self.anchored += count;
            if fraction.len() == 3 && whole <= 3 && digits[0] != b'0' {
                self.either_with_point += count;
            } else {
                self.point_only += count;
            }
            self.point_fractions += count * usize::from(fraction.iter().any(|byte| *byte != b'0'));
        }
        true
    }

    fn add_currency(&mut self, found: &'static str) {
        self.mixed_currencies |= self.currency.is_some_and(|known| known != found);
        self.currency = Some(found);
    }

    fn add_group_digits(&mut self, digits: usize) {
        self.mixed_group_digits |= self.group_digits.is_some_and(|known| known != digits);
        self.group_digits = Some(digits);
    }

    fn add_example(&mut self, value: &str, count: usize) {
        if let Some(known) = self
            .invalid_examples
            .iter_mut()
            .find(|known| known.value == value)
        {
            known.cell_count += count;
        } else if self.invalid_examples.len() < MAX_INVALID_EXAMPLES {
            self.invalid_examples.push(WrittenNumberText {
                value: value.to_owned(),
                cell_count: count,
            });
        }
    }

    /// The tally of the next part of the column.
    pub(super) fn merge(&mut self, later: Self) {
        self.values += later.values;
        self.numbers += later.numbers;
        self.point_only += later.point_only;
        self.comma_only += later.comma_only;
        self.either_with_comma += later.either_with_comma;
        self.either_with_point += later.either_with_point;
        self.point_fractions += later.point_fractions;
        self.comma_fractions += later.comma_fractions;
        self.percents += later.percents;
        self.mixed_currencies |= later.mixed_currencies;
        if let Some(found) = later.currency {
            self.add_currency(found);
        }
        self.bare_spaced += later.bare_spaced;
        self.anchored += later.anchored;
        self.bare_groups += later.bare_groups;
        self.mixed_group_digits |= later.mixed_group_digits;
        if let Some(digits) = later.group_digits {
            self.add_group_digits(digits);
        }
        self.blocked |= later.blocked;
        for example in later.invalid_examples {
            self.add_example(&example.value, example.cell_count);
        }
        self.first_written = self.first_written.take().or(later.first_written);
    }

    fn invalid(&self) -> usize {
        self.values - self.numbers
    }

    /// Whether no later value can make the column numbers.
    pub(super) fn is_rejected(&self, nullify_invalid: bool) -> bool {
        self.blocked
            || self.mixed_currencies
            || (self.point_only > 0 && self.comma_only > 0)
            || (!nullify_invalid && self.invalid() > 0)
    }

    /// The one way every number of the column reads, if there is one.
    fn format(&self) -> Option<WrittenFormat> {
        if self.is_rejected(true)
            || self.numbers == 0
            || (self.percents > 0 && self.percents != self.numbers)
            || (self.bare_spaced > 0 && self.anchored == 0)
            // Phones and identity numbers all have the same digits.
            || (self.bare_groups == self.numbers && !self.mixed_group_digits)
        {
            return None;
        }
        let nothing_to_settle = self.either_with_comma == 0 && self.either_with_point == 0;
        let comma_groups = self.either_with_point == 0
            && self
                .currency
                .is_some_and(|currency| COMMA_GROUPS.contains(&currency));
        let mark = if self.comma_only > 0 {
            DecimalMark::Comma
        } else if self.point_only > 0 || nothing_to_settle || comma_groups {
            DecimalMark::Point
        } else {
            return None;
        };
        let fractions = match mark {
            DecimalMark::Point => self.point_fractions,
            DecimalMark::Comma => self.comma_fractions,
        };
        Some(WrittenFormat {
            mark,
            percent: self.percents > 0,
            whole: fractions == 0 && self.percents == 0,
        })
    }

    /// The format to convert with. With `nullify_invalid` the person accepted
    /// that the texts become null; a column of mostly text still stays.
    pub(super) fn conversion(&self, nullify_invalid: bool) -> Option<WrittenFormat> {
        self.format()
            .filter(|_| self.invalid() == 0 || (nullify_invalid && self.numbers >= self.invalid()))
    }

    /// What the proposal offers: nothing for a column of plain numbers, which
    /// the suggested type already covers, nor with over a tenth of texts.
    pub(super) fn proposal(&self) -> Option<WrittenNumber> {
        let format = self.format()?;
        let invalid_count = self.invalid();
        if self.values < MIN_PROPOSED_VALUES
            || invalid_count * 10 > self.values
            || (invalid_count == 0 && self.first_written.is_none())
        {
            return None;
        }
        let sample = self.first_written.as_ref().and_then(|before| {
            Some(WrittenNumberSample {
                before: before.clone(),
                after: read_number(before, format)?.to_string(),
            })
        });
        Some(WrittenNumber {
            invalid_count,
            invalid_examples: self.invalid_examples.clone(),
            sample,
            percent: format.percent,
        })
    }
}

/// How a text column becomes numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NumberCast {
    Plain(NumericCastKind),
    Written(WrittenFormat),
}

/// Decides, value by value, whether a text column becomes numbers and how:
/// as plain numbers when all are (`NumericCastCheck`), else as written ones.
pub(super) struct NumberColumnCheck {
    plain: NumericCastCheck,
    written: WrittenNumberTally,
    nullify_invalid: bool,
}

impl NumberColumnCheck {
    pub(super) fn new(nullify_invalid: bool) -> Self {
        Self {
            plain: NumericCastCheck::new(),
            written: WrittenNumberTally::default(),
            nullify_invalid,
        }
    }

    pub(super) fn observe(&mut self, value: &str) {
        self.plain.observe(value);
        if !self.written.is_rejected(self.nullify_invalid) {
            self.written.observe(value, 1);
        }
    }

    pub(super) fn is_rejected(&self) -> bool {
        self.plain.is_rejected() && self.written.is_rejected(self.nullify_invalid)
    }

    pub(super) fn cast(&self) -> Option<NumberCast> {
        self.plain.kind().map(NumberCast::Plain).or_else(|| {
            self.written
                .conversion(self.nullify_invalid)
                .map(NumberCast::Written)
        })
    }
}

/// The text column `values` converted with `cast`; nulls stay null.
pub(super) fn number_column(name: &str, values: &StringChunked, cast: NumberCast) -> Column {
    match cast {
        NumberCast::Plain(kind) => numeric_cast_column(name, values, kind),
        NumberCast::Written(format) if format.whole => Column::new(
            name.into(),
            values
                .iter()
                .map(|value| read_number(value?, format).and_then(exact_integer))
                .collect::<Vec<_>>(),
        ),
        NumberCast::Written(format) => Column::new(
            name.into(),
            values
                .iter()
                .map(|value| read_number(value?, format))
                .collect::<Vec<_>>(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_currency_may_sit_outside_the_parentheses_of_a_negative() {
        for (text, core) in [
            ("$(1,250.00)", "1,250.00"),
            ("RD$ (500.00)", "500.00"),
            ("(1.250,00) €", "1.250,00"),
            ("($5.00)", "5.00"),
        ] {
            let read = undress(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!((read.core, read.negative), (core, true), "{text}");
        }
        assert!(undress("-$(5.00)").is_none());
    }

    fn tally(values: &[&str]) -> WrittenNumberTally {
        let mut tally = WrittenNumberTally::default();
        for value in values {
            tally.observe(value, 1);
        }
        tally
    }

    fn read(values: &[&str]) -> Option<Vec<f64>> {
        let format = tally(values).conversion(false)?;
        values
            .iter()
            .map(|value| read_number(value, format))
            .collect()
    }

    #[test]
    fn money_percentages_and_accounting_negatives_are_numbers() {
        assert_eq!(
            read(&["RD$ 5,374.50", "rd$12", "-RD$ 1.5", "RD$ -3", "DOP 7"]),
            Some(vec![5374.5, 12.0, -1.5, -3.0, 7.0])
        );
        assert_eq!(
            read(&["1.234,50 €", "€7", "0,5 €"]),
            Some(vec![1234.5, 7.0, 0.5])
        );
        assert_eq!(
            read(&["26.9%", "7 %", "100%"]),
            Some(vec![0.269, 0.07, 1.0])
        );
        assert_eq!(
            read(&["(1,250.00)", "1,250.75-", "\u{2212}3", "+4"]),
            Some(vec![-1250.0, -1250.75, -3.0, 4.0])
        );
        assert_eq!(read(&["$5 USD", "US$6"]), Some(vec![5.0, 6.0]));
    }

    #[test]
    fn another_value_settles_what_a_separator_means() {
        assert_eq!(read(&["1,234", "1,234.5"]), Some(vec![1234.0, 1234.5]));
        assert_eq!(read(&["1,234", "8,75"]), Some(vec![1.234, 8.75]));
        assert_eq!(
            read(&["1.234", "1.234.567"]),
            Some(vec![1234.0, 1_234_567.0])
        );
        assert_eq!(
            read(&["1\u{a0}234,5", "2 000,0"]),
            Some(vec![1234.5, 2000.0])
        );
        // Nothing settles these.
        assert_eq!(read(&["1,234", "5,678"]), None);
        assert_eq!(read(&["1.234", "5.678", "12"]), None);
        assert_eq!(read(&["1,459 €", "1,389 €"]), None);
        // Three decimals of a peso are not money.
        assert_eq!(read(&["RD$ 1,234", "RD$ 950"]), Some(vec![1234.0, 950.0]));
        // One column written in two ways.
        assert_eq!(read(&["1,234.50", "1.234,50"]), None);
    }

    #[test]
    fn what_may_not_be_a_quantity_stays_text() {
        for values in [
            &["007", "$5"][..],
            &["RD$ 5", "US$ 5"],
            &["12%", "12"],
            &["612 345 678", "699 111 222"],
            &["612.345.678", "699.111.222"],
            &["30.123.456", "28.456.789"],
            &["192.168.1.10", "10.0.0.1"],
            &["12/05/2025", "13/05/2025"],
            &["1,23,456", "5"],
            &["809-555-1234", "809-555-4321"],
            &["$12345678901234567.89", "$1"],
            &["$5%", "$6%"],
            &["--5", "4"],
            &["5 kg", "6 kg"],
        ] {
            assert_eq!(read(values), None, "{values:?}");
        }
    }

    #[test]
    fn a_few_texts_become_null_only_when_accepted() {
        let mut values = vec!["1,250.50"; 19];
        values.push("ver nota");
        let tally = tally(&values);
        assert!(tally.conversion(false).is_none());
        assert!(tally.conversion(true).is_some());
        let proposal = tally.proposal().unwrap();
        assert_eq!(proposal.invalid_count, 1);
        assert_eq!(proposal.invalid_examples[0].value, "ver nota");
        assert_eq!(proposal.sample.unwrap().after, "1250.5");
    }

    #[test]
    fn what_the_plain_check_reads_is_never_called_a_text() {
        let mut values = vec!["55003"; 28];
        values.extend(["1e+05", "5.", ".5", "-2E3"]);
        let whole = tally(&values);
        assert_eq!(whole.numbers, values.len());
        assert!(whole.proposal().is_none());
        // Beside a text they convert too, instead of becoming null.
        values.push("nota");
        let format = tally(&values).conversion(true).unwrap();
        assert_eq!(read_number("1e+05", format), Some(100_000.0));
        assert_eq!(read_number("5.", format), Some(5.0));
        assert_eq!(read_number("-2E3", format), Some(-2000.0));
        assert_eq!(read_number("nota", format), None);
        assert_eq!(read_number("inf", format), None);
        // Several counts of millions do not all have the same digits.
        assert_eq!(
            read(&["1.234.567", "12.000.000"]),
            Some(vec![1_234_567.0, 12_000_000.0])
        );
    }

    #[test]
    fn plain_numbers_and_mostly_texts_offer_nothing() {
        assert!(tally(&["1", "2.5", "3"]).proposal().is_none());
        assert!(tally(&["1", "a", "2", "b"]).proposal().is_none());
        assert!(tally(&["$1", "$2"]).proposal().is_none());
    }

    #[test]
    fn parts_of_a_column_add_up_to_the_whole() {
        let values = ["RD$ 1,234", "nota", "RD$ 5.25", "nota", "7", "US$ 3"];
        for cut in 0..=values.len() {
            let mut parts = tally(&values[..cut]);
            parts.merge(tally(&values[cut..]));
            let whole = tally(&values);
            assert_eq!(parts.format(), whole.format());
            assert_eq!(parts.invalid_examples, whole.invalid_examples);
            assert_eq!(parts.mixed_currencies, whole.mixed_currencies);
        }
    }

    #[test]
    fn the_short_way_counts_like_the_general_one() {
        // A leading «$» forces the general reading of the same figure.
        for value in ["12", "-12.5", "+1.250", "1234.567", "0.125", "0", "12.000"] {
            let short = tally(&[value]);
            assert!(
                WrittenNumberTally::default().observe_plain(value.as_bytes(), 1),
                "{value}"
            );
            let general = tally(&[&format!("${value}")]);
            assert_eq!(
                (
                    short.numbers,
                    short.point_only,
                    short.either_with_point,
                    short.comma_only,
                    short.point_fractions
                ),
                (
                    general.numbers,
                    general.point_only,
                    general.either_with_point,
                    general.comma_only,
                    general.point_fractions
                ),
                "{value}"
            );
        }
        for value in ["007", "1,5", "12.", ".5", "1.2.3", "", "1234567890123456"] {
            assert!(
                !WrittenNumberTally::default().observe_plain(value.as_bytes(), 1),
                "{value}"
            );
        }
    }
}
