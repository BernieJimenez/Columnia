use super::{
    collect_lazy_frame_streaming_with_cancel, dataset_preview_from_schema_and_page,
    ensure_not_cancelled, fresh_history_entry_id, loaded_dataset_preview, parquet_row_count,
    parquet_row_group_rows, parquet_scan, read_parquet_frame_with_cancel,
    read_parquet_schema_frame, validate_dataset_file, DatasetPreview, DatasetProfile, DatasetState,
    IdxSize, LoadedDataset, PrepareCancellation, HISTORY_DISK_BUDGET_BYTES, HISTORY_MAX_ENTRIES,
    OPERATION_CANCELLED_MESSAGE, PREVIEW_ROW_LIMIT,
};
use crate::crash_report::LockRecovering;
use polars::prelude::{DataFrame, ParquetWriter};
use serde::Serialize;
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex,
    },
};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryResult {
    pub(super) dataset: DatasetPreview,
    pub(super) history: HistoryState,
    pub(super) message: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntryState {
    pub(super) id: Option<String>,
    pub(super) index: usize,
    pub(super) label: String,
    pub(super) is_current: bool,
    /// Rows of this version; absent when it is not known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) row_count: Option<usize>,
}

/// PROD-10: what the last published change did, for one common summary.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    pub(super) nulled_cell_count: usize,
    pub(super) removed_row_count: usize,
    pub(super) reversible: bool,
    #[serde(skip)]
    pub(super) revision: u64,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryState {
    pub(super) can_undo: bool,
    pub(super) can_redo: bool,
    pub(super) current_index: usize,
    pub(super) entry_count: usize,
    pub(super) entries: Vec<HistoryEntryState>,
    pub(super) snapshots_enabled: bool,
    pub(super) degraded_reason: Option<String>,
    pub(super) max_entries: usize,
    pub(super) disk_bytes: u64,
    pub(super) disk_budget_bytes: u64,
    /// PROD-10: only while the frame is the one that change published.
    pub(super) last_change: Option<ChangeSummary>,
    /// Intermediate versions retired by the limits since the original; the
    /// panel numbers changes by their real position. Omitted when 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub(super) retired_count: usize,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}

#[derive(Debug)]
pub(super) struct HistoryEntry {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) path: PathBuf,
    pub(super) bytes: u64,
    /// The profile of this version, in memory only (never saved to disk or
    /// to the project). Undo and redo hand it back instead of profiling the
    /// version again; it goes away with the entry.
    pub(super) profile: Option<DatasetProfile>,
    /// Rows of this version, taken from the frame or the Parquet footer when
    /// it was registered; `None` when unknown.
    pub(super) row_count: Option<usize>,
}

#[derive(Debug)]
pub(super) struct PreparedHistorySnapshot {
    pub(super) temporary: tempfile::NamedTempFile,
    pub(super) bytes: u64,
    pub(super) row_count: Option<usize>,
}

/// Rows of a Parquet file, read from its footer only.
pub(super) fn parquet_footer_row_count(path: &Path) -> Option<usize> {
    use polars::prelude::SerReader;
    let mut reader = polars::prelude::ParquetReader::new(File::open(path).ok()?);
    reader.get_metadata().ok().map(|metadata| metadata.num_rows)
}

#[derive(Debug)]
pub(super) struct HistoryCommitResult {
    pub(super) active_snapshot: Option<(PathBuf, u64)>,
    pub(super) retired_paths: Vec<PathBuf>,
}

/// Folders of the reversible history in the system temp directory start
/// with this, so that a later start can find the ones left behind (DAT-04).
const HISTORY_DIRECTORY_PREFIX: &str = "columnia-history-";
/// AUD-010: the working copy of a profile and the conflict index live in
/// static caches, which a normal exit never drops. Their folders have their
/// own prefix and the same lock, so the next start purges what is left.
pub(super) const PROFILE_DIRECTORY_PREFIX: &str = "columnia-profile-";
pub(super) const CONFLICTS_DIRECTORY_PREFIX: &str = "columnia-conflicts-";
/// AUD-102: the copy of the compared source (and the active one when the
/// comparison reads from disk) lives as long as the comparison is open.
pub(super) const COMPARISON_DIRECTORY_PREFIX: &str = "columnia-comparison-";
/// Every prefix `purge_finished_history_directories` looks after.
const LOCKED_DIRECTORY_PREFIXES: [&str; 4] = [
    HISTORY_DIRECTORY_PREFIX,
    PROFILE_DIRECTORY_PREFIX,
    CONFLICTS_DIRECTORY_PREFIX,
    COMPARISON_DIRECTORY_PREFIX,
];
/// Held open while a session uses its folder; a folder whose lock can be
/// deleted belongs to a session that is over.
const HISTORY_LOCK_FILE: &str = "en-uso.lock";
/// The label of the first version of every loaded dataset.
const ORIGINAL_LABEL: &str = "Dataset original";

/// A new history folder and its open lock (DAT-04).
///
/// QA-39: fields drop in declaration order, so a folder abandoned by an error
/// releases its lock first and is then deleted. As a `(lock, directory)` pair
/// bound to two locals, the folder dropped first while the lock still kept
/// it, and it stayed in %TEMP% with the snapshots already copied into it.
#[derive(Debug)]
pub(super) struct HistoryDirectory {
    pub(super) lock: std::fs::File,
    pub(super) directory: tempfile::TempDir,
}

impl HistoryDirectory {
    pub(super) fn path(&self) -> &std::path::Path {
        self.directory.path()
    }
}

pub(super) fn history_directory() -> Result<HistoryDirectory, String> {
    locked_directory(HISTORY_DIRECTORY_PREFIX)
        .map_err(|error| format!("No se pudo crear el historial temporal: {error}"))
}

/// A new temp folder named with `prefix` and its open lock (DAT-04, AUD-010).
pub(super) fn locked_directory(prefix: &str) -> std::io::Result<HistoryDirectory> {
    let directory = tempfile::Builder::new().prefix(prefix).tempdir()?;
    let lock = open_history_lock(&directory.path().join(HISTORY_LOCK_FILE))?;
    Ok(HistoryDirectory { lock, directory })
}

#[cfg(windows)]
fn open_history_lock(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_SHARE_READ only: while it is open nobody can delete it.
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0x1)
        .open(path)
}

