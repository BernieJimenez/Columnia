import type { DatabaseConnection, DatabaseKind, QualityRuleKind } from "./delivery-contracts";

export interface DatasetColumn {
  name: string;
  dataType: string;
}

interface DatasetConflictCell {
  column: string;
  current: string | null;
  compared: string | null;
}

interface DatasetConflict {
  key: Array<string | null>;
  cells: DatasetConflictCell[];
}

export interface DatasetPreview {
  fileName: string;
  fileSizeBytes: number;
  rowCount: number;
  columnCount: number;
  columns: DatasetColumn[];
  rows: Array<Array<string | null>>;
}

export interface DelimitedHeaderModePreview {
  headerMode: SpreadsheetHeaderMode;
  columns: DatasetColumn[];
  rows: Array<Array<string | null>>;
  includesFirstRow: boolean;
  sampleTruncated: boolean;
}

export interface DelimitedHeaderReview {
  delimiter: string;
  firstRow: DelimitedHeaderModePreview;
  generated: DelimitedHeaderModePreview;
}

/** A database to read from; the connection fields live only in this call. */
export interface DatabaseSource {
  kind: DatabaseKind;
  connection: DatabaseConnection;
}

/** A table or view the server lists as readable. */
export interface DatabaseSourceTable {
  schema: string;
  name: string;
  isView: boolean;
}

export interface DatabaseImportResult {
  inspection: DatasetSourceInspection;
  rowsImported: number;
  /** The table had more rows than the chosen limit. */
  moreRowsAvailable: boolean;
  /** Columns with values longer than 8,000 characters, cut to that length. */
  truncatedColumns: string[];
  /** Columns with a text that had invalid characters, replaced by U+FFFD. */
  replacedColumns: string[];
}

/** AUD-061: what a database import left out; kept with the project. */
export interface ImportOrigin {
  /** `schema.table` as the server lists it. */
  table: string;
  rowsImported: number;
  /** The table had more rows than the limit: the dataset is a part of it. */
  partial: boolean;
  /** Columns with texts cut to 8,000 characters. */
  truncatedColumns: string[];
  /** Columns with invalid characters replaced by U+FFFD. */
  replacedColumns: string[];
}

export interface DatasetImportSchemaPreview {
  rowCount: number;
  columns: DatasetColumn[];
  schemaMismatch: ImportProfileMismatch | null;
  /** FUN-80: columns the chosen conventions left as text, and why. */
  unconvertedColumns?: UnconvertedColumn[];
  /** PROD-19: rows above the header of a sheet that were skipped as titles. */
  titleRowCount?: number;
}

interface UnconvertedColumn {
  column: string;
  convention: "date" | "number";
  /** Non-empty values that do not follow the convention. */
  invalidCount: number;
  /** The first of them, as written. */
  example: string;
}

/** PROD-21: what a comparison treats as the same value. */
export interface ComparisonOptions {
  /** Decimal numbers equal to 12 significant digits (0.1 + 0.2 = 0.3). */
  numericTolerance: boolean;
  /** Text equal whatever its case, in keys and values. */
  ignoreCase: boolean;
  /** Text equal without the spaces at its start and end. */
  trimSpaces: boolean;
}

export interface DatasetComparison {
  currentFileName: string;
  comparedFileName: string;
  currentRowCount: number;
  comparedRowCount: number;
  commonRowCount: number;
  currentOnlyRowCount: number;
  comparedOnlyRowCount: number;
  sharedColumns: string[];
  currentOnlyColumns: string[];
  comparedOnlyColumns: string[];
  schemaCompatible: boolean;
  keyColumns: string[];
  matchedKeyCount: number;
  currentOnlyKeyCount: number;
  comparedOnlyKeyCount: number;
  conflictingKeyCount: number;
  duplicateKeyCount: number;
  /** FUN-82: rows whose key repeats on either side, left out of the comparison. */
  duplicateKeyRowCount?: number;
  conflicts: DatasetConflict[];
  conflictOffset: number;
  conflictsTruncated: boolean;
  canConsolidate: boolean;
  /** How the compared file was read: sheet and header (FUN-41). */
  comparedSourceNote?: string;
  /** What of the compared file was read with the types of the current data. */
  matchedTypesNote?: string;
  /** Shared columns whose type still differs, so the rows cannot be added. */
  differingTypeColumns?: string[];
  /** PROD-21: the options this comparison used. */
  options: ComparisonOptions;
}

