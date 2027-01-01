import { invoke } from "@tauri-apps/api/core";
import { expectShape } from "./shape";
import { progressChannel, type ProgressHandler } from "./progress";
import type {
  DatasetMutation,
  ColumnRemovalResult,
  ColumnNormalizationResult,
  TextCleaningResult,
  PersonalDataMaskResult,
  HistoryState,
  HistoryResult,
  SafeCorrectionsResult,
  SafeCorrectionsPreview,
  SafeCorrectionOptions,
  SafeCorrectionsPreviewOptions,
  TransformRecipe,
  ReusableTaskExceptionPolicy,
  SavedRecipe,
  LoadedRecipe,
  RecipeExportOptions,
  TransformRecipeResult,
} from "./contracts";
import type { DatasetColumn } from "./dataset-contracts";

export function removeDuplicates(): Promise<DatasetMutation> {
  return invoke<DatasetMutation>("remove_duplicates");
}

export function removeNearDuplicates(): Promise<DatasetMutation> {
  return invoke<DatasetMutation>("remove_near_duplicates");
}

export function removeEmptyRows(): Promise<DatasetMutation> {
  return invoke<DatasetMutation>("remove_empty_rows");
}

/** «TOTAL», «Subtotal marzo»: rows that add up the ones above. */
export function removeTotalRows(): Promise<DatasetMutation> {
  return invoke<DatasetMutation>("remove_total_rows");
}

export function enableRowAudit(): Promise<DatasetMutation> {
  return invoke<DatasetMutation>("enable_row_audit");
}

export function removeConstantColumns(): Promise<ColumnRemovalResult> {
  return invoke<ColumnRemovalResult>("remove_constant_columns");
}

export function removeEmptyColumns(): Promise<ColumnRemovalResult> {
  return invoke<ColumnRemovalResult>("remove_empty_columns");
}

export function removeHighNullColumns(): Promise<ColumnRemovalResult> {
  return invoke<ColumnRemovalResult>("remove_high_null_columns");
}

export function removeIdentifierColumns(): Promise<ColumnRemovalResult> {
  return invoke<ColumnRemovalResult>("remove_identifier_columns");
}

export function removePersonalColumns(): Promise<ColumnRemovalResult> {
  return invoke<ColumnRemovalResult>("remove_personal_columns");
}

export function maskPersonalValues(): Promise<PersonalDataMaskResult> {
  return invoke<PersonalDataMaskResult>("mask_personal_values");
}

export function normalizeColumnNames(): Promise<ColumnNormalizationResult> {
  return invoke<ColumnNormalizationResult>("normalize_column_names");
}

export function trimTextValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("trim_text_values");
}

export function normalizeTextValues(
  columns: string[],
  removeAccents: boolean,
): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("normalize_text_values", { columns, removeAccents });
}

export function parseDateValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("parse_date_values");
}

export function castNumericValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("cast_numeric_values");
}

export function normalizeSentinelValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("normalize_sentinel_values");
}

export function normalizeBooleanValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("normalize_boolean_values");
}

export function fixEncodingValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("fix_encoding_values");
}

export function nullifyInvalidTypeValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("nullify_invalid_type_values");
}

export function imputeMissingValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("impute_missing_values");
}

export function imputeCategoricalValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("impute_categorical_values");
}

export function imputeOutlierValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("impute_outlier_values");
}

export function capOutlierValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("cap_outlier_values");
}

export function dropOutlierValues(): Promise<TextCleaningResult> {
  return invoke<TextCleaningResult>("drop_outlier_values");
}

/** Simulates exactly what these options would apply, on a copy; publishes nothing (RV17). */
export function previewSafeCorrections(options: SafeCorrectionsPreviewOptions, duplicateExamples = false): Promise<SafeCorrectionsPreview> {
  return invoke<SafeCorrectionsPreview>("preview_safe_corrections", {
    trimText: options.trimText,
    normalizeSentinels: options.normalizeSentinels,
    normalizeColumnNames: options.normalizeColumnNames,
    removeDuplicates: options.removeDuplicates,
    imputeMissing: options.imputeMissing ?? false,
    imputeColumns: options.imputeColumns ?? null,
    castColumns: options.castColumns ?? null,
    dateColumns: options.dateColumns ?? null,
    mergeValues: options.mergeValues ?? null,
    nullifyColumns: options.nullifyColumns ?? null,
    lineAmount: options.lineAmount,
    duplicateExamples: duplicateExamples || undefined,
    fixEncoding: options.fixEncoding,
    removeTotals: options.removeTotals,
  });
}

/** `onProgress` receives the step and percent of a long apply (REN-14). */
export function applySafeCorrections(
  options: SafeCorrectionOptions,
  onProgress?: ProgressHandler,
): Promise<SafeCorrectionsResult> {
  return invoke<SafeCorrectionsResult>("apply_safe_corrections", {
    trimText: options.trimText,
    normalizeSentinels: options.normalizeSentinels,
    normalizeColumnNames: options.normalizeColumnNames,
    removeDuplicates: options.removeDuplicates,
    imputeMissing: options.imputeMissing ?? false,
    imputeColumns: options.imputeColumns ?? null,
    castColumns: options.castColumns ?? null,
    dateColumns: options.dateColumns ?? null,
    mergeValues: options.mergeValues ?? null,
    nullifyColumns: options.nullifyColumns ?? null,
    lineAmount: options.lineAmount,
    onProgress: progressChannel(onProgress),
  });
}

export function applyTransformRecipe(
  recipe: TransformRecipe,
  exceptionPolicy?: ReusableTaskExceptionPolicy | null,
): Promise<TransformRecipeResult> {
  return invoke<TransformRecipeResult>("apply_transform_recipe", {
    recipe,
    exceptionPolicy: exceptionPolicy ?? null,
  });
}

export function saveTransformRecipe(
  recipe: TransformRecipe,
  name: string,
  sourceSchema: DatasetColumn[],
  exportOptions: RecipeExportOptions | null = null,
): Promise<SavedRecipe | null> {
  return invoke<SavedRecipe | null>("save_transform_recipe", {
    recipe,
    name,
    sourceSchema,
    exportOptions,
  });
}

export function pickTransformRecipe(): Promise<LoadedRecipe | null> {
  return invoke<LoadedRecipe | null>("pick_transform_recipe").then((recipe) => recipe === null
    ? null
    : expectShape<LoadedRecipe>(recipe, "la receta", { version: "number", name: "string", savedAt: "string", recipe: "object" }));
}

export function undoLastChange(): Promise<HistoryResult> {
  return invoke<HistoryResult>("undo_last_change");
}

export function redoLastChange(): Promise<HistoryResult> {
  return invoke<HistoryResult>("redo_last_change");
}

export function getHistoryState(): Promise<HistoryState> {
  return invoke<HistoryState>("get_history_state");
}
