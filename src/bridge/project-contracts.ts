import type {
  PerformanceProfile,
} from "./system-contracts";
import type {
  DatasetPreview,
  DatasetJoinType,
  DatasetQueryEngine,
  DatasetProfile,
} from "./dataset-contracts";
import type { ExploreFilter, ExploreLayout, ImportOrigin, ImportProfile, ReportDesign } from "./dataset-contracts";
import type { AppliedStep } from "./reusable-task-contracts";
import type {
  SavedRecipe,
} from "./recipe-contracts";
import type {
  ExportFormat,
  PrivacyMode,
  QualityRule,
} from "./delivery-contracts";

export interface ProjectSummary {
  id: string;
  name: string;
  datasetFileName: string;
  rowCount: number;
  columnCount: number;
  createdAt: string;
  updatedAt: string;
  storageBytes?: number;
}

export interface ProjectCatalogSnapshot {
  projects: ProjectSummary[];
  recoveryCandidate: ProjectSummary | null;
}

export interface ProjectOpenResult {
  project: ProjectSummary;
  dataset: DatasetPreview;
  workspace: ProjectWorkspace;
  profile: DatasetProfile | null;
}

export interface SqlQueryHistoryEntry {
  id: number;
  outcome: "success" | "error" | "cancelled";
  durationMs: number;
  rowCount: number | null;
}

export interface ProjectWorkspace {
  qualityRules: QualityRule[];
  recipeDraft: SavedRecipe | null;
  sqlHistory?: SqlQueryHistoryEntry[];
  reviewTab?: ProjectReviewTab;
  previewOffset?: number;
  activePhase?: ProjectActivePhase;
  queryEngine?: DatasetQueryEngine;
  analysisSampleRows?: 10_000 | 50_000 | 100_000;
  performanceProfile?: PerformanceProfile;
  exportFormat?: ExportFormat;
  privacyMode?: PrivacyMode;
  comparisonKeyColumns?: string[];
  joinType?: DatasetJoinType;
  importProfile?: ImportProfile;
  /** UX-09: the Explorar filters, restored with the project. */
  exploreFilters?: ExploreFilter[];
  /** What the person chose to measure and compare in Gráficos. */
  exploreLayout?: ExploreLayout;
  /** What each change did, for the reusable task saved from this project. */
  appliedSteps?: AppliedStep[];
  /** The Power BI report designed in Entregar, checked again when it opens. */
  reportDesign?: ReportDesign;
  /** AUD-061: the dataset is a part of a database table, or had texts cut or replaced. */
  importOrigin?: ImportOrigin;
}

export interface ProjectVersionSummary {
  id: number;
  createdAt: string;
  datasetFileName: string;
  rowCount: number;
  columnCount: number;
  storageBytes: number;
}

type ProjectReviewTab = "diagnosis" | "preview";
export type ProjectActivePhase = "load" | "review" | "prepare" | "explore" | "deliver";
