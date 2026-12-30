//! The «Importe = cantidad × precio» column of the Preparar proposal. It is
//! computed after every other step (types, fills), and the in-memory plan and
//! the block-by-block plan on disk share the same column construction.

use super::*;

/// The two columns to multiply (names as the person saw them) and the name of
/// the new column.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LineAmount {
    pub(super) quantity: String,
    pub(super) price: String,
    pub(super) name: String,
}

impl LineAmount {
    /// The same spec after the plan renamed its columns.
    pub(super) fn renamed(&self, renames: &[ColumnRename]) -> Self {
        let follow = |name: &str| {
            renames
                .iter()
                .find(|rename| rename.from == name)
                .map_or_else(|| name.to_owned(), |rename| rename.to.clone())
        };
        Self {
            quantity: follow(&self.quantity),
            price: follow(&self.price),
            name: self.name.clone(),
        }
    }
}

/// Four decimals at most: that removes the binary noise of a product
/// (6 × 2.55 = 15.299999…) and keeps every decimal the data have up to there.
fn round_amount(value: f64) -> Option<f64> {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    rounded.is_finite().then_some(rounded)
}

/// `wanted`, or a variant of it no column has. Ignores case, as DuckDB does.
fn free_name(frame: &DataFrame, wanted: &str) -> String {
    let taken = |candidate: &str| {
        let lower = candidate.to_lowercase();
        frame
            .get_column_names()
            .iter()
            .any(|name| name.to_lowercase() == lower)
    };
    if !taken(wanted) {
        return wanted.to_owned();
    }
    let calculated = format!("{wanted} calculado");
    if !taken(&calculated) {
        return calculated;
    }
    (2..)
        .map(|suffix| format!("{calculated} {suffix}"))
        .find(|candidate| !taken(candidate))
        .expect("los nombres numerados no se agotan")
}

/// The product column, null where either value is missing; `None` when one of
/// the two columns is not there or is not a number.
fn amount_column(
    frame: &DataFrame,
    spec: &LineAmount,
    name: &str,
) -> Result<Option<Column>, String> {
    let (Ok(quantity), Ok(price)) = (frame.column(&spec.quantity), frame.column(&spec.price))
    else {
        return Ok(None);
    };
    if !quantity.dtype().is_primitive_numeric() || !price.dtype().is_primitive_numeric() {
        return Ok(None);
    }
    let error = |error: PolarsError| format!("No se pudo calcular «{name}»: {error}");
    if quantity.dtype().is_integer() && price.dtype().is_integer() {
        let left = quantity.cast(&DataType::Int64).map_err(error)?;
        let right = price.cast(&DataType::Int64).map_err(error)?;
        let values = left
            .i64()
            .map_err(error)?
            .iter()
            .zip(right.i64().map_err(error)?.iter())
            .map(|(left, right)| left?.checked_mul(right?))
            .collect::<Vec<_>>();
        return Ok(Some(Column::new(name.into(), values)));
    }
    let left = quantity.cast(&DataType::Float64).map_err(error)?;
    let right = price.cast(&DataType::Float64).map_err(error)?;
    let values = left
        .f64()
        .map_err(error)?
        .iter()
        .zip(right.f64().map_err(error)?.iter())
        .map(|(left, right)| round_amount(left? * right?))
        .collect::<Vec<_>>();
    Ok(Some(Column::new(name.into(), values)))
}

/// Adds the column at the end of `frame` and returns its name; `None`, leaving
/// `frame` as it is, when the two columns are not both numbers.
pub(super) fn append_line_amount(
    frame: &mut DataFrame,
    spec: &LineAmount,
) -> Result<Option<String>, String> {
    let name = free_name(frame, &spec.name);
    let Some(column) = amount_column(frame, spec, &name)? else {
        return Ok(None);
    };
    frame
        .with_column(column)
        .map_err(|error| format!("No se pudo añadir «{name}»: {error}"))?;
    Ok(Some(name))
}

