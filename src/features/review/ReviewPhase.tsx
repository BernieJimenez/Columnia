import { useEffect, useId, useRef, useState, type ReactNode } from "react";

import { busyDescribedBy } from "../../busyReasons";
import { useLatest } from "../../useLatest";

import { renderCellValue } from "../../components/CellText";
import { ColumnProfileHeader, columnProfileSignals } from "../../components/ColumnProfileHeader";
import { OperationProgressView } from "../../components/OperationProgressView";
import { ReviewTabList, type ReviewTab } from "../../components/ReviewTabList";
import { cancelOperation, queryDataset } from "../../bridge";
import type {
  ColumnProfile,
  DatasetQueryEngine,
  DatasetPreview,
  DatasetProfile,
  DatasetQueryResult,
  SqlQueryHistoryEntry,
} from "../../bridge";
import type { ReadyDatasetStatus } from "../load/loadModel";
import {
  ANALYSIS_SAMPLE_ROW_OPTIONS,
  isAnalysisSampleRows,
  nextPageOffset,
  profileProvenanceText,
  pageRange,
  readAnalysisSampleRowsPreference,
  previousPageOffset,
  readQueryEnginePreference,
  type AnalysisSampleRows,
  type ProfileStatus,
  writeAnalysisSampleRowsPreference,
  writeQueryEnginePreference,
} from "./reviewModel";
import { DatasetComparisonSection } from "./DatasetComparisonSection";
import { QualitySnapshot } from "./QualitySnapshot";
import type { ReviewComparison } from "./useReviewController";
import { formatDataType, formatDecimal, formatNumber, formatPercent } from "../../format";
import { isRowAuditColumn } from "../../rowAudit";
import { isNumericType } from "../../dataTypes";
import {
  MarkerNote,
  QualityVisuals,
  formatStatistic,
  rangeValue,
  readsAsCode,
  profileColumnTypeLabel,
  suggestedTypeLabel,
} from "./ReviewCharts";
import "./review.css";
import { plural } from "../../plural";
import { errorMessage } from "../../bridge/errors";

interface ReviewPhaseProps {
  datasetStatus: ReadyDatasetStatus;
  profileStatus: ProfileStatus;
  reviewTab: ReviewTab;
  onTabChange: (tab: ReviewTab) => void;
  onPageChange: (offset: number) => void;
  onCancelPageChange?: () => void;
  pageCancellationPending?: boolean;
  onCancelProfile: () => void;
  /** Runs the quality analysis again; the profile error carries this button. */
  onRetryProfile?: () => void;
  comparison: ReviewComparison;
  /** «Combinar en Limpiar»: this view compares; Limpiar joins and consolidates. */
  onCombineInPrepare?: () => void;
  datasetRevision?: number;
  /** Label of the current version once Limpiar changed the data. */
  currentChange?: string | null;
  analysisSampleRows?: AnalysisSampleRows;
  onAnalysisSampleRowsChange?: (sampleRows: AnalysisSampleRows) => void;
}