export interface DatasetConflictPage {
  offset: number;
  conflicts: DatasetConflict[];
  hasNext: boolean;
}

export type DatasetJoinType = "inner" | "left" | "full";

export type DatasetFormat = "csv" | "tsv" | "json" | "parquet" | "excel";

export interface WorkbookSheet {
  id: string;
  name: string;
  /** PROD-19: hidden in Excel; listed, but not chosen by default. */
  hidden: boolean;
  /** PROD-19: merged ranges, whose cells load empty except the first. */
  mergedCellCount: number;
}

export interface DatasetSourceInspection {
  selectionId: string;
  fileName: string;
  fileSizeBytes: number;
  format: DatasetFormat;
  sheets: WorkbookSheet[];
  defaultSheetId: string | null;
  isCompressedContainer: boolean;
  resourceEstimate: DatasetResourceEstimate;
  /** Lines of a title above the table of a CSV, already left out. */
  titleLines?: number;
}

export type DatasetLoadPath = "inMemory" | "sourceBacked";

interface DatasetResourceEstimate {
  processingPath: DatasetLoadPath;
  estimatedMaterializationRamBytes: number;
  estimatedTemporaryDiskBytes: number | null;
  /** TXT-13: files from this size on are read by blocks, with fewer options. */
  inMemoryLimitBytes?: number;
}

export interface SampleDatasetDescriptor {
  id: string;
  name: string;
  format: string;
  description: string;
}

export type SpreadsheetHeaderMode = "firstRow" | "generated";

export type ImportDateConvention = "unresolved" | "iso8601" | "ymd" | "dmy" | "mdy";
export type ImportNumberConvention =
  | "unresolved"
  | "dotDecimalCommaGrouping"
  | "commaDecimalDotGrouping"
  | "dotDecimalSpaceGrouping"
  | "commaDecimalSpaceGrouping"
  | "integer";

export interface ImportProfileColumn {
  name: string;
  dataType: string;
}

/** Versioned import options and schema only; never a path, temporary ID, or row sample. */
export interface ImportProfile {
  version: 1;
  format: DatasetFormat;
  sheetName?: string;
  headerMode?: SpreadsheetHeaderMode;
  dateConvention?: ImportDateConvention;
  numberConvention?: ImportNumberConvention;
  schema: ImportProfileColumn[];
}

export interface ImportProfileTypeChange {
  column: string;
  expected: string;
  actual: string;
}

export interface ImportProfileMismatch {
  code: "importProfileSchemaMismatch";
  missingColumns: string[];
  addedColumns: string[];
  changedTypes: ImportProfileTypeChange[];
}

export interface DatasetPage {
  offset: number;
  rows: Array<Array<string | null>>;
}

export interface DatasetQueryResult {
  /** The engine that answered; the Polars choice sends some queries to DuckDB. */
  engine: DatasetQueryEngine;
  columns: DatasetColumn[];
  rowCount: number;
  offset: number;
  rows: Array<Array<string | null>>;
  truncated: boolean;
}

export type DatasetQueryEngine = "polars" | "duckdb";

interface HistogramBucket {
  lower: number;
  upper: number;
  count: number;
}

interface NumericCorrelation {
  firstColumn: string;
  secondColumn: string;
  coefficient: number | null;
  sampleCount: number;
}

export interface NumericCorrelationMatrix {
  columns: string[];
  pairs: NumericCorrelation[];
  sampledRowCount: number;
  /** PROD-20: rows the sample was drawn from; absent in older projects. */
  rowCount?: number;
  truncated: boolean;
}

interface CategoricalGroup {
  label: string;
  rowCount: number;
  percentage: number;
  isOther: boolean;
}

