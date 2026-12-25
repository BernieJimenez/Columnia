import { invoke } from "@tauri-apps/api/core";
import type {
  DatabaseImportResult,
  DatabaseKind,
  DatabaseSource,
  DatabaseSourceTable,
  DatasetPreview,
  DatasetImportSchemaPreview,
  DelimitedHeaderReview,
  ComparisonOptions,
  DatasetComparison,
  DatasetConflictPage,
  DatasetJoinType,
  DatasetSourceInspection,
  ImportDateConvention,
  ImportNumberConvention,
  ImportProfile,
  SampleDatasetDescriptor,
  SpreadsheetHeaderMode,
  DatasetPage,
  DatasetQueryResult,
  DatasetQueryEngine,
  DatasetProfile,
  SnapshotRevisionComparison,
  QualityRule,
  WorkbookSheet,
  TemporalAggregationKind,
  TemporalAggregationSeries,
  CancellableOperation,
  ConflictResolution,
  ExploreFilter,
  ExploreLayout,
  ExplorePanel,
  ReportPreview,
  ReportRequest,
} from "./contracts";
import { progressChannel, type ProgressHandler } from "./progress";

export function listSampleDatasets(): Promise<SampleDatasetDescriptor[]> {
  return invoke<SampleDatasetDescriptor[]>("list_sample_datasets");
}

export function inspectSampleDataset(sampleId: string): Promise<DatasetSourceInspection> {
  return invoke<DatasetSourceInspection>("inspect_sample_dataset", { sampleId });
}

export function pickDatasetSource(): Promise<DatasetSourceInspection | null> {
  return invoke<DatasetSourceInspection | null>("pick_dataset_source");
}

/** Inspects the path captured by Tauri's native drag/drop event without exposing it to React. */
export function inspectDroppedDataset(): Promise<DatasetSourceInspection | null> {
  return invoke<DatasetSourceInspection | null>("inspect_dropped_dataset");
}

export function inspectWorkbookSheets(selectionId: string): Promise<WorkbookSheet[]> {
  return invoke<WorkbookSheet[]>("inspect_workbook_sheets", { selectionId });
}

/**
 * Converts the pending Windows-1252 selection into a private UTF-8 copy
 * (RV20). Call it only after the person approves the proposal.
 */
export function convertDatasetSelectionEncoding(selectionId: string): Promise<DatasetSourceInspection> {
  return invoke<DatasetSourceInspection>("convert_dataset_selection_encoding", { selectionId });
}

export type SourceTextEncoding = "utf-8" | "windows-1252" | "utf-16le" | "utf-16be" | "iso-8859-15";

/** PROD-02: reads the pending delimited selection again with this separator and encoding. */
export function reinterpretDatasetSelection(
  selectionId: string,
  delimiter: string | null,
  encoding: SourceTextEncoding,
): Promise<DatasetSourceInspection> {
  return invoke<DatasetSourceInspection>("reinterpret_dataset_selection", { selectionId, delimiter, encoding });
}

export function previewDelimitedHeaderReview(selectionId: string): Promise<DelimitedHeaderReview> {
  return invoke<DelimitedHeaderReview>("preview_delimited_header_review", { selectionId });
}

export function previewDatasetSelection(
  selectionId: string,
  sheetId: string | null,
  headerMode: SpreadsheetHeaderMode | null,
  expectedProfile: ImportProfile | null,
  dateConvention: ImportDateConvention | null,
  numberConvention: ImportNumberConvention | null,
): Promise<DatasetImportSchemaPreview> {
  return invoke<DatasetImportSchemaPreview>("preview_dataset_selection", {
    selectionId,
    sheetId,
    headerMode,
    expectedProfile,
    dateConvention,
    numberConvention,
  });
}

export function loadDatasetSelection(
  selectionId: string,
  sheetId: string | null,
  headerMode: SpreadsheetHeaderMode | null,
  onProgress?: ProgressHandler,
  expectedProfile: ImportProfile | null = null,
  dateConvention: ImportDateConvention | null = null,
  numberConvention: ImportNumberConvention | null = null,
): Promise<DatasetPreview> {
  return invoke<DatasetPreview>("load_dataset_selection", {
    selectionId,
    sheetId,
    headerMode,
    expectedProfile,
    dateConvention,
    numberConvention,
    onProgress: progressChannel(onProgress),
  });
}

export function discardDatasetSelection(selectionId: string): Promise<void> {
  return invoke<void>("discard_dataset_selection", { selectionId });
}

export function compareDataset(
  keyColumns: string[] = [],
  options?: ComparisonOptions,
): Promise<DatasetComparison | null> {
  return invoke<DatasetComparison | null>("compare_dataset", { keyColumns, options });
}