export function ReviewPhase({
  datasetStatus,
  profileStatus,
  reviewTab,
  onTabChange,
  onPageChange,
  onCancelPageChange = () => undefined,
  pageCancellationPending = false,
  onCancelProfile,
  onRetryProfile,
  comparison,
  onCombineInPrepare,
  datasetRevision = 0,
  currentChange = null,
  analysisSampleRows,
  onAnalysisSampleRowsChange = () => undefined,
}: ReviewPhaseProps) {
  const comparisonStatus = comparison.status;
  const comparisonActive = comparisonStatus.kind !== "idle" || comparison.joinStatus.kind !== "idle";
  const [comparisonOpen, setComparisonOpen] = useState(comparisonActive);
  const [localAnalysisSampleRows, setLocalAnalysisSampleRows] = useState(readAnalysisSampleRowsPreference);
  const selectedAnalysisSampleRows = analysisSampleRows ?? localAnalysisSampleRows;

  useEffect(() => {
    if (comparisonActive) setComparisonOpen(true);
  }, [comparisonActive]);

  return (
    <>
      <header className="phase-header phase-header--compact">
        <div>
          <h2>Datos y análisis</h2>
        </div>
      </header>
      {/* The figures are recalculated after each change; say which version they describe. */}
      {currentChange && (
        <p className="notice notice--info" role="note">
          Los datos cambiaron en Limpiar: estas cifras son de la versión actual («{currentChange}»), no del archivo que cargaste.
        </p>
      )}
      <ReviewTabList activeTab={reviewTab} onTabChange={onTabChange} />

      {reviewTab === "diagnosis" ? (
        <div id="review-diagnosis-panel" role="tabpanel" aria-labelledby="review-diagnosis-tab">
          <QualitySection
            status={profileStatus}
            dataset={datasetStatus.dataset}
            onCancel={onCancelProfile}
            onRetryProfile={onRetryProfile}
            analysisSampleRows={selectedAnalysisSampleRows}
            onAnalysisSampleRowsChange={(sampleRows) => {
              setLocalAnalysisSampleRows(sampleRows);
              writeAnalysisSampleRowsPreference(sampleRows);
              onAnalysisSampleRowsChange(sampleRows);
            }}
            datasetRevision={datasetRevision}
          />
        </div>
      ) : (
        <div id="review-preview-panel" role="tabpanel" aria-labelledby="review-preview-tab">
          <DatasetPreviewPanel
            dataset={datasetStatus.dataset}
            pageOffset={datasetStatus.pageOffset}
            pageLoading={datasetStatus.pageLoading}
            pageCancellationPending={pageCancellationPending}
            pageError={datasetStatus.pageError}
            onPageChange={onPageChange}
            onCancelPageChange={onCancelPageChange}
            profile={profileStatus.kind === "ready" ? profileStatus.profile : undefined}
            profilePending={profileStatus.kind === "idle" || profileStatus.kind === "loading"}
          />
        </div>
      )}
      <details
        className="review-tool"
        open={comparisonOpen}
        onToggle={(event) => setComparisonOpen(event.currentTarget.open)}
      >
        <summary>
          <span>Comparar con otro archivo</span>
          <small>Opcional · filas nuevas, filas que faltan y conflictos</small>
        </summary>
        <DatasetComparisonSection
          comparison={comparison}
          datasetColumns={datasetStatus.dataset.columns}
          onCombineInPrepare={onCombineInPrepare}
        />
      </details>
    </>
  );
}

