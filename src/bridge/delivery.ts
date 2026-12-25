import { invoke } from "@tauri-apps/api/core";
import type {
  SavedRecipe,
  ExportFormat,
  PrivacyMode,
  DatabaseTarget,
  QualityRule,
  QualityValidationResult,
  QualityMigrationResult,
  QualityRulesDocument,
  ExportResult,
  DatabaseConnectionResult,
  DeliveryPreset,
  DeliveryPresetSummary,
  RemoteExportPreflight,
  SqlServerScriptOptions,
  PowerBiReport,
  ReportDesign,
} from "./contracts";
import { progressChannel, type ProgressHandler } from "./progress";

export function exportDataset(
  format: ExportFormat,
  qualityRules: QualityRule[],
  allowUnvalidated: boolean,
  onProgress?: ProgressHandler,
  privacyMode: PrivacyMode = "none",
  recipe?: SavedRecipe | null,
  sqlServer?: SqlServerScriptOptions | null,
): Promise<ExportResult | null> {
  return invoke<ExportResult | null>("export_dataset", {
    format,
    qualityRules,
    allowUnvalidated,
    privacyMode,
    onProgress: progressChannel(onProgress),
    recipe: recipe ?? null,
    sqlServer: sqlServer ?? null,
  });
}

export function testDatabaseConnection(target: DatabaseTarget): Promise<DatabaseConnectionResult> {
  return invoke<DatabaseConnectionResult>("test_database_connection", { target });
}

export function preflightDatabaseExport(
  target: DatabaseTarget,
  privacyMode: PrivacyMode,
): Promise<RemoteExportPreflight> {
  return invoke<RemoteExportPreflight>("preflight_database_export", { target, privacyMode });
}

export function listDeliveryPresets(): Promise<DeliveryPresetSummary[]> {
  return invoke<DeliveryPresetSummary[]>("list_delivery_presets");
}

export function openDeliveryPreset(presetId: string): Promise<DeliveryPreset> {
  return invoke<DeliveryPreset>("open_delivery_preset", { presetId });
}

export function saveDeliveryPreset(
  presetId: string | null,
  preset: DeliveryPreset,
): Promise<DeliveryPresetSummary> {
  return invoke<DeliveryPresetSummary>("save_delivery_preset", { presetId, preset });
}

export function deleteDeliveryPreset(presetId: string): Promise<void> {
  return invoke<void>("delete_delivery_preset", { presetId });
}

export function exportDatasetToDatabase(
  target: DatabaseTarget,
  qualityRules: QualityRule[],
  allowUnvalidated: boolean,
  onProgress?: ProgressHandler,
  privacyMode: PrivacyMode = "none",
): Promise<ExportResult> {
  return invoke<ExportResult>("export_dataset_to_database", {
    target,
    qualityRules,
    allowUnvalidated,
    privacyMode,
    onProgress: progressChannel(onProgress),
  });
}

export function openLastExport(): Promise<void> {
  return invoke<void>("open_last_export");
}

/**
 * Writes a .pbids next to the last CSV or Excel export and opens Power BI
 * Desktop on it. Resolves to whether the CSV has line breaks inside quoted
 * cells, which Power BI's default import splits into extra rows.
 */
export function openLastExportInPowerBi(): Promise<boolean> {
  return invoke<boolean>("open_last_export_in_power_bi");
}

/** Writes the designed report as a Power BI project next to the last Parquet export and opens it. */
export function createPowerBiReport(design: ReportDesign): Promise<PowerBiReport> {
  return invoke<PowerBiReport>("create_power_bi_report", { design });
}

export function validateQualityRules(
  qualityRules: QualityRule[],
): Promise<QualityValidationResult> {
  return invoke<QualityValidationResult>("validate_quality_rules", { qualityRules });
}

export function pickQualityRulesMigration(): Promise<QualityMigrationResult | null> {
  return invoke<QualityMigrationResult | null>("pick_quality_rules_migration");
}

export function saveQualityRulesDocument(
  qualityRules: QualityRule[],
): Promise<QualityRulesDocument | null> {
  return invoke<QualityRulesDocument | null>("save_quality_rules_document", { qualityRules });
}
