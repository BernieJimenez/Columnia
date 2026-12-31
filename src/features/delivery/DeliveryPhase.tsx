import { isCancellationError } from "../../bridge/cancellation";
import { useLatest } from "../../useLatest";
import {
  lazy,
  Suspense,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from "react";

import {
  QUALITY_DATASET_COLUMN,
  cancelOperation,
  preflightDatabaseExport,
  pickQualityRulesMigration,
  saveQualityRulesDocument,
  validateQualityRules,
  type ColumnProfile,
  type DeliveryPreset,
  type DatasetPreview,
  type ExportFormat,
  type ImportOrigin,
  type PrivacyMode,
  type RemoteExportPreflight,
  type ReportDesign,
  type ReportRequest,
  type QualityMigrationResult,
  type QualityRulesDocument,
  type QualityRule,
  type QualityRuleKind,
  type SavedRecipe,
  type SqlServerScriptOptions,
  getReportPreview,
} from "../../bridge";
import { Icon, type IconName } from "../../components/Icon";
import { OperationProgressView } from "../../components/OperationProgressView";
import { ROW_AUDIT_COLUMN } from "../../rowAudit";
import { DEFAULT_SQL_SERVER_SCRIPT, SqlServerScriptTarget } from "./SqlServerScriptTarget";
import { DatabaseConnectionForm } from "../database/DatabaseConnectionForm";
import {
  type DeliveryContractAction,
  type DeliveryContractState,
  type DeliveryExportRequest,
  type DeliveryExportState,
  isDatabaseExportFormat,
} from "./deliveryContract";
import {
  QUALITY_RULE_SUMMARY,
  type DatabaseTargetDraft,
  completeDatabaseTarget,
  databaseConnectionSummary,
  databaseLocation,
  defaultDatabaseTarget,
  qualifiedDatabaseTable,
  replaceTableWarning,
  retargetDatabaseKind,
  bundleFileNames,
  databaseKindForExportFormat,
  DELIVERY_DESTINATIONS,
  databaseTargetTable,
  deliveryDestination,
  deliveryDetails,
  qualityLine,
  destinationForFormat,
  sqlServerScriptTable,
  estimateTsqlScriptBytes,
  tsqlScriptIsTooLarge,
  type DeliveryDestination,
  listFileNames,
  databaseTargetIssue,
  invalidQualityRuleIndex,
  validateQualityRuleDraft,
} from "./deliveryModel";
import { formatPercent } from "../../format";
import { plural } from "../../plural";
import { DeliveryPresets } from "./DeliveryPresets";
import { DeliveryResult } from "./DeliveryResult";
import { exportBlockers } from "./exportBlockers";
import { QualityRulesEditor, withAddedRule } from "./QualityRulesEditor";
import { errorMessage } from "../../bridge/errors";
import { designLabel, reportRequest } from "./reportModel";

// Only whoever designs a Power BI report loads it.
const ReportDesigner = lazy(async () => {
  const module = await import("./ReportDesigner");
  return { default: module.ReportDesigner };
});
import "./delivery.css";

const DESTINATION_ICONS: Record<DeliveryDestination, IconName> = { file: "file", sqlserver: "database", powerbi: "chart", database: "table" };

/** What was typed for the SQL formats of a file. */
export interface SqlDraft {
  fileName: string;
  target: DatabaseTargetDraft;
  script: SqlServerScriptOptions;
}

/** The report of the person and the data it was checked with; null while it waits to be checked. */
export interface SavedReport {
  design: ReportDesign;
  dataset: DatasetPreview | null;
}

interface DeliveryPhaseProps {
  dataset: DatasetPreview;
  recipeDraft?: SavedRecipe | null;
  preparationChanges?: string[];
  contract: DeliveryContractState;
  exportState: DeliveryExportState;
  exportFormat?: ExportFormat;
  onExportFormatChange?: (format: ExportFormat) => void;
  privacyMode?: PrivacyMode;
  onPrivacyModeChange?: (mode: PrivacyMode) => void;
  /** Columns the quality profile flags as personal data (email, phone, address, name). */
  personalDataColumns?: string[];
  /** Rules the data already meets, offered when the delivery has no contract. */
  suggestedRules?: QualityRule[];
  /** Why the dataset would not open in Excel (RV19); empty when it fits. */
  excelLimitIssues?: string[];
  /** AUD-098: profile of the columns, to warn about nulls or repeats in the chosen key; absent until computed. */
  columnProfiles?: readonly ColumnProfile[] | null;
  /** AUD-061: the dataset is a part of a database table, or had texts cut or replaced. */
  importOrigin?: ImportOrigin | null;
  /**
   * Takes the person back to Limpiar from a failed contract («Corregir en Limpiar»).
   * Without it the notice only says what to fix.
   */
  onReviewPreparation?: () => void;
  /** «Crear informe de Power BI» in Gráficos: opens the designer with what it showed. */
  reportSeed?: Omit<ReportRequest, "template"> | null;
  onReportSeedUsed?: () => void;
  /** The report App keeps between phases, or a task brought. */
  savedReport?: SavedReport | null;
  /** The table and keys typed for this file, kept between phases. */
  databaseDraft?: { current: SqlDraft | null };
  onSavedReportChange?: (report: SavedReport | null) => void;
  onContractAction: (action: DeliveryContractAction) => void;
  onExport: (request: DeliveryExportRequest) => void;
  onCancelExport: () => void;
}

const QUALITY_ISSUE_GUIDANCE: Record<QualityRuleKind, { title: string; nextStep: string }> = {
  not_null: {
    title: "Valores nulos",
    nextStep: "Confirma si el campo debe ser obligatorio. Corrige los faltantes en Limpiar o ajusta el contrato si son válidos.",
  },
  non_empty: {
    title: "Texto vacío",
    nextStep: "Revisa si los textos vacíos representan datos faltantes y si la regla debe permitirlos.",
  },
  unique: {
    title: "Valores repetidos",
    nextStep: "Confirma que esta columna sea una clave única; corrige duplicados o elige la clave adecuada.",
  },
  numeric_range: {
    title: "Fuera del rango numérico",
    nextStep: "Revisa los límites y unidades esperados; corrige los valores fuera de rango o actualiza el contrato.",
  },
  allowed_values: {
    title: "Fuera de los valores permitidos",
    nextStep: "Compara el catálogo del contrato con los valores esperados; conserva las diferencias válidas o normalízalas en Limpiar.",
  },
  regex: {
    title: "Formato distinto al patrón",
    nextStep: "Comprueba que el patrón describa el formato esperado y revisa los datos que no coinciden.",
  },
  dtype: {
    title: "Tipo de dato distinto",
    nextStep: "Verifica el tipo requerido y si corresponde convertir la columna en Limpiar.",
  },
  unique_together: {
    title: "Combinación de valores repetida",
    nextStep: "Confirma que las columnas elegidas formen la clave compuesta y revisa las combinaciones repetidas.",
  },
  column_compare: {
    title: "Comparación entre columnas incumplida",
    nextStep: "Revisa las columnas y la relación configurada; verifica las filas que incumplen esa condición.",
  },
  referential_integrity: {
    title: "Valor fuera de las referencias",
    nextStep: "Comprueba que el conjunto de referencias y el alcance de los datos sean los esperados.",
  },
  monotonic: {
    title: "Orden esperado incumplido",
    nextStep: "Verifica la dirección esperada y el orden de los registros antes de cambiar la regla.",
  },
  aggregate_check: {
    title: "Agregado fuera del objetivo",
    nextStep: "Revisa la agregación, el alcance de filas, el valor objetivo y su tolerancia.",
  },
  aggregate_reconciliation: {
    title: "Agregados no conciliados",
    nextStep: "Confirma las columnas comparadas, el alcance de datos y la tolerancia de conciliación.",
  },
  distribution_drift: {
    title: "Media fuera de tolerancia",
    nextStep: "Compara la media actual con la de la línea base: verifica que ambas poblaciones sean comparables antes de ajustar el umbral.",
  },
  date_range: {
    title: "Fecha fuera del rango esperado",
    nextStep: "Comprueba los límites de fecha y si el periodo de los datos coincide con el esperado.",
  },
  conditional: {
    title: "Condición incumplida",
    nextStep: "Revisa la condición y la obligación asociada; corrige datos o ajusta la regla según el proceso esperado.",
  },
  schema_contract: {
    title: "Contrato de esquema incumplido",
    nextStep: "Revisa las columnas requeridas, el orden y las columnas adicionales configuradas en el contrato.",
  },
  row_count: {
    title: "Cantidad de filas fuera del rango",
    nextStep: "Comprueba el periodo y el alcance de los datos, además del mínimo y máximo configurados.",
  },
};



/** What a direct database delivery does with the table, each with its consequence in its own line. */
const TABLE_POLICIES: ReadonlyArray<{ policy: DatabaseTargetDraft["tablePolicy"]; label: string; description: string }> = [
  {
    policy: "create_only",
    label: "Crear una tabla nueva",
    description: "Si ya existe una tabla con ese nombre, no se escribe nada.",
  },
  {
    policy: "append",
    label: "Añadir filas a la tabla existente",
    description: "Conserva las filas que ya tiene y añade estas.",
  },
  {
    policy: "replace",
    label: "Reemplazar la tabla",
    description: "Borra la tabla actual con todas sus filas y la vuelve a crear con estos datos.",
  },
];

function summarizeQualityRule(rule: QualityRule): string {
  const columns = rule.kind === "schema_contract" || rule.kind === "row_count"
    ? "Todo el archivo"
    : rule.columns?.length
      ? rule.columns.join(", ")
      : rule.column;
  const tolerance = [
    rule.maxInvalid !== undefined ? plural(rule.maxInvalid, "incumplimiento", "incumplimientos") : null,
    rule.maxInvalidPct !== undefined ? `${rule.maxInvalidPct}%` : null,
  ].filter(Boolean).join(" y ");
  const toleranceSummary = rule.maxInvalid === 0 && rule.maxInvalidPct === undefined
    ? " · no se permiten incumplimientos"
    : tolerance ? ` · tolerancia ${tolerance}` : "";
  return `${columns}: ${QUALITY_RULE_SUMMARY[rule.kind]}${toleranceSummary}.`;
}

function focusQualityRule(index: number) {
  const ruleElement = document.getElementById(`quality-rule-${index + 1}`);
  ruleElement?.scrollIntoView?.({ behavior: "smooth", block: "center" });
  ruleElement?.focus({ preventScroll: true });
}

export function DeliveryPhase({
  dataset,
  recipeDraft = null,
  preparationChanges = [],
  contract,
  exportState,
  exportFormat,
  onExportFormatChange,
  privacyMode,
  onPrivacyModeChange,
  personalDataColumns = [],
  suggestedRules = [],
  excelLimitIssues = [],
  columnProfiles = null,
  importOrigin = null,
  onReviewPreparation,
  reportSeed = null,
  onReportSeedUsed,
  savedReport,
  databaseDraft,
  onSavedReportChange,
  onContractAction,
  onExport,
  onCancelExport,
}: DeliveryPhaseProps) {
  // A design outlives this phase when App keeps it.
  const [localReport, setLocalReport] = useState<SavedReport | null>(null);
  const report = savedReport === undefined ? localReport : savedReport;
  const changeReport = onSavedReportChange ?? setLocalReport;
  const initialDestination = report && exportFormat === "parquet" ? "powerbi" : destinationForFormat(exportFormat ?? "csv");
  const [localPrivacyMode, setLocalPrivacyMode] = useState<PrivacyMode>("none");
  const [localExportFormat, setLocalExportFormat] = useState<ExportFormat>("csv");
  const [migrationState, setMigrationState] = useState<
    | { kind: "idle" }
    | { kind: "working" }
    | { kind: "ready"; result: QualityMigrationResult }
    | { kind: "error"; message: string }
  >({ kind: "idle" });
  const selectedPrivacyMode = privacyMode ?? localPrivacyMode;
  const selectedExportFormat = exportFormat ?? localExportFormat;
  const exceedsExcel = selectedExportFormat === "excel" && excelLimitIssues.length > 0;
  const [keptDraft] = useState(() =>
    (databaseDraft?.current?.fileName === dataset.fileName ? databaseDraft.current : null));
  const [databaseTarget, setDatabaseTarget] = useState<DatabaseTargetDraft>(() =>
    keptDraft?.target ?? defaultDatabaseTarget(databaseKindForExportFormat(exportFormat ?? "csv") ?? "postgresql", dataset.fileName));
  // The connection's problem is only said once the person tried to use it (analyse or export).
  const [connectionAttempted, setConnectionAttempted] = useState(false);
  // «Reemplazar» has its own confirmation, tied to the exact table and server it names.
  const [confirmedReplaceKey, setConfirmedReplaceKey] = useState<string | null>(null);
  // Where and how the last export was asked for: its result is the current one while these hold.
  // A result already there when Entregar mounts (coming back to the stage) belongs to the
  // starting destination and does not take the focus; only one asked for here does.
  const [exportedWith, setExportedWith] = useState<{
    destination: DeliveryDestination;
    format: ExportFormat;
    location: string | null;
    /** What the table policy was when it was asked for: the result says what happened to the table. */
    tablePolicy: DatabaseTargetDraft["tablePolicy"] | null;
    /** Rows the analysis found in the table «Reemplazar» emptied; null when the policy was another or the count was unknown. */
    replacedRowCount: number | null;
    takeFocus: boolean;
  } | null>(() => exportState.kind === "success"
    ? {
        destination: initialDestination,
        format: exportFormat ?? "csv",
        location: null,
        tablePolicy: null,
        replacedRowCount: null,
        takeFocus: false,
      }
    : null);
  // Remounts the connection form whenever the target is reset, so it never shows a dropped connection.
  const [connectionFormKey, setConnectionFormKey] = useState(0);
  const [databasePreflightState, setDatabasePreflightState] = useState<
    | { kind: "idle" }
    | { kind: "working" }
    | { kind: "ready"; result: RemoteExportPreflight; fingerprint: string }
    | { kind: "error"; message: string }
  >({ kind: "idle" });
  const [databasePreflightCancellationPending, setDatabasePreflightCancellationPending] = useState(false);
  const [databasePreflightCancellationError, setDatabasePreflightCancellationError] = useState<string | null>(null);
  const databaseRequestGeneration = useRef(0);
  const exportRequestGeneration = useRef(0);
  const exportInFlightRef = useRef(false);
  // Set by «Exportar y abrir en Power BI»; the next successful export opens it, as the report designed (if any).
  const openPowerBiAfterExportRef = useRef<{ design: ReportDesign | null } | null>(null);
  const [autoOpen, setAutoOpen] = useState<{ result: object; design: ReportDesign | null } | null>(null);
  const [designerOpen, setDesignerOpen] = useState(false);
  const databaseTargetFingerprint = JSON.stringify({
    target: databaseTarget,
    privacyMode: selectedPrivacyMode,
    dataset: [dataset.fileName, dataset.fileSizeBytes, dataset.rowCount,
      dataset.columns.map((column) => [column.name, column.dataType])],
  });
  const databaseTargetFingerprintRef = useLatest(databaseTargetFingerprint);
  // A new dataset resets the remote target for the format chosen at that moment.
  const resetDatabaseTarget = useEffectEvent(() => {
    exportRequestGeneration.current += 1;
    setConnectionFormKey((current) => current + 1);
    const kind = databaseKindForExportFormat(selectedExportFormat);
    setDatabaseTarget(defaultDatabaseTarget(kind ?? "postgresql", dataset.fileName));
    setConnectionAttempted(false);
    setDatabasePreflightState({ kind: "idle" });
    databaseRequestGeneration.current += 1;
  });
  // A new dataset (name, size or rows) resets the remote target.
  const targetDataset = JSON.stringify([dataset.fileName, dataset.fileSizeBytes, dataset.rowCount]);
  const lastTargetDataset = useRef(targetDataset);
  useEffect(() => {
    if (lastTargetDataset.current === targetDataset) return;
    lastTargetDataset.current = targetDataset;
    resetDatabaseTarget();
  }, [targetDataset]);
  useEffect(() => {
    const kind = databaseKindForExportFormat(selectedExportFormat);
    if (!kind || databaseTarget.kind === kind) return;
    setDatabaseTarget((current) => retargetDatabaseKind(current, kind));
    setDatabasePreflightState({ kind: "idle" });
    databaseRequestGeneration.current += 1;
  }, [databaseTarget.kind, selectedExportFormat]);
  const [qualityFileState, setQualityFileState] = useState<
    | { kind: "idle" }
    | { kind: "working" }
    | { kind: "ready"; document: QualityRulesDocument }
    | { kind: "error"; message: string }
  >({ kind: "idle" });
  const [qualityValidationCancellationPending, setQualityValidationCancellationPending] = useState(false);
  const [qualityValidationCancellationError, setQualityValidationCancellationError] = useState<string | null>(null);
  const [rulesEditorOpen, setRulesEditorOpen] = useState(false);
  // «Cambiar» under «Calidad»: folded unless the person opens it or asks to edit a rule.
  const [qualityOpen, setQualityOpen] = useState(false);
  // Protection chosen inside «Más opciones» stays there, so its select does not move under the focus.
  const [privacyPickedInOptions, setPrivacyPickedInOptions] = useState(false);
  const [pendingRuleFocus, setPendingRuleFocus] = useState<number | null>(null);
  const rules = contract.kind === "with_contract" ? contract.rules : [];
  const validationError = validateQualityRuleDraft(rules, dataset);
  const validationErrorRuleIndex = invalidQualityRuleIndex(rules, dataset);
  const gatePassed = contract.gate.kind === "ready" && contract.gate.result.passed;
  const needsUnvalidatedConfirmation = contract.kind === "without_contract"
    && contract.confirmation !== "confirmed";
  const personalDataKey = personalDataColumns.join("\u0000");
  const suggestionsKey = suggestedRules.map((rule) => `${rule.kind}:${rule.column}`).join("|");
  const [suggestionChoice, setSuggestionChoice] = useState<{ key: string; excluded: number[] }>({ key: "", excluded: [] });
  const excludedSuggestions = suggestionChoice.key === suggestionsKey ? suggestionChoice.excluded : [];
  const chosenSuggestions = suggestedRules.filter((_, index) => !excludedSuggestions.includes(index));
  // UX-21: with a contract, the suggestions it does not cover yet.
  const missingSuggestions = suggestedRules.filter((suggestion) =>
    !rules.some((rule) => rule.kind === suggestion.kind && rule.column === suggestion.column));

  // No rules is where every delivery starts, not a decision: «Exportar sin
  // validar» shows as chosen only once the person picks it (or confirms it in
  // step 4), so it never sits selected beside the recommended route and the
  // proposal that belongs to that route.
  const [skipChosen, setSkipChosen] = useState(false);
  const skipsValidation = contract.kind === "without_contract"
    && (skipChosen || suggestedRules.length === 0 || contract.confirmation === "confirmed");

  function toggleSuggestion(index: number) {
    setSuggestionChoice({
      key: suggestionsKey,
      excluded: excludedSuggestions.includes(index)
        ? excludedSuggestions.filter((value) => value !== index)
        : [...excludedSuggestions, index],
    });
  }
  const [confirmedUnprotectedKey, setConfirmedUnprotectedKey] = useState<string | null>(null);
  const exportsUnprotectedPersonalData = personalDataColumns.length > 0 && selectedPrivacyMode === "none";
  const needsPersonalDataConfirmation = exportsUnprotectedPersonalData && confirmedUnprotectedKey !== personalDataKey;
  const databaseTargetProblem = isDatabaseExportFormat(selectedExportFormat)
    ? databaseTargetIssue(databaseTarget)
    : null;
  const databaseTargetError = databaseTargetProblem?.message ?? null;
  // A connection not filled in yet is not an error until the person tries to use it.
  const showDatabaseTargetError = databaseTargetProblem !== null
    && (databaseTargetProblem.field !== "connection" || connectionAttempted);
  const invalidDatabaseTargetField = showDatabaseTargetError ? databaseTargetProblem?.field ?? null : null;
  const databaseReady = !isDatabaseExportFormat(selectedExportFormat)
    || (databaseTargetError === null
      && databasePreflightState.kind === "ready"
      && databasePreflightState.fingerprint === databaseTargetFingerprint
      && databasePreflightState.result.kind === databaseTarget.kind
      && databasePreflightState.result.ready);
  const activePreflight = databasePreflightState.kind === "ready"
    && databasePreflightState.fingerprint === databaseTargetFingerprint
    ? databasePreflightState.result
    : null;
  // 2026-10-31: the table of «Script T-SQL» and «Paquete BULK INSERT».
  const [sqlServerScript, setSqlServerScript] = useState(keptDraft?.script ?? DEFAULT_SQL_SERVER_SCRIPT);
  useEffect(() => {
    if (!databaseDraft) return;
    // Without the connection: it carries a password, so it is typed again.
    databaseDraft.current = {
      fileName: dataset.fileName,
      target: { ...databaseTarget, connection: null },
      script: sqlServerScript,
    };
  }, [databaseDraft, databaseTarget, dataset.fileName, sqlServerScript]);
  const isSqlServerFile = selectedExportFormat === "sqlserver_script" || selectedExportFormat === "sqlserver_bulk";
  const sqlServerKeys = sqlServerScript.keyColumns.filter((column) => dataset.columns.some((item) => item.name === column));
  // 2026-11-06: a script without GO is one batch, and SQL Server caps its size.
  const exportedColumnCount = dataset.columns.filter((column) => column.name !== ROW_AUDIT_COLUMN).length;
  const tsqlScriptTooLarge = selectedExportFormat === "sqlserver_script"
    && tsqlScriptIsTooLarge(dataset.rowCount, exportedColumnCount);
  const missingSqlServerKey = isSqlServerFile && sqlServerScript.mode === "upsert" && sqlServerKeys.length === 0;
  // DESIGN.md: a disabled control states, in view, what it is waiting for.
  const busy = exportState.kind === "loading"
    || contract.gate.kind === "loading"
    || migrationState.kind === "working"
    || qualityFileState.kind === "working"
    || databasePreflightState.kind === "working";
  // A contract that just failed is not run again unchanged: rules or data must change first (they make it stale).
  const failedRuleNumbers = contract.kind === "with_contract" && contract.gate.kind === "ready" && !contract.gate.result.passed
    ? contract.gate.result.rules.flatMap((result, index) => (result.passed ? [] : [index + 1]))
    : [];
  const replacesTable = isDatabaseExportFormat(selectedExportFormat) && databaseTarget.tablePolicy === "replace";
  const replaceTableName = qualifiedDatabaseTable(databaseTarget);
  const replaceServer = databaseTarget.connection?.server.trim() ?? "";
  // The confirmation is for the table as the analysis found it: analysing again (or the table
  // appearing or disappearing) asks for it again.
  const replaceKey = replacesTable
    ? JSON.stringify([
      databaseTarget.kind,
      replaceServer,
      databaseTarget.connection?.database.trim() ?? "",
      replaceTableName,
      activePreflight?.tableExists ?? null,
    ])
    : null;
  const needsReplaceConfirmation = replaceKey !== null && confirmedReplaceKey !== replaceKey;
  // 2026-10-31: Entregar asks where the copy goes, then the format of that place.
  const [destination, setDestination] = useState<DeliveryDestination>(initialDestination);
  const destinationFormats = deliveryDestination(destination).formats;
  const selectedFormatOption = destinationFormats.find((option) => option.format === selectedExportFormat);
  const previousExportFormat = useRef(selectedExportFormat);
  useEffect(() => {
    // A preset or project can set a format of another destination. Only a new
    // format moves the destination: in App the format arrives a render after
    // the destination the person just chose.
    if (previousExportFormat.current === selectedExportFormat) return;
    previousExportFormat.current = selectedExportFormat;
    if (!deliveryDestination(destination).formats.some((option) => option.format === selectedExportFormat)) {
      setDestination(destinationForFormat(selectedExportFormat));
    }
  }, [destination, selectedExportFormat]);

  // The report reads the Parquet copy: with another format there is no report.
  const wantsReport = destination === "powerbi" && selectedExportFormat === "parquet";
  const reportDesign = wantsReport && report?.dataset === dataset ? report.design : null;

  // Drawn with other data (a task, or a change in Limpiar): the engine says
  // whether it still fits these columns, with the figures of now.
  const reportToCheck = wantsReport && report !== null && report.dataset !== dataset ? report.design : null;
  const [reportProblem, setReportProblem] = useState<{ design: ReportDesign; dataset: DatasetPreview; message: string } | null>(null);
  const shownReportProblem = reportToCheck !== null && reportProblem?.design === reportToCheck && reportProblem.dataset === dataset
    ? reportProblem.message
    : null;
  const profileKnown = columnProfiles !== null;
  const checkReport = useEffectEvent((design: ReportDesign, isCurrent: () => boolean) => {
    const refuse = (message: string) => { if (isCurrent()) setReportProblem({ design, dataset, message }); };
    getReportPreview(reportRequest(design)).then(
      (preview) => {
        if (preview.unavailable !== null) refuse(preview.unavailable);
        else if (isCurrent()) changeReport({ dataset, design: { ...preview.design, title: design.title, palette: design.palette } });
      },
      (error: unknown) => refuse(errorMessage(error)),
    );
  });
  useEffect(() => {
    if (reportToCheck === null || !profileKnown) return;
    let current = true;
    checkReport(reportToCheck, () => current);
    return () => { current = false; };
  }, [reportToCheck, dataset, profileKnown]);

  const exportBlockerList = exportBlockers({
    busy,
    validationError: validationError !== null,
    failedRuleNumbers,
    missingSqlServerKey,
    needsPersonalDataConfirmation,
    needsUnvalidatedConfirmation,
    databaseNotReady: !databaseReady,
    needsReplaceConfirmation,
    exceedsExcel,
    checkingReport: reportToCheck !== null && profileKnown && shownReportProblem === null,
  });
  const exportBlockedReason = exportBlockerList.length === 0
    ? null
    : `Para exportar, ${exportBlockerList.length === 1
      ? exportBlockerList[0]
      : `${exportBlockerList.slice(0, -1).join(", ")} y ${exportBlockerList.at(-1)}`}.`;
  // aria-disabled (not disabled) keeps the button in the tab order so its reason is reachable; onClick ignores it.
  // Power BI formats are never database or SQL Server files, so the same list applies.
  const exportDisabled = exportBlockerList.length > 0;
  const exportFormatLabel = {
    csv: "CSV",
    csv_excel: "CSV para Excel",
    json: "JSON",
    parquet: "Parquet",
    sql: "SQL",
    excel: "Excel",
    sqlite: "SQLite",
    bundle: "Paquete Columnia",
    sqlserver_script: "script T-SQL",
    sqlserver_bulk: "paquete BULK INSERT",
    postgresql: "a PostgreSQL",
    mysql: "a MySQL",
    sqlserver: "a SQL Server",
  }[selectedExportFormat];
  // The legend names the place («Conexión · SQL Server»); the button reads
  // «Exportar a SQL Server», so only that label carries the «a».
  const exportDestinationLabel = isDatabaseExportFormat(selectedExportFormat)
    ? exportFormatLabel.replace(/^a /, "")
    : exportFormatLabel;
  function chooseDestination(next: DeliveryDestination) {
    setDestination(next);
    const formats = deliveryDestination(next).formats;
    if (!formats.some((option) => option.format === selectedExportFormat)) {
      changeExportFormat(formats[0]!.format);
    }
  }
  const [designerSeed, setDesignerSeed] = useState<Omit<ReportRequest, "template"> | null>(null);
  function closeDesigner() {
    setDesignerOpen(false);
    setDesignerSeed(null);
  }
  // Asked for in Gráficos: once, as if the person had pressed both controls here.
  const openSeededDesigner = useEffectEvent((seed: Omit<ReportRequest, "template">) => {
    chooseDestination("powerbi");
    if (selectedExportFormat !== "parquet") changeExportFormat("parquet");
    setDesignerSeed(seed);
    setDesignerOpen(true);
    onReportSeedUsed?.();
  });
  useEffect(() => {
    if (reportSeed) openSeededDesigner(reportSeed);
  }, [reportSeed]);
  const details = deliveryDetails({
    table: isSqlServerFile
      ? sqlServerScriptTable(sqlServerScript, sqlServerKeys)
      : isDatabaseExportFormat(selectedExportFormat) ? databaseTargetTable(databaseTarget) : null,
    ...(isDatabaseExportFormat(selectedExportFormat)
      ? { connection: databaseConnectionSummary(databaseTarget.connection) }
      : {}),
    importOrigin,
  });
  const qualityState = qualityLine(contract.kind === "with_contract"
    ? {
        kind: "rules",
        count: contract.rules.length,
        status: validationError ? "invalid" : gatePassed ? "passed" : failedRuleNumbers.length > 0 ? "failed" : "pending",
        failedCount: failedRuleNumbers.length,
      }
    : {
        kind: "unvalidated",
        accepted: skipChosen || contract.confirmation === "confirmed",
        proposed: suggestedRules.length,
      });
  const showsPrivacySection = personalDataColumns.length > 0
    || (selectedPrivacyMode !== "none" && !privacyPickedInOptions);
  const approvedQualitySummary = contract.kind === "with_contract"
    && contract.gate.kind === "ready"
    && contract.gate.result.passed
    ? `${contract.gate.result.totalRules.toLocaleString("es-ES")} ${contract.gate.result.totalRules === 1 ? "regla aprobada" : "reglas aprobadas"} sobre ${contract.gate.result.rowCount.toLocaleString("es-ES")} ${contract.gate.result.rowCount === 1 ? "fila" : "filas"}`
    : null;
  const replaceWarning = replacesTable
    ? replaceTableWarning(replaceTableName, activePreflight)
    : null;
  // The result belongs to the destination and format it was made for.
  const showsCurrentResult = exportState.kind === "success"
    && (exportedWith === null
      || (exportedWith.destination === destination && exportedWith.format === selectedExportFormat));
  // The table was just written: the analysis and the confirmation were spent, and the result says so.
  const wroteTableNow = showsCurrentResult
    && isDatabaseExportFormat(selectedExportFormat)
    && exportedWith?.takeFocus === true
    && !databaseReady
    && !busy;
  const shownBlockedReason = wroteTableNow
    ? "Ya se escribió la tabla. Para escribir de nuevo, vuelve a analizar la compatibilidad."
    : exportBlockedReason;
  const exportActionLabel = (() => {
    const validate = contract.kind === "with_contract" && !gatePassed;
    // A copy of a file can be made again; a write to a database cannot until it is analysed (and
    // confirmed) again, so its button keeps saying what it will do.
    if (showsCurrentResult && !isDatabaseExportFormat(selectedExportFormat)) return "Exportar otra copia";
    if (reportDesign) return validate ? "Validar, exportar y crear el informe" : "Exportar y crear el informe";
    if (destination === "powerbi") return validate ? "Validar, exportar y abrir en Power BI" : "Exportar y abrir en Power BI";
    if (replacesTable) {
      // Server and table names do not break at their hyphens on a narrow screen.
      const target = (
        <>
          <span className="export-action__name">{replaceTableName}</span>
          {replaceServer && <>{" en "}<span className="export-action__name">{replaceServer}</span></>}
        </>
      );
      return validate ? <>Validar y reemplazar {target}</> : <>Reemplazar {target}</>;
    }
    return validate ? `Validar y exportar ${exportFormatLabel}` : `Exportar ${exportFormatLabel}`;
  })();

  useEffect(() => {
    if (!rulesEditorOpen || pendingRuleFocus === null) return;
    focusQualityRule(pendingRuleFocus);
    setPendingRuleFocus(null);
  }, [pendingRuleFocus, rulesEditorOpen]);

  function editQualityRule(index: number) {
    setPendingRuleFocus(index);
    setRulesEditorOpen(true);
    setQualityOpen(true);
  }
  function changeRules(nextRules: QualityRule[]) {
    exportRequestGeneration.current += 1;
    setQualityFileState({ kind: "idle" });
    onContractAction({ kind: "rules_changed", rules: nextRules });
  }

  async function importQualityRules() {
    setQualityFileState({ kind: "idle" });
    setMigrationState({ kind: "working" });
    try {
      const result = await pickQualityRulesMigration();
      if (result) {
        onContractAction({ kind: "rules_changed", rules: result.convertedRules });
        setMigrationState({ kind: "ready", result });
      } else {
        setMigrationState({ kind: "idle" });
      }
    } catch (error: unknown) {
      setMigrationState({
        kind: "error",
        message: errorMessage(error),
      });
    }
  }

  async function saveQualityContract() {
    if (contract.kind !== "with_contract" || validationError) return;
    setMigrationState({ kind: "idle" });
    setQualityFileState({ kind: "working" });
    try {
      const document = await saveQualityRulesDocument(contract.rules);
      setQualityFileState(document ? { kind: "ready", document } : { kind: "idle" });
    } catch (error: unknown) {
      setQualityFileState({
        kind: "error",
        message: errorMessage(error),
      });
    }
  }

  async function cancelQualityValidation() {
    if (contract.gate.kind !== "loading" || qualityValidationCancellationPending) return;
    setQualityValidationCancellationPending(true);
    setQualityValidationCancellationError(null);
    try {
      await cancelOperation("qualityValidation");
    } catch (error: unknown) {
      setQualityValidationCancellationError(errorMessage(error));
      setQualityValidationCancellationPending(false);
    }
  }

  async function requestExport(format: ExportFormat) {
    if (exportInFlightRef.current) return;
    exportInFlightRef.current = true;
    const requestId = exportRequestGeneration.current + 1;
    exportRequestGeneration.current = requestId;
    const requestedGeneration = requestId;
    try {
      const completeTarget = completeDatabaseTarget(databaseTarget);
      if (isDatabaseExportFormat(format)
        && (databaseTargetError !== null
          || completeTarget === null
          || databasePreflightState.kind !== "ready"
          || databasePreflightState.fingerprint !== databaseTargetFingerprint
          || !databasePreflightState.result.ready)) return;
      const sqlServerFile = format === "sqlserver_script" || format === "sqlserver_bulk";
      if (sqlServerFile && sqlServerScript.mode === "upsert" && sqlServerKeys.length === 0) return;
      const databaseOptions = {
        ...(isDatabaseExportFormat(format) && completeTarget ? { databaseTarget: completeTarget } : {}),
        ...(sqlServerFile
          ? { sqlServerScript: { ...sqlServerScript, keyColumns: sqlServerScript.mode === "upsert" ? sqlServerKeys : [] } }
          : {}),
      };
      const requestedWith = {
        destination,
        format,
        location: isDatabaseExportFormat(format) ? databaseLocation(databaseTarget) : null,
        tablePolicy: isDatabaseExportFormat(format) ? databaseTarget.tablePolicy : null,
        replacedRowCount: isDatabaseExportFormat(format)
          && databaseTarget.tablePolicy === "replace"
          && activePreflight?.tableExists
          && typeof activePreflight.existingRowCount === "number"
          ? activePreflight.existingRowCount
          : null,
        takeFocus: true,
      };
      if (contract.kind === "with_contract") {
        if (validationError) return;
        if (!gatePassed) {
          const previousGate = contract.gate;
          setQualityValidationCancellationPending(false);
          setQualityValidationCancellationError(null);
          onContractAction({ kind: "gate_changed", gate: { kind: "loading" } });
          try {
            const result = await validateQualityRules(contract.rules);
            if (exportRequestGeneration.current !== requestedGeneration) return;
            onContractAction({ kind: "gate_changed", gate: { kind: "ready", result } });
            if (!result.passed) return;
          } catch (error: unknown) {
            if (exportRequestGeneration.current !== requestedGeneration) return;
            if (isCancellationError(error)) {
              onContractAction({ kind: "gate_changed", gate: previousGate });
              return;
            }
            onContractAction({
              kind: "gate_changed",
              gate: {
                kind: "error",
                message: errorMessage(error),
              },
            });
            return;
          }
        }
        if (exportRequestGeneration.current !== requestedGeneration) return;
        setExportedWith(requestedWith);
        onExport({ format, privacyMode: selectedPrivacyMode, ...databaseOptions, validation: { kind: "contract", rules: contract.rules } });
      } else if (contract.confirmation === "confirmed") {
        if (exportRequestGeneration.current !== requestedGeneration) return;
        setExportedWith(requestedWith);
        onExport({ format, privacyMode: selectedPrivacyMode, ...databaseOptions, validation: { kind: "explicitly_unvalidated" } });
      }
    } finally {
      exportInFlightRef.current = false;
      setQualityValidationCancellationPending(false);
    }
  }

  function changeExportFormat(format: ExportFormat) {
    exportRequestGeneration.current += 1;
    setLocalExportFormat(format);
    onExportFormatChange?.(format);
    const kind = databaseKindForExportFormat(format);
    if (kind) {
      setDatabaseTarget((current) => retargetDatabaseKind(current, kind));
      setDatabasePreflightState({ kind: "idle" });
      databaseRequestGeneration.current += 1;
    } else {
      // Leaving database destinations unmounts the form (it keeps its fields inside),
      // so the connection held here must be dropped too or it would outlive the form.
      setDatabaseTarget((current) => (current.connection ? { ...current, connection: null } : current));
      setDatabasePreflightState({ kind: "idle" });
      databaseRequestGeneration.current += 1;
    }
  }

  function changeDatabaseTarget(update: Partial<DatabaseTargetDraft>) {
    exportRequestGeneration.current += 1;
    setDatabaseTarget((current) => ({ ...current, ...update }));
    setDatabasePreflightState({ kind: "idle" });
    databaseRequestGeneration.current += 1;
  }

  async function preflightDatabaseTarget() {
    const requestedTarget = completeDatabaseTarget(databaseTarget);
    if (databaseTargetError) setConnectionAttempted(true);
    if (databaseTargetError || !requestedTarget || databasePreflightState.kind === "working") return;
    const requestGeneration = databaseRequestGeneration.current + 1;
    databaseRequestGeneration.current = requestGeneration;
    const requestFingerprint = databaseTargetFingerprint;
    const previousState = databasePreflightState;
    setDatabasePreflightCancellationPending(false);
    setDatabasePreflightCancellationError(null);
    setDatabasePreflightState({ kind: "working" });
    try {
      const result = await preflightDatabaseExport(requestedTarget, selectedPrivacyMode);
      if (requestGeneration !== databaseRequestGeneration.current
        || requestFingerprint !== databaseTargetFingerprintRef.current) return;
      if (result.kind !== requestedTarget.kind) {
        setDatabasePreflightState({
          kind: "error",
          message: "La comprobación previa no corresponde al motor de destino seleccionado.",
        });
        return;
      }
      setDatabasePreflightCancellationError(null);
      setDatabasePreflightState({ kind: "ready", result, fingerprint: requestFingerprint });
    } catch (error: unknown) {
      if (requestGeneration !== databaseRequestGeneration.current
        || requestFingerprint !== databaseTargetFingerprintRef.current) return;
      if (isCancellationError(error)) {
        setDatabasePreflightState(previousState.kind === "ready"
          && previousState.fingerprint === requestFingerprint
          ? previousState
          : { kind: "idle" });
        return;
      }
      setDatabasePreflightState({
        kind: "error",
        message: errorMessage(error),
      });
    } finally {
      if (requestGeneration === databaseRequestGeneration.current) {
        setDatabasePreflightCancellationPending(false);
      }
    }
  }

  async function cancelDatabasePreflight() {
    if (databasePreflightState.kind !== "working" || databasePreflightCancellationPending) return;
    setDatabasePreflightCancellationPending(true);
    setDatabasePreflightCancellationError(null);
    try {
      await cancelOperation("databasePreflight");
    } catch (error: unknown) {
      setDatabasePreflightCancellationError(errorMessage(error));
      setDatabasePreflightCancellationPending(false);
    }
  }

  function changePrivacyMode(mode: PrivacyMode) {
    exportRequestGeneration.current += 1;
    setLocalPrivacyMode(mode);
    onPrivacyModeChange?.(mode);
    setDatabasePreflightState({ kind: "idle" });
    databaseRequestGeneration.current += 1;
  }

  /** Applies a delivery preset; returns the notice about its database target, if any. */
  function applyDeliveryPreset(openedPreset: DeliveryPreset): string | null {
    changeExportFormat(openedPreset.format);
    setConnectionFormKey((current) => current + 1);
    const scriptNotice = applySqlServerScriptPreset(openedPreset.sqlServerScript);
    setLocalPrivacyMode(openedPreset.privacyMode);
    onPrivacyModeChange?.(openedPreset.privacyMode);
    if (openedPreset.databaseTarget) {
      const storedTarget = openedPreset.databaseTarget;
      const destructivePolicy = storedTarget.tablePolicy === "replace";
      setDatabaseTarget({
        ...defaultDatabaseTarget(storedTarget.kind, dataset.fileName),
        schema: storedTarget.schema,
        table: storedTarget.table,
        // A saved configuration never brings back «Reemplazar»: it is chosen again in each session.
        tablePolicy: destructivePolicy ? "create_only" : storedTarget.tablePolicy,
      });
      setConnectionAttempted(false);
      setDatabasePreflightState({ kind: "idle" });
      databaseRequestGeneration.current += 1;
      if (destructivePolicy) {
        return "La configuración proponía reemplazar la tabla. Se cargó «Crear una tabla nueva»; elige «Reemplazar la tabla» y vuelve a analizar si quieres autorizarlo en esta sesión.";
      }
      return "Configuración aplicada. Vuelve a escribir la conexión de esta sesión y analiza la compatibilidad antes de escribir.";
    } else {
      setDatabaseTarget(defaultDatabaseTarget(databaseKindForExportFormat(openedPreset.format) ?? "postgresql", dataset.fileName));
      setConnectionAttempted(false);
      setDatabasePreflightState({ kind: "idle" });
      databaseRequestGeneration.current += 1;
    }
    return scriptNotice;
  }

  /**
   * A key that is missing from these data is cleared, not shortened: updating by
   * part of a composite key would match the wrong rows.
   */
  function applySqlServerScriptPreset(stored: SqlServerScriptOptions | undefined): string | null {
    if (!stored) {
      setSqlServerScript(DEFAULT_SQL_SERVER_SCRIPT);
      return null;
    }
    const missingKeys = stored.mode === "upsert"
      ? stored.keyColumns.filter((column) => !dataset.columns.some((item) => item.name === column))
      : [];
    setSqlServerScript({
      ...DEFAULT_SQL_SERVER_SCRIPT,
      ...stored,
      keyColumns: stored.mode === "upsert" && missingKeys.length === 0 ? stored.keyColumns : [],
    });
    if (missingKeys.length === 0) return null;
    return `La clave de la configuración guardada (${missingKeys.join(", ")}) no está en estos datos. Elige de nuevo las columnas clave antes de exportar.`;
  }


  // «Exportar y abrir en Power BI»: the next successful CSV, Excel or Parquet export opens it.
  useEffect(() => {
    // Only the export that asked for it opens Power BI, once.
    if (exportState.kind !== "success") setAutoOpen(null);
    const pending = openPowerBiAfterExportRef.current;
    if (!pending) return;
    if (exportState.kind === "success") {
      openPowerBiAfterExportRef.current = null;
      if (["CSV", "Excel", "Parquet"].includes(exportState.result.format)) {
        setAutoOpen({ result: exportState.result, design: pending.design });
      }
    } else if (exportState.kind === "cancelled" || exportState.kind === "error") {
      openPowerBiAfterExportRef.current = null;
    }
  }, [exportState]);

  // A write to a database spends what the analysis and the confirmation vouched for: the table
  // is no longer the one analysed, so the next write needs both again (whatever the policy).
  const settleDatabaseWrite = useEffectEvent(() => {
    if (!exportedWith?.takeFocus || !isDatabaseExportFormat(exportedWith.format)) return;
    setConfirmedReplaceKey(null);
    setDatabasePreflightState({ kind: "idle" });
    databaseRequestGeneration.current += 1;
  });
  useEffect(() => {
    if (exportState.kind === "success" || (exportState.kind === "error" && exportState.uncertain)) {
      settleDatabaseWrite();
    }
  }, [exportState]);

  // A contract that just failed after «Exportar» takes the focus: the button it came from
  // ends up far from the notice that explains it.
  const gateTitleRef = useRef<HTMLHeadingElement>(null);
  const previousGateKind = useRef(contract.gate.kind);
  // While the focused title announces the failure (with its description), the reason beside the
  // button changes at the same moment: it stays silent until the focus leaves the title.
  const [gateTitleHasFocus, setGateTitleHasFocus] = useState(false);
  const focusGateFailure = useEffectEvent(() => {
    const title = gateTitleRef.current;
    if (!title) return;
    setGateTitleHasFocus(true);
    title.focus({ preventScroll: true });
    title.scrollIntoView?.({
      block: "start",
      behavior: window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ? "auto" : "smooth",
    });
  });
  useEffect(() => {
    const previous = previousGateKind.current;
    previousGateKind.current = contract.gate.kind;
    if (previous === "loading" && contract.gate.kind === "ready" && !contract.gate.result.passed) {
      focusGateFailure();
    }
  }, [contract.gate]);

  const privacySelect = (
    <label className="privacy-mode">
      Protección
      <select
        aria-label="Protección de datos personales"
        aria-describedby={selectedPrivacyMode === "hash" ? "privacy-mode-note" : undefined}
        value={selectedPrivacyMode}
        onChange={(event) => {
          setPrivacyPickedInOptions(!showsPrivacySection);
          changePrivacyMode(event.target.value as PrivacyMode);
        }}
        disabled={busy}
      >
        <option value="none">Sin protección adicional</option>
        <option value="mask">Enmascarar columnas detectadas</option>
        <option value="hash">Seudonimizar columnas detectadas</option>
      </select>
      {selectedPrivacyMode === "hash" && (
        <small id="privacy-mode-note" className="privacy-mode__note">
          Cada valor se cambia por un código irreversible, distinto en cada exportación (hash SHA-256 con sal): nadie puede recuperar el original probando valores, pero tampoco se pueden cruzar dos exportaciones. Es seudonimización, no anonimización; revisa el archivo antes de compartirlo.
        </small>
      )}
    </label>
  );

  return (
    <>
      <header className="phase-header phase-header--compact">
        <div>
          <h2>Guarda una copia</h2>
        </div>
      </header>
      <div className="delivery-flow">
      {/* The destination comes first: it decides the format, the table and what the summary says. */}
      <div className="delivery-target">
        <fieldset className="delivery-destination" disabled={busy}>
          <legend>Destino</legend>
          <div className="delivery-destination__options">
            {DELIVERY_DESTINATIONS.map((option) => (
              <label key={option.id} data-selected={destination === option.id || undefined}>
                <input
                  type="radio"
                  name="delivery-destination"
                  value={option.id}
                  checked={destination === option.id}
                  onChange={() => chooseDestination(option.id)}
                />
                <Icon name={DESTINATION_ICONS[option.id]} size={18} />{option.label}
              </label>
            ))}
          </div>
        </fieldset>
          <label className="export-format">
            {destination === "sqlserver" ? "Cómo llevarlo" : "Formato"}
            <select
              aria-label="Formato de exportación"
              aria-describedby="export-format-description"
              value={selectedExportFormat}
              onChange={(event) => changeExportFormat(event.target.value as ExportFormat)}
              disabled={busy}
            >
              {destinationFormats.map((option) => (
                <option key={option.format} value={option.format}>{option.label}</option>
              ))}
            </select>
          </label>
            <small id="export-format-description" className="delivery-target__note">
              {selectedFormatOption?.description}
            </small>
      </div>
      <section className="delivery-block" aria-labelledby="quality-contract-title">
        <h3 id="quality-contract-title" className="visually-hidden">Calidad</h3>
        <details
          className="delivery-fold delivery-quality"
          open={qualityOpen}
          onToggle={(event) => setQualityOpen(event.currentTarget.open)}
        >
          <summary>
            <span><strong>Calidad</strong> <span className="delivery-quality__state">{qualityState}</span></span>
            <span className="delivery-quality__change">Cambiar</span>
          </summary>

        <fieldset className="delivery-route">
          <legend className="visually-hidden">Ruta de entrega</legend>
          <label data-selected={contract.kind === "with_contract" || undefined}>
            <input
              type="radio"
              name="delivery-validation-route"
              checked={contract.kind === "with_contract"}
              disabled={busy || dataset.columns.length === 0}
              onChange={() => {
                if (contract.kind === "with_contract") return;
                setSkipChosen(false);
                setRulesEditorOpen(true);
                const next = withAddedRule(rules, dataset);
                if (next) changeRules(next);
              }}
            />
            <span>
              <strong>Validar calidad</strong>
              <small>
                {suggestedRules.length > 0 || contract.kind === "with_contract"
                  ? "Recomendado"
                  : "Columnia no propone comprobaciones para estos datos; añades las tuyas"}
              </small>
            </span>
          </label>
          <label data-selected={skipsValidation || undefined}>
            <input
              type="radio"
              name="delivery-validation-route"
              checked={skipsValidation}
              disabled={busy}
              onChange={() => {
                setSkipChosen(true);
                if (contract.kind !== "without_contract") changeRules([]);
              }}
            />
            <span>
              <strong>Exportar sin validar</strong>
              <small>La copia se crea sin comprobar reglas.</small>
            </span>
          </label>
        </fieldset>

        {contract.kind === "without_contract" && !skipsValidation && (
          <div className="quality-suggestions" role="group" aria-labelledby="quality-suggestions-title">
            <h4 id="quality-suggestions-title">
              {suggestedRules.length === 1
                ? "Columnia propone 1 comprobación"
                : `Columnia propone ${suggestedRules.length} comprobaciones`}
            </h4>
            <ul>
              {suggestedRules.map((rule, index) => (
                <li key={`${rule.kind}:${rule.column}`}>
                  <label>
                    <input
                      type="checkbox"
                      checked={!excludedSuggestions.includes(index)}
                      disabled={busy}
                      onChange={() => toggleSuggestion(index)}
                    />
                    {summarizeQualityRule(rule)}
                  </label>
                </li>
              ))}
            </ul>
            <button
              type="button"
              className="secondary-action"
              disabled={busy || chosenSuggestions.length === 0}
              onClick={() => changeRules(chosenSuggestions)}
            >
              {chosenSuggestions.length === 1 ? "Usar esta comprobación" : `Usar estas ${chosenSuggestions.length} comprobaciones`}
            </button>
          </div>
        )}

        {contract.kind === "with_contract" ? (
          <>
            <div className="quality-contract__summary" aria-labelledby="quality-rules-summary-title">
              <div>
                <h4 id="quality-rules-summary-title">Qué se exige</h4>
              </div>
              {/* While editing, the editor itself lists every rule. */}
              {!rulesEditorOpen && (
                <ol className="quality-contract__rules">
                  {rules.map((rule, index) => (
                    <li key={index} data-failed={failedRuleNumbers.includes(index + 1) || undefined}>
                      <strong>Regla {index + 1}:</strong>{" "}
                      {summarizeQualityRule(rule)}
                      {failedRuleNumbers.includes(index + 1) && <> <span className="quality-contract__failed">No se cumple.</span></>}
                    </li>
                  ))}
                </ol>
              )}
              {missingSuggestions.length > 0 && (
                <button
                  type="button"
                  className="secondary-action"
                  onClick={() => changeRules([...rules, ...missingSuggestions])}
                  disabled={busy}
                >
                  {missingSuggestions.length === 1
                    ? "Añadir la comprobación sugerida que falta"
                    : `Añadir las ${missingSuggestions.length} comprobaciones sugeridas que faltan`}
                </button>
              )}
              <button
                type="button"
                className="secondary-action"
                aria-expanded={rulesEditorOpen}
                aria-controls="quality-rules-editor"
                onClick={() => setRulesEditorOpen((current) => !current)}
                disabled={busy}
              >
                {rulesEditorOpen ? "Cerrar edición" : "Editar reglas"}
              </button>
            </div>
            {rulesEditorOpen && <div id="quality-rules-editor" className="quality-rules-editor">
              <QualityRulesEditor rules={rules} dataset={dataset} busy={busy} validationErrorRuleIndex={validationErrorRuleIndex} failedRuleIndexes={failedRuleNumbers.map((number) => number - 1)} onRulesChange={changeRules} />
            </div>}
            <details className="quality-contract__utilities">
              <summary>Importar o guardar reglas</summary>
              <div className="quality-contract__commandbar" aria-label="Acciones del contrato">
              <div className="quality-contract__management">
                <button type="button" aria-label="Importar contrato" onClick={() => void importQualityRules()} disabled={busy}>Importar</button>
                <button type="button" aria-label="Guardar contrato" onClick={() => void saveQualityContract()}
                  disabled={busy || validationError !== null}>Guardar</button>
              </div>
              </div>
            </details>
            {migrationState.kind === "working" && <p className="notice" role="status">Importando y comprobando compatibilidad…</p>}
            {migrationState.kind === "ready" && (
              <div className="notice quality-migration-result" role="status" aria-live="polite">
                <strong>Importación revisada</strong>
                <span>
                  {migrationState.result.report.convertedItems} reglas importadas · {migrationState.result.report.omittedItems} omitidas de {migrationState.result.report.totalItems} · origen {migrationState.result.sourceFormat === "columnia" ? "Columnia" : "legado"}
                  {migrationState.result.sourceVersion ? ` v${migrationState.result.sourceVersion}` : " sin versión"}
                </span>
                {migrationState.result.report.artifactSha256 && (
                  <small>SHA-256 del artefacto: {migrationState.result.report.artifactSha256}</small>
                )}
                {migrationState.result.report.manualActions.length > 0 && (
                  <div>
                    <strong>Acciones manuales</strong>
                    <ul>
                      {migrationState.result.report.manualActions.map((action) => <li key={action}>{action}</li>)}
                    </ul>
                  </div>
                )}
                {migrationState.result.warnings.length > 0 && (
                  <ul>
                    {migrationState.result.warnings.map((warning, index) => (
                      <li key={`${warning.ruleIndex}-${index}`}>
                        <strong>{warning.severity === "omitted" ? "Omitida" : "Advertencia"} · regla {warning.ruleIndex} · {warning.sourceKind}</strong>: {warning.message}
                      </li>
                    ))}
                  </ul>
                )}
              </div>
            )}
            {migrationState.kind === "error" && <p className="notice notice--error" role="alert">No se pudo importar el contrato: {migrationState.message}</p>}
            {qualityFileState.kind === "working" && <p className="notice" role="status">Guardando contrato versionado…</p>}
            {qualityFileState.kind === "ready" && (
              <p className="notice" role="status" aria-live="polite">
                Contrato guardado · formato Columnia v{qualityFileState.document.version} · {qualityFileState.document.rules.length} reglas.
              </p>
            )}
            {qualityFileState.kind === "error" && <p className="notice notice--error" role="alert">No se pudo guardar el contrato: {qualityFileState.message}</p>}
          </>
        ) : null}
        </details>

        {/* Whatever stops the export stays outside the fold. */}
        {validationError && (
          <p id="quality-rule-validation-error" className="notice notice--error" role="alert">
            {validationError}
          </p>
        )}

        {(contract.gate.kind === "ready" || contract.gate.kind === "stale") && (
          // Only an approval is announced as a status; a failure takes the focus on its title instead,
          // so a screen reader says one sentence once.
          <div
            className={`quality-gate quality-gate--${contract.gate.result.passed ? "passed" : "failed"}`}
            role={contract.gate.kind === "ready" && contract.gate.result.passed ? "status" : undefined}
          >
            <h4
              ref={gateTitleRef}
              tabIndex={-1}
              className="quality-gate__title"
              aria-describedby="quality-gate-summary"
              onBlur={() => setGateTitleHasFocus(false)}
            >
              {contract.gate.kind === "stale"
                ? "Resultado desactualizado"
                : contract.gate.result.passed ? "Contrato aprobado" : "Contrato fallido"}
            </h4>
            <span id="quality-gate-summary">
              {contract.gate.result.failedRules === 1 || contract.gate.result.totalRules === 1
                ? `${contract.gate.result.failedRules.toLocaleString("es-ES")} de ${plural(contract.gate.result.totalRules, "regla", "reglas")} falló`
                : `${contract.gate.result.failedRules.toLocaleString("es-ES")} de ${plural(contract.gate.result.totalRules, "regla", "reglas")} fallaron`}
              {" · "}
              {contract.gate.result.rowCount === 1
                ? "1 fila comprobada"
                : `${contract.gate.result.rowCount.toLocaleString("es-ES")} filas comprobadas`}
            </span>
            {failedRuleNumbers.length > 0 && (
              <p className="quality-gate__next">
                No se volverá a validar sin cambios: corrige los datos en Limpiar o ajusta {failedRuleNumbers.length === 1
                  ? `la regla ${failedRuleNumbers[0]}`
                  : `las reglas ${failedRuleNumbers.slice(0, -1).join(", ")} y ${failedRuleNumbers.at(-1)}`}.
              </p>
            )}
            {failedRuleNumbers.length > 0 && onReviewPreparation && (
              <button type="button" className="secondary-action quality-gate__action" onClick={onReviewPreparation}>
                Corregir en Limpiar
              </button>
            )}
            {contract.gate.result.failedRules > 0 && (
              <div className="quality-gate__issues" aria-label="Resumen de problemas de calidad">
                <strong>Problemas detectados</strong>
                <ul>
                  {contract.gate.result.rules.map((result, index) => {
                    if (result.passed) return null;
                    const guidance = QUALITY_ISSUE_GUIDANCE[result.kind];
                    return (
                      <li key={index}>
                        <strong>{guidance.title} · {result.column === QUALITY_DATASET_COLUMN ? "Todo el archivo" : result.column}</strong>
                        <span>
                          {plural(result.invalidCount, "incumplimiento", "incumplimientos")} entre {plural(result.checkedCount, "elemento evaluado", "elementos evaluados")}
                          {" "}({formatPercent(result.invalidPct, 1)}). {guidance.nextStep}
                        </span>
                        {contract.gate.kind === "ready" && rules[index] && (
                          <button type="button" onClick={() => editQualityRule(index)}>
                            Revisar regla {index + 1}
                          </button>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}
          </div>
        )}
      </section>
      <div className="delivery-options">
          {destination === "powerbi" && (
            <div className="delivery-report">
              <p>
                {reportDesign
                  ? <><strong>Informe:</strong> {designLabel(reportDesign)}</>
                  : shownReportProblem
                  ? <>Tu informe guardado no encaja con estos datos: {shownReportProblem} Vuelve a diseñarlo.</>
                  : reportToCheck
                  ? "Comprobando tu informe con estos datos…"
                  : "Columnia puede crear también un informe con gráficos, listo para retocar en Power BI."}
              </p>
              <div className="delivery-report__actions">
                <button
                  type="button"
                  className="secondary-action"
                  disabled={busy || columnProfiles === null}
                  onClick={() => setDesignerOpen(true)}
                >
                  {reportDesign ? "Cambiar el diseño" : "Diseñar el informe"}
                </button>
                {reportDesign && (
                  <button type="button" className="secondary-action" disabled={busy} onClick={() => changeReport(null)}>
                    Quitar el informe
                  </button>
                )}
              </div>
              {columnProfiles === null && (
                <p className="delivery-report__hint">Se podrá diseñar cuando termine el análisis de calidad.</p>
              )}
            </div>
          )}
          {designerOpen && (
            <Suspense fallback={null}>
              <ReportDesigner
                // What Gráficos was showing goes before the design of another time.
                design={designerSeed ? null : reportDesign}
                seed={designerSeed}
                onClose={closeDesigner}
                onUse={(design) => {
                  changeReport({ dataset, design });
                  if (selectedExportFormat !== "parquet") changeExportFormat("parquet");
                  closeDesigner();
                }}
              />
            </Suspense>
          )}
          {exceedsExcel && (
            <div className="notice notice--warning" role="alert">
              <p><strong>Este archivo no cabe en Excel.</strong> CSV y Parquet lo conservan entero.</p>
              <ul>{excelLimitIssues.map((issue) => <li key={issue}>{issue}</li>)}</ul>
              <button type="button" className="secondary-action" disabled={busy} onClick={() => changeExportFormat("csv")}>
                Exportar como CSV
              </button>
            </div>
          )}
          {selectedExportFormat === "bundle" && (
            <p className="export-requirement" role="note">
              {`El paquete contendrá ${listFileNames(bundleFileNames({ recipe: recipeDraft !== null, quality: contract.kind === "with_contract" }))}.`}
              {recipeDraft
                ? " recipe.json lleva la receta activa validada, con sus hashes en manifest.json."
                : " No lleva recipe.json porque no hay una receta activa: los cambios aplicados desde la propuesta no forman una receta."}
            </p>
          )}
          {isSqlServerFile && (
            <SqlServerScriptTarget
              value={sqlServerScript}
              columns={dataset.columns.map((column) => column.name)}
              disabled={busy}
              onChange={setSqlServerScript}
              columnProfiles={columnProfiles}
              rowCount={dataset.rowCount}
            />
          )}
          {tsqlScriptTooLarge && (
            <div className="notice notice--warning" role="status">
              <p>
                Este script será muy grande para SQL Server (unos{" "}
                {Math.round(estimateTsqlScriptBytes(dataset.rowCount, exportedColumnCount) / (1024 * 1024)).toLocaleString("es-ES")} MB):
                puede rechazarlo al ejecutarlo en un solo lote. Usa el paquete BULK INSERT.
              </p>
              <button
                className="secondary-action"
                type="button"
                onClick={() => changeExportFormat("sqlserver_bulk")}
                disabled={busy}
              >
                Cambiar a Paquete BULK INSERT
              </button>
            </div>
          )}
          {isDatabaseExportFormat(selectedExportFormat) && (
            <fieldset className="database-target">
              <legend>Conexión · {exportDestinationLabel}</legend>
              <DatabaseConnectionForm
                key={connectionFormKey}
                kind={databaseTarget.kind}
                disabled={busy}
                blockedByBusy={busy}
                errorId={invalidDatabaseTargetField === "connection" ? "database-target-validation-error" : undefined}
                onChange={(connection) => changeDatabaseTarget({ connection })}
              />
              <div className="database-target__grid">
                <label>
                  Esquema de destino
                  <input
                    value={databaseTarget.schema}
                    aria-invalid={invalidDatabaseTargetField === "schema" || undefined}
                    aria-describedby={invalidDatabaseTargetField === "schema" ? "database-target-validation-error" : undefined}
                    onChange={(event) => changeDatabaseTarget({ schema: event.target.value })}
                    disabled={busy}
                  />
                </label>
                <label>
                  Tabla
                  <input
                    value={databaseTarget.table}
                    aria-invalid={invalidDatabaseTargetField === "table" || undefined}
                    aria-describedby={invalidDatabaseTargetField === "table" ? "database-target-validation-error" : undefined}
                    onChange={(event) => changeDatabaseTarget({ table: event.target.value })}
                    disabled={busy}
                  />
                </label>
              </div>
              <fieldset className="sqlserver-script-target__modes database-target__policy" disabled={busy}>
                <legend>Política de tabla</legend>
                {TABLE_POLICIES.map((option) => {
                  const unavailable = option.policy === "replace" && databaseTarget.kind === "mysql";
                  return (
                    <label key={option.policy} className="sqlserver-script-target__mode">
                      <input
                        type="radio"
                        name="database-table-policy"
                        value={option.policy}
                        checked={databaseTarget.tablePolicy === option.policy}
                        disabled={unavailable}
                        onChange={() => changeDatabaseTarget({ tablePolicy: option.policy })}
                      />
                      <span>
                        <strong>{option.label}</strong>
                        <small>{unavailable ? "No disponible en MySQL: aún no hay una sustitución atómica segura." : option.description}</small>
                      </span>
                    </label>
                  );
                })}
              </fieldset>
              {showDatabaseTargetError && (
                <p
                  id={invalidDatabaseTargetField ? "database-target-validation-error" : undefined}
                  className="notice notice--error"
                  role="alert"
                >
                  {databaseTargetError}
                </p>
              )}
              <div className="database-target__analyze">
                <button
                  className="secondary-action"
                  type="button"
                  onClick={() => void preflightDatabaseTarget()}
                  disabled={busy}
                  aria-disabled={databaseTargetError !== null || undefined}
                  aria-describedby={showDatabaseTargetError ? "database-target-validation-error" : undefined}
                >
                  {databasePreflightState.kind === "working" ? "Analizando compatibilidad…" : "Analizar compatibilidad"}
                </button>
                {!activePreflight && databasePreflightState.kind === "idle" && !showDatabaseTargetError && (
                  <p className="export-requirement" role="note">
                    {wroteTableNow
                      ? "La tabla ya cambió con la última escritura, así que el análisis anterior no sirve: analiza el esquema y los datos de nuevo para escribir otra vez. Este paso no escribe en el destino."
                      : "Analiza el esquema y los datos para habilitar la entrega remota. Este paso no escribe en el destino."}
                  </p>
                )}
              </div>
              {databasePreflightState.kind === "working" && (
                <div className="database-preflight__progress">
                  <p className="notice" role="status">
                    {databasePreflightCancellationPending
                      ? "Esperando que termine el análisis…"
                      : "Analizando los datos y las columnas del destino. No se han escrito datos."}
                  </p>
                  <button
                    className="secondary-action"
                    type="button"
                    onClick={() => void cancelDatabasePreflight()}
                    disabled={databasePreflightCancellationPending}
                  >
                    {databasePreflightCancellationPending ? "Esperando cancelación…" : "Cancelar análisis"}
                  </button>
                  {databasePreflightCancellationError && (
                    <p className="notice notice--error" role="alert">
                      No se pudo cancelar el análisis: {databasePreflightCancellationError}
                    </p>
                  )}
                </div>
              )}
              {activePreflight && (
                <div className={activePreflight.ready ? "notice notice--success database-preflight" : "notice notice--error database-preflight"} role={activePreflight.ready ? "status" : "alert"}>
                  <p>{activePreflight.ready
                    ? `Comprobación previa completa para ${activePreflight.schema ? `${activePreflight.schema}.` : ""}${activePreflight.table}. No se ha escrito ningún dato.`
                    : "Comprobación previa bloqueada. Resuelve los problemas antes de exportar; no se ha escrito ningún dato."}</p>
                  {activePreflight.issues.length > 0 && (
                    <ul>
                      {activePreflight.issues.map((issue, index) => (
                        <li key={`${issue.category}-${issue.column ?? "dataset"}-${index}`}>
                          <strong>{issue.severity === "blocking" ? "Bloqueo" : issue.severity === "warning" ? "Advertencia" : "Información"}{issue.column ? ` · ${issue.column}` : ""}:</strong> {issue.message}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              )}
              {databasePreflightState.kind === "error" && (
                <p className="notice notice--error" role="alert">{databasePreflightState.message}</p>
              )}
            </fieldset>
          )}
      </div>
      {showsPrivacySection && (
        <section className="notice privacy-signals delivery-privacy" aria-labelledby="privacy-signals-title">
          <h3 id="privacy-signals-title" className="visually-hidden">Datos personales</h3>
          {personalDataColumns.length > 0 && (
            <p>
              <strong>Datos personales detectados</strong> en {personalDataColumns.length === 1 ? "1 columna" : `${personalDataColumns.length} columnas`}: {personalDataColumns.join(", ")}.
            </p>
          )}
          <div className="delivery-privacy__choice">
            {privacySelect}
            {exportsUnprotectedPersonalData && (
              <label className="quality-rule__check">
                <input
                  type="checkbox"
                  checked={confirmedUnprotectedKey === personalDataKey}
                  disabled={busy}
                  onChange={(event) => setConfirmedUnprotectedKey(event.target.checked ? personalDataKey : null)}
                />
                Confirmo que exporto estas columnas sin enmascarar ni aplicar hash
              </label>
            )}
          </div>
        </section>
      )}
      <details className="delivery-fold delivery-more">
        <summary>
          Más opciones{!showsPrivacySection && selectedPrivacyMode !== "none" ? " · protección de datos activada" : ""}
        </summary>
        {!showsPrivacySection && privacySelect}
        <DeliveryPresets
          dataset={dataset}
          currentPreset={(name) => ({
            version: 1,
            name,
            format: selectedExportFormat,
            selectedColumns: dataset.columns.map((column) => column.name),
            privacyMode: selectedPrivacyMode,
            ...(isSqlServerFile ? {
              sqlServerScript: {
                ...sqlServerScript,
                keyColumns: sqlServerScript.mode === "upsert" ? sqlServerKeys : [],
              },
            } : {}),
            ...(isDatabaseExportFormat(selectedExportFormat) ? {
              databaseTarget: {
                kind: databaseTarget.kind,
                schema: databaseTarget.schema,
                table: databaseTarget.table,
                tablePolicy: databaseTarget.tablePolicy,
              },
            } : {}),
          })}
          onApply={applyDeliveryPreset}
        />
      </details>
      <div className="delivery-finish">
        {contract.kind === "without_contract" && (
          <label className="export-confirmation">
            <input
              type="checkbox"
              checked={contract.confirmation === "confirmed"}
              disabled={busy}
              onChange={(event) => onContractAction({
                kind: "confirmation_changed",
                confirmation: event.target.checked ? "confirmed" : "required",
              })}
            />
            Confirmo que quiero exportar sin validar la calidad
          </label>
        )}
        {/* PRODUCT.md, principle 2: what leaves, in the flow, right above the only export button. */}
        <section className="delivery-summary-lines" aria-labelledby="delivery-summary-title">
          <h3 id="delivery-summary-title" className="visually-hidden">Vas a exportar</h3>
          <p className="delivery-sentence">
            {plural(dataset.rowCount, "fila", "filas")} · {plural(exportedColumnCount, "columna", "columnas")} · {exportDestinationLabel}
            <small>El original no se modifica.</small>
          </p>
          {details.length > 0 && (
            <dl className="delivery-summary">
              {details.map((item) => (
                <div key={item.label}>
                  <dt>{item.label}</dt>
                  <dd>{item.value}</dd>
                </div>
              ))}
            </dl>
          )}
          {replacesTable && (
            <div className="notice notice--warning delivery-replace" role="note">
              {replaceWarning && !wroteTableNow && <p><strong>{replaceWarning}</strong></p>}
              <label className="export-confirmation">
                <input
                  type="checkbox"
                  checked={!needsReplaceConfirmation}
                  disabled={busy || activePreflight === null}
                  onChange={(event) => setConfirmedReplaceKey(event.target.checked ? replaceKey : null)}
                />
                {activePreflight?.tableExists
                  ? `Entiendo que se borrará el contenido actual de ${replaceTableName}`
                  : `Entiendo que se borrará el contenido actual de ${replaceTableName} si ya existe`}
              </label>
              {activePreflight === null && (
                <p className="delivery-replace__hint">Se podrá confirmar cuando analices la compatibilidad: así se sabe qué hay en la tabla.</p>
              )}
            </div>
          )}
        </section>
        {/* The button stays in the flow, after the summary: no fixed copy can export with the summary out of view. */}
        <div className="delivery-commit">
          <div className="export-actions-row">
            <button
              className={`${showsCurrentResult ? "secondary-action" : replacesTable ? "danger-action" : "primary-action"} export-action`}
              type="button"
              onClick={() => {
                if (exportDisabled) {
                  if (databaseTargetProblem) setConnectionAttempted(true);
                  return;
                }
                openPowerBiAfterExportRef.current = destination === "powerbi" ? { design: reportDesign } : null;
                void requestExport(selectedExportFormat);
              }}
              aria-disabled={exportDisabled || undefined}
              aria-describedby="export-blocked-reason"
            >
              {exportActionLabel}
            </button>
          </div>
          {/* Always mounted: a live region announces text that changes, not one that appears. */}
          <p
            id="export-blocked-reason"
            className="export-blocked-reason"
            role="status"
            aria-live={gateTitleHasFocus && contract.gate.kind === "ready" ? "off" : undefined}
          >{shownBlockedReason}</p>
          {/* The validation runs from this button, so its progress and its error stay beside it. */}
          {contract.gate.kind === "loading" && (
            <div className="quality-contract__validation-progress">
              <p className="notice" role="status">
                {qualityValidationCancellationPending ? "Esperando que termine la validación…" : "Validando contrato localmente…"}
              </p>
              <button
                type="button"
                className="secondary-action"
                onClick={() => void cancelQualityValidation()}
                disabled={qualityValidationCancellationPending}
              >
                {qualityValidationCancellationPending ? "Esperando cancelación…" : "Cancelar validación"}
              </button>
              {qualityValidationCancellationError && (
                <p className="notice notice--error" role="alert">
                  No se pudo cancelar la validación: {qualityValidationCancellationError}
                </p>
              )}
            </div>
          )}
          {contract.gate.kind === "error" && <p className="notice notice--error" role="alert">No se pudo validar: {contract.gate.message}</p>}
        </div>
      </div>
      </div>
      <div className="delivery-outcome">
        {exportState.kind === "loading" && (
          <OperationProgressView
            progress={exportState.progress}
            cancellation={exportState.cancellation === "requested"
              ? { kind: "requested" }
              : {
                  kind: "available",
                  onCancel: onCancelExport,
                  ...(exportState.cancellationError ? { error: exportState.cancellationError } : {}),
                }}
          />
        )}
        {exportState.kind === "success" && (
          <DeliveryResult
            result={exportState.result}
            autoOpenPowerBi={autoOpen?.result === exportState.result}
            reportDesign={autoOpen?.result === exportState.result ? autoOpen.design : null}
            contract={contract}
            recipeDraft={recipeDraft}
            preparationChanges={preparationChanges}
            approvedQualitySummary={approvedQualitySummary}
            current={showsCurrentResult}
            takeFocus={exportedWith?.takeFocus ?? false}
            databaseLocation={exportedWith?.location ?? null}
            databasePolicy={exportedWith?.tablePolicy ?? null}
            replacedRowCount={exportedWith?.replacedRowCount ?? null}
          />
        )}
        {exportState.kind === "cancelled" && (
          <div className="notice" role="status">
            <strong>Exportación cancelada.</strong> No se publicó una salida; los datos preparados siguen disponibles para reintentar.
          </div>
        )}
        {exportState.kind === "error" && (
          <div className="notice notice--error" role="alert">
            {/* DAT-10: when the commit fails the rows may already be saved. */}
            {exportState.uncertain ? (
              <>
                <strong>Resultado incierto.</strong> {exportState.message}
              </>
            ) : (
              <>
                <strong>No se pudo crear la copia.</strong> {exportState.message}
                <p>Los datos preparados siguen disponibles. Revisa el destino e inténtalo de nuevo.</p>
              </>
            )}
          </div>
        )}
      </div>
    </>
  );
}
