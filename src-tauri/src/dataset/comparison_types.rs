//! The compared file read like the current data. Once those are clean, their
//! dates are dates and their amounts numbers, while the file of the next month
//! still has text: without this every row was a conflict and none could be
//! added.

use super::*;

/// The compared file as the comparison uses it.
#[derive(Debug)]
pub(super) struct MatchedCopy {
    /// The copy of the file, or another one next to it with the changes.
    pub(super) path: PathBuf,
    /// The rows of that copy.
    pub(super) row_count: usize,
    /// What was read otherwise than as it is written.
    pub(super) note: Option<String>,
}

/// The copy of the compared file as it was read; a matched one is next to it.
pub(super) fn original_comparison_copy(path: &Path) -> PathBuf {
    path.with_file_name("compared.parquet")
}

/// The column as `target`, only when no value changes on the way.
fn lossless_cast(column: &Column, target: &DataType) -> Option<Column> {
    let from = column.dtype();
    if from == target {
        return Some(column.clone());
    }
    let possible = (from.is_primitive_numeric() && target.is_primitive_numeric())
        || (from.is_integer() && target == &DataType::String)
        || (matches!(from, DataType::Date | DataType::Datetime(..))
            && matches!(target, DataType::Date | DataType::Datetime(..)));
    if !possible {
        return None;
    }
    let cast = column.cast(target).ok()?;
    let back = cast.cast(from).ok()?;
    back.as_materialized_series()
        .equals_missing(column.as_materialized_series())
        .then_some(cast)
}

/// A column of the compared file with the type of the current one.
struct TypedColumn {
    column: Column,
    /// Cells like «N/D», which the type cannot hold.
    emptied: usize,
    /// Both orders fitted: it was read as Spanish writes it.
    day_first: bool,
}

/// `None` when some value does not fit: it stays as it is.
fn column_as(
    frame: &DataFrame,
    name: &str,
    target: &DataType,
) -> Result<Option<TypedColumn>, String> {
    let column = frame
        .column(name)
        .map_err(|error| format!("No se pudo leer la columna '{name}': {error}"))?;
    let plain = |column| TypedColumn {
        column,
        emptied: 0,
        day_first: false,
    };
    let rows = column.len();
    if column.null_count() == rows {
        return Ok(Some(plain(Column::full_null(name.into(), rows, target))));
    }
    if column.dtype() != &DataType::String {
        return Ok(lossless_cast(column, target).map(plain));
    }
    let is_date = matches!(target, DataType::Date | DataType::Datetime(..));
    if !is_date && !target.is_primitive_numeric() {
        return Ok(None);
    }
    let (_, clean, emptied) =
        clean_text_column(frame, name.to_owned(), TextCleaningMode::Sentinels)?;
    // Under another name: Limpiar never types an identifier, but here the
    // current data already hold it as a number.
    const VALUE: &str = "valor";
    let mut text = clean.unwrap_or_else(|| column.clone());
    text.rename(VALUE.into());
    let failed = |error: PolarsError| format!("No se pudo leer la columna '{name}': {error}");
    let text = DataFrame::new(rows, vec![text]).map_err(failed)?;
    let mut day_first = false;
    let typed = if is_date {
        let mut tally = date_inference::DateTally::default();
        let values = text.column(VALUE).and_then(|column| column.str());
        for value in values.map_err(failed)?.iter().flatten() {
            tally.observe(value);
        }
        let order = match tally.finish() {
            Some(date_inference::DateInference::Single { order, .. }) => order,
            Some(date_inference::DateInference::Ambiguous { .. }) => {
                day_first = true;
                date_inference::DateOrder::Dmy
            }
            None => return Ok(None),
        };
        let plan = DateColumnPlan {
            column: VALUE.to_owned(),
            order: order.label().to_owned(),
        };
        cast_fully_dated_columns(&text, &[plan])?.0
    } else {
        cast_number_columns(&text, &[VALUE.to_owned()], &[])?.frame
    };
    let typed = typed.column(VALUE).map_err(failed)?;
    Ok(lossless_cast(typed, target).map(|mut column| {
        column.rename(name.into());
        TypedColumn {
            column,
            emptied: emptied.len(),
            day_first,
        }
    }))
}

