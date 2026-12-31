use super::date_inference::{DateInference, DateTally};
use super::written_numbers::{WrittenNumber, WrittenNumberTally, WrittenNumberText};
use super::*;

pub(super) struct TextStatistics {
    pub(super) value_count: usize,
    pub(super) empty_count: usize,
    pub(super) sentinel_count: usize,
    /// The «sin dato» texts and their cells; they add up to `sentinel_count`.
    pub(super) sentinel_texts: Option<Vec<WrittenNumberText>>,
    pub(super) encoding_issue_count: usize,
    pub(super) minimum_length: Option<usize>,
    pub(super) maximum_length: Option<usize>,
    pub(super) average_length: Option<f64>,
    pub(super) suggested_type: Option<&'static str>,
    pub(super) type_match_percentage: Option<f64>,
    pub(super) invalid_type_count: Option<usize>,
    pub(super) temporal_bounds: TemporalBounds,
    /// Set only when every non-empty value is a date in one order (RV18).
    pub(super) date_inference: Option<DateInference>,
    /// Values with spaces the proposal's trim would remove (UX-01).
    pub(super) untrimmed_count: usize,
    /// Values written with a decimal comma (PROD-04).
    pub(super) comma_decimal_count: usize,
    /// Whether its points are decimals or thousands.
    pub(super) points: PointReading,
    /// Cells like «1.234» when nothing says how to read them.
    pub(super) ambiguous_thousands_count: Option<usize>,
    /// Numbers written with currency, thousands or percent signs, or with a
    /// few texts among them.
    pub(super) written_number: Option<WrittenNumber>,
}

impl TextStatistics {
    /// The type variants must respect: a column that already reads whole as
    /// numbers or dates has no spellings to join.
    fn typed_as(&self) -> Option<&'static str> {
        if self.date_inference.is_some() {
            Some("date")
        } else if self
            .written_number
            .as_ref()
            .is_some_and(|written| written.invalid_count == 0)
        {
            Some("decimal")
        } else {
            self.suggested_type
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct TemporalBounds {
    minimum: Option<(NaiveDateTime, String)>,
    maximum: Option<(NaiveDateTime, String)>,
}

/// The bounds read in the order the column's dates use (FUN-18).
fn bounds_for_order(
    day_first: TemporalBounds,
    month_first: TemporalBounds,
    inference: Option<DateInference>,
) -> TemporalBounds {
    if inference.is_some_and(|inference| inference.order_label() == "mdy") {
        month_first
    } else {
        day_first
    }
}

impl TemporalBounds {
    /// REN-01: the bounds of an earlier part of a column followed by a later
    /// one; on a tie the earlier value stays, as when reading in order.
    fn merge(&mut self, later: TemporalBounds) {
        if let Some((datetime, value)) = later.minimum {
            if self
                .minimum
                .as_ref()
                .is_none_or(|(current, _)| datetime < *current)
            {
                self.minimum = Some((datetime, value));
            }
        }
        if let Some((datetime, value)) = later.maximum {
            if self
                .maximum
                .as_ref()
                .is_none_or(|(current, _)| datetime > *current)
            {
                self.maximum = Some((datetime, value));
            }
        }
    }

    fn observe(&mut self, datetime: NaiveDateTime, value: String) {
        if self
            .minimum
            .as_ref()
            .is_none_or(|(current, _)| datetime < *current)
        {
            self.minimum = Some((datetime, value.clone()));
        }
        if self
            .maximum
            .as_ref()
            .is_none_or(|(current, _)| datetime > *current)
        {
            self.maximum = Some((datetime, value));
        }
    }

    /// Like `observe`, but copies the display text only when it becomes a bound.
    fn observe_str(&mut self, datetime: NaiveDateTime, value: &str) {
        if self
            .minimum
            .as_ref()
            .is_none_or(|(current, _)| datetime < *current)
        {
            self.minimum = Some((datetime, value.to_owned()));
        }
        if self
            .maximum
            .as_ref()
            .is_none_or(|(current, _)| datetime > *current)
        {
            self.maximum = Some((datetime, value.to_owned()));
        }
    }

    fn minimum_value(&self) -> Option<String> {
        self.minimum.as_ref().map(|(_, value)| value.clone())
    }

    fn maximum_value(&self) -> Option<String> {
        self.maximum.as_ref().map(|(_, value)| value.clone())
    }
}

#[derive(Clone, Copy)]
pub(super) enum InferredDateFormat {
    Ymd,
    DmySlash,
    MdySlash,
    DmyDash,
    YmdSlash,
    DmyShort,
    DmyLong,
    CompactYmd,
    DmyShortDash,
    MdyShort,
    MdyLong,
    YmdTime,
    YmdSpaceTime,
    DmySlashTime,
    Iso8601,
}

pub(super) const INFERRED_DATE_FORMATS: &[InferredDateFormat] = &[
    InferredDateFormat::Ymd,
    InferredDateFormat::DmySlash,
    InferredDateFormat::MdySlash,
    InferredDateFormat::DmyDash,
    InferredDateFormat::YmdSlash,
    InferredDateFormat::DmyShort,
    InferredDateFormat::DmyLong,
    InferredDateFormat::CompactYmd,
    InferredDateFormat::DmyShortDash,
    InferredDateFormat::MdyShort,
    InferredDateFormat::MdyLong,
    InferredDateFormat::YmdTime,
    InferredDateFormat::YmdSpaceTime,
    InferredDateFormat::DmySlashTime,
    InferredDateFormat::Iso8601,
];

pub(super) fn parse_inferred_datetime(
    value: &str,
    format: InferredDateFormat,
) -> Option<NaiveDateTime> {
    let value = value.trim();
    let parse_date = |format| {
        NaiveDate::parse_from_str(value, format)
            .ok()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
    };
    let parse_datetime = |formats: &[&str]| {
        formats
            .iter()
            .find_map(|format| NaiveDateTime::parse_from_str(value, format).ok())
    };

    match format {
        InferredDateFormat::Ymd => parse_date("%Y-%m-%d"),
        InferredDateFormat::DmySlash => parse_date("%d/%m/%Y"),
        InferredDateFormat::MdySlash => parse_date("%m/%d/%Y"),
        InferredDateFormat::DmyDash => parse_date("%d-%m-%Y"),
        InferredDateFormat::YmdSlash => parse_date("%Y/%m/%d"),
        InferredDateFormat::DmyShort => parse_date("%d %b %Y"),
        InferredDateFormat::DmyLong => parse_date("%d %B %Y"),
        InferredDateFormat::CompactYmd => parse_date("%Y%m%d"),
        InferredDateFormat::DmyShortDash => parse_date("%d-%b-%Y"),
        InferredDateFormat::MdyShort => parse_date("%b %d, %Y"),
        InferredDateFormat::MdyLong => parse_date("%B %d, %Y"),
        InferredDateFormat::YmdTime => {
            parse_datetime(&["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S"])
        }
        InferredDateFormat::YmdSpaceTime => {
            parse_datetime(&["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%d %H:%M:%S"])
        }
        InferredDateFormat::DmySlashTime => parse_datetime(&["%d/%m/%Y %H:%M"]),
        InferredDateFormat::Iso8601 => parse_recipe_datetime(value, RecipeDateFormat::Iso8601).ok(),
    }
}

pub(super) fn is_supported_date(value: &str) -> bool {
    parse_supported_datetime(value).is_some()
}

/// «01-02-26» is not the 26th of February of the year 1.
pub(super) fn has_whole_year(date: &NaiveDateTime) -> bool {
    date.year() >= 1000
}

pub(super) fn parse_supported_datetime(value: &str) -> Option<NaiveDateTime> {
    INFERRED_DATE_FORMATS
        .iter()
        .copied()
        .find_map(|format| parse_inferred_datetime(value, format).filter(has_whole_year))
        .or_else(|| date_inference::parse_ordered_date(value, date_inference::DateOrder::Dmy))
        .or_else(|| date_inference::parse_ordered_date(value, date_inference::DateOrder::Mdy))
}

pub(super) fn is_supported_date_candidate(value: &str) -> bool {
    let value = value.trim();
    if value.len() < 8 || !value.bytes().any(|byte| byte.is_ascii_digit()) {
        return false;
    }
    let compact_ymd = value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit());
    if compact_ymd {
        return true;
    }
    if value.parse::<f64>().is_ok() {
        return false;
    }
    value
        .bytes()
        .any(|byte| matches!(byte, b'/' | b'-' | b':' | b',' | b' '))
}

/// Markers that are also ordinary words. Unlike `n/a`, `-` or «sin datos»,
/// one alone in a column can be real data (the film «Unknown»), so they mean
/// «sin dato» only when the column repeats them (FUN-19).
const WORD_SENTINELS: &[&str] = &[
    "unknown",
    "unk",
    "missing",
    "none",
    "nil",
    "desconocido",
    "desconocida",
];

pub(super) fn is_word_sentinel(normalized: &str) -> bool {
    WORD_SENTINELS.contains(&normalized)
}

/// The word markers that appear in a single cell of `values`, which are kept
/// as data (FUN-19). Normalized as `is_missing_sentinel` normalizes them.
pub(super) fn lone_word_sentinels<'a>(
    values: impl IntoIterator<Item = Option<&'a str>>,
) -> HashSet<String> {
    let mut counts = HashMap::<String, usize>::new();
    for value in values.into_iter().flatten() {
        if value.trim().len() > SHORT_VALUE_BYTES {
            continue;
        }
        let normalized = normalize_text_value(value, true);
        if is_word_sentinel(&normalized) {
            *counts.entry(normalized).or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .filter(|(_, count)| *count == 1)
        .map(|(marker, _)| marker)
        .collect()
}

/// Whether `value` is a «sin dato» marker of a column whose lone word
/// markers are `lone` (FUN-19).
pub(super) fn is_column_missing_sentinel(value: &str, lone: &HashSet<String>) -> bool {
    is_missing_sentinel(value)
        && (lone.is_empty() || !lone.contains(&normalize_text_value(value, true)))
}

/// Whether `value` is a number written with a decimal comma: «1,5»,
/// «-2,75», «1.234,56» or «1 234,5» (PROD-04).
pub(super) fn is_comma_decimal_number(value: &str) -> bool {
    let unsigned = value.strip_prefix(['-', '+']).unwrap_or(value);
    let Some((integer, fraction)) = unsigned.rsplit_once(',') else {
        return false;
    };
    if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if !integer.is_empty() && integer.bytes().all(|byte| byte.is_ascii_digit()) {
        return true;
    }
    // Thousands grouped by dots or spaces: 1.234.567 or 1 234 567.
    let separator = if integer.contains('.') { '.' } else { ' ' };
    let mut groups = integer.split(separator);
    let first = groups.next().unwrap_or_default();
    (1..=3).contains(&first.len())
        && first.bytes().all(|byte| byte.is_ascii_digit())
        && integer.contains(separator)
        && groups.all(|group| group.len() == 3 && group.bytes().all(|byte| byte.is_ascii_digit()))
}

pub(super) fn is_missing_sentinel(value: &str) -> bool {
    // Same bound the profile uses, so both count the same markers.
    if value.trim().len() > SHORT_VALUE_BYTES {
        return false;
    }
    let normalized = normalize_text_value(value, true);
    SENTINEL_VALUES.contains(&normalized.as_str())
}

pub(super) fn mojibake_byte(character: char) -> Option<u8> {
    match character {
        '\u{20ac}' => Some(0x80),
        '\u{201a}' => Some(0x82),
        '\u{192}' => Some(0x83),
        '\u{201e}' => Some(0x84),
        '\u{2026}' => Some(0x85),
        '\u{2020}' => Some(0x86),
        '\u{2021}' => Some(0x87),
        '\u{2c6}' => Some(0x88),
        '\u{2030}' => Some(0x89),
        '\u{160}' => Some(0x8a),
        '\u{2039}' => Some(0x8b),
        '\u{152}' => Some(0x8c),
        '\u{17d}' => Some(0x8e),
        '\u{2018}' => Some(0x91),
        '\u{2019}' => Some(0x92),
        '\u{201c}' => Some(0x93),
        '\u{201d}' => Some(0x94),
        '\u{2022}' => Some(0x95),
        '\u{2013}' => Some(0x96),
        '\u{2014}' => Some(0x97),
        '\u{2dc}' => Some(0x98),
        '\u{2122}' => Some(0x99),
        '\u{161}' => Some(0x9a),
        '\u{203a}' => Some(0x9b),
        '\u{153}' => Some(0x9c),
        '\u{17e}' => Some(0x9e),
        '\u{178}' => Some(0x9f),
        character if (character as u32) <= 0xff => Some(character as u8),
        _ => None,
    }
}

/// Longest text still checked as a marker, boolean, number or date. Numbers,
/// dates and «sin dato» markers are far shorter; anything longer is free text.
pub(super) const SHORT_VALUE_BYTES: usize = 64;

/// Characters in `value`; for ASCII that is its byte length.
fn text_length(value: &str) -> usize {
    if value.is_ascii() {
        value.len()
    } else {
        value.chars().count()
    }
}

pub(super) fn repair_mojibake(value: &str) -> Option<String> {
    // Every marker starts with a non-ASCII character, so ASCII text has none.
    if value.is_ascii() || !MOJIBAKE_MARKERS.iter().any(|marker| value.contains(marker)) {
        return None;
    }
    let bytes = value
        .chars()
        .map(mojibake_byte)
        .collect::<Option<Vec<_>>>()?;
    let repaired = String::from_utf8(bytes).ok()?;
    (repaired != value && !repaired.contains('\u{fffd}')).then_some(repaired)
}

pub(super) fn boolean_token(value: &str) -> Option<&'static str> {
    match normalize_text_value(value, true).as_str() {
        "true" | "yes" | "si" => Some("true"),
        "false" | "no" => Some("false"),
        _ => None,
    }
}

pub(super) fn is_valid_suggested_type(value: &str, suggested_type: &str) -> bool {
    let value = value.trim();
    match suggested_type {
        "boolean" => boolean_token(value).is_some(),
        "integer" => semantic_numeric_value(value)
            .and_then(exact_integer)
            .is_some(),
        "decimal" => semantic_numeric_value(value).is_some(),
        "date" => is_supported_date(value),
        _ => false,
    }
}

pub(super) fn is_boolean_candidate(column: &Column) -> Result<bool, String> {
    if column.dtype() != &DataType::String {
        return Ok(false);
    }
    let values = column
        .str()
        .map_err(|error| format!("No se pudo analizar una columna booleana: {error}"))?;
    let non_empty = values
        .iter()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .collect::<Vec<_>>();
    if non_empty.len() < 3 {
        return Ok(false);
    }
    let recognized = non_empty
        .iter()
        .filter(|value| boolean_token(value).is_some())
        .count();
    Ok(recognized * 100 >= non_empty.len() * 90)
}

pub(super) fn privacy_signal(column_name: &str) -> Option<&'static str> {
    // LIM-10: camelCase counts as separate words ("clientEmail" → client email).
    let mut spaced = String::with_capacity(column_name.len() + 4);
    let mut previous_lowercase = false;
    for character in column_name.chars() {
        if character.is_uppercase() && previous_lowercase {
            spaced.push(' ');
        }
        previous_lowercase = character.is_lowercase() || character.is_ascii_digit();
        spaced.push(character);
    }
    let normalized = normalize_text_value(&spaced, true);
    let tokens = normalized
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect::<Vec<_>>();
    let compact = tokens.join("");
    let has_token = |values: &[&str]| {
        values
            .iter()
            .any(|value| tokens.iter().any(|token| token == value))
    };
    // Long words are distinctive inside a name; short ones ("tel", "mail",
    // "name") only as whole words, so "hotel" or "filename" carry no signal.
    let has_text = |values: &[&str]| values.iter().any(|value| compact.contains(value));

    if has_text(&["email", "correo"]) || has_token(&["mail"]) {
        Some("email")
    } else if has_text(&["phone", "telefono", "movil", "celular"]) || has_token(&["tel"]) {
        Some("phone")
    } else if has_text(&["address", "direccion", "domicilio"]) {
        Some("address")
    } else if has_token(&[
        "id",
        "uuid",
        "identifier",
        "identificador",
        "codigo",
        "code",
        "clave",
        "key",
        "dni",
        "cedula",
        "pasaporte",
        "passport",
        "ssn",
    ]) {
        Some("identifier")
    } else if has_text(&["nombre", "apellido", "surname"])
        || (has_token(&["name"])
            // "sheet_name", "product name": the name of a thing, not a person.
            && !has_token(&[
                "file", "host", "sheet", "table", "column", "field", "path", "domain", "server",
                "schema", "type", "class", "db", "database", "product", "item", "category", "brand",
                "company", "store", "city", "country", "region", "dataset", "project", "app",
            ]))
    {
        Some("name")
    } else {
        None
    }
}

