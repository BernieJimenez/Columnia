import { Fragment, useEffect, useRef } from "react";

import type { HistoryState } from "../../bridge";
import { busyDescribedBy } from "../../busyReasons";
import { changeProgressMessage, formatChangeSummary, ORIGIN_LABEL, type ChangeStatus } from "./prepareModel";
import { formatBytes } from "../../format";
import { OperationProgressView } from "../../components/OperationProgressView";

export function HistoryBar({
  status,
  busy,
  latestChange,
  latestUnchanged = false,
  announce = true,
  onUndo,
  onRedo,
}: {
  status: HistoryState;
  busy: boolean;
  latestChange?: string;
  /** The latest change touched nothing: the summary below belongs to the one before. */
  latestUnchanged?: boolean;
  /** False when the caller has its own live region, outside this panel. */
  announce?: boolean;
  onUndo: () => void;
  onRedo: () => void;
}) {
  // The original is never retired by the limits (only as a last resort, when
  // it and the current version alone exceed the disk budget): then the first
  // one kept is a change, not the loaded dataset.
  const originKept = status.entries[0]?.label === ORIGIN_LABEL;
  const retiredCount = originKept ? status.retiredCount ?? 0 : 0;
  // With the origin kept, a trimmed list still shows it on top.
  const origin = status.entries[0];
  const visibleEntries = origin && originKept && status.entries.length > MAX_VISIBLE_VERSIONS
    ? [origin, ...status.entries.slice(-(MAX_VISIBLE_VERSIONS - 1))]
    : status.entries.slice(-MAX_VISIBLE_VERSIONS);
  // Changes keep their real number: the ones retired in between still count.
  const stepName = (index: number) => originKept
    ? index === 0 ? "Origen" : `Cambio ${index + retiredCount}`
    : `Versión ${index + 1}`;
  // The version right after the origin lost the one before it when changes in
  // between were retired: a difference with the origin would not be its own.
  const previousKept = (index: number) => index > 1 || (index === 1 && retiredCount === 0);
  const hiddenCount = status.entries.length - visibleEntries.length;
  const hiddenLine = (
    <li className="version-history__more">{hiddenCount === 1 ? "1 versión anterior" : `${hiddenCount.toLocaleString("es-ES")} versiones anteriores`}</li>
  );
  const nothingToUndo = status.snapshotsEnabled && !status.canUndo && !status.canRedo;
  const undoBlocked = busy || !status.snapshotsEnabled || !status.canUndo;
  const redoBlocked = busy || !status.snapshotsEnabled || !status.canRedo;
  const summaryShown = status.lastChange != null && !latestUnchanged;
  const undoRef = useRef<HTMLButtonElement>(null);
  const redoRef = useRef<HTMLButtonElement>(null);
  // ACC: the pressed button stays focusable while the change runs
  // (aria-disabled, not disabled); when it ends, the focus moves to the
  // opposite action, so «Rehacer» is one key away after «Deshacer».
  const focusAfter = useRef<"undo" | "redo" | null>(null);

  useEffect(() => {
    if (busy || focusAfter.current === null) return;
    const target = focusAfter.current === "redo"
      ? (status.canRedo ? redoRef : undoRef)
      : (status.canUndo ? undoRef : redoRef);
    focusAfter.current = null;
    target.current?.focus();
  }, [busy, status.canUndo, status.canRedo]);

  return (
    // AUD-053: the landmark is the <aside> in PreparePhase; this block stays unnamed.
    <div className="version-history">
      <div className="version-history__heading">
        <h3>Historial</h3>
        <p>
          {status.snapshotsEnabled
            ? status.entryCount > 0
              ? `Versión actual: ${status.entries.find((entry) => entry.isCurrent)?.label ?? "Dataset cargado"} · ${status.currentIndex + 1} de ${status.entryCount}${retiredCount > 0 ? " guardadas" : ""}`
              : "Todavía no hay versiones guardadas."
            : status.degradedReason ?? "El historial reversible no está disponible."}
        </p>
      </div>
      {/* DAT-07: a version too large to keep is announced while the history stays. */}
      {status.snapshotsEnabled && status.degradedReason && (
        <p className="version-history__note" role="note">{status.degradedReason}</p>
      )}
      {/* AUD-057: Deshacer and Rehacer sit under the heading, so a tall list never pushes them out of view. */}
      <div className="history-actions">
        <button
          ref={undoRef}
          type="button"
          className="secondary-action"
          aria-disabled={undoBlocked || undefined}
          aria-describedby={busyDescribedBy(busy)}
          onClick={() => {
            if (undoBlocked) return;
            focusAfter.current = "redo";
            onUndo();
          }}
        >
          Deshacer
        </button>
        <button
          ref={redoRef}
          type="button"
          className="secondary-action"
          aria-disabled={redoBlocked || undefined}
          aria-describedby={busyDescribedBy(busy)}
          onClick={() => {
            if (redoBlocked) return;
            focusAfter.current = "undo";
            onRedo();
          }}
        >
          Rehacer
        </button>
      </div>
      {nothingToUndo && <p className="version-history__hint">Aún no hay cambios que deshacer.</p>}
      {status.snapshotsEnabled && visibleEntries.length > 0 && (
        <ol className="version-history__list" aria-label="Versiones del dataset">
          {!originKept && (
            <li className="version-history__more">El origen y los primeros cambios se retiraron para no superar el espacio del historial.</li>
          )}
          {!originKept && hiddenCount > 0 && hiddenLine}
          {visibleEntries.map((entry, position) => {
            const state = entry.isCurrent ? "current" : entry.index > status.currentIndex ? "undone" : "done";
            return (
              <Fragment key={entry.index}>
                <li
                  className={`version-history__entry version-history__entry--${state}`}
                  aria-current={entry.isCurrent ? "step" : undefined}
                >
                  <span className="version-history__marker" aria-hidden="true" />
                  <span className="version-history__step">{stepName(entry.index)}</span>
                  <span className="version-history__label">{entry.label}</span>
                  {state === "current" && <strong className="version-history__state">Actual</strong>}
                  {state === "undone" && <small className="version-history__state">Deshecho · se puede rehacer</small>}
                  <VersionRows
                    rowCount={entry.rowCount}
                    previousRowCount={previousKept(entry.index) ? status.entries[entry.index - 1]?.rowCount : undefined}
                  />
                </li>
                {originKept && position === 0 && (
                  <>
                    {retiredCount > 0 && (
                      <li className="version-history__more">
                        {retiredCount === 1
                          ? "1 cambio intermedio se retiró para no superar el espacio del historial"
                          : `${retiredCount.toLocaleString("es-ES")} cambios intermedios se retiraron para no superar el espacio del historial`}
                      </li>
                    )}
                    {hiddenCount > 0 && hiddenLine}
                  </>
                )}
              </Fragment>
            );
          })}
        </ol>
      )}
      {/* The message is shown once, in the result line where the change was
          made; here it is only announced (one live region), and the visible
          block keeps the summary that line does not carry. */}
      {latestChange && (announce || summaryShown) && (
        <div className={summaryShown ? "version-history__latest" : "visually-hidden"} role={announce ? "status" : undefined}>
          {announce && <span className="visually-hidden">{latestChange}</span>}
          {summaryShown && status.lastChange != null && (
            <>
              <span>Último resultado</span>
              <p className="version-history__summary">{formatChangeSummary(status.lastChange)}</p>
            </>
          )}
        </div>
      )}
      {status.snapshotsEnabled && (
        <details className="version-history__retention">
          <summary>Espacio del historial</summary>
          <div role="group" aria-label="Uso y retención del historial">
            <p>
              {status.entryCount.toLocaleString("es-ES")} / {status.maxEntries.toLocaleString("es-ES")} estados · {formatHistoryBytes(status.diskBytes)} / {formatHistoryBytes(status.diskBudgetBytes)} de historial local
            </p>
            <p>
              Se conservan hasta {status.maxEntries.toLocaleString("es-ES")} estados o {formatHistoryBytes(status.diskBudgetBytes)} por dataset. Al llegar a un límite, se retiran primero los cambios intermedios más antiguos: el dataset original y el estado actual se conservan. Solo si esos dos juntos superaran el espacio, se retiraría el original. Si la copia de un solo estado supera el espacio disponible, ese cambio puede quedar sin historial reversible.
            </p>
          </div>
        </details>
      )}
    </div>
  );
}

