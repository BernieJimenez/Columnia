use super::*;

enum ProfileWork {
    Source {
        path: PathBuf,
        format: crate::duckdb_query::DuckDbFileFormat,
        size: u64,
        row_count: usize,
    },
    Frame(DataFrame),
}

/// Caches `profile` on the dataset and on its cursor history entry, but only
/// if the dataset is still the one `stamp` described when the profile began.
pub(super) fn store_profile_if_current(
    dataset: Option<&mut LoadedDataset>,
    stamp: &DatasetMutationStamp,
    profile: &DatasetProfile,
) -> bool {
    let Some(dataset) = dataset.filter(|dataset| stamp.matches(dataset)) else {
        return false;
    };
    dataset.profile = Some(profile.clone());
    dataset.history.remember_profile(profile);
    true
}

pub(super) async fn get_dataset_profile_impl(
    app: AppHandle,
    on_progress: Channel<OperationProgress>,
    correlation_sample_rows: Option<usize>,
) -> Result<DatasetProfile, String> {
    let correlation_sample_rows = validate_numeric_correlation_sample_rows(
        correlation_sample_rows.unwrap_or(MAX_NUMERIC_CORRELATION_SAMPLE_ROWS),
    )?;
    let generation = app.state::<DatasetState>().begin_profile();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<DatasetState>();
        let is_cancelled = || {
            app.state::<DatasetState>()
                .profile_was_cancelled(generation)
        };
        // The analysis can take minutes on large files. It runs without holding
        // `current`, so history and page reads do not wait for it (T10-16);
        // the result is cached only if the dataset did not change meanwhile.
        // QA: a pending initial history snapshot is not waited for: the
        // profile reads the frame only, and the stamp already describes the
        // history as it will be once that snapshot settles.
        let (work, stamp) = {
            let mut current = state.current.lock_now();
            let dataset = current.as_mut().ok_or_else(|| {
                "No hay ningún archivo abierto. Abre primero un archivo.".to_owned()
            })?;

            let cached_source_is_valid = if dataset.source_backed {
                dataset.source_path.as_deref().is_some_and(|path| {
                    validate_dataset_file(path)
                        .is_ok_and(|(_, source_size, _)| source_size == dataset.file_size_bytes)
                })
            } else {
                true
            };
            if cached_source_is_valid {
                if let Some(profile) = &dataset.profile {
                    let has_enough_numeric_columns = profile
                        .columns
                        .iter()
                        .filter(|column| column.outlier_count.is_some())
                        .nth(1)
                        .is_some();
                    let has_group_candidate = profile.columns.iter().any(|column| {
                        column.empty_count.is_some()
                            && column.suggested_type.is_none()
                            && column.privacy_signal.is_none()
                            && column.unique_count >= 2
                    });
                    let has_temporal_candidate = profile.columns.iter().any(|column| {
                        // Polars reports "date" and "datetime[μs]" (lower case).
                        let data_type = column.data_type.to_ascii_lowercase();
                        (data_type == "date" || data_type.starts_with("datetime"))
                            || column.suggested_type.as_deref() == Some("date")
                    });
                    let expected_sampled_row_count = dataset.row_count.min(correlation_sample_rows);
                    let has_requested_numeric_correlations = profile
                        .numeric_correlations
                        .as_ref()
                        .is_some_and(|correlations| {
                            correlations.sampled_row_count == expected_sampled_row_count
                        });
                    if (has_requested_numeric_correlations || !has_enough_numeric_columns)
                        && (profile.categorical_group_summaries.is_some() || !has_group_candidate)
                        && (profile.temporal_series.is_some() || !has_temporal_candidate)
                    {
                        send_progress(&on_progress, "profile", "Perfil disponible", 100);
                        return Ok(profile.clone());
                    }
                }
            }

            let work = if dataset.source_backed {
                let (_, source_size, row_count) = current_source_backed_context(dataset)
                    .ok_or_else(|| {
                        "El archivo grande cambió o ya no está disponible.".to_owned()
                    })?;
                // The reading the dataset was loaded with, header decision included.
                let (source_path, format) =
                    current_duckdb_file_source(dataset).ok_or_else(|| {
                        "El archivo grande cambió o ya no está disponible.".to_owned()
                    })?;
                ProfileWork::Source {
                    path: source_path,
                    format,
                    size: source_size,
                    row_count,
                }
            } else {
                // The frame is already in memory: profiling it is faster than
                // reading the history snapshot back block by block (7 s against
                // 12 s for a 486 MiB CSV). Cloning shares the column buffers.
                ProfileWork::Frame(dataset.frame.clone())
            };
            (work, DatasetMutationStamp::capture(dataset))
        };

        let started = std::time::Instant::now();
        let mode = match work {
            ProfileWork::Source { .. } => ProfileMode::ByBlocks,
            ProfileWork::Frame(_) => ProfileMode::InMemory,
        };
        let mut profile = match work {
            ProfileWork::Source {
                path,
                format,
                size,
                row_count,
            } => profile_source_backed_with_progress(
                &path,
                format,
                size,
                row_count,
                |stage, percent| send_progress(&on_progress, "profile", stage, percent),
                is_cancelled,
                correlation_sample_rows,
            )?,
            ProfileWork::Frame(frame) => profile_dataset_with_progress(
                &frame,
                |stage, percent| send_progress(&on_progress, "profile", stage, percent),
                is_cancelled,
                correlation_sample_rows,
            )?,
        };
        profile.provenance = Some(ProfileProvenance::now(mode, started.elapsed()));

        let mut current = state.current.lock_now();
        store_profile_if_current(current.as_mut(), &stamp, &profile);
        Ok(profile)
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted("El análisis de calidad se interrumpió", &error)
    })?
}