/// The compared frame with the names, the order and the types of `current`,
/// as far as its values allow, and what to say of it.
fn match_frame(
    current: &DataFrame,
    compared: &DataFrame,
) -> Result<(DataFrame, Option<String>), String> {
    let mut matched = compared.clone();
    let failed = |error: PolarsError| format!("No se pudo igualar el archivo comparado: {error}");
    // «ID pedido» is «id_pedido» once the names were normalized.
    let (_, renames) = normalized_column_names(compared);
    for ColumnRename { from, to } in renames {
        if current.column(&from).is_err()
            && current.column(&to).is_ok()
            && matched.column(&to).is_err()
        {
            matched.rename(&from, to.into()).map_err(failed)?;
        }
    }
    // An empty column says nothing, and Limpiar takes it out of the data.
    let empty = matched
        .columns()
        .iter()
        .filter(|column| {
            current.column(column.name()).is_err() && column.null_count() == column.len()
        })
        .map(|column| column.name().to_string())
        .collect::<Vec<_>>();
    for name in &empty {
        matched.drop_in_place(name).map_err(failed)?;
    }
    let mut converted = Vec::new();
    let mut emptied = 0;
    for column in current.columns() {
        let name = column.name().as_str();
        let Ok(other) = matched.column(name) else {
            continue;
        };
        if other.dtype() == column.dtype() {
            continue;
        }
        let was_text = other.dtype() == &DataType::String && other.null_count() < other.len();
        let Some(typed) = column_as(&matched, name, column.dtype())? else {
            continue;
        };
        matched.replace(name, typed.column).map_err(failed)?;
        emptied += typed.emptied;
        if was_text {
            converted.push(format!(
                "«{name}»{}",
                if typed.day_first { " (día/mes)" } else { "" }
            ));
        }
    }
    let names = current.get_column_names();
    if matched.width() == names.len() && names.iter().all(|name| matched.column(name).is_ok()) {
        matched = matched
            .select(names.iter().map(|name| name.as_str()))
            .map_err(failed)?;
    }
    let note = (!converted.is_empty()).then(|| {
        let cells = match emptied {
            0 => String::new(),
            1 => " 1 celda como «N/D» queda vacía.".to_owned(),
            cells => format!(" {cells} celdas como «N/D» quedan vacías."),
        };
        format!("Leído como en tus datos: {}.{cells}", converted.join(", "))
    });
    Ok((matched, note))
}

/// Above this size a file with the same columns is not read just to look for
/// its totals.
const TOTALS_SEARCH_BYTES: u64 = 64 * 1024 * 1024;

/// The compared frame without the rows that add up the others, when the
/// current data have none: the «Total» of the next month is not one more sale.
/// Only when every one adds up; a doubtful one is for Limpiar to show.
fn without_totals<C>(
    current_path: &Path,
    compared: &DataFrame,
    is_cancelled: &C,
) -> Result<Option<(DataFrame, usize)>, String>
where
    C: Fn() -> bool + Sync,
{
    if !total_rows::total_rows(compared)?.is_some_and(|totals| totals.exact)
        || ensure_materialization_budget_for_path(current_path).is_err()
    {
        return Ok(None);
    }
    let current = read_parquet_frame_with_cancel(current_path, is_cancelled)?;
    if total_rows::total_rows(&current)?.is_some() {
        return Ok(None);
    }
    total_rows::remove_total_rows_from_frame(compared).map(Some)
}