/** Repeats the active comparison against the current dataset; null when there is none. */
export function refreshDatasetComparison(): Promise<DatasetComparison | null> {
  return invoke<DatasetComparison | null>("refresh_dataset_comparison");
}

export function getDatasetConflictPage(
  offset: number,
  limit: number,
): Promise<DatasetConflictPage | null> {
  return invoke<DatasetConflictPage | null>("get_dataset_conflict_page", { offset, limit });
}

/**
 * `fromComparison`: joins with the file of the comparison already loaded,
 * without asking for a file again (Preparar, «Combinar con otro archivo»).
 */
export function joinDataset(
  keyColumns: string[],
  joinType: DatasetJoinType,
  fromComparison = false,
): Promise<DatasetPreview | null> {
  return invoke<DatasetPreview | null>("join_dataset", {
    keyColumns,
    joinType,
    fromComparison,
  });
}

export function resolveDatasetConflicts(
  decisions: ConflictResolution[],
): Promise<DatasetPreview> {
  return invoke<DatasetPreview>("resolve_dataset_conflicts", { decisions });
}

export function clearDatasetComparison(): Promise<void> {
  return invoke<void>("clear_dataset_comparison");
}

export function adoptConsolidatedDataset(): Promise<DatasetPreview> {
  return invoke<DatasetPreview>("use_consolidated_dataset");
}

export function getDatasetPage(offset: number, limit: number): Promise<DatasetPage> {
  return invoke<DatasetPage>("get_dataset_page", { offset, limit });
}

/**
 * Runs the bounded local SELECT contract. JOIN can read only the comparison
 * already loaded by Review through the logical table `compared`. Polars is
 * the default engine; DuckDB is an explicit local alternative.
 */
export function queryDataset(
  query: string,
  engine: DatasetQueryEngine = "polars",
): Promise<DatasetQueryResult> {
  return invoke<DatasetQueryResult>("query_dataset", { query, engine });
}

export function getDatasetProfile(
  onProgress?: ProgressHandler,
  correlationSampleRows?: number,
): Promise<DatasetProfile> {
  return invoke<DatasetProfile>("get_dataset_profile", {
    onProgress: progressChannel(onProgress),
    correlationSampleRows: correlationSampleRows,
  });
}

export function compareHistorySnapshots(
  beforeSnapshotId: string,
  afterSnapshotId: string,
  qualityRules: QualityRule[],
  onProgress?: ProgressHandler,
): Promise<SnapshotRevisionComparison> {
  return invoke<SnapshotRevisionComparison>("compare_history_snapshots", {
    beforeSnapshotId,
    afterSnapshotId,
    qualityRules,
    onProgress: progressChannel(onProgress),
  });
}

export function getTemporalAggregation(
  dateColumn: string,
  valueColumn: string,
  aggregation: TemporalAggregationKind,
): Promise<TemporalAggregationSeries> {
  return invoke<TemporalAggregationSeries>("get_temporal_aggregation", {
    dateColumn,
    valueColumn,
    aggregation,
  });
}

export function cancelOperation(operation: CancellableOperation): Promise<void> {
  return invoke<void>("cancel_operation", { operation });
}

/** Explorar (EX01): the automatic panel of the active dataset, computed over every row. */
export function getExplorePanel(filters: ExploreFilter[], layout: ExploreLayout = {}): Promise<ExplorePanel> {
  return invoke<ExplorePanel>("get_explore_panel", { filters, layout });
}

/** «Diseñar el informe»: one Power BI page drawn with every row of the active dataset. */
export function getReportPreview(request: ReportRequest): Promise<ReportPreview> {
  return invoke<ReportPreview>("get_report_preview", { request });
}

/** Asks Windows to confirm the connection, then lists readable tables and views. */
export function listDatabaseTables(source: DatabaseSource): Promise<DatabaseSourceTable[]> {
  return invoke<DatabaseSourceTable[]>("list_database_tables", { source });
}

/** Reads one listed table into a local file and inspects it like a selected file. */
export function importDatabaseTable(
  source: DatabaseSource,
  schema: string,
  table: string,
  rowLimit: number,
  onProgress?: ProgressHandler,
): Promise<DatabaseImportResult> {
  return invoke<DatabaseImportResult>("import_database_table", {
    source,
    schema,
    table,
    rowLimit,
    onProgress: progressChannel(onProgress),
  });
}

/** Installed ODBC drivers for one engine, the preferred first; reads the local list only. */
export function listDatabaseDrivers(kind: DatabaseKind): Promise<string[]> {
  return invoke<string[]>("list_database_drivers", { kind });
}
