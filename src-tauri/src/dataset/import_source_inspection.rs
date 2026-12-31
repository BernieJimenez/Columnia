use super::*;
use crate::crash_report::LockRecovering;

pub(super) async fn pick_dataset_source_impl(
    app: AppHandle,
) -> Result<Option<DatasetSourceInspection>, String> {
    let selection = app
        .dialog()
        .file()
        .add_filter(
            "Archivos compatibles",
            &[
                "csv", "tsv", "txt", "json", "jsonl", "ndjson", "parquet", "xlsx", "xls", "xlsb",
                "ods",
            ],
        )
        .blocking_pick_file();

    let Some(selection) = selection else {
        return Ok(None);
    };

    let path = selection
        .into_path()
        .map_err(|error| format!("No se pudo resolver la ruta seleccionada: {error}"))?;
    inspect_dataset_path_impl(&app, path).await.map(Some)
}

pub(super) async fn inspect_dataset_path_impl(
    app: &AppHandle,
    path: PathBuf,
) -> Result<DatasetSourceInspection, String> {
    let (path, file_size_bytes, extension) = validate_dataset_file(&path)?;
    let state = app.state::<DatasetState>();
    let generation = state.begin_load()?;
    let selection_id = format!("selection-{generation}");
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("dataset")
        .to_owned();
    let format = if spreadsheet_extensions(&extension) {
        "excel"
    } else if extension == "parquet" {
        "parquet"
    } else if matches!(extension.as_str(), "json" | "jsonl" | "ndjson") {
        "json"
    } else if extension == "tsv" {
        "tsv"
    } else {
        "csv"
    };
    // Best effort: a file that cannot be read yet (another encoding) says so in
    // the review that follows, and its approved copy is checked again.
    let regular = if matches!(format, "csv" | "tsv") {
        let (app, path, extension) = (app.clone(), path.clone(), extension.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<DatasetState>();
            regular_copy(&path, &extension, &|| state.load_was_cancelled(generation))
        })
        .await
        .ok()
        .and_then(Result::ok)
        .flatten()
    } else {
        None
    };
    let title_lines = regular.as_ref().map(|copy| copy.title_lines);
    let (path, file_size_bytes, file_name, format, copy) = match regular {
        Some(RegularCopy {
            directory,
            path,
            size,
            ..
        }) => {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&file_name)
                .to_owned();
            (path, size, name, "csv", Some(directory))
        }
        None => (path, file_size_bytes, file_name, format, None),
    };
    // The replaced selection, with any frame its schema review kept, is
    // dropped after the locks.
    let _replaced = state.commit_load(generation, || {
        if let Some(copy) = copy {
            keep_converted_source(&state, copy);
        }
        Ok(state
            .pending_selection
            .lock_recovering()
            .replace(PendingSelection {
                id: selection_id.clone(),
                generation,
                path,
                file_size_bytes,
                sheets: Vec::new(),
                cached_frame: None,
            }))
    })?;
    Ok(DatasetSourceInspection {
        selection_id,
        file_name,
        file_size_bytes,
        format,
        sheets: Vec::new(),
        default_sheet_id: if spreadsheet_extensions(&extension) {
            Some("0".to_owned())
        } else {
            None
        },
        is_compressed_container: matches!(extension.as_str(), "xlsx" | "xlsb" | "ods"),
        resource_estimate: dataset_resource_estimate(&extension, file_size_bytes),
        title_lines: title_lines.filter(|lines| *lines > 0),
    })
}

pub(super) struct RegularCopy {
    directory: tempfile::TempDir,
    pub(super) path: PathBuf,
    size: u64,
    title_lines: usize,
}

/// A copy that the engines can read of a file they would refuse or misread
/// (see `irregular_file`); `None` when it is regular. The values are the
/// same and the original does not change.
pub(super) fn regular_copy<C>(
    path: &Path,
    extension: &str,
    is_cancelled: &C,
) -> Result<Option<RegularCopy>, String>
where
    C: Fn() -> bool + Sync,
{
    let Some(IrregularFile {
        delimiter,
        title_lines,
    }) = irregular_file(path, extension, is_cancelled)?
    else {
        return Ok(None);
    };
    let directory = tempfile::Builder::new()
        .prefix(CONVERTED_SOURCE_PREFIX)
        .tempdir()
        .map_err(|error| format!("No se pudo preparar la copia convertida: {error}"))?;
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("dataset");
    let copy = directory.path().join(format!("{stem}.csv"));
    let size = rewrite_delimited_file(
        path,
        &copy,
        SourceTextEncoding::Utf8,
        Some(delimiter),
        title_lines,
        is_cancelled,
    )?;
    Ok(Some(RegularCopy {
        directory,
        path: copy,
        size,
        title_lines,
    }))
}

