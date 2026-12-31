import type {
  DatasetPreview,
  DatasetImportSchemaPreview,
  DatasetSourceInspection,
  DelimitedHeaderModePreview,
  DelimitedHeaderReview,
  ImportDateConvention,
  ImportNumberConvention,
  ImportProfile,
  ImportProfileMismatch,
  OperationProgress,
  SpreadsheetHeaderMode,
} from "../../bridge";
import { importProfileApplicability } from "./importProfile";
import { toBridgeError } from "../../bridge/errors";

export type ReadyDatasetStatus = {
  kind: "ready";
  dataset: DatasetPreview;
  pageOffset: number;
  pageLoading: boolean;
  pageError?: string;
};

export type DatasetStatus =
  | { kind: "empty" }
  | {
      kind: "loading";
      progress: OperationProgress;
      cancelRequested: boolean;
      cancellationError?: string;
      previous?: ReadyDatasetStatus;
    }
  | ReadyDatasetStatus
  | { kind: "error"; message: string };

export type LoadInspectionState =
  | { kind: "idle" }
  | { kind: "inspecting"; origin?: "file" | "database" }
  | { kind: "workbook_inspecting"; source: DatasetSourceInspection }
  | { kind: "selection_cancelling"; source: DatasetSourceInspection }
  | {
      kind: "selection_cancellation_failed";
      source: DatasetSourceInspection;
      message: string;
      cancelPending: boolean;
      discardPending: boolean;
    }
  | { kind: "resource_preflight"; source: DatasetSourceInspection }
  | {
      kind: "sheet";
      source: DatasetSourceInspection;
      selectedSheetId: string;
      headerMode: SpreadsheetHeaderMode;
      dateConvention: ImportDateConvention;
      numberConvention: ImportNumberConvention;
      suggestedProfile: ImportProfile | null;
      savedProfile: ImportProfile | null;
      profileCanBeApplied: boolean;
      useSavedProfile: boolean;
      headerReview?: DelimitedHeaderReview | null;
      headerReviewLoading?: boolean;
      schemaPreview?: DatasetImportSchemaPreview | null;
      schemaPreviewLoading?: boolean;
      schemaPreviewError?: string | null;
      /** Being checked to load without asking; the dialog stays closed meanwhile. */
      direct?: boolean;
      error: string | null;
    }
  | {
      kind: "profile_review";
      source: DatasetSourceInspection;
      profile: ImportProfile;
    }
  | {
      kind: "schema_mismatch";
      source: DatasetSourceInspection;
      profile: ImportProfile;
      mismatch: ImportProfileMismatch;
      sheetId: string | null;
      headerMode: SpreadsheetHeaderMode | null;
    }
  | { kind: "error"; message: string };

export type SheetSelectionAction =
  | { kind: "sheet_changed"; sheetId: string }
  | { kind: "header_mode_changed"; headerMode: SpreadsheetHeaderMode }
  | { kind: "date_convention_changed"; value: ImportDateConvention }
  | { kind: "number_convention_changed"; value: ImportNumberConvention }
  | { kind: "profile_toggled"; useProfile: boolean }
  | { kind: "confirmed" }
  | { kind: "cancelled" };

export type ProfileReviewAction =
  | { kind: "use_profile" }
  | { kind: "use_defaults" }
  | { kind: "cancelled" };

export type SchemaMismatchAction = { kind: "import_new_schema" } | { kind: "cancelled" };

export type ResourcePreflightAction = { kind: "confirmed" } | { kind: "cancelled" };

export function needsResourcePreflight(source: DatasetSourceInspection): boolean {
  const meaningfulFileSize = 64 * 1024 * 1024;
  return source.resourceEstimate.processingPath === "sourceBacked" ||
    source.fileSizeBytes >= meaningfulFileSize || source.isCompressedContainer;
}

/** Marks an inspection that may load on its own when nothing in it is doubtful. */
export function directLoadInspection(inspection: LoadInspectionState): LoadInspectionState {
  return inspection.kind === "sheet" ? { ...inspection, direct: true } : inspection;
}

/** A doubt appeared: the dialog opens. */
export function reviewLoadInspection(current: LoadInspectionState): LoadInspectionState {
  return current.kind === "sheet" ? { ...current, direct: false } : current;
}