export interface CategoricalGroupSummary {
  column: string;
  groups: CategoricalGroup[];
  distinctCount: number;
  truncated: boolean;
}

export interface TemporalPeriod {
  period: string;
  rowCount: number;
  percentage: number;
}

export interface TemporalSeriesSummary {
  column: string;
  granularity: "day" | "month" | "year";
  periods: TemporalPeriod[];
  parsedRowCount: number;
  unparsedRowCount: number;
  truncated: boolean;
}

export type TemporalAggregationKind = "sum" | "mean";

interface TemporalAggregationPeriod {
  period: string;
  rowCount: number;
  valueCount: number;
  value: number | null;
}

export interface TemporalAggregationSeries {
  dateColumn: string;
  valueColumn: string;
  aggregation: TemporalAggregationKind;
  granularity: "day" | "month" | "year";
  periods: TemporalAggregationPeriod[];
  parsedRowCount: number;
  unparsedRowCount: number;
  truncated: boolean;
}

interface WrittenNumberText {
  value: string;
  cellCount: number;
}

/** Numbers behind currencies, thousands, percent signs or a few texts; every row was read. */
interface WrittenNumber {
  /** Cells that are no number and would become null. */
  invalidCount: number;
  /** The first of those texts, up to five. */
  invalidExamples: WrittenNumberText[];
  /** A real value and the number it becomes, with a decimal point. */
  sample: { before: string; after: string } | null;
  /** «26,9 %» becomes 0.269. */
  percent: boolean;
}

interface ValueVariantGroup {
  /** The most repeated form, the one the others would become. */
  value: string;
  variants: Array<{ value: string; cellCount: number }>;
}

export interface ColumnProfile {
  name: string;
  dataType: string;
  nullCount: number;
  completenessPercentage: number;
  uniqueCount: number;
  minimum: string | null;
  maximum: string | null;
  mean: number | null;
  emptyCount: number | null;
  minimumLength: number | null;
  maximumLength: number | null;
  averageLength: number | null;
  suggestedType: "boolean" | "integer" | "decimal" | "date" | null;
  typeMatchPercentage: number | null;
  invalidTypeCount: number | null;
  sentinelCount: number | null;
  /** The «sin dato» texts and their cells; they add up to `sentinelCount`. */
  sentinelTexts?: WrittenNumberText[];
  encodingIssueCount: number | null;
  privacySignal: "email" | "phone" | "address" | "identifier" | "name" | null;
  standardDeviation: number | null;
  firstQuartile: number | null;
  median: number | null;
  thirdQuartile: number | null;
  outlierCount: number | null;
  histogram: HistogramBucket[] | null;
  /** Set when every value is a date in one order, or "ambiguous" when day/month and month/day both fit (RV18). */
  dateOrder: "iso" | "dmy" | "mdy" | "ambiguous" | null;
  dateHasTime: boolean | null;
  /** Text values with leading or trailing spaces (UX-01). */
  untrimmedCount: number | null;
  /** Text values written with a decimal comma, «1,5» or «1.234,56» (PROD-04). */
  commaDecimalCount?: number;
  /** Cells like «1.234» of a column where nothing says if the point groups thousands or marks decimals; it stays text. */
  ambiguousThousandsCount?: number;
  /** Values written in more than one way: only capitals, accents or inner spaces differ. */
  writtenNumber?: WrittenNumber;
  valueVariants?: ValueVariantGroup[];
  /** NaN or infinite values left out of the statistics and charts (FUN-43). */
  nonFiniteCount?: number;
}

interface TotalRows {
  count: number;
  exact: boolean;
}

export interface DatasetProfile {
  rowCount: number;
  duplicateRowCount: number;
  nearDuplicateRowCount: number;
  duplicatePercentage: number;
  columns: ColumnProfile[];
  numericCorrelations?: NumericCorrelationMatrix;
  categoricalGroupSummaries?: CategoricalGroupSummary[];
  temporalSeries?: TemporalSeriesSummary[];
  /** How and when it was computed; absent in profiles saved before 2026-11-01. */
  provenance?: ProfileProvenance;
  /** Rows that add up the ones above; `exact` when each one is precisely that sum. */
  totalRows?: TotalRows;
  /** The rules it was computed with; absent in profiles saved before 2026-12-29. */
  rulesVersion?: number;
}