/// [`append_line_amount`] for a large file: writes `input` plus the column to
/// `output`, block by block. Writes nothing when it returns `None`.
pub(super) fn source_line_amount_stage<C>(
    input: &Path,
    output: &Path,
    spec: &LineAmount,
    is_cancelled: &C,
) -> Result<Option<String>, String>
where
    C: Fn() -> bool,
{
    let mut schema = read_parquet_schema_frame(input)?;
    let Some(name) = append_line_amount(&mut schema, spec)? else {
        return Ok(None);
    };
    let row_count = crate::duckdb_query::count_file_rows(
        input,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        || false,
    )?;
    let write_error =
        |error: PolarsError| format!("No se pudo escribir la versión corregida: {error}");
    let write = || {
        let file = File::create(output)
            .map_err(|error| format!("No se pudo preparar la versión corregida: {error}"))?;
        let mut writer = ParquetWriter::new(file)
            .batched(schema.schema())
            .map_err(write_error)?;
        for_each_parquet_block_prefetched(
            input,
            row_count,
            source_stage::SOURCE_STAGE_BLOCK_ROWS,
            |_, block| {
                ensure_not_cancelled(is_cancelled())?;
                let mut converted = block.clone();
                if let Some(column) = amount_column(block, spec, &name)? {
                    converted.with_column(column).map_err(write_error)?;
                }
                converted.align_chunks_par();
                writer.write_batch(&converted).map_err(write_error)
            },
        )?;
        writer.finish().map_err(write_error)
    };
    // A cancelled or failed write leaves no half file beside the history.
    if let Err(error) = write() {
        let _ = fs::remove_file(output);
        return Err(error);
    }
    Ok(Some(name))
}