/// Reads the compared copy like the current data, when something differs and
/// it fits in memory; otherwise it is compared as it is.
pub(super) fn match_comparison_copy<C>(
    current_path: &Path,
    original: &Path,
    is_cancelled: &C,
) -> Result<MatchedCopy, String>
where
    C: Fn() -> bool + Sync,
{
    let as_it_is = || -> Result<MatchedCopy, String> {
        Ok(MatchedCopy {
            path: original.to_owned(),
            row_count: parquet_row_count(original)?,
            note: None,
        })
    };
    let current = read_parquet_schema_frame(current_path)?;
    let schema = read_parquet_schema_frame(original)?;
    let small = fs::metadata(original).is_ok_and(|file| file.len() <= TOTALS_SEARCH_BYTES);
    if (current.schema() == schema.schema() && !small)
        || ensure_materialization_budget_for_path(original).is_err()
    {
        return as_it_is();
    }
    let read = read_parquet_frame_with_cancel(original, is_cancelled)?;
    let (compared, totals) = match without_totals(current_path, &read, is_cancelled)? {
        Some((frame, removed)) => (frame, removed),
        None => (read, 0),
    };
    let (matched, mut note) = match_frame(&current, &compared)?;
    ensure_not_cancelled(is_cancelled())?;
    if matched.schema() == compared.schema() && totals == 0 {
        return as_it_is();
    }
    if totals > 0 {
        let left_out = if totals == 1 {
            "Sin su fila de total, que suma las demás.".to_owned()
        } else {
            format!("Sin sus {totals} filas de total, que suman las demás.")
        };
        note = Some(note.map_or(left_out.clone(), |note| format!("{note} {left_out}")));
    }
    let (_directory, copy) = persist_comparison_snapshot_with_cancel(&matched, is_cancelled)?;
    let path = (0..)
        .map(|number: u32| original.with_file_name(format!("matched-{number}.parquet")))
        .find(|path| !path.exists())
        .unwrap_or_else(|| original.with_file_name("matched.parquet"));
    fs::rename(copy, &path)
        .map_err(|error| format!("No se pudo publicar la copia comparada: {error}"))?;
    Ok(MatchedCopy {
        path,
        row_count: matched.height(),
        note,
    })
}