/** Polars in memory, or by blocks with Polars and DuckDB; both read every row. */
interface ProfileProvenance {
  mode: "in_memory" | "by_blocks";
  durationMs: number;
  /** RFC 3339, UTC. */
  computedAt: string;
}

export interface DatasetMutation {
  dataset: DatasetPreview;
  affectedRowCount: number;
}

export interface ColumnRemovalResult {
  dataset: DatasetPreview;
  removedColumnCount: number;
  removedColumns: string[];
  /** Share of empty cells behind «alta nulidad», from the engine (COD-08). */
  thresholdPercentage?: number;
}

interface ColumnRename {
  from: string;
  to: string;
}

export interface ColumnNormalizationResult {
  dataset: DatasetPreview;
  renamedColumnCount: number;
  renames: ColumnRename[];
}

export interface ChangedTextColumn {
  name: string;
  changedCellCount: number;
  /** Non-empty cells that a type conversion left empty. Omitted when 0. */
  nullifiedCellCount?: number;
}

export interface TextCleaningResult {
  dataset: DatasetPreview;
  affectedRowCount: number;
  changedCellCount: number;
  changedColumns: ChangedTextColumn[];
}

export interface PersonalDataMaskResult {
  dataset: DatasetPreview;
  changedCellCount: number;
  changedColumnCount: number;
}

interface HistoryEntryState {
  id: string | null;
  index: number;
  label: string;
  isCurrent: boolean;
  /** Rows of this version; absent when it is not known. */
  rowCount?: number;
}

export interface HistoryState {
  canUndo: boolean;
  canRedo: boolean;
  currentIndex: number;
  entryCount: number;
  entries: HistoryEntryState[];
  snapshotsEnabled: boolean;
  degradedReason: string | null;
  maxEntries: number;
  diskBytes: number;
  diskBudgetBytes: number;
  /** Intermediate versions retired by the limits since the original; omitted when 0. */
  retiredCount?: number;
  /** PROD-10: what the last published change did; absent once the frame moved on. */
  lastChange?: ChangeSummary;
}

/** PROD-10: the common «qué cambió» summary of a Preparar action. */
export interface ChangeSummary {
  nulledCellCount: number;
  removedRowCount: number;
  reversible: boolean;
}

export interface HistoryResult {
  dataset: DatasetPreview;
  history: HistoryState;
  message: string;
}

export interface SnapshotRevisionComparison {
  beforeSnapshotId: string;
  afterSnapshotId: string;
  beforeLabel: string;
  afterLabel: string;
  before: SnapshotRevisionSummary;
  after: SnapshotRevisionSummary;
  deltas: SnapshotRevisionDeltas;
  columns: SnapshotColumnComparison[];
  quality: SnapshotQualityComparison;
}

interface SnapshotRevisionSummary {
  rowCount: number;
  columnCount: number;
  nullCount: number;
  invalidTypeCount: number;
  duplicateRowCount: number;
}

interface SnapshotRevisionDeltas {
  rowCount: number | null;
  columnCount: number | null;
  nullCount: number | null;
  invalidTypeCount: number | null;
  duplicateRowCount: number | null;
}

interface SnapshotColumnComparison {
  name: string;
  comparable: boolean;
  reason: string | null;
  before: SnapshotColumnSummary | null;
  after: SnapshotColumnSummary | null;
  typeChanged: boolean | null;
  nullCountDelta: number | null;
  invalidTypeCountDelta: number | null;
}

interface SnapshotColumnSummary {
  dataType: string;
  nullCount: number;
  invalidTypeCount: number;
}

interface SnapshotQualityComparison {
  configuredRuleCount: number;
  comparableRuleCount: number;
  nonComparableRuleCount: number;
  improvedRuleCount: number;
  degradedRuleCount: number;
  beforePassedRuleCount: number;
  afterPassedRuleCount: number;
  rules: SnapshotQualityRuleComparison[];
}

