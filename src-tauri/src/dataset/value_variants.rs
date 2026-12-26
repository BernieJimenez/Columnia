use super::categorical_profile::GroupKey;
use super::*;

/// Past this many different values a column is not a list of categories.
const MAX_VARIANT_VALUES: usize = 2_000;

/// One value and every other way the column writes it («medellin», «MEDELLÍN»).
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueVariantGroup {
    /// The most repeated form, the one the others would become.
    pub(super) value: String,
    pub(super) variants: Vec<ValueVariant>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueVariant {
    /// As written, without the spaces around it.
    pub(super) value: String,
    pub(super) cell_count: usize,
}

/// The exact replacements the person accepted in one column.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueMerge {
    pub(super) column: String,
    pub(super) replacements: Vec<ValueReplacement>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ValueReplacement {
    pub(super) from: String,
    pub(super) to: String,
}

/// Two values with the same key differ only in capitals, accents or inner
/// spaces. «ñ» is a letter of its own («año» is not «ano»), and marks on
/// letters outside the Latin alphabet stay («й» is not «и»).
fn variant_key(value: &str) -> String {
    let lowered = value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let mut key = String::with_capacity(lowered.len());
    let mut base = None;
    for character in lowered.nfd() {
        if is_combining_mark(character) {
            let accent = match base {
                Some('n') => character != '\u{303}',
                Some(letter) => char::is_ascii_alphabetic(&letter),
                None => false,
            };
            if !accent {
                key.push(character);
            }
        } else {
            base = Some(character);
            key.push(character);
        }
    }
    key
}

/// Which form of a tie reads best: with its accents, then «Medellín» before
/// «MEDELLÍN» or «medellín».
fn form_quality(value: &str) -> (usize, bool) {
    let accents = value.nfd().filter(|c| is_combining_mark(*c)).count();
    let mixed = value.chars().any(char::is_lowercase) && value.chars().any(char::is_uppercase);
    (accents, mixed)
}

/// Whether a text column can hold variants worth proposing. Personal data,
/// keys, numbers and dates are left alone.
pub(super) fn may_have_variants(
    privacy_signal: Option<&str>,
    suggested_type: Option<&str>,
    unique_count: usize,
) -> bool {
    privacy_signal.is_none()
        && matches!(suggested_type, None | Some("boolean"))
        && (2..=MAX_VARIANT_VALUES).contains(&unique_count)
}

/// The groups of values written in more than one way, the largest first.
/// `None` when there are none.
pub(super) fn value_variant_groups(
    counts: &HashMap<GroupKey, usize>,
) -> Option<Vec<ValueVariantGroup>> {
    let mut forms = HashMap::<String, Vec<(&str, usize)>>::new();
    for (key, count) in counts {
        let GroupKey::Value(value) = key else {
            continue;
        };
        // «N/A» and «n/a» are gaps, which another correction handles.
        if SENTINEL_VALUES.contains(&normalize_text_value(value, true).as_str()) {
            continue;
        }
        forms
            .entry(variant_key(value))
            .or_default()
            .push((value, *count));
    }
    let mut groups = forms
        .into_values()
        .filter(|forms| forms.len() > 1)
        .map(|mut forms| {
            forms.sort_by(|(left, left_count), (right, right_count)| {
                right_count
                    .cmp(left_count)
                    .then_with(|| form_quality(right).cmp(&form_quality(left)))
                    .then_with(|| left.cmp(right))
            });
            let mut forms = forms.into_iter();
            let value = forms.next().map_or("", |(value, _)| value).to_owned();
            ValueVariantGroup {
                value,
                variants: forms
                    .map(|(value, cell_count)| ValueVariant {
                        value: value.to_owned(),
                        cell_count,
                    })
                    .collect(),
            }
        })
        .collect::<Vec<_>>();
    let cells = |group: &ValueVariantGroup| {
        group
            .variants
            .iter()
            .map(|variant| variant.cell_count)
            .sum::<usize>()
    };
    groups.sort_by(|left, right| {
        cells(right)
            .cmp(&cells(left))
            .then_with(|| left.value.cmp(&right.value))
    });
    (!groups.is_empty()).then_some(groups)
}

/// Rewrites the listed values, compared without the spaces around them, and
/// flags the rows it changes. Returns the frame and how many cells changed.
pub(super) fn merge_values_in_frame(
    frame: &DataFrame,
    merges: &[ValueMerge],
    changed_rows: &mut [bool],
) -> Result<(DataFrame, usize), String> {
    let mut merged = frame.clone();
    let mut merged_cell_count = 0;
    for merge in mergeable(frame, merges) {
        let name = merge.column.as_str();
        let failed = |error: PolarsError| format!("No se pudo unificar '{name}': {error}");
        let replacements = merge
            .replacements
            .iter()
            .map(|replacement| (replacement.from.as_str(), replacement.to.as_str()))
            .collect::<HashMap<_, _>>();
        let column = merged.column(name).map_err(failed)?.clone();
        let values = column
            .str()
            .map_err(failed)?
            .iter()
            .enumerate()
            .map(|(row, value)| {
                let value = value?;
                match replacements.get(value.trim()) {
                    Some(to) if *to != value => {
                        merged_cell_count += 1;
                        changed_rows[row] = true;
                        Some(*to)
                    }
                    _ => Some(value),
                }
            })
            .collect::<Vec<_>>();
        merged
            .replace(name, Column::new(name.into(), values))
            .map_err(failed)?;
    }
    Ok((merged, merged_cell_count))
}

/// The merges that apply: text columns of the dataset, with something to do.
pub(super) fn mergeable<'a>(
    frame: &'a DataFrame,
    merges: &'a [ValueMerge],
) -> impl Iterator<Item = &'a ValueMerge> {
    merges.iter().filter(|merge| {
        !merge.replacements.is_empty()
            && merge.column != "_cambios"
            && frame
                .column(&merge.column)
                .is_ok_and(|column| column.dtype() == &DataType::String)
    })
}