pub(super) fn suggest_text_type(
    value_count: usize,
    boolean_count: usize,
    integer_count: usize,
    decimal_count: usize,
    date_count: usize,
) -> (Option<&'static str>, Option<f64>, Option<usize>) {
    if value_count < 3 {
        return (None, None, None);
    }

    let mut best = ("boolean", boolean_count);
    for candidate in [
        ("integer", integer_count),
        ("decimal", decimal_count),
        ("date", date_count),
    ] {
        if candidate.1 > best.1 {
            best = candidate;
        }
    }

    let match_percentage = (best.1 as f64 / value_count as f64) * 100.0;
    if match_percentage < 90.0 {
        return (None, None, None);
    }

    (
        Some(best.0),
        Some(match_percentage),
        Some(value_count - best.1),
    )
}

pub(super) fn text_statistics(column: &Column) -> Result<Option<TextStatistics>, String> {
    text_statistics_with_unique_count(column, None)
}

/// Same result as [`text_statistics`]. When `unique_count` shows that values
/// repeat (categories, states, dates), each distinct value is analysed once and
/// weighted by its frequency; distinct values are visited in first-appearance
/// order so ties in the temporal bounds keep the value seen first.
pub(super) fn text_statistics_with_unique_count(
    column: &Column,
    unique_count: Option<usize>,
) -> Result<Option<TextStatistics>, String> {
    if column.dtype() != &DataType::String {
        return Ok(None);
    }

    let values = column
        .str()
        .map_err(|error| format!("No se pudo analizar la columna de texto: {error}"))?;
    let non_null_count = values.len().saturating_sub(values.null_count());
    let mut tally = TextTally {
        // REN-01: past a tenth of non-dates the column cannot be a date
        // column, so reading more values as dates would change nothing.
        date_failure_budget: Some(non_null_count / 10),
        ..TextTally::default()
    };
    let repeats = unique_count.is_some_and(|unique| unique.saturating_mul(2) <= non_null_count);
    if repeats {
        let mut positions = HashMap::<&str, usize>::with_capacity(unique_count.unwrap_or(0));
        let mut distinct = Vec::<(&str, usize)>::with_capacity(unique_count.unwrap_or(0));
        for value in values.iter().flatten() {
            match positions.get(value) {
                Some(&index) => distinct[index].1 += 1,
                None => {
                    positions.insert(value, distinct.len());
                    distinct.push((value, 1));
                }
            }
        }
        for (value, count) in distinct {
            tally.observe(value, count);
        }
    } else if non_null_count >= PARALLEL_TEXT_TALLY_VALUES {
        // REN-01: a column of (almost) all distinct values, such as timestamps,
        // is tallied in consecutive parts at the same time and merged in
        // order. Each part keeps the whole date budget: while the column stays
        // within it nothing changes, and past it no part could make it a date.
        let parts = std::thread::available_parallelism()
            .map(|parallelism| parallelism.get().min(8))
            .unwrap_or(2)
            .max(1);
        let length = values.len();
        let part_length = length.div_ceil(parts);
        let budget = tally.date_failure_budget;
        let tallies = std::thread::scope(|scope| {
            let handles = (0..parts)
                .map(|part| {
                    let offset = part * part_length;
                    let slice = values.slice(
                        offset as i64,
                        part_length.min(length.saturating_sub(offset)),
                    );
                    scope.spawn(move || {
                        let mut part_tally = TextTally {
                            date_failure_budget: budget,
                            ..TextTally::default()
                        };
                        for value in slice.iter().flatten() {
                            part_tally.observe(value, 1);
                        }
                        part_tally
                    })
                })
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .map(|handle| handle.join())
                .collect::<Result<Vec<_>, _>>()
        })
        .map_err(|_| "El análisis de texto de la columna se interrumpió.".to_owned())?;
        for part_tally in tallies {
            tally.merge(part_tally);
        }
    } else {
        for value in values.iter().flatten() {
            tally.observe(value, 1);
        }
    }
    Ok(Some(tally.finish()))
}

/// REN-01: from this many values, a column of distinct values is tallied in
/// parts at the same time.
const PARALLEL_TEXT_TALLY_VALUES: usize = 200_000;

#[derive(Default)]
struct TextTally {
    empty_count: usize,
    sentinel_count: usize,
    /// Non-empty «sin dato» markers (NA, N/A…): missing values, so they do not
    /// count against the suggested type.
    marker_count: usize,
    encoding_issue_count: usize,
    value_count: usize,
    boolean_count: usize,
    integer_count: usize,
    decimal_count: usize,
    date_count: usize,
    temporal_bounds: TemporalBounds,
    /// The same bounds read month first, used when the column is mdy (FUN-18).
    month_first_bounds: TemporalBounds,
    total_length: usize,
    minimum_length: Option<usize>,
    maximum_length: Option<usize>,
    date_tally: DateTally,
    untrimmed_count: usize,
    comma_decimal_count: usize,
    points: PointReading,
    written: WrittenNumberTally,
    /// How many cells hold each word marker; lone ones are data (FUN-19).
    word_markers: HashMap<String, usize>,
    /// Cells per «sin dato» text, without the spaces around it.
    sentinel_texts: HashMap<String, usize>,
    /// Non-dates allowed before date parsing stops (REN-01).
    date_failure_budget: Option<usize>,
    date_failures: usize,
}

/// Most repeated first. Lone word markers are data (FUN-19), so they are left
/// out, as in the count.
fn sentinel_text_list(
    texts: HashMap<String, usize>,
    word_markers: &HashMap<String, usize>,
) -> Option<Vec<WrittenNumberText>> {
    let mut listed = texts
        .into_iter()
        .filter(|(value, _)| word_markers.get(&normalize_text_value(value, true)) != Some(&1))
        .map(|(value, cell_count)| WrittenNumberText { value, cell_count })
        .collect::<Vec<_>>();
    listed.sort_by(|left, right| {
        right
            .cell_count
            .cmp(&left.cell_count)
            .then_with(|| left.value.cmp(&right.value))
    });
    (!listed.is_empty()).then_some(listed)
}

impl TextTally {
    /// REN-01: adds the tally of the next part of the column.
    fn merge(&mut self, later: TextTally) {
        self.empty_count += later.empty_count;
        self.sentinel_count += later.sentinel_count;
        self.marker_count += later.marker_count;
        self.encoding_issue_count += later.encoding_issue_count;
        self.value_count += later.value_count;
        self.boolean_count += later.boolean_count;
        self.integer_count += later.integer_count;
        self.decimal_count += later.decimal_count;
        self.date_count += later.date_count;
        self.temporal_bounds.merge(later.temporal_bounds);
        self.month_first_bounds.merge(later.month_first_bounds);
        self.total_length += later.total_length;
        self.minimum_length = match (self.minimum_length, later.minimum_length) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        self.maximum_length = match (self.maximum_length, later.maximum_length) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        self.date_tally.merge(&later.date_tally);
        self.untrimmed_count += later.untrimmed_count;
        self.comma_decimal_count += later.comma_decimal_count;
        self.points.merge(later.points);
        self.written.merge(later.written);
        for (marker, count) in later.word_markers {
            *self.word_markers.entry(marker).or_insert(0) += count;
        }
        for (text, count) in later.sentinel_texts {
            *self.sentinel_texts.entry(text).or_insert(0) += count;
        }
        self.date_failures += later.date_failures;
    }

    /// Records `count` occurrences of `value`.
    fn observe(&mut self, value: &str, count: usize) {
        let length = text_length(value);
        let trimmed = value.trim();
        // Free text cannot be a marker, a boolean, a number or a date, so the
        // per-value normalisation and parsing are skipped for it.
        let short = trimmed.len() <= SHORT_VALUE_BYTES;
        let normalized = if short {
            normalize_text_value(trimmed, true)
        } else {
            String::new()
        };
        let is_sentinel = short && SENTINEL_VALUES.contains(&normalized.as_str());
        if is_sentinel && is_word_sentinel(&normalized) {
            *self.word_markers.entry(normalized.clone()).or_insert(0) += count;
        }
        if is_sentinel {
            *self.sentinel_texts.entry(trimmed.to_owned()).or_insert(0) += count;
        }
        self.empty_count += count * usize::from(trimmed.is_empty());
        self.sentinel_count += count * usize::from(is_sentinel);
        self.marker_count += count * usize::from(is_sentinel && !trimmed.is_empty());
        self.encoding_issue_count += count * usize::from(repair_mojibake(value).is_some());
        self.untrimmed_count += count * usize::from(trimmed_text(value).len() != value.len());
        self.comma_decimal_count += count * usize::from(short && is_comma_decimal_number(trimmed));
        if !trimmed.is_empty() && !is_sentinel {
            self.date_tally.observe(trimmed);
            self.written.observe(trimmed, count);
        }
        if !trimmed.is_empty() {
            self.boolean_count += count
                * usize::from(matches!(
                    normalized.as_str(),
                    "true" | "yes" | "si" | "false" | "no"
                ));
            let numeric = short.then(|| semantic_numeric_value(trimmed)).flatten();
            if short {
                self.points.observe(trimmed, count);
            }
            self.integer_count += count * usize::from(numeric.and_then(exact_integer).is_some());
            self.decimal_count += count * usize::from(numeric.is_some());
            let dates_possible = self
                .date_failure_budget
                .is_none_or(|budget| self.date_failures <= budget);
            if dates_possible && !is_sentinel {
                let date = (short && is_supported_date_candidate(trimmed))
                    .then(|| quality_datetime_value(AnyValue::String(trimmed)))
                    .flatten();
                match date {
                    Some(datetime) => {
                        self.date_count += count;
                        self.temporal_bounds.observe_str(datetime, trimmed);
                        self.month_first_bounds.observe_str(
                            month_first_datetime(trimmed).unwrap_or(datetime),
                            trimmed,
                        );
                    }
                    None => self.date_failures += count,
                }
            }
        }
        self.value_count += count;
        self.total_length += count * length;
        self.minimum_length = Some(
            self.minimum_length
                .map_or(length, |current| current.min(length)),
        );
        self.maximum_length = Some(
            self.maximum_length
                .map_or(length, |current| current.max(length)),
        );
    }