interface SnapshotQualityRuleComparison {
  ruleIndex: number;
  kind: QualityRuleKind;
  column: string;
  comparable: boolean;
  reason: string | null;
  beforeInvalidCount: number | null;
  afterInvalidCount: number | null;
  beforeInvalidPercentage: number | null;
  afterInvalidPercentage: number | null;
  beforePassed: boolean | null;
  afterPassed: boolean | null;
}

export interface SafeCorrectionsResult {
  dataset: DatasetPreview;
  changedCellCount: number;
  /** Cells rewritten to another form of the same value. */
  mergedCellCount: number;
  affectedRowCount: number;
  removedRowCount: number;
  renamedColumnCount: number;
  renames: ColumnRename[];
  /** Text columns typed as numbers by the same plan (RV18). */
  typedColumnCount: number;
  /** Texts among numbers that became null, in `nullifyColumns`. */
  nullifiedCellCount: number;
  /** Text columns typed as dates by the same plan (RV18). */
  datedColumnCount: number;
  /** Cells filled by the optional imputation of the same plan. */
  imputedCellCount: number;
  /** The column the plan computed as quantity × price, if it added one. */
  lineAmountColumn?: string;
}

/** A text column typed as a date, read in the given order (RV18). */
export interface DateColumnPlan {
  column: string;
  order: "iso" | "dmy" | "mdy";
}

/** One column the plan fills, with the value it receives (RV17). */
interface ImputationPreview {
  column: string;
  value: string;
  cellCount: number;
}

/** What apply_safe_corrections would fill, computed on a copy with the same chain. */
export interface SafeCorrectionsPreview {
  removedRowCount: number;
  imputedCellCount: number;
  imputations: ImputationPreview[];
  sample: CorrectionSample;
  /** Only when they are asked for («Ver» of the duplicates). */
  duplicateExamples?: DuplicateExamples;
}

/** Real repeated rows with how many times each one appears. */
export interface DuplicateExamples {
  columns: string[];
  rows: Array<{ values: Array<string | null>; count: number }>;
}

/** Real rows before and after the plan: the ones it changes first. */
export interface CorrectionSample {
  columns: CorrectionSampleColumn[];
  rows: CorrectionSampleRow[];
}

interface CorrectionSampleColumn {
  name: string;
  beforeType: string;
  afterType: string;
}

interface CorrectionSampleRow {
  /** One-based position in the current dataset. */
  rowNumber: number;
  before: Array<string | null>;
  after: Array<string | null>;
}

export interface SafeCorrectionOptions {
  trimText: boolean;
  normalizeSentinels: boolean;
  normalizeColumnNames: boolean;
  removeDuplicates: boolean;
  /** Conservative imputation (median/mode) in the same revision. */
  imputeMissing?: boolean;
  /** Columns the imputation may fill; omitted means every imputable column. */
  imputeColumns?: string[];
  /** Fully numeric text columns to type (RV18); the engine skips any that is not. */
  castColumns?: string[];
  /** Text columns whose every value is a date in the given order (RV18). */
  dateColumns?: DateColumnPlan[];
  /** Values to rewrite, exactly as listed; compared without the spaces around them. */
  mergeValues?: ValueMerge[];
  /** Columns to type as numbers although their few texts become null. */
  nullifyColumns?: string[];
  /** A new last column, quantity × price, computed after every other step. */
  lineAmount?: LineAmount;
}

/** What a simulation of the proposal runs: also the accents and the totals, which have their own commands. */
export interface SafeCorrectionsPreviewOptions extends SafeCorrectionOptions {
  fixEncoding?: boolean;
  removeTotals?: boolean;
}

export interface LineAmount {
  quantity: string;
  price: string;
  name: string;
}

export interface ValueMerge {
  column: string;
  replacements: Array<{ from: string; to: string }>;
}

/** Explorar (EX01): keeps rows whose value is in `values` or whose number is in `range`. */
export interface ExploreFilter {
  column: string;
  values?: Array<string | null>;
  range?: ExploreRange;
  /** A trend period: `2025`, `2025-03` or `2025-03-09`. */
  period?: string;
}