#[cfg(not(windows))]
fn open_history_lock(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

/// Removes the history folders of sessions that are over: closed normally
/// or killed (DAT-04). A folder in use keeps its lock and is skipped. Off
/// Windows, where an open file can be deleted, only folders untouched for a
/// day are removed. Returns how many folders were removed.
pub(crate) fn purge_finished_history_directories() -> usize {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(".tmp") && is_legacy_history_directory(&entry.path()) {
            if std::fs::remove_dir_all(entry.path()).is_ok() {
                removed += 1;
            }
            continue;
        }
        if !LOCKED_DIRECTORY_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            continue;
        }
        let Ok(metadata) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        if !metadata.is_dir() || metadata.file_type().is_symlink() {
            continue;
        }
        let lock = entry.path().join(HISTORY_LOCK_FILE);
        let finished = if cfg!(windows) {
            !lock.exists() || std::fs::remove_file(&lock).is_ok()
        } else {
            metadata
                .modified()
                .ok()
                .and_then(|modified| modified.elapsed().ok())
                .is_some_and(|age| age.as_secs() >= 24 * 60 * 60)
        };
        if finished && std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// A history folder of a version before DAT-04: a plain `.tmp*` folder,
/// untouched for a day, holding only `snapshot-<20 digits>.parquet` files.
fn is_legacy_history_directory(path: &std::path::Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let old = metadata
        .modified()
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_some_and(|age| age.as_secs() >= 24 * 60 * 60);
    if !metadata.is_dir() || metadata.file_type().is_symlink() || !old {
        return false;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return false;
    };
    let mut snapshots = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_snapshot = name
            .strip_prefix("snapshot-")
            .and_then(|rest| rest.strip_suffix(".parquet"))
            .is_some_and(|digits| {
                digits.len() == 20 && digits.bytes().all(|byte| byte.is_ascii_digit())
            });
        if !is_snapshot || !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            return false;
        }
        snapshots += 1;
    }
    snapshots > 0
}

/// What the thread writing an initial snapshot shares with its history.
#[derive(Debug, Default)]
pub(super) struct BaselineSlot {
    cancelled: AtomicBool,
    result: Mutex<Option<Result<PreparedHistorySnapshot, String>>>,
    ready: Condvar,
}

impl BaselineSlot {
    fn publish(&self, result: Result<PreparedHistorySnapshot, String>) {
        *self.result.lock_recovering() = Some(result);
        self.ready.notify_all();
    }

    fn is_ready(&self) -> bool {
        self.result.lock_recovering().is_some()
    }

    /// Blocks until the snapshot is written, has failed or was cancelled.
    pub(super) fn wait(&self) {
        let mut result = self.result.lock_recovering();
        while result.is_none() {
            result = self
                .ready
                .wait(result)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }
}

/// Publishes a failure if the writing thread ends without a result (a panic),
/// so nobody waits for it forever.
struct BaselinePublisher(Arc<BaselineSlot>);

impl Drop for BaselinePublisher {
    fn drop(&mut self) {
        let mut result = self.0.result.lock_recovering();
        if result.is_none() {
            *result = Some(Err(
                "La copia de los datos originales se interrumpió.".to_owned()
            ));
            self.0.ready.notify_all();
        }
    }
}

/// The snapshot of «Dataset original» while another thread writes it, so a
/// load reports the dataset ready without waiting for that copy (2,7 s of
/// zstd for 2 M rows).
///
/// Until it is settled the history has no entry and undo is unavailable;
/// `DatasetState::current` settles it before handing the dataset to anything
/// that reads or changes the history, waiting for the thread if needed. The
/// frame cannot change before that: every change goes through that lock.
/// Dropping it (another dataset loaded, the app closing) cancels the thread
/// and waits for it, so its temporary file is removed before the folder.
#[derive(Debug)]
pub(super) struct PendingBaseline {
    slot: Arc<BaselineSlot>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for PendingBaseline {
    fn drop(&mut self) {
        self.slot.cancelled.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Debug)]
pub(super) struct HistoryManager {
    /// Declared first: it cancels and joins its thread before the folder that
    /// thread writes into is deleted.
    pub(super) pending_baseline: Option<PendingBaseline>,
    /// Dropped before `directory`, so the folder can be deleted (DAT-04).
    pub(super) _lock: std::fs::File,
    pub(super) directory: tempfile::TempDir,
    pub(super) source_snapshot_path: Option<PathBuf>,
    pub(super) entries: Vec<HistoryEntry>,
    pub(super) cursor: usize,
    pub(super) snapshots_enabled: bool,
    pub(super) degraded_reason: Option<String>,
    pub(super) current_label: String,
    pub(super) next_id: u64,
    pub(super) max_entries: usize,
    pub(super) disk_budget_bytes: u64,
    /// Grows with every change of the active frame, also while snapshots are
    /// disabled, so a cache can tell two versions apart (REN-05).
    pub(super) revision: u64,
    /// The label of the active version when it was too large to keep a
    /// snapshot: the earlier versions stay and undo returns to the last one
    /// that was saved (DAT-07).
    pub(super) unsaved_current: Option<String>,
    /// PROD-10: the summary of the last change published through Preparar.
    pub(super) last_change: Option<ChangeSummary>,
    /// Intermediate versions retired by the limits while the original stayed.
    /// Reset when the history is created or rebased onto a new baseline, and
    /// when a change starts again from the original. It is not saved in
    /// projects (their format does not change): a reopened project starts at 0.
    pub(super) retired_count: usize,
}

#[cfg(test)]
thread_local! {
    /// COD-18: history folders this thread created, for tests that must not
    /// see the ones of other tests running in parallel.
    pub(super) static DEFERRED_HISTORIES_CREATED: std::cell::Cell<usize> =
        const { std::cell::Cell::new(0) };
}

/// Writes `frame` as a zstd Parquet snapshot into a temporary file of
/// `directory`, one row group per write so a cancellation is noticed within
/// one group. Each group is a single chunk and its columns are encoded in
/// parallel: as fast as `ParquetWriter::finish` (2,7 s against 6,3 s for the
/// serial writer over 8 Ki-row chunks on a 2 M-row CSV) with the same file.
pub(super) fn write_frame_snapshot<C>(
    directory: &Path,
    frame: &DataFrame,
    mut is_cancelled: C,
) -> Result<PreparedHistorySnapshot, String>
where
    C: FnMut() -> bool,
{
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    let mut temporary = tempfile::NamedTempFile::new_in(directory)
        .map_err(|error| format!("No se pudo preparar la copia del historial: {error}"))?;
    let schema_frame = frame.slice(0, 0);
    let schema = schema_frame.schema();
    let mut writer = ParquetWriter::new(temporary.as_file_mut())
        .set_parallel(true)
        .batched(schema)
        .map_err(|error| format!("No se pudo preparar la copia del historial: {error}"))?;
    let batch_rows = parquet_row_group_rows(frame);
    let mut offset = 0;
    while offset < frame.height() {
        if is_cancelled() {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        let row_count = batch_rows.min(frame.height() - offset);
        let mut batch = frame.slice(offset as i64, row_count);
        // The batched writer needs equal chunk layouts and writes one row
        // group per chunk: a single chunk keeps groups of `batch_rows` rows
        // whatever chunks a streamed load or a mutation left behind.
        batch.rechunk_mut_par();
        writer
            .write_batch(&batch)
            .map_err(|error| format!("No se pudo escribir la copia del historial: {error}"))?;
        offset += row_count;
    }
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    writer
        .finish()
        .map_err(|error| format!("No se pudo cerrar la copia del historial: {error}"))?;
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| format!("No se pudo sincronizar la copia del historial: {error}"))?;
    if is_cancelled() {
        return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
    }
    let bytes = temporary
        .as_file()
        .metadata()
        .map_err(|error| format!("No se pudo verificar la copia del historial: {error}"))?
        .len();
    Ok(PreparedHistorySnapshot {
        temporary,
        bytes,
        row_count: Some(frame.height()),
    })
}

impl HistoryManager {
    /// Corrects the label of the version just published, before anyone reads it.
    pub(super) fn relabel_current(&mut self, label: &str) {
        self.current_label = label.to_owned();
        if self.unsaved_current.is_some() {
            self.unsaved_current = Some(label.to_owned());
        } else if let Some(entry) = self.entries.get_mut(self.cursor) {
            entry.label = label.to_owned();
        }
    }