/** Enough to see where the current version sits; older ones are counted. */
const MAX_VISIBLE_VERSIONS = 12;

function rowsLabel(count: number): string {
  // The same rule as every other figure in the app: es-ES leaves four-digit
  // numbers ungrouped («1204»).
  return `${count.toLocaleString("es-ES")} ${count === 1 ? "fila" : "filas"}`;
}

/** Rows of a version and, when they changed, the difference with the one before. */
function VersionRows({ rowCount, previousRowCount }: { rowCount?: number; previousRowCount?: number }) {
  if (rowCount === undefined) return null;
  const difference = previousRowCount === undefined ? 0 : rowCount - previousRowCount;
  return (
    <span className="version-history__rows">
      {rowsLabel(rowCount)}
      {difference !== 0 && (
        <>
          {" · "}
          <span aria-hidden="true">{difference < 0 ? "−" : "+"}</span>
          <span className="visually-hidden">{difference < 0 ? "menos " : "más "}</span>
          {rowsLabel(Math.abs(difference))}
        </>
      )}
    </span>
  );
}

function formatHistoryBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "No disponible";
  return formatBytes(bytes);
}

/**
 * AUD-057: the result of the change where the change was made, with the way
 * back: «Deshacer» after a change, «Rehacer» after undoing one. It is not a
 * live region: the history panel announces the same text once.
 */