/// The history label of a plan that also added the column.
pub(super) fn line_amount_label(base: String, name: &str) -> String {
    let added = format!("Añadir «{name}»");
    if base == "Aplicar la propuesta" {
        added
    } else {
        format!("{base} · {added}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> LineAmount {
        LineAmount {
            quantity: "Quantity".to_owned(),
            price: "UnitPrice".to_owned(),
            name: "Importe".to_owned(),
        }
    }

    #[test]
    fn multiplies_without_binary_noise_and_keeps_gaps() {
        let mut frame = df!(
            "Quantity" => [Some(6_i64), Some(-1), None, Some(3)],
            "UnitPrice" => [Some(2.55), Some(0.001), Some(1.0), None],
        )
        .unwrap();
        let name = append_line_amount(&mut frame, &spec()).unwrap();
        assert_eq!(name.as_deref(), Some("Importe"));
        assert_eq!(frame.get_column_names().last().unwrap().as_str(), "Importe");
        let values = frame.column("Importe").unwrap().f64().unwrap();
        assert_eq!(
            values.iter().collect::<Vec<_>>(),
            vec![Some(15.3), Some(-0.001), None, None]
        );
    }

    #[test]
    fn integers_stay_integers_and_text_adds_nothing() {
        let mut frame = df!("Quantity" => [2_i64], "UnitPrice" => [3_i64]).unwrap();
        append_line_amount(&mut frame, &spec()).unwrap();
        assert_eq!(frame.column("Importe").unwrap().dtype(), &DataType::Int64);

        let mut text = df!("Quantity" => ["2"], "UnitPrice" => [3_i64]).unwrap();
        assert_eq!(append_line_amount(&mut text, &spec()).unwrap(), None);
        assert_eq!(text.width(), 2);
    }

    #[test]
    fn an_existing_name_is_not_replaced() {
        let mut frame =
            df!("Quantity" => [2_i64], "UnitPrice" => [3_i64], "importe" => ["x"]).unwrap();
        let name = append_line_amount(&mut frame, &spec()).unwrap();
        assert_eq!(name.as_deref(), Some("Importe calculado"));
    }

    #[test]
    fn the_stage_on_disk_writes_what_memory_computes() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("input.parquet");
        let output = directory.path().join("output.parquet");
        let mut frame = df!(
            "Quantity" => [Some(6_i64), None, Some(3)],
            "UnitPrice" => [2.55, 1.0, 1.1],
        )
        .unwrap();
        ParquetWriter::new(File::create(&input).unwrap())
            .finish(&mut frame.clone())
            .unwrap();
        let name = source_line_amount_stage(&input, &output, &spec(), &|| false).unwrap();
        assert_eq!(name.as_deref(), Some("Importe"));
        append_line_amount(&mut frame, &spec()).unwrap();
        let written = ParquetReader::new(File::open(&output).unwrap())
            .finish()
            .unwrap();
        assert!(written.equals_missing(&frame));

        let cancelled = directory.path().join("cancelled.parquet");
        assert!(source_line_amount_stage(&input, &cancelled, &spec(), &|| true).is_err());
        assert!(!cancelled.exists());
    }

    fn load(path: &Path, on_disk: bool) -> LoadedDataset {
        let (schema, _, row_count) = source_backed_load(path, "csv", || false).unwrap();
        let frame = if on_disk {
            schema
        } else {
            let mut loaded = load(path, true);
            materialize_loaded_dataset_with_cancel(&mut loaded, || false).unwrap();
            loaded.frame
        };
        LoadedDataset {
            source_path: Some(path.to_path_buf()),
            file_name: "ventas.csv".to_owned(),
            file_size_bytes: fs::metadata(path).unwrap().len(),
            row_count,
            history: if on_disk {
                HistoryManager::deferred().unwrap()
            } else {
                HistoryManager::new(&frame).unwrap()
            },
            frame,
            source_backed: on_disk,
            delimited_header_mode: None,
            profile: None,
        }
    }

    /// Dedup, typed columns and the amount in one revision, on both paths.
    #[test]
    fn the_whole_plan_adds_the_same_column_in_memory_and_on_disk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ventas.csv");
        fs::write(&path, "Quantity,UnitPrice\n6,2.55\n6,2.55\n3,\n-2,1.25\n").unwrap();
        let typed = ["Quantity", "UnitPrice"].map(str::to_owned).to_vec();
        let apply = |dataset: &mut LoadedDataset, cast: Option<Vec<String>>| {
            apply_safe_plan(
                dataset,
                false,
                false,
                false,
                cast.is_some(),
                false,
                None,
                cast,
                None,
                &PrepareCancellation::disabled(),
                &mut |_, _| {},
                Vec::new(),
                Vec::new(),
                Some(spec()),
            )
            .unwrap()
        };
        let mut outputs = Vec::new();
        for on_disk in [false, true] {
            let mut dataset = load(&path, on_disk);
            // Without the conversion the columns are text: nothing to compute.
            let untyped = apply(&mut dataset, None);
            assert_eq!(untyped.line_amount_column, None, "{on_disk}");
            assert_eq!(untyped.dataset.columns.len(), 2);

            let result = apply(&mut dataset, Some(typed.clone()));
            assert_eq!(result.line_amount_column.as_deref(), Some("Importe"));
            assert_eq!(result.removed_row_count, 1);
            assert_eq!(result.dataset.columns.len(), 3);
            let frame = if on_disk {
                read_parquet_frame(dataset.source_path.as_deref().unwrap()).unwrap()
            } else {
                dataset.frame.clone()
            };
            // The disk plan must not have fallen back to memory.
            assert_eq!(dataset.source_backed, on_disk);
            outputs.push(frame);
        }
        assert!(outputs[0].equals_missing(&outputs[1]));
        assert_eq!(
            outputs[0]
                .column("Importe")
                .unwrap()
                .f64()
                .unwrap()
                .iter()
                .collect::<Vec<_>>(),
            vec![Some(15.3), None, Some(-2.5)]
        );
    }

    /// On disk the label is written before the column gets its final name.
    #[test]
    fn the_history_names_the_column_that_was_really_added() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("ventas.csv");
        fs::write(&path, "Quantity,UnitPrice,importe\n6,2.55,x\n3,1.5,y\n").unwrap();
        let mut dataset = load(&path, true);
        let result = apply_safe_plan(
            &mut dataset,
            false,
            false,
            false,
            false,
            false,
            None,
            Some(["Quantity", "UnitPrice"].map(str::to_owned).to_vec()),
            None,
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            Vec::new(),
            Vec::new(),
            Some(spec()),
        )
        .unwrap();
        assert_eq!(
            result.line_amount_column.as_deref(),
            Some("Importe calculado")
        );
        let history = dataset.history.state();
        assert!(
            history.entries[history.current_index]
                .label
                .ends_with("Añadir «Importe calculado»"),
            "{history:?}"
        );
    }

    #[test]
    fn the_preview_sample_shows_the_new_column_without_a_value_before() {
        let source = df!("Quantity" => [6_i64], "UnitPrice" => [2.55]).unwrap();
        let mut plan = safe_corrected_plan_frame(
            &source,
            false,
            false,
            false,
            false,
            false,
            None,
            None,
            None,
            &[],
            &[],
        )
        .unwrap();
        append_line_amount(&mut plan.frame, &spec()).unwrap();
        let sample = correction_sample(&source, &plan, CORRECTION_SAMPLE_ROWS).unwrap();
        assert_eq!(sample.columns.len(), 3);
        assert_eq!(sample.columns[2].name, "Importe");
        assert_eq!(sample.columns[2].before_type, "");
        assert_eq!(sample.rows[0].before[2], None);
        assert_eq!(sample.rows[0].after[2].as_deref(), Some("15.3"));
    }
}
