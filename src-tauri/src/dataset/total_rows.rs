//! Rows that add up the ones above («TOTAL», «Subtotal marzo»). A bank or an
//! accounting export ends with them, and read as one more record they double
//! every figure.

use super::*;

/// More labels than this are a category of the data, not its totals.
const MAX_TOTAL_ROWS: usize = 200;
/// Words that may follow the label: «Total general», «Subtotal marzo 2025».
const MAX_LABEL_WORDS: usize = 4;

/// What the proposal says of them.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TotalRows {
    pub(super) count: usize,
    /// Every one is exactly the sum of rows above it, so nothing is lost.
    pub(super) exact: bool,
}

fn is_total_label(text: &str) -> bool {
    let plain = strip_latin_accents(text.trim()).to_lowercase();
    let words = plain
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    let labels = [
        "total",
        "totales",
        "subtotal",
        "subtotales",
        "suma",
        "sumas",
    ];
    let label = match words.as_slice() {
        ["gran" | "grand", label, ..] | [label, ..] => label,
        [] => return false,
    };
    labels.contains(label) && words.len() <= MAX_LABEL_WORDS
}

/// The rows, in order, and whether each one adds up.
fn find_total_rows(frame: &DataFrame) -> Result<Option<(Vec<usize>, bool)>, String> {
    let mut rows = std::collections::BTreeSet::new();
    let mut labelled = HashSet::new();
    let texts = frame
        .columns()
        .iter()
        .filter(|column| column.dtype() == &DataType::String && column.name() != "_cambios")
        .collect::<Vec<_>>();
    for column in &texts {
        let values = column
            .str()
            .map_err(|error| format!("No se pudieron revisar los totales: {error}"))?;
        for (row, value) in values.iter().enumerate() {
            let Some(value) = value.filter(|value| value.len() <= 80) else {
                continue;
            };
            // Almost no value starts like a label: the rest is not looked at.
            let first = value.trim_start().bytes().next().unwrap_or(b' ');
            if matches!(first.to_ascii_lowercase(), b't' | b's' | b'g') && is_total_label(value) {
                rows.insert(row);
                labelled.insert(column.name().to_string());
                if rows.len() > MAX_TOTAL_ROWS {
                    return Ok(None);
                }
            }
        }
    }
    if rows.is_empty() || rows.len() * 2 > frame.height() {
        return Ok(None);
    }
    // The amounts of the file may still be text («1.234,50 €»).
    let amounts = texts
        .iter()
        .map(|column| column.name().to_string())
        .filter(|name| !labelled.contains(name))
        .collect::<Vec<_>>();
    let typed = cast_number_columns(frame, &amounts, &[])?.frame;
    let mut numbers = Vec::new();
    let mut others = Vec::new();
    for column in typed.columns() {
        if column.dtype().is_primitive_numeric() {
            let column = column
                .cast(&DataType::Float64)
                .map_err(|error| format!("No se pudieron revisar los totales: {error}"))?;
            let values = column
                .f64()
                .map_err(|error| format!("No se pudieron revisar los totales: {error}"))?;
            numbers.push(values.iter().collect::<Vec<_>>());
        } else if column.name() != "_cambios" {
            others.push(column);
        }
    }
    // Besides the label and the figures, a total has nothing else to say.
    rows.retain(|row| {
        numbers.iter().any(|values| values[*row].is_some())
            && others.iter().all(|column| {
                column
                    .get(*row)
                    .ok()
                    .and_then(preview_value)
                    .is_none_or(|value| value.trim().is_empty() || is_total_label(&value))
            })
    });
    if rows.is_empty() {
        return Ok(None);
    }
    let near = |left: f64, right: f64| (left - right).abs() <= 0.01 + right.abs() * 1e-9;
    let mut adds_up = HashMap::<usize, bool>::new();
    for values in &numbers {
        let (mut all, mut block, mut above, mut last) = (0.0, 0.0, 0_usize, None);
        for (row, value) in values.iter().enumerate() {
            if !rows.contains(&row) {
                if let Some(value) = value {
                    all += value;
                    block += value;
                    above += 1;
                    last = Some(*value);
                }
                continue;
            }
            if let Some(total) = value {
                let sums = above >= 2 && (near(*total, block) || near(*total, all));
                // A running balance repeats its last value instead.
                let balance = last.is_some_and(|last| near(*total, last));
                let known = adds_up.entry(row).or_insert(false);
                if sums {
                    *known = true;
                } else if !balance {
                    return Ok(Some((rows.into_iter().collect(), false)));
                }
            }
            block = 0.0;
        }
    }
    let exact = rows.iter().all(|row| adds_up.get(row) == Some(&true));
    Ok(Some((rows.into_iter().collect(), exact)))
}

pub(super) fn total_rows(frame: &DataFrame) -> Result<Option<TotalRows>, String> {
    Ok(find_total_rows(frame)?.map(|(rows, exact)| TotalRows {
        count: rows.len(),
        exact,
    }))
}

/// The frame without them and the rows it keeps. They are looked for again:
/// the data may have changed since the proposal.
fn split_total_rows(frame: &DataFrame) -> Result<Option<(DataFrame, Vec<usize>)>, String> {
    let Some((rows, _)) = find_total_rows(frame)? else {
        return Ok(None);
    };
    let mut keep = vec![true; frame.height()];
    for row in &rows {
        keep[*row] = false;
    }
    let cleaned = frame
        .filter(&BooleanChunked::from_slice("no_total".into(), &keep))
        .map_err(|error| format!("No se pudieron quitar las filas de total: {error}"))?;
    let kept = (0..keep.len()).filter(|row| keep[*row]).collect();
    Ok(Some((cleaned, kept)))
}