/** null: not a direct load; «wait»: still reading; «load»: no doubts; «review»: ask. */
export function directLoadDecision(inspection: LoadInspectionState): "wait" | "load" | "review" | null {
  if (inspection.kind !== "sheet" || !inspection.direct) return null;
  const { source, headerReview, schemaPreview } = inspection;
  const excel = source.format === "excel";
  const delimited = source.format === "csv" || source.format === "tsv";
  // A workbook is always a compressed container: only its size and path count.
  if (inspection.error || inspection.schemaPreviewError || inspection.profileCanBeApplied
    || needsResourcePreflight(excel ? { ...source, isCompressedContainer: false } : source)
    || (excel && (source.sheets.length !== 1 || source.sheets.some((sheet) => sheet.hidden)))) return "review";
  if (delimited) {
    if (inspection.headerReviewLoading || !headerReview) return "wait";
    if (delimitedDoubt(headerReview)) return "review";
  }
  if (inspection.schemaPreviewLoading || !schemaPreview) return "wait";
  if (schemaPreview.schemaMismatch || schemaPreview.unconvertedColumns?.length || schemaPreview.titleRowCount) return "review";
  if (excel && (schemaPreview.rowCount === 0 || headerDoubt(schemaPreview.columns.map((column) => column.name)))) return "review";
  return "load";
}

// U+FFFD, or UTF-8 read as a single-byte encoding («Ã©», «Â°», «â€“»).
const BROKEN_TEXT = /\uFFFD|[ÃÂ][\s\S]|â€/;
const NUMBER_OR_DATE = /^(?=.*\d)[-+$€%.,\s\d]+$|^\d{1,4}[-/.]\d{1,2}[-/.]\d{1,4}([ T].*)?$/;
const DECIMAL_COMMA = /^[-+]?(\d{1,3}(\.\d{3})+|\d+),\d+$/;

/** A header that is empty, repeated, a value or a name the engine made up. */
function headerDoubt(names: ReadonlyArray<string | null | undefined>): boolean {
  const all = names.map((name) => (name ?? "").trim().toLowerCase());
  return all.length === 0 || all.some((name, index) => {
    // Repeated names reach here renamed: `a_duplicated_0` (CSV) or `a_2` (Excel).
    const repeated = /^(.+)_\d+$/.exec(name)?.[1];
    return !name || all.indexOf(name) !== index || (repeated !== undefined && all.includes(repeated))
      || /^column_\d+(_\d+)?$|_duplicated_\d+$/.test(name) || NUMBER_OR_DATE.test(name) || BROKEN_TEXT.test(names[index] ?? "");
  });
}

/** Most values of some column are numbers written with a decimal comma. */
export function usesDecimalComma({ columns, rows }: DelimitedHeaderModePreview): boolean {
  return columns.some((_, index) => {
    const values = rows.map((row) => row[index]?.replace(/[$€%\s]/g, "")).filter(Boolean) as string[];
    return values.filter((value) => DECIMAL_COMMA.test(value)).length * 2 > values.length;
  });
}

/**
 * Limpiar reads decimal commas on its own, so they are no reason to ask. Only
 * a column where every comma could also group thousands («1,234») still is.
 */
function hasUnsettledComma({ columns, rows }: DelimitedHeaderModePreview): boolean {
  return columns.some((_, index) => {
    const values = rows.map((row) => row[index]?.trim()).filter(Boolean) as string[];
    const unsettled = values.filter((value) => /^[-+]?[1-9]\d{0,2},\d{3}$/.test(value)).length;
    const settled = values.some((value) => !/^[-+]?(\d+|[1-9]\d{0,2},\d{3})$/.test(value) && /^[-+(]?[\d.,]+\)?$/.test(value));
    return unsettled * 2 > values.length && !settled;
  });
}

/** Limpiar repairs «BogotÃ¡» in a cell, but not in a name nor what is already lost (U+FFFD). */
function delimitedDoubt({ firstRow, generated }: DelimitedHeaderReview): boolean {
  const names = firstRow.columns.map((column) => column.name);
  // One column usually means the separator was not detected.
  return names.length < 2 || firstRow.rows.length === 0 || headerDoubt(names)
    // The header row as written, before the engine renames anything.
    || headerDoubt(generated.rows[0] ?? [])
    || looksLikeTitleRow(firstRow.columns)
    || firstRow.rows.some((row) => row.some((cell) => cell?.includes("\uFFFD")))
    || hasUnsettledComma(firstRow);
}

export function beginDatasetLoad(current: DatasetStatus): DatasetStatus {
  return {
    kind: "loading",
    progress: { operation: "load", stage: "Preparando carga", percent: 0 },
    cancelRequested: false,
    previous: current.kind === "ready" ? current : undefined,
  };
}