    pub(super) fn deferred() -> Result<Self, String> {
        #[cfg(test)]
        DEFERRED_HISTORIES_CREATED.with(|count| count.set(count.get() + 1));
        let folder = history_directory()?;
        Ok(Self {
            pending_baseline: None,
            _lock: folder.lock,
            directory: folder.directory,
            source_snapshot_path: None,
            entries: Vec::new(),
            cursor: 0,
            snapshots_enabled: false,
            degraded_reason: Some(
                "Con archivos tan grandes, el historial empieza al aplicar el primer cambio."
                    .to_owned(),
            ),
            current_label: "Dataset original".to_owned(),
            next_id: 0,
            max_entries: HISTORY_MAX_ENTRIES,
            disk_budget_bytes: HISTORY_DISK_BUDGET_BYTES,
            revision: 0,
            unsaved_current: None,
            last_change: None,
            retired_count: 0,
        })
    }

    pub(super) fn new(frame: &DataFrame) -> Result<Self, String> {
        Self::with_limits(frame, HISTORY_MAX_ENTRIES, HISTORY_DISK_BUDGET_BYTES)
    }

    pub(super) fn with_limits(
        frame: &DataFrame,
        max_entries: usize,
        disk_budget_bytes: u64,
    ) -> Result<Self, String> {
        Self::with_limits_and_cancel(frame, max_entries, disk_budget_bytes, || false)
    }

    pub(super) fn with_limits_and_cancel<C>(
        frame: &DataFrame,
        max_entries: usize,
        disk_budget_bytes: u64,
        is_cancelled: C,
    ) -> Result<Self, String>
    where
        C: FnMut() -> bool,
    {
        let mut manager = Self::without_entries(max_entries, disk_budget_bytes)?;
        manager.record_with_cancel(frame, ORIGINAL_LABEL, is_cancelled)?;
        Ok(manager)
    }

    fn without_entries(max_entries: usize, disk_budget_bytes: u64) -> Result<Self, String> {
        let folder = history_directory()?;
        Ok(Self {
            pending_baseline: None,
            _lock: folder.lock,
            directory: folder.directory,
            source_snapshot_path: None,
            entries: Vec::new(),
            cursor: 0,
            snapshots_enabled: true,
            degraded_reason: None,
            current_label: ORIGINAL_LABEL.to_owned(),
            next_id: 0,
            max_entries: max_entries.max(1),
            disk_budget_bytes,
            revision: 0,
            unsaved_current: None,
            last_change: None,
            retired_count: 0,
        })
    }

    /// `new`, with the snapshot of the original written on another thread
    /// (see `PendingBaseline`). The history looks exactly as after `new`
    /// once `settle_baseline` registers it.
    pub(super) fn with_background_baseline(frame: &DataFrame) -> Result<Self, String> {
        Self::with_background_baseline_and_limits(
            frame,
            HISTORY_MAX_ENTRIES,
            HISTORY_DISK_BUDGET_BYTES,
        )
    }

    pub(super) fn with_background_baseline_and_limits(
        frame: &DataFrame,
        max_entries: usize,
        disk_budget_bytes: u64,
    ) -> Result<Self, String> {
        Self::spawn_background_baseline(frame, max_entries, disk_budget_bytes, None)
    }

