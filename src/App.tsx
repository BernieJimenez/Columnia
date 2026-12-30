import { isCancellationError } from "./bridge/cancellation";
import { busyReasonCodes, busyReasonMessage, busyReasonPhrase, type BusyFlags } from "./busyReasons";
import { lazy, Suspense, useCallback, useEffect, useEffectEvent, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { excelLimitIssues, personalDataColumnNames, suggestQualityRules } from "./features/delivery/deliverySignals";
import { useDeliveryController } from "./features/delivery/useDeliveryController";
import { useDismissablePanel } from "./useDismissablePanel";
import { LoadPhase, type LoadRuntimeState } from "./features/load/LoadPhase";
import { LazyDatabaseImportPanel, LazyProjectsPanel } from "./features/load/secondaryPanels";
import { ImportOriginNotice } from "./features/load/ImportOriginNotice";
import type { DatabaseRead } from "./features/load/importOrigin";
import {
  createReusableTaskExceptionPolicy,
  exceptionPolicyMatchesSchema,
  refreshReusableTaskExceptionPolicy,
} from "./features/load/reusableTaskExceptions";
import { ModalDialog } from "./components/ModalDialog";
import { ErrorBoundary, PhaseErrorMessage } from "./components/ErrorBoundary";
import {
  beginDatasetLoad,
  createReadyDatasetStatus,
  requestDatasetLoadCancellation,
  recoverDatasetLoadCancellationFailure,
  restoreDatasetAfterLoadFailure,
  setLoadInspectionError,
  beginDelimitedHeaderReview,
  completeDelimitedHeaderReview,
  directLoadDecision,
  directLoadInspection,
  reviewLoadInspection,
  beginSchemaPreview,
  completeSchemaPreview,
  failSchemaPreview,
  delimitedHeaderInspection,
  updateDatasetLoadProgress,
  updateSheetSelection,
  schemaMismatchInspection,
  workbookInspection,
  type DatasetStatus,
  type LoadInspectionState,
  type ProfileReviewAction,
  type ResourcePreflightAction,
  type SchemaMismatchAction,
  type SheetSelectionAction,
} from "./features/load/loadModel";
import {
  createImportProfile,
  importProfileApplicability,
  parseImportProfileMismatch,
} from "./features/load/importProfile";
import {
  readRecentDatasets,
  rememberRecentDataset,
  removeRecentDataset,
  writeRecentDatasets,
  type RecentDataset,
} from "./features/load/recentFilesModel";
import { usePrepareController } from "./features/prepare/usePrepareController";
import { currentChangeLabel } from "./features/prepare/prepareModel";
import { useProjectsController } from "./features/projects/useProjectsController";
import { SidebarSave } from "./features/projects/SidebarSave";
import {
  PAGE_SIZE,
  beginPageLoad,
  completePageLoad,
  failPageLoad,
  normalizePageOffset,
} from "./features/review/reviewModel";
import { useReviewController } from "./features/review/useReviewController";
import { combinationResultMessage } from "./features/review/joinModel";
import type { PrepareTool } from "./features/prepare/prepareModel";
import { ThemeSwitcher } from "./components/ThemeSwitcher";
import type { DatasetMetricInput } from "./features/diagnostics/diagnosticsModel";
import { DirectLoadNotice } from "./features/load/DirectLoadNotice";
import { Icon } from "./components/Icon";
import { MoreMenu, type MoreMenuGroup } from "./components/MoreMenu";
import {
  openingPhase,
  phaseLabels,
  stepForPhase,
  workflowSteps,
  type WorkflowPhase,
} from "./features/workspaces/workspaceModel";
import { formatBytes } from "./format";
import { plural } from "./plural";
import { isRowAuditColumn } from "./rowAudit";
import type { SqlQueryDraft } from "./features/review/ReviewPhase";

import {
  cancelOperation,
  clearDatasetComparison,
  discardDatasetSelection,
  getAppInfo,
  getSessionStatus,
  setUnsavedWork,
  getDatasetPage,
  inspectDroppedDataset as inspectDroppedDatasetSource,
  inspectSampleDataset,
  inspectWorkbookSheets,
  listSampleDatasets,
  loadDatasetSelection,
  pickDatasetSource,
  convertDatasetSelectionEncoding,
  reinterpretDatasetSelection,
  type SourceTextEncoding,
  previewDelimitedHeaderReview,
  previewDatasetSelection,
  type AppInfo,
  type HistoryState,
  type ProjectSummary,
  type SqlQueryHistoryEntry,
  type DatasetSourceInspection,
  type ExploreFilter,
  type ReportRequest,
  type ImportOrigin,
  type ImportProfile,
  type ExportFormat,
  type PerformanceProfile,
  type ReusableTask,
  type ReusableTaskExceptionPolicy,
  type ReusableTaskOutputFormat,
  type ReusableTaskSchema,
  type SavedRecipe,
  type TaskCleaning,
  type ExploreLayout,
  type SampleDatasetDescriptor,
  type SpreadsheetHeaderMode,
} from "./bridge";
import {
  readPerformanceProfile,
  writePerformanceProfile,
} from "./features/settings/performanceModel";
import { errorMessage } from "./bridge/errors";
import { useTopbarHeight } from "./useTopbarHeight";
import type { SavedReport } from "./features/delivery/DeliveryPhase";
import type { TaskPlan } from "./features/prepare/taskPlan";
import { taskCleaningText } from "./features/load/taskText";
import { useLatest } from "./useLatest";

type HistoryEntryRef = HistoryState["entries"][number];

/** What combining with another file sets aside, and «Deshacer» brings back. */
interface CombinationContext {
  recipeDraft: SavedRecipe | null;
  exceptionPolicy: ReusableTaskExceptionPolicy | null;
  activeTask: ActiveTask | null;
  importProfile: ImportProfile | null;
  importOrigin: ImportOrigin | null;
  delivery: Parameters<ReturnType<typeof useDeliveryController>["applySettings"]>[0];
  project: ProjectSummary | null;
  performanceProfile: PerformanceProfile;
  sqlHistory: SqlQueryHistoryEntry[];
}

/** A combination step of the history: the versions around it and its context. */
interface CombinationRecord {
  before: HistoryEntryRef;
  after: HistoryEntryRef;
  context: CombinationContext;
  resetsOutput: boolean;
  /** «set_aside» while the combined version is current; «restored» after undoing it. */
  state: "set_aside" | "restored";
}

function sameHistoryEntry(left: HistoryEntryRef, right: HistoryEntryRef): boolean {
  return left.index === right.index && left.id === right.id && left.label === right.label;
}

type AppStatus =
  | { kind: "loading" }
  | { kind: "ready"; info: AppInfo | null }
  | { kind: "browser" }
  | { kind: "error"; message: string };

interface QueuedReusableTask {
  id: string;
  task: ReusableTask;
}

/** The task being repeated on the open file. Nothing of it runs without a click. */
interface ActiveTask {
  name: string;
  cleaning: TaskCleaning | null;
  hasRecipe: boolean;
}

interface ReusableTaskApplicationReview {
  task: ReusableTask;
  importProfileUsed: boolean;
  schemaMismatchConfirmed: boolean;
}

const loadDiagnosticsDialog = () => import("./features/diagnostics/DiagnosticsDialog");

// Panels inside collapsed sections: nothing in Cargar needs them to paint.
const ReusableTaskPanel = lazy(async () => {
  const module = await import("./features/load/ReusableTaskPanel");
  return { default: module.ReusableTaskPanel };
});

const ResourceMonitor = lazy(async () => {
  const module = await import("./components/ResourceMonitor");
  return { default: module.ResourceMonitor };
});

const UpdatePanel = lazy(async () => {
  const module = await import("./components/UpdatePanel");
  return { default: module.UpdatePanel };
});

const DiagnosticsDialog = lazy(async () => {
  const module = await loadDiagnosticsDialog();
  return { default: module.DiagnosticsDialog };
});

const loadDeliveryPhase = () => import("./features/delivery/DeliveryPhase");
const loadExplorePhase = () => import("./features/explore/ExplorePhase");
const loadPreparePhase = () => import("./features/prepare/PreparePhase");
const loadReviewPhase = () => import("./features/review/ReviewPhase");

const DeliveryPhase = lazy(async () => {
  const module = await loadDeliveryPhase();
  return { default: module.DeliveryPhase };
});

const ExplorePhase = lazy(async () => {
  const module = await loadExplorePhase();
  return { default: module.ExplorePhase };
});

const PreparePhase = lazy(async () => {
  const module = await loadPreparePhase();
  return { default: module.PreparePhase };
});

const ReviewPhase = lazy(async () => {
  const module = await loadReviewPhase();
  return { default: module.ReviewPhase };
});

// The SQL console of Revisar, opened from the top bar in any phase.
const SqlConsolePanel = lazy(async () => {
  const module = await loadReviewPhase();
  return { default: module.LocalQueryPanel };
});

type MoreItem = "review" | "explore" | "sql" | PrepareTool;

/** «Más»: what the three steps do not need, in one list. */
const MORE_GROUPS: readonly MoreMenuGroup<MoreItem>[] = [
  {
    title: "Ver",
    items: [
      { id: "review", label: "Datos y análisis", icon: "table" },
      { id: "explore", label: "Gráficos", icon: "chart" },
      { id: "sql", label: "Consulta SQL", icon: "code" },
    ],
  },
  {
    title: "Cambiar",
    items: [
      { id: "columns", label: "Corregir columna por columna", icon: "columns" },
      { id: "text", label: "Limpiar texto y filas", icon: "text" },
      { id: "transform", label: "Transformar columnas", icon: "transform" },
      { id: "combine", label: "Combinar con otro archivo", icon: "combine" },
      { id: "history", label: "Historial", icon: "history" },
      { id: "measure", label: "Medir el efecto de los cambios", icon: "gauge" },
    ],
  },
];

function preloadPhase(phase: WorkflowPhase): void {
  if (phase === "review") void loadReviewPhase();
  if (phase === "prepare") void loadPreparePhase();
  if (phase === "explore") void loadExplorePhase();
  if (phase === "deliver") void loadDeliveryPhase();
}

/** The runtime flag (`ready`) waits for `get_app_info`; the first requests
 * (session, samples, projects, tasks, listeners) do not, they go out in parallel. */
function initialAppStatus(): AppStatus {
  return isTauriRuntime() ? { kind: "loading" } : { kind: "browser" };
}

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}


function reusableOutputFormat(format: ExportFormat): ReusableTaskOutputFormat {
  switch (format) {
    case "postgresql":
    case "mysql":
    case "sqlserver":
      return "csv";
    default:
      return format;
  }
}