/** «Personalizar»: anything left out stays automatic. */
export interface ExploreLayout {
  categories?: string[];
  /** What the figures, bars and trend add up. */
  metric?: ReportMetric;
  /** The column of the distribution while the metric counts rows. */
  measure?: string;
  date?: string;
  /** Bar charts that show every value. */
  expanded?: string[];
}

/** The columns each kind of chart accepts. */
interface ExploreOptions {
  categories: string[];
  measures: string[];
  /** By importance; the natural figure of a column goes before its other one. */
  metrics: ReportMetric[];
  dates: string[];
  /** UX-09: text columns that look like dates. */
  textDates: string[];
}

interface ExploreRange {
  min: number;
  max: number;
  /** `[min, max)`: every histogram bin but the last one. */
  exclusiveMax?: boolean;
}

export interface ExplorePanel {
  rowCount: number;
  totalRowCount: number;
  /** The one asked for or proposed, already resolved. */
  metric: ReportMetric;
  kpis: ExploreKpi[];
  categories: ExploreCategoryChart[];
  histogram: ExploreHistogram | null;
  trend: ExploreTrend | null;
  options: ExploreOptions;
  /** Of the metric, over every row; absent while there are filters. */
  checks?: DataCheck[];
}

export interface ExploreKpi {
  kind: "count" | "sum" | "median" | "mean";
  column: string | null;
  value: number | null;
  /** The figure is a year: written without thousands separator. */
  year?: boolean;
  /** FUN-78: rows without a usable number, left out of a median or mean. */
  ignoredCount?: number;
  /** «nov 2025: -7 % vs oct», between the last two whole periods. */
  change?: string;
}

export interface ExploreCategoryChart {
  column: string;
  bars: ExploreBar[];
  otherCount: number;
  /** The metric of those rows; absent while it counts rows. */
  otherAmount?: number;
  distinctCount: number;
}

interface ExploreBar {
  value: string | null;
  count: number;
  /** The metric of the bar; absent while it counts rows or without numbers. */
  amount?: number;
}

interface ExploreHistogram {
  column: string;
  bins: ExploreBin[];
  /** FUN-78: filtered rows without a usable number, in no bin. */
  ignoredCount: number;
  /** TXT-06: whole-number bins; every bin but the last excludes `upper`. */
  integer: boolean;
}

interface ExploreBin {
  lower: number;
  upper: number;
  count: number;
}

interface ExploreTrend {
  column: string;
  granularity: "day" | "month" | "year";
  points: ExplorePoint[];
  /** «dic 2011 solo llega al día 9», «Sin fecha: 98 % de las filas». */
  notes?: string[];
}

export interface ExplorePoint {
  period: string;
  count: number;
  /** As in the bars. */
  amount?: number;
}

/** «Diseñar el informe»: the pages Columnia can draw for Power BI. */
export type ReportTemplate = "summary" | "evolution" | "categories" | "detail";

/** The colours of the page; the engine says which ones each holds. */
export type ReportPalette = "green" | "blue" | "graphite" | "warm";

export interface ReportPaletteColors {
  id: ReportPalette;
  high: string;
  low: string;
  main: string;
  desk: string;
  edge: string;
  series: string[];
}

export type ReportMetric =
  | { kind: "rows" }
  | { kind: "sum"; column: string }
  | { kind: "average"; column: string };

/** What the person chose; anything left out is proposed by Columnia. */
export interface ReportRequest {
  template: ReportTemplate;
  metric?: ReportMetric;
  date?: string;
  categories?: string[];
}

/** A complete design, as the preview resolved it: the project is made from it. */
export interface ReportDesign {
  template: ReportTemplate;
  metric: ReportMetric;
  date: string | null;
  categories: string[];
  /** The rest of the measures, which only the summary shows. */
  otherMetrics: ReportMetric[];
  tableColumns: string[];
  /** The name the person gave the report; `null` uses the one of the page. */
  title: string | null;
  palette: ReportPalette;
}

export interface ReportPoint {
  /** `null` for rows without a value («En blanco» in Power BI). */
  label: string | null;
  value: number;
}