export function updateDatasetLoadProgress(
  current: DatasetStatus,
  progress: OperationProgress,
): DatasetStatus {
  return current.kind === "loading" ? { ...current, progress } : current;
}

export function requestDatasetLoadCancellation(current: DatasetStatus): DatasetStatus {
  return current.kind === "loading"
    ? { ...current, cancelRequested: true, cancellationError: undefined }
    : current;
}

export function recoverDatasetLoadCancellationFailure(
  current: DatasetStatus,
  message: string,
): DatasetStatus {
  return current.kind === "loading"
    ? { ...current, cancelRequested: false, cancellationError: message }
    : current;
}

export function restoreDatasetAfterLoadFailure(current: DatasetStatus): DatasetStatus {
  return current.kind === "loading" ? current.previous ?? { kind: "empty" } : current;
}

export function createReadyDatasetStatus(dataset: DatasetPreview): ReadyDatasetStatus {
  return { kind: "ready", dataset, pageOffset: 0, pageLoading: false };
}

/** PROD-19: the default sheet, or the first visible one when it is hidden. */
function defaultVisibleSheetId(source: DatasetSourceInspection): string {
  const preferred = source.sheets.find((sheet) => sheet.id === source.defaultSheetId);
  if (preferred && !preferred.hidden) return preferred.id;
  return source.sheets.find((sheet) => !sheet.hidden)?.id ?? source.defaultSheetId ?? source.sheets[0]?.id ?? "";
}

/**
 * PROD-19: with «primera fila» as headers, only the first column has a name and
 * the rest got generated ones: that row is most likely a title above the table.
 */
export function looksLikeTitleRow(columns: ReadonlyArray<{ name: string }>): boolean {
  if (columns.length < 2) return false;
  const generated = (name: string) => /^column_\d+$/.test(name);
  return !generated(columns[0]?.name ?? "column_1") && columns.slice(1).every((column) => generated(column.name));
}

const TEXT_TYPES = new Set(["string", "str", "utf8", "varchar"]);
// Whole words of a column name that usually hold a date. Plurals such as
// «dias» are left out on purpose: they tend to be counts, not dates.
const DATE_NAME_WORDS = new Set(["fecha", "fechas", "fec", "date", "dates", "datetime", "timestamp", "dt", "dia", "day", "mes", "month"]);

function columnNameWords(name: string): string[] {
  return name
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .toLowerCase()
    .split(/[^a-z0-9]+/)
    .filter(Boolean);
}

/**
 * Text columns whose name suggests a date (`fecha_alta`, `f_pago`,
 * `created_at`, `OrderDate`): with dates left as «Sin definir» they load as
 * text, and the import dialog says so before loading.
 */
export function dateLikeTextColumns(columns: ReadonlyArray<{ name: string; dataType: string }>): string[] {
  return columns
    .filter((column) => TEXT_TYPES.has(column.dataType.trim().toLowerCase()))
    .filter((column) => {
      const words = columnNameWords(column.name);
      if (words.some((word) => DATE_NAME_WORDS.has(word))) return true;
      // `f_alta`, `fh_pago`: a leading abbreviation of «fecha».
      if (words.length > 1 && (words[0] === "f" || words[0] === "fh")) return true;
      // `created_at`, `updatedAt`.
      return words.length > 1 && words.at(-1) === "at";
    })
    .map((column) => column.name);
}

export function workbookInspection(
  source: DatasetSourceInspection,
  savedProfile: ImportProfile | null = null,
): LoadInspectionState {
  const applicability = savedProfile
    ? importProfileApplicability(savedProfile, source)
    : null;
  const applicableProfile = applicability?.kind === "applicable" ? applicability : null;
  const profileCanBeApplied = applicableProfile !== null;
  const sameFormatProfile = savedProfile?.format === source.format ? savedProfile : null;
  const canApplyConventions =
    (source.format === "csv" || source.format === "tsv") &&
    source.resourceEstimate.processingPath !== "sourceBacked";
  return {
    kind: "sheet",
    source,
    selectedSheetId: applicableProfile && applicableProfile.sheetId !== null
      ? applicableProfile.sheetId
      : defaultVisibleSheetId(source),
    headerMode: applicableProfile && applicableProfile.headerMode !== null
      ? applicableProfile.headerMode
      : "firstRow",
    dateConvention: applicableProfile && canApplyConventions
      ? savedProfile?.dateConvention ?? "unresolved"
      : "unresolved",
    numberConvention: applicableProfile && canApplyConventions
      ? savedProfile?.numberConvention ?? "unresolved"
      : "unresolved",
    suggestedProfile: sameFormatProfile,
    savedProfile: profileCanBeApplied ? savedProfile : null,
    profileCanBeApplied,
    useSavedProfile: profileCanBeApplied,
    error: null,
  };
}