/// The shared columns whose type still differs.
pub(super) fn differing_types(current: &Path, compared: &Path) -> Result<Vec<String>, String> {
    let current = read_parquet_schema_frame(current)?;
    let compared = read_parquet_schema_frame(compared)?;
    Ok(current
        .columns()
        .iter()
        .filter(|column| {
            compared
                .column(column.name())
                .is_ok_and(|other| other.dtype() != column.dtype())
        })
        .map(|column| column.name().to_string())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dates(texts: &[&str]) -> Column {
        let frame = df!("fecha" => texts).unwrap();
        let plan = DateColumnPlan {
            column: "fecha".to_owned(),
            order: "iso".to_owned(),
        };
        let (typed, _) = cast_fully_dated_columns(&frame, &[plan]).unwrap();
        typed.column("fecha").unwrap().clone()
    }

    #[test]
    fn the_file_of_the_next_month_takes_the_types_of_the_clean_data() {
        let current = DataFrame::new(
            2,
            vec![
                Column::new("id_pedido".into(), [1_i64, 2]),
                dates(&["2025-04-19", "2025-04-20"]),
                Column::new("importe".into(), [9.9, 1250.0]),
                Column::new("cantidad".into(), [1.5, 2.0]),
                Column::new("codigo".into(), ["A1", "7"]),
            ],
        )
        .unwrap();
        let compared = df!(
            "fecha" => ["19/04/2025", "21/05/2025", "N/A"],
            "ID pedido" => [1_i64, 3, 4],
            "importe" => ["9,90 €", "1.250,50 €", "-3,00 €"],
            "cantidad" => [1_i64, 2, 3],
            "codigo" => [7_i64, 8, 9],
            "notas" => [None::<&str>, None, None],
        )
        .unwrap();
        let (matched, note) = match_frame(&current, &compared).unwrap();
        assert_eq!(matched.schema(), current.schema());
        assert_eq!(
            matched.column("importe").unwrap().f64().unwrap().to_vec(),
            [Some(9.9), Some(1250.5), Some(-3.0)]
        );
        assert_eq!(matched.column("fecha").unwrap().null_count(), 1);
        assert_eq!(
            note.as_deref(),
            Some("Leído como en tus datos: «fecha», «importe». 1 celda como «N/D» queda vacía.")
        );
    }

    #[test]
    fn a_csv_can_be_combined_after_comparing_it() {
        // The size of the CSV was taken for the one of its copy, so adding its
        // rows always said that the file had changed.
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("abril.csv");
        fs::write(&path, "id;importe\n3;9,90\n4;1.250,50\n").unwrap();
        let current = df!("id" => [1_i64, 2], "importe" => [1.5, 2.5]).unwrap();
        let (_current_directory, current_path) = persist_comparison_snapshot(&current).unwrap();
        let (directory, original, row_count) =
            persist_comparison_file_with_cancel(&path, "csv", || false).unwrap();
        let matched = match_comparison_copy(&current_path, &original, &|| false).unwrap();
        assert_ne!(matched.path, original);
        assert_eq!(original_comparison_copy(&matched.path), original);
        assert!(differing_types(&current_path, &matched.path)
            .unwrap()
            .is_empty());
        let mut pending = PendingComparison {
            file_name: "abril.csv".to_owned(),
            file_size_bytes: 0,
            row_count,
            _directory: directory,
            snapshot_path: PathBuf::new(),
            key_columns: vec!["id".to_owned()],
            options: ComparisonOptions::default(),
        };
        pending.use_copy(matched.path).unwrap();
        let state = DatasetState::default();
        *state.comparison.lock_recovering() = Some(pending);
        let copy =
            snapshot_pending_comparison_for_review(&state, &ReviewMutationCancellation::disabled())
                .unwrap();
        assert_eq!(copy.row_count, 2);
        let rows = read_parquet_frame_with_cancel(&copy.path, || false).unwrap();
        assert_eq!(rows.schema(), current.schema());
    }

    #[test]
    fn the_total_of_the_next_month_is_not_one_more_sale() {
        let may = "Factura;Ciudad;Importe\nF3;Santiago;9,90\nF4;Bani;1.250,50\nTotal;;1.260,40\n";
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("mayo.csv");
        fs::write(&path, may).unwrap();
        let compare = |current: &DataFrame, text: &str| {
            fs::write(&path, text).unwrap();
            let (_current, current_path) = persist_comparison_snapshot(current).unwrap();
            let (_directory, original, _) =
                persist_comparison_file_with_cancel(&path, "csv", || false).unwrap();
            let copy = match_comparison_copy(&current_path, &original, &|| false).unwrap();
            let rows = read_parquet_frame_with_cancel(&copy.path, || false).unwrap();
            assert_eq!(rows.height(), copy.row_count);
            (copy.row_count, copy.note)
        };
        let clean = df!(
            "Factura" => ["F1", "F2"], "Ciudad" => ["Bani", "Azua"], "Importe" => [1.5, 2.5],
        )
        .unwrap();
        assert_eq!(
            compare(&clean, may),
            (
                2,
                Some(
                    "Leído como en tus datos: «Importe». Sin su fila de total, que suma las demás."
                        .to_owned()
                )
            )
        );
        // The same types, as in a Parquet: there is nothing else to match.
        let typed = df!(
            "Factura" => ["F3", "F4", "Total"],
            "Ciudad" => [Some("Santiago"), Some("Bani"), None],
            "Importe" => [9.9, 1.1, 11.0],
        )
        .unwrap();
        let (_current, current_path) = persist_comparison_snapshot(&clean).unwrap();
        let (_directory, original) = persist_comparison_snapshot(&typed).unwrap();
        let copy = match_comparison_copy(&current_path, &original, &|| false).unwrap();
        assert_ne!(copy.path, original);
        assert_eq!(copy.row_count, 2);
        assert_eq!(
            copy.note.as_deref(),
            Some("Sin su fila de total, que suma las demás.")
        );
        // One that does not add up stays, and so do all when the data keep theirs.
        assert_eq!(compare(&clean, &may.replace("1.260,40", "99,00")).0, 3);
        let uncleaned = df!(
            "Factura" => ["F1", "F2", "Total"],
            "Ciudad" => [Some("Bani"), Some("Azua"), None],
            "Importe" => [1.5, 2.5, 4.0],
        )
        .unwrap();
        assert_eq!(compare(&uncleaned, may).0, 3);
    }

    #[test]
    fn a_value_that_does_not_fit_leaves_its_column_as_it_is() {
        let current = DataFrame::new(
            1,
            vec![
                dates(&["2025-04-19"]),
                Column::new("importe".into(), [9.9]),
                Column::new("unidades".into(), [3_i64]),
            ],
        )
        .unwrap();
        let compared = df!(
            "fecha" => ["01/02/2025", "03/04/2025"],
            "importe" => ["9,90", "doce"],
            "unidades" => [1.5, 2.0],
        )
        .unwrap();
        let (matched, note) = match_frame(&current, &compared).unwrap();
        assert_eq!(
            matched.column("importe").unwrap().dtype(),
            &DataType::String
        );
        assert_eq!(
            matched.column("unidades").unwrap().dtype(),
            &DataType::Float64
        );
        // Both orders fit: it says which one it took.
        assert_eq!(
            note.as_deref(),
            Some("Leído como en tus datos: «fecha» (día/mes).")
        );
    }
}