/** How a chart writes its figures: in units, thousands or millions. */
export interface FigureFormat {
  unit: number;
  decimals: number;
}

type ReportVisualContent =
  | { kind: "header" }
  /** `change` compares the last two whole periods: «dic 2025: +12 % vs nov». `main` is the measure of the page. */
  | { kind: "card"; value: number | null; format: FigureFormat; change: string | null; main: boolean }
  /** `lowest` is the smallest value of every bar, also of those left out. */
  | { kind: "bars"; items: ReportPoint[]; moreCount: number; lowest: number; even: boolean; format: FigureFormat }
  | { kind: "share"; items: ReportPoint[] }
  /** Every measure by category, after its name and `share`; `share` is the part of the rows, from 0 to 1. */
  | { kind: "breakdown"; columns: string[]; rows: { label: string; share: number; values: (number | null)[] }[]; moreCount: number; formats: FigureFormat[] }
  | { kind: "columns"; items: ReportPoint[]; format: FigureFormat }
  /** `even`: it hardly changes, so it is a line with its points and not a block. */
  | { kind: "line"; items: ReportPoint[]; even: boolean; format: FigureFormat }
  | { kind: "slicer"; values: string[]; moreCount: number }
  | { kind: "table"; columns: string[]; numeric: boolean[]; rows: (string | null)[][] };

/** What the data say of a visual: «Casi igual todos los meses: de 49,94 a 50,01». */
export type ReportNote =
  | { kind: "text"; text: string }
  | { kind: "range"; before: string; from: number; to: number; decimals: number };

/** What of the design a visual shows, so it can be changed on it. */
export type ReportEdit = "title" | "category" | "date" | "metric";

export interface ReportVisual {
  id: string;
  /** Short name of what is shown: «Total por ciudad». */
  title: string;
  /** How it is calculated: «Suma, de mayor a menor». */
  subtitle: string | null;
  notes: ReportNote[];
  x: number;
  y: number;
  width: number;
  height: number;
  /** The category it compares or filters by. */
  column: string | null;
  edits: ReportEdit[];
  content: ReportVisualContent;
}

/** What in the data can make a figure mislead; every row was read. */
export interface DataCheck {
  kind: "extremes" | "codes" | "zeros" | "negatives" | "rareNegatives" | "repeated" | "few" | "misplaced" | "duplicates";
  column: string | null;
  /** The rows it speaks of. */
  count: number;
  /** Whether the figure is an average; else a sum. */
  average: boolean;
  /** The largest extreme, the code, the part of zeros or what the negatives add up to. */
  value: number | null;
  /** Almost every value stays under this one. */
  usual: number | null;
  /** The figure as shown and without those rows. */
  figure: number | null;
  without: number | null;
  /** "repeated": the column whose rows carry the same amount. "few": the value of `column` whose average comes from few rows. "misplaced": the column the values seem to belong to. */
  key: string | null;
  /** "few" over several groups: all of them. "misplaced": some of the values. */
  names?: string[];
  /** "few" over several groups: the fewest rows of one; `count` is the most. */
  fewest?: number;
}

export interface ReportPreview {
  checks: DataCheck[];
  design: ReportDesign;
  width: number;
  height: number;
  /** Empty when `unavailable` says what the template lacks. */
  visuals: ReportVisual[];
  unavailable: string | null;
  /** Columns the summary has no place for. */
  leftOut: string[];
  /** The region of Windows, whose separators Power BI writes figures with; the preview always writes Spanish. */
  locale: string;
  options: ReportOptions;
}

interface ReportOptions {
  measures: string[];
  /** As in Gráficos. */
  metrics: ReportMetric[];
  dates: string[];
  categories: string[];
  /** Text columns that look like dates: Limpiar can turn them into dates. */
  textDates: string[];
  /** Text columns that hold numbers: as text, Power BI cannot add them up. */
  textNumbers: string[];
  palettes: ReportPaletteColors[];
}

export interface PowerBiReport {
  folderName: string;
  fileName: string;
  /** False when Power BI Desktop is not installed. */
  opened: boolean;
}