function QualitySection({
  status,
  onCancel,
  onRetryProfile,
  analysisSampleRows,
  onAnalysisSampleRowsChange,
  datasetRevision,
  dataset,
}: {
  status: ProfileStatus;
  dataset: DatasetPreview;
  onCancel: () => void;
  onRetryProfile?: () => void;
  analysisSampleRows: AnalysisSampleRows;
  onAnalysisSampleRowsChange: (sampleRows: AnalysisSampleRows) => void;
  datasetRevision: number;
}) {
  // The sample only matters to the relations between numbers, and only when it leaves rows out.
  const sampling = dataset.rowCount > ANALYSIS_SAMPLE_ROW_OPTIONS[0] && (
    <label className="quality-sample">
      Filas que se leen para calcularla
      <select
        aria-label="Filas de muestra para correlaciones"
        value={analysisSampleRows}
        onChange={(event) => {
          const nextSampleRows = Number(event.target.value);
          if (isAnalysisSampleRows(nextSampleRows)) onAnalysisSampleRowsChange(nextSampleRows);
        }}
      >
        {ANALYSIS_SAMPLE_ROW_OPTIONS.map((sampleRows) => (
          <option key={sampleRows} value={sampleRows}>
            {sampleRows >= dataset.rowCount ? `Todas (${dataset.rowCount.toLocaleString("es-ES")})` : plural(sampleRows, "fila", "filas")}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <section className="phase-section" aria-labelledby="quality-title">
      <h3 id="quality-title" className="visually-hidden">Diagnóstico del archivo</h3>
      {status.kind === "loading" && (
        <OperationProgressView
          progress={status.progress}
          cancellation={status.cancelRequested
            ? { kind: "requested" }
            : {
                kind: "available",
                onCancel,
                ...(status.cancellationError ? { error: status.cancellationError } : {}),
              }}
        />
      )}
      {status.kind === "cancelled" && (
        <div className="notice profile-cancelled" role="status">
          <p>El análisis se canceló. No se publicó ningún resultado parcial.</p>
          {onRetryProfile && (
            <button type="button" className="secondary-action" onClick={onRetryProfile}>
              Reintentar análisis
            </button>
          )}
        </div>
      )}
      {status.kind === "error" && <ProfileErrorNotice message={status.message} onRetry={onRetryProfile} />}
      <div className="review-analysis">
        {status.kind === "ready" && (
          <QualityProfile profile={status.profile} datasetRevision={datasetRevision} sampling={sampling} />
        )}
      </div>
    </section>
  );
}

/**
 * The profile failed: the notice names a likely cause and carries its own
 * retry. When it appears while focus is on the page body or on the flow footer
 * (where the analysis was started), focus moves here so it is heard.
 */
function ProfileErrorNotice({ message, onRetry }: { message: string; onRetry?: () => void }) {
  const noticeRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    const active = document.activeElement;
    const lost = !active
      || active === document.body
      || (active instanceof HTMLElement && (active.closest(".flow-footer") !== null || active.matches(":disabled")));
    if (lost) noticeRef.current?.focus();
  }, []);
  return (
    <div ref={noticeRef} className="notice notice--error profile-error" role="alert" tabIndex={-1}>
      <p>No se pudo analizar la calidad: {message}</p>
      <p>
        Causa probable: el archivo cambió o se movió mientras se leía, o el equipo se quedó sin memoria.
        Comprueba que el archivo sigue donde estaba y vuelve a intentarlo; si falla otra vez, vuelve a Cargar el archivo.
      </p>
      {onRetry && (
        <button type="button" className="secondary-action" onClick={onRetry}>
          Reintentar análisis
        </button>
      )}
    </div>
  );
}

/**
 * PROD-12: a column name as both engines read it: plain when it is a simple
 * identifier, otherwise between double quotes with inner quotes doubled.
 */
export function sqlIdentifier(name: string): string {
  return /^[A-Za-z_][A-Za-z0-9_]*$/.test(name) ? name : `"${name.replaceAll('"', '""')}"`;
}

/** The SQL being written and its last result, kept while Review stays open (FUN-27). */
export type SqlQueryDraft = {
  text: string;
  open: boolean;
  result: DatasetQueryResult | null;
  revision: number;
};

export function LocalQueryPanel({
  columnNames,
  comparisonAvailable,
  queryHistory: persistedQueryHistory,
  onQueryHistoryChange,
  draft,
  onDraftChange,
  queryEngine,
  onQueryEngineChange,
  datasetRevision,
}: {
  columnNames: string[];
  comparisonAvailable: boolean;
  queryHistory: SqlQueryHistoryEntry[];
  onQueryHistoryChange: (entries: SqlQueryHistoryEntry[]) => void;
  draft: SqlQueryDraft | null;
  onDraftChange: (draft: SqlQueryDraft) => void;
  queryEngine?: DatasetQueryEngine;
  onQueryEngineChange: (engine: DatasetQueryEngine) => void;
  datasetRevision: number;
}) {
  // A result belongs to its revision; the text survives a new revision.
  const restoredResult = draft?.revision === datasetRevision ? draft.result : null;
  const [query, setQuery] = useState(draft?.text ?? "SELECT * FROM dataset LIMIT 50");
  const editorRef = useRef<HTMLTextAreaElement | null>(null);

  /** PROD-12: puts the quoted column where the cursor is and keeps it there. */
  function insertColumn(name: string) {
    const editor = editorRef.current;
    const identifier = sqlIdentifier(name);
    const start = editor?.selectionStart ?? query.length;
    const end = editor?.selectionEnd ?? query.length;
    setQuery(`${query.slice(0, start)}${identifier}${query.slice(end)}`);
    requestAnimationFrame(() => {
      editor?.focus();
      editor?.setSelectionRange(start + identifier.length, start + identifier.length);
    });
  }
  const [localQueryEngine, setLocalQueryEngine] = useState<DatasetQueryEngine>(readQueryEnginePreference);
  const selectedQueryEngine = queryEngine ?? localQueryEngine;
  const [state, setState] = useState<
    | { kind: "idle" }
    | { kind: "loading"; cancelRequested: boolean }
    | { kind: "ready"; result: DatasetQueryResult }
    | { kind: "cancelled" }
    | { kind: "error"; message: string }
  >(restoredResult ? { kind: "ready", result: restoredResult } : { kind: "idle" });
  const [queryHistory, setQueryHistory] = useState<SqlQueryHistoryEntry[]>(persistedQueryHistory);
  const activeQueryRef = useRef(0);
  const cancelledQueryRef = useRef<number | null>(null);
  const queryStartedAtRef = useRef(new Map<number, number>());
  const recordedQueryIdsRef = useRef<number[]>([]);
  const queryHistoryRef = useRef(queryHistory);
  const queryRevisionRef = useRef(datasetRevision);

  useEffect(() => {
    if (queryRevisionRef.current === datasetRevision) return;
    queryRevisionRef.current = datasetRevision;
    activeQueryRef.current += 1;
    cancelledQueryRef.current = null;
    queryStartedAtRef.current.clear();
    recordedQueryIdsRef.current = [];
    queryHistoryRef.current = [];
    setQueryHistory([]);
    setState({ kind: "idle" });
    onQueryHistoryChange([]);
  }, [datasetRevision, onQueryHistoryChange]);

  useEffect(() => {
    if (queryHistoryRef.current === persistedQueryHistory) {
      activeQueryRef.current = Math.max(
        activeQueryRef.current,
        ...persistedQueryHistory.map((entry) => entry.id),
        0,
      );
      return;
    }
    queryHistoryRef.current = persistedQueryHistory;
    setQueryHistory(persistedQueryHistory);
    activeQueryRef.current = Math.max(
      activeQueryRef.current,
      ...persistedQueryHistory.map((entry) => entry.id),
      0,
    );
  }, [persistedQueryHistory]);

  useEffect(() => {
    onDraftChange({
      text: query,
      open: true,
      result: state.kind === "ready" ? state.result : null,
      revision: datasetRevision,
    });
  }, [query, state, datasetRevision, onDraftChange]);

  // A query still running when the panel goes away is cancelled (FUN-27).
  const runningRef = useLatest(state.kind === "loading");
  useEffect(() => () => {
    if (runningRef.current) void cancelOperation("query").catch(() => undefined);
  }, [runningRef]);

  function recordQueryHistory(
    requestId: number,
    outcome: SqlQueryHistoryEntry["outcome"],
    rowCount: number | null = null,
  ) {
    if (recordedQueryIdsRef.current.includes(requestId)) return;
    recordedQueryIdsRef.current = [...recordedQueryIdsRef.current.slice(-31), requestId];
    const startedAt = queryStartedAtRef.current.get(requestId) ?? Date.now();
    queryStartedAtRef.current.delete(requestId);
    const nextHistory = [
      { id: requestId, outcome, durationMs: Math.max(0, Date.now() - startedAt), rowCount },
      ...queryHistoryRef.current,
    ].slice(0, 5);
    queryHistoryRef.current = nextHistory;
    setQueryHistory(nextHistory);
    onQueryHistoryChange(nextHistory);
  }

  async function runQuery() {
    const requestId = activeQueryRef.current + 1;
    activeQueryRef.current = requestId;
    cancelledQueryRef.current = null;
    queryStartedAtRef.current.set(requestId, Date.now());
    setState({ kind: "loading", cancelRequested: false });
    try {
      const result = await queryDataset(query, selectedQueryEngine);
      if (activeQueryRef.current !== requestId) return;
      if (cancelledQueryRef.current === requestId) {
        recordQueryHistory(requestId, "cancelled");
        setState({ kind: "cancelled" });
        return;
      }
      recordQueryHistory(requestId, "success", result.rowCount);
      setState({ kind: "ready", result });
    } catch (error: unknown) {
      if (activeQueryRef.current !== requestId) return;
      if (cancelledQueryRef.current === requestId) {
        recordQueryHistory(requestId, "cancelled");
        setState({ kind: "cancelled" });
        return;
      }
      recordQueryHistory(requestId, "error");
      setState({
        kind: "error",
        message: errorMessage(error),
      });
    }
  }

  async function cancelQuery() {
    if (state.kind !== "loading" || state.cancelRequested) return;
    const requestId = activeQueryRef.current;
    cancelledQueryRef.current = requestId;
    setState({ kind: "loading", cancelRequested: true });
    try {
      await cancelOperation("query");
      if (activeQueryRef.current === requestId) {
        recordQueryHistory(requestId, "cancelled");
        setState({ kind: "cancelled" });
      }
    } catch (error: unknown) {
      if (activeQueryRef.current !== requestId) return;
      cancelledQueryRef.current = null;
      setState({
        kind: "error",
        message: `No se pudo cancelar la consulta: ${errorMessage(error)}`,
      });
    }
  }

  // AUD-053: under the drawer's h2 the panel starts at h3, so the levels never skip.
  const TitleHeading = "h3";
  const HistoryHeading = "h4";
  const panel = (
      <section className="local-query" aria-labelledby="local-query-title">
        <div className="local-query__heading">
          <div>
            <TitleHeading id="local-query-title">Consulta SQL</TitleHeading>
            <p>
              Solo SELECT sobre <code>dataset</code>, hasta 200 filas.
              {comparisonAvailable
                ? " El archivo de la comparación también se puede cruzar con el archivo abierto (dataset): en la consulta se llama compared y admite JOIN, LEFT JOIN y FULL JOIN."
                : " Carga una comparación para poder cruzar con ese archivo (en la consulta se llamará compared)."}
            </p>
            {comparisonAvailable && (
              <p className="local-query__example">
                Ejemplo: <code>SELECT id, segmento FROM dataset LEFT JOIN compared ON dataset.id = compared.codigo LIMIT 50</code>
              </p>
            )}
          </div>
        </div>
        <label className="local-query__field">
          Consulta SQL
          <textarea
            ref={editorRef}
            aria-label="Consulta SQL"
            rows={2}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            spellCheck={false}
          />
        </label>
        {columnNames.length > 0 && (
          <details className="local-query__columns">
            <summary>Columnas del archivo ({columnNames.length.toLocaleString("es-ES")})</summary>
            <p>Pulsa una para insertarla donde está el cursor; los nombres con espacios, comas o comillas se citan solos.</p>
            <ul>
              {columnNames.map((name) => (
                <li key={name}>
                  <button type="button" aria-label={`Insertar la columna ${name}`} onClick={() => insertColumn(name)}>
                    {name}
                  </button>
                </li>
              ))}
            </ul>
          </details>
        )}
        <label className="local-query__field">
          Motor de consulta
          <select
            aria-label="Motor de consulta"
            value={selectedQueryEngine}
            onChange={(event) => {
              const nextEngine = event.target.value as DatasetQueryEngine;
              setLocalQueryEngine(nextEngine);
              writeQueryEnginePreference(nextEngine);
              onQueryEngineChange(nextEngine);
            }}
          >
            <option value="polars">Habitual (Polars)</option>
            <option value="duckdb">Alternativo (DuckDB)</option>
          </select>
        </label>
        {selectedQueryEngine === "duckdb" && (
          <p className="local-query__engine-note">DuckDB consulta una copia temporal en tu equipo, con el mismo límite de 200 filas.</p>
        )}
        <div className="local-query__actions">
          {/* Not disabled while it runs: it would lose the focus, and Escape with it. */}
          <button
            type="button"
            className="primary-action"
            onClick={() => { if (state.kind !== "loading") void runQuery(); }}
            disabled={!query.trim()}
            aria-disabled={state.kind === "loading" || undefined}
          >
            {state.kind === "loading" ? "Consultando…" : "Ejecutar consulta"}
          </button>
          {state.kind === "loading" && (
            <button
              type="button"
              className="secondary-action"
              onClick={() => void cancelQuery()}
              disabled={state.cancelRequested}
              aria-describedby="local-query-status"
            >
              {state.cancelRequested ? "Cancelando…" : "Cancelar consulta"}
            </button>
          )}
        </div>
        {queryHistory.length > 0 && (
          <section className="local-query__history" aria-labelledby="local-query-history-title">
            <div className="local-query__history-heading">
              <div>
                <HistoryHeading id="local-query-history-title">Actividad reciente</HistoryHeading>
              </div>
              <span>{queryHistory.length === 1 ? "Última consulta" : `Últimas ${queryHistory.length} consultas`}</span>
            </div>
            <ol aria-label="Historial de consultas SQL">
              {queryHistory.map((entry) => (
                <li key={entry.id} className={`local-query__history-item local-query__history-item--${entry.outcome}`}>
                  <strong>
                    {entry.outcome === "success"
                      ? "Completada"
                      : entry.outcome === "cancelled"
                        ? "Cancelada"
                        : "Error"}
                  </strong>
                  <span>{formatQueryDuration(entry.durationMs)}</span>
                  <span>{entry.rowCount === null ? "Sin resultado" : plural(entry.rowCount, "fila", "filas")}</span>
                </li>
              ))}
            </ol>
          </section>
        )}
        {state.kind === "loading" && (
          <p id="local-query-status" className="local-query__status" role="status" aria-live="polite">
            {state.cancelRequested ? "Solicitando la cancelación…" : "La consulta sigue en ejecución."}
          </p>
        )}
        {state.kind === "cancelled" && (
          <p className="notice" role="status" aria-live="polite">
            Consulta cancelada. No se actualizó el resultado.
          </p>
        )}
        {state.kind === "error" && <p className="notice notice--error" role="alert">No se pudo ejecutar la consulta: {state.message}</p>}
        {state.kind === "ready" && <LocalQueryResult result={state.result} />}
      </section>
  );
  // The SQL console drawer shows the query as its whole content: no disclosure.
  return panel;
}

function formatQueryDuration(durationMs: number): string {
  return durationMs < 1000
    ? `${durationMs} ms`
    : `${formatDecimal(durationMs / 1000, 1)} s`;
}

/** Which rows of the result the table has. */
function shownRows({ rows, rowCount, offset }: DatasetQueryResult): string {
  if (rowCount === 0) return "Ninguna fila cumple la consulta";
  if (rows.length === 0) return "OFFSET salta todas las filas";
  if (rows.length === rowCount) return "Se muestran todas";
  return `Se muestran de la ${(offset + 1).toLocaleString("es-ES")} a la ${(offset + rows.length).toLocaleString("es-ES")}. Cambia LIMIT para ver más, hasta 200`;
}

function LocalQueryResult({ result }: { result: DatasetQueryResult }) {
  return (
    <div className="local-query__result">
      {/* Only the summary is announced; the table is read by moving into it. */}
      <p role="status" aria-live="polite">
        {plural(result.rowCount, "fila", "filas")}
        <span className="visually-hidden"> en el resultado</span>
      </p>
      <p>
        {shownRows(result)}
        {result.engine ? ` · calculado con ${result.engine === "duckdb" ? "DuckDB" : "Polars"}` : ""}
      </p>
      <div className="profile-region" role="region" tabIndex={0} aria-label="Resultado de consulta SQL">
        <table>
          <thead><tr>{result.columns.map((column) => <th key={column.name} scope="col"><span>{column.name}</span><small>{formatDataType(column.dataType)}</small></th>)}</tr></thead>
          <tbody>{result.rows.map((row, rowIndex) => <tr key={result.offset + rowIndex}>{row.map((value, columnIndex) => <td key={columnIndex}>{renderCellValue(value, result.columns[columnIndex]?.dataType)}</td>)}</tr>)}</tbody>
        </table>
      </div>
    </div>
  );
}

interface DatasetPreviewProps {
  dataset: DatasetPreview;
  pageOffset: number;
  pageLoading: boolean;
  pageCancellationPending?: boolean;
  pageError?: string;
  onPageChange: (offset: number) => void;
  onCancelPageChange?: () => void;
  /** With the quality profile, each header summarises its whole column. */
  profile?: DatasetProfile;
  /** The profile has not arrived yet: headers and note keep the room it will take. */
  profilePending?: boolean;
}

export function DatasetPreviewPanel({
  dataset,
  pageOffset,
  pageLoading,
  pageCancellationPending = false,
  pageError,
  onPageChange,
  onCancelPageChange = () => undefined,
  profile,
  profilePending = false,
}: DatasetPreviewProps) {
  const { end: pageEnd, hasPrevious, hasNext } = pageRange(dataset, pageOffset);
  const profileIdBase = useId();
  const reserveProfile = !profile && profilePending;
  // COD-10: names may repeat, so the position decides when it agrees.
  const columnProfile = (name: string, index: number) => {
    if (!profile) return undefined;
    const atIndex = profile.columns[index];
    return atIndex?.name === name ? atIndex : profile.columns.find((column) => column.name === name);
  };

  return (
    <>
      {(profile || reserveProfile) && (
        // While pending the note is invisible but laid out, so the table does not drop when it appears.
        <p className={reserveProfile ? "preview-note preview-note--pending" : "preview-note"} aria-hidden={reserveProfile || undefined}>
          Bajo cada columna: cuántas celdas tienen valor, cuántos valores distintos hay y su rango, calculados sobre {dataset.rowCount === 1 ? "la única fila" : `todas las filas (${dataset.rowCount.toLocaleString("es-ES")})`}.
        </p>
      )}
      <div className="table-region" tabIndex={0} aria-label="Vista previa del archivo">
        <table className={profile || reserveProfile ? "table--profiled" : undefined}>
          <thead>
            <tr>
              {dataset.columns.map((column, columnIndex) => {
                const columnProfileOfHeader = columnProfile(column.name, columnIndex);
                // The id follows the position, never the name: names may repeat or hold odd characters.
                const profileId = columnProfileOfHeader ? `${profileIdBase}-profile-${columnIndex}` : undefined;
                return (
                  // The name stays short (name and type), which is what screen readers repeat on every cell;
                  // the profile is the description, announced once per header.
                  <th
                    key={column.name}
                    scope="col"
                    className={isNumericType(column.dataType) ? "cell--number" : undefined}
                    aria-label={`${column.name} ${formatDataType(column.dataType)}`}
                    aria-describedby={profileId}
                  >
                    <ColumnProfileHeader column={column} profile={columnProfileOfHeader} profileId={profileId} pending={reserveProfile} rowCount={dataset.rowCount} />
                  </th>
                );
              })}
            </tr>
          </thead>
          <tbody>
            {dataset.rows.map((row, rowIndex) => (
              <tr key={pageOffset + rowIndex}>
                {row.map((value, columnIndex) => (
                  <td
                    key={columnIndex}
                    className={isNumericType(dataset.columns[columnIndex]?.dataType ?? "") ? "cell--number" : undefined}
                  >
                    {renderCellValue(value, dataset.columns[columnIndex]?.dataType)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="pagination" aria-label="Paginación de la vista previa">
        <p className="preview-note" aria-live="polite">
          {dataset.rowCount === 0
            ? "El archivo no contiene filas."
            : dataset.rows.length === 0
              // FUN-50: a page past the end (the dataset shrank) has no range.
              ? `Esta página no tiene filas; el archivo tiene ${dataset.rowCount.toLocaleString("es-ES")}.`
              : `Filas ${(pageOffset + 1).toLocaleString("es-ES")}–${pageEnd.toLocaleString("es-ES")} de ${dataset.rowCount.toLocaleString("es-ES")}`}
        </p>
        <div>
          <button
            type="button"
            onClick={() => onPageChange(previousPageOffset(pageOffset))}
            disabled={!hasPrevious || pageLoading}
            aria-describedby={busyDescribedBy(pageLoading)}
          >
            Anterior
          </button>
          <button
            type="button"
            onClick={() => onPageChange(nextPageOffset(pageOffset))}
            disabled={!hasNext || pageLoading}
            aria-describedby={busyDescribedBy(pageLoading)}
          >
            {pageLoading ? "Cargando…" : "Siguiente"}
          </button>
          {pageLoading && (
            <button
              type="button"
              className="secondary-action"
              onClick={onCancelPageChange}
              disabled={pageCancellationPending}
            >
              {pageCancellationPending ? "Cancelando carga…" : "Cancelar carga"}
            </button>
          )}
        </div>
      </div>
      {pageError && (
        <p className="notice notice--error" role="alert">
          No se pudo cambiar de página: {pageError}
        </p>
      )}
    </>
  );
}

function QualityProfile({
  profile,
  datasetRevision,
  sampling,
}: {
  profile: DatasetProfile;
  datasetRevision: number;
  /** How many rows the relations between numbers read; false when they read them all. */
  sampling: ReactNode;
}) {
  const userColumns = profile.columns.filter((column) => !isRowAuditColumn(column.name));
  const textColumns = userColumns.filter((column) => column.emptyCount !== null);
  const numericColumns = userColumns.filter((column) => column.outlierCount !== null);
  const provenance = profileProvenanceText(profile);
  return (
    <>
      {provenance && <p className="quality-overview__provenance">{provenance}</p>}
        <section className="review-more__section" aria-labelledby="quality-completeness-global-title">
          <h4 id="quality-completeness-global-title">Estado de los datos</h4>
          <QualitySnapshot profile={profile} />
        </section>
        <section className="review-more__section quality-profile-tables" aria-labelledby="quality-profile-title">
          <h4 id="quality-profile-title">Columnas</h4>

      <div
        className="profile-region"
        role="region"
        tabIndex={0}
        aria-label="Perfil de calidad por columna"
      >
        <table>
          <thead>
            <tr>
              <th scope="col">Columna</th>
              <th scope="col">Con dato</th>
              <th scope="col" className="cell--number">Sin dato</th>
              <th scope="col">A revisar</th>
              <th scope="col" className="cell--number">Distintos</th>
              <th scope="col">Mínimo</th>
              <th scope="col">Máximo</th>
              <th scope="col" className="cell--number">Promedio</th>
            </tr>
          </thead>
          <tbody>
            {userColumns.map((column) => {
              const missing = missingValues(column);
              const filled = profile.rowCount === 0 ? 100 : Math.max(0, 100 - (missing / profile.rowCount) * 100);
              const review = columnReview(column);
              return (
                <tr key={column.name}>
                  <th scope="row">
                    <span>{column.name}</span>
                    <small>{profileColumnTypeLabel(column)}</small>
                  </th>
                  <td>
                    <span className="quality-fill">
                      <span className="quality-fill__track" aria-hidden="true"><span style={{ width: `${filled}%` }} /></span>
                      {formatPercent(filled, 1)}
                    </span>
                  </td>
                  <td className="cell--number">
                    {missing.toLocaleString("es-ES")}{" "}
                    <MarkerNote column={column} />
                  </td>
                  <td>{review.length > 0 ? <span className="quality-review">{review.join(" · ")}</span> : "—"}</td>
                  <td className="cell--number">{column.uniqueCount.toLocaleString("es-ES")}</td>
                  <td>{rangeValue(column, column.minimum)}</td>
                  <td>{rangeValue(column, column.maximum)}</td>
                  <td className="cell--number">
                    {column.mean === null
                      ? "—"
                      : formatNumber(column.mean, 3, !readsAsCode(column.name, Number(column.minimum), Number(column.maximum)))}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="profile-note">
        «Sin dato» suma los nulos y los marcadores como «N/A». «Distintos» no cuenta los nulos.
      </p>
      {numericColumns.length > 0 && (
        <details className="quality-data-details">
          <summary>Cifras de las columnas numéricas</summary>
          <div>
          <div
            className="profile-region profile-region--detail"
            role="region"
            tabIndex={0}
            aria-label="Perfil de columnas numéricas"
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">Columna</th>
                  <th scope="col">Desv. estándar</th>
                  <th scope="col">Q1</th>
                  <th scope="col">Mediana</th>
                  <th scope="col">Q3</th>
                  <th scope="col">Valores atípicos</th>
                </tr>
              </thead>
              <tbody>
                {numericColumns.map((column) => {
                  // UX-08: a year's quartiles read «2013», not «2,013».
                  const grouping = !readsAsCode(column.name, Number(column.minimum), Number(column.maximum));
                  return (
                    <tr key={column.name}>
                      <th scope="row">{column.name}</th>
                      <td>{formatStatistic(column.standardDeviation)}</td>
                      <td>{formatStatistic(column.firstQuartile, grouping)}</td>
                      <td>{formatStatistic(column.median, grouping)}</td>
                      <td>{formatStatistic(column.thirdQuartile, grouping)}</td>
                      <td>{column.outlierCount?.toLocaleString("es-ES") ?? "—"}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          <p className="profile-note">
            Los valores atípicos (regla IQR de 1.5×) requieren al menos cuatro valores. La
            desviación estándar es muestral.
          </p>
          </div>
        </details>
      )}
      {textColumns.length > 0 && (
        <details className="quality-data-details">
          <summary>Cifras de las columnas de texto</summary>
          <div>
          <div
            className="profile-region profile-region--detail"
            role="region"
            tabIndex={0}
            aria-label="Perfil de columnas de texto"
          >
            <table>
              <thead>
                <tr>
                  <th scope="col">Columna</th>
                  <th scope="col">Vacíos</th>
                  <th scope="col">Longitud mínima</th>
                  <th scope="col">Longitud máxima</th>
                  <th scope="col">Longitud promedio</th>
                  <th scope="col">Tipo sugerido</th>
                  <th scope="col">Coincidencia</th>
                  <th scope="col">No coinciden</th>
                </tr>
              </thead>
              <tbody>
                {textColumns.map((column) => (
                  <tr key={column.name}>
                    <th scope="row">{column.name}</th>
                    <td>{column.emptyCount?.toLocaleString("es-ES")}</td>
                    <td>{column.minimumLength?.toLocaleString("es-ES") ?? "—"}</td>
                    <td>{column.maximumLength?.toLocaleString("es-ES") ?? "—"}</td>
                    <td>
                      {column.averageLength == null ? "—" : formatNumber(column.averageLength, 1)}
                    </td>
                    <td>{suggestedTypeLabel(column.suggestedType)}</td>
                    <td>
                      {column.typeMatchPercentage === null
                        ? "—"
                        : `${formatPercent(column.typeMatchPercentage, 1)}`}
                    </td>
                    <td>{column.invalidTypeCount?.toLocaleString("es-ES") ?? "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="profile-note">
            «Vacíos» incluye cadenas sin caracteres o compuestas solamente por espacios. Las
            sugerencias requieren al menos tres valores y una coincidencia del 90%.
          </p>
          </div>
        </details>
      )}
        </section>
        <QualityVisuals profile={profile} datasetRevision={datasetRevision} sampling={sampling} />
    </>
  );
}

/** Cells of a column without a real value: nulls and «sin dato» markers. */
function missingValues(column: ColumnProfile): number {
  return column.nullCount + Math.max(0, column.sentinelCount ?? 0);
}

/** What else a column needs: its gaps already have their own figures. */
function columnReview(column: ColumnProfile): string[] {
  const outliers = column.outlierCount ?? 0;
  return [
    ...columnProfileSignals({ ...column, sentinelCount: null }),
    ...((column.ambiguousThousandsCount ?? 0) > 0 && !column.privacySignal ? ["¿miles o decimales?"] : []),
    ...(outliers > 0 ? [plural(outliers, "valor atípico", "valores atípicos")] : []),
  ];
}
