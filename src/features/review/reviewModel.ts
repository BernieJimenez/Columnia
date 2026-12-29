import type {
  DatasetPage,
  DatasetPreview,
  DatasetProfile,
  DatasetQueryEngine,
  OperationProgress,
} from "../../bridge";
import type { ReadyDatasetStatus } from "../load/loadModel";

export const PAGE_SIZE = 50;
export const QUERY_ENGINE_STORAGE_KEY = "columnia.review-query-engine";
export const ANALYSIS_SAMPLE_ROW_OPTIONS = [10_000, 50_000, 100_000] as const;
export type AnalysisSampleRows = (typeof ANALYSIS_SAMPLE_ROW_OPTIONS)[number];
export const DEFAULT_ANALYSIS_SAMPLE_ROWS: AnalysisSampleRows = 100_000;
export const ANALYSIS_SAMPLE_ROWS_STORAGE_KEY = "columnia.analysis-sample-rows";

const QUERY_ENGINES: readonly DatasetQueryEngine[] = ["polars", "duckdb"];

export function isDatasetQueryEngine(
  value: string | null | undefined,
): value is DatasetQueryEngine {
  return value != null && QUERY_ENGINES.includes(value as DatasetQueryEngine);
}

function defaultStorage(): Storage | undefined {
  if (typeof window === "undefined") return undefined;

  try {
    return window.localStorage;
  } catch {
    return undefined;
  }
}

export function readQueryEnginePreference(
  storage: Storage | undefined = defaultStorage(),
): DatasetQueryEngine {
  try {
    const stored = storage?.getItem(QUERY_ENGINE_STORAGE_KEY);
    return isDatasetQueryEngine(stored) ? stored : "polars";
  } catch {
    return "polars";
  }
}

export function writeQueryEnginePreference(
  engine: DatasetQueryEngine,
  storage: Storage | undefined = defaultStorage(),
): void {
  try {
    storage?.setItem(QUERY_ENGINE_STORAGE_KEY, engine);
  } catch {
    // A restricted storage context must not make the interface unusable.
  }
}

export function isAnalysisSampleRows(value: number | null | undefined): value is AnalysisSampleRows {
  return value !== null && value !== undefined && ANALYSIS_SAMPLE_ROW_OPTIONS.includes(value as AnalysisSampleRows);
}

export function readAnalysisSampleRowsPreference(
  storage: Storage | undefined = defaultStorage(),
): AnalysisSampleRows {
  try {
    const stored = Number(storage?.getItem(ANALYSIS_SAMPLE_ROWS_STORAGE_KEY));
    return isAnalysisSampleRows(stored) ? stored : DEFAULT_ANALYSIS_SAMPLE_ROWS;
  } catch {
    return DEFAULT_ANALYSIS_SAMPLE_ROWS;
  }
}

export function writeAnalysisSampleRowsPreference(
  sampleRows: AnalysisSampleRows,
  storage: Storage | undefined = defaultStorage(),
): void {
  try {
    storage?.setItem(ANALYSIS_SAMPLE_ROWS_STORAGE_KEY, String(sampleRows));
  } catch {
    // A restricted storage context must not make the interface unusable.
  }
}

export type ProfileStatus =
  | { kind: "idle" }
  | { kind: "loading"; progress: OperationProgress; cancelRequested: boolean; cancellationError?: string }
  | { kind: "cancelled" }
  | { kind: "ready"; profile: DatasetProfile }
  | { kind: "error"; message: string };

/**
 * Text columns whose values are, at least 90 %, numbers with a decimal comma:
 * the profile does not read them as numbers, so Review suggests the import
 * convention (PROD-04). The columns Limpiar already offers to convert are left out.
 */
export function commaDecimalColumns(profile: DatasetProfile): string[] {
  return profile.columns
    .filter((column) => {
      if (column.writtenNumber) return false;
      const count = column.commaDecimalCount ?? 0;
      const filled = profile.rowCount - column.nullCount - (column.emptyCount ?? 0);
      return count > 0 && filled > 0 && count * 100 >= filled * 90;
    })
    .map((column) => column.name);
}

/**
 * The one decimal convention the import profile offers for these columns,
 * named as Cargar names it, so Review can point to the exact setting.
 */
export const COMMA_DECIMAL_SETTING = "Decimal coma · miles punto";