    fn finish(mut self) -> TextStatistics {
        let lone_markers = self
            .word_markers
            .values()
            .filter(|count| **count == 1)
            .count();
        // A lone word marker is data (FUN-19): a text among the numbers.
        for (marker, _) in self.word_markers.iter().filter(|(_, count)| **count == 1) {
            self.written.observe(marker, 1);
        }
        let written_number = self.written.proposal();
        self.sentinel_count -= lone_markers;
        self.marker_count -= lone_markers;
        let average_length =
            (self.value_count > 0).then(|| self.total_length as f64 / self.value_count as f64);
        let non_empty_count = self.value_count.saturating_sub(self.empty_count);
        let typed_count = non_empty_count.saturating_sub(self.marker_count);
        let (suggested_type, type_match_percentage, invalid_type_count) = suggest_text_type(
            typed_count,
            self.boolean_count,
            self.points.settled(self.integer_count),
            self.points.settled(self.decimal_count),
            self.date_count,
        );
        let date_inference = self.date_tally.finish();
        TextStatistics {
            value_count: self.value_count,
            empty_count: self.empty_count,
            sentinel_count: self.sentinel_count,
            sentinel_texts: sentinel_text_list(self.sentinel_texts, &self.word_markers),
            encoding_issue_count: self.encoding_issue_count,
            minimum_length: self.minimum_length,
            maximum_length: self.maximum_length,
            average_length,
            suggested_type,
            type_match_percentage,
            invalid_type_count,
            temporal_bounds: bounds_for_order(
                self.temporal_bounds,
                self.month_first_bounds,
                date_inference,
            ),
            date_inference,
            untrimmed_count: self.untrimmed_count,
            comma_decimal_count: self.comma_decimal_count,
            points: self.points,
            ambiguous_thousands_count: self
                .points
                .ambiguous_count(self.decimal_count, typed_count)
                .filter(|_| written_number.is_none()),
            written_number,
        }
    }
}

pub(super) enum ProfileColumnEvent {
    Progress {
        index: usize,
        stage: &'static str,
        phase: u8,
    },
    Completed {
        index: usize,
        result: Box<Result<ColumnProfile, String>>,
    },
}

pub(super) fn temporal_bounds_for_column<C>(
    column: &Column,
    is_cancelled: &C,
) -> Result<TemporalBounds, String>
where
    C: Fn() -> bool,
{
    let mut bounds = TemporalBounds::default();
    for row_index in 0..column.len() {
        if row_index % 4096 == 0 {
            ensure_not_cancelled(is_cancelled())?;
        }
        let value = column.get(row_index).map_err(|error| {
            format!(
                "No se pudo calcular el rango temporal de {}: {error}",
                column.name()
            )
        })?;
        if let Some(datetime) = quality_datetime_value(value.clone()) {
            let display_value = preview_value(value).unwrap_or_else(|| datetime.to_string());
            bounds.observe(datetime, display_value);
        }
    }
    ensure_not_cancelled(is_cancelled())?;
    Ok(bounds)
}

pub(super) fn profile_column<C, F>(
    column: &Column,
    row_count: usize,
    is_cancelled: &C,
    mut report: F,
) -> Result<ColumnProfile, String>
where
    C: Fn() -> bool,
    F: FnMut(&'static str, u8),
{
    ensure_not_cancelled(is_cancelled())?;
    let null_count = column.null_count();
    report("Contando valores únicos", 25);
    let unique_count = column
        .n_unique()
        .map_err(|error| format!("No se pudieron contar los valores únicos: {error}"))?
        .saturating_sub(usize::from(null_count > 0));
    let completeness_percentage = if row_count == 0 {
        100.0
    } else {
        ((row_count - null_count) as f64 / row_count as f64) * 100.0
    };

    ensure_not_cancelled(is_cancelled())?;
    report("Analizando texto", 50);
    let text_statistics = text_statistics_with_unique_count(column, Some(unique_count))?;
    ensure_not_cancelled(is_cancelled())?;
    report("Calculando estadísticas numéricas", 75);
    let numeric_statistics = numeric_statistics(column, text_statistics.as_ref())?;
    let temporal_bounds = if matches!(column.dtype(), DataType::Date | DataType::Datetime(_, _)) {
        Some(temporal_bounds_for_column(column, is_cancelled)?)
    } else {
        text_statistics
            .as_ref()
            .filter(|statistics| statistics.suggested_type == Some("date"))
            .map(|statistics| statistics.temporal_bounds.clone())
    };
    let (minimum, maximum, mean) = if column.dtype().is_float() {
        // FUN-37/38: finite values only, written as the large-file path does.
        (
            numeric_statistics
                .as_ref()
                .and_then(|statistics| statistics.minimum)
                .map(float_bound_text),
            numeric_statistics
                .as_ref()
                .and_then(|statistics| statistics.maximum)
                .map(float_bound_text),
            numeric_statistics
                .as_ref()
                .and_then(|statistics| statistics.mean),
        )
    } else if column.dtype().is_primitive_numeric() {
        let minimum = column
            .min_reduce()
            .map_err(|error| format!("No se pudo calcular el mínimo: {error}"))?
            .into_value();
        let maximum = column
            .max_reduce()
            .map_err(|error| format!("No se pudo calcular el máximo: {error}"))?
            .into_value();
        (
            preview_value(minimum),
            preview_value(maximum),
            numeric_statistics
                .as_ref()
                .and_then(|statistics| statistics.mean),
        )
    } else if let Some(bounds) = temporal_bounds.as_ref() {
        (bounds.minimum_value(), bounds.maximum_value(), None)
    } else if let Some(statistics) = numeric_statistics.as_ref() {
        (
            statistics.minimum.map(|value| value.to_string()),
            statistics.maximum.map(|value| value.to_string()),
            statistics.mean,
        )
    } else {
        (None, None, None)
    };

    Ok(ColumnProfile {
        name: column.name().to_string(),
        data_type: column.dtype().to_string(),
        null_count,
        completeness_percentage,
        unique_count,
        minimum,
        maximum,
        mean,
        empty_count: text_statistics
            .as_ref()
            .map(|statistics| statistics.empty_count),
        minimum_length: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.minimum_length),
        maximum_length: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.maximum_length),
        average_length: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.average_length),
        suggested_type: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.suggested_type)
            .map(str::to_owned),
        type_match_percentage: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.type_match_percentage),
        invalid_type_count: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.invalid_type_count),
        sentinel_count: text_statistics
            .as_ref()
            .map(|statistics| statistics.sentinel_count),
        sentinel_texts: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.sentinel_texts.clone()),
        encoding_issue_count: text_statistics
            .as_ref()
            .map(|statistics| statistics.encoding_issue_count),
        privacy_signal: privacy_signal(column.name()).map(str::to_owned),
        standard_deviation: numeric_statistics
            .as_ref()
            .and_then(|statistics| statistics.standard_deviation),
        first_quartile: numeric_statistics
            .as_ref()
            .and_then(|statistics| statistics.first_quartile),
        median: numeric_statistics
            .as_ref()
            .and_then(|statistics| statistics.median),
        third_quartile: numeric_statistics
            .as_ref()
            .and_then(|statistics| statistics.third_quartile),
        outlier_count: numeric_statistics
            .as_ref()
            .map(|statistics| statistics.outlier_count),
        histogram: numeric_statistics
            .as_ref()
            .and_then(|statistics| statistics.histogram.clone()),
        date_order: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.date_inference)
            .map(|inference| inference.order_label().to_owned()),
        date_has_time: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.date_inference)
            .map(DateInference::has_time),
        untrimmed_count: text_statistics
            .as_ref()
            .map(|statistics| statistics.untrimmed_count),
        comma_decimal_count: text_statistics
            .as_ref()
            .map(|statistics| statistics.comma_decimal_count),
        ambiguous_thousands_count: text_statistics
            .as_ref()
            .and_then(|statistics| statistics.ambiguous_thousands_count),
        written_number: text_statistics
            .as_ref()
            .filter(|_| privacy_signal(column.name()).is_none())
            .and_then(|statistics| statistics.written_number.clone()),
        value_variants: column_value_variants(column, text_statistics.as_ref(), unique_count)?,
        non_finite_count: non_finite_count(column)?,
    })
}

/// The variants of an in-memory text column, from the same exact counts the
/// large-file path keeps.
fn column_value_variants(
    column: &Column,
    statistics: Option<&TextStatistics>,
    unique_count: usize,
) -> Result<Option<Vec<ValueVariantGroup>>, String> {
    let Some(statistics) = statistics else {
        return Ok(None);
    };
    let signal = privacy_signal(column.name());
    if !may_have_variants(signal, statistics.typed_as(), unique_count) {
        return Ok(None);
    }
    let values = column
        .str()
        .map_err(|error| format!("No se pudo analizar la columna de texto: {error}"))?;
    let mut tally = GroupTally::default();
    for value in values.iter() {
        tally.observe(value);
    }
    Ok(value_variant_groups(&tally.into_counts()))
}

/// FUN-43: NaN and ±inf of a float column, which the statistics leave out.
fn non_finite_count(column: &Column) -> Result<Option<usize>, String> {
    if !column.dtype().is_float() {
        return Ok(None);
    }
    let values = column
        .cast(&DataType::Float64)
        .map_err(|error| format!("No se pudieron revisar los valores no finitos: {error}"))?;
    let count = values
        .f64()
        .map_err(|error| format!("No se pudieron revisar los valores no finitos: {error}"))?
        .iter()
        .flatten()
        .filter(|value| !value.is_finite())
        .count();
    Ok((count > 0).then_some(count))
}

/// REN-01: rows per part when a source text column is checked in parts.
const SOURCE_TEXT_PART_ROWS: usize = 8 * 1024;

pub(super) struct SourceTextAccumulator {
    empty_count: usize,
    sentinel_count: usize,
    marker_count: usize,
    encoding_issue_count: usize,
    value_count: usize,
    boolean_count: usize,
    integer_count: usize,
    decimal_count: usize,
    date_count: usize,
    temporal_bounds: TemporalBounds,
    /// The same bounds read month first, used when the column is mdy (FUN-18).
    month_first_bounds: TemporalBounds,
    total_length: usize,
    minimum_length: Option<usize>,
    maximum_length: Option<usize>,
    categorical_candidates: GroupTally,
    date_tally: DateTally,
    untrimmed_count: usize,
    comma_decimal_count: usize,
    points: PointReading,
    written: WrittenNumberTally,
    /// How many cells hold each word marker; lone ones are data (FUN-19).
    word_markers: HashMap<String, usize>,
    /// Cells per «sin dato» text, without the spaces around it.
    sentinel_texts: HashMap<String, usize>,
    /// REN-01: the last date text read and what it gave (date and month-first
    /// date). Rows sorted by time repeat a timestamp many times in a row, and
    /// reading one tries every supported format.
    last_date: Option<(String, Option<(NaiveDateTime, NaiveDateTime)>)>,
}

impl SourceTextAccumulator {
    fn new() -> Self {
        Self {
            empty_count: 0,
            sentinel_count: 0,
            marker_count: 0,
            encoding_issue_count: 0,
            value_count: 0,
            boolean_count: 0,
            integer_count: 0,
            decimal_count: 0,
            date_count: 0,
            temporal_bounds: TemporalBounds::default(),
            month_first_bounds: TemporalBounds::default(),
            total_length: 0,
            minimum_length: None,
            maximum_length: None,
            categorical_candidates: GroupTally::default(),
            date_tally: DateTally::default(),
            untrimmed_count: 0,
            comma_decimal_count: 0,
            points: PointReading::default(),
            written: WrittenNumberTally::default(),
            word_markers: HashMap::new(),
            sentinel_texts: HashMap::new(),
            last_date: None,
        }
    }

    fn update(
        &mut self,
        column: &Column,
        numeric: &mut SourceNumericAccumulator,
    ) -> Result<(), String> {
        let values = column.str().map_err(|error| {
            format!("No se pudo analizar la columna del archivo grande: {error}")
        })?;
        // REN-01: a long text column, such as a timestamp read as text, is
        // checked in consecutive parts at the same time and merged in order.
        // Group counts stay in one ordered pass beside them, because the first
        // `MAX_GROUP_CANDIDATES` distinct values decide which ones are kept,
        // and the numbers reach the numeric accumulator in row order.
        let length = values.len();
        let parts = (length / SOURCE_TEXT_PART_ROWS).clamp(1, 8);
        let part_length = length.div_ceil(parts);
        let candidates = &mut self.categorical_candidates;
        let ((), partials) = rayon::join(
            || {
                for value in values.iter() {
                    candidates.observe(value);
                }
            },
            || {
                (0..parts)
                    .into_par_iter()
                    .map(|part| {
                        let offset = part * part_length;
                        let slice = values.slice(
                            offset as i64,
                            part_length.min(length.saturating_sub(offset)),
                        );
                        let mut partial = SourceTextAccumulator::new();
                        let mut numbers = Vec::with_capacity(slice.len());
                        for value in slice.iter() {
                            partial.observe(value, &mut numbers);
                        }
                        (partial, numbers)
                    })
                    .collect::<Vec<_>>()
            },
        );
        for (partial, numbers) in partials {
            self.merge(partial);
            for number in numbers {
                numeric.push(number)?;
            }
        }
        Ok(())
    }

    /// REN-01: adds the counts of the next part of the column; group counts
    /// are kept apart, in their own ordered pass.
    fn merge(&mut self, later: SourceTextAccumulator) {
        self.empty_count += later.empty_count;
        self.sentinel_count += later.sentinel_count;
        self.marker_count += later.marker_count;
        self.encoding_issue_count += later.encoding_issue_count;
        self.value_count += later.value_count;
        self.boolean_count += later.boolean_count;
        self.integer_count += later.integer_count;
        self.decimal_count += later.decimal_count;
        self.date_count += later.date_count;
        self.temporal_bounds.merge(later.temporal_bounds);
        self.month_first_bounds.merge(later.month_first_bounds);
        self.total_length += later.total_length;
        self.minimum_length = match (self.minimum_length, later.minimum_length) {
            (Some(left), Some(right)) => Some(left.min(right)),
            (left, right) => left.or(right),
        };
        self.maximum_length = match (self.maximum_length, later.maximum_length) {
            (Some(left), Some(right)) => Some(left.max(right)),
            (left, right) => left.or(right),
        };
        self.date_tally.merge(&later.date_tally);
        self.untrimmed_count += later.untrimmed_count;
        self.comma_decimal_count += later.comma_decimal_count;
        self.points.merge(later.points);
        self.written.merge(later.written);
        for (marker, count) in later.word_markers {
            *self.word_markers.entry(marker).or_insert(0) += count;
        }
        for (text, count) in later.sentinel_texts {
            *self.sentinel_texts.entry(text).or_insert(0) += count;
        }
    }