/// The same rewrite for DuckDB over `expression`, for files kept on disk.
/// Two parallel lists instead of a long `CASE`, as with the «sin dato» markers.
pub(super) fn merge_values_expression(expression: &str, merge: &ValueMerge) -> String {
    let list = |value: fn(&ValueReplacement) -> &String| {
        merge
            .replacements
            .iter()
            .map(|replacement| duckdb_string_literal(value(replacement)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let trimmed = crate::duckdb_query::trimmed_text_sql(expression);
    format!(
        "COALESCE(([{}])[list_position([{}], {trimmed})], {expression})",
        list(|replacement| &replacement.to),
        list(|replacement| &replacement.from),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(values: &[(&str, usize)]) -> Vec<(String, Vec<String>)> {
        let counts = values
            .iter()
            .map(|(value, count)| (GroupKey::Value((*value).to_owned()), *count))
            .collect();
        value_variant_groups(&counts)
            .unwrap_or_default()
            .into_iter()
            .map(|group| {
                let variants = group.variants.into_iter().map(|variant| variant.value);
                (group.value, variants.collect())
            })
            .collect()
    }

    #[test]
    fn groups_capitals_accents_and_inner_spaces_under_the_most_repeated_form() {
        assert_eq!(
            groups(&[
                ("medellin", 3),
                ("Medellín", 9),
                ("MEDELLÍN", 5),
                ("Santa  Marta", 1),
                ("Santa Marta", 4),
                ("Cali", 7),
            ]),
            vec![
                (
                    "Medellín".to_owned(),
                    vec!["MEDELLÍN".to_owned(), "medellin".to_owned()]
                ),
                ("Santa Marta".to_owned(), vec!["Santa  Marta".to_owned()]),
            ]
        );
    }

    #[test]
    fn a_tie_keeps_the_accented_and_capitalised_form() {
        assert_eq!(
            groups(&[("medellín", 2), ("Medellin", 2), ("Medellín", 2)])[0].0,
            "Medellín"
        );
    }

    #[test]
    fn different_words_markers_and_letters_are_never_grouped() {
        assert!(groups(&[
            ("Año", 2),
            ("Ano", 2),
            ("Medelin", 1),
            ("Medellín", 5),
            ("N/A", 3),
            ("n/a", 3),
            ("май", 1),
            ("маи", 1),
        ])
        .is_empty());
    }

    #[test]
    fn a_decomposed_letter_is_the_same_letter() {
        assert_eq!(groups(&[("Nin\u{303}o", 1), ("niño", 2)]).len(), 1);
    }
}
