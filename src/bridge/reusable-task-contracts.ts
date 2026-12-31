import type { DateColumnPlan, ImportProfile, ImportProfileColumn, ImportProfileTypeChange, ReportDesign } from "./dataset-contracts";
import type {
  RecipeCastTarget,
  RecipeDateFormat,
  RecipeDateTarget,
  SavedRecipe,
} from "./recipe-contracts";
import type { QualityRule } from "./delivery-contracts";

export type ReusableTaskOutputFormat =
  | "csv" | "csv_excel" | "json" | "parquet" | "sql" | "excel" | "sqlite" | "bundle"
  | "sqlserver_script" | "sqlserver_bulk";
type ReusableTaskPrivacyMode = "none" | "mask" | "hash";
type ReusableTaskInvalidConversionAction = "review" | "nullify" | "excludeRow";

type ReusableTaskConversionDecision =
  | {
      kind: "cast";
      column: string;
      target: RecipeCastTarget;
      onInvalid: ReusableTaskInvalidConversionAction;
    }
  | {
      kind: "date";
      column: string;
      format: RecipeDateFormat;
      target: RecipeDateTarget;
      onInvalid: ReusableTaskInvalidConversionAction;
    };

/** Conversion choices contain column metadata only and are valid for one exact input schema. */
interface ImportExceptionPolicy {
  version: 1;
  baseline: "lexical";
  schema: ImportProfileColumn[];
  conversions: ReusableTaskConversionDecision[];
}

export type ReusableTaskExceptionPolicy = ImportExceptionPolicy;

/** Local reusable flow settings. No source paths, credentials, destinations, or overwrite consent. */
export interface ReusableTask {
  version: 1;
  name: string;
  importProfile: ImportProfile;
  recipe: SavedRecipe | null;
  exceptionPolicy?: ImportExceptionPolicy;
  qualityRules: QualityRule[];
  outputFormat: ReusableTaskOutputFormat;
  privacyMode: ReusableTaskPrivacyMode;
  /** What the person decided in the proposal of Limpiar; tasks saved before 2026-12-30 have none. */
  cleaning?: TaskCleaning;
  /** The Power BI report, only with Parquet; checked again against the data of each file. */
  reportDesign?: ReportDesign;
}

/** A change Limpiar can propose. */
export type CleaningChange =
  | "sentinels" | "trim" | "variants" | "types" | "textNumbers" | "dates" | "duplicates" | "impute" | "amount"
  | "emptyColumns" | "encoding" | "totalRows";

/** Decisions and names of columns only, never a value of the data. */
export interface TaskCleaning {
  accepted: AcceptedCleaningChange[];
  /** Offered and left unchecked. */
  declined: CleaningChange[];
  dateOrders: DateColumnPlan[];
  normalizeColumnNames: boolean;
  /** The recipe ran before the first accepted change. */
  recipeFirst: boolean;
}

/** What one «Aplicar» of the proposal decided. */
export interface CleaningDecision {
  accepted: AcceptedCleaningChange[];
  declined: CleaningChange[];
  dateOrders: DateColumnPlan[];
  normalizeColumnNames: boolean;
}

export type AppliedStepKind =
  | { kind: "cleaning"; decision: CleaningDecision }
  | { kind: "recipe" }
  /** A loose change, which a task cannot repeat. */
  | { kind: "other"; label: string };

/** A change of Limpiar and the version of the history it wrote. A project keeps them. */
export type AppliedStep = AppliedStepKind & {
  /** Null while the history keeps no versions. */
  entryId: string | null;
  undone: boolean;
};

interface AcceptedCleaningChange {
  change: CleaningChange;
  /** Empty for the changes that look at the whole file. */
  columns: string[];
}

export interface ReusableTaskSummary {
  id: string;
  name: string;
  createdAt: string;
  updatedAt: string;
  inputColumnCount: number;
  hasRecipe: boolean;
  qualityRuleCount: number;
  outputFormat: ReusableTaskOutputFormat;
}

export interface ReusableTaskSchemaCompatibility {
  status: "ready" | "review_required";
  missingColumns: string[];
  addedColumns: string[];
  changedTypes: ImportProfileTypeChange[];
  orderChanged: boolean;
}

export type ReusableTaskSchema = ImportProfileColumn[];