pub(super) fn remove_total_rows_from_frame(
    frame: &DataFrame,
) -> Result<(DataFrame, usize), String> {
    Ok(split_total_rows(frame)?.map_or_else(
        || (frame.clone(), 0),
        |(cleaned, kept)| {
            let removed = frame.height() - kept.len();
            (cleaned, removed)
        },
    ))
}

/// The simulation of a plan as «Aplicar» runs it: on the data without their
/// totals, which would change a median. The rows it reports are still the ones
/// of `frame`.
pub(super) fn plan_without_totals(
    frame: &DataFrame,
    plan: impl FnOnce(&DataFrame) -> Result<SafeCorrectionPlanFrame, String>,
) -> Result<SafeCorrectionPlanFrame, String> {
    let Some((cleaned, kept)) = split_total_rows(frame)? else {
        return plan(frame);
    };
    let mut plan = plan(&cleaned)?;
    let mut changed_rows = vec![false; frame.height()];
    for (row, changed) in kept.iter().zip(&plan.changed_rows) {
        changed_rows[*row] = *changed;
    }
    plan.changed_rows = changed_rows;
    for row in &mut plan.kept_rows {
        *row = kept[*row];
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(frame: &DataFrame) -> Option<(usize, bool)> {
        total_rows(frame)
            .unwrap()
            .map(|totals| (totals.count, totals.exact))
    }

    #[test]
    fn totals_that_add_up_are_found_in_text_and_in_numbers() {
        // Two months with their subtotal, the total, and a running balance.
        let concept = [
            "Renta",
            "Luz",
            "Subtotal marzo",
            "Agua",
            "Gas",
            "Subtotal abril",
            "TOTAL:",
        ];
        let written = [
            "-100,00 €",
            "-20,50 €",
            "-120,50 €",
            "-30,00 €",
            "-9,50 €",
            "-39,50 €",
            "-160,00 €",
        ];
        let balance = [900.0, 879.5, 879.5, 849.5, 840.0, 840.0, 840.0];
        let frame = df!("Concepto" => concept, "Importe" => written, "Saldo" => balance).unwrap();
        assert_eq!(found(&frame), Some((3, true)));
        let (clean, removed) = remove_total_rows_from_frame(&frame).unwrap();
        assert_eq!((clean.height(), removed), (4, 3));
        assert_eq!(found(&clean), None);
    }

    #[test]
    fn the_preview_fills_without_counting_the_total() {
        // Counted as rows, the totals gave a median of 14 and two gaps more.
        let frame = df!(
            "Concepto" => ["Renta", "Luz", "Subtotal", "Agua", "Gas", "Seguro", "Total"],
            "Importe" => [Some(10.0), Some(20.0), Some(30.0), Some(12.0), Some(14.0), None, Some(56.0)],
            "Unidades" => [Some(1_i64), Some(2), None, Some(3), Some(3), Some(4), None],
        )
        .unwrap();
        assert_eq!(found(&frame), Some((2, true)));
        let fill = ["Importe".to_owned(), "Unidades".to_owned()];
        let simulate = |frame: &DataFrame| {
            safe_corrected_plan_frame(
                frame,
                false,
                false,
                false,
                false,
                true,
                Some(&fill),
                None,
                None,
                &[],
                &[],
            )
        };
        let preview = plan_without_totals(&frame, simulate).unwrap();
        let applied = simulate(&remove_total_rows_from_frame(&frame).unwrap().0).unwrap();
        assert!(preview.frame.equals_missing(&applied.frame));
        assert_eq!(preview.imputed_cell_count, 1);
        assert_eq!(preview.imputations[0].value, "12");
        // The rows keep the number they have in the data.
        assert_eq!(preview.kept_rows, [0, 1, 3, 4, 5]);
        let sample = correction_sample(&frame, &preview, 1).unwrap();
        assert_eq!(sample.rows[0].row_number, 6);
        assert_eq!(sample.rows[0].before[0].as_deref(), Some("Seguro"));
    }

    #[test]
    fn a_total_that_does_not_add_up_is_only_suggested() {
        let frame = df!(
            "Concepto" => ["Renta", "Luz", "Agua", "Total"],
            "Importe" => [100.0, 20.0, 5.0, 999.0],
        )
        .unwrap();
        assert_eq!(found(&frame), Some((1, false)));
    }

    #[test]
    fn words_that_look_like_a_total_are_left_alone() {
        // A product, an insurance and a state called so carry their own data.
        let frame = df!(
            "Producto" => ["Total Protección", "Suma y sigue", "Pan", "Total"],
            "Tienda" => ["Norte", "Sur", "Norte", "Sur"],
            "Importe" => [10.0, 20.0, 5.0, 35.0],
        )
        .unwrap();
        assert_eq!(found(&frame), None);
        let every = df!(
            "Tipo" => ["total", "parcial", "total", "total"],
            "Importe" => [1.0, 2.0, 3.0, 4.0],
        )
        .unwrap();
        assert_eq!(found(&every), None);
        for (text, is_label) in [
            ("TOTAL", true),
            ("Total general:", true),
            ("  Subtotal marzo 2025", true),
            ("Gran total", true),
            ("Totalizador", false),
            ("Seguro a todo riesgo total", false),
            ("Total de ventas de la tienda", false),
        ] {
            assert_eq!(is_total_label(text), is_label, "{text}");
        }
    }
}