export function App() {
  const [status, setStatus] = useState<AppStatus>(initialAppStatus);
  const [datasetStatus, setDatasetStatus] = useState<DatasetStatus>({ kind: "empty" });
  const [performanceProfile, setPerformanceProfile] = useState<PerformanceProfile>(readPerformanceProfile);
  const [activePhase, setActivePhase] = useState<WorkflowPhase>("load");
  const [encodingConversionPending, setEncodingConversionPending] = useState(false);
  const [previousExitUnclean, setPreviousExitUnclean] = useState(false);
  const [recentCrashReports, setRecentCrashReports] = useState(0);
  const [setAsideCatalogs, setSetAsideCatalogs] = useState<string[]>([]);
  // A tool of Limpiar chosen in «Más», until Limpiar opens it.
  const [requestedTool, setRequestedTool] = useState<PrepareTool | null>(null);
  const clearRequestedTool = useCallback(() => setRequestedTool(null), []);
  const [loadInspection, setLoadInspection] = useState<LoadInspectionState>({ kind: "idle" });
  const [workbookInspectionCancellationPending, setWorkbookInspectionCancellationPending] = useState(false);
  const [selectionFinalizing, setSelectionFinalizing] = useState(false);
  const headerPreviewRequestRef = useRef(0);
  const schemaPreviewRequestRef = useRef(0);
  const schemaPreviewActiveRequestRef = useRef<number | null>(null);
  const schemaPreviewInFlightRef = useRef(false);
  const inspectionRequestRef = useRef(0);
  const inspectionInFlightRef = useRef(false);
  // The file that was opened without asking, until its notice is closed.
  const [directLoad, setDirectLoad] = useState<{ fileName: string; headers: boolean } | null>(null);
  const selectionCancellationInFlightRef = useRef(false);
  const loadRequestRef = useRef(0);
  const loadInFlightRef = useRef(false);
  const [pageCancellationPending, setPageCancellationPending] = useState(false);
  const pageCancellationRequestRef = useRef<number | null>(null);
  const [activeImportProfile, setActiveImportProfile] = useState<ImportProfile | null>(null);
  // AUD-061: what the database import of the active dataset left out. The origin
  // of an import waits by its selection until that selection is loaded.
  const [importOrigin, setImportOrigin] = useState<ImportOrigin | null>(null);
  const pendingImportOriginRef = useRef<{ selectionId: string; origin: ImportOrigin | null } | null>(null);
  // The table read from a database that the import dialog is about to review.
  const [databaseRead, setDatabaseRead] = useState<DatabaseRead | null>(null);
  const [queuedReusableTask, setQueuedReusableTask] = useState<QueuedReusableTask | null>(null);
  const [reusableTaskApplicationReview, setReusableTaskApplicationReview] = useState<ReusableTaskApplicationReview | null>(null);
  const [recentDatasets, setRecentDatasets] = useState<RecentDataset[]>(readRecentDatasets);
  const [sampleDatasets, setSampleDatasets] = useState<SampleDatasetDescriptor[]>([]);
  const [recipeDraft, setRecipeDraft] = useState<SavedRecipe | null>(null);
  const [activeExceptionPolicy, setActiveExceptionPolicy] = useState<ReusableTaskExceptionPolicy | null>(null);
  const [activeTask, setActiveTask] = useState<ActiveTask | null>(null);
  // The Power BI report, chosen in Entregar or brought by a task.
  const [savedReport, setSavedReport] = useState<SavedReport | null>(null);
  const [datasetRevision, setDatasetRevision] = useState(0);
  // FUN-09: the dataset changed since it was loaded, opened or saved.
  const [changedSinceSave, setChangedSinceSave] = useState(false);
  // An action that would replace the dataset, waiting for confirmation.
  const [discardRequest, setDiscardRequest] = useState<(() => void) | null>(null);
  const datasetRevisionRef = useRef(0);
  const pageRequestRef = useRef(0);
  const operationBusyRef = useRef(false);
  const [completedPhaseRevisions, setCompletedPhaseRevisions] = useState<Partial<Record<WorkflowPhase, number>>>({});
  const [recipeSession, setRecipeSession] = useState(0);
  // UX-09: the Explorar filters of this data revision, saved with the project.
  const [exploreFilters, setExploreFilters] = useState<{ revision: number; filters: ExploreFilter[] }>({ revision: 0, filters: [] });
  // What Gráficos measures and compares: it outlives a change of phase and of the data.
  const [exploreLayout, setExploreLayout] = useState<ExploreLayout>({});
  const [exploreSession, setExploreSession] = useState(0);
  // What Gráficos showed when the person asked for its report, until Entregar opens it.
  const [reportSeed, setReportSeed] = useState<Omit<ReportRequest, "template"> | null>(null);
  const changeExploreFilters = useCallback((filters: ExploreFilter[]) => {
    setExploreFilters({ revision: datasetRevisionRef.current, filters });
  }, []);
  // UX-13: a recipe edit left unfinished survives a change of phase.
  const [recipeEdit, setRecipeEdit] = useState<{ session: number; draft: SavedRecipe } | null>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const previousPhaseRef = useRef(activePhase);

  useEffect(() => {
    if (previousPhaseRef.current === activePhase) return;
    previousPhaseRef.current = activePhase;
    stageRef.current?.focus({ preventScroll: true });
  }, [activePhase]);

  /** `sameDataset`: a change made in Revisar or Preparar, so earlier marks stay
   * (no longer current) and Revisar can ask to look again. */
  function bumpDatasetRevision(sameDataset = false) {
    const nextRevision = datasetRevisionRef.current + 1;
    datasetRevisionRef.current = nextRevision;
    // Another dataset has another history: no combination to undo.
    if (!sameDataset) combinationRecordsRef.current = [];
    setCompletedPhaseRevisions((current) => (sameDataset ? { ...current, load: nextRevision } : { load: nextRevision }));
    review.invalidateRequests();
    pageRequestRef.current += 1;
    pageCancellationRequestRef.current = null;
    setPageCancellationPending(false);
    delivery.invalidateRequests();
    setDatasetRevision(nextRevision);
  }
  const topbarRef = useTopbarHeight();
  const [sidebarUtilitiesOpen, setSidebarUtilitiesOpen] = useState(false);
  const [sqlConsoleOpen, setSqlConsoleOpen] = useState(false);
  const [sqlConsoleDraft, setSqlConsoleDraft] = useState<SqlQueryDraft | null>(null);
  const [sidebarLegalOpen, setSidebarLegalOpen] = useState(false);
  const utilitiesDetailsRef = useRef<HTMLDetailsElement>(null);
  const legalDetailsRef = useRef<HTMLDetailsElement>(null);
  const closeUtilities = useCallback(() => setSidebarUtilitiesOpen(false), []);
  const closeLegal = useCallback(() => setSidebarLegalOpen(false), []);
  useDismissablePanel(sidebarUtilitiesOpen, closeUtilities, utilitiesDetailsRef);
  useDismissablePanel(sidebarLegalOpen, closeLegal, legalDetailsRef);
  const [diagnosticsOpen, setDiagnosticsOpen] = useState(false);
  const delivery = useDeliveryController({
    datasetRevisionRef,
    datasetReady: datasetStatus.kind === "ready",
    // The revision changes with every change of the data; the visible page
    // does not, so paging Revisar keeps the approved contract (FUN-10).
    datasetFingerprint: datasetStatus.kind === "ready"
      ? JSON.stringify({
          fileName: datasetStatus.dataset.fileName,
          rowCount: datasetStatus.dataset.rowCount,
          columns: datasetStatus.dataset.columns,
          revision: datasetRevision,
        })
      : null,
    recipeDraft,
  });
  const review = useReviewController({
    datasetRevisionRef,
    datasetRevision,
    datasetReady: datasetStatus.kind === "ready",
    // Joining, consolidating or resolving conflicts in Preparar: the engine
    // records the result as a step of the history; what depends on the old
    // table (contract, recipe, import profile, project link) is discarded,
    // as the summary before the action says.
    onDatasetReplaced: async (dataset, mutation, detail) => {
      // Kept with the history step, so «Deshacer» can bring it back.
      const context = combinationContextRef.current;
      const before = prepareHistoryRef.current.entries.find((entry) => entry.isCurrent) ?? null;
      setChangedSinceSave(true);
      setDatasetStatus(createReadyDatasetStatus(dataset));
      bumpDatasetRevision(true);
      review.invalidateProfile();
      setAsideCombinationContext(mutation !== "join");
      prepare.resetChangeStatus();
      if (mutation === "join") await clearDatasetComparison().catch(() => undefined);
      const history = await prepare.refreshHistory();
      const after = history.entries.find((entry) => entry.isCurrent) ?? null;
      if (history.snapshotsEnabled && before && after && after.index === before.index + 1) {
        combinationRecordsRef.current = [
          ...combinationRecordsRef.current,
          { before, after, context, resetsOutput: mutation !== "join", state: "set_aside" },
        ];
      }
      prepare.reportExternalChange(
        combinationResultMessage(mutation, dataset, detail.comparedFileName, detail.joinType),
      );
    },
  });
  const { profileStatus } = review;
  const suggestedDeliveryRules = useMemo(
    () => (profileStatus.kind === "ready"
      ? suggestQualityRules(profileStatus.profile.columns, profileStatus.profile.rowCount)
      : []),
    [profileStatus],
  );
  const suggestedDeliveryRulesKey = suggestedDeliveryRules.map((rule) => `${rule.kind}:${rule.column}`).join("|");
  const proposeDeliveryValidation = useEffectEvent(() => delivery.proposeValidation(suggestedDeliveryRules));
  useEffect(() => {
    proposeDeliveryValidation();
  }, [suggestedDeliveryRulesKey]);
  const prepare = usePrepareController({
    activeDataset: datasetStatus.kind === "ready" ? datasetStatus.dataset : null,
    exceptionPolicy: activeExceptionPolicy,
    onDatasetChanged: (dataset) => {
      setChangedSinceSave(true);
      bumpDatasetRevision(true);
      setActiveExceptionPolicy((current) => current && exceptionPolicyMatchesSchema(current, dataset.columns)
        ? current
        : null);
      setDatasetStatus({ kind: "ready", dataset, pageOffset: 0, pageLoading: false });
      // The comparison with another file stays, computed again, while its key
      // columns exist; otherwise Combinar says why it was dropped.
      void review.syncComparisonWithDataset(dataset.columns);
    },
    onProfileInvalidated: review.invalidateProfile,
    onDeliveryInvalidated: delivery.invalidateGate,
  });
  // Work the user started in the current phase. The quality analysis and the
  // autosave run in the background and show their own progress, so they block
  // new operations but not moving between phases.
  const foregroundOperationBusy =
    datasetStatus.kind === "loading" ||
    (datasetStatus.kind === "ready" && datasetStatus.pageLoading) ||
    prepare.changeStatus.kind === "working" ||
    delivery.busy ||
    review.busy;
  const coreOperationBusy = foregroundOperationBusy || profileStatus.kind === "loading";
  const loadSelectionBusy = loadInspection.kind === "inspecting" ||
    loadInspection.kind === "workbook_inspecting" ||
    loadInspection.kind === "sheet" ||
    loadInspection.kind === "profile_review" ||
    loadInspection.kind === "resource_preflight" ||
    loadInspection.kind === "schema_mismatch" ||
    selectionFinalizing;
  // The report reads a Parquet copy: with another format there is none to keep.
  const parquetReport = delivery.exportFormat === "parquet" ? savedReport?.design : undefined;
  const projects = useProjectsController({
    connected: isTauriRuntime(),
    blocked: coreOperationBusy || loadSelectionBusy,
    hasDataset: datasetStatus.kind === "ready",
    datasetRevision,
    workspace: {
      ...delivery.workspace,
      recipeDraft,
      ...review.workspace,
      previewOffset: datasetStatus.kind === "ready" ? datasetStatus.pageOffset : 0,
      activePhase,
      performanceProfile,
      importProfile: activeImportProfile ?? undefined,
      importOrigin: importOrigin ?? undefined,
      exploreFilters: exploreFilters.revision === datasetRevision && exploreFilters.filters.length > 0
        ? exploreFilters.filters
        : undefined,
      exploreLayout: Object.keys(exploreLayout).length > 0 ? exploreLayout : undefined,
      appliedSteps: prepare.steps.length > 0 ? prepare.steps : undefined,
      reportDesign: parquetReport,
    },
    // Changes made while it was saving are still pending.
    onSaved: (revision) => {
      if (revision === datasetRevisionRef.current) setChangedSinceSave(false);
    },
    onActiveProjectDeleted: () => {
      // The open dataset stays, and no project keeps it now.
      setChangedSinceSave(true);
      review.forgetProjectSettings({ clearSqlHistory: true });
      setPerformanceProfile(readPerformanceProfile());
      delivery.resetOutput();
    },
    onActiveProjectUnlinked: () => {
      setPerformanceProfile(readPerformanceProfile());
      review.forgetProjectSettings({ clearSqlHistory: false });
      delivery.resetOutput();
    },
    onProjectOpened: async ({ dataset, workspace, profile }) => {
      setChangedSinceSave(false);
      setDirectLoad(null);
      bumpDatasetRevision();
      const initialDataset = createReadyDatasetStatus(dataset);
      setDatasetStatus(initialDataset);
      const previewOffset = normalizePageOffset(workspace.previewOffset ?? 0, dataset.rowCount);
      if (previewOffset > 0) {
        const requestedRevision = datasetRevisionRef.current;
        const requestId = ++pageRequestRef.current;
        try {
          const page = await getDatasetPage(previewOffset, PAGE_SIZE);
          if (datasetRevisionRef.current === requestedRevision && pageRequestRef.current === requestId) {
            setDatasetStatus(completePageLoad(initialDataset, page));
          }
        } catch {
          // El snapshot sigue siendo válido; la muestra vuelve a su primera página.
        }
      }
      setLoadInspection({ kind: "idle" });
      setQueuedReusableTask(null);
      setReusableTaskApplicationReview(null);
      setActiveImportProfile(workspace.importProfile ?? null);
      setImportOrigin(workspace.importOrigin ?? null);
      review.restoreWorkspace(workspace, dataset.columns, profile);
      prepare.resetChangeStatus();
      prepare.restoreSteps(workspace.appliedSteps);
      await prepare.refreshHistory();
      delivery.applySettings(workspace);
      await clearDatasetComparison().catch(() => undefined);
      setRecipeDraft(workspace.recipeDraft);
      setActiveExceptionPolicy(null);
      setActiveTask(null);
      setSavedReport(workspace.reportDesign ? { design: workspace.reportDesign, dataset: null } : null);
      setRecipeSession((current) => current + 1);
      setExploreLayout(workspace.exploreLayout ?? {});
      setExploreFilters({ revision: datasetRevisionRef.current, filters: workspace.exploreFilters ?? [] });
      setExploreSession((current) => current + 1);
      setActivePhase(openingPhase(workspace.activePhase));
      const selectedPerformanceProfile = workspace.performanceProfile ?? readPerformanceProfile();
      setPerformanceProfile(selectedPerformanceProfile);
    },
  });
  // Combining with another file in Preparar sets aside what belonged to the
  // old table (contract, recipe, import profile, origin, SQL history, project
  // link). It is kept with the two versions of the history around that step:
  // «Deshacer» back to the version before brings it back, «Rehacer» sets it
  // aside again. Only what is still empty is restored, so nothing configured
  // after combining is overwritten.
  const combinationContextRef = useLatest<CombinationContext>({
    recipeDraft,
    exceptionPolicy: activeExceptionPolicy,
    activeTask,
    importProfile: activeImportProfile,
    importOrigin,
    delivery: delivery.workspace,
    project: projects.activeProject,
    performanceProfile,
    sqlHistory: review.sqlHistory,
  });
  const prepareHistoryRef = useLatest(prepare.historyStatus);
  const combinationRecordsRef = useRef<CombinationRecord[]>([]);

  function setAsideCombinationContext(resetsOutput: boolean) {
    if (resetsOutput) delivery.resetOutput();
    projects.unlinkActiveProject();
    setActiveImportProfile(null);
    // Joined or consolidated with another file, it is no longer that table.
    setImportOrigin(null);
    delivery.resetContract();
    setRecipeDraft(null);
    setActiveExceptionPolicy(null);
    setActiveTask(null);
    setRecipeSession((current) => current + 1);
  }

  function restoreCombinationContext(saved: CombinationContext) {
    const latest = combinationContextRef.current;
    if (latest.recipeDraft === null && saved.recipeDraft !== null) {
      setRecipeDraft(saved.recipeDraft);
      setRecipeSession((current) => current + 1);
    }
    if (latest.exceptionPolicy === null) setActiveExceptionPolicy(saved.exceptionPolicy);
    if (latest.activeTask === null) setActiveTask(saved.activeTask);
    if (latest.importProfile === null) setActiveImportProfile(saved.importProfile);
    if (latest.importOrigin === null) setImportOrigin(saved.importOrigin);
    if ((latest.delivery.qualityRules?.length ?? 0) === 0) delivery.applySettings(saved.delivery);
    if (latest.sqlHistory.length === 0 && saved.sqlHistory.length > 0) review.setSqlHistory(saved.sqlHistory);
    const project = saved.project;
    const projectStillSaved = project !== null && projects.catalog.kind === "ready"
      && projects.catalog.projects.some((candidate) => candidate.id === project.id);
    if (latest.project === null && project !== null && projectStillSaved) {
      projects.relinkProject(project);
      setPerformanceProfile(saved.performanceProfile);
    }
  }

  const combinationChangeStatus = prepare.changeStatus;
  const combinationHistory = prepare.historyStatus;
  useEffect(() => {
    if (combinationRecordsRef.current.length === 0) return;
    const entries = combinationHistory.entries;
    const present = (entry: HistoryEntryRef) => entries.some((candidate) => sameHistoryEntry(candidate, entry));
    // A new change after undoing drops the step that was undone.
    combinationRecordsRef.current = combinationRecordsRef.current.filter(
      (record) => present(record.before) && present(record.after),
    );
    if (combinationChangeStatus.kind !== "applied" || !combinationChangeStatus.origin) return;
    const current = entries.find((entry) => entry.isCurrent);
    if (!current) return;
    for (const record of combinationRecordsRef.current) {
      if (combinationChangeStatus.origin === "undo" && record.state === "set_aside" && sameHistoryEntry(current, record.before)) {
        record.state = "restored";
        restoreCombinationContext(record.context);
      } else if (combinationChangeStatus.origin === "redo" && record.state === "restored" && sameHistoryEntry(current, record.after)) {
        record.context = combinationContextRef.current;
        record.state = "set_aside";
        setAsideCombinationContext(record.resetsOutput);
      }
    }
    // Only the history step decides; the functions read the latest values.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [combinationChangeStatus, combinationHistory]);

  useEffect(() => {
    if (typeof performance !== "undefined") {
      performance.mark("columnia:app-render");
    }
  }, []);

  // An autosave that is waiting, running or cancelled has saved nothing yet.
  const unsavedWork = datasetStatus.kind === "ready" && changedSinceSave;
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void setUnsavedWork(unsavedWork).catch(() => undefined);
  }, [unsavedWork]);

  useEffect(() => {
    if (!isTauriRuntime()) return;

    let active = true;
    getAppInfo()
      .then((info) => active && setStatus({ kind: "ready", info }))
      .catch((error: unknown) => {
        if (active) {
          const message = errorMessage(error);
          setStatus({ kind: "error", message });
        }
      });

    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    // DAT-01: a failed query only means no notice; it never blocks Cargar.
    Promise.resolve()
      .then(() => getSessionStatus())
      .then((session) => {
        if (!active) return;
        setPreviousExitUnclean(session.previousExitUnclean);
        setSetAsideCatalogs(session.setAsideCatalogs ?? []);
        setRecentCrashReports(session.recentCrashReports ?? 0);
      })
      .catch(() => undefined);
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let active = true;
    listSampleDatasets()
      .then((samples) => active && setSampleDatasets(samples))
      .catch(() => active && setSampleDatasets([]));
    return () => {
      active = false;
    };
  }, []);

  const onDatasetDrop = useEffectEvent(() => {
    if (operationBusyRef.current) return;
    whenWorkCanBeReplaced(() => void inspectDatasetSource(inspectDroppedDatasetSource()));
  });

  useEffect(() => {
    if (!isTauriRuntime()) return;

    let disposed = false;
    let unlisten: (() => void) | undefined;
    void listen("columnia://dataset-drop", () => onDatasetDrop()).then((cleanup) => {
      if (disposed) {
        cleanup();
      } else {
        unlisten = cleanup;
      }
    }).catch(() => undefined);

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    writeRecentDatasets(recentDatasets);
  }, [recentDatasets]);

  async function requestDelimitedHeaderReview(source: DatasetSourceInspection) {
    const requestId = ++headerPreviewRequestRef.current;
    try {
      const preview = await previewDelimitedHeaderReview(source.selectionId);
      if (headerPreviewRequestRef.current !== requestId) return;
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === source.selectionId
          ? completeDelimitedHeaderReview(current, preview)
          : current,
      );
    } catch (error: unknown) {
      if (headerPreviewRequestRef.current !== requestId) return;
      const message = errorMessage(error);
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === source.selectionId
          ? setLoadInspectionError(current, message)
          : current,
      );
    }
  }

  /** RV20: the person approved reading a Windows-1252 file through a UTF-8 copy. */
  async function convertSelectionEncoding(
    reading: { delimiter: string | null; encoding: SourceTextEncoding } | null = null,
  ) {
    if (loadInspection.kind !== "sheet" || encodingConversionPending) return;
    const source = loadInspection.source;
    schemaPreviewRequestRef.current += 1;
    setEncodingConversionPending(true);
    try {
      const converted = reading
        ? await reinterpretDatasetSelection(source.selectionId, reading.delimiter, reading.encoding)
        : await convertDatasetSelectionEncoding(source.selectionId);
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === source.selectionId
          ? beginDelimitedHeaderReview({ ...current, source: converted, schemaPreview: null, schemaPreviewError: null })
          : current,
      );
      void requestDelimitedHeaderReview(converted);
    } catch (error: unknown) {
      const message = errorMessage(error);
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === source.selectionId
          ? setLoadInspectionError(current, message)
          : current,
      );
    } finally {
      setEncodingConversionPending(false);
    }
  }

  function retryDelimitedHeaderReview() {
    if (loadInspection.kind !== "sheet" || loadInspection.source.format === "excel") return;
    schemaPreviewRequestRef.current += 1;
    const source = loadInspection.source;
    setLoadInspection((current) => beginDelimitedHeaderReview(current));
    void requestDelimitedHeaderReview(source);
  }

  async function previewSelectedSchema(
    selection: Extract<LoadInspectionState, { kind: "sheet" }>,
    expectedProfile: ImportProfile | null,
    conventions: Required<Pick<ImportProfile, "dateConvention" | "numberConvention">>,
  ) {
    // Blocks a second click on the same review; a review made stale by a
    // change of options must not block the new one (UX-01 auto review).
    if (schemaPreviewInFlightRef.current && schemaPreviewActiveRequestRef.current === schemaPreviewRequestRef.current) return;
    schemaPreviewInFlightRef.current = true;
    const requestId = ++schemaPreviewRequestRef.current;
    schemaPreviewActiveRequestRef.current = requestId;
    const selectionId = selection.source.selectionId;
    setLoadInspection((current) => beginSchemaPreview(current));
    try {
      const isDelimited = selection.source.format === "csv" || selection.source.format === "tsv";
      const preview = await previewDatasetSelection(
        selectionId,
        selection.source.format === "excel" ? selection.selectedSheetId : null,
        selection.source.format === "excel" || isDelimited ? selection.headerMode : null,
        expectedProfile,
        isDelimited ? conventions.dateConvention : null,
        isDelimited ? conventions.numberConvention : null,
      );
      if (schemaPreviewRequestRef.current !== requestId) return;
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === selectionId
          ? completeSchemaPreview(current, preview)
          : current,
      );
    } catch (error: unknown) {
      if (schemaPreviewRequestRef.current !== requestId) return;
      const message = errorMessage(error);
      setLoadInspection((current) =>
        current.kind === "sheet" && current.source.selectionId === selectionId
          ? failSchemaPreview(current, message)
          : current,
      );
    } finally {
      if (schemaPreviewActiveRequestRef.current === requestId) {
        schemaPreviewActiveRequestRef.current = null;
        schemaPreviewInFlightRef.current = false;
      }
    }
  }

  async function loadSelection(
    source: DatasetSourceInspection,
    sheetId: string | null,
    headerMode: SpreadsheetHeaderMode | null = null,
    expectedProfile: ImportProfile | null = null,
    profileSeed: ImportProfile | null = expectedProfile,
    taskForReview: ReusableTask | null = null,
    schemaMismatchConfirmed = false,
    conventions: Pick<ImportProfile, "dateConvention" | "numberConvention"> | null = profileSeed,
  ) {
    if (loadInFlightRef.current) return;
    const delimitedConventions = source.format === "csv" || source.format === "tsv"
      ? conventions
      : null;
    loadInFlightRef.current = true;
    const requestId = ++loadRequestRef.current;
    const requestedRevision = datasetRevisionRef.current;
    const isCurrentRequest = () =>
      loadRequestRef.current === requestId && datasetRevisionRef.current === requestedRevision;
    setSelectionFinalizing(true);
    setDatasetStatus((current) => beginDatasetLoad(current));
    setLoadInspection({ kind: "idle" });
    try {
      const dataset = await loadDatasetSelection(source.selectionId, sheetId, headerMode, (progress) => {
        if (!isCurrentRequest()) return;
        setDatasetStatus((current) => updateDatasetLoadProgress(current, progress));
      }, expectedProfile,
      delimitedConventions?.dateConvention && delimitedConventions.dateConvention !== "unresolved"
        ? delimitedConventions.dateConvention
        : null,
      delimitedConventions?.numberConvention && delimitedConventions.numberConvention !== "unresolved"
        ? delimitedConventions.numberConvention
        : null);
      if (!isCurrentRequest()) return;
      // The same columns, such as the next month of the same file, keep the
      // choice of charts; any other file starts with what Columnia proposes.
      const sameColumns = activeImportProfile?.schema.length === dataset.columns.length
        && activeImportProfile.schema.every((column, index) => column.name === dataset.columns[index]?.name);
      if (!sameColumns) setExploreLayout({});
      setActiveImportProfile(createImportProfile(
        source,
        dataset,
        { sheetId, headerMode },
        delimitedConventions,
      ));
      const applyQueuedTaskAutomatically = taskForReview !== null
        && expectedProfile !== null
        && !schemaMismatchConfirmed;
      if (taskForReview) {
        setQueuedReusableTask(null);
        if (applyQueuedTaskAutomatically) {
          setReusableTaskApplicationReview(null);
        } else {
          setReusableTaskApplicationReview({
            task: taskForReview,
            importProfileUsed: expectedProfile !== null,
            schemaMismatchConfirmed,
          });
        }
      }
      setRecentDatasets((current) => rememberRecentDataset(current, {
        fileName: source.fileName,
        format: source.format,
      }));
      setDatasetStatus(createReadyDatasetStatus(dataset));
      const pendingOrigin = pendingImportOriginRef.current;
      setImportOrigin(pendingOrigin?.selectionId === source.selectionId ? pendingOrigin.origin : null);
      pendingImportOriginRef.current = null;
      setChangedSinceSave(false);
      bumpDatasetRevision();
      projects.unlinkActiveProject();
      delivery.resetContract();
      setRecipeDraft(null);
      setActiveExceptionPolicy(null);
      setActiveTask(null);
      setSavedReport(null);
      setRecipeSession((current) => current + 1);
      setLoadInspection({ kind: "idle" });
      review.invalidateProfile();
      review.resetForDataset();
      delivery.resetOutput();
      await clearDatasetComparison().catch(() => undefined);
      if (loadRequestRef.current !== requestId) return;
      prepare.resetChangeStatus();
      prepare.restoreSteps();
      await prepare.refreshHistory();
      if (loadRequestRef.current !== requestId) return;
      review.setReviewTab("diagnosis");
      if (applyQueuedTaskAutomatically && taskForReview) {
        applyReusableTask(taskForReview, true);
      } else {
        setActivePhase("prepare");
      }
    } catch (error: unknown) {
      if (!isCurrentRequest()) return;
      setDatasetStatus(restoreDatasetAfterLoadFailure);
      if (isCancellationError(error)) {
        return;
      }
      const mismatch = parseImportProfileMismatch(error);
      if (mismatch && expectedProfile) {
        setLoadInspection(schemaMismatchInspection(
          source,
          expectedProfile,
          mismatch,
          sheetId,
          headerMode,
        ));
        return;
      }
      const message = errorMessage(error);
      setLoadInspection((current) => setLoadInspectionError(current, message));
    } finally {
      if (loadRequestRef.current === requestId) setSelectionFinalizing(false);
      loadInFlightRef.current = false;
    }
  }

  async function inspectDatasetSource(sourcePromise: Promise<DatasetSourceInspection | null>, origin: "file" | "database" | "review" = "file") {
    if (inspectionInFlightRef.current || loadInFlightRef.current) return;
    schemaPreviewRequestRef.current += 1;
    inspectionInFlightRef.current = true;
    const requestId = ++inspectionRequestRef.current;
    const isCurrentRequest = () => inspectionRequestRef.current === requestId;
    setActivePhase("load");
    setLoadInspection(origin === "database" ? { kind: "inspecting", origin } : { kind: "inspecting" });
    try {
      const source = await sourcePromise;
      if (!isCurrentRequest()) return;
      if (!source) {
        setLoadInspection({ kind: "idle" });
        return;
      }
      // The active dataset's profile only describes a reload of that same file;
      // compared with another file it only warns about unrelated columns (UX-01).
      const reloadsActiveFile = datasetStatus.kind === "ready" && datasetStatus.dataset.fileName === source.fileName;
      const selectedImportProfile = queuedReusableTask?.task.importProfile
        ?? (reloadsActiveFile ? activeImportProfile : null);
      // Without doubts the file loads on its own; a saved task or a reload is reviewed.
      const mayLoadDirectly = !queuedReusableTask && !reloadsActiveFile && origin === "file";
      setDirectLoad(null);
      const startInspection = (inspection: LoadInspectionState) =>
        setLoadInspection(mayLoadDirectly ? directLoadInspection(inspection) : inspection);
      if (source.format === "excel") {
        if (!isCurrentRequest()) return;
        setLoadInspection({ kind: "workbook_inspecting", source });
        const sheets = await inspectWorkbookSheets(source.selectionId);
        if (!isCurrentRequest()) return;
        startInspection(workbookInspection({ ...source, sheets }, selectedImportProfile));
        return;
      }
      if (source.format === "csv" || source.format === "tsv") {
        if (!isCurrentRequest()) return;
        startInspection(delimitedHeaderInspection(source, selectedImportProfile));
        void requestDelimitedHeaderReview(source);
        return;
      }
      if (!isCurrentRequest()) return;
      startInspection(workbookInspection(source, selectedImportProfile));
      return;
    } catch (error: unknown) {
      if (!isCurrentRequest()) return;
      if (isCancellationError(error)) {
        setLoadInspection({ kind: "idle" });
        return;
      }
      const message = errorMessage(error);
      setLoadInspection((current) => setLoadInspectionError(current, message));
    } finally {
      if (isCurrentRequest()) {
        setLoadInspection((current) => current.kind === "inspecting" ? { kind: "idle" } : current);
        inspectionInFlightRef.current = false;
      }
    }
  }

  async function cancelWorkbookInspection() {
    if (loadInspection.kind !== "workbook_inspecting" || workbookInspectionCancellationPending) return;
    const source = loadInspection.source;
    setWorkbookInspectionCancellationPending(true);
    try {
      await cancelAndDiscardSelection(source);
    } finally {
      setWorkbookInspectionCancellationPending(false);
    }
  }

  // FUN-09: replacing the dataset asks first when its changes are not kept by a project.
  function whenWorkCanBeReplaced(action: () => void) {
    if (unsavedWork) {
      setDiscardRequest(() => action);
    } else {
      action();
    }
  }

  function selectDataset() {
    whenWorkCanBeReplaced(() => void inspectDatasetSource(pickDatasetSource()));
  }

  /** «Corregir la lectura»: the file opens its dialog even without doubts. */
  function selectDatasetToReview() {
    whenWorkCanBeReplaced(() => void inspectDatasetSource(pickDatasetSource(), "review"));
  }

  function selectSampleDataset(sampleId: string) {
    whenWorkCanBeReplaced(() => void inspectDatasetSource(inspectSampleDataset(sampleId)));
  }

  function selectRecentDataset(_item: RecentDataset) {
    // Recent entries never contain a path or reusable native selection. Reopen the picker.
    selectDataset();
  }

  function invalidateSelectionRequests() {
    inspectionRequestRef.current += 1;
    loadRequestRef.current += 1;
    headerPreviewRequestRef.current += 1;
    schemaPreviewRequestRef.current += 1;
    schemaPreviewActiveRequestRef.current = null;
    schemaPreviewInFlightRef.current = false;
  }

  async function cancelAndDiscardSelection(
    source: DatasetSourceInspection,
    pending: { cancelPending: boolean; discardPending: boolean } = {
      cancelPending: true,
      discardPending: true,
    },
  ) {
    if (selectionCancellationInFlightRef.current) return;
    selectionCancellationInFlightRef.current = true;
    inspectionInFlightRef.current = true;
    invalidateSelectionRequests();
    setLoadInspection({ kind: "selection_cancelling", source });

    let cancelPending = pending.cancelPending;
    let discardPending = pending.discardPending;
    const errors: string[] = [];
    if (cancelPending) {
      try {
        await cancelOperation("load");
        cancelPending = false;
      } catch (error: unknown) {
        errors.push(errorMessage(error));
      }
    }
    if (discardPending) {
      try {
        await discardDatasetSelection(source.selectionId);
        discardPending = false;
      } catch (error: unknown) {
        errors.push(errorMessage(error));
      }
    }

    if (cancelPending || discardPending) {
      setLoadInspection({
        kind: "selection_cancellation_failed",
        source,
        message: errors.join(" · "),
        cancelPending,
        discardPending,
      });
    } else {
      setLoadInspection({ kind: "idle" });
      inspectionInFlightRef.current = false;
    }
    selectionCancellationInFlightRef.current = false;
  }

  async function retrySelectionCancellation() {
    if (loadInspection.kind !== "selection_cancellation_failed") return;
    await cancelAndDiscardSelection(loadInspection.source, {
      cancelPending: loadInspection.cancelPending,
      discardPending: loadInspection.discardPending,
    });
  }

  async function cancelPendingSelection() {
    if (selectionCancellationInFlightRef.current) return;
    const source = loadInspection.kind === "sheet" || loadInspection.kind === "profile_review" || loadInspection.kind === "resource_preflight" || loadInspection.kind === "schema_mismatch"
      ? loadInspection.source
      : undefined;
    if (source) {
      await cancelAndDiscardSelection(source);
      return;
    }
    invalidateSelectionRequests();
    setLoadInspection({ kind: "idle" });
    inspectionInFlightRef.current = false;
  }

  // A CSV or TSV reviews its schema as soon as its headers are read, and again
  // after any change of headers or conventions: one click («Cargar archivo»)
  // instead of «Revisar esquema» first (UX-01). UX-08: a Parquet or JSON,
  // which has no headers to choose, reviews it as soon as it is selected.
  const directDecision = directLoadDecision(loadInspection);
  const reviewsWithoutHeaders = loadInspection.kind === "sheet"
    && (loadInspection.source.format === "parquet" || loadInspection.source.format === "json"
      || (loadInspection.source.format === "excel" && directDecision === "wait"));
  const autoSchemaReviewKey = loadInspection.kind === "sheet"
    && (reviewsWithoutHeaders
      || ((loadInspection.source.format === "csv" || loadInspection.source.format === "tsv") && loadInspection.headerReview))
    && !loadInspection.headerReviewLoading
    && !loadInspection.schemaPreview
    && !loadInspection.schemaPreviewLoading
    && !loadInspection.schemaPreviewError
    && !loadInspection.error
    && !encodingConversionPending
    ? [
      loadInspection.source.selectionId,
      loadInspection.headerMode,
      loadInspection.dateConvention,
      loadInspection.numberConvention,
      loadInspection.useSavedProfile,
    ].join(":")
    : null;
  const reviewSchemaAutomatically = useEffectEvent(() => handleSheetSelection({ kind: "confirmed" }));
  useEffect(() => {
    if (autoSchemaReviewKey !== null) reviewSchemaAutomatically();
  }, [autoSchemaReviewKey]);
  // Nothing to ask: load. Any doubt: the dialog opens with what was read.
  const settleDirectLoad = useEffectEvent(() => {
    if (directDecision === "load" && loadInspection.kind === "sheet") {
      const { fileName, format } = loadInspection.source;
      setDirectLoad({ fileName, headers: format !== "parquet" && format !== "json" });
      handleSheetSelection({ kind: "confirmed" });
    }
    if (directDecision === "review") setLoadInspection(reviewLoadInspection);
  });
  useEffect(() => {
    settleDirectLoad();
  }, [directDecision]);

  function handleSheetSelection(action: SheetSelectionAction) {
    if (action.kind === "cancelled") {
      void cancelPendingSelection();
      return;
    }
    if (action.kind === "confirmed") {
      if (loadInspection.kind === "sheet") {
        const requiresDelimitedPreview = loadInspection.source.format === "csv" || loadInspection.source.format === "tsv";
        if (requiresDelimitedPreview && !loadInspection.headerReview) return;
        const queuedProfile = queuedReusableTask?.task.importProfile;
        const queuedProfileIsApplicable = queuedProfile !== undefined &&
          importProfileApplicability(queuedProfile, loadInspection.source).kind === "applicable";
        const selectedProfile = queuedReusableTask
          ? queuedProfileIsApplicable ? queuedProfile : null
          : loadInspection.useSavedProfile ? loadInspection.savedProfile : null;
        const conventions = {
          dateConvention: loadInspection.dateConvention,
          numberConvention: loadInspection.numberConvention,
        };
        const profileWithConventions = selectedProfile
          ? { ...selectedProfile, ...conventions }
          : null;
        if (!loadInspection.schemaPreview) {
          void previewSelectedSchema(loadInspection, profileWithConventions, conventions);
          return;
        }
        const schemaMismatch = loadInspection.schemaPreview.schemaMismatch !== null;
        const profileToApply = schemaMismatch ? null : profileWithConventions;
        void loadSelection(
          loadInspection.source,
          loadInspection.source.format === "excel" ? loadInspection.selectedSheetId : null,
          loadInspection.source.format === "excel" || loadInspection.source.format === "csv" || loadInspection.source.format === "tsv"
            ? loadInspection.headerMode
            : null,
          profileToApply,
          profileToApply,
          queuedReusableTask?.task ?? null,
          schemaMismatch,
          conventions,
        );
      }
      return;
    }
    schemaPreviewRequestRef.current += 1;
    setLoadInspection((current) => updateSheetSelection(current, action));
  }

  function handleProfileReviewAction(action: ProfileReviewAction) {
    if (loadInspection.kind !== "profile_review") return;
    if (action.kind === "cancelled") {
      void cancelPendingSelection();
      return;
    }
    const { source, profile } = loadInspection;
    if (action.kind === "use_defaults") {
      void loadSelection(
        source,
        null,
        null,
        null,
        null,
        queuedReusableTask?.task ?? null,
      );
      return;
    }
    if (action.kind === "use_profile") {
      void loadSelection(
        source,
        null,
        null,
        profile,
        profile,
        queuedReusableTask?.task ?? null,
      );
      return;
    }
  }

  function handleResourcePreflightAction(action: ResourcePreflightAction) {
    if (loadInspection.kind !== "resource_preflight") return;
    if (action.kind === "cancelled") {
      void cancelPendingSelection();
      return;
    }
    const { source } = loadInspection;
    const selectedProfile = queuedReusableTask?.task.importProfile ?? activeImportProfile;
    const applicableProfile = selectedProfile &&
      importProfileApplicability(selectedProfile, source).kind === "applicable"
      ? selectedProfile
      : null;
    void loadSelection(
      source,
      source.sheets[0]?.id ?? null,
      applicableProfile?.headerMode ?? null,
      applicableProfile,
      applicableProfile,
      queuedReusableTask?.task ?? null,
    );
  }

  function handleSchemaMismatchAction(action: SchemaMismatchAction) {
    if (loadInspection.kind !== "schema_mismatch") return;
    if (action.kind === "cancelled") {
      void cancelPendingSelection();
      return;
    }
    const { source, profile, sheetId, headerMode } = loadInspection;
    // The user explicitly approved the changed schema. Import remains lexical;
    // no casts, column aliases, or sample values are applied.
    void loadSelection(source, sheetId, headerMode, null, profile, queuedReusableTask?.task ?? null, true);
  }

  async function cancelDatasetLoad() {
    setDatasetStatus(requestDatasetLoadCancellation);
    try {
      await cancelOperation("load");
    } catch (error: unknown) {
      const message = errorMessage(error);
      setDatasetStatus((current) => recoverDatasetLoadCancellationFailure(current, message));
    }
  }

  async function changePage(offset: number) {
    if (datasetStatus.kind !== "ready" || datasetStatus.pageLoading) return;

    const previous = datasetStatus;
    const requestedRevision = datasetRevisionRef.current;
    const requestId = ++pageRequestRef.current;
    setDatasetStatus(beginPageLoad(previous));

    try {
      const page = await getDatasetPage(offset, PAGE_SIZE);
      if (datasetRevisionRef.current !== requestedRevision || pageRequestRef.current !== requestId) return;
      if (pageCancellationRequestRef.current === requestId) {
        setDatasetStatus(previous);
        return;
      }
      setDatasetStatus(completePageLoad(previous, page));
    } catch (error: unknown) {
      if (datasetRevisionRef.current !== requestedRevision || pageRequestRef.current !== requestId) return;
      if (isCancellationError(error)) {
        setDatasetStatus(previous);
        return;
      }
      const message = errorMessage(error);
      setDatasetStatus(failPageLoad(previous, message));
    } finally {
      if (pageRequestRef.current === requestId) {
        if (pageCancellationRequestRef.current === requestId) {
          pageCancellationRequestRef.current = null;
          setPageCancellationPending(false);
        }
      }
    }
  }

  async function cancelPageChange() {
    if (datasetStatus.kind !== "ready" || !datasetStatus.pageLoading) return;
    const requestId = pageRequestRef.current;
    if (pageCancellationRequestRef.current === requestId) return;
    pageCancellationRequestRef.current = requestId;
    setPageCancellationPending(true);
    try {
      await cancelOperation("datasetPage");
    } catch {
      if (pageCancellationRequestRef.current === requestId) {
        pageCancellationRequestRef.current = null;
        setPageCancellationPending(false);
      }
    }
  }

  const readyDataset = datasetStatus.kind === "ready" ? datasetStatus : undefined;
  const retainedDataset =
    datasetStatus.kind === "loading" ? datasetStatus.previous : undefined;
  const activeDataset = readyDataset ?? retainedDataset;
  const reusableTaskSchema: ReusableTaskSchema | null = activeDataset
    ? activeImportProfile?.schema
      ?? activeDataset.dataset.columns.map(({ name, dataType }) => ({ name, dataType }))
    : null;
  const reusableTaskDraft = activeDataset && activeImportProfile
    ? {
        version: 1 as const,
        importProfile: activeImportProfile,
        recipe: recipeDraft,
        exceptionPolicy: createReusableTaskExceptionPolicy(activeImportProfile.schema, recipeDraft),
        qualityRules: delivery.qualityRules,
        outputFormat: reusableOutputFormat(delivery.exportFormat),
        privacyMode: delivery.privacyMode,
        ...(prepare.cleaning ? { cleaning: prepare.cleaning } : {}),
        ...(parquetReport ? { reportDesign: parquetReport } : {}),
      }
    : null;
  const pendingRecipe = activeTask?.hasRecipe && !prepare.recipeApplied ? recipeDraft : null;
  const taskPlan: TaskPlan | null = activeTask && (activeTask.cleaning || pendingRecipe)
    ? { name: activeTask.name, cleaning: activeTask.cleaning, recipe: pendingRecipe }
    : null;
  const operationBusy = coreOperationBusy || loadSelectionBusy || projects.isBusy;
  operationBusyRef.current = operationBusy;
  const navigationBusy = foregroundOperationBusy || loadSelectionBusy || projects.operation.kind === "working";
  // Names only (no data): lets native probes tell which operation keeps the app busy.
  const busyFlags: BusyFlags = {
    dataset: datasetStatus.kind === "loading",
    page: datasetStatus.kind === "ready" && datasetStatus.pageLoading,
    profile: profileStatus.kind === "loading",
    prepare: prepare.changeStatus.kind === "working",
    qualityGate: delivery.contract.gate.kind === "loading",
    exportRunning: delivery.exportStatus.kind === "loading",
    comparison: review.comparison.status.kind === "loading",
    join: review.comparison.joinStatus.kind === "loading",
    reviewMutation: review.comparison.mutationStatus?.kind === "running" || review.comparison.mutationStatus?.kind === "finalizing",
    selection: loadSelectionBusy ? `${loadInspection.kind}${selectionFinalizing ? "+finalizing" : ""}` : null,
    project: projects.operation.kind === "working",
    autosave: projects.autoSave.kind === "saving",
  };
  const busyReasons = busyReasonCodes(busyFlags);
  const busyReasonText = busyReasonMessage(busyFlags);
  const busyReasonPhraseText = busyReasonPhrase(busyFlags);
  const activeStep = stepForPhase(activePhase);
  const nextStep = workflowSteps[workflowSteps.findIndex((step) => step.id === activePhase) + 1];
  const profileGatedPhase = activePhase === "prepare";
  const primaryNextLabel = profileGatedPhase && profileStatus.kind !== "ready"
    ? profileStatus.kind === "loading" ? "Analizando calidad…" : "Analizar calidad"
    : `Continuar a ${nextStep?.label ?? ""}`;

  function handleNextPhase() {
    if (!nextStep) return;
    if (profileGatedPhase && profileStatus.kind !== "ready") {
      if (profileStatus.kind !== "loading") void review.analyzeQuality();
      return;
    }
    goToStep(nextStep.id);
  }

  function goToStep(phase: WorkflowPhase) {
    if (phase === "deliver") {
      setCompletedPhaseRevisions((current) => ({ ...current, prepare: datasetRevisionRef.current }));
    }
    setActivePhase(phase);
  }

  function isStepComplete(phase: WorkflowPhase): boolean {
    if (phase === "deliver") return delivery.exportStatus.kind === "success";
    if (completedPhaseRevisions[phase] === datasetRevision) return true;
    // Undoing every change back to the loaded data leaves nothing prepared.
    return phase === "prepare"
      && prepare.changeStatus.kind === "applied"
      && !(prepare.changeStatus.origin === "undo" && !prepare.historyStatus.canUndo);
  }

  function openMore(item: MoreItem) {
    if (item === "sql") {
      setSqlConsoleOpen(true);
    } else if (item === "review" || item === "explore") {
      if (item === "review") review.setReviewTab("preview");
      setActivePhase(item);
    } else {
      setRequestedTool(item);
      setActivePhase("prepare");
    }
  }

  function applyReusableTask(task: ReusableTask, preserveActiveImportProfile = false) {
    setQueuedReusableTask(null);
    setReusableTaskApplicationReview(null);
    if (!preserveActiveImportProfile) setActiveImportProfile(task.importProfile);
    setRecipeDraft(task.recipe);
    setActiveExceptionPolicy(task.exceptionPolicy ?? null);
    setActiveTask({ name: task.name, cleaning: task.cleaning ?? null, hasRecipe: task.recipe !== null });
    // Its columns may not exist until the cleaning runs: Entregar checks it then.
    setSavedReport(task.reportDesign ? { design: task.reportDesign, dataset: null } : null);
    delivery.applySettings({
      qualityRules: task.qualityRules,
      exportFormat: task.outputFormat,
      privacyMode: task.privacyMode,
    });
    setRecipeSession((current) => current + 1);
    setCompletedPhaseRevisions({ load: datasetRevisionRef.current });
    setActivePhase("prepare");
  }

  function handleRecipeDraftChange(draft: SavedRecipe) {
    setRecipeDraft(draft);
    setActiveExceptionPolicy((current) => current
      ? refreshReusableTaskExceptionPolicy(current, draft) ?? null
      : null);
  }

  function prepareReusableTaskImport(taskId: string, task: ReusableTask) {
    setReusableTaskApplicationReview(null);
    setQueuedReusableTask({ id: taskId, task });
  }

  function applyReviewedReusableTask() {
    const pendingReview = reusableTaskApplicationReview;
    if (!pendingReview) return;
    applyReusableTask(pendingReview.task, true);
  }

  function dismissReusableTaskApplicationReview() {
    setReusableTaskApplicationReview(null);
  }

  // The profile notice of Limpiar carries «Reintentar análisis» itself, for an
  // error and for a cancelled analysis; Cargar puts its own «Continuar» by the file.
  const showsNextStep = activePhase === "prepare"
    && profileStatus.kind !== "error" && profileStatus.kind !== "cancelled";
  const loadRuntime: LoadRuntimeState = status.kind === "ready"
    ? { kind: "connected" }
    : status.kind === "browser"
      ? { kind: "browser" }
      : status.kind === "error"
        ? { kind: "unavailable", error: status.message }
        : { kind: "unavailable" };

  return (
    <div className="app-shell">
      <a className="skip-link" href="#main-content">Saltar al contenido principal</a>
      <p className="visually-hidden" aria-live="polite" aria-atomic="true">
        Etapa activa: {phaseLabels[activePhase]}.
      </p>
      {/* AUD-059: one reason that the disabled controls point to with aria-describedby.
          No live role: it changes on every page load and autosave, and would be announced each time. */}
      <p id="busy-reason" className="visually-hidden">{busyReasonText}</p>
      <aside className="app-sidebar" aria-label="Navegación principal">
        {/* ACC-11: inside the navigation landmark, and only while it applies. */}
        {!activeDataset && (
          <p id="dataset-required-hint" className="visually-hidden">
            Carga un archivo para habilitar las etapas Limpiar y Entregar.
          </p>
        )}
        <div className="app-brand">
          <h1 id="app-title"><svg className="app-brand__mark" viewBox="0 0 24 24" aria-hidden="true"><path d="M2 5h4v2H2zM18 5h4v2h-4z" /><path opacity=".5" d="M2 11h4v2H2zM18 11h4v2h-4zM2 17h4v2H2zM18 17h4v2h-4z" /><rect x="9" y="2" width="6" height="20" rx="1.5" /></svg>Columnia</h1>
        </div>

        <div className="flow-nav">
          <nav className="flow-nav__list" aria-label="Flujo de preparación de datos">
            {workflowSteps.map((phase, phaseIndex) => {
              const available = phase.id === "load" || Boolean(activeDataset);
              const phaseComplete = isStepComplete(phase.id);
              const current = phase.id === activeStep;
              const phaseState = current ? "current" : phaseComplete ? "complete" : "upcoming";
              return (
                <button
                  key={phase.id}
                  type="button"
                  aria-description={phaseComplete ? "Completada" : undefined}
                  className={`flow-nav__item flow-nav__item--${phaseState}`}
                  aria-current={current ? "step" : undefined}
                  aria-disabled={!available || undefined}
                  aria-describedby={[!available && "dataset-required-hint", navigationBusy && "busy-reason"].filter(Boolean).join(" ") || undefined}
                  onMouseEnter={() => preloadPhase(phase.id)}
                  onFocus={() => preloadPhase(phase.id)}
                  onClick={() => available && goToStep(phase.id)}
                  disabled={navigationBusy}
                  title={!available ? "Carga un archivo para habilitar esta etapa" : undefined}
                >
                  <span className="flow-nav__marker" aria-hidden="true">
                    {phaseComplete ? <Icon name="check" size={16} /> : phaseIndex + 1}
                  </span>
                  <span className="flow-nav__copy">
                    <strong>{phase.label}</strong>
                    {current && (
                      <small className="flow-nav__description" aria-hidden="true">{phase.description}</small>
                    )}
                  </span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="sidebar__tools">
          <details
            className="sidebar__utilities"
            ref={utilitiesDetailsRef}
            open={sidebarUtilitiesOpen}
          >
          <summary
            onClick={(event) => {
              event.preventDefault();
              const details = event.currentTarget.parentElement;
              const willOpen = !(details instanceof HTMLDetailsElement && details.open);
              setSidebarUtilitiesOpen(willOpen);
              if (willOpen) setSidebarLegalOpen(false);
            }}
          >
            <Icon name="sliders" size={18} /><span>Preferencias y recursos</span>
          </summary>
          <div className="sidebar__utilities-content">
            {/* The theme is what people change most; the resource monitor is technical detail. */}
            <ThemeSwitcher />
            <Suspense fallback={null}>
              <ResourceMonitor
                enabled={status.kind === "ready"}
                visible={sidebarUtilitiesOpen}
                observeUsage={sidebarUtilitiesOpen}
                performanceProfile={performanceProfile}
                onPerformanceProfileChange={(profile) => {
                  setPerformanceProfile(profile);
                  if (!projects.activeProject) writePerformanceProfile(profile);
                }}
              />
              {/* Builds without an updater have nothing the user can do here. */}
              {status.kind === "ready" && status.info?.updaterConfigured === true && (
                <UpdatePanel enabled currentVersion={status.info.version} />
              )}
            </Suspense>
            <button
              type="button"
              className="sidebar__diagnostics-trigger"
              onMouseEnter={() => void loadDiagnosticsDialog()}
              onFocus={() => void loadDiagnosticsDialog()}
              onClick={() => {
                setSidebarUtilitiesOpen(false);
                setDiagnosticsOpen(true);
              }}
            >
              Crear informe de diagnóstico
            </button>
          </div>
          </details>

          <details className="sidebar__legal" ref={legalDetailsRef} open={sidebarLegalOpen}>
          <summary
            onClick={(event) => {
              event.preventDefault();
              const details = event.currentTarget.parentElement;
              const willOpen = !(details instanceof HTMLDetailsElement && details.open);
              setSidebarLegalOpen(willOpen);
              if (willOpen) setSidebarUtilitiesOpen(false);
            }}
          >
            <Icon name="lock" size={18} /><span>Licencia y privacidad</span>
          </summary>
          <div
            className="sidebar__legal-content"
            role="region"
            aria-labelledby="legal-panel-title"
            aria-describedby="legal-panel-summary"
          >
            <h2 id="legal-panel-title">Licencia y privacidad de Columnia</h2>
            <p id="legal-panel-summary"><strong>Columnia</strong> procesa los datos en este equipo. Solo se conecta a un servidor cuando lo eliges: para leer una tabla en Cargar (conexión que solo lee, con confirmación) o para escribir en Entregar (exportación explícita). Solo esas exportaciones envían filas fuera de este equipo.</p>
            <p><strong>Versión:</strong> {status.kind === "ready" && status.info ? status.info.version : "no disponible"}</p>
            <h2>Licencia</h2>
            <p>El producto se distribuye bajo MIT. Las dependencias conservan sus avisos en <code>THIRD_PARTY_NOTICES.md</code>.</p>
            <h2>Privacidad local</h2>
            <p>Los archivos seleccionados, proyectos, perfiles y artefactos temporales permanecen en el dispositivo, salvo las filas que el usuario elija enviar mediante una exportación ODBC explícita. Cuando se elige una base de datos en Cargar, se abre además una conexión que solo lee, con confirmación; las filas leídas se quedan en este equipo. La cadena de conexión y la contraseña solo viven durante esa sesión. No se usan telemetría, cuentas ni analítica remota.</p>
            <h2>Retención y borrado</h2>
            <p>El usuario controla la carpeta de proyectos y puede eliminar proyectos desde la aplicación o borrar sus archivos locales. Las copias que ya no se usan se borran solas pasada una hora.</p>
          </div>
          </details>
        </div>
      </aside>

      <main id="main-content" className="app-main" tabIndex={-1}>
        {/* The dataset being worked on, its save state and the engine: context for every phase. */}
        <header className="app-topbar" ref={topbarRef}>
          <div className="dataset-bar">
            <span className="icon-tile dataset-bar__icon" aria-hidden="true"><Icon name="file" size={22} /></span>
            <div className="dataset-bar__copy">
              <p className="visually-hidden">Archivo abierto:</p>
              <p className="dataset-bar__name" title={activeDataset?.dataset.fileName}>
                {activeDataset ? activeDataset.dataset.fileName : "Sin archivo"}
              </p>
              <p className="dataset-bar__meta">
                {activeDataset
                  ? `${plural(activeDataset.dataset.rowCount, "fila", "filas")} · ${plural(activeDataset.dataset.columnCount, "columna", "columnas")} · ${formatBytes(activeDataset.dataset.fileSizeBytes)}`
                  : "Elige una fuente en Cargar para empezar"}
              </p>
              {activeDataset && <ImportOriginNotice origin={importOrigin} />}
            </div>
          </div>
          <div className="app-topbar__status">
            <div
              className={`engine-status engine-status--${status.kind}`}
              role={status.kind === "error" ? "alert" : "status"}
              aria-live={status.kind === "error" ? "assertive" : "polite"}
              aria-atomic="true"
            >
              {status.kind === "loading" && "Conectando con el motor local…"}
              {status.kind === "browser" && "Vista web · motor no conectado"}
              {status.kind === "ready" && <span className="visually-hidden">Motor local listo</span>}
              {status.kind === "error" && `Error del motor: ${status.message}`}
            </div>
            {activeDataset && status.kind === "ready" && (
              <MoreMenu
                groups={MORE_GROUPS}
                disabled={(item) => item !== "sql" && navigationBusy}
                onSelect={openMore}
              />
            )}
            {activeDataset && status.kind === "ready" && (
              <SidebarSave
                fileName={activeDataset.dataset.fileName}
                activeProject={projects.activeProject}
                autoSave={projects.autoSave}
                pendingChanges={unsavedWork}
                operation={projects.operation}
                disabled={projects.isBusy || coreOperationBusy || loadSelectionBusy}
                busyReason={busyReasonPhraseText}
                onSave={(name) => void projects.save(name)}
              />
            )}
          </div>
        </header>

        <section
          className={`workspace workspace--${activePhase}`}
          aria-label={`Etapa ${phaseLabels[activePhase]}`}
          aria-busy={operationBusy}
          data-busy-reasons={busyReasons || undefined}
        >
          <div
            ref={stageRef}
            className="workspace__stage"
            key={activePhase}
            tabIndex={-1}
            aria-label={`Contenido de la etapa ${phaseLabels[activePhase]}`}
          >
          <ErrorBoundary
            resetKey={activePhase}
            fallback={(error, retry) => <PhaseErrorMessage error={error} onRetry={retry} />}
          >
          <Suspense fallback={<div className="phase-loading" role="status">Cargando etapa…</div>}>
            {activePhase === "load" && (
              <LoadPhase
                runtime={loadRuntime}
                reusableTaskPanel={(
                  <Suspense fallback={null}>
                    <ReusableTaskPanel
                      connected={isTauriRuntime()}
                      blocked={operationBusy}
                      schema={reusableTaskSchema}
                      draft={reusableTaskDraft}
                      unrepeatedChanges={prepare.unrepeatedChanges}
                      onApply={applyReusableTask}
                      onPrepareImport={prepareReusableTaskImport}
                      pendingTaskId={queuedReusableTask?.id ?? null}
                      pendingTaskName={queuedReusableTask?.task.name ?? null}
                      onClearPendingImport={() => setQueuedReusableTask(null)}
                    />
                  </Suspense>
                )}
                databaseImportPanel={(
                  <Suspense fallback={<p className="load-panel-loading" role="status">Cargando la conexión a bases de datos…</p>}>
                    <LazyDatabaseImportPanel
                      connected={loadRuntime.kind === "connected"}
                      blocked={operationBusy}
                      onImport={(run) => whenWorkCanBeReplaced(() => void inspectDatasetSource(run(), "database"))}
                      onImported={(selectionId, origin, read) => {
                        pendingImportOriginRef.current = { selectionId, origin };
                        setDatabaseRead(read);
                      }}
                      reviewingSelectionId={"source" in loadInspection && loadInspection.kind !== "selection_cancelling"
                        ? loadInspection.source.selectionId
                        : null}
                    />
                  </Suspense>
                )}
                databaseRead={databaseRead}
                pendingTaskName={queuedReusableTask?.task.name ?? null}
                disabled={operationBusy}
                datasetStatus={datasetStatus}
                inspection={loadInspection}
                recentDatasets={recentDatasets}
                sampleDatasets={sampleDatasets}
                onSelect={selectDataset}
                onReviewReading={selectDatasetToReview}
                onContinue={handleNextPhase}
                continueDisabled={navigationBusy}
                onSelectSample={selectSampleDataset}
                onSelectRecent={selectRecentDataset}
                onClearRecent={() => setRecentDatasets([])}
                onRemoveRecent={(id) => setRecentDatasets((current) => removeRecentDataset(current, id))}
                onSheetAction={handleSheetSelection}
                onRetryHeaderPreview={retryDelimitedHeaderReview}
                onConvertEncoding={() => void convertSelectionEncoding()}
                onReinterpret={(delimiter, encoding) => void convertSelectionEncoding({ delimiter, encoding })}
                previousExitUnclean={previousExitUnclean}
                lastSavedProject={projects.catalog.kind === "ready" ? projects.catalog.projects[0] ?? null : undefined}
                onDismissPreviousExit={() => setPreviousExitUnclean(false)}
                setAsideCatalogs={setAsideCatalogs}
                onDismissSetAsideCatalogs={() => setSetAsideCatalogs([])}
                recentCrashReports={recentCrashReports}
                onDismissCrashReports={() => setRecentCrashReports(0)}
                encodingConversionPending={encodingConversionPending}
                onProfileReviewAction={handleProfileReviewAction}
                onResourcePreflightAction={handleResourcePreflightAction}
                onSchemaMismatchAction={handleSchemaMismatchAction}
                onCancelLoad={() => void cancelDatasetLoad()}
                workbookInspectionCancellationPending={workbookInspectionCancellationPending}
                onCancelWorkbookInspection={() => void cancelWorkbookInspection()}
                onRetrySelectionCancellation={() => void retrySelectionCancellation()}
              >
                <Suspense fallback={<p className="load-panel-loading" role="status">Cargando proyectos guardados…</p>}>
                  <LazyProjectsPanel
                    catalog={projects.catalog}
                    catalogCancellationPending={projects.catalogCancellationPending}
                    onCancelCatalogLoad={() => void projects.cancelCatalogLoad()}
                    operation={projects.operation}
                    deletion={projects.deletion}
                    activeProject={projects.activeProject}
                    versions={projects.versions}
                    versionsCancellationPending={projects.versionsCancellationPending}
                    autoSave={projects.autoSave}
                    autoSaveEnabled={projects.autoSaveEnabled}
                    datasetFileName={activeDataset?.dataset.fileName ?? null}
                    disabled={operationBusy}
                    saveCancellationPending={projects.saveCancellationPending}
                    autoSaveCancellationPending={projects.autoSaveCancellationPending}
                    deleteCancellationPending={projects.deleteCancellationPending}
                    openCancellationPending={projects.openCancellationPending}
                    restoreCancellationPending={projects.restoreCancellationPending}
                    onSave={(name) => void projects.save(name)}
                    onSaveCopy={(name) => void projects.save(name, { asCopy: true })}
                    onCancelSave={() => void projects.cancelSave()}
                    onOpen={(projectId) => whenWorkCanBeReplaced(() => void projects.open(projectId))}
                    onCancelOpen={() => void projects.cancelOpen()}
                    onRestore={(projectId, versionId) => whenWorkCanBeReplaced(() => void projects.restore(projectId, versionId))}
                    onCancelRestore={() => void projects.cancelRestore()}
                    onCancelAutoSave={() => void projects.cancelAutoSave()}
                    onAutoSaveChange={projects.setAutoSaveEnabled}
                    onDeleteRequest={projects.requestDelete}
                    onDeleteCancel={projects.cancelDelete}
                    onDeleteConfirm={() => void projects.confirmDelete()}
                    onCancelDeleteOperation={() => void projects.cancelProjectDelete()}
                    onCancelVersionsLoad={() => void projects.cancelVersionsLoad()}
                    onRetryVersions={() => {
                      if (projects.activeProject) void projects.refreshVersions(projects.activeProject.id);
                    }}
                    onRetry={() => void projects.refresh()}
                    onClearFeedback={projects.clearFeedback}
                  />
                </Suspense>
              </LoadPhase>
            )}

            {activePhase === "review" && readyDataset && (
              <ReviewPhase
                datasetStatus={readyDataset}
                profileStatus={profileStatus}
                reviewTab={review.reviewTab}
                onTabChange={review.setReviewTab}
                onPageChange={changePage}
                onCancelPageChange={() => void cancelPageChange()}
                pageCancellationPending={pageCancellationPending}
                onCancelProfile={() => void review.cancelProfile()}
                comparison={review.comparison}
                onRetryProfile={() => void review.analyzeQuality()}
                onCombineInPrepare={() => openMore("combine")}
                datasetRevision={datasetRevision}
                currentChange={currentChangeLabel(prepare.historyStatus)}
                analysisSampleRows={review.analysisSampleRows}
                onAnalysisSampleRowsChange={review.setAnalysisSampleRows}
              />
            )}

            {/* Once something changes, reading the file again is no longer the question. */}
            {activePhase === "prepare" && readyDataset && directLoad && prepare.changeStatus.kind === "idle" && (
              <DirectLoadNotice
                {...directLoad}
                onReview={selectDatasetToReview}
                onDismiss={() => {
                  setDirectLoad(null);
                  stageRef.current?.focus({ preventScroll: true });
                }}
              />
            )}
            {activePhase === "prepare" && readyDataset && (
              <PreparePhase
                dataset={readyDataset.dataset}
                datasetRevision={datasetRevision}
                collapseTools
                requestedTool={requestedTool}
                onRequestedToolHandled={clearRequestedTool}
                onReturnToLoad={() => setActivePhase("load")}
                profileStatus={profileStatus}
                changeStatus={prepare.changeStatus}
                historyStatus={prepare.historyStatus}
                qualityRules={delivery.qualityRules}
                recipeDraft={recipeDraft}
                recipeSession={recipeSession}
                onCancelProfile={() => void review.cancelProfile()}
                onCancelPrepare={prepare.cancelCurrent}
                onRemoveNearDuplicates={prepare.applyNearDuplicateRemoval}
                onRemoveEmptyRows={prepare.applyEmptyRowRemoval}
                onRemoveConstantColumns={prepare.applyConstantColumnRemoval}
                onRemoveEmptyColumns={prepare.applyEmptyColumnRemoval}
                onRemoveHighNullColumns={prepare.applyHighNullColumnRemoval}
                onRemoveIdentifierColumns={prepare.applyIdentifierColumnRemoval}
                onRemovePersonalColumns={prepare.applyPersonalColumnRemoval}
                onMaskPersonalValues={prepare.applyPersonalValueMasking}
                onNormalizeBooleans={prepare.applyBooleanNormalization}
                onParseDates={prepare.applyDateParsing}
                onCastNumeric={prepare.applyNumericCast}
                onFixEncoding={prepare.applyEncodingFix}
                onNullifyInvalidTypes={prepare.applyInvalidTypeCleanup}
                onImputeMissingValues={prepare.applyMissingValueImputation}
                onImputeCategoricalValues={prepare.applyCategoricalImputation}
                onImputeOutliers={prepare.applyOutlierImputation}
                onCapOutliers={prepare.applyOutlierCapping}
                onDropOutliers={prepare.applyOutlierRemoval}
                onEnableRowAudit={prepare.applyRowAudit}
                onApplyRecommended={prepare.applyRecommendedCorrections}
                onNormalizeText={prepare.normalizeText}
                onApplyTransforms={prepare.applyStructuralTransforms}
                onRecipeDraftChange={handleRecipeDraftChange}
                recipeEdit={recipeEdit?.session === recipeSession ? recipeEdit.draft : null}
                onRecipeEditChange={(draft) => setRecipeEdit(draft ? { session: recipeSession, draft } : null)}
                onUndo={prepare.undoChange}
                onRedo={prepare.redoChange}
                comparison={review.comparison}
                onRetryProfile={() => void review.analyzeQuality()}
                onContinue={() => goToStep("deliver")}
                task={taskPlan}
              />
            )}

            {activePhase === "explore" && readyDataset && (
              <ExplorePhase
                key={exploreSession}
                dataset={readyDataset.dataset}
                datasetRevision={datasetRevision}
                profileReady={profileStatus.kind === "ready"}
                initialFilters={exploreFilters.revision === datasetRevision ? exploreFilters.filters : undefined}
                onFiltersChange={changeExploreFilters}
                initialLayout={exploreLayout}
                onLayoutChange={setExploreLayout}
                onGoToPrepare={() => setActivePhase("prepare")}
                onCreateReport={(seed) => {
                  setReportSeed(seed);
                  goToStep("deliver");
                }}
              />
            )}

            {activePhase === "deliver" && readyDataset && (
              <DeliveryPhase
                dataset={readyDataset.dataset}
                reportSeed={reportSeed}
                onReportSeedUsed={() => setReportSeed(null)}
                savedReport={savedReport}
                onSavedReportChange={setSavedReport}
                onReviewPreparation={() => setActivePhase("prepare")}
                personalDataColumns={personalDataColumnNames(
                  profileStatus.kind === "ready" ? profileStatus.profile.columns : null,
                )}
                suggestedRules={suggestedDeliveryRules}
                columnProfiles={profileStatus.kind === "ready" ? profileStatus.profile.columns : null}
                excelLimitIssues={excelLimitIssues(
                  readyDataset.dataset.rowCount,
                  profileStatus.kind === "ready" ? profileStatus.profile.columns : null,
                )}
                importOrigin={importOrigin}
                recipeDraft={recipeDraft}
                preparationChanges={prepare.historyStatus.entries
                  .filter((entry) => entry.index > 0 && entry.index <= prepare.historyStatus.currentIndex)
                  .map((entry) => entry.label)}
                contract={delivery.contract}
                exportState={delivery.exportStatus}
                exportFormat={delivery.exportFormat}
                onExportFormatChange={delivery.setExportFormat}
                privacyMode={delivery.privacyMode}
                onPrivacyModeChange={delivery.setPrivacyMode}
                onContractAction={delivery.updateContract}
                onExport={delivery.exportActiveDataset}
                onCancelExport={() => void delivery.cancelExport()}
              />
            )}
          </Suspense>
          </ErrorBoundary>
          </div>
          {activeDataset && (activeStep !== activePhase || showsNextStep) && (
          <footer className="flow-footer flow-footer--terminal" aria-label="Navegación entre etapas">
            <div className="flow-footer__actions">
              {showsNextStep ? (
                <button
                  type="button"
                  className="primary-action flow-footer__next-action"
                  onMouseEnter={() => preloadPhase("deliver")}
                  onFocus={() => preloadPhase("deliver")}
                  onClick={handleNextPhase}
                  disabled={navigationBusy || profileStatus.kind === "loading"}
                  aria-describedby={navigationBusy || profileStatus.kind === "loading" ? "busy-reason" : undefined}
                >
                  {primaryNextLabel}<Icon name="arrow" size={18} />
                </button>
              ) : (
                <button
                  type="button"
                  className="secondary-action"
                  onClick={() => setActivePhase(activeStep)}
                  disabled={navigationBusy}
                  aria-describedby={navigationBusy ? "busy-reason" : undefined}
                >
                  <Icon name="back" size={18} />Volver a {phaseLabels[activeStep]}
                </button>
              )}
            </div>
          </footer>
          )}
        </section>
      </main>

      {sqlConsoleOpen && activeDataset && (
        <ModalDialog
          role="dialog"
          variant="drawer"
          labelledBy="sql-console-title"
          describedBy="sql-console-description"
          onDismiss={() => setSqlConsoleOpen(false)}
        >
          <div className="sql-console">
            <div className="sql-console__heading">
              <div>
                <h2 id="sql-console-title">Consulta SQL</h2>
                <p id="sql-console-description">
                  Consulta {activeDataset.dataset.fileName} sin modificarlo.
                </p>
              </div>
              <button type="button" className="secondary-action" onClick={() => setSqlConsoleOpen(false)}>
                Cerrar
              </button>
            </div>
            <Suspense fallback={<p className="phase-loading" role="status">Cargando la consulta…</p>}>
              <SqlConsolePanel
                columnNames={activeDataset.dataset.columns.map((column) => column.name).filter((name) => !isRowAuditColumn(name))}
                comparisonAvailable={review.comparison.status.kind === "ready"}
                queryHistory={review.sqlHistory}
                onQueryHistoryChange={review.setSqlHistory}
                draft={sqlConsoleDraft}
                onDraftChange={setSqlConsoleDraft}
                queryEngine={review.queryEngine}
                onQueryEngineChange={review.setQueryEngine}
                datasetRevision={datasetRevision}
              />
            </Suspense>
          </div>
        </ModalDialog>
      )}

      {reusableTaskApplicationReview && (
        <ModalDialog
          role="dialog"
          labelledBy="reusable-task-apply-title"
          describedBy="reusable-task-apply-description"
          onDismiss={dismissReusableTaskApplicationReview}
        >
          <p className="eyebrow">Tarea reutilizable</p>
          <h2 id="reusable-task-apply-title">Revisa la configuración guardada</h2>
          <p id="reusable-task-apply-description">
            Se importó el archivo con {reusableTaskApplicationReview.importProfileUsed
              ? `el perfil de “${reusableTaskApplicationReview.task.name}”`
              : "la interpretación predeterminada"}.
            Elige si aplicas los ajustes restantes al espacio de trabajo.
          </p>
          <div className="sheet-import-summary">
            <dl>
              <div>
                <dt>Limpieza</dt>
                <dd>{taskCleaningText(reusableTaskApplicationReview.task)}</dd>
              </div>
              <div>
                <dt>Reglas de calidad</dt>
                <dd>{reusableTaskApplicationReview.task.qualityRules.length}</dd>
              </div>
              <div>
                <dt>Salida y privacidad</dt>
                <dd>{reusableTaskApplicationReview.task.outputFormat.toUpperCase()} · {reusableTaskApplicationReview.task.privacyMode}</dd>
              </div>
            </dl>
          </div>
          {reusableTaskApplicationReview.schemaMismatchConfirmed && (
            <p className="notice" role="note">
              Confirmaste un esquema distinto. Las decisiones de conversión ligadas al esquema guardado quedan invalidadas. Revisa las columnas de la receta y las reglas antes de continuar; ninguna transformación se ejecutará ahora.
            </p>
          )}
          <p className="notice" role="note">
            La receta se cargará como borrador editable y no cambiará filas hasta que la revises y la ejecutes. No se guardaron credenciales ni autorización de sobrescritura.
          </p>
          <div className="sheet-dialog__actions">
            <button type="button" className="secondary-action" onClick={dismissReusableTaskApplicationReview}>
              Seguir sin esos ajustes
            </button>
            <button type="button" className="primary-action" onClick={applyReviewedReusableTask}>
              Aplicar tarea guardada
            </button>
          </div>
        </ModalDialog>
      )}

      {discardRequest && (
        <ModalDialog
          role="alertdialog"
          labelledBy="discard-work-title"
          describedBy="discard-work-description"
          onDismiss={() => setDiscardRequest(null)}
        >
          <h2 id="discard-work-title">Cambios sin guardar</h2>
          <p id="discard-work-description">
            Los cambios de este archivo no están guardados en un proyecto. Si continúas, se perderán.
          </p>
          <div className="sheet-dialog__actions">
            <button type="button" className="secondary-action" onClick={() => setDiscardRequest(null)}>
              Cancelar
            </button>
            <button
              type="button"
              className="danger-action"
              onClick={() => {
                const action = discardRequest;
                setDiscardRequest(null);
                action();
              }}
            >
              Continuar sin guardar
            </button>
          </div>
        </ModalDialog>
      )}

      {diagnosticsOpen && (
        <Suspense fallback={null}>
          <DiagnosticsDialog
            appVersion={status.kind === "ready" ? status.info?.version ?? null : null}
            activePhase={activePhase}
            datasetMetrics={activeDataset
              ? {
                rowCount: activeDataset.dataset.rowCount,
                columnCount: activeDataset.dataset.columnCount,
                fileSizeBytes: activeDataset.dataset.fileSizeBytes,
              } satisfies DatasetMetricInput
              : null}
            onDismiss={() => setDiagnosticsOpen(false)}
          />
        </Suspense>
      )}
    </div>
  );
}
