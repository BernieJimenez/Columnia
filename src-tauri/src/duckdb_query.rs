use std::{
    collections::HashSet,
    ffi::{CStr, CString},
    fs::{self, File},
    io::{BufWriter, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use duckdb::{
    types::{TimeUnit, Value, ValueRef},
    Connection,
};
use polars::prelude::{DataFrame, ParquetWriter};

use crate::dataset::{
    DatasetColumn, DatasetQueryResult, OPERATION_CANCELLED_MESSAGE, PLAUSIBLE_DATE_YEARS,
};

const QUERY_POLL_INTERVAL: Duration = Duration::from_millis(10);
/// REN-01: how often DuckDB is asked how far a long copy has gone.
const PROGRESS_POLL_INTERVAL: Duration = Duration::from_millis(250);
/// Options of every `COPY ... TO ... (FORMAT PARQUET)` that creates a working
/// copy. 65 536 rows per row group (DuckDB's default is 122 880) equals
/// `SOURCE_PROFILE_BLOCK_ROWS` and is a multiple of `LOCAL_QUERY_BLOCK_ROWS`,
/// so a block of those reads never crosses groups and each column chunk is
/// decompressed once per group instead of 2.75 to 8 times.
const PARQUET_COPY_OPTIONS: &str = "FORMAT PARQUET, ROW_GROUP_SIZE 65536";
const DUCKDB_MEMORY_LIMIT: &str = "512MB";
/// REN-01: the working copy of a large file and its count of distinct values
/// take twice as long under 512 MB (2019-Oct: 25 s against 15 s); 1 GB keeps
/// the app under the 1 536 MiB working set of the large-dataset benchmark.
const DUCKDB_LARGE_FILE_MEMORY_LIMIT: &str = "1GB";
const DUCKDB_MAX_TEMP_DIRECTORY_SIZE: &str = "8GB";

pub(crate) struct DuckDbQuerySpec {
    pub(crate) bounded_query: String,
    pub(crate) count_query: String,
    pub(crate) offset: usize,
    pub(crate) limit: usize,
    pub(crate) dataset_view_query: Option<String>,
    pub(crate) current_order_column: Option<String>,
    pub(crate) compared_order_column: Option<String>,
}

#[derive(Clone, Copy)]
enum DatasetSource<'a> {
    Frame(&'a DataFrame),
    Parquet(&'a Path),
    File {
        path: &'a Path,
        format: DuckDbFileFormat,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DuckDbFileFormat {
    Parquet,
    Delimited { delimiter: u8 },
    DelimitedWithoutHeader { delimiter: u8, column_count: usize },
    Json,
}

#[cfg(test)]
pub(crate) fn execute_duckdb_query<C>(
    current: &DataFrame,
    compared: Option<&DataFrame>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::Frame(current),
        compared.map(DatasetSource::Frame),
        spec,
        is_cancelled,
    )
}

pub(crate) fn execute_duckdb_query_from_parquet<C>(
    current_path: &Path,
    compared: Option<&DataFrame>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::Parquet(current_path),
        compared.map(DatasetSource::Frame),
        spec,
        is_cancelled,
    )
}

pub(crate) fn execute_duckdb_query_from_parquet_sources<C>(
    current_path: &Path,
    compared_path: Option<&Path>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::Parquet(current_path),
        compared_path.map(DatasetSource::Parquet),
        spec,
        is_cancelled,
    )
}

pub(crate) fn execute_duckdb_query_from_frame_and_parquet<C>(
    current: &DataFrame,
    compared_path: &Path,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::Frame(current),
        Some(DatasetSource::Parquet(compared_path)),
        spec,
        is_cancelled,
    )
}

pub(crate) fn execute_duckdb_query_from_file<C>(
    current_path: &Path,
    current_format: DuckDbFileFormat,
    compared: Option<&DataFrame>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::File {
            path: current_path,
            format: current_format,
        },
        compared.map(DatasetSource::Frame),
        spec,
        is_cancelled,
    )
}

pub(crate) fn execute_duckdb_query_from_file_sources<C>(
    current_path: &Path,
    current_format: DuckDbFileFormat,
    compared_path: Option<&Path>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_query_with_source(
        DatasetSource::File {
            path: current_path,
            format: current_format,
        },
        compared_path.map(DatasetSource::Parquet),
        spec,
        is_cancelled,
    )
}

#[cfg(test)]
pub(crate) fn materialize_file_to_parquet(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    column_order: Option<&[String]>,
) -> Result<(), String> {
    let connection = Connection::open_in_memory()
        .map_err(|error| format!("No se pudo preparar la copia de trabajo: {error}"))?;
    copy_file_to_parquet(
        &connection,
        source_path,
        source_format,
        destination,
        column_order,
    )
}

pub(crate) fn materialize_file_to_parquet_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    column_order: Option<&[String]>,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        copy_file_to_parquet(
            connection,
            source_path,
            source_format,
            destination,
            column_order,
        )
    })
}

/// LIM-08: the one snapshot copy behind the cancellable and the test entry
/// points: same projection (nested JSON as text), same COPY.
fn copy_file_to_parquet(
    connection: &Connection,
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    column_order: Option<&[String]>,
) -> Result<(), String> {
    let resource_directory = tempfile::tempdir().map_err(|error| {
        format!("No se pudo preparar el espacio temporal para la copia protegida: {error}")
    })?;
    configure_duckdb_resources(connection, resource_directory.path())?;
    let copy = copy_to_parquet_statement(
        connection,
        source_path,
        source_format,
        destination,
        column_order,
    )?;
    connection
        .execute_batch(&format!("SET preserve_insertion_order = true; {copy}"))
        .map_err(|error| format!("DuckDB no pudo crear la copia protegida: {error}"))?;
    Ok(())
}

/// The `COPY ... TO ... (FORMAT PARQUET)` statement of a snapshot copy.
fn copy_to_parquet_statement(
    connection: &Connection,
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    column_order: Option<&[String]>,
) -> Result<String, String> {
    let source = file_scan_expression(source_path, source_format)?;
    let destination = destination
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    let projection = match column_order {
        None => "*".to_owned(),
        Some(columns) if matches!(source_format, DuckDbFileFormat::Json) => {
            json_projection(connection, &source, columns)?
        }
        Some([]) => return Err("El JSON no contiene columnas utilizables.".to_owned()),
        Some(columns) => columns
            .iter()
            .map(|column| quote_identifier(column))
            .collect::<Vec<_>>()
            .join(", "),
    };
    Ok(format!(
        "COPY (SELECT {projection} FROM {source}) TO '{destination}' ({PARQUET_COPY_OPTIONS})"
    ))
}

/// REN-01: like [`materialize_file_to_parquet_with_cancel`] for a delimited
/// file, but it passes DuckDB's own progress of the copy (0.0 to 1.0) to
/// `progress` while it runs, so a copy of a large file does not look stuck.
pub(crate) fn materialize_file_to_parquet_with_progress<C, P>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    is_cancelled: &C,
    mut progress: P,
) -> Result<(), String>
where
    C: Fn() -> bool,
    P: FnMut(f64),
{
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    let native = NativeDuckDb::open()?;
    let resource_directory = tempfile::tempdir().map_err(|error| {
        format!("No se pudo preparar el espacio temporal para la copia protegida: {error}")
    })?;
    let copy = {
        // SAFETY: `native` owns the database and outlives this connection,
        // which is dropped at the end of the block and does not close it.
        let connection = unsafe { Connection::open_from_raw(native.database) }
            .map_err(|error| format!("No se pudo iniciar DuckDB para la operación: {error}"))?;
        configure_duckdb_resources_with_limit(
            &connection,
            resource_directory.path(),
            DUCKDB_LARGE_FILE_MEMORY_LIMIT,
        )?;
        copy_to_parquet_statement(&connection, source_path, source_format, destination, None)?
    };
    for setting in [
        "SET preserve_insertion_order = true",
        "SET enable_progress_bar = true",
        "SET enable_progress_bar_print = false",
    ] {
        native
            .execute(setting)
            .map_err(|error| format!("DuckDB no pudo preparar la copia protegida: {error}"))?;
    }
    run_native_with_progress(&native, &copy, is_cancelled, &mut progress)?
        .map_err(|error| format!("DuckDB no pudo crear la copia protegida: {error}"))
}

/// Runs `statement` on `native` in another thread while this one passes
/// DuckDB's progress (0.0 to 1.0) to `progress` and interrupts the statement
/// when `is_cancelled` turns true. The outer error is a cancellation or a
/// crash; the inner one is DuckDB's.
fn run_native_with_progress<C, P>(
    native: &NativeDuckDb,
    statement: &str,
    is_cancelled: &C,
    progress: &mut P,
) -> Result<Result<(), String>, String>
where
    C: Fn() -> bool,
    P: FnMut(f64),
{
    let mut cancelled = false;
    let outcome = thread::scope(|scope| {
        let worker = scope.spawn(|| native.execute(statement));
        while !worker.is_finished() {
            // AUD-032: DuckDB clears its interrupt mark when a statement
            // starts, so one interrupt sent just before that is lost: repeat
            // it on every lap while the statement is alive.
            if cancelled || is_cancelled() {
                cancelled = true;
                native.interrupt();
            }
            let percentage = native.progress();
            if percentage >= 0.0 {
                progress((percentage / 100.0).clamp(0.0, 1.0));
            }
            thread::sleep(PROGRESS_POLL_INTERVAL);
        }
        worker.join()
    });
    if cancelled {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    outcome.map_err(|_| "La operación de DuckDB terminó inesperadamente.".to_owned())
}

/// REN-14: like [`materialize_file_query_to_parquet_with_cancel`], passing
/// DuckDB's progress of the write (0.0 to 1.0) to `progress`, so rewriting a
/// large file for a recipe does not look stuck.
pub(crate) fn materialize_file_query_to_parquet_with_progress<C, P>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
    destination: &Path,
    is_cancelled: &C,
    mut progress: P,
) -> Result<(), String>
where
    C: Fn() -> bool,
    P: FnMut(f64),
{
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    let native = NativeDuckDb::open()?;
    let resource_directory = tempfile::tempdir().map_err(|error| {
        format!(
            "No se pudo preparar el espacio temporal para la receta del archivo grande: {error}"
        )
    })?;
    {
        // SAFETY: `native` owns the database and outlives this connection,
        // which is dropped at the end of the block and does not close it.
        let connection = unsafe { Connection::open_from_raw(native.database) }
            .map_err(|error| format!("No se pudo iniciar DuckDB para la operación: {error}"))?;
        configure_duckdb_resources_with_limits(
            &connection,
            resource_directory.path(),
            DUCKDB_LARGE_FILE_MEMORY_LIMIT,
            &large_file_temp_directory_limit(resource_directory.path()),
        )?;
        register_file_view(&connection, "dataset", source_path, source_format, None)?;
    }
    for setting in [
        "SET preserve_insertion_order = true",
        "SET enable_progress_bar = true",
        "SET enable_progress_bar_print = false",
    ] {
        native.execute(setting).map_err(|error| {
            format!("DuckDB no pudo preparar la receta del archivo grande: {error}")
        })?;
    }
    let destination = destination
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    let statement = format!("COPY ({query}) TO '{destination}' ({PARQUET_COPY_OPTIONS})");
    run_native_with_progress(&native, &statement, is_cancelled, &mut progress)?.map_err(|error| {
        crate::dataset::explain_invalid_recipe_date(format!(
            "DuckDB no pudo publicar la receta del archivo grande: {error}"
        ))
    })
}

/// REN-01: DuckDB's progress of a running native count, readable from the
/// thread that waits for it.
pub(crate) struct NativeProgress {
    native: Arc<NativeDuckDb>,
    /// AUD-026: set by [`NativeProgress::interrupt`] and read by the count's
    /// fallback, which runs on connections `native.interrupt` does not reach.
    cancelled: Arc<AtomicBool>,
    /// AUD-107: progress of the fallback, which DuckDB's progress cannot see.
    fallback: Arc<FallbackProgress>,
    /// Highest fraction returned so far, as `f64` bits (order-preserving for
    /// non-negative values), so the bar never moves back.
    shown: AtomicU64,
}

/// AUD-107: columns the out-of-memory fallback has finished, out of `total`
/// (0 while the fallback has not started).
#[derive(Default)]
struct FallbackProgress {
    total: AtomicUsize,
    done: AtomicUsize,
}

impl NativeProgress {
    /// How far the running count has gone (0.0 to 1.0), if known. Once the
    /// fallback runs, it is the share of columns it has finished; DuckDB's own
    /// figure stays at whatever the failed statement reached. The result never
    /// drops below a value already returned, so the switch can hold the bar
    /// for a while but not send it backwards.
    pub(crate) fn fraction(&self) -> Option<f64> {
        let total = self.fallback.total.load(Ordering::Acquire);
        let raw = if total > 0 {
            let done = self.fallback.done.load(Ordering::Acquire);
            (done as f64 / total as f64).clamp(0.0, 1.0)
        } else {
            let percentage = self.native.progress();
            if percentage < 0.0 {
                return None;
            }
            (percentage / 100.0).clamp(0.0, 1.0)
        };
        let previous = f64::from_bits(self.shown.fetch_max(raw.to_bits(), Ordering::AcqRel));
        Some(raw.max(previous))
    }

    /// Stops the running statement, or the fallback count that replaced it;
    /// the count then ends with an error.
    pub(crate) fn interrupt(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.native.interrupt();
    }

    /// AUD-032: interrupts the count and waits for its thread. DuckDB clears
    /// its interrupt mark when a statement starts, so a single interrupt can
    /// be lost; it is repeated every 10 ms until the thread ends. The wait has
    /// no limit on purpose: the thread reads a snapshot that must not go away
    /// while it runs, and the fallback count also stops on the cancel flag.
    pub(crate) fn interrupt_and_join(
        &self,
        handle: DistinctCountWorker,
    ) -> thread::Result<Result<Vec<usize>, String>> {
        while !handle.is_finished() {
            self.interrupt();
            thread::sleep(Duration::from_millis(10));
        }
        handle.join()
    }
}

/// The thread of a native distinct count and its per-column result.
pub(crate) type DistinctCountWorker = thread::JoinHandle<Result<Vec<usize>, String>>;

/// REN-01: counts the distinct non-null values of each column of a Parquet
/// file on its own thread, through a native connection whose progress the
/// returned [`NativeProgress`] reads. If DuckDB runs out of memory, the count
/// falls back to counting one column at a time, which reports the columns done.
pub(crate) fn spawn_parquet_distinct_count(
    path: &Path,
    columns: &[String],
) -> Result<(NativeProgress, DistinctCountWorker), String> {
    spawn_parquet_distinct_count_with_limit(path, columns, DUCKDB_LARGE_FILE_MEMORY_LIMIT)
}

fn spawn_parquet_distinct_count_with_limit(
    path: &Path,
    columns: &[String],
    memory_limit: &str,
) -> Result<(NativeProgress, DistinctCountWorker), String> {
    let native = Arc::new(NativeDuckDb::open()?);
    let worker_native = Arc::clone(&native);
    let cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancelled);
    let fallback = Arc::new(FallbackProgress::default());
    let worker_fallback = Arc::clone(&fallback);
    let memory_limit = memory_limit.to_owned();
    let path = path.to_owned();
    let columns = columns.to_vec();
    let handle = thread::spawn(move || {
        if columns.is_empty() {
            return Ok(Vec::new());
        }
        // AUD-118: an interrupt can land on any preparation step, not only on
        // the count; whichever step fails with the flag up was cancelled.
        let cancelled_or =
            |error: String| distinct_count_preparation_error(&worker_cancelled, error);
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el conteo de valores distintos del archivo grande: {error}"
            )
        })?;
        // SAFETY: `worker_native` owns the database and outlives this
        // connection, which does not close it.
        let connection =
            unsafe { Connection::open_from_raw(worker_native.database) }.map_err(|error| {
                cancelled_or(format!(
                    "No se pudo iniciar DuckDB para la operación: {error}"
                ))
            })?;
        configure_duckdb_resources_with_limit(
            &connection,
            resource_directory.path(),
            &memory_limit,
        )
        .map_err(&cancelled_or)?;
        register_file_view(
            &connection,
            "dataset",
            &path,
            DuckDbFileFormat::Parquet,
            None,
        )
        .map_err(&cancelled_or)?;
        let projections = columns
            .iter()
            .map(|column| format!("COUNT(DISTINCT {})", quote_identifier(column)))
            .collect::<Vec<_>>()
            .join(", ");
        for setting in [
            "SET enable_progress_bar = true",
            "SET enable_progress_bar_print = false",
        ] {
            worker_native.execute(setting).map_err(|error| {
                cancelled_or(format!(
                    "DuckDB no pudo preparar el conteo de valores distintos: {error}"
                ))
            })?;
        }
        match worker_native.execute(&format!(
            "CREATE TABLE distinct_counts AS SELECT {projections} FROM dataset"
        )) {
            Ok(()) => {}
            // The cancellation interrupted this very statement.
            Err(_) if worker_cancelled.load(Ordering::Acquire) => {
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            Err(error) if is_duckdb_out_of_memory(&error) => {
                drop(connection);
                return count_file_distinct_non_null_reporting(
                    &path,
                    DuckDbFileFormat::Parquet,
                    &columns,
                    move || worker_cancelled.load(Ordering::Acquire),
                    Some(&worker_fallback),
                );
            }
            Err(error) => {
                return Err(format!("DuckDB no pudo contar valores distintos: {error}"));
            }
        }
        let counts = connection
            .query_row("SELECT * FROM distinct_counts", [], |row| {
                (0..columns.len())
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<duckdb::Result<Vec<_>>>()
            })
            .map_err(|error| format!("DuckDB no pudo leer los valores distintos: {error}"))?;
        counts
            .into_iter()
            .zip(&columns)
            .map(|(count, column)| {
                usize::try_from(count).map_err(|_| {
                    format!(
                        "El conteo de valores distintos de la columna {column} excede la capacidad local."
                    )
                })
            })
            .collect()
    });
    Ok((
        NativeProgress {
            native,
            cancelled,
            fallback,
            shown: AtomicU64::new(0),
        },
        handle,
    ))
}

/// AUD-118: the error of a preparation step of the distinct count. If the
/// cancel flag is up, the step failed because of the interrupt, so the person
/// sees the cancellation and not DuckDB's «INTERRUPT Error».
fn distinct_count_preparation_error(cancelled: &AtomicBool, error: String) -> String {
    if cancelled.load(Ordering::Acquire) {
        OPERATION_CANCELLED_MESSAGE.to_owned()
    } else {
        error
    }
}

/// REN-01: an in-memory DuckDB database and connection opened through the C
/// API, because the `duckdb` crate cannot read the progress of a running
/// statement from another thread.
struct NativeDuckDb {
    database: duckdb::ffi::duckdb_database,
    connection: duckdb::ffi::duckdb_connection,
}

// SAFETY: DuckDB lets another thread interrupt a connection or read its
// progress while a statement runs on it; nothing else is shared. `Sync` only
// covers `progress` and `interrupt`: `execute` (and opening connections on
// `database`) must be called by one thread at a time, the one running the
// statement, because the native connection cannot run two queries at once.
// The compiler does not enforce this; whoever shares the type must keep it.
unsafe impl Send for NativeDuckDb {}
unsafe impl Sync for NativeDuckDb {}