pub(super) async fn get_temporal_aggregation_impl(
    app: AppHandle,
    date_column: String,
    value_column: String,
    aggregation: TemporalAggregationKind,
) -> Result<TemporalAggregationSeries, String> {
    if date_column.trim().is_empty() || value_column.trim().is_empty() {
        return Err("Selecciona una columna de fecha y una columna numérica.".to_owned());
    }
    if date_column == value_column {
        return Err("La columna de fecha y la columna numérica deben ser distintas.".to_owned());
    }

    let generation = app.state::<DatasetState>().begin_temporal();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<DatasetState>();
        let mut current = state.current.lock_recovering();
        let dataset = current
            .as_mut()
            .ok_or_else(|| "No hay ningún archivo abierto. Abre primero un archivo.".to_owned())?;
        let profile = dataset.profile.as_ref().ok_or_else(|| {
            "Analiza la calidad de los datos antes de calcular una tendencia numérica.".to_owned()
        })?;
        let date_profile = profile
            .columns
            .iter()
            .find(|column| column.name == date_column)
            .ok_or_else(|| {
                format!("La columna de fecha '{date_column}' no existe en el perfil.")
            })?;
        let is_temporal = date_profile.privacy_signal.is_none()
            && (date_profile.data_type.eq_ignore_ascii_case("Date")
                || date_profile
                    .data_type
                    .to_ascii_lowercase()
                    .starts_with("datetime")
                || date_profile.suggested_type.as_deref() == Some("date"));
        if !is_temporal {
            return Err(format!(
                "La columna '{date_column}' no es una fecha elegible."
            ));
        }
        let value_profile = profile
            .columns
            .iter()
            .find(|column| column.name == value_column)
            .ok_or_else(|| {
                format!("La columna numérica '{value_column}' no existe en el perfil.")
            })?;
        if value_profile.privacy_signal.is_some() || value_profile.outlier_count.is_none() {
            return Err(format!(
                "La columna '{value_column}' no es una métrica numérica elegible."
            ));
        }

        let cancellation_app = app.clone();
        let is_cancelled = || {
            cancellation_app
                .state::<DatasetState>()
                .temporal_was_cancelled(generation)
        };
        ensure_not_cancelled(is_cancelled())?;
        // FUN-18: month-first text dates are read as the profile found them.
        let month_first = dataset.profile.as_ref().is_some_and(|profile| {
            profile.columns.iter().any(|column| {
                column.name == date_column && column.date_order.as_deref() == Some("mdy")
            })
        });
        if dataset.source_backed {
            let (source_path, expected_file_size, row_count) =
                current_source_backed_context(dataset).ok_or_else(|| {
                    "El archivo grande cambió o ya no está disponible.".to_owned()
                })?;
            let extension = dataset_extension(&source_path)?;
            let source_format = current_duckdb_file_source(dataset).map(|(_, format)| format);
            // The lock only covers reading the plan: the series is computed
            // without it, so paging, undo or saving do not wait (ARQ-04).
            // `stamp` tells afterwards whether the dataset is still the one
            // the series was computed for.
            let stamp = DatasetMutationStamp::capture(dataset);
            drop(current);
            // AUD-034: the profile's working copy of an unchanged file has
            // every column under the dataset's names (the generated ones of a
            // file without header too), so it is read instead of parsing the
            // file again for two columns.
            let profile_copy =
                source_format.and_then(|format| reusable_profile_copy(&source_path, format));
            let (_snapshot_directory, snapshot_path) = if let Some(copy) = &profile_copy {
                (None, copy.to_path_buf())
            } else if extension == "parquet" {
                (None, source_path.clone())
            } else {
                let snapshot_cancellation_app = app.clone();
                let source_format = source_format.ok_or_else(|| {
                    "Este formato no permite ver tendencias en el tiempo con archivos grandes."
                        .to_owned()
                })?;
                let (directory, snapshot) = source_temporal_projection_snapshot(
                    &source_path,
                    source_format,
                    &date_column,
                    &value_column,
                    move || {
                        snapshot_cancellation_app
                            .state::<DatasetState>()
                            .temporal_was_cancelled(generation)
                    },
                )?;
                (Some(directory), snapshot)
            };
            let series = source_temporal_aggregation_summary(
                &snapshot_path,
                row_count,
                &date_column,
                &value_column,
                aggregation,
                month_first,
                &is_cancelled,
            )?;
            let (_, final_file_size, _) = validate_dataset_file(&source_path)?;
            if final_file_size != expected_file_size {
                return Err(
                    "El archivo grande cambió durante el cálculo de la tendencia.".to_owned(),
                );
            }
            if !state
                .current
                .lock_recovering()
                .as_ref()
                .is_some_and(|dataset| stamp.matches(dataset))
            {
                return Err(
                    "Los datos cambiaron durante el cálculo de la tendencia; vuelve a intentarlo."
                        .to_owned(),
                );
            }
            Ok(series)
        } else if let Some((snapshot_path, _, row_count)) =
            current_history_parquet_snapshot(dataset)
        {
            source_temporal_aggregation_summary(
                &snapshot_path,
                row_count,
                &date_column,
                &value_column,
                aggregation,
                month_first,
                &is_cancelled,
            )
        } else {
            temporal_aggregation_summary(
                &dataset.frame,
                &date_column,
                &value_column,
                aggregation,
                month_first,
                &is_cancelled,
            )
        }
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted("El cálculo temporal se interrumpió", &error)
    })?
}