    /// A background baseline whose thread starts writing only when the
    /// returned sender sends or is dropped, so a test can act while it is
    /// still pending.
    #[cfg(test)]
    pub(super) fn with_gated_background_baseline(
        frame: &DataFrame,
        max_entries: usize,
        disk_budget_bytes: u64,
    ) -> Result<(Self, std::sync::mpsc::Sender<()>), String> {
        let (sender, gate) = std::sync::mpsc::channel();
        let manager =
            Self::spawn_background_baseline(frame, max_entries, disk_budget_bytes, Some(gate))?;
        Ok((manager, sender))
    }

    fn spawn_background_baseline(
        frame: &DataFrame,
        max_entries: usize,
        disk_budget_bytes: u64,
        gate: Option<std::sync::mpsc::Receiver<()>>,
    ) -> Result<Self, String> {
        let mut manager = Self::without_entries(max_entries, disk_budget_bytes)?;
        // `record` touches the revision before the snapshot; so does this.
        manager.touch();
        let slot = Arc::new(BaselineSlot::default());
        let publisher = BaselinePublisher(Arc::clone(&slot));
        let directory = manager.directory.path().to_owned();
        let frame = frame.clone();
        let thread = std::thread::Builder::new()
            .name("columnia-history-baseline".to_owned())
            .spawn(move || {
                let publisher = publisher;
                if let Some(gate) = gate {
                    // Each wait sleeps up to 10 ms: not a busy loop.
                    while !publisher.0.cancelled.load(Ordering::Acquire) {
                        match gate.recv_timeout(std::time::Duration::from_millis(10)) {
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                            _ => break,
                        }
                    }
                }
                let result = write_frame_snapshot(&directory, &frame, || {
                    publisher.0.cancelled.load(Ordering::Acquire)
                });
                drop(frame);
                publisher.0.publish(result);
            })
            .map_err(|error| format!("No se pudo preparar el historial: {error}"))?;
        manager.pending_baseline = Some(PendingBaseline {
            slot,
            thread: Some(thread),
        });
        Ok(manager)
    }

    pub(super) fn baseline_pending(&self) -> bool {
        self.pending_baseline.is_some()
    }

    /// What to wait on while the initial snapshot is still being written.
    pub(super) fn baseline_in_progress(&self) -> Option<Arc<BaselineSlot>> {
        self.pending_baseline
            .as_ref()
            .filter(|pending| !pending.slot.is_ready())
            .map(|pending| Arc::clone(&pending.slot))
    }

    /// Registers the initial snapshot once its thread has finished, exactly
    /// as `new` would have: entry 0, «Dataset original», no revision change.
    /// A failure leaves the history disabled with the reason instead of
    /// failing a load that already succeeded. Returns false, and changes
    /// nothing, while the thread is still writing.
    pub(super) fn settle_baseline(&mut self) -> bool {
        let Some(pending) = self.pending_baseline.as_ref() else {
            return true;
        };
        if !pending.slot.is_ready() {
            return false;
        }
        let Some(mut pending) = self.pending_baseline.take() else {
            return true;
        };
        if let Some(thread) = pending.thread.take() {
            let _ = thread.join();
        }
        let result = pending
            .slot
            .result
            .lock_recovering()
            .take()
            .unwrap_or_else(|| Err("La copia de los datos originales se interrumpió.".to_owned()));
        drop(pending);
        let registered = result.and_then(|prepared| {
            if prepared.bytes > self.disk_budget_bytes {
                self.disable_for_size(ORIGINAL_LABEL, prepared.bytes);
                return Ok(());
            }
            let (id, destination) = self.next_snapshot_destination(self.next_id, &[])?;
            let bytes = prepared.bytes;
            let row_count = prepared.row_count;
            prepared.temporary.persist(&destination).map_err(|error| {
                format!(
                    "No se pudo publicar la copia del historial: {}",
                    error.error
                )
            })?;
            self.entries.push(HistoryEntry {
                id: fresh_history_entry_id(),
                label: ORIGINAL_LABEL.to_owned(),
                path: destination,
                bytes,
                profile: None,
                row_count,
            });
            self.cursor = 0;
            self.next_id = id.wrapping_add(1);
            Ok(())
        });
        if let Err(error) = registered {
            self.entries.clear();
            self.cursor = 0;
            self.snapshots_enabled = false;
            self.degraded_reason = Some(format!(
                "No se pudo guardar la versión original para deshacer: {error}. Los cambios se aplican sin historial reversible."
            ));
        }
        true
    }

    /// The cursor entry path, cursor, entry count and next id that a
    /// `DatasetMutationStamp` compares, as they will be once a pending
    /// initial snapshot is registered: a stamp taken before it settles
    /// still matches after.
    pub(super) fn stamp_view(&self) -> (Option<PathBuf>, usize, usize, u64) {
        if self.pending_baseline.is_some() {
            let path = self
                .directory
                .path()
                .join(format!("snapshot-{:020}.parquet", self.next_id));
            return (Some(path), 0, 1, self.next_id.wrapping_add(1));
        }
        (
            self.entries
                .get(self.cursor)
                .map(|entry| entry.path.clone()),
            self.cursor,
            self.entries.len(),
            self.next_id,
        )
    }

    /// Keeps `profile` on the cursor entry, which is the version it was
    /// computed for (the caller checked the mutation stamp). Not kept while
    /// the initial snapshot is pending (entry 0 does not exist yet; the
    /// dataset keeps its own copy meanwhile) nor for an unsaved current
    /// version (it has no entry).
    pub(super) fn remember_profile(&mut self, profile: &DatasetProfile) {
        if self.pending_baseline.is_some() || self.unsaved_current.is_some() {
            return;
        }
        if let Some(entry) = self.entries.get_mut(self.cursor) {
            entry.profile = Some(profile.clone());
        }
    }

    /// The profile kept for the entry at `target`, if any.
    pub(super) fn profile_at(&self, target: usize) -> Option<DatasetProfile> {
        self.entries
            .get(target)
            .and_then(|entry| entry.profile.clone())
    }