impl NativeDuckDb {
    fn open() -> Result<Self, String> {
        use duckdb::ffi;
        let mut database: ffi::duckdb_database = std::ptr::null_mut();
        // SAFETY: a null path opens an in-memory database.
        if unsafe { ffi::duckdb_open(std::ptr::null(), &mut database) } != ffi::DuckDBSuccess {
            return Err("No se pudo iniciar DuckDB para la operación.".to_owned());
        }
        let mut connection: ffi::duckdb_connection = std::ptr::null_mut();
        // SAFETY: `database` was just opened.
        if unsafe { ffi::duckdb_connect(database, &mut connection) } != ffi::DuckDBSuccess {
            // SAFETY: the database is closed once, here.
            unsafe { ffi::duckdb_close(&mut database) };
            return Err("No se pudo conectar con DuckDB para la operación.".to_owned());
        }
        Ok(Self {
            database,
            connection,
        })
    }

    fn execute(&self, statement: &str) -> Result<(), String> {
        use duckdb::ffi;
        let statement = CString::new(statement)
            .map_err(|_| "La consulta contiene un carácter nulo.".to_owned())?;
        // SAFETY: an all-zero result is the empty value DuckDB fills in.
        let mut result: ffi::duckdb_result = unsafe { std::mem::zeroed() };
        // SAFETY: the connection is open and `statement` is a C string.
        let state = unsafe { ffi::duckdb_query(self.connection, statement.as_ptr(), &mut result) };
        let error = (state != ffi::DuckDBSuccess).then(|| {
            // SAFETY: the message, if any, lives until the result is destroyed.
            let message = unsafe { ffi::duckdb_result_error(&mut result) };
            if message.is_null() {
                "error desconocido".to_owned()
            } else {
                unsafe { CStr::from_ptr(message) }
                    .to_string_lossy()
                    .into_owned()
            }
        });
        // SAFETY: the result is destroyed once, after its message was copied.
        unsafe { ffi::duckdb_destroy_result(&mut result) };
        error.map_or(Ok(()), Err)
    }

    /// The percentage done of the running statement, or a negative value when
    /// DuckDB cannot tell.
    fn progress(&self) -> f64 {
        // SAFETY: the connection stays open while `self` lives.
        unsafe { duckdb::ffi::duckdb_query_progress(self.connection) }.percentage
    }

    fn interrupt(&self) {
        // SAFETY: the connection stays open while `self` lives.
        unsafe { duckdb::ffi::duckdb_interrupt(self.connection) }
    }
}

impl Drop for NativeDuckDb {
    fn drop(&mut self) {
        // SAFETY: both handles were opened in `open` and are closed once.
        unsafe {
            duckdb::ffi::duckdb_disconnect(&mut self.connection);
            duckdb::ffi::duckdb_close(&mut self.database);
        }
    }
}

pub(crate) fn materialize_file_to_parquet_with_projection<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    projection: &str,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    if projection.trim().is_empty() {
        return Err("La selección de columnas del archivo grande no puede estar vacía.".to_owned());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para la copia protegida: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        let source = file_scan_expression(source_path, source_format)?;
        let destination = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let query = format!(
            "SET preserve_insertion_order = true; COPY (SELECT {projection} FROM {source}) TO '{destination}' ({PARQUET_COPY_OPTIONS})"
        );
        connection
            .execute_batch(&query)
            .map_err(|error| format!("DuckDB no pudo crear la copia protegida: {error}"))?;
        Ok(())
    })
}

pub(crate) fn export_file_to_json_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para la exportación JSON: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        let source = file_scan_expression(source_path, source_format)?;
        let destination = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let query = format!(
            "SET preserve_insertion_order = true; COPY (SELECT * FROM {source}) TO '{destination}' (FORMAT JSON, ARRAY true)"
        );
        connection
            .execute_batch(&query)
            .map_err(|error| format!("DuckDB no pudo crear la exportación JSON: {error}"))?;
        Ok(())
    })
}

pub(crate) fn export_file_to_csv_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    export_file_to_delimited_with_cancel(source_path, source_format, destination, ',', is_cancelled)
}

/// The file as CSV with `delimiter` between fields (`;` for Excel, UX-03).
pub(crate) fn export_file_to_delimited_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    delimiter: char,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para la exportación CSV: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        // A single writer keeps wide source-backed exports within the bounded
        // memory contract while preserve_insertion_order retains input order.
        connection
            .execute_batch("SET threads = 1;")
            .map_err(|error| {
                format!("DuckDB no pudo limitar los hilos de exportación CSV: {error}")
            })?;
        // Every value is read as text, as the in-memory path does, so that a
        // large file exports `1.50`, `1e5` or `2020-01-05` unchanged (DAT-02).
        let source = file_scan_expression(source_path, source_format)?;
        let destination = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let projection = csv_export_projection(connection, &source, delimiter == ';')?;
        let query = format!(
            "SET preserve_insertion_order = true; COPY (SELECT {projection} FROM {source}) TO '{destination}' (FORMAT CSV, HEADER, DELIMITER '{delimiter}')"
        );
        connection
            .execute_batch(&query)
            .map_err(|error| format!("DuckDB no pudo crear la exportación CSV: {error}"))?;
        Ok(())
    })
}

pub(crate) fn export_file_to_sql_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation_with_cancel_state(is_cancelled, |connection, cancelled| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para la exportación SQL: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        // Every value is read as text, as the in-memory path does, so that a
        // large file exports `1.50`, `1e5` or `2020-01-05` unchanged (DAT-02).
        let source = file_scan_expression(source_path, source_format)?;
        let source_columns = describe_source_columns(connection, &source)?;
        let projection = source_columns
            .iter()
            .map(|(name, data_type)| {
                let identifier = quote_identifier(name);
                if is_sql_text_projection(data_type) {
                    format!("CAST({identifier} AS VARCHAR) AS {identifier}")
                } else {
                    identifier
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let statement = format!("SELECT {projection} FROM {source}");
        let mut query = connection
            .prepare(&statement)
            .map_err(|error| format!("DuckDB no pudo preparar la exportación SQL: {error}"))?;
        let mut rows = query
            .query([])
            .map_err(|error| format!("DuckDB no pudo ejecutar la exportación SQL: {error}"))?;
        let result_statement = rows
            .as_ref()
            .ok_or_else(|| "DuckDB no devolvió el esquema de la exportación SQL.".to_owned())?;
        let columns = result_statement.column_names();
        let sql_types = source_columns
            .iter()
            .map(|(_, data_type)| duckdb_sql_type(data_type))
            .collect::<Vec<_>>();
        let mut output = BufWriter::new(
            File::create(destination)
                .map_err(|error| format!("No se pudo crear la exportación SQL: {error}"))?,
        );
        writeln!(output, "{SQL_SCRIPT_HEADER}")
            .map_err(|error| format!("No se pudo escribir el encabezado SQL: {error}"))?;
        writeln!(output, "BEGIN TRANSACTION;")
            .map_err(|error| format!("No se pudo escribir el inicio SQL: {error}"))?;
        writeln!(output, "DROP TABLE IF EXISTS \"dataset\";")
            .map_err(|error| format!("No se pudo escribir la limpieza SQL: {error}"))?;
        write!(output, "CREATE TABLE \"dataset\" (")
            .map_err(|error| format!("No se pudo escribir el esquema SQL: {error}"))?;
        for (index, column) in columns.iter().enumerate() {
            if index > 0 {
                write!(output, ", ")
                    .map_err(|error| format!("No se pudo escribir el esquema SQL: {error}"))?;
            }
            write!(output, "{} {}", quote_identifier(column), sql_types[index])
                .map_err(|error| format!("No se pudo escribir el esquema SQL: {error}"))?;
        }
        writeln!(output, ");")
            .map_err(|error| format!("No se pudo cerrar el esquema SQL: {error}"))?;

        while let Some(row) = rows
            .next()
            .map_err(|error| format!("DuckDB no pudo leer una fila SQL: {error}"))?
        {
            if cancelled.load(Ordering::Acquire) {
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            write!(output, "INSERT INTO \"dataset\" (")
                .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
            for (index, column) in columns.iter().enumerate() {
                if index > 0 {
                    write!(output, ", ")
                        .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
                }
                write!(output, "{}", quote_identifier(column))
                    .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
            }
            write!(output, ") VALUES (")
                .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
            for index in 0..columns.len() {
                if index > 0 {
                    write!(output, ", ")
                        .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
                }
                let value = row
                    .get_ref(index)
                    .map_err(|error| format!("No se pudo leer una columna SQL: {error}"))?;
                write!(output, "{}", duckdb_sql_value(value)?)
                    .map_err(|error| format!("No se pudo escribir una fila SQL: {error}"))?;
            }
            writeln!(output, ");")
                .map_err(|error| format!("No se pudo cerrar una fila SQL: {error}"))?;
        }
        if cancelled.load(Ordering::Acquire) {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        writeln!(output, "COMMIT;")
            .map_err(|error| format!("No se pudo escribir el cierre SQL: {error}"))?;
        output
            .flush()
            .map_err(|error| format!("No se pudo sincronizar la exportación SQL: {error}"))?;
        Ok(())
    })
}

/// A column for SQL Server: dates and times travel as ISO text, which
/// SQL Server converts to DATE, TIME or DATETIME2; a timestamp with a time
/// zone is moved to UTC first, since DATETIME2 rejects an offset.
fn tsql_text_projection(name: &str, data_type: &str) -> String {
    let identifier = quote_identifier(name);
    let upper = data_type.to_ascii_uppercase();
    if upper.starts_with("TIMESTAMP WITH TIME ZONE") || upper == "TIMESTAMPTZ" {
        // `make_timestamp(epoch_us(..))` is a UTC TIMESTAMP built with core
        // functions; `timezone('UTC', ..)` would need the ICU extension.
        // `epoch_us` of ±infinity is NULL, so those keep their own text and
        // SQL Server rejects them instead of receiving an empty cell.
        format!(
            "CASE WHEN isinf({identifier}) THEN CAST({identifier} AS VARCHAR) ELSE CAST(make_timestamp(epoch_us({identifier})) AS VARCHAR) END AS {identifier}"
        )
    } else if is_sql_text_projection(data_type) {
        format!("CAST({identifier} AS VARCHAR) AS {identifier}")
    } else {
        identifier
    }
}

/// The table's columns. With `fitted_text`, every VARCHAR column is sized
/// from its longest value, which costs one extra read of the file.
fn tsql_columns(
    connection: &Connection,
    source: &str,
    source_columns: &[(String, String)],
    fitted_text: bool,
) -> Result<Vec<crate::tsql_script::TsqlColumn>, String> {
    let mut columns = source_columns
        .iter()
        .map(|(name, data_type)| crate::tsql_script::TsqlColumn {
            name: name.clone(),
            declaration: crate::tsql_script::tsql_type_for_duckdb(data_type),
        })
        .collect::<Vec<_>>();
    if !fitted_text {
        return Ok(columns);
    }
    let text_columns = source_columns
        .iter()
        .enumerate()
        .filter(|(_, (_, data_type))| data_type.trim().eq_ignore_ascii_case("VARCHAR"))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    if text_columns.is_empty() {
        return Ok(columns);
    }
    // strlen counts UTF-8 bytes, never fewer than SQL Server's UTF-16 units.
    let aggregates = text_columns
        .iter()
        .map(|&index| {
            format!(
                "max(strlen({}))",
                quote_identifier(&source_columns[index].0)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let lengths = connection
        .prepare(&format!("SELECT {aggregates} FROM {source}"))
        .and_then(|mut statement| {
            statement.query_row([], |row| {
                (0..text_columns.len())
                    .map(|position| row.get::<_, Option<i64>>(position))
                    .collect::<duckdb::Result<Vec<_>>>()
            })
        })
        .map_err(|error| format!("DuckDB no pudo medir los textos para SQL Server: {error}"))?;
    for (&index, length) in text_columns.iter().zip(lengths) {
        columns[index].declaration = crate::tsql_script::fitted_nvarchar(
            length.map(|length| usize::try_from(length).unwrap_or(usize::MAX)),
        );
    }
    Ok(columns)
}

/// One cell of the projection built by `tsql_text_projection`.
fn duckdb_tsql_value(value: ValueRef<'_>) -> Result<crate::tsql_script::TsqlValue<'_>, String> {
    use crate::tsql_script::TsqlValue;
    Ok(match value {
        ValueRef::Null => TsqlValue::Null,
        ValueRef::Boolean(value) => TsqlValue::Bit(value),
        ValueRef::TinyInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::SmallInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::Int(value) => TsqlValue::Number(value.to_string()),
        ValueRef::BigInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::HugeInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::UTinyInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::USmallInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::UInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::UBigInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::UHugeInt(value) => TsqlValue::Number(value.to_string()),
        ValueRef::Decimal(value) => TsqlValue::Number(value.to_string()),
        ValueRef::Float(value) if value.is_finite() => TsqlValue::Number(value.to_string()),
        ValueRef::Double(value) if value.is_finite() => TsqlValue::Number(value.to_string()),
        ValueRef::Float(_) | ValueRef::Double(_) => {
            return Err(
                "SQL Server no puede guardar valores numéricos no finitos (NaN o infinito)."
                    .to_owned(),
            )
        }
        ValueRef::Text(value) => TsqlValue::Text(String::from_utf8_lossy(value)),
        ValueRef::Blob(value) | ValueRef::Geometry(value) => TsqlValue::Binary(value),
        // Dates, times and timestamps never get here: `tsql_text_projection`
        // already cast them to VARCHAR, so they arrive as `Text`.
        other => {
            return Err(format!(
                "SQL Server no admite una columna de tipo {:?}; conviértela a texto en Limpiar.",
                other.data_type()
            ))
        }
    })
}

/// The «Script T-SQL» of a large file, streamed row by row (2026-10-31).
pub(crate) fn export_file_to_tsql_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    target: crate::tsql_script::TsqlTarget,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation_with_cancel_state(is_cancelled, |connection, cancelled| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para el script T-SQL: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        let source = file_scan_expression(source_path, source_format)?;
        let source_columns = describe_source_columns(connection, &source)?;
        // Measured before the row query: a second query on this connection
        // would close its stream.
        let columns = tsql_columns(connection, &source, &source_columns, target.fitted_text())?;
        let projection = source_columns
            .iter()
            .map(|(name, data_type)| tsql_text_projection(name, data_type))
            .collect::<Vec<_>>()
            .join(", ");
        let mut query = connection
            .prepare(&format!("SELECT {projection} FROM {source}"))
            .map_err(|error| format!("DuckDB no pudo preparar el script T-SQL: {error}"))?;
        let mut rows = query.query([]).map_err(|error| {
            format!("DuckDB no pudo leer el archivo para el script T-SQL: {error}")
        })?;
        let output = BufWriter::with_capacity(
            64 * 1024,
            File::create(destination)
                .map_err(|error| format!("No se pudo crear el script T-SQL: {error}"))?,
        );
        let mut writer = crate::tsql_script::TsqlScriptWriter::begin(output, &target, &columns)?;
        while let Some(row) = rows.next().map_err(|error| {
            format!("DuckDB no pudo leer una fila para el script T-SQL: {error}")
        })? {
            if cancelled.load(Ordering::Acquire) {
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            let mut values = Vec::with_capacity(columns.len());
            for index in 0..columns.len() {
                let value = row
                    .get_ref(index)
                    .map_err(|error| format!("No se pudo leer una columna para T-SQL: {error}"))?;
                values.push(duckdb_tsql_value(value)?);
            }
            writer.push_row(values)?;
        }
        if cancelled.load(Ordering::Acquire) {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        writer.finish()?;
        Ok(())
    })
}

/// The CSV of the BULK INSERT package for a large file: UTF-8 with header,
/// booleans as 1 and 0 for BIT, and no spreadsheet formula protection, since
/// the file goes to a database (2026-10-31). Returns the table's columns.
pub(crate) fn export_file_to_bulk_csv_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    destination: &Path,
    fitted_text: bool,
    is_cancelled: C,
) -> Result<Vec<crate::tsql_script::TsqlColumn>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para el paquete BULK INSERT: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        // AUD-041: no `SET threads = 1` here. The order of the rows is held by
        // `SET preserve_insertion_order = true` in the `COPY` below, which
        // DuckDB honours with several threads (the CSV writer reorders the
        // batches); one thread only made the largest step of the package slower.
        let source = file_scan_expression(source_path, source_format)?;
        let source_columns = describe_source_columns(connection, &source)?;
        let projection = source_columns
            .iter()
            .map(|(name, data_type)| {
                if data_type.to_ascii_uppercase().starts_with("BOOL") {
                    let identifier = quote_identifier(name);
                    format!("CAST({identifier} AS TINYINT) AS {identifier}")
                } else {
                    tsql_text_projection(name, data_type)
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let destination = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        connection
            .execute_batch(&format!(
                "SET preserve_insertion_order = true; COPY (SELECT {projection} FROM {source}) TO '{destination}' (FORMAT CSV, HEADER, DELIMITER ',', QUOTE '\"')"
            ))
            .map_err(|error| format!("DuckDB no pudo crear el CSV del paquete BULK INSERT: {error}"))?;
        tsql_columns(connection, &source, &source_columns, fitted_text)
    })
}

pub(crate) fn materialize_file_query_to_parquet(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
    destination: &Path,
) -> Result<(), String> {
    let connection = Connection::open_in_memory().map_err(|error| {
        format!("No se pudo iniciar DuckDB para la receta del archivo grande: {error}")
    })?;
    let resource_directory = tempfile::tempdir().map_err(|error| {
        format!(
            "No se pudo preparar el espacio temporal para la receta del archivo grande: {error}"
        )
    })?;
    configure_duckdb_resources(&connection, resource_directory.path())?;
    register_file_view(&connection, "dataset", source_path, source_format, None)?;
    let destination = destination
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    let statement = format!(
        "SET preserve_insertion_order = true; COPY ({query}) TO '{destination}' ({PARQUET_COPY_OPTIONS})"
    );
    connection.execute_batch(&statement).map_err(|error| {
        crate::dataset::explain_invalid_recipe_date(format!(
            "DuckDB no pudo publicar la receta del archivo grande: {error}"
        ))
    })
}

pub(crate) fn materialize_file_query_to_parquet_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
    destination: &Path,
    is_cancelled: C,
) -> Result<(), String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para la receta del archivo grande: {error}")
        })?;
        // REN-14: a recipe rewrites a large file; it may need more memory and
        // temporary disk than a query (dropping duplicates sorts every row).
        configure_duckdb_resources_with_limits(
            connection,
            resource_directory.path(),
            DUCKDB_LARGE_FILE_MEMORY_LIMIT,
            &large_file_temp_directory_limit(resource_directory.path()),
        )?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let destination = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let statement = format!(
            "SET preserve_insertion_order = true; COPY ({query}) TO '{destination}' ({PARQUET_COPY_OPTIONS})"
        );
        connection.execute_batch(&statement).map_err(|error| {
            crate::dataset::explain_invalid_recipe_date(format!(
                "DuckDB no pudo publicar la receta del archivo grande: {error}"
            ))
        })
    })
}

pub(crate) struct DuckDbFileSourcesQuery<'a> {
    pub(crate) current_path: &'a Path,
    pub(crate) current_format: DuckDbFileFormat,
    pub(crate) compared_path: &'a Path,
    pub(crate) compared_format: DuckDbFileFormat,
    pub(crate) dataset_view_query: &'a str,
    pub(crate) query: &'a str,
    pub(crate) destination: &'a Path,
    pub(crate) current_order_column: &'a str,
    pub(crate) compared_order_column: &'a str,
    pub(crate) max_rows: Option<usize>,
}

#[cfg(test)]
pub(crate) fn materialize_file_sources_query_to_parquet(
    request: DuckDbFileSourcesQuery<'_>,
) -> Result<usize, String> {
    materialize_file_sources_query_to_parquet_with_cancel(request, || false)
}

