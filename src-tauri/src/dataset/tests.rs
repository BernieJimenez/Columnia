use std::{
    fs::{self, File},
    io::{BufWriter, Write},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use super::samples::{ensure_sample_dataset, list_sample_datasets};
use super::*;
use ::zip::ZipArchive;

/// Unique per process: the Windows clock is too coarse for nanosecond names
/// alone, and two parallel tests could share (and overwrite) one temp file.
fn unique_test_nonce() -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("el reloj del sistema debe ser válido")
        .as_nanos();
    let sequence = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("{nanos}-{sequence}")
}

/// QA-39 / QA-41: a temporary fixture file that removes itself (and its
/// folder, when it has one) when dropped, also when an assertion fails first.
pub(super) struct TempFixture {
    path: PathBuf,
    _directory: Option<tempfile::TempDir>,
}

impl TempFixture {
    fn file(path: PathBuf) -> Self {
        Self {
            path,
            _directory: None,
        }
    }

    fn in_directory(directory: tempfile::TempDir, name: &str) -> Self {
        Self {
            path: directory.path().join(name),
            _directory: Some(directory),
        }
    }

    pub(super) fn path_buf(&self) -> PathBuf {
        self.path.clone()
    }

    pub(super) fn as_path(&self) -> &std::path::Path {
        &self.path
    }
}

impl std::ops::Deref for TempFixture {
    type Target = std::path::Path;

    fn deref(&self) -> &std::path::Path {
        &self.path
    }
}

impl AsRef<std::path::Path> for TempFixture {
    fn as_ref(&self) -> &std::path::Path {
        &self.path
    }
}

impl Drop for TempFixture {
    fn drop(&mut self) {
        // A file locked by an antivirus must not fail the test.
        let _ = fs::remove_file(&self.path);
    }
}

fn temporary_csv(contents: &str) -> TempFixture {
    let nonce = unique_test_nonce();
    let path = std::env::temp_dir().join(format!(
        "columnia-dataset-test-{}-{nonce}.csv",
        std::process::id()
    ));
    let mut file = File::create(&path).expect("se debe poder crear el CSV temporal");
    file.write_all(contents.as_bytes())
        .expect("se debe poder escribir el CSV temporal");
    TempFixture::file(path)
}

fn directory_entries(directory: &std::path::Path) -> Vec<PathBuf> {
    let mut entries = fs::read_dir(directory)
        .expect("la carpeta temporal debe poder inspeccionarse")
        .map(|entry| entry.expect("cada entrada temporal debe leerse").path())
        .collect::<Vec<_>>();
    entries.sort();
    entries
}

fn import_profile_for_test(
    format: &str,
    sheet_name: Option<&str>,
    header_mode: Option<SpreadsheetHeaderMode>,
) -> ImportProfile {
    ImportProfile {
        version: 1,
        format: format.to_owned(),
        sheet_name: sheet_name.map(str::to_owned),
        header_mode,
        date_convention: None,
        number_convention: None,
        schema: vec![ImportProfileColumn {
            name: "column_1".to_owned(),
            data_type: "String".to_owned(),
        }],
    }
}

#[test]
fn delimited_header_review_compares_first_row_and_generated_interpretations() {
    let path = temporary_delimited("csv", "id;name\n001;Ana\n002;Luis\n");

    let review = delimited_header_review(&path, "csv")
        .expect("la previsualización debe comparar ambos encabezados");

    assert_eq!(review.delimiter, ";");
    assert_eq!(
        review.first_row.header_mode,
        SpreadsheetHeaderMode::FirstRow
    );
    assert_eq!(
        review
            .first_row
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        vec!["id", "name"]
    );
    assert_eq!(
        review.first_row.rows[0],
        vec![Some("001".to_owned()), Some("Ana".to_owned())]
    );
    assert_eq!(
        review.generated.header_mode,
        SpreadsheetHeaderMode::Generated
    );
    assert!(review.generated.includes_first_row);
    assert_eq!(
        review.generated.rows[0],
        vec![Some("id".to_owned()), Some("name".to_owned())]
    );
    assert!(!review.first_row.sample_truncated);
    assert!(!review.generated.sample_truncated);
}

#[test]
fn a_semicolon_file_with_a_short_row_keeps_its_columns_and_fills_nulls() {
    // QA-43: one ragged row in a small file made the detector fall back to a
    // comma that did not split anything, and the file loaded as one column.
    let path = temporary_delimited("csv", "a;b;c\n1;2;3\n4;5\n6;7;8\n");
    let (frame, _) = load_dataset_for_automation(&path, None, None).expect("se carga");
    assert_eq!(frame.get_column_names(), ["a", "b", "c"]);
    assert_eq!(frame.height(), 3);
    assert_eq!(frame.column("c").unwrap().null_count(), 1);
}

#[test]
fn only_engine_utf8_failures_become_the_windows_1252_offer() {
    // QA-43: any text with «UTF-8» used to become the conversion offer, so
    // the UTF-16 message (FUN-59: no conversion) was relabeled too.
    assert_eq!(
        legacy_encoding_error(UNSUPPORTED_TEXT_ENCODING_MESSAGE.to_owned()),
        UNSUPPORTED_TEXT_ENCODING_MESSAGE
    );
    for engine in [
        "invalid utf-8 sequence of 1 bytes from index 3",
        "Invalid Input Error: Invalid unicode (byte sequence mismatch) detected in CSV file",
        "stream did not contain valid UTF-8",
    ] {
        assert_eq!(
            legacy_encoding_error(engine.to_owned()),
            LEGACY_ENCODING_PREFIX,
            "{engine}"
        );
    }
}

#[test]
fn a_row_with_more_fields_than_the_header_is_not_called_an_encoding_problem() {
    // QA-43: the error said «como UTF-8» itself, so it was offered as a
    // Windows-1252 conversion with an empty example.
    let path = temporary_delimited("csv", "a;b;c\n1;2;3\n4;5;6;7\n8;9;10\n");
    let error = load_dataset_for_automation(&path, None, None).expect_err("una fila sobra");
    assert!(!error.starts_with(LEGACY_ENCODING_PREFIX), "{error}");
    assert!(error.contains("más campos que el encabezado"), "{error}");
    assert!(!error.contains("Schema"), "{error}");
}

#[test]
fn a_semicolon_file_with_comma_decimals_converts_only_when_every_value_reads_as_a_number() {
    // QA-43: «;» with a decimal comma, as Excel in Spanish saves it, and the
    // 99 % / 100 % edge of a conversion.
    let mut contents = String::from("producto;importe\n");
    for index in 0..99 {
        contents.push_str(&format!("p{index};{index},50\n"));
    }
    contents.push_str("p99;sin dato\n");
    let path = temporary_delimited("csv", &contents);
    let (frame, _) = load_dataset_for_automation(&path, None, None).expect("se carga");
    assert_eq!(frame.get_column_names(), ["producto", "importe"]);
    let converted = import_conventions::apply_import_conventions(
        &frame,
        None,
        Some(ImportNumberConvention::CommaDecimalDotGrouping),
        || false,
    )
    .expect("convenciones aplicadas");
    let amounts = converted.column("importe").unwrap();
    // One value in a hundred does not read as a number: the column stays text
    // rather than losing it.
    assert_eq!(amounts.dtype(), &DataType::String, "{amounts:?}");
    let all_numbers = frame
        .clone()
        .lazy()
        .filter(col("producto").neq(lit("p99")))
        .collect()
        .unwrap();
    let converted = import_conventions::apply_import_conventions(
        &all_numbers,
        None,
        Some(ImportNumberConvention::CommaDecimalDotGrouping),
        || false,
    )
    .expect("convenciones aplicadas");
    let amounts = converted.column("importe").unwrap().f64().unwrap();
    assert_eq!(amounts.get(0), Some(0.5));
    assert_eq!(amounts.get(98), Some(98.5));
}

#[test]
fn a_history_folder_abandoned_by_an_error_is_removed_with_its_copies() {
    // QA-39: a failed project open left its history folder, with the
    // snapshots it had copied, in %TEMP% until the next start.
    fn fails_after_copying() -> Result<(), String> {
        let folder = history::history_directory()?;
        fs::write(
            folder
                .directory
                .path()
                .join("snapshot-00000000000000000000.parquet"),
            b"datos",
        )
        .unwrap();
        Err(folder.directory.path().display().to_string())
    }
    let abandoned = PathBuf::from(fails_after_copying().unwrap_err());
    assert!(!abandoned.exists(), "{}", abandoned.display());
}

#[test]
fn every_published_change_says_what_it_nulled_removed_and_whether_it_undoes() {
    // PROD-10: one summary for any Preparar action, computed when it publishes.
    let path = temporary_csv("a,b\n1,x\n2,y\n3,z\n");
    let (frame, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let candidate = df!(
        "a" => [Some(1_i64), Some(2_i64)],
        "b" => [None::<&str>, Some("y")],
    )
    .unwrap();
    publish_candidate_with_cancellation(&mut dataset, candidate, "Prueba", None).unwrap();
    let summary = dataset.history.state().last_change.expect("hay resumen");
    assert_eq!(summary.removed_row_count, 1);
    assert_eq!(summary.nulled_cell_count, 1);
    assert!(summary.reversible);
    // Any later change of the frame that does not publish here drops it.
    dataset.history.touch();
    assert!(dataset.history.state().last_change.is_none());
}

#[test]
fn a_recipe_converts_comma_decimals_when_told_so() {
    // PROD-11: «12,5» and «1.234,5», as Spanish data writes them.
    let frame = df!("importe" => ["12,5", "1.234,5", "-3"], "texto" => ["a", "b", "c"]).unwrap();
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "importe".into(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: Some(RecipeDecimalSeparator::Comma),
        }],
        ..Default::default()
    };
    let RecipeFrameOutcome { frame: result, .. } =
        apply_recipe_to_frame(&frame, &recipe).expect("la receta convierte la coma decimal");
    let amounts = result.column("importe").unwrap().f64().unwrap();
    assert_eq!(amounts.get(0), Some(12.5));
    assert_eq!(amounts.get(1), Some(1234.5));
    assert_eq!(amounts.get(2), Some(-3.0));
    // Without the separator, a comma is still an invalid decimal.
    let plain = TransformRecipe {
        casts: vec![RecipeCast {
            column: "importe".into(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: None,
        }],
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &plain).is_err());
    // The projection over a large file does not know the separator.
    assert!(!source_backed_projection_recipe_supported(&frame, &recipe));
}

#[test]
fn an_export_reports_its_rows_folder_and_the_cells_it_protected() {
    // PROD-13: «Copia lista» shows where it went (the folder's own name, never
    // a path), how many rows it holds and how many cells were protected.
    let directory = tempfile::Builder::new()
        .prefix("entregas-")
        .tempdir()
        .unwrap();
    let frame = df!("nota" => ["=1+1", "ok", "+34 600"]).unwrap();
    let output = directory.path().join("salida.csv");
    let result = with_exported_row_count(
        export_frame_for_automation(&frame, &output, ExportFormat::Csv).unwrap(),
        frame.height(),
    );
    assert_eq!(
        result.folder_name.as_deref(),
        directory.path().file_name().and_then(|name| name.to_str())
    );
    assert_eq!(result.formula_protected_cell_count, Some(1));
    assert_eq!(result.row_count, Some(3));
    let json = serde_json::to_string(&result).unwrap();
    assert!(json.contains("\"rowCount\":3"), "{json}");
    assert!(
        !json.contains(&*directory.path().to_string_lossy()),
        "{json}"
    );
}

#[test]
fn decimals_keep_their_full_precision_in_previews_and_query_results() {
    // UX-08: Polars' display rounded MIN(V1) = -56.407509631329 to -56.40751.
    assert_eq!(
        preview_value(AnyValue::Float64(-56.407509631329)).as_deref(),
        Some("-56.407509631329")
    );
    assert_eq!(
        preview_value(AnyValue::Float64(10.0)).as_deref(),
        Some("10.0")
    );
    assert_eq!(
        preview_value(AnyValue::Float32(0.1)).as_deref(),
        Some("0.1")
    );
    let frame = df!("v" => [-56.407509631329_f64, 3.0]).expect("frame de prueba");
    let result = execute_local_query(&frame, "SELECT MIN(v) AS minimo FROM dataset")
        .expect("consulta agregada");
    assert_eq!(result.rows[0][0].as_deref(), Some("-56.407509631329"));
}

#[test]
fn an_empty_csv_is_reported_in_spanish() {
    // UX-08: Polars' «no data: empty CSV» reached the interface as is.
    for contents in ["", "\u{feff}", "  \r\n\n"] {
        let path = temporary_delimited("csv", contents);
        let review = delimited_header_review(&path, "csv").expect_err("un CSV vacío no se revisa");
        assert!(review.contains("está vacío"), "{review}");
        assert!(!review.contains("empty"), "{review}");
        let load = load_dataset_for_automation(&path, None, None).expect_err("ni se carga");
        assert!(load.contains("está vacío"), "{load}");
        assert!(!load.contains("empty"), "{load}");
    }
}

#[test]
fn a_small_file_with_more_rows_than_the_preview_is_not_called_truncated() {
    // UX-08: a 2 KiB CSV fits in the 64 KiB sample; showing only its first
    // rows does not mean the sample misses part of the file.
    let mut contents = String::from("id,name\n");
    for index in 0..(HEADER_REVIEW_ROW_LIMIT * 4) {
        contents.push_str(&format!("{index},Ana\n"));
    }
    let path = temporary_delimited("csv", &contents);
    let review = delimited_header_review(&path, "csv").expect("revisión de encabezados");
    assert_eq!(review.first_row.rows.len(), HEADER_REVIEW_ROW_LIMIT);
    assert!(!review.first_row.sample_truncated);
    assert!(!review.generated.sample_truncated);
}

#[test]
fn delimited_header_review_caps_the_sample_and_rejects_an_oversized_first_row() {
    let contents = format!("id,name\n1,Ana\n{}", "x".repeat(70 * 1024));
    let path = temporary_delimited("csv", &contents);
    let review = delimited_header_review(&path, "csv")
        .expect("una muestra grande debe poder revisarse con prefijo acotado");
    assert!(review.first_row.sample_truncated);
    assert!(review.generated.sample_truncated);
    assert!(review.first_row.rows.len() <= HEADER_REVIEW_ROW_LIMIT);

    let oversized_header =
        temporary_delimited_bytes("csv", &vec![b'x'; DELIMITED_SAMPLE_BYTES as usize + 1]);
    let error = delimited_header_review(&oversized_header, "csv")
        .expect_err("una primera fila mayor al límite no debe leerse completa");
    assert!(error.contains("64 KiB"));
}

#[test]
fn validates_import_profile_options_for_each_supported_format() {
    for format in ["csv", "tsv"] {
        let profile = import_profile_for_test(format, None, Some(SpreadsheetHeaderMode::Generated));
        validate_import_profile(&profile).unwrap_or_else(|error| {
            panic!("un perfil {format} con encabezados debe ser válido: {error}")
        });

        let without_header = import_profile_for_test(format, None, None);
        assert!(validate_import_profile(&without_header).is_err());

        let with_sheet =
            import_profile_for_test(format, Some("Datos"), Some(SpreadsheetHeaderMode::FirstRow));
        assert!(validate_import_profile(&with_sheet).is_err());
    }

    let workbook = import_profile_for_test(
        "excel",
        Some("Datos"),
        Some(SpreadsheetHeaderMode::FirstRow),
    );
    validate_import_profile(&workbook).expect("Excel requiere y admite hoja y encabezado");
    assert!(validate_import_profile(&import_profile_for_test(
        "excel",
        None,
        Some(SpreadsheetHeaderMode::FirstRow),
    ))
    .is_err());
    assert!(
        validate_import_profile(&import_profile_for_test("excel", Some("Datos"), None,)).is_err()
    );

    for format in ["json", "parquet"] {
        let profile = import_profile_for_test(format, None, None);
        validate_import_profile(&profile).unwrap_or_else(|error| {
            panic!("un perfil {format} sin opciones de hoja debe ser válido: {error}")
        });

        assert!(validate_import_profile(&import_profile_for_test(
            format,
            None,
            Some(SpreadsheetHeaderMode::FirstRow),
        ))
        .is_err());
        assert!(
            validate_import_profile(&import_profile_for_test(format, Some("Datos"), None,))
                .is_err()
        );
    }
}

#[test]
fn generated_header_csv_profile_reloads_without_consuming_the_first_row() {
    let path = temporary_delimited("csv", "id,value\n001,first\n");
    let (frame, preview) =
        load_dataset_with_header_mode(&path, SpreadsheetHeaderMode::Generated, |_, _| {}, || false)
            .expect("el CSV debe cargarse usando el modo de encabezados guardado");
    let profile = ImportProfile {
        version: 1,
        format: "csv".to_owned(),
        sheet_name: None,
        header_mode: Some(SpreadsheetHeaderMode::Generated),
        date_convention: None,
        number_convention: None,
        schema: preview
            .columns
            .iter()
            .map(|column| ImportProfileColumn {
                name: column.name.clone(),
                data_type: column.data_type.clone(),
            })
            .collect(),
    };

    validate_import_profile(&profile)
        .expect("el perfil CSV guardado con encabezados generados debe ser válido");
    assert!(import_profile_schema_mismatch(&profile, &frame).is_none());
    assert_eq!(profile.header_mode, Some(SpreadsheetHeaderMode::Generated));
    assert_eq!(preview.row_count, 2);
    assert_eq!(
        preview
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        vec!["column_1", "column_2"]
    );
    assert_eq!(
        preview.rows[0],
        vec![Some("id".to_owned()), Some("value".to_owned())]
    );
    assert_eq!(
        preview.rows[1],
        vec![Some("001".to_owned()), Some("first".to_owned())]
    );
}

#[test]
fn source_backed_delimited_load_preserves_generated_header_semantics() {
    let path = temporary_delimited("csv", "id,name\n001,Ana\n002,Luis\n");
    let (schema, preview, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la carga diferida debe conservar la decisión de encabezado");

    assert_eq!(row_count, 3);
    assert_eq!(schema.width(), 2);
    assert_eq!(
        schema
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["column_1", "column_2"]
    );
    assert_eq!(
        preview.rows[0],
        vec![Some("id".to_owned()), Some("name".to_owned())]
    );
}

#[test]
fn duckdb_source_backed_query_uses_generated_polars_column_names() {
    let path = temporary_delimited("csv", "id;name\n001;Ana\n002;Luis\n");
    let (schema, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin tratar la primera fila como encabezado");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "generated-columns.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema.clone(),
        source_backed: true,
        delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el CSV sin encabezados debe quedar disponible para DuckDB");
    let spec = prepare_duckdb_query_with_row_count(
        "SELECT column_1, column_2 FROM dataset LIMIT 3",
        &schema,
        None,
        row_count,
    )
    .expect("la proyección debe validar los nombres generados por Polars");

    let result = crate::duckdb_query::execute_duckdb_query_from_file(
        &source_path,
        source_format,
        None,
        &spec,
        || false,
    )
    .expect("DuckDB debe proyectar la fuente sin encabezados con los nombres de Polars");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("id".to_owned()), Some("name".to_owned())],
            vec![Some("001".to_owned()), Some("Ana".to_owned())],
            vec![Some("002".to_owned()), Some("Luis".to_owned())],
        ]
    );
    let export_directory = tempfile::tempdir().expect("el destino temporal debe inicializarse");
    let csv_export = export_directory.path().join("generated-columns.csv");
    crate::duckdb_query::export_file_to_csv_with_cancel(
        &source_path,
        source_format,
        &csv_export,
        || false,
    )
    .expect("la exportación source-backed debe conservar los nombres visibles");
    let exported = fs::read_to_string(&csv_export).expect("el CSV exportado debe poder leerse");
    assert_eq!(exported.lines().next(), Some("column_1,column_2"));
}

/// How a test source is read when it has a header, as the loaded dataset would.
pub(super) fn test_source_format(path: &Path) -> crate::duckdb_query::DuckDbFileFormat {
    let extension = dataset_extension(path).expect("la extensión del archivo de prueba");
    match extension.as_str() {
        "parquet" => crate::duckdb_query::DuckDbFileFormat::Parquet,
        _ => crate::duckdb_query::DuckDbFileFormat::Delimited {
            delimiter: detect_delimiter(path, &extension).expect("el delimitador de prueba"),
        },
    }
}

/// AUD-108: a large CSV without a header is exported with the generated names
/// and every data row, the first one included.
#[test]
fn export_of_a_headerless_source_backed_csv_keeps_the_first_row_as_data() {
    let path = temporary_delimited(
        "csv",
        "001,Ana
002,Luis
",
    );
    let (schema, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin tratar la primera fila como encabezado");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "headerless.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el CSV sin encabezados debe quedar disponible para DuckDB");
    let directory = tempfile::tempdir().expect("carpeta de salida");
    let destination = directory.path().join("salida.csv");

    export_source_backed_csv_atomic(
        &source_path,
        file_size_bytes,
        source_format,
        &destination,
        |_, _| {},
        || false,
    )
    .expect("el CSV sin encabezados se exporta");

    let exported = fs::read_to_string(&destination).expect("la exportación debe existir");
    assert_eq!(
        exported.lines().collect::<Vec<_>>(),
        vec!["column_1,column_2", "001,Ana", "002,Luis"]
    );
}

/// AUD-112: the privacy snapshot of a large CSV without a header reads it with
/// the generated names, as the loaded dataset does. Read with a header, the
/// first row (here `email`) became a column name, so that column was protected
/// and the row was lost.
#[test]
fn privacy_snapshot_of_a_headerless_source_backed_csv_keeps_the_first_row() {
    let path = temporary_delimited(
        "csv",
        "email,Ana
luis@example.com,Luis
",
    );
    let (schema, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin tratar la primera fila como encabezado");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "headerless.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el CSV sin encabezados debe quedar disponible para DuckDB");
    let directory = tempfile::tempdir().expect("carpeta de salida");

    for mode in [PrivacyMode::Mask, PrivacyMode::Hash] {
        let snapshot = directory.path().join("protegido.parquet");
        let protected = source_backed_privacy_snapshot(
            &source_path,
            file_size_bytes,
            source_format,
            &snapshot,
            mode,
            || false,
        )
        .expect("la protección de un CSV sin encabezados no debe fallar");
        // column_1 and column_2 carry no personal-data signal: nothing is
        // protected and the export reads the source with its own format.
        assert!(protected.is_empty(), "{mode:?}");
    }

    let destination = directory.path().join("salida.csv");
    export_source_backed_csv_atomic(
        &source_path,
        file_size_bytes,
        source_format,
        &destination,
        |_, _| {},
        || false,
    )
    .expect("el CSV sin encabezados se exporta");
    assert_eq!(
        fs::read_to_string(&destination)
            .expect("la exportación debe existir")
            .lines()
            .collect::<Vec<_>>(),
        vec!["column_1,column_2", "email,Ana", "luis@example.com,Luis"]
    );
}

/// AUD-022: the profile and the contract read the working copy with the
/// header decision of the load. Without it the copy took the first data row
/// as the header and the profile failed at the end with a row-count mismatch.
#[test]
fn profile_and_contract_of_a_headerless_source_backed_csv_use_the_generated_names() {
    let path = temporary_delimited("csv", "001,Ana\n002,Luis\n");
    let (schema, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin tratar la primera fila como encabezado");
    assert_eq!(row_count, 2);
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "headerless.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el CSV sin encabezados debe quedar disponible para DuckDB");

    let profile = profile_source_backed_with_progress(
        &source_path,
        source_format,
        file_size_bytes,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil de un CSV sin encabezados no debe fallar");
    assert_eq!(profile.row_count, row_count);
    assert_eq!(
        profile
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        vec!["column_1", "column_2"]
    );

    // The copy is kept for the format it was read with and for no other one.
    let delimiter = match source_format {
        crate::duckdb_query::DuckDbFileFormat::DelimitedWithoutHeader { delimiter, .. } => {
            delimiter
        }
        _ => panic!("un CSV sin encabezados se lee con el formato sin encabezado"),
    };
    assert!(cached_profile_snapshot(&source_path, source_format).is_some());
    assert!(cached_profile_snapshot(
        &source_path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter }
    )
    .is_none());

    let mut contract = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::SchemaContract);
    contract.columns = Some(vec!["column_1".to_owned(), "column_2".to_owned()]);
    contract.required_order = contract.columns.clone();
    contract.allow_additional = Some(false);
    let result = evaluate_source_quality_rules_with_cancel(
        &source_path,
        source_format,
        file_size_bytes,
        row_count,
        &[contract],
        || false,
    )
    .expect("la validación de contrato debe leer las columnas generadas");
    assert!(result.passed);
    assert_eq!(result.row_count, row_count);
    clear_profile_snapshot_of(&source_path);
}

#[test]
fn sample_dataset_catalog_is_static_and_paths_stay_native() {
    let samples = list_sample_datasets();
    assert_eq!(samples.len(), 2);
    assert_eq!(samples[0].id, "quality");
    assert_eq!(samples[0].format, "csv");
    assert_eq!(samples[1].id, "temporal");
    assert_eq!(samples[1].format, "tsv");
    let serialized = serde_json::to_string(&samples).unwrap();
    assert!(!serialized.contains("examples"));
    assert!(!serialized.contains("app_data"));
}

#[test]
fn sample_dataset_creation_is_allowlisted_and_reuses_a_regular_file() {
    let directory = tempfile::tempdir().unwrap();
    let app_data_dir = directory.path().join("app-data");
    let path = ensure_sample_dataset(&app_data_dir, "quality").unwrap();
    assert_eq!(
        path.file_name().and_then(|name| name.to_str()),
        Some("clientes_calidad.csv")
    );
    assert!(fs::read_to_string(&path)
        .unwrap()
        .contains("cliente_id,nombre"));
    let second_path = ensure_sample_dataset(&app_data_dir, "quality").unwrap();
    assert_eq!(second_path, path);
    assert!(ensure_sample_dataset(&app_data_dir, "unknown").is_err());
}

#[test]
fn a_truncated_or_edited_sample_dataset_is_restored() {
    // DAT-20: a sample cut short by a crash, or edited by hand, is rewritten.
    let directory = tempfile::tempdir().unwrap();
    let app_data_dir = directory.path().join("app-data");
    let path = ensure_sample_dataset(&app_data_dir, "quality").unwrap();
    let original = fs::read(&path).unwrap();
    fs::write(&path, &original[..original.len() / 3]).unwrap();
    assert_eq!(
        ensure_sample_dataset(&app_data_dir, "quality").unwrap(),
        path
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::write(&path, b"").unwrap();
    ensure_sample_dataset(&app_data_dir, "quality").unwrap();
    assert_eq!(fs::read(&path).unwrap(), original);
}

#[test]
fn resource_preflight_uses_the_native_load_route_and_guard_estimate() {
    let file_size = 512 * 1024 * 1024;
    let csv = dataset_resource_estimate("csv", file_size);
    assert_eq!(csv.processing_path, DatasetLoadPath::SourceBacked);
    assert_eq!(
        csv.estimated_materialization_ram_bytes,
        file_size * 4 + 256 * 1024 * 1024
    );
    assert_eq!(csv.estimated_temporary_disk_bytes, None);

    let json = dataset_resource_estimate("json", file_size);
    assert_eq!(json.processing_path, DatasetLoadPath::SourceBacked);
    assert_eq!(json.estimated_temporary_disk_bytes, Some(file_size));

    let ods = dataset_resource_estimate("ods", file_size);
    assert_eq!(ods.processing_path, DatasetLoadPath::InMemory);
    assert_eq!(ods.estimated_temporary_disk_bytes, Some(file_size));
}

fn complete_stored_recipe() -> StoredTransformRecipe {
    build_stored_recipe(
        TransformRecipe {
            renames: vec![RecipeRename {
                from: "old".to_owned(),
                to: "new".to_owned(),
            }],
            casts: vec![RecipeCast {
                column: "amount".to_owned(),
                target: RecipeCastTarget::Decimal,
                decimal_separator: None,
            }],
            date_parses: vec![RecipeDateParse {
                column: "created".to_owned(),
                format: RecipeDateFormat::Iso8601,
                target: RecipeDateTarget::Datetime,
            }],
            filters: vec![RecipeFilter {
                column: "status".to_owned(),
                operator: RecipeFilterOperator::Eq,
                value: Some("active".to_owned()),
            }],
            calculated_column: Some(CalculatedColumnRecipe {
                name: "total".to_owned(),
                source: "amount".to_owned(),
                operation: CalculatedOperation::Multiply,
                operand: Some(CalculatedOperand {
                    kind: CalculatedOperandKind::Literal,
                    value: "2".to_owned(),
                }),
            }),
            find_replace: Some(FindReplaceRecipe {
                scope: FindReplaceScope::Column,
                column: Some("city".to_owned()),
                find: "SD".to_owned(),
                replace: "Santo Domingo".to_owned(),
                regex: false,
            }),
            keep_columns: Some(vec!["new".to_owned(), "total".to_owned()]),
            split_column: Some(SplitColumnRecipe {
                source: "full_name".to_owned(),
                delimiter: " ".to_owned(),
                names: vec!["first_name".to_owned(), "last_name".to_owned()],
                drop_source: true,
            }),
            merge_columns: Some(MergeColumnsRecipe {
                sources: vec!["city".to_owned(), "country".to_owned()],
                name: "location".to_owned(),
                separator: ", ".to_owned(),
                drop_sources: false,
            }),
            outlier_treatments: vec![OutlierTreatment {
                column: "amount".to_owned(),
                action: OutlierAction::Cap,
            }],
            group_summary: Some(GroupSummaryRecipe {
                group_by: vec!["country".to_owned()],
                aggregations: vec![SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Mean,
                }],
            }),
            contact_normalizations: vec![ContactNormalization {
                column: "email".to_owned(),
                kind: ContactKind::Email,
            }],
            text_extractions: vec![TextExtraction {
                source: "code".to_owned(),
                kind: ExtractionKind::Digits,
                name: "code_number".to_owned(),
                delimiter: None,
            }],
        },
        "Limpieza completa".to_owned(),
    )
    .expect("la receta de prueba debe ser válida")
}

#[test]
fn recipe_file_roundtrips_every_supported_operation_without_exposing_a_path() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("limpieza.json");
    let expected = complete_stored_recipe();

    save_recipe_atomic(&expected, &destination).expect("la receta debe guardarse");
    let loaded = load_recipe_file(&destination).expect("la receta debe volver a cargar");

    assert_eq!(loaded, expected);
    let public_json = serde_json::to_value(&loaded).expect("la respuesta debe serializarse");
    assert_eq!(public_json["version"], RECIPE_FILE_VERSION);
    assert!(public_json.get("path").is_none());
    assert!(!public_json
        .to_string()
        .contains(&directory.path().display().to_string()));
}

#[test]
fn recipe_save_atomically_replaces_the_destination_and_leaves_no_temporary_file() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("recipe.json");
    fs::write(&destination, "contenido anterior").expect("se debe preparar el destino");
    let document = complete_stored_recipe();

    save_recipe_atomic(&document, &destination).expect("la receta debe reemplazarse");

    assert_eq!(load_recipe_file(&destination).unwrap(), document);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn recipe_v2_persists_source_schema_and_v1_remains_loadable() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("recipe.json");
    let mut current = complete_stored_recipe();
    current.source_schema = Some(vec![
        RecipeSourceColumn {
            name: "amount".to_owned(),
            data_type: "Float64".to_owned(),
        },
        RecipeSourceColumn {
            name: "status".to_owned(),
            data_type: "String".to_owned(),
        },
    ]);
    validate_stored_recipe(&current).expect("el esquema v2 válido debe aceptarse");
    save_recipe_atomic(&current, &destination).expect("la receta v2 debe guardarse");
    assert_eq!(load_recipe_file(&destination).unwrap(), current);

    let mut legacy = complete_stored_recipe();
    legacy.version = PREVIOUS_RECIPE_FILE_VERSION;
    legacy.source_schema = None;
    save_recipe_atomic(&legacy, &destination).expect("la receta v1 debe seguir guardándose");
    assert_eq!(load_recipe_file(&destination).unwrap(), legacy);

    let mut invalid_legacy = legacy.clone();
    invalid_legacy.source_schema = Some(vec![RecipeSourceColumn {
        name: "amount".to_owned(),
        data_type: "Float64".to_owned(),
    }]);
    assert!(validate_stored_recipe(&invalid_legacy)
        .unwrap_err()
        .contains("receta v1"));

    current
        .source_schema
        .as_mut()
        .unwrap()
        .push(RecipeSourceColumn {
            name: "amount".to_owned(),
            data_type: "String".to_owned(),
        });
    assert!(validate_stored_recipe(&current)
        .unwrap_err()
        .contains("vacías, repetidas o fuera de límite"));
}

#[test]
fn recipe_load_rejects_future_versions_corruption_unknown_fields_and_oversize() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("recipe.json");

    fs::write(
        &path,
        r#"{"version":3,"name":"Futura","savedAt":"2026-01-01T00:00:00Z","recipe":{}}"#,
    )
    .unwrap();
    assert!(load_recipe_file(&path).unwrap_err().contains("versión 3"));

    fs::write(&path, b"{not-json").unwrap();
    assert!(load_recipe_file(&path)
        .unwrap_err()
        .contains("JSON no es válida"));

    fs::write(
        &path,
        r#"{"version":1,"name":"Extra","savedAt":"2026-01-01T00:00:00Z","recipe":{},"sourcePath":"secret.csv"}"#,
    )
    .unwrap();
    assert!(load_recipe_file(&path)
        .unwrap_err()
        .contains("unknown field"));

    fs::write(
        &path,
        r#"{"version":1,"name":"Fecha mala","savedAt":"ayer","recipe":{}}"#,
    )
    .unwrap();
    assert!(load_recipe_file(&path).unwrap_err().contains("RFC 3339"));

    let mut excessive = complete_stored_recipe();
    excessive.recipe.filters = vec![
        RecipeFilter {
            column: "status".to_owned(),
            operator: RecipeFilterOperator::IsNull,
            value: None,
        };
        4
    ];
    fs::write(&path, serde_json::to_vec(&excessive).unwrap()).unwrap();
    assert!(load_recipe_file(&path).unwrap_err().contains("máximo 3"));

    fs::write(&path, vec![b' '; RECIPE_FILE_LIMIT_BYTES as usize + 1]).unwrap();
    assert!(load_recipe_file(&path)
        .unwrap_err()
        .contains("supera el límite"));
}

#[test]
fn recipe_semantic_budget_accepts_boundaries_and_rejects_large_apply_and_save_payloads() {
    let boundary_value = "x".repeat(MAX_RECIPE_TEXT_FIELD_CHARS);
    let boundary = TransformRecipe {
        keep_columns: Some(vec![boundary_value.clone(); 16]),
        ..Default::default()
    };
    assert_eq!(
        boundary
            .keep_columns
            .as_ref()
            .unwrap()
            .iter()
            .map(|value| value.chars().count())
            .sum::<usize>(),
        MAX_RECIPE_TOTAL_TEXT_CHARS
    );
    validate_recipe_structure(&boundary).expect("el límite exacto debe admitirse");

    let oversized_field = TransformRecipe {
        keep_columns: Some(vec!["x".repeat(MAX_RECIPE_TEXT_FIELD_CHARS + 1)]),
        ..Default::default()
    };
    let save_error = build_stored_recipe(oversized_field, "Receta grande".to_owned())
        .expect_err("guardar debe rechazar un campo desproporcionado");
    assert!(save_error.contains(&MAX_RECIPE_TEXT_FIELD_CHARS.to_string()));
    assert!(!save_error.contains(&"x".repeat(32)));

    let oversized_total = TransformRecipe {
        keep_columns: Some(vec![boundary_value; 17]),
        ..Default::default()
    };
    let path = temporary_csv("value\n1\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let apply_error = apply_recipe_to_dataset(&mut dataset, &oversized_total)
        .expect_err("aplicar debe rechazar el presupuesto total excedido");
    assert!(apply_error.contains(&MAX_RECIPE_TOTAL_TEXT_CHARS.to_string()));
    assert!(!apply_error.contains(&"x".repeat(32)));
}

fn temporary_delimited(extension: &str, contents: &str) -> TempFixture {
    temporary_delimited_bytes(extension, contents.as_bytes())
}

fn loaded_dataset(path: PathBuf, frame: DataFrame) -> LoadedDataset {
    let history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    LoadedDataset {
        source_path: Some(path.clone()),
        file_name: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("dataset.csv")
            .to_owned(),
        file_size_bytes: fs::metadata(&path).map(|value| value.len()).unwrap_or(0),
        row_count: frame.height(),
        frame,
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    }
}

fn temporary_delimited_bytes(extension: &str, contents: &[u8]) -> TempFixture {
    let nonce = unique_test_nonce();
    let path = std::env::temp_dir().join(format!(
        "columnia-delimited-test-{}-{nonce}.{extension}",
        std::process::id()
    ));
    let mut file = File::create(&path).expect("se debe crear el archivo temporal");
    file.write_all(contents)
        .expect("se debe escribir el archivo temporal");
    TempFixture::file(path)
}

fn temporary_xlsx_with_worksheet(worksheet: &str) -> TempFixture {
    const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="dataset" sheetId="1" r:id="rId1"/></sheets></workbook>"#;
    const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;

    let path = temporary_delimited_bytes("xlsx", b"");
    let output = File::create(&path).expect("se debe crear el libro temporal");
    let options = ::zip::write::SimpleFileOptions::default()
        .compression_method(::zip::CompressionMethod::Deflated);
    let mut archive = ::zip::ZipWriter::new(output);
    for (name, contents) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS),
        ("xl/worksheets/sheet1.xml", worksheet),
    ] {
        archive
            .start_file(name, options)
            .expect("se debe agregar una parte al libro");
        archive
            .write_all(contents.as_bytes())
            .expect("se debe escribir una parte del libro");
    }
    archive.finish().expect("se debe cerrar el libro");
    path
}

#[test]
fn loads_schema_and_rows_from_a_csv() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");

    let (frame, preview) = load_csv(&path).expect("el CSV debe cargar");

    assert_eq!(frame.height(), 2);
    assert_eq!(
        preview.file_name,
        path.file_name().unwrap().to_string_lossy()
    );
    assert_eq!(preview.row_count, 2);
    assert_eq!(preview.column_count, 2);
    assert_eq!(preview.columns[0].name, "city");
    assert!(frame.dtypes().iter().all(|kind| *kind == DataType::String));
    assert_eq!(preview.rows[0][0].as_deref(), Some("Santo Domingo"));
}

#[test]
fn csv_with_carriage_return_line_endings_loads_like_its_lf_equivalent() {
    // RV20 / FUN-01: files saved as «CSV (Macintosh)» end lines with \r only;
    // they were read as one huge first row and could not be loaded.
    let lf = "city,temperature\nSanto Domingo,30\nSantiago,28\nLa Vega,25\n";
    let cr_path = temporary_csv(&lf.replace('\n', "\r"));
    let lf_path = temporary_csv(lf);

    let review =
        delimited_header_review(&cr_path, "csv").expect("la revisión de encabezados funciona");
    assert_eq!(review.delimiter, ",");

    let (cr_frame, cr_preview) = load_csv(&cr_path).expect("el CSV solo-CR debe cargar");
    let (lf_frame, _) = load_csv(&lf_path).expect("el CSV LF debe cargar");
    assert_eq!(cr_preview.row_count, 3);
    assert!(
        cr_frame.equals(&lf_frame),
        "mismas filas y valores que su equivalente LF"
    );

    let (_, source_preview, source_rows) =
        source_backed_load(&cr_path, "csv", || false).expect("la carga en disco también");
    assert_eq!(source_rows, 3);
    assert_eq!(source_preview.rows[2][0].as_deref(), Some("La Vega"));

    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("desde_cr.csv");
    let size = fs::metadata(&cr_path).unwrap().len();
    export_source_backed_csv_atomic(
        &cr_path,
        size,
        test_source_format(&cr_path),
        &destination,
        |_, _| {},
        || false,
    )
    .expect("la exportación desde la fuente (DuckDB) también");
    let exported = read_delimited_frame(&destination, "csv").unwrap();
    assert!(
        exported.equals(&lf_frame),
        "la copia exportada conserva las 3 filas"
    );
}

fn windows_1252_csv() -> TempFixture {
    // «Provincia;Población;Año;Importe (€)» as Excel for Windows saves it.
    let mut bytes = b"Provincia;Poblaci\xf3n;A\xf1o;Importe (\x80)\r\n".to_vec();
    bytes.extend_from_slice(
        b"San Jos\xe9 de Ocoa;59.544;2022;98,10\r\nSantiago;1.074.684;2022;1.234,50\r\n",
    );
    // QA-39: the folder goes with the fixture; `.keep()` left it behind.
    let path = TempFixture::in_directory(tempfile::tempdir().unwrap(), "excel_es_ansi.csv");
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn windows_1252_csv_is_reported_with_a_decoded_example_instead_of_a_bare_error() {
    // RV20 / FUN-02: the review must be able to propose a conversion.
    let path = windows_1252_csv();
    let error = delimited_header_review(&path, "csv").expect_err("no es UTF-8");
    let example = error
        .strip_prefix(LEGACY_ENCODING_PREFIX)
        .unwrap_or_else(|| panic!("falta el prefijo estructurado: {error}"));
    assert_eq!(example, "Provincia;Población;Año;Importe (€)");
}

#[test]
fn windows_1252_byte_after_the_sample_is_reported_with_the_same_prefix() {
    // OnlineRetail: the first invalid byte («£» = 0xA3) appears after 64 KiB,
    // so the header review passes and the full read failed in English.
    let mut bytes = b"producto,precio\n".to_vec();
    while bytes.len() < (DELIMITED_SAMPLE_BYTES as usize) + 1024 {
        bytes.extend_from_slice(b"TAZA BLANCA,2.55\n");
    }
    bytes.extend_from_slice(b"VALE REGALO \xa340,40.00\n");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ventas.csv");
    fs::write(&path, bytes).unwrap();

    delimited_header_review(&path, "csv").expect("la muestra es ASCII");
    let error = load_csv(&path).expect_err("el archivo completo no es UTF-8");
    assert!(error.starts_with(LEGACY_ENCODING_PREFIX), "{error}");
}

#[test]
fn stale_utf8_conversion_copies_are_removed_at_startup() {
    // A forced close skips TempDir cleanup, leaving copies of the person's
    // data in the temp folder; startup removes them (single instance).
    let temp = tempfile::tempdir().unwrap();
    for name in ["columnia-utf8-a1", "columnia-utf8-b2"] {
        fs::create_dir(temp.path().join(name)).unwrap();
        fs::write(temp.path().join(name).join("ventas.csv"), "datos").unwrap();
    }
    fs::create_dir(temp.path().join("otra-app-utf8")).unwrap();
    fs::write(
        temp.path().join("columnia-utf8-archivo.txt"),
        "no es carpeta",
    )
    .unwrap();

    // A start-up sweep that began before these copies keeps them.
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    assert_eq!(remove_stale_converted_sources(temp.path(), earlier), 0);
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    assert_eq!(remove_stale_converted_sources(temp.path(), later), 2);
    assert!(!temp.path().join("columnia-utf8-a1").exists());
    assert!(
        temp.path().join("otra-app-utf8").exists(),
        "solo las carpetas propias"
    );
    assert!(temp.path().join("columnia-utf8-archivo.txt").exists());
}

#[test]
fn windows_1252_conversion_writes_a_utf8_copy_that_loads_and_keeps_the_original() {
    let path = windows_1252_csv();
    let original = fs::read(&path).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let converted = directory.path().join("excel_es_ansi.csv");

    let bytes = convert_windows_1252_file(&path, &converted, &|| false).expect("conversión");
    assert_eq!(bytes, fs::metadata(&converted).unwrap().len());
    assert_eq!(fs::read(&path).unwrap(), original, "el original no cambia");

    let review = delimited_header_review(&converted, "csv").expect("la copia es UTF-8");
    assert_eq!(review.delimiter, ";");
    let (frame, _) = load_csv(&converted).expect("la copia carga");
    assert_eq!(frame.get_column_names()[1].as_str(), "Población");
    assert_eq!(frame.get_column_names()[3].as_str(), "Importe (€)");
    assert_eq!(
        frame.column("Provincia").unwrap().str().unwrap().get(0),
        Some("San José de Ocoa")
    );
    assert!(
        convert_windows_1252_file(&path, &converted, &|| true).is_err(),
        "respeta la cancelación"
    );
}

#[test]
fn source_backed_load_keeps_only_schema_while_preparing_the_preview() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");

    let (schema, preview, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");

    assert_eq!(schema.height(), 0);
    assert_eq!(schema.width(), 2);
    assert_eq!(row_count, 2);
    assert_eq!(preview.row_count, 2);
    assert_eq!(preview.rows[0][0].as_deref(), Some("Santo Domingo"));
    assert_eq!(preview.rows[1][1].as_deref(), Some("28"));
}

#[test]
fn loads_json_variants_through_private_parquet_snapshots() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let variants = [
        ("json", r#"[{"id":1,"name":"Ana"},{"id":2,"name":"Luis"}]"#),
        (
            "jsonl",
            "{\"id\":1,\"name\":\"Ana\"}\n{\"id\":2,\"name\":\"Luis\"}\n",
        ),
        (
            "ndjson",
            "{\"id\":1,\"name\":\"Ana\"}\n{\"id\":2,\"name\":\"Luis\"}\n",
        ),
    ];

    for (extension, contents) in variants {
        assert!(should_defer_source_load(
            extension,
            SOURCE_BACKED_LOAD_THRESHOLD_BYTES
        ));
        let source = directory.path().join(format!("large.{extension}"));
        fs::write(&source, contents).expect("se debe escribir el JSON temporal");
        let snapshot = directory.path().join(format!("{extension}.parquet"));
        let (schema, preview, row_count) = source_backed_json_load(&source, &snapshot, || false)
            .expect("el JSON debe abrirse mediante snapshot");

        assert_eq!(schema.height(), 0);
        assert_eq!(schema.width(), 2);
        assert_eq!(row_count, 2);
        assert_eq!(preview.row_count, 2);
        assert_eq!(preview.rows[0][1].as_deref(), Some("Ana"));
        assert_eq!(preview.rows[1][1].as_deref(), Some("Luis"));
        let restored = read_parquet_frame(&snapshot).expect("el snapshot debe ser legible");
        assert_eq!(restored.height(), 2);
        assert_eq!(restored.width(), 2);
    }

    let recipe_source = directory.path().join("recipe.json");
    fs::write(
        &recipe_source,
        r#"[{"id":1,"name":"Ana"},{"id":2,"name":"Luis"}]"#,
    )
    .expect("se debe escribir el JSON de receta");
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let recipe_snapshot = history.directory.path().join("recipe-source.parquet");
    let (schema, _, row_count) =
        source_backed_json_load(&recipe_source, &recipe_snapshot, || false)
            .expect("el JSON de receta debe abrirse mediante snapshot");
    let file_size_bytes = fs::metadata(&recipe_source)
        .expect("la fuente de receta debe existir")
        .len();
    let mut dataset = LoadedDataset {
        source_path: Some(recipe_source.clone()),
        file_name: "recipe.json".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    dataset.history.source_snapshot_path = Some(recipe_snapshot.clone());
    let recipe = TransformRecipe {
        filters: vec![RecipeFilter {
            column: "id".to_owned(),
            operator: RecipeFilterOperator::Eq,
            value: Some("2".to_owned()),
        }],
        ..TransformRecipe::default()
    };
    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta JSON source-backed debe publicarse");
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar un snapshot Parquet");
    let output = read_parquet_frame(output_path).expect("la receta debe escribir Parquet");
    assert_eq!(result.removed_row_count, 1);
    assert_eq!(output.height(), 1);
    assert_eq!(
        output.column("name").unwrap().str().unwrap().get(0),
        Some("Luis")
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert!(!recipe_snapshot.exists());
    assert!(dataset.history.source_snapshot_path.is_none());
    assert_eq!(dataset.history.entries.len(), 2);
    assert!(dataset
        .history
        .entries
        .iter()
        .all(|entry| entry.path.exists()));

    let cancelled_source = directory.path().join("cancelled.json");
    fs::write(&cancelled_source, variants[0].1).expect("se debe escribir el JSON cancelado");
    let cancelled_snapshot = directory.path().join("cancelled.parquet");
    let cancellation = source_backed_json_load(&cancelled_source, &cancelled_snapshot, || true)
        .expect_err("la apertura cancelada debe detenerse antes de escribir");
    assert_eq!(cancellation, OPERATION_CANCELLED_MESSAGE);
    assert!(!cancelled_snapshot.exists());
}

#[test]
fn removes_empty_rows_from_source_backed_snapshot_with_reversible_history() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("empty-rows.json");
    fs::write(
        &source,
        r#"[{"id":1,"name":"Ana","_cambios":"Previo"},{"id":null,"name":"   ","_cambios":null},{"id":2,"name":"Luis","_cambios":null}]"#,
    )
    .expect("se debe escribir el JSON de filas vacías");
    let source_snapshot = directory.path().join("source.parquet");
    let (schema, _, row_count) = source_backed_json_load(&source, &source_snapshot, || false)
        .expect("el JSON debe abrirse mediante snapshot");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut history = HistoryManager::deferred().expect("el historial debe inicializarse");
    history.source_snapshot_path = Some(source_snapshot);
    let mut dataset = LoadedDataset {
        source_path: Some(source.clone()),
        file_name: "empty-rows.json".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let mutation = remove_empty_rows_source_backed(&mut dataset)
        .expect("la limpieza source-backed debe ejecutarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(mutation.affected_row_count, 1);
    assert_eq!(mutation.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert!(dataset.history.snapshots_enabled);
    assert!(dataset.history.state().can_undo);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar el snapshot actual");
    let current = read_parquet_frame(current_path).expect("el snapshot limpio debe ser legible");
    assert_eq!(current.height(), 2);
    assert_eq!(
        current.column("name").unwrap().str().unwrap().get(1),
        Some("Luis")
    );
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        Some("Previo; Eliminar filas completamente vacías")
    );

    let undo = undo_dataset(&mut dataset).expect("la limpieza debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 3);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    let redo = redo_dataset(&mut dataset).expect("la limpieza debe poder rehacerse");
    assert_eq!(redo.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_cleanups_remove_duplicates_and_columns_with_reversible_history() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("cleanup.json");
    fs::write(
        &source,
        r#"[
            {"id":1,"name":"Ana","constant":"same","gappy":"x","empty":null,"sparse":"keep","_cambios":"base-1"},
            {"id":1,"name":"Ana","constant":"same","gappy":"x","empty":null,"sparse":"keep","_cambios":"base-1"},
            {"id":2,"name":"Luis","constant":"same","gappy":null,"empty":null,"sparse":null,"_cambios":"base-2"},
            {"id":3,"name":"Marta","constant":"same","gappy":"x","empty":null,"sparse":null,"_cambios":"base-3"},
            {"id":4,"name":"Pablo","constant":"same","gappy":"x","empty":null,"sparse":null,"_cambios":"base-4"},
            {"id":5,"name":"Rosa","constant":"same","gappy":"x","empty":null,"sparse":null,"_cambios":"base-5"}
        ]"#,
    )
    .expect("se debe escribir el JSON de limpieza");
    let source_snapshot = directory.path().join("source.parquet");
    let (schema, _, row_count) = source_backed_json_load(&source, &source_snapshot, || false)
        .expect("el JSON debe abrirse mediante snapshot");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut history = HistoryManager::deferred().expect("el historial debe inicializarse");
    history.source_snapshot_path = Some(source_snapshot);
    let mut dataset = LoadedDataset {
        source_path: Some(source),
        file_name: "cleanup.json".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let duplicates = remove_duplicates_source_backed(&mut dataset)
        .expect("los duplicados source-backed deben procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(duplicates.affected_row_count, 1);
    assert_eq!(duplicates.dataset.row_count, 5);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);

    let high_null = remove_columns_source_backed(
        &mut dataset,
        SourceBackedColumnCleanup::HighNull,
        "Eliminar columnas con alta nulidad",
    )
    .expect("las columnas con alta nulidad deben procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(high_null.removed_columns, vec!["sparse"]);

    let constants = remove_columns_source_backed(
        &mut dataset,
        SourceBackedColumnCleanup::Constant,
        "Eliminar columnas constantes",
    )
    .expect("las columnas constantes deben procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(constants.removed_columns, vec!["constant"]);

    let empty = remove_columns_source_backed(
        &mut dataset,
        SourceBackedColumnCleanup::Empty,
        "Eliminar columnas completamente vacías",
    )
    .expect("las columnas vacías deben procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(empty.removed_columns, vec!["empty"]);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot final debe ser legible");
    // FUN-71: `gappy` has one value and a gap, so it is not constant.
    assert_eq!(
        current.get_column_names(),
        &["id", "name", "gappy", "_cambios"]
    );
    assert_eq!(current.height(), 5);
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        Some("base-1; Eliminar filas duplicadas; Eliminar columnas con alta nulidad; Eliminar columnas constantes; Eliminar columnas completamente vacías")
    );
    assert!(dataset.history.state().can_undo);

    let undo = undo_dataset(&mut dataset).expect("la última limpieza debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 5);
    assert!(dataset.source_backed);
    assert!(dataset
        .frame
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "empty"));
}

#[test]
fn source_backed_near_duplicate_cleanup_matches_eager_and_preserves_exact_repeats() {
    let path = temporary_csv(
        "name,city,amount\nAna,Santo Domingo,1\n ana , santo   domingo ,1\nAna,Santo Domingo,1\nLuis,Santiago,2\nluis,Santiago,2\nMarta,Santiago,3\n",
    );
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "near-duplicates.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let (expected, expected_removed) =
        remove_near_duplicate_rows(&source_frame).expect("la ruta eager debe procesarse");

    let mutation = remove_near_duplicates_source_backed(&mut dataset)
        .expect("la limpieza source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(mutation.affected_row_count, expected_removed);
    assert_eq!(mutation.dataset.row_count, expected.height());
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar el snapshot actual");
    let output = read_parquet_frame(output_path).expect("el resultado debe ser legible");
    assert!(output.equals_missing(&expected));
    assert_eq!(output.height(), 4);
    assert_eq!(
        output.column("name").unwrap().str().unwrap().get(2),
        Some("Luis")
    );
}

#[test]
fn source_backed_safe_corrections_combine_trim_and_renames() {
    let path = temporary_csv("Año Venta,city\n1,\" Bogotá \"\n2,\" Santo Domingo \"\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "safe-corrections.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let (expected, expected_rows, expected_cells, expected_removed_rows, expected_renames) =
        safe_corrected_frame(&source_frame, true, true, false, false)
            .expect("la ruta eager debe procesarse");

    let result = source_backed_safe_corrections(&mut dataset, true, true, false, false)
        .expect("las correcciones source-backed deben procesarse")
        .expect("la fuente debe ser compatible");
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(result.dataset.row_count, expected.height());
    assert_eq!(result.affected_row_count, expected_rows);
    assert_eq!(result.changed_cell_count, expected_cells);
    assert_eq!(result.renames, expected_renames);
    assert_eq!(result.removed_row_count, expected_removed_rows);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("las correcciones deben conservar el snapshot actual");
    let output = read_parquet_frame(output_path).expect("el resultado debe ser legible");
    assert!(output.equals_missing(&expected));
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(0),
        Some("Bogotá")
    );
}

#[test]
fn source_backed_safe_corrections_respect_options_and_skip_an_empty_plan() {
    let path = temporary_csv("Año Venta,city\n1,\" Bogotá \"\n2,\" Santo Domingo \"\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let new_dataset = || LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "safe-corrections.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };

    let mut trim_only = new_dataset();
    let trim_result = source_backed_safe_corrections(&mut trim_only, true, false, false, false)
        .expect("el recorte source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    let trimmed = read_parquet_frame(
        trim_only
            .source_path
            .as_deref()
            .expect("el resultado debe conservar el snapshot actual"),
    )
    .expect("el resultado de recorte debe ser legible");
    assert_eq!(
        trimmed
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["Año Venta", "city"]
    );
    assert_eq!(
        trimmed.column("city").unwrap().str().unwrap().get(0),
        Some("Bogotá")
    );
    assert_eq!(trim_result.changed_cell_count, 2);
    assert_eq!(trim_result.renamed_column_count, 0);
    assert_eq!(trim_result.renames, Vec::<ColumnRename>::new());
    assert_eq!(trim_only.history.entries.len(), 2);
    assert_eq!(trim_only.history.cursor, 1);

    let mut rename_only = new_dataset();
    let rename_result = source_backed_safe_corrections(&mut rename_only, false, true, false, false)
        .expect("la normalización source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    let renamed = read_parquet_frame(
        rename_only
            .source_path
            .as_deref()
            .expect("el resultado debe conservar el snapshot actual"),
    )
    .expect("el resultado de normalización debe ser legible");
    assert_eq!(
        renamed
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["ano_venta", "city"]
    );
    assert_eq!(
        renamed.column("city").unwrap().str().unwrap().get(0),
        Some(" Bogotá ")
    );
    assert_eq!(rename_result.changed_cell_count, 0);
    assert_eq!(rename_result.renamed_column_count, 1);
    assert_eq!(rename_result.renames[0].from, "Año Venta");
    assert_eq!(rename_result.renames[0].to, "ano_venta");
    assert_eq!(rename_only.history.entries.len(), 2);
    assert_eq!(rename_only.history.cursor, 1);

    let mut empty_plan = new_dataset();
    let empty_result = source_backed_safe_corrections(&mut empty_plan, false, false, false, false)
        .expect("el plan vacío debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(empty_result.changed_cell_count, 0);
    assert_eq!(empty_result.renamed_column_count, 0);
    assert_eq!(empty_plan.history.entries.len(), 0);
    assert_eq!(empty_plan.history.cursor, 0);
    assert_eq!(empty_plan.row_count, row_count);
    assert_eq!(empty_plan.source_path.as_deref(), Some(path.as_path()));
    assert!(empty_plan.source_backed);
}

#[test]
fn source_backed_safe_plan_trims_then_removes_exact_duplicates_in_one_revision() {
    let path = temporary_csv("city,value\n\" Ana \",1\nAna,1\nLuis,2\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "safe-plan-duplicates.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let (expected, expected_rows, expected_cells, expected_removed, _) =
        safe_corrected_frame(&source_frame, true, false, false, true)
            .expect("el plan eager debe aplicarse");

    let result = source_backed_safe_corrections(&mut dataset, true, false, false, true)
        .expect("el plan source-backed debe aplicarse")
        .expect("el CSV debe poder procesarse source-backed");

    assert_eq!(expected_removed, 1);
    assert_eq!(result.removed_row_count, expected_removed);
    assert_eq!(result.affected_row_count, expected_rows);
    assert_eq!(result.changed_cell_count, expected_cells);
    assert_eq!(result.dataset.row_count, 2);
    assert_eq!(dataset.history.entries.len(), 2);
    assert_eq!(dataset.history.cursor, 1);
    let output = read_parquet_frame(
        dataset
            .source_path
            .as_deref()
            .expect("el plan debe conservar la fuente actual"),
    )
    .expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(0),
        Some("Ana")
    );
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(1),
        Some("Luis")
    );
}

#[test]
fn source_backed_safe_corrections_count_trim_and_sentinels_once_per_source_cell() {
    let path =
        temporary_csv("city,notes\n\" Bogotá \",\" N/A \"\n\" Santo Domingo \",keep\nplain,null\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "safe-corrections-sentinels.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };

    let result = source_backed_safe_corrections(&mut dataset, true, false, true, false)
        .expect("el plan source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(result.changed_cell_count, 4);
    assert_eq!(result.affected_row_count, 3);
    assert_eq!(result.renamed_column_count, 0);
    assert_eq!(dataset.history.entries.len(), 2);
    assert_eq!(dataset.history.cursor, 1);

    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el plan debe conservar un snapshot source-backed");
    let output = read_parquet_frame(output_path).expect("el resultado debe ser legible");
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(0),
        Some("Bogotá")
    );
    assert_eq!(output.column("notes").unwrap().str().unwrap().get(0), None);
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(1),
        Some("Santo Domingo")
    );
    assert_eq!(output.column("notes").unwrap().str().unwrap().get(2), None);

    let mut no_op = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "safe-corrections-sentinels.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial no-op debe inicializarse"),
    };
    let no_op_result = source_backed_safe_corrections(&mut no_op, false, false, false, false)
        .expect("un plan source-backed sin opciones debe ser válido")
        .expect("la fuente debe seguir siendo compatible");
    assert_eq!(no_op_result.changed_cell_count, 0);
    assert_eq!(no_op_result.affected_row_count, 0);
    assert_eq!(no_op_result.renamed_column_count, 0);
    assert_eq!(no_op.history.entries.len(), 0);
    assert_eq!(no_op.history.cursor, 0);
    assert_eq!(no_op.source_path.as_deref(), Some(path.as_path()));
}

#[test]
fn source_backed_privacy_column_cleanup_keeps_audit_and_history() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("privacy-cleanup.json");
    fs::write(
        &source,
        r#"[
            {"customer_id":"a-1","email":"ana@example.com","amount":10,"_cambios":"base-1"},
            {"customer_id":"b-2","email":"luis@example.com","amount":20,"_cambios":"base-2"}
        ]"#,
    )
    .expect("se debe escribir el JSON de privacidad");
    let source_snapshot = directory.path().join("source.parquet");
    let (schema, _, row_count) = source_backed_json_load(&source, &source_snapshot, || false)
        .expect("el JSON debe abrirse mediante snapshot");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut history = HistoryManager::deferred().expect("el historial debe inicializarse");
    history.source_snapshot_path = Some(source_snapshot);
    let mut dataset = LoadedDataset {
        source_path: Some(source),
        file_name: "privacy-cleanup.json".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let identifiers = remove_columns_source_backed(
        &mut dataset,
        SourceBackedColumnCleanup::Identifier,
        "Retirar columnas identificadoras",
    )
    .expect("las columnas identificadoras deben procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(identifiers.removed_columns, vec!["customer_id"]);

    let personal = remove_columns_source_backed(
        &mut dataset,
        SourceBackedColumnCleanup::Personal,
        "Retirar datos personales detectados",
    )
    .expect("las columnas personales deben procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(personal.removed_columns, vec!["email"]);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(current.get_column_names(), &["amount", "_cambios"]);
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        Some("base-1; Retirar columnas identificadoras; Retirar datos personales detectados")
    );
    assert!(dataset.history.state().can_undo);

    let undo = undo_dataset(&mut dataset).expect("el retiro personal debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 2);
    assert!(dataset
        .frame
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "email"));
}

#[test]
fn source_backed_personal_mask_counts_changes_without_materializing_rows() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("mask.json");
    fs::write(
        &source,
        r#"[
            {"email":"[REDACTED]","name":"Ana","amount":10,"_cambios":"base-1"},
            {"email":"luis@example.com","name":"Luis","amount":20,"_cambios":"base-2"}
        ]"#,
    )
    .expect("se debe escribir el JSON de máscara");
    let source_snapshot = directory.path().join("source.parquet");
    let (schema, _, row_count) = source_backed_json_load(&source, &source_snapshot, || false)
        .expect("el JSON debe abrirse mediante snapshot");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut history = HistoryManager::deferred().expect("el historial debe inicializarse");
    history.source_snapshot_path = Some(source_snapshot);
    let mut dataset = LoadedDataset {
        source_path: Some(source),
        file_name: "mask.json".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let result = mask_personal_values_source_backed(&mut dataset)
        .expect("la máscara source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(result.changed_cell_count, 3);
    assert_eq!(result.changed_column_count, 2);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la máscara debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.column("email").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        current.column("email").unwrap().str().unwrap().get(1),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        Some("base-1; Proteger valores personales detectados")
    );
    let undo = undo_dataset(&mut dataset).expect("la máscara debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 2);
    assert!(dataset.source_backed);
    let undone_path = dataset
        .source_path
        .as_deref()
        .expect("el undo debe conservar el snapshot actual");
    let undone = read_parquet_frame(undone_path).expect("el snapshot deshecho debe ser legible");
    assert_eq!(
        undone.column("email").unwrap().str().unwrap().get(1),
        Some("luis@example.com")
    );
}

#[test]
fn source_backed_schema_changes_normalize_names_and_enable_audit_reversibly() {
    let source = temporary_csv("Customer ID,customer-id,Name\na-1,1,Ana\nb-2,2,Luis\n");
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "headers.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let normalized = normalize_column_names_source_backed(&mut dataset)
        .expect("la normalización source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(normalized.renamed_column_count, 3);
    assert_eq!(normalized.renames[0].from, "Customer ID");
    assert_eq!(normalized.renames[0].to, "customer_id");
    assert_eq!(normalized.renames[1].to, "customer_id_2");

    let audit = enable_row_audit_source_backed(&mut dataset)
        .expect("la trazabilidad source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(audit.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la trazabilidad debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.get_column_names(),
        &["customer_id", "customer_id_2", "name", "_cambios"]
    );
    assert_eq!(
        current.column("customer_id").unwrap().str().unwrap().get(0),
        Some("a-1")
    );
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        None
    );

    let undo = undo_dataset(&mut dataset).expect("la trazabilidad debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert!(!dataset
        .frame
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "_cambios"));
    let redo = redo_dataset(&mut dataset).expect("la trazabilidad debe poder rehacerse");
    assert_eq!(redo.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert!(dataset
        .frame
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "_cambios"));
}

#[test]
fn source_backed_text_cleaning_streams_trim_sentinels_and_normalization() {
    let source =
        temporary_csv("name,notes,amount\n\"  Ana  \",N/A,1\n\" Bob \",\"  Café  \",2\nLuis,?,3\n");
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "text.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    enable_row_audit_source_backed(&mut dataset)
        .expect("la trazabilidad debe poder activarse antes de limpiar texto")
        .expect("la fuente debe ser compatible");

    let trimmed = source_backed_text_cleaning(
        &mut dataset,
        Some(&["name".to_owned(), "notes".to_owned()]),
        TextCleaningMode::Trim,
    )
    .expect("el recorte source-backed debe procesarse")
    .expect("la fuente debe ser compatible");
    assert_eq!(trimmed.affected_row_count, 2);
    assert_eq!(trimmed.changed_cell_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("el recorte debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.column("name").unwrap().str().unwrap().get(0),
        Some("Ana")
    );
    assert_eq!(
        current.column("notes").unwrap().str().unwrap().get(1),
        Some("Café")
    );
    assert_eq!(
        current.column("_cambios").unwrap().str().unwrap().get(0),
        Some("Recortar espacios")
    );

    let sentinels = source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::Sentinels)
        .expect("los centinelas source-backed deben procesarse")
        .expect("la fuente debe seguir siendo compatible");
    assert_eq!(sentinels.affected_row_count, 2);
    assert_eq!(sentinels.changed_cell_count, 2);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("los centinelas deben conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(current.column("notes").unwrap().str().unwrap().get(0), None);
    assert_eq!(current.column("notes").unwrap().str().unwrap().get(2), None);

    let normalized = source_backed_text_cleaning(
        &mut dataset,
        Some(&["notes".to_owned()]),
        TextCleaningMode::Normalize {
            remove_accents: true,
        },
    )
    .expect("la normalización source-backed debe procesarse")
    .expect("la fuente debe seguir siendo compatible");
    assert_eq!(normalized.affected_row_count, 1);
    assert_eq!(normalized.changed_cell_count, 1);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la normalización debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.column("notes").unwrap().str().unwrap().get(1),
        Some("cafe")
    );
}

#[test]
fn source_backed_boolean_normalization_preserves_the_candidate_threshold() {
    let source = temporary_csv(
        "flag,note\nYES,a\nno,b\nSí,c\ntrue,d\nfalse,e\nyes,f\nno,g\nTRUE,h\nFalse,i\nmaybe,j\n",
    );
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "boolean.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let normalized = source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::Booleans)
        .expect("la normalización booleana source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(normalized.affected_row_count, 7);
    assert_eq!(normalized.changed_cell_count, 7);
    assert_eq!(normalized.changed_columns[0].name, "flag");
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la normalización debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    let flag = current.column("flag").unwrap().str().unwrap();
    assert_eq!(flag.get(0), Some("true"));
    assert_eq!(flag.get(1), Some("false"));
    assert_eq!(flag.get(2), Some("true"));
    assert_eq!(flag.get(9), Some("maybe"));
}

#[test]
fn source_backed_invalid_type_cleanup_matches_eager_inference_without_rows_in_memory() {
    let source = temporary_csv(
        "created_at,amount,ratio,flag,note\n2024-01-01,1,1.5,yes,keep\n2024-01-02,2,2.5,no,keep\n2024-01-03,3,3.5,si,keep\n2024-01-04,4,4.5,true,keep\n2024-01-05,5,5.5,false,keep\n2024-01-06,6,6.5,yes,keep\n2024-01-07,7,7.5,no,keep\n2024-01-08,8,8.5,TRUE,keep\n2024-01-09,9,9.5,False,keep\nsin fecha,x,invalid,maybe,keep\n",
    );
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "invalid-types.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let result =
        source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::NullifyInvalidTypes)
            .expect("la limpieza de tipos source-backed debe procesarse")
            .expect("la fuente debe ser compatible");
    assert_eq!(result.affected_row_count, 1);
    assert_eq!(result.changed_cell_count, 4);
    assert_eq!(result.changed_columns[0].name, "created_at");
    assert_eq!(result.changed_columns[1].name, "amount");
    assert_eq!(result.changed_columns[2].name, "ratio");
    assert_eq!(result.changed_columns[3].name, "flag");
    assert_eq!(dataset.frame.height(), 0);

    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    let dates = current.column("created_at").unwrap().str().unwrap();
    assert_eq!(dates.get(0), Some("2024-01-01"));
    assert_eq!(dates.get(8), Some("2024-01-09"));
    assert_eq!(dates.get(9), None);
    assert_eq!(
        current.column("amount").unwrap().str().unwrap().get(9),
        None
    );
    assert_eq!(current.column("ratio").unwrap().str().unwrap().get(9), None);
    assert_eq!(current.column("flag").unwrap().str().unwrap().get(9), None);
    assert_eq!(
        current.column("note").unwrap().str().unwrap().get(0),
        Some("keep")
    );
}

#[test]
fn source_backed_encoding_fix_handles_safe_mojibake_without_rows_in_memory() {
    let source =
        temporary_csv("city,quote\nBogotÃ¡,â€œholaâ€”\nMÃ¡laga,â€™\nSanto Domingo,normal\n");
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "encoding.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let result = source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::FixEncoding)
        .expect("la corrección source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(result.affected_row_count, 2);
    assert_eq!(result.changed_cell_count, 4);
    assert_eq!(dataset.frame.height(), 0);

    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la corrección debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    let city = current.column("city").unwrap().str().unwrap();
    let quote = current.column("quote").unwrap().str().unwrap();
    assert_eq!(city.get(0), Some("Bogotá"));
    assert_eq!(city.get(1), Some("Málaga"));
    assert_eq!(quote.get(0), Some("“hola—"));
    assert_eq!(quote.get(1), Some("’"));
    assert_eq!(quote.get(2), Some("normal"));
}

#[test]
fn source_backed_encoding_fix_falls_back_for_unsafe_values() {
    let source = temporary_csv("city\nBogotÃ¡ 😀\nSanto Domingo\n");
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "unsafe-encoding.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    assert!(
        source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::FixEncoding)
            .expect("el fallback debe resolverse sin error")
            .is_none()
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_inferred_numeric_and_date_casts_keep_safe_columns_lazy() {
    let source = temporary_csv(
        "amount,when,code\n10,2024-01-02,001\n20,2024-02-03,002\n30,2024-03-04,003\n",
    );
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "inferred.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let numeric = source_backed_numeric_cast(&mut dataset)
        .expect("la conversión numérica source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(numeric.affected_row_count, 3);
    assert_eq!(numeric.changed_cell_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la conversión numérica debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(current.column("amount").unwrap().dtype(), &DataType::Int64);
    assert_eq!(current.column("code").unwrap().dtype(), &DataType::String);
    assert_eq!(
        current.column("code").unwrap().str().unwrap().get(0),
        Some("001")
    );

    let dates = source_backed_date_parsing(&mut dataset)
        .expect("la interpretación de fechas source-backed debe procesarse")
        .expect("la fuente debe seguir siendo compatible");
    assert_eq!(dates.affected_row_count, 3);
    assert_eq!(dates.changed_cell_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la interpretación debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert!(matches!(
        current.column("when").unwrap().dtype(),
        DataType::Datetime(_, None)
    ));
    assert_eq!(
        current.column("amount").unwrap().i64().unwrap().get(2),
        Some(30)
    );
}

/// FUN-01: a column that is 95 % numeric converts, and the two non-numeric
/// cells it leaves empty are counted in both engines.
#[test]
fn numeric_cast_counts_the_cells_it_leaves_empty_in_both_engines() {
    let mut csv = String::from("importe\n");
    for index in 0..95 {
        csv.push_str(&format!("{index}\n"));
    }
    csv.push_str("pendiente\npendiente\n");
    let source = temporary_csv(&csv);

    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let (_, _, changed_cells, changed_columns) =
        cast_inferred_numeric_columns(&frame).expect("la conversión debe completarse");
    assert_eq!(changed_cells, 95);
    assert_eq!(changed_columns[0].changed_cell_count, 95);
    assert_eq!(changed_columns[0].nullified_cell_count, 2);
    let serialized = serde_json::to_value(&changed_columns[0]).unwrap();
    assert_eq!(serialized["nullifiedCellCount"], 2);

    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "importe.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let result = source_backed_numeric_cast(&mut dataset)
        .expect("la conversión source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(result.changed_cell_count, 95);
    assert_eq!(result.changed_columns[0].nullified_cell_count, 2);
}

#[test]
fn date_parsing_counts_the_cells_it_leaves_empty() {
    let mut csv = String::from("fecha\n");
    for day in 1..=28 {
        for month in 1..=12 {
            csv.push_str(&format!("2024-{month:02}-{day:02}\n"));
        }
    }
    csv.push_str("sin fecha\n");
    let source = temporary_csv(&csv);
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let frame = frame
        .lazy()
        .with_column(col("fecha").cast(DataType::String))
        .collect()
        .expect("la fecha debe quedar como texto");
    let (_, _, changed_cells, changed_columns) =
        parse_inferred_date_columns(&frame).expect("la interpretación debe completarse");
    assert_eq!(changed_cells, 336);
    assert_eq!(changed_columns[0].nullified_cell_count, 1);
}

#[test]
fn source_backed_imputation_matches_eager_replacements_without_rows_in_memory() {
    let source = temporary_csv("amount,category\n10,x\n,\n30,x\n");
    let (schema, _, row_count) = source_backed_load(&source, "csv", || false)
        .expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&source).expect("la fuente debe existir").len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "imputation.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    source_backed_numeric_cast(&mut dataset)
        .expect("la conversión numérica previa debe procesarse")
        .expect("la fuente debe ser compatible");
    let categorical = source_backed_imputation(&mut dataset, true)
        .expect("la imputación categórica source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(categorical.affected_row_count, 1);
    assert_eq!(categorical.changed_cell_count, 1);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la imputación debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.column("category").unwrap().str().unwrap().get(1),
        Some("Desconocido")
    );

    let numeric = source_backed_imputation(&mut dataset, false)
        .expect("la imputación conservadora source-backed debe procesarse")
        .expect("la fuente debe seguir siendo compatible");
    assert_eq!(numeric.affected_row_count, 1);
    assert_eq!(numeric.changed_cell_count, 1);
    assert_eq!(dataset.frame.height(), 0);
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la imputación numérica debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    assert_eq!(
        current.column("amount").unwrap().i64().unwrap().get(1),
        Some(10)
    );
    assert_eq!(
        current.column("category").unwrap().str().unwrap().get(1),
        Some("Desconocido")
    );
}

/// AUD-111: the source-backed median keeps integers above 2^53 exact (no
/// detour through DOUBLE) and matches the in-memory path, floats included.
#[test]
fn source_backed_imputation_median_keeps_integers_above_2_pow_53() {
    let frame = df!(
        "big" => [Some(9_007_199_254_740_993_i64), Some(9_007_199_254_740_995), None, Some(9_007_199_254_740_997)],
        "ratio" => [Some(1.5_f64), Some(2.5), None, Some(10.5)]
    )
    .unwrap();
    let (eager, _, _, _) = impute_missing_values_in_frame(&frame).unwrap();
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let mut dataset = source_backed_parquet_dataset(directory.path(), &frame);
    source_backed_imputation(&mut dataset, false)
        .expect("la imputación source-backed debe procesarse")
        .expect("la fuente debe ser compatible");
    let current_path = dataset
        .source_path
        .as_deref()
        .expect("la imputación debe conservar el snapshot actual")
        .to_owned();
    let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
    let big = current.column("big").unwrap().i64().unwrap();
    assert_eq!(big.get(2), Some(9_007_199_254_740_995));
    assert_eq!(
        big.get(2),
        eager.column("big").unwrap().i64().unwrap().get(2)
    );
    let ratio = current.column("ratio").unwrap().f64().unwrap();
    assert_eq!(ratio.get(2), Some(2.5));
    assert_eq!(
        ratio.get(2),
        eager.column("ratio").unwrap().f64().unwrap().get(2)
    );
}

#[test]
fn source_backed_direct_outlier_modes_match_eager_without_rows_in_memory() {
    for action in [
        OutlierAction::Cap,
        OutlierAction::Impute,
        OutlierAction::Drop,
    ] {
        let path = temporary_csv("amount,group\n1,A\n2,A\n3,A\n4,A\n100,A\n");
        let (schema, _, row_count) = source_backed_load(&path, "csv", || false)
            .expect("la fuente debe inspeccionarse en disco");
        let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
        let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "direct-outliers.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history,
        };

        source_backed_numeric_cast(&mut dataset)
            .expect("la conversión numérica previa debe procesarse")
            .expect("la fuente debe ser compatible");
        let current_path = dataset
            .source_path
            .as_deref()
            .expect("la conversión debe conservar un snapshot actual")
            .to_owned();
        let current = read_parquet_frame(&current_path).expect("el snapshot debe ser legible");
        let (expected, expected_rows, expected_cells) = match action {
            OutlierAction::Cap => {
                let (frame, rows, cells, _) =
                    apply_outlier_mode(&current, OutlierMode::Cap).unwrap();
                (frame, rows, cells)
            }
            OutlierAction::Impute => {
                let (frame, rows, cells, _) = impute_outlier_values_in_frame(&current).unwrap();
                (frame, rows, cells)
            }
            OutlierAction::Drop => {
                let (frame, rows, cells, _) =
                    apply_outlier_mode(&current, OutlierMode::Drop).unwrap();
                (frame, rows, cells)
            }
        };

        let label = match action {
            OutlierAction::Cap => "Limitar outliers con IQR",
            OutlierAction::Impute => "Imputación de outliers",
            OutlierAction::Drop => "Eliminar filas atípicas",
        };
        let result = source_backed_direct_outlier(&mut dataset, action, label)
            .expect("el tratamiento directo source-backed debe procesarse")
            .expect("la fuente debe seguir siendo compatible");
        assert!(dataset.source_backed);
        assert_eq!(result.dataset.row_count, expected.height());
        assert_eq!(result.affected_row_count, expected_rows);
        assert_eq!(result.changed_cell_count, expected_cells);
        assert_eq!(dataset.frame.height(), 0);
        let output_path = dataset
            .source_path
            .as_deref()
            .expect("el resultado debe conservar un snapshot actual");
        let output = read_parquet_frame(output_path).expect("el resultado debe ser legible");
        assert!(output.equals_missing(&expected));
    }
}

#[test]
fn source_backed_project_snapshot_streams_to_parquet_without_materializing_state() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let state = DatasetState {
        current: CurrentDataset::new(Some(LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "dataset.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history,
        })),
        ..DatasetState::default()
    };

    let snapshot = state
        .active_project_snapshot()
        .expect("el guardado debe crear un snapshot Parquet");
    let snapshot_path = snapshot
        .current_snapshot_path
        .as_deref()
        .expect("el dataset source-backed debe conservar su snapshot directo");
    let output = read_parquet_frame(snapshot_path).expect("el snapshot debe ser legible");
    assert_eq!(output.height(), row_count);
    assert_eq!(output.width(), 2);
    assert_eq!(
        output.column("city").unwrap().str().unwrap().get(0),
        Some("Santo Domingo")
    );
    assert_eq!(snapshot.frame.height(), 0);

    let second_snapshot = state
        .active_project_snapshot()
        .expect("un segundo guardado debe crear otro snapshot temporal");
    assert_ne!(
        snapshot.current_snapshot_path,
        second_snapshot.current_snapshot_path
    );

    let current = state
        .current
        .lock()
        .expect("la sesión debe seguir disponible");
    let dataset = current.as_ref().expect("el dataset debe seguir activo");
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    drop(current);
    drop(second_snapshot);
    drop(snapshot);
}

#[test]
fn source_backed_history_initialization_preserves_prior_state_when_snapshot_copy_fails() {
    let path = temporary_csv("city,value\nSanto Domingo,1\nSantiago,2\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("el CSV debe inspeccionarse");
    let file_size_bytes = fs::metadata(&path)
        .expect("la fuente debe conservar sus metadatos")
        .len();
    let mut history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    let prior_entry_path = history.entries[0].path.clone();
    let prior_entry_bytes = fs::read(&prior_entry_path).expect("el snapshot previo debe leerse");
    history.snapshots_enabled = false;
    history.degraded_reason = Some("estado degradado previo".to_owned());
    history.current_label = "revisión previa".to_owned();
    history.next_id = 0;
    history.source_snapshot_path = Some(path.with_extension("missing.parquet"));

    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "history-init.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let error = initialize_source_backed_history(
        &mut dataset,
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
    )
    .expect_err("la copia del snapshot inexistente debe fallar");

    assert!(error.contains("snapshot Parquet"));
    assert_eq!(dataset.source_path.as_deref(), Some(path.as_path()));
    assert_eq!(dataset.row_count, row_count);
    assert!(dataset.frame.equals_missing(&schema));
    assert!(dataset.source_backed);
    assert!(!dataset.history.snapshots_enabled);
    assert_eq!(dataset.history.cursor, 0);
    assert_eq!(dataset.history.next_id, 0);
    assert_eq!(dataset.history.current_label, "revisión previa");
    assert_eq!(
        dataset.history.degraded_reason.as_deref(),
        Some("estado degradado previo")
    );
    assert_eq!(dataset.history.entries.len(), 1);
    assert_eq!(dataset.history.entries[0].path, prior_entry_path);
    assert!(prior_entry_path.exists());
    assert_eq!(
        fs::read(&prior_entry_path).expect("el snapshot previo debe seguir intacto"),
        prior_entry_bytes
    );

    dataset.history.source_snapshot_path = Some(prior_entry_path.clone());
    assert!(initialize_source_backed_history(
        &mut dataset,
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
    )
    .expect("la inicialización debe evitar la ruta previa ocupada"));
    assert_eq!(dataset.history.entries.len(), 1);
    assert_ne!(dataset.history.entries[0].path, prior_entry_path);
    assert!(dataset.history.entries[0].path.exists());
    assert!(!prior_entry_path.exists());
}

#[test]
fn source_backed_history_snapshot_staging_cancels_without_mutating_dataset() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let source_bytes = fs::read(&source).expect("la fuente debe leerse");
    let history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    let initial_entry_path = history.entries[0].path.clone();
    let initial_entry_bytes = fs::read(&initial_entry_path).expect("el snapshot debe leerse");
    let initial_directory_entries = fs::read_dir(history.directory.path())
        .expect("el directorio del historial debe leerse")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    let temporary_source = tempfile::NamedTempFile::new().expect("el candidato debe crearse");
    let candidate_path = temporary_source.path().to_owned();
    fs::write(&candidate_path, vec![0x5a; 512 * 1024])
        .expect("el snapshot de prueba debe ser suficientemente grande");
    let dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "cancellation.csv".to_owned(),
        file_size_bytes: source_bytes.len() as u64,
        row_count: frame.height(),
        frame: frame.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let original_cursor = dataset.history.cursor;
    let original_next_id = dataset.history.next_id;
    let mut cancellation_checks = 0;

    let error = dataset
        .history
        .prepare_parquet_snapshot(&candidate_path, || {
            cancellation_checks += 1;
            cancellation_checks == 3
        })
        .expect_err("la escritura por bloques debe cancelar el snapshot a mitad de copia");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(cancellation_checks >= 3);
    assert_eq!(dataset.history.cursor, original_cursor);
    assert_eq!(dataset.history.next_id, original_next_id);
    assert_eq!(dataset.history.entries.len(), 1);
    assert_eq!(dataset.history.entries[0].path, initial_entry_path);
    assert!(initial_entry_path.exists());
    assert_eq!(
        fs::read(&initial_entry_path).expect("el snapshot actual debe seguir intacto"),
        initial_entry_bytes
    );
    assert_eq!(dataset.source_path.as_deref(), Some(source.as_path()));
    assert_eq!(dataset.row_count, frame.height());
    assert!(dataset.frame.equals_missing(&frame));
    assert_eq!(
        fs::read(&source).expect("la fuente debe seguir intacta"),
        source_bytes
    );
    let remaining_directory_entries = fs::read_dir(dataset.history.directory.path())
        .expect("el directorio del historial debe seguir disponible")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    assert_eq!(remaining_directory_entries, initial_directory_entries);

    let frame_candidate = DataFrame::new(
        HISTORY_SNAPSHOT_BATCH_ROWS * 2,
        vec![Column::new(
            "value".into(),
            (0..HISTORY_SNAPSHOT_BATCH_ROWS * 2)
                .map(|value| value as i64)
                .collect::<Vec<_>>(),
        )],
    )
    .expect("la candidata eager debe construirse");
    let mut frame_cancellation_checks = 0;
    let error = dataset
        .history
        .prepare_frame_snapshot(&frame_candidate, || {
            frame_cancellation_checks += 1;
            frame_cancellation_checks == 2
        })
        .expect_err("la escritura por grupos de filas debe admitir cancelación cooperativa");
    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert_eq!(frame_cancellation_checks, 2);
    assert_eq!(dataset.history.cursor, original_cursor);
    assert_eq!(dataset.history.next_id, original_next_id);
    assert!(dataset.frame.equals_missing(&frame));
    let after_frame_cancel_entries = fs::read_dir(dataset.history.directory.path())
        .expect("el directorio del historial debe seguir disponible")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    assert_eq!(after_frame_cancel_entries, initial_directory_entries);
}

#[test]
fn staged_recipe_cancel_before_commit_preserves_dataset_and_cleans_candidates() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    let initial_entry_path = history.entries[0].path.clone();
    let initial_entry_bytes = fs::read(&initial_entry_path).expect("el snapshot debe leerse");
    let initial_directory_entries = fs::read_dir(history.directory.path())
        .expect("el directorio del historial debe leerse")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    let baseline_source = tempfile::NamedTempFile::new().expect("la base temporal debe crearse");
    fs::write(baseline_source.path(), b"baseline candidate")
        .expect("la base de prueba debe escribirse");
    let output_source = tempfile::NamedTempFile::new().expect("la salida temporal debe crearse");
    fs::write(output_source.path(), b"recipe candidate")
        .expect("la salida de prueba debe escribirse");
    let mut dataset = LoadedDataset {
        source_path: Some(source.path_buf()),
        file_name: "cancelled-recipe.csv".to_owned(),
        file_size_bytes: fs::metadata(&source).unwrap().len(),
        row_count: frame.height(),
        frame: frame.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let baseline = dataset
        .history
        .prepare_parquet_snapshot(baseline_source.path(), || false)
        .expect("la base debe quedar staged antes de cancelar");
    let output = dataset
        .history
        .prepare_parquet_snapshot(output_source.path(), || false)
        .expect("la receta debe quedar staged antes de cancelar");
    let cursor = dataset.history.cursor;
    let next_id = dataset.history.next_id;
    let cancellation = PrepareCancellation::cancelled_for_test();
    let error = cancellation
        .commit(|| {
            let history_commit = commit_source_backed_recipe_history(
                &mut dataset.history,
                Some(baseline),
                output,
                "Aplicar receta de transformación",
            )?;
            let Some((path, size)) = history_commit.active_snapshot else {
                return Err("el historial preparado debía publicar una revisión".to_owned());
            };
            dataset.source_path = Some(path);
            dataset.file_size_bytes = size;
            Ok(())
        })
        .expect_err("Cancelar debe ganar antes de publicar las candidatas staged");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert_eq!(dataset.history.cursor, cursor);
    assert_eq!(dataset.history.next_id, next_id);
    assert_eq!(dataset.history.entries.len(), 1);
    assert_eq!(dataset.history.entries[0].path, initial_entry_path);
    assert_eq!(
        fs::read(&initial_entry_path).expect("el snapshot actual debe seguir intacto"),
        initial_entry_bytes
    );
    assert_eq!(dataset.source_path.as_deref(), Some(source.as_path()));
    assert!(dataset.frame.equals_missing(&frame));
    let remaining_directory_entries = fs::read_dir(dataset.history.directory.path())
        .expect("el directorio del historial debe seguir disponible")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    assert_eq!(remaining_directory_entries, initial_directory_entries);
}

#[test]
fn staged_recipe_second_publish_failure_rolls_back_first_snapshot_file() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let mut history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    history.snapshots_enabled = false;
    history.degraded_reason = Some("degradado antes de la receta".to_owned());
    history.current_label = "etiqueta previa".to_owned();
    let prior_path = history.entries[0].path.clone();
    let prior_bytes = fs::read(&prior_path).expect("el snapshot previo debe leerse");
    let prior_files = fs::read_dir(history.directory.path())
        .expect("el directorio debe leerse")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    let baseline_source = tempfile::NamedTempFile::new().expect("la base temporal debe crearse");
    fs::write(baseline_source.path(), b"baseline candidate")
        .expect("la base de prueba debe escribirse");
    let output_source = tempfile::NamedTempFile::new().expect("la salida temporal debe crearse");
    fs::write(output_source.path(), b"recipe candidate")
        .expect("la salida de prueba debe escribirse");
    let baseline = history
        .prepare_parquet_snapshot(baseline_source.path(), || false)
        .expect("la base debe quedar staged");
    let output = history
        .prepare_parquet_snapshot(output_source.path(), || false)
        .expect("la receta debe quedar staged");
    let mut publish_count = 0;

    let error = commit_source_backed_recipe_history_with_persist(
        &mut history,
        Some(baseline),
        output,
        "Aplicar receta de transformación",
        |prepared, destination| {
            publish_count += 1;
            if publish_count == 2 {
                return Err("fallo de publicación inyectado".to_owned());
            }
            prepared
                .temporary
                .persist(destination)
                .map(|_| ())
                .map_err(|error| error.error.to_string())
        },
    )
    .expect_err("el fallo al publicar la segunda revisión debe abortar la transacción");

    assert!(error.contains("fallo de publicación inyectado"));
    assert_eq!(publish_count, 2);
    assert!(!history.snapshots_enabled);
    assert_eq!(
        history.degraded_reason.as_deref(),
        Some("degradado antes de la receta")
    );
    assert_eq!(history.current_label, "etiqueta previa");
    assert_eq!(history.entries.len(), 1);
    assert_eq!(history.entries[0].path, prior_path);
    assert!(prior_path.exists());
    assert_eq!(fs::read(&prior_path).unwrap(), prior_bytes);
    let remaining_files = fs::read_dir(history.directory.path())
        .expect("el directorio debe seguir disponible")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    assert_eq!(remaining_files, prior_files);
}

#[test]
fn failed_staged_single_snapshot_publish_preserves_history_label_and_cursor() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let mut history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    history.current_label = "etiqueta previa".to_owned();
    let prior_path = history.entries[0].path.clone();
    let prior_bytes = fs::read(&prior_path).expect("el snapshot previo debe leerse");
    let prior_files = fs::read_dir(history.directory.path())
        .expect("el directorio debe leerse")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    let staged_source = tempfile::NamedTempFile::new().expect("el candidato debe crearse");
    fs::write(staged_source.path(), b"candidate").expect("el candidato debe escribirse");
    let prepared = history
        .prepare_parquet_snapshot(staged_source.path(), || false)
        .expect("el snapshot debe quedar staged");
    let prior_cursor = history.cursor;
    let prior_next_id = history.next_id;

    let error = history
        .record_prepared_snapshot_with_persist(prepared, "nueva etiqueta", |_, _| {
            Err("fallo de persistencia inyectado".to_owned())
        })
        .expect_err("el fallo de persistencia debe abortar antes de cambiar el historial");

    assert!(error.contains("fallo de persistencia inyectado"));
    assert_eq!(history.current_label, "etiqueta previa");
    assert_eq!(history.cursor, prior_cursor);
    assert_eq!(history.next_id, prior_next_id);
    assert_eq!(history.entries.len(), 1);
    assert_eq!(history.entries[0].path, prior_path);
    assert!(prior_path.exists());
    assert_eq!(fs::read(&prior_path).unwrap(), prior_bytes);
    let remaining_files = fs::read_dir(history.directory.path())
        .expect("el directorio debe seguir disponible")
        .map(|entry| entry.unwrap().file_name())
        .collect::<HashSet<_>>();
    assert_eq!(remaining_files, prior_files);
}

#[test]
fn eager_publication_removes_unreferenced_temporary_source_after_degraded_history() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let previous_source_path = history.directory.path().join("degraded-source.parquet");
    fs::write(&previous_source_path, b"temporary source")
        .expect("el snapshot source-backed debe escribirse");
    let previous_size = fs::metadata(&previous_source_path)
        .expect("el snapshot debe conservar sus metadatos")
        .len();
    let mut history = history;
    history.degraded_reason = Some("presupuesto de snapshots agotado".to_owned());
    let mut dataset = LoadedDataset {
        source_path: Some(previous_source_path.clone()),
        file_name: "degraded.csv".to_owned(),
        file_size_bytes: previous_size,
        row_count: frame.height(),
        frame: frame.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    publish_candidate(&mut dataset, frame.clone(), "Mutación eager")
        .expect("la mutación debe publicarse aunque el historial esté degradado");

    assert!(dataset.source_path.is_none());
    assert!(!previous_source_path.exists());
    assert_eq!(dataset.row_count, frame.height());
    assert!(dataset.frame.equals_missing(&frame));
}

#[test]
fn source_backed_projection_recipe_writes_parquet_without_materializing_rows() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\nSantiago,28\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let cleanup = remove_duplicates_source_backed(&mut dataset)
        .expect("la limpieza source-backed debe ejecutarse")
        .expect("la fuente debe seguir siendo compatible");
    assert_eq!(cleanup.affected_row_count, 1);
    let cleanup_snapshot = dataset
        .source_path
        .as_deref()
        .expect("la limpieza debe conservar un snapshot Parquet")
        .to_owned();
    let expected_cleanup =
        read_parquet_frame(&cleanup_snapshot).expect("el snapshot limpio debe leerse");
    assert_eq!(expected_cleanup.height(), 2);
    assert_eq!(dataset.history.cursor, 1);
    assert_eq!(dataset.history.entries.len(), 2);
    assert!(dataset
        .history
        .entries
        .iter()
        .all(|entry| entry.path.exists()));

    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "city".to_owned(),
            to: "location".to_owned(),
        }],
        keep_columns: Some(vec!["city".to_owned()]),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&expected_cleanup, &recipe)
        .expect("la receta de proyección debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicarse");

    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, expected_cleanup.height());
    assert_eq!(dataset.frame.get_column_names(), ["location"]);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado source-backed debe conservar una fuente");
    assert_ne!(output_path, path.as_path());
    assert_eq!(
        output_path.extension().and_then(|value| value.to_str()),
        Some("parquet")
    );
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.dataset.column_count, 1);
    assert_eq!(result.dataset.row_count, expected_cleanup.height());
    let history_state = dataset.history.state();
    assert!(history_state.can_undo);
    assert_eq!(history_state.entry_count, 3);
    assert_eq!(history_state.current_index, 2);
    assert!(dataset
        .history
        .entries
        .iter()
        .all(|entry| entry.path.exists()));
    assert!(dataset
        .history
        .entries
        .iter()
        .any(|entry| entry.path == cleanup_snapshot));

    let recipe_snapshot = output_path.to_owned();
    let undo = undo_dataset(&mut dataset).expect("la receta debe poder deshacerse");
    assert_eq!(undo.history.current_index, 1);
    assert!(undo.history.can_redo);
    assert_eq!(dataset.frame.get_column_names(), ["city", "temperature"]);
    assert_eq!(dataset.row_count, expected_cleanup.height());
    let restored_path = dataset
        .source_path
        .as_deref()
        .expect("la versión de limpieza debe conservar un snapshot Parquet");
    assert_eq!(
        fs::canonicalize(restored_path).expect("el snapshot restaurado debe canonicalizarse"),
        fs::canonicalize(&cleanup_snapshot).expect("el snapshot limpio debe canonicalizarse")
    );
    let restored = read_parquet_frame(restored_path).expect("la versión de limpieza debe leerse");
    assert!(restored.equals_missing(&expected_cleanup));
    assert!(dataset
        .history
        .entries
        .iter()
        .all(|entry| entry.path.exists()));

    let redo = redo_dataset(&mut dataset).expect("la receta debe poder rehacerse");
    assert_eq!(redo.history.current_index, 2);
    assert!(redo.history.can_undo);
    assert_eq!(
        fs::canonicalize(
            dataset
                .source_path
                .as_deref()
                .expect("la receta rehecha debe conservar un snapshot")
        )
        .expect("el snapshot rehecho debe canonicalizarse"),
        fs::canonicalize(&recipe_snapshot).expect("el snapshot de la receta debe canonicalizarse")
    );
    let redone = read_parquet_frame(&recipe_snapshot).expect("la receta rehecha debe leerse");
    assert!(redone.equals_missing(&expected));
    assert!(dataset
        .history
        .entries
        .iter()
        .all(|entry| entry.path.exists()));
}

#[test]
fn replaced_cells_count_only_the_columns_kept_in_every_path() {
    // FUN-74: "a" is replaced in both columns, but only `city` is kept.
    let csv = "text,city\nAna,Santa Ana\nLuis,Moca\nMaria,La Vega\n";
    let path = temporary_csv(csv);
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::AllTextColumns,
            column: None,
            find: "a".to_owned(),
            replace: "@".to_owned(),
            regex: false,
        }),
        keep_columns: Some(vec!["city".to_owned()]),
        ..TransformRecipe::default()
    };
    // Visible change: Santa Ana, Moca and La Vega each change.
    assert_eq!(
        apply_eager_recipe_to_frame(&source_frame, &recipe)
            .unwrap()
            .replaced_cell_count,
        3
    );
    assert_eq!(
        apply_recipe_to_frame(&source_frame, &recipe)
            .unwrap()
            .replaced_cell_count,
        3
    );

    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes: fs::metadata(&path).unwrap().len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().unwrap(),
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let result = apply_recipe_to_dataset(&mut dataset, &recipe).unwrap();
    assert!(dataset.source_backed);
    assert_eq!(result.replaced_cell_count, 3);
}

fn source_backed_dataset_at(path: &Path) -> LoadedDataset {
    let (schema, _, row_count) =
        source_backed_load(path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    LoadedDataset {
        source_path: Some(path.to_path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes: fs::metadata(path).unwrap().len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().unwrap(),
    }
}

#[test]
fn a_date_cell_of_only_spaces_is_invalid_in_every_path() {
    // FUN-75 (b): source-backed turned "  " into an empty date.
    for (format, valid) in [
        (RecipeDateFormat::Dmy, "01/02/2024"),
        (RecipeDateFormat::Iso8601, "2024-02-01"),
    ] {
        let path = temporary_csv(&format!("fecha,n\n{valid},1\n\"  \",2\n"));
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let recipe = TransformRecipe {
            date_parses: vec![RecipeDateParse {
                column: "fecha".to_owned(),
                format,
                target: RecipeDateTarget::Date,
            }],
            ..TransformRecipe::default()
        };
        assert!(
            apply_eager_recipe_to_frame(&source_frame, &recipe).is_err(),
            "{format:?}"
        );
        assert!(
            apply_recipe_to_frame(&source_frame, &recipe).is_err(),
            "{format:?}"
        );
        let mut dataset = source_backed_dataset_at(&path);
        assert!(source_backed_projection_recipe_supported(
            &dataset.frame,
            &recipe
        ));
        assert!(
            apply_recipe_to_dataset(&mut dataset, &recipe).is_err(),
            "{format:?}"
        );
    }
}

#[test]
fn source_backed_group_summary_keeps_first_appearance_order_on_a_large_file() {
    // FUN-75 (a): DuckDB reads a large CSV in parallel; groups must still
    // come out in the order they first appear, as in memory.
    let mut csv = String::from("clave,valor\n");
    for row in 0..400_000_u32 {
        let key = match row {
            0 => "k7".to_owned(),
            1 => "k3".to_owned(),
            2 => "k9".to_owned(),
            _ => format!("k{}", (row * 7919) % 10),
        };
        csv.push_str(&format!("{key},{}\n", row % 13));
    }
    let path = temporary_csv(&csv);
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "valor".to_owned(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["clave".to_owned()],
            aggregations: vec![SummaryAggregation {
                column: "valor".to_owned(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..TransformRecipe::default()
    };
    let expected = dataset_page(
        &apply_eager_recipe_to_frame(&source_frame, &recipe)
            .unwrap()
            .frame,
        0,
        20,
    )
    .unwrap()
    .rows;
    let mut dataset = source_backed_dataset_at(&path);
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    apply_recipe_to_dataset(&mut dataset, &recipe).unwrap();
    assert!(dataset.source_backed);
    let output = read_parquet_frame(dataset.source_path.as_deref().unwrap()).unwrap();
    let actual = dataset_page(&output, 0, 20).unwrap().rows;
    assert_eq!(actual, expected);
    assert_eq!(expected[0][0].as_deref(), Some("k7"));
}

#[test]
fn source_backed_regex_replacement_matches_eager_and_counts_cells() {
    let path = temporary_csv("text,city\nAna-01,Santo Domingo\nLuis-02,Santiago\n,La Vega\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".to_owned()),
            find: r"([A-Za-z]+)-(\d+)".to_owned(),
            replace: "$2:$1".to_owned(),
            regex: true,
        }),
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta regex source-backed debe publicarse");

    assert_eq!(result.replaced_cell_count, 2);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(
        output.column("text").unwrap().str().unwrap().get(0),
        Some("01:Ana")
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_division_matches_eager_and_rejects_zero_before_publish() {
    let path = temporary_csv("left,right\n10,2\n9,3\n,4\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "ratio".to_owned(),
            source: "left".to_owned(),
            operation: CalculatedOperation::Divide,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Column,
                value: "right".to_owned(),
            }),
        }),
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la división eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la división source-backed debe publicarse");

    assert_eq!(result.calculated_column_count, 1);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(
        output.column("ratio").unwrap().f64().unwrap().get(0),
        Some(5.0)
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);

    let invalid_path = temporary_csv("left,right\n10,0\n");
    let (invalid_schema, _, invalid_row_count) = source_backed_load(&invalid_path, "csv", || false)
        .expect("la fuente inválida debe inspeccionarse en disco");
    let invalid_history =
        HistoryManager::deferred().expect("el historial inválido debe inicializarse");
    let invalid_size = fs::metadata(&invalid_path)
        .expect("la fuente inválida debe existir")
        .len();
    let mut invalid_dataset = LoadedDataset {
        source_path: Some(invalid_path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes: invalid_size,
        row_count: invalid_row_count,
        frame: invalid_schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: invalid_history,
    };
    let error = apply_recipe_to_dataset(&mut invalid_dataset, &recipe)
        .expect_err("la división por cero debe abortar antes de publicar");
    assert!(error.contains("divide por cero"));
    assert!(invalid_dataset.source_backed);
    assert_eq!(invalid_dataset.frame.height(), 0);
    assert_eq!(
        invalid_dataset.source_path.as_deref(),
        Some(invalid_path.as_path())
    );
}

fn source_backed_dataset(path: &TempFixture) -> LoadedDataset {
    let (schema, _, row_count) =
        source_backed_load(path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes: fs::metadata(path).expect("la fuente debe existir").len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    }
}

fn source_backed_recipe_result(dataset: &mut LoadedDataset, recipe: &TransformRecipe) -> DataFrame {
    apply_recipe_to_dataset(dataset, recipe).expect("la receta source-backed debe publicarse");
    match dataset.source_path.as_deref() {
        Some(path) if dataset.source_backed => read_parquet_frame(path).expect("Parquet legible"),
        _ => dataset.frame.clone(),
    }
}

#[test]
fn source_backed_conversions_of_ambiguous_dates_and_comma_decimals_match_eager() {
    // QA-59: the large-file tests only used 31/12/2025 and 10,20,30.
    let path = temporary_csv("dia,importe\n01/02/2025,\"1.234,50\"\n12/03/2025,\"1,5\"\n");
    let (eager, _) = load_csv(&path).expect("el CSV debe cargar");
    let date = |format| TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "dia".to_owned(),
            format,
            target: RecipeDateTarget::Date,
        }],
        ..TransformRecipe::default()
    };
    let days = |frame: &DataFrame| {
        let column = frame
            .column("dia")
            .unwrap()
            .cast(&DataType::String)
            .unwrap();
        column
            .str()
            .unwrap()
            .iter()
            .map(|value| value.map(str::to_owned))
            .collect::<Vec<_>>()
    };
    for (format, first, second) in [
        (RecipeDateFormat::Dmy, "2025-02-01", "2025-03-12"),
        (RecipeDateFormat::Mdy, "2025-01-02", "2025-12-03"),
    ] {
        let recipe = date(format);
        let expected = expected_recipe_outcome(&eager, &recipe)
            .expect("receta eager")
            .frame;
        assert_eq!(
            days(&expected),
            [Some(first.to_owned()), Some(second.to_owned())]
        );
        let mut dataset = source_backed_dataset(&path);
        let output = source_backed_recipe_result(&mut dataset, &recipe);
        assert_eq!(days(&output), days(&expected), "{format:?}");
    }

    let comma = TransformRecipe {
        casts: vec![RecipeCast {
            column: "importe".into(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: Some(RecipeDecimalSeparator::Comma),
        }],
        ..TransformRecipe::default()
    };
    let mut dataset = source_backed_dataset(&path);
    let output = source_backed_recipe_result(&mut dataset, &comma);
    let amounts = output.column("importe").unwrap().f64().unwrap();
    assert_eq!(amounts.get(0), Some(1234.5));
    assert_eq!(amounts.get(1), Some(1.5));
}

#[test]
fn source_backed_date_parts_after_filters_match_eager() {
    let path = temporary_csv("day,amount\n31/12/2025,20\n01/01/2026,5\n15/02/2026,30\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "day".to_owned(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        filters: vec![RecipeFilter {
            column: "amount".to_owned(),
            operator: RecipeFilterOperator::Gt,
            value: Some("10".to_owned()),
        }],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "year".to_owned(),
            source: "day".to_owned(),
            operation: CalculatedOperation::Year,
            operand: None,
        }),
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("las partes de fecha source-backed deben publicarse");

    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.removed_row_count, 1);
    assert_eq!(
        output.column("year").unwrap().i32().unwrap().get(0),
        Some(2025)
    );
    assert_eq!(
        output.column("year").unwrap().i32().unwrap().get(1),
        Some(2026)
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_date_range_filters_match_eager() {
    let path =
        temporary_csv("day,amount\n31/12/2025,20\n01/01/2026,5\n15/02/2026,30\n01/03/2026,40\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "day".to_owned(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        filters: vec![
            RecipeFilter {
                column: "day".to_owned(),
                operator: RecipeFilterOperator::Gte,
                value: Some("2026-01-01".to_owned()),
            },
            RecipeFilter {
                column: "day".to_owned(),
                operator: RecipeFilterOperator::Lt,
                value: Some("2026-03-01".to_owned()),
            },
        ],
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("el filtro de fechas eager debe ser válido")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("el filtro de fechas source-backed debe publicarse");

    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.removed_row_count, 2);
    assert_eq!(output.height(), 2);
    assert_eq!(output.column("day").unwrap().dtype(), &DataType::Date);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_date_equality_filters_match_eager() {
    let path =
        temporary_csv("day,amount\n31/12/2025,20\n01/01/2026,5\n15/02/2026,30\n01/03/2026,40\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "day".to_owned(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Datetime,
        }],
        filters: vec![
            RecipeFilter {
                column: "day".to_owned(),
                operator: RecipeFilterOperator::Eq,
                value: Some("2026-01-01".to_owned()),
            },
            RecipeFilter {
                column: "day".to_owned(),
                operator: RecipeFilterOperator::Neq,
                value: Some("2026-03-01".to_owned()),
            },
        ],
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &recipe
    ));
    let expected = apply_eager_recipe_to_frame(&source_frame, &recipe)
        .expect("la igualdad de fecha eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la igualdad de fecha source-backed debe publicarse");
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el resultado Parquet debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.removed_row_count, 3);
    assert_eq!(output.height(), 1);
    assert!(matches!(
        output.column("day").unwrap().dtype(),
        DataType::Datetime(_, None)
    ));
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
}

#[test]
fn source_backed_filters_execute_on_disk_and_match_the_eager_recipe() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\nLa Vega,25\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "city".to_owned(),
            to: "location".to_owned(),
        }],
        filters: vec![
            RecipeFilter {
                column: "temperature".to_owned(),
                operator: RecipeFilterOperator::Gte,
                value: Some("28".to_owned()),
            },
            RecipeFilter {
                column: "city".to_owned(),
                operator: RecipeFilterOperator::Contains,
                value: Some("dom".to_owned()),
            },
        ],
        keep_columns: Some(vec!["city".to_owned(), "temperature".to_owned()]),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicarse");

    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, 1);
    assert_eq!(
        dataset.frame.get_column_names(),
        ["location", "temperature"]
    );
    assert_eq!(result.removed_row_count, 2);
    assert_eq!(result.renamed_column_count, 1);
    assert_eq!(result.dropped_column_count, 0);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.dataset.row_count, 1);
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("Santo Domingo"));
}

#[test]
fn source_backed_group_summary_preserves_stable_groups_nulls_and_counters() {
    let path = temporary_csv("group,amount\nA,10\nB,5\nA,20\n,7\nB,\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".to_owned(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["group".to_owned()],
            aggregations: vec![
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Sum,
                },
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Mean,
                },
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Count,
                },
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::CountUnique,
                },
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Min,
                },
                SummaryAggregation {
                    column: "amount".to_owned(),
                    operation: SummaryOperation::Max,
                },
            ],
        }),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("el resumen source-backed debe publicarse");

    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, 3);
    assert_eq!(result.group_count, 3);
    assert_eq!(result.aggregated_column_count, 6);
    assert_eq!(result.collapsed_row_count, 2);
    assert_eq!(result.removed_row_count, 0);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("A"));
    assert_eq!(result.dataset.rows[2][0], None);
}

#[test]
fn source_backed_iqr_modes_match_eager_and_keep_separate_counts() {
    for (action, expected_adjusted, expected_removed, expected_rows) in [
        (OutlierAction::Cap, 1, 0, 5),
        (OutlierAction::Impute, 1, 0, 5),
        (OutlierAction::Drop, 0, 1, 4),
    ] {
        let path = temporary_csv("amount,group\n1,A\n2,A\n3,A\n4,A\n100,A\n");
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let (schema, _, row_count) = source_backed_load(&path, "csv", || false)
            .expect("la fuente debe inspeccionarse en disco");
        let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
        let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "dataset.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history,
        };
        let recipe = TransformRecipe {
            casts: vec![RecipeCast {
                column: "amount".to_owned(),
                target: RecipeCastTarget::Integer,
                decimal_separator: None,
            }],
            outlier_treatments: vec![OutlierTreatment {
                column: "amount".to_owned(),
                action,
            }],
            ..TransformRecipe::default()
        };
        let expected = expected_recipe_outcome(&source_frame, &recipe)
            .expect("la receta eager debe ser válida")
            .frame;

        let result = apply_recipe_to_dataset(&mut dataset, &recipe)
            .expect("el tratamiento IQR source-backed debe publicarse");

        assert_eq!(result.adjusted_outlier_cell_count, expected_adjusted);
        assert_eq!(result.outlier_removed_row_count, expected_removed);
        assert_eq!(result.outlier_column_count, 1);
        assert_eq!(result.dataset.row_count, expected_rows);
        let output_path = dataset
            .source_path
            .as_deref()
            .expect("el resultado debe conservar una fuente Parquet");
        let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
        assert!(output.equals_missing(&expected));
    }
}

#[test]
fn source_backed_iqr_uses_filtered_baseline_and_separates_removed_rows() {
    let path = temporary_csv("amount,group\n1,A\n2,A\n3,A\n4,A\n100,A\n100,B\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".to_owned(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        filters: vec![RecipeFilter {
            column: "group".to_owned(),
            operator: RecipeFilterOperator::Eq,
            value: Some("A".to_owned()),
        }],
        outlier_treatments: vec![OutlierTreatment {
            column: "amount".to_owned(),
            action: OutlierAction::Drop,
        }],
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("el tratamiento IQR source-backed debe respetar filtros");

    assert_eq!(result.removed_row_count, 1);
    assert_eq!(result.outlier_removed_row_count, 1);
    assert_eq!(result.dataset.row_count, 4);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
}

#[test]
fn source_backed_cast_dates_and_calculations_match_the_eager_recipe() {
    let path =
        temporary_csv("amount,when,city\n10,2024-01-02,Santo Domingo\n20,2024-02-03,Santiago\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![
            RecipeRename {
                from: "amount".to_owned(),
                to: "revenue".to_owned(),
            },
            RecipeRename {
                from: "when".to_owned(),
                to: "event_date".to_owned(),
            },
        ],
        casts: vec![RecipeCast {
            column: "amount".to_owned(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: None,
        }],
        date_parses: vec![RecipeDateParse {
            column: "when".to_owned(),
            format: RecipeDateFormat::Ymd,
            target: RecipeDateTarget::Date,
        }],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "total".to_owned(),
            source: "amount".to_owned(),
            operation: CalculatedOperation::Add,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "5".to_owned(),
            }),
        }),
        keep_columns: Some(vec![
            "amount".to_owned(),
            "when".to_owned(),
            "city".to_owned(),
        ]),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicarse");

    assert!(dataset.source_backed);
    assert_eq!(dataset.row_count, 2);
    assert_eq!(
        dataset.frame.get_column_names(),
        ["revenue", "event_date", "city", "total"]
    );
    assert_eq!(result.renamed_column_count, 2);
    assert_eq!(result.converted_column_count, 1);
    assert_eq!(result.parsed_date_column_count, 1);
    assert_eq!(result.calculated_column_count, 1);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
}

#[test]
fn source_backed_date_parts_match_the_eager_recipe_after_date_parse() {
    for (operation, name, expected_value) in [
        (CalculatedOperation::Year, "year", "2024"),
        (CalculatedOperation::Month, "month", "1"),
        (CalculatedOperation::Day, "day", "2"),
    ] {
        let path = temporary_csv("when\n2024-01-02\n");
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let (schema, _, row_count) = source_backed_load(&path, "csv", || false)
            .expect("la fuente debe inspeccionarse en disco");
        let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
        let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "dataset.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history,
        };
        let recipe = TransformRecipe {
            date_parses: vec![RecipeDateParse {
                column: "when".to_owned(),
                format: RecipeDateFormat::Ymd,
                target: RecipeDateTarget::Date,
            }],
            calculated_column: Some(CalculatedColumnRecipe {
                name: name.to_owned(),
                source: "when".to_owned(),
                operation,
                operand: None,
            }),
            ..TransformRecipe::default()
        };
        let expected = expected_recipe_outcome(&source_frame, &recipe)
            .expect("la receta eager debe ser válida")
            .frame;

        let result = apply_recipe_to_dataset(&mut dataset, &recipe)
            .expect("la receta source-backed debe publicar partes de fecha");

        assert!(dataset.source_backed);
        assert_eq!(result.parsed_date_column_count, 1);
        assert_eq!(result.calculated_column_count, 1);
        assert_eq!(dataset.frame.get_column_names(), ["when", name]);
        let output_path = dataset
            .source_path
            .as_deref()
            .expect("el resultado debe conservar una fuente Parquet");
        let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
        assert!(output.equals_missing(&expected));
        assert_eq!(result.dataset.rows[0][1].as_deref(), Some(expected_value));
    }
}

#[test]
fn source_backed_iso8601_matches_eager_for_naive_and_utc_values() {
    for target in [RecipeDateTarget::Datetime, RecipeDateTarget::Date] {
        let path =
            temporary_csv("when\n2025-12-31\n2025-12-31T23:15:30.125\n2025-12-31T23:15:30Z\n");
        let (source_frame, _) = load_csv(&path).expect("el CSV ISO debe cargar");
        let (schema, _, row_count) = source_backed_load(&path, "csv", || false)
            .expect("la fuente ISO debe inspeccionarse en disco");
        let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
        let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "dataset.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history,
        };
        let recipe = TransformRecipe {
            date_parses: vec![RecipeDateParse {
                column: "when".to_owned(),
                format: RecipeDateFormat::Iso8601,
                target,
            }],
            ..TransformRecipe::default()
        };
        let expected = expected_recipe_outcome(&source_frame, &recipe)
            .expect("la receta eager ISO debe ser válida")
            .frame;

        let result = apply_recipe_to_dataset(&mut dataset, &recipe)
            .expect("la receta ISO source-backed debe publicarse");

        assert!(dataset.source_backed);
        assert_eq!(result.parsed_date_column_count, 1);
        let output_path = dataset
            .source_path
            .as_deref()
            .expect("el resultado debe conservar una fuente Parquet");
        let output = read_parquet_frame(output_path).expect("el Parquet ISO debe leerse");
        assert!(output.equals_missing(&expected));
    }
}

#[test]
fn source_backed_iso8601_validates_the_current_private_snapshot() {
    let path = temporary_csv("when\n2025-12-31T23:15:30+02:00\n2025-12-31T23:15:30Z\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV ISO debe cargar");
    let (schema, _, _) = source_backed_load(&path, "csv", || false)
        .expect("la fuente ISO debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let snapshot_path = history.directory.path().join("filtered.parquet");
    let filtered_frame = source_frame.slice(1, 1);
    let mut snapshot_frame = filtered_frame.clone();
    let mut snapshot_file = File::create(&snapshot_path).expect("el snapshot debe crearse");
    ParquetWriter::new(&mut snapshot_file)
        .finish(&mut snapshot_frame)
        .expect("el snapshot debe escribirse");
    drop(snapshot_file);
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count: filtered_frame.height(),
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    dataset.history.source_snapshot_path = Some(snapshot_path);
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".to_owned(),
            format: RecipeDateFormat::Iso8601,
            target: RecipeDateTarget::Datetime,
        }],
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&filtered_frame, &recipe)
        .expect("la receta eager ISO debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta ISO debe usar el snapshot vigente");

    assert!(dataset.source_backed);
    assert_eq!(result.parsed_date_column_count, 1);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet ISO debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(dataset.row_count, 1);
}

#[test]
fn source_backed_iso8601_falls_back_for_non_utc_offsets() {
    let path = temporary_csv("when\n2025-12-31T23:15:30+02:00\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV con offset debe cargar");
    let (schema, _, row_count) = source_backed_load(&path, "csv", || false)
        .expect("la fuente con offset debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".to_owned(),
            format: RecipeDateFormat::Iso8601,
            target: RecipeDateTarget::Datetime,
        }],
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager con offset debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("el fallback eager ISO debe publicarse");

    assert!(!dataset.source_backed);
    assert_eq!(result.parsed_date_column_count, 1);
    assert!(dataset.frame.equals_missing(&expected));
}

#[test]
fn source_backed_literal_replacement_matches_eager_order_and_counts_cells() {
    let path =
        temporary_csv("name,note,score\nO'Reilly,customer,1\nOmar,customer,2\nNope,customer,3\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "name".to_owned(),
            to: "customer".to_owned(),
        }],
        filters: vec![RecipeFilter {
            column: "score".to_owned(),
            operator: RecipeFilterOperator::Gte,
            value: Some("2".to_owned()),
        }],
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("name".to_owned()),
            find: "O".to_owned(),
            replace: "X".to_owned(),
            regex: false,
        }),
        keep_columns: Some(vec!["name".to_owned(), "note".to_owned()]),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicar el reemplazo");

    assert!(dataset.source_backed);
    assert_eq!(result.removed_row_count, 1);
    assert_eq!(result.replaced_cell_count, 1);
    assert_eq!(result.renamed_column_count, 1);
    assert_eq!(dataset.frame.get_column_names(), ["customer", "note"]);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("Xmar"));
}

#[test]
fn source_backed_merge_matches_eager_order_nulls_empty_strings_and_casts() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let source_frame = DataFrame::new(
        3,
        vec![
            Series::new("first".into(), [Some("A"), None, None]).into_column(),
            Series::new("second".into(), [Some(""), Some("B"), None]).into_column(),
            Series::new("number".into(), [Some(12_i64), Some(34), Some(56)]).into_column(),
            Series::new("tag".into(), ["x", "y", "z"]).into_column(),
        ],
    )
    .expect("el frame Parquet debe ser válido");
    let mut parquet_frame = source_frame.clone();
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut parquet_frame)
        .expect("se debe escribir el Parquet temporal");
    let schema = read_parquet_schema_frame(&path).expect("se debe leer el esquema Parquet");
    let row_count = source_frame.height();
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "number".to_owned(),
            to: "count".to_owned(),
        }],
        casts: vec![RecipeCast {
            column: "number".to_owned(),
            target: RecipeCastTarget::String,
            decimal_separator: None,
        }],
        keep_columns: Some(vec![
            "tag".to_owned(),
            "first".to_owned(),
            "second".to_owned(),
            "number".to_owned(),
        ]),
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["first".to_owned(), "second".to_owned(), "number".to_owned()],
            name: "joined".to_owned(),
            separator: "|".to_owned(),
            drop_sources: true,
        }),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicar la unión");

    assert!(dataset.source_backed);
    assert_eq!(
        (
            result.renamed_column_count,
            result.converted_column_count,
            result.merged_column_count,
            result.dropped_source_column_count
        ),
        (1, 1, 1, 3)
    );
    assert_eq!(dataset.frame.get_column_names(), ["tag", "joined"]);
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    assert_eq!(
        result
            .dataset
            .rows
            .iter()
            .map(|row| row[1].clone())
            .collect::<Vec<_>>(),
        vec![
            Some("A||12".to_owned()),
            Some("B|34".to_owned()),
            Some("56".to_owned()),
        ]
    );
}

#[test]
fn source_backed_split_matches_eager_remainder_nulls_empty_segments_and_drop_source() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let source_frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "path".into(),
                [
                    Some("uno🙂dos🙂tres🙂resto"),
                    Some("solo"),
                    None,
                    Some("a🙂"),
                ],
            )
            .into_column(),
            Series::new("tag".into(), ["x", "y", "z", "w"]).into_column(),
            Series::new("category".into(), ["a", "b", "c", "d"]).into_column(),
        ],
    )
    .expect("el frame Parquet debe ser válido");
    let mut parquet_frame = source_frame.clone();
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut parquet_frame)
        .expect("se debe escribir el Parquet temporal");
    let schema = read_parquet_schema_frame(&path).expect("se debe leer el esquema Parquet");
    let row_count = source_frame.height();
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "dataset.parquet".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "path".to_owned(),
            to: "route".to_owned(),
        }],
        keep_columns: Some(vec![
            "path".to_owned(),
            "tag".to_owned(),
            "category".to_owned(),
        ]),
        split_column: Some(SplitColumnRecipe {
            source: "path".to_owned(),
            delimiter: "🙂".to_owned(),
            names: vec!["first".to_owned(), "second".to_owned(), "third".to_owned()],
            drop_source: true,
        }),
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["tag".to_owned(), "category".to_owned()],
            name: "label".to_owned(),
            separator: ":".to_owned(),
            drop_sources: false,
        }),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicar la división");

    assert!(dataset.source_backed);
    assert_eq!(
        (
            result.split_column_count,
            result.merged_column_count,
            result.dropped_source_column_count
        ),
        (3, 1, 1)
    );
    assert_eq!(
        dataset.frame.get_column_names(),
        ["tag", "category", "first", "second", "third", "label"]
    );
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    let rows = result.dataset.rows;
    assert_eq!(rows[0][2].as_deref(), Some("uno"));
    assert_eq!(rows[0][3].as_deref(), Some("dos"));
    assert_eq!(rows[0][4].as_deref(), Some("tres🙂resto"));
    assert_eq!(rows[0][5].as_deref(), Some("x:a"));
    assert_eq!(rows[1][2].as_deref(), Some("solo"));
    assert_eq!(rows[1][3], None);
    assert_eq!(rows[2][2], None);
    assert_eq!(rows[3][3].as_deref(), Some(""));
    assert_eq!(rows[3][4], None);
}

#[test]
fn source_backed_text_extractions_match_eager_unicode_nulls_and_empty_segments() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let source_frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "text".into(),
                [
                    Some("  José Pérez 123🙂resto"),
                    Some("a🙂"),
                    Some("🙂"),
                    None,
                ],
            )
            .into_column(),
            Series::new(
                "arabic".into(),
                [Some("١٢ abc 45"), Some(""), None, Some("١٢")],
            )
            .into_column(),
        ],
    )
    .expect("el frame Parquet debe ser válido");
    let mut parquet_frame = source_frame.clone();
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut parquet_frame)
        .expect("se debe escribir el Parquet temporal");
    let schema = read_parquet_schema_frame(&path).expect("se debe leer el esquema Parquet");
    let row_count = source_frame.height();
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "dataset.parquet".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "text".to_owned(),
            to: "description".to_owned(),
        }],
        keep_columns: Some(vec!["text".to_owned(), "arabic".to_owned()]),
        text_extractions: vec![
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::FirstToken,
                name: "first".to_owned(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::LastToken,
                name: "last".to_owned(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::Letters,
                name: "letters".to_owned(),
                delimiter: None,
            },
            TextExtraction {
                source: "arabic".to_owned(),
                kind: ExtractionKind::Digits,
                name: "digits".to_owned(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::Before,
                name: "before".to_owned(),
                delimiter: Some("🙂".to_owned()),
            },
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::After,
                name: "after".to_owned(),
                delimiter: Some("🙂".to_owned()),
            },
            TextExtraction {
                source: "text".to_owned(),
                kind: ExtractionKind::Before,
                name: "missing".to_owned(),
                delimiter: Some("NO".to_owned()),
            },
        ],
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicar las extracciones");

    assert!(dataset.source_backed);
    assert_eq!(result.extracted_column_count, 7);
    assert_eq!(
        dataset.frame.get_column_names(),
        [
            "description",
            "arabic",
            "first",
            "last",
            "letters",
            "digits",
            "before",
            "after",
            "missing"
        ]
    );
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    let rows = result.dataset.rows;
    assert_eq!(rows[0][2].as_deref(), Some("José"));
    assert_eq!(rows[0][3].as_deref(), Some("123🙂resto"));
    assert_eq!(rows[0][4].as_deref(), Some("José"));
    assert_eq!(rows[0][5].as_deref(), Some("45"));
    assert_eq!(rows[0][6].as_deref(), Some("  José Pérez 123"));
    assert_eq!(rows[0][7].as_deref(), Some("resto"));
    assert_eq!(rows[0][8], None);
    assert_eq!(rows[1][6].as_deref(), Some("a"));
    assert_eq!(rows[1][7].as_deref(), Some(""));
    assert_eq!(rows[2][6].as_deref(), Some(""));
    assert_eq!(rows[2][7].as_deref(), Some(""));
    assert_eq!(rows[3][2], None);
    assert_eq!(rows[3][8], None);
}

#[test]
fn source_backed_contact_normalizations_match_eager_and_feed_extractions() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let source_frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "email".into(),
                [
                    Some("\u{a0}A@B.COM\u{a0}"),
                    None,
                    Some("i\u{307}@EXAMPLE.COM"),
                    Some("ok@example.com"),
                ],
            )
            .into_column(),
            Series::new(
                "phone".into(),
                [
                    Some("\u{a0}+1 (809) 555-01\u{a0}"),
                    Some("809-12"),
                    None,
                    Some("+"),
                ],
            )
            .into_column(),
            Series::new(
                "address".into(),
                [
                    Some(" Calle\u{a0}Uno\nNorte "),
                    Some(" 12 "),
                    None,
                    Some("ok"),
                ],
            )
            .into_column(),
        ],
    )
    .expect("el frame Parquet debe ser válido");
    let mut parquet_frame = source_frame.clone();
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut parquet_frame)
        .expect("se debe escribir el Parquet temporal");
    let schema = read_parquet_schema_frame(&path).expect("se debe leer el esquema Parquet");
    let row_count = source_frame.height();
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "dataset.parquet".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "email".to_owned(),
            to: "mail".to_owned(),
        }],
        keep_columns: Some(vec![
            "email".to_owned(),
            "phone".to_owned(),
            "address".to_owned(),
        ]),
        contact_normalizations: vec![
            ContactNormalization {
                column: "email".to_owned(),
                kind: ContactKind::Email,
            },
            ContactNormalization {
                column: "phone".to_owned(),
                kind: ContactKind::Phone,
            },
            ContactNormalization {
                column: "address".to_owned(),
                kind: ContactKind::Address,
            },
        ],
        text_extractions: vec![TextExtraction {
            source: "email".to_owned(),
            kind: ExtractionKind::Before,
            name: "user".to_owned(),
            delimiter: Some("@".to_owned()),
        }],
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicar los contactos");

    assert!(dataset.source_backed);
    assert_eq!(
        (
            result.normalized_contact_cell_count,
            result.normalized_contact_column_count,
            result.extracted_column_count
        ),
        (6, 3, 1)
    );
    assert_eq!(
        dataset.frame.get_column_names(),
        ["mail", "phone", "address", "user"]
    );
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");
    assert!(output.equals_missing(&expected));
    let rows = result.dataset.rows;
    assert_eq!(rows[0][0].as_deref(), Some("a@b.com"));
    assert_eq!(rows[0][1].as_deref(), Some("+180955501"));
    assert_eq!(rows[0][2].as_deref(), Some("Calle Uno Norte"));
    assert_eq!(rows[0][3].as_deref(), Some("a"));
    assert_eq!(rows[1][0], None);
    assert_eq!(rows[1][1].as_deref(), Some("80912"));
    assert_eq!(rows[1][2].as_deref(), Some("12"));
    assert_eq!(rows[2][3].as_deref(), Some("i\u{307}"));
    assert_eq!(rows[3][0].as_deref(), Some("ok@example.com"));
    assert_eq!(rows[3][1].as_deref(), Some("+"));
}

#[test]
fn source_backed_text_and_null_filters_keep_eager_semantics() {
    let path = temporary_csv("name,tag\nO'Reilly,\nOmar,customer\n");
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let recipe = TransformRecipe {
        filters: vec![
            RecipeFilter {
                column: "name".to_owned(),
                operator: RecipeFilterOperator::Eq,
                value: Some("O'Reilly".to_owned()),
            },
            RecipeFilter {
                column: "tag".to_owned(),
                operator: RecipeFilterOperator::IsNull,
                value: None,
            },
        ],
        keep_columns: Some(vec!["name".to_owned()]),
        ..TransformRecipe::default()
    };
    let expected = expected_recipe_outcome(&source_frame, &recipe)
        .expect("la receta eager debe ser válida")
        .frame;

    let result = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect("la receta source-backed debe publicarse");
    let output_path = dataset
        .source_path
        .as_deref()
        .expect("el resultado debe conservar una fuente Parquet");
    let output = read_parquet_frame(output_path).expect("el Parquet resultante debe leerse");

    assert!(output.equals_missing(&expected));
    assert_eq!(result.removed_row_count, 1);
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("O'Reilly"));
}

#[test]
fn materializes_a_deferred_dataset_only_when_an_operation_requires_rows() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let history = HistoryManager::deferred().expect("el historial diferido debe inicializarse");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    materialize_loaded_dataset(&mut dataset)
        .expect("la operación debe materializar la fuente sin cambiarla");

    assert!(!dataset.source_backed);
    assert_eq!(dataset.frame.height(), 2);
    assert_eq!(dataset.row_count, 2);
    assert_eq!(
        preview_value(dataset.frame.column("city").unwrap().get(0).unwrap()),
        Some("Santo Domingo".to_owned())
    );
}

#[test]
fn large_source_backed_materialization_requires_available_memory_budget() {
    let required = MATERIALIZATION_GUARD_THRESHOLD_BYTES
        .saturating_mul(MATERIALIZATION_ESTIMATE_MULTIPLIER)
        .saturating_add(MATERIALIZATION_RESERVE_BYTES);
    let error = materialization_budget_error(
        MATERIALIZATION_GUARD_THRESHOLD_BYTES,
        required.saturating_sub(1),
    )
    .expect("la materialización grande debe rechazar RAM insuficiente");

    assert!(error.contains("materializar una fuente o snapshot grande"));
    assert!(error.contains("RAM disponible"));
}

#[test]
fn materialization_budget_does_not_block_small_sources_or_exact_capacity() {
    assert!(materialization_budget_error(
        MATERIALIZATION_GUARD_THRESHOLD_BYTES.saturating_sub(1),
        1,
    )
    .is_none());

    let required = MATERIALIZATION_GUARD_THRESHOLD_BYTES
        .saturating_mul(MATERIALIZATION_ESTIMATE_MULTIPLIER)
        .saturating_add(MATERIALIZATION_RESERVE_BYTES);
    assert!(
        materialization_budget_error(MATERIALIZATION_GUARD_THRESHOLD_BYTES, required,).is_none()
    );
}

#[test]
fn source_backed_profile_matches_the_in_memory_profile_without_retaining_rows() {
    let path = temporary_csv(
        "city,segment,amount,when\nSanto Domingo,Pyme,10,2025-01-01\nSanto Domingo,Pyme,20,2025-01-02\nSantiago,Pyme,30,2025-01-03\nSantiago,Pyme,30,2025-01-03\nLa Romana,Empresa,40,2025-01-04\nLa Romana,Empresa,50,2025-01-05\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let expected = profile_dataset(&frame).expect("el perfil en memoria debe calcularse");
    let (_, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let mut updates = Vec::new();
    let actual = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        |stage, percent| updates.push((stage, percent)),
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil source-backed debe calcularse");

    assert_eq!(actual.row_count, expected.row_count);
    assert_eq!(actual.duplicate_row_count, expected.duplicate_row_count);
    assert_eq!(
        actual.near_duplicate_row_count,
        expected.near_duplicate_row_count
    );
    assert_eq!(actual.columns, expected.columns);
    let date_profile = actual
        .columns
        .iter()
        .find(|column| column.name == "when")
        .expect("el perfil source-backed debe incluir la columna temporal");
    assert_eq!(date_profile.minimum.as_deref(), Some("2025-01-01"));
    assert_eq!(date_profile.maximum.as_deref(), Some("2025-01-05"));
    assert_eq!(
        actual.categorical_group_summaries,
        expected.categorical_group_summaries
    );
    assert_eq!(actual.temporal_series, expected.temporal_series);
    assert!(actual.numeric_correlations.is_none());
    assert_eq!(
        updates.first(),
        Some(&("Preparando una copia de trabajo", 0))
    );
    assert!(updates
        .iter()
        .any(|(stage, _)| *stage == "Analizando filas y columnas"));
    assert!(updates.windows(2).all(|pair| pair[0].1 <= pair[1].1));
}

#[test]
fn source_backed_exact_duplicates_from_fingerprints_match_the_in_memory_count() {
    // REN-01: a comma moved between columns, a missing value, a leading space
    // and a different case are not exact repeats; only the last row is.
    let path = temporary_csv("a,b\n\"x,y\",z\nx,\"y,z\"\n,z\nx,\n x,z\nX,z\nx,z\nx,z\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let expected = profile_dataset(&frame).expect("el perfil en memoria debe calcularse");
    let (_, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let actual = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil source-backed debe calcularse");

    assert_eq!(actual.duplicate_row_count, 1);
    assert_eq!(actual.duplicate_row_count, expected.duplicate_row_count);
    assert_eq!(
        actual.near_duplicate_row_count,
        expected.near_duplicate_row_count
    );
    assert_eq!(actual.columns, expected.columns);
}

#[test]
fn materialized_history_snapshot_profiles_without_using_the_active_frame() {
    let frame = df![
        "city" => &["Santo Domingo", "Santiago", "Santiago"],
        "amount" => &[10_i64, 20, 20],
        "score" => &[1_i64, 2, 2]
    ]
    .expect("el dataset debe construirse");
    let expected = profile_dataset(&frame).expect("el perfil en memoria debe calcularse");
    let history = HistoryManager::new(&frame).expect("el historial durable debe inicializarse");
    let dataset = LoadedDataset {
        source_path: None,
        file_name: "materialized.parquet".to_owned(),
        file_size_bytes: 256,
        row_count: frame.height(),
        frame: frame.clone(),
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let (snapshot_path, snapshot_size, row_count) = current_history_parquet_snapshot(&dataset)
        .expect("el cursor durable debe exponer un snapshot Parquet");
    let actual = profile_source_backed_with_progress(
        &snapshot_path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        snapshot_size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil del snapshot Parquet debe calcularse");

    assert_eq!(actual.row_count, expected.row_count);
    assert_eq!(actual.duplicate_row_count, expected.duplicate_row_count);
    assert_eq!(actual.columns, expected.columns);
    assert_eq!(
        actual.categorical_group_summaries,
        expected.categorical_group_summaries
    );
    assert_eq!(actual.temporal_series, expected.temporal_series);
    assert_eq!(actual.numeric_correlations, expected.numeric_correlations);
    assert_eq!(dataset.frame.height(), 3);
}

#[test]
fn source_backed_quality_validation_matches_the_in_memory_contract() {
    let path = temporary_csv(
        "status,code,amount,when,comment,country\nok,A,10,2024-01-01,ready,DO\nskip,B,20,2024-06-15,,US\nok,A,30,2025-01-01,valid,DO\n",
    );
    let frame = read_delimited_frame(&path, "csv").expect("el CSV debe leerse como texto");
    let mut non_empty = quality_rule("comment", QualityRuleKind::NonEmpty);
    non_empty.max_invalid = Some(1);
    let mut allowed = quality_rule("status", QualityRuleKind::AllowedValues);
    allowed.values = Some(vec!["ok".to_owned(), "skip".to_owned()]);
    let mut regex = quality_rule("code", QualityRuleKind::Regex);
    regex.pattern = Some("^[A-Z]$".to_owned());
    let mut date_range = quality_rule("when", QualityRuleKind::DateRange);
    date_range.min_date = Some("2024-01-01".to_owned());
    date_range.max_date = Some("2024-12-31".to_owned());
    date_range.max_invalid = Some(1);
    let mut conditional = quality_rule("comment", QualityRuleKind::Conditional);
    conditional.when = Some(QualityCondition {
        column: "status".to_owned(),
        operator: Some(QualityComparison::Eq),
        value: Some("ok".to_owned()),
    });
    conditional.then = Some(Box::new(quality_rule("comment", QualityRuleKind::NonEmpty)));
    let mut referential = quality_rule("country", QualityRuleKind::ReferentialIntegrity);
    referential.columns = Some(vec!["country".to_owned()]);
    referential.reference_values = Some(vec!["DO".to_owned(), "US".to_owned()]);
    let mut dtype = quality_rule("status", QualityRuleKind::Dtype);
    dtype.dtype = Some("string".to_owned());
    let mut schema = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::SchemaContract);
    schema.columns = Some(
        ["status", "code", "amount", "when", "comment", "country"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    );
    schema.required_order = Some(
        schema
            .columns
            .clone()
            .expect("el esquema debe tener columnas"),
    );
    let mut row_count = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::RowCount);
    row_count.min = Some(3.0);
    row_count.max = Some(3.0);
    let unique = quality_rule("code", QualityRuleKind::Unique);
    let mut unique_together = quality_rule("status", QualityRuleKind::UniqueTogether);
    unique_together.columns = Some(vec!["status".to_owned(), "country".to_owned()]);
    let monotonic = quality_rule("code", QualityRuleKind::Monotonic);
    let mut aggregate = quality_rule("amount", QualityRuleKind::AggregateCheck);
    aggregate.aggregate = Some(QualityAggregate::Sum);
    aggregate.expected = Some(60.0);
    let mut drift = quality_rule("amount", QualityRuleKind::DistributionDrift);
    drift.baseline = Some(vec!["10".to_owned(), "20".to_owned(), "30".to_owned()]);
    let rules = vec![
        quality_rule("country", QualityRuleKind::NotNull),
        non_empty,
        allowed,
        regex,
        date_range,
        conditional,
        referential,
        dtype,
        schema,
        row_count,
        unique,
        unique_together,
        monotonic,
        aggregate,
        drift,
    ];
    let expected =
        evaluate_quality_rules(&frame, &rules).expect("la validación en memoria debe funcionar");
    let actual = evaluate_source_quality_rules_with_cancel(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).expect("la fuente debe existir").len(),
        frame.height(),
        &rules,
        || false,
    )
    .expect("la validación source-backed debe funcionar");

    assert_eq!(actual.passed, expected.passed);
    assert_eq!(actual.row_count, expected.row_count);
    assert_eq!(actual.failed_rules, expected.failed_rules);
    assert_eq!(actual.rules.len(), expected.rules.len());
    for (actual_rule, expected_rule) in actual.rules.iter().zip(expected.rules.iter()) {
        assert_eq!(actual_rule.kind, expected_rule.kind);
        assert_eq!(actual_rule.checked_count, expected_rule.checked_count);
        assert_eq!(actual_rule.invalid_count, expected_rule.invalid_count);
        assert_eq!(actual_rule.passed, expected_rule.passed);
    }

    assert!(source_quality_rule_is_incremental(&quality_rule(
        "code",
        QualityRuleKind::Unique,
    )));
}

#[test]
fn source_backed_parquet_export_streams_through_a_private_snapshot() {
    let source = temporary_csv("city,amount\nSanto Domingo,10\nSantiago,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.parquet");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_parquet_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación source-backed debe funcionar");
    let exported = read_parquet_frame(&destination)
        .expect("la salida Parquet debe poder leerse")
        .height();

    assert_eq!(result.format, "Parquet");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(exported, 2);
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert_eq!(directory.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_backed_csv_export_streams_without_materializing_the_active_frame() {
    let source = temporary_csv("city,amount\nSanto Domingo,10\nSantiago,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.csv");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_csv_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación CSV source-backed debe funcionar");
    let exported = read_delimited_frame(&destination, "csv")
        .expect("la salida CSV debe poder leerse")
        .height();

    assert_eq!(result.format, "CSV");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(exported, 2);
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert!(source.is_file());
    assert!(destination.is_file());
}

#[test]
fn source_backed_xlsx_export_counts_cells_with_replaced_control_characters() {
    // RV19: the large-file path must also say how many cells changed.
    let source = temporary_csv("texto,n\ncon\u{1}control,1\nnormal,2\nvertical\u{b}tab,3\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("control.xlsx");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let result = export_source_backed_xlsx_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        3,
        &destination,
        |_, _| {},
        || false,
    )
    .expect("la exportación Excel source-backed debe funcionar");

    assert_eq!(result.replaced_control_cell_count, 2);
}

#[test]
fn source_backed_xlsx_export_streams_rows_without_materializing_the_active_frame() {
    let source = temporary_csv("name,amount\nO'Brien,10\n=SUM(A1:A2),20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.xlsx");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_xlsx_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        2,
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación Excel source-backed debe funcionar");

    let bytes = fs::read(&destination).expect("el XLSX debe existir");
    assert_eq!(&bytes[..2], b"PK");
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("O&apos;Brien"));
    assert!(sheet.contains("=SUM(A1:A2)"));
    assert!(sheet.contains("t=\"inlineStr\""));
    let mut workbook = open_workbook_auto(&destination).expect("el XLSX debe poder reabrirse");
    let range = workbook
        .worksheet_range("dataset")
        .expect("la hoja dataset debe existir");
    assert_eq!(
        range.get((0, 0)).map(ToString::to_string).as_deref(),
        Some("name")
    );
    assert_eq!(
        range.get((2, 0)).map(ToString::to_string).as_deref(),
        Some("=SUM(A1:A2)")
    );
    assert_eq!(result.format, "Excel");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert!(source.is_file());
    assert_eq!(directory.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_backed_sqlite_export_streams_rows_without_materializing_the_active_frame() {
    let source = temporary_csv("name,amount\nO'Brien,10\n,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.sqlite");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_sqlite_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        2,
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación SQLite source-backed debe funcionar");

    let connection = Connection::open(&destination).expect("la base SQLite debe abrirse");
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM dataset", [], |row| row.get(0))
        .unwrap();
    let name: Option<String> = connection
        .query_row("SELECT name FROM dataset WHERE amount = '10'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(name.as_deref(), Some("O'Brien"));
    assert_eq!(result.format, "SQLite");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert!(source.is_file());
    assert_eq!(directory.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_backed_sql_export_streams_without_materializing_the_active_frame() {
    let source = temporary_csv("name,amount\nO'Brien,10\nSantiago,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.sql");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_sql_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación SQL source-backed debe funcionar");

    let script = fs::read_to_string(&destination).expect("la salida SQL debe poder leerse");
    assert_eq!(result.format, "SQL");
    assert_eq!(result.protected_column_count, 0);
    assert!(script.contains("INSERT INTO \"dataset\""));
    assert!(script.contains("'O''Brien'"));
    assert!(script.contains("COMMIT;"));
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert!(source.is_file());
    assert!(destination.is_file());
    assert!(!directory.path().join("dataset.parquet").exists());
}

#[test]
fn source_backed_global_quality_rules_count_duplicates_across_blocks() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 1;
    let mut contents = String::from("id,group,ordered,amount\n");
    for row_index in 0..row_count {
        let id = if row_index == LOCAL_QUERY_BLOCK_ROWS {
            "0".to_owned()
        } else {
            row_index.to_string()
        };
        let group = if row_index == LOCAL_QUERY_BLOCK_ROWS {
            "segment-0".to_owned()
        } else {
            format!("segment-{row_index}")
        };
        let ordered = if row_index == LOCAL_QUERY_BLOCK_ROWS {
            "0"
        } else {
            "a"
        };
        contents.push_str(&format!("{id},{group},{ordered},1\n"));
    }
    let path = temporary_csv(&contents);
    let frame = read_delimited_frame(&path, "csv").expect("el CSV debe leerse como texto");
    let unique = quality_rule("id", QualityRuleKind::Unique);
    let mut unique_together = quality_rule("id", QualityRuleKind::UniqueTogether);
    unique_together.columns = Some(vec!["id".to_owned(), "group".to_owned()]);
    let monotonic = quality_rule("ordered", QualityRuleKind::Monotonic);
    let mut aggregate = quality_rule("amount", QualityRuleKind::AggregateCheck);
    aggregate.aggregate = Some(QualityAggregate::Sum);
    aggregate.expected = Some(row_count as f64);
    let rules = vec![unique, unique_together, monotonic, aggregate];

    let expected =
        evaluate_quality_rules(&frame, &rules).expect("la validación en memoria debe funcionar");
    let actual = evaluate_source_quality_rules_with_cancel(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        &rules,
        || false,
    )
    .expect("la validación global source-backed debe funcionar");

    assert_eq!(actual.failed_rules, expected.failed_rules);
    assert_eq!(
        actual
            .rules
            .iter()
            .map(|rule| rule.invalid_count)
            .collect::<Vec<_>>(),
        vec![1, 1, 1, 0]
    );
}

#[test]
fn source_backed_json_export_streams_without_leaving_private_artifacts() {
    let source = temporary_csv("city,amount\nSanto Domingo,10\nSantiago,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.json");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_json_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("la exportación JSON source-backed debe funcionar");
    let exported: JsonValue =
        serde_json::from_slice(&fs::read(&destination).expect("la salida JSON debe existir"))
            .expect("la salida JSON debe ser válida");

    assert_eq!(result.format, "JSON");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(exported.as_array().map(Vec::len), Some(2));
    assert_eq!(
        exported[0]["city"],
        JsonValue::String("Santo Domingo".to_owned())
    );
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert_eq!(directory.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_backed_bundle_streams_dataset_and_builds_dictionary_without_rows_in_memory() {
    let source = temporary_csv("city,amount\nSanto Domingo,10\n,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported.zip");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut progress = Vec::new();
    let result = export_source_backed_bundle_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        2,
        None,
        None,
        &destination,
        |stage, percent| progress.push((stage, percent)),
        || false,
    )
    .expect("el Bundle source-backed debe publicarse");

    let bytes = fs::read(&destination).expect("el Bundle debe existir");
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for name in ["dataset.csv", "dictionary.json", "manifest.json"] {
        assert!(archive.by_name(name).is_ok(), "falta {name} en el Bundle");
    }
    let mut dictionary = String::new();
    archive
        .by_name("dictionary.json")
        .unwrap()
        .read_to_string(&mut dictionary)
        .unwrap();
    let dictionary: JsonValue = serde_json::from_str(&dictionary).unwrap();
    assert_eq!(dictionary["columns"][0]["name"], "city");
    assert_eq!(dictionary["columns"][0]["nullCount"], 1);
    assert_eq!(dictionary["columns"][1]["name"], "amount");
    assert_eq!(dictionary["columns"][1]["nullCount"], 0);
    assert_eq!(result.format, "Paquete Columnia");
    assert_eq!(result.protected_column_count, 0);
    assert_eq!(progress.last(), Some(&("Exportación lista", 100)));
    assert!(source.is_file());
    assert_eq!(directory.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_backed_bundle_includes_validated_recipe_without_materializing_rows() {
    let source = temporary_csv("city,amount\nSanto Domingo,10\nSantiago,20\n");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let destination = directory.path().join("exported-with-recipe.zip");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let recipe = complete_stored_recipe();

    export_source_backed_bundle_atomic(
        &source,
        expected_size,
        test_source_format(&source),
        2,
        None,
        Some(&recipe),
        &destination,
        |_, _| {},
        || false,
    )
    .expect("el Bundle source-backed debe conservar la receta");

    let bytes = fs::read(&destination).expect("el Bundle debe existir");
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut recipe_json = String::new();
    archive
        .by_name("recipe.json")
        .expect("falta recipe.json en el Bundle source-backed")
        .read_to_string(&mut recipe_json)
        .unwrap();
    let recipe_value: JsonValue = serde_json::from_str(&recipe_json).unwrap();
    assert_eq!(recipe_value["name"], "Limpieza completa");

    let mut manifest_json = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest_json)
        .unwrap();
    let manifest: JsonValue = serde_json::from_str(&manifest_json).unwrap();
    assert_eq!(manifest["recipeFile"], "recipe.json");
    let expected_hash = hex::encode(Sha256::digest(recipe_json.as_bytes()));
    assert!(manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| file["path"] == "recipe.json" && file["sha256"] == expected_hash));
    assert!(source.is_file());
}

#[test]
fn reports_ordered_csv_loading_phases() {
    let path = temporary_csv("city\nSanto Domingo\n");
    let mut updates = Vec::new();

    load_csv_with_progress(
        &path,
        |stage, percent| updates.push((stage, percent)),
        || false,
    )
    .expect("el CSV debe cargar");

    assert_eq!(
        updates,
        vec![
            ("Validando archivo", 10),
            ("Leyendo y detectando columnas", 25),
            ("Preparando vista previa", 85),
            ("Preparando sesión", 95),
        ]
    );
}

#[test]
fn rejects_unsupported_dataset_files() {
    // QA-39: a unique name; the fixed one could collide between runs.
    let file = tempfile::Builder::new()
        .prefix("columnia-invalid-dataset-")
        .suffix(".bin")
        .tempfile()
        .expect("se debe poder crear el archivo temporal");
    let path = file.path().to_path_buf();

    let error = validate_dataset_file(&path)
        .expect_err("un archivo que no es un dataset compatible debe rechazarse");

    assert!(error.contains("admite CSV, TSV, TXT delimitado, JSON, Parquet y libros Excel/ODS"));
}

#[test]
fn canonicalizes_dataset_reads_and_write_parents() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let nested = directory.path().join("nested");
    fs::create_dir(&nested).expect("se debe crear la subcarpeta");
    let dataset = directory.path().join("datos.csv");
    fs::write(&dataset, "value\n1\n").expect("se debe crear el dataset");
    let non_canonical_dataset = nested.join("..").join("datos.csv");

    let (canonical_dataset, _, extension) =
        validate_dataset_file(&non_canonical_dataset).expect("la ruta equivalente debe validarse");
    let destination =
        canonicalize_write_destination(&nested.join("..").join("salida.csv"), "la exportación")
            .expect("la carpeta de salida debe canonicalizarse");

    assert_eq!(canonical_dataset, fs::canonicalize(dataset).unwrap());
    assert_eq!(extension, "csv");
    assert_eq!(
        destination,
        fs::canonicalize(directory.path())
            .unwrap()
            .join("salida.csv")
    );
}

#[test]
fn rejects_directories_as_read_sources_or_write_destinations() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");

    let read_error = canonicalize_existing_file(directory.path(), "el dataset seleccionado")
        .expect_err("un directorio no es un dataset");
    let write_error = canonicalize_write_destination(directory.path(), "la exportación")
        .expect_err("un directorio no es un archivo de destino");

    assert!(read_error.contains("archivo regular"));
    assert!(write_error.contains("archivo regular"));
}

#[cfg(unix)]
#[test]
fn rejects_symbolic_links_for_reads_and_existing_destinations() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let target = directory.path().join("target.csv");
    let link = directory.path().join("link.csv");
    let dangling_link = directory.path().join("dangling.csv");
    fs::write(&target, "value\n1\n").expect("se debe crear el archivo real");
    symlink(&target, &link).expect("se debe crear el enlace simbólico");
    symlink(directory.path().join("missing.csv"), &dangling_link)
        .expect("se debe crear el enlace simbólico colgante");

    let read_error = canonicalize_existing_file(&link, "el dataset seleccionado")
        .expect_err("una lectura no debe seguir enlaces simbólicos");
    let write_error = canonicalize_write_destination(&link, "la exportación")
        .expect_err("una escritura no debe seguir enlaces simbólicos");
    let dangling_error = canonicalize_write_destination(&dangling_link, "la exportación")
        .expect_err("una escritura no debe aceptar enlaces simbólicos colgantes");

    assert!(read_error.contains("enlace simbólico"));
    assert!(write_error.contains("enlace simbólico"));
    assert!(dangling_error.contains("enlace simbólico"));
}

#[cfg(windows)]
#[test]
fn a_directory_junction_is_refused_as_a_reparse_point_without_privileges() {
    // QA-57: the symlink test above returns early when Windows refuses the
    // privilege, so the reparse-point check was never exercised. A junction
    // needs no privilege.
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let target = directory.path().join("real");
    let junction = directory.path().join("union");
    fs::create_dir(&target).unwrap();
    let output = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(&target)
        .output()
        .expect("mklink");
    assert!(output.status.success(), "mklink /J: {output:?}");

    let file = directory.path().join("normal.csv");
    fs::write(&file, "valor\n1\n").unwrap();
    assert!(!is_symbolic_link_or_reparse_point(
        &fs::symlink_metadata(&file).unwrap()
    ));
    assert!(is_symbolic_link_or_reparse_point(
        &fs::symlink_metadata(&junction).unwrap()
    ));
    let error = canonicalize_write_destination(&junction, "la exportación")
        .expect_err("una unión no es un destino válido");
    assert!(
        error.contains("enlace simbólico o punto de reanálisis"),
        "{error}"
    );
}

#[cfg(windows)]
#[test]
fn a_destination_that_cannot_be_inspected_is_an_error_not_a_new_file() {
    // QA-57: only «does not exist» means a new file; any other error while
    // reading the destination must stop the write.
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let error = canonicalize_write_destination(&directory.path().join("a?b.csv"), "la exportación")
        .expect_err("un nombre inválido no se puede comprobar");
    assert!(error.contains("No se pudo verificar el destino"), "{error}");
}

#[cfg(windows)]
#[test]
fn rejects_windows_reparse_points_including_dangling_links() {
    use std::io::ErrorKind;
    use std::os::windows::fs::symlink_file;

    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let target = directory.path().join("target.csv");
    let link = directory.path().join("link.csv");
    let dangling_link = directory.path().join("dangling.csv");
    fs::write(&target, "value\n1\n").expect("se debe crear el archivo real");

    match symlink_file(&target, &link) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::PermissionDenied => return,
        Err(error) => panic!("no se pudo crear el enlace simbólico de prueba: {error}"),
    }
    match symlink_file(directory.path().join("missing.csv"), &dangling_link) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::PermissionDenied => return,
        Err(error) => {
            panic!("no se pudo crear el enlace simbólico colgante de prueba: {error}")
        }
    }

    let read_error = canonicalize_existing_file(&link, "el dataset seleccionado")
        .expect_err("una lectura no debe seguir reparse points");
    let write_error = canonicalize_write_destination(&link, "la exportación")
        .expect_err("una escritura no debe seguir reparse points");
    let dangling_read_error = canonicalize_existing_file(&dangling_link, "el dataset seleccionado")
        .expect_err("una lectura no debe aceptar enlaces simbólicos colgantes");
    let dangling_write_error = canonicalize_write_destination(&dangling_link, "la exportación")
        .expect_err("una escritura no debe aceptar enlaces simbólicos colgantes");

    assert!(read_error.contains("punto de reanálisis"));
    assert!(write_error.contains("punto de reanálisis"));
    assert!(dangling_read_error.contains("punto de reanálisis"));
    assert!(dangling_write_error.contains("punto de reanálisis"));
}

// QA-04: a directory junction needs no privilege, so this test always runs
// its assertions on Windows (the symlink test above returns early without
// developer mode).
#[cfg(windows)]
#[test]
fn rejects_a_directory_junction_as_source_and_destination() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let target = directory.path().join("real");
    let junction = directory.path().join("union.csv");
    fs::create_dir(&target).expect("se debe crear la carpeta real");
    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&junction)
        .arg(&target)
        .stdout(std::process::Stdio::null())
        .status()
        .expect("mklink debe ejecutarse");
    assert!(
        status.success(),
        "mklink /J debe crear la unión sin privilegios"
    );

    let read_error = canonicalize_existing_file(&junction, "el dataset seleccionado")
        .expect_err("una lectura no debe seguir una unión");
    let write_error = canonicalize_write_destination(&junction, "la exportación")
        .expect_err("una escritura no debe seguir una unión");

    assert!(read_error.contains("punto de reanálisis"), "{read_error}");
    assert!(write_error.contains("punto de reanálisis"), "{write_error}");
}

#[test]
fn accepts_a_dataset_above_the_previous_500_mebibyte_threshold() {
    let path = temporary_csv("value\n");
    let previous_limit = 500_u64 * 1024 * 1024;
    File::options()
        .write(true)
        .open(&path)
        .expect("se debe poder abrir el CSV temporal")
        .set_len(previous_limit + 1)
        .expect("se debe poder crear un archivo disperso grande");

    let (_, size, extension) = validate_dataset_file(&path)
        .expect("el tamaño no debe impedir seleccionar un dataset compatible");

    assert_eq!(size, previous_limit + 1);
    assert_eq!(extension, "csv");
}

#[test]
fn returns_a_bounded_page_from_an_offset() {
    let path = temporary_csv("value\nfirst\nsecond\nthird\nfourth\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let page = dataset_page(&frame, 2, 2).expect("la página debe existir");

    assert_eq!(page.offset, 2);
    assert_eq!(page.rows.len(), 2);
    assert_eq!(page.rows[0][0].as_deref(), Some("third"));
    assert_eq!(page.rows[1][0].as_deref(), Some("fourth"));
}

#[test]
fn reads_only_the_schema_for_parquet_query_validation() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let mut frame =
        df!["id" => &[1_i64, 2], "name" => &["A", "B"]].expect("el frame Parquet debe ser válido");
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut frame)
        .expect("se debe escribir el Parquet temporal");

    let schema = read_parquet_schema_frame(&path).expect("se debe leer el esquema Parquet");

    assert_eq!(schema.height(), 0);
    assert_eq!(schema.column("id").unwrap().dtype(), &DataType::Int64);
    assert_eq!(schema.column("name").unwrap().dtype(), &DataType::String);
}

#[test]
fn reads_a_page_from_the_parquet_snapshot_with_slice_pushdown() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let mut frame = df![
        "id" => &[1_i64, 2, 3, 4],
        "name" => &["A", "B", "C", "D"]
    ]
    .expect("el frame Parquet debe ser válido");
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut frame)
        .expect("se debe escribir el Parquet temporal");

    let page = dataset_page_from_parquet(&path, frame.height(), 1, 2)
        .expect("la página debe leerse desde el snapshot");

    assert_eq!(page.offset, 1);
    assert_eq!(page.rows.len(), 2);
    assert_eq!(page.rows[0][0].as_deref(), Some("2"));
    assert_eq!(page.rows[1][1].as_deref(), Some("C"));
}

#[test]
fn reads_a_page_from_an_unchanged_delimited_source() {
    let path = temporary_csv("value\nfirst\nsecond\nthird\nfourth\n");

    let page = dataset_page_from_source(&path, "csv", 4, 1, 2)
        .expect("la página debe leerse desde la fuente delimitada");

    assert_eq!(page.offset, 1);
    assert_eq!(
        page.rows,
        vec![
            vec![Some("second".to_owned())],
            vec![Some("third".to_owned())],
        ]
    );
}

#[test]
fn rejects_oversized_pages() {
    let frame = DataFrame::empty();

    let error = dataset_page(&frame, 0, MAX_PAGE_SIZE + 1)
        .expect_err("una página excesiva debe rechazarse");

    assert!(error.contains("entre 1 y 200"));
}

#[test]
fn local_query_is_read_only_projected_and_bounded() {
    let frame = df![
        "city" => &["Santo Domingo", "Santiago", "La Vega"],
        "value" => &[10_i64, 20_i64, 30_i64]
    ]
    .unwrap();
    let result = execute_local_query(&frame, "SELECT city, value FROM dataset LIMIT 1 OFFSET 1")
        .expect("la consulta segura debe ejecutarse");
    assert_eq!(
        result
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["city", "value"]
    );
    assert_eq!(result.row_count, 3);
    assert_eq!(result.offset, 1);
    assert_eq!(
        result.rows,
        vec![vec![Some("Santiago".to_owned()), Some("20".to_owned())]]
    );
    assert!(result.truncated);
    assert!(execute_local_query(&frame, "DELETE FROM dataset").is_err());
    assert!(execute_local_query(&frame, "SELECT * FROM dataset LIMIT 201").is_err());
    assert!(execute_local_query(&frame, "SELECT missing FROM dataset").is_err());
}

#[test]
fn parquet_backed_local_queries_match_materialized_results_across_blocks() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 3;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let groups = (0..row_count)
        .map(|index| {
            if index.is_multiple_of(2) {
                "even".to_owned()
            } else {
                "odd".to_owned()
            }
        })
        .collect::<Vec<_>>();
    let frame = DataFrame::new(
        row_count,
        vec![
            Column::new("id".into(), ids),
            Column::new("group".into(), groups),
        ],
    )
    .expect("el frame de consulta debe ser válido");
    {
        let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
        let mut snapshot = frame.clone();
        ParquetWriter::new(&mut file)
            .finish(&mut snapshot)
            .expect("se debe escribir el Parquet temporal");
    }

    for query in [
        "SELECT id, group FROM dataset WHERE id >= 16382 LIMIT 7",
        "SELECT group, COUNT(*) AS total FROM dataset GROUP BY group LIMIT 10",
    ] {
        let eager =
            execute_local_query(&frame, query).expect("la consulta materializada debe ejecutarse");
        let parquet =
            execute_local_query_from_parquet_with_cancel(&path, frame.height(), query, &|| false)
                .expect("la consulta respaldada por Parquet debe ejecutarse");
        assert_eq!(parquet, eager, "la consulta debe conservar su paridad");
    }
}

#[test]
fn parquet_backed_local_query_honors_cancellation_and_rejects_stale_row_count() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("source.parquet");
    let mut frame = df!["id" => &[1_i64, 2, 3]].expect("el frame debe ser válido");
    let mut file = File::create(&path).expect("se debe crear el Parquet temporal");
    ParquetWriter::new(&mut file)
        .finish(&mut frame)
        .expect("se debe escribir el Parquet temporal");
    drop(file);

    let cancelled = execute_local_query_from_parquet_with_cancel(
        &path,
        frame.height(),
        "SELECT * FROM dataset",
        &|| true,
    )
    .expect_err("una consulta cancelada no debe leer el snapshot");
    assert_eq!(cancelled, OPERATION_CANCELLED_MESSAGE);

    let stale = execute_local_query_from_parquet_with_cancel(
        &path,
        frame.height() + 1,
        "SELECT * FROM dataset",
        &|| false,
    )
    .expect_err("un snapshot con conteo obsoleto debe fallar cerrado");
    assert!(stale.starts_with(LOCAL_QUERY_SNAPSHOT_ERROR_PREFIX));

    let short = execute_local_query_from_parquet_with_cancel(
        &path,
        frame.height() - 1,
        "SELECT * FROM dataset",
        &|| false,
    )
    .expect_err("un snapshot con filas sobrantes debe fallar cerrado");
    assert!(short.starts_with(LOCAL_QUERY_SNAPSHOT_ERROR_PREFIX));
}

#[test]
fn duckdb_query_uses_the_same_safe_contract_and_join_page() {
    let current = df![
        "id" => &[1_i64, 2, 3],
        "city" => &["Santo Domingo", "Santiago", "La Vega"]
    ]
    .unwrap();
    let compared = df!["id" => &[2_i64, 3], "segment" => &["B", "C"]].unwrap();
    let spec = prepare_duckdb_query(
        "SELECT id, segment FROM dataset LEFT JOIN compared ON dataset.id = compared.id LIMIT 2",
        &current,
        Some(&compared),
    )
    .expect("la consulta DuckDB debe validar el JOIN local");

    let result =
        crate::duckdb_query::execute_duckdb_query(&current, Some(&compared), &spec, || false)
            .expect("DuckDB debe ejecutar el JOIN local");

    assert_eq!(result.row_count, 3);
    assert_eq!(result.offset, 0);
    assert_eq!(result.rows[0], vec![Some("1".to_owned()), None]);
    assert_eq!(
        result.rows[1],
        vec![Some("2".to_owned()), Some("B".to_owned())]
    );
    assert!(result.truncated);
}

#[test]
fn duckdb_join_can_read_the_original_file_when_history_is_degraded() {
    let current_path = temporary_csv("id,name\n1,A\n2,B\n3,C\n");
    let current = df![
        "id" => &["1", "2", "3"],
        "name" => &["A", "B", "C"]
    ]
    .expect("el dataset activo debe construirse");
    let compared = df!["id" => &["2", "3"], "amount" => &[200_i64, 300]]
        .expect("el dataset comparado debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let mut dataset = loaded_dataset(current_path.path_buf(), current.clone());
    dataset.history = HistoryManager::with_limits(&current, HISTORY_MAX_ENTRIES, 0)
        .expect("el historial degradado debe inicializarse");
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el archivo delimitado original debe ser una fuente DuckDB válida");
    let spec = prepare_duckdb_query(
        "SELECT id, amount FROM dataset LEFT JOIN compared ON dataset.id = compared.id LIMIT 2",
        &current,
        Some(&compared),
    )
    .expect("la consulta DuckDB debe validar el JOIN");

    let result = crate::duckdb_query::execute_duckdb_query_from_file_sources(
        &source_path,
        source_format,
        Some(&compared_path),
        &spec,
        || false,
    )
    .expect("DuckDB debe leer el archivo original y el snapshot comparado");

    assert_eq!(result.row_count, 3);
    assert_eq!(result.rows[0], vec![Some("1".to_owned()), None]);
    assert_eq!(
        result.rows[1],
        vec![Some("2".to_owned()), Some("200".to_owned())]
    );
    assert!(current_path.is_file());
    drop(compared_directory);
}

#[test]
fn degraded_file_query_matches_the_materialized_query() {
    let current_path = temporary_csv("id,name\n1,A\n2,B\n3,C\n");
    let (current, _) = load_csv(&current_path).expect("el CSV debe cargar");
    let mut dataset = loaded_dataset(current_path.path_buf(), current.clone());
    dataset.history = HistoryManager::with_limits(&current, HISTORY_MAX_ENTRIES, 0)
        .expect("el historial degradado debe inicializarse");
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el archivo original debe poder consultarse desde DuckDB");
    let query = "SELECT id, name FROM dataset LIMIT 2 OFFSET 1";
    let spec = prepare_duckdb_query(query, &current, None)
        .expect("la consulta compatible debe preparar su contrato DuckDB");
    let disk_result = crate::duckdb_query::execute_duckdb_query_from_file(
        &source_path,
        source_format,
        None,
        &spec,
        || false,
    )
    .expect("DuckDB debe consultar la fuente degradada");
    let materialized_result = execute_local_query(&current, query)
        .expect("la misma consulta debe ejecutarse sobre el frame");

    assert_eq!(disk_result.row_count, materialized_result.row_count);
    assert_eq!(disk_result.offset, materialized_result.offset);
    assert_eq!(disk_result.rows, materialized_result.rows);
    assert_eq!(
        disk_result
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        materialized_result
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(disk_result.truncated, materialized_result.truncated);
    assert!(!dataset.history.snapshots_enabled);
}

#[test]
fn duckdb_join_preparation_does_not_apply_the_polars_input_row_limit() {
    let current = DataFrame::new(
        LOCAL_QUERY_JOIN_MAX_INPUT_ROWS + 1,
        vec![Column::full_null(
            "id".into(),
            LOCAL_QUERY_JOIN_MAX_INPUT_ROWS + 1,
            &DataType::Int64,
        )],
    )
    .expect("el esquema grande debe ser válido");
    let compared = df!["id" => &[1_i64]].unwrap();
    let query = "SELECT id FROM dataset JOIN compared ON dataset.id = compared.id LIMIT 1";

    assert!(parse_local_join_query_spec(query, &current, Some(&compared)).is_err());
    let spec = prepare_duckdb_query(query, &current, Some(&compared))
        .expect("DuckDB debe preparar el JOIN sin limitar la entrada por filas");
    assert_eq!(spec.limit, 1);
    assert!(spec.dataset_view_query.is_some());
}

#[test]
fn source_backed_full_join_uses_the_real_active_row_count_for_ordering() {
    let current = df!["id" => &[1_i64, 2]].unwrap();
    let compared = df!["id" => &[2_i64, 3], "segment" => &["B", "C"]].unwrap();
    let (current_directory, current_path) =
        persist_comparison_snapshot(&current).expect("el snapshot activo debe escribirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let current_schema = current.slice(0, 0);
    let compared_schema = compared.slice(0, 0);
    let spec = prepare_duckdb_query_with_row_count(
        "SELECT id, segment FROM dataset FULL JOIN compared ON dataset.id = compared.id LIMIT 10",
        &current_schema,
        Some(&compared_schema),
        current.height(),
    )
    .expect("la consulta DuckDB debe validar los esquemas source-backed");

    let result = crate::duckdb_query::execute_duckdb_query_from_parquet_sources(
        &current_path,
        Some(&compared_path),
        &spec,
        || false,
    )
    .expect("DuckDB debe ejecutar el FULL JOIN desde snapshots source-backed");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), None],
            vec![Some("2".to_owned()), Some("B".to_owned())],
            vec![Some("3".to_owned()), Some("C".to_owned())],
        ]
    );
    assert!(spec
        .dataset_view_query
        .as_deref()
        .is_some_and(|query| query.contains("2 + r.")));
    drop(current_directory);
    drop(compared_directory);
}

#[test]
fn duckdb_join_reads_compared_snapshot_without_materializing_it() {
    let current = df!["id" => &[1_i64, 2, 3]].unwrap();
    let compared = df!["id" => &[2_i64, 3], "segment" => &["B", "C"]].unwrap();
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let spec = prepare_duckdb_query_with_row_count(
        "SELECT id, segment FROM dataset LEFT JOIN compared ON dataset.id = compared.id LIMIT 10",
        &current.slice(0, 0),
        Some(&compared.slice(0, 0)),
        current.height(),
    )
    .expect("la consulta DuckDB debe validar el esquema del JOIN");

    let result = crate::duckdb_query::execute_duckdb_query_from_frame_and_parquet(
        &current,
        &compared_path,
        &spec,
        || false,
    )
    .expect("DuckDB debe combinar el frame activo con el snapshot comparado");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), None],
            vec![Some("2".to_owned()), Some("B".to_owned())],
            vec![Some("3".to_owned()), Some("C".to_owned())],
        ]
    );
    drop(compared_directory);
}

#[test]
fn source_backed_file_queries_support_all_join_types_without_a_snapshot() {
    let source = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let (compared_directory, compared_path) = persist_comparison_snapshot(
        &df![
            "id" => &["2", "3"],
            "segment" => &["B", "C"]
        ]
        .expect("la comparación debe construirse"),
    )
    .expect("el snapshot comparado debe escribirse");
    let (current_frame, _, row_count) =
        source_backed_load(&source, "csv", || false).expect("la fuente debe abrirse");
    assert_eq!(current_frame.height(), 0);

    for (join_keyword, expected_row_count, expected_rows) in [
        (
            "INNER JOIN",
            1,
            vec![vec![Some("2".to_owned()), Some("B".to_owned())]],
        ),
        (
            "LEFT JOIN",
            2,
            vec![
                vec![Some("1".to_owned()), None],
                vec![Some("2".to_owned()), Some("B".to_owned())],
            ],
        ),
        (
            "FULL JOIN",
            3,
            vec![
                vec![Some("1".to_owned()), None],
                vec![Some("2".to_owned()), Some("B".to_owned())],
                vec![Some("3".to_owned()), Some("C".to_owned())],
            ],
        ),
    ] {
        let query = format!(
            "SELECT id, segment FROM dataset {join_keyword} compared ON dataset.id = compared.id LIMIT 10"
        );
        let compared_schema = read_parquet_schema_frame(&compared_path)
            .expect("el esquema comparado debe poder leerse");
        let spec = prepare_duckdb_query_with_row_count(
            &query,
            &current_frame,
            Some(&compared_schema),
            row_count,
        )
        .expect("la consulta debe validarse");
        let (source_path, source_format) = current_duckdb_file_source(&LoadedDataset {
            source_path: Some(source.path_buf()),
            file_name: "source.csv".to_owned(),
            file_size_bytes: fs::metadata(&source).unwrap().len(),
            row_count,
            frame: current_frame.clone(),
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().unwrap(),
        })
        .expect("la fuente debe conservarse disponible");
        let result = crate::duckdb_query::execute_duckdb_query_from_file_sources(
            &source_path,
            source_format,
            Some(&compared_path),
            &spec,
            || false,
        )
        .expect("DuckDB debe ejecutar el JOIN desde la fuente original");
        assert_eq!(result.row_count, expected_row_count);
        assert_eq!(result.rows, expected_rows);
    }

    assert_eq!(current_frame.height(), 0);
    assert!(source.is_file());
    assert!(!source.with_file_name("source.parquet").exists());
    drop(compared_directory);
}

#[test]
fn source_backed_join_materializes_only_the_result_for_all_join_types() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,segment\n2,B\n3,C\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_format = crate::duckdb_query::DuckDbFileFormat::Delimited {
        delimiter: detect_delimiter(&current_path, "csv").expect("el delimitador debe detectarse"),
    };
    let output_directory = tempfile::tempdir().expect("se debe crear la salida temporal");

    for (join_type, expected_rows) in [
        (
            DatasetJoinType::Inner,
            vec![vec![
                Some("2".to_owned()),
                Some("Santiago".to_owned()),
                Some("B".to_owned()),
            ]],
        ),
        (
            DatasetJoinType::Left,
            vec![
                vec![Some("1".to_owned()), Some("Santo Domingo".to_owned()), None],
                vec![
                    Some("2".to_owned()),
                    Some("Santiago".to_owned()),
                    Some("B".to_owned()),
                ],
            ],
        ),
        (
            DatasetJoinType::Full,
            vec![
                vec![Some("1".to_owned()), Some("Santo Domingo".to_owned()), None],
                vec![
                    Some("2".to_owned()),
                    Some("Santiago".to_owned()),
                    Some("B".to_owned()),
                ],
                vec![Some("3".to_owned()), None, Some("C".to_owned())],
            ],
        ),
    ] {
        let (
            joined_schema,
            dataset_view_query,
            output_query,
            current_order_column,
            compared_order_column,
        ) = source_backed_join_plan(
            &current_schema,
            &compared_schema,
            &["id".to_owned()],
            join_type,
            current_row_count,
        )
        .expect("el plan source-backed debe validar el esquema");
        let output_path = output_directory
            .path()
            .join(format!("{}-join.parquet", join_type.label()));
        let row_count = crate::duckdb_query::materialize_file_sources_query_to_parquet(
            crate::duckdb_query::DuckDbFileSourcesQuery {
                current_path: &current_path,
                current_format,
                compared_path: &compared_path,
                compared_format,
                dataset_view_query: &dataset_view_query,
                query: &output_query,
                destination: &output_path,
                current_order_column: &current_order_column,
                compared_order_column: &compared_order_column,
                max_rows: Some(LOCAL_QUERY_JOIN_MAX_RESULT_ROWS),
            },
        )
        .expect("DuckDB debe publicar solo el resultado JOIN");
        let result = read_parquet_frame(&output_path).expect("el resultado Parquet debe leerse");
        let page = dataset_page(&result, 0, PREVIEW_ROW_LIMIT)
            .expect("la página del resultado debe poder leerse");
        assert_eq!(row_count, expected_rows.len());
        assert_eq!(result.height(), expected_rows.len());
        assert_eq!(page.rows, expected_rows);
        assert_eq!(
            joined_schema
                .get_column_names()
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>(),
            ["id", "city", "segment"]
        );
        assert_eq!(current_schema.height(), 0);
    }

    assert_eq!(
        fs::read_to_string(&current_path).expect("la fuente activa debe permanecer intacta"),
        "id,city\n1,Santo Domingo\n2,Santiago\n"
    );
    assert_eq!(
        fs::read_to_string(&compared_path).expect("la fuente comparada debe permanecer intacta"),
        "id,segment\n2,B\n3,C\n"
    );
}

#[test]
fn source_backed_join_rejects_an_oversized_result_before_writing_it() {
    let current_path = temporary_csv("id,city\n1,A\n1,B\n");
    let compared_path = temporary_csv("id,segment\n1,X\n1,Y\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_format = crate::duckdb_query::DuckDbFileFormat::Delimited {
        delimiter: detect_delimiter(&current_path, "csv").expect("el delimitador debe detectarse"),
    };
    let (_, dataset_view_query, output_query, current_order_column, compared_order_column) =
        source_backed_join_plan(
            &current_schema,
            &compared_schema,
            &["id".to_owned()],
            DatasetJoinType::Inner,
            current_row_count,
        )
        .expect("el plan source-backed debe validar el esquema");
    let output_directory = tempfile::tempdir().expect("se debe crear la salida temporal");
    let output_path = output_directory.path().join("oversized.parquet");
    let error = crate::duckdb_query::materialize_file_sources_query_to_parquet(
        crate::duckdb_query::DuckDbFileSourcesQuery {
            current_path: &current_path,
            current_format,
            compared_path: &compared_path,
            compared_format,
            dataset_view_query: &dataset_view_query,
            query: &output_query,
            destination: &output_path,
            current_order_column: &current_order_column,
            compared_order_column: &compared_order_column,
            max_rows: Some(3),
        },
    )
    .expect_err("el resultado acotado debe rechazarse antes de escribir");

    assert!(error.contains("supera el límite local de 3"));
    assert!(!output_path.exists());
}

#[test]
fn source_backed_join_publishes_a_reversible_parquet_cursor() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,segment\n2,B\n3,C\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente activa debe conservar sus metadatos")
        .len();
    let mut dataset = LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_row_count,
        frame: current_schema.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let context = source_backed_join_context(&dataset)
        .expect("el contexto source-backed debe conservarse sin materializar filas");
    let (
        _joined_schema,
        dataset_view_query,
        output_query,
        current_order_column,
        compared_order_column,
    ) = source_backed_join_plan(
        &current_schema,
        &compared_schema,
        &["id".to_owned()],
        DatasetJoinType::Full,
        current_row_count,
    )
    .expect("el plan del JOIN debe validarse");
    let temporary = tempfile::NamedTempFile::with_suffix_in(".parquet", &context.history_directory)
        .expect("la salida temporal debe prepararse");
    let output_path = temporary.path().to_owned();
    drop(temporary);
    let output_row_count = crate::duckdb_query::materialize_file_sources_query_to_parquet(
        crate::duckdb_query::DuckDbFileSourcesQuery {
            current_path: &context.source_path,
            current_format: context.source_format,
            compared_path: &compared_path,
            compared_format,
            dataset_view_query: &dataset_view_query,
            query: &output_query,
            destination: &output_path,
            current_order_column: &current_order_column,
            compared_order_column: &compared_order_column,
            max_rows: Some(LOCAL_QUERY_JOIN_MAX_RESULT_ROWS),
        },
    )
    .expect("el JOIN debe escribir el resultado Parquet");
    // QA-02: the production publisher, with the stamp captured before.
    let stamp = DatasetMutationStamp::capture(&dataset);
    let preview = publish_review_source_backed_result_output(
        &mut dataset,
        &mut None,
        &context,
        &stamp,
        SourceBackedResultOutput {
            compared_path: &compared_path,
            compared_size_bytes: fs::metadata(&compared_path)
                .expect("la fuente comparada debe conservar sus metadatos")
                .len(),
            output_path: &output_path,
            output_row_count,
            file_name: "Join full · current.csv + compared.csv",
            label: "Unir datasets (full)",
        },
        None,
        false,
        &ReviewMutationCancellation::disabled(),
    )
    .expect("el cursor source-backed debe publicarse")
    .expect("el historial debe permitir publicar el cursor");

    assert_eq!(preview.row_count, 3);
    assert_eq!(dataset.row_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    assert!(dataset.source_backed);
    assert!(dataset.history.snapshots_enabled);
    assert_eq!(dataset.history.entries.len(), 2);
    assert!(dataset.history.state().can_undo);
    let restored = dataset
        .history
        .restore(0)
        .expect("el dataset original debe poder restaurarse");
    assert_eq!(restored.height(), 2);
    assert!(!output_path.exists());
}

#[test]
fn review_source_backed_join_publishes_atomically_and_can_undo() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,segment\n2,B\n3,C\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("la fuente comparada debe ser compatible");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente activa debe conservar sus metadatos")
        .len();
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el dataset debe estar disponible") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_row_count,
        frame: current_schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    });
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("la fuente comparada debe conservar sus metadatos")
        .len();
    let cancellation = ReviewMutationCancellation::disabled();

    let preview = join_source_backed_dataset(
        &state,
        SourceBackedJoinRequest {
            context: {
                let current = state
                    .current
                    .lock()
                    .expect("el dataset debe estar disponible");
                source_backed_join_context(current.as_ref().expect("el dataset debe existir"))
                    .expect("el contexto source-backed debe conservarse")
            },
            compared_path: compared_path.path_buf(),
            compared_format,
            compared_schema,
            compared_file_name: "compared.csv".to_owned(),
            compared_size_bytes,
            key_columns: vec!["id".to_owned()],
            join_type: DatasetJoinType::Full,
        },
        &expected_stamp,
        None,
        true,
        &cancellation,
    )
    .expect("el JOIN source-backed debe publicarse")
    .expect("la ruta source-backed debe producir una vista previa");

    assert_eq!(preview.row_count, 3);
    let mut current = state
        .current
        .lock()
        .expect("el dataset debe estar disponible");
    let dataset = current
        .as_mut()
        .expect("el dataset activo debe conservarse");
    assert!(dataset.source_backed);
    assert!(dataset.history.state().can_undo);
    assert_eq!(dataset.history.state().entry_count, 2);
    assert_eq!(dataset.row_count, 3);
    let undo = undo_dataset(dataset).expect("el JOIN debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 2);
    assert!(dataset.source_backed);
    assert_eq!(dataset.row_count, 2);
    drop(current);
    assert!(state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible")
        .is_none());
}

#[test]
fn cancelled_review_source_backed_publication_keeps_history_and_cleans_output() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared = df!["id" => &["2", "3"], "city" => &["Santiago", "La Vega"]]
        .expect("la comparación debe construirse");
    let (comparison_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let (schema, _, row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente debe conservar sus metadatos")
        .len();
    let mut dataset = LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let context =
        source_backed_join_context(&dataset).expect("el contexto source-backed debe conservarse");
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("el snapshot debe conservar sus metadatos")
        .len();
    let comparison_path = compared_path.clone();
    let mut comparison = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: compared_size_bytes,
        row_count: compared.height(),
        _directory: comparison_directory,
        snapshot_path: comparison_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let expected_stamp = DatasetMutationStamp::capture(&dataset);
    let history_before = dataset.history.state();
    let history_files_before_staging = directory_entries(&context.history_directory);
    let temporary = tempfile::NamedTempFile::with_suffix_in(".parquet", &context.history_directory)
        .expect("la salida temporal debe crearse");
    let output_path = temporary.path().to_owned();
    drop(temporary);
    let mut output_frame = compared.clone();
    let mut output_file = File::create(&output_path).expect("el Parquet staged debe crearse");
    ParquetWriter::new(&mut output_file)
        .finish(&mut output_frame)
        .expect("el Parquet staged debe ser válido");
    drop(output_file);
    let cancellation = ReviewMutationCancellation::cancel_at_commit_for_test();

    let error = publish_review_source_backed_result_output(
        &mut dataset,
        &mut comparison,
        &context,
        &expected_stamp,
        SourceBackedResultOutput {
            compared_path: &compared_path,
            compared_size_bytes,
            output_path: &output_path,
            output_row_count: compared.height(),
            file_name: "Join full · current.csv + compared.parquet",
            label: "Unir datasets (full)",
        },
        Some(&comparison_path),
        false,
        &cancellation,
    )
    .expect_err("una publicación cancelada debe abortar");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(cancellation.is_cancelled());
    assert!(expected_stamp.matches(&dataset));
    assert_eq!(dataset.history.state(), history_before);
    assert_eq!(
        comparison
            .as_ref()
            .expect("la comparación debe conservarse")
            .snapshot_path,
        comparison_path
    );
    assert!(compared_path.exists());
    assert!(!output_path.exists());
    assert_eq!(
        directory_entries(&context.history_directory),
        history_files_before_staging
    );
    assert!(current_path.exists());
}

#[test]
fn cancelled_source_backed_conflict_resolution_keeps_history_and_comparison() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared = df!["id" => &["1", "2"], "city" => &["La Vega", "Santiago"]]
        .expect("la comparación debe construirse");
    let (comparison_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let (schema, _, row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente debe conservar sus metadatos")
        .len();
    let history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el dataset debe estar disponible") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    });
    let context = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        current_join_context(current.as_ref().expect("el dataset debe existir"))
            .expect("el contexto source-backed debe estar disponible")
    };
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("el snapshot debe conservar sus metadatos")
        .len();
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: compared_size_bytes,
        row_count: compared.height(),
        _directory: comparison_directory,
        snapshot_path: compared_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let (history_before, history_entries_before) = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        let dataset = current.as_ref().expect("el dataset debe existir");
        (
            dataset.history.state(),
            dataset
                .history
                .entries
                .iter()
                .map(|entry| entry.path.clone())
                .collect::<Vec<_>>(),
        )
    };
    let history_directory = context.history_directory.clone();
    let history_files_before = directory_entries(&history_directory);
    let cancellation = ReviewMutationCancellation::cancel_at_commit_for_test();

    let error = resolve_source_backed_conflicts(
        &state,
        SourceBackedConflictResolutionRequest {
            context,
            compared_path: compared_path.clone(),
            compared_size_bytes,
            compared_row_count: compared.height(),
            compared_schema: read_parquet_schema_frame(&compared_path)
                .expect("el esquema comparado debe poder leerse"),
            compared_file_name: "compared.parquet".to_owned(),
            key_columns: vec!["id".to_owned()],
            decisions: vec![ConflictResolution::Exclude { conflict_index: 0 }],
        },
        &expected_stamp,
        &compared_path,
        &cancellation,
    )
    .expect_err("una cancelación al publicar debe abortar la resolución source-backed");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(cancellation.is_cancelled());
    let current = state
        .current
        .lock()
        .expect("el dataset debe seguir disponible");
    let dataset = current.as_ref().expect("el dataset debe conservarse");
    assert!(expected_stamp.matches(dataset));
    assert_eq!(dataset.history.state(), history_before);
    assert_eq!(
        dataset
            .history
            .entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect::<Vec<_>>(),
        history_entries_before
    );
    assert_eq!(directory_entries(&history_directory), history_files_before);
    drop(current);
    assert!(state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible")
        .is_some());
    assert!(compared_path.exists());
    assert!(current_path.exists());
}

#[test]
fn cancelled_review_eager_conflict_resolution_keeps_dataset_history_and_comparison() {
    let current_frame = df!["id" => &[1_i64, 2], "city" => &["Santo Domingo", "Santiago"]]
        .expect("el dataset activo debe construirse");
    let compared_frame = df!["id" => &[1_i64, 2], "city" => &["La Vega", "Santiago"]]
        .expect("la comparación debe construirse");
    let (comparison_directory, comparison_path) =
        persist_comparison_snapshot(&compared_frame).expect("el snapshot debe escribirse");
    let history = HistoryManager::new(&current_frame).expect("el historial debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el dataset debe estar disponible") = Some(LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: 128,
        row_count: current_frame.height(),
        frame: current_frame.clone(),
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    });
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: fs::metadata(&comparison_path)
            .expect("el snapshot debe conservar sus metadatos")
            .len(),
        row_count: compared_frame.height(),
        _directory: comparison_directory,
        snapshot_path: comparison_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let (history_before, cursor_before, entries_before) = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        let dataset = current.as_ref().expect("el dataset debe existir");
        (
            dataset.history.state(),
            dataset.history.cursor,
            dataset
                .history
                .entries
                .iter()
                .map(|entry| entry.path.clone())
                .collect::<Vec<_>>(),
        )
    };
    let history_files_before = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        let dataset = current.as_ref().expect("el dataset debe existir");
        directory_entries(dataset.history.directory.path())
    };
    let candidate = resolved_conflict_frame_with_cancel(
        &current_frame,
        &compared_frame,
        &["id".to_owned()],
        &[ConflictResolution::UseSource {
            conflict_index: 0,
            column: None,
            source: ConflictSource::Compared,
        }],
        &|| false,
    )
    .expect("la candidata de resolución debe construirse antes de publicarse");
    let cancellation = ReviewMutationCancellation::cancel_at_commit_for_test();

    let error = publish_review_eager_candidate(
        &state,
        &expected_stamp,
        Some(&comparison_path),
        false,
        candidate,
        "Resuelto · current.csv + compared.parquet",
        256,
        "Resolver conflictos por clave",
        &cancellation,
    )
    .expect_err("una resolución eager cancelada antes de publicar debe abortar");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(cancellation.is_cancelled());
    let current = state
        .current
        .lock()
        .expect("el dataset debe estar disponible");
    let dataset = current.as_ref().expect("el dataset debe conservarse");
    assert!(expected_stamp.matches(dataset));
    assert_eq!(dataset.history.state(), history_before);
    assert_eq!(dataset.history.cursor, cursor_before);
    assert_eq!(
        dataset
            .history
            .entries
            .iter()
            .map(|entry| entry.path.clone())
            .collect::<Vec<_>>(),
        entries_before
    );
    drop(current);
    assert!(state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible")
        .is_some());
    assert!(comparison_path.exists());
    let current = state
        .current
        .lock()
        .expect("el dataset debe estar disponible");
    let dataset = current.as_ref().expect("el dataset debe conservarse");
    assert_eq!(
        directory_entries(dataset.history.directory.path()),
        history_files_before
    );
}

#[test]
fn review_mutation_has_an_exclusive_generation_independent_of_prepare() {
    let state = DatasetState::default();
    let review_generation = state
        .begin_review_mutation()
        .expect("la primera mutación de Review debe adquirir el guard");
    assert!(state.begin_review_mutation().is_err());

    let _prepare_generation = state.begin_prepare();
    state
        .cancel("prepare")
        .expect("Preparar debe tener su propio canal de cancelación");
    assert!(!state.review_mutation_was_cancelled(review_generation));

    state
        .cancel("reviewMutation")
        .expect("Review debe tener su canal de cancelación independiente");
    assert!(state.review_mutation_was_cancelled(review_generation));
    state
        .review_mutation_in_flight
        .store(false, Ordering::Release);
    assert!(state.begin_review_mutation().is_ok());
}

#[test]
fn review_eager_publication_is_reversible_and_clears_comparison_on_commit() {
    let current_frame = df!["id" => &[1_i64, 2], "city" => &["Santo Domingo", "Santiago"]]
        .expect("el dataset activo debe construirse");
    let compared_frame = df!["id" => &[2_i64, 3], "city" => &["Santiago", "La Vega"]]
        .expect("la comparación debe construirse");
    let (comparison_directory, comparison_path) =
        persist_comparison_snapshot(&compared_frame).expect("el snapshot debe escribirse");
    let history = HistoryManager::new(&current_frame).expect("el historial debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el dataset debe estar disponible") = Some(LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: 128,
        row_count: current_frame.height(),
        frame: current_frame.clone(),
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    });
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: fs::metadata(&comparison_path)
            .expect("el snapshot debe conservar sus metadatos")
            .len(),
        row_count: compared_frame.height(),
        _directory: comparison_directory,
        snapshot_path: comparison_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el dataset debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let mut candidate = current_frame.clone();
    candidate
        .vstack_mut(
            &df!["id" => &[3_i64], "city" => &["La Vega"]].expect("la fila nueva debe construirse"),
        )
        .expect("la candidata debe apilarse");
    let cancellation = ReviewMutationCancellation::disabled();
    let preview = publish_review_eager_candidate(
        &state,
        &expected_stamp,
        Some(&comparison_path),
        false,
        candidate.clone(),
        "Consolidado · current.csv + compared.parquet",
        256,
        "Consolidar datasets",
        &cancellation,
    )
    .expect("la candidata eager debe publicarse");

    assert_eq!(preview.row_count, 3);
    let mut current = state
        .current
        .lock()
        .expect("el dataset debe estar disponible");
    let dataset = current
        .as_mut()
        .expect("el dataset activo debe conservarse");
    assert!(dataset.frame.equals_missing(&candidate));
    assert_eq!(dataset.history.state().entry_count, 2);
    assert!(dataset.history.state().can_undo);
    let undo = undo_dataset(dataset).expect("la consolidación debe poder deshacerse");
    assert_eq!(undo.dataset.row_count, 2);
    assert!(dataset.frame.equals_missing(&current_frame));
    drop(current);
    assert!(state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible")
        .is_none());
    assert!(!comparison_path.exists());
}

#[test]
fn snapshot_backed_join_uses_the_current_history_cursor_without_materializing_active_rows() {
    let compared_path = temporary_csv("id,segment\n2,B\n3,C\n");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_frame = df![
        "id" => &["1", "2"],
        "city" => &["Santo Domingo", "Santiago"]
    ]
    .expect("el dataset activo debe construirse");
    let current_size_bytes = 128;
    let history =
        HistoryManager::new(&current_frame).expect("el historial durable debe inicializarse");
    let mut dataset = LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_frame.height(),
        frame: current_frame.clone(),
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let context = snapshot_backed_join_context(&dataset)
        .expect("el cursor Parquet actual debe poder usarse como fuente");
    assert!(context.snapshot_only);
    assert!(matches!(
        context.source_format,
        crate::duckdb_query::DuckDbFileFormat::Parquet
    ));
    assert_eq!(context.schema.height(), 0);
    assert_eq!(context.schema.width(), current_frame.width());
    assert_eq!(context.row_count, current_frame.height());
    assert_eq!(dataset.frame.height(), 2);

    let (
        joined_schema,
        dataset_view_query,
        output_query,
        current_order_column,
        compared_order_column,
    ) = source_backed_join_plan(
        &context.schema,
        &compared_schema,
        &["id".to_owned()],
        DatasetJoinType::Full,
        context.row_count,
    )
    .expect("el plan del JOIN debe validarse");
    let temporary = tempfile::NamedTempFile::with_suffix_in(".parquet", &context.history_directory)
        .expect("la salida temporal debe prepararse");
    let output_path = temporary.path().to_owned();
    drop(temporary);
    let output_row_count = crate::duckdb_query::materialize_file_sources_query_to_parquet(
        crate::duckdb_query::DuckDbFileSourcesQuery {
            current_path: &context.source_path,
            current_format: context.source_format,
            compared_path: &compared_path,
            compared_format,
            dataset_view_query: &dataset_view_query,
            query: &output_query,
            destination: &output_path,
            current_order_column: &current_order_column,
            compared_order_column: &compared_order_column,
            max_rows: Some(LOCAL_QUERY_JOIN_MAX_RESULT_ROWS),
        },
    )
    .expect("el JOIN debe escribir el resultado Parquet");
    assert_eq!(
        joined_schema
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        ["id", "city", "segment"]
    );
    // QA-02: the production publisher, with the stamp captured before.
    let stamp = DatasetMutationStamp::capture(&dataset);
    let preview = publish_review_source_backed_result_output(
        &mut dataset,
        &mut None,
        &context,
        &stamp,
        SourceBackedResultOutput {
            compared_path: &compared_path,
            compared_size_bytes: fs::metadata(&compared_path)
                .expect("la fuente comparada debe conservar sus metadatos")
                .len(),
            output_path: &output_path,
            output_row_count,
            file_name: "Join full · current.csv + compared.csv",
            label: "Unir datasets (full)",
        },
        None,
        false,
        &ReviewMutationCancellation::disabled(),
    )
    .expect("el cursor del snapshot debe publicarse")
    .expect("el historial debe permitir publicar el cursor");

    assert_eq!(preview.row_count, 3);
    assert_eq!(dataset.row_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    assert!(dataset.source_backed);
    assert!(dataset.source_path.is_some());
    assert!(dataset.history.snapshots_enabled);
    assert_eq!(dataset.history.entries.len(), 2);
    assert!(dataset.history.state().can_undo);
    let audit = enable_row_audit_source_backed(&mut dataset)
        .expect("la trazabilidad debe poder publicarse sobre el cursor JOIN")
        .expect("la trazabilidad source-backed debe devolver una mutación");
    assert_eq!(audit.dataset.row_count, 3);
    materialize_loaded_dataset(&mut dataset).expect("el cursor JOIN debe materializar sus filas");
    assert_eq!(dataset.frame.height(), 3);
    assert!(dataset
        .frame
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "_cambios"));
    assert_eq!(
        dataset
            .history
            .restore(0)
            .expect("el dataset original debe poder restaurarse")
            .height(),
        2
    );
    assert!(!output_path.exists());
}

#[test]
fn source_backed_consolidation_materializes_only_new_keys() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,city\n2,Santiago\n3,La Vega\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_format = crate::duckdb_query::DuckDbFileFormat::Delimited {
        delimiter: detect_delimiter(&current_path, "csv").expect("el delimitador debe detectarse"),
    };
    let (dataset_view_query, output_query, current_order_column, compared_order_column) =
        source_backed_consolidation_plan(
            &current_schema,
            &compared_schema,
            &["id".to_owned()],
            current_row_count,
        )
        .expect("el plan de consolidación debe validar el esquema");
    validate_source_backed_consolidation(
        &current_path,
        current_format,
        &compared_path,
        compared_format,
        &current_schema,
        &["id".to_owned()],
    )
    .expect("las claves nuevas deben ser compatibles");
    let output_directory = tempfile::tempdir().expect("se debe crear la salida temporal");
    let output_path = output_directory.path().join("consolidated.parquet");
    let row_count = crate::duckdb_query::materialize_file_sources_query_to_parquet(
        crate::duckdb_query::DuckDbFileSourcesQuery {
            current_path: &current_path,
            current_format,
            compared_path: &compared_path,
            compared_format,
            dataset_view_query: &dataset_view_query,
            query: &output_query,
            destination: &output_path,
            current_order_column: &current_order_column,
            compared_order_column: &compared_order_column,
            max_rows: Some(LOCAL_QUERY_JOIN_MAX_RESULT_ROWS),
        },
    )
    .expect("DuckDB debe escribir solo el resultado consolidado");
    let result = read_parquet_frame(&output_path).expect("el resultado Parquet debe leerse");
    assert_eq!(row_count, 3);
    assert_eq!(result.height(), 3);
    assert_eq!(
        dataset_page(&result, 0, PREVIEW_ROW_LIMIT)
            .expect("la página consolidada debe poder leerse")
            .rows,
        vec![
            vec![Some("1".to_owned()), Some("Santo Domingo".to_owned())],
            vec![Some("2".to_owned()), Some("Santiago".to_owned())],
            vec![Some("3".to_owned()), Some("La Vega".to_owned())],
        ]
    );
    assert_eq!(current_schema.height(), 0);
    assert_eq!(
        fs::read_to_string(&current_path).expect("la fuente activa debe permanecer intacta"),
        "id,city\n1,Santo Domingo\n2,Santiago\n"
    );
    assert_eq!(
        fs::read_to_string(&compared_path).expect("la fuente comparada debe permanecer intacta"),
        "id,city\n2,Santiago\n3,La Vega\n"
    );
}

#[test]
fn source_backed_consolidation_rejects_duplicate_and_conflicting_keys() {
    let duplicate_current_path = temporary_csv("id,city\n1,A\n1,A\n");
    let duplicate_compared_path = temporary_csv("id,city\n2,B\n");
    let (duplicate_current_schema, _, _) =
        source_backed_load(&duplicate_current_path, "csv", || false)
            .expect("la fuente duplicada debe abrirse source-backed");
    let (_, _duplicate_compared_schema) =
        source_backed_join_source(&duplicate_compared_path, "csv")
            .expect("el esquema comparado debe leerse")
            .expect("el CSV comparado debe ser source-backed");
    let current_format = crate::duckdb_query::DuckDbFileFormat::Delimited {
        delimiter: detect_delimiter(&duplicate_current_path, "csv")
            .expect("el delimitador debe detectarse"),
    };
    let compared_format = crate::duckdb_query::DuckDbFileFormat::Delimited {
        delimiter: detect_delimiter(&duplicate_compared_path, "csv")
            .expect("el delimitador debe detectarse"),
    };
    let error = validate_source_backed_consolidation(
        &duplicate_current_path,
        current_format,
        &duplicate_compared_path,
        compared_format,
        &duplicate_current_schema,
        &["id".to_owned()],
    )
    .expect_err("las claves duplicadas deben rechazarse");
    assert!(error.contains("conflictos o duplicados"));

    let conflict_current_path = temporary_csv("id,city\n1,A\n");
    let conflict_compared_path = temporary_csv("id,city\n1,B\n");
    let (conflict_current_schema, _, _) =
        source_backed_load(&conflict_current_path, "csv", || false)
            .expect("la fuente en conflicto debe abrirse source-backed");
    let (_, _conflict_compared_schema) = source_backed_join_source(&conflict_compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let conflict_error = validate_source_backed_consolidation(
        &conflict_current_path,
        current_format,
        &conflict_compared_path,
        compared_format,
        &conflict_current_schema,
        &["id".to_owned()],
    )
    .expect_err("las claves con payload distinto deben rechazarse");
    assert!(conflict_error.contains("conflictos o duplicados"));
}

#[test]
fn source_backed_consolidation_publishes_a_reversible_parquet_cursor() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,city\n2,Santiago\n3,La Vega\n");
    let (current_schema, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let (compared_format, compared_schema) = source_backed_join_source(&compared_path, "csv")
        .expect("el esquema comparado debe leerse")
        .expect("el CSV comparado debe ser source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente activa debe conservar sus metadatos")
        .len();
    let mut dataset = LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_row_count,
        frame: current_schema.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let context = source_backed_join_context(&dataset)
        .expect("el contexto source-backed debe conservarse sin materializar filas");
    let (dataset_view_query, output_query, current_order_column, compared_order_column) =
        source_backed_consolidation_plan(
            &current_schema,
            &compared_schema,
            &["id".to_owned()],
            current_row_count,
        )
        .expect("el plan de consolidación debe validarse");
    validate_source_backed_consolidation(
        &context.source_path,
        context.source_format,
        &compared_path,
        compared_format,
        &current_schema,
        &["id".to_owned()],
    )
    .expect("la consolidación debe validar las claves");
    let temporary = tempfile::NamedTempFile::with_suffix_in(".parquet", &context.history_directory)
        .expect("la salida temporal debe prepararse");
    let output_path = temporary.path().to_owned();
    drop(temporary);
    let output_row_count = crate::duckdb_query::materialize_file_sources_query_to_parquet(
        crate::duckdb_query::DuckDbFileSourcesQuery {
            current_path: &context.source_path,
            current_format: context.source_format,
            compared_path: &compared_path,
            compared_format,
            dataset_view_query: &dataset_view_query,
            query: &output_query,
            destination: &output_path,
            current_order_column: &current_order_column,
            compared_order_column: &compared_order_column,
            max_rows: Some(LOCAL_QUERY_JOIN_MAX_RESULT_ROWS),
        },
    )
    .expect("la consolidación debe escribir el resultado Parquet");
    // QA-02: the production publisher, with the stamp captured before.
    let stamp = DatasetMutationStamp::capture(&dataset);
    let preview = publish_review_source_backed_result_output(
        &mut dataset,
        &mut None,
        &context,
        &stamp,
        SourceBackedResultOutput {
            compared_path: &compared_path,
            compared_size_bytes: fs::metadata(&compared_path)
                .expect("la comparación debe conservar sus metadatos")
                .len(),
            output_path: &output_path,
            output_row_count,
            file_name: "Consolidado · current.csv + compared.csv",
            label: "Consolidar datasets",
        },
        None,
        false,
        &ReviewMutationCancellation::disabled(),
    )
    .expect("el cursor de consolidación debe publicarse")
    .expect("el historial debe permitir publicar el cursor");

    assert_eq!(preview.row_count, 3);
    assert_eq!(
        dataset.file_name,
        "Consolidado · current.csv + compared.csv"
    );
    assert_eq!(dataset.row_count, 3);
    assert_eq!(dataset.frame.height(), 0);
    assert!(dataset.source_backed);
    assert!(dataset.history.snapshots_enabled);
    assert_eq!(dataset.history.entries.len(), 2);
    assert!(dataset.history.state().can_undo);
    let restored = dataset
        .history
        .restore(0)
        .expect("el dataset original debe poder restaurarse");
    assert_eq!(restored.height(), 2);
    assert!(!output_path.exists());
}

#[test]
fn disk_backed_conflict_page_keeps_source_active_frame_deferred() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared = df![
        "id" => &["1", "2"],
        "city" => &["La Romana", "Santiago"]
    ]
    .expect("la comparación debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let (current_frame, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente activa debe conservar sus metadatos")
        .len();
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el estado activo debe estar disponible") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_row_count,
        frame: current_frame,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    });

    let page = disk_backed_conflict_page(
        &state,
        &compared_path,
        compared.height(),
        &["id".to_owned()],
        0,
        MAX_CONFLICT_PREVIEW,
    )
    .expect("la página source-backed debe poder leerse")
    .expect("el dataset source-backed debe usar la ruta diferida");

    assert_eq!(page.offset, 0);
    assert!(!page.has_next);
    assert_eq!(page.conflicts.len(), 1);
    assert_eq!(page.conflicts[0].key, vec![Some("1".to_owned())]);
    assert_eq!(page.conflicts[0].cells.len(), 1);
    assert_eq!(page.conflicts[0].cells[0].column, "city");
    assert_eq!(
        page.conflicts[0].cells[0].current,
        Some("Santo Domingo".to_owned())
    );
    assert_eq!(
        page.conflicts[0].cells[0].compared,
        Some("La Romana".to_owned())
    );
    let active = state
        .current
        .lock()
        .expect("el estado activo debe seguir disponible");
    let dataset = active.as_ref().expect("el dataset activo debe conservarse");
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert!(current_path.is_file());
    drop(active);
    drop(compared_directory);
}

#[test]
fn disk_backed_conflict_page_uses_the_current_history_snapshot() {
    let compared = df![
        "id" => &["1", "2"],
        "city" => &["La Romana", "Santiago"]
    ]
    .expect("la comparación debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let current_frame = df![
        "id" => &["1", "2"],
        "city" => &["Santo Domingo", "Santiago"]
    ]
    .expect("el dataset activo debe construirse");
    let history =
        HistoryManager::new(&current_frame).expect("el historial durable debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el estado activo debe estar disponible") = Some(LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: 128,
        row_count: current_frame.height(),
        frame: current_frame,
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    });

    let context = {
        let active = state
            .current
            .lock()
            .expect("el estado activo debe seguir disponible");
        snapshot_backed_join_context(active.as_ref().expect("el dataset debe existir"))
            .expect("el snapshot activo debe poder usarse como fuente")
    };
    assert!(context.snapshot_only);

    let page = disk_backed_conflict_page(
        &state,
        &compared_path,
        compared.height(),
        &["id".to_owned()],
        0,
        MAX_CONFLICT_PREVIEW,
    )
    .expect("la página snapshot-backed debe poder leerse")
    .expect("el dataset con historial debe usar la ruta diferida");

    assert_eq!(page.offset, 0);
    assert!(!page.has_next);
    assert_eq!(page.conflicts.len(), 1);
    assert_eq!(page.conflicts[0].key, vec![Some("1".to_owned())]);
    assert_eq!(page.conflicts[0].cells.len(), 1);
    assert_eq!(page.conflicts[0].cells[0].column, "city");
    assert_eq!(
        page.conflicts[0].cells[0].current,
        Some("Santo Domingo".to_owned())
    );
    assert_eq!(
        page.conflicts[0].cells[0].compared,
        Some("La Romana".to_owned())
    );
    let active = state
        .current
        .lock()
        .expect("el estado activo debe seguir disponible");
    let dataset = active.as_ref().expect("el dataset activo debe conservarse");
    assert!(!dataset.source_backed);
    assert_eq!(dataset.frame.height(), 2);
    drop(active);
    drop(compared_directory);
}

#[test]
fn snapshot_backed_conflict_resolution_publishes_a_reversible_cursor() {
    let compared = df![
        "id" => &["1", "2", "3"],
        "city" => &["La Vega", "Santiago", "San Cristóbal"],
        "total" => &["15", "25", "30"]
    ]
    .expect("la comparación debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let current_frame = df![
        "id" => &["1", "2", "3"],
        "city" => &["Santo Domingo", "Santiago", "San Cristóbal"],
        "total" => &["10", "20", "30"]
    ]
    .expect("el dataset activo debe construirse");
    let resolution_decisions = vec![
        ConflictResolution::Exclude { conflict_index: 0 },
        ConflictResolution::UseSource {
            conflict_index: 1,
            column: None,
            source: ConflictSource::Compared,
        },
    ];
    let eager_expected = resolved_conflict_frame(
        &current_frame,
        &compared,
        &["id".to_owned()],
        &resolution_decisions,
    )
    .expect("la ruta eager debe resolver la misma selección");
    let history =
        HistoryManager::new(&current_frame).expect("el historial durable debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el estado activo debe estar disponible") = Some(LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: 128,
        row_count: current_frame.height(),
        frame: current_frame,
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    });
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("el snapshot comparado debe conservar sus metadatos")
        .len();
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: compared_size_bytes,
        row_count: compared.height(),
        _directory: compared_directory,
        snapshot_path: compared_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let context = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        current_join_context(current.as_ref().expect("el dataset debe existir"))
            .expect("el contexto snapshot-backed debe conservarse")
    };
    assert!(context.snapshot_only);
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let compared_schema =
        read_parquet_schema_frame(&compared_path).expect("el esquema comparado debe poder leerse");
    let cancellation = ReviewMutationCancellation::disabled();
    let preview = resolve_source_backed_conflicts(
        &state,
        SourceBackedConflictResolutionRequest {
            context,
            compared_path: compared_path.clone(),
            compared_size_bytes,
            compared_row_count: compared.height(),
            compared_schema,
            compared_file_name: "compared.parquet".to_owned(),
            key_columns: vec!["id".to_owned()],
            decisions: resolution_decisions,
        },
        &expected_stamp,
        &compared_path,
        &cancellation,
    )
    .expect("la resolución snapshot-backed debe poder ejecutarse")
    .expect("la resolución debe publicarse con historial");

    assert_eq!(preview.row_count, 2);
    let active = state
        .current
        .lock()
        .expect("el estado activo debe seguir disponible");
    let dataset = active.as_ref().expect("el dataset activo debe conservarse");
    assert!(dataset.source_backed);
    assert!(dataset.source_path.is_some());
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.history.entries.len(), 2);
    let resolved = dataset
        .history
        .restore(1)
        .expect("el resultado resuelto debe poder restaurarse");
    assert_eq!(resolved, eager_expected);
    assert_eq!(
        resolved.column("id").unwrap().str().unwrap().get(0),
        Some("2")
    );
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(0),
        Some("Santiago")
    );
    assert_eq!(
        resolved.column("total").unwrap().str().unwrap().get(0),
        Some("25")
    );
    assert_eq!(
        resolved.column("id").unwrap().str().unwrap().get(1),
        Some("3")
    );
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(1),
        Some("San Cristóbal")
    );
    assert_eq!(
        resolved.column("total").unwrap().str().unwrap().get(1),
        Some("30")
    );
    drop(active);
    assert!(!compared_path.exists());
}

#[test]
fn snapshot_backed_consolidation_publishes_only_new_keys_reversibly() {
    let compared = df![
        "id" => &["2", "3"],
        "city" => &["Santiago", "La Vega"]
    ]
    .expect("la comparación debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let current_frame = df![
        "id" => &["1", "2"],
        "city" => &["Santo Domingo", "Santiago"]
    ]
    .expect("el dataset activo debe construirse");
    let history =
        HistoryManager::new(&current_frame).expect("el historial durable debe inicializarse");
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el estado activo debe estar disponible") = Some(LoadedDataset {
        source_path: None,
        file_name: "current.csv".to_owned(),
        file_size_bytes: 128,
        row_count: current_frame.height(),
        frame: current_frame,
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history,
    });
    let context = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        current_join_context(current.as_ref().expect("el dataset debe existir"))
            .expect("el contexto snapshot-backed debe conservarse")
    };
    assert!(context.snapshot_only);
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("el snapshot comparado debe conservar sus metadatos")
        .len();
    let compared_schema =
        read_parquet_schema_frame(&compared_path).expect("el esquema comparado debe poder leerse");
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: compared_size_bytes,
        row_count: compared.height(),
        _directory: compared_directory,
        snapshot_path: compared_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let cancellation = ReviewMutationCancellation::disabled();
    let preview = consolidate_source_backed_dataset(
        &state,
        SourceBackedConsolidationRequest {
            context,
            compared_path: compared_path.clone(),
            compared_format: crate::duckdb_query::DuckDbFileFormat::Parquet,
            compared_schema,
            compared_file_name: "compared.parquet".to_owned(),
            compared_size_bytes,
            key_columns: vec!["id".to_owned()],
        },
        &expected_stamp,
        &compared_path,
        &cancellation,
    )
    .expect("la consolidación snapshot-backed debe poder ejecutarse")
    .expect("la consolidación debe publicarse con historial");

    assert_eq!(preview.row_count, 3);
    let active = state
        .current
        .lock()
        .expect("el estado activo debe seguir disponible");
    let dataset = active.as_ref().expect("el dataset activo debe conservarse");
    assert!(dataset.source_backed);
    assert!(dataset.source_path.is_some());
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.history.entries.len(), 2);
    let consolidated = dataset
        .history
        .restore(1)
        .expect("el resultado consolidado debe poder restaurarse");
    assert_eq!(consolidated.height(), 3);
    assert_eq!(
        dataset_page(&consolidated, 0, PREVIEW_ROW_LIMIT)
            .expect("la página consolidada debe poder leerse")
            .rows,
        vec![
            vec![Some("1".to_owned()), Some("Santo Domingo".to_owned())],
            vec![Some("2".to_owned()), Some("Santiago".to_owned())],
            vec![Some("3".to_owned()), Some("La Vega".to_owned())],
        ]
    );
    drop(active);
    assert!(!compared_path.exists());
}

#[test]
fn source_backed_conflict_exclusion_and_resolution_match_eager_and_publish_reversibly() {
    let current_path =
        temporary_csv("id,city,total\n1,Santo Domingo,10\n2,Santiago,20\n3,Puerto Plata,30\n");
    let compared = df![
        "id" => &["1", "2", "3"],
        "city" => &["La Vega", "Santiago", "Bani"],
        "total" => &["15", "25", "35"]
    ]
    .expect("la comparación debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let (current_frame, _, current_row_count) = source_backed_load(&current_path, "csv", || false)
        .expect("la fuente activa debe abrirse source-backed");
    let current_size_bytes = fs::metadata(&current_path)
        .expect("la fuente activa debe conservar sus metadatos")
        .len();
    let state = DatasetState::default();
    *state
        .current
        .lock()
        .expect("el estado activo debe estar disponible") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: current_size_bytes,
        row_count: current_row_count,
        frame: current_frame.clone(),
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    });
    let compared_size_bytes = fs::metadata(&compared_path)
        .expect("el snapshot comparado debe conservar sus metadatos")
        .len();
    *state
        .comparison
        .lock()
        .expect("la comparación debe estar disponible") = Some(PendingComparison {
        file_name: "compared.parquet".to_owned(),
        file_size_bytes: compared_size_bytes,
        row_count: compared.height(),
        _directory: compared_directory,
        snapshot_path: compared_path.clone(),
        key_columns: vec!["id".to_owned()],
        options: ComparisonOptions::default(),
    });
    let context = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        source_backed_join_context(current.as_ref().expect("el dataset debe existir"))
            .expect("el contexto source-backed debe conservarse")
    };
    let expected_stamp = {
        let current = state
            .current
            .lock()
            .expect("el estado activo debe estar disponible");
        DatasetMutationStamp::capture(current.as_ref().expect("el dataset debe existir"))
    };
    let compared_schema =
        read_parquet_schema_frame(&compared_path).expect("el esquema comparado debe poder leerse");
    let cancellation = ReviewMutationCancellation::disabled();
    let preview = resolve_source_backed_conflicts(
        &state,
        SourceBackedConflictResolutionRequest {
            context,
            compared_path: compared_path.clone(),
            compared_size_bytes,
            compared_row_count: compared.height(),
            compared_schema,
            compared_file_name: "compared.parquet".to_owned(),
            key_columns: vec!["id".to_owned()],
            decisions: vec![
                ConflictResolution::UseSource {
                    conflict_index: 0,
                    column: Some("city".to_owned()),
                    source: ConflictSource::Compared,
                },
                ConflictResolution::UseSource {
                    conflict_index: 0,
                    column: Some("total".to_owned()),
                    source: ConflictSource::Current,
                },
                ConflictResolution::UseSource {
                    conflict_index: 1,
                    column: None,
                    source: ConflictSource::Compared,
                },
                ConflictResolution::Exclude { conflict_index: 2 },
            ],
        },
        &expected_stamp,
        &compared_path,
        &cancellation,
    )
    .expect("la resolución source-backed debe poder ejecutarse")
    .expect("la resolución debe publicarse con historial");

    assert_eq!(preview.row_count, 2);
    let active = state
        .current
        .lock()
        .expect("el estado activo debe seguir disponible");
    let dataset = active.as_ref().expect("el dataset activo debe conservarse");
    assert_eq!(
        dataset.file_name,
        "Resuelto · current.csv + compared.parquet"
    );
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.history.entries.len(), 2);
    let resolved = dataset
        .history
        .restore(1)
        .expect("el resultado resuelto debe poder restaurarse");
    let eager_current = df![
        "id" => &["1", "2", "3"],
        "city" => &["Santo Domingo", "Santiago", "Puerto Plata"],
        "total" => &["10", "20", "30"]
    ]
    .expect("el activo eager equivalente debe construirse");
    let eager_expected = resolved_conflict_frame(
        &eager_current,
        &compared,
        &["id".to_owned()],
        &[
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: Some("city".to_owned()),
                source: ConflictSource::Compared,
            },
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: Some("total".to_owned()),
                source: ConflictSource::Current,
            },
            ConflictResolution::UseSource {
                conflict_index: 1,
                column: None,
                source: ConflictSource::Compared,
            },
            ConflictResolution::Exclude { conflict_index: 2 },
        ],
    )
    .expect("la ruta eager equivalente debe resolverse");
    assert!(resolved.equals_missing(&eager_expected));
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(0),
        Some("La Vega")
    );
    assert_eq!(
        resolved.column("total").unwrap().str().unwrap().get(0),
        Some("10")
    );
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(1),
        Some("Santiago")
    );
    assert_eq!(
        resolved.column("total").unwrap().str().unwrap().get(1),
        Some("25")
    );
    assert!(state
        .comparison
        .lock()
        .expect("la comparación debe seguir accesible")
        .is_none());
    drop(active);
    assert!(current_path.is_file());
    assert!(!compared_path.exists());
}

#[test]
fn source_backed_conflict_resolution_defers_oversized_decisions_to_the_eager_path() {
    let decisions = (0..=SOURCE_BACKED_RESOLUTION_MAX_CONFLICTS)
        .map(|conflict_index| ConflictResolution::UseSource {
            conflict_index,
            column: None,
            source: ConflictSource::Current,
        })
        .collect::<Vec<_>>();
    let result = validate_source_backed_conflict_decisions(
        Path::new("missing-current.parquet"),
        0,
        Path::new("missing-compared.parquet"),
        0,
        &[],
        &[],
        &decisions,
        &|| false,
    )
    .expect("las decisiones fuera de presupuesto deben conservar fallback");
    assert!(result.is_none());
}

fn write_duckdb_join_benchmark_csv(path: &Path, target_bytes: u64) -> (usize, u64) {
    let file = File::create(path).expect("la fuente del benchmark debe poder crearse");
    let mut writer = BufWriter::with_capacity(1024 * 1024, file);
    let payload = "x".repeat(256);
    writer
        .write_all(b"id,name,amount,payload\n")
        .expect("el encabezado del benchmark debe escribirse");
    let mut row_count = 0;
    let mut written_bytes = 0;
    while written_bytes < target_bytes {
        for _ in 0..8192 {
            row_count += 1;
            writeln!(
                writer,
                "id-{row_count},Synthetic name {row_count},123.45,{payload}"
            )
            .expect("las filas del benchmark deben escribirse");
        }
        writer
            .flush()
            .expect("el benchmark debe vaciar sus bloques");
        written_bytes = writer
            .get_ref()
            .metadata()
            .expect("la fuente del benchmark debe conservar sus metadatos")
            .len();
    }
    writer
        .flush()
        .expect("la fuente del benchmark debe sincronizarse");
    let written_bytes = fs::metadata(path)
        .expect("la fuente del benchmark debe existir")
        .len();
    (row_count, written_bytes)
}

#[test]
#[ignore = "benchmark opt-in de escala; ejecutado por perf:duckdb:join"]
fn duckdb_source_backed_join_handles_large_file() {
    let target_mib = std::env::var("COLUMNIA_DUCKDB_JOIN_TARGET_MIB")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(512);
    let target_bytes = target_mib
        .checked_mul(1024 * 1024)
        .expect("el objetivo del benchmark debe caber en bytes");
    let directory = tempfile::tempdir().expect("se debe crear el directorio del benchmark");
    let current_path = directory.path().join("current.csv");
    let started = Instant::now();
    let (row_count, file_size_bytes) = write_duckdb_join_benchmark_csv(&current_path, target_bytes);
    assert!(file_size_bytes >= target_bytes);
    let (current_frame, _preview, loaded_row_count) =
        source_backed_load(&current_path, "csv", || false)
            .expect("la fuente grande debe abrirse source-backed");
    assert_eq!(current_frame.height(), 0);
    assert_eq!(loaded_row_count, row_count);
    let compared = df![
        "id" => &["id-1", "id-2", "id-3", "id-unmatched"],
        "segment" => &["A", "B", "C", "Z"]
    ]
    .expect("la comparación del benchmark debe construirse");
    let (compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("el snapshot comparado debe escribirse");
    let dataset = LoadedDataset {
        source_path: Some(current_path.clone()),
        file_name: "current.csv".to_owned(),
        file_size_bytes,
        row_count: loaded_row_count,
        frame: current_frame,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("la fuente grande debe poder registrarse en DuckDB");
    let compared_schema = read_parquet_schema_frame(&compared_path)
        .expect("el esquema comparado debe leerse sin materializar sus filas");
    let mut join_results = Vec::new();
    for (join_keyword, expected_row_count) in [
        ("INNER JOIN", 3_usize),
        ("LEFT JOIN", row_count),
        ("FULL JOIN", row_count + 1),
    ] {
        let query = format!(
            "SELECT id, segment FROM dataset {join_keyword} compared ON dataset.id = compared.id LIMIT 3"
        );
        let spec = prepare_duckdb_query_with_row_count(
            &query,
            &dataset.frame,
            Some(&compared_schema),
            dataset.row_count,
        )
        .expect("el JOIN del benchmark debe validar sus esquemas");
        let result = crate::duckdb_query::execute_duckdb_query_from_file_sources(
            &source_path,
            source_format,
            Some(&compared_path),
            &spec,
            || false,
        )
        .expect("DuckDB debe consultar la fuente grande desde disco");

        assert_eq!(dataset.frame.height(), 0);
        assert_eq!(result.row_count, expected_row_count);
        assert_eq!(result.rows.len(), 3);
        assert_eq!(
            result.rows[0],
            vec![Some("id-1".to_owned()), Some("A".to_owned())]
        );
        assert_eq!(
            result.rows[2],
            vec![Some("id-3".to_owned()), Some("C".to_owned())]
        );
        join_results.push(serde_json::json!({
            "joinType": join_keyword,
            "resultRowCount": result.row_count,
            "pageRows": result.rows.len()
        }));
    }
    let source_backed_frame_rows = dataset.frame.height();
    let elapsed_ms = started.elapsed().as_millis();
    let current_root = directory.path().to_path_buf();
    drop(dataset);
    drop(compared_directory);
    drop(directory);
    let cleanup_verified = !current_root.exists();
    assert!(cleanup_verified);
    println!(
        "DUCKDB_JOIN_BENCHMARK:{}",
        serde_json::json!({
            "targetMiB": target_mib,
            "fileSizeBytes": file_size_bytes,
            "rowCount": row_count,
            "resultRowCount": row_count,
            "pageRows": 3,
            "joinResults": join_results,
            "sourceBackedFrameRows": source_backed_frame_rows,
            "elapsedMs": elapsed_ms,
            "cleanupVerified": cleanup_verified
        })
    );
}

#[test]
fn joins_route_to_duckdb_when_compared_snapshot_exists() {
    let query = "SELECT id FROM dataset JOIN compared ON dataset.id = compared.id LIMIT 1";

    assert!(should_route_join_to_duckdb(query, true));
    assert!(!should_route_join_to_duckdb(query, false));
    assert!(!should_route_join_to_duckdb(
        "SELECT id FROM dataset LIMIT 1",
        true,
    ));
}

#[test]
fn duckdb_query_preserves_active_row_order_without_leaking_internal_columns() {
    let current = df![
        "id" => &[3_i64, 1, 2],
        "city" => &["La Vega", "Santo Domingo", "Santiago"]
    ]
    .unwrap();
    let spec = prepare_duckdb_query("SELECT * FROM dataset LIMIT 2", &current, None)
        .expect("la consulta DuckDB debe validar el dataset activo");

    let result = crate::duckdb_query::execute_duckdb_query(&current, None, &spec, || false)
        .expect("DuckDB debe ejecutar la consulta paginada");

    assert_eq!(
        result
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "city"]
    );
    assert_eq!(
        result.rows,
        vec![
            vec![Some("3".to_owned()), Some("La Vega".to_owned())],
            vec![Some("1".to_owned()), Some("Santo Domingo".to_owned())],
        ]
    );
}

#[test]
fn duckdb_join_keys_match_exactly_like_the_polars_path() {
    // QA-58: only "1"/"2"/"3" were joined through DuckDB. Leading zeros,
    // case, trailing spaces and nulls are not normalized, and a null key never
    // matches (SQL `NULL = NULL` is not true), in both engines.
    let current = DataFrame::new(
        6,
        vec![Series::new(
            "id".into(),
            [
                Some("007"),
                Some("7"),
                None,
                Some("Ana"),
                Some("ana "),
                Some("ana"),
            ],
        )
        .into_column()],
    )
    .unwrap();
    let compared = DataFrame::new(
        3,
        vec![
            Series::new("id".into(), [Some("7"), None, Some("ana")]).into_column(),
            Series::new("segment".into(), [Some("siete"), Some("nulo"), Some("ana")]).into_column(),
        ],
    )
    .unwrap();
    let sql =
        "SELECT id, segment FROM dataset LEFT JOIN compared ON dataset.id = compared.id LIMIT 10";
    let spec = prepare_duckdb_query(sql, &current, Some(&compared)).expect("JOIN DuckDB válido");
    let duckdb =
        crate::duckdb_query::execute_duckdb_query(&current, Some(&compared), &spec, || false)
            .expect("DuckDB debe ejecutar el JOIN");
    let text = |value: &str| Some(value.to_owned());
    let expected = vec![
        vec![text("007"), None],
        vec![text("7"), text("siete")],
        vec![None, None],
        vec![text("Ana"), None],
        vec![text("ana "), None],
        vec![text("ana"), text("ana")],
    ];
    assert_eq!(duckdb.rows, expected);

    let polars = execute_local_query_with_comparison(&current, Some(&compared), sql)
        .expect("Polars debe ejecutar el mismo JOIN");
    assert_eq!(polars.rows, expected, "los dos motores emparejan igual");
}

#[test]
fn duckdb_query_keeps_full_join_keys_and_group_order() {
    let current = df![
        "id" => &[1_i64, 2],
        "region" => &["north", "south"]
    ]
    .unwrap();
    let compared = df!["id" => &[2_i64, 3], "segment" => &["B", "C"]].unwrap();
    let spec = prepare_duckdb_query(
        "SELECT id, COUNT(*) AS total FROM dataset FULL JOIN compared ON dataset.id = compared.id GROUP BY id LIMIT 10",
        &current,
        Some(&compared),
    )
    .expect("la consulta agregada DuckDB debe validar el JOIN local");

    let result =
        crate::duckdb_query::execute_duckdb_query(&current, Some(&compared), &spec, || false)
            .expect("DuckDB debe ejecutar la agregación del JOIN");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), Some("1".to_owned())],
            vec![Some("2".to_owned()), Some("1".to_owned())],
            vec![Some("3".to_owned()), Some("1".to_owned())],
        ]
    );
    assert!(!result.truncated);
}

#[test]
fn local_query_joins_only_the_loaded_comparison_and_pages_results() {
    let current = df![
        "id" => &[1_i64, 2, 3],
        "city" => &["Santo Domingo", "Santiago", "La Vega"]
    ]
    .unwrap();
    let compared = df![
        "id" => &[2_i64, 3],
        "segment" => &["B", "C"]
    ]
    .unwrap();

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id, segment FROM dataset LEFT JOIN compared ON dataset.id = compared.id LIMIT 2",
    )
    .expect("el JOIN local debe usar la comparación cargada");

    assert_eq!(
        result
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "segment"]
    );
    assert_eq!(result.row_count, 3);
    assert_eq!(result.offset, 0);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), None],
            vec![Some("2".to_owned()), Some("B".to_owned())]
        ]
    );
    assert!(result.truncated);
}

#[test]
fn local_query_joins_by_multiple_keys_without_cross_matching() {
    let current = df![
        "id" => &[1_i64, 2, 2, 3],
        "region" => &["north", "north", "south", "south"]
    ]
    .unwrap();
    let compared = df![
        "id" => &[2_i64, 2, 3],
        "region" => &["north", "south", "south"],
        "segment" => &["A", "B", "C"]
    ]
    .unwrap();

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id, region, segment FROM dataset LEFT JOIN compared ON dataset.id = compared.id AND dataset.region = compared.region LIMIT 10",
    )
    .expect("el JOIN compuesto local debe ejecutarse");

    assert_eq!(result.row_count, 4);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), Some("north".to_owned()), None],
            vec![
                Some("2".to_owned()),
                Some("north".to_owned()),
                Some("A".to_owned())
            ],
            vec![
                Some("2".to_owned()),
                Some("south".to_owned()),
                Some("B".to_owned())
            ],
            vec![
                Some("3".to_owned()),
                Some("south".to_owned()),
                Some("C".to_owned())
            ],
        ]
    );

    let filtered_grouped = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT region, COUNT(*) AS total FROM dataset LEFT JOIN compared ON dataset.id = compared.id AND dataset.region = compared.region WHERE segment IS NOT NULL GROUP BY region LIMIT 10",
    )
    .expect("la consulta posterior al JOIN debe conservar WHERE y GROUP BY");
    assert_eq!(
        filtered_grouped.rows,
        vec![
            vec![Some("north".to_owned()), Some("1".to_owned())],
            vec![Some("south".to_owned()), Some("2".to_owned())],
        ]
    );

    let duplicate = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id FROM dataset JOIN compared ON id = id AND dataset.id = compared.id LIMIT 1",
    )
    .expect_err("el JOIN no debe repetir columnas clave");
    assert!(duplicate.contains("no pueden repetirse"));

    let too_many_conditions = std::iter::repeat_n("id = id", LOCAL_QUERY_MAX_JOIN_COLUMNS + 1)
        .collect::<Vec<_>>()
        .join(" AND ");
    let too_many = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        &format!("SELECT id FROM dataset JOIN compared ON {too_many_conditions} LIMIT 1"),
    )
    .expect_err("el JOIN debe respetar el límite de pares de claves");
    assert!(too_many.contains("entre 1 y 8"));
}

#[test]
fn local_query_join_pages_across_current_blocks_without_changing_order() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 5;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let segments = ids
        .iter()
        .map(|id| format!("segment-{id}"))
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        row_count,
        vec![Series::new("id".into(), ids.clone()).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids).into_column(),
            Series::new("segment".into(), segments).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");
    let offset = LOCAL_QUERY_BLOCK_ROWS - 2;

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        &format!(
            "SELECT id, segment FROM dataset INNER JOIN compared ON dataset.id = compared.id LIMIT 5 OFFSET {offset}"
        ),
    )
    .expect("el JOIN paginado debe atravesar el límite de bloque");

    assert_eq!(result.row_count, row_count);
    assert_eq!(result.offset, offset);
    assert_eq!(
        result.rows,
        (offset as i64..offset as i64 + 5)
            .map(|id| vec![Some(id.to_string()), Some(format!("segment-{id}"))])
            .collect::<Vec<_>>()
    );
    assert!(result.truncated);
}

#[test]
fn local_query_join_aggregates_across_current_blocks_without_materializing_all_rows() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 4;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let regions = ids
        .iter()
        .map(|id| {
            if *id < LOCAL_QUERY_BLOCK_ROWS as i64 {
                "north".to_owned()
            } else {
                "south".to_owned()
            }
        })
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids.clone()).into_column(),
            Series::new("region".into(), regions).into_column(),
        ],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids.clone()).into_column(),
            Series::new("value".into(), ids).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");
    let query = "SELECT region, COUNT(*) AS total, SUM(value) AS total_value, AVG(value) AS average_value, MIN(value) AS minimum_value, MAX(value) AS maximum_value FROM dataset LEFT JOIN compared ON dataset.id = compared.id WHERE value IS NOT NULL GROUP BY region LIMIT 10";
    let result = execute_local_query_with_comparison(&current, Some(&compared), query)
        .expect("la agregación JOIN debe atravesar el límite de bloque");
    let north_sum = (0..LOCAL_QUERY_BLOCK_ROWS as i64).sum::<i64>();
    let south_start = LOCAL_QUERY_BLOCK_ROWS as i64;
    let south_sum = (south_start..south_start + 4).sum::<i64>();

    assert_eq!(result.row_count, 2);
    assert_eq!(
        result.rows,
        vec![
            vec![
                Some("north".to_owned()),
                Some(LOCAL_QUERY_BLOCK_ROWS.to_string()),
                Some(north_sum.to_string()),
                Some((north_sum as f64 / LOCAL_QUERY_BLOCK_ROWS as f64).to_string()),
                Some("0".to_owned()),
                Some((LOCAL_QUERY_BLOCK_ROWS as i64 - 1).to_string()),
            ],
            vec![
                Some("south".to_owned()),
                Some("4".to_owned()),
                Some(south_sum.to_string()),
                Some((south_sum as f64 / 4.0).to_string()),
                Some(south_start.to_string()),
                Some((south_start + 3).to_string()),
            ],
        ]
    );
    assert!(!result.truncated);

    let paged_query = query.replace("LIMIT 10", "LIMIT 1 OFFSET 1");
    let page = execute_local_query_with_comparison(&current, Some(&compared), &paged_query)
        .expect("la agregación JOIN debe conservar OFFSET/LIMIT");
    assert_eq!(page.row_count, 2);
    assert_eq!(page.offset, 1);
    assert_eq!(
        page.rows,
        vec![vec![
            Some("south".to_owned()),
            Some("4".to_owned()),
            Some(south_sum.to_string()),
            Some((south_sum as f64 / 4.0).to_string()),
            Some(south_start.to_string()),
            Some((south_start + 3).to_string()),
        ],]
    );
    assert!(!page.truncated);
}

#[test]
fn local_query_full_join_pages_current_and_right_only_blocks_in_order() {
    let current_row_count = LOCAL_QUERY_BLOCK_ROWS + 3;
    let current_ids = (0..current_row_count as i64).collect::<Vec<_>>();
    let mut compared_ids = current_ids.clone();
    compared_ids.extend([current_row_count as i64, current_row_count as i64 + 1]);
    let compared_segments = compared_ids
        .iter()
        .map(|id| format!("segment-{id}"))
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        current_row_count,
        vec![Series::new("id".into(), current_ids).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        compared_ids.len(),
        vec![
            Series::new("id".into(), compared_ids).into_column(),
            Series::new("segment".into(), compared_segments).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");
    let offset = current_row_count - 2;

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        &format!(
            "SELECT id, segment FROM dataset FULL JOIN compared ON dataset.id = compared.id LIMIT 4 OFFSET {offset}"
        ),
    )
    .expect("el FULL JOIN paginado debe recorrer ambos lados");

    assert_eq!(result.row_count, current_row_count + 2);
    assert_eq!(result.offset, offset);
    assert_eq!(
        result.rows,
        vec![
            vec![
                Some((current_row_count - 2).to_string()),
                Some(format!("segment-{}", current_row_count - 2)),
            ],
            vec![
                Some((current_row_count - 1).to_string()),
                Some(format!("segment-{}", current_row_count - 1)),
            ],
            vec![
                Some(current_row_count.to_string()),
                Some(format!("segment-{current_row_count}")),
            ],
            vec![
                Some((current_row_count + 1).to_string()),
                Some(format!("segment-{}", current_row_count + 1)),
            ],
        ]
    );
    assert!(!result.truncated);
}

#[test]
fn full_join_visits_right_only_rows_in_bounded_blocks_and_keeps_null_keys_unmatched() {
    let current = DataFrame::new(
        2,
        vec![Series::new("id".into(), &[Some(1_i64), None]).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[Some(1_i64), None]).into_column(),
            Series::new("segment".into(), &[Some("matched"), Some("null-right")]).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");
    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id, segment FROM dataset FULL JOIN compared ON dataset.id = compared.id LIMIT 10",
    )
    .expect("el FULL JOIN debe conservar las claves nulas como no emparejadas");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), Some("matched".to_owned())],
            vec![None, None],
            vec![None, Some("null-right".to_owned())],
        ]
    );

    let mut compared_ids = (2_i64..=LOCAL_QUERY_BLOCK_ROWS as i64 + 2).collect::<Vec<_>>();
    compared_ids.push(LOCAL_QUERY_BLOCK_ROWS as i64 + 3);
    let compared_large = DataFrame::new(
        compared_ids.len(),
        vec![Series::new("id".into(), compared_ids.clone()).into_column()],
    )
    .expect("el dataset comparado grande debe construirse");
    let mut visited_heights = Vec::new();
    visit_unmatched_join_right_blocks_with_cancel(
        &current,
        &compared_large,
        &["id".to_owned()],
        &["id".to_owned()],
        &|| false,
        |block| {
            visited_heights.push(block.height());
            Ok(())
        },
    )
    .expect("el anti-join derecho debe emitirse por bloques");
    assert_eq!(visited_heights, vec![LOCAL_QUERY_BLOCK_ROWS, 2]);
}

#[test]
fn local_query_full_join_aggregates_right_only_rows() {
    let current_row_count = LOCAL_QUERY_BLOCK_ROWS + 4;
    let current_ids = (0..current_row_count as i64).collect::<Vec<_>>();
    let mut compared_ids = current_ids.clone();
    compared_ids.extend([current_row_count as i64, current_row_count as i64 + 1]);
    let values = compared_ids.clone();
    let current = DataFrame::new(
        current_row_count,
        vec![Series::new("id".into(), current_ids).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        compared_ids.len(),
        vec![
            Series::new("id".into(), compared_ids).into_column(),
            Series::new("value".into(), values).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT COUNT(*) AS total, SUM(value) AS total_value FROM dataset FULL JOIN compared ON dataset.id = compared.id LIMIT 10",
    )
    .expect("la agregación FULL JOIN debe incluir las filas derechas");
    let total = current_row_count + 2;
    let sum = (0..total as i64).sum::<i64>();

    assert_eq!(result.row_count, 1);
    assert_eq!(
        result.rows,
        vec![vec![Some(total.to_string()), Some(sum.to_string())]]
    );
    assert!(!result.truncated);
}

#[test]
fn local_query_full_join_preserves_duplicate_matches_and_filters_both_sides() {
    let current = df!["id" => &[1_i64, 2]].unwrap();
    let compared = df![
        "id" => &[1_i64, 1, 3],
        "segment" => &["A", "B", "C"]
    ]
    .unwrap();

    let result = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id, segment FROM dataset FULL JOIN compared ON dataset.id = compared.id WHERE segment IS NOT NULL LIMIT 10",
    )
    .expect("el FULL JOIN debe conservar duplicados y filtrar ambos lados");

    assert_eq!(result.row_count, 3);
    assert_eq!(
        result.rows,
        vec![
            vec![Some("1".to_owned()), Some("A".to_owned())],
            vec![Some("1".to_owned()), Some("B".to_owned())],
            vec![Some("3".to_owned()), Some("C".to_owned())],
        ]
    );
}

#[test]
fn local_query_full_join_honors_cancellation_during_preflight_or_block_walk() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 1;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let current = DataFrame::new(
        row_count,
        vec![Series::new("id".into(), ids.clone()).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(row_count, vec![Series::new("id".into(), ids).into_column()])
        .expect("el dataset comparado debe construirse");
    let checks = AtomicU64::new(0);

    let error = execute_local_query_with_comparison_and_cancel(
        &current,
        Some(&compared),
        "SELECT id FROM dataset FULL JOIN compared ON dataset.id = compared.id LIMIT 1",
        &|| checks.fetch_add(1, Ordering::Relaxed) >= 12,
    )
    .expect_err("el FULL JOIN debe respetar la cancelación cooperativa");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn local_query_join_requires_comparison_and_matching_key_types() {
    let current = df!["id" => &[1_i64], "value" => &[10_i64]].unwrap();
    let compared = df!["id" => &["1"], "segment" => &["A"]].unwrap();

    let missing = execute_local_query_with_comparison(
        &current,
        None,
        "SELECT * FROM dataset JOIN compared ON id = id LIMIT 1",
    )
    .expect_err("un JOIN sin comparación no debe leer una fuente arbitraria");
    assert!(missing.contains("No hay un dataset comparado cargado"));

    let incompatible = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT * FROM dataset JOIN compared ON id = id LIMIT 1",
    )
    .expect_err("las claves con tipos distintos deben rechazarse");
    assert!(incompatible.contains("tipos incompatibles"));

    assert!(execute_local_query_with_comparison(
        &current,
        Some(&current),
        "SELECT * FROM dataset RIGHT JOIN compared ON id = id LIMIT 1",
    )
    .is_err());
}

#[test]
fn suggested_recipe_names_avoid_windows_reserved_names() {
    // LIM-09
    for (name, expected) in [
        ("CON", "_CON.json"),
        ("nul", "_nul.json"),
        ("Com1", "_Com1.json"),
        ("LPT9.v2", "_LPT9.v2.json"),
        ("COM0", "COM0.json"),
        ("Consolidado", "Consolidado.json"),
        ("Ventas: marzo", "Ventas- marzo.json"),
    ] {
        assert_eq!(recipe_suggested_file_name(name), expected, "{name}");
    }
}

#[test]
fn recipe_errors_speak_the_language_of_the_app() {
    // TXT-14: no internal names (keepColumns, split, source-backed).
    let frame = df!["a" => &["x,y"], "b" => &["z"]].unwrap();
    let recipe = TransformRecipe {
        split_column: Some(SplitColumnRecipe {
            source: "a".to_owned(),
            delimiter: ",".to_owned(),
            names: vec!["c".to_owned(), "d".to_owned()],
            drop_source: false,
        }),
        keep_columns: Some(vec!["b".to_owned()]),
        ..TransformRecipe::default()
    };
    for error in [
        apply_eager_recipe_to_frame(&frame, &recipe)
            .expect_err("la columna dividida no se conserva"),
        apply_recipe_to_frame(&frame, &recipe).expect_err("la columna dividida no se conserva"),
    ] {
        assert!(error.contains("columnas conservadas"), "{error}");
        for jargon in ["keepColumns", "split", "source-backed"] {
            assert!(!error.contains(jargon), "{error}");
        }
    }
    let long = "x".repeat(MAX_RECIPE_TEXT_FIELD_CHARS + 1);
    let error = validate_recipe_structure(&TransformRecipe {
        keep_columns: Some(vec![long]),
        ..TransformRecipe::default()
    })
    .unwrap_err();
    assert_eq!(
        error,
        format!("El campo «columna conservada» de la receta supera el límite de {MAX_RECIPE_TEXT_FIELD_CHARS} caracteres.")
    );
}

#[test]
fn every_recipe_text_field_has_a_length_limit() {
    // FUN-72: one over-long value in each text field of each operation.
    let long = "x".repeat(MAX_RECIPE_TEXT_FIELD_CHARS + 1);
    let ok = "a".to_owned();
    type RecipeWithText = Box<dyn Fn(&str) -> TransformRecipe>;
    let cases: Vec<(&str, RecipeWithText)> = vec![
        (
            "renombre from",
            Box::new(|text| TransformRecipe {
                renames: vec![RecipeRename {
                    from: text.to_owned(),
                    to: "b".to_owned(),
                }],
                ..Default::default()
            }),
        ),
        (
            "renombre to",
            Box::new(|text| TransformRecipe {
                renames: vec![RecipeRename {
                    from: "a".to_owned(),
                    to: text.to_owned(),
                }],
                ..Default::default()
            }),
        ),
        (
            "conversión",
            Box::new(|text| TransformRecipe {
                casts: vec![RecipeCast {
                    column: text.to_owned(),
                    target: RecipeCastTarget::String,
                    decimal_separator: None,
                }],
                ..Default::default()
            }),
        ),
        (
            "fecha",
            Box::new(|text| TransformRecipe {
                date_parses: vec![RecipeDateParse {
                    column: text.to_owned(),
                    format: RecipeDateFormat::Ymd,
                    target: RecipeDateTarget::Date,
                }],
                ..Default::default()
            }),
        ),
        (
            "filtro column",
            Box::new(|text| TransformRecipe {
                filters: vec![RecipeFilter {
                    column: text.to_owned(),
                    operator: RecipeFilterOperator::Eq,
                    value: Some("a".to_owned()),
                }],
                ..Default::default()
            }),
        ),
        (
            "filtro value",
            Box::new(|text| TransformRecipe {
                filters: vec![RecipeFilter {
                    column: "a".to_owned(),
                    operator: RecipeFilterOperator::Eq,
                    value: Some(text.to_owned()),
                }],
                ..Default::default()
            }),
        ),
        (
            "cálculo name",
            Box::new(|text| TransformRecipe {
                calculated_column: Some(CalculatedColumnRecipe {
                    name: text.to_owned(),
                    source: "a".to_owned(),
                    operation: CalculatedOperation::Add,
                    operand: Some(CalculatedOperand {
                        kind: CalculatedOperandKind::Literal,
                        value: "1".to_owned(),
                    }),
                }),
                ..Default::default()
            }),
        ),
        (
            "cálculo source",
            Box::new(|text| TransformRecipe {
                calculated_column: Some(CalculatedColumnRecipe {
                    name: "b".to_owned(),
                    source: text.to_owned(),
                    operation: CalculatedOperation::Add,
                    operand: Some(CalculatedOperand {
                        kind: CalculatedOperandKind::Literal,
                        value: "1".to_owned(),
                    }),
                }),
                ..Default::default()
            }),
        ),
        (
            "cálculo operando",
            Box::new(|text| TransformRecipe {
                calculated_column: Some(CalculatedColumnRecipe {
                    name: "b".to_owned(),
                    source: "a".to_owned(),
                    operation: CalculatedOperation::Add,
                    operand: Some(CalculatedOperand {
                        kind: CalculatedOperandKind::Column,
                        value: text.to_owned(),
                    }),
                }),
                ..Default::default()
            }),
        ),
        (
            "reemplazo column",
            Box::new(|text| TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::Column,
                    column: Some(text.to_owned()),
                    find: "a".to_owned(),
                    replace: "b".to_owned(),
                    regex: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "reemplazo find",
            Box::new(|text| TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::AllTextColumns,
                    column: None,
                    find: text.to_owned(),
                    replace: "b".to_owned(),
                    regex: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "reemplazo replace",
            Box::new(|text| TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::AllTextColumns,
                    column: None,
                    find: "a".to_owned(),
                    replace: text.to_owned(),
                    regex: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "keepColumns",
            Box::new(|text| TransformRecipe {
                keep_columns: Some(vec![text.to_owned()]),
                ..Default::default()
            }),
        ),
        (
            "división source",
            Box::new(|text| TransformRecipe {
                split_column: Some(SplitColumnRecipe {
                    source: text.to_owned(),
                    delimiter: ",".to_owned(),
                    names: vec!["b".to_owned(), "c".to_owned()],
                    drop_source: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "división delimiter",
            Box::new(|text| TransformRecipe {
                split_column: Some(SplitColumnRecipe {
                    source: "a".to_owned(),
                    delimiter: text.to_owned(),
                    names: vec!["b".to_owned(), "c".to_owned()],
                    drop_source: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "división names",
            Box::new(|text| TransformRecipe {
                split_column: Some(SplitColumnRecipe {
                    source: "a".to_owned(),
                    delimiter: ",".to_owned(),
                    names: vec![text.to_owned(), "c".to_owned()],
                    drop_source: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "combinación sources",
            Box::new(|text| TransformRecipe {
                merge_columns: Some(MergeColumnsRecipe {
                    sources: vec![text.to_owned(), "b".to_owned()],
                    name: "c".to_owned(),
                    separator: " ".to_owned(),
                    drop_sources: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "combinación name",
            Box::new(|text| TransformRecipe {
                merge_columns: Some(MergeColumnsRecipe {
                    sources: vec!["a".to_owned(), "b".to_owned()],
                    name: text.to_owned(),
                    separator: " ".to_owned(),
                    drop_sources: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "combinación separator",
            Box::new(|text| TransformRecipe {
                merge_columns: Some(MergeColumnsRecipe {
                    sources: vec!["a".to_owned(), "b".to_owned()],
                    name: "c".to_owned(),
                    separator: text.to_owned(),
                    drop_sources: false,
                }),
                ..Default::default()
            }),
        ),
        (
            "atípicos",
            Box::new(|text| TransformRecipe {
                outlier_treatments: vec![OutlierTreatment {
                    column: text.to_owned(),
                    action: OutlierAction::Cap,
                }],
                ..Default::default()
            }),
        ),
        (
            "groupBy",
            Box::new(|text| TransformRecipe {
                group_summary: Some(GroupSummaryRecipe {
                    group_by: vec![text.to_owned()],
                    aggregations: vec![SummaryAggregation {
                        column: "b".to_owned(),
                        operation: SummaryOperation::Sum,
                    }],
                }),
                ..Default::default()
            }),
        ),
        (
            "agregación",
            Box::new(|text| TransformRecipe {
                group_summary: Some(GroupSummaryRecipe {
                    group_by: vec!["a".to_owned()],
                    aggregations: vec![SummaryAggregation {
                        column: text.to_owned(),
                        operation: SummaryOperation::Sum,
                    }],
                }),
                ..Default::default()
            }),
        ),
        (
            "contacto",
            Box::new(|text| TransformRecipe {
                contact_normalizations: vec![ContactNormalization {
                    column: text.to_owned(),
                    kind: ContactKind::Email,
                }],
                ..Default::default()
            }),
        ),
        (
            "extracción source",
            Box::new(|text| TransformRecipe {
                text_extractions: vec![TextExtraction {
                    source: text.to_owned(),
                    kind: ExtractionKind::FirstToken,
                    name: "b".to_owned(),
                    delimiter: Some(" ".to_owned()),
                }],
                ..Default::default()
            }),
        ),
        (
            "extracción name",
            Box::new(|text| TransformRecipe {
                text_extractions: vec![TextExtraction {
                    source: "a".to_owned(),
                    kind: ExtractionKind::FirstToken,
                    name: text.to_owned(),
                    delimiter: Some(" ".to_owned()),
                }],
                ..Default::default()
            }),
        ),
        (
            "extracción delimiter",
            Box::new(|text| TransformRecipe {
                text_extractions: vec![TextExtraction {
                    source: "a".to_owned(),
                    kind: ExtractionKind::FirstToken,
                    name: "b".to_owned(),
                    delimiter: Some(text.to_owned()),
                }],
                ..Default::default()
            }),
        ),
    ];
    for (field, recipe) in &cases {
        let error = validate_recipe_structure(&recipe(&long)).expect_err(&format!(
            "{field}: un texto fuera de límite debe rechazarse"
        ));
        assert!(error.contains("de la receta supera"), "{field}: {error}");
        if let Err(error) = validate_recipe_structure(&recipe(&ok)) {
            assert!(!error.contains("de la receta supera"), "{field}: {error}");
        }
    }
}

#[test]
fn local_query_reads_separators_inside_quotes_but_rejects_them_outside() {
    // FUN-63: 'AB--12' is a value and "Precio;USD" a column name, not SQL.
    let current = df![
        "codigo" => &["AB--12", "CD-34", "AB--12"],
        "Precio;USD" => &[10_i64, 20, 30]
    ]
    .unwrap();

    let filtered = execute_local_query_with_comparison(
        &current,
        None,
        "SELECT \"Precio;USD\" FROM dataset WHERE codigo = 'AB--12' LIMIT 10",
    )
    .expect("los separadores dentro de comillas son datos");
    assert_eq!(filtered.row_count, 2);
    assert_eq!(
        filtered.rows,
        vec![vec![Some("10".to_owned())], vec![Some("30".to_owned())]]
    );

    for query in [
        "SELECT codigo FROM dataset; DROP TABLE dataset",
        "SELECT codigo FROM dataset -- comentario",
        "SELECT codigo /* oculto */ FROM dataset",
    ] {
        let error = execute_local_query_with_comparison(&current, None, query)
            .expect_err("los separadores fuera de comillas se rechazan");
        assert!(
            error.contains("sin comentarios ni separadores"),
            "{query}: {error}"
        );
    }
}

#[test]
fn local_query_joins_by_a_key_whose_name_has_a_dot() {
    // FUN-64: the qualifier is split before unquoting.
    let current = df!["Precio.USD" => &[1_i64, 2], "city" => &["Santiago", "La Vega"]].unwrap();
    let compared = df!["Precio.USD" => &[2_i64], "segment" => &["B"]].unwrap();

    for condition in [
        "dataset.\"Precio.USD\" = compared.\"Precio.USD\"",
        "\"dataset\".\"Precio.USD\" = \"compared\".\"Precio.USD\"",
        "\"Precio.USD\" = \"Precio.USD\"",
    ] {
        let result = execute_local_query_with_comparison(
            &current,
            Some(&compared),
            &format!("SELECT city, segment FROM dataset JOIN compared ON {condition} LIMIT 10"),
        )
        .unwrap_or_else(|error| panic!("{condition}: {error}"));
        assert_eq!(
            result.rows,
            vec![vec![Some("La Vega".to_owned()), Some("B".to_owned())]],
            "{condition}"
        );
    }

    let error = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT city FROM dataset JOIN compared ON otra.\"Precio.USD\" = compared.\"Precio.USD\" LIMIT 1",
    )
    .expect_err("solo dataset o compared califican la clave");
    assert!(error.contains("dataset o compared"), "{error}");
}

#[test]
fn routing_and_parsing_agree_on_what_is_a_join() {
    // COD-14: one detector; the word inside quotes or names is not a JOIN.
    use super::query_execution::local_query_has_join;
    assert!(local_query_has_join(
        "SELECT a FROM dataset\nJOIN compared ON a = a"
    ));
    assert!(local_query_has_join(
        "SELECT a FROM dataset left join compared ON a = a"
    ));
    assert!(!local_query_has_join(
        "SELECT a FROM dataset WHERE nota = 'a join b'"
    ));
    assert!(!local_query_has_join("SELECT \"join\" FROM dataset"));
    assert!(!local_query_has_join(
        "SELECT joined, join_date FROM dataset"
    ));
}

#[test]
fn local_query_join_rejects_many_to_many_cardinality_before_materializing() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 1_501;
    let current = DataFrame::new(
        row_count,
        vec![Series::new("id".into(), vec![1_i64; row_count]).into_column()],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        row_count,
        vec![Series::new("id".into(), vec![1_i64; row_count]).into_column()],
    )
    .expect("el dataset comparado debe construirse");

    let error = execute_local_query_with_comparison(
        &current,
        Some(&compared),
        "SELECT id FROM dataset JOIN compared ON id = id LIMIT 1",
    )
    .expect_err("el fan-out del JOIN debe rechazarse antes de materializarse");

    assert!(error.contains("resultado estimado del JOIN"));
    assert!(error.contains(&LOCAL_QUERY_JOIN_MAX_RESULT_ROWS.to_string()));
}

#[test]
fn local_query_aggregate_rejects_matching_rows_over_materialization_budget() {
    let row_count = LOCAL_QUERY_AGGREGATE_MAX_MATCHING_ROWS + 1;
    let frame = DataFrame::new(
        row_count,
        vec![Series::new("id".into(), vec![1_i64; row_count]).into_column()],
    )
    .expect("el dataset grande debe construirse");

    let error = execute_local_query(&frame, "SELECT COUNT(*) AS total FROM dataset")
        .expect_err("una agregación que excede el presupuesto debe rechazarse");

    assert!(error.contains("limita las filas coincidentes"));
    assert!(error.contains(&LOCAL_QUERY_AGGREGATE_MAX_MATCHING_ROWS.to_string()));
}

#[test]
fn local_query_stops_at_cooperative_cancellation_point() {
    let frame = df!["id" => &[1_i64, 2, 3]].unwrap();
    let error = execute_local_query_with_cancel(&frame, "SELECT id FROM dataset LIMIT 1", &|| true)
        .expect_err("la consulta debe detenerse si se cancela antes de escanear");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn local_query_filters_nulls_and_calculates_bounded_aggregates() {
    let frame = df![
        "city" => &[Some("Santo Domingo"), None, Some("Santiago"), Some("Santiago")],
        "value" => &[Some(10_i64), Some(20_i64), Some(30_i64), Some(40_i64)]
    ]
    .unwrap();

    let filtered = execute_local_query(
        &frame,
        "SELECT city, value FROM dataset WHERE city IS NOT NULL AND value >= 30 LIMIT 1",
    )
    .expect("el filtro local debe ejecutarse");
    assert_eq!(filtered.row_count, 2);
    assert_eq!(
        filtered.rows,
        vec![vec![Some("Santiago".to_owned()), Some("30".to_owned())]]
    );
    assert!(filtered.truncated);

    let aggregate = execute_local_query(
        &frame,
        "SELECT COUNT(*) AS total, AVG(value) AS average, MAX(value) AS highest FROM dataset WHERE value >= 20",
    )
    .expect("las agregaciones locales deben ejecutarse");
    assert_eq!(aggregate.row_count, 1);
    assert_eq!(
        aggregate
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["total", "average", "highest"]
    );
    assert_eq!(
        aggregate.rows,
        vec![vec![
            Some("3".to_owned()),
            Some("30".to_owned()),
            Some("40".to_owned())
        ]]
    );

    let grouped = execute_local_query(
        &frame,
        "SELECT city, COUNT(*) AS total, SUM(value) AS sum_value FROM dataset GROUP BY city LIMIT 10",
    )
    .expect("GROUP BY local debe ejecutarse");
    assert_eq!(grouped.row_count, 3);
    assert_eq!(
        grouped.rows[0],
        vec![
            Some("Santo Domingo".to_owned()),
            Some("1".to_owned()),
            Some("10".to_owned())
        ]
    );
    assert_eq!(
        grouped.rows[1],
        vec![None, Some("1".to_owned()), Some("20".to_owned())]
    );
    assert_eq!(
        grouped.rows[2],
        vec![
            Some("Santiago".to_owned()),
            Some("2".to_owned()),
            Some("70".to_owned())
        ]
    );

    assert!(
        execute_local_query(&frame, "SELECT city FROM dataset WHERE city = untrusted").is_err()
    );
    assert!(execute_local_query(&frame, "SELECT SUM(city) FROM dataset").is_err());
    assert!(execute_local_query(&frame, "SELECT city, COUNT(*) FROM dataset").is_err());
    assert!(execute_local_query(&frame, "SELECT city FROM dataset GROUP BY city").is_err());
}

#[test]
fn local_query_groups_by_multiple_columns_with_stable_null_keys() {
    let frame = df![
        "region" => &["north", "north", "north", "south", "south", "north"],
        "segment" => &[Some("a"), Some("b"), Some("a"), Some("a"), None, Some("b")],
        "value" => &[1_i64, 2, 3, 4, 5, 6]
    ]
    .unwrap();

    let grouped = execute_local_query(
        &frame,
        "SELECT region, segment, SUM(value) AS total FROM dataset GROUP BY region, segment LIMIT 10",
    )
    .expect("GROUP BY compuesto local debe ejecutarse");

    assert_eq!(grouped.row_count, 4);
    assert_eq!(
        grouped.rows,
        vec![
            vec![
                Some("north".to_owned()),
                Some("a".to_owned()),
                Some("4".to_owned())
            ],
            vec![
                Some("north".to_owned()),
                Some("b".to_owned()),
                Some("8".to_owned())
            ],
            vec![
                Some("south".to_owned()),
                Some("a".to_owned()),
                Some("4".to_owned())
            ],
            vec![Some("south".to_owned()), None, Some("5".to_owned())],
        ]
    );

    let duplicate = execute_local_query(
        &frame,
        "SELECT region, COUNT(*) AS total FROM dataset GROUP BY region, region LIMIT 10",
    )
    .expect_err("GROUP BY no debe aceptar claves duplicadas");
    assert!(duplicate.contains("está duplicada"));

    let too_many_groups = (0..=LOCAL_QUERY_MAX_GROUP_COLUMNS)
        .map(|index| format!("column_{index}"))
        .collect::<Vec<_>>()
        .join(", ");
    let too_many = execute_local_query(
        &frame,
        &format!("SELECT COUNT(*) AS total FROM dataset GROUP BY {too_many_groups} LIMIT 10"),
    )
    .expect_err("GROUP BY debe respetar el límite de columnas");
    assert!(too_many.contains("entre 1 y 8"));
}

#[test]
fn local_query_parallel_blocks_preserve_page_order_and_aggregate_totals() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS * 2 + 37;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let values = ids.iter().map(|value| value * 2).collect::<Vec<_>>();
    let buckets = ids.iter().map(|value| value % 2).collect::<Vec<_>>();
    let frame = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids).into_column(),
            Series::new("value".into(), values).into_column(),
            Series::new("bucket".into(), buckets).into_column(),
        ],
    )
    .expect("el dataset de prueba debe construirse");

    let offset = LOCAL_QUERY_BLOCK_ROWS - 2;
    let query = format!("SELECT id, value FROM dataset WHERE value >= 0 LIMIT 5 OFFSET {offset}");
    let first_page =
        execute_local_query(&frame, &query).expect("la página paralela debe ejecutarse");
    let second_page =
        execute_local_query(&frame, &query).expect("la página paralela debe ser determinista");

    assert_eq!(first_page, second_page);
    assert_eq!(first_page.row_count, row_count);
    assert_eq!(
        first_page.rows,
        (offset as i64..offset as i64 + 5)
            .map(|id| vec![Some(id.to_string()), Some((id * 2).to_string())])
            .collect::<Vec<_>>()
    );

    let aggregate = execute_local_query(
        &frame,
        "SELECT COUNT(*) AS total, SUM(value) AS total_value, AVG(value) AS average_value, MIN(value) AS minimum_value, MAX(value) AS maximum_value FROM dataset WHERE value >= 0",
    )
    .expect("la agregación paralela debe ejecutarse");
    let sum = (row_count as i64 * (row_count as i64 - 1)).to_string();
    let average = (row_count as f64 - 1.0).to_string();
    assert_eq!(
        aggregate.rows,
        vec![vec![
            Some(row_count.to_string()),
            Some(sum),
            Some(average),
            Some("0".to_owned()),
            Some(((row_count as i64 - 1) * 2).to_string()),
        ]]
    );

    let grouped = execute_local_query(
        &frame,
        "SELECT bucket, COUNT(*) AS total, SUM(value) AS total_value FROM dataset GROUP BY bucket LIMIT 10",
    )
    .expect("la agrupación por bloques debe ejecutarse");
    let even_count = (0..row_count as i64).filter(|id| id % 2 == 0).count();
    let even_sum = (0..row_count as i64)
        .filter(|id| id % 2 == 0)
        .map(|id| id * 2)
        .sum::<i64>();
    assert_eq!(
        grouped.rows,
        vec![
            vec![
                Some("0".to_owned()),
                Some(even_count.to_string()),
                Some(even_sum.to_string())
            ],
            vec![
                Some("1".to_owned()),
                Some((row_count - even_count).to_string()),
                Some(((row_count as i64 * (row_count as i64 - 1)) - even_sum).to_string())
            ],
        ]
    );
}

#[test]
fn profiles_nulls_uniques_and_numeric_statistics() {
    let path = temporary_csv(
        "city,temperature\nSanto Domingo,30\nSantiago,\nSantiago,28\nSantiago,28\n,25\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let city = &profile.columns[0];
    let temperature = &profile.columns[1];

    assert_eq!(profile.row_count, 5);
    assert_eq!(profile.duplicate_row_count, 1);
    assert_eq!(profile.duplicate_percentage, 20.0);
    assert_eq!(city.unique_count, 2);
    assert_eq!(city.null_count, 1);
    assert_eq!(city.mean, None);
    assert_eq!(city.empty_count, Some(0));
    assert_eq!(city.minimum_length, Some(8));
    assert_eq!(city.maximum_length, Some(13));
    assert!((city.average_length.unwrap() - 9.25).abs() < 0.001);
    assert_eq!(city.suggested_type, None);
    assert_eq!(temperature.null_count, 1);
    assert_eq!(temperature.completeness_percentage, 80.0);
    assert_eq!(temperature.minimum.as_deref(), Some("25"));
    assert_eq!(temperature.maximum.as_deref(), Some("30"));
    assert_eq!(temperature.mean, Some(27.75));
    assert_eq!(temperature.empty_count, Some(0));
    assert_eq!(temperature.suggested_type, Some("integer".to_owned()));
    assert_eq!(temperature.first_quartile, Some(27.25));
    assert_eq!(temperature.median, Some(28.0));
    assert_eq!(temperature.third_quartile, Some(28.5));
    assert!((temperature.standard_deviation.unwrap() - 2.061_552).abs() < 0.001);
    assert_eq!(temperature.outlier_count, Some(1));
    let histogram = temperature
        .histogram
        .as_ref()
        .expect("la columna numérica debe incluir histograma");
    // 25 to 30, whole numbers: one bar each.
    assert_eq!(histogram.len(), 6);
    assert_eq!(
        histogram.iter().map(|bucket| bucket.count).sum::<usize>(),
        4
    );
    assert_eq!(histogram.first().map(|bucket| bucket.lower), Some(25.0));
    assert_eq!(histogram.last().map(|bucket| bucket.upper), Some(30.0));
}

#[test]
fn csv_preserves_lexical_values_and_does_not_profile_identifiers_as_numbers() {
    let path = temporary_csv(
        "identifier,amount,huge\n00123,1.00,184467440737095516160\n00456,2.50,184467440737095516161\n00789,3.00,184467440737095516162\n",
    );
    let (frame, preview) = load_csv(&path).expect("el CSV debe cargar sin inferencia destructiva");
    let profile = profile_dataset(&frame).expect("el perfil semántico debe calcularse");

    assert!(frame.dtypes().iter().all(|kind| *kind == DataType::String));
    assert_eq!(preview.rows[0][0].as_deref(), Some("00123"));
    assert_eq!(preview.rows[0][1].as_deref(), Some("1.00"));
    assert_eq!(preview.rows[0][2].as_deref(), Some("184467440737095516160"));
    assert_eq!(profile.columns[0].suggested_type, None);
    assert_eq!(profile.columns[0].mean, None);
    assert_eq!(profile.columns[0].outlier_count, None);
    assert_eq!(
        profile.columns[1].suggested_type,
        Some("decimal".to_owned())
    );
    assert_eq!(profile.columns[1].minimum.as_deref(), Some("1"));
    assert!((profile.columns[1].mean.unwrap() - 2.166_666).abs() < 0.001);
    assert_eq!(profile.columns[2].suggested_type, None);
    assert_eq!(profile.columns[2].mean, None);
}

#[test]
fn csv_import_keeps_zero_padded_values_and_all_duplicate_header_columns() {
    let path = temporary_csv("identifier,total,total\n00123,1.00,2.50\n");
    let original_bytes = fs::read(&path).expect("se deben leer los bytes originales");

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el CSV con encabezados repetidos debe permanecer cargable");

    let names = frame
        .get_column_names()
        .iter()
        .map(|name| name.as_str().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 3);
    assert_eq!(names[0], "identifier");
    assert!(names[1].starts_with("total"));
    assert!(names[2].starts_with("total"));
    assert_ne!(names[1], names[2]);
    assert_eq!(
        preview.rows[0],
        vec![
            Some("00123".to_owned()),
            Some("1.00".to_owned()),
            Some("2.50".to_owned()),
        ]
    );
    assert_eq!(fs::read(&path).unwrap(), original_bytes);
}

#[test]
fn eager_delimited_reader_observes_cancellation_during_batched_collection() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    let mut contents = String::from("id,value\n");
    for row in 0..250_000 {
        contents.push_str(&format!("{row},value-{row}\n"));
    }
    let path = temporary_csv(&contents);
    let checks = Arc::new(AtomicUsize::new(0));
    let callback_checks = Arc::clone(&checks);
    let result = read_delimited_frame_with_header_and_cancel(
        &path,
        "csv",
        SpreadsheetHeaderMode::FirstRow,
        move || callback_checks.fetch_add(1, Ordering::AcqRel) >= 1,
    );

    assert_eq!(result.unwrap_err(), OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn eager_json_array_reader_observes_cancellation_between_records() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let path = directory.path().join("records.json");
    let records = (0..100)
        .map(|row| format!("{{\"id\":{row},\"value\":\"row-{row}\"}}"))
        .collect::<Vec<_>>()
        .join(",");
    fs::write(&path, format!("[{records}]")).expect("se debe escribir el JSON temporal");
    let checks = Arc::new(AtomicUsize::new(0));
    let callback_checks = Arc::clone(&checks);
    let result = load_json_records_with_cancel(&path, move || {
        callback_checks.fetch_add(1, Ordering::AcqRel) >= 3
    });

    assert_eq!(result.unwrap_err(), OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn eager_xlsx_reader_observes_cancellation_between_cells() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let path = temporary_xlsx_with_worksheet(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:A2"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>id</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row></sheetData></worksheet>"#,
    );
    let checks = AtomicUsize::new(0);
    let error = load_spreadsheet_sheet_with_cancel(
        &path,
        "dataset",
        SpreadsheetHeaderMode::FirstRow,
        || checks.fetch_add(1, Ordering::AcqRel) >= 2,
    )
    .expect_err("la lectura XLSX debe detenerse entre celdas");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn full_join_accumulates_ordered_blocks_without_repeating_right_only_rows() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 7;
    let current_keys = (0..row_count as i64).collect::<Vec<_>>();
    let compared_keys = (5..row_count as i64 + 5).collect::<Vec<_>>();
    let current = DataFrame::new(
        row_count,
        vec![
            Series::new("key".into(), current_keys.clone()).into_column(),
            Series::new("current_value".into(), current_keys).into_column(),
        ],
    )
    .expect("el dataset activo debe construirse");
    let compared = DataFrame::new(
        row_count,
        vec![
            Series::new("key".into(), compared_keys.clone()).into_column(),
            Series::new("compared_value".into(), compared_keys).into_column(),
        ],
    )
    .expect("el dataset comparado debe construirse");
    let key_columns = vec!["key".to_owned()];

    let expected = join_frames_on_keys_with_cancel(
        &current,
        &compared,
        &key_columns,
        &key_columns,
        DatasetJoinType::Full,
        &|| false,
    )
    .expect("el JOIN completo de referencia debe ejecutarse");
    let actual = join_frames_on_keys_in_blocks_with_cancel(
        &current,
        &compared,
        &key_columns,
        &key_columns,
        DatasetJoinType::Full,
        &|| false,
    )
    .expect("el JOIN completo por bloques debe ejecutarse");

    assert!(
        actual.equals_missing(&expected),
        "actual:\n{actual:?}\nexpected:\n{expected:?}"
    );
    assert_eq!(actual.height(), row_count + 5);
}

#[test]
fn profiles_bounded_numeric_correlations_without_exposing_cells() {
    let path = temporary_csv(
        "first,second,constant,identifier\n1,2,9,001\n2,4,9,002\n,8,9,003\n4,8,9,004\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let correlations = profile
        .numeric_correlations
        .as_ref()
        .expect("debe calcular correlaciones para dos columnas numéricas");
    assert_eq!(correlations.columns, vec!["first", "second", "constant"]);
    assert_eq!(correlations.sampled_row_count, 4);
    assert!(!correlations.truncated);
    let first_second = correlations
        .pairs
        .iter()
        .find(|pair| pair.first_column == "first" && pair.second_column == "second")
        .expect("debe incluir el par first-second");
    assert_eq!(first_second.sample_count, 3);
    assert!((first_second.coefficient.expect("debe ser definido") - 1.0).abs() < 1e-9);
    let first_constant = correlations
        .pairs
        .iter()
        .find(|pair| pair.first_column == "first" && pair.second_column == "constant")
        .expect("debe incluir el par first-constant");
    assert_eq!(first_constant.coefficient, None);
    assert!(profile
        .columns
        .iter()
        .all(|column| { column.name != "identifier" || column.mean.is_none() }));
}

#[test]
fn numeric_correlations_honor_the_requested_sample_limit() {
    let path = temporary_csv("first,second\n1,2\n2,4\n3,6\n4,8\n5,10\n6,12\n7,14\n8,16\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset_with_sample_rows(&frame, 2).expect("el perfil debe calcularse");
    let correlations = profile
        .numeric_correlations
        .as_ref()
        .expect("debe calcular correlaciones para dos columnas numéricas");
    assert_eq!(correlations.sampled_row_count, 2);
    assert_eq!(correlations.pairs[0].sample_count, 2);
    assert_eq!(correlations.pairs[0].coefficient, Some(1.0));
}

#[test]
fn correlation_samples_do_not_alias_periodic_data_and_say_how_many_rows_they_cover() {
    // PROD-20: one row every n/m fell on the same phase of a period-4 series,
    // so both columns looked constant and the correlation vanished.
    let phase = (0..4_000_i64).map(|row| row % 4).collect::<Vec<_>>();
    let double = phase.iter().map(|value| value * 2).collect::<Vec<_>>();
    let frame = df!("fase" => phase, "doble" => double).unwrap();
    let profile = profile_dataset_with_sample_rows(&frame, 1_000).expect("perfil");
    let correlations = profile
        .numeric_correlations
        .as_ref()
        .expect("correlaciones");
    assert_eq!(correlations.sampled_row_count, 1_000);
    assert_eq!(correlations.row_count, Some(4_000));
    let coefficient = correlations.pairs[0].coefficient.expect("la muestra varía");
    assert!((coefficient - 1.0).abs() < 1e-9, "{coefficient}");

    // The same data gives the same sample.
    let again = profile_dataset_with_sample_rows(&frame, 1_000).expect("perfil");
    assert_eq!(again.numeric_correlations, profile.numeric_correlations);
}

#[test]
fn validates_numeric_correlation_sample_bounds() {
    assert_eq!(
        validate_numeric_correlation_sample_rows(MIN_NUMERIC_CORRELATION_SAMPLE_ROWS),
        Ok(MIN_NUMERIC_CORRELATION_SAMPLE_ROWS)
    );
    assert_eq!(
        validate_numeric_correlation_sample_rows(MAX_NUMERIC_CORRELATION_SAMPLE_ROWS),
        Ok(MAX_NUMERIC_CORRELATION_SAMPLE_ROWS)
    );
    assert!(validate_numeric_correlation_sample_rows(0).is_err());
    assert!(
        validate_numeric_correlation_sample_rows(MAX_NUMERIC_CORRELATION_SAMPLE_ROWS + 1).is_err()
    );
}

#[test]
fn profiles_bounded_categorical_groups_and_keeps_private_columns_out() {
    let path = temporary_csv(
        "segment,email,status\nA,ana@example.com,ok\nA,beatriz@example.com,ok\nA,carlos@example.com,ok\nB,diana@example.com,ok\nB,elena@example.com,ok\nC,francisco@example.com,ok\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let summaries = profile
        .categorical_group_summaries
        .as_ref()
        .expect("debe resumir una columna categórica no sensible");
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].column, "segment");
    assert_eq!(summaries[0].distinct_count, 3);
    assert_eq!(summaries[0].groups.len(), 2);
    assert_eq!(summaries[0].groups[0].label, "A");
    assert_eq!(summaries[0].groups[0].row_count, 3);
    assert!(!summaries[0].groups[0].is_other);
    assert_eq!(summaries[0].groups[1].label, "Resto");
    assert_eq!(summaries[0].groups[1].row_count, 3);
    assert!(summaries[0].groups[1].is_other);
    let serialized = serde_json::to_string(&profile).expect("el perfil debe serializar");
    assert!(!serialized.contains("ana@example.com"));
    assert!(!serialized.contains("francisco@example.com"));
}

#[test]
fn profiles_temporal_month_trend_with_empty_periods_and_bounded_payload() {
    let frame = DataFrame::new(
        5,
        vec![Series::new(
            "created_at".into(),
            [
                "2024-01-15",
                "2024-02-15",
                "2024-02-20",
                "2024-04-01",
                "2025-01-01",
            ],
        )
        .into_column()],
    )
    .expect("el frame temporal debe ser válido");

    let profile = profile_dataset(&frame).expect("el perfil temporal debe calcularse");
    let date_profile = profile
        .columns
        .iter()
        .find(|column| column.name == "created_at")
        .expect("debe incluir el perfil de la columna temporal");
    assert_eq!(date_profile.minimum.as_deref(), Some("2024-01-15"));
    assert_eq!(date_profile.maximum.as_deref(), Some("2025-01-01"));
    let summary = profile
        .temporal_series
        .as_ref()
        .and_then(|summaries| summaries.first())
        .expect("debe calcular una tendencia para una fecha sugerida");

    assert_eq!(summary.column, "created_at");
    assert_eq!(summary.granularity, "month");
    assert_eq!(summary.parsed_row_count, 5);
    assert_eq!(summary.unparsed_row_count, 0);
    assert!(!summary.truncated);
    assert_eq!(summary.periods.len(), 13);
    assert_eq!(summary.periods[0].period, "2024-01");
    assert_eq!(summary.periods[0].row_count, 1);
    assert_eq!(summary.periods[1].period, "2024-02");
    assert_eq!(summary.periods[1].row_count, 2);
    assert_eq!(summary.periods[2].period, "2024-03");
    assert_eq!(summary.periods[2].row_count, 0);
    assert_eq!(
        summary.periods.last().map(|period| period.period.as_str()),
        Some("2025-01")
    );
    assert_eq!(
        summary
            .periods
            .iter()
            .map(|period| period.row_count)
            .sum::<usize>(),
        5
    );
    assert!(serde_json::to_string(&profile)
        .expect("el perfil debe serializar")
        .contains("2024-02"));
}

#[test]
fn profiles_temporal_day_trend_keeps_empty_days_for_short_spans() {
    let frame = DataFrame::new(
        4,
        vec![Series::new(
            "created_at".into(),
            ["2024-04-01", "2024-04-03", "2024-04-03", "2024-04-05"],
        )
        .into_column()],
    )
    .expect("el frame temporal debe ser válido");

    let profile = profile_dataset(&frame).expect("el perfil temporal debe calcularse");
    let summary = profile
        .temporal_series
        .as_ref()
        .and_then(|summaries| summaries.first())
        .expect("debe calcular una tendencia diaria para un rango corto");

    assert_eq!(summary.granularity, "day");
    assert_eq!(summary.periods.len(), 5);
    assert_eq!(summary.periods[0].period, "2024-04-01");
    assert_eq!(summary.periods[0].row_count, 1);
    assert_eq!(summary.periods[1].period, "2024-04-02");
    assert_eq!(summary.periods[1].row_count, 0);
    assert_eq!(summary.periods[2].period, "2024-04-03");
    assert_eq!(summary.periods[2].row_count, 2);
    assert_eq!(summary.periods[4].period, "2024-04-05");
    assert_eq!(
        summary
            .periods
            .iter()
            .map(|period| period.row_count)
            .sum::<usize>(),
        4
    );
    assert!(summary
        .periods
        .iter()
        .all(|period| period.period.chars().count() == 10));
}

#[test]
fn profiles_ranges_for_native_date_and_datetime_columns() {
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
    let day = |year, month, day| {
        chrono::NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .signed_duration_since(epoch)
            .num_days() as i32
    };
    let millis = |value: &str| {
        chrono::DateTime::parse_from_rfc3339(value)
            .unwrap()
            .timestamp_millis()
    };
    let frame = DataFrame::new(
        3,
        vec![
            Series::new(
                "business_date".into(),
                [day(2024, 3, 1), day(2024, 1, 1), day(2024, 2, 1)],
            )
            .cast(&DataType::Date)
            .unwrap()
            .into_column(),
            Series::new(
                "updated_at".into(),
                [
                    millis("2024-03-01T16:45:00Z"),
                    millis("2024-01-01T08:15:00Z"),
                    millis("2024-02-01T12:30:00Z"),
                ],
            )
            .cast(&DataType::Datetime(TimeUnit::Milliseconds, None))
            .unwrap()
            .into_column(),
        ],
    )
    .expect("el frame debe incluir columnas temporales nativas");

    let profile = profile_dataset(&frame).expect("el perfil debe calcular límites temporales");
    let date = profile
        .columns
        .iter()
        .find(|column| column.name == "business_date")
        .expect("debe existir el perfil de fecha");
    let datetime = profile
        .columns
        .iter()
        .find(|column| column.name == "updated_at")
        .expect("debe existir el perfil de fecha y hora");

    assert_eq!(
        date.minimum,
        preview_value(frame.column("business_date").unwrap().get(1).unwrap())
    );
    assert_eq!(
        date.maximum,
        preview_value(frame.column("business_date").unwrap().get(0).unwrap())
    );
    assert_eq!(
        datetime.minimum,
        preview_value(frame.column("updated_at").unwrap().get(1).unwrap())
    );
    assert_eq!(
        datetime.maximum,
        preview_value(frame.column("updated_at").unwrap().get(0).unwrap())
    );
}

#[test]
fn profiles_temporal_year_trend_keeps_recent_periods_with_fixed_limit() {
    let dates = (1970..=2029)
        .map(|year| format!("{year}-01-01"))
        .collect::<Vec<_>>();
    let frame = DataFrame::new(
        dates.len(),
        vec![Series::new("created_at".into(), dates).into_column()],
    )
    .expect("el frame temporal debe ser válido");

    let profile = profile_dataset(&frame).expect("el perfil temporal debe calcularse");
    let summary = profile
        .temporal_series
        .as_ref()
        .and_then(|summaries| summaries.first())
        .expect("debe calcular una tendencia anual");

    assert_eq!(summary.granularity, "year");
    assert_eq!(summary.parsed_row_count, 60);
    assert!(summary.truncated);
    assert_eq!(summary.periods.len(), MAX_TEMPORAL_PERIODS);
    assert_eq!(summary.periods[0].period, "Periodos anteriores");
    assert_eq!(summary.periods[0].row_count, 13);
    assert_eq!(
        summary.periods.last().map(|period| period.period.as_str()),
        Some("2029")
    );
    assert_eq!(
        summary
            .periods
            .iter()
            .map(|period| period.row_count)
            .sum::<usize>(),
        60
    );
}

#[test]
fn aggregates_temporal_values_and_distinguishes_empty_periods_from_missing_metrics() {
    let frame = DataFrame::new(
        7,
        vec![
            Series::new(
                "created_at".into(),
                [
                    "2024-04-01",
                    "2024-04-01",
                    "2024-04-03",
                    "2024-04-03",
                    "not-a-date",
                    "2024-04-05",
                    "2024-04-07",
                ],
            )
            .into_column(),
            Series::new(
                "amount".into(),
                [
                    Some("0"),
                    None,
                    Some("4"),
                    Some("2"),
                    Some("100"),
                    Some("not-a-number"),
                    Some("6"),
                ],
            )
            .into_column(),
        ],
    )
    .expect("el frame de tendencia debe ser válido");

    let sum = temporal_aggregation_summary(
        &frame,
        "created_at",
        "amount",
        TemporalAggregationKind::Sum,
        false,
        &|| false,
    )
    .expect("la tendencia debe sumar valores numéricos, incluso si vienen como texto");
    let mean = temporal_aggregation_summary(
        &frame,
        "created_at",
        "amount",
        TemporalAggregationKind::Mean,
        false,
        &|| false,
    )
    .expect("la tendencia debe promediar valores numéricos");

    assert_eq!(sum.granularity, "day");
    assert_eq!(sum.parsed_row_count, 6);
    assert_eq!(sum.unparsed_row_count, 1);
    assert_eq!(sum.periods.len(), 7);
    assert_eq!(sum.periods[0].period, "2024-04-01");
    assert_eq!(sum.periods[0].row_count, 2);
    assert_eq!(sum.periods[0].value_count, 1);
    assert_eq!(sum.periods[0].value, Some(0.0));
    assert_eq!(sum.periods[1].period, "2024-04-02");
    assert_eq!(sum.periods[1].row_count, 0);
    assert_eq!(sum.periods[1].value_count, 0);
    assert_eq!(sum.periods[1].value, None);
    assert_eq!(sum.periods[2].row_count, 2);
    assert_eq!(sum.periods[2].value_count, 2);
    assert_eq!(sum.periods[2].value, Some(6.0));
    assert_eq!(sum.periods[4].period, "2024-04-05");
    assert_eq!(sum.periods[4].row_count, 1);
    assert_eq!(sum.periods[4].value_count, 0);
    assert_eq!(sum.periods[4].value, None);
    assert_eq!(sum.periods[6].value, Some(6.0));
    assert_eq!(mean.periods[0].value, Some(0.0));
    assert_eq!(mean.periods[2].value, Some(3.0));
    assert_eq!(mean.periods[4].value, None);
}

#[test]
fn source_temporal_aggregation_matches_materialized_csv_aggregation() {
    let path = temporary_csv(
        "created_at,amount\n2024-04-01,0\n2024-04-01,\n2024-04-03,4\n2024-04-03,2\nnot-a-date,100\n2024-04-05,not-a-number\n2024-04-07,6\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe poder materializarse");
    let (snapshot_directory, snapshot_path) =
        source_profile_snapshot(&path, test_source_format(&path))
            .expect("el CSV debe convertirse a Parquet");
    let row_count = parquet_row_count(&snapshot_path).expect("el snapshot debe contar sus filas");

    for aggregation in [TemporalAggregationKind::Sum, TemporalAggregationKind::Mean] {
        let materialized = temporal_aggregation_summary(
            &frame,
            "created_at",
            "amount",
            aggregation,
            false,
            &|| false,
        )
        .expect("la agregación materializada debe calcularse");
        let source_backed = source_temporal_aggregation_summary(
            &snapshot_path,
            row_count,
            "created_at",
            "amount",
            aggregation,
            false,
            &|| false,
        )
        .expect("la agregación source-backed debe recorrer el snapshot");
        assert_eq!(source_backed, materialized);
    }

    drop(snapshot_directory);
}

#[test]
fn temporal_projection_snapshot_preserves_quoted_column_order_and_aggregation() {
    let path = temporary_csv(
        "\"fecha \"\"pedido\"\"\",amount,unused\n2024-04-01,0,a\n2024-04-03,4,b\n2024-04-03,2,c\n2024-04-05,,d\n",
    );
    let date_column = "fecha \"pedido\"";
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                date_column.into(),
                ["2024-04-01", "2024-04-03", "2024-04-03", "2024-04-05"],
            )
            .into_column(),
            Series::new("amount".into(), [Some(0_i64), Some(4), Some(2), None]).into_column(),
        ],
    )
    .expect("el frame materializado debe conservar los nombres de columna");
    let (projection_directory, projection_path) = source_temporal_projection_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        date_column,
        "amount",
        || false,
    )
    .expect("el snapshot debe proyectar las columnas elegidas con escape SQL seguro");
    let projected_frame =
        read_parquet_frame(&projection_path).expect("el Parquet proyectado debe poder leerse");
    let projected_columns = projected_frame
        .get_column_names()
        .iter()
        .map(|name| name.as_str())
        .collect::<Vec<_>>();

    assert_eq!(projected_columns, vec![date_column, "amount"]);
    assert_eq!(projected_frame.height(), 4);
    assert!(projected_frame.column("unused").is_err());
    let row_count =
        parquet_row_count(&projection_path).expect("el snapshot proyectado debe contar sus filas");

    for aggregation in [TemporalAggregationKind::Sum, TemporalAggregationKind::Mean] {
        let materialized = temporal_aggregation_summary(
            &frame,
            date_column,
            "amount",
            aggregation,
            false,
            &|| false,
        )
        .expect("la agregación materializada debe calcularse");
        let source_backed = source_temporal_aggregation_summary(
            &projection_path,
            row_count,
            date_column,
            "amount",
            aggregation,
            false,
            &|| false,
        )
        .expect("la tendencia debe calcularse desde el Parquet proyectado");
        assert_eq!(source_backed, materialized);
    }

    drop(projection_directory);
}

#[test]
fn temporal_projection_of_a_headerless_source_backed_csv_uses_the_generated_names() {
    let path = temporary_delimited(
        "csv",
        "2024-01-01,5
2024-01-03,7
",
    );
    let (schema, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin tratar la primera fila como encabezado");
    assert_eq!(row_count, 2);
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "headerless.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let (source_path, source_format) = current_duckdb_file_source(&dataset)
        .expect("el CSV sin encabezados debe quedar disponible para DuckDB");

    let (directory, snapshot) = source_temporal_projection_snapshot(
        &source_path,
        source_format,
        "column_1",
        "column_2",
        || false,
    )
    .expect("la proyección debe leer las columnas generadas");
    let series = source_temporal_aggregation_summary(
        &snapshot,
        row_count,
        "column_1",
        "column_2",
        TemporalAggregationKind::Sum,
        false,
        &|| false,
    )
    .expect("la tendencia debe calcularse sobre las dos filas de datos");
    drop(directory);
    assert_eq!(series.parsed_row_count, 2);
    assert_eq!(series.unparsed_row_count, 0);
}

#[test]
fn temporal_truncation_uses_a_weighted_mean_for_previous_periods() {
    let mut dates = vec!["1970-01-01".to_owned(), "1970-06-01".to_owned()];
    let mut amounts = vec![Some(0_i64), Some(10_i64)];
    for year in 1971..=2029 {
        dates.push(format!("{year}-01-01"));
        amounts.push(Some(0_i64));
    }
    let frame = DataFrame::new(
        dates.len(),
        vec![
            Series::new("created_at".into(), dates).into_column(),
            Series::new("amount".into(), amounts).into_column(),
        ],
    )
    .expect("el frame anual debe ser válido");

    let summary = temporal_aggregation_summary(
        &frame,
        "created_at",
        "amount",
        TemporalAggregationKind::Mean,
        false,
        &|| false,
    )
    .expect("la tendencia anual debe calcularse");

    assert_eq!(summary.granularity, "year");
    assert!(summary.truncated);
    assert_eq!(summary.periods.len(), MAX_TEMPORAL_PERIODS);
    assert_eq!(summary.periods[0].period, "Periodos anteriores");
    assert_eq!(summary.periods[0].row_count, 14);
    assert_eq!(summary.periods[0].value_count, 14);
    assert!((summary.periods[0].value.unwrap() - (10.0 / 14.0)).abs() < f64::EPSILON);
    assert_eq!(summary.periods[1].period, "1983");
    assert_eq!(summary.periods.last().unwrap().period, "2029");
}

#[test]
fn temporal_monthly_aggregation_merges_daily_values_in_date_order() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "created_at".into(),
                ["2024-01-01", "2024-01-02", "2024-01-03", "2024-06-01"],
            )
            .into_column(),
            Series::new("amount".into(), [1.0e308_f64, -1.0e308, 1.0e308, 0.0]).into_column(),
        ],
    )
    .expect("el frame con valores extremos debe ser válido");

    for _ in 0..32 {
        let summary = temporal_aggregation_summary(
            &frame,
            "created_at",
            "amount",
            TemporalAggregationKind::Sum,
            false,
            &|| false,
        )
        .expect("la suma mensual debe ser estable ante el orden del HashMap");

        assert_eq!(summary.granularity, "month");
        assert_eq!(summary.periods[0].period, "2024-01");
        assert_eq!(summary.periods[0].value, Some(1.0e308));
    }
}

#[test]
fn empty_numeric_dataset_does_not_attempt_to_sample_correlations() {
    let frame = DataFrame::new(
        0,
        vec![
            Series::new("first".into(), Vec::<i64>::new()).into_column(),
            Series::new("second".into(), Vec::<i64>::new()).into_column(),
        ],
    )
    .expect("el frame vacío debe ser válido");

    let profile = profile_dataset(&frame).expect("el perfil vacío debe calcularse");

    assert_eq!(profile.row_count, 0);
    assert_eq!(profile.numeric_correlations, None);
}

#[test]
fn reports_profile_progress_per_column() {
    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let mut updates = Vec::new();

    profile_dataset_with_progress(
        &frame,
        |stage, percent| {
            updates.push((stage, percent));
        },
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil debe calcularse");

    assert_eq!(updates.first(), Some(&("Detectando filas duplicadas", 10)));
    assert_eq!(updates.last(), Some(&("Analizando columnas", 100)));
    assert!(updates
        .iter()
        .any(|(stage, _)| *stage == "Contando valores únicos"));
    assert!(updates
        .iter()
        .any(|(stage, _)| *stage == "Calculando estadísticas numéricas"));
    assert!(updates.windows(2).all(|pair| pair[0].1 <= pair[1].1));
}

#[test]
fn stops_profile_at_a_cooperative_cancellation_point() {
    use std::sync::atomic::AtomicUsize;

    let path = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let checks = AtomicUsize::new(0);

    let error = profile_dataset_with_progress(
        &frame,
        |_, _| {},
        || {
            let count = checks.fetch_add(1, Ordering::SeqCst) + 1;
            count >= 2
        },
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect_err("el perfil debe detenerse al cancelar");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    // Duplicate rows and columns run side by side (REN-01): the other thread
    // may pass a check point before it sees the cancellation.
    assert!(checks.load(Ordering::SeqCst) >= 2);
}

#[test]
fn invalidates_only_the_requested_operation_generation() {
    let state = DatasetState::default();
    let load_generation = state
        .begin_load()
        .expect("la generación de carga debe poder iniciarse");
    let profile_generation = state.begin_profile();
    let temporal_generation = state.begin_temporal();
    let export_generation = state.begin_export();
    let query_generation = state.begin_query();
    let prepare_generation = state.begin_prepare();
    state
        .cancel("profile")
        .expect("el perfil debe poder cancelarse");
    state
        .cancel("temporal")
        .expect("la tendencia temporal debe poder cancelarse");
    state
        .cancel("query")
        .expect("la consulta debe poder cancelarse");
    state
        .cancel("prepare")
        .expect("la preparación debe poder cancelarse");

    assert!(!state.load_was_cancelled(load_generation));
    assert!(state.profile_was_cancelled(profile_generation));
    assert!(state.temporal_was_cancelled(temporal_generation));
    assert!(!state.export_was_cancelled(export_generation));
    assert!(state.query_was_cancelled(query_generation));
    assert!(state.prepare_was_cancelled(prepare_generation));
    assert!(state.cancel("unknown").is_err());
}

#[test]
fn queues_and_consumes_a_native_drop_path_once() {
    let state = DatasetState::default();
    let path = PathBuf::from("C:/datos/ventas.csv");

    state.queue_dropped_path(path.clone());
    assert_eq!(
        state
            .take_dropped_path()
            .expect("la cola debe estar disponible"),
        Some(path)
    );
    assert_eq!(
        state
            .take_dropped_path()
            .expect("la cola debe quedar vacía"),
        None
    );
}

#[test]
fn exports_csv_by_atomically_replacing_the_destination() {
    let source = temporary_csv("city,temperature\nSanto Domingo,30\nSantiago,28\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("resultado.csv");
    fs::write(&destination, "contenido anterior").expect("se debe preparar el destino");
    let mut updates = Vec::new();

    let result = export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Csv,
        |stage, percent| updates.push((stage, percent)),
        || false,
    )
    .expect("el CSV debe exportarse");

    let exported = fs::read_to_string(&destination).expect("se debe leer la exportación");
    assert!(exported.starts_with("city,temperature"));
    assert!(exported.contains("Santo Domingo,30"));
    assert_eq!(result.file_name, "resultado.csv");
    assert_eq!(result.format, "CSV");
    assert_eq!(updates.last(), Some(&("Exportación lista", 100)));
}

#[test]
fn csv_export_keeps_signed_numbers_stored_as_text() {
    // RV18 / FUN-04: CSV loads keep columns as text, so negatives such as
    // returns must not gain an apostrophe; signed expressions still do.
    let numbers = [
        "-1",
        "-11062.06",
        "+3",
        "-0,5",
        "-1.5e3",
        "+.25",
        "-",
        "-1.234,56",
        "+34 600 000 000",
    ];
    let formulas = ["-2+3", "+1+1", "+cmd", "@ana", "+1-800-555", "-1-", "--1"];
    let values = numbers
        .iter()
        .chain(formulas.iter())
        .copied()
        .map(Some)
        .collect::<Vec<_>>();
    let frame = DataFrame::new(
        values.len(),
        vec![Series::new("quantity".into(), values).into_column()],
    )
    .unwrap();

    let csv = frame_for_export(&frame, ExportFormat::Csv).expect("CSV debe protegerse");
    let exported = csv
        .column("quantity")
        .unwrap()
        .str()
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    for (index, value) in numbers.iter().enumerate() {
        assert_eq!(exported[index], Some(*value), "un número no es una fórmula");
    }
    for (offset, value) in formulas.iter().enumerate() {
        assert_eq!(
            exported[numbers.len() + offset],
            Some(format!("'{value}").as_str())
        );
    }
}

#[test]
fn csv_export_neutralizes_spreadsheet_formulas_and_parquet_preserves_values() {
    let dangerous = [
        "=SUM(A1:A2)",
        "+cmd",
        "-2+3",
        "@SUM(A1:A2)",
        "\tformula",
        "\rformula",
        "\nformula",
    ];
    let benign = ["text", "123", "  =not-a-prefix", "'already-text"];
    let values = dangerous
        .iter()
        .chain(benign.iter())
        .copied()
        .map(Some)
        .chain(std::iter::once(None))
        .collect::<Vec<_>>();
    let mut numbers = (0_i64..)
        .take(dangerous.len() + benign.len() + 1)
        .collect::<Vec<_>>();
    numbers[0] = -12;
    let frame = DataFrame::new(
        values.len(),
        vec![
            Series::new("text".into(), values).into_column(),
            Series::new("number".into(), numbers).into_column(),
        ],
    )
    .unwrap();

    let csv = frame_for_export(&frame, ExportFormat::Csv).expect("CSV debe protegerse");
    let exported_text = csv
        .column("text")
        .unwrap()
        .str()
        .unwrap()
        .iter()
        .collect::<Vec<_>>();
    for (index, value) in dangerous.iter().enumerate() {
        assert_eq!(exported_text[index], Some(format!("'{value}").as_str()));
    }
    for (offset, value) in benign.iter().enumerate() {
        assert_eq!(exported_text[dangerous.len() + offset], Some(*value));
    }
    assert_eq!(exported_text.last(), Some(&None));
    assert_eq!(
        csv.column("number").unwrap(),
        frame.column("number").unwrap()
    );
    assert_eq!(
        csv.column("number").unwrap().i64().unwrap().get(0),
        Some(-12)
    );

    let parquet = frame_for_export(&frame, ExportFormat::Parquet)
        .expect("Parquet debe conservar los valores originales");
    assert!(parquet.equals_missing(&frame));
}

#[test]
fn exports_a_valid_parquet_file() {
    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("resultado.parquet");

    export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Parquet,
        |_, _| {},
        || false,
    )
    .expect("Parquet debe exportarse");

    let bytes = fs::read(destination).expect("se debe leer Parquet");
    assert!(bytes.starts_with(b"PAR1"));
    assert!(bytes.ends_with(b"PAR1"));
}

#[test]
fn exports_a_valid_json_array() {
    let source = temporary_csv("city,value\nSanto Domingo,30\nSantiago,28\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("resultado.json");

    export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Json,
        |_, _| {},
        || false,
    )
    .expect("JSON debe exportarse");

    let value: JsonValue = serde_json::from_slice(&fs::read(&destination).unwrap())
        .expect("la salida debe ser JSON válido");
    let rows = value.as_array().expect("la salida debe ser un arreglo");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["city"], "Santo Domingo");
    assert_eq!(rows[1]["city"], "Santiago");
}

#[test]
fn exports_a_portable_sql_script_with_escaped_values_and_nulls() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("name".into(), &["O'Brien", "Ana"]).into_column(),
            Series::new("total".into(), &[Some(10_i64), None]).into_column(),
            Series::new("active".into(), &[true, false]).into_column(),
        ],
    )
    .expect("el frame tipado debe ser válido");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("resultado.sql");

    export_frame_atomic(&frame, &destination, ExportFormat::Sql, |_, _| {}, || false)
        .expect("SQL debe exportarse");

    let script = fs::read_to_string(&destination).expect("se debe leer SQL");
    assert!(script.contains("CREATE TABLE \"dataset\""));
    assert!(script.contains("\"name\" TEXT"));
    assert!(script.contains("\"total\" BIGINT"));
    assert!(script.contains("'O''Brien'"));
    assert!(script.contains("NULL"));
    assert!(script.contains("TRUE"));
    assert!(script.contains("BEGIN TRANSACTION;"));
    assert!(script.contains("COMMIT;"));
}

#[test]
fn xlsx_export_replaces_control_characters_that_xml_forbids() {
    // RV19 / FUN-05: \x01 or \x0B copied from other systems made the sheet
    // invalid XML, and Excel refused to open the delivered file.
    let frame =
        df!["texto" => &["con\u{1}control", "tab\u{b}vertical", "normal\tcon tab"]].unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("control.xlsx");
    let result = export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Excel,
        |_, _| {},
        || false,
    )
    .expect("Excel debe publicarse");
    assert_eq!(
        result.replaced_control_cell_count, 2,
        "el resultado dice cuántas celdas cambiaron; el tabulador no cuenta"
    );

    let mut archive = ZipArchive::new(fs::File::open(&destination).unwrap()).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(
        !sheet
            .chars()
            .any(|character| character < ' ' && !matches!(character, '\t' | '\n' | '\r')),
        "la hoja no puede contener caracteres prohibidos en XML 1.0"
    );
    assert!(sheet.contains("con\u{FFFD}control"));
    assert!(
        sheet.contains("normal\tcon tab"),
        "el tabulador es válido y se conserva"
    );
}

#[test]
fn title_rows_above_a_sheet_table_are_skipped_and_reported() {
    // PROD-19: «Informe de ventas» in A1 became the only column name and the
    // real headers a data row.
    let cell = |reference: &str, value: &str| {
        format!(r#"<c r="{reference}" t="inlineStr"><is><t>{value}</t></is></c>"#)
    };
    let worksheet = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:C6"/><sheetData><row r="1">{}</row><row r="2">{}</row><row r="4">{}{}{}</row><row r="5">{}<c r="B5"><v>10</v></c>{}</row><row r="6">{}<c r="C6"><v>2.5</v></c></row></sheetData></worksheet>"#,
        cell("A1", "Informe de ventas"),
        cell("A2", "Generado el 1 de octubre"),
        cell("A4", "zona"),
        cell("B4", "unidades"),
        cell("C4", "precio"),
        cell("A5", "Norte"),
        cell("C5", "1.5"),
        cell("A6", "Sur"),
    );
    let path = temporary_xlsx_with_worksheet(&worksheet);
    let frame = load_spreadsheet_sheet(&path, "dataset", SpreadsheetHeaderMode::FirstRow)
        .expect("la hoja debe cargar");
    let names = frame
        .get_column_names()
        .iter()
        .map(|name| name.to_string())
        .collect::<Vec<_>>();
    assert_eq!(names, ["zona", "unidades", "precio"]);
    assert_eq!(frame.height(), 2);
    assert_eq!(
        spreadsheet_io::spreadsheet_title_row_count(
            &path,
            "dataset",
            SpreadsheetHeaderMode::FirstRow,
            || false
        )
        .unwrap(),
        3
    );
    // «Generar encabezados» still reads every row as data.
    let generated = load_spreadsheet_sheet(&path, "dataset", SpreadsheetHeaderMode::Generated)
        .expect("la hoja debe cargar");
    assert_eq!(generated.height(), 6);

    // The in-memory range path (XLS, ODS) skips them the same way.
    let mut range = Range::<Data>::new((0, 0), (4, 2));
    range.set_value((0, 0), Data::String("Informe".to_owned()));
    for (column, name) in ["zona", "unidades", "precio"].iter().enumerate() {
        range.set_value((2, column as u32), Data::String((*name).to_owned()));
    }
    range.set_value((3, 0), Data::String("Norte".to_owned()));
    range.set_value((4, 0), Data::String("Sur".to_owned()));
    let frame = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::FirstRow).unwrap();
    assert_eq!(frame.get_column_names()[0].as_str(), "zona");
    assert_eq!(frame.height(), 2);

    // A table whose first row is its header is left alone, even if some of
    // the header cells are empty.
    let mut plain = Range::<Data>::new((0, 0), (1, 3));
    plain.set_value((0, 0), Data::String("id".to_owned()));
    plain.set_value((0, 3), Data::String("total".to_owned()));
    for column in 0..4 {
        plain.set_value((1, column), Data::Int(i64::from(column)));
    }
    let frame = spreadsheet_range_to_frame(&plain, SpreadsheetHeaderMode::FirstRow).unwrap();
    assert_eq!(frame.get_column_names()[0].as_str(), "id");
    assert_eq!(frame.height(), 1);
}

#[test]
fn workbook_inspection_reports_hidden_sheets_and_merged_cells() {
    // PROD-19: hidden sheets were listed like any other and merged cells came
    // back empty except the first, without a word.
    const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/worksheets/sheet2.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
    const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
    const WORKBOOK: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="oculta" sheetId="1" state="hidden" r:id="rId1"/><sheet name="datos" sheetId="2" r:id="rId2"/></sheets></workbook>"#;
    const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/></Relationships>"#;
    const HIDDEN: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>auxiliar</t></is></c></row></sheetData></worksheet>"#;
    const DATA: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Informe de ventas</t></is></c></row><row r="2"><c r="A2" t="inlineStr"><is><t>zona</t></is></c><c r="B2" t="inlineStr"><is><t>importe</t></is></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Norte</t></is></c><c r="B3"><v>10</v></c></row></sheetData><mergeCells count="2"><mergeCell ref="A1:B1"/><mergeCell ref="A3:A4"/></mergeCells></worksheet>"#;

    let path = temporary_delimited_bytes("xlsx", b"");
    let mut archive = ::zip::ZipWriter::new(File::create(&path).unwrap());
    let options = ::zip::write::SimpleFileOptions::default();
    for (name, contents) in [
        ("[Content_Types].xml", CONTENT_TYPES),
        ("_rels/.rels", ROOT_RELS),
        ("xl/workbook.xml", WORKBOOK),
        ("xl/_rels/workbook.xml.rels", WORKBOOK_RELS),
        ("xl/worksheets/sheet1.xml", HIDDEN),
        ("xl/worksheets/sheet2.xml", DATA),
    ] {
        archive.start_file(name, options).unwrap();
        archive.write_all(contents.as_bytes()).unwrap();
    }
    archive.finish().unwrap();

    let sheets = spreadsheet_io::inspect_workbook_details(&path).expect("libro");
    assert_eq!(
        sheets
            .iter()
            .map(|sheet| (sheet.name.as_str(), sheet.hidden, sheet.merged_cell_count))
            .collect::<Vec<_>>(),
        [("oculta", true, 0), ("datos", false, 2)]
    );
}

#[test]
fn xlsx_export_writes_dates_as_excel_dates() {
    // PROD-18: dates went as text, so Excel could not sort or filter them.
    let dates = Series::new("fecha".into(), [Some(19_753_i32), Some(-25_568), None])
        .cast(&DataType::Date)
        .unwrap();
    let moments = Series::new(
        "momento".into(),
        [Some(1_706_702_400_000_i64), None, Some(0)],
    )
    .cast(&DataType::Datetime(TimeUnit::Milliseconds, None))
    .unwrap();
    let frame = DataFrame::new(3, vec![dates.into_column(), moments.into_column()]).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("fechas.xlsx");
    export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Excel,
        |_, _| {},
        || false,
    )
    .expect("Excel debe publicarse");

    let mut archive = ZipArchive::new(fs::File::open(&destination).unwrap()).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    let mut styles = String::new();
    archive
        .by_name("xl/styles.xml")
        .unwrap()
        .read_to_string(&mut styles)
        .unwrap();
    // 2024-01-31 is serial 45322 in Excel's 1900 date system.
    assert!(
        sheet.contains(r#"<c r="A2" s="1" t="n"><v>45322</v></c>"#),
        "{sheet}"
    );
    assert!(
        sheet.contains(r#"<c r="B2" s="2" t="n"><v>45322.5</v></c>"#),
        "{sheet}"
    );
    assert!(
        sheet.contains(r#"<c r="B4" s="2" t="n"><v>25569</v></c>"#),
        "{sheet}"
    );
    // Before 1900-03-01 Excel's serials are off by one day: kept as text.
    assert!(sheet.contains("1899-12-31"), "{sheet}");
    assert!(styles.contains(r#"<xf numFmtId="14""#), "{styles}");
    assert!(styles.contains(r#"<xf numFmtId="22""#), "{styles}");
    // Loaded back, the dates still read as the same days.
    let loaded = load_spreadsheet_sheet(&destination, "dataset", SpreadsheetHeaderMode::FirstRow)
        .expect("el XLSX exportado carga");
    let first = loaded.column("fecha").unwrap().get(0).unwrap().to_string();
    assert!(first.contains("2024-01-31"), "{first}");

    assert_eq!(
        export_io::xlsx_source_cell(0, 1, &DataType::Date, Some("2024-01-31")).unwrap(),
        r#"<c r="A2" s="1" t="n"><v>45322</v></c>"#
    );
    assert_eq!(
        export_io::xlsx_source_cell(
            1,
            1,
            &DataType::Datetime(TimeUnit::Microseconds, None),
            Some("2024-01-31 12:00:00")
        )
        .unwrap(),
        r#"<c r="B2" s="2" t="n"><v>45322.5</v></c>"#
    );
}

#[test]
fn xlsx_export_rejects_more_rows_than_one_sheet_holds() {
    let rows = 1_048_576_usize;
    let frame = DataFrame::new(
        rows,
        vec![Series::new("valor".into(), vec![1_i8; rows]).into_column()],
    )
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("grande.xlsx");
    let error = export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Excel,
        |_, _| {},
        || false,
    )
    .expect_err("Excel admite 1.048.575 filas de datos");
    assert!(error.contains("1.048.575"), "{error}");
    assert!(error.contains("CSV"), "{error}");
    assert!(
        !destination.exists(),
        "no se publica un libro que Excel no abre"
    );
}

#[test]
fn xlsx_export_rejects_cells_longer_than_excel_allows() {
    let long = "y".repeat(32_768);
    let frame = df!["texto" => &["corto", long.as_str()]].unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("larga.xlsx");
    let error = export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Excel,
        |_, _| {},
        || false,
    )
    .expect_err("Excel admite 32.767 caracteres por celda");
    assert!(error.contains("A3"), "nombra la celda: {error}");
    assert!(error.contains("32.767"), "{error}");
    assert!(!destination.exists());
}

#[test]
fn exports_a_real_xlsx_with_safe_inline_strings() {
    let frame = df![
        "name" => &["A&B", "=SUM(A1:A2)"],
        "count" => &[1_i64, 2_i64]
    ]
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("resultado.xlsx");
    export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Excel,
        |_, _| {},
        || false,
    )
    .expect("Excel debe publicarse");

    let bytes = fs::read(&destination).unwrap();
    assert_eq!(&bytes[..2], b"PK");
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(sheet.contains("A&amp;B"));
    assert!(sheet.contains("=SUM(A1:A2)"));
    assert!(sheet.contains("t=\"inlineStr\""));
    let mut workbook = open_workbook_auto(&destination).expect("Excel debe poder reabrirse");
    let range = workbook
        .worksheet_range("dataset")
        .expect("la hoja dataset debe existir");
    assert_eq!(
        range.get((0, 0)).map(ToString::to_string).as_deref(),
        Some("name")
    );
    assert_eq!(
        range.get((1, 0)).map(ToString::to_string).as_deref(),
        Some("A&B")
    );
}

#[test]
fn exports_a_typed_sqlite_database_atomically() {
    let frame = df![
        "name" => &[Some("Santo Domingo"), None],
        "count" => &[Some(2_i64), Some(3_i64)]
    ]
    .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("resultado.sqlite");
    export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Sqlite,
        |_, _| {},
        || false,
    )
    .expect("SQLite debe publicarse");

    let connection = Connection::open(&destination).unwrap();
    let count: i64 = connection
        .query_row("SELECT COUNT(*) FROM dataset", [], |row| row.get(0))
        .unwrap();
    let nullable: Option<String> = connection
        .query_row("SELECT name FROM dataset WHERE count = 3", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(nullable, None);
}

#[test]
fn exports_bundle_with_dataset_dictionary_quality_and_manifest_hashes() {
    let frame = df![
        "email" => &[Some("ana@example.com"), None],
        "count" => &[Some(2_i64), Some(3_i64)]
    ]
    .unwrap();
    let validation = QualityValidationResult {
        passed: true,
        row_count: 2,
        total_rules: 0,
        failed_rules: 0,
        rules: Vec::new(),
    };
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("resultado.zip");

    export_frame_atomic_with_privacy_and_quality(
        &frame,
        &destination,
        ExportFormat::Bundle,
        PrivacyMode::Mask,
        Some(&validation),
        |_, _| {},
        || false,
    )
    .expect("el bundle debe publicarse");

    let bytes = fs::read(&destination).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for name in [
        "dataset.csv",
        "dictionary.json",
        "quality-report.json",
        "manifest.json",
    ] {
        assert!(archive.by_name(name).is_ok(), "falta {name} en el bundle");
    }
    let mut manifest = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest)
        .unwrap();
    let manifest: JsonValue = serde_json::from_str(&manifest).unwrap();
    assert_eq!(manifest["format"], "columnia-bundle");
    assert_eq!(manifest["datasetFile"], "dataset.csv");
    assert_eq!(manifest["rowCount"], 2);
    assert_eq!(manifest["columnCount"], 2);
    assert!(manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| file["path"] == "quality-report.json"));
    let mut dataset = String::new();
    archive
        .by_name("dataset.csv")
        .unwrap()
        .read_to_string(&mut dataset)
        .unwrap();
    assert!(dataset.contains("[REDACTED]"));
    assert!(!dataset.contains("ana@example.com"));
}

#[test]
fn exports_validated_recipe_with_manifest_reference_and_hash() {
    let frame = df!["amount" => &[Some(2_i64), Some(3_i64)]].unwrap();
    let recipe = complete_stored_recipe();
    let directory = tempfile::tempdir().unwrap();
    let destination = directory.path().join("resultado-con-receta.zip");

    export_frame_atomic_with_privacy_and_quality_and_recipe(
        &frame,
        &destination,
        ExportFormat::Bundle,
        PrivacyMode::None,
        None,
        Some(&recipe),
        None,
        |_, _| {},
        || false,
    )
    .expect("el bundle debe incluir la receta válida");

    let bytes = fs::read(&destination).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut recipe_json = String::new();
    archive
        .by_name("recipe.json")
        .expect("falta recipe.json en el bundle")
        .read_to_string(&mut recipe_json)
        .unwrap();
    let recipe_value: JsonValue = serde_json::from_str(&recipe_json).unwrap();
    assert_eq!(recipe_value["name"], "Limpieza completa");
    assert_eq!(recipe_value["version"], RECIPE_FILE_VERSION);

    let mut manifest_json = String::new();
    archive
        .by_name("manifest.json")
        .unwrap()
        .read_to_string(&mut manifest_json)
        .unwrap();
    let manifest: JsonValue = serde_json::from_str(&manifest_json).unwrap();
    assert_eq!(manifest["recipeFile"], "recipe.json");
    let expected_hash = hex::encode(Sha256::digest(recipe_json.as_bytes()));
    assert!(manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|file| file["path"] == "recipe.json" && file["sha256"] == expected_hash));
}

#[test]
fn privacy_modes_mask_or_hash_detect_all_detected_columns_without_values() {
    let frame = df![
        "email" => &["ana@example.com"],
        "city" => &["Santo Domingo"],
        "identifier" => &[42_i64]
    ]
    .unwrap();

    let (masked, protected_columns) = privacy_safe_frame(&frame, PrivacyMode::Mask).unwrap();
    assert_eq!(protected_columns, vec!["email", "identifier"]);
    assert_eq!(
        masked.column("email").unwrap().str().unwrap().get(0),
        Some("[REDACTED]")
    );
    assert_eq!(
        masked.column("city").unwrap().str().unwrap().get(0),
        Some("Santo Domingo")
    );
    assert_eq!(
        masked.column("identifier").unwrap().str().unwrap().get(0),
        Some("[REDACTED]")
    );

    let (hashed, _) = privacy_safe_frame(&frame, PrivacyMode::Hash).unwrap();
    let hashed_value = hashed
        .column("email")
        .unwrap()
        .str()
        .unwrap()
        .get(0)
        .unwrap();
    assert_eq!(hashed_value.len(), 64);
    assert_ne!(hashed_value, "ana@example.com");
    let (unprotected, protected_columns) = privacy_safe_frame(&frame, PrivacyMode::None).unwrap();
    assert_eq!(unprotected, frame);
    assert!(protected_columns.is_empty());
}

#[test]
fn privacy_modes_protect_final_csv_artifact_and_preserve_source_bytes() {
    export_io::TEST_PRIVACY_SALT.with(|salt| *salt.borrow_mut() = Some("sal".to_owned()));
    let source = temporary_csv("email,identifier,city\nana@example.com,42,Santo Domingo\n");
    let original_source = fs::read(&source).expect("la fuente original debe poder leerse");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    assert_eq!(
        frame.column("email").unwrap().str().unwrap().get(0),
        Some("ana@example.com"),
        "el valor sintético debe conservarse exactamente al cargarse",
    );
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let masked_path = directory.path().join("masked.csv");
    let masked_result = export_frame_atomic_with_privacy_and_quality(
        &frame,
        &masked_path,
        ExportFormat::Csv,
        PrivacyMode::Mask,
        None,
        |_, _| {},
        || false,
    )
    .expect("la exportación CSV enmascarada debe funcionar");
    let masked = fs::read_to_string(&masked_path).expect("el CSV enmascarado debe leerse");
    assert_eq!(masked_result.protected_columns, vec!["email", "identifier"]);
    assert!(masked.contains("[REDACTED]"));
    assert!(masked.contains("Santo Domingo"));
    assert!(!masked.contains("ana@example.com"));
    assert!(!masked.contains(",42,"));

    let hashed_path = directory.path().join("hashed.csv");
    let hashed_result = export_frame_atomic_with_privacy_and_quality(
        &frame,
        &hashed_path,
        ExportFormat::Csv,
        PrivacyMode::Hash,
        None,
        |_, _| {},
        || false,
    )
    .expect("la exportación CSV con hash debe funcionar");
    let hashed = fs::read_to_string(&hashed_path).expect("el CSV con hash debe leerse");
    let email_hash = export_io::salted_privacy_hash("sal", "ana@example.com");
    let identifier_hash = export_io::salted_privacy_hash("sal", "42");
    assert_eq!(hashed_result.protected_columns, vec!["email", "identifier"]);
    assert!(hashed.contains(&email_hash));
    assert!(hashed.contains(&identifier_hash));
    assert!(hashed.contains("Santo Domingo"));
    assert!(!hashed.contains("ana@example.com"));
    assert!(!hashed.contains(",42,"));

    assert_eq!(
        fs::read(&source).expect("la fuente debe seguir disponible"),
        original_source,
        "enmascarar y exportar no debe modificar ni un byte de la fuente",
    );
}

#[test]
fn eager_and_source_backed_privacy_hashes_match_for_typed_values() {
    export_io::TEST_PRIVACY_SALT.with(|salt| *salt.borrow_mut() = Some("sal".to_owned()));
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let source = directory.path().join("typed-source.parquet");
    let snapshot = directory.path().join("typed-hash.parquet");
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("email".into(), [Some(1.25_f64), Some(-0.0), None]).into_column(),
            Series::new("address".into(), [Some(1_i32), Some(-1), None])
                .cast(&DataType::Date)
                .unwrap()
                .into_column(),
            Series::new(
                "phone".into(),
                [Some(1_767_139_200_000_i64), Some(-1), None],
            )
            .cast(&DataType::Datetime(TimeUnit::Milliseconds, None))
            .unwrap()
            .into_column(),
            Series::new("identifier".into(), [Some(42_i64), None, Some(7)]).into_column(),
            Series::new("city".into(), ["Santo Domingo", "Santiago", "La Vega"]).into_column(),
        ],
    )
    .expect("se debe crear el fixture con tipos mixtos");
    let (eager, protected_columns) = privacy_safe_frame(&frame, PrivacyMode::Hash)
        .expect("el modo Hash debe procesar el fixture tipado");
    let mut parquet_frame = frame.clone();
    ParquetWriter::new(File::create(&source).expect("se debe crear el Parquet de entrada"))
        .finish(&mut parquet_frame)
        .expect("se debe escribir el Parquet de entrada");
    source_backed_privacy_snapshot(
        &source,
        fs::metadata(&source)
            .expect("el Parquet source-backed debe existir")
            .len(),
        test_source_format(&source),
        &snapshot,
        PrivacyMode::Hash,
        || false,
    )
    .expect("el flujo source-backed debe producir el snapshot con hash");
    let source_backed = read_parquet_frame(&snapshot).expect("el snapshot con hash debe abrir");

    assert_eq!(
        protected_columns,
        vec!["email", "address", "phone", "identifier"]
    );
    for name in protected_columns {
        let eager_values = eager
            .column(&name)
            .unwrap()
            .str()
            .unwrap()
            .iter()
            .map(|value| value.map(str::to_owned))
            .collect::<Vec<_>>();
        let source_backed_values = source_backed
            .column(&name)
            .unwrap()
            .str()
            .unwrap()
            .iter()
            .map(|value| value.map(str::to_owned))
            .collect::<Vec<_>>();
        assert_eq!(eager_values, source_backed_values, "columna {name}");
    }
}

#[test]
fn source_backed_privacy_snapshot_masks_and_hashes_without_materializing_rows() {
    export_io::TEST_PRIVACY_SALT.with(|salt| *salt.borrow_mut() = Some("sal".to_owned()));
    let source =
        temporary_csv("email,identifier,city\nana@example.com,42,Santo Domingo\n,7,Santiago\n");
    let original_source = fs::read(&source).expect("la fuente original debe poder leerse");
    let directory = tempfile::tempdir().expect("se debe crear el destino temporal");
    let expected_size = fs::metadata(&source)
        .expect("la fuente source-backed debe existir")
        .len();
    let masked_path = directory.path().join("masked.parquet");
    let masked_columns = source_backed_privacy_snapshot(
        &source,
        expected_size,
        test_source_format(&source),
        &masked_path,
        PrivacyMode::Mask,
        || false,
    )
    .expect("la protección source-backed debe crear un snapshot");
    assert_eq!(masked_columns, vec!["email", "identifier"]);
    let masked = read_parquet_frame(&masked_path).expect("el snapshot protegido debe abrir");
    assert_eq!(masked.height(), 2);
    assert_eq!(
        masked.column("email").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert!(masked.column("email").unwrap().get(1).unwrap().is_null());
    assert_eq!(
        masked.column("identifier").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        masked.column("city").unwrap().str().unwrap().get(0),
        Some("Santo Domingo")
    );

    let hashed_path = directory.path().join("hashed.parquet");
    let hashed_columns = source_backed_privacy_snapshot(
        &source,
        expected_size,
        test_source_format(&source),
        &hashed_path,
        PrivacyMode::Hash,
        || false,
    )
    .expect("el hash source-backed debe crear un snapshot");
    assert_eq!(hashed_columns, masked_columns);
    let hashed = read_parquet_frame(&hashed_path).expect("el snapshot hash debe abrir");
    let expected_email_hash = export_io::salted_privacy_hash("sal", "ana@example.com");
    let expected_identifier_hash = export_io::salted_privacy_hash("sal", "42");
    assert_eq!(
        hashed.column("email").unwrap().str().unwrap().get(0),
        Some(expected_email_hash.as_str())
    );
    assert!(hashed.column("email").unwrap().get(1).unwrap().is_null());
    assert_eq!(
        hashed.column("identifier").unwrap().str().unwrap().get(0),
        Some(expected_identifier_hash.as_str())
    );
    assert_eq!(
        fs::read(&source).expect("la fuente debe seguir disponible"),
        original_source,
        "crear snapshots de privacidad no debe modificar la fuente",
    );
}

#[test]
fn compares_multiset_rows_and_reports_schema_differences_before_consolidation() {
    let current_path = temporary_csv("id,city\n1,Santo Domingo\n2,Santiago\n");
    let compared_path = temporary_csv("id,city\n2,Santiago\n3,La Vega\n");
    let (current, _) = load_csv(&current_path).expect("el dataset activo debe cargar");
    let (compared, _) = load_csv(&compared_path).expect("el dataset comparado debe cargar");

    let result = compare_frames(&current, "activo.csv", &compared, "comparado.csv", &[])
        .expect("la comparación debe calcularse");
    assert_eq!(result.common_row_count, 1);
    assert_eq!(result.current_only_row_count, 1);
    assert_eq!(result.compared_only_row_count, 1);
    assert_eq!(result.shared_columns, vec!["id", "city"]);
    assert!(result.schema_compatible);
    assert!(result.key_columns.is_empty());
    assert!(result.can_consolidate);

    let mut consolidated = current.clone();
    consolidated
        .vstack_mut(&compared)
        .expect("los esquemas compatibles deben consolidarse");
    assert_eq!(consolidated.height(), 4);
}

#[test]
fn compares_full_row_multisets_by_partitioned_signatures() {
    let current_count = LOCAL_QUERY_BLOCK_ROWS * 2 + 3;
    let compared_count = LOCAL_QUERY_BLOCK_ROWS + 11;
    let current_ids = (0..current_count)
        .map(|index| (index % 11) as i64)
        .collect::<Vec<_>>();
    let compared_ids = (0..compared_count)
        .map(|index| ((index + 3) % 11) as i64)
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        current_count,
        vec![Series::new("id".into(), current_ids.clone()).into_column()],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        compared_count,
        vec![Series::new("id".into(), compared_ids.clone()).into_column()],
    )
    .expect("el frame comparado debe ser válido");

    let mut current_frequencies = HashMap::<i64, usize>::new();
    for id in current_ids {
        *current_frequencies.entry(id).or_default() += 1;
    }
    let mut compared_frequencies = HashMap::<i64, usize>::new();
    for id in compared_ids {
        *compared_frequencies.entry(id).or_default() += 1;
    }
    let expected_common = current_frequencies
        .iter()
        .map(|(id, count)| (*count).min(compared_frequencies.get(id).copied().unwrap_or(0)))
        .sum::<usize>();

    let comparison = compare_frames(&current, "activo.csv", &compared, "comparado.csv", &[])
        .expect("la comparación completa por cubetas debe calcularse");
    assert_eq!(comparison.common_row_count, expected_common);
    assert_eq!(
        comparison.current_only_row_count,
        current_count - expected_common
    );
    assert_eq!(
        comparison.compared_only_row_count,
        compared_count - expected_common
    );
}

#[test]
fn compares_explicit_keys_and_reports_conflicts_and_duplicate_keys() {
    let current_path = temporary_csv("id,city,total\n1,Santo Domingo,10\n2,Santiago,20\n");
    let compared_path = temporary_csv("id,city,total\n2,Santiago,25\n3,La Vega,30\n");
    let (current, _) = load_csv(&current_path).expect("el dataset activo debe cargar");
    let (compared, _) = load_csv(&compared_path).expect("el dataset comparado debe cargar");

    let result = compare_frames(
        &current,
        "activo.csv",
        &compared,
        "comparado.csv",
        &["id".to_owned()],
    )
    .expect("la comparación por clave debe calcularse");
    assert_eq!(result.key_columns, vec!["id"]);
    assert_eq!(result.matched_key_count, 1);
    assert_eq!(result.current_only_key_count, 1);
    assert_eq!(result.compared_only_key_count, 1);
    assert_eq!(result.conflicting_key_count, 1);
    assert_eq!(result.duplicate_key_count, 0);
    assert!(!result.can_consolidate);

    let duplicate_path =
        temporary_csv("id,city,total\n2,Santiago,20\n2,Santiago,20\n3,La Vega,30\n");
    let (duplicate, _) = load_csv(&duplicate_path).expect("el dataset duplicado debe cargar");
    let duplicate_result = compare_frames(
        &current,
        "activo.csv",
        &duplicate,
        "duplicado.csv",
        &["id".to_owned()],
    )
    .expect("la comparación duplicada debe calcularse");
    assert_eq!(duplicate_result.duplicate_key_count, 1);
    // FUN-82: one row of id 2 here and two there are left out of the comparison.
    assert_eq!(duplicate_result.duplicate_key_row_count, Some(3));
    assert_eq!(result.duplicate_key_row_count, None);
    assert!(!duplicate_result.can_consolidate);
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].key, vec![Some("2".to_owned())]);
    assert_eq!(result.conflicts[0].cells[0].column, "total");
    assert_eq!(result.conflicts[0].cells[0].current, Some("20".to_owned()));
    assert_eq!(result.conflicts[0].cells[0].compared, Some("25".to_owned()));
}

#[test]
fn comparison_snapshot_round_trips_and_cleans_up_with_its_owner() {
    let frame = df![
        "id" => &[1_i64, 2],
        "label" => &[Some("uno"), None::<&str>]
    ]
    .expect("el frame comparado debe ser válido");
    let (directory, path) =
        persist_comparison_snapshot(&frame).expect("el snapshot comparado debe persistirse");

    assert!(path.is_file());
    let restored = read_parquet_frame(&path).expect("el snapshot debe poder restaurarse");
    assert!(restored.equals_missing(&frame));

    drop(directory);
    assert!(!path.exists());
}

#[test]
fn compares_parquet_source_by_blocks_without_materializing_the_compared_frame() {
    let compared_row_count = LOCAL_QUERY_BLOCK_ROWS + 3;
    let mut compared_ids = (0..compared_row_count as i64).collect::<Vec<_>>();
    let mut compared_values = compared_ids
        .iter()
        .map(|id| format!("comparado-{id}"))
        .collect::<Vec<_>>();
    compared_ids[compared_row_count - 1] = 2;
    compared_values[compared_row_count - 1] = "comparado-duplicado".to_owned();
    let compared = DataFrame::new(
        compared_row_count,
        vec![
            Series::new("id".into(), compared_ids).into_column(),
            Series::new("value".into(), compared_values).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let boundary_id = LOCAL_QUERY_BLOCK_ROWS as i64;
    let current = df![
        "id" => &[2_i64, boundary_id, boundary_id + 1],
        "value" => &["activo-2", "activo-boundary", "activo-last"]
    ]
    .expect("el frame activo debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let (source_directory, source_path) =
        persist_comparison_snapshot(&compared).expect("la fuente Parquet debe poder escribirse");
    let (snapshot_directory, snapshot_path) = persist_comparison_source_file(&source_path)
        .expect("la fuente Parquet debe poder copiarse sin materializarla");
    assert_eq!(
        fs::read(&snapshot_path).unwrap(),
        fs::read(&source_path).unwrap()
    );

    let expected = compare_frames(
        &current,
        "activo.parquet",
        &compared,
        "comparado.parquet",
        &key_columns,
    )
    .expect("la comparación materializada de referencia debe calcularse");
    let actual = compare_parquet_source(
        &current,
        "activo.parquet",
        &snapshot_path,
        "comparado.parquet",
        parquet_row_count(&snapshot_path).expect("el conteo Parquet debe calcularse"),
        &key_columns,
    )
    .expect("la comparación Parquet por bloques debe calcularse");

    assert_eq!(actual, expected);
    assert_eq!(actual.compared_row_count, compared_row_count);
    assert_eq!(actual.conflicts.len(), 2);

    drop(snapshot_directory);
    drop(source_directory);
    assert!(!snapshot_path.exists());
    assert!(!source_path.exists());
}

#[test]
fn compares_two_parquet_sources_without_materializing_either_frame() {
    let current = df![
        "id" => &[1_i64, 2],
        "value" => &["activo-1", "igual"]
    ]
    .expect("el frame activo debe ser válido");
    let compared = df![
        "id" => &[1_i64, 2],
        "value" => &["comparado-1", "igual"]
    ]
    .expect("el frame comparado debe ser válido");
    let (current_directory, current_path) =
        persist_comparison_snapshot(&current).expect("el snapshot activo debe poder escribirse");
    let (compared_directory, compared_path) = persist_comparison_snapshot(&compared)
        .expect("el snapshot comparado debe poder escribirse");

    let result = compare_parquet_sources(
        &current_path,
        "activo.parquet",
        current.height(),
        &compared_path,
        "comparado.parquet",
        compared.height(),
        &["id".to_owned()],
    )
    .expect("la comparación entre snapshots debe calcularse");

    assert_eq!(result.common_row_count, 1);
    assert_eq!(result.current_only_row_count, 1);
    assert_eq!(result.compared_only_row_count, 1);
    assert_eq!(result.matched_key_count, 2);
    assert_eq!(result.conflicting_key_count, 1);
    assert_eq!(result.conflicts.len(), 1);
    assert_eq!(result.conflicts[0].key, vec![Some("1".to_owned())]);
    assert_eq!(result.conflicts[0].cells[0].column, "value");

    drop(compared_directory);
    drop(current_directory);
    assert!(!current_path.exists());
    assert!(!compared_path.exists());
}

#[test]
fn compares_delimited_source_through_a_parquet_snapshot_without_changing_values() {
    let compared_path =
        temporary_csv("id,city,total\n1,Santo Domingo,010\n2,Santiago,020\n3,La Vega,030\n");
    let current_path = temporary_csv("id,city,total\n1,Santo Domingo,010\n2,Santiago,025\n");
    let (current, _) = load_csv(&current_path).expect("el dataset activo debe cargar");
    let (compared, _) = load_csv(&compared_path).expect("el dataset comparado debe cargar");
    let (directory, snapshot_path) =
        persist_delimited_comparison_source_file(&compared_path, "csv")
            .expect("el CSV debe convertirse al snapshot temporal");
    let restored = read_parquet_frame(&snapshot_path).expect("el snapshot debe ser legible");
    assert!(restored.equals_missing(&compared));

    let expected = compare_frames(
        &current,
        "activo.csv",
        &compared,
        "comparado.csv",
        &["id".to_owned()],
    )
    .expect("la comparación CSV de referencia debe calcularse");
    let actual = compare_parquet_source(
        &current,
        "activo.csv",
        &snapshot_path,
        "comparado.csv",
        parquet_row_count(&snapshot_path).expect("el snapshot debe contar sus filas"),
        &["id".to_owned()],
    )
    .expect("la comparación del snapshot CSV debe calcularse");
    assert_eq!(actual, expected);

    drop(directory);
}

#[test]
fn compares_json_source_through_a_parquet_snapshot_without_changing_values() {
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let compared_path = directory.path().join("compared.json");
    fs::write(
        &compared_path,
        r#"[{"id":1,"city":"Santo Domingo","total":10,"metadata":{"tier":"gold"},"tags":["a","b"]},{"id":2,"city":"Santiago","total":20,"metadata":{"tier":"silver"},"tags":["b"]},{"id":3,"city":"La Vega","total":30,"metadata":{"tier":"bronze"},"tags":[]}]"#,
    )
    .expect("se debe escribir el JSON comparado");
    let current = df![
        "id" => &[1_i64, 2],
        "city" => &["Santo Domingo", "Santiago"],
        "total" => &[10_i64, 25],
        "metadata" => &[r#"{"tier":"gold"}"#, r#"{"tier":"silver"}"#],
        "tags" => &[r#"["a","b"]"#, r#"["b"]"#]
    ]
    .expect("el dataset activo debe construirse");
    let compared = load_json_records(&compared_path).expect("el JSON debe cargar");
    let (snapshot_directory, snapshot_path) = persist_json_comparison_source_file(&compared_path)
        .expect("el JSON debe convertirse al snapshot temporal");
    let restored = read_parquet_frame(&snapshot_path).expect("el snapshot debe ser legible");
    let restored_in_source_order = restored
        .select(compared.get_column_names())
        .expect("el snapshot debe conservar todas las columnas");
    assert!(restored_in_source_order.equals_missing(&compared));

    let expected = compare_frames(
        &current,
        "activo.json",
        &compared,
        "comparado.json",
        &["id".to_owned()],
    )
    .expect("la comparación JSON de referencia debe calcularse");
    let actual = compare_parquet_source(
        &current,
        "activo.json",
        &snapshot_path,
        "comparado.json",
        parquet_row_count(&snapshot_path).expect("el snapshot debe contar sus filas"),
        &["id".to_owned()],
    )
    .expect("la comparación del snapshot JSON debe calcularse");
    assert_eq!(actual, expected);

    drop(snapshot_directory);
    assert!(!snapshot_path.exists());
}

#[test]
fn comparison_signatures_merge_fixed_blocks_without_changing_counts() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS * 2 + 3;
    let ids = (0..row_count)
        .map(|index| (index % 7) as i64)
        .collect::<Vec<_>>();
    let frame = DataFrame::new(row_count, vec![Series::new("id".into(), ids).into_column()])
        .expect("el frame grande de comparación debe ser válido");
    let columns = vec!["id".to_owned()];

    let signature_spill = spill_key_rows(&frame, &columns).expect("las firmas deben derramarse");
    let signatures =
        collect_spilled_signature_counts(&signature_spill).expect("las firmas deben fusionarse");
    let key_spill = spill_key_rows(&frame, &columns).expect("las claves deben derramarse");
    let keys = collect_spilled_key_rows(&key_spill).expect("las claves deben fusionarse");

    assert_eq!(signatures.len(), 7);
    assert_eq!(keys.len(), 7);
    assert_eq!(signatures.values().sum::<usize>(), row_count);
    assert_eq!(keys.values().map(Vec::len).sum::<usize>(), row_count);
}

#[test]
fn keyed_conflicts_keep_current_row_order_across_spilled_blocks() {
    let row_count = LOCAL_QUERY_BLOCK_ROWS + 2;
    let ids = (0..row_count as i64).collect::<Vec<_>>();
    let current_values = (0..row_count)
        .map(|index| format!("current-{index}"))
        .collect::<Vec<_>>();
    let compared_values = (0..row_count)
        .map(|index| {
            if index == 0 || index == row_count - 1 {
                format!("compared-{index}")
            } else {
                format!("current-{index}")
            }
        })
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids.clone()).into_column(),
            Series::new("value".into(), current_values).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        row_count,
        vec![
            Series::new("id".into(), ids).into_column(),
            Series::new("value".into(), compared_values).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let comparison = compare_frames(
        &current,
        "activo.csv",
        &compared,
        "comparado.csv",
        &key_columns,
    )
    .expect("la comparación por bloques debe calcularse");

    assert_eq!(comparison.conflicting_key_count, 2);
    assert_eq!(comparison.conflicts[0].key, vec![Some("0".to_owned())]);
    assert_eq!(
        comparison.conflicts[1].key,
        vec![Some((row_count as i64 - 1).to_string())]
    );
    let (last_page, has_next) = collect_key_conflicts_page(
        &current,
        &compared,
        &key_columns,
        &["id".to_owned(), "value".to_owned()],
        1,
        1,
    )
    .expect("la segunda página debe conservar el orden de filas");
    assert!(!has_next);
    assert_eq!(last_page[0].conflict.key, comparison.conflicts[1].key);
}

#[test]
fn keyed_consolidation_only_appends_rows_with_new_keys() {
    let current = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[1_i64, 2]).into_column(),
            Series::new("city".into(), &["Santo Domingo", "Santiago"]).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[2_i64, 3]).into_column(),
            Series::new("city".into(), &["Santiago", "La Vega"]).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");

    let additions = rows_with_new_keys(&current, &compared, &["id".to_owned()])
        .expect("se deben seleccionar las claves nuevas");
    assert_eq!(additions.height(), 1);
    assert_eq!(
        additions.column("id").unwrap().i64().unwrap().get(0),
        Some(3)
    );
}

#[test]
fn resolves_key_conflicts_by_column_and_keeps_legacy_row_decisions() {
    let current = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[1_i64, 2]).into_column(),
            Series::new("city".into(), &["Santo Domingo", "Santiago"]).into_column(),
            Series::new("total".into(), &[10_i64, 20]).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[1_i64, 2]).into_column(),
            Series::new("city".into(), &["La Vega", "Santiago"]).into_column(),
            Series::new("total".into(), &[15_i64, 20]).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let shared_columns = vec!["id".to_owned(), "city".to_owned(), "total".to_owned()];
    let (conflicts, truncated) =
        collect_key_conflicts(&current, &compared, &key_columns, &shared_columns)
            .expect("los conflictos deben poder inspeccionarse");
    assert!(!truncated);
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].conflict.key, vec![Some("1".to_owned())]);
    assert_eq!(conflicts[0].conflict.cells.len(), 2);

    let resolved = resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: Some("city".to_owned()),
                source: ConflictSource::Compared,
            },
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: Some("total".to_owned()),
                source: ConflictSource::Current,
            },
        ],
    )
    .expect("la resolución debe construir un frame válido");
    assert_eq!(
        resolved.column("id").unwrap().i64().unwrap().get(0),
        Some(1)
    );
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(0),
        Some("La Vega")
    );
    assert_eq!(
        resolved.column("total").unwrap().i64().unwrap().get(0),
        Some(10)
    );
    assert_eq!(
        resolved.column("city").unwrap().str().unwrap().get(1),
        Some("Santiago")
    );
    let legacy_resolved = resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[ConflictResolution::UseSource {
            conflict_index: 0,
            column: None,
            source: ConflictSource::Compared,
        }],
    )
    .expect("la resolución legacy por fila debe seguir funcionando");
    assert_eq!(
        legacy_resolved
            .column("total")
            .unwrap()
            .i64()
            .unwrap()
            .get(0),
        Some(15)
    );
    assert!(resolved_conflict_frame(&current, &compared, &key_columns, &[]).is_err());
    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: None,
                source: ConflictSource::Current,
            },
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: None,
                source: ConflictSource::Compared,
            },
        ],
    )
    .is_err());
}

#[test]
fn conflict_exclusion_preserves_order_types_and_validates_the_action_contract() {
    let current = DataFrame::new(
        4,
        vec![
            Series::new("id".into(), &[10_i64, 20, 30, 40]).into_column(),
            Series::new("label".into(), &["A", "B", "C", "D"]).into_column(),
            Series::new("amount".into(), &[100_i64, 200, 300, 400]).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        4,
        vec![
            Series::new("id".into(), &[10_i64, 20, 30, 40]).into_column(),
            Series::new("label".into(), &["A2", "B", "C2", "D"]).into_column(),
            Series::new("amount".into(), &[101_i64, 200, 301, 400]).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let decisions = [
        ConflictResolution::Exclude { conflict_index: 0 },
        ConflictResolution::UseSource {
            conflict_index: 1,
            column: Some("label".to_owned()),
            source: ConflictSource::Compared,
        },
        ConflictResolution::UseSource {
            conflict_index: 1,
            column: Some("amount".to_owned()),
            source: ConflictSource::Current,
        },
    ];
    let resolved = resolved_conflict_frame(&current, &compared, &key_columns, &decisions)
        .expect("la exclusión y la resolución por columna deben ser válidas");
    assert_eq!(resolved.height(), 3);
    assert_eq!(resolved.column("id").unwrap().dtype(), &DataType::Int64);
    assert_eq!(resolved.column("label").unwrap().dtype(), &DataType::String);
    assert_eq!(resolved.column("amount").unwrap().dtype(), &DataType::Int64);
    assert_eq!(
        resolved
            .column("id")
            .unwrap()
            .i64()
            .unwrap()
            .into_no_null_iter()
            .collect::<Vec<_>>(),
        vec![20, 30, 40]
    );
    let labels = resolved.column("label").unwrap().str().unwrap();
    assert_eq!(labels.get(0), Some("B"));
    assert_eq!(labels.get(1), Some("C2"));
    assert_eq!(labels.get(2), Some("D"));
    assert_eq!(
        resolved
            .column("amount")
            .unwrap()
            .i64()
            .unwrap()
            .into_no_null_iter()
            .collect::<Vec<_>>(),
        vec![200, 300, 400]
    );

    let conflict_only_current = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[10_i64, 30]).into_column(),
            Series::new("label".into(), &["A", "C"]).into_column(),
            Series::new("amount".into(), &[100_i64, 300]).into_column(),
        ],
    )
    .expect("el frame activo solo con conflictos debe ser válido");
    let conflict_only_compared = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[10_i64, 30]).into_column(),
            Series::new("label".into(), &["A2", "C2"]).into_column(),
            Series::new("amount".into(), &[101_i64, 301]).into_column(),
        ],
    )
    .expect("el frame comparado solo con conflictos debe ser válido");
    let empty = resolved_conflict_frame(
        &conflict_only_current,
        &conflict_only_compared,
        &key_columns,
        &[
            ConflictResolution::Exclude { conflict_index: 0 },
            ConflictResolution::Exclude { conflict_index: 1 },
        ],
    )
    .expect("excluir todos los conflictos debe producir un frame vacío tipado");
    assert_eq!(empty.height(), 0);
    assert_eq!(empty.column("id").unwrap().dtype(), &DataType::Int64);
    assert_eq!(empty.column("label").unwrap().dtype(), &DataType::String);
    assert_eq!(empty.column("amount").unwrap().dtype(), &DataType::Int64);

    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[
            ConflictResolution::Exclude { conflict_index: 0 },
            ConflictResolution::Exclude { conflict_index: 0 },
        ],
    )
    .is_err());
    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[
            ConflictResolution::Exclude { conflict_index: 0 },
            ConflictResolution::UseSource {
                conflict_index: 0,
                column: Some("label".to_owned()),
                source: ConflictSource::Current,
            },
        ],
    )
    .is_err());
    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[ConflictResolution::Exclude { conflict_index: 2 }],
    )
    .is_err());
    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[ConflictResolution::UseSource {
            conflict_index: 1,
            column: Some("label".to_owned()),
            source: ConflictSource::Compared,
        }],
    )
    .is_err());
    assert!(resolved_conflict_frame(
        &current,
        &compared,
        &key_columns,
        &[ConflictResolution::UseSource {
            conflict_index: 0,
            column: Some("missing".to_owned()),
            source: ConflictSource::Compared,
        }],
    )
    .is_err());

    let exclude: ConflictResolution =
        serde_json::from_str(r#"{"action":"exclude","conflictIndex":0}"#)
            .expect("el contrato debe aceptar la exclusión de un conflicto");
    assert_eq!(exclude, ConflictResolution::Exclude { conflict_index: 0 });
    let legacy: ConflictResolution =
        serde_json::from_str(r#"{"action":"useSource","conflictIndex":1,"source":"compared"}"#)
            .expect("useSource debe aceptar omitir column para la decisión por fila");
    assert_eq!(
        legacy,
        ConflictResolution::UseSource {
            conflict_index: 1,
            column: None,
            source: ConflictSource::Compared,
        }
    );
    assert!(serde_json::from_str::<ConflictResolution>(
        r#"{"action":"useSource","conflictIndex":1,"source":"compared","column":"label","extra":true}"#,
    )
    .is_err());
}

#[test]
fn source_backed_conflict_scan_honors_cancellation_between_disk_blocks() {
    let ids = (0_i64..512).collect::<Vec<_>>();
    let current_values = ids
        .iter()
        .map(|id| format!("current-{id}"))
        .collect::<Vec<_>>();
    let compared_values = ids
        .iter()
        .map(|id| format!("compared-{id}"))
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        ids.len(),
        vec![
            Series::new("id".into(), ids.clone()).into_column(),
            Series::new("value".into(), current_values).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        ids.len(),
        vec![
            Series::new("id".into(), ids).into_column(),
            Series::new("value".into(), compared_values).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let (_current_directory, current_path) =
        persist_comparison_snapshot(&current).expect("el snapshot activo debe poder escribirse");
    let (_compared_directory, compared_path) = persist_comparison_snapshot(&compared)
        .expect("el snapshot comparado debe poder escribirse");
    let checks = AtomicU64::new(0);
    let is_cancelled = || checks.fetch_add(1, Ordering::Relaxed) >= 18;

    let error = for_each_key_conflict_between_parquet_with_cancel(
        ParquetComparisonSource {
            path: &current_path,
            row_count: current.height(),
        },
        ParquetComparisonSource {
            path: &compared_path,
            row_count: compared.height(),
        },
        &["id".to_owned()],
        &["id".to_owned(), "value".to_owned()],
        Some(SOURCE_BACKED_RESOLUTION_MAX_CONFLICTS),
        0,
        &is_cancelled,
        |_, _, _, _, _, _, _, _| Ok(()),
    )
    .expect_err("la exploración source-backed debe interrumpirse al cancelar");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(checks.load(Ordering::Relaxed) >= 18);
}

#[test]
fn paginates_and_resolves_conflicts_beyond_visible_preview_limit() {
    let ids = (0_i64..51).collect::<Vec<_>>();
    let current_values = ids
        .iter()
        .map(|id| format!("activo-{id}"))
        .collect::<Vec<_>>();
    let compared_values = ids
        .iter()
        .map(|id| format!("comparado-{id}"))
        .collect::<Vec<_>>();
    let current = DataFrame::new(
        ids.len(),
        vec![
            Series::new("id".into(), ids.clone()).into_column(),
            Series::new("value".into(), current_values).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        ids.len(),
        vec![
            Series::new("id".into(), ids).into_column(),
            Series::new("value".into(), compared_values).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let result = compare_frames(
        &current,
        "activo.csv",
        &compared,
        "comparado.csv",
        &key_columns,
    )
    .expect("la comparación debe calcularse");

    assert_eq!(result.conflicting_key_count, 51);
    assert_eq!(result.conflicts.len(), 50);
    assert_eq!(result.conflict_offset, 0);
    assert!(result.conflicts_truncated);
    let (last_page, has_next) = collect_key_conflicts_page(
        &current,
        &compared,
        &key_columns,
        &["id".to_owned(), "value".to_owned()],
        50,
        MAX_CONFLICT_PREVIEW,
    )
    .expect("la segunda página debe poder calcularse");
    assert_eq!(last_page.len(), 1);
    assert!(!has_next);
    assert_eq!(last_page[0].conflict.key, vec![Some("50".to_owned())]);

    let decisions = (0..51)
        .map(|conflict_index| ConflictResolution::UseSource {
            conflict_index,
            column: Some("value".to_owned()),
            source: ConflictSource::Compared,
        })
        .collect::<Vec<_>>();
    let resolved = resolved_conflict_frame(&current, &compared, &key_columns, &decisions)
        .expect("la resolución completa debe aceptar todas las páginas");
    assert_eq!(
        resolved.column("value").unwrap().str().unwrap().get(0),
        Some("comparado-0")
    );
    assert_eq!(
        resolved.column("value").unwrap().str().unwrap().get(50),
        Some("comparado-50")
    );
}

#[test]
fn paginates_parquet_conflicts_by_blocks_and_preserves_cross_block_duplicates() {
    let compared_row_count = LOCAL_QUERY_BLOCK_ROWS + 3;
    let mut compared_ids = (0..compared_row_count as i64).collect::<Vec<_>>();
    let mut compared_values = compared_ids
        .iter()
        .map(|id| format!("comparado-{id}"))
        .collect::<Vec<_>>();
    compared_ids[compared_row_count - 1] = 2;
    compared_values[compared_row_count - 1] = "comparado-duplicado".to_owned();
    let compared = DataFrame::new(
        compared_row_count,
        vec![
            Series::new("id".into(), compared_ids).into_column(),
            Series::new("value".into(), compared_values).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let boundary_id = LOCAL_QUERY_BLOCK_ROWS as i64;
    let current = df![
        "id" => &[2_i64, boundary_id, boundary_id + 1],
        "value" => &["activo-2", "activo-boundary", "activo-last"]
    ]
    .expect("el frame activo debe ser válido");
    let key_columns = vec!["id".to_owned()];
    let shared_columns = vec!["id".to_owned(), "value".to_owned()];
    let (expected, expected_has_next) = collect_key_conflicts_page(
        &current,
        &compared,
        &key_columns,
        &shared_columns,
        0,
        MAX_CONFLICT_PREVIEW,
    )
    .expect("la página en memoria debe poder calcularse");
    let (directory, compared_path) = persist_comparison_snapshot(&compared)
        .expect("el snapshot comparado debe poder persistirse");
    let (actual, actual_has_next) = collect_key_conflicts_page_from_parquet(
        &current,
        &compared_path,
        compared_row_count,
        &key_columns,
        &shared_columns,
        0,
        MAX_CONFLICT_PREVIEW,
    )
    .expect("la página Parquet debe poder calcularse por bloques");

    assert_eq!(actual_has_next, expected_has_next);
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        assert_eq!(actual.current_row_index, expected.current_row_index);
        assert_eq!(actual.compared_row_index, expected.compared_row_index);
        assert_eq!(actual.conflict, expected.conflict);
    }
    assert_eq!(
        actual
            .iter()
            .map(|item| item.conflict.key.clone())
            .collect::<Vec<_>>(),
        vec![
            vec![Some(boundary_id.to_string())],
            vec![Some((boundary_id + 1).to_string())],
        ]
    );
    let stale_snapshot = collect_key_conflicts_page_from_parquet(
        &current,
        &compared_path,
        compared_row_count + 1,
        &key_columns,
        &shared_columns,
        0,
        MAX_CONFLICT_PREVIEW,
    );
    assert!(matches!(
        stale_snapshot,
        Err(error) if error.starts_with(LOCAL_QUERY_SNAPSHOT_ERROR_PREFIX)
    ));

    drop(directory);
    assert!(!compared_path.exists());
}

#[test]
fn joins_frames_by_key_for_inner_left_and_full_relations() {
    let current = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[1_i64, 2]).into_column(),
            Series::new("city".into(), &["Santo Domingo", "Santiago"]).into_column(),
        ],
    )
    .expect("el frame activo debe ser válido");
    let compared = DataFrame::new(
        2,
        vec![
            Series::new("id".into(), &[2_i64, 3]).into_column(),
            Series::new("city".into(), &["Santiago", "La Vega"]).into_column(),
            Series::new("segment".into(), &["B", "C"]).into_column(),
        ],
    )
    .expect("el frame comparado debe ser válido");
    let key = ["id".to_owned()];

    let inner = join_frames(&current, &compared, &key, DatasetJoinType::Inner)
        .expect("la unión inner debe calcularse");
    let left = join_frames(&current, &compared, &key, DatasetJoinType::Left)
        .expect("la unión left debe calcularse");
    let full = join_frames(&current, &compared, &key, DatasetJoinType::Full)
        .expect("la unión full debe calcularse");

    assert_eq!(inner.height(), 1);
    assert_eq!(left.height(), 2);
    assert_eq!(full.height(), 3);
    assert!(inner
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "city_right"));
    assert!(left
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "segment"));
    assert!(full
        .get_column_names()
        .iter()
        .any(|name| name.as_str() == "segment"));
}

#[test]
fn cancellation_keeps_the_previous_export_untouched() {
    use std::cell::Cell;

    let source = temporary_csv("value\n1\n2\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let destination = directory.path().join("resultado.csv");
    fs::write(&destination, "exportación anterior")
        .expect("se debe preparar la exportación anterior");
    let checks = Cell::new(0);

    let error = export_frame_atomic(
        &frame,
        &destination,
        ExportFormat::Csv,
        |_, _| {},
        || {
            checks.set(checks.get() + 1);
            checks.get() >= 2
        },
    )
    .expect_err("la exportación debe cancelarse antes de publicarse");

    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert_eq!(
        fs::read_to_string(destination).expect("el destino debe conservarse"),
        "exportación anterior"
    );
}

#[test]
#[ignore = "Se ejecuta desde tools/benchmark-datasets.ps1 con una entrada sintética versionada."]
fn benchmark_source_backed_export_cooperative_cancellation() {
    use std::{
        sync::{
            atomic::{AtomicBool, AtomicU64, Ordering},
            Arc, Mutex,
        },
        thread,
        time::Duration,
    };

    const RUN_COUNT: usize = 3;
    const MAX_PARTIAL_BYTES: u64 = 256 * 1024;
    const CANCELLATION_TIMEOUT: Duration = Duration::from_secs(90);
    const PREVIOUS_EXPORT: &[u8] = b"previous complete export\n";

    let source = std::env::var_os("COLUMNIA_BENCHMARK_CANCELLATION_INPUT")
        .map(PathBuf::from)
        .expect("el benchmark debe indicar la entrada sintética");
    let output_root = std::env::var_os("COLUMNIA_BENCHMARK_CANCELLATION_OUTPUT")
        .map(PathBuf::from)
        .expect("el benchmark debe indicar su directorio de salida");
    let source_size = fs::metadata(&source)
        .expect("la entrada sintética debe existir")
        .len();
    assert!(source_size > 0, "la entrada sintética no puede estar vacía");
    fs::create_dir_all(&output_root).expect("se debe crear el directorio del benchmark");
    assert!(
        fs::read_dir(&output_root)
            .expect("se debe poder revisar el directorio del benchmark")
            .next()
            .is_none(),
        "el directorio del benchmark debe estar vacío antes de iniciar"
    );

    let cancellation_state = Arc::new(DatasetState::default());
    let mut samples = Vec::with_capacity(RUN_COUNT);

    for run_number in 1..=RUN_COUNT {
        let run_directory = output_root.join(format!("run-{run_number}"));
        fs::create_dir(&run_directory).expect("se debe crear el área aislada de cada corrida");
        let destination = run_directory.join("previous-export.csv");
        fs::write(&destination, PREVIOUS_EXPORT)
            .expect("se debe preparar una exportación anterior válida");

        let generation = cancellation_state.begin_export();
        let finished = Arc::new(AtomicBool::new(false));
        let observed_partial_bytes = Arc::new(AtomicU64::new(0));
        let requested_at = Arc::new(Mutex::new(None::<Instant>));
        let minimum_partial_bytes = (source_size / 20).clamp(1, MAX_PARTIAL_BYTES);

        let watcher_state = Arc::clone(&cancellation_state);
        let watcher_finished = Arc::clone(&finished);
        let watcher_bytes = Arc::clone(&observed_partial_bytes);
        let watcher_requested_at = Arc::clone(&requested_at);
        let watcher_directory = run_directory.clone();
        let cancellation_watcher = thread::spawn(move || -> Result<(), String> {
            let deadline = Instant::now() + CANCELLATION_TIMEOUT;
            while Instant::now() < deadline {
                let mut largest_partial = 0_u64;
                let entries = fs::read_dir(&watcher_directory).map_err(|error| {
                    format!("No se pudo observar el temporal de cancelación: {error}")
                })?;
                for entry in entries {
                    let entry = entry.map_err(|error| {
                        format!("No se pudo leer el área temporal de cancelación: {error}")
                    })?;
                    let is_directory = entry
                        .file_type()
                        .map_err(|error| {
                            format!("No se pudo inspeccionar el área temporal: {error}")
                        })?
                        .is_dir();
                    // COD-15 (b): the CSV is written straight to a staged
                    // `.columnia-export-*` file next to the destination; a
                    // scratch folder with `dataset.partial.csv` was the old way.
                    let partial = if is_directory {
                        entry.path().join("dataset.partial.csv")
                    } else if entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with(".columnia-export-")
                    {
                        entry.path()
                    } else {
                        continue;
                    };
                    if let Ok(metadata) = fs::metadata(partial) {
                        largest_partial = largest_partial.max(metadata.len());
                    }
                }

                if largest_partial >= minimum_partial_bytes {
                    watcher_bytes.store(largest_partial, Ordering::SeqCst);
                    let request_started = Instant::now();
                    *watcher_requested_at
                        .lock()
                        .map_err(|_| "El reloj de cancelación quedó bloqueado.".to_owned())? =
                        Some(request_started);
                    watcher_state.cancel("export")?;
                    return Ok(());
                }
                if watcher_finished.load(Ordering::SeqCst) {
                    return Err(
                        "La exportación terminó antes de observar datos parciales temporales."
                            .to_owned(),
                    );
                }
                thread::sleep(Duration::from_millis(1));
            }
            Err(
                "No se alcanzó a cancelar la exportación dentro del límite de 90 segundos."
                    .to_owned(),
            )
        });

        let operation_state = Arc::clone(&cancellation_state);
        let result = export_source_backed_csv_atomic(
            &source,
            source_size,
            test_source_format(&source),
            &destination,
            |_, _| {},
            move || operation_state.export_was_cancelled(generation),
        );
        finished.store(true, Ordering::SeqCst);

        let watcher_result = cancellation_watcher
            .join()
            .expect("el observador de cancelación no debe entrar en pánico");
        if let Err(watcher_error) = watcher_result {
            if let Err(export_error) = &result {
                panic!("{watcher_error} Error de exportación observado: {export_error}");
            }
            panic!("{watcher_error}");
        }
        let request_started = requested_at
            .lock()
            .expect("el reloj de cancelación debe estar disponible")
            .expect("el observador debe registrar el inicio de la solicitud");
        let latency_ms = request_started.elapsed().as_secs_f64() * 1000.0;
        let error = result.expect_err("la exportación cancelada no debe devolver éxito");
        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);

        let previous_output_preserved =
            fs::read(&destination).is_ok_and(|bytes| bytes.as_slice() == PREVIOUS_EXPORT);
        let remaining_entries = fs::read_dir(&run_directory)
            .expect("se debe inspeccionar el área después de cancelar")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect::<Vec<_>>();
        let cleanup_confirmed = previous_output_preserved
            && remaining_entries.len() == 1
            && remaining_entries[0] == destination.file_name().unwrap();
        let partial_publication = !previous_output_preserved;
        assert!(
            cleanup_confirmed,
            "la cancelación debe limpiar sus temporales y preservar la exportación previa"
        );

        samples.push(serde_json::json!({
            "run": run_number,
            "requestToTerminalLatencyMs": latency_ms,
            "partialBytesObservedBeforeRequest": observed_partial_bytes.load(Ordering::SeqCst),
            "partialPublication": partial_publication,
            "previousOutputPreserved": previous_output_preserved,
            "cleanupConfirmed": cleanup_confirmed,
        }));

        fs::remove_dir_all(&run_directory)
            .expect("se debe retirar la salida previa del caso de benchmark");
        assert!(
            !run_directory.exists(),
            "el directorio aislado de la corrida debe quedar eliminado"
        );
    }

    let latency_samples = samples
        .iter()
        .map(|sample| sample["requestToTerminalLatencyMs"].as_f64().unwrap())
        .collect::<Vec<_>>();
    let max_latency_ms = latency_samples.iter().copied().fold(0.0_f64, f64::max);
    let report = serde_json::json!({
        "schemaVersion": 1,
        "status": "measured",
        "operation": "sourceBackedCsvExport",
        "scope": "native engine request-to-terminal; excludes UI and IPC dispatch latency",
        "cancellationPoint": "after the temporary CSV contains at least 5% of input bytes, capped at 256 KiB",
        "sampleCount": samples.len(),
        "latencySamplesMs": latency_samples,
        "maxRequestToTerminalLatencyMs": max_latency_ms,
        "partialPublication": samples.iter().any(|sample| sample["partialPublication"] == true),
        "previousOutputPreserved": samples.iter().all(|sample| sample["previousOutputPreserved"] == true),
        "cleanupConfirmed": samples.iter().all(|sample| sample["cleanupConfirmed"] == true),
        "samples": samples,
    });
    println!(
        "COLUMNIA_CANCELLATION_BENCHMARK_JSON={}",
        serde_json::to_string(&report).expect("el reporte de cancelación debe serializarse")
    );
}

#[test]
fn counts_blank_text_and_unicode_characters() {
    let path = temporary_csv("text\n\"  \"\nCafé\nRepública\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let text = &profile.columns[0];

    assert_eq!(text.empty_count, Some(1));
    assert_eq!(text.minimum_length, Some(2));
    assert_eq!(text.maximum_length, Some(9));
    assert_eq!(text.average_length, Some(5.0));
    assert_eq!(text.suggested_type, None);
}

#[test]
fn suggests_dates_and_reports_values_that_do_not_match() {
    let path = temporary_csv(
        "date_added\n\"September 9, 2019\"\n\"September 10, 2019\"\n\"September 11, 2019\"\n\"September 12, 2019\"\n\"September 13, 2019\"\n\"September 14, 2019\"\n\"September 15, 2019\"\n\"September 16, 2019\"\n\"September 17, 2019\"\npendiente\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let date = &profile.columns[0];

    assert_eq!(date.suggested_type, Some("date".to_owned()));
    assert_eq!(date.type_match_percentage, Some(90.0));
    assert_eq!(date.invalid_type_count, Some(1));
    assert_eq!(date.minimum.as_deref(), Some("September 9, 2019"));
    assert_eq!(date.maximum.as_deref(), Some("September 17, 2019"));
    let temporal = profile
        .temporal_series
        .as_ref()
        .and_then(|summaries| summaries.first())
        .expect("debe construir una tendencia con fechas sugeridas");
    assert_eq!(temporal.parsed_row_count, 9);
    assert_eq!(temporal.unparsed_row_count, 1);
}

#[test]
fn detects_numeric_outliers_with_the_iqr_rule() {
    let path = temporary_csv("value\n10\n11\n12\n13\n100\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    let value = &profile.columns[0];

    assert_eq!(value.first_quartile, Some(11.0));
    assert_eq!(value.median, Some(12.0));
    assert_eq!(value.third_quartile, Some(13.0));
    assert_eq!(value.outlier_count, Some(1));
}

#[test]
fn removes_only_additional_duplicate_rows_and_preserves_order() {
    let path = temporary_csv("city,value\nSanto Domingo,1\nSantiago,2\nSanto Domingo,1\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (cleaned, affected_row_count) =
        remove_duplicate_rows(&frame).expect("los duplicados deben eliminarse");
    let page = dataset_page(&cleaned, 0, 50).expect("la vista previa debe generarse");

    assert_eq!(affected_row_count, 1);
    assert_eq!(cleaned.height(), 2);
    assert_eq!(page.rows[0][0].as_deref(), Some("Santo Domingo"));
    assert_eq!(page.rows[1][0].as_deref(), Some("Santiago"));
}

#[test]
fn counts_normalized_near_duplicates_without_double_counting_exact_rows() {
    let frame = df![
        "city" => &["Santo Domingo", " santo   domingo ", "Santo Domingo", "Santiago"],
        "value" => &[1_i64, 1, 1, 2]
    ]
    .unwrap();

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");

    assert_eq!(profile.duplicate_row_count, 1);
    assert_eq!(profile.near_duplicate_row_count, 1);
}

#[test]
fn removes_near_duplicates_stably_without_removing_exact_repeats() {
    let frame = df![
        "city" => &[" Ana ", "Ana", " Ana ", "Luis", " luis "],
        "value" => &[1_i64, 1, 1, 2, 2]
    ]
    .unwrap();

    let (cleaned, affected_row_count) =
        remove_near_duplicate_rows(&frame).expect("los duplicados parecidos deben eliminarse");
    let cities = cleaned.column("city").unwrap().str().unwrap();

    assert_eq!(affected_row_count, 2);
    assert_eq!(cleaned.height(), 3);
    assert_eq!(cities.get(0), Some(" Ana "));
    assert_eq!(cities.get(1), Some(" Ana "));
    assert_eq!(cities.get(2), Some("Luis"));
}

#[test]
fn near_duplicate_removal_publishes_a_reversible_history_entry() {
    let path = temporary_csv("city,value\n Ana ,1\nAna,1\n Ana ,1\nLuis,2\n luis ,2\n");
    let (original, _) = load_csv(&path).expect("el CSV debe cargar");
    let (cleaned, affected_row_count) = remove_near_duplicate_rows(&original)
        .expect("los duplicados parecidos deben poder eliminarse");
    assert_eq!(affected_row_count, 2);

    let mut dataset = loaded_dataset(path.path_buf(), original);
    let preview = publish_candidate(&mut dataset, cleaned, "Eliminar filas duplicadas parecidas")
        .expect("la mutación debe publicarse");

    assert_eq!(preview.row_count, 3);
    assert_eq!(
        dataset.history.entries[1].label,
        "Eliminar filas duplicadas parecidas"
    );
    let undone = undo_dataset(&mut dataset).expect("la mutación debe poder deshacerse");
    assert_eq!(undone.dataset.row_count, 5);
}

#[test]
fn removes_only_rows_that_are_completely_empty() {
    let frame = df![
        "name" => &[Some("Ana"), Some(""), None, Some("  ")],
        "amount" => &[Some(10_i64), None, None, None]
    ]
    .unwrap();

    let (cleaned, affected_row_count) =
        remove_empty_rows_from_frame(&frame).expect("las filas vacías deben eliminarse");
    assert_eq!(affected_row_count, 3);
    assert_eq!(cleaned.height(), 1);
    assert_eq!(
        dataset_page(&cleaned, 0, 10).unwrap().rows[0][0].as_deref(),
        Some("Ana")
    );
}

#[test]
fn removes_constant_columns_but_preserves_a_usable_dataset() {
    let frame = df![
        "id" => &[1_i64, 2, 3],
        "constant" => &["activo", "activo", "activo"],
        // FUN-71: one value with gaps still says which rows had it.
        "with_gaps" => &[Some("activo"), None, Some("activo")],
        "all_null" => &[None::<String>, None, None]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_constant_columns_from_frame(&frame)
        .expect("las columnas constantes deben poder eliminarse");
    assert_eq!(removed_columns, vec!["constant"]);
    assert_eq!(
        cleaned.get_column_names(),
        vec!["id", "with_gaps", "all_null"]
    );
    assert_eq!(cleaned.height(), 3);

    // FUN-71: `_cambios` does not count as the column that must remain.
    let with_audit = df!["only" => &["x", "x"], "_cambios" => &["a", "b"]].unwrap();
    let (kept, removed) = remove_constant_columns_from_frame(&with_audit).unwrap();
    assert!(removed.is_empty());
    assert_eq!(kept.width(), 2);

    let all_constant = df![
        "first" => &["same", "same"],
        "second" => &[1_i64, 1]
    ]
    .unwrap();
    let (kept, removed) = remove_constant_columns_from_frame(&all_constant)
        .expect("el dataset debe conservar una columna");
    assert_eq!(removed.len(), 1);
    assert_eq!(kept.width(), 1);
    assert_eq!(kept.height(), 2);
}

#[test]
fn removes_only_completely_empty_columns_and_keeps_one_column() {
    let frame = df![
        "id" => &[1_i64, 2],
        "empty" => &[None::<String>, None],
        "partial" => &[Some("ok"), None]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_empty_columns_from_frame(&frame)
        .expect("las columnas vacías deben poder eliminarse");
    assert_eq!(removed_columns, vec!["empty"]);
    assert_eq!(cleaned.get_column_names(), vec!["id", "partial"]);

    let all_empty = df![
        "first" => &[None::<String>, None],
        "second" => &[None::<i64>, None]
    ]
    .unwrap();
    let (kept, removed) =
        remove_empty_columns_from_frame(&all_empty).expect("el dataset debe conservar una columna");
    assert_eq!(removed.len(), 1);
    assert_eq!(kept.width(), 1);
    assert_eq!(kept.height(), 2);
}

#[test]
fn removes_detected_identifier_columns_but_keeps_other_personal_columns() {
    let frame = df![
        "customer_id" => &["a-1", "b-2"],
        "email" => &["ana@example.com", "luis@example.com"],
        "amount" => &[10_i64, 20]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_identifier_columns_from_frame(&frame)
        .expect("las columnas identificadoras deben poder retirarse");
    assert_eq!(removed_columns, vec!["customer_id"]);
    assert_eq!(cleaned.get_column_names(), vec!["email", "amount"]);
    assert_eq!(cleaned.height(), 2);
}

#[test]
fn keeps_one_column_when_all_columns_are_identifiers() {
    let frame = df![
        "customer_id" => &["a-1", "b-2"],
        "order_id" => &["o-1", "o-2"]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_identifier_columns_from_frame(&frame)
        .expect("el dataset debe conservar una columna");
    assert_eq!(removed_columns, vec!["customer_id"]);
    assert_eq!(cleaned.get_column_names(), vec!["order_id"]);
    assert_eq!(cleaned.height(), 2);
}

#[test]
fn removes_personal_columns_by_category_without_touching_row_audit() {
    let frame = df![
        "email" => &["ana@example.com", "luis@example.com"],
        "phone" => &["555-0100", "555-0101"],
        "address" => &["Calle 1", "Calle 2"],
        "name" => &["Ana", "Luis"],
        "_cambios" => &[Some(""), Some("" )],
        "amount" => &[10_i64, 20]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_personal_columns_from_frame(&frame)
        .expect("las columnas personales deben poder retirarse");
    assert_eq!(removed_columns, vec!["email", "phone", "address", "name"]);
    assert_eq!(cleaned.get_column_names(), vec!["_cambios", "amount"]);
    assert_eq!(cleaned.height(), 2);
}

#[test]
fn masks_personal_values_without_touching_identifiers_or_row_audit() {
    let frame = df![
        "email" => &[Some("ana@example.com"), None::<&str>],
        "phone" => &["555-0100", "555-0101"],
        "address" => &["Calle 1", "Calle 2"],
        "name" => &["Ana", "Luis"],
        "customer_id" => &["a-1", "b-2"],
        "_cambios" => &[Some(""), Some("" )],
        "amount" => &[10_i64, 20]
    ]
    .unwrap();

    let (masked, changed_cell_count, changed_column_count) =
        mask_personal_values_from_frame(&frame)
            .expect("los valores personales deben poder protegerse");
    assert_eq!(changed_cell_count, 7);
    assert_eq!(changed_column_count, 4);
    assert_eq!(
        masked.column("email").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(masked.column("email").unwrap().str().unwrap().get(1), None);
    assert_eq!(
        masked.column("phone").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        masked.column("address").unwrap().str().unwrap().get(1),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        masked.column("name").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        masked.column("customer_id").unwrap().str().unwrap().get(0),
        Some("a-1")
    );
    assert_eq!(
        masked.column("_cambios").unwrap().str().unwrap().get(0),
        Some("")
    );
    assert_eq!(
        masked.column("amount").unwrap().i64().unwrap().get(0),
        Some(10)
    );
}

#[test]
fn masking_personal_values_is_idempotent_for_redacted_and_null_cells() {
    let frame = df![
        "email" => &[Some(REDACTED_VALUE), None::<&str>],
        "name" => &[Some("Luis"), None::<&str>],
        "amount" => &[1_i64, 2]
    ]
    .unwrap();

    let (masked, changed_cell_count, changed_column_count) =
        mask_personal_values_from_frame(&frame)
            .expect("la máscara debe poder repetirse sin cambiar lo ya protegido");
    assert_eq!(changed_cell_count, 1);
    assert_eq!(changed_column_count, 1);
    assert_eq!(
        masked.column("email").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
    assert_eq!(
        masked.column("name").unwrap().str().unwrap().get(0),
        Some(REDACTED_VALUE)
    );
}

#[test]
fn keeps_one_personal_column_when_all_usable_columns_are_personal() {
    let frame = df![
        "email" => &["ana@example.com", "luis@example.com"],
        "nombre" => &["Ana", "Luis"]
    ]
    .unwrap();

    let (cleaned, removed_columns) =
        remove_personal_columns_from_frame(&frame).expect("el dataset debe conservar una columna");
    assert_eq!(removed_columns, vec!["email"]);
    assert_eq!(cleaned.get_column_names(), vec!["nombre"]);
    assert_eq!(cleaned.width(), 1);
}

#[test]
fn removes_columns_at_or_above_eighty_percent_null_but_not_empty_or_below_threshold() {
    let frame = df![
        "id" => &[1_i64, 2, 3, 4, 5],
        "high" => &[Some("ok"), None, None, None, None],
        "below" => &[Some("a"), Some("b"), None, None, None],
        "empty" => &[None::<String>, None, None, None, None]
    ]
    .unwrap();

    let (cleaned, removed_columns) = remove_high_null_columns_from_frame(&frame)
        .expect("las columnas con alta nulidad deben poder eliminarse");
    assert_eq!(removed_columns, vec!["high"]);
    assert_eq!(cleaned.get_column_names(), vec!["id", "below", "empty"]);

    let all_high = df![
        "first" => &[Some("ok"), None, None, None, None],
        "second" => &[Some("ok"), None, None, None, None]
    ]
    .unwrap();
    let (kept, removed) = remove_high_null_columns_from_frame(&all_high)
        .expect("el dataset debe conservar una columna");
    assert_eq!(removed.len(), 1);
    assert_eq!(kept.width(), 1);
    assert_eq!(kept.height(), 5);
}

#[test]
fn normalizes_known_text_sentinels_to_null_without_touching_other_types() {
    let frame = df![
        "status" => &[Some("N/A"), Some("Normal"), None, Some("Sin datos"), Some("n/a")],
        "amount" => &[1_i64, 2, 3, 4, 5]
    ]
    .unwrap();

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    assert_eq!(profile.columns[0].sentinel_count, Some(3));
    assert_eq!(profile.columns[1].sentinel_count, None);

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        clean_text_columns(&frame, None, TextCleaningMode::Sentinels)
            .expect("los centinelas deben poder normalizarse");
    let values = cleaned
        .column("status")
        .expect("la columna debe conservarse")
        .str()
        .expect("la columna debe seguir siendo texto");

    assert_eq!(affected_rows, 3);
    assert_eq!(changed_cells, 3);
    assert_eq!(changed_columns[0].name, "status");
    assert_eq!(values.get(0), None);
    assert_eq!(values.get(1), Some("Normal"));
    assert_eq!(values.get(2), None);
    assert_eq!(values.get(3), None);
    assert_eq!(values.get(4), None);
    assert_eq!(
        cleaned.column("amount").unwrap().i64().unwrap().get(0),
        Some(1)
    );
}

#[test]
fn repairs_unambiguous_utf8_mojibake_without_touching_other_types() {
    let frame = df![
        "city" => &[Some("BogotÃ¡"), Some("â€™"), Some("Santo Domingo"), None::<&str>],
        "amount" => &[1_i64, 2, 3, 4]
    ]
    .unwrap();

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    assert_eq!(profile.columns[0].encoding_issue_count, Some(2));
    assert_eq!(profile.columns[1].encoding_issue_count, None);

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        clean_text_columns(&frame, None, TextCleaningMode::FixEncoding)
            .expect("la codificación debe poder corregirse");
    let city = cleaned.column("city").unwrap().str().unwrap();

    assert_eq!(affected_rows, 2);
    assert_eq!(changed_cells, 2);
    assert_eq!(changed_columns[0].name, "city");
    assert_eq!(city.get(0), Some("Bogotá"));
    assert_eq!(city.get(1), Some("’"));
    assert_eq!(city.get(2), Some("Santo Domingo"));
    assert_eq!(city.get(3), None);
    assert_eq!(
        cleaned.column("amount").unwrap().i64().unwrap().get(0),
        Some(1)
    );
}

#[test]
fn nullifies_invalid_values_for_a_confident_suggested_type() {
    let frame = df![
        "created_at" => &[
            Some("2024-01-01"), Some("2024-01-02"), Some("2024-01-03"),
            Some("2024-01-04"), Some("2024-01-05"), Some("2024-01-06"),
            Some("2024-01-07"), Some("2024-01-08"), Some("2024-01-09"),
            Some("sin fecha"),
        ],
        "note" => &[Some("keep"), Some("keep"), Some("leave"), Some("leave"), Some("leave"), Some("leave"), Some("leave"), Some("leave"), Some("leave"), Some("leave")]
    ]
    .unwrap();

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    assert_eq!(profile.columns[0].suggested_type, Some("date".to_owned()));
    assert_eq!(profile.columns[0].invalid_type_count, Some(1));

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        clean_text_columns(&frame, None, TextCleaningMode::NullifyInvalidTypes)
            .expect("los tipos incompatibles deben poder apartarse");
    let dates = cleaned.column("created_at").unwrap().str().unwrap();
    let notes = cleaned.column("note").unwrap().str().unwrap();

    assert_eq!(affected_rows, 1);
    assert_eq!(changed_cells, 1);
    assert_eq!(changed_columns[0].name, "created_at");
    // QA-03: a value made empty is always reported, never lost silently.
    assert_eq!(changed_columns[0].nullified_cell_count, 1);
    assert_eq!(dates.get(0), Some("2024-01-01"));
    assert_eq!(dates.get(9), None);
    assert_eq!(notes.get(0), Some("keep"));
}

#[test]
fn suggested_type_threshold_is_fixed_at_ninety_percent() {
    // QA-03: the border of the "convert detected" suggestion, pinned on both sides.
    use super::profile_engine::suggest_text_type;
    assert_eq!(suggest_text_type(100, 0, 0, 0, 89), (None, None, None));
    assert_eq!(
        suggest_text_type(100, 0, 0, 0, 90),
        (Some("date"), Some(90.0), Some(10))
    );
    assert_eq!(
        suggest_text_type(100, 0, 0, 0, 91),
        (Some("date"), Some(91.0), Some(9))
    );
    assert_eq!(
        suggest_text_type(100, 0, 100, 0, 0),
        (Some("integer"), Some(100.0), Some(0))
    );
    assert_eq!(suggest_text_type(2, 0, 2, 0, 0), (None, None, None));
}

#[test]
fn imputes_repeated_text_and_lower_median_numeric_nuls_only() {
    let frame = df![
        "status" => &[Some("ok"), None, Some("ok"), Some("review")],
        "amount" => &[Some(10_i64), None, Some(20), Some(30)],
        "notes" => &[Some(""), None, Some("draft"), Some("ready")]
    ]
    .unwrap();

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        impute_missing_values_in_frame(&frame)
            .expect("los nulos imputables deben poder completarse");
    let status = cleaned.column("status").unwrap().str().unwrap();
    let amount = cleaned.column("amount").unwrap().i64().unwrap();
    let notes = cleaned.column("notes").unwrap().str().unwrap();

    assert_eq!(affected_rows, 1);
    assert_eq!(changed_cells, 2);
    assert_eq!(changed_columns.len(), 2);
    assert_eq!(status.get(1), Some("ok"));
    assert_eq!(amount.get(1), Some(20));
    assert_eq!(notes.get(1), None);
}

#[test]
fn update_by_key_refuses_a_key_the_privacy_protects() {
    // AUD-021: a masked or hashed key would never match the target rows.
    let resolve = |key: &str| -> SqlServerScriptOptions {
        serde_json::from_str(&format!(
            r#"{{"schema":"ventas","table":"t","mode":"upsert","keyColumns":["{key}"],"textSize":"max"}}"#
        ))
        .unwrap()
    };
    let personal = resolve("email");
    for mode in [PrivacyMode::Mask, PrivacyMode::Hash] {
        let error = export_io::ensure_keys_are_not_protected(Some(&personal), mode).unwrap_err();
        assert!(error.contains("«email»"), "{error}");
    }
    export_io::ensure_keys_are_not_protected(Some(&personal), PrivacyMode::None).unwrap();
    export_io::ensure_keys_are_not_protected(Some(&resolve("sku")), PrivacyMode::Mask).unwrap();
}

#[test]
fn privacy_signal_matches_words_not_fragments() {
    // LIM-10: short words count only as whole words of the column name.
    use super::profile_engine::privacy_signal;
    for name in [
        "hotel",
        "intelligence",
        "hostel",
        "filename",
        "hostname",
        "gmail_ok",
        "sheet_name",
    ] {
        assert_eq!(privacy_signal(name), None, "{name}");
    }
    for (name, signal) in [
        ("email", "email"),
        ("e-mail", "email"),
        ("correo_cliente", "email"),
        ("clientEmail", "email"),
        ("tel", "phone"),
        ("tel_movil", "phone"),
        ("phoneNumber", "phone"),
        ("telefono", "phone"),
        ("direccion", "address"),
        ("customer_name", "name"),
        ("firstName", "name"),
        ("nombre", "name"),
        ("cliente_id", "identifier"),
    ] {
        assert_eq!(privacy_signal(name), Some(signal), "{name}");
    }
}

#[test]
fn normalizes_boolean_aliases_and_profiles_privacy_signals() {
    let frame = df![
        "active" => &[Some("YES"), Some("no"), Some("true"), Some("sí")],
        "email_address" => &[Some("a@example.com"), Some("b@example.com"), Some("c@example.com"), Some("d@example.com")],
        "customer_id" => &[Some("1"), Some("2"), Some("3"), Some("4")]
    ]
    .unwrap();

    let profile = profile_dataset(&frame).expect("el perfil debe calcularse");
    assert_eq!(
        profile.columns[0].suggested_type,
        Some("boolean".to_owned())
    );
    assert_eq!(profile.columns[0].type_match_percentage, Some(100.0));
    assert_eq!(profile.columns[1].privacy_signal, Some("email".to_owned()));
    assert_eq!(
        profile.columns[2].privacy_signal,
        Some("identifier".to_owned())
    );

    let (cleaned, rows, cells, columns) =
        clean_text_columns(&frame, None, TextCleaningMode::Booleans)
            .expect("los alias booleanos deben poder normalizarse");
    let active = cleaned.column("active").unwrap().str().unwrap();
    assert_eq!(active.get(0), Some("true"));
    assert_eq!(active.get(1), Some("false"));
    assert_eq!(active.get(2), Some("true"));
    assert_eq!(active.get(3), Some("true"));
    assert_eq!(rows, 3);
    assert_eq!(cells, 3);
    assert_eq!(columns[0].name, "active");
    assert_eq!(columns[0].changed_cell_count, 3);
}

#[test]
fn activates_row_audit_and_appends_future_change_labels() {
    let path = temporary_csv("value\n1\n2\n");
    let (original, _) = load_csv(&path).expect("el CSV debe cargar");
    let mut dataset = loaded_dataset(path.path_buf(), original);
    let (audited, added) = add_audit_column_to_frame(&dataset.frame)
        .expect("la columna de auditoría debe poder añadirse");
    assert!(added);
    publish_candidate(&mut dataset, audited, "Activar trazabilidad por fila")
        .expect("la activación debe publicarse");
    assert_eq!(
        dataset
            .frame
            .column("_cambios")
            .unwrap()
            .str()
            .unwrap()
            .get(0),
        None
    );

    let mut changed = dataset.frame.clone();
    changed
        .replace("value", Column::new("value".into(), ["3", "2"]))
        .expect("el cambio de prueba debe aplicarse");
    publish_candidate(&mut dataset, changed, "Normalizar booleanos")
        .expect("el cambio posterior debe publicarse");
    let audit = dataset.frame.column("_cambios").unwrap().str().unwrap();
    assert_eq!(audit.get(0), Some("Normalizar booleanos"));
    assert_eq!(audit.get(1), Some("Normalizar booleanos"));
}

#[test]
fn normalizes_column_names_and_resolves_collisions_deterministically() {
    let path = temporary_csv("Año Venta,ano-venta,2025 Total,/\n1,2,3,4\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (names, renames) = normalized_column_names(&frame);

    assert_eq!(
        names,
        vec!["ano_venta", "ano_venta_2", "col_2025_total", "unnamed"]
    );
    assert_eq!(renames.len(), 4);
    assert_eq!(renames[0].from, "Año Venta");
    assert_eq!(renames[0].to, "ano_venta");
    assert_eq!(renames[1].to, "ano_venta_2");
}

#[test]
fn trims_text_without_changing_internal_spaces_case_accents_or_nulls() {
    let path = temporary_csv("city,note\n\" Bogotá \",\"A  B\"\nLima,\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (cleaned, rows, cells, columns) = clean_text_columns(&frame, None, TextCleaningMode::Trim)
        .expect("los espacios deben limpiarse");
    let page = dataset_page(&cleaned, 0, 50).expect("la vista previa debe generarse");

    assert_eq!(page.rows[0][0].as_deref(), Some("Bogotá"));
    assert_eq!(page.rows[0][1].as_deref(), Some("A  B"));
    assert_eq!(page.rows[1][1], None);
    assert_eq!(rows, 1);
    assert_eq!(cells, 1);
    assert_eq!(columns[0].name, "city");
    assert_eq!(columns[0].changed_cell_count, 1);
}

#[test]
fn normalizes_selected_text_and_preserves_unselected_columns() {
    let path = temporary_csv("city,code\n\"  BOGOTÁ\tNORTE  \",\" Ab C \"\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let selected = vec!["city".to_owned()];

    let (cleaned, rows, cells, columns) = clean_text_columns(
        &frame,
        Some(&selected),
        TextCleaningMode::Normalize {
            remove_accents: true,
        },
    )
    .expect("el texto seleccionado debe normalizarse");
    let page = dataset_page(&cleaned, 0, 50).expect("la vista previa debe generarse");

    assert_eq!(page.rows[0][0].as_deref(), Some("bogota norte"));
    assert_eq!(page.rows[0][1].as_deref(), Some(" Ab C "));
    assert_eq!(rows, 1);
    assert_eq!(cells, 1);
    assert_eq!(columns.len(), 1);
}

#[test]
fn undo_and_redo_restore_disk_backed_revisions() {
    let path = temporary_csv("city\nSanto Domingo\nSantiago\nSantiago\n");
    let (original, _) = load_csv(&path).expect("el CSV debe cargar");
    let (cleaned, _) = remove_duplicate_rows(&original).expect("los duplicados deben eliminarse");
    let mut dataset = loaded_dataset(path.path_buf(), original.clone());
    publish_candidate(&mut dataset, cleaned, "Eliminar filas duplicadas").unwrap();
    assert!(dataset.source_path.is_none());
    dataset.profile = Some(profile_dataset(&original).expect("el perfil debe existir"));

    let undone = undo_dataset(&mut dataset).expect("el cambio debe deshacerse");
    assert_eq!(undone.dataset.row_count, 3);
    assert!(!undone.history.can_undo);
    assert!(undone.history.can_redo);
    assert!(dataset.profile.is_none());

    let redone = redo_dataset(&mut dataset).expect("el cambio debe rehacerse");
    assert_eq!(redone.dataset.row_count, 2);
    assert!(redone.history.can_undo);
    assert!(!redone.history.can_redo);
    assert!(redo_dataset(&mut dataset).is_err());
}

#[test]
fn source_backed_undo_and_redo_restore_schema_and_page_without_materializing_rows() {
    let path = temporary_csv("city\nSanto Domingo\nSantiago\nSantiago\n");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse diferida");
    let file_size_bytes = fs::metadata(&path).unwrap().len();
    let history = HistoryManager::deferred().unwrap();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };

    let mutation = remove_duplicates_source_backed(&mut dataset)
        .unwrap()
        .expect("la deduplicación source-backed debe publicarse");
    assert_eq!(mutation.affected_row_count, 1);
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, 2);
    assert!(dataset.history.snapshots_enabled);

    let undone = undo_dataset(&mut dataset).expect("el cambio source-backed debe deshacerse");
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, 3);
    assert_eq!(undone.dataset.rows[0][0].as_deref(), Some("Santo Domingo"));
    assert!(undone.history.can_redo);
    assert!(current_duckdb_file_source(&dataset).is_some());

    let redone = redo_dataset(&mut dataset).expect("el cambio source-backed debe rehacerse");
    assert!(dataset.source_backed);
    assert_eq!(dataset.frame.height(), 0);
    assert_eq!(dataset.row_count, 2);
    assert_eq!(redone.dataset.rows[1][0].as_deref(), Some("Santiago"));
    assert!(!redone.history.can_redo);
}

#[test]
fn restored_project_keeps_original_file_name_across_changes_and_history() {
    let path = temporary_csv("city\nSanto Domingo\nSantiago\nSantiago\n");
    let (original, _) = load_csv(&path).expect("el CSV debe cargar");
    let (cleaned, _) = remove_duplicate_rows(&original).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), original);
    dataset.source_path = None;
    dataset.file_name = "ventas originales.xlsx".to_owned();

    let changed = publish_candidate(&mut dataset, cleaned, "Eliminar duplicados").unwrap();
    let undone = undo_dataset(&mut dataset).unwrap();
    let redone = redo_dataset(&mut dataset).unwrap();

    assert_eq!(changed.file_name, "ventas originales.xlsx");
    assert_eq!(undone.dataset.file_name, "ventas originales.xlsx");
    assert_eq!(redone.dataset.file_name, "ventas originales.xlsx");
}

#[test]
fn history_supports_multiple_steps_and_truncates_redo_only_on_real_branch() {
    let path = temporary_csv("value\n1\n");
    let (original, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), original);
    for (value, label) in [(2_i64, "Paso dos"), (3, "Paso tres")] {
        let candidate =
            DataFrame::new(1, vec![Series::new("value".into(), [value]).into()]).unwrap();
        publish_candidate(&mut dataset, candidate, label).unwrap();
    }
    assert_eq!(dataset.history.state().entry_count, 3);
    undo_dataset(&mut dataset).unwrap();
    assert!(dataset.history.state().can_redo);

    // Una receta sin cambios no crea una etapa ni elimina la rama de rehacer.
    let result = apply_recipe_to_dataset(&mut dataset, &TransformRecipe::default()).unwrap();
    assert!(!result.changed);
    assert_eq!(dataset.history.state().entry_count, 3);
    assert!(dataset.history.state().can_redo);

    let branch = DataFrame::new(1, vec![Series::new("value".into(), [4_i64]).into()]).unwrap();
    publish_candidate(&mut dataset, branch, "Rama nueva").unwrap();
    let state = dataset.history.state();
    assert_eq!(state.entry_count, 3);
    assert_eq!(state.current_index, 2);
    assert!(!state.can_redo);
    assert_eq!(state.entries[2].label, "Rama nueva");
}

#[test]
fn history_evicts_old_snapshots_by_count_and_disables_an_oversize_snapshot() {
    let original = DataFrame::new(1, vec![Series::new("value".into(), [0_i64]).into()]).unwrap();
    let mut limited = HistoryManager::with_limits(&original, 3, u64::MAX).unwrap();
    for value in 1_i64..=4 {
        let frame = DataFrame::new(1, vec![Series::new("value".into(), [value]).into()]).unwrap();
        limited.record(&frame, &format!("Paso {value}")).unwrap();
    }
    let state = limited.state();
    assert_eq!(state.entry_count, 3);
    assert_eq!(state.current_index, 2);
    assert_eq!(state.entries[0].label, "Dataset original");
    assert_eq!(state.entries[1].label, "Paso 3");
    assert_eq!(state.retired_count, 2);

    let exact_snapshot_budget = HistoryManager::with_limits(&original, 12, u64::MAX)
        .unwrap()
        .disk_bytes();
    let mut budgeted = HistoryManager::with_limits(&original, 12, exact_snapshot_budget).unwrap();
    budgeted
        .record(&original, "Dentro del presupuesto")
        .unwrap();
    let state = budgeted.state();
    assert!(state.snapshots_enabled);
    assert_eq!(state.entry_count, 1);
    assert_eq!(state.entries[0].label, "Dentro del presupuesto");
    assert!(state.disk_bytes <= exact_snapshot_budget);

    let disabled = HistoryManager::with_limits(&original, 12, 0).unwrap();
    let state = disabled.state();
    assert!(!state.snapshots_enabled);
    assert!(!state.can_undo);
    assert_eq!(state.entry_count, 1);
    assert_eq!(state.disk_bytes, 0);
    assert!(state.degraded_reason.unwrap().contains("supera el límite"));
}

#[test]
fn corrupt_restore_and_snapshot_io_failure_leave_dataset_and_cursor_unchanged() {
    let path = temporary_csv("value\n1\n");
    let (original, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), original.clone());
    let changed = DataFrame::new(1, vec![Series::new("value".into(), [2_i64]).into()]).unwrap();
    publish_candidate(&mut dataset, changed, "Cambio").unwrap();
    let before = dataset.frame.clone();
    let cursor = dataset.history.cursor;
    fs::write(&dataset.history.entries[0].path, b"not parquet").unwrap();
    assert!(undo_dataset(&mut dataset).is_err());
    assert_eq!(dataset.history.cursor, cursor);
    assert!(dataset.frame.equals_missing(&before));

    let fresh_path = temporary_csv("value\n1\n");
    let (fresh, _) = load_csv(&fresh_path).unwrap();
    let mut io_failure = loaded_dataset(fresh_path.path_buf(), fresh.clone());
    // Release the session lock (DAT-04) so the folder can disappear.
    io_failure.history._lock = tempfile::tempfile().unwrap();
    fs::remove_dir_all(io_failure.history.directory.path()).unwrap();
    let candidate = DataFrame::new(1, vec![Series::new("value".into(), [9_i64]).into()]).unwrap();
    assert!(publish_candidate(&mut io_failure, candidate, "No publicable").is_err());
    assert!(io_failure.frame.equals_missing(&fresh));
    assert_eq!(io_failure.history.cursor, 0);
}

#[test]
fn replacing_a_loaded_dataset_removes_the_previous_snapshot_directory() {
    let first_path = temporary_csv("value\n1\n");
    let second_path = temporary_csv("value\n2\n");
    let (first, _) = load_csv(&first_path).unwrap();
    let (second, _) = load_csv(&second_path).unwrap();
    let mut current = Some(loaded_dataset(first_path.path_buf(), first));
    let old_directory = current
        .as_ref()
        .unwrap()
        .history
        .directory
        .path()
        .to_path_buf();
    assert!(old_directory.exists());
    current = Some(loaded_dataset(second_path.path_buf(), second));
    assert!(!old_directory.exists());
    drop(current);
}

#[test]
fn applies_safe_corrections_in_one_candidate_frame() {
    let path = temporary_csv("Año Venta,city\n\"  uno \",\" Bogotá \"\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (corrected, rows, cells, removed, renames) =
        safe_corrected_frame(&frame, true, true, false, false)
            .expect("las correcciones deben aplicarse");
    let page = dataset_page(&corrected, 0, 50).expect("la vista previa debe generarse");

    assert_eq!(
        corrected
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["ano_venta", "city"]
    );
    assert_eq!(page.rows[0][1].as_deref(), Some("Bogotá"));
    assert_eq!(rows, 1);
    assert_eq!(cells, 2);
    assert_eq!(removed, 0);
    assert_eq!(renames.len(), 1);
    assert_eq!(renames[0].to, "ano_venta");
    assert_eq!(page.rows[0][0].as_deref(), Some("uno"));

    let mut dataset = loaded_dataset(path.path_buf(), frame);
    publish_candidate(&mut dataset, corrected, "Aplicar correcciones recomendadas")
        .expect("la candidata combinada debe publicarse una sola vez");
    assert_eq!(dataset.history.cursor, 1);
    assert_eq!(dataset.history.entries.len(), 2);
}

#[test]
fn safe_correction_options_apply_individually_or_not_at_all() {
    let path = temporary_csv("Año Venta,city\n\"  uno \",\" Bogotá \"\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (trimmed, trim_rows, trim_cells, trim_removed, trim_renames) =
        safe_corrected_frame(&frame, true, false, false, false)
            .expect("se debe poder recortar texto");
    assert_eq!(
        trimmed
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["Año Venta", "city"]
    );
    assert_eq!(
        trimmed.column("city").unwrap().str().unwrap().get(0),
        Some("Bogotá")
    );
    assert_eq!(trim_rows, 1);
    assert_eq!(trim_cells, 2);
    assert_eq!(trim_removed, 0);
    assert!(trim_renames.is_empty());

    let (normalized, normalize_rows, normalize_cells, normalize_removed, normalize_renames) =
        safe_corrected_frame(&frame, false, true, false, false)
            .expect("se deben poder normalizar encabezados");
    assert_eq!(
        normalized
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["ano_venta", "city"]
    );
    assert_eq!(
        normalized.column("city").unwrap().str().unwrap().get(0),
        Some(" Bogotá ")
    );
    assert_eq!(normalize_rows, 0);
    assert_eq!(normalize_cells, 0);
    assert_eq!(normalize_removed, 0);
    assert_eq!(normalize_renames.len(), 1);

    let (unchanged, no_op_rows, no_op_cells, no_op_removed, no_op_renames) =
        safe_corrected_frame(&frame, false, false, false, false)
            .expect("el plan vacío debe ser válido");
    assert!(unchanged.equals_missing(&frame));
    assert_eq!(no_op_rows, 0);
    assert_eq!(no_op_cells, 0);
    assert_eq!(no_op_removed, 0);
    assert!(no_op_renames.is_empty());
}

#[test]
fn safe_correction_plan_trims_then_removes_exact_duplicates_stably() {
    let frame = df![
        "city" => &[" Ana ", "Ana", "Luis"],
        "value" => &[1_i64, 1, 2]
    ]
    .unwrap();

    let (corrected, affected_rows, changed_cells, removed_rows, renames) =
        safe_corrected_frame(&frame, true, false, false, true)
            .expect("el plan debe recortar y deduplicar como una operación");

    assert_eq!(affected_rows, 1);
    assert_eq!(changed_cells, 1);
    assert_eq!(removed_rows, 1);
    assert!(renames.is_empty());
    assert_eq!(corrected.height(), 2);
    assert_eq!(
        corrected.column("city").unwrap().str().unwrap().get(0),
        Some("Ana")
    );
    assert_eq!(
        corrected.column("city").unwrap().str().unwrap().get(1),
        Some("Luis")
    );
}

#[test]
fn safe_corrections_count_trim_and_sentinels_once_per_source_cell() {
    let path =
        temporary_csv("city,notes\n\" Bogotá \",\" N/A \"\n\" Santo Domingo \",keep\nplain,null\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");

    let (corrected, affected_rows, changed_cells, removed_rows, renames) =
        safe_corrected_frame(&frame, true, false, true, false)
            .expect("el recorte y los centinelas deben formar una sola candidata");
    assert_eq!(changed_cells, 4);
    assert_eq!(affected_rows, 3);
    assert_eq!(removed_rows, 0);
    assert!(renames.is_empty());
    assert_eq!(
        corrected.column("city").unwrap().str().unwrap().get(0),
        Some("Bogotá")
    );
    assert_eq!(
        corrected.column("notes").unwrap().str().unwrap().get(0),
        None
    );
    assert_eq!(
        corrected.column("city").unwrap().str().unwrap().get(1),
        Some("Santo Domingo")
    );
    assert_eq!(
        corrected.column("notes").unwrap().str().unwrap().get(2),
        None
    );

    let mut dataset = loaded_dataset(path.path_buf(), frame.clone());
    publish_candidate(&mut dataset, corrected, "Aplicar correcciones recomendadas")
        .expect("la candidata completa debe publicarse de una vez");
    assert_eq!(dataset.history.entries.len(), 2);
    assert_eq!(dataset.history.cursor, 1);

    let (unchanged, no_op_rows, no_op_cells, no_op_removed, no_op_renames) =
        safe_corrected_frame(&frame, false, false, false, false)
            .expect("el plan sin opciones debe ser válido");
    assert!(unchanged.equals_missing(&frame));
    assert_eq!(no_op_rows, 0);
    assert_eq!(no_op_cells, 0);
    assert_eq!(no_op_removed, 0);
    assert!(no_op_renames.is_empty());
    assert_eq!(
        unchanged.column("notes").unwrap().str().unwrap().get(0),
        Some(" N/A ")
    );
}

#[test]
fn loads_parquet_preserving_schema_nulls_and_unicode() {
    let source = temporary_csv("city,value\nSanto Domingo,10\nBogotá,\n");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let parquet = directory.path().join("dataset.parquet");
    export_frame_atomic(&frame, &parquet, ExportFormat::Parquet, |_, _| {}, || false)
        .expect("el Parquet debe escribirse");
    let mut updates = Vec::new();

    let (loaded, preview) = load_dataset_with_progress(
        &parquet,
        |stage, percent| updates.push((stage, percent)),
        || false,
    )
    .expect("el Parquet debe cargarse");

    assert_eq!(loaded.dtypes(), frame.dtypes());
    assert_eq!(preview.file_name, "dataset.parquet");
    assert_eq!(preview.row_count, 2);
    assert_eq!(preview.rows[1][0].as_deref(), Some("Bogotá"));
    assert_eq!(preview.rows[1][1], None);
    assert_eq!(updates.first(), Some(&("Validando archivo", 10)));
    assert_eq!(updates.last(), Some(&("Preparando sesión", 95)));
}

#[test]
fn loads_tsv_with_tabs_and_preserves_lexical_values() {
    let path = temporary_delimited(
        "tsv",
        "id\tdescription\tamount\n00123\t\"Santo Domingo, RD\"\t1.00\n18446744073709551616\tBogotá\t\n",
    );

    let (frame, preview) =
        load_dataset_with_progress(&path, |_, _| {}, || false).expect("el TSV debe cargar");

    assert!(frame
        .dtypes()
        .iter()
        .all(|kind| *kind == polars::prelude::DataType::String));
    assert_eq!(preview.rows[0][0].as_deref(), Some("00123"));
    assert_eq!(preview.rows[0][1].as_deref(), Some("Santo Domingo, RD"));
    assert_eq!(preview.rows[0][2].as_deref(), Some("1.00"));
    assert_eq!(preview.rows[1][0].as_deref(), Some("18446744073709551616"));
    assert_eq!(preview.rows[1][2], None);
}

#[test]
fn detects_semicolon_csv_and_ignores_delimiters_inside_quotes() {
    let path = temporary_delimited(
        "csv",
        "id;place;amount\n00123;\"Santo Domingo, RD\";1.00\n00007;Santiago;2.50\n",
    );

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el CSV con punto y coma debe cargar");

    assert!(frame.dtypes().iter().all(|kind| *kind == DataType::String));
    assert_eq!(preview.column_count, 3);
    assert_eq!(preview.rows[0][0].as_deref(), Some("00123"));
    assert_eq!(preview.rows[0][1].as_deref(), Some("Santo Domingo, RD"));
    assert_eq!(preview.rows[0][2].as_deref(), Some("1.00"));
}

#[test]
fn accepts_utf8_bom_without_including_it_in_the_header() {
    let path = temporary_delimited("csv", "\u{feff}id;city\n001;Santo Domingo\n002;Santiago\n");

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el CSV UTF-8 con BOM debe cargar");

    assert_eq!(frame.get_column_names()[0].as_str(), "id");
    assert_eq!(preview.rows[0][0].as_deref(), Some("001"));
}

#[test]
fn preserves_bom_quoted_record_newlines_delimiters_and_lexical_values() {
    let path = temporary_delimited_bytes(
        "csv",
        b"\xEF\xBB\xBFid;memo;amount\r\n001;\"first line, with comma\nsecond; with semicolon\";1.00\r\n002;plain;2.50\r\n",
    );

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el CSV con BOM y campos citados debe cargar");

    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["id", "memo", "amount"]
    );
    assert_eq!(frame.height(), 2);
    assert_eq!(frame.width(), 3);
    assert!(frame.dtypes().iter().all(|kind| *kind == DataType::String));
    assert_eq!(
        preview.rows,
        vec![
            vec![
                Some("001".to_owned()),
                Some("first line, with comma\nsecond; with semicolon".to_owned()),
                Some("1.00".to_owned()),
            ],
            vec![
                Some("002".to_owned()),
                Some("plain".to_owned()),
                Some("2.50".to_owned()),
            ],
        ]
    );
}

#[test]
fn detects_pipe_delimited_txt_without_numeric_inference() {
    let path = temporary_delimited(
        "txt",
        "code|description|amount\n0001|alpha|1.00\n0002|beta|2.50\n",
    );

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el TXT delimitado debe cargar");

    assert!(frame.dtypes().iter().all(|kind| *kind == DataType::String));
    assert_eq!(preview.column_count, 3);
    assert_eq!(preview.rows[0][0].as_deref(), Some("0001"));
    assert_eq!(preview.rows[0][2].as_deref(), Some("1.00"));
}

#[test]
fn rejects_invalid_utf8_instead_of_replacing_characters() {
    let path = temporary_delimited_bytes("csv", b"id,city\n001,Santo Domingo\n002,Bogot\xe1\n");

    let error = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect_err("los bytes que no son UTF-8 deben rechazarse");

    // Still rejected, never replaced silently; since RV20 the rejection is the
    // structured Windows-1252 proposal with a decoded example.
    assert_eq!(
        error.strip_prefix(LEGACY_ENCODING_PREFIX),
        Some("002,Bogotá"),
        "{error}"
    );
}

#[test]
fn converts_spreadsheet_range_with_unique_headers_and_safe_types() {
    let mut range = Range::<Data>::new((0, 0), (2, 3));
    range.set_value((0, 0), Data::String("id".to_owned()));
    range.set_value((0, 1), Data::String("id".to_owned()));
    range.set_value((0, 2), Data::Empty);
    range.set_value((0, 3), Data::String("active".to_owned()));
    range.set_value((1, 0), Data::Int(1));
    range.set_value((2, 0), Data::Int(2));
    range.set_value((1, 1), Data::String("001".to_owned()));
    range.set_value((2, 1), Data::Error(calamine::CellErrorType::Div0));
    range.set_value((1, 2), Data::Float(1.5));
    range.set_value((2, 2), Data::Empty);
    range.set_value((1, 3), Data::Bool(true));
    range.set_value((2, 3), Data::Bool(false));

    let frame = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::FirstRow)
        .expect("la hoja debe convertirse");
    assert_eq!(frame.height(), 2);
    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["id", "id_2", "column_3", "active"]
    );
    assert_eq!(frame.dtypes()[0], polars::prelude::DataType::Int64);
    assert_eq!(frame.dtypes()[1], polars::prelude::DataType::String);
    assert_eq!(frame.dtypes()[2], polars::prelude::DataType::Float64);
    assert_eq!(frame.dtypes()[3], polars::prelude::DataType::Boolean);
    let page = dataset_page(&frame, 0, 50).expect("debe generarse la vista previa");
    assert_eq!(page.rows[0][1].as_deref(), Some("001"));
    assert_eq!(page.rows[1][1].as_deref(), Some("#DIV/0!"));
}

#[test]
fn generates_spreadsheet_headers_without_consuming_the_first_row() {
    let mut range = Range::<Data>::new((0, 0), (1, 1));
    range.set_value((0, 0), Data::String("001".to_owned()));
    range.set_value((0, 1), Data::String("Santo Domingo".to_owned()));
    range.set_value((1, 0), Data::String("002".to_owned()));
    range.set_value((1, 1), Data::String("Santiago".to_owned()));

    let frame = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::Generated)
        .expect("la hoja debe usar encabezados generados");

    assert_eq!(frame.height(), 2);
    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["column_1", "column_2"]
    );
    let page = dataset_page(&frame, 0, 50).expect("debe conservar la primera fila");
    assert_eq!(page.rows[0][0].as_deref(), Some("001"));
    assert_eq!(page.rows[0][1].as_deref(), Some("Santo Domingo"));
}

#[test]
fn preserves_repeated_spreadsheet_header_rows_as_data() {
    let mut range = Range::<Data>::new((0, 0), (2, 1));
    range.set_value((0, 0), Data::String("id".to_owned()));
    range.set_value((0, 1), Data::String("city".to_owned()));
    range.set_value((1, 0), Data::String("id".to_owned()));
    range.set_value((1, 1), Data::String("city".to_owned()));
    range.set_value((2, 0), Data::String("001".to_owned()));
    range.set_value((2, 1), Data::String("Santo Domingo".to_owned()));

    let frame = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::FirstRow)
        .expect("la primera fila debe ser el único encabezado");
    let page = dataset_page(&frame, 0, 50).expect("debe conservarse la fila repetida");

    assert_eq!(frame.height(), 2);
    assert_eq!(
        page.rows,
        vec![
            vec![Some("id".to_owned()), Some("city".to_owned())],
            vec![Some("001".to_owned()), Some("Santo Domingo".to_owned())],
        ]
    );
}

#[test]
fn preserves_ambiguous_date_looking_spreadsheet_text_without_parsing_it() {
    let mut range = Range::<Data>::new((0, 0), (2, 0));
    range.set_value((0, 0), Data::String("fecha".to_owned()));
    range.set_value((1, 0), Data::String("03/04/2024".to_owned()));
    range.set_value((2, 0), Data::String("04/05/2024".to_owned()));

    let frame = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::FirstRow)
        .expect("las fechas ambiguas almacenadas como texto deben permanecer como texto");
    let page = dataset_page(&frame, 0, 50).expect("debe generarse la vista previa");

    assert_eq!(frame.dtypes(), &[DataType::String]);
    assert_eq!(
        page.rows,
        vec![
            vec![Some("03/04/2024".to_owned())],
            vec![Some("04/05/2024".to_owned())],
        ]
    );
}

#[test]
fn rejects_an_empty_spreadsheet_range_with_a_clear_error() {
    let range = Range::<Data>::default();

    let error = spreadsheet_range_to_frame(&range, SpreadsheetHeaderMode::FirstRow)
        .expect_err("una hoja vacía debe rechazarse");

    assert_eq!(error, "La hoja seleccionada está vacía.");
}

#[test]
fn reads_cached_xlsx_formula_result_from_the_selected_dataset() {
    let path = temporary_xlsx_with_worksheet(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:B2"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>id</t></is></c><c r="B1" t="inlineStr"><is><t>total</t></is></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2"><f>1+2</f><v>3</v></c></row></sheetData></worksheet>"#,
    );

    let frame = load_compare_frame(&path, "xlsx").expect("se debe leer la hoja con fórmula");
    let page = dataset_page(&frame, 0, 50).expect("se debe preparar la vista previa");

    assert_eq!(frame.height(), 1);
    assert_eq!(
        page.rows,
        // QA-16: a whole number stays an integer, as Excel shows it.
        vec![vec![Some("1".to_owned()), Some("3".to_owned())]]
    );
}

#[test]
fn rejects_an_empty_xlsx_worksheet_with_a_clear_error() {
    let path = temporary_xlsx_with_worksheet(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData></sheetData></worksheet>"#,
    );

    let error = load_spreadsheet_sheet(&path, "dataset", SpreadsheetHeaderMode::FirstRow)
        .expect_err("una hoja XLSX sin celdas debe rechazarse");

    assert_eq!(error, "La hoja seleccionada está vacía.");
}

#[test]
fn snapshots_xlsx_in_streaming_blocks_without_changing_typed_values() {
    let compared = df![
        "id" => &[1_i64, 2, 3],
        "name" => &["Ana", "Luis", "María"],
        "amount" => &[10.5_f64, 20.0, 30.25],
        "active" => &[true, false, true]
    ]
    .expect("el frame Excel debe construirse");
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("compared.xlsx");
    let mut output = File::create(&source).expect("se debe crear el libro Excel");
    write_xlsx(&compared, &mut output, |_| {}, || false).expect("se debe escribir el libro");
    output
        .sync_all()
        .expect("se debe sincronizar el libro Excel");

    let expected = load_compare_frame(&source, "xlsx").expect("Excel debe cargar");
    // QA-16: exporting and reading back an XLSX keeps integer columns integer.
    assert_eq!(expected.column("id").unwrap().dtype(), &DataType::Int64);
    assert_eq!(
        expected.column("amount").unwrap().dtype(),
        &DataType::Float64
    );
    let current = df![
        "id" => &[1_i64, 2, 3],
        "name" => &["Ana", "Luis", "María"],
        "amount" => &[10.5_f64, 19.0, 30.25],
        "active" => &[true, false, true]
    ]
    .expect("el frame activo debe construirse");
    let (snapshot_directory, snapshot_path, row_count) =
        persist_spreadsheet_comparison_source_file(&source, "xlsx")
            .expect("Excel debe convertirse al snapshot por bloques");
    assert_eq!(row_count, expected.height());
    let restored = read_parquet_frame(&snapshot_path).expect("el snapshot debe ser legible");
    assert!(restored.equals_missing(&expected));

    let expected_comparison = compare_frames(
        &current,
        "activo.xlsx",
        &expected,
        "comparado.xlsx",
        &["id".to_owned()],
    )
    .expect("la comparación Excel de referencia debe calcularse");
    let actual_comparison = compare_parquet_source(
        &current,
        "activo.xlsx",
        &snapshot_path,
        "comparado.xlsx",
        row_count,
        &["id".to_owned()],
    )
    .expect("la comparación del snapshot Excel debe calcularse");
    assert_eq!(actual_comparison, expected_comparison);

    drop(snapshot_directory);
    assert!(!snapshot_path.exists());
}

#[test]
fn loads_xlsx_through_a_source_backed_parquet_snapshot() {
    assert!(should_defer_source_load(
        "xlsx",
        SOURCE_BACKED_LOAD_THRESHOLD_BYTES
    ));
    assert!(should_defer_source_load(
        "xlsb",
        SOURCE_BACKED_LOAD_THRESHOLD_BYTES
    ));
    assert!(!should_defer_source_load(
        "xls",
        SOURCE_BACKED_LOAD_THRESHOLD_BYTES
    ));
    let expected = df![
        "id" => &[1_i64, 2, 3],
        "name" => &["Ana", "Luis", "María"],
        "amount" => &[10.5_f64, 20.0, 30.25],
        "active" => &[true, false, true]
    ]
    .expect("el frame Excel debe construirse");
    let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
    let source = directory.path().join("large.xlsx");
    let mut output = File::create(&source).expect("se debe crear el libro Excel");
    write_xlsx(&expected, &mut output, |_| {}, || false).expect("se debe escribir el libro");
    output
        .sync_all()
        .expect("se debe sincronizar el libro Excel");
    let expected_size = fs::metadata(&source).expect("la fuente debe existir").len();
    let mut history = HistoryManager::deferred().expect("el historial debe inicializarse");
    let cancelled_snapshot = history.directory.path().join("cancelled.parquet");
    let cancellation = source_backed_spreadsheet_load(
        &source,
        "dataset",
        SpreadsheetHeaderMode::FirstRow,
        &cancelled_snapshot,
        || true,
    )
    .expect_err("la apertura cancelada debe detenerse antes de escribir");
    assert_eq!(cancellation, OPERATION_CANCELLED_MESSAGE);
    assert!(!cancelled_snapshot.exists());
    let snapshot_path = history.directory.path().join("source.parquet");
    let (schema, preview, row_count) = source_backed_spreadsheet_load(
        &source,
        "dataset",
        SpreadsheetHeaderMode::FirstRow,
        &snapshot_path,
        || false,
    )
    .expect("el libro debe convertirse por bloques");

    assert_eq!(schema.height(), 0);
    assert_eq!(row_count, expected.height());
    assert_eq!(preview.file_name, "large.xlsx");
    assert_eq!(preview.rows[1][1].as_deref(), Some("Luis"));
    let restored = read_parquet_frame(&snapshot_path).expect("el snapshot debe ser legible");
    assert!(restored.equals_missing(&expected));
    let snapshot_size = fs::metadata(&snapshot_path)
        .expect("el snapshot debe tener metadatos")
        .len();
    let profile = profile_source_backed_with_progress(
        &snapshot_path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        snapshot_size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil debe recorrer el snapshot source-backed");
    assert_eq!(profile.row_count, row_count);

    history.source_snapshot_path = Some(snapshot_path);
    let mut dataset = LoadedDataset {
        source_path: Some(source.clone()),
        file_name: "large.xlsx".to_owned(),
        file_size_bytes: expected_size,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history,
    };
    let (query_path, query_format) = current_duckdb_file_source(&dataset)
        .expect("el snapshot Excel debe quedar disponible para DuckDB");
    assert_eq!(dataset_extension(&query_path).unwrap(), "parquet");
    assert!(matches!(
        query_format,
        crate::duckdb_query::DuckDbFileFormat::Parquet
    ));
    materialize_loaded_dataset(&mut dataset).expect("el snapshot debe materializarse");
    assert!(!dataset.source_backed);
    assert!(dataset.frame.equals_missing(&expected));
    assert_eq!(fs::metadata(&source).unwrap().len(), expected_size);
}

#[test]
fn a_missing_key_is_the_answer_not_a_reason_to_retry_in_memory() {
    // ARQ-08: every disk error used to be retried after materializing.
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str| {
        let path = directory.path().join(name);
        let mut frame = df!["id" => &[1_i64, 2], "valor" => &["a", "b"]].unwrap();
        ParquetWriter::new(fs::File::create(&path).unwrap())
            .finish(&mut frame)
            .unwrap();
        path
    };
    let (current, compared) = (write("actual.parquet"), write("comparado.parquet"));
    let error = comparison_engine::compare_parquet_sources_with_cancel(
        &current,
        "actual.parquet",
        2,
        &compared,
        "comparado.parquet",
        2,
        &["codigo".to_owned()],
        &|| false,
    )
    .expect_err("la clave no existe");
    assert!(error.contains("codigo"), "{error}");
    assert!(!comparison_reader::comparison_may_succeed_in_memory(&error));
    assert!(!comparison_reader::comparison_may_succeed_in_memory(
        OPERATION_CANCELLED_MESSAGE
    ));
    assert!(comparison_reader::comparison_may_succeed_in_memory(
        "DuckDB no pudo leer el snapshot."
    ));
}

#[test]
fn the_disk_comparison_counts_rows_left_out_by_repeated_keys() {
    // FUN-82, in the Parquet path: id 1 twice here and once there.
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, mut frame: DataFrame| {
        let path = directory.path().join(name);
        ParquetWriter::new(fs::File::create(&path).unwrap())
            .finish(&mut frame)
            .unwrap();
        path
    };
    let current = write(
        "actual.parquet",
        df!["id" => &[1_i64, 1, 2], "valor" => &["a", "b", "c"]].unwrap(),
    );
    let compared = write(
        "comparado.parquet",
        df!["id" => &[1_i64, 3, 3], "valor" => &["z", "d", "e"]].unwrap(),
    );
    let comparison = comparison_engine::compare_parquet_sources_with_cancel(
        &current,
        "actual.parquet",
        3,
        &compared,
        "comparado.parquet",
        3,
        &["id".to_owned()],
        &|| false,
    )
    .unwrap();
    // id 1: 2 + 1 rows; id 3: 2 rows only on the compared side.
    assert_eq!(comparison.duplicate_key_row_count, Some(5));
    assert!(comparison.conflicts.is_empty());
}

#[test]
fn comparison_options_tolerate_rounding_case_and_spaces_in_every_count() {
    // PROD-21: 0.1 + 0.2 against 0.3, «Hola» against «hola» and trailing
    // spaces were reported as conflicts.
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, mut frame: DataFrame| {
        let path = directory.path().join(name);
        ParquetWriter::new(fs::File::create(&path).unwrap())
            .finish(&mut frame)
            .unwrap();
        path
    };
    let current = write(
        "actual.parquet",
        df![
            "id" => &["A-1", "a-2", "A-3"],
            "importe" => &[0.1_f64 + 0.2, 10.0, 7.0],
            "nombre" => &["Hola", "Ana ", "Luis"]
        ]
        .unwrap(),
    );
    let compared = write(
        "comparado.parquet",
        df![
            "id" => &["A-1", "A-2", "A-3"],
            "importe" => &[0.3_f64, 10.0, 8.0],
            "nombre" => &["hola", "Ana", "Luis"]
        ]
        .unwrap(),
    );
    let compare = |options: ComparisonOptions| {
        let _scope = comparison_engine::ComparisonOptionsScope::enter(options);
        comparison_engine::compare_parquet_sources_with_cancel(
            &current,
            "actual.parquet",
            3,
            &compared,
            "comparado.parquet",
            3,
            &["id".to_owned()],
            &|| false,
        )
        .unwrap()
    };

    let exact = compare(ComparisonOptions::default());
    assert_eq!(exact.matched_key_count, 2, "«a-2» no es «A-2» sin opciones");
    assert_eq!(exact.conflicting_key_count, 2);
    assert_eq!(exact.common_row_count, 0);

    let tolerant = compare(ComparisonOptions {
        numeric_tolerance: true,
        ignore_case: true,
        trim_spaces: true,
    });
    assert_eq!(
        tolerant.matched_key_count, 3,
        "las claves también se normalizan"
    );
    assert_eq!(
        tolerant.conflicting_key_count, 1,
        "solo 7 frente a 8 es un cambio real"
    );
    assert_eq!(tolerant.common_row_count, 2);
    assert_eq!(tolerant.conflicts[0].key, [Some("A-3".to_owned())]);
    // The values shown are the originals, not the normalized ones.
    assert_eq!(
        tolerant.conflicts[0].cells[0].current.as_deref(),
        Some("7.0")
    );
    assert_eq!(
        tolerant.options,
        ComparisonOptions {
            numeric_tolerance: true,
            ignore_case: true,
            trim_spaces: true,
        }
    );

    let case_only = compare(ComparisonOptions {
        ignore_case: true,
        ..ComparisonOptions::default()
    });
    // «Ana » keeps its space and 0.1 + 0.2 its rounding error.
    assert_eq!(case_only.conflicting_key_count, 3);
}

#[test]
fn duckdb_and_the_engine_agree_on_what_comparison_options_make_equal() {
    // PROD-21: resolving and consolidating large files run in DuckDB; a pair
    // the engine calls equal must be equal there too, and the reverse.
    let options = ComparisonOptions {
        numeric_tolerance: true,
        ignore_case: true,
        trim_spaces: true,
    };
    let _scope = comparison_engine::ComparisonOptionsScope::enter(options);
    let connection = duckdb::Connection::open_in_memory().expect("DuckDB en memoria");
    let pairs: [(AnyValue, AnyValue, &str, &str, DataType); 6] = [
        (
            AnyValue::Float64(0.1 + 0.2),
            AnyValue::Float64(0.3),
            "0.1::DOUBLE + 0.2::DOUBLE",
            "0.3::DOUBLE",
            DataType::Float64,
        ),
        (
            AnyValue::Float64(1.0),
            AnyValue::Float64(1.000_000_1),
            "1.0::DOUBLE",
            "1.0000001::DOUBLE",
            DataType::Float64,
        ),
        (
            AnyValue::Float64(-0.0),
            AnyValue::Float64(0.0),
            "-0.0::DOUBLE",
            "0.0::DOUBLE",
            DataType::Float64,
        ),
        (
            AnyValue::String("Hola"),
            AnyValue::String("hola"),
            "'Hola'",
            "'hola'",
            DataType::String,
        ),
        (
            AnyValue::String("  Ana "),
            AnyValue::String("ana"),
            "'  Ana '",
            "'ana'",
            DataType::String,
        ),
        (
            AnyValue::String("Ana\t"),
            AnyValue::String("ana"),
            "'Ana\t'",
            "'ana'",
            DataType::String,
        ),
    ];
    for (left, right, left_sql, right_sql, data_type) in pairs {
        let engine = comparison_engine::comparison_text(left.clone())
            == comparison_engine::comparison_text(right.clone());
        let query = format!(
            "SELECT {} IS NOT DISTINCT FROM {}",
            comparison_engine::duckdb_comparison_expression(
                &format!("({left_sql})"),
                &data_type,
                options
            ),
            comparison_engine::duckdb_comparison_expression(
                &format!("({right_sql})"),
                &data_type,
                options
            ),
        );
        let duckdb: bool = connection
            .query_row(&query, [], |row| row.get(0))
            .unwrap_or_else(|error| panic!("{query}: {error}"));
        assert_eq!(engine, duckdb, "{left:?} frente a {right:?}");
    }
    // Spot checks of the expected answers.
    assert_eq!(
        comparison_engine::comparison_text(AnyValue::Float64(0.1 + 0.2)),
        comparison_engine::comparison_text(AnyValue::Float64(0.3))
    );
    assert_ne!(
        comparison_engine::comparison_text(AnyValue::String("Ana\t")),
        comparison_engine::comparison_text(AnyValue::String("ana")),
        "solo se quitan espacios, no tabuladores"
    );
}

#[test]
fn compared_json_lines_take_the_json_path_and_types() {
    // LIM-11: `.jsonl` used to be loaded whole in memory, with other types.
    let directory = tempfile::tempdir().unwrap();
    let json = directory.path().join("comparado.json");
    let lines = directory.path().join("comparado.jsonl");
    fs::write(
        &json,
        r#"[{"id": 1, "monto": 2.5}, {"id": 2, "monto": null}]"#,
    )
    .unwrap();
    fs::write(
        &lines,
        "{\"id\": 1, \"monto\": 2.5}\n{\"id\": 2, \"monto\": null}\n",
    )
    .unwrap();
    let read = |path: &Path, extension: &str| {
        let (_directory, snapshot, row_count) =
            comparison_io::persist_comparison_file_with_cancel(path, extension, || false).unwrap();
        let frame = read_parquet_frame(&snapshot).unwrap();
        let types = frame
            .columns()
            .iter()
            .map(|column| (column.name().to_string(), column.dtype().to_string()))
            .collect::<Vec<_>>();
        (row_count, types)
    };
    assert_eq!(read(&lines, "jsonl"), read(&json, "json"));
    assert_eq!(read(&lines, "ndjson").0, 2);
}

#[test]
fn a_json_wrapper_object_names_the_field_with_the_records() {
    // FUN-81: `{"total":2,"items":[...]}` loaded as a single row.
    let wrapper = temporary_delimited(
        "json",
        r#"{"total": 2, "items": [{"id": 1}, {"id": 2}], "tags": ["a"]}"#,
    );
    let error = load_dataset_with_progress(&wrapper, |_, _| {}, || false)
        .expect_err("un objeto envolvente no es un dataset de una fila");
    assert!(error.contains("«items»"), "{error}");
    assert!(!error.contains("«tags»"), "{error}");

    // One object whose fields are plain values is still one record.
    let single = temporary_delimited("json", r#"{"id": 1, "tags": ["a", "b"]}"#);
    let (frame, _) = load_dataset_with_progress(&single, |_, _| {}, || false).unwrap();
    assert_eq!(frame.height(), 1);
}

#[test]
fn loads_json_record_array_with_union_of_fields_and_nested_values() {
    let path = temporary_delimited(
        "json",
        r#"[
            {"id": 1, "active": true, "meta": {"city": "Santo Domingo"}},
            {"id": 2, "amount": 1.5, "active": null, "meta": ["a", "b"]}
        ]"#,
    );

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el arreglo JSON debe cargar");

    assert_eq!(frame.height(), 2);
    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["active", "id", "meta", "amount"]
    );
    assert_eq!(frame.dtypes()[0], polars::prelude::DataType::Boolean);
    assert_eq!(frame.dtypes()[1], polars::prelude::DataType::Int64);
    assert_eq!(frame.dtypes()[2], polars::prelude::DataType::String);
    assert_eq!(frame.dtypes()[3], polars::prelude::DataType::Float64);
    assert_eq!(
        preview.rows[0][2].as_deref(),
        Some(r#"{"city":"Santo Domingo"}"#)
    );
    assert_eq!(preview.rows[0][3], None);
}

#[test]
fn loads_json_lines_and_rejects_non_object_records() {
    let valid = temporary_delimited(
        "jsonl",
        "{\"code\":\"001\",\"value\":10}\n{\"code\":\"002\",\"value\":20}\n",
    );
    let (_, preview) =
        load_dataset_with_progress(&valid, |_, _| {}, || false).expect("JSON Lines debe cargar");
    assert_eq!(preview.rows[0][0].as_deref(), Some("001"));

    let invalid = temporary_delimited("json", "[{\"id\":1}, 2]");
    let error = load_dataset_with_progress(&invalid, |_, _| {}, || false)
        .expect_err("los registros escalares deben rechazarse");
    assert!(error.contains("registro JSON 2 no es un objeto"));
}

#[test]
fn preserves_json_integers_larger_than_u64_as_text() {
    let path = temporary_delimited(
        "json",
        "[{\"identifier\":184467440737095516160},{\"identifier\":1}]",
    );

    let (frame, preview) = load_dataset_with_progress(&path, |_, _| {}, || false)
        .expect("el entero JSON grande debe preservarse");

    assert_eq!(frame.dtypes()[0], polars::prelude::DataType::String);
    assert_eq!(preview.rows[0][0].as_deref(), Some("184467440737095516160"));
    assert_eq!(preview.rows[1][0].as_deref(), Some("1"));
}

#[test]
fn structural_recipe_applies_swapped_renames_strict_casts_and_dates_in_order() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("amount".into(), [Some("10.50"), None]).into_column(),
            Series::new("count".into(), [Some("42"), Some("-7")]).into_column(),
            Series::new("enabled".into(), [Some("TRUE"), Some("false")]).into_column(),
            Series::new("day".into(), [Some("31/12/2025"), Some("01/01/2026")]).into_column(),
            Series::new("left".into(), ["L1", "L2"]).into_column(),
            Series::new("right".into(), ["R1", "R2"]).into_column(),
        ],
    )
    .expect("el frame debe ser válido");
    let recipe = TransformRecipe {
        renames: vec![
            RecipeRename {
                from: "left".into(),
                to: "right".into(),
            },
            RecipeRename {
                from: "right".into(),
                to: "left".into(),
            },
            RecipeRename {
                from: "count".into(),
                to: "units".into(),
            },
        ],
        casts: vec![
            RecipeCast {
                column: "amount".into(),
                target: RecipeCastTarget::Decimal,
                decimal_separator: None,
            },
            // References the pre-rename name deliberately.
            RecipeCast {
                column: "count".into(),
                target: RecipeCastTarget::Integer,
                decimal_separator: None,
            },
            RecipeCast {
                column: "enabled".into(),
                target: RecipeCastTarget::Boolean,
                decimal_separator: None,
            },
        ],
        date_parses: vec![RecipeDateParse {
            column: "day".into(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };

    assert!(!lazy_recipe_supported(&frame, &recipe));
    let RecipeFrameOutcome {
        frame: result,
        renamed_column_count: renamed,
        converted_column_count: converted,
        parsed_date_column_count: dates,
        removed_row_count: removed,
        calculated_column_count: calculated,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).expect("la receta debe ser atómica y válida");
    assert_eq!((renamed, converted, dates), (3, 3, 1));
    assert_eq!((removed, calculated), (0, 0));
    assert_eq!(
        result.column("units").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    assert_eq!(
        result.column("amount").unwrap().dtype(),
        &polars::prelude::DataType::Float64
    );
    assert_eq!(
        result.column("enabled").unwrap().dtype(),
        &polars::prelude::DataType::Boolean
    );
    assert_eq!(
        result.column("day").unwrap().dtype(),
        &polars::prelude::DataType::Date
    );
    assert_eq!(
        dataset_page(&result, 0, 2).unwrap().rows[0][4].as_deref(),
        Some("L1")
    );
    assert_eq!(
        dataset_page(&result, 0, 2).unwrap().rows[0][5].as_deref(),
        Some("R1")
    );
}

#[test]
fn lazy_recipe_parses_fixed_date_formats_with_streaming_plan() {
    let frame = DataFrame::new(
        3,
        vec![Series::new(
            "when".into(),
            [Some("31/12/2025"), Some("01/01/2026"), None::<&str>],
        )
        .into_column()],
    )
    .expect("el frame de fechas debe ser válido");
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_lazy_recipe_to_frame(&frame, &recipe)
        .expect("el parseo lazy de fechas debe completarse");

    assert_eq!(outcome.parsed_date_column_count, 1);
    assert_eq!(
        outcome.frame.column("when").unwrap().dtype(),
        &DataType::Date
    );
    assert!(matches!(
        outcome.frame.column("when").unwrap().get(0),
        Ok(AnyValue::Date(_))
    ));
    assert!(matches!(
        outcome.frame.column("when").unwrap().get(2),
        Ok(AnyValue::Null)
    ));
}

#[test]
fn lazy_recipe_filters_parsed_dates_before_extracting_year() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "when".into(),
                [
                    Some("31/12/2025"),
                    Some("01/01/2026"),
                    Some("15/02/2026"),
                    None::<&str>,
                ],
            )
            .into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
        ],
    )
    .expect("el frame filtrable de fechas debe ser válido");
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        filters: vec![
            RecipeFilter {
                column: "when".into(),
                operator: RecipeFilterOperator::Gte,
                value: Some("2026-01-01".into()),
            },
            RecipeFilter {
                column: "when".into(),
                operator: RecipeFilterOperator::Lt,
                value: Some("2026-03-01".into()),
            },
        ],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "year".into(),
            source: "when".into(),
            operation: CalculatedOperation::Year,
            operand: None,
        }),
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("el filtro temporal y la extracción deben compartir el plan lazy");

    assert_eq!(
        (
            outcome.parsed_date_column_count,
            outcome.removed_row_count,
            outcome.calculated_column_count
        ),
        (1, 2, 1)
    );
    assert_eq!(outcome.frame.height(), 2);
    assert_eq!(
        outcome.frame.column("when").unwrap().dtype(),
        &DataType::Date
    );
    assert_eq!(
        outcome.frame.column("year").unwrap().dtype(),
        &DataType::Int32
    );
    let rows = dataset_page(&outcome.frame, 0, 10)
        .expect("la página filtrada debe ser válida")
        .rows;
    assert_eq!(rows[0][0].as_deref(), Some("2026-01-01"));
    assert_eq!(rows[0][2].as_deref(), Some("2026"));
    assert_eq!(rows[1][0].as_deref(), Some("2026-02-15"));
    assert_eq!(rows[1][2].as_deref(), Some("2026"));
}

#[test]
fn lazy_recipe_parses_iso8601_dates_and_utc_values_without_offset_materialization() {
    let frame = DataFrame::new(
        4,
        vec![Series::new(
            "when".into(),
            [
                Some("2025-12-31"),
                Some("2025-12-31T23:15:30.125"),
                Some("2025-12-31T23:15:30Z"),
                None::<&str>,
            ],
        )
        .into_column()],
    )
    .expect("el frame ISO debe ser válido");
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Iso8601,
            target: RecipeDateTarget::Datetime,
        }],
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("los valores ISO sin offset y UTC deben usar streaming");
    assert_eq!(outcome.parsed_date_column_count, 1);
    let column = outcome.frame.column("when").unwrap();
    assert_eq!(
        column.dtype(),
        &DataType::Datetime(TimeUnit::Milliseconds, None)
    );
    assert!(matches!(
        column.get(0),
        Ok(AnyValue::Datetime(value, TimeUnit::Milliseconds, None))
            if value == 1_767_139_200_000
    ));
    assert!(matches!(
        column.get(1),
        Ok(AnyValue::Datetime(value, TimeUnit::Milliseconds, None))
            if value == 1_767_222_930_125
    ));
    assert!(matches!(
        column.get(2),
        Ok(AnyValue::Datetime(value, TimeUnit::Milliseconds, None))
            if value == 1_767_222_930_000
    ));
    assert!(matches!(column.get(3), Ok(AnyValue::Null)));

    let date_recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Iso8601,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };
    let date_outcome = apply_recipe_to_frame(&frame, &date_recipe)
        .expect("el objetivo Date ISO también debe usar streaming");
    assert_eq!(
        date_outcome.frame.column("when").unwrap().dtype(),
        &DataType::Date
    );
    assert!(matches!(
        date_outcome.frame.column("when").unwrap().get(1),
        Ok(AnyValue::Date(value)) if value == 20_453
    ));
}

#[test]
fn lazy_recipe_keeps_non_utc_iso_offsets_on_the_strict_eager_path() {
    let frame = DataFrame::new(
        1,
        vec![Series::new("when".into(), [Some("2025-12-31T23:15:30+02:00")]).into_column()],
    )
    .expect("el frame con offset debe ser válido");
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Iso8601,
            target: RecipeDateTarget::Datetime,
        }],
        ..Default::default()
    };

    assert!(!lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("el fallback eager debe conservar la conversión UTC");
    assert!(matches!(
        outcome.frame.column("when").unwrap().get(0),
        Ok(AnyValue::DatetimeOwned(value, TimeUnit::Milliseconds, None))
            if value == 1_767_215_730_000
    ));
}

#[test]
fn lazy_recipe_combines_date_parsing_and_casts_on_separate_columns() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("when".into(), [Some("31/12/2025"), Some("01/01/2026")]).into_column(),
            Series::new("amount".into(), [Some("5"), Some("12")]).into_column(),
        ],
    )
    .expect("el frame mixto debe ser válido");
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".into(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: None,
        }],
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("las etapas independientes deben compartir el plan lazy");

    assert_eq!(outcome.converted_column_count, 1);
    assert_eq!(outcome.parsed_date_column_count, 1);
    assert_eq!(
        outcome.frame.column("when").unwrap().dtype(),
        &DataType::Date
    );
    assert_eq!(
        outcome.frame.column("amount").unwrap().dtype(),
        &DataType::Float64
    );
}

fn exception_policy_for_test(
    frame: &DataFrame,
    recipe: &TransformRecipe,
    cast_action: InvalidConversionAction,
    date_action: InvalidConversionAction,
) -> ImportExceptionPolicy {
    let conversions = recipe
        .casts
        .iter()
        .map(|cast| ImportExceptionConversion::Cast {
            column: cast.column.clone(),
            target: cast.target,
            on_invalid: cast_action,
        })
        .chain(
            recipe
                .date_parses
                .iter()
                .map(|parse| ImportExceptionConversion::Date {
                    column: parse.column.clone(),
                    format: parse.format,
                    target: parse.target,
                    on_invalid: date_action,
                }),
        )
        .collect();
    ImportExceptionPolicy {
        version: 1,
        baseline: ImportExceptionBaseline::Lexical,
        schema: import_exception_schema_for_frame(frame),
        conversions,
    }
}

#[test]
fn reusable_conversion_policy_nullifies_invalid_casts_and_dates_but_preserves_real_nulls() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "amount".into(),
                [Some("10"), Some("invalid"), None, Some("5")],
            )
            .into_column(),
            Series::new(
                "when".into(),
                [
                    Some("2024-01-01"),
                    Some("2024-02-30"),
                    None,
                    Some("2024-03-01"),
                ],
            )
            .into_column(),
        ],
    )
    .expect("el frame con excepciones debe ser válido");
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Ymd,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };
    let policy = exception_policy_for_test(
        &frame,
        &recipe,
        InvalidConversionAction::Nullify,
        InvalidConversionAction::Nullify,
    );
    let path = temporary_csv("amount,when\n10,2024-01-01\ninvalid,2024-02-30\n,\n5,2024-03-01\n");
    let mut dataset = loaded_dataset(path.path_buf(), frame.clone());

    let result = apply_recipe_to_dataset_with_policy_and_cancellation(
        &mut dataset,
        &recipe,
        Some(&policy),
        None,
    )
    .expect("la política nullify debe completar la receta");

    assert_eq!(result.dataset.row_count, 4);
    assert_eq!(result.removed_row_count, 0);
    assert_eq!(result.dataset.columns[0].data_type, "i64");
    assert_eq!(result.dataset.columns[1].data_type, "date");
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("10"));
    assert_eq!(result.dataset.rows[1][0], None);
    assert_eq!(result.dataset.rows[2][0], None);
    assert_eq!(result.dataset.rows[1][1], None);
    assert_eq!(result.dataset.rows[2][1], None);
    assert_eq!(
        dataset.frame.column("amount").unwrap().null_count(),
        2,
        "solo el valor inválido y el nulo real deben resultar nulos"
    );
    assert_eq!(dataset.frame.column("when").unwrap().null_count(), 2);

    undo_dataset(&mut dataset).expect("la revisión convertida debe poder deshacerse");
    assert!(dataset.frame.equals_missing(&frame));
}

#[test]
fn reusable_conversion_policy_excludes_rows_only_for_invalid_values_and_counts_them() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "amount".into(),
                [Some("1"), Some("invalid"), Some("3"), Some("4")],
            )
            .into_column(),
            Series::new(
                "when".into(),
                [
                    Some("2024-01-01"),
                    Some("2024-02-02"),
                    Some("invalid"),
                    None,
                ],
            )
            .into_column(),
        ],
    )
    .expect("el frame con excepciones debe ser válido");
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        date_parses: vec![RecipeDateParse {
            column: "when".into(),
            format: RecipeDateFormat::Ymd,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };
    let policy = exception_policy_for_test(
        &frame,
        &recipe,
        InvalidConversionAction::ExcludeRow,
        InvalidConversionAction::ExcludeRow,
    );
    let path = temporary_csv("amount,when\n1,2024-01-01\ninvalid,2024-02-02\n3,invalid\n4,\n");
    let mut dataset = loaded_dataset(path.path_buf(), frame.clone());

    let result = apply_recipe_to_dataset_with_policy_and_cancellation(
        &mut dataset,
        &recipe,
        Some(&policy),
        None,
    )
    .expect("la política excludeRow debe completar la receta");

    assert_eq!(result.removed_row_count, 2);
    assert_eq!(result.dataset.row_count, 2);
    assert_eq!(result.dataset.rows[0][0].as_deref(), Some("1"));
    assert_eq!(result.dataset.rows[1][0].as_deref(), Some("4"));
    assert_eq!(
        result.dataset.rows[1][1], None,
        "un nulo real no excluye su fila"
    );
    assert_eq!(dataset.frame.height(), 2);

    undo_dataset(&mut dataset).expect("la exclusión debe poder deshacerse");
    assert!(dataset.frame.equals_missing(&frame));
}

#[test]
fn reusable_conversion_policy_review_and_schema_or_recipe_mismatch_fail_before_publish() {
    let frame = DataFrame::new(
        2,
        vec![Series::new("amount".into(), [Some("invalid"), Some("5")]).into_column()],
    )
    .expect("el frame de conversión debe ser válido");
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        ..Default::default()
    };
    let policy = exception_policy_for_test(
        &frame,
        &recipe,
        InvalidConversionAction::Review,
        InvalidConversionAction::Review,
    );
    let path = temporary_csv("amount\ninvalid\n5\n");
    let mut dataset = loaded_dataset(path.path_buf(), frame.clone());
    let original_history = dataset.history.state();

    let review_error = apply_recipe_to_dataset_with_policy_and_cancellation(
        &mut dataset,
        &recipe,
        Some(&policy),
        None,
    )
    .expect_err("review debe conservar el fallo estricto actual");
    assert!(review_error.contains("no se puede convertir a entero"));
    assert!(dataset.frame.equals_missing(&frame));
    assert_eq!(dataset.history.state(), original_history);

    let mut mismatched_schema = policy.clone();
    mismatched_schema.schema[0].data_type = "Float64".to_owned();
    let schema_error = apply_recipe_to_dataset_with_policy_and_cancellation(
        &mut dataset,
        &recipe,
        Some(&mismatched_schema),
        None,
    )
    .expect_err("un esquema diferente debe rechazar la política");
    assert!(schema_error.contains("esquema exacto"));
    assert!(dataset.frame.equals_missing(&frame));
    assert_eq!(dataset.history.state(), original_history);

    let mut mismatched_recipe = recipe.clone();
    mismatched_recipe.casts[0].target = RecipeCastTarget::Decimal;
    let recipe_error = apply_recipe_to_dataset_with_policy_and_cancellation(
        &mut dataset,
        &mismatched_recipe,
        Some(&policy),
        None,
    )
    .expect_err("un destino distinto al guardado debe rechazar la política");
    assert!(recipe_error.contains("destino o formato"));
    assert!(dataset.frame.equals_missing(&frame));
    assert_eq!(dataset.history.state(), original_history);
}

#[test]
fn lazy_recipe_applies_isolated_outlier_treatments_with_exact_counts() {
    let frame = DataFrame::new(
        6,
        vec![Series::new(
            "value".into(),
            [Some(1_i64), Some(2), Some(3), Some(4), Some(100), None],
        )
        .into_column()],
    )
    .expect("el frame numérico debe ser válido");

    let cap = TransformRecipe {
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Cap,
        }],
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &cap));
    let capped = apply_recipe_to_frame(&frame, &cap).expect("el cap lazy debe completarse");
    assert_eq!(
        (
            capped.adjusted_outlier_cell_count,
            capped.outlier_removed_row_count,
            capped.outlier_column_count
        ),
        (1, 0, 1)
    );
    assert!(matches!(
        capped.frame.column("value").unwrap().get(4),
        Ok(AnyValue::Float64(7.0))
    ));

    let impute = TransformRecipe {
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Impute,
        }],
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &impute));
    let imputed =
        apply_recipe_to_frame(&frame, &impute).expect("la imputación lazy debe completarse");
    assert_eq!(
        (
            imputed.adjusted_outlier_cell_count,
            imputed.outlier_removed_row_count,
            imputed.outlier_column_count
        ),
        (1, 0, 1)
    );
    assert!(matches!(
        imputed.frame.column("value").unwrap().get(4),
        Ok(AnyValue::Int64(3))
    ));

    let drop = TransformRecipe {
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Drop,
        }],
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &drop));
    let dropped = apply_recipe_to_frame(&frame, &drop).expect("el drop lazy debe completarse");
    assert_eq!(
        (
            dropped.removed_row_count,
            dropped.adjusted_outlier_cell_count,
            dropped.outlier_removed_row_count,
            dropped.outlier_column_count
        ),
        (0, 0, 1, 1)
    );
    assert_eq!(dropped.frame.height(), 5);
    assert!(matches!(
        dropped.frame.column("value").unwrap().get(4),
        Ok(AnyValue::Null)
    ));
}

#[test]
fn lazy_recipe_keeps_outlier_dependencies_when_projection_precedes_iqr() {
    let frame = df![
        "value" => [1_i64, 2, 3, 4, 100, 1000],
        "group" => ["keep", "keep", "keep", "keep", "keep", "discard"]
    ]
    .expect("el frame filtrable debe ser válido");
    let recipe = TransformRecipe {
        filters: vec![RecipeFilter {
            column: "group".into(),
            operator: RecipeFilterOperator::Eq,
            value: Some("keep".into()),
        }],
        keep_columns: Some(vec!["group".into(), "value".into()]),
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Cap,
        }],
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("la proyección que conserva la dependencia debe seguir en lazy");

    assert_eq!(
        (
            outcome.removed_row_count,
            outcome.adjusted_outlier_cell_count,
            outcome.outlier_removed_row_count,
            outcome.outlier_column_count
        ),
        (1, 1, 0, 1)
    );
    assert_eq!(
        outcome
            .frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["group", "value"]
    );
    assert_eq!(outcome.frame.height(), 5);
    assert!(matches!(
        outcome.frame.column("value").unwrap().get(4),
        Ok(AnyValue::Float64(7.0))
    ));

    let mut dropping_dependency = recipe;
    dropping_dependency.keep_columns = Some(vec!["group".into()]);
    assert!(!lazy_recipe_supported(&frame, &dropping_dependency));
    assert!(apply_recipe_to_frame(&frame, &dropping_dependency).is_err());
}

#[test]
fn lazy_recipe_calculates_outlier_thresholds_after_filters() {
    let frame = df![
        "value" => [1_i64, 2, 3, 4, 100, 1000],
        "group" => ["keep", "keep", "keep", "keep", "keep", "discard"]
    ]
    .expect("el frame filtrable debe ser válido");
    let recipe = TransformRecipe {
        filters: vec![RecipeFilter {
            column: "group".into(),
            operator: RecipeFilterOperator::Eq,
            value: Some("keep".into()),
        }],
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Cap,
        }],
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe)
        .expect("el IQR posterior al filtro debe completarse en lazy");

    assert_eq!(outcome.removed_row_count, 1);
    assert_eq!(outcome.adjusted_outlier_cell_count, 1);
    assert_eq!(outcome.outlier_removed_row_count, 0);
    assert_eq!(outcome.frame.height(), 5);
    assert_eq!(
        dataset_page(&outcome.frame, 0, 10).unwrap().rows[4][0].as_deref(),
        Some("7.0")
    );

    let drop_recipe = TransformRecipe {
        filters: recipe.filters.clone(),
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Drop,
        }],
        ..Default::default()
    };
    let dropped = apply_recipe_to_frame(&frame, &drop_recipe)
        .expect("el drop posterior al filtro debe conservar el conteo real");
    // FUN-17: one filtered row; the dropped outlier is counted apart.
    assert_eq!(dropped.removed_row_count, 1);
    assert_eq!(dropped.adjusted_outlier_cell_count, 0);
    assert_eq!(dropped.outlier_removed_row_count, 1);
    assert_eq!(dropped.frame.height(), 4);
}

#[test]
fn lazy_recipe_combines_split_and_merge_columns() {
    let frame = df![
        "full_name" => ["Ada Lovelace", "Grace Hopper"],
        "team" => ["Math", "Navy"]
    ]
    .expect("el frame de texto debe ser válido");
    let recipe = TransformRecipe {
        split_column: Some(SplitColumnRecipe {
            source: "full_name".into(),
            delimiter: " ".into(),
            names: vec!["first".into(), "last".into()],
            drop_source: false,
        }),
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["full_name".into(), "team".into()],
            name: "label".into(),
            separator: " — ".into(),
            drop_sources: false,
        }),
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome =
        apply_recipe_to_frame(&frame, &recipe).expect("split y merge deben compartir el plan lazy");

    assert_eq!(outcome.split_column_count, 2);
    assert_eq!(outcome.merged_column_count, 1);
    let page = dataset_page(&outcome.frame, 0, 10).expect("la página debe ser válida");
    assert_eq!(page.rows[0][2].as_deref(), Some("Ada"));
    assert_eq!(page.rows[0][3].as_deref(), Some("Lovelace"));
    assert_eq!(page.rows[0][4].as_deref(), Some("Ada Lovelace — Math"));
}

#[test]
fn structural_recipe_supports_all_explicit_date_formats_and_datetime_targets() {
    for (value, format) in [
        ("2025-12-31", RecipeDateFormat::Ymd),
        ("31/12/2025", RecipeDateFormat::Dmy),
        ("12/31/2025", RecipeDateFormat::Mdy),
        ("2025-12-31T23:15:30Z", RecipeDateFormat::Iso8601),
    ] {
        let column = Series::new("when".into(), [value]).into_column();
        let converted = strict_date_column(&column, format, RecipeDateTarget::Datetime)
            .expect("el formato explícito debe aceptarse");
        assert!(matches!(
            converted.dtype(),
            polars::prelude::DataType::Datetime(_, _)
        ));
        // QA-42: the value, not only the type, so a day/month swap fails.
        let day = converted
            .cast(&DataType::Date)
            .expect("la fecha debe poder leerse como día")
            .get(0)
            .expect("hay un valor")
            .to_string();
        assert_eq!(day, "2025-12-31", "{format:?}");
    }
    // The ambiguous 03/04/2025 is 3 April with Dmy and 4 March with Mdy.
    for (format, expected) in [
        (RecipeDateFormat::Dmy, "2025-04-03"),
        (RecipeDateFormat::Mdy, "2025-03-04"),
    ] {
        let column = Series::new("when".into(), ["03/04/2025"]).into_column();
        let converted = strict_date_column(&column, format, RecipeDateTarget::Date)
            .expect("el formato explícito debe aceptarse");
        let day = converted.get(0).expect("hay un valor").to_string();
        assert_eq!(day, expected, "{format:?}");
    }
}

#[test]
fn legacy_date_cleaning_skips_ambiguous_columns_instead_of_creating_nulls() {
    let frame = df![
        "safe" => &["2025-01-02", "2025-01-03", "2025-01-04", "2025-01-05"],
        "ambiguous" => &["01/02/2025", "02/03/2025", "2025/04/05", "May 6, 2025"]
    ]
    .expect("la fixture de fechas debe construirse");

    let (cleaned, changed_rows, changed_cells, changed_columns) =
        parse_inferred_date_columns(&frame).expect("el parseo conservador debe completarse");

    assert!(matches!(
        cleaned.column("safe").unwrap().dtype(),
        polars::prelude::DataType::Datetime(_, _)
    ));
    assert_eq!(
        cleaned.column("ambiguous").unwrap().dtype(),
        &DataType::String
    );
    assert_eq!(changed_rows, 4);
    assert_eq!(changed_cells, 4);
    assert_eq!(changed_columns.len(), 1);
    assert_eq!(changed_columns[0].name, "safe");
}

#[test]
fn legacy_numeric_cast_skips_identifiers_and_leading_zero_codes() {
    let frame = df![
        "amount" => &["10.5", "11.5", "12.5"],
        "code" => &["001", "002", "003"],
        "customer_id" => &["100", "101", "102"]
    ]
    .expect("la fixture numérica debe construirse");

    let (cast, changed_rows, changed_cells, changed_columns) =
        cast_inferred_numeric_columns(&frame).expect("el cast seguro debe completarse");

    assert_eq!(cast.column("amount").unwrap().dtype(), &DataType::Float64);
    assert_eq!(cast.column("code").unwrap().dtype(), &DataType::String);
    assert_eq!(
        cast.column("customer_id").unwrap().dtype(),
        &DataType::String
    );
    assert_eq!(changed_rows, 3);
    assert_eq!(changed_cells, 3);
    assert_eq!(changed_columns.len(), 1);
    assert_eq!(changed_columns[0].name, "amount");
}

#[test]
fn structural_recipe_rolls_back_fully_on_invalid_value_and_does_not_create_undo() {
    let path = temporary_csv("count\n1\nnot-an-integer\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let original = frame.clone();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "count".into(),
            to: "units".into(),
        }],
        casts: vec![RecipeCast {
            column: "count".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        date_parses: vec![],
        ..Default::default()
    };

    let error = apply_recipe_to_dataset(&mut dataset, &recipe)
        .expect_err("un valor inválido debe abortar toda la receta");
    assert!(error.contains("fila 2"));
    assert!(dataset.frame.equals_missing(&original));
    assert!(!dataset.history.state().can_undo);
    assert!(!dataset.history.state().can_redo);

    let calculation_error = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            renames: vec![RecipeRename {
                from: "count".into(),
                to: "units".into(),
            }],
            calculated_column: Some(CalculatedColumnRecipe {
                name: "ratio".into(),
                source: "count".into(),
                operation: CalculatedOperation::Divide,
                operand: Some(CalculatedOperand {
                    kind: CalculatedOperandKind::Literal,
                    value: "0".into(),
                }),
            }),
            ..Default::default()
        },
    )
    .expect_err("el cálculo inválido debe abortar también el renombrado");
    // QA-42: one cause, not «either message»: the text row stops the
    // calculation before the division by zero is reached.
    assert!(
        calculation_error.contains("La fila 2 de 'count' debe ser un número finito"),
        "{calculation_error}"
    );
    assert!(dataset.frame.equals_missing(&original));
    assert!(!dataset.history.state().can_undo);

    // Without its source file, preparing the response fails.
    drop(path);
    let metadata_error = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            renames: vec![RecipeRename {
                from: "count".into(),
                to: "units".into(),
            }],
            casts: vec![],
            date_parses: vec![],
            ..Default::default()
        },
    )
    .expect_err("un fallo al preparar la respuesta también debe abortar");
    assert!(metadata_error.contains("metadatos"));
    assert!(dataset.frame.equals_missing(&original));
    assert!(!dataset.history.state().can_undo);
}

#[test]
fn empty_or_already_satisfied_recipe_is_a_noop_without_history() {
    let path = temporary_csv("value\n1\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            renames: vec![RecipeRename {
                from: "value".into(),
                to: "value".into(),
            }],
            casts: vec![],
            date_parses: vec![],
            ..Default::default()
        },
    )
    .expect("una receta ya satisfecha debe ser válida");
    assert!(!result.changed);
    assert!(!dataset.history.state().can_undo);
}

#[test]
fn structural_recipe_rejects_cross_step_conflicts_and_final_name_collisions() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("a".into(), ["2025-01-01"]).into_column(),
            Series::new("b".into(), ["value"]).into_column(),
        ],
    )
    .unwrap();
    let conflict = TransformRecipe {
        casts: vec![RecipeCast {
            column: "a".into(),
            target: RecipeCastTarget::String,
            decimal_separator: None,
        }],
        date_parses: vec![RecipeDateParse {
            column: "a".into(),
            format: RecipeDateFormat::Ymd,
            target: RecipeDateTarget::Date,
        }],
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &conflict)
        .err()
        .unwrap()
        .contains("misma receta"));

    let collision = TransformRecipe {
        renames: vec![RecipeRename {
            from: "a".into(),
            to: "b".into(),
        }],
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &collision)
        .err()
        .unwrap()
        .contains("duplicados"));
}

#[test]
fn recipe_filters_use_stable_and_null_safe_semantics() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "city".into(),
                [
                    Some("Santo Domingo"),
                    Some("Santiago"),
                    None,
                    Some("santo cielo"),
                ],
            )
            .into_column(),
            Series::new(
                "amount".into(),
                [Some("10"), Some("20"), Some("30"), Some("40")],
            )
            .into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        filters: vec![
            RecipeFilter {
                column: "city".into(),
                operator: RecipeFilterOperator::Contains,
                value: Some("SANTO".into()),
            },
            RecipeFilter {
                column: "amount".into(),
                operator: RecipeFilterOperator::Gte,
                value: Some("20".into()),
            },
        ],
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        removed_row_count: removed,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(removed, 3);
    assert_eq!(
        dataset_page(&result, 0, 10).unwrap().rows[0][0].as_deref(),
        Some("santo cielo")
    );

    let null_filter = TransformRecipe {
        filters: vec![RecipeFilter {
            column: "city".into(),
            operator: RecipeFilterOperator::IsNull,
            value: None,
        }],
        ..Default::default()
    };
    assert_eq!(
        apply_recipe_to_frame(&frame, &null_filter)
            .unwrap()
            .frame
            .height(),
        1
    );
}

#[test]
fn lazy_recipe_casts_filters_and_calculates_in_one_plan() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("amount".into(), ["5", "12", "20"]).into_column(),
            Series::new("segment".into(), ["discard", "keep", "keep"]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "amount".into(),
            target: RecipeCastTarget::Decimal,
            decimal_separator: None,
        }],
        filters: vec![RecipeFilter {
            column: "amount".into(),
            operator: RecipeFilterOperator::Gte,
            value: Some("10".into()),
        }],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "total".into(),
            source: "amount".into(),
            operation: CalculatedOperation::Multiply,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "2".into(),
            }),
        }),
        ..Default::default()
    };

    let RecipeFrameOutcome {
        frame: result,
        converted_column_count: converted,
        removed_row_count: removed,
        calculated_column_count: calculated,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).expect("la receta simple debe usar lazy");
    assert_eq!(converted, 1);
    assert_eq!(removed, 1);
    assert_eq!(calculated, 1);
    assert_eq!(result.column("amount").unwrap().dtype(), &DataType::Float64);
    assert_eq!(
        dataset_page(&result, 0, 10).unwrap().rows[0][2].as_deref(),
        Some("24.0")
    );
    assert_eq!(
        dataset_page(&result, 0, 10).unwrap().rows[1][2].as_deref(),
        Some("40.0")
    );
}

#[test]
fn lazy_group_summary_preserves_stable_groups_nulls_and_counts() {
    let frame = DataFrame::new(
        5,
        vec![
            Series::new(
                "group".into(),
                [Some("B"), None, Some("B"), None, Some("A")],
            )
            .into_column(),
            Series::new(
                "value".into(),
                [Some("2"), None, Some("4"), Some("8"), None],
            )
            .into_column(),
            Series::new(
                "label".into(),
                [Some("z"), Some("x"), Some("a"), Some("x"), None],
            )
            .into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "value".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["group".into()],
            aggregations: vec![
                SummaryAggregation {
                    column: "value".into(),
                    operation: SummaryOperation::Sum,
                },
                SummaryAggregation {
                    column: "value".into(),
                    operation: SummaryOperation::Mean,
                },
                SummaryAggregation {
                    column: "value".into(),
                    operation: SummaryOperation::Count,
                },
                SummaryAggregation {
                    column: "label".into(),
                    operation: SummaryOperation::CountUnique,
                },
                SummaryAggregation {
                    column: "label".into(),
                    operation: SummaryOperation::Min,
                },
            ],
        }),
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        converted_column_count: cast_count,
        removed_row_count: removed,
        group_count: groups,
        aggregated_column_count: aggregations,
        collapsed_row_count: collapsed,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (cast_count, removed, groups, aggregations, collapsed),
        (1, 0, 3, 5, 2)
    );
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("B"));
    assert_eq!(rows[1][0], None);
    assert_eq!(rows[0][1].as_deref(), Some("6"));
    assert_eq!(rows[1][1].as_deref(), Some("8"));
    assert_eq!(rows[2][1].as_deref(), Some("0"));
    assert_eq!(rows[1][3].as_deref(), Some("2"));
    assert_eq!(rows[1][4].as_deref(), Some("1"));
    assert_eq!(rows[2][5], None);
}

#[test]
fn text_minimum_and_maximum_match_between_eager_and_lazy() {
    // FUN-73: "a" < "a b" < "a!" as text; quoted they reorder.
    let frame = df![
        "group" => &["g", "g", "g", "h", "h"],
        "label" => &["a b", "a", "a!", "z z", "z"]
    ]
    .unwrap();
    let recipe = TransformRecipe {
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["group".into()],
            aggregations: vec![
                SummaryAggregation {
                    column: "label".into(),
                    operation: SummaryOperation::Min,
                },
                SummaryAggregation {
                    column: "label".into(),
                    operation: SummaryOperation::Max,
                },
            ],
        }),
        ..Default::default()
    };
    let eager = dataset_page(
        &apply_eager_recipe_to_frame(&frame, &recipe).unwrap().frame,
        0,
        10,
    )
    .unwrap()
    .rows;
    let lazy = dataset_page(
        &apply_recipe_to_frame(&frame, &recipe).unwrap().frame,
        0,
        10,
    )
    .unwrap()
    .rows;
    assert_eq!(eager, lazy);
    let min_max = eager
        .iter()
        .map(|row| (row[1].as_deref(), row[2].as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(min_max, [(Some("a"), Some("a!")), (Some("z"), Some("z z"))]);
}

#[test]
fn lazy_group_summary_applies_literal_replacement_before_grouping() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new("group".into(), ["A", "A", "B", "B"]).into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
            Series::new("label".into(), ["x", "x", "x", "y"]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("group".into()),
            find: "A".into(),
            replace: "B".into(),
            regex: false,
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["group".into()],
            aggregations: vec![
                SummaryAggregation {
                    column: "value".into(),
                    operation: SummaryOperation::Sum,
                },
                SummaryAggregation {
                    column: "label".into(),
                    operation: SummaryOperation::CountUnique,
                },
            ],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (
            outcome.replaced_cell_count,
            outcome.group_count,
            outcome.collapsed_row_count
        ),
        (2, 1, 3)
    );
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("B"));
    assert_eq!(rows[0][1].as_deref(), Some("10"));
    assert_eq!(rows[0][2].as_deref(), Some("2"));
}

#[test]
fn lazy_group_summary_filters_before_grouping_and_validates_surviving_rows() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new("group".into(), ["A", "A", "B", "B"]).into_column(),
            Series::new("keep".into(), ["yes", "no", "yes", "no"]).into_column(),
            Series::new("value".into(), [i64::MAX, 1, 2, 20]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        filters: vec![RecipeFilter {
            column: "keep".into(),
            operator: RecipeFilterOperator::Eq,
            value: Some("yes".into()),
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["group".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (
            outcome.removed_row_count,
            outcome.group_count,
            outcome.collapsed_row_count
        ),
        (2, 2, 0)
    );
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("A"));
    assert_eq!(rows[0][1].as_deref(), Some("9223372036854775807"));
    assert_eq!(rows[1][0].as_deref(), Some("B"));
    assert_eq!(rows[1][1].as_deref(), Some("2"));
}

#[test]
fn lazy_group_summary_uses_normalized_contacts_before_grouping() {
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "email".into(),
                [
                    Some(" A@EXAMPLE.COM "),
                    Some("a@example.com"),
                    None,
                    Some("b@example.com"),
                ],
            )
            .into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        contact_normalizations: vec![ContactNormalization {
            column: "email".into(),
            kind: ContactKind::Email,
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["email".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (
            outcome.group_count,
            outcome.collapsed_row_count,
            outcome.normalized_contact_cell_count,
            outcome.normalized_contact_column_count
        ),
        (3, 1, 1, 1)
    );
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("a@example.com"));
    assert_eq!(rows[0][1].as_deref(), Some("3"));
    assert_eq!(rows[1][0], None);
    assert_eq!(rows[1][1].as_deref(), Some("3"));
    assert_eq!(rows[2][0].as_deref(), Some("b@example.com"));
    assert_eq!(rows[2][1].as_deref(), Some("4"));
}

#[test]
fn lazy_group_summary_uses_text_extractions_before_grouping() {
    let frame = DataFrame::new(
        5,
        vec![
            Series::new(
                "text".into(),
                [
                    Some("A 123|east"),
                    Some("A 456|east"),
                    Some("B 123|west"),
                    None,
                    Some("B 999|west"),
                ],
            )
            .into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4, 5]).into_column(),
        ],
    )
    .unwrap();

    for (kind, delimiter, expected_groups) in [
        (ExtractionKind::FirstToken, None, 3),
        (ExtractionKind::LastToken, None, 5),
        (ExtractionKind::Digits, None, 4),
        (ExtractionKind::Letters, None, 3),
        (ExtractionKind::Before, Some("|"), 5),
        (ExtractionKind::After, Some("|"), 3),
    ] {
        let recipe = TransformRecipe {
            text_extractions: vec![TextExtraction {
                source: "text".into(),
                kind,
                name: "key".into(),
                delimiter: delimiter.map(str::to_owned),
            }],
            group_summary: Some(GroupSummaryRecipe {
                group_by: vec!["key".into()],
                aggregations: vec![
                    SummaryAggregation {
                        column: "value".into(),
                        operation: SummaryOperation::Sum,
                    },
                    SummaryAggregation {
                        column: "key".into(),
                        operation: SummaryOperation::CountUnique,
                    },
                ],
            }),
            ..Default::default()
        };
        assert!(lazy_recipe_supported(&frame, &recipe));
        let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
        assert_eq!(
            (
                outcome.group_count,
                outcome.aggregated_column_count,
                outcome.collapsed_row_count,
                outcome.extracted_column_count
            ),
            (expected_groups, 2, 5 - expected_groups, 1)
        );
    }
}

#[test]
fn lazy_group_summary_uses_calculated_columns_before_grouping() {
    let numeric_frame = DataFrame::new(
        4,
        vec![
            Series::new("region".into(), ["A", "A", "B", "B"]).into_column(),
            Series::new("amount".into(), [10_i64, 20, 5, 15]).into_column(),
            Series::new("adjustment".into(), [1_i64, 2, 5, 0]).into_column(),
        ],
    )
    .unwrap();
    let numeric_recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "total".into(),
            source: "amount".into(),
            operation: CalculatedOperation::Add,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Column,
                value: "adjustment".into(),
            }),
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["region".into()],
            aggregations: vec![SummaryAggregation {
                column: "total".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&numeric_frame, &numeric_recipe));
    let numeric_outcome = apply_recipe_to_frame(&numeric_frame, &numeric_recipe).unwrap();
    assert_eq!(
        (
            numeric_outcome.calculated_column_count,
            numeric_outcome.group_count,
            numeric_outcome.aggregated_column_count,
            numeric_outcome.collapsed_row_count
        ),
        (1, 2, 1, 2)
    );
    let numeric_rows = dataset_page(&numeric_outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(numeric_rows[0][0].as_deref(), Some("A"));
    assert_eq!(numeric_rows[0][1].as_deref(), Some("33.0"));
    assert_eq!(numeric_rows[1][0].as_deref(), Some("B"));
    assert_eq!(numeric_rows[1][1].as_deref(), Some("25.0"));

    let text_frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "city".into(),
                [Some("Santo"), Some("Santo"), Some("Santiago"), None],
            )
            .into_column(),
            Series::new("code".into(), [Some("1"), Some("2"), Some("1"), Some("3")]).into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
        ],
    )
    .unwrap();
    let text_recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "label".into(),
            source: "city".into(),
            operation: CalculatedOperation::Concat,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Column,
                value: "code".into(),
            }),
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["label".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&text_frame, &text_recipe));
    let text_outcome = apply_recipe_to_frame(&text_frame, &text_recipe).unwrap();
    assert_eq!(
        (
            text_outcome.calculated_column_count,
            text_outcome.group_count,
            text_outcome.collapsed_row_count
        ),
        (1, 4, 0)
    );
}

#[test]
fn lazy_group_summary_uses_split_and_merge_columns_before_grouping() {
    let split_frame = DataFrame::new(
        5,
        vec![
            Series::new(
                "location".into(),
                [
                    Some("north|A"),
                    Some("north|B"),
                    Some("south|A"),
                    None,
                    Some("south|B"),
                ],
            )
            .into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4, 5]).into_column(),
        ],
    )
    .unwrap();
    let split_recipe = TransformRecipe {
        split_column: Some(SplitColumnRecipe {
            source: "location".into(),
            delimiter: "|".into(),
            names: vec!["region".into(), "branch".into()],
            drop_source: true,
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["region".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&split_frame, &split_recipe));
    let split_outcome = apply_recipe_to_frame(&split_frame, &split_recipe).unwrap();
    assert_eq!(
        (
            split_outcome.split_column_count,
            split_outcome.dropped_source_column_count,
            split_outcome.group_count,
            split_outcome.aggregated_column_count,
            split_outcome.collapsed_row_count
        ),
        (2, 1, 3, 1, 2)
    );
    let split_rows = dataset_page(&split_outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(split_rows[0][0].as_deref(), Some("north"));
    assert_eq!(split_rows[0][1].as_deref(), Some("3"));
    assert_eq!(split_rows[1][0].as_deref(), Some("south"));
    assert_eq!(split_rows[1][1].as_deref(), Some("8"));
    assert_eq!(split_rows[2][0], None);
    assert_eq!(split_rows[2][1].as_deref(), Some("4"));

    let eager_outcome = apply_eager_recipe_to_frame(&split_frame, &split_recipe).unwrap();
    assert_eq!(
        (
            eager_outcome.split_column_count,
            eager_outcome.dropped_source_column_count,
            eager_outcome.group_count,
            eager_outcome.aggregated_column_count,
            eager_outcome.collapsed_row_count
        ),
        (2, 1, 3, 1, 2)
    );

    let merge_frame = DataFrame::new(
        4,
        vec![
            Series::new("first".into(), [Some("A"), Some("A"), None, None]).into_column(),
            Series::new("last".into(), [Some("x"), Some("x"), Some("z"), None]).into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
        ],
    )
    .unwrap();
    let merge_recipe = TransformRecipe {
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["first".into(), "last".into()],
            name: "full_name".into(),
            separator: " ".into(),
            drop_sources: true,
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["full_name".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&merge_frame, &merge_recipe));
    let merge_outcome = apply_recipe_to_frame(&merge_frame, &merge_recipe).unwrap();
    assert_eq!(
        (
            merge_outcome.merged_column_count,
            merge_outcome.dropped_source_column_count,
            merge_outcome.group_count,
            merge_outcome.aggregated_column_count,
            merge_outcome.collapsed_row_count
        ),
        (1, 2, 3, 1, 1)
    );
    let merge_rows = dataset_page(&merge_outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(merge_rows[0][0].as_deref(), Some("A x"));
    assert_eq!(merge_rows[0][1].as_deref(), Some("3"));
    assert_eq!(merge_rows[1][0].as_deref(), Some("z"));
    assert_eq!(merge_rows[1][1].as_deref(), Some("3"));
    assert_eq!(merge_rows[2][0], None);
    assert_eq!(merge_rows[2][1].as_deref(), Some("4"));
}

#[test]
fn lazy_group_summary_uses_date_parts_before_grouping() {
    let epoch = NaiveDate::from_ymd_opt(1970, 1, 1).unwrap();
    let days_since_epoch = |year: i32, month: u32, day: u32| {
        (NaiveDate::from_ymd_opt(year, month, day).unwrap() - epoch).num_days() as i32
    };
    let millis = |value: &str| {
        NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S")
            .unwrap()
            .and_utc()
            .timestamp_millis()
    };
    let frame = DataFrame::new(
        4,
        vec![
            Series::new(
                "when_date".into(),
                [
                    Some(days_since_epoch(2024, 1, 2)),
                    Some(days_since_epoch(2024, 2, 3)),
                    Some(days_since_epoch(2025, 1, 2)),
                    None,
                ],
            )
            .cast(&DataType::Date)
            .unwrap()
            .into_column(),
            Series::new(
                "when_datetime".into(),
                [
                    Some(millis("2024-01-02 00:00:00")),
                    Some(millis("2024-02-03 00:00:00")),
                    Some(millis("2025-01-02 00:00:00")),
                    None,
                ],
            )
            .cast(&DataType::Datetime(TimeUnit::Milliseconds, None))
            .unwrap()
            .into_column(),
            Series::new("value".into(), [1_i64, 2, 3, 4]).into_column(),
        ],
    )
    .unwrap();

    let year_recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "year".into(),
            source: "when_date".into(),
            operation: CalculatedOperation::Year,
            operand: None,
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["year".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &year_recipe));
    let year_outcome = apply_recipe_to_frame(&frame, &year_recipe).unwrap();
    assert_eq!(
        (
            year_outcome.calculated_column_count,
            year_outcome.group_count,
            year_outcome.aggregated_column_count,
            year_outcome.collapsed_row_count
        ),
        (1, 3, 1, 1)
    );
    let year_rows = dataset_page(&year_outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(year_rows[0][0].as_deref(), Some("2024"));
    assert_eq!(year_rows[0][1].as_deref(), Some("3"));
    assert_eq!(year_rows[1][0].as_deref(), Some("2025"));
    assert_eq!(year_rows[1][1].as_deref(), Some("3"));
    assert_eq!(year_rows[2][0], None);
    assert_eq!(year_rows[2][1].as_deref(), Some("4"));

    let month_recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "month".into(),
            source: "when_datetime".into(),
            operation: CalculatedOperation::Month,
            operand: None,
        }),
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["month".into()],
            aggregations: vec![SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            }],
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &month_recipe));
    let month_outcome = apply_recipe_to_frame(&frame, &month_recipe).unwrap();
    assert_eq!(
        (
            month_outcome.calculated_column_count,
            month_outcome.group_count,
            month_outcome.collapsed_row_count
        ),
        (1, 3, 1)
    );
    let month_rows = dataset_page(&month_outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(month_rows[0][0].as_deref(), Some("1"));
    assert_eq!(month_rows[0][1].as_deref(), Some("4"));
    assert_eq!(month_rows[1][0].as_deref(), Some("2"));
    assert_eq!(month_rows[1][1].as_deref(), Some("2"));
    assert_eq!(month_rows[2][0], None);
    assert_eq!(month_rows[2][1].as_deref(), Some("4"));
}

#[test]
fn lazy_contact_normalization_preserves_nulls_and_counts_changes() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("email".into(), [Some(" İ@EXAMPLE.COM "), None]).into_column(),
            Series::new("phone".into(), [" +1 (809) 555-01 ", "1+2"]).into_column(),
            Series::new("address".into(), ["  Calle\u{a0}Uno\u{2003}Norte ", "ok"]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        contact_normalizations: vec![
            ContactNormalization {
                column: "email".into(),
                kind: ContactKind::Email,
            },
            ContactNormalization {
                column: "phone".into(),
                kind: ContactKind::Phone,
            },
            ContactNormalization {
                column: "address".into(),
                kind: ContactKind::Address,
            },
        ],
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        normalized_contact_cell_count: changed,
        normalized_contact_column_count: columns,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!((changed, columns), (4, 3));
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("i\u{307}@example.com"));
    assert_eq!(rows[0][1].as_deref(), Some("+180955501"));
    assert_eq!(rows[1][1].as_deref(), Some("12"));
    assert_eq!(rows[0][2].as_deref(), Some("Calle Uno Norte"));
    assert_eq!(rows[1][2].as_deref(), Some("ok"));
    assert_eq!(rows[1][0], None);
}

#[test]
fn lazy_text_extraction_preserves_unicode_tokens_runs_and_missing_matches() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("text".into(), [Some("  José Pérez 123🙂resto"), None]).into_column(),
            Series::new("arabic".into(), [Some("١٢ abc 45"), None]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        text_extractions: vec![
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::FirstToken,
                name: "first".into(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::LastToken,
                name: "last".into(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::Letters,
                name: "letters".into(),
                delimiter: None,
            },
            TextExtraction {
                source: "arabic".into(),
                kind: ExtractionKind::Digits,
                name: "digits".into(),
                delimiter: None,
            },
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::Before,
                name: "before".into(),
                delimiter: Some("🙂".into()),
            },
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::After,
                name: "after".into(),
                delimiter: Some("🙂".into()),
            },
            TextExtraction {
                source: "text".into(),
                kind: ExtractionKind::Before,
                name: "missing".into(),
                delimiter: Some("NO".into()),
            },
        ],
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        extracted_column_count: extracted,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(extracted, 7);
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][2].as_deref(), Some("José"));
    assert_eq!(rows[0][4].as_deref(), Some("José"));
    assert_eq!(rows[0][5].as_deref(), Some("45"));
    assert_eq!(rows[0][7].as_deref(), Some("resto"));
    assert_eq!(rows[0][8], None);
    assert_eq!(rows[1][8], None);
}

#[test]
fn lazy_calculated_division_and_concat_preserve_nulls_and_validate_results() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("left".into(), [Some("10"), None, Some("20")]).into_column(),
            Series::new("right".into(), [Some("A"), Some("B"), Some("C")]).into_column(),
        ],
    )
    .unwrap();
    let concat = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "label".into(),
            source: "left".into(),
            operation: CalculatedOperation::Concat,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Column,
                value: "right".into(),
            }),
        }),
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        calculated_column_count: calculated,
        ..
    } = apply_recipe_to_frame(&frame, &concat).unwrap();
    assert_eq!(calculated, 1);
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][2].as_deref(), Some("10A"));
    assert_eq!(rows[1][2], None);

    let divide = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "ratio".into(),
            source: "left".into(),
            operation: CalculatedOperation::Divide,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "2".into(),
            }),
        }),
        ..Default::default()
    };
    let result = apply_recipe_to_frame(&frame, &divide).unwrap().frame;
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][2].as_deref(), Some("5.0"));
    assert_eq!(rows[1][2], None);
    assert_eq!(rows[2][2].as_deref(), Some("10.0"));
}

#[test]
fn recipe_filters_validate_the_same_input_independent_of_order() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("group".into(), ["keep", "discard"]).into_column(),
            Series::new("amount".into(), ["10", "invalid"]).into_column(),
        ],
    )
    .unwrap();
    let selective = RecipeFilter {
        column: "group".into(),
        operator: RecipeFilterOperator::Eq,
        value: Some("keep".into()),
    };
    let numeric = RecipeFilter {
        column: "amount".into(),
        operator: RecipeFilterOperator::Gt,
        value: Some("5".into()),
    };

    for filters in [
        vec![selective.clone(), numeric.clone()],
        vec![numeric.clone(), selective.clone()],
    ] {
        let error = apply_recipe_to_frame(
            &frame,
            &TransformRecipe {
                filters,
                ..Default::default()
            },
        )
        .expect_err("el valor inválido debe rechazarse sin importar el orden");
        assert!(error.contains("fila 2"));
    }
}

#[test]
fn recipe_calculation_remaps_column_operands_and_preserves_nulls() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("price".into(), [Some("10"), None, Some("5")]).into_column(),
            Series::new("quantity".into(), [Some("2"), Some("3"), Some("4")]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "quantity".into(),
            to: "units".into(),
        }],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "total".into(),
            source: "price".into(),
            operation: CalculatedOperation::Multiply,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Column,
                value: "quantity".into(),
            }),
        }),
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        calculated_column_count: calculated,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(calculated, 1);
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][2].as_deref(), Some("20.0"));
    assert_eq!(rows[1][2], None);
    assert_eq!(rows[2][2].as_deref(), Some("20.0"));
}

#[test]
fn recipe_rejects_division_by_zero_precision_loss_and_too_many_filters() {
    let frame = DataFrame::new(
        1,
        vec![Series::new("value".into(), ["9007199254740993"]).into_column()],
    )
    .unwrap();
    let divide = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "result".into(),
            source: "value".into(),
            operation: CalculatedOperation::Divide,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "0".into(),
            }),
        }),
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &divide)
        .err()
        .unwrap()
        .contains("precisión"));

    let safe = DataFrame::new(1, vec![Series::new("value".into(), ["1"]).into_column()]).unwrap();
    assert!(apply_recipe_to_frame(&safe, &divide)
        .err()
        .unwrap()
        .contains("División por cero"));
    let too_many = TransformRecipe {
        filters: (0..4)
            .map(|_| RecipeFilter {
                column: "value".into(),
                operator: RecipeFilterOperator::Eq,
                value: Some("1".into()),
            })
            .collect(),
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&safe, &too_many)
        .err()
        .unwrap()
        .contains("máximo tres"));
}

#[test]
fn calculated_datetime_parts_support_values_before_unix_epoch() {
    let datetime = Series::new("when".into(), [Some(-1_i64)])
        .cast(&polars::prelude::DataType::Datetime(
            TimeUnit::Milliseconds,
            None,
        ))
        .unwrap()
        .into_column();
    let frame = DataFrame::new(1, vec![datetime]).unwrap();
    let recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "year".into(),
            source: "when".into(),
            operation: CalculatedOperation::Year,
            operand: None,
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&frame, &recipe));
    let result = apply_recipe_to_frame(&frame, &recipe).unwrap().frame;
    assert_eq!(
        dataset_page(&result, 0, 1).unwrap().rows[0][1].as_deref(),
        Some("1969")
    );

    for (operation, expected) in [
        (CalculatedOperation::Month, "12"),
        (CalculatedOperation::Day, "31"),
    ] {
        let recipe = TransformRecipe {
            calculated_column: Some(CalculatedColumnRecipe {
                name: "part".into(),
                source: "when".into(),
                operation,
                operand: None,
            }),
            ..Default::default()
        };
        assert!(lazy_recipe_supported(&frame, &recipe));
        let result = apply_recipe_to_frame(&frame, &recipe).unwrap().frame;
        assert_eq!(
            dataset_page(&result, 0, 1).unwrap().rows[0][1].as_deref(),
            Some(expected)
        );
    }

    let date = Series::new("when".into(), [Some(0_i32), None, Some(31)])
        .cast(&polars::prelude::DataType::Date)
        .unwrap()
        .into_column();
    let date_frame = DataFrame::new(3, vec![date]).unwrap();
    let date_recipe = TransformRecipe {
        calculated_column: Some(CalculatedColumnRecipe {
            name: "day".into(),
            source: "when".into(),
            operation: CalculatedOperation::Day,
            operand: None,
        }),
        ..Default::default()
    };
    assert!(lazy_recipe_supported(&date_frame, &date_recipe));
    let result = apply_recipe_to_frame(&date_frame, &date_recipe)
        .unwrap()
        .frame;
    let rows = dataset_page(&result, 0, 3).unwrap().rows;
    assert_eq!(rows[0][1].as_deref(), Some("1"));
    assert_eq!(rows[1][1], None);
    assert_eq!(rows[2][1].as_deref(), Some("1"));

    let extreme = Series::new("when".into(), [Some(i64::MAX)])
        .cast(&polars::prelude::DataType::Datetime(
            TimeUnit::Milliseconds,
            None,
        ))
        .unwrap()
        .into_column();
    let extreme_frame = DataFrame::new(1, vec![extreme]).unwrap();
    assert!(apply_recipe_to_frame(&extreme_frame, &recipe)
        .err()
        .unwrap()
        .contains("fuera del rango"));
}

#[test]
fn find_replace_is_literal_unicode_null_safe_and_counts_cells() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("text".into(), [Some("á-á"), Some("á"), None]).into_column(),
            Series::new("number".into(), [1_i64, 2, 3]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".into()),
            find: "á".into(),
            replace: "🙂".into(),
            regex: false,
        }),
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        replaced_cell_count: replaced,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(replaced, 2);
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("🙂-🙂"));
    assert_eq!(rows[2][0], None);
    assert_eq!(
        result.column("number").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    let identical = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".into()),
            find: "á".into(),
            replace: "á".into(),
            regex: false,
        }),
        ..Default::default()
    };
    assert_eq!(
        apply_recipe_to_frame(&frame, &identical)
            .unwrap()
            .replaced_cell_count,
        0
    );
}

#[test]
fn eager_find_replace_regex_supports_captures_and_counts_changed_cells() {
    let frame = DataFrame::new(
        3,
        vec![Series::new("text".into(), [Some("Ana-01"), Some("Luis-02"), None]).into_column()],
    )
    .unwrap();
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".into()),
            find: r"([A-Za-z]+)-(\d+)".into(),
            replace: "$2:$1".into(),
            regex: true,
        }),
        ..Default::default()
    };

    let outcome = apply_eager_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(outcome.replaced_cell_count, 2);
    assert_eq!(
        dataset_page(&outcome.frame, 0, 10).unwrap().rows,
        vec![
            vec![Some("01:Ana".into())],
            vec![Some("02:Luis".into())],
            vec![None],
        ]
    );
}

#[test]
fn lazy_find_replace_regex_supports_captures_and_counts_changed_cells() {
    let frame = DataFrame::new(
        3,
        vec![Series::new("text".into(), [Some("Ana-01"), Some("Luis-02"), None]).into_column()],
    )
    .unwrap();
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".into()),
            find: r"([A-Za-z]+)-(\d+)".into(),
            replace: "$2:$1".into(),
            regex: true,
        }),
        ..Default::default()
    };

    assert!(lazy_recipe_supported(&frame, &recipe));
    let outcome = apply_lazy_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(outcome.replaced_cell_count, 2);
    assert_eq!(
        dataset_page(&outcome.frame, 0, 10).unwrap().rows,
        vec![
            vec![Some("01:Ana".into())],
            vec![Some("02:Luis".into())],
            vec![None],
        ]
    );
}

#[test]
fn invalid_find_replace_regex_is_rejected_before_eager_or_lazy_execution() {
    let frame = DataFrame::new(
        1,
        vec![Series::new("text".into(), [Some("Ana")]).into_column()],
    )
    .unwrap();
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("text".into()),
            find: "[".into(),
            replace: "x".into(),
            regex: true,
        }),
        ..Default::default()
    };

    assert!(apply_eager_recipe_to_frame(&frame, &recipe)
        .expect_err("el patrón eager debe fallar")
        .contains("expresión regular válida"));
    assert!(apply_lazy_recipe_to_frame(&frame, &recipe)
        .expect_err("el patrón lazy debe fallar")
        .contains("expresión regular válida"));
}

#[test]
fn find_replace_all_text_columns_skips_physical_non_text_and_remaps_rename() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("first".into(), ["x value"]).into_column(),
            Series::new("second".into(), ["x"]).into_column(),
            Series::new("count".into(), [10_i64]).into_column(),
        ],
    )
    .unwrap();
    let all = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::AllTextColumns,
            column: None,
            find: "x".into(),
            replace: "y".into(),
            regex: false,
        }),
        ..Default::default()
    };
    assert_eq!(
        apply_recipe_to_frame(&frame, &all)
            .unwrap()
            .replaced_cell_count,
        2
    );

    let renamed = TransformRecipe {
        renames: vec![RecipeRename {
            from: "first".into(),
            to: "title".into(),
        }],
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("first".into()),
            find: "x".into(),
            replace: "z".into(),
            regex: false,
        }),
        ..Default::default()
    };
    let result = apply_recipe_to_frame(&frame, &renamed).unwrap().frame;
    assert_eq!(
        dataset_page(&result, 0, 1).unwrap().rows[0][0].as_deref(),
        Some("z value")
    );
}

#[test]
fn lazy_find_replace_counts_after_string_cast_and_preserves_nulls() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("code".into(), [12_i64, 20, 30]).into_column(),
            Series::new("note".into(), [Some("x"), None, Some("z")]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "code".into(),
            target: RecipeCastTarget::String,
            decimal_separator: None,
        }],
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("code".into()),
            find: "2".into(),
            replace: "X".into(),
            regex: false,
        }),
        ..Default::default()
    };

    let RecipeFrameOutcome {
        frame: result,
        converted_column_count: converted,
        replaced_cell_count: replaced,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(converted, 1);
    assert_eq!(replaced, 2);
    assert_eq!(result.column("code").unwrap().dtype(), &DataType::String);
    assert_eq!(
        dataset_page(&result, 0, 3).unwrap().rows,
        vec![
            vec![Some("1X".into()), Some("x".into())],
            vec![Some("X0".into()), None],
            vec![Some("30".into()), Some("z".into())],
        ]
    );
}

#[test]
fn keep_columns_remaps_reorders_and_reports_drops() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("a".into(), ["A"]).into_column(),
            Series::new("b".into(), ["B"]).into_column(),
            Series::new("c".into(), ["C"]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "a".into(),
            to: "alpha".into(),
        }],
        keep_columns: Some(vec!["c".into(), "a".into()]),
        ..Default::default()
    };
    let RecipeFrameOutcome {
        frame: result,
        dropped_column_count: dropped,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(dropped, 1);
    assert_eq!(
        result
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["c", "alpha"]
    );
}

#[test]
fn keep_columns_rejects_empty_duplicate_missing_and_dropped_calculation_source() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("a".into(), ["1"]).into_column(),
            Series::new("b".into(), ["2"]).into_column(),
        ],
    )
    .unwrap();
    for keep in [vec![], vec!["a".into(), "a".into()], vec!["missing".into()]] {
        assert!(apply_recipe_to_frame(
            &frame,
            &TransformRecipe {
                keep_columns: Some(keep),
                ..Default::default()
            }
        )
        .is_err());
    }
    let calculation = TransformRecipe {
        keep_columns: Some(vec!["b".into()]),
        calculated_column: Some(CalculatedColumnRecipe {
            name: "result".into(),
            source: "a".into(),
            operation: CalculatedOperation::Add,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "1".into(),
            }),
        }),
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &calculation)
        .err()
        .unwrap()
        .contains("no está entre las columnas conservadas"));

    let renamed_success = TransformRecipe {
        renames: vec![RecipeRename {
            from: "a".into(),
            to: "alpha".into(),
        }],
        keep_columns: Some(vec!["a".into()]),
        calculated_column: Some(CalculatedColumnRecipe {
            name: "result".into(),
            source: "a".into(),
            operation: CalculatedOperation::Add,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "1".into(),
            }),
        }),
        ..Default::default()
    };
    let result = apply_recipe_to_frame(&frame, &renamed_success)
        .unwrap()
        .frame;
    assert_eq!(
        result
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha", "result"]
    );
}

#[test]
fn reorder_only_keep_columns_publishes_one_undo_revision() {
    let path = temporary_csv("a,b\nA,B\n");
    let (frame, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            keep_columns: Some(vec!["b".into(), "a".into()]),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(result.changed);
    assert_eq!(result.dropped_column_count, 0);
    assert_eq!(
        dataset
            .frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["b", "a"]
    );
    assert!(dataset.history.state().can_undo);
    undo_dataset(&mut dataset).unwrap();
    assert_eq!(
        dataset
            .frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["a", "b"]
    );
}

#[test]
fn split_is_literal_unicode_uses_remainder_and_preserves_missing_null_and_empty() {
    let frame = DataFrame::new(
        4,
        vec![Series::new(
            "path".into(),
            [
                Some("uno🙂dos🙂tres🙂resto"),
                Some("solo"),
                None,
                Some("a🙂"),
            ],
        )
        .into_column()],
    )
    .unwrap();
    let recipe = TransformRecipe {
        split_column: Some(SplitColumnRecipe {
            source: "path".into(),
            delimiter: "🙂".into(),
            names: vec!["first".into(), "second".into(), "third".into()],
            drop_source: false,
        }),
        ..Default::default()
    };
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(outcome.split_column_count, 3);
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][3].as_deref(), Some("tres🙂resto"));
    assert_eq!(rows[1][1].as_deref(), Some("solo"));
    assert_eq!(rows[1][2], None);
    assert_eq!(rows[2][1], None);
    assert_eq!(rows[3][2].as_deref(), Some(""));
    assert_eq!(rows[3][3], None);
}

#[test]
fn merge_preserves_source_order_nulls_empty_strings_and_separator() {
    let frame = DataFrame::new(
        3,
        vec![
            Series::new("a".into(), [Some("A"), None, None]).into_column(),
            Series::new("b".into(), [Some(""), Some("B"), None]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["a".into(), "b".into()],
            name: "joined".into(),
            separator: "🙂".into(),
            drop_sources: true,
        }),
        ..Default::default()
    };
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (
            outcome.merged_column_count,
            outcome.dropped_source_column_count
        ),
        (1, 2)
    );
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("A🙂"));
    assert_eq!(rows[1][0].as_deref(), Some("B"));
    assert_eq!(rows[2][0], None);
}

#[test]
fn lazy_merge_accepts_numeric_source_cast_to_text() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("number".into(), [12_i64, 34]).into_column(),
            Series::new("label".into(), ["A", "B"]).into_column(),
        ],
    )
    .unwrap();
    let recipe = TransformRecipe {
        casts: vec![RecipeCast {
            column: "number".into(),
            target: RecipeCastTarget::String,
            decimal_separator: None,
        }],
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["number".into(), "label".into()],
            name: "joined".into(),
            separator: ":".into(),
            drop_sources: true,
        }),
        ..Default::default()
    };

    let RecipeFrameOutcome {
        frame: result,
        converted_column_count: converted,
        merged_column_count: merged,
        dropped_source_column_count: dropped,
        ..
    } = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!((converted, merged, dropped), (1, 1, 2));
    assert_eq!(
        dataset_page(&result, 0, 2).unwrap().rows,
        vec![vec![Some("12:A".into())], vec![Some("34:B".into())],]
    );
}

#[test]
fn split_merge_remap_renames_and_validate_keep_and_drop_dependencies() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("full".into(), ["A-B"]).into_column(),
            Series::new("other".into(), ["C"]).into_column(),
        ],
    )
    .unwrap();
    let success = TransformRecipe {
        renames: vec![RecipeRename {
            from: "full".into(),
            to: "renamed".into(),
        }],
        keep_columns: Some(vec!["full".into(), "other".into()]),
        split_column: Some(SplitColumnRecipe {
            source: "full".into(),
            delimiter: "-".into(),
            names: vec!["left".into(), "right".into()],
            drop_source: false,
        }),
        merge_columns: Some(MergeColumnsRecipe {
            sources: vec!["full".into(), "other".into()],
            name: "joined".into(),
            separator: ":".into(),
            drop_sources: false,
        }),
        ..Default::default()
    };
    let result = apply_recipe_to_frame(&frame, &success).unwrap().frame;
    assert_eq!(
        dataset_page(&result, 0, 1).unwrap().rows[0][4].as_deref(),
        Some("A-B:C")
    );

    let dropped = TransformRecipe {
        keep_columns: Some(vec!["other".into()]),
        split_column: success.split_column.clone(),
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &dropped)
        .err()
        .unwrap()
        .contains("columnas conservadas"));
    let conflict = TransformRecipe {
        split_column: Some(SplitColumnRecipe {
            drop_source: true,
            ..success.split_column.unwrap()
        }),
        merge_columns: success.merge_columns,
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &conflict)
        .err()
        .unwrap()
        .contains("descartaría"));
}

#[test]
fn invalid_split_collision_rolls_back_combined_recipe_without_undo() {
    let path = temporary_csv("full,existing\nA-B,x\n");
    let (frame, _) = load_csv(&path).unwrap();
    let original = frame.clone();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let recipe = TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("full".into()),
            find: "A".into(),
            replace: "Z".into(),
            regex: false,
        }),
        split_column: Some(SplitColumnRecipe {
            source: "full".into(),
            delimiter: "-".into(),
            names: vec!["existing".into(), "new".into()],
            drop_source: false,
        }),
        ..Default::default()
    };
    assert!(apply_recipe_to_dataset(&mut dataset, &recipe).is_err());
    assert!(dataset.frame.equals_missing(&original));
    assert!(!dataset.history.state().can_undo);
}

#[test]
fn split_and_merge_observe_casts_but_reject_non_text_physical_columns() {
    let frame = DataFrame::new(
        1,
        vec![
            Series::new("number".into(), [12_i64]).into_column(),
            Series::new("text".into(), ["3-4"]).into_column(),
        ],
    )
    .unwrap();
    let cast_to_text = TransformRecipe {
        casts: vec![RecipeCast {
            column: "number".into(),
            target: RecipeCastTarget::String,
            decimal_separator: None,
        }],
        split_column: Some(SplitColumnRecipe {
            source: "number".into(),
            delimiter: "2".into(),
            names: vec!["one".into(), "two".into()],
            drop_source: false,
        }),
        ..Default::default()
    };
    assert_eq!(
        apply_recipe_to_frame(&frame, &cast_to_text)
            .unwrap()
            .split_column_count,
        2
    );

    let cast_away = TransformRecipe {
        casts: vec![RecipeCast {
            column: "text".into(),
            target: RecipeCastTarget::Integer,
            decimal_separator: None,
        }],
        split_column: Some(SplitColumnRecipe {
            source: "text".into(),
            delimiter: "-".into(),
            names: vec!["one".into(), "two".into()],
            drop_source: false,
        }),
        ..Default::default()
    };
    assert!(apply_recipe_to_frame(&frame, &cast_away).is_err());
}

#[test]
fn split_and_merge_commit_as_one_undo_revision_with_metadata() {
    let path = temporary_csv("full,other\nA-B,C\n");
    let (frame, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            split_column: Some(SplitColumnRecipe {
                source: "full".into(),
                delimiter: "-".into(),
                names: vec!["left".into(), "right".into()],
                drop_source: true,
            }),
            merge_columns: Some(MergeColumnsRecipe {
                sources: vec!["left".into(), "other".into()],
                name: "joined".into(),
                separator: ":".into(),
                drop_sources: false,
            }),
            ..Default::default()
        },
    );
    // References produced by split are intentionally outside the contract.
    assert!(result.is_err());
    assert!(!dataset.history.state().can_undo);

    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            split_column: Some(SplitColumnRecipe {
                source: "full".into(),
                delimiter: "-".into(),
                names: vec!["left".into(), "right".into()],
                drop_source: true,
            }),
            merge_columns: None,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            result.split_column_count,
            result.dropped_source_column_count
        ),
        (2, 1)
    );
    assert!(dataset.history.state().can_undo);
    undo_dataset(&mut dataset).unwrap();
    assert_eq!(
        dataset
            .frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec!["full", "other"]
    );
}

#[test]
fn iqr_cap_uses_linear_quantiles_preserves_nulls_and_strict_boundaries() {
    let frame = DataFrame::new(
        6,
        vec![Series::new(
            "value".into(),
            [Some(1_i64), Some(2), Some(3), Some(4), Some(100), None],
        )
        .into_column()],
    )
    .unwrap();
    let recipe = TransformRecipe {
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Cap,
        }],
        ..Default::default()
    };
    let outcome = apply_recipe_to_frame(&frame, &recipe).unwrap();
    assert_eq!(
        (
            outcome.adjusted_outlier_cell_count,
            outcome.outlier_removed_row_count,
            outcome.outlier_column_count
        ),
        (1, 0, 1)
    );
    assert_eq!(
        outcome.frame.column("value").unwrap().dtype(),
        &polars::prelude::DataType::Float64
    );
    let rows = dataset_page(&outcome.frame, 0, 10).unwrap().rows;
    assert_eq!(rows[4][0].as_deref(), Some("7.0"));
    assert_eq!(rows[5][0], None);

    let boundary = DataFrame::new(
        5,
        vec![Series::new("value".into(), [1_i64, 2, 3, 4, 7]).into_column()],
    )
    .unwrap();
    let no_op = apply_recipe_to_frame(&boundary, &recipe).unwrap();
    assert_eq!(no_op.adjusted_outlier_cell_count, 0);
    assert_eq!(
        no_op.frame.column("value").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    let zero_iqr = DataFrame::new(
        4,
        vec![Series::new("value".into(), [5_i64; 4]).into_column()],
    )
    .unwrap();
    assert_eq!(
        apply_recipe_to_frame(&zero_iqr, &recipe)
            .unwrap()
            .adjusted_outlier_cell_count,
        0
    );

    let imputed = apply_recipe_to_frame(
        &frame,
        &TransformRecipe {
            outlier_treatments: vec![OutlierTreatment {
                column: "value".into(),
                action: OutlierAction::Impute,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            imputed.adjusted_outlier_cell_count,
            imputed.outlier_removed_row_count,
            imputed.outlier_column_count
        ),
        (1, 0, 1)
    );
    assert_eq!(
        imputed.frame.column("value").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    assert_eq!(
        imputed.frame.column("value").unwrap().i64().unwrap().get(4),
        Some(3)
    );
    assert_eq!(
        imputed.frame.column("value").unwrap().i64().unwrap().get(5),
        None
    );
}

#[test]
fn direct_outlier_modes_report_affected_rows_and_preserve_nulls() {
    let frame = DataFrame::new(
        6,
        vec![Series::new(
            "amount".into(),
            [Some(1_i64), Some(2), Some(3), Some(4), Some(100), None],
        )
        .into_column()],
    )
    .unwrap();

    let (capped, cap_rows, cap_cells, cap_columns) =
        apply_outlier_mode(&frame, OutlierMode::Cap).unwrap();
    assert_eq!((cap_rows, cap_cells, cap_columns.len()), (1, 1, 1));
    // FUN-16: an integer column stays integer after capping.
    assert_eq!(capped.column("amount").unwrap().dtype(), &DataType::Int64);
    assert_eq!(
        capped.column("amount").unwrap().i64().unwrap().get(4),
        Some(7)
    );
    assert_eq!(capped.column("amount").unwrap().i64().unwrap().get(5), None);

    let (dropped, drop_rows, drop_cells, drop_columns) =
        apply_outlier_mode(&frame, OutlierMode::Drop).unwrap();
    assert_eq!((drop_rows, drop_cells, drop_columns.len()), (1, 1, 1));
    assert_eq!(dropped.height(), 5);
}

#[test]
fn direct_outlier_imputation_preserves_numeric_types_and_audit_column() {
    let frame = DataFrame::new(
        6,
        vec![
            Series::new(
                "amount".into(),
                [Some(1_i64), Some(2), Some(3), Some(4), Some(100), None],
            )
            .into_column(),
            Series::new(
                "ratio".into(),
                [
                    Some(1.0),
                    Some(2.0),
                    Some(3.0),
                    Some(4.0),
                    Some(100.0),
                    None,
                ],
            )
            .into_column(),
            Series::new(
                "_cambios".into(),
                [Some(""), Some(""), Some(""), Some(""), Some("manual"), None],
            )
            .into_column(),
        ],
    )
    .unwrap();

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        impute_outlier_values_in_frame(&frame).unwrap();
    assert_eq!(affected_rows, 1);
    assert_eq!(changed_cells, 2);
    assert_eq!(changed_columns.len(), 2);
    assert_eq!(
        cleaned.column("amount").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    assert_eq!(
        cleaned.column("ratio").unwrap().dtype(),
        &polars::prelude::DataType::Float64
    );
    assert_eq!(
        cleaned.column("amount").unwrap().i64().unwrap().get(4),
        Some(3)
    );
    assert_eq!(
        cleaned.column("ratio").unwrap().f64().unwrap().get(4),
        Some(3.0)
    );
    assert_eq!(
        cleaned.column("_cambios").unwrap().str().unwrap().get(4),
        Some("manual")
    );
    assert_eq!(
        cleaned.column("amount").unwrap().i64().unwrap().get(5),
        None
    );
}

#[test]
fn categorical_imputation_uses_desconocido_without_touching_row_audit() {
    let frame = DataFrame::new(
        5,
        vec![
            Series::new(
                "status".into(),
                [Some("active"), None, Some("inactive"), None, None],
            )
            .into_column(),
            Series::new(
                "_cambios".into(),
                [Some("manual"), None, Some(""), None, None],
            )
            .into_column(),
        ],
    )
    .unwrap();

    let (cleaned, affected_rows, changed_cells, changed_columns) =
        impute_categorical_values_in_frame(&frame, &HashSet::new()).unwrap();
    assert_eq!(affected_rows, 3);
    assert_eq!(changed_cells, 3);
    assert_eq!(changed_columns.len(), 1);
    assert_eq!(changed_columns[0].name, "status");
    assert_eq!(changed_columns[0].changed_cell_count, 3);
    assert_eq!(
        cleaned.column("status").unwrap().str().unwrap().get(1),
        Some("Desconocido")
    );
    assert_eq!(
        cleaned.column("_cambios").unwrap().str().unwrap().get(1),
        None
    );
}

#[test]
fn imputation_never_fills_columns_offered_for_removal() {
    // Preparar recommends removing an empty column or one with 80 % or more
    // nulls; «Desconocido» and the dataset-wide fill leave them as they are.
    let frame = df!(
        "status" => [Some("a"), Some("a"), None, Some("b"), Some("b")],
        "mostly_empty" => [Some("x"), None, None, None, None],
        "empty" => [None::<&str>, None, None, None, None],
        "amount" => [Some(1i64), None, None, None, None]
    )
    .unwrap();

    let (_, _, _, changed_columns) =
        impute_categorical_values_in_frame(&frame, &HashSet::new()).unwrap();
    let names = changed_columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["status"]);

    let (_, _, _, changed_columns) = impute_missing_values_in_frame(&frame).unwrap();
    let names = changed_columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["status"]);
}

#[test]
fn unknown_fill_skips_numbers_stored_as_text() {
    // The profile offers to convert «importe» to a number; «Desconocido» would
    // be an invalid value that blocks the conversion, so it is left alone.
    let frame = df!(
        "status" => [Some("a"), Some("a"), None, Some("b"), Some("b")],
        "importe" => [Some("10"), Some("12.5"), None, Some("7"), Some("3")]
    )
    .unwrap();

    let convertible = HashSet::from(["importe".to_owned()]);
    let (cleaned, _, _, changed_columns) =
        impute_categorical_values_in_frame(&frame, &convertible).unwrap();
    let names = changed_columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["status"]);
    assert_eq!(cleaned.column("importe").unwrap().null_count(), 1);
}

#[test]
fn iqr_drop_treatments_are_order_independent_and_share_one_baseline() {
    let frame = DataFrame::new(
        6,
        vec![
            Series::new("a".into(), [1.0, 2.0, 3.0, 4.0, 100.0, 3.0]).into_column(),
            Series::new("b".into(), [1.0, 2.0, 3.0, 4.0, 3.0, 100.0]).into_column(),
        ],
    )
    .unwrap();
    let treatments = vec![
        OutlierTreatment {
            column: "a".into(),
            action: OutlierAction::Drop,
        },
        OutlierTreatment {
            column: "b".into(),
            action: OutlierAction::Drop,
        },
    ];
    let first = apply_recipe_to_frame(
        &frame,
        &TransformRecipe {
            outlier_treatments: treatments.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    let second = apply_recipe_to_frame(
        &frame,
        &TransformRecipe {
            outlier_treatments: treatments.into_iter().rev().collect(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (first.outlier_removed_row_count, first.outlier_column_count),
        (2, 2)
    );
    assert!(first.frame.equals_missing(&second.frame));

    let mixed = apply_recipe_to_frame(
        &frame,
        &TransformRecipe {
            outlier_treatments: vec![
                OutlierTreatment {
                    column: "a".into(),
                    action: OutlierAction::Cap,
                },
                OutlierTreatment {
                    column: "b".into(),
                    action: OutlierAction::Drop,
                },
            ],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            mixed.adjusted_outlier_cell_count,
            mixed.outlier_removed_row_count
        ),
        (1, 1)
    );
}

#[test]
fn iqr_validates_minimum_duplicates_limits_nonfinite_and_precision() {
    let small = DataFrame::new(
        3,
        vec![Series::new("x".into(), [1_i64, 2, 100]).into_column()],
    )
    .unwrap();
    let treatment = OutlierTreatment {
        column: "x".into(),
        action: OutlierAction::Cap,
    };
    assert!(apply_recipe_to_frame(
        &small,
        &TransformRecipe {
            outlier_treatments: vec![treatment.clone()],
            ..Default::default()
        }
    )
    .is_err());
    assert!(apply_recipe_to_frame(
        &small,
        &TransformRecipe {
            outlier_treatments: vec![treatment.clone(), treatment.clone()],
            ..Default::default()
        }
    )
    .is_err());
    assert!(apply_recipe_to_frame(
        &small,
        &TransformRecipe {
            outlier_treatments: vec![treatment.clone(); 17],
            ..Default::default()
        }
    )
    .is_err());

    let nonfinite = DataFrame::new(
        4,
        vec![Series::new("x".into(), [1.0, 2.0, 3.0, f64::INFINITY]).into_column()],
    )
    .unwrap();
    assert!(apply_recipe_to_frame(
        &nonfinite,
        &TransformRecipe {
            outlier_treatments: vec![treatment.clone()],
            ..Default::default()
        }
    )
    .err()
    .unwrap()
    .contains("infinito"));
    let precision = DataFrame::new(
        4,
        vec![Series::new("x".into(), [1_i64, 2, 3, 9_007_199_254_740_993]).into_column()],
    )
    .unwrap();
    assert!(apply_recipe_to_frame(
        &precision,
        &TransformRecipe {
            outlier_treatments: vec![treatment],
            ..Default::default()
        }
    )
    .err()
    .unwrap()
    .contains("precisión"));
    let overflow = DataFrame::new(
        4,
        vec![Series::new("x".into(), [-1e308, -5e307, 5e307, 1e308]).into_column()],
    )
    .unwrap();
    assert!(apply_recipe_to_frame(
        &overflow,
        &TransformRecipe {
            outlier_treatments: vec![OutlierTreatment {
                column: "x".into(),
                action: OutlierAction::Drop
            }],
            ..Default::default()
        }
    )
    .err()
    .unwrap()
    .contains("rango numérico"));
}

#[test]
fn iqr_remaps_rename_observes_cast_and_keep_and_commits_one_undo() {
    let path = temporary_csv("value,other\n1,a\n2,b\n3,c\n4,d\n100,e\n");
    let (frame, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            renames: vec![RecipeRename {
                from: "value".into(),
                to: "amount".into(),
            }],
            casts: vec![RecipeCast {
                column: "value".into(),
                target: RecipeCastTarget::Integer,
                decimal_separator: None,
            }],
            keep_columns: Some(vec!["value".into()]),
            outlier_treatments: vec![OutlierTreatment {
                column: "value".into(),
                action: OutlierAction::Cap,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            result.adjusted_outlier_cell_count,
            result.outlier_column_count
        ),
        (1, 1)
    );
    assert!(dataset.history.state().can_undo);
    undo_dataset(&mut dataset).unwrap();
    assert_eq!(dataset.frame.width(), 2);
}

#[test]
fn group_summary_is_stable_supports_null_keys_and_count_semantics() {
    let frame = DataFrame::new(
        5,
        vec![
            Series::new(
                "group".into(),
                [Some("B"), None, Some("B"), None, Some("A")],
            )
            .into_column(),
            Series::new("value".into(), [Some(2_i64), None, Some(4), Some(8), None]).into_column(),
            Series::new(
                "label".into(),
                [Some("z"), Some("x"), Some("a"), Some("x"), None],
            )
            .into_column(),
        ],
    )
    .unwrap();
    let summary = GroupSummaryRecipe {
        group_by: vec!["group".into()],
        aggregations: vec![
            SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Sum,
            },
            SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Mean,
            },
            SummaryAggregation {
                column: "value".into(),
                operation: SummaryOperation::Count,
            },
            SummaryAggregation {
                column: "label".into(),
                operation: SummaryOperation::CountUnique,
            },
            SummaryAggregation {
                column: "label".into(),
                operation: SummaryOperation::Min,
            },
        ],
    };
    let (result, groups, aggregations, collapsed) =
        apply_group_summary(frame, &summary, &HashMap::new()).unwrap();
    assert_eq!((groups, aggregations, collapsed), (3, 5, 2));
    assert_eq!(
        result
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        vec![
            "group",
            "value_sum",
            "value_mean",
            "value_count",
            "label_count_unique",
            "label_min"
        ]
    );
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("B"));
    assert_eq!(rows[1][0], None);
    assert_eq!(rows[0][1].as_deref(), Some("6"));
    assert_eq!(rows[1][1].as_deref(), Some("8"));
    assert_eq!(rows[2][1].as_deref(), Some("0"));
    assert_eq!(rows[1][3].as_deref(), Some("2"));
    assert_eq!(rows[1][4].as_deref(), Some("1"));
    assert_eq!(rows[2][5], None);
}

#[test]
fn group_summary_min_max_preserve_types_and_handle_negative_and_all_null_groups() {
    let dates = Series::new("date".into(), [Some(0_i32), Some(1), None, None])
        .cast(&polars::prelude::DataType::Date)
        .unwrap()
        .into_column();
    let datetimes = Series::new("time".into(), [Some(-1_i64), Some(1), None, None])
        .cast(&polars::prelude::DataType::Datetime(
            TimeUnit::Milliseconds,
            None,
        ))
        .unwrap()
        .into_column();
    let frame = DataFrame::new(
        4,
        vec![
            Series::new("g".into(), ["x", "x", "n", "n"]).into_column(),
            Series::new("number".into(), [Some(-2_i64), Some(-10), None, None]).into_column(),
            dates,
            datetimes,
        ],
    )
    .unwrap();
    let summary = GroupSummaryRecipe {
        group_by: vec!["g".into()],
        aggregations: vec![
            SummaryAggregation {
                column: "number".into(),
                operation: SummaryOperation::Min,
            },
            SummaryAggregation {
                column: "number".into(),
                operation: SummaryOperation::Max,
            },
            SummaryAggregation {
                column: "date".into(),
                operation: SummaryOperation::Min,
            },
            SummaryAggregation {
                column: "time".into(),
                operation: SummaryOperation::Max,
            },
        ],
    };
    let result = apply_group_summary(frame, &summary, &HashMap::new())
        .unwrap()
        .0;
    assert_eq!(
        result.column("number_min").unwrap().dtype(),
        &polars::prelude::DataType::Int64
    );
    assert_eq!(
        result.column("date_min").unwrap().dtype(),
        &polars::prelude::DataType::Date
    );
    assert!(matches!(
        result.column("time_max").unwrap().dtype(),
        polars::prelude::DataType::Datetime(_, _)
    ));
    let rows = dataset_page(&result, 0, 10).unwrap().rows;
    assert_eq!(rows[0][1].as_deref(), Some("-10"));
    assert_eq!(rows[0][2].as_deref(), Some("-2"));
    assert_eq!(rows[1][1], None);
    assert_eq!(rows[1][3], None);
}

#[test]
fn group_summary_rejects_overflow_precision_nonfinite_duplicates_and_missing_dependencies() {
    let overflow = DataFrame::new(
        2,
        vec![
            Series::new("g".into(), ["x", "x"]).into_column(),
            Series::new("v".into(), [i64::MAX, 1]).into_column(),
        ],
    )
    .unwrap();
    let sum = GroupSummaryRecipe {
        group_by: vec!["g".into()],
        aggregations: vec![SummaryAggregation {
            column: "v".into(),
            operation: SummaryOperation::Sum,
        }],
    };
    assert!(apply_group_summary(overflow, &sum, &HashMap::new())
        .err()
        .unwrap()
        .contains("desbordó"));
    let zeros = DataFrame::new(
        3,
        vec![
            Series::new("g".into(), ["x", "x", "x"]).into_column(),
            Series::new("v".into(), [-0.0, 0.0, f64::NAN]).into_column(),
        ],
    )
    .unwrap();
    let unique = GroupSummaryRecipe {
        group_by: vec!["g".into()],
        aggregations: vec![SummaryAggregation {
            column: "v".into(),
            operation: SummaryOperation::CountUnique,
        }],
    };
    assert!(apply_group_summary(zeros, &unique, &HashMap::new()).is_err());
    let signed_zero = DataFrame::new(
        3,
        vec![
            Series::new("g".into(), ["x", "x", "x"]).into_column(),
            Series::new("v".into(), [Some(-0.0), Some(0.0), None]).into_column(),
        ],
    )
    .unwrap();
    let result = apply_group_summary(signed_zero, &unique, &HashMap::new())
        .unwrap()
        .0;
    assert_eq!(
        dataset_page(&result, 0, 1).unwrap().rows[0][1].as_deref(),
        Some("1")
    );
    let precision = DataFrame::new(
        2,
        vec![
            Series::new("g".into(), ["x", "x"]).into_column(),
            Series::new("v".into(), [9_007_199_254_740_993_i64, 1]).into_column(),
        ],
    )
    .unwrap();
    let mean = GroupSummaryRecipe {
        group_by: vec!["g".into()],
        aggregations: vec![SummaryAggregation {
            column: "v".into(),
            operation: SummaryOperation::Mean,
        }],
    };
    assert!(apply_group_summary(precision, &mean, &HashMap::new())
        .err()
        .unwrap()
        .contains("precisión"));
}

#[test]
fn group_summary_runs_after_outliers_and_commits_one_undo_revision() {
    let path = temporary_csv("g,v\na,1\na,2\na,3\na,4\na,100\n");
    let (frame, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let result = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            casts: vec![RecipeCast {
                column: "v".into(),
                target: RecipeCastTarget::Integer,
                decimal_separator: None,
            }],
            outlier_treatments: vec![OutlierTreatment {
                column: "v".into(),
                action: OutlierAction::Drop,
            }],
            group_summary: Some(GroupSummaryRecipe {
                group_by: vec!["g".into()],
                aggregations: vec![SummaryAggregation {
                    column: "v".into(),
                    operation: SummaryOperation::Sum,
                }],
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            result.group_count,
            result.aggregated_column_count,
            result.collapsed_row_count
        ),
        (1, 1, 3)
    );
    assert_eq!(
        dataset_page(&dataset.frame, 0, 1).unwrap().rows[0][1].as_deref(),
        Some("10")
    );
    assert!(dataset.history.state().can_undo);
    undo_dataset(&mut dataset).unwrap();
    assert_eq!(dataset.frame.height(), 5);
}

#[test]
fn contacts_normalize_unicode_phone_and_address_and_count_changed_cells() {
    let frame = DataFrame::new(
        2,
        vec![
            Series::new("email".into(), [Some(" İ@EXAMPLE.COM "), None]).into_column(),
            Series::new("phone".into(), [" +1 (809) 555-01 ", "1+2"]).into_column(),
            Series::new("address".into(), ["  Calle\u{a0}Uno\u{2003}Norte ", "ok"]).into_column(),
        ],
    )
    .unwrap();
    let mut candidate = frame;
    let (cells, columns) = apply_contact_normalizations(
        &mut candidate,
        &[
            ContactNormalization {
                column: "email".into(),
                kind: ContactKind::Email,
            },
            ContactNormalization {
                column: "phone".into(),
                kind: ContactKind::Phone,
            },
            ContactNormalization {
                column: "address".into(),
                kind: ContactKind::Address,
            },
        ],
        &HashMap::new(),
    )
    .unwrap();
    assert_eq!((cells, columns), (4, 3));
    let rows = dataset_page(&candidate, 0, 10).unwrap().rows;
    assert_eq!(rows[0][0].as_deref(), Some("i\u{307}@example.com"));
    assert_eq!(rows[0][1].as_deref(), Some("+180955501"));
    assert_eq!(rows[1][1].as_deref(), Some("12"));
    assert_eq!(rows[0][2].as_deref(), Some("Calle Uno Norte"));
    assert_eq!(rows[1][2].as_deref(), Some("ok"));
}

#[test]
fn text_extractions_cover_unicode_tokens_runs_delimiters_and_all_null() {
    let mut frame = DataFrame::new(
        2,
        vec![
            Series::new("text".into(), [Some("  José Pérez 123🙂resto"), None]).into_column(),
            Series::new("arabic".into(), [Some("١٢ abc 45"), None]).into_column(),
        ],
    )
    .unwrap();
    let extractions = vec![
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::FirstToken,
            name: "first".into(),
            delimiter: None,
        },
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::LastToken,
            name: "last".into(),
            delimiter: None,
        },
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::Letters,
            name: "letters".into(),
            delimiter: None,
        },
        TextExtraction {
            source: "arabic".into(),
            kind: ExtractionKind::Digits,
            name: "digits".into(),
            delimiter: None,
        },
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::Before,
            name: "before".into(),
            delimiter: Some("🙂".into()),
        },
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::After,
            name: "after".into(),
            delimiter: Some("🙂".into()),
        },
        TextExtraction {
            source: "text".into(),
            kind: ExtractionKind::Before,
            name: "missing".into(),
            delimiter: Some("NO".into()),
        },
    ];
    assert_eq!(
        apply_text_extractions(&mut frame, &extractions, &HashMap::new()).unwrap(),
        7
    );
    let rows = dataset_page(&frame, 0, 10).unwrap().rows;
    assert_eq!(rows[0][2].as_deref(), Some("José"));
    assert_eq!(rows[0][4].as_deref(), Some("José"));
    assert_eq!(rows[0][5].as_deref(), Some("45"));
    assert_eq!(rows[0][7].as_deref(), Some("resto"));
    assert_eq!(rows[0][8], None);
    assert_eq!(rows[1][8], None);
    assert_eq!(
        frame.column("missing").unwrap().dtype(),
        &polars::prelude::DataType::String
    );
}

#[test]
fn contacts_and_extractions_validate_remap_keep_group_and_rollback() {
    let path = temporary_csv("contact,other\n A@B.COM ,x\n");
    let (frame, _) = load_csv(&path).unwrap();
    let original = frame.clone();
    let mut dataset = loaded_dataset(path.path_buf(), frame);
    let success = apply_recipe_to_dataset(
        &mut dataset,
        &TransformRecipe {
            renames: vec![RecipeRename {
                from: "contact".into(),
                to: "email".into(),
            }],
            keep_columns: Some(vec!["contact".into()]),
            contact_normalizations: vec![ContactNormalization {
                column: "contact".into(),
                kind: ContactKind::Email,
            }],
            text_extractions: vec![TextExtraction {
                source: "contact".into(),
                kind: ExtractionKind::Before,
                name: "user".into(),
                delimiter: Some("@".into()),
            }],
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            success.normalized_contact_cell_count,
            success.normalized_contact_column_count,
            success.extracted_column_count
        ),
        (1, 1, 1)
    );
    assert!(dataset.history.state().can_undo);
    undo_dataset(&mut dataset).unwrap();
    assert!(dataset.frame.equals_missing(&original));

    let grouped = TransformRecipe {
        text_extractions: vec![TextExtraction {
            source: "contact".into(),
            kind: ExtractionKind::FirstToken,
            name: "new".into(),
            delimiter: None,
        }],
        group_summary: Some(GroupSummaryRecipe {
            group_by: vec!["contact".into()],
            aggregations: vec![SummaryAggregation {
                column: "other".into(),
                operation: SummaryOperation::Count,
            }],
        }),
        ..Default::default()
    };
    let grouped = apply_recipe_to_dataset(&mut dataset, &grouped).unwrap();
    assert_eq!(
        (
            grouped.group_count,
            grouped.aggregated_column_count,
            grouped.extracted_column_count
        ),
        (1, 1, 1)
    );
    assert!(dataset.history.state().can_undo);
}

fn quality_rule(column: &str, kind: QualityRuleKind) -> QualityRule {
    QualityRule {
        column: column.to_owned(),
        kind,
        max_invalid: Some(0),
        max_invalid_pct: None,
        min: None,
        max: None,
        values: None,
        reference_values: None,
        baseline: None,
        direction: None,
        expected: None,
        aggregate: None,
        tolerance_abs: None,
        tolerance_rel: None,
        threshold: None,
        pattern: None,
        dtype: None,
        columns: None,
        operator: None,
        min_date: None,
        max_date: None,
        when: None,
        then: None,
        allow_additional: None,
        required_order: None,
    }
}

#[test]
fn quality_rules_apply_explicit_null_duplicate_empty_and_range_semantics() {
    let frame = df![
        "text" => &[Some("a"), Some("  "), None, Some("a"), Some("b")],
        "integer" => &[Some(1_i64), Some(2), None, Some(4), Some(5)],
        "decimal" => &[Some(1.0_f64), Some(f64::NAN), Some(f64::INFINITY), None, Some(5.0)]
    ]
    .unwrap();
    let mut non_empty = quality_rule("text", QualityRuleKind::NonEmpty);
    non_empty.max_invalid = Some(2);
    let mut unique = quality_rule("text", QualityRuleKind::Unique);
    unique.max_invalid = Some(2);
    let mut integer_range = quality_rule("integer", QualityRuleKind::NumericRange);
    integer_range.min = Some(1.0);
    integer_range.max = Some(4.0);
    integer_range.max_invalid = Some(2);
    let mut float_range = quality_rule("decimal", QualityRuleKind::NumericRange);
    float_range.min = Some(0.0);
    float_range.max_invalid = Some(3);

    let result = evaluate_quality_rules(
        &frame,
        &[
            quality_rule("text", QualityRuleKind::NotNull),
            non_empty,
            unique,
            integer_range,
            float_range,
        ],
    )
    .unwrap();

    assert_eq!(result.row_count, 5);
    assert_eq!(result.total_rules, 5);
    assert_eq!(result.rules[0].invalid_count, 1);
    assert!(!result.rules[0].passed);
    assert_eq!(result.rules[1].invalid_count, 2);
    assert_eq!(result.rules[2].invalid_count, 2);
    assert_eq!(result.rules[3].invalid_count, 2);
    assert_eq!(result.rules[4].invalid_count, 3);
    assert!(result.rules[1..].iter().all(|rule| rule.passed));
    assert_eq!(result.failed_rules, 1);
    assert!(!result.passed);
}

#[test]
fn quality_rules_apply_the_first_advanced_v3_slice() {
    let frame = df![
        "status" => &[Some("ok"), Some("bad"), None, Some("ok")],
        "email" => &[Some("a@example.com"), Some("invalid"), Some("b@example.com"), Some("c@example.com")],
        "number" => &[1_i64, 2, 3, 4],
        "key_a" => &["a", "a", "a", "b"],
        "key_b" => &[1_i64, 1, 2, 1]
    ]
    .unwrap();

    let mut allowed_values = quality_rule("status", QualityRuleKind::AllowedValues);
    allowed_values.values = Some(vec!["ok".to_owned(), "pending".to_owned()]);
    allowed_values.max_invalid = Some(2);

    let mut regex = quality_rule("email", QualityRuleKind::Regex);
    regex.pattern = Some(r"^[^@]+@[^@]+$".to_owned());
    regex.max_invalid = Some(1);

    let mut dtype = quality_rule("number", QualityRuleKind::Dtype);
    dtype.dtype = Some("integer".to_owned());

    let mut unique_together = quality_rule("key_a", QualityRuleKind::UniqueTogether);
    unique_together.columns = Some(vec!["key_a".to_owned(), "key_b".to_owned()]);
    unique_together.max_invalid = Some(1);

    let mut row_count = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::RowCount);
    row_count.min = Some(4.0);
    row_count.max = Some(4.0);

    let result = evaluate_quality_rules(
        &frame,
        &[allowed_values, regex, dtype, unique_together, row_count],
    )
    .unwrap();

    assert!(result.passed);
    assert_eq!(
        result
            .rules
            .iter()
            .map(|rule| rule.invalid_count)
            .collect::<Vec<_>>(),
        vec![2, 1, 0, 1, 0]
    );
    assert_eq!(result.rules[4].checked_count, 1);
    assert_eq!(result.rules[4].invalid_pct, 0.0);
}

#[test]
fn advanced_quality_rules_reject_invalid_parameters() {
    let frame = df!["text" => &["ok"], "number" => &[1_i64]].unwrap();

    let mut bad_regex = quality_rule("text", QualityRuleKind::Regex);
    bad_regex.pattern = Some("[".to_owned());
    assert!(evaluate_quality_rules(&frame, &[bad_regex]).is_err());

    let mut bad_values = quality_rule("number", QualityRuleKind::AllowedValues);
    bad_values.values = Some(vec!["1".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[bad_values]).is_err());

    let mut missing_key = quality_rule("text", QualityRuleKind::UniqueTogether);
    missing_key.columns = Some(vec!["text".to_owned(), "missing".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[missing_key]).is_err());

    let missing_row_bounds = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::RowCount);
    assert!(evaluate_quality_rules(&frame, &[missing_row_bounds]).is_err());

    let mut bad_dtype = quality_rule("text", QualityRuleKind::Dtype);
    bad_dtype.dtype = Some("money".to_owned());
    assert!(evaluate_quality_rules(&frame, &[bad_dtype]).is_err());

    let mut misplaced_operator = quality_rule("text", QualityRuleKind::NotNull);
    misplaced_operator.operator = Some(QualityComparison::Eq);
    assert!(evaluate_quality_rules(&frame, &[misplaced_operator]).is_err());
}

#[test]
fn quality_rules_apply_simple_and_composite_referential_integrity() {
    let frame = df![
        "country" => &[Some("DO"), Some("US"), Some("MX"), None],
        "code" => &[Some(1_i64), Some(2), Some(3), Some(4)]
    ]
    .unwrap();
    let mut simple = quality_rule("country", QualityRuleKind::ReferentialIntegrity);
    simple.columns = Some(vec!["country".to_owned()]);
    simple.reference_values = Some(vec!["DO".to_owned(), "US".to_owned()]);
    simple.max_invalid = Some(2);

    let mut composite = quality_rule("country", QualityRuleKind::ReferentialIntegrity);
    composite.columns = Some(vec!["country".to_owned(), "code".to_owned()]);
    composite.reference_values = Some(vec![r#"["DO",1]"#.to_owned(), r#"["US",2]"#.to_owned()]);
    composite.max_invalid = Some(2);

    let result = evaluate_quality_rules(&frame, &[simple, composite]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].invalid_count, 2);
    assert_eq!(result.rules[1].invalid_count, 2);
    assert_eq!(
        result.rules[1].reference_values,
        Some(vec![r#"["DO",1]"#.to_owned(), r#"["US",2]"#.to_owned()])
    );
}

#[test]
fn referential_integrity_rejects_missing_duplicate_or_unsupported_keys() {
    let date = Series::new("date".into(), [Some(0_i32)])
        .cast(&DataType::Date)
        .unwrap()
        .into_column();
    let frame = DataFrame::new(
        1,
        vec![Series::new("country".into(), ["DO"]).into_column(), date],
    )
    .unwrap();
    let mut missing_values = quality_rule("country", QualityRuleKind::ReferentialIntegrity);
    missing_values.columns = Some(vec!["country".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[missing_values]).is_err());

    let mut duplicate_columns = quality_rule("country", QualityRuleKind::ReferentialIntegrity);
    duplicate_columns.columns = Some(vec!["country".to_owned(), "country".to_owned()]);
    duplicate_columns.reference_values = Some(vec![r#"["DO","DO"]"#.to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[duplicate_columns]).is_err());

    let mut unsupported = quality_rule("date", QualityRuleKind::ReferentialIntegrity);
    unsupported.columns = Some(vec!["date".to_owned()]);
    unsupported.reference_values = Some(vec!["2024-01-01".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[unsupported]).is_err());
}

#[test]
fn quality_rules_apply_non_strict_increasing_and_decreasing_sequences() {
    let frame = df![
        "value" => &[Some(1_i64), Some(2), Some(2), Some(1), Some(3), None, Some(2)]
    ]
    .unwrap();
    let mut increasing = quality_rule("value", QualityRuleKind::Monotonic);
    increasing.direction = Some(QualityMonotonicDirection::Increasing);
    increasing.max_invalid = Some(2);

    let mut decreasing = quality_rule("value", QualityRuleKind::Monotonic);
    decreasing.direction = Some(QualityMonotonicDirection::Decreasing);
    decreasing.max_invalid = Some(2);

    let result = evaluate_quality_rules(&frame, &[increasing, decreasing]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].checked_count, 7);
    // FUN-76: the gap does not restart the order: 3, null, 2 is a decrease.
    assert_eq!(result.rules[0].invalid_count, 2);
    assert_eq!(result.rules[1].invalid_count, 2);
    assert_eq!(
        result.rules[0].direction,
        Some(QualityMonotonicDirection::Increasing)
    );
}

#[test]
fn monotonic_rejects_extra_parameters_and_migrates_direction_aliases() {
    let frame = df!["value" => &[1_i64, 2]].unwrap();
    let mut extra = quality_rule("value", QualityRuleKind::Monotonic);
    extra.direction = Some(QualityMonotonicDirection::Increasing);
    extra.values = Some(vec!["1".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[extra]).is_err());

    let result = migrate_quality_rules_document(serde_json::json!([
        {"kind": "monotonic", "column": "value", "direction": "desc"},
        {"kind": "monotonic", "column": "value", "order": "sideways"}
    ]))
    .unwrap();
    assert_eq!(result.converted_rules.len(), 1);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(
        result.converted_rules[0].direction,
        Some(QualityMonotonicDirection::Decreasing)
    );
}

#[test]
fn quality_rules_apply_aggregate_checks_and_reconciliation() {
    let frame = df![
        "amount" => &[Some(1_i64), Some(2), Some(3), None],
        "ledger" => &[Some(0_i64), Some(3), Some(3), None]
    ]
    .unwrap();
    let mut sum = quality_rule("amount", QualityRuleKind::AggregateCheck);
    sum.expected = Some(6.0);
    sum.aggregate = Some(QualityAggregate::Sum);

    let mut count = quality_rule("amount", QualityRuleKind::AggregateCheck);
    count.expected = Some(3.0);
    count.aggregate = Some(QualityAggregate::Count);

    let mut minimum = quality_rule("amount", QualityRuleKind::AggregateCheck);
    minimum.expected = Some(1.0);
    minimum.aggregate = Some(QualityAggregate::Min);

    let mut maximum = quality_rule("amount", QualityRuleKind::AggregateCheck);
    maximum.expected = Some(3.0);
    maximum.aggregate = Some(QualityAggregate::Max);

    let mut reconciliation = quality_rule("amount", QualityRuleKind::AggregateReconciliation);
    reconciliation.columns = Some(vec!["amount".to_owned(), "ledger".to_owned()]);
    reconciliation.tolerance_abs = Some(0.01);

    let result =
        evaluate_quality_rules(&frame, &[sum, count, minimum, maximum, reconciliation]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].checked_count, 4);
    assert_eq!(result.rules[1].checked_count, 4);
    assert_eq!(result.rules[4].invalid_count, 0);
    assert_eq!(result.rules[4].aggregate, None);
}

#[test]
fn aggregate_rules_reject_invalid_payloads_and_migrate_legacy_fields() {
    let frame = df!["amount" => &[1_i64, 2], "ledger" => &[1_i64, 2]].unwrap();
    let mut extra = quality_rule("amount", QualityRuleKind::AggregateCheck);
    extra.expected = Some(3.0);
    extra.values = Some(vec!["3".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[extra]).is_err());

    let result = migrate_quality_rules_document(serde_json::json!([
        {
            "kind": "aggregate_check",
            "column": "amount",
            "aggregate": "total",
            "expected": 3,
            "toleranceAbs": 0.5
        },
        {
            "kind": "aggregate_reconciliation",
            "column": "amount",
            "columns": ["amount", "ledger"],
            "toleranceRel": 0.01
        },
        {
            "kind": "aggregate_check",
            "column": "amount",
            "aggregate": "sideways",
            "expected": 3
        }
    ]))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 2);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(
        result.converted_rules[0].aggregate,
        Some(QualityAggregate::Sum)
    );
    assert_eq!(result.converted_rules[0].tolerance_abs, Some(0.5));
    assert_eq!(
        result.converted_rules[1].columns,
        Some(vec!["amount".to_owned(), "ledger".to_owned()])
    );
    assert_eq!(result.converted_rules[1].tolerance_rel, Some(0.01));
}

#[test]
fn quality_rules_apply_distribution_drift_to_numeric_means() {
    let frame = df!["amount" => &[Some(1_i64), Some(2), Some(3), None]].unwrap();
    let mut passing = quality_rule("amount", QualityRuleKind::DistributionDrift);
    passing.baseline = Some(vec!["1".to_owned(), "3".to_owned()]);
    passing.threshold = Some(0.0);

    let mut failing = quality_rule("amount", QualityRuleKind::DistributionDrift);
    failing.baseline = Some(vec!["4".to_owned(), "6".to_owned()]);
    failing.threshold = Some(2.0);

    let result = evaluate_quality_rules(&frame, &[passing, failing]).unwrap();

    assert_eq!(result.rules[0].checked_count, 4);
    assert_eq!(result.rules[0].invalid_count, 0);
    assert_eq!(result.rules[1].checked_count, 4);
    assert_eq!(result.rules[1].invalid_count, 1);
    assert!(!result.rules[1].passed);
    assert_eq!(result.failed_rules, 1);
}

#[test]
fn distribution_drift_rejects_invalid_baselines_and_migrates_aliases() {
    let frame = df!["amount" => &[1_i64, 2]].unwrap();
    let mut invalid_baseline = quality_rule("amount", QualityRuleKind::DistributionDrift);
    invalid_baseline.baseline = Some(vec!["not-a-number".to_owned()]);
    assert!(evaluate_quality_rules(&frame, &[invalid_baseline]).is_err());

    let mut invalid_threshold = quality_rule("amount", QualityRuleKind::DistributionDrift);
    invalid_threshold.baseline = Some(vec!["1".to_owned()]);
    invalid_threshold.threshold = Some(-1.0);
    assert!(evaluate_quality_rules(&frame, &[invalid_threshold]).is_err());

    let result = migrate_quality_rules_document(serde_json::json!([
        {
            "kind": "drift",
            "column": "amount",
            "baseline": [1, 3],
            "threshold": 0.5
        },
        {
            "kind": "distribution_drift",
            "column": "amount",
            "referenceValues": [2, 2],
            "toleranceAbs": 0.1
        },
        {
            "kind": "distribution_drift",
            "column": "amount",
            "baseline": []
        }
    ]))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 2);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(
        result.converted_rules[0].kind,
        QualityRuleKind::DistributionDrift
    );
    assert_eq!(
        result.converted_rules[0].baseline,
        Some(vec!["1".to_owned(), "3".to_owned()])
    );
    assert_eq!(result.converted_rules[1].tolerance_abs, Some(0.1));
}

#[test]
fn quality_rules_document_roundtrips_canonical_and_legacy_v1() {
    let directory = tempfile::tempdir().unwrap();
    let canonical_path = directory.path().join("quality.json");
    let legacy_path = directory.path().join("legacy.json");
    let first_rule = quality_rule("amount", QualityRuleKind::NotNull);
    let first_document = build_quality_rules_document(vec![first_rule.clone()]).unwrap();

    save_quality_rules_atomic(&first_document, &canonical_path).unwrap();
    let loaded = load_quality_rules_for_automation(&canonical_path).unwrap();
    assert_eq!(loaded, vec![first_rule]);
    let imported = load_quality_migration_file(&canonical_path).unwrap();
    assert_eq!(imported.source_format, "columnia");
    assert_eq!(imported.source_version.as_deref(), Some("1"));
    assert_eq!(imported.omitted_rules, 0);
    assert_eq!(imported.report.total_items, 1);
    assert_eq!(imported.report.converted_items, 1);
    assert_eq!(imported.report.omitted_items, 0);
    assert_eq!(imported.report.warning_count, 0);
    assert_eq!(imported.report.manual_actions.len(), 1);
    assert!(imported.report.artifact_sha256.as_deref().is_some_and(
        |hash| hash.len() == 64 && hash.chars().all(|character| character.is_ascii_hexdigit())
    ));

    let mut replacement = quality_rule("amount", QualityRuleKind::NumericRange);
    replacement.min = Some(0.0);
    let replacement_document = build_quality_rules_document(vec![replacement.clone()]).unwrap();
    save_quality_rules_atomic(&replacement_document, &canonical_path).unwrap();
    assert_eq!(
        load_quality_rules_for_automation(&canonical_path).unwrap(),
        vec![replacement]
    );

    fs::write(
        &legacy_path,
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "rules": [quality_rule("amount", QualityRuleKind::NotNull)]
        }))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        load_quality_rules_for_automation(&legacy_path)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn quality_rules_document_rejects_future_or_ambiguous_contracts() {
    let canonical_future = serde_json::json!({
        "format": QUALITY_RULES_DOCUMENT_FORMAT,
        "version": 2,
        "rules": []
    });
    assert!(migrate_quality_rules_document(canonical_future)
        .unwrap_err()
        .contains("no es compatible"));

    let wrong_format = serde_json::json!({
        "format": "another-quality-format",
        "version": 1,
        "rules": []
    });
    assert!(migrate_quality_rules_document(wrong_format)
        .unwrap_err()
        .contains("formato"));

    let unknown_field = serde_json::json!({
        "format": QUALITY_RULES_DOCUMENT_FORMAT,
        "version": 1,
        "rules": [],
        "extra": true
    });
    assert!(migrate_quality_rules_document(unknown_field).is_err());

    let legacy_future = serde_json::json!({
        "version": 4,
        "rules": []
    });
    assert!(migrate_quality_rules_document(legacy_future)
        .unwrap_err()
        .contains("legacy 4"));

    let directory = tempfile::tempdir().unwrap();
    let legacy_future = directory.path().join("legacy-future.json");
    fs::write(&legacy_future, br#"{"version":2,"rules":[]}"#).unwrap();
    assert!(load_quality_rules_for_automation(&legacy_future).is_err());
}

#[test]
fn migrates_supported_quality_rules_and_omits_unsupported_semantics() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "rules": [
            {"kind": "allowed_values", "column": "status", "values": ["ok"], "max_invalid": 1},
            {"type": "regex", "column": "email", "pattern": "^.+@.+$", "maxInvalidPct": 5},
            {"kind": "column_compare", "column": "left", "other_column": "right", "operator": "lte"},
            {"kind": "not_null", "column": "id", "severity": "warning", "max_invalid": 0},
            {"kind": "unique_together", "column": "a", "columns": ["a", "b"]}
        ]
    }))
    .expect("el documento de migración debe ser válido");

    assert_eq!(result.source_version.as_deref(), Some("3"));
    assert_eq!(result.converted_rules.len(), 4);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(result.converted_rules[0].max_invalid, Some(1));
    assert_eq!(result.converted_rules[1].max_invalid_pct, Some(5.0));
    assert_eq!(
        result.converted_rules[2].kind,
        QualityRuleKind::ColumnCompare
    );
    assert_eq!(
        result.converted_rules[2].columns,
        Some(vec!["left".to_owned(), "right".to_owned()])
    );
    assert_eq!(
        result.converted_rules[2].operator,
        Some(QualityComparison::Lte)
    );
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.severity == "omitted" && warning.source_kind == "not_null"));
}

#[test]
fn migration_preserves_range_alias_and_numeric_tolerance_strings() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "rules": [
            {
                "kind": "range",
                "column": "age",
                "min": "0",
                "max": "120",
                "maxInvalid": "2"
            },
            {
                "kind": "aggregate_check",
                "column": "amount",
                "aggregate": "sum",
                "expected": "100.5",
                "toleranceAbs": "0.5",
                "toleranceRel": "0.01",
                "max_invalid": 0
            }
        ]
    }))
    .expect("los aliases numéricos de legacy deben conservarse");

    assert_eq!(result.converted_rules.len(), 2);
    assert_eq!(
        result.converted_rules[0].kind,
        QualityRuleKind::NumericRange
    );
    assert_eq!(result.converted_rules[0].min, Some(0.0));
    assert_eq!(result.converted_rules[0].max, Some(120.0));
    assert_eq!(result.converted_rules[0].max_invalid, Some(2));
    assert_eq!(result.converted_rules[1].expected, Some(100.5));
    assert_eq!(result.converted_rules[1].tolerance_abs, Some(0.5));
    assert_eq!(result.converted_rules[1].tolerance_rel, Some(0.01));
    assert_eq!(result.omitted_rules, 0);
}

#[test]
fn migration_preserves_v3_aliases_and_scalar_allowed_values() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "quality_rules": [
            {
                "type": "allowed_values",
                "column": "status",
                "values": ["ok", 1, true],
                "max_invalid": 0
            },
            {
                "kind": "numeric_range",
                "column": "amount",
                "min_value": "1",
                "maxValue": "3",
                "maxInvalidPct": "5"
            },
            {
                "kind": "dtype",
                "column": "amount",
                "expectedType": "integer",
                "max_invalid": 0
            },
            {
                "kind": "column_compare",
                "column": "left",
                "otherColumn": "right",
                "operator": "lte",
                "max_invalid": 0
            }
        ]
    }))
    .expect("los aliases v3 representables deben migrarse");

    assert_eq!(result.converted_rules.len(), 4);
    assert_eq!(
        result.converted_rules[0].values,
        Some(vec!["ok".to_owned(), "1".to_owned(), "true".to_owned()])
    );
    assert_eq!(result.converted_rules[1].min, Some(1.0));
    assert_eq!(result.converted_rules[1].max, Some(3.0));
    assert_eq!(result.converted_rules[1].max_invalid_pct, Some(5.0));
    assert_eq!(result.converted_rules[2].dtype.as_deref(), Some("integer"));
    assert_eq!(
        result.converted_rules[3].columns,
        Some(vec!["left".to_owned(), "right".to_owned()])
    );
}

#[test]
fn migration_maps_blocking_alias_and_omits_unsafe_policy_metadata() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "rules": [
            {
                "kind": "not_null",
                "column": "id",
                "severity": "error",
                "onMissing": "fail",
                "nullPolicy": "invalid",
                "max_invalid": 0
            },
            {
                "kind": "unique",
                "column": "id",
                "blocking": false,
                "max_invalid": 0
            },
            {
                "kind": "not_null",
                "column": "id",
                "nullable": true,
                "max_invalid": 0
            },
            {
                "kind": "not_null",
                "column": "id",
                "referenceRevision": "rev-12",
                "max_invalid": 0
            },
            {
                "kind": "not_null",
                "column": "id",
                "severity": "warning",
                "blocking": true,
                "max_invalid": 0
            }
        ]
    }))
    .expect("las políticas deben aislarse por regla");

    assert_eq!(result.converted_rules.len(), 1);
    assert_eq!(result.converted_rules[0].kind, QualityRuleKind::NotNull);
    assert_eq!(result.omitted_rules, 4);
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("no bloqueante")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("nullable/allowNulls=true")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("referencia externa")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("contradictorias")));
}

#[test]
fn migration_accepts_condition_alias_but_keeps_nested_policies_blocking() {
    let result = migrate_quality_rules_document(serde_json::json!([{
        "kind": "conditional",
        "column": "amount",
        "condition": {"column": "status", "op": "eq", "val": "active"},
        "then": {"kind": "numeric_range", "minValue": 0, "maxValue": 10},
        "max_invalid": 0
    }]))
    .expect("la condición compatible debe migrarse");

    assert_eq!(result.converted_rules.len(), 1);
    let rule = &result.converted_rules[0];
    assert_eq!(
        rule.when.as_ref().map(|condition| condition.operator),
        Some(Some(QualityComparison::Eq))
    );
    assert_eq!(rule.then.as_deref().and_then(|then| then.min), Some(0.0));
    assert_eq!(rule.then.as_deref().and_then(|then| then.max), Some(10.0));
}

#[test]
fn migration_omits_negative_tolerance_instead_of_returning_invalid_rule() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "rules": [
            {
                "kind": "aggregate_check",
                "column": "amount",
                "expected": 100,
                "toleranceAbs": -0.5,
                "max_invalid": 0
            },
            {
                "kind": "distribution_drift",
                "column": "amount",
                "baseline": [100],
                "threshold": -1,
                "max_invalid": 0
            }
        ]
    }))
    .expect("una tolerancia negativa no debe invalidar todo el documento");

    assert_eq!(result.converted_rules.len(), 0);
    assert_eq!(result.omitted_rules, 2);
    assert!(result
        .warnings
        .iter()
        .all(|warning| warning.severity == "omitted"));
    assert!(result.warnings.iter().any(|warning| warning
        .message
        .contains("toleranceAbs no puede ser negativo")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("threshold no puede ser negativo")));
}

#[test]
fn migrates_simple_and_composite_referential_integrity_values() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "rules": [
            {
                "kind": "referential_integrity",
                "column": "country",
                "reference_values": ["DO", "US", 3, true],
                "max_invalid": 0
            },
            {
                "kind": "referential",
                "columns": ["country", "code"],
                "reference": [["DO", 1], ["US", 2]],
                "max_invalid": 0
            },
            {
                "kind": "referential_integrity",
                "column": "country",
                "reference_values": [null],
                "max_invalid": 0
            }
        ]
    }))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 2);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(
        result.converted_rules[0].reference_values,
        Some(vec![
            "DO".to_owned(),
            "US".to_owned(),
            "3".to_owned(),
            "true".to_owned()
        ])
    );
    assert_eq!(result.converted_rules[1].column, "country");
    assert_eq!(
        result.converted_rules[1].reference_values,
        Some(vec![r#"["DO",1]"#.to_owned(), r#"["US",2]"#.to_owned()])
    );
}

#[test]
fn quality_rules_compare_columns_with_nulls_and_tolerance() {
    let frame = df![
        "start" => &[Some(1_i64), Some(2), Some(3), None],
        "end" => &[Some(1_i64), Some(1), Some(4), Some(4)]
    ]
    .unwrap();
    let mut compare = quality_rule("start", QualityRuleKind::ColumnCompare);
    compare.columns = Some(vec!["start".to_owned(), "end".to_owned()]);
    compare.operator = Some(QualityComparison::Lte);
    compare.max_invalid = Some(2);

    let result = evaluate_quality_rules(&frame, &[compare]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].checked_count, 4);
    assert_eq!(result.rules[0].invalid_count, 2);
    assert_eq!(result.rules[0].operator, Some(QualityComparison::Lte));
}

#[test]
fn quality_rules_apply_conditional_row_rules_and_skip_null_conditions() {
    let frame = df![
        "status" => &[Some("ok"), Some("skip"), Some("ok"), Some("ok")],
        "amount" => &[Some(10_i64), None, Some(20), None]
    ]
    .unwrap();
    let mut conditional = quality_rule("amount", QualityRuleKind::Conditional);
    conditional.when = Some(QualityCondition {
        column: "status".to_owned(),
        operator: Some(QualityComparison::Eq),
        value: Some("ok".to_owned()),
    });
    conditional.then = Some(Box::new(quality_rule("amount", QualityRuleKind::NotNull)));

    let result = evaluate_quality_rules(&frame, &[conditional.clone()]).unwrap();

    assert!(!result.passed);
    // FUN-35: only the three rows where `when` holds are checked.
    assert_eq!(result.rules[0].checked_count, 3);
    assert_eq!(result.rules[0].invalid_count, 1);
    assert_eq!(result.rules[0].when, conditional.when);
    assert_eq!(result.rules[0].then, conditional.then);

    let mut allowed = conditional;
    allowed.max_invalid = Some(1);
    let result = evaluate_quality_rules(&frame, &[allowed]).unwrap();
    assert!(result.passed);
}

#[test]
fn quality_rules_match_numeric_conditions_across_integer_widths() {
    let frame = df![
        "status" => &["active", "inactive", "active"],
        "code" => &[1_i32, 2, 1],
        "amount" => &[Some(10_i64), None, Some(20)]
    ]
    .unwrap();
    let mut allowed = quality_rule("status", QualityRuleKind::AllowedValues);
    allowed.values = Some(vec!["active".to_owned(), "inactive".to_owned()]);
    allowed.max_invalid = Some(0);

    let mut conditional = quality_rule("amount", QualityRuleKind::Conditional);
    conditional.when = Some(QualityCondition {
        column: "code".to_owned(),
        operator: Some(QualityComparison::Eq),
        value: Some("1".to_owned()),
    });
    conditional.then = Some(Box::new(quality_rule("amount", QualityRuleKind::NotNull)));
    conditional.max_invalid = Some(0);

    let result = evaluate_quality_rules(&frame, &[allowed, conditional]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].invalid_count, 0);
    assert_eq!(result.rules[1].invalid_count, 0);
    assert_eq!(result.rules[1].checked_count, 2);
    assert_eq!(result.failed_rules, 0);
}

#[test]
fn conditional_rules_reject_missing_or_global_then_checks() {
    let frame = df!["status" => &["ok"], "amount" => &[1_i64]].unwrap();
    let mut missing_when = quality_rule("amount", QualityRuleKind::Conditional);
    missing_when.then = Some(Box::new(quality_rule("amount", QualityRuleKind::NotNull)));
    assert!(evaluate_quality_rules(&frame, &[missing_when]).is_err());

    let mut global_then = quality_rule("amount", QualityRuleKind::Conditional);
    global_then.when = Some(QualityCondition {
        column: "status".to_owned(),
        operator: Some(QualityComparison::Eq),
        value: Some("ok".to_owned()),
    });
    global_then.then = Some(Box::new(quality_rule("amount", QualityRuleKind::Unique)));
    assert!(evaluate_quality_rules(&frame, &[global_then]).is_err());
}

#[test]
fn migrates_conditional_rules_with_a_safe_nested_check() {
    let result = migrate_quality_rules_document(serde_json::json!([{
        "kind": "conditional",
        "column": "status",
        "when": {"column": "status", "operator": "eq", "value": "active"},
        "then": {"kind": "allowed_values", "values": ["active"]},
        "max_invalid": 0
    }]))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 1);
    let rule = &result.converted_rules[0];
    assert_eq!(rule.kind, QualityRuleKind::Conditional);
    assert_eq!(
        rule.when.as_ref().map(|when| when.column.as_str()),
        Some("status")
    );
    assert_eq!(
        rule.then.as_deref().map(|then| then.kind),
        Some(QualityRuleKind::AllowedValues)
    );
    assert_eq!(
        rule.then.as_deref().and_then(|then| then.values.clone()),
        Some(vec!["active".to_owned()])
    );
}

#[test]
fn migration_omits_nonrepresentable_nested_policy_and_malformed_policy() {
    let result = migrate_quality_rules_document(serde_json::json!({
        "version": 3,
        "rules": [
            {
                "kind": "conditional",
                "column": "amount",
                "when": {"column": "status", "value": "active"},
                "then": {
                    "kind": "not_null",
                    "severity": "warning"
                },
                "max_invalid": 0
            },
            {
                "kind": "not_null",
                "column": "status",
                "severity": true,
                "max_invalid": 0
            }
        ]
    }))
    .expect("las políticas no representables deben aislarse por regla");

    assert_eq!(result.converted_rules.len(), 0);
    assert_eq!(result.omitted_rules, 2);
    assert!(result
        .warnings
        .iter()
        .all(|warning| warning.severity == "omitted"));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("La severidad de la subregla then")));
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("severity' debe ser texto")));
}

#[test]
fn quality_rules_validate_schema_required_additional_and_order_columns() {
    let frame = df![
        "status" => &["ok", "pending"],
        "amount" => &[1_i64, 2],
        "extra" => &[true, false]
    ]
    .unwrap();
    let mut schema = quality_rule(QUALITY_DATASET_COLUMN, QualityRuleKind::SchemaContract);
    schema.columns = Some(vec!["status".to_owned(), "amount".to_owned()]);
    schema.allow_additional = Some(false);

    let result = evaluate_quality_rules(&frame, &[schema.clone()]).unwrap();
    assert!(!result.passed);
    assert_eq!(result.rules[0].checked_count, 1);
    assert_eq!(result.rules[0].invalid_count, 1);

    schema.allow_additional = Some(true);
    schema.required_order = Some(vec![
        "status".to_owned(),
        "amount".to_owned(),
        "extra".to_owned(),
    ]);
    let result = evaluate_quality_rules(&frame, &[schema.clone()]).unwrap();
    assert!(result.passed);

    schema.required_order = Some(vec!["amount".to_owned(), "status".to_owned()]);
    let result = evaluate_quality_rules(&frame, &[schema]).unwrap();
    assert!(!result.passed);
    assert_eq!(result.rules[0].invalid_count, 1);
}

#[test]
fn migrates_schema_contract_aliases_and_defaults_additional_columns() {
    let result = migrate_quality_rules_document(serde_json::json!([
        {
            "kind": "schema",
            "requiredColumns": ["status", "amount"],
            "allowAdditional": false,
            "required_order": ["status", "amount"],
            "max_invalid": 0
        },
        {
            "kind": "schema_contract",
            "columns": ["status", "status"],
            "max_invalid": 0
        }
    ]))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 1);
    assert_eq!(result.omitted_rules, 1);
    let rule = &result.converted_rules[0];
    assert_eq!(rule.kind, QualityRuleKind::SchemaContract);
    assert_eq!(rule.column, QUALITY_DATASET_COLUMN);
    assert_eq!(rule.allow_additional, Some(false));
    assert_eq!(
        rule.required_order,
        Some(vec!["status".to_owned(), "amount".to_owned()])
    );
    assert_eq!(
        rule.columns,
        Some(vec!["status".to_owned(), "amount".to_owned()])
    );
}

#[test]
fn quality_rules_validate_date_ranges_and_count_unparseable_values() {
    let frame = df![
        "date" => &[
            Some("2024-01-01"),
            Some("2024-06-15"),
            Some("2025-01-01"),
            Some("not-a-date"),
            None
        ]
    ]
    .unwrap();
    let mut date_range = quality_rule("date", QualityRuleKind::DateRange);
    date_range.min_date = Some("2024-01-01".to_owned());
    date_range.max_date = Some("2024-12-31".to_owned());
    date_range.max_invalid = Some(3);

    let result = evaluate_quality_rules(&frame, &[date_range]).unwrap();

    assert!(result.passed);
    assert_eq!(result.rules[0].checked_count, 5);
    assert_eq!(result.rules[0].invalid_count, 3);
    assert_eq!(result.rules[0].min_date.as_deref(), Some("2024-01-01"));
    assert_eq!(result.rules[0].max_date.as_deref(), Some("2024-12-31"));
}

#[test]
fn migration_defaults_tolerance_clamps_percentages_and_isolates_bad_rules() {
    let result = migrate_quality_rules_document(serde_json::json!([
        {"kind": "not_null", "column": "id"},
        {"kind": "allowed_values", "column": "status", "values": "not-a-list"},
        {"kind": "row_count", "min_value": 1, "maxInvalidPct": 120}
    ]))
    .expect("el documento de migración debe ser válido");

    assert_eq!(result.converted_rules.len(), 2);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(result.converted_rules[0].max_invalid, Some(0));
    assert_eq!(result.converted_rules[1].max_invalid_pct, Some(100.0));
    assert!(result.warnings.iter().any(|warning| {
        warning.severity == "warning" && warning.message.contains("no traía tolerancia")
    }));
    assert!(result
        .warnings
        .iter()
        .any(|warning| { warning.severity == "warning" && warning.message.contains("ajustada") }));
    assert!(result.warnings.iter().any(|warning| {
        warning.severity == "omitted" && warning.message.contains("debe ser una lista")
    }));
}

#[test]
fn migrates_date_range_bounds_and_rejects_invalid_dates() {
    let result = migrate_quality_rules_document(serde_json::json!([
        {
            "kind": "date_range",
            "column": "created_at",
            "min_value": "2024-01-01",
            "max_value": "2024-12-31",
            "max_invalid": 0
        },
        {
            "kind": "date_range",
            "column": "created_at",
            "min_value": "not-a-date",
            "max_invalid": 0
        }
    ]))
    .unwrap();

    assert_eq!(result.converted_rules.len(), 1);
    assert_eq!(result.omitted_rules, 1);
    assert_eq!(
        result.converted_rules[0].min_date.as_deref(),
        Some("2024-01-01")
    );
    assert_eq!(
        result.converted_rules[0].max_date.as_deref(),
        Some("2024-12-31")
    );
    assert!(result
        .warnings
        .iter()
        .any(|warning| warning.message.contains("límites de fecha válidos")));
}

#[test]
fn quality_tolerances_are_inclusive_and_both_must_pass() {
    let frame = df!["value" => &[Some(1_i64), None, Some(3), Some(4)]].unwrap();
    let mut boundary = quality_rule("value", QualityRuleKind::NotNull);
    boundary.max_invalid = Some(1);
    boundary.max_invalid_pct = Some(25.0);
    let result = evaluate_quality_rules(&frame, &[boundary.clone()]).unwrap();
    assert!(result.passed);
    assert_eq!(result.rules[0].invalid_pct, 25.0);

    boundary.max_invalid_pct = Some(24.999);
    let result = evaluate_quality_rules(&frame, &[boundary]).unwrap();
    assert!(!result.passed);
}

#[test]
fn quality_rule_definitions_reject_invalid_contracts_and_types() {
    let frame = df!["text" => &["a"], "number" => &[1_i64]].unwrap();
    let mut missing_tolerance = quality_rule("text", QualityRuleKind::NotNull);
    missing_tolerance.max_invalid = None;
    assert!(evaluate_quality_rules(&frame, &[missing_tolerance]).is_err());

    let mut bad_pct = quality_rule("text", QualityRuleKind::NotNull);
    bad_pct.max_invalid_pct = Some(100.1);
    assert!(evaluate_quality_rules(&frame, &[bad_pct]).is_err());

    let mut bad_bounds = quality_rule("number", QualityRuleKind::NumericRange);
    bad_bounds.min = Some(2.0);
    bad_bounds.max = Some(1.0);
    assert!(evaluate_quality_rules(&frame, &[bad_bounds]).is_err());

    let no_bounds = quality_rule("number", QualityRuleKind::NumericRange);
    assert!(evaluate_quality_rules(&frame, &[no_bounds]).is_err());

    let mut non_finite = quality_rule("number", QualityRuleKind::NumericRange);
    non_finite.min = Some(f64::NAN);
    assert!(evaluate_quality_rules(&frame, &[non_finite]).is_err());
    assert!(
        evaluate_quality_rules(&frame, &[quality_rule("missing", QualityRuleKind::NotNull)])
            .is_err()
    );
    assert!(
        evaluate_quality_rules(&frame, &[quality_rule("number", QualityRuleKind::NonEmpty)])
            .is_err()
    );
    assert!(evaluate_quality_rules(
        &frame,
        &[quality_rule("text", QualityRuleKind::NumericRange)]
    )
    .is_err());
}

#[test]
fn integer_ranges_compare_large_values_exactly_and_reject_unsafe_bounds() {
    let frame = df![
        "number" => &[9_007_199_254_740_992_i64, 9_007_199_254_740_993_i64, i64::MAX, i64::MIN]
    ]
    .unwrap();
    let mut rule = quality_rule("number", QualityRuleKind::NumericRange);
    rule.max = Some(MAX_SAFE_INTEGER);
    rule.max_invalid = Some(4);
    let result = evaluate_quality_rules(&frame, &[rule]).unwrap();
    assert_eq!(result.rules[0].invalid_count, 3);
    assert!(result.rules[0].passed);

    let mut unsafe_bound = quality_rule("number", QualityRuleKind::NumericRange);
    unsafe_bound.max = Some(9_007_199_254_740_992.0);
    assert!(evaluate_quality_rules(&frame, &[unsafe_bound]).is_err());
}

#[test]
fn quality_contract_limits_rules_and_denies_unknown_or_negative_fields() {
    let frame = df!["value" => &[1_i64]].unwrap();
    let rules = vec![quality_rule("value", QualityRuleKind::NotNull); MAX_QUALITY_RULES];
    assert!(evaluate_quality_rules(&frame, &rules).is_ok());
    let too_many = vec![quality_rule("value", QualityRuleKind::NotNull); MAX_QUALITY_RULES + 1];
    assert!(evaluate_quality_rules(&frame, &too_many).is_err());

    assert!(serde_json::from_str::<QualityRule>(
        r#"{"column":"value","kind":"not_null","maxInvalid":0,"extra":true}"#
    )
    .is_err());
    assert!(serde_json::from_str::<QualityRule>(
        r#"{"column":"value","kind":"not_null","maxInvalid":-1}"#
    )
    .is_err());
}

#[test]
fn quality_semantic_budget_accepts_boundaries_and_rejects_validate_and_export_payloads() {
    let boundary_column = "c".repeat(MAX_QUALITY_COLUMN_CHARS);
    let boundary_rules = vec![
        quality_rule(&boundary_column, QualityRuleKind::NotNull);
        MAX_QUALITY_TOTAL_TEXT_CHARS / MAX_QUALITY_COLUMN_CHARS
    ];
    validate_quality_rules_payload(&boundary_rules)
        .expect("el presupuesto exacto de calidad debe admitirse");

    let oversized_column = "c".repeat(MAX_QUALITY_COLUMN_CHARS + 1);
    let field_error = validate_quality_rules_payload(&[quality_rule(
        &oversized_column,
        QualityRuleKind::NotNull,
    )])
    .expect_err("un nombre desproporcionado debe rechazarse");
    assert!(field_error.contains(&MAX_QUALITY_COLUMN_CHARS.to_string()));
    assert!(!field_error.contains(&"c".repeat(32)));

    let oversized_total = vec![
        quality_rule(&boundary_column, QualityRuleKind::NotNull);
        MAX_QUALITY_TOTAL_TEXT_CHARS / MAX_QUALITY_COLUMN_CHARS + 1
    ];
    let frame = df!["value" => &[1_i64]].unwrap();
    let validation_error = evaluate_quality_rules(&frame, &oversized_total)
        .expect_err("validar debe rechazar el total excedido antes de consultar columnas");
    assert!(validation_error.contains(&MAX_QUALITY_TOTAL_TEXT_CHARS.to_string()));
    let export_error =
        enforce_export_quality_with_cancel(&frame, &oversized_total, false, || false)
            .expect_err("exportar debe aplicar el mismo presupuesto");
    assert_eq!(export_error, validation_error);
    assert!(!export_error.contains(&"c".repeat(32)));
}

#[test]
fn quality_result_exposes_counts_without_samples_or_cell_values() {
    let frame = df!["secret" => &[Some("private-value"), None]].unwrap();
    let result =
        evaluate_quality_rules(&frame, &[quality_rule("secret", QualityRuleKind::NotNull)])
            .unwrap();
    let json = serde_json::to_value(result).unwrap();
    let encoded = json.to_string();
    assert!(!encoded.contains("private-value"));
    assert!(!encoded.contains("sample"));
    assert_eq!(json["rules"][0]["checkedCount"], 2);
    assert_eq!(json["rules"][0]["invalidCount"], 1);
}

#[test]
fn export_quality_gate_blocks_before_destination_and_requires_explicit_bypass() {
    use std::cell::Cell;

    let frame = df!["value" => &[Some(1_i64), None]].unwrap();
    assert!(enforce_export_quality_with_cancel(&frame, &[], false, || false).is_err());
    assert_eq!(
        enforce_export_quality_with_cancel(&frame, &[], true, || false).unwrap(),
        None
    );

    let failing = quality_rule("value", QualityRuleKind::NotNull);
    assert!(enforce_export_quality_with_cancel(&frame, &[failing], false, || false).is_err());

    let mut passing = quality_rule("value", QualityRuleKind::NotNull);
    passing.max_invalid = Some(1);
    assert!(
        enforce_export_quality_with_cancel(&frame, &[passing], false, || false)
            .unwrap()
            .is_some()
    );

    let checks = Cell::new(0_usize);
    let cancelled = enforce_export_quality_with_cancel(
        &frame,
        &[quality_rule("value", QualityRuleKind::NotNull)],
        false,
        || {
            checks.set(checks.get() + 1);
            checks.get() >= 2
        },
    );
    assert_eq!(cancelled.unwrap_err(), OPERATION_CANCELLED_MESSAGE);
}

#[test]
fn automation_source_backed_transform_and_quality_validation_stream_the_source() {
    let input = temporary_csv("value,kind\n1,keep\n2,drop\n3,keep\n");
    let output = input.with_file_name("automation-source-backed.csv");
    let recipe = StoredTransformRecipe {
        version: 1,
        name: "Filtro source-backed".to_owned(),
        saved_at: "2026-01-01T00:00:00Z".to_owned(),
        recipe: TransformRecipe {
            filters: vec![RecipeFilter {
                column: "kind".to_owned(),
                operator: RecipeFilterOperator::Eq,
                value: Some("keep".to_owned()),
            }],
            ..TransformRecipe::default()
        },
        source_schema: None,
        export_options: None,
    };

    let transformed = transform_source_backed_for_automation(
        &input,
        None,
        None,
        &recipe,
        &output,
        ExportFormat::Csv,
    )
    .expect("la automatización debe poder transformar la fuente source-backed");
    assert!(transformed.changed);
    assert_eq!(transformed.input_row_count, 3);
    assert_eq!(transformed.output_row_count, 2);
    assert_eq!(transformed.input_column_count, 2);
    assert_eq!(transformed.output_column_count, 2);
    assert_eq!(
        fs::read_to_string(&output).unwrap(),
        "value,kind\n1,keep\n3,keep\n"
    );

    let mut quality = quality_rule("value", QualityRuleKind::NotNull);
    quality.max_invalid = Some(0);
    let result =
        evaluate_source_backed_quality_rules_for_automation(&input, None, None, &[quality])
            .expect("la validación source-backed debe poder evaluar el contrato");
    assert!(result.passed);
    assert_eq!(result.row_count, 3);

    let _ = fs::remove_file(output);
}

#[test]
fn source_backed_project_import_profiles_and_snapshots_without_materializing_rows() {
    let input = temporary_csv("value,kind\n1,keep\n2,drop\n3,keep\n");
    let (state, preview) = DatasetState::for_source_backed_project_import(&input, None, None)
        .expect("el proyecto debe poder iniciarse desde una fuente source-backed");
    assert_eq!(preview.row_count, 3);

    let profile = state
        .cache_project_import_profile()
        .expect("el perfil del proyecto debe calcularse por bloques");
    assert_eq!(profile.row_count, 3);
    assert_eq!(state.dimensions_for_automation().unwrap(), (3, 2));

    let active = state
        .active_project_snapshot()
        .expect("el snapshot durable debe generarse desde la fuente");
    assert_eq!(active.row_count, 3);
    assert_eq!(active.column_count, 2);
    assert!(active.current_snapshot_path.is_some());
}

#[test]
fn imputation_snapshot_accepts_columns_with_different_chunk_layouts() {
    // CSV loaded in streaming batches keeps several chunks per column, while an
    // imputed column is rebuilt as a single chunk.
    let first = df!(
        "ciudad" => [Some("Santo Domingo"), None, Some("Santo Domingo")],
        "monto" => [Some(10_i64), None, Some(30)],
        "estado" => ["a", "b", "c"],
    )
    .expect("primer bloque");
    let second = df!(
        "ciudad" => [Some("Santiago"), Some("Santo Domingo"), None],
        "monto" => [Some(40_i64), None, Some(60)],
        "estado" => ["d", "e", "f"],
    )
    .expect("segundo bloque");
    let mut frame = first;
    frame.vstack_mut(&second).expect("vstack sin rechunk");
    assert!(
        frame
            .column("estado")
            .unwrap()
            .as_materialized_series()
            .n_chunks()
            > 1
    );

    let (cleaned, _, changed_cells, _) =
        impute_missing_values_in_frame(&frame).expect("imputación");
    assert_eq!(changed_cells, 4);

    let history = HistoryManager::new(&frame).expect("el historial debe inicializarse");
    history
        .prepare_frame_snapshot(&cleaned, || false)
        .expect("el snapshot debe escribirse con columnas de distinta fragmentación");
}

#[test]
fn comparison_snapshot_accepts_columns_with_different_chunk_layouts() {
    let mut frame = df!("id" => [1_i64, 2], "valor" => ["a", "b"]).expect("primer bloque");
    frame
        .vstack_mut(&df!("id" => [3_i64, 4], "valor" => ["c", "d"]).expect("segundo bloque"))
        .expect("vstack sin rechunk");
    frame
        .replace("valor", Column::new("valor".into(), ["w", "x", "y", "z"]))
        .expect("columna reconstruida en un solo bloque");

    let (_directory, path) = persist_comparison_snapshot_with_cancel(&frame, &|| false)
        .expect("el snapshot comparado debe escribirse");
    let written = ParquetReader::new(File::open(path).expect("snapshot legible"))
        .finish()
        .expect("snapshot válido");
    assert!(written.equals(&frame));
}

#[test]
fn safe_correction_plan_can_include_conservative_imputation() {
    let frame = df!(
        "ciudad" => [Some(" Santiago "), Some("Santiago"), None, Some("Santiago")],
        "monto" => [Some(10_i64), Some(10), None, Some(30)],
    )
    .expect("frame de prueba");

    let without = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        false,
        false,
        false,
        None,
        None,
        None,
        &[],
    )
    .expect("plan sin imputación");
    assert_eq!(without.imputed_cell_count, 0);
    assert_eq!(without.frame.column("monto").unwrap().null_count(), 1);

    let with = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        false,
        false,
        true,
        None,
        None,
        None,
        &[],
    )
    .expect("plan con imputación");
    assert_eq!(with.changed_cell_count, 1, "solo se recorta ' Santiago '");
    assert_eq!(with.imputed_cell_count, 2);
    assert_eq!(with.frame.column("ciudad").unwrap().null_count(), 0);
    assert_eq!(with.frame.column("monto").unwrap().null_count(), 0);
    assert_eq!(
        with.frame.column("ciudad").unwrap().str().unwrap().get(2),
        Some("Santiago")
    );
}

/// RV21 / QA-02: round-trip invariants over a synthetic fixture that joins
/// the traits of the 2026-09-26 audit (CR line endings, Windows-1252, a key
/// with gaps, negatives, a leading-zero code, a formula, a control character
/// and a duplicate row). Each assertion names the finding it guards.
#[test]
fn roundtrip_invariants_hold_for_a_mac_windows_1252_sales_file() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/roundtrip/ventas-mac-windows-1252.csv");
    let original = fs::read(&fixture).expect("la fixture existe");

    // FUN-01 + FUN-02: the review proposes a conversion with a decoded example.
    let error = delimited_header_review(&fixture, "csv").expect_err("no es UTF-8");
    assert_eq!(
        error.strip_prefix(LEGACY_ENCODING_PREFIX),
        Some("Factura,Código,Descripción,Cantidad,Precio,ClienteID,País")
    );
    let directory = tempfile::tempdir().unwrap();
    let converted = directory.path().join("ventas.csv");
    convert_windows_1252_file(&fixture, &converted, &|| false).expect("conversión");
    assert_eq!(
        fs::read(&fixture).unwrap(),
        original,
        "el original no cambia"
    );
    let (frame, _) = load_dataset_with_header_mode(
        &converted,
        SpreadsheetHeaderMode::FirstRow,
        |_, _| {},
        || false,
    )
    .expect("la copia UTF-8 con CR carga");
    assert_eq!(frame.height(), 9, "FUN-01: las 9 filas, no una sola línea");

    // The one-click plan with what the proposal model sends for this file.
    let cast = ["Cantidad".to_owned(), "Precio".to_owned()];
    let plan = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        true,
        true,
        false,
        None,
        Some(&cast),
        None,
        &[],
    )
    .expect("plan");
    let prepared = plan.frame;
    assert_eq!(prepared.height(), 8, "se quita la fila duplicada");
    assert_eq!(
        prepared.column("Cantidad").unwrap().dtype(),
        &DataType::Int64,
        "FUN-07"
    );
    assert_eq!(
        prepared.column("Precio").unwrap().dtype(),
        &DataType::Float64,
        "FUN-07"
    );
    assert_eq!(
        prepared.column("Código").unwrap().dtype(),
        &DataType::String,
        "ceros a la izquierda"
    );
    assert_eq!(
        prepared.column("ClienteID").unwrap().null_count(),
        3,
        "FUN-03: no se inventan claves"
    );

    // CSV: numbers stay numbers, formulas stay inert (FUN-04).
    let csv = directory.path().join("ventas.out.csv");
    export_frame_atomic(&prepared, &csv, ExportFormat::Csv, |_, _| {}, || false).unwrap();
    let text = fs::read_to_string(&csv).unwrap();
    assert!(
        text.contains(",-1,") && text.contains("-11062.06"),
        "negativos intactos"
    );
    assert!(!text.contains("'-"), "FUN-04: sin apóstrofo en números");
    assert!(text.contains("'=1+1"), "la fórmula sigue neutralizada");
    assert!(text.contains("00123") && text.contains("Año nuevo ñandú"));

    // XLSX: valid XML that a reader opens, with the control character visible (FUN-05).
    let xlsx = directory.path().join("ventas.xlsx");
    export_frame_atomic(&prepared, &xlsx, ExportFormat::Excel, |_, _| {}, || false).unwrap();
    let mut archive = ZipArchive::new(fs::File::open(&xlsx).unwrap()).unwrap();
    let mut sheet = String::new();
    archive
        .by_name("xl/worksheets/sheet1.xml")
        .unwrap()
        .read_to_string(&mut sheet)
        .unwrap();
    assert!(!sheet
        .chars()
        .any(|character| character < ' ' && !matches!(character, '\t' | '\n' | '\r')));
    assert!(sheet.contains("LÍNEA\u{FFFD}CONTROL"));
    let mut workbook = open_workbook_auto(&xlsx).expect("el libro se abre");
    let range = workbook.worksheet_range("dataset").expect("hoja dataset");
    assert_eq!(range.height(), 9, "encabezado + 8 filas");

    // SQL: typed columns reach the database as numbers (FUN-07).
    let sql = directory.path().join("ventas.sql");
    export_frame_atomic(&prepared, &sql, ExportFormat::Sql, |_, _| {}, || false).unwrap();
    let script = fs::read_to_string(&sql).unwrap();
    assert!(
        script.contains("\"Cantidad\" BIGINT"),
        "{}",
        &script[..script.len().min(400)]
    );
    assert!(
        script.contains("\"Precio\" DOUBLE"),
        "{}",
        &script[..script.len().min(400)]
    );
}

#[test]
fn safe_correction_history_labels_say_what_was_applied() {
    // UX-01: two entries both called «Aplicar correcciones recomendadas»
    // did not say which one removed duplicates and which one trimmed.
    assert_eq!(
        safe_corrections_label(true, false, false, true, false, false, false, None, false),
        "Recortar espacios · Quitar duplicados"
    );
    assert_eq!(
        safe_corrections_label(false, true, true, false, true, true, true, None, false),
        "Marcadores «sin dato» a nulo · Normalizar nombres de columna · Convertir a número · Convertir a fecha · Rellenar nulos"
    );
    assert_eq!(
        safe_corrections_label(false, false, false, false, false, false, false, None, false),
        "Aplicar la propuesta"
    );
    // Several one-column fills read apart in the history.
    let one = ["cpu_usage".to_owned()];
    assert_eq!(
        safe_corrections_label(
            false,
            false,
            false,
            false,
            false,
            false,
            true,
            Some(&one),
            false
        ),
        "Rellenar nulos de cpu_usage"
    );
    let many = ["a", "b", "c", "d"].map(str::to_owned);
    assert_eq!(
        safe_corrections_label(
            false,
            false,
            false,
            false,
            false,
            false,
            true,
            Some(&many),
            false
        ),
        "Rellenar nulos de 4 columnas"
    );
}

#[test]
fn safe_correction_plan_imputes_only_the_listed_columns_even_after_renames() {
    // RV17 / FUN-03: the one-click proposal names the columns it may fill, so
    // identifiers such as a customer id keep their gaps instead of receiving
    // the most frequent id.
    let frame = df!(
        "Customer ID" => [Some("17841"), Some("17841"), None, Some("14911")],
        "Categoria" => [Some("A"), Some("A"), None, Some("B")],
        "Monto" => [Some(10_i64), Some(10), None, Some(30)],
    )
    .expect("frame de prueba");
    let listed = ["Categoria".to_owned(), "Monto".to_owned()];

    let plan = safe_corrected_plan_frame(
        &frame,
        false,
        true,
        false,
        false,
        true,
        Some(&listed),
        None,
        None,
        &[],
    )
    .expect("plan con imputación acotada");
    assert_eq!(plan.imputed_cell_count, 2);
    assert_eq!(plan.frame.column("customer_id").unwrap().null_count(), 1);
    assert_eq!(plan.frame.column("categoria").unwrap().null_count(), 0);
    assert_eq!(plan.frame.column("monto").unwrap().null_count(), 0);

    let none = safe_corrected_plan_frame(
        &frame,
        false,
        false,
        false,
        false,
        true,
        Some(&[]),
        None,
        None,
        &[],
    )
    .expect("lista vacía");
    assert_eq!(
        none.imputed_cell_count, 0,
        "una lista vacía no rellena nada"
    );
}

#[test]
fn safe_correction_plan_types_listed_numeric_columns_without_losing_values() {
    // RV18 / FUN-07: CSV columns arrive as text; the proposal may type them,
    // but a column with any non-numeric value or a leading-zero code is left
    // untouched instead of turning values into nulls.
    let frame = df!(
        "Quantity" => [Some(" 6 "), Some("-1"), None, Some("12")],
        "UnitPrice" => [Some("2.55"), Some("-11062.06"), Some("3"), None],
        "InvoiceNo" => [Some("536365"), Some("C536379"), Some("536366"), Some("536367")],
        "Postal" => [Some("01234"), Some("10101"), Some("20202"), Some("30303")],
    )
    .expect("frame de prueba");
    let listed = ["Quantity", "UnitPrice", "InvoiceNo", "Postal"].map(str::to_owned);

    let plan = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        false,
        false,
        false,
        None,
        Some(&listed),
        None,
        &[],
    )
    .expect("plan con tipos");
    assert_eq!(
        plan.typed_column_count, 2,
        "solo Quantity y UnitPrice: un plan que solo tipa también se publica"
    );
    let quantity = plan.frame.column("Quantity").unwrap();
    assert_eq!(quantity.dtype(), &DataType::Int64);
    assert_eq!(
        quantity.i64().unwrap().get(0),
        Some(6),
        "tras recortar ' 6 '"
    );
    assert_eq!(quantity.null_count(), 1, "el vacío sigue vacío");
    assert_eq!(
        plan.frame.column("UnitPrice").unwrap().dtype(),
        &DataType::Float64
    );
    assert_eq!(
        plan.frame.column("InvoiceNo").unwrap().dtype(),
        &DataType::String,
        "C536379 no es un número"
    );
    assert_eq!(
        plan.frame.column("Postal").unwrap().dtype(),
        &DataType::String,
        "01234 conserva su cero"
    );
}

#[test]
fn safe_correction_plan_reports_each_fill_value_after_the_whole_chain() {
    // RV17 / FUN-06: the proposal announced gaps counted on the profile, but
    // the engine fills them after converting markers and removing duplicates.
    // The plan must report the value and the exact cells it fills.
    let frame = df!(
        "id" => ["1", "2", "3", "3", "4", "5", "5", "6"],
        "Categoria Principal" => [Some("A"), None, Some("n/a"), Some("n/a"), Some("A"), Some("B"), Some("B"), Some("A")],
        "cantidad" => [Some("5"), Some("7"), Some("3"), Some("3"), Some("2"), None, None, Some("9")],
    )
    .expect("frame de prueba");
    let impute = ["Categoria Principal", "cantidad"].map(str::to_owned);
    let cast = ["cantidad"].map(str::to_owned);

    let plan = safe_corrected_plan_frame(
        &frame,
        false,
        true,
        true,
        true,
        true,
        Some(&impute),
        Some(&cast),
        None,
        &[],
    )
    .expect("plan completo");

    assert_eq!(plan.removed_row_count, 2, "dos filas duplicadas");
    assert_eq!(
        plan.imputations,
        vec![
            ImputationPreview {
                column: "Categoria Principal".to_owned(),
                value: "A".to_owned(),
                cell_count: 2,
            },
            ImputationPreview {
                column: "cantidad".to_owned(),
                value: "5".to_owned(),
                cell_count: 1,
            },
        ],
        "el vacío de la fila duplicada no se cuenta y la mediana es la del número tipado"
    );
    assert_eq!(
        plan.imputed_cell_count,
        plan.imputations
            .iter()
            .map(|fill| fill.cell_count)
            .sum::<usize>(),
        "lo anunciado por columna suma lo aplicado"
    );
    assert_eq!(
        plan.frame
            .column("categoria_principal")
            .unwrap()
            .null_count(),
        0
    );
}

#[test]
fn profile_counts_the_cells_that_trimming_would_change() {
    // UX-01: «Recortar espacios» announces how many cells it changes and
    // disappears when there are none.
    let frame = df!(
        "ciudad" => [Some(" Santiago "), Some("Santiago"), Some("La Vega	"), None],
        "limpia" => [Some("a"), Some("b"), Some("c"), Some("d")],
    )
    .expect("frame de prueba");
    let profile = profile_dataset(&frame).expect("perfil");
    let count = |name: &str| {
        profile
            .columns
            .iter()
            .find(|column| column.name == name)
            .and_then(|column| column.untrimmed_count)
    };

    assert_eq!(count("ciudad"), Some(2));
    assert_eq!(count("limpia"), Some(0));
}

#[test]
fn profile_names_the_date_order_only_when_every_value_is_a_date() {
    // RV18: the proposal types dates only if the whole column agrees.
    let frame = df!(
        "InvoiceDate" => [Some("12/1/2010 8:26"), Some("12/13/2010 9:01"), None],
        "fecha" => [Some("25/12/2024"), Some("01/02/2024"), Some("n/a")],
        "ambigua" => [Some("01/02/2024"), Some("03/04/2024"), Some("05/06/2024")],
        "mezcla" => [Some("01/02/2024"), Some("pendiente"), Some("03/04/2024")],
    )
    .expect("frame de prueba");
    let profile = profile_dataset(&frame).expect("perfil");
    let column = |name: &str| {
        profile
            .columns
            .iter()
            .find(|column| column.name == name)
            .expect("columna")
    };

    assert_eq!(column("InvoiceDate").date_order.as_deref(), Some("mdy"));
    assert_eq!(column("InvoiceDate").date_has_time, Some(true));
    assert_eq!(
        column("fecha").date_order.as_deref(),
        Some("dmy"),
        "«n/a» no cuenta"
    );
    assert_eq!(column("fecha").date_has_time, Some(false));
    assert_eq!(column("ambigua").date_order.as_deref(), Some("ambiguous"));
    assert_eq!(column("mezcla").date_order, None);
}

#[test]
fn safe_correction_plan_types_date_columns_without_losing_values() {
    let frame = df!(
        "InvoiceDate" => [Some("12/1/2010 8:26"), Some("12/13/2010 9:01"), None],
        "fecha" => [Some("25/12/2024"), Some("01/02/2024"), Some("03/04/2024")],
        "mezcla" => [Some("01/02/2024"), Some("pendiente"), Some("03/04/2024")],
    )
    .expect("frame de prueba");
    let plans =
        [("InvoiceDate", "mdy"), ("fecha", "dmy"), ("mezcla", "dmy")].map(|(column, order)| {
            DateColumnPlan {
                column: column.to_owned(),
                order: order.to_owned(),
            }
        });

    let plan = safe_corrected_plan_frame(
        &frame,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
        Some(&plans),
        &[],
    )
    .expect("plan con fechas");

    assert_eq!(
        plan.dated_column_count, 2,
        "«pendiente» deja «mezcla» como texto"
    );
    let invoice = plan.frame.column("InvoiceDate").unwrap();
    assert_eq!(
        invoice.dtype(),
        &DataType::Datetime(TimeUnit::Milliseconds, None)
    );
    assert_eq!(invoice.null_count(), 1, "el vacío sigue vacío");
    assert_eq!(
        invoice.get(0).unwrap().to_string(),
        "2010-12-01 08:26:00",
        "12/1/2010 es 1 de diciembre en orden mes/día"
    );
    let fecha = plan.frame.column("fecha").unwrap();
    assert_eq!(fecha.dtype(), &DataType::Date);
    assert_eq!(fecha.get(1).unwrap().to_string(), "2024-02-01");
    assert_eq!(
        plan.frame.column("mezcla").unwrap().dtype(),
        &DataType::String
    );

    let invalid = [DateColumnPlan {
        column: "fecha".to_owned(),
        order: "ydm".to_owned(),
    }];
    assert!(safe_corrected_plan_frame(
        &frame,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
        Some(&invalid),
        &[]
    )
    .is_err());
}

#[test]
fn safe_corrections_stay_on_disk_for_every_step_of_the_proposal() {
    // REN-01 / REN-14: numbers, dates and filled gaps run on disk for a large
    // file; only filling every column without a list (not the proposal)
    // still needs memory.
    let listed = ["Quantity".to_owned()];
    assert!(safe_corrections_stay_source_backed(true, false, None));
    assert!(safe_corrections_stay_source_backed(
        true,
        true,
        Some(&listed)
    ));
    assert!(!safe_corrections_stay_source_backed(true, true, None));
    assert!(!safe_corrections_stay_source_backed(false, false, None));
}

#[test]
fn full_proposal_plan_on_a_streamed_csv_publishes_a_writable_snapshot() {
    // Large enough for the streaming reader to keep several chunks per column,
    // like the user's CSV that exposed the "expected equal chunks" panic.
    let mut contents = String::from("ciudad,monto,estado\n");
    for index in 0..30_000 {
        let city = match index % 4 {
            0 => " Santiago ",
            1 => "Santiago",
            2 => "",
            _ => "La Vega",
        };
        let amount = if index % 7 == 0 {
            String::new()
        } else {
            (index % 100).to_string()
        };
        contents.push_str(&format!("{city},{amount},activo\n"));
        if index % 1_000 == 0 {
            contents.push_str("La Vega,5,activo\nLa Vega,5,activo\n");
        }
    }
    let path = temporary_delimited("csv", &contents);
    let (frame, _) = load_csv(&path).expect("carga CSV");
    assert!(
        frame
            .column("monto")
            .unwrap()
            .as_materialized_series()
            .n_chunks()
            > 1,
        "la carga debe conservar varios bloques"
    );

    let plan =
        safe_corrected_plan_frame(&frame, true, false, true, true, true, None, None, None, &[])
            .expect("plan completo");
    assert!(plan.changed_cell_count > 0, "recorta espacios");
    assert!(plan.removed_row_count > 0, "quita duplicados");
    assert!(plan.imputed_cell_count > 0, "rellena vacíos");
    assert_eq!(plan.frame.column("monto").unwrap().null_count(), 0);

    let history = HistoryManager::new(&frame).expect("historial");
    history
        .prepare_frame_snapshot(&plan.frame, || false)
        .expect("el snapshot del plan completo debe escribirse");
}

#[test]
fn empty_header_columns_get_readable_names_that_duckdb_can_query() {
    // A CSV exported with an unnamed index column (pandas) starts with an empty
    // header; source-backed analysis failed with «zero-length delimited
    // identifier» because DuckDB could not name it.
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("indice-sin-nombre.csv");
    fs::write(&path, ",X1,region,,X1\n0,a,b,,d\n1,a,f,g,h\n1,a,f,g,h\n").unwrap();
    let expected = ["column_1", "X1", "region", "column_4", "X1_duplicated_0"];

    let (frame, _) =
        load_dataset_with_header_mode(&path, SpreadsheetHeaderMode::FirstRow, |_, _| {}, || false)
            .expect("carga en memoria");
    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        expected
    );
    let (frame, _, _) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::FirstRow, || {
            false
        })
        .expect("carga desde disco");
    assert_eq!(
        frame
            .get_column_names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>(),
        expected
    );

    let columns = expected.map(str::to_owned);
    let (distinct_rows, distinct_values) =
        crate::duckdb_query::count_file_distinct_rows_and_non_null_columns(
            &path,
            crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
            &columns,
            || false,
        )
        .expect("DuckDB cuenta con los mismos nombres");
    assert_eq!(distinct_rows, 2);
    assert_eq!(distinct_values, vec![2, 1, 2, 1, 2]);
}

#[test]
fn readable_header_names_only_rename_empty_headers_and_avoid_collisions() {
    let names = ["", "column_1", "_duplicated_0", "_duplicated_x", "total"].map(str::to_owned);
    assert_eq!(
        readable_header_names(&names),
        [
            "column_1_1",
            "column_1",
            "column_3",
            "_duplicated_x",
            "total"
        ]
    );
    // Polars keeps the CSV escape of a quoted header; the free name is used.
    let quoted = ["fecha \"\"pedido\"\"", "a\"\"b", "a\"b"].map(str::to_owned);
    assert_eq!(
        readable_header_names(&quoted),
        ["fecha \"pedido\"", "a\"\"b", "a\"b"]
    );
}

#[test]
fn power_bi_data_source_points_at_the_export_without_the_verbatim_prefix() {
    let document =
        power_bi_data_source(Path::new(r"\\?\C:\Datos\ventas limpias.csv")).expect("CSV admitido");
    let value: serde_json::Value = serde_json::from_str(&document).expect("JSON válido");
    assert_eq!(value["version"], "0.1");
    let connection = &value["connections"][0];
    assert_eq!(connection["details"]["protocol"], "file");
    assert_eq!(
        connection["details"]["address"]["path"],
        r"C:\Datos\ventas limpias.csv"
    );
    assert_eq!(connection["mode"], "Import");
    assert_eq!(value["connections"].as_array().map(Vec::len), Some(1));

    let network = power_bi_data_source(Path::new(r"\\?\UNC\servidor\datos\ventas.XLSX"))
        .expect("Excel admitido");
    let network: serde_json::Value = serde_json::from_str(&network).expect("JSON válido");
    assert_eq!(
        network["connections"][0]["details"]["address"]["path"],
        r"\\servidor\datos\ventas.XLSX"
    );

    // Parquet keeps the column types, so Power BI needs no type detection.
    let parquet = power_bi_data_source(Path::new("ventas.parquet")).expect("Parquet admitido");
    let parquet: serde_json::Value = serde_json::from_str(&parquet).unwrap();
    assert_eq!(
        parquet["connections"][0]["details"]["address"]["path"],
        "ventas.parquet"
    );

    assert_eq!(
        power_bi_data_source(Path::new("ventas.json")).unwrap_err(),
        "Power BI se abre con exportaciones CSV, Excel o Parquet."
    );
}

#[test]
fn whole_numbers_in_scientific_or_decimal_notation_are_typed_as_integers() {
    // R writes 100000 as 1e+05; typed as a float, the whole column exported
    // as 55003.0.
    let frame = df!(
        "X1" => [Some("1"), Some("1e+05"), None, Some("55003.0")],
        "precio" => [Some("1.5"), Some("2"), Some("3"), None],
        "grande" => [Some("1"), Some("9007199254740993"), Some("2"), Some("3")],
    )
    .expect("frame de prueba");
    let names = ["X1", "precio", "grande"].map(str::to_owned);
    let (cast, typed) = cast_fully_numeric_columns(&frame, &names).expect("conversión");

    assert_eq!(typed, 3);
    assert_eq!(cast.column("X1").unwrap().dtype(), &DataType::Int64);
    assert_eq!(
        cast.column("X1")
            .unwrap()
            .i64()
            .unwrap()
            .iter()
            .collect::<Vec<_>>(),
        [Some(1), Some(100_000), None, Some(55_003)]
    );
    assert_eq!(cast.column("precio").unwrap().dtype(), &DataType::Float64);
    // Beyond 2^53 a float cannot hold the integer exactly; i64 parsing keeps it.
    assert_eq!(cast.column("grande").unwrap().dtype(), &DataType::Int64);
    assert_eq!(exact_integer(9_007_199_254_740_994.0), None);
    assert_eq!(exact_integer(-0.0), Some(0));
    assert_eq!(exact_integer(f64::NAN), None);

    let statistics = text_statistics(frame.column("X1").unwrap())
        .unwrap()
        .expect("columna de texto");
    assert_eq!(statistics.suggested_type, Some("integer"));
}

#[test]
fn detects_line_breaks_only_inside_quoted_csv_fields() {
    let directory = tempfile::tempdir().unwrap();
    let write = |name: &str, text: &str| {
        let path = directory.path().join(name);
        fs::write(&path, text).unwrap();
        path
    };
    let quoted = write("con-salto.csv", "id,nota\r\n1,\"linea uno\nlinea dos\"\r\n");
    let escaped = write(
        "comillas.csv",
        "id,nota\n1,\"dice \"\"hola\"\"\"\n2,sin comillas\n",
    );
    let plain = write("simple.csv", "id,nota\r\n1,uno\r\n2,dos\r\n");

    assert!(csv_has_quoted_line_breaks(&quoted).unwrap());
    assert!(!csv_has_quoted_line_breaks(&escaped).unwrap());
    assert!(!csv_has_quoted_line_breaks(&plain).unwrap());
}

#[test]
fn sin_dato_markers_do_not_hide_a_numeric_column_from_the_first_proposal() {
    // ALL2.csv: lat1, lon1, GDP hold numbers and "NA". The markers are
    // missing values (sentinelCount), not incompatible types, so the column is
    // suggested as a number and one plan converts markers and types it.
    let frame = df!(
        "lat1" => [Some("39.5"), Some("NA"), Some("NA"), Some("40.25"), Some("NA"), Some("41")],
        "nota" => [Some("a"), Some("NA"), Some("b"), Some("c"), Some("d"), Some("e")],
    )
    .expect("frame de prueba");

    let statistics = text_statistics(frame.column("lat1").unwrap())
        .unwrap()
        .expect("columna de texto");
    assert_eq!(statistics.sentinel_count, 3);
    assert_eq!(statistics.suggested_type, Some("decimal"));
    assert_eq!(statistics.invalid_type_count, Some(0));
    assert_eq!(statistics.type_match_percentage, Some(100.0));

    // The profile of a file read from disk counts the same way.
    let path = temporary_csv("lat1\n39.5\nNA\nNA\n40.25\nNA\n41\n");
    let size = fs::metadata(&path).unwrap().len();
    let profile = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size,
        6,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil desde disco");
    let lat1 = &profile.columns[0];
    assert_eq!(lat1.suggested_type.as_deref(), Some("decimal"));
    assert_eq!(lat1.invalid_type_count, Some(0));

    let cast = ["lat1".to_owned()];
    let plan = safe_corrected_plan_frame(
        &frame,
        false,
        false,
        true,
        false,
        false,
        None,
        Some(&cast),
        None,
        &[],
    )
    .expect("plan");
    assert_eq!(plan.typed_column_count, 1);
    assert_eq!(
        plan.frame.column("lat1").unwrap().dtype(),
        &DataType::Float64
    );
    assert_eq!(plan.frame.column("lat1").unwrap().null_count(), 3);
}

fn explore_frame() -> DataFrame {
    let dates = [
        "2025-01-05",
        "2025-01-20",
        "2025-02-03",
        "2025-02-14",
        "2025-03-01",
        "2025-03-09",
        "2025-04-11",
        "2025-05-02",
    ]
    .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap());
    df!(
        "id" => [1_i64, 2, 3, 4, 5, 6, 7, 8],
        "estado" => ["FL", "FL", "CA", "CA", "CA", "TX", "FL", "TX"],
        "tipo" => ["casa", "apto", "apto", "apto", "casa", "apto", "apto", "casa"],
        "habitaciones" => [1_i64, 2, 2, 3, 1, 2, 3, 2],
        "precio" => [100_i64, 200, 300, 400, 500, 600, 700, 800],
        "correo" => ["a@x.com", "b@x.com", "c@x.com", "d@x.com", "e@x.com", "f@x.com", "g@x.com", "h@x.com"],
        "fecha" => dates,
    )
    .expect("frame de prueba")
}

fn explore_values(column: &str, values: &[&str]) -> ExploreFilter {
    serde_json::from_value(serde_json::json!({ "column": column, "values": values }))
        .expect("filtro de valores")
}

#[test]
fn explore_panel_chooses_charts_from_the_profile_and_counts_every_row() {
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(frame.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();

    assert_eq!(value["rowCount"], 8);
    assert_eq!(value["totalRowCount"], 8);
    // Count, then the median of the first measure (the id is a key, not a measure).
    assert_eq!(value["kpis"][0]["kind"], "count");
    assert_eq!(value["kpis"][1]["kind"], "median");
    assert_eq!(value["kpis"][1]["column"], "precio");
    assert_eq!(value["kpis"][1]["value"], 450.0);
    // Text categories first, then small numeric ones; personal data never.
    let charts = value["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chart| chart["column"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(charts, ["estado", "tipo", "habitaciones"]);
    assert_eq!(
        value["categories"][0]["bars"][0],
        serde_json::json!({ "value": "CA", "count": 3 })
    );
    assert_eq!(value["histogram"]["column"], "precio");
    let histogram_total: u64 = value["histogram"]["bins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|bin| bin["count"].as_u64().unwrap())
        .sum();
    assert_eq!(histogram_total, 8);
    assert_eq!(value["trend"]["granularity"], "month");
    assert_eq!(
        value["trend"]["points"][0],
        serde_json::json!({ "period": "2025-01", "count": 2 })
    );
}

#[test]
fn explore_panel_leaves_identifiers_out_of_the_automatic_charts() {
    // The real app drew an identifier column; Personalizar still offers it.
    let rows = 40_i64;
    let numbered: Vec<i64> = (1..=rows + 3).filter(|row| row % 13 != 0).collect();
    let folio: Vec<String> = (0..rows)
        .map(|row| format!("F-{:03}", row.min(rows - 2)))
        .collect();
    let price: Vec<i64> = (0..rows).map(|row| 100 + row * row * 3).collect();
    let region: Vec<&str> = (0..rows)
        .map(|row| ["Norte", "Sur", "Este", "Oeste"][row as usize % 4])
        .collect();
    let zone: Vec<i64> = (0..rows).map(|row| row % 3 + 1).collect();
    let frame = df!(
        "numero" => numbered,
        "folio" => folio,
        "precio" => price,
        "region" => region,
        "zona" => zone,
    )
    .expect("frame de prueba");
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(frame.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();

    let names = |list: &serde_json::Value| {
        list.as_array()
            .unwrap()
            .iter()
            .map(|item| {
                item.as_str().map_or_else(
                    || item["column"].as_str().unwrap().to_owned(),
                    str::to_owned,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&value["categories"]), ["region", "zona"]);
    assert_eq!(value["histogram"]["column"], "precio");
    assert_eq!(value["kpis"][1]["column"], "precio");
    assert!(names(&value["options"]["measures"]).contains(&"numero".to_owned()));
}

#[test]
fn a_poisoned_lock_still_keeps_the_dropped_file_and_the_last_export() {
    // COD-12: the writers used `lock().ok()` and dropped the value.
    let state = std::sync::Arc::new(DatasetState::default());
    let poisoner = std::sync::Arc::clone(&state);
    let _ = std::thread::spawn(move || {
        let _drop = poisoner.pending_drop.lock().unwrap();
        let _export = poisoner.last_export_path.lock().unwrap();
        panic!("pánico de prueba con los locks tomados");
    })
    .join();
    assert!(state.pending_drop.is_poisoned() && state.last_export_path.is_poisoned());

    state.queue_dropped_path(PathBuf::from("arrastrado.csv"));
    state.remember_last_export(PathBuf::from("salida.csv"));
    assert_eq!(
        state.take_dropped_path().unwrap(),
        Some(PathBuf::from("arrastrado.csv"))
    );
    assert_eq!(state.last_export().unwrap(), PathBuf::from("salida.csv"));
}

#[test]
fn a_page_from_a_changed_source_says_so_instead_of_materializing() {
    // ARQ-07: the error was dropped and the whole file was loaded instead.
    let path = temporary_csv("id\n1\n2\n3\n");
    let state = DatasetState::default();
    *state.current.lock_recovering() = Some(source_backed_dataset_at(&path));
    let page = page_reader::dataset_page_from_state(&state, 0, 10, || false).unwrap();
    assert_eq!(page.rows.len(), 3);

    // Same size and date, one row instead of three: only the page read can
    // notice, and it used to fall back to loading the whole file.
    let modified = fs::metadata(&path).unwrap().modified().unwrap();
    fs::write(&path, "id\n123456").unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let error = page_reader::dataset_page_from_state(&state, 0, 10, || false).unwrap_err();
    assert_eq!(error, page_reader::SOURCE_CHANGED_DURING_PAGE);
    let current = state.current.lock_recovering();
    assert!(
        current.as_ref().unwrap().source_backed,
        "no se materializó la fuente"
    );
}

#[test]
fn a_source_backed_json_load_creates_one_history_folder() {
    // COD-18: `unwrap_or(HistoryManager::deferred()?)` created a second one.
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("datos.json");
    fs::write(
        &path,
        r#"[{"id":1,"nombre":"Ana"},{"id":2,"nombre":"Luis"}]"#,
    )
    .unwrap();
    let before = history::DEFERRED_HISTORIES_CREATED.with(std::cell::Cell::get);
    let (dataset, _) = load_source_backed_dataset_for_automation(&path, None, None)
        .expect("el JSON debe cargarse en disco");
    let created = history::DEFERRED_HISTORIES_CREATED.with(std::cell::Cell::get) - before;
    assert!(dataset.source_backed);
    assert_eq!(created, 1);
}

#[test]
fn explore_rejects_an_empty_or_unbounded_value_filter() {
    // FUN-77: `[]` used to mean «no filter», and the list had no limit.
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let many = (0..10_000)
        .map(|index| index.to_string())
        .collect::<Vec<_>>();
    let many = many.iter().map(String::as_str).collect::<Vec<_>>();
    for (filter, message) in [
        (explore_values("estado", &[]), "al menos un valor"),
        (explore_values("estado", &many), "como máximo 61 valores"),
    ] {
        let error = explore::explore_panel(
            frame.clone().lazy(),
            &profile,
            &[filter],
            &ExploreLayout::default(),
        )
        .expect_err("el filtro no es válido");
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn explore_whole_number_measures_get_whole_number_bins() {
    // TXT-06: years binned as 1925–1929.8 read as nonsense.
    let years = (1900_i64..=1999).chain(1900..=1949).collect::<Vec<_>>();
    let frame = df!["release_year" => years].unwrap();
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(frame.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    let histogram = &value["histogram"];
    assert_eq!(histogram["column"], "release_year");
    assert_eq!(histogram["integer"], true);
    let bins = histogram["bins"].as_array().unwrap();
    assert_eq!(bins.len(), 20);
    assert_eq!(
        (bins[0]["lower"].as_f64(), bins[0]["upper"].as_f64()),
        (Some(1900.0), Some(1905.0))
    );
    assert_eq!(bins[19]["upper"].as_f64(), Some(1999.0));
    assert!(bins
        .iter()
        .all(|bin| bin["lower"].as_f64().unwrap().fract() == 0.0));
    // 1900–1904 appears twice: in 1900..=1999 and in 1900..=1949.
    assert_eq!(bins[0]["count"], 10);
}

#[test]
fn explore_names_text_columns_that_could_draw_the_trend() {
    // UX-09: dates imported as text give no trend until they are interpreted.
    let frame = df![
        "fecha" => &["2025-01-05", "2025-02-07", "2025-02-09", "2025-03-01"],
        "estado" => &["A", "B", "A", "B"]
    ]
    .unwrap();
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(frame.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    assert!(value["trend"].is_null());
    assert_eq!(value["options"]["textDates"], serde_json::json!(["fecha"]));
}

#[test]
fn explore_counts_the_rows_a_measure_leaves_out() {
    // FUN-78: text that is 95 % numbers is a measure; the 5 % is announced.
    // 1..14 and 1..5 again (repeated, so not a key) plus one "x": 20 rows.
    let mut amounts = (1..=14)
        .chain(1..=5)
        .map(|value| Some(value.to_string()))
        .collect::<Vec<_>>();
    amounts.push(Some("x".to_owned()));
    let frame = df!["monto" => amounts].unwrap();
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(frame.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    assert_eq!(value["kpis"][1]["column"], "monto");
    assert_eq!(value["kpis"][1]["ignoredCount"], 1);
    assert_eq!(value["histogram"]["ignoredCount"], 1);
    let binned: u64 = value["histogram"]["bins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|bin| bin["count"].as_u64().unwrap())
        .sum();
    assert_eq!(binned, 19);
    assert!(value["kpis"][0].get("ignoredCount").is_none());
}

#[test]
fn explore_filters_cross_every_chart_except_their_own() {
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let filters = [explore_values("estado", &["FL"])];
    let panel = explore::explore_panel(frame.lazy(), &profile, &filters, &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();

    assert_eq!(value["rowCount"], 3);
    assert_eq!(value["kpis"][0]["value"], 3.0);
    // The state chart ignores its own filter so every state stays selectable.
    let states = value["categories"][0]["bars"].as_array().unwrap();
    assert_eq!(states.len(), 3);
    // The type chart only counts rows in FL: casa 1, apto 2.
    assert_eq!(
        value["categories"][1]["bars"],
        serde_json::json!([{ "value": "apto", "count": 2 }, { "value": "casa", "count": 1 }])
    );

    let range: ExploreFilter = serde_json::from_value(serde_json::json!({
        "column": "precio", "range": { "min": 450.0, "max": 800.0 }
    }))
    .unwrap();
    let panel = explore::explore_panel(
        explore_frame().lazy(),
        &profile,
        &[range],
        &ExploreLayout::default(),
    )
    .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    // 500 CA, 600 TX, 700 FL, 800 TX.
    assert_eq!(value["rowCount"], 4);
    assert_eq!(
        value["categories"][0]["bars"][0],
        serde_json::json!({ "value": "TX", "count": 2 })
    );
}

#[test]
fn explore_rejects_unknown_columns_and_ambiguous_filters() {
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let unknown = [explore_values("no_existe", &["x"])];
    assert_eq!(
        explore::explore_panel(
            frame.clone().lazy(),
            &profile,
            &unknown,
            &ExploreLayout::default()
        )
        .unwrap_err(),
        "La columna 'no_existe' no existe en el dataset."
    );
    let both: ExploreFilter = serde_json::from_value(serde_json::json!({
        "column": "precio", "values": ["1"], "range": { "min": 0.0, "max": 1.0 }
    }))
    .unwrap();
    assert_eq!(
        explore::explore_panel(frame.lazy(), &profile, &[both], &ExploreLayout::default())
            .unwrap_err(),
        "Cada filtro necesita valores o un rango, no ambos."
    );
}

#[test]
fn free_text_keeps_its_statistics_without_being_parsed_as_data() {
    // Long values skip marker, number and date parsing (ALL2.csv `description`),
    // yet they still count for length, mojibake and surrounding spaces.
    let long = "Amplio departamento con vista al parque, cocina equipada y dos baños completos.";
    let accented = "Señorial edificio de los años cuarenta con balcón, terraza y jardín común.";
    let broken =
        "Edificio con jard\u{c3}\u{ad}n comÃºn, balcÃ³n y terraza para toda la comunidad vecina.";
    let padded = format!("  {long} ");
    let values = [long, accented, broken, padded.as_str(), "NA", "12"];
    let frame = df!("description" => values).expect("frame de prueba");

    let statistics = text_statistics(frame.column("description").unwrap())
        .unwrap()
        .expect("columna de texto");
    assert_eq!(statistics.value_count, 6);
    assert_eq!(statistics.sentinel_count, 1);
    assert_eq!(statistics.encoding_issue_count, 1);
    assert_eq!(statistics.untrimmed_count, 1);
    assert_eq!(statistics.minimum_length, Some(2));
    assert_eq!(statistics.maximum_length, Some(padded.chars().count()));
    assert_eq!(statistics.suggested_type, None);
    assert!(statistics.date_inference.is_none());
    assert!(!is_missing_sentinel(long));
    assert!(is_missing_sentinel(" N/A "));

    // The profile read from disk describes the column the same way.
    let in_memory = profile_dataset_with_progress(
        &frame,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en memoria");
    let mut csv = String::from("description\n");
    for value in values {
        csv.push_str(&format!("\"{value}\"\n"));
    }
    let path = temporary_csv(&csv);
    let size = fs::metadata(&path).unwrap().len();
    let from_disk = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size,
        6,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil desde disco");
    assert_eq!(
        serde_json::to_value(&in_memory.columns[0]).unwrap(),
        serde_json::to_value(&from_disk.columns[0]).unwrap()
    );
}

#[test]
fn explore_layout_chooses_columns_and_expands_a_chart() {
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let layout: ExploreLayout = serde_json::from_value(serde_json::json!({
        "categories": ["tipo", "precio"],
        "measure": "habitaciones",
        "expanded": ["precio"],
    }))
    .unwrap();
    let panel =
        explore::explore_panel(frame.clone().lazy(), &profile, &[], &layout).expect("panel");
    let value = serde_json::to_value(&panel).unwrap();

    let charts = value["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chart| chart["column"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(charts, ["tipo", "precio"]);
    assert_eq!(value["kpis"][1]["column"], "habitaciones");
    assert_eq!(value["histogram"]["column"], "habitaciones");
    // The person may pick any short column; keys and personal data are not offered.
    assert_eq!(
        value["options"],
        serde_json::json!({
            "categories": ["estado", "tipo", "habitaciones", "precio"],
            "measures": ["habitaciones", "precio"],
            "dates": ["fecha"],
            "textDates": [],
        })
    );

    let personal: ExploreLayout =
        serde_json::from_value(serde_json::json!({ "categories": ["correo"] })).unwrap();
    assert_eq!(
        explore::explore_panel(frame.lazy(), &profile, &[], &personal).unwrap_err(),
        "La columna 'correo' no se puede usar en este gráfico."
    );

    // Twelve bars by default, every value once expanded.
    let many =
        df!("zona" => (0..40).map(|index| format!("z{:02}", index % 20)).collect::<Vec<_>>())
            .expect("frame de prueba");
    let profile = profile_dataset(&many).expect("perfil");
    let short = explore::explore_panel(
        many.clone().lazy(),
        &profile,
        &[],
        &ExploreLayout::default(),
    )
    .expect("panel");
    let short = serde_json::to_value(&short).unwrap();
    assert_eq!(short["categories"][0]["bars"].as_array().unwrap().len(), 12);
    assert_eq!(short["categories"][0]["otherCount"], 16);
    let expanded: ExploreLayout =
        serde_json::from_value(serde_json::json!({ "expanded": ["zona"] })).unwrap();
    let full = explore::explore_panel(many.lazy(), &profile, &[], &expanded).expect("panel");
    let full = serde_json::to_value(&full).unwrap();
    assert_eq!(full["categories"][0]["bars"].as_array().unwrap().len(), 20);
    assert_eq!(full["categories"][0]["otherCount"], 0);
}

#[test]
fn explore_filters_by_a_trend_period_and_skips_a_mirrored_column() {
    let frame = explore_frame();
    let profile = profile_dataset(&frame).expect("perfil");
    let period: ExploreFilter =
        serde_json::from_value(serde_json::json!({ "column": "fecha", "period": "2025-02" }))
            .unwrap();
    let panel = explore::explore_panel(
        frame.clone().lazy(),
        &profile,
        &[period],
        &ExploreLayout::default(),
    )
    .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    // February: one CA row and one more CA row.
    assert_eq!(value["rowCount"], 2);
    assert_eq!(
        value["categories"][0]["bars"],
        serde_json::json!([{ "value": "CA", "count": 2 }])
    );
    // The trend ignores its own filter so every period stays selectable.
    assert_eq!(value["trend"]["points"].as_array().unwrap().len(), 5);

    let invalid: ExploreFilter =
        serde_json::from_value(serde_json::json!({ "column": "fecha", "period": "2025-13" }))
            .unwrap();
    assert_eq!(
        explore::explore_panel(
            frame.lazy(),
            &profile,
            &[invalid],
            &ExploreLayout::default()
        )
        .unwrap_err(),
        "El periodo del filtro no es una fecha válida."
    );

    // `nombre` repeats `estado` value for value (ALL2.csv: state and NAME).
    let mirrored = df!(
        "estado" => ["FL", "FL", "CA", "CA", "TX", "TX"],
        "nombre" => ["Florida", "Florida", "California", "California", "Texas", "Texas"],
        "tipo" => ["casa", "apto", "casa", "casa", "apto", "loft"],
    )
    .expect("frame de prueba");
    let profile = profile_dataset(&mirrored).expect("perfil");
    let panel = explore::explore_panel(mirrored.lazy(), &profile, &[], &ExploreLayout::default())
        .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    let charts = value["categories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|chart| chart["column"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(charts, ["estado", "tipo"]);
}

#[test]
fn parquet_row_groups_shrink_for_wide_rows() {
    // Free text (ALL2.csv `description`): DuckDB reads a column chunk at once,
    // so a snapshot of wide rows must not pack 65 536 of them in one group.
    let narrow = df!("n" => (0..2_000_i64).collect::<Vec<_>>()).expect("frame de prueba");
    assert_eq!(parquet_row_group_rows(&narrow), HISTORY_SNAPSHOT_BATCH_ROWS);

    let text = "x".repeat(4_096);
    let wide = df!("nota" => vec![text.as_str(); 2_000]).expect("frame de prueba");
    let rows = parquet_row_group_rows(&wide);
    assert!((1_024..=8_192).contains(&rows), "filas por grupo: {rows}");
    assert_eq!(
        parquet_row_group_rows(&wide.slice(0, 0)),
        HISTORY_SNAPSHOT_BATCH_ROWS
    );

    // The snapshot DuckDB reads is split accordingly.
    let history = HistoryManager::new(&wide).expect("historial");
    let file = File::open(&history.entries[0].path).expect("snapshot");
    let groups = ParquetReader::new(file)
        .get_metadata()
        .expect("metadatos")
        .row_groups
        .len();
    assert_eq!(groups, 2_000_usize.div_ceil(rows));
}

/// FUN-02: every recipe engine rejects a year without four digits instead of
/// reading `01/02/25` as the year 0025, and keeps accepting four-digit years.
#[test]
fn recipe_dates_need_a_four_digit_year_in_every_engine() {
    let recipe = TransformRecipe {
        date_parses: vec![RecipeDateParse {
            column: "when".to_owned(),
            format: RecipeDateFormat::Dmy,
            target: RecipeDateTarget::Date,
        }],
        ..TransformRecipe::default()
    };
    for (contents, accepted) in [
        ("id,when\n1,01/02/25\n2,28/11/99\n", false),
        ("id,when\n1,01/02/025\n", false),
        ("id,when\n1,01/02/2025\n2,\n3,28/11/1999\n", true),
    ] {
        let path = temporary_csv(contents);
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let eager =
            apply_eager_recipe_to_frame(&source_frame, &recipe).map(|outcome| outcome.frame);
        let lazy = apply_lazy_recipe_to_frame(&source_frame, &recipe).map(|outcome| outcome.frame);
        let (schema, _, row_count) =
            source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse");
        let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "fechas.csv".to_owned(),
            file_size_bytes,
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().expect("el historial debe inicializarse"),
        };
        let source_backed = apply_recipe_to_dataset(&mut dataset, &recipe).map(|_| {
            read_parquet_frame(dataset.source_path.as_deref().expect("snapshot"))
                .expect("el snapshot debe leerse")
        });
        if accepted {
            let eager = eager.expect("eager acepta años de cuatro cifras");
            assert_eq!(
                eager
                    .column("when")
                    .unwrap()
                    .cast(&DataType::String)
                    .unwrap()
                    .str()
                    .unwrap()
                    .get(0),
                Some("2025-02-01")
            );
            assert!(lazy.expect("lazy acepta lo mismo").equals_missing(&eager));
            assert!(source_backed
                .expect("DuckDB acepta lo mismo")
                .equals_missing(&eager));
        } else {
            assert!(eager.unwrap_err().contains("fecha inválida"));
            assert!(lazy.unwrap_err().contains("cuatro cifras"));
            assert!(source_backed.unwrap_err().contains("cuatro cifras"));
        }
    }
}

/// DAT-02: the same CSV exports byte for byte the same to CSV and SQL through
/// the in-memory path and through the large-file (source-backed) path.
#[test]
fn large_file_exports_match_the_in_memory_path_value_for_value() {
    let contents = "id,flt,dt,ts,code,signo,formula\n\
                    1,1.50,2020-01-05,2019-10-01 00:00:00 UTC,00123,-5,=SUM(A1)\n\
                    2,1e5,2020-01-06,2019-10-02 10:30:00 UTC,01234,+34,@ana\n\
                    3,7.2500,,2019-10-03 00:00:00 UTC,12345,,texto\n";
    let source = temporary_csv(contents);
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let recipe = build_stored_recipe(TransformRecipe::default(), "Identidad".to_owned())
        .expect("la receta identidad es válida");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    for (format, extension) in [(ExportFormat::Csv, "csv"), (ExportFormat::Sql, "sql")] {
        let small = directory.path().join(format!("pequeno.{extension}"));
        let large = directory.path().join(format!("grande.{extension}"));
        export_frame_for_automation(&frame, &small, format).expect("ruta en memoria");
        let result =
            transform_source_backed_for_automation(&source, None, None, &recipe, &large, format)
                .expect("ruta de archivos grandes");
        assert!(!result.changed, "{extension}");
        let small = fs::read_to_string(&small).expect("salida pequeña");
        let large = fs::read_to_string(&large).expect("salida grande");
        assert_eq!(small, large, "{extension}");
        for kept in ["1.50", "1e5", "7.2500", "2020-01-05", " UTC", "00123"] {
            assert!(large.contains(kept), "{extension}: {kept}");
        }
    }
}

/// ARQ-01: a 5 KB workbook that declares `A1:XFD1048576` opens with the size
/// of its real cells, without reserving rows × declared width.
#[test]
fn inflated_workbook_dimension_does_not_reserve_the_declared_range() {
    let path = temporary_xlsx_with_worksheet(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="A1:XFD1048576"/><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>id</t></is></c><c r="B1" t="inlineStr"><is><t>nombre</t></is></c></row><row r="2"><c r="A2"><v>1</v></c><c r="B2" t="inlineStr"><is><t>Ana</t></is></c></row><row r="3"><c r="A3"><v>2</v></c><c r="B3" t="inlineStr"><is><t>Luis</t></is></c></row><row r="4"><c r="C4" s="1"/></row></sheetData></worksheet>"#,
    );
    let started = std::time::Instant::now();
    let (_, preview) = load_dataset_for_automation(
        &path,
        Some("dataset"),
        Some(SpreadsheetHeaderMode::FirstRow),
    )
    .expect("el libro debe abrirse");
    assert_eq!((preview.row_count, preview.column_count), (2, 2));
    let (_, preview) = load_source_backed_dataset_for_automation(
        &path,
        Some("dataset"),
        Some(SpreadsheetHeaderMode::FirstRow),
    )
    .expect("la ruta de archivos grandes también debe abrirlo");
    assert_eq!((preview.row_count, preview.column_count), (2, 2));
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

/// The declared `<dimension>` never drops a cell: other programs write it
/// short, starting late, or not at all.
#[test]
fn a_wrong_or_missing_workbook_dimension_does_not_drop_cells() {
    let cell = |reference: &str, value: &str| {
        format!(r#"<c r="{reference}" t="inlineStr"><is><t>{value}</t></is></c>"#)
    };
    let sheet = |dimension: &str, first_row: usize, columns: [&str; 3]| {
        let mut rows = String::new();
        for offset in 0..=300 {
            let row = first_row + offset;
            let cells = columns
                .iter()
                .enumerate()
                // The first record leaves its first column blank: the sheet
                // extends further left in a later row.
                .filter(|(column, _)| offset != 1 || *column > 0)
                .map(|(column, letter)| {
                    let value = if offset == 0 {
                        format!("campo_{column}")
                    } else {
                        format!("v{offset}_{column}")
                    };
                    cell(&format!("{letter}{row}"), &value)
                })
                .collect::<String>();
            rows.push_str(&format!(r#"<row r="{row}">{cells}</row>"#));
        }
        temporary_xlsx_with_worksheet(&format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">{dimension}<sheetData>{rows}</sheetData></worksheet>"#
        ))
    };
    for (dimension, first_row, columns) in [
        (r#"<dimension ref="A1:C301"/>"#, 1, ["A", "B", "C"]),
        (r#"<dimension ref="A1:C100"/>"#, 1, ["A", "B", "C"]),
        (r#"<dimension ref="A1:B301"/>"#, 1, ["A", "B", "C"]),
        (r#"<dimension ref="A1"/>"#, 1, ["A", "B", "C"]),
        ("", 1, ["A", "B", "C"]),
        (r#"<dimension ref="B2:C301"/>"#, 1, ["A", "B", "C"]),
        (r#"<dimension ref="D9:F20"/>"#, 3, ["B", "C", "D"]),
        (r#"<dimension ref="B3:D303"/>"#, 3, ["B", "C", "D"]),
        ("", 3, ["B", "C", "D"]),
    ] {
        let path = sheet(dimension, first_row, columns);
        let (loaded, preview) = load_dataset_for_automation(
            &path,
            Some("dataset"),
            Some(SpreadsheetHeaderMode::FirstRow),
        )
        .expect("el libro debe abrirse");
        assert_eq!(
            (preview.row_count, preview.column_count),
            (300, 3),
            "{dimension}"
        );
        assert_eq!(
            loaded.get_column_names(),
            ["campo_0", "campo_1", "campo_2"],
            "{dimension}"
        );
        // The range reader measures the real cells: it is the reference.
        let range = spreadsheet_io::load_spreadsheet_sheet_range(
            &path,
            "dataset",
            SpreadsheetHeaderMode::FirstRow,
            &|| false,
        )
        .expect("el rango debe leerse");
        assert!(loaded.equals_missing(&range), "{dimension}");
        let (_, preview) = load_source_backed_dataset_for_automation(
            &path,
            Some("dataset"),
            Some(SpreadsheetHeaderMode::FirstRow),
        )
        .expect("la ruta de archivos grandes también debe abrirlo");
        assert_eq!(
            (preview.row_count, preview.column_count),
            (300, 3),
            "{dimension}"
        );
        assert_eq!(
            spreadsheet_io::spreadsheet_title_row_count(
                &path,
                "dataset",
                SpreadsheetHeaderMode::FirstRow,
                || false,
            ),
            Ok(0),
            "{dimension}"
        );
    }
}

/// FUN-05 and FUN-13: the Polars and DuckDB engines of the SQL console give
/// the same answer, and column names with «join» or a comma are queryable.
#[test]
fn both_query_engines_agree_on_text_and_number_comparisons() {
    let mut csv = String::from("codigo,join_date,\"Apellido, Nombre\"\n");
    for (index, code) in [3, 7, 10, 25, 60, 100].iter().cycle().take(40).enumerate() {
        csv.push_str(&format!(
            "{code},2024-01-{:02},\"Pérez, Ana\"\n",
            index % 28 + 1
        ));
    }
    let path = temporary_csv(&csv);
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    assert_eq!(frame.column("codigo").unwrap().dtype(), &DataType::String);
    let count = |query: &str| -> (usize, usize) {
        let polars = execute_local_query(&frame, query).expect("Polars responde");
        let spec = prepare_duckdb_query(query, &frame, None).expect("DuckDB prepara");
        let duckdb = crate::duckdb_query::execute_duckdb_query(&frame, None, &spec, || false)
            .expect("DuckDB responde");
        assert_eq!(polars.rows, duckdb.rows, "{query}");
        (polars.row_count, duckdb.row_count)
    };
    let quoted = count("SELECT COUNT(*) AS n FROM dataset WHERE codigo > '5'");
    let unquoted = count("SELECT COUNT(*) AS n FROM dataset WHERE codigo > 5");
    assert_eq!(quoted, unquoted);
    let polars = execute_local_query(&frame, "SELECT COUNT(*) AS n FROM dataset WHERE codigo > 5")
        .expect("Polars responde");
    assert_eq!(polars.rows[0][0].as_deref(), Some("33"));
    count("SELECT join_date FROM dataset LIMIT 2");
    count("SELECT \"Apellido, Nombre\" FROM dataset LIMIT 2");
    let error = execute_local_query(
        &frame,
        "SELECT codigo FROM dataset WHERE codigo = 3 OR codigo = 7",
    )
    .expect_err("OR no existe");
    assert!(error.contains("OR"), "{error}");
}

/// DAT-08: a quoted empty cell (`""`) stays an empty text and an unquoted
/// one is a null, in the in-memory path and in the large-file path alike.
#[test]
fn empty_and_missing_cells_keep_the_same_meaning_in_both_paths() {
    let source = temporary_csv("id,txt\n1,\"\"\n2,\n3,x\n");
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let recipe = build_stored_recipe(TransformRecipe::default(), "Identidad".to_owned())
        .expect("la receta identidad es válida");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let small = directory.path().join("pequeno.parquet");
    let large = directory.path().join("grande.parquet");
    export_frame_for_automation(&frame, &small, ExportFormat::Parquet).expect("ruta en memoria");
    transform_source_backed_for_automation(
        &source,
        None,
        None,
        &recipe,
        &large,
        ExportFormat::Parquet,
    )
    .expect("ruta de archivos grandes");
    let small = read_parquet_frame(&small).expect("salida pequeña");
    let large = read_parquet_frame(&large).expect("salida grande");
    let text = |frame: &DataFrame| {
        frame
            .column("txt")
            .unwrap()
            .str()
            .unwrap()
            .iter()
            .map(|value| value.map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(text(&small), text(&large));
    assert_eq!(
        text(&small),
        vec![Some(String::new()), None, Some("x".to_owned())]
    );
}

/// REN-05: paging a DuckDB query over an in-memory dataset writes its Parquet
/// copy once, and a change of the dataset writes a new one.
#[test]
fn query_frame_snapshot_is_written_once_per_dataset_version() {
    let path = temporary_csv("id,name\n1,A\n2,B\n");
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let mut dataset = loaded_dataset(path.path_buf(), frame.clone());
    let cache = Mutex::new(None);
    let first = query_frame_snapshot_path(&cache, &dataset).expect("primera copia");
    let modified = fs::metadata(&first).unwrap().modified().unwrap();
    let second = query_frame_snapshot_path(&cache, &dataset).expect("segunda página");
    assert_eq!(first, second);
    assert_eq!(fs::metadata(&second).unwrap().modified().unwrap(), modified);

    dataset.frame = frame.head(Some(1));
    dataset.history.touch();
    let third = query_frame_snapshot_path(&cache, &dataset).expect("nueva versión");
    assert_ne!(first, third);
    assert!(!first.exists());
    assert_eq!(read_parquet_frame(&third).unwrap().height(), 1);
    drop(cache);
}

/// FUN-06: for every histogram bar, its count is the row count after
/// filtering by it, also for values on a bin's upper edge.
#[test]
fn every_histogram_bar_matches_the_rows_its_filter_keeps() {
    let mut values = (0..=100_i64).collect::<Vec<_>>();
    values.push(0);
    let frame = df!("valor" => values, "grupo" => vec!["a"; 102]).expect("frame");
    let profile = profile_dataset(&frame).expect("perfil");
    let panel = explore::explore_panel(
        frame.clone().lazy(),
        &profile,
        &[],
        &ExploreLayout::default(),
    )
    .expect("panel");
    let value = serde_json::to_value(&panel).unwrap();
    let bins = value["histogram"]["bins"]
        .as_array()
        .expect("histograma")
        .clone();
    assert!(bins.len() > 1);
    for (index, bin) in bins.iter().enumerate() {
        let filter: ExploreFilter = serde_json::from_value(serde_json::json!({
            "column": "valor",
            "range": {
                "min": bin["lower"],
                "max": bin["upper"],
                "exclusiveMax": index + 1 < bins.len(),
            }
        }))
        .unwrap();
        let filtered = explore::explore_panel(
            frame.clone().lazy(),
            &profile,
            &[filter],
            &ExploreLayout::default(),
        )
        .expect("panel filtrado");
        let filtered = serde_json::to_value(&filtered).unwrap();
        assert_eq!(filtered["rowCount"], bin["count"], "tramo {index}: {bin}");
    }
}

/// FUN-07 and SEG-01: numbers, phones and the lone «-» leave the CSV as they
/// came, formulas get an apostrophe also in the header, in both export paths.
#[test]
fn csv_formula_protection_keeps_data_and_covers_headers_in_both_paths() {
    let source = temporary_csv(concat!(
        "id,=1+1,valor\n",
        "1,-5,\"-1.234,56\"\n",
        "2,+34 600 000 000,-\n",
        "3,@ana,=SUM(A1)\n",
        "4,\"-1,234.5\",+1-800-555\n",
    ));
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let recipe = build_stored_recipe(TransformRecipe::default(), "Identidad".to_owned())
        .expect("receta identidad");
    let (frame, _) = load_csv(&source).expect("el CSV debe cargar");
    let small = directory.path().join("pequeno.csv");
    let large = directory.path().join("grande.csv");
    export_frame_for_automation(&frame, &small, ExportFormat::Csv).expect("ruta en memoria");
    transform_source_backed_for_automation(&source, None, None, &recipe, &large, ExportFormat::Csv)
        .expect("ruta de archivos grandes");
    let small = fs::read_to_string(small).unwrap();
    let large = fs::read_to_string(large).unwrap();
    assert_eq!(small, large);
    assert!(small.starts_with("id,'=1+1,valor\n"), "{small}");
    for kept in ["1,-5,\"-1.234,56\"", "2,+34 600 000 000,-", "\"-1,234.5\""] {
        assert!(small.contains(kept), "{kept}: {small}");
    }
    for protected in ["'@ana", "'=SUM(A1)", "'+1-800-555"] {
        assert!(small.contains(protected), "{protected}: {small}");
    }
}

/// FUN-15: a repeated header never takes the name of another header.
#[test]
fn repeated_workbook_headers_get_names_no_other_header_has() {
    let names = spreadsheet_io::unique_spreadsheet_headers(
        ["a", "a", "a_2", "", "a"].map(str::to_owned).to_vec(),
    );
    assert_eq!(names, ["a", "a_3", "a_2", "column_4", "a_4"]);
}

/// FUN-29: an integer above 2^53 reaches Excel as text, with every digit.
#[test]
fn excel_export_keeps_every_digit_of_large_integers() {
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let destination = directory.path().join("ids.xlsx");
    let frame = df!("id" => [9_007_199_254_740_993_i64, 12]).expect("frame");
    export_frame_for_automation(&frame, &destination, ExportFormat::Excel).expect("Excel");
    let mut workbook = open_workbook_auto(&destination).expect("el libro se abre");
    let range = workbook.worksheet_range("dataset").expect("hoja");
    assert_eq!(
        range.get((1, 0)),
        Some(&Data::String("9007199254740993".to_owned()))
    );
    assert_eq!(
        range.get((2, 0)).map(ToString::to_string).as_deref(),
        Some("12")
    );
}

/// FUN-31: a date in a column mixed with text keeps its date as text.
#[test]
fn workbook_dates_mixed_with_text_keep_their_date() {
    let date = Data::DateTime(calamine::ExcelDateTime::new(
        45121.5,
        calamine::ExcelDateTimeType::DateTime,
        false,
    ));
    let text = Data::String("N/D".to_owned());
    let column =
        spreadsheet_io::spreadsheet_cells_to_column("fecha", &[&date, &text], None, &|| false)
            .expect("columna");
    let values = column
        .str()
        .unwrap()
        .iter()
        .map(|v| v.map(str::to_owned))
        .collect::<Vec<_>>();
    assert_eq!(
        values,
        [
            Some("2023-07-14 12:00:00".to_owned()),
            Some("N/D".to_owned())
        ]
    );
}

/// SEG-02: the hash of a value is not its bare SHA-256, and two exports use
/// different salts.
#[test]
fn privacy_hashes_use_a_new_salt_in_every_export() {
    let frame = df!("email" => ["ana@example.com"], "city" => ["Santiago"]).expect("frame");
    let hash = |frame: &DataFrame| {
        let (hashed, _) = privacy_safe_frame(frame, PrivacyMode::Hash).expect("hash");
        hashed
            .column("email")
            .unwrap()
            .str()
            .unwrap()
            .get(0)
            .unwrap()
            .to_owned()
    };
    let first = hash(&frame);
    let second = hash(&frame);
    assert_ne!(first, second);
    assert_ne!(first, hex::encode(Sha256::digest(b"ana@example.com")));
    assert_eq!(first.len(), 64);
}

/// ARQ-05: entries that can pass 4 GiB are written as ZIP64, small ones not.
#[test]
fn zip_entries_that_can_pass_four_gigabytes_use_zip64() {
    let directory = tempfile::tempdir().expect("carpeta temporal");
    for (bytes, zip64) in [(1024_u64, false), (5 * 1024 * 1024 * 1024, true)] {
        let path = directory.path().join(format!("{bytes}.zip"));
        let mut archive = ::zip::ZipWriter::new(File::create(&path).unwrap());
        archive
            .start_file("dataset.csv", export_io::zip_entry_options(bytes))
            .unwrap();
        archive.write_all(b"a\n1\n").unwrap();
        archive.finish().unwrap();
        // The ZIP64 extra field: header id 0x0001 and 16 bytes of sizes.
        let raw = fs::read(&path).unwrap();
        let extra = raw.windows(4).any(|bytes| bytes == [1, 0, 16, 0]);
        let mut reader = ZipArchive::new(File::open(&path).unwrap()).unwrap();
        assert_eq!(reader.by_index(0).unwrap().size(), 4);
        assert_eq!(extra, zip64, "{bytes}");
    }
}

/// QA-14: the large-file export keeps leading zeros, refuses to write over
/// its own source and protects formulas in CSV.
#[test]
fn source_backed_exports_keep_zeros_refuse_the_source_and_protect_formulas() {
    let source = temporary_csv("codigo,nota\n00123,=1+1\n01234,ok\n");
    let original = fs::read(&source).unwrap();
    let size = original.len() as u64;
    let directory = tempfile::tempdir().expect("carpeta temporal");

    let csv = directory.path().join("salida.csv");
    export_source_backed_csv_atomic(
        &source,
        size,
        test_source_format(&source),
        &csv,
        |_, _| {},
        || false,
    )
    .expect("CSV");
    let text = fs::read_to_string(&csv).unwrap();
    assert!(text.contains("00123,'=1+1"), "{text}");
    assert!(text.contains("01234,ok"), "{text}");

    let sql = directory.path().join("salida.sql");
    export_source_backed_sql_atomic(
        &source,
        size,
        test_source_format(&source),
        &sql,
        |_, _| {},
        || false,
    )
    .expect("SQL");
    let script = fs::read_to_string(&sql).unwrap();
    assert!(
        script.contains("'00123'") && script.contains("'=1+1'"),
        "{script}"
    );

    let error = export_source_backed_csv_atomic(
        &source,
        size,
        test_source_format(&source),
        &source,
        |_, _| {},
        || false,
    )
    .expect_err("el origen no se sobrescribe");
    assert!(error.contains("archivo de origen"), "{error}");
    assert_eq!(fs::read(&source).unwrap(), original);
}

/// FUN-08: one pass removes every variant of a near-duplicate group, also
/// when a variant repeats exactly, in both engines.
#[test]
fn one_near_duplicate_pass_leaves_no_near_duplicate_behind() {
    let path = temporary_csv(
        "nombre,ciudad\nJuan Perez,Santiago\nJuan Pérez ,Santiago\nJuan Pérez ,Santiago\nAna,La Vega\nLuis,Moca\n",
    );
    let (frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (cleaned, removed) = remove_near_duplicate_rows(&frame).expect("eager");
    assert_eq!(removed, 2);
    assert_eq!(cleaned.height(), 3);
    assert_eq!(
        profile_dataset(&cleaned).unwrap().near_duplicate_row_count,
        0
    );

    let (schema, _, row_count) = source_backed_load(&path, "csv", || false).expect("fuente");
    let file_size_bytes = fs::metadata(&path).unwrap().len();
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "parecidos.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().unwrap(),
    };
    let mutation = remove_near_duplicates_source_backed(&mut dataset)
        .expect("source-backed")
        .expect("compatible");
    assert_eq!(mutation.affected_row_count, 2);
    let output = read_parquet_frame(dataset.source_path.as_deref().unwrap()).unwrap();
    assert!(output.equals_missing(&cleaned));
}

/// FUN-16: capping keeps an integer column integer, and imputing a column of
/// large integers only fills its empty cells.
#[test]
fn outlier_cap_and_imputation_keep_integer_columns_exact() {
    let frame = df!("cantidad" => [1_i64, 2, 2, 3, 3, 4, 100]).expect("frame");
    let (capped, _, changed, _) = apply_outlier_mode(&frame, OutlierMode::Cap).expect("cap");
    assert_eq!(changed, 1);
    assert_eq!(capped.column("cantidad").unwrap().dtype(), &DataType::Int64);
    let values = capped.column("cantidad").unwrap().i64().unwrap();
    assert!(
        values.iter().flatten().all(|value| value <= 6),
        "{values:?}"
    );

    let big = 9_007_199_254_740_993_i64;
    let frame = df!("saldo" => [Some(big), None, Some(big + 2), Some(big + 4)]).expect("frame");
    let (imputed, _, changed, _, _) =
        impute_missing_values_in_columns(&frame, None).expect("imputar");
    assert_eq!(changed, 1);
    let values = imputed.column("saldo").unwrap().i64().unwrap();
    assert_eq!(values.get(0), Some(big));
    assert_eq!(values.get(1), Some(big + 2));
    assert_eq!(values.get(3), Some(big + 4));
}

/// REN-03: checking per-column decisions for many conflicts is linear.
#[test]
fn conflict_decision_check_is_linear_in_the_number_of_conflicts() {
    let conflicts = (0..20_000)
        .map(|index| comparison_engine::KeyConflictRows {
            current_row_index: index,
            compared_row_index: index,
            conflict: DatasetConflict {
                key: vec![Some(index.to_string())],
                cells: ["a", "b", "c"]
                    .iter()
                    .map(|column| DatasetConflictCell {
                        column: (*column).to_owned(),
                        current: Some("1".to_owned()),
                        compared: Some("2".to_owned()),
                    })
                    .collect(),
            },
        })
        .collect::<Vec<_>>();
    let decisions = (0..conflicts.len())
        .flat_map(|conflict_index| {
            ["a", "b", "c"].map(|column| ConflictResolution::UseSource {
                conflict_index,
                source: ConflictSource::Compared,
                column: Some(column.to_owned()),
            })
        })
        .collect::<Vec<_>>();
    let started = std::time::Instant::now();
    let choices = validate_conflict_decisions_with_cancel(&conflicts, &decisions, &|| false)
        .expect("decisiones válidas");
    assert_eq!(choices.len(), 60_000);
    assert!(
        started.elapsed() < std::time::Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

/// LIM-01: every Prepare operation that exists twice gives the same frame and
/// the same counts through the in-memory path and the large-file path.
#[test]
fn every_prepare_operation_matches_between_both_paths() {
    let frame = df!(
        "nombre" => [Some(" Ana "), Some("Ana"), Some("N/A"), Some("José"), Some("Jose "), None, Some("Luis"), Some("Marta"), Some("Ã©xito"), Some("がっこう"), Some(" Ana "), None],
        "importe" => [Some("10"), Some("20"), Some("30"), Some("n/d"), Some("40"), Some("50"), Some("60"), Some("70"), Some("80"), Some("9999"), Some("10"), None],
        "fecha" => [Some("2024-01-01"), Some("2024-01-02"), Some("2024-01-03"), Some("2024-01-04"), None, Some("2024-01-06"), Some("2024-01-07"), Some("2024-01-08"), Some("2024-01-09"), Some("2024-01-10"), Some("2024-01-01"), None],
        "activo" => [Some("sí"), Some("no"), Some("yes"), Some("no"), Some("true"), Some("false"), Some("sí"), Some("no"), Some("sí"), Some("no"), Some("sí"), None],
        "cantidad" => [Some(1_i64), Some(2), Some(2), Some(3), Some(3), Some(4), Some(100), None, Some(2), Some(3), Some(1), None],
        "precio" => [Some(1.5_f64), Some(2.5), None, Some(3.5), Some(4.5), Some(5.5), Some(6.5), Some(7.5), Some(1000.0), Some(2.0), Some(1.5), None],
        "ciudad" => [Some("Santiago"), None, Some("Santiago"), Some("Moca"), None, Some("Santiago"), Some("Moca"), Some("La Vega"), Some("Santiago"), Some("Moca"), Some("Santiago"), None],
    )
    .expect("frame");
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let source = directory.path().join("fuente.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&source).unwrap())
        .finish(&mut written)
        .unwrap();

    type Eager = fn(&DataFrame) -> (DataFrame, usize, usize);
    type Large = fn(&mut LoadedDataset) -> (usize, usize);
    let cases: Vec<(&str, Eager, Large)> = vec![
        (
            "recortar espacios",
            |frame| {
                let (frame, rows, cells, _) =
                    clean_text_columns(frame, None, TextCleaningMode::Trim).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_text_cleaning(dataset, None, TextCleaningMode::Trim)
                    .unwrap()
                    .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "normalizar texto",
            |frame| {
                let mode = TextCleaningMode::Normalize {
                    remove_accents: true,
                };
                let (frame, rows, cells, _) = clean_text_columns(frame, None, mode).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let mode = TextCleaningMode::Normalize {
                    remove_accents: true,
                };
                let result = source_backed_text_cleaning(dataset, None, mode)
                    .unwrap()
                    .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "marcadores sin dato",
            |frame| {
                let (frame, rows, cells, _) =
                    clean_text_columns(frame, None, TextCleaningMode::Sentinels).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result =
                    source_backed_text_cleaning(dataset, None, TextCleaningMode::Sentinels)
                        .unwrap()
                        .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "booleanos",
            |frame| {
                let (frame, rows, cells, _) =
                    clean_text_columns(frame, None, TextCleaningMode::Booleans).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_text_cleaning(dataset, None, TextCleaningMode::Booleans)
                    .unwrap()
                    .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "codificación",
            |frame| {
                let (frame, rows, cells, _) =
                    clean_text_columns(frame, None, TextCleaningMode::FixEncoding).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result =
                    source_backed_text_cleaning(dataset, None, TextCleaningMode::FixEncoding)
                        .unwrap()
                        .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "números detectados",
            |frame| {
                let (frame, rows, cells, _) = cast_inferred_numeric_columns(frame).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_numeric_cast(dataset).unwrap().unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "fechas detectadas",
            |frame| {
                let (frame, rows, cells, _) = parse_inferred_date_columns(frame).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_date_parsing(dataset).unwrap().unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "imputación numérica",
            |frame| {
                let (frame, rows, cells, _) = impute_missing_values_in_frame(frame).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_imputation(dataset, false).unwrap().unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "imputación categórica",
            |frame| {
                let (frame, rows, cells, _) =
                    impute_categorical_values_in_frame(frame, &HashSet::new()).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_imputation(dataset, true).unwrap().unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "limitar outliers",
            |frame| {
                let (frame, rows, cells, _) = apply_outlier_mode(frame, OutlierMode::Cap).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_direct_outlier(dataset, OutlierAction::Cap, "Limitar")
                    .unwrap()
                    .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "eliminar outliers",
            |frame| {
                let (frame, rows, cells, _) = apply_outlier_mode(frame, OutlierMode::Drop).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result = source_backed_direct_outlier(dataset, OutlierAction::Drop, "Eliminar")
                    .unwrap()
                    .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "imputar outliers",
            |frame| {
                let (frame, rows, cells, _) = impute_outlier_values_in_frame(frame).unwrap();
                (frame, rows, cells)
            },
            |dataset| {
                let result =
                    source_backed_direct_outlier(dataset, OutlierAction::Impute, "Imputar")
                        .unwrap()
                        .unwrap();
                (result.affected_row_count, result.changed_cell_count)
            },
        ),
        (
            "filas vacías",
            |frame| {
                let (frame, rows) = remove_empty_rows_from_frame(frame).unwrap();
                (frame, rows, 0)
            },
            |dataset| {
                let mutation = remove_empty_rows_source_backed(dataset).unwrap().unwrap();
                (mutation.affected_row_count, 0)
            },
        ),
        (
            "duplicados exactos",
            |frame| {
                let (frame, rows) = remove_duplicate_rows(frame).unwrap();
                (frame, rows, 0)
            },
            |dataset| {
                let mutation = remove_duplicates_source_backed(dataset).unwrap().unwrap();
                (mutation.affected_row_count, 0)
            },
        ),
        (
            "duplicados parecidos",
            |frame| {
                let (frame, rows) = remove_near_duplicate_rows(frame).unwrap();
                (frame, rows, 0)
            },
            |dataset| {
                let mutation = remove_near_duplicates_source_backed(dataset)
                    .unwrap()
                    .unwrap();
                (mutation.affected_row_count, 0)
            },
        ),
    ];
    let mut differences = Vec::new();
    for (name, eager, large) in cases {
        let (expected, expected_rows, expected_cells) = eager(&frame);
        let (schema, _, row_count) =
            source_backed_load(&source, "parquet", || false).expect("fuente");
        let mut dataset = LoadedDataset {
            source_path: Some(source.clone()),
            file_name: "fuente.parquet".to_owned(),
            file_size_bytes: fs::metadata(&source).unwrap().len(),
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().unwrap(),
        };
        let (rows, cells) = large(&mut dataset);
        let output_path = dataset.source_path.clone().unwrap();
        let output = read_parquet_frame(&output_path).expect("salida");
        if !output.equals_missing(&expected) {
            differences.push(format!("{name}: datos\n{expected}\n{output}"));
        }
        if (rows, cells) != (expected_rows, expected_cells) {
            differences.push(format!(
                "{name}: cifras en memoria {expected_rows}/{expected_cells}, archivos grandes {rows}/{cells}"
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n\n"));
}

/// PROD-02: a delimited file can be read again with the separator and the
/// encoding the person chooses; quoted fields keep their separators, quotes
/// and line breaks.
#[test]
fn reinterpreting_a_selection_rewrites_separator_and_encoding() {
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let rewrite = |bytes: &[u8], encoding: SourceTextEncoding, delimiter: Option<char>| {
        let source = directory.path().join("origen.txt");
        let destination = directory.path().join("copia.csv");
        fs::write(&source, bytes).unwrap();
        reinterpret_delimited_file(&source, &destination, encoding, delimiter, &|| false)
            .map(|_| fs::read_to_string(&destination).unwrap())
    };

    let piped = "id|nombre|nota\r\n1|Pérez, Ana|\"dijo \"\"hola\"\"\"\r\n2|Luis|\"dos\nlíneas|y barra\"\r\n";
    assert_eq!(
        rewrite(piped.as_bytes(), SourceTextEncoding::Utf8, Some('|')).unwrap(),
        "id,nombre,nota\n1,\"Pérez, Ana\",\"dijo \"\"hola\"\"\"\n2,Luis,\"dos\nlíneas|y barra\"\n"
    );

    let semicolons = "a;b\n1,5;2\n";
    assert_eq!(
        rewrite(semicolons.as_bytes(), SourceTextEncoding::Utf8, Some(';')).unwrap(),
        "a,b\n\"1,5\",2\n"
    );

    let mut utf16 = vec![0xFF, 0xFE];
    for unit in "año,valor\n2024,ñ\n".encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    assert_eq!(
        rewrite(&utf16, SourceTextEncoding::Utf16le, None).unwrap(),
        "año,valor\n2024,ñ\n"
    );
    assert_eq!(
        rewrite(b"a,b\n\xe9,1\n", SourceTextEncoding::Windows1252, None).unwrap(),
        "a,b\né,1\n"
    );
    let error = rewrite(b"a,b\n\xe9,1\n", SourceTextEncoding::Utf8, None).unwrap_err();
    assert!(error.contains("no es UTF-8"), "{error}");
}

/// A recipe dataset backed by `csv` on disk, as the large-file path sees it.
fn source_backed_csv_dataset(csv: &str) -> (TempFixture, DataFrame, LoadedDataset) {
    let path = temporary_csv(csv);
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let file_size_bytes = fs::metadata(&path).expect("la fuente debe existir").len();
    let dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "dataset.csv".to_owned(),
        file_size_bytes,
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    (path, source_frame, dataset)
}

/// FUN-14: the calculated column cannot take the name a rename gives to
/// another column, whatever the path, and nothing is written.
#[test]
fn calculated_column_named_like_a_renamed_column_fails_in_every_path() {
    let (path, frame, mut dataset) = source_backed_csv_dataset("id,a\n1,x\n2,y\n");
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "a".to_owned(),
            to: "total".to_owned(),
        }],
        calculated_column: Some(CalculatedColumnRecipe {
            name: "total".to_owned(),
            source: "id".to_owned(),
            operation: CalculatedOperation::Add,
            operand: Some(CalculatedOperand {
                kind: CalculatedOperandKind::Literal,
                value: "1".to_owned(),
            }),
        }),
        ..TransformRecipe::default()
    };
    let expected = "La columna calculada 'total' ya existe.";

    assert!(lazy_recipe_supported(&frame, &recipe));
    let lazy = apply_recipe_to_frame(&frame, &recipe).expect_err("lazy debe rechazarla");
    assert_eq!(lazy, expected);
    let eager = apply_eager_recipe_to_frame(&frame, &recipe).expect_err("eager debe rechazarla");
    assert_eq!(eager, expected);
    let large =
        apply_recipe_to_dataset(&mut dataset, &recipe).expect_err("source-backed debe rechazarla");
    assert!(large.contains(expected), "{large}");
    assert_eq!(dataset.source_path.as_deref(), Some(path.as_path()));
}

/// FUN-17: «filas filtradas» does not include the outlier rows, which are
/// reported apart, in the three paths.
#[test]
fn removed_row_count_leaves_out_dropped_outliers_in_every_path() {
    let recipe = TransformRecipe {
        outlier_treatments: vec![OutlierTreatment {
            column: "value".into(),
            action: OutlierAction::Drop,
        }],
        ..Default::default()
    };
    let numbers = df!("value" => [Some(1_i64), Some(2), Some(3), Some(4), Some(100), None])
        .expect("columna numérica");
    assert!(lazy_recipe_supported(&numbers, &recipe));
    let lazy = apply_recipe_to_frame(&numbers, &recipe).expect("lazy");
    assert_eq!(
        (lazy.removed_row_count, lazy.outlier_removed_row_count),
        (0, 1),
        "lazy"
    );
    let eager = apply_eager_recipe_to_frame(&numbers, &recipe).expect("eager");
    assert_eq!(
        (eager.removed_row_count, eager.outlier_removed_row_count),
        (0, 1),
        "eager"
    );
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let path = directory.path().join("fuente.parquet");
    let mut written = numbers.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    let (schema, _, row_count) =
        source_backed_load(&path, "parquet", || false).expect("la fuente debe inspeccionarse");
    let mut dataset = LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "fuente.parquet".to_owned(),
        file_size_bytes: fs::metadata(&path).unwrap().len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    };
    let large = apply_recipe_to_dataset(&mut dataset, &recipe).expect("source-backed");
    assert_eq!(
        (large.removed_row_count, large.outlier_removed_row_count),
        (0, 1),
        "source-backed"
    );
}

/// FUN-32: the lazy and the eager recipe paths agree on boundary inputs:
/// the same frame, or the same error, for each case.
#[test]
fn lazy_and_eager_recipes_agree_on_boundary_inputs() {
    let cases: Vec<(&str, DataFrame, TransformRecipe)> = vec![
        (
            "ISO sin ceros a la izquierda",
            df!("alta" => [Some("2024-1-2"), Some("2024-01-03"), None]).unwrap(),
            TransformRecipe {
                date_parses: vec![RecipeDateParse {
                    column: "alta".to_owned(),
                    format: RecipeDateFormat::Iso8601,
                    target: RecipeDateTarget::Date,
                }],
                ..TransformRecipe::default()
            },
        ),
        (
            "ISO con t minúscula y Z",
            df!("alta" => [Some("2024-01-02t10:00:00z"), Some("2024-01-03T11:30:00Z")]).unwrap(),
            TransformRecipe {
                date_parses: vec![RecipeDateParse {
                    column: "alta".to_owned(),
                    format: RecipeDateFormat::Iso8601,
                    target: RecipeDateTarget::Datetime,
                }],
                ..TransformRecipe::default()
            },
        ),
        (
            "entero con espacios",
            df!("cantidad" => [Some(" 12"), Some("7 "), None]).unwrap(),
            TransformRecipe {
                casts: vec![RecipeCast {
                    column: "cantidad".to_owned(),
                    target: RecipeCastTarget::Integer,
                    decimal_separator: None,
                }],
                ..TransformRecipe::default()
            },
        ),
        (
            "booleano con espacios y mayúsculas",
            df!("activo" => [Some(" True"), Some("false "), None]).unwrap(),
            TransformRecipe {
                casts: vec![RecipeCast {
                    column: "activo".to_owned(),
                    target: RecipeCastTarget::Boolean,
                    decimal_separator: None,
                }],
                ..TransformRecipe::default()
            },
        ),
        (
            "decimal con espacios",
            df!("precio" => [Some(" 1.5"), Some("2 ")]).unwrap(),
            TransformRecipe {
                casts: vec![RecipeCast {
                    column: "precio".to_owned(),
                    target: RecipeCastTarget::Decimal,
                    decimal_separator: None,
                }],
                ..TransformRecipe::default()
            },
        ),
        (
            "cálculo sobre texto numérico con espacios",
            df!("precio" => [Some(" 1.5"), Some("2 ")]).unwrap(),
            TransformRecipe {
                calculated_column: Some(CalculatedColumnRecipe {
                    name: "doble".to_owned(),
                    source: "precio".to_owned(),
                    operation: CalculatedOperation::Multiply,
                    operand: Some(CalculatedOperand {
                        kind: CalculatedOperandKind::Literal,
                        value: "2".to_owned(),
                    }),
                }),
                ..TransformRecipe::default()
            },
        ),
    ];
    for (name, frame, recipe) in cases {
        let lazy_supported = lazy_recipe_supported(&frame, &recipe);
        let lazy = apply_recipe_to_frame(&frame, &recipe);
        let eager = apply_eager_recipe_to_frame(&frame, &recipe);
        match (lazy, eager) {
            (Ok(lazy), Ok(eager)) => assert!(
                lazy.frame.equals_missing(&eager.frame),
                "{name} (lazy: {lazy_supported})\nlazy: {:?}\neager: {:?}",
                lazy.frame,
                eager.frame
            ),
            (Err(lazy), Err(eager)) => assert_eq!(lazy, eager, "{name}"),
            (lazy, eager) => panic!(
                "{name} (lazy: {lazy_supported}): lazy {:?} / eager {:?}",
                lazy.map(|outcome| outcome.frame),
                eager.map(|outcome| outcome.frame)
            ),
        }
    }
}

/// A large-file dataset over `frame` written as Parquet in `directory`.
fn source_backed_parquet_dataset(directory: &Path, frame: &DataFrame) -> LoadedDataset {
    let path = directory.join("fuente.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    let (schema, _, row_count) =
        source_backed_load(&path, "parquet", || false).expect("la fuente debe inspeccionarse");
    LoadedDataset {
        source_path: Some(path.clone()),
        file_name: "fuente.parquet".to_owned(),
        file_size_bytes: fs::metadata(&path).unwrap().len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial diferido debe inicializarse"),
    }
}

/// FUN-33 and FUN-34: the in-memory path and the large-file path give the
/// same frame, or both refuse the recipe with the same message, on accented
/// text, non-breaking spaces and casts that lose data.
#[test]
fn eager_and_source_backed_recipes_agree_on_boundary_inputs() {
    let names = || {
        df!("nombre" => [Some("José Pérez"), Some("Ana\u{A0}Pérez"), Some("  Ñandú 12 "), Some("Zoë"), None]).unwrap()
    };
    let extraction = |kind: ExtractionKind, name: &str| TransformRecipe {
        text_extractions: vec![TextExtraction {
            source: "nombre".to_owned(),
            kind,
            name: name.to_owned(),
            delimiter: None,
        }],
        ..TransformRecipe::default()
    };
    let cast = |column: &str, target: RecipeCastTarget| TransformRecipe {
        casts: vec![RecipeCast {
            column: column.to_owned(),
            target,
            decimal_separator: None,
        }],
        ..TransformRecipe::default()
    };
    let cases: Vec<(&str, DataFrame, TransformRecipe)> = vec![
        (
            "regex \\w+ con acentos",
            names(),
            TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::Column,
                    column: Some("nombre".to_owned()),
                    find: r"\w+".to_owned(),
                    replace: "X".to_owned(),
                    regex: true,
                }),
                ..TransformRecipe::default()
            },
        ),
        (
            "regex \\s con espacio duro",
            names(),
            TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::Column,
                    column: Some("nombre".to_owned()),
                    find: r"\s".to_owned(),
                    replace: "_".to_owned(),
                    regex: true,
                }),
                ..TransformRecipe::default()
            },
        ),
        (
            "primer token",
            names(),
            extraction(ExtractionKind::FirstToken, "primero"),
        ),
        (
            "último token",
            names(),
            extraction(ExtractionKind::LastToken, "ultimo"),
        ),
        (
            "letras",
            names(),
            extraction(ExtractionKind::Letters, "letras"),
        ),
        (
            "dígitos",
            names(),
            extraction(ExtractionKind::Digits, "digitos"),
        ),
        (
            "decimal con fracción a entero",
            df!("importe" => [Some(1.5_f64), Some(2.0)]).unwrap(),
            cast("importe", RecipeCastTarget::Integer),
        ),
        (
            "entero 5 a booleano",
            df!("flag" => [Some(0_i64), Some(1), Some(5)]).unwrap(),
            cast("flag", RecipeCastTarget::Boolean),
        ),
        (
            "texto nan a decimal",
            df!("precio" => [Some("1.5"), Some("nan")]).unwrap(),
            cast("precio", RecipeCastTarget::Decimal),
        ),
        (
            "texto inf a decimal",
            df!("precio" => [Some("1.5"), Some("inf")]).unwrap(),
            cast("precio", RecipeCastTarget::Decimal),
        ),
        (
            "texto yes a booleano",
            df!("activo" => [Some("true"), Some("yes")]).unwrap(),
            cast("activo", RecipeCastTarget::Boolean),
        ),
    ];
    let mut failures = Vec::new();
    for (name, frame, recipe) in cases {
        let directory = tempfile::tempdir().expect("carpeta temporal");
        let mut dataset = source_backed_parquet_dataset(directory.path(), &frame);
        let eager = apply_eager_recipe_to_frame(&frame, &recipe).map(|outcome| outcome.frame);
        let large = apply_recipe_to_dataset(&mut dataset, &recipe).and_then(|_| {
            read_parquet_frame(dataset.source_path.as_deref().unwrap())
                .map_err(|error| error.to_string())
        });
        match (&eager, &large) {
            (Ok(eager), Ok(large)) if eager.equals_missing(large) => {}
            (Err(eager), Err(large)) if large.contains(eager.as_str()) => {}
            _ => failures.push(format!("{name}:\n  eager {eager:?}\n  grande {large:?}")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// FUN-33: Rust's Unicode classes are rewritten for RE2, and what RE2 cannot
/// say keeps the recipe in memory.
#[test]
fn source_backed_regex_keeps_the_unicode_meaning_of_rust_classes() {
    let word = r"\p{L}\p{M}\p{Nd}\p{Nl}\p{Pc}";
    assert_eq!(
        source_backed_unicode_regex(r"\w+").as_deref(),
        Some(format!("[{word}]+").as_str())
    );
    assert_eq!(
        source_backed_unicode_regex(r"[\w-]+\.").as_deref(),
        Some(format!(r"[{word}-]+\.").as_str())
    );
    assert_eq!(
        source_backed_unicode_regex(r"\D").as_deref(),
        Some(r"[^\p{Nd}]")
    );
    assert_eq!(
        source_backed_unicode_regex(r"\p{Lu}\\").as_deref(),
        Some(r"\p{Lu}\\")
    );
    assert_eq!(
        source_backed_unicode_regex(r"[]a]").as_deref(),
        Some("[]a]")
    );
    assert_eq!(source_backed_unicode_regex(r"\bAna\b"), None);
    assert_eq!(source_backed_unicode_regex(r"[^\S]"), None);

    let schema = df!("nombre" => [Some("José")]).unwrap();
    let replace = |find: &str| TransformRecipe {
        find_replace: Some(FindReplaceRecipe {
            scope: FindReplaceScope::Column,
            column: Some("nombre".to_owned()),
            find: find.to_owned(),
            replace: "X".to_owned(),
            regex: true,
        }),
        ..TransformRecipe::default()
    };
    assert!(source_backed_projection_recipe_supported(
        &schema,
        &replace(r"\w+")
    ));
    assert!(!source_backed_projection_recipe_supported(
        &schema,
        &replace(r"\bJ")
    ));
}

/// `frame` split into (up to) three chunks, as Polars leaves a frame built by
/// appending batches (QA-13).
fn frame_in_three_chunks(frame: &DataFrame) -> DataFrame {
    let height = frame.height();
    if height < 3 {
        return frame.clone();
    }
    let third = height / 3;
    let mut chunked = frame.slice(0, third);
    chunked
        .vstack_mut(&frame.slice(third as i64, third))
        .expect("el segundo tramo debe apilarse");
    chunked
        .vstack_mut(&frame.slice((2 * third) as i64, height - 2 * third))
        .expect("el tercer tramo debe apilarse");
    assert!(chunked.first_col_n_chunks() >= 3 || frame.width() == 0);
    chunked
}

/// What the in-memory (eager) path gives for `recipe` (QA-13). When the
/// lazy path also takes the recipe, it must give the same frame and counts,
/// on the frame as it is and split into three chunks.
fn expected_recipe_outcome(
    frame: &DataFrame,
    recipe: &TransformRecipe,
) -> Result<RecipeFrameOutcome, String> {
    let eager = apply_eager_recipe_to_frame(frame, recipe);
    let chunked = frame_in_three_chunks(frame);
    for source in [frame, &chunked] {
        if !lazy_recipe_supported(source, recipe) {
            continue;
        }
        let lazy = apply_recipe_to_frame(source, recipe);
        match (&eager, &lazy) {
            (Ok(eager), Ok(lazy)) => {
                assert!(
                    eager.frame.equals_missing(&lazy.frame),
                    "lazy y eager difieren\neager: {:?}\nlazy: {:?}",
                    eager.frame,
                    lazy.frame
                );
                let counts = |outcome: &RecipeFrameOutcome| {
                    (
                        (
                            outcome.renamed_column_count,
                            outcome.converted_column_count,
                            outcome.parsed_date_column_count,
                            outcome.removed_row_count,
                            outcome.calculated_column_count,
                        ),
                        (
                            outcome.replaced_cell_count,
                            outcome.dropped_column_count,
                            outcome.kept_order_changed,
                            outcome.split_column_count,
                            outcome.merged_column_count,
                        ),
                        (
                            outcome.dropped_source_column_count,
                            outcome.adjusted_outlier_cell_count,
                            outcome.outlier_removed_row_count,
                            outcome.outlier_column_count,
                            outcome.group_count,
                        ),
                        (
                            outcome.aggregated_column_count,
                            outcome.collapsed_row_count,
                            outcome.normalized_contact_cell_count,
                            outcome.normalized_contact_column_count,
                            outcome.extracted_column_count,
                        ),
                    )
                };
                assert_eq!(
                    counts(eager),
                    counts(lazy),
                    "los conteos lazy y eager difieren"
                );
            }
            (Err(eager), Err(lazy)) => assert_eq!(eager, lazy),
            _ => panic!(
                "un camino acepta la receta y el otro no: eager {:?} / lazy {:?}",
                eager.as_ref().map(|outcome| &outcome.frame),
                lazy.as_ref().map(|outcome| &outcome.frame)
            ),
        }
    }
    eager
}

/// QA-13: each recipe step gives the same frame and counts through the eager
/// and the lazy paths on a frame split into three chunks.
#[test]
fn every_recipe_step_matches_between_eager_and_lazy_on_chunked_frames() {
    let frame = df!(
        "nombre" => [Some(" Ana López"), Some("José Pérez"), None, Some("Luis\u{A0}Mora"), Some("Marta Ruiz"), Some("Ñandú Gil"), Some("Pedro Sanz"), Some("Zoë Díaz"), Some("Ana López")],
        "texto_num" => [Some(" 12"), Some("7"), Some("-3"), None, Some("40 "), Some("5"), Some("6"), Some("8"), Some("9")],
        "importe" => [Some(10.5_f64), Some(20.0), Some(30.25), None, Some(40.0), Some(1000.0), Some(60.0), Some(70.0), Some(80.0)],
        "cantidad" => [Some(1_i64), Some(2), Some(3), Some(4), None, Some(6), Some(7), Some(8), Some(900)],
        "alta" => [Some("2024-01-02"), Some("2024-02-03"), None, Some("2024-03-04"), Some("2024-04-05"), Some("2024-05-06"), Some("2024-06-07"), Some("2024-07-08"), Some("2024-08-09")],
        "email" => [Some(" ANA@Example.com "), Some("jose@example.com"), None, Some("luis@example.com"), Some("m@example.com"), Some("n@example.com"), Some("p@example.com"), Some("z@example.com"), Some("ana@example.com")],
        "region" => [Some("Norte"), Some("Sur"), Some("Norte"), Some("Este"), Some("Sur"), Some("Norte"), Some("Este"), Some("Sur"), Some("Norte")],
    )
    .unwrap();
    let base = TransformRecipe::default;
    let steps: Vec<(&str, TransformRecipe)> = vec![
        (
            "renombrar",
            TransformRecipe {
                renames: vec![RecipeRename {
                    from: "nombre".into(),
                    to: "cliente".into(),
                }],
                ..base()
            },
        ),
        (
            "convertir",
            TransformRecipe {
                casts: vec![RecipeCast {
                    column: "texto_num".into(),
                    target: RecipeCastTarget::Integer,
                    decimal_separator: None,
                }],
                ..base()
            },
        ),
        (
            "fechas",
            TransformRecipe {
                date_parses: vec![RecipeDateParse {
                    column: "alta".into(),
                    format: RecipeDateFormat::Ymd,
                    target: RecipeDateTarget::Date,
                }],
                ..base()
            },
        ),
        (
            "filtrar",
            TransformRecipe {
                filters: vec![RecipeFilter {
                    column: "importe".into(),
                    operator: RecipeFilterOperator::Gt,
                    value: Some("25".into()),
                }],
                ..base()
            },
        ),
        (
            "calcular",
            TransformRecipe {
                calculated_column: Some(CalculatedColumnRecipe {
                    name: "total".into(),
                    source: "importe".into(),
                    operation: CalculatedOperation::Multiply,
                    operand: Some(CalculatedOperand {
                        kind: CalculatedOperandKind::Column,
                        value: "cantidad".into(),
                    }),
                }),
                ..base()
            },
        ),
        (
            "buscar y reemplazar",
            TransformRecipe {
                find_replace: Some(FindReplaceRecipe {
                    scope: FindReplaceScope::Column,
                    column: Some("nombre".into()),
                    find: "Ana".into(),
                    replace: "Anabel".into(),
                    regex: false,
                }),
                ..base()
            },
        ),
        (
            "conservar columnas",
            TransformRecipe {
                keep_columns: Some(vec!["region".into(), "nombre".into()]),
                ..base()
            },
        ),
        (
            "dividir",
            TransformRecipe {
                split_column: Some(SplitColumnRecipe {
                    source: "nombre".into(),
                    delimiter: " ".into(),
                    names: vec!["nombre_1".into(), "nombre_2".into()],
                    drop_source: false,
                }),
                ..base()
            },
        ),
        (
            "combinar",
            TransformRecipe {
                merge_columns: Some(MergeColumnsRecipe {
                    sources: vec!["nombre".into(), "region".into()],
                    name: "etiqueta".into(),
                    separator: " - ".into(),
                    drop_sources: false,
                }),
                ..base()
            },
        ),
        (
            "limitar atípicos",
            TransformRecipe {
                outlier_treatments: vec![OutlierTreatment {
                    column: "importe".into(),
                    action: OutlierAction::Cap,
                }],
                ..base()
            },
        ),
        (
            "eliminar atípicos",
            TransformRecipe {
                outlier_treatments: vec![OutlierTreatment {
                    column: "cantidad".into(),
                    action: OutlierAction::Drop,
                }],
                ..base()
            },
        ),
        (
            "imputar atípicos",
            TransformRecipe {
                outlier_treatments: vec![OutlierTreatment {
                    column: "cantidad".into(),
                    action: OutlierAction::Impute,
                }],
                ..base()
            },
        ),
        (
            "resumir",
            TransformRecipe {
                group_summary: Some(GroupSummaryRecipe {
                    group_by: vec!["region".into()],
                    aggregations: vec![
                        SummaryAggregation {
                            column: "importe".into(),
                            operation: SummaryOperation::Sum,
                        },
                        SummaryAggregation {
                            column: "nombre".into(),
                            operation: SummaryOperation::CountUnique,
                        },
                    ],
                }),
                ..base()
            },
        ),
        (
            "contactos",
            TransformRecipe {
                contact_normalizations: vec![ContactNormalization {
                    column: "email".into(),
                    kind: ContactKind::Email,
                }],
                ..base()
            },
        ),
        (
            "extraer",
            TransformRecipe {
                text_extractions: vec![TextExtraction {
                    source: "nombre".into(),
                    kind: ExtractionKind::LastToken,
                    name: "apellido".into(),
                    delimiter: None,
                }],
                ..base()
            },
        ),
    ];
    let chunked = frame_in_three_chunks(&frame);
    assert!(chunked.first_col_n_chunks() >= 3);
    let mut compared = Vec::new();
    let mut large_compared = Vec::new();
    let mut large_differences = Vec::new();
    for (name, recipe) in steps {
        if lazy_recipe_supported(&chunked, &recipe) {
            compared.push(name);
        }
        let eager = expected_recipe_outcome(&frame, &recipe)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        // COD-03: the large-file path, when it takes the step, agrees too.
        if source_backed_projection_recipe_supported(&frame, &recipe) {
            let directory = tempfile::tempdir().expect("carpeta temporal");
            let mut dataset = source_backed_parquet_dataset(directory.path(), &frame);
            if !dataset.source_backed {
                continue;
            }
            large_compared.push(name);
            let large = apply_recipe_to_dataset(&mut dataset, &recipe)
                .and_then(|_| {
                    read_parquet_frame(dataset.source_path.as_deref().unwrap())
                        .map_err(|error| error.to_string())
                })
                .unwrap_or_else(|error| panic!("{name} (grande): {error}"));
            if !large.equals_missing(&eager.frame) {
                large_differences.push(format!(
                    "{name}:\n  eager {:?}\n  grande {large:?}",
                    eager.frame
                ));
            }
        }
    }
    assert!(
        large_differences.is_empty(),
        "{}",
        large_differences.join("\n")
    );
    assert!(large_compared.len() >= 10, "{large_compared:?}");
    // The lazy path takes most steps; the comparison ran for each of them.
    assert!(compared.len() >= 10, "{compared:?}");
}

/// RV42 (FUN-36, PROD-03): aggregate and drift rules do not pass on values
/// they cannot read, do not fail on decimal rounding, and both paths agree.
#[test]
fn aggregate_rules_count_unreadable_cells_and_absorb_rounding_in_both_paths() {
    let path = temporary_csv("importe,flotante,vacio\n10,0.1,\nabc,0.2,\n5,,\n");
    let frame = read_delimited_frame(&path, "csv").expect("el CSV debe leerse como texto");
    let mut text_sum = quality_rule("importe", QualityRuleKind::AggregateCheck);
    text_sum.aggregate = Some(QualityAggregate::Sum);
    text_sum.expected = Some(15.0);
    let mut float_sum = quality_rule("flotante", QualityRuleKind::AggregateCheck);
    float_sum.aggregate = Some(QualityAggregate::Sum);
    float_sum.expected = Some(0.3);
    let mut empty_drift = quality_rule("vacio", QualityRuleKind::DistributionDrift);
    empty_drift.baseline = Some(vec!["0".to_owned()]);
    empty_drift.threshold = Some(1.0);
    let rules = vec![text_sum, float_sum, empty_drift];

    let expected = evaluate_quality_rules(&frame, &rules).expect("en memoria");
    let passed = expected
        .rules
        .iter()
        .map(|rule| rule.passed)
        .collect::<Vec<_>>();
    assert_eq!(passed, [false, true, false]);
    assert_eq!(
        expected.rules[0].invalid_count, 1,
        "«abc» no se lee como número"
    );

    let actual = evaluate_source_quality_rules_with_cancel(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).expect("la fuente debe existir").len(),
        frame.height(),
        &rules,
        || false,
    )
    .expect("archivo grande");
    for (actual_rule, expected_rule) in actual.rules.iter().zip(&expected.rules) {
        assert_eq!(actual_rule.checked_count, expected_rule.checked_count);
        assert_eq!(actual_rule.invalid_count, expected_rule.invalid_count);
        assert_eq!(actual_rule.passed, expected_rule.passed);
    }
}

/// FUN-35: a condition value the `when` column cannot read is refused when
/// the rule is defined, instead of matching no row.
#[test]
fn conditional_rules_refuse_values_the_when_column_cannot_read() {
    let frame = df![
        "importe" => &[1_i64, 2],
        "activo" => &[true, false],
        "estado" => &[Some("ok"), None]
    ]
    .unwrap();
    let conditional = |column: &str, value: &str| {
        let mut rule = quality_rule("estado", QualityRuleKind::Conditional);
        rule.when = Some(QualityCondition {
            column: column.to_owned(),
            operator: Some(QualityComparison::Gt),
            value: Some(value.to_owned()),
        });
        rule.then = Some(Box::new(quality_rule("estado", QualityRuleKind::NotNull)));
        rule
    };
    let error = evaluate_quality_rules(&frame, &[conditional("importe", "1,5")]).unwrap_err();
    assert!(error.contains("no es un número"), "{error}");
    let mut boolean = conditional("activo", "sí");
    boolean.when.as_mut().unwrap().operator = Some(QualityComparison::Eq);
    let error = evaluate_quality_rules(&frame, &[boolean]).unwrap_err();
    assert!(error.contains("true o false"), "{error}");
    assert!(evaluate_quality_rules(&frame, &[conditional("importe", "1.5")]).is_ok());
}

/// FUN-18: a month-first text column gives its real first and last dates,
/// and its trend periods, instead of reading the ambiguous ones day first.
#[test]
fn month_first_text_dates_give_the_right_bounds_and_periods() {
    // Day first, 02/01 would be 2 January and the earliest date.
    let frame = df!(
        "fecha" => [Some("02/01/2024"), Some("01/03/2024"), Some("12/25/2024"), Some("03/15/2024")],
        "importe" => [Some(1_i64), Some(2), Some(3), Some(4)],
    )
    .expect("frame de prueba");
    let profile = profile_dataset(&frame).expect("perfil");
    let column = profile
        .columns
        .iter()
        .find(|column| column.name == "fecha")
        .expect("columna fecha");
    assert_eq!(column.date_order.as_deref(), Some("mdy"));
    assert_eq!(column.minimum.as_deref(), Some("01/03/2024"));
    assert_eq!(column.maximum.as_deref(), Some("12/25/2024"));

    let series = temporal_aggregation_summary(
        &frame,
        "fecha",
        "importe",
        TemporalAggregationKind::Sum,
        true,
        &|| false,
    )
    .expect("la tendencia debe calcularse");
    let labels = series
        .periods
        .iter()
        .map(|period| period.period.as_str())
        .collect::<Vec<_>>();
    assert_eq!(labels.first().copied(), Some("2024-01"), "{labels:?}");
    assert!(labels.contains(&"2024-02"), "02/01 es febrero: {labels:?}");
}

/// FUN-19: a word marker alone in a column is data (the film «Unknown»);
/// repeated, or as a symbol, it still means «sin dato». In memory, in the
/// profile and on a large file alike.
#[test]
fn a_lone_word_marker_is_kept_as_data_in_every_path() {
    let frame = df![
        "title" => &[Some("Unknown"), Some("Inception"), Some("Up"), Some("N/A")],
        "director" => &[Some("Unknown"), Some("Nolan"), Some("unknown"), Some("Docter")],
    ]
    .unwrap();
    let profile = profile_dataset(&frame).expect("perfil");
    assert_eq!(profile.columns[0].sentinel_count, Some(1), "solo «N/A»");
    assert_eq!(profile.columns[1].sentinel_count, Some(2));

    let (cleaned, _, changed_cells, _) =
        clean_text_columns(&frame, None, TextCleaningMode::Sentinels).expect("limpieza");
    assert_eq!(changed_cells, 3);
    let titles = cleaned.column("title").unwrap().str().unwrap();
    assert_eq!(titles.get(0), Some("Unknown"));
    assert_eq!(titles.get(3), None);

    let directory = tempfile::tempdir().expect("carpeta temporal");
    let mut dataset = source_backed_parquet_dataset(directory.path(), &frame);
    let result = source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::Sentinels)
        .expect("limpieza en archivo grande")
        .expect("el archivo grande admite la limpieza");
    assert_eq!(result.changed_cell_count, 3);
    let large = read_parquet_frame(dataset.source_path.as_deref().unwrap()).unwrap();
    assert!(large.equals_missing(&cleaned));
}

/// PROD-17: Excel in Spanish reads `1.5` as text or a date; «CSV para Excel»
/// writes decimal numbers with a comma, the plain CSV keeps the point.
#[test]
fn excel_csv_writes_decimal_numbers_with_a_comma() {
    let frame = df!(
        "importe" => [Some(1.5_f64), Some(-2.25), None],
        "unidades" => [Some(3_i64), Some(4), Some(5)],
    )
    .unwrap();
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let excel = directory.path().join("excel.csv");
    export_frame_atomic(&frame, &excel, ExportFormat::CsvExcel, |_, _| {}, || false)
        .expect("CSV para Excel");
    let text = String::from_utf8(fs::read(&excel).unwrap()[3..].to_vec()).unwrap();
    assert!(text.contains("1,5;3"), "{text}");
    assert!(text.contains("-2,25;4"), "{text}");

    let plain = directory.path().join("plano.csv");
    export_frame_atomic(&frame, &plain, ExportFormat::Csv, |_, _| {}, || false).unwrap();
    let plain_text = fs::read_to_string(&plain).unwrap();
    assert!(plain_text.contains("1.5,3"), "{plain_text}");
}

/// UX-03: «CSV para Excel» starts with the UTF-8 BOM and separates with `;`,
/// in memory and from a large file, so Excel opens it in columns with the
/// accents right; the plain CSV keeps commas and no BOM.
#[test]
fn excel_csv_has_bom_and_semicolons_in_both_paths() {
    let frame = df!(
        "título" => [Some("Canción"), Some("Año, nuevo")],
        "importe" => [Some("1.5"), Some("2")],
    )
    .unwrap();
    let directory = tempfile::tempdir().expect("carpeta temporal");
    let excel = directory.path().join("excel.csv");
    export_frame_atomic(&frame, &excel, ExportFormat::CsvExcel, |_, _| {}, || false)
        .expect("CSV para Excel en memoria");
    let bytes = fs::read(&excel).unwrap();
    assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
    let text = String::from_utf8(bytes[3..].to_vec()).unwrap();
    assert!(text.starts_with("título;importe"), "{text}");
    assert!(text.contains("Canción;1.5"), "{text}");
    assert!(
        text.contains("\"Año, nuevo\";2") || text.contains("Año, nuevo;2"),
        "{text}"
    );

    let plain = directory.path().join("plano.csv");
    export_frame_atomic(&frame, &plain, ExportFormat::Csv, |_, _| {}, || false).unwrap();
    let plain_text = fs::read_to_string(&plain).unwrap();
    assert!(plain_text.starts_with("título,importe"), "{plain_text}");

    let source = directory.path().join("fuente.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&source).unwrap())
        .finish(&mut written)
        .unwrap();
    let size = fs::metadata(&source).unwrap().len();
    let large = directory.path().join("grande.csv");
    export_source_backed_delimited_atomic(
        &source,
        size,
        test_source_format(&source),
        &large,
        true,
        |_, _| {},
        || false,
    )
    .expect("CSV para Excel desde archivo grande");
    let large_bytes = fs::read(&large).unwrap();
    assert!(large_bytes.starts_with(b"\xEF\xBB\xBF"));
    let large_text = String::from_utf8(large_bytes[3..].to_vec()).unwrap();
    assert!(large_text.starts_with("título;importe"), "{large_text}");
    assert!(large_text.contains("Canción;1.5"), "{large_text}");
}

/// DAT-04: at start-up the history folders of sessions that are over are
/// removed, and the one a running session uses is kept.
#[cfg(windows)]
#[test]
fn finished_history_folders_are_purged_and_live_ones_kept() {
    let live = HistoryManager::deferred().expect("historial en uso");
    let finished = tempfile::Builder::new()
        .prefix("columnia-history-")
        .tempdir()
        .expect("carpeta terminada")
        .keep();
    fs::write(finished.join("en-uso.lock"), b"").unwrap();
    fs::write(
        finished.join("snapshot-00000000000000000001.parquet"),
        b"datos",
    )
    .unwrap();

    purge_finished_history_directories();

    assert!(!finished.exists(), "la sesión terminada se elimina");
    assert!(
        live.directory.path().exists(),
        "la sesión en curso se conserva"
    );
}

/// AUD-010: the folders of the profile copy and of the conflict index are
/// purged like the history's: the one without a live lock goes, the one a
/// running session holds stays.
#[cfg(windows)]
#[test]
fn finished_profile_and_conflict_folders_are_purged_and_live_ones_kept() {
    let live_profile = locked_directory(PROFILE_DIRECTORY_PREFIX).expect("copia en uso");
    let live_conflicts = locked_directory(CONFLICTS_DIRECTORY_PREFIX).expect("índice en uso");
    let mut finished = Vec::new();
    for (prefix, file) in [
        (PROFILE_DIRECTORY_PREFIX, "compared.parquet"),
        (CONFLICTS_DIRECTORY_PREFIX, "conflictos.bin"),
    ] {
        let folder = tempfile::Builder::new()
            .prefix(prefix)
            .tempdir()
            .expect("carpeta terminada")
            .keep();
        fs::write(folder.join("en-uso.lock"), b"").unwrap();
        fs::write(folder.join(file), b"datos").unwrap();
        finished.push(folder);
    }
    // Without a lock file (the process died before creating it).
    let unlocked = tempfile::Builder::new()
        .prefix(PROFILE_DIRECTORY_PREFIX)
        .tempdir()
        .expect("carpeta sin bloqueo")
        .keep();

    purge_finished_history_directories();

    for folder in finished.iter().chain([&unlocked]) {
        assert!(!folder.exists(), "{} se elimina", folder.display());
    }
    assert!(live_profile.directory.path().exists());
    assert!(live_conflicts.directory.path().exists());
}

/// AUD-010: clearing the cached profile copy deletes its folder, but a read
/// that still holds the copy keeps the file until it lets go.
#[test]
fn clearing_the_profile_copy_deletes_its_folder_after_the_last_reader() {
    let source = temporary_csv(
        "a
1
",
    );
    let directory = locked_directory(PROFILE_DIRECTORY_PREFIX).expect("carpeta de la copia");
    let folder = directory.directory.path().to_owned();
    let copy = folder.join("compared.parquet");
    fs::write(&copy, b"datos").unwrap();
    let metadata = fs::metadata(&source).unwrap();
    remember_profile_snapshot(
        &source,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        metadata.len(),
        metadata.modified().ok(),
        directory,
        copy.clone(),
    );

    let reader = cached_profile_snapshot(
        &source,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
    )
    .expect("la copia queda en caché");
    clear_profile_snapshot_of(&source);
    assert!(cached_profile_snapshot(
        &source,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' }
    )
    .is_none());
    assert!(copy.exists(), "una lectura en curso conserva el archivo");

    drop(reader);
    assert!(!folder.exists(), "sin lectores la carpeta se elimina");
}

/// AUD-080: with the production capacity (1) a second profile evicts the
/// first one, and whoever still holds the first copy keeps reading it. Uses
/// its own list: the shared cache runs with capacity 64 in tests.
#[test]
fn a_second_profile_evicts_the_first_copy_but_not_its_readers() {
    use std::sync::Arc;
    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    let first_source = temporary_csv(
        "a
1
",
    );
    let second_source = temporary_csv(
        "b
2
",
    );
    let mut snapshots = Vec::new();
    let remember = |snapshots: &mut Vec<ProfileSnapshot>, source: &Path| {
        let directory = locked_directory(PROFILE_DIRECTORY_PREFIX).expect("carpeta de la copia");
        let folder = directory.directory.path().to_owned();
        let copy = folder.join("compared.parquet");
        fs::write(&copy, b"datos").unwrap();
        let metadata = fs::metadata(source).unwrap();
        insert_profile_snapshot(
            snapshots,
            1,
            source,
            format,
            metadata.len(),
            metadata.modified().ok(),
            directory,
            copy.clone(),
        );
        (folder, copy)
    };
    let (first_folder, first_copy) = remember(&mut snapshots, &first_source);
    let find = |snapshots: &[ProfileSnapshot], source: &Path| {
        let metadata = fs::metadata(source).unwrap();
        find_profile_snapshot(
            snapshots,
            source,
            format,
            metadata.len(),
            metadata.modified().ok(),
        )
    };
    let reader = find(&snapshots, &first_source).expect("la primera copia está en caché");
    assert_eq!(Arc::strong_count(&reader._directory), 2);

    let (second_folder, _) = remember(&mut snapshots, &second_source);
    assert_eq!(snapshots.len(), 1, "con capacidad 1 solo queda una copia");
    assert!(
        find(&snapshots, &first_source).is_none(),
        "la primera se expulsa"
    );
    assert!(find(&snapshots, &second_source).is_some());
    assert_eq!(
        Arc::strong_count(&reader._directory),
        1,
        "solo el lector conserva ya la primera carpeta"
    );
    assert!(first_copy.exists(), "quien la usa sigue leyéndola");
    assert!(first_folder.exists());

    drop(reader);
    assert!(!first_folder.exists(), "sin lectores se elimina");
    assert!(second_folder.exists(), "la copia vigente no se toca");
    snapshots.clear();
    assert!(!second_folder.exists());
}

/// AUD-010: a size or time taken before the copy that no longer matches the
/// file makes the cache miss, instead of being refreshed after the profile.
#[test]
fn a_profile_copy_remembered_with_stale_metadata_is_not_reused() {
    let source = temporary_csv(
        "a
1
",
    );
    let directory = locked_directory(PROFILE_DIRECTORY_PREFIX).expect("carpeta de la copia");
    let copy = directory.directory.path().join("compared.parquet");
    fs::write(&copy, b"datos").unwrap();
    let size = fs::metadata(&source).unwrap().len();
    remember_profile_snapshot(
        &source,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size + 1,
        None,
        directory,
        copy,
    );
    assert!(cached_profile_snapshot(
        &source,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' }
    )
    .is_none());
    clear_profile_snapshot_of(&source);
}

/// AUD-010: the working copies a profile and a conflict check make are in
/// folders with their own prefix, not anonymous `.tmp*` ones.
#[test]
fn working_copies_use_their_own_folder_prefix() {
    let path = temporary_csv(
        "zona,importe
norte,10
sur,20
",
    );
    let size = fs::metadata(&path).expect("fuente").len();
    let (_, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse en disco");
    profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    let copy = cached_profile_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
    )
    .expect("la copia queda en caché");
    let folder = copy.parent().expect("carpeta de la copia");
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with("columnia-profile-"), "{name}");
    assert!(folder.join("en-uso.lock").exists());
    drop(copy);
    clear_profile_snapshot_of(&path);

    let context = SourceBackedJoinContext {
        source_path: path.to_path_buf(),
        source_format: crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        source_size_bytes: size,
        schema: DataFrame::empty(),
        file_name: "fuente.csv".to_owned(),
        row_count,
        original_source_path: path.to_path_buf(),
        original_file_size_bytes: size,
        history_directory: PathBuf::new(),
        snapshot_only: false,
    };
    let (snapshot, _, directory) = source_backed_parquet_snapshot_with_cancel(&context, || false)
        .expect("copia del índice")
        .expect("copia del índice disponible");
    let name = snapshot
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(name.starts_with("columnia-conflicts-"), "{name}");
    assert!(directory.is_some());
}

/// A delimited file with more rows than one block of the block reader, with
/// blank and non-numeric amounts and dates of every month.
fn csv_longer_than_one_block(with_header: bool) -> String {
    let rows = SOURCE_PROFILE_BLOCK_ROWS + 1_500;
    let mut text = if with_header {
        String::from("id,created_at,amount,region,unused\n")
    } else {
        String::new()
    };
    for index in 0..rows {
        let amount = match index % 7 {
            0 => String::new(),
            3 => "n/d".to_owned(),
            _ => format!("{}.5", index % 90),
        };
        text.push_str(&format!(
            "{index},2024-{:02}-{:02},{amount},zona-{},x{index}\n",
            index % 12 + 1,
            index % 28 + 1,
            index % 5
        ));
    }
    text
}

/// AUD-034: a contract check, the conflict snapshot and the trend of a
/// profiled CSV read the profile's working copy of the unchanged file instead
/// of parsing the CSV again (and writing another Parquet), and give the same
/// figures as without the copy. The file is longer than one block.
#[test]
fn reads_of_a_profiled_csv_use_the_profile_copy_and_give_the_same_results() {
    let path = temporary_csv(&csv_longer_than_one_block(true));
    let size = fs::metadata(&path).expect("fuente").len();
    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse en disco");
    assert!(row_count > SOURCE_PROFILE_BLOCK_ROWS);
    clear_profile_snapshot_of(&path);
    assert!(reusable_profile_copy(&path, format).is_none());
    let context = SourceBackedJoinContext {
        source_path: path.to_path_buf(),
        source_format: format,
        source_size_bytes: size,
        schema,
        file_name: "fuente.csv".to_owned(),
        row_count,
        original_source_path: path.to_path_buf(),
        original_file_size_bytes: size,
        history_directory: PathBuf::new(),
        snapshot_only: false,
    };
    let mut rules = vec![
        quality_rule("region", QualityRuleKind::Unique),
        quality_rule("amount", QualityRuleKind::NotNull),
        quality_rule("amount", QualityRuleKind::NonEmpty),
    ];
    for rule in &mut rules {
        rule.max_invalid = Some(1_000_000);
    }
    let validate = || {
        evaluate_source_quality_rules_with_cancel(&path, format, size, row_count, &rules, || false)
            .expect("la validación debe leer la fuente")
    };
    let trend = |snapshot: &Path, count: usize| {
        source_temporal_aggregation_summary(
            snapshot,
            count,
            "created_at",
            "amount",
            TemporalAggregationKind::Sum,
            false,
            &|| false,
        )
        .expect("la tendencia debe calcularse")
    };

    // Without the copy: each read makes its own Parquet from the CSV.
    let validation_without_copy = validate();
    let (projection_directory, projection) =
        source_temporal_projection_snapshot(&path, format, "created_at", "amount", || false)
            .expect("la proyección debe leer el CSV");
    let trend_without_copy = trend(
        &projection,
        parquet_row_count(&projection).expect("filas de la proyección"),
    );
    drop(projection_directory);
    let (own_path, own_rows, own_hold) =
        source_backed_parquet_snapshot_with_cancel(&context, || false)
            .expect("copia propia")
            .expect("copia propia disponible");
    assert!(matches!(own_hold, Some(WorkingCopyHold::Locked(_))));
    let own_frame = read_parquet_frame(&own_path).expect("copia propia legible");
    let (own_profile_hold, own_profile_path) =
        source_profile_snapshot_with_cancel(&path, format, || false).expect("copia del contrato");
    assert!(matches!(
        own_profile_hold,
        Some(WorkingCopyHold::Temporary(_))
    ));
    let own_profile_frame = read_parquet_frame(&own_profile_path).expect("copia del contrato");

    // The profile leaves its copy.
    profile_source_backed_with_progress(
        &path,
        format,
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    let copy = reusable_profile_copy(&path, format).expect("la copia queda en caché");
    let copy_path = copy.to_path_buf();

    // With it: the same results, from the copy and with no new Parquet.
    assert_eq!(validate(), validation_without_copy);
    assert_eq!(
        trend(
            &copy_path,
            parquet_row_count(&copy_path).expect("filas de la copia")
        ),
        trend_without_copy
    );
    let (shared_path, shared_rows, shared_hold) =
        source_backed_parquet_snapshot_with_cancel(&context, || false)
            .expect("snapshot con copia")
            .expect("snapshot con copia disponible");
    assert_eq!(shared_path, copy_path, "no se materializa otro Parquet");
    assert!(matches!(shared_hold, Some(WorkingCopyHold::ProfileCopy(_))));
    assert_eq!(shared_rows, own_rows);
    assert!(read_parquet_frame(&shared_path)
        .expect("snapshot con copia legible")
        .equals_missing(&own_frame));
    let (contract_hold, contract_path) =
        source_profile_snapshot_with_cancel(&path, format, || false).expect("contrato con copia");
    assert_eq!(contract_path, copy_path, "no se materializa otro Parquet");
    assert!(matches!(
        contract_hold,
        Some(WorkingCopyHold::ProfileCopy(_))
    ));
    assert!(read_parquet_frame(&contract_path)
        .expect("contrato con copia legible")
        .equals_missing(&own_profile_frame));

    // The hold keeps the file when another profile replaces the cached copy.
    clear_profile_snapshot_of(&path);
    assert!(shared_path.is_file());
    drop(shared_hold);
    drop(contract_hold);
    drop(copy);
    assert!(!shared_path.exists(), "sin lectores la carpeta se elimina");
    assert!(reusable_profile_copy(&path, format).is_none());
}

/// AUD-109: every source-backed export of a profiled CSV (longer than one
/// block) gives the same file with and without the profile copy, and with the
/// copy it does not read the CSV: the CSV is replaced by another text of the
/// same size and modification time (what the cache checks), so an export that
/// still read it would differ.
#[test]
fn every_source_backed_export_of_a_profiled_csv_is_the_same_with_the_profile_copy() {
    let text = csv_longer_than_one_block(true);
    let path = temporary_csv(&text);
    let size = fs::metadata(&path).expect("fuente").len();
    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    let (_, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse en disco");
    assert!(row_count > SOURCE_PROFILE_BLOCK_ROWS);
    // The cache is keyed by the path the dataset and the export both resolve.
    let (canonical, _, _) = validate_dataset_file(&path).expect("fuente válida");
    clear_profile_snapshot_of(&canonical);
    let output = tempfile::tempdir().expect("carpeta de salida");

    let zip_text = |file: &Path, wanted: &[&str]| -> Vec<(String, String)> {
        let mut archive = ZipArchive::new(File::open(file).expect("zip")).expect("zip válido");
        wanted
            .iter()
            .map(|name| {
                let mut entry = archive.by_name(name).expect("entrada del zip");
                let mut contents = String::new();
                std::io::Read::read_to_string(&mut entry, &mut contents).expect("texto UTF-8");
                ((*name).to_owned(), contents)
            })
            .collect()
    };
    let export_all = |tag: &str| -> Vec<(&'static str, String)> {
        // Same file names in both runs: the T-SQL table is named after them.
        let folder = output.path().join(tag);
        fs::create_dir_all(&folder).expect("carpeta de la tanda");
        let file = |name: &str| folder.join(name);
        let mut results: Vec<(&'static str, String)> = Vec::new();
        let ignore = |_: &'static str, _: u8| {};

        let destination = file("a.csv");
        export_source_backed_delimited_atomic(
            &path,
            size,
            format,
            &destination,
            false,
            ignore,
            || false,
        )
        .expect("CSV");
        results.push(("csv", fs::read_to_string(&destination).expect("CSV")));

        let destination = file("b.csv");
        export_source_backed_delimited_atomic(
            &path,
            size,
            format,
            &destination,
            true,
            ignore,
            || false,
        )
        .expect("CSV para Excel");
        results.push((
            "csv-excel",
            fs::read_to_string(&destination).expect("CSV para Excel"),
        ));

        let destination = file("c.json");
        export_source_backed_json_atomic(&path, size, format, &destination, ignore, || false)
            .expect("JSON");
        results.push(("json", fs::read_to_string(&destination).expect("JSON")));

        let destination = file("d.sql");
        export_source_backed_sql_atomic(&path, size, format, &destination, ignore, || false)
            .expect("SQL");
        results.push(("sql", fs::read_to_string(&destination).expect("SQL")));

        let destination = file("e.parquet");
        export_source_backed_parquet_atomic(&path, size, format, &destination, ignore, || false)
            .expect("Parquet");
        let frame = read_parquet_frame(&destination).expect("Parquet legible");
        let mut csv = Vec::new();
        CsvWriter::new(&mut csv)
            .finish(&mut frame.clone())
            .expect("Parquet como texto");
        results.push((
            "parquet",
            format!(
                "{:?}\n{}",
                frame.schema(),
                String::from_utf8(csv).expect("UTF-8")
            ),
        ));

        let destination = file("f.xlsx");
        export_source_backed_xlsx_atomic(
            &path,
            size,
            format,
            row_count,
            &destination,
            ignore,
            || false,
        )
        .expect("Excel");
        results.push((
            "xlsx",
            zip_text(&destination, &["xl/worksheets/sheet1.xml"])
                .remove(0)
                .1,
        ));

        let destination = file("g.sqlite");
        export_source_backed_sqlite_atomic(
            &path,
            size,
            format,
            row_count,
            &destination,
            ignore,
            || false,
        )
        .expect("SQLite");
        let database = Connection::open(&destination).expect("SQLite legible");
        let mut statement = database
            .prepare("SELECT * FROM \"dataset\" ORDER BY rowid")
            .expect("consulta");
        let columns = statement.column_count();
        let rows = statement
            .query_map([], |row| {
                (0..columns)
                    .map(|index| row.get::<_, rusqlite::types::Value>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .expect("filas")
            .map(|row| format!("{:?}", row.expect("fila")))
            .collect::<Vec<_>>()
            .join("\n");
        results.push(("sqlite", rows));

        let destination = file("h.zip");
        export_source_backed_bundle_atomic(
            &path,
            size,
            format,
            row_count,
            None,
            None,
            &destination,
            ignore,
            || false,
        )
        .expect("paquete");
        let entries = zip_text(&destination, &["dataset.csv", "dictionary.json"]);
        results.push(("bundle-dataset", entries[0].1.clone()));
        results.push(("bundle-dictionary", entries[1].1.clone()));

        let destination = file("i.sql");
        export_source_backed_tsql_atomic(&path, size, format, &destination, None, ignore, || false)
            .expect("T-SQL");
        results.push(("tsql", fs::read_to_string(&destination).expect("T-SQL")));
        results
    };

    let without_copy = export_all("sin");
    profile_source_backed_with_progress(
        &canonical,
        format,
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    assert!(reusable_profile_copy(&canonical, format).is_some());

    // Same size and modification time, other text: only a read of the CSV
    // could notice it.
    let modified = fs::metadata(&path)
        .and_then(|metadata| metadata.modified())
        .expect("fecha de la fuente");
    fs::write(&path, text.replace('z', "y")).expect("texto distinto del mismo tamaño");
    File::options()
        .write(true)
        .open(&path)
        .and_then(|file| file.set_modified(modified))
        .expect("restaurar la fecha");
    assert_eq!(fs::metadata(&path).expect("fuente").len(), size);
    assert!(reusable_profile_copy(&canonical, format).is_some());
    let with_copy = export_all("con");
    fs::write(&path, &text).expect("restaurar la fuente");
    clear_profile_snapshot_of(&canonical);

    assert_eq!(with_copy.len(), without_copy.len());
    for ((name, with), (_, without)) in with_copy.iter().zip(&without_copy) {
        assert!(!with.is_empty(), "{name} no puede salir vacío");
        assert!(with == without, "la exportación {name} cambia con la copia");
    }
}

/// AUD-034: a file without header profiled with the generated names has a
/// copy with those names; the trend reads it and agrees with the projection.
#[test]
fn the_trend_of_a_headerless_csv_reads_the_profile_copy_with_the_generated_names() {
    let path = temporary_csv(&csv_longer_than_one_block(false));
    let size = fs::metadata(&path).expect("fuente").len();
    let (_, _, row_count) =
        source_backed_load_with_header_mode(&path, "csv", SpreadsheetHeaderMode::Generated, || {
            false
        })
        .expect("la fuente debe abrirse sin encabezado");
    assert!(row_count > SOURCE_PROFILE_BLOCK_ROWS);
    let format = crate::duckdb_query::DuckDbFileFormat::DelimitedWithoutHeader {
        delimiter: b',',
        column_count: 5,
    };
    clear_profile_snapshot_of(&path);
    let trend = |snapshot: &Path, count: usize| {
        source_temporal_aggregation_summary(
            snapshot,
            count,
            "column_2",
            "column_3",
            TemporalAggregationKind::Sum,
            false,
            &|| false,
        )
        .expect("la tendencia debe calcularse")
    };
    let (projection_directory, projection) =
        source_temporal_projection_snapshot(&path, format, "column_2", "column_3", || false)
            .expect("la proyección debe leer las columnas generadas");
    let trend_without_copy = trend(
        &projection,
        parquet_row_count(&projection).expect("filas de la proyección"),
    );
    drop(projection_directory);
    assert!(trend_without_copy.parsed_row_count > 0);

    profile_source_backed_with_progress(
        &path,
        format,
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil de un CSV sin encabezado");
    let copy = reusable_profile_copy(&path, format).expect("la copia queda en caché");
    assert_eq!(
        trend(&copy, parquet_row_count(&copy).expect("filas de la copia")),
        trend_without_copy
    );
    // Another reading of the same file does not get this copy.
    assert!(reusable_profile_copy(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' }
    )
    .is_none());
    drop(copy);
    clear_profile_snapshot_of(&path);
}

/// DAT-07: a change whose result is over the history budget keeps the
/// earlier versions, says so before anything is lost, and undo returns to
/// the last saved version.
#[test]
fn an_oversized_result_keeps_the_earlier_history() {
    let path = temporary_csv("value\n1\n");
    let (original, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), original.clone());
    let step = DataFrame::new(1, vec![Series::new("value".into(), [2_i64]).into()]).unwrap();
    publish_candidate(&mut dataset, step.clone(), "Paso pequeño").unwrap();
    // A budget that fits the versions so far but not the next result.
    dataset.history.disk_budget_bytes = dataset.history.disk_bytes() + 4096;
    let big = DataFrame::new(
        200_000,
        vec![Series::new("value".into(), (0..200_000_i64).collect::<Vec<_>>()).into()],
    )
    .unwrap();
    publish_candidate(&mut dataset, big, "Paso grande").unwrap();

    let state = dataset.history.state();
    assert!(state.snapshots_enabled);
    assert_eq!(
        state
            .entries
            .iter()
            .map(|entry| entry.label.as_str())
            .collect::<Vec<_>>(),
        ["Dataset original", "Paso pequeño", "Paso grande"]
    );
    assert!(state
        .degraded_reason
        .as_deref()
        .is_some_and(|reason| reason.contains("vuelve a «Paso pequeño»")));
    assert!(state.can_undo && !state.can_redo);

    undo_dataset(&mut dataset).expect("deshacer vuelve a la última versión guardada");
    assert!(dataset.frame.equals_missing(&step));
    assert!(dataset.history.state().degraded_reason.is_none());
    undo_dataset(&mut dataset).unwrap();
    assert!(dataset.frame.equals_missing(&original));
}

/// After a change too big for the history, everything that reads the active
/// data (pages, exports, deliveries, queries, joins, comparisons) uses that
/// change and not the last version that was saved.
#[test]
fn a_result_too_big_for_the_history_is_the_one_that_gets_read() {
    let path = temporary_csv("value\n1\n");
    let (original, _) = load_csv(&path).unwrap();
    let mut dataset = loaded_dataset(path.path_buf(), original);
    let step = DataFrame::new(1, vec![Series::new("value".into(), [2_i64]).into()]).unwrap();
    publish_candidate(&mut dataset, step, "Paso pequeño").unwrap();
    let cache = Mutex::new(None);
    let before = query_frame_snapshot_path(&cache, &dataset).unwrap();
    assert_eq!(read_parquet_frame(&before).unwrap().height(), 1);

    dataset.history.disk_budget_bytes = dataset.history.disk_bytes() + 4096;
    let big = DataFrame::new(
        200_000,
        vec![Series::new("value".into(), (0..200_000_i64).collect::<Vec<_>>()).into()],
    )
    .unwrap();
    publish_candidate(&mut dataset, big.clone(), "Paso grande").unwrap();

    // Every reader picks its source here; with none, it uses the frame.
    assert!(current_history_parquet_snapshot(&dataset).is_none());
    assert!(current_duckdb_file_source(&dataset).is_none());
    assert!(current_join_context(&dataset).is_none());
    let query_copy = query_frame_snapshot_path(&cache, &dataset).unwrap();
    assert!(read_parquet_frame(&query_copy)
        .unwrap()
        .equals_missing(&big));

    // A second big change of the same shape: queries read it, not the copy of
    // the first one.
    let bigger = DataFrame::new(
        200_000,
        vec![Series::new("value".into(), (0..200_000_i64).rev().collect::<Vec<_>>()).into()],
    )
    .unwrap();
    publish_candidate(&mut dataset, bigger.clone(), "Otro paso grande").unwrap();
    assert!(current_history_parquet_snapshot(&dataset).is_none());
    let query_copy = query_frame_snapshot_path(&cache, &dataset).unwrap();
    assert!(read_parquet_frame(&query_copy)
        .unwrap()
        .equals_missing(&bigger));

    let state = DatasetState {
        current: CurrentDataset::new(Some(dataset)),
        ..DatasetState::default()
    };
    let page = page_reader::dataset_page_from_state(&state, 199_999, 1, || false).unwrap();
    assert_eq!(page.rows, [[Some("0".to_owned())]]);

    // Undoing goes back to the saved version, and that file is read again.
    let mut current = state.current.lock_recovering();
    let dataset = current.as_mut().unwrap();
    undo_dataset(dataset).unwrap();
    let (saved, _, row_count) = current_history_parquet_snapshot(dataset).unwrap();
    assert_eq!(row_count, 1);
    assert_eq!(read_parquet_frame(&saved).unwrap().height(), 1);
}

/// RV48 (FUN-37, FUN-38, FUN-39): the in-memory profile and the large-file
/// profile give the same figures for integers above 2^53, floats with
/// infinities or NaN, and numeric text with surrounding spaces, and neither
/// fails.
#[test]
fn profiles_agree_on_big_integers_non_finite_floats_and_padded_numbers() {
    let frame = df!(
        "grande" => [9_007_199_254_740_993_i64, 9_007_199_254_740_995, 9_007_199_254_740_997, 9_007_199_254_740_999],
        "infinito" => [1.0_f64, 2.0, 3.0, f64::INFINITY],
        "nan" => [1.0_f64, f64::NAN, 3.0, 4.0],
        "solo_nan" => [f64::NAN, f64::NAN, f64::NAN, f64::NAN],
        "texto" => [" 1", "2", "3 ", "4"],
    )
    .unwrap();
    let expected = profile_dataset(&frame).expect("el perfil en memoria no debe fallar");
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("perfil.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    let actual = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        fs::metadata(&path).unwrap().len(),
        frame.height(),
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("el perfil del archivo grande no debe fallar");
    // FUN-43: both paths say how many NaN/inf values the statistics left out.
    let non_finite = |profile: &DatasetProfile| {
        profile
            .columns
            .iter()
            .map(|column| column.non_finite_count)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        non_finite(&expected),
        vec![None, Some(1), Some(1), Some(4), None]
    );
    assert_eq!(non_finite(&actual), non_finite(&expected));
    let grande = &expected.columns[0];
    assert_eq!(grande.minimum.as_deref(), Some("9007199254740993"));
    assert_eq!(grande.maximum.as_deref(), Some("9007199254740999"));
    let texto = &expected.columns[4];
    assert!(
        texto.mean.is_some_and(|mean| (mean - 2.5).abs() < 1e-9),
        "{:?}",
        texto.mean
    );
    for (actual, expected) in actual.columns.iter().zip(&expected.columns) {
        assert_eq!(
            (
                &actual.minimum,
                &actual.maximum,
                actual.mean,
                actual.first_quartile,
                actual.third_quartile,
                actual.outlier_count
            ),
            (
                &expected.minimum,
                &expected.maximum,
                expected.mean,
                expected.first_quartile,
                expected.third_quartile,
                expected.outlier_count
            ),
            "{}",
            expected.name
        );
    }
}

/// PROD-04: numbers written with a decimal comma are counted, the same in
/// memory and on a large file, so Review can suggest the import convention.
#[test]
fn comma_decimal_numbers_are_counted_in_both_profiles() {
    for (value, expected) in [
        ("1,5", true),
        ("-2,75", true),
        ("1.234,56", true),
        ("1 234,5", true),
        ("1,234", true),
        ("abc,5", false),
        ("1.5", false),
        ("12.34,5", false),
        ("1,", false),
    ] {
        assert_eq!(is_comma_decimal_number(value), expected, "{value}");
    }
    let frame = df!(
        "importe" => ["1,5", "2,75", "1.234,56", "1.000,00", "3"],
        "nombre" => ["Ana", "Luis", "Eva", "Juan", "Rosa"],
    )
    .unwrap();
    let expected = profile_dataset(&frame).unwrap();
    assert_eq!(expected.columns[0].comma_decimal_count, Some(4));
    assert_eq!(expected.columns[1].comma_decimal_count, Some(0));
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("coma.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    let actual = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        fs::metadata(&path).unwrap().len(),
        frame.height(),
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .unwrap();
    assert_eq!(actual.columns[0].comma_decimal_count, Some(4));
}

/// DAT-06: an edit of the original file that keeps its size is noticed.
#[test]
fn a_same_size_edit_of_the_source_is_noticed() {
    let (path, _, mut dataset) = source_backed_csv_dataset("nombre,valor\nAna,1\nLuis,2\n");
    assert!(current_source_backed_context(&dataset).is_some());
    std::thread::sleep(std::time::Duration::from_millis(20));
    fs::write(&path, "nombre,valor\nEva,1\nLuis,9\n").unwrap();
    assert_eq!(
        fs::metadata(&path).unwrap().len(),
        dataset.file_size_bytes,
        "mismo tamaño"
    );
    assert!(current_source_backed_context(&dataset).is_none());
    let recipe = TransformRecipe {
        renames: vec![RecipeRename {
            from: "nombre".to_owned(),
            to: "cliente".to_owned(),
        }],
        ..TransformRecipe::default()
    };
    let error = apply_recipe_to_dataset(&mut dataset, &recipe).unwrap_err();
    assert!(error.contains("cambió"), "{error}");
}

/// DAT-09: a recipe without steps leaves a large file untouched and does not
/// load it into memory.
#[test]
fn an_empty_recipe_keeps_a_large_file_on_disk() {
    let (_source, _, mut dataset) = source_backed_csv_dataset("nombre,valor\nAna,1\nLuis,2\n");
    assert!(source_backed_projection_recipe_supported(
        &dataset.frame,
        &TransformRecipe::default()
    ));
    let result = apply_recipe_to_dataset(&mut dataset, &TransformRecipe::default())
        .expect("la receta vacía no cambia nada");
    assert!(!result.changed);
    assert!(dataset.source_backed, "el dataset sigue en disco");
}

/// FUN-42 / UX-06: a file compared with its own prepared copy has no
/// conflicts, even when one engine typed the key as Int32 and the other as
/// Int64; a key that is text on one side names both types and the way out.
#[test]
fn comparing_a_file_with_its_prepared_copy_has_no_conflicts() {
    let directory = tempfile::tempdir().unwrap();
    let csv = directory.path().join("ventas.csv");
    fs::write(
        &csv,
        "id,importe,ciudad\n1,1.50,Santiago\n2,2,Moca\n3,10.25,La Vega\n",
    )
    .unwrap();
    let (frame, _) = load_csv(&csv).unwrap();
    let prepared = directory.path().join("preparado.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&prepared).unwrap())
        .finish(&mut written)
        .unwrap();
    let (_compared_directory, compared) =
        persist_delimited_comparison_source_file(&csv, "csv").unwrap();
    let keys = vec!["id".to_owned()];
    let comparison = compare_parquet_sources_with_cancel(
        &prepared,
        "preparado.parquet",
        3,
        &compared,
        "ventas.csv",
        3,
        &keys,
        &|| false,
    )
    .expect("la comparación debe completarse");
    assert_eq!(comparison.matched_key_count, 3);
    assert_eq!(comparison.conflicting_key_count, 0);

    // Int64 on one side, Int32 on the other: the same keys.
    let wide = df!("id" => [1_i64, 2, 3], "v" => ["a", "b", "c"]).unwrap();
    let narrow = df!("id" => [1_i32, 2, 3], "v" => ["a", "b", "c"]).unwrap();
    let write = |name: &str, frame: &DataFrame| {
        let path = directory.path().join(name);
        let mut frame = frame.clone();
        ParquetWriter::new(File::create(&path).unwrap())
            .finish(&mut frame)
            .unwrap();
        path
    };
    let wide_path = write("ancho.parquet", &wide);
    let narrow_path = write("estrecho.parquet", &narrow);
    let comparison = compare_parquet_sources_with_cancel(
        &wide_path,
        "ancho.parquet",
        3,
        &narrow_path,
        "estrecho.parquet",
        3,
        &keys,
        &|| false,
    )
    .expect("Int32 e Int64 son la misma clave");
    assert_eq!(comparison.conflicting_key_count, 0);
    assert_eq!(comparison.matched_key_count, 3);

    let text = df!("id" => ["1", "2", "3"], "v" => ["a", "b", "c"]).unwrap();
    let text_path = write("texto.parquet", &text);
    let error = compare_parquet_sources_with_cancel(
        &wide_path,
        "ancho.parquet",
        3,
        &text_path,
        "texto.parquet",
        3,
        &keys,
        &|| false,
    )
    .unwrap_err();
    assert!(
        error.contains("'id' es un número entero en el dataset activo y texto en el comparado"),
        "{error}"
    );
    assert!(error.contains("Limpiar"), "{error}");
}

/// FUN-41: the result says how the compared file was read.
#[test]
fn the_comparison_says_which_sheet_and_header_it_read() {
    let directory = tempfile::tempdir().unwrap();
    let workbook = directory.path().join("ventas.xlsx");
    let frame = df!("id" => [1_i64, 2], "v" => ["a", "b"]).unwrap();
    export_frame_atomic(&frame, &workbook, ExportFormat::Excel, |_, _| {}, || false).unwrap();
    let note = comparison_reader::compared_source_note(&workbook, "xlsx").expect("nota del libro");
    assert!(note.starts_with("Se comparó la hoja «"), "{note}");
    assert!(note.contains("primera fila como encabezado"), "{note}");
    let csv = directory.path().join("ventas.csv");
    fs::write(&csv, "id,v\n1,a\n").unwrap();
    assert!(comparison_reader::compared_source_note(&csv, "csv")
        .is_some_and(|note| note.contains("primera fila como encabezado")));
    assert!(comparison_reader::compared_source_note(&csv, "parquet").is_none());
}

/// QA-01: every way of reading a compared file stops when the person cancels.
#[test]
fn compared_file_persistence_stops_on_cancellation() {
    let directory = tempfile::tempdir().unwrap();
    let csv = directory.path().join("c.csv");
    fs::write(&csv, "id,v\n1,a\n").unwrap();
    let json = directory.path().join("c.json");
    fs::write(&json, "[{\"id\": 1}]").unwrap();
    let workbook = directory.path().join("c.xlsx");
    let frame = df!("id" => [1_i64]).unwrap();
    export_frame_atomic(&frame, &workbook, ExportFormat::Excel, |_, _| {}, || false).unwrap();
    let cancelled = || true;
    assert_eq!(
        persist_delimited_comparison_source_file_with_cancel(
            &csv,
            crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
            cancelled
        )
        .unwrap_err(),
        OPERATION_CANCELLED_MESSAGE
    );
    assert_eq!(
        persist_json_comparison_source_file_with_cancel(&json, cancelled).unwrap_err(),
        OPERATION_CANCELLED_MESSAGE
    );
    assert_eq!(
        persist_spreadsheet_comparison_source_file_with_cancel(&workbook, "xlsx", cancelled)
            .unwrap_err(),
        OPERATION_CANCELLED_MESSAGE
    );
    assert_eq!(
        persist_comparison_source_file_with_cancel(&csv, &cancelled).unwrap_err(),
        OPERATION_CANCELLED_MESSAGE
    );
}

/// QA-17: exporting a large file without loading it (DuckDB, `all_varchar`)
/// keeps leading zeros and long codes exactly as written, in CSV, CSV for
/// Excel and SQL.
#[test]
fn source_backed_exports_keep_leading_zeros_and_long_codes() {
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let source = directory.path().join("codigos.csv");
    fs::write(
        &source,
        "codigo,cuenta,importe\n00123,0012345678901234567890,1.50\n007,0000000000000000001,2\n",
    )
    .unwrap();
    let size = fs::metadata(&source).unwrap().len();

    let csv = directory.path().join("salida.csv");
    export_source_backed_csv_atomic(
        &source,
        size,
        test_source_format(&source),
        &csv,
        |_, _| {},
        || false,
    )
    .expect("CSV source-backed");
    let excel = directory.path().join("salida-excel.csv");
    export_source_backed_delimited_atomic(
        &source,
        size,
        test_source_format(&source),
        &excel,
        true,
        |_, _| {},
        || false,
    )
    .expect("CSV para Excel source-backed");
    let sql = directory.path().join("salida.sql");
    export_source_backed_sql_atomic(
        &source,
        size,
        test_source_format(&source),
        &sql,
        |_, _| {},
        || false,
    )
    .expect("SQL source-backed");

    for path in [&csv, &excel, &sql] {
        let text = fs::read_to_string(path).unwrap();
        for code in [
            "00123",
            "007",
            "0012345678901234567890",
            "0000000000000000001",
            "1.50",
        ] {
            assert!(
                text.contains(code),
                "{} perdió {code}:\n{text}",
                path.display()
            );
        }
    }
}

/// COD-17: an error in one column comes back with its own message and the
/// remaining columns are not profiled.
#[test]
fn parallel_profile_returns_the_first_error_and_stops_the_queue() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let columns = (0..40)
        .map(|index| {
            Series::new(format!("c{index}").into(), vec![index as i64; 1_000]).into_column()
        })
        .collect::<Vec<_>>();
    let frame = DataFrame::new(1_000, columns).unwrap();
    let checks = AtomicUsize::new(0);
    // The first cancellation check succeeds; every later one fails.
    let is_cancelled = || checks.fetch_add(1, Ordering::SeqCst) > 0;
    let error = profile_dataset_with_progress(
        &frame,
        |_, _| {},
        is_cancelled,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect_err("el fallo inyectado debe devolverse");
    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
}

/// REN-12: identical rows across more than one read chunk are counted
/// exactly, and the distinct list stays at one value.
#[test]
fn duplicate_fingerprint_buckets_count_identical_rows_across_chunks() {
    use std::io::Write as _;
    let directory = tempfile::tempdir().unwrap();
    let bucket = directory.path().join("bucket.bin");
    let mut writer = std::io::BufWriter::new(File::create(&bucket).unwrap());
    let identical = 0x1234_u128.to_le_bytes();
    for _ in 0..5_000_000 {
        writer.write_all(&identical).unwrap();
    }
    for value in [7_u128, 8, 7] {
        writer.write_all(&value.to_le_bytes()).unwrap();
    }
    writer.flush().unwrap();
    drop(writer);
    let duplicates = count_normalized_duplicate_fingerprints(&[bucket], &|| false).unwrap();
    // 5,000,003 rows with three distinct values.
    assert_eq!(duplicates, 5_000_000);
}

/// QA-44: a CSV written with a decimal comma and day/month dates, loaded and
/// read with the conventions of a saved import profile, gives the numbers and
/// dates and matches the profile's schema.
#[test]
fn a_saved_import_profile_applies_comma_decimals_and_day_month_dates_to_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("ventas-es.csv");
    fs::write(
        &path,
        "importe,fecha\n\"1.234,56\",01/02/2025\n\"2,5\",31/12/2024\n\"-10,00\",15/06/2025\n",
    )
    .unwrap();
    let profile = ImportProfile {
        version: 1,
        format: "csv".to_owned(),
        sheet_name: None,
        header_mode: Some(SpreadsheetHeaderMode::FirstRow),
        date_convention: Some(ImportDateConvention::Dmy),
        number_convention: Some(ImportNumberConvention::CommaDecimalDotGrouping),
        schema: vec![
            ImportProfileColumn {
                name: "importe".to_owned(),
                data_type: "f64".to_owned(),
            },
            ImportProfileColumn {
                name: "fecha".to_owned(),
                data_type: "date".to_owned(),
            },
        ],
    };

    let (frame, _) =
        load_dataset_with_progress(&path, |_, _| {}, || false).expect("el CSV debe cargarse");
    let converted = import_conventions::apply_import_conventions(
        &frame,
        profile.date_convention,
        profile.number_convention,
        || false,
    )
    .expect("las convenciones del perfil deben aplicarse");

    let amounts = converted.column("importe").unwrap().f64().unwrap();
    assert_eq!(amounts.get(0), Some(1234.56));
    assert_eq!(amounts.get(1), Some(2.5));
    assert_eq!(amounts.get(2), Some(-10.0));
    let dates = converted
        .column("fecha")
        .unwrap()
        .cast(&DataType::String)
        .unwrap();
    let dates = dates.str().unwrap();
    assert_eq!(dates.get(0), Some("2025-02-01"));
    assert_eq!(dates.get(1), Some("2024-12-31"));
    assert_eq!(import_profile_schema_mismatch(&profile, &converted), None);
}

/// FUN-47: filling with «Desconocido» skips emails, names, phones and
/// identifiers, as the one-click proposal does.
#[test]
fn categorical_fill_leaves_personal_and_identifier_columns_alone() {
    let frame = df![
        "estado" => [Some("ok"), None, Some("ok")],
        "correo" => [Some("a@b.c"), None, Some("c@d.e")],
        "cliente_id" => [Some("C1"), None, Some("C3")],
        "nombre" => [Some("Ana"), None, Some("Luis")]
    ]
    .unwrap();
    let (cleaned, _, changed_cells, changed_columns) =
        impute_categorical_values_in_frame(&frame, &HashSet::new()).unwrap();
    assert_eq!(changed_cells, 1);
    assert_eq!(
        changed_columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["estado"]
    );
    for untouched in ["correo", "cliente_id", "nombre"] {
        assert_eq!(
            cleaned.column(untouched).unwrap().null_count(),
            1,
            "{untouched}"
        );
    }
}

/// FUN-76: edge cases of rules that compare values. `column_compare` treats
/// -0.0 and 0.0 as equal and NaN as equal to nothing; `monotonic` skips gaps
/// without restarting; `unique_together` counts two empty keys as the same
/// combination, as in both evaluation paths.
#[test]
fn row_rules_have_one_semantics_for_gaps_signed_zero_and_nan() {
    let frame = df![
        "a" => &[0.0_f64, f64::NAN, 1.0],
        "b" => &[-0.0_f64, f64::NAN, 1.0]
    ]
    .unwrap();
    let mut equal = quality_rule("a", QualityRuleKind::ColumnCompare);
    equal.columns = Some(vec!["a".to_owned(), "b".to_owned()]);
    equal.operator = Some(QualityComparison::Eq);
    let result = evaluate_quality_rules(&frame, &[equal]).unwrap();
    assert_eq!(
        result.rules[0].invalid_count, 1,
        "solo la fila NaN no es igual"
    );

    let gaps = df!["v" => &[Some(5_i64), None, Some(3)]].unwrap();
    let mut increasing = quality_rule("v", QualityRuleKind::Monotonic);
    increasing.direction = Some(QualityMonotonicDirection::Increasing);
    let result = evaluate_quality_rules(&gaps, &[increasing]).unwrap();
    assert_eq!(result.rules[0].invalid_count, 1);

    let keys = df!["x" => &[None::<&str>, None], "y" => &[Some("a"), Some("a")]].unwrap();
    let mut together = quality_rule("x", QualityRuleKind::UniqueTogether);
    together.columns = Some(vec!["x".to_owned(), "y".to_owned()]);
    let result = evaluate_quality_rules(&keys, &[together]).unwrap();
    assert_eq!(result.rules[0].invalid_count, 1);
}

/// COD-16: free-text fields that the budget used to skip are counted too.
#[test]
fn quality_payload_budget_counts_baseline_dates_and_nested_rules() {
    let huge = "x".repeat(1024 * 1024);
    let mut drift = quality_rule("monto", QualityRuleKind::DistributionDrift);
    drift.baseline = Some(vec![huge.clone()]);
    assert!(validate_quality_rules_payload(&[drift]).is_err());

    let mut dates = quality_rule("fecha", QualityRuleKind::DateRange);
    dates.min_date = Some(huge.clone());
    assert!(validate_quality_rules_payload(&[dates]).is_err());

    let mut nested = quality_rule("estado", QualityRuleKind::Conditional);
    let mut then = quality_rule("monto", QualityRuleKind::DistributionDrift);
    then.baseline = Some(vec![huge]);
    nested.then = Some(Box::new(then));
    assert!(validate_quality_rules_payload(&[nested]).is_err());

    assert!(
        validate_quality_rules_payload(&[quality_rule("monto", QualityRuleKind::NotNull)]).is_ok()
    );
}

/// REN-11: `cargo test --release --lib -- --ignored quality_reference_bench --nocapture`
#[test]
#[ignore = "medición de rendimiento"]
fn quality_reference_bench() {
    let rows = 2_000_000_i64;
    let frame = df![
        "cliente" => (0..rows).map(|row| row % 5_000).collect::<Vec<_>>(),
        "estado" => (0..rows).map(|row| format!("e{}", row % 1_500)).collect::<Vec<_>>()
    ]
    .unwrap();
    let mut referential = quality_rule("cliente", QualityRuleKind::ReferentialIntegrity);
    referential.columns = Some(vec!["cliente".to_owned()]);
    referential.reference_values = Some((0..120).map(|value| value.to_string()).collect());
    referential.max_invalid_pct = Some(100.0);
    let mut allowed = quality_rule("estado", QualityRuleKind::AllowedValues);
    allowed.values = Some((0..120).map(|value| format!("e{value}")).collect());
    allowed.max_invalid_pct = Some(100.0);
    let started = std::time::Instant::now();
    let result = evaluate_quality_rules(&frame, &[referential, allowed]).unwrap();
    println!(
        "REN-11: {} ms (inválidos {} y {})",
        started.elapsed().as_millis(),
        result.rules[0].invalid_count,
        result.rules[1].invalid_count
    );
}

/// FUN-57: «convertir a número» never rounds a long code or a long fraction,
/// and converts a long decimal that f64 holds exactly (REN-14: vmCloud).
#[test]
fn numeric_cast_keeps_values_that_f64_cannot_hold_as_text() {
    let frame = df![
        "referencia" => &["12345678901234567890", "12345678901234567891"],
        "precio" => &["1.5", "2.25"],
        "minimo" => &["0.000123", "0.5"],
        "largo" => &["3.14159265358979323", "1.0"],
        "medida" => &["54.88135039273247", "0.7151893663724195"]
    ]
    .unwrap();
    let names = ["referencia", "precio", "minimo", "largo", "medida"].map(str::to_owned);
    let (cast, typed) = cast_fully_numeric_columns(&frame, &names).unwrap();
    assert_eq!(
        cast.column("referencia").unwrap().dtype(),
        &DataType::String
    );
    assert_eq!(cast.column("largo").unwrap().dtype(), &DataType::String);
    assert_eq!(cast.column("precio").unwrap().dtype(), &DataType::Float64);
    assert_eq!(cast.column("minimo").unwrap().dtype(), &DataType::Float64);
    assert_eq!(cast.column("medida").unwrap().dtype(), &DataType::Float64);
    assert_eq!(
        cast.column("medida").unwrap().f64().unwrap().get(0),
        Some(54.88135039273247)
    );
    assert_eq!(typed, 3);
}

/// FUN-58: removing accents keeps Japanese, Korean or Devanagari text intact
/// and recomposes what it keeps; the large-file path follows the same rule.
#[test]
fn removing_accents_only_touches_latin_greek_and_cyrillic_text() {
    assert_eq!(normalize_text_value("Canción Ñandú", true), "cancion nandu");
    assert_eq!(normalize_text_value("がっこう", true), "がっこう");
    assert_eq!(normalize_text_value("한국어", true), "한국어");
    assert_eq!(normalize_text_value("हिन्दी", true), "हिन्दी");
    assert_eq!(
        normalize_column_name("がっこう"),
        normalize_column_name("がっこう")
    );
    assert!(normalize_column_name("がっこう").contains('が'));
}

/// FUN-59: a UTF-16 CSV (Excel «Unicode text») or a binary file gets a clear
/// message instead of an offer to read it as Windows-1252.
#[test]
fn utf16_and_binary_files_are_not_offered_as_windows_1252() {
    let directory = tempfile::tempdir().unwrap();
    let utf16 = directory.path().join("unicode.csv");
    let mut bytes = vec![0xFF, 0xFE];
    for unit in "nombre,ciudad\nJosé,Moca\n".encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    fs::write(&utf16, &bytes).unwrap();
    let error = read_utf8_delimited_sample_with_cancel(&utf16, || false).unwrap_err();
    assert!(!error.starts_with(LEGACY_ENCODING_PREFIX), "{error}");
    assert!(error.contains("UTF-16"), "{error}");

    let latin = directory.path().join("latin.csv");
    fs::write(&latin, b"nombre\nJos\xe9\n").unwrap();
    let error = read_utf8_delimited_sample_with_cancel(&latin, || false).unwrap_err();
    assert!(error.starts_with(LEGACY_ENCODING_PREFIX), "{error}");
}

/// FUN-60: a «;» file with one irregular row, and a header-only «;» file,
/// are detected with «;».
#[test]
fn delimiter_detection_tolerates_one_irregular_row_and_header_only_files() {
    let directory = tempfile::tempdir().unwrap();
    let irregular = directory.path().join("irregular.csv");
    fs::write(
        &irregular,
        "a;b;c\n1;2;3\n4;5;6;7\n8;9;10\n11;12;13\n14;15;16\n",
    )
    .unwrap();
    assert_eq!(detect_delimiter(&irregular, "csv").unwrap(), b';');
    let header = directory.path().join("cabecera.csv");
    fs::write(&header, "a;b;c\n").unwrap();
    assert_eq!(detect_delimiter(&header, "csv").unwrap(), b';');
    let comma = directory.path().join("coma.csv");
    fs::write(&comma, "a,b\n1,2\n").unwrap();
    assert_eq!(detect_delimiter(&comma, "csv").unwrap(), b',');
}

/// FUN-61: a DuckDB failure keeps its cause and cancellation stays as is.
#[test]
fn duckdb_execution_errors_keep_their_cause() {
    assert_eq!(
        duckdb_execution_error(OPERATION_CANCELLED_MESSAGE.to_owned()),
        OPERATION_CANCELLED_MESSAGE
    );
    assert_eq!(
        duckdb_execution_error("No space left on device".to_owned()),
        "DuckDB no pudo ejecutar la consulta: No space left on device"
    );
}

/// FUN-62: rows trimmed and rows filled are different rows; the plan counts
/// both, and a row touched by both steps once.
#[test]
fn safe_plan_counts_the_union_of_trimmed_and_filled_rows() {
    let frame = df![
        "estado" => &[Some(" ok "), Some("ok "), Some("ok"), Some("ok"), Some(" no"), Some("no")],
        "zona" => &[Some("n"), Some("n"), None, None, None, Some("s")]
    ]
    .unwrap();
    let plan = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        false,
        false,
        true,
        None,
        None,
        None,
        &[],
    )
    .unwrap();
    // Trimmed: rows 0, 1 and 4; filled: rows 2, 3 and 4.
    assert_eq!(plan.affected_row_count, 5);
}

/// DAT-14: a `.pbids` the person already had is never replaced.
#[test]
fn power_bi_data_source_does_not_replace_a_foreign_pbids() {
    let directory = tempfile::tempdir().unwrap();
    let export = directory.path().join("ventas.csv");
    fs::write(&export, "a\n1\n").unwrap();
    let own = directory.path().join("ventas.pbids");
    fs::write(&own, "mío").unwrap();
    let written = write_power_bi_data_source(&export, "{\"version\":\"0.1\"}").unwrap();
    assert_eq!(written, directory.path().join("ventas-columnia.pbids"));
    assert_eq!(fs::read_to_string(&own).unwrap(), "mío");
    // Its own earlier file (same content) is reused under the plain name.
    fs::remove_file(&own).unwrap();
    let first = write_power_bi_data_source(&export, "x").unwrap();
    assert_eq!(first, own);
    assert_eq!(write_power_bi_data_source(&export, "x").unwrap(), own);
}

#[test]
fn conflict_pages_between_parquet_walk_the_same_list_in_order() {
    // REN-08: a page stops once it is full and skips the earlier conflicts by
    // their markers; chained pages must still give the whole list, in order,
    // also when the compared file stores its rows in another order.
    let ids = (0..5_000_i64).collect::<Vec<_>>();
    let current_values = ids.iter().map(|id| id * 10).collect::<Vec<_>>();
    let compared_ids = ids.iter().rev().copied().collect::<Vec<_>>();
    let compared_values = compared_ids
        .iter()
        .map(|id| if id % 7 == 0 { id * 10 + 1 } else { id * 10 })
        .collect::<Vec<_>>();
    let current = df!("id" => &ids, "value" => &current_values).expect("frame activo");
    let compared =
        df!("id" => &compared_ids, "value" => &compared_values).expect("frame comparado");
    let (_current_directory, current_path) =
        persist_comparison_snapshot(&current).expect("snapshot activo");
    let (_compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("snapshot comparado");
    let key = ["id".to_owned()];
    let shared = ["id".to_owned(), "value".to_owned()];
    let page = |offset, limit| {
        collect_key_conflicts_page_between_parquet_with_cancel(
            ParquetComparisonSource {
                path: &current_path,
                row_count: current.height(),
            },
            ParquetComparisonSource {
                path: &compared_path,
                row_count: compared.height(),
            },
            &key,
            &shared,
            offset,
            limit,
            &|| false,
        )
        .expect("página de conflictos")
    };
    let (all, all_has_next) = page(0, 10_000);
    let expected = ids.iter().filter(|id| *id % 7 == 0).count();
    assert_eq!((all.len(), all_has_next), (expected, false));
    let mut chained = Vec::new();
    let mut offset = 0;
    loop {
        let (rows, has_next) = page(offset, 100);
        offset += rows.len();
        chained.extend(rows);
        if !has_next {
            break;
        }
    }
    let indexes = |rows: &[KeyConflictRows]| {
        rows.iter()
            .map(|row| (row.current_row_index, row.compared_row_index))
            .collect::<Vec<_>>()
    };
    assert_eq!(indexes(&chained), indexes(&all));
    let (last, last_has_next) = page(expected - 1, 1);
    assert_eq!((last.len(), last_has_next), (1, false));
}

#[test]
fn disk_backed_conflict_pages_from_the_index_match_the_full_walk() {
    // REN-08: the first page builds the conflict index and the next ones read
    // it; chained small pages give the same conflicts as one large page.
    let mut csv = String::from("id,city\n");
    let mut compared_ids = Vec::new();
    let mut compared_cities = Vec::new();
    for id in 0..600 {
        csv.push_str(&format!("{id},Ciudad {id}\n"));
    }
    for id in (0..600).rev() {
        compared_ids.push(id.to_string());
        compared_cities.push(if id % 5 == 0 {
            format!("Otra {id}")
        } else {
            format!("Ciudad {id}")
        });
    }
    let current_path = temporary_csv(&csv);
    let compared = df!["id" => &compared_ids, "city" => &compared_cities].expect("comparado");
    let (_compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("snapshot comparado");
    let (current_frame, _, current_row_count) =
        source_backed_load(&current_path, "csv", || false).expect("fuente source-backed");
    let state = DatasetState::default();
    *state.current.lock().expect("estado activo") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: fs::metadata(&current_path).expect("metadatos").len(),
        row_count: current_row_count,
        frame: current_frame,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("historial diferido"),
    });
    let page = |offset, limit| {
        disk_backed_conflict_page(
            &state,
            &compared_path,
            compared.height(),
            &["id".to_owned()],
            offset,
            limit,
        )
        .expect("página")
        .expect("ruta diferida")
    };
    let keys = |page: &DatasetConflictPage| {
        page.conflicts
            .iter()
            .map(|conflict| (conflict.key.clone(), conflict.cells[0].compared.clone()))
            .collect::<Vec<_>>()
    };
    let chain = |limit| {
        let mut all = Vec::new();
        let mut offset = 0;
        loop {
            let next = page(offset, limit);
            offset += next.conflicts.len();
            all.extend(keys(&next));
            if !next.has_next {
                break all;
            }
        }
    };
    let by_fifty = chain(MAX_CONFLICT_PREVIEW);
    assert_eq!(by_fifty.len(), 120);
    assert_eq!(chain(7), by_fifty);
    assert_eq!(
        by_fifty[0],
        (vec![Some("0".to_owned())], Some("Otra 0".to_owned()))
    );
    assert!(page(500, 10).conflicts.is_empty());
}

#[test]
fn conflict_pages_read_scattered_compared_rows_in_page_order() {
    // AUD-038: the compared rows of a page are read sorted and in runs, but
    // the page keeps the order of the conflicts and every row its own values,
    // also when the compared rows are far apart (several runs) and out of order.
    const ROWS: usize = 40_000;
    let mut csv = String::from("id,city\n");
    for id in 0..ROWS {
        csv.push_str(&format!("{id},Ciudad {id}\n"));
    }
    let compared_ids = (0..ROWS).map(|row| (row * 7919) % ROWS).collect::<Vec<_>>();
    let compared_cities = compared_ids
        .iter()
        .map(|id| {
            if id % 1000 == 0 {
                format!("Otra {id}")
            } else {
                format!("Ciudad {id}")
            }
        })
        .collect::<Vec<_>>();
    let compared_keys = compared_ids
        .iter()
        .map(|id| id.to_string())
        .collect::<Vec<_>>();
    let current_path = temporary_csv(&csv);
    let compared = df!["id" => &compared_keys, "city" => &compared_cities].expect("comparado");
    let (_compared_directory, compared_path) =
        persist_comparison_snapshot(&compared).expect("snapshot comparado");
    let (current_frame, _, current_row_count) =
        source_backed_load(&current_path, "csv", || false).expect("fuente source-backed");
    let state = DatasetState::default();
    *state.current.lock().expect("estado activo") = Some(LoadedDataset {
        source_path: Some(current_path.path_buf()),
        file_name: "current.csv".to_owned(),
        file_size_bytes: fs::metadata(&current_path).expect("metadatos").len(),
        row_count: current_row_count,
        frame: current_frame,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("historial diferido"),
    });
    let page = disk_backed_conflict_page(
        &state,
        &compared_path,
        compared.height(),
        &["id".to_owned()],
        0,
        50,
    )
    .expect("página")
    .expect("ruta diferida");
    // Conflicts come in current-row order: ids 0, 1000, 2000, ...
    assert_eq!(page.conflicts.len(), 40);
    assert!(!page.has_next);
    for (position, conflict) in page.conflicts.iter().enumerate() {
        let id = position * 1000;
        assert_eq!(conflict.key, vec![Some(id.to_string())]);
        assert_eq!(conflict.cells[0].current, Some(format!("Ciudad {id}")));
        assert_eq!(conflict.cells[0].compared, Some(format!("Otra {id}")));
    }
    let compared_rows = (0..40)
        .map(|position| {
            compared_ids
                .iter()
                .position(|value| *value == position * 1000)
                .unwrap()
        })
        .collect::<Vec<_>>();
    let (min, max) = (
        compared_rows.iter().min().unwrap(),
        compared_rows.iter().max().unwrap(),
    );
    assert!(max - min > 2 * LOCAL_QUERY_BLOCK_ROWS);
    assert!(compared_rows.windows(2).any(|pair| pair[0] > pair[1]));
}

#[test]
fn compared_row_spans_group_rows_within_a_block() {
    let spans =
        compared_row_spans([40_000, 5, 7, 5, LOCAL_QUERY_BLOCK_ROWS + 5, 40_010].into_iter());
    assert_eq!(
        spans,
        vec![(5, 3), (LOCAL_QUERY_BLOCK_ROWS + 5, 1), (40_000, 11)]
    );
}

#[test]
fn source_backed_numeric_typing_matches_the_in_memory_plan() {
    // REN-01: typing numbers on disk follows `cast_fully_numeric_columns`:
    // after trimming and «sin dato», whole numbers, whole numbers written as
    // decimals and decimals are typed; codes with a leading zero and mixed
    // columns stay text.
    let path = temporary_csv(
        "entero,decimal,entero_decimal,codigo,mezcla,con_marcador\n\
         5,35.79,10.0,007,1,4\n\
         \" +7 \",1.5,1e+05,12,abc,N/A\n\
         10,2,3,3,2,6\n\
         10,2,3,3,2,6\n",
    );
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "tipado.csv".to_owned(),
        file_size_bytes: fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let columns = [
        "entero",
        "decimal",
        "entero_decimal",
        "codigo",
        "mezcla",
        "con_marcador",
    ]
    .map(str::to_owned);
    let expected = safe_corrected_plan_frame(
        &source_frame,
        true,
        false,
        true,
        true,
        false,
        None,
        Some(&columns),
        None,
        &[],
    )
    .expect("el plan en memoria debe aplicarse");
    let cancellation = PrepareCancellation::disabled();
    let result = source_backed_safe_corrections_with_cancellation(
        &mut dataset,
        true,
        false,
        true,
        true,
        Some(&columns),
        None,
        None,
        &cancellation,
        &mut |_, _| {},
        &[],
    )
    .expect("el plan en disco debe aplicarse")
    .expect("el CSV debe procesarse en disco");
    let output = read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
        .expect("el resultado Parquet debe leerse");

    assert_eq!(result.typed_column_count, 4);
    assert_eq!(result.typed_column_count, expected.typed_column_count);
    assert_eq!(result.removed_row_count, 1);
    for name in ["entero", "entero_decimal", "con_marcador"] {
        assert_eq!(
            output.column(name).unwrap().dtype(),
            &DataType::Int64,
            "{name}"
        );
    }
    assert_eq!(
        output.column("decimal").unwrap().dtype(),
        &DataType::Float64
    );
    assert_eq!(output.column("codigo").unwrap().dtype(), &DataType::String);
    assert_eq!(output.column("mezcla").unwrap().dtype(), &DataType::String);
    assert!(output.equals_missing(&expected.frame));
}

#[test]
fn source_backed_dates_and_fills_match_the_in_memory_plan() {
    // REN-14: on a large file dates and filled gaps run on disk, after the
    // DuckDB corrections, with the rules of the in-memory plan.
    let path = temporary_csv(
        "momento,dia,mala,zona,unidades,precio\n\
         13/01/2024 10:30,02/03/2024,01/02/2024,norte,5,1.5\n\
         14/01/2024 11:00,03/03/2024,99/99/2024,,N/A,2.25\n\
         15/01/2024 12:15,,05/02/2024,norte,7,\n\
         16/01/2024 09:00,04/03/2024,06/02/2024,sur,,4\n\
         17/01/2024 08:45,05/03/2024,07/02/2024,norte,9,5.5\n",
    );
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "fechas.csv".to_owned(),
        file_size_bytes: fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let dates = ["momento", "dia", "mala"].map(|column| DateColumnPlan {
        column: column.to_owned(),
        order: "dmy".to_owned(),
    });
    let cast = ["unidades".to_owned(), "precio".to_owned()];
    let fill = [
        "zona".to_owned(),
        "unidades".to_owned(),
        "precio".to_owned(),
    ];
    let expected = safe_corrected_plan_frame(
        &source_frame,
        true,
        false,
        true,
        false,
        true,
        Some(&fill),
        Some(&cast),
        Some(&dates),
        &[],
    )
    .expect("el plan en memoria debe aplicarse");
    let result = source_backed_safe_corrections_with_cancellation(
        &mut dataset,
        true,
        false,
        true,
        false,
        Some(&cast),
        Some(&dates),
        Some(&fill),
        &PrepareCancellation::disabled(),
        &mut |_, _| {},
        &[],
    )
    .expect("el plan en disco debe aplicarse")
    .expect("el CSV debe procesarse en disco");
    let output = read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
        .expect("el resultado Parquet debe leerse");

    assert_eq!(result.dated_column_count, 2);
    assert_eq!(result.dated_column_count, expected.dated_column_count);
    assert_eq!(result.typed_column_count, expected.typed_column_count);
    assert_eq!(result.imputed_cell_count, expected.imputed_cell_count);
    assert_eq!(
        output.column("momento").unwrap().dtype(),
        &DataType::Datetime(TimeUnit::Milliseconds, None)
    );
    assert_eq!(output.column("dia").unwrap().dtype(), &DataType::Date);
    assert_eq!(output.column("mala").unwrap().dtype(), &DataType::String);
    assert!(output.equals_missing(&expected.frame));
}

#[test]
fn a_stage_that_changes_nothing_adds_no_version_on_disk() {
    // AUD-016: a column with leading zeros marked to convert is not typed, so
    // with no other change the plan publishes nothing and keeps the source.
    let (_path, _, mut dataset) = source_backed_csv_dataset(
        "codigo,zona
007,norte
012,sur
003,este
",
    );
    let source_before = dataset.source_path.clone();
    let revision_before = dataset.history.revision;
    let cast = ["codigo".to_owned()];
    let result = source_backed_safe_corrections_with_cancellation(
        &mut dataset,
        false,
        false,
        false,
        false,
        Some(&cast),
        None,
        None,
        &PrepareCancellation::disabled(),
        &mut |_, _| {},
        &[],
    )
    .expect("el plan en disco debe aplicarse")
    .expect("el CSV debe procesarse en disco");

    assert_eq!(result.typed_column_count, 0);
    assert_eq!(result.changed_cell_count, 0);
    assert_eq!(dataset.source_path, source_before);
    assert_eq!(dataset.history.revision, revision_before);
    assert!(dataset.history.entries.is_empty());
}

#[test]
fn the_gap_stage_computes_every_median_in_one_duckdb_query() {
    // AUD-035: k columns to fill cost one DuckDB query, not k, and fill the
    // same values as the in-memory plan.
    let path = temporary_csv(
        "cantidad_a,cantidad_b,cantidad_c,cantidad_d,zona
1,10,1.5,5,x
N/A,20,N/A,6,N/A
3,N/A,2.5,N/A,x
4,40,3.5,8,y
5,50,4.5,9,x
6,N/A,5.5,N/A,z
",
    );
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let mut dataset = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "huecos.csv".to_owned(),
        file_size_bytes: fs::metadata(&path).expect("la fuente debe existir").len(),
        row_count,
        frame: schema,
        source_backed: true,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::deferred().expect("el historial debe inicializarse"),
    };
    let cast = ["cantidad_a", "cantidad_b", "cantidad_c", "cantidad_d"].map(str::to_owned);
    let fill = [
        "cantidad_a",
        "cantidad_b",
        "cantidad_c",
        "cantidad_d",
        "zona",
    ]
    .map(str::to_owned);
    let expected = safe_corrected_plan_frame(
        &source_frame,
        true,
        false,
        true,
        false,
        true,
        Some(&fill),
        Some(&cast),
        None,
        &[],
    )
    .expect("el plan en memoria debe aplicarse");
    let result = source_backed_safe_corrections_with_cancellation(
        &mut dataset,
        true,
        false,
        true,
        false,
        Some(&cast),
        None,
        Some(&fill),
        &PrepareCancellation::disabled(),
        &mut |_, _| {},
        &[],
    )
    .expect("el plan en disco debe aplicarse")
    .expect("el CSV debe procesarse en disco");
    let output = read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
        .expect("el resultado Parquet debe leerse");

    let queries = crate::duckdb_query::LOWER_MEDIAN_QUERIES
        .lock()
        .unwrap()
        .iter()
        .filter(|columns| columns.iter().any(|name| name.starts_with("cantidad_")))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        queries.len(),
        1,
        "{:?}",
        crate::duckdb_query::LOWER_MEDIAN_QUERIES.lock().unwrap()
    );
    assert_eq!(queries[0].len(), 4);
    assert_eq!(result.imputed_cell_count, expected.imputed_cell_count);
    assert!(output.equals_missing(&expected.frame));
}

#[test]
fn parquet_lower_median_matches_the_in_memory_imputation() {
    // AUD-025: the SQL median that fills gaps on disk is the lower median that
    // `impute_missing_values_in_columns` writes in memory.
    let directory = tempfile::tempdir().expect("se debe crear la carpeta temporal");
    let integer_cases: [&[Option<i64>]; 5] = [
        &[Some(3), None, Some(1), Some(2)],
        &[Some(4), Some(1), None, Some(3), Some(2)],
        &[Some(-5), Some(i64::MAX), None, Some(0), Some(7), Some(7)],
        &[None, None, None],
        &[Some(9), Some(8)],
    ];
    let number_cases: [&[Option<f64>]; 7] = [
        &[Some(2.5), None, Some(1.5), Some(0.5)],
        &[Some(4.0), Some(1.0), None, Some(3.0), Some(2.0)],
        &[Some(f64::NAN), Some(1.0), None, Some(3.0)],
        &[
            Some(f64::INFINITY),
            Some(f64::NEG_INFINITY),
            Some(5.0),
            None,
        ],
        &[Some(f64::NAN), Some(f64::INFINITY), None],
        &[None, None],
        &[Some(1.0), Some(2.0)],
    ];
    let mut checked = 0;
    for (index, case) in integer_cases.iter().enumerate() {
        let frame =
            DataFrame::new(case.len(), vec![Column::new("v".into(), case.to_vec())]).unwrap();
        let (filled, ..) = impute_missing_values_in_columns(&frame, None).unwrap();
        let path = directory.path().join(format!("entero-{index}.parquet"));
        let mut written = frame.clone();
        ParquetWriter::new(File::create(&path).unwrap())
            .finish(&mut written)
            .unwrap();
        let sql = crate::duckdb_query::parquet_lower_median_integer(&path, "v", None).unwrap();
        match sql {
            Some(median) => {
                let position = case.iter().position(Option::is_none).unwrap();
                assert_eq!(
                    filled.column("v").unwrap().i64().unwrap().get(position),
                    Some(median)
                );
            }
            None => assert!(filled.equals_missing(&frame), "caso entero {index}"),
        }
        checked += 1;
    }
    for (index, case) in number_cases.iter().enumerate() {
        let frame =
            DataFrame::new(case.len(), vec![Column::new("v".into(), case.to_vec())]).unwrap();
        let (filled, ..) = impute_missing_values_in_columns(&frame, None).unwrap();
        let path = directory.path().join(format!("numero-{index}.parquet"));
        let mut written = frame.clone();
        ParquetWriter::new(File::create(&path).unwrap())
            .finish(&mut written)
            .unwrap();
        let sql = crate::duckdb_query::parquet_lower_median_number(&path, "v", None).unwrap();
        match sql {
            Some(median) => {
                let position = case.iter().position(Option::is_none).unwrap();
                let memory = filled.column("v").unwrap().f64().unwrap().get(position);
                assert_eq!(memory, Some(median), "caso decimal {index}");
            }
            None => assert!(filled.equals_missing(&frame), "caso decimal {index}"),
        }
        checked += 1;
    }
    // No rows: nothing to fill on either path.
    let empty = DataFrame::new(0, vec![Column::new("v".into(), Vec::<i64>::new())]).unwrap();
    let path = directory.path().join("vacio.parquet");
    let mut written = empty.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    assert_eq!(
        crate::duckdb_query::parquet_lower_median_integer(&path, "v", None).unwrap(),
        None
    );
    assert_eq!(checked, 12);
}

#[test]
fn explore_reads_the_profile_copy_of_an_unchanged_large_csv() {
    // REN-14: Explorar reuses the profile's Parquet copy instead of parsing the
    // CSV again; the panel is the same, and a changed file is read again.
    let path =
        temporary_csv("zona,importe\nnorte,10\nsur,20\nnorte,30\neste,40\nnorte,50\nsur,60\n");
    let size = fs::metadata(&path).expect("fuente").len();
    let (_, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse en disco");
    let profile = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    let snapshot = cached_profile_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
    )
    .expect("la copia queda en caché");
    let layout = explore::ExploreLayout::default();
    let from_copy =
        explore::explore_panel(parquet_scan(&snapshot).unwrap(), &profile, &[], &layout)
            .expect("Explorar sobre la copia");
    let from_csv = explore::explore_panel(
        delimited_scan_with_header(&path, "csv", true).unwrap(),
        &profile,
        &[],
        &layout,
    )
    .expect("Explorar sobre el CSV");
    assert_eq!(
        serde_json::to_value(&from_copy).unwrap(),
        serde_json::to_value(&from_csv).unwrap()
    );

    fs::write(&path, "zona,importe\nnorte,10\n").expect("cambiar la fuente");
    assert!(cached_profile_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' }
    )
    .is_none());
}

#[test]
fn the_first_version_of_a_large_csv_reuses_the_profile_copy() {
    // REN-14: the history's starting point is the profile's Parquet copy of
    // the unchanged CSV, with the same content as reading the CSV again.
    let path = temporary_csv("zona,importe\nnorte,10\nsur,\nnorte,30\n");
    let size = fs::metadata(&path).expect("fuente").len();
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe abrirse en disco");
    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    let history = HistoryManager::new(&schema).expect("el historial debe inicializarse");
    let from_csv = prepare_source_backed_baseline_snapshot(&history, &path, format, || false)
        .expect("versión de partida desde el CSV");
    profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        size,
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    let cached = cached_profile_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
    )
    .expect("la copia queda en caché");
    let from_copy = prepare_source_backed_baseline_snapshot(&history, &path, format, || false)
        .expect("versión de partida desde la copia");
    assert_eq!(
        fs::read(from_copy.temporary.path()).unwrap(),
        fs::read(&cached).unwrap()
    );
    let read = |snapshot: &PreparedHistorySnapshot| {
        read_parquet_frame(snapshot.temporary.path()).expect("la versión se lee")
    };
    assert!(read(&from_copy).equals_missing(&read(&from_csv)));
}

#[test]
fn the_plan_reads_the_profile_copy_with_the_same_result() {
    // REN-14: with the profile's copy of an unchanged CSV in the cache, the
    // whole plan reads that Parquet instead of the CSV and writes the same
    // version, markers, duplicates, numbers, dates and fills included.
    let csv = "nombre,zona,unidades,dia\n\
               \u{20}Ana ,norte,5,02/03/2024\n\
               Luis,N/A,7,03/03/2024\n\
               Ana,norte,5,02/03/2024\n\
               Eva,,9,\n\
               Unknown,sur,11,05/03/2024\n\
               Ana,norte,5,02/03/2024\n";
    let apply = |dataset: &mut LoadedDataset| {
        let cast = ["unidades".to_owned()];
        let dates = [DateColumnPlan {
            column: "dia".to_owned(),
            order: "dmy".to_owned(),
        }];
        let fill = ["zona".to_owned()];
        let result = source_backed_safe_corrections_with_cancellation(
            dataset,
            true,
            true,
            true,
            true,
            Some(&cast),
            Some(&dates),
            Some(&fill),
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            &[],
        )
        .expect("el plan debe aplicarse")
        .expect("el CSV debe procesarse en disco");
        let output = read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
            .expect("el resultado Parquet debe leerse");
        (result, output)
    };

    let (_csv_path, _, mut from_csv) = source_backed_csv_dataset(csv);
    let (expected, expected_output) = apply(&mut from_csv);

    let (path, _, mut from_copy) = source_backed_csv_dataset(csv);
    profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        from_copy.file_size_bytes,
        from_copy.row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    assert!(cached_profile_snapshot(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' }
    )
    .is_some());
    let (result, output) = apply(&mut from_copy);

    assert_eq!(result.changed_cell_count, expected.changed_cell_count);
    assert_eq!(result.removed_row_count, expected.removed_row_count);
    assert_eq!(result.removed_row_count, 2);
    assert_eq!(result.renamed_column_count, expected.renamed_column_count);
    assert_eq!(result.typed_column_count, expected.typed_column_count);
    assert_eq!(result.dated_column_count, expected.dated_column_count);
    assert_eq!(result.imputed_cell_count, expected.imputed_cell_count);
    assert!(
        output.equals_missing(&expected_output),
        "{output}\n{expected_output}"
    );
}

/// AUD-110: safe corrections, Explorar and the history's first version read the
/// profile's copy of a CSV without header (generated `column_N` names) and give
/// the same results as without it.
#[test]
fn headerless_csv_routes_reuse_the_profile_copy_with_the_same_results() {
    let csv = " Ana ,norte,5\nLuis,N/A,7\nAna,norte,5\nEva,,9\nAna,norte,5\n";
    let build = || {
        let path = temporary_csv(csv);
        let (schema, _, row_count) = source_backed_load_with_header_mode(
            &path,
            "csv",
            SpreadsheetHeaderMode::Generated,
            || false,
        )
        .expect("la fuente debe abrirse sin encabezado");
        let dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "dataset.csv".to_owned(),
            file_size_bytes: fs::metadata(&path).expect("fuente").len(),
            row_count,
            frame: schema.clone(),
            source_backed: true,
            delimited_header_mode: Some(SpreadsheetHeaderMode::Generated),
            profile: None,
            history: HistoryManager::deferred().expect("historial diferido"),
        };
        (path, schema, dataset)
    };
    let apply = |dataset: &mut LoadedDataset| {
        let result = source_backed_safe_corrections_with_cancellation(
            dataset,
            true,
            false,
            true,
            true,
            None,
            None,
            None,
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            &[],
        )
        .expect("el plan debe aplicarse")
        .expect("el CSV debe procesarse en disco");
        let output = read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
            .expect("el resultado Parquet debe leerse");
        (result, output)
    };

    // Without the copy.
    let (path, schema, mut dataset) = build();
    let (canonical, format) = current_duckdb_file_source(&dataset).expect("fuente en disco");
    assert!(matches!(
        format,
        crate::duckdb_query::DuckDbFileFormat::DelimitedWithoutHeader { .. }
    ));
    clear_profile_snapshot_of(&canonical);
    assert!(reusable_profile_copy(&canonical, format).is_none());
    let history = HistoryManager::new(&schema).expect("historial");
    let baseline_from_csv =
        prepare_source_backed_baseline_snapshot(&history, &canonical, format, || false)
            .expect("versión de partida desde el CSV");
    let (expected, expected_output) = apply(&mut dataset);
    let size = fs::metadata(&path).expect("fuente").len();
    drop(dataset);

    // With the copy.
    let (path, _, mut dataset) = build();
    let (canonical, format) = current_duckdb_file_source(&dataset).expect("fuente en disco");
    clear_profile_snapshot_of(&canonical);
    let profile = profile_source_backed_with_progress(
        &canonical,
        format,
        size,
        dataset.row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil de un CSV sin encabezado");
    let copy = reusable_profile_copy(&canonical, format).expect("la copia queda en caché");

    // The history's first version is the copy itself.
    let baseline_from_copy =
        prepare_source_backed_baseline_snapshot(&history, &canonical, format, || false)
            .expect("versión de partida desde la copia");
    assert_eq!(
        fs::read(baseline_from_copy.temporary.path()).unwrap(),
        fs::read(&copy).unwrap()
    );
    let read = |snapshot: &PreparedHistorySnapshot| {
        read_parquet_frame(snapshot.temporary.path()).expect("la versión se lee")
    };
    assert!(read(&baseline_from_copy).equals_missing(&read(&baseline_from_csv)));

    // Explorar: the copy keeps the generated names and gives the same panel.
    let layout = explore::ExploreLayout::default();
    let from_copy = explore::explore_panel(parquet_scan(&copy).unwrap(), &profile, &[], &layout)
        .expect("Explorar sobre la copia");
    let from_csv = explore::explore_panel(
        delimited_scan_with_header(&canonical, "csv", false).unwrap(),
        &profile,
        &[],
        &layout,
    )
    .expect("Explorar sobre el CSV");
    assert_eq!(
        serde_json::to_value(&from_copy).unwrap(),
        serde_json::to_value(&from_csv).unwrap()
    );
    drop(copy);

    // Safe corrections.
    let (result, output) = apply(&mut dataset);
    assert_eq!(result.changed_cell_count, expected.changed_cell_count);
    assert_eq!(result.removed_row_count, expected.removed_row_count);
    assert_eq!(result.removed_row_count, 2);
    assert!(
        output.equals_missing(&expected_output),
        "{output}\n{expected_output}"
    );
    clear_profile_snapshot_of(&canonical);
    drop(path);
}

#[test]
fn profile_provenance_reaches_the_interface_and_old_profiles_still_load() {
    let frame = df!["valor" => &[1_i64, 2]].unwrap();
    let mut profile = profile_dataset(&frame).unwrap();
    assert_eq!(profile.provenance, None);
    profile.provenance = Some(ProfileProvenance::now(
        ProfileMode::ByBlocks,
        std::time::Duration::from_millis(4_250),
    ));
    let json = serde_json::to_value(&profile).unwrap();
    assert_eq!(json["provenance"]["mode"], "by_blocks");
    assert_eq!(json["provenance"]["durationMs"], 4_250);
    assert!(json["provenance"]["computedAt"]
        .as_str()
        .unwrap()
        .ends_with('Z'));
    // A profile saved in a project before 2026-11-01 has no provenance.
    let mut saved = json.clone();
    saved.as_object_mut().unwrap().remove("provenance");
    let restored: DatasetProfile = serde_json::from_value(saved).unwrap();
    assert_eq!(restored.provenance, None);
}

#[test]
fn the_source_stage_checks_numbers_dates_and_text_gaps_in_one_read_per_block() {
    // AUD-036: k candidate columns cost one read of the file per block, not k
    // reads; a column already rejected leaves the next reads, and the verdicts
    // are those of a column checked alone.
    let rows = 2 * SOURCE_STAGE_BLOCK_ROWS + 100;
    let last = rows - 1;
    let column = |value: &dyn Fn(usize) -> Option<String>| (0..rows).map(value).collect::<Vec<_>>();
    let frame = df![
        "aud036_one_num_a" => column(&|row| Some(row.to_string())),
        "aud036_one_num_b" => column(&|row| Some(format!("{row}.5"))),
        "aud036_one_date" => column(&|row| Some(format!("{:02}/02/2024", row % 28 + 1))),
        "aud036_one_text" => column(&|row| Some(if row == 0 { "abc".to_owned() } else { row.to_string() })),
        "aud036_one_late_num" => column(&|row| Some(if row == last { "abc".to_owned() } else { row.to_string() })),
        "aud036_one_late_date" => column(&|row| Some(if row == last { "99/99/2024".to_owned() } else { "01/02/2024".to_owned() })),
        "aud036_one_zone" => column(&|row| (row % 7 != 3).then(|| if row % 5 == 0 { "sur" } else { "norte" }.to_owned())),
    ]
    .expect("la tabla debe crearse");
    let gaps = (0..rows).filter(|row| row % 7 == 3).count();
    let (_directory, input) = persist_comparison_snapshot(&frame).expect("snapshot");
    let output_directory = tempfile::tempdir().expect("carpeta de salida");
    let output = output_directory.path().join("salida.parquet");
    let plan = SourceStagePlan {
        numbers: [
            "aud036_one_num_a",
            "aud036_one_num_b",
            "aud036_one_text",
            "aud036_one_late_num",
        ]
        .map(str::to_owned)
        .to_vec(),
        dates: ["aud036_one_date", "aud036_one_late_date"]
            .map(|column| DateColumnPlan {
                column: column.to_owned(),
                order: "dmy".to_owned(),
            })
            .to_vec(),
        impute: Some(vec!["aud036_one_zone".to_owned()]),
    };
    let outcome = source_date_and_impute_stage(&input, &output, &plan, &|| false, &mut |_| {})
        .expect("la etapa debe aplicarse")
        .expect("hay columnas que convertir");
    assert_eq!(outcome.typed_column_count, 2);
    assert_eq!(outcome.dated_column_count, 1);
    assert_eq!(outcome.imputed_cell_count, gaps);

    let written = read_parquet_frame(&output).expect("el resultado debe leerse");
    let dtype = |name: &str| written.column(name).unwrap().dtype().clone();
    assert_eq!(dtype("aud036_one_num_a"), DataType::Int64);
    assert_eq!(dtype("aud036_one_num_b"), DataType::Float64);
    assert_eq!(dtype("aud036_one_date"), DataType::Date);
    for name in [
        "aud036_one_text",
        "aud036_one_late_num",
        "aud036_one_late_date",
    ] {
        assert_eq!(dtype(name), DataType::String, "{name}");
    }
    let zone = written.column("aud036_one_zone").unwrap();
    assert_eq!(zone.null_count(), 0);
    assert_eq!(zone.get(3).unwrap().get_str(), Some("norte"));

    // Reads of the check pass hold the number and date candidates; the text
    // pass reads the gap column alone. Other tests use other column names.
    let reads = WANTED_COLUMNS_READS
        .lock()
        .unwrap()
        .iter()
        .filter(|read| read.iter().any(|name| name.starts_with("aud036_one_")))
        .cloned()
        .collect::<Vec<_>>();
    let (zone_reads, check_reads): (Vec<_>, Vec<_>) = reads
        .into_iter()
        .partition(|read| read == &["aud036_one_zone".to_owned()]);
    assert_eq!(check_reads.len(), 3, "{check_reads:?}");
    assert_eq!(zone_reads.len(), 3, "{zone_reads:?}");
    assert_eq!(check_reads[0].len(), 6);
    assert!(check_reads.iter().all(|read| read.len() <= 6));
}

#[test]
fn the_source_stage_stops_reading_once_every_candidate_is_rejected() {
    // AUD-036: with all columns decided in the first block the rest of the
    // file is not read, and the stage has nothing to write.
    let blocks = 8;
    let rows = blocks * SOURCE_STAGE_BLOCK_ROWS;
    let frame = df![
        "aud036_stop_a" => (0..rows).map(|row| if row == 0 { "abc".to_owned() } else { row.to_string() }).collect::<Vec<_>>(),
        "aud036_stop_b" => (0..rows).map(|row| if row == 1 { String::new() } else { row.to_string() }).collect::<Vec<_>>(),
        "aud036_stop_c" => (0..rows).map(|_| "no es fecha".to_owned()).collect::<Vec<_>>(),
    ]
    .expect("la tabla debe crearse");
    let (_directory, input) = persist_comparison_snapshot(&frame).expect("snapshot");
    let output_directory = tempfile::tempdir().expect("carpeta de salida");
    let output = output_directory.path().join("salida.parquet");
    let plan = SourceStagePlan {
        numbers: ["aud036_stop_a", "aud036_stop_b"]
            .map(str::to_owned)
            .to_vec(),
        dates: vec![DateColumnPlan {
            column: "aud036_stop_c".to_owned(),
            order: "dmy".to_owned(),
        }],
        impute: None,
    };
    let outcome = source_date_and_impute_stage(&input, &output, &plan, &|| false, &mut |_| {})
        .expect("la etapa debe aplicarse");
    assert!(outcome.is_none());
    assert!(!output.exists());
    let reads = WANTED_COLUMNS_READS
        .lock()
        .unwrap()
        .iter()
        .filter(|read| read.iter().any(|name| name.starts_with("aud036_stop_")))
        .count();
    // The next blocks may be read ahead, never the whole file.
    assert!((1..blocks).contains(&reads), "{reads} lecturas");
}

#[test]
fn the_source_stage_stops_between_blocks_when_cancelled() {
    // AUD-036: the check pass honours the cancellation on every block.
    let rows = 3 * SOURCE_STAGE_BLOCK_ROWS;
    let frame = df!["aud036_cancel" => (0..rows).map(|row| row.to_string()).collect::<Vec<_>>()]
        .expect("la tabla debe crearse");
    let (_directory, input) = persist_comparison_snapshot(&frame).expect("snapshot");
    let output_directory = tempfile::tempdir().expect("carpeta de salida");
    let output = output_directory.path().join("salida.parquet");
    let plan = SourceStagePlan {
        numbers: vec!["aud036_cancel".to_owned()],
        dates: Vec::new(),
        impute: None,
    };
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&calls);
    // True from the fourth check: the first ones precede the first block.
    let error = source_date_and_impute_stage(
        &input,
        &output,
        &plan,
        &move || counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 3,
        &mut |_| {},
    )
    .err()
    .expect("debe cancelarse");
    assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    assert!(!output.exists());
}

/// `decimal_fits_in_f64` as it was before AUD-036 (the text of the number
/// built every time).
fn decimal_fits_in_f64_reference(value: &str) -> bool {
    let value = value.trim();
    if value.contains(['e', 'E']) {
        return true;
    }
    value
        .parse::<f64>()
        .is_ok_and(|number| canonical_decimal(value) == canonical_decimal(&number.to_string()))
}

#[test]
fn decimal_fits_in_f64_answers_as_before_without_building_the_text() {
    // AUD-036: a battery of spellings and a pseudo-random sweep give the same
    // answer as the original check.
    let long_integer = format!("1{}", "0".repeat(400));
    let long_nines = "9".repeat(330);
    let tiny = format!("0.{}5", "0".repeat(330));
    let mut cases: Vec<String> = [
        "0",
        "-0",
        "+0",
        "0.0",
        "-0.0",
        "00.00",
        "1",
        "-1",
        "+1",
        "007",
        "007.50",
        "+007.50",
        "7.5",
        "7.50",
        ".5",
        "-.5",
        "5.",
        "-5.",
        ".",
        "-",
        "+",
        "",
        "  1.5  ",
        "1e5",
        "1E-5",
        "1.5e300",
        "inf",
        "-inf",
        "NaN",
        "nan",
        "infinity",
        "0.1",
        "0.2",
        "0.30000000000000004",
        "54.88135039273247",
        "123456789012345",
        "1234567890123456",
        "12345678901234567890",
        "100000000000000000000",
        "1000000000000000000000",
        "123450000000000000000000",
        "0.000000000000000000001",
        "0.1234567890123456789",
        "9007199254740993",
        "9007199254740992",
        "1.7976931348623157",
        "1 2",
        "1,5",
        "1_0",
        "0x10",
        "--1",
        "+-1",
        "1.2.3",
        "1.5f",
        "12abc",
    ]
    .map(str::to_owned)
    .to_vec();
    cases.extend([long_integer, long_nines, tiny]);
    // Doubles written as Rust prints them, and digit strings of every shape.
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..20_000 {
        let number = f64::from_bits(next());
        if number.is_finite() {
            cases.push(number.to_string());
        }
        let scaled =
            (next() % 1_000_000_000_000_000_000) as f64 / 10_f64.powi((next() % 22) as i32);
        cases.push(scaled.to_string());
        cases.push(format!("{scaled:.17}"));
        let length = 1 + (next() % 25) as usize;
        let mut digits = (0..length)
            .map(|_| char::from(b'0' + (next() % 10) as u8))
            .collect::<String>();
        let mut spelled = String::new();
        match next() % 4 {
            0 => spelled.push('-'),
            1 => spelled.push('+'),
            _ => {}
        }
        spelled.push_str(&"0".repeat((next() % 3) as usize));
        let dot = (next() % (length as u64 + 2)) as usize;
        if dot <= length {
            digits.insert(dot, '.');
        }
        spelled.push_str(&digits);
        spelled.push_str(&"0".repeat((next() % 4) as usize));
        cases.push(spelled);
    }
    for case in &cases {
        assert_eq!(
            decimal_fits_in_f64(case),
            decimal_fits_in_f64_reference(case),
            "{case}"
        );
    }
}

#[test]
fn source_backed_numeric_typing_treats_empty_and_blank_cells_like_the_in_memory_plan() {
    // AUD-036: an empty CSV cell is a null on disk and in memory (it does not
    // block the typing); a blank or quoted-empty cell is text in both, so it
    // blocks the typing unless «sin dato» turns it into a null.
    for (csv, normalize_sentinels, typed) in [
        ("cantidad,otra\n1,x\n,y\n3,z\n", false, 1),
        ("cantidad,otra\n1,x\n\"   \",y\n3,z\n", true, 1),
        ("cantidad,otra\n1,x\n\"   \",y\n3,z\n", false, 0),
        ("cantidad,otra\n1,x\n\"\",y\n3,z\n", false, 0),
    ] {
        let path = temporary_csv(csv);
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let (schema, _, row_count) =
            source_backed_load(&path, "csv", || false).expect("la fuente debe leerse en disco");
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "vacias.csv".to_owned(),
            file_size_bytes: fs::metadata(&path).expect("la fuente debe existir").len(),
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().expect("el historial debe inicializarse"),
        };
        let columns = ["cantidad".to_owned()];
        let expected = safe_corrected_plan_frame(
            &source_frame,
            true,
            false,
            normalize_sentinels,
            true,
            false,
            None,
            Some(&columns),
            None,
            &[],
        )
        .expect("el plan en memoria debe aplicarse");
        let result = source_backed_safe_corrections_with_cancellation(
            &mut dataset,
            true,
            false,
            normalize_sentinels,
            true,
            Some(&columns),
            None,
            None,
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            &[],
        )
        .expect("el plan en disco debe aplicarse")
        .expect("el CSV debe procesarse en disco");
        // AUD-016: a plan that changes nothing publishes no version, so the
        // source stays the CSV.
        let output = if dataset.source_path.as_deref() == Some(path.path_buf().as_path()) {
            load_csv(&path).expect("el CSV debe cargar").0
        } else {
            read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
                .expect("el resultado Parquet debe leerse")
        };
        assert_eq!(result.typed_column_count, typed, "{csv:?}");
        assert_eq!(expected.typed_column_count, typed, "{csv:?}");
        assert!(output.equals_missing(&expected.frame), "{csv:?}");
    }
}

#[test]
fn source_backed_median_and_cast_trim_unicode_spaces_like_the_in_memory_plan() {
    // AUD-018: `NumericCastCheck` and the in-memory cast trim with
    // `str::trim` (Unicode), so the DuckDB cast and median must too: the
    // column is typed and its gap filled in both, or in neither.
    for csv in [
        "cantidad,otra\n\u{A0}5,x\n7,y\n,z\n",
        "cantidad,otra\n5\u{2003},x\n7,y\n,z\n",
        "cantidad,otra\n\u{3000}5.5\u{85},x\n7,y\n,z\n",
    ] {
        let path = temporary_csv(csv);
        let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
        let (schema, _, row_count) =
            source_backed_load(&path, "csv", || false).expect("la fuente debe leerse en disco");
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "unicode.csv".to_owned(),
            file_size_bytes: fs::metadata(&path).expect("la fuente debe existir").len(),
            row_count,
            frame: schema,
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().expect("el historial debe inicializarse"),
        };
        let columns = ["cantidad".to_owned()];
        let expected = safe_corrected_plan_frame(
            &source_frame,
            false,
            false,
            false,
            false,
            true,
            Some(&columns),
            Some(&columns),
            None,
            &[],
        )
        .expect("el plan en memoria debe aplicarse");
        let result = source_backed_safe_corrections_with_cancellation(
            &mut dataset,
            false,
            false,
            false,
            false,
            Some(&columns),
            None,
            Some(&columns),
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            &[],
        )
        .expect("el plan en disco debe aplicarse")
        .expect("el CSV debe procesarse en disco");
        let output = if dataset.source_path.as_deref() == Some(path.path_buf().as_path()) {
            load_csv(&path).expect("el CSV debe cargar").0
        } else {
            read_parquet_frame(dataset.source_path.as_deref().expect("fuente"))
                .expect("el resultado Parquet debe leerse")
        };
        assert_eq!(
            result.typed_column_count, expected.typed_column_count,
            "{csv:?}"
        );
        assert!(output.equals_missing(&expected.frame), "{csv:?}");
    }
}

/// AUD-019: a DuckDB failure for lack of space or memory reaches the user;
/// any other keeps the in-memory fallback, and the free space is checked.
#[test]
fn source_backed_write_failures_for_resources_reach_the_user() {
    let disk = source_backed_resource_error(
        "IO Error: Could not write file \"x.parquet\": No space left on device",
    )
    .unwrap();
    assert!(disk.starts_with("No hay espacio en disco suficiente"));
    assert!(
        source_backed_resource_error("Out of Memory Error: failed to allocate")
            .unwrap()
            .starts_with("No hay memoria suficiente")
    );
    assert!(source_backed_resource_error("Conversion Error: bad value").is_none());

    assert!(ensure_free_space_for_source_backed(300, 100).is_ok());
    assert_eq!(
        ensure_free_space_for_source_backed(299, 100).unwrap_err(),
        disk_message_for_test()
    );
}

fn disk_message_for_test() -> String {
    NO_DISK_SPACE_MESSAGE.to_owned()
}

/// AUD-102: a state whose active dataset reads `source` (with a profile copy
/// of it in the shared cache) and has a comparison open, plus a candidate for
/// the dataset that will replace it. The cache is shared by parallel tests, so
/// every check is by this source's path.
fn state_with_profile_copy_and_comparison(
    source: &Path,
) -> (DatasetState, ProjectDatasetCandidate, Vec<HistoryDirectory>) {
    fn candidate(name: &str) -> (ProjectDatasetCandidate, HistoryDirectory) {
        let frame = DataFrame::new(1, vec![Series::new("id".into(), [1_i64]).into_column()])
            .expect("dataset de prueba");
        let (directory, snapshot) = persist_comparison_snapshot(&frame).expect("snapshot");
        let candidate = DatasetState::prepare_project_candidate(snapshot, name.to_owned())
            .expect("candidato de prueba");
        (candidate, directory)
    }
    let (mut previous, previous_directory) = candidate("anterior.parquet");
    previous.loaded.source_path = Some(source.to_owned());
    let state = DatasetState::default();
    state
        .activate_project_candidate(previous)
        .expect("dataset anterior");

    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    let directory = locked_directory(PROFILE_DIRECTORY_PREFIX).expect("carpeta de la copia");
    let copy = directory.path().join("compared.parquet");
    fs::write(&copy, b"datos").unwrap();
    remember_profile_snapshot(
        source,
        format,
        fs::metadata(source).unwrap().len(),
        fs::metadata(source).and_then(|m| m.modified()).ok(),
        directory,
        copy,
    );
    assert!(cached_profile_snapshot(source, format).is_some());

    let compared = locked_directory(COMPARISON_DIRECTORY_PREFIX).expect("carpeta comparada");
    let snapshot_path = compared.path().join("compared.parquet");
    *state.comparison.lock_recovering() = Some(PendingComparison {
        file_name: "otro.csv".to_owned(),
        file_size_bytes: 0,
        row_count: 0,
        _directory: compared,
        snapshot_path,
        key_columns: Vec::new(),
        options: ComparisonOptions::default(),
    });
    let (next, next_directory) = candidate("nuevo.parquet");
    (state, next, vec![previous_directory, next_directory])
}

fn assert_previous_dataset_state_is_gone(state: &DatasetState, source: &Path) {
    let format = crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' };
    assert!(
        cached_profile_snapshot(source, format).is_none(),
        "la copia del perfil del dataset anterior sigue en caché"
    );
    assert!(
        state.comparison.lock_recovering().is_none(),
        "la comparación del dataset anterior sigue abierta"
    );
}

#[test]
fn activating_a_project_candidate_drops_the_previous_profile_copy_and_comparison() {
    let source = temporary_csv("id\n1\n");
    let (state, next, _folders) = state_with_profile_copy_and_comparison(&source);
    state.activate_project_candidate(next).expect("abrir");
    assert_previous_dataset_state_is_gone(&state, &source);
}

#[test]
fn committing_a_project_open_drops_the_previous_profile_copy_and_comparison() {
    let source = temporary_csv("id\n1\n");
    let (state, next, _folders) = state_with_profile_copy_and_comparison(&source);
    state
        .commit_project_open_with_candidate(state.begin_project_open().unwrap(), next, || Ok(()))
        .expect("abrir");
    assert_previous_dataset_state_is_gone(&state, &source);
}

/// AUD-102: the copies a comparison makes live in folders the start-up purge
/// recognises (and skips while the comparison is open), not anonymous `.tmp*`.
#[test]
fn comparison_copies_use_the_purged_folder_prefix() {
    let frame = DataFrame::new(1, vec![Series::new("id".into(), [1_i64]).into_column()])
        .expect("dataset de prueba");
    let (directory, path) = persist_comparison_snapshot(&frame).expect("copia comparada");
    let folder = path.parent().expect("carpeta").to_owned();
    let name = folder.file_name().unwrap().to_string_lossy().into_owned();
    assert!(name.starts_with(COMPARISON_DIRECTORY_PREFIX), "{name}");
    assert!(folder.join("en-uso.lock").exists());
    purge_finished_history_directories();
    assert!(path.is_file(), "la purga borró una copia en uso");
    drop(directory);
    assert!(!folder.exists());
}

fn report_request(value: serde_json::Value) -> ReportRequest {
    serde_json::from_value(value).expect("petición de informe")
}

fn report_preview_value(frame: &DataFrame, request: serde_json::Value) -> serde_json::Value {
    let profile = profile_dataset(frame).expect("perfil");
    let preview =
        power_bi_report::report_preview(frame.clone().lazy(), &profile, report_request(request))
            .expect("vista previa");
    serde_json::to_value(preview).unwrap()
}

fn write_parquet(frame: &DataFrame, path: &Path) {
    ParquetWriter::new(File::create(path).unwrap())
        .finish(&mut frame.clone())
        .unwrap();
}

#[test]
fn report_preview_proposes_a_summary_without_personal_columns() {
    let value = report_preview_value(
        &explore_frame(),
        serde_json::json!({ "template": "summary" }),
    );
    let design = &value["design"];
    assert_eq!(
        design["metric"],
        serde_json::json!({ "kind": "average", "column": "precio" })
    );
    assert_eq!(design["date"], "fecha");
    assert_eq!(design["categories"], serde_json::json!(["estado", "tipo"]));
    assert!(!design["tableColumns"]
        .as_array()
        .unwrap()
        .contains(&"correo".into()));
    assert_eq!(design["tableColumns"][0], "id");
    let visuals = value["visuals"].as_array().unwrap();
    assert_eq!(visuals[0]["title"], "Resumen");
    assert_eq!(
        visuals[0]["subtitle"],
        "Precio promedio por mes, estado y tipo"
    );
    assert_eq!(visuals[1]["title"], "Filas");
    assert_eq!(visuals[1]["content"]["value"], 8.0);
    assert_eq!(visuals[2]["title"], "Precio");
    assert_eq!(visuals[2]["subtitle"], "Suma");
    assert_eq!(visuals[2]["content"]["value"], 3600.0);
    assert_eq!(visuals[3]["title"], "Precio promedio");
    assert_eq!(visuals[3]["content"]["value"], 450.0);
    assert_eq!(visuals[4]["title"], "Precio promedio por mes");
    assert_eq!(visuals[4]["subtitle"], "Promedio de cada mes");
    assert_eq!(
        visuals[4]["content"]["items"][0],
        serde_json::json!({ "label": "2025-01", "value": 150.0 })
    );
    // Averages by state, largest first: TX 700, CA 400, FL 333.3.
    assert_eq!(visuals[5]["title"], "Precio promedio por estado");
    assert_eq!(visuals[5]["subtitle"], "Promedio, de mayor a menor");
    assert_eq!(
        visuals[5]["content"]["items"][0],
        serde_json::json!({ "label": "TX", "value": 700.0 })
    );
    // An average is not a whole to split in parts.
    assert_eq!(visuals[6]["content"]["kind"], "bars");
}

#[test]
fn report_names_are_short_and_a_ring_only_shows_few_parts_of_a_whole() {
    let frame = df!(
        "Canal_venta" => (0..60).map(|row| ["Web", "Tienda", "Teléfono"][row % 3]).collect::<Vec<_>>(),
        "IVA_total" => (0..60).map(|row| 1_000 + (row % 20) as i64 * 7).collect::<Vec<_>>(),
    )
    .unwrap();
    let visuals = |metric: serde_json::Value| {
        report_preview_value(
            &frame,
            serde_json::json!({
                "template": "summary", "metric": metric, "categories": ["Canal_venta"],
            }),
        )["visuals"]
            .clone()
    };
    let sum = visuals(serde_json::json!({ "kind": "sum", "column": "IVA_total" }));
    assert_eq!(sum[2]["title"], "IVA total");
    // Alone on the page the chart is wide: bars, not a ring.
    assert_eq!(sum[4]["title"], "IVA total por canal venta");
    assert_eq!(sum[4]["content"]["kind"], "bars");
    assert_eq!(
        sum[2]["content"]["format"],
        serde_json::json!({ "unit": 1, "decimals": 0 })
    );

    let day = |row: usize| NaiveDate::from_ymd_opt(2025, 1, 1 + row as u32 % 28).unwrap();
    let dated = frame
        .hstack(&[Series::new("fecha".into(), (0..60).map(day).collect::<Vec<_>>()).into_column()])
        .unwrap();
    let kind = |metric: serde_json::Value| {
        report_preview_value(
            &dated,
            serde_json::json!({
                "template": "summary", "metric": metric, "date": "fecha", "categories": ["Canal_venta"],
            }),
        )["visuals"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["content"]["kind"]
            .clone()
    };
    assert_eq!(kind(serde_json::json!({ "kind": "rows" })), "share");
    assert_eq!(
        kind(serde_json::json!({ "kind": "sum", "column": "IVA_total" })),
        "share"
    );
    assert_eq!(
        kind(serde_json::json!({ "kind": "average", "column": "IVA_total" })),
        "bars"
    );
}

#[test]
fn report_visuals_stay_inside_the_page_and_never_overlap() {
    for template in ["summary", "evolution", "categories", "detail"] {
        for metric in [
            serde_json::json!({ "kind": "rows" }),
            serde_json::json!({ "kind": "sum", "column": "precio" }),
        ] {
            let value = report_preview_value(
                &explore_frame(),
                serde_json::json!({ "template": template, "metric": metric }),
            );
            let boxes = value["visuals"]
                .as_array()
                .unwrap()
                .iter()
                .map(|visual| {
                    ["x", "y", "width", "height"].map(|key| visual[key].as_u64().unwrap())
                })
                .collect::<Vec<_>>();
            assert!(!boxes.is_empty());
            for (index, [x, y, width, height]) in boxes.iter().enumerate() {
                assert!(
                    x + width <= 1280 && y + height <= 720,
                    "{template}: {boxes:?}"
                );
                for [left, top, other_width, other_height] in &boxes[index + 1..] {
                    assert!(
                        x + width <= *left
                            || left + other_width <= *x
                            || y + height <= *top
                            || top + other_height <= *y,
                        "{template}: {boxes:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn report_groups_like_power_bi_ignoring_case_and_leaving_out_groups_without_numbers() {
    let frame = df!(
        "ciudad" => [Some("Cali"), Some("cali"), Some("Lima"), None, Some("Lima"), Some("Quito")],
        "total" => [Some(1.5), Some(2.5), Some(10.0), Some(3.0), None, None],
    )
    .unwrap();
    let value = report_preview_value(
        &frame,
        serde_json::json!({
            "template": "categories",
            "metric": { "kind": "sum", "column": "total" },
            "categories": ["ciudad"],
        }),
    );
    let items = value["visuals"][2]["content"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "{items:?}");
    assert_eq!(
        items[0],
        serde_json::json!({ "label": "Lima", "value": 10.0 })
    );
    assert_eq!(items[1]["value"], 4.0);
    assert_eq!(items[2], serde_json::json!({ "label": null, "value": 3.0 }));
}

#[test]
fn report_preview_rejects_columns_a_chart_cannot_use_and_missing_dates() {
    let frame = explore_frame().drop("fecha").unwrap();
    let profile = profile_dataset(&frame).expect("perfil");
    let error = |request| {
        power_bi_report::report_preview(frame.clone().lazy(), &profile, report_request(request))
            .expect_err("se rechaza")
    };
    // A template without its column says so and keeps the options.
    let value = report_preview_value(&frame, serde_json::json!({ "template": "evolution" }));
    assert!(value["unavailable"]
        .as_str()
        .unwrap()
        .contains("columna de fecha"));
    assert_eq!(value["visuals"], serde_json::json!([]));
    assert_eq!(value["options"]["measures"][0], "habitaciones");
    assert!(error(serde_json::json!({
        "template": "summary", "metric": { "kind": "sum", "column": "estado" }
    }))
    .contains("'estado' no se puede usar"));
    assert!(
        error(serde_json::json!({ "template": "summary", "categories": ["correo"] }))
            .contains("'correo' no se puede usar")
    );
}

fn report_design(value: serde_json::Value) -> ReportDesign {
    serde_json::from_value(value).expect("diseño de informe")
}

#[test]
fn report_project_escapes_names_and_never_replaces_a_folder() {
    let directory = tempfile::tempdir().unwrap();
    let export = directory.path().join("ventas.parquet");
    let day = |text: &str| NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap();
    write_parquet(
        &df!(
            "total d'\"venta\"]" => [1.5, 2.0],
            "Ciudad" => ["Cali", "Lima"],
            "ciudad" => ["a", "b"],
            "filas" => [1_i64, 2],
            "día" => [day("2024-01-01"), day("2025-06-01")],
        )
        .unwrap(),
        &export,
    );
    let own = directory.path().join("ventas-informe");
    fs::create_dir(&own).unwrap();
    fs::write(own.join("mío.txt"), "mío").unwrap();

    let design = report_design(serde_json::json!({
        "template": "summary",
        "metric": { "kind": "sum", "column": "total d'\"venta\"]" },
        "date": "día",
        "categories": ["ciudad"],
        "tableColumns": [],
    }));
    let project = power_bi_report::write_report_project(&export, &design).expect("proyecto");
    let folder = project.parent().unwrap();
    assert!(project.ends_with("ventas-informe-2/ventas.pbip"));
    assert_eq!(fs::read_dir(&own).unwrap().count(), 1);

    let table =
        fs::read_to_string(folder.join("Informe.SemanticModel/definition/tables/Datos.tmdl"))
            .unwrap();
    // Names differing only in case, or equal to a measure, are told apart.
    assert!(table.contains("column 'ciudad (2)'"), "{table}");
    assert!(table.contains("{\"ciudad\", \"ciudad (2)\"}"), "{table}");
    assert!(
        table.contains("measure 'Filas (2)' = COUNTROWS(Datos)"),
        "{table}"
    );
    assert!(table.contains("SUM(Datos[total d'\"venta\"]]])"), "{table}");
    assert!(table.contains("column 'total d''\"venta\"]'"), "{table}");
    assert!(
        table.contains("sourceColumn: \"total d'\"\"venta\"\"]\""),
        "{table}"
    );
    assert!(
        table.contains(
            "IF(ISBLANK(Datos[día]), BLANK(), DATE(YEAR(Datos[día]), MONTH(Datos[día]), 1))"
        ),
        "{table}"
    );
    assert!(!table.contains(r"\\?\"), "{table}");

    // Every document is valid JSON and every visual names a field of the model.
    let mut visuals = 0;
    for entry in
        fs::read_dir(folder.join("Informe.Report/definition/pages/pagina1/visuals")).unwrap()
    {
        let text = fs::read_to_string(entry.unwrap().path().join("visual.json")).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        // The line starts at zero, as in the preview; no other visual is pinned.
        assert_eq!(
            value["visual"]["objects"]["valueAxis"][0]["properties"]["start"]["expr"]["Literal"]
                ["Value"]
                .as_str(),
            (value["visual"]["visualType"] == "areaChart").then_some("0D"),
        );
        // The band of the page is text: it reads no field.
        for role in value["visual"]["query"]["queryState"]
            .as_object()
            .into_iter()
            .flat_map(|roles| roles.values())
        {
            for projection in role["projections"].as_array().unwrap() {
                let name = projection["nativeQueryRef"]
                    .as_str()
                    .unwrap()
                    .replace('\'', "''");
                assert!(
                    table.contains(&format!("measure '{name}' ="))
                        || table.contains(&format!("column '{name}'")),
                    "{name}: {table}"
                );
            }
        }
        visuals += 1;
    }
    assert_eq!(visuals, 6);
    // The report names its theme and carries it.
    let report = fs::read_to_string(folder.join("Informe.Report/definition/report.json")).unwrap();
    assert!(report.contains("\"RegisteredResources\""), "{report}");
    let theme = folder.join("Informe.Report/StaticResources/RegisteredResources/Columnia.json");
    let theme: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(theme).unwrap()).unwrap();
    assert_eq!(theme["dataColors"].as_array().unwrap().len(), 6);
}

#[test]
fn report_project_needs_a_parquet_copy_with_the_designed_columns() {
    let directory = tempfile::tempdir().unwrap();
    let design = report_design(serde_json::json!({
        "template": "summary", "metric": { "kind": "rows" }, "date": null,
        "categories": ["estado"], "tableColumns": [],
    }));
    let csv = directory.path().join("ventas.csv");
    fs::write(&csv, "a\n1\n").unwrap();
    assert!(power_bi_report::write_report_project(&csv, &design)
        .unwrap_err()
        .contains("Parquet"));
    let parquet = directory.path().join("ventas.parquet");
    write_parquet(&df!("otra" => [1_i64]).unwrap(), &parquet);
    assert!(power_bi_report::write_report_project(&parquet, &design)
        .unwrap_err()
        .contains("'estado' no está en la copia exportada"));
    // A rejected design leaves nothing behind.
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
}

/// Writes one project per template to open by hand in Power BI Desktop, and
/// prints the figures the preview shows for each.
#[test]
#[ignore = "escribe proyectos en COLUMNIA_REPORT_PROBE_DIR para abrirlos en Power BI"]
fn report_projects_to_open_in_power_bi() {
    let directory = PathBuf::from(std::env::var("COLUMNIA_REPORT_PROBE_DIR").unwrap());
    let rows = 12_000_usize;
    let first = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
    let frame = df!(
        "fecha" => (0..rows).map(|row| (row % 97 != 0).then(|| first + chrono::Duration::days((row * 7 % 640) as i64))).collect::<Vec<_>>(),
        "Ciudad" => (0..rows).map(|row| [Some("Bogotá"), Some("Cali"), Some("cali"), Some("Medellín"), None][row % 5]).collect::<Vec<_>>(),
        "ciudad" => (0..rows).map(|row| format!("Zona {}", row % 11 % 9)).collect::<Vec<_>>(),
        "total d'\"venta\"]" => (0..rows).map(|row| (row % 13 != 0).then_some((row * 37 % 9_000) as f64 / 10.0)).collect::<Vec<_>>(),
        "filas" => (0..rows).map(|row| (row % 9) as i64).collect::<Vec<_>>(),
        "activo" => (0..rows).map(|row| row % 3 == 0).collect::<Vec<_>>(),
    )
    .unwrap();
    let profile = profile_dataset(&frame).unwrap();
    for template in ["summary", "evolution", "categories", "detail"] {
        let preview = power_bi_report::report_preview(
            frame.clone().lazy(),
            &profile,
            report_request(serde_json::json!({
                "template": template,
                "metric": { "kind": "sum", "column": "total d'\"venta\"]" },
                // Few cities second, so the summary draws them as a ring.
                "categories": ["ciudad", "Ciudad"],
            })),
        )
        .unwrap();
        let value = serde_json::to_value(preview).unwrap();
        for visual in value["visuals"].as_array().unwrap() {
            println!("{template} · {} · {}", visual["title"], visual["content"]);
        }
        let export = directory.join(format!("{template}.parquet"));
        write_parquet(&frame, &export);
        power_bi_report::write_report_project(&export, &report_design(value["design"].clone()))
            .unwrap();
    }
}

#[test]
fn report_preview_reads_a_csv_of_text_columns_and_of_typed_columns() {
    let mut csv = String::from("fecha,ciudad,total\n");
    for row in 0..400 {
        let _ = std::fmt::Write::write_fmt(
            &mut csv,
            format_args!(
                "2025-{:02}-10,{},{}.5\n",
                row % 12 + 1,
                ["Cali", "Lima"][row % 2],
                row * 3
            ),
        );
    }
    let file = temporary_csv(&csv);
    let plan = delimited_scan_with_header(&file, "csv", true).expect("lectura");
    let profile = profile_dataset(&plan.clone().collect().unwrap()).expect("perfil");
    let preview = power_bi_report::report_preview(
        plan,
        &profile,
        report_request(serde_json::json!({ "template": "summary" })),
    )
    .expect("vista previa");
    let value = serde_json::to_value(preview).unwrap();
    // The scan leaves every column as text; Limpiar gives them their type.
    assert_eq!(value["design"]["metric"]["kind"], "rows");
    assert_eq!(value["visuals"][1]["content"]["value"], 400.0);
    assert_eq!(value["options"]["textDates"], serde_json::json!(["fecha"]));
    assert_eq!(
        value["options"]["textNumbers"],
        serde_json::json!(["total"])
    );

    let typed = delimited_scan_with_header(&file, "csv", true)
        .unwrap()
        .with_columns([
            col("fecha").cast(DataType::Date),
            col("total").cast(DataType::Float64),
        ])
        .collect()
        .unwrap();
    let typed = report_preview_value(&typed, serde_json::json!({ "template": "summary" }));
    assert_eq!(
        typed["design"]["metric"],
        serde_json::json!({ "kind": "sum", "column": "total" })
    );
    assert_eq!(typed["design"]["date"], "fecha");
    assert_eq!(typed["visuals"][2]["content"]["value"], 239_600.0);
}

#[test]
fn correction_sample_pairs_real_rows_before_and_after_the_plan() {
    let frame = df!(
        "ciudad" => [Some("Cali"), Some("Cali"), Some(" Bogotá"), Some("N/A"), Some("Pasto")],
        "total" => ["1", "1", "2", "3", "4"],
    )
    .unwrap();
    let cast = ["total".to_owned()];
    let plan = safe_corrected_plan_frame(
        &frame,
        true,
        false,
        true,
        true,
        false,
        None,
        Some(&cast),
        None,
        &[],
    )
    .expect("plan");
    assert_eq!(plan.removed_row_count, 1);

    let sample = correction_sample(&frame, &plan, 3).expect("muestra");
    // The two changed rows go in, then the first untouched one, in file order;
    // the removed duplicate (row 2) does not shift the pairing.
    assert_eq!(
        sample
            .rows
            .iter()
            .map(|row| row.row_number)
            .collect::<Vec<_>>(),
        [1, 3, 4]
    );
    assert_eq!(sample.rows[1].before[0].as_deref(), Some(" Bogotá"));
    assert_eq!(sample.rows[1].after[0].as_deref(), Some("Bogotá"));
    assert_eq!(sample.rows[2].before[0].as_deref(), Some("N/A"));
    assert_eq!(sample.rows[2].after[0], None);
    assert_eq!(sample.columns[1].name, "total");
    assert_ne!(sample.columns[1].before_type, sample.columns[1].after_type);

    let all = correction_sample(&frame, &plan, 50).expect("muestra entera");
    assert_eq!(all.rows.len(), 4, "nunca más filas de las que quedan");
}

#[test]
fn correction_sample_prefers_rows_a_type_change_rewrites() {
    let frame = df!("fecha" => ["", "", "", "25/12/2026"]).unwrap();
    let frame = clean_text_columns(&frame, None, TextCleaningMode::Sentinels)
        .unwrap()
        .0;
    let dates = [DateColumnPlan {
        column: "fecha".to_owned(),
        order: "dmy".to_owned(),
    }];
    let plan = safe_corrected_plan_frame(
        &frame,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
        Some(&dates),
        &[],
    )
    .expect("plan");
    let sample = correction_sample(&frame, &plan, 1).expect("muestra");
    assert_eq!(sample.rows[0].row_number, 4);
    assert_eq!(sample.rows[0].after[0].as_deref(), Some("2026-12-25"));
}

#[test]
fn histogram_gives_one_bar_to_each_whole_number_when_they_are_few() {
    let bars = |values: Vec<f64>| {
        let frame = df!("cantidad" => values).unwrap();
        profile_dataset(&frame).expect("perfil").columns[0]
            .histogram
            .clone()
            .expect("histograma")
    };
    // 1 to 9 without a 4: nine bars and only the 4 is empty.
    let whole = bars(
        (0..90)
            .map(|row| [1, 2, 3, 5, 6, 7, 8, 9][row % 8] as f64)
            .collect(),
    );
    assert_eq!(whole.len(), 9);
    assert_eq!((whole[0].lower, whole[0].upper), (1.0, 1.0));
    assert_eq!(whole[8].upper, 9.0);
    assert_eq!(
        whole
            .iter()
            .filter(|bar| bar.count == 0)
            .map(|bar| bar.lower)
            .collect::<Vec<_>>(),
        [4.0]
    );
    assert_eq!(whole.iter().map(|bar| bar.count).sum::<usize>(), 90);
    // One decimal is enough to need ranges, and so are many whole numbers.
    assert_eq!(bars(vec![1.0, 2.5, 9.0]).len(), NUMERIC_HISTOGRAM_BUCKETS);
    assert_eq!(bars(vec![0.0, 12.0, 5.0]).len(), NUMERIC_HISTOGRAM_BUCKETS);
}

/// «1.234» is a thousand and something in Spanish and a bit over one in
/// English: a column where every point looks like that stays text, in memory
/// and on disk, instead of being divided by a thousand.
#[test]
fn a_column_of_dot_thousands_is_not_read_as_decimals() {
    let frame = df!(
        "miles" => ["1.234", "12.500", "3.000", "500"],
        "redondos" => ["1.000", "2.000", "3.000", "4.000"],
        "millones" => ["1.234.567", "2.000", "-3.500", "7"],
        "precio" => ["8.75", "120.500", "1.234", "45"],
        "enteros" => ["10.0", "20.0", "30.0", "40.0"],
        "peso" => ["0.250", "1.234", "2.500", "3.125"],
    )
    .unwrap();
    let names = frame
        .get_column_names()
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let types = |frame: &DataFrame| {
        frame
            .columns()
            .iter()
            .map(|column| column.dtype().clone())
            .collect::<Vec<_>>()
    };
    let expected_types = [
        DataType::String,
        DataType::String,
        DataType::String,
        DataType::Float64,
        DataType::Int64,
        DataType::Float64,
    ];
    let (cast, typed) = cast_fully_numeric_columns(&frame, &names).unwrap();
    assert_eq!(types(&cast), expected_types);
    assert_eq!(typed, 3);
    let (inferred, ..) = cast_inferred_numeric_columns(&frame).unwrap();
    assert_eq!(inferred.column("miles").unwrap().dtype(), &DataType::String);
    assert_eq!(
        inferred.column("redondos").unwrap().dtype(),
        &DataType::String
    );
    assert_eq!(
        inferred.column("precio").unwrap().dtype(),
        &DataType::Float64
    );

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("miles.parquet");
    let mut written = frame.clone();
    ParquetWriter::new(File::create(&path).unwrap())
        .finish(&mut written)
        .unwrap();
    let on_disk = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        fs::metadata(&path).unwrap().len(),
        frame.height(),
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .unwrap();
    for profile in [profile_dataset(&frame).unwrap(), on_disk] {
        let read = |index: usize| {
            let column = &profile.columns[index];
            (
                column.ambiguous_thousands_count,
                column.suggested_type.as_deref(),
                column.mean.is_some(),
                column.histogram.is_some(),
            )
        };
        assert_eq!(read(0), (Some(3), None, false, false));
        assert_eq!(read(1), (Some(4), None, false, false));
        assert_eq!(read(2), (Some(3), None, false, false));
        assert_eq!(read(3), (None, Some("decimal"), true, true));
        assert_eq!(read(5), (None, Some("decimal"), true, true));
    }

    let stats = crate::duckdb_query::count_file_numeric_candidate_stats(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Parquet,
        &names,
        || false,
    )
    .unwrap();
    assert_eq!(
        stats
            .iter()
            .map(|stats| (stats.dot_grouped_count, stats.dot_decimal_count))
            .collect::<Vec<_>>(),
        [(3, 0), (4, 0), (3, 0), (2, 1), (0, 4), (3, 1)]
    );
}

/// Every «sin dato» marker, as people write it, is a gap in memory and on disk;
/// a text that only contains one is not.
#[test]
fn spanish_and_spreadsheet_markers_are_gaps_in_memory_and_on_disk() {
    let markers = [
        "Sin información",
        "NO APLICA",
        "No informado",
        "no especificada",
        "N.D.",
        "s.d.",
        "#N/D",
        "#¡VALOR!",
        "#¡DIV/0!",
        "#¡REF!",
        "#VALUE!",
    ];
    let kept = ["No aplica IVA", "sin información fiscal", "N.D. Pérez"];
    for marker in markers {
        assert!(is_missing_sentinel(marker), "{marker}");
    }
    for value in kept {
        assert!(!is_missing_sentinel(value), "{value}");
    }
    let rows = markers.iter().chain(&kept).copied().collect::<Vec<_>>();
    let (_source, _, mut dataset) =
        source_backed_csv_dataset(&format!("nota\n{}\n", rows.join("\n")));
    let cleaned = source_backed_text_cleaning(&mut dataset, None, TextCleaningMode::Sentinels)
        .expect("la limpieza en disco debe procesarse")
        .expect("la fuente debe ser compatible");
    assert_eq!(cleaned.changed_cell_count, markers.len());
}

/// The person sees a list of spellings and accepts exactly that list: the
/// profile finds the same one and the plan writes the same data in memory and
/// on disk, together with the corrections around it.
#[test]
fn joined_spellings_match_in_memory_and_on_disk() {
    let path = temporary_csv(
        "Ciudad,zona,codigo\n\
         Medellín,norte,1\n\
         Medellín,norte,2\n\
         medellin,norte,1\n\
         \" MEDELLÍN \",Norte,3\n\
         Año,sur,4\n\
         Ano,sur,5\n\
         N/A,sur,6\n\
         n/a,sur,7\n\
         O'Higgins,sur,8\n\
         O'Higgins,sur,9\n\
         o'higgins,sur,10\n",
    );
    let (source_frame, _) = load_csv(&path).expect("el CSV debe cargar");
    let (schema, _, row_count) =
        source_backed_load(&path, "csv", || false).expect("la fuente debe inspeccionarse en disco");
    let on_disk = profile_source_backed_with_progress(
        &path,
        crate::duckdb_query::DuckDbFileFormat::Delimited { delimiter: b',' },
        fs::metadata(&path).unwrap().len(),
        row_count,
        |_, _| {},
        || false,
        MAX_NUMERIC_CORRELATION_SAMPLE_ROWS,
    )
    .expect("perfil en disco");
    let in_memory = profile_dataset(&source_frame).expect("perfil en memoria");
    let variants = |profile: &DatasetProfile| {
        profile
            .columns
            .iter()
            .map(|column| column.value_variants.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(variants(&in_memory), variants(&on_disk));
    let merges = in_memory
        .columns
        .iter()
        .filter_map(|column| {
            let replacements = column
                .value_variants
                .as_ref()?
                .iter()
                .flat_map(|group| {
                    group
                        .variants
                        .iter()
                        .map(|variant| value_variants::ValueReplacement {
                            from: variant.value.clone(),
                            to: group.value.clone(),
                        })
                })
                .collect();
            Some(ValueMerge {
                column: column.name.clone(),
                replacements,
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(merges.len(), 2, "«Ciudad» y «zona»");

    // trim, rename, markers, duplicates
    for (trim, rename, markers, duplicates) in [
        (false, false, false, false),
        (true, true, true, true),
        (false, false, true, true),
    ] {
        let expected = safe_corrected_plan_frame(
            &source_frame,
            trim,
            rename,
            markers,
            duplicates,
            false,
            None,
            None,
            None,
            &merges,
        )
        .expect("el plan en memoria debe aplicarse");
        assert_eq!(expected.merged_cell_count, 4);
        let mut dataset = LoadedDataset {
            source_path: Some(path.path_buf()),
            file_name: "ciudades.csv".to_owned(),
            file_size_bytes: fs::metadata(&path).unwrap().len(),
            row_count,
            frame: schema.clone(),
            source_backed: true,
            delimited_header_mode: None,
            profile: None,
            history: HistoryManager::deferred().expect("historial"),
        };
        let result = source_backed_safe_corrections_with_cancellation(
            &mut dataset,
            trim,
            rename,
            markers,
            duplicates,
            None,
            None,
            None,
            &PrepareCancellation::disabled(),
            &mut |_, _| {},
            &merges,
        )
        .expect("el plan en disco debe aplicarse")
        .expect("el CSV debe procesarse en disco");
        let output = read_parquet_frame(dataset.source_path.as_deref().unwrap()).unwrap();
        assert!(output.equals_missing(&expected.frame));
        assert_eq!(result.merged_cell_count, expected.merged_cell_count);
        assert_eq!(result.changed_cell_count, expected.changed_cell_count);
        assert_eq!(result.affected_row_count, expected.affected_row_count);
        assert_eq!(result.removed_row_count, expected.removed_row_count);
        // «medellin, norte, 1» repeats the first row once it is joined.
        assert_eq!(expected.removed_row_count, usize::from(duplicates));
        let city = output.columns()[0].str().unwrap();
        assert_eq!(
            city.iter().flatten().filter(|c| *c == "Medellín").count(),
            if duplicates { 3 } else { 4 }
        );
        assert!(city.iter().flatten().any(|c| c == "Ano"));
    }

    // One revision: «Deshacer» brings every spelling back.
    let mut loaded = LoadedDataset {
        source_path: Some(path.path_buf()),
        file_name: "ciudades.csv".to_owned(),
        file_size_bytes: fs::metadata(&path).unwrap().len(),
        row_count,
        frame: source_frame.clone(),
        source_backed: false,
        delimited_header_mode: None,
        profile: None,
        history: HistoryManager::new(&source_frame).expect("historial"),
    };
    apply_safe_corrections_to_dataset(
        &mut loaded,
        false,
        false,
        false,
        false,
        false,
        None,
        None,
        None,
        &PrepareCancellation::disabled(),
        &mut |_, _| {},
        merges,
    )
    .expect("la unión debe publicarse");
    assert!(!loaded.frame.equals_missing(&source_frame));
    history::undo_dataset(&mut loaded).expect("deshacer");
    assert!(loaded.frame.equals_missing(&source_frame));
}