    /// PROD-10: the last summary while the frame is still the one it describes.
    fn current_change(&self) -> Option<ChangeSummary> {
        self.last_change
            .clone()
            .filter(|change| change.revision == self.revision)
    }

    pub(super) fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    pub(super) fn disk_bytes(&self) -> u64 {
        self.entries.iter().map(|entry| entry.bytes).sum()
    }

    pub(super) fn state(&self) -> HistoryState {
        if let (true, Some(label)) = (self.snapshots_enabled, self.unsaved_current.as_ref()) {
            let mut entries = self
                .entries
                .iter()
                .enumerate()
                .map(|(index, entry)| HistoryEntryState {
                    id: Some(entry.id.clone()),
                    index,
                    label: entry.label.clone(),
                    is_current: false,
                    row_count: entry.row_count,
                })
                .collect::<Vec<_>>();
            entries.push(HistoryEntryState {
                id: None,
                index: entries.len(),
                label: label.clone(),
                is_current: true,
                row_count: None,
            });
            return HistoryState {
                can_undo: !self.entries.is_empty(),
                can_redo: false,
                current_index: entries.len() - 1,
                entry_count: entries.len(),
                entries,
                snapshots_enabled: true,
                degraded_reason: self.degraded_reason.clone(),
                max_entries: self.max_entries,
                disk_bytes: self.disk_bytes(),
                disk_budget_bytes: self.disk_budget_bytes,
                last_change: self.current_change(),
                retired_count: self.retired_count,
            };
        }
        let entries = if self.snapshots_enabled {
            self.entries
                .iter()
                .enumerate()
                .map(|(index, entry)| HistoryEntryState {
                    id: Some(entry.id.clone()),
                    index,
                    label: entry.label.clone(),
                    is_current: index == self.cursor,
                    row_count: entry.row_count,
                })
                .collect()
        } else {
            vec![HistoryEntryState {
                id: None,
                index: 0,
                label: self.current_label.clone(),
                is_current: true,
                row_count: None,
            }]
        };
        let entry_count = entries.len();
        HistoryState {
            can_undo: self.snapshots_enabled && self.cursor > 0,
            can_redo: self.snapshots_enabled && self.cursor + 1 < self.entries.len(),
            current_index: if self.snapshots_enabled {
                self.cursor
            } else {
                0
            },
            entry_count,
            entries,
            snapshots_enabled: self.snapshots_enabled,
            degraded_reason: self.degraded_reason.clone(),
            max_entries: self.max_entries,
            disk_bytes: self.disk_bytes(),
            disk_budget_bytes: self.disk_budget_bytes,
            last_change: self.current_change(),
            retired_count: self.retired_count,
        }
    }

    /// Takes out the redo branch that a new change replaces. The versions
    /// retired by the limits sat right after the original, so a change made
    /// from the original leaves them behind too and the count starts again.
    pub(super) fn take_redo_branch(&mut self) -> Vec<HistoryEntry> {
        if self.cursor == 0 {
            self.retired_count = 0;
        }
        let branch_start = self.cursor.saturating_add(1).min(self.entries.len());
        self.entries.split_off(branch_start)
    }

    /// The single rule for going over the limits: the oldest intermediate
    /// version goes (index 1) while entry 0 is the original, so the original
    /// is never lost to the limits. Last resort: with only the original and
    /// the version just registered left, the original goes (the current
    /// version cannot, and the budget protects the disk). It never empties
    /// the history, so it always ends. Returns the snapshot paths to delete.
    pub(super) fn retire_over_limits(&mut self) -> Vec<PathBuf> {
        let mut retired_paths = Vec::new();
        while self.entries.len() > 1
            && (self.entries.len() > self.max_entries || self.disk_bytes() > self.disk_budget_bytes)
        {
            let keeps_original = self.entries.len() > 2 && self.entries[0].label == ORIGINAL_LABEL;
            if keeps_original {
                let entry = self.entries.remove(1);
                retired_paths.push(entry.path);
                self.retired_count += 1;
            } else {
                let entry = self.entries.remove(0);
                retired_paths.push(entry.path);
                self.retired_count = 0;
            }
            self.cursor = self.cursor.saturating_sub(1);
        }
        retired_paths
    }

    pub(super) fn disable_for_size(&mut self, label: &str, bytes: u64) {
        for path in self.disable_for_size_deferred(label, bytes) {
            let _ = fs::remove_file(path);
        }
    }

    pub(super) fn disable_for_size_deferred(&mut self, label: &str, bytes: u64) -> Vec<PathBuf> {
        if self.snapshots_enabled && !self.entries.is_empty() {
            // DAT-07: the earlier versions stay; only the redo branch, which
            // the new version replaces, goes.
            let retired = self
                .take_redo_branch()
                .into_iter()
                .map(|entry| entry.path)
                .collect();
            let previous = self.entries[self.cursor].label.clone();
            self.current_label = label.to_owned();
            self.unsaved_current = Some(label.to_owned());
            self.degraded_reason = Some(format!(
                "El resultado de «{label}» ocupa {bytes} bytes y supera el límite local de {} bytes del historial, así que no se guardó como versión: deshacer vuelve a «{previous}» y este paso no se podrá rehacer. Las versiones anteriores se conservan.",
                self.disk_budget_bytes
            ));
            return retired;
        }
        let retired_paths = self.entries.drain(..).map(|entry| entry.path).collect();
        self.cursor = 0;
        self.retired_count = 0;
        self.snapshots_enabled = false;
        self.current_label = label.to_owned();
        self.degraded_reason = Some(format!(
            "La copia del historial necesita {bytes} bytes y supera el límite local de {} bytes. El cambio se aplicó sin historial reversible.",
            self.disk_budget_bytes
        ));
        retired_paths
    }

    #[cfg(test)]
    pub(super) fn record(&mut self, frame: &DataFrame, label: &str) -> Result<(), String> {
        self.record_with_cancel(frame, label, || false)
    }

