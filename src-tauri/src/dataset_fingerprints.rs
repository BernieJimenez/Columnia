use std::hash::Hasher;

use polars::prelude::{AnyValue, Column, DataType, StringChunked};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
use xxhash_rust::xxh3::Xxh3;

use crate::dataset::{normalize_text_value, preview_value};

pub(crate) type NormalizedRowFingerprint = u128;

pub(crate) enum NormalizedFingerprintColumn<'a> {
    String(&'a StringChunked),
    Other(&'a Column),
}

pub(crate) fn normalized_fingerprint_columns(
    columns: &[Column],
) -> Result<Vec<NormalizedFingerprintColumn<'_>>, String> {
    columns
        .iter()
        .map(|column| {
            if column.dtype() == &DataType::String {
                column
                    .str()
                    .map(NormalizedFingerprintColumn::String)
                    .map_err(|error| {
                        format!(
                            "No se pudieron normalizar las filas para detectar duplicados: {error}"
                        )
                    })
            } else {
                Ok(NormalizedFingerprintColumn::Other(column))
            }
        })
        .collect()
}

pub(crate) fn normalized_row_fingerprint(
    columns: &[NormalizedFingerprintColumn<'_>],
    row_index: usize,
) -> Result<NormalizedRowFingerprint, String> {
    let mut hasher = Xxh3::with_seed(0);

    for column in columns {
        match column {
            NormalizedFingerprintColumn::String(values) => {
                if let Some(value) = values.get(row_index) {
                    hasher.write_u8(1);
                    write_normalized_text_fingerprint(&mut hasher, value);
                } else {
                    hasher.write_u8(0);
                }
                hasher.write_u8(0xff);
            }
            NormalizedFingerprintColumn::Other(column) => {
                let value = column.get(row_index).map_err(|error| {
                    format!("No se pudieron normalizar las filas para detectar duplicados: {error}")
                })?;
                write_normalized_value_fingerprint(&mut hasher, value);
            }
        }
    }

    Ok(hasher.digest128())
}

/// Fingerprints rows `start..start + length` exactly like calling
/// [`normalized_row_fingerprint`] for each row, but walks every column once
/// with a sequential iterator and hashes each row from a reused buffer instead
/// of locating the chunk of every cell and feeding the hasher byte by byte.
pub(crate) fn normalized_row_fingerprints_range<C>(
    columns: &[Column],
    start: usize,
    length: usize,
    is_cancelled: &C,
) -> Result<Vec<NormalizedRowFingerprint>, String>
where
    C: Fn() -> bool,
{
    if length == 0 {
        return Ok(Vec::new());
    }
    let error = |error: polars::prelude::PolarsError| {
        format!("No se pudieron normalizar las filas para detectar duplicados: {error}")
    };
    let slices = columns
        .iter()
        .map(|column| column.slice(start as i64, length))
        .collect::<Vec<_>>();
    enum Cells<'a> {
        Text(Box<dyn Iterator<Item = Option<&'a str>> + 'a>),
        Other(Box<dyn Iterator<Item = AnyValue<'a>> + 'a>),
    }
    let mut cells = slices
        .iter()
        .map(|column| {
            if column.dtype() == &DataType::String {
                Ok(Cells::Text(Box::new(column.str().map_err(error)?.iter())))
            } else {
                Ok(Cells::Other(Box::new(
                    column.as_materialized_series().iter(),
                )))
            }
        })
        .collect::<Result<Vec<_>, String>>()?;

    let mut fingerprints = Vec::with_capacity(length);
    let mut row = Vec::<u8>::with_capacity(256);
    let mut display = String::new();
    for row_index in 0..length {
        if row_index % 4096 == 0 && is_cancelled() {
            return Err(crate::dataset::OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        row.clear();
        for column in &mut cells {
            match column {
                Cells::Text(values) => {
                    match values.next().flatten() {
                        Some(value) => {
                            row.push(1);
                            push_normalized_text(&mut row, value);
                        }
                        None => row.push(0),
                    }
                    row.push(0xff);
                }
                Cells::Other(values) => {
                    match values.next().unwrap_or(AnyValue::Null) {
                        AnyValue::Null => row.push(0),
                        AnyValue::String(value) => {
                            row.push(1);
                            push_normalized_text(&mut row, value);
                        }
                        AnyValue::StringOwned(value) => {
                            row.push(1);
                            push_normalized_text(&mut row, value.as_str());
                        }
                        value => {
                            use std::fmt::Write as _;
                            row.push(1);
                            display.clear();
                            let _ = write!(display, "{value}");
                            push_normalized_text(&mut row, &display);
                        }
                    }
                    row.push(0xff);
                }
            }
        }
        fingerprints.push(xxhash_rust::xxh3::xxh3_128(&row));
    }
    Ok(fingerprints)
}

/// Appends the bytes [`write_normalized_text_fingerprint`] would hash.
fn push_normalized_text(output: &mut Vec<u8>, value: &str) {
    if value.is_ascii() {
        let mut emitted = false;
        let mut pending_space = false;
        for byte in value.bytes() {
            // FUN-70: the same predicate as the Unicode branch (`\x0b` included).
            if char::from(byte).is_whitespace() {
                if emitted {
                    pending_space = true;
                }
                continue;
            }
            if pending_space {
                output.push(b' ');
                pending_space = false;
            }
            output.push(byte.to_ascii_lowercase());
            emitted = true;
        }
        return;
    }

    let mut emitted = false;
    let mut pending_space = false;
    for character in value.chars() {
        if character.is_whitespace() {
            if emitted {
                pending_space = true;
            }
            continue;
        }
        if pending_space {
            output.push(b' ');
            pending_space = false;
        }
        for lowered in character.to_lowercase() {
            for normalized in std::iter::once(lowered).nfd() {
                if is_combining_mark(normalized) {
                    continue;
                }
                let mut encoded = [0_u8; 4];
                output.extend_from_slice(normalized.encode_utf8(&mut encoded).as_bytes());
                emitted = true;
            }
        }
    }
}

fn write_normalized_text_fingerprint(hasher: &mut Xxh3, value: &str) {
    if value.is_ascii() {
        let mut emitted = false;
        let mut pending_space = false;
        for byte in value.bytes() {
            // FUN-70: the same predicate as the Unicode branch (`\x0b` included).
            if char::from(byte).is_whitespace() {
                if emitted {
                    pending_space = true;
                }
                continue;
            }
            if pending_space {
                hasher.write_u8(b' ');
                pending_space = false;
            }
            hasher.write_u8(byte.to_ascii_lowercase());
            emitted = true;
        }
        return;
    }

    let mut emitted = false;
    let mut pending_space = false;
    for character in value.chars() {
        if character.is_whitespace() {
            if emitted {
                pending_space = true;
            }
            continue;
        }

        if pending_space {
            hasher.write_u8(b' ');
            pending_space = false;
        }
        for lowered in character.to_lowercase() {
            for normalized in std::iter::once(lowered).nfd() {
                if is_combining_mark(normalized) {
                    continue;
                }
                let mut encoded = [0_u8; 4];
                hasher.write(normalized.encode_utf8(&mut encoded).as_bytes());
                emitted = true;
            }
        }
    }
}

fn write_normalized_value_fingerprint(hasher: &mut Xxh3, value: AnyValue<'_>) {
    match value {
        AnyValue::Null => hasher.write_u8(0),
        AnyValue::String(value) => {
            hasher.write_u8(1);
            write_normalized_text_fingerprint(hasher, value);
        }
        AnyValue::StringOwned(value) => {
            hasher.write_u8(1);
            write_normalized_text_fingerprint(hasher, value.as_str());
        }
        value => {
            hasher.write_u8(1);
            let display = value.to_string();
            write_normalized_text_fingerprint(hasher, &display);
        }
    }
    // A delimiter makes adjacent columns unambiguous without allocating a
    // normalized String or computing its length for every cell.
    hasher.write_u8(0xff);
}

/// REN-01: the fingerprint of one row exactly as stored: text byte for byte
/// and other values by type and full value, so only identical rows share it
/// (a collision is about 1e-24 for 42 million rows).
pub(crate) fn exact_row_fingerprint(
    columns: &[NormalizedFingerprintColumn<'_>],
    row_index: usize,
) -> Result<NormalizedRowFingerprint, String> {
    let mut hasher = Xxh3::with_seed(0);
    for column in columns {
        match column {
            NormalizedFingerprintColumn::String(values) => match values.get(row_index) {
                Some(value) => {
                    hasher.write_u8(1);
                    hasher.write_u64(value.len() as u64);
                    hasher.write(value.as_bytes());
                }
                None => hasher.write_u8(0),
            },
            NormalizedFingerprintColumn::Other(column) => {
                match column.get(row_index).map_err(|error| {
                    format!("No se pudieron comparar las filas para detectar duplicados: {error}")
                })? {
                    AnyValue::Null => hasher.write_u8(0),
                    value => write_exact_value_fingerprint(&mut hasher, &value),
                }
            }
        }
    }
    Ok(hasher.digest128())
}

/// AUD-039: native bytes with a type tag (tags are >= 2; 0 is null and 1 is
/// text in `exact_row_fingerprint`). Same equivalences as the former `Debug`
/// text: -0.0 and 0.0 differ, every NaN is one value, the same number in two
/// types differs, and durations and datetimes carry their unit (and zone). Decimals are not compiled into this build
/// (no `dtype-decimal`); nested or rare values (lists, structs, objects, half
/// floats, decimals if enabled) keep the `Debug` text.
fn write_exact_value_fingerprint(hasher: &mut Xxh3, value: &AnyValue<'_>) {
    match value {
        AnyValue::Boolean(v) => {
            hasher.write_u8(2);
            hasher.write_u8(u8::from(*v));
        }
        AnyValue::UInt8(v) => {
            hasher.write_u8(3);
            hasher.write_u8(*v);
        }
        AnyValue::UInt16(v) => {
            hasher.write_u8(4);
            hasher.write_u16(*v);
        }
        AnyValue::UInt32(v) => {
            hasher.write_u8(5);
            hasher.write_u32(*v);
        }
        AnyValue::UInt64(v) => {
            hasher.write_u8(6);
            hasher.write_u64(*v);
        }
        AnyValue::UInt128(v) => {
            hasher.write_u8(7);
            hasher.write_u128(*v);
        }
        AnyValue::Int8(v) => {
            hasher.write_u8(8);
            hasher.write_i8(*v);
        }
        AnyValue::Int16(v) => {
            hasher.write_u8(9);
            hasher.write_i16(*v);
        }
        AnyValue::Int32(v) => {
            hasher.write_u8(10);
            hasher.write_i32(*v);
        }
        AnyValue::Int64(v) => {
            hasher.write_u8(11);
            hasher.write_i64(*v);
        }
        AnyValue::Int128(v) => {
            hasher.write_u8(12);
            hasher.write_i128(*v);
        }
        AnyValue::Float32(v) => {
            hasher.write_u8(13);
            let bits = if v.is_nan() {
                f32::NAN.to_bits()
            } else {
                v.to_bits()
            };
            hasher.write_u32(bits);
        }
        AnyValue::Float64(v) => {
            hasher.write_u8(14);
            let bits = if v.is_nan() {
                f64::NAN.to_bits()
            } else {
                v.to_bits()
            };
            hasher.write_u64(bits);
        }
        AnyValue::Date(v) => {
            hasher.write_u8(15);
            hasher.write_i32(*v);
        }
        AnyValue::Time(v) => {
            hasher.write_u8(16);
            hasher.write_i64(*v);
        }
        AnyValue::Duration(v, unit) => {
            hasher.write_u8(17);
            hasher.write_u8(*unit as u8);
            hasher.write_i64(*v);
        }
        AnyValue::Datetime(v, unit, zone) => {
            write_datetime_fingerprint(hasher, *v, *unit as u8, zone.map(|zone| zone.as_str()));
        }
        AnyValue::DatetimeOwned(v, unit, zone) => {
            write_datetime_fingerprint(
                hasher,
                *v,
                *unit as u8,
                zone.as_ref().map(|zone| zone.as_str()),
            );
        }
        AnyValue::Binary(v) => write_exact_binary_fingerprint(hasher, v),
        AnyValue::BinaryOwned(v) => write_exact_binary_fingerprint(hasher, v),
        other => {
            let exact = format!("{other:?}");
            hasher.write_u8(255);
            hasher.write_u64(exact.len() as u64);
            hasher.write(exact.as_bytes());
        }
    }
}

fn write_datetime_fingerprint(hasher: &mut Xxh3, value: i64, unit: u8, zone: Option<&str>) {
    hasher.write_u8(18);
    hasher.write_u8(unit);
    hasher.write_i64(value);
    match zone {
        Some(zone) => {
            hasher.write_u8(1);
            hasher.write_u64(zone.len() as u64);
            hasher.write(zone.as_bytes());
        }
        None => hasher.write_u8(0),
    }
}

fn write_exact_binary_fingerprint(hasher: &mut Xxh3, value: &[u8]) {
    hasher.write_u8(20);
    hasher.write_u64(value.len() as u64);
    hasher.write(value);
}

pub(crate) fn row_fingerprint(
    columns: &[Column],
    row_index: usize,
    normalize_values: bool,
) -> Result<u128, String> {
    let mut hasher = Xxh3::with_seed(0);

    for column in columns {
        let value = column.get(row_index).map_err(|error| {
            format!("No se pudieron comparar las filas para detectar duplicados: {error}")
        })?;
        match value {
            AnyValue::Null => hasher.write_u8(0),
            value => {
                let display = preview_value(value).unwrap_or_default();
                let value = if normalize_values {
                    normalize_text_value(&display, true)
                } else {
                    display
                };
                hasher.write_u8(1);
                hasher.write_u64(value.len() as u64);
                hasher.write(value.as_bytes());
            }
        }
    }

    Ok(hasher.digest128())
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;

    #[test]
    fn a_vertical_tab_is_a_space_with_or_without_accents() {
        // FUN-70: the ASCII branch did not treat `\x0b` as a space.
        let frame = df!("texto" => ["a\u{b}b", "a b", "á\u{b}b", "á b"]).unwrap();
        let columns = normalized_fingerprint_columns(frame.columns()).unwrap();
        let fingerprints = (0..frame.height())
            .map(|row| normalized_row_fingerprint(&columns, row).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(fingerprints[0], fingerprints[1]);
        assert_eq!(fingerprints[2], fingerprints[3]);
        assert_eq!(
            normalized_row_fingerprints_range(frame.columns(), 0, 4, &|| false).unwrap(),
            fingerprints
        );
    }

    #[test]
    fn range_fingerprints_match_row_fingerprints_across_chunks() {
        let mut frame = df!(
            "texto" => [Some("  Ana  Pérez "), None, Some("ana pérez"), Some("JOSÉ"), Some("ǅ Ñandú")],
            "numero" => [Some(1_i64), Some(2), None, Some(1), Some(-7)],
            "decimal" => [Some(1.5_f64), None, Some(1.5), Some(0.0), Some(2.25)],
            "activo" => [Some(true), Some(false), None, Some(true), Some(false)],
        )
        .unwrap();
        let tail = frame.slice(2, 3);
        frame = frame.slice(0, 2);
        frame.vstack_mut(&tail).unwrap();
        assert!(
            frame.first_col_n_chunks() > 1,
            "la prueba necesita varios chunks"
        );

        let columns = normalized_fingerprint_columns(frame.columns()).unwrap();
        let expected = (0..frame.height())
            .map(|row| normalized_row_fingerprint(&columns, row).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            normalized_row_fingerprints_range(frame.columns(), 0, frame.height(), &|| false)
                .unwrap(),
            expected
        );
        assert_eq!(
            normalized_row_fingerprints_range(frame.columns(), 1, 3, &|| false).unwrap(),
            expected[1..4]
        );
    }

    #[test]
    fn cancellation_is_polled_once_every_4096_rows() {
        // QA-57: a mutant that polled on every row, or never, survived.
        let frame = df!("numero" => (0..8_193_i64).collect::<Vec<_>>()).unwrap();
        let polls = std::cell::Cell::new(0_usize);
        normalized_row_fingerprints_range(frame.columns(), 0, 8_193, &|| {
            polls.set(polls.get() + 1);
            false
        })
        .unwrap();
        assert_eq!(polls.get(), 3, "filas 0, 4096 y 8192");
        let error =
            normalized_row_fingerprints_range(frame.columns(), 0, 10, &|| true).unwrap_err();
        assert_eq!(error, crate::dataset::OPERATION_CANCELLED_MESSAGE);
    }

    fn exact_fingerprints(frame: &DataFrame) -> Vec<NormalizedRowFingerprint> {
        let columns = normalized_fingerprint_columns(frame.columns()).unwrap();
        (0..frame.height())
            .map(|row| exact_row_fingerprint(&columns, row).unwrap())
            .collect()
    }

    #[test]
    fn exact_fingerprint_keeps_equal_rows_together_and_types_apart() {
        // AUD-039: native bytes, same equivalences as the former Debug text.
        let frame = df!(
            "entero" => [1_i64, 1, 2, 1],
            "decimal" => [0.0_f64, 0.0, -0.0, f64::NAN],
            "flag" => [Some(true), Some(true), None, Some(false)],
        )
        .unwrap();
        let fingerprints = exact_fingerprints(&frame);
        assert_eq!(fingerprints[0], fingerprints[1]);
        assert_ne!(fingerprints[0], fingerprints[2]);
        assert_ne!(fingerprints[0], fingerprints[3]);

        let nan = df!("x" => [f64::NAN, -f64::NAN, f64::from_bits(0x7ff8_0000_0000_0001)]).unwrap();
        let nan = exact_fingerprints(&nan);
        assert_eq!(nan[0], nan[1]);
        assert_eq!(nan[0], nan[2]);
        let zero = exact_fingerprints(&df!("x" => [0.0_f64, -0.0]).unwrap());
        assert_ne!(zero[0], zero[1]);

        // The same number in two types is a different value; null is not zero.
        let ints = exact_fingerprints(&df!("x" => [Some(0_i64), None]).unwrap());
        assert_ne!(ints[0], ints[1]);
        let a = exact_fingerprints(&df!("x" => [1_i64]).unwrap());
        let b = exact_fingerprints(&df!("x" => [1_i32]).unwrap());
        let c = exact_fingerprints(&df!("x" => [1.0_f64]).unwrap());
        assert_ne!(a[0], b[0]);
        assert_ne!(a[0], c[0]);
    }

    #[test]
    fn exact_fingerprint_separates_adjacent_text_columns() {
        let frame = df!("a" => [Some("ab"), Some("a")], "b" => [Some("c"), Some("bc")]).unwrap();
        let fingerprints = exact_fingerprints(&frame);
        assert_ne!(fingerprints[0], fingerprints[1]);
    }

    fn exact_value(value: &AnyValue<'_>) -> u128 {
        let mut hasher = Xxh3::with_seed(0);
        write_exact_value_fingerprint(&mut hasher, value);
        hasher.digest128()
    }

    fn normalized_value(value: AnyValue<'_>) -> u128 {
        let mut hasher = Xxh3::with_seed(0);
        write_normalized_value_fingerprint(&mut hasher, value);
        hasher.digest128()
    }

    fn time_zone(name: &str) -> TimeZone {
        TimeZone::opt_try_new(Some(name)).unwrap().unwrap()
    }

    #[test]
    fn exact_fingerprint_separates_every_type_and_its_values() {
        // Most integer pairs differ only in their high bits, so a truncated
        // write, or two types sharing a tag, makes two entries collide.
        let nanos = TimeUnit::Nanoseconds;
        let values = [
            AnyValue::Boolean(true),
            AnyValue::Boolean(false),
            AnyValue::UInt8(1),
            AnyValue::UInt8(u8::MAX),
            AnyValue::UInt16(1),
            AnyValue::UInt16(1 + (1 << 8)),
            AnyValue::UInt32(1),
            AnyValue::UInt32(1 + (1 << 16)),
            AnyValue::UInt64(1),
            AnyValue::UInt64(1 + (1 << 32)),
            AnyValue::UInt128(1),
            AnyValue::UInt128(1 + (1 << 64)),
            AnyValue::Int8(1),
            AnyValue::Int8(-1),
            AnyValue::Int16(1),
            AnyValue::Int16(1 + (1 << 8)),
            AnyValue::Int32(1),
            AnyValue::Int32(1 + (1 << 16)),
            AnyValue::Int64(1),
            AnyValue::Int64(1 + (1 << 32)),
            AnyValue::Int128(1),
            AnyValue::Int128(1 + (1 << 64)),
            AnyValue::Float32(1.0),
            AnyValue::Float32(1.0 + f32::EPSILON),
            AnyValue::Float64(1.0),
            AnyValue::Float64(1.0 + f64::EPSILON),
            AnyValue::Date(1),
            AnyValue::Date(1 + (1 << 16)),
            AnyValue::Time(1),
            AnyValue::Time(1 + (1 << 32)),
            AnyValue::Duration(1, nanos),
            AnyValue::Duration(1 + (1 << 32), nanos),
            AnyValue::Datetime(1, nanos, None),
            AnyValue::Datetime(1 + (1 << 32), nanos, None),
            AnyValue::Binary(&[1]),
            AnyValue::Binary(&[1, 0]),
        ];
        for (index, left) in values.iter().enumerate() {
            assert_eq!(exact_value(left), exact_value(&left.clone()), "{left:?}");
            for right in &values[index + 1..] {
                assert_ne!(
                    exact_value(left),
                    exact_value(right),
                    "{left:?} y {right:?}"
                );
            }
        }
    }

    #[test]
    fn exact_fingerprint_treats_every_f32_nan_as_one_value() {
        let nan = exact_value(&AnyValue::Float32(f32::NAN));
        assert_eq!(nan, exact_value(&AnyValue::Float32(-f32::NAN)));
        assert_eq!(
            nan,
            exact_value(&AnyValue::Float32(f32::from_bits(0x7fc0_0001)))
        );
        assert_ne!(
            exact_value(&AnyValue::Float32(0.0)),
            exact_value(&AnyValue::Float32(-0.0))
        );
    }

    #[test]
    fn exact_fingerprint_keeps_the_unit_and_zone_of_dates() {
        let (utc, madrid) = (time_zone("UTC"), time_zone("Europe/Madrid"));
        let (milli, micro) = (TimeUnit::Milliseconds, TimeUnit::Microseconds);
        let distinct = [
            AnyValue::Datetime(5, milli, None),
            AnyValue::Datetime(5, micro, None),
            AnyValue::Datetime(5, milli, Some(&utc)),
            AnyValue::Datetime(5, milli, Some(&madrid)),
        ]
        .map(|value| exact_value(&value));
        for (index, left) in distinct.iter().enumerate() {
            assert!(!distinct[index + 1..].contains(left), "fecha {index}");
        }
        assert_ne!(
            exact_value(&AnyValue::Duration(5, milli)),
            exact_value(&AnyValue::Duration(5, micro))
        );

        // Owned and borrowed values are the same value.
        assert_eq!(
            exact_value(&AnyValue::DatetimeOwned(5, milli, None)),
            distinct[0]
        );
        assert_eq!(
            exact_value(&AnyValue::DatetimeOwned(
                5,
                milli,
                Some(std::sync::Arc::new(madrid.clone()))
            )),
            distinct[3]
        );
        assert_eq!(
            exact_value(&AnyValue::BinaryOwned(vec![1, 2])),
            exact_value(&AnyValue::Binary(&[1, 2]))
        );
    }

    #[test]
    fn exact_fingerprint_compares_lists_by_content() {
        let list = |values: &[i64]| exact_value(&AnyValue::List(Series::new("x".into(), values)));
        assert_eq!(list(&[1, 2]), list(&[1, 2]));
        assert_ne!(list(&[1, 2]), list(&[2, 1]));
    }

    #[test]
    fn normalized_values_ignore_case_accents_and_ownership() {
        let expected = normalized_value(AnyValue::String("ana perez"));
        assert_eq!(
            normalized_value(AnyValue::StringOwned("  ANA  Pérez ".into())),
            expected
        );
        assert_ne!(normalized_value(AnyValue::Null), expected);
        // Without a string column, a number reads like its text.
        assert_eq!(
            normalized_value(AnyValue::Int64(12)),
            normalized_value(AnyValue::String("12"))
        );
    }

    #[test]
    fn a_row_outside_the_table_is_an_error_and_an_empty_range_is_not() {
        let frame = df!("numero" => [1_i64]).unwrap();
        let columns = normalized_fingerprint_columns(frame.columns()).unwrap();
        for error in [
            normalized_row_fingerprint(&columns, 1).unwrap_err(),
            exact_row_fingerprint(&columns, 1).unwrap_err(),
            row_fingerprint(frame.columns(), 1, false).unwrap_err(),
        ] {
            assert!(error.contains("para detectar duplicados"), "{error}");
        }
        // An empty range does not even ask whether it was cancelled.
        assert!(
            normalized_row_fingerprints_range(frame.columns(), 0, 0, &|| true)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    #[ignore = "medición manual: cargo test --lib exact_fingerprint_speed -- --ignored --nocapture"]
    fn exact_fingerprint_speed() {
        let rows = 2_000_000_i64;
        let frame = df!(
            "a" => (0..rows).collect::<Vec<_>>(),
            "b" => (0..rows).map(|v| v as f64 * 0.5).collect::<Vec<_>>(),
        )
        .unwrap();
        let columns = normalized_fingerprint_columns(frame.columns()).unwrap();
        let start = std::time::Instant::now();
        let mut acc = 0_u128;
        for row in 0..frame.height() {
            acc ^= exact_row_fingerprint(&columns, row).unwrap();
        }
        println!("{rows} filas: {:?} ({acc})", start.elapsed());
    }
}