pub(crate) fn materialize_file_sources_query_to_parquet_with_cancel<C>(
    request: DuckDbFileSourcesQuery<'_>,
    is_cancelled: C,
) -> Result<usize, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el espacio temporal para el resultado del archivo grande: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(
            connection,
            "__columnia_current",
            request.current_path,
            request.current_format,
            Some(request.current_order_column),
        )?;
        register_file_view(
            connection,
            "__columnia_compared",
            request.compared_path,
            request.compared_format,
            Some(request.compared_order_column),
        )?;
        connection
            .execute_batch(request.dataset_view_query)
            .map_err(|error| {
                format!("DuckDB no pudo preparar el resultado del archivo grande: {error}")
            })?;

        let count_query = format!(
            "SELECT COUNT(*) FROM ({}) AS __columnia_join_count",
            request.query
        );
        let total_i64 = connection
            .query_row(&count_query, [], |row| row.get::<_, i64>(0))
            .map_err(|error| {
                format!("DuckDB no pudo contar el resultado del archivo grande: {error}")
            })?;
        let row_count = usize::try_from(total_i64).map_err(|_| {
            "DuckDB devolvió un conteo de resultado del archivo grande inválido.".to_owned()
        })?;
        if let Some(limit) = request.max_rows {
            if row_count > limit {
                return Err(format!(
                    "El resultado del archivo grande produciría {row_count} filas y supera el límite local de {limit}."
                ));
            }
        }

        let destination = request
            .destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let statement = format!(
            "SET preserve_insertion_order = true; COPY ({}) TO '{destination}' ({PARQUET_COPY_OPTIONS})",
            request.query
        );
        connection.execute_batch(&statement).map_err(|error| {
            format!("DuckDB no pudo publicar el resultado del archivo grande: {error}")
        })?;
        Ok(row_count)
    })
}

pub(crate) struct DuckDbFileSourcesScalarQuery<'a> {
    pub(crate) current_path: &'a Path,
    pub(crate) current_format: DuckDbFileFormat,
    pub(crate) compared_path: &'a Path,
    pub(crate) compared_format: DuckDbFileFormat,
    pub(crate) query: &'a str,
}

pub(crate) fn query_file_sources_scalar_with_cancel<C>(
    request: DuckDbFileSourcesScalarQuery<'_>,
    is_cancelled: C,
) -> Result<i64, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el espacio temporal para validar la consolidación de archivos grandes: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(
            connection,
            "__columnia_current",
            request.current_path,
            request.current_format,
            None,
        )?;
        register_file_view(
            connection,
            "__columnia_compared",
            request.compared_path,
            request.compared_format,
            None,
        )?;
        connection
            .query_row(request.query, [], |row| row.get::<_, i64>(0))
            .map_err(|error| {
                format!("DuckDB no pudo validar la consolidación de archivos grandes: {error}")
            })
    })
}

/// The first column of every row of `query` over the file, as text.
pub(crate) fn query_file_strings(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
) -> Result<Vec<String>, String> {
    execute_duckdb_operation(
        || false,
        |connection| {
            let resource_directory = tempfile::tempdir().map_err(|error| {
                format!(
                    "No se pudo preparar el espacio temporal de la consulta del archivo grande: {error}"
                )
            })?;
            configure_duckdb_resources(connection, resource_directory.path())?;
            register_file_view(connection, "dataset", source_path, source_format, None)?;
            let mut statement = connection.prepare(query).map_err(|error| {
                format!("DuckDB no pudo preparar la consulta del archivo grande: {error}")
            })?;
            let rows = statement
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| format!("DuckDB no pudo consultar el archivo grande: {error}"))?;
            rows.collect::<Result<Vec<_>, _>>().map_err(|error| {
                format!("DuckDB no pudo leer la consulta del archivo grande: {error}")
            })
        },
    )
}

/// The first row of `query` over the file as a row number and a text, or
/// `None` when the query returns no rows.
pub(crate) fn query_file_first_row(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
) -> Result<Option<(i64, String)>, String> {
    execute_duckdb_operation(
        || false,
        |connection| {
            let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal de la validación del archivo grande: {error}")
        })?;
            configure_duckdb_resources(connection, resource_directory.path())?;
            register_file_view(connection, "dataset", source_path, source_format, None)?;
            let mut statement = connection.prepare(query).map_err(|error| {
                format!("DuckDB no pudo preparar la validación del archivo grande: {error}")
            })?;
            let mut rows = statement
                .query([])
                .map_err(|error| format!("DuckDB no pudo validar el archivo grande: {error}"))?;
            rows.next()
                .map_err(|error| {
                    format!("DuckDB no pudo leer la validación del archivo grande: {error}")
                })?
                .map(|row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))
                .transpose()
                .map_err(|error: duckdb::Error| {
                    format!("DuckDB no pudo leer la validación del archivo grande: {error}")
                })
        },
    )
}

pub(crate) fn query_file_scalar(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
) -> Result<i64, String> {
    query_file_scalar_with_cancel(source_path, source_format, query, || false)
}

fn query_file_scalar_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    query: &str,
    is_cancelled: C,
) -> Result<i64, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el espacio temporal para el conteo del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        connection
            .query_row(query, [], |row| row.get::<_, i64>(0))
            .map_err(|error| {
                format!("DuckDB no pudo contar los cambios del archivo grande: {error}")
            })
    })
}

pub(crate) fn count_file_rows<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    is_cancelled: C,
) -> Result<usize, String>
where
    C: Fn() -> bool + Send + 'static,
{
    let count = query_file_scalar_with_cancel(
        source_path,
        source_format,
        "SELECT COUNT(*) FROM dataset",
        is_cancelled,
    )?;
    usize::try_from(count)
        .map_err(|_| "El número de filas del archivo grande excede la capacidad local.".to_owned())
}

pub(crate) fn count_file_nulls<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    is_cancelled: C,
) -> Result<Vec<usize>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el espacio temporal para el diccionario del archivo grande: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        columns
            .iter()
            .map(|column| {
                let identifier = quote_identifier(column);
                let query = format!("SELECT COUNT(*) FROM dataset WHERE {identifier} IS NULL");
                let count: i64 =
                    connection
                        .query_row(&query, [], |row| row.get(0))
                        .map_err(|error| {
                            format!(
                                "DuckDB no pudo contar los nulos de la columna {column}: {error}"
                            )
                        })?;
                usize::try_from(count).map_err(|_| {
                    format!("El conteo de nulos de la columna {column} excede la capacidad local.")
                })
            })
            .collect()
    })
}

pub(crate) fn count_file_distinct_non_null<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    is_cancelled: C,
) -> Result<Vec<usize>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    count_file_distinct_non_null_reporting(source_path, source_format, columns, is_cancelled, None)
}

/// Like [`count_file_distinct_non_null`]; if the count falls back to one
/// column at a time, `progress` receives the columns finished.
fn count_file_distinct_non_null_reporting<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    is_cancelled: C,
    progress: Option<&FallbackProgress>,
) -> Result<Vec<usize>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    // REN-01: only the columns; distinct whole rows are the costly part.
    count_file_distinct(
        source_path,
        source_format,
        columns,
        false,
        is_cancelled,
        progress,
    )
    .map(|(_, counts)| counts)
}

#[cfg(test)]
pub(crate) fn count_file_distinct_rows_and_non_null_columns<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    is_cancelled: C,
) -> Result<(usize, Vec<usize>), String>
where
    C: Fn() -> bool + Send + 'static,
{
    count_file_distinct(
        source_path,
        source_format,
        columns,
        true,
        is_cancelled,
        None,
    )
}

/// Distinct non-null values of each column and, with `count_rows`, distinct
/// whole rows (0 otherwise).
fn count_file_distinct<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    count_rows: bool,
    is_cancelled: C,
    progress: Option<&FallbackProgress>,
) -> Result<(usize, Vec<usize>), String>
where
    C: Fn() -> bool + Send + 'static,
{
    if columns.is_empty() {
        return Ok((0, Vec::new()));
    }
    execute_duckdb_operation_with_cancel_state(is_cancelled, |connection, cancelled| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el conteo de valores distintos del archivo grande: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let row_fields = columns
            .iter()
            .enumerate()
            .map(|(index, column)| format!("field_{index} := {}", quote_identifier(column)))
            .collect::<Vec<_>>()
            .join(", ");
        let column_projections = columns
            .iter()
            .map(|column| format!("COUNT(DISTINCT {})", quote_identifier(column)))
            .collect::<Vec<_>>()
            .join(", ");
        let row_projection = if count_rows {
            format!("COUNT(DISTINCT struct_pack({row_fields}))")
        } else {
            "0".to_owned()
        };
        let query = format!("SELECT {row_projection}, {column_projections} FROM dataset");
        let raw_counts = match connection.query_row(&query, [], |row| {
            let distinct_rows = row.get::<_, i64>(0)?;
            let distinct_columns = columns
                .iter()
                .enumerate()
                .map(|(index, _)| row.get::<_, i64>(index + 1))
                .collect::<duckdb::Result<Vec<_>>>()?;
            Ok((distinct_rows, distinct_columns))
        }) {
            Ok(counts) => counts,
            Err(error) if is_duckdb_out_of_memory(&error.to_string()) => {
                if let Some(progress) = progress {
                    progress.total.store(columns.len(), Ordering::Release);
                }
                count_distinct_sequentially(connection, columns, count_rows, cancelled, progress)?
            }
            Err(error) => {
                return Err(format!(
                    "DuckDB no pudo contar filas y valores distintos: {error}"
                ))
            }
        };
        let distinct_rows = usize::try_from(raw_counts.0)
            .map_err(|_| "El conteo de filas distintas excede la capacidad local.".to_owned())?;
        let distinct_columns = raw_counts
            .1
            .into_iter()
            .zip(columns)
            .map(|(count, column)| {
                usize::try_from(count).map_err(|_| {
                    format!(
                        "El conteo de valores distintos de la columna {column} excede la capacidad local."
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((distinct_rows, distinct_columns))
    })
}

// Multiple DISTINCT aggregate states compete for the same 512 MB budget.
// A separate GROUP BY per result can spill independently, including wide rows.
// This connection belongs only to the count operation, so order is irrelevant.
fn count_distinct_sequentially(
    connection: &Connection,
    columns: &[String],
    count_rows: bool,
    cancelled: &AtomicBool,
    progress: Option<&FallbackProgress>,
) -> Result<(i64, Vec<i64>), String> {
    if cancelled.load(Ordering::Acquire) {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    connection
        .execute_batch("SET threads = 1; SET preserve_insertion_order = false;")
        .map_err(|error| format!("No se pudo preparar el conteo de memoria acotada: {error}"))?;
    // Keeping whole rows or long texts in the hash table does not fit the
    // memory limit (a 486 MiB CSV with a free-text column ran out even with one
    // thread). Rows and text values are compared by a 128-bit MD5 fingerprint
    // instead; like the near-duplicate fingerprints, a collision is
    // negligible (about 1e-28 for a million values). Other types stay exact.
    let text_columns = connection
        .prepare("SELECT column_name FROM (DESCRIBE dataset) WHERE column_type = 'VARCHAR'")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| row.get::<_, String>(0))?
                .collect::<duckdb::Result<HashSet<_>>>()
        })
        .map_err(|error| {
            format!("No se pudieron leer los tipos para el conteo acotado: {error}")
        })?;
    let count = |projection: &str| -> Result<i64, String> {
        if cancelled.load(Ordering::Acquire) {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        connection
            .query_row(
                &format!("SELECT COUNT(DISTINCT {projection}) FROM dataset"),
                [],
                |row| row.get(0),
            )
            .map_err(|error| format!("No se pudo completar el conteo con memoria acotada: {error}"))
    };
    let row_fields = columns
        .iter()
        .enumerate()
        .map(|(index, column)| format!("field_{index} := {}", quote_identifier(column)))
        .collect::<Vec<_>>()
        .join(", ");
    let rows = if columns.is_empty() || !count_rows {
        0
    } else {
        count(&format!(
            "md5_number(CAST(to_json(struct_pack({row_fields})) AS VARCHAR))"
        ))?
    };
    let columns = columns
        .iter()
        .map(|column| {
            let identifier = quote_identifier(column);
            let counted = if text_columns.contains(column) {
                count(&format!("md5_number({identifier})"))
            } else {
                count(&identifier)
            };
            if let Some(progress) = progress {
                progress.done.fetch_add(1, Ordering::Release);
            }
            counted
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok((rows, columns))
}

pub(crate) fn count_file_values_not_equal<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    excluded_value: &str,
    is_cancelled: C,
) -> Result<Vec<usize>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de valores del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let excluded_value = duckdb_sql_string_literal(excluded_value);
        columns
            .iter()
            .map(|column| {
                let identifier = quote_identifier(column);
                let query = format!(
                    "SELECT COUNT(*) FROM dataset WHERE {identifier} IS NOT NULL AND CAST({identifier} AS VARCHAR) <> {excluded_value}"
                );
                let count: i64 = connection
                    .query_row(&query, [], |row| row.get(0))
                    .map_err(|error| {
                        format!(
                            "DuckDB no pudo contar los valores protegibles de la columna {column}: {error}"
                        )
                    })?;
                usize::try_from(count).map_err(|_| {
                    format!(
                        "El conteo de valores protegibles de la columna {column} excede la capacidad local."
                    )
                })
            })
            .collect()
    })
}

/// The type a fully numeric text column takes, with the rules of the
/// in-memory `cast_fully_numeric_columns` (RV18 / FUN-07).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NumericCastTarget {
    /// Every value is a whole number that fits in 64 bits.
    Integer,
    /// Every value is a whole number written as a decimal (`10.0`, `1e+05`).
    IntegerFromDecimal,
    /// Every value is a finite decimal that f64 holds exactly (the shortest
    /// f64 form keeps its digits, as in `decimal_fits_in_f64`), or is written
    /// in scientific notation.
    Decimal,
}

/// AUD-030: whether a DuckDB error is its out-of-memory error. DuckDB gives no
/// error code through this API, so the decision reads its English text; this is
/// the only place that does, and a test provokes the real error so that a
/// change of wording breaks the test and not the fallbacks that depend on it.
pub(crate) fn is_duckdb_out_of_memory(error: &str) -> bool {
    error.to_ascii_lowercase().contains("out of memory")
}

/// The value of a text expression trimmed like Rust's `str::trim`
/// (Unicode `White_Space`, AUD-018): RE2 `\s` is ASCII only and leaves out
/// the vertical tab, NEL and the `Z` separators (no-break space, em space...).
pub(crate) fn trimmed_text_sql(expression: &str) -> String {
    const SPACE: &str = r"[\s\x0B\x{85}\p{Z}]";
    format!("regexp_replace(CAST(({expression}) AS VARCHAR), '^{SPACE}+|{SPACE}+$', '', 'g')")
}

/// The SQL that converts a text expression to `target`.
pub(crate) fn numeric_cast_sql(expression: &str, target: NumericCastTarget) -> String {
    let value = trimmed_text_sql(expression);
    match target {
        NumericCastTarget::Integer => format!("CAST({value} AS BIGINT)"),
        NumericCastTarget::IntegerFromDecimal => {
            format!("CAST(CAST({value} AS DOUBLE) AS BIGINT)")
        }
        NumericCastTarget::Decimal => format!("CAST({value} AS DOUBLE)"),
    }
}

/// One column whose gap is filled with its lower median.
pub(crate) struct LowerMedianRequest<'a> {
    pub(crate) column: &'a str,
    /// Read the finite values as `f64` (otherwise as 64-bit integers).
    pub(crate) as_double: bool,
    /// The conversion the same plan applies to a text column.
    pub(crate) cast: Option<NumericCastTarget>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum LowerMedian {
    Integer(i64),
    Number(f64),
}

/// Test log of the DuckDB queries that compute lower medians: the columns
/// each one reads (the stage may run on any thread).
#[cfg(test)]
pub(crate) static LOWER_MEDIAN_QUERIES: std::sync::Mutex<Vec<Vec<String>>> =
    std::sync::Mutex::new(Vec::new());