    /// `record`, abandoned without changing the history when `is_cancelled`
    /// answers true before the snapshot is published.
    pub(super) fn record_with_cancel<C>(
        &mut self,
        frame: &DataFrame,
        label: &str,
        is_cancelled: C,
    ) -> Result<(), String>
    where
        C: FnMut() -> bool,
    {
        if !self.snapshots_enabled {
            self.touch();
            self.current_label = label.to_owned();
            return Ok(());
        }
        let PreparedHistorySnapshot {
            temporary,
            bytes,
            row_count,
        } = write_frame_snapshot(self.directory.path(), frame, is_cancelled)?;
        self.touch();
        self.current_label = label.to_owned();
        if bytes > self.disk_budget_bytes {
            drop(temporary);
            self.disable_for_size(label, bytes);
            return Ok(());
        }

        let destination = self
            .directory
            .path()
            .join(format!("snapshot-{:020}.parquet", self.next_id));
        temporary.persist(&destination).map_err(|error| {
            format!(
                "No se pudo publicar la copia del historial: {}",
                error.error
            )
        })?;

        // Solo después de publicar el snapshot se descarta una posible rama de rehacer.
        for entry in self.take_redo_branch() {
            let _ = fs::remove_file(entry.path);
        }
        self.entries.push(HistoryEntry {
            id: fresh_history_entry_id(),
            label: label.to_owned(),
            path: destination,
            bytes,
            profile: None,
            row_count,
        });
        self.cursor = self.entries.len() - 1;
        self.unsaved_current = None;
        self.degraded_reason = None;
        self.next_id = self.next_id.wrapping_add(1);

        for path in self.retire_over_limits() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn record_parquet(&mut self, source: &Path, label: &str) -> Result<(), String> {
        self.current_label = label.to_owned();
        if !self.snapshots_enabled {
            return Ok(());
        }

        let mut temporary = tempfile::NamedTempFile::new_in(self.directory.path())
            .map_err(|error| format!("No se pudo preparar la copia de trabajo: {error}"))?;
        let mut input = File::open(source)
            .map_err(|error| format!("No se pudo leer la copia de trabajo: {error}"))?;
        std::io::copy(&mut input, temporary.as_file_mut())
            .map_err(|error| format!("No se pudo guardar la copia en el historial: {error}"))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| format!("No se pudo sincronizar la copia del historial: {error}"))?;
        let bytes = temporary
            .as_file()
            .metadata()
            .map_err(|error| format!("No se pudo verificar la copia de trabajo: {error}"))?
            .len();
        if bytes > self.disk_budget_bytes {
            drop(temporary);
            self.disable_for_size(label, bytes);
            return Ok(());
        }

        let destination = self
            .directory
            .path()
            .join(format!("snapshot-{:020}.parquet", self.next_id));
        temporary.persist(&destination).map_err(|error| {
            format!(
                "No se pudo publicar la copia del historial: {}",
                error.error
            )
        })?;

        for entry in self.take_redo_branch() {
            let _ = fs::remove_file(entry.path);
        }
        self.entries.push(HistoryEntry {
            id: fresh_history_entry_id(),
            label: label.to_owned(),
            row_count: parquet_footer_row_count(&destination),
            path: destination,
            bytes,
            profile: None,
        });
        self.cursor = self.entries.len() - 1;
        self.unsaved_current = None;
        self.degraded_reason = None;
        self.next_id = self.next_id.wrapping_add(1);

        for path in self.retire_over_limits() {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }

    pub(super) fn prepare_parquet_snapshot<C>(
        &self,
        source: &Path,
        mut is_cancelled: C,
    ) -> Result<PreparedHistorySnapshot, String>
    where
        C: FnMut() -> bool,
    {
        let mut temporary = tempfile::NamedTempFile::new_in(self.directory.path())
            .map_err(|error| format!("No se pudo preparar la copia de trabajo: {error}"))?;
        let mut input = File::open(source)
            .map_err(|error| format!("No se pudo leer la copia de trabajo: {error}"))?;
        let mut buffer = [0; 64 * 1024];
        loop {
            if is_cancelled() {
                return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
            }
            let bytes_read = input
                .read(&mut buffer)
                .map_err(|error| format!("No se pudo leer la copia de trabajo: {error}"))?;
            if bytes_read == 0 {
                break;
            }
            temporary
                .as_file_mut()
                .write_all(&buffer[..bytes_read])
                .map_err(|error| format!("No se pudo guardar la copia en el historial: {error}"))?;
        }
        if is_cancelled() {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| format!("No se pudo sincronizar la copia del historial: {error}"))?;
        if is_cancelled() {
            return Err(OPERATION_CANCELLED_MESSAGE.to_owned());
        }
        let bytes = temporary
            .as_file()
            .metadata()
            .map_err(|error| format!("No se pudo verificar la copia de trabajo: {error}"))?
            .len();
        let row_count = parquet_footer_row_count(temporary.path());
        Ok(PreparedHistorySnapshot {
            temporary,
            bytes,
            row_count,
        })
    }

    pub(super) fn prepare_frame_snapshot<C>(
        &self,
        frame: &DataFrame,
        is_cancelled: C,
    ) -> Result<PreparedHistorySnapshot, String>
    where
        C: FnMut() -> bool,
    {
        write_frame_snapshot(self.directory.path(), frame, is_cancelled)
    }

    pub(super) fn record_prepared_snapshot(
        &mut self,
        prepared: PreparedHistorySnapshot,
        label: &str,
    ) -> Result<Vec<PathBuf>, String> {
        self.record_prepared_snapshot_with_persist(prepared, label, |prepared, destination| {
            prepared
                .temporary
                .persist(destination)
                .map(|_| ())
                .map_err(|error| error.error.to_string())
        })
    }

    pub(super) fn record_prepared_snapshot_with_persist<P>(
        &mut self,
        prepared: PreparedHistorySnapshot,
        label: &str,
        mut persist: P,
    ) -> Result<Vec<PathBuf>, String>
    where
        P: FnMut(PreparedHistorySnapshot, &Path) -> Result<(), String>,
    {
        self.touch();
        if !self.snapshots_enabled {
            self.current_label = label.to_owned();
            return Ok(Vec::new());
        }
        if prepared.bytes > self.disk_budget_bytes {
            return Ok(self.disable_for_size_deferred(label, prepared.bytes));
        }

        let (id, destination) = self.next_snapshot_destination(self.next_id, &[])?;
        let bytes = prepared.bytes;
        let row_count = prepared.row_count;
        persist(prepared, &destination)
            .map_err(|error| format!("No se pudo publicar la copia del historial: {error}"))?;

        self.current_label = label.to_owned();
        let mut retired_paths = self
            .take_redo_branch()
            .into_iter()
            .map(|entry| entry.path)
            .collect::<Vec<_>>();
        self.entries.push(HistoryEntry {
            id: fresh_history_entry_id(),
            label: label.to_owned(),
            path: destination,
            bytes,
            profile: None,
            row_count,
        });
        self.cursor = self.entries.len() - 1;
        self.unsaved_current = None;
        self.degraded_reason = None;
        self.next_id = id.wrapping_add(1);

        retired_paths.extend(self.retire_over_limits());
        Ok(retired_paths)
    }

    pub(super) fn next_snapshot_destination(
        &self,
        mut candidate_id: u64,
        reserved: &[PathBuf],
    ) -> Result<(u64, PathBuf), String> {
        loop {
            let candidate_path = self
                .directory
                .path()
                .join(format!("snapshot-{candidate_id:020}.parquet"));
            let referenced = self
                .entries
                .iter()
                .any(|entry| entry.path == candidate_path)
                || reserved.iter().any(|path| path == &candidate_path);
            if !referenced && !candidate_path.exists() {
                return Ok((candidate_id, candidate_path));
            }
            candidate_id = candidate_id.checked_add(1).ok_or_else(|| {
                "No se pudo reservar un identificador único para el historial.".to_owned()
            })?;
        }
    }

    #[cfg(test)]
    pub(super) fn restore(&self, index: usize) -> Result<DataFrame, String> {
        self.restore_with_cancel(index, || false)
    }

    pub(super) fn restore_with_cancel<C>(
        &self,
        index: usize,
        is_cancelled: C,
    ) -> Result<DataFrame, String>
    where
        C: Fn() -> bool + Sync,
    {
        ensure_not_cancelled(is_cancelled())?;
        let entry = self
            .entries
            .get(index)
            .ok_or_else(|| "La revisión solicitada ya no está disponible.".to_owned())?;
        read_parquet_frame_with_cancel(&entry.path, is_cancelled).map_err(|error| {
            if error == OPERATION_CANCELLED_MESSAGE {
                error
            } else {
                format!("No se pudo restaurar la copia del historial: {error}")
            }
        })
    }

    #[cfg(test)]
    pub(super) fn restore_by_id(&self, id: &str) -> Result<(DataFrame, String), String> {
        self.restore_by_id_with_cancel(id, || false)
    }

    pub(super) fn restore_by_id_with_cancel<C>(
        &self,
        id: &str,
        is_cancelled: C,
    ) -> Result<(DataFrame, String), String>
    where
        C: Fn() -> bool + Sync,
    {
        ensure_not_cancelled(is_cancelled())?;
        if !self.snapshots_enabled {
            return Err(self.degraded_reason.clone().unwrap_or_else(|| {
                "La comparación no está disponible porque el historial está desactivado.".to_owned()
            }));
        }
        let entry = self
            .entries
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| "La revisión seleccionada ya no está disponible.".to_owned())?;
        let frame = read_parquet_frame_with_cancel(&entry.path, is_cancelled).map_err(|error| {
            if error == OPERATION_CANCELLED_MESSAGE {
                error
            } else {
                "No se pudo leer una revisión del historial.".to_owned()
            }
        })?;
        Ok((frame, entry.label.clone()))
    }