export function ChangeResultLine({
  status,
  canUndo,
  canRedo = false,
  busy,
  focusAction = false,
  onFocusHandled,
  onUndo,
  onRedo,
  onDismiss,
}: {
  status: ChangeStatus;
  canUndo: boolean;
  canRedo?: boolean;
  busy: boolean;
  /** Move the focus here when the line appears (after «Deshacer» elsewhere). */
  focusAction?: boolean;
  onFocusHandled?: () => void;
  onUndo: () => void;
  onRedo?: () => void;
  onDismiss: () => void;
}) {
  const groupRef = useRef<HTMLDivElement>(null);
  const actionRef = useRef<HTMLButtonElement>(null);
  const applied = status.kind === "applied";
  useEffect(() => {
    if (!focusAction || !applied) return;
    (actionRef.current ?? groupRef.current)?.focus();
    onFocusHandled?.();
  }, [focusAction, applied, onFocusHandled]);

  if (status.kind !== "applied") return null;
  const undone = status.origin === "undo";
  const action = undone
    ? onRedo && { label: "Rehacer", name: "Rehacer el cambio deshecho", available: canRedo, run: onRedo }
    : status.unchanged !== true && { label: "Deshacer", name: "Deshacer este cambio", available: canUndo, run: onUndo };
  const blocked = !action || busy || !action.available;
  return (
    <div ref={groupRef} tabIndex={-1} className="change-result" role="group" aria-label="Resultado del último cambio">
      <p>{status.message}</p>
      <div className="change-result__actions">
        {action && (
          <button
            ref={actionRef}
            type="button"
            className="secondary-action"
            aria-label={action.name}
            aria-disabled={blocked || undefined}
            aria-describedby={busyDescribedBy(busy)}
            onClick={() => { if (!blocked) action.run(); }}
          >
            {action.label}
          </button>
        )}
        <button type="button" className="secondary-action" onClick={onDismiss}>
          Cerrar
        </button>
      </div>
    </div>
  );
}

export function ChangeFeedback({ status, onCancel }: { status: ChangeStatus; onCancel?: () => void }) {
  if (status.kind === "idle" || status.kind === "applied") return null;

  if (status.kind === "working") {
    // REN-14: a long apply shows its step, percent and elapsed time.
    if (status.progress && onCancel) {
      return (
        <OperationProgressView
          progress={status.progress}
          cancellation={status.cancelRequested ? { kind: "requested" } : { kind: "available", onCancel }}
        />
      );
    }
    const message = changeProgressMessage(status.action);
    return (
      <div className="notice change-feedback__working" role="status">
        <span>{status.cancelRequested ? "Cancelando preparación…" : message}</span>
        {onCancel && (
          <button type="button" onClick={onCancel} disabled={status.cancelRequested}>
            {status.cancelRequested ? "Cancelando…" : "Cancelar"}
          </button>
        )}
      </div>
    );
  }

  if (status.kind === "cancelled") {
    return <p className="notice" role="status">{status.message}</p>;
  }

  if (status.kind === "error") {
    return (
      <div className="change-feedback change-feedback--error" role="alert">
        <span>{status.message}</span>
      </div>
    );
  }

  return null;
}