    /// Everything but the group counts for one cell; a number read from it,
    /// if any, is left in `numbers` in row order.
    fn observe(&mut self, value: Option<&str>, numbers: &mut Vec<Option<f64>>) {
        let Some(value) = value else {
            return;
        };
        let length = text_length(value);
        let trimmed = value.trim();
        let short = trimmed.len() <= SHORT_VALUE_BYTES;
        let normalized = if short {
            normalize_text_value(trimmed, true)
        } else {
            String::new()
        };
        self.empty_count = self
            .empty_count
            .saturating_add(usize::from(trimmed.is_empty()));
        let is_sentinel = short && SENTINEL_VALUES.contains(&normalized.as_str());
        if is_sentinel && is_word_sentinel(&normalized) {
            *self.word_markers.entry(normalized.clone()).or_insert(0) += 1;
        }
        if is_sentinel {
            match self.sentinel_texts.get_mut(trimmed) {
                Some(count) => *count += 1,
                None => {
                    self.sentinel_texts.insert(trimmed.to_owned(), 1);
                }
            }
        }
        self.sentinel_count = self.sentinel_count.saturating_add(usize::from(is_sentinel));
        self.marker_count = self
            .marker_count
            .saturating_add(usize::from(is_sentinel && !trimmed.is_empty()));
        self.encoding_issue_count = self
            .encoding_issue_count
            .saturating_add(usize::from(repair_mojibake(value).is_some()));
        self.untrimmed_count = self
            .untrimmed_count
            .saturating_add(usize::from(trimmed.len() != value.len()));
        self.comma_decimal_count = self
            .comma_decimal_count
            .saturating_add(usize::from(short && is_comma_decimal_number(trimmed)));
        self.value_count = self.value_count.saturating_add(1);
        self.total_length = self.total_length.saturating_add(length);
        self.minimum_length = Some(
            self.minimum_length
                .map_or(length, |current| current.min(length)),
        );
        self.maximum_length = Some(
            self.maximum_length
                .map_or(length, |current| current.max(length)),
        );
        if trimmed.is_empty() {
            return;
        }
        if !is_sentinel {
            self.date_tally.observe(trimmed);
            self.written.observe(trimmed, 1);
        }
        self.boolean_count = self.boolean_count.saturating_add(usize::from(matches!(
            normalized.as_str(),
            "true" | "yes" | "si" | "false" | "no"
        )));
        let parsed_numeric = short.then(|| semantic_numeric_value(trimmed)).flatten();
        if short {
            self.points.observe(trimmed, 1);
        }
        self.integer_count = self.integer_count.saturating_add(usize::from(
            parsed_numeric.and_then(exact_integer).is_some(),
        ));
        self.decimal_count = self
            .decimal_count
            .saturating_add(usize::from(parsed_numeric.is_some()));
        if short && is_supported_date_candidate(trimmed) {
            let parsed = match &mut self.last_date {
                Some((text, parsed)) if text == trimmed => *parsed,
                last => {
                    let parsed =
                        quality_datetime_value(AnyValue::String(trimmed)).map(|datetime| {
                            (datetime, month_first_datetime(trimmed).unwrap_or(datetime))
                        });
                    match last {
                        Some((text, cached)) => {
                            text.clear();
                            text.push_str(trimmed);
                            *cached = parsed;
                        }
                        None => *last = Some((trimmed.to_owned(), parsed)),
                    }
                    parsed
                }
            };
            if let Some((datetime, month_first)) = parsed {
                self.date_count = self.date_count.saturating_add(1);
                self.temporal_bounds.observe_str(datetime, trimmed);
                self.month_first_bounds.observe_str(month_first, trimmed);
            }
        }
        numbers.push(parsed_numeric);
    }

    fn finish(mut self) -> (TextStatistics, HashMap<GroupKey, usize>) {
        let lone_markers = self
            .word_markers
            .values()
            .filter(|count| **count == 1)
            .count();
        // A lone word marker is data (FUN-19): a text among the numbers.
        for (marker, _) in self.word_markers.iter().filter(|(_, count)| **count == 1) {
            self.written.observe(marker, 1);
        }
        let written_number = self.written.proposal();
        self.sentinel_count -= lone_markers;
        self.marker_count -= lone_markers;
        let categorical_candidates = std::mem::take(&mut self.categorical_candidates).into_counts();
        let non_empty_count = self.value_count.saturating_sub(self.empty_count);
        let typed_count = non_empty_count.saturating_sub(self.marker_count);
        let (suggested_type, type_match_percentage, invalid_type_count) = suggest_text_type(
            typed_count,
            self.boolean_count,
            self.points.settled(self.integer_count),
            self.points.settled(self.decimal_count),
            self.date_count,
        );
        let date_inference = self.date_tally.finish();
        (
            TextStatistics {
                value_count: self.value_count,
                empty_count: self.empty_count,
                sentinel_count: self.sentinel_count,
                sentinel_texts: sentinel_text_list(self.sentinel_texts, &self.word_markers),
                encoding_issue_count: self.encoding_issue_count,
                minimum_length: self.minimum_length,
                maximum_length: self.maximum_length,
                average_length: (self.value_count > 0)
                    .then(|| self.total_length as f64 / self.value_count as f64),
                suggested_type,
                type_match_percentage,
                invalid_type_count,
                temporal_bounds: bounds_for_order(
                    self.temporal_bounds,
                    self.month_first_bounds,
                    date_inference,
                ),
                date_inference,
                untrimmed_count: self.untrimmed_count,
                comma_decimal_count: self.comma_decimal_count,
                points: self.points,
                ambiguous_thousands_count: self
                    .points
                    .ambiguous_count(self.decimal_count, typed_count)
                    .filter(|_| written_number.is_none()),
                written_number,
            },
            categorical_candidates,
        )
    }
}

/// An integer cell as `i128`, so that the bounds above 2^53 stay exact (FUN-37).
pub(super) fn exact_integer_value(value: &AnyValue<'_>) -> Option<i128> {
    Some(match *value {
        AnyValue::Int8(value) => value.into(),
        AnyValue::Int16(value) => value.into(),
        AnyValue::Int32(value) => value.into(),
        AnyValue::Int64(value) => value.into(),
        AnyValue::Int128(value) => value,
        AnyValue::UInt8(value) => value.into(),
        AnyValue::UInt16(value) => value.into(),
        AnyValue::UInt32(value) => value.into(),
        AnyValue::UInt64(value) => value.into(),
        _ => return None,
    })
}

/// A float bound written as the in-memory preview writes a Float64 (FUN-37).
pub(super) fn float_bound_text(value: f64) -> String {
    AnyValue::Float64(value).to_string()
}

pub(super) struct SourceNumericAccumulator {
    value_count: usize,
    minimum: Option<f64>,
    maximum: Option<f64>,
    mean: f64,
    m2: f64,
    runs: Option<NumericRunWriter>,
    non_finite_count: usize,
}

impl SourceNumericAccumulator {
    fn new() -> Self {
        Self {
            value_count: 0,
            minimum: None,
            maximum: None,
            mean: 0.0,
            m2: 0.0,
            runs: None,
            non_finite_count: 0,
        }
    }

    fn push(&mut self, value: Option<f64>) -> Result<(), String> {
        let Some(value) = value else {
            return Ok(());
        };
        if !value.is_finite() {
            self.non_finite_count = self.non_finite_count.saturating_add(1);
            return Ok(());
        }
        self.value_count = self.value_count.saturating_add(1);
        self.minimum = Some(self.minimum.map_or(value, |current| current.min(value)));
        self.maximum = Some(self.maximum.map_or(value, |current| current.max(value)));
        let delta = value - self.mean;
        self.mean += delta / self.value_count as f64;
        self.m2 += delta * (value - self.mean);
        if self.runs.is_none() {
            self.runs = Some(NumericRunWriter::new()?);
        }
        self.runs
            .as_mut()
            .expect("la corrida numérica debe existir")
            .push(value)
    }
}

pub(super) struct SourceColumnAccumulator {
    name: String,
    data_type: String,
    is_string: bool,
    is_primitive_numeric: bool,
    is_temporal: bool,
    null_count: usize,
    text: Option<SourceTextAccumulator>,
    numeric: SourceNumericAccumulator,
    temporal_bounds: TemporalBounds,
    /// Exact integer minimum and maximum (FUN-37).
    integer_bounds: Option<(i128, i128)>,
}

impl SourceColumnAccumulator {
    fn new(column: &Column) -> Self {
        Self {
            name: column.name().to_string(),
            data_type: column.dtype().to_string(),
            is_string: column.dtype() == &DataType::String,
            is_primitive_numeric: column.dtype().is_primitive_numeric(),
            is_temporal: matches!(column.dtype(), DataType::Date | DataType::Datetime(_, _)),
            null_count: 0,
            text: (column.dtype() == &DataType::String).then(SourceTextAccumulator::new),
            numeric: SourceNumericAccumulator::new(),
            temporal_bounds: TemporalBounds::default(),
            integer_bounds: None,
        }
    }

    fn update(&mut self, column: &Column) -> Result<(), String> {
        self.null_count = self.null_count.saturating_add(column.null_count());
        if let Some(text) = self.text.as_mut() {
            text.update(column, &mut self.numeric)?;
        } else if self.is_primitive_numeric {
            for row_index in 0..column.len() {
                let value = column.get(row_index).map_err(|error| {
                    format!("No se pudo analizar la columna numérica del archivo grande: {error}")
                })?;
                // FUN-37: integers keep their exact bounds, not an f64 copy.
                if let Some(integer) = exact_integer_value(&value) {
                    self.integer_bounds = Some(match self.integer_bounds {
                        Some((minimum, maximum)) => (minimum.min(integer), maximum.max(integer)),
                        None => (integer, integer),
                    });
                }
                self.numeric.push(numeric_value_with_non_finite(value))?;
            }
        } else if self.is_temporal {
            for row_index in 0..column.len() {
                let value = column.get(row_index).map_err(|error| {
                    format!("No se pudo analizar la columna de fecha del archivo grande: {error}")
                })?;
                if let Some(datetime) = quality_datetime_value(value.clone()) {
                    let display_value =
                        preview_value(value).unwrap_or_else(|| datetime.to_string());
                    self.temporal_bounds.observe(datetime, display_value);
                }
            }
        }
        Ok(())
    }

    fn finish(
        self,
        row_count: usize,
        unique_count: usize,
    ) -> Result<(ColumnProfile, Option<HashMap<GroupKey, usize>>), String> {
        let (text, categorical_candidates) = self
            .text
            .map(SourceTextAccumulator::finish)
            .map_or((None, None), |(text, candidates)| {
                (Some(text), Some(candidates))
            });
        let numeric_eligible = self.is_primitive_numeric
            || (self.is_string
                && text.as_ref().is_some_and(|text| {
                    // Same rule as the in-memory profile: every value is a
                    // number, «sin dato» markers aside.
                    self.numeric.value_count > 0
                        && !text.points.is_ambiguous()
                        && (self.numeric.value_count
                            == text.value_count.saturating_sub(text.empty_count)
                            || (matches!(text.suggested_type, Some("integer" | "decimal"))
                                && text.invalid_type_count == Some(0)))
                }));
        let numeric_runs = self
            .numeric
            .runs
            .map(NumericRunWriter::finish)
            .transpose()?;
        let numeric_statistics = if numeric_eligible {
            match numeric_runs.as_ref() {
                Some(runs) => source_numeric_statistics(
                    runs,
                    self.numeric.value_count,
                    self.numeric.minimum,
                    self.numeric.maximum,
                    (self.numeric.value_count > 0).then_some(self.numeric.mean),
                    self.numeric.m2,
                )?,
                None => None,
            }
        } else {
            None
        };
        let temporal_bounds = if self.is_temporal {
            Some(&self.temporal_bounds)
        } else {
            text.as_ref()
                .filter(|statistics| statistics.suggested_type == Some("date"))
                .map(|statistics| &statistics.temporal_bounds)
        };
        let (minimum, maximum, mean) = if self.is_primitive_numeric {
            let bound = |integer: Option<i128>, float: Option<f64>| {
                integer
                    .map(|value| value.to_string())
                    .or_else(|| float.map(float_bound_text))
            };
            (
                bound(
                    self.integer_bounds.map(|bounds| bounds.0),
                    self.numeric.minimum,
                ),
                bound(
                    self.integer_bounds.map(|bounds| bounds.1),
                    self.numeric.maximum,
                ),
                numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.mean),
            )
        } else if let Some(bounds) = temporal_bounds {
            (bounds.minimum_value(), bounds.maximum_value(), None)
        } else if let Some(statistics) = numeric_statistics.as_ref() {
            (
                statistics.minimum.map(|value| value.to_string()),
                statistics.maximum.map(|value| value.to_string()),
                statistics.mean,
            )
        } else {
            (None, None, None)
        };
        Ok((
            ColumnProfile {
                name: self.name.clone(),
                data_type: self.data_type,
                null_count: self.null_count,
                completeness_percentage: if row_count == 0 {
                    100.0
                } else {
                    ((row_count.saturating_sub(self.null_count)) as f64 / row_count as f64) * 100.0
                },
                unique_count,
                minimum,
                maximum,
                mean,
                empty_count: text.as_ref().map(|statistics| statistics.empty_count),
                minimum_length: text
                    .as_ref()
                    .and_then(|statistics| statistics.minimum_length),
                maximum_length: text
                    .as_ref()
                    .and_then(|statistics| statistics.maximum_length),
                average_length: text
                    .as_ref()
                    .and_then(|statistics| statistics.average_length),
                suggested_type: text
                    .as_ref()
                    .and_then(|statistics| statistics.suggested_type)
                    .map(str::to_owned),
                type_match_percentage: text
                    .as_ref()
                    .and_then(|statistics| statistics.type_match_percentage),
                invalid_type_count: text
                    .as_ref()
                    .and_then(|statistics| statistics.invalid_type_count),
                sentinel_count: text.as_ref().map(|statistics| statistics.sentinel_count),
                sentinel_texts: text
                    .as_ref()
                    .and_then(|statistics| statistics.sentinel_texts.clone()),
                encoding_issue_count: text
                    .as_ref()
                    .map(|statistics| statistics.encoding_issue_count),
                privacy_signal: privacy_signal(&self.name).map(str::to_owned),
                standard_deviation: numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.standard_deviation),
                first_quartile: numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.first_quartile),
                median: numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.median),
                third_quartile: numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.third_quartile),
                outlier_count: numeric_statistics
                    .as_ref()
                    .map(|statistics| statistics.outlier_count),
                histogram: numeric_statistics
                    .as_ref()
                    .and_then(|statistics| statistics.histogram.clone()),
                date_order: text
                    .as_ref()
                    .and_then(|statistics| statistics.date_inference)
                    .map(|inference| inference.order_label().to_owned()),
                date_has_time: text
                    .as_ref()
                    .and_then(|statistics| statistics.date_inference)
                    .map(DateInference::has_time),
                untrimmed_count: text.as_ref().map(|statistics| statistics.untrimmed_count),
                comma_decimal_count: text
                    .as_ref()
                    .map(|statistics| statistics.comma_decimal_count),
                ambiguous_thousands_count: text
                    .as_ref()
                    .and_then(|statistics| statistics.ambiguous_thousands_count),
                written_number: text
                    .as_ref()
                    .filter(|_| privacy_signal(&self.name).is_none())
                    .and_then(|statistics| statistics.written_number.clone()),
                value_variants: text
                    .as_ref()
                    .zip(categorical_candidates.as_ref())
                    .filter(|(statistics, _)| {
                        may_have_variants(
                            privacy_signal(&self.name),
                            statistics.typed_as(),
                            unique_count,
                        )
                    })
                    .and_then(|(_, counts)| value_variant_groups(counts)),
                non_finite_count: (self.numeric.non_finite_count > 0)
                    .then_some(self.numeric.non_finite_count),
            },
            categorical_candidates,
        ))
    }
}