/// Keeps the folder of a copy while the selection or the open dataset reads
/// it; the ones nobody reads go away.
fn keep_converted_source(state: &DatasetState, directory: tempfile::TempDir) {
    // Only the active source path is read: no need to wait for history.
    let active_source = state
        .current
        .lock_now()
        .as_ref()
        .and_then(|dataset| dataset.source_path.clone());
    let mut converted_sources = state.converted_sources.lock_recovering();
    converted_sources.retain(|kept| {
        active_source
            .as_deref()
            .is_some_and(|source| source.starts_with(kept.path()))
    });
    converted_sources.push(directory);
}

pub(super) async fn inspect_workbook_sheets_impl(
    app: AppHandle,
    selection_id: String,
) -> Result<Vec<WorkbookSheet>, String> {
    let pending = {
        let state = app.state::<DatasetState>();
        let selection = state.pending_selection.lock_recovering();
        let pending = selection
            .as_ref()
            .cloned()
            .ok_or_else(|| "La selección caducó; vuelve a elegir el archivo.".to_owned())?;
        if pending.id != selection_id {
            return Err("La selección no coincide con el archivo pendiente.".to_owned());
        }
        ensure_not_cancelled(state.load_was_cancelled(pending.generation))?;
        pending
    };

    let (path, file_size_bytes, extension) = validate_dataset_file(&pending.path)?;
    if file_size_bytes != pending.file_size_bytes {
        return Err("El archivo cambió después de seleccionarlo; vuelve a elegirlo.".to_owned());
    }
    if !spreadsheet_extensions(&extension) {
        return Err("El archivo seleccionado no es un libro compatible.".to_owned());
    }

    let generation = pending.generation;
    let expected_size = pending.file_size_bytes;
    let cancellation_app = app.clone();
    let sheet_names = tauri::async_runtime::spawn_blocking(move || {
        let state = cancellation_app.state::<DatasetState>();
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        let sheets = spreadsheet_io::inspect_workbook_details(&path)?;
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        let size_after_inspection = fs::metadata(&path)
            .map_err(|error| format!("No se pudieron verificar los metadatos del libro: {error}"))?
            .len();
        if size_after_inspection != expected_size {
            return Err(
                "El archivo cambió durante la inspección del libro; vuelve a elegirlo.".to_owned(),
            );
        }
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        Ok(sheets)
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted("La inspección del libro se interrumpió", &error)
    })??;

    let workbook_sheets = sheet_names
        .iter()
        .enumerate()
        .map(|(index, sheet)| WorkbookSheet {
            id: index.to_string(),
            name: sheet.name.clone(),
            hidden: sheet.hidden,
            merged_cell_count: sheet.merged_cell_count,
        })
        .collect();
    {
        let state = app.state::<DatasetState>();
        state.commit_load(generation, || {
            let mut selection = state.pending_selection.lock_recovering();
            let pending = selection
                .as_mut()
                .ok_or_else(|| "La selección caducó; vuelve a elegir el archivo.".to_owned())?;
            if pending.id != selection_id {
                return Err("La selección ya no corresponde al archivo pendiente.".to_owned());
            }
            pending.sheets = sheet_names.into_iter().map(|sheet| sheet.name).collect();
            Ok(())
        })?;
    }

    Ok(workbook_sheets)
}

/// Consumes the path captured by Tauri's native drag/drop event. The path never
/// crosses the IPC boundary; React receives only the resulting inspection.
pub(super) async fn inspect_dropped_dataset_impl(
    app: AppHandle,
) -> Result<Option<DatasetSourceInspection>, String> {
    let Some(path) = app.state::<DatasetState>().take_dropped_path()? else {
        return Ok(None);
    };
    inspect_dataset_path_impl(&app, path).await.map(Some)
}

pub(super) async fn preview_delimited_header_review_impl(
    app: AppHandle,
    selection_id: String,
) -> Result<DelimitedHeaderReview, String> {
    let state = app.state::<DatasetState>();
    let pending = {
        let selection = state.pending_selection.lock_recovering();
        let pending = selection
            .as_ref()
            .cloned()
            .ok_or_else(|| "La selección caducó; vuelve a elegir el archivo.".to_owned())?;
        if pending.id != selection_id {
            return Err("La selección no coincide con el archivo pendiente.".to_owned());
        }
        ensure_not_cancelled(state.load_was_cancelled(pending.generation))?;
        pending
    };

    let generation = pending.generation;
    let expected_size = pending.file_size_bytes;
    let cancellation_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = cancellation_app.state::<DatasetState>();
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        let (path, file_size_bytes, extension) = validate_dataset_file(&pending.path)?;
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        if file_size_bytes != expected_size {
            return Err(
                "El archivo cambió después de seleccionarlo; vuelve a elegirlo.".to_owned(),
            );
        }
        if !matches!(extension.as_str(), "csv" | "tsv" | "txt") {
            return Err(
                "La revisión de encabezados solo está disponible para archivos delimitados."
                    .to_owned(),
            );
        }
        let review = delimited_header_review_with_cancel(&path, &extension, || {
            state.load_was_cancelled(generation)
        })?;
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        let size_after_preview = fs::metadata(&path)
            .map_err(|error| {
                format!("No se pudieron verificar los metadatos del archivo: {error}")
            })?
            .len();
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        if size_after_preview != expected_size {
            return Err("El archivo cambió durante la vista previa; vuelve a elegirlo.".to_owned());
        }
        ensure_not_cancelled(state.load_was_cancelled(generation))?;
        Ok(review)
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted(
            "La vista previa de encabezados se interrumpió",
            &error,
        )
    })?
}