    pub(super) fn contains_id(&self, id: &str) -> bool {
        self.snapshots_enabled && self.entries.iter().any(|entry| entry.id == id)
    }
}

pub(super) async fn undo_last_change_impl(app: AppHandle) -> Result<HistoryResult, String> {
    let cancellation = PrepareCancellation::begin(&app);
    tauri::async_runtime::spawn_blocking(move || {
        cancellation.ensure()?;
        let state = app.state::<DatasetState>();
        let mut current = state.current.lock_recovering();
        let dataset = current
            .as_mut()
            .ok_or_else(|| "No hay ningún archivo abierto. Abre primero un archivo.".to_owned())?;
        undo_dataset_with_cancellation(dataset, Some(&cancellation))
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted("No se pudo deshacer el cambio", &error)
    })?
}
fn restore_source_backed_history_cursor(
    dataset: &mut LoadedDataset,
    target: usize,
    message: &str,
    cancellation: Option<&PrepareCancellation>,
) -> Result<HistoryResult, String> {
    let check_cancellation = || cancellation.map_or(Ok(()), |token| token.ensure());
    let is_cancelled = || cancellation.is_some_and(|token| token.is_cancelled());
    check_cancellation()?;
    let entry = dataset
        .history
        .entries
        .get(target)
        .ok_or_else(|| "La revisión solicitada ya no está disponible.".to_owned())?;
    let label = entry.label.clone();
    let entry_path = entry.path.clone();
    let (snapshot_path, snapshot_size, extension) = validate_dataset_file(&entry_path)?;
    check_cancellation()?;
    if extension != "parquet" {
        return Err("La copia del historial está dañada.".to_owned());
    }

    // Validate and prepare every value before changing the active dataset or cursor. The
    // cursor can therefore remain usable if a snapshot is truncated or corrupted.
    let schema = read_parquet_schema_frame(&snapshot_path)?;
    check_cancellation()?;
    let row_count = parquet_row_count(&snapshot_path)?;
    check_cancellation()?;
    let page = if row_count == 0 {
        schema.slice(0, 0)
    } else {
        let page = collect_lazy_frame_streaming_with_cancel(
            parquet_scan(&snapshot_path)?.slice(0, PREVIEW_ROW_LIMIT as IdxSize),
            "No se pudo leer la vista previa del historial Parquet",
            &is_cancelled,
        )?;
        check_cancellation()?;
        let expected_rows = row_count.min(PREVIEW_ROW_LIMIT);
        if page.height() != expected_rows {
            return Err("La copia del historial no coincide con su conteo registrado.".to_owned());
        }
        page
    };
    let was_source_backed = dataset.source_backed;
    let preview_size = if was_source_backed {
        snapshot_size
    } else {
        dataset.file_size_bytes
    };
    let preview = dataset_preview_from_schema_and_page(
        &dataset.file_name,
        preview_size,
        row_count,
        &schema,
        &page,
    )?;
    check_cancellation()?;

    let restored_profile = dataset.history.profile_at(target);
    let publish = || {
        dataset.history.cursor = target;
        dataset.history.unsaved_current = None;
        dataset.history.degraded_reason = None;
        dataset.history.current_label = label;
        dataset.history.source_snapshot_path = None;
        dataset.row_count = row_count;
        dataset.frame = schema;
        dataset.history.touch();
        dataset.profile = restored_profile;
        if was_source_backed {
            dataset.source_path = Some(snapshot_path);
            dataset.file_size_bytes = snapshot_size;
            dataset.source_backed = true;
        }

        Ok(HistoryResult {
            dataset: preview,
            history: dataset.history.state(),
            message: message.to_owned(),
        })
    };
    if let Some(cancellation) = cancellation {
        cancellation.commit(publish)
    } else {
        publish()
    }
}
pub(super) async fn redo_last_change_impl(app: AppHandle) -> Result<HistoryResult, String> {
    let cancellation = PrepareCancellation::begin(&app);
    tauri::async_runtime::spawn_blocking(move || {
        cancellation.ensure()?;
        let state = app.state::<DatasetState>();
        let mut current = state.current.lock_recovering();
        let dataset = current
            .as_mut()
            .ok_or_else(|| "No hay ningún archivo abierto. Abre primero un archivo.".to_owned())?;
        redo_dataset_with_cancellation(dataset, Some(&cancellation))
    })
    .await
    .map_err(|error| {
        crate::crash_report::task_interrupted("No se pudo rehacer el cambio", &error)
    })?
}
pub(super) fn get_history_state_impl(
    state: State<'_, DatasetState>,
) -> Result<HistoryState, String> {
    let current = state.current.lock_recovering();
    let dataset = current
        .as_ref()
        .ok_or_else(|| "No hay ningún archivo abierto. Abre primero un archivo.".to_owned())?;
    Ok(dataset.history.state())
}

#[cfg(test)]
pub(super) fn undo_dataset(dataset: &mut LoadedDataset) -> Result<HistoryResult, String> {
    undo_dataset_with_cancellation(dataset, None)
}

pub(super) fn undo_dataset_with_cancellation(
    dataset: &mut LoadedDataset,
    cancellation: Option<&PrepareCancellation>,
) -> Result<HistoryResult, String> {
    if let Some(cancellation) = cancellation {
        cancellation.ensure()?;
    }
    if !dataset.history.state().can_undo {
        return Err("No hay un cambio disponible para deshacer.".to_owned());
    }
    // DAT-07: an unsaved current version goes back to the last saved one.
    let target = if dataset.history.unsaved_current.is_some() {
        dataset.history.cursor
    } else {
        dataset.history.cursor - 1
    };
    if dataset.source_backed {
        return restore_source_backed_history_cursor(
            dataset,
            target,
            "Se deshizo el último cambio.",
            cancellation,
        );
    }
    let previous = dataset.history.restore_with_cancel(target, || {
        cancellation.is_some_and(|token| token.is_cancelled())
    })?;
    let preview = loaded_dataset_preview(dataset, &previous)?;
    let restored_profile = dataset.history.profile_at(target);
    let publish = || {
        dataset.row_count = previous.height();
        dataset.frame = previous;
        dataset.history.touch();
        dataset.source_backed = false;
        dataset.history.cursor = target;
        dataset.history.unsaved_current = None;
        dataset.history.degraded_reason = None;
        dataset.profile = restored_profile;
        Ok(HistoryResult {
            dataset: preview,
            history: dataset.history.state(),
            message: "Se deshizo el último cambio.".to_owned(),
        })
    };
    if let Some(cancellation) = cancellation {
        cancellation.commit(publish)
    } else {
        publish()
    }
}

#[cfg(test)]
pub(super) fn redo_dataset(dataset: &mut LoadedDataset) -> Result<HistoryResult, String> {
    redo_dataset_with_cancellation(dataset, None)
}

pub(super) fn redo_dataset_with_cancellation(
    dataset: &mut LoadedDataset,
    cancellation: Option<&PrepareCancellation>,
) -> Result<HistoryResult, String> {
    if let Some(cancellation) = cancellation {
        cancellation.ensure()?;
    }
    if !dataset.history.state().can_redo {
        return Err("No hay un cambio disponible para rehacer.".to_owned());
    }
    let target = dataset.history.cursor + 1;
    if dataset.source_backed {
        return restore_source_backed_history_cursor(
            dataset,
            target,
            "Se rehízo el último cambio.",
            cancellation,
        );
    }
    let next = dataset.history.restore_with_cancel(target, || {
        cancellation.is_some_and(|token| token.is_cancelled())
    })?;
    let preview = loaded_dataset_preview(dataset, &next)?;
    let restored_profile = dataset.history.profile_at(target);
    let publish = || {
        dataset.row_count = next.height();
        dataset.frame = next;
        dataset.history.touch();
        dataset.source_backed = false;
        dataset.history.cursor = target;
        dataset.profile = restored_profile;
        Ok(HistoryResult {
            dataset: preview,
            history: dataset.history.state(),
            message: "Se rehízo el último cambio.".to_owned(),
        })
    };
    if let Some(cancellation) = cancellation {
        cancellation.commit(publish)
    } else {
        publish()
    }
}