pub(super) fn count_distinct_rows(frame: &DataFrame) -> Result<usize, String> {
    let streaming_result = frame
        .clone()
        .lazy()
        .unique(None, UniqueKeepStrategy::First)
        .select([len().alias("__distinct_rows")])
        .collect_with_engine(Engine::Streaming);

    match streaming_result {
        Ok(result) => {
            let result = result.unwrap_single();
            let value = result
                .column("__distinct_rows")
                .map_err(|error| format!("No se pudo leer el conteo de filas distintas: {error}"))?
                .get(0)
                .map_err(|error| format!("No se pudo leer el conteo de filas distintas: {error}"))?;
            match value {
                AnyValue::UInt8(value) => Ok(value.into()),
                AnyValue::UInt16(value) => Ok(value.into()),
                AnyValue::UInt32(value) => Ok(value as usize),
                AnyValue::UInt64(value) => usize::try_from(value).map_err(|_| {
                    "El conteo de filas distintas excede la capacidad local.".to_owned()
                }),
                AnyValue::UInt128(value) => usize::try_from(value).map_err(|_| {
                    "El conteo de filas distintas excede la capacidad local.".to_owned()
                }),
                _ => Err(
                    "El motor devolvió un tipo inesperado para el conteo de filas distintas."
                        .to_owned(),
                ),
            }
        }
        Err(streaming_error) => frame
            .unique::<Vec<String>, String>(None, UniqueKeepStrategy::First, None)
            .map(|distinct| distinct.height())
            .map_err(|fallback_error| {
                format!(
                    "No se pudieron detectar las filas duplicadas: {fallback_error} (streaming: {streaming_error})"
                )
            }),
    }
}

pub(super) fn quote_temporal_sql_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