/// REN-14 / AUD-035: the lower median (`observed[(n - 1) / 2]` once sorted)
/// of each requested Parquet column, as `impute_missing_values_in_columns`
/// fills a gap: of the integers, or of the finite values read as `f64`. One
/// DuckDB connection and one pass read every column; `quantile_disc(x, 0.5)`
/// is the element at `ceil(n / 2) - 1`, the lower median, and keeps the
/// column type (no detour through DOUBLE for integers). An entry is `None`
/// when its column has no gap to fill or no value.
pub(crate) fn parquet_lower_medians<C>(
    path: &Path,
    requests: &[LowerMedianRequest<'_>],
    is_cancelled: C,
) -> Result<Vec<Option<LowerMedian>>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if requests.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir()
            .map_err(|error| format!("No se pudo preparar el cálculo de la mediana: {error}"))?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", path, DuckDbFileFormat::Parquet, None)?;
        let select = requests
            .iter()
            .flat_map(|request| {
                let column = quote_identifier(request.column);
                // A text column that the same plan types reads its numbers
                // with the conversion the plan applies.
                let base = request.cast.map_or_else(
                    || column.clone(),
                    |target| numeric_cast_sql(&column, target),
                );
                let median = if request.as_double {
                    let value = format!("CAST({base} AS DOUBLE)");
                    format!("quantile_disc({value}, 0.5) FILTER (WHERE isfinite({value}))")
                } else {
                    format!("quantile_disc({base}, 0.5)")
                };
                [
                    format!("count(*) FILTER (WHERE {column} IS NULL)"),
                    format!("CAST({median} AS VARCHAR)"),
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        #[cfg(test)]
        if let Ok(mut log) = LOWER_MEDIAN_QUERIES.lock() {
            log.push(requests.iter().map(|r| r.column.to_owned()).collect());
        }
        let values = connection
            .query_row(&query, [], |row| {
                (0..requests.len())
                    .map(|index| {
                        Ok((
                            row.get::<_, i64>(index * 2)?,
                            row.get::<_, Option<String>>(index * 2 + 1)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo calcular la mediana: {error}"))?;
        values
            .into_iter()
            .zip(requests)
            .map(|((gaps, median), request)| {
                let Some(median) = median.filter(|_| gaps > 0) else {
                    return Ok(None);
                };
                if request.as_double {
                    median
                        .parse::<f64>()
                        .map(|value| Some(LowerMedian::Number(value)))
                        .map_err(|_| format!("La mediana '{median}' no es un número."))
                } else {
                    median
                        .parse::<i64>()
                        .map(|value| Some(LowerMedian::Integer(value)))
                        .map_err(|_| format!("La mediana '{median}' no es un entero."))
                }
            })
            .collect()
    })
}

#[cfg(test)]
pub(crate) fn parquet_lower_median_integer(
    path: &Path,
    column: &str,
    cast: Option<NumericCastTarget>,
) -> Result<Option<i64>, String> {
    let request = LowerMedianRequest {
        column,
        as_double: false,
        cast,
    };
    Ok(
        match parquet_lower_medians(path, &[request], || false)?.pop() {
            Some(Some(LowerMedian::Integer(value))) => Some(value),
            _ => None,
        },
    )
}

#[cfg(test)]
pub(crate) fn parquet_lower_median_number(
    path: &Path,
    column: &str,
    cast: Option<NumericCastTarget>,
) -> Result<Option<f64>, String> {
    let request = LowerMedianRequest {
        column,
        as_double: true,
        cast,
    };
    Ok(
        match parquet_lower_medians(path, &[request], || false)?.pop() {
            Some(Some(LowerMedian::Number(value))) => Some(value),
            _ => None,
        },
    )
}

pub(crate) fn count_file_expression_changes<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    expressions: &[(String, String)],
    is_cancelled: C,
) -> Result<(usize, Vec<usize>), String>
where
    C: Fn() -> bool + Send + 'static,
{
    if expressions.is_empty() {
        return Ok((0, Vec::new()));
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de cambios del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let predicates = expressions
            .iter()
            .map(|(column, expression)| {
                format!(
                    "{} IS DISTINCT FROM ({expression})",
                    quote_identifier(column)
                )
            })
            .collect::<Vec<_>>();
        let select = std::iter::once(format!(
            "COUNT(*) FILTER (WHERE {})",
            predicates.join(" OR ")
        ))
        .chain(
            predicates
                .iter()
                .map(|predicate| format!("COUNT(*) FILTER (WHERE {predicate})")),
        )
        .collect::<Vec<_>>()
        .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection
            .prepare(&query)
            .map_err(|error| format!("DuckDB no pudo preparar el conteo de cambios: {error}"))?;
        let counts = statement
            .query_row([], |row| {
                (0..=expressions.len())
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo contar los cambios: {error}"))?;
        let counts = counts
            .into_iter()
            .map(|count| {
                usize::try_from(count)
                    .map_err(|_| "El conteo de cambios excede la capacidad local.".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let (affected_row_count, changed_cell_counts) = counts
            .split_first()
            .ok_or_else(|| "DuckDB no devolvió el conteo de cambios.".to_owned())?;
        Ok((*affected_row_count, changed_cell_counts.to_vec()))
    })
}

pub(crate) fn count_file_predicate_matches<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    predicates: &[String],
    is_cancelled: C,
) -> Result<(usize, Vec<usize>), String>
where
    C: Fn() -> bool + Send + 'static,
{
    if predicates.is_empty() {
        return Ok((0, Vec::new()));
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de predicados del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let select = std::iter::once(format!(
            "COUNT(*) FILTER (WHERE {})",
            predicates.join(" OR ")
        ))
        .chain(
            predicates
                .iter()
                .map(|predicate| format!("COUNT(*) FILTER (WHERE {predicate})")),
        )
        .collect::<Vec<_>>()
        .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection
            .prepare(&query)
            .map_err(|error| format!("DuckDB no pudo preparar el conteo de predicados: {error}"))?;
        let counts = statement
            .query_row([], |row| {
                (0..=predicates.len())
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo contar los predicados: {error}"))?;
        let counts = counts
            .into_iter()
            .map(|count| {
                usize::try_from(count)
                    .map_err(|_| "El conteo de predicados excede la capacidad local.".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let (affected_row_count, matches) = counts
            .split_first()
            .ok_or_else(|| "DuckDB no devolvió el conteo de predicados.".to_owned())?;
        Ok((*affected_row_count, matches.to_vec()))
    })
}

pub(crate) struct FileNumericCandidateStats {
    pub(crate) non_null_count: usize,
    pub(crate) integer_count: usize,
    pub(crate) float_count: usize,
    pub(crate) leading_zero_count: usize,
    pub(crate) decimal_token_count: usize,
    pub(crate) precision_loss_count: usize,
    pub(crate) dot_grouped_count: usize,
    pub(crate) dot_decimal_count: usize,
}

/// Whole thousands grouped by dots, as `is_dot_grouped` reads them in memory.
const DOT_GROUPED_PATTERN: &str = r"^[+-]?[1-9][0-9]{0,2}([.][0-9]{3})+$";

/// Counts the cells of `identifier` whose points can be thousands («1.234»)
/// and the numbers whose point can only be decimal («8.75»), as
/// `PointReading` does in memory.
pub(crate) fn dot_count_expressions(identifier: &str) -> [String; 2] {
    let trimmed = format!("TRIM(CAST({identifier} AS VARCHAR))");
    let grouped = format!(
        "regexp_matches({trimmed}, {})",
        duckdb_sql_string_literal(DOT_GROUPED_PATTERN)
    );
    [
        format!("COUNT(*) FILTER (WHERE {grouped})"),
        format!(
            "COUNT(*) FILTER (WHERE strpos({trimmed}, '.') > 0 AND NOT ({grouped}) AND TRY_CAST({trimmed} AS DOUBLE) IS NOT NULL)"
        ),
    ]
}

pub(crate) fn count_file_numeric_candidate_stats<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[String],
    is_cancelled: C,
) -> Result<Vec<FileNumericCandidateStats>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario numérico del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let select = columns
            .iter()
            .flat_map(|column| {
                let identifier = quote_identifier(column);
                let [dot_grouped, dot_decimal] = dot_count_expressions(&identifier);
                let trimmed = format!("TRIM(CAST({identifier} AS VARCHAR))");
                let integer = format!("TRY_CAST({trimmed} AS BIGINT)");
                let floating = format!("TRY_CAST({trimmed} AS DOUBLE)");
                let finite = format!("{floating} IS NOT NULL AND isfinite({floating})");
                let leading_zero = format!(
                    "regexp_matches({trimmed}, {})",
                    duckdb_sql_string_literal(r"^[+-]?0[0-9]")
                );
                let decimal_token = format!(
                    "strpos({trimmed}, '.') > 0 OR strpos(lower({trimmed}), 'e') > 0"
                );
                let precision_loss = format!(
                    "{finite} AND ABS({floating}) > 9007199254740992 AND TRUNC({floating}) = {floating}"
                );
                [
                    format!("COUNT(*) FILTER (WHERE {identifier} IS NOT NULL)"),
                    format!(
                        "COUNT(*) FILTER (WHERE {identifier} IS NOT NULL AND {integer} IS NOT NULL)"
                    ),
                    format!(
                        "COUNT(*) FILTER (WHERE {identifier} IS NOT NULL AND {finite})"
                    ),
                    format!(
                        "COUNT(*) FILTER (WHERE {identifier} IS NOT NULL AND {leading_zero})"
                    ),
                    format!(
                        "COUNT(*) FILTER (WHERE {identifier} IS NOT NULL AND ({decimal_token}))"
                    ),
                    format!(
                        "COUNT(*) FILTER (WHERE {identifier} IS NOT NULL AND {precision_loss})"
                    ),
                    dot_grouped,
                    dot_decimal,
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection
            .prepare(&query)
            .map_err(|error| format!("DuckDB no pudo preparar la inferencia numérica: {error}"))?;
        let counts = statement
            .query_row([], |row| {
                (0..columns.len() * 8)
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo calcular la inferencia numérica: {error}"))?;
        counts
            .as_chunks::<8>()
            .0
            .iter()
            .map(|counts| {
                let values = counts
                    .iter()
                    .map(|count| {
                        usize::try_from(*count)
                            .map_err(|_| "El conteo numérico excede la capacidad local.".to_owned())
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(FileNumericCandidateStats {
                    non_null_count: values[0],
                    integer_count: values[1],
                    float_count: values[2],
                    leading_zero_count: values[3],
                    decimal_token_count: values[4],
                    precision_loss_count: values[5],
                    dot_grouped_count: values[6],
                    dot_decimal_count: values[7],
                })
            })
            .collect()
    })
}

pub(crate) fn sample_file_column_values_with_cancel<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    column: &str,
    limit: usize,
    is_cancelled: C,
) -> Result<Vec<String>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if limit == 0 {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el muestreo del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let identifier = quote_identifier(column);
        let query = format!(
            "SELECT CAST({identifier} AS VARCHAR) FROM dataset WHERE {identifier} IS NOT NULL LIMIT {limit}"
        );
        let mut statement = connection.prepare(&query).map_err(|error| {
            format!("DuckDB no pudo preparar el muestreo del archivo grande: {error}")
        })?;
        let mut rows = statement.query([]).map_err(|error| {
            format!("DuckDB no pudo muestrear la columna del archivo grande: {error}")
        })?;
        let mut values = Vec::new();
        while let Some(row) = rows.next().map_err(|error| {
            format!("DuckDB no pudo leer la muestra del archivo grande: {error}")
        })? {
            values.push(
                row.get::<_, String>(0).map_err(|error| {
                    format!("DuckDB no pudo leer un valor de la muestra: {error}")
                })?,
            );
        }
        Ok(values)
    })
}

pub(crate) struct FileDateParseStats {
    pub(crate) non_null_count: usize,
    pub(crate) parsed_count: usize,
    pub(crate) in_range_count: usize,
}

pub(crate) fn count_file_date_parse_stats<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    parsed_expressions: &[(String, String)],
    is_cancelled: C,
) -> Result<Vec<FileDateParseStats>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if parsed_expressions.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de fechas del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let select = parsed_expressions
            .iter()
            .flat_map(|(column, parsed)| {
                let identifier = quote_identifier(column);
                [
                    format!("COUNT(*) FILTER (WHERE {identifier} IS NOT NULL)"),
                    format!("COUNT(*) FILTER (WHERE ({parsed}) IS NOT NULL)"),
                    format!(
                        "COUNT(*) FILTER (WHERE ({parsed}) IS NOT NULL AND EXTRACT(YEAR FROM ({parsed})) BETWEEN {} AND {})",
                        PLAUSIBLE_DATE_YEARS.start(),
                        PLAUSIBLE_DATE_YEARS.end()
                    ),
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection
            .prepare(&query)
            .map_err(|error| format!("DuckDB no pudo preparar la inferencia de fechas: {error}"))?;
        let counts = statement
            .query_row([], |row| {
                (0..parsed_expressions.len() * 3)
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo calcular la inferencia de fechas: {error}"))?;
        counts
            .as_chunks::<3>()
            .0
            .iter()
            .map(|counts| {
                let values = counts
                    .iter()
                    .map(|count| {
                        usize::try_from(*count).map_err(|_| {
                            "El conteo de fechas excede la capacidad local.".to_owned()
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(FileDateParseStats {
                    non_null_count: values[0],
                    parsed_count: values[1],
                    in_range_count: values[2],
                })
            })
            .collect()
    })
}

pub(crate) struct FileImputationStats {
    pub(crate) null_count: usize,
    pub(crate) replacement: Option<String>,
}

/// How a column is imputed: mode for text, lower median for numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileImputationKind {
    Text,
    Integer,
    Float,
}

pub(crate) fn count_file_imputation_stats<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[(String, FileImputationKind)],
    is_cancelled: C,
) -> Result<Vec<FileImputationStats>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de imputación del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let select = columns
            .iter()
            .flat_map(|(column, kind)| {
                let identifier = quote_identifier(column);
                let null_count = format!("COUNT(*) FILTER (WHERE {identifier} IS NULL)");
                let replacement = if *kind == FileImputationKind::Integer {
                    // AUD-111: the lower median inside the same aggregation,
                    // read as BIGINT so integers above 2^53 keep every digit.
                    format!("CAST(quantile_disc({identifier}, 0.5) AS VARCHAR)")
                } else if *kind == FileImputationKind::Float {
                    format!(
                        "CAST(quantile_disc({identifier}, 0.5) FILTER (WHERE isfinite({identifier})) AS VARCHAR)"
                    )
                } else {
                    format!(
                        "(SELECT value FROM (SELECT CAST({identifier} AS VARCHAR) AS value, COUNT(*) AS occurrences, MIN(__source_row) AS first_row FROM (SELECT {identifier}, ROW_NUMBER() OVER () AS __source_row FROM dataset) numbered WHERE {identifier} IS NOT NULL AND TRIM(CAST({identifier} AS VARCHAR)) <> '' GROUP BY {identifier} HAVING COUNT(*) >= 2 ORDER BY occurrences DESC, first_row LIMIT 1) mode)"
                    )
                };
                [null_count, replacement]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection.prepare(&query).map_err(|error| {
            format!("DuckDB no pudo preparar la imputación del archivo grande: {error}")
        })?;
        let values = statement
            .query_row([], |row| {
                (0..columns.len())
                    .map(|index| {
                        Ok((
                            row.get::<_, i64>(index * 2)?,
                            row.get::<_, Option<String>>(index * 2 + 1)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| {
                format!("DuckDB no pudo calcular la imputación del archivo grande: {error}")
            })?;
        values
            .into_iter()
            .map(|(null_count, replacement)| {
                Ok(FileImputationStats {
                    null_count: usize::try_from(null_count)
                        .map_err(|_| "El conteo de nulos excede la capacidad local.".to_owned())?,
                    replacement,
                })
            })
            .collect()
    })
}

pub(crate) struct FileOutlierStats {
    pub(crate) valid_count: usize,
    pub(crate) non_finite_count: usize,
    pub(crate) precision_loss_count: usize,
    pub(crate) q1: Option<f64>,
    pub(crate) q3: Option<f64>,
    pub(crate) median: Option<f64>,
}

pub(crate) fn count_file_outlier_stats<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    columns: &[(String, bool)],
    is_cancelled: C,
) -> Result<Vec<FileOutlierStats>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if columns.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario IQR del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let select = columns
            .iter()
            .flat_map(|(column, integer)| {
                let identifier = quote_identifier(column);
                let value = format!("CAST({identifier} AS DOUBLE)");
                let non_null = format!("{identifier} IS NOT NULL");
                let finite = format!("{non_null} AND isfinite({value})");
                let precision_loss = if *integer {
                    format!("{non_null} AND abs({value}) > 9007199254740992")
                } else {
                    "FALSE".to_owned()
                };
                let valid = if *integer {
                    format!("{finite} AND NOT ({precision_loss})")
                } else {
                    finite.clone()
                };
                let median = if *integer {
                    format!("quantile_disc(CASE WHEN {valid} THEN {value} ELSE NULL END, 0.5)")
                } else {
                    format!("quantile_cont(CASE WHEN {valid} THEN {value} ELSE NULL END, 0.5)")
                };
                [
                    format!("COUNT(*) FILTER (WHERE {valid})"),
                    format!("COUNT(*) FILTER (WHERE {non_null} AND NOT isfinite({value}))"),
                    format!("COUNT(*) FILTER (WHERE {precision_loss})"),
                    format!("quantile_cont(CASE WHEN {valid} THEN {value} ELSE NULL END, 0.25)"),
                    format!("quantile_cont(CASE WHEN {valid} THEN {value} ELSE NULL END, 0.75)"),
                    median,
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection.prepare(&query).map_err(|error| {
            format!("DuckDB no pudo preparar las estadísticas IQR del archivo grande: {error}")
        })?;
        let values = statement
            .query_row([], |row| {
                (0..columns.len())
                    .map(|index| {
                        Ok((
                            row.get::<_, i64>(index * 6)?,
                            row.get::<_, i64>(index * 6 + 1)?,
                            row.get::<_, i64>(index * 6 + 2)?,
                            row.get::<_, Option<f64>>(index * 6 + 3)?,
                            row.get::<_, Option<f64>>(index * 6 + 4)?,
                            row.get::<_, Option<f64>>(index * 6 + 5)?,
                        ))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| {
                format!("DuckDB no pudo calcular las estadísticas IQR del archivo grande: {error}")
            })?;
        values
            .into_iter()
            .map(
                |(valid_count, non_finite_count, precision_loss_count, q1, q3, median)| {
                    Ok(FileOutlierStats {
                        valid_count: usize::try_from(valid_count)
                            .map_err(|_| "El conteo IQR excede la capacidad local.".to_owned())?,
                        non_finite_count: usize::try_from(non_finite_count).map_err(|_| {
                            "El conteo de valores no finitos excede la capacidad local.".to_owned()
                        })?,
                        precision_loss_count: usize::try_from(precision_loss_count).map_err(
                            |_| {
                                "El conteo de pérdida de precisión excede la capacidad local."
                                    .to_owned()
                            },
                        )?,
                        q1,
                        q3,
                        median,
                    })
                },
            )
            .collect()
    })
}

pub(crate) fn count_file_boolean_candidates<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    normalized_expressions: &[(String, String)],
    is_cancelled: C,
) -> Result<Vec<(usize, usize)>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if normalized_expressions.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!("No se pudo preparar el diccionario de booleanos del archivo grande: {error}")
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let recognized = ["true", "yes", "si", "false", "no"]
            .into_iter()
            .map(duckdb_sql_string_literal)
            .collect::<Vec<_>>()
            .join(", ");
        let select = normalized_expressions
            .iter()
            .flat_map(|(_, expression)| {
                [
                    format!(
                        "COUNT(*) FILTER (WHERE {expression} IS NOT NULL AND {expression} <> '')"
                    ),
                    format!("COUNT(*) FILTER (WHERE {expression} IN ({recognized}))"),
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection.prepare(&query).map_err(|error| {
            format!("DuckDB no pudo preparar la detección de booleanos: {error}")
        })?;
        let counts = statement
            .query_row([], |row| {
                (0..normalized_expressions.len() * 2)
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| format!("DuckDB no pudo contar candidatos booleanos: {error}"))?;
        counts
            .as_chunks::<2>()
            .0
            .iter()
            .map(|counts| {
                let non_empty = usize::try_from(counts[0]).map_err(|_| {
                    "El conteo de valores booleanos excede la capacidad local.".to_owned()
                })?;
                let recognized = usize::try_from(counts[1]).map_err(|_| {
                    "El conteo de booleanos reconocidos excede la capacidad local.".to_owned()
                })?;
                Ok((non_empty, recognized))
            })
            .collect()
    })
}

pub(crate) struct FileTextTypeExpressions {
    pub(crate) column: String,
    pub(crate) normalized: String,
    pub(crate) integer: String,
    pub(crate) decimal: String,
    pub(crate) date: String,
    pub(crate) dots: [String; 2],
}

pub(crate) struct FileTextTypeStats {
    pub(crate) non_empty_count: usize,
    pub(crate) boolean_count: usize,
    pub(crate) integer_count: usize,
    pub(crate) decimal_count: usize,
    pub(crate) date_count: usize,
    pub(crate) dot_grouped_count: usize,
    pub(crate) dot_decimal_count: usize,
}

pub(crate) fn count_file_text_type_stats<C>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    expressions: &[FileTextTypeExpressions],
    is_cancelled: C,
) -> Result<Vec<FileTextTypeStats>, String>
where
    C: Fn() -> bool + Send + 'static,
{
    if expressions.is_empty() {
        return Ok(Vec::new());
    }
    execute_duckdb_operation(is_cancelled, |connection| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el diccionario de tipos de texto del archivo grande: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let recognized = ["true", "yes", "si", "false", "no"]
            .into_iter()
            .map(duckdb_sql_string_literal)
            .collect::<Vec<_>>()
            .join(", ");
        let select = expressions
            .iter()
            .flat_map(|expression| {
                [
                    format!(
                        "COUNT(*) FILTER (WHERE {} IS NOT NULL AND {} <> '')",
                        expression.normalized, expression.normalized
                    ),
                    format!(
                        "COUNT(*) FILTER (WHERE {} IN ({recognized}))",
                        expression.normalized
                    ),
                    format!("COUNT(*) FILTER (WHERE {})", expression.integer),
                    format!("COUNT(*) FILTER (WHERE {})", expression.decimal),
                    format!("COUNT(*) FILTER (WHERE {} IS NOT NULL)", expression.date),
                    expression.dots[0].clone(),
                    expression.dots[1].clone(),
                ]
            })
            .collect::<Vec<_>>()
            .join(", ");
        let query = format!("SELECT {select} FROM dataset");
        let mut statement = connection.prepare(&query).map_err(|error| {
            format!("DuckDB no pudo preparar la inferencia de tipos de texto: {error}")
        })?;
        let counts = statement
            .query_row([], |row| {
                (0..expressions.len() * 7)
                    .map(|index| row.get::<_, i64>(index))
                    .collect::<Result<Vec<_>, _>>()
            })
            .map_err(|error| {
                format!("DuckDB no pudo calcular la inferencia de tipos de texto: {error}")
            })?;
        counts
            .as_chunks::<7>()
            .0
            .iter()
            .map(|counts| {
                let values = counts
                    .iter()
                    .map(|count| {
                        usize::try_from(*count).map_err(|_| {
                            "El conteo de tipos de texto excede la capacidad local.".to_owned()
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(FileTextTypeStats {
                    non_empty_count: values[0],
                    boolean_count: values[1],
                    integer_count: values[2],
                    decimal_count: values[3],
                    date_count: values[4],
                    dot_grouped_count: values[5],
                    dot_decimal_count: values[6],
                })
            })
            .collect()
    })
}

pub(crate) fn stream_file_rows<C, F>(
    source_path: &Path,
    source_format: DuckDbFileFormat,
    mut on_row: F,
    is_cancelled: C,
) -> Result<Vec<DatasetColumn>, String>
where
    C: Fn() -> bool + Send + 'static,
    F: FnMut(&[Option<String>]) -> Result<(), String>,
{
    execute_duckdb_operation_with_cancel_state(is_cancelled, |connection, cancelled| {
        let resource_directory = tempfile::tempdir().map_err(|error| {
            format!(
                "No se pudo preparar el espacio temporal para enviar el archivo grande: {error}"
            )
        })?;
        configure_duckdb_resources(connection, resource_directory.path())?;
        register_file_view(connection, "dataset", source_path, source_format, None)?;
        let mut statement = connection
            .prepare("SELECT * FROM dataset")
            .map_err(|error| {
                format!("DuckDB no pudo preparar la transmisión del archivo grande: {error}")
            })?;
        let mut rows = statement.query([]).map_err(|error| {
            format!("DuckDB no pudo iniciar la transmisión del archivo grande: {error}")
        })?;
        let result_statement = rows
            .as_ref()
            .ok_or_else(|| "No se pudo leer la información del archivo grande.".to_owned())?;
        let columns = result_statement
            .column_names()
            .into_iter()
            .enumerate()
            .map(|(index, name)| DatasetColumn {
                name,
                data_type: format!("{:?}", result_statement.column_type(index)),
            })
            .collect::<Vec<_>>();
        while let Some(row) = rows.next().map_err(|error| {
            format!("DuckDB no pudo transmitir una fila del archivo grande: {error}")
        })? {
            if cancelled.load(Ordering::Acquire) {
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            let values = (0..columns.len())
                .map(|index| {
                    row.get_ref(index)
                        .map_err(|error| {
                            format!("DuckDB no pudo leer una celda del archivo grande: {error}")
                        })
                        .and_then(value_to_preview)
                })
                .collect::<Result<Vec<_>, _>>()?;
            on_row(&values)?;
        }
        Ok(columns)
    })
}

fn execute_duckdb_operation<C, F, T>(is_cancelled: C, operation: F) -> Result<T, String>
where
    C: Fn() -> bool + Send + 'static,
    F: FnOnce(&Connection) -> Result<T, String>,
{
    execute_duckdb_operation_with_cancel_state(is_cancelled, |connection, _| operation(connection))
}

fn execute_duckdb_operation_with_cancel_state<C, F, T>(
    is_cancelled: C,
    operation: F,
) -> Result<T, String>
where
    C: Fn() -> bool + Send + 'static,
    F: FnOnce(&Connection, &AtomicBool) -> Result<T, String>,
{
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    let connection = Connection::open_in_memory()
        .map_err(|error| format!("No se pudo iniciar DuckDB para la operación: {error}"))?;
    let interrupt = connection.interrupt_handle();
    let cancelled = Arc::new(AtomicBool::new(false));
    let stop_watcher = Arc::new(AtomicBool::new(false));
    let watcher_cancelled = Arc::clone(&cancelled);
    let watcher_stop = Arc::clone(&stop_watcher);
    let watcher = thread::spawn(move || {
        while !watcher_stop.load(Ordering::Acquire) {
            // AUD-032: once cancelled, keep interrupting until the operation
            // ends (the stop flag), because DuckDB clears its interrupt mark
            // when a statement starts and a single interrupt can be lost.
            if watcher_cancelled.load(Ordering::Acquire) || is_cancelled() {
                watcher_cancelled.store(true, Ordering::Release);
                interrupt.interrupt();
            }
            thread::sleep(QUERY_POLL_INTERVAL);
        }
    });

    let result = operation(&connection, &cancelled);
    stop_watcher.store(true, Ordering::Release);
    let watcher_joined = watcher.join().is_ok();

    if cancelled.load(Ordering::Acquire) {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    if !watcher_joined {
        return Err("El monitor de cancelación de DuckDB terminó inesperadamente.".to_owned());
    }
    result
}

fn execute_duckdb_query_with_source<C>(
    current: DatasetSource<'_>,
    compared: Option<DatasetSource<'_>>,
    spec: &DuckDbQuerySpec,
    is_cancelled: C,
) -> Result<DatasetQueryResult, String>
where
    C: Fn() -> bool + Send + 'static,
{
    execute_duckdb_operation(is_cancelled, |connection| {
        execute_query_with_connection(connection, current, compared, spec)
    })
}

fn execute_query_with_connection(
    connection: &Connection,
    current: DatasetSource<'_>,
    compared: Option<DatasetSource<'_>>,
    spec: &DuckDbQuerySpec,
) -> Result<DatasetQueryResult, String> {
    let directory = tempfile::tempdir()
        .map_err(|error| format!("No se pudo preparar el espacio temporal para DuckDB: {error}"))?;
    configure_duckdb_resources(connection, directory.path())?;
    let current_path = directory.path().join("dataset.parquet");
    if let Some(dataset_view_query) = &spec.dataset_view_query {
        let compared = compared.ok_or_else(|| {
            "La consulta DuckDB requiere un archivo comparado para construir el JOIN.".to_owned()
        })?;
        let compared_path = directory.path().join("compared.parquet");
        register_dataset_view(
            connection,
            "__columnia_current",
            current,
            &current_path,
            "activo",
            spec.current_order_column.as_deref(),
        )?;
        register_dataset_view(
            connection,
            "__columnia_compared",
            compared,
            &compared_path,
            "comparado",
            spec.compared_order_column.as_deref(),
        )?;
        connection
            .execute_batch(dataset_view_query)
            .map_err(|error| format!("DuckDB no pudo preparar la vista del JOIN: {error}"))?;
    } else {
        register_dataset_view(
            connection,
            "dataset",
            current,
            &current_path,
            "activo",
            spec.current_order_column.as_deref(),
        )?;
    }
    let source_files = [Some(current), compared]
        .into_iter()
        .flatten()
        .filter_map(|source| match source {
            DatasetSource::Frame(_) => None,
            DatasetSource::Parquet(path) | DatasetSource::File { path, .. } => Some(path),
        })
        .collect::<Vec<_>>();
    restrict_external_access(connection, &[directory.path()], &source_files)?;

    let total_i64 = connection
        .query_row(&spec.count_query, [], |row| row.get::<_, i64>(0))
        .map_err(|error| format!("DuckDB no pudo contar el resultado: {error}"))?;
    let row_count = usize::try_from(total_i64)
        .map_err(|_| "DuckDB devolvió un conteo de filas inválido.".to_owned())?;
    if spec.offset > row_count {
        return Err("La página solicitada está fuera del resultado filtrado.".to_owned());
    }

    let mut statement = connection
        .prepare(&spec.bounded_query)
        .map_err(|error| format!("DuckDB no pudo preparar la consulta: {error}"))?;
    let mut rows = statement
        .query([])
        .map_err(|error| format!("DuckDB no pudo ejecutar la consulta: {error}"))?;
    let result_statement = rows
        .as_ref()
        .ok_or_else(|| "DuckDB no devolvió metadatos de columnas.".to_owned())?;
    let columns = result_statement
        .column_names()
        .into_iter()
        .enumerate()
        .map(|(index, name)| DatasetColumn {
            name,
            data_type: format!("{:?}", result_statement.column_type(index)),
        })
        .collect::<Vec<_>>();
    let mut result_rows = Vec::with_capacity(spec.limit.min(row_count.saturating_sub(spec.offset)));
    while let Some(row) = rows
        .next()
        .map_err(|error| format!("DuckDB no pudo leer una fila: {error}"))?
    {
        result_rows.push(
            (0..columns.len())
                .map(|index| {
                    row.get_ref(index)
                        .map_err(|error| format!("DuckDB no pudo leer la columna: {error}"))
                        .and_then(value_to_preview)
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
    }

    Ok(DatasetQueryResult {
        engine: "duckdb",
        columns,
        row_count,
        offset: spec.offset,
        rows: result_rows,
        truncated: spec.offset.saturating_add(spec.limit) < row_count,
    })
}

fn duckdb_path_string(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn duckdb_string_list(values: impl IntoIterator<Item = String>) -> String {
    let items = values
        .into_iter()
        .map(|value| format!("'{}'", value.replace('\'', "''")))
        .collect::<Vec<_>>();
    if items.is_empty() {
        "[]::VARCHAR[]".to_owned()
    } else {
        format!("[{}]", items.join(", "))
    }
}

/// Confines a connection that is about to run user-written SQL to the files it
/// was prepared with: no other local file, no network and no extension
/// install or autoload. The configuration is locked so the query cannot undo it.
fn restrict_external_access(
    connection: &Connection,
    directories: &[&Path],
    files: &[&Path],
) -> Result<(), String> {
    let directories = duckdb_string_list(directories.iter().map(|directory| {
        let mut value = duckdb_path_string(directory);
        if !value.ends_with('/') {
            value.push('/');
        }
        value
    }));
    let files = duckdb_string_list(files.iter().map(|file| duckdb_path_string(file)));
    connection
        .execute_batch(&format!(
            "SET autoinstall_known_extensions = false; SET autoload_known_extensions = false; SET allowed_directories = {directories}; SET allowed_paths = {files}; SET enable_external_access = false; SET lock_configuration = true;"
        ))
        .map_err(|error| {
            format!("DuckDB no pudo restringir el acceso externo de la consulta: {error}")
        })
}

fn configure_duckdb_resources(connection: &Connection, directory: &Path) -> Result<(), String> {
    configure_duckdb_resources_with_limit(connection, directory, DUCKDB_MEMORY_LIMIT)
}

fn configure_duckdb_resources_with_limit(
    connection: &Connection,
    directory: &Path,
    memory_limit: &str,
) -> Result<(), String> {
    configure_duckdb_resources_with_limits(
        connection,
        directory,
        memory_limit,
        DUCKDB_MAX_TEMP_DIRECTORY_SIZE,
    )
}

/// REN-14: temporary disk for an operation that rewrites a large file: half
/// of the free space of the drive that holds `directory`, between the usual
/// 8 GiB and 64 GiB. Removing the duplicates of a 5.6 GB CSV needed more than
/// 8 GiB.
fn large_file_temp_directory_limit(directory: &Path) -> String {
    let free_gib = fs4::available_space(directory).unwrap_or(0) / (1 << 30);
    format!("{}GiB", (free_gib / 2).clamp(8, 64))
}

fn configure_duckdb_resources_with_limits(
    connection: &Connection,
    directory: &Path,
    memory_limit: &str,
    temp_directory_limit: &str,
) -> Result<(), String> {
    // Never install or autoload extensions (no network access); the setting
    // belongs to the database, so connections that share it inherit it.
    let spill_directory = directory.join("duckdb-spill");
    fs::create_dir_all(&spill_directory)
        .map_err(|error| format!("No se pudo preparar el derrame temporal de DuckDB: {error}"))?;
    let escaped_spill_directory = spill_directory
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    let query = format!(
        "SET autoinstall_known_extensions = false; SET autoload_known_extensions = false; SET memory_limit = '{memory_limit}'; SET max_temp_directory_size = '{temp_directory_limit}'; SET temp_directory = '{escaped_spill_directory}'; SET preserve_insertion_order = true;"
    );
    connection
        .execute_batch(&query)
        .map_err(|error| format!("DuckDB no pudo configurar sus límites de recursos: {error}"))
}

fn write_frame_snapshot(
    frame: &DataFrame,
    path: &std::path::Path,
    label: &str,
    order_column: Option<&str>,
) -> Result<(), String> {
    let mut file = File::create(path)
        .map_err(|error| format!("No se pudo preparar el archivo {label} para DuckDB: {error}"))?;
    let mut snapshot = if let Some(order_column) = order_column {
        frame
            .with_row_index(order_column.into(), Some(0))
            .map_err(|error| format!("No se pudo preparar el orden del archivo {label}: {error}"))?
    } else {
        frame.clone()
    };
    ParquetWriter::new(&mut file)
        .with_row_group_size(Some(crate::dataset::parquet_row_group_rows(&snapshot)))
        .finish(&mut snapshot)
        .map_err(|error| format!("No se pudo escribir el archivo {label} para DuckDB: {error}"))?;
    file.sync_all()
        .map_err(|error| format!("No se pudo sincronizar el archivo {label} para DuckDB: {error}"))
}

fn register_parquet_view(
    connection: &Connection,
    name: &str,
    path: &std::path::Path,
) -> Result<(), String> {
    let escaped_path = path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    let query = format!("CREATE VIEW {name} AS SELECT * FROM read_parquet('{escaped_path}')");
    connection
        .execute_batch(&query)
        .map_err(|error| format!("DuckDB no pudo registrar la tabla {name}: {error}"))?;
    Ok(())
}

fn register_dataset_view(
    connection: &Connection,
    name: &str,
    source: DatasetSource<'_>,
    frame_path: &Path,
    label: &str,
    order_column: Option<&str>,
) -> Result<(), String> {
    match source {
        DatasetSource::Frame(frame) => {
            write_frame_snapshot(frame, frame_path, label, order_column)?;
            register_parquet_view(connection, name, frame_path)
        }
        DatasetSource::Parquet(path) => register_file_view(
            connection,
            name,
            path,
            DuckDbFileFormat::Parquet,
            order_column,
        ),
        DatasetSource::File { path, format } => {
            register_file_view(connection, name, path, format, order_column)
        }
    }
}

fn register_file_view(
    connection: &Connection,
    name: &str,
    path: &Path,
    format: DuckDbFileFormat,
    order_column: Option<&str>,
) -> Result<(), String> {
    let source = file_scan_expression(path, format)?;
    let query = if let Some(order_column) = order_column {
        format!(
            "CREATE VIEW {name} AS SELECT *, row_number() OVER () - 1 AS {} FROM {source}",
            quote_identifier(order_column),
        )
    } else {
        format!("CREATE VIEW {name} AS SELECT * FROM {source}")
    };
    connection
        .execute_batch(&query)
        .map_err(|error| format!("DuckDB no pudo registrar la tabla {name}: {error}"))?;
    Ok(())
}

fn file_scan_expression(path: &Path, format: DuckDbFileFormat) -> Result<String, String> {
    let escaped_path = path
        .to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "''");
    Ok(match format {
        DuckDbFileFormat::Parquet => format!("read_parquet('{escaped_path}')"),
        DuckDbFileFormat::Delimited { delimiter } => {
            let names_option = header_names_option(path, delimiter)?;
            let delimiter = char::from(delimiter);
            let escaped_delimiter = delimiter.to_string().replace('\'', "''");
            format!(
                "read_csv_auto('{escaped_path}', header = true, all_varchar = true, allow_quoted_nulls = false{names_option}, delim = '{escaped_delimiter}')"
            )
        }
        DuckDbFileFormat::DelimitedWithoutHeader {
            delimiter,
            column_count,
        } => {
            let delimiter = char::from(delimiter);
            let escaped_delimiter = delimiter.to_string().replace('\'', "''");
            let names_option = generated_names_option(column_count);
            format!(
                "read_csv_auto('{escaped_path}', header = false, all_varchar = true, allow_quoted_nulls = false{names_option}, delim = '{escaped_delimiter}')"
            )
        }
        DuckDbFileFormat::Json => format!("read_json_auto('{escaped_path}')"),
    })
}

/// `names = [...]` with the header names Columnia shows (an empty header reads
/// as `column_N`, duplicates keep Polars' suffix), so DuckDB queries by name
/// match the loaded dataset instead of DuckDB's own naming of the header row.
fn header_names_option(path: &Path, delimiter: u8) -> Result<String, String> {
    let names = crate::dataset::delimited_header_names(path, delimiter)?
        .iter()
        .map(|name| format!("'{}'", name.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(if names.is_empty() {
        String::new()
    } else {
        format!(", names = [{names}]")
    })
}

fn generated_names_option(column_count: usize) -> String {
    if column_count == 0 {
        return String::new();
    }
    let names = (1..=column_count)
        .map(|index| format!("'column_{index}'"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(", names = [{names}]")
}

fn describe_source_columns(
    connection: &Connection,
    source: &str,
) -> Result<Vec<(String, String)>, String> {
    let mut statement = connection
        .prepare(&format!("DESCRIBE SELECT * FROM {source}"))
        .map_err(|error| format!("DuckDB no pudo inspeccionar la fuente exportable: {error}"))?;
    let columns = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|error| format!("DuckDB no pudo inspeccionar las columnas exportables: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("DuckDB no pudo leer las columnas exportables: {error}"))?;
    if columns.is_empty() {
        return Err("La fuente no contiene columnas exportables.".to_owned());
    }
    Ok(columns)
}

/// `decimal_comma`: for Excel in Spanish, which reads «4.25» as text or a date.
fn csv_export_projection(
    connection: &Connection,
    source: &str,
    decimal_comma: bool,
) -> Result<String, String> {
    let columns = describe_source_columns(connection, source)?;

    Ok(columns
        .into_iter()
        .map(|(name, data_type)| {
            let identifier = quote_identifier(&name);
            // Headers get the same protection as values (SEG-01).
            let header = quote_identifier(&crate::dataset::neutralize_spreadsheet_formula(&name));
            let data_type = data_type.to_ascii_uppercase();
            let decimal = ["DOUBLE", "FLOAT", "DECIMAL"]
                .iter()
                .any(|kind| data_type.starts_with(kind) && !data_type.ends_with(']'));
            if decimal_comma && decimal {
                format!("replace(CAST({identifier} AS VARCHAR), '.', ',') AS {header}")
            } else if data_type.starts_with("VARCHAR") {
                // Same rule as csv_formula_safety::is_signed_number (FUN-07).
                format!(
                    "CASE WHEN left({identifier}, 1) IN ('=', '+', '-', '@', chr(9), chr(10), chr(13)) AND NOT regexp_full_match({identifier}, '{}') THEN chr(39) || {identifier} ELSE {identifier} END AS {header}",
                    crate::dataset::SAFE_SIGNED_TEXT_PATTERN
                )
            } else {
                format!("{identifier} AS {header}")
            }
        })
        .collect::<Vec<_>>()
        .join(", "))
}

fn is_sql_text_projection(data_type: &str) -> bool {
    let data_type = data_type.to_ascii_uppercase();
    data_type.starts_with("DATE")
        || data_type.starts_with("TIME")
        || data_type.starts_with("TIMESTAMP")
        || data_type.contains("STRUCT")
        || data_type.contains("LIST")
        || data_type.contains("MAP")
        || data_type.contains("UNION")
        || data_type.starts_with("ENUM")
        || data_type.contains("[]")
}

/// First lines of every SQL script export, in both export paths (DAT-11).
pub(crate) const SQL_SCRIPT_HEADER: &str = "-- Exportado por Columnia como script SQL portable.\n\
-- ATENCIÓN: borra y vuelve a crear la tabla \"dataset\" si ya existe en la base donde se ejecute.\n\
-- Los textos solo duplican la comilla simple: en MySQL, ejecútalo con NO_BACKSLASH_ESCAPES.";

/// SQL type for a DuckDB column. Exact numbers keep their exactness:
/// DECIMAL(p,s) stays NUMERIC(p,s) and integers wider than BIGINT become
/// NUMERIC, so no value is rounded or overflows (DAT-11).
fn duckdb_sql_type(data_type: &str) -> String {
    let data_type = data_type.trim().to_ascii_uppercase();
    let sql_type = if data_type.starts_with("BOOL") {
        "BOOLEAN"
    } else if data_type.starts_with("INTERVAL") {
        "TEXT"
    } else if data_type.starts_with("DECIMAL") || data_type.starts_with("NUMERIC") {
        return data_type
            .split_once('(')
            .map(|(_, precision)| format!("NUMERIC({precision}"))
            .unwrap_or_else(|| "NUMERIC(18,3)".to_owned());
    } else if matches!(data_type.as_str(), "UBIGINT") {
        "NUMERIC(20,0)"
    } else if matches!(data_type.as_str(), "HUGEINT" | "UHUGEINT") {
        "NUMERIC(38,0)"
    } else if matches!(
        data_type.as_str(),
        "TINYINT" | "SMALLINT" | "INTEGER" | "BIGINT" | "UTINYINT" | "USMALLINT" | "UINTEGER"
    ) {
        "BIGINT"
    } else if data_type.contains("FLOAT") || data_type.contains("DOUBLE") || data_type == "REAL" {
        "DOUBLE"
    } else if data_type.starts_with("DATE") {
        "DATE"
    } else if data_type.starts_with("TIMESTAMP") {
        "TIMESTAMP"
    } else if data_type.starts_with("TIME") {
        "TIME"
    } else {
        "TEXT"
    };
    sql_type.to_owned()
}

fn duckdb_sql_string_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn duckdb_sql_value(value: ValueRef<'_>) -> Result<String, String> {
    match value {
        ValueRef::Null => Ok("NULL".to_owned()),
        ValueRef::Boolean(value) => Ok(if value { "TRUE" } else { "FALSE" }.to_owned()),
        ValueRef::TinyInt(value) => Ok(value.to_string()),
        ValueRef::SmallInt(value) => Ok(value.to_string()),
        ValueRef::Int(value) => Ok(value.to_string()),
        ValueRef::BigInt(value) => Ok(value.to_string()),
        ValueRef::HugeInt(value) => Ok(value.to_string()),
        ValueRef::UTinyInt(value) => Ok(value.to_string()),
        ValueRef::USmallInt(value) => Ok(value.to_string()),
        ValueRef::UInt(value) => Ok(value.to_string()),
        ValueRef::UBigInt(value) => Ok(value.to_string()),
        ValueRef::UHugeInt(value) => Ok(value.to_string()),
        ValueRef::Float(value) if value.is_finite() => Ok(value.to_string()),
        ValueRef::Double(value) if value.is_finite() => Ok(value.to_string()),
        ValueRef::Decimal(value) => Ok(value.to_string()),
        ValueRef::Text(value) => Ok(duckdb_sql_string_literal(&String::from_utf8_lossy(value))),
        ValueRef::Blob(value) | ValueRef::Geometry(value) => {
            let mut hex = String::with_capacity(value.len().saturating_mul(2));
            for byte in value {
                hex.push_str(&format!("{byte:02x}"));
            }
            Ok(format!("X'{hex}'"))
        }
        ValueRef::Float(_) | ValueRef::Double(_) => {
            Err("SQL no puede representar valores numéricos no finitos.".to_owned())
        }
        ValueRef::Date32(value) => Ok(duckdb_sql_string_literal(&format_date(value))),
        ValueRef::Time64(unit, value) => {
            Ok(duckdb_sql_string_literal(&format_time_of_day(unit, value)))
        }
        ValueRef::Timestamp(unit, value) => {
            Ok(duckdb_sql_string_literal(&format_timestamp(unit, value)))
        }
        ValueRef::Interval {
            months,
            days,
            nanos,
        } => Ok(duckdb_sql_string_literal(&format!(
            "{months} months {days} days {nanos} nanos"
        ))),
        ValueRef::Enum(..)
        | ValueRef::List(..)
        | ValueRef::Struct(..)
        | ValueRef::Array(..)
        | ValueRef::Map(..)
        | ValueRef::Union(..) => {
            Err("La exportación SQL no admite columnas anidadas en la fuente.".to_owned())
        }
        _ => Err("La exportación SQL encontró un tipo no compatible.".to_owned()),
    }
}

fn json_projection(
    connection: &Connection,
    source: &str,
    columns: &[String],
) -> Result<String, String> {
    if columns.is_empty() {
        return Err("El JSON no contiene columnas utilizables.".to_owned());
    }
    let mut statement = connection
        .prepare(&format!("DESCRIBE SELECT * FROM {source}"))
        .map_err(|error| format!("DuckDB no pudo inspeccionar el JSON: {error}"))?;
    let mut rows = statement
        .query([])
        .map_err(|error| format!("DuckDB no pudo inspeccionar el JSON: {error}"))?;
    let mut nested_columns = HashSet::new();
    while let Some(row) = rows
        .next()
        .map_err(|error| format!("DuckDB no pudo inspeccionar el JSON: {error}"))?
    {
        let name = row
            .get::<_, String>(0)
            .map_err(|error| format!("DuckDB no pudo inspeccionar el JSON: {error}"))?;
        let data_type = row
            .get::<_, String>(1)
            .map_err(|error| format!("DuckDB no pudo inspeccionar el JSON: {error}"))?;
        if data_type.contains("STRUCT")
            || data_type.contains("LIST")
            || data_type.contains("MAP")
            || data_type.contains("UNION")
            || data_type.contains("[]")
        {
            nested_columns.insert(name);
        }
    }
    Ok(columns
        .iter()
        .map(|column| {
            let identifier = quote_identifier(column);
            if nested_columns.contains(column) {
                format!("CAST(to_json({identifier}) AS VARCHAR) AS {identifier}")
            } else {
                identifier
            }
        })
        .collect::<Vec<_>>()
        .join(", "))
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn value_to_preview(value: ValueRef<'_>) -> Result<Option<String>, String> {
    let preview = match value {
        ValueRef::Null => return Ok(None),
        ValueRef::Boolean(value) => value.to_string(),
        ValueRef::TinyInt(value) => value.to_string(),
        ValueRef::SmallInt(value) => value.to_string(),
        ValueRef::Int(value) => value.to_string(),
        ValueRef::BigInt(value) => value.to_string(),
        ValueRef::HugeInt(value) => value.to_string(),
        ValueRef::UHugeInt(value) => value.to_string(),
        ValueRef::UTinyInt(value) => value.to_string(),
        ValueRef::USmallInt(value) => value.to_string(),
        ValueRef::UInt(value) => value.to_string(),
        ValueRef::UBigInt(value) => value.to_string(),
        ValueRef::Float(value) => value.to_string(),
        ValueRef::Double(value) => value.to_string(),
        ValueRef::Decimal(value) => value.to_string(),
        ValueRef::Timestamp(unit, value) => format_timestamp(unit, value),
        ValueRef::Text(value) => String::from_utf8_lossy(value).into_owned(),
        ValueRef::Blob(value) | ValueRef::Geometry(value) => format_blob(value),
        ValueRef::Date32(value) => format_date(value),
        ValueRef::Time64(unit, value) => format_time_of_day(unit, value),
        ValueRef::Interval {
            months,
            days,
            nanos,
        } => {
            format!("{months} months {days} days {nanos} nanos")
        }
        // FUN-65: nested JSON objects and arrays reach the table as JSON
        // text, the same cell the export writes with `to_json`.
        ValueRef::Enum(..)
        | ValueRef::List(..)
        | ValueRef::Struct(..)
        | ValueRef::Array(..)
        | ValueRef::Map(..)
        | ValueRef::Union(..) => match nested_value_to_json(value.to_owned()) {
            serde_json::Value::Null => return Ok(None),
            serde_json::Value::String(text) => text,
            json => json.to_string(),
        },
        _ => return Err("DuckDB devolvió un tipo no compatible con la vista tabular.".to_owned()),
    };
    Ok(Some(preview))
}

fn nested_value_to_json(value: Value) -> serde_json::Value {
    use serde_json::Value as Json;
    let number = |text: String| {
        text.parse::<serde_json::Number>()
            .map(Json::Number)
            .unwrap_or(Json::String(text))
    };
    match value {
        Value::Null => Json::Null,
        Value::Boolean(value) => Json::Bool(value),
        Value::TinyInt(value) => number(value.to_string()),
        Value::SmallInt(value) => number(value.to_string()),
        Value::Int(value) => number(value.to_string()),
        Value::BigInt(value) => number(value.to_string()),
        Value::HugeInt(value) => number(value.to_string()),
        Value::UHugeInt(value) => number(value.to_string()),
        Value::UTinyInt(value) => number(value.to_string()),
        Value::USmallInt(value) => number(value.to_string()),
        Value::UInt(value) => number(value.to_string()),
        Value::UBigInt(value) => number(value.to_string()),
        Value::Float(value) => number(value.to_string()),
        Value::Double(value) => number(value.to_string()),
        Value::Decimal(value) => number(value.to_string()),
        Value::Timestamp(unit, value) => Json::String(format_timestamp(unit, value)),
        Value::Text(value) | Value::Enum(value) => Json::String(value),
        Value::Blob(value) | Value::Geometry(value) => Json::String(format_blob(&value)),
        Value::Date32(value) => Json::String(format_date(value)),
        Value::Time64(unit, value) => Json::String(format_time_of_day(unit, value)),
        Value::Interval {
            months,
            days,
            nanos,
        } => Json::String(format!("{months} months {days} days {nanos} nanos")),
        Value::List(values) | Value::Array(values) => {
            Json::Array(values.into_iter().map(nested_value_to_json).collect())
        }
        Value::Struct(fields) => Json::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), nested_value_to_json(value.clone())))
                .collect(),
        ),
        Value::Map(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| {
                    let key = match nested_value_to_json(key.clone()) {
                        Json::String(text) => text,
                        other => other.to_string(),
                    };
                    (key, nested_value_to_json(value.clone()))
                })
                .collect(),
        ),
        Value::Union(value) => nested_value_to_json(*value),
        other => Json::String(format!("{other:?}")),
    }
}

fn nanoseconds(unit: TimeUnit, value: i64) -> Option<i64> {
    match unit {
        TimeUnit::Second => value.checked_mul(1_000_000_000),
        TimeUnit::Millisecond => value.checked_mul(1_000_000),
        TimeUnit::Microsecond => value.checked_mul(1_000),
        TimeUnit::Nanosecond => Some(value),
    }
}

/// Timestamps as `2010-12-01 08:26:00` (with a fraction only when there is
/// one). Raw counts like `1291191960000ms` reached SQL Server, Excel and the
/// SQL script as text no destination could read as a date (RV18).
fn format_timestamp(unit: TimeUnit, value: i64) -> String {
    nanoseconds(unit, value)
        .map(chrono::DateTime::from_timestamp_nanos)
        .map(|datetime| {
            datetime
                .naive_utc()
                .format("%Y-%m-%d %H:%M:%S%.f")
                .to_string()
        })
        .unwrap_or_else(|| value.to_string())
}

/// Times of day as `08:26:00`.
fn format_time_of_day(unit: TimeUnit, value: i64) -> String {
    nanoseconds(unit, value)
        .and_then(|nanos| {
            let seconds = u32::try_from(nanos.div_euclid(1_000_000_000)).ok()?;
            let fraction = u32::try_from(nanos.rem_euclid(1_000_000_000)).ok()?;
            chrono::NaiveTime::from_num_seconds_from_midnight_opt(seconds, fraction)
        })
        .map(|time| time.format("%H:%M:%S%.f").to_string())
        .unwrap_or_else(|| value.to_string())
}

/// Dates as `2010-12-01` instead of a day count since 1970.
fn format_date(days: i32) -> String {
    chrono::NaiveDate::from_ymd_opt(1970, 1, 1)
        .and_then(|epoch| epoch.checked_add_signed(chrono::TimeDelta::days(i64::from(days))))
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| days.to_string())
}

fn format_blob(value: &[u8]) -> String {
    let mut output = String::with_capacity(value.len().saturating_mul(2) + 2);
    output.push_str("0x");
    for byte in value {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

#[cfg(test)]
mod tests {
    #[test]
    fn temporal_values_are_readable_dates_not_raw_counts() {
        use super::{value_to_preview, TimeUnit, ValueRef};
        let text = |value| value_to_preview(value).unwrap().unwrap();
        assert_eq!(
            text(ValueRef::Timestamp(
                TimeUnit::Millisecond,
                1_291_191_960_000
            )),
            "2010-12-01 08:26:00"
        );
        assert_eq!(
            text(ValueRef::Timestamp(
                TimeUnit::Microsecond,
                1_291_191_960_123_000
            )),
            "2010-12-01 08:26:00.123"
        );
        assert_eq!(text(ValueRef::Date32(14_944)), "2010-12-01");
        assert_eq!(text(ValueRef::Date32(-1)), "1969-12-31");
        assert_eq!(
            text(ValueRef::Time64(TimeUnit::Microsecond, 30_360_000_000)),
            "08:26:00"
        );
    }

    use std::fs;

    use polars::df;

    use super::*;

    fn simple_spec(bounded_query: String) -> DuckDbQuerySpec {
        DuckDbQuerySpec {
            bounded_query,
            count_query: "SELECT COUNT(*) FROM dataset".to_owned(),
            offset: 0,
            limit: 10,
            dataset_view_query: None,
            current_order_column: None,
            compared_order_column: None,
        }
    }

    #[test]
    fn user_queries_only_read_the_prepared_sources() {
        let allowed = tempfile::tempdir().expect("directorio del dataset");
        let parquet_path = allowed.path().join("current.parquet");
        let mut frame = df!["value" => &[1_i64, 2]].expect("frame de prueba");
        ParquetWriter::new(File::create(&parquet_path).expect("parquet de prueba"))
            .finish(&mut frame)
            .expect("escritura parquet");
        // The app passes canonical paths, which carry the \\?\ prefix on Windows.
        let parquet_path = fs::canonicalize(&parquet_path).expect("ruta canónica");
        let outside = tempfile::tempdir().expect("directorio ajeno");
        let outside_csv = outside.path().join("ajeno.csv");
        fs::write(&outside_csv, "value\n99\n").expect("csv ajeno");

        let valid = execute_duckdb_query_from_parquet_sources(
            &parquet_path,
            None,
            &simple_spec("SELECT value FROM dataset ORDER BY value".to_owned()),
            || false,
        )
        .expect("la vista preparada debe seguir siendo legible");
        assert_eq!(valid.row_count, 2);

        let csv_path = allowed.path().join("current.csv");
        fs::write(&csv_path, "value\n1\n2\n3\n").expect("csv de prueba");
        let csv_path = fs::canonicalize(&csv_path).expect("ruta canónica csv");
        let csv_result = execute_duckdb_query_from_file_sources(
            &csv_path,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            None,
            &simple_spec("SELECT value FROM dataset".to_owned()),
            || false,
        )
        .expect("una fuente CSV preparada debe seguir siendo legible");
        assert_eq!(csv_result.row_count, 3);

        let setting = execute_duckdb_query_from_parquet_sources(
            &parquet_path,
            None,
            &simple_spec(
                "SELECT current_setting('enable_external_access')::VARCHAR AS access FROM dataset LIMIT 1"
                    .to_owned(),
            ),
            || false,
        )
        .expect("la configuración debe poder leerse");
        assert_eq!(
            format!("{:?}", setting.rows[0][0]),
            format!("{:?}", Some("false"))
        );

        let outside_query = format!(
            "SELECT * FROM read_csv('{}')",
            outside_csv.to_string_lossy().replace('\\', "/")
        );
        let error = execute_duckdb_query_from_parquet_sources(
            &parquet_path,
            None,
            &simple_spec(outside_query),
            || false,
        )
        .expect_err("un archivo fuera de las rutas preparadas debe rechazarse");
        assert!(error.contains("DuckDB"), "{error}");
    }

    #[test]
    fn executes_a_bounded_query_against_parquet_views() {
        let current = df![
            "city" => &["Santo Domingo", "Santiago", "La Romana"],
            "value" => &[10_i64, 20, 30]
        ]
        .expect("el dataset debe construirse");
        let spec = DuckDbQuerySpec {
            bounded_query: "SELECT city, value FROM dataset LIMIT 1 OFFSET 1".to_owned(),
            count_query: "SELECT COUNT(*) FROM (SELECT city, value FROM dataset) AS count_rows"
                .to_owned(),
            offset: 1,
            limit: 1,
            dataset_view_query: None,
            current_order_column: None,
            compared_order_column: None,
        };

        let result = execute_duckdb_query(&current, None, &spec, || false)
            .expect("DuckDB debe ejecutar la consulta");

        assert_eq!(result.row_count, 3);
        assert_eq!(result.offset, 1);
        assert_eq!(
            result.rows,
            vec![vec![Some("Santiago".to_owned()), Some("20".to_owned())]]
        );
        assert!(result.truncated);
    }

    #[test]
    fn reuses_an_existing_parquet_snapshot_without_writing_a_query_snapshot() {
        let current = df![
            "city" => &["Santo Domingo", "Santiago", "La Romana"],
            "value" => &[10_i64, 20, 30]
        ]
        .expect("el dataset debe construirse");
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("current.parquet");
        write_frame_snapshot(&current, &path, "fixture", None)
            .expect("el snapshot debe escribirse");
        let spec = DuckDbQuerySpec {
            bounded_query:
                "SELECT city, value FROM dataset ORDER BY \"__columnia_order\" LIMIT 1 OFFSET 1"
                    .to_owned(),
            count_query: "SELECT COUNT(*) FROM (SELECT city, value FROM dataset) AS count_rows"
                .to_owned(),
            offset: 1,
            limit: 1,
            dataset_view_query: None,
            current_order_column: Some("__columnia_order".to_owned()),
            compared_order_column: None,
        };

        let result = execute_duckdb_query_from_parquet(&path, None, &spec, || false)
            .expect("DuckDB debe consultar el snapshot existente");

        assert_eq!(result.row_count, 3);
        assert_eq!(
            result.rows,
            vec![vec![Some("Santiago".to_owned()), Some("20".to_owned())]]
        );
        assert!(path.is_file());
    }

    #[test]
    fn queries_a_delimited_source_without_creating_a_snapshot() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("current.csv");
        fs::write(&path, "city,value\nSanto Domingo,10\nSantiago,20\n")
            .expect("se debe escribir el CSV");
        let spec = DuckDbQuerySpec {
            bounded_query:
                "SELECT city, value FROM dataset ORDER BY \"__columnia_order\" LIMIT 1 OFFSET 1"
                    .to_owned(),
            count_query: "SELECT COUNT(*) FROM (SELECT city, value FROM dataset) AS count_rows"
                .to_owned(),
            offset: 1,
            limit: 1,
            dataset_view_query: None,
            current_order_column: Some("__columnia_order".to_owned()),
            compared_order_column: None,
        };

        let result = execute_duckdb_query_from_file(
            &path,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            None,
            &spec,
            || false,
        )
        .expect("DuckDB debe consultar el CSV original");

        assert_eq!(result.row_count, 2);
        assert_eq!(
            result.rows,
            vec![vec![Some("Santiago".to_owned()), Some("20".to_owned())]]
        );
        assert!(path.is_file());
        assert!(!directory.path().join("dataset.parquet").exists());
    }

    #[test]
    fn counts_a_delimited_source_without_creating_a_snapshot() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("current.csv");
        fs::write(&path, "city,value\nSanto Domingo,10\nSantiago,20\n")
            .expect("se debe escribir el CSV");

        let count = count_file_rows(
            &path,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            || false,
        )
        .expect("DuckDB debe contar el CSV original");

        assert_eq!(count, 2);
        assert!(path.is_file());
        assert!(!directory.path().join("dataset.parquet").exists());
    }

    #[test]
    fn counts_distinct_rows_and_columns_in_one_duckdb_pass() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("current.parquet");
        let frame = df![
            "id" => &[Some(1_i64), None, Some(1_i64), Some(2_i64)],
            "label" => &[Some("a"), Some("a"), Some("a"), Some("b")]
        ]
        .expect("el dataset debe construirse");
        write_frame_snapshot(&frame, &path, "prueba", None)
            .expect("se debe escribir el snapshot de prueba");

        let (distinct_rows, distinct_columns) = count_file_distinct_rows_and_non_null_columns(
            &path,
            DuckDbFileFormat::Parquet,
            &["id".to_owned(), "label".to_owned()],
            || false,
        )
        .expect("DuckDB debe contar filas y columnas distintas");

        assert_eq!(distinct_rows, 3);
        assert_eq!(distinct_columns, vec![2, 2]);
    }

    #[test]
    fn profiles_high_cardinality_columns_with_bounded_memory() {
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let path = directory.path().join("high-cardinality.parquet");
        let connection = Connection::open_in_memory().expect("generador de fixture");
        let projections = (0..12)
            .map(|index| format!("lpad(CAST(i + {index} AS VARCHAR), 16, '0') AS c{index}"))
            .collect::<Vec<_>>()
            .join(", ");
        let destination = path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        connection
            .execute_batch(&format!(
                "COPY (SELECT {projections} FROM range(2000000) t(i)) TO '{destination}' (FORMAT PARQUET)"
            ))
            .expect("fixture sintética de dos millones de filas");
        drop(connection);
        let columns = (0..12).map(|index| format!("c{index}")).collect::<Vec<_>>();
        let result = count_file_distinct_rows_and_non_null_columns(
            &path,
            DuckDbFileFormat::Parquet,
            &columns,
            || false,
        )
        .expect("el perfil debe completar los conteos exactos dentro de 512 MB");
        assert_eq!(result, (2_000_000, vec![2_000_000; 12]));
    }

    #[test]
    fn sequential_distinct_counts_preserve_nulls_duplicates_and_quoted_names() {
        let connection = Connection::open_in_memory().expect("conexión de prueba");
        connection
            .execute_batch(
                "CREATE TABLE dataset (\"odd\"\"column\" BIGINT, label VARCHAR);
             INSERT INTO dataset VALUES (1, 'a'), (1, 'a'), (NULL, 'a'),
             (2, 'b'), (2, NULL), (NULL, NULL), (NULL, NULL);",
            )
            .expect("tabla con nulos y duplicados");
        let columns = vec!["odd\"column".to_owned(), "label".to_owned()];
        let cancelled = AtomicBool::new(false);
        assert_eq!(
            count_distinct_sequentially(&connection, &columns, true, &cancelled, None).unwrap(),
            (5, vec![2, 2]),
        );
        // The text "null" is a value, not a missing one, in rows and columns.
        connection
            .execute_batch("INSERT INTO dataset VALUES (3, 'null'), (3, NULL), (3, 'null');")
            .unwrap();
        assert_eq!(
            count_distinct_sequentially(&connection, &columns, true, &cancelled, None).unwrap(),
            (7, vec![3, 3]),
        );
        connection.execute_batch("DELETE FROM dataset").unwrap();
        assert_eq!(
            count_distinct_sequentially(&connection, &columns, true, &cancelled, None).unwrap(),
            (0, vec![0, 0]),
        );
        cancelled.store(true, Ordering::Release);
        assert_eq!(
            count_distinct_sequentially(&connection, &columns, true, &cancelled, None).unwrap_err(),
            OPERATION_CANCELLED_MESSAGE,
        );
    }

    #[test]
    fn count_cancels_before_opening_the_source() {
        let missing_path = std::path::Path::new("missing-source.csv");

        let error = count_file_rows(
            missing_path,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            || true,
        )
        .expect_err("el conteo debe respetar la cancelación inicial");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    }

    #[test]
    fn queries_a_json_source_without_creating_a_snapshot() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("current.json");
        fs::write(
            &path,
            r#"[{"city":"Santo Domingo","value":10},{"city":"Santiago","value":20}]"#,
        )
        .expect("se debe escribir el JSON");
        let spec = DuckDbQuerySpec {
            bounded_query:
                "SELECT city, value FROM dataset ORDER BY \"__columnia_order\" LIMIT 1 OFFSET 1"
                    .to_owned(),
            count_query: "SELECT COUNT(*) FROM (SELECT city, value FROM dataset) AS count_rows"
                .to_owned(),
            offset: 1,
            limit: 1,
            dataset_view_query: None,
            current_order_column: Some("__columnia_order".to_owned()),
            compared_order_column: None,
        };

        let result =
            execute_duckdb_query_from_file(&path, DuckDbFileFormat::Json, None, &spec, || false)
                .expect("DuckDB debe consultar el JSON original");

        assert_eq!(result.row_count, 2);
        assert_eq!(
            result.rows,
            vec![vec![Some("Santiago".to_owned()), Some("20".to_owned())]]
        );
        assert!(path.is_file());
        assert!(!directory.path().join("dataset.parquet").exists());
    }

    #[test]
    fn queries_nested_json_values_as_json_text_cells() {
        // FUN-65: objects and arrays used to fail the whole query.
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let path = directory.path().join("nested.json");
        fs::write(
            &path,
            r#"[{"id":1,"cliente":{"nombre":"Ana","tags":["vip","norte"]},"items":[1,2]},{"id":2,"cliente":null,"items":[]}]"#,
        )
        .expect("se debe escribir el JSON");
        let spec = DuckDbQuerySpec {
            bounded_query: "SELECT id, cliente, items FROM dataset ORDER BY id".to_owned(),
            count_query: "SELECT COUNT(*) FROM dataset".to_owned(),
            offset: 0,
            limit: 10,
            dataset_view_query: None,
            current_order_column: None,
            compared_order_column: None,
        };

        let result =
            execute_duckdb_query_from_file(&path, DuckDbFileFormat::Json, None, &spec, || false)
                .expect("DuckDB debe devolver las columnas anidadas como texto");

        assert_eq!(
            result.rows,
            vec![
                vec![
                    Some("1".to_owned()),
                    Some(r#"{"nombre":"Ana","tags":["vip","norte"]}"#.to_owned()),
                    Some("[1,2]".to_owned()),
                ],
                vec![Some("2".to_owned()), None, Some("[]".to_owned())],
            ]
        );
    }

    #[test]
    fn exports_a_delimited_source_to_csv_without_creating_a_snapshot() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("current.tsv");
        let destination = directory.path().join("exported.csv");
        fs::write(&source, "city\tvalue\nSanto Domingo\t10\n=1+1\t-20\n")
            .expect("se debe escribir la fuente delimitada");

        export_file_to_csv_with_cancel(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b'\t' },
            &destination,
            || false,
        )
        .expect("DuckDB debe exportar la fuente delimitada a CSV");

        let lines = fs::read_to_string(&destination)
            .expect("la salida CSV debe poder leerse")
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            vec![
                "city,value".to_owned(),
                "Santo Domingo,10".to_owned(),
                "'=1+1,-20".to_owned()
            ]
        );
        assert!(source.is_file());
        assert!(destination.is_file());
        assert!(!directory.path().join("dataset.parquet").exists());
    }

    #[test]
    fn csv_export_keeps_signed_numbers_in_text_columns() {
        // RV18 / FUN-04 on the DuckDB path: after Preparar the source is a
        // text snapshot, and every negative quantity gained an apostrophe.
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("current.tsv");
        let destination = directory.path().join("exported.csv");
        fs::write(&source, "note\n-1\n-2+3\nabc\n+3\n-1.5e3\n--1\n")
            .expect("se debe escribir la fuente delimitada");

        export_file_to_csv_with_cancel(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b'\t' },
            &destination,
            || false,
        )
        .expect("DuckDB debe exportar la fuente delimitada a CSV");

        let lines = fs::read_to_string(&destination)
            .expect("la salida CSV debe poder leerse")
            .lines()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            vec!["note", "-1", "'-2+3", "abc", "+3", "-1.5e3", "'--1"]
        );
    }

    #[test]
    fn csv_export_honors_initial_cancellation() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("current.csv");
        let destination = directory.path().join("exported.csv");
        fs::write(&source, "city,value\nSanto Domingo,10\n")
            .expect("se debe escribir la fuente CSV");

        let error = export_file_to_csv_with_cancel(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            &destination,
            || true,
        )
        .expect_err("una exportación cancelada no debe iniciar DuckDB");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
        assert!(!destination.exists());
    }

    /// DAT-11: exact numbers stay exact in the SQL script and the script
    /// warns that it replaces the `dataset` table.
    #[test]
    fn sql_script_keeps_decimals_and_wide_integers_exact() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("exactos.parquet");
        let destination = directory.path().join("exactos.sql");
        let escaped = source.to_string_lossy().replace('\\', "/");
        Connection::open_in_memory()
            .expect("DuckDB en memoria")
            .execute_batch(&format!(
                "COPY (SELECT 1234.5678::DECIMAL(18,4) AS importe, 18446744073709551615::UBIGINT AS grande, \
                 INTERVAL 1 DAY AS lapso) \
                 TO '{escaped}' (FORMAT PARQUET)"
            ))
            .expect("se debe escribir el Parquet de prueba");

        export_file_to_sql_with_cancel(&source, DuckDbFileFormat::Parquet, &destination, || false)
            .expect("DuckDB debe exportar el Parquet a SQL");

        let script = fs::read_to_string(&destination).expect("la salida SQL debe poder leerse");
        assert!(
            script.contains("ATENCIÓN: borra y vuelve a crear la tabla"),
            "{script}"
        );
        assert!(script.contains("\"importe\" NUMERIC(18,4)"), "{script}");
        assert!(script.contains("\"grande\" NUMERIC(20,0)"), "{script}");
        assert!(script.contains("\"lapso\" TEXT"), "{script}");
        assert!(script.contains("1234.5678"), "{script}");
        assert!(script.contains("18446744073709551615"), "{script}");
    }

    #[test]
    fn exports_a_delimited_source_to_sql_without_creating_a_snapshot() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("current.csv");
        let destination = directory.path().join("exported.sql");
        fs::write(&source, "name,amount\nO'Brien,10\n=1+1,-20\n")
            .expect("se debe escribir la fuente delimitada");

        export_file_to_sql_with_cancel(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            &destination,
            || false,
        )
        .expect("DuckDB debe exportar la fuente delimitada a SQL");

        let script = fs::read_to_string(&destination).expect("la salida SQL debe poder leerse");
        assert!(script.contains("CREATE TABLE \"dataset\""));
        assert!(script.contains("\"name\" TEXT"));
        assert!(script.contains("\"amount\" TEXT"));
        assert!(script.contains("'O''Brien'"));
        assert!(script.contains("'=1+1'"));
        assert!(script.contains("'-20'"));
        assert!(script.ends_with("COMMIT;\n"));
        assert!(source.is_file());
        assert!(destination.is_file());
        assert!(!directory.path().join("dataset.parquet").exists());
    }

    fn write_timestamptz_parquet(directory: &Path, value: &str) -> std::path::PathBuf {
        let source = directory.join("tz.parquet");
        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let path = source.to_string_lossy().replace('\\', "/");
        connection
            .execute_batch(&format!(
                "COPY (SELECT TIMESTAMPTZ '{value}' AS t, 1 AS id) TO '{path}' (FORMAT parquet)"
            ))
            .expect("se debe escribir el Parquet con TIMESTAMPTZ");
        source
    }

    #[test]
    fn tsql_script_of_a_timestamptz_parquet_is_utc_without_network() {
        let directory = tempfile::tempdir().expect("directorio temporal");
        let source = write_timestamptz_parquet(directory.path(), "2026-01-02 03:04:05+02");
        let destination = directory.path().join("tz.sql");
        let target = crate::tsql_script::TsqlTarget::resolve(None, "tz").expect("destino");

        export_file_to_tsql_with_cancel(
            &source,
            DuckDbFileFormat::Parquet,
            &destination,
            target,
            || false,
        )
        .expect("el script T-SQL debe generarse sin ICU ni red");

        let script = fs::read_to_string(&destination).expect("script legible");
        assert!(script.contains("N'2026-01-02 01:04:05'"), "{script}");
        let declared = crate::tsql_script::tsql_type_for_duckdb("TIMESTAMP WITH TIME ZONE");
        assert!(script.contains(&format!("[t] {declared}")), "{script}");
    }

    #[test]
    fn joins_two_existing_parquet_snapshots_without_reencoding_them() {
        let current = df![
            "id" => &[1_i64, 2, 3],
            "name" => &["A", "B", "C"]
        ]
        .expect("el dataset activo debe construirse");
        let compared = df![
            "id" => &[2_i64, 3],
            "amount" => &[200_i64, 300]
        ]
        .expect("el dataset comparado debe construirse");
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let current_path = directory.path().join("current.parquet");
        let compared_path = directory.path().join("compared.parquet");
        write_frame_snapshot(&current, &current_path, "activo", None)
            .expect("el snapshot activo debe escribirse");
        write_frame_snapshot(&compared, &compared_path, "comparado", None)
            .expect("el snapshot comparado debe escribirse");
        let spec = DuckDbQuerySpec {
            bounded_query: "SELECT id, name, amount FROM joined ORDER BY \"__columnia_order\" LIMIT 10"
                .to_owned(),
            count_query: "SELECT COUNT(*) FROM joined".to_owned(),
            offset: 0,
            limit: 10,
            dataset_view_query: Some(
                "CREATE VIEW joined AS SELECT current.id, current.name, compared.amount, current.\"__columnia_order\" FROM __columnia_current AS current INNER JOIN __columnia_compared AS compared ON current.id = compared.id"
                    .to_owned(),
            ),
            current_order_column: Some("__columnia_order".to_owned()),
            compared_order_column: None,
        };

        let result = execute_duckdb_query_from_parquet_sources(
            &current_path,
            Some(&compared_path),
            &spec,
            || false,
        )
        .expect("DuckDB debe unir los snapshots existentes");

        assert_eq!(result.row_count, 2);
        assert_eq!(
            result.rows,
            vec![
                vec![
                    Some("2".to_owned()),
                    Some("B".to_owned()),
                    Some("200".to_owned())
                ],
                vec![
                    Some("3".to_owned()),
                    Some("C".to_owned()),
                    Some("300".to_owned())
                ]
            ]
        );
        assert!(current_path.is_file());
        assert!(compared_path.is_file());
    }

    fn extension_autoload_settings(connection: &Connection) -> (String, String) {
        let read = |name: &str| -> String {
            connection
                .query_row(&format!("SELECT current_setting('{name}')"), [], |row| {
                    row.get::<_, bool>(0).map(|value| value.to_string())
                })
                .expect("se debe consultar el ajuste")
        };
        (
            read("autoinstall_known_extensions"),
            read("autoload_known_extensions"),
        )
    }

    #[test]
    fn resource_configuration_disables_extension_install_and_autoload() {
        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let directory = tempfile::tempdir().expect("directorio temporal");
        configure_duckdb_resources(&connection, directory.path()).expect("configuración");
        assert_eq!(
            extension_autoload_settings(&connection),
            ("false".to_owned(), "false".to_owned())
        );
    }

    #[test]
    fn shared_native_database_connections_inherit_extension_settings() {
        let native = NativeDuckDb::open().expect("DuckDB nativo debe iniciar");
        let directory = tempfile::tempdir().expect("directorio temporal");
        {
            // SAFETY: `native` outlives this connection, which does not close it.
            let connection = unsafe { Connection::open_from_raw(native.database) }
                .expect("conexión sobre la base nativa");
            configure_duckdb_resources(&connection, directory.path()).expect("configuración");
        }
        // SAFETY: as above.
        let other = unsafe { Connection::open_from_raw(native.database) }
            .expect("segunda conexión sobre la base nativa");
        assert_eq!(
            extension_autoload_settings(&other),
            ("false".to_owned(), "false".to_owned())
        );
    }

    #[test]
    fn tsql_export_moves_timestamptz_to_utc_without_extensions() {
        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let directory = tempfile::tempdir().expect("directorio temporal");
        configure_duckdb_resources(&connection, directory.path()).expect("configuración");
        let projection = tsql_text_projection("t", "TIMESTAMP WITH TIME ZONE");
        let values: Vec<Option<String>> = connection
            .prepare(&format!(
                "SELECT {projection} FROM (VALUES (TIMESTAMPTZ '2026-01-02 03:04:05+02'), (TIMESTAMPTZ '2026-01-02 03:04:05.123456+00'), (NULL::TIMESTAMPTZ), (TIMESTAMPTZ 'infinity'), (TIMESTAMPTZ '-infinity')) v(t)"
            ))
            .expect("la proyección debe funcionar sin ICU ni red")
            .query_map([], |row| row.get::<_, Option<String>>(0))
            .expect("consulta")
            .collect::<Result<_, _>>()
            .expect("filas");
        assert_eq!(
            values,
            vec![
                Some("2026-01-02 01:04:05".to_owned()),
                Some("2026-01-02 03:04:05.123456".to_owned()),
                None,
                Some("infinity".to_owned()),
                Some("-infinity".to_owned())
            ]
        );
    }

    /// AUD-030: the real DuckDB error under a tiny memory limit is recognised,
    /// so a change in DuckDB's wording fails here and not in the fallbacks.
    #[test]
    fn recognises_the_real_duckdb_out_of_memory_error() {
        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        connection
            .execute_batch("SET memory_limit='1MB'; SET temp_directory=''; SET threads=1;")
            .expect("el límite debe aceptarse");
        let error = connection
            .query_row(
                "SELECT COUNT(DISTINCT lpad(i::VARCHAR, 200, 'x')) FROM range(2000000) AS r(i)",
                [],
                |row| row.get::<_, i64>(0),
            )
            .expect_err("con 1 MB la agregación debe quedarse sin memoria");
        assert!(
            is_duckdb_out_of_memory(&error.to_string()),
            "texto de DuckDB no reconocido: {error}"
        );
        assert!(!is_duckdb_out_of_memory(
            "IO Error: no space left on device"
        ));
        assert!(!is_duckdb_out_of_memory("Parser Error: syntax error"));
    }

    #[test]
    fn configures_bounded_memory_and_a_private_spill_directory() {
        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");

        configure_duckdb_resources(&connection, directory.path())
            .expect("DuckDB debe aceptar sus límites de recursos");

        let memory_limit: String = connection
            .query_row("SELECT current_setting('memory_limit')", [], |row| {
                row.get(0)
            })
            .expect("se debe consultar el límite de memoria");
        let temp_directory: String = connection
            .query_row("SELECT current_setting('temp_directory')", [], |row| {
                row.get(0)
            })
            .expect("se debe consultar el directorio de derrame");
        let max_temp_directory_size: String = connection
            .query_row(
                "SELECT current_setting('max_temp_directory_size')",
                [],
                |row| row.get(0),
            )
            .expect("se debe consultar el límite de disco temporal");

        assert!(
            memory_limit.contains("512") || memory_limit.contains("488"),
            "límite de memoria inesperado: {memory_limit}"
        );
        assert!(temp_directory.contains("duckdb-spill"));
        assert!(
            max_temp_directory_size.to_ascii_lowercase().contains("gib"),
            "límite de disco temporal inesperado: {max_temp_directory_size}"
        );
    }

    #[test]
    fn materializes_a_delimited_source_with_the_same_resource_boundary() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("source.csv");
        let destination = directory.path().join("snapshot.parquet");
        fs::write(&source, "city,value\nSanto Domingo,10\nSantiago,20\n")
            .expect("se debe escribir la fuente delimitada");

        materialize_file_to_parquet(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            &destination,
            None,
        )
        .expect("DuckDB debe crear el snapshot delimitado");

        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let escaped_path = destination
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "''");
        let row_count: i64 = connection
            .query_row(
                &format!("SELECT COUNT(*) FROM read_parquet('{escaped_path}')"),
                [],
                |row| row.get(0),
            )
            .expect("el snapshot debe poder leerse");

        assert_eq!(row_count, 2);
        assert!(destination.is_file());
    }

    #[test]
    fn a_copy_with_progress_writes_the_same_snapshot_and_reports_fractions() {
        // REN-01: the native connection copies like the `duckdb` crate one
        // and only reports fractions between 0 and 1.
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("source.csv");
        let mut contents = String::from("city,value\n");
        for row in 0..200_000 {
            contents.push_str(&format!("Ciudad {},{row}\n", row % 97));
        }
        fs::write(&source, contents).expect("se debe escribir la fuente delimitada");
        let expected = directory.path().join("expected.parquet");
        let actual = directory.path().join("actual.parquet");
        let format = DuckDbFileFormat::Delimited { delimiter: b',' };
        materialize_file_to_parquet(&source, format, &expected, None).expect("copia de referencia");
        let mut fractions = Vec::new();
        materialize_file_to_parquet_with_progress(
            &source,
            format,
            &actual,
            &|| false,
            |fraction| fractions.push(fraction),
        )
        .expect("copia con progreso");

        let connection = Connection::open_in_memory().expect("DuckDB debe iniciar");
        let escape = |path: &Path| path.to_string_lossy().replace('\\', "/");
        let differences: i64 = connection
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM (SELECT * FROM read_parquet('{}') EXCEPT ALL SELECT * FROM read_parquet('{}'))",
                    escape(&expected),
                    escape(&actual)
                ),
                [],
                |row| row.get(0),
            )
            .expect("los snapshots deben poder compararse");
        let rows: i64 = connection
            .query_row(
                &format!("SELECT COUNT(*) FROM read_parquet('{}')", escape(&actual)),
                [],
                |row| row.get(0),
            )
            .expect("el snapshot debe poder leerse");
        assert_eq!((differences, rows), (0, 200_000));
        assert!(fractions
            .iter()
            .all(|fraction| (0.0..=1.0).contains(fraction)));
    }

    #[test]
    fn a_native_distinct_count_matches_the_crate_count() {
        // REN-01: the count with progress gives the same numbers, nulls
        // left out, as the one without it.
        let directory = tempfile::tempdir().expect("directorio temporal");
        let path = directory.path().join("datos.parquet");
        let connection = Connection::open_in_memory().expect("DuckDB");
        connection
            .execute_batch(&format!(
                "COPY (SELECT i % 7 AS grupo, CASE WHEN i % 5 = 0 THEN NULL ELSE 'v' || (i % 11) END AS texto FROM range(5000) t(i)) TO '{}' (FORMAT PARQUET)",
                path.to_string_lossy().replace('\\', "/")
            ))
            .expect("Parquet");
        let columns = ["grupo".to_owned(), "texto".to_owned()];
        let (_progress, worker) =
            spawn_parquet_distinct_count(&path, &columns).expect("conteo nativo");
        let native = worker.join().expect("hilo").expect("conteo");
        let expected =
            count_file_distinct_non_null(&path, DuckDbFileFormat::Parquet, &columns, || false)
                .expect("conteo de referencia");
        assert_eq!(native, expected);
        assert_eq!(native, vec![7, 11]);
    }

    #[test]
    fn a_working_copy_is_written_in_row_groups_of_65536_rows() {
        // AUD-043: the groups match the profile block (65 536 rows), not
        // DuckDB's default 122 880, so a block never crosses two groups.
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("source.csv");
        let destination = directory.path().join("snapshot.parquet");
        let mut csv = String::from("id,value\n");
        for id in 0..150_000 {
            csv.push_str(&format!("{id},{}\n", id % 97));
        }
        fs::write(&source, csv).expect("fuente");
        materialize_file_to_parquet_with_progress(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            &destination,
            &|| false,
            |_| {},
        )
        .expect("la copia debe crearse");
        let path = destination.to_string_lossy().replace('\\', "/");
        let connection = Connection::open_in_memory().expect("DuckDB");
        let mut statement = connection
            .prepare(&format!(
                "SELECT row_group_num_rows FROM parquet_metadata('{path}') \
                 WHERE path_in_schema = 'id' ORDER BY row_group_id"
            ))
            .expect("metadatos");
        let groups: Vec<i64> = statement
            .query_map([], |row| row.get(0))
            .expect("consulta")
            .map(|row| row.expect("fila"))
            .collect();
        assert_eq!(groups, vec![65_536, 65_536, 18_928]);
    }

    #[test]
    fn a_copy_with_progress_cancelled_before_start_writes_nothing() {
        let directory = tempfile::tempdir().expect("se debe crear el directorio temporal");
        let source = directory.path().join("source.csv");
        let destination = directory.path().join("snapshot.parquet");
        fs::write(&source, "city,value\nSantiago,20\n").expect("fuente");
        let error = materialize_file_to_parquet_with_progress(
            &source,
            DuckDbFileFormat::Delimited { delimiter: b',' },
            &destination,
            &|| true,
            |_| {},
        )
        .unwrap_err();
        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
        assert!(!destination.exists());
    }

    #[test]
    fn rejects_a_query_cancelled_before_start() {
        let current = df!["id" => &[1_i64]].expect("el dataset debe construirse");
        let spec = DuckDbQuerySpec {
            bounded_query: "SELECT id FROM dataset LIMIT 1".to_owned(),
            count_query: "SELECT COUNT(*) FROM dataset".to_owned(),
            offset: 0,
            limit: 1,
            dataset_view_query: None,
            current_order_column: None,
            compared_order_column: None,
        };

        let error = execute_duckdb_query(&current, None, &spec, || true)
            .expect_err("una consulta cancelada no debe iniciar DuckDB");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    }

    #[test]
    fn source_backed_copy_cancellation_does_not_publish_output() {
        let directory = tempfile::tempdir().expect("el directorio temporal debe crearse");
        let current_path = directory.path().join("current.csv");
        let compared_path = directory.path().join("compared.csv");
        let destination = directory.path().join("joined.parquet");
        fs::write(&current_path, "id,name\n1,A\n").expect("la fuente actual debe escribirse");
        fs::write(&compared_path, "id,amount\n1,10\n")
            .expect("la fuente comparada debe escribirse");

        let error = materialize_file_sources_query_to_parquet_with_cancel(
            DuckDbFileSourcesQuery {
                current_path: &current_path,
                current_format: DuckDbFileFormat::Delimited { delimiter: b',' },
                compared_path: &compared_path,
                compared_format: DuckDbFileFormat::Delimited { delimiter: b',' },
                dataset_view_query: "CREATE VIEW dataset AS SELECT * FROM __columnia_current",
                query: "SELECT * FROM dataset",
                destination: &destination,
                current_order_column: "__current_order",
                compared_order_column: "__compared_order",
                max_rows: None,
            },
            || true,
        )
        .expect_err("COPY source-backed debe respetar la cancelación inicial");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
        assert!(!destination.exists());
    }

    #[test]
    fn source_backed_validation_interrupts_an_active_duckdb_query() {
        let directory = tempfile::tempdir().expect("el directorio temporal debe crearse");
        let current_path = directory.path().join("current.csv");
        let compared_path = directory.path().join("compared.csv");
        fs::write(&current_path, "id,name\n1,A\n").expect("la fuente actual debe escribirse");
        fs::write(&compared_path, "id,amount\n1,10\n")
            .expect("la fuente comparada debe escribirse");
        let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_signal = std::sync::Arc::clone(&cancelled);
        let cancel_thread = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(40));
            cancel_signal.store(true, std::sync::atomic::Ordering::Release);
        });

        let error = query_file_sources_scalar_with_cancel(
            DuckDbFileSourcesScalarQuery {
                current_path: &current_path,
                current_format: DuckDbFileFormat::Delimited { delimiter: b',' },
                compared_path: &compared_path,
                compared_format: DuckDbFileFormat::Delimited { delimiter: b',' },
                query: "SELECT SUM(sin(i)) FROM range(100000000) AS r(i)",
            },
            move || cancelled.load(std::sync::atomic::Ordering::Acquire),
        )
        .expect_err("la validación DuckDB activa debe poder interrumpirse");
        cancel_thread
            .join()
            .expect("la señal de cancelación debe terminar");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    }

    /// AUD-017: cancelling in the middle of the gap stage's medians interrupts
    /// the running query instead of waiting for it to end. Ignored by default
    /// because writing a Parquet big enough to keep the query busy takes a
    /// while: run it with `--ignored`.
    #[test]
    #[ignore = "genera un Parquet grande; ejecutar con --ignored"]
    fn cancelling_the_lower_medians_returns_control_quickly() {
        const ROWS: u32 = 40_000_000;
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let parquet_path = directory.path().join("medianas.parquet");
        {
            let connection = Connection::open_in_memory().expect("DuckDB de prueba");
            let destination = parquet_path.to_string_lossy().replace('\\', "/");
            connection
                .execute_batch(&format!(
                    "SET preserve_insertion_order = false; \
                     COPY (SELECT CASE WHEN i % 10 = 0 THEN NULL ELSE hash(i) % 1000000007 END AS a, \
                     hash(i * 7) % 1000000007 AS b, \
                     hash(i * 11) % 1000000007 AS c, \
                     CASE WHEN i % 13 = 0 THEN NULL ELSE (hash(i * 13) % 1000000007)::DOUBLE END AS d \
                     FROM range({ROWS}) AS r(i)) TO '{destination}' (FORMAT PARQUET)"
                ))
                .expect("parquet de prueba");
        }
        let requests = ["a", "b", "c", "d"].map(|column| LowerMedianRequest {
            column,
            as_double: column == "d",
            cast: None,
        });

        let started = std::time::Instant::now();
        let finished = parquet_lower_medians(&parquet_path, &requests, || false)
            .expect("las medianas sin cancelar deben calcularse");
        let uncancelled = started.elapsed();
        assert_eq!(finished.len(), requests.len());

        let cancel_at = std::sync::Arc::new(std::sync::Mutex::new(None));
        let cancel_started = std::sync::Arc::clone(&cancel_at);
        let begin = std::time::Instant::now();
        let error = parquet_lower_medians(&parquet_path, &requests, move || {
            let mut moment = cancel_started.lock().expect("reloj de cancelación");
            let first = *moment.get_or_insert_with(std::time::Instant::now);
            first.elapsed() >= std::time::Duration::from_millis(200)
        })
        .expect_err("las medianas deben poder cancelarse");
        let returned = begin.elapsed();
        eprintln!("medianas sin cancelar: {uncancelled:?}; cancelando: {returned:?}");

        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
        assert!(
            uncancelled > std::time::Duration::from_secs(2),
            "el Parquet debe ser lo bastante grande para la prueba ({uncancelled:?})"
        );
        assert!(
            returned < std::time::Duration::from_secs(2),
            "cancelar debe devolver el control en menos de 2 s ({returned:?})"
        );
    }

    /// Writes a Parquet whose distinct count takes a while, for the
    /// cancellation-race tests of AUD-032.
    fn write_distinct_count_race_parquet(path: &Path, rows: u32) {
        let connection = Connection::open_in_memory().expect("DuckDB de prueba");
        let destination = path.to_string_lossy().replace('\\', "/");
        connection
            .execute_batch(&format!(
                "SET preserve_insertion_order = false; \
                 COPY (SELECT hash(i) % 1000000007 AS a, \
                 hash(i * 7) % 1000000007 AS b, \
                 hash(i * 11) % 1000000007 AS c \
                 FROM range({rows}) AS r(i)) TO '{destination}' (FORMAT PARQUET)"
            ))
            .expect("parquet de prueba");
    }

    /// Cancels the distinct count right after spawning it, `runs` times: the
    /// interrupt can land before the statement starts, and DuckDB clears its
    /// mark then. Every run must return quickly, cancelled or with a result.
    fn assert_immediate_cancellations_return(path: &Path, runs: usize) {
        let columns = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let mut slowest = std::time::Duration::ZERO;
        for run in 0..runs {
            let started = std::time::Instant::now();
            let (progress, handle) =
                spawn_parquet_distinct_count(path, &columns).expect("el conteo debe arrancar");
            let outcome = progress
                .interrupt_and_join(handle)
                .expect("el hilo no debe entrar en pánico");
            let elapsed = started.elapsed();
            slowest = slowest.max(elapsed);
            assert!(
                elapsed < std::time::Duration::from_secs(2),
                "la vuelta {run} tardó {elapsed:?}"
            );
            match outcome {
                Ok(counts) => assert_eq!(counts.len(), columns.len()),
                Err(message) => assert_eq!(message, OPERATION_CANCELLED_MESSAGE),
            }
        }
        eprintln!("{runs} cancelaciones inmediatas; la más lenta: {slowest:?}");
    }

    /// AUD-032: short version of the race test, always run.
    #[test]
    fn immediate_cancellation_of_the_distinct_count_returns_in_bounded_time() {
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let parquet_path = directory.path().join("carrera.parquet");
        write_distinct_count_race_parquet(&parquet_path, 3_000_000);
        assert_immediate_cancellations_return(&parquet_path, 10);
    }

    /// AUD-118: a preparation step of the distinct count that fails with the
    /// cancel flag up reports the cancellation, not DuckDB's own error; with
    /// the flag down, the real error stays. Deterministic: the failure comes
    /// from a real DuckDB `SET`, with no timing involved.
    #[test]
    fn a_preparation_failure_after_cancelling_reports_the_cancellation() {
        let native = NativeDuckDb::open().expect("DuckDB nativo");
        let cancelled = AtomicBool::new(false);
        let prepare = |native: &NativeDuckDb, cancelled: &AtomicBool| {
            native
                .execute("SET columnia_no_such_setting = true")
                .map_err(|error| {
                    distinct_count_preparation_error(
                        cancelled,
                        format!("DuckDB no pudo preparar el conteo de valores distintos: {error}"),
                    )
                })
        };
        let error = prepare(&native, &cancelled).expect_err("la opción no existe");
        assert!(
            error.starts_with("DuckDB no pudo preparar el conteo de valores distintos:"),
            "{error}"
        );
        cancelled.store(true, Ordering::Release);
        let error = prepare(&native, &cancelled).expect_err("la opción no existe");
        assert_eq!(error, OPERATION_CANCELLED_MESSAGE);
    }

    /// AUD-032: 100 immediate cancellations in a row on a bigger Parquet.
    /// Ignored by default because of its duration: run it with `--ignored`.
    #[test]
    #[ignore = "100 ejecuciones sobre un Parquet grande; ejecutar con --ignored"]
    fn immediate_cancellation_of_the_distinct_count_100_runs() {
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let parquet_path = directory.path().join("carrera_grande.parquet");
        write_distinct_count_race_parquet(&parquet_path, 20_000_000);
        assert_immediate_cancellations_return(&parquet_path, 100);
    }

    /// AUD-026: cancelling while the distinct count runs its out-of-memory
    /// fallback stops that fallback instead of waiting for it to end.
    #[test]
    fn cancelling_the_distinct_count_reaches_its_out_of_memory_fallback() {
        const ROWS: u32 = 1_000_000;
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let parquet_path = directory.path().join("texto_libre.parquet");
        {
            let connection = Connection::open_in_memory().expect("DuckDB de prueba");
            let destination = parquet_path.to_string_lossy().replace('\\', "/");
            // Free text, distinct in every row: the fallback has to fingerprint
            // a million long values per column, one column after another.
            connection
                .execute_batch(&format!(
                    "SET preserve_insertion_order = false; \
                     COPY (SELECT lpad(i::VARCHAR, 120, 'a') AS a, \
                     lpad((i * 7)::VARCHAR, 120, 'b') AS b, \
                     lpad((i * 11)::VARCHAR, 120, 'c') AS c \
                     FROM range({ROWS}) AS r(i)) TO '{destination}' (FORMAT PARQUET)"
                ))
                .expect("parquet de prueba");
        }
        let columns = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];

        // A memory limit this low makes the first count run out of memory at
        // once, so the count goes on with its fallback.
        let (progress, handle) =
            spawn_parquet_distinct_count_with_limit(&parquet_path, &columns, "16MB")
                .expect("el conteo debe arrancar");
        // The fallback fingerprints a million long values per column, which
        // takes seconds: the cancellation reaches it halfway through.
        std::thread::sleep(std::time::Duration::from_millis(100));
        let cancelled_at = std::time::Instant::now();
        progress.interrupt();
        while !handle.is_finished() && cancelled_at.elapsed() < std::time::Duration::from_secs(10) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let waited = cancelled_at.elapsed();
        assert!(
            handle.is_finished(),
            "el conteo debe terminar poco después de cancelar ({waited:?})"
        );
        assert_eq!(
            handle.join().expect("el hilo no debe entrar en pánico"),
            Err(OPERATION_CANCELLED_MESSAGE.to_owned())
        );
    }

    /// AUD-107: while the out-of-memory fallback runs, the fraction rises as
    /// it finishes columns, and never goes back.
    #[test]
    fn the_distinct_count_fraction_rises_while_its_fallback_finishes_columns() {
        const ROWS: u32 = 1_000_000;
        let directory = tempfile::tempdir().expect("directorio de prueba");
        let parquet_path = directory.path().join("texto_libre.parquet");
        {
            let connection = Connection::open_in_memory().expect("DuckDB de prueba");
            let destination = parquet_path.to_string_lossy().replace('\\', "/");
            connection
                .execute_batch(&format!(
                    "SET preserve_insertion_order = false; \
                     COPY (SELECT lpad(i::VARCHAR, 120, 'a') AS a, \
                     lpad((i * 7)::VARCHAR, 120, 'b') AS b, \
                     lpad((i * 11)::VARCHAR, 120, 'c') AS c \
                     FROM range({ROWS}) AS r(i)) TO '{destination}' (FORMAT PARQUET)"
                ))
                .expect("parquet de prueba");
        }
        let columns = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
        let (progress, handle) =
            spawn_parquet_distinct_count_with_limit(&parquet_path, &columns, "16MB")
                .expect("el conteo debe arrancar");

        // Sample until the thread ends: each column takes far longer than the
        // sampling interval, so every step of the fallback is seen.
        let mut samples = Vec::new();
        while !handle.is_finished() {
            samples.extend(progress.fraction());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        samples.extend(progress.fraction());
        assert_eq!(
            handle.join().expect("el hilo no debe entrar en pánico"),
            Ok(vec![ROWS as usize; 3])
        );

        assert!(
            samples.windows(2).all(|pair| pair[0] <= pair[1]),
            "la fracción no debe retroceder: {samples:?}"
        );
        for step in [1.0 / 3.0, 2.0 / 3.0] {
            assert!(
                samples.iter().any(|sample| (sample - step).abs() < 1e-9),
                "falta el avance {step} del respaldo: {samples:?}"
            );
        }
        assert_eq!(samples.last(), Some(&1.0));
    }
}