export function delimitedHeaderInspection(
  source: DatasetSourceInspection,
  savedProfile: ImportProfile | null = null,
): LoadInspectionState {
  const inspection = workbookInspection(source, savedProfile);
  if (inspection.kind !== "sheet") return inspection;
  return {
    ...inspection,
    selectedSheetId: "",
    headerReview: null,
    headerReviewLoading: true,
  };
}

export function completeDelimitedHeaderReview(
  current: LoadInspectionState,
  preview: DelimitedHeaderReview,
): LoadInspectionState {
  if (current.kind !== "sheet" || current.source.format === "excel") return current;
  return { ...current, headerReview: preview, headerReviewLoading: false, error: null };
}

export function beginDelimitedHeaderReview(current: LoadInspectionState): LoadInspectionState {
  if (current.kind !== "sheet" || current.source.format === "excel") return current;
  return { ...current, headerReview: null, headerReviewLoading: true, error: null };
}

export function beginSchemaPreview(current: LoadInspectionState): LoadInspectionState {
  if (current.kind !== "sheet") return current;
  return { ...current, schemaPreview: null, schemaPreviewLoading: true, schemaPreviewError: null };
}

export function completeSchemaPreview(
  current: LoadInspectionState,
  preview: DatasetImportSchemaPreview,
): LoadInspectionState {
  if (current.kind !== "sheet") return current;
  return { ...current, schemaPreview: preview, schemaPreviewLoading: false, schemaPreviewError: null };
}

export function failSchemaPreview(current: LoadInspectionState, message: string): LoadInspectionState {
  if (current.kind !== "sheet") return current;
  return { ...current, schemaPreview: null, schemaPreviewLoading: false, schemaPreviewError: message };
}

export function updateSheetSelection(
  current: LoadInspectionState,
  action: Exclude<SheetSelectionAction, { kind: "confirmed" } | { kind: "cancelled" }>,
): LoadInspectionState {
  if (current.kind !== "sheet") return current;
  const resetSchemaPreview = {
    schemaPreview: null,
    schemaPreviewLoading: false,
    schemaPreviewError: null,
  };
  if (action.kind === "sheet_changed") {
    return { ...current, ...resetSchemaPreview, selectedSheetId: action.sheetId, useSavedProfile: false };
  }
  if (action.kind === "header_mode_changed") {
    return { ...current, ...resetSchemaPreview, headerMode: action.headerMode, useSavedProfile: false };
  }
  if (action.kind === "date_convention_changed") {
    return { ...current, ...resetSchemaPreview, dateConvention: action.value };
  }
  if (action.kind === "number_convention_changed") {
    return { ...current, ...resetSchemaPreview, numberConvention: action.value };
  }
  if (action.useProfile && current.profileCanBeApplied && current.savedProfile) {
    const applicability = importProfileApplicability(current.savedProfile, current.source);
    if (applicability.kind === "applicable") {
      return {
        ...current,
        ...resetSchemaPreview,
        selectedSheetId: applicability.sheetId ?? current.selectedSheetId,
        headerMode: applicability.headerMode ?? current.headerMode,
        dateConvention: current.savedProfile.dateConvention ?? "unresolved",
        numberConvention: current.savedProfile.numberConvention ?? "unresolved",
        useSavedProfile: true,
      };
    }
  }
  return { ...current, ...resetSchemaPreview, useSavedProfile: false };
}

export function schemaMismatchInspection(
  source: DatasetSourceInspection,
  profile: ImportProfile,
  mismatch: ImportProfileMismatch,
  sheetId: string | null,
  headerMode: SpreadsheetHeaderMode | null,
): LoadInspectionState {
  return { kind: "schema_mismatch", source, profile, mismatch, sheetId, headerMode };
}

export function setLoadInspectionError(
  current: LoadInspectionState,
  message: string,
): LoadInspectionState {
  return current.kind === "sheet"
    ? { ...current, error: message }
    : { kind: "error", message };
}

export { LEGACY_ENCODING_PREFIX } from "../../bridge/errors";

/**
 * The decoded example that follows the prefix ("" when the engine found the
 * byte after the sample), or null when the message is an ordinary error.
 * PROD-08: decided by the bridge error's code.
 */
export function legacyEncodingExample(message: string | null | undefined): string | null {
  if (message == null) return null;
  const error = toBridgeError(message);
  return error.code === "legacyEncoding" ? error.example : null;
}