/// The profile of every column, a few columns at a time (REN-01 extracted it
/// so that duplicate rows can be counted alongside).
fn profile_columns_in_parallel<F, C>(
    frame: &DataFrame,
    row_count: usize,
    report: &mut F,
    is_cancelled: &C,
) -> Result<Vec<ColumnProfile>, String>
where
    F: FnMut(&'static str, u8),
    C: Fn() -> bool + Sync,
{
    let source_columns = frame.columns();
    let mut columns = Vec::with_capacity(source_columns.len());
    if source_columns.is_empty() {
        report("Perfil completado", 100);
    } else {
        report("Analizando columnas", 40);
        let column_count = source_columns.len();
        let worker_count = std::thread::available_parallelism()
            .map(|parallelism| parallelism.get().min(6))
            .unwrap_or(2)
            .min(column_count)
            .max(1);
        let work_queue =
            std::sync::Arc::new(Mutex::new((0..column_count).collect::<VecDeque<_>>()));
        let (sender, receiver) = mpsc::channel();
        let mut profiles = (0..column_count)
            .map(|_| None)
            .collect::<Vec<Option<ColumnProfile>>>();
        let mut progress = vec![0_u16; column_count];
        let mut completed_columns = 0usize;
        let mut first_error = None;
        let mut last_percent = 40_u8;
        // COD-17: the first error stops the remaining columns.
        let failed = std::sync::atomic::AtomicBool::new(false);

        std::thread::scope(|scope| {
            for _ in 0..worker_count {
                let work_queue = std::sync::Arc::clone(&work_queue);
                let sender = sender.clone();
                let cancellation = is_cancelled;
                let failed = &failed;
                scope.spawn(move || {
                    while !failed.load(std::sync::atomic::Ordering::Relaxed) {
                        // A worker that panicked must not hide the queue from
                        // the others: a poisoned lock still holds the indexes.
                        let Some(index) = work_queue
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .pop_front()
                        else {
                            break;
                        };
                        let column = &source_columns[index];
                        let progress_sender = sender.clone();
                        let result =
                            profile_column(column, row_count, cancellation, |stage, phase| {
                                let _ = progress_sender.send(ProfileColumnEvent::Progress {
                                    index,
                                    stage,
                                    phase,
                                });
                            });
                        let _ = sender.send(ProfileColumnEvent::Completed {
                            index,
                            result: Box::new(result),
                        });
                    }
                });
            }
            drop(sender);

            while let Ok(event) = receiver.recv() {
                match event {
                    ProfileColumnEvent::Progress {
                        index,
                        stage,
                        phase,
                    } => {
                        progress[index] = progress[index].max(u16::from(phase));
                        let weighted_progress = progress
                            .iter()
                            .map(|value| usize::from(*value))
                            .sum::<usize>();
                        let percent = 40 + ((weighted_progress * 50) / (column_count * 100)) as u8;
                        last_percent = last_percent.max(percent);
                        report(stage, last_percent);
                    }
                    ProfileColumnEvent::Completed { index, result } => {
                        progress[index] = 100;
                        completed_columns += 1;
                        match *result {
                            Ok(profile) => profiles[index] = Some(profile),
                            Err(error) => {
                                failed.store(true, std::sync::atomic::Ordering::Relaxed);
                                first_error.get_or_insert(error);
                            }
                        }
                        let weighted_progress = progress
                            .iter()
                            .map(|value| usize::from(*value))
                            .sum::<usize>();
                        let percent = 40 + ((weighted_progress * 50) / (column_count * 100)) as u8;
                        last_percent = last_percent.max(percent);
                        report("Analizando columnas", last_percent);
                        if completed_columns == column_count && last_percent < 90 {
                            report("Analizando columnas", 90);
                        }
                    }
                }
            }
        });

        if let Some(error) = first_error {
            return Err(error);
        }
        columns = profiles
            .into_iter()
            .enumerate()
            .map(|(index, profile)| {
                profile.ok_or_else(|| {
                    format!(
                        "No se pudo analizar la columna «{}».",
                        source_columns[index].name()
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
    }
    Ok(columns)
}

pub(super) fn profile_dataset_with_progress<F, C>(
    frame: &DataFrame,
    mut report: F,
    is_cancelled: C,
    correlation_sample_rows: usize,
) -> Result<DatasetProfile, String>
where
    F: FnMut(&'static str, u8),
    C: Fn() -> bool + Sync,
{
    ensure_not_cancelled(is_cancelled())?;
    let row_count = frame.height();
    report("Detectando filas duplicadas", 10);
    // REN-01: duplicate rows are counted in their own thread while the
    // columns are analysed; neither depends on the other.
    let (duplicates, columns) = std::thread::scope(|scope| {
        let duplicates = scope.spawn(|| -> Result<(usize, usize), String> {
            let distinct_row_count = count_distinct_rows(frame)?;
            let duplicate_row_count = row_count.saturating_sub(distinct_row_count);
            let near_duplicate_row_count = count_normalized_duplicate_rows(
                frame,
                duplicate_row_count,
                &is_cancelled,
                &mut |_, _| {},
            )?;
            Ok((duplicate_row_count, near_duplicate_row_count))
        });
        let columns = profile_columns_in_parallel(frame, row_count, &mut report, &is_cancelled);
        let duplicates = duplicates
            .join()
            .map_err(|_| "El análisis de filas duplicadas se interrumpió.".to_owned())
            .and_then(|result| result);
        (duplicates, columns)
    });
    let columns = columns?;
    let (duplicate_row_count, near_duplicate_row_count) = duplicates?;
    let duplicate_percentage = if row_count == 0 {
        0.0
    } else {
        (duplicate_row_count as f64 / row_count as f64) * 100.0
    };
    ensure_not_cancelled(is_cancelled())?;

    // REN-01: categories, trend and correlations only read the frame and the
    // column profiles; they run at the same time instead of one after another.
    let (categorical_group_summaries, temporal_series, numeric_correlations) = if columns.is_empty()
    {
        (None, None, None)
    } else {
        report("Resumiendo categorías, tendencia y correlaciones", 93);
        let columns = &columns;
        let is_cancelled = &is_cancelled;
        let (categories, trend, correlations) = std::thread::scope(|scope| {
            let categories =
                scope.spawn(move || categorical_group_summaries(frame, columns, is_cancelled));
            let trend =
                scope.spawn(move || temporal_series_summaries(frame, columns, is_cancelled));
            let correlations =
                numeric_correlation_matrix(frame, columns, is_cancelled, correlation_sample_rows);
            let interrupted = |_| "El resumen del perfil se interrumpió.".to_owned();
            (
                categories
                    .join()
                    .map_err(interrupted)
                    .and_then(|result| result),
                trend.join().map_err(interrupted).and_then(|result| result),
                correlations,
            )
        });
        report("Analizando columnas", 100);
        (categories?, trend?, correlations?)
    };

    Ok(DatasetProfile {
        row_count,
        duplicate_row_count,
        near_duplicate_row_count,
        duplicate_percentage,
        columns,
        numeric_correlations,
        categorical_group_summaries,
        temporal_series,
        provenance: None,
        total_rows: total_rows::total_rows(frame)?,
        rules_version: Some(PROFILE_RULES_VERSION),
    })
}

pub(super) fn count_normalized_duplicate_rows<C, F>(
    frame: &DataFrame,
    exact_duplicate_row_count: usize,
    is_cancelled: &C,
    report: &mut F,
) -> Result<usize, String>
where
    C: Fn() -> bool + Sync,
    F: FnMut(&'static str, u8),
{
    if frame.height() == 0 {
        return Ok(0);
    }

    let chunk_count = frame.height().div_ceil(NORMALIZED_DUPLICATE_CHUNK_ROWS);
    let spill_directory = tempfile::tempdir().map_err(|error| {
        format!("No se pudo preparar el almacenamiento temporal para duplicados parecidos: {error}")
    })?;
    let bucket_paths = (0..NORMALIZED_DUPLICATE_BUCKETS)
        .map(|bucket| {
            spill_directory
                .path()
                .join(format!("fingerprints-{bucket:03}.bin"))
        })
        .collect::<Vec<_>>();
    let mut bucket_writers = (0..NORMALIZED_DUPLICATE_BUCKETS)
        .map(|_| None::<BufWriter<File>>)
        .collect::<Vec<_>>();
    let (progress_sender, progress_receiver) = mpsc::sync_channel(2);
    let producer_result = std::thread::scope(|scope| {
        let producer = scope.spawn(move || {
            (0..chunk_count)
                .into_par_iter()
                .try_for_each(|chunk_index| {
                    if is_cancelled() {
                        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
                    }

                    let start = chunk_index * NORMALIZED_DUPLICATE_CHUNK_ROWS;
                    let end = (start + NORMALIZED_DUPLICATE_CHUNK_ROWS).min(frame.height());
                    let fingerprints = normalized_row_fingerprints_range(
                        frame.columns(),
                        start,
                        end - start,
                        is_cancelled,
                    )?;
                    progress_sender
                        .send((chunk_index, fingerprints))
                        .map_err(|_| OPERATION_CANCELLED_MESSAGE.to_owned())
                })
        });

        let mut completed_chunks = 0_usize;
        let mut spill_error = None;
        while let Ok((_, mut partial)) = progress_receiver.recv() {
            if spill_error.is_none() && !is_cancelled() {
                for (fingerprint_index, fingerprint) in partial.drain(..).enumerate() {
                    if fingerprint_index % 4096 == 0 && is_cancelled() {
                        break;
                    }
                    let bucket = (fingerprint >> 120) as usize;
                    let writer = if let Some(writer) = bucket_writers[bucket].as_mut() {
                        writer
                    } else {
                        let file = match File::create(&bucket_paths[bucket]) {
                            Ok(file) => file,
                            Err(error) => {
                                spill_error = Some(format!(
                                    "No se pudo preparar el almacenamiento temporal para duplicados parecidos: {error}"
                                ));
                                break;
                            }
                        };
                        bucket_writers[bucket]
                            .get_or_insert_with(|| BufWriter::with_capacity(64 * 1024, file))
                    };
                    if let Err(error) = writer.write_all(&fingerprint.to_le_bytes()) {
                        spill_error = Some(format!(
                            "No se pudieron guardar las huellas temporales de duplicados parecidos: {error}"
                        ));
                        break;
                    }
                }
            }
            completed_chunks += 1;
            let percent = 15 + ((completed_chunks.saturating_mul(25) / chunk_count).min(25)) as u8;
            report("Normalizando filas parecidas", percent);
        }

        let producer_result = producer
            .join()
            .map_err(|_| "El perfilado paralelo se interrumpió inesperadamente.".to_owned())?;
        producer_result?;
        ensure_not_cancelled(is_cancelled())?;
        if let Some(error) = spill_error {
            return Err(error);
        }

        for writer in bucket_writers.iter_mut().flatten() {
            writer.flush().map_err(|error| {
                format!(
                    "No se pudieron sincronizar las huellas temporales de duplicados parecidos: {error}"
                )
            })?;
        }
        drop(bucket_writers);
        Ok(())
    });
    producer_result?;

    report("Ordenando filas parecidas", 40);
    let normalized_duplicate_row_count =
        count_normalized_duplicate_fingerprints(&bucket_paths, &is_cancelled)?;
    ensure_not_cancelled(is_cancelled())?;
    Ok(normalized_duplicate_row_count.saturating_sub(exact_duplicate_row_count))
}

pub(super) type SourceProfileColumns = (
    usize,
    usize,
    Vec<ColumnProfile>,
    Vec<Option<HashMap<GroupKey, usize>>>,
);

pub(super) fn profile_source_columns_with_keys<F, C>(
    path: &Path,
    row_count: usize,
    schema_columns: &[Column],
    is_cancelled: &C,
    mut report: F,
) -> Result<SourceProfileColumns, String>
where
    F: FnMut(&'static str, u8),
    C: Fn() -> bool + Sync,
{
    let normalized_directory = tempfile::tempdir().map_err(|error| {
        format!("No se pudo preparar el almacenamiento temporal para duplicados parecidos: {error}")
    })?;
    let mut normalized_buckets =
        FingerprintBuckets::new(normalized_directory.path(), "source-fingerprints");
    // REN-01: exact duplicates are counted from fingerprints of the same pass,
    // like the near ones, instead of a DuckDB count of distinct whole rows.
    let mut exact_buckets = FingerprintBuckets::new(normalized_directory.path(), "source-exact");
    let mut accumulators = schema_columns
        .iter()
        .map(SourceColumnAccumulator::new)
        .collect::<Vec<_>>();
    let column_names = schema_columns
        .iter()
        .map(|column| column.name().to_string())
        .collect::<Vec<_>>();

    // REN-01: DuckDB counts distinct values while the row pass runs, instead
    // of reading the whole file again after it.
    let mut distinct_count = BackgroundDistinctCount::start(path, &column_names)?;
    report("Analizando filas y columnas", 10);
    // REN-01: the next block is read while this one is analysed, and the row
    // fingerprints and the column accumulators run at the same time.
    for_each_parquet_block_prefetched(
        path,
        row_count,
        SOURCE_PROFILE_BLOCK_ROWS,
        |start, block| {
            ensure_not_cancelled(is_cancelled())?;
            let (fingerprints, updated) = rayon::join(
                || {
                    let fingerprint_columns = normalized_fingerprint_columns(block.columns())?;
                    (0..block.height())
                        .into_par_iter()
                        .map(|row_index| {
                            if row_index.is_multiple_of(LOCAL_QUERY_CANCEL_CHECK_ROWS) {
                                ensure_not_cancelled(is_cancelled())?;
                            }
                            Ok((
                                normalized_row_fingerprint(&fingerprint_columns, row_index)?,
                                exact_row_fingerprint(&fingerprint_columns, row_index)?,
                            ))
                        })
                        .collect::<Result<Vec<_>, String>>()
                },
                || {
                    accumulators
                        .par_iter_mut()
                        .zip(block.columns().par_iter())
                        .try_for_each(|(accumulator, column)| accumulator.update(column))
                },
            );
            updated?;
            for (normalized, exact) in fingerprints? {
                normalized_buckets.push(normalized)?;
                exact_buckets.push(exact)?;
            }

            // The row pass moves the bar from 10 to 84 %; 85 to 92 % are
            // the counts that follow it (REN-01).
            let processed_rows = start.saturating_add(block.height());
            let progress = processed_rows
                .saturating_mul(74)
                .checked_div(row_count)
                .unwrap_or(74);
            let percent = 10 + progress.min(74) as u8;
            report("Analizando filas y columnas", percent);
            Ok(())
        },
    )?;

    normalized_buckets.flush()?;
    exact_buckets.flush()?;
    // REN-01: the steps after the row pass say what they do, so the label
    // does not stay on «Analizando filas y columnas» for minutes.
    report("Contando filas repetidas", 85);
    let exact_duplicate_row_count =
        count_normalized_duplicate_fingerprints(&exact_buckets.paths, is_cancelled)?;
    report("Comparando filas parecidas", 86);
    let normalized_duplicate_row_count =
        count_normalized_duplicate_fingerprints(&normalized_buckets.paths, is_cancelled)?;
    report("Contando valores distintos", 87);
    let mut shown = 87_u8;
    let distinct_counts = distinct_count.finish(is_cancelled, |fraction| {
        let percent = 87 + ((fraction * 5.0) as u8).min(5);
        if percent > shown {
            shown = percent;
            report("Contando valores distintos", percent);
        }
    })?;
    let near_duplicate_row_count =
        normalized_duplicate_row_count.saturating_sub(exact_duplicate_row_count);
    if distinct_counts.len() != accumulators.len() {
        return Err("DuckDB no devolvió todos los conteos distintos del perfil.".to_owned());
    }
    let mut columns = Vec::with_capacity(schema_columns.len());
    let mut categorical_candidates = Vec::with_capacity(schema_columns.len());
    for (index, accumulator) in accumulators.into_iter().enumerate() {
        let distinct_values = distinct_counts[index];
        let (column, candidates) = accumulator.finish(row_count, distinct_values)?;
        columns.push(column);
        categorical_candidates.push(candidates);
    }

    report("Analizando columnas", 92);
    Ok((
        exact_duplicate_row_count,
        near_duplicate_row_count,
        columns,
        categorical_candidates,
    ))
}

/// Fingerprints spilled to `NORMALIZED_DUPLICATE_BUCKETS` temporary files by
/// their first byte, so each bucket can be sorted alone.
struct FingerprintBuckets {
    paths: Vec<PathBuf>,
    writers: Vec<Option<BufWriter<File>>>,
}

impl FingerprintBuckets {
    fn new(directory: &Path, prefix: &str) -> Self {
        Self {
            paths: (0..NORMALIZED_DUPLICATE_BUCKETS)
                .map(|bucket| directory.join(format!("{prefix}-{bucket:03}.bin")))
                .collect(),
            writers: (0..NORMALIZED_DUPLICATE_BUCKETS).map(|_| None).collect(),
        }
    }

    fn push(&mut self, fingerprint: u128) -> Result<(), String> {
        let bucket = (fingerprint >> 120) as usize;
        let writer = if let Some(writer) = self.writers[bucket].as_mut() {
            writer
        } else {
            let file = File::create(&self.paths[bucket]).map_err(|error| {
                format!("No se pudo preparar el almacenamiento temporal para duplicados: {error}")
            })?;
            self.writers[bucket].get_or_insert_with(|| BufWriter::with_capacity(64 * 1024, file))
        };
        writer
            .write_all(&fingerprint.to_le_bytes())
            .map_err(|error| {
                format!("No se pudieron guardar las huellas temporales de duplicados: {error}")
            })
    }

    fn flush(&mut self) -> Result<(), String> {
        for writer in self.writers.iter_mut().flatten() {
            writer.flush().map_err(|error| {
                format!("No se pudieron sincronizar las huellas temporales de duplicados: {error}")
            })?;
        }
        Ok(())
    }
}

/// REN-01: the DuckDB count of distinct values of a source profile, run on
/// its own thread beside the row pass. Waiting for it reports DuckDB's own
/// progress. If the profile stops early, the count is interrupted and waited
/// for, so the snapshot is no longer read when its temporary folder goes.
struct BackgroundDistinctCount {
    progress: crate::duckdb_query::NativeProgress,
    handle: Option<std::thread::JoinHandle<Result<Vec<usize>, String>>>,
}

impl BackgroundDistinctCount {
    fn start(path: &Path, column_names: &[String]) -> Result<Self, String> {
        let (progress, handle) =
            crate::duckdb_query::spawn_parquet_distinct_count(path, column_names)?;
        Ok(Self {
            progress,
            handle: Some(handle),
        })
    }

    /// Waits for the count, passing its progress (0.0 to 1.0) to `report`.
    fn finish<C, F>(&mut self, is_cancelled: &C, mut report: F) -> Result<Vec<usize>, String>
    where
        C: Fn() -> bool,
        F: FnMut(f64),
    {
        let handle = self
            .handle
            .take()
            .ok_or_else(|| "El conteo de valores distintos ya terminó.".to_owned())?;
        while !handle.is_finished() {
            if is_cancelled() {
                let _ = self.progress.interrupt_and_join(handle);
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            if let Some(fraction) = self.progress.fraction() {
                report(fraction);
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        handle
            .join()
            .map_err(|_| "El conteo de valores distintos se interrumpió.".to_owned())?
    }
}

impl Drop for BackgroundDistinctCount {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take() {
            let _ = self.progress.interrupt_and_join(handle);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TemporalValueAccumulator {
    row_count: usize,
    value_count: usize,
    sum: f64,
}

impl TemporalValueAccumulator {
    fn add_row(&mut self, value: AnyValue<'_>) -> Result<(), String> {
        self.row_count = self.row_count.saturating_add(1);
        if let Some(value) = quality_aggregate_numeric_value(value) {
            let sum = self.sum + value;
            if !sum.is_finite() {
                return Err("La suma temporal excede el rango numérico admitido.".to_owned());
            }
            self.sum = sum;
            self.value_count = self.value_count.saturating_add(1);
        }
        Ok(())
    }

    fn merge(&mut self, other: Self) -> Result<(), String> {
        let sum = self.sum + other.sum;
        if !sum.is_finite() {
            return Err("La suma temporal excede el rango numérico admitido.".to_owned());
        }
        self.sum = sum;
        self.row_count = self.row_count.saturating_add(other.row_count);
        self.value_count = self.value_count.saturating_add(other.value_count);
        Ok(())
    }

    fn value(self, aggregation: TemporalAggregationKind) -> Option<f64> {
        if self.value_count == 0 {
            return None;
        }
        let value = match aggregation {
            TemporalAggregationKind::Sum => self.sum,
            TemporalAggregationKind::Mean => self.sum / self.value_count as f64,
        };
        value.is_finite().then_some(value)
    }
}

pub(super) fn temporal_aggregation_bucket_label(
    key: TemporalPeriodKey,
    granularity: &str,
) -> String {
    let key = match granularity {
        "day" => key,
        "month" => TemporalPeriodKey {
            year: key.year,
            month: key.month,
            day: 1,
        },
        _ => TemporalPeriodKey {
            year: key.year,
            month: 1,
            day: 1,
        },
    };
    temporal_period_label(key, granularity)
}

pub(super) struct TemporalAggregationSummaryData {
    total_row_count: usize,
    parsed_row_count: usize,
    first: Option<TemporalPeriodKey>,
    last: Option<TemporalPeriodKey>,
    by_day: HashMap<TemporalPeriodKey, TemporalValueAccumulator>,
}

pub(super) fn temporal_aggregation_series_from_values(
    date_column: &str,
    value_column: &str,
    aggregation: TemporalAggregationKind,
    data: TemporalAggregationSummaryData,
) -> Result<TemporalAggregationSeries, String> {
    let TemporalAggregationSummaryData {
        total_row_count,
        parsed_row_count,
        first,
        last,
        by_day,
    } = data;
    let (Some(first), Some(last)) = (first, last) else {
        return Ok(TemporalAggregationSeries {
            date_column: date_column.to_owned(),
            value_column: value_column.to_owned(),
            aggregation,
            granularity: "day".to_owned(),
            periods: Vec::new(),
            parsed_row_count: 0,
            unparsed_row_count: total_row_count,
            truncated: false,
        });
    };
    let first_date = NaiveDate::from_ymd_opt(first.year, first.month, first.day)
        .ok_or_else(|| "No se pudo interpretar el inicio de la tendencia temporal.".to_owned())?;
    let last_date = NaiveDate::from_ymd_opt(last.year, last.month, last.day)
        .ok_or_else(|| "No se pudo interpretar el fin de la tendencia temporal.".to_owned())?;
    let day_span = (last_date - first_date).num_days();
    let month_span = (i64::from(last.year) - i64::from(first.year)) * 12 + i64::from(last.month)
        - i64::from(first.month);
    let granularity = if day_span <= MAX_TEMPORAL_DAY_SPAN {
        "day"
    } else if month_span <= MAX_TEMPORAL_MONTH_SPAN {
        "month"
    } else {
        "year"
    };

    let counts = by_day
        .iter()
        .map(|(key, value)| (*key, value.row_count))
        .collect::<HashMap<_, _>>();
    let mut raw_periods = temporal_periods_between(first, last, granularity, &counts);
    raw_periods.retain(|(_, count)| *count > 0 || matches!(granularity, "month" | "day"));

    let mut daily_values = by_day.into_iter().collect::<Vec<_>>();
    daily_values.sort_unstable_by_key(|(key, _)| *key);
    let mut by_period = HashMap::<String, TemporalValueAccumulator>::new();
    for (key, value) in daily_values {
        by_period
            .entry(temporal_aggregation_bucket_label(key, granularity))
            .or_default()
            .merge(value)?;
    }

    let truncated = raw_periods.len() > MAX_TEMPORAL_PERIODS;
    let mut periods = Vec::with_capacity(raw_periods.len().min(MAX_TEMPORAL_PERIODS));
    if truncated {
        let split = raw_periods.len() - (MAX_TEMPORAL_PERIODS - 1);
        let previous_row_count = raw_periods[..split]
            .iter()
            .map(|(_, row_count)| *row_count)
            .sum();
        let mut previous = TemporalValueAccumulator::default();
        for (period, _) in &raw_periods[..split] {
            if let Some(value) = by_period.get(period) {
                previous.merge(*value)?;
            }
        }
        periods.push(TemporalAggregationPeriod {
            period: "Periodos anteriores".to_owned(),
            row_count: previous_row_count,
            value_count: previous.value_count,
            value: previous.value(aggregation),
        });
        raw_periods.drain(..split);
    }
    periods.extend(raw_periods.into_iter().map(|(period, row_count)| {
        let value = by_period.get(&period).copied().unwrap_or_default();
        TemporalAggregationPeriod {
            period,
            row_count,
            value_count: value.value_count,
            value: value.value(aggregation),
        }
    }));

    Ok(TemporalAggregationSeries {
        date_column: date_column.to_owned(),
        value_column: value_column.to_owned(),
        aggregation,
        granularity: granularity.to_owned(),
        periods,
        parsed_row_count,
        unparsed_row_count: total_row_count.saturating_sub(parsed_row_count),
        truncated,
    })
}

pub(super) fn temporal_aggregation_summary<C>(
    frame: &DataFrame,
    date_column: &str,
    value_column: &str,
    aggregation: TemporalAggregationKind,
    month_first: bool,
    is_cancelled: &C,
) -> Result<TemporalAggregationSeries, String>
where
    C: Fn() -> bool + Sync,
{
    let date_values = frame.column(date_column).map_err(|_| {
        format!("La columna de fecha '{date_column}' no existe en el archivo abierto.")
    })?;
    let metric_values = frame.column(value_column).map_err(|_| {
        format!("La columna numérica '{value_column}' no existe en el archivo abierto.")
    })?;
    let mut data = TemporalAggregationSummaryData {
        total_row_count: frame.height(),
        parsed_row_count: 0,
        first: None,
        last: None,
        by_day: HashMap::new(),
    };
    for row_index in 0..frame.height() {
        if row_index % LOCAL_QUERY_CANCEL_CHECK_ROWS == 0 {
            ensure_not_cancelled(is_cancelled())?;
        }
        let date_value = date_values.get(row_index).map_err(|error| {
            format!("No se pudo leer la columna de fecha '{date_column}': {error}")
        })?;
        let Some(datetime) = ordered_datetime_value(date_value, month_first) else {
            continue;
        };
        let metric_value = metric_values.get(row_index).map_err(|error| {
            format!("No se pudo leer la columna numérica '{value_column}': {error}")
        })?;
        let key = temporal_period_key(datetime);
        data.first = Some(
            data.first
                .map_or(key, |current: TemporalPeriodKey| current.min(key)),
        );
        data.last = Some(
            data.last
                .map_or(key, |current: TemporalPeriodKey| current.max(key)),
        );
        data.by_day.entry(key).or_default().add_row(metric_value)?;
        data.parsed_row_count = data.parsed_row_count.saturating_add(1);
    }
    ensure_not_cancelled(is_cancelled())?;
    temporal_aggregation_series_from_values(date_column, value_column, aggregation, data)
}

pub(super) fn source_temporal_aggregation_summary<C>(
    path: &Path,
    total_row_count: usize,
    date_column: &str,
    value_column: &str,
    aggregation: TemporalAggregationKind,
    month_first: bool,
    is_cancelled: &C,
) -> Result<TemporalAggregationSeries, String>
where
    C: Fn() -> bool + Sync,
{
    let column_names = [date_column.to_owned(), value_column.to_owned()];
    let mut data = TemporalAggregationSummaryData {
        total_row_count,
        parsed_row_count: 0,
        first: None,
        last: None,
        by_day: HashMap::new(),
    };
    for_each_parquet_columns_block_with_size(
        path,
        total_row_count,
        &column_names,
        SOURCE_PROFILE_BLOCK_ROWS,
        |start, block| {
            let date_values = block
                .columns()
                .first()
                .ok_or_else(|| format!("No se pudo leer la columna de fecha '{date_column}'."))?;
            let metric_values = block
                .columns()
                .get(1)
                .ok_or_else(|| format!("No se pudo leer la columna numérica '{value_column}'."))?;
            for row_index in 0..block.height() {
                if (start + row_index) % LOCAL_QUERY_CANCEL_CHECK_ROWS == 0 {
                    ensure_not_cancelled(is_cancelled())?;
                }
                let date_value = date_values.get(row_index).map_err(|error| {
                    format!("No se pudo leer la columna de fecha '{date_column}': {error}")
                })?;
                let Some(datetime) = ordered_datetime_value(date_value, month_first) else {
                    continue;
                };
                let metric_value = metric_values.get(row_index).map_err(|error| {
                    format!("No se pudo leer la columna numérica '{value_column}': {error}")
                })?;
                let key = temporal_period_key(datetime);
                data.first = Some(
                    data.first
                        .map_or(key, |current: TemporalPeriodKey| current.min(key)),
                );
                data.last = Some(
                    data.last
                        .map_or(key, |current: TemporalPeriodKey| current.max(key)),
                );
                data.by_day.entry(key).or_default().add_row(metric_value)?;
                data.parsed_row_count = data.parsed_row_count.saturating_add(1);
            }
            Ok(())
        },
    )?;
    ensure_not_cancelled(is_cancelled())?;
    temporal_aggregation_series_from_values(date_column, value_column, aggregation, data)
}

pub(super) fn source_temporal_projection_snapshot<C>(
    source_path: &Path,
    source_format: crate::duckdb_query::DuckDbFileFormat,
    date_column: &str,
    value_column: &str,
    is_cancelled: C,
) -> Result<(tempfile::TempDir, PathBuf), String>
where
    C: Fn() -> bool + Send + 'static,
{
    use crate::duckdb_query::DuckDbFileFormat;
    // `source_format` is how the loaded dataset reads the file (see
    // `current_duckdb_file_source`), so a headerless CSV keeps its generated names.
    if matches!(
        source_format,
        DuckDbFileFormat::Parquet | DuckDbFileFormat::Json
    ) {
        return Err(
            "Este formato no permite ver tendencias en el tiempo con archivos grandes.".to_owned(),
        );
    }
    let directory = tempfile::tempdir()
        .map_err(|error| format!("No se pudo preparar el agregado temporal: {error}"))?;
    let snapshot = directory.path().join("temporal-aggregation.parquet");
    let projection = format!(
        "{}, {}",
        quote_temporal_sql_identifier(date_column),
        quote_temporal_sql_identifier(value_column)
    );
    crate::duckdb_query::materialize_file_to_parquet_with_projection(
        source_path,
        source_format,
        &snapshot,
        &projection,
        is_cancelled,
    )?;
    Ok((directory, snapshot))
}

/// What keeps the Parquet file of a read alive until the read ends: a folder
/// the read made, or the profile's working copy (which another profile may
/// replace in the cache meanwhile).
#[allow(dead_code)] // The variants only hold their folder; nobody reads them.
pub(super) enum WorkingCopyHold {
    Temporary(HistoryDirectory),
    Locked(HistoryDirectory),
    ProfileCopy(CachedProfileSnapshot),
}

#[cfg(test)]
pub(super) fn source_profile_snapshot(
    source_path: &Path,
    source_format: crate::duckdb_query::DuckDbFileFormat,
) -> Result<(Option<WorkingCopyHold>, PathBuf), String> {
    source_profile_snapshot_with_cancel(source_path, source_format, || false)
}

/// `source_format` is how the loaded dataset reads the file (see
/// `current_duckdb_file_source`), so the copy has the columns the dataset has.
/// AUD-034: the profile's working copy of an unchanged file is the very
/// Parquet this would write, so it is returned instead of reading the file
/// again.
pub(super) fn source_profile_snapshot_with_cancel<C>(
    source_path: &Path,
    source_format: crate::duckdb_query::DuckDbFileFormat,
    is_cancelled: C,
) -> Result<(Option<WorkingCopyHold>, PathBuf), String>
where
    C: Fn() -> bool + Clone + Send + Sync + 'static,
{
    use crate::duckdb_query::DuckDbFileFormat;
    ensure_not_cancelled(is_cancelled())?;
    match source_format {
        DuckDbFileFormat::Parquet => Ok((None, source_path.to_owned())),
        DuckDbFileFormat::Delimited { .. } | DuckDbFileFormat::DelimitedWithoutHeader { .. } => {
            if let Some(copy) = reusable_profile_copy(source_path, source_format) {
                let path = copy.to_path_buf();
                return Ok((Some(WorkingCopyHold::ProfileCopy(copy)), path));
            }
            let (directory, snapshot) = persist_delimited_comparison_source_file_with_cancel(
                source_path,
                source_format,
                is_cancelled,
            )?;
            Ok((Some(WorkingCopyHold::Temporary(directory)), snapshot))
        }
        DuckDbFileFormat::Json => {
            Err("Este formato no permite analizar un archivo grande.".to_owned())
        }
    }
}

/// REN-14: the Parquet working copy of the last large delimited file the
/// profile read. Explorar and a second profile of the same, unchanged file
/// read it instead of parsing the CSV again (2019-Oct: 55 s against 3 s).
pub(super) struct ProfileSnapshot {
    source: PathBuf,
    /// How the source was read to make the copy (delimiter and header
    /// decision). A copy only answers for that reading: this is the one place
    /// that decides it, whoever asks for the copy.
    format: crate::duckdb_query::DuckDbFileFormat,
    size: u64,
    modified: Option<SystemTime>,
    directory: std::sync::Arc<HistoryDirectory>,
    path: PathBuf,
}

/// A profile copy in use: it keeps its folder alive even if another profile
/// replaces it in the cache meanwhile, so a long read never loses its file.
pub(super) struct CachedProfileSnapshot {
    path: PathBuf,
    pub(super) _directory: std::sync::Arc<HistoryDirectory>,
}

impl std::ops::Deref for CachedProfileSnapshot {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for CachedProfileSnapshot {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

static PROFILE_SNAPSHOT: std::sync::Mutex<Vec<ProfileSnapshot>> = std::sync::Mutex::new(Vec::new());

/// The app keeps the copy of one file (it can take gigabytes of temporary
/// disk); tests profile several files at the same time.
const PROFILE_SNAPSHOT_CAPACITY: usize = if cfg!(test) { 64 } else { 1 };

fn file_modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// The working copy of `source` when the profile made one reading it with
/// `format` and the file has not changed since (same size and modification
/// time).
pub(super) fn cached_profile_snapshot(
    source: &Path,
    format: crate::duckdb_query::DuckDbFileFormat,
) -> Option<CachedProfileSnapshot> {
    use crate::crash_report::LockRecovering;
    let size = fs::metadata(source).ok()?.len();
    let modified = file_modified(source);
    find_profile_snapshot(
        &PROFILE_SNAPSHOT.lock_recovering(),
        source,
        format,
        size,
        modified,
    )
}

pub(super) fn find_profile_snapshot(
    snapshots: &[ProfileSnapshot],
    source: &Path,
    format: crate::duckdb_query::DuckDbFileFormat,
    size: u64,
    modified: Option<SystemTime>,
) -> Option<CachedProfileSnapshot> {
    snapshots
        .iter()
        .find(|snapshot| {
            snapshot.source == source
                && snapshot.format == format
                && snapshot.size == size
                && snapshot.modified == modified
                && snapshot.path.is_file()
        })
        .map(|snapshot| CachedProfileSnapshot {
            path: snapshot.path.clone(),
            _directory: std::sync::Arc::clone(&snapshot.directory),
        })
}

/// AUD-034: the profile's working copy for a read that would otherwise parse
/// the whole delimited file again (a contract check, a conflict snapshot, a
/// trend). Only a delimited reading has one; `cached_profile_snapshot` is the
/// single place that decides whether it is still valid for `source_format`.
pub(super) fn reusable_profile_copy(
    source_path: &Path,
    source_format: crate::duckdb_query::DuckDbFileFormat,
) -> Option<CachedProfileSnapshot> {
    use crate::duckdb_query::DuckDbFileFormat;
    match source_format {
        DuckDbFileFormat::Delimited { .. } | DuckDbFileFormat::DelimitedWithoutHeader { .. } => {
            cached_profile_snapshot(source_path, source_format)
        }
        DuckDbFileFormat::Parquet | DuckDbFileFormat::Json => None,
    }
}

/// Drops the cached working copy, which deletes its folder once no read
/// still uses it (AUD-010).
pub(super) fn clear_profile_snapshot() {
    use crate::crash_report::LockRecovering;
    PROFILE_SNAPSHOT.lock_recovering().clear();
}

/// Like `clear_profile_snapshot` for one source: tests share the cache and
/// run in parallel, so they cannot empty all of it.
pub(super) fn clear_profile_snapshot_of(source: &Path) {
    use crate::crash_report::LockRecovering;
    PROFILE_SNAPSHOT
        .lock_recovering()
        .retain(|snapshot| snapshot.source != source);
}

/// `format` is the reading the copy was made with. `size` and `modified` are
/// those of the source before the copy began, so a change of the file during
/// the profile fails the cache check later.
pub(super) fn remember_profile_snapshot(
    source: &Path,
    format: crate::duckdb_query::DuckDbFileFormat,
    size: u64,
    modified: Option<SystemTime>,
    directory: HistoryDirectory,
    path: PathBuf,
) {
    use crate::crash_report::LockRecovering;
    insert_profile_snapshot(
        &mut PROFILE_SNAPSHOT.lock_recovering(),
        PROFILE_SNAPSHOT_CAPACITY,
        source,
        format,
        size,
        modified,
        directory,
        path,
    );
}

/// The eviction rule over a given list, so a test can run it with the
/// production capacity (1) without touching the shared cache.
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_profile_snapshot(
    snapshots: &mut Vec<ProfileSnapshot>,
    capacity: usize,
    source: &Path,
    format: crate::duckdb_query::DuckDbFileFormat,
    size: u64,
    modified: Option<SystemTime>,
    directory: HistoryDirectory,
    path: PathBuf,
) {
    snapshots.retain(|snapshot| snapshot.source != source);
    if snapshots.len() >= capacity {
        snapshots.remove(0);
    }
    snapshots.push(ProfileSnapshot {
        source: source.to_owned(),
        format,
        size,
        modified,
        directory: std::sync::Arc::new(directory),
        path,
    });
}

/// `source_format` is how the loaded dataset reads `source_path` (from
/// `current_duckdb_file_source`), so a delimited file without a header gets
/// its generated `column_N` names in the copy too.
pub(super) fn profile_source_backed_with_progress<F, C>(
    source_path: &Path,
    source_format: crate::duckdb_query::DuckDbFileFormat,
    expected_file_size: u64,
    row_count: usize,
    mut report: F,
    is_cancelled: C,
    correlation_sample_rows: usize,
) -> Result<DatasetProfile, String>
where
    F: FnMut(&'static str, u8),
    C: Fn() -> bool + Sync,
{
    ensure_not_cancelled(is_cancelled())?;
    // Taken before the copy; see `remember_profile_snapshot`.
    let size_before_copy = fs::metadata(source_path)
        .ok()
        .map(|metadata| metadata.len());
    let modified_before_copy = file_modified(source_path);
    // REN-01: copying a large delimited file to Parquet takes a while, so
    // DuckDB's own progress of the copy moves the bar from 0 to 9 %.
    use crate::duckdb_query::DuckDbFileFormat;
    let cached = cached_profile_snapshot(source_path, source_format);
    let (snapshot_directory, snapshot_path) = match source_format {
        DuckDbFileFormat::Parquet => (None, source_path.to_owned()),
        DuckDbFileFormat::Delimited { .. } | DuckDbFileFormat::DelimitedWithoutHeader { .. }
            if cached.is_some() =>
        {
            (
                None,
                cached
                    .as_deref()
                    .expect("la copia en caché existe")
                    .to_owned(),
            )
        }
        DuckDbFileFormat::Delimited { .. } | DuckDbFileFormat::DelimitedWithoutHeader { .. } => {
            report("Preparando una copia de trabajo", 0);
            let mut shown = 0_u8;
            let (directory, snapshot) = persist_delimited_source_file_with_progress(
                source_path,
                source_format,
                &is_cancelled,
                |fraction| {
                    let percent = ((fraction * 10.0) as u8).min(9);
                    if percent > shown {
                        shown = percent;
                        report("Preparando una copia de trabajo", percent);
                    }
                },
            )?;
            (Some(directory), snapshot)
        }
        DuckDbFileFormat::Json => {
            return Err("Este formato no permite analizar un archivo grande.".to_owned())
        }
    };
    let schema = read_parquet_schema_frame(&snapshot_path)?;

    let (duplicate_row_count, near_duplicate_row_count, columns, categorical_candidates) =
        profile_source_columns_with_keys(
            &snapshot_path,
            row_count,
            schema.columns(),
            &is_cancelled,
            &mut report,
        )?;
    let duplicate_percentage = if row_count == 0 {
        0.0
    } else {
        (duplicate_row_count as f64 / row_count as f64) * 100.0
    };

    report("Resumiendo categorías", 93);
    let mut categorical = Vec::new();
    for (index, (schema_column, profile)) in schema.columns().iter().zip(&columns).enumerate() {
        if categorical.len() >= MAX_CATEGORICAL_GROUP_COLUMNS {
            break;
        }
        if schema_column.dtype() != &DataType::String
            || profile.empty_count.is_none()
            || profile.suggested_type.is_some()
            || profile.privacy_signal.is_some()
            || profile.unique_count < 2
        {
            continue;
        }
        let Some(candidates) = categorical_candidates.get(index).and_then(Option::as_ref) else {
            continue;
        };
        if let Some(summary) =
            source_categorical_group_summary(row_count, profile, candidates, &is_cancelled)?
        {
            categorical.push(summary);
        }
    }
    let categorical_group_summaries = (!categorical.is_empty()).then_some(categorical);

    // REN-01: the trend and the correlations each read the file again, so
    // they run at the same time and the bar follows the rows both have read.
    report("Resumiendo tendencia y correlaciones", 94);
    let temporal_candidates = schema
        .columns()
        .iter()
        .zip(&columns)
        .filter(|(schema_column, profile)| {
            profile.privacy_signal.is_none()
                && (matches!(
                    schema_column.dtype(),
                    DataType::Date | DataType::Datetime(_, _)
                ) || profile.suggested_type.as_deref() == Some("date"))
        })
        .map(|(_, profile)| profile)
        .collect::<Vec<_>>();
    let correlation_reads = columns
        .iter()
        .filter(|profile| profile.outlier_count.is_some())
        .take(2)
        .count()
        == 2;
    let planned_rows = row_count
        .saturating_mul(temporal_candidates.len() + usize::from(correlation_reads))
        .max(1);
    let rows_read = std::sync::atomic::AtomicUsize::new(0);
    let (temporal, numeric_correlations) = std::thread::scope(|scope| {
        let temporal = scope.spawn(|| {
            let mut temporal = Vec::new();
            for profile in &temporal_candidates {
                if temporal.len() >= MAX_TEMPORAL_COLUMNS {
                    break;
                }
                if let Some(summary) = source_temporal_series_summary(
                    &snapshot_path,
                    row_count,
                    profile,
                    &is_cancelled,
                    &rows_read,
                )? {
                    temporal.push(summary);
                }
            }
            Ok::<_, String>(temporal)
        });
        let correlations = scope.spawn(|| {
            source_numeric_correlation_matrix(
                &snapshot_path,
                row_count,
                &columns,
                &is_cancelled,
                correlation_sample_rows,
                &rows_read,
            )
        });
        let mut shown = 94_u8;
        while !(temporal.is_finished() && correlations.is_finished()) {
            let done = rows_read.load(std::sync::atomic::Ordering::Relaxed);
            let percent = 94 + ((done.saturating_mul(5) / planned_rows).min(5)) as u8;
            if percent > shown {
                shown = percent;
                report("Resumiendo tendencia y correlaciones", percent);
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let interrupted = || "El resumen de tendencia y correlaciones se interrumpió.".to_owned();
        Ok::<_, String>((
            temporal.join().map_err(|_| interrupted())??,
            correlations.join().map_err(|_| interrupted())??,
        ))
    })?;
    let temporal_series = (!temporal.is_empty()).then_some(temporal);
    report("Analizando columnas", 100);
    ensure_not_cancelled(is_cancelled())?;
    let final_size = fs::metadata(source_path)
        .map_err(|error| format!("No se pudieron verificar los datos del archivo grande: {error}"))?
        .len();
    if final_size != expected_file_size {
        return Err("El archivo grande cambió durante el perfilado.".to_owned());
    }
    if let (Some(directory), Some(size)) = (snapshot_directory, size_before_copy) {
        remember_profile_snapshot(
            source_path,
            source_format,
            size,
            modified_before_copy,
            directory,
            snapshot_path.clone(),
        );
    }
    Ok(DatasetProfile {
        row_count,
        duplicate_row_count,
        near_duplicate_row_count,
        duplicate_percentage,
        columns,
        numeric_correlations,
        categorical_group_summaries,
        temporal_series,
        provenance: None,
        total_rows: None,
        rules_version: Some(PROFILE_RULES_VERSION),
    })
}

#[cfg(test)]
pub(super) fn profile_dataset(frame: &DataFrame) -> Result<DatasetProfile, String> {
    profile_dataset_with_progress(
        frame,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
}

#[cfg(test)]
pub(super) fn profile_dataset_with_sample_rows(
    frame: &DataFrame,
    sample_rows: usize,
) -> Result<DatasetProfile, String> {
    profile_dataset_with_progress(frame, |_, _| {}, || false, sample_rows)
}

#[cfg(test)]
mod parallel_text_tally_tests {
    use super::*;

    fn summary(statistics: &TextStatistics) -> String {
        format!(
            "{} {} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {} {}",
            statistics.value_count,
            statistics.empty_count,
            statistics.sentinel_count,
            statistics.encoding_issue_count,
            statistics.minimum_length,
            statistics.maximum_length,
            statistics.average_length,
            statistics.suggested_type,
            statistics.type_match_percentage,
            statistics.invalid_type_count,
            statistics.temporal_bounds.minimum_value(),
            statistics.temporal_bounds.maximum_value(),
            statistics
                .date_inference
                .map(|inference| inference.order_label()),
            statistics.untrimmed_count,
            statistics.comma_decimal_count,
        )
    }

    #[test]
    fn a_large_distinct_column_tallied_in_parts_matches_one_pass() {
        // REN-01: the parts must add up to exactly the single pass, including
        // the bounds and the date order.
        let values = (0..250_000_u32)
            .map(|row| match row % 50 {
                0 => " 2024-02-03 10:00:00 ".to_owned(),
                1 => String::new(),
                2 => "N/A".to_owned(),
                3 => format!("Ã©{row}"),
                4 => format!("{},5", row % 97),
                _ => format!(
                    "2024-{:02}-{:02} {:02}:{:02}:{:02}",
                    row % 12 + 1,
                    row % 28 + 1,
                    row % 24,
                    row % 60,
                    row % 59
                ),
            })
            .collect::<Vec<_>>();
        let column = Column::new("momento".into(), values.clone());
        let parallel = text_statistics(&column)
            .expect("estadísticas")
            .expect("texto");

        let non_null = values.len();
        let mut one_pass = TextTally {
            date_failure_budget: Some(non_null / 10),
            ..TextTally::default()
        };
        for value in &values {
            one_pass.observe(value, 1);
        }
        assert_eq!(summary(&parallel), summary(&one_pass.finish()));
        assert_eq!(parallel.suggested_type, Some("date"));
    }

    #[test]
    fn a_source_text_block_checked_in_parts_matches_small_blocks() {
        // REN-01: one long block split in parts gives the same statistics,
        // group counts and numbers as short blocks read one part each.
        let values = (0..60_000_u32)
            .map(|row| match row % 40 {
                0 => None,
                1 => Some(String::new()),
                2 => Some("N/A".to_owned()),
                3 => Some(format!(" {},5 ", row % 97)),
                4 => Some(format!("{}", row % 1_000)),
                5 => Some(format!("grupo {}", row % 7)),
                _ => Some(format!(
                    "2019-{:02}-{:02} {:02}:{:02}:00 UTC",
                    row % 12 + 1,
                    row % 28 + 1,
                    row % 24,
                    row % 60
                )),
            })
            .collect::<Vec<_>>();
        let column = Column::new("momento".into(), values);
        let mut whole = SourceTextAccumulator::new();
        let mut whole_numeric = SourceNumericAccumulator::new();
        whole.update(&column, &mut whole_numeric).expect("bloque");
        let mut blocks = SourceTextAccumulator::new();
        let mut blocks_numeric = SourceNumericAccumulator::new();
        for offset in (0..column.len()).step_by(4_096) {
            blocks
                .update(&column.slice(offset as i64, 4_096), &mut blocks_numeric)
                .expect("bloque corto");
        }
        let (whole_text, whole_groups) = whole.finish();
        let (blocks_text, blocks_groups) = blocks.finish();
        assert_eq!(summary(&whole_text), summary(&blocks_text));
        assert_eq!(whole_groups, blocks_groups);
        assert_eq!(whole_numeric.value_count, blocks_numeric.value_count);
        assert_eq!(whole_numeric.mean, blocks_numeric.mean);
        assert_eq!(whole_numeric.m2, blocks_numeric.m2);
    }
}

#[cfg(test)]
mod sentinel_text_tests {
    use super::*;

    /// The texts listed in «Ver» add up to the count of the title, the same in
    /// memory and on disk.
    #[test]
    fn marker_texts_add_up_to_the_count_on_both_paths() {
        // «unknown» alone is data (FUN-19), so it is not listed.
        let values = ["?", " ? ", "N/A", "Unknown", "abc", "?", ""];
        let frame = df!("nota" => values).unwrap();
        let memory = profile_dataset(&frame).unwrap();
        let listed = memory.columns[0].sentinel_texts.clone().unwrap();
        let shown = listed
            .iter()
            .map(|text| (text.value.as_str(), text.cell_count))
            .collect::<Vec<_>>();
        assert_eq!(shown, vec![("?", 3), ("", 1), ("N/A", 1)]);
        assert_eq!(memory.columns[0].sentinel_count, Some(5));

        let mut accumulator = SourceColumnAccumulator::new(&frame.columns()[0]);
        accumulator.update(&frame.columns()[0]).unwrap();
        let (disk, _) = accumulator.finish(values.len(), 6).unwrap();
        assert_eq!(disk.sentinel_texts, Some(listed));
    }
}