/// Replaces the pending selection with a UTF-8 copy of a Windows-1252 file,
/// only after the person approved it (RV20 / FUN-02). The copy keeps the
/// original file name, so the dataset still shows it, and the original file is
/// never modified.
pub(super) async fn convert_dataset_selection_encoding_impl(
    app: AppHandle,
    selection_id: String,
) -> Result<DatasetSourceInspection, String> {
    reinterpret_dataset_selection_impl(app, selection_id, None, SourceTextEncoding::Windows1252)
        .await
}

/// Replaces the pending selection by a UTF-8 copy read with `encoding` and,
/// when given, `delimiter`; the copy is separated by commas.
pub(super) async fn reinterpret_dataset_selection_impl(
    app: AppHandle,
    selection_id: String,
    delimiter: Option<char>,
    encoding: SourceTextEncoding,
) -> Result<DatasetSourceInspection, String> {
    let pending = {
        let state = app.state::<DatasetState>();
        let selection = state.pending_selection.lock_recovering();
        let pending = selection
            .as_ref()
            .cloned()
            .ok_or_else(|| "La selección caducó; vuelve a elegir el archivo.".to_owned())?;
        if pending.id != selection_id {
            return Err("La selección no coincide con el archivo pendiente.".to_owned());
        }
        pending
    };
    let (path, file_size_bytes, extension) = validate_dataset_file(&pending.path)?;
    if file_size_bytes != pending.file_size_bytes {
        return Err("El archivo cambió después de seleccionarlo; vuelve a elegirlo.".to_owned());
    }
    if !matches!(extension.as_str(), "csv" | "tsv" | "txt") {
        return Err("Solo los archivos delimitados se pueden convertir a UTF-8.".to_owned());
    }
    let mut file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("dataset.csv")
        .to_owned();
    // A copy separated by commas is a CSV whatever the original extension.
    let extension = if delimiter.is_some() {
        if let Some(stem) = Path::new(&file_name)
            .file_stem()
            .and_then(|stem| stem.to_str())
        {
            file_name = format!("{stem}.csv");
        }
        "csv".to_owned()
    } else {
        extension
    };

    // Like the schema preview, the conversion is its own load step: the
    // selection's generation may already be superseded by that preview.
    let generation = app.state::<DatasetState>().begin_load()?;
    let conversion_app = app.clone();
    let conversion_name = file_name.clone();
    let (directory, converted, converted_size, title_lines) =
        tauri::async_runtime::spawn_blocking(move || {
            let state = conversion_app.state::<DatasetState>();
            let directory = tempfile::Builder::new()
                .prefix(CONVERTED_SOURCE_PREFIX)
                .tempdir()
                .map_err(|error| format!("No se pudo preparar la copia convertida: {error}"))?;
            let converted = directory.path().join(&conversion_name);
            let bytes =
                reinterpret_delimited_file(&path, &converted, encoding, delimiter, &|| {
                    state.load_was_cancelled(generation)
                })?;
            // Decoded, it may still have what the engines refuse.
            let decoded = Path::new(&conversion_name)
                .extension()
                .and_then(|extension| extension.to_str())
                .unwrap_or("csv");
            let regular = regular_copy(&converted, decoded, &|| {
                state.load_was_cancelled(generation)
            });
            if let Ok(Some(copy)) = regular {
                return Ok((copy.directory, copy.path, copy.size, copy.title_lines));
            }
            Ok::<_, String>((directory, converted, bytes, 0))
        })
        .await
        .map_err(|error| {
            crate::crash_report::task_interrupted("La conversión a UTF-8 se interrumpió", &error)
        })??;

    let state = app.state::<DatasetState>();
    state.commit_load(generation, || {
        let mut selection = state.pending_selection.lock_recovering();
        let pending = selection
            .as_mut()
            .filter(|pending| pending.id == selection_id)
            .ok_or_else(|| "La selección caducó; vuelve a elegir el archivo.".to_owned())?;
        pending.path = converted.clone();
        pending.file_size_bytes = converted_size;
        pending.cached_frame = None;
        // The selection now belongs to this load step, so the header review
        // that follows is not treated as a superseded request.
        pending.generation = generation;
        drop(selection);
        keep_converted_source(&state, directory);
        Ok(())
    })?;

    Ok(DatasetSourceInspection {
        selection_id,
        file_name,
        file_size_bytes: converted_size,
        format: if extension == "tsv" { "tsv" } else { "csv" },
        sheets: Vec::new(),
        default_sheet_id: None,
        is_compressed_container: false,
        resource_estimate: dataset_resource_estimate(&extension, converted_size),
        title_lines: (title_lines > 0).then_some(title_lines),
    })
}