/** A duration as «menos de 1 s», seconds with one decimal, or minutes and seconds. */
function profileDuration(milliseconds: number): string {
  if (milliseconds < 1_000) return "menos de 1 s";
  const seconds = milliseconds / 1_000;
  if (seconds < 60) return `${seconds.toLocaleString("es-ES", { maximumFractionDigits: 1 })} s`;
  const minutes = Math.floor(seconds / 60);
  const rest = Math.round(seconds - minutes * 60);
  return rest === 0 ? `${minutes} min` : `${minutes} min ${rest} s`;
}

/**
 * How the profile was computed, in one sentence (2026-11-01): every row, the
 * engine, how long it took and when. Null for profiles saved before it was
 * recorded.
 */
export function profileProvenanceText(profile: DatasetProfile): string | null {
  const provenance = profile.provenance;
  if (!provenance) return null;
  const rows = profile.rowCount === 1 ? "la única fila" : `las ${profile.rowCount.toLocaleString("es-ES")} filas`;
  const engine = provenance.mode === "by_blocks"
    ? "por bloques, con Polars y DuckDB"
    : "en memoria, con Polars";
  const computedAt = new Date(provenance.computedAt);
  const time = Number.isNaN(computedAt.getTime())
    ? ""
    : ` a las ${computedAt.toLocaleTimeString("es-ES", { hour: "2-digit", minute: "2-digit" })}`;
  const sentence = `Perfil de ${rows} ${engine}, en ${profileDuration(provenance.durationMs)}${time}`;
  // «a. m.» already ends in a full stop: a second one would read «a. m..».
  return sentence.endsWith(".") ? sentence : `${sentence}.`;
}

/**
 * Decimal columns with NaN or infinite values, which the statistics and
 * charts leave out (FUN-43), as «name: count».
 */
export function nonFiniteColumns(profile: DatasetProfile): Array<{ name: string; count: number }> {
  return profile.columns
    .filter((column) => (column.nonFiniteCount ?? 0) > 0)
    .map((column) => ({ name: column.name, count: column.nonFiniteCount ?? 0 }));
}

export function beginProfileAnalysis(): ProfileStatus {
  return {
    kind: "loading",
    progress: { operation: "profile", stage: "Iniciando análisis", percent: 0 },
    cancelRequested: false,
  };
}

export function updateProfileProgress(
  current: ProfileStatus,
  progress: OperationProgress,
): ProfileStatus {
  if (current.kind !== "loading" || progress.percent < current.progress.percent) {
    return current;
  }
  return { ...current, progress: { ...progress, percent: Math.min(100, progress.percent) } };
}

export function requestProfileCancellation(current: ProfileStatus): ProfileStatus {
  return current.kind === "loading"
    ? { ...current, cancelRequested: true, cancellationError: undefined }
    : current;
}

export function recoverProfileCancellationFailure(
  current: ProfileStatus,
  message: string,
): ProfileStatus {
  return current.kind === "loading"
    ? { ...current, cancelRequested: false, cancellationError: message }
    : current;
}

export function beginPageLoad(current: ReadyDatasetStatus): ReadyDatasetStatus {
  return { ...current, pageLoading: true, pageError: undefined };
}

export function completePageLoad(
  previous: ReadyDatasetStatus,
  page: DatasetPage,
): ReadyDatasetStatus {
  return {
    kind: "ready",
    dataset: { ...previous.dataset, rows: page.rows },
    pageOffset: page.offset,
    pageLoading: false,
  };
}

export function failPageLoad(
  previous: ReadyDatasetStatus,
  message: string,
): ReadyDatasetStatus {
  return { ...previous, pageLoading: false, pageError: message };
}

export function previousPageOffset(pageOffset: number): number {
  return Math.max(0, pageOffset - PAGE_SIZE);
}

export function nextPageOffset(pageOffset: number): number {
  return pageOffset + PAGE_SIZE;
}

export function normalizePageOffset(pageOffset: number, rowCount: number): number {
  if (!Number.isSafeInteger(pageOffset) || !Number.isSafeInteger(rowCount) || pageOffset <= 0 || rowCount <= 0) {
    return 0;
  }
  const lastPageOffset = Math.floor((rowCount - 1) / PAGE_SIZE) * PAGE_SIZE;
  return Math.min(Math.floor(pageOffset / PAGE_SIZE) * PAGE_SIZE, lastPageOffset);
}

export function pageRange(dataset: DatasetPreview, pageOffset: number) {
  const end = pageOffset + dataset.rows.length;
  return {
    end,
    hasPrevious: pageOffset > 0,
    hasNext: end < dataset.rowCount,
  };
}
